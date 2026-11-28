//! Local mod: Natural Northshire Sanctuary camp composition, props, services, and ambient townspeople.
//! Every `GameObjectDisplayInfo` id here is verified present in `D:\Games\AzerothSurvivors\Data`.

use benilla_world::collision::WorldCollision;
use benilla_world::world_point::WorldPoint;
use bevy::prelude::*;

use super::town::{ground_at, InteractKind, Interactable, NoCollider, TownEntity, TOWN_LEASH};
use super::units::{self, flat, wow_to_bevy, yaw_toward, PlayerSpec};
use super::{wardrobe, Run};

/// Interactive station offsets `(dx, dy)` in WoW yards around `town_center` (`[-8925, -122, 82]`),
/// shared with unit tests to guarantee clear hero spawn radius and comfortable spacing.
const PORTAL_OFF: (f32, f32) = (2.2, -9.2);
const MERCHANT_OFF: (f32, f32) = (7.2, 0.2);
const STASH_OFF: (f32, f32) = (5.0, 9.6);
const GEM_VENDOR_OFF: (f32, f32) = (0.4, 6.4);
const SMITH_OFF: (f32, f32) = (-5.0, -5.6);
const TRAINER_OFF: (f32, f32) = (-2.4, 9.6);

/// Local mod (VISION 8.4, Claude): how a zone's hub is dressed. A *real* town (Goldshire,
/// Sentinel Hill, Darkshire) keeps its own buildings and streets: only the portal, the five
/// services and the stash are placed, at offsets the zone's layout file may set
/// (`service <portal|merchant|stash|gems|smith|trainer> dx dy`); the camp props and ambient
/// townspeople are left out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TownStyle {
    pub real: bool,
    /// Portal, merchant, stash, gem vendor, smith, trainer: `(dx, dy)` WoW yards from the centre.
    pub services: [(f32, f32); 6],
}

impl Default for TownStyle {
    fn default() -> Self {
        Self {
            real: false,
            services: [PORTAL_OFF, MERCHANT_OFF, STASH_OFF, GEM_VENDOR_OFF, SMITH_OFF, TRAINER_OFF],
        }
    }
}

/// The service names a layout's `service` lines use, in [`TownStyle::services`] order.
/// Local mod (VISION 8.4): the hub's name for the HUD: the real town where there is one.
pub(super) fn town_name(map_name: &str) -> &'static str {
    match map_name {
        "Elwynn Forest" => "Goldshire",
        "Westfall" => "Sentinel Hill",
        "Duskwood" => "Darkshire",
        "Gurubashi Arena" => "Stranglethorn Camp",
        "Fire Plume Ridge" => "Un'Goro Camp",
        "Gates of Ahn'Qiraj" => "Silithus Camp",
        _ => "Town Sanctuary",
    }
}

pub(super) const SERVICE_NAMES: [&str; 6] = ["portal", "merchant", "stash", "gems", "smith", "trainer"];

