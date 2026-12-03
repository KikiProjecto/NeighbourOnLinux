//! Original, bounded geometry finish for the shared procedural art.
//!
//! Prepare runs after the authored setup. Apply runs once after the first
//! PostUpdate propagation, including camera-hand and equipment children spawned
//! that frame. Only Mesh3d handles change; gameplay geometry and presentation
//! state retain their owners. FinishPlugin supplies tangents before extraction.
use crate::{
    game::{Art, GameSet},
    world::{Paint, Shape},
};
use bevy::{
    asset::{AssetId, RenderAssetUsages},
    camera::visibility::VisibilitySystems,
    mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
    prelude::*,
    transform::TransformSystems,
};
use std::f32::consts::TAU;

// A Cartesian product of four bevel widths bounds the entire box cache at 64,
// regardless of the number of entities, their dimensions, or their names.
// Widths are fractions of the full unit box, never fractions of its half-size.
const BEVEL_WIDTHS: [f32; 4] = [0.004, 0.015, 0.045, 0.12];
const BOX_COUNT: usize = BEVEL_WIDTHS.len().pow(3);
const FOLIAGE_COUNT: usize = 3;
const MESH_COUNT: usize = BOX_COUNT + 3 + FOLIAGE_COUNT;
const ROUND_SEGMENTS: u32 = 32;

pub struct SculptPlugin;

/// Prepare belongs to Startup; Apply belongs to the first PostUpdate.
/// A pass that reads generated vertices must run before render extraction.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SculptSet {
    Prepare,
    Apply,
}

impl Plugin for SculptPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Startup,
            prepare.after(GameSet::Setup).in_set(SculptSet::Prepare),
        )
        .add_systems(
            PostUpdate,
            apply
                .after(TransformSystems::Propagate)
                .before(VisibilitySystems::CalculateBounds)
                .in_set(SculptSet::Apply)
                .run_if(run_once),
        );
    }
}

#[derive(Resource)]
struct SculptCache {
    source: [AssetId<Mesh>; 4],
    leaf: AssetId<StandardMaterial>,
    boxes: [Handle<Mesh>; BOX_COUNT],
    sphere: Handle<Mesh>,
    cylinder: Handle<Mesh>,
    cone: Handle<Mesh>,
    foliage: [Handle<Mesh>; FOLIAGE_COUNT],
}

impl SculptCache {
    fn new(art: &Art, meshes: &mut Assets<Mesh>) -> Self {
        let source = [Shape::Box, Shape::Sphere, Shape::Cylinder, Shape::Cone]
            .map(|shape| art.mesh(shape).id());
        let boxes = std::array::from_fn(|index| meshes.add(rounded_box(box_widths(index))));
        let sphere = meshes.add(render_only(Sphere::new(1.).mesh().uv(24, 16)));
        let cylinder = meshes.add(render_only(
            Cylinder::new(1., 1.)
                .mesh()
                .resolution(ROUND_SEGMENTS)
                .build(),
        ));
        let cone = meshes.add(smooth_cone());
        let foliage = std::array::from_fn(|index| meshes.add(foliage_mesh(index)));
        Self {
            source,
            leaf: art.material(Paint::Leaf).id(),
            boxes,
            sphere,
            cylinder,
            cone,
            foliage,
        }
    }
}

fn prepare(mut commands: Commands, art: Res<Art>, mut meshes: ResMut<Assets<Mesh>>) {
    let before = meshes.len();
    commands.insert_resource(SculptCache::new(&art, &mut meshes));
    debug_assert_eq!(meshes.len() - before, MESH_COUNT);
}

type SculptPiece<'a> = (
    &'a mut Mesh3d,
    &'a GlobalTransform,
    Option<&'a Name>,
    Option<&'a MeshMaterial3d<StandardMaterial>>,
);

