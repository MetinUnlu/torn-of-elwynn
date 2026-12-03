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
/// Local mod: skill experience per rank step (rank 2 at 120, rank 3 at 240 more...).
/// Local mod (VISION ch. 10): was 120; gems ranked up inside the first map.
const SKILL_XP_PER_RANK: f32 = 600.0;
pub(super) const SKILL_SLOTS: usize = data::MAX_ABILITIES;
/// Local mod: support gem sockets linked to each skill (PoE's links; three for stranger builds).
pub(super) const SUPPORT_SOCKETS: usize = 3;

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

    /// Local mod (VISION 8.8): the implicit a base carries, so the base is a choice: a Staff
    /// for casters, a War Axe for crit builds, Plate Greaves trade the boots' speed for life.
    pub(super) fn base_implicit(self, base: &str) -> Stat {
        match base {
            "Staff" => Stat::SpellAmp,
            "Sword" => Stat::Crit,
            "Greatsword" => Stat::Damage,
            "War Axe" => Stat::CritMult,
            "War Hammer" => Stat::PhysAmp,
            "Leather Hood" => Stat::Crit,
            "Mail Coif" => Stat::Armor,
            "Plate Helm" => Stat::MaxHp,
            "Eyepatch" => Stat::CritMult,
            "Robe" => Stat::SpellAmp,
            "Leather Tunic" => Stat::Agility,
            "Chain Hauberk" => Stat::Armor,
            "Plate Cuirass" => Stat::MaxHp,
            "Cloth Gloves" => Stat::Haste,
            "Leather Gloves" => Stat::Crit,
            "Mail Gauntlets" => Stat::DoubleHit,
            "Plate Gauntlets" => Stat::Damage,
            "Plate Greaves" => Stat::MaxHp,
            _ => self.implicit(),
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
    /// Local mod (VISION 8.8): each bonus's affix tier, parallel to `mods`: 1 (best) to 5, or 0
    /// for the implicit, specials and fixed (unique) bonuses. Shorter than `mods` on old saves.
    pub tiers: Vec<u8>,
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
            tiers: Vec::new(),
        }
    }

    /// Local mod (VISION 9.2): a support gem with quality `q` (percent).
    pub(super) fn support_q(kind: super::gems::SupportKind, q: u8) -> Self {
        let mut it = Self::support(kind);
        it.level = q.min(super::gems::MAX_QUALITY);
        it
    }

    pub(super) fn support(kind: super::gems::SupportKind) -> Self {
        Self {
            name: kind.name().to_string(),
            kind: ItemKind::Support(kind),
            rarity: Rarity::Rare,
            icon: kind.icon(),
            display: 0,
            mods: Vec::new(),
            // Local mod (VISION 9.2): a support's `level` is its quality in percent.
            level: 0,
            item_level: 1,
            tiers: Vec::new(),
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
        // Local mod (VISION ch. 10): a rarity base x (1 + 0.15 x item level); it was base x level,
        // which made one Epic worth thousands and the shop meaningless.
        let base = match self.rarity {
            Rarity::Common => 2.0,
            Rarity::Uncommon => 5.0,
            Rarity::Rare => 15.0,
            Rarity::Epic => 40.0,
            Rarity::Legendary => 100.0,
        };
        let lv = self.item_level.max(u32::from(self.level.max(1))) as f32;
        (base * (1.0 + 0.15 * lv)).round().max(1.0) as u32
    }
}

/// What the hero carries: the worn gear, the skill slots, linked support gems, and the bag.
#[derive(Default)]
pub(super) struct Inventory {
    pub gear: [Option<Item>; 6],
    pub skills: [Option<Item>; SKILL_SLOTS],
    pub supports: [[Option<super::gems::SupportKind>; SUPPORT_SOCKETS]; SKILL_SLOTS],
    /// Local mod (VISION 9.2): each socketed gem's quality, parallel to `supports`.
    pub quality: [[u8; SUPPORT_SOCKETS]; SKILL_SLOTS],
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
    /// Local mod: a duplicate skill banked half a rank of practice.
    Studied,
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
                    // Local mod (VISION ch. 10): a duplicate is half a rank of study, not a rank.
                    if s.level < data::MAX_ABILITY_LEVEL {
                        let level = s.level;
                        let need = Self::skill_xp_needed(level);
                        let bank = self.skill_xp.entry(key).or_insert(0.0);
                        *bank += need * 0.5;
                        if *bank >= need {
                            *bank -= need;
                            if let Some(s) = self
                                .inv
                                .skills
                                .iter_mut()
                                .flatten()
                                .find(|s| s.kind == ItemKind::Skill(key))
                            {
                                s.level += 1;
                                return Taken::Ranked(s.level);
                            }
                        }
                        Taken::Studied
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
                let q = item.level;
                let sockets = &mut self.inv.supports[target_slot];
                let quals = &mut self.inv.quality[target_slot];
                if let Some(k) = sockets.iter().position(Option::is_none) {
                    sockets[k] = Some(gem);
                    quals[k] = q;
                } else {
                    let prev = sockets[0].replace(gem);
                    let pq = std::mem::replace(&mut quals[0], q);
                    self.inv.bag[i] = prev.map(|g| Item::support_q(g, pq));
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
        let q = std::mem::take(&mut self.inv.quality[skill_slot][sock]);
        let _ = self.inv.bag_put(Item::support_q(g, q));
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
            let quals = self.inv.quality.get_mut(slot).map(std::mem::take).unwrap_or_default();
            for (g, q) in socks.into_iter().zip(quals) {
                if let Some(g) = g {
                    let _ = self.inv.bag_put(Item::support_q(g, q));
                }
            }
        }
        self.sync_abilities();
        Ok(())
    }

    /// Local mod: experience a skill needs to go from `level` to the next rank.
    pub(super) fn skill_xp_needed(level: u8) -> f32 {
        SKILL_XP_PER_RANK * f32::from(level.max(1))
    }

    /// Local mod: every slotted skill below the top rank earns `amount`; full bars rank up.
    pub(super) fn grant_skill_xp(&mut self, amount: f32) {
        let mut ranked: Vec<(&'static str, u8)> = Vec::new();
        for it in self.inv.skills.iter_mut().flatten() {
            let ItemKind::Skill(key) = it.kind else { continue };
            if it.level >= data::MAX_ABILITY_LEVEL {
                continue;
            }
            let bank = self.skill_xp.entry(key).or_insert(0.0);
            *bank += amount;
            let need = Self::skill_xp_needed(it.level);
            if *bank >= need {
                *bank -= need;
                it.level += 1;
                ranked.push((key, it.level));
            }
        }
        if let Some(&(key, level)) = ranked.last() {
            self.sync_abilities();
            let name = key.replace('_', " ");
            self.banner = Some((format!("Your {name} reaches rank {level} through use!"), 3.0));
        }
    }

    /// Right click on a bag item: sell it for gold.
    /// Local mod (VISION 8.25): order the bag best first: gear by rarity (uniques first) then
    /// item level, then skills, then support gems; empty slots last.
    pub(super) fn sort_bag(&mut self) {
        let rank = |it: &Item| {
            let kind = match it.kind {
                ItemKind::Gear(_) => 0,
                ItemKind::Skill(_) => 1,
                ItemKind::Support(_) => 2,
            };
            let rarity = Rarity::ALL.iter().position(|r| *r == it.rarity).unwrap_or(0);
            (kind, std::cmp::Reverse(rarity), std::cmp::Reverse(it.item_level), it.name.clone())
        };
        let mut items: Vec<Item> = self.inv.bag.iter_mut().filter_map(Option::take).collect();
        items.sort_by_key(|it| rank(it));
        for (slot, it) in self.inv.bag.iter_mut().zip(items.into_iter().map(Some).chain(std::iter::repeat(None))) {
            *slot = it;
        }
        self.version += 1;
    }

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
        Stat::LifeLeech => s.life_leech += v,
        Stat::LifeOnKill => s.life_on_kill += v,
        Stat::Thorns => s.thorns += v,
        Stat::Dodge => s.dodge += v,
        Stat::Fortify => s.fortify += v,
        Stat::MagicFind => s.magic_find += v,
        Stat::GoldFind => s.gold_find += v,
        Stat::SkillLevels => s.skill_levels += v,
        Stat::Projectiles => s.projectiles += v,
        Stat::BossDamage => s.boss_damage += v,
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
    // Local mod: a negative value (a keystone's price) reads "-12% Health", not "+-12%".
    let text = match stat {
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
        Stat::LifeLeech => format!("{} of damage leeched as Life", pct(v)),
        Stat::LifeOnKill => format!("+{} Life gained on kill", flat(v)),
        Stat::Thorns => format!("Reflects {} damage to attackers", flat(v)),
        Stat::Dodge => format!("+{} Chance to dodge hits", pct(v)),
        Stat::Fortify => format!("{} less damage taken", pct(v)),
        Stat::MagicFind => format!("+{} Magic find (more and better items)", pct(v)),
        Stat::GoldFind => format!("+{} Gold found", pct(v)),
        Stat::SkillLevels => format!("+{} to all Skill levels", flat(v)),
        Stat::Projectiles => format!("+{} Projectiles", flat(v)),
        Stat::BossDamage => format!("+{} Damage to bosses and elites", pct(v)),
    };
    text.replace("+-", "-")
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
        Stat::LifeLeech => (0.008, 0.02),
        Stat::LifeOnKill => (2.0, 5.0),
        Stat::Thorns => (4.0, 10.0),
        Stat::Dodge => (0.03, 0.07),
        Stat::Fortify => (0.03, 0.07),
        Stat::MagicFind => (0.08, 0.20),
        Stat::GoldFind => (0.12, 0.30),
        Stat::SkillLevels | Stat::Projectiles => (1.0, 1.0),
        Stat::BossDamage => (0.08, 0.18),
    }
}

