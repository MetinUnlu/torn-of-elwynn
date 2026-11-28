//! Local mod: visible character gear and class outfits.
//!
//! Spawns the hero as an `EntityKind::Player` using `ChrRaces.dbc` body models and resolves worn
//! chest, legs, hands, feet, helm and weapon visuals through synthetic entries registered into
//! `crate::items::Items`. All display IDs listed here are verified present in the local `Data`
//! archive so no texture or model lookup hangs or fails.

use benilla_protocol::messages::ObjectFields;
use benilla_protocol::ItemInfo;
use bevy::prelude::*;

use super::hero::Hero;
use super::items;
use super::{AreaMode, Phase, Run};
use crate::net::ObjectStore;

/// Synthetic item entry base registered into `crate::items::Items` for visual look resolution.
pub(super) const LOCAL_ITEM_BASE: u32 = 900_000;

/// Player update field offsets matching `benilla-protocol::messages::update_object::fields`.
const FIELD_UNIT_BYTES_2: u16 = 164;
const FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR: u16 = 258;

/// Descriptor metadata for one local visual entry.
#[derive(Clone, Copy)]
pub(super) struct VisualSpec {
    pub display: u32,
    pub inv_type: u32,
    pub class: u32,
    pub subclass: u32,
    pub material: u32,
    pub sheath: u32,
}

const fn armor(display: u32, inv_type: u32) -> VisualSpec {
    VisualSpec {
        display,
        inv_type,
        class: 4,
        subclass: 1,
        material: 0,
        sheath: 0,
    }
}

const fn shield(display: u32) -> VisualSpec {
    VisualSpec {
        display,
        inv_type: 14,
        class: 4,
        subclass: 6,
        material: 1,
        sheath: 4,
    }
}

const fn weapon(display: u32, inv_type: u32, subclass: u32, material: u32, sheath: u32) -> VisualSpec {
    VisualSpec {
        display,
        inv_type,
        class: 2,
        subclass,
        material,
        sheath,
    }
}

