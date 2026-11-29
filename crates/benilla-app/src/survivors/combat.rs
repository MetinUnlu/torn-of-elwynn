//! Local mod: manual combat (VISION.md §8.1). Skills fire on their keys (`1 2 3 4 Q R`, held to
//! repeat) instead of by themselves; `Tab` cycles the nearest enemies, a left-click on one selects
//! it, `Z` toggles the old auto-cast for relaxed play or the test bot.

use bevy::prelude::*;

use super::enemies::Enemy;
use super::hero::{AimPoint, Hero};
use super::items::ItemKind;
use super::units::flat;
use super::{Phase, Run};

/// The key glyph for each skill slot, left to right on the hotbar.
pub(super) const SLOT_KEYS: [&str; 6] = ["1", "2", "3", "4", "Q", "R"];
const SLOT_KEYCODES: [KeyCode; 6] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::KeyQ,
    KeyCode::KeyR,
];

/// How far Tab looks for enemies, and how close a click must land to an enemy to select it.
const TAB_RANGE: f32 = 45.0;
const CLICK_SLOP: f32 = 2.5;

#[derive(Resource)]
pub(super) struct Combat {
    /// The old survivor behaviour: every skill fires by itself.
    pub auto_cast: bool,
    /// The selected enemy, if any.
    pub target: Option<Entity>,
    /// Skill slots whose key is held this frame.
    pub held: [bool; 6],
    /// Seconds left of each slot's red "out of range" flash on the hotbar.
    pub flash: [f32; 6],
    /// Local mod (VISION 8.2): each slot's trigger internal cooldown.
    pub trig_cd: [f32; 6],
}

impl Default for Combat {
    fn default() -> Self {
        Self {
            auto_cast: false,
            target: None,
            held: [false; 6],
            flash: [0.0; 6],
            trig_cd: [0.0; 6],
        }
    }
}

impl Combat {
    /// Whether skill slot `slot` may fire this frame (its key is held, or auto-cast is on).
    pub(super) fn wants(&self, slot: usize) -> bool {
        self.auto_cast || self.held.get(slot).copied().unwrap_or(false)
    }
}

/// The skill slot (0-5) holding the ability at `run.abilities[i]`.
pub(super) fn slot_of(run: &Run, i: usize) -> Option<usize> {
    let key = run.abilities.get(i)?.def.key;
    run.inv
        .skills
        .iter()
        .position(|s| s.as_ref().is_some_and(|it| it.kind == ItemKind::Skill(key)))
}

/// The trigger that fires the skill in `slot`, if a trigger gem is socketed with it.
pub(super) fn slot_trigger(run: &Run, slot: usize) -> Option<super::gems::Trigger> {
    let item = run.inv.skills.get(slot)?.as_ref()?;
    let ItemKind::Skill(key) = item.kind else { return None };
    let def = super::data::ABILITIES.iter().find(|a| a.key == key)?;
    let linked = run.inv.supports.get(slot)?;
    super::gems::supports_apply(def, linked).trigger
}

/// The hotbar glyph for a skill slot: its key, or the trigger event that fires it.
pub(super) fn slot_glyph(run: &Run, slot: usize) -> &'static str {
    match slot_trigger(run, slot) {
        Some(t) => t.glyph(),
        None => SLOT_KEYS.get(slot).copied().unwrap_or(""),
    }
}

/// Whether a ready skill fires this frame: a trigger skill on its event (and off its internal
/// cooldown), any other skill on its key or with auto-cast on.
pub(super) fn should_fire(
    combat: &Combat,
    slot: usize,
    trigger: Option<super::gems::Trigger>,
    events: u8,
) -> bool {
    match trigger {
        Some(t) => events & t.bit() != 0 && combat.trig_cd.get(slot).is_none_or(|c| *c <= 0.0),
        None => combat.wants(slot),
    }
}

