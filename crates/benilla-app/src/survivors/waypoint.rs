//! Local mod: the Map Device (VISION.md §8.18; it replaced the per-zone waypoints of §8.5). There
//! is one town, Goldshire. `E` at its portal opens the device: every zone that loads is a *map*
//! with its own tier, in WoW's level order (Elwynn 1, Westfall 2 ... Silithus 6), and the maps
//! repeat in three **cycles** (Normal, Nightmare, Hell: tiers 1-6, 7-12, 13-18). A map opens once
//! the one before it is cleared. Picking a map loads its zone and drops the hero at the start of
//! its road; finishing it (the exit portal), recalling or dying brings the hero home to Goldshire.

use benilla_world::collision::WorldCollision;
use benilla_world::world_point::WorldPoint;
use bevy::prelude::*;

use super::data;
use super::enemies::{Dying, Enemy, Gem, Loot};
use super::hero::Hero;
use super::hud::{self, HudFont};
use super::items::GroundItem;
use super::layout::ZoneLayouts;
use super::town::ExitPortal;
use super::units::flat;
use super::{AreaMode, Phase, Rng, Run, Selection};

const PANEL: Color = Color::srgba(0.07, 0.045, 0.03, 0.97);
const ROW: Color = Color::srgba(0.16, 0.09, 0.05, 0.95);
const ROW_HOT: Color = Color::srgba(0.32, 0.17, 0.08, 0.98);
const ROW_HERE: Color = Color::srgba(0.10, 0.08, 0.05, 0.90);
const GOLD: Color = Color::srgb(1.0, 0.84, 0.35);
const ARCANE: Color = Color::srgb(0.55, 0.75, 1.0);
const DIM: Color = Color::srgb(0.70, 0.66, 0.58);
const GREEN: Color = Color::srgb(0.45, 1.0, 0.45);
const RED: Color = Color::srgb(1.0, 0.45, 0.35);

/// The maps, in campaign order (WoW's level path through the zones that load).
pub(super) const ATLAS_PATH: [&str; 6] = [
    "Elwynn Forest",
    "Westfall",
    "Duskwood",
    "Gurubashi Arena",
    "Fire Plume Ridge",
    "Gates of Ahn'Qiraj",
];
/// The three passes over the maps.
pub(super) const CYCLES: [&str; 3] = ["Normal", "Nightmare", "Hell"];

/// Local mod (VISION 8.21): a cycle's name; past Hell the cycles go on forever as Torment I, II...
pub(super) fn cycle_name(c: usize) -> String {
    match CYCLES.get(c) {
        Some(n) => (*n).to_string(),
        None => format!("Torment {}", roman(c + 1 - CYCLES.len())),
    }
}

/// Roman numerals for the Torment levels (plain digits past 39).
fn roman(n: usize) -> String {
    if n == 0 || n > 39 {
        return n.to_string();
    }
    let tens = ["", "X", "XX", "XXX"][n / 10];
    let ones = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"][n % 10];
    format!("{tens}{ones}")
}

/// The highest cycle open to the hero.
pub(super) fn top_cycle(run: &Run) -> usize {
    (max_cleared(run) / MAPS_PER_CYCLE) as usize
}

/// The cycle tabs the device shows: Normal, Nightmare and Hell always, then the highest open
/// Torment and the one after it (locked), so the row never grows past five.
pub(super) fn shown_cycles(run: &Run) -> Vec<usize> {
    let top = top_cycle(run);
    let mut out: Vec<usize> = (0..CYCLES.len()).collect();
    for c in [top, top + 1] {
        if c >= CYCLES.len() && !out.contains(&c) {
            out.push(c);
        }
    }
    out
}
const MAPS_PER_CYCLE: u32 = ATLAS_PATH.len() as u32;

/// The tier of map `k` (0-based, campaign order) in cycle `c` (0 Normal, 1 Nightmare, 2 Hell).
pub(super) fn map_tier(k: usize, c: usize) -> u32 {
    k as u32 + 1 + MAPS_PER_CYCLE * c as u32
}

/// The `data::MAPS` index of campaign map `k`.
pub(super) fn zone_of(k: usize) -> Option<usize> {
    let name = ATLAS_PATH.get(k)?;
    data::MAPS.iter().position(|m| m.name == *name)
}

/// The campaign position of zone `i`, if it is on the path.
pub(super) fn map_of(i: usize) -> Option<usize> {
    ATLAS_PATH.iter().position(|n| *n == data::MAPS[i].name)
}

/// The highest tier whose road boss fell in zone `i` (0 for none).
pub(super) fn best_tier(run: &Run, i: usize) -> u32 {
    run.zone_best.get(i).copied().unwrap_or(0)
}

/// The highest tier cleared anywhere.
pub(super) fn max_cleared(run: &Run) -> u32 {
    run.zone_best.iter().copied().max().unwrap_or(0)
}

/// Map `k` of cycle `c` opens once the tier before it was cleared somewhere.
pub(super) fn map_open(run: &Run, k: usize, c: usize) -> bool {
    map_tier(k, c) <= max_cleared(run) + 1
}