/// Verified `ItemDisplayInfo.dbc` rows whose textures/models exist in the trimmed `Data` chain.
pub(super) static VISUAL_CATALOG: &[VisualSpec] = &[
    // --- Chests & Robes ---
    armor(3241, 20), // Robe_A_01Indigo
    armor(3216, 20), // Robe_A_01Maroon
    armor(3391, 20), // Robe_A_01Gray
    armor(3134, 20), // Robe_A_01Brown
    armor(2183, 5),  // Cloth_A_01Blue
    armor(2470, 5),  // Cloth_A_01Red
    armor(2106, 5),  // Leather_A_01Black
    armor(3719, 5),  // Leather_A_03Brown
    armor(2019, 5),  // Leather_B_01Black
    armor(6239, 5),  // Leather_A_03Red
    armor(954, 5),   // Mail_A_02
    armor(3082, 5),  // Mail_B_01Black
    armor(5386, 5),  // Plate_A_01Silver
    armor(4151, 5),  // Plate_A_01Black
    armor(6147, 5),  // Plate_A_01Crusader
    // --- Baseline Pants ---
    armor(1882, 7),  // Cloth_A_01Blue
    armor(1883, 7),  // Cloth_A_01Brown
    armor(2201, 7),  // Cloth_A_01Red
    armor(2176, 7),  // Leather_A_01Black
    armor(4469, 7),  // Leather_A_03Brown
    armor(685, 7),   // Mail_A_02
    armor(3083, 7),  // Mail_B_01Black
    armor(3414, 7),  // Plate_A_01Silver
    // --- Hands / Gloves ---
    armor(2164, 10), // Cloth_A_01Brown
    armor(4470, 10), // Leather_A_03Brown
    armor(1407, 10), // Mail_A_02
    armor(3085, 10), // Mail_B_01Black
    armor(3773, 10), // Plate_A_01Black
    armor(5389, 10), // Plate_A_01Silver
    // --- Feet / Boots ---
    armor(2198, 8),  // Cloth_B_01Brown
    armor(4631, 8),  // Cloth_B_03RedPhoenix
    armor(2094, 8),  // Leather_A_01Black
    armor(2229, 8),  // Mail_A_02
    armor(5387, 8),  // Plate_A_01Silver
    // --- 3D Helms ---
    armor(1124, 1),  // Helm_Leather_A_01Orange
    armor(1494, 1),  // Helm_Leather_A_01Green
    armor(1131, 1),  // Helm_Mail_A_02Silver
    armor(1126, 1),  // Helm_Mail_D_01Gold
    armor(1127, 1),  // Helm_Mail_C_02Black
    armor(1128, 1),  // Helm_Plate_D_02Silver
    armor(1129, 1),  // Helm_Plate_D_01Purple
    armor(1166, 1),  // Helm_Eyepatch_A_01Black
    // --- Tabards (Town NPCs) ---
    armor(3865, 19), // Tabard_A_01Crusader
    armor(6255, 19), // Tabard_A_01Stormwind
    // --- Weapons: Staves ---
    weapon(472, 17, 10, 2, 2),  // Stave_2H_Long_A_01Teal
    weapon(1193, 17, 10, 2, 2), // Stave_2H_Long_B_01Blue
    weapon(1201, 17, 10, 2, 2), // Stave_2H_Long_A_03Green
    weapon(1190, 17, 10, 2, 2), // Stave_2H_Jeweled_D_01Red
    weapon(1376, 17, 10, 2, 2), // Stave_2H_Jeweled_A_01Blue
    // --- Weapons: 1H Swords ---
    weapon(679, 13, 7, 1, 3),   // Sword_1H_Short_A_01Blue
    weapon(862, 13, 7, 1, 3),   // Sword_1H_Long_B_01
    weapon(859, 13, 7, 1, 3),   // Sword_1H_Machete_A_01
    // --- Weapons: 2H Swords ---
    weapon(563, 17, 8, 1, 1),   // Sword_2H_Claymore_A_01
    weapon(1203, 17, 8, 1, 1),  // Sword_2H_Broadsword_A_01
    weapon(1207, 17, 8, 1, 1),  // Sword_2H_Claymore_C_01
    // --- Weapons: Axes ---
    weapon(1384, 13, 0, 1, 3),  // Axe_1H_Hatchet_A_02Silver
    weapon(782, 17, 1, 1, 1),   // Axe_2H_Battle_B_01
    // --- Weapons: Maces / Hammers ---
    weapon(1160, 13, 4, 1, 3),  // Mace_1H_Standard_A_01Silver
    weapon(1022, 13, 4, 1, 3),  // Hammer_1H_War_D_01
    weapon(1206, 17, 5, 1, 1),  // Hammer_2H_Maul_B_01Purple
    // --- Weapons: Polearms ---
    weapon(869, 17, 6, 1, 1),   // Polearm_2H_Bladed_C_01
    // --- Off-hand Shields ---
    shield(1705), // Shield_Crest_A_01Silver
    shield(1706), // Shield_Rectangle_A_01Purple
    shield(2080), // Shield_Crest_B_01Gold
];

/// Map an `ItemDisplayInfo` id in [`VISUAL_CATALOG`] to its synthetic item entry id (`0` if none).
pub(super) fn entry_for_display(display: u32) -> u32 {
    if display == 0 {
        return 0;
    }
    VISUAL_CATALOG
        .iter()
        .position(|s| s.display == display)
        .map_or(0, |idx| LOCAL_ITEM_BASE + idx as u32)
}

pub(super) fn is_two_hand(display: u32) -> bool {
    VISUAL_CATALOG
        .iter()
        .find(|s| s.display == display)
        .is_some_and(|s| s.inv_type == 17)
}

/// `ChrRaces.dbc` player character display id for `(race, sex)` (`sex`: 0 male, 1 female).
pub(super) fn player_body_display(race: u8, sex: u8) -> u32 {
    let female = sex == 1;
    let (m, f) = match race {
        1 => (49, 50),     // Human
        2 => (51, 52),     // Orc
        3 => (53, 54),     // Dwarf
        4 => (55, 56),     // Night Elf
        5 => (57, 58),     // Undead
        6 => (59, 60),     // Tauren
        7 => (1563, 1564), // Gnome
        8 => (1478, 1479), // Troll
        _ => (49, 50),
    };
    if female { f } else { m }
}

/// Default visible outfit per class id so no class starts naked.
#[derive(Clone, Copy)]
pub(super) struct ClassOutfit {
    pub chest: u32,
    pub legs: u32,
    pub hands: u32,
    pub feet: u32,
    pub mainhand: u32,
    pub offhand: u32,
}

