//! Local mod: the controls card on `H` (VISION.md §8.23). A see-through panel at the left of the
//! screen lists every key; it does not pause, so it can stay open while learning.

use bevy::prelude::*;

use super::hud::{self, HudFont};
use super::Phase;

/// Every control the mod uses, grouped: `(key, what it does)`; an empty key starts a heading.
pub(super) const CONTROLS: &[(&str, &str)] = &[
    ("", "MOVE AND LOOK"),
    ("W A S D", "move"),
    ("Space", "jump"),
    ("F", "movement skill (Blink, Charge...) from level 5"),
    ("Right-drag", "turn the camera (C locks / unlocks it)"),
    ("Wheel", "zoom"),
    ("", "FIGHT"),
    ("1 2 3 4 Q R", "cast skill slot 1-6; hold to keep casting"),
    ("Tab / Left-click", "target the nearest enemy / the one clicked"),
    ("Z", "auto-cast on/off"),
    ("Shift+1..5", "drink a potion"),
    ("", "LOOT AND TOWN"),
    ("E", "talk, open the Map Device, open strongboxes"),
    ("T", "recall to Goldshire (the device can bring you back)"),
    ("L / hold Alt", "loot filter / show every label"),
    ("", "SCREENS"),
    ("I", "character, gear, skills and gems"),
    ("P", "passive tree"),
    ("M", "zone map: right-click notes a route, Enter plays it"),
    ("U", "collection: uniques found, sets, bonus"),
    ("G", "colour grading on / off"),
    ("Esc", "pause"),
    ("F1", "dev panel"),
    ("H", "this card"),
];

#[derive(Component)]
pub(super) struct HelpCard;

/// Whether the card is shown.
#[derive(Resource, Default)]
pub(super) struct HelpState(pub bool);

pub(super) fn help_card(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    font: Option<Res<HudFont>>,
    mut state: ResMut<HelpState>,
    mut card: Query<&mut Visibility, With<HelpCard>>,
) {
    if *phase.get() == Phase::Playing && keys.just_pressed(KeyCode::KeyH) {
        state.0 = !state.0;
    }
    let show = state.0 && *phase.get() == Phase::Playing;
    match card.single_mut() {
        Ok(mut v) => {
            let want = if show { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
        Err(_) => {
            let Some(font) = font else { return };
            let f = &font.0;
            commands
                .spawn((
                    HelpCard,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(14.0),
                        top: Val::Px(120.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(2.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.78)),
                    BorderColor::all(Color::srgb(0.55, 0.45, 0.25)),
                    GlobalZIndex(7),
                    Visibility::Hidden,
                ))
                .with_children(|c| {
                    for (key, what) in CONTROLS {
                        if key.is_empty() {
                            c.spawn((
                                Node {
                                    margin: UiRect::top(Val::Px(5.0)),
                                    ..default()
                                },
                                hud::text_bundle(f, *what, 11.0, Color::srgb(0.70, 0.66, 0.58)),
                            ));
                            continue;
                        }
                        c.spawn(Node {
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn((
                                Node {
                                    width: Val::Px(112.0),
                                    ..default()
                                },
                                hud::text_bundle(f, *key, 12.5, Color::srgb(1.0, 0.84, 0.35)),
                            ));
                            row.spawn(hud::text_bundle(f, *what, 12.5, Color::WHITE));
                        });
                    }
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_covers_the_new_keys() {
        let keys: String = CONTROLS.iter().map(|(k, _)| *k).collect::<Vec<_>>().join(" ");
        for k in ["1 2 3 4 Q R", "Tab", "Shift+1..5", "M", "L", "T", "E", "H"] {
            assert!(keys.contains(k), "{k} missing from the controls card");
        }
    }
}
