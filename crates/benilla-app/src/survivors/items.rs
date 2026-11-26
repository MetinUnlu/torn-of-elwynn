//! Local mod: loot. Gear with rolled bonuses in WoW's quality colours, skills that drop as items
//! and sit in simple skill slots, the bag that holds the rest, and the pickups on the ground.

use bevy::prelude::*;

use super::cards::Rarity;
use super::data::{self, Stat};
use super::enemies::Loot;
use super::hero::Hero;
use super::units::{self, flat};
use super::{Owned, Rng, Run, Stats};

pub(super) const BAG_SLOTS: usize = 24;
pub(super) const SKILL_SLOTS: usize = data::MAX_ABILITIES;

/// Where a piece of gear is worn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Slot {
    Weapon,
    Head,
    Chest,
    Hands,
    Feet,
    Ring,
}

impl Slot {
    pub(super) const ALL: [Slot; 6] = [
        Slot::Weapon,
        Slot::Head,
        Slot::Chest,
        Slot::Hands,
        Slot::Feet,
        Slot::Ring,
    ];

    pub(super) fn index(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Slot::Weapon => "Main Hand",
            Slot::Head => "Head",
            Slot::Chest => "Chest",
            Slot::Hands => "Hands",
            Slot::Feet => "Feet",
            Slot::Ring => "Finger",
        }
    }

    /// The bonus every piece for this slot carries before its random rolls.
    pub(super) fn implicit(self) -> Stat {
        match self {
            Slot::Weapon => Stat::Damage,
            Slot::Head => Stat::Armor,
            Slot::Chest => Stat::MaxHp,
            Slot::Hands => Stat::Haste,
            Slot::Feet => Stat::Speed,
            Slot::Ring => Stat::Crit,
        }
    }

    /// `(base name, icons)`: one is picked per drop.
    pub(super) fn bases(self) -> &'static [(&'static str, &'static [&'static str])] {
        match self {
            Slot::Weapon => &[
                (
                    "Staff",
                    &[
                        "Interface\\Icons\\INV_Staff_01.blp",
                        "Interface\\Icons\\INV_Staff_02.blp",
                        "Interface\\Icons\\INV_Staff_04.blp",
                        "Interface\\Icons\\INV_Staff_06.blp",
                    ],
                ),
                (
                    "Sword",
                    &[
                        "Interface\\Icons\\INV_Sword_01.blp",
                        "Interface\\Icons\\INV_Sword_04.blp",
                        "Interface\\Icons\\INV_Sword_05.blp",
                    ],
                ),
                (
                    "Greatsword",
                    &[
                        "Interface\\Icons\\INV_Sword_06.blp",
                        "Interface\\Icons\\INV_Sword_08.blp",
                    ],
                ),
                (
                    "War Axe",
                    &[
                        "Interface\\Icons\\INV_Axe_01.blp",
                        "Interface\\Icons\\INV_Axe_04.blp",
                    ],
                ),
                (
                    "War Hammer",
                    &[
                        "Interface\\Icons\\INV_Hammer_01.blp",
                        "Interface\\Icons\\INV_Hammer_03.blp",
                        "Interface\\Icons\\INV_Hammer_04.blp",
                    ],
                ),
            ],
            Slot::Head => &[
                (
                    "Leather Hood",
                    &["Interface\\Icons\\INV_Helmet_04.blp"],
                ),
                (
                    "Mail Coif",
                    &[
                        "Interface\\Icons\\INV_Helmet_02.blp",
                        "Interface\\Icons\\INV_Helmet_03.blp",
                    ],
                ),
                (
                    "Plate Helm",
                    &[
                        "Interface\\Icons\\INV_Helmet_03.blp",
                        "Interface\\Icons\\INV_Helmet_06.blp",
                    ],
                ),
                (
                    "Eyepatch",
                    &["Interface\\Icons\\INV_Misc_Bandana_01.blp"],
                ),
            ],
            Slot::Chest => &[
                (
                    "Robe",
                    &[
                        "Interface\\Icons\\INV_Chest_Cloth_01.blp",
                        "Interface\\Icons\\INV_Chest_Cloth_02.blp",
                        "Interface\\Icons\\INV_Chest_Cloth_03.blp",
                        "Interface\\Icons\\INV_Chest_Cloth_04.blp",
                    ],
                ),
                (
                    "Leather Tunic",
                    &[
                        "Interface\\Icons\\INV_Chest_Leather_01.blp",
                        "Interface\\Icons\\INV_Chest_Fur.blp",
                        "Interface\\Icons\\INV_Chest_Wolf.blp",
                    ],
                ),
                (
                    "Chain Hauberk",
                    &["Interface\\Icons\\INV_Chest_Chain.blp"],
                ),
                (
                    "Plate Cuirass",
                    &[
                        "Interface\\Icons\\INV_Chest_Plate01.blp",
                        "Interface\\Icons\\INV_Chest_Plate02.blp",
                    ],
                ),
            ],
            Slot::Hands => &[
                (
                    "Cloth Gloves",
                    &["Interface\\Icons\\INV_Gauntlets_06.blp"],
                ),
                (
                    "Leather Gloves",
                    &["Interface\\Icons\\INV_Gauntlets_05.blp"],
                ),
                (
                    "Mail Gauntlets",
                    &[
                        "Interface\\Icons\\INV_Gauntlets_04.blp",
                        "Interface\\Icons\\INV_Gauntlets_09.blp",
                    ],
                ),
                (
                    "Plate Gauntlets",
                    &["Interface\\Icons\\INV_Gauntlets_05.blp"],
                ),
            ],
            Slot::Feet => &[
                (
                    "Cloth Boots",
                    &[
                        "Interface\\Icons\\INV_Boots_01.blp",
                        "Interface\\Icons\\INV_Boots_09.blp",
                    ],
                ),
                (
                    "Leather Boots",
                    &[
                        "Interface\\Icons\\INV_Boots_03.blp",
                        "Interface\\Icons\\INV_Boots_05.blp",
                    ],
                ),
                (
                    "Mail Boots",
                    &["Interface\\Icons\\INV_Boots_01.blp"],
                ),
                (
                    "Plate Greaves",
                    &["Interface\\Icons\\INV_Boots_01.blp"],
                ),
            ],
            Slot::Ring => &[(
                "Ring",
                &[
                    "Interface\\Icons\\INV_Jewelry_Ring_01.blp",
                    "Interface\\Icons\\INV_Jewelry_Ring_02.blp",
                    "Interface\\Icons\\INV_Jewelry_Ring_03.blp",
                    "Interface\\Icons\\INV_Jewelry_Ring_04.blp",
                    "Interface\\Icons\\INV_Jewelry_Ring_05.blp",
                    "Interface\\Icons\\INV_Jewelry_Ring_06.blp",
                ],
            )],
        }
    }

    /// Local mod: verified `ItemDisplayInfo.dbc` ids for each base in [`Self::bases`].
    pub(super) fn visuals(self, base_idx: usize) -> &'static [u32] {
        match self {
            Slot::Weapon => match base_idx {
                0 => &[472, 1193, 1201, 1190, 1376], // Staves
                1 => &[679, 862, 859],             // 1H Swords
                2 => &[563, 1203, 1207],           // 2H Swords
                3 => &[1384, 782],                 // Axes
                _ => &[1160, 1022, 1206],          // Maces / Hammers
            },
            Slot::Head => match base_idx {
                0 => &[1124, 1494],
                1 => &[1131, 1126, 1127],
                2 => &[1128, 1129],
                _ => &[1166],
            },
            Slot::Chest => match base_idx {
                0 => &[3241, 3216, 3391, 3134, 2183, 2470],
                1 => &[2106, 3719, 2019, 6239],
                2 => &[954, 3082],
                _ => &[5386, 4151, 6147],
            },
            Slot::Hands => match base_idx {
                0 => &[2164],
                1 => &[4470],
                2 => &[1407, 3085],
                _ => &[3773, 5389],
            },
            Slot::Feet => match base_idx {
                0 => &[2198, 4631],
                1 => &[2094],
                2 => &[2229],
                _ => &[5387],
            },
            Slot::Ring => &[],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ItemKind {
    Gear(Slot),
    /// A skill, by its ability key.
    Skill(&'static str),
    /// Local mod: a PoE-style Support Gem socketable into an active skill slot.
    Support(super::gems::SupportKind),
}

#[derive(Clone, Debug)]
pub(super) struct Item {
    pub name: String,
    pub kind: ItemKind,
    pub rarity: Rarity,
    /// An icon art path for gear/supports; a skill shows its spell's icon.
    pub icon: &'static str,
    /// Local mod: verified `ItemDisplayInfo.dbc` id shown on the 3D hero when worn (`0` for skills/rings/supports).
    pub display: u32,
    /// Gear bonuses, in the same units as the passive tree's.
    pub mods: Vec<(Stat, f32)>,
    /// A skill's rank.
    pub level: u8,
    /// Local mod: item level (used for temporary stat scaling).
    pub item_level: u32,
}

impl Item {
    pub(super) fn skill(key: &'static str, level: u8) -> Self {
        Self {
            name: String::new(),
            kind: ItemKind::Skill(key),
            rarity: Rarity::Rare,
            icon: "",
            display: 0,
            mods: Vec::new(),
            level,
            item_level: 1,
        }
    }

    pub(super) fn support(kind: super::gems::SupportKind) -> Self {
        Self {
            name: kind.name().to_string(),
            kind: ItemKind::Support(kind),
            rarity: Rarity::Rare,
            icon: kind.icon(),
            display: 0,
            mods: Vec::new(),
            level: 1,
            item_level: 1,
        }
    }

    pub(super) fn spell(&self) -> Option<u32> {
        match self.kind {
            ItemKind::Skill(key) => Some(data::ability(key).spell),
            ItemKind::Gear(_) | ItemKind::Support(_) => None,
        }
    }

    /// Gold for selling it.
    pub(super) fn value(&self) -> u32 {
        let base = match self.rarity {
            Rarity::Common => 5,
            Rarity::Uncommon => 15,
            Rarity::Rare => 40,
            Rarity::Epic => 100,
            Rarity::Legendary => 250,
        };
        let lv = self.item_level.max(u32::from(self.level.max(1)));
        base * lv
    }
}

/// What the hero carries: the worn gear, the skill slots, linked support gems, and the bag.
#[derive(Default)]
pub(super) struct Inventory {
    pub gear: [Option<Item>; 6],
    pub skills: [Option<Item>; SKILL_SLOTS],
    pub supports: [[Option<super::gems::SupportKind>; 2]; SKILL_SLOTS],
    pub bag: Vec<Option<Item>>,
}

impl Inventory {
    pub(super) fn bag_put(&mut self, item: Item) -> Result<(), Item> {
        if self.bag.len() < BAG_SLOTS {
            self.bag.resize(BAG_SLOTS, None);
        }
        match self.bag.iter_mut().find(|s| s.is_none()) {
            Some(s) => {
                *s = Some(item);
                Ok(())
            }
            None => Err(item),
        }
    }

    pub(super) fn bag_full(&self) -> bool {
        self.bag.len() >= BAG_SLOTS && self.bag.iter().all(Option::is_some)
    }
}

/// What happened to a pickup, for the banner.
pub(super) enum Taken {
    Equipped,
    Ranked(u8),
    Bagged,
    Full,
}

impl Run {
    /// Rebuild the cast list from the skill slots, keeping each skill's running cooldown.
    pub(super) fn sync_abilities(&mut self) {
        let old = std::mem::take(&mut self.abilities);
        for it in self.inv.skills.iter().flatten() {
            if let ItemKind::Skill(key) = it.kind {
                let def = data::ability(key);
                let cd = old.iter().find(|o| o.def.key == key).map_or(0.5, |o| o.cd);
                self.abilities.push(Owned {
                    def,
                    level: it.level,
                    cd,
                });
            }
        }
        self.version += 1;
    }

    /// A pickup lands: into an empty matching slot, onto a skill already slotted as a rank up, or
    /// into the bag.
    pub(super) fn take(&mut self, item: Item) -> Taken {
        let taken = match item.kind {
            ItemKind::Gear(slot) => {
                let g = &mut self.inv.gear[slot.index()];
                if g.is_none() {
                    *g = Some(item);
                    Taken::Equipped
                } else {
                    match self.inv.bag_put(item) {
                        Ok(()) => Taken::Bagged,
                        Err(_) => Taken::Full,
                    }
                }
            }
            ItemKind::Skill(key) => {
                if let Some(s) = self
                    .inv
                    .skills
                    .iter_mut()
                    .flatten()
                    .find(|s| s.kind == ItemKind::Skill(key))
                {
                    if s.level < data::MAX_ABILITY_LEVEL {
                        s.level += 1;
                        Taken::Ranked(s.level)
                    } else {
                        Taken::Full
                    }
                } else if let Some(free) = self.inv.skills.iter_mut().find(|s| s.is_none()) {
                    *free = Some(item);
                    Taken::Equipped
                } else {
                    match self.inv.bag_put(item) {
                        Ok(()) => Taken::Bagged,
                        Err(_) => Taken::Full,
                    }
                }
            }
            ItemKind::Support(_) => match self.inv.bag_put(item) {
                Ok(()) => Taken::Bagged,
                Err(_) => Taken::Full,
            },
        };
        self.sync_abilities();
        taken
    }

    /// Click on a bag item: wear gear, equip skill, or socket Support Gem into `selected_skill`.
    pub(super) fn equip_from_bag(&mut self, i: usize) -> Result<(), &'static str> {
        let Some(item) = self.inv.bag.get_mut(i).and_then(Option::take) else {
            return Err("");
        };
        match item.kind {
            ItemKind::Gear(slot) => {
                let old = self.inv.gear[slot.index()].replace(item);
                self.inv.bag[i] = old;
            }
            ItemKind::Skill(key) => {
                if let Some(s) = self
                    .inv
                    .skills
                    .iter_mut()
                    .flatten()
                    .find(|s| s.kind == ItemKind::Skill(key))
                {
                    // The same skill slotted already: the spare is worth a rank.
                    if s.level < data::MAX_ABILITY_LEVEL {
                        s.level += 1;
                    } else {
                        self.inv.bag[i] = Some(item);
                        return Err("That skill is at its highest rank.");
                    }
                } else if let Some(free) = self.inv.skills.iter_mut().find(|s| s.is_none()) {
                    *free = Some(item);
                } else {
                    self.inv.bag[i] = Some(item);
                    return Err("Skill slots are full: click a slotted skill to take it off.");
                }
            }
            ItemKind::Support(gem) => {
                let target_slot = self.selected_skill.min(SKILL_SLOTS - 1);
                let Some(Some(skill_item)) = self.inv.skills.get(target_slot) else {
                    self.inv.bag[i] = Some(item);
                    return Err("Select an occupied active skill slot first.");
                };
                let ItemKind::Skill(key) = skill_item.kind else {
                    self.inv.bag[i] = Some(item);
                    return Err("Select an occupied active skill slot first.");
                };
                if !super::gems::compatible(gem, data::ability(key)) {
                    self.inv.bag[i] = Some(item);
                    return Err("Support gem tags do not match that skill.");
                }
                let sockets = &mut self.inv.supports[target_slot];
                if let Some(free) = sockets.iter_mut().find(|s| s.is_none()) {
                    *free = Some(gem);
                } else {
                    let prev = sockets[0].replace(gem);
                    self.inv.bag[i] = prev.map(Item::support);
                }
            }
        }
        self.sync_abilities();
        Ok(())
    }

    /// Remove a Support Gem from `skill_slot` socket `sock` back into the bag.
    pub(super) fn unsocket_support(
        &mut self,
        skill_slot: usize,
        sock: usize,
    ) -> Result<(), &'static str> {
        if self.inv.bag_full() {
            return Err("Your bag is full.");
        }
        let Some(g) = self
            .inv
            .supports
            .get_mut(skill_slot)
            .and_then(|s| s.get_mut(sock))
            .and_then(Option::take)
        else {
            return Err("");
        };
        let _ = self.inv.bag_put(Item::support(g));
        self.version += 1;
        Ok(())
    }

    /// Click on worn gear: back into the bag.
    pub(super) fn unequip_gear(&mut self, slot: usize) -> Result<(), &'static str> {
        if self.inv.bag_full() {
            return Err("Your bag is full.");
        }
        let Some(item) = self.inv.gear.get_mut(slot).and_then(Option::take) else {
            return Err("");
        };
        let _ = self.inv.bag_put(item);
        self.version += 1;
        Ok(())
    }

    /// Click on a slotted skill: back into the bag (along with its linked support gems), keeping at least one.
    pub(super) fn unequip_skill(&mut self, slot: usize) -> Result<(), &'static str> {
        if self.inv.skills.iter().flatten().count() <= 1 {
            return Err("You need at least one skill.");
        }
        let gem_count = self
            .inv
            .supports
            .get(slot)
            .map_or(0, |s| s.iter().flatten().count());
        let free_bag = self.inv.bag.iter().filter(|s| s.is_none()).count()
            + BAG_SLOTS.saturating_sub(self.inv.bag.len());
        if free_bag < 1 + gem_count {
            return Err("Need more bag room to unequip skill and its gems.");
        }
        let Some(item) = self.inv.skills.get_mut(slot).and_then(Option::take) else {
            return Err("");
        };
        let _ = self.inv.bag_put(item);
        if let Some(socks) = self.inv.supports.get_mut(slot).map(std::mem::take) {
            for g in socks.into_iter().flatten() {
                let _ = self.inv.bag_put(Item::support(g));
            }
        }
        self.sync_abilities();
        Ok(())
    }

    /// Right click on a bag item: sell it for gold.
    pub(super) fn sell(&mut self, i: usize) -> Option<u32> {
        let item = self.inv.bag.get_mut(i).and_then(Option::take)?;
        let v = item.value();
        self.gold += v;
        self.version += 1;
        Some(v)
    }
}

