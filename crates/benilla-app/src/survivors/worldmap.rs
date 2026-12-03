//! Local mod: the zone map on `M` (VISION.md §8.7). The client's own minimap tiles under the
//! zone's road are stitched once into one picture (assembled live from the MPQs, never written
//! out); on top of it, a few times a second: the road in gold, the town, every planned group (red
//! while it stands, grey once cleared), the boss, the return point and the hero. Mouse wheel
//! zooms, left-drag pans; `M` or `Esc` closes. The run is paused while it is open.

use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use benilla_assets::{LockRecover, MapCatalogRes, WorldAssets};
use benilla_formats::{tile_to_world, world_to_tile};
use benilla_world::world_map::CurrentMap;

use super::data;
use super::enemies::Spawner;
use super::hero::Hero;
use super::hud::{self, HudFont};
use super::layout::ZoneLayouts;
use super::{units, AreaMode, Phase, Run, Selection};

const TILE_PX: usize = 256;
const TILE_YARDS: f32 = 533.333_3;
/// Yards of ground kept around the road's bounds.
const PAD_YARDS: f32 = 160.0;
/// At most this many tiles a side (a 2048-px picture).
const MAX_TILES: u32 = 8;

const ROAD: [u8; 3] = [255, 205, 70];
const TOWN: [u8; 3] = [90, 170, 255];
const LIVE: [u8; 3] = [230, 50, 40];
const CLEARED: [u8; 3] = [130, 130, 130];
const BOSS: [u8; 3] = [255, 120, 20];
const HERO: [u8; 3] = [255, 255, 255];
const PORTAL: [u8; 3] = [120, 200, 255];
const NOTE: [u8; 3] = [60, 255, 220];
const SHRINE: [u8; 3] = [255, 230, 90];
const STRONGBOX: [u8; 3] = [190, 120, 50];

#[derive(Component)]
pub(super) struct WorldMapRoot;
#[derive(Component)]
pub(super) struct WorldMapImage;
#[derive(Component)]
pub(super) struct WorldMapTitle;
/// Local mod: the cursor's WoW coordinates and the route-note count.
#[derive(Component)]
pub(super) struct WorldMapCoords;

/// The stitched base picture for one zone, and the view.
#[derive(Resource)]
pub(super) struct WorldMap {
    stage: Option<usize>,
    /// Tile column and row of the picture's north-west tile, and its size in tiles.
    tx0: u32,
    ty0: u32,
    w_tiles: u32,
    h_tiles: u32,
    base: Vec<u8>,
    image: Handle<Image>,
    pub zoom: f32,
    pub pan: Vec2,
    dragging: bool,
    last_cursor: Vec2,
    next_draw: f32,
    /// Local mod: the owner's proposed route for this zone, in order (Bevy world positions),
    /// saved to `mod-layouts/notes/<zone>.txt` as `road_wp` lines.
    pub notes: Vec<Vec3>,
    notes_stage: Option<usize>,
    /// Local mod: the zone's own road while the owner's route stands in for it: `(stage, backup)`.
    route_backup: Option<(usize, RoadBackup)>,
    /// The last route action's result, shown on the map's status line.
    route_msg: String,
}

/// What [`play_route`] replaces in a zone's layout, to put back.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct RoadBackup {
    road_world: Vec<[f32; 2]>,
    encounters: Vec<([f32; 2], usize)>,
    boss_offset: Option<[f32; 2]>,
}

/// Local mod (VISION 8.7): make the drawn route (Bevy positions) the zone's road: the road runs
/// through the points in order, the boss waits at the last one, and the curated encounters (placed
/// along the old road) step aside. Returns what it replaced.
pub(super) fn play_route(layout: &mut super::layout::ZoneLayout, notes: &[Vec3]) -> RoadBackup {
    let backup = RoadBackup {
        road_world: layout.road_world.clone(),
        encounters: layout.encounters.clone(),
        boss_offset: layout.boss_offset,
    };
    layout.road_world = notes.iter().map(|p| [-p.z, -p.x]).collect();
    layout.encounters.clear();
    layout.boss_offset = None;
    backup
}

