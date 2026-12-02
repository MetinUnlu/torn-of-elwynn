//! Local mod: the potion belt (VISION.md §8.11): PoE flasks in WoW clothing. Five potions on
//! `Shift+1..5`, each with charges refilled by kills (1 per monster, 3 per champion, 10 per boss)
//! and fully in town. Their timed effects feed [`Run::stats`] through [`apply`].

use bevy::prelude::*;

use super::hud::{HudFont, UiArt};
use super::{AreaMode, Phase, Run, Stats};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum PotionKind {
    Healing,
    Mongoose,
    Stoneshield,
    Giants,
    Swiftness,
}

pub(super) struct PotionDef {
    pub kind: PotionKind,
    pub name: &'static str,
    pub icon: &'static str,
    /// Charges one use costs, and the most it holds.
    pub cost: f32,
    pub max: f32,
    /// Seconds the effect lasts.
    pub secs: f32,
    pub summary: &'static str,
}

pub(super) const BELT: [PotionDef; 5] = [
    PotionDef {
        kind: PotionKind::Healing,
        name: "Healing Potion",
        icon: "Interface\\Icons\\INV_Potion_51.blp",
        cost: 15.0,
        max: 45.0,
        secs: 3.0,
        summary: "Heals 40% of max life over 3 s",
    },
    PotionDef {
        kind: PotionKind::Mongoose,
        name: "Elixir of the Mongoose",
        icon: "Interface\\Icons\\INV_Potion_32.blp",
        cost: 20.0,
        max: 50.0,
        secs: 6.0,
        summary: "+12% move speed and +5% critical strike chance for 6 s",
    },
    PotionDef {
        kind: PotionKind::Stoneshield,
        name: "Stoneshield Potion",
        icon: "Interface\\Icons\\INV_Potion_69.blp",
        cost: 25.0,
        max: 50.0,
        secs: 5.0,
        summary: "+8 armour and 10% less damage taken for 5 s: drink before a slam",
    },
    PotionDef {
        kind: PotionKind::Giants,
        name: "Elixir of the Giants",
        icon: "Interface\\Icons\\INV_Potion_61.blp",
        cost: 20.0,
        max: 40.0,
        secs: 6.0,
        summary: "+15% area and +10% damage for 6 s",
    },
    PotionDef {
        kind: PotionKind::Swiftness,
        name: "Swiftness Potion",
        icon: "Interface\\Icons\\INV_Potion_95.blp",
        cost: 15.0,
        max: 45.0,
        secs: 3.0,
        summary: "+30% move speed for 3 s",
    },
];

const KEYS: [KeyCode; 5] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
];

/// Local mod (VISION 8.11, second half): the mods a reagent can put on a belt potion, by
/// `Run::potion_mods` value (0 = none). Seething fits the Healing Potion only.
pub(super) const POTION_MODS: [&str; 5] = ["", "Enduring", "Ample", "Concentrated", "Seething"];

/// `(cost, max charges, seconds)` of potion `k` with mod `m`.
pub(super) fn numbers(k: usize, m: u8) -> (f32, f32, f32) {
    let p = &BELT[k.min(BELT.len() - 1)];
    match m {
        1 => (p.cost, p.max, p.secs * 1.5),
        2 => (p.cost, p.max * 1.4, p.secs),
        3 => (p.cost * 0.7, p.max, p.secs),
        _ => (p.cost, p.max, p.secs),
    }
}

/// What a mod does, for tooltips and banners.
pub(super) fn mod_blurb(m: u8) -> &'static str {
    match m {
        1 => "lasts 50% longer",
        2 => "holds 40% more charges",
        3 => "costs 30% fewer charges",
        4 => "heals 30% of life at once instead of over time",
        _ => "",
    }
}

/// The potion's name with its mod: "Enduring Healing Potion".
pub(super) fn name_of(k: usize, m: u8) -> String {
    let base = BELT[k.min(BELT.len() - 1)].name;
    match POTION_MODS.get(usize::from(m)).copied().unwrap_or("") {
        "" => base.to_string(),
        pre => format!("{pre} {base}"),
    }
}

/// A reagent puts a mod on one belt potion (replacing any it had). `seed` was rolled at the drop.
pub(super) fn apply_reagent(run: &mut Run, seed: u8) -> String {
    let k = usize::from(seed) % BELT.len();
    let options: &[u8] = if BELT[k].kind == PotionKind::Healing { &[1, 2, 3, 4] } else { &[1, 2, 3] };
    let m = options[usize::from(seed / 5) % options.len()];
    run.potion_mods[k] = m;
    let max = numbers(k, m).1;
    run.potion_charges[k] = run.potion_charges[k].min(max);
    run.version += 1;
    let name = name_of(k, m);
    let article = if name.starts_with(['A', 'E']) { "an" } else { "a" };
    format!("Alchemy! Your belt now holds {article} {name}: {}.", mod_blurb(m))
}

