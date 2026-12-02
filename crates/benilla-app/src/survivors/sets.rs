//! Local mod: tier sets (VISION.md §12.1). One four-piece set per class, named after WoW's tier 1,
//! worn on Head, Chest, Hands and Feet. Pieces are uniques in the game's sense (orange, fixed
//! power, refused by the forge) whose set is known by name, so saves need nothing new. Wearing two
//! pieces lights the (2) bonus, all four the (4) bonus (`bonuses`, applied in `Run::stats`).

use bevy::prelude::*;

use super::data::Stat;
use super::items::{Item, ItemKind, Slot};
use super::Rng;

/// The slots a set covers, in piece order.
pub(super) const SET_SLOTS: [Slot; 4] = [Slot::Head, Slot::Chest, Slot::Hands, Slot::Feet];

/// Cloth, leather, mail, plate: picks the base (icon and 3D look) per slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Armor {
    Cloth,
    Leather,
    Mail,
    Plate,
}

pub(super) struct SetDef {
    pub name: &'static str,
    /// The class (`ClassDef::id`) the set is cut for.
    pub class_id: u8,
    /// The set's main attribute, on the Head and Feet pieces.
    pub attr: Stat,
    pub armor: Armor,
    /// Piece names in `SET_SLOTS` order.
    pub pieces: [&'static str; 4],
    pub two: &'static [(Stat, f32)],
    pub four: &'static [(Stat, f32)],
}

pub(super) static SETS: [SetDef; 9] = [
    SetDef {
        name: "Battlegear of Might",
        class_id: 1,
        attr: Stat::Strength,
        armor: Armor::Plate,
        pieces: ["Helm of Might", "Breastplate of Might", "Gauntlets of Might", "Sabatons of Might"],
        two: &[(Stat::Fortify, 0.08), (Stat::Armor, 6.0)],
        four: &[(Stat::Area, 0.25), (Stat::PhysAmp, 0.30), (Stat::LifeOnKill, 4.0)],
    },
    SetDef {
        name: "Lawbringer Armor",
        class_id: 2,
        attr: Stat::Strength,
        armor: Armor::Plate,
        pieces: ["Lawbringer Helm", "Lawbringer Chestguard", "Lawbringer Gauntlets", "Lawbringer Boots"],
        two: &[(Stat::HolyAmp, 0.25)],
        four: &[(Stat::HolyAmp, 0.20), (Stat::Regen, 3.0), (Stat::Thorns, 15.0), (Stat::Fortify, 0.06)],
    },
    SetDef {
        name: "Giantstalker Armor",
        class_id: 3,
        attr: Stat::Agility,
        armor: Armor::Mail,
        pieces: ["Giantstalker's Helmet", "Giantstalker's Breastplate", "Giantstalker's Gloves", "Giantstalker's Boots"],
        two: &[(Stat::Reach, 0.15), (Stat::Crit, 0.04)],
        four: &[(Stat::Projectiles, 1.0), (Stat::PhysAmp, 0.20)],
    },
    SetDef {
        name: "Nightslayer Armor",
        class_id: 4,
        attr: Stat::Agility,
        armor: Armor::Leather,
        pieces: ["Nightslayer Cover", "Nightslayer Chestpiece", "Nightslayer Gloves", "Nightslayer Boots"],
        two: &[(Stat::Dodge, 0.06), (Stat::Speed, 0.06)],
        four: &[(Stat::DoubleHit, 0.15), (Stat::CritMult, 0.40)],
    },
    SetDef {
        name: "Vestments of Prophecy",
        class_id: 5,
        attr: Stat::Intelligence,
        armor: Armor::Cloth,
        pieces: ["Circlet of Prophecy", "Robes of Prophecy", "Gloves of Prophecy", "Boots of Prophecy"],
        two: &[(Stat::Regen, 2.5), (Stat::MaxHp, 0.08)],
        four: &[(Stat::HolyAmp, 0.25), (Stat::ShadowAmp, 0.25), (Stat::LifeLeech, 0.02)],
    },
    SetDef {
        name: "The Earthfury",
        class_id: 7,
        attr: Stat::Intelligence,
        armor: Armor::Mail,
        pieces: ["Earthfury Helmet", "Earthfury Vestments", "Earthfury Gauntlets", "Earthfury Boots"],
        two: &[(Stat::NatureAmp, 0.25)],
        four: &[(Stat::Haste, 0.12), (Stat::FireAmp, 0.20), (Stat::NatureAmp, 0.20), (Stat::Area, 0.15)],
    },
    SetDef {
        name: "Arcanist Regalia",
        class_id: 8,
        attr: Stat::Intelligence,
        armor: Armor::Cloth,
        pieces: ["Arcanist Crown", "Arcanist Robes", "Arcanist Gloves", "Arcanist Boots"],
        two: &[(Stat::SpellAmp, 0.15), (Stat::FrostAmp, 0.15)],
        four: &[(Stat::SkillLevels, 1.0), (Stat::FireAmp, 0.20), (Stat::FrostAmp, 0.20)],
    },
    SetDef {
        name: "Felheart Raiment",
        class_id: 9,
        attr: Stat::Intelligence,
        armor: Armor::Cloth,
        pieces: ["Felheart Horns", "Felheart Robes", "Felheart Gloves", "Felheart Slippers"],
        two: &[(Stat::ShadowAmp, 0.25)],
        four: &[(Stat::LifeLeech, 0.025), (Stat::ShadowAmp, 0.25), (Stat::FireAmp, 0.20), (Stat::MaxHp, 0.10)],
    },
    SetDef {
        name: "Cenarion Raiment",
        class_id: 11,
        attr: Stat::Intelligence,
        armor: Armor::Leather,
        pieces: ["Cenarion Helm", "Cenarion Vestments", "Cenarion Gloves", "Cenarion Boots"],
        two: &[(Stat::NatureAmp, 0.20), (Stat::Regen, 2.0)],
        four: &[(Stat::Area, 0.20), (Stat::Haste, 0.10), (Stat::NatureAmp, 0.25), (Stat::Dodge, 0.05)],
    },
];

/// Gear drops that become a set piece, before magic find.
pub(super) const SET_CHANCE: f32 = 0.015;
pub(super) const SET_CHANCE_BOSS: f32 = 0.12;
/// Share of set drops cut for the hero's own class.
const OWN_CLASS: f32 = 0.75;
/// Share of own-class drops that pick a piece the hero does not hold yet.
const SMART_LOOT: f32 = 0.70;

/// `(set, piece)` for a set piece's name.
pub(super) fn set_of(name: &str) -> Option<(usize, usize)> {
    SETS.iter()
        .enumerate()
        .find_map(|(s, d)| d.pieces.iter().position(|p| *p == name).map(|k| (s, k)))
}

/// A piece's two fixed bonuses, before item-level scaling.
fn piece_mods(set: &SetDef, piece: usize) -> [(Stat, f32); 2] {
    let attr = 10.0;
    match piece {
        0 => [(set.attr, attr), (Stat::MaxHp, 0.06)],
        1 if set.armor == Armor::Cloth => [(Stat::MaxHp, 0.10), (Stat::SpellAmp, 0.10)],
        1 => [(Stat::MaxHp, 0.10), (Stat::Armor, 5.0)],
        2 => [(Stat::Haste, 0.05), (Stat::Crit, 0.03)],
        _ => [(Stat::Speed, 0.07), (set.attr, attr * 0.7)],
    }
}

/// The base index (icon and 3D look) for a set's armour in `slot`.
fn base_index(armor: Armor, slot: Slot) -> usize {
    match (slot, armor) {
        // Head bases: Leather Hood, Mail Coif, Plate Helm, Eyepatch.
        (Slot::Head, Armor::Cloth | Armor::Leather) => 0,
        (Slot::Head, Armor::Mail) => 1,
        (Slot::Head, Armor::Plate) => 2,
        // Chest, Hands and Feet bases run cloth, leather, mail, plate.
        (_, a) => a as usize,
    }
}

/// Make piece `piece` of set `set` at `item_level`.
pub(super) fn make_piece(set: usize, piece: usize, item_level: u32) -> Item {
    let d = &SETS[set.min(SETS.len() - 1)];
    let piece = piece.min(3);
    let slot = SET_SLOTS[piece];
    let base = base_index(d.armor, slot).min(slot.bases().len() - 1);
    let icon = slot.bases()[base].1.first().copied().unwrap_or("");
    let display = slot.visuals(base).first().copied().unwrap_or(0);
    let item_level = item_level.max(1);
    Item {
        name: d.pieces[piece].to_string(),
        kind: ItemKind::Gear(slot),
        rarity: super::cards::Rarity::Legendary,
        icon,
        display,
        mods: piece_mods(d, piece)
            .iter()
            .map(|&(st, v)| (st, super::items::unique_value(st, v, item_level)))
            .collect(),
        level: 1,
        item_level,
        tiers: Vec::new(),
    }
}

/// Which piece of `set` to drop: with `smart`, one not in `held` if any is missing.
fn pick_piece(rng: &mut Rng, set: usize, held: &[String], smart: bool) -> usize {
    let d = &SETS[set];
    if smart {
        let missing: Vec<usize> = (0..4).filter(|&k| !held.iter().any(|h| h == d.pieces[k])).collect();
        if !missing.is_empty() {
            return missing[rng.index(missing.len())];
        }
    }
    rng.index(4)
}

/// Roll a set-piece drop for a hero of class `class_id` holding `held` (worn and bag names).
pub(super) fn roll_drop(rng: &mut Rng, class_id: u8, held: &[String], item_level: u32) -> Item {
    let own = SETS.iter().position(|d| d.class_id == class_id);
    let (set, mine) = match own {
        Some(s) if rng.f32() < OWN_CLASS => (s, true),
        _ => (rng.index(SETS.len()), false),
    };
    let smart = mine && rng.f32() < SMART_LOOT;
    make_piece(set, pick_piece(rng, set, held, smart), item_level)
}

/// Gold Smith Argus asks to transmute two off-class pieces of item level `item_level`.
pub(super) fn transmute_cost(item_level: u32) -> u32 {
    100 + 10 * item_level.max(1)
}

/// The hero's own set, by class.
pub(super) fn own_set(class_id: u8) -> Option<usize> {
    SETS.iter().position(|d| d.class_id == class_id)
}

/// The bag slot of a second off-class piece to trade with the one in `sel`, or why there is none.
pub(super) fn transmute_partner(bag: &[Option<Item>], sel: usize, class_id: u8) -> Result<usize, &'static str> {
    let own = own_set(class_id).ok_or("Your class has no tier set.")?;
    let off = |it: &Item| set_of(&it.name).is_some_and(|(s, _)| s != own);
    if !bag.get(sel).and_then(Option::as_ref).is_some_and(off) {
        return Err("Only another class's set piece can be transmuted.");
    }
    bag.iter()
        .enumerate()
        .find(|(i, it)| *i != sel && it.as_ref().is_some_and(off))
        .map(|(i, _)| i)
        .ok_or("Needs a second set piece from another class in your bag.")
}

