//! Local mod: first-time tips (VISION.md §13.5). Each system explains itself once, the first time
//! it matters: one line in a box above the interact prompt for nine seconds, never two at once,
//! held back while the road boss is fighting. What has been shown is remembered for every class in
//! `survivors-tips.txt` beside the saves, so a second character is not taught twice.

use bevy::prelude::*;

use super::cards::Rarity;
use super::hud::{self, HudFont};
use super::items::ItemKind;
use super::{AreaMode, Phase, Run};

/// `(key, text)`. The key is what the tips file remembers; never rename one.
pub(super) const TIPS: [(&str, &str); 13] = [
    ("town", "Goldshire is home: walk up to anyone and press E. The glowing portal is the Map Device."),
    ("road", "Skills fire on 1-4, Q and R; Tab picks the nearest target. T recalls to town, M opens the map."),
    ("points", "You have a passive point: P opens the tree. Take a node next to one you already have."),
    ("potion", "Low on health: Shift+1 drinks a Healing Potion. Kills refill the belt; town fills it."),
    ("gem", "A support gem: open I, click a skill, then click the gem to socket it."),
    ("compare", "Hover a bag item in I: green and red lines compare it with what you wear."),
    ("orb", "An orb! Smith Argus's crafts take an orb instead of gold while you hold one."),
    ("unique", "A unique: its power is fixed and the forge cannot change it. U logs every one you find."),
    ("set", "A tier-set piece: two of a set light its (2) bonus, four its (4). Hover it to see them."),
    ("device", "Each map shows its boss, treasure and objective. Clear a map to open the next."),
    ("forge", "Reforge rerolls, Augment adds, Annul removes; the bench adds an exact affix you have learned."),
    ("map", "M shows the zone. Right-click draws a route; Enter plays it as the road."),
    ("death", "Death costs a little gold and XP, never gear. The portal can take you back where you fell."),
];

const TIP_SECS: f32 = 9.0;

#[derive(Resource, Default)]
pub(super) struct Tips {
    seen: Vec<String>,
    loaded: bool,
    queue: Vec<&'static str>,
    /// The tip on screen and its time left.
    showing: Option<(&'static str, f32)>,
}

impl Tips {
    fn seen(&self, key: &str) -> bool {
        self.seen.iter().any(|k| k == key)
    }

    /// Queue `key` unless it was shown before or is already waiting.
    pub(super) fn offer(&mut self, key: &'static str) {
        if !self.seen(key) && !self.queue.contains(&key) && self.showing.is_none_or(|(k, _)| k != key) {
            self.queue.push(key);
        }
    }

    pub(super) fn encode(&self) -> String {
        let mut out = String::from("# Local mod: first-time tips already shown, shared by every class\n");
        for k in &self.seen {
            out.push_str(k);
            out.push('\n');
        }
        out
    }

    pub(super) fn decode(text: &str) -> Self {
        Self {
            seen: text
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .map(str::to_string)
                .collect(),
            ..default()
        }
    }

    /// Advance the box by `dt`; `hold` keeps the next tip waiting. Returns a key newly put on
    /// screen (to remember it).
    pub(super) fn step(&mut self, dt: f32, hold: bool) -> Option<&'static str> {
        if let Some((_, left)) = self.showing.as_mut() {
            *left -= dt;
            if *left > 0.0 {
                return None;
            }
            self.showing = None;
        }
        if hold || self.queue.is_empty() {
            return None;
        }
        let key = self.queue.remove(0);
        self.showing = Some((key, TIP_SECS));
        self.seen.push(key.to_string());
        Some(key)
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::local_state::home().map(|h| h.join("survivors-tips.txt"))
}

/// The tips the current state calls for, in the order they should teach.
pub(super) fn triggers(run: &Run, phase: Phase) -> Vec<&'static str> {
    let mut out = Vec::new();
    let playing = phase == Phase::Playing;
    let on_road = matches!(run.area, AreaMode::Road { .. });
    if playing && run.area == AreaMode::Town {
        out.push("town");
    }
    if playing && on_road {
        out.push("road");
    }
    if run.points > 0 && run.level >= 2 {
        out.push("points");
    }
    let held = || run.inv.gear.iter().chain(run.inv.bag.iter()).flatten();
    if run.inv.bag.iter().flatten().any(|it| matches!(it.kind, ItemKind::Support(_))) {
        out.push("gem");
    }
    if run.inv.bag.iter().flatten().any(|it| {
        matches!(it.kind, ItemKind::Gear(_)) && matches!(it.rarity, Rarity::Rare | Rarity::Epic)
    }) {
        out.push("compare");
    }
    if run.orbs.iter().sum::<u32>() > 0 {
        out.push("orb");
    }
    if held().any(|it| it.rarity == Rarity::Legendary && super::sets::set_of(&it.name).is_none()) {
        out.push("unique");
    }
    if held().any(|it| super::sets::set_of(&it.name).is_some()) {
        out.push("set");
    }
    if phase == Phase::Waypoint {
        out.push("device");
    }
    if phase == Phase::Forge {
        out.push("forge");
    }
    if playing && on_road && run.elapsed - run.map_started > 90.0 {
        out.push("map");
    }
    out
}

