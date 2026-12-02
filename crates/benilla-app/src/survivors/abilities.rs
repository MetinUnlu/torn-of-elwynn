//! Auto-cast: every owned ability fires on its own cooldown at the targets its kind picks, with
//! the spell's own visuals; damage lands when its missile would.

use bevy::prelude::*;

use super::data::{AbilityDef, Effect, Kind};
use super::enemies::{self, Enemy, Loot};
use super::hero::{self, Hero};
use super::units::{self, flat, Fx, Marks, UnitSpec, COLOR_HEAL, COLOR_MELEE, COLOR_SPELL};
use super::{Rng, Run, RunEntity};
use crate::net::{FieldChanged, Guid, ObjectStore};

/// One blow landing on one enemy.
#[derive(Message, Clone)]
pub(super) struct Hit {
    pub target: Entity,
    pub damage: f32,
    pub dot: f32,
    pub dot_dur: f32,
    pub effect: Effect,
    pub mark: u32,
    pub mark_dur: f32,
    /// Also hits everything this close to the target, for less.
    pub splash: f32,
    pub crit: bool,
    pub color: u32,
    /// Local mod: Life Leech Support heals a fraction of Max HP on hit.
    pub leech_frac: f32,
    /// Local mod (VISION 8.2): Culling Strike's threshold and Life Gain on Hit's life.
    pub cull: f32,
    pub life_on_hit: f32,
}

impl Hit {
    pub fn direct(target: Entity, damage: f32, crit: bool) -> Self {
        Self {
            target,
            damage,
            dot: 0.0,
            dot_dur: 0.0,
            effect: Effect::None,
            mark: 0,
            mark_dur: 0.0,
            splash: 0.0,
            crit,
            color: COLOR_MELEE,
            leech_frac: 0.0,
            cull: 0.0,
            life_on_hit: 0.0,
        }
    }
}

/// Hits in flight, by the run time they land.
#[derive(Resource, Default)]
pub(super) struct PendingHits(pub Vec<(f32, Hit)>);

/// A ground spell's area, ticking on whatever stands in it.
#[derive(Component)]
pub(super) struct GroundArea {
    damage: f32,
    dot: f32,
    dot_dur: f32,
    radius: f32,
    left: f32,
    every: f32,
    next_tick: f32,
    effect: Effect,
    mark: u32,
    /// The spell whose impact plays on each enemy a tick hits, 0 for none.
    impact: u32,
}

#[derive(Component)]
pub(super) struct Totem {
    cast: u32,
    damage: f32,
    range: f32,
    radius: f32,
    left: f32,
    tick: f32,
    pulse: bool,
}

#[derive(Clone, Copy)]
struct Foe {
    e: Entity,
    pos: Vec3,
    hp: f32,
    dist: f32,
    radius: f32,
}

/// The numbers one cast uses, from the ability's level and the hero's stats.
struct Params {
    dmg: f32,
    dot: f32,
    count: usize,
    radius: f32,
    duration: f32,
    cooldown: f32,
}

fn mark_secs(def: &AbilityDef, duration: f32) -> f32 {
    match def.effect {
        Effect::Slow(_, t) | Effect::Weaken(_, t) => t,
        Effect::Root(t) | Effect::Stun(t) | Effect::Fear(t) => t,
        _ if duration > 0.0 => duration,
        _ => 3.0,
    }
}

fn hit_for(
    def: &AbilityDef,
    p: &Params,
    target: Entity,
    damage: f32,
    crit: bool,
    sup: &super::gems::SupportEffect,
) -> Hit {
    let effect = if sup.chill && def.effect == Effect::None {
        Effect::Slow(0.65, 2.5)
    } else {
        def.effect
    };
    let dot_dur = if sup.burn && p.duration <= 0.0 {
        3.0
    } else {
        p.duration
    };
    Hit {
        target,
        damage,
        dot: p.dot,
        dot_dur,
        effect,
        mark: def.mark,
        mark_dur: mark_secs(def, dot_dur),
        splash: if matches!(def.kind, Kind::Bolt | Kind::Strike) {
            p.radius
        } else {
            0.0
        },
        crit,
        color: if def.kind == Kind::Melee {
            COLOR_MELEE
        } else {
            COLOR_SPELL
        },
        leech_frac: sup.leech_frac,
        cull: sup.cull,
        life_on_hit: sup.life_on_hit,
    }
}

