//! Local mod: the passive tree. A small web of WoW buff icons around a centre: Power up top,
//! Haste to the right, Defence to the left, a bridge node between each pair. Each level is a
//! point; a node can be taken once it touches one already taken.

use super::data::Stat;
use super::Run;

pub(super) struct Node {
    pub name: &'static str,
    pub stat: Stat,
    pub value: f32,
    /// Centre in the tree's 360 by 360 box.
    pub at: (f32, f32),
    /// The end of a branch: bigger, and worth more.
    pub notable: bool,
}

const fn n(name: &'static str, stat: Stat, value: f32, x: f32, y: f32) -> Node {
    Node {
        name,
        stat,
        value,
        at: (x, y),
        notable: false,
    }
}

const fn big(name: &'static str, stat: Stat, value: f32, x: f32, y: f32) -> Node {
    Node {
        notable: true,
        ..n(name, stat, value, x, y)
    }
}

/// Node 0 is the start, taken for free.
pub(super) static NODES: &[Node] = &[
    // 0
    n("Origin", Stat::Might, 0.0, 180.0, 185.0),
    // Power, straight up. 1-5
    n("Might", Stat::Might, 0.06, 180.0, 140.0),
    n("Keen Eye", Stat::Crit, 0.03, 180.0, 100.0),
    n("Might", Stat::Might, 0.06, 180.0, 62.0),
    n("Expanse", Stat::Area, 0.08, 180.0, 26.0),
    big("Arcane Supremacy", Stat::Might, 0.20, 238.0, 22.0),
    // Haste, down and right. 6-10
    n("Quickening", Stat::Haste, 0.05, 218.0, 207.0),
    n("Fleet Foot", Stat::Speed, 0.04, 253.0, 227.0),
    n("Quickening", Stat::Haste, 0.05, 287.0, 247.0),
    n("Magpie", Stat::Magnet, 0.20, 320.0, 266.0),
    big("Time Warp", Stat::Haste, 0.15, 332.0, 322.0),
    // Defence, down and left. 11-15
    n("Fortitude", Stat::MaxHp, 0.08, 142.0, 207.0),
    n("Stoneskin", Stat::Armor, 1.0, 107.0, 227.0),
    n("Renewal", Stat::Regen, 0.5, 73.0, 247.0),
    n("Fortitude", Stat::MaxHp, 0.08, 40.0, 266.0),
    big("Bulwark of Kings", Stat::Armor, 4.0, 28.0, 322.0),
    // Bridges between the branches. 16-18
    n("Precision", Stat::Crit, 0.04, 262.0, 118.0),
    n("Insight", Stat::Growth, 0.10, 180.0, 300.0),
    n("Reach", Stat::Area, 0.08, 98.0, 118.0),
];

/// Every connection, both ways.
pub(super) static LINKS: &[(usize, usize)] = &[
    (0, 1),
    (1, 2),
    (2, 3),
    (3, 4),
    (4, 5),
    (0, 6),
    (6, 7),
    (7, 8),
    (8, 9),
    (9, 10),
    (0, 11),
    (11, 12),
    (12, 13),
    (13, 14),
    (14, 15),
    (2, 16),
    (16, 8),
    (8, 17),
    (17, 13),
    (13, 18),
    (18, 2),
];

impl Run {
    pub(super) fn has_node(&self, i: usize) -> bool {
        i == 0 || self.tree & (1 << i) != 0
    }

    /// Takeable: not taken, and touching a taken node.
    pub(super) fn can_take(&self, i: usize) -> bool {
        !self.has_node(i)
            && LINKS.iter().any(|&(a, b)| {
                (a == i && self.has_node(b)) || (b == i && self.has_node(a))
            })
    }

    pub(super) fn take_node(&mut self, i: usize) -> bool {
        if self.points == 0 || !self.can_take(i) {
            return false;
        }
        self.points -= 1;
        self.tree |= 1 << i;
        self.version += 1;
        true
    }
}
