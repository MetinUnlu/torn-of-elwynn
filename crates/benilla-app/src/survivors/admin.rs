//! Local mod: Dev/Admin panel (`F1`). Lets the developer inspect and grant any gear item (in
//! any quality) or class skill, level up, add passive points, toggle god mode, adjust live and
//! spawned monster levels, respawn camps or bosses, drop a test loot pack, and hot-reload zone
//! layouts from disk.

use bevy::prelude::*;

use super::cards::Rarity;
use super::data;
use super::enemies::{self, Dying, Enemy, GemKind};
use super::hero::{self, Hero};
use super::hud::{self, HudFont, SpellIcon, TipFor, UiArt};
use super::items::{self, Item, Slot};
use super::layout::ZoneLayouts;
use super::{Phase, Rng, Run, Selection};
use crate::net::ObjectStore;

const EDGE: Color = Color::srgb(0.55, 0.45, 0.25);
const EMPTY_EDGE: Color = Color::srgb(0.32, 0.26, 0.18);
const PANEL: Color = Color::srgba(0.07, 0.045, 0.03, 0.97);
const BTN_BG: Color = Color::srgba(0.16, 0.09, 0.05, 0.95);
const BTN_HOT: Color = Color::srgba(0.32, 0.17, 0.08, 0.98);
const WELL: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);
const GREEN: Color = Color::srgb(0.12, 1.0, 0.0);

#[derive(Component)]
pub(super) struct AdminRoot;

#[derive(Component)]
pub(super) struct AdminBody;

#[derive(Resource)]
pub(super) struct AdminState {
    pub rarity: Rarity,
    pub version: u32,
}

impl Default for AdminState {
    fn default() -> Self {
        Self {
            rarity: Rarity::Rare,
            version: 0,
        }
    }
}

#[derive(Component, Clone, Copy)]
pub(super) enum AdminAction {
    LevelUp(u32),
    AddPoints(u32),
    FullHeal,
    AddGold(u32),
    ToggleGodMode,
    TeleportTown,
    EnterRoad,
    SpawnExitPortal,
    MonsterLevelDelta(i32),
    MonsterLevelReset,
    RespawnCamps,
    KillAll,
    SpawnBoss,
    ReloadLayout,
    DropLootPack,
    GiveSupportGems,
    /// Local mod (VISION 12.1): the hero's class tier set, all four pieces into the bag.
    GiveClassSet,
    SetRarity(Rarity),
    GiveGear(Slot, usize),
    GiveSkill(&'static str),
}

pub(super) fn setup_admin(mut commands: Commands) {
    commands
        .spawn((
            AdminRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: Val::Px(8.0),
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
            GlobalZIndex(430),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                AdminBody,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(8.0),
                    ..default()
                },
            ));
        });
}

