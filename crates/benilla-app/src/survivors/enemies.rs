//! The camps: packs standing guard around the battleground that wake when the hero comes near,
//! the chase, contact damage, death, and the experience, gold and food the dead leave.

use std::collections::HashMap;

use benilla_world::rig_anim::GlobalSeqDrive;
use benilla_world::world_point::WorldPoint;
use bevy::prelude::*;

use super::abilities::Hit;
use super::data::{self, EnemyDef};
use super::hero::{self, Hero, HERO_RADIUS};
use super::units::{self, flat, yaw_toward, Fx, Marks, UnitSpec, COLOR_HURT};
use super::{Rng, Run, Selection};
use crate::creature_anim::{move_flags, MovementState};
use crate::net::{FieldChanged, Guid, ObjectStore};

#[derive(Component)]
pub(super) struct Enemy {
    pub def: &'static EnemyDef,
    pub hp: f32,
    pub max_hp: f32,
    pub speed: f32,
    pub damage: f32,
    pub radius: f32,
    pub xp: u32,
    pub boss: bool,
    pub attack_cd: f32,
    pub slow: f32,
    pub slow_t: f32,
    pub root_t: f32,
    pub stun_t: f32,
    pub fear_t: f32,
    pub weaken: f32,
    pub weaken_t: f32,
    pub dots: Vec<Dot>,
    pub dead: bool,
    /// The camp this enemy guards; a camp wakes together.
    pub camp: u32,
    /// Where it stands guard, and walks back to when the hero gets away.
    pub home: Vec3,
    /// Awake and hunting the hero; asleep, it holds its ground.
    pub aggro: bool,
}

/// How near the hero gets before a camp wakes; a wounded camp hears from further.
const AGGRO_RADIUS: f32 = 16.0;
const AGGRO_RADIUS_BOSS: f32 = 20.0;
const AGGRO_RADIUS_HURT: f32 = 40.0;
/// Past this the camp gives up the chase and walks home.
const LEASH_RADIUS: f32 = 48.0;

pub(super) struct Dot {
    pub dps: f32,
    pub left: f32,
    pub tick: f32,
}

/// A corpse playing its death before it fades.
#[derive(Component)]
pub(super) struct Dying(f32);

#[derive(Resource, Default)]
pub(super) struct Spawner {
    timer: f32,
    camps: Vec<Camp>,
    next_camp: u32,
}

/// A pack standing guard somewhere in the battleground.
struct Camp {
    id: u32,
    pos: Vec3,
}

/// An enemy died here, worth this much.
#[derive(Message, Clone, Copy)]
pub(super) struct Loot {
    pub pos: Vec3,
    pub xp: u32,
    pub boss: bool,
}

#[derive(Clone, Copy)]
pub(super) enum GemKind {
    Xp(u32),
    Heal(f32),
    Gold(u32),
}

#[derive(Component)]
pub(super) struct Gem {
    kind: GemKind,
    pulled: bool,
    speed: f32,
}

/// The `GameObjectDisplayInfo` row and scale a pickup wears: a wisp per experience tier, the
/// bigger tiers rarer, and a turkey leg for health.
fn look_for(kind: GemKind) -> (u32, f32) {
    match kind {
        // `TurkeyLeg.mdx`.
        GemKind::Heal(_) => (114, 2.5),
        // `GoldPilesmall01.mdx`: a big pile for a big purse.
        GemKind::Gold(g) if g >= 40 => (2614, 0.9),
        GemKind::Gold(_) => (2614, 0.45),
        // `BFD_WispSmallPurple.mdx`.
        GemKind::Xp(xp) if xp >= 20 => (1307, 1.0),
        // `BFD_WispSmallGreen.mdx`.
        GemKind::Xp(xp) if xp >= 5 => (1267, 1.0),
        // `BFD_WispSmall.mdx`.
        GemKind::Xp(_) => (426, 1.0),
    }
}

/// Body radius: the big beasts need more room.
fn radius_for(def: &EnemyDef) -> f32 {
    (if def.big { 1.3 } else { 0.6 }) * def.scale
}

