//! Local mod: events on the road (VISION.md §8.14-8.16): shrines that grant timed buffs, the
//! Rampage kill streak that pays bonus experience, and strongboxes that release two waves of
//! monsters before spilling boss-grade loot. Everything is planned from the road's groups
//! (`Spawner::packs`) when a road tier is seeded, and streamed in near the hero like the groups.

use benilla_world::collision::WorldCollision;
use benilla_world::world_point::WorldPoint;
use bevy::prelude::*;

use super::data;
use super::enemies::{Enemy, Loot, Spawner};
use super::hero::Hero;
use super::hud::HudFont;
use super::units::{self, flat};
use super::{AreaMode, Phase, Rng, Run, RunEntity, Selection, Stats};

// ---- Shrines (§8.14) ----

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ShrineKind {
    Fury,
    Haste,
    Titans,
    Fortune,
    Renewal,
}

pub(super) const SHRINES: [ShrineKind; 5] = [
    ShrineKind::Fury,
    ShrineKind::Haste,
    ShrineKind::Titans,
    ShrineKind::Fortune,
    ShrineKind::Renewal,
];

impl ShrineKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fury => "Shrine of Fury",
            Self::Haste => "Shrine of Haste",
            Self::Titans => "Shrine of the Titans",
            Self::Fortune => "Shrine of Fortune",
            Self::Renewal => "Shrine of Renewal",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Self::Fury => "+40% damage for 20 s",
            Self::Haste => "+30% cast speed and +20% move speed for 20 s",
            Self::Titans => "+60% area of effect for 20 s",
            Self::Fortune => "+100% magic find and gold for 30 s",
            Self::Renewal => "full health and full potions",
        }
    }
    /// Seconds the buff lasts (0 for an instant shrine).
    pub fn secs(self) -> f32 {
        match self {
            Self::Fortune => 30.0,
            Self::Renewal => 0.0,
            _ => 20.0,
        }
    }
    /// The slot in `Run::shrine_t` (timed shrines only).
    fn slot(self) -> Option<usize> {
        match self {
            Self::Fury => Some(0),
            Self::Haste => Some(1),
            Self::Titans => Some(2),
            Self::Fortune => Some(3),
            Self::Renewal => None,
        }
    }
}

/// Active shrine and Rampage bonuses (called near the end of `Run::stats`).
pub(super) fn apply(s: &mut Stats, run: &Run) {
    let t = &run.shrine_t;
    if t[0] > 0.0 {
        s.might *= 1.40;
    }
    if t[1] > 0.0 {
        s.haste += 0.30;
        s.speed *= 1.20;
    }
    if t[2] > 0.0 {
        s.area += 0.60;
    }
    if t[3] > 0.0 {
        s.magic_find += 1.0;
        s.gold_find += 1.0;
    }
    if run.streak >= 25 && run.streak_t > 0.0 {
        s.speed *= 1.10;
    }
}

/// Take a shrine: start its buff (or heal), and say so.
pub(super) fn take_shrine(run: &mut Run, kind: ShrineKind) {
    match kind.slot() {
        Some(k) => run.shrine_t[k] = kind.secs(),
        None => {
            run.hp = run.stats().max_hp;
            run.potion_charges = super::potions::full_for(&run.potion_mods);
        }
    }
    run.banner = Some((format!("{}: {}", kind.name(), kind.blurb()), 3.0));
    run.version += 1;
}

// ---- Rampage (§8.15) ----

/// Seconds a streak survives without a kill.
pub(super) const STREAK_WINDOW: f32 = 3.0;

/// A kill extends the streak (called from the kill path in `abilities::apply_hits`).
pub(super) fn on_kill(run: &mut Run) {
    run.streak = if run.streak_t > 0.0 { run.streak + 1 } else { 1 };
    run.streak_t = STREAK_WINDOW;
}

/// The name and bonus experience of a finished streak, if it earns one.
pub(super) fn streak_reward(n: u32) -> Option<(&'static str, f32)> {
    let name = match n {
        0..=9 => return None,
        10..=24 => "Rampage",
        25..=49 => "Slaughter",
        50..=99 => "Massacre",
        _ => "Annihilation",
    };
    Some((name, (n as f32).powf(1.3) * 2.0))
}