/// Tab: the nearest enemy first, then outward from the current target, wrapping round (WoW).
/// `order` is sorted nearest first.
pub(super) fn next_target(order: &[Entity], current: Option<Entity>) -> Option<Entity> {
    if order.is_empty() {
        return None;
    }
    let next = current
        .and_then(|t| order.iter().position(|e| *e == t))
        .map_or(0, |k| (k + 1) % order.len());
    Some(order[next])
}

/// A hotbar slot's red flash overlay ("nothing in reach").
#[derive(Component)]
pub(super) struct SlotFlash(pub usize);

pub(super) fn slot_flash(combat: Res<Combat>, mut q: Query<(&SlotFlash, &mut BackgroundColor)>) {
    for (SlotFlash(slot), mut bg) in &mut q {
        let t = combat.flash.get(*slot).copied().unwrap_or(0.0);
        let want = if t > 0.0 {
            Color::srgba(0.9, 0.1, 0.05, 0.25 + t)
        } else {
            Color::NONE
        };
        if bg.0 != want {
            bg.0 = want;
        }
    }
}

/// Keys, Tab, clicks and the auto-cast toggle; the selected target is dropped when it dies.
#[allow(clippy::too_many_arguments)]
pub(super) fn combat_input(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    time: Res<Time<Real>>,
    phase: Res<State<Phase>>,
    aim: Res<AimPoint>,
    mut run: ResMut<Run>,
    mut combat: ResMut<Combat>,
    hero: Query<&Transform, With<Hero>>,
    foes: Query<(Entity, &Transform, &Enemy)>,
    ui: Query<&Interaction>,
) {
    let dt = time.delta_secs();
    for f in &mut combat.flash {
        *f = (*f - dt).max(0.0);
    }
    if combat
        .target
        .is_some_and(|t| foes.get(t).map_or(true, |(_, _, e)| e.dead))
    {
        combat.target = None;
    }
    let playing = *phase.get() == Phase::Playing && run.dead_t.is_none();
    // Shift+number drinks a potion (VISION 8.11): the skill keys stay quiet under Shift.
    let shift = super::potions::shift_held(&keys);
    for (slot, code) in SLOT_KEYCODES.iter().enumerate() {
        combat.held[slot] = playing && !shift && keys.pressed(*code);
    }
    if !playing {
        return;
    }
    // Local mod (VISION 8.12): `L` cycles the loot filter.
    if keys.just_pressed(KeyCode::KeyL) {
        run.loot_filter = (run.loot_filter + 1) % super::items::FILTER_NAMES.len() as u8;
        run.banner = Some((
            format!(
                "Loot filter: {} (hold Alt to show everything)",
                super::items::FILTER_NAMES[usize::from(run.loot_filter)]
            ),
            2.5,
        ));
    }
    if keys.just_pressed(KeyCode::KeyZ) {
        combat.auto_cast = !combat.auto_cast;
        run.banner = Some((
            if combat.auto_cast {
                "Auto-cast ON: skills fire by themselves (Z to turn off)".into()
            } else {
                "Auto-cast OFF: cast with 1 2 3 4 Q R (hold to repeat)".into()
            },
            2.5,
        ));
    }
    let Ok(htf) = hero.single() else { return };
    let hpos = htf.translation;
    let mut near: Vec<(Entity, f32)> = foes
        .iter()
        .filter(|(_, _, e)| !e.dead)
        .map(|(e, tf, _)| (e, flat(tf.translation - hpos).length()))
        .filter(|(_, d)| *d <= TAB_RANGE)
        .collect();
    near.sort_by(|a, b| a.1.total_cmp(&b.1));
    if keys.just_pressed(KeyCode::Tab) {
        let order: Vec<Entity> = near.iter().map(|(e, _)| *e).collect();
        combat.target = next_target(&order, combat.target).or(combat.target);
    }
    // Left click on the world (not on a HUD button): pick the enemy under the cursor, or clear.
    let over_ui = ui.iter().any(|i| *i != Interaction::None);
    if mouse.just_pressed(MouseButton::Left) && !over_ui {
        if let Some(at) = aim.0 {
            combat.target = foes
                .iter()
                .filter(|(_, _, e)| !e.dead)
                .map(|(e, tf, en)| (e, flat(tf.translation - at).length() - en.radius))
                .filter(|(_, d)| *d <= CLICK_SLOP)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(e, _)| e);
        }
    }
}