fn spawn_enemy(
    commands: &mut Commands,
    run: &mut Run,
    def: &'static EnemyDef,
    pos: Vec3,
    face: Vec3,
    boss: bool,
    camp: u32,
) {
    let scale = data::hp_scale(run.elapsed);
    let serial = run.guid();
    let e = units::spawn_unit(
        commands,
        &UnitSpec {
            serial,
            display: def.display,
            scale: def.scale,
            level: def.level,
            faction: units::FACTION_MONSTER,
            bytes0: 1 << 8,
            weapons: &[],
            sheath: 0,
        },
        pos,
        yaw_toward(face - pos),
    );
    let hp = def.hp * scale;
    commands.entity(e).insert((
        Enemy {
            def,
            hp,
            max_hp: hp,
            speed: def.speed,
            damage: def.damage * data::damage_scale(run.elapsed),
            radius: radius_for(def),
            xp: def.xp,
            boss,
            attack_cd: 0.5,
            slow: 1.0,
            slow_t: 0.0,
            root_t: 0.0,
            stun_t: 0.0,
            fear_t: 0.0,
            weaken: 1.0,
            weaken_t: 0.0,
            dots: Vec::new(),
            dead: false,
            camp,
            home: pos,
            aggro: false,
        },
        Marks::debuffs(),
    ));
}

fn ground(world: &WorldPoint, mut p: Vec3, fallback: f32) -> Vec3 {
    p.y = world.terrain_height_under(p).unwrap_or(fallback);
    p
}

/// How many camps stand in a battleground at once: more room, more camps.
fn camp_target(leash: f32) -> usize {
    ((leash / 15.0) as usize).clamp(3, 10)
}

/// Camps stand guard around the battleground, each asleep until the hero comes near. A cleared
/// camp is replaced somewhere out of sight, so there is always a next pack to hunt. On the old
/// boss clock ([`data::BOSS_EVERY_SECS`]) one of the zone's bosses makes camp, in order.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_enemies(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    mut spawner: ResMut<Spawner>,
    selection: Res<Selection>,
    hero: Query<&Transform, With<Hero>>,
    enemies: Query<&Enemy>,
    world: WorldPoint,
) {
    let Ok(h) = hero.single() else { return };
    if run.dead_t.is_some() {
        return;
    }
    spawner.timer -= time.delta_secs();
    if spawner.timer > 0.0 {
        return;
    }
    spawner.timer = 0.5;
    let hpos = h.translation;
    let map = selection.stage_def();
    let center = hero::arena(map);

    // A camp with nobody left standing is cleared.
    let mut alive: HashMap<u32, usize> = HashMap::new();
    for e in enemies.iter().filter(|e| !e.dead) {
        *alive.entry(e.camp).or_default() += 1;
    }
    let before = spawner.camps.len();
    spawner.camps.retain(|c| alive.contains_key(&c.id));
    if spawner.camps.len() < before && run.banner.is_none() {
        run.banner = Some(("Camp cleared!".into(), 2.0));
    }

    let roster = data::roster(selection.map);
    if roster.enemies.is_empty() {
        return;
    }
    let want = camp_target(map.leash);
    // Out of sight of the hero, and apart from each other, scaled down for a small arena.
    let min_hero = (map.leash * 0.3).clamp(12.0, 35.0);
    let min_apart = (map.leash * 0.2).clamp(8.0, 22.0);
    // A boss whose time has come makes camp even when the zone is full.
    let mut boss_due = (run.bosses as usize) < roster.bosses.len()
        && run.elapsed >= (run.bosses + 1) as f32 * data::BOSS_EVERY_SECS;
    let mut tries = 0;
    while (spawner.camps.len() < want || boss_due) && tries < 40 {
        tries += 1;
        let a = rng.range(0.0, std::f32::consts::TAU);
        let r = map.leash * 0.9 * rng.f32().sqrt();
        let p = center + Vec3::new(a.cos(), 0.0, a.sin()) * r;
        if flat(p - hpos).length() < min_hero
            || spawner
                .camps
                .iter()
                .any(|c| flat(c.pos - p).length() < min_apart)
        {
            continue;
        }
        let p = ground(&world, p, hpos.y);
        let id = spawner.next_camp;
        spawner.next_camp += 1;
        let boss = std::mem::take(&mut boss_due);
        let pool = data::wave_pool(run.elapsed, roster.enemies.len());
        let n = if boss {
            4
        } else {
            3 + (data::progress(run.elapsed) * 5.0) as usize + rng.index(3)
        };
        for i in 0..n {
            let def = &roster.enemies[pool[rng.index(pool.len())]];
            let a = i as f32 / n as f32 * std::f32::consts::TAU + rng.range(0.0, 0.6);
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let at = ground(&world, p + out * rng.range(2.0, 5.0), p.y);
            spawn_enemy(&mut commands, &mut run, def, at, at + out, false, id);
        }
        if boss {
            let def = &roster.bosses[run.bosses as usize];
            spawn_enemy(&mut commands, &mut run, def, p, p + Vec3::X, true, id);
            run.bosses += 1;
            run.banner = Some((format!("{} has made camp nearby!", def.name), 4.0));
        }
        spawner.camps.push(Camp { id, pos: p });
    }
}

