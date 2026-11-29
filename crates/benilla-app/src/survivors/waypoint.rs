//! Local mod: the Map Portal's waypoint screen (VISION.md §8.5). `E` at the portal opens a list:
//! the road of this zone (or "return to where you left", §8.6), the next tier once the boss is
//! down, and every other zone whose tiles are in the Data folder. Picking a zone travels there
//! (the loading screen rises) and drops the hero in that zone's town.

use benilla_world::collision::WorldCollision;
use benilla_world::world_point::WorldPoint;
use bevy::prelude::*;

use super::data;
use super::enemies::{Dying, Enemy, Gem};
use super::hero::Hero;
use super::hud::{self, HudFont};
use super::items::GroundItem;
use super::layout::ZoneLayouts;
use super::town::{ExitPortal, MerchantStock};
use super::{AreaMode, Phase, Rng, Run, Selection};

const PANEL: Color = Color::srgba(0.07, 0.045, 0.03, 0.97);
const ROW: Color = Color::srgba(0.16, 0.09, 0.05, 0.95);
const ROW_HOT: Color = Color::srgba(0.32, 0.17, 0.08, 0.98);
const ROW_HERE: Color = Color::srgba(0.10, 0.08, 0.05, 0.90);
const GOLD: Color = Color::srgb(1.0, 0.84, 0.35);
const ARCANE: Color = Color::srgb(0.55, 0.75, 1.0);
const DIM: Color = Color::srgb(0.70, 0.66, 0.58);
const GREEN: Color = Color::srgb(0.45, 1.0, 0.45);

