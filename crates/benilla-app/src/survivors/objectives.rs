//! Local mod: map objectives (VISION.md §11.1). Each map opened at the Map Device rolls one
//! optional objective that changes how the run is played; finishing it pays in *things* (crafting
//! orbs, gold), never XP, so the chapter-10 leveling curve stays intact. The road header shows
//! the objective and its progress; the result is announced after the boss's own banner.

use bevy::prelude::*;

use super::road_events::RoadEvents;
use super::{AreaMode, Rng, Run};

/// `(name, what to do)`, indexed by `Run::objective - 1`.
pub(super) const OBJECTIVES: [(&str, &str); 5] = [
    ("Champion Hunt", "slay 8 champions"),
    ("Untouchable", "reach the boss without dying"),
    ("Swift Clear", "kill the boss within par time"),
    ("Shrine Pilgrim", "take every shrine on the road"),
    ("Teetotal", "never drink a potion"),
];
pub(super) const HUNT: u8 = 1;
pub(super) const UNTOUCHABLE: u8 = 2;
pub(super) const SWIFT: u8 = 3;
pub(super) const PILGRIM: u8 = 4;
pub(super) const TEETOTAL: u8 = 5;
/// Champions a Champion Hunt asks for.
pub(super) const HUNT_TARGET: u32 = 8;

/// Par time for a road of `groups` groups: a minute plus four seconds a group.
pub(super) fn par_secs(groups: usize) -> f32 {
    60.0 + 4.0 * groups as f32
}

/// The objective campaign map `k` in cycle `cycle` offers on this town visit: fixed until the hero
/// next comes home, so the Map Device can show it before travel (and a reroll costs a trip).
pub(super) fn preview(k: usize, cycle: usize, visits: u32) -> u8 {
    let h = (k as u32)
        .wrapping_mul(2_654_435_761)
        .wrapping_add((cycle as u32).wrapping_mul(40_503))
        .wrapping_add(visits.wrapping_mul(2_246_822_519));
    1 + ((h >> 7) % OBJECTIVES.len() as u32) as u8
}

/// Torment's second objective for the same map and visit (0 before Torment): always a different
/// one from [`preview`]'s, so the two pull the run in two directions at once.
pub(super) fn preview_second(k: usize, cycle: usize, visits: u32) -> u8 {
    if cycle < super::waypoint::CYCLES.len() {
        return 0;
    }
    let n = OBJECTIVES.len() as u32;
    let first = u32::from(preview(k, cycle, visits)) - 1;
    let h = (k as u32 + 7)
        .wrapping_mul(2_246_822_519)
        .wrapping_add((cycle as u32).wrapping_mul(3_266_489_917))
        .wrapping_add(visits.wrapping_mul(668_265_263));
    let step = 1 + (h >> 11) % (n - 1);
    1 + ((first + step) % n) as u8
}

/// What finishing objective `o` pays, for the Map Device row.
pub(super) fn reward_text(o: u8) -> &'static str {
    match o {
        HUNT => "a random orb",
        UNTOUCHABLE => "an Orb of Ascension and half the boss's gold",
        SWIFT => "an Orb of Reforging and half the boss's gold",
        PILGRIM => "an Orb of Imbuing",
        _ => "the boss's gold again",
    }
}

/// Start fresh objectives for a newly opened map (`o` from [`preview`], `o2` from
/// [`preview_second`], 0 for none).
pub(super) fn start(run: &mut Run, o: u8, o2: u8) {
    run.objective = o.clamp(1, OBJECTIVES.len() as u8);
    run.objective2 = if o2 == run.objective { 0 } else { o2.min(OBJECTIVES.len() as u8) };
    run.obj_failed2 = false;
    run.obj_failed = false;
    run.obj_done = false;
    run.obj_count = 0;
    run.obj_shrines = (0, 0);
}

/// Mark the objective failed when `event` breaks it (a death, a potion).
pub(super) fn fail_on(run: &mut Run, which: u8) {
    if run.obj_done || !matches!(run.area, AreaMode::Road { .. }) {
        return;
    }
    if run.objective == which {
        run.obj_failed = true;
    }
    if run.objective2 == which {
        run.obj_failed2 = true;
    }
}