/// The chase: straight at the hero, pushed apart from each other, stopped by crowd control, and
/// swinging when in reach.
#[allow(clippy::type_complexity)]
pub(super) fn move_enemies(
    time: Res<Time>,
    mut run: ResMut<Run>,
    world: WorldPoint,
    hero: Query<(Entity, &Transform), (With<Hero>, Without<Enemy>)>,
    mut enemies: Query<(Entity, &mut Transform, &mut Enemy, &mut MovementState), Without<Hero>>,
    mut fx: Fx,
    mut hits: MessageWriter<Hit>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let Ok((hero_e, htf)) = hero.single() else {
        return;
    };
    let hpos = htf.translation;
    let hero_down = run.dead_t.is_some();

    // Separation over a coarse grid: only neighbours in the same or adjacent cells push.
    const CELL: f32 = 3.0;
    let bodies: Vec<(Entity, Vec3, f32)> = enemies
        .iter()
        .filter(|(_, _, e, _)| !e.dead)
        .map(|(ent, tf, e, _)| (ent, tf.translation, e.radius))
        .collect();
    let key = |p: Vec3| ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32);
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, b) in bodies.iter().enumerate() {
        grid.entry(key(b.1)).or_default().push(i);
    }
    // A camp wakes as one: when the hero comes near any of it, or near a wounded one from further
    // off. An awake camp stays awake until the hero has left it behind.
    let mut waking: std::collections::HashSet<u32> = std::collections::HashSet::new();
    if !hero_down {
        for (_, tf, e, _) in enemies.iter() {
            if e.dead {
                continue;
            }
            let d = flat(hpos - tf.translation).length();
            let reach = if e.hp < e.max_hp {
                AGGRO_RADIUS_HURT
            } else if e.boss {
                AGGRO_RADIUS_BOSS
            } else {
                AGGRO_RADIUS
            };
            if d <= reach || (e.aggro && d <= LEASH_RADIUS) {
                waking.insert(e.camp);
            }
        }
    }
    let mut push: HashMap<Entity, Vec3> = HashMap::with_capacity(bodies.len());
    for (i, &(ent, pos, r)) in bodies.iter().enumerate() {
        let (cx, cz) = key(pos);
        let mut acc = Vec3::ZERO;
        for dx in -1..=1 {
            for dz in -1..=1 {
                let Some(cell) = grid.get(&(cx + dx, cz + dz)) else {
                    continue;
                };
                for &j in cell {
                    if j == i {
                        continue;
                    }
                    let (_, other, or) = bodies[j];
                    let d = flat(pos - other);
                    let len = d.length();
                    let min = r + or;
                    if len < min && len > 1e-4 {
                        acc += d / len * (min - len);
                    } else if len <= 1e-4 {
                        acc += Vec3::new((i as f32).sin(), 0.0, (i as f32).cos()) * 0.1;
                    }
                }
            }
        }
        push.insert(ent, acc);
    }

    for (ent, mut tf, mut e, mut mv) in &mut enemies {
        let e = &mut *e;
        if e.dead {
            if mv.speed != 0.0 || mv.flags != 0 {
                mv.speed = 0.0;
                mv.flags = 0;
            }
            continue;
        }
        e.attack_cd -= dt;
        for t in [
            &mut e.slow_t,
            &mut e.root_t,
            &mut e.stun_t,
            &mut e.fear_t,
            &mut e.weaken_t,
        ] {
            *t = (*t - dt).max(0.0);
        }
        if e.slow_t <= 0.0 {
            e.slow = 1.0;
        }
        if e.weaken_t <= 0.0 {
            e.weaken = 1.0;
        }
        let pos = tf.translation;
        let to_hero = flat(hpos - pos);
        let dist = to_hero.length();

        let was = e.aggro;
        e.aggro = waking.contains(&e.camp) && dist <= LEASH_RADIUS;
        if e.aggro && !was && e.boss {
            run.banner = Some((format!("{} attacks!", e.def.name), 3.0));
        }

        // Under Fade the camp has lost the hero: it mills where it stands.
        let lost = run.mobile.vanish_t > 0.0 && !e.boss && e.aggro;
        let held = e.stun_t > 0.0 || e.root_t > 0.0 || lost;
        let contact = dist <= HERO_RADIUS + e.radius + 0.35;
        let mut step = Vec3::ZERO;
        let mut speed = 0.0;
        if !held {
            // Awake it hunts the hero (or flees under fear); asleep it walks back to its post.
            let (dir, go) = if e.aggro && e.fear_t > 0.0 {
                (-to_hero.normalize_or_zero(), true)
            } else if e.aggro {
                (to_hero.normalize_or_zero(), !contact)
            } else {
                let home = flat(e.home - pos);
                (home.normalize_or_zero(), home.length() > 1.5)
            };
            if go {
                speed = e.speed * e.slow * if e.aggro { 1.0 } else { 0.7 };
                step = dir * speed;
            }
            if (e.aggro || go) && dir != Vec3::ZERO {
                let target = Quat::from_rotation_y(yaw_toward(dir));
                tf.rotation = tf.rotation.slerp(target, (dt * 10.0).min(1.0));
            }
        }
        let shove = push.get(&ent).copied().unwrap_or_default();
        let mut next = pos + step * dt + shove * (dt * 8.0).min(0.5);
        next = ground(&world, next, pos.y);
        tf.translation = next;
        if speed > 0.0 {
            mv.speed = speed;
            mv.flags = move_flags::FORWARD;
        } else if mv.speed != 0.0 || mv.flags != 0 {
            mv.speed = 0.0;
            mv.flags = 0;
        }

        if contact
            && e.aggro
            && !lost
            && e.stun_t <= 0.0
            && e.fear_t <= 0.0
            && e.attack_cd <= 0.0
            && !hero_down
        {
            e.attack_cd = if e.boss { 1.0 } else { 1.3 };
            let raw = e.damage * e.weaken;
            let taken = hero::hurt_hero(&mut run, raw);
            fx.swing(ent, hero_e, taken);
            if taken > 0.0 {
                fx.number(hero_e, taken, false, COLOR_HURT);
            }
            if run.thorns_t > 0.0 {
                hits.write(Hit::direct(ent, run.thorns * run.stats().might, false));
            }
        }
    }
}

