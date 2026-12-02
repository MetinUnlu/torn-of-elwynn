//! Local mod: a signature mechanic per map boss (VISION.md §9.1). Every road boss shares the
//! slam, the fire and the charge; on top of that each map's boss has a twist of its own, so each
//! map ends with a fight you remember by name:
//!
//! | map | twist | what it tests |
//! |---|---|---|
//! | Elwynn Forest | Pack Leader: calls two champion adds at 75% and 40% life | target priority |
//! | Westfall | Defias Explosives: bombs around the hero burst after 2.5 s | spatial awareness |
//! | Duskwood | Night Terror: every 15 s it mends 5% life for 3 s unless hit | sustained damage |
//! | Stranglethorn | Venom: its blows stack a poison; a Healing Potion cleanses it | potion timing |
//! | Fire Plume Ridge | Eruption: its fire pools are wider and burn for 10 s | positioning |
//! | Silithus | Burrow: at 66% and 33% life it burrows and bursts up under the hero | movement |
//!
//! The cycles sharpen them: Nightmare doubles each wave (more adds, more bombs, more burrows, a
//! fourth Venom stack), Hell shortens every telegraph by 20%, and Torment adds the next map's
//! twist on top (two at once).

use bevy::prelude::*;

use super::enemies::Enemy;
use super::hero::Hero;
use super::road_events::{PoolReq, PoolRequests};
use super::units::Fx;
use super::{waypoint, AreaMode, Rng, Run, Selection};

/// The twists in campaign order (`waypoint::ATLAS_PATH`): name and one line for the Map Device.
pub(super) const TWISTS: [(&str, &str); 6] = [
    ("Pack Leader", "calls champion adds at 75% and 40% life"),
    ("Defias Explosives", "drops bombs that burst after 2.5 s"),
    ("Night Terror", "mends its wounds every 15 s unless you keep hitting it"),
    ("Venom", "its blows stack a poison; a Healing Potion cleanses it"),
    ("Eruption", "its fire pools are wider and burn for 10 s"),
    ("Burrow", "burrows at 66% and 33% life and bursts up under you"),
];
pub(super) const PACK_LEADER: usize = 0;
pub(super) const EXPLOSIVES: usize = 1;
pub(super) const NIGHT_TERROR: usize = 2;
pub(super) const VENOM: usize = 3;
pub(super) const ERUPTION: usize = 4;
pub(super) const BURROW: usize = 5;

/// The twists of campaign map `k` in cycle `cycle`: its own, plus the next map's from Torment on.
pub(super) fn twists(k: usize, cycle: usize) -> Vec<usize> {
    let mut v = vec![k % TWISTS.len()];
    if cycle >= waypoint::CYCLES.len() {
        v.push((k + 1) % TWISTS.len());
    }
    v
}

/// The cycle a road tier belongs to (0 Normal, 1 Nightmare, 2 Hell, 3+ Torment).
pub(super) fn cycle_of(tier: u32) -> usize {
    (tier.saturating_sub(1) / waypoint::ATLAS_PATH.len() as u32) as usize
}

/// How many of each thing a twist makes (adds per call, bombs per volley): doubled from Nightmare.
pub(super) fn waves(cycle: usize) -> usize {
    if cycle >= 1 { 2 } else { 1 }
}

/// Telegraph length multiplier: Hell and up warn 20% shorter.
pub(super) fn telegraph(cycle: usize) -> f32 {
    if cycle >= 2 { 0.8 } else { 1.0 }
}

/// Life fractions at which the Pack Leader calls its adds.
pub(super) const CALLS: [f32; 2] = [0.75, 0.40];

/// Life fractions at which the boss burrows: two in Normal, three from Nightmare.
pub(super) fn burrow_marks(cycle: usize) -> &'static [f32] {
    if cycle >= 1 { &[0.75, 0.5, 0.25] } else { &[0.66, 0.33] }
}

/// Most Venom stacks the hero can carry.
pub(super) fn venom_cap(cycle: usize) -> u8 {
    if cycle >= 1 { 4 } else { 3 }
}

