//! Local mod: per-zone map paths, code-side doodad clearings, and custom solid props.
//!
//! Each zone may have a simple text layout file in `mod-layouts/<zone_slug>.txt` (embedded as a
//! fallback via `include_str!` for Elwynn Forest, and read live from disk if present so paths can
//! be edited without recompiling). No Blizzard MPQ data is modified.

use avian3d::prelude::{Collider, RigidBody};
use benilla_world::collision::{ColliderEpoch, WorldCollision};
use benilla_world::terrain_stream::{DoodadClearing, DoodadFilter};
use benilla_world::world_point::WorldPoint;
use bevy::prelude::*;

use super::data::{self, MapDef};
use super::enemies::Gem;
use super::items::GroundItem;
use super::units::{self, wow_to_bevy};
use super::{Run, Selection};

/// Embedded default layout for Elwynn Forest (used when `mod-layouts/elwynn_forest.txt` is not
/// beside the working directory).
const ELWYNN_DEFAULT: &str = include_str!("../../../../mod-layouts/elwynn_forest.txt");
// Local mod: the other traced zones ship inside the exe too; a file on disk still overrides.
const WESTFALL_DEFAULT: &str = include_str!("../../../../mod-layouts/westfall.txt");
const DUSKWOOD_DEFAULT: &str = include_str!("../../../../mod-layouts/duskwood.txt");
const GURUBASHI_DEFAULT: &str = include_str!("../../../../mod-layouts/gurubashi_arena.txt");
const FIRE_PLUME_DEFAULT: &str = include_str!("../../../../mod-layouts/fire_plume_ridge.txt");
const AHN_QIRAJ_DEFAULT: &str = include_str!("../../../../mod-layouts/gates_of_ahn_qiraj.txt");

/// One custom prop entry parsed from a zone layout file.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PropSpec {
    pub display: u32,
    /// Offset from the zone's `center` in WoW `(dx, dy)` yards (`+dx` north, `+dy` west).
    pub dx: f32,
    pub dy: f32,
    pub scale: f32,
    /// Rotation around Bevy +Y in radians.
    pub yaw: f32,
}

/// Parsed layout for one battleground in [`data::MAPS`].
#[derive(Clone, Default, Debug)]
pub(super) struct ZoneLayout {
    pub props: Vec<PropSpec>,
    pub clearings: Vec<DoodadClearing>,
    pub hidden_ids: Vec<(u32, u32)>,
    /// Local mod: optional Town Sanctuary offset `(dx, dy)` in WoW yards from zone center.
    pub town_offset: Option<[f32; 2]>,
    /// Local mod: absolute WoW coordinates `[wx, wy, wz]` for a separate Town Sanctuary (e.g. Northshire).
    pub town_center: Option<[f32; 3]>,
    /// Local mod: ordered polyline waypoints `(dx, dy)` for the single-path linear road.
    pub road: Vec<[f32; 2]>,
    /// Local mod: absolute WoW `[wx, wy]` highway waypoints for long multi-ADT routes.
    pub road_world: Vec<[f32; 2]>,
    /// Local mod: target number of packs along the road (`road_packs 68`).
    pub road_packs: Option<usize>,
    /// Local mod: curated pack encounters `(dx, dy, count)` along the road.
    pub encounters: Vec<([f32; 2], usize)>,
    /// Local mod: map Boss offset `(dx, dy)` at the end of the road.
    pub boss_offset: Option<[f32; 2]>,
    /// Local mod (VISION 8.4): `town_style real` keeps the real town (no camp props), and
    /// `service <name> dx dy` lines move the portal and the service NPCs.
    pub real_town: bool,
    pub services: Vec<(usize, [f32; 2])>,
}

impl ZoneLayout {
    /// Local mod (VISION 8.4): how this zone's hub is dressed.
    pub(super) fn town_style(&self) -> super::town_scene::TownStyle {
        let mut style = super::town_scene::TownStyle {
            real: self.real_town,
            ..Default::default()
        };
        for &(k, [dx, dy]) in &self.services {
            if let Some(slot) = style.services.get_mut(k) {
                *slot = (dx, dy);
            }
        }
        style
    }

