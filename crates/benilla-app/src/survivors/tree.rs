//! Local mod: Separate Passive Skill Tree (`Phase::SkillTree`, opened via `P` / `K`) with pan &
//! zoom canvas, 3 primary attribute sectors (Strength, Agility, Intelligence), hybrid ring
//! bridges, notables, keystones and (VISION 8.10) an outer ring of PoE-style cluster wheels;
//! about 350 nodes, backed by a 512-bit `[u64; TREE_WORDS]` allocation mask. A relaxation pass
//! keeps every pair of nodes apart so none draw over each other.

use std::sync::LazyLock;

use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;

use super::data::Stat;
use super::{hud, Phase, Run};

pub(super) const TREE_SIZE: f32 = 4900.0;
pub(super) const CENTER: f32 = 2450.0;
/// Words in `Run::tree`: room for 2048 nodes. Older saves wrote 4, 8 or 16 words and still load.
pub(super) const TREE_WORDS: usize = 32;
/// The clear gap kept between the edges of any two node circles.
const NODE_GAP: f32 = 14.0;

/// The drawn diameter of a node.
pub(super) fn node_size(n: &NodeDef) -> f32 {
    if n.keystone {
        34.0
    } else if n.notable {
        26.0
    } else {
        18.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Sector {
    Core,
    Strength,
    Agility,
    Intelligence,
    Hybrid,
}

impl Sector {
    pub fn color(self) -> Color {
        match self {
            Self::Core => Color::srgb(0.95, 0.80, 0.30),
            Self::Strength => Color::srgb(0.92, 0.32, 0.28),
            Self::Agility => Color::srgb(0.28, 0.86, 0.44),
            Self::Intelligence => Color::srgb(0.32, 0.64, 1.0),
            Self::Hybrid => Color::srgb(0.82, 0.56, 0.96),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Core => "Origin",
            Self::Strength => "Strength Sector",
            Self::Agility => "Agility Sector",
            Self::Intelligence => "Intelligence Sector",
            Self::Hybrid => "Hybrid Bridge",
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct NodeDef {
    pub name: &'static str,
    pub stat: Stat,
    pub value: f32,
    pub x: f32,
    pub y: f32,
    pub notable: bool,
    pub keystone: bool,
    pub sector: Sector,
}

struct Graph {
    nodes: Vec<NodeDef>,
    links: Vec<(usize, usize)>,
}

fn build_graph() -> Graph {
    let mut nodes = Vec::with_capacity(200);
    let mut links = Vec::with_capacity(320);

    let add = |nodes: &mut Vec<NodeDef>,
               name: &'static str,
               stat: Stat,
               value: f32,
               x: f32,
               y: f32,
               notable: bool,
               keystone: bool,
               sector: Sector|
     -> usize {
        let idx = nodes.len();
        nodes.push(NodeDef {
            name,
            stat,
            value,
            x,
            y,
            notable,
            keystone,
            sector,
        });
        idx
    };

    // Node 0: Origin
    add(
        &mut nodes,
        "Origin",
        Stat::Might,
        0.0,
        CENTER,
        CENTER,
        true,
        false,
        Sector::Core,
    );

    let polar = |angle_deg: f32, radius: f32| -> (f32, f32) {
        let r = angle_deg.to_radians();
        (CENTER + r.cos() * radius, CENTER + r.sin() * radius)
    };

    // Build 3 symmetric ARPG attribute wings (58 nodes each -> 174) + 6 bridge connectors -> 181 nodes total.
    let mut build_wing = |sector: Sector, base_deg: f32| {
        let (minor_pool, notable_pool, keystone_pool): (
            &[(&'static str, Stat, f32)],
            &[(&'static str, Stat, f32)],
            &[(&'static str, Stat, f32)],
        ) = match sector {
            Sector::Strength => (
                &[
                    ("Might", Stat::Strength, 6.0),
                    ("Vigor", Stat::MaxHp, 0.06),
                    ("Iron Skin", Stat::Armor, 2.5),
                    ("Brute Blows", Stat::Damage, 6.0),
                    ("Heavy Swing", Stat::PhysAmp, 0.08),
                    ("Sweeping Reach", Stat::Reach, 0.05),
                    ("Cleave Master", Stat::Area, 0.06),
                    ("Twin Fury", Stat::DoubleHit, 0.03),
                ],
                &[
                    ("Blood of the Mountain", Stat::MaxHp, 0.16),
                    ("Warlord's Might", Stat::Strength, 18.0),
                    ("Crushing Blow", Stat::Damage, 18.0),
                    ("Siegebreaker", Stat::PhysAmp, 0.22),
                    ("Colossus Reach", Stat::Reach, 0.14),
                    ("Iron Bastion", Stat::Armor, 9.0),
                    ("Executioner's Tempo", Stat::DoubleHit, 0.09),
                ],
                &[
                    ("Titan's Grip", Stat::Strength, 32.0),
                    ("Juggernaut Unbroken", Stat::MaxHp, 0.30),
                    ("Merciless Rampage", Stat::DoubleHit, 0.18),
                ],
            ),
            Sector::Agility => (
                &[
                    ("Grace", Stat::Agility, 6.0),
                    ("Alacrity", Stat::Haste, 0.04),
                    ("Precision", Stat::Crit, 0.025),
                    ("Heartseeker", Stat::CritMult, 0.12),
                    ("Fleet Foot", Stat::Speed, 0.04),
                    ("Keen Strike", Stat::Damage, 5.0),
                    ("Flurry", Stat::DoubleHit, 0.035),
                    ("Bowyer's Sight", Stat::Reach, 0.05),
                ],
                &[
                    ("Phantom Reflexes", Stat::Agility, 18.0),
                    ("Windrunner's Quiver", Stat::Haste, 0.12),
                    ("Deadeye", Stat::Crit, 0.08),
                    ("Lethality", Stat::CritMult, 0.35),
                    ("Shadowstep", Stat::Speed, 0.12),
                    ("Blade Dance", Stat::DoubleHit, 0.10),
                    ("Sniper's Edge", Stat::PhysAmp, 0.20),
                ],
                &[
                    ("Tempest of Blades", Stat::Haste, 0.22),
                    ("Apex Assassin", Stat::CritMult, 0.60),
                    ("Windforce", Stat::Agility, 32.0),
                ],
            ),
            Sector::Intelligence => (
                &[
                    ("Wisdom", Stat::Intelligence, 6.0),
                    ("Arcane Surge", Stat::SpellAmp, 0.07),
                    ("Pyromancy", Stat::FireAmp, 0.09),
                    ("Cryomancy", Stat::FrostAmp, 0.09),
                    ("Void Whisper", Stat::ShadowAmp, 0.09),
                    ("Sunfire", Stat::HolyAmp, 0.09),
                    ("Wildbloom", Stat::NatureAmp, 0.09),
                    ("Scholar", Stat::Growth, 0.07),
                ],
                &[
                    ("Archmage's Brilliance", Stat::Intelligence, 18.0),
                    ("Spellweaver", Stat::SpellAmp, 0.20),
                    ("Conflagration", Stat::FireAmp, 0.24),
                    ("Deep Freeze", Stat::FrostAmp, 0.24),
                    ("Abyssal Pact", Stat::ShadowAmp, 0.24),
                    ("Sacred Light", Stat::HolyAmp, 0.24),
                    ("Stormcaller", Stat::NatureAmp, 0.24),
                ],
                &[
                    ("Arcane Supremacy", Stat::SpellAmp, 0.38),
                    ("Grand Magus", Stat::Intelligence, 32.0),
                    ("Prismatic Overlord", Stat::Might, 0.28),
                ],
            ),
            _ => unreachable!(),
        };

        let mut pick_minor = {
            let mut k = 0usize;
            move || {
                let item = minor_pool[k % minor_pool.len()];
                k += 1;
                item
            }
        };
        let mut pick_notable = {
            let mut k = 0usize;
            move || {
                let item = notable_pool[k % notable_pool.len()];
                k += 1;
                item
            }
        };

        // 1) Central trunk (rings r = 85, 165, 245, 330, 420)
        let mut trunk = Vec::new();
        for (step, &rad) in [85.0, 165.0, 245.0, 330.0, 420.0].iter().enumerate() {
            let (name, stat, val) = if step == 2 {
                pick_notable()
            } else {
                pick_minor()
            };
            let (x, y) = polar(base_deg, rad);
            let idx = add(
                &mut nodes,
                name,
                stat,
                val,
                x,
                y,
                step == 2,
                false,
                sector,
            );
            let prev = if let Some(&p) = trunk.last() { p } else { 0 };
            links.push((prev, idx));
            trunk.push(idx);
        }

        // 2) Two flanking arcs (left -28..0 deg and right 0..+28 deg) radiating through 4 tiers
        let mut left_arc = Vec::new();
        let mut right_arc = Vec::new();
        for (tier, &(rad, spread, is_not)) in [
            (130.0, 24.0, false),
            (215.0, 28.0, false),
            (305.0, 30.0, true),
            (395.0, 26.0, false),
            (490.0, 20.0, true),
        ]
        .iter()
        .enumerate()
        {
            let (ln, ls, lv) = if is_not { pick_notable() } else { pick_minor() };
            let (lx, ly) = polar(base_deg - spread, rad);
            let li = add(&mut nodes, ln, ls, lv, lx, ly, is_not, false, sector);
            if tier == 0 {
                links.push((trunk[0], li));
            } else {
                links.push((left_arc[left_arc.len() - 1], li));
                if tier % 2 == 1 {
                    links.push((trunk[tier.min(trunk.len() - 1)], li));
                }
            }
            left_arc.push(li);

            let (rn, rs, rv) = if is_not { pick_notable() } else { pick_minor() };
            let (rx, ry) = polar(base_deg + spread, rad);
            let ri = add(&mut nodes, rn, rs, rv, rx, ry, is_not, false, sector);
            if tier == 0 {
                links.push((trunk[0], ri));
            } else {
                links.push((right_arc[right_arc.len() - 1], ri));
                if tier % 2 == 1 {
                    links.push((trunk[tier.min(trunk.len() - 1)], ri));
                }
            }
            right_arc.push(ri);
        }

        // 3) Outer sub-clusters (small 4-node diamond wheels along both flanks and outer rim -> 187 total nodes)
        for &(base_node, angle_off, rad_mid) in &[
            (trunk[1], -15.0, 220.0),
            (trunk[1], 15.0, 220.0),
            (left_arc[1], -44.0, 285.0),
            (right_arc[1], 44.0, 285.0),
            (trunk[2], -18.0, 315.0),
            (trunk[2], 18.0, 315.0),
            (trunk[3], -14.0, 390.0),
            (trunk[3], 14.0, 390.0),
            (left_arc[3], -38.0, 475.0),
            (right_arc[3], 38.0, 475.0),
        ] {
            let (mn1, ms1, mv1) = pick_minor();
            let (x1, y1) = polar(base_deg + angle_off * 0.85, rad_mid);
            let n1 = add(&mut nodes, mn1, ms1, mv1, x1, y1, false, false, sector);
            links.push((base_node, n1));

            let (mn2, ms2, mv2) = pick_minor();
            let (x2, y2) = polar(base_deg + angle_off * 1.12, rad_mid + 38.0);
            let n2 = add(&mut nodes, mn2, ms2, mv2, x2, y2, false, false, sector);
            links.push((n1, n2));

            let (mn3, ms3, mv3) = pick_minor();
            let (x3, y3) = polar(base_deg + angle_off * 0.72, rad_mid + 44.0);
            let n3 = add(&mut nodes, mn3, ms3, mv3, x3, y3, false, false, sector);
            links.push((n1, n3));

            let (nn, ns, nv) = pick_notable();
            let (xn, yn) = polar(base_deg + angle_off * 0.94, rad_mid + 82.0);
            let nb = add(&mut nodes, nn, ns, nv, xn, yn, true, false, sector);
            links.push((n2, nb));
            links.push((n3, nb));
        }

        // 4) 3 Outer Ring Path nodes + 3 Keystones per wing
        let (kn0, ks0, kv0) = keystone_pool[0];
        let (kx0, ky0) = polar(base_deg, 555.0);
        let k0 = add(&mut nodes, kn0, ks0, kv0, kx0, ky0, true, true, sector);
        links.push((trunk[4], k0));
        links.push((left_arc[4], k0));
        links.push((right_arc[4], k0));

        let (kn1, ks1, kv1) = keystone_pool[1];
        let (kx1, ky1) = polar(base_deg - 42.0, 560.0);
        let k1 = add(&mut nodes, kn1, ks1, kv1, kx1, ky1, true, true, sector);
        links.push((left_arc[4], k1));

        let (kn2, ks2, kv2) = keystone_pool[2];
        let (kx2, ky2) = polar(base_deg + 42.0, 560.0);
        let k2 = add(&mut nodes, kn2, ks2, kv2, kx2, ky2, true, true, sector);
        links.push((right_arc[4], k2));

        // 5) Rim connector nodes bridging flanks inside the wing
        let (rn1, rs1, rv1) = pick_minor();
        let (rx1, ry1) = polar(base_deg - 24.0, 550.0);
        let rim1 = add(&mut nodes, rn1, rs1, rv1, rx1, ry1, false, false, sector);
        links.push((k0, rim1));
        links.push((k1, rim1));

        let (rn2, rs2, rv2) = pick_minor();
        let (rx2, ry2) = polar(base_deg + 24.0, 550.0);
        let rim2 = add(&mut nodes, rn2, rs2, rv2, rx2, ry2, false, false, sector);
        links.push((k0, rim2));
        links.push((k2, rim2));

        (left_arc[1], right_arc[1], k1, k2, [k1, rim1, k0, rim2, k2])
    };

    // Angles in screen coordinates (0=East, +90=South, -90=North):
    // Strength: North-West (-150 deg)
    // Agility:  North-East (-30 deg)
    // Intelligence: South (+90 deg)
    let (str_l, str_r, str_k_l, str_k_r, str_rim) = build_wing(Sector::Strength, -150.0);
    let (agi_l, agi_r, agi_k_l, agi_k_r, agi_rim) = build_wing(Sector::Agility, -30.0);
    let (int_l, int_r, int_k_l, int_k_r, int_rim) = build_wing(Sector::Intelligence, 90.0);

    // Hybrid bridges linking the 3 sectors into a single grand web:
    // STR <-> AGI (North bridge around -90 deg)
    let (nx, ny) = polar(-90.0, 215.0);
    let n_bridge = add(
        &mut nodes,
        "Slayer's Instinct",
        Stat::CritMult,
        0.30,
        nx,
        ny,
        true,
        false,
        Sector::Hybrid,
    );
    links.push((str_r, n_bridge));
    links.push((agi_l, n_bridge));

    let (nx2, ny2) = polar(-90.0, 540.0);
    let n_outer = add(
        &mut nodes,
        "Berserker Frenzy",
        Stat::DoubleHit,
        0.12,
        nx2,
        ny2,
        true,
        false,
        Sector::Hybrid,
    );
    links.push((str_k_r, n_outer));
    links.push((agi_k_l, n_outer));

    // AGI <-> INT (South-East bridge around +30 deg)
    let (ex, ey) = polar(30.0, 215.0);
    let e_bridge = add(
        &mut nodes,
        "Spellblade Poise",
        Stat::Haste,
        0.10,
        ex,
        ey,
        true,
        false,
        Sector::Hybrid,
    );
    links.push((agi_r, e_bridge));
    links.push((int_l, e_bridge));

    let (ex2, ey2) = polar(30.0, 540.0);
    let e_outer = add(
        &mut nodes,
        "Astral Precision",
        Stat::Crit,
        0.07,
        ex2,
        ey2,
        true,
        false,
        Sector::Hybrid,
    );
    links.push((agi_k_r, e_outer));
    links.push((int_k_l, e_outer));

    // INT <-> STR (South-West bridge around +150 deg)
    let (wx, wy) = polar(150.0, 215.0);
    let w_bridge = add(
        &mut nodes,
        "Templar Resolve",
        Stat::HolyAmp,
        0.20,
        wx,
        wy,
        true,
        false,
        Sector::Hybrid,
    );
    links.push((int_r, w_bridge));
    links.push((str_l, w_bridge));

    let (wx2, wy2) = polar(150.0, 540.0);
    let w_outer = add(
        &mut nodes,
        "Inquisitor's Zeal",
        Stat::SpellAmp,
        0.22,
        wx2,
        wy2,
        true,
        false,
        Sector::Hybrid,
    );
    links.push((int_k_r, w_outer));
    links.push((str_k_l, w_outer));

    // Local mod (VISION 8.10): the outer ring of cluster wheels, appended after the original
    // nodes so saved allocations keep their indices.
    let mut ring1_hubs: Vec<Vec<usize>> = Vec::new();
    for (sector, base_deg, rim, themes) in [
        (Sector::Strength, -150.0, str_rim, &STR_WHEELS),
        (Sector::Agility, -30.0, agi_rim, &AGI_WHEELS),
        (Sector::Intelligence, 90.0, int_rim, &INT_WHEELS),
    ] {
        let mut hubs = Vec::new();
        for (k, (&anchor, &theme)) in rim.iter().zip(themes.iter()).enumerate() {
            let off = -40.0 + 20.0 * k as f32;
            hubs.push(wheel(
                &mut nodes,
                &mut links,
                anchor,
                base_deg + off,
                700.0,
                615.0,
                sector,
                theme,
            ));
        }
        ring1_hubs.push(hubs);
    }
    let mut hybrid_outer = Vec::new();
    for (k, (inner, outer)) in [(n_bridge, n_outer), (e_bridge, e_outer), (w_bridge, w_outer)]
        .into_iter()
        .enumerate()
    {
        let deg = [-90.0, 30.0, 150.0][k];
        wheel(&mut nodes, &mut links, inner, deg, 395.0, 300.0, Sector::Hybrid, HYBRID_WHEELS[k * 2]);
        hybrid_outer.push(wheel(
            &mut nodes,
            &mut links,
            outer,
            deg,
            700.0,
            615.0,
            Sector::Hybrid,
            HYBRID_WHEELS[k * 2 + 1],
        ));
    }

    // Local mod (VISION 8.10, second growth): two more rings of wheels and six far keystones,
    // again appended after everything before them.
    let wings = [
        (Sector::Strength, -150.0, &STR_RING2, &STR_RING3, STR_KEYS),
        (Sector::Agility, -30.0, &AGI_RING2, &AGI_RING3, AGI_KEYS),
        (Sector::Intelligence, 90.0, &INT_RING2, &INT_RING3, INT_KEYS),
    ];
    let mut ring3_hubs: Vec<Vec<usize>> = Vec::new();
    for (w, (sector, base_deg, ring2, ring3, keys)) in wings.into_iter().enumerate() {
        // Ring 2: seven wheels 16 degrees apart, each fed by the nearest ring-1 hub.
        let mut hubs2 = Vec::new();
        for (k, &theme) in ring2.iter().enumerate() {
            let off = -48.0 + 16.0 * k as f32;
            let from = (((off + 40.0) / 20.0).round() as usize).min(4);
            hubs2.push(wheel(
                &mut nodes,
                &mut links,
                ring1_hubs[w][from],
                base_deg + off,
                900.0,
                805.0,
                sector,
                theme,
            ));
        }
        // Ring 3: five wheels 20 degrees apart, fed by the nearest ring-2 hub.
        let mut hubs3 = Vec::new();
        for (k, &theme) in ring3.iter().enumerate() {
            let off = -40.0 + 20.0 * k as f32;
            let from = (((off + 48.0) / 16.0).round() as usize).min(6);
            hubs3.push(wheel(
                &mut nodes,
                &mut links,
                hubs2[from],
                base_deg + off,
                1090.0,
                995.0,
                sector,
                theme,
            ));
        }
        // Two far keystones, each at the end of the outermost wheels.
        for (j, (name, stat, value)) in keys.into_iter().enumerate() {
            let off: f32 = if j == 0 { -30.0 } else { 30.0 };
            let t = (base_deg + off).to_radians();
            nodes.push(NodeDef {
                name,
                stat,
                value,
                x: CENTER + t.cos() * 1210.0,
                y: CENTER + t.sin() * 1210.0,
                notable: true,
                keystone: true,
                sector,
            });
            let k = nodes.len() - 1;
            links.push((hubs3[if j == 0 { 0 } else { 4 }], k));
            links.push((hubs3[if j == 0 { 1 } else { 3 }], k));
        }
        ring3_hubs.push(hubs3);
    }
    let mut hybrid_ring2 = Vec::new();
    for (k, &outer) in hybrid_outer.iter().enumerate() {
        let deg = [-90.0, 30.0, 150.0][k];
        hybrid_ring2.push(wheel(&mut nodes, &mut links, outer, deg, 900.0, 805.0, Sector::Hybrid, HYBRID_RING2[k]));
    }
    // Local mod (VISION 8.10): one mastery per wing, beside the middle ring-1 wheel.
    for (w, (sector, base_deg)) in [
        (Sector::Strength, -150.0f32),
        (Sector::Agility, -30.0),
        (Sector::Intelligence, 90.0),
    ]
    .into_iter()
    .enumerate()
    {
        let t = (base_deg + 10.0).to_radians();
        nodes.push(NodeDef {
            name: MASTERIES[w].0,
            stat: Stat::Might,
            value: 0.0,
            x: CENTER + t.cos() * 790.0,
            y: CENTER + t.sin() * 790.0,
            notable: true,
            keystone: false,
            sector,
        });
        let k = nodes.len() - 1;
        links.push((ring1_hubs[w][2], k));
    }

    // Local mod (VISION 8.10, third growth): two outer rings beyond the far keystones, appended
    // last so every saved allocation keeps its index.
    let mut ring5_hubs: Vec<Vec<usize>> = Vec::new();
    for (w, (sector, base_deg, ring4, ring5)) in [
        (Sector::Strength, -150.0f32, &STR_RING4, &STR_RING5),
        (Sector::Agility, -30.0, &AGI_RING4, &AGI_RING5),
        (Sector::Intelligence, 90.0, &INT_RING4, &INT_RING5),
    ]
    .into_iter()
    .enumerate()
    {
        let mut hubs4 = Vec::new();
        for (k, &theme) in ring4.iter().enumerate() {
            let off = -48.0 + 16.0 * k as f32;
            let from = (((off + 40.0) / 20.0).round() as usize).min(4);
            hubs4.push(wheel(&mut nodes, &mut links, ring3_hubs[w][from], base_deg + off, 1400.0, 1300.0, sector, theme));
        }
        let mut hubs5 = Vec::new();
        for (k, &theme) in ring5.iter().enumerate() {
            let off = -40.0 + 20.0 * k as f32;
            let from = (((off + 48.0) / 16.0).round() as usize).min(6);
            hubs5.push(wheel(&mut nodes, &mut links, hubs4[from], base_deg + off, 1600.0, 1505.0, sector, theme));
        }
        ring5_hubs.push(hubs5);
    }
    let mut hybrid_ring3 = Vec::new();
    for (k, &from) in hybrid_ring2.iter().enumerate() {
        let deg = [-90.0, 30.0, 150.0][k];
        hybrid_ring3.push(wheel(&mut nodes, &mut links, from, deg, 1400.0, 1300.0, Sector::Hybrid, HYBRID_RING3[k]));
    }

    // Local mod (VISION 8.10, fourth growth): two more rings per wing (9 wheels at 1,850, 11 at
    // 2,100), two hybrid rings, and one apex keystone per wing at 2,330; appended last so every
    // saved allocation keeps its index.
    for (w, (sector, base_deg, ring6, ring7, apex)) in [
        (Sector::Strength, -150.0f32, &STR_RING6, &STR_RING7, STR_APEX),
        (Sector::Agility, -30.0, &AGI_RING6, &AGI_RING7, AGI_APEX),
        (Sector::Intelligence, 90.0, &INT_RING6, &INT_RING7, INT_APEX),
    ]
    .into_iter()
    .enumerate()
    {
        let mut hubs6 = Vec::new();
        for (k, &theme) in ring6.iter().enumerate() {
            let off = -48.0 + 12.0 * k as f32;
            let from = (((off + 40.0) / 20.0).round().max(0.0) as usize).min(4);
            hubs6.push(wheel(&mut nodes, &mut links, ring5_hubs[w][from], base_deg + off, 1850.0, 1745.0, sector, theme));
        }
        let mut hubs7 = Vec::new();
        for (k, &theme) in ring7.iter().enumerate() {
            let off = -50.0 + 10.0 * k as f32;
            let from = (((off + 48.0) / 12.0).round().max(0.0) as usize).min(8);
            hubs7.push(wheel(&mut nodes, &mut links, hubs6[from], base_deg + off, 2100.0, 1995.0, sector, theme));
        }
        let (name, stat, value) = apex;
        let t = base_deg.to_radians();
        nodes.push(NodeDef {
            name,
            stat,
            value,
            x: CENTER + t.cos() * 2330.0,
            y: CENTER + t.sin() * 2330.0,
            notable: true,
            keystone: true,
            sector,
        });
        let k = nodes.len() - 1;
        links.push((hubs7[4], k));
        links.push((hubs7[6], k));
    }
    for (k, &from) in hybrid_ring3.iter().enumerate() {
        let deg = [-90.0, 30.0, 150.0][k];
        let h4 = wheel(&mut nodes, &mut links, from, deg, 1850.0, 1745.0, Sector::Hybrid, HYBRID_RING4[k]);
        wheel(&mut nodes, &mut links, h4, deg, 2100.0, 1995.0, Sector::Hybrid, HYBRID_RING5[k]);
    }

    relax(&mut nodes);
    route_through(&nodes, &mut links);
    untangle(&nodes, &mut links);
    Graph { nodes, links }
}

/// Whether segments `p1`-`p2` and `p3`-`p4` cross (touching ends do not count).
fn segs_cross(p1: (f32, f32), p2: (f32, f32), p3: (f32, f32), p4: (f32, f32)) -> bool {
    let ccw = |a: (f32, f32), b: (f32, f32), c: (f32, f32)| (c.1 - a.1) * (b.0 - a.0) - (b.1 - a.1) * (c.0 - a.0);
    let (d1, d2) = (ccw(p3, p4, p1), ccw(p3, p4, p2));
    let (d3, d4) = (ccw(p1, p2, p3), ccw(p1, p2, p4));
    d1 * d2 < 0.0 && d3 * d4 < 0.0
}

/// How many links (other than number `skip`) the segment `a`-`b` crosses.
fn crossings(nodes: &[NodeDef], links: &[(usize, usize)], a: usize, b: usize, skip: usize) -> usize {
    let at = |i: usize| (nodes[i].x, nodes[i].y);
    links
        .iter()
        .enumerate()
        .filter(|&(k, &(c, d))| k != skip && c != a && c != b && d != a && d != b)
        .filter(|&(_, &(c, d))| segs_cross(at(a), at(b), at(c), at(d)))
        .count()
}

/// Local mod (VISION 8.10): links that cross other links make the tree read as a knot. For each
/// crossing link, slide one end to a node at most two links away (so everything stays reachable)
/// when that crosses fewer links and draws across no node: a wheel is then left from the side
/// facing where the link goes.
fn untangle(nodes: &[NodeDef], links: &mut Vec<(usize, usize)>) {
    let dist = |a: usize, b: usize| (nodes[a].x - nodes[b].x).hypot(nodes[a].y - nodes[b].y);
    for _ in 0..6 {
        let mut changed = false;
        for k in 0..links.len() {
            let (a, b) = links[k];
            let base = crossings(nodes, links, a, b, k);
            if base == 0 {
                continue;
            }
            let limit = (dist(a, b) * 1.3).max(120.0);
            let mut best: Option<(usize, f32, (usize, usize))> = None;
            for (moving, keep) in [(a, b), (b, a)] {
                // Nodes within two links of `moving`, not using link `k` itself.
                let mut near = vec![moving];
                for _ in 0..2 {
                    let step: Vec<usize> = links
                        .iter()
                        .enumerate()
                        .filter(|&(j, _)| j != k)
                        .filter_map(|(_, &(x, y))| {
                            if near.contains(&x) {
                                Some(y)
                            } else if near.contains(&y) {
                                Some(x)
                            } else {
                                None
                            }
                        })
                        .collect();
                    for n in step {
                        if !near.contains(&n) {
                            near.push(n);
                        }
                    }
                }
                for &c in near.iter().skip(1) {
                    if c == keep || dist(c, keep) > limit || node_on_link(nodes, c, keep).is_some() {
                        continue;
                    }
                    let cr = crossings(nodes, links, c, keep, k);
                    let len = dist(c, keep);
                    if cr < base && best.is_none_or(|(bc, bl, _)| cr < bc || (cr == bc && len < bl)) {
                        best = Some((cr, len, (c, keep)));
                    }
                }
            }
            if let Some((_, _, link)) = best {
                links[k] = link;
                changed = true;
            }
        }
        let mut seen = std::collections::HashSet::new();
        links.retain(|&(a, b)| seen.insert((a.min(b), a.max(b))));
        if !changed {
            break;
        }
    }
}

/// How close (centre to line) a link may pass a node it does not join before it reads as joining it.
fn passes_over(n: &NodeDef) -> f32 {
    node_size(n) * 0.5 + 1.0
}

/// The node a link `a`-`b` is drawn across (the one nearest `a`), if any.
fn node_on_link(nodes: &[NodeDef], a: usize, b: usize) -> Option<usize> {
    let (ax, ay, bx, by) = (nodes[a].x, nodes[a].y, nodes[b].x, nodes[b].y);
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = (dx * dx + dy * dy).max(1e-6);
    let mut best: Option<(f32, usize)> = None;
    for (i, n) in nodes.iter().enumerate() {
        if i == a || i == b {
            continue;
        }
        let t = (((n.x - ax) * dx + (n.y - ay) * dy) / len2).clamp(0.0, 1.0);
        let (px, py) = (ax + t * dx, ay + t * dy);
        if (n.x - px).hypot(n.y - py) < passes_over(n) && best.is_none_or(|(bt, _)| t < bt) {
            best = Some((t, i));
        }
    }
    best.map(|(_, i)| i)
}

/// Local mod (VISION 8.10, the owner's "nodes go over each other"): a link drawn straight across
/// another node looks as if it joins that node, so make it join it: `a`-`b` becomes `a`-`i`-`b`.
/// The picture is unchanged; only the rules now match what the player sees.
fn route_through(nodes: &[NodeDef], links: &mut Vec<(usize, usize)>) {
    for _ in 0..12 {
        let mut changed = false;
        let mut out = Vec::with_capacity(links.len() + 16);
        for &(a, b) in links.iter() {
            match node_on_link(nodes, a, b) {
                Some(i) => {
                    out.push((a, i));
                    out.push((i, b));
                    changed = true;
                }
                None => out.push((a, b)),
            }
        }
        let mut seen = std::collections::HashSet::new();
        out.retain(|&(a, b)| seen.insert((a.min(b), a.max(b))));
        *links = out;
        if !changed {
            break;
        }
    }
}

const STR_RING4: [Theme; 7] = [
    ("Colossus Smash", Stat::Damage, 18.0),
    ("Battle Shout", Stat::Strength, 18.0),
    ("Shield Wall", Stat::Armor, 9.0),
    ("Berserker Rage", Stat::DoubleHit, 0.10),
    ("Commanding Presence", Stat::MaxHp, 0.16),
    ("Overpower", Stat::PhysAmp, 0.22),
    ("Whirling Steel", Stat::Area, 0.16),
];
const STR_RING5: [Theme; 5] = [
    ("Titan's Blood", Stat::MaxHp, 0.18),
    ("Ravager", Stat::Damage, 20.0),
    ("Living Wall", Stat::Armor, 10.0),
    ("Bloodbath", Stat::LifeLeech, 0.018),
    ("Earthbreaker", Stat::Area, 0.18),
];
const AGI_RING4: [Theme; 7] = [
    ("Killing Spree", Stat::DoubleHit, 0.10),
    ("Deadly Throw", Stat::CritMult, 0.35),
    ("Hunter's Mark", Stat::Crit, 0.08),
    ("Evasion", Stat::Dodge, 0.09),
    ("Blade Flurry", Stat::Haste, 0.12),
    ("Serpent Sting", Stat::PhysAmp, 0.22),
    ("Feline Swiftness", Stat::Speed, 0.12),
];
const AGI_RING5: [Theme; 5] = [
    ("Shadow Dance", Stat::Crit, 0.09),
    ("Bestial Wrath", Stat::Damage, 18.0),
    ("Wind Serpent", Stat::Speed, 0.13),
    ("Mutilate", Stat::CritMult, 0.40),
    ("Ghostly Strike", Stat::Dodge, 0.10),
];
const INT_RING4: [Theme; 7] = [
    ("Flamestrike", Stat::FireAmp, 0.26),
    ("Frost Nova", Stat::FrostAmp, 0.26),
    ("Shadow Bolt", Stat::ShadowAmp, 0.26),
    ("Holy Nova", Stat::HolyAmp, 0.26),
    ("Wrath", Stat::NatureAmp, 0.26),
    ("Arcane Missiles", Stat::SpellAmp, 0.22),
    ("Evocation", Stat::Regen, 2.2),
];
const INT_RING5: [Theme; 5] = [
    ("Inferno", Stat::FireAmp, 0.30),
    ("Ice Lance", Stat::FrostAmp, 0.30),
    ("Dark Pact", Stat::ShadowAmp, 0.30),
    ("Divine Spirit", Stat::Intelligence, 20.0),
    ("Tranquility", Stat::Regen, 2.5),
];
// ---- Local mod (VISION 8.10, fourth growth): rings 6 and 7, the apex keystones ----

const STR_RING6: [Theme; 9] = [
    ("Thunderfury's Echo", Stat::Damage, 22.0),
    ("Ironforge Bulwark", Stat::Armor, 11.0),
    ("Warchief's Blessing", Stat::MaxHp, 0.18),
    ("Rend and Tear", Stat::PhysAmp, 0.24),
    ("Last Stand", Stat::Fortify, 0.06),
    ("Shockwave", Stat::Area, 0.18),
    ("Bladestorm", Stat::DoubleHit, 0.11),
    ("Blood Craze", Stat::LifeLeech, 0.018),
    ("Spiked Pauldrons", Stat::Thorns, 14.0),
];
const STR_RING7: [Theme; 11] = [
    ("Might of Stormwind", Stat::Strength, 24.0),
    ("Onslaught", Stat::Damage, 24.0),
    ("Bastion of Lordaeron", Stat::Armor, 12.0),
    ("Heart of the Mountain", Stat::MaxHp, 0.20),
    ("Sundering Blows", Stat::PhysAmp, 0.26),
    ("Unyielding", Stat::Fortify, 0.07),
    ("Shattering Throw", Stat::BossDamage, 0.12),
    ("Rampage", Stat::DoubleHit, 0.12),
    ("Victory Rush", Stat::LifeOnKill, 6.0),
    ("Avatar", Stat::Area, 0.20),
    ("Gladiator's Resolve", Stat::Regen, 2.6),
];
const AGI_RING6: [Theme; 9] = [
    ("Cold Blood", Stat::CritMult, 0.40),
    ("Rapid Fire", Stat::Haste, 0.13),
    ("Trueshot Aura", Stat::Crit, 0.09),
    ("Cloak of Shadows", Stat::Dodge, 0.10),
    ("Sprint", Stat::Speed, 0.13),
    ("Lacerate", Stat::PhysAmp, 0.24),
    ("Flurry of Steel", Stat::DoubleHit, 0.11),
    ("Long Shot", Stat::Reach, 0.16),
    ("Treasure Hunter", Stat::MagicFind, 0.12),
];
const AGI_RING7: [Theme; 11] = [
    ("Grace of the Elune", Stat::Agility, 24.0),
    ("Marked for Death", Stat::Crit, 0.10),
    ("Ambush", Stat::CritMult, 0.45),
    ("Aspect of the Cheetah", Stat::Speed, 0.14),
    ("Vanish", Stat::Dodge, 0.11),
    ("Barrage", Stat::Haste, 0.14),
    ("Hemorrhage", Stat::PhysAmp, 0.26),
    ("Throat Slit", Stat::BossDamage, 0.12),
    ("Feeding Frenzy", Stat::LifeOnKill, 6.0),
    ("Fan of Knives", Stat::Area, 0.18),
    ("Eagle Eye", Stat::Reach, 0.18),
];
const INT_RING6: [Theme; 9] = [
    ("Combustion", Stat::FireAmp, 0.30),
    ("Shatter", Stat::FrostAmp, 0.30),
    ("Shadowform", Stat::ShadowAmp, 0.30),
    ("Holy Fire", Stat::HolyAmp, 0.30),
    ("Moonkin Form", Stat::NatureAmp, 0.30),
    ("Arcane Power", Stat::SpellAmp, 0.24),
    ("Presence of Mind", Stat::Haste, 0.12),
    ("Mana Spring", Stat::Regen, 2.6),
    ("Ice Barrier", Stat::Fortify, 0.06),
];
const INT_RING7: [Theme; 11] = [
    ("Wisdom of Dalaran", Stat::Intelligence, 24.0),
    ("Pyroclasm", Stat::FireAmp, 0.32),
    ("Winter's Chill", Stat::FrostAmp, 0.32),
    ("Soul Fire", Stat::ShadowAmp, 0.32),
    ("Lightwell", Stat::HolyAmp, 0.32),
    ("Starfall", Stat::NatureAmp, 0.32),
    ("Arcane Brilliance", Stat::SpellAmp, 0.26),
    ("Icy Veins", Stat::Haste, 0.13),
    ("Blizzard's Eye", Stat::Area, 0.20),
    ("Mana Shield", Stat::MaxHp, 0.16),
    ("Fortune of the Kirin Tor", Stat::MagicFind, 0.12),
];
const HYBRID_RING4: [Theme; 3] = [
    ("Warden's Vigil", Stat::Dodge, 0.10),
    ("Shaman's Fury", Stat::NatureAmp, 0.28),
    ("Crusader's Zeal", Stat::HolyAmp, 0.28),
];
const HYBRID_RING5: [Theme; 3] = [
    ("Shadow and Blade", Stat::CritMult, 0.42),
    ("Elemental Mastery", Stat::SpellAmp, 0.26),
    ("Ashbringer's Oath", Stat::Damage, 24.0),
];
/// The apex keystones, one at the far tip of each wing.
const STR_APEX: Theme = ("Avatar of War", Stat::Damage, 40.0);
const AGI_APEX: Theme = ("Thousand Cuts", Stat::DoubleHit, 0.25);
const INT_APEX: Theme = ("Archmage's Ascension", Stat::SpellAmp, 0.40);

const HYBRID_RING3: [Theme; 3] = [
    ("Cleave and Volley", Stat::Area, 0.16),
    ("Spellsword", Stat::SpellAmp, 0.18),
    ("Paladin's Oath", Stat::MaxHp, 0.16),
];

/// A cluster wheel's notable: its name, stat and value; the six ring minors take the same stat
/// at a third of the value, alternating with the sector's attribute.
type Theme = (&'static str, Stat, f32);

const STR_WHEELS: [Theme; 5] = [
    ("Bloodthirst", Stat::MaxHp, 0.14),
    ("Unstoppable Charge", Stat::Speed, 0.10),
    ("Skullsplitter", Stat::Damage, 16.0),
    ("Shieldwall", Stat::Armor, 8.0),
    ("Rend and Tear", Stat::PhysAmp, 0.20),
];
const AGI_WHEELS: [Theme; 5] = [
    ("Eagle Eye", Stat::Crit, 0.07),
    ("Quickdraw", Stat::Haste, 0.11),
    ("Ambush", Stat::CritMult, 0.30),
    ("Wind Walker", Stat::Speed, 0.11),
    ("Hundred Cuts", Stat::DoubleHit, 0.09),
];
const INT_WHEELS: [Theme; 5] = [
    ("Living Bomb", Stat::FireAmp, 0.22),
    ("Shatter", Stat::FrostAmp, 0.22),
    ("Shadow Weaving", Stat::ShadowAmp, 0.22),
    ("Divine Fury", Stat::HolyAmp, 0.22),
    ("Moonkin Form", Stat::NatureAmp, 0.22),
];
const HYBRID_WHEELS: [Theme; 6] = [
    ("Bladestorm", Stat::DoubleHit, 0.10),
    ("Rampage", Stat::Damage, 16.0),
    ("Arcane Archer", Stat::SpellAmp, 0.16),
    ("Trueshot Aura", Stat::Crit, 0.06),
    ("Crusader Strike", Stat::HolyAmp, 0.18),
    ("Seal of Command", Stat::PhysAmp, 0.18),
];

const STR_RING2: [Theme; 7] = [
    ("Earthshaker", Stat::Area, 0.14),
    ("Iron Will", Stat::MaxHp, 0.14),
    ("Mortal Strike", Stat::Damage, 16.0),
    ("Shield Slam", Stat::Armor, 8.0),
    ("Sweeping Strikes", Stat::DoubleHit, 0.09),
    ("Deep Wounds", Stat::PhysAmp, 0.20),
    ("Last Stand", Stat::MaxHp, 0.16),
];
const STR_RING3: [Theme; 5] = [
    ("Avatar", Stat::Strength, 18.0),
    ("Thunder Clap", Stat::Area, 0.16),
    ("Execute", Stat::Damage, 18.0),
    ("Bulwark", Stat::Armor, 9.0),
    ("Blood Craze", Stat::LifeLeech, 0.015),
];
const AGI_RING2: [Theme; 7] = [
    ("Aimed Shot", Stat::CritMult, 0.30),
    ("Rapid Fire", Stat::Haste, 0.11),
    ("Cheap Shot", Stat::Crit, 0.07),
    ("Sprint", Stat::Speed, 0.11),
    ("Slice and Dice", Stat::Haste, 0.11),
    ("Ambidexterity", Stat::DoubleHit, 0.09),
    ("Lethal Shots", Stat::Crit, 0.07),
];
const AGI_RING3: [Theme; 5] = [
    ("Vanish", Stat::Dodge, 0.08),
    ("Trueshot", Stat::PhysAmp, 0.20),
    ("Volley", Stat::Area, 0.14),
    ("Cold Blood", Stat::CritMult, 0.35),
    ("Adrenaline Rush", Stat::Haste, 0.12),
];
const INT_RING2: [Theme; 7] = [
    ("Pyroblast", Stat::FireAmp, 0.22),
    ("Ice Barrier", Stat::FrostAmp, 0.22),
    ("Shadowform", Stat::ShadowAmp, 0.22),
    ("Holy Fire", Stat::HolyAmp, 0.22),
    ("Starfire", Stat::NatureAmp, 0.22),
    ("Arcane Power", Stat::SpellAmp, 0.20),
    ("Presence of Mind", Stat::Haste, 0.10),
];
const INT_RING3: [Theme; 5] = [
    ("Combustion", Stat::FireAmp, 0.26),
    ("Icy Veins", Stat::Haste, 0.11),
    ("Mind Flay", Stat::ShadowAmp, 0.26),
    ("Lightwell", Stat::Regen, 2.0),
    ("Hurricane", Stat::Area, 0.16),
];
const HYBRID_RING2: [Theme; 3] = [
    ("Whirlwind", Stat::Area, 0.14),
    ("Arcane Shot", Stat::SpellAmp, 0.16),
    ("Holy Strength", Stat::Strength, 16.0),
];
/// The far keystones, two per wing; their bonus and price live in [`keystone_extras`].
const STR_KEYS: [Theme; 2] = [("Unbreakable", Stat::Armor, 14.0), ("Bloodlust", Stat::Damage, 30.0)];
const AGI_KEYS: [Theme; 2] = [("Ghost Step", Stat::Speed, 0.15), ("Eagle's Talons", Stat::CritMult, 0.40)];
const INT_KEYS: [Theme; 2] = [
    ("Elemental Overload", Stat::SpellAmp, 0.30),
    ("Mind over Matter", Stat::Intelligence, 30.0),
];

/// Local mod (VISION 8.10): a mastery per wing: take it once, then click it again to switch
/// between its three effects for free (`Run::masteries` holds the choice).
pub(super) type MasteryOption = (&'static str, &'static [(Stat, f32)]);
pub(super) const MASTERIES: [(&str, [MasteryOption; 3]); 3] = [
    (
        "Warlord's Mastery",
        [
            ("+15% life", &[(Stat::MaxHp, 0.15)]),
            ("+10% physical damage and +10% area", &[(Stat::PhysAmp, 0.10), (Stat::Area, 0.10)]),
            ("+8% extra strike chance", &[(Stat::DoubleHit, 0.08)]),
        ],
    ),
    (
        "Huntmaster's Mastery",
        [
            ("+8% critical strike chance", &[(Stat::Crit, 0.08)]),
            ("+12% move speed", &[(Stat::Speed, 0.12)]),
            ("+8% dodge", &[(Stat::Dodge, 0.08)]),
        ],
    ),
    (
        "Archmage's Mastery",
        [
            ("+15% spell damage", &[(Stat::SpellAmp, 0.15)]),
            ("+1 to all skill levels", &[(Stat::SkillLevels, 1.0)]),
            ("+10% less damage taken (fortify)", &[(Stat::Fortify, 0.10)]),
        ],
    ),
];

/// Which mastery (0-2) node `name` is, if any.
pub(super) fn mastery_of(name: &str) -> Option<usize> {
    MASTERIES.iter().position(|m| m.0 == name)
}

/// The bonuses of every taken mastery at its chosen option.
pub(super) fn mastery_bonuses(run: &Run) -> Vec<(Stat, f32)> {
    let mut out = Vec::new();
    for (i, n) in NODES.iter().enumerate() {
        let Some(m) = mastery_of(n.name) else { continue };
        if run.has_node(i) {
            let pick = usize::from(run.masteries[m]).min(2);
            out.extend_from_slice(MASTERIES[m].1[pick].1);
        }
    }
    out
}

/// The name of a ring minor that carries `stat`.
fn theme_minor(stat: Stat) -> &'static str {
    match stat {
        Stat::MaxHp => "Thick Blood",
        Stat::Speed => "Momentum",
        Stat::Damage => "Sharpened Edge",
        Stat::Armor => "Plated",
        Stat::PhysAmp => "Brutal Force",
        Stat::Crit => "Keen Eye",
        Stat::Haste => "Quick Hands",
        Stat::CritMult => "Cruelty",
        Stat::DoubleHit => "Follow Through",
        Stat::FireAmp => "Kindling",
        Stat::FrostAmp => "Rime",
        Stat::ShadowAmp => "Dusk",
        Stat::HolyAmp => "Radiance",
        Stat::NatureAmp => "Thornroot",
        Stat::SpellAmp => "Spellcraft",
        Stat::Area => "Wide Reach",
        Stat::Strength => "Might",
        Stat::Agility => "Grace",
        Stat::Intelligence => "Wisdom",
        Stat::Dodge => "Evasion",
        Stat::Regen => "Renewal",
        Stat::LifeLeech => "Bloodletting",
        Stat::Fortify => "Steadfast",
        Stat::Thorns => "Spiked",
        Stat::MagicFind => "Fortune",
        Stat::LifeOnKill => "Carrion",
        Stat::Reach => "Long Arm",
        Stat::BossDamage => "Giantslayer",
        _ => "Attunement",
    }
}

/// One PoE-style cluster wheel: a path node from `anchor` at radius `path_r`, then six minors
/// in a ring around a notable at radius `r` (angle `deg`); the ring's nearest node is the entry
/// and the notable hangs off the two ring nodes beside the far side.
#[allow(clippy::too_many_arguments)]
fn wheel(
    nodes: &mut Vec<NodeDef>,
    links: &mut Vec<(usize, usize)>,
    anchor: usize,
    deg: f32,
    r: f32,
    path_r: f32,
    sector: Sector,
    (name, stat, value): Theme,
) -> usize {
    let polar = |a: f32, rad: f32| {
        let t = a.to_radians();
        (CENTER + t.cos() * rad, CENTER + t.sin() * rad)
    };
    let attr = match sector {
        Sector::Strength => Some((Stat::Strength, "Might")),
        Sector::Agility => Some((Stat::Agility, "Grace")),
        Sector::Intelligence => Some((Stat::Intelligence, "Wisdom")),
        _ => None,
    };
    let push = |nodes: &mut Vec<NodeDef>, name, stat, value, (x, y): (f32, f32), notable| {
        nodes.push(NodeDef {
            name,
            stat,
            value,
            x,
            y,
            notable,
            keystone: false,
            sector,
        });
        nodes.len() - 1
    };
    let path = push(nodes, theme_minor(stat), stat, value * 0.3, polar(deg, path_r), false);
    links.push((anchor, path));
    let (cx, cy) = polar(deg, r);
    // The ring starts at the node facing the origin.
    let inward = (deg + 180.0).to_radians();
    let ring: Vec<usize> = (0..6)
        .map(|k| {
            let a = inward + k as f32 * std::f32::consts::TAU / 6.0;
            let at = (cx + a.cos() * 52.0, cy + a.sin() * 52.0);
            let (n, s, v) = match attr {
                Some((s, n)) if k % 2 == 1 => (n, s, 5.0),
                _ => (theme_minor(stat), stat, value * 0.3),
            };
            push(nodes, n, s, v, at, false)
        })
        .collect();
    links.push((path, ring[0]));
    for k in 0..6 {
        links.push((ring[k], ring[(k + 1) % 6]));
    }
    let hub = push(nodes, name, stat, value, (cx, cy), true);
    links.push((ring[2], hub));
    links.push((ring[4], hub));
    hub
}

/// Push apart any two nodes closer than their radii plus [`NODE_GAP`]; the Origin stays put.
fn relax(nodes: &mut [NodeDef]) {
    for _ in 0..200 {
        let mut moved = false;
        for i in 0..nodes.len() {
            for j in (i + 1)..nodes.len() {
                let want = (node_size(&nodes[i]) + node_size(&nodes[j])) * 0.5 + NODE_GAP;
                let (dx, dy) = (nodes[j].x - nodes[i].x, nodes[j].y - nodes[i].y);
                let d = (dx * dx + dy * dy).sqrt();
                if d >= want {
                    continue;
                }
                moved = true;
                // Coincident nodes part along a direction fixed by their indices.
                let (ux, uy) = if d > 1e-3 {
                    (dx / d, dy / d)
                } else {
                    let a = (i * 7 + j * 13) as f32;
                    (a.cos(), a.sin())
                };
                let need = want - d + 0.5;
                let (si, sj) = if i == 0 { (0.0, need) } else { (need * 0.5, need * 0.5) };
                nodes[i].x -= ux * si;
                nodes[i].y -= uy * si;
                nodes[j].x += ux * sj;
                nodes[j].y += uy * sj;
            }
        }
        if !moved {
            break;
        }
    }
    for n in nodes.iter_mut() {
        n.x = n.x.clamp(24.0, TREE_SIZE - 24.0);
        n.y = n.y.clamp(24.0, TREE_SIZE - 24.0);
    }
}

static GRAPH: LazyLock<Graph> = LazyLock::new(build_graph);

pub(super) static NODES: LazyLock<Vec<NodeDef>> = LazyLock::new(|| GRAPH.nodes.clone());
pub(super) static LINKS: LazyLock<Vec<(usize, usize)>> = LazyLock::new(|| GRAPH.links.clone());

impl Run {
    pub fn has_node(&self, i: usize) -> bool {
        if i == 0 {
            return true;
        }
        if i >= NODES.len() || i >= TREE_WORDS * 64 {
            return false;
        }
        (self.tree[i / 64] & (1u64 << (i % 64))) != 0
    }

    pub fn can_take(&self, i: usize) -> bool {
        if i == 0 || i >= NODES.len() || i >= TREE_WORDS * 64 || self.has_node(i) {
            return false;
        }
        LINKS.iter().any(|&(a, b)| {
            (a == i && self.has_node(b)) || (b == i && self.has_node(a))
        })
    }

    /// Take node `i`, spending one passive point and raising HP proportionally if max_hp grew.
    pub fn take_node(&mut self, i: usize) -> bool {
        if self.points == 0 || !self.can_take(i) {
            return false;
        }
        let old_max = self.stats().max_hp;
        self.tree[i / 64] |= 1u64 << (i % 64);
        self.points -= 1;
        let new_max = self.stats().max_hp;
        if new_max > old_max {
            self.hp = (self.hp + (new_max - old_max)).min(new_max);
        }
        self.version += 1;
        true
    }
}

// ---- Separate Skill Tree Window UI (`Phase::SkillTree`) ----

#[derive(Resource)]
pub(super) struct SkillTreeState {
    pub pan: Vec2,
    pub zoom: f32,
    dragging: bool,
    moved: f32,
    last_cursor: Vec2,
    last_version: u32,
    last_open: bool,
    /// Local mod: the lit stat family, if any.
    pub highlight: Option<usize>,
}

impl Default for SkillTreeState {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 0.76,
            dragging: false,
            moved: 0.0,
            last_cursor: Vec2::ZERO,
            last_version: u32::MAX,
            last_open: false,
            highlight: None,
        }
    }
}

#[derive(Component)]
pub(super) struct SkillTreeRoot;

#[derive(Component)]
pub(super) struct SkillTreeHeader;

#[derive(Component)]
pub(super) struct SkillTreeCanvas;

#[derive(Component)]
pub(super) struct TreeNodeBtn(pub usize);

#[derive(Component, Clone, Copy)]
pub(super) enum TreeUiBtn {
    Close,
    ResetView,
    /// Local mod (VISION 8.10): light up every node of one stat family.
    Highlight(usize),
}

/// Stat families the header can light up (the PoE search, without typing).
pub(super) const HIGHLIGHTS: [(&str, &[Stat]); 8] = [
    ("Life", &[Stat::MaxHp, Stat::Regen, Stat::LifeLeech, Stat::Strength]),
    ("Defence", &[Stat::Armor, Stat::Fortify, Stat::Dodge]),
    ("Crit", &[Stat::Crit, Stat::CritMult]),
    ("Speed", &[Stat::Speed, Stat::Haste, Stat::Agility]),
    ("Spell", &[Stat::SpellAmp, Stat::Intelligence, Stat::Growth]),
    (
        "Elemental",
        &[Stat::FireAmp, Stat::FrostAmp, Stat::ShadowAmp, Stat::HolyAmp, Stat::NatureAmp],
    ),
    ("Physical", &[Stat::PhysAmp, Stat::Damage, Stat::DoubleHit]),
    ("Area", &[Stat::Area, Stat::Reach]),
];

/// Whether node `n` belongs to highlight family `k` (by its own stat or a keystone's extras).
pub(super) fn lit(n: &NodeDef, k: usize) -> bool {
    let Some((_, stats)) = HIGHLIGHTS.get(k) else { return false };
    stats.contains(&n.stat)
        || (n.keystone && keystone_extras(n.name).iter().any(|(s, v)| *v > 0.0 && stats.contains(s)))
}

pub(super) fn setup_skill_tree(mut commands: Commands) {
    commands
        .spawn((
            SkillTreeRoot,
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.035, 0.055, 0.95)),
            GlobalZIndex(520),
            Interaction::None,
        ))
        .with_children(|root| {
            // Top bar (populated cleanly once HudFont is ready)
            root.spawn((
                SkillTreeHeader,
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(50.0),
                    padding: UiRect::axes(Val::Px(18.0), Val::Px(8.0)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    border: UiRect::bottom(Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.06, 0.065, 0.10, 0.98)),
                BorderColor::all(Color::srgb(0.45, 0.36, 0.14)),
            ));

            // Viewport holding the pannable, zoomable canvas
            root.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_grow: 1.0,
                    flex_basis: Val::Px(0.0),
                    min_height: Val::Px(0.0),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.025, 0.04, 0.96)),
            ))
            .with_children(|vp| {
                vp.spawn((
                    SkillTreeCanvas,
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(50.0),
                        top: Val::Percent(50.0),
                        margin: UiRect {
                            left: Val::Px(-CENTER),
                            top: Val::Px(-CENTER),
                            ..default()
                        },
                        width: Val::Px(TREE_SIZE),
                        height: Val::Px(TREE_SIZE),
                        ..default()
                    },
                ));
            });
        });
}

pub(super) fn skill_tree_keys(
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
) {
    if keys.just_pressed(KeyCode::KeyP) || keys.just_pressed(KeyCode::KeyK) {
        match *phase.get() {
            Phase::Playing | Phase::Character | Phase::Merchant | Phase::GemVendor | Phase::Stash => {
                next.set(Phase::SkillTree);
            }
            Phase::SkillTree => next.set(Phase::Playing),
            _ => {}
        }
    } else if keys.just_pressed(KeyCode::Escape) && *phase.get() == Phase::SkillTree {
        next.set(Phase::Playing);
    }
}

pub(super) fn skill_tree_input(
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mut state: ResMut<SkillTreeState>,
    mut run: ResMut<Run>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    windows: Query<&Window>,
    ui_btns: Query<(&Interaction, &TreeUiBtn), Changed<Interaction>>,
    node_btns: Query<(&Interaction, &TreeNodeBtn), Changed<Interaction>>,
    mut canvas_q: Query<(&mut UiTransform, &mut Node), With<SkillTreeCanvas>>,
) {
    let open = *phase.get() == Phase::SkillTree;
    if !open {
        state.dragging = false;
        state.last_open = false;
        wheel.clear();
        return;
    }

    for (inter, btn) in &ui_btns {
        if *inter == Interaction::Pressed {
            match btn {
                TreeUiBtn::Close => next.set(Phase::Playing),
                TreeUiBtn::ResetView => {
                    state.pan = Vec2::ZERO;
                    state.zoom = 0.76;
                }
                TreeUiBtn::Highlight(k) => {
                    state.highlight = if state.highlight == Some(*k) { None } else { Some(*k) };
                    // Force a rebuild of the canvas with the new glow.
                    state.last_version = u32::MAX;
                }
            }
        }
    }

    for ev in wheel.read() {
        let delta = if ev.y > 0.0 { 1.1 } else { 0.9 };
        state.zoom = (state.zoom * delta).clamp(0.18, 1.65);
    }

    if let Ok(win) = windows.single() {
        if let Some(cursor) = win.cursor_position() {
            if mouse.just_pressed(MouseButton::Left) {
                state.dragging = true;
                state.moved = 0.0;
                state.last_cursor = cursor;
            } else if mouse.pressed(MouseButton::Left) && state.dragging {
                let d = cursor - state.last_cursor;
                state.moved += d.length();
                state.pan = (state.pan + d).clamp(Vec2::splat(-1700.0), Vec2::splat(1700.0));
                state.last_cursor = cursor;
            }
        }
    }
    if mouse.just_released(MouseButton::Left) {
        state.dragging = false;
    }

    if state.moved < 8.0 {
        for (inter, btn) in &node_btns {
            if *inter == Interaction::Pressed {
                // Local mod: clicking a taken mastery switches its effect (free).
                let m = NODES.get(btn.0).and_then(|n| mastery_of(n.name));
                match m {
                    Some(m) if run.has_node(btn.0) => {
                        run.masteries[m] = (run.masteries[m] + 1) % 3;
                        run.version += 1;
                    }
                    _ => {
                        let _ = run.take_node(btn.0);
                    }
                }
            }
        }
    }

    if let Ok((mut tf, _)) = canvas_q.single_mut() {
        tf.translation = Val2::px(state.pan.x, state.pan.y);
        tf.scale = Vec2::splat(state.zoom);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_skill_tree(
    mut commands: Commands,
    phase: Res<State<Phase>>,
    run: Res<Run>,
    font: Option<Res<hud::HudFont>>,
    mut state: ResMut<SkillTreeState>,
    mut root_q: Query<&mut Node, With<SkillTreeRoot>>,
    header_q: Query<Entity, (With<SkillTreeHeader>, Without<SkillTreeCanvas>)>,
    canvas_q: Query<Entity, (With<SkillTreeCanvas>, Without<SkillTreeHeader>)>,
    children_q: Query<&Children>,
) {
    let open = *phase.get() == Phase::SkillTree;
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
    if state.last_open && state.last_version == run.version {
        return;
    }
    state.last_open = true;
    state.last_version = run.version;

    let font = font.0.clone();

    if let Ok(hdr) = header_q.single() {
        if let Ok(kids) = children_q.get(hdr) {
            for c in kids.iter() {
                commands.entity(c).despawn();
            }
        }
        commands.entity(hdr).with_children(|bar| {
            bar.spawn((
                Text::new(format!("PASSIVE SKILL TREE   •   {} Points Available", run.points)),
                TextFont {
                    font: font.clone(),
                    font_size: 18.5,
                    ..default()
                },
                TextColor(Color::srgb(1.0, 0.84, 0.25)),
            ));
            bar.spawn((
                Text::new("Drag: Pan  •  Scroll: Zoom  •  Red: STR   Green: AGI   Blue: INT"),
                TextFont {
                    font: font.clone(),
                    font_size: 12.5,
                    ..default()
                },
                TextColor(Color::srgb(0.75, 0.78, 0.84)),
            ));
            bar.spawn(Node {
                column_gap: Val::Px(10.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|right| {
                for (k, (label, _)) in HIGHLIGHTS.iter().enumerate() {
                    let on = state.highlight == Some(k);
                    right
                        .spawn((
                            Button,
                            TreeUiBtn::Highlight(k),
                            Node {
                                padding: UiRect::axes(Val::Px(7.0), Val::Px(4.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                ..default()
                            },
                            BackgroundColor(if on {
                                Color::srgb(0.10, 0.35, 0.40)
                            } else {
                                Color::srgb(0.10, 0.12, 0.18)
                            }),
                            BorderColor::all(Color::srgb(0.35, 0.85, 0.95)),
                        ))
                        .with_child((
                            Text::new(*label),
                            TextFont {
                                font: font.clone(),
                                font_size: 12.0,
                                ..default()
                            },
                            TextColor(Color::srgb(0.75, 0.95, 1.0)),
                        ));
                }
                right
                    .spawn((
                        Button,
                        TreeUiBtn::ResetView,
                        Node {
                            padding: UiRect::axes(Val::Px(10.0), Val::Px(5.0)),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.14, 0.18, 0.28)),
                        BorderColor::all(Color::srgb(0.55, 0.62, 0.82)),
                    ))
                    .with_child((
                        Text::new("Center"),
                        TextFont {
                            font: font.clone(),
                            font_size: 13.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));
                right
                    .spawn((
                        Button,
                        TreeUiBtn::Close,
                        Node {
                            padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.32, 0.10, 0.10)),
                        BorderColor::all(Color::srgb(0.85, 0.35, 0.35)),
                    ))
                    .with_child((
                        Text::new("Close (P)"),
                        TextFont {
                            font: font.clone(),
                            font_size: 13.0,
                            ..default()
                        },
                        TextColor(Color::WHITE),
                    ));
            });
        });
    }

    let Ok(canvas) = canvas_q.single() else {
        return;
    };
    if let Ok(kids) = children_q.get(canvas) {
        for c in kids.iter() {
            commands.entity(c).despawn();
        }
    }

    commands.entity(canvas).with_children(|parent| {
        // Links layer first so nodes sit on top cleanly
        for &(a, b) in LINKS.iter() {
            let (na, nb) = (&NODES[a], &NODES[b]);
            let d = Vec2::new(nb.x - na.x, nb.y - na.y);
            let len = d.length();
            let mid = Vec2::new((na.x + nb.x) * 0.5, (na.y + nb.y) * 0.5);
            let both_taken = run.has_node(a) && run.has_node(b);
            let edge_available = (run.has_node(a) && run.can_take(b))
                || (run.has_node(b) && run.can_take(a));
            let col = if both_taken {
                Color::srgb(1.0, 0.84, 0.25)
            } else if edge_available {
                Color::srgb(0.65, 0.68, 0.78)
            } else {
                Color::srgba(0.26, 0.28, 0.36, 0.75)
            };
            let thickness = if both_taken { 3.5 } else { 2.0 };
            parent.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(mid.x - len * 0.5),
                    top: Val::Px(mid.y - thickness * 0.5),
                    width: Val::Px(len),
                    height: Val::Px(thickness),
                    ..default()
                },
                UiTransform {
                    rotation: Rot2::radians(d.y.atan2(d.x)),
                    ..default()
                },
                BackgroundColor(col),
            ));
        }

        // Points HUD pill floating at top-left of canvas view is separate; put an anchor label near center
        parent.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(CENTER - 95.0),
                top: Val::Px(CENTER - 52.0),
                width: Val::Px(190.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Text::new(format!("{} Points Available", run.points)),
            TextFont {
                font: font.clone(),
                font_size: 13.5,
                ..default()
            },
            TextColor(if run.points > 0 {
                Color::srgb(0.35, 1.0, 0.45)
            } else {
                Color::srgb(0.70, 0.70, 0.75)
            }),
            TextLayout::new(Justify::Center, LineBreak::NoWrap),
        ));

        // Nodes
        for (i, n) in NODES.iter().enumerate() {
            let taken = run.has_node(i);
            let avail = run.can_take(i);
            let size = node_size(n);
            let sc = n.sector.color();
            let glow = state.highlight.is_some_and(|k| lit(n, k));
            let (bg, border) = if glow && !taken {
                (Color::srgb(0.05, 0.30, 0.36), Color::srgb(0.35, 0.95, 1.0))
            } else if taken {
                (Color::srgb(0.24, 0.20, 0.06), Color::srgb(1.0, 0.85, 0.25))
            } else if avail {
                (Color::srgb(0.10, 0.14, 0.22), sc)
            } else {
                (Color::srgb(0.06, 0.07, 0.10), sc.with_alpha(0.35))
            };
            parent
                .spawn((
                    Button,
                    TreeNodeBtn(i),
                    hud::TipFor::Node(i),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(n.x - size * 0.5),
                        top: Val::Px(n.y - size * 0.5),
                        width: Val::Px(size),
                        height: Val::Px(size),
                        border: UiRect::all(Val::Px(if n.keystone || taken { 2.5 } else { 1.5 })),
                        border_radius: BorderRadius::all(Val::Px(if n.keystone { 6.0 } else { size * 0.5 })),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(bg),
                    BorderColor::all(border),
                ))
                .with_children(|b| {
                    if n.keystone || n.notable || i == 0 {
                        let glyph = if i == 0 {
                            "O"
                        } else if n.keystone {
                            "K"
                        } else {
                            "+"
                        };
                        b.spawn((
                            Text::new(glyph),
                            TextFont {
                                font: font.clone(),
                                font_size: if n.keystone { 13.0 } else { 11.0 },
                                ..default()
                            },
                            TextColor(if taken {
                                Color::srgb(1.0, 0.88, 0.35)
                            } else {
                                sc
                            }),
                        ));
                    }
                });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashSet, VecDeque};

    /// Local mod: `SURVIVORS_TREE_DUMP=<file> cargo test ... dump_tree_layout -- --ignored` writes
    /// every node (`n x y size notable keystone`) and link (`l a b`) for offline drawing.
    #[test]
    #[ignore]
    fn dump_tree_layout() {
        let Ok(path) = std::env::var("SURVIVORS_TREE_DUMP") else { return };
        let mut out = String::new();
        for n in NODES.iter() {
            out.push_str(&format!("n {} {} {} {} {}
", n.x, n.y, node_size(n), n.notable as u8, n.keystone as u8));
        }
        for (a, b) in LINKS.iter() {
            out.push_str(&format!("l {a} {b}
"));
        }
        std::fs::write(path, out).unwrap();
    }

    #[test]
    fn links_hardly_cross() {
        let n = LINKS.len();
        let mut count = 0;
        for k in 0..n {
            let (a, b) = LINKS[k];
            count += crossings(&NODES, &LINKS[k + 1..], a, b, usize::MAX);
        }
        eprintln!("crossing link pairs: {count}");
        assert!(count <= 40, "{count} crossing link pairs");
    }

    #[test]
    fn no_link_is_drawn_across_another_node() {
        for &(a, b) in LINKS.iter() {
            assert_eq!(node_on_link(&NODES, a, b), None, "link {a}-{b} crosses a node");
        }
    }

    #[test]
    fn no_two_nodes_overlap() {
        for i in 0..NODES.len() {
            for j in (i + 1)..NODES.len() {
                let (a, b) = (&NODES[i], &NODES[j]);
                let d = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
                let want = (node_size(a) + node_size(b)) * 0.5 + NODE_GAP - 1.0;
                assert!(d >= want, "{} and {} overlap ({d:.1} < {want:.1})", a.name, b.name);
            }
        }
        assert!(NODES.iter().all(|n| (0.0..=TREE_SIZE).contains(&n.x) && (0.0..=TREE_SIZE).contains(&n.y)));
    }

    #[test]
    fn tree_has_940_plus_connected_nodes_within_bitset() {
        // Local mod (VISION 8.10, fourth growth): ~1,500 nodes.
        assert!(NODES.len() >= 1400, "expected >= 1400 nodes, got {}", NODES.len());
        assert!(NODES.len() <= TREE_WORDS * 64 - 1, "exceeded the bitset");

        let mut seen = HashSet::new();
        let mut q = VecDeque::new();
        seen.insert(0usize);
        q.push_back(0usize);
        while let Some(u) = q.pop_front() {
            for &(a, b) in LINKS.iter() {
                let nb = if a == u {
                    Some(b)
                } else if b == u {
                    Some(a)
                } else {
                    None
                };
                if let Some(v) = nb {
                    if seen.insert(v) {
                        q.push_back(v);
                    }
                }
            }
        }
        assert_eq!(seen.len(), NODES.len(), "some nodes are unreachable from Origin");
    }

    #[test]
    fn high_index_bitset_allocates_above_64() {
        let mut run = Run::default();
        run.points = 200;
        let idx = 100.min(NODES.len() - 1);
        // Walk shortest path to idx by greedily taking all reachable until idx is taken.
        for _ in 0..NODES.len() {
            if run.has_node(idx) {
                break;
            }
            let next = (1..NODES.len()).find(|&i| run.can_take(i)).unwrap();
            assert!(run.take_node(next));
        }
        assert!(run.has_node(idx));
    }
}

/// Local mod: keystones change how a build plays: a bonus and a price on top of the node's own
/// stat, PoE-style. Negative values are the price.
pub(super) fn keystone_extras(name: &str) -> &'static [(Stat, f32)] {
    match name {
        "Titan's Grip" => &[(Stat::Area, 0.20), (Stat::Speed, -0.10)],
        "Juggernaut Unbroken" => &[(Stat::Fortify, 0.12), (Stat::Haste, -0.10)],
        "Merciless Rampage" => &[(Stat::LifeLeech, 0.02), (Stat::MaxHp, -0.12)],
        "Tempest of Blades" => &[(Stat::Projectiles, 1.0), (Stat::Might, -0.10)],
        "Apex Assassin" => &[(Stat::Crit, 0.08), (Stat::MaxHp, -0.18)],
        "Windforce" => &[(Stat::Speed, 0.12), (Stat::Dodge, 0.10), (Stat::Armor, -10.0)],
        "Arcane Supremacy" => &[(Stat::SkillLevels, 1.0), (Stat::MaxHp, -0.12)],
        "Grand Magus" => &[(Stat::Area, 0.25), (Stat::Haste, -0.08)],
        "Prismatic Overlord" => &[(Stat::BossDamage, 0.30), (Stat::MaxHp, -0.08)],
        // Local mod (VISION 8.10): the six far keystones.
        "Unbreakable" => &[(Stat::Fortify, 0.10), (Stat::Speed, -0.12)],
        "Bloodlust" => &[(Stat::DoubleHit, 0.15), (Stat::LifeLeech, 0.015), (Stat::MaxHp, -0.10)],
        "Ghost Step" => &[(Stat::Dodge, 0.15), (Stat::Armor, -8.0)],
        "Eagle's Talons" => &[(Stat::Crit, 0.10), (Stat::Haste, -0.10)],
        "Elemental Overload" => &[(Stat::FireAmp, 0.30), (Stat::FrostAmp, 0.30), (Stat::MaxHp, -0.15)],
        "Mind over Matter" => &[(Stat::Fortify, 0.15), (Stat::MaxHp, 0.10), (Stat::Might, -0.10)],
        // Local mod (VISION 8.10, fourth growth): the apex keystones, the biggest prices.
        "Avatar of War" => &[(Stat::Area, 0.25), (Stat::Fortify, 0.10), (Stat::Speed, -0.15), (Stat::Haste, -0.10)],
        "Thousand Cuts" => &[(Stat::Haste, 0.20), (Stat::Crit, 0.05), (Stat::Damage, -15.0)],
        "Archmage's Ascension" => &[(Stat::SkillLevels, 1.0), (Stat::Area, 0.15), (Stat::MaxHp, -0.20)],
        _ => &[],
    }
}

#[cfg(test)]
mod keystone_tests {
    use super::*;

    #[test]
    fn every_keystone_has_a_bonus_and_a_price() {
        let keystones: Vec<_> = NODES.iter().filter(|n| n.keystone).collect();
        assert!(!keystones.is_empty());
        for k in keystones {
            let extras = keystone_extras(k.name);
            assert!(extras.iter().any(|&(_, v)| v > 0.0), "{} has no bonus", k.name);
            assert!(extras.iter().any(|&(_, v)| v < 0.0), "{} has no price", k.name);
        }
    }
}

#[cfg(test)]
mod mastery_tests {
    use super::*;

    #[test]
    fn masteries_exist_once_and_switch_effects() {
        for (name, _) in MASTERIES.iter() {
            assert_eq!(NODES.iter().filter(|n| n.name == *name).count(), 1, "{name}");
        }
        let mut run = Run::default();
        let i = NODES.iter().position(|n| n.name == MASTERIES[1].0).unwrap();
        assert!(mastery_bonuses(&run).is_empty());
        run.tree[i / 64] |= 1u64 << (i % 64);
        assert_eq!(mastery_bonuses(&run), vec![(Stat::Crit, 0.08)]);
        let crit = run.stats().crit;
        run.masteries[1] = 1;
        assert_eq!(mastery_bonuses(&run), vec![(Stat::Speed, 0.12)]);
        assert!(run.stats().crit < crit, "switching away drops the crit");
    }
}