pub(super) fn class_outfit(class_id: u8) -> ClassOutfit {
    match class_id {
        // Warrior: silver plate + broadsword + silver crest shield
        1 => ClassOutfit {
            chest: 5386,
            legs: 3414,
            hands: 5389,
            feet: 5387,
            mainhand: 862,
            offhand: 1705,
        },
        // Paladin: crusader plate + warhammer + gold crest shield
        2 => ClassOutfit {
            chest: 6147,
            legs: 3414,
            hands: 5389,
            feet: 5387,
            mainhand: 1022,
            offhand: 2080,
        },
        // Hunter: dark mail + bladed polearm
        3 => ClassOutfit {
            chest: 3082,
            legs: 3083,
            hands: 3085,
            feet: 2229,
            mainhand: 869,
            offhand: 0,
        },
        // Rogue: black leather + dual swords
        4 => ClassOutfit {
            chest: 2106,
            legs: 2176,
            hands: 4470,
            feet: 2094,
            mainhand: 679,
            offhand: 859,
        },
        // Priest: gray vestment + jeweled blue staff
        5 => ClassOutfit {
            chest: 3391,
            legs: 1883,
            hands: 2164,
            feet: 2198,
            mainhand: 1376,
            offhand: 0,
        },
        // Shaman: silver mail + mace + silver crest shield
        7 => ClassOutfit {
            chest: 954,
            legs: 685,
            hands: 1407,
            feet: 2229,
            mainhand: 1160,
            offhand: 1705,
        },
        // Mage: indigo robe + teal staff
        8 => ClassOutfit {
            chest: 3241,
            legs: 1882,
            hands: 2164,
            feet: 2198,
            mainhand: 472,
            offhand: 0,
        },
        // Warlock: maroon robe + crimson staff
        9 => ClassOutfit {
            chest: 3216,
            legs: 2201,
            hands: 2164,
            feet: 4631,
            mainhand: 1190,
            offhand: 0,
        },
        // Druid: brown leather + green staff
        11 => ClassOutfit {
            chest: 3719,
            legs: 4469,
            hands: 4470,
            feet: 2094,
            mainhand: 1201,
            offhand: 0,
        },
        _ => ClassOutfit {
            chest: 2183,
            legs: 1883,
            hands: 2164,
            feet: 2198,
            mainhand: 862,
            offhand: 0,
        },
    }
}

/// Build `ObjectStore` pairs (`PLAYER_VISIBLE_ITEM_<slot>_ENTRY`) from equipped Survivors gear
/// merged on top of the class's starter outfit.
pub(super) fn visible_item_pairs(class_id: u8, gear: &[Option<items::Item>; 6]) -> Vec<(u16, u32)> {
    let outfit = class_outfit(class_id);
    let slot_entry = |slot_idx: usize, fallback: u32| -> u32 {
        let disp = gear
            .get(slot_idx)
            .and_then(|o| o.as_ref())
            .map(|it| it.display)
            .filter(|&d| d != 0)
            .unwrap_or(fallback);
        entry_for_display(disp)
    };
    let head = slot_entry(items::Slot::Head.index(), 0);
    let chest = slot_entry(items::Slot::Chest.index(), outfit.chest);
    let legs = entry_for_display(outfit.legs);
    let feet = slot_entry(items::Slot::Feet.index(), outfit.feet);
    let hands = slot_entry(items::Slot::Hands.index(), outfit.hands);

    let main_disp = gear
        .get(items::Slot::Weapon.index())
        .and_then(|o| o.as_ref())
        .map(|it| it.display)
        .filter(|&d| d != 0)
        .unwrap_or(outfit.mainhand);
    let main = entry_for_display(main_disp);
    let off = if is_two_hand(main_disp) {
        0
    } else {
        entry_for_display(outfit.offhand)
    };

    vec![
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2, head),           // slot 0: Head
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 4, chest), // slot 4: Chest
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 6, legs),  // slot 6: Legs
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 7, feet),  // slot 7: Feet
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 9, hands), // slot 9: Hands
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 15, main), // slot 15: MainHand
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 16, off),  // slot 16: OffHand
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 17, 0),    // slot 17: Ranged
    ]
}

