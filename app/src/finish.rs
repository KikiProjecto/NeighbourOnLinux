//! Shared surface response and the final, weather-aware lighting adjustment.
//! Geometry belongs to SculptPlugin; this pass only prepares tangents/materials.
use crate::{
    LaunchOptions,
    atmosphere::{AtmosphereSet, SkyLight, WorldClock, sample_sky},
    game::{Art, GameCamera, GameSet, Outcome, Session},
    player::Player,
    props::{InteractiveProp, PropKind},
    weather::{WeatherShelter, WeatherState},
    world::{Aabb, CollisionWorld, FLOOR_Y, Paint, STOREY},
};
use bevy::{
    asset::{AssetEventSystems, AssetId},
    camera::{Exposure, primitives::Aabb as MeshBounds, visibility::VisibilitySystems},
    core_pipeline::prepass::{DepthPrepass, NormalPrepass},
    ecs::system::SystemParam,
    light::{DirectionalLightShadowMap, PointLightShadowMap, ShadowFilteringMethod},
    mesh::PrimitiveTopology,
    pbr::{ContactShadows, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    prelude::*,
    render::{RenderApp, renderer::RenderDevice},
    transform::TransformSystems,
};
use std::collections::HashSet;

pub struct FinishPlugin;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FinishSet {
    Prepare,
    Lighting,
    Surfaces,
}

impl Plugin for FinishPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OcclusionSupport>()
            .init_resource::<Wetness>()
            .configure_sets(Startup, FinishSet::Prepare.after(GameSet::Setup))
            .configure_sets(
                Update,
                FinishSet::Lighting
                    .after(AtmosphereSet::Lighting)
                    .before(GameSet::Presentation),
            )
            .configure_sets(
                PostUpdate,
                FinishSet::Surfaces
                    .after(crate::sculpt::SculptSet::Apply)
                    .after(TransformSystems::Propagate)
                    .after(VisibilitySystems::CalculateBounds),
            )
            .add_systems(
                Startup,
                (configure_cameras, prepare_lighting, prepare_palette).in_set(FinishSet::Prepare),
            )
            .add_systems(
                Update,
                (finish_lighting, light_practicals, update_wetness).in_set(FinishSet::Lighting),
            )
            .add_systems(
                PostUpdate,
                // Flush these edits with Added in the same frame. A Modified
                // event deferred until the next frame would ask Bevy to extract
                // already released RENDER_WORLD-only vertex data a second time.
                prepare_tangents
                    .after(crate::sculpt::SculptSet::Apply)
                    .before(AssetEventSystems),
            )
            .add_systems(
                PostUpdate,
                (classify_exposed_surfaces, apply_wetness)
                    .chain()
                    .in_set(FinishSet::Surfaces),
            );
    }

    fn finish(&self, app: &mut App) {
        // PbrPlugin already installs SSAO and contact-shadow rendering. Match
        // its actual device-limit guard instead of adding a duplicate plugin.
        let supported = app
            .get_sub_app(RenderApp)
            .and_then(|render| render.world().get_resource::<RenderDevice>())
            .is_some_and(|device| device.limits().max_storage_textures_per_shader_stage >= 5);
        app.insert_resource(OcclusionSupport(supported));
    }
}

#[derive(Resource, Default)]
struct OcclusionSupport(bool);

fn configure_cameras(
    mut commands: Commands,
    options: Res<LaunchOptions>,
    support: Res<OcclusionSupport>,
    cameras: Query<Entity, With<GameCamera>>,
) {
    if options.low_graphics {
        return;
    }
    for camera in &cameras {
        commands.entity(camera).insert((
            Msaa::Off,
            DepthPrepass,
            NormalPrepass,
            ShadowFilteringMethod::Gaussian,
            ContactShadows {
                linear_steps: 8,
                thickness: 0.075,
                length: 0.16,
            },
        ));
        if support.0 {
            commands.entity(camera).insert(ScreenSpaceAmbientOcclusion {
                quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Medium,
                radius: 0.32,
                constant_object_thickness: 0.09,
            });
        }
    }
}

