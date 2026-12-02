//! Local mod: Smith Argus's forge (E beside him in town). Pick a piece of gear from the bag, then
//! reforge its bonuses, raise its rarity, or imbue a build-defining special, all for gold.
//! Local mod (VISION 9.4): the bench column adds one exact affix per item from the recipes the
//! atlas has taught (each map's first clear teaches one), and removes it again for free.

use bevy::prelude::*;

use super::hud::{self, HudFont, TipFor};
use super::items::{self, Craft, ItemKind};
use super::{Phase, Rng, Run};

const EDGE: Color = Color::srgb(0.55, 0.45, 0.25);
const EMPTY_EDGE: Color = Color::srgb(0.32, 0.26, 0.18);
const PANEL: Color = Color::srgba(0.07, 0.045, 0.03, 0.97);
const BTN_BG: Color = Color::srgba(0.16, 0.09, 0.05, 0.95);
const WELL: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);
const GREEN: Color = Color::srgb(0.12, 1.0, 0.0);
const RED: Color = Color::srgb(0.95, 0.35, 0.35);
const FORGE_ORANGE: Color = Color::srgb(1.0, 0.62, 0.25);

/// Local mod: the crafting orbs, one per craft, in [`Craft`] order. An orb pays for its craft
/// instead of gold.
pub(super) const ORB_NAMES: [&str; 3] = ["Orb of Reforging", "Orb of Ascension", "Orb of Imbuing"];

/// The orb that pays for a craft; Augment and Annul take gold only.
fn orb_for(what: Craft) -> Option<usize> {
    match what {
        Craft::Reforge => Some(0),
        Craft::Upgrade => Some(1),
        Craft::Imbue => Some(2),
        Craft::Augment | Craft::Annul => None,
    }
}

#[derive(Component)]
pub(super) struct ForgeRoot;
#[derive(Component)]
pub(super) struct ForgeBody;

/// Which bag slot is on the anvil.
#[derive(Resource, Default)]
pub(super) struct ForgeState {
    pub selected: Option<usize>,
}

#[derive(Component, Clone, Copy)]
pub(super) enum ForgeAction {
    Select(usize),
    Do(Craft),
    /// Local mod (VISION 9.4): craft bench recipe `k`, or strip the crafted affix.
    Bench(usize),
    Unbench,
    /// Local mod (VISION 9.2): polish a support gem (+5% quality).
    Polish,
    /// Local mod (VISION 12.2): two off-class set pieces for one of the hero's own set.
    Transmute,
    Close,
}

/// Whether bench recipe `k` is known: the first clear of atlas map `k` teaches it.
pub(super) fn recipe_known(run: &Run, k: usize) -> bool {
    super::waypoint::zone_of(k).is_some_and(|i| super::waypoint::best_tier(run, i) >= 1)
}

pub(super) fn setup_forge(mut commands: Commands) {
    commands
        .spawn((
            ForgeRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.62)),
            GlobalZIndex(429),
            Visibility::Hidden,
        ))
        .with_children(|r| {
            r.spawn((
                ForgeBody,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    ..default()
                },
            ));
        });
}