fn clock(secs: f32) -> String {
    let s = secs.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// The road header's line: "Objective: Champion Hunt 3/8", with "(failed)" or "(done)"; in
/// Torment "Objectives: Champion Hunt 3/8  +  Teetotal".
pub(super) fn status_text(run: &Run) -> String {
    let first = one_status(run, run.objective, run.obj_failed);
    if first.is_empty() {
        return first;
    }
    let second = one_status(run, run.objective2, run.obj_failed2);
    if second.is_empty() {
        format!("Objective: {first}")
    } else {
        format!("Objectives: {first}  +  {second}")
    }
}

fn one_status(run: &Run, o: u8, failed: bool) -> String {
    let Some((name, _)) = OBJECTIVES.get(usize::from(o).wrapping_sub(1)) else {
        return String::new();
    };
    let progress = match o {
        HUNT => format!(" {}/{HUNT_TARGET}", run.obj_count.min(HUNT_TARGET)),
        SWIFT => format!(" {} / {}", clock(run.elapsed - run.map_started), clock(run.obj_par)),
        PILGRIM => format!(" {}/{}", run.obj_shrines.0, run.obj_shrines.1),
        _ => String::new(),
    };
    let tag = if run.obj_done {
        if holds(run, o, failed) { " (done)" } else { " (failed)" }
    } else if failed {
        " (failed)"
    } else {
        ""
    };
    format!("{name}{progress}{tag}")
}

/// Whether the (first) objective holds right now (checked when the boss falls).
#[cfg(test)]
pub(super) fn succeeded(run: &Run) -> bool {
    holds(run, run.objective, run.obj_failed)
}

/// Whether objective `o` holds right now, given whether it has broken.
fn holds(run: &Run, o: u8, failed: bool) -> bool {
    if failed {
        return false;
    }
    match o {
        HUNT => run.obj_count >= HUNT_TARGET,
        UNTOUCHABLE | TEETOTAL => true,
        SWIFT => run.obj_par > 0.0 && run.elapsed - run.map_started <= run.obj_par,
        PILGRIM => run.obj_shrines.0 >= run.obj_shrines.1,
        _ => false,
    }
}

/// Pay finished objective `o`; returns what was given.
pub(super) fn reward(run: &mut Run, rng: &mut Rng, o: u8) -> String {
    let orbs = super::forge::ORB_NAMES;
    let boss_gold = super::balance::boss_gold(run.tier);
    match o {
        HUNT => {
            let k = rng.index(orbs.len());
            run.orbs[k] += 1;
            format!("an {}", orbs[k])
        }
        UNTOUCHABLE => {
            run.orbs[1] += 1;
            run.gold += boss_gold / 2;
            format!("an {} and {} gold", orbs[1], boss_gold / 2)
        }
        SWIFT => {
            run.orbs[0] += 1;
            run.gold += boss_gold / 2;
            format!("an {} and {} gold", orbs[0], boss_gold / 2)
        }
        PILGRIM => {
            run.orbs[2] += 1;
            format!("an {}", orbs[2])
        }
        _ => {
            run.gold += boss_gold;
            format!("{boss_gold} gold")
        }
    }
}

/// Keeps the shrine count current and settles the objective once the boss has fallen and its
/// own banner has had the screen.
pub(super) fn objective_tick(mut run: ResMut<Run>, mut rng: ResMut<Rng>, events: Res<RoadEvents>) {
    if run.objective == 0 && run.obj_msg.is_none() {
        return;
    }
    // The shrine count follows the road; the result settles even if the hero has already
    // stepped through the exit portal.
    if matches!(run.area, AreaMode::Road { .. }) && !run.obj_done {
        let shrines = (
            events.shrines.iter().filter(|s| s.used).count() as u32,
            events.shrines.len() as u32,
        );
        if run.obj_shrines != shrines {
            run.obj_shrines = shrines;
        }
    }
    // Settled the moment the boss falls (the exit portal clears the flag), announced once the
    // boss's own banner has had the screen.
    if run.objective > 0 && run.road_boss_slain && !run.obj_done {
        run.obj_done = true;
        let mut parts = Vec::new();
        for (o, failed) in [(run.objective, run.obj_failed), (run.objective2, run.obj_failed2)] {
            let Some((name, _)) = OBJECTIVES.get(usize::from(o).wrapping_sub(1)) else { continue };
            parts.push(if holds(&run, o, failed) {
                let got = reward(&mut run, &mut rng, o);
                format!("Objective complete: {name}! You receive {got}.")
            } else {
                format!("Objective failed: {name}.")
            });
        }
        run.version += 1;
        run.obj_msg = Some(parts.join("  "));
    }
    if run.obj_msg.is_some() && run.banner.is_none() {
        let msg = run.obj_msg.take();
        run.banner = msg.map(|m| (m, 4.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn road_run(objective: u8) -> Run {
        let mut run = Run::default();
        run.area = AreaMode::Road { tier: 1 };
        run.objective = objective;
        run
    }

    #[test]
    fn each_objective_checks_its_own_rule() {
        let mut run = road_run(HUNT);
        run.obj_count = 7;
        assert!(!succeeded(&run));
        run.obj_count = 8;
        assert!(succeeded(&run));
        assert_eq!(status_text(&run), "Objective: Champion Hunt 8/8");

        let mut run = road_run(UNTOUCHABLE);
        assert!(succeeded(&run));
        fail_on(&mut run, TEETOTAL);
        assert!(succeeded(&run), "a potion does not break Untouchable");
        fail_on(&mut run, UNTOUCHABLE);
        assert!(!succeeded(&run));
        assert!(status_text(&run).ends_with("(failed)"));

        let mut run = road_run(SWIFT);
        run.obj_par = par_secs(80);
        run.map_started = 10.0;
        run.elapsed = 10.0 + run.obj_par - 1.0;
        assert!(succeeded(&run));
        run.elapsed += 5.0;
        assert!(!succeeded(&run));

        let mut run = road_run(PILGRIM);
        run.obj_shrines = (3, 4);
        assert!(!succeeded(&run));
        run.obj_shrines = (4, 4);
        assert!(succeeded(&run));
    }

    #[test]
    fn the_preview_is_stable_per_visit_and_varies_across_maps() {
        assert_eq!(preview(2, 1, 7), preview(2, 1, 7));
        let all: std::collections::HashSet<u8> =
            (0..6).flat_map(|k| (0..20).map(move |v| preview(k, 0, v))).collect();
        assert_eq!(all.len(), OBJECTIVES.len(), "every objective shows up");
        assert!(all.iter().all(|o| (1..=OBJECTIVES.len() as u8).contains(o)));
        let mut run = road_run(0);
        start(&mut run, preview(0, 0, 0), preview_second(0, 0, 0));
        assert!(run.objective >= 1 && !reward_text(run.objective).is_empty());
        assert_eq!(run.objective2, 0, "one objective before Torment");
    }

    #[test]
    fn torment_offers_a_second_different_objective() {
        for k in 0..6 {
            for v in 0..30 {
                let (a, b) = (preview(k, 3, v), preview_second(k, 3, v));
                assert!(b >= 1 && b as usize <= OBJECTIVES.len() && a != b, "{k} {v}: {a} {b}");
            }
            assert_eq!(preview_second(k, 2, 0), 0);
        }
        let mut run = road_run(0);
        start(&mut run, HUNT, TEETOTAL);
        run.obj_count = HUNT_TARGET;
        assert_eq!(status_text(&run), "Objectives: Champion Hunt 8/8  +  Teetotal");
        fail_on(&mut run, TEETOTAL);
        assert!(succeeded(&run) && run.obj_failed2 && !run.obj_failed);
        assert!(status_text(&run).ends_with("Teetotal (failed)"));
    }

    #[test]
    fn rewards_are_things_not_xp() {
        let mut rng = Rng::default();
        for o in 1..=OBJECTIVES.len() as u8 {
            let mut run = road_run(o);
            let (xp, level, orbs, gold) = (run.xp, run.level, run.orbs.iter().sum::<u32>(), run.gold);
            let text = reward(&mut run, &mut rng, o);
            assert!(!text.is_empty());
            assert_eq!((run.xp, run.level), (xp, level));
            assert!(run.orbs.iter().sum::<u32>() > orbs || run.gold > gold);
        }
    }

    #[test]
    fn a_town_death_breaks_nothing() {
        let mut run = road_run(UNTOUCHABLE);
        run.area = AreaMode::Town;
        fail_on(&mut run, UNTOUCHABLE);
        assert!(!run.obj_failed);
    }
}