    /// Local mod: Town Sanctuary offset `(dx, dy)` (falls back to zone center when omitted).
    pub(super) fn effective_town(&self) -> [f32; 2] {
        self.town_offset.unwrap_or([0.0, 0.0])
    }

    /// Local mod: Town Sanctuary in absolute WoW coordinates `[wx, wy, wz]`.
    pub(super) fn effective_town_world(&self, center: [f32; 3]) -> [f32; 3] {
        if let Some(c) = self.town_center {
            c
        } else {
            let [dx, dy] = self.effective_town();
            [center[0] + dx, center[1] + dy, center[2]]
        }
    }

    /// Local mod: Road polyline `(dx, dy)` from Start to Boss Clearing.
    pub(super) fn effective_road(&self) -> Vec<[f32; 2]> {
        if self.road.len() >= 2 {
            self.road.clone()
        } else {
            vec![[30.0, 0.0], [75.0, 0.0], [120.0, 0.0]]
        }
    }

    /// Local mod: Road polyline in absolute WoW `[wx, wy, wz]`.
    pub(super) fn effective_road_world(&self, center: [f32; 3]) -> Vec<[f32; 3]> {
        if self.road_world.len() >= 2 {
            self.road_world
                .iter()
                .map(|&[wx, wy]| [wx, wy, center[2]])
                .collect()
        } else {
            self.effective_road()
                .into_iter()
                .map(|[dx, dy]| [center[0] + dx, center[1] + dy, center[2]])
                .collect()
        }
    }

    /// Local mod: Boss clearing offset `(dx, dy)` at the end of the road.
    pub(super) fn effective_boss(&self) -> [f32; 2] {
        self.boss_offset
            .or_else(|| self.road.last().copied())
            .unwrap_or([120.0, 0.0])
    }

    /// Local mod: Boss clearing in absolute WoW `[wx, wy, wz]`.
    pub(super) fn effective_boss_world(&self, center: [f32; 3]) -> [f32; 3] {
        if let Some(&[wx, wy]) = self.road_world.last() {
            [wx, wy, center[2]]
        } else {
            let [dx, dy] = self.effective_boss();
            [center[0] + dx, center[1] + dy, center[2]]
        }
    }

    /// Local mod: Number of monster packs along the combat highway.
    // Local mod: roads are now planned by length (`enemies::plan_groups`, VISION 8.3); the
    // layout's pack count stays readable for the layout test and future per-zone density.
    #[allow(dead_code)]
    pub(super) fn effective_pack_count(&self) -> usize {
        self.road_packs
            .unwrap_or_else(|| self.encounters.len().max(12))
    }
}

/// All loaded zone layouts, indexed parallel to [`data::MAPS`].
#[derive(Resource, Default)]
pub(super) struct ZoneLayouts {
    pub by_map: Vec<ZoneLayout>,
    /// Stage index whose props are currently spawned (`None` while waiting for terrain).
    spawned_stage: Option<usize>,
}

impl ZoneLayouts {
    /// Local mod: re-read zone layout files from disk and force props to respawn on the next frame.
    pub(super) fn reload_from_disk(&mut self) -> usize {
        self.by_map.clear();
        let mut total = 0;
        for map in data::MAPS {
            let layout = read_layout_text(map)
                .map(|text| parse_layout(&text, map.map, map.center))
                .unwrap_or_default();
            total += layout.props.len();
            self.by_map.push(layout);
        }
        self.spawned_stage = None;
        total
    }
}

/// Marks a prop entity spawned by [`sync_zone_props`] so it despawns cleanly on stage change.
#[derive(Component)]
pub(super) struct ZoneProp;

/// Lowercase filesystem slug for a zone name, e.g. `"Elwynn Forest"` -> `"elwynn_forest"`.
pub(super) fn zone_slug(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut prev_sep = true;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep {
            out.push('_');
            prev_sep = true;
        }
    }
    out.trim_end_matches('_').to_string()
}

