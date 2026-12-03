//! Local mod: monster health bars (VISION.md §13.2). A small bar appears over a monster the first
//! time it takes damage and goes when it dies; a white "chip" holds the last hit for a moment and
//! then slides down to the new health, so a big hit reads as big without numbers. Champions get a
//! blue edge, bosses and elite leaders an orange one (matching `enemies::foe_labels`); the road's
//! area boss keeps its big bar at the top of the screen instead.

use bevy::prelude::*;

use super::enemies::Enemy;

const BAR_W: f32 = 46.0;
const BAR_H: f32 = 5.0;
/// Bars on screen at once; a blob of 14 plus a couple of packs fits.
const MAX_BARS: usize = 40;
/// How long the chip holds the old health after a hit, and how fast it then falls (bar widths a
/// second).
const CHIP_HOLD: f32 = 0.25;
const CHIP_RATE: f32 = 1.6;

#[derive(Component)]
pub(super) struct FoeBar {
    target: Entity,
    /// Health shown by the chip, the health last frame, and the hold left (all 0..1 or seconds).
    chip: f32,
    last: f32,
    hold: f32,
}

#[derive(Component)]
pub(super) struct FoeBarFill;

#[derive(Component)]
pub(super) struct FoeBarChip;

/// Marks a monster that already has its bar.
#[derive(Component)]
pub(super) struct FoeBarred;

/// One frame of the chip: `(chip, hold)` after `dt`, with the monster at `life` and the hold
/// restarted by the caller on a fresh hit. A heal pulls the chip up at once.
pub(super) fn chip_step(chip: f32, hold: f32, life: f32, dt: f32) -> (f32, f32) {
    if life >= chip {
        return (life, 0.0);
    }
    if hold > 0.0 {
        return (chip, (hold - dt).max(0.0));
    }
    ((chip - CHIP_RATE * dt).max(life), 0.0)
}

fn edge(en: &Enemy) -> Color {
    if en.boss {
        Color::srgb(1.0, 0.55, 0.15)
    } else if en.champion > 0 {
        Color::srgb(0.45, 0.7, 1.0)
    } else {
        Color::srgba(0.0, 0.0, 0.0, 0.85)
    }
}

#[allow(clippy::type_complexity)]
pub(super) fn foe_bars(
    mut commands: Commands,
    time: Res<Time>,
    ui_scale: Res<UiScale>,
    fresh: Query<(Entity, &Enemy), Without<FoeBarred>>,
    foes: Query<(&Transform, &Enemy)>,
    cams: Query<(&Camera, &Transform), With<benilla_world::view::WorldCamera>>,
    mut bars: Query<(Entity, &mut FoeBar, &mut Node, &mut Visibility, &Children)>,
    mut fills: Query<&mut Node, (With<FoeBarFill>, Without<FoeBar>, Without<FoeBarChip>)>,
    mut chips: Query<&mut Node, (With<FoeBarChip>, Without<FoeBar>, Without<FoeBarFill>)>,
) {
    let mut count = bars.iter().count();
    for (e, en) in &fresh {
        if count >= MAX_BARS {
            break;
        }
        if en.dead || en.area_boss || en.hp >= en.max_hp {
            continue;
        }
        count += 1;
        let life = (en.hp / en.max_hp.max(1.0)).clamp(0.0, 1.0);
        commands.entity(e).insert(FoeBarred);
        commands
            .spawn((
                FoeBar {
                    target: e,
                    chip: 1.0,
                    last: life,
                    hold: CHIP_HOLD,
                },
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Px(BAR_W + 2.0),
                    height: Val::Px(BAR_H + 2.0),
                    border: UiRect::all(Val::Px(1.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.02, 0.02, 0.8)),
                BorderColor::all(edge(en)),
                GlobalZIndex(4),
                Visibility::Hidden,
            ))
            .with_children(|b| {
                let bar = |w: f32| Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    height: Val::Percent(100.0),
                    width: Val::Percent(w * 100.0),
                    ..default()
                };
                b.spawn((FoeBarChip, bar(1.0), BackgroundColor(Color::srgba(1.0, 0.92, 0.8, 0.9))));
                b.spawn((FoeBarFill, bar(life), BackgroundColor(Color::srgb(0.82, 0.12, 0.08))));
            });
    }
    let Ok((cam, cam_tf)) = cams.single() else { return };
    let cam_gt = GlobalTransform::from(*cam_tf);
    let s = ui_scale.0.max(0.01);
    let dt = time.delta_secs();
    for (bar_e, mut bar, mut node, mut vis, children) in &mut bars {
        let Ok((tf, en)) = foes.get(bar.target) else {
            commands.entity(bar_e).despawn();
            continue;
        };
        if en.dead {
            commands.entity(bar_e).despawn();
            continue;
        }
        let life = (en.hp / en.max_hp.max(1.0)).clamp(0.0, 1.0);
        if life < bar.last - 1e-4 {
            bar.hold = CHIP_HOLD;
        }
        bar.last = life;
        let (chip, hold) = chip_step(bar.chip, bar.hold, life, dt);
        bar.chip = chip;
        bar.hold = hold;
        // Just under the name label's seat.
        let lift = 2.6 + en.radius * 1.5;
        let at = cam.world_to_viewport(&cam_gt, tf.translation + Vec3::Y * lift).ok();
        let want = if at.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *vis != want {
            *vis = want;
        }
        let Some(p) = at else { continue };
        node.left = Val::Px(p.x / s - BAR_W * 0.5);
        node.top = Val::Px(p.y / s + 8.0);
        for c in children.iter() {
            if let Ok(mut n) = fills.get_mut(c) {
                n.width = Val::Percent(life * 100.0);
            } else if let Ok(mut n) = chips.get_mut(c) {
                n.width = Val::Percent(bar.chip * 100.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chip_holds_then_slides_to_the_new_health() {
        // A hit from full to 40%: the chip holds at 100% for the hold time...
        let (chip, hold) = chip_step(1.0, CHIP_HOLD, 0.4, 0.1);
        assert_eq!(chip, 1.0);
        assert!(hold > 0.0);
        let (chip, hold) = chip_step(chip, hold, 0.4, 0.2);
        assert_eq!((chip, hold), (1.0, 0.0));
        // ...then falls at CHIP_RATE and stops at the health, never below.
        let (chip, _) = chip_step(chip, 0.0, 0.4, 0.1);
        assert!((chip - (1.0 - CHIP_RATE * 0.1)).abs() < 1e-5);
        let (chip, _) = chip_step(chip, 0.0, 0.4, 5.0);
        assert_eq!(chip, 0.4);
        // A heal pulls the chip up at once.
        assert_eq!(chip_step(0.4, 0.0, 0.7, 0.016), (0.7, 0.0));
    }
}