/// Put a zone's own road back.
pub(super) fn restore_road(layout: &mut super::layout::ZoneLayout, b: RoadBackup) {
    layout.road_world = b.road_world;
    layout.encounters = b.encounters;
    layout.boss_offset = b.boss_offset;
}

impl WorldMap {
    fn px_w(&self) -> usize {
        self.w_tiles as usize * TILE_PX
    }
    fn px_h(&self) -> usize {
        self.h_tiles as usize * TILE_PX
    }

    /// A Bevy world position as a pixel of the picture (x east, y south).
    pub(super) fn to_px(&self, p: Vec3) -> Vec2 {
        to_px(self.tx0, self.ty0, p)
    }
}

/// A Bevy world position as a pixel of a picture whose north-west tile is `(tx0, ty0)`.
pub(super) fn to_px(tx0: u32, ty0: u32, p: Vec3) -> Vec2 {
    let (north, west) = tile_to_world(tx0, ty0);
    // WoW x is north (-z in Bevy), WoW y is west (-x in Bevy).
    let (wx, wy) = (-p.z, -p.x);
    let k = TILE_PX as f32 / TILE_YARDS;
    Vec2::new((west - wy) * k, (north - wx) * k)
}

/// The tile window covering every point, padded, capped at [`MAX_TILES`] a side: north-west tile,
/// then the size in tiles.
pub(super) fn tile_window(points: &[Vec3]) -> Option<(u32, u32, u32, u32)> {
    if points.is_empty() {
        return None;
    }
    let wow: Vec<(f32, f32)> = points.iter().map(|p| (-p.z, -p.x)).collect();
    let max_x = wow.iter().map(|w| w.0).fold(f32::MIN, f32::max) + PAD_YARDS;
    let max_y = wow.iter().map(|w| w.1).fold(f32::MIN, f32::max) + PAD_YARDS;
    let min_x = wow.iter().map(|w| w.0).fold(f32::MAX, f32::min) - PAD_YARDS;
    let min_y = wow.iter().map(|w| w.1).fold(f32::MAX, f32::min) - PAD_YARDS;
    // Tile numbers grow as WoW coordinates fall: the north-west tile is at the maxima.
    let (tx0, ty0) = world_to_tile(max_x, max_y);
    let (tx1, ty1) = world_to_tile(min_x, min_y);
    let w = (tx1.saturating_sub(tx0) + 1).min(MAX_TILES);
    let h = (ty1.saturating_sub(ty0) + 1).min(MAX_TILES);
    Some((tx0, ty0, w, h))
}

