//! The camps: packs standing guard around the battleground that wake when the hero comes near,
//! the chase, contact damage, death, and the experience, gold and food the dead leave.

use std::collections::HashMap;

use avian3d::prelude::Collider;
use benilla_world::collision::WorldCollision;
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
    /// Local mod: champion affix (0 none), see [`CHAMPION_AFFIXES`].
    pub champion: u8,
    /// Local mod: the road's end boss; only its death opens the exit portal (elite pack leaders
    /// share the `boss` flag for their toughness, not for this).
    pub area_boss: bool,
    /// The camp this enemy guards; a camp wakes together.
    pub camp: u32,
    /// Where it stands guard, and walks back to when the hero gets away.
    pub home: Vec3,
    /// Awake and hunting the hero; asleep, it holds its ground.
    pub aggro: bool,
    /// Local mod: obstacle-steering sign (`-1.0` left, `+1.0` right, `0.0` straight).
    pub steer: f32,
    /// Local mod: seconds remaining on the current obstacle-steering turn.
    pub steer_t: f32,
    /// Local mod: bosses and elites slam: seconds to the next slam, and the wind-up left.
    pub slam_t: f32,
    pub windup_t: f32,
    /// Local mod (VISION 8.17): the road boss's charge (seconds to the next, wind-up left, rush
    /// left, rush direction), its burning-ground timer, and whether it has enraged.
    pub charge_t: f32,
    pub charge_wind: f32,
    pub charging: f32,
    pub charge_dir: Vec3,
    pub pool_t: f32,
    pub enraged: bool,
    /// Local mod (VISION 9.1, `boss_twists`): the twist timers (bombs, mends), a running mend and
    /// the life it last saw, a running burrow with its exit spot, and the burrows done.
    pub twist_t: f32,
    pub mend_t: f32,
    pub mend: f32,
    pub mend_hp: f32,
    pub burrow: f32,
    pub burrow_to: Vec3,
    pub burrows: u8,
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

/// Local mod: one monster pack placed along the long combat highway, streamed in as the hero nears.
#[derive(Clone, Debug)]
pub(super) struct RoadPack {
    pub pos: Vec3,
    pub count: usize,
    pub elite: bool,
    pub spawned: bool,
    pub camp_id: Option<u32>,
    pub cleared: bool,
    /// Local mod (VISION 8.3): a blob of weak monsters (PoE white-mob swarm).
    pub blob: bool,
}

/// Local mod (VISION 8.3): one planned group along the road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GroupPlan {
    /// Yards from the road's start.
    pub at: f32,
    /// Sideways offset across the road, in yards.
    pub lateral: f32,
    pub count: usize,
    pub elite: bool,
    pub blob: bool,
}

/// How far from the start the first group stands, and the quiet ground left before the boss.
const ROAD_LEAD_IN: f32 = 22.0;
const ROAD_BOSS_GAP: f32 = 35.0;
/// Health of a blob monster: many weak bodies, about the same total as a normal group.
pub(super) const BLOB_HP: f32 = 0.45;

/// Local mod (VISION 8.3, ch. 10): the continuous PoE-style flow of groups along a road `len`
/// yards long. At full density (tier 6 and up) groups are 8-14 yd apart and 4-8 strong, every 6th a
/// blob of 10-14; tier 1 starts gentle (2-4 strong, 14-22 yd apart, blobs of 5-7) and the numbers
/// grow evenly over the first six tiers. Every 15th group is elite; a 30-40 yd breather follows
/// every 12 groups (fight, breathe, loot).
pub(super) fn plan_groups(len: f32, extra: usize, tier: u32, rng: &mut Rng) -> Vec<GroupPlan> {
    let f = (tier.saturating_sub(1) as f32 / 5.0).min(1.0);
    let lerp = |a: f32, b: f32| a + (b - a) * f;
    let (size_lo, size_span) = (lerp(2.0, 4.0).round() as usize, lerp(3.0, 5.0).round() as usize);
    let (blob_lo, blob_span) = (lerp(5.0, 10.0).round() as usize, lerp(3.0, 5.0).round() as usize);
    let (gap_lo, gap_hi) = (lerp(14.0, 8.0), lerp(22.0, 14.0));
    let mut out = Vec::new();
    let mut d = ROAD_LEAD_IN;
    let end = (len - ROAD_BOSS_GAP).max(ROAD_LEAD_IN);
    let mut n = 0usize;
    while d < end {
        n += 1;
        let elite = n % 15 == 0;
        let blob = !elite && n % 6 == 0;
        let count = if elite {
            5
        } else if blob {
            blob_lo + rng.index(blob_span)
        } else {
            size_lo + rng.index(size_span)
        } + extra;
        out.push(GroupPlan {
            at: d,
            lateral: rng.range(-9.0, 9.0),
            count,
            elite,
            blob,
        });
        d += rng.range(gap_lo, gap_hi);
        if n % 12 == 0 {
            d += rng.range(30.0, 40.0);
        }
    }
    out
}

#[derive(Resource, Default)]
pub(super) struct Spawner {
    timer: f32,
    camps: Vec<Camp>,
    next_camp: u32,
    /// Local mod: queued by the Dev/Admin panel to spawn a boss camp immediately.
    boss_request: bool,
    /// Local mod: 60-80 highway packs sampled along the road, streamed within 85 yd of hero.
    pub packs: Vec<RoadPack>,
    pub boss_pos: Vec3,
    pub boss_spawned: bool,
    /// Local mod: the area boss has called its reinforcements.
    pub boss_summoned: bool,
    /// Local mod (VISION 9.1): the Pack Leader's calls made so far.
    pub boss_calls: u8,
}

impl Spawner {
    /// Local mod: clear tracked camps and reset spawn timer so fresh packs spawn on the next tick.
    pub(super) fn clear_camps(&mut self) {
        self.camps.clear();
        self.packs.clear();
        self.boss_spawned = false;
        self.timer = 0.0;
    }

    /// Local mod: queue a boss camp spawn immediately.
    pub(super) fn request_boss(&mut self) {
        self.boss_request = true;
        self.timer = 0.0;
    }
}

/// Local mod: monster level after applying tier scaling (+2 levels per tier) and Dev/Admin offset.
pub(super) fn effective_level_for_run(base: u32, run: &Run) -> u32 {
    let tier_off = (run.tier.saturating_sub(1) as i32) * 2;
    effective_level(base, run.monster_level_offset + tier_off)
}

/// Local mod: HP and damage multiplier for the current run's tier + Dev/Admin offset.
pub(super) fn run_stat_mult(run: &Run) -> f32 {
    let tier_off = (run.tier.saturating_sub(1) as i32) * 2;
    level_stat_mult(run.monster_level_offset + tier_off)
}

/// Local mod: monster level after applying the Dev/Admin level offset.
pub(super) fn effective_level(base: u32, offset: i32) -> u32 {
    (base as i32 + offset).clamp(1, 99) as u32
}

/// Local mod: HP and damage multiplier from the Dev/Admin monster level offset (+12% per level).
pub(super) fn level_stat_mult(offset: i32) -> f32 {
    1.12_f32.powi(offset.clamp(-20, 40))
}

