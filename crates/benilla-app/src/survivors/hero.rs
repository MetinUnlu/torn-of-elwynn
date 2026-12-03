//! The hero: its body, WASD movement over the terrain, the top-down camera, and its health.

use std::time::Duration;

use avian3d::prelude::Collider;
use benilla_world::collision::WorldCollision;
use benilla_world::view::WorldCamera;
use benilla_world::world_point::WorldPoint;
use bevy::input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel};
use bevy::prelude::*;

use super::data::{self, ClassDef};
use super::units::{self, flat, wow_to_bevy, yaw_toward, Marks, PlayerSpec};
use super::{AreaMode, Phase, Run, Selection};
use crate::creature_anim::{move_flags, MovementState};
use crate::net::{FieldChanged, Guid, ObjectStore};

#[derive(Component)]
pub(super) struct Hero {
    /// Vertical velocity in yards/second while airborne; 0 on the ground.
    pub(super) vy: f32,
    /// Local mod: true while jumping or falling through the world collision controller.
    pub(super) airborne: bool,
    /// Local mod: certified steep contact carried from `mover::grounded_step`.
    pub(super) steep_support: bool,
    /// Local mod: stalled falling frames (wedge rest guard in tight trunk/rock funnels).
    pub(super) wedge_still: u8,
    /// Local mod: authoritative feet position from last frame. `net::motion::ground_clamp_creatures`
    /// runs in `WorldStage::Net` and rewrites `Transform.translation.y`, so keeping our own Y lets
    /// jump arcs and WMO porches survive untouched while external XZ teleports (Blink/Charge) still
    /// take effect.
    pub(super) last_pos: Option<Vec3>,
}

/// The body radius enemies stop at.
pub(super) const HERO_RADIUS: f32 = 0.7;

/// Local mod: hero world-collision capsule radius (yd), slim enough for Goldshire doors and fence
/// gaps while keeping shoulders out of tree trunks, rocks, and walls.
pub(super) const HERO_COLLISION_RADIUS: f32 = 0.45;

/// Local mod: walkable slope threshold (`cos 50°`), matching `player/state.rs`'s `GROUND_COS`.
pub(super) const WALKABLE_COS: f32 = 0.642_788;

/// Local mod: cached collision capsule for the hero (total height matches `player::CAPSULE_HEIGHT`
/// so `player::mover::grounded_step`'s feet offsets align exactly).
#[derive(Resource)]
pub(super) struct HeroCapsule(pub(super) Collider);

impl Default for HeroCapsule {
    fn default() -> Self {
        let r = (HERO_COLLISION_RADIUS * HERO_SCALE).min(crate::player::CAPSULE_HEIGHT * 0.45);
        let seg = (crate::player::CAPSULE_HEIGHT - 2.0 * r).max(0.05);
        Self(Collider::capsule(r, seg))
    }
}

/// The hero's size; the local mod's giant test was 10.0.
const HERO_SCALE: f32 = 1.0;

/// The hop's initial upward speed and the gravity that brings it back down — the reference
/// `CMovement` jump seed and gravity (`player/state.rs`'s `JUMP_SPEED` / `GRAVITY`).
const JUMP_SPEED: f32 = 7.955_547;
/// Camera collision return rate (per second) when an obstructing wall clears.
const CAM_RETURN_RATE: f32 = 6.0;

/// Radians of orbit per raw mouse unit while right-dragging.
const ORBIT_RATE: f32 = 0.008;
/// Elevation clamp (radians): ~10°..~83° above the horizon, so the camera never dives underground.
const PITCH_MIN: f32 = 0.18;
const PITCH_MAX: f32 = 1.45;
/// The locked view's tilt.
const FIXED_PITCH: f32 = 61.0 * std::f32::consts::PI / 180.0;
/// Wheel zoom range, yards from the hero's shoulders.
const ZOOM_MIN: f32 = 1.5;
const ZOOM_MAX: f32 = 70.0;

/// Whether the camera is locked; `C` toggles it.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum CamMode {
    /// Locked top-down (58°), laptop-friendly — the original feel.
    Fixed,
    /// Unlocked: a mouse drag swings and tilts it around the hero. The local mod's default.
    #[default]
    Orbit,
}

#[derive(Resource)]
pub(super) struct CamRig {
    pub dist: f32,
    /// Local mod: effective boom length after world camera collision pull-in.
    pub collision_dist: f32,
    pub orbit: f32,
    /// Orbit azimuth (radians) around the hero; right-drag swings it during play.
    pub yaw: f32,
    /// Elevation above the horizon (radians), clamped so the camera never dives underground.
    pub pitch: f32,
    pub mode: CamMode,
    /// Local mod (VISION 13.12): the angle `C` locks back to (the Options camera preset's).
    pub base_pitch: f32,
}

impl Default for CamRig {
    fn default() -> Self {
        Self {
            dist: 30.0,
            collision_dist: 30.0,
            orbit: 0.6,
            yaw: 0.0,
            pitch: FIXED_PITCH,
            mode: CamMode::Orbit,
            base_pitch: FIXED_PITCH,
        }
    }
}