/// Add one bonus onto the stats, as the passives always did: flat for some, a share for others.
pub(super) fn apply(s: &mut Stats, stat: Stat, v: f32) {
    match stat {
        Stat::Might => s.might += v,
        Stat::MaxHp => s.max_hp *= 1.0 + v,
        Stat::Speed => s.speed *= 1.0 + v,
        Stat::Regen => s.regen += v,
        Stat::Haste => s.haste += v,
        Stat::Area => s.area += v,
        Stat::Magnet => s.magnet *= 1.0 + v,
        Stat::Growth => s.growth += v,
        Stat::Armor => s.armor += v,
        Stat::Crit => s.crit += v,
        Stat::Strength => s.strength += v,
        Stat::Agility => s.agility += v,
        Stat::Intelligence => s.intelligence += v,
        Stat::Damage => s.damage += v,
        Stat::Reach => s.reach += v,
        Stat::SpellAmp => s.spell_amp += v,
        Stat::CritMult => s.crit_mult += v,
        Stat::DoubleHit => s.double_hit += v,
        Stat::FireAmp => s.fire_amp += v,
        Stat::FrostAmp => s.frost_amp += v,
        Stat::ShadowAmp => s.shadow_amp += v,
        Stat::HolyAmp => s.holy_amp += v,
        Stat::NatureAmp => s.nature_amp += v,
        Stat::PhysAmp => s.phys_amp += v,
    }
}