/// Timers: shrine buffs run down, and a streak that times out pays its bonus.
pub(super) fn tick_streak_and_shrines(time: Res<Time>, mut run: ResMut<Run>) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for t in &mut run.shrine_t {
        *t = (*t - dt).max(0.0);
    }
    if run.streak_t > 0.0 {
        run.streak_t -= dt;
        if run.streak_t <= 0.0 {
            let n = run.streak;
            run.streak = 0;
            run.streak_t = 0.0;
            if let Some((name, xp)) = streak_reward(n) {
                let penalty = super::balance::xp_penalty(run.level, super::balance::area_level(run.tier));
                let xp = xp * data::XP_RATE * run.stats().growth * penalty;
                run.xp += xp;
                run.grant_skill_xp(xp);
                run.banner = Some((format!("{name}! {n} kills: +{xp:.0} experience"), 3.0));
            }
        }
    }
}

// ---- Strongboxes (§8.16) ----

/// Camp ids for strongbox waves, far above the road's own.
const BOX_CAMP_BASE: u32 = 1_000_000;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum BoxState {
    Closed,
    /// Opened: `n` waves sent so far, seconds to the next.
    Waves(u8, f32),
    Done,
}

pub(super) struct ShrineSpot {
    pub pos: Vec3,
    pub kind: ShrineKind,
    pub used: bool,
    pub entity: Option<Entity>,
}

pub(super) struct BoxSpot {
    pub pos: Vec3,
    pub state: BoxState,
    pub entity: Option<Entity>,
}

#[derive(Resource, Default)]
pub(super) struct RoadEvents {
    /// The road these were planned for: `(stage, tier)`.
    key: Option<(usize, u32)>,
    pub shrines: Vec<ShrineSpot>,
    pub boxes: Vec<BoxSpot>,
}

/// Which groups host a shrine or a strongbox: every 11th group a shrine (cycling the kinds),
/// every 19th a strongbox; never both.
pub(super) fn plan(packs: &[Vec3]) -> (Vec<(Vec3, ShrineKind)>, Vec<Vec3>) {
    let mut shrines = Vec::new();
    let mut boxes = Vec::new();
    for (i, &p) in packs.iter().enumerate() {
        if i % 11 == 5 {
            shrines.push((p, SHRINES[(i / 11) % SHRINES.len()]));
        } else if i % 19 == 12 {
            boxes.push(p);
        }
    }
    (shrines, boxes)
}

