//! Local mod: player options (VISION.md §13.12). The pause menu gains an Options card: camera
//! distance (Far, Mid, Close), screen shake (Full, Low, Off), first-time tips and loot beams. A
//! click cycles a row; the choice is saved at once to `survivors-options.txt` beside the saves,
//! shared by every class. The defaults are the game's behaviour before options existed.

use bevy::prelude::*;

use super::hero::CamRig;
use super::hud::{self, HudFont};
use super::Phase;

/// Camera presets: name, distance (yards), angle above the horizon (degrees).
pub(super) const CAMERAS: [(&str, f32, f32); 3] = [("Far", 30.0, 61.0), ("Mid", 26.0, 58.0), ("Close", 22.0, 55.0)];
/// Shake presets: name and scale.
const SHAKES: [(&str, f32); 3] = [("Full", 1.0), ("Low", 0.5), ("Off", 0.0)];

#[derive(Resource)]
pub(super) struct Options {
    /// An index into [`CAMERAS`].
    pub camera: u8,
    /// An index into [`SHAKES`].
    pub shake: u8,
    pub tips: bool,
    pub beams: bool,
    loaded: bool,
    /// Bumped on every change, so the card relabels.
    version: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            camera: 0,
            shake: 0,
            tips: true,
            beams: true,
            loaded: false,
            version: 0,
        }
    }
}

/// One row of the card.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum OptKind {
    Camera,
    Shake,
    Tips,
    Beams,
}

const KINDS: [OptKind; 4] = [OptKind::Camera, OptKind::Shake, OptKind::Tips, OptKind::Beams];

fn on_off(b: bool) -> &'static str {
    if b { "On" } else { "Off" }
}

impl Options {
    /// The shake scale the impact system multiplies by.
    pub(super) fn shake_scale(&self) -> f32 {
        SHAKES[usize::from(self.shake).min(SHAKES.len() - 1)].1
    }

    /// The camera preset: distance in yards and angle in radians.
    pub(super) fn camera_view(&self) -> (f32, f32) {
        let (_, d, a) = CAMERAS[usize::from(self.camera).min(CAMERAS.len() - 1)];
        (d, a.to_radians())
    }

    pub(super) fn label(&self, k: OptKind) -> String {
        match k {
            OptKind::Camera => format!("Camera: {}", CAMERAS[usize::from(self.camera).min(2)].0),
            OptKind::Shake => format!("Screen shake: {}", SHAKES[usize::from(self.shake).min(2)].0),
            OptKind::Tips => format!("Tips: {}", on_off(self.tips)),
            OptKind::Beams => format!("Loot beams: {}", on_off(self.beams)),
        }
    }

    /// The next value of `k`.
    pub(super) fn cycle(&mut self, k: OptKind) {
        match k {
            OptKind::Camera => self.camera = (self.camera + 1) % CAMERAS.len() as u8,
            OptKind::Shake => self.shake = (self.shake + 1) % SHAKES.len() as u8,
            OptKind::Tips => self.tips = !self.tips,
            OptKind::Beams => self.beams = !self.beams,
        }
        self.version += 1;
    }

    pub(super) fn encode(&self) -> String {
        format!(
            "# Local mod: options, shared by every class (delete for defaults)\ncamera {}\nshake {}\ntips {}\nbeams {}\n",
            self.camera,
            self.shake,
            u8::from(self.tips),
            u8::from(self.beams)
        )
    }

    /// Reads what it understands; anything missing or broken keeps its default.
    pub(super) fn decode(text: &str) -> Self {
        let mut o = Self::default();
        for line in text.lines() {
            let mut w = line.split_whitespace();
            let (Some(key), Some(v)) = (w.next(), w.next().and_then(|v| v.parse::<u8>().ok())) else {
                continue;
            };
            match key {
                "camera" if usize::from(v) < CAMERAS.len() => o.camera = v,
                "shake" if usize::from(v) < SHAKES.len() => o.shake = v,
                "tips" => o.tips = v != 0,
                "beams" => o.beams = v != 0,
                _ => {}
            }
        }
        o
    }
}

fn path() -> Option<std::path::PathBuf> {
    crate::local_state::home().map(|h| h.join("survivors-options.txt"))
}

/// Puts the camera preset on the rig: its distance and its angle, which `C` locks back to.
fn apply_camera(opts: &Options, rig: &mut CamRig) {
    let (d, a) = opts.camera_view();
    rig.dist = d;
    rig.collision_dist = rig.collision_dist.min(d);
    rig.pitch = a;
    rig.base_pitch = a;
}

#[derive(Component)]
pub(super) struct OptionsRoot;

