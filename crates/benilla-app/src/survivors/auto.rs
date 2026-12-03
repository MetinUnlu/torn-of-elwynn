//! `WOW_SURVIVORS_AUTO=<class name>`: a hands-off run for testing. It picks the class and its first
//! look, begins once the world is up, takes a random card at every level, walks to the nearest
//! gem away from the crowd and logs the run every ten seconds; `WOW_SURVIVORS_SHOTS=<dir>` also
//! saves a screenshot every few seconds, which needs no window focus. A `:idle`, `:all` or `:late`
//! suffix on the class name changes the run, as the fields below say. `WOW_SURVIVORS_MAP=<index or
//! name>` picks the battleground.
//!
//! Local mod (VISION.md §13.6): `WOW_SURVIVORS_TOUR=1` adds the screenshot tour. After the usual town
//! shots it opens, photographs and closes every other screen (`TOUR_TOWN`), then on the road stages a
//! fight (`TOUR_ROAD`): health bars on a hurt pack, a low-health moment, a burst of banners, the zone
//! map, a called boss and its slam. Each picture is named for its step; the log says when it is done.

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};

use super::enemies::{Enemy, Gem};
use super::hero::Hero;
use super::hud::{self, Offer};
use super::units::flat;
use super::{data, AreaMode, Phase, Rng, Run, Selection};

#[derive(Resource)]
pub(super) struct Auto {
    /// Local mod: road packs skipped because the bot could not reach them, and the progress clock.
    skip: usize,
    best_d: f32,
    pack_stuck_t: f32,
    /// Kills seen last, seconds without a new one, and seconds left ignoring nearby foes.
    last_kills: u32,
    no_kill_t: f32,
    ignore_t: f32,
    /// A random heading held for a moment to back out of a pocket between trunks and logs.
    wiggle: Vec3,
    wiggle_t: f32,
    /// Local mod: the loot-label check's drop is on the ground.
    loot_dropped: bool,
    /// Local mod: the boss test's boss has been called.
    boss_called: bool,
    /// Local mod (VISION 13.6): the screenshot tour is on; its step clock; the health and god mode
    /// to put back after the staged low-health moment; banners staged so far; whether it is done.
    tour: bool,
    tour_t: f32,
    tour_save: Option<(f32, bool)>,
    tour_banner: u8,
    tour_done: bool,
    class: usize,
    /// An index into [`data::MAPS`].
    map: usize,
    /// `<class>:idle`: stand still, to reach the results screen quickly.
    idle: bool,
    /// `<class>:all`: the class's whole ability pool from the first second.
    all: bool,
    /// `<class>:late`: the whole pool at its top level, two thirds of the way in, for the crowd at
    /// its thickest.
    late: bool,
    frames: u32,
    wait: f32,
    shots: Option<std::path::PathBuf>,
    shot_t: f32,
    shot_n: u32,
    log_t: f32,
    dir: Vec3,
    /// Local mod: obstacle-detour state so auto-mode routes around fences, rocks and houses.
    last_pos: Option<Vec3>,
    stuck_t: f32,
    detour_t: f32,
    detour_sign: f32,
    /// The screens already captured once: the menu, the first level-ups, the results.
    seen: Vec<String>,
}

impl Auto {
    /// One screenshot named for this screen, the first time it shows.
    fn capture_once(&mut self, commands: &mut Commands, name: String) {
        if self.seen.contains(&name) {
            return;
        }
        // A browser has no folder to write to: the moment goes to the console instead, for a
        // DevTools driver to screenshot.
        let Some(dir) = &self.shots else {
            info!("survivors auto: capture {name}");
            self.seen.push(name);
            return;
        };
        let path = dir.join(format!("{name}.png"));
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path));
        self.seen.push(name);
    }

    fn saw(&self, name: &str) -> bool {
        self.seen.iter().any(|s| s == name)
    }

    /// A tour step's picture; the step clock starts over.
    fn tour_shot(&mut self, commands: &mut Commands, name: &str) {
        info!("survivors auto: tour {name}");
        self.capture_once(commands, name.into());
        self.tour_t = 0.0;
    }

    /// A tour step that could not be staged in time: noted, and the tour moves on.
    fn tour_skip(&mut self, name: &str) {
        info!("survivors auto: tour skipped {name}");
        self.seen.push(name.into());
        self.tour_t = 0.0;
    }
}