/// A cycle opens once the whole previous cycle is cleared.
pub(super) fn cycle_open(run: &Run, c: usize) -> bool {
    c == 0 || max_cleared(run) >= MAPS_PER_CYCLE * c as u32
}

/// Stars in zone `i`: one per cycle whose map there is cleared.
pub(super) fn stars(run: &Run, i: usize) -> u32 {
    let Some(k) = map_of(i) else { return 0 };
    let best = best_tier(run, i);
    (0..CYCLES.len()).filter(|&c| best >= map_tier(k, c)).count() as u32
}

/// Stars across every zone.
pub(super) fn total_stars(run: &Run) -> u32 {
    (0..data::MAPS.len()).map(|i| stars(run, i)).sum()
}

#[derive(Component)]
pub(super) struct WaypointRoot;
#[derive(Component)]
pub(super) struct WaypointBody;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum WaypointAction {
    /// Back to where the hero left a road (recall or death).
    Return,
    /// Campaign map `k` in the selected cycle.
    Map(usize),
    /// A map not yet open.
    Locked(usize),
    /// Show cycle `c`.
    Cycle(usize),
    /// Toggle corrupting the next map (VISION 8.19).
    Corrupt,
    /// Local mod (VISION 11.2): spend a Pinnacle Key.
    Pinnacle,
    Close,
}

/// Which cycle the device shows.
#[derive(Resource, Default)]
pub(super) struct DeviceState {
    pub cycle: usize,
    /// Corrupt the next map picked: one more random modifier for more magic find.
    pub corrupt: bool,
    /// Local mod (VISION 13.10): the map whose card shows (hovered last), or the Pinnacle's
    /// ([`PINNACLE_FOCUS`]).
    pub focus: Option<usize>,
}

pub(super) fn setup_waypoints(mut commands: Commands) {
    commands
        .spawn((
            WaypointRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.62)),
            GlobalZIndex(430),
            Visibility::Hidden,
        ))
        .with_children(|r| {
            r.spawn((WaypointBody, Node::default()));
        });
}

/// The zones that load under the trimmed Data folder, cached once the archives are readable.
#[derive(Resource, Default)]
pub(super) struct ZoneList(pub Option<Vec<usize>>);