/// Local mod: solid walkable surface height (WMO floor, porch, rock, or terrain) near `ref_y`,
/// falling back to ADT terrain height when colliders have not attached yet.
pub(super) fn surface_height_near(
    collision: &WorldCollision,
    world: &WorldPoint,
    pos: Vec3,
    ref_y: f32,
) -> f32 {
    let origin = Vec3::new(pos.x, ref_y + 1.5, pos.z);
    if let Some(hit) = collision.ray_body(origin, Dir3::NEG_Y, 4.5) {
        if hit.normal.y >= WALKABLE_COS {
            return origin.y - hit.distance;
        }
    }
    world.terrain_height_under(pos).unwrap_or(ref_y)
}

/// Where a battleground's runs start.
pub(super) fn arena(map: &data::MapDef) -> Vec3 {
    wow_to_bevy(map.center)
}

/// The world is the battleground being stood in ([`Selection::stage`]): entering one on another
/// continent worldports, which raises the loading screen until the new ground is in.
pub(super) fn follow_map(
    selection: Res<Selection>,
    current: Option<ResMut<benilla_world::world_map::CurrentMap>>,
) {
    let Some(mut current) = current else {
        return;
    };
    let want = selection.stage_def().map;
    if current.0 != want {
        current.0 = want;
    }
}

/// Local mod: spawn the hero as an `EntityKind::Player` wearing their class outfit and live
/// equipped gear so changing chest, gloves, boots, helm or weapons shows immediately on the body.
pub(super) fn spawn_hero(
    commands: &mut Commands,
    class: &'static ClassDef,
    _display: u32,
    race: u8,
    sex: u8,
    serial: u64,
    pos: Vec3,
) -> Entity {
    let bytes0 = u32::from(race)
        | u32::from(class.id) << 8
        | u32::from(sex) << 16
        | u32::from(class.power) << 24;
    let body_display = super::wardrobe::player_body_display(race, sex);
    let visible = super::wardrobe::visible_item_pairs(class.id, &Default::default());
    // Default facial features (skin=1, face=1, hair_style=2, hair_color=2).
    let player_bytes = 1 | (1 << 8) | (2 << 16) | (2 << 24);
    let e = units::spawn_player(
        commands,
        &PlayerSpec {
            serial,
            display: body_display,
            scale: HERO_SCALE,
            level: 60,
            faction: units::FACTION_FRIENDLY,
            bytes0,
            player_bytes,
            player_bytes2: 0,
            sheath: 0,
            npc_flags: 0,
            unit_flags: 0,
            visible_items: &visible,
            run_entity: true,
        },
        pos,
        0.0,
    );
    commands.entity(e).insert((
        Hero {
            vy: 0.0,
            airborne: false,
            steep_support: false,
            wedge_still: 0,
            last_pos: None,
        },
        Marks::buffs(),
    ));
    e
}

/// Midday over the battleground, whatever the clock says.
pub(super) const MINUTE_OF_DAY: u32 = 780;

pub(super) fn daylight(debug: Option<ResMut<benilla_world::dev_state::DebugState>>) {
    let Some(mut debug) = debug else { return };
    if debug.lighting.follow_server_time || debug.lighting.manual_minute != MINUTE_OF_DAY {
        debug.lighting.follow_server_time = false;
        debug.lighting.manual_minute = MINUTE_OF_DAY;
    }
}

/// The ground under the mouse cursor, `None` with the cursor off the window. The locked camera's
/// hero faces it, and the aimed mobility spells (Blink, Charge) go toward it.
#[derive(Resource, Default)]
pub(super) struct AimPoint(pub(super) Option<Vec3>);

/// Cast the cursor onto the terrain: the camera ray meets the plane at the hero's height, then the
/// terrain height there, a few times over, which settles on hills within a frame.
pub(super) fn aim_cursor(
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    cams: Query<(&Camera, &Transform), With<WorldCamera>>,
    hero: Query<&Transform, (With<Hero>, Without<WorldCamera>)>,
    world: WorldPoint,
    mut aim: ResMut<AimPoint>,
) {
    let point = (|| {
        let cursor = windows.single().ok()?.cursor_position()?;
        let (cam, tf) = cams.single().ok()?;
        let ray = cam
            .viewport_to_world(&GlobalTransform::from(*tf), cursor)
            .ok()?;
        let mut y = hero.single().ok()?.translation.y;
        let mut at = None;
        for _ in 0..4 {
            if ray.direction.y.abs() < 1e-4 {
                break;
            }
            let t = (y - ray.origin.y) / ray.direction.y;
            if t <= 0.0 {
                break;
            }
            let p = ray.origin + *ray.direction * t;
            at = Some(p);
            match world.terrain_height_under(p) {
                Some(h) if (h - y).abs() > 0.05 => y = h,
                _ => break,
            }
        }
        at
    })();
    if aim.0 != point {
        aim.0 = point;
    }
}