/// Read the layout text for `map`: prefers `mod-layouts/<slug>.txt` on disk (native), falling back
/// to the embedded default when available.
fn read_layout_text(map: &MapDef) -> Option<String> {
    let slug = zone_slug(map.name);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let rel = std::path::PathBuf::from("mod-layouts").join(format!("{slug}.txt"));
        if let Ok(text) = std::fs::read_to_string(&rel) {
            return Some(text);
        }
    }
    match slug.as_str() {
        "elwynn_forest" => Some(ELWYNN_DEFAULT.to_string()),
        "westfall" => Some(WESTFALL_DEFAULT.to_string()),
        "duskwood" => Some(DUSKWOOD_DEFAULT.to_string()),
        "gurubashi_arena" => Some(GURUBASHI_DEFAULT.to_string()),
        "fire_plume_ridge" => Some(FIRE_PLUME_DEFAULT.to_string()),
        "gates_of_ahn_qiraj" => Some(AHN_QIRAJ_DEFAULT.to_string()),
        _ => None,
    }
}

/// Parse one zone layout file relative to `map`'s WoW `center` and `map` id.
pub(super) fn parse_layout(text: &str, map_id: u32, center: [f32; 3]) -> ZoneLayout {
    let mut out = ZoneLayout::default();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        match parts.first().copied() {
            Some("prop") if parts.len() >= 4 => {
                let (Ok(display), Ok(dx), Ok(dy)) = (
                    parts[1].parse::<u32>(),
                    parts[2].parse::<f32>(),
                    parts[3].parse::<f32>(),
                ) else {
                    continue;
                };
                let scale = parts
                    .get(4)
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(1.0)
                    .clamp(0.1, 10.0);
                let yaw = parts
                    .get(5)
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(0.0)
                    .to_radians();
                out.props.push(PropSpec {
                    display,
                    dx,
                    dy,
                    scale,
                    yaw,
                });
            }
            Some("hide") if parts.len() >= 4 => {
                let (Ok(dx), Ok(dy), Ok(radius)) = (
                    parts[1].parse::<f32>(),
                    parts[2].parse::<f32>(),
                    parts[3].parse::<f32>(),
                ) else {
                    continue;
                };
                let model_contains = parts.get(4).copied().unwrap_or("").to_string();
                out.clearings.push(DoodadClearing {
                    map: map_id,
                    center: [center[0] + dx, center[1] + dy],
                    radius: radius.max(0.0),
                    model_contains,
                });
            }
            Some("hide_id") if parts.len() >= 2 => {
                if let Ok(uid) = parts[1].parse::<u32>() {
                    out.hidden_ids.push((map_id, uid));
                }
            }
            Some("town") if parts.len() >= 3 => {
                if let (Ok(dx), Ok(dy)) = (parts[1].parse::<f32>(), parts[2].parse::<f32>()) {
                    out.town_offset = Some([dx, dy]);
                }
            }
            Some("town_style") if parts.len() >= 2 => {
                out.real_town = parts[1] == "real";
            }
            Some("service") if parts.len() >= 4 => {
                let k = super::town_scene::SERVICE_NAMES.iter().position(|n| *n == parts[1]);
                if let (Some(k), Ok(dx), Ok(dy)) = (k, parts[2].parse::<f32>(), parts[3].parse::<f32>()) {
                    out.services.push((k, [dx, dy]));
                }
            }
            Some("town_center") if parts.len() >= 4 => {
                if let (Ok(wx), Ok(wy), Ok(wz)) = (
                    parts[1].parse::<f32>(),
                    parts[2].parse::<f32>(),
                    parts[3].parse::<f32>(),
                ) {
                    out.town_center = Some([wx, wy, wz]);
                }
            }
            Some("clear_radius") if parts.len() >= 4 => {
                if let (Ok(wx), Ok(wy), Ok(radius)) = (
                    parts[1].parse::<f32>(),
                    parts[2].parse::<f32>(),
                    parts[3].parse::<f32>(),
                ) {
                    out.clearings.push(DoodadClearing {
                        map: map_id,
                        center: [wx, wy],
                        radius: radius.max(0.0),
                        model_contains: String::new(),
                    });
                }
            }
            Some("road_point") if parts.len() >= 3 => {
                if let (Ok(dx), Ok(dy)) = (parts[1].parse::<f32>(), parts[2].parse::<f32>()) {
                    out.road.push([dx, dy]);
                }
            }
            Some("road_wp") if parts.len() >= 3 => {
                if let (Ok(wx), Ok(wy)) = (parts[1].parse::<f32>(), parts[2].parse::<f32>()) {
                    out.road_world.push([wx, wy]);
                }
            }
            Some("road_packs") if parts.len() >= 2 => {
                if let Ok(n) = parts[1].parse::<usize>() {
                    out.road_packs = Some(n.clamp(4, 120));
                }
            }
            Some("encounter") if parts.len() >= 4 => {
                if let (Ok(dx), Ok(dy), Ok(count)) = (
                    parts[1].parse::<f32>(),
                    parts[2].parse::<f32>(),
                    parts[3].parse::<usize>(),
                ) {
                    out.encounters.push(([dx, dy], count.clamp(1, 12)));
                }
            }
            Some("boss") if parts.len() >= 3 => {
                if let (Ok(dx), Ok(dy)) = (parts[1].parse::<f32>(), parts[2].parse::<f32>()) {
                    out.boss_offset = Some([dx, dy]);
                }
            }
            _ => {}
        }
    }
    out
}