/// Build custom `PLAYER_VISIBLE_ITEM_*` pairs for an armored Town NPC (e.g. Quartermaster).
pub(super) fn npc_outfit_pairs(
    chest: u32,
    legs: u32,
    hands: u32,
    feet: u32,
    tabard: u32,
    mainhand: u32,
    offhand: u32,
) -> Vec<(u16, u32)> {
    vec![
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 4, entry_for_display(chest)),
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 6, entry_for_display(legs)),
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 7, entry_for_display(feet)),
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 9, entry_for_display(hands)),
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 15, entry_for_display(mainhand)),
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 16, entry_for_display(offhand)),
        (FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 18, entry_for_display(tabard)),
    ]
}

fn local_item_info(spec: VisualSpec) -> ItemInfo {
    ItemInfo {
        class: spec.class,
        subclass: spec.subclass,
        name: String::new(),
        display_info_id: spec.display,
        quality: 1,
        flags: 0,
        buy_price: 0,
        sell_price: 0,
        inventory_type: spec.inv_type,
        allowable_class: -1,
        allowable_race: -1,
        item_level: 1,
        required_level: 0,
        required_skill: 0,
        required_skill_rank: 0,
        required_spell: 0,
        required_honor_rank: 0,
        required_city_rank: 0,
        required_rep_faction: 0,
        required_rep_rank: 0,
        max_count: 0,
        stackable: 1,
        container_slots: 0,
        stats: Vec::new(),
        damages: Vec::new(),
        dmg_min: 0.0,
        dmg_max: 0.0,
        dmg_type: 0,
        armor: 0,
        resistances: [0; 6],
        delay_ms: 2000,
        ammo_type: 0,
        ranged_mod_range: 0.0,
        spells: Vec::new(),
        spell_charges_0: 0,
        use_spell: None,
        bonding: 0,
        description: String::new(),
        page_text: 0,
        language_id: 0,
        page_material: 0,
        start_quest: 0,
        lock_id: 0,
        material: spec.material,
        sheath: spec.sheath,
        random_property: 0,
        block: 0,
        item_set: 0,
        max_durability: 0,
        area: 0,
        map: 0,
        bag_family: 0,
    }
}

/// Seed synthetic visual templates once `crate::items::Items` is available so `resolve_equipment`
/// settles immediately with zero server queries.
pub(super) fn register_wardrobe_templates_once(
    items: Option<ResMut<crate::items::Items>>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    let Some(mut items) = items else {
        return;
    };
    *done = true;
    for (idx, &spec) in VISUAL_CATALOG.iter().enumerate() {
        items.insert_template(LOCAL_ITEM_BASE + idx as u32, Some(local_item_info(spec)));
    }
}

/// Push the hero's currently equipped gear and Town/Combat weapon sheath state onto `ObjectStore`
/// whenever gear changes or the hero enters/leaves Town.
pub(super) fn sync_hero_equipment(
    phase: Res<State<Phase>>,
    run: Res<Run>,
    mut heroes: Query<&mut ObjectStore, With<Hero>>,
    mut last: Local<Option<(u32, u8, bool)>>,
) {
    if *phase.get() == Phase::Menu {
        *last = None;
        return;
    }
    let in_town = matches!(run.area, AreaMode::Town);
    let stamp = (run.version, run.class.id, in_town);
    if *last == Some(stamp) {
        return;
    }
    let Ok(mut store) = heroes.single_mut() else {
        return;
    };
    *last = Some(stamp);
    let mut pairs = visible_item_pairs(run.class.id, &run.inv.gear);
    let sheath = if in_town { 0 } else { u32::from(run.class.sheath) };
    pairs.push((FIELD_UNIT_BYTES_2, sheath));
    store.0.merge(ObjectFields::from_pairs(&pairs));
}