/// A pack standing guard somewhere in the battleground.
struct Camp {
    id: u32,
    _pos: Vec3,
}

/// An enemy died here, worth this much.
#[derive(Message, Clone, Copy)]
pub(super) struct Loot {
    pub pos: Vec3,
    pub xp: u32,
    pub boss: bool,
    /// Local mod (VISION 8.22): the map's own boss (signature uniques).
    pub area_boss: bool,
    /// Local mod: a champion's kill, worth better loot.
    pub champion: bool,
    /// Local mod: a Volatile champion's death burst damage (0 for none).
    pub volatile: f32,
}

#[derive(Clone, Copy)]
pub(super) enum GemKind {
    Xp(u32),
    Heal(f32),
    Gold(u32),
    /// Local mod: a crafting orb, by [`super::forge::ORB_NAMES`] index.
    Orb(u8),
    /// Local mod (VISION 8.11): an alchemical reagent; the seed picks the potion and its mod.
    Reagent(u8),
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
        // A big purple wisp: an orb is worth the detour.
        GemKind::Orb(_) => (1307, 2.2),
        // A big green wisp: alchemy for the potion belt.
        GemKind::Reagent(_) => (1267, 2.2),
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

/// Local mod: champion pack affixes, PoE's magic monsters. `(name, hp, damage, speed, size)`.
pub(super) const CHAMPION_AFFIXES: [(&str, f32, f32, f32, f32); 7] = [
    ("Swift", 1.2, 1.0, 1.5, 1.1),
    ("Brutal", 1.3, 1.7, 1.0, 1.15),
    ("Armored", 2.2, 1.0, 0.95, 1.15),
    ("Giant", 1.7, 1.3, 0.85, 1.4),
    ("Frenzied", 1.3, 1.3, 1.25, 1.1),
    // Local mod: two affixes that change how a pack is fought, not just its numbers.
    ("Volatile", 1.2, 1.1, 1.0, 1.1),
    ("Vampiric", 1.4, 1.15, 1.0, 1.1),
];
/// Local mod: a Volatile champion bursts a moment after it dies (2x its hit, 3.5 yd).
pub(super) const VOLATILE: u8 = 6;
/// Local mod: a Vampiric champion heals 4% of its life with every blow that lands.
pub(super) const VAMPIRIC: u8 = 7;

/// The wake banner's advice for a champion pack.
pub(super) fn champion_hint(champion: u8) -> &'static str {
    match champion {
        VOLATILE => "they explode on death: step away from the corpses",
        VAMPIRIC => "their blows heal them: burst them down",
        _ => "double XP, better loot",
    }
}

/// Local mod: PoE-style map modifiers for road tiers 2 and up: `(name, monster hp, damage, speed,
/// extra pack members, magic find)`. Each one makes the road harder and its loot better.
pub(super) const TIER_MODS: [(&str, f32, f32, f32, usize, f32); 6] = [
    ("Swift", 1.0, 1.0, 1.3, 0, 0.15),
    ("Brutal", 1.0, 1.4, 1.0, 0, 0.20),
    ("Hardy", 1.5, 1.0, 1.0, 0, 0.20),
    ("Swarming", 1.0, 1.0, 1.0, 2, 0.25),
    ("Rich", 1.15, 1.15, 1.0, 0, 0.45),
    ("Savage", 1.25, 1.25, 1.1, 1, 0.35),
];