// TEMPORARY SCALING:
// Secondary mechanics (Attack speed / Haste, Crit chance, Crit damage, Reach, Speed, DoubleHit)
// intentionally scale with RARITY ONLY — NOT item level — so rare low-level gear stays exciting
// without late-game 100% crit/haste inflation. Primary power stats scale with BOTH item_level & rarity.
fn scales_with_level(stat: Stat) -> bool {
    !matches!(
        stat,
        Stat::Haste
            | Stat::Crit
            | Stat::CritMult
            | Stat::Reach
            | Stat::Speed
            | Stat::DoubleHit
            | Stat::LifeLeech
            | Stat::Dodge
            | Stat::Fortify
            | Stat::MagicFind
            | Stat::GoldFind
            | Stat::SkillLevels
            | Stat::Projectiles
            | Stat::BossDamage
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
        Stat::LifeLeech => "the Leech",
        Stat::LifeOnKill => "the Vulture",
        Stat::Thorns => "Thorns",
        Stat::Dodge => "Evasion",
        Stat::Fortify => "the Fortress",
        Stat::MagicFind => "Fortune",
        Stat::GoldFind => "Greed",
        Stat::SkillLevels => "Mastery",
        Stat::Projectiles => "Volleys",
        Stat::BossDamage => "the Slayer",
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

/// Local mod: build-defining specials; Rare gear may roll one, Epic always does.
const SPECIALS: [Stat; 10] = [
    Stat::LifeLeech,
    Stat::LifeOnKill,
    Stat::Thorns,
    Stat::Dodge,
    Stat::Fortify,
    Stat::MagicFind,
    Stat::GoldFind,
    Stat::SkillLevels,
    Stat::Projectiles,
    Stat::BossDamage,
];

/// A special that suits the slot: +skills only on weapon, head or ring, +projectiles only on
/// weapon or hands, so those stay rare and slot-defining.
fn special_for(rng: &mut Rng, slot: Slot) -> Stat {
    let stat = SPECIALS[rng.index(SPECIALS.len())];
    match stat {
        Stat::SkillLevels if !matches!(slot, Slot::Weapon | Slot::Head | Slot::Ring) => {
            Stat::LifeLeech
        }
        Stat::Projectiles if !matches!(slot, Slot::Weapon | Slot::Hands) => Stat::Dodge,
        s => s,
    }
}

fn roll_rarity(rng: &mut Rng, boss: bool) -> Rarity {
    roll_rarity_mf(rng, boss, 0.0)
}

/// Local mod: magic find shrinks the roll, so the better tiers come up more often.
fn roll_rarity_mf(rng: &mut Rng, boss: bool, mf: f32) -> Rarity {
    let r = rng.f32() / (1.0 + mf.max(0.0));
    if boss {
        if r < 0.35 {
            Rarity::Epic
        } else {
            Rarity::Rare
        }
    } else if r < 0.02 {
        Rarity::Epic
    } else if r < 0.14 {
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

/// Local mod (VISION 8.8): which side of an item a bonus lives on. Power, life and defences are
/// prefixes; speed, crit, reach and the like are suffixes (PoE's split).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Side {
    Prefix,
    Suffix,
}

pub(super) fn affix_side(stat: Stat) -> Option<Side> {
    if PRIMARY_AND_AMP_STATS.contains(&stat) {
        Some(Side::Prefix)
    } else if SECONDARY_AND_AMP_STATS.contains(&stat) {
        Some(Side::Suffix)
    } else {
        None
    }
}

/// Value multiplier of each tier, T1 first; T5 matches an old Magic roll, T1 beats an old Epic.
const TIER_MULT: [f32; 5] = [2.4, 1.9, 1.5, 1.2, 0.9];
/// The item level each tier first appears at, T1 first.
const TIER_ILVL: [u32; 5] = [36, 24, 14, 6, 1];
/// Rolling weights, T1 first: low tiers are common, T1 is a find.
const TIER_WEIGHT: [f32; 5] = [1.5, 3.0, 5.0, 8.0, 10.0];
/// At most this many prefixes and this many suffixes.
pub(super) const MAX_PER_SIDE: usize = 3;

/// The best tier (1-5) an item of this level can roll.
pub(super) fn best_tier(ilvl: u32) -> u8 {
    (0..5).find(|&k| ilvl >= TIER_ILVL[k]).map_or(5, |k| k as u8 + 1)
}

fn roll_tier(rng: &mut Rng, ilvl: u32) -> u8 {
    let best = usize::from(best_tier(ilvl)) - 1;
    let total: f32 = TIER_WEIGHT[best..].iter().sum();
    let mut r = rng.f32() * total;
    for (k, w) in TIER_WEIGHT.iter().enumerate().skip(best) {
        if r < *w {
            return k as u8 + 1;
        }
        r -= w;
    }
    5
}

/// How many affixes each rarity rolls: (min, max). Magic keeps one per side.
fn affix_count(rarity: Rarity) -> (usize, usize) {
    match rarity {
        Rarity::Common => (0, 0),
        Rarity::Uncommon => (1, 2),
        Rarity::Rare => (3, 4),
        Rarity::Epic => (4, 6),
        Rarity::Legendary => (6, 6),
    }
}

/// Local mod (VISION 8.8): the implicit, then up to three prefixes and three suffixes with tiers
/// gated by item level (prefixes first, then suffixes), then the specials. Epic guarantees one
/// affix at the best two tiers the item level allows.
// Local mod: production code rolls through `roll_affixes_with` (the base's implicit); tests keep this.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn roll_affixes(
    rng: &mut Rng,
    ilvl: u32,
    slot: Slot,
    rarity: Rarity,
) -> (Vec<(Stat, f32)>, Vec<u8>) {
    roll_affixes_with(rng, ilvl, slot, rarity, slot.implicit())
}

/// [`roll_affixes`] for a base whose implicit is `implicit` (see [`Slot::base_implicit`]).
pub(super) fn roll_affixes_with(
    rng: &mut Rng,
    ilvl: u32,
    slot: Slot,
    rarity: Rarity,
    implicit: Stat,
) -> (Vec<(Stat, f32)>, Vec<u8>) {
    let lv_mult = 1.0 + 0.14 * (ilvl.saturating_sub(1) as f32);
    let (lo, hi) = roll_range(implicit);
    let imp_mult = if scales_with_level(implicit) { lv_mult } else { 1.0 };
    let mut mods = vec![(implicit, rng.range(lo, hi) * imp_mult * rarity_multiplier(rarity).sqrt())];
    let mut tiers = vec![0u8];

    let (min, max) = affix_count(rarity);
    let n = min + rng.index(max - min + 1);
    let per_side = if rarity == Rarity::Uncommon { 1 } else { MAX_PER_SIDE };
    let mut picked: Vec<(Side, Stat, u8, f32)> = Vec::new();
    for k in 0..n {
        let count = |side: Side, v: &[(Side, Stat, u8, f32)]| v.iter().filter(|a| a.0 == side).count();
        let room: Vec<Side> = [Side::Prefix, Side::Suffix]
            .into_iter()
            .filter(|&sd| count(sd, &picked) < per_side)
            .collect();
        if room.is_empty() {
            break;
        }
        let side = room[rng.index(room.len())];
        let pool: &[Stat] = match side {
            Side::Prefix => &PRIMARY_AND_AMP_STATS,
            Side::Suffix => &SECONDARY_AND_AMP_STATS,
        };
        let free: Vec<Stat> = pool
            .iter()
            .copied()
            .filter(|s| *s != implicit && !picked.iter().any(|a| a.1 == *s))
            .collect();
        if free.is_empty() {
            continue;
        }
        let stat = free[rng.index(free.len())];
        let mut tier = roll_tier(rng, ilvl);
        // Epic: the first affix is at one of the two best tiers this item level allows.
        if rarity == Rarity::Epic && k == 0 {
            tier = (best_tier(ilvl) + u8::from(rng.f32() < 0.5)).min(5);
        }
        let (lo, hi) = roll_range(stat);
        let lv = if scales_with_level(stat) { lv_mult } else { 1.0 };
        let v = rng.range(lo, hi) * TIER_MULT[usize::from(tier) - 1] * lv;
        picked.push((side, stat, tier, v));
    }
    picked.sort_by_key(|a| (a.0 == Side::Suffix, a.2));
    for (_, stat, tier, v) in picked {
        mods.push((stat, v));
        tiers.push(tier);
    }
    // Specials: Rare half the time, Epic once, Legendary twice (unranked).
    let specials = match rarity {
        Rarity::Rare => usize::from(rng.f32() < 0.5),
        Rarity::Epic => 1,
        Rarity::Legendary => 2,
        _ => 0,
    };
    for _ in 0..specials {
        let stat = special_for(rng, slot);
        if mods.iter().any(|(s, _)| *s == stat) {
            continue;
        }
        let (lo, hi) = roll_range(stat);
        let v = if matches!(stat, Stat::SkillLevels | Stat::Projectiles) {
            lo
        } else {
            let lv = if scales_with_level(stat) { lv_mult.sqrt() } else { 1.0 };
            rng.range(lo, hi) * lv * rarity_multiplier(rarity).sqrt()
        };
        mods.push((stat, v));
        tiers.push(0);
    }
    (mods, tiers)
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
    let bases = slot.bases();
    let idx = base_idx.min(bases.len().saturating_sub(1));
    let (base, icons) = bases[idx];
    let (mods, tiers) = roll_affixes_with(rng, ilvl, slot, rarity, slot.base_implicit(base));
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
        tiers,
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

// ── Local mod: the forge (Smith Argus). Gold sinks that let a good base become a great item. ──

fn rarity_rank(r: Rarity) -> u32 {
    match r {
        Rarity::Common => 1,
        Rarity::Uncommon => 2,
        Rarity::Rare => 4,
        Rarity::Epic => 8,
        Rarity::Legendary => 16,
    }
}

/// What the forge can do to an item, and why not when it can't.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Craft {
    /// Reroll every bonus, keeping slot, base and rarity.
    Reforge,
    /// Raise the rarity one tier and reroll at the new tier.
    Upgrade,
    /// Add one build-defining special the item does not have yet.
    Imbue,
    /// Local mod (VISION 8.8): add one random affix if the item has room (PoE's Exalted Orb).
    Augment,
    /// Local mod (VISION 8.8): remove one random affix (PoE's Orb of Annulment).
    Annul,
}

/// How many prefixes or suffixes an item may hold for its rarity.
pub(super) fn side_cap(rarity: Rarity) -> usize {
    match rarity {
        Rarity::Common => 0,
        Rarity::Uncommon => 1,
        _ => MAX_PER_SIDE,
    }
}

/// The item's ranked affixes on one side.
fn side_count(it: &Item, side: Side) -> usize {
    it.mods
        .iter()
        .zip(it.tiers.iter())
        .filter(|((s, _), t)| **t > 0 && affix_side(*s) == Some(side))
        .count()
}

impl Craft {
    pub(super) fn label(self) -> &'static str {
        match self {
            Craft::Reforge => "Reforge",
            Craft::Upgrade => "Upgrade Rarity",
            Craft::Imbue => "Imbue Special",
            Craft::Augment => "Augment",
            Craft::Annul => "Annul",
        }
    }

    pub(super) fn blurb(self) -> &'static str {
        match self {
            Craft::Reforge => "Reroll every bonus. Keeps the base, slot and rarity.",
            Craft::Upgrade => "Raise the quality one tier (up to Epic) and reroll at that tier.",
            Craft::Imbue => "Add a special (leech, dodge, +skills, projectiles...). Max 2 specials.",
            Craft::Augment => "Add one random prefix or suffix, if the item has room. A gamble upward.",
            Craft::Annul => "Remove one random prefix or suffix. Might take the one you hate, or the T1.",
        }
    }

    /// Gold the forge asks, or the reason it refuses.
    pub(super) fn cost(self, it: &Item) -> Result<u32, &'static str> {
        let ItemKind::Gear(_) = it.kind else {
            return Err("Only gear can be forged.");
        };
        if it.rarity == Rarity::Legendary {
            return Err("A unique's power is fixed: the forge cannot change it.");
        }
        let lv = it.item_level.max(1);
        // Local mod (VISION ch. 10): prices cut to the new economy (a Normal map pays ~300-1,500
        // gold): one map's gold buys one real craft. They were sized for ~4,000 gold a map.
        match self {
            Craft::Reforge => Ok(6 * lv * rarity_rank(it.rarity)),
            Craft::Upgrade => match it.rarity {
                Rarity::Epic => Err("Already Epic: the forge cannot go higher."),
                r => Ok(20 * lv * rarity_rank(r)),
            },
            Craft::Augment => {
                let cap = side_cap(it.rarity);
                if side_count(it, Side::Prefix) >= cap && side_count(it, Side::Suffix) >= cap {
                    Err("No room: this item already has every prefix and suffix its rarity allows.")
                } else {
                    Ok(100 + 30 * lv)
                }
            }
            Craft::Annul => {
                if it.tiers.iter().all(|t| *t == 0) {
                    Err("Nothing to annul: this item has no ranked affixes.")
                } else {
                    Ok(40 + 15 * lv)
                }
            }
            Craft::Imbue => {
                let specials = it.mods.iter().filter(|(s, _)| SPECIALS.contains(s)).count();
                if it.rarity == Rarity::Common {
                    Err("Common gear cannot hold a special: upgrade it first.")
                } else if specials >= 2 {
                    Err("This item already holds two specials.")
                } else {
                    Ok(60 + 20 * lv)
                }
            }
        }
    }
}