/// The selected target's marker: its name in gold over its head.
#[derive(Component)]
pub(super) struct TargetMarker;

pub(super) fn target_marker(
    mut commands: Commands,
    font: Option<Res<super::hud::HudFont>>,
    ui_scale: Res<UiScale>,
    combat: Res<Combat>,
    foes: Query<(&Transform, &Enemy)>,
    cams: Query<(&Camera, &Transform), With<benilla_world::view::WorldCamera>>,
    mut marker: Query<(Entity, &mut Node, &mut Visibility, &mut Text), With<TargetMarker>>,
) {
    let Some(font) = font else { return };
    let Ok((e, mut node, mut vis, mut text)) = marker.single_mut() else {
        commands.spawn((
            TargetMarker,
            Node {
                position_type: PositionType::Absolute,
                padding: UiRect::axes(Val::Px(4.0), Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
            GlobalZIndex(6),
            Visibility::Hidden,
            super::hud::text_bundle(&font.0, "", 12.0, Color::srgb(1.0, 0.84, 0.2)),
        ));
        return;
    };
    let _ = e;
    let shown = combat.target.and_then(|t| foes.get(t).ok()).and_then(|(tf, en)| {
        let (cam, cam_tf) = cams.single().ok()?;
        let lift = 3.4 + en.radius * 1.5;
        let p = cam
            .world_to_viewport(&GlobalTransform::from(*cam_tf), tf.translation + Vec3::Y * lift)
            .ok()?;
        Some((p, en.def.name))
    });
    match shown {
        Some((p, name)) => {
            let s = ui_scale.0.max(0.01);
            node.left = Val::Px(p.x / s - 55.0);
            node.top = Val::Px(p.y / s - 10.0);
            let want = format!("Target: {name}");
            if **text != want {
                **text = want;
            }
            if *vis != Visibility::Inherited {
                *vis = Visibility::Inherited;
            }
        }
        None => {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_gate_casting_unless_auto() {
        let mut c = Combat::default();
        assert!(!c.wants(0), "no key held: a ready skill waits");
        c.held[4] = true;
        assert!(c.wants(4) && !c.wants(0), "only the held slot fires");
        c.auto_cast = true;
        assert!((0..6).all(|s| c.wants(s)), "auto-cast fires everything");
    }

    #[test]
    fn trigger_skills_ignore_keys_and_respect_icd() {
        use super::super::gems::Trigger;
        let mut c = Combat::default();
        c.held[0] = true;
        assert!(!should_fire(&c, 0, Some(Trigger::Kill), 0), "a held key never fires a trigger");
        assert!(should_fire(&c, 0, Some(Trigger::Kill), Trigger::Kill.bit()));
        assert!(!should_fire(&c, 0, Some(Trigger::Kill), Trigger::Crit.bit()), "wrong event");
        c.trig_cd[0] = 0.3;
        assert!(!should_fire(&c, 0, Some(Trigger::Kill), Trigger::Kill.bit()), "internal cooldown");
        assert!(should_fire(&c, 0, None, 0), "a plain skill fires on its held key");
    }

    #[test]
    fn tab_cycles_nearest_first_and_wraps() {
        let a = Entity::from_raw_u32(1).unwrap();
        let b = Entity::from_raw_u32(2).unwrap();
        let c = Entity::from_raw_u32(3).unwrap();
        let order = [a, b, c];
        assert_eq!(next_target(&order, None), Some(a));
        assert_eq!(next_target(&order, Some(a)), Some(b));
        assert_eq!(next_target(&order, Some(c)), Some(a));
        // A target that walked out of range restarts at the nearest.
        let gone = Entity::from_raw_u32(9).unwrap();
        assert_eq!(next_target(&order, Some(gone)), Some(a));
        assert_eq!(next_target(&[], Some(a)), None);
    }
}
