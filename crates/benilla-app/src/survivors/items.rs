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
    fn implicit(self) -> Stat {
        match self {
            Slot::Weapon => Stat::Might,
            Slot::Head => Stat::Armor,
            Slot::Chest => Stat::MaxHp,
            Slot::Hands => Stat::Haste,
            Slot::Feet => Stat::Speed,
            Slot::Ring => Stat::Crit,
        }
    }

    /// `(base name, icons)`: one is picked per drop.
    fn bases(self) -> &'static [(&'static str, &'static [&'static str])] {
        match self {
            Slot::Weapon => &[
                (
                    "Staff",
                    &[
                        "Interface\\Icons\\INV_Staff_01.blp",
                        "Interface\\Icons\\INV_Staff_02.blp",
                        "Interface\\Icons\\INV_Staff_03.blp",
                        "Interface\\Icons\\INV_Staff_04.blp",
                        "Interface\\Icons\\INV_Staff_05.blp",
                        "Interface\\Icons\\INV_Staff_06.blp",
                    ],
                ),
                (
                    "Sword",
                    &[
                        "Interface\\Icons\\INV_Sword_01.blp",
                        "Interface\\Icons\\INV_Sword_02.blp",
                        "Interface\\Icons\\INV_Sword_03.blp",
                        "Interface\\Icons\\INV_Sword_04.blp",
                        "Interface\\Icons\\INV_Sword_05.blp",
                    ],
                ),
            ],
            Slot::Head => &[(
                "Helm",
                &[
                    "Interface\\Icons\\INV_Helmet_01.blp",
                    "Interface\\Icons\\INV_Helmet_02.blp",
                    "Interface\\Icons\\INV_Helmet_03.blp",
                    "Interface\\Icons\\INV_Helmet_04.blp",
                    "Interface\\Icons\\INV_Helmet_05.blp",
                    "Interface\\Icons\\INV_Helmet_06.blp",
                ],
            )],
            Slot::Chest => &[(
                "Robe",
                &[
                    "Interface\\Icons\\INV_Chest_Cloth_01.blp",
                    "Interface\\Icons\\INV_Chest_Cloth_02.blp",
                    "Interface\\Icons\\INV_Chest_Cloth_03.blp",
                    "Interface\\Icons\\INV_Chest_Cloth_04.blp",
                    "Interface\\Icons\\INV_Chest_Cloth_05.blp",
                    "Interface\\Icons\\INV_Chest_Cloth_06.blp",
                ],
            )],
            Slot::Hands => &[(
                "Gauntlets",
                &[
                    "Interface\\Icons\\INV_Gauntlets_01.blp",
                    "Interface\\Icons\\INV_Gauntlets_02.blp",
                    "Interface\\Icons\\INV_Gauntlets_03.blp",
                    "Interface\\Icons\\INV_Gauntlets_04.blp",
                    "Interface\\Icons\\INV_Gauntlets_05.blp",
                    "Interface\\Icons\\INV_Gauntlets_06.blp",
                ],
            )],
            Slot::Feet => &[(
                "Boots",
                &[
                    "Interface\\Icons\\INV_Boots_01.blp",
                    "Interface\\Icons\\INV_Boots_02.blp",
                    "Interface\\Icons\\INV_Boots_03.blp",
                    "Interface\\Icons\\INV_Boots_04.blp",
                    "Interface\\Icons\\INV_Boots_05.blp",
                    "Interface\\Icons\\INV_Boots_06.blp",
                ],
            )],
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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ItemKind {
    Gear(Slot),
    /// A skill, by its ability key.
    Skill(&'static str),
}

#[derive(Clone, Debug)]
pub(super) struct Item {
    pub name: String,
    pub kind: ItemKind,
    pub rarity: Rarity,
    /// An icon art path for gear; a skill shows its spell's icon.
    pub icon: &'static str,
    /// Gear bonuses, in the same units as the passive tree's.
    pub mods: Vec<(Stat, f32)>,
    /// A skill's rank.
    pub level: u8,
}

impl Item {
    pub(super) fn skill(key: &'static str, level: u8) -> Self {
        Self {
            name: String::new(),
            kind: ItemKind::Skill(key),
            rarity: Rarity::Rare,
            icon: "",
            mods: Vec::new(),
            level,
        }
    }

    pub(super) fn spell(&self) -> Option<u32> {
        match self.kind {
            ItemKind::Skill(key) => Some(data::ability(key).spell),
            ItemKind::Gear(_) => None,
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
        base * u32::from(self.level.max(1))
    }
}

/// What the hero carries: the worn gear, the skill slots and the bag.
#[derive(Default)]
pub(super) struct Inventory {
    pub gear: [Option<Item>; 6],
    pub skills: [Option<Item>; SKILL_SLOTS],
    pub bag: Vec<Option<Item>>,
}

impl Inventory {
    fn bag_put(&mut self, item: Item) -> Result<(), Item> {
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
        };
        self.sync_abilities();
        taken
    }

    /// Click on a bag item: wear it, swapping what was worn back into its place.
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
        }
        self.sync_abilities();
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

    /// Click on a slotted skill: back into the bag, keeping at least one.
    pub(super) fn unequip_skill(&mut self, slot: usize) -> Result<(), &'static str> {
        if self.inv.skills.iter().flatten().count() <= 1 {
            return Err("You need at least one skill.");
        }
        if self.inv.bag_full() {
            return Err("Your bag is full.");
        }
        let Some(item) = self.inv.skills.get_mut(slot).and_then(Option::take) else {
            return Err("");
        };
        let _ = self.inv.bag_put(item);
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
    }
}

/// One roll's range for a bonus, before the run's late-game boost.
fn roll_range(stat: Stat) -> (f32, f32) {
    match stat {
        Stat::Might => (0.04, 0.10),
        Stat::MaxHp => (0.05, 0.12),
        Stat::Speed => (0.03, 0.07),
        Stat::Regen => (0.3, 1.2),
        Stat::Haste => (0.03, 0.08),
        Stat::Area => (0.05, 0.12),
        Stat::Magnet => (0.10, 0.25),
        Stat::Growth => (0.05, 0.12),
        Stat::Armor => (1.0, 3.0),
        Stat::Crit => (0.02, 0.05),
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
    }
}

const PREFIXES: &[&str] = &[
    "Dreadful", "Shimmering", "Runed", "Stormforged", "Gilded", "Ancient", "Blazing", "Frozen",
];

pub(super) const ALL_STATS: [Stat; 10] = [
    Stat::Might,
    Stat::MaxHp,
    Stat::Speed,
    Stat::Regen,
    Stat::Haste,
    Stat::Area,
    Stat::Magnet,
    Stat::Growth,
    Stat::Armor,
    Stat::Crit,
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

/// A fresh piece of gear; later in the run, bigger numbers.
pub(super) fn roll_gear(rng: &mut Rng, elapsed: f32, boss: bool) -> Item {
    let slot = Slot::ALL[rng.index(Slot::ALL.len())];
    let rarity = roll_rarity(rng, boss);
    let boost = 1.0 + data::progress(elapsed);
    let roll = |rng: &mut Rng, stat: Stat| {
        let (lo, hi) = roll_range(stat);
        rng.range(lo, hi) * boost
    };
    let mut mods = vec![(slot.implicit(), roll(rng, slot.implicit()))];
    let extra = match rarity {
        Rarity::Common => 0,
        Rarity::Uncommon => 1,
        Rarity::Rare => 2,
        Rarity::Epic | Rarity::Legendary => 3,
    };
    for _ in 0..extra {
        let stat = ALL_STATS[rng.index(ALL_STATS.len())];
        let v = roll(rng, stat);
        match mods.iter_mut().find(|(s, _)| *s == stat) {
            Some(m) => m.1 += v,
            None => mods.push((stat, v)),
        }
    }
    let bases = slot.bases();
    let (base, icons) = bases[rng.index(bases.len())];
    let icon = icons[rng.index(icons.len())];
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
        mods,
        level: 1,
    }
}

/// An item lying on the ground, waiting to be walked over.
#[derive(Component)]
pub(super) struct GroundItem {
    item: Item,
    pulled: bool,
    speed: f32,
}

/// Chances per kill: gear and skills; a boss always drops both.
const GEAR_CHANCE: f32 = 0.10;
const SKILL_CHANCE: f32 = 0.05;

/// Kills drop gear and the class's skills.
pub(super) fn drop_items(
    mut commands: Commands,
    mut drops: MessageReader<Loot>,
    mut rng: ResMut<Rng>,
    mut run: ResMut<Run>,
) {
    for d in drops.read() {
        if d.boss || rng.f32() < GEAR_CHANCE {
            let item = roll_gear(&mut rng, run.elapsed, d.boss);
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

fn spawn_ground(commands: &mut Commands, serial: u64, pos: Vec3, item: Item) {
    // `Sack01.mdx` for gear, `TreasureChest01.mdx` for a skill.
    let (display, scale) = match item.kind {
        ItemKind::Gear(_) => (5511, 0.6),
        ItemKind::Skill(_) => (259, 0.35),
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
        ItemKind::Gear(_) => item.name.clone(),
    }
}