// ---- Local mod (VISION 9.4): the crafting bench ----

/// The bench's recipes, one taught by the first clear of each atlas map (`waypoint::ATLAS_PATH`
/// order): the stat it adds. Each is a fixed, middle-of-T3 value for the item's level.
pub(super) const RECIPES: [Stat; 6] =
    [Stat::Damage, Stat::MaxHp, Stat::Crit, Stat::Haste, Stat::SpellAmp, Stat::Speed];

/// The affix tier that marks a bench craft (shown as "crafted"; at most one per item).
pub(super) const CRAFTED_TIER: u8 = 9;

/// The exact value a bench craft of `stat` adds at item level `ilvl`.
pub(super) fn bench_value(stat: Stat, ilvl: u32) -> f32 {
    let (lo, hi) = roll_range(stat);
    let lv = if scales_with_level(stat) {
        1.0 + 0.14 * (ilvl.max(1).saturating_sub(1) as f32)
    } else {
        1.0
    };
    (lo + hi) * 0.5 * TIER_MULT[2] * lv
}

/// What a bench craft of `stat` costs on `it`, or why it cannot be done.
pub(super) fn bench_cost(it: &Item, stat: Stat) -> Result<u32, &'static str> {
    if !matches!(it.kind, ItemKind::Gear(_)) {
        return Err("Only gear can take a bench craft.");
    }
    if it.rarity == Rarity::Legendary {
        return Err("A unique's power is fixed.");
    }
    if it.tiers.contains(&CRAFTED_TIER) {
        return Err("Already holds a crafted affix: remove it first.");
    }
    if it.mods.iter().any(|(s, _)| *s == stat) {
        return Err("The item already has that stat.");
    }
    let Some(side) = affix_side(stat) else {
        return Err("Not a bench affix.");
    };
    if side_count(it, side) >= side_cap(it.rarity) {
        return Err(match side {
            Side::Prefix => "No free prefix.",
            Side::Suffix => "No free suffix.",
        });
    }
    Ok(40 + 10 * it.item_level.max(1))
}

