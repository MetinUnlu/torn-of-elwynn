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

#[derive(Component)]
pub(super) struct WorldMapRoot;
#[derive(Component)]
pub(super) struct WorldMapImage;
#[derive(Component)]
pub(super) struct WorldMapTitle;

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
    (run, selection, layouts, spawner): (Res<Run>, Res<Selection>, Res<ZoneLayouts>, Res<Spawner>),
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
                        "Wheel: zoom   Drag: pan   M / Esc: close",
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
}