/// Local mod: advance the hero one frame against world collision (`slide_mover` via
/// `player::mover::grounded_step` / `airborne_step`), keeping a terrain-height safety floor so an
/// unloaded tile edge can never swallow the hero.
#[allow(clippy::too_many_arguments)]
fn step_hero_collision(
    collision: &WorldCollision,
    capsule: &Collider,
    mut pos: Vec3,
    horiz_vel: Vec3,
    dt: f32,
    want_jump: bool,
    terrain_y: impl Fn(Vec3) -> Option<f32>,
    hm: &mut Hero,
) -> Vec3 {
    let half_h = Vec3::Y * (crate::player::CAPSULE_HEIGHT * 0.5);
    let dt_dur = Duration::from_secs_f32(dt);
    let mut jumped = false;
    if !hm.airborne && want_jump {
        hm.vy = JUMP_SPEED;
        hm.airborne = true;
        hm.steep_support = false;
        hm.wedge_still = 0;
        jumped = true;
    }
    if !hm.airborne {
        let g = crate::player::mover::grounded_step(
            collision,
            capsule,
            pos + half_h,
            horiz_vel,
            dt_dur,
            crate::player::mover::Support {
                rise: crate::player::STEP_UP_HEIGHT,
                offset: 0.0,
                water: None,
                steep: hm.steep_support,
            },
        );
        if let Some(drop) = g.unsupported {
            pos = g.center - Vec3::Y * drop - half_h;
            hm.steep_support = false;
            if let Some(th) = terrain_y(pos).filter(|&th| pos.y <= th + 0.1) {
                pos.y = th;
            } else {
                hm.airborne = true;
                hm.vy = 0.0;
            }
        } else {
            pos = g.center - half_h;
            hm.steep_support = g.steep_support;
        }
    } else {
        let (end_vy, mean_vy) =
            crate::player::mover::fall_step(hm.vy, dt, crate::player::TERMINAL_VELOCITY);
        hm.vy = end_vy;
        let vel = horiz_vel + Vec3::Y * mean_vy;
        let pre_center = pos + half_h;
        let mut next_center =
            crate::player::mover::airborne_step(collision, capsule, pre_center, vel, dt_dur);
        let mut landed = false;
        if !jumped && hm.vy <= 0.0 {
            if let Some(hit) = collision.cast_body(capsule, next_center, Vec3::NEG_Y * 0.08, 0.02) {
                if hit.normal1.y >= WALKABLE_COS {
                    next_center.y -= hit.distance;
                    landed = true;
                }
            }
            if !landed && hm.vy < -1.0 && (pre_center.y - next_center.y) < -hm.vy * dt * 0.15 {
                hm.wedge_still = hm.wedge_still.saturating_add(1);
                if hm.wedge_still >= 3 {
                    landed = true;
                }
            } else {
                hm.wedge_still = 0;
            }
        }
        pos = next_center - half_h;
        if !jumped && hm.vy <= 0.0 {
            if let Some(th) = terrain_y(pos) {
                if pos.y <= th {
                    pos.y = th;
                    landed = true;
                }
            }
        }
        if landed {
            hm.airborne = false;
            hm.vy = 0.0;
            hm.wedge_still = 0;
            hm.steep_support = false;
        }
    }
    pos
}

