//! Local mod: game feel (VISION.md §13.3-13.4). Banners no longer vanish unread: when a new one
//! replaces one still on screen, the old one steps into a trail of two smaller lines under it for a
//! few seconds. And danger is felt: a red vignette closes in below 35% health (pulsing faster
//! below 20%), and a hit worth 12% of maximum health or more flashes the screen's edge.

use bevy::prelude::*;

use super::fill::FillMaterial;
use super::hud::{BannerBox, BannerText, BannerTrail};
use super::{AreaMode, Phase, Run};

/// How long an overwritten banner stays in the trail, and how many lines the trail keeps.
const TRAIL_SECS: f32 = 3.0;
const TRAIL_LINES: usize = 2;

/// Keeps the trail of overwritten banners and shows or hides the banner's backing.
#[allow(clippy::type_complexity)]
pub(super) fn banner_trail(
    time: Res<Time<Real>>,
    phase: Res<State<Phase>>,
    shown: Query<&Text, With<BannerText>>,
    mut boxes: Query<&mut Node, (With<BannerBox>, Without<BannerTrail>)>,
    mut trail_ui: Query<(&BannerTrail, &mut Node, &mut Text, &mut TextColor), Without<BannerText>>,
    mut last: Local<String>,
    mut trail: Local<Vec<(String, f32)>>,
) {
    let now = shown.single().map(|t| t.0.clone()).unwrap_or_default();
    step_trail(&mut last, &mut trail, &now, time.delta_secs());
    let playing = *phase.get() == Phase::Playing;
    if let Ok(mut n) = boxes.single_mut() {
        let want = if now.is_empty() { Display::None } else { Display::Flex };
        if n.display != want {
            n.display = want;
        }
    }
    for (BannerTrail(k), mut node, mut text, mut color) in &mut trail_ui {
        let line = trail.get(*k).filter(|_| playing);
        let want = if line.is_some() { Display::Flex } else { Display::None };
        if node.display != want {
            node.display = want;
        }
        if let Some((msg, left)) = line {
            if text.0 != *msg {
                text.0.clone_from(msg);
            }
            // Fade over the last 0.6 s; the second line is dimmer than the first.
            let a = (left / 0.6).clamp(0.0, 1.0) * if *k == 0 { 0.85 } else { 0.6 };
            color.0 = Color::srgba(1.0, 0.82, 0.45, a);
        }
    }
}

/// One frame of the trail: when the shown banner changes from one message to another, the old one
/// joins the front of the trail; a banner that simply ran out does not. Pure, for the test.
pub(super) fn step_trail(last: &mut String, trail: &mut Vec<(String, f32)>, now: &str, dt: f32) {
    if now != last.as_str() {
        if !last.is_empty() && !now.is_empty() {
            trail.retain(|(m, _)| m != last.as_str());
            trail.insert(0, (std::mem::take(last), TRAIL_SECS));
            trail.truncate(TRAIL_LINES);
        }
        *last = now.to_string();
    }
    trail.retain(|(m, _)| m != now);
    for (_, left) in trail.iter_mut() {
        *left -= dt;
    }
    trail.retain(|(_, left)| *left > 0.0);
}

/// The full-screen red edge.
#[derive(Component)]
pub(super) struct DangerVignette(Handle<FillMaterial>);

/// How strong the red edge is (0..1 of its peak) at health `life` (0..1), with `flash` (0..1) left
/// of a heavy-hit flash, at time `t` seconds.
pub(super) fn danger(life: f32, flash: f32, t: f32) -> f32 {
    let low = ((0.35 - life) / 0.35).clamp(0.0, 1.0);
    let hz = if life < 0.20 { 1.8 } else { 1.0 };
    let pulse = 0.75 + 0.25 * (t * std::f32::consts::TAU * hz).sin();
    let base = if life <= 0.0 { 0.0 } else { low.sqrt() * pulse };
    base.max(flash)
}