/// Venom's damage per second: 2% of the hero's life per stack.
pub(super) fn venom_dps(max_hp: f32, stacks: u8) -> f32 {
    max_hp * 0.02 * f32::from(stacks)
}

// ---- Local mod (VISION 11.2): the Pinnacle ----

/// The arena the Pinnacle is fought in (an `ATLAS_PATH` index: Gurubashi Arena).
pub(super) const PINNACLE_MAP: usize = 3;
/// The map whose Hell-or-later clear drops a Pinnacle Key (Silithus).
pub(super) const KEY_MAP: usize = 5;
/// The Pinnacle's tier: Torment I's last map (area level ~82).
pub(super) const PINNACLE_TIER: u32 = 24;

/// The Pinnacle boss's phase (a twist index) at `life` (0..1): one twist per sixth of its life,
/// in campaign order: Pack Leader, Explosives, Night Terror, Venom, Eruption, Burrow.
pub(super) fn pinnacle_phase(life: f32) -> usize {
    (((1.0 - life.clamp(0.0, 1.0)) * TWISTS.len() as f32) as usize).min(TWISTS.len() - 1)
}

/// Record that Pinnacle phase `phase` took `secs`; keeps the fastest in `best`.
pub(super) fn note_phase(best: &mut (u8, f32), phase: u8, secs: f32) {
    if secs > 0.0 && (best.1 <= 0.0 || secs < best.1) {
        *best = (phase, secs);
    }
}

/// Whether clearing campaign map `k` in cycle `cycle` earns a Pinnacle Key.
pub(super) fn earns_key(k: usize, cycle: usize) -> bool {
    k == KEY_MAP && cycle >= 2
}

/// The road boss's active twists, refreshed every frame (empty in town and off the atlas).
#[derive(Resource, Default)]
pub(super) struct ActiveTwists {
    pub list: Vec<usize>,
    pub cycle: usize,
}

impl ActiveTwists {
    pub(super) fn has(&self, t: usize) -> bool {
        self.list.contains(&t)
    }
}

/// Bombs: seconds between volleys, the burst radius and its damage in boss hits.
const BOMB_EVERY: f32 = 9.0;
const BOMB_WARN: f32 = 2.5;
const BOMB_RADIUS: f32 = 3.5;
const BOMB_MULT: f32 = 2.0;
/// Night Terror: seconds between mends, how long one lasts, and how much it heals.
const MEND_EVERY: f32 = 15.0;
const MEND_SECS: f32 = 3.0;
const MEND_SHARE: f32 = 0.05;
/// Burrow: seconds underground, the burst radius and its damage in boss hits.
const BURROW_SECS: f32 = 2.0;
const BURROW_RADIUS: f32 = 4.0;
const BURROW_MULT: f32 = 2.5;
/// Venom lasts this long after the last blow that stacked it.
const VENOM_SECS: f32 = 8.0;
/// Rejuvenation's cast visual marks a mend.
const MEND_SPELL: u32 = 774;