/// Trade the off-class pieces in `sel` and its partner for one piece of the hero's own set (a
/// missing one when any is missing), at the better of their item levels; it lands in `sel`.
pub(super) fn transmute(
    rng: &mut Rng,
    bag: &mut [Option<Item>],
    gear: &[Option<Item>],
    sel: usize,
    class_id: u8,
) -> Result<Item, &'static str> {
    let other = transmute_partner(bag, sel, class_id)?;
    let own = own_set(class_id).ok_or("Your class has no tier set.")?;
    let ilvl = [sel, other]
        .iter()
        .filter_map(|&i| bag[i].as_ref().map(|it| it.item_level))
        .max()
        .unwrap_or(1);
    bag[sel] = None;
    bag[other] = None;
    let held: Vec<String> = gear.iter().chain(bag.iter()).flatten().map(|it| it.name.clone()).collect();
    let piece = make_piece(own, pick_piece(rng, own, &held, true), ilvl);
    bag[sel] = Some(piece.clone());
    Ok(piece)
}

/// How many distinct pieces of `set` are worn.
pub(super) fn worn_count(gear: &[Option<Item>], set: usize) -> usize {
    SETS[set]
        .pieces
        .iter()
        .filter(|p| gear.iter().flatten().any(|it| it.name == **p))
        .count()
}

