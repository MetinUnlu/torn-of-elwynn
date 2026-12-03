//! Warcraft Survivors: a top-down survival mode on the benilla world, started by
//! [`crate::run_survivors`]. There is no server: the hero, the enemies and the spells are local
//! entities dressed by the same attach, animation and spell-visual systems a streamed unit gets,
//! on a battleground picked at the menu ([`data::MAPS`]), with the player controller and FrameXML
//! off ([`crate::run_mode::CaptureMode`]).

mod abilities;
mod admin;
mod auto;
mod balance;
mod beams;
mod boss_bar;
mod boss_twists;
mod collection;
mod objectives;
mod options;
mod cards;
mod combat;
mod data;
mod enemies;
mod feel;
mod foebars;
mod fill;
mod gems;
mod grade;
mod help;
mod hero;
mod forge;
mod hud;
mod items;
mod layout;
mod menu;
mod minimap;
mod mobility;
mod potions;
mod road_events;
mod save;
mod sets;
mod tips;
mod sheet;
mod town;
mod town_scene;
mod tree;
mod units;
mod wardrobe;
mod waypoint;
mod worldmap;

use benilla_world::schedule::WorldStage;
use bevy::prelude::*;

use data::{AbilityDef, ClassDef, PassiveDef};

/// Set by [`crate::run_survivors`] before the app builds. wasm32 has no process environment, so
/// the flag lives here; `WOW_SURVIVORS` (`?survivors=1` / `__wenilla_env.survivors` on the web)
/// still turns it on from outside.
pub(crate) static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn active() -> bool {
    ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
        || crate::webenv::var("WOW_SURVIVORS").is_some()
}

pub(crate) struct SurvivorsPlugin;

