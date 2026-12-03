//! Local mod: game feel (VISION.md §13.3-13.4). Banners no longer vanish unread: when a new one
//! replaces one still on screen, the old one steps into a trail of two smaller lines under it for a
//! few seconds. And danger is felt: a red vignette closes in below 35% health (pulsing faster
//! below 20%), and a hit worth 12% of maximum health or more flashes the screen's edge.
//!
//! Impact (§13.9): big hits, slams landing nearby and leaders dying shake the camera (the trauma
//! model: trauma squared, smooth curves, quick drain), and the road boss's death plays a short
//! slow-motion "kill moment".

use bevy::prelude::*;

use benilla_world::view::WorldCamera;

use super::enemies::Enemy;
use super::fill::FillMaterial;
use super::hero::Hero;
use super::hud::{BannerBox, BannerText, BannerTrail};
use super::units::flat;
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

/// Local mod (VISION 13.9): every shake scales by this; 0 turns shaking off.
const SHAKE_SCALE: f32 = 1.0;
/// Trauma drained per second, and the shake's reach at full trauma (yards, yards, degrees).
const TRAUMA_DRAIN: f32 = 1.4;
const SHAKE_SIDE: f32 = 0.35;
const SHAKE_UP: f32 = 0.25;
const SHAKE_ROLL_DEG: f32 = 0.8;
/// A slam landing farther than this from the hero does not shake.
const SLAM_REACH: f32 = 14.0;
/// Trauma for an elite leader or called boss dying, and for the road boss.
const LEADER_TRAUMA: f32 = 0.30;
const ROAD_BOSS_TRAUMA: f32 = 0.80;
/// The kill moment: game speed, how long it holds (real seconds), and the ease back to full.
const SLOW_SPEED: f32 = 0.3;
const SLOW_HOLD: f32 = 0.35;
const SLOW_EASE: f32 = 0.45;

/// Trauma from a hit taking `share` of maximum health: none under [`HEAVY_HIT`], 0.30 there, rising
/// to 0.70 at 40%.
pub(super) fn hit_trauma(share: f32) -> f32 {
    if share < HEAVY_HIT {
        return 0.0;
    }
    0.30 + ((share - HEAVY_HIT) / (0.40 - HEAVY_HIT)).clamp(0.0, 1.0) * 0.40
}

/// Trauma from a slam landing `dist` yards from the hero, hit or dodged.
pub(super) fn slam_trauma(dist: f32) -> f32 {
    if dist > SLAM_REACH {
        return 0.0;
    }
    0.55 - 0.30 * (dist / SLAM_REACH)
}

/// The shake at `trauma`, `t` seconds in: sideways and up offsets in yards, roll in radians. Sums
/// of sines at unrelated rates (about 4-5 a second), so it is smooth, never per-frame jitter.
pub(super) fn shake(trauma: f32, t: f32) -> (f32, f32, f32) {
    let s = trauma.clamp(0.0, 1.0).powi(2) * SHAKE_SCALE;
    let wave = |a: f32, b: f32, p: f32| 0.6 * (t * a + p).sin() + 0.4 * (t * b + p * 1.7).sin();
    (
        s * SHAKE_SIDE * wave(27.0, 41.3, 0.0),
        s * SHAKE_UP * wave(31.7, 23.9, 1.3),
        s * SHAKE_ROLL_DEG.to_radians() * wave(19.3, 35.1, 2.6),
    )
}

/// Game speed `since` real seconds after the road boss died: held low, then eased back to 1.
pub(super) fn kill_moment_speed(since: f32) -> f32 {
    if since < SLOW_HOLD {
        return SLOW_SPEED;
    }
    // Exactly full speed at the end, so the moment always finishes despite rounding.
    if since >= SLOW_HOLD + SLOW_EASE {
        return 1.0;
    }
    let t = ((since - SLOW_HOLD) / SLOW_EASE).clamp(0.0, 1.0);
    SLOW_SPEED + (1.0 - SLOW_SPEED) * t * t * (3.0 - 2.0 * t)
}

/// What [`impact`] remembers between frames.
#[derive(Default)]
pub(super) struct ImpactState {
    trauma: f32,
    prev_hp: Option<f32>,
    /// Monsters mid wind-up last frame.
    windups: Vec<Entity>,
    /// Elite leaders and called bosses alive last frame.
    leaders: Vec<Entity>,
    slain: bool,
    /// Real seconds into the kill moment.
    slow: Option<f32>,
}

