//! Local mod: Town Sanctuary, Map/Exit Portals, Quartermaster Merchant, Stash Chest,
//! and Recall-to-Town (`T`).

use benilla_world::collision::WorldCollision;
use benilla_world::world_point::WorldPoint;
use bevy::prelude::*;

use super::cards::Rarity;
use super::data;
use super::enemies::{Dying, Enemy, Gem};
use super::hero::{self, Hero};
use super::hud::{self, HudFont, SpellIcon, TipFor, UiArt};
use super::items::{self, GroundItem, Item, ItemKind, Slot, BAG_SLOTS};
use super::layout::ZoneLayouts;
use super::units::{self, flat, wow_to_bevy, yaw_toward, PlayerSpec};
use super::{AreaMode, Phase, Rng, Run, Selection};

/// Hero walk radius around the Town Sanctuary centerpiece.
pub(super) const TOWN_LEASH: f32 = 24.0;
/// Hero lateral walk corridor radius around the linear road polyline.
pub(super) const ROAD_HALF_WIDTH: f32 = 34.0;
/// Number of shared stash slots.
pub(super) const STASH_SLOTS: usize = 36;
/// Number of merchant items stocked per tier/restock.
const MERCHANT_SLOTS: usize = 8;
const RESTOCK_COST: u32 = 50;
const GAMBLE_COST: u32 = 75;

/// Marks static Town Sanctuary scenery/NPCs (kept until stage changes).
#[derive(Component)]
pub(super) struct TownEntity;

/// Marks the boss-slain Exit Portal on the road.
#[derive(Component)]
pub(super) struct ExitPortal;

/// Marks portals / visual markers whose M2 collider should be stripped so the hero never bounces off.
#[derive(Component)]
pub(super) struct NoCollider;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum InteractKind {
    MapPortal,
    Merchant,
    GemVendor,
    Stash,
    ExitPortal,
}

#[derive(Component, Clone, Copy)]
pub(super) struct Interactable {
    pub kind: InteractKind,
    pub radius: f32,
}

#[derive(Clone, Debug)]
pub(super) struct InteractTarget {
    pub kind: InteractKind,
    pub prompt: String,
}

#[derive(Resource, Default)]
pub(super) struct NearbyInteractable(pub Option<InteractTarget>);

/// Shared Stash Chest (persists across road runs, tiers, and deaths).
#[derive(Resource)]
pub(super) struct Stash {
    pub slots: Vec<Option<Item>>,
    pub version: u32,
}

impl Default for Stash {
    fn default() -> Self {
        Self {
            slots: vec![None; STASH_SLOTS],
            version: 0,
        }
    }
}

impl Stash {
    pub(super) fn deposit(&mut self, item: Item) -> bool {
        if self.slots.len() < STASH_SLOTS {
            self.slots.resize(STASH_SLOTS, None);
        }
        let Some(free) = self.slots.iter_mut().find(|s| s.is_none()) else {
            return false;
        };
        *free = Some(item);
        self.version += 1;
        true
    }

    pub(super) fn withdraw(&mut self, idx: usize) -> Option<Item> {
        let it = self.slots.get_mut(idx).and_then(Option::take)?;
        self.version += 1;
        Some(it)
    }
}

/// Merchant shop inventory.
#[derive(Resource, Default)]
pub(super) struct MerchantStock {
    pub items: Vec<Option<Item>>,
    pub stock_tier: u32,
    pub version: u32,
}

pub(super) fn item_price(it: &Item) -> u32 {
    (it.value() * 3).max(15)
}