/// Local mod: the modifiers of a road tier: none on tier 1, one from tier 2, another every three
/// tiers after, picked from the tier number so a tier always reads the same.
pub(super) fn tier_mods(tier: u32) -> Vec<usize> {
    let n = if tier <= 1 { 0 } else { (1 + (tier as usize - 2) / 3).min(3) };
    let mut out = Vec::with_capacity(n);
    let mut seed = u64::from(tier).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    while out.len() < n {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let k = (seed % TIER_MODS.len() as u64) as usize;
        if !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

/// Local mod (VISION 8.19): the modifiers of the map being played: the tier's own, plus the one a
/// corruption added (if it is not already among them).
pub(super) fn map_mods(run: &Run) -> Vec<usize> {
    let mut out = tier_mods(run.tier);
    if let Some(c) = run.corruption.map(usize::from) {
        if c < TIER_MODS.len() && !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// Local mod (VISION 8.21): a monster's experience: champions double, and +8% per map tier above
/// the first, so levelling keeps pace in Nightmare, Hell and Torment.
pub(super) fn monster_xp(base: u32, champion: bool, tier: u32) -> u32 {
    let b = if champion { base * 2 } else { base };
    (b as f32 * (1.0 + 0.08 * tier.saturating_sub(1) as f32)).round() as u32
}

/// Local mod (VISION 8.26): the share of groups led by a champion: 20% at tier 1, +1.5% per tier,
/// at most 45%, so higher maps feel busier with named threats, not only tougher numbers.
pub(super) fn champion_share(tier: u32) -> f32 {
    (0.20 + 0.015 * tier.saturating_sub(1) as f32).min(0.45)
}

/// Extra magic find a corrupted map pays for its added danger.
pub(super) const CORRUPTION_MF: f32 = 0.30;

/// [`tier_effect`] for the map being played, corruption included.
pub(super) fn map_effect(run: &Run) -> (f32, f32, f32, usize, f32) {
    let mf = if run.corruption.is_some() { CORRUPTION_MF } else { 0.0 };
    let e = map_mods(run)
        .into_iter()
        .map(|k| TIER_MODS[k])
        .fold((1.0, 1.0, 1.0, 0, 0.0), |a, m| (a.0 * m.1, a.1 * m.2, a.2 * m.3, a.3 + m.4, a.4 + m.5));
    (e.0, e.1, e.2, e.3, e.4 + mf)
}

/// Local mod: the product of a tier's modifiers, `(hp, damage, speed, extra members, magic find)`.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn tier_effect(tier: u32) -> (f32, f32, f32, usize, f32) {
    tier_mods(tier)
        .into_iter()
        .map(|k| TIER_MODS[k])
        .fold((1.0, 1.0, 1.0, 0, 0.0), |a, m| (a.0 * m.1, a.1 * m.2, a.2 * m.3, a.3 + m.4, a.4 + m.5))
}

/// The data's damage and health were tuned for the old horde (hundreds of weak monsters at once);
/// each road monster must count for more. Local mod (VISION ch. 10): monsters now follow the
/// map's tier only (the hero-level catch-up is gone) and start sturdier, so an on-level hero
/// needs 3-4 hits, and an over-levelled one rightly blasts through (and earns little XP for it).
const DAMAGE_BUMP: f32 = 4.0;
const HP_BUMP: f32 = 7.0;

/// Local mod (VISION 8.18): the survivor game's run clock, now driven by the map tier instead of
/// the wall clock: monster health, damage and which monsters of the zone's roster appear follow
/// the map (tier 1 = the start of the old 15-minute run, tier 18 = its end), so an hour spent in
/// town or on easy maps never makes Elwynn harder.
pub(super) fn map_clock(run: &Run) -> f32 {
    (run.tier.max(1) - 1) as f32 / 17.0 * data::VICTORY_SECS
}

pub(super) fn champion_name(champion: u8) -> Option<&'static str> {
    CHAMPION_AFFIXES
        .get(usize::from(champion).checked_sub(1)?)
        .map(|a| a.0)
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
    spawn_enemy_ex(commands, run, def, pos, face, boss, camp, 0, false, 1.0);
}

/// [`spawn_enemy`] with a champion affix (`0` for none): tougher, bigger, worth double.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_enemy_ex(
    commands: &mut Commands,
    run: &mut Run,
    def: &'static EnemyDef,
    pos: Vec3,
    face: Vec3,
    boss: bool,
    camp: u32,
    champion: u8,
    area_boss: bool,
    hp_mult: f32,
) {
    let (_, c_hp, c_dmg, c_speed, c_size) = usize::from(champion)
        .checked_sub(1)
        .and_then(|i| CHAMPION_AFFIXES.get(i))
        .copied()
        .unwrap_or(("", 1.0, 1.0, 1.0, 1.0));
    let scale = data::hp_scale(map_clock(&run));
    let lv_mult = run_stat_mult(run);
    let level = effective_level_for_run(def.level, run);
    let serial = run.guid();
    let e = units::spawn_unit(
        commands,
        &UnitSpec {
            serial,
            display: def.display,
            scale: def.scale * c_size,
            level,
            faction: units::FACTION_MONSTER,
            bytes0: 1 << 8,
            weapons: &[],
            sheath: 0,
        },
        pos,
        yaw_toward(face - pos),
    );
    // Local mod: monsters keep pace with the hero (+10% health, +6% damage per hero level) and hit
    // a little harder overall, so a geared hero still has to respect a pack.
    let catch_hp = 1.0;
    let catch_dmg = DAMAGE_BUMP;
    let (t_hp, t_dmg, t_speed, _, _) = map_effect(run);
    let hp = def.hp * scale * lv_mult * c_hp * catch_hp * HP_BUMP * t_hp * hp_mult;
    commands.entity(e).insert((
        Enemy {
            def,
            hp,
            max_hp: hp,
            speed: def.speed * c_speed * t_speed,
            damage: def.damage * data::damage_scale(map_clock(&run)) * lv_mult * c_dmg * catch_dmg * t_dmg,
            radius: radius_for(def) * c_size,
            xp: monster_xp(def.xp, champion > 0, run.tier),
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
            champion,
            area_boss,
            camp,
            home: pos,
            aggro: false,
            steer: 0.0,
            steer_t: 0.0,
            slam_t: 5.0,
            windup_t: 0.0,
            charge_t: 6.0,
            charge_wind: 0.0,
            charging: 0.0,
            charge_dir: Vec3::ZERO,
            pool_t: 9.0,
            enraged: false,
            twist_t: 5.0,
            mend_t: 10.0,
            mend: 0.0,
            mend_hp: 0.0,
            burrow: 0.0,
            burrow_to: pos,
            burrows: 0,
        },
        Marks::debuffs(),
    ));
}

/// Local mod: check whether a candidate spawn spot is on open ground (not inside a tree trunk,
/// rock, fence, prop, or under a building roof) and return its grounded world position.
pub(super) fn clear_ground_spot(
    collision: &WorldCollision,
    world: &WorldPoint,
    p: Vec3,
    radius: f32,
) -> Option<Vec3> {
    let terrain_y = world.terrain_height_under(p)?;
    // Local mod: never in a lake or river (water over the ground by more than ankle depth).
    let wow = benilla_assets::coords::bevy_to_wow(Vec3::new(p.x, terrain_y, p.z));
    if let Some(surface) = world.water_surface_at(benilla_world::world_point::Subject::Player, wow) {
        if surface > terrain_y + 0.3 {
            return None;
        }
    }
    // Reject spots directly under a roof or on top of a tall boulder/wagon.
    let sky = Vec3::new(p.x, terrain_y + 10.0, p.z);
    if let Some(hit) = collision.ray_body(sky, Dir3::NEG_Y, 12.0) {
        let hit_y = sky.y - hit.distance;
        if hit_y > terrain_y + 1.5 {
            return None;
        }
    }
    let y = hero::surface_height_near(collision, world, p, terrain_y);
    // Reject spots overlapping a steep wall, tree trunk, fence, or crate at body height.
    let faces = collision.faces_near_body(
        Vec3::new(p.x, y + 1.1, p.z),
        Vec3::new(radius, 0.65, radius),
        4,
    );
    if faces.iter().any(|f| f.normal.y < hero::WALKABLE_COS) {
        return None;
    }
    Some(Vec3::new(p.x, y, p.z))
}

/// Local mod: choose left (`-1.0`) or right (`+1.0`) around a blocker using two short rays at ±55°.
fn pick_steer_side(collision: &WorldCollision, pos: Vec3, dir: Vec3, wall_normal: Vec3) -> f32 {
    const PROBE_DIST: f32 = 3.5;
    let angle = 55.0_f32.to_radians();
    let origin = pos + Vec3::Y * 1.1;
    let probe = |sign: f32| -> f32 {
        let rot = Quat::from_rotation_y(sign * angle) * dir;
        let Ok(ray_dir) = Dir3::new(flat(rot)) else {
            return 0.0;
        };
        collision
            .ray_body(origin, ray_dir, PROBE_DIST)
            .filter(|h| h.normal.y < hero::WALKABLE_COS)
            .map_or(PROBE_DIST, |h| h.distance)
    };
    let left_clear = probe(-1.0);
    let right_clear = probe(1.0);
    if (left_clear - right_clear).abs() > 0.35 {
        if right_clear > left_clear {
            1.0
        } else {
            -1.0
        }
    } else {
        // Tie-break: follow the wall tangent that turns least away from our travel direction.
        if dir.cross(wall_normal).y >= 0.0 {
            1.0
        } else {
            -1.0
        }
    }
}

/// Local mod: move one enemy horizontally by `disp` against world collision using a waist-high
/// sphere sweep, sliding along walls and setting a steer turn when blocked head-on.
/// Idle enemies (`disp` near zero) run zero spatial queries.
fn step_enemy_collision(
    collision: &WorldCollision,
    pos: Vec3,
    disp: Vec3,
    radius: f32,
    steer: &mut f32,
    steer_t: &mut f32,
) -> Vec3 {
    let disp_len = disp.length();
    if disp_len <= 1e-4 {
        return pos;
    }
    let col_r = (radius * 0.7).clamp(0.35, 1.0);
    let sphere = Collider::sphere(col_r);
    let lift = Vec3::Y * (col_r + 0.55);
    let Some(hit) = collision.cast_body(&sphere, pos + lift, disp, 0.02) else {
        return pos + disp;
    };
    if hit.normal1.y >= hero::WALKABLE_COS {
        return pos + disp;
    }
    let dir = disp / disp_len;
    let mut cur = pos + dir * hit.distance;
    let rem_frac = (1.0 - hit.distance / disp_len).clamp(0.0, 1.0);
    let rem = disp * rem_frac;
    let n = flat(hit.normal1).normalize_or_zero();
    let into = rem.dot(n);
    let slide = if into < 0.0 { rem - n * into } else { rem };
    if slide.length() > 1e-4 {
        match collision.cast_body(&sphere, cur + lift, slide, 0.02) {
            Some(h2) if h2.normal1.y < hero::WALKABLE_COS => {
                cur += slide.normalize() * h2.distance;
            }
            _ => cur += slide,
        }
    }
    // Head-on or steep glance against a blocker: commit to steering around it.
    if n != Vec3::ZERO && dir.dot(-n) > 0.35 {
        if *steer == 0.0 || *steer_t <= 0.0 {
            *steer = pick_steer_side(collision, cur, dir, n);
        }
        *steer_t = 0.8;
    }
    cur
}

/// Local mod: Town Sanctuary is peaceful; on the linear Road, seed the curated packs along the
/// waypoints plus the Boss guarding the end clearing once terrain colliders are attached.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_enemies(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    mut spawner: ResMut<Spawner>,
    selection: Res<Selection>,
    layouts: Res<super::layout::ZoneLayouts>,
    hero: Query<&Transform, With<Hero>>,
    enemies: Query<(&Enemy, &Transform)>,
    world: WorldPoint,
    collision: WorldCollision,
    twists: Res<super::boss_twists::ActiveTwists>,
) {
    let Ok(h) = hero.single() else { return };
    if run.dead_t.is_some() || matches!(run.area, super::AreaMode::Town) {
        return;
    }
    spawner.timer -= time.delta_secs();
    if spawner.timer > 0.0 && run.road_seeded && !spawner.boss_request {
        return;
    }
    spawner.timer = 0.5;
    let hpos = h.translation;
    let stage = selection.stage.min(data::MAPS.len() - 1);
    let map = &data::MAPS[stage];

    // A camp with nobody left standing is cleared.
    let mut alive: HashMap<u32, usize> = HashMap::new();
    for (e, _) in enemies.iter().filter(|(e, _)| !e.dead) {
        *alive.entry(e.camp).or_default() += 1;
    }
    let before = spawner.camps.len();
    spawner.camps.retain(|c| alive.contains_key(&c.id));
    if spawner.camps.len() < before && run.banner.is_none() {
        run.banner = Some(("Pack cleared!".into(), 2.0));
    }

    let roster = data::roster(stage);
    if roster.enemies.is_empty() {
        return;
    }

    // Mark any spawned highway packs whose monsters are all defeated as cleared.
    let mut newly_cleared = false;
    for pack in &mut spawner.packs {
        if pack.spawned && !pack.cleared {
            if let Some(cid) = pack.camp_id {
                if !alive.contains_key(&cid) {
                    pack.cleared = true;
                    newly_cleared = true;
                }
            }
        }
    }
    if newly_cleared && run.banner.is_none() {
        let done = spawner.packs.iter().filter(|p| p.cleared).count();
        let total = spawner.packs.len();
        run.banner = Some((format!("Pack cleared ({done}/{total})"), 1.6));
    }

    // Dev/Admin requested an extra boss pack near the hero.
    if std::mem::take(&mut spawner.boss_request) && !roster.bosses.is_empty() {
        let a = rng.range(0.0, std::f32::consts::TAU);
        let cand = hpos + Vec3::new(a.cos(), 0.0, a.sin()) * 16.0;
        let spot = clear_ground_spot(&collision, &world, cand, 1.2).unwrap_or(hpos);
        let id = spawner.next_camp;
        spawner.next_camp += 1;
        let def = &roster.bosses[(run.bosses as usize) % roster.bosses.len()];
        spawn_enemy(&mut commands, &mut run, def, spot, spot + Vec3::X, true, id);
        spawner.camps.push(Camp { id, _pos: spot });
        run.banner = Some((format!("{} appears nearby!", def.name), 3.0));
        return;
    }

    let Some(layout) = layouts.by_map.get(stage) else {
        return;
    };

    // First entry on this road tier: plan all 60-80 highway packs along the polyline without
    // spawning across distant unloaded ADTs upfront.
    if !run.road_seeded {
        let start_p = super::town::road_start_pos(stage, &layouts);
        let boss_p = super::town::boss_pos(stage, &layouts);
        if world.terrain_height_under(start_p).is_none() {
            return;
        }
        let road_pts: Vec<Vec3> = layout
            .effective_road_world(map.center)
            .into_iter()
            .map(units::wow_to_bevy)
            .collect();

        // Compute polyline cumulative lengths
        let mut seg_lens = Vec::with_capacity(road_pts.len());
        let mut cum = Vec::with_capacity(road_pts.len());
        let mut total_len = 0.0f32;
        cum.push(0.0);
        for w in road_pts.windows(2) {
            let l = flat(w[1] - w[0]).length().max(0.1);
            seg_lens.push(l);
            total_len += l;
            cum.push(total_len);
        }
        let sample_at = |d: f32| -> (Vec3, Vec3) {
            if road_pts.len() < 2 {
                return (start_p, Vec3::X);
            }
            let d = d.clamp(0.0, total_len);
            for (s, w) in road_pts.windows(2).enumerate() {
                let end = cum[s + 1];
                if d <= end || s + 2 == road_pts.len() {
                    let frac = ((d - cum[s]) / seg_lens[s]).clamp(0.0, 1.0);
                    let pos = w[0].lerp(w[1], frac);
                    let dir = flat(w[1] - w[0]).normalize_or(Vec3::X);
                    return (pos, dir);
                }
            }
            (boss_p, Vec3::X)
        };

        spawner.packs.clear();
        // Local mod (VISION 8.3): a continuous flow of groups instead of evenly spaced camps.
        // Local mod (VISION 11.2): the Pinnacle road holds no packs, only its boss.
        let plan = if run.pinnacle {
            Vec::new()
        } else {
            plan_groups(total_len, map_effect(&run).3, run.tier, &mut rng)
        };
        for g in plan {
            let (base, dir) = sample_at(g.at);
            let perp = Vec3::new(-dir.z, 0.0, dir.x);
            spawner.packs.push(RoadPack {
                pos: base + perp * g.lateral,
                count: g.count,
                elite: g.elite,
                spawned: false,
                camp_id: None,
                cleared: false,
                blob: g.blob,
            });
        }
        spawner.boss_pos = boss_p;
        spawner.boss_spawned = false;
        spawner.boss_summoned = false;
        spawner.boss_calls = 0;
        run.road_seeded = true;
        run.obj_par = super::objectives::par_secs(spawner.packs.len());
        run.road_boss_slain = false;
    }

    // Stream packs within 85 yd of the hero once their ground terrain is loaded.
    let pool = data::wave_pool(map_clock(&run), roster.enemies.len());
    let mut materialized = 0usize;
    let sp = &mut *spawner;
    for pack in &mut sp.packs {
        if pack.spawned || materialized >= 5 {
            continue;
        }
        if flat(pack.pos - hpos).length() > 85.0 {
            continue;
        }
        if world.terrain_height_under(pack.pos).is_none() {
            continue;
        }
        materialized += 1;
        // Local mod: the planned spot, else the nearest dry, open ground within ~14 yd of it.
        let planned = pack.pos;
        let center_p = std::iter::once(planned)
            .chain((1..=3).flat_map(|ring| {
                (0..8).map(move |k| {
                    let a = k as f32 * std::f32::consts::FRAC_PI_4 + ring as f32 * 0.4;
                    planned + Vec3::new(a.cos(), 0.0, a.sin()) * (ring as f32 * 4.5)
                })
            }))
            .find_map(|c| clear_ground_spot(&collision, &world, c, 1.2))
            .unwrap_or(Vec3::new(
                pack.pos.x,
                hero::surface_height_near(&collision, &world, pack.pos, hpos.y),
                pack.pos.z,
            ));
        let id = sp.next_camp;
        sp.next_camp += 1;
        // Local mod: elites always, other packs one time in five, roll a champion affix.
        let champion = if pack.elite || (!pack.blob && rng.f32() < champion_share(run.tier)) {
            1 + rng.index(CHAMPION_AFFIXES.len()) as u8
        } else {
            0
        };
        for m in 0..pack.count {
            let def = &roster.enemies[pool[rng.index(pool.len())]];
            let mut at = center_p;
            let mut out = Vec3::X;
            for attempt in 0..4 {
                let a = m as f32 / pack.count.max(1) as f32 * std::f32::consts::TAU
                    + rng.range(0.0, 0.5)
                    + attempt as f32 * 0.7;
                out = Vec3::new(a.cos(), 0.0, a.sin());
                // Blobs spread wider so a dozen bodies do not stand inside each other.
                let spread = if pack.blob { 6.5 } else { 4.2 };
                let raw = center_p + out * rng.range(1.5, spread);
                if let Some(clear) = clear_ground_spot(&collision, &world, raw, radius_for(def)) {
                    at = clear;
                    break;
                }
            }
            let leader = pack.elite && m == 0;
            let hp_mult = if pack.blob { BLOB_HP } else { 1.0 };
            spawn_enemy_ex(
                &mut commands, &mut run, def, at, at + out, leader, id, champion, false, hp_mult,
            );
        }
        pack.spawned = true;
        pack.camp_id = Some(id);
        sp.camps.push(Camp {
            id,
            _pos: center_p,
        });
    }

    // Local mod: the area boss calls four champions once, below half health.
    if !spawner.boss_summoned {
        let hurt = enemies
            .iter()
            .find(|(e, _)| e.area_boss && !e.dead && e.hp < e.max_hp * 0.5)
            .map(|(e, tf)| (e.def.name, e.camp, tf.translation));
        if let Some((name, camp, at)) = hurt {
            spawner.boss_summoned = true;
            let pool = data::wave_pool(map_clock(&run), roster.enemies.len());
            for k in 0..4 {
                let a = k as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
                let p = at + Vec3::new(a.cos(), 0.0, a.sin()) * 4.0;
                let p = clear_ground_spot(&collision, &world, p, 0.8).unwrap_or(p);
                let def = &roster.enemies[pool[rng.index(pool.len())]];
                let champion = 1 + rng.index(CHAMPION_AFFIXES.len()) as u8;
                spawn_enemy_ex(&mut commands, &mut run, def, p, hpos, false, camp, champion, false, 1.0);
            }
            run.banner = Some((format!("{name} calls for help!"), 2.5));
        }
    }

    // Local mod (VISION 9.1): the Pack Leader calls champion adds at 75% and 40% life.
    // The Pinnacle's Pack Leader phase is its first sixth of life: one call inside it.
    let calls: &[f32] = if run.pinnacle { &[0.92] } else { &super::boss_twists::CALLS };
    if twists.has(super::boss_twists::PACK_LEADER) && (spawner.boss_calls as usize) < calls.len() {
        let mark = calls[spawner.boss_calls as usize];
        let hurt = enemies
            .iter()
            .find(|(e, _)| e.area_boss && !e.dead && e.hp < e.max_hp * mark)
            .map(|(e, tf)| (e.def.name, e.camp, tf.translation));
        if let Some((name, camp, at)) = hurt {
            spawner.boss_calls += 1;
            let pool = data::wave_pool(map_clock(&run), roster.enemies.len());
            let n = 2 * super::boss_twists::waves(twists.cycle);
            for k in 0..n {
                let a = k as f32 * std::f32::consts::TAU / n as f32 + 1.1;
                let p = at + Vec3::new(a.cos(), 0.0, a.sin()) * 5.0;
                let p = clear_ground_spot(&collision, &world, p, 0.8).unwrap_or(p);
                let def = &roster.enemies[pool[rng.index(pool.len())]];
                let champion = 1 + rng.index(CHAMPION_AFFIXES.len()) as u8;
                spawn_enemy_ex(&mut commands, &mut run, def, p, hpos, false, camp, champion, false, 1.0);
            }
            run.banner = Some((format!("{name} howls for the pack!"), 2.5));
        }
    }

    // Stream the Area Boss + retinue when approaching the end of the highway.
    if !spawner.boss_spawned
        && !roster.bosses.is_empty()
        && flat(spawner.boss_pos - hpos).length() <= 90.0
        && world.terrain_height_under(spawner.boss_pos).is_some()
        && collision
            .ray_body(
                Vec3::new(
                    spawner.boss_pos.x,
                    world.terrain_height_under(spawner.boss_pos).unwrap_or(hpos.y) + 4.0,
                    spawner.boss_pos.z,
                ),
                Dir3::NEG_Y,
                12.0,
            )
            .is_some()
    {
        let bp = clear_ground_spot(&collision, &world, spawner.boss_pos, 1.5).unwrap_or(Vec3::new(
            spawner.boss_pos.x,
            hero::surface_height_near(&collision, &world, spawner.boss_pos, hpos.y),
            spawner.boss_pos.z,
        ));
        let id = spawner.next_camp;
        spawner.next_camp += 1;
        let bdef = &roster.bosses[(run.tier.saturating_sub(1) as usize) % roster.bosses.len()];
        spawn_enemy_ex(&mut commands, &mut run, bdef, bp, hpos, true, id, 0, true, 1.0);
        for i in 0..2 {
            let def = &roster.enemies[pool[rng.index(pool.len())]];
            let out = if i == 0 { Vec3::X * 3.2 } else { Vec3::Z * 3.2 };
            let gpos = clear_ground_spot(&collision, &world, bp + out, radius_for(def))
                .unwrap_or(bp + out);
            spawn_enemy(&mut commands, &mut run, def, gpos, hpos, false, id);
        }
        spawner.camps.push(Camp { id, _pos: bp });
        spawner.boss_spawned = true;
    }
}