/// Load all zone layouts and seed [`DoodadFilter`] at Startup, before the first tile streams in.
pub(super) fn load_zone_layouts(mut commands: Commands) {
    let mut by_map = Vec::with_capacity(data::MAPS.len());
    let mut filter = DoodadFilter::default();
    let mut total_props = 0usize;
    for map in data::MAPS {
        let layout = read_layout_text(map)
            .map(|text| parse_layout(&text, map.map, map.center))
            .unwrap_or_default();
        total_props += layout.props.len();
        filter.clearings.extend(layout.clearings.iter().cloned());
        filter.hidden_ids.extend(layout.hidden_ids.iter().copied());
        by_map.push(layout);
    }
    info!(
        "survivors layout: loaded {total_props} custom props, {} clearings, {} hidden doodad ids",
        filter.clearings.len(),
        filter.hidden_ids.len()
    );
    commands.insert_resource(filter);
    commands.insert_resource(ZoneLayouts {
        by_map,
        spawned_stage: None,
    });
}

/// Spawn the active stage's custom props once its ground is resident, and despawn old ones on a
/// stage switch. GameObjects with M2 collision meshes automatically receive static colliders from
/// `entities::attach`.
pub(super) fn sync_zone_props(
    mut commands: Commands,
    selection: Res<Selection>,
    mut layouts: ResMut<ZoneLayouts>,
    mut run: ResMut<Run>,
    world: WorldPoint,
    collision: WorldCollision,
    existing: Query<Entity, With<ZoneProp>>,
) {
    let stage = selection.stage.min(data::MAPS.len() - 1);
    if layouts.spawned_stage == Some(stage) {
        return;
    }
    // Stage changed: clear previous stage's props before waiting on the new ground.
    for e in &existing {
        commands.entity(e).despawn();
    }
    let Some(layout) = layouts.by_map.get(stage) else {
        layouts.spawned_stage = Some(stage);
        return;
    };
    if layout.props.is_empty() {
        layouts.spawned_stage = Some(stage);
        return;
    }
    let map = &data::MAPS[stage];
    let specs = layout.props.clone();
    // Wait until every prop's ADT tile has landed so nothing spawns floating on a fallback Z.
    let all_ready = specs.iter().all(|spec| {
        let p = wow_to_bevy([map.center[0] + spec.dx, map.center[1] + spec.dy, map.center[2]]);
        world.terrain_height_under(p).is_some()
    });
    if !all_ready {
        layouts.spawned_stage = None;
        return;
    }
    for spec in &specs {
        let mut pos = wow_to_bevy([map.center[0] + spec.dx, map.center[1] + spec.dy, map.center[2]]);
        let terrain_y = world.terrain_height_under(pos).unwrap_or(pos.y);
        // Prefer the actual solid ground ray when colliders are up (e.g. placing on a bridge or
        // stone floor), else fall back to terrain height.
        let origin = Vec3::new(pos.x, terrain_y + 4.0, pos.z);
        pos.y = collision
            .ray_body(origin, Dir3::NEG_Y, 8.0)
            .filter(|h| h.normal.y >= super::hero::WALKABLE_COS)
            .map_or(terrain_y, |h| origin.y - h.distance);
        let serial = run.guid();
        let e = units::spawn_prop(&mut commands, serial, spec.display, spec.scale, pos, spec.yaw);
        commands.entity(e).insert(ZoneProp);
    }
    layouts.spawned_stage = Some(stage);
}