/// Mark timers run down; the state kits reap with them.
pub(super) fn tick_marks(
    time: Res<Time>,
    mut units: Query<(Entity, &Guid, &mut ObjectStore, &mut Marks), With<Enemy>>,
    mut fields: MessageWriter<FieldChanged>,
) {
    let dt = time.delta_secs();
    for (entity, guid, mut store, mut marks) in &mut units {
        marks.tick(dt);
        marks.flush(entity, guid.0, &mut store, &mut fields);
    }
}

/// Corpses fade once their death has played.
pub(super) fn reap_dead(
    mut commands: Commands,
    time: Res<Time>,
    mut dying: Query<(Entity, &mut Dying)>,
) {
    for (e, mut d) in &mut dying {
        d.0 += time.delta_secs();
        if d.0 > 2.5 {
            commands
                .entity(e)
                .remove::<Dying>()
                .insert(benilla_world::model_fade::DespawnFade::default());
        }
    }
}

pub(super) fn mark_dying(commands: &mut Commands, e: Entity) {
    commands.entity(e).insert(Dying(0.0));
}

/// Most gems on the ground at once; past it, a kill's worth joins an existing gem.
const MAX_GEMS: usize = 350;

pub(super) fn drop_loot(
    mut commands: Commands,
    mut drops: MessageReader<Loot>,
    mut rng: ResMut<Rng>,
    mut run: ResMut<Run>,
    mut gems: Query<&mut Gem>,
) {
    let mut count = gems.iter().count();
    for d in drops.read() {
        if d.boss || rng.f32() < 0.015 {
            let heal = GemKind::Heal(if d.boss { 1000.0 } else { 30.0 });
            spawn_gem(&mut commands, run.guid(), d.pos + Vec3::X * 0.8, heal);
        }
        // Gold: most kills drop a little, a boss a hoard.
        if d.boss || rng.f32() < 0.55 {
            let gold = if d.boss {
                50 + d.xp * 10
            } else {
                (d.xp as f32 * rng.range(1.0, 3.0)).ceil() as u32
            };
            spawn_gem(
                &mut commands,
                run.guid(),
                d.pos + Vec3::Z * 0.8,
                GemKind::Gold(gold.max(1)),
            );
        }
        if count >= MAX_GEMS && !d.boss {
            if let Some(mut g) = gems.iter_mut().find(|g| matches!(g.kind, GemKind::Xp(_))) {
                if let GemKind::Xp(xp) = &mut g.kind {
                    *xp += d.xp;
                }
                continue;
            }
        }
        spawn_gem(&mut commands, run.guid(), d.pos, GemKind::Xp(d.xp));
        count += 1;
    }
}