fn schedule(
    pending: &mut PendingHits,
    hits: &mut MessageWriter<Hit>,
    now: f32,
    delay: f32,
    hit: Hit,
) {
    if delay <= 0.0 {
        hits.write(hit);
    } else {
        pending.0.push((now + delay, hit));
    }
}

fn roll(rng: &mut Rng, crit: f32, crit_mult: f32, dmg: f32) -> (f32, bool) {
    if rng.f32() < crit {
        (dmg * crit_mult, true)
    } else {
        (dmg, false)
    }
}

fn nearest(foes: &[Foe], range: f32, n: usize) -> Vec<Foe> {
    foes.iter()
        .filter(|f| f.dist <= range + f.radius)
        .take(n)
        .copied()
        .collect()
}

fn toughest(foes: &[Foe], range: f32, n: usize) -> Vec<Foe> {
    let mut v: Vec<Foe> = foes
        .iter()
        .filter(|f| f.dist <= range + f.radius)
        .copied()
        .collect();
    v.sort_by(|a, b| b.hp.total_cmp(&a.hp));
    v.truncate(n);
    v
}

fn around(foes: &[Foe], center: Vec3, r: f32) -> Vec<Foe> {
    foes.iter()
        .filter(|f| flat(f.pos - center).length() <= r + f.radius * 0.5)
        .copied()
        .collect()
}

/// The point among the nearest enemies in range with the most others within `r` of it.
fn densest(foes: &[Foe], range: f32, r: f32) -> Option<Vec3> {
    let near: Vec<&Foe> = foes.iter().filter(|f| f.dist <= range).take(40).collect();
    near.iter()
        .map(|f| {
            (
                f.pos,
                near.iter()
                    .filter(|o| flat(o.pos - f.pos).length() <= r)
                    .count(),
            )
        })
        .max_by_key(|&(_, n)| n)
        .map(|(p, _)| p)
}

fn entities(foes: &[Foe]) -> Vec<Entity> {
    foes.iter().map(|f| f.e).collect()
}