/// Full charges for a belt with these mods.
pub(super) fn full_for(mods: &[u8; 5]) -> [f32; 5] {
    std::array::from_fn(|k| numbers(k, mods[k]).1)
}

/// Full charges: a fresh character and every arrival in town.
pub(super) fn full() -> [f32; 5] {
    BELT.map(|p| p.max)
}

/// Charges from a kill: 1 per monster, 3 per champion, 10 per boss.
pub(super) fn on_kill(run: &mut Run, boss: bool, champion: bool) {
    let gain = if boss {
        10.0
    } else if champion {
        3.0
    } else {
        1.0
    };
    let full = full_for(&run.potion_mods);
    for (c, max) in run.potion_charges.iter_mut().zip(full) {
        *c = (*c + gain).min(max);
    }
}

/// Drink potion `k` if it has the charges; returns whether it was drunk.
pub(super) fn drink(run: &mut Run, k: usize) -> bool {
    let Some(p) = BELT.get(k) else { return false };
    let m = run.potion_mods[k];
    let (cost, _, secs) = numbers(k, m);
    if run.potion_charges[k] < cost {
        return false;
    }
    run.potion_charges[k] -= cost;
    run.potion_t[k] = secs;
    super::objectives::fail_on(run, super::objectives::TEETOTAL);
    if p.kind == PotionKind::Healing {
        // Local mod (VISION 9.1): a Healing Potion cleanses the Stranglethorn boss's Venom.
        run.venom = 0;
        run.venom_t = 0.0;
        let max = run.stats().max_hp;
        if m == 4 {
            // Seething: a gulp that lands at once, for less.
            run.hp = (run.hp + max * 0.30).min(max);
            run.potion_t[k] = 0.5;
        } else {
            run.heal_rate = max * 0.40 / secs;
            run.heal_t = secs;
        }
    }
    run.version += 1;
    true
}

/// The active potions' bonuses on top of everything else (called at the end of `Run::stats`).
pub(super) fn apply(s: &mut Stats, active: &[f32; 5]) {
    for (p, t) in BELT.iter().zip(active) {
        if *t <= 0.0 {
            continue;
        }
        match p.kind {
            PotionKind::Healing => {}
            PotionKind::Mongoose => {
                s.speed *= 1.12;
                s.crit += 0.05;
            }
            PotionKind::Stoneshield => {
                s.armor += 8.0;
                s.fortify += 0.10;
            }
            PotionKind::Giants => {
                s.area += 0.15;
                s.might *= 1.10;
            }
            PotionKind::Swiftness => s.speed *= 1.30,
        }
    }
}

/// `Shift+1..5` drinks; the timers run on game time (they stop while paused).
pub(super) fn use_potions(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    phase: Res<State<Phase>>,
    mut run: ResMut<Run>,
) {
    let dt = time.delta_secs();
    for t in &mut run.potion_t {
        *t = (*t - dt).max(0.0);
    }
    let full = full_for(&run.potion_mods);
    if matches!(run.area, AreaMode::Town) && run.potion_charges != full {
        run.potion_charges = full;
    }
    if *phase.get() != Phase::Playing || run.dead_t.is_some() {
        return;
    }
    if !keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
        return;
    }
    for (k, key) in KEYS.iter().enumerate() {
        if keys.just_pressed(*key) {
            let name = BELT[k].name;
            if !drink(&mut run, k) {
                run.banner = Some((format!("{name}: not enough charges (kill to refill)"), 1.5));
            }
        }
    }
}

/// Whether a potion key chord is held: skill keys must not fire under Shift.
pub(super) fn shift_held(keys: &ButtonInput<KeyCode>) -> bool {
    keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])
}

#[derive(Component)]
pub(super) struct BeltRoot;
#[derive(Component)]
pub(super) struct BeltSlot(pub usize);
#[derive(Component)]
pub(super) struct BeltFill(pub usize);