impl MerchantStock {
    pub(super) fn refresh(&mut self, rng: &mut Rng, tier: u32, class_pool: &[&'static str]) {
        self.items.clear();
        let ilvl = (tier.max(1) * 2).saturating_sub(1).max(1);
        for &slot in &Slot::ALL {
            let base_idx = rng.index(slot.bases().len());
            let r = rng.f32();
            let rarity = if r < 0.08 + tier as f32 * 0.02 {
                Rarity::Epic
            } else if r < 0.35 {
                Rarity::Rare
            } else {
                Rarity::Uncommon
            };
            self.items.push(Some(items::roll_gear_for_level(
                rng,
                ilvl,
                slot,
                base_idx,
                rarity,
            )));
        }
        let mut picked_skills: Vec<&'static str> = Vec::new();
        for _ in 0..2 {
            let avail: Vec<&'static str> = class_pool
                .iter()
                .copied()
                .filter(|k| !picked_skills.contains(k))
                .collect();
            if avail.is_empty() {
                self.items.push(None);
            } else {
                let key = avail[rng.index(avail.len())];
                picked_skills.push(key);
                self.items.push(Some(Item::skill(key, 1)));
            }
        }
        self.items.truncate(MERCHANT_SLOTS);
        self.stock_tier = tier;
        self.version += 1;
    }

    pub(super) fn ensure_stocked(&mut self, rng: &mut Rng, tier: u32, class_pool: &[&'static str]) {
        if self.items.is_empty() || self.stock_tier != tier {
            self.refresh(rng, tier, class_pool);
        }
    }
}

pub(super) fn town_pos(stage: usize, layouts: &ZoneLayouts) -> Vec3 {
    let stage = stage.min(data::MAPS.len() - 1);
    let map = &data::MAPS[stage];
    let wc = layouts
        .by_map
        .get(stage)
        .map_or(map.center, |l| l.effective_town_world(map.center));
    wow_to_bevy(wc)
}

pub(super) fn road_start_pos(stage: usize, layouts: &ZoneLayouts) -> Vec3 {
    let stage = stage.min(data::MAPS.len() - 1);
    let map = &data::MAPS[stage];
    let pts = layouts
        .by_map
        .get(stage)
        .map(|l| l.effective_road_world(map.center))
        .unwrap_or_else(|| vec![[map.center[0] + 30.0, map.center[1], map.center[2]]]);
    wow_to_bevy(pts[0])
}

pub(super) fn boss_pos(stage: usize, layouts: &ZoneLayouts) -> Vec3 {
    let stage = stage.min(data::MAPS.len() - 1);
    let map = &data::MAPS[stage];
    let wc = layouts
        .by_map
        .get(stage)
        .map_or([map.center[0] + 120.0, map.center[1], map.center[2]], |l| {
            l.effective_boss_world(map.center)
        });
    wow_to_bevy(wc)
}

/// Horizontal distance to the active road's polyline segments; used to keep the player in the
/// crafted linear corridor while allowing full movement from Road Start to Boss Arena.
pub(super) fn nearest_point_on_road(stage: usize, layouts: &ZoneLayouts, pos: Vec3) -> Vec3 {
    let stage = stage.min(data::MAPS.len() - 1);
    let map = &data::MAPS[stage];
    let pts: Vec<Vec3> = layouts
        .by_map
        .get(stage)
        .map(|l| l.effective_road_world(map.center))
        .unwrap_or_else(|| {
            vec![
                [map.center[0] + 30.0, map.center[1], map.center[2]],
                [map.center[0] + 120.0, map.center[1], map.center[2]],
            ]
        })
        .into_iter()
        .map(wow_to_bevy)
        .collect();
    if pts.is_empty() {
        return hero::arena(map);
    }
    let p = flat(pos);
    let mut best = flat(pts[0]);
    let mut best_d2 = best.distance_squared(p);
    for w in pts.windows(2) {
        let a = flat(w[0]);
        let b = flat(w[1]);
        let ab = b - a;
        let len2 = ab.length_squared();
        let proj = if len2 < 1e-4 {
            a
        } else {
            let t = (p - a).dot(ab) / len2;
            a + ab * t.clamp(0.0, 1.0)
        };
        let d2 = proj.distance_squared(p);
        if d2 < best_d2 {
            best_d2 = d2;
            best = proj;
        }
    }
    best
}

pub(super) fn teleport_hero(
    tf: &mut Transform,
    hm: &mut Hero,
    mut target: Vec3,
    world: &WorldPoint,
    collision: &WorldCollision,
) {
    target.y = hero::surface_height_near(collision, world, target, target.y);
    tf.translation = target;
    hm.airborne = false;
    hm.vy = 0.0;
    hm.steep_support = false;
    hm.wedge_still = 0;
    hm.last_pos = Some(target);
}

pub(super) fn enter_road(
    run: &mut Run,
    stage: usize,
    layouts: &ZoneLayouts,
    tf: &mut Transform,
    hm: &mut Hero,
    world: &WorldPoint,
    collision: &WorldCollision,
) {
    let start = road_start_pos(stage, layouts);
    teleport_hero(tf, hm, start, world, collision);
    run.area = AreaMode::Road { tier: run.tier };
    run.banner = Some((
        format!("{} — Tier {} — Follow the road & defeat the Boss!", data::MAPS[stage].name, run.tier),
        4.0,
    ));
}

pub(super) fn recall_to_town(
    run: &mut Run,
    stage: usize,
    layouts: &ZoneLayouts,
    tf: &mut Transform,
    hm: &mut Hero,
    world: &WorldPoint,
    collision: &WorldCollision,
) {
    let tpos = town_pos(stage, layouts);
    teleport_hero(tf, hm, tpos, world, collision);
    run.area = AreaMode::Town;
    run.hp = run.stats().max_hp;
    run.dead_t = None;
    run.banner = Some(("Returned to Town Sanctuary".into(), 2.5));
}

fn ground_at(
    collision: &WorldCollision,
    world: &WorldPoint,
    base: Vec3,
    fallback_y: f32,
) -> Vec3 {
    let y = hero::surface_height_near(collision, world, base, fallback_y);
    Vec3::new(base.x, y, base.z)
}

/// Spawn Town Sanctuary props (Campfire, Map Portal, Quartermaster NPC, Stash Chest) once the
/// terrain under Town lands, and spawn the Exit Portal at the Boss Arena once the Boss is slain.
#[allow(clippy::too_many_arguments)]
pub(super) fn sync_town_entities(
    mut commands: Commands,
    selection: Res<Selection>,
    layouts: Res<ZoneLayouts>,
    mut run: ResMut<Run>,
    world: WorldPoint,
    collision: WorldCollision,
    existing_town: Query<Entity, With<TownEntity>>,
    existing_exit: Query<Entity, With<ExitPortal>>,
    mut spawned_stage: Local<Option<usize>>,
) {
    let stage = selection.stage.min(data::MAPS.len() - 1);
    if *spawned_stage != Some(stage) {
        for e in &existing_town {
            commands.entity(e).despawn();
        }
        *spawned_stage = None;
        let tpos = town_pos(stage, &layouts);
        if let Some(ty) = world.terrain_height_under(tpos) {
            if collision
                .ray_body(Vec3::new(tpos.x, ty + 4.0, tpos.z), Dir3::NEG_Y, 14.0)
                .is_some()
            {
                let map = &data::MAPS[stage];
                let tw = layouts
                    .by_map
                    .get(stage)
                    .map_or(map.center, |l| l.effective_town_world(map.center));
                let town_pt = |dx: f32, dy: f32| wow_to_bevy([tw[0] + dx, tw[1] + dy, ty]);

                let fire_pos = ground_at(&collision, &world, town_pt(2.6, 0.0), ty);

                // Cozy campfire slightly north of the hero spawn so the hero never stands inside flames
                let fire = units::spawn_prop(&mut commands, run.guid(), 192, 0.85, fire_pos, 0.0);
                commands.entity(fire).insert(TownEntity);

                // North: Hero-sized glowing Arcane Portal + flanking magic braziers
                let portal_pos = ground_at(&collision, &world, town_pt(7.5, 0.0), fire_pos.y);
                let portal =
                    units::spawn_prop(&mut commands, run.guid(), 1167, 0.16, portal_pos, 0.0);
                commands.entity(portal).insert((
                    TownEntity,
                    NoCollider,
                    Interactable {
                        kind: InteractKind::MapPortal,
                        radius: 4.5,
                    },
                ));
                for (b_dy, b_yaw) in [(-2.6, 0.3), (2.6, -0.3)] {
                    let bp = ground_at(&collision, &world, town_pt(7.0, b_dy), portal_pos.y);
                    let br = units::spawn_prop(&mut commands, run.guid(), 194, 0.85, bp, b_yaw);
                    commands.entity(br).insert(TownEntity);
                }

                // East (-dy): Quartermaster Marcus (armor/gear merchant) + anvil
                let merch_pos = ground_at(&collision, &world, town_pt(2.2, -5.2), fire_pos.y);
                let merch_yaw = yaw_toward(flat(tpos - merch_pos));
                let m_equip =
                    super::wardrobe::npc_outfit_pairs(2183, 1883, 2164, 2094, 6255, 679, 0);
                let merch = units::spawn_player(
                    &mut commands,
                    &PlayerSpec {
                        serial: run.guid(),
                        display: 49,
                        scale: 1.0,
                        level: 60,
                        faction: units::FACTION_FRIENDLY,
                        bytes0: 1 | (1 << 8),
                        player_bytes: 2 | (2 << 8) | (3 << 16) | (1 << 24),
                        player_bytes2: 0,
                        sheath: 0,
                        npc_flags: 128,
                        unit_flags: 0,
                        visible_items: &m_equip,
                        run_entity: false,
                    },
                    merch_pos,
                    merch_yaw,
                );
                commands.entity(merch).insert((
                    TownEntity,
                    Interactable {
                        kind: InteractKind::Merchant,
                        radius: 4.5,
                    },
                ));
                let anvil_pos = ground_at(&collision, &world, town_pt(3.6, -6.4), merch_pos.y);
                let anvil = units::spawn_prop(&mut commands, run.guid(), 166, 0.85, anvil_pos, 0.5);
                commands.entity(anvil).insert(TownEntity);

                // South-West (-dx, +dy): Arcanist Lyra (Support Gem Vendor)
                let lyra_pos = ground_at(&collision, &world, town_pt(-4.2, 4.4), fire_pos.y);
                let lyra_yaw = yaw_toward(flat(tpos - lyra_pos));
                let l_equip = super::wardrobe::npc_outfit_pairs(3216, 1880, 2164, 2198, 0, 1190, 0);
                let lyra = units::spawn_player(
                    &mut commands,
                    &PlayerSpec {
                        serial: run.guid(),
                        display: 50,
                        scale: 1.0,
                        level: 60,
                        faction: units::FACTION_FRIENDLY,
                        bytes0: 1 | (8 << 8) | (1 << 16),
                        player_bytes: 1 | (2 << 8) | (4 << 16) | (3 << 24),
                        player_bytes2: 0,
                        sheath: 0,
                        npc_flags: 128,
                        unit_flags: 0,
                        visible_items: &l_equip,
                        run_entity: false,
                    },
                    lyra_pos,
                    lyra_yaw,
                );
                commands.entity(lyra).insert((
                    TownEntity,
                    Interactable {
                        kind: InteractKind::GemVendor,
                        radius: 4.5,
                    },
                ));

                // West (+dy): Waist-high Stash Chest + crate
                let stash_pos = ground_at(&collision, &world, town_pt(2.2, 5.2), fire_pos.y);
                let stash_yaw = yaw_toward(flat(tpos - stash_pos));
                let stash =
                    units::spawn_prop(&mut commands, run.guid(), 51, 0.28, stash_pos, stash_yaw);
                commands.entity(stash).insert((
                    TownEntity,
                    Interactable {
                        kind: InteractKind::Stash,
                        radius: 4.5,
                    },
                ));
                let crate_pos = ground_at(&collision, &world, town_pt(3.6, 6.4), stash_pos.y);
                let cr = units::spawn_prop(&mut commands, run.guid(), 31, 1.05, crate_pos, -0.4);
                commands.entity(cr).insert(TownEntity);

                *spawned_stage = Some(stage);
            }
        }
    }

    // Spawn the Exit Portal in the Boss Arena once the road Boss is slain.
    let need_exit = matches!(run.area, AreaMode::Road { .. }) && run.road_boss_slain;
    if need_exit && existing_exit.is_empty() {
        let bp = boss_pos(stage, &layouts);
        let p = ground_at(&collision, &world, bp, bp.y);
        let portal = units::spawn_object(&mut commands, run.guid(), 672, 1.0, p);
        commands.entity(portal).insert((
            ExitPortal,
            NoCollider,
            Interactable {
                kind: InteractKind::ExitPortal,
                radius: 4.8,
            },
        ));
    } else if !need_exit && !existing_exit.is_empty() {
        for e in &existing_exit {
            commands.entity(e).despawn();
        }
    }
}

pub(super) fn activate_interactable(
    kind: InteractKind,
    commands: &mut Commands,
    run: &mut Run,
    rng: &mut Rng,
    selection: &Selection,
    layouts: &ZoneLayouts,
    merchant: &mut MerchantStock,
    spawner: &mut super::enemies::Spawner,
    next: &mut NextState<Phase>,
    world: &WorldPoint,
    collision: &WorldCollision,
    tf: &mut Transform,
    hm: &mut Hero,
    road_entities: &[Entity],
) {
    let stage = selection.stage.min(data::MAPS.len() - 1);
    match kind {
        InteractKind::MapPortal => {
            if run.road_boss_slain {
                run.tier += 1;
                run.road_boss_slain = false;
                run.road_seeded = false;
                spawner.clear_camps();
                for &e in road_entities {
                    commands.entity(e).despawn();
                }
                merchant.refresh(rng, run.tier, run.class.pool);
            }
            enter_road(run, stage, layouts, tf, hm, world, collision);
        }
        InteractKind::ExitPortal => {
            run.tier += 1;
            run.road_boss_slain = false;
            run.road_seeded = false;
            spawner.clear_camps();
            for &e in road_entities {
                commands.entity(e).despawn();
            }
            merchant.refresh(rng, run.tier, run.class.pool);
            enter_road(run, stage, layouts, tf, hm, world, collision);
        }
        InteractKind::Merchant => {
            merchant.ensure_stocked(rng, run.tier, run.class.pool);
            next.set(Phase::Merchant);
        }
        InteractKind::GemVendor => {
            next.set(Phase::GemVendor);
        }
        InteractKind::Stash => {
            next.set(Phase::Stash);
        }
    }
}

/// Detect nearby interactables, handle `[E]` interact and `[T]` recall-to-town.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn update_interactables(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    selection: Res<Selection>,
    layouts: Res<ZoneLayouts>,
    mut merchant: ResMut<MerchantStock>,
    mut spawner: ResMut<super::enemies::Spawner>,
    mut nearby: ResMut<NearbyInteractable>,
    world: WorldPoint,
    collision: WorldCollision,
    mut hero_q: Query<(&mut Transform, &mut Hero)>,
    interactables: Query<(&Transform, &Interactable), Without<Hero>>,
    clear_on_advance: Query<
        Entity,
        Or<(With<Enemy>, With<Dying>, With<Gem>, With<GroundItem>, With<ExitPortal>)>,
    >,
) {
    if *phase.get() != Phase::Playing || run.dead_t.is_some() {
        if nearby.0.is_some() {
            nearby.0 = None;
        }
        return;
    }
    let Ok((mut tf, mut hm)) = hero_q.single_mut() else {
        return;
    };
    let hpos = tf.translation;
    let stage = selection.stage.min(data::MAPS.len() - 1);

    let closest = interactables
        .iter()
        .filter_map(|(itf, ia)| {
            let d = flat(itf.translation - hpos).length();
            (d <= ia.radius).then_some((d, *ia))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, ia)| ia);

    nearby.0 = closest.map(|ia| {
        let prompt = match ia.kind {
            InteractKind::MapPortal => {
                let tier = if run.road_boss_slain {
                    run.tier + 1
                } else {
                    run.tier
                };
                format!("[E] Enter {} (Tier {tier})", data::MAPS[stage].name)
            }
            InteractKind::ExitPortal => {
                format!("[E] Enter Portal to Tier {}", run.tier + 1)
            }
            InteractKind::Merchant => "[E] Talk to Quartermaster (Shop)".into(),
            InteractKind::GemVendor => "[E] Arcanist Lyra (Support Gems)".into(),
            InteractKind::Stash => "[E] Open Stash Chest".into(),
        };
        InteractTarget {
            kind: ia.kind,
            prompt,
        }
    });

    if keys.just_pressed(KeyCode::KeyT) && matches!(run.area, AreaMode::Road { .. }) {
        recall_to_town(&mut run, stage, &layouts, &mut tf, &mut hm, &world, &collision);
        return;
    }

    if keys.just_pressed(KeyCode::KeyE) {
        if let Some(ia) = closest {
            let entities: Vec<Entity> = clear_on_advance.iter().collect();
            activate_interactable(
                ia.kind,
                &mut commands,
                &mut run,
                &mut rng,
                &selection,
                &layouts,
                &mut merchant,
                &mut spawner,
                &mut next,
                &world,
                &collision,
                &mut tf,
                &mut hm,
                &entities,
            );
        }
    }
}

// ── Merchant & Stash UI ──────────────────────────────────────────────────────────────────────────

const EDGE: Color = Color::srgb(0.55, 0.45, 0.25);
const EMPTY_EDGE: Color = Color::srgb(0.32, 0.26, 0.18);
const PANEL: Color = Color::srgba(0.07, 0.045, 0.03, 0.97);
const BTN_BG: Color = Color::srgba(0.16, 0.09, 0.05, 0.95);
const BTN_HOT: Color = Color::srgba(0.32, 0.17, 0.08, 0.98);
const WELL: Color = Color::srgba(0.0, 0.0, 0.0, 0.55);
const GREEN: Color = Color::srgb(0.12, 1.0, 0.0);

#[derive(Component)]
pub(super) struct MerchantRoot;
#[derive(Component)]
pub(super) struct MerchantBody;

#[derive(Component)]
pub(super) struct StashRoot;
#[derive(Component)]
pub(super) struct StashBody;

#[derive(Component)]
pub(super) struct GemVendorRoot;
#[derive(Component)]
pub(super) struct GemVendorBody;

#[derive(Component, Clone, Copy)]
pub(super) enum GemAction {
    Buy(super::gems::SupportKind),
    Close,
}

#[derive(Component, Clone, Copy)]
pub(super) enum MerchantAction {
    Buy(usize),
    SellBag(usize),
    Restock,
    Gamble,
    SellCommons,
    FullHeal,
    Close,
}

#[derive(Component, Clone, Copy)]
pub(super) enum StashAction {
    Withdraw(usize),
    Deposit(usize),
    Close,
}

pub(super) fn setup_town_ui(mut commands: Commands) {
    for (kind, z) in [(0u8, 426i32), (1, 427), (2, 428)] {
        let mut root = commands.spawn((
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
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.62)),
            GlobalZIndex(z),
            Visibility::Hidden,
        ));
        match kind {
            0 => { root.insert(MerchantRoot); }
            1 => { root.insert(StashRoot); }
            _ => { root.insert(GemVendorRoot); }
        };
        root.with_children(|r| {
            let mut body = r.spawn(Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(8.0),
                ..default()
            });
            match kind {
                0 => { body.insert(MerchantBody); }
                1 => { body.insert(StashBody); }
                _ => { body.insert(GemVendorBody); }
            };
        });
    }
}