/// Plan, stream in, and run the shrines and strongboxes of the current road.
#[allow(clippy::too_many_arguments)]
pub(super) fn road_events(
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    (mut run, mut rng, selection): (ResMut<Run>, ResMut<Rng>, Res<Selection>),
    spawner: Res<Spawner>,
    mut ev: ResMut<RoadEvents>,
    world: WorldPoint,
    collision: WorldCollision,
    hero: Query<&Transform, With<Hero>>,
    enemies: Query<&Enemy>,
    mut loot: MessageWriter<Loot>,
) {
    let stage = selection.stage.min(data::MAPS.len() - 1);
    let key = (stage, run.tier);
    // A new road (or a new tier): forget the old events and plan from the new groups.
    if run.road_seeded && !spawner.packs.is_empty() && ev.key != Some(key) {
        for e in ev.shrines.iter().filter_map(|s| s.entity).chain(ev.boxes.iter().filter_map(|b| b.entity)) {
            commands.entity(e).despawn();
        }
        let packs: Vec<Vec3> = spawner.packs.iter().map(|p| p.pos).collect();
        let (shrines, boxes) = plan(&packs);
        ev.shrines = shrines
            .into_iter()
            .map(|(pos, kind)| ShrineSpot { pos, kind, used: false, entity: None })
            .collect();
        ev.boxes = boxes
            .into_iter()
            .map(|pos| BoxSpot { pos, state: BoxState::Closed, entity: None })
            .collect();
        ev.key = Some(key);
    }
    if !matches!(run.area, AreaMode::Road { .. }) || *phase.get() != Phase::Playing {
        return;
    }
    let Ok(htf) = hero.single() else { return };
    let hpos = htf.translation;
    let ev = &mut *ev;

    // Stream in what is near, on dry open ground beside the group's spot.
    for s in ev.shrines.iter_mut().filter(|s| s.entity.is_none() && !s.used) {
        if flat(s.pos - hpos).length() > 85.0 {
            continue;
        }
        let Some(at) = super::enemies::clear_ground_spot(&collision, &world, s.pos + Vec3::X * 3.0, 1.0)
            .or_else(|| super::enemies::clear_ground_spot(&collision, &world, s.pos, 1.0))
        else {
            continue;
        };
        s.pos = at;
        let e = units::spawn_prop(&mut commands, run.guid(), SHRINE_DISPLAY, 0.07, at, 0.0);
        commands.entity(e).insert(RunEntity);
        s.entity = Some(e);
    }
    for b in ev.boxes.iter_mut().filter(|b| b.entity.is_none() && b.state != BoxState::Done) {
        if flat(b.pos - hpos).length() > 85.0 {
            continue;
        }
        let Some(at) = super::enemies::clear_ground_spot(&collision, &world, b.pos - Vec3::X * 3.0, 1.0)
            .or_else(|| super::enemies::clear_ground_spot(&collision, &world, b.pos, 1.0))
        else {
            continue;
        };
        b.pos = at;
        let e = units::spawn_prop(&mut commands, run.guid(), BOX_DISPLAY, 1.3, at, 0.0);
        commands.entity(e).insert(RunEntity);
        b.entity = Some(e);
    }

    // Shrines are taken by walking over them: no key, so a fight is never interrupted.
    for s in ev.shrines.iter_mut().filter(|s| !s.used && s.entity.is_some()) {
        if flat(s.pos - hpos).length() <= 2.5 {
            s.used = true;
            if let Some(e) = s.entity.take() {
                commands.entity(e).despawn();
            }
            take_shrine(&mut run, s.kind);
        }
    }

    // Strongboxes: E beside a closed box opens it; two waves, then the loot.
    let dt = time.delta_secs();
    let roster = data::roster(stage);
    for (k, b) in ev.boxes.iter_mut().enumerate() {
        let camp = BOX_CAMP_BASE + k as u32;
        match b.state {
            BoxState::Closed => {
                if b.entity.is_some()
                    && flat(b.pos - hpos).length() <= 3.5
                    && keys.just_pressed(KeyCode::KeyE)
                {
                    b.state = BoxState::Waves(0, 0.0);
                    run.banner = Some(("The strongbox is trapped! Survive two waves.".into(), 3.0));
                } else if b.entity.is_some() && flat(b.pos - hpos).length() <= 3.5 && run.banner.is_none() {
                    run.banner = Some(("[E] Open the strongbox (a fight, then loot)".into(), 1.0));
                }
            }
            BoxState::Waves(n, t) => {
                let t = t - dt;
                if n < 2 && t <= 0.0 {
                    // Local mod (VISION 8.26): one more monster per wave each cycle (Nightmare +1...).
                    let cycle = (run.tier.saturating_sub(1) / 6) as usize;
                    let count = if n == 0 { 6 } else { 8 } + cycle;
                    let pool = data::wave_pool(super::enemies::map_clock(&run), roster.enemies.len());
                    let champ_at = rng.index(count);
                    for m in 0..count {
                        let a = m as f32 / count as f32 * std::f32::consts::TAU + rng.range(0.0, 0.4);
                        let raw = b.pos + Vec3::new(a.cos(), 0.0, a.sin()) * rng.range(4.0, 7.0);
                        let at = super::enemies::clear_ground_spot(&collision, &world, raw, 0.8).unwrap_or(raw);
                        let def = &roster.enemies[pool[rng.index(pool.len())]];
                        let champion = if m == champ_at {
                            1 + rng.index(super::enemies::CHAMPION_AFFIXES.len()) as u8
                        } else {
                            0
                        };
                        super::enemies::spawn_enemy_ex(
                            &mut commands, &mut run, def, at, hpos, false, camp, champion, false, 1.0,
                        );
                    }
                    b.state = BoxState::Waves(n + 1, 2.0);
                } else if n >= 2 && t <= -0.5 {
                    // Give the second wave a moment to appear before counting the dead.
                    let alive = enemies.iter().any(|e| e.camp == camp && !e.dead);
                    if !alive {
                        b.state = BoxState::Done;
                        for _ in 0..2 {
                            loot.write(Loot { pos: b.pos, xp: 20, boss: true, area_boss: false, champion: true, volatile: 0.0 });
                        }
                        if let Some(e) = b.entity.take() {
                            commands.entity(e).despawn();
                        }
                        run.banner = Some(("The strongbox spills its treasure!".into(), 3.0));
                    } else {
                        b.state = BoxState::Waves(n, t);
                    }
                } else {
                    b.state = BoxState::Waves(n, t);
                }
            }
            BoxState::Done => {}
        }
    }
}