/// Adds trauma for the frame's big events, shakes the placed camera, and runs the kill moment.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn impact(
    time: Res<Time<Real>>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    mut virt: ResMut<Time<Virtual>>,
    foes: Query<(Entity, &Transform, &Enemy), Without<WorldCamera>>,
    hero: Query<&Transform, (With<Hero>, Without<WorldCamera>)>,
    mut cams: Query<&mut Transform, With<WorldCamera>>,
    mut st: Local<ImpactState>,
    opts: Res<super::options::Options>,
) {
    let dt = time.delta_secs().min(0.1);
    // The kill moment runs on real time, so a screen opened during it cannot leave the game slow.
    if let Some(since) = st.slow.as_mut() {
        *since += dt;
        let speed = kill_moment_speed(*since);
        virt.set_relative_speed(speed);
        if speed >= 1.0 {
            st.slow = None;
        }
    }
    let playing = *phase.get() == Phase::Playing && matches!(run.area, AreaMode::Road { .. });
    let max_hp = run.stats().max_hp.max(1.0);
    let mut add = 0.0;
    if let Some(prev) = st.prev_hp {
        if playing && prev > run.hp {
            add += hit_trauma((prev - run.hp) / max_hp);
        }
    }
    st.prev_hp = Some(run.hp);
    let at = hero.single().ok().map(|t| t.translation);
    let (mut windups, mut leaders) = (Vec::new(), Vec::new());
    for (e, tf, en) in &foes {
        if en.boss && !en.area_boss {
            if !en.dead {
                leaders.push(e);
            } else if st.leaders.contains(&e) {
                add += LEADER_TRAUMA;
            }
        }
        if en.dead {
            continue;
        }
        if en.windup_t > 0.0 {
            windups.push(e);
        } else if st.windups.contains(&e) {
            if let Some(at) = at {
                add += slam_trauma(flat(tf.translation - at).length());
            }
        }
    }
    st.windups = windups;
    st.leaders = leaders;
    if run.road_boss_slain && !st.slain && playing {
        add += ROAD_BOSS_TRAUMA;
        st.slow = Some(0.0);
        virt.set_relative_speed(SLOW_SPEED);
    }
    st.slain = run.road_boss_slain;
    if !playing {
        st.trauma = 0.0;
        return;
    }
    st.trauma = ((st.trauma + add).min(1.0) - TRAUMA_DRAIN * dt).max(0.0);
    if st.trauma <= 0.0 {
        return;
    }
    // Local mod (VISION 13.12): the player's shake option (Full, Low, Off).
    let k = opts.shake_scale();
    if k <= 0.0 {
        return;
    }
    let (side, up, roll) = shake(st.trauma, time.elapsed_secs());
    let (side, up, roll) = (side * k, up * k, roll * k);
    for mut cam in &mut cams {
        let (right, upward) = (cam.right(), cam.up());
        cam.translation += right * side + upward * up;
        cam.rotate_local_z(roll);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn impact_scales_with_the_event_and_settles() {
        assert_eq!(hit_trauma(0.08), 0.0, "a scratch does not shake");
        assert!((hit_trauma(HEAVY_HIT) - 0.30).abs() < 1e-5);
        assert!((hit_trauma(0.40) - 0.70).abs() < 1e-5);
        assert!((hit_trauma(0.90) - 0.70).abs() < 1e-5);
        assert!((slam_trauma(0.0) - 0.55).abs() < 1e-5);
        assert!((slam_trauma(SLAM_REACH) - 0.25).abs() < 1e-5);
        assert_eq!(slam_trauma(SLAM_REACH + 1.0), 0.0);
        assert_eq!(shake(0.0, 3.3), (0.0, 0.0, 0.0));
        for i in 0..200 {
            let (x, y, r) = shake(1.0, i as f32 * 0.013);
            assert!(x.abs() <= SHAKE_SIDE + 1e-5 && y.abs() <= SHAKE_UP + 1e-5);
            assert!(r.abs() <= SHAKE_ROLL_DEG.to_radians() + 1e-5);
        }
        // Small trauma barely moves the camera: the shake is trauma squared.
        let (x, _, _) = shake(0.3, 0.05);
        assert!(x.abs() <= 0.09 * SHAKE_SIDE + 1e-5);
    }

    #[test]
    fn the_kill_moment_holds_then_eases_back_to_full_speed() {
        assert_eq!(kill_moment_speed(0.0), SLOW_SPEED);
        assert_eq!(kill_moment_speed(SLOW_HOLD * 0.9), SLOW_SPEED);
        let mut last = SLOW_SPEED;
        for i in 0..100 {
            let v = kill_moment_speed(SLOW_HOLD + i as f32 * 0.01);
            assert!(v >= last - 1e-6);
            last = v;
        }
        assert_eq!(kill_moment_speed(SLOW_HOLD + SLOW_EASE), 1.0);
    }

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