/// WASD over the world with full collision within Town or the linear road's corridor, and the
/// streaming focus on the hero.
#[allow(clippy::too_many_arguments)]
pub(super) fn drive_hero(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    selection: Res<Selection>,
    layouts: Res<super::layout::ZoneLayouts>,
    rig: Res<CamRig>,
    aim: Res<AimPoint>,
    world: WorldPoint,
    collision: WorldCollision,
    capsule: Res<HeroCapsule>,
    loading: Res<crate::loading_screen::LoadingScreen>,
    auto: Option<Res<super::auto::Auto>>,
    mut player: ResMut<crate::player::Player>,
    mut hero: Query<(&mut Transform, &mut MovementState, &mut Hero)>,
    mut last_stage: Local<Option<usize>>,
) {
    let stage = selection.stage.min(data::MAPS.len() - 1);
    let town_home = super::town::town_pos(stage, &layouts);
    let focus = match hero.single_mut() {
        Ok((mut tf, mut mv, mut hm)) => {
            let dt = time.delta_secs().min(0.1);
            let playing = *phase.get() == Phase::Playing && run.dead_t.is_none();
            let mut dir = Vec3::ZERO;
            if let Some(auto) = auto.as_deref().filter(|_| playing) {
                dir = super::auto::steer(auto);
            } else if playing {
                if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
                    dir.z -= 1.0;
                }
                if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
                    dir.z += 1.0;
                }
                if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
                    dir.x -= 1.0;
                }
                if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
                    dir.x += 1.0;
                }
                // In orbit mode WASD is camera-relative; in fixed mode it stays world-relative.
                if rig.mode == CamMode::Orbit {
                    let (sy, cy) = rig.yaw.sin_cos();
                    dir = Vec3::new(dir.x * cy + dir.z * sy, 0.0, dir.z * cy - dir.x * sy);
                }
            }
            let mut pos = tf.translation;
            // Local mod: keep our authoritative Y across `ground_clamp_creatures` unless something
            // (e.g. Blink/Charge/Portal/Town recall) teleported the hero horizontally.
            if let Some(last) = hm.last_pos {
                if flat(pos - last).length() < 0.05 {
                    pos.y = last.y;
                } else {
                    hm.airborne = false;
                    hm.vy = 0.0;
                    hm.steep_support = false;
                    hm.wedge_still = 0;
                }
            }
            // Locked, the hero faces the cursor and WASD moves him under it, so he backpedals and
            // strafes as a player does; unlocked (or driven), he faces where he runs.
            let face = (rig.mode == CamMode::Fixed && auto.is_none() && playing)
                .then(|| aim.0.map(|a| flat(a - pos)))
                .flatten()
                .filter(|d| d.length() > 0.5)
                .map(|d| d.normalize());
            if let Some(look) = face {
                let target = Quat::from_rotation_y(yaw_toward(look));
                tf.rotation = tf.rotation.slerp(target, (dt * 20.0).min(1.0));
            }
            let mut horiz_vel = Vec3::ZERO;
            if dir != Vec3::ZERO && dt > 0.0 {
                let dir = dir.normalize();
                let speed = run.stats().speed * run.haste_mult();
                horiz_vel = dir * speed;
                mv.speed = speed;
                mv.flags = match face {
                    Some(look) => gait(look, dir),
                    None => {
                        let target = Quat::from_rotation_y(yaw_toward(dir));
                        tf.rotation = tf.rotation.slerp(target, (dt * 20.0).min(1.0));
                        move_flags::FORWARD
                    }
                };
            } else if mv.speed != 0.0 || mv.flags != 0 {
                mv.speed = 0.0;
                mv.flags = 0;
            }
            let _map = selection.stage_def();
            let mut teleported = false;
            // Local mod (VISION 8.18): a load lands in town (Goldshire), at a map's road start,
            // or on a pending return spot.
            let entry = if matches!(run.area, AreaMode::Town) {
                town_home
            } else {
                run.pending_return
                    .unwrap_or_else(|| super::town::road_start_pos(stage, &layouts))
            };
            if *last_stage != Some(stage) || flat(pos - entry).length() > 3500.0 {
                // Just entered another world stage.
                *last_stage = Some(stage);
                pos = entry;
                pos.y = world.terrain_height_under(pos).unwrap_or(pos.y);
                hm.airborne = false;
                hm.vy = 0.0;
                hm.steep_support = false;
                hm.wedge_still = 0;
                teleported = true;
            }
            let terrain_ready = world.terrain_height_under(pos).is_some();
            let colliders_ready = !loading.covering()
                && !teleported
                && terrain_ready
                && (hm.airborne
                    || collision
                        .ray_body(pos + Vec3::Y * 2.0, Dir3::NEG_Y, 8.0)
                        .is_some());
            if playing && dt > 0.0 && colliders_ready {
                // Local mod: move against trees, fences, rocks, houses and custom props.
                pos = step_hero_collision(
                    &collision,
                    &capsule.0,
                    pos,
                    horiz_vel,
                    dt,
                    keys.just_pressed(KeyCode::Space),
                    |p| world.terrain_height_under(p),
                    &mut hm,
                );
            } else {
                if playing && dt > 0.0 && terrain_ready {
                    pos += horiz_vel * dt;
                }
                pos.y = surface_height_near(&collision, &world, pos, pos.y);
                hm.airborne = false;
                hm.vy = 0.0;
                hm.steep_support = false;
                hm.wedge_still = 0;
            }
            // Local mod: keep Town heroes inside the Town Sanctuary and Road heroes within the road
            // corridor (or zone leash).
            match run.area {
                AreaMode::Town => {
                    let off = flat(pos - town_home);
                    if off.length() > super::town::TOWN_LEASH {
                        let held = town_home + off.normalize() * super::town::TOWN_LEASH;
                        pos.x = held.x;
                        pos.z = held.z;
                        if !hm.airborne {
                            pos.y = surface_height_near(&collision, &world, pos, pos.y);
                        }
                    }
                }
                AreaMode::Road { .. } => {
                    let nearest = super::town::nearest_point_on_road(stage, &layouts, pos);
                    let off = flat(pos - nearest);
                    if off.length() > super::town::ROAD_HALF_WIDTH {
                        let held = nearest + off.normalize() * super::town::ROAD_HALF_WIDTH;
                        pos.x = held.x;
                        pos.z = held.z;
                        if !hm.airborne {
                            pos.y = surface_height_near(&collision, &world, pos, pos.y);
                        }
                    }
                }
            }
            // Feed the animation driver: `vertical_speed`'s sign and the `FALLING` flag are what
            // select the Jump (37/38) / Fall (40) animation (`creature_anim::select`).
            mv.vertical_speed = hm.vy;
            if hm.airborne {
                mv.flags |= move_flags::FALLING;
            }
            hm.last_pos = Some(pos);
            if tf.translation != pos {
                tf.translation = pos;
            }
            pos
        }
        Err(_) => {
            let mut p = town_home;
            if let Some(h) = world.terrain_height_under(p) {
                p.y = h;
            }
            p
        }
    };
    // The terrain streams and the loading screen waits on the ground under this.
    player.active = true;
    player.detached = false;
    player.settling = false;
    player.world_stale = false;
    player.pos = focus;
}

