//! Local mod: the Collection (VISION.md §11.4). Every unique the hero picks up is logged once, with
//! where it was found, in `survivors-collection.txt` beside the class saves, shared by every class.
//! Each map's three signature uniques (`items::BOSS_UNIQUES`) form a set; a finished set adds 1%
//! magic find to every character. `U` shows the card (it does not pause, like the controls card).

use bevy::prelude::*;

use super::hud::{self, HudFont};
use super::{Phase, Run};

/// Uniques found: `(name, where)`, in the order found.
#[derive(Resource, Default)]
pub(super) struct Collection {
    pub found: Vec<(String, String)>,
    loaded: bool,
    /// Bumped on every change so the card rebuilds.
    pub version: u32,
}

impl Collection {
    pub(super) fn has(&self, name: &str) -> bool {
        self.found.iter().any(|(n, _)| n == name)
    }

    /// Log a find; returns whether it was new.
    pub(super) fn record(&mut self, name: &str, place: &str) -> bool {
        if self.has(name) {
            return false;
        }
        self.found.push((name.to_string(), place.to_string()));
        self.version += 1;
        true
    }

    /// Maps whose three signature uniques have all been found.
    pub(super) fn sets_done(&self) -> usize {
        super::items::BOSS_UNIQUES
            .iter()
            .filter(|set| set.iter().all(|n| self.has(n)))
            .count()
    }

    /// The account-wide magic find the finished sets give.
    pub(super) fn magic_find(&self) -> f32 {
        0.01 * self.sets_done() as f32
    }

    pub(super) fn encode(&self) -> String {
        let mut out = String::from("# Local mod: uniques found, shared by every class\n");
        for (n, w) in &self.found {
            out.push_str(&format!("found\t{n}\t{w}\n"));
        }
        out
    }

    pub(super) fn decode(text: &str) -> Self {
        let mut c = Self::default();
        for line in text.lines() {
            let mut f = line.split('\t');
            if f.next() == Some("found") {
                if let Some(n) = f.next().filter(|n| !n.is_empty()) {
                    c.record(n, f.next().unwrap_or(""));
                }
            }
        }
        c
    }
}