/// The chase: toward the hero, steering around trees/fences/rocks, pushed apart from each other,
/// stopped by crowd control, and swinging when in reach.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn move_enemies(
    time: Res<Time>,
    mut run: ResMut<Run>,
    world: WorldPoint,
    collision: WorldCollision,
    hero: Query<(Entity, &Transform), (With<Hero>, Without<Enemy>)>,
    mut enemies: Query<(Entity, &mut Transform, &mut Enemy, &mut MovementState), Without<Hero>>,
    mut fx: Fx,
    mut hits: MessageWriter<Hit>,
    mut pools: ResMut<super::road_events::PoolRequests>,
) {
    let dt = time.delta_secs().min(0.1);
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
        if e.aggro && !was && !e.boss && run.banner.is_none() {
            if let Some(name) = champion_name(e.champion) {
                run.banner = Some((format!("{name} champions: {}!", champion_hint(e.champion)), 2.5));
            }
        }
        if e.aggro && !was && e.boss {
            run.banner = Some((format!("{} attacks!", e.def.name), 3.0));
        }

        // Under Fade the camp has lost the hero: it mills where it stands.
        let lost = run.mobile.vanish_t > 0.0 && !e.boss && e.aggro;
        let held = e.stun_t > 0.0 || e.root_t > 0.0 || lost || e.windup_t > 0.0 || e.charge_wind > 0.0;
        let contact = dist <= HERO_RADIUS + e.radius + 0.35;
        e.steer_t = (e.steer_t - dt).max(0.0);
        if e.steer_t <= 0.0 {
            e.steer = 0.0;
        }
        let mut step = Vec3::ZERO;
        let mut speed = 0.0;
        if !held {
            // Awake it hunts the hero (or flees under fear); asleep it walks back to its post.
            let (mut dir, go) = if e.aggro && e.fear_t > 0.0 {
                (-to_hero.normalize_or_zero(), true)
            } else if e.aggro {
                (to_hero.normalize_or_zero(), !contact)
            } else {
                let home = flat(e.home - pos);
                (home.normalize_or_zero(), home.length() > 1.5)
            };
            // Local mod: curve around a recently hit blocker rather than stalling dead-center.
            if go && e.steer != 0.0 && e.steer_t > 0.0 && dir != Vec3::ZERO {
                let turn = e.steer * 55.0_f32.to_radians() * (e.steer_t / 0.8).clamp(0.35, 1.0);
                dir = Quat::from_rotation_y(turn) * dir;
            }
            if go {
                speed = e.speed * e.slow * if e.aggro { 1.0 } else { 0.7 };
                step = dir * speed;
            }
            if (e.aggro || go) && dir != Vec3::ZERO {
                let target = Quat::from_rotation_y(yaw_toward(dir));
                tf.rotation = tf.rotation.slerp(target, (dt * 10.0).min(1.0));
            }
        }
        // Local mod (VISION 8.17): a charging boss rushes straight on at triple speed and stops
        // when it reaches the hero (a hit) or runs out of rush.
        if e.charging > 0.0 && !hero_down {
            e.charging -= dt;
            step = e.charge_dir * e.speed * 3.0;
            speed = e.speed * 3.0;
            if contact {
                e.charging = 0.0;
                let taken = hero::hurt_hero_by(&mut run, e.damage * 2.0, e.def.name, "charge");
                if taken > 0.0 {
                    fx.number(hero_e, taken, true, COLOR_HURT);
                }
            }
        }
        let shove = push.get(&ent).copied().unwrap_or_default();
        let disp = flat(step * dt + shove * (dt * 8.0).min(0.5));
        let next = if disp.length() > 1e-4 {
            let moved = step_enemy_collision(
                &collision,
                pos,
                disp,
                e.radius,
                &mut e.steer,
                &mut e.steer_t,
            );
            Vec3::new(
                moved.x,
                hero::surface_height_near(&collision, &world, moved, pos.y),
                moved.z,
            )
        } else {
            pos
        };
        if next != pos {
            tf.translation = next;
        }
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
            let taken = hero::hurt_hero_by(&mut run, raw, e.def.name, "attack");
            if e.champion == VAMPIRIC && taken > 0.0 {
                e.hp = (e.hp + e.max_hp * 0.04).min(e.max_hp);
            }
            if e.area_boss && taken > 0.0 {
                run.boss_struck = run.boss_struck.saturating_add(1);
            }
            fx.swing(ent, hero_e, taken);
            if taken > 0.0 {
                fx.number(hero_e, taken, false, COLOR_HURT);
            }
            if run.thorns_t > 0.0 {
                hits.write(Hit::direct(ent, run.thorns * run.stats().might, false));
            }
            // Local mod: gear thorns answer every blow, dodged or not.
            let thorns = run.stats().thorns;
            if thorns > 0.0 {
                hits.write(Hit::direct(ent, thorns, false));
            }
        }

        // Local mod: bosses and elites wind up a ground slam (Thunder Clap) when the hero is
        // close; after a beat it lands on everything within SLAM_RADIUS. Step out to dodge it.
        if e.boss && e.aggro && !hero_down && e.stun_t <= 0.0 {
            if e.windup_t > 0.0 {
                e.windup_t -= dt;
                if e.windup_t <= 0.0 {
                    fx.impact(ent, SLAM_SPELL);
                    info!(
                        "survivors: {} slams ({:.1} yd from the hero{})",
                        e.def.name,
                        dist,
                        if dist <= SLAM_RADIUS + HERO_RADIUS { ", hit" } else { ", dodged" }
                    );
                    if dist <= SLAM_RADIUS + HERO_RADIUS {
                        let taken = hero::hurt_hero_by(&mut run, e.damage * SLAM_MULT, e.def.name, "slam");
                        if taken > 0.0 {
                            fx.impact(hero_e, SLAM_SPELL);
                            fx.number(hero_e, taken, true, COLOR_HURT);
                        }
                    }
                    e.slam_t = if e.area_boss { 7.0 } else { 10.0 };
                }
            } else {
                e.slam_t -= dt;
                if e.slam_t <= 0.0 && dist <= SLAM_RADIUS * 1.8 {
                    e.windup_t = SLAM_WINDUP;
                    fx.cast(ent, SLAM_SPELL, &[], None);
                    if e.area_boss && run.banner.is_none() {
                        run.banner = Some((format!("{} winds up a slam: get clear!", e.def.name), 1.6));
                    }
                }
            }
        }

        // Local mod (VISION 8.17): the road boss also rains fire on the hero's ground, charges,
        // and enrages below 30% life (faster, and its moves come faster).
        if e.area_boss && e.aggro && !hero_down && e.stun_t <= 0.0 {
            if !e.enraged && e.hp < e.max_hp * 0.3 {
                e.enraged = true;
                e.speed *= 1.3;
                run.banner = Some((format!("{} enrages!", e.def.name), 2.5));
            }
            let pace = if e.enraged { 1.3 } else { 1.0 };
            e.pool_t -= dt * pace;
            if e.pool_t <= 0.0 && e.windup_t <= 0.0 {
                e.pool_t = 12.0;
                // One pool on the hero, two a few yards to either side: moving is the answer.
                let side = Vec3::new(-to_hero.z, 0.0, to_hero.x).normalize_or(Vec3::X);
                for off in [Vec3::ZERO, side * 5.0, -side * 5.0] {
                    pools.0.push(super::road_events::PoolReq::fire(hpos + off, e.damage));
                }
                if run.banner.is_none() {
                    run.banner = Some((format!("{} calls down fire: keep moving!", e.def.name), 1.8));
                }
            }
            if e.charge_wind > 0.0 {
                e.charge_wind -= dt;
                if e.charge_wind <= 0.0 {
                    e.charging = 1.2;
                }
            } else if e.charging <= 0.0 && e.windup_t <= 0.0 {
                e.charge_t -= dt * pace;
                if e.charge_t <= 0.0 && (8.0..30.0).contains(&dist) {
                    e.charge_t = 9.0;
                    e.charge_wind = 0.8;
                    // Aimed where the hero stands now: a sidestep during the wind-up dodges it.
                    e.charge_dir = to_hero.normalize_or_zero();
                    if run.banner.is_none() {
                        run.banner = Some((format!("{} lowers its head: sidestep the charge!", e.def.name), 1.5));
                    }
                }
            }
        }
    }
}