pub(super) fn setup_world_map(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let image = images.add(blank(1, 1));
    commands.insert_resource(WorldMap {
        stage: None,
        tx0: 0,
        ty0: 0,
        w_tiles: 1,
        h_tiles: 1,
        base: Vec::new(),
        image: image.clone(),
        zoom: 0.6,
        pan: Vec2::ZERO,
        dragging: false,
        last_cursor: Vec2::ZERO,
        next_draw: 0.0,
        notes: Vec::new(),
        notes_stage: None,
        route_backup: None,
        route_msg: String::new(),
    });
    commands
        .spawn((
            WorldMapRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                overflow: Overflow::clip(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.02, 0.03, 0.94)),
            GlobalZIndex(431),
            Visibility::Hidden,
        ))
        .with_children(|r| {
            r.spawn((
                WorldMapImage,
                ImageNode::new(image),
                Node {
                    width: Val::Px(256.0),
                    height: Val::Px(256.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                UiTransform::default(),
            ));
        });
}

fn blank(w: u32, h: u32) -> Image {
    Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; (w * h * 4) as usize],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// `M` opens the map while playing; `M` or `Esc` closes it.
pub(super) fn world_map_keys(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    mut next: ResMut<NextState<Phase>>,
) {
    match phase.get() {
        Phase::Playing if keys.just_pressed(KeyCode::KeyM) && run.dead_t.is_none() => {
            next.set(Phase::WorldMap);
        }
        Phase::WorldMap if keys.just_pressed(KeyCode::KeyM) || keys.just_pressed(KeyCode::Escape) => {
            next.set(Phase::Playing);
        }
        _ => {}
    }
}

/// The road, town and boss points of a stage, in Bevy coordinates.
fn zone_points(stage: usize, layouts: &ZoneLayouts) -> (Vec<Vec3>, Vec3, Vec3) {
    let map = &data::MAPS[stage];
    let road: Vec<Vec3> = layouts
        .by_map
        .get(stage)
        .map(|l| l.effective_road_world(map.center).into_iter().map(units::wow_to_bevy).collect())
        .unwrap_or_default();
    (
        road,
        super::town::town_pos(stage, layouts),
        super::town::boss_pos(stage, layouts),
    )
}

/// Stitch the zone's tiles once per stage (the archives' own minimap art, in memory only).
#[allow(clippy::too_many_arguments)]
pub(super) fn build_world_map(
    phase: Res<State<Phase>>,
    selection: Res<Selection>,
    layouts: Res<ZoneLayouts>,
    mut map: ResMut<WorldMap>,
    assets: Option<ResMut<WorldAssets>>,
    catalog: Option<Res<MapCatalogRes>>,
    current: Option<Res<CurrentMap>>,
    mut images: ResMut<Assets<Image>>,
    mut img_node: Query<&mut Node, With<WorldMapImage>>,
) {
    if *phase.get() != Phase::WorldMap {
        return;
    }
    let stage = selection.stage.min(data::MAPS.len() - 1);
    if map.stage == Some(stage) {
        return;
    }
    let (Some(mut assets), Some(catalog), Some(current)) = (assets, catalog, current) else {
        return;
    };
    let Some(dir) = catalog.0.directory(current.0).map(str::to_string) else {
        return;
    };
    let translate = {
        let mut chain = assets.chain.lock_recover();
        benilla_formats::load_minimap_translate(&mut chain)
    };
    let Ok(translate) = translate else { return };
    let (road, town, boss) = zone_points(stage, &layouts);
    let mut pts = road.clone();
    pts.push(town);
    pts.push(boss);
    let Some((tx0, ty0, w, h)) = tile_window(&pts) else { return };
    let (pw, ph) = (w as usize * TILE_PX, h as usize * TILE_PX);
    let mut base = vec![0u8; pw * ph * 4];
    for j in 0..h {
        for i in 0..w {
            let tile = translate
                .tile(&dir, tx0 + i, ty0 + j)
                .and_then(|hash| assets.decode_rgba(&format!("textures\\Minimap\\{hash}")))
                .filter(|(tw, th, _)| *tw as usize == TILE_PX && *th as usize == TILE_PX);
            for y in 0..TILE_PX {
                let row = (j as usize * TILE_PX + y) * pw + i as usize * TILE_PX;
                for x in 0..TILE_PX {
                    let o = (row + x) * 4;
                    match &tile {
                        Some((_, _, px)) => {
                            let s = (y * TILE_PX + x) * 4;
                            // Darkened a little so the marks read on bright fields.
                            for c in 0..3 {
                                base[o + c] = (f32::from(px[s + c]) * 0.8) as u8;
                            }
                            base[o + 3] = 255;
                        }
                        None => base[o..o + 4].copy_from_slice(&[12, 14, 20, 255]),
                    }
                }
            }
        }
    }
    // The road is part of the base picture: it never changes.
    for seg in road.windows(2) {
        let (a, b) = (to_px(tx0, ty0, seg[0]), to_px(tx0, ty0, seg[1]));
        line(&mut base, pw, ph, a, b, 5.0, [40, 25, 5]);
        line(&mut base, pw, ph, a, b, 3.0, ROAD);
    }
    map.stage = Some(stage);
    map.tx0 = tx0;
    map.ty0 = ty0;
    map.w_tiles = w;
    map.h_tiles = h;
    map.base = base.clone();
    map.next_draw = 0.0;
    let fit = 900.0 / pw.max(ph) as f32;
    map.zoom = fit.clamp(0.25, 2.0);
    // Start centred on the hero's side of the zone: the town, where the map is usually opened.
    let c = to_px(tx0, ty0, town) - Vec2::new(pw as f32, ph as f32) * 0.5;
    map.pan = -c * map.zoom;
    let mut img = blank(pw as u32, ph as u32);
    img.data = Some(base);
    if let Some(handle_img) = images.get_mut(&map.image) {
        *handle_img = img;
    }
    if let Ok(mut node) = img_node.single_mut() {
        node.width = Val::Px(pw as f32);
        node.height = Val::Px(ph as f32);
    }
}

/// Show or hide the map, pan and zoom it, and redraw the live marks a few times a second.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn update_world_map(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    time: Res<Time<Real>>,
    (run, selection, layouts, spawner, events): (
        Res<Run>,
        Res<Selection>,
        Res<ZoneLayouts>,
        Res<Spawner>,
        Res<super::road_events::RoadEvents>,
    ),
    mut map: ResMut<WorldMap>,
    font: Option<Res<HudFont>>,
    (mouse, mut wheel, windows): (
        Res<ButtonInput<MouseButton>>,
        MessageReader<MouseWheel>,
        Query<&Window>,
    ),
    hero: Query<&Transform, With<Hero>>,
    mut images: ResMut<Assets<Image>>,
    mut root: Query<(Entity, &mut Visibility, &mut Node), (With<WorldMapRoot>, Without<WorldMapImage>)>,
    mut img: Query<&mut UiTransform, With<WorldMapImage>>,
    title: Query<Entity, With<WorldMapTitle>>,
) {
    let on = *phase.get() == Phase::WorldMap;
    let Ok((root_e, mut vis, mut node)) = root.single_mut() else { return };
    let (want_v, want_d) = if on {
        (Visibility::Inherited, Display::Flex)
    } else {
        (Visibility::Hidden, Display::None)
    };
    if *vis != want_v {
        *vis = want_v;
    }
    if node.display != want_d {
        node.display = want_d;
    }
    if !on {
        wheel.clear();
        map.dragging = false;
        for e in &title {
            commands.entity(e).despawn();
        }
        return;
    }
    for ev in wheel.read() {
        let f = if ev.y > 0.0 { 1.15 } else { 1.0 / 1.15 };
        let old = map.zoom;
        let z = (old * f).clamp(0.2, 3.0);
        map.pan *= z / old;
        map.zoom = z;
    }
    if let Some(cursor) = windows.single().ok().and_then(Window::cursor_position) {
        if mouse.just_pressed(MouseButton::Left) {
            map.dragging = true;
            map.last_cursor = cursor;
        } else if mouse.pressed(MouseButton::Left) && map.dragging {
            let d = cursor - map.last_cursor;
            map.pan += d;
            map.last_cursor = cursor;
        }
    }
    if mouse.just_released(MouseButton::Left) {
        map.dragging = false;
    }
    if let Ok(mut tf) = img.single_mut() {
        tf.translation = Val2::px(map.pan.x, map.pan.y);
        tf.scale = Vec2::splat(map.zoom);
    }
    if title.is_empty() {
        if let Some(font) = &font {
            let stage = selection.stage.min(data::MAPS.len() - 1);
            let where_ = match run.area {
                AreaMode::Town => "in town".to_string(),
                AreaMode::Road { tier } => format!("on the road, Tier {tier}"),
            };
            commands.entity(root_e).with_children(|r| {
                r.spawn((
                    WorldMapTitle,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(24.0),
                        top: Val::Px(20.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
                ))
                .with_children(|t| {
                    let f = &font.0;
                    t.spawn(hud::text_bundle(f, format!("{}  -  {where_}", data::MAPS[stage].name), 20.0, hud::GOLD_TONE));
                    for (label, c) in [
                        ("Road", ROAD),
                        ("Town", TOWN),
                        ("Monster group", LIVE),
                        ("Cleared group", CLEARED),
                        ("Boss", BOSS),
                        ("Return point", PORTAL),
                        ("You", HERO),
                        ("Your route notes", NOTE),
                        ("Shrine", SHRINE),
                        ("Strongbox", STRONGBOX),
                    ] {
                        t.spawn(hud::text_bundle(
                            f,
                            label.to_string(),
                            13.0,
                            Color::srgb_u8(c[0], c[1], c[2]),
                        ));
                    }
                    t.spawn(hud::text_bundle(
                        f,
                        "Wheel: zoom   Drag: pan   Right-click: route point   Backspace: undo   Enter: play this route   Delete: zone's own road   M / Esc: close",
                        12.0,
                        hud::DIM_GREY,
                    ));
                });
            });
        }
    }
    // The live marks, four times a second.
    let now = time.elapsed_secs();
    if now < map.next_draw || map.base.is_empty() {
        return;
    }
    map.next_draw = now + 0.25;
    let (pw, ph) = (map.px_w(), map.px_h());
    let mut buf = map.base.clone();
    let stage = selection.stage.min(data::MAPS.len() - 1);
    let (_, town, boss) = zone_points(stage, &layouts);
    disc(&mut buf, pw, ph, map.to_px(town), 9.0, [10, 20, 40]);
    disc(&mut buf, pw, ph, map.to_px(town), 7.0, TOWN);
    for pack in &spawner.packs {
        let c = if pack.cleared { CLEARED } else { LIVE };
        let r = if pack.elite { 5.0 } else if pack.blob { 4.5 } else { 3.0 };
        disc(&mut buf, pw, ph, map.to_px(pack.pos), r + 1.0, [0, 0, 0]);
        disc(&mut buf, pw, ph, map.to_px(pack.pos), r, c);
    }
    if !run.road_boss_slain {
        disc(&mut buf, pw, ph, map.to_px(boss), 10.0, [0, 0, 0]);
        disc(&mut buf, pw, ph, map.to_px(boss), 8.0, BOSS);
    }
    // Local mod (VISION 8.14, 8.16): shrines not yet taken, strongboxes not yet opened.
    for s in events.shrines.iter().filter(|s| !s.used) {
        disc(&mut buf, pw, ph, map.to_px(s.pos), 5.0, [0, 0, 0]);
        disc(&mut buf, pw, ph, map.to_px(s.pos), 3.5, SHRINE);
    }
    for b in events.boxes.iter().filter(|b| b.state != super::road_events::BoxState::Done) {
        disc(&mut buf, pw, ph, map.to_px(b.pos), 5.0, [0, 0, 0]);
        disc(&mut buf, pw, ph, map.to_px(b.pos), 3.5, STRONGBOX);
    }
    // Local mod: the owner's proposed route, as a line through the points in order.
    for w in map.notes.windows(2) {
        line(&mut buf, pw, ph, map.to_px(w[0]), map.to_px(w[1]), 3.0, NOTE);
    }
    for (k, p) in map.notes.iter().enumerate() {
        disc(&mut buf, pw, ph, map.to_px(*p), if k == 0 { 6.0 } else { 4.0 }, NOTE);
    }
    if let Some(back) = run.return_point {
        ring(&mut buf, pw, ph, map.to_px(back), 8.0, 2.5, PORTAL);
    }
    if let Ok(tf) = hero.single() {
        let p = map.to_px(tf.translation);
        disc(&mut buf, pw, ph, p, 7.0, [0, 0, 0]);
        disc(&mut buf, pw, ph, p, 5.0, HERO);
    }
    let image = map.image.clone();
    if let Some(im) = images.get_mut(&image) {
        if let Some(data) = im.data.as_mut() {
            if data.len() == buf.len() {
                data.copy_from_slice(&buf);
            }
        }
    }
}

/// A pixel of the picture whose north-west tile is `(tx0, ty0)` as a Bevy world position (y 0).
pub(super) fn px_to_world(tx0: u32, ty0: u32, px: Vec2) -> Vec3 {
    let (north, west) = tile_to_world(tx0, ty0);
    let k = TILE_PX as f32 / TILE_YARDS;
    let (wx, wy) = (north - px.y / k, west - px.x / k);
    Vec3::new(-wy, 0.0, -wx)
}

/// The picture pixel under a cursor at `cursor` (UI units) when the picture of `size` pixels is
/// centred in a `view`-sized screen, moved by `pan` and scaled by `zoom` about its centre.
pub(super) fn screen_to_px(cursor: Vec2, view: Vec2, pan: Vec2, zoom: f32, size: Vec2) -> Vec2 {
    (cursor - view * 0.5 - pan) / zoom.max(0.01) + size * 0.5
}

fn notes_path(stage: usize) -> std::path::PathBuf {
    std::path::PathBuf::from("mod-layouts")
        .join("notes")
        .join(format!("{}.txt", super::layout::zone_slug(data::MAPS[stage].name)))
}

/// The notes file: a comment header, then one `road_wp <wowX> <wowY>` per point, ready to paste
/// into the zone's layout file.
pub(super) fn notes_text(stage: usize, notes: &[Vec3]) -> String {
    let mut s = format!(
        "# Route notes for {} (drawn on the M map). Paste the road_wp lines into\n# mod-layouts/{}.txt to try them as the road.\n",
        data::MAPS[stage].name,
        super::layout::zone_slug(data::MAPS[stage].name)
    );
    for p in notes {
        s.push_str(&format!("road_wp {:.1} {:.1}\n", -p.z, -p.x));
    }
    s
}

/// Parse a notes file back (the `road_wp` lines; anything else is ignored).
pub(super) fn parse_notes(text: &str) -> Vec<Vec3> {
    text.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            (w.next()? == "road_wp").then_some(())?;
            let wx: f32 = w.next()?.parse().ok()?;
            let wy: f32 = w.next()?.parse().ok()?;
            Some(Vec3::new(-wy, 0.0, -wx))
        })
        .collect()
}