impl Plugin for SurvivorsPlugin {
    fn build(&self, app: &mut App) {
        // Present before `OnEnter(InWorld)`, where the UI lifecycle decides not to load FrameXML.
        app.insert_resource(crate::run_mode::CaptureMode)
            .add_plugins(grade::plugin)
            .init_state::<Phase>()
            .init_resource::<Rng>()
            .init_resource::<Selection>()
            .init_resource::<Run>()
            .init_resource::<hero::CamRig>()
            .init_resource::<hero::HeroCapsule>()
            .init_resource::<hero::AimPoint>()
            .init_resource::<combat::Combat>()
            .init_resource::<abilities::PendingHits>()
            .init_resource::<enemies::Spawner>()
            .init_resource::<hud::Offer>()
            .init_resource::<cards::PendingPick>()
            .init_resource::<admin::AdminState>()
            .init_resource::<sheet::SheetState>()
            .init_resource::<tree::SkillTreeState>()
            .init_resource::<town::Stash>()
            .init_resource::<town::MerchantStock>()
            .init_resource::<town::NearbyInteractable>()
            .add_message::<abilities::Hit>()
            .add_message::<enemies::Loot>()
            .add_plugins(bevy::ui_render::UiMaterialPlugin::<hud::SweepUiMaterial>::default())
            .add_plugins(bevy::ui_render::UiMaterialPlugin::<fill::FillMaterial>::default())
            .add_systems(Startup, (hud::setup_hud, layout::load_zone_layouts))
            .add_systems(Update, hero::daylight)
            .add_systems(
                Update,
                (
                    hero::drop_stray_buttons,
                    hero::aim_cursor,
                    mobility::cast_mobility,
                    combat::combat_input,
                    hero::drive_hero,
                    hero::place_camera,
                )
                    .chain()
                    .in_set(WorldStage::Input),
            )
            .add_systems(
                Update,
                (
                    enemies::spawn_enemies,
                    enemies::move_enemies,
                    abilities::cast_abilities,
                    abilities::tick_areas,
                    abilities::apply_hits,
                    enemies::tick_marks,
                    enemies::drop_loot,
                    items::drop_items,
                    enemies::collect_gems,
                    items::collect_items,
                    hero::hero_vitals,
                )
                    .chain()
                    .after(WorldStage::Input)
                    .run_if(in_state(Phase::Playing))
                    // Entering a battleground raises its loading screen: the run waits behind it.
                    .run_if(|l: Res<crate::loading_screen::LoadingScreen>| !l.covering()),
            )
            .add_systems(
                Update,
                (
                    enemies::reap_dead,
                    enemies::still_gems,
                    layout::strip_pickup_colliders,
                )
                    .after(WorldStage::Input),
            )
            .add_systems(
                Update,
                (
                    // Local mod: nested, as a chained tuple holds at most 20 systems.
                    (
                        hero::follow_map,
                        layout::sync_zone_props,
                        town::sync_town_entities,
                        town::update_interactables,
                        wardrobe::register_wardrobe_templates_once,
                        wardrobe::sync_hero_equipment,
                    )
                        .chain(),
                    hud::menu_preview,
                    hud::buttons,
                    hud::keys,
                    hud::refresh_menu,
                    menu::restore_pick,
                    menu::build_menu,
                    menu::menu_clicks,
                    menu::refresh_menu_ui.before(crate::glue::GlueVisuals),
                    cards::deal_cards,
                    cards::choose_card,
                    cards::animate_cards,
                    hud::refresh_hud,
                    hud::refresh_results,
                    hud::fill_icons,
                    hud::update_cooldown_sweeps,
                    hud::refresh_mobility,
                    hud::show_panels,
                )
                    .chain()
                    .after(WorldStage::Input),
            )
            .add_systems(
                Update,
                (
                    hud::apply_ui_scale,
                    hud::fill_art,
                    hud::xp_hover,
                    hud::icon_tooltip,
                    hud::hero_plate,
                    minimap::map_buttons,
                    minimap::zone_text,
                    minimap::compose,
                )
                    .chain()
                    .after(hud::show_panels),
            )
            .add_systems(OnEnter(Phase::Playing), unpause)
            .add_systems(OnEnter(Phase::LevelUp), (pause, hud::roll_offer))
            .add_systems(OnEnter(Phase::Paused), (pause, save::save_on_pause))
            .add_systems(OnEnter(Phase::Character), pause)
            .add_systems(OnEnter(Phase::SkillTree), pause)
            .add_systems(OnEnter(Phase::Admin), pause)
            .add_systems(OnEnter(Phase::Merchant), pause)
            .add_systems(OnEnter(Phase::GemVendor), pause)
            .add_systems(OnEnter(Phase::Stash), pause)
            .add_systems(OnEnter(Phase::Forge), pause)
            .add_systems(OnEnter(Phase::Waypoint), pause)
            .add_systems(OnEnter(Phase::WorldMap), pause)
            .add_systems(Startup, potions::setup_belt.after(hud::setup_hud))
            .add_systems(Update, boss_bar::boss_bar.after(WorldStage::Input))
            .init_resource::<help::HelpState>()
            .add_systems(Update, help::help_card.after(WorldStage::Input))
            .init_resource::<collection::Collection>()
            .init_resource::<collection::CollectionState>()
            .add_systems(Update, collection::collection_card.after(WorldStage::Input))
            // Local mod (VISION 13.5): first-time tips.
            .init_resource::<tips::Tips>()
            .add_systems(Update, tips::tips.after(WorldStage::Input))
            .init_resource::<road_events::RoadEvents>()
            .init_resource::<road_events::PoolRequests>()
            .init_resource::<boss_twists::ActiveTwists>()
            .add_systems(
                Update,
                (
                    road_events::road_events,
                    boss_twists::boss_twists,
                    objectives::objective_tick,
                    road_events::burning_ground,
                    road_events::tick_streak_and_shrines,
                    road_events::events_hud,
                )
                    .chain()
                    .after(WorldStage::Input)
                    .run_if(|l: Res<crate::loading_screen::LoadingScreen>| !l.covering()),
            )
            .add_systems(
                Update,
                (potions::use_potions, potions::refresh_belt)
                    .chain()
                    .after(WorldStage::Input),
            )
            .add_systems(Startup, worldmap::setup_world_map)
            .add_systems(
                Update,
                (
                    worldmap::world_map_keys,
                    worldmap::build_world_map,
                    worldmap::update_world_map,
                    worldmap::route_notes,
                )
                    .chain()
                    .after(hud::keys),
            )
            .init_resource::<waypoint::ZoneList>()
            .init_resource::<waypoint::DeviceState>()
            .add_systems(Startup, waypoint::setup_waypoints)
            .add_systems(
                Update,
                (
                    waypoint::find_zones,
                    waypoint::go_home,
                    waypoint::track_atlas,
                    waypoint::waypoint_clicks,
                    waypoint::waypoint_hover,
                    waypoint::build_waypoints,
                )
                    .chain()
                    .after(town::shop_keys)
                    .before(hud::fill_icons),
            )
            // Local mod: the character is saved per class and continues next session.
            .init_resource::<save::SaveState>()
            .add_systems(Update, save::autosave.after(hud::keys))
            .add_systems(Update, items::loot_labels.after(WorldStage::Input))
            // Local mod (VISION 13.7): light columns over the best drops.
            .add_systems(Update, beams::loot_beams.after(WorldStage::Input))
            // Local mod (VISION 13.11): drops arc out of the corpse and spread before they settle.
            .add_systems(Update, items::fly_loot.after(WorldStage::Input))
            // Local mod (VISION 13.12): the Options card on the pause screen.
            .init_resource::<options::Options>()
            .add_systems(Update, options::options_panel)
            .add_systems(Update, enemies::foe_labels.after(WorldStage::Input))
            // Local mod (VISION 13.2): monster health bars.
            .add_systems(Update, foebars::foe_bars.after(WorldStage::Input))
            // Local mod (VISION 13.3-13.4): the banner trail and the danger vignette.
            .add_systems(Update, (feel::banner_trail.after(hud::refresh_hud), feel::danger_vignette))
            // Local mod (VISION 13.9): shake on the placed camera, inside the input stage so labels
            // and bars project from the shaken view.
            .add_systems(Update, feel::impact.in_set(WorldStage::Input).after(hero::place_camera))
            .add_systems(
                Update,
                (combat::target_marker, combat::slot_flash).after(WorldStage::Input),
            )
            .init_resource::<forge::ForgeState>()
            .add_systems(Startup, forge::setup_forge)
            .add_systems(
                Update,
                (forge::forge_clicks, forge::build_forge)
                    .chain()
                    .after(town::shop_keys)
                    .before(hud::fill_icons),
            )
            .add_systems(
                Startup,
                (
                    sheet::setup_sheet,
                    tree::setup_skill_tree,
                    admin::setup_admin,
                    town::setup_town_ui,
                )
                    .after(hud::setup_hud),
            )
            .add_systems(
                Update,
                (
                    sheet::sheet_keys,
                    sheet::sheet_clicks,
                    sheet::sync_paperdoll_preview,
                    sheet::build_sheet,
                )
                    .chain()
                    .after(hud::keys)
                    .before(hud::fill_icons),
            )
            .add_systems(
                Update,
                (
                    tree::skill_tree_keys,
                    tree::skill_tree_input,
                    tree::build_skill_tree,
                )
                    .chain()
                    .after(hud::keys)
                    .before(hud::fill_icons),
            )
            .add_systems(
                Update,
                (admin::admin_keys, admin::admin_clicks, admin::build_admin)
                    .chain()
                    .after(hud::keys)
                    .before(hud::fill_icons),
            )
            .add_systems(
                Update,
                (
                    town::shop_keys,
                    town::merchant_clicks,
                    town::gem_vendor_clicks,
                    town::stash_clicks,
                    town::build_merchant,
                    town::build_gem_vendor,
                    town::build_stash,
                )
                    .chain()
                    .after(hud::keys)
                    .before(hud::fill_icons),
            )
            .add_systems(OnEnter(Phase::GameOver), unpause)
            .add_systems(OnEnter(Phase::Menu), (unpause, reset_run));
        if let Some(auto) = auto::from_env() {
            // Local mod: the bot cannot press skill keys, so it plays with auto-cast on.
            app.insert_resource(combat::Combat {
                auto_cast: true,
                ..default()
            });
            app.insert_resource(auto)
                .add_systems(
                    Update,
                    auto::drive.after(hud::keys).before(hud::refresh_menu),
                )
                .add_systems(Update, auto::plan.before(WorldStage::Input));
        }
    }
}