/// Runs every twist except the Pack Leader's adds (`enemies::spawn_enemies`) and the Eruption's
/// pools (`road_events::burning_ground`), which read [`ActiveTwists`].
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn boss_twists(
    time: Res<Time>,
    mut run: ResMut<Run>,
    selection: Res<Selection>,
    mut rng: ResMut<Rng>,
    mut active: ResMut<ActiveTwists>,
    mut pools: ResMut<PoolRequests>,
    hero: Query<&Transform, (With<Hero>, Without<Enemy>)>,
    mut bosses: Query<(Entity, &mut Transform, &mut Enemy, Option<&mut Visibility>), Without<Hero>>,
    mut fx: Fx,
) {
    let on_road = matches!(run.area, AreaMode::Road { .. });
    let k = waypoint::map_of(selection.stage);
    let (list, cycle) = match (on_road, k) {
        // Local mod (VISION 11.2): the Pinnacle runs every twist, one per sixth of its life.
        (true, Some(_)) if run.pinnacle => {
            let life = bosses
                .iter()
                .find(|(_, _, e, _)| e.area_boss && !e.dead)
                .map_or(1.0, |(_, _, e, _)| e.hp / e.max_hp.max(1.0));
            let phase = pinnacle_phase(life);
            let engaged = bosses.iter().any(|(_, _, e, _)| e.area_boss && e.aggro);
            if engaged && run.pinnacle_since <= 0.0 {
                run.pinnacle_since = run.elapsed.max(0.001);
            }
            if run.pinnacle_phase != phase as u8 && engaged {
                // Time the phase just finished (a burst through several counts once, for the
                // first); the next phase's clock starts now.
                let (old, secs) = (run.pinnacle_phase, run.elapsed - run.pinnacle_since);
                note_phase(&mut run.pinnacle_best, old, secs);
                run.pinnacle_since = run.elapsed;
                run.pinnacle_phase = phase as u8;
                run.banner = Some((format!("The Pinnacle shifts: {}!", TWISTS[phase].0), 2.5));
            }
            (vec![phase], 2)
        }
        (true, Some(k)) => {
            let c = cycle_of(run.tier);
            (twists(k, c), c)
        }
        _ => (Vec::new(), 0),
    };
    if active.list != list || active.cycle != cycle {
        active.list = list;
        active.cycle = cycle;
    }
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }

    // Venom: stack on the boss's blows (counted by `move_enemies`), tick, wear off.
    let struck = std::mem::take(&mut run.boss_struck);
    if active.has(VENOM) && struck > 0 && run.dead_t.is_none() {
        let before = run.venom;
        run.venom = (run.venom + struck).min(venom_cap(cycle));
        run.venom_t = VENOM_SECS;
        if run.venom > before {
            run.banner = Some((
                format!("Venom x{}: drink a Healing Potion (Shift+1) to cleanse it", run.venom),
                1.8,
            ));
        }
    }
    if run.venom > 0 {
        run.venom_t -= dt;
        if run.venom_t <= 0.0 || run.dead_t.is_some() || !on_road {
            run.venom = 0;
        } else if !run.god_mode {
            let dmg = venom_dps(run.stats().max_hp, run.venom) * dt;
            run.hp -= dmg;
            run.last_hit = Some(("the boss", "venom", dmg));
        }
    }

    let Ok(htf) = hero.single() else { return };
    let hpos = htf.translation;
    let hero_down = run.dead_t.is_some();
    let warn = telegraph(cycle);
    for (ent, mut tf, mut e, vis) in &mut bosses {
        if !e.area_boss || e.dead {
            continue;
        }

        // Burrow: hidden and held underground, then up at the marked spot.
        if e.burrow > 0.0 {
            e.burrow -= dt;
            e.root_t = e.root_t.max(0.1);
            e.attack_cd = e.attack_cd.max(0.3);
            if e.burrow <= 0.0 {
                tf.translation = e.burrow_to;
                if let Some(mut v) = vis {
                    *v = Visibility::Inherited;
                }
            }
            continue;
        }
        if !e.aggro || hero_down || active.list.is_empty() {
            continue;
        }
        let life = e.hp / e.max_hp.max(1.0);

        if active.has(BURROW) {
            // The Pinnacle's burrow phase is its last sixth of life: marks inside it.
            let marks: &[f32] = if run.pinnacle { &[0.15, 0.10, 0.05] } else { burrow_marks(cycle) };
            if (e.burrows as usize) < marks.len() && life < marks[e.burrows as usize] {
                e.burrows += 1;
                e.burrow = BURROW_SECS * warn;
                e.burrow_to = hpos;
                e.windup_t = 0.0;
                e.charge_wind = 0.0;
                e.charging = 0.0;
                pools.0.push(PoolReq::burst(
                    hpos,
                    e.damage * BURROW_MULT,
                    BURROW_RADIUS,
                    e.burrow,
                    "burrow",
                ));
                if let Some(mut v) = vis {
                    *v = Visibility::Hidden;
                }
                run.banner = Some((format!("{} burrows: keep moving!", e.def.name), 1.8));
                continue;
            }
        }

        if active.has(EXPLOSIVES) {
            e.twist_t -= dt;
            if e.twist_t <= 0.0 {
                e.twist_t = BOMB_EVERY * if e.enraged { 0.75 } else { 1.0 };
                let n = 3 * waves(cycle);
                for i in 0..n {
                    // One at the hero's feet, the rest in a ring a few yards out.
                    let off = if i == 0 {
                        Vec3::ZERO
                    } else {
                        let a = rng.f32() * std::f32::consts::TAU;
                        Vec3::new(a.cos(), 0.0, a.sin()) * rng.range(3.0, 7.0)
                    };
                    pools.0.push(PoolReq::burst(
                        hpos + off,
                        e.damage * BOMB_MULT,
                        BOMB_RADIUS,
                        BOMB_WARN * warn,
                        "bomb",
                    ));
                }
                if run.banner.is_none() {
                    run.banner = Some((format!("{} drops explosives: get clear!", e.def.name), 1.6));
                }
            }
        }

        if active.has(NIGHT_TERROR) {
            if e.mend > 0.0 {
                // Any wound since the last frame breaks the mend.
                if e.hp < e.mend_hp - 0.01 {
                    e.mend = 0.0;
                    run.banner = Some((format!("{}'s mending is broken!", e.def.name), 1.4));
                } else {
                    let heal = e.max_hp * MEND_SHARE * (1.0 + 0.5 * (waves(cycle) - 1) as f32)
                        / MEND_SECS
                        * dt;
                    e.hp = (e.hp + heal).min(e.max_hp);
                    e.mend_hp = e.hp;
                    e.mend -= dt;
                }
            } else {
                e.mend_t -= dt;
                if e.mend_t <= 0.0 {
                    e.mend_t = MEND_EVERY * warn;
                    e.mend = MEND_SECS;
                    e.mend_hp = e.hp;
                    fx.cast(ent, MEND_SPELL, &[], None);
                    run.banner = Some((format!("{} mends in the dark: keep hitting it!", e.def.name), 1.8));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_map_has_its_twist_and_torment_stacks_two() {
        for k in 0..waypoint::ATLAS_PATH.len() {
            assert_eq!(twists(k, 0), vec![k]);
            assert_eq!(twists(k, 2), vec![k]);
            let t = twists(k, 3);
            assert_eq!(t.len(), 2);
            assert_ne!(t[0], t[1]);
        }
        assert_eq!(TWISTS.len(), waypoint::ATLAS_PATH.len());
    }

    #[test]
    fn the_pinnacle_walks_every_twist_in_order() {
        assert_eq!(pinnacle_phase(1.0), 0);
        assert_eq!(pinnacle_phase(0.8), 1);
        assert_eq!(pinnacle_phase(0.5), 3);
        assert_eq!(pinnacle_phase(0.01), 5);
        assert_eq!(pinnacle_phase(0.0), 5);
        assert!(earns_key(KEY_MAP, 2) && earns_key(KEY_MAP, 4));
        let mut best = (0, 0.0);
        note_phase(&mut best, 0, 20.0);
        note_phase(&mut best, 1, 12.0);
        note_phase(&mut best, 2, 15.0);
        note_phase(&mut best, 3, 0.0);
        assert_eq!(best, (1, 12.0), "the fastest phase wins; a zero-length one does not count");
        assert!(!earns_key(KEY_MAP, 1) && !earns_key(0, 2));
        assert_eq!(waypoint::ATLAS_PATH[PINNACLE_MAP], "Gurubashi Arena");
        assert_eq!(waypoint::ATLAS_PATH[KEY_MAP], "Gates of Ahn'Qiraj");
    }

    #[test]
    fn the_cycles_sharpen_the_twists() {
        assert_eq!(cycle_of(1), 0);
        assert_eq!(cycle_of(6), 0);
        assert_eq!(cycle_of(7), 1);
        assert_eq!(cycle_of(13), 2);
        assert_eq!(cycle_of(19), 3);
        assert_eq!(waves(0), 1);
        assert_eq!(waves(1), 2);
        assert!(telegraph(2) < telegraph(1));
        assert_eq!(burrow_marks(0).len(), 2);
        assert_eq!(burrow_marks(1).len(), 3);
        assert!(venom_cap(1) > venom_cap(0));
        // Three stacks of Venom take 6% of life a second: a real reason to drink.
        assert!((venom_dps(1000.0, 3) - 60.0).abs() < 1e-3);
    }
}
