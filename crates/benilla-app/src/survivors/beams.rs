//! Local mod: loot beams (VISION.md §13.7). A good drop is seen before it is read: uniques and
//! tier-set pieces stand under a tall orange or green column of light, Epics a purple one, skill
//! books and Rares with a T1 affix a short cyan or white one. A beam rises out of the ground as the
//! item lands, breathes gently, and goes the moment the item starts flying to the hero. The same
//! drops show on the minimap as coloured diamonds (`minimap::compose`), pinned to the rim when out
//! of view, so a good find off-screen is still found.

use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::cards::Rarity;
use super::items::{GroundItem, Item, ItemKind};
use super::RunEntity;

/// What a drop's beam says about it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum BeamKind {
    Unique,
    Set,
    Epic,
    Skill,
    TopTier,
}

impl BeamKind {
    const ALL: [Self; 5] = [Self::Unique, Self::Set, Self::Epic, Self::Skill, Self::TopTier];

    /// The colour in sRGB 0..1: the item's label colour, so beam, label and tooltip agree.
    pub(super) fn rgb(self) -> [f32; 3] {
        match self {
            Self::Unique => [1.0, 0.502, 0.0],
            Self::Set => [0.12, 1.0, 0.0],
            Self::Epic => [0.639, 0.208, 0.933],
            Self::Skill => [0.35, 0.85, 1.0],
            Self::TopTier => [1.0, 0.98, 0.92],
        }
    }

    /// Full height in yards.
    fn height(self) -> f32 {
        match self {
            Self::Unique | Self::Set => 9.0,
            Self::Epic => 6.5,
            Self::Skill | Self::TopTier => 3.5,
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|k| *k == self).unwrap_or(0)
    }
}

/// The beam a drop earns, if any. White, green and plain Rare gear and support gems get none.
pub(super) fn beam_kind(it: &Item) -> Option<BeamKind> {
    match it.kind {
        ItemKind::Gear(_) => match it.rarity {
            Rarity::Legendary if super::sets::set_of(&it.name).is_some() => Some(BeamKind::Set),
            Rarity::Legendary => Some(BeamKind::Unique),
            Rarity::Epic => Some(BeamKind::Epic),
            _ if it.tiers.contains(&1) => Some(BeamKind::TopTier),
            _ => None,
        },
        ItemKind::Skill(_) => Some(BeamKind::Skill),
        ItemKind::Support(_) => None,
    }
}

/// Half the tube's width in yards, its sides, and how long it takes to rise.
const RADIUS: f32 = 0.11;
const SEGMENTS: u32 = 10;
const RISE_SECS: f32 = 0.3;
/// Beams standing at once; a later drop still has its label.
const MAX_BEAMS: usize = 24;
/// Breaths a second, and the beam's opacity at the top of a breath.
const BREATH_HZ: f32 = 0.7;
const PEAK_ALPHA: f32 = 0.75;

