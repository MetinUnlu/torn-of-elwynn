//! Local mod: the character survives the game closing. One save per class in the settings folder
//! (`benilla-config/survivors-save-<class>.txt`): level, experience, gold, passive tree and points,
//! road tier, worn gear, slotted skills and their support gems, the bag and the stash. Written
//! every few seconds while a run is on; read back when that class starts a run.
//!
//! The format is plain text, one record per line, so a save can be read (or rescued) by hand.

use bevy::prelude::*;

use super::cards::Rarity;
use super::data::{self, Stat};
use super::gems::ALL_SUPPORTS;
use super::items::{Item, ItemKind, Slot, BAG_SLOTS, SKILL_SLOTS};
use super::{Phase, Run};

const VERSION: &str = "survivors-save v1";
const AUTOSAVE_SECS: f32 = 15.0;

/// Every stat, for reading saves back by name.
const ALL_STATS: [Stat; 34] = [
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
    Stat::Strength,
    Stat::Agility,
    Stat::Intelligence,
    Stat::Damage,
    Stat::Reach,
    Stat::SpellAmp,
    Stat::CritMult,
    Stat::DoubleHit,
    Stat::FireAmp,
    Stat::FrostAmp,
    Stat::ShadowAmp,
    Stat::HolyAmp,
    Stat::NatureAmp,
    Stat::PhysAmp,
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

fn save_path(class: &str) -> Option<std::path::PathBuf> {
    let slug: String = class
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    crate::local_state::home().map(|h| h.join(format!("survivors-save-{slug}.txt")))
}

/// Local mod: forget a class's character (the pause menu's "New character").
pub(super) fn erase(class: &str) {
    if let Some(path) = save_path(class) {
        match std::fs::remove_file(&path) {
            Ok(()) => info!("survivors: erased the {class} save"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => warn!("survivors: could not erase {}: {e}", path.display()),
        }
    }
}

/// Whether the run has loaded (or found no) save for its class yet, and the autosave clock.
#[derive(Resource, Default)]
pub(super) struct SaveState {
    pub checked_for: Option<&'static str>,
    pub timer: f32,
}

fn encode_item(it: &Item) -> String {
    let kind = match it.kind {
        ItemKind::Gear(slot) => format!("gear:{slot:?}"),
        ItemKind::Skill(key) => format!("skill:{key}"),
        ItemKind::Support(g) => format!("support:{g:?}"),
    };
    let mods: Vec<String> = it.mods.iter().map(|(s, v)| format!("{s:?}={v}")).collect();
    // Tabs separate fields, so names and paths may hold spaces.
    // Local mod (VISION 8.8): a ninth field holds the affix tiers; older saves have none.
    let tiers: Vec<String> = it.tiers.iter().map(|t| t.to_string()).collect();
    format!(
        "{kind}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        it.rarity,
        it.item_level,
        it.level,
        it.display,
        it.icon,
        it.name.replace('\t', " "),
        mods.join(","),
        tiers.join(",")
    )
}

fn decode_item(text: &str) -> Option<Item> {
    let f: Vec<&str> = text.split('\t').collect();
    if f.len() < 8 {
        return None;
    }
    let kind = match f[0].split_once(':')? {
        ("gear", s) => ItemKind::Gear(*Slot::ALL.iter().find(|x| format!("{x:?}") == s)?),
        ("skill", k) => {
            let def = data::ABILITIES.iter().find(|a| a.key == k)?;
            ItemKind::Skill(def.key)
        }
        ("support", g) => ItemKind::Support(*ALL_SUPPORTS.iter().find(|x| format!("{x:?}") == g)?),
        _ => return None,
    };
    let rarity = *Rarity::ALL.iter().find(|r| format!("{r:?}") == f[1])?;
    let mods = f[7]
        .split(',')
        .filter(|m| !m.is_empty())
        .filter_map(|m| {
            let (name, v) = m.split_once('=')?;
            let stat = *ALL_STATS.iter().find(|s| format!("{s:?}") == name)?;
            Some((stat, v.parse().ok()?))
        })
        .collect();
    Some(Item {
        name: f[6].to_string(),
        kind,
        rarity,
        // A handful of short strings per load: leaking them keeps `Item` borrowing `'static`.
        icon: Box::leak(f[5].to_string().into_boxed_str()),
        display: f[4].parse().unwrap_or(0),
        mods,
        level: f[3].parse().unwrap_or(1),
        item_level: f[2].parse().unwrap_or(1),
        tiers: f
            .get(8)
            .map(|t| t.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_default(),
    })
}

fn encode(run: &Run, stash: &super::town::Stash) -> String {
    let mut out = vec![
        VERSION.to_string(),
        format!("class\t{}", run.class.name),
        format!("level\t{}", run.level),
        format!("xp\t{}", run.xp),
        format!("gold\t{}", run.gold),
        format!("points\t{}", run.points),
        format!(
            "tree\t{}",
            run.tree.iter().map(|w| w.to_string()).collect::<Vec<_>>().join("\t")
        ),
        format!("tier\t{}", run.tier),
        format!("orbs\t{}\t{}\t{}", run.orbs[0], run.orbs[1], run.orbs[2]),
        // Local mod (VISION 8.13): the atlas.
        format!("seen\t{}\t{}", run.zones_seen, run.stars_claimed),
        format!("mastery\t{}\t{}\t{}", run.masteries[0], run.masteries[1], run.masteries[2]),
        // Local mod: the loot filter mode.
        format!("filter\t{}", run.loot_filter),
        // Local mod (VISION 11.2): Pinnacle Keys held and Pinnacles won.
        format!("pinnacle\t{}\t{}", run.pinnacle_keys, run.pinnacle_wins),
        format!(
            "potmods\t{}",
            run.potion_mods.iter().map(|m| m.to_string()).collect::<Vec<_>>().join("\t")
        ),
        format!(
            "atlas\t{}",
            run.zone_best.iter().map(|t| t.to_string()).collect::<Vec<_>>().join("\t")
        ),
    ];
    // Local mod: the spot to return to (zone and position), if any.
    if let Some(p) = run.return_point {
        out.push(format!("return\t{}\t{}\t{}\t{}", run.return_stage, p.x, p.y, p.z));
    }
    for (i, it) in run.inv.gear.iter().enumerate() {
        if let Some(it) = it {
            out.push(format!("gear\t{i}\t{}", encode_item(it)));
        }
    }
    for (i, it) in run.inv.skills.iter().enumerate() {
        if let Some(it) = it {
            out.push(format!("skill\t{i}\t{}", encode_item(it)));
        }
    }
    for (i, pair) in run.inv.supports.iter().enumerate() {
        for (k, g) in pair.iter().enumerate() {
            if let Some(g) = g {
                // Local mod (VISION 9.2): the gem's quality as a fifth field.
                let q = run.inv.quality[i][k];
                out.push(format!("socket\t{i}\t{k}\t{g:?}\t{q}"));
            }
        }
    }
    for (i, it) in run.inv.bag.iter().enumerate() {
        if let Some(it) = it {
            out.push(format!("bag\t{i}\t{}", encode_item(it)));
        }
    }
    for (key, xp) in &run.skill_xp {
        out.push(format!("skillxp\t{key}\t{xp}"));
    }
    for (i, it) in stash.slots.iter().enumerate() {
        if let Some(it) = it {
            out.push(format!("stash\t{i}\t{}", encode_item(it)));
        }
    }
    out.join("\n") + "\n"
}

/// Apply a save onto a fresh run of the same class. Returns false if the text is not a save.
fn decode_into(text: &str, run: &mut Run, stash: &mut super::town::Stash) -> bool {
    let mut lines = text.lines();
    if lines.next() != Some(VERSION) {
        return false;
    }
    run.inv.gear = Default::default();
    run.inv.skills = Default::default();
    run.inv.supports = [[None; super::items::SUPPORT_SOCKETS]; SKILL_SLOTS];
    run.inv.quality = [[0; super::items::SUPPORT_SOCKETS]; SKILL_SLOTS];
    run.inv.bag = vec![None; BAG_SLOTS];
    stash.slots = vec![None; super::town::STASH_SLOTS];
    for line in lines {
        let (tag, rest) = line.split_once('\t').unwrap_or((line, ""));
        let num = |s: &str| s.trim().parse::<u64>().ok();
        match tag {
            "level" => run.level = num(rest).unwrap_or(1).max(1) as u32,
            "xp" => run.xp = rest.trim().parse().unwrap_or(0.0),
            "gold" => run.gold = num(rest).unwrap_or(0) as u32,
            "points" => run.points = num(rest).unwrap_or(0) as u32,
            "tier" => run.tier = num(rest).unwrap_or(1).max(1) as u32,
            "skillxp" => {
                if let Some((key, xp)) = rest.split_once('\t') {
                    if let (Some(def), Ok(xp)) =
                        (data::ABILITIES.iter().find(|a| a.key == key), xp.parse::<f32>())
                    {
                        run.skill_xp.insert(def.key, xp);
                    }
                }
            }
            "filter" => run.loot_filter = (num(rest).unwrap_or(0) as u8).min(2),
            "pinnacle" => {
                let mut f = rest.split('\t').map(|v| v.parse::<u32>().unwrap_or(0));
                run.pinnacle_keys = f.next().unwrap_or(0);
                run.pinnacle_wins = f.next().unwrap_or(0);
            }
            "potmods" => {
                for (i, w) in rest.split('\t').take(5).enumerate() {
                    run.potion_mods[i] = w.parse::<u8>().unwrap_or(0).min(4);
                }
            }
            "return" => {
                let w: Vec<f32> = rest.split('\t').filter_map(|x| x.parse().ok()).collect();
                if let [stage, x, y, z] = w[..] {
                    run.return_stage = stage as usize;
                    run.return_point = Some(Vec3::new(x, y, z));
                }
            }
            "mastery" => {
                for (i, w) in rest.split('\t').take(3).enumerate() {
                    run.masteries[i] = w.parse::<u8>().unwrap_or(0).min(2);
                }
            }
            "seen" => {
                let mut w = rest.split('\t');
                run.zones_seen = w.next().and_then(|x| x.parse().ok()).unwrap_or(0);
                run.stars_claimed = w.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            }
            "atlas" => {
                run.zone_best = rest.split('\t').map(|x| x.parse().unwrap_or(0)).collect();
            }
            "orbs" => {
                for (i, w) in rest.split('\t').take(3).enumerate() {
                    run.orbs[i] = w.parse().unwrap_or(0);
                }
            }
            "tree" => {
                for (i, w) in rest.split('\t').take(super::tree::TREE_WORDS).enumerate() {
                    run.tree[i] = w.parse().unwrap_or(0);
                }
            }
            "gear" | "skill" | "bag" | "stash" => {
                let Some((idx, item)) = rest.split_once('\t') else { continue };
                let (Some(i), Some(it)) = (idx.parse::<usize>().ok(), decode_item(item)) else {
                    continue;
                };
                let target = match tag {
                    "gear" => run.inv.gear.get_mut(i),
                    "skill" => run.inv.skills.get_mut(i),
                    "bag" => run.inv.bag.get_mut(i),
                    _ => stash.slots.get_mut(i),
                };
                if let Some(t) = target {
                    *t = Some(it);
                }
            }
            "socket" => {
                let f: Vec<&str> = rest.split('\t').collect();
                if let [i, k, g, ..] = f[..] {
                    let q = f.get(3).and_then(|q| q.parse::<u8>().ok()).unwrap_or(0);
                    let gem = ALL_SUPPORTS.iter().find(|x| format!("{x:?}") == g).copied();
                    if let (Ok(i), Ok(k), Some(gem)) = (i.parse::<usize>(), k.parse::<usize>(), gem) {
                        if i < SKILL_SLOTS && k < super::items::SUPPORT_SOCKETS {
                            run.inv.supports[i][k] = Some(gem);
                            run.inv.quality[i][k] = q.min(super::gems::MAX_QUALITY);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    // A save with no skill slotted would leave the hero unarmed: give back the class's first.
    if run.inv.skills.iter().all(Option::is_none) {
        run.inv.skills[0] = Some(Item::skill(run.class.start, 1));
    }
    stash.version += 1;
    run.sync_abilities();
    run.hp = run.stats().max_hp;
    true
}

/// Load the class's save once per run, then write the run back every few seconds.
pub(super) fn autosave(
    time: Res<Time<Real>>,
    phase: Res<State<Phase>>,
    mut state: ResMut<SaveState>,
    mut run: ResMut<Run>,
    mut stash: ResMut<super::town::Stash>,
) {
    if matches!(phase.get(), Phase::Menu) {
        state.checked_for = None;
        return;
    }
    if !matches!(phase.get(), Phase::Playing) {
        return;
    }
    let class = run.class.name;
    if state.checked_for != Some(class) {
        state.checked_for = Some(class);
        state.timer = AUTOSAVE_SECS;
        let text = save_path(class).and_then(|p| crate::local_state::read_to_string(&p).ok());
        if let Some(text) = text {
            if decode_into(&text, &mut run, &mut stash) {
                run.banner = Some((
                    format!("Welcome back: level {} {} (tier {})", run.level, class, run.tier),
                    4.0,
                ));
                info!("survivors: loaded the {class} save");
            }
        }
        return;
    }
    if run.dead_t.is_some() {
        return;
    }
    state.timer -= time.delta_secs();
    if state.timer > 0.0 {
        return;
    }
    state.timer = AUTOSAVE_SECS;
    if let Some(path) = save_path(class) {
        if let Err(e) = crate::local_state::write_atomic(&path, &encode(&run, &stash)) {
            warn!("survivors: could not save {}: {e}", path.display());
        }
    }
}

/// Local mod: save at once when the pause menu opens (its Quit exits without the next autosave),
/// but only after this class's save was loaded, so an empty run never overwrites a character.
pub(super) fn save_on_pause(
    state: Res<SaveState>,
    run: Res<Run>,
    stash: Res<super::town::Stash>,
) {
    let class = run.class.name;
    if state.checked_for != Some(class) || run.dead_t.is_some() {
        return;
    }
    if let Some(path) = save_path(class) {
        match crate::local_state::write_atomic(&path, &encode(&run, &stash)) {
            Ok(()) => info!("survivors: saved on pause"),
            Err(e) => warn!("survivors: could not save {}: {e}", path.display()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::gems::SupportKind;
    use crate::survivors::items::{roll_gear_for_level, roll_unique};
    use crate::survivors::Rng;

    #[test]
    fn a_save_round_trips_the_character() {
        let mut rng = Rng::default();
        let mut run = Run::default();
        run.level = 17;
        run.xp = 42.5;
        run.gold = 1234;
        run.points = 3;
        run.tier = 4;
        run.orbs = [2, 0, 5];
        run.skill_xp.insert(data::ABILITIES[0].key, 77.5);
        run.tree[0] = 0b1011;
        run.tree[2] = 7;
        run.tree[3] = 1 << 40;
        run.tree[5] = 1 << 5;
        run.tree[12] = 1 << 9;
        run.inv.gear[0] = Some(roll_gear_for_level(&mut rng, 9, Slot::Weapon, 0, Rarity::Epic));
        run.inv.gear[5] = Some(roll_unique(&mut rng, 9));
        run.inv.skills[0] = Some(Item::skill(data::ABILITIES[0].key, 3));
        run.inv.supports[0][1] = Some(SupportKind::Fork);
        run.inv.quality[0][1] = 13;
        run.inv.bag = vec![None; BAG_SLOTS];
        run.inv.bag[7] = Some(Item::support(SupportKind::SpellEcho));
        let mut stash = super::super::town::Stash::default();
        stash.slots[2] = Some(roll_gear_for_level(&mut rng, 3, Slot::Feet, 0, Rarity::Rare));

        run.loot_filter = 2;
        run.pinnacle_keys = 2;
        run.pinnacle_wins = 1;
        run.potion_mods = [4, 0, 2, 0, 3];
        run.return_stage = 11;
        run.return_point = Some(Vec3::new(1.5, 2.0, -3.25));
        let text = encode(&run, &stash);
        let mut back = Run::default();
        let mut back_stash = super::super::town::Stash::default();
        assert!(decode_into(&text, &mut back, &mut back_stash));
        assert_eq!((back.level, back.gold, back.points, back.tier), (17, 1234, 3, 4));
        assert_eq!(back.tree, run.tree);
        assert_eq!(back.orbs, [2, 0, 5]);
        assert_eq!(back.loot_filter, 2);
        assert_eq!((back.pinnacle_keys, back.pinnacle_wins), (2, 1));
        assert_eq!(back.potion_mods, [4, 0, 2, 0, 3]);
        assert_eq!((back.return_stage, back.return_point), (11, Some(Vec3::new(1.5, 2.0, -3.25))));
        assert_eq!(back.skill_xp.get(data::ABILITIES[0].key), Some(&77.5));
        let (a, b) = (run.inv.gear[0].as_ref().unwrap(), back.inv.gear[0].as_ref().unwrap());
        assert_eq!((a.name.as_str(), a.rarity, a.mods.len()), (b.name.as_str(), b.rarity, b.mods.len()));
        assert_eq!(back.inv.gear[5].as_ref().unwrap().rarity, Rarity::Legendary);
        assert_eq!(back.inv.skills[0].as_ref().unwrap().level, 3);
        assert_eq!(back.inv.supports[0][1], Some(SupportKind::Fork));
        assert_eq!(back.inv.quality[0][1], 13, "socketed quality survives a save");
        assert!(back.inv.bag[7].is_some());
        assert!(back_stash.slots[2].is_some());
        assert_eq!(back.abilities.len(), 1);
    }

    #[test]
    fn skills_rank_up_through_use() {
        let mut run = Run::default();
        run.inv.skills[0] = Some(Item::skill(data::ABILITIES[0].key, 1));
        run.sync_abilities();
        run.grant_skill_xp(Run::skill_xp_needed(1) - 1.0);
        assert_eq!(run.inv.skills[0].as_ref().unwrap().level, 1);
        run.grant_skill_xp(5.0);
        assert_eq!(run.inv.skills[0].as_ref().unwrap().level, 2);
        assert_eq!(run.abilities[0].level, 2, "the cast list follows the slot");
    }
}