/// How a bonus reads on an item or a tree node: `+6% Attack speed`.
pub(super) fn mod_text(stat: Stat, v: f32) -> String {
    let pct = |v: f32| {
        let p = v * 100.0;
        if (p - p.round()).abs() < 0.05 {
            format!("{}%", p.round() as i64)
        } else {
            format!("{p:.1}%")
        }
    };
    let flat = |v: f32| {
        if (v - v.round()).abs() < 0.05 {
            format!("{}", v.round() as i64)
        } else {
            format!("{v:.1}")
        }
    };
    match stat {
        Stat::Might => format!("+{} Power", pct(v)),
        Stat::MaxHp => format!("+{} Health", pct(v)),
        Stat::Speed => format!("+{} Movement speed", pct(v)),
        Stat::Regen => format!("+{} Health per second", flat(v)),
        Stat::Haste => format!("+{} Attack speed", pct(v)),
        Stat::Area => format!("+{} Area of effect", pct(v)),
        Stat::Magnet => format!("+{} Pickup range", pct(v)),
        Stat::Growth => format!("+{} Experience", pct(v)),
        Stat::Armor => format!("+{} Armour", flat(v)),
        Stat::Crit => format!("+{} Critical strike", pct(v)),
        Stat::Strength => format!("+{} Strength", flat(v)),
        Stat::Agility => format!("+{} Agility", flat(v)),
        Stat::Intelligence => format!("+{} Intelligence", flat(v)),
        Stat::Damage => format!("+{} Flat Damage", flat(v)),
        Stat::Reach => format!("+{} Attack reach", pct(v)),
        Stat::SpellAmp => format!("+{} Spell amplifier", pct(v)),
        Stat::CritMult => format!("+{} Crit damage", pct(v)),
        Stat::DoubleHit => format!("+{} Extra attack chance", pct(v)),
        Stat::FireAmp => format!("+{} Fire damage", pct(v)),
        Stat::FrostAmp => format!("+{} Frost damage", pct(v)),
        Stat::ShadowAmp => format!("+{} Shadow damage", pct(v)),
        Stat::HolyAmp => format!("+{} Holy damage", pct(v)),
        Stat::NatureAmp => format!("+{} Nature damage", pct(v)),
        Stat::PhysAmp => format!("+{} Physical damage", pct(v)),
    }
}