pub(super) fn cast_abilities(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    spells: Option<Res<crate::ui_action::Spells>>,
    hero: Query<(Entity, &Transform), With<Hero>>,
    enemies: Query<(Entity, &Transform, &Enemy)>,
    mut fx: Fx,
    mut pending: ResMut<PendingHits>,
    mut hits: MessageWriter<Hit>,
    mut combat: ResMut<super::combat::Combat>,
) {
    let dt = time.delta_secs();
    for c in &mut combat.trig_cd {
        *c -= dt;
    }
    // Local mod (VISION 8.2): this frame's trigger events, consumed here.
    let events = std::mem::take(&mut run.trigger_events);
    if matches!(run.area, super::AreaMode::Town) || run.dead_t.is_some() || dt <= 0.0 {
        return;
    }
    let Ok((me, htf)) = hero.single() else { return };
    let hpos = htf.translation;
    let stats = run.stats();
    let now = run.elapsed;
    let mut foes: Vec<Foe> = enemies
        .iter()
        .filter(|(_, _, e)| !e.dead)
        .map(|(e, tf, en)| Foe {
            e,
            pos: tf.translation,
            hp: en.hp,
            dist: hero::reach(hpos, tf.translation),
            radius: en.radius,
        })
        .collect();
    foes.sort_by(|a, b| a.dist.total_cmp(&b.dist));
    // Local mod (VISION 8.1): the selected target goes first for aimed skills; range checks still
    // apply, so a far target falls back to the nearest enemy in reach (WoW smart cast).
    let target = combat.target;
    let mut aimed = foes.clone();
    if let Some(k) = target.and_then(|t| aimed.iter().position(|f| f.e == t)) {
        let f = aimed.remove(k);
        aimed.insert(0, f);
    }
    let speed_of = |spell: u32| {
        spells
            .as_deref()
            .and_then(|s| s.catalog.get(spell))
            .map_or(0.0, |d| d.speed)
    };

    for i in 0..run.abilities.len() {
        run.abilities[i].cd -= dt;
        if run.abilities[i].cd > 0.0 {
            continue;
        }
        // Local mod: "+N to all Skill levels" from gear raises every skill's working rank.
        let o = &super::Owned {
            def: run.abilities[i].def,
            level: run.abilities[i]
                .level
                .saturating_add(stats.skill_levels.max(0.0) as u8)
                .min(super::data::MAX_ABILITY_LEVEL + 4),
            cd: run.abilities[i].cd,
        };
        let def = o.def;
        let profile = super::gems::ability_profile(def);
        let skill_slot = run
            .inv
            .skills
            .iter()
            .position(|s| {
                s.as_ref()
                    .is_some_and(|it| it.kind == super::items::ItemKind::Skill(def.key))
            })
            .unwrap_or(i);
        let linked = run
            .inv
            .supports
            .get(skill_slot)
            .copied()
            .unwrap_or([None; super::items::SUPPORT_SOCKETS]);
        let mut sup = super::gems::supports_apply(def, &linked);
        // Local mod (VISION 9.2): the linked gems' quality.
        let quality = run.inv.quality.get(skill_slot).copied().unwrap_or_default();
        super::gems::apply_quality(def, &linked, &quality, &mut sup);
        // Local mod (VISION 8.1/8.2): a ready skill waits for its key (or auto-cast); a trigger
        // skill waits for its event instead.
        let key_slot = skill_slot;
        if !super::combat::should_fire(&combat, key_slot, sup.trigger, events) {
            run.abilities[i].cd = 0.0;
            continue;
        }
        let extra_school = match profile.school {
            super::gems::DamageSchool::Fire => sup.fire_bonus,
            super::gems::DamageSchool::Frost => sup.frost_bonus,
            _ => 0.0,
        };
        let school_mult = stats.school_amp(profile.school) + extra_school;
        let flat_bonus = stats.damage * (0.35 + 0.08 * def.cooldown);
        let mult = stats.might * school_mult * sup.damage_mult;
        let haste_eff = (stats.haste + sup.speed_bonus).min(0.75);
        let base_cd = def.cooldown * 0.93f32.powi(i32::from(o.level) - 1);
        let cooldown = (base_cd * (1.0 - haste_eff).max(0.25) * sup.cooldown_mult).max(0.18);
        let extra_proj = if profile.tags.has(super::gems::SkillTags::PROJECTILE) {
            sup.extra_projectiles + stats.projectiles.max(0.0) as u32
        } else {
            0
        };
        let extra_chain = if def.kind == Kind::Chain {
            sup.extra_chains
        } else {
            0
        };
        let p = Params {
            dmg: (def.damage * o.damage_mult() + flat_bonus) * mult,
            dot: (def.dot * o.damage_mult() + if sup.burn { def.damage * 0.25 } else { 0.0 })
                * mult
                * sup.dot_mult,
            count: (o.count() + extra_proj + extra_chain) as usize,
            radius: o.radius(&stats) * sup.area_mult,
            duration: o.duration(),
            cooldown,
        };
        let crit_chance = if sup.no_crit {
            0.0
        } else {
            (stats.crit + sup.crit_bonus).clamp(0.0, 0.95)
        };
        let crit_mult = stats.crit_mult + sup.crit_mult_bonus;
        let double_strike = rng.f32() < (stats.double_hit + sup.double_hit_bonus).clamp(0.0, 0.85);
        let speed = speed_of(def.spell);
        let fired = match def.kind {
            Kind::Bolt | Kind::Strike | Kind::Melee => {
                let reach = if def.kind == Kind::Melee {
                    def.range * stats.reach + 0.5
                } else {
                    def.range * stats.reach
                };
                let picked = target
                    .is_some_and(|t| nearest(&aimed, reach, 1).first().is_some_and(|f| f.e == t));
                let targets = if !picked
                    && matches!(def.key, "pyroblast" | "aimed_shot" | "exorcism" | "starfire")
                {
                    toughest(&foes, reach, p.count)
                } else {
                    nearest(&aimed, reach, p.count)
                };
                if targets.is_empty() {
                    false
                } else {
                    if def.kind == Kind::Melee {
                        fx.swing(me, targets[0].e, p.dmg);
                        for f in &targets {
                            fx.impact(f.e, def.spell);
                        }
                    } else {
                        fx.cast(me, def.spell, &entities(&targets), None);
                    }
                    for f in &targets {
                        let (dmg, crit) = roll(&mut rng, crit_chance, crit_mult, p.dmg);
                        let delay = if speed > 0.0 { f.dist / speed } else { 0.0 };
                        schedule(
                            &mut pending,
                            &mut hits,
                            now,
                            delay,
                            hit_for(def, &p, f.e, dmg, crit, &sup),
                        );
                        if double_strike {
                            let (dmg2, crit2) = roll(&mut rng, crit_chance, crit_mult, p.dmg);
                            schedule(
                                &mut pending,
                                &mut hits,
                                now,
                                delay + 0.14,
                                hit_for(def, &p, f.e, dmg2, crit2, &sup),
                            );
                        }
                        if def.kind == Kind::Bolt && sup.extra_chains > 0 {
                            if let Some(bounce) = foes
                                .iter()
                                .filter(|o| o.e != f.e && flat(o.pos - f.pos).length() <= 10.0)
                                .min_by(|a, b| {
                                    flat(a.pos - f.pos)
                                        .length()
                                        .total_cmp(&flat(b.pos - f.pos).length())
                                })
                            {
                                let (bdmg, bcrit) = roll(&mut rng, crit_chance, crit_mult, p.dmg * 0.8);
                                schedule(
                                    &mut pending,
                                    &mut hits,
                                    now,
                                    delay + 0.10,
                                    hit_for(def, &p, bounce.e, bdmg, bcrit, &sup),
                                );
                            }
                        }
                    }
                    true
                }
            }
            Kind::Nova | Kind::Cone => {
                let mut targets = around(&aimed, hpos, p.radius);
                if def.kind == Kind::Cone {
                    if let Some(first) = targets.first().copied() {
                        let aim = flat(first.pos - hpos).normalize_or_zero();
                        targets.retain(|f| {
                            let d = flat(f.pos - hpos);
                            d.length() < 2.0 || d.normalize_or_zero().dot(aim) >= 0.8
                        });
                    }
                }
                if targets.is_empty() {
                    false
                } else {
                    fx.cast(me, def.spell, &entities(&targets), None);
                    for f in &targets {
                        let (dmg, crit) = roll(&mut rng, crit_chance, crit_mult, p.dmg);
                        let delay = if speed > 0.0 { f.dist / speed } else { 0.0 };
                        schedule(
                            &mut pending,
                            &mut hits,
                            now,
                            delay,
                            hit_for(def, &p, f.e, dmg, crit, &sup),
                        );
                    }
                    true
                }
            }
            Kind::Ground | Kind::GroundSelf => {
                let center = if def.kind == Kind::GroundSelf {
                    foes.first()
                        .filter(|f| f.dist <= p.radius + 4.0)
                        .map(|_| hpos)
                } else {
                    aimed
                        .first()
                        .filter(|f| Some(f.e) == target && f.dist <= def.range + f.radius)
                        .map(|f| f.pos)
                        .or_else(|| densest(&foes, def.range, p.radius))
                };
                match center {
                    None => false,
                    Some(main) => {
                        // Local mod (VISION 8.2): Minefield adds smaller, weaker zones around it.
                        let spin = rng.range(0.0, std::f32::consts::TAU);
                        let mut zones = vec![(main, 1.0f32, 1.0f32)];
                        for k in 0..sup.extra_areas {
                            let a = spin + std::f32::consts::TAU * k as f32 / sup.extra_areas as f32;
                            let off = Vec3::new(a.cos(), 0.0, a.sin()) * p.radius * 1.3;
                            zones.push((main + off, 0.6, 0.5));
                        }
                        for (center, rmul, dmul) in zones {
                        fx.cast(me, def.spell, &[], Some(center));
                        let area = if def.overhead {
                            commands
                                .spawn((Transform::from_translation(center), RunEntity))
                                .id()
                        } else {
                            let serial = run.guid();
                            units::spawn_area_object(
                                &mut commands,
                                serial,
                                def.spell,
                                p.radius * rmul,
                                center,
                            )
                        };
                        let burst = def.duration <= 0.0;
                        commands.entity(area).insert(GroundArea {
                            damage: p.dmg * dmul,
                            dot: p.dot * dmul,
                            dot_dur: if burst { 5.0 } else { 0.0 },
                            radius: p.radius * rmul,
                            left: if burst { 1.5 } else { p.duration },
                            every: if burst { f32::INFINITY } else { 1.0 },
                            next_tick: if burst { 0.0 } else { 0.4 },
                            effect: def.effect,
                            mark: def.mark,
                            impact: if def.overhead { def.spell } else { 0 },
                        });
                        }
                        true
                    }
                }
            }
            Kind::Chain => match nearest(&aimed, def.range, 1).first().copied() {
                None => false,
                Some(first) => {
                    let mut chain = vec![first];
                    while chain.len() < p.count + 1 {
                        let last = chain[chain.len() - 1].pos;
                        let next = foes
                            .iter()
                            .filter(|f| !chain.iter().any(|c| c.e == f.e))
                            .filter(|f| flat(f.pos - last).length() <= p.radius)
                            .min_by(|a, b| {
                                flat(a.pos - last)
                                    .length()
                                    .total_cmp(&flat(b.pos - last).length())
                            });
                        match next {
                            Some(f) => chain.push(*f),
                            None => break,
                        }
                    }
                    fx.cast(me, def.spell, &entities(&chain), None);
                    for (k, f) in chain.iter().enumerate() {
                        let (dmg, crit) = roll(
                            &mut rng,
                            crit_chance,
                            crit_mult,
                            p.dmg * 0.85f32.powi(k as i32),
                        );
                        schedule(
                            &mut pending,
                            &mut hits,
                            now,
                            0.08 * k as f32,
                            hit_for(def, &p, f.e, dmg, crit, &sup),
                        );
                    }
                    true
                }
            },
            Kind::Dot => {
                let mut pool: Vec<Foe> = foes
                    .iter()
                    .filter(|f| f.dist <= def.range)
                    .take(p.count * 3)
                    .copied()
                    .collect();
                if pool.is_empty() {
                    false
                } else {
                    let mut targets = Vec::with_capacity(p.count);
                    while targets.len() < p.count && !pool.is_empty() {
                        targets.push(pool.swap_remove(rng.index(pool.len())));
                    }
                    fx.cast(me, def.spell, &entities(&targets), None);
                    for f in &targets {
                        let delay = if speed > 0.0 { f.dist / speed } else { 0.0 };
                        schedule(
                            &mut pending,
                            &mut hits,
                            now,
                            delay,
                            hit_for(def, &p, f.e, 0.0, false, &sup),
                        );
                    }
                    true
                }
            }
            Kind::Aura => {
                let targets = around(&foes, hpos, p.radius);
                if targets.is_empty() {
                    false
                } else {
                    for f in targets.iter().take(6) {
                        fx.impact(f.e, def.spell);
                    }
                    for f in &targets {
                        let (dmg, crit) = roll(&mut rng, crit_chance, crit_mult, p.dmg);
                        hits.write(hit_for(def, &p, f.e, dmg, crit, &sup));
                    }
                    true
                }
            }
            Kind::Orbit => {
                let targets = nearest(&foes, p.radius, p.count);
                if targets.is_empty() {
                    false
                } else {
                    for f in &targets {
                        fx.impact(f.e, 403);
                        let (dmg, crit) = roll(&mut rng, crit_chance, crit_mult, p.dmg);
                        hits.write(hit_for(def, &p, f.e, dmg, crit, &sup));
                    }
                    true
                }
            }
            Kind::Shield => {
                run.shield = p.dmg;
                run.shield_t = p.duration;
                fx.cast(me, def.spell, &[me], None);
                true
            }
            Kind::Immune => {
                if foes.first().is_some_and(|f| f.dist <= 5.0) {
                    run.immune_t = p.duration;
                    fx.cast(me, def.spell, &[me], None);
                    true
                } else {
                    false
                }
            }
            Kind::Thorns => {
                if foes.first().is_some_and(|f| f.dist <= 8.0) {
                    run.thorns = p.dmg;
                    run.thorns_t = p.duration;
                    run.thorns_spell = def.spell;
                    fx.cast(me, def.spell, &[me], None);
                    true
                } else {
                    false
                }
            }
            Kind::Heal => {
                if run.hp < stats.max_hp * 0.85 {
                    run.heal_rate = p.dmg / p.duration.max(1.0);
                    run.heal_t = p.duration;
                    fx.cast(me, def.spell, &[me], None);
                    fx.number(me, p.dmg, false, COLOR_HEAL);
                    true
                } else {
                    false
                }
            }
            Kind::Totem => {
                if foes
                    .first()
                    .is_some_and(|f| f.dist <= def.range.max(p.radius) + 6.0)
                {
                    fx.cast(me, def.spell, &[], None);
                    let a = rng.range(0.0, std::f32::consts::TAU);
                    let pos = hpos + Vec3::new(a.cos(), 0.0, a.sin()) * 2.0;
                    let serial = run.guid();
                    let totem = units::spawn_unit(
                        &mut commands,
                        &UnitSpec {
                            serial,
                            display: def.totem.0,
                            scale: 1.0,
                            level: 60,
                            faction: units::FACTION_FRIENDLY,
                            bytes0: 0,
                            weapons: &[],
                            sheath: 0,
                        },
                        pos,
                        0.0,
                    );
                    commands.entity(totem).insert(Totem {
                        cast: def.totem.1,
                        damage: p.dmg,
                        range: def.range,
                        radius: p.radius,
                        left: p.duration,
                        tick: 0.3,
                        pulse: def.key == "magma_totem",
                    });
                    true
                } else {
                    false
                }
            }
        };
        run.abilities[i].cd = if fired { p.cooldown } else { 0.2 };
        if fired {
            if let Some(t) = sup.trigger {
                if let Some(c) = combat.trig_cd.get_mut(key_slot) {
                    *c = t.icd();
                }
            }
        }
        // Local mod: a held key with nothing in reach flashes the hotbar slot red.
        if !fired && !combat.auto_cast && sup.trigger.is_none() {
            if let Some(f) = combat.flash.get_mut(key_slot) {
                *f = 0.3;
            }
        }
    }
}