/// Local mod: the boss and elite slam: Thunder Clap's visual, reach, wind-up and hit.
const SLAM_SPELL: u32 = 6343;
const SLAM_RADIUS: f32 = 7.0;
const SLAM_WINDUP: f32 = 1.1;
const SLAM_MULT: f32 = 2.5;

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
    mut pools: ResMut<super::road_events::PoolRequests>,
) {
    let mut count = gems.iter().count();
    for d in drops.read() {
        // Local mod: a Volatile champion's corpse bursts after a short warning.
        if d.volatile > 0.0 {
            pools.0.push(super::road_events::PoolReq::burst(d.pos, d.volatile, 3.5, 1.2, "explosion"));
        }
        // Local mod: crafting orbs from champions (6%) and bosses (always one).
        if d.boss || (d.champion && rng.f32() < 0.06) {
            let orb = rng.index(super::forge::ORB_NAMES.len()) as u8;
            spawn_gem(&mut commands, run.guid(), d.pos - Vec3::Z * 0.8, GemKind::Orb(orb));
        }
        // Local mod (VISION 8.11): reagents from bosses (35%) and champions (5%).
        if rng.f32() < if d.boss { 0.35 } else if d.champion { 0.05 } else { 0.0 } {
            let seed = rng.index(256) as u8;
            spawn_gem(&mut commands, run.guid(), d.pos + Vec3::Z * 1.2, GemKind::Reagent(seed));
        }
        if d.boss || rng.f32() < 0.015 {
            let heal = GemKind::Heal(if d.boss { 1000.0 } else { 30.0 });
            spawn_gem(&mut commands, run.guid(), d.pos + Vec3::X * 0.8, heal);
        }
        // Gold: most kills drop a little, a boss a hoard.
        // Local mod (VISION ch. 10): 30% of kills, small piles growing 15% per tier.
        if d.boss || rng.f32() < super::balance::GOLD_CHANCE {
            let gold = if d.boss {
                super::balance::boss_gold(run.tier)
            } else {
                (super::balance::kill_gold(d.xp, run.tier) * rng.range(0.7, 1.3)).round() as u32
            };
            // Local mod: gold find.
            let gold = (gold as f32 * (1.0 + run.stats().gold_find.max(0.0))).round() as u32;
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

/// Local mod: update all living enemies' levels, HP, and damage to match tier + Dev/Admin offset.
pub(super) fn rescale_live_enemies(
    run: &Run,
    enemies: &mut Query<(&mut Enemy, &mut ObjectStore)>,
) {
    let hp_scale = data::hp_scale(map_clock(&run));
    let dmg_scale = data::damage_scale(map_clock(&run));
    let lv_mult = run_stat_mult(run);
    for (mut e, mut store) in enemies.iter_mut() {
        if e.dead {
            continue;
        }
        let ratio = (e.hp / e.max_hp.max(1.0)).clamp(0.0, 1.0);
        let new_max = e.def.hp * hp_scale * lv_mult;
        e.max_hp = new_max;
        e.hp = (new_max * ratio).max(1.0);
        e.damage = e.def.damage * dmg_scale * lv_mult;
        units::set_unit_level(&mut store, effective_level_for_run(e.def.level, run));
    }
}

pub(super) fn spawn_gem(commands: &mut Commands, serial: u64, pos: Vec3, kind: GemKind) {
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
                GemKind::Xp(xp) => {
                    // Local mod (VISION ch. 10): over-levelled heroes earn a trickle.
                    let penalty = super::balance::xp_penalty(
                        run.level,
                        super::balance::area_level(run.tier),
                    );
                    let gained = xp as f32 * data::XP_RATE * stats.growth * penalty;
                    run.xp += gained;
                    // Local mod: slotted skills learn from the same kills (PoE gem experience).
                    run.grant_skill_xp(gained);
                }
                GemKind::Heal(hp) => run.hp = (run.hp + hp).min(stats.max_hp),
                GemKind::Gold(g) => run.gold += g,
                GemKind::Orb(o) => {
                    let o = usize::from(o).min(run.orbs.len() - 1);
                    run.orbs[o] += 1;
                    run.version += 1;
                    run.banner = Some((format!("{}! (use it at the forge)", super::forge::ORB_NAMES[o]), 3.0));
                }
                GemKind::Reagent(seed) => {
                    let msg = super::potions::apply_reagent(&mut run, seed);
                    run.banner = Some((msg, 3.5));
                }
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
            format!("Level {}! A passive point to spend (P)", run.level),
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

#[cfg(test)]
mod tests {
    use super::*;
    use avian3d::prelude::{PhysicsPlugins, RigidBody};
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn monster_collision_blocks_slides_and_picks_steer_direction() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::transform::TransformPlugin,
            bevy::asset::AssetPlugin::default(),
            bevy::scene::ScenePlugin,
            PhysicsPlugins::new(bevy::app::PostUpdate),
        ));
        app.init_asset::<Mesh>();
        app.init_resource::<benilla_world::collision::MoverTraceExclusions>();
        // Vertical fence at x = 2.0 blocking +X motion, open on the -Z side (z = -2..6).
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::trimesh(
                vec![
                    Vec3::new(2.0, 0.0, -2.0),
                    Vec3::new(2.0, 0.0, 6.0),
                    Vec3::new(2.0, 4.0, 6.0),
                    Vec3::new(2.0, 4.0, -2.0),
                ],
                vec![[0, 1, 2], [0, 2, 3]],
            ),
            Transform::default(),
        ));
        app.finish();
        app.cleanup();
        app.update();

        let (end, steer, steer_t) = app
            .world_mut()
            .run_system_once(|col: WorldCollision| {
                let mut pos = Vec3::new(1.0, 0.0, 0.0);
                let mut steer = 0.0;
                let mut steer_t = 0.0;
                for _ in 0..20 {
                    pos = step_enemy_collision(
                        &col,
                        pos,
                        Vec3::new(0.2, 0.0, 0.05),
                        0.6,
                        &mut steer,
                        &mut steer_t,
                    );
                }
                (pos, steer, steer_t)
            })
            .unwrap();
        assert!(
            end.x < 1.65,
            "monster must not pass through fence at x=2, got x={}",
            end.x
        );
        assert!(
            end.z > 0.4,
            "monster must slide along the fence, got z={}",
            end.z
        );
        assert!(
            steer != 0.0 && steer_t > 0.0,
            "head-on hit must trigger obstacle steering, got steer={steer} t={steer_t}"
        );
    }
}