pub(super) fn find_zones(
    mut list: ResMut<ZoneList>,
    assets: Option<Res<benilla_assets::WorldAssets>>,
) {
    if list.0.is_some() {
        return;
    }
    let Some(assets) = assets else { return };
    list.0 = Some(
        (0..data::MAPS.len())
            .filter(|&i| super::menu::zone_available(&assets, &data::MAPS[i]))
            .collect(),
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_waypoints(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    zones: Res<ZoneList>,
    mut device: ResMut<DeviceState>,
    font: Option<Res<HudFont>>,
    mut root: Query<(&mut Visibility, &mut Node), With<WaypointRoot>>,
    body: Query<Entity, With<WaypointBody>>,
    mut built: Local<Option<(u32, usize, bool, Option<usize>, u32)>>,
    coll: Res<super::collection::Collection>,
) {
    let on = *phase.get() == Phase::Waypoint;
    if let Ok((mut v, mut node)) = root.single_mut() {
        let (want_v, want_d) = if on {
            (Visibility::Inherited, Display::Flex)
        } else {
            (Visibility::Hidden, Display::None)
        };
        if *v != want_v {
            *v = want_v;
        }
        if node.display != want_d {
            node.display = want_d;
        }
    }
    if !on {
        // Next time it opens on the cycle the hero is working through.
        if built.is_some() {
            device.cycle = top_cycle(&run);
            device.focus = None;
        }
        *built = None;
        return;
    }
    if device.focus.is_none() {
        device.focus = default_focus(&run, device.cycle, zones.0.as_ref());
    }
    let stamp = (
        run.version + u32::from(device.corrupt) * 1_000_000,
        device.cycle,
        zones.0.is_some(),
        device.focus,
        coll.version,
    );
    if *built == Some(stamp) {
        return;
    }
    let (Some(font), Ok(body)) = (font, body.single()) else {
        return;
    };
    *built = Some(stamp);
    let f = &font.0;
    let cycle = device.cycle;

    commands.entity(body).despawn_related::<Children>();
    commands.entity(body).with_children(|b| {
        b.spawn((
            Node {
                width: Val::Px(820.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(7.0),
                padding: UiRect::all(Val::Px(18.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(ARCANE),
        ))
        .with_children(|panel| {
            // Local mod (VISION 13.10): the title with the atlas summary beside it.
            panel
                .spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::FlexEnd,
                    ..default()
                })
                .with_children(|h| {
                    h.spawn(hud::text_bundle(f, "Map Device", 22.0, ARCANE));
                    let n = total_stars(&run);
                    h.spawn(hud::text_bundle(
                        f,
                        format!("Atlas: {n} stars  ·  +{n} passive points  ·  +{n}% magic find"),
                        11.5,
                        ARCANE,
                    ));
                });
            panel.spawn(hud::text_bundle(
                f,
                "Pick a map. Clear it to open the next; clear all six to open the next cycle.",
                12.5,
                DIM,
            ));
            if let (Some(_), Some(k)) = (run.return_point, map_of(run.return_stage)) {
                row(
                    panel,
                    f,
                    WaypointAction::Return,
                    &format!(
                        "Return to where you left: {} (Tier {})",
                        data::MAPS[run.return_stage].name,
                        run.tier
                    ),
                    &format!("Map {} - the road picks up where you stopped", k + 1),
                    GREEN,
                    false,
                );
            }
            // The cycle tabs.
            panel
                .spawn(Node {
                    column_gap: Val::Px(6.0),
                    margin: UiRect::vertical(Val::Px(4.0)),
                    ..default()
                })
                .with_children(|tabs| {
                    for c in shown_cycles(&run) {
                        let name = cycle_name(c);
                        let open = cycle_open(&run, c);
                        let col = if c == cycle { GOLD } else if open { Color::WHITE } else { DIM };
                        let label = if open {
                            format!("{name} (Tiers {}-{})", map_tier(0, c), map_tier(ATLAS_PATH.len() - 1, c))
                        } else {
                            format!("{name} (locked)")
                        };
                        tabs.spawn((
                            Button,
                            WaypointAction::Cycle(c),
                            Node {
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(if c == cycle { ROW_HOT } else { ROW_HERE }),
                            BorderColor::all(col),
                        ))
                        .with_children(|t| {
                            t.spawn(hud::text_bundle(f, label, 13.0, col));
                        });
                    }
                });
            // Local mod (VISION 13.10): the list to scan on the left, the card to read on the right.
            panel
                .spawn(Node {
                    column_gap: Val::Px(16.0),
                    align_items: AlignItems::Stretch,
                    ..default()
                })
                .with_children(|cols| {
                    cols.spawn(Node {
                        width: Val::Px(270.0),
                        flex_shrink: 0.0,
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(5.0),
                        ..default()
                    })
                    .with_children(|list| {
                        let loadable = zones.0.as_ref();
                        for k in 0..ATLAS_PATH.len() {
                            let Some(i) = zone_of(k) else { continue };
                            if loadable.is_some_and(|l| !l.contains(&i)) {
                                continue;
                            }
                            map_row(list, f, &run, k, cycle, device.focus == Some(k));
                        }
                        // The Pinnacle (VISION 11.2) and the corruption toggle (VISION 8.19).
                        row(
                            list,
                            f,
                            WaypointAction::Pinnacle,
                            &format!("Pinnacle  (keys: {})", run.pinnacle_keys),
                            &format!("Tier {}  ·  the Twisted Champion", super::boss_twists::PINNACLE_TIER),
                            if run.pinnacle_keys > 0 { GOLD } else { DIM },
                            run.pinnacle_keys == 0,
                        );
                        row(
                            list,
                            f,
                            WaypointAction::Corrupt,
                            if device.corrupt {
                                "[x] Corrupt the next map"
                            } else {
                                "[ ] Corrupt the next map"
                            },
                            &format!(
                                "+1 modifier, +{:.0}% magic find",
                                super::enemies::CORRUPTION_MF * 100.0
                            ),
                            if device.corrupt { RED } else { DIM },
                            !device.corrupt,
                        );
                    });
                    cols.spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(6.0),
                            min_height: Val::Px(430.0),
                            padding: UiRect::all(Val::Px(14.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            ..default()
                        },
                        BackgroundColor(CARD),
                        BorderColor::all(EDGE),
                    ))
                    .with_children(|card| match device.focus {
                        Some(PINNACLE_FOCUS) => pinnacle_card(card, f, &run),
                        Some(k) => map_card(card, f, &run, &coll, &device, k),
                        None => {}
                    });
                });
            row(panel, f, WaypointAction::Close, "Close", "Esc or E", DIM, true);
        });
    });
}

/// Local mod (VISION 13.10): the focus that stands for the Pinnacle's card.
pub(super) const PINNACLE_FOCUS: usize = ATLAS_PATH.len();
const CARD: Color = Color::srgba(0.03, 0.02, 0.015, 0.6);
const EDGE: Color = Color::srgb(0.45, 0.36, 0.20);
const LEGEND: Color = Color::srgb(1.0, 0.502, 0.0);
const PALE_GOLD: Color = Color::srgb(0.95, 0.85, 0.55);

/// The map the device should show first: the first open map not yet cleared in `cycle`, else the
/// last open one.
pub(super) fn default_focus(run: &Run, cycle: usize, loadable: Option<&Vec<usize>>) -> Option<usize> {
    let ks: Vec<usize> = (0..ATLAS_PATH.len())
        .filter(|&k| zone_of(k).is_some_and(|i| loadable.is_none_or(|l| l.contains(&i))))
        .collect();
    ks.iter()
        .copied()
        .find(|&k| {
            map_open(run, k, cycle) && zone_of(k).is_some_and(|i| best_tier(run, i) < map_tier(k, cycle))
        })
        .or_else(|| ks.iter().copied().filter(|&k| map_open(run, k, cycle)).last())
        .or_else(|| ks.first().copied())
}

/// A map's state in `cycle`: the word for the list, the sentence for the card, and the colour.
fn map_state(run: &Run, k: usize, cycle: usize) -> (&'static str, String, Color) {
    let Some(i) = zone_of(k) else {
        return ("", String::new(), DIM);
    };
    let tier = map_tier(k, cycle);
    if best_tier(run, i) >= tier {
        ("Cleared", "Cleared".into(), GREEN)
    } else if map_open(run, k, cycle) {
        ("Open", "Open: the next map to clear".into(), GOLD)
    } else {
        ("Locked", format!("Locked: clear Tier {} first", tier - 1), RED)
    }
}

/// One compact row of the list: name and tier on the left, star pips and the state on the right.
fn map_row(list: &mut ChildSpawnerCommands, f: &Handle<Font>, run: &Run, k: usize, cycle: usize, focused: bool) {
    let Some(i) = zone_of(k) else { return };
    let open = map_open(run, k, cycle);
    let (word, _, color) = map_state(run, k, cycle);
    let earned = stars(run, i);
    list.spawn((
        Button,
        if open { WaypointAction::Map(k) } else { WaypointAction::Locked(k) },
        Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(if open { ROW } else { ROW_HERE }),
        BorderColor::all(if focused { GOLD } else { EDGE }),
    ))
    .with_children(|r| {
        r.spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(1.0),
            ..default()
        })
        .with_children(|c| {
            let name_col = if open { Color::WHITE } else { DIM };
            c.spawn(hud::text_bundle(f, format!("{}. {}", k + 1, data::MAPS[i].name), 14.5, name_col));
            c.spawn(hud::text_bundle(
                f,
                format!("Tier {}  ·  {}", map_tier(k, cycle), cycle_name(cycle)),
                11.0,
                DIM,
            ));
        });
        r.spawn(Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            row_gap: Val::Px(3.0),
            ..default()
        })
        .with_children(|c| {
            c.spawn(Node {
                column_gap: Val::Px(3.0),
                ..default()
            })
            .with_children(|p| {
                for s in 0..CYCLES.len() as u32 {
                    let on = s < earned;
                    p.spawn((
                        Node {
                            width: Val::Px(8.0),
                            height: Val::Px(8.0),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(if on { GOLD } else { Color::srgba(0.0, 0.0, 0.0, 0.3) }),
                        BorderColor::all(if on { GOLD } else { EDGE }),
                    ));
                }
            });
            c.spawn(hud::text_bundle(f, word, 11.0, color));
        });
    });
}

fn heading(card: &mut ChildSpawnerCommands, f: &Handle<Font>, s: &str) {
    card.spawn((
        Node {
            margin: UiRect::top(Val::Px(4.0)),
            ..default()
        },
        hud::text_bundle(f, s.to_string(), 10.5, ARCANE),
    ));
}

fn chip(row: &mut ChildSpawnerCommands, f: &Handle<Font>, s: &str, color: Color) {
    row.spawn((
        Node {
            padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(9.0)),
            ..default()
        },
        BackgroundColor(color.with_alpha(0.14)),
        BorderColor::all(color.with_alpha(0.8)),
    ))
    .with_children(|c| {
        c.spawn(hud::text_bundle(f, s.to_string(), 11.5, color));
    });
}

fn fact(row: &mut ChildSpawnerCommands, f: &Handle<Font>, caption: &str, value: String) {
    row.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            min_width: Val::Px(96.0),
            padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.04)),
        BorderColor::all(EDGE),
    ))
    .with_children(|c| {
        c.spawn(hud::text_bundle(f, caption.to_string(), 10.0, DIM));
        c.spawn(hud::text_bundle(f, value, 18.0, Color::WHITE));
    });
}