#[derive(Component)]
struct Practical {
    owner: Entity,
    lumens: f32,
    amount: f32,
    shadow_capable: bool,
}

fn prepare_lighting(
    mut commands: Commands,
    options: Res<LaunchOptions>,
    props: Query<(Entity, &InteractiveProp)>,
    mut suns: Query<&mut DirectionalLight, With<SkyLight>>,
) {
    commands.insert_resource(DirectionalLightShadowMap {
        size: if options.low_graphics { 1024 } else { 2048 },
    });
    commands.insert_resource(PointLightShadowMap { size: 1024 });
    for mut sun in &mut suns {
        sun.contact_shadows_enabled = !options.low_graphics;
        sun.shadow_normal_bias = 0.6;
        sun.shadow_depth_bias = 0.018;
    }
    // These supplement the authored, switchable bulbs. The key practical keeps
    // its shadows whenever it contributes visible light; the bounce stays fill-only.
    for (anchor, lumens, range, bounce, bounce_lumens, label) in [
        (
            Vec3::new(3.4, FLOOR_Y + STOREY + 2.95, -7.4),
            3400.,
            6.2,
            Vec3::new(-0.4, -1.35, 0.5),
            230.,
            "Bathroom warm practical",
        ),
        (
            Vec3::new(28.4, 2.88, -10.9),
            4600.,
            10.,
            Vec3::new(-1.3, -1., 4.2),
            480.,
            "Garage workbench practical",
        ),
    ] {
        let Some((owner, prop)) = props.iter().find(|(_, prop)| {
            prop.kind == PropKind::Lamp && prop.position.distance_squared(anchor) < 0.04
        }) else {
            continue;
        };
        let amount = u8::from(prop.active) as f32;
        let shadow_capable = !options.low_graphics;
        let shadows_enabled = shadow_capable && amount > 0.01;
        let key = commands
            .spawn((
                Name::new(label),
                PointLight {
                    color: Color::srgb(1., 0.79, 0.56),
                    intensity: lumens * amount,
                    range,
                    radius: 0.24,
                    shadow_maps_enabled: shadows_enabled,
                    contact_shadows_enabled: shadows_enabled,
                    shadow_depth_bias: 0.04,
                    shadow_normal_bias: 0.45,
                    ..default()
                },
                Practical {
                    owner,
                    lumens,
                    amount,
                    shadow_capable,
                },
                Transform::from_xyz(0., -0.3, 0.),
            ))
            .id();
        let fill = commands
            .spawn((
                Name::new("Restrained practical bounce"),
                PointLight {
                    color: Color::srgb(1., 0.86, 0.69),
                    intensity: bounce_lumens * amount,
                    range: range * 0.55,
                    radius: 0.6,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Practical {
                    owner,
                    lumens: bounce_lumens,
                    amount,
                    shadow_capable: false,
                },
                Transform::from_translation(bounce),
            ))
            .id();
        commands.entity(owner).add_children(&[key, fill]);
    }
}

fn light_practicals(
    time: Res<Time>,
    session: Res<Session>,
    props: Query<&InteractiveProp>,
    mut lights: Query<(&mut PointLight, &mut Practical)>,
) {
    if session.paused || session.in_scene || session.outcome != Outcome::Exploring {
        return;
    }
    let blend = 1. - (-12. * time.delta_secs().min(0.1)).exp();
    for (mut light, mut practical) in &mut lights {
        let target = props
            .get(practical.owner)
            .map_or(0., |prop| u8::from(prop.active) as f32);
        let amount = practical.amount + (target - practical.amount) * blend;
        // Wake the shadow cubemap before a fade-in. Keep it through fade-out
        // until output falls below one lumen, preserving shadows at visible
        // intensity. Fill-only bounce lights never cast.
        if practical.shadow_capable {
            let shadows_enabled = target > 0.01 || practical.lumens * amount > 1.;
            if light.shadow_maps_enabled != shadows_enabled {
                light.shadow_maps_enabled = shadows_enabled;
            }
            if light.contact_shadows_enabled != shadows_enabled {
                light.contact_shadows_enabled = shadows_enabled;
            }
        }
        if practical.amount != amount {
            practical.amount = amount;
        }
        let intensity = practical.lumens * practical.amount;
        if light.intensity != intensity {
            light.intensity = intensity;
        }
    }
}

fn exposure_target(daylight: f32, cloud: f32, interior: f32, underground: f32) -> f32 {
    let outside = 9.35 + daylight * 0.35 - cloud * 0.18;
    let inside = 8.45 + daylight * 0.2 - cloud * 0.08;
    let above_ground = outside + (inside - outside) * interior;
    above_ground + (8. - above_ground) * underground
}

#[derive(SystemParam)]
struct FinishLightingState<'w> {
    time: Res<'w, Time>,
    clock: Res<'w, WorldClock>,
    weather: Res<'w, WeatherState>,
    shelter: Res<'w, WeatherShelter>,
    collision: Res<'w, CollisionWorld>,
    ambient: ResMut<'w, GlobalAmbientLight>,
}