/// The screen the mode is on.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(super) enum Phase {
    #[default]
    Menu,
    Playing,
    LevelUp,
    Paused,
    GameOver,
    /// The character & 3D paperdoll inventory screen (`I` / `Tab`), the run paused.
    Character,
    /// Local mod: Separate 180-node Passive Skill Tree screen (`P` / `K`), the run paused.
    SkillTree,
    /// Local mod: Dev/Admin panel (`F1`), the run paused.
    Admin,
    /// Local mod: Quartermaster Merchant shop (`E`), the run paused.
    Merchant,
    /// Local mod: Arcanist Lyra Support Gem Vendor (`E`), the run paused.
    GemVendor,
    /// Local mod: Stash Chest (`E`), the run paused.
    Stash,
    /// Local mod: Smith Argus's forge (`E`), the run paused.
    Forge,
    /// Local mod: the Map Portal's waypoint screen (`E`), the run paused.
    Waypoint,
    /// Local mod: the zone map (`M`), the run paused.
    WorldMap,
}

/// Local mod: whether the hero is in the safe Town Sanctuary or pushing a linear Road Tier.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) enum AreaMode {
    #[default]
    Town,
    Road { tier: u32 },
}

/// Everything spawned for a run, despawned when the next begins.
#[derive(Component)]
pub(super) struct RunEntity;