/// Ground areas tick, and totems fight, until they run out.
#[allow(clippy::type_complexity)]
pub(super) fn tick_areas(
    mut commands: Commands,
    time: Res<Time>,
    run: Res<Run>,
    mut rng: ResMut<Rng>,
    spells: Option<Res<crate::ui_action::Spells>>,
    mut areas: Query<(Entity, &Transform, &mut GroundArea)>,
    mut totems: Query<(Entity, &Transform, &mut Totem), Without<GroundArea>>,
    enemies: Query<(Entity, &Transform, &Enemy), (Without<GroundArea>, Without<Totem>)>,
    mut fx: Fx,
    mut pending: ResMut<PendingHits>,
    mut hits: MessageWriter<Hit>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let stats = run.stats();
    let now = run.elapsed;
    let live: Vec<Foe> = enemies
        .iter()
        .filter(|(_, _, e)| !e.dead)
        .map(|(e, tf, en)| Foe {
            e,
            pos: tf.translation,
            hp: en.hp,
            dist: 0.0,
            radius: en.radius,
        })
        .collect();

    for (e, tf, mut area) in &mut areas {
        area.left -= dt;
        area.next_tick -= dt;
        if area.next_tick <= 0.0 {
            area.next_tick += area.every;
            for (i, f) in around(&live, tf.translation, area.radius)
                .into_iter()
                .enumerate()
            {
                if area.impact != 0 && i < 12 {
                    fx.impact(f.e, area.impact);
                }
                let (dmg, crit) = roll(&mut rng, stats.crit, stats.crit_mult, area.damage);
                hits.write(Hit {
                    target: f.e,
                    damage: dmg,
                    dot: area.dot,
                    dot_dur: area.dot_dur,
                    effect: area.effect,
                    mark: area.mark,
                    mark_dur: 1.5,
                    splash: 0.0,
                    crit,
                    color: COLOR_SPELL,
                    leech_frac: 0.0,
                    cull: 0.0,
                    life_on_hit: 0.0,
                });
            }
        }
        if area.left <= 0.0 {
            commands.entity(e).despawn();
        }
    }

    for (e, tf, mut totem) in &mut totems {
        totem.left -= dt;
        if totem.left <= 0.0 {
            commands
                .entity(e)
                .remove::<Totem>()
                .insert(benilla_world::model_fade::DespawnFade::default());
            continue;
        }
        totem.tick -= dt;
        if totem.tick > 0.0 {
            continue;
        }
        let pos = tf.translation;
        if totem.pulse {
            let targets = around(&live, pos, totem.radius);
            totem.tick = 2.0;
            if targets.is_empty() {
                continue;
            }
            fx.cast(e, totem.cast, &[], None);
            for f in &targets {
                let (dmg, crit) = roll(&mut rng, stats.crit, stats.crit_mult, totem.damage);
                hits.write(Hit {
                    color: COLOR_SPELL,
                    ..Hit::direct(f.e, dmg, crit)
                });
            }
        } else {
            totem.tick = 1.0;
            let target = live
                .iter()
                .map(|f| (flat(f.pos - pos).length(), f))
                .filter(|(d, _)| *d <= totem.range)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((dist, f)) = target else { continue };
            fx.cast(e, totem.cast, &[f.e], None);
            let speed = spells
                .as_deref()
                .and_then(|s| s.catalog.get(totem.cast))
                .map_or(0.0, |d| d.speed);
            let delay = if speed > 0.0 { dist / speed } else { 0.0 };
            let (dmg, crit) = roll(&mut rng, stats.crit, stats.crit_mult, totem.damage);
            schedule(
                &mut pending,
                &mut hits,
                now,
                delay,
                Hit {
                    color: COLOR_SPELL,
                    ..Hit::direct(f.e, dmg, crit)
                },
            );
        }
    }
}

