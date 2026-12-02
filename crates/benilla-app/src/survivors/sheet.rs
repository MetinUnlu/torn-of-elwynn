//! Local mod: Separate Aesthetic Inventory & Live 3D Paperdoll (`I` / `Tab`),
//! featuring a centered rotating 3D Character Preview (`DressUpPreview`),
//! flanked gear slots, STR/AGI/INT & combat summary, active skills with linked Support Gem sockets,
//! and a 24-slot bag.

use bevy::prelude::*;

use super::cards::RARE;
use super::data;
use super::gems;
use super::hud::{self, TipFor};
use super::items::{ItemKind, Slot, BAG_SLOTS, SKILL_SLOTS};
use super::wardrobe;
use super::{Phase, Run};
use crate::portrait::{DressUpPreview, PortraitImages, PortraitSource};

const GOLD: Color = hud::GOLD_TONE;

fn unpack_color(rgb: u32) -> Color {
    Color::srgb(
        ((rgb >> 16) & 0xff) as f32 / 255.0,
        ((rgb >> 8) & 0xff) as f32 / 255.0,
        (rgb & 0xff) as f32 / 255.0,
    )
}

#[derive(Component)]
pub(super) struct SheetRoot;

#[derive(Component)]
pub(super) struct SheetBody;

#[derive(Component)]
struct NoticeText;

#[derive(Component, Clone, Copy)]
pub(super) enum SheetSlot {
    Gear(usize),
    SelectSkill(usize),
    Socket(usize, usize),
    Bag(usize),
    RotateYaw(f32),
    OpenTree,
    /// Local mod (VISION 8.25): sort the bag.
    SortBag,
    Close,
}

#[derive(Resource, Default)]
pub(super) struct SheetState {
    last_version: u32,
    last_open: bool,
    last_selected: usize,
    last_gold: u32,
    notice: String,
    dirty: bool,
}

pub(super) fn setup_sheet(mut commands: Commands) {
    commands
        .spawn((
            SheetRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.72)),
            GlobalZIndex(500),
            Interaction::None,
        ))
        .with_children(|root| {
            root.spawn((
                SheetBody,
                Node {
                    width: Val::Px(960.0),
                    max_width: Val::Percent(96.0),
                    max_height: Val::Percent(92.0),
                    padding: UiRect::all(Val::Px(18.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(12.0),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.055, 0.06, 0.095, 0.97)),
                BorderColor::all(Color::srgb(0.55, 0.44, 0.18)),
            ));
        });
}

pub(super) fn sheet_keys(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mut state: ResMut<SheetState>,
) {
    // Local mod: Tab targets enemies now (VISION 8.1); I alone opens the sheet.
    if keys.just_pressed(KeyCode::KeyI) {
        match *phase.get() {
            Phase::Playing | Phase::SkillTree | Phase::Merchant | Phase::GemVendor | Phase::Stash => {
                state.notice.clear();
                state.dirty = true;
                next.set(Phase::Character);
            }
            Phase::Character => next.set(Phase::Playing),
            _ => {}
        }
    } else if keys.just_pressed(KeyCode::Escape) && *phase.get() == Phase::Character {
        next.set(Phase::Playing);
    }
}

/// Syncs `DressUpPreview` with the hero's live equipped 3D gear while Inventory is open so the
/// centered 3D Paperdoll renders equipped armor and weapons immediately.
pub(super) fn sync_paperdoll_preview(
    phase: Res<State<Phase>>,
    run: Res<Run>,
    mut preview: ResMut<DressUpPreview>,
) {
    if *phase.get() == Phase::Character {
        let desired = wardrobe::build_dressup_look(run.class.id, run.race, run.sex, &run.inv.gear);
        if preview.look != Some(desired) {
            preview.look = Some(desired);
        }
    } else if preview.look.is_some() && !matches!(*phase.get(), Phase::Menu) {
        preview.look = None;
    }
}