#[derive(Component)]
pub(super) struct OptionLabel(OptKind);

const CARD: Color = Color::srgba(0.07, 0.045, 0.03, 0.95);
const EDGE: Color = Color::srgb(0.55, 0.45, 0.25);
const ROW: Color = Color::srgba(0.18, 0.06, 0.04, 0.95);
const ROW_HOT: Color = Color::srgba(0.36, 0.12, 0.06, 0.98);

/// Loads the options once, shows the card while paused, and handles its clicks.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn options_panel(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    font: Option<Res<HudFont>>,
    mut opts: ResMut<Options>,
    mut rig: ResMut<CamRig>,
    mut root: Query<&mut Visibility, With<OptionsRoot>>,
    mut buttons: Query<(&Interaction, &OptKind, &mut BackgroundColor), Changed<Interaction>>,
    mut labels: Query<(&OptionLabel, &mut Text)>,
    mut shown: Local<Option<u32>>,
) {
    if !opts.loaded {
        let mut o = path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .map(|s| Options::decode(&s))
            .unwrap_or_default();
        o.loaded = true;
        *opts = o;
        apply_camera(&opts, &mut rig);
    }
    let paused = *phase.get() == Phase::Paused;
    let Ok(mut vis) = root.single_mut() else {
        let Some(font) = font else { return };
        let f = &font.0;
        commands
            .spawn((
                OptionsRoot,
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Percent(6.0),
                    top: Val::Percent(30.0),
                    width: Val::Px(270.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(14.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(6.0)),
                    ..default()
                },
                BackgroundColor(CARD),
                BorderColor::all(EDGE),
                // Over the pause screen's dimming.
                GlobalZIndex(431),
                Visibility::Hidden,
            ))
            .with_children(|card| {
                card.spawn(hud::text_bundle(f, "Options", 20.0, hud::GOLD_TONE));
                card.spawn(hud::text_bundle(f, "Click to change. Saved for every hero.", 11.0, hud::DIM_GREY));
                for k in KINDS {
                    card.spawn((
                        Button,
                        k,
                        Node {
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(ROW),
                        BorderColor::all(EDGE),
                    ))
                    .with_children(|b| {
                        b.spawn((OptionLabel(k), hud::text_bundle(f, opts.label(k), 15.0, Color::WHITE)));
                    });
                }
            });
        return;
    };
    let want = if paused { Visibility::Inherited } else { Visibility::Hidden };
    if *vis != want {
        *vis = want;
    }
    if !paused {
        return;
    }
    for (i, k, mut bg) in &mut buttons {
        match i {
            Interaction::Pressed => {
                opts.cycle(*k);
                if *k == OptKind::Camera {
                    apply_camera(&opts, &mut rig);
                }
                if let Some(p) = path() {
                    let _ = std::fs::write(p, opts.encode());
                }
                bg.0 = ROW_HOT;
            }
            Interaction::Hovered => bg.0 = ROW_HOT,
            Interaction::None => bg.0 = ROW,
        }
    }
    if *shown != Some(opts.version) {
        *shown = Some(opts.version);
        for (OptionLabel(k), mut t) in &mut labels {
            let want = opts.label(*k);
            if t.0 != want {
                t.0 = want;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_cycle_save_and_load() {
        let mut o = Options::default();
        assert_eq!(o.label(OptKind::Camera), "Camera: Far");
        assert_eq!(o.camera_view().0, 30.0, "the default is the old camera");
        assert_eq!(o.shake_scale(), 1.0);
        o.cycle(OptKind::Camera);
        o.cycle(OptKind::Shake);
        o.cycle(OptKind::Shake);
        o.cycle(OptKind::Beams);
        assert_eq!(o.label(OptKind::Camera), "Camera: Mid");
        assert_eq!(o.shake_scale(), 0.0);
        assert_eq!(o.label(OptKind::Beams), "Loot beams: Off");
        let back = Options::decode(&o.encode());
        assert_eq!((back.camera, back.shake, back.tips, back.beams), (1, 2, true, false));
        // Three presses bring a three-way option home.
        o.cycle(OptKind::Camera);
        o.cycle(OptKind::Camera);
        assert_eq!(o.camera, 0);
        // A broken file keeps the defaults.
        let junk = Options::decode("camera 9\nshake x\nbeams\n");
        assert_eq!((junk.camera, junk.shake, junk.beams), (0, 0, true));
        // Closer presets are lower too.
        let views: Vec<(f32, f32)> = CAMERAS.iter().map(|c| (c.1, c.2)).collect();
        assert!(views.windows(2).all(|w| w[1].0 < w[0].0 && w[1].1 < w[0].1));
    }
}