/// Base roll range before temporary level/rarity scaling.
fn roll_range(stat: Stat) -> (f32, f32) {
    match stat {
        Stat::Might => (0.04, 0.10),
        Stat::MaxHp => (0.05, 0.12),
        Stat::Speed => (0.03, 0.07),
        Stat::Regen => (0.4, 1.4),
        Stat::Haste => (0.03, 0.08),
        Stat::Area => (0.05, 0.12),
        Stat::Magnet => (0.10, 0.25),
        Stat::Growth => (0.05, 0.12),
        Stat::Armor => (1.5, 4.0),
        Stat::Crit => (0.02, 0.05),
        Stat::Strength | Stat::Agility | Stat::Intelligence => (3.0, 7.0),
        Stat::Damage => (6.0, 14.0),
        Stat::Reach => (0.05, 0.14),
        Stat::SpellAmp => (0.06, 0.15),
        Stat::CritMult => (0.12, 0.28),
        Stat::DoubleHit => (0.04, 0.11),
        Stat::FireAmp
        | Stat::FrostAmp
        | Stat::ShadowAmp
        | Stat::HolyAmp
        | Stat::NatureAmp
        | Stat::PhysAmp => (0.07, 0.16),
    }
}

// TEMPORARY SCALING:
// Secondary mechanics (Attack speed / Haste, Crit chance, Crit damage, Reach, Speed, DoubleHit)
// intentionally scale with RARITY ONLY — NOT item level — so rare low-level gear stays exciting
// without late-game 100% crit/haste inflation. Primary power stats scale with BOTH item_level & rarity.
fn scales_with_level(stat: Stat) -> bool {
    !matches!(
        stat,
        Stat::Haste | Stat::Crit | Stat::CritMult | Stat::Reach | Stat::Speed | Stat::DoubleHit
    )
}