pub(super) fn sheet_clicks(
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mut run: ResMut<Run>,
    mut state: ResMut<SheetState>,
    mut preview: ResMut<DressUpPreview>,
    mouse: Res<ButtonInput<MouseButton>>,
    q: Query<(&Interaction, &SheetSlot)>,
) {
    if *phase.get() != Phase::Character {
        return;
    }
    let left = mouse.just_pressed(MouseButton::Left);
    let right = mouse.just_pressed(MouseButton::Right);
    if !left && !right {
        return;
    }
    for (inter, &slot) in &q {
        if *inter != Interaction::Pressed && *inter != Interaction::Hovered {
            continue;
        }
        match slot {
            SheetSlot::Close if left && *inter == Interaction::Pressed => {
                next.set(Phase::Playing);
            }
            SheetSlot::OpenTree if left && *inter == Interaction::Pressed => {
                next.set(Phase::SkillTree);
            }
            SheetSlot::SortBag if left && *inter == Interaction::Pressed => {
                run.sort_bag();
                state.notice = "Bag sorted: best first.".into();
                state.dirty = true;
            }
            SheetSlot::RotateYaw(delta) if left && *inter == Interaction::Pressed => {
                preview.yaw += delta;
            }
            SheetSlot::Gear(i) if left && *inter == Interaction::Pressed => {
                if let Err(msg) = run.unequip_gear(i) {
                    state.notice = msg.into();
                } else {
                    state.notice.clear();
                }
                state.dirty = true;
            }
            SheetSlot::SelectSkill(i) => {
                if right {
                    if let Err(msg) = run.unequip_skill(i) {
                        state.notice = msg.into();
                    } else {
                        state.notice.clear();
                    }
                    state.dirty = true;
                } else if left && *inter == Interaction::Pressed {
                    run.selected_skill = i;
                    state.notice.clear();
                    state.dirty = true;
                }
            }
            SheetSlot::Socket(skill_idx, sock_idx) if left && *inter == Interaction::Pressed => {
                if let Err(msg) = run.unsocket_support(skill_idx, sock_idx) {
                    state.notice = msg.into();
                } else {
                    state.notice.clear();
                }
                state.dirty = true;
            }
            SheetSlot::Bag(i) => {
                if right {
                    if let Some(gold) = run.sell(i) {
                        state.notice = format!("Sold for {gold} gold.");
                        state.dirty = true;
                    }
                } else if left && *inter == Interaction::Pressed {
                    if let Err(msg) = run.equip_from_bag(i) {
                        state.notice = msg.into();
                    } else {
                        state.notice.clear();
                    }
                    state.dirty = true;
                }
            }
            _ => {}
        }
    }
}