/// The class, look and battleground picked at the menu; the battleground holds for the run.
#[derive(Resource, Default)]
pub(super) struct Selection {
    pub class: Option<usize>,
    /// `(display, race, sex)`, one per race and sex the class's trainers come in.
    pub looks: Vec<(u32, u8, u8)>,
    pub look: Option<usize>,
    /// An index into [`data::MAPS`].
    pub map: usize,
    /// The battleground the world is standing in: the last one entered (or the saved pick at
    /// boot). Picking another at the menu changes only `map`, so the menu hero stays put and no
    /// loading screen rises until Enter World.
    pub stage: usize,
    /// Bumped on every change, so the menu rebuilds once.
    pub version: u32,
}

impl Selection {
    pub fn class_def(&self) -> Option<&'static ClassDef> {
        self.class.map(|i| &data::CLASSES[i])
    }

    pub fn map_def(&self) -> &'static data::MapDef {
        &data::MAPS[self.map.min(data::MAPS.len() - 1)]
    }

    pub fn stage_def(&self) -> &'static data::MapDef {
        &data::MAPS[self.stage.min(data::MAPS.len() - 1)]
    }
}

/// An ability the hero has, with its own cooldown.
pub(super) struct Owned {
    pub def: &'static AbilityDef,
    pub level: u8,
    pub cd: f32,
}

impl Owned {
    pub fn damage_mult(&self) -> f32 {
        1.0 + 0.3 * f32::from(self.level - 1)
    }
    pub fn cooldown(&self, stats: &Stats) -> f32 {
        let base = self.def.cooldown * 0.93f32.powi(i32::from(self.level) - 1);
        (base * (1.0 - stats.haste).max(0.35)).max(0.2)
    }
    pub fn count(&self) -> u32 {
        let extra = [3u8, 5, 7].iter().filter(|&&l| self.level >= l).count() as u32;
        self.def.count + extra
    }
    pub fn radius(&self, stats: &Stats) -> f32 {
        self.def.radius * (1.0 + 0.08 * f32::from(self.level - 1)) * stats.area
    }
    pub fn duration(&self) -> f32 {
        self.def.duration * (1.0 + 0.1 * f32::from(self.level - 1))
    }
}

/// The hero's derived numbers, from the base, attributes, gear, passives and passive tree.
#[derive(Clone, Copy)]
pub(super) struct Stats {
    pub might: f32,
    pub max_hp: f32,
    pub speed: f32,
    pub regen: f32,
    pub haste: f32,
    pub area: f32,
    pub magnet: f32,
    pub growth: f32,
    pub armor: f32,
    pub crit: f32,
    // Local mod: ARPG primary attributes & expanded combat/elemental amplifiers.
    pub strength: f32,
    pub agility: f32,
    pub intelligence: f32,
    pub damage: f32,
    pub reach: f32,
    pub spell_amp: f32,
    pub crit_mult: f32,
    pub double_hit: f32,
    pub fire_amp: f32,
    pub frost_amp: f32,
    pub shadow_amp: f32,
    pub holy_amp: f32,
    pub nature_amp: f32,
    pub phys_amp: f32,
    // Local mod: specials. Leech/dodge/fortify/finds are shares, the rest flat.
    pub life_leech: f32,
    pub life_on_kill: f32,
    pub thorns: f32,
    pub dodge: f32,
    pub fortify: f32,
    pub magic_find: f32,
    pub gold_find: f32,
    pub skill_levels: f32,
    pub projectiles: f32,
    pub boss_damage: f32,
}