pub(super) fn forge_clicks(
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    mut state: ResMut<ForgeState>,
    actions: Query<(&Interaction, &ForgeAction)>,
) {
    if *phase.get() != Phase::Forge || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some((_, &action)) = actions.iter().find(|(i, _)| **i != Interaction::None) else {
        return;
    };
    match action {
        ForgeAction::Select(i) => {
            state.selected = Some(i);
            run.version += 1;
        }
        ForgeAction::Close => next.set(Phase::Playing),
        ForgeAction::Transmute => {
            let Some(i) = state.selected else { return };
            let cost = run
                .inv
                .bag
                .get(i)
                .and_then(Option::as_ref)
                .map_or(0, |it| super::sets::transmute_cost(it.item_level));
            let class_id = run.class.id;
            let msg = if run.gold < cost {
                format!("Transmuting costs {cost} gold.")
            } else {
                let r = &mut *run;
                match super::sets::transmute(&mut rng, &mut r.inv.bag, &r.inv.gear, i, class_id) {
                    Ok(piece) => {
                        r.gold -= cost;
                        format!("Transmuted into {}!", piece.name)
                    }
                    Err(why) => why.to_string(),
                }
            };
            run.banner = Some((msg, 3.0));
            run.version += 1;
        }
        ForgeAction::Polish => {
            let Some(i) = state.selected else { return };
            let gold = run.gold;
            let r = &mut *run;
            let msg = match r.inv.bag.get_mut(i).and_then(Option::as_mut) {
                Some(it) if matches!(it.kind, ItemKind::Support(_)) => {
                    match super::gems::polish_cost(it.level) {
                        Err(why) => why.to_string(),
                        Ok(c) if c > gold => format!("Polishing costs {c} gold."),
                        Ok(c) => {
                            it.level = (it.level + super::gems::POLISH_STEP).min(super::gems::MAX_QUALITY);
                            r.gold -= c;
                            format!("{} polished to {}% quality", it.name, it.level)
                        }
                    }
                }
                _ => "Pick a support gem from your bag to polish.".to_string(),
            };
            run.banner = Some((msg, 3.0));
            run.version += 1;
        }
        ForgeAction::Bench(_) | ForgeAction::Unbench => {
            let Some(i) = state.selected else {
                run.banner = Some(("Pick a piece of gear from your bag first.".into(), 3.0));
                run.version += 1;
                return;
            };
            let known = matches!(action, ForgeAction::Bench(k) if recipe_known(&run, k));
            let gold = run.gold;
            let r = &mut *run;
            let msg = match (action, r.inv.bag.get_mut(i).and_then(Option::as_mut)) {
                (_, None) => "That slot is empty.".to_string(),
                (ForgeAction::Unbench, Some(it)) => {
                    if items::bench_remove(it) {
                        format!("Crafted affix removed: {}", it.name)
                    } else {
                        "This item has no crafted affix.".to_string()
                    }
                }
                (ForgeAction::Bench(k), Some(it)) => {
                    let stat = items::RECIPES[k];
                    match items::bench_cost(it, stat) {
                        _ if !known => format!(
                            "Not learned yet: clear {} first.",
                            super::waypoint::ATLAS_PATH[k]
                        ),
                        Err(why) => why.to_string(),
                        Ok(cost) if cost > gold => format!("That bench craft costs {cost} gold."),
                        Ok(cost) => {
                            items::bench_craft(it, stat);
                            let name = it.name.clone();
                            r.gold -= cost;
                            format!("Crafted {} onto {name}", items::mod_text(stat, items::bench_value(stat, it.item_level)))
                        }
                    }
                }
                _ => return,
            };
            run.banner = Some((msg, 3.0));
            run.version += 1;
        }
        ForgeAction::Do(what) => {
            let Some(i) = state.selected else {
                run.banner = Some(("Pick a piece of gear from your bag first.".into(), 3.0));
                run.version += 1;
                return;
            };
            let gold = run.gold;
            let msg = match run.inv.bag.get(i).and_then(Option::as_ref).map(|it| what.cost(it)) {
                None => "That slot is empty.".to_string(),
                Some(Err(why)) => why.to_string(),
                Some(Ok(cost)) if cost > gold && orb_for(what).is_none_or(|o| run.orbs[o] == 0) => {
                    match orb_for(what) {
                        Some(o) => format!("{} costs {cost} gold or one {}.", what.label(), ORB_NAMES[o]),
                        None => format!("{} costs {cost} gold.", what.label()),
                    }
                }
                Some(Ok(cost)) => {
                    // An orb pays first; gold only when out of orbs.
                    match orb_for(what).filter(|&o| run.orbs[o] > 0) {
                        Some(o) => run.orbs[o] -= 1,
                        None => run.gold -= cost,
                    }
                    let r = &mut *run;
                    let it = r.inv.bag[i].as_mut().expect("checked above");
                    items::craft(&mut rng, it, what);
                    format!("{} done: {}", what.label(), it.name)
                }
            };
            run.banner = Some((msg, 3.0));
            run.version += 1;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_forge(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    state: Res<ForgeState>,
    font: Option<Res<HudFont>>,
    mut root: Query<(&mut Visibility, &mut Node), With<ForgeRoot>>,
    body: Query<Entity, With<ForgeBody>>,
    mut built: Local<Option<(u32, u32, Option<usize>)>>,
) {
    let on = *phase.get() == Phase::Forge;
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
    let stamp = (run.version, run.gold, state.selected);
    if *built == Some(stamp) {
        return;
    }
    let (Some(font), Ok(body)) = (font, body.single()) else {
        return;
    };
    *built = Some(stamp);
    let f = &font.0;
    let selected = state
        .selected
        .and_then(|i| run.inv.bag.get(i).and_then(Option::as_ref).map(|it| (i, it)))
        .filter(|(_, it)| matches!(it.kind, ItemKind::Gear(_) | ItemKind::Support(_)));

    commands.entity(body).despawn_related::<Children>();
    commands.entity(body).with_children(|b| {
        b.spawn((
            Node {
                width: Val::Px(1010.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(18.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(FORGE_ORANGE),
        ))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(hud::text_bundle(f, "Smith Argus  —  The Forge", 20.0, FORGE_ORANGE));
                    hdr.spawn(hud::text_bundle(
                        f,
                        format!(
                            "Gold: {}g   Orbs: {} / {} / {}",
                            run.gold, run.orbs[0], run.orbs[1], run.orbs[2]
                        ),
                        16.0,
                        hud::GOLD_TONE,
                    ));
                });
            panel.spawn(hud::text_bundle(
                f,
                "Pick gear from your bag, then pay to reshape it; pick a support gem to polish it. Uniques are beyond the forge.",
                12.0,
                hud::DIM_GREY,
            ));

            panel
                .spawn(Node {
                    column_gap: Val::Px(18.0),
                    ..default()
                })
                .with_children(|row| {
                    // The bag's gear.
                    row.spawn(Node {
                        width: Val::Px(6.0 * 46.0 + 5.0 * 5.0),
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(5.0),
                        row_gap: Val::Px(5.0),
                        align_content: AlignContent::FlexStart,
                        ..default()
                    })
                    .with_children(|grid| {
                        for i in 0..items::BAG_SLOTS {
                            let item = run.inv.bag.get(i).and_then(Option::as_ref);
                            let gear = item.filter(|it| {
                                matches!(it.kind, ItemKind::Gear(_) | ItemKind::Support(_))
                            });
                            let picked = selected.is_some_and(|(s, _)| s == i);
                            let edge = match gear {
                                _ if picked => hud::GOLD_TONE,
                                Some(it) => it.rarity.color(),
                                None => EMPTY_EDGE,
                            };
                            let mut slot = grid.spawn((
                                Node {
                                    width: Val::Px(46.0),
                                    height: Val::Px(46.0),
                                    border: UiRect::all(Val::Px(if picked { 3.0 } else { 2.0 })),
                                    padding: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BackgroundColor(WELL),
                                BorderColor::all(edge),
                            ));
                            if let Some(it) = gear {
                                slot.insert((Button, ForgeAction::Select(i), TipFor::Bag(i)));
                                slot.with_children(|s| super::town::spawn_item_icon(s, it, 40.0));
                            }
                        }
                    });

                    // The anvil: the picked item and what can be done to it.
                    row.spawn(Node {
                        width: Val::Px(400.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|col| {
                        let Some((_, it)) = selected else {
                            col.spawn(hud::text_bundle(
                                f,
                                "Select a piece of gear on the left.",
                                14.0,
                                hud::DIM_GREY,
                            ));
                            return;
                        };
                        // Local mod (VISION 9.2): a support gem on the anvil can only be polished.
                        if let ItemKind::Support(g) = it.kind {
                            col.spawn(hud::text_bundle(f, it.name.clone(), 16.0, g.color()));
                            col.spawn(hud::text_bundle(f, g.summary(), 12.0, hud::DIM_GREY));
                            col.spawn(hud::text_bundle(
                                f,
                                format!("Quality {}% / {}%", it.level, super::gems::MAX_QUALITY),
                                13.0,
                                GREEN,
                            ));
                            let (cost_text, ok) = match super::gems::polish_cost(it.level) {
                                Ok(c) => (format!("{c}g"), run.gold >= c),
                                Err(why) => (why.to_string(), false),
                            };
                            col.spawn((
                                Button,
                                ForgeAction::Polish,
                                Node {
                                    margin: UiRect::top(Val::Px(4.0)),
                                    padding: UiRect::all(Val::Px(7.0)),
                                    justify_content: JustifyContent::SpaceBetween,
                                    column_gap: Val::Px(12.0),
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(BTN_BG),
                                BorderColor::all(if ok { FORGE_ORANGE } else { EMPTY_EDGE }),
                            ))
                            .with_children(|l| {
                                l.spawn(hud::text_bundle(
                                    f,
                                    "Polish (+5% quality: 2.5% more damage)",
                                    13.0,
                                    if ok { Color::WHITE } else { hud::DIM_GREY },
                                ));
                                l.spawn(hud::text_bundle(f, cost_text, 12.0, if ok { hud::GOLD_TONE } else { RED }));
                            });
                            return;
                        }
                        col.spawn(hud::text_bundle(f, it.name.clone(), 16.0, it.rarity.color()));
                        col.spawn(hud::text_bundle(
                            f,
                            format!("Item level {}", it.item_level),
                            11.0,
                            hud::DIM_GREY,
                        ));
                        for &(stat, v) in &it.mods {
                            col.spawn(hud::text_bundle(f, items::mod_text(stat, v), 12.5, GREEN));
                        }
                        // Local mod (VISION 12.2): another class's set piece can be transmuted.
                        let own = super::sets::own_set(run.class.id);
                        if let (Some((s, _)), Some(own)) = (super::sets::set_of(&it.name), own) {
                            if s != own {
                                let sel = selected.map_or(0, |(i, _)| i);
                                let cost = super::sets::transmute_cost(it.item_level);
                                let partner = super::sets::transmute_partner(&run.inv.bag, sel, run.class.id);
                                let ok = partner.is_ok() && run.gold >= cost;
                                let note = match partner {
                                    Ok(_) if run.gold < cost => format!("{cost}g (not enough gold)"),
                                    Ok(_) => format!("{cost}g"),
                                    Err(why) => why.to_string(),
                                };
                                col.spawn((
                                    Button,
                                    ForgeAction::Transmute,
                                    Node {
                                        margin: UiRect::top(Val::Px(4.0)),
                                        padding: UiRect::all(Val::Px(7.0)),
                                        flex_direction: FlexDirection::Column,
                                        row_gap: Val::Px(2.0),
                                        border: UiRect::all(Val::Px(1.5)),
                                        border_radius: BorderRadius::all(Val::Px(4.0)),
                                        ..default()
                                    },
                                    BackgroundColor(BTN_BG),
                                    BorderColor::all(if ok { GREEN } else { EMPTY_EDGE }),
                                ))
                                .with_children(|l| {
                                    l.spawn(hud::text_bundle(
                                        f,
                                        format!(
                                            "Transmute: this and another class's set piece for a missing piece of {}",
                                            super::sets::SETS[own].name
                                        ),
                                        13.0,
                                        if ok { Color::WHITE } else { hud::DIM_GREY },
                                    ));
                                    l.spawn(hud::text_bundle(f, note, 12.0, if ok { hud::GOLD_TONE } else { RED }));
                                });
                            }
                        }
                        for what in [
                            Craft::Reforge,
                            Craft::Upgrade,
                            Craft::Imbue,
                            Craft::Augment,
                            Craft::Annul,
                        ] {
                            let orbs = orb_for(what).map_or(0, |o| run.orbs[o]);
                            let (cost_text, ok) = match what.cost(it) {
                                Ok(_) if orbs > 0 => (format!("1 orb ({orbs} held)"), true),
                                Ok(c) => (format!("{c}g"), run.gold >= c),
                                Err(why) => (why.to_string(), false),
                            };
                            col.spawn((
                                Button,
                                ForgeAction::Do(what),
                                Node {
                                    margin: UiRect::top(Val::Px(4.0)),
                                    padding: UiRect::all(Val::Px(7.0)),
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(2.0),
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(BTN_BG),
                                BorderColor::all(if ok { FORGE_ORANGE } else { EMPTY_EDGE }),
                            ))
                            .with_children(|btn| {
                                btn.spawn(Node {
                                    justify_content: JustifyContent::SpaceBetween,
                                    column_gap: Val::Px(12.0),
                                    ..default()
                                })
                                .with_children(|l| {
                                    l.spawn(hud::text_bundle(
                                        f,
                                        what.label(),
                                        13.5,
                                        if ok { Color::WHITE } else { hud::DIM_GREY },
                                    ));
                                    l.spawn(hud::text_bundle(
                                        f,
                                        cost_text,
                                        12.0,
                                        if ok { hud::GOLD_TONE } else { RED },
                                    ));
                                });
                                btn.spawn(hud::text_bundle(f, what.blurb(), 10.5, hud::DIM_GREY));
                            });
                        }
                    });

                    // Local mod (VISION 9.4): the bench: exact affixes learned from first clears.
                    row.spawn(Node {
                        width: Val::Px(230.0),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(4.0),
                        ..default()
                    })
                    .with_children(|col| {
                        col.spawn(hud::text_bundle(f, "Crafting Bench", 15.0, FORGE_ORANGE));
                        col.spawn(hud::text_bundle(
                            f,
                            "One exact affix per item. Each map's first clear teaches a recipe.",
                            10.5,
                            hud::DIM_GREY,
                        ));
                        let it = selected.map(|(_, it)| it);
                        for (k, &stat) in items::RECIPES.iter().enumerate() {
                            let known = recipe_known(&run, k);
                            let ilvl = it.map_or(1, |it| it.item_level);
                            let side = match items::affix_side(stat) {
                                Some(items::Side::Prefix) => "prefix",
                                _ => "suffix",
                            };
                            let (title, cost_text, ok) = if !known {
                                (
                                    format!("? ({side})"),
                                    format!("clear {}", super::waypoint::ATLAS_PATH[k]),
                                    false,
                                )
                            } else {
                                let title = format!("{} ({side})", items::mod_text(stat, items::bench_value(stat, ilvl)));
                                match it.map(|it| items::bench_cost(it, stat)) {
                                    None => (title, String::new(), false),
                                    Some(Ok(c)) => (title, format!("{c}g"), run.gold >= c),
                                    Some(Err(why)) => (title, why.to_string(), false),
                                }
                            };
                            col.spawn((
                                Button,
                                ForgeAction::Bench(k),
                                Node {
                                    padding: UiRect::all(Val::Px(5.0)),
                                    flex_direction: FlexDirection::Column,
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(3.0)),
                                    ..default()
                                },
                                BackgroundColor(BTN_BG),
                                BorderColor::all(if ok { FORGE_ORANGE } else { EMPTY_EDGE }),
                            ))
                            .with_children(|btn| {
                                btn.spawn(hud::text_bundle(
                                    f,
                                    title,
                                    12.0,
                                    if ok { Color::WHITE } else { hud::DIM_GREY },
                                ));
                                if !cost_text.is_empty() {
                                    btn.spawn(hud::text_bundle(
                                        f,
                                        cost_text,
                                        10.5,
                                        if ok { hud::GOLD_TONE } else { RED },
                                    ));
                                }
                            });
                        }
                        if it.is_some_and(|it| it.tiers.contains(&items::CRAFTED_TIER)) {
                            col.spawn((
                                Button,
                                ForgeAction::Unbench,
                                Node {
                                    margin: UiRect::top(Val::Px(4.0)),
                                    padding: UiRect::all(Val::Px(5.0)),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(3.0)),
                                    ..default()
                                },
                                BackgroundColor(BTN_BG),
                                BorderColor::all(EDGE),
                            ))
                            .with_child(hud::text_bundle(f, "Remove crafted affix (free)", 12.0, Color::WHITE));
                        }
                    });
                });

            panel
                .spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    margin: UiRect::top(Val::Px(4.0)),
                    ..default()
                })
                .with_children(|ftr| {
                    ftr.spawn(hud::text_bundle(
                        f,
                        run.banner
                            .as_ref()
                            .map(|(m, _)| m.as_str())
                            .unwrap_or("Hover an item for its full tooltip."),
                        12.0,
                        hud::GOLD_TONE,
                    ));
                    ftr.spawn((
                        Button,
                        ForgeAction::Close,
                        Node {
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(5.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(3.0)),
                            ..default()
                        },
                        BackgroundColor(BTN_BG),
                        BorderColor::all(EDGE),
                    ))
                    .with_child(hud::text_bundle(f, "Close (E)", 12.0, Color::WHITE));
                });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::super::cards::Rarity;
    use super::super::data::Stat;
    use super::super::items::{craft, roll_gear_for_level, Slot};
    use super::*;

    #[test]
    fn forge_upgrades_reforges_and_imbues() {
        let mut rng = Rng::default();
        let mut it = roll_gear_for_level(&mut rng, 5, Slot::Feet, 0, Rarity::Common);
        assert!(Craft::Imbue.cost(&it).is_err(), "common gear takes no special");
        assert!(Craft::Upgrade.cost(&it).is_ok());
        craft(&mut rng, &mut it, Craft::Upgrade);
        assert_eq!(it.rarity, Rarity::Uncommon);
        assert!(it.mods.len() >= 2, "an uncommon rolls its implicit plus one");
        craft(&mut rng, &mut it, Craft::Imbue);
        let specials = it
            .mods
            .iter()
            .filter(|(s, _)| {
                matches!(
                    s,
                    Stat::LifeLeech
                        | Stat::LifeOnKill
                        | Stat::Thorns
                        | Stat::Dodge
                        | Stat::Fortify
                        | Stat::MagicFind
                        | Stat::GoldFind
                        | Stat::SkillLevels
                        | Stat::Projectiles
                        | Stat::BossDamage
                )
            })
            .count();
        assert_eq!(specials, 1);
        let before = it.rarity;
        craft(&mut rng, &mut it, Craft::Reforge);
        assert_eq!(it.rarity, before, "reforge keeps the rarity");
        let mut epic = roll_gear_for_level(&mut rng, 5, Slot::Ring, 0, Rarity::Epic);
        assert!(Craft::Upgrade.cost(&epic).is_err(), "epic is the forge's ceiling");
        craft(&mut rng, &mut epic, Craft::Reforge);
        assert_eq!(epic.rarity, Rarity::Epic);
    }

    #[test]
    fn the_bench_adds_one_exact_affix_and_removes_it_free() {
        let mut rng = Rng::default();
        let mut it = roll_gear_for_level(&mut rng, 10, Slot::Head, 0, Rarity::Rare);
        // Clear the item's ranked affixes so both sides have room.
        while it.tiers.iter().any(|t| *t > 0) {
            craft(&mut rng, &mut it, Craft::Annul);
        }
        let before = it.mods.len();
        let stat = items::RECIPES
            .into_iter()
            .find(|s| !it.mods.iter().any(|m| m.0 == *s))
            .expect("a recipe the item lacks");
        let cost = items::bench_cost(&it, stat).expect("room on an annulled rare");
        assert_eq!(cost, 40 + 10 * it.item_level);
        items::bench_craft(&mut it, stat);
        assert_eq!(it.mods.len(), before + 1);
        assert_eq!(*it.tiers.last().unwrap(), items::CRAFTED_TIER);
        let other = items::RECIPES.into_iter().find(|s| *s != stat && !it.mods.iter().any(|m| m.0 == *s));
        assert!(other.is_none_or(|o| items::bench_cost(&it, o).is_err()), "one bench affix per item");
        assert!(items::bench_remove(&mut it));
        assert_eq!(it.mods.len(), before);
        assert!(!items::bench_remove(&mut it));
        // A bench craft is a solid T3, not a jackpot.
        let v = items::bench_value(Stat::Damage, 10);
        assert!(v > 10.0 && v < 60.0, "bench damage at ilvl 10: {v}");
        let mut run = Run::default();
        assert!(!recipe_known(&run, 0));
        if let Some(i) = super::super::waypoint::zone_of(0) {
            if run.zone_best.len() <= i {
                run.zone_best.resize(i + 1, 0);
            }
            run.zone_best[i] = 1;
            assert!(recipe_known(&run, 0));
        }
    }

    #[test]
    fn augment_adds_and_annul_removes_a_ranked_affix() {
        let mut rng = Rng::default();
        let mut it = items::roll_gear_for_level(&mut rng, 30, items::Slot::Chest, 0, Rarity::Rare);
        // Annul until bare, then augment back up to the cap.
        while Craft::Annul.cost(&it).is_ok() {
            let before = it.mods.len();
            items::craft(&mut rng, &mut it, Craft::Annul);
            assert_eq!(it.mods.len(), before - 1);
            assert_eq!(it.mods.len(), it.tiers.len());
        }
        let mut added = 0;
        while Craft::Augment.cost(&it).is_ok() && added < 10 {
            items::craft(&mut rng, &mut it, Craft::Augment);
            added += 1;
        }
        assert_eq!(added, 2 * items::MAX_PER_SIDE, "a Rare fills three prefixes and three suffixes");
        assert!(Craft::Augment.cost(&it).is_err(), "full items refuse Augment");
    }
}