#[derive(Component)]
pub(super) struct TipBox;

#[derive(Component)]
pub(super) struct TipText;

#[allow(clippy::too_many_arguments)]
pub(super) fn tips(
    mut commands: Commands,
    time: Res<Time<Real>>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    font: Option<Res<HudFont>>,
    mut tips: ResMut<Tips>,
    foes: Query<&super::enemies::Enemy>,
    mut boxes: Query<(&mut Node, &mut Visibility), With<TipBox>>,
    mut texts: Query<&mut Text, With<TipText>>,
    mut prev_hp: Local<f32>,
    opts: Res<super::options::Options>,
) {
    if !tips.loaded {
        let mut t = path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| Tips::decode(&s))
            .unwrap_or_default();
        t.loaded = true;
        *tips = t;
    }
    let ph = *phase.get();
    if ph == Phase::Menu {
        return;
    }
    for key in triggers(&run, ph) {
        tips.offer(key);
    }
    // Low health on the road, and a death (health reaching zero), are moments, not states.
    let max_hp = run.stats().max_hp.max(1.0);
    if matches!(run.area, AreaMode::Road { .. }) {
        if run.hp > 0.0 && run.hp / max_hp < 0.4 {
            tips.offer("potion");
        }
        if run.hp <= 0.0 && *prev_hp > 0.0 {
            tips.offer("death");
        }
    }
    *prev_hp = run.hp;
    let boss_fight = foes.iter().any(|e| e.area_boss && e.aggro && !e.dead);
    // Tips off (VISION 13.12) holds them all, unshown, until they are turned on again.
    let quiet = matches!(ph, Phase::LevelUp | Phase::Paused | Phase::Admin) || !opts.tips;
    if tips.step(time.delta_secs(), boss_fight || quiet).is_some() {
        if let Some(p) = path() {
            let _ = std::fs::write(p, tips.encode());
        }
    }
    let text = tips
        .showing
        .and_then(|(k, _)| TIPS.iter().find(|(key, _)| *key == k))
        .map(|(_, t)| *t);
    let Ok((mut node, mut vis)) = boxes.single_mut() else {
        let Some(font) = font else { return };
        commands
            .spawn((
                TipBox,
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(50.0),
                    bottom: Val::Px(140.0),
                    width: Val::Px(560.0),
                    margin: UiRect::left(Val::Px(-280.0)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(2.0),
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(5.0)),
                    display: Display::None,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.86)),
                BorderColor::all(Color::srgb(0.55, 0.45, 0.25)),
                // Over the modal screens too: the device and forge tips appear in them.
                GlobalZIndex(600),
                Visibility::Hidden,
                bevy::ui::FocusPolicy::Pass,
            ))
            .with_children(|b| {
                b.spawn(hud::text_bundle(&font.0, "Tip", 11.0, Color::srgb(1.0, 0.82, 0.25)));
                b.spawn((TipText, hud::centered_bundle(&font.0, "", 14.0, Color::srgb(0.92, 0.9, 0.85))));
                b.spawn(hud::text_bundle(&font.0, "H shows every key", 10.0, hud::DIM_GREY));
            });
        return;
    };
    let want = if text.is_some() && !quiet { Display::Flex } else { Display::None };
    if node.display != want {
        node.display = want;
        *vis = if want == Display::Flex { Visibility::Inherited } else { Visibility::Hidden };
    }
    if let (Some(t), Ok(mut tt)) = (text, texts.single_mut()) {
        if tt.0 != t {
            tt.0 = t.to_string();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tip_has_a_unique_key_and_fits_one_box() {
        let keys: std::collections::HashSet<&str> = TIPS.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys.len(), TIPS.len());
        assert!(TIPS.iter().all(|(_, t)| t.len() <= 110), "a tip is one short line");
    }

    #[test]
    fn tips_show_once_one_at_a_time_and_wait_for_quiet() {
        let mut t = Tips::default();
        t.offer("town");
        t.offer("road");
        t.offer("town");
        assert_eq!(t.queue, vec!["town", "road"]);
        assert_eq!(t.step(0.1, true), None, "held back in a boss fight");
        assert_eq!(t.step(0.1, false), Some("town"));
        assert_eq!(t.step(1.0, false), None, "one at a time");
        assert_eq!(t.step(TIP_SECS, false), Some("road"));
        t.offer("town");
        assert!(t.queue.is_empty(), "never twice");
        let back = Tips::decode(&t.encode());
        assert!(back.seen("town") && back.seen("road") && !back.seen("orb"));
    }

    #[test]
    fn a_fresh_road_hero_is_taught_the_keys() {
        let mut run = Run::default();
        run.area = AreaMode::Road { tier: 1 };
        let keys = triggers(&run, Phase::Playing);
        assert!(keys.contains(&"road") && !keys.contains(&"town"));
        run.orbs[0] = 1;
        assert!(triggers(&run, Phase::Playing).contains(&"orb"));
    }
}