fn spawn_gem(commands: &mut Commands, serial: u64, pos: Vec3, kind: GemKind) {
    let (display, scale) = look_for(kind);
    let e = units::spawn_object(commands, serial, display, scale, pos + Vec3::Y * 0.5);
    commands.entity(e).insert(Gem {
        kind,
        pulled: false,
        speed: 6.0,
    });
}

/// Gems in the magnet's reach fly to the hero; levels bank as they land.
pub(super) fn collect_gems(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    hero: Query<&Transform, (With<Hero>, Without<Gem>)>,
    mut gems: Query<(Entity, &mut Transform, &mut Gem)>,
) {
    let Ok(h) = hero.single() else { return };
    if run.dead_t.is_some() {
        return;
    }
    let dt = time.delta_secs();
    let stats = run.stats();
    let target = h.translation + Vec3::Y * 1.0;
    for (e, mut tf, mut g) in &mut gems {
        let d = target - tf.translation;
        let dist = d.length();
        if !g.pulled && flat(d).length() <= stats.magnet {
            g.pulled = true;
        }
        if !g.pulled {
            continue;
        }
        if dist < 0.9 {
            match g.kind {
                GemKind::Xp(xp) => run.xp += xp as f32 * data::XP_RATE * stats.growth,
                GemKind::Heal(hp) => run.hp = (run.hp + hp).min(stats.max_hp),
                GemKind::Gold(g) => run.gold += g,
            }
            commands.entity(e).despawn();
            continue;
        }
        g.speed += 30.0 * dt;
        tf.translation += d / dist * (g.speed * dt).min(dist);
    }
    // Local mod: a level is a passive point for the tree, no cards.
    while run.xp >= data::xp_to_next(run.level) {
        run.xp -= data::xp_to_next(run.level);
        run.level += 1;
        run.points += 1;
        run.version += 1;
        run.banner = Some((
            format!("Level {}! A passive point to spend (I)", run.level),
            3.0,
        ));
        if run.level == super::mobility::LEARN_LEVEL {
            if let Some(m) = super::mobility::for_class(run.class.id) {
                run.banner = Some((format!("You have learned {}! Press F.", m.name), 4.0));
            }
        }
    }
}

/// Pickups hang still: a wisp's own loop (its circling motes and their trails) stops on its first
/// frame, clip and global sequences alike, as soon as the model attaches.
pub(super) fn still_gems(
    mut players: Query<&mut AnimationPlayer, (With<Gem>, Added<AnimationPlayer>)>,
    mut drives: Query<&mut GlobalSeqDrive, (With<Gem>, Added<GlobalSeqDrive>)>,
) {
    for mut player in &mut players {
        for (_, active) in player.playing_animations_mut() {
            active.set_speed(0.0);
        }
    }
    for mut drive in &mut drives {
        drive.set_paused(true);
    }
}