/// Local mod: build a `DressUpLook` matching the hero's race, sex, appearance, and equipped gear
/// for the rotating 3D Character Preview (`PortraitImages.0.get("dressup")`).
pub(super) fn build_dressup_look(
    class_id: u8,
    race: u8,
    sex: u8,
    gear: &[Option<items::Item>; 6],
) -> crate::portrait::DressUpLook {
    use benilla_protocol::CharEnumItem;
    let outfit = class_outfit(class_id);
    let slot_disp = |slot_idx: usize, fallback: u32| -> u32 {
        gear.get(slot_idx)
            .and_then(|o| o.as_ref())
            .map(|it| it.display)
            .filter(|&d| d != 0)
            .unwrap_or(fallback)
    };
    let head = slot_disp(items::Slot::Head.index(), 0);
    let chest = slot_disp(items::Slot::Chest.index(), outfit.chest);
    let legs = outfit.legs;
    let feet = slot_disp(items::Slot::Feet.index(), outfit.feet);
    let hands = slot_disp(items::Slot::Hands.index(), outfit.hands);
    let mainhand = slot_disp(items::Slot::Weapon.index(), outfit.mainhand);
    let offhand = if is_two_hand(mainhand) {
        0
    } else {
        outfit.offhand
    };

    let inv_type_for = |disp: u32, fallback: u8| -> u8 {
        if disp == 0 {
            return 0;
        }
        VISUAL_CATALOG
            .iter()
            .find(|s| s.display == disp)
            .map(|s| s.inv_type as u8)
            .unwrap_or(fallback)
    };
    let item = |disp: u32, fallback_inv: u8| CharEnumItem {
        display_id: disp,
        inventory_type: inv_type_for(disp, fallback_inv),
    };
    let mut equipment = [CharEnumItem {
        display_id: 0,
        inventory_type: 0,
    }; 19];
    equipment[0] = item(head, 1);
    equipment[4] = item(chest, 5);
    equipment[6] = item(legs, 7);
    equipment[7] = item(feet, 8);
    equipment[9] = item(hands, 10);
    equipment[15] = item(mainhand, if is_two_hand(mainhand) { 17 } else { 13 });
    equipment[16] = item(offhand, 14);

    crate::portrait::DressUpLook {
        display_id: player_body_display(race, sex),
        race: race.max(1),
        sex,
        skin: 1,
        face: 1,
        hair_style: 2,
        hair_color: 2,
        facial_hair: 0,
        equipment,
        emblem: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::cards::Rarity;
    use super::super::data;
    use super::super::items::ItemKind;

    #[test]
    fn every_class_has_valid_body_and_settled_outfit_entries() {
        let mut reg = crate::items::Items::default();
        for (idx, &spec) in VISUAL_CATALOG.iter().enumerate() {
            reg.insert_template(LOCAL_ITEM_BASE + idx as u32, Some(local_item_info(spec)));
        }
        for race in 1..=8 {
            assert_ne!(player_body_display(race, 0), 0);
            assert_ne!(player_body_display(race, 1), 0);
        }
        let empty_gear: [Option<items::Item>; 6] = Default::default();
        for class in data::CLASSES {
            let pairs = visible_item_pairs(class.id, &empty_gear);
            // Chest and Legs must always be backed by registered visual entries.
            let chest = pairs.iter().find(|p| p.0 == FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 4).unwrap().1;
            let legs = pairs.iter().find(|p| p.0 == FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 6).unwrap().1;
            assert!(reg.template_cached(chest).is_some(), "class {} chest", class.name);
            assert!(reg.template_cached(legs).is_some(), "class {} legs", class.name);
        }
    }

    #[test]
    fn equipping_helm_and_two_hander_updates_slots_and_clears_offhand() {
        let mut gear: [Option<items::Item>; 6] = Default::default();
        gear[items::Slot::Head.index()] = Some(items::Item {
            name: "Plate Helm".into(),
            kind: ItemKind::Gear(items::Slot::Head),
            rarity: Rarity::Rare,
            icon: "",
            display: 1128,
            mods: vec![],
            level: 1,
            item_level: 1,
            tiers: vec![],
        });
        gear[items::Slot::Weapon.index()] = Some(items::Item {
            name: "Claymore".into(),
            kind: ItemKind::Gear(items::Slot::Weapon),
            rarity: Rarity::Epic,
            icon: "",
            display: 563,
            mods: vec![],
            level: 1,
            item_level: 1,
            tiers: vec![],
        });
        let pairs = visible_item_pairs(1, &gear);
        let head = pairs.iter().find(|p| p.0 == FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2).unwrap().1;
        let main = pairs.iter().find(|p| p.0 == FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 15).unwrap().1;
        let off = pairs.iter().find(|p| p.0 == FIELD_PLAYER_VISIBLE_ITEM_1_CREATOR + 2 + 12 * 16).unwrap().1;
        assert_eq!(head, entry_for_display(1128));
        assert_eq!(main, entry_for_display(563));
        assert_eq!(off, 0, "two-handed sword must hide shield");
    }
}