/// Share of full height `age` seconds after landing: eased out, 0 to 1 over [`RISE_SECS`].
pub(super) fn rise(age: f32) -> f32 {
    let t = (age / RISE_SECS).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Brightness `t` seconds in: between 0.75 and 1.0.
pub(super) fn breath(t: f32) -> f32 {
    0.875 + 0.125 * (t * TAU * BREATH_HZ).sin()
}

/// An open tube one yard tall: brightest just above its foot, fading to nothing at its top.
fn tube() -> Mesh {
    // (height, opacity) per ring.
    const RINGS: [(f32, f32); 3] = [(0.0, 0.55), (0.12, 1.0), (1.0, 0.0)];
    let mut pos = Vec::new();
    let mut nrm = Vec::new();
    let mut col = Vec::new();
    for (y, a) in RINGS {
        for s in 0..SEGMENTS {
            let (sn, cs) = (s as f32 / SEGMENTS as f32 * TAU).sin_cos();
            pos.push([cs * RADIUS, y, sn * RADIUS]);
            nrm.push([cs, 0.0, sn]);
            col.push([1.0, 1.0, 1.0, a]);
        }
    }
    let mut idx = Vec::new();
    for r in 0..RINGS.len() as u32 - 1 {
        for s in 0..SEGMENTS {
            let a = r * SEGMENTS + s;
            let b = r * SEGMENTS + (s + 1) % SEGMENTS;
            let (c, d) = (a + SEGMENTS, b + SEGMENTS);
            idx.extend_from_slice(&[a, b, c, c, b, d]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

fn material(kind: BeamKind, strength: f32) -> Color {
    let [r, g, b] = kind.rgb();
    Color::srgba(r, g, b, PEAK_ALPHA * strength)
}

/// One standing beam over the ground item `target`.
#[derive(Component)]
pub(super) struct Beam {
    target: Entity,
    pub(super) kind: BeamKind,
    age: f32,
}

/// Marks a ground item already looked at (with or without a beam).
#[derive(Component)]
pub(super) struct Beamed;

/// The shared tube and one material per kind (every beam of a kind breathes together).
pub(super) struct BeamAssets {
    mesh: Handle<Mesh>,
    mats: Vec<Handle<StandardMaterial>>,
    /// The breath step the materials show, to touch them only when it moves.
    step: i32,
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(super) fn loot_beams(
    mut commands: Commands,
    time: Res<Time>,
    mut assets: Local<Option<BeamAssets>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    // A drop in flight gets its beam when it lands (VISION 13.11).
    fresh: Query<
        (Entity, &GroundItem, &Transform),
        (Without<Beamed>, Without<Beam>, Without<super::items::LootArc>),
    >,
    items: Query<(&Transform, &GroundItem), Without<Beam>>,
    mut beams: Query<(Entity, &mut Beam, &mut Transform), Without<GroundItem>>,
    (opts, beamed): (Res<super::options::Options>, Query<Entity, With<Beamed>>),
) {
    // Beams off (VISION 13.12): none stand, and every drop is looked at again once they are on.
    if !opts.beams {
        for (e, _, _) in &beams {
            commands.entity(e).despawn();
        }
        for e in &beamed {
            commands.entity(e).remove::<Beamed>();
        }
        return;
    }
    if fresh.is_empty() && beams.is_empty() {
        return;
    }
    let assets = assets.get_or_insert_with(|| BeamAssets {
        mesh: meshes.add(tube()),
        mats: BeamKind::ALL
            .iter()
            .map(|&k| {
                materials.add(StandardMaterial {
                    base_color: material(k, 1.0),
                    // Unlit and blended, no depth write: light, not a pole; same at night as at noon.
                    unlit: true,
                    alpha_mode: AlphaMode::Blend,
                    cull_mode: None,
                    fog_enabled: false,
                    ..default()
                })
            })
            .collect(),
        step: -1,
    });
    let mut count = beams.iter().count();
    for (e, g, tf) in &fresh {
        if g.pulled() {
            continue;
        }
        commands.entity(e).insert(Beamed);
        let Some(kind) = beam_kind(g.item()) else { continue };
        if count >= MAX_BEAMS {
            continue;
        }
        count += 1;
        commands.spawn((
            Beam {
                target: e,
                kind,
                age: 0.0,
            },
            Mesh3d(assets.mesh.clone()),
            MeshMaterial3d(assets.mats[kind.index()].clone()),
            Transform::from_translation(tf.translation).with_scale(Vec3::new(1.0, 0.01, 1.0)),
            Visibility::default(),
            RunEntity,
        ));
    }
    let dt = time.delta_secs();
    for (e, mut beam, mut btf) in &mut beams {
        match items.get(beam.target) {
            Ok((tf, g)) if !g.pulled() => {
                beam.age += dt;
                btf.translation = tf.translation;
                let h = (rise(beam.age) * beam.kind.height()).max(0.01);
                if (btf.scale.y - h).abs() > 1e-4 {
                    btf.scale = Vec3::new(1.0, h, 1.0);
                }
            }
            _ => commands.entity(e).despawn(),
        }
    }
    // Breathe: rebuild the five materials only when the brightness moves a visible step.
    let step = (breath(time.elapsed_secs()) * 32.0).round() as i32;
    if step != assets.step {
        assets.step = step;
        for (k, h) in BeamKind::ALL.iter().zip(&assets.mats) {
            if let Some(m) = materials.get_mut(h) {
                m.base_color = material(*k, step as f32 / 32.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::survivors::{gems, items, sets, Rng};

    #[test]
    fn only_the_finds_get_a_beam() {
        let mut rng = Rng::default();
        let mut it = items::roll_gear_for_level(&mut rng, 5, items::Slot::Ring, 0, Rarity::Rare);
        it.tiers.retain(|t| *t != 1);
        assert_eq!(beam_kind(&it), None, "a plain Rare stays quiet");
        it.tiers.push(1);
        assert_eq!(beam_kind(&it), Some(BeamKind::TopTier));
        it.rarity = Rarity::Epic;
        assert_eq!(beam_kind(&it), Some(BeamKind::Epic));
        let uniq = items::roll_unique(&mut rng, 5);
        assert_eq!(beam_kind(&uniq), Some(BeamKind::Unique));
        let support = Item::support(gems::SupportKind::Multistrike);
        assert_eq!(beam_kind(&support), None);
        let set = sets::make_piece(0, 0, 10);
        assert_eq!(beam_kind(&set), Some(BeamKind::Set));
    }

    #[test]
    fn a_beam_rises_quickly_and_breathes_gently() {
        assert_eq!(rise(0.0), 0.0);
        assert!(rise(RISE_SECS * 0.5) > 0.8, "eased out: most of the height early");
        assert_eq!(rise(RISE_SECS), 1.0);
        assert_eq!(rise(5.0), 1.0);
        for i in 0..100 {
            let b = breath(i as f32 * 0.05);
            assert!((0.75..=1.0).contains(&b));
        }
        let m = tube();
        assert_eq!(m.count_vertices(), (3 * SEGMENTS) as usize);
    }
}