fn apply(cache: Res<SculptCache>, mut pieces: Query<SculptPiece>) {
    for (mut mesh, global, name, material) in &mut pieces {
        let source = mesh.0.id();
        let replacement = if source == cache.source[0] {
            // Column lengths include parent scale and remain useful under
            // reflected transforms and shear, unlike a lossy SRT decomposition.
            let axes = global.affine().matrix3;
            let size = Vec3::new(
                axes.x_axis.length(),
                axes.y_axis.length(),
                axes.z_axis.length(),
            );
            box_index(size, name.map(Name::as_str)).map(|index| &cache.boxes[index])
        } else if source == cache.source[1] {
            Some(
                if material.is_some_and(|paint| paint.0.id() == cache.leaf) {
                    &cache.foliage[foliage_index(global.translation())]
                } else {
                    &cache.sphere
                },
            )
        } else if source == cache.source[2] {
            Some(&cache.cylinder)
        } else if source == cache.source[3] {
            Some(&cache.cone)
        } else {
            None
        };
        if let Some(replacement) = replacement {
            mesh.0 = replacement.clone();
        }
    }
}

fn box_widths(index: usize) -> Vec3 {
    let count = BEVEL_WIDTHS.len();
    Vec3::new(
        BEVEL_WIDTHS[index / (count * count)],
        BEVEL_WIDTHS[(index / count) % count],
        BEVEL_WIDTHS[index % count],
    )
}

fn box_index(size: Vec3, name: Option<&str>) -> Option<usize> {
    if !size.is_finite() || size.min_element() <= 0.000_001 {
        return None;
    }
    let shortest = size.min_element();
    let longest = size.max_element();
    // Structural junctions and broad sheets retain the exact planar source.
    // Small cuff seams, lighter plates and anonymous fingers are still eligible.
    if longest >= 0.75
        && (shortest / longest < 0.06
            || name.is_some_and(|name| {
                name.split(|c: char| !c.is_alphanumeric()).any(|word| {
                    [
                        "floor",
                        "wall",
                        "ceiling",
                        "slab",
                        "ground",
                        "road",
                        "roof",
                        "stair",
                        "stairs",
                        "tread",
                        "landing",
                        "walkway",
                        "ramp",
                        "foundation",
                    ]
                    .iter()
                    .any(|structural| word.eq_ignore_ascii_case(structural))
                })
            }))
    {
        return None;
    }
    // A bevel may consume at most 12% of the narrowest dimension or 3 cm.
    // Round downward in each axis so quantization cannot enlarge that budget.
    let world_width = (shortest * 0.12).min(0.03);
    let fractions = world_width / size;
    let mut index = 0;
    for fraction in fractions.to_array() {
        let level = BEVEL_WIDTHS.iter().rposition(|width| *width <= fraction)?;
        index = index * BEVEL_WIDTHS.len() + level;
    }
    Some(index)
}

fn render_only(mut mesh: Mesh) -> Mesh {
    // FinishPlugin must add tangents in the first PostUpdate, after Apply.
    // Bevy 0.20.1 retains metadata but releases these vertices after extraction.
    mesh.asset_usage = RenderAssetUsages::RENDER_WORLD;
    mesh
}

fn mesh_from(
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
) -> Mesh {
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}

fn rounded_box(width: Vec3) -> Mesh {
    let inner = Vec3::splat(0.5) - width;
    // Match the source Cuboid's face orientation and UV handedness. The central
    // quad of every face stays planar and at its original +/-0.5 support plane.
    let faces = [
        (Vec3::Z, Vec3::X, Vec3::Y, false),
        (Vec3::NEG_Z, Vec3::X, Vec3::NEG_Y, true),
        (Vec3::X, Vec3::Y, Vec3::Z, false),
        (Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z, true),
        (Vec3::Y, Vec3::NEG_X, Vec3::Z, true),
        (Vec3::NEG_Y, Vec3::NEG_X, Vec3::NEG_Z, false),
    ];
    let mut positions = Vec::with_capacity(216);
    let mut normals = Vec::with_capacity(216);
    let mut uvs = Vec::with_capacity(216);
    let mut indices = Vec::with_capacity(900);
    let samples = |radius: f32| {
        [
            -0.5,
            -0.5 + radius * 0.5,
            -0.5 + radius,
            0.5 - radius,
            0.5 - radius * 0.5,
            0.5,
        ]
    };
    for (face, u_axis, v_axis, flip_u) in faces {
        let start = positions.len() as u32;
        let u_samples = samples(u_axis.abs().dot(width));
        let v_samples = samples(v_axis.abs().dot(width));
        for v in v_samples {
            for u in u_samples {
                let point = face * 0.5 + u_axis * u + v_axis * v;
                let anchor = point.clamp(-inner, inner);
                let direction = ((point - anchor) / width).normalize();
                positions.push((anchor + width * direction).to_array());
                // Gradient of the ellipsoid, not its radius vector. This is
                // essential when a thin axis uses a different normalized bevel.
                normals.push((direction / width).normalize().to_array());
                uvs.push([if flip_u { 0.5 - u } else { u + 0.5 }, v + 0.5]);
            }
        }
        for row in 0..5 {
            for column in 0..5 {
                let a = start + row * 6 + column;
                indices.extend_from_slice(&[a, a + 1, a + 7, a, a + 7, a + 6]);
            }
        }
    }
    mesh_from(positions, normals, uvs, indices)
}