pub(super) fn shop_keys(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
) {
    if matches!(
        phase.get(),
        Phase::Merchant | Phase::GemVendor | Phase::Stash
    ) && (keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::KeyE))
    {
        next.set(Phase::Playing);
    }
}

pub(super) fn merchant_clicks(
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut run: ResMut<Run>,
    mut rng: ResMut<Rng>,
    mut merchant: ResMut<MerchantStock>,
    spells: Option<Res<crate::ui_action::Spells>>,
    mut actions: Query<(&Interaction, &MerchantAction, &mut BackgroundColor)>,
) {
    if *phase.get() != Phase::Merchant {
        return;
    }
    let left = mouse.just_pressed(MouseButton::Left);
    let right = mouse.just_pressed(MouseButton::Right);
    let mut picked = None;
    for (interaction, action, mut bg) in &mut actions {
        match interaction {
            Interaction::Hovered => {
                if !matches!(action, MerchantAction::Buy(_) | MerchantAction::SellBag(_)) {
                    bg.0 = BTN_HOT;
                }
                if left || right {
                    picked = Some((*action, left));
                }
            }
            Interaction::Pressed => {
                if !matches!(action, MerchantAction::Buy(_) | MerchantAction::SellBag(_)) {
                    bg.0 = BTN_HOT;
                }
                if left || right {
                    picked = Some((*action, left));
                }
            }
            Interaction::None => {
                if !matches!(action, MerchantAction::Buy(_) | MerchantAction::SellBag(_)) {
                    bg.0 = BTN_BG;
                }
            }
        }
    }
    let Some((action, is_left)) = picked else {
        return;
    };
    let msg: Option<String> = match action {
        MerchantAction::Buy(i) if is_left => {
            if let Some(Some(it)) = merchant.items.get(i).cloned() {
                let price = item_price(&it);
                if run.gold < price {
                    Some(format!("Need {price} gold"))
                } else {
                    let name = items::item_name(&it, spells.as_deref());
                    match run.take(it) {
                        items::Taken::Full => Some("Bag is full!".into()),
                        res => {
                            run.gold -= price;
                            merchant.items[i] = None;
                            merchant.version += 1;
                            Some(match res {
                                items::Taken::Equipped => format!("Bought & equipped {name}"),
                                items::Taken::Ranked(r) => format!("{name} reaches rank {r}!"),
                                _ => format!("Bought {name}"),
                            })
                        }
                    }
                }
            } else {
                None
            }
        }
        MerchantAction::SellBag(i) => run.sell(i).map(|g| format!("Sold for {g} gold")),
        MerchantAction::Restock if is_left => {
            if run.gold < RESTOCK_COST {
                Some(format!("Need {RESTOCK_COST} gold to restock"))
            } else {
                run.gold -= RESTOCK_COST;
                merchant.refresh(&mut rng, run.tier, run.class.pool);
                Some("Quartermaster unpacked fresh wares!".into())
            }
        }
        MerchantAction::Gamble if is_left => {
            if run.gold < GAMBLE_COST {
                Some(format!("Need {GAMBLE_COST} gold to gamble"))
            } else if run.inv.bag_full() {
                Some("Your bag is full!".into())
            } else {
                run.gold -= GAMBLE_COST;
                let slot = Slot::ALL[rng.index(Slot::ALL.len())];
                let base = rng.index(slot.bases().len());
                let r = rng.f32();
                let rarity = if r < 0.08 {
                    Rarity::Legendary
                } else if r < 0.30 {
                    Rarity::Epic
                } else if r < 0.70 {
                    Rarity::Rare
                } else {
                    Rarity::Uncommon
                };
                let rolled = items::roll_gear_specific(
                    &mut rng,
                    ((run.tier.saturating_sub(1)) as f32 * 90.0).min(800.0),
                    slot,
                    base,
                    rarity,
                );
                let name = rolled.name.clone();
                let _ = run.take(rolled);
                Some(format!("Mystery roll: {name}!"))
            }
        }
        MerchantAction::SellCommons if is_left => {
            let mut sold = 0u32;
            let mut total = 0u32;
            for idx in 0..BAG_SLOTS {
                let is_common = run
                    .inv
                    .bag
                    .get(idx)
                    .and_then(|s| s.as_ref())
                    .is_some_and(|it| it.rarity == Rarity::Common);
                if is_common {
                    if let Some(g) = run.sell(idx) {
                        sold += 1;
                        total += g;
                    }
                }
            }
            if sold > 0 {
                Some(format!("Sold {sold} common items for {total} gold"))
            } else {
                Some("No common items to sell".into())
            }
        }
        MerchantAction::FullHeal if is_left => {
            run.hp = run.stats().max_hp;
            Some("Restored to full health".into())
        }
        MerchantAction::Close if is_left => {
            next.set(Phase::Playing);
            None
        }
        _ => None,
    };
    if let Some(m) = msg {
        run.banner = Some((m, 3.0));
        run.version += 1;
    }
}