/// Let go of the mouse buttons when the page loses focus or the pointer leaves it. A release that
/// lands elsewhere (alt-tab mid-drag, a browser or OS popup) never reaches the game, so the button
/// would read as held and the unlocked camera would swing with every move until both buttons were
/// clicked again. Survivors only: the engine's mouse-look keeps its buttons across a deactivate,
/// as 1.12.1 does.
pub(super) fn drop_stray_buttons(
    mut focus: MessageReader<bevy::window::WindowFocused>,
    mut left: MessageReader<bevy::window::CursorLeft>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
) {
    let lost = focus.read().any(|f| !f.focused);
    if lost | (left.read().count() > 0) {
        mouse.release_all();
    }
}

/// Local mod: the closest a wall or trunk may pull the camera, and the closest a leafy canopy may.
const CAM_MIN_SOLID: f32 = 4.5;
const CAM_MIN_CANOPY: f32 = 9.0;

/// Local mod: sweep the camera boom against walls, roofs, terrain, rocks, trunks, and leafy
/// tree canopies; snap in on obstruction and ease smoothly back out once clear.
fn resolve_camera_arm(
    collision: &WorldCollision,
    canopies: Option<&benilla_world::terrain_stream::CanopyOccluders>,
    look: Vec3,
    arm_dir: Vec3,
    desired_dist: f32,
    current_dist: f32,
    dt: f32,
) -> f32 {
    // Local mod: floors, so a dense jungle or a bush never collapses the view into the hero's
    // head (a top-down ARPG reads better seeing through leaves than hugging the hero).
    let mut open = collision
        .cast_camera(look, arm_dir * desired_dist, false)
        .map_or(desired_dist, |d| d.max(CAM_MIN_SOLID.min(desired_dist)));
    if let Some(hit) = canopies.and_then(|c| c.ray_hit(look, arm_dir, open)) {
        open = open.min((hit - 0.5).max(CAM_MIN_CANOPY.min(desired_dist)));
    }
    let clamped = current_dist.min(desired_dist);
    if open < clamped {
        open
    } else {
        let t = 1.0 - (-CAM_RETURN_RATE * dt).exp();
        clamped + (open - clamped) * t
    }
}

/// A slow orbit at the menu; in play, free orbit (or locked on `C`), pulled in before walls.
#[allow(clippy::too_many_arguments)]
pub(super) fn place_camera(
    time: Res<Time<Real>>,
    phase: Res<State<Phase>>,
    mut rig: ResMut<CamRig>,
    mut wheel: MessageReader<MouseWheel>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    keys: Res<ButtonInput<KeyCode>>,
    player: Res<crate::player::Player>,
    world: WorldPoint,
    collision: WorldCollision,
    canopies: Option<Res<benilla_world::terrain_stream::CanopyOccluders>>,
    hero: Query<&Transform, (With<Hero>, Without<WorldCamera>)>,
    mut cams: Query<&mut Transform, With<WorldCamera>>,
) {
    // `C` unlocks the camera to swing and tilt; locking it again snaps back to the top-down view,
    // so world-relative WASD lines up with the screen again.
    if keys.just_pressed(KeyCode::KeyC) {
        rig.mode = match rig.mode {
            CamMode::Fixed => CamMode::Orbit,
            CamMode::Orbit => {
                rig.yaw = 0.0;
                rig.pitch = rig.base_pitch;
                CamMode::Fixed
            }
        };
    }
    // With no hero yet, the focus `drive_hero` grounded.
    let focus = hero.single().map_or(player.pos, |t| t.translation);
    let dt = time.delta_secs().min(0.1);
    // Multiplicative, so a notch moves as far by eye close in as far out; all the way down to an
    // over-the-shoulder view.
    // Local mod: the wheel belongs to the tree or the map while they are open.
    let wheel_free = !matches!(phase.get(), Phase::SkillTree | Phase::WorldMap);
    for w in wheel.read().filter(|_| wheel_free) {
        let notches = match w.unit {
            MouseScrollUnit::Line => w.y,
            MouseScrollUnit::Pixel => w.y * 0.02,
        };
        rig.dist = (rig.dist * (1.0 - 0.12 * notches).clamp(0.5, 1.5)).clamp(ZOOM_MIN, ZOOM_MAX);
        rig.collision_dist = rig.collision_dist.min(rig.dist);
    }
    let (eye, look) = if *phase.get() == Phase::Menu {
        rig.orbit += dt * 0.2;
        let d = 7.0;
        let look = focus + Vec3::Y * 1.1;
        let desired = Vec3::new(rig.orbit.sin() * d, 1.3, rig.orbit.cos() * d);
        let eye = match collision.cast_camera(look, desired, false) {
            Some(hit_d) => look + desired.normalize() * hit_d.max(1.5),
            None => look + desired,
        };
        (eye, look)
    } else {
        // Unlocked, the right mouse button drags the camera around the hero (local mod: a left
        // click now selects targets, VISION 8.1).
        // Only while playing: a click on the pause or character screen must not swing it.
        if rig.mode == CamMode::Orbit
            && *phase.get() == Phase::Playing
            && mouse.pressed(MouseButton::Right)
        {
            rig.yaw -= motion.delta.x * ORBIT_RATE;
            rig.pitch = (rig.pitch + motion.delta.y * ORBIT_RATE).clamp(PITCH_MIN, PITCH_MAX);
        }
        let (sy, cy) = rig.yaw.sin_cos();
        let (sp, cp) = rig.pitch.sin_cos();
        let look = focus + Vec3::Y * 1.4;
        let arm_dir = Vec3::new(cp * sy, sp, cp * cy);
        // Local mod: pull camera in before walls, roofs, terrain, rocks, trunks and canopies.
        rig.collision_dist = resolve_camera_arm(
            &collision,
            canopies.as_deref(),
            look,
            arm_dir,
            rig.dist,
            rig.collision_dist,
            dt,
        );
        let mut eye = look + arm_dir * rig.collision_dist;
        // Backstop: never under the ground before terrain colliders finish attaching.
        if let Some(h) = world.terrain_height_under(eye) {
            eye.y = eye.y.max(h + 0.6);
        }
        (eye, look)
    };
    let placed = Transform::from_translation(eye).looking_at(look, Vec3::Y);
    for mut cam in &mut cams {
        *cam = placed;
    }
}