/// The detail card for map `k` in the device's cycle.
fn map_card(
    card: &mut ChildSpawnerCommands,
    f: &Handle<Font>,
    run: &Run,
    coll: &super::collection::Collection,
    device: &DeviceState,
    k: usize,
) {
    let Some(i) = zone_of(k) else { return };
    let cycle = device.cycle;
    let tier = map_tier(k, cycle);
    let open = map_open(run, k, cycle);
    let (_, state, scol) = map_state(run, k, cycle);
    card.spawn(hud::text_bundle(f, data::MAPS[i].name, 24.0, if open { GOLD } else { DIM }));
    card.spawn(hud::text_bundle(
        f,
        format!("Map {} of {}  ·  {}  ·  Tier {tier}", k + 1, ATLAS_PATH.len(), cycle_name(cycle)),
        13.0,
        Color::srgb(0.9, 0.88, 0.84),
    ));
    card.spawn(hud::text_bundle(f, state, 12.5, scol));
    // Modifier chips.
    card.spawn(Node {
        column_gap: Val::Px(5.0),
        row_gap: Val::Px(5.0),
        flex_wrap: FlexWrap::Wrap,
        margin: UiRect::vertical(Val::Px(3.0)),
        ..default()
    })
    .with_children(|chips| {
        let mods = super::enemies::tier_mods(tier);
        if mods.is_empty() {
            chip(chips, f, "No modifiers", DIM);
        }
        for m in mods {
            chip(chips, f, super::enemies::TIER_MODS[m].0, Color::srgb(1.0, 0.6, 0.25));
        }
        if device.corrupt {
            chip(chips, f, "Corrupted: +1 modifier", RED);
        }
    });
    // Facts.
    card.spawn(Node {
        column_gap: Val::Px(8.0),
        ..default()
    })
    .with_children(|facts| {
        fact(facts, f, "AREA LEVEL", super::balance::area_level(tier).to_string());
        fact(facts, f, "ITEM LEVEL", format!("+{}", 2 * (tier - 1)));
        fact(facts, f, "STARS", format!("{} / {}", stars(run, i), CYCLES.len()));
    });
    heading(card, f, "BOSS");
    for t in super::boss_twists::twists(k, cycle) {
        let (n, d) = super::boss_twists::TWISTS[t];
        card.spawn(hud::text_bundle(f, n, 13.5, Color::WHITE));
        card.spawn(hud::text_bundle(f, d, 11.5, DIM));
    }
    heading(card, f, "TREASURE");
    if let Some(list) = super::items::BOSS_UNIQUES.get(k) {
        for name in list {
            let found = coll.has(name);
            card.spawn(Node {
                column_gap: Val::Px(8.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                r.spawn((
                    Node {
                        width: Val::Px(30.0),
                        height: Val::Px(30.0),
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(if found { LEGEND } else { EDGE }),
                ))
                .with_children(|ic| {
                    if let Some(p) = super::items::unique_icon(name) {
                        let tint = if found { Color::WHITE } else { Color::srgb(0.45, 0.42, 0.4) };
                        ic.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            ImageNode::default(),
                            hud::UiArt::tinted(p, tint),
                        ));
                    }
                });
                r.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|c| {
                    let col = if found { LEGEND } else { LEGEND.with_alpha(0.65) };
                    c.spawn(hud::text_bundle(f, (*name).to_string(), 12.0, col));
                    let (note, ncol) = if found { ("found", GREEN) } else { ("not found yet", DIM) };
                    c.spawn(hud::text_bundle(f, note, 10.5, ncol));
                });
            });
        }
    }
    heading(card, f, "OBJECTIVE");
    let o = super::objectives::preview(k, cycle, run.town_visits);
    let o2 = super::objectives::preview_second(k, cycle, run.town_visits);
    for (n, o) in [(1, o), (2, o2)] {
        let Some((oname, odo)) = super::objectives::OBJECTIVES.get(usize::from(o).wrapping_sub(1)) else {
            continue;
        };
        let lead = if n == 2 { "Second: " } else { "" };
        card.spawn(hud::text_bundle(f, format!("{lead}{oname}"), 13.5, PALE_GOLD));
        card.spawn(hud::text_bundle(f, (*odo).to_string(), 11.5, DIM));
        card.spawn(hud::text_bundle(
            f,
            format!("Reward: {}", super::objectives::reward_text(o)),
            11.5,
            GREEN,
        ));
    }
    let hint = if open {
        "Click the map on the left to travel.".to_string()
    } else {
        format!("Clear Tier {} to open it.", tier - 1)
    };
    card.spawn((
        Node {
            margin: UiRect::top(Val::Px(6.0)),
            ..default()
        },
        hud::text_bundle(f, hint, 11.0, DIM),
    ));
}