fn rarity_multiplier(rarity: Rarity) -> f32 {
    match rarity {
        Rarity::Common => 1.0,
        Rarity::Uncommon => 1.35,
        Rarity::Rare => 1.85,
        Rarity::Epic => 2.50,
        Rarity::Legendary => 3.40,
    }
}

/// The word a bonus lends an item's name: `Robe of Haste`.
fn suffix(stat: Stat) -> &'static str {
    match stat {
        Stat::Might => "Power",
        Stat::MaxHp => "the Bear",
        Stat::Speed => "Swiftness",
        Stat::Regen => "Renewal",
        Stat::Haste => "Haste",
        Stat::Area => "the Tempest",
        Stat::Magnet => "the Magpie",
        Stat::Growth => "Wisdom",
        Stat::Armor => "the Bulwark",
        Stat::Crit => "Precision",
        Stat::Strength => "the Titan",
        Stat::Agility => "the Falcon",
        Stat::Intelligence => "the Archmage",
        Stat::Damage => "Slaying",
        Stat::Reach => "Longreach",
        Stat::SpellAmp => "Sorcery",
        Stat::CritMult => "Devastation",
        Stat::DoubleHit => "Fury",
        Stat::FireAmp => "Cinders",
        Stat::FrostAmp => "Winter",
        Stat::ShadowAmp => "Shadows",
        Stat::HolyAmp => "Radiance",
        Stat::NatureAmp => "Storms",
        Stat::PhysAmp => "Might",
    }
}