#[derive(Component)]
pub(super) struct WaypointRoot;
#[derive(Component)]
pub(super) struct WaypointBody;

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum WaypointAction {
    /// This zone's road: the return point if one is stored, else the start (next tier if the
    /// boss has fallen).
    Road,
    /// Travel to another zone's town.
    Zone(usize),
    /// A zone the atlas has not opened yet.
    Locked(usize),
    Close,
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

/// What the road row says: where it goes.
pub(super) fn road_label(run: &Run, stage: usize) -> (String, String) {
    let name = data::MAPS[stage].name;
    if run.road_boss_slain {
        (
            format!("Onward: {name}, Tier {}", run.tier + 1),
            "The boss is slain. A new road, harder monsters, better loot.".into(),
        )
    } else if run.return_point.is_some() && run.road_seeded {
        (
            format!("Return to where you left {name} (Tier {})", run.tier),
            "The groups you cleared stay cleared.".into(),
        )
    } else {
        (
            format!("Enter the road: {name}, Tier {}", run.tier),
            "Follow the road and slay the boss at its end.".into(),
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_waypoints(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    selection: Res<Selection>,
    zones: Res<ZoneList>,
    font: Option<Res<HudFont>>,
    mut root: Query<(&mut Visibility, &mut Node), With<WaypointRoot>>,
    body: Query<Entity, With<WaypointBody>>,
    mut built: Local<Option<(u32, usize, bool)>>,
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
        *built = None;
        return;
    }
    let stage = selection.stage.min(data::MAPS.len() - 1);
    let stamp = (run.version, stage, zones.0.is_some());
    if *built == Some(stamp) {
        return;
    }
    let (Some(font), Ok(body)) = (font, body.single()) else {
        return;
    };
    *built = Some(stamp);
    let f = &font.0;
    let others: Vec<usize> = zones
        .0
        .clone()
        .unwrap_or_else(|| vec![stage])
        .into_iter()
        .filter(|&i| i != stage)
        .collect();
    let (road_title, road_sub) = road_label(&run, stage);

    commands.entity(body).despawn_related::<Children>();
    commands.entity(body).with_children(|b| {
        b.spawn((
            Node {
                width: Val::Px(620.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                padding: UiRect::all(Val::Px(18.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(ARCANE),
        ))
        .with_children(|panel| {
            panel.spawn(hud::text_bundle(f, "Waypoints", 22.0, ARCANE));
            panel.spawn(hud::text_bundle(
                f,
                format!(
                    "You stand in {}. The portal hums, ready to carry you.",
                    data::MAPS[stage].zone
                ),
                13.0,
                DIM,
            ));
            section(panel, f, "THIS ZONE");
            row(panel, f, WaypointAction::Road, &road_title, &road_sub, GREEN, false);
            section(panel, f, "TRAVEL");
            if others.is_empty() {
                panel.spawn(hud::text_bundle(
                    f,
                    "No other zone is in the Data folder.",
                    13.0,
                    DIM,
                ));
            }
            for i in others {
                let m = &data::MAPS[i];
                let atlas = format!(
                    "best Tier {}  -  stars {}/3",
                    best_tier(&run, i),
                    stars(&run, i)
                );
                match unlock(&run, i) {
                    Ok(()) => row(
                        panel,
                        f,
                        WaypointAction::Zone(i),
                        m.name,
                        &format!("{}  -  {atlas}  -  Tier {} monsters", m.zone, run.tier),
                        GOLD,
                        false,
                    ),
                    Err(why) => row(panel, f, WaypointAction::Locked(i), m.name, &why, DIM, true),
                }
            }
            panel.spawn(hud::text_bundle(
                f,
                format!(
                    "Atlas: {} stars. Each star: +1 passive point, +1% magic find (bosses at Tier 3, 6, 9).",
                    total_stars(&run)
                ),
                11.5,
                ARCANE,
            ));
            row(
                panel,
                f,
                WaypointAction::Close,
                "Close",
                "Esc or E",
                DIM,
                true,
            );
        });
    });
}

fn section(panel: &mut ChildSpawnerCommands, f: &Handle<Font>, label: &str) {
    panel.spawn((
        Node {
            margin: UiRect::top(Val::Px(6.0)),
            ..default()
        },
        hud::text_bundle(f, label, 11.0, DIM),
    ));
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
                padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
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
) {
    for (i, a, mut bg) in &mut rows {
        bg.0 = match (i, a) {
            (Interaction::None, WaypointAction::Close | WaypointAction::Locked(_)) => ROW_HERE,
            (Interaction::None, _) => ROW,
            _ => ROW_HOT,
        };
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn waypoint_clicks(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    mut selection: ResMut<Selection>,
    layouts: Res<ZoneLayouts>,
    mut merchant: ResMut<MerchantStock>,
    mut spawner: ResMut<super::enemies::Spawner>,
    world: WorldPoint,
    collision: WorldCollision,
    mut hero_q: Query<(&mut Transform, &mut Hero)>,
    actions: Query<(&Interaction, &WaypointAction)>,
    road_things: Query<
        Entity,
        Or<(With<Enemy>, With<Dying>, With<Gem>, With<GroundItem>, With<ExitPortal>)>,
    >,
) {
    if *phase.get() != Phase::Waypoint || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some((_, &action)) = actions.iter().find(|(i, _)| **i != Interaction::None) else {
        return;
    };
    let stage = selection.stage.min(data::MAPS.len() - 1);
    let road: Vec<Entity> = road_things.iter().collect();
    match action {
        WaypointAction::Close => next.set(Phase::Playing),
        WaypointAction::Locked(i) => {
            if let Err(why) = unlock(&run, i) {
                run.banner = Some((why, 2.5));
                run.version += 1;
            }
        }
        WaypointAction::Road => {
            let Ok((mut tf, mut hm)) = hero_q.single_mut() else { return };
            super::town::advance_tier_if_done(
                &mut commands,
                &mut run,
                &mut rng,
                &mut merchant,
                &mut spawner,
                &road,
            );
            super::town::enter_road(&mut run, stage, &layouts, &mut tf, &mut hm, &world, &collision);
            next.set(Phase::Playing);
        }
        WaypointAction::Zone(i) => {
            // A new zone starts its road afresh; the tier (the character's progress) carries over.
            spawner.clear_camps();
            for &e in &road {
                commands.entity(e).despawn();
            }
            run.road_seeded = false;
            run.road_boss_slain = false;
            run.return_point = None;
            run.area = AreaMode::Town;
            selection.stage = i;
            selection.map = i;
            selection.version += 1;
            run.banner = Some((format!("Travelling to {}...", data::MAPS[i].name), 3.0));
            run.version += 1;
            next.set(Phase::Playing);
        }
    }
}

// ---- Local mod (VISION 8.13): the Atlas of Roads ----

/// The campaign path through the zones that load, by map name: each unlocks when the one before
/// it has had its tier-2 boss killed.
pub(super) const ATLAS_PATH: [&str; 6] = [
    "Elwynn Forest",
    "Westfall",
    "Duskwood",
    "Gurubashi Arena",
    "Fire Plume Ridge",
    "Gates of Ahn'Qiraj",
];
/// Boss tiers that earn a completion star in a zone.
pub(super) const STAR_TIERS: [u32; 3] = [3, 6, 9];
/// The tier of the previous zone's boss that opens the next zone.
const UNLOCK_TIER: u32 = 2;

/// The highest tier whose boss fell in map `i` (0 for none).
pub(super) fn best_tier(run: &Run, i: usize) -> u32 {
    run.zone_best.get(i).copied().unwrap_or(0)
}

/// Stars earned in map `i`.
pub(super) fn stars(run: &Run, i: usize) -> u32 {
    let best = best_tier(run, i);
    STAR_TIERS.iter().filter(|&&t| best >= t).count() as u32
}

/// Stars across every zone.
pub(super) fn total_stars(run: &Run) -> u32 {
    (0..data::MAPS.len()).map(|i| stars(run, i)).sum()
}

/// Whether map `i` is open: a zone already visited, the first on the path, a zone off the path,
/// or the next one after a zone whose tier-2 boss fell. Returns the reason when locked.
pub(super) fn unlock(run: &Run, i: usize) -> Result<(), String> {
    if run.zones_seen & (1u32 << i.min(31)) != 0 {
        return Ok(());
    }
    let name = data::MAPS[i].name;
    let Some(k) = ATLAS_PATH.iter().position(|n| *n == name) else {
        return Ok(());
    };
    if k == 0 {
        return Ok(());
    }
    let prev = ATLAS_PATH[k - 1];
    let prev_i = data::MAPS.iter().position(|m| m.name == prev);
    match prev_i {
        Some(p) if best_tier(run, p) >= UNLOCK_TIER => Ok(()),
        Some(_) => Err(format!("Locked: slay {prev}'s Tier {UNLOCK_TIER} boss")),
        None => Ok(()),
    }
}

/// Record a fallen road boss and the zone the hero stands in; pay out new stars (one passive
/// point each; magic find is read from the star count in `Run::stats`).
pub(super) fn track_atlas(selection: Res<Selection>, mut run: ResMut<Run>) {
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

    fn idx(name: &str) -> usize {
        data::MAPS.iter().position(|m| m.name == name).expect(name)
    }

    #[test]
    fn atlas_unlocks_follow_the_path_and_stars_count() {
        let mut run = Run::default();
        let (elwynn, westfall, duskwood) = (idx("Elwynn Forest"), idx("Westfall"), idx("Duskwood"));
        run.zone_best = vec![0; data::MAPS.len()];
        assert!(unlock(&run, elwynn).is_ok());
        assert!(unlock(&run, westfall).is_err());
        run.zone_best[elwynn] = 2;
        assert!(unlock(&run, westfall).is_ok());
        assert!(unlock(&run, duskwood).is_err());
        run.zones_seen |= 1 << duskwood;
        assert!(unlock(&run, duskwood).is_ok(), "a visited zone stays open");
        run.zone_best[elwynn] = 7;
        assert_eq!(stars(&run, elwynn), 2);
        assert_eq!(total_stars(&run), 2);
    }

    #[test]
    fn road_row_names_where_it_goes() {
        let mut run = Run::default();
        run.tier = 3;
        assert!(road_label(&run, 0).0.starts_with("Enter the road"));
        run.road_seeded = true;
        run.return_point = Some(Vec3::ZERO);
        assert!(road_label(&run, 0).0.starts_with("Return to where you left"));
        run.road_boss_slain = true;
        assert!(road_label(&run, 0).0.contains("Tier 4"), "{}", road_label(&run, 0).0);
    }
}