fn finish_lighting(
    state: FinishLightingState,
    players: Query<&Player>,
    mut suns: Query<&mut DirectionalLight, With<SkyLight>>,
    mut cameras: Query<&mut Exposure, With<GameCamera>>,
    mut adaptation: Local<Option<f32>>,
) {
    let FinishLightingState {
        time,
        clock,
        weather,
        shelter,
        collision,
        mut ambient,
    } = state;
    let Ok(player) = players.single() else { return };
    let sheltered = u8::from(shelter.is_sheltered(player.eye(), &collision.solids)) as f32;
    let interior = adaptation.get_or_insert(sheltered);
    *interior += (sheltered - *interior) * (1. - (-4. * time.delta_secs().min(0.1)).exp());
    let underground = (-player.pos.y / 2.8).clamp(0., 1.);
    let daylight = ((sample_sky(clock.hour).lux - 1400.) / 14_000.).clamp(0., 1.);
    let ev = exposure_target(
        daylight,
        weather.cloud_cover.clamp(0., 1.),
        *interior,
        underground,
    );
    for mut exposure in &mut cameras {
        if exposure.ev100 != ev {
            exposure.ev100 = ev;
        }
    }
    // Atmosphere wrote fresh values earlier this frame, so neither adjustment
    // compounds. Lift indirect fill slightly while retaining the time/weather
    // color and the basement's separate exposure and ambient floor.
    ambient.brightness *= 1. + (0.22 + *interior * 0.04) * (1. - underground);
    for mut sun in &mut suns {
        sun.illuminance *= 0.92 + underground * 0.08;
    }
}

fn add_tangents(mesh: &mut Mesh) -> bool {
    if mesh.primitive_topology() != PrimitiveTopology::TriangleList
        || mesh
            .try_contains_attribute(Mesh::ATTRIBUTE_TANGENT)
            .unwrap_or(true)
        || !mesh
            .try_contains_attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap_or(false)
        || !mesh
            .try_contains_attribute(Mesh::ATTRIBUTE_NORMAL)
            .unwrap_or(false)
        || !mesh
            .try_contains_attribute(Mesh::ATTRIBUTE_UV_0)
            .unwrap_or(false)
    {
        return false;
    }
    mesh.generate_tangents().is_ok()
}

#[derive(Default)]
struct PreparedTangents {
    initialized: bool,
    meshes: HashSet<AssetId<Mesh>>,
}