/// Damage the hero takes from one blow, after immunity, armour and the shield; returns what got
/// through.
/// Local mod (VISION 8.24): [`hurt_hero`] that remembers who struck and how, for the death recap.
pub(super) fn hurt_hero_by(run: &mut Run, raw: f32, who: &'static str, how: &'static str) -> f32 {
    let taken = hurt_hero(run, raw);
    if taken > 0.0 {
        run.last_hit = Some((who, how, taken));
    }
    taken
}

/// Local mod (VISION 8.24): the death screen's line about the killing blow.
pub(super) fn death_recap(run: &Run) -> Option<String> {
    let (who, how, dmg) = run.last_hit?;
    let tip = match how {
        "slam" => "Step out of the circle while a boss winds up.",
        "charge" => "Sidestep while the boss lowers its head.",
        "fire" => "Keep moving when the fire starts falling.",
        "bomb" => "Step out of the marked circles before the explosives burst.",
        "burrow" => "When the boss burrows, move: it bursts up where you stood.",
        "venom" => "A Healing Potion (Shift+1) cleanses Venom.",
        "explosion" => "Volatile champions burst a moment after they die: step away.",
        _ => "Kite, drink a potion (Shift+1), or recall with T.",
    };
    Some(format!("Killed by {who}'s {how} ({dmg:.0} damage). {tip}"))
}

pub(super) fn hurt_hero(run: &mut Run, raw: f32) -> f32 {
    if run.god_mode || run.immune_t > 0.0 || run.dead_t.is_some() {
        return 0.0;
    }
    let st = run.stats();
    // Local mod: dodge banks a share of every hit; each whole point banked dodges one hit.
    if st.dodge > 0.0 {
        run.dodge_acc += st.dodge.min(0.6);
        if run.dodge_acc >= 1.0 {
            run.dodge_acc -= 1.0;
            return 0.0;
        }
    }
    let mut dmg = (raw - st.armor).max(1.0) * (1.0 - st.fortify.clamp(0.0, 0.6));
    if run.shield_t > 0.0 && run.shield > 0.0 {
        let absorbed = dmg.min(run.shield);
        run.shield -= absorbed;
        dmg -= absorbed;
    }
    run.hp -= dmg;
    // Local mod (VISION 8.2): a hit worth 5% of max life fires "Cast when Damage Taken".
    if dmg >= st.max_hp * 0.05 {
        run.trigger_events |= super::gems::Trigger::Hurt.bit();
    }
    dmg
}

