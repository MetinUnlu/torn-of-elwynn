//! Local mod: the economy and progression model (VISION.md chapter 10). The formulas every system
//! shares (area level, the over-level XP penalty, gold per tier) live here, and the tests walk one
//! planned road with the live drop, XP and gold rates to check the per-map targets, so a later
//! tweak cannot silently break the curve.

/// A map's area level: Elwynn tier 1 is 2, Silithus (tier 6) ~20, Nightmare 23-41, Hell 44-62.
pub(super) fn area_level(tier: u32) -> u32 {
    (2.0 + 3.5 * tier.saturating_sub(1) as f32).round() as u32
}

/// Kill and gem XP multiplier for a hero of `hero` level on a map of area level `area`: full up to
/// three levels over, then 75% / 50% / 25%, and 5% from seven over (PoE's over-level penalty).
pub(super) fn xp_penalty(hero: u32, area: u32) -> f32 {
    match hero.saturating_sub(area) {
        0..=3 => 1.0,
        4 => 0.75,
        5 => 0.5,
        6 => 0.25,
        _ => 0.05,
    }
}

/// The HUD's note on a map: "Area lv 9", plus the XP cut when the hero has out-levelled it.
pub(super) fn level_note(hero: u32, tier: u32) -> String {
    let area = area_level(tier);
    let p = xp_penalty(hero, area);
    if p < 1.0 {
        format!("Area lv {area} (XP -{:.0}%)", (1.0 - p) * 100.0)
    } else {
        format!("Area lv {area}")
    }
}

/// Local mod (VISION ch. 10): the pack-clearing skill a class starts with beside its first
/// single-target one, so a fresh hero is not plinking a group of four one shot at a time while
/// waiting on a 1% skill drop. Always from the class's own pool.
pub(super) fn starter_aoe(start: &str) -> Option<&'static str> {
    Some(match start {
        "cleave" => "thunder_clap",
        "hammer_of_wrath" => "consecration",
        "arcane_shot" => "multi_shot",
        "sinister_strike" => "blade_flurry",
        "smite" => "holy_nova",
        "lightning_bolt" => "chain_lightning",
        "frostbolt" => "arcane_explosion",
        "shadow_bolt" => "rain_of_fire",
        "wrath" => "hurricane",
        _ => return None,
    })
}

/// Gold grows 10% per tier so prices and income keep their proportion.
pub(super) fn gold_tier(tier: u32) -> f32 {
    1.10f32.powi(tier.saturating_sub(1) as i32)
}

/// Gold a normal kill drops (when it drops any): `(2 + 0.5 x xp) x tier scale`. Monster XP already
/// grows with the tier, so a stronger XP term made late gold run away (3,500 a map by tier 6).
pub(super) fn kill_gold(xp: u32, tier: u32) -> f32 {
    (2.0 + 0.5 * xp as f32) * gold_tier(tier)
}

/// Gold a boss drops.
pub(super) fn boss_gold(tier: u32) -> u32 {
    40 + 25 * tier.max(1)
}

/// Local mod (VISION ch. 10): the share of a level's XP a death costs, by cycle: 5% in
/// Normal, 10% in Nightmare, 15% in Hell, capped at 25% in Torment (PoE's death penalty).
pub(super) fn death_xp_share(tier: u32) -> f32 {
    (0.05 * (super::boss_twists::cycle_of(tier) + 1) as f32).min(0.25)
}

/// XP a death takes from a hero at `level` holding `xp` towards the next one: never a level.
pub(super) fn death_xp_loss(xp: f32, level: u32, tier: u32) -> f32 {
    (super::data::xp_to_next(level) * death_xp_share(tier)).min(xp.max(0.0))
}