/// Share of maximum health one hit must take to flash the edge.
const HEAVY_HIT: f32 = 0.12;
const FLASH_SECS: f32 = 0.35;
/// The edge's alpha at full strength.
const PEAK_ALPHA: f32 = 0.55;

fn vignette(strength: f32) -> FillMaterial {
    FillMaterial::radial(
        Color::srgba(0.55, 0.0, 0.0, 0.0),
        Color::srgba(0.55, 0.0, 0.0, PEAK_ALPHA * strength.clamp(0.0, 1.0)),
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn danger_vignette(
    mut commands: Commands,
    time: Res<Time<Real>>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    mut fills: ResMut<Assets<FillMaterial>>,
    mut nodes: Query<(&DangerVignette, &mut Visibility)>,
    mut prev_hp: Local<Option<f32>>,
    mut flash: Local<f32>,
    mut shown: Local<i32>,
) {
    let Ok((v, mut vis)) = nodes.single_mut() else {
        let handle = fills.add(vignette(0.0));
        commands.spawn((
            DangerVignette(handle.clone()),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            MaterialNode(handle),
            // Over the world and the HUD's plates, under every modal screen.
            GlobalZIndex(3),
            Visibility::Hidden,
            bevy::ui::FocusPolicy::Pass,
        ));
        return;
    };
    let dt = time.delta_secs();
    let max_hp = run.stats().max_hp.max(1.0);
    let in_fight = *phase.get() == Phase::Playing && !matches!(run.area, AreaMode::Town);
    if let Some(prev) = *prev_hp {
        if in_fight && prev - run.hp >= HEAVY_HIT * max_hp {
            *flash = 1.0;
        }
    }
    *prev_hp = Some(run.hp);
    *flash = (*flash - dt / FLASH_SECS).max(0.0);
    let s = if in_fight {
        danger(run.hp / max_hp, *flash, time.elapsed_secs())
    } else {
        0.0
    };
    // Rebuild the material only when the strength moves a visible step.
    let step = (s * 48.0).round() as i32;
    if step != *shown {
        *shown = step;
        if let Some(m) = fills.get_mut(&v.0) {
            *m = vignette(step as f32 / 48.0);
        }
    }
    let want = if step > 0 { Visibility::Inherited } else { Visibility::Hidden };
    if *vis != want {
        *vis = want;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overwritten_banners_join_the_trail_and_expired_ones_do_not() {
        let (mut last, mut trail) = (String::new(), Vec::new());
        step_trail(&mut last, &mut trail, "The boss falls!", 0.1);
        assert!(trail.is_empty());
        step_trail(&mut last, &mut trail, "A unique drops: Thunderfury!", 0.1);
        assert_eq!(trail.len(), 1);
        assert_eq!(trail[0].0, "The boss falls!");
        step_trail(&mut last, &mut trail, "Objective complete!", 0.1);
        assert_eq!(trail[0].0, "A unique drops: Thunderfury!");
        assert_eq!(trail.len(), 2);
        // The current banner ran out: nothing new joins, and the trail fades on its own.
        step_trail(&mut last, &mut trail, "", 0.1);
        assert_eq!(trail.len(), 2);
        step_trail(&mut last, &mut trail, "", TRAIL_SECS);
        assert!(trail.is_empty());
    }

    #[test]
    fn danger_rises_as_health_falls_and_flashes_on_heavy_hits() {
        assert_eq!(danger(0.9, 0.0, 0.0), 0.0);
        assert_eq!(danger(0.35, 0.0, 0.0), 0.0);
        let mid = danger(0.25, 0.0, 0.0);
        let low = danger(0.05, 0.0, 0.0);
        assert!(mid > 0.0 && low > mid && low <= 1.0);
        assert_eq!(danger(0.0, 0.0, 0.0), 0.0, "dead: the death screen takes over");
        assert_eq!(danger(0.9, 0.8, 0.0), 0.8);
    }
}