pub(super) fn setup_belt(mut commands: Commands, font: Option<Res<HudFont>>) {
    let Some(font) = font else { return };
    commands
        .spawn((
            BeltRoot,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(14.0),
                bottom: Val::Px(14.0),
                column_gap: Val::Px(4.0),
                align_items: AlignItems::End,
                ..default()
            },
            Visibility::Hidden,
            GlobalZIndex(5),
        ))
        .with_children(|belt| {
            for (k, p) in BELT.iter().enumerate() {
                belt.spawn((
                    BeltSlot(k),
                    Node {
                        width: Val::Px(36.0),
                        height: Val::Px(46.0),
                        flex_direction: FlexDirection::Column,
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BorderColor::all(Color::srgb(0.35, 0.28, 0.15)),
                    BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)),
                    Interaction::default(),
                    super::hud::TipFor::Potion(k),
                ))
                .with_children(|s| {
                    s.spawn((
                        Node {
                            width: Val::Px(34.0),
                            height: Val::Px(34.0),
                            ..default()
                        },
                        ImageNode::default(),
                        UiArt::crop(p.icon, [0.0, 1.0, 0.0, 1.0]),
                    ));
                    s.spawn((
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Px(6.0),
                            margin: UiRect::top(Val::Px(3.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.15, 0.12, 0.08)),
                    ))
                    .with_children(|bar| {
                        bar.spawn((
                            BeltFill(k),
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.85, 0.2, 0.2)),
                        ));
                    });
                    s.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(2.0),
                            top: Val::Px(0.0),
                            ..default()
                        },
                        super::hud::text_bundle(&font.0, format!("{}", k + 1), 11.0, Color::srgb(0.55, 0.85, 1.0)),
                    ));
                });
            }
            belt.spawn((
                Node {
                    margin: UiRect::left(Val::Px(4.0)),
                    ..default()
                },
                super::hud::text_bundle(&font.0, "Shift", 11.0, Color::srgb(0.55, 0.85, 1.0)),
            ));
        });
}

/// Charge bars (red while a use is short, green when ready) and a gold edge while a potion acts.
pub(super) fn refresh_belt(
    phase: Res<State<Phase>>,
    run: Res<Run>,
    mut root: Query<&mut Visibility, With<BeltRoot>>,
    mut fills: Query<(&BeltFill, &mut Node, &mut BackgroundColor)>,
    mut slots: Query<(&BeltSlot, &mut BorderColor)>,
) {
    let show = !matches!(phase.get(), Phase::Menu | Phase::GameOver);
    if let Ok(mut v) = root.single_mut() {
        let want = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    if !show {
        return;
    }
    for (BeltFill(k), mut node, mut bg) in &mut fills {
        let (cost, max, _) = numbers(*k, run.potion_mods[*k]);
        let c = run.potion_charges[*k];
        node.width = Val::Percent((c / max * 100.0).clamp(0.0, 100.0));
        let want = if c >= cost {
            Color::srgb(0.3, 0.85, 0.3)
        } else {
            Color::srgb(0.85, 0.2, 0.2)
        };
        if bg.0 != want {
            bg.0 = want;
        }
    }
    for (BeltSlot(k), mut edge) in &mut slots {
        let want = if run.potion_t[*k] > 0.0 {
            BorderColor::all(Color::srgb(1.0, 0.82, 0.25))
        } else {
            BorderColor::all(Color::srgb(0.35, 0.28, 0.15))
        };
        *edge = want;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charges_refill_cap_and_gate_drinking() {
        let mut run = Run::default();
        run.potion_charges = [0.0; 5];
        assert!(!drink(&mut run, 0), "no charges, no drink");
        for _ in 0..14 {
            on_kill(&mut run, false, false);
        }
        assert!(!drink(&mut run, 0), "14 < 15");
        on_kill(&mut run, false, true);
        assert!(drink(&mut run, 0));
        assert!(run.heal_t > 0.0 && run.potion_t[0] > 0.0);
        for _ in 0..20 {
            on_kill(&mut run, true, false);
        }
        assert_eq!(run.potion_charges, full(), "charges cap at max");
        let base = run.stats().speed;
        run.potion_t[4] = 1.0;
        assert!(run.stats().speed > base * 1.29, "Swiftness feeds the stats");
    }
}

#[cfg(test)]
mod reagent_tests {
    use super::*;

    #[test]
    fn reagents_mod_the_belt() {
        let mut run = Run::default();
        for seed in 0..=255u8 {
            let mut r = Run::default();
            apply_reagent(&mut r, seed);
            let k = usize::from(seed) % BELT.len();
            let m = r.potion_mods[k];
            assert!((1..=4).contains(&m));
            assert!(m != 4 || BELT[k].kind == PotionKind::Healing, "Seething is for healing only");
        }
        // Ample raises the cap; Concentrated lowers the cost; Seething heals at once.
        run.potion_mods[1] = 2;
        assert!(full_for(&run.potion_mods)[1] > BELT[1].max);
        assert!(numbers(2, 3).0 < BELT[2].cost);
        run.potion_mods[0] = 4;
        run.potion_charges = full_for(&run.potion_mods);
        run.hp = 1.0;
        assert!(drink(&mut run, 0));
        assert!(run.hp > 1.0 && run.heal_t <= 0.0);
        assert_eq!(name_of(0, 4), "Seething Healing Potion");
    }
}