/// Add the bench affix (the caller has checked and paid [`bench_cost`]).
pub(super) fn bench_craft(it: &mut Item, stat: Stat) {
    it.tiers.resize(it.mods.len(), 0);
    it.mods.push((stat, bench_value(stat, it.item_level)));
    it.tiers.push(CRAFTED_TIER);
}

/// Remove the item's crafted affix, if it has one; free, so a bench craft is never a trap.
pub(super) fn bench_remove(it: &mut Item) -> bool {
    it.tiers.resize(it.mods.len(), 0);
    let Some(k) = it.tiers.iter().position(|t| *t == CRAFTED_TIER) else {
        return false;
    };
    it.mods.remove(k);
    it.tiers.remove(k);
    true
}

/// Apply a craft to an item in place (the caller has checked and paid [`Craft::cost`]).
pub(super) fn craft(rng: &mut Rng, it: &mut Item, what: Craft) {
    let ItemKind::Gear(slot) = it.kind else { return };
    let ilvl = it.item_level.max(1);
    match what {
        Craft::Reforge => {
            let implicit = it.mods.first().map_or(slot.implicit(), |m| m.0);
            (it.mods, it.tiers) = roll_affixes_with(rng, ilvl, slot, it.rarity, implicit);
        }
        Craft::Augment => {
            it.tiers.resize(it.mods.len(), 0);
            let cap = side_cap(it.rarity);
            let room: Vec<Side> = [Side::Prefix, Side::Suffix]
                .into_iter()
                .filter(|&sd| side_count(it, sd) < cap)
                .collect();
            if !room.is_empty() {
                let side = room[rng.index(room.len())];
                let pool: &[Stat] = match side {
                    Side::Prefix => &PRIMARY_AND_AMP_STATS,
                    Side::Suffix => &SECONDARY_AND_AMP_STATS,
                };
                let free: Vec<Stat> =
                    pool.iter().copied().filter(|s| !it.mods.iter().any(|m| m.0 == *s)).collect();
                if !free.is_empty() {
                    let stat = free[rng.index(free.len())];
                    let tier = roll_tier(rng, ilvl);
                    let (lo, hi) = roll_range(stat);
                    let lv = if scales_with_level(stat) {
                        1.0 + 0.14 * (ilvl.saturating_sub(1) as f32)
                    } else {
                        1.0
                    };
                    it.mods.push((stat, rng.range(lo, hi) * TIER_MULT[usize::from(tier) - 1] * lv));
                    it.tiers.push(tier);
                }
            }
        }
        Craft::Annul => {
            it.tiers.resize(it.mods.len(), 0);
            let ranked: Vec<usize> = (0..it.mods.len()).filter(|&k| it.tiers[k] > 0).collect();
            if !ranked.is_empty() {
                let k = ranked[rng.index(ranked.len())];
                it.mods.remove(k);
                it.tiers.remove(k);
            }
        }
        Craft::Upgrade => {
            it.rarity = match it.rarity {
                Rarity::Common => Rarity::Uncommon,
                Rarity::Uncommon => Rarity::Rare,
                _ => Rarity::Epic,
            };
            let implicit = it.mods.first().map_or(slot.implicit(), |m| m.0);
            (it.mods, it.tiers) = roll_affixes_with(rng, ilvl, slot, it.rarity, implicit);
        }
        Craft::Imbue => {
            for _ in 0..12 {
                let stat = special_for(rng, slot);
                if it.mods.iter().any(|(s, _)| *s == stat) {
                    continue;
                }
                let (lo, hi) = roll_range(stat);
                let v = if matches!(stat, Stat::SkillLevels | Stat::Projectiles) {
                    lo
                } else {
                    rng.range(lo, hi) * rarity_multiplier(it.rarity).sqrt()
                };
                it.tiers.resize(it.mods.len(), 0);
                it.mods.push((stat, v));
                it.tiers.push(0);
                break;
            }
        }
    }
    // A fresh name for a fresh item: "<Prefix> <Base> of <last bonus>".
    let base = it.name.split(" of ").next().unwrap_or(&it.name).to_string();
    let base = base
        .split_whitespace()
        .last()
        .unwrap_or("Item")
        .to_string();
    if let Some(&(last, _)) = it.mods.last() {
        it.name = match it.rarity {
            Rarity::Common => base,
            Rarity::Uncommon => format!("{base} of {}", suffix(last)),
            _ => format!("{} {base} of {}", PREFIXES[rng.index(PREFIXES.len())], suffix(last)),
        };
    }
}

/// Local mod: a named unique (orange), with fixed bonuses that define a build.
struct UniqueDef {
    name: &'static str,
    slot: Slot,
    icon: &'static str,
    mods: &'static [(Stat, f32)],
}

static UNIQUES: &[UniqueDef] = &[
    UniqueDef {
        name: "Thunderfury, Blessed Blade of the Windseeker",
        slot: Slot::Weapon,
        icon: "Interface\\Icons\\INV_Sword_39.blp",
        mods: &[
            (Stat::NatureAmp, 0.60),
            (Stat::Haste, 0.15),
            (Stat::Projectiles, 1.0),
            (Stat::Damage, 20.0),
        ],
    },
    UniqueDef {
        name: "Sulfuras, Hand of Ragnaros",
        slot: Slot::Weapon,
        icon: "Interface\\Icons\\INV_Hammer_Unique_Sulfuras.blp",
        mods: &[
            (Stat::FireAmp, 0.70),
            (Stat::Area, 0.30),
            (Stat::Damage, 30.0),
            (Stat::Strength, 12.0),
        ],
    },
    UniqueDef {
        name: "Greatstaff of the Guardian",
        slot: Slot::Weapon,
        icon: "Interface\\Icons\\INV_Staff_Medivh.blp",
        mods: &[
            (Stat::SpellAmp, 0.40),
            (Stat::SkillLevels, 2.0),
            (Stat::Intelligence, 20.0),
            (Stat::Haste, 0.10),
        ],
    },
    UniqueDef {
        name: "Ashkandi, Greatsword of the Brotherhood",
        slot: Slot::Weapon,
        icon: "Interface\\Icons\\INV_Sword_50.blp",
        mods: &[
            (Stat::PhysAmp, 0.55),
            (Stat::CritMult, 0.60),
            (Stat::DoubleHit, 0.15),
            (Stat::Strength, 15.0),
        ],
    },
    UniqueDef {
        name: "Crown of the Fallen King",
        slot: Slot::Head,
        icon: "Interface\\Icons\\INV_Crown_01.blp",
        mods: &[
            (Stat::SkillLevels, 1.0),
            (Stat::MaxHp, 0.15),
            (Stat::Crit, 0.06),
            (Stat::MagicFind, 0.30),
        ],
    },
    UniqueDef {
        name: "Robes of the Archmage",
        slot: Slot::Chest,
        icon: "Interface\\Icons\\INV_Chest_Cloth_25.blp",
        mods: &[
            (Stat::SpellAmp, 0.30),
            (Stat::FireAmp, 0.20),
            (Stat::FrostAmp, 0.20),
            (Stat::Intelligence, 18.0),
            (Stat::MaxHp, 0.10),
        ],
    },
    UniqueDef {
        name: "Gauntlets of Annihilation",
        slot: Slot::Hands,
        icon: "Interface\\Icons\\INV_Gauntlets_29.blp",
        mods: &[
            (Stat::PhysAmp, 0.35),
            (Stat::DoubleHit, 0.12),
            (Stat::LifeLeech, 0.03),
            (Stat::Projectiles, 1.0),
        ],
    },
    UniqueDef {
        name: "Boots of the Shadow Flame",
        slot: Slot::Feet,
        icon: "Interface\\Icons\\INV_Boots_05.blp",
        mods: &[
            (Stat::Speed, 0.18),
            (Stat::Dodge, 0.15),
            (Stat::ShadowAmp, 0.30),
            (Stat::Agility, 12.0),
        ],
    },
    UniqueDef {
        name: "Band of Accuria",
        slot: Slot::Ring,
        icon: "Interface\\Icons\\INV_Jewelry_Ring_15.blp",
        mods: &[
            (Stat::Crit, 0.12),
            (Stat::CritMult, 0.45),
            (Stat::Agility, 10.0),
            (Stat::BossDamage, 0.25),
        ],
    },
    // Local mod: second wave of uniques, one playstyle each.
    UniqueDef {
        name: "Rhok'delar, Longbow of the Ancient Keepers",
        slot: Slot::Weapon,
        icon: "Interface\\Icons\\INV_Weapon_Bow_05.blp",
        mods: &[
            (Stat::Projectiles, 2.0),
            (Stat::Reach, 0.25),
            (Stat::Agility, 18.0),
            (Stat::Might, -0.10),
        ],
    },
    UniqueDef {
        name: "Benediction, the Light's Mercy",
        slot: Slot::Weapon,
        icon: "Interface\\Icons\\INV_Staff_13.blp",
        mods: &[
            (Stat::HolyAmp, 0.55),
            (Stat::Regen, 4.0),
            (Stat::LifeLeech, 0.02),
            (Stat::Intelligence, 14.0),
        ],
    },
    UniqueDef {
        name: "Helm of the Executioner",
        slot: Slot::Head,
        icon: "Interface\\Icons\\INV_Helmet_14.blp",
        mods: &[
            (Stat::CritMult, 0.70),
            (Stat::BossDamage, 0.30),
            (Stat::MaxHp, -0.10),
        ],
    },
    UniqueDef {
        name: "Breastplate of the Undying",
        slot: Slot::Chest,
        icon: "Interface\\Icons\\INV_Chest_Plate04.blp",
        mods: &[
            (Stat::MaxHp, 0.35),
            (Stat::Fortify, 0.15),
            (Stat::Armor, 12.0),
            (Stat::Speed, -0.08),
        ],
    },
    UniqueDef {
        name: "Shadowcraft Tunic",
        slot: Slot::Chest,
        icon: "Interface\\Icons\\INV_Chest_Leather_03.blp",
        mods: &[
            (Stat::Dodge, 0.18),
            (Stat::DoubleHit, 0.12),
            (Stat::ShadowAmp, 0.25),
            (Stat::Agility, 12.0),
        ],
    },
    UniqueDef {
        name: "Gloves of the Hypnotic Flame",
        slot: Slot::Hands,
        icon: "Interface\\Icons\\INV_Gauntlets_12.blp",
        mods: &[
            (Stat::FireAmp, 0.40),
            (Stat::Haste, 0.15),
            (Stat::Area, 0.20),
        ],
    },
    UniqueDef {
        name: "Sabatons of the Juggernaut",
        slot: Slot::Feet,
        icon: "Interface\\Icons\\INV_Boots_Plate_03.blp",
        mods: &[
            (Stat::Thorns, 25.0),
            (Stat::Armor, 10.0),
            (Stat::LifeOnKill, 6.0),
            (Stat::Speed, -0.05),
        ],
    },
    UniqueDef {
        name: "Ring of the Gilded Hoard",
        slot: Slot::Ring,
        icon: "Interface\\Icons\\INV_Jewelry_Ring_33.blp",
        mods: &[
            (Stat::MagicFind, 0.50),
            (Stat::GoldFind, 0.60),
            (Stat::Growth, 0.15),
        ],
    },
    UniqueDef {
        name: "Signet of the Unbroken",
        slot: Slot::Ring,
        icon: "Interface\\Icons\\INV_Jewelry_Ring_24.blp",
        mods: &[
            (Stat::Fortify, 0.15),
            (Stat::LifeOnKill, 8.0),
            (Stat::Regen, 3.0),
            (Stat::Thorns, 20.0),
        ],
    },
];