impl Stats {
    pub(super) fn school_amp(&self, school: gems::DamageSchool) -> f32 {
        match school {
            gems::DamageSchool::Physical => self.phys_amp,
            gems::DamageSchool::Fire => self.fire_amp * self.spell_amp,
            gems::DamageSchool::Frost => self.frost_amp * self.spell_amp,
            gems::DamageSchool::Shadow => self.shadow_amp * self.spell_amp,
            gems::DamageSchool::Holy => self.holy_amp * self.spell_amp,
            gems::DamageSchool::Nature => self.nature_amp * self.spell_amp,
        }
    }
}

pub(super) const BASE_HP: f32 = 120.0;
pub(super) const BASE_SPEED: f32 = 7.0;
pub(super) const BASE_MAGNET: f32 = 4.5;

/// One run's state.
#[derive(Resource)]
pub(super) struct Run {
    pub class: &'static ClassDef,
    pub race: u8,
    pub sex: u8,
    pub elapsed: f32,
    pub kills: u32,
    /// Local mod (VISION 8.2): events this frame for trigger gems ([`gems::Trigger::bit`]).
    pub trigger_events: u8,
    /// Gold picked up this run.
    pub gold: u32,
    /// Worn gear, slotted skills and the bag.
    inv: items::Inventory,
    /// Passive tree nodes taken (256-bit bitset for the 180+ node tree).
    pub tree: [u64; tree::TREE_WORDS],
    /// Passive points not yet spent.
    pub points: u32,
    /// Currently selected active skill slot (`0..MAX_ABILITIES`) for viewing/socketing Support Gems.
    pub selected_skill: usize,
    pub level: u32,
    pub xp: f32,
    pub hp: f32,
    pub abilities: Vec<Owned>,
    pub passives: Vec<(&'static PassiveDef, u8)>,
    pub shield: f32,
    pub shield_t: f32,
    pub immune_t: f32,
    pub thorns: f32,
    pub thorns_t: f32,
    pub thorns_spell: u32,
    pub heal_rate: f32,
    pub heal_t: f32,
    /// The class mobility's cooldown and running effect.
    mobile: mobility::MobilityState,
    pub pending_levels: u32,
    pub bosses: u32,
    pub rings: u32,
    pub won: bool,
    /// Seconds since the hero fell, while the death plays out.
    pub dead_t: Option<f32>,
    pub next_guid: u64,
    pub damage_done: f64,
    /// Bumped whenever abilities or passives change, so the HUD rebuilds the icon rows once.
    pub version: u32,
    /// A centre-screen announcement and its seconds left.
    pub banner: Option<(String, f32)>,
    /// Local mod: god mode (Dev/Admin panel).
    pub god_mode: bool,
    /// Local mod: evasion meter; every whole point banked dodges one hit (no luck streaks).
    pub dodge_acc: f32,
    /// Local mod: crafting orbs held: reforging, ascension, imbuing (`forge::ORB_NAMES`).
    pub orbs: [u32; 3],
    /// Local mod: experience each skill has earned toward its next rank, by ability key.
    pub skill_xp: std::collections::HashMap<&'static str, f32>,
    /// Local mod: monster level offset (Dev/Admin panel).
    pub monster_level_offset: i32,
    /// Local mod: active area (Town Sanctuary or Road tier).
    pub area: AreaMode,
    /// Local mod: current map difficulty tier (1, 2, 3...).
    pub tier: u32,
    /// Local mod: whether the current road tier's packs + boss have been seeded.
    pub road_seeded: bool,
    /// Local mod: true once the current road tier's Boss is slain (opens Exit Portal).
    pub road_boss_slain: bool,
    /// Local mod (VISION 8.6): where the hero left the road (recall or death); the Map Portal
    /// returns there once, with the cleared groups still cleared.
    pub return_point: Option<Vec3>,
    /// Local mod (VISION 8.9): arrivals in town; the merchant restocks on each one.
    pub town_visits: u32,
    /// Local mod (VISION 8.11): potion belt charges, and seconds left on each potion's effect.
    pub potion_charges: [f32; 5],
    pub potion_t: [f32; 5],
    /// Local mod (VISION 8.11): each belt potion's mod ([`potions::POTION_MODS`], 0 = none).
    pub potion_mods: [u8; 5],
    /// Local mod (VISION 8.12): the loot filter mode ([`items::FILTER_NAMES`]), cycled with `L`.
    pub loot_filter: u8,
    /// Local mod (VISION 8.13): the atlas: best boss tier per map, zones visited (bit per map),
    /// and stars already paid out.
    pub zone_best: Vec<u32>,
    pub zones_seen: u32,
    pub stars_claimed: u32,
    /// Local mod (VISION 8.10): each wing's mastery choice (0-2).
    pub masteries: [u8; 3],
    /// Local mod (VISION 8.14-8.15): seconds left on the Fury, Haste, Titans and Fortune shrine
    /// buffs, and the Rampage streak (kills, seconds left to extend it).
    pub shrine_t: [f32; 4],
    pub streak: u32,
    pub streak_t: f32,
    /// Local mod (VISION 8.18): one town. The zone the return point lies in, a request to load
    /// Goldshire (set by recall/death/exit outside it), and a return spot to land on after a load.
    pub return_stage: usize,
    pub go_home: bool,
    pub pending_return: Option<Vec3>,
    /// Local mod (VISION 8.19): the extra modifier a corrupted map carries ([`enemies::TIER_MODS`]).
    pub corruption: Option<u8>,
    /// Local mod (VISION 8.20): the run clock and kill count when the current map began.
    pub map_started: f32,
    pub map_kills: u32,
    /// Local mod (VISION 8.24): the last blow the hero took: who, how, and how hard.
    pub last_hit: Option<(&'static str, &'static str, f32)>,
    /// Local mod (VISION 9.1): the road boss's blows that landed this frame (for Venom), and the
    /// hero's Venom stacks with the seconds before they wear off.
    pub boss_struck: u8,
    pub venom: u8,
    pub venom_t: f32,
    /// Local mod (VISION 11.1): the map's objective (0 none, see `objectives::OBJECTIVES`), whether
    /// it broke, whether it was settled, champions slain, par seconds, shrines `(taken, total)`.
    pub objective: u8,
    pub obj_failed: bool,
    pub obj_done: bool,
    /// Torment's second objective (0 none) and whether it broke; shares the counters above.
    pub objective2: u8,
    pub obj_failed2: bool,
    pub obj_count: u32,
    pub obj_par: f32,
    pub obj_shrines: (u32, u32),
    /// The settled objective's banner, waiting for the boss's own banner to clear.
    pub obj_msg: Option<String>,
    /// Local mod (VISION 11.4): magic find from finished Collection sets (account-wide).
    pub collection_mf: f32,
    /// Local mod (VISION 11.2): Pinnacle Keys held, Pinnacles won, whether this road is the
    /// Pinnacle, its current phase, and whether this road's boss earns a key.
    pub pinnacle_keys: u32,
    pub pinnacle_wins: u32,
    pub pinnacle: bool,
    pub pinnacle_phase: u8,
    /// When the Pinnacle's current phase began (0 = not engaged yet), and the fastest phase so
    /// far as `(phase, seconds)` (seconds 0 = none): it picks the first signature drop's map.
    pub pinnacle_since: f32,
    pub pinnacle_best: (u8, f32),
    pub key_map: bool,
    /// Local mod (VISION 11.3): the last notable pickups (Rare and up): name, where, colour.
    pub recent: Vec<(String, String, Color)>,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            class: &data::CLASSES[0],
            race: 0,
            sex: 0,
            elapsed: 0.0,
            kills: 0,
            trigger_events: 0,
            gold: 150,
            inv: items::Inventory::default(),
            tree: [0; tree::TREE_WORDS],
            points: 0,
            selected_skill: 0,
            level: 1,
            xp: 0.0,
            hp: BASE_HP,
            abilities: Vec::new(),
            passives: Vec::new(),
            shield: 0.0,
            shield_t: 0.0,
            immune_t: 0.0,
            thorns: 0.0,
            thorns_t: 0.0,
            thorns_spell: 0,
            heal_rate: 0.0,
            heal_t: 0.0,
            mobile: mobility::MobilityState::default(),
            pending_levels: 0,
            bosses: 0,
            rings: 0,
            won: false,
            dead_t: None,
            next_guid: 1,
            damage_done: 0.0,
            version: 0,
            banner: None,
            god_mode: false,
            dodge_acc: 0.0,
            orbs: [0; 3],
            skill_xp: std::collections::HashMap::new(),
            monster_level_offset: 0,
            area: AreaMode::Town,
            tier: 1,
            road_seeded: false,
            return_point: None,
            town_visits: 0,
            potion_charges: potions::full(),
            potion_t: [0.0; 5],
            potion_mods: [0; 5],
            loot_filter: 0,
            zone_best: Vec::new(),
            zones_seen: 0,
            stars_claimed: 0,
            masteries: [0; 3],
            shrine_t: [0.0; 4],
            streak: 0,
            streak_t: 0.0,
            return_stage: 0,
            go_home: false,
            pending_return: None,
            corruption: None,
            map_started: 0.0,
            map_kills: 0,
            last_hit: None,
            boss_struck: 0,
            venom: 0,
            venom_t: 0.0,
            objective: 0,
            obj_failed: false,
            obj_done: false,
            objective2: 0,
            obj_failed2: false,
            obj_count: 0,
            obj_par: 0.0,
            obj_shrines: (0, 0),
            obj_msg: None,
            collection_mf: 0.0,
            pinnacle_keys: 0,
            pinnacle_wins: 0,
            pinnacle: false,
            pinnacle_phase: 0,
            pinnacle_since: 0.0,
            pinnacle_best: (0, 0.0),
            key_map: false,
            recent: Vec::new(),
            road_boss_slain: false,
        }
    }
}