/// Local mod: pickups (gold piles, sacks, skill chests) and non-solid town/road portals use
/// `GameObject` models whose M2s can carry solid collision meshes. Strip their colliders as soon
/// as `entities::attach` adds them so pickups and portals never block movement or camera.
#[allow(clippy::type_complexity)]
pub(super) fn strip_pickup_colliders(
    mut commands: Commands,
    mut epoch: ResMut<ColliderEpoch>,
    pickups: Query<Entity, (Added<Collider>, Or<(With<Gem>, With<GroundItem>, With<super::town::NoCollider>)>)>,
) {
    let mut stripped = false;
    for e in &pickups {
        commands.entity(e).remove::<(Collider, RigidBody)>();
        stripped = true;
    }
    if stripped {
        epoch.bump();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_props_clearings_and_hidden_ids() {
        let text = r#"
            # comment
            town 72.0 -42.0
            road_point -45.0 26.0
            road_point 36.0 -14.0
            encounter -10.0 5.0 4
            boss 37.0 -14.5
            hide 10.0 -5.0 25.0 canopy
            hide 0 0 12
            hide_id 12580
            prop 248 15.0 8.5 0.6 90.0
            prop 31 -4.0 3.0
        "#;
        let layout = parse_layout(text, 0, [-9548.5, 115.0, 60.0]);
        assert_eq!(layout.town_offset, Some([72.0, -42.0]));
        assert_eq!(layout.road.len(), 2);
        assert_eq!(layout.encounters, vec![([-10.0, 5.0], 4)]);
        assert_eq!(layout.boss_offset, Some([37.0, -14.5]));
        assert_eq!(layout.clearings.len(), 2);
        assert_eq!(layout.clearings[0].center, [-9538.5, 110.0]);
        assert_eq!(layout.clearings[0].radius, 25.0);
        assert_eq!(layout.clearings[0].model_contains, "canopy");
        assert_eq!(layout.clearings[1].model_contains, "");
        assert_eq!(layout.hidden_ids, vec![(0, 12580)]);
        assert_eq!(layout.props.len(), 2);
        assert_eq!(layout.props[0].display, 248);
        assert!((layout.props[0].scale - 0.6).abs() < 1e-5);
        assert!((layout.props[0].yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert_eq!(layout.props[1].display, 31);
        assert_eq!(layout.props[1].scale, 1.0);
        assert_eq!(layout.props[1].yaw, 0.0);
    }

    #[test]
    fn elwynn_default_layout_parses_cleanly() {
        let elwynn = &data::MAPS[5];
        assert_eq!(elwynn.name, "Elwynn Forest");
        let layout = parse_layout(ELWYNN_DEFAULT, elwynn.map, elwynn.center);
        assert!(layout.town_center.is_some() || layout.town_offset.is_some());
        assert!(layout.effective_road_world(elwynn.center).len() >= 4);
        assert!(layout.effective_pack_count() >= 60);
        assert!(!layout.clearings.is_empty());
    }

    #[test]
    fn zone_slug_formats_names() {
        assert_eq!(zone_slug("Elwynn Forest"), "elwynn_forest");
        assert_eq!(zone_slug("Gates of Ahn'Qiraj"), "gates_of_ahn_qiraj");
    }
}

#[cfg(test)]
mod town_style_tests {
    use super::*;

    #[test]
    fn real_towns_parse_their_services() {
        let l = parse_layout("town_style real\nservice merchant 3.5 -2\nservice nonsense 1 1\n", 0, [0.0; 3]);
        let st = l.town_style();
        assert!(st.real);
        assert_eq!(st.services[1], (3.5, -2.0));
        assert_eq!(st.services[0], super::super::town_scene::TownStyle::default().services[0]);
        let camp = parse_layout("", 0, [0.0; 3]).town_style();
        assert!(!camp.real);
    }

    #[test]
    fn shipped_hubs_are_real_towns() {
        for (name, text) in [
            ("elwynn", ELWYNN_DEFAULT),
            ("westfall", WESTFALL_DEFAULT),
            ("duskwood", DUSKWOOD_DEFAULT),
        ] {
            assert!(parse_layout(text, 0, [0.0; 3]).real_town, "{name}");
        }
    }
}