#[cfg(test)]
mod tier_mod_tests {
    use super::*;

    #[test]
    fn tiers_gain_modifiers_and_stay_stable() {
        assert!(tier_mods(1).is_empty(), "tier 1 is plain");
        assert_eq!(tier_mods(2).len(), 1);
        assert_eq!(tier_mods(5).len(), 2);
        assert_eq!(tier_mods(30).len(), 3, "capped at three");
        assert_eq!(tier_mods(7), tier_mods(7), "a tier always rolls the same");
        let mut run = Run::default();
        run.tier = 4;
        let plain = map_effect(&run);
        run.corruption = Some(3);
        let corrupt = map_effect(&run);
        assert!(map_mods(&run).contains(&3), "the corruption joins the tier's modifiers");
        assert!(corrupt.4 >= plain.4 + CORRUPTION_MF - 1e-6, "and pays magic find");
        let (hp, dmg, speed, extra, mf) = tier_effect(8);
        assert!(hp >= 1.0 && dmg >= 1.0 && speed >= 1.0 && mf > 0.0);
        let _ = extra;
    }
}

// ── Local mod: names over champions and bosses (Diablo's "Fast, Extra Strong"), so a dangerous
// pack reads at a glance. Blue for champions, orange for bosses and elite leaders. ──

#[derive(Component)]
pub(super) struct FoeLabel(Entity);