/// The shrine: a small arcane portal (the town's Map Portal art, scaled down).
const SHRINE_DISPLAY: u32 = 1167;
/// The strongbox: `TreasureChest01`.
const BOX_DISPLAY: u32 = 259;

// ---- Burning ground: the road boss's pools (§8.17) ----

/// Spots the boss has marked this frame (pushed by `enemies::move_enemies` and `boss_twists`).
#[derive(Resource, Default)]
pub(super) struct PoolRequests(pub Vec<PoolReq>);

/// Local mod (VISION 9.1): one marked spot: a burning pool (warns, then burns, hurting each
/// half second) or a burst (warns, then hits once: bombs, the burrow).
#[derive(Clone, Copy, Debug)]
pub(super) struct PoolReq {
    pub pos: Vec3,
    /// A burning pool's hit per second, or a burst's one hit.
    pub damage: f32,
    pub radius: f32,
    pub warn: f32,
    /// Seconds of burning; 0 makes it a burst.
    pub burn: f32,
    pub how: &'static str,
}

impl PoolReq {
    /// The boss's Rain of Fire pool.
    pub(super) fn fire(pos: Vec3, damage: f32) -> Self {
        Self { pos, damage, radius: POOL_RADIUS, warn: 1.5, burn: 5.0, how: "fire" }
    }

    /// A single burst after `warn` seconds.
    pub(super) fn burst(pos: Vec3, damage: f32, radius: f32, warn: f32, how: &'static str) -> Self {
        Self { pos, damage, radius, warn, burn: 0.0, how }
    }
}

#[derive(Component)]
pub(super) struct BurningGround {
    /// Seconds of warning left (the fire falls, it does not hurt yet), then seconds of burning.
    grow: f32,
    left: f32,
    tick: f32,
    damage: f32,
    radius: f32,
    how: &'static str,
    visual: Entity,
}

/// Rain of Fire's visual marks each pool; after 1.5 s of warning it burns for 5 s.
pub const POOL_SPELL: u32 = 5740;
pub const POOL_RADIUS: f32 = 3.0;