/// Local mod: a random unique; its flat power bonuses grow a little with item level.
/// Local mod (VISION 8.22): each map boss's signature uniques, by campaign map (Elwynn first).
pub(super) const BOSS_UNIQUES: [[&str; 3]; 6] = [
    ["Ring of the Gilded Hoard", "Boots of the Shadow Flame", "Signet of the Unbroken"],
    ["Gloves of the Hypnotic Flame", "Shadowcraft Tunic", "Helm of the Executioner"],
    ["Benediction, the Light's Mercy", "Crown of the Fallen King", "Robes of the Archmage"],
    [
        "Rhok'delar, Longbow of the Ancient Keepers",
        "Ashkandi, Greatsword of the Brotherhood",
        "Gauntlets of Annihilation",
    ],
    ["Sulfuras, Hand of Ragnaros", "Greatstaff of the Guardian", "Sabatons of the Juggernaut"],
    [
        "Thunderfury, Blessed Blade of the Windseeker",
        "Band of Accuria",
        "Breastplate of the Undying",
    ],
];
/// The chance a map boss drops one of its signature uniques (on top of its normal loot).
pub(super) const SIGNATURE_CHANCE: f32 = 0.25;

/// Local mod (VISION 11.4): every unique's name, for the Collection.
pub(super) fn unique_names() -> Vec<&'static str> {
    UNIQUES.iter().map(|u| u.name).collect()
}

/// Local mod (VISION 13.10): a unique's icon, for the Map Device's treasure list.
pub(super) fn unique_icon(name: &str) -> Option<&'static str> {
    UNIQUES.iter().find(|u| u.name == name).map(|u| u.icon)
}

/// A unique by name, if it exists.
pub(super) fn roll_named_unique(rng: &mut Rng, name: &str, item_level: u32) -> Option<Item> {
    let u = UNIQUES.iter().find(|u| u.name == name)?;
    Some(make_unique(rng, u, item_level))
}

pub(super) fn roll_unique(rng: &mut Rng, item_level: u32) -> Item {
    let u = &UNIQUES[rng.index(UNIQUES.len())];
    make_unique(rng, u, item_level)
}

/// A fixed (unique or set) bonus at `item_level`: bonuses grow 10% a level; specials and prices
/// (negatives) stay put.
pub(super) fn unique_value(stat: Stat, v: f32, item_level: u32) -> f32 {
    let lv = 1.0 + 0.10 * (item_level.max(1) - 1) as f32;
    let scaled = scales_with_level(stat) && !SPECIALS.contains(&stat);
    if scaled && v > 0.0 { v * lv } else { v }
}

fn make_unique(rng: &mut Rng, u: &UniqueDef, item_level: u32) -> Item {
    let mods = u.mods.iter().map(|&(stat, v)| (stat, unique_value(stat, v, item_level))).collect();
    let visuals = u.slot.visuals(0);
    Item {
        name: u.name.to_string(),
        kind: ItemKind::Gear(u.slot),
        rarity: Rarity::Legendary,
        icon: u.icon,
        display: if visuals.is_empty() {
            0
        } else {
            visuals[rng.index(visuals.len())]
        },
        mods,
        level: 1,
        item_level: item_level.max(1),
        tiers: Vec::new(),
    }
}

/// Local mod: the unique share of gear drops, before magic find.
const UNIQUE_CHANCE: f32 = 0.012;
const UNIQUE_CHANCE_BOSS: f32 = 0.15;

/// An item lying on the ground, waiting to be walked over.
#[derive(Component)]
pub(super) struct GroundItem {
    item: Item,
    pulled: bool,
    speed: f32,
}

impl GroundItem {
    /// Local mod (VISION 13.7): what lies there, for the loot beams.
    pub(super) fn item(&self) -> &Item {
        &self.item
    }

    /// Already flying to the hero.
    pub(super) fn pulled(&self) -> bool {
        self.pulled
    }
}

/// Chances per kill: gear and skills; a boss always drops both.
/// Local mod: tuned down from 0.10/0.05 so skill slots don't fill in the first minute.
// Local mod (VISION ch. 10): far fewer drops on the denser roads (were 8%, 2.5% and 2%).
pub(super) const GEAR_CHANCE: f32 = 0.035;
const SKILL_CHANCE: f32 = 0.010;
const SUPPORT_CHANCE: f32 = 0.008;