/// The Pinnacle's card (VISION 11.2).
fn pinnacle_card(card: &mut ChildSpawnerCommands, f: &Handle<Font>, run: &Run) {
    card.spawn(hud::text_bundle(f, "Pinnacle: the Twisted Champion", 22.0, GOLD));
    card.spawn(hud::text_bundle(
        f,
        format!(
            "Gurubashi Arena  ·  Tier {}  ·  no packs",
            super::boss_twists::PINNACLE_TIER
        ),
        13.0,
        Color::srgb(0.9, 0.88, 0.84),
    ));
    let (keys, kcol) = if run.pinnacle_keys > 0 {
        (format!("Keys: {}. Click the row to spend one.", run.pinnacle_keys), GOLD)
    } else {
        ("No key: keys drop from Silithus in Hell or later.".to_string(), RED)
    };
    card.spawn(hud::text_bundle(f, keys, 12.5, kcol));
    heading(card, f, "BOSS");
    card.spawn(hud::text_bundle(f, "All six twists", 13.5, Color::WHITE));
    card.spawn(hud::text_bundle(
        f,
        "one after another as its life falls: adds, bombs, mending, venom, eruptions, burrows",
        11.5,
        DIM,
    ));
    heading(card, f, "TREASURE");
    card.spawn(hud::text_bundle(
        f,
        "Two signature uniques. The first comes from the map whose twist you beat fastest.",
        11.5,
        LEGEND,
    ));
    if run.pinnacle_wins > 0 {
        heading(card, f, "RECORD");
        card.spawn(hud::text_bundle(f, format!("Won {} times.", run.pinnacle_wins), 12.5, GREEN));
    }
}