#[derive(Component)]
pub(super) struct FoeLabeled;

#[allow(clippy::type_complexity)]
pub(super) fn foe_labels(
    mut commands: Commands,
    font: Option<Res<super::hud::HudFont>>,
    ui_scale: Res<UiScale>,
    fresh: Query<(Entity, &Enemy), Without<FoeLabeled>>,
    foes: Query<(&Transform, &Enemy)>,
    cams: Query<(&Camera, &Transform), With<benilla_world::view::WorldCamera>>,
    mut labels: Query<(Entity, &FoeLabel, &mut Node, &mut Visibility)>,
) {
    let Some(font) = font else { return };
    for (e, en) in &fresh {
        commands.entity(e).insert(FoeLabeled);
        let (text, color) = if en.boss {
            (en.def.name.to_string(), Color::srgb(1.0, 0.55, 0.15))
        } else if let Some(name) = champion_name(en.champion) {
            (format!("{name} {}", en.def.name), Color::srgb(0.45, 0.7, 1.0))
        } else {
            continue;
        };
        commands.spawn((
            FoeLabel(e),
            Node {
                position_type: PositionType::Absolute,
                padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)),
                ..default()
            },
            // Dark backing: readable over Westfall's golden fields and Silithus sand alike.
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
            GlobalZIndex(4),
            Visibility::Hidden,
            super::hud::text_bundle(&font.0, text, 11.0, color),
        ));
    }
    let Ok((cam, cam_tf)) = cams.single() else { return };
    let s = ui_scale.0.max(0.01);
    for (label, FoeLabel(target), mut node, mut vis) in &mut labels {
        let Ok((tf, en)) = foes.get(*target) else {
            commands.entity(label).despawn();
            continue;
        };
        if en.dead {
            commands.entity(label).despawn();
            continue;
        }
        // Over the head: higher for bigger monsters.
        let lift = 2.6 + en.radius * 1.5;
        let at = cam
            .world_to_viewport(&GlobalTransform::from(*cam_tf), tf.translation + Vec3::Y * lift)
            .ok();
        // Asleep or awake: a sleeping champion's name lets the player choose to engage.
        let want = if at.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
        if let Some(p) = at {
            node.left = Val::Px(p.x / s - 50.0);
            node.top = Val::Px(p.y / s - 8.0);
        }
    }
}

