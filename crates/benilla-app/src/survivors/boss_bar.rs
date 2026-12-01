//! Local mod: the boss health bar (VISION.md §8.29). While the road's boss is awake, a wide bar
//! at the top of the screen shows its name, its health and, below 30%, a red "ENRAGED" tag, so
//! the three-move fight (slam, fire, charge) reads at a glance.

use bevy::prelude::*;

use super::enemies::Enemy;
use super::hud::{self, HudFont};
use super::Phase;

const WIDTH: f32 = 460.0;

#[derive(Component)]
pub(super) struct BossBar;
#[derive(Component)]
pub(super) struct BossFill;
#[derive(Component)]
pub(super) struct BossLabel;

/// The bar's text: the boss's name, its health in percent, and the enrage tag.
pub(super) fn label(name: &str, hp: f32, max: f32, enraged: bool) -> String {
    let pct = (hp / max.max(1.0) * 100.0).clamp(0.0, 100.0);
    if enraged {
        format!("{name}  -  {pct:.0}%  -  ENRAGED")
    } else {
        format!("{name}  -  {pct:.0}%")
    }
}

pub(super) fn boss_bar(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    font: Option<Res<HudFont>>,
    enemies: Query<&Enemy>,
    mut bar: Query<&mut Visibility, With<BossBar>>,
    mut fill: Query<(&mut Node, &mut BackgroundColor), With<BossFill>>,
    mut text: Query<&mut Text, With<BossLabel>>,
) {
    let boss = enemies.iter().find(|e| e.area_boss && e.aggro && !e.dead);
    let show = boss.is_some() && *phase.get() == Phase::Playing;
    let Ok(mut vis) = bar.single_mut() else {
        let Some(font) = font else { return };
        commands
            .spawn((
                BossBar,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(54.0),
                    left: Val::Percent(50.0),
                    margin: UiRect::left(Val::Px(-WIDTH / 2.0)),
                    width: Val::Px(WIDTH),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(3.0),
                    ..default()
                },
                GlobalZIndex(6),
                Visibility::Hidden,
            ))
            .with_children(|b| {
                b.spawn((BossLabel, hud::text_bundle(&font.0, "", 15.0, Color::srgb(1.0, 0.62, 0.2))));
                b.spawn((
                    Node {
                        width: Val::Px(WIDTH),
                        height: Val::Px(12.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.05, 0.02, 0.02, 0.85)),
                    BorderColor::all(Color::srgb(0.55, 0.40, 0.20)),
                ))
                .with_children(|track| {
                    track.spawn((
                        BossFill,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.75, 0.12, 0.10)),
                    ));
                });
            });
        return;
    };
    let want = if show { Visibility::Inherited } else { Visibility::Hidden };
    if *vis != want {
        *vis = want;
    }
    let Some(e) = boss else { return };
    if let Ok((mut node, mut bg)) = fill.single_mut() {
        node.width = Val::Percent((e.hp / e.max_hp.max(1.0) * 100.0).clamp(0.0, 100.0));
        let col = if e.enraged {
            Color::srgb(1.0, 0.25, 0.05)
        } else {
            Color::srgb(0.75, 0.12, 0.10)
        };
        if bg.0 != col {
            bg.0 = col;
        }
    }
    if let Ok(mut t) = text.single_mut() {
        let want = label(e.def.name, e.hp, e.max_hp, e.enraged);
        if **t != want {
            **t = want;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_label_reads_health_and_enrage() {
        assert_eq!(label("Hogger", 500.0, 1000.0, false), "Hogger  -  50%");
        assert_eq!(label("Hogger", 200.0, 1000.0, true), "Hogger  -  20%  -  ENRAGED");
        assert_eq!(label("Hogger", -5.0, 1000.0, false), "Hogger  -  0%");
    }
}