pub(super) fn stash_clicks(
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut run: ResMut<Run>,
    mut stash: ResMut<Stash>,
    spells: Option<Res<crate::ui_action::Spells>>,
    mut actions: Query<(&Interaction, &StashAction, &mut BackgroundColor)>,
) {
    if *phase.get() != Phase::Stash || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let mut picked = None;
    for (interaction, action, mut bg) in &mut actions {
        match interaction {
            Interaction::Hovered | Interaction::Pressed => {
                if matches!(action, StashAction::Close) {
                    bg.0 = BTN_HOT;
                }
                picked = Some(*action);
            }
            Interaction::None => {
                if matches!(action, StashAction::Close) {
                    bg.0 = BTN_BG;
                }
            }
        }
    }
    let Some(action) = picked else { return };
    let msg: Option<String> = match action {
        StashAction::Withdraw(i) => {
            if run.inv.bag_full() {
                Some("Your bag is full!".into())
            } else if let Some(it) = stash.withdraw(i) {
                let name = items::item_name(&it, spells.as_deref());
                match run.take(it) {
                    items::Taken::Full => None,
                    _ => Some(format!("Withdrew {name}")),
                }
            } else {
                None
            }
        }
        StashAction::Deposit(i) => {
            if let Some(it) = run.inv.bag.get_mut(i).and_then(Option::take) {
                let name = items::item_name(&it, spells.as_deref());
                if stash.deposit(it) {
                    Some(format!("Stored {name} in Stash"))
                } else {
                    Some("Stash is full!".into())
                }
            } else {
                None
            }
        }
        StashAction::Close => {
            next.set(Phase::Playing);
            None
        }
    };
    if let Some(m) = msg {
        run.banner = Some((m, 3.0));
        run.version += 1;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_merchant(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    merchant: Res<MerchantStock>,
    font: Option<Res<HudFont>>,
    spells: Option<Res<crate::ui_action::Spells>>,
    mut root: Query<(&mut Visibility, &mut Node), With<MerchantRoot>>,
    body: Query<Entity, With<MerchantBody>>,
    mut built: Local<Option<(u32, u32)>>,
) {
    let on = *phase.get() == Phase::Merchant;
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
    let stamp = (run.version, merchant.version);
    if *built == Some(stamp) {
        return;
    }
    let (Some(font), Ok(body)) = (font, body.single()) else {
        return;
    };
    *built = Some(stamp);
    let f = &font.0;

    commands.entity(body).despawn_related::<Children>();
    commands.entity(body).with_children(|b| {
        b.spawn((
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(22.0),
                padding: UiRect::all(Val::Px(16.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(EDGE),
        ))
        .with_children(|panel| {
            // Left column: Merchant Wares
            panel
                .spawn(Node {
                    width: Val::Px(320.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn(hud::text_bundle(
                        f,
                        "Quartermaster Marcus",
                        20.0,
                        hud::GOLD_TONE,
                    ));
                    col.spawn(hud::text_bundle(
                        f,
                        format!("Tier {} Stock  (click an item to buy)", merchant.stock_tier.max(1)),
                        12.0,
                        hud::DIM_GREY,
                    ));
                    for (i, slot) in merchant.items.iter().enumerate() {
                        match slot {
                            Some(it) => {
                                let price = item_price(it);
                                let can_buy = run.gold >= price;
                                let name = items::item_name(it, spells.as_deref());
                                col.spawn((
                                    Button,
                                    MerchantAction::Buy(i),
                                    TipFor::Merchant(i),
                                    Node {
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::SpaceBetween,
                                        padding: UiRect::all(Val::Px(4.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(3.0)),
                                        ..default()
                                    },
                                    BackgroundColor(WELL),
                                    BorderColor::all(it.rarity.color()),
                                ))
                                .with_children(|row| {
                                    row.spawn(Node {
                                        align_items: AlignItems::Center,
                                        column_gap: Val::Px(8.0),
                                        ..default()
                                    })
                                    .with_children(|left| {
                                        spawn_item_icon(left, it, 32.0);
                                        left.spawn(hud::text_bundle(f, name, 12.0, it.rarity.color()));
                                    });
                                    row.spawn(hud::text_bundle(
                                        f,
                                        format!("{price}g"),
                                        12.0,
                                        if can_buy {
                                            hud::GOLD_TONE
                                        } else {
                                            Color::srgb(0.95, 0.35, 0.35)
                                        },
                                    ));
                                });
                            }
                            None => {
                                col.spawn((
                                    Node {
                                        padding: UiRect::all(Val::Px(6.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        border_radius: BorderRadius::all(Val::Px(3.0)),
                                        ..default()
                                    },
                                    BackgroundColor(WELL),
                                    BorderColor::all(EMPTY_EDGE),
                                ))
                                .with_children(|r| {
                                    r.spawn(hud::text_bundle(f, "— Sold —", 12.0, hud::DIM_GREY));
                                });
                            }
                        }
                    }
                    col.spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(6.0),
                        row_gap: Val::Px(6.0),
                        margin: UiRect::top(Val::Px(4.0)),
                        ..default()
                    })
                    .with_children(|btns| {
                        shop_btn(btns, f, MerchantAction::Restock, &format!("Restock ({RESTOCK_COST}g)"), Color::WHITE);
                        shop_btn(btns, f, MerchantAction::Gamble, &format!("Mystery Gear ({GAMBLE_COST}g)"), hud::GOLD_TONE);
                        shop_btn(btns, f, MerchantAction::FullHeal, "Heal (Free)", GREEN);
                    });
                });

            // Right column: Bag for selling
            panel
                .spawn(Node {
                    width: Val::Px(290.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        width: Val::Percent(100.0),
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(hud::text_bundle(f, "Your Bag (sell)", 16.0, hud::GOLD_TONE));
                        hdr.spawn(hud::text_bundle(
                            f,
                            format!("Gold {}", run.gold),
                            15.0,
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
                            let edge = item.map_or(EMPTY_EDGE, |it| it.rarity.color());
                            grid.spawn((
                                Button,
                                MerchantAction::SellBag(i),
                                TipFor::Bag(i),
                                Node {
                                    width: Val::Px(44.0),
                                    height: Val::Px(44.0),
                                    border: UiRect::all(Val::Px(2.0)),
                                    padding: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BackgroundColor(WELL),
                                BorderColor::all(edge),
                            ))
                            .with_children(|s| {
                                if let Some(it) = item {
                                    spawn_item_icon(s, it, 38.0);
                                }
                            });
                        }
                    });
                    col.spawn(Node {
                        column_gap: Val::Px(8.0),
                        margin: UiRect::top(Val::Px(6.0)),
                        ..default()
                    })
                    .with_children(|row| {
                        shop_btn(row, f, MerchantAction::SellCommons, "Sell All Common", Color::WHITE);
                        shop_btn(row, f, MerchantAction::Close, "Close", hud::DIM_GREY);
                    });
                });
        });
        if let Some((msg, _)) = &run.banner {
            b.spawn(hud::centered_bundle(f, msg.clone(), 15.0, hud::GOLD_TONE));
        }
        b.spawn(hud::centered_bundle(
            f,
            "Click ware: buy   |   Click bag item: sell   |   E or Esc: close",
            13.0,
            hud::DIM_GREY,
        ));
    });
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_stash(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    stash: Res<Stash>,
    font: Option<Res<HudFont>>,
    mut root: Query<(&mut Visibility, &mut Node), With<StashRoot>>,
    body: Query<Entity, With<StashBody>>,
    mut built: Local<Option<(u32, u32)>>,
) {
    let on = *phase.get() == Phase::Stash;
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
    let stamp = (run.version, stash.version);
    if *built == Some(stamp) {
        return;
    }
    let (Some(font), Ok(body)) = (font, body.single()) else {
        return;
    };
    *built = Some(stamp);
    let f = &font.0;

    commands.entity(body).despawn_related::<Children>();
    commands.entity(body).with_children(|b| {
        b.spawn((
            Node {
                flex_direction: FlexDirection::Row,
                column_gap: Val::Px(22.0),
                padding: UiRect::all(Val::Px(16.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(EDGE),
        ))
        .with_children(|panel| {
            // Left: 36-slot Stash Chest
            panel
                .spawn(Node {
                    width: Val::Px(295.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn(hud::text_bundle(f, "Stash Chest (36 slots)", 18.0, hud::GOLD_TONE));
                    col.spawn(Node {
                        flex_wrap: FlexWrap::Wrap,
                        column_gap: Val::Px(4.0),
                        row_gap: Val::Px(4.0),
                        width: Val::Px(6.0 * 44.0 + 5.0 * 4.0),
                        ..default()
                    })
                    .with_children(|grid| {
                        for i in 0..STASH_SLOTS {
                            let item = stash.slots.get(i).and_then(Option::as_ref);
                            let edge = item.map_or(EMPTY_EDGE, |it| it.rarity.color());
                            grid.spawn((
                                Button,
                                StashAction::Withdraw(i),
                                TipFor::Stash(i),
                                Node {
                                    width: Val::Px(44.0),
                                    height: Val::Px(44.0),
                                    border: UiRect::all(Val::Px(2.0)),
                                    padding: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BackgroundColor(WELL),
                                BorderColor::all(edge),
                            ))
                            .with_children(|s| {
                                if let Some(it) = item {
                                    spawn_item_icon(s, it, 38.0);
                                }
                            });
                        }
                    });
                });

            // Right: Hero Bag
            panel
                .spawn(Node {
                    width: Val::Px(295.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn(Node {
                        justify_content: JustifyContent::SpaceBetween,
                        width: Val::Percent(100.0),
                        ..default()
                    })
                    .with_children(|hdr| {
                        hdr.spawn(hud::text_bundle(f, "Your Bag (click to store)", 16.0, hud::GOLD_TONE));
                        hdr.spawn(hud::text_bundle(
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
                            let edge = item.map_or(EMPTY_EDGE, |it| it.rarity.color());
                            grid.spawn((
                                Button,
                                StashAction::Deposit(i),
                                TipFor::Bag(i),
                                Node {
                                    width: Val::Px(44.0),
                                    height: Val::Px(44.0),
                                    border: UiRect::all(Val::Px(2.0)),
                                    padding: UiRect::all(Val::Px(1.0)),
                                    ..default()
                                },
                                BackgroundColor(WELL),
                                BorderColor::all(edge),
                            ))
                            .with_children(|s| {
                                if let Some(it) = item {
                                    spawn_item_icon(s, it, 38.0);
                                }
                            });
                        }
                    });
                    col.spawn((
                        Button,
                        StashAction::Close,
                        Node {
                            align_self: AlignSelf::FlexEnd,
                            margin: UiRect::top(Val::Px(8.0)),
                            padding: UiRect::axes(Val::Px(14.0), Val::Px(5.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(3.0)),
                            ..default()
                        },
                        BackgroundColor(BTN_BG),
                        BorderColor::all(EDGE),
                    ))
                    .with_children(|c| {
                        c.spawn(hud::text_bundle(f, "Close", 12.0, Color::WHITE));
                    });
                });
        });
        if let Some((msg, _)) = &run.banner {
            b.spawn(hud::centered_bundle(f, msg.clone(), 15.0, hud::GOLD_TONE));
        }
        b.spawn(hud::centered_bundle(
            f,
            "Click stash: withdraw   |   Click bag: store   |   E or Esc: close",
            13.0,
            hud::DIM_GREY,
        ));
    });
}

fn spawn_item_icon(parent: &mut ChildSpawnerCommands, it: &Item, size: f32) {
    let fill = Node {
        width: Val::Px(size),
        height: Val::Px(size),
        ..default()
    };
    match it.kind {
        ItemKind::Gear(_) | ItemKind::Support(_) => {
            parent.spawn((fill, ImageNode::default(), UiArt::crop(it.icon, [0.0, 1.0, 0.0, 1.0])));
        }
        ItemKind::Skill(_) => {
            if let Some(spell) = it.spell() {
                parent.spawn((
                    fill,
                    ImageNode {
                        color: Color::srgba(0.0, 0.0, 0.0, 0.6),
                        ..default()
                    },
                    SpellIcon(spell),
                ));
            }
        }
    }
}

pub(super) fn gem_vendor_clicks(
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut run: ResMut<Run>,
    mut actions: Query<(&Interaction, &GemAction, &mut BackgroundColor)>,
) {
    if *phase.get() != Phase::GemVendor || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let mut picked = None;
    for (inter, action, mut bg) in &mut actions {
        match inter {
            Interaction::Hovered | Interaction::Pressed => {
                if matches!(action, GemAction::Close) {
                    bg.0 = BTN_HOT;
                }
                picked = Some(*action);
            }
            Interaction::None => {
                if matches!(action, GemAction::Close) {
                    bg.0 = BTN_BG;
                }
            }
        }
    }
    let Some(action) = picked else { return };
    match action {
        GemAction::Buy(kind) => {
            let price = kind.price();
            if run.gold < price {
                run.banner = Some((format!("Need {price} gold for {}", kind.name()), 3.0));
            } else if run.inv.bag_put(Item::support(kind)).is_err() {
                run.banner = Some(("Your backpack is full!".into(), 3.0));
            } else {
                run.gold -= price;
                run.version += 1;
                run.banner = Some((format!("Bought {} (Open Inventory [I] to socket)", kind.name()), 3.5));
            }
        }
        GemAction::Close => next.set(Phase::Playing),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_gem_vendor(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    font: Option<Res<HudFont>>,
    mut root: Query<(&mut Visibility, &mut Node), With<GemVendorRoot>>,
    body: Query<Entity, With<GemVendorBody>>,
    mut built: Local<Option<(u32, u32)>>,
) {
    let on = *phase.get() == Phase::GemVendor;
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
    let stamp = (run.version, run.gold);
    if *built == Some(stamp) {
        return;
    }
    let (Some(font), Ok(body)) = (font, body.single()) else {
        return;
    };
    *built = Some(stamp);
    let f = &font.0;

    commands.entity(body).despawn_related::<Children>();
    commands.entity(body).with_children(|b| {
        b.spawn((
            Node {
                width: Val::Px(740.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(18.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(EDGE),
        ))
        .with_children(|panel| {
            panel
                .spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|hdr| {
                    hdr.spawn(hud::text_bundle(
                        f,
                        "Arcanist Lyra  —  Support Gems",
                        20.0,
                        Color::srgb(0.55, 0.80, 1.0),
                    ));
                    hdr.spawn(hud::text_bundle(
                        f,
                        format!("Gold: {}g", run.gold),
                        16.0,
                        hud::GOLD_TONE,
                    ));
                });

            panel.spawn(hud::text_bundle(
                f,
                "Support Gems link to matching Active Skills inside Inventory [I] (2 sockets per skill).",
                12.0,
                hud::DIM_GREY,
            ));

            panel
                .spawn(Node {
                    width: Val::Percent(100.0),
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: Val::Px(10.0),
                    row_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|grid| {
                    for &gem in super::gems::ALL_SUPPORTS {
                        let price = gem.price();
                        let can_buy = run.gold >= price;
                        grid.spawn((
                            Button,
                            GemAction::Buy(gem),
                            TipFor::Support(gem),
                            Node {
                                width: Val::Px(340.0),
                                padding: UiRect::all(Val::Px(8.0)),
                                justify_content: JustifyContent::SpaceBetween,
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(8.0),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(WELL),
                            BorderColor::all(gem.color()),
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
                                        width: Val::Px(34.0),
                                        height: Val::Px(34.0),
                                        ..default()
                                    },
                                    ImageNode::default(),
                                    UiArt::crop(gem.icon(), [0.0, 1.0, 0.0, 1.0]),
                                ));
                                left.spawn(Node {
                                    flex_direction: FlexDirection::Column,
                                    row_gap: Val::Px(2.0),
                                    ..default()
                                })
                                .with_children(|txt| {
                                    txt.spawn(hud::text_bundle(f, gem.name(), 12.5, gem.color()));
                                    txt.spawn(hud::text_bundle(f, gem.tag_requirement(), 10.5, hud::DIM_GREY));
                                });
                            });
                            row.spawn(hud::text_bundle(
                                f,
                                format!("{price}g"),
                                13.0,
                                if can_buy {
                                    hud::GOLD_TONE
                                } else {
                                    Color::srgb(0.95, 0.35, 0.35)
                                },
                            ));
                        });
                    }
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
                            .unwrap_or("Click any gem to buy into your Backpack."),
                        12.0,
                        hud::GOLD_TONE,
                    ));
                    ftr.spawn((
                        Button,
                        GemAction::Close,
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

fn shop_btn(
    parent: &mut ChildSpawnerCommands,
    f: &Handle<Font>,
    action: MerchantAction,
    label: &str,
    color: Color,
) {
    parent
        .spawn((
            Button,
            action,
            Node {
                padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(3.0)),
                ..default()
            },
            BackgroundColor(BTN_BG),
            BorderColor::all(EDGE),
        ))
        .with_children(|b| {
            b.spawn(hud::text_bundle(f, label.to_string(), 12.0, color));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stash_deposit_withdraw_and_merchant_pricing_work() {
        let mut rng = Rng::default();
        let mut stash = Stash::default();
        let sword = items::roll_gear_specific(&mut rng, 0.0, Slot::Weapon, 1, Rarity::Rare);
        let name = sword.name.clone();
        assert!(item_price(&sword) >= 15);
        assert!(stash.deposit(sword));
        assert_eq!(stash.slots[0].as_ref().unwrap().name, name);
        let back = stash.withdraw(0).unwrap();
        assert_eq!(back.name, name);
        assert!(stash.slots[0].is_none());
    }
}