fn prepare_tangents(
    mut meshes: ResMut<Assets<Mesh>>,
    mut events: MessageReader<AssetEvent<Mesh>>,
    mut prepared: Local<PreparedTangents>,
) {
    if !prepared.initialized {
        // Sculpt's first Apply has finished, including its fixed mesh cache.
        for (id, mesh) in meshes.iter_mut() {
            add_tangents(mesh);
            prepared.meshes.insert(id);
        }
        prepared.initialized = true;
    }
    for event in events.read() {
        // Ignore our own Modified events. An asset with existing tangents is
        // never regenerated, and unsupported meshes get only one attempt.
        if let AssetEvent::Added { id } = event
            && prepared.meshes.insert(*id)
            && meshes.get(*id).is_some_and(|mesh| {
                mesh.try_contains_attribute(Mesh::ATTRIBUTE_TANGENT)
                    .is_ok_and(|present| !present)
            })
            && let Some(mut mesh) = meshes.get_mut(*id)
        {
            add_tangents(&mut mesh);
        }
    }
}

struct WetPaint {
    dry: Handle<StandardMaterial>,
    damp: Handle<StandardMaterial>,
    wet: Handle<StandardMaterial>,
}

#[derive(Resource)]
struct WetPalette([Option<WetPaint>; Paint::ALL.len()]);

#[derive(Resource, Default)]
struct Wetness {
    amount: f32,
    level: u8,
    initialized: bool,
}

#[derive(Component)]
struct ExposedSurface(usize);

fn wet_material(dry: &StandardMaterial, paint: Paint, wet: bool) -> StandardMaterial {
    let mut material = dry.clone();
    let porous = matches!(paint, Paint::Grass | Paint::Leaf | Paint::Trunk);
    let darken = if porous {
        if wet { 0.94 } else { 0.98 }
    } else if wet {
        0.91
    } else {
        0.97
    };
    let color = dry.base_color.to_srgba();
    material.base_color = Color::srgba(
        color.red * darken,
        color.green * darken,
        color.blue * darken,
        color.alpha,
    );
    material.perceptual_roughness *= if porous {
        0.83
    } else if wet {
        0.52
    } else {
        0.78
    };
    material.clearcoat = if porous {
        0.08
    } else if wet {
        0.32
    } else {
        0.16
    };
    material.clearcoat_perceptual_roughness = if wet { 0.22 } else { 0.32 };
    material
}

fn prepare_palette(
    mut commands: Commands,
    art: Res<Art>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let palette = std::array::from_fn(|index| {
        let paint = Paint::ALL[index];
        if matches!(
            paint,
            Paint::Glass
                | Paint::Glow
                | Paint::Skin
                | Paint::Hair
                | Paint::Vest
                | Paint::Pants
                | Paint::Wallpaper
        ) {
            return None;
        }
        let dry = art.material(paint);
        let material = materials.get(&dry)?.clone();
        let damp = materials.add(wet_material(&material, paint, false));
        let wet = materials.add(wet_material(&material, paint, true));
        Some(WetPaint { dry, damp, wet })
    });
    commands.insert_resource(WetPalette(palette));
}

fn exposed_surface(
    transform: &GlobalTransform,
    bounds: Option<&MeshBounds>,
    shelter: &WeatherShelter,
    solids: &[Aabb],
) -> bool {
    let center = bounds.map_or(Vec3::ZERO, |bounds| Vec3::from(bounds.center));
    let half = bounds.map_or(Vec3::splat(0.5), |bounds| Vec3::from(bounds.half_extents));
    // Require all probes to see sky. In particular, the neighborhood's single
    // large ground mesh must not wet the floors inside its covered buildings.
    // A small upward margin clears the surface's own collision and roof slope.
    [(0., 0.), (-0.8, -0.8), (-0.8, 0.8), (0.8, -0.8), (0.8, 0.8)]
        .into_iter()
        .all(|(x, z)| {
            let top = transform.transform_point(center + half * Vec3::new(x, 1., z));
            let point = top + Vec3::Y * 0.25;
            !shelter.is_sheltered(point, solids)
        })
}

type SurfaceData<'a> = (
    Entity,
    &'a MeshMaterial3d<StandardMaterial>,
    &'a GlobalTransform,
    Option<&'a MeshBounds>,
);
type SurfaceFilter = (With<Mesh3d>, Without<ChildOf>);