fn smooth_cone() -> Mesh {
    // Duplicate the apex per sector so it has a finite unit normal. Keep the
    // original radius 1, centered height 1, hard base, and polar texture layout.
    let mut positions = Vec::with_capacity(ROUND_SEGMENTS as usize * 6);
    let mut normals = Vec::with_capacity(ROUND_SEGMENTS as usize * 6);
    let mut uvs = Vec::with_capacity(ROUND_SEGMENTS as usize * 6);
    let mut indices = Vec::with_capacity(ROUND_SEGMENTS as usize * 6);
    for sector in 0..ROUND_SEGMENTS {
        let a = TAU * sector as f32 / ROUND_SEGMENTS as f32;
        let b = TAU * (sector + 1) as f32 / ROUND_SEGMENTS as f32;
        let rim_a = Vec3::new(a.cos(), -0.5, a.sin());
        let rim_b = Vec3::new(b.cos(), -0.5, b.sin());
        let normal_a = Vec3::new(a.cos(), 1., a.sin()).normalize();
        let normal_b = Vec3::new(b.cos(), 1., b.sin()).normalize();
        let start = positions.len() as u32;
        positions.extend_from_slice(&[
            [0., 0.5, 0.],
            rim_b.to_array(),
            rim_a.to_array(),
            [0., -0.5, 0.],
            rim_a.to_array(),
            rim_b.to_array(),
        ]);
        normals.extend_from_slice(&[
            (normal_a + normal_b).normalize().to_array(),
            normal_b.to_array(),
            normal_a.to_array(),
            Vec3::NEG_Y.to_array(),
            Vec3::NEG_Y.to_array(),
            Vec3::NEG_Y.to_array(),
        ]);
        uvs.extend_from_slice(&[
            [0.5, 0.5],
            [0.5 + b.cos() * 0.5, 0.5 + b.sin() * 0.5],
            [0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5],
            [0.5, 0.5],
            [0.5 + a.cos() * 0.5, 0.5 - a.sin() * 0.5],
            [0.5 + b.cos() * 0.5, 0.5 - b.sin() * 0.5],
        ]);
        indices.extend(start..start + 6);
    }
    mesh_from(positions, normals, uvs, indices)
}

fn foliage_index(position: Vec3) -> usize {
    let cell = (position * 4.).floor();
    let seed = (cell.x as i32 as u32).wrapping_mul(73_856_093)
        ^ (cell.y as i32 as u32).wrapping_mul(19_349_663)
        ^ (cell.z as i32 as u32).wrapping_mul(83_492_791);
    seed as usize % FOLIAGE_COUNT
}

fn foliage_surface(direction: Vec3, variant: usize) -> Vec3 {
    let phase = variant as f32 * 1.73;
    // Broad original lobes and smaller scallops; no random assets or frame noise.
    // Pin all six axial supports while staying inside the source sphere.
    let support = 1. - direction.abs().max_element().powi(8);
    let lobes = (direction.x * 5.7 + direction.z * 3.1 + phase).sin()
        * (direction.y * 4.3 - direction.z * 2.7 - phase * 0.7).cos();
    let scallops =
        (direction.x * 9.1 - direction.y * 5.3 + phase).cos() * (direction.z * 7.1 + phase).sin();
    let inset = (0.065 + 0.045 * lobes + 0.02 * scallops) * support;
    direction * (1. - inset)
}