/// `F1` toggles the Dev/Admin panel; `Esc` closes it.
pub(super) fn admin_keys(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
) {
    let f1 = keys.just_pressed(KeyCode::F1);
    match phase.get() {
        Phase::Playing | Phase::Character if f1 => next.set(Phase::Admin),
        Phase::Admin if f1 || keys.just_pressed(KeyCode::Escape) => {
            next.set(Phase::Playing);
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn admin_clicks(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    mut presses: Query<
        (&Interaction, &AdminAction, &mut BackgroundColor),
        Changed<Interaction>,
    >,
    mut state: (
        ResMut<Run>,
        ResMut<Rng>,
        ResMut<AdminState>,
        Res<Selection>,
        ResMut<enemies::Spawner>,
        ResMut<ZoneLayouts>,
        Option<Res<crate::ui_action::Spells>>,
    ),
    world_q: (
        benilla_world::world_point::WorldPoint,
        benilla_world::collision::WorldCollision,
    ),
    mut queries: ParamSet<(
        Query<(&mut Transform, &mut Hero)>,
        Query<(&mut Enemy, &mut ObjectStore)>,
        Query<Entity, Or<(With<Enemy>, With<Dying>)>>,
    )>,
) {
    if *phase.get() != Phase::Admin {
        return;
    }
    let mut clicked: Option<AdminAction> = None;
    for (interaction, action, mut bg) in &mut presses {
        match interaction {
            Interaction::Hovered => bg.0 = BTN_HOT,
            Interaction::None => bg.0 = BTN_BG,
            Interaction::Pressed => {
                bg.0 = BTN_HOT;
                clicked = Some(*action);
            }
        }
    }
    let Some(action) = clicked else {
        return;
    };
    let (ref mut run, ref mut rng, ref mut admin, ref selection, ref mut spawner, ref mut layouts, ref spells) =
        state;
    let (ref world, ref collision) = world_q;

    let mut banner: Option<String> = None;
    match action {
        AdminAction::LevelUp(n) => {
            run.grant_levels(n);
            return;
        }
        AdminAction::AddPoints(n) => {
            run.points += n;
            banner = Some(format!("+{n} passive points"));
        }
        AdminAction::FullHeal => {
            run.hp = run.stats().max_hp;
            banner = Some("Restored full health".into());
        }
        AdminAction::AddGold(g) => {
            run.gold += g;
            banner = Some(format!("+{g} gold"));
        }
        AdminAction::ToggleGodMode => {
            run.god_mode = !run.god_mode;
            banner = Some(format!(
                "God mode {}",
                if run.god_mode { "ON" } else { "OFF" }
            ));
        }
        AdminAction::TeleportTown => {
            let stage = selection.stage.min(data::MAPS.len() - 1);
            if let Ok((mut tf, mut hm)) = queries.p0().single_mut() {
                super::town::recall_to_town(run, stage, layouts, &mut tf, &mut hm, world, collision);
            }
            banner = Some("Teleported to Town Sanctuary".into());
        }
        AdminAction::EnterRoad => {
            let stage = selection.stage.min(data::MAPS.len() - 1);
            if let Ok((mut tf, mut hm)) = queries.p0().single_mut() {
                super::town::enter_road(run, stage, layouts, &mut tf, &mut hm, world, collision);
            }
            return;
        }
        AdminAction::SpawnExitPortal => {
            run.area = super::AreaMode::Road { tier: run.tier };
            run.road_boss_slain = true;
            banner = Some("Exit Portal opened at the Boss Clearing".into());
        }
        AdminAction::MonsterLevelDelta(delta) => {
            run.monster_level_offset = (run.monster_level_offset + delta).clamp(-20, 40);
            let mut eq = queries.p1();
            enemies::rescale_live_enemies(run, &mut eq);
            banner = Some(format!(
                "Monster level offset: {:+}",
                run.monster_level_offset
            ));
        }
        AdminAction::MonsterLevelReset => {
            run.monster_level_offset = 0;
            let mut eq = queries.p1();
            enemies::rescale_live_enemies(run, &mut eq);
            banner = Some("Monster level offset reset to +0".into());
        }
        AdminAction::RespawnCamps => {
            for e in &queries.p2() {
                commands.entity(e).despawn();
            }
            spawner.clear_camps();
            run.road_seeded = false;
            run.road_boss_slain = false;
            banner = Some("Road packs cleared — fresh packs spawn on resume".into());
        }
        AdminAction::KillAll => {
            let mut count = 0u32;
            for e in &queries.p2() {
                commands.entity(e).despawn();
                count += 1;
            }
            spawner.clear_camps();
            banner = Some(format!("Despawned {count} monsters"));
        }
        AdminAction::SpawnBoss => {
            spawner.request_boss();
            banner = Some("Boss camp queued on resume".into());
        }
        AdminAction::ReloadLayout => {
            let props = layouts.reload_from_disk();
            banner = Some(format!("Reloaded zone layouts ({props} custom props)"));
        }
        AdminAction::DropLootPack => {
            let h_pose = queries
                .p0()
                .single()
                .ok()
                .map(|(tf, _)| (tf.translation, tf.rotation * Vec3::NEG_Z));
            if let Some((pos, fwd)) = h_pose {
                let fwd = super::units::flat(fwd).normalize_or(Vec3::NEG_Z);
                let right = Vec3::new(-fwd.z, 0.0, fwd.x);
                let spot = pos + fwd * 3.5;
                let y = hero::surface_height_near(collision, world, spot, pos.y);
                let gear = items::roll_gear(rng, run.elapsed, true);
                items::spawn_ground(
                    &mut commands,
                    run.guid(),
                    Vec3::new(spot.x - right.x * 1.2, y, spot.z - right.z * 1.2),
                    gear,
                );
                let pool = run.class.pool;
                if !pool.is_empty() {
                    let key = pool[rng.index(pool.len())];
                    items::spawn_ground(
                        &mut commands,
                        run.guid(),
                        Vec3::new(spot.x + right.x * 1.2, y, spot.z + right.z * 1.2),
                        Item::skill(key, 1),
                    );
                }
                enemies::spawn_gem(
                    &mut commands,
                    run.guid(),
                    Vec3::new(spot.x, y, spot.z),
                    GemKind::Gold(50),
                );
                banner = Some("Dropped test loot pack ahead of hero".into());
            }
        }
        AdminAction::GiveSupportGems => {
            let mut added = 0u32;
            for &gem in super::gems::ALL_SUPPORTS.iter().take(4) {
                if run.inv.bag_put(items::Item::support(gem)).is_ok() {
                    added += 1;
                }
            }
            banner = Some(format!("Added {added} Support Gems to your bag (I)"));
        }
        AdminAction::GiveClassSet => {
            let set = super::sets::SETS.iter().position(|d| d.class_id == run.class.id).unwrap_or(0);
            let ilvl = run.level.max(1);
            let mut added = 0u32;
            for k in 0..4 {
                if run.inv.bag_put(super::sets::make_piece(set, k, ilvl)).is_ok() {
                    added += 1;
                }
            }
            banner = Some(format!("Added {added} {} pieces to your bag (I)", super::sets::SETS[set].name));
        }
        AdminAction::SetRarity(r) => {
            admin.rarity = r;
            admin.version += 1;
            return;
        }
        AdminAction::GiveGear(slot, base_idx) => {
            let item = items::roll_gear_specific(rng, run.elapsed, slot, base_idx, admin.rarity);
            let name = item.name.clone();
            let msg = match run.take(item) {
                items::Taken::Equipped => format!("Equipped {name}"),
                items::Taken::Ranked(r) => format!("{name} rank {r}"),
                items::Taken::Studied => format!("{name} studied (half a rank)"),
                items::Taken::Bagged => format!("Added {name} to bag"),
                items::Taken::Full => format!("Bag full — could not add {name}"),
            };
            banner = Some(msg);
        }
        AdminAction::GiveSkill(key) => {
            let item = Item::skill(key, 1);
            let name = items::item_name(&item, spells.as_deref());
            let msg = match run.take(item) {
                items::Taken::Equipped => format!("Slotted {name}"),
                items::Taken::Ranked(r) => format!("{name} reaches rank {r}!"),
                items::Taken::Studied => format!("{name} studied (half a rank)"),
                items::Taken::Bagged => format!("Added {name} to bag"),
                items::Taken::Full => format!("{name} is at max rank or bag is full"),
            };
            banner = Some(msg);
        }
    }
    if let Some(msg) = banner {
        run.banner = Some((msg, 3.0));
    }
    run.version += 1;
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_admin(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    admin: Res<AdminState>,
    selection: Res<Selection>,
    font: Option<Res<HudFont>>,
    spells: Option<Res<crate::ui_action::Spells>>,
    enemies: Query<&Enemy>,
    mut root: Query<(&mut Visibility, &mut Node), With<AdminRoot>>,
    body: Query<Entity, With<AdminBody>>,
    mut built: Local<Option<(u32, u32, usize)>>,
) {
    let on = *phase.get() == Phase::Admin;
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
    let alive = enemies.iter().filter(|e| !e.dead).count();
    let stamp = (run.version, admin.version, alive);
    if *built == Some(stamp) {
        return;
    }
    let (Some(font), Ok(body)) = (font, body.single()) else {
        return;
    };
    *built = Some(stamp);
    let f = &font.0;
    let roster = data::roster(selection.stage);
    let lo = roster
        .enemies
        .iter()
        .map(|e| enemies::effective_level(e.level, run.monster_level_offset))
        .min()
        .unwrap_or(1);
    let hi = roster
        .enemies
        .iter()
        .map(|e| enemies::effective_level(e.level, run.monster_level_offset))
        .max()
        .unwrap_or(lo);

    commands.entity(body).despawn_related::<Children>();
    commands.entity(body).with_children(|b| {
        b.spawn((
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(20.0),
                padding: UiRect::all(Val::Px(16.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(EDGE),
        ))
        .with_children(|panel| {
            // --- Column 1: Hero, Monsters & World controls ---
            panel.spawn(column(265.0)).with_children(|col| {
                col.spawn(hud::text_bundle(
                    f,
                    "Dev / Admin Panel",
                    20.0,
                    hud::GOLD_TONE,
                ));
                col.spawn(hud::text_bundle(
                    f,
                    format!(
                        "Hero Lv {}  |  Pts {}  |  Gold {}",
                        run.level, run.points, run.gold
                    ),
                    12.0,
                    Color::WHITE,
                ));
                col.spawn(hud::text_bundle(
                    f,
                    format!(
                        "God: {}  |  Alive: {}  |  Mob Lv: {}..{} ({:+})",
                        if run.god_mode { "ON" } else { "OFF" },
                        alive,
                        lo,
                        hi,
                        run.monster_level_offset
                    ),
                    12.0,
                    if run.god_mode { GREEN } else { hud::DIM_GREY },
                ));

                col.spawn(section(f, "Hero"));
                button_row(col, f, &[
                    (AdminAction::LevelUp(1), "+1 Level", Color::WHITE),
                    (AdminAction::LevelUp(5), "+5 Levels", Color::WHITE),
                    (AdminAction::AddPoints(1), "+1 Skill Pt", GREEN),
                    (AdminAction::AddPoints(5), "+5 Skill Pts", GREEN),
                ]);
                button_row(col, f, &[
                    (AdminAction::FullHeal, "Full Heal", Color::WHITE),
                    (AdminAction::AddGold(250), "+250 Gold", hud::GOLD_TONE),
                    (
                        AdminAction::ToggleGodMode,
                        if run.god_mode { "God: ON" } else { "God: OFF" },
                        if run.god_mode { GREEN } else { Color::WHITE },
                    ),
                ]);
                button_row(col, f, &[
                    (AdminAction::TeleportTown, "To Town", Color::WHITE),
                    (AdminAction::EnterRoad, "Enter Road", hud::GOLD_TONE),
                    (AdminAction::SpawnExitPortal, "Open Portal", GREEN),
                ]);

                col.spawn(section(f, "Monsters"));
                button_row(col, f, &[
                    (AdminAction::MonsterLevelDelta(-5), "Lv -5", Color::WHITE),
                    (AdminAction::MonsterLevelDelta(-1), "Lv -1", Color::WHITE),
                    (AdminAction::MonsterLevelReset, "Reset", hud::DIM_GREY),
                    (AdminAction::MonsterLevelDelta(1), "Lv +1", Color::WHITE),
                    (AdminAction::MonsterLevelDelta(5), "Lv +5", Color::WHITE),
                ]);
                button_row(col, f, &[
                    (AdminAction::RespawnCamps, "Respawn Camps", Color::WHITE),
                    (AdminAction::SpawnBoss, "Spawn Boss", hud::GOLD_TONE),
                    (
                        AdminAction::KillAll,
                        "Clear All",
                        Color::srgb(1.0, 0.45, 0.45),
                    ),
                ]);

                col.spawn(section(f, "World & Drops"));
                button_row(col, f, &[
                    (AdminAction::DropLootPack, "Drop Loot Pack", hud::GOLD_TONE),
                    (AdminAction::GiveSupportGems, "+Support Gems", super::cards::RARE),
                    (AdminAction::GiveClassSet, "+Class Set", Color::srgb(0.12, 1.0, 0.0)),
                    (AdminAction::ReloadLayout, "Reload Layout", Color::WHITE),
                ]);
            });

            // --- Column 2: All Gear Items ---
            panel.spawn(column(325.0)).with_children(|col| {
                col.spawn(section(f, "All Gear Items (click to roll & take)"));
                col.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: Val::Px(4.0),
                    row_gap: Val::Px(4.0),
                    ..default()
                })
                .with_children(|row| {
                    for r in Rarity::ALL {
                        let active = admin.rarity == r;
                        row.spawn((
                            Button,
                            AdminAction::SetRarity(r),
                            Node {
                                padding: UiRect::axes(Val::Px(7.0), Val::Px(3.0)),
                                border: UiRect::all(Val::Px(if active { 2.0 } else { 1.0 })),
                                border_radius: BorderRadius::all(Val::Px(3.0)),
                                ..default()
                            },
                            BackgroundColor(if active { BTN_HOT } else { BTN_BG }),
                            BorderColor::all(if active { r.color() } else { EMPTY_EDGE }),
                        ))
                        .with_children(|b| {
                            b.spawn(hud::text_bundle(f, r.label(), 11.0, r.color()));
                        });
                    }
                });

                col.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    ..default()
                })
                .with_children(|list| {
                    for slot in Slot::ALL {
                        for (base_idx, (base, icons)) in slot.bases().iter().enumerate() {
                            let icon = icons[0];
                            let implicit_name = items::mod_text(slot.implicit(), 0.0)
                                .replace("+0% ", "")
                                .replace("+0 ", "");
                            list.spawn((
                                Button,
                                AdminAction::GiveGear(slot, base_idx),
                                Node {
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(8.0),
                                    padding: UiRect::all(Val::Px(4.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(3.0)),
                                    ..default()
                                },
                                BackgroundColor(BTN_BG),
                                BorderColor::all(EMPTY_EDGE),
                            ))
                            .with_children(|row| {
                                row.spawn((
                                    Node {
                                        width: Val::Px(28.0),
                                        height: Val::Px(28.0),
                                        border: UiRect::all(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BackgroundColor(WELL),
                                    BorderColor::all(admin.rarity.color()),
                                ))
                                .with_children(|ic| {
                                    ic.spawn((
                                        Node {
                                            width: Val::Percent(100.0),
                                            height: Val::Percent(100.0),
                                            ..default()
                                        },
                                        ImageNode::default(),
                                        UiArt::crop(icon, [0.0, 1.0, 0.0, 1.0]),
                                    ));
                                });
                                row.spawn(hud::text_bundle(
                                    f,
                                    format!(
                                        "{base}  ({} — {})",
                                        slot.label(),
                                        implicit_name
                                    ),
                                    12.0,
                                    admin.rarity.color(),
                                ));
                            });
                        }
                    }
                });
            });

            // --- Column 3: All Class Skills ---
            panel.spawn(column(260.0)).with_children(|col| {
                col.spawn(section(
                    f,
                    "Class Skills (click to slot / rank up)",
                ));
                col.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.0),
                    ..default()
                })
                .with_children(|list| {
                    for &key in run.class.pool {
                        let def = data::ability(key);
                        let rank = run
                            .abilities
                            .iter()
                            .find(|o| o.def.key == key)
                            .map_or(0, |o| o.level);
                        let name = items::item_name(&Item::skill(key, 1), spells.as_deref());
                        list.spawn((
                            Button,
                            AdminAction::GiveSkill(key),
                            TipFor::AdminSkill(key),
                            Node {
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::SpaceBetween,
                                column_gap: Val::Px(8.0),
                                padding: UiRect::all(Val::Px(4.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(3.0)),
                                ..default()
                            },
                            BackgroundColor(BTN_BG),
                            BorderColor::all(if rank > 0 { EDGE } else { EMPTY_EDGE }),
                        ))
                        .with_children(|row| {
                            row.spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(8.0),
                                ..default()
                            })
                            .with_children(|left| {
                                left.spawn((
                                    Node {
                                        width: Val::Px(26.0),
                                        height: Val::Px(26.0),
                                        border: UiRect::all(Val::Px(1.0)),
                                        ..default()
                                    },
                                    BackgroundColor(WELL),
                                    BorderColor::all(super::cards::RARE),
                                ))
                                .with_children(|ic| {
                                    ic.spawn((
                                        Node {
                                            width: Val::Percent(100.0),
                                            height: Val::Percent(100.0),
                                            ..default()
                                        },
                                        ImageNode {
                                            color: Color::srgba(0.0, 0.0, 0.0, 0.6),
                                            ..default()
                                        },
                                        SpellIcon(def.spell),
                                    ));
                                });
                                left.spawn(hud::text_bundle(f, name, 12.0, Color::WHITE));
                            });
                            let badge = if rank > 0 {
                                format!("Rk {rank}")
                            } else {
                                "+".into()
                            };
                            row.spawn(hud::text_bundle(
                                f,
                                badge,
                                11.0,
                                if rank > 0 { GREEN } else { hud::DIM_GREY },
                            ));
                        });
                    }
                });
            });
        });

        if let Some((msg, _)) = &run.banner {
            b.spawn(hud::centered_bundle(
                f,
                msg.clone(),
                15.0,
                hud::GOLD_TONE,
            ));
        }
        b.spawn(hud::centered_bundle(
            f,
            "F1 or Esc: close   |   I: Character & Passive Tree",
            13.0,
            hud::DIM_GREY,
        ));
    });
}

fn column(width: f32) -> Node {
    Node {
        width: Val::Px(width),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(7.0),
        ..default()
    }
}

fn section(f: &Handle<Font>, title: &'static str) -> impl Bundle {
    hud::text_bundle(f, title, 14.0, hud::GOLD_TONE)
}

fn button_row(
    parent: &mut ChildSpawnerCommands,
    f: &Handle<Font>,
    items: &[(AdminAction, &str, Color)],
) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            column_gap: Val::Px(4.0),
            row_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|row| {
            for &(action, label, color) in items {
                row.spawn((
                    Button,
                    action,
                    Node {
                        padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(3.0)),
                        ..default()
                    },
                    BackgroundColor(BTN_BG),
                    BorderColor::all(EDGE),
                ))
                .with_children(|b| {
                    b.spawn(hud::text_bundle(f, label, 11.5, color));
                });
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grant_levels_adds_points_and_restores_hp() {
        let mut run = Run::default();
        run.hp = 10.0;
        run.grant_levels(4);
        assert_eq!(run.level, 5);
        assert_eq!(run.points, 4);
        assert_eq!(run.hp, run.stats().max_hp);
        assert!(run.mobility().is_some());
    }

    #[test]
    fn monster_level_scaling_is_monotonic_and_clamped() {
        assert_eq!(enemies::effective_level(5, -20), 1);
        assert_eq!(enemies::effective_level(60, 50), 99);
        assert!(enemies::level_stat_mult(0) == 1.0);
        assert!(enemies::level_stat_mult(5) > 1.5);
        assert!(enemies::level_stat_mult(-5) < 1.0);
    }

    #[test]
    fn specific_gear_roll_produces_expected_rarity_and_mods() {
        let mut rng = Rng::default();
        for (idx, rarity) in Rarity::ALL.iter().copied().enumerate() {
            let item = items::roll_gear_specific(&mut rng, 0.0, Slot::Weapon, 0, rarity);
            assert_eq!(item.rarity, rarity);
            assert!(!item.mods.is_empty());
            // Local mod (VISION 8.8): implicit + up to 2 / 4 / 6 / 6 affixes + up to 0 / 1 / 1 / 2
            // specials for Magic / Rare / Epic / Legendary.
            let max = [1, 3, 6, 8, 9][idx.min(4)];
            assert!(item.mods.len() <= max, "{rarity:?}: {}", item.mods.len());
        }
    }
}
