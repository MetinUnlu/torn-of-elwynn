//! Local mod: the character screen, on I. Worn gear and the skill slots on the left, the bag and
//! the hero's numbers in the middle, the passive tree on the right. The run waits while it is up.

use bevy::prelude::*;

use super::data::{self, Stat};
use super::hud::{self, HudFont, SpellIcon, TipFor, UiArt};
use super::items::{self, ItemKind, Slot, BAG_SLOTS, SKILL_SLOTS};
use super::tree::{LINKS, NODES};
use super::{Phase, Run};

const EDGE: Color = Color::srgb(0.55, 0.45, 0.25);
const EMPTY_EDGE: Color = Color::srgb(0.28, 0.24, 0.18);
const PANEL: Color = Color::srgba(0.07, 0.045, 0.03, 0.97);
const WELL: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);
const GREEN: Color = Color::srgb(0.12, 1.0, 0.0);
const TREE_SIZE: f32 = 360.0;

#[derive(Component)]
pub(super) struct SheetRoot;
#[derive(Component)]
pub(super) struct SheetBody;

/// What a click on the screen acts on.
#[derive(Component, Clone, Copy)]
pub(super) enum SheetSlot {
    Gear(usize),
    Skill(usize),
    Bag(usize),
    Node(usize),
}

pub(super) fn setup_sheet(mut commands: Commands) {
    commands
        .spawn((
            SheetRoot,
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
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
            GlobalZIndex(425),
            Visibility::Hidden,
        ))
        .with_children(|root| {
            root.spawn((
                SheetBody,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(8.0),
                    ..default()
                },
            ));
        });
}

/// I (or Tab) opens and closes the screen; Esc closes it too.
pub(super) fn sheet_keys(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
) {
    let toggle = keys.just_pressed(KeyCode::KeyI) || keys.just_pressed(KeyCode::Tab);
    match phase.get() {
        Phase::Playing if toggle => next.set(Phase::Character),
        Phase::Character if toggle || keys.just_pressed(KeyCode::Escape) => {
            next.set(Phase::Playing);
        }
        _ => {}
    }
}

/// Left click uses or takes off; right click on the bag sells.
pub(super) fn sheet_clicks(
    phase: Res<State<Phase>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut run: ResMut<Run>,
    slots: Query<(&Interaction, &SheetSlot)>,
) {
    if *phase.get() != Phase::Character {
        return;
    }
    let left = mouse.just_pressed(MouseButton::Left);
    let right = mouse.just_pressed(MouseButton::Right);
    if !left && !right {
        return;
    }
    let Some((_, &slot)) = slots.iter().find(|(i, _)| **i != Interaction::None) else {
        return;
    };
    let result: Result<Option<String>, &'static str> = match (slot, left) {
        (SheetSlot::Bag(i), true) => run.equip_from_bag(i).map(|()| None),
        (SheetSlot::Bag(i), false) => Ok(run.sell(i).map(|g| format!("Sold for {g} gold"))),
        (SheetSlot::Gear(i), true) => run.unequip_gear(i).map(|()| None),
        (SheetSlot::Skill(i), true) => run.unequip_skill(i).map(|()| None),
        (SheetSlot::Node(i), true) => {
            if run.take_node(i) {
                Ok(Some(format!("{} taken", NODES[i].name)))
            } else {
                Err("")
            }
        }
        _ => Ok(None),
    };
    let msg = match result {
        Ok(m) => m,
        Err(e) if !e.is_empty() => Some(e.to_string()),
        Err(_) => None,
    };
    if let Some(m) = msg {
        run.banner = Some((m, 3.0));
        run.version += 1;
    }
}