fn foliage_mesh(variant: usize) -> Mesh {
    let mut mesh = Sphere::new(1.).mesh().uv(24, 12);
    let Some(VertexAttributeValues::Float32x3(directions)) =
        mesh.remove_attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        unreachable!("fresh Bevy UV spheres have Float32x3 positions");
    };
    let mut positions = Vec::with_capacity(directions.len());
    let mut normals = Vec::with_capacity(directions.len());
    for point in directions {
        let direction = Vec3::from_array(point).normalize();
        let reference = if direction.y.abs() < 0.9 {
            Vec3::Y
        } else {
            Vec3::X
        };
        let u = reference.cross(direction).normalize() * 0.001;
        let v = direction.cross(u);
        let du = foliage_surface((direction + u).normalize(), variant)
            - foliage_surface((direction - u).normalize(), variant);
        let dv = foliage_surface((direction + v).normalize(), variant)
            - foliage_surface((direction - v).normalize(), variant);
        positions.push(foliage_surface(direction, variant).to_array());
        normals.push(du.cross(dv).normalize().to_array());
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    render_only(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verify_mesh(mesh: &Mesh, extent: Vec3) {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("positions missing");
        };
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("normals missing");
        };
        let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
        else {
            panic!("UVs missing");
        };
        assert_eq!(positions.len(), normals.len());
        assert_eq!(positions.len(), uvs.len());
        assert!(positions.len() <= 450, "per-mesh geometry budget");
        assert_eq!(mesh.asset_usage, RenderAssetUsages::RENDER_WORLD);
        // Tangent generation has one owner: FinishPlugin, before extraction.
        assert!(!mesh.contains_attribute(Mesh::ATTRIBUTE_TANGENT));
        let mut min = Vec3::splat(f32::INFINITY);
        let mut max = Vec3::splat(f32::NEG_INFINITY);
        for ((point, normal), uv) in positions.iter().zip(normals).zip(uvs) {
            let point = Vec3::from_array(*point);
            let normal = Vec3::from_array(*normal);
            assert!(point.is_finite() && normal.is_finite());
            assert!((normal.length_squared() - 1.).abs() < 0.0001);
            assert!(point.abs().cmple(extent + Vec3::splat(0.00001)).all());
            assert!(uv.iter().all(|value| value.is_finite()));
            min = min.min(point);
            max = max.max(point);
        }
        assert!((min + extent).abs().max_element() < 0.00001);
        assert!((max - extent).abs().max_element() < 0.00001);
        let indices: Vec<_> = mesh.indices().unwrap().iter().collect();
        for triangle in indices.as_chunks::<3>().0 {
            let [a, b, c] = [triangle[0], triangle[1], triangle[2]]
                .map(|index| Vec3::from_array(positions[index]));
            let outward = (b - a).cross(c - a);
            let normal: Vec3 = triangle
                .iter()
                .map(|index| Vec3::from_array(normals[*index]))
                .sum();
            assert!(outward.length_squared() > 1e-18);
            assert!(
                outward.dot(normal) > 0.,
                "triangle winding agrees with normals"
            );
            let [uv_a, uv_b, uv_c] =
                [triangle[0], triangle[1], triangle[2]].map(|index| Vec2::from_array(uvs[index]));
            assert!(
                (uv_b - uv_a).perp_dot(uv_c - uv_a).abs() > 1e-12,
                "UV triangles remain suitable for FinishPlugin's tangents"
            );
        }
    }

    #[test]
    fn bounded_cache_has_finite_outward_geometry_and_original_support_bounds() {
        let mut meshes = Assets::<Mesh>::default();
        let cache = SculptCache::new(&Art::test_fixture(), &mut meshes);
        assert_eq!(meshes.len(), MESH_COUNT);
        assert_eq!(MESH_COUNT, 70);
        for handle in &cache.boxes {
            verify_mesh(meshes.get(handle).unwrap(), Vec3::splat(0.5));
        }
        verify_mesh(meshes.get(&cache.sphere).unwrap(), Vec3::ONE);
        for handle in [&cache.cylinder, &cache.cone] {
            verify_mesh(meshes.get(handle).unwrap(), Vec3::new(1., 0.5, 1.));
        }
        for handle in &cache.foliage {
            verify_mesh(meshes.get(handle).unwrap(), Vec3::ONE);
        }
        assert_ne!(
            meshes
                .get(&cache.foliage[0])
                .unwrap()
                .attribute(Mesh::ATTRIBUTE_POSITION),
            meshes
                .get(&cache.foliage[1])
                .unwrap()
                .attribute(Mesh::ATTRIBUTE_POSITION)
        );
    }

    #[test]
    fn bevel_budget_respects_aspect_ratio_and_preserves_structural_planes() {
        for size in [
            Vec3::new(14., 0.24, 8.),
            Vec3::new(0.2, 3.6, 8.),
            Vec3::new(2., 2., 0.015),
        ] {
            assert_eq!(box_index(size, None), None);
        }
        assert_eq!(box_index(Vec3::new(0.3, 3., 0.3), Some("West wall")), None);
        assert_eq!(box_index(Vec3::new(f32::NAN, 1., 1.), None), None);
        assert_eq!(box_index(Vec3::ZERO, None), None);
        for size in [
            Vec3::splat(0.003),
            Vec3::new(0.08, 0.13, 0.037),
            Vec3::new(0.22, 0.08, 0.04),
            Vec3::new(0.3, 2., 0.3),
            Vec3::new(1., 0.6, 0.5),
        ] {
            let index = box_index(size, None).expect("small anonymous rig and prop parts eligible");
            let world_width = box_widths(index) * size;
            let budget = (size.min_element() * 0.12).min(0.03);
            assert!(world_width.cmple(Vec3::splat(budget + 0.000_001)).all());
            assert!(index < BOX_COUNT);
        }
    }

    #[derive(Resource, Clone, Copy)]
    struct LatePiece(Entity, Entity, Transform, Transform);

    fn spawn_late_piece(mut commands: Commands, art: Res<Art>) {
        let parent_transform = Transform::from_xyz(3., 2., -4.)
            .with_rotation(Quat::from_rotation_y(0.4))
            .with_scale(Vec3::new(2., 1., 1.));
        let child_transform =
            Transform::from_xyz(0.3, 0.2, 0.).with_scale(Vec3::new(0.1, 0.13, 0.04));
        let parent = commands.spawn((parent_transform, Visibility::Hidden)).id();
        // No Name: the same path must include anonymous character/equipment art.
        let child = commands
            .spawn((
                Mesh3d(art.mesh(Shape::Box)),
                MeshMaterial3d(art.material(Paint::Skin)),
                child_transform,
                Visibility::Hidden,
                ChildOf(parent),
            ))
            .id();
        commands.insert_resource(LatePiece(parent, child, parent_transform, child_transform));
    }

    #[test]
    fn first_postupdate_includes_late_children_and_only_replaces_their_mesh_once() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .insert_resource(Assets::<Mesh>::default())
            .insert_resource(Art::test_fixture())
            .add_plugins(SculptPlugin)
            .add_systems(
                PostUpdate,
                spawn_late_piece
                    .before(TransformSystems::Propagate)
                    .run_if(run_once),
            );
        app.update();
        let LatePiece(parent, child, parent_transform, child_transform) =
            *app.world().resource::<LatePiece>();
        let global = app.world().get::<GlobalTransform>(child).unwrap();
        let expected = GlobalTransform::from(parent_transform) * child_transform;
        assert_eq!(global, &expected);
        let index = box_index(Vec3::new(0.2, 0.13, 0.04), None).unwrap();
        let replacement = app.world().resource::<SculptCache>().boxes[index].clone();
        assert_eq!(app.world().get::<Mesh3d>(child).unwrap().0, replacement);
        assert_eq!(
            app.world().get::<Transform>(parent),
            Some(&parent_transform)
        );
        assert_eq!(app.world().get::<Transform>(child), Some(&child_transform));
        assert_eq!(
            app.world().get::<Visibility>(child),
            Some(&Visibility::Hidden)
        );
        let material = app
            .world()
            .get::<MeshMaterial3d<StandardMaterial>>(child)
            .unwrap()
            .0
            .clone();
        // A later animation changes aspect ratio, not the cache or chosen mesh.
        app.world_mut().get_mut::<Transform>(parent).unwrap().scale = Vec3::splat(4.);
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Assets<Mesh>>().len(), MESH_COUNT);
        assert_eq!(app.world().get::<Mesh3d>(child).unwrap().0, replacement);
        assert_eq!(
            app.world()
                .get::<MeshMaterial3d<StandardMaterial>>(child)
                .unwrap()
                .0,
            material
        );
        assert_eq!(
            app.world().get::<Visibility>(child),
            Some(&Visibility::Hidden)
        );
    }
}