fn row(
    panel: &mut ChildSpawnerCommands,
    f: &Handle<Font>,
    action: WaypointAction,
    title: &str,
    sub: &str,
    color: Color,
    quiet: bool,
) {
    panel
        .spawn((
            Button,
            Node {
                flex_direction: FlexDirection::Column,
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(if quiet { ROW_HERE } else { ROW }),
            BorderColor::all(Color::srgb(0.45, 0.36, 0.20)),
            action,
        ))
        .with_children(|r| {
            r.spawn(hud::text_bundle(f, title.to_string(), 15.0, color));
            r.spawn(hud::text_bundle(f, sub.to_string(), 11.5, DIM));
        });
}

/// Hover glow on the rows.
pub(super) fn waypoint_hover(
    mut rows: Query<(&Interaction, &WaypointAction, &mut BackgroundColor), Changed<Interaction>>,
    mut device: ResMut<DeviceState>,
) {
    for (i, a, mut bg) in &mut rows {
        // Local mod (VISION 13.10): hovering a map (or the Pinnacle) shows its card.
        if *i == Interaction::Hovered {
            let focus = match a {
                WaypointAction::Map(k) | WaypointAction::Locked(k) => Some(*k),
                WaypointAction::Pinnacle => Some(PINNACLE_FOCUS),
                _ => None,
            };
            if focus.is_some() && device.focus != focus {
                device.focus = focus;
            }
        }
        if matches!(a, WaypointAction::Cycle(_)) {
            continue;
        }
        bg.0 = match (i, a) {
            (Interaction::None, WaypointAction::Close | WaypointAction::Locked(_)) => ROW_HERE,
            (Interaction::None, _) => ROW,
            _ => ROW_HOT,
        };
    }
}

/// The road's leftovers: monsters, corpses, drops and the exit portal.
type RoadThings = Or<(With<Enemy>, With<Dying>, With<Gem>, With<GroundItem>, With<ExitPortal>)>;

fn clear_road(
    commands: &mut Commands,
    run: &mut Run,
    spawner: &mut super::enemies::Spawner,
    road: &Query<Entity, RoadThings>,
) {
    spawner.clear_camps();
    for e in road {
        commands.entity(e).despawn();
    }
    run.road_seeded = false;
    run.road_boss_slain = false;
    // Local mod (VISION 11.2): leaving the Pinnacle forfeits it (and its way back).
    if run.pinnacle {
        run.pinnacle = false;
        run.return_point = None;
    }
    run.key_map = false;
}

#[allow(clippy::too_many_arguments)]
pub(super) fn waypoint_clicks(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mouse: Res<ButtonInput<MouseButton>>,
    (mut run, mut rng): (ResMut<Run>, ResMut<Rng>),
    mut device: ResMut<DeviceState>,
    mut selection: ResMut<Selection>,
    layouts: Res<ZoneLayouts>,
    mut spawner: ResMut<super::enemies::Spawner>,
    world: WorldPoint,
    collision: WorldCollision,
    mut hero_q: Query<(&mut Transform, &mut Hero)>,
    actions: Query<(&Interaction, &WaypointAction)>,
    road: Query<Entity, RoadThings>,
) {
    if *phase.get() != Phase::Waypoint || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some((_, &action)) = actions.iter().find(|(i, _)| **i != Interaction::None) else {
        return;
    };
    let stage = selection.stage.min(data::MAPS.len() - 1);
    // Local mod (VISION 11.2): a Pinnacle Key opens Gurubashi Arena as the Pinnacle.
    let mut pinnacle_now = false;
    let action = match action {
        WaypointAction::Pinnacle if run.pinnacle_keys == 0 => {
            run.banner = Some(("Clear Silithus in Hell (or later) to earn a Pinnacle Key.".into(), 3.0));
            run.version += 1;
            return;
        }
        WaypointAction::Pinnacle => {
            run.pinnacle_keys -= 1;
            pinnacle_now = true;
            WaypointAction::Map(super::boss_twists::PINNACLE_MAP)
        }
        a => a,
    };
    match action {
        WaypointAction::Pinnacle => {}
        WaypointAction::Close => next.set(Phase::Playing),
        WaypointAction::Corrupt => {
            device.corrupt = !device.corrupt;
            run.version += 1;
        }
        WaypointAction::Cycle(c) => {
            if cycle_open(&run, c) {
                device.cycle = c;
            } else {
                run.banner = Some((
                    format!("{} opens once all six {} maps are cleared.", cycle_name(c), cycle_name(c - 1)),
                    2.5,
                ));
            }
            run.version += 1;
        }
        WaypointAction::Locked(k) => {
            let tier = map_tier(k, device.cycle);
            run.banner = Some((format!("Locked: clear a Tier {} map first.", tier - 1), 2.5));
            run.version += 1;
        }
        WaypointAction::Return => {
            let Some(back) = run.return_point else { return };
            let target = run.return_stage.min(data::MAPS.len() - 1);
            run.area = AreaMode::Road { tier: run.tier };
            if target == stage {
                // Same zone: the portal takes the hero straight there (with the road as it
                // stands, or planned afresh after a restart).
                let Ok((mut tf, mut hm)) = hero_q.single_mut() else { return };
                if run.road_seeded {
                    super::town::enter_road(&mut run, stage, &layouts, &mut tf, &mut hm, &world, &collision);
                } else {
                    run.return_point = None;
                    super::town::teleport_hero(&mut tf, &mut hm, back, &world, &collision);
                    run.banner = Some(("Back where you left the road.".into(), 3.0));
                }
            } else {
                // Another zone: load it and land on the spot; its road is planned afresh.
                clear_road(&mut commands, &mut run, &mut spawner, &road);
                run.return_point = None;
                run.pending_return = Some(back);
                run.area = AreaMode::Road { tier: run.tier };
                selection.stage = target;
                selection.version += 1;
                run.banner = Some((format!("Back to {}...", data::MAPS[target].name), 3.0));
            }
            run.version += 1;
            next.set(Phase::Playing);
        }
        WaypointAction::Map(k) => {
            let Some(i) = zone_of(k) else { return };
            let tier = map_tier(k, device.cycle);
            clear_road(&mut commands, &mut run, &mut spawner, &road);
            run.return_point = None;
            run.pending_return = None;
            run.tier = tier;
            run.map_started = run.elapsed;
            run.map_kills = run.kills;
            // Local mod (VISION 11.1): every opened map rolls an objective.
            let o = super::objectives::preview(k, device.cycle, run.town_visits);
            let o2 = super::objectives::preview_second(k, device.cycle, run.town_visits);
            super::objectives::start(&mut run, o, o2);
            // Local mod (VISION 11.2): the Pinnacle (no packs, no objective, its own tier), and
            // whether this boss earns a key.
            run.pinnacle = pinnacle_now;
            run.pinnacle_phase = 0;
            run.pinnacle_since = 0.0;
            run.pinnacle_best = (0, 0.0);
            run.key_map = !pinnacle_now && super::boss_twists::earns_key(k, device.cycle);
            if pinnacle_now {
                run.tier = super::boss_twists::PINNACLE_TIER;
                run.objective = 0;
                run.objective2 = 0;
            }
            let tier = run.tier;
            // A corruption adds one modifier the tier does not already roll.
            run.corruption = None;
            if device.corrupt {
                let have = super::enemies::tier_mods(tier);
                let free: Vec<usize> =
                    (0..super::enemies::TIER_MODS.len()).filter(|m| !have.contains(m)).collect();
                if !free.is_empty() {
                    run.corruption = Some(free[rng.index(free.len())] as u8);
                }
                device.corrupt = false;
            }
            run.area = AreaMode::Road { tier };
            if i == stage {
                let Ok((mut tf, mut hm)) = hero_q.single_mut() else { return };
                super::town::enter_road(&mut run, stage, &layouts, &mut tf, &mut hm, &world, &collision);
            } else {
                selection.stage = i;
                selection.version += 1;
                run.banner = Some((
                    format!("{} {} - Tier {tier}: follow the road, slay the boss.", cycle_name(device.cycle), data::MAPS[i].name),
                    4.0,
                ));
            }
            run.version += 1;
            next.set(Phase::Playing);
        }
    }
}

/// Recall, death and a finished map outside the hub zone ask to go home: clear the road and load
/// Goldshire. A pending return spot is forgotten once the hero has landed on it.
pub(super) fn go_home(
    mut commands: Commands,
    mut run: ResMut<Run>,
    mut selection: ResMut<Selection>,
    mut spawner: ResMut<super::enemies::Spawner>,
    road: Query<Entity, RoadThings>,
    hero: Query<&Transform, With<Hero>>,
) {
    if run.go_home {
        run.go_home = false;
        clear_road(&mut commands, &mut run, &mut spawner, &road);
        selection.stage = super::town::hub_stage();
        selection.version += 1;
    }
    if let Some(p) = run.pending_return {
        let landed = hero.single().is_ok_and(|t| flat(t.translation - p).length() < 6.0);
        if landed || matches!(run.area, AreaMode::Town) {
            run.pending_return = None;
        }
    }
}

/// `m:ss` for a span of seconds.
pub(super) fn clock(secs: f32) -> String {
    let s = secs.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

/// Gold for the first clear of a map at a tier.
pub(super) fn first_clear_gold(tier: u32) -> u32 {
    50 * tier.max(1)
}

/// Record a fallen road boss and the zone the hero stands in; pay out new stars (one passive
/// point each; magic find is read from the star count in `Run::stats`). The first clear of a
/// map at a tier pays a bonus: boss-grade treasure at the hero's feet and gold (VISION 8.20).
pub(super) fn track_atlas(
    selection: Res<Selection>,
    mut run: ResMut<Run>,
    mut loot: MessageWriter<Loot>,
    hero: Query<&Transform, With<Hero>>,
) {
    let stage = selection.stage.min(data::MAPS.len() - 1);
    if run.zone_best.len() < data::MAPS.len() {
        run.zone_best.resize(data::MAPS.len(), 0);
    }
    let bit = 1u32 << stage.min(31);
    if run.zones_seen & bit == 0 && run.level > 0 {
        run.zones_seen |= bit;
    }
    if run.road_boss_slain && run.zone_best[stage] < run.tier {
        run.zone_best[stage] = run.tier;
        let gold = first_clear_gold(run.tier);
        run.gold += gold;
        if let Ok(tf) = hero.single() {
            loot.write(Loot {
                pos: tf.translation + Vec3::X * 1.5,
                xp: 0,
                boss: true,
                area_boss: false,
                champion: true,
                volatile: 0.0,
            });
        }
        run.banner = Some((
            format!(
                "First clear of {} Tier {}! Bonus treasure and {gold} gold.",
                data::MAPS[stage].name,
                run.tier
            ),
            4.0,
        ));
        run.version += 1;
    }
    let total = total_stars(&run);
    if total > run.stars_claimed {
        let new = total - run.stars_claimed;
        run.stars_claimed = total;
        run.points += new;
        run.version += 1;
        run.banner = Some((
            format!(
                "Atlas star! {} now has {}/3. +{new} passive point, +1% magic find.",
                data::MAPS[stage].name,
                stars(&run, stage)
            ),
            4.0,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn torment_goes_on_forever() {
        assert_eq!(cycle_name(2), "Hell");
        assert_eq!(cycle_name(3), "Torment I");
        assert_eq!(cycle_name(6), "Torment IV");
        assert_eq!(cycle_name(16), "Torment XIV");
        assert_eq!(map_tier(0, 3), 19);
        let mut run = Run::default();
        run.zone_best = vec![0; data::MAPS.len()];
        run.zone_best[zone_of(5).unwrap()] = 18;
        assert!(cycle_open(&run, 3) && !cycle_open(&run, 4));
        assert_eq!(shown_cycles(&run), vec![0, 1, 2, 3, 4]);
        run.zone_best[zone_of(5).unwrap()] = 60;
        assert_eq!(shown_cycles(&run), vec![0, 1, 2, 10, 11]);
        assert!(stars(&run, zone_of(5).unwrap()) <= 3, "stars stop at Hell");
    }

    #[test]
    fn clear_summary_helpers() {
        assert_eq!(clock(392.7), "6:32");
        assert_eq!(clock(-3.0), "0:00");
        assert!(first_clear_gold(18) > first_clear_gold(1));
    }

    #[test]
    fn the_device_opens_on_the_next_map_to_clear() {
        let mut run = Run::default();
        run.zone_best = vec![0; data::MAPS.len()];
        assert_eq!(default_focus(&run, 0, None), Some(0), "a new hero sees Elwynn");
        run.zone_best[zone_of(0).unwrap()] = map_tier(0, 0);
        assert_eq!(default_focus(&run, 0, None), Some(1), "then Westfall");
        for k in 0..ATLAS_PATH.len() {
            run.zone_best[zone_of(k).unwrap()] = map_tier(k, 0);
        }
        assert_eq!(default_focus(&run, 0, None), Some(5), "all Normal cleared: the last one");
        assert_eq!(default_focus(&run, 1, None), Some(0), "Nightmare starts again at Elwynn");
        // A zone missing from the data is never focused.
        let only: Vec<usize> = vec![zone_of(2).unwrap()];
        assert_eq!(default_focus(&run, 1, Some(&only)), Some(2));
    }

    #[test]
    fn maps_open_in_order_and_cycles_follow() {
        let mut run = Run::default();
        run.zone_best = vec![0; data::MAPS.len()];
        assert!(map_open(&run, 0, 0), "Elwynn is always open");
        assert!(!map_open(&run, 1, 0));
        assert!(!cycle_open(&run, 1));
        let elwynn = zone_of(0).unwrap();
        run.zone_best[elwynn] = map_tier(0, 0);
        assert!(map_open(&run, 1, 0), "clearing Elwynn opens Westfall");
        assert!(!map_open(&run, 2, 0));
        let silithus = zone_of(5).unwrap();
        run.zone_best[silithus] = map_tier(5, 0);
        assert!(cycle_open(&run, 1), "all six Normal maps open Nightmare");
        assert!(map_open(&run, 0, 1));
        assert_eq!(map_tier(0, 1), 7);
        assert_eq!(map_tier(5, 2), 18);
        assert_eq!(stars(&run, elwynn), 1);
        run.zone_best[elwynn] = map_tier(0, 2);
        assert_eq!(stars(&run, elwynn), 3);
    }
}