/// Shown only on its phase, and rebuilt whenever the run's gear, skills or tree change.
#[allow(clippy::too_many_arguments)]
pub(super) fn build_sheet(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    font: Option<Res<HudFont>>,
    spells: Option<Res<crate::ui_action::Spells>>,
    mut root: Query<(&mut Visibility, &mut Node), With<SheetRoot>>,
    body: Query<Entity, With<SheetBody>>,
    mut built: Local<Option<u32>>,
) {
    let on = *phase.get() == Phase::Character;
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
    if *built == Some(run.version) {
        return;
    }
    let (Some(font), Ok(body)) = (font, body.single()) else {
        return;
    };
    *built = Some(run.version);
    let f = &font.0;
    let stats = run.stats();
    commands.entity(body).despawn_related::<Children>();
    commands.entity(body).with_children(|b| {
        b.spawn((
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(24.0),
                padding: UiRect::all(Val::Px(16.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(EDGE),
        ))
        .with_children(|panel| {
            // --- Gear and skills. ---
            panel
                .spawn(column(250.0))
                .with_children(|col| {
                    col.spawn(hud::text_bundle(f, "Character", 22.0, hud::GOLD_TONE));
                    col.spawn(hud::text_bundle(
                        f,
                        format!("Level {} {}", run.level, run.class.name),
                        13.0,
                        Color::WHITE,
                    ));
                    col.spawn(header(f, "Equipment"));
                    col.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|list| {
                        for slot in Slot::ALL {
                            let i = slot.index();
                            let item = run.inv.gear[i].as_ref();
                            list.spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(8.0),
                                ..default()
                            })
                            .with_children(|row| {
                                spawn_slot(row, SheetSlot::Gear(i), TipFor::Gear(i), 40.0, item);
                                let (label, color) = match item {
                                    Some(it) => (it.name.clone(), it.rarity.color()),
                                    None => (slot.label().to_string(), hud::DIM_GREY),
                                };
                                row.spawn(hud::text_bundle(f, label, 12.0, color));
                            });
                        }
                    });
                    col.spawn(header(f, "Skills"));
                    col.spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(6.0),
                        row_gap: Val::Px(6.0),
                        width: Val::Px(140.0),
                        ..default()
                    })
                    .with_children(|grid| {
                        for i in 0..SKILL_SLOTS {
                            let item = run.inv.skills[i].as_ref();
                            spawn_slot(grid, SheetSlot::Skill(i), TipFor::Skill(i), 40.0, item);
                        }
                    });
                });

            // --- Bag and numbers. ---
            panel
                .spawn(column(290.0))
                .with_children(|col| {
                    col.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        width: Val::Percent(100.0),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn(header(f, "Bag"));
                        row.spawn(hud::text_bundle(
                            f,
                            format!("Gold {}", run.gold),
                            14.0,
                            hud::GOLD_TONE,
                        ));
                    });
                    col.spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(4.0),
                        row_gap: Val::Px(4.0),
                        width: Val::Px(6.0 * 44.0 + 5.0 * 4.0),
                        ..default()
                    })
                    .with_children(|grid| {
                        for i in 0..BAG_SLOTS {
                            let item = run.inv.bag.get(i).and_then(Option::as_ref);
                            spawn_slot(grid, SheetSlot::Bag(i), TipFor::Bag(i), 44.0, item);
                        }
                    });
                    col.spawn(header(f, "Stats"));
                    for stat in items::ALL_STATS {
                        col.spawn(hud::text_bundle(
                            f,
                            hud::stat_total(stat, &stats),
                            12.0,
                            Color::WHITE,
                        ));
                    }
                });

            // --- The passive tree. ---
            panel
                .spawn(column(TREE_SIZE))
                .with_children(|col| {
                    col.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        width: Val::Percent(100.0),
                        ..default()
                    })
                    .with_children(|row| {
                        row.spawn(header(f, "Passive Tree"));
                        let c = if run.points > 0 { GREEN } else { hud::DIM_GREY };
                        row.spawn(hud::text_bundle(
                            f,
                            format!("Points: {}", run.points),
                            14.0,
                            c,
                        ));
                    });
                    col.spawn((
                        Node {
                            width: Val::Px(TREE_SIZE),
                            height: Val::Px(TREE_SIZE),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
                        BorderColor::all(EMPTY_EDGE),
                    ))
                    .with_children(|tree| spawn_tree(tree, &run));
                });
        });
        // Footer: the last message, and how to use the screen.
        if let Some((msg, _)) = &run.banner {
            b.spawn(hud::centered_bundle(f, msg.clone(), 15.0, hud::GOLD_TONE));
        }
        b.spawn(hud::centered_bundle(
            f,
            "Click: use / take off      Right-click (bag): sell      I or Esc: close",
            13.0,
            hud::DIM_GREY,
        ));
    });
    let _ = spells;
}

fn column(width: f32) -> Node {
    Node {
        width: Val::Px(width),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(8.0),
        ..default()
    }
}

fn header(f: &Handle<Font>, s: &'static str) -> impl Bundle {
    hud::text_bundle(f, s, 15.0, hud::GOLD_TONE)
}