pub(super) fn build_sheet(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    portraits: Res<PortraitImages>,
    spells: Option<Res<crate::ui_action::Spells>>,
    font: Option<Res<hud::HudFont>>,
    mut state: ResMut<SheetState>,
    mut root_q: Query<&mut Node, With<SheetRoot>>,
    body_q: Query<Entity, With<SheetBody>>,
    children_q: Query<&Children>,
) {
    let open = *phase.get() == Phase::Character;
    if let Ok(mut rn) = root_q.single_mut() {
        rn.display = if open { Display::Flex } else { Display::None };
    }
    if !open {
        state.last_open = false;
        return;
    }

    let Some(font) = font else {
        return;
    };

    let dressup_ready = portraits
        .0
        .get("dressup")
        .is_some_and(|src| matches!(src, PortraitSource::Live(_)));

    if state.last_open
        && !state.dirty
        && state.last_version == run.version
        && state.last_selected == run.selected_skill
        && state.last_gold == run.gold
        && dressup_ready
    {
        return;
    }
    state.last_open = true;
    state.dirty = false;
    state.last_version = run.version;
    state.last_selected = run.selected_skill;
    state.last_gold = run.gold;

    let Ok(body) = body_q.single() else { return };
    if let Ok(kids) = children_q.get(body) {
        for c in kids.iter() {
            commands.entity(c).despawn();
        }
    }

    let font = font.0.clone();
    let stats = run.stats();
    let dressup_handle = portraits.0.get("dressup").and_then(|s| match s {
        PortraitSource::Live(h) => Some(h.clone()),
        _ => None,
    });
    let class_col = unpack_color(run.class.color);

    commands.entity(body).with_children(|win| {
        // Header row
        win.spawn(Node {
            width: Val::Percent(100.0),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            padding: UiRect::bottom(Val::Px(6.0)),
            border: UiRect::bottom(Val::Px(1.5)),
            ..default()
        })
        .insert(BorderColor::all(Color::srgb(0.32, 0.26, 0.14)))
        .with_children(|hdr| {
            hdr.spawn(Node {
                column_gap: Val::Px(14.0),
                align_items: AlignItems::Baseline,
                ..default()
            })
            .with_children(|left| {
                left.spawn((
                    Text::new("INVENTORY & CHARACTER"),
                    TextFont {
                        font: font.clone(),
                        font_size: 19.0,
                        ..default()
                    },
                    TextColor(GOLD),
                ));
                left.spawn((
                    Text::new(format!(
                        "Lv {} {}  •  {} Gold",
                        run.level, run.class.name, run.gold
                    )),
                    TextFont {
                        font: font.clone(),
                        font_size: 13.0,
                        ..default()
                    },
                    TextColor(class_col),
                ));
            });

            hdr.spawn(Node {
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|btns| {
                btns.spawn((
                    Button,
                    SheetSlot::OpenTree,
                    Node {
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.14, 0.22, 0.16)),
                    BorderColor::all(Color::srgb(0.45, 0.85, 0.55)),
                ))
                .with_child((
                    Text::new(format!("Passive Tree (P) [{}]", run.points)),
                    TextFont {
                        font: font.clone(),
                        font_size: 12.5,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ));

                btns.spawn((
                    Button,
                    SheetSlot::Close,
                    Node {
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.32, 0.10, 0.10)),
                    BorderColor::all(Color::srgb(0.85, 0.35, 0.35)),
                ))
                .with_child((
                    Text::new("Close (I)"),
                    TextFont {
                        font: font.clone(),
                        font_size: 12.5,
                        ..default()
                    },
                    TextColor(Color::WHITE),
                ));
            });
        });

        // Main two-column ARPG panel
        win.spawn(Node {
            width: Val::Percent(100.0),
            column_gap: Val::Px(18.0),
            align_items: AlignItems::FlexStart,
            ..default()
        })
        .with_children(|cols| {
            // LEFT WING: Paperdoll flanked by gear + STR/AGI/INT + Combat Stats
            cols.spawn(Node {
                width: Val::Px(430.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|left| {
                // Paperdoll stage: Left column (Head, Chest, Hands) + Center 3D Model + Right column (Weapon, Feet, Ring)
                left.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.035, 0.04, 0.065, 0.92)),
                    BorderColor::all(Color::srgb(0.28, 0.24, 0.15)),
                ))
                .with_children(|doll| {
                    let spawn_gear_slot = |col: &mut ChildSpawnerCommands<'_>, slot: Slot| {
                        let i = slot.index();
                        let worn = run.inv.gear.get(i).and_then(|o| o.as_ref());
                        let (border, icon_path, label) = match worn {
                            Some(it) => (it.rarity.color(), Some(it.icon), slot.label()),
                            None => (Color::srgb(0.28, 0.30, 0.36), None, slot.label()),
                        };
                        col.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            row_gap: Val::Px(3.0),
                            ..default()
                        })
                        .with_children(|wrap| {
                            let mut btn = wrap.spawn((
                                Button,
                                SheetSlot::Gear(i),
                                TipFor::Gear(i),
                                Node {
                                    width: Val::Px(56.0),
                                    height: Val::Px(56.0),
                                    border: UiRect::all(Val::Px(2.0)),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.08, 0.085, 0.12, 0.95)),
                                BorderColor::all(border),
                            ));
                            if let Some(p) = icon_path {
                                btn.with_child((
                                    Node {
                                        width: Val::Px(48.0),
                                        height: Val::Px(48.0),
                                        ..default()
                                    },
                                    ImageNode::default(),
                                    hud::UiArt::crop(p, [0.0, 1.0, 0.0, 1.0]),
                                ));
                            } else {
                                btn.with_child((
                                    Text::new(slot.label()),
                                    TextFont {
                                        font: font.clone(),
                                        font_size: 10.5,
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.45, 0.48, 0.55)),
                                ));
                            }
                            wrap.spawn((
                                Text::new(label),
                                TextFont {
                                    font: font.clone(),
                                    font_size: 10.0,
                                    ..default()
                                },
                                TextColor(Color::srgb(0.68, 0.70, 0.76)),
                            ));
                        });
                    };

                    // Left gear column
                    doll.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|c| {
                        spawn_gear_slot(c, Slot::Head);
                        spawn_gear_slot(c, Slot::Chest);
                        spawn_gear_slot(c, Slot::Hands);
                    });

                    // Center 3D Character Portrait
                    doll.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(4.0),
                        ..default()
                    })
                    .with_children(|center| {
                        let mut frame = center.spawn((
                            Node {
                                width: Val::Px(236.0),
                                height: Val::Px(236.0),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(6.0)),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.02, 0.025, 0.04, 0.95)),
                            BorderColor::all(Color::srgb(0.40, 0.34, 0.20)),
                        ));
                        if let Some(handle) = dressup_handle.clone() {
                            frame.with_child((
                                Node {
                                    width: Val::Px(228.0),
                                    height: Val::Px(228.0),
                                    ..default()
                                },
                                ImageNode::new(handle),
                            ));
                        } else {
                            frame.with_child((
                                Text::new("Loading Hero..."),
                                TextFont {
                                    font: font.clone(),
                                    font_size: 12.0,
                                    ..default()
                                },
                                TextColor(Color::srgb(0.6, 0.6, 0.65)),
                            ));
                        }

                        // Yaw rotation buttons
                        center
                            .spawn(Node {
                                column_gap: Val::Px(12.0),
                                ..default()
                            })
                            .with_children(|rot| {
                                for (lbl, delta) in [("< Rotate", -0.45f32), ("Rotate >", 0.45f32)]
                                {
                                    rot.spawn((
                                        Button,
                                        SheetSlot::RotateYaw(delta),
                                        Node {
                                            padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(Val::Px(3.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgb(0.11, 0.12, 0.17)),
                                        BorderColor::all(Color::srgb(0.35, 0.38, 0.48)),
                                    ))
                                    .with_child((
                                        Text::new(lbl),
                                        TextFont {
                                            font: font.clone(),
                                            font_size: 10.5,
                                            ..default()
                                        },
                                        TextColor(Color::WHITE),
                                    ));
                                }
                            });
                    });

                    // Right gear column
                    doll.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|c| {
                        spawn_gear_slot(c, Slot::Weapon);
                        spawn_gear_slot(c, Slot::Feet);
                        spawn_gear_slot(c, Slot::Ring);
                    });
                });

                // STR / AGI / INT Pills + Combat Stat Block
                left.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.045, 0.075, 0.92)),
                    BorderColor::all(Color::srgb(0.25, 0.25, 0.34)),
                ))
                .with_children(|panel| {
                    panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceBetween,
                            column_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|attrs| {
                            for (lbl, val, col) in [
                                ("STR", stats.strength, Color::srgb(0.95, 0.42, 0.38)),
                                ("AGI", stats.agility, Color::srgb(0.38, 0.92, 0.50)),
                                ("INT", stats.intelligence, Color::srgb(0.42, 0.72, 1.0)),
                            ] {
                                attrs
                                    .spawn((
                                        Node {
                                            flex_grow: 1.0,
                                            padding: UiRect::axes(Val::Px(8.0), Val::Px(5.0)),
                                            justify_content: JustifyContent::SpaceBetween,
                                            border: UiRect::all(Val::Px(1.0)),
                                            border_radius: BorderRadius::all(Val::Px(4.0)),
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.08, 0.09, 0.14, 0.95)),
                                        BorderColor::all(col.with_alpha(0.6)),
                                    ))
                                    .with_children(|p| {
                                        p.spawn((
                                            Text::new(lbl),
                                            TextFont {
                                                font: font.clone(),
                                                font_size: 12.5,
                                                ..default()
                                            },
                                            TextColor(col),
                                        ));
                                        p.spawn((
                                            Text::new(format!("{:.0}", val)),
                                            TextFont {
                                                font: font.clone(),
                                                font_size: 13.0,
                                                ..default()
                                            },
                                            TextColor(Color::WHITE),
                                        ));
                                    });
                            }
                        });

                    // Compact 2-column combat stats
                    let rows = [
                        (
                            format!("Max HP: {:.0}", stats.max_hp),
                            format!("Flat Damage: +{:.0}", stats.damage),
                        ),
                        (
                            format!("Armor: {:.1}", stats.armor),
                            format!("Power / Spell: {}% / {}%", (stats.might * 100.0) as i32, (stats.spell_amp * 100.0) as i32),
                        ),
                        (
                            format!("Haste: +{}%", (stats.haste * 100.0) as i32),
                            format!("Crit: {}% (x{:.1})", (stats.crit * 100.0) as i32, stats.crit_mult),
                        ),
                        (
                            format!("Reach / Area: {}% / {}%", (stats.reach * 100.0) as i32, (stats.area * 100.0) as i32),
                            format!("Double Hit: {}%", (stats.double_hit * 100.0) as i32),
                        ),
                        (
                            format!("Phys / Fire: {}% / {}%", (stats.phys_amp * 100.0) as i32, (stats.fire_amp * 100.0) as i32),
                            format!("Frost / Shd: {}% / {}%", (stats.frost_amp * 100.0) as i32, (stats.shadow_amp * 100.0) as i32),
                        ),
                    ];
                    // Local mod: the build-defining specials, two per row, only those you have.
                    let pct = |v: f32| (v * 100.0).round() as i32;
                    let specials: Vec<String> = [
                        (stats.life_leech, format!("Leech: {}%", pct(stats.life_leech))),
                        (stats.life_on_kill, format!("Life/Kill: +{:.0}", stats.life_on_kill)),
                        (stats.thorns, format!("Thorns: {:.0}", stats.thorns)),
                        (stats.dodge, format!("Dodge: {}%", pct(stats.dodge.min(0.6)))),
                        (stats.fortify, format!("Fortify: -{}%", pct(stats.fortify.min(0.6)))),
                        (stats.magic_find, format!("Magic Find: {}%", pct(stats.magic_find))),
                        (stats.gold_find, format!("Gold Find: {}%", pct(stats.gold_find))),
                        (stats.skill_levels, format!("All Skills: +{:.0}", stats.skill_levels)),
                        (stats.projectiles, format!("Projectiles: +{:.0}", stats.projectiles)),
                        (stats.boss_damage, format!("Boss Dmg: +{}%", pct(stats.boss_damage))),
                    ]
                    .into_iter()
                    .filter(|(v, _)| *v > 0.0)
                    .map(|(_, t)| t)
                    .collect();
                    let mut rows: Vec<(String, String)> = rows.into_iter().collect();
                    for pair in specials.chunks(2) {
                        rows.push((pair[0].clone(), pair.get(1).cloned().unwrap_or_default()));
                    }
                    for (a, b) in rows {
                        panel
                            .spawn(Node {
                                width: Val::Percent(100.0),
                                justify_content: JustifyContent::SpaceBetween,
                                ..default()
                            })
                            .with_children(|r| {
                                r.spawn((
                                    Text::new(a),
                                    TextFont {
                                        font: font.clone(),
                                        font_size: 11.5,
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.84, 0.86, 0.90)),
                                ));
                                r.spawn((
                                    Text::new(b),
                                    TextFont {
                                        font: font.clone(),
                                        font_size: 11.5,
                                        ..default()
                                    },
                                    TextColor(Color::srgb(0.84, 0.86, 0.90)),
                                ));
                            });
                    }
                });
            });

            // RIGHT WING: Active Skills + Linked Support Sockets, plus 24-Slot Bag
            cols.spawn(Node {
                flex_grow: 1.0,
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                ..default()
            })
            .with_children(|right| {
                // Active Skills + Support Gem Sockets
                right.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.045, 0.075, 0.92)),
                    BorderColor::all(Color::srgb(0.25, 0.30, 0.42)),
                ))
                .with_children(|sk_panel| {
                    sk_panel.spawn((
                        Text::new("ACTIVE SKILLS & LINKED SUPPORT GEMS  (Left-click skill to select socket target • Right-click skill to unequip)"),
                        TextFont {
                            font: font.clone(),
                            font_size: 11.0,
                            ..default()
                        },
                        TextColor(RARE),
                    ));

                    sk_panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: Val::Px(8.0),
                            row_gap: Val::Px(8.0),
                            ..default()
                        })
                        .with_children(|grid| {
                            for i in 0..SKILL_SLOTS {
                                let selected = run.selected_skill == i;
                                let skill_item = run.inv.skills.get(i).and_then(|o| o.as_ref());
                                let skill_def = skill_item.and_then(|it| match it.kind {
                                    ItemKind::Skill(k) => Some((data::ability(k), it.level)),
                                    _ => None,
                                });
                                let card_bg = if selected {
                                    Color::srgba(0.14, 0.14, 0.24, 0.98)
                                } else {
                                    Color::srgba(0.07, 0.075, 0.11, 0.95)
                                };
                                let card_border = if selected {
                                    GOLD
                                } else {
                                    Color::srgb(0.24, 0.26, 0.34)
                                };
                                grid.spawn((
                                    Node {
                                        width: Val::Px(150.0),
                                        padding: UiRect::all(Val::Px(6.0)),
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(6.0),
                                        border: UiRect::all(Val::Px(if selected { 2.0 } else { 1.0 })),
                                        border_radius: BorderRadius::all(Val::Px(4.0)),
                                        ..default()
                                    },
                                    BackgroundColor(card_bg),
                                    BorderColor::all(card_border),
                                ))
                                .with_children(|card| {
                                    // Main skill icon button
                                    let mut sk_btn = card.spawn((
                                        Button,
                                        SheetSlot::SelectSkill(i),
                                        TipFor::Skill(i),
                                        Node {
                                            width: Val::Px(44.0),
                                            height: Val::Px(44.0),
                                            border: UiRect::all(Val::Px(1.5)),
                                            border_radius: BorderRadius::all(Val::Px(4.0)),
                                            justify_content: JustifyContent::Center,
                                            align_items: AlignItems::Center,
                                            ..default()
                                        },
                                        BackgroundColor(Color::srgba(0.04, 0.04, 0.07, 0.95)),
                                        BorderColor::all(if skill_def.is_some() {
                                            RARE
                                        } else {
                                            Color::srgb(0.22, 0.24, 0.30)
                                        }),
                                    ));
                                    if let Some((def, _)) = skill_def {
                                        sk_btn.with_child((
                                            Node {
                                                width: Val::Px(38.0),
                                                height: Val::Px(38.0),
                                                ..default()
                                            },
                                            ImageNode::default(),
                                            hud::SpellIcon(def.spell),
                                        ));
                                    }

                                    // Linked Support Gem sockets (items::SUPPORT_SOCKETS)
                                    card.spawn(Node {
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(4.0),
                                        ..default()
                                    })
                                    .with_children(|sc| {
                                        let label = skill_def
                                            .and_then(|(d, _)| {
                                                spells
                                                    .as_deref()
                                                    .and_then(|sp| sp.catalog.get(d.spell))
                                                    .map(|sd| sd.name.as_str())
                                            })
                                            .unwrap_or("Empty");
                                        sc.spawn((
                                            Text::new(label.chars().take(12).collect::<String>()),
                                            TextFont {
                                                font: font.clone(),
                                                font_size: 10.0,
                                                ..default()
                                            },
                                            TextColor(Color::srgb(0.85, 0.85, 0.90)),
                                        ));
                                        sc.spawn(Node {
                                            column_gap: Val::Px(5.0),
                                            ..default()
                                        })
                                        .with_children(|row| {
                                            for s_idx in 0..super::items::SUPPORT_SOCKETS {
                                                let gem = run.inv.supports[i][s_idx];
                                                let compat = gem.is_some_and(|g| {
                                                    skill_def.is_some_and(|(d, _)| gems::compatible(g, d))
                                                });
                                                let (s_col, tip_kind) = match gem {
                                                    Some(g) => (
                                                        if compat {
                                                            g.color()
                                                        } else {
                                                            Color::srgb(0.55, 0.25, 0.25)
                                                        },
                                                        Some(g),
                                                    ),
                                                    None => (Color::srgb(0.30, 0.32, 0.40), None),
                                                };
                                                let mut sock_btn = row.spawn((
                                                    Button,
                                                    SheetSlot::Socket(i, s_idx),
                                                    Node {
                                                        width: Val::Px(26.0),
                                                        height: Val::Px(26.0),
                                                        border: UiRect::all(Val::Px(1.5)),
                                                        border_radius: BorderRadius::all(Val::Px(13.0)),
                                                        justify_content: JustifyContent::Center,
                                                        align_items: AlignItems::Center,
                                                        ..default()
                                                    },
                                                    BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.95)),
                                                    BorderColor::all(s_col),
                                                ));
                                                if let Some(g) = tip_kind {
                                                    let _ = g;
                                                    sock_btn.insert(TipFor::Socket(i, s_idx));
                                                    sock_btn.with_child((
                                                        Node {
                                                            width: Val::Px(18.0),
                                                            height: Val::Px(18.0),
                                                            ..default()
                                                        },
                                                        ImageNode::default(),
                                                        hud::UiArt::crop(g.icon(), [0.0, 1.0, 0.0, 1.0]),
                                                    ));
                                                }
                                            }
                                        });
                                    });
                                });
                            }
                        });
                });

                // Notice strip + 24-slot Bag
                right.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        padding: UiRect::all(Val::Px(10.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(8.0),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.045, 0.075, 0.92)),
                    BorderColor::all(Color::srgb(0.28, 0.26, 0.18)),
                ))
                .with_children(|bag_panel| {
                    bag_panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            justify_content: JustifyContent::SpaceBetween,
                            ..default()
                        })
                        .with_children(|bh| {
                            bh.spawn((
                                Text::new("BACKPACK (Click: Equip / Socket Gem  •  Right-Click: Sell)"),
                                TextFont {
                                    font: font.clone(),
                                    font_size: 11.0,
                                    ..default()
                                },
                                TextColor(GOLD),
                            ));
                            // Local mod (VISION 8.25): one click puts the best on top.
                            bh.spawn((
                                Button,
                                SheetSlot::SortBag,
                                Node {
                                    padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(3.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgba(0.16, 0.12, 0.06, 0.95)),
                                BorderColor::all(GOLD),
                            ))
                            .with_child((
                                Text::new("Sort"),
                                TextFont {
                                    font: font.clone(),
                                    font_size: 11.0,
                                    ..default()
                                },
                                TextColor(GOLD),
                            ));
                            if !state.notice.is_empty() {
                                bh.spawn((
                                    NoticeText,
                                    Text::new(state.notice.clone()),
                                    TextFont {
                                        font: font.clone(),
                                        font_size: 11.0,
                                        ..default()
                                    },
                                    TextColor(Color::srgb(1.0, 0.68, 0.28)),
                                ));
                            }
                        });

                    bag_panel
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: Val::Px(7.0),
                            row_gap: Val::Px(7.0),
                            ..default()
                        })
                        .with_children(|grid| {
                            for i in 0..BAG_SLOTS {
                                let item = run.inv.bag.get(i).and_then(|o| o.as_ref());
                                let border = item
                                    .map(|it| match it.kind {
                                        ItemKind::Support(g) => g.color(),
                                        _ => it.rarity.color(),
                                    })
                                    .unwrap_or(Color::srgb(0.22, 0.24, 0.30));
                                let mut slot_btn = grid.spawn((
                                    Button,
                                    SheetSlot::Bag(i),
                                    TipFor::Bag(i),
                                    Node {
                                        width: Val::Px(52.0),
                                        height: Val::Px(52.0),
                                        border: UiRect::all(Val::Px(2.0)),
                                        border_radius: BorderRadius::all(Val::Px(4.0)),
                                        justify_content: JustifyContent::Center,
                                        align_items: AlignItems::Center,
                                        ..default()
                                    },
                                    BackgroundColor(Color::srgba(0.06, 0.065, 0.10, 0.96)),
                                    BorderColor::all(border),
                                ));
                                if let Some(it) = item {
                                    slot_btn.with_children(|b| {
                                        let fill = Node {
                                            width: Val::Px(44.0),
                                            height: Val::Px(44.0),
                                            ..default()
                                        };
                                        match it.kind {
                                            ItemKind::Gear(_) => {
                                                b.spawn((fill, ImageNode::default(), hud::UiArt::crop(it.icon, [0.0, 1.0, 0.0, 1.0])));
                                            }
                                            ItemKind::Skill(k) => {
                                                b.spawn((
                                                    fill,
                                                    ImageNode {
                                                        color: Color::srgba(0.0, 0.0, 0.0, 0.6),
                                                        ..default()
                                                    },
                                                    hud::SpellIcon(data::ability(k).spell),
                                                ));
                                            }
                                            ItemKind::Support(g) => {
                                                b.spawn((fill, ImageNode::default(), hud::UiArt::crop(g.icon(), [0.0, 1.0, 0.0, 1.0])));
                                            }
                                        }
                                    });
                                }
                            }
                        });
                });
            });
        });
    });
}