impl Run {
    pub fn stats(&self) -> Stats {
        let (base_str, base_agi, base_int) = match self.class.id {
            1 | 2 => (18.0, 10.0, 8.0),
            3 | 4 => (10.0, 18.0, 10.0),
            5 | 8 | 9 => (8.0, 10.0, 20.0),
            _ => (12.0, 12.0, 16.0),
        };
        let mut s = Stats {
            might: 1.0,
            max_hp: BASE_HP,
            speed: BASE_SPEED,
            regen: 0.0,
            haste: 0.0,
            area: 1.0,
            magnet: BASE_MAGNET,
            growth: 1.0,
            armor: 0.0,
            crit: 0.05,
            strength: base_str,
            agility: base_agi,
            intelligence: base_int,
            damage: 0.0,
            reach: 1.0,
            spell_amp: 1.0,
            crit_mult: 2.0,
            double_hit: 0.0,
            fire_amp: 1.0,
            frost_amp: 1.0,
            shadow_amp: 1.0,
            holy_amp: 1.0,
            nature_amp: 1.0,
            phys_amp: 1.0,
            life_leech: 0.0,
            life_on_kill: 0.0,
            thorns: 0.0,
            dodge: 0.0,
            fortify: 0.0,
            magic_find: 0.0,
            gold_find: 0.0,
            skill_levels: 0.0,
            projectiles: 0.0,
            boss_damage: 0.0,
        };
        // Tanky classes start tougher, cloth starts quicker.
        match self.class.id {
            1 | 2 => s.max_hp += 40.0,
            7 | 11 | 3 | 4 => s.max_hp += 15.0,
            _ => s.speed += 0.5,
        }
        for &(p, level) in &self.passives {
            items::apply(&mut s, p.stat, p.per_level * f32::from(level));
        }
        for it in self.inv.gear.iter().flatten() {
            for &(stat, v) in &it.mods {
                items::apply(&mut s, stat, v);
            }
        }
        // Local mod (VISION 12.1): tier-set bonuses at two and four pieces.
        for (stat, v) in sets::bonuses(&self.inv.gear) {
            items::apply(&mut s, stat, v);
        }
        for (stat, v) in tree::mastery_bonuses(self) {
            items::apply(&mut s, stat, v);
        }
        for (i, node) in tree::NODES.iter().enumerate().skip(1) {
            if self.has_node(i) {
                items::apply(&mut s, node.stat, node.value);
                if node.keystone {
                    for &(stat, v) in tree::keystone_extras(node.name) {
                        items::apply(&mut s, stat, v);
                    }
                }
            }
        }
        // Derive ARPG primary attribute bonuses above baseline 0.
        s.max_hp += s.strength * 4.0;
        s.armor += s.strength * 0.25;
        s.phys_amp += s.strength * 0.015;
        s.area += s.strength * 0.004;

        s.haste += s.agility * 0.010;
        s.crit += s.agility * 0.004;
        s.speed += s.agility * 0.04;
        s.phys_amp += s.agility * 0.010;

        s.spell_amp += s.intelligence * 0.020;
        s.growth += s.intelligence * 0.008;
        s.regen += s.intelligence * 0.12;
        let elem = s.intelligence * 0.010;
        s.fire_amp += elem;
        s.frost_amp += elem;
        s.shadow_amp += elem;
        s.holy_amp += elem;
        s.nature_amp += elem;
        // Local mod (VISION 8.13): +1% magic find per atlas star.
        s.magic_find += 0.01 * waypoint::total_stars(self) as f32;
        // Local mod (VISION 11.4): finished Collection sets.
        s.magic_find += self.collection_mf;
        // Local mod (VISION 8.14-8.15): shrine buffs and a big Rampage.
        road_events::apply(&mut s, self);
        // Local mod (VISION 8.11): active potions last, so their multipliers see everything.
        potions::apply(&mut s, &self.potion_t);
        s
    }