/// Right-click adds a route point, Backspace removes the last; every change is saved. The
/// cursor's WoW coordinates show bottom-left, so a road can also be written by hand.
#[allow(clippy::too_many_arguments)]
pub(super) fn route_notes(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    ui_scale: Res<UiScale>,
    selection: Res<Selection>,
    font: Option<Res<HudFont>>,
    mut map: ResMut<WorldMap>,
    root: Query<Entity, With<WorldMapRoot>>,
    mut coords: Query<(Entity, &mut Text), With<WorldMapCoords>>,
    mut layouts: ResMut<ZoneLayouts>,
    mut run: ResMut<Run>,
) {
    let stage = selection.stage.min(data::MAPS.len() - 1);
    if map.notes_stage != Some(stage) {
        map.notes_stage = Some(stage);
        map.notes = std::fs::read_to_string(notes_path(stage))
            .map(|t| parse_notes(&t))
            .unwrap_or_default();
    }
    if *phase.get() != Phase::WorldMap {
        for (e, _) in &coords {
            commands.entity(e).despawn();
        }
        return;
    }
    let Ok(win) = windows.single() else { return };
    let s = ui_scale.0.max(0.01);
    let view = Vec2::new(win.width(), win.height()) / s;
    let size = Vec2::new(map.px_w() as f32, map.px_h() as f32);
    let under = win
        .cursor_position()
        .map(|c| screen_to_px(c / s, view, map.pan, map.zoom, size))
        .filter(|p| p.x >= 0.0 && p.y >= 0.0 && p.x < size.x && p.y < size.y)
        .map(|p| px_to_world(map.tx0, map.ty0, p));
    let mut changed = false;
    if mouse.just_pressed(MouseButton::Right) {
        if let Some(at) = under {
            map.notes.push(at);
            changed = true;
        }
    }
    if keys.just_pressed(KeyCode::Backspace) && map.notes.pop().is_some() {
        changed = true;
    }
    // Local mod (VISION 8.7): try the drawn route as the road, no file editing; Delete undoes it.
    let on_this_road = matches!(run.area, AreaMode::Road { .. }) && run.road_seeded;
    if keys.just_pressed(KeyCode::Enter) {
        let msg = if map.notes.len() < 2 {
            "Draw at least two route points first (right-click).".to_string()
        } else if let Some(layout) = layouts.by_map.get_mut(stage) {
            let backup = play_route(layout, &map.notes);
            // Keep the zone's own road from the first swap, so Delete always gets back to it.
            if map.route_backup.as_ref().is_none_or(|(s, _)| *s != stage) {
                map.route_backup = Some((stage, backup));
            }
            map.stage = None;
            if on_this_road {
                "Your route is set: it becomes the road the next time this map opens.".to_string()
            } else {
                "Your route is now this zone's road (this session). Open the map at the Map Device.".to_string()
            }
        } else {
            "This zone has no layout to change.".to_string()
        };
        map.route_msg.clone_from(&msg);
        run.banner = Some((msg, 4.0));
    }
    if keys.just_pressed(KeyCode::Delete) {
        let msg = match map.route_backup.take() {
            Some((s, backup)) if s == stage => {
                if let Some(layout) = layouts.by_map.get_mut(stage) {
                    restore_road(layout, backup);
                }
                map.stage = None;
                "The zone's own road is back.".to_string()
            }
            other => {
                map.route_backup = other;
                "This zone is already on its own road.".to_string()
            }
        };
        map.route_msg.clone_from(&msg);
        run.banner = Some((msg, 3.0));
    }
    if changed {
        map.next_draw = 0.0;
        let path = notes_path(stage);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match std::fs::write(&path, notes_text(stage, &map.notes)) {
            Ok(()) => info!("survivors: route notes saved to {}", path.display()),
            Err(e) => warn!("survivors: could not save route notes: {e}"),
        }
    }
    let line = match under {
        Some(p) => format!(
            "Cursor: WoW {:.0}, {:.0}   Route points: {} (saved to {})",
            -p.z,
            -p.x,
            map.notes.len(),
            notes_path(stage).display()
        ),
        None => format!("Route points: {}", map.notes.len()),
    };
    let line = if map.route_msg.is_empty() { line } else { format!("{line}
{}", map.route_msg) };
    match coords.single_mut() {
        Ok((_, mut text)) => {
            if **text != line {
                **text = line;
            }
        }
        Err(_) => {
            let (Some(font), Ok(root)) = (font, root.single()) else { return };
            commands.entity(root).with_children(|r| {
                r.spawn((
                    WorldMapCoords,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(24.0),
                        bottom: Val::Px(18.0),
                        padding: UiRect::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
                    hud::text_bundle(&font.0, line, 13.0, Color::srgb_u8(NOTE[0], NOTE[1], NOTE[2])),
                ));
            });
        }
    }
}

fn put(buf: &mut [u8], w: usize, h: usize, x: i32, y: i32, c: [u8; 3]) {
    if x < 0 || y < 0 || x as usize >= w || y as usize >= h {
        return;
    }
    let o = (y as usize * w + x as usize) * 4;
    buf[o..o + 3].copy_from_slice(&c);
    buf[o + 3] = 255;
}

fn disc(buf: &mut [u8], w: usize, h: usize, at: Vec2, r: f32, c: [u8; 3]) {
    let ri = r.ceil() as i32;
    for dy in -ri..=ri {
        for dx in -ri..=ri {
            if ((dx * dx + dy * dy) as f32) <= r * r {
                put(buf, w, h, at.x as i32 + dx, at.y as i32 + dy, c);
            }
        }
    }
}

fn ring(buf: &mut [u8], w: usize, h: usize, at: Vec2, r: f32, width: f32, c: [u8; 3]) {
    let ri = (r + width).ceil() as i32;
    for dy in -ri..=ri {
        for dx in -ri..=ri {
            let d = ((dx * dx + dy * dy) as f32).sqrt();
            if (d - r).abs() <= width * 0.5 {
                put(buf, w, h, at.x as i32 + dx, at.y as i32 + dy, c);
            }
        }
    }
}

fn line(buf: &mut [u8], w: usize, h: usize, a: Vec2, b: Vec2, width: f32, c: [u8; 3]) {
    let steps = (b - a).length().ceil().max(1.0) as usize;
    for k in 0..=steps {
        let p = a.lerp(b, k as f32 / steps as f32);
        disc(buf, w, h, p, width * 0.5, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_land_inside_their_window() {
        // Goldshire-ish to the Redridge border, in WoW coordinates.
        let pts: Vec<Vec3> = [[-9460.0, 60.0, 56.0], [-9300.0, -1200.0, 50.0], [-9600.0, -400.0, 60.0]]
            .into_iter()
            .map(units::wow_to_bevy)
            .collect();
        let (tx0, ty0, w, h) = tile_window(&pts).expect("a window");
        assert!(w >= 2 && w <= MAX_TILES && h >= 1 && h <= MAX_TILES);
        for p in &pts {
            let px = to_px(tx0, ty0, *p);
            assert!(px.x >= 0.0 && px.y >= 0.0, "{px:?}");
            assert!(px.x < (w as usize * TILE_PX) as f32 && px.y < (h as usize * TILE_PX) as f32, "{px:?}");
        }
        // East on the screen is west-negative: the eastern point is further right.
        let a = to_px(tx0, ty0, pts[0]);
        let b = to_px(tx0, ty0, pts[1]);
        assert!(b.x > a.x, "the Redridge end lies east of Goldshire");
    }

    #[test]
    fn a_drawn_route_becomes_the_road_and_comes_back() {
        let mut layout = super::super::layout::ZoneLayout::default();
        layout.road_world = vec![[0.0, 0.0], [100.0, 0.0]];
        layout.encounters = vec![([5.0, 5.0], 4)];
        layout.boss_offset = Some([120.0, 0.0]);
        let notes = [Vec3::new(-20.0, 0.0, -10.0), Vec3::new(-40.0, 0.0, -90.0)];
        let backup = play_route(&mut layout, &notes);
        assert_eq!(layout.road_world, vec![[10.0, 20.0], [90.0, 40.0]], "WoW x = -z, WoW y = -x");
        assert!(layout.encounters.is_empty() && layout.boss_offset.is_none());
        let center = [0.0, 0.0, 5.0];
        assert_eq!(layout.effective_boss_world(center), [90.0, 40.0, 5.0], "the boss waits at the end");
        restore_road(&mut layout, backup);
        assert_eq!(layout.road_world, vec![[0.0, 0.0], [100.0, 0.0]]);
        assert_eq!(layout.encounters.len(), 1);
    }

    #[test]
    fn route_notes_round_trip_through_pixels_and_text() {
        let p = units::wow_to_bevy([-9460.0, 60.0, 56.0]);
        let (tx0, ty0) = (31, 49);
        let back = px_to_world(tx0, ty0, to_px(tx0, ty0, p));
        assert!((back.x - p.x).abs() < 0.01 && (back.z - p.z).abs() < 0.01);
        // A centred picture: the screen centre is the picture centre, whatever the zoom.
        let size = Vec2::new(512.0, 256.0);
        let c = screen_to_px(Vec2::new(500.0, 300.0), Vec2::new(1000.0, 600.0), Vec2::ZERO, 2.0, size);
        assert_eq!(c, size * 0.5);
        let notes = vec![p, units::wow_to_bevy([-9300.0, -1200.0, 0.0])];
        let parsed = parse_notes(&notes_text(0, &notes));
        assert_eq!(parsed.len(), 2);
        assert!((parsed[1].x - notes[1].x).abs() < 0.1 && (parsed[1].z - notes[1].z).abs() < 0.1);
    }
}