pub(super) fn burning_ground(
    mut commands: Commands,
    time: Res<Time>,
    mut requests: ResMut<PoolRequests>,
    twists: Res<super::boss_twists::ActiveTwists>,
    mut run: ResMut<Run>,
    hero: Query<&Transform, With<Hero>>,
    mut pools: Query<(Entity, &Transform, &mut BurningGround)>,
) {
    for mut req in requests.0.drain(..) {
        // Local mod (VISION 9.1): the Eruption's pools are wider and burn twice as long.
        if req.how == "fire" && twists.has(super::boss_twists::ERUPTION) {
            req.radius *= 1.5;
            req.burn = 10.0;
        }
        let visual = units::spawn_area_object(&mut commands, run.guid(), POOL_SPELL, req.radius, req.pos);
        commands.entity(visual).insert(RunEntity);
        commands.spawn((
            Transform::from_translation(req.pos),
            BurningGround {
                grow: req.warn,
                left: req.burn,
                tick: 0.0,
                damage: req.damage,
                radius: req.radius,
                how: req.how,
                visual,
            },
            RunEntity,
        ));
    }
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let hpos = hero.single().map(|t| t.translation).ok();
    for (e, tf, mut pool) in &mut pools {
        if pool.grow > 0.0 {
            pool.grow -= dt;
            continue;
        }
        if pool.left <= 0.0 {
            // A burst: one hit on whoever is still inside, then gone.
            if hpos.is_some_and(|h| flat(h - tf.translation).length() <= pool.radius) {
                super::hero::hurt_hero_by(&mut run, pool.damage, "the boss", pool.how);
            }
            commands.entity(pool.visual).despawn();
            commands.entity(e).despawn();
            continue;
        }
        pool.left -= dt;
        pool.tick -= dt;
        if pool.tick <= 0.0 {
            pool.tick = 0.5;
            if hpos.is_some_and(|h| flat(h - tf.translation).length() <= pool.radius) {
                // One boss hit per second while standing in it.
                super::hero::hurt_hero_by(&mut run, pool.damage * 0.5, "the boss", pool.how);
            }
        }
        if pool.left <= 0.0 {
            commands.entity(pool.visual).despawn();
            commands.entity(e).despawn();
        }
    }
}

// ---- HUD: the streak counter and the shrine timers ----

#[derive(Component)]
pub(super) struct EventsText;

pub(super) fn events_hud(
    mut commands: Commands,
    font: Option<Res<HudFont>>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    mut text: Query<(&mut Text, &mut Visibility), With<EventsText>>,
) {
    let mut parts = Vec::new();
    if run.streak >= 5 && run.streak_t > 0.0 {
        parts.push(format!("Rampage x{}", run.streak));
    }
    if run.venom > 0 {
        parts.push(format!("Venom x{} {:.0}s", run.venom, run.venom_t.max(0.0)));
    }
    for (k, t) in run.shrine_t.iter().enumerate() {
        if *t > 0.0 {
            let name = match k {
                0 => "Fury",
                1 => "Haste",
                2 => "Titans",
                _ => "Fortune",
            };
            parts.push(format!("{name} {t:.0}s"));
        }
    }
    let line = parts.join("     ");
    let show = *phase.get() == Phase::Playing && !line.is_empty();
    match text.single_mut() {
        Ok((mut t, mut v)) => {
            if **t != line {
                **t = line;
            }
            let want = if show { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
        Err(_) => {
            let Some(font) = font else { return };
            commands.spawn((
                EventsText,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(96.0),
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                Visibility::Hidden,
                GlobalZIndex(6),
                super::hud::centered_bundle(&font.0, line, 18.0, Color::srgb(1.0, 0.6, 0.2)),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_spreads_shrines_and_boxes_without_overlap() {
        let packs: Vec<Vec3> = (0..120).map(|i| Vec3::new(i as f32 * 11.0, 0.0, 0.0)).collect();
        let (shrines, boxes) = plan(&packs);
        assert_eq!(shrines.len(), 11);
        assert!(boxes.len() >= 5);
        assert!(shrines.iter().all(|(p, _)| !boxes.contains(p)));
        let kinds: std::collections::HashSet<_> = shrines.iter().map(|s| s.1.name()).collect();
        assert_eq!(kinds.len(), SHRINES.len(), "every kind shows up on a long road");
    }

    #[test]
    fn streaks_and_shrines_feed_the_stats() {
        assert!(streak_reward(9).is_none());
        assert_eq!(streak_reward(10).unwrap().0, "Rampage");
        assert_eq!(streak_reward(60).unwrap().0, "Massacre");
        assert!(streak_reward(100).unwrap().1 > streak_reward(50).unwrap().1 * 2.0);
        let mut run = Run::default();
        on_kill(&mut run);
        on_kill(&mut run);
        assert_eq!(run.streak, 2);
        let base = run.stats();
        take_shrine(&mut run, ShrineKind::Fury);
        assert!(run.stats().might > base.might * 1.39);
        run.hp = 1.0;
        take_shrine(&mut run, ShrineKind::Renewal);
        assert_eq!(run.hp, run.stats().max_hp);
    }
}