/// A square slot, empty or showing an item's icon framed in its quality colour.
fn spawn_slot(
    parent: &mut ChildSpawnerCommands,
    slot: SheetSlot,
    tip: TipFor,
    size: f32,
    item: Option<&items::Item>,
) {
    let edge = item.map_or(EMPTY_EDGE, |it| it.rarity.color());
    parent
        .spawn((
            Button,
            slot,
            tip,
            Node {
                width: Val::Px(size),
                height: Val::Px(size),
                border: UiRect::all(Val::Px(2.0)),
                padding: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            BackgroundColor(WELL),
            BorderColor::all(edge),
        ))
        .with_children(|s| {
            let Some(it) = item else { return };
            let fill = Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            };
            match it.kind {
                ItemKind::Gear(_) => {
                    s.spawn((fill, ImageNode::default(), UiArt::crop(it.icon, [0.0, 1.0, 0.0, 1.0])));
                }
                ItemKind::Skill(_) => {
                    if let Some(spell) = it.spell() {
                        s.spawn((
                            fill,
                            ImageNode {
                                color: Color::srgba(0.0, 0.0, 0.0, 0.6),
                                ..default()
                            },
                            SpellIcon(spell),
                        ));
                    }
                    if it.level > 1 {
                        // The rank, bottom right.
                        s.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                right: Val::Px(2.0),
                                bottom: Val::Px(0.0),
                                ..default()
                            },
                            Text::new(it.level.to_string()),
                            TextFont {
                                font_size: 12.0,
                                ..default()
                            },
                            TextColor(Color::WHITE),
                            TextShadow {
                                offset: Vec2::splat(1.0),
                                color: Color::BLACK,
                            },
                        ));
                    }
                }
            }
        });
}

/// The buff a stat borrows its icon from.
fn stat_spell(stat: Stat) -> u32 {
    data::PASSIVES
        .iter()
        .find(|p| p.stat == stat)
        .map_or(19740, |p| p.spell)
}

/// The tree: dotted paths first, the nodes over them.
fn spawn_tree(tree: &mut ChildSpawnerCommands, run: &Run) {
    for &(a, b) in LINKS {
        let (pa, pb) = (NODES[a].at, NODES[b].at);
        let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
        let len = (dx * dx + dy * dy).sqrt();
        let color = match (run.has_node(a), run.has_node(b)) {
            (true, true) => hud::GOLD_TONE,
            (true, false) | (false, true) => Color::srgba(0.85, 0.75, 0.45, 0.55),
            _ => Color::srgba(0.55, 0.55, 0.55, 0.3),
        };
        let steps = (len / 7.0) as i32;
        for k in 1..steps {
            let t = k as f32 / steps as f32;
            let (x, y) = (pa.0 + dx * t, pa.1 + dy * t);
            tree.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(x - 1.5),
                    top: Val::Px(y - 1.5),
                    width: Val::Px(3.0),
                    height: Val::Px(3.0),
                    ..default()
                },
                BackgroundColor(color),
            ));
        }
    }
    for (i, node) in NODES.iter().enumerate() {
        let size = if i == 0 {
            22.0
        } else if node.notable {
            40.0
        } else {
            30.0
        };
        let taken = run.has_node(i);
        let open = run.can_take(i) && run.points > 0;
        let edge = if taken {
            hud::GOLD_TONE
        } else if open {
            GREEN
        } else {
            EMPTY_EDGE
        };
        tree.spawn((
            Button,
            SheetSlot::Node(i),
            TipFor::Node(i),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(node.at.0 - size / 2.0),
                top: Val::Px(node.at.1 - size / 2.0),
                width: Val::Px(size),
                height: Val::Px(size),
                border: UiRect::all(Val::Px(if node.notable { 3.0 } else { 2.0 })),
                border_radius: BorderRadius::all(Val::Percent(50.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(if i == 0 { hud::GOLD_TONE } else { WELL }),
            BorderColor::all(edge),
        ))
        .with_children(|n| {
            if i == 0 {
                return;
            }
            n.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..default()
                },
                ImageNode {
                    color: Color::srgba(0.0, 0.0, 0.0, 0.6),
                    ..default()
                },
                SpellIcon(stat_spell(node.stat)),
            ));
            if !taken {
                // Not yet taken: dimmed, less so when it can be.
                n.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, if open { 0.25 } else { 0.6 })),
                ));
            }
        });
    }
}