/// The chance a normal kill drops gold.
pub(super) const GOLD_CHANCE: f32 = 0.30;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::{data, enemies, items, Rng};

    /// Expected rewards of one full clear of tier `tier`'s road (1,500 yd, the Elwynn length),
    /// for a hero starting at `level`: `(monsters, level reached, gear drops, gold)`.
    fn clear(tier: u32, mut level: u32) -> (usize, u32, f32, f32) {
        let mut rng = Rng::default();
        let plan = enemies::plan_groups(1500.0, 0, tier, &mut rng);
        let monsters: usize = plan.iter().map(|g| g.count).sum();
        // The monsters the tier draws from its roster (Elwynn's), their average XP.
        let roster = data::roster(5);
        let mut run = crate::survivors::Run::default();
        run.tier = tier;
        let pool = data::wave_pool(enemies::map_clock(&run), roster.enemies.len());
        let avg_xp: f32 =
            pool.iter().map(|&i| roster.enemies[i].xp as f32).sum::<f32>() / pool.len() as f32;
        let kill_xp = enemies::monster_xp(avg_xp.round().max(1.0) as u32, false, tier) as f32 * data::XP_RATE;
        let mut xp = 0.0f32;
        for _ in 0..monsters {
            xp += kill_xp * xp_penalty(level, area_level(tier));
            while xp >= data::xp_to_next(level) {
                xp -= data::xp_to_next(level);
                level += 1;
            }
        }
        let gear = monsters as f32 * items::GEAR_CHANCE;
        let gold = monsters as f32 * GOLD_CHANCE * kill_gold(avg_xp.round() as u32, tier)
            + boss_gold(tier) as f32;
        (monsters, level, gear, gold)
    }

    #[test]
    fn a_first_map_is_a_first_map() {
        let (monsters, level, gear, gold) = clear(1, 1);
        let mut l = 1;
        for tier in 1..=6 {
            let (m, to, g, coins) = clear(tier, l);
            eprintln!("model T{tier}: {m} monsters, level {l} -> {to}, {g:.1} gear, {coins:.0} gold");
            l = to;
        }
        assert!((180..=340).contains(&monsters), "tier 1 monsters: {monsters}");
        assert!((4..=7).contains(&level), "a fresh hero leaves Elwynn at level {level}");
        assert!((6.0..=16.0).contains(&gear), "gear drops: {gear:.1}");
        assert!((150.0..=600.0).contains(&gold), "gold: {gold:.0}");
    }

    #[test]
    fn the_level_note_warns_when_out_levelled() {
        assert_eq!(level_note(1, 1), "Area lv 2");
        assert_eq!(level_note(7, 1), "Area lv 2 (XP -50%)");
        assert_eq!(level_note(30, 1), "Area lv 2 (XP -95%)");
    }

    #[test]
    fn death_costs_progress_but_never_a_level() {
        assert!((death_xp_share(1) - 0.05).abs() < 1e-6);
        assert!((death_xp_share(7) - 0.10).abs() < 1e-6);
        assert!((death_xp_share(13) - 0.15).abs() < 1e-6);
        assert!((death_xp_share(60) - 0.25).abs() < 1e-6);
        assert_eq!(death_xp_loss(0.0, 10, 1), 0.0);
        let full = data::xp_to_next(10);
        assert!((death_xp_loss(full * 0.9, 10, 1) - full * 0.05).abs() < 1e-3);
        assert!((death_xp_loss(3.0, 10, 13) - 3.0).abs() < 1e-6, "only what was banked");
    }

    #[test]
    fn every_class_starts_with_a_pack_clearer_from_its_pool() {
        for c in data::CLASSES.iter() {
            let aoe = starter_aoe(c.start).unwrap_or_else(|| panic!("{} has no starter AoE", c.name));
            assert_ne!(aoe, c.start);
            assert!(c.pool.contains(&aoe), "{}: {aoe} is not in its pool", c.name);
        }
    }

    #[test]
    fn farming_an_easy_map_stops_paying() {
        // A level-15 hero back in Elwynn barely moves.
        let (_, level, _, _) = clear(1, 15);
        assert_eq!(level, 15, "over-levelled XP is a trickle");
        assert_eq!(xp_penalty(5, area_level(1)), 1.0);
        assert!(xp_penalty(9, area_level(1)) <= 0.05 + 1e-6);
    }

    #[test]
    fn the_curve_and_the_maps_meet_near_twenty_by_silithus() {
        let mut level = 1;
        for tier in 1..=6 {
            level = clear(tier, level).1;
        }
        assert!((14..=24).contains(&level), "after Normal Silithus: level {level}");
    }

    #[test]
    fn prices_keep_pace_with_income() {
        assert_eq!(area_level(1), 2);
        assert_eq!(area_level(6), 20);
        assert!(gold_tier(7) > 1.7);
        let mut l = 1;
        for tier in 1..6 {
            l = clear(tier, l).1;
        }
        let late = clear(6, l).3;
        assert!((700.0..=1800.0).contains(&late), "Normal Silithus gold: {late:.0}");
        // A Rare at the map's item level costs about one map's gold.
        let mut rng = Rng::default();
        let rare = items::roll_gear_for_level(&mut rng, 4, items::Slot::Head, 0, crate::survivors::cards::Rarity::Rare);
        let price = crate::survivors::town::item_price(&rare) as f32;
        let gold = clear(1, 1).3;
        assert!(price > gold * 0.15 && price < gold * 1.5, "rare {price} vs map gold {gold:.0}");
        // One map's gold buys a real craft: a reforge, an augment or a bench affix.
        let reforge = items::Craft::Reforge.cost(&rare).expect("a rare can be reforged") as f32;
        assert!(reforge < gold * 0.6, "reforge {reforge} vs map gold {gold:.0}");
        if let Ok(c) = items::Craft::Augment.cost(&rare) {
            assert!((c as f32) < gold, "augment {c} vs map gold {gold:.0}");
        }
        assert!((items::bench_cost(&rare, crate::survivors::data::Stat::Speed).unwrap_or(0) as f32) < gold * 0.5);
    }
}