#[cfg(test)]
mod density_tests {
    use super::*;

    #[test]
    fn champions_grow_with_the_tier() {
        assert!((champion_share(1) - 0.20).abs() < 1e-6);
        assert!(champion_share(10) > champion_share(2));
        assert!((champion_share(60) - 0.45).abs() < 1e-6, "capped");
    }

    #[test]
    fn harder_maps_teach_more() {
        assert_eq!(monster_xp(10, false, 1), 10);
        assert_eq!(monster_xp(10, true, 1), 20);
        assert_eq!(monster_xp(10, false, 19), 24);
    }

    #[test]
    fn the_map_tier_not_the_clock_drives_difficulty() {
        let mut run = Run::default();
        run.tier = 1;
        run.elapsed = 3600.0;
        assert_eq!(map_clock(&run), 0.0, "an hour of play does not harden a tier-1 map");
        run.tier = 18;
        assert!((map_clock(&run) - data::VICTORY_SECS).abs() < 1e-3);
        run.tier = 7;
        assert!(data::hp_scale(map_clock(&run)) > 1.0 && data::hp_scale(map_clock(&run)) < 1.75);
    }

    #[test]
    fn road_flow_is_dense_with_blobs_elites_and_breathers() {
        let mut rng = Rng::default();
        let len = 1500.0;
        let plan = plan_groups(len, 0, 6, &mut rng);
        assert!(plan.len() >= 90, "about 2.5x the old 60-80 camps on a long road: {}", plan.len());
        assert!(plan.iter().all(|g| g.at >= ROAD_LEAD_IN && g.at <= len - ROAD_BOSS_GAP));
        assert!(plan.iter().all(|g| g.lateral.abs() <= 9.0));
        assert!(plan.iter().filter(|g| g.blob).all(|g| (10..=14).contains(&g.count)));
        assert!(plan.iter().filter(|g| g.elite).all(|g| g.count == 5 && !g.blob));
        assert!(plan.iter().filter(|g| !g.blob && !g.elite).all(|g| (4..=8).contains(&g.count)));
        assert!(plan.iter().any(|g| g.blob) && plan.iter().any(|g| g.elite));
        let gaps: Vec<f32> = plan.windows(2).map(|w| w[1].at - w[0].at).collect();
        assert!(gaps.iter().all(|g| *g >= 8.0), "groups never stack");
        assert!(gaps.iter().any(|g| *g >= 38.0), "breathers exist");
        assert!(plan_groups(40.0, 0, 6, &mut rng).is_empty(), "a stub road holds no groups");
        let gentle = plan_groups(len, 0, 1, &mut rng);
        let gentle_total: usize = gentle.iter().map(|g| g.count).sum();
        let full_total: usize = plan.iter().map(|g| g.count).sum();
        assert!(gentle_total * 2 < full_total, "tier 1 is far lighter: {gentle_total} vs {full_total}");
        assert!(gentle.iter().filter(|g| !g.blob && !g.elite).all(|g| (2..=4).contains(&g.count)));
    }
}