/// Spawn a warm, lived-in medieval camp around Northshire Courtyard:
/// open cobbled center at `(0, 0)`, flanked by an east Arcane Portal approach, SE Forge,
/// North Market Stall, NW Camp Pavilion + Wagon + Stash, West fenced Training Yard,
/// SW Cauldron cooking fire, central tavern tables, warm wooden lanterns, and ambient townspeople.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_natural_town(
    commands: &mut Commands,
    run: &mut Run,
    world: &WorldPoint,
    collision: &WorldCollision,
    tpos: Vec3,
    tw: [f32; 3],
    ty: f32,
    style: &TownStyle,
) {
    let [portal_off, merchant_off, stash_off, gem_off, smith_off, trainer_off] = style.services;
    let town_pt = |dx: f32, dy: f32| wow_to_bevy([tw[0] + dx, tw[1] + dy, ty]);
    let at = |dx: f32, dy: f32| ground_at(collision, world, town_pt(dx, dy), ty);

    // 1. East Portal Approach: glowing Arcane Portal angled cleanly toward camp & camera
    let portal_pos = at(portal_off.0, portal_off.1);
    let portal = units::spawn_prop(commands, run.guid(), 1167, 0.17, portal_pos, 0.78);
    commands.entity(portal).insert((
        TownEntity,
        NoCollider,
        Interactable {
            kind: InteractKind::MapPortal,
            radius: 4.6,
        },
    ));

    // 2. Interactive Service NPCs & Stash Chest
    let m_equip = wardrobe::npc_outfit_pairs(2183, 1883, 2164, 2094, 6255, 679, 0);
    let l_equip = wardrobe::npc_outfit_pairs(3216, 1880, 2164, 2198, 0, 1190, 0);
    let g_equip = wardrobe::npc_outfit_pairs(5386, 5386, 3773, 2198, 0, 1203, 0);
    let t_equip = wardrobe::npc_outfit_pairs(2106, 1883, 4470, 2198, 0, 859, 0);

    // Quartermaster Marcus under the North Market Stall
    let merch_pos = at(merchant_off.0, merchant_off.1);
    let merch_yaw = yaw_toward(flat(tpos - merch_pos));
    let merch = units::spawn_player(
        commands,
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

    // Arcanist Lyra by the Arcane Nook & Central Tables
    let lyra_pos = at(gem_off.0, gem_off.1);
    let lyra_yaw = yaw_toward(flat(tpos - lyra_pos));
    let lyra = units::spawn_player(
        commands,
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

    // Stash Chest beside the NW Camp Pavilion & Wagon
    let stash_pos = at(stash_off.0, stash_off.1);
    let stash_yaw = yaw_toward(flat(tpos - stash_pos));
    let stash = units::spawn_prop(commands, run.guid(), 51, 0.30, stash_pos, stash_yaw);
    commands.entity(stash).insert((
        TownEntity,
        Interactable {
            kind: InteractKind::Stash,
            radius: 4.5,
        },
    ));

    // Smith Argus at the SE Forge & Anvil
    let smith_pos = at(smith_off.0, smith_off.1);
    let smith_yaw = yaw_toward(flat(tpos - smith_pos));
    let smith = units::spawn_player(
        commands,
        &PlayerSpec {
            serial: run.guid(),
            display: 53,
            scale: 1.0,
            level: 60,
            faction: units::FACTION_FRIENDLY,
            bytes0: 3 | (1 << 8),
            player_bytes: 1 | (3 << 8) | (2 << 16) | (4 << 24),
            player_bytes2: 3,
            sheath: 0,
            npc_flags: 128,
            unit_flags: 0,
            visible_items: &m_equip,
            run_entity: false,
        },
        smith_pos,
        smith_yaw,
    );
    commands.entity(smith).insert((
        TownEntity,
        Interactable {
            kind: InteractKind::Smith,
            radius: 4.5,
        },
    ));

    // Brother Sammuel at the West Training Yard
    let trainer_pos = at(trainer_off.0, trainer_off.1);
    let trainer_yaw = yaw_toward(flat(tpos - trainer_pos));
    let trainer = units::spawn_player(
        commands,
        &PlayerSpec {
            serial: run.guid(),
            display: 49,
            scale: 1.0,
            level: 60,
            faction: units::FACTION_FRIENDLY,
            bytes0: 1 | (5 << 8),
            player_bytes: 3 | (1 << 8) | (5 << 16) | (6 << 24),
            player_bytes2: 2,
            sheath: 0,
            npc_flags: 128,
            unit_flags: 0,
            visible_items: &g_equip,
            run_entity: false,
        },
        trainer_pos,
        trainer_yaw,
    );
    commands.entity(trainer).insert((
        TownEntity,
        Interactable {
            kind: InteractKind::Trainer,
            radius: 4.5,
        },
    ));

    // Local mod (VISION 8.4): a real town keeps its own streets; no camp around the services.
    if style.real {
        return;
    }

    // 3. Natural Medieval Camp Scenery Props `(display, dx, dy, scale, yaw)`
    let props: &[(u32, f32, f32, f32, f32)] = &[
        // -- Portal Approach & Supply Piles --
        (192, 4.8, -7.6, 0.85, 0.0),    // campfire N of portal
        (192, -0.8, -10.2, 0.85, 0.0),  // campfire S of portal
        (150, 5.2, -5.0, 1.0, -0.7),    // signpost
        (31, 4.8, -10.2, 0.95, 0.4),    // crate N
        (113, 4.2, -11.2, 0.85, 1.1),   // small crate N
        (252, -2.2, -10.2, 0.90, 0.3),  // grain sack by portal
        (31, -2.4, -11.6, 0.95, -0.5),  // supply crate S
        (2890, -1.5, -12.4, 0.85, 0.2), // sack S
        (5511, 3.2, -11.2, 0.85, 1.4),  // loot sack
        // -- South-East Blacksmith Forge --
        (355, -6.6, -8.2, 0.85, 1.1),   // BlacksmithForge
        (166, -4.4, -4.1, 0.88, 0.4),   // Anvil
        (32, -6.8, -5.8, 0.90, 0.0),    // Quench barrel
        (199, -7.4, -7.4, 0.90, 0.5),   // Firewood pile
        // -- North Quartermaster Stall --
        (6738, 9.2, 0.2, 0.58, 0.02),   // Market Pavilion canopy
        (31, 7.6, -1.8, 0.90, 0.2),     // Crate
        (347, 7.8, 2.2, 0.90, -0.3),    // Grain crate
        (32, 9.0, 2.6, 0.90, 0.0),      // Barrel
        (252, 6.8, 2.0, 0.85, 0.7),     // Grain sacks
        // -- North-West Camp Tent, Wagon & Stash --
        (6738, 6.8, 11.4, 0.62, 0.55),  // Camp Pavilion tent
        (3678, 11.2, 6.6, 0.78, 0.48),  // Supply Wagon parked cleanly behind tents
        (113, 5.4, 11.2, 0.90, 0.3),    // Camp crate
        (288, 6.6, 13.4, 0.90, 0.0),    // Barrel
        (2890, 4.2, 10.6, 0.85, -0.4),  // Sack by stash
        // -- West Fenced Training Yard --
        (6151, 1.8, 14.6, 0.90, 1.25),  // ElwynnWoodFence01 (north curve)
        (6151, -1.8, 15.0, 0.90, 1.57), // ElwynnWoodFence01 (mid)
        (6151, -5.2, 14.2, 0.90, 1.85), // ElwynnWoodFence01 (south curve)
        (232, -1.2, 13.2, 0.50, -1.5),  // Archery target 1 (waist/shoulder height)
        (232, -3.8, 12.6, 0.50, -1.4),  // Archery target 2
        (518, 1.0, 12.0, 0.92, -1.6),   // Wooden combat dummy
        (251, -4.8, 11.8, 0.82, 0.4),   // Haystack S
        (251, 2.4, 12.6, 0.80, 1.1),    // Haystack N
        (130, -0.2, 9.8, 0.90, -1.55),  // Weapon rack
        (6708, -1.8, 9.8, 0.88, 0.3),   // Alliance sword crate
        // -- South-West Cooking Cauldron & Campfire --
        (192, -6.8, 5.8, 0.95, 0.0),    // Cooking campfire
        (216, -6.8, 5.8, 1.10, 0.2),    // Iron Cauldron over fire
        (199, -8.1, 5.4, 0.90, 0.8),    // Firewood pile
        (32, -6.0, 7.6, 0.90, 0.0),     // Provision barrel
        (6036, -7.8, 7.2, 0.90, 0.4),   // Inn barrel
        (31, -8.0, 4.0, 0.90, -0.3),    // Crate
        (252, -5.6, 4.4, 0.85, 0.5),    // Grain sack
        (5511, -7.4, 8.2, 0.85, 1.0),   // Spice sack
        // -- Central Tavern Tables, Benches & Arcane Nook --
        (221, 2.8, 3.8, 0.68, 0.15),    // Tavern Table 1 (natural human scale)
        (603, 3.8, 3.8, 0.68, 0.15),    // Bench 1N
        (603, 1.8, 3.8, 0.68, 0.15),    // Bench 1S
        (319, 3.8, 5.2, 0.85, 0.4),     // Beer keg
        (3091, 2.7, 3.6, 1.05, 0.0),    // Mug
        (221, -3.2, -0.2, 0.68, -0.25), // Tavern Table 2
        (603, -3.2, 0.9, 0.68, 1.32),   // Bench 2W
        (603, -3.2, -1.3, 0.68, 1.32),  // Bench 2E
        (6036, -4.4, -1.4, 0.85, 0.2),  // Barrel
        (43, 1.6, 7.4, 0.85, 0.5),      // Tall book stack near Lyra
        (558, -0.4, 7.0, 0.95, -0.4),   // Open blue tome
        (194, -0.6, 5.2, 0.72, 0.0),    // Arcane brazier
        // -- Warm Elwynn Lantern Posts framing the camp --
        (5671, 4.4, -3.8, 0.90, -0.5),
        (5671, 3.0, 13.0, 0.90, 1.5),
        (5671, -7.2, 2.2, 0.90, 0.2),
        (5671, -2.4, -11.6, 0.90, -2.2),
    ];
    for &(display, dx, dy, scale, yaw) in props {
        let p = at(dx, dy);
        let e = units::spawn_prop(commands, run.guid(), display, scale, p, yaw);
        commands.entity(e).insert(TownEntity);
    }

    // 4. Ambient Townspeople (non-interactable living camp life)
    struct AmbientNpc<'a> {
        display: u32,
        bytes0: u32,
        pbytes: u32,
        pos: (f32, f32),
        face: (f32, f32),
        equip: &'a [(u16, u32)],
    }
    let locals: &[AmbientNpc] = &[
        // Guard watching the Arcane Portal road
        AmbientNpc {
            display: 49,
            bytes0: 1 | (1 << 8),
            pbytes: 1 | (1 << 8) | (3 << 16) | (2 << 24),
            pos: (3.8, -5.8),
            face: (PORTAL_OFF.0, PORTAL_OFF.1),
            equip: &g_equip,
        },
        // Outfitter standing by the NW Camp Tent
        AmbientNpc {
            display: 50,
            bytes0: 1 | (3 << 8) | (1 << 16),
            pbytes: 2 | (2 << 8) | (1 << 16) | (1 << 24),
            pos: (5.8, 11.2),
            face: (0.0, 0.0),
            equip: &t_equip,
        },
        // Camp cook tending the SW Cauldron fire
        AmbientNpc {
            display: 50,
            bytes0: 1 | (5 << 8) | (1 << 16),
            pbytes: 0 | (1 << 8) | (5 << 16) | (3 << 24),
            pos: (-5.8, 4.6),
            face: (-6.8, 5.8),
            equip: &l_equip,
        },
        // Tavern Patron 1 chatting at Table 2
        AmbientNpc {
            display: 49,
            bytes0: 1 | (4 << 8),
            pbytes: 2 | (0 << 8) | (2 << 16) | (4 << 24),
            pos: (-4.4, 0.8),
            face: (-3.2, -0.2),
            equip: &t_equip,
        },
        // Tavern Patron 2 across Table 2
        AmbientNpc {
            display: 50,
            bytes0: 1 | (8 << 8) | (1 << 16),
            pbytes: 1 | (2 << 8) | (4 << 16) | (2 << 24),
            pos: (-2.0, -1.6),
            face: (-3.2, -0.2),
            equip: &l_equip,
        },
        // Dwarf traveler warming by the South Portal fire
        AmbientNpc {
            display: 53,
            bytes0: 3 | (1 << 8),
            pbytes: 0 | (2 << 8) | (1 << 16) | (5 << 24),
            pos: (-1.6, -8.8),
            face: (-0.8, -10.2),
            equip: &m_equip,
        },
    ];
    for npc in locals {
        let p = at(npc.pos.0, npc.pos.1);
        let target = at(npc.face.0, npc.face.1);
        let yaw = yaw_toward(flat(target - p));
        let ent = units::spawn_player(
            commands,
            &PlayerSpec {
                serial: run.guid(),
                display: npc.display,
                scale: 1.0,
                level: 60,
                faction: units::FACTION_FRIENDLY,
                bytes0: npc.bytes0,
                player_bytes: npc.pbytes,
                player_bytes2: 0,
                sheath: 0,
                npc_flags: 0,
                unit_flags: 0,
                visible_items: npc.equip,
                run_entity: false,
            },
            p,
            yaw,
        );
        commands.entity(ent).insert(TownEntity);
    }

    // Touch TOWN_LEASH cleanly so dead_code never warns if referenced only externally.
    let _ = TOWN_LEASH;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_town_services_stay_clear_and_within_leash() {
        let services = [
            PORTAL_OFF,
            MERCHANT_OFF,
            STASH_OFF,
            GEM_VENDOR_OFF,
            SMITH_OFF,
            TRAINER_OFF,
        ];
        for (i, &(x1, y1)) in services.iter().enumerate() {
            let center_dist = (x1 * x1 + y1 * y1).sqrt();
            assert!(
                center_dist >= 3.5,
                "service {i} too close to hero spawn ({center_dist:.2} yd)"
            );
            assert!(
                center_dist < TOWN_LEASH - 3.0,
                "service {i} too near TOWN_LEASH edge ({center_dist:.2} yd)"
            );
            for (j, &(x2, y2)) in services.iter().enumerate().skip(i + 1) {
                let d = ((x1 - x2).powi(2) + (y1 - y2).powi(2)).sqrt();
                assert!(
                    d >= 2.5,
                    "services {i} and {j} overlap ({d:.2} yd apart)"
                );
            }
        }
    }
}