/// The clock, regeneration, the timed buffs and their visuals, and death.
pub(super) fn hero_vitals(
    time: Res<Time>,
    mut run: ResMut<Run>,
    mut next: ResMut<NextState<Phase>>,
    mut hero: Query<(Entity, &Guid, &mut ObjectStore, &mut Marks), With<Hero>>,
    mut fields: MessageWriter<FieldChanged>,
) {
    let dt = time.delta_secs();
    let stats = run.stats();
    let Ok((entity, guid, mut store, mut marks)) = hero.single_mut() else {
        return;
    };
    if let Some(t) = run.dead_t.as_mut() {
        *t += dt;
        if *t > 2.5 {
            next.set(Phase::GameOver);
        }
        return;
    }
    let in_town = matches!(run.area, AreaMode::Town);
    if !in_town {
        run.elapsed += dt;
    }
    let r = &mut *run;
    for t in [&mut r.shield_t, &mut r.immune_t, &mut r.thorns_t] {
        *t = (*t - dt).max(0.0);
    }
    let mut heal = if in_town {
        stats.max_hp
    } else {
        stats.regen * dt
    };
    if run.heal_t > 0.0 {
        heal += run.heal_rate * dt.min(run.heal_t);
        run.heal_t = (run.heal_t - dt).max(0.0);
    }
    run.hp = (run.hp + heal).min(stats.max_hp);

    // The buffs show as their own state kits: the shield bubble, the immunity glow, the orbs.
    let mut shown: Vec<u32> = Vec::new();
    if run.shield_t > 0.0 && run.shield > 0.0 {
        shown.push(17);
    }
    if run.immune_t > 0.0 {
        shown.push(642);
    }
    if run.thorns_t > 0.0 {
        shown.push(run.thorns_spell);
    }
    if run.heal_t > 0.0 {
        shown.push(774);
    }
    for owned in &run.abilities {
        if owned.def.key == "lightning_shield" {
            shown.push(owned.def.spell);
        }
    }
    if run.passives.iter().any(|(p, _)| p.key == "renew") {
        shown.push(139);
    }
    marks.set(&shown);
    marks.flush(entity, guid.0, &mut store, &mut fields);

    if run.hp <= 0.0 {
        run.hp = 0.0;
        run.dead_t = Some(0.0);
        super::objectives::fail_on(&mut run, super::objectives::UNTOUCHABLE);
        units::kill_unit(&mut store);
        marks.clear();
        marks.flush(entity, guid.0, &mut store, &mut fields);
    }
}

/// The ground-plane distance from the hero, the measure every range in the mode uses.
/// The movement flags for running `dir` while facing `look`: forward, backpedal or strafe, by
/// which quarter the run falls in, so the walk, backpedal and strafe animations play.
fn gait(look: Vec3, dir: Vec3) -> u32 {
    let ahead = look.dot(dir);
    // Positive when `dir` is to the hero's left: WoW faces −Z with +X on the right.
    let left = look.cross(dir).y;
    let quarter = std::f32::consts::FRAC_1_SQRT_2;
    if ahead >= quarter {
        move_flags::FORWARD
    } else if ahead <= -quarter {
        move_flags::BACKWARD
    } else if left > 0.0 {
        move_flags::STRAFE_LEFT
    } else {
        move_flags::STRAFE_RIGHT
    }
}