const PREFIXES: &[&str] = &[
    "Dreadful", "Shimmering", "Runed", "Stormforged", "Gilded", "Ancient", "Blazing", "Frozen",
];

pub(super) const PRIMARY_AND_AMP_STATS: [Stat; 14] = [
    Stat::Strength,
    Stat::Agility,
    Stat::Intelligence,
    Stat::Damage,
    Stat::MaxHp,
    Stat::Armor,
    Stat::Regen,
    Stat::SpellAmp,
    Stat::PhysAmp,
    Stat::FireAmp,
    Stat::FrostAmp,
    Stat::ShadowAmp,
    Stat::HolyAmp,
    Stat::NatureAmp,
];

pub(super) const SECONDARY_AND_AMP_STATS: [Stat; 9] = [
    Stat::Haste,
    Stat::Crit,
    Stat::CritMult,
    Stat::Reach,
    Stat::Speed,
    Stat::Area,
    Stat::DoubleHit,
    Stat::Growth,
    Stat::Magnet,
];

fn roll_rarity(rng: &mut Rng, boss: bool) -> Rarity {
    let r = rng.f32();
    if boss {
        if r < 0.35 {
            Rarity::Epic
        } else {
            Rarity::Rare
        }
    } else if r < 0.04 {
        Rarity::Epic
    } else if r < 0.17 {
        Rarity::Rare
    } else if r < 0.50 {
        Rarity::Uncommon
    } else {
        Rarity::Common
    }
}