/// Land every hit due: damage and its number, the over-time part, crowd control, the marks, and
/// death with its loot.
pub(super) fn apply_hits(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut pending: ResMut<PendingHits>,
    mut incoming: MessageReader<Hit>,
    mut enemies: Query<(
        Entity,
        &Guid,
        &Transform,
        &mut Enemy,
        &mut ObjectStore,
        &mut Marks,
    )>,
    mut fx: Fx,
    mut loot: MessageWriter<Loot>,
    mut fields: MessageWriter<FieldChanged>,
) {
    let dt = time.delta_secs();
    let now = run.elapsed;
    let mut due: Vec<Hit> = incoming.read().cloned().collect();
    pending.0.retain(|(t, h)| {
        if *t <= now {
            due.push(h.clone());
            false
        } else {
            true
        }
    });

    // Splash reaches the target's neighbours at seventy percent.
    let mut all = Vec::with_capacity(due.len());
    for h in due {
        if h.splash > 0.0 {
            if let Ok((_, _, center, ..)) = enemies.get(h.target) {
                let c = center.translation;
                for (e, _, tf, en, ..) in enemies.iter() {
                    if e != h.target && !en.dead && flat(tf.translation - c).length() <= h.splash {
                        all.push(Hit {
                            target: e,
                            damage: h.damage * 0.7,
                            splash: 0.0,
                            mark: 0,
                            ..h.clone()
                        });
                    }
                }
            }
        }
        all.push(Hit { splash: 0.0, ..h });
    }

    // Local mod: the specials that act on hits and kills.
    let sp = run.stats();
    let (life_on_kill, leech, boss_damage, max_hp) =
        (sp.life_on_kill, sp.life_leech, sp.boss_damage, sp.max_hp);
    let mut kill =
        |commands: &mut Commands, run: &mut Run, e: Entity, pos: Vec3, en: &mut Enemy| {
            if life_on_kill > 0.0 && run.dead_t.is_none() {
                run.hp = (run.hp + life_on_kill).min(max_hp);
            }
            en.dead = true;
            en.hp = 0.0;
            en.dots.clear();
            enemies::mark_dying(commands, e);
            loot.write(Loot {
                pos,
                xp: en.xp,
                boss: en.boss,
                area_boss: en.area_boss,
                champion: en.champion > 0,
                volatile: if en.champion == enemies::VOLATILE { en.damage * 2.0 } else { 0.0 },
            });
            run.kills += 1;
            // Local mod (VISION 11.1): the Champion Hunt's count.
            if en.champion > 0 && !en.boss {
                run.obj_count += 1;
            }
            run.trigger_events |= super::gems::Trigger::Kill.bit();
            super::potions::on_kill(run, en.boss, en.champion > 0);
            super::road_events::on_kill(run);
            if en.boss && !en.area_boss {
                run.banner = Some((format!("{} slain!", en.def.name), 2.5));
            }
            if en.area_boss {
                run.bosses += 1;
                run.road_boss_slain = true;
                // Local mod (VISION 11.2): a Hell Silithus boss leaves a Pinnacle Key; the
                // Pinnacle counts its wins.
                if run.key_map {
                    run.key_map = false;
                    run.pinnacle_keys += 1;
                    run.obj_msg = Some(format!(
                        "A Pinnacle Key! ({} held) Use it at the Map Device.",
                        run.pinnacle_keys
                    ));
                }
                if run.pinnacle {
                    run.pinnacle_wins += 1;
                }
                // Local mod (VISION 8.20): the map's summary; the exit portal leads home.
                run.banner = Some((
                    format!(
                        "{} slain! Map cleared in {} with {} kills. The portal ahead leads home.",
                        en.def.name,
                        super::waypoint::clock(run.elapsed - run.map_started),
                        run.kills.saturating_sub(run.map_kills)
                    ),
                    5.0,
                ));
            }
        };

    for h in all {
        let Ok((e, guid, tf, mut en, mut store, mut marks)) = enemies.get_mut(h.target) else {
            continue;
        };
        if en.dead {
            continue;
        }
        let mut dmg = h.damage;
        if en.boss && boss_damage > 0.0 {
            dmg *= 1.0 + boss_damage;
        }
        if let Effect::Execute(threshold) = h.effect {
            if !en.boss && en.hp / en.max_hp <= threshold {
                dmg = dmg.max(en.hp);
            }
        }
        // Local mod (VISION 8.2): Culling Strike finishes normal monsters left low.
        if h.cull > 0.0 && dmg > 0.0 && !en.boss && (en.hp - dmg) / en.max_hp <= h.cull {
            dmg = dmg.max(en.hp);
        }
        if dmg > 0.0 {
            if h.crit {
                run.trigger_events |= super::gems::Trigger::Crit.bit();
            }
            if en.boss {
                run.trigger_events |= super::gems::Trigger::BossHit.bit();
            }
            if h.life_on_hit > 0.0 && run.dead_t.is_none() {
                run.hp = (run.hp + h.life_on_hit + max_hp * 0.004).min(max_hp);
            }
            en.hp -= dmg;
            run.damage_done += f64::from(dmg);
            fx.number(e, dmg, h.crit, h.color);
            if let Effect::Drain(frac) = h.effect {
                let max = run.stats().max_hp;
                run.hp = (run.hp + dmg * frac).min(max);
            }
            if h.leech_frac > 0.0 {
                let max = run.stats().max_hp;
                run.hp = (run.hp + (max * h.leech_frac).min(dmg * 0.25)).min(max);
            }
            // Local mod: gear leech, capped at 4% of max life per hit.
            if leech > 0.0 && run.dead_t.is_none() {
                run.hp = (run.hp + (dmg * leech).min(max_hp * 0.04)).min(max_hp);
            }
        }
        if h.dot > 0.0 && h.dot_dur > 0.0 {
            if en.dots.len() >= 6 {
                en.dots.remove(0);
            }
            en.dots.push(enemies::Dot {
                dps: h.dot,
                left: h.dot_dur,
                tick: 1.0,
            });
        }
        let boss = en.boss;
        match h.effect {
            Effect::Slow(m, t) => {
                let m = if boss { m.max(0.75) } else { m };
                en.slow = if en.slow_t > 0.0 { en.slow.min(m) } else { m };
                en.slow_t = en.slow_t.max(t);
            }
            Effect::Root(t) => en.root_t = en.root_t.max(if boss { t * 0.3 } else { t }),
            Effect::Stun(t) => en.stun_t = en.stun_t.max(if boss { t * 0.3 } else { t }),
            Effect::Fear(t) if !boss => en.fear_t = en.fear_t.max(t),
            Effect::Weaken(m, t) => {
                en.weaken = m;
                en.weaken_t = t;
            }
            _ => {}
        }
        if h.mark != 0 {
            marks.add(h.mark, h.mark_dur);
        }
        if en.hp <= 0.0 {
            kill(&mut commands, &mut run, e, tf.translation, &mut en);
            units::kill_unit(&mut store);
            marks.clear();
        }
        marks.flush(e, guid.0, &mut store, &mut fields);
    }

    // The over-time ticks, once a second each.
    for (e, guid, tf, mut en, mut store, mut marks) in &mut enemies {
        if en.dead || en.dots.is_empty() {
            continue;
        }
        let mut dealt = 0.0;
        for d in &mut en.dots {
            d.left -= dt;
            d.tick -= dt;
            if d.tick <= 0.0 {
                d.tick += 1.0;
                dealt += d.dps;
            }
        }
        en.dots.retain(|d| d.left > 0.0);
        if dealt > 0.0 {
            en.hp -= dealt;
            run.damage_done += f64::from(dealt);
            fx.number(e, dealt, false, COLOR_SPELL);
            if en.hp <= 0.0 {
                kill(&mut commands, &mut run, e, tf.translation, &mut en);
                units::kill_unit(&mut store);
                marks.clear();
                marks.flush(e, guid.0, &mut store, &mut fields);
            }
        }
    }
}