/// The set bonuses the worn gear lights.
pub(super) fn bonuses(gear: &[Option<Item>]) -> Vec<(Stat, f32)> {
    let mut out = Vec::new();
    for (s, d) in SETS.iter().enumerate() {
        let n = worn_count(gear, s);
        if n >= 2 {
            out.extend_from_slice(d.two);
        }
        if n >= 4 {
            out.extend_from_slice(d.four);
        }
    }
    out
}

/// The tooltip's set block for `it`: `(text, colour)` lines, empty for anything not in a set.
pub(super) fn tip_lines(it: &Item, gear: &[Option<Item>]) -> Vec<(String, Color)> {
    let Some((s, _)) = set_of(&it.name) else {
        return Vec::new();
    };
    let d = &SETS[s];
    let n = worn_count(gear, s);
    let green = Color::srgb(0.12, 1.0, 0.0);
    let grey = Color::srgb(0.5, 0.5, 0.5);
    let mut out = vec![(format!("{} ({n}/4)", d.name), Color::srgb(1.0, 0.82, 0.0))];
    for p in d.pieces {
        let worn = gear.iter().flatten().any(|g| g.name == p);
        out.push((format!("  {p}"), if worn { green } else { grey }));
    }
    for (need, list) in [(2, d.two), (4, d.four)] {
        let text: Vec<String> = list.iter().map(|&(st, v)| super::items::mod_text(st, v)).collect();
        out.push((format!("({need}) {}", text.join(", ")), if n >= need { green } else { grey }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_set_is_four_distinct_slots_with_positive_bonuses() {
        for (s, d) in SETS.iter().enumerate() {
            assert!(super::super::data::CLASSES.iter().any(|c| c.id == d.class_id), "{}", d.name);
            for (k, p) in d.pieces.iter().enumerate() {
                assert_eq!(set_of(p), Some((s, k)), "{p}");
                let it = make_piece(s, k, 10);
                assert_eq!(it.kind, ItemKind::Gear(SET_SLOTS[k]));
                assert!(it.mods.iter().all(|&(_, v)| v > 0.0));
            }
            assert!(d.two.iter().chain(d.four).all(|&(_, v)| v > 0.0), "{}", d.name);
        }
        let classes: std::collections::HashSet<u8> = SETS.iter().map(|d| d.class_id).collect();
        assert_eq!(classes.len(), SETS.len(), "one set per class");
    }

    #[test]
    fn bonuses_light_at_two_and_four_pieces() {
        let mut gear: [Option<Item>; 6] = Default::default();
        assert!(bonuses(&gear).is_empty());
        let mage = 6;
        assert_eq!(SETS[mage].name, "Arcanist Regalia");
        for k in 0..2 {
            gear[SET_SLOTS[k].index()] = Some(make_piece(mage, k, 1));
        }
        assert_eq!(bonuses(&gear), SETS[mage].two.to_vec());
        for k in 2..4 {
            gear[SET_SLOTS[k].index()] = Some(make_piece(mage, k, 1));
        }
        assert_eq!(bonuses(&gear).len(), SETS[mage].two.len() + SETS[mage].four.len());
        let tip = tip_lines(gear[1].as_ref().unwrap(), &gear);
        assert!(tip[0].0.ends_with("(4/4)"));
    }

    #[test]
    fn transmute_trades_two_off_class_pieces_for_a_missing_own_piece() {
        let mut rng = Rng::default();
        let warrior = 1;
        let mut gear: [Option<Item>; 6] = Default::default();
        for k in 0..3 {
            gear[SET_SLOTS[k].index()] = Some(make_piece(0, k, 5));
        }
        let mut bag: Vec<Option<Item>> = vec![Some(make_piece(6, 0, 8)), None, Some(make_piece(0, 0, 3))];
        assert!(transmute(&mut rng, &mut bag, &gear, 0, warrior).is_err(), "one off-class piece is not enough");
        assert!(transmute_partner(&bag, 2, warrior).is_err(), "own-class pieces are not traded");
        bag[1] = Some(make_piece(8, 2, 12));
        let got = transmute(&mut rng, &mut bag, &gear, 0, warrior).unwrap();
        assert_eq!(got.name, SETS[0].pieces[3], "the missing Sabatons");
        assert_eq!(got.item_level, 12);
        assert!(bag[1].is_none() && bag[0].as_ref().is_some_and(|it| it.name == got.name));
    }

    #[test]
    fn smart_loot_picks_a_missing_piece() {
        let mut rng = Rng::default();
        let held: Vec<String> = SETS[0].pieces[..3].iter().map(|p| p.to_string()).collect();
        for _ in 0..50 {
            assert_eq!(pick_piece(&mut rng, 0, &held, true), 3);
        }
        let all: Vec<String> = SETS[0].pieces.iter().map(|p| p.to_string()).collect();
        assert!(pick_piece(&mut rng, 0, &all, true) < 4);
    }
}