/// Local mod (VISION 13.6): the tour's town screens, after the usual town, gems, inventory, tree and
/// loot shots, in order.
const TOUR_TOWN: [&str; 9] =
    ["help", "collection", "merchant", "stash", "forge", "device", "townmap", "pause", "admin"];
/// The tour's road steps, after the usual road shot.
const TOUR_ROAD: [&str; 6] = ["bars", "danger", "banners", "roadmap", "boss", "slam"];

/// The first step of `steps` not yet seen.
fn next_tour_step(seen: &[String], steps: &[&'static str]) -> Option<&'static str> {
    steps.iter().copied().find(|s| !seen.iter().any(|x| x == s))
}

/// Local mod (VISION 13.6): the road half of the tour, a staged fight, one step at a time.
fn tour_road(
    auto: &mut Auto,
    commands: &mut Commands,
    run: &mut Run,
    enemies: &Query<&Enemy>,
    spawner: &mut super::enemies::Spawner,
    next: &mut NextState<Phase>,
    dt: f32,
) {
    if !auto.saw("road") {
        return;
    }
    auto.tour_t += dt;
    // The low-health moment is undone half a second after its picture, never in the same frame.
    if auto.tour_save.is_some() && auto.saw("danger") {
        if auto.tour_t > 0.5 {
            if let Some((hp, god)) = auto.tour_save.take() {
                run.hp = hp.max(run.hp);
                run.god_mode = god;
            }
        }
        return;
    }
    let Some(step) = next_tour_step(&auto.seen, &TOUR_ROAD) else {
        if !auto.tour_done {
            auto.tour_done = true;
            info!("survivors auto: tour done, {} pictures: {}", auto.seen.len(), auto.seen.join(" "));
        }
        return;
    };
    let t = auto.tour_t;
    match step {
        "bars" => {
            let hurt = enemies.iter().filter(|e| !e.dead && e.hp < e.max_hp).count();
            if hurt >= 3 || (hurt >= 1 && t > 30.0) {
                auto.tour_shot(commands, step);
            } else if t > 90.0 {
                auto.tour_skip(step);
            }
        }
        "danger" => {
            if auto.tour_save.is_none() && t > 2.0 {
                // God mode holds the hero up while the screen shows how low health looks.
                auto.tour_save = Some((run.hp, run.god_mode));
                run.god_mode = true;
                run.hp = run.stats().max_hp * 0.15;
            } else if auto.tour_save.is_some() && t > 2.9 {
                auto.tour_shot(commands, step);
            }
        }
        "banners" => {
            const LINES: [&str; 3] = [
                "Hogger slain!",
                "A unique drops: Thunderfury, Blessed Blade of the Windseeker!",
                "Objective complete: +1 Orb of Imbuing and 120 gold",
            ];
            let k = auto.tour_banner as usize;
            if k < LINES.len() && t > 1.0 + 0.4 * k as f32 {
                run.banner = Some((LINES[k].to_string(), 3.0));
                auto.tour_banner += 1;
            } else if k == LINES.len() && t > 2.4 {
                auto.tour_shot(commands, step);
            }
        }
        "roadmap" => {
            if t > 1.5 {
                next.set(Phase::WorldMap);
            }
        }
        "boss" => {
            if !auto.boss_called {
                auto.boss_called = true;
                spawner.request_boss();
                auto.tour_t = 0.0;
                info!("survivors auto: tour calls a boss");
                return;
            }
            let near = enemies.iter().any(|e| e.boss && !e.area_boss && !e.dead && e.aggro);
            if near && t > 3.0 {
                auto.tour_shot(commands, step);
            } else if t > 25.0 {
                auto.tour_skip(step);
            }
        }
        _ => {
            // The slam: a boss or elite mid wind-up, its ring on the ground.
            if enemies.iter().any(|e| !e.dead && e.windup_t > 0.25) {
                auto.tour_shot(commands, step);
            } else if t > 40.0 {
                auto.tour_skip(step);
            }
        }
    }
}

pub(super) fn from_env() -> Option<Auto> {
    let want = crate::webenv::var("WOW_SURVIVORS_AUTO")?;
    let (name, mode) = want.trim().split_once(':').unwrap_or((want.trim(), ""));
    let idle = mode.eq_ignore_ascii_case("idle");
    let late = mode.eq_ignore_ascii_case("late");
    let all = late || mode.eq_ignore_ascii_case("all");
    let class = data::CLASSES
        .iter()
        .position(|c| c.name.eq_ignore_ascii_case(name))
        .unwrap_or(0);
    let map = crate::webenv::var("WOW_SURVIVORS_MAP").map_or(0, |m| {
        let m = m.trim().to_ascii_lowercase();
        m.parse::<usize>()
            .ok()
            .filter(|&i| i < data::MAPS.len())
            .unwrap_or_else(|| {
                data::MAPS
                    .iter()
                    .position(|d| d.name.to_ascii_lowercase().contains(&m))
                    .unwrap_or(0)
            })
    });
    let shots = std::env::var_os("WOW_SURVIVORS_SHOTS").map(std::path::PathBuf::from);
    if let Some(dir) = &shots {
        let _ = std::fs::create_dir_all(dir);
    }
    Some(Auto {
        class,
        map,
        idle,
        all,
        late,
        frames: 0,
        wait: 0.0,
        shots,
        shot_t: 3.0,
        shot_n: 0,
        log_t: 0.0,
        dir: Vec3::ZERO,
        last_pos: None,
        stuck_t: 0.0,
        detour_t: 0.0,
        detour_sign: 1.0,
        seen: Vec::new(),
        skip: 0,
        best_d: f32::MAX,
        pack_stuck_t: 0.0,
        last_kills: 0,
        no_kill_t: 0.0,
        ignore_t: 0.0,
        wiggle: Vec3::ZERO,
        wiggle_t: 0.0,
        loot_dropped: false,
        boss_called: false,
        tour: crate::webenv::var("WOW_SURVIVORS_TOUR").is_some(),
        tour_t: 0.0,
        tour_save: None,
        tour_banner: 0,
        tour_done: false,
    })
}

/// The walk the autopilot steers, for [`super::hero::drive_hero`].
pub(super) fn steer(auto: &Auto) -> Vec3 {
    auto.dir
}

/// Toward the nearest gem, pushed off by every enemy close enough to bite, drifting home when
/// there is nothing to pick up.
pub(super) fn plan(
    time: Res<Time<Real>>,
    mut auto: ResMut<Auto>,
    run: Res<Run>,
    selection: Res<Selection>,
    hero: Query<&Transform, With<Hero>>,
    gems: Query<&Transform, (With<Gem>, Without<Hero>)>,
    foes: Query<(&Transform, &Enemy), Without<Hero>>,
    mut spawner: ResMut<super::enemies::Spawner>,
) {
    let Some(hero) = hero.single().ok().filter(|_| !auto.idle) else {
        auto.dir = Vec3::ZERO;
        return;
    };
    if matches!(run.area, AreaMode::Town) {
        auto.dir = Vec3::ZERO;
        return;
    }
    let at = hero.translation;
    // Local mod: `WOW_SURVIVORS_BOSSTEST=1` calls a boss next to the hero once at 25 s on the road,
    // to exercise boss mechanics (slam) without clearing a whole road first.
    if run.elapsed > 25.0
        && !auto.boss_called
        && std::env::var_os("WOW_SURVIVORS_BOSSTEST").is_some()
    {
        auto.boss_called = true;
        spawner.request_boss();
        info!("survivors auto: boss test, calling a boss");
    }
    let mut want = gems
        .iter()
        .map(|t| flat(t.translation - at))
        .filter(|d| d.length() < 30.0)
        .min_by(|a, b| a.length().total_cmp(&b.length()))
        .map_or(Vec3::ZERO, |d| d.normalize_or_zero());
    // Local mod: no kill in 6 s while foes are near means they sit where the bot cannot reach
    // (behind a trunk, up a cliff): ignore them for a while, skip their pack and walk on.
    let dt = time.delta_secs();
    auto.ignore_t = (auto.ignore_t - dt).max(0.0);
    if run.kills != auto.last_kills {
        auto.last_kills = run.kills;
        auto.no_kill_t = 0.0;
    } else {
        auto.no_kill_t += dt;
        if auto.no_kill_t > 6.0 && auto.ignore_t <= 0.0 {
            auto.no_kill_t = 0.0;
            auto.ignore_t = 8.0;
            let skip = auto.skip;
            auto.skip = spawner
                .packs
                .iter()
                .enumerate()
                .find(|(i, p)| *i >= skip && !p.cleared)
                .map_or(skip, |(i, _)| i + 1);
            auto.best_d = f32::MAX;
            let a = time.elapsed_secs() * 7.31;
            auto.wiggle = Vec3::new(a.cos(), 0.0, a.sin());
            auto.wiggle_t = 1.5;
            info!("survivors auto: no kills for 6 s, walking on past pack {}", auto.skip - 1);
        }
    }
    auto.wiggle_t = (auto.wiggle_t - dt).max(0.0);
    if auto.wiggle_t > 0.0 {
        auto.dir = auto.wiggle;
        return;
    }
    // Nothing to pick up: fight what is close, as a player clearing the zone would.
    if want == Vec3::ZERO && auto.ignore_t <= 0.0 {
        want = foes
            .iter()
            .filter(|(_, e)| !e.dead)
            .map(|(t, _)| flat(t.translation - at))
            .filter(|d| d.length() < 22.0)
            .min_by(|a, b| a.length().total_cmp(&b.length()))
            .map_or(Vec3::ZERO, |d| d.normalize_or_zero());
    }
    // Local mod: otherwise walk the road to the next uncleared pack (packs are planned in road
    // order), then to the boss, rather than beelining through jungle trees at a far camp.
    if want == Vec3::ZERO {
        let skip = auto.skip;
        let goal = spawner
            .packs
            .iter()
            .enumerate()
            .find(|(i, p)| *i >= skip && !p.cleared)
            .map_or(spawner.boss_pos, |(_, p)| p.pos);
        let d = flat(goal - at);
        if d.length() > 2.0 {
            want = d.normalize_or_zero();
        }
        // No yard of progress in 4 s: that pack sits somewhere the bot cannot path; move on.
        let dist = d.length();
        if dist + 1.0 < auto.best_d {
            auto.best_d = dist;
            auto.pack_stuck_t = 0.0;
        } else {
            auto.pack_stuck_t += time.delta_secs();
            if auto.pack_stuck_t > 4.0 {
                let next = spawner
                    .packs
                    .iter()
                    .enumerate()
                    .find(|(i, p)| *i >= skip && !p.cleared)
                    .map_or(skip, |(i, _)| i + 1);
                auto.skip = next;
                auto.best_d = f32::MAX;
                auto.pack_stuck_t = 0.0;
                info!("survivors auto: stuck, skipping road pack {}", next - 1);
            }
        }
    } else {
        auto.best_d = f32::MAX;
        auto.pack_stuck_t = 0.0;
    }
    if want == Vec3::ZERO {
        let a = time.elapsed_secs() * 0.35;
        want = Vec3::new(a.cos(), 0.0, a.sin()) * 0.5;
        let map = selection.map_def();
        let home = flat(super::hero::arena(map) - at);
        if home.length() > (map.leash * 0.5).min(40.0) {
            want += home.normalize();
        }
    }
    let mut away = Vec3::ZERO;
    for (t, e) in &foes {
        if e.dead {
            continue;
        }
        let d = flat(at - t.translation);
        let len = d.length();
        let reach = 7.0 + e.radius;
        if len < reach && len > 0.01 {
            away += d / len * (reach - len) / reach * 3.0;
        }
    }
    let mut dir = (want + away).normalize_or_zero();
    // Local mod: if collision holds us against a fence or rock, detour 75° around it.
    let dt = time.delta_secs().min(0.1);
    if auto.detour_t > 0.0 {
        auto.detour_t = (auto.detour_t - dt).max(0.0);
        if dir != Vec3::ZERO {
            dir = Quat::from_rotation_y(auto.detour_sign * 75.0_f32.to_radians()) * dir;
        }
    } else if dir != Vec3::ZERO {
        let moved = auto
            .last_pos
            .map_or(1.0, |p| flat(at - p).length());
        if moved < dt * 1.2 {
            auto.stuck_t += dt;
            if auto.stuck_t > 0.45 {
                auto.detour_t = 1.1;
                auto.detour_sign = -auto.detour_sign;
                auto.stuck_t = 0.0;
            }
        } else {
            auto.stuck_t = 0.0;
        }
    }
    auto.last_pos = Some(at);
    auto.dir = dir;
}

#[allow(clippy::too_many_arguments)]
pub(super) fn drive(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut auto: ResMut<Auto>,
    phase: Res<State<Phase>>,
    mut next: ResMut<NextState<Phase>>,
    mut selection: ResMut<Selection>,
    mut run: ResMut<Run>,
    mut offer: ResMut<Offer>,
    mut rng: ResMut<Rng>,
    loading: Res<crate::loading_screen::LoadingScreen>,
    layouts: Res<super::layout::ZoneLayouts>,
    world: benilla_world::world_point::WorldPoint,
    collision: benilla_world::collision::WorldCollision,
    mut heroes: Query<(&mut Transform, &mut Hero)>,
    enemies: Query<&Enemy>,
    // Local mod (VISION 13.6): what the screenshot tour opens and calls.
    mut tour_res: (
        ResMut<super::help::HelpState>,
        ResMut<super::collection::CollectionState>,
        ResMut<super::forge::ForgeState>,
        ResMut<super::town::MerchantStock>,
        ResMut<super::enemies::Spawner>,
    ),
) {
    let dt = time.delta_secs();
    auto.wait += dt;
    auto.frames += 1;
    match phase.get() {
        Phase::Menu => {
            if selection.map != auto.map {
                selection.map = auto.map;
                selection.version += 1;
                auto.wait = 0.0;
            } else if selection.class != Some(auto.class) {
                selection.class = Some(auto.class);
                selection.looks.clear();
                selection.look = None;
                selection.version += 1;
                auto.wait = 0.0;
            } else if heroes.is_empty() || loading.covering() {
                auto.wait = 0.0;
            } else if auto.wait > 2.0 && auto.wait < 3.0 {
                auto.capture_once(&mut commands, "menu".into());
            } else if auto.wait > 3.0 && hud::start_run(&mut run, &mut selection) {
                // Local mod: `WOW_SURVIVORS_TIER=<n>` starts the road at that tier (map modifiers).
                if let Some(t) = std::env::var("WOW_SURVIVORS_TIER")
                    .ok()
                    .and_then(|v| v.parse::<u32>().ok())
                {
                    run.tier = t.max(1);
                }
                info!(
                    "survivors auto: run begins as {} at {}",
                    run.class.name,
                    selection.map_def().name
                );
                if auto.all {
                    for key in run.class.pool {
                        if !run.abilities.iter().any(|o| o.def.key == *key) {
                            run.abilities.push(super::Owned {
                                def: data::ability(key),
                                level: 1,
                                cd: 0.5,
                            });
                        }
                    }
                }
                if auto.late {
                    for o in &mut run.abilities {
                        o.level = data::MAX_ABILITY_LEVEL;
                    }
                    run.elapsed = data::VICTORY_SECS * 2.0 / 3.0;
                    run.bosses = 3;
                    run.rings = 4;
                }
                next.set(Phase::Playing);
                auto.wait = 0.0;
            }
        }
        Phase::LevelUp => {
            // After the deal-in, so the shot shows the cards settled.
            if auto.wait > 1.2 && (run.level <= 3 || run.level == 10) {
                auto.capture_once(&mut commands, format!("levelup-{}", run.level));
            }
            if auto.wait > 1.6 {
                let n = offer.len().max(1);
                let i = (rng.range(0.0, n as f32) as usize).min(n - 1);
                hud::pick(i, &mut run, &mut offer, &mut rng, &mut next);
                auto.wait = 0.0;
            }
        }
        Phase::GameOver => {
            if auto.wait > 1.5 {
                auto.capture_once(&mut commands, "over".into());
            }
            if auto.wait > 6.0 {
                next.set(Phase::Menu);
                auto.wait = 0.0;
            }
        }
        // Local mod: verify Northshire Town, Arcanist Lyra Gem Shop, 3D Paperdoll Inventory,
        // 180-Node Passive Skill Tree, and 68-Pack Elwynn Highway combat.
        Phase::Playing => {
            if matches!(run.area, AreaMode::Town) {
                // Local mod (VISION 13.6): a tour card stays up 0.6 s past its picture, then closes.
                if auto.tour {
                    let (help, coll, ..) = &mut tour_res;
                    for (open, name) in [(&mut help.0, "help"), (&mut coll.0, "collection")] {
                        if *open && auto.seen.iter().any(|s| s == name) {
                            if auto.wait > 0.6 {
                                *open = false;
                                auto.wait = 0.0;
                            }
                            return;
                        }
                    }
                }
                let tour_step = if auto.tour && auto.saw("loot") {
                    next_tour_step(&auto.seen, &TOUR_TOWN)
                } else {
                    None
                };
                if auto.wait > 2.2 && !auto.seen.iter().any(|s| s == "town") {
                    auto.capture_once(&mut commands, "town".into());
                } else if auto.wait > 3.5 && !auto.seen.iter().any(|s| s == "gems") {
                    next.set(Phase::GemVendor);
                    auto.wait = 0.0;
                } else if auto.wait > 1.8 && !auto.seen.iter().any(|s| s == "inventory") {
                    // Equip plate helm + claymore + socket Multistrike Support on starter skill before opening Inventory.
                    let plate_helm = super::items::roll_gear_for_level(
                        &mut rng,
                        5,
                        super::items::Slot::Head,
                        2,
                        super::cards::Rarity::Rare,
                    );
                    let greatsword = super::items::roll_gear_for_level(
                        &mut rng,
                        5,
                        super::items::Slot::Weapon,
                        2,
                        super::cards::Rarity::Epic,
                    );
                    let _ = run.take(plate_helm);
                    let _ = run.take(greatsword);
                    let _ = run.take(super::items::Item::support(super::gems::SupportKind::Multistrike));
                    run.inv.supports[0][0] = Some(super::gems::SupportKind::Multistrike);
                    run.gold += 200;
                    run.version += 1;
                    next.set(Phase::Character);
                    auto.wait = 0.0;
                } else if auto.wait > 1.8 && !auto.seen.iter().any(|s| s == "tree") {
                    run.points += 8;
                    for _ in 0..6 {
                        if let Some(i) = (1..super::tree::NODES.len()).find(|&i| run.can_take(i)) {
                            let _ = run.take_node(i);
                        }
                    }
                    next.set(Phase::SkillTree);
                    auto.wait = 0.0;
                } else if auto.seen.iter().any(|s| s == "tree")
                    && !auto.seen.iter().any(|s| s == "loot")
                {
                    // Local mod: drop a unique and an Epic just outside pickup range, then shoot
                    // the screen, so the loot labels can be checked.
                    if !auto.loot_dropped {
                        if let Ok((tf, _)) = heroes.single() {
                            let at = tf.translation;
                            let uniq = super::items::roll_unique(&mut rng, 5);
                            let epic = super::items::roll_gear_for_level(
                                &mut rng,
                                5,
                                super::items::Slot::Ring,
                                0,
                                super::cards::Rarity::Epic,
                            );
                            let g = run.guid();
                            super::items::spawn_ground(&mut commands, g, at + Vec3::new(7.0, 0.0, 3.0), uniq);
                            let g = run.guid();
                            super::items::spawn_ground(&mut commands, g, at + Vec3::new(7.0, 0.0, -3.5), epic);
                            auto.loot_dropped = true;
                            auto.wait = 0.0;
                        }
                    } else if auto.wait > 1.5 {
                        auto.capture_once(&mut commands, "loot".into());
                    }
                } else if let Some(step) = tour_step {
                    let (help, coll, forge, merchant, _) = &mut tour_res;
                    match step {
                        "help" | "collection" => {
                            let open = if step == "help" { &mut help.0 } else { &mut coll.0 };
                            if !*open {
                                if auto.wait > 1.0 {
                                    *open = true;
                                    auto.wait = 0.0;
                                }
                            } else if auto.wait > 1.2 {
                                info!("survivors auto: tour {step}");
                                auto.capture_once(&mut commands, step.into());
                                auto.wait = 0.0;
                            }
                        }
                        _ if auto.wait > 1.0 => {
                            info!("survivors auto: tour {step}");
                            match step {
                                "merchant" => {
                                    merchant.ensure_stocked(&mut rng, &run);
                                    next.set(Phase::Merchant);
                                }
                                "stash" => next.set(Phase::Stash),
                                "forge" => {
                                    // A Rare on the anvil, so the crafts and the bench show.
                                    let pick = |run: &Run| {
                                        run.inv.bag.iter().position(|s| {
                                            s.as_ref().is_some_and(|it| {
                                                matches!(it.kind, super::items::ItemKind::Gear(_))
                                                    && it.rarity != super::cards::Rarity::Legendary
                                            })
                                        })
                                    };
                                    if pick(&*run).is_none() {
                                        let ring = super::items::roll_gear_for_level(
                                            &mut rng,
                                            5,
                                            super::items::Slot::Ring,
                                            0,
                                            super::cards::Rarity::Rare,
                                        );
                                        if let Some(slot) = run.inv.bag.iter_mut().find(|s| s.is_none()) {
                                            *slot = Some(ring);
                                        }
                                        run.version += 1;
                                    }
                                    forge.selected = pick(&*run);
                                    next.set(Phase::Forge);
                                }
                                "device" => next.set(Phase::Waypoint),
                                "townmap" => next.set(Phase::WorldMap),
                                // The pause screen with its Options card (VISION 13.12).
                                "pause" => next.set(Phase::Paused),
                                _ => next.set(Phase::Admin),
                            }
                            auto.wait = 0.0;
                        }
                        _ => {}
                    }
                } else if auto.wait > 1.8
                    && tour_step.is_none()
                    && auto.seen.iter().any(|s| s == "town")
                    && auto.seen.iter().any(|s| s == "gems")
                    && auto.seen.iter().any(|s| s == "inventory")
                    && auto.seen.iter().any(|s| s == "tree")
                    && auto.seen.iter().any(|s| s == "loot")
                {
                    if let Ok((mut tf, mut hm)) = heroes.single_mut() {
                        let stage = selection.stage.min(data::MAPS.len() - 1);
                        super::town::enter_road(
                            &mut run,
                            stage,
                            &layouts,
                            &mut tf,
                            &mut hm,
                            &world,
                            &collision,
                        );
                    }
                    auto.wait = 0.0;
                }
                return;
            }
            if run.points > 0 {
                let open: Vec<usize> = (1..super::tree::NODES.len())
                    .filter(|&i| run.can_take(i))
                    .collect();
                if !open.is_empty() {
                    let i = open[rng.index(open.len())];
                    run.take_node(i);
                }
            }
            if run.elapsed > 7.5 && !auto.seen.iter().any(|s| s == "road") {
                auto.capture_once(&mut commands, "road".into());
            }
            if auto.tour {
                let spawner = &mut *tour_res.4;
                tour_road(&mut auto, &mut commands, &mut run, &enemies, spawner, &mut next, dt);
            }
        }
        Phase::GemVendor => {
            if auto.wait > 1.5 {
                auto.capture_once(&mut commands, "gems".into());
            }
            if auto.wait > 2.2 {
                next.set(Phase::Playing);
                auto.wait = 0.0;
            }
        }
        Phase::Merchant => {
            if auto.wait > 1.2 {
                auto.capture_once(&mut commands, "merchant".into());
            }
            if auto.wait > 2.0 {
                next.set(Phase::Playing);
                auto.wait = 0.0;
            }
        }
        Phase::Stash => {
            if auto.wait > 1.2 {
                auto.capture_once(&mut commands, "stash".into());
            }
            if auto.wait > 2.0 {
                next.set(Phase::Playing);
                auto.wait = 0.0;
            }
        }
        Phase::Paused => {
            if auto.wait > 1.2 {
                auto.capture_once(&mut commands, "pause".into());
            }
            if auto.wait > 2.0 {
                next.set(Phase::Playing);
                auto.wait = 0.0;
            }
        }
        Phase::Admin => {
            if auto.wait > 1.2 {
                auto.capture_once(&mut commands, "admin".into());
            }
            if auto.wait > 2.0 {
                next.set(Phase::Playing);
                auto.wait = 0.0;
            }
        }
        Phase::Character => {
            // Allow DressUpPreview booth ~2s to bake the live 3D dressed paperdoll before screenshot.
            if auto.wait > 2.2 {
                auto.capture_once(&mut commands, "inventory".into());
            }
            if auto.wait > 3.0 {
                next.set(Phase::Playing);
                auto.wait = 0.0;
            }
        }
        Phase::SkillTree => {
            if auto.wait > 1.5 {
                auto.capture_once(&mut commands, "tree".into());
            }
            if auto.wait > 2.2 {
                next.set(Phase::Playing);
                auto.wait = 0.0;
            }
        }
        // Local mod (VISION 13.6): the tour's forge, Map Device and zone map.
        Phase::Forge | Phase::Waypoint => {
            let name = if *phase.get() == Phase::Forge { "forge" } else { "device" };
            if auto.wait > 1.5 {
                auto.capture_once(&mut commands, name.into());
            }
            if auto.wait > 2.2 {
                next.set(Phase::Playing);
                auto.wait = 0.0;
            }
        }
        Phase::WorldMap => {
            // The map stitches its tiles on opening: give it a moment.
            let name = if matches!(run.area, AreaMode::Town) { "townmap" } else { "roadmap" };
            if auto.wait > 2.5 {
                auto.capture_once(&mut commands, name.into());
            }
            if auto.wait > 3.2 {
                next.set(Phase::Playing);
                auto.wait = 0.0;
                auto.tour_t = 0.0;
            }
        }
    }

    auto.log_t -= dt;
    if auto.log_t <= 0.0 && *phase.get() != Phase::Menu {
        auto.log_t = 10.0;
        let fps = auto.frames as f32 / 10.0;
        auto.frames = 0;
        let alive = enemies.iter().filter(|e| !e.dead).count();
        let build: Vec<String> = run
            .abilities
            .iter()
            .map(|o| format!("{}:{}", o.def.key, o.level))
            .chain(run.passives.iter().map(|(p, l)| format!("{}:{}", p.key, l)))
            .collect();
        info!(
            "survivors auto: {:?} t={:.0}s fps={fps:.0} alive={alive} level={} hp={:.0} kills={} damage={:.0} build=[{}]",
            phase.get(),
            run.elapsed,
            run.level,
            run.hp,
            run.kills,
            run.damage_done,
            build.join(" ")
        );
    }

    if let Some(dir) = auto.shots.clone() {
        auto.shot_t -= dt;
        if auto.shot_t <= 0.0 {
            auto.shot_t = 6.0;
            auto.shot_n += 1;
            let path = dir.join(format!("shot-{:03}.png", auto.shot_n));
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(path));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tour_visits_every_screen_once_in_order() {
        let base = ["menu", "town", "gems", "inventory", "tree", "loot", "road"];
        let mut seen: Vec<String> = base.iter().map(|s| s.to_string()).collect();
        let mut order = Vec::new();
        while let Some(s) = next_tour_step(&seen, &TOUR_TOWN) {
            order.push(s);
            seen.push(s.to_string());
        }
        assert_eq!(order, TOUR_TOWN);
        let names: std::collections::HashSet<&str> =
            base.iter().chain(TOUR_TOWN.iter()).chain(TOUR_ROAD.iter()).copied().collect();
        assert_eq!(names.len(), base.len() + TOUR_TOWN.len() + TOUR_ROAD.len(), "one picture per name");
    }
}