    pub fn guid(&mut self) -> u64 {
        self.next_guid += 1;
        self.next_guid
    }

    /// Local mod: grant `n` hero levels, adding passive points and restoring full health.
    pub(super) fn grant_levels(&mut self, n: u32) {
        if n == 0 {
            return;
        }
        let before = self.level;
        self.level += n;
        self.points += n;
        self.hp = self.stats().max_hp;
        self.version += 1;
        let unlocked = before < mobility::LEARN_LEVEL && self.level >= mobility::LEARN_LEVEL;
        let msg = if unlocked {
            if let Some(m) = mobility::for_class(self.class.id) {
                format!("Level {}! Learned {} (F)", self.level, m.name)
            } else {
                format!("Level {}! +{n} passive points (P)", self.level)
            }
        } else {
            format!("Level {}! +{n} passive points (P)", self.level)
        };
        self.banner = Some((msg, 3.0));
    }
}

/// xorshift64*: the mode's dice, seeded from the clock.
#[derive(Resource)]
pub(super) struct Rng(u64);

impl Default for Rng {
    fn default() -> Self {
        let seed = web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self(seed | 1)
    }
}

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in `[0, 1)`.
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }
    pub fn index(&mut self, len: usize) -> usize {
        (self.next_u64() % len.max(1) as u64) as usize
    }
}

fn pause(mut time: ResMut<Time<Virtual>>) {
    time.pause();
}

fn unpause(mut time: ResMut<Time<Virtual>>) {
    time.unpause();
}

/// Back at the menu: everything the last run spawned goes, and the run starts over.
fn reset_run(
    mut commands: Commands,
    spawned: Query<Entity, Or<(With<RunEntity>, With<town::ExitPortal>)>>,
    mut run: ResMut<Run>,
    mut pending: ResMut<abilities::PendingHits>,
    mut spawner: ResMut<enemies::Spawner>,
    mut selection: ResMut<Selection>,
    mut nearby: ResMut<town::NearbyInteractable>,
) {
    for e in &spawned {
        commands.entity(e).despawn();
    }
    // Guids stay unique across runs: caches keyed by guid may outlive a despawn by a frame.
    let next_guid = run.next_guid;
    *run = Run {
        next_guid,
        ..Run::default()
    };
    pending.0.clear();
    *spawner = enemies::Spawner::default();
    nearby.0 = None;
    // The preview hero is respawned for the look still picked.
    selection.version += 1;
}