/// Kills drop gear and the class's skills.
pub(super) fn drop_items(
    mut commands: Commands,
    mut drops: MessageReader<Loot>,
    mut rng: ResMut<Rng>,
    mut run: ResMut<Run>,
    selection: Res<super::Selection>,
) {
    let stage = selection.stage.min(data::MAPS.len() - 1);
    let ilvl = drop_ilvl(run.level, run.tier, run.monster_level_offset, false);
    // Local mod: a tier's map modifiers add magic find on top of the hero's.
    let mf = run.stats().magic_find + super::enemies::map_effect(&run).4;
    for d in drops.read() {
        // Local mod: champions drop gear four times as often, and better.
        let mf = if d.champion { mf + 0.5 } else { mf };
        let gear_chance = GEAR_CHANCE * (1.0 + mf * 0.5) * if d.champion { 3.0 } else { 1.0 };
        if d.boss || rng.f32() < gear_chance {
            // Bosses drop three item levels above the map.
            let ilvl = if d.boss { ilvl + 3 } else { ilvl };
            let unique = if d.boss { UNIQUE_CHANCE_BOSS } else { UNIQUE_CHANCE } * (1.0 + mf);
            // Local mod (VISION 12.1): a tier-set piece, mostly the hero's own class's.
            let set = if d.boss { super::sets::SET_CHANCE_BOSS } else { super::sets::SET_CHANCE } * (1.0 + mf);
            let item = if rng.f32() < unique {
                roll_unique(&mut rng, ilvl)
            } else if rng.f32() < set {
                let held: Vec<String> =
                    run.inv.gear.iter().chain(run.inv.bag.iter()).flatten().map(|it| it.name.clone()).collect();
                super::sets::roll_drop(&mut rng, run.class.id, &held, ilvl)
            } else {
                let slot = Slot::ALL[rng.index(Slot::ALL.len())];
                let rarity = roll_rarity_mf(&mut rng, d.boss, mf);
                let base_idx = rng.index(slot.bases().len());
                roll_gear_for_level(&mut rng, ilvl, slot, base_idx, rarity)
            };
            if let Some((s, _)) = super::sets::set_of(&item.name) {
                let set = super::sets::SETS[s].name;
                run.banner = Some((format!("A set piece drops: {} ({set})!", item.name), 4.0));
            } else if item.rarity == Rarity::Legendary {
                run.banner = Some((format!("A unique drops: {}!", item.name), 4.0));
            }
            spawn_ground(&mut commands, run.guid(), d.pos - Vec3::X * 0.8, item);
        }
        // Local mod (VISION 8.22): a map boss may drop one of its signature uniques.
        // Local mod (VISION 11.2): the Pinnacle drops two signature uniques from any map's set.
        if d.area_boss && run.pinnacle {
            // The first comes from the map whose twist the hero beat fastest (VISION 11.2).
            if run.pinnacle_since > 0.0 {
                let (last, secs) = (run.pinnacle_phase, run.elapsed - run.pinnacle_since);
                super::boss_twists::note_phase(&mut run.pinnacle_best, last, secs);
            }
            let fastest = (run.pinnacle_best.1 > 0.0)
                .then_some(usize::from(run.pinnacle_best.0).min(BOSS_UNIQUES.len() - 1));
            for n in 0..2 {
                let k = match (n, fastest) {
                    (0, Some(k)) => k,
                    _ => rng.index(BOSS_UNIQUES.len()),
                };
                let set = &BOSS_UNIQUES[k];
                let name = set[rng.index(set.len())];
                if let Some(item) = roll_named_unique(&mut rng, name, ilvl + 3) {
                    let off = if n == 0 { Vec3::Z * 2.2 } else { -Vec3::Z * 2.2 };
                    spawn_ground(&mut commands, run.guid(), d.pos + off, item);
                }
            }
            run.banner = Some((
                match fastest {
                    Some(k) => format!(
                        "The Twisted Champion falls! Fastest phase: {} ({:.0} s), so one treasure is {}'s.",
                        super::boss_twists::TWISTS[k.min(super::boss_twists::TWISTS.len() - 1)].0,
                        run.pinnacle_best.1,
                        super::waypoint::ATLAS_PATH[k]
                    ),
                    None => "The Twisted Champion falls! Two signature uniques drop.".into(),
                },
                5.0,
            ));
        }
        if d.area_boss && rng.f32() < SIGNATURE_CHANCE {
            if let Some(k) = super::waypoint::map_of(stage) {
                let name = BOSS_UNIQUES[k][rng.index(3)];
                if let Some(item) = roll_named_unique(&mut rng, name, ilvl + 3) {
                    run.banner = Some((format!("The boss's signature treasure: {name}!"), 4.5));
                    spawn_ground(&mut commands, run.guid(), d.pos + Vec3::Z * 1.6, item);
                }
            }
        }
        // Local mod: support gems drop too (the vendor still sells them).
        if d.boss || rng.f32() < SUPPORT_CHANCE {
            let all = super::gems::ALL_SUPPORTS;
            let gem = all[rng.index(all.len())];
            let q = super::gems::drop_quality(&mut rng, run.tier);
            spawn_ground(&mut commands, run.guid(), d.pos + Vec3::X * 0.8, Item::support_q(gem, q));
        }
        if d.boss || rng.f32() < SKILL_CHANCE {
            // Local mod: one skill drop in four comes from another class's spellbook.
            let pool = if rng.f32() < 0.25 {
                data::CLASSES[rng.index(data::CLASSES.len())].pool
            } else {
                run.class.pool
            };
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

/// Local mod (VISION 8.18): the item level of a drop: the hero's level plus two per map tier
/// above the first, so harder maps drop better items (Hell's tiers 13-18 reach the T1 affixes
/// from item level 36); bosses add three on top (applied at the drop).
pub(super) fn drop_ilvl(hero_level: u32, tier: u32, monster_offset: i32, boss: bool) -> u32 {
    let base = hero_level as i32 + 2 * tier.saturating_sub(1) as i32 + monster_offset;
    (base.max(1) as u32) + if boss { 3 } else { 0 }
}

pub(super) fn spawn_ground(commands: &mut Commands, serial: u64, pos: Vec3, item: Item) {
    // `Sack01.mdx` for gear, `TreasureChest01.mdx` for skills & support gems.
    let (display, scale) = match item.kind {
        ItemKind::Gear(_) => (5511, 0.6),
        ItemKind::Skill(_) | ItemKind::Support(_) => (259, 0.35),
    };
    // Local mod (VISION 13.11): the drop flies from the corpse to its own spot; better ones higher.
    let peak = match item.rarity {
        Rarity::Legendary => 2.6,
        Rarity::Epic => 2.2,
        _ => 1.6,
    };
    let e = units::spawn_object(commands, serial, display, scale, pos);
    commands.entity(e).insert((
        GroundItem {
            item,
            pulled: false,
            speed: 6.0,
        },
        LootArc {
            from: pos,
            to: pos + landing_offset(serial),
            t: 0.0,
            secs: 0.42 + 0.07 * (serial % 4) as f32,
            peak,
            grounded: false,
        },
    ));
}

/// Local mod (VISION 13.11): a drop in flight from the corpse to its landing spot. While it has
/// this, it cannot be picked up and has no label or beam.
#[derive(Component)]
pub(super) struct LootArc {
    from: Vec3,
    to: Vec3,
    t: f32,
    secs: f32,
    peak: f32,
    /// The landing spot has been dropped to the ground.
    grounded: bool,
}

/// Where drop number `serial` lands around its corpse: six slots 60 degrees apart on a ring, the
/// next six on the other ring (1.5 or 2.4 yd) turned 37 degrees, so any six drops in a row (a
/// boss's burst) land at least 1.17 yd apart and their labels separate.
pub(super) fn landing_offset(serial: u64) -> Vec3 {
    let (slot, block) = ((serial % 6) as f32, serial / 6);
    let a = (slot * 60.0 + (block % 360) as f32 * 37.0).to_radians();
    let r = if block % 2 == 0 { 1.5 } else { 2.4 };
    Vec3::new(a.cos() * r, 0.0, a.sin() * r)
}

/// The point `s` (0..1) along a drop's flight: straight across, a parabola up `peak` yards.
pub(super) fn arc_point(from: Vec3, to: Vec3, peak: f32, s: f32) -> Vec3 {
    let s = s.clamp(0.0, 1.0);
    from.lerp(to, s) + Vec3::Y * (4.0 * peak * s * (1.0 - s))
}

/// Flies drops along their arcs (game time: a pause freezes them) and lands them.
pub(super) fn fly_loot(
    mut commands: Commands,
    time: Res<Time>,
    world: benilla_world::world_point::WorldPoint,
    mut flying: Query<(Entity, &mut Transform, &mut LootArc)>,
) {
    let dt = time.delta_secs();
    for (e, mut tf, mut arc) in &mut flying {
        if !arc.grounded {
            arc.grounded = true;
            // Onto the ground under the spot, unless that is a ledge's foot far below.
            if let Some(h) = world.terrain_height_under(arc.to + Vec3::Y * 2.0) {
                if (h - arc.from.y).abs() < 2.0 {
                    arc.to.y = h;
                }
            }
        }
        arc.t += dt;
        let s = arc.t / arc.secs.max(0.01);
        tf.translation = arc_point(arc.from, arc.to, arc.peak, s);
        if s >= 1.0 {
            commands.entity(e).remove::<LootArc>();
        } else {
            tf.rotate_y(dt * 9.0);
        }
    }
}

/// Items in reach fly to the hero and land in the slots or the bag.
pub(super) fn collect_items(
    mut commands: Commands,
    time: Res<Time>,
    mut run: ResMut<Run>,
    spells: Option<Res<crate::ui_action::Spells>>,
    hero: Query<&Transform, (With<Hero>, Without<GroundItem>)>,
    mut items: Query<(Entity, &mut Transform, &mut GroundItem), Without<LootArc>>,
    (mut coll, selection): (ResMut<super::collection::Collection>, Res<super::Selection>),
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
            let worn = match item.kind {
                ItemKind::Gear(slot) => run.inv.gear[slot.index()].is_some(),
                _ => false,
            };
            if auto_salvage(&item, worn, run.level, run.loot_filter) {
                let v = item.value();
                run.gold += v;
                run.banner = Some((format!("Salvaged {name}: +{v} gold (L: loot filter)"), 1.6));
                commands.entity(e).despawn();
                continue;
            }
            // Local mod (VISION 11.3): remember the last eight notable pickups and where.
            let notable = match item.kind {
                ItemKind::Gear(_) => matches!(item.rarity, Rarity::Rare | Rarity::Epic | Rarity::Legendary),
                _ => true,
            };
            if notable {
                let place = format!("{} T{}", selection.stage_def().name, run.tier);
                let col = match item.kind {
                    ItemKind::Gear(_) => item.rarity.color(),
                    ItemKind::Skill(_) => Color::srgb(0.35, 0.85, 1.0),
                    ItemKind::Support(g) => g.color(),
                };
                run.recent.insert(0, (name.clone(), place, col));
                run.recent.truncate(8);
            }
            // Local mod (VISION 11.4): a unique's first find goes into the Collection.
            let new_find = item.rarity == Rarity::Legendary && {
                let place = format!(
                    "{} T{}, {}",
                    selection.stage_def().name,
                    run.tier,
                    super::collection::today()
                );
                let fresh = coll.record(&item.name, &place);
                if fresh {
                    super::collection::save(&coll);
                }
                fresh
            };
            let msg = match run.take(item) {
                Taken::Equipped => format!("Equipped {name}"),
                Taken::Ranked(r) => format!("{name} reaches rank {r}!"),
                Taken::Studied => format!("{name}: studied the copy (half a rank of practice)"),
                Taken::Bagged => format!("{name} - in your bag (I)"),
                Taken::Full => format!("No room for {name}"),
            };
            let msg = if new_find { format!("{msg}  -  new in your Collection (U)") } else { msg };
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

// ── Local mod: loot labels. Diablo-style names over drops worth a look (Rare and up, uniques,
// skills, gems), in their quality colour; plain whites and greens stay quiet. ──

/// A screen label following one ground item.
#[derive(Component)]
pub(super) struct LootLabel(Entity, LabelClass);

/// Local mod (VISION 8.12): how a drop's label behaves under the loot filter.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum LabelClass {
    /// White and green gear: shown only on "Show all" or while Alt is held.
    Junk,
    /// Rare gear: hidden on "Strict" when well below the hero's level.
    Normal,
    /// Rare gear five or more levels under the hero (hidden on "Strict").
    Outleveled,
    /// Epics, uniques, skills, gems and anything with a T1 affix: never hidden.
    Always,
}

/// The loot filter modes, cycled with `L`.
pub(super) const FILTER_NAMES: [&str; 3] = [
    "Normal (hide and auto-salvage white and green)",
    "Show all (pick up everything)",
    "Strict (also hide and salvage outlevelled Rares)",
];

/// Local mod (VISION ch. 10): whether a picked-up item turns into its sell value in gold instead
/// of a bag slot: gear for a slot the hero already wears that the active filter hides (white and
/// green, and under Strict outlevelled Rares). A T1 affix is never salvaged; "Show all" keeps all.
pub(super) fn auto_salvage(it: &Item, slot_worn: bool, hero_level: u32, filter: u8) -> bool {
    if filter == 1 || !slot_worn || !matches!(it.kind, ItemKind::Gear(_)) {
        return false;
    }
    let (_, _, class) = label_for(it, None, hero_level);
    !label_shown(class, filter, false)
}

/// Whether a label of `class` shows under filter `mode`, with Alt held or not.
pub(super) fn label_shown(class: LabelClass, mode: u8, alt: bool) -> bool {
    if alt || mode == 1 {
        return true;
    }
    match class {
        LabelClass::Always | LabelClass::Normal => true,
        LabelClass::Outleveled => mode != 2,
        LabelClass::Junk => false,
    }
}

/// The ground item already has its label.
#[derive(Component)]
pub(super) struct Labeled;

fn label_for(
    it: &Item,
    spells: Option<&crate::ui_action::Spells>,
    hero_level: u32,
) -> (String, Color, LabelClass) {
    match it.kind {
        // Local mod (VISION 8.12): every drop gets a label; the filter decides who sees it. A T1
        // affix is called out on the ground ("T1  Runed Boots of the Bear") and never hidden.
        ItemKind::Gear(_) => {
            let t1 = it.tiers.contains(&1);
            let r = it.rarity;
            if t1 {
                return (format!("T1  {}", it.name), r.color(), LabelClass::Always);
            }
            let class = match r {
                Rarity::Common | Rarity::Uncommon => LabelClass::Junk,
                Rarity::Rare if it.item_level + 5 <= hero_level => LabelClass::Outleveled,
                Rarity::Rare => LabelClass::Normal,
                Rarity::Epic | Rarity::Legendary => LabelClass::Always,
            };
            (it.name.clone(), r.color(), class)
        }
        ItemKind::Skill(_) => (
            format!("Skill: {}", item_name(it, spells)),
            Color::srgb(0.35, 0.85, 1.0),
            LabelClass::Always,
        ),
        ItemKind::Support(g) => (g.name().to_string(), g.color(), LabelClass::Always),
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn loot_labels(
    mut commands: Commands,
    font: Option<Res<super::hud::HudFont>>,
    spells: Option<Res<crate::ui_action::Spells>>,
    ui_scale: Res<UiScale>,
    fresh: Query<(Entity, &GroundItem), (Without<Labeled>, Without<LootArc>)>,
    targets: Query<&Transform, With<GroundItem>>,
    cams: Query<(&Camera, &Transform), With<benilla_world::view::WorldCamera>>,
    mut labels: Query<(Entity, &LootLabel, &mut Node, &mut Visibility)>,
    (keys, run): (Res<ButtonInput<KeyCode>>, Res<super::Run>),
) {
    let Some(font) = font else { return };
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    for (e, g) in &fresh {
        commands.entity(e).insert(Labeled);
        let (text, color, class) = label_for(&g.item, spells.as_deref(), run.level);
        commands.spawn((
            LootLabel(e, class),
            Node {
                position_type: PositionType::Absolute,
                padding: UiRect::axes(Val::Px(5.0), Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
            GlobalZIndex(5),
            Visibility::Hidden,
            super::hud::text_bundle(&font.0, text, 11.0, color),
        ));
    }
    let Ok((cam, cam_tf)) = cams.single() else { return };
    let s = ui_scale.0.max(0.01);
    for (label, LootLabel(target, class), mut node, mut vis) in &mut labels {
        let Ok(tf) = targets.get(*target) else {
            // Picked up or gone: the label goes with it.
            commands.entity(label).despawn();
            continue;
        };
        let at = cam
            .world_to_viewport(&GlobalTransform::from(*cam_tf), tf.translation + Vec3::Y * 1.3)
            .ok();
        let want = if at.is_some() && label_shown(*class, run.loot_filter, alt) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
        if let Some(p) = at {
            // Centred over the drop; ~60 px half-width is a fair guess for an item name.
            node.left = Val::Px(p.x / s - 60.0);
            node.top = Val::Px(p.y / s - 10.0);
        }
    }
}

#[cfg(test)]
mod affix_tests {
    use super::*;

    #[test]
    fn affixes_respect_sides_tiers_and_item_level() {
        let mut rng = Rng::default();
        for _ in 0..400 {
            for &slot in &Slot::ALL {
                for (rarity, lo, hi) in [
                    (Rarity::Common, 0, 0),
                    (Rarity::Uncommon, 1, 2),
                    (Rarity::Rare, 3, 4),
                    (Rarity::Epic, 4, 6),
                ] {
                    let ilvl = 1 + rng.index(50) as u32;
                    let (mods, tiers) = roll_affixes(&mut rng, ilvl, slot, rarity);
                    assert_eq!(mods.len(), tiers.len());
                    let ranked: Vec<(Stat, u8)> = mods
                        .iter()
                        .zip(&tiers)
                        .filter(|(_, t)| **t > 0)
                        .map(|(m, t)| (m.0, *t))
                        .collect();
                    assert!(ranked.len() <= hi && (lo == 0 || !ranked.is_empty()), "{rarity:?}");
                    let side = |sd| ranked.iter().filter(|(s, _)| affix_side(*s) == Some(sd)).count();
                    let cap = if rarity == Rarity::Uncommon { 1 } else { MAX_PER_SIDE };
                    assert!(side(Side::Prefix) <= cap && side(Side::Suffix) <= cap);
                    assert!(ranked.iter().all(|(_, t)| *t >= best_tier(ilvl) && *t <= 5));
                    let mut seen: Vec<Stat> = mods.iter().map(|m| m.0).collect();
                    seen.sort_by_key(|s| format!("{s:?}"));
                    seen.dedup();
                    assert_eq!(seen.len(), mods.len(), "no stat twice");
                    if rarity == Rarity::Epic {
                        assert!(ranked.iter().any(|(_, t)| *t <= best_tier(ilvl) + 1));
                    }
                }
            }
        }
        assert_eq!(best_tier(1), 5);
        assert_eq!(best_tier(40), 1);
    }
}

#[cfg(test)]
mod label_tests {
    use super::*;

    #[test]
    fn a_t1_affix_earns_a_label_even_on_magic_gear() {
        let mut rng = Rng::default();
        let mut it = roll_gear_for_level(&mut rng, 40, Slot::Feet, 0, Rarity::Uncommon);
        it.tiers = vec![0, 3];
        let (_, _, class) = label_for(&it, None, 1);
        assert_eq!(class, LabelClass::Junk, "plain magic boots stay quiet");
        assert!(!label_shown(class, 0, false) && label_shown(class, 0, true) && label_shown(class, 1, false));
        it.tiers = vec![0, 1];
        let (text, _, class) = label_for(&it, None, 1);
        assert!(text.starts_with("T1") && class == LabelClass::Always);
        assert!(label_shown(class, 2, false), "a T1 survives Strict");
        let rare = roll_gear_for_level(&mut rng, 3, Slot::Feet, 0, Rarity::Rare);
        if !rare.tiers.contains(&1) {
            let (_, _, c) = label_for(&rare, None, 20);
            assert_eq!(c, LabelClass::Outleveled);
            assert!(label_shown(c, 0, false) && !label_shown(c, 2, false));
        }
    }
}

#[cfg(test)]
mod base_tests {
    use super::*;

    #[test]
    fn bases_carry_their_own_implicit_through_drops_and_reforges() {
        let mut rng = Rng::default();
        for &slot in &Slot::ALL {
            for (k, (base, _)) in slot.bases().iter().enumerate() {
                let mut it = roll_gear_for_level(&mut rng, 20, slot, k, Rarity::Rare);
                let want = slot.base_implicit(base);
                assert_eq!(it.mods[0].0, want, "{base}");
                assert!(it.mods.iter().skip(1).all(|m| m.0 != want), "{base}: implicit rolled twice");
                craft(&mut rng, &mut it, Craft::Reforge);
                assert_eq!(it.mods[0].0, want, "{base} after Reforge");
            }
        }
        // Weapons differ by base: the whole point.
        let w: Vec<Stat> = Slot::Weapon.bases().iter().map(|(b, _)| Slot::Weapon.base_implicit(b)).collect();
        let mut uniq = w.clone();
        uniq.sort_by_key(|s| format!("{s:?}"));
        uniq.dedup();
        assert_eq!(uniq.len(), w.len());
    }
}

#[cfg(test)]
mod ilvl_tests {
    use super::*;

    #[test]
    fn harder_maps_drop_better_items() {
        assert_eq!(drop_ilvl(10, 1, 0, false), 10);
        assert_eq!(drop_ilvl(10, 7, 0, false), 22, "Nightmare Elwynn: +12");
        assert!(drop_ilvl(20, 18, 0, true) >= 36, "Hell bosses reach T1 affixes");
        assert_eq!(drop_ilvl(1, 1, -5, false), 1, "never below 1");
        assert_eq!(best_tier(drop_ilvl(5, 18, 0, false)), 1);
    }
}

#[cfg(test)]
mod signature_tests {
    use super::*;

    #[test]
    fn every_signature_unique_exists_once() {
        let mut rng = Rng::default();
        let mut seen = std::collections::HashSet::new();
        for list in BOSS_UNIQUES {
            for name in list {
                let it = roll_named_unique(&mut rng, name, 10).expect(name);
                assert_eq!(it.rarity, Rarity::Legendary);
                assert!(seen.insert(name), "{name} is on two bosses");
            }
        }
        assert!(roll_named_unique(&mut rng, "Nope", 1).is_none());
    }
}

#[cfg(test)]
mod sort_tests {
    use super::*;

    #[test]
    fn sorting_puts_the_best_first_and_gaps_last() {
        let mut rng = Rng::default();
        let mut run = Run::default();
        run.inv.bag = vec![None; BAG_SLOTS];
        run.inv.bag[5] = Some(Item::support(super::super::gems::ALL_SUPPORTS[0]));
        run.inv.bag[9] = Some(roll_gear_for_level(&mut rng, 4, Slot::Feet, 0, Rarity::Uncommon));
        run.inv.bag[2] = Some(roll_gear_for_level(&mut rng, 9, Slot::Head, 0, Rarity::Epic));
        let count = run.inv.bag.iter().flatten().count();
        run.sort_bag();
        assert_eq!(run.inv.bag.iter().flatten().count(), count, "nothing lost");
        assert_eq!(run.inv.bag[0].as_ref().unwrap().rarity, Rarity::Epic);
        assert!(matches!(run.inv.bag[2].as_ref().unwrap().kind, ItemKind::Support(_)));
        assert!(run.inv.bag[3..].iter().all(Option::is_none));
    }
}

#[cfg(test)]
mod salvage_tests {
    use super::*;

    #[test]
    fn the_filter_salvages_hidden_spares_only() {
        let mut rng = Rng::default();
        let mut white = roll_gear_for_level(&mut rng, 5, Slot::Feet, 0, Rarity::Common);
        white.tiers.iter_mut().filter(|t| **t == 1).for_each(|t| *t = 2);
        assert!(auto_salvage(&white, true, 5, 0), "a spare white is salvaged");
        assert!(!auto_salvage(&white, false, 5, 0), "an empty slot gets it equipped");
        assert!(!auto_salvage(&white, true, 5, 1), "Show all keeps everything");
        let mut rare = roll_gear_for_level(&mut rng, 3, Slot::Head, 0, Rarity::Rare);
        rare.tiers.iter_mut().filter(|t| **t == 1).for_each(|t| *t = 2);
        assert!(!auto_salvage(&rare, true, 20, 0), "Normal keeps Rares");
        assert!(auto_salvage(&rare, true, 20, 2), "Strict salvages an outlevelled Rare");
        let skill = Item::skill("fireball", 1);
        assert!(!auto_salvage(&skill, true, 5, 2));
    }
}

#[cfg(test)]
mod fountain_tests {
    use super::*;

    #[test]
    fn drops_from_one_kill_spread_and_fly_in_an_arc() {
        // Any six drops in a row (a boss's burst): every landing spot 1.5-2.4 yd out, none closer
        // than a yard to another, so their labels separate.
        for start in 0..40u64 {
            let spots: Vec<Vec3> = (start..start + 6).map(landing_offset).collect();
            for (i, a) in spots.iter().enumerate() {
                let r = a.length();
                assert!((1.49..=2.41).contains(&r), "radius {r}");
                for b in &spots[i + 1..] {
                    assert!(a.distance(*b) > 1.0, "{a} and {b} too close (from {start})");
                }
            }
        }
        let (from, to) = (Vec3::new(0.0, 10.0, 0.0), Vec3::new(2.0, 10.0, 0.0));
        assert_eq!(arc_point(from, to, 2.0, 0.0), from);
        assert_eq!(arc_point(from, to, 2.0, 1.0), to);
        let mid = arc_point(from, to, 2.0, 0.5);
        assert!((mid.y - 12.0).abs() < 1e-4 && (mid.x - 1.0).abs() < 1e-4, "peaks halfway");
        assert_eq!(arc_point(from, to, 2.0, 3.0), to, "clamped past the end");
    }
}