/// Today's date as "2026-12-02" (UTC), stamped on each find.
pub(super) fn today() -> String {
    let secs = web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days since 1970-01-01 to a (year, month, day) date (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

fn path() -> Option<std::path::PathBuf> {
    crate::local_state::home().map(|h| h.join("survivors-collection.txt"))
}

fn load() -> Collection {
    let mut c = path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| Collection::decode(&t))
        .unwrap_or_default();
    c.loaded = true;
    c
}

/// Write the log (called on every new find; it is a few lines).
pub(super) fn save(c: &Collection) {
    // Never write before the file was read: that would erase the other classes' finds.
    if !c.loaded {
        return;
    }
    if let Some(p) = path() {
        if let Err(e) = std::fs::write(&p, c.encode()) {
            warn!("survivors: could not write {}: {e}", p.display());
        }
    }
}

#[derive(Component)]
pub(super) struct CollectionCard;

#[derive(Resource, Default)]
pub(super) struct CollectionState(pub bool);

/// Loads the log once, keeps `Run::collection_mf` in step, toggles and rebuilds the card on `U`.
#[allow(clippy::too_many_arguments)]
pub(super) fn collection_card(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    phase: Res<State<Phase>>,
    font: Option<Res<HudFont>>,
    mut state: ResMut<CollectionState>,
    mut coll: ResMut<Collection>,
    mut run: ResMut<Run>,
    card: Query<Entity, With<CollectionCard>>,
    mut built: Local<Option<(u32, usize, String)>>,
) {
    if !coll.loaded {
        let version = coll.version;
        *coll = load();
        coll.version = version + 1;
    }
    let mf = coll.magic_find();
    if (run.collection_mf - mf).abs() > 1e-6 {
        run.collection_mf = mf;
    }
    if *phase.get() == Phase::Playing && keys.just_pressed(KeyCode::KeyU) {
        state.0 = !state.0;
    }
    let show = state.0 && *phase.get() == Phase::Playing;
    if !show {
        for e in &card {
            commands.entity(e).despawn();
        }
        *built = None;
        return;
    }
    let stamp = (
        coll.version,
        run.recent.len(),
        run.recent.first().map(|r| r.0.clone()).unwrap_or_default(),
    );
    if built.as_ref() == Some(&stamp) && !card.is_empty() {
        return;
    }
    let Some(font) = font else { return };
    for e in &card {
        commands.entity(e).despawn();
    }
    *built = Some(stamp);
    let f = &font.0;
    let gold = Color::srgb(1.0, 0.62, 0.2);
    let dim = Color::srgb(0.45, 0.43, 0.40);
    let all = super::items::unique_names();
    let found_n = all.iter().filter(|n| coll.has(n)).count();
    commands
        .spawn((
            CollectionCard,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(14.0),
                top: Val::Px(120.0),
                width: Val::Px(420.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(5.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.03, 0.05, 0.82)),
            BorderColor::all(Color::srgb(0.55, 0.45, 0.25)),
            GlobalZIndex(7),
        ))
        .with_children(|c| {
            c.spawn(hud::text_bundle(
                f,
                format!(
                    "Collection  —  {found_n}/{} uniques, {}/{} sets (+{:.0}% magic find)",
                    all.len(),
                    coll.sets_done(),
                    super::items::BOSS_UNIQUES.len(),
                    mf * 100.0
                ),
                14.0,
                gold,
            ));
            c.spawn(hud::text_bundle(
                f,
                "Each map boss guards three; finding all three adds 1% magic find to every class. U closes.",
                10.5,
                dim,
            ));
            for (k, set) in super::items::BOSS_UNIQUES.iter().enumerate() {
                let map = super::waypoint::ATLAS_PATH.get(k).copied().unwrap_or("?");
                let done = set.iter().filter(|n| coll.has(n)).count();
                c.spawn((
                    Node {
                        margin: UiRect::top(Val::Px(5.0)),
                        ..default()
                    },
                    hud::text_bundle(
                        f,
                        format!("{map} boss  ({done}/3)"),
                        12.0,
                        if done == 3 { Color::srgb(0.3, 1.0, 0.45) } else { Color::srgb(0.70, 0.66, 0.58) },
                    ),
                ));
                for n in set {
                    let line = match coll.found.iter().find(|(f, _)| f == n) {
                        Some((_, w)) => (format!("  {n}  ({w})"), gold),
                        None => ("  ???".to_string(), dim),
                    };
                    c.spawn(hud::text_bundle(f, line.0, 11.5, line.1));
                }
            }
            let others: Vec<&&str> =
                all.iter().filter(|n| !super::items::BOSS_UNIQUES.iter().flatten().any(|b| b == *n)).collect();
            let seen: Vec<String> = others.iter().filter(|n| coll.has(n)).map(|n| n.to_string()).collect();
            c.spawn((
                Node {
                    margin: UiRect::top(Val::Px(6.0)),
                    ..default()
                },
                hud::text_bundle(
                    f,
                    format!("Uniques from anywhere  ({}/{})", seen.len(), others.len()),
                    12.0,
                    Color::srgb(0.70, 0.66, 0.58),
                ),
            ));
            c.spawn(hud::text_bundle(
                f,
                if seen.is_empty() { "  none yet".to_string() } else { format!("  {}", seen.join(", ")) },
                11.5,
                if seen.is_empty() { dim } else { gold },
            ));
            // Local mod (VISION 12.1): tier-set pieces found, per set.
            let sets = &super::sets::SETS;
            let pieces = |d: &super::sets::SetDef| d.pieces.iter().filter(|p| coll.has(p)).count();
            let total: usize = sets.iter().map(pieces).sum();
            c.spawn((
                Node {
                    margin: UiRect::top(Val::Px(6.0)),
                    ..default()
                },
                hud::text_bundle(
                    f,
                    format!("Tier sets  ({total}/{} pieces)", sets.len() * 4),
                    12.0,
                    Color::srgb(0.70, 0.66, 0.58),
                ),
            ));
            let started: Vec<String> = sets
                .iter()
                .filter(|d| pieces(d) > 0)
                .map(|d| format!("{} {}/4", d.name, pieces(d)))
                .collect();
            c.spawn(hud::text_bundle(
                f,
                if started.is_empty() { "  none yet".to_string() } else { format!("  {}", started.join(", ")) },
                11.5,
                if started.is_empty() { dim } else { Color::srgb(0.12, 1.0, 0.0) },
            ));
            // Local mod (VISION 11.3): this session's notable pickups, newest first.
            if !run.recent.is_empty() {
                c.spawn((
                    Node {
                        margin: UiRect::top(Val::Px(6.0)),
                        ..default()
                    },
                    hud::text_bundle(f, "Recent finds", 12.0, Color::srgb(0.70, 0.66, 0.58)),
                ));
                for (n, w, col) in &run.recent {
                    c.spawn(hud::text_bundle(f, format!("  {n}  ({w})"), 11.5, *col));
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_log_round_trips_and_counts_sets() {
        let mut c = Collection::default();
        assert!(c.record("Thunderfury", "Westfall T2"));
        assert!(!c.record("Thunderfury", "Duskwood T3"), "a unique is logged once");
        for n in super::super::items::BOSS_UNIQUES[0] {
            c.record(n, "Elwynn Forest T1");
        }
        assert_eq!(c.sets_done(), 1);
        assert!((c.magic_find() - 0.01).abs() < 1e-6);
        let back = Collection::decode(&c.encode());
        assert_eq!(back.found, c.found);
        assert_eq!(back.sets_done(), 1);
    }

    #[test]
    fn dates_convert_from_unix_days() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        assert_eq!(civil_from_days(20_789), (2026, 12, 2));
        assert_eq!(today().len(), 10);
    }

    #[test]
    fn every_signature_unique_is_a_real_unique() {
        let all = super::super::items::unique_names();
        for set in super::super::items::BOSS_UNIQUES {
            for n in set {
                assert!(all.contains(&n), "{n} is not in UNIQUES");
            }
        }
    }
}