fn classify_exposed_surfaces(
    mut commands: Commands,
    palette: Res<WetPalette>,
    shelter: Res<WeatherShelter>,
    collision: Res<CollisionWorld>,
    surfaces: Query<SurfaceData, SurfaceFilter>,
    mut prepared: Local<bool>,
) {
    if *prepared {
        return;
    }
    // These root meshes are authored static world pieces. Character/equipment,
    // interactive fixture parts and moving pickups are children and stay dry.
    for (entity, material, transform, bounds) in &surfaces {
        let Some(index) = palette
            .0
            .iter()
            .position(|paint| paint.as_ref().is_some_and(|paint| paint.dry == material.0))
        else {
            continue;
        };
        if exposed_surface(transform, bounds, &shelter, &collision.solids) {
            commands.entity(entity).insert(ExposedSurface(index));
        }
    }
    *prepared = true;
}

fn update_wetness(
    time: Res<Time>,
    weather: Res<WeatherState>,
    session: Res<Session>,
    mut wetness: ResMut<Wetness>,
) {
    if !wetness.initialized {
        wetness.amount = weather.rain.clamp(0., 1.);
        wetness.initialized = true;
    } else if !session.paused && !session.in_scene && session.outcome == Outcome::Exploring {
        let target = weather.rain.clamp(0., 1.);
        let rate = if target > wetness.amount { 0.75 } else { 0.04 };
        let step = time.delta_secs().min(0.1) * rate;
        wetness.amount += (target - wetness.amount).clamp(-step, step);
    }
    // Three shared states with hysteresis prevent tiny weather changes from
    // swapping thousands of handles. No material/image assets are made here.
    let level = match wetness.level {
        0 if wetness.amount > 0.24 => 1,
        1 if wetness.amount < 0.16 => 0,
        1 if wetness.amount > 0.68 => 2,
        2 if wetness.amount < 0.56 => 1,
        level => level,
    };
    if wetness.level != level {
        wetness.level = level;
    }
}