/// A fresh piece of gear; primary stats scale by item level + rarity, secondaries by rarity only.
pub(super) fn roll_gear(rng: &mut Rng, elapsed: f32, boss: bool) -> Item {
    let slot = Slot::ALL[rng.index(Slot::ALL.len())];
    let rarity = roll_rarity(rng, boss);
    let base_idx = rng.index(slot.bases().len());
    roll_gear_specific(rng, elapsed, slot, base_idx, rarity)
}

/// Local mod: roll gear for an explicit item level (drops, quartermaster, admin).
pub(super) fn roll_gear_for_level(
    rng: &mut Rng,
    item_level: u32,
    slot: Slot,
    base_idx: usize,
    rarity: Rarity,
) -> Item {
    let ilvl = item_level.max(1);
    let r_mult = rarity_multiplier(rarity);
    // TEMPORARY SCALING: linear per-ilvl boost paired with rarity multiplier.
    let lv_mult = 1.0 + 0.14 * (ilvl.saturating_sub(1) as f32);
    let roll = |rng: &mut Rng, stat: Stat| {
        let (lo, hi) = roll_range(stat);
        let mult = if scales_with_level(stat) {
            lv_mult * r_mult
        } else {
            r_mult
        };
        rng.range(lo, hi) * mult
    };
    let mut mods = vec![(slot.implicit(), roll(rng, slot.implicit()))];
    let extra = match rarity {
        Rarity::Common => 0,
        Rarity::Uncommon => 1,
        Rarity::Rare => 2,
        Rarity::Epic => 3,
        Rarity::Legendary => 4,
    };
    for k in 0..extra {
        let stat = if k % 2 == 0 {
            PRIMARY_AND_AMP_STATS[rng.index(PRIMARY_AND_AMP_STATS.len())]
        } else {
            SECONDARY_AND_AMP_STATS[rng.index(SECONDARY_AND_AMP_STATS.len())]
        };
        let v = roll(rng, stat);
        match mods.iter_mut().find(|(s, _)| *s == stat) {
            Some(m) => m.1 += v,
            None => mods.push((stat, v)),
        }
    }
    let bases = slot.bases();
    let idx = base_idx.min(bases.len().saturating_sub(1));
    let (base, icons) = bases[idx];
    let icon = icons[rng.index(icons.len())];
    let visuals = slot.visuals(idx);
    let display = if visuals.is_empty() {
        0
    } else {
        visuals[rng.index(visuals.len())]
    };
    let name = match rarity {
        Rarity::Common => base.to_string(),
        Rarity::Uncommon => format!("{base} of {}", suffix(mods[mods.len() - 1].0)),
        _ => format!(
            "{} {base} of {}",
            PREFIXES[rng.index(PREFIXES.len())],
            suffix(mods[mods.len() - 1].0)
        ),
    };
    Item {
        name,
        kind: ItemKind::Gear(slot),
        rarity,
        icon,
        display,
        mods,
        level: 1,
        item_level: ilvl,
    }
}

/// Local mod: roll a specific gear base and rarity using elapsed time fallback.
pub(super) fn roll_gear_specific(
    rng: &mut Rng,
    elapsed: f32,
    slot: Slot,
    base_idx: usize,
    rarity: Rarity,
) -> Item {
    let ilvl = 1 + (elapsed / 40.0).floor() as u32;
    roll_gear_for_level(rng, ilvl, slot, base_idx, rarity)
}

/// An item lying on the ground, waiting to be walked over.
#[derive(Component)]
pub(super) struct GroundItem {
    item: Item,
    pulled: bool,
    speed: f32,
}

/// Chances per kill: gear and skills; a boss always drops both.
/// Local mod: tuned down from 0.10/0.05 so skill slots don't fill in the first minute.
const GEAR_CHANCE: f32 = 0.08;
const SKILL_CHANCE: f32 = 0.025;