pub(super) fn reach(hero: Vec3, other: Vec3) -> f32 {
    flat(other - hero).length()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::window::{CursorLeft, WindowFocused};

    fn held_left() -> World {
        let mut world = World::new();
        world.init_resource::<Messages<WindowFocused>>();
        world.init_resource::<Messages<CursorLeft>>();
        let mut mouse = ButtonInput::<MouseButton>::default();
        mouse.press(MouseButton::Left);
        world.insert_resource(mouse);
        world
    }

    fn left_held(world: &World) -> bool {
        world.resource::<ButtonInput<MouseButton>>().pressed(MouseButton::Left)
    }

    #[test]
    fn a_held_button_is_dropped_when_the_page_loses_focus() {
        let mut world = held_left();
        world.run_system_once(drop_stray_buttons).unwrap();
        assert!(left_held(&world), "nothing happened: the drag goes on");
        world.write_message(WindowFocused { window: Entity::PLACEHOLDER, focused: true });
        world.run_system_once(drop_stray_buttons).unwrap();
        assert!(left_held(&world), "gaining focus is no release");
        world.write_message(WindowFocused { window: Entity::PLACEHOLDER, focused: false });
        world.run_system_once(drop_stray_buttons).unwrap();
        assert!(!left_held(&world));
    }

    #[test]
    fn a_held_button_is_dropped_when_the_pointer_leaves_the_page() {
        let mut world = held_left();
        world.write_message(CursorLeft { window: Entity::PLACEHOLDER });
        world.run_system_once(drop_stray_buttons).unwrap();
        assert!(!left_held(&world));
    }

    fn collision_world(meshes: Vec<(Vec<Vec3>, Vec<[u32; 3]>)>) -> App {
        use avian3d::prelude::{PhysicsPlugins, RigidBody};
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            bevy::transform::TransformPlugin,
            bevy::asset::AssetPlugin::default(),
            bevy::scene::ScenePlugin,
            PhysicsPlugins::new(bevy::app::PostUpdate),
        ));
        app.init_asset::<Mesh>();
        app.init_resource::<benilla_world::collision::MoverTraceExclusions>();
        for (verts, tris) in meshes {
            app.world_mut().spawn((
                RigidBody::Static,
                Collider::trimesh(verts, tris),
                Transform::default(),
            ));
        }
        app.finish();
        app.cleanup();
        app.update();
        app
    }

    fn flat_floor() -> (Vec<Vec3>, Vec<[u32; 3]>) {
        (
            vec![
                Vec3::new(-20.0, 0.0, -20.0),
                Vec3::new(20.0, 0.0, -20.0),
                Vec3::new(20.0, 0.0, 20.0),
                Vec3::new(-20.0, 0.0, 20.0),
            ],
            vec![[0, 2, 1], [0, 3, 2]],
        )
    }

    /// A vertical wall at `x = 3.0`, facing `-X` (blocking motion toward `+X`).
    fn wall_at_x3() -> (Vec<Vec3>, Vec<[u32; 3]>) {
        (
            vec![
                Vec3::new(3.0, 0.0, -6.0),
                Vec3::new(3.0, 0.0, 6.0),
                Vec3::new(3.0, 6.0, 6.0),
                Vec3::new(3.0, 6.0, -6.0),
            ],
            vec![[0, 1, 2], [0, 2, 3]],
        )
    }

    #[test]
    fn hero_collision_stops_at_wall_and_slides_along_it() {
        let mut app = collision_world(vec![flat_floor(), wall_at_x3()]);
        let cap = HeroCapsule::default().0;
        let mut hm = Hero {
            vy: 0.0,
            airborne: false,
            steep_support: false,
            wedge_still: 0,
            last_pos: None,
        };
        let mut pos = Vec3::new(1.0, 0.0, 0.0);
        // Walk diagonally into the wall at x = 3 (+X and +Z) for 1 second.
        for _ in 0..30 {
            let cap_c = cap.clone();
            let (next_pos, next_hm) = app
                .world_mut()
                .run_system_once(move |col: WorldCollision| {
                    let mut h = Hero {
                        vy: hm.vy,
                        airborne: hm.airborne,
                        steep_support: hm.steep_support,
                        wedge_still: hm.wedge_still,
                        last_pos: hm.last_pos,
                    };
                    let p = step_hero_collision(
                        &col,
                        &cap_c,
                        pos,
                        Vec3::new(6.0, 0.0, 4.0),
                        1.0 / 30.0,
                        false,
                        |_| Some(0.0),
                        &mut h,
                    );
                    (p, h)
                })
                .unwrap();
            pos = next_pos;
            hm = next_hm;
        }
        assert!(
            pos.x < 3.0 - HERO_COLLISION_RADIUS + 0.05,
            "hero must not cross the wall at x=3, got x={}",
            pos.x
        );
        assert!(
            pos.z > 2.5,
            "hero must slide along the wall along +Z, got z={}",
            pos.z
        );
    }

    #[test]
    fn camera_arm_pulls_in_before_wall_and_eases_out() {
        use benilla_world::terrain_stream::{CanopyOccluders, CanopyVolume};
        let mut app = collision_world(vec![flat_floor(), wall_at_x3()]);
        let look = Vec3::new(0.0, 1.4, 0.0);
        // Aiming +X toward the wall at x = 3 pulls a 20-yd boom in, but never closer than the
        // local mod's floor (`CAM_MIN_SOLID`), so foliage can't collapse the view.
        let pulled = app
            .world_mut()
            .run_system_once(move |col: WorldCollision| {
                resolve_camera_arm(&col, None, look, Vec3::X, 20.0, 20.0, 0.016)
            })
            .unwrap();
        assert!(
            (pulled - CAM_MIN_SOLID).abs() < 0.01,
            "camera must pull in to its floor before the wall at x=3, got {pulled}"
        );
        // Turning away (-X, clear) eases smoothly back out rather than snapping instantly.
        let eased = app
            .world_mut()
            .run_system_once(move |col: WorldCollision| {
                resolve_camera_arm(&col, None, look, Vec3::NEG_X, 20.0, pulled, 0.05)
            })
            .unwrap();
        assert!(
            eased > pulled && eased < 20.0,
            "camera must ease back out smoothly when clear, got {eased} from {pulled}"
        );
        // A leafy canopy overhead pulls the elevated camera beneath the crown.
        let mut canopies = CanopyOccluders::default();
        canopies.0.insert(
            1,
            CanopyVolume {
                center_xz: Vec2::new(0.0, 4.0),
                radius_xz: 5.0,
                min_y: 6.0,
                max_y: 16.0,
            },
        );
        let dir_up = Vec3::new(0.0, 0.8, 0.6).normalize();
        let canopy_pulled = app
            .world_mut()
            .run_system_once(move |col: WorldCollision| {
                resolve_camera_arm(&col, Some(&canopies), look, dir_up, 30.0, 30.0, 0.016)
            })
            .unwrap();
        assert!(
            canopy_pulled < 10.0,
            "camera must pull under overhead canopy, got {canopy_pulled}"
        );
    }
}

#[cfg(test)]
mod recap_tests {
    use super::*;

    #[test]
    fn the_death_screen_names_the_killer() {
        let mut run = Run::default();
        assert!(death_recap(&run).is_none());
        hurt_hero_by(&mut run, 500.0, "Hogger", "slam");
        let line = death_recap(&run).expect("a recap");
        assert!(line.contains("Hogger's slam") && line.contains("Step out"), "{line}");
    }
}