fn apply_wetness(
    palette: Res<WetPalette>,
    wetness: Res<Wetness>,
    mut surfaces: Query<(&ExposedSurface, &mut MeshMaterial3d<StandardMaterial>)>,
    mut last_level: Local<Option<u8>>,
) {
    if *last_level == Some(wetness.level) {
        return;
    }
    for (surface, mut material) in &mut surfaces {
        let Some(paint) = &palette.0[surface.0] else {
            continue;
        };
        let handle = match wetness.level {
            0 => &paint.dry,
            1 => &paint.damp,
            _ => &paint.wet,
        };
        if material.0 != *handle {
            material.0 = handle.clone();
        }
    }
    *last_level = Some(wetness.level);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_preset_has_compatible_occlusion_and_low_keeps_its_antialiasing() {
        for low in [false, true] {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(LaunchOptions {
                    low_graphics: low,
                    ..default()
                })
                .insert_resource(OcclusionSupport(true))
                .add_systems(Update, configure_cameras);
            let camera = app
                .world_mut()
                .spawn((GameCamera, Camera3d::default(), Msaa::Sample4))
                .id();
            app.update();
            let world = app.world();
            assert_eq!(
                world.get::<Msaa>(camera),
                Some(if low { &Msaa::Sample4 } else { &Msaa::Off })
            );
            assert_eq!(world.get::<DepthPrepass>(camera).is_some(), !low);
            assert_eq!(world.get::<NormalPrepass>(camera).is_some(), !low);
            assert_eq!(world.get::<ContactShadows>(camera).is_some(), !low);
            assert_eq!(
                world.get::<ScreenSpaceAmbientOcclusion>(camera).is_some(),
                !low
            );
        }
    }

    #[test]
    fn shelter_keeps_interior_and_mixed_ground_meshes_dry() {
        let shelter = WeatherShelter::default();
        let roof = Aabb::from_center(Vec3::new(0., 3., 0.), Vec3::new(6., 0.25, 6.));
        let interior = GlobalTransform::from(Transform::from_scale(Vec3::new(2., 0.2, 2.)));
        let exterior = GlobalTransform::from(Transform::from_xyz(10., 0., 0.));
        let mixed_ground = GlobalTransform::from(Transform::from_scale(Vec3::new(80., 0.2, 80.)));
        assert!(!exposed_surface(&interior, None, &shelter, &[roof]));
        assert!(!exposed_surface(&mixed_ground, None, &shelter, &[roof]));
        assert!(exposed_surface(&exterior, None, &shelter, &[roof]));
    }

    #[test]
    fn wet_variants_reuse_maps_and_leave_shared_dry_paint_unchanged() {
        let mut images = Assets::<Image>::default();
        let dry = crate::materials::surface(Paint::Blue, &mut images);
        let image_count = images.len();
        for wet in [false, true] {
            let variant = wet_material(&dry, Paint::Blue, wet);
            assert_eq!(variant.base_color_texture, dry.base_color_texture);
            assert_eq!(variant.normal_map_texture, dry.normal_map_texture);
            assert_eq!(
                variant.metallic_roughness_texture,
                dry.metallic_roughness_texture
            );
            assert!(variant.perceptual_roughness < dry.perceptual_roughness);
        }
        assert_eq!(dry.base_color, Paint::Blue.color());
        assert_eq!(images.len(), image_count);
        for daylight in [0., 1.] {
            for cloud in [0., 1.] {
                let interior = exposure_target(daylight, cloud, 1., 0.);
                let exterior = exposure_target(daylight, cloud, 0., 0.);
                assert!(exterior - interior >= 0.8 - 0.001);
                assert_eq!(exposure_target(daylight, cloud, 1., 1.), 8.);
            }
        }
    }

    #[test]
    fn tangent_preparation_is_once_and_preserves_existing_mesh_data() {
        let mut mesh = Mesh::from(Cuboid::default());
        mesh.remove_attribute(Mesh::ATTRIBUTE_TANGENT);
        assert!(add_tangents(&mut mesh));
        let tangents = mesh.attribute(Mesh::ATTRIBUTE_TANGENT).unwrap().clone();
        assert!(!add_tangents(&mut mesh));
        assert_eq!(mesh.attribute(Mesh::ATTRIBUTE_TANGENT).unwrap(), &tangents);
        // Late Added notifications must be harmless after Bevy releases the
        // CPU vertices of a render-only sculpture mesh.
        let _gpu_data = mesh.take_gpu_data().unwrap();
        assert!(!add_tangents(&mut mesh));
    }

    #[test]
    fn delayed_added_events_do_not_modify_an_already_extracted_mesh() {
        use bevy::{asset::AssetPlugin, ecs::message::MessageCursor};

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .add_systems(PostUpdate, prepare_tangents.before(AssetEventSystems));
        let mut mesh = Mesh::from(Cuboid::default());
        mesh.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
        mesh.remove_attribute(Mesh::ATTRIBUTE_TANGENT);
        let handle = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh);
        app.update();
        app.update();
        let mut reader = MessageCursor::<AssetEvent<Mesh>>::default();
        reader
            .read(app.world().resource::<Messages<AssetEvent<Mesh>>>())
            .for_each(drop);
        // Match the renderer releasing CPU data without another asset edit.
        app.world_mut()
            .resource_mut::<Assets<Mesh>>()
            .get_mut_untracked(&handle)
            .unwrap()
            .take_gpu_data()
            .unwrap();
        app.world_mut()
            .write_message(AssetEvent::<Mesh>::Added { id: handle.id() });
        app.update();
        app.update();
        assert!(
            !reader
                .read(app.world().resource::<Messages<AssetEvent<Mesh>>>())
                .any(|event| matches!(event, AssetEvent::Modified { id } if *id == handle.id())),
            "revisiting a render-only mesh would invalidate its extracted GPU asset"
        );
    }
}