/// Kills drop gear and the class's skills.
pub(super) fn drop_items(
    mut commands: Commands,
    mut drops: MessageReader<Loot>,
    mut rng: ResMut<Rng>,
    mut run: ResMut<Run>,
) {
    let ilvl = (run.level as i32 + run.monster_level_offset).max(1) as u32;
    for d in drops.read() {
        if d.boss || rng.f32() < GEAR_CHANCE {
            let slot = Slot::ALL[rng.index(Slot::ALL.len())];
            let rarity = roll_rarity(&mut rng, d.boss);
            let base_idx = rng.index(slot.bases().len());
            let item = roll_gear_for_level(&mut rng, ilvl, slot, base_idx, rarity);
            spawn_ground(&mut commands, run.guid(), d.pos - Vec3::X * 0.8, item);
        }
        if d.boss || rng.f32() < SKILL_CHANCE {
            let pool = run.class.pool;
            if !pool.is_empty() {
                let key = pool[rng.index(pool.len())];
                spawn_ground(
                    &mut commands,
                    run.guid(),
                    d.pos - Vec3::Z * 0.8,
                    Item::skill(key, 1),
                );
            }
        }
    }
}

pub(super) fn spawn_ground(commands: &mut Commands, serial: u64, pos: Vec3, item: Item) {
    // `Sack01.mdx` for gear, `TreasureChest01.mdx` for skills & support gems.
    let (display, scale) = match item.kind {
        ItemKind::Gear(_) => (5511, 0.6),
        ItemKind::Skill(_) | ItemKind::Support(_) => (259, 0.35),
    };
    let e = units::spawn_object(commands, serial, display, scale, pos);
    commands.entity(e).insert(GroundItem {
        item,
        pulled: false,
        speed: 6.0,
    });
}

/// Items in reach fly to the hero and land in the slots or the bag.
pub(super) fn collect_items(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    spells: Option<Res<crate::ui_action::Spells>>,
    hero: Query<&Transform, (With<Hero>, Without<GroundItem>)>,
    mut items: Query<(Entity, &mut Transform, &mut GroundItem)>,
) {
    let Ok(h) = hero.single() else { return };
    if run.dead_t.is_some() {
        return;
    }
    let dt = time.delta_secs();
    let reach = run.stats().magnet;
    let target = h.translation + Vec3::Y;
    for (e, mut tf, mut g) in &mut items {
        let d = target - tf.translation;
        let dist = d.length();
        if !g.pulled && flat(d).length() <= reach {
            g.pulled = true;
        }
        if !g.pulled {
            continue;
        }
        if dist < 0.9 {
            let item = g.item.clone();
            let name = item_name(&item, spells.as_deref());
            let msg = match run.take(item) {
                Taken::Equipped => format!("Equipped {name}"),
                Taken::Ranked(r) => format!("{name} reaches rank {r}!"),
                Taken::Bagged => format!("{name} - in your bag (I)"),
                Taken::Full => format!("No room for {name}"),
            };
            run.banner = Some((msg, 2.5));
            commands.entity(e).despawn();
            continue;
        }
        g.speed += 30.0 * dt;
        tf.translation += d / dist * (g.speed * dt).min(dist);
    }
}

/// The name an item shows: a skill takes its spell's name.
pub(super) fn item_name(item: &Item, spells: Option<&crate::ui_action::Spells>) -> String {
    match item.kind {
        ItemKind::Skill(key) => {
            let def = data::ability(key);
            spells
                .and_then(|s| s.catalog.get(def.spell))
                .map(|d| d.name.clone())
                .unwrap_or_else(|| key.replace('_', " "))
        }
        ItemKind::Gear(_) | ItemKind::Support(_) => item.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temporary_scaling_keeps_secondary_stats_level_independent() {
        let mut rng_low = Rng(1234567);
        let mut rng_high = Rng(1234567);
        // Hands implicit is Stat::Haste (secondary: rarity only); Weapon implicit is Stat::Damage (primary: ilvl + rarity).
        let gloves_1 = roll_gear_for_level(&mut rng_low, 1, Slot::Hands, 0, Rarity::Common);
        let gloves_50 = roll_gear_for_level(&mut rng_high, 50, Slot::Hands, 0, Rarity::Common);
        assert!((gloves_1.mods[0].1 - gloves_50.mods[0].1).abs() < 0.0001);

        let mut rng_w1 = Rng(98765);
        let mut rng_w50 = Rng(98765);
        let wep_1 = roll_gear_for_level(&mut rng_w1, 1, Slot::Weapon, 0, Rarity::Common);
        let wep_50 = roll_gear_for_level(&mut rng_w50, 50, Slot::Weapon, 0, Rarity::Common);
        assert!(wep_50.mods[0].1 > wep_1.mods[0].1 * 5.0);
    }
}
