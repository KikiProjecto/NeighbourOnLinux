use crate::{
    Inspection, LaunchOptions,
    ai::{AlertState, Neighbor},
    audio::SoundCue,
    items::{Inventory, ItemKind, MysteryDoor, Pickup, PuzzleProgress},
    motion::{MotionHistory, record_movement},
    player::{MAX_PITCH, MoveInput, Player},
    world::*,
};
use bevy::{
    ecs::system::SystemParam,
    input::mouse::AccumulatedMouseMotion,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

pub struct NeighborhoodPlugin;
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameSet {
    Setup,
    InputIsolation,
    Controls,
    Simulation,
    Interact,
    Presentation,
}

/// E handlers reserve the prompt even when merely aiming. Keep every E stage
/// inside Interact so presentation and the separate crowbar input run afterward.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum InteractionSet {
    Begin,
    Core,
    Basement,
    Props,
    Secrets,
}

/// Presentation observes the original edge after the selected E handler
/// consumes it. Refreshed at the beginning of every interaction frame.
#[derive(Resource, Default)]
pub(crate) struct UseInput(pub bool);

struct InteractionPlugin;
impl Plugin for InteractionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UseInput>()
            .add_systems(
                PreUpdate,
                isolate_diagnostic_input
                    .after(bevy::input::InputSystems)
                    .before(GameSet::Controls)
                    .in_set(GameSet::InputIsolation),
            )
            .configure_sets(
                Update,
                (
                    InteractionSet::Begin,
                    InteractionSet::Core,
                    InteractionSet::Basement,
                    InteractionSet::Props,
                    InteractionSet::Secrets,
                )
                    .chain()
                    .in_set(GameSet::Interact),
            )
            .add_systems(
                Update,
                (|mut session: ResMut<Session>,
                  keys: Res<ButtonInput<KeyCode>>,
                  mut use_input: ResMut<UseInput>| {
                    session.prompt.clear();
                    use_input.0 = keys.just_pressed(KeyCode::KeyE)
                        && !session.paused
                        && !session.in_scene
                        && session.outcome == Outcome::Exploring;
                })
                .in_set(InteractionSet::Begin),
            );
    }
}

/// Each interaction plugin can also run alone, without a stale prompt or any
/// dependency on plugin registration order or the rendering/input plugins.
pub(crate) fn install_interactions(app: &mut App) {
    if !app.is_plugin_added::<InteractionPlugin>() {
        app.add_plugins(InteractionPlugin);
    }
}

fn isolate_diagnostic_input(
    options: Option<Res<LaunchOptions>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
) {
    if options.is_some_and(|options| !options.interactive()) {
        // Keep prompt/animation systems running, but discard desktop input
        // before any interaction stage. Profile replay injects its own retry
        // after this set, so authored input remains available to restart.
        keys.reset_all();
    }
}

pub(crate) fn take_use_input(keys: &mut ButtonInput<KeyCode>) -> bool {
    let pressed = keys.just_pressed(KeyCode::KeyE);
    keys.clear_just_pressed(KeyCode::KeyE);
    pressed
}

impl Plugin for NeighborhoodPlugin {
    fn build(&self, app: &mut App) {
        install_interactions(app);
        app.init_resource::<HousePlan>()
            .init_resource::<CollisionWorld>()
            .init_resource::<Session>()
            .init_resource::<Inventory>()
            .init_resource::<PuzzleProgress>()
            .init_resource::<PlayerInput>()
            .init_resource::<NewGameRequested>()
            .init_resource::<RetryRequested>()
            .init_resource::<crate::motion::EyeSmoothing>()
            .add_message::<SoundCue>()
            .add_systems(Startup, setup.in_set(GameSet::Setup))
            .add_systems(
                PreUpdate,
                read_controls
                    .after(bevy::input::InputSystems)
                    .in_set(GameSet::Controls),
            )
            .add_systems(
                FixedUpdate,
                (
                    record_movement,
                    rebuild_collisions,
                    move_pickups,
                    move_player,
                    move_neighbor,
                )
                    .chain()
                    .in_set(GameSet::Simulation),
            )
            .add_systems(
                Update,
                (interact, ladder_controls, restart)
                    .chain()
                    .in_set(InteractionSet::Core),
            )
            .add_systems(
                Update,
                (
                    animate_mechanisms,
                    sync_doors,
                    sync_views,
                    update_placement_preview,
                )
                    .chain()
                    .after(GameSet::Interact)
                    .in_set(GameSet::Presentation),
            );
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    Exploring,
    Caught,
    Escaped,
}
#[derive(Resource)]
pub struct Session {
    pub outcome: Outcome,
    pub paused: bool,
    /// Presentation temporarily owns the camera and freezes simulation.
    pub in_scene: bool,
    pub flashlight: bool,
    pub attempts: u32,
    pub notice: String,
    pub notice_for: f32,
    pub prompt: String,
    pub footstep_in: f32,
    pub last_capture: Option<Vec3>,
}
/// One-shot UI request to reset the current run and start a fresh attempt.
#[derive(Resource, Default)]
pub struct NewGameRequested(pub bool);
#[derive(Resource, Default)]
pub struct RetryRequested(pub bool);
impl Default for Session {
    fn default() -> Self {
        Self {
            outcome: Outcome::Exploring,
            paused: false,
            in_scene: false,
            flashlight: true,
            attempts: 1,
            notice: "Something is behind the basement door. Don't let him hear you.".into(),
            notice_for: 8.,
            prompt: String::new(),
            footstep_in: 0.,
            last_capture: None,
        }
    }
}
impl Session {
    pub fn tell(&mut self, text: impl Into<String>) {
        self.notice = text.into();
        self.notice_for = 4.5;
    }
}
#[derive(Resource, Default)]
struct PlayerInput {
    forward: f32,
    strafe: f32,
    jump: bool,
    run: bool,
    crouch: bool,
}
#[derive(SystemParam)]
struct RunState<'w> {
    options: Res<'w, LaunchOptions>,
    session: ResMut<'w, Session>,
}
#[derive(SystemParam)]
struct RestartControls<'w> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    new_game: Option<ResMut<'w, NewGameRequested>>,
    retry: Option<ResMut<'w, RetryRequested>>,
    clock: Option<ResMut<'w, crate::atmosphere::WorldClock>>,
    glass: Option<ResMut<'w, crate::glass::GlassState>>,
    options: Option<Res<'w, LaunchOptions>>,
}
#[derive(SystemParam)]
struct ViewState<'w> {
    time: Res<'w, Time>,
    fixed_time: Res<'w, Time<Fixed>>,
    screen: Res<'w, crate::ui::AppScreen>,
    eye_smoothing: ResMut<'w, crate::motion::EyeSmoothing>,
}
#[derive(SystemParam)]
struct RawInput<'w> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    motion: Res<'w, AccumulatedMouseMotion>,
}
#[derive(SystemParam)]
struct ProgressState<'w> {
    session: ResMut<'w, Session>,
    inventory: ResMut<'w, Inventory>,
    progress: ResMut<'w, PuzzleProgress>,
}
#[derive(SystemParam)]
struct StealthWorld<'w> {
    plan: Res<'w, HousePlan>,
    collision: Res<'w, CollisionWorld>,
    input: Res<'w, PlayerInput>,
    weather: Option<Res<'w, crate::weather::WeatherState>>,
    weather_shelter: Option<Res<'w, crate::weather::WeatherShelter>>,
}
#[derive(SystemParam)]
struct MovementState<'w> {
    time: Res<'w, Time<Fixed>>,
    inventory: Res<'w, Inventory>,
    equipment: Option<Res<'w, crate::equipment::EquipmentState>>,
    weather: Option<Res<'w, crate::weather::WeatherState>>,
}
#[derive(SystemParam)]
struct PickupWorld<'w> {
    time: Res<'w, Time<Fixed>>,
    session: Res<'w, Session>,
    collision: ResMut<'w, CollisionWorld>,
    glass: Option<ResMut<'w, crate::glass::GlassState>>,
    weather: Option<Res<'w, crate::weather::WeatherState>>,
}

#[derive(Component)]
pub struct GameCamera;
#[derive(Component)]
struct Flashlight;
#[derive(Component)]
struct PlacementPreview;
#[derive(Component)]
struct Windmill {
    speed: f32,
}
#[derive(Component)]
pub(crate) struct Train {
    distance: f32,
    speed: f32,
}
#[derive(Component)]
enum DoorVisual {
    Basement,
    Locked(MysteryDoor),
    Board,
}
#[derive(Component)]
struct DoorMotion {
    rest: Transform,
    amount: f32,
    attempt: u32,
}
#[derive(Component)]
struct SwitchLamp {
    generator: bool,
}

#[derive(Resource)]
pub(crate) struct Art {
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    cylinder: Handle<Mesh>,
    cone: Handle<Mesh>,
    paints: Vec<Handle<StandardMaterial>>,
}
impl Art {
    #[cfg(test)]
    pub(crate) fn test_fixture() -> Self {
        Self {
            cube: default(),
            sphere: default(),
            cylinder: default(),
            cone: default(),
            paints: vec![Handle::default(); Paint::ALL.len()],
        }
    }
    pub(crate) fn material(&self, paint: Paint) -> Handle<StandardMaterial> {
        self.paints[paint as usize].clone()
    }
    pub(crate) fn mesh(&self, shape: Shape) -> Handle<Mesh> {
        match shape {
            Shape::Box => self.cube.clone(),
            Shape::Sphere => self.sphere.clone(),
            Shape::Cylinder => self.cylinder.clone(),
            Shape::Cone => self.cone.clone(),
        }
    }
    pub(crate) fn spawn(&self, commands: &mut Commands, piece: &Piece) -> Entity {
        commands
            .spawn((
                Name::new(piece.name),
                Mesh3d(self.mesh(piece.shape)),
                MeshMaterial3d(self.material(piece.paint)),
                piece.transform,
            ))
            .id()
    }
    fn prop(
        &self,
        commands: &mut Commands,
        name: &'static str,
        p: Vec3,
        size: Vec3,
        paint: Paint,
    ) -> Entity {
        self.spawn(
            commands,
            &Piece {
                name,
                transform: Transform::from_translation(p).with_scale(size),
                paint,
                shape: Shape::Box,
            },
        )
    }
    pub(crate) fn child(
        &self,
        commands: &mut Commands,
        parent: Entity,
        p: Vec3,
        size: Vec3,
        paint: Paint,
        shape: Shape,
    ) -> Entity {
        let id = self.spawn(
            commands,
            &Piece {
                name: "Procedural model part",
                transform: Transform::from_translation(p).with_scale(size),
                paint,
                shape,
            },
        );
        commands.entity(parent).add_child(id);
        id
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    plan: Res<HousePlan>,
    mut collision: ResMut<CollisionWorld>,
    options: Res<LaunchOptions>,
) {
    let art = Art {
        cube: meshes.add(Cuboid::default()),
        sphere: meshes.add(Sphere::new(1.).mesh().uv(12, 8)),
        cylinder: meshes.add(Cylinder::new(1., 1.).mesh().resolution(12)),
        cone: meshes.add(
            Cone {
                radius: 1.,
                height: 1.,
            }
            .mesh()
            .resolution(16),
        ),
        paints: Paint::ALL
            .into_iter()
            .map(|paint| materials.add(crate::materials::surface(paint, &mut images)))
            .collect(),
    };
    for (index, piece) in plan.pieces.iter().enumerate() {
        if !crate::props::spawn_piece(&mut commands, &art, piece, index) {
            let entity = art.spawn(&mut commands, piece);
            crate::effects::decorate(&mut commands, entity, piece, index);
            if index >= plan.underground_start {
                commands
                    .entity(entity)
                    .insert(crate::basement::UndergroundMesh {
                        center: piece.transform.translation,
                        radius: piece.transform.scale.length(),
                    });
            }
        }
    }
    rebuild_static_collisions(&plan, &PuzzleProgress::default(), &mut collision);
    commands.spawn((
        Name::new("Sun and moon key light"),
        crate::atmosphere::SkyLight,
        DirectionalLight {
            color: Color::srgb(0.56, 0.7, 0.95),
            illuminance: 2800.,
            shadow_maps_enabled: !options.low_graphics,
            ..default()
        },
        bevy::light::CascadeShadowConfigBuilder {
            num_cascades: if options.low_graphics { 1 } else { 2 },
            first_cascade_far_bound: if options.low_graphics { 16. } else { 20. },
            maximum_distance: if options.low_graphics { 40. } else { 75. },
            ..default()
        }
        .build(),
        Transform::from_xyz(-32., 44., 24.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // Small pools of amber in otherwise blue rooms. No wall-penetrating shadows are claimed.
    for level in 0..5 {
        let pos = Vec3::new(-5.5, FLOOR_Y + level as f32 * STOREY + 2.8, 2.);
        commands.spawn((
            PointLight {
                color: Color::srgb(1., 0.64, 0.28),
                intensity: 1100.,
                range: 12.,
                radius: 0.2,
                ..default()
            },
            Transform::from_translation(pos),
        ));
        art.prop(
            &mut commands,
            "Ceiling lamp",
            pos,
            Vec3::new(0.65, 0.14, 0.65),
            Paint::Glow,
        );
    }
    for pos in [
        Vec3::new(0., 2.65, 9.5),
        Vec3::new(-8., 2.7, -3.5),
        Vec3::new(14., 3., 14.),
    ] {
        commands.spawn((
            PointLight {
                color: Color::srgb(1., 0.52, 0.19),
                intensity: 650.,
                range: 9.,
                ..default()
            },
            Transform::from_translation(pos),
        ));
    }
    // The tower is above the regular floor lamps; give its control room a small,
    // warm practical light so the machinery remains readable at night.
    let tower_sconce = Vec3::new(4.18, 22.9, -6.);
    commands.spawn((
        Name::new("Tower gallery sconce"),
        PointLight {
            color: Color::srgb(1., 0.58, 0.28),
            intensity: 1500.,
            range: 9.,
            radius: 0.15,
            ..default()
        },
        Transform::from_translation(tower_sconce),
    ));
    art.prop(
        &mut commands,
        "Tower gallery lamp",
        tower_sconce + Vec3::X * 0.08,
        Vec3::new(0.16, 0.3, 0.24),
        Paint::Glow,
    );
    // An unlit moon and a few distant stars make the night sky authored and quiet.
    let moon = materials.add(StandardMaterial {
        base_color: Color::srgb(0.72, 0.79, 0.85),
        unlit: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(art.sphere.clone()),
        MeshMaterial3d(moon.clone()),
        crate::atmosphere::CelestialBody::Moon,
        Transform::from_xyz(-27., 38., -45.).with_scale(Vec3::splat(2.4)),
    ));
    for i in 0..36 {
        let x = ((i * 73) % 151) as f32 - 75.;
        let z = -40. - ((i * 17) % 50) as f32;
        let y = 28. + ((i * 29) % 40) as f32;
        commands.spawn((
            Mesh3d(art.sphere.clone()),
            MeshMaterial3d(moon.clone()),
            crate::atmosphere::CelestialBody::Star,
            Transform::from_xyz(x, y, z).with_scale(Vec3::splat(0.055)),
        ));
    }
    let mut player = Player::new(PLAYER_SPAWN);
    player.yaw = 0.05;
    player.pitch = 0.25;
    if let Some(view) = options.inspect {
        let (eye, target) = inspection_view(view);
        player.pos = eye - Vec3::Y * 1.65;
        let direction = (target - eye).normalize();
        player.yaw = (-direction.x).atan2(-direction.z);
        player.pitch = direction.y.asin();
    }
    let history = MotionHistory::new(player.pos);
    commands.spawn((Name::new("Player controller"), player, history));
    let mut camera = commands.spawn((
        Name::new("First person camera"),
        Camera3d::default(),
        GameCamera,
        bevy::camera::Exposure::default(),
        bevy::camera::ShadowLodOrigin,
        Projection::Perspective(PerspectiveProjection {
            fov: camera_fov(&options),
            ..default()
        }),
        DistanceFog {
            color: Color::srgb(0.035, 0.055, 0.085),
            falloff: FogFalloff::Linear {
                start: 45.,
                end: 210.,
            },
            ..default()
        },
        Msaa::Off,
        bevy::anti_alias::fxaa::Fxaa::default(),
        crate::visuals::color_grade(),
        Transform::from_xyz(0., 2., 28.),
    ));
    if !options.low_graphics {
        camera.insert(bevy::post_process::bloom::Bloom {
            intensity: 0.06,
            ..bevy::post_process::bloom::Bloom::NATURAL
        });
    }
    if options.screenshot.is_some() || options.profile_encounter.is_some() {
        // Keep review screenshots at full size. The low-graphics encounter
        // replay uses its reduced target resolution so it measures the preset.
        let (width, height) = if options.low_graphics && options.screenshot.is_none() {
            (960, 540)
        } else {
            (1280, 720)
        };
        let target = images.add(Image::new_target_texture(
            width,
            height,
            bevy::render::render_resource::TextureFormat::Bgra8UnormSrgb,
            None,
        ));
        camera.insert(bevy::camera::RenderTarget::Image(target.clone().into()));
        commands.insert_resource(crate::capture::CaptureTarget(target));
    }
    commands.spawn((
        Name::new("Player flashlight"),
        Flashlight,
        SpotLight {
            intensity: 48_000.,
            range: 26.,
            color: Color::srgb(1., 0.86, 0.65),
            inner_angle: 0.18,
            outer_angle: 0.38,
            shadow_maps_enabled: !options.low_graphics,
            ..default()
        },
        Transform::default(),
    ));
    crate::character::spawn_neighbor(&mut commands, &art);
    spawn_mechanisms(&mut commands, &art);
    for (kind, pos) in [
        (ItemKind::Crowbar, Vec3::new(-8., 4.85, -6.9)),
        (ItemKind::BlueKey, Vec3::new(-4.85, 1.1, 5.55)),
        (ItemKind::GreenKey, Vec3::new(-8., 8.3, -7.4)),
        (ItemKind::RedKey, Vec3::new(-10.4, 15.4, -8.6)),
        (ItemKind::Umbrella, Vec3::new(-4., 7.75, 3.)),
        (ItemKind::Lighter, Vec3::new(-4.1, 1.14, 5.6)),
        (ItemKind::Box, Vec3::new(2.5, 0.38, 12.)),
        (ItemKind::Box, Vec3::new(-2.5, 0.38, 13.)),
        (ItemKind::Box, Vec3::new(3.7, 3.98, -1.)),
    ] {
        spawn_pickup(&mut commands, &art, kind, pos);
    }
    commands.spawn((
        Name::new("Careful placement footprint"),
        PlacementPreview,
        Mesh3d(art.cube.clone()),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.32, 0.92, 0.65, 0.22),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
    ));
    commands.insert_resource(art);
}
pub(crate) fn spawn_pickup(commands: &mut Commands, art: &Art, kind: ItemKind, pos: Vec3) {
    let root = commands
        .spawn((
            Name::new(kind.label()),
            Transform::from_translation(pos),
            Visibility::Inherited,
            Pickup {
                kind,
                home: pos,
                velocity: Vec3::ZERO,
                held: false,
            },
        ))
        .id();
    match kind {
        ItemKind::Bottle => {
            art.child(
                commands,
                root,
                Vec3::Y * -0.075,
                Vec3::new(0.11, 0.47, 0.11),
                Paint::Glass,
                Shape::Cylinder,
            );
            art.child(
                commands,
                root,
                Vec3::Y * 0.21,
                Vec3::new(0.045, 0.19, 0.045),
                Paint::Glass,
                Shape::Cylinder,
            );
            art.child(
                commands,
                root,
                Vec3::Y * 0.29,
                Vec3::new(0.05, 0.04, 0.05),
                Paint::Metal,
                Shape::Cylinder,
            );
            art.child(
                commands,
                root,
                Vec3::Y * -0.04,
                Vec3::new(0.112, 0.16, 0.112),
                Paint::Cream,
                Shape::Cylinder,
            );
        }
        ItemKind::Ball => {
            art.child(
                commands,
                root,
                Vec3::ZERO,
                Vec3::splat(0.21),
                Paint::Orange,
                Shape::Sphere,
            );
            for rotation in [
                Quat::IDENTITY,
                Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            ] {
                let seam = art.child(
                    commands,
                    root,
                    Vec3::ZERO,
                    Vec3::new(0.212, 0.018, 0.212),
                    Paint::Black,
                    Shape::Cylinder,
                );
                commands.entity(seam).insert(
                    Transform::from_rotation(rotation).with_scale(Vec3::new(0.212, 0.018, 0.212)),
                );
            }
        }
        ItemKind::WateringCan => {
            art.child(
                commands,
                root,
                Vec3::new(-0.07, -0.015, 0.),
                Vec3::new(0.18, 0.36, 0.17),
                Paint::Teal,
                Shape::Cylinder,
            );
            art.child(
                commands,
                root,
                Vec3::new(-0.07, 0.17, 0.),
                Vec3::new(0.13, 0.035, 0.12),
                Paint::DarkWood,
                Shape::Cylinder,
            );
            let spout = art.child(
                commands,
                root,
                Vec3::new(0.18, 0.035, 0.),
                Vec3::new(0.06, 0.28, 0.06),
                Paint::Teal,
                Shape::Cylinder,
            );
            commands.entity(spout).insert(
                Transform::from_xyz(0.18, 0.035, 0.)
                    .with_rotation(Quat::from_rotation_z(-1.05))
                    .with_scale(Vec3::new(0.06, 0.28, 0.06)),
            );
            art.child(
                commands,
                root,
                Vec3::new(-0.29, 0.005, 0.),
                Vec3::new(0.045, 0.3, 0.045),
                Paint::Metal,
                Shape::Box,
            );
            for y in [-0.13, 0.14] {
                art.child(
                    commands,
                    root,
                    Vec3::new(-0.22, y, 0.),
                    Vec3::new(0.17, 0.04, 0.05),
                    Paint::Metal,
                    Shape::Box,
                );
            }
        }
        ItemKind::Lighter => {
            art.child(
                commands,
                root,
                Vec3::Y * -0.02,
                Vec3::new(0.11, 0.14, 0.055),
                Paint::Red,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::Y * 0.065,
                Vec3::new(0.11, 0.05, 0.055),
                Paint::Metal,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::new(0.025, 0.085, 0.),
                Vec3::new(0.025, 0.025, 0.028),
                Paint::Black,
                Shape::Cylinder,
            );
        }
        ItemKind::Box => {
            art.child(
                commands,
                root,
                Vec3::ZERO,
                Vec3::splat(0.64),
                Paint::Wood,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::Y * 0.325,
                Vec3::new(0.17, 0.012, 0.64),
                Paint::Cream,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::Z * 0.325,
                Vec3::new(0.17, 0.64, 0.012),
                Paint::Cream,
                Shape::Box,
            );
        }
        ItemKind::Crowbar => {
            art.child(
                commands,
                root,
                Vec3::ZERO,
                Vec3::new(0.075, 0.075, 0.85),
                Paint::Red,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::new(0.09, 0., -0.4),
                Vec3::new(0.25, 0.08, 0.08),
                Paint::Metal,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::new(0.2, 0.03, -0.4),
                Vec3::new(0.06, 0.11, 0.08),
                Paint::Metal,
                Shape::Box,
            );
        }
        ItemKind::Umbrella => {
            art.child(
                commands,
                root,
                Vec3::ZERO,
                Vec3::new(0.04, 0.8, 0.04),
                Paint::Metal,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::Y * 0.13,
                Vec3::new(0.15, 0.34, 0.15),
                Paint::Yellow,
                Shape::Sphere,
            );
            art.child(
                commands,
                root,
                Vec3::new(0.07, -0.4, 0.),
                Vec3::new(0.18, 0.06, 0.07),
                Paint::DarkWood,
                Shape::Box,
            );
        }
        ItemKind::BlueKey | ItemKind::GreenKey | ItemKind::RedKey => {
            let paint = match kind {
                ItemKind::BlueKey => Paint::PaleBlue,
                ItemKind::GreenKey => Paint::Leaf,
                _ => Paint::Red,
            };
            art.child(
                commands,
                root,
                Vec3::ZERO,
                Vec3::new(0.065, 0.07, 0.42),
                paint,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::new(0., 0., -0.27),
                Vec3::new(0.14, 0.035, 0.14),
                paint,
                Shape::Cylinder,
            );
            art.child(
                commands,
                root,
                Vec3::new(0., 0.04, -0.27),
                Vec3::new(0.065, 0.006, 0.065),
                Paint::DarkWood,
                Shape::Cylinder,
            );
            for z in [0.1, 0.2] {
                art.child(
                    commands,
                    root,
                    Vec3::new(0.065, 0., z),
                    Vec3::new(0.13, 0.07, 0.055),
                    paint,
                    Shape::Box,
                );
            }
        }
    }
}
fn spawn_mechanisms(commands: &mut Commands, art: &Art) {
    let windmill = commands
        .spawn((
            Name::new("Windmill rotor"),
            Windmill { speed: 0.28 },
            Transform::from_xyz(-3.7, 28., -3.5),
            Visibility::default(),
        ))
        .id();
    art.child(
        commands,
        windmill,
        Vec3::ZERO,
        Vec3::splat(0.4),
        Paint::Metal,
        Shape::Sphere,
    );
    for i in 0..4 {
        let angle = i as f32 * std::f32::consts::FRAC_PI_2;
        let dir = Quat::from_rotation_z(angle) * Vec3::Y;
        let id = art.child(
            commands,
            windmill,
            dir * 2.5,
            Vec3::new(0.2, 5., 0.16),
            Paint::DarkWood,
            Shape::Box,
        );
        commands.entity(id).insert(
            Transform::from_translation(dir * 2.5)
                .with_rotation(Quat::from_rotation_z(angle))
                .with_scale(Vec3::new(0.2, 5., 0.16)),
        );
        let sail = art.child(
            commands,
            windmill,
            dir * 3.4,
            Vec3::new(1.1, 2.7, 0.07),
            Paint::Cream,
            Shape::Box,
        );
        commands.entity(sail).insert(
            Transform::from_translation(dir * 3.4)
                .with_rotation(Quat::from_rotation_z(angle + 0.12))
                .with_scale(Vec3::new(1.1, 2.7, 0.07)),
        );
        for j in 0..4 {
            let rib = art.child(
                commands,
                windmill,
                dir * (2.3 + j as f32 * 0.7),
                Vec3::new(1.25, 0.065, 0.1),
                Paint::DarkWood,
                Shape::Box,
            );
            commands.entity(rib).insert(
                Transform::from_translation(dir * (2.3 + j as f32 * 0.7))
                    .with_rotation(Quat::from_rotation_z(angle))
                    .with_scale(Vec3::new(1.25, 0.065, 0.1)),
            );
        }
    }
    let train = commands
        .spawn((
            Name::new("Elevated trolley"),
            Train {
                distance: 2.,
                speed: 0.,
            },
            Transform::from_xyz(-14.5, 11.7, 11.6),
            Visibility::default(),
        ))
        .id();
    art.child(
        commands,
        train,
        Vec3::new(0., 0.3, 0.),
        Vec3::new(2.7, 0.6, 1.8),
        Paint::Red,
        Shape::Box,
    );
    art.child(
        commands,
        train,
        Vec3::new(0., 1.9, 0.),
        Vec3::new(2.9, 0.18, 2.),
        Paint::Roof,
        Shape::Box,
    );
    for x in [-1.1, 1.1] {
        for z in [-0.75, 0.75] {
            art.child(
                commands,
                train,
                Vec3::new(x, 1.1, z),
                Vec3::new(0.1, 1.8, 0.1),
                Paint::White,
                Shape::Box,
            );
        }
    }
    for door in MysteryDoor::ALL {
        spawn_hinged_door(
            commands,
            art,
            door.label(),
            door.center(),
            match door {
                MysteryDoor::Archive => Paint::Blue,
                MysteryDoor::Greenhouse => Paint::Teal,
                MysteryDoor::Tower => Paint::Red,
            },
            DoorVisual::Locked(door),
        );
    }
    spawn_hinged_door(
        commands,
        art,
        "Basement electronic door",
        BASEMENT_DOOR,
        Paint::Black,
        DoorVisual::Basement,
    );
    for i in 0..3 {
        let id = art.prop(
            commands,
            "Basement boards",
            BASEMENT_DOOR + Vec3::new(0., -0.7 + i as f32 * 0.7, 0.22),
            Vec3::new(2.65, 0.26, 0.14),
            Paint::Wood,
        );
        commands.entity(id).insert((
            DoorVisual::Board,
            DoorMotion {
                rest: Transform::from_translation(
                    BASEMENT_DOOR + Vec3::new(0., -0.7 + i as f32 * 0.7, 0.22),
                )
                .with_scale(Vec3::new(2.65, 0.26, 0.14)),
                amount: 0.,
                attempt: 1,
            },
        ));
    }
    for (pos, generator) in [(GENERATOR, true), (WINDMILL_SWITCH, false)] {
        let id = art.prop(
            commands,
            "Power switch indicator",
            pos + Vec3::Z * 0.45,
            Vec3::splat(0.18),
            Paint::Red,
        );
        commands.entity(id).insert(SwitchLamp { generator });
    }
}
fn spawn_hinged_door(
    commands: &mut Commands,
    art: &Art,
    name: &'static str,
    center: Vec3,
    paint: Paint,
    kind: DoorVisual,
) {
    let rest = Transform::from_translation(center - Vec3::X * 1.125);
    let root = commands
        .spawn((
            Name::new(name),
            rest,
            Visibility::Inherited,
            kind,
            DoorMotion {
                rest,
                amount: 0.,
                attempt: 1,
            },
        ))
        .id();
    art.child(
        commands,
        root,
        Vec3::X * 1.125,
        Vec3::new(2.25, 2.6, 0.22),
        paint,
        Shape::Box,
    );
    for y in [-0.66, 0.66] {
        art.child(
            commands,
            root,
            Vec3::new(1.125, y, 0.12),
            Vec3::new(1.85, 0.93, 0.04),
            Paint::DarkWood,
            Shape::Box,
        );
    }
    art.child(
        commands,
        root,
        Vec3::new(1.92, -0.05, 0.2),
        Vec3::new(0.08, 0.22, 0.12),
        Paint::Metal,
        Shape::Box,
    );
    art.child(
        commands,
        root,
        Vec3::new(1.81, -0.05, 0.28),
        Vec3::new(0.3, 0.07, 0.07),
        Paint::Yellow,
        Shape::Box,
    );
    for y in [-0.9, 0.9] {
        art.child(
            commands,
            root,
            Vec3::new(0.045, y, 0.14),
            Vec3::new(0.08, 0.2, 0.08),
            Paint::Metal,
            Shape::Box,
        );
    }
}
fn basement_collider() -> Aabb {
    Aabb::from_center(BASEMENT_DOOR, Vec3::new(2.25, 2.6, 0.3))
}

fn read_controls(
    raw: RawInput,
    run: RunState,
    screen: Res<crate::ui::AppScreen>,
    mut input: ResMut<PlayerInput>,
    mut player: Query<&mut Player>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut exit: MessageWriter<AppExit>,
) {
    let RawInput { keys, motion } = raw;
    let RunState {
        options,
        mut session,
    } = run;
    if options.interactive() && keys.just_pressed(KeyCode::F10) {
        exit.write(AppExit::Success);
    }
    // Diagnostics own their camera/replay. Window creation may emit a large
    // mouse delta, which must never alter an authored screenshot or inspection.
    // The title/settings screens likewise keep gameplay input out of their UI.
    if !options.interactive() || *screen != crate::ui::AppScreen::Gameplay || session.in_scene {
        *input = PlayerInput::default();
        if let Ok((_, mut cursor)) = windows.single_mut() {
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        session.paused = !session.paused;
    }
    // The pause/title screens own their buttons. A blanket click-to-resume here
    // would consume clicks before Bevy UI could handle Continue/Settings.
    if let Ok((window, mut cursor)) = windows.single_mut() {
        let grabbing = window.focused
            && !session.paused
            && session.outcome == Outcome::Exploring
            && options.screenshot.is_none()
            && options.frames.is_none()
            && options.profile_encounter.is_none();
        cursor.grab_mode = if grabbing {
            CursorGrabMode::Locked
        } else {
            CursorGrabMode::None
        };
        cursor.visible = !grabbing;
        if !window.focused
            && options.screenshot.is_none()
            && options.frames.is_none()
            && options.profile_encounter.is_none()
        {
            session.paused = true;
        }
    }
    if session.paused || session.outcome != Outcome::Exploring || options.overview {
        *input = PlayerInput::default();
        return;
    }
    input.forward = f32::from(keys.pressed(KeyCode::KeyW)) - f32::from(keys.pressed(KeyCode::KeyS));
    input.strafe = f32::from(keys.pressed(KeyCode::KeyD)) - f32::from(keys.pressed(KeyCode::KeyA));
    input.jump |= keys.just_pressed(KeyCode::Space);
    input.run = keys.pressed(KeyCode::ShiftLeft);
    input.crouch = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::KeyC);
    if let Ok(mut player) = player.single_mut() {
        player.yaw -= motion.delta.x * 0.0023 * options.mouse_sensitivity;
        let vertical = if options.invert_y { -1. } else { 1. };
        player.pitch = (player.pitch
            - motion.delta.y * 0.0023 * options.mouse_sensitivity * vertical)
            .clamp(-MAX_PITCH, MAX_PITCH);
    }
    if keys.just_pressed(KeyCode::KeyF) {
        session.flashlight = !session.flashlight;
    }
}
fn move_player(
    state: MovementState,
    collision: Res<CollisionWorld>,
    run: RunState,
    mut input: ResMut<PlayerInput>,
    mut players: Query<&mut Player>,
    mut sound: MessageWriter<SoundCue>,
    mut neighbors: Query<&mut Neighbor>,
    mut collision_candidates: Local<Vec<Aabb>>,
) {
    let MovementState {
        time,
        inventory,
        equipment,
        weather,
    } = state;
    let RunState {
        options,
        mut session,
    } = run;
    if session.paused
        || session.in_scene
        || session.outcome != Outcome::Exploring
        || options.overview
    {
        return;
    }
    let Ok(mut p) = players.single_mut() else {
        return;
    };
    let dt = crate::player::bounded_dt(time.delta_secs());
    if dt == 0. {
        return;
    }
    let gliding = inventory.umbrella
        && inventory.carrying.is_none()
        && equipment.as_ref().is_some_and(|state| state.umbrella_open);
    let wind = weather.as_ref().map_or(Vec3::ZERO, |weather| {
        exposed_gust(
            weather.gust_at(p.pos),
            p.eye() + Vec3::Y * 0.05,
            &collision.solids,
        ) * if p.on_ground {
            0.12
        } else if gliding {
            0.65
        } else {
            0.25
        }
    });
    p.step_with_wind_broadphase(
        dt,
        &MoveInput {
            forward: input.forward,
            strafe: input.strafe,
            jump: input.jump,
            run: input.run,
            crouch: input.crouch,
            look: Vec2::ZERO,
        },
        &collision.solids,
        gliding.then_some(3.),
        wind,
        &mut collision_candidates,
    );
    let edges = p.step_events();
    if edges.jumped {
        sound.write(SoundCue::Jump(p.pos));
        for mut neighbor in &mut neighbors {
            neighbor.hear(p.pos, 4., &collision.solids);
        }
    }
    if let Some(speed) = edges.landing_speed {
        sound.write(SoundCue::Land(p.pos, speed.min(40.)));
        if speed > 4. {
            for mut neighbor in &mut neighbors {
                neighbor.hear(p.pos, (speed * 1.4).min(24.), &collision.solids);
            }
        }
    }
    input.jump = false;
    if p.pos.y < -12. {
        p.pos = PLAYER_SPAWN;
        p.vel = Vec3::ZERO;
    }
    session.footstep_in -= dt;
    if p.on_ground && p.vel.xz().length() > 1. && session.footstep_in <= 0. {
        sound.write(SoundCue::Step);
        session.footstep_in = if input.run { 0.3 } else { 0.5 };
    }
}
fn move_neighbor(
    time: Res<Time<Fixed>>,
    run: RunState,
    world: StealthWorld,
    players: Query<&Player>,
    mut neighbors: Query<&mut Neighbor>,
    mut sound: MessageWriter<SoundCue>,
    mut noise_in: Local<f32>,
) {
    let RunState {
        options,
        mut session,
    } = run;
    let StealthWorld {
        plan,
        collision,
        input,
        weather,
        weather_shelter,
    } = world;
    if session.paused
        || session.in_scene
        || session.outcome != Outcome::Exploring
        || options.overview
    {
        return;
    }
    let (Ok(p), Ok(mut n)) = (players.single(), neighbors.single_mut()) else {
        return;
    };
    let mask = weather.as_ref().map_or(0., |weather| {
        weather.hearing_mask_at(n.body.eye(), &collision.solids, weather_shelter.as_deref())
    });
    n.set_hearing_mask(mask);
    let dt = time.delta_secs();
    *noise_in -= dt;
    if input.run && p.vel.xz().length() > 2. && p.on_ground && *noise_in <= 0. {
        n.hear(p.pos, 14., &collision.solids);
        *noise_in = 0.65;
    }
    let before = n.state;
    if n.tick(dt, p, &plan, &collision) {
        session.outcome = Outcome::Caught;
        session.last_capture = Some(p.pos);
        sound.write(SoundCue::Caught);
    } else if n.state == AlertState::Chase && before != AlertState::Chase {
        sound.write(SoundCue::Alert);
    }
}

/// A target must be close, within the reticle cone, and unobstructed.
pub(crate) fn can_interact(p: &Player, point: Vec3, collision: &[Aabb]) -> bool {
    let delta = point - p.eye();
    let distance = delta.length();
    if distance > 2.8 || distance < 0.01 || p.forward().dot(delta / distance) < 0.79 {
        return false;
    }
    // End just in front of the target so the target's own housing does not occlude it.
    line_of_sight(p.eye(), point - delta.normalize() * 0.28, collision)
}

const PICKUP_REACH: f32 = 2.8;
const PLACE_GAP: f32 = 0.004;

/// Weather reports wind speed. Reject invalid inputs and shelter beneath a roof
/// before converting it to player drift or mass-dependent loose-object force.
fn exposed_gust(gust: Vec3, position: Vec3, solids: &[Aabb]) -> Vec3 {
    if !gust.is_finite()
        || !position.is_finite()
        || gust.length_squared() < 0.000001
        || !line_of_sight(position, position + Vec3::Y * 36., solids)
    {
        return Vec3::ZERO;
    }
    gust.clamp_length_max(12.)
}

fn static_solids(collision: &CollisionWorld) -> &[Aabb] {
    &collision.solids[..collision.static_count.min(collision.solids.len())]
}

fn sync_loose_solids(collision: &mut CollisionWorld) {
    collision.solids.truncate(collision.static_count);
    collision
        .solids
        .extend(collision.loose_boxes.iter().map(|(_, bounds)| *bounds));
}

/// The existing loose_boxes snapshot now includes every carryable prop.
/// Rotated box/can silhouettes stay inside their conservative collision bounds.
fn loose_bounds(kind: ItemKind, position: Vec3, rotation: Quat) -> Aabb {
    let size = kind.size();
    let size = if matches!(kind, ItemKind::Ball | ItemKind::Bottle) {
        size
    } else {
        (rotation * Vec3::X).abs() * size.x
            + (rotation * Vec3::Y).abs() * size.y
            + (rotation * Vec3::Z).abs() * size.z
    };
    Aabb::from_center(position, size)
}

fn pickup_aim_distance(
    p: &Player,
    entity: Entity,
    kind: ItemKind,
    transform: &Transform,
    collision: &CollisionWorld,
) -> Option<f32> {
    let eye = p.eye();
    if eye.distance(transform.translation) > PICKUP_REACH + kind.size().length() * 0.5 {
        return None;
    }
    let to = eye + p.forward() * PICKUP_REACH;
    let mut bounds = loose_bounds(kind, transform.translation, transform.rotation);
    // A small reticle tolerance makes thin keys and bottle necks usable.
    bounds.min -= Vec3::splat(0.07);
    bounds.max += Vec3::splat(0.07);
    let hit = segment_hit(eye, to, &bounds)?;
    let blocked = static_solids(collision)
        .iter()
        .chain(
            collision
                .loose_boxes
                .iter()
                .filter(|(other, _)| *other != entity)
                .map(|(_, bounds)| bounds),
        )
        .any(|solid| segment_hit(eye, to, solid).is_some_and(|wall| wall < hit));
    (!blocked).then_some(hit * PICKUP_REACH)
}

fn sweep_fraction(from: Vec3, to: Vec3, half: Vec3, solids: &[Aabb]) -> f32 {
    let ray_min = from.min(to) - half;
    let ray_max = from.max(to) + half;
    solids
        .iter()
        .filter(|solid| {
            !solid.max.cmplt(ray_min).any() && !solid.min.cmpgt(ray_max).any()
        })
        .filter_map(|solid| {
            let expanded = Aabb {
                min: solid.min - half,
                max: solid.max + half,
            };
            // Touching a supporting face while moving away is safe. The tiny inset
            // avoids a zero-length hit caused only by float contact at the start.
            let inset = Aabb {
                min: expanded.min + Vec3::splat(0.0001),
                max: expanded.max - Vec3::splat(0.0001),
            };
            segment_hit(from, to, &inset)
        })
        .fold(1., f32::min)
}

fn unobstructed_carry_position(
    kind: ItemKind,
    from: Vec3,
    target: Vec3,
    rotation: Quat,
    solids: &[Aabb],
) -> Vec3 {
    let bounds = loose_bounds(kind, Vec3::ZERO, rotation);
    let fraction = sweep_fraction(from, target, bounds.max, solids);
    let margin = 0.003 / from.distance(target).max(0.003);
    from.lerp(
        target,
        if fraction < 1. {
            (fraction - margin).max(0.)
        } else {
            1.
        },
    )
}

fn safe_release(
    p: &Player,
    kind: ItemKind,
    position: Vec3,
    rotation: Quat,
    solids: &[Aabb],
    bodies: &[Aabb],
) -> Result<Vec3, &'static str> {
    let bounds = loose_bounds(kind, position, rotation);
    if solids
        .iter()
        .chain(bodies)
        .any(|solid| bounds.overlaps(solid))
        || !line_of_sight(p.eye(), position, solids)
    {
        return Err("There is no room to release it here. Move away from the obstruction.");
    }
    Ok(position)
}

/// Cover the entire footprint with coplanar support rectangles, including seams
/// between floor slabs. Sampling just a center or corners would allow overhangs.
#[cfg(test)]
fn footprint_supported(bounds: &Aabb, solids: &[Aabb]) -> bool {
    footprint_supported_with_scratch(bounds, solids, &mut PlacementGeometry::default())
}

#[derive(Default)]
struct PlacementScratch {
    bodies: Vec<Aabb>,
    geometry: PlacementGeometry,
}

#[derive(Default)]
struct PlacementGeometry {
    supports: Vec<Aabb>,
    edges: Vec<f32>,
    intervals: Vec<(f32, f32)>,
}

fn footprint_supported_with_scratch(
    bounds: &Aabb,
    solids: &[Aabb],
    scratch: &mut PlacementGeometry,
) -> bool {
    scratch.supports.clear();
    scratch.supports.extend(solids.iter().filter(|solid| {
        (bounds.min.y - solid.max.y - PLACE_GAP).abs() < 0.01
            && solid.max.x > bounds.min.x
            && solid.min.x < bounds.max.x
            && solid.max.z > bounds.min.z
            && solid.min.z < bounds.max.z
    }).copied());
    scratch.edges.clear();
    scratch.edges.extend([bounds.min.x, bounds.max.x]);
    for support in &scratch.supports {
        scratch
            .edges
            .push(support.min.x.clamp(bounds.min.x, bounds.max.x));
        scratch
            .edges
            .push(support.max.x.clamp(bounds.min.x, bounds.max.x));
    }
    scratch.edges.sort_by(f32::total_cmp);
    scratch.edges.dedup();
    scratch.edges.windows(2).all(|edge| {
        if edge[1] - edge[0] < 0.0001 {
            return true;
        }
        let x = (edge[0] + edge[1]) * 0.5;
        scratch.intervals.clear();
        scratch.intervals.extend(scratch.supports
            .iter()
            .filter(|solid| solid.min.x <= x && solid.max.x >= x)
            .map(|solid| (solid.min.z, solid.max.z)));
        scratch
            .intervals
            .sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut covered = bounds.min.z;
        for &(start, end) in &scratch.intervals {
            if start > covered + 0.0001 {
                break;
            }
            covered = covered.max(end);
        }
        covered >= bounds.max.z - 0.0001
    })
}

#[cfg(test)]
#[cfg(test)]
fn careful_placement(
    p: &Player,
    kind: ItemKind,
    held_position: Vec3,
    held_rotation: Quat,
    solids: &[Aabb],
    bodies: &[Aabb],
) -> Result<Vec3, &'static str> {
    careful_placement_with_scratch(
        p,
        kind,
        held_position,
        held_rotation,
        solids,
        bodies,
        &mut PlacementGeometry::default(),
    )
}

fn careful_placement_with_scratch(
    p: &Player,
    kind: ItemKind,
    held_position: Vec3,
    held_rotation: Quat,
    solids: &[Aabb],
    bodies: &[Aabb],
    scratch: &mut PlacementGeometry,
) -> Result<Vec3, &'static str> {
    let eye = p.eye();
    let end = eye + p.forward() * PICKUP_REACH;
    let Some((distance, surface)) = solids
        .iter()
        .filter_map(|solid| segment_hit(eye, end, solid).map(|hit| (hit, solid)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
    else {
        return Err("Aim at a nearby floor, tabletop, or box to place it.");
    };
    let hit = eye.lerp(end, distance);
    if p.forward().y >= -0.001 || (hit.y - surface.max.y).abs() > 0.005 {
        return Err("Aim at the top of a surface. The wall blocks this placement.");
    }
    let position = hit + Vec3::Y * (kind.size().y * 0.5 + PLACE_GAP);
    let bounds = Aabb::from_center(position, kind.size());
    if !footprint_supported_with_scratch(&bounds, solids, scratch) {
        return Err("The whole base needs support. Aim farther from the edge.");
    }
    if solids
        .iter()
        .chain(bodies)
        .any(|solid| bounds.overlaps(solid))
    {
        return Err("There is not enough clear space to place it here.");
    }
    // Check both the eye ray above and the whole object's route from the hands.
    // A small object must not pass through a wall just because its center can.
    let half = loose_bounds(kind, Vec3::ZERO, held_rotation)
        .max
        .max(kind.size() * 0.5);
    if sweep_fraction(held_position, position, half, solids) < 1. {
        // Lift before reaching across a table edge. Each leg still checks the
        // entire object, so a clear eye ray cannot carry it through a wall.
        let lift_y = held_position.y.max(position.y) + 0.08;
        let raised_from = held_position.with_y(lift_y);
        let raised_to = position.with_y(lift_y);
        if [
            (held_position, raised_from),
            (raised_from, raised_to),
            (raised_to, position),
        ]
        .into_iter()
        .any(|(from, to)| sweep_fraction(from, to, half, solids) < 1.)
        {
            return Err("The path from your hands is blocked. Move closer to the surface.");
        }
    }
    Ok(position)
}

fn interact(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    players: Query<&Player>,
    mut collision: ResMut<CollisionWorld>,
    state: ProgressState,
    mut pickups: Query<(Entity, &mut Pickup, &mut Transform, &mut Visibility)>,
    mut neighbors: Query<&mut Neighbor>,
    mut sound: MessageWriter<SoundCue>,
    mut placement_scratch: Local<PlacementScratch>,
) {
    let ProgressState {
        mut session,
        mut inventory,
        mut progress,
    } = state;
    session.prompt.clear();
    if session.paused || session.in_scene || session.outcome != Outcome::Exploring {
        return;
    }
    let Ok(p) = players.single() else {
        return;
    };
    // Update may run before the next fixed tick after a grab or a scene reset.
    // Snapshot the actual props so targeting never sees the held object's old collider.
    collision.loose_boxes.clear();
    collision.loose_boxes.extend(
        pickups
            .iter()
            .filter(|(_, item, _, visibility)| {
                item.kind.is_carryable() && !item.held && **visibility != Visibility::Hidden
            })
            .map(|(entity, item, tf, _)| {
                (entity, loose_bounds(item.kind, tf.translation, tf.rotation))
            }),
    );
    sync_loose_solids(&mut collision);
    let mut carry_prompt = "";
    if let Some(held) = inventory.carrying {
        if let Ok((_, mut item, mut tf, _)) = pickups.get_mut(held) {
            placement_scratch.bodies.clear();
            placement_scratch.bodies.push(p.aabb());
            placement_scratch
                .bodies
                .extend(neighbors.iter().map(|neighbor| neighbor.body.aabb()));
            let placement = careful_placement_with_scratch(
                p,
                item.kind,
                tf.translation,
                tf.rotation,
                &collision.solids,
                &placement_scratch.bodies,
                &mut placement_scratch.geometry,
            );
            carry_prompt = if placement.is_ok() {
                "[V] Place carefully · [Q] Drop · [G] Throw"
            } else {
                "[Q] Drop · [G] Throw"
            };
            let placing = keys.just_pressed(KeyCode::KeyV);
            let throwing = keys.just_pressed(KeyCode::KeyG);
            let dropping = keys.just_pressed(KeyCode::KeyQ);
            if placing || throwing || dropping {
                // Releasing (even a blocked attempt) owns this frame's input;
                // E must not also operate a nearby control or re-grab the prop.
                take_use_input(&mut keys);
                let released = if placing {
                    placement
                } else {
                    safe_release(
                        p,
                        item.kind,
                        tf.translation,
                        tf.rotation,
                        &collision.solids,
                        &placement_scratch.bodies,
                    )
                };
                match released {
                    Ok(position) => {
                        tf.translation = position;
                        if placing {
                            tf.rotation = Quat::IDENTITY;
                        }
                        item.held = false;
                        item.velocity = if throwing {
                            let speed = (13.5 / item.kind.mass().sqrt()).clamp(8., 18.);
                            p.forward() * speed + Vec3::Y * 1.2 + p.vel * 0.2
                        } else if dropping {
                            p.vel * 0.15
                        } else {
                            Vec3::ZERO
                        };
                        inventory.carrying = None;
                        collision
                            .loose_boxes
                            .push((held, loose_bounds(item.kind, position, tf.rotation)));
                        sync_loose_solids(&mut collision);
                        if throwing {
                            sound.write(SoundCue::Throw);
                        } else if placing {
                            sound.write(SoundCue::Place(position));
                        }
                    }
                    Err(message) => session.tell(message),
                }
                session.prompt.push_str(carry_prompt);
                return;
            }
        } else {
            inventory.carrying = None;
        }
    }
    let aimed = pickups
        .iter()
        .filter(|(_, item, _, visibility)| !item.held && **visibility != Visibility::Hidden)
        .filter_map(|(entity, item, tf, _)| {
            pickup_aim_distance(p, entity, item.kind, tf, &collision)
                .map(|distance| (entity, distance))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(entity, _)| entity);
    if let Some(entity) = aimed
        && let Ok((_, mut item, _, mut visibility)) = pickups.get_mut(entity)
    {
        session.prompt = format!("[E] Pick up {}", item.kind.label());
        if take_use_input(&mut keys) {
            match item.kind {
                ItemKind::BlueKey | ItemKind::GreenKey | ItemKind::RedKey => {
                    match item.kind {
                        ItemKind::BlueKey => inventory.blue_key = true,
                        ItemKind::GreenKey => inventory.green_key = true,
                        _ => inventory.red_key = true,
                    }
                    *visibility = Visibility::Hidden;
                    session.tell(match item.kind {
                        ItemKind::BlueKey => "Blue key: the archive door on floor 3.",
                        ItemKind::GreenKey => "Green key: the greenhouse on floor 5.",
                        _ => "Red key: the tower in the roof garden. The machinery is at the top.",
                    });
                }
                ItemKind::Crowbar => {
                    inventory.crowbar = true;
                    *visibility = Visibility::Hidden;
                    session.tell(
                        "Crowbar collected. Find the windmill control at the top of the tower.",
                    );
                }
                ItemKind::Umbrella => {
                    inventory.umbrella = true;
                    *visibility = Visibility::Hidden;
                    session.tell(
                        "Umbrella collected. U opens or closes it; open it to glide down safely.",
                    );
                }
                ItemKind::Lighter => {
                    inventory.lighter = true;
                    *visibility = Visibility::Hidden;
                    session.tell("Lighter collected. L turns the flame on or off.");
                }
                ItemKind::Box | ItemKind::Bottle | ItemKind::Ball | ItemKind::WateringCan => {
                    if inventory.carrying.is_none() {
                        inventory.carrying = Some(entity);
                        item.held = true;
                        item.velocity = Vec3::ZERO;
                        collision.loose_boxes.retain(|(other, _)| *other != entity);
                        sync_loose_solids(&mut collision);
                    } else {
                        session.tell("Your hands are full. V to place, Q to drop, G to throw.");
                        return;
                    }
                }
            }
            sound.write(SoundCue::Pickup);
        }
        return;
    }
    for door in MysteryDoor::ALL {
        if door.is_open(&progress) {
            continue;
        }
        if can_interact(p, door.center() + Vec3::Z * 0.5, &collision.solids) {
            session.prompt = format!("[E] Open {}", door.label());
            if take_use_input(&mut keys) {
                match door.unlock(&mut progress, &inventory) {
                    Ok(message) => {
                        session.tell(message);
                        sound.write(SoundCue::Door);
                    }
                    Err(message) => session.tell(message),
                }
            }
            return;
        }
    }
    let target = if can_interact(p, WINDMILL_SWITCH + Vec3::Z * 0.5, &collision.solids) {
        Some((
            0,
            if progress.windmill_stopped {
                "The windmill has stopped"
            } else {
                "[E] Stop the windmill"
            },
        ))
    } else if can_interact(p, GENERATOR + Vec3::Z * 0.85, &collision.solids) {
        Some((
            1,
            if progress.power_off {
                "The generator is off"
            } else {
                "[E] Switch off the generator"
            },
        ))
    } else if can_interact(p, FREEZER + Vec3::Z, &collision.solids) {
        Some((
            2,
            if inventory.keycard {
                "Keycard already collected"
            } else {
                "[E] Open the freezer"
            },
        ))
    } else if !progress.basement_open
        && can_interact(p, BASEMENT_DOOR + Vec3::Z * 0.45, &collision.solids)
    {
        Some((
            3,
            if progress.boards_removed {
                "[E] Use the keycard"
            } else {
                "[E] Remove the basement boards"
            },
        ))
    } else if can_interact(p, TRAIN_SWITCH + Vec3::Z * 0.7, &collision.solids) {
        Some((4, "[E] Start / stop the trolley"))
    } else {
        None
    };
    if let Some((id, prompt)) = target {
        session.prompt = prompt.into();
        if take_use_input(&mut keys) {
            let result = match id {
                0 => {
                    progress.windmill_stopped = true;
                    Ok("The windmill has stopped. You can now switch off the red generator.")
                }
                1 => progress
                    .disable_generator()
                    .map(|()| "Power is off. The keycard is in the kitchen freezer."),
                2 => progress
                    .take_keycard(&mut inventory)
                    .map(|()| "Keycard collected. Return to the basement door."),
                3 => progress.open_basement(&inventory).map(|open| {
                    if open {
                        "The basement is open. Descend the stairs and read the maintenance map."
                    } else {
                        "Boards removed. The electronic lock is still active."
                    }
                }),
                _ => {
                    progress.train_running = !progress.train_running;
                    Ok(if progress.train_running {
                        "The trolley is starting."
                    } else {
                        "The trolley is stopping."
                    })
                }
            };
            match result {
                Ok(message) => {
                    session.tell(message);
                    sound.write(SoundCue::Door);
                }
                Err(message) => session.tell(message),
            }
            if let Ok(mut n) = neighbors.single_mut() {
                n.hear(p.pos, 12., &collision.solids);
            }
        }
    } else {
        session.prompt.push_str(carry_prompt);
    }
}
fn move_pickups(
    world: PickupWorld,
    players: Query<&Player>,
    mut pickups: Query<(Entity, &mut Pickup, &mut Transform, &Visibility)>,
    mut neighbors: Query<&mut Neighbor>,
    mut sound: MessageWriter<SoundCue>,
    mut collision_scratch: Local<PickupCollisionScratch>,
) {
    let PickupWorld {
        time,
        session,
        mut collision,
        mut glass,
        weather,
    } = world;
    if session.paused || session.in_scene || session.outcome != Outcome::Exploring {
        return;
    }
    let Ok(p) = players.single() else {
        return;
    };
    let dt = crate::player::bounded_dt(time.delta_secs());
    if dt == 0. {
        return;
    }
    let solids = &mut collision_scratch.solids;
    solids.clear();
    solids.extend_from_slice(static_solids(&collision));
    let mut static_count = solids.len();
    for (entity, mut item, mut tf, visibility) in &mut pickups {
        if !item.kind.is_carryable() || *visibility == Visibility::Hidden {
            continue;
        }
        solids.truncate(static_count);
        solids.extend(
            collision
                .loose_boxes
                .iter()
                .filter(|(other, _)| *other != entity)
                .map(|(_, bounds)| *bounds),
        );
        if item.held {
            let right = Vec3::new(p.yaw.cos(), 0., -p.yaw.sin());
            let target = p.eye() + p.forward() * 0.45 + p.forward_flat() * 0.7 + right * 0.22
                - Vec3::Y * 0.3;
            let target = tf.translation.lerp(target, 1. - (-18. * dt).exp());
            // Keep carried props upright. Can/box yaw is included in collision bounds.
            let rotation = tf
                .rotation
                .slerp(Quat::from_rotation_y(p.yaw), 1. - (-16. * dt).exp());
            let rotation_bounds = loose_bounds(item.kind, tf.translation, rotation);
            if !solids.iter().any(|solid| rotation_bounds.overlaps(solid)) {
                tf.rotation = rotation;
            }
            tf.translation = unobstructed_carry_position(
                item.kind,
                tf.translation,
                target,
                tf.rotation,
                solids.as_slice(),
            );
            item.velocity = Vec3::ZERO;
            continue;
        }
        solids.push(p.aabb());
        solids.extend(neighbors.iter().map(|neighbor| neighbor.body.aabb()));
        let mut position = tf.translation;
        let mut rotation = tf.rotation;
        if let Some(weather) = weather.as_deref() {
            let force = exposed_gust(
                weather.gust_at(position),
                position + Vec3::Y * (item.kind.size().y * 0.5 + 0.05),
                static_solids(&collision),
            );
            let mass_response = (1. / item.kind.mass().sqrt()).clamp(0.45, 2.);
            item.velocity += force * mass_response * dt;
        }
        if let Some(glass) = glass.as_deref_mut() {
            let velocity = item.velocity - Vec3::Y * (20. * dt);
            let half = loose_bounds(item.kind, Vec3::ZERO, rotation).max;
            if let Some(hit) = glass.shatter_sweep(
                item.kind,
                position,
                position + velocity * dt,
                half,
                velocity,
                solids.as_slice(),
            ) {
                glass.apply_colliders(&mut collision);
                crate::glass::emit_break(hit, &collision, &mut neighbors, &mut sound);
                // Remove the pane before this same tick's prop collision solver.
                solids.clear();
                solids.extend_from_slice(static_solids(&collision));
                static_count = solids.len();
                solids.extend(
                    collision
                        .loose_boxes
                        .iter()
                        .filter(|(other, _)| *other != entity)
                        .map(|(_, bounds)| *bounds),
                );
                solids.push(p.aabb());
                solids.extend(neighbors.iter().map(|neighbor| neighbor.body.aabb()));
            }
        }
        let impact = step_loose_body_with_candidates(
            item.kind,
            &mut position,
            &mut rotation,
            &mut item.velocity,
            dt,
            solids.as_slice(),
            &mut collision_scratch.candidates,
        );
        tf.translation = position;
        tf.rotation = rotation;
        let loudness = (impact * (0.45 + item.kind.mass().sqrt() * 0.9)).min(26.);
        if impact > 1.8 && loudness > 2.5 {
            if let Ok(mut neighbor) = neighbors.single_mut() {
                neighbor.hear(position, loudness, static_solids(&collision));
            }
            sound.write(SoundCue::Impact(position));
        }
        if tf.translation.y < -40. || !tf.translation.is_finite() || !item.velocity.is_finite() {
            tf.translation = item.home;
            tf.rotation = Quat::IDENTITY;
            item.velocity = Vec3::ZERO;
        }
        let bounds = loose_bounds(item.kind, tf.translation, tf.rotation);
        if let Some((_, old_bounds)) = collision
            .loose_boxes
            .iter_mut()
            .find(|(other, _)| *other == entity)
        {
            *old_bounds = bounds;
        } else {
            collision.loose_boxes.push((entity, bounds));
        }
    }
    sync_loose_solids(&mut collision);
}

#[derive(Default)]
struct PickupCollisionScratch {
    solids: Vec<Aabb>,
    candidates: Vec<Aabb>,
}

#[cfg(test)]
#[cfg(test)]
fn prop_overlaps(kind: ItemKind, position: Vec3, rotation: Quat, solid: &Aabb) -> bool {
    prop_overlaps_with_half(kind, position, loose_bounds(kind, Vec3::ZERO, rotation).max, solid)
}

fn prop_overlaps_with_half(
    kind: ItemKind,
    position: Vec3,
    half: Vec3,
    solid: &Aabb,
) -> bool {
    if kind == ItemKind::Ball {
        let nearest = position.clamp(solid.min, solid.max);
        position.distance_squared(nearest) < (kind.size().x * 0.5).powi(2)
    } else {
        Aabb {
            min: position - half,
            max: position + half,
        }
        .overlaps(solid)
    }
}

/// Return the strongest normal impact speed for sound/hearing. Substeps and
/// independent axes let a bottle slide along a wall and a ball rebound off it.
#[cfg(test)]
#[cfg(test)]
fn step_loose_body(
    kind: ItemKind,
    position: &mut Vec3,
    rotation: &mut Quat,
    velocity: &mut Vec3,
    dt: f32,
    solids: &[Aabb],
) -> f32 {
    step_loose_body_inner(kind, position, rotation, velocity, dt, solids, None)
}

fn step_loose_body_with_candidates(
    kind: ItemKind,
    position: &mut Vec3,
    rotation: &mut Quat,
    velocity: &mut Vec3,
    dt: f32,
    solids: &[Aabb],
    candidates: &mut Vec<Aabb>,
) -> f32 {
    step_loose_body_inner(
        kind,
        position,
        rotation,
        velocity,
        dt,
        solids,
        Some(candidates),
    )
}

fn step_loose_body_inner(
    kind: ItemKind,
    position: &mut Vec3,
    rotation: &mut Quat,
    velocity: &mut Vec3,
    dt: f32,
    solids: &[Aabb],
    mut candidate_buffer: Option<&mut Vec<Aabb>>,
) -> f32 {
    let dt = crate::player::bounded_dt(dt);
    if dt == 0. || !position.is_finite() || !velocity.is_finite() {
        return 0.;
    }
    let half = loose_bounds(kind, Vec3::ZERO, *rotation).max;
    let support_bounds = swept_prop_bounds(
        *position - Vec3::Y * 0.012,
        *position - Vec3::Y * 0.012,
        half,
    );
    let support_candidates = if let Some(buffer) = candidate_buffer.as_deref_mut() {
        collect_prop_candidates(solids, support_bounds, buffer)
    } else {
        solids
    };
    let supported = support_candidates
        .iter()
        .any(|solid| prop_overlaps_with_half(
            kind,
            *position - Vec3::Y * 0.012,
            half,
            solid,
        ));
    if supported && velocity.length_squared() < 0.0004 {
        *velocity = Vec3::ZERO;
        return 0.;
    }
    velocity.y -= 20. * dt;
    let end = *position + *velocity * dt;
    // Rotating watering cans can widen their horizontal AABB after translation.
    // Enclose every yaw orientation in the candidate query, while the narrow
    // phase continues using the exact current extents.
    let horizontal_radius = half.x.hypot(half.z);
    let query_half = Vec3::new(horizontal_radius, half.y, horizontal_radius);
    let swept = swept_prop_bounds(*position, end, query_half);
    let solids = if let Some(buffer) = candidate_buffer.as_deref_mut() {
        collect_prop_candidates(solids, swept, buffer)
    } else {
        solids
    };
    let min_extent = kind.size().min_element() * 0.4;
    let steps = ((velocity.length() * dt / min_extent).ceil() as usize).clamp(1, 1024);
    let tick = dt / steps as f32;
    let mut strongest: f32 = 0.;
    let mut grounded = supported;
    for _ in 0..steps {
        for axis in [0, 2, 1] {
            let amount = velocity[axis] * tick;
            if amount.abs() < 0.000001 {
                continue;
            }
            let mut next = *position;
            next[axis] += amount;
            let mut hit = false;
            for solid in solids {
                if !prop_overlaps_with_half(kind, next, half, solid) {
                    continue;
                }
                let extent = if kind == ItemKind::Ball {
                    let nearest = next.clamp(solid.min, solid.max);
                    let mut offset = next - nearest;
                    offset[axis] = 0.;
                    (half.x * half.x - offset.length_squared()).max(0.).sqrt()
                } else {
                    half[axis]
                };
                next[axis] = if amount > 0. {
                    next[axis].min(solid.min[axis] - extent - 0.001)
                } else {
                    next[axis].max(solid.max[axis] + extent + 0.001)
                };
                hit = true;
            }
            *position = next;
            if hit {
                let speed = velocity[axis].abs();
                strongest = strongest.max(speed);
                if axis == 1 && amount < 0. {
                    grounded = true;
                }
                velocity[axis] = if speed < 1.3 {
                    0.
                } else {
                    -velocity[axis] * kind.bounce()
                };
            }
        }
    }
    if grounded {
        let friction = match kind {
            ItemKind::Ball => 0.9,
            ItemKind::Bottle => 3.5,
            ItemKind::Box => 9.,
            _ => 6.5,
        };
        let drag = (-friction * dt).exp();
        velocity.x *= drag;
        velocity.z *= drag;
    }
    let spin = kind.spin() * velocity.length().min(10.) * 0.18 * dt;
    let next_rotation = *rotation * Quat::from_scaled_axis(spin);
    let rotated_half = loose_bounds(kind, Vec3::ZERO, next_rotation).max;
    if !solids
        .iter()
        .any(|solid| prop_overlaps_with_half(kind, *position, rotated_half, solid))
    {
        *rotation = next_rotation;
    }
    strongest
}

fn swept_prop_bounds(from: Vec3, to: Vec3, half: Vec3) -> Aabb {
    let margin = Vec3::splat(0.002);
    Aabb {
        min: from.min(to) - half - margin,
        max: from.max(to) + half + margin,
    }
}

fn collect_prop_candidates<'a>(
    colliders: &[Aabb],
    bounds: Aabb,
    candidates: &'a mut Vec<Aabb>,
) -> &'a [Aabb] {
    candidates.clear();
    candidates.extend(
        colliders
            .iter()
            .filter(|collider| collider.overlaps(&bounds))
            .copied(),
    );
    candidates.as_slice()
}

type PlacementPreviewFilter = (With<PlacementPreview>, Without<Pickup>);

fn update_placement_preview(
    session: Res<Session>,
    inventory: Res<Inventory>,
    collision: Res<CollisionWorld>,
    players: Query<&Player>,
    neighbors: Query<&Neighbor>,
    pickups: Query<(Entity, &Pickup, &Transform, &Visibility), Without<PlacementPreview>>,
    mut previews: Query<(&mut Transform, &mut Visibility), PlacementPreviewFilter>,
    mut placement_scratch: Local<PlacementScratch>,
) {
    for (mut transform, mut visibility) in &mut previews {
        *visibility = Visibility::Hidden;
        if session.paused || session.in_scene || session.outcome != Outcome::Exploring {
            continue;
        }
        let (Some(held), Ok(player)) = (inventory.carrying, players.single()) else {
            continue;
        };
        let Ok((_, item, held_transform, _)) = pickups.get(held) else {
            continue;
        };
        placement_scratch.bodies.clear();
        placement_scratch.bodies.push(player.aabb());
        placement_scratch
            .bodies
            .extend(neighbors.iter().map(|neighbor| neighbor.body.aabb()));
        if let Ok(position) = careful_placement_with_scratch(
            player,
            item.kind,
            held_transform.translation,
            held_transform.rotation,
            &collision.solids,
            &placement_scratch.bodies,
            &mut placement_scratch.geometry,
        ) {
            *transform = Transform::from_translation(position).with_scale(item.kind.size());
            *visibility = Visibility::Inherited;
        }
    }
}

fn restart(
    controls: RestartControls,
    state: ProgressState,
    plan: Res<HousePlan>,
    mut collision: ResMut<CollisionWorld>,
    mut players: Query<&mut Player>,
    mut neighbors: Query<&mut Neighbor>,
    mut pickups: Query<(&mut Pickup, &mut Transform, &mut Visibility)>,
) {
    let RestartControls {
        keys,
        mut new_game,
        mut retry,
        mut clock,
        mut glass,
        options,
    } = controls;
    let ProgressState {
        mut session,
        mut inventory,
        mut progress,
    } = state;
    let requested = new_game.as_deref().is_some_and(|request| request.0);
    let retry_requested = retry.as_deref().is_some_and(|request| request.0);
    if (!keys.just_pressed(KeyCode::KeyR) && !requested && !retry_requested)
        || (session.outcome == Outcome::Exploring && !requested)
    {
        return;
    }
    if let Some(request) = new_game.as_deref_mut() {
        request.0 = false;
    }
    if let Some(request) = retry.as_deref_mut() {
        request.0 = false;
    }
    let memory = if requested {
        None
    } else {
        session.last_capture
    };
    let attempts = session.attempts.saturating_add(1);
    if requested && let Some(clock) = clock.as_deref_mut() {
        clock.hour = options.as_ref().map_or(16.5, |options| options.start_hour);
        clock.day = 1;
    }
    *session = Session {
        attempts,
        last_capture: memory,
        ..default()
    };
    *inventory = Inventory::default();
    *progress = PuzzleProgress::default();
    if let Some(glass) = glass.as_deref_mut() {
        glass.synchronize_attempt(attempts);
    }
    rebuild_static_collisions_with_glass(&plan, &progress, &mut collision, glass.as_deref());
    if let Ok(mut p) = players.single_mut() {
        *p = Player::new(PLAYER_SPAWN);
        p.pitch = 0.25;
    }
    if let Ok(mut n) = neighbors.single_mut() {
        n.reset(memory);
    }
    for (mut item, mut tf, mut visibility) in &mut pickups {
        item.held = false;
        item.velocity = Vec3::ZERO;
        tf.translation = item.home;
        tf.rotation = Quat::IDENTITY;
        *visibility = Visibility::Inherited;
    }
    if memory.is_some() {
        session.tell("He remembers where you were caught. Try a different route.");
    }
}
fn animate_mechanisms(
    time: Res<Time>,
    progress: Res<PuzzleProgress>,
    session: Res<Session>,
    mut attempt: Local<u32>,
    mut rotors: Query<(&mut Windmill, &mut Transform)>,
    mut trains: Query<(&mut Train, &mut Transform), Without<Windmill>>,
) {
    if session.paused || session.in_scene || session.outcome != Outcome::Exploring {
        return;
    }
    let dt = time.delta_secs();
    let reset = *attempt != session.attempts;
    *attempt = session.attempts;
    for (mut rotor, mut tf) in &mut rotors {
        if reset {
            rotor.speed = 0.28;
            tf.rotation = Quat::IDENTITY;
        }
        let target = if progress.windmill_stopped { 0. } else { 0.28 };
        rotor.speed += (target - rotor.speed) * (1. - (-3. * dt).exp());
        tf.rotate_z(-dt * rotor.speed);
    }
    for (mut train, mut tf) in &mut trains {
        if reset {
            train.distance = 2.;
            train.speed = 0.;
            tf.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        }
        let target = if progress.train_running { 4. } else { 0. };
        train.speed += (target - train.speed) * (1. - (-2.5 * dt).exp());
        train.distance = (train.distance + dt * train.speed).rem_euclid(113.2);
        let (position, yaw) = train_pose(train.distance);
        tf.translation = position;
        tf.rotation = tf
            .rotation
            .slerp(Quat::from_rotation_y(yaw), 1. - (-8. * dt).exp());
    }
}
fn train_pose(distance: f32) -> (Vec3, f32) {
    let d = distance.rem_euclid(113.2);
    let (x, z, yaw) = if d < 33. {
        (-16.5 + d, 11.6, std::f32::consts::FRAC_PI_2)
    } else if d < 56.6 {
        (16.5, 11.6 - (d - 33.), std::f32::consts::PI)
    } else if d < 89.6 {
        (16.5 - (d - 56.6), -12., -std::f32::consts::FRAC_PI_2)
    } else {
        (-16.5, -12. + (d - 89.6), 0.)
    };
    (Vec3::new(x, 11.7, z), yaw)
}
fn sync_doors(
    time: Res<Time>,
    session: Res<Session>,
    progress: Res<PuzzleProgress>,
    art: Res<Art>,
    mut doors: Query<(
        &DoorVisual,
        &mut DoorMotion,
        &mut Transform,
        &mut Visibility,
    )>,
    mut lamps: Query<(&SwitchLamp, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    for (door, mut motion, mut tf, mut visible) in &mut doors {
        if motion.attempt != session.attempts {
            motion.amount = 0.;
            motion.attempt = session.attempts;
        }
        let open = match door {
            DoorVisual::Basement => progress.basement_open,
            DoorVisual::Board => progress.boards_removed,
            DoorVisual::Locked(kind) => kind.is_open(&progress),
        };
        if !session.paused && !session.in_scene {
            motion.amount +=
                (f32::from(open) - motion.amount) * (1. - (-9. * time.delta_secs()).exp());
        }
        *tf = motion.rest;
        *visible = Visibility::Inherited;
        if matches!(door, DoorVisual::Board) {
            tf.translation.y -= motion.amount * 1.6;
            tf.translation.z += motion.amount * 0.35;
            tf.rotate_z(motion.amount * 0.35);
            if motion.amount > 0.99 {
                *visible = Visibility::Hidden;
            }
        } else {
            tf.rotate_y(-motion.amount * 1.5);
        }
    }
    for (lamp, mut material) in &mut lamps {
        let off = if lamp.generator {
            progress.power_off
        } else {
            progress.windmill_stopped
        };
        material.0 = art.material(if off { Paint::Glow } else { Paint::Red });
    }
}

type FlashlightView = (With<Flashlight>, Without<GameCamera>);
fn sync_views(
    view: ViewState,
    run: RunState,
    players: Query<(&Player, Option<&MotionHistory>)>,
    mut cameras: Query<&mut Transform, With<GameCamera>>,
    mut flashlights: Query<(&mut Transform, &mut SpotLight), FlashlightView>,
    mut menu_time: Local<f32>,
) {
    let ViewState {
        time,
        fixed_time,
        screen,
        mut eye_smoothing,
    } = view;
    let RunState {
        options,
        mut session,
    } = run;
    if !session.paused && !session.in_scene {
        session.notice_for = (session.notice_for - time.delta_secs()).max(0.);
    }
    let Ok((p, history)) = players.single() else {
        return;
    };
    let rendered_pos =
        if session.paused || session.in_scene || session.outcome != Outcome::Exploring {
            p.pos
        } else {
            history.map_or(p.pos, |h| h.position(p.pos, fixed_time.overstep_fraction()))
        };
    let eye_height = eye_smoothing.offset(
        p.eye().y - p.pos.y,
        time.delta_secs(),
        session.attempts,
        session.paused || session.in_scene,
        options.reduced_motion,
    );
    let eye = rendered_pos + Vec3::Y * eye_height;
    if *screen != crate::ui::AppScreen::Gameplay {
        *menu_time += time.delta_secs();
    }
    for mut camera in &mut cameras {
        let transform = if let Some(view) = options.inspect {
            let (eye, target) = inspection_view(view);
            Transform::from_translation(eye).looking_at(target, Vec3::Y)
        } else if options.overview {
            Transform::from_xyz(-29., 16., 39.).looking_at(Vec3::new(-1., 14., -1.), Vec3::Y)
        } else if *screen != crate::ui::AppScreen::Gameplay {
            // A slow, quiet orbital establishing shot gives the title and
            // settings screens a living backdrop without moving the player.
            let phase = if options.reduced_motion {
                0.
            } else {
                *menu_time * 0.075
            };
            let eye = Vec3::new(
                -29. + phase.sin() * 2.2,
                16.5 + phase.cos() * 0.35,
                39. + phase.cos() * 1.7,
            );
            let target = Vec3::new(-1. + (phase * 0.5).sin() * 0.5, 13.5, -1.);
            Transform::from_translation(eye).looking_at(target, Vec3::Y)
        } else {
            Transform::from_translation(eye).looking_to(p.forward(), Vec3::Y)
        };
        camera.set_if_neq(transform);
    }
    for (mut tf, mut light) in &mut flashlights {
        tf.set_if_neq(
            Transform::from_translation(eye - Vec3::Y * 0.12).looking_to(p.forward(), Vec3::Y),
        );
        let intensity = if session.flashlight && (!options.overview || options.inspect.is_some()) {
            48_000.
        } else {
            0.
        };
        if light.intensity != intensity {
            light.intensity = intensity;
        }
    }
}

fn rebuild_collisions(
    plan: Res<HousePlan>,
    progress: Res<PuzzleProgress>,
    mut collision: ResMut<CollisionWorld>,
    pickups: Query<(Entity, &Pickup, &Transform, &Visibility)>,
    session: Res<Session>,
    mut glass: Option<ResMut<crate::glass::GlassState>>,
    mut glass_revision: Local<Option<(u32, u64)>>,
) {
    if let Some(glass) = glass.as_deref_mut() {
        glass.synchronize_attempt(session.attempts);
    }
    let revision = glass
        .as_ref()
        .map(|glass| (session.attempts, glass.revision()));
    if progress.is_changed() || collision.static_count == 0 || *glass_revision != revision {
        rebuild_static_collisions_with_glass(&plan, &progress, &mut collision, glass.as_deref());
    } else {
        // The authored geometry and keyed doors are stable across ordinary
        // fixed ticks. Keep that snapshot and replace the loose-prop entries.
        let static_count = collision.static_count;
        collision.solids.truncate(static_count);
        collision.loose_boxes.clear();
    }
    *glass_revision = revision;
    for (entity, item, tf, visibility) in &pickups {
        if item.kind.is_carryable() && !item.held && *visibility != Visibility::Hidden {
            let bounds = loose_bounds(item.kind, tf.translation, tf.rotation);
            collision.loose_boxes.push((entity, bounds));
            collision.solids.push(bounds);
        }
    }
}
pub(crate) fn rebuild_static_collisions(
    plan: &HousePlan,
    progress: &PuzzleProgress,
    collision: &mut CollisionWorld,
) {
    collision.solids.clear();
    collision.sight_transmitting.clear();
    collision.solids.extend_from_slice(&plan.colliders);
    collision
        .sight_transmitting
        .extend_from_slice(&plan.sight_transmitting);
    if !progress.basement_open {
        collision.solids.push(basement_collider());
    }
    for door in MysteryDoor::ALL {
        if !door.is_open(progress) {
            collision
                .solids
                .push(Aabb::from_center(door.center(), Vec3::new(2.25, 2.6, 0.22)));
        }
    }
    collision.static_count = collision.solids.len();
    collision.loose_boxes.clear();
}
/// Glass is optional for standalone fixtures. Save/load can append the same
/// overlay using glass::append_colliders(plan, snapshot, collision).
pub(crate) fn rebuild_static_collisions_with_glass(
    plan: &HousePlan,
    progress: &PuzzleProgress,
    collision: &mut CollisionWorld,
    glass: Option<&crate::glass::GlassState>,
) {
    rebuild_static_collisions(plan, progress, collision);
    if let Some(glass) = glass {
        glass.apply_colliders(collision);
    }
}
fn ladder_controls(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    progress: Res<PuzzleProgress>,
    collision: Res<CollisionWorld>,
    mut players: Query<&mut Player>,
    mut session: ResMut<Session>,
    mut sound: MessageWriter<SoundCue>,
) {
    if !progress.tower_open
        || session.paused
        || session.in_scene
        || session.outcome != Outcome::Exploring
        || !session.prompt.is_empty()
    {
        return;
    }
    let Ok(mut p) = players.single_mut() else {
        return;
    };
    let upper = p.pos.y > 20.;
    let target = Vec3::new(0.85, if upper { 22.5 } else { 19.2 }, -6.5);
    if can_interact(&p, target, &collision.solids) {
        session.prompt = if upper {
            "[E] Climb down the tower ladder"
        } else {
            "[E] Climb up to the windmill machinery"
        }
        .into();
        if take_use_input(&mut keys) {
            p.pos = tower_landing(!upper);
            p.vel = Vec3::ZERO;
            p.on_ground = false;
            session.tell(if upper {
                "Back in the roof garden."
            } else {
                "Listen to the dynamo. The windmill supplies power to the freezer below."
            });
            sound.write(SoundCue::Door);
        }
    }
}

pub(crate) fn camera_fov(options: &LaunchOptions) -> f32 {
    // The equipment inspection includes the real camera-relative hand rig.
    // Keep its gameplay framing so the open canopy and lighter fit on screen.
    if options.overview && !matches!(options.inspect, Some(Inspection::Equipment)) {
        60_f32
    } else {
        75_f32
    }
    .to_radians()
}

fn inspection_view(view: Inspection) -> (Vec3, Vec3) {
    match view {
        Inspection::Glass => (Vec3::new(-7.2, 2.2, 11.6), Vec3::new(-9., 1.7, 8.)),
        Inspection::Weather => (Vec3::new(-22., 5., -16.), Vec3::new(-43., 19., -39.)),
        Inspection::ServiceGarden => (Vec3::new(-21., 2.7, 10.8), Vec3::new(-29., 1.25, -5.)),
        Inspection::Garage => (Vec3::new(26.5, 2.6, 3.8), Vec3::new(28., 1.5, -8.8)),
        Inspection::Courtyard => (Vec3::new(-15., 3., -17.8), Vec3::new(0., 1.7, -28.)),
        Inspection::Equipment => (Vec3::new(-2., 1.65, 16.), Vec3::new(-2., 3., -2.)),
        Inspection::Basement => {
            let p = crate::basement::ROOMS[0].center();
            (
                p + Vec3::new(2.4, 1.8, 2.8),
                p + Vec3::new(-0.3, 1.15, -3.2),
            )
        }
        Inspection::BasementLab => {
            let p = crate::basement::ROOMS[9].center();
            (p + Vec3::new(2.9, 1.8, 2.8), p + Vec3::new(-0.5, 1.1, -1.5))
        }
        Inspection::BasementVault => {
            let p = crate::basement::ROOMS[10].center();
            (p + Vec3::new(2.9, 1.8, 2.8), p + Vec3::new(0., 1.15, 0.))
        }
        Inspection::Workshop => (Vec3::new(-4.5, 5.3, -3.7), Vec3::new(-8.5, 4.9, -7.)),
        Inspection::Archive => (Vec3::new(-7.2, 8.9, -5.5), Vec3::new(-9., 8.5, -7.6)),
        Inspection::Station => (Vec3::new(-5., 12.55, 5.8), TRAIN_SWITCH),
        // Look back through the upper gallery at its listening horns and dial.
        Inspection::Tower => (Vec3::new(1.95, 23.0, -6.65), Vec3::new(3.2, 22.9, -7.72)),
        Inspection::Kitchen => (Vec3::new(-3.6, 2.2, -5.5), Vec3::new(-5.8, 1.4, -9.)),
        Inspection::LivingRoom => (Vec3::new(-4., 2.0, 2.7), Vec3::new(-8., 1.4, 0.8)),
        Inspection::Bathroom => (Vec3::new(1., 5.65, -5.7), Vec3::new(4.1, 5.3, -8.)),
        Inspection::Gallery => (Vec3::new(-1.3, 9.05, -5.6), Vec3::new(-4.5, 8.6, -7.5)),
        Inspection::Neighbor => (
            NEIGHBOR_SPAWN + Vec3::new(2.1, 1.5, 3.6),
            NEIGHBOR_SPAWN + Vec3::Y * 1.25,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_controls_ignore_startup_mouse_and_keys_without_grabbing_or_pausing() {
        for mode in 0..6 {
            let mut options = LaunchOptions::default();
            match mode {
                0 => options.screenshot = Some("diagnostic.png".into()),
                1 => options.frames = Some(180),
                2 => options.inspect = Some(Inspection::Kitchen),
                3 => options.profile_encounter = Some("diagnostic.csv".into()),
                4 => options.overview = true,
                _ => options.menu_preview = true,
            }
            let mut app = App::new();
            app.insert_resource(options)
                .insert_resource(crate::ui::AppScreen::Gameplay)
                .init_resource::<Session>()
                .init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<AccumulatedMouseMotion>()
                .insert_resource(PlayerInput {
                    forward: 1.,
                    strafe: 1.,
                    jump: true,
                    run: true,
                    crouch: true,
                })
                .add_message::<AppExit>()
                .add_systems(Update, read_controls);
            let mut player = Player::new(PLAYER_SPAWN);
            player.yaw = 0.05;
            player.pitch = 0.25;
            let player = app.world_mut().spawn(player).id();
            let window = app
                .world_mut()
                .spawn((
                    Window {
                        focused: false,
                        ..default()
                    },
                    PrimaryWindow,
                    CursorOptions {
                        grab_mode: CursorGrabMode::Locked,
                        visible: false,
                        ..default()
                    },
                ))
                .id();
            app.world_mut()
                .resource_mut::<AccumulatedMouseMotion>()
                .delta = Vec2::new(32000., -24000.);
            for key in [
                KeyCode::KeyW,
                KeyCode::KeyD,
                KeyCode::Space,
                KeyCode::ShiftLeft,
                KeyCode::KeyC,
                KeyCode::KeyF,
                KeyCode::Escape,
                KeyCode::F10,
            ] {
                app.world_mut()
                    .resource_mut::<ButtonInput<KeyCode>>()
                    .press(key);
            }
            app.update();
            let player = app.world().get::<Player>(player).unwrap();
            assert_eq!(
                (player.yaw, player.pitch),
                (0.05, 0.25),
                "diagnostic {mode} consumed OS mouse motion"
            );
            let input = app.world().resource::<PlayerInput>();
            assert_eq!((input.forward, input.strafe), (0., 0.));
            assert!(!input.jump && !input.run && !input.crouch);
            let session = app.world().resource::<Session>();
            assert!(!session.paused && session.flashlight);
            let cursor = app.world().get::<CursorOptions>(window).unwrap();
            assert_eq!(cursor.grab_mode, CursorGrabMode::None);
            assert!(cursor.visible);
        }
    }

    fn aim(player: &mut Player, target: Vec3) {
        let direction = (target - player.eye()).normalize();
        player.yaw = (-direction.x).atan2(-direction.z);
        player.pitch = direction.y.asin();
    }

    fn loose_app(solids: &[Aabb]) -> (App, Entity) {
        let mut app = App::new();
        install_interactions(&mut app);
        app.init_resource::<Session>()
            .init_resource::<Inventory>()
            .init_resource::<PuzzleProgress>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(CollisionWorld {
                solids: solids.to_vec(),
                static_count: solids.len(),
                ..default()
            })
            .add_message::<SoundCue>()
            .add_systems(Update, interact.in_set(InteractionSet::Core));
        let player = app.world_mut().spawn(Player::new(Vec3::ZERO)).id();
        (app, player)
    }

    fn loose_item(app: &mut App, kind: ItemKind, position: Vec3, held: bool) -> Entity {
        let entity = app
            .world_mut()
            .spawn((
                Pickup {
                    kind,
                    home: position,
                    velocity: Vec3::ZERO,
                    held,
                },
                Transform::from_translation(position),
                Visibility::Inherited,
            ))
            .id();
        if held {
            app.world_mut().resource_mut::<Inventory>().carrying = Some(entity);
        }
        entity
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }

    fn flat_floor() -> Aabb {
        Aabb::from_center(Vec3::new(0., -0.25, 0.), Vec3::new(10., 0.5, 10.))
    }

    fn object_input_app(options: LaunchOptions) -> (App, Entity) {
        let (mut app, player) = loose_app(&[flat_floor()]);
        app.add_plugins(MinimalPlugins)
            .insert_resource(options)
            .insert_resource(Art::test_fixture())
            .init_resource::<HousePlan>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<Font>>()
            .add_message::<AppExit>()
            .add_systems(
                Startup,
                (|mut commands: Commands, art: Res<Art>, plan: Res<HousePlan>| {
                    let lamp = Piece {
                        name: "Lamp shade",
                        transform: Transform::from_xyz(80., 1.65, 0.),
                        paint: Paint::Cream,
                        shape: Shape::Box,
                    };
                    crate::props::spawn_piece(&mut commands, &art, &lamp, 0);
                    let panel = plan
                        .pieces
                        .iter()
                        .find(|piece| piece.name == "Hidden service panel")
                        .unwrap();
                    art.spawn(&mut commands, panel);
                })
                .in_set(GameSet::Setup),
            )
            .add_systems(Update, restart.after(interact).in_set(InteractionSet::Core))
            .add_plugins((
                crate::basement::BasementPlugin,
                crate::props::PropsPlugin,
                crate::secrets::SecretsPlugin,
            ));
        app.world_mut().spawn(Neighbor::default());
        app.update();
        (app, player)
    }

    #[test]
    fn diagnostic_keys_cannot_pick_up_release_use_fixtures_basement_or_secrets() {
        for mode in 0..7 {
            let interactive = mode == 6;
            let mut options = LaunchOptions {
                controls: true,
                showcase: true,
                ..default()
            };
            match mode {
                0 => options.screenshot = Some("diagnostic.png".into()),
                1 => options.frames = Some(180),
                2 => options.inspect = Some(Inspection::Kitchen),
                3 => options.profile_encounter = Some("diagnostic.csv".into()),
                4 => options.overview = true,
                5 => options.menu_preview = true,
                _ => {}
            }
            let (mut app, player) = object_input_app(options);
            let item = loose_item(&mut app, ItemKind::Bottle, Vec3::new(0., 1.65, -1.1), false);
            {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                for key in [
                    KeyCode::KeyE,
                    KeyCode::KeyF,
                    KeyCode::KeyH,
                    KeyCode::KeyR,
                    KeyCode::Tab,
                ] {
                    keys.press(key);
                }
                keys.press(KeyCode::ControlLeft);
                keys.release(KeyCode::ControlLeft);
            }
            app.update();
            if !interactive {
                let keys = app.world().resource::<ButtonInput<KeyCode>>();
                assert!(keys.get_pressed().next().is_none());
                assert!(keys.get_just_pressed().next().is_none());
                assert!(keys.get_just_released().next().is_none());
            }
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            assert_eq!(app.world().get::<Pickup>(item).unwrap().held, interactive);
            assert_eq!(
                app.world().resource::<Inventory>().carrying,
                interactive.then_some(item)
            );
            assert_eq!(app.world().resource::<UseInput>().0, interactive);
            assert!(app.world().resource::<Session>().prompt.contains("Pick up"));
            if !interactive {
                app.world_mut().get_mut::<Pickup>(item).unwrap().held = true;
                app.world_mut().resource_mut::<Inventory>().carrying = Some(item);
                aim(
                    &mut app.world_mut().get_mut::<Player>(player).unwrap(),
                    Vec3::new(0., 0., -1.5),
                );
                let before = *app.world().get::<Transform>(item).unwrap();
                let notice = app.world().resource::<Session>().notice.clone();
                for key in [KeyCode::KeyQ, KeyCode::KeyG, KeyCode::KeyV] {
                    press(&mut app, key);
                    assert_eq!(app.world().resource::<Inventory>().carrying, Some(item));
                    assert!(app.world().get::<Pickup>(item).unwrap().held);
                    assert_eq!(
                        app.world().get::<Pickup>(item).unwrap().velocity,
                        Vec3::ZERO
                    );
                    assert_eq!(*app.world().get::<Transform>(item).unwrap(), before);
                    assert_eq!(app.world().resource::<Session>().notice, notice);
                }
            }
            app.world_mut().despawn(item);
            app.world_mut().resource_mut::<Inventory>().carrying = None;

            let target = TRAIN_SWITCH + Vec3::Z * 0.7;
            interact_at(&mut app, target - Vec3::Y * 1.65 + Vec3::Z * 1.5, target);
            assert_eq!(
                app.world().resource::<PuzzleProgress>().train_running,
                interactive
            );
            assert!(app.world().resource::<Session>().prompt.contains("trolley"));

            let target = Vec3::new(80., 1.65, 0.12);
            interact_at(&mut app, target - Vec3::Y * 1.65 + Vec3::Z * 1.5, target);
            let mut props = app.world_mut().query::<&crate::props::InteractiveProp>();
            assert_eq!(props.single(app.world()).unwrap().active, !interactive);
            assert!(app.world().resource::<Session>().prompt.contains("lamp"));

            app.world_mut()
                .resource_mut::<PuzzleProgress>()
                .basement_open = true;
            let target = crate::basement::circuit_position(0);
            interact_at(&mut app, target - Vec3::Y * 1.65 + Vec3::Z * 1.5, target);
            assert_eq!(
                app.world()
                    .resource::<crate::basement::BasementProgress>()
                    .circuits[0],
                interactive
            );
            assert!(app.world().resource::<Session>().prompt.contains("circuit"));
            {
                let mut basement = app
                    .world_mut()
                    .resource_mut::<crate::basement::BasementProgress>();
                basement.map_known = true;
                basement.map_open = true;
            }
            press(&mut app, KeyCode::Tab);
            assert_eq!(
                app.world()
                    .resource::<crate::basement::BasementProgress>()
                    .map_open,
                !interactive
            );

            let room = crate::basement::ROOMS[8].center();
            interact_at(
                &mut app,
                room + Vec3::Z * 2.2,
                room + Vec3::new(0.5, 0.47, 3.535),
            );
            let secret = app.world().resource::<crate::secrets::SecretProgress>();
            assert_eq!(secret.dials, [u8::from(interactive), 0, 0]);
            assert_eq!(secret.discovered, interactive);
            assert!(
                app.world()
                    .resource::<Session>()
                    .prompt
                    .contains("pressure wheel")
            );

            app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught;
            press(&mut app, KeyCode::KeyR);
            assert_eq!(
                app.world().resource::<Session>().attempts,
                if interactive { 2 } else { 1 }
            );
            let options = app.world().resource::<LaunchOptions>();
            assert!(options.controls && options.showcase);
        }
    }

    #[test]
    fn diagnostic_isolation_preserves_authored_showcase_and_real_profile_retry() {
        let (mut app, _) = object_input_app(LaunchOptions {
            inspect: Some(Inspection::Basement),
            controls: true,
            showcase: true,
            ..default()
        });
        press(&mut app, KeyCode::Tab);
        let basement = app.world().resource::<crate::basement::BasementProgress>();
        assert_eq!(basement.circuits, [true; 3]);
        assert!(basement.map_known && basement.map_open);

        {
            let mut options = app.world_mut().resource_mut::<LaunchOptions>();
            options.inspect = None;
            options.profile_encounter = Some("diagnostic.csv".into());
        }
        app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught;
        press(&mut app, KeyCode::KeyR);
        assert_eq!(app.world().resource::<Session>().attempts, 1);
        app.init_resource::<crate::capture::RenderReadiness>()
            .add_plugins(crate::performance::EncounterProfilePlugin);
        app.update();
        assert_eq!(app.world().resource::<Session>().attempts, 2);
        assert!(app.world().resource::<Session>().outcome == Outcome::Exploring);
    }

    #[test]
    fn grab_selects_the_closest_reticle_hit_and_immediately_removes_its_collision() {
        let (mut app, _) = loose_app(&[]);
        let far = loose_item(&mut app, ItemKind::Box, Vec3::new(0., 1.65, -2.2), false);
        let near = loose_item(&mut app, ItemKind::Bottle, Vec3::new(0., 1.65, -1.1), false);
        let side = loose_item(&mut app, ItemKind::Ball, Vec3::new(0.7, 1.65, -0.8), false);
        press(&mut app, KeyCode::KeyE);
        assert_eq!(app.world().resource::<Inventory>().carrying, Some(near));
        assert!(app.world().get::<Pickup>(near).unwrap().held);
        assert!(!app.world().get::<Pickup>(far).unwrap().held);
        let collision = app.world().resource::<CollisionWorld>();
        assert!(
            !collision
                .loose_boxes
                .iter()
                .any(|(entity, _)| *entity == near)
        );
        assert!(
            collision
                .loose_boxes
                .iter()
                .any(|(entity, _)| *entity == side)
        );
        assert_eq!(collision.solids.len(), 2);
    }

    #[test]
    fn grab_cannot_reach_through_a_thin_wall() {
        let wall = Aabb::from_center(Vec3::new(0., 1.5, -0.7), Vec3::new(3., 3., 0.04));
        let (mut app, _) = loose_app(&[wall]);
        let item = loose_item(&mut app, ItemKind::Bottle, Vec3::new(0., 1.65, -1.2), false);
        press(&mut app, KeyCode::KeyE);
        assert!(app.world().resource::<Inventory>().carrying.is_none());
        assert!(!app.world().get::<Pickup>(item).unwrap().held);
        assert!(app.world().resource::<Session>().prompt.is_empty());
    }

    #[test]
    fn careful_place_releases_at_rest_and_boxes_stack_with_full_support() {
        let (mut app, player) = loose_app(&[flat_floor()]);
        let lower = loose_item(&mut app, ItemKind::Box, Vec3::new(0., 1.3, -0.9), true);
        aim(
            &mut app.world_mut().get_mut::<Player>(player).unwrap(),
            Vec3::new(0., 0., -1.5),
        );
        press(&mut app, KeyCode::KeyV);
        assert!(app.world().resource::<Inventory>().carrying.is_none());
        let lower_pos = app.world().get::<Transform>(lower).unwrap().translation;
        assert!((lower_pos.y - 0.32 - PLACE_GAP).abs() < 0.0001);
        assert!(!app.world().get::<Pickup>(lower).unwrap().held);
        assert_eq!(
            app.world().get::<Pickup>(lower).unwrap().velocity,
            Vec3::ZERO
        );
        let upper = loose_item(&mut app, ItemKind::Box, Vec3::new(0., 1.4, -0.9), true);
        aim(
            &mut app.world_mut().get_mut::<Player>(player).unwrap(),
            lower_pos + Vec3::Y * 0.32,
        );
        press(&mut app, KeyCode::KeyV);
        assert!(app.world().resource::<Inventory>().carrying.is_none());
        let mut position = app.world().get::<Transform>(upper).unwrap().translation;
        assert!((position.y - lower_pos.y - 0.64 - PLACE_GAP).abs() < 0.0001);
        let placed = position;
        let mut velocity = Vec3::ZERO;
        let mut rotation = Quat::IDENTITY;
        for _ in 0..120 {
            step_loose_body(
                ItemKind::Box,
                &mut position,
                &mut rotation,
                &mut velocity,
                1. / 60.,
                &[flat_floor(), Pickup::box_bounds_at(lower_pos)],
            );
        }
        assert_eq!(position, placed);
        assert_eq!(velocity, Vec3::ZERO);
    }

    #[test]
    fn invalid_edge_and_wall_placements_preserve_the_held_item() {
        let table = Aabb::from_center(Vec3::new(0., 0.4, -1.5), Vec3::new(0.8, 0.8, 0.8));
        let (mut app, player) = loose_app(&[flat_floor(), table]);
        let held = loose_item(&mut app, ItemKind::Box, Vec3::new(0., 1.3, -0.8), true);
        let before = *app.world().get::<Transform>(held).unwrap();
        aim(
            &mut app.world_mut().get_mut::<Player>(player).unwrap(),
            Vec3::new(0.35, 0.8, -1.5),
        );
        press(&mut app, KeyCode::KeyV);
        assert_eq!(app.world().resource::<Inventory>().carrying, Some(held));
        assert_eq!(*app.world().get::<Transform>(held).unwrap(), before);
        assert!(app.world().get::<Pickup>(held).unwrap().held);
        assert!(app.world().resource::<Session>().notice.contains("support"));
        let wall = Aabb::from_center(Vec3::new(0., 1.5, -1.), Vec3::new(3., 3., 0.04));
        {
            let mut collision = app.world_mut().resource_mut::<CollisionWorld>();
            collision.solids.push(wall);
            collision.static_count += 1;
        }
        aim(
            &mut app.world_mut().get_mut::<Player>(player).unwrap(),
            Vec3::new(0., 0.8, -1.5),
        );
        press(&mut app, KeyCode::KeyV);
        assert_eq!(app.world().resource::<Inventory>().carrying, Some(held));
        assert_eq!(*app.world().get::<Transform>(held).unwrap(), before);
        assert!(app.world().resource::<Session>().notice.contains("wall"));
    }

    #[test]
    fn careful_place_can_lift_a_box_over_a_clear_table_edge() {
        let table = Aabb::from_center(Vec3::new(0., 0.54, -2.), Vec3::new(2., 1.08, 1.2));
        let mut player = Player::new(Vec3::ZERO);
        aim(&mut player, Vec3::new(0., 1.08, -2.));
        let held = Vec3::new(0., 1.22, -1.07);
        let placed = careful_placement(
            &player,
            ItemKind::Box,
            held,
            Quat::IDENTITY,
            &[flat_floor(), table],
            &[player.aabb()],
        )
        .expect("lift over the table edge");
        assert!((placed.y - 1.08 - 0.32 - PLACE_GAP).abs() < 0.0001);
        assert!(!Pickup::box_bounds_at(placed).overlaps(&table));
    }

    #[test]
    fn placement_checks_the_whole_objects_path_and_player_clearance() {
        let mut player = Player::new(Vec3::ZERO);
        aim(&mut player, Vec3::new(0., 0., -1.6));
        let held = Vec3::new(0.7, 1.3, -0.6);
        let post = Aabb::from_center(Vec3::new(0.35, 0.8, -1.2), Vec3::new(0.08, 1.6, 0.08));
        assert!(
            careful_placement(
                &player,
                ItemKind::Box,
                held,
                Quat::IDENTITY,
                &[flat_floor()],
                &[player.aabb()]
            )
            .is_ok()
        );
        assert!(
            careful_placement(
                &player,
                ItemKind::Box,
                held,
                Quat::IDENTITY,
                &[flat_floor(), post],
                &[player.aabb()]
            )
            .is_err()
        );
        aim(&mut player, Vec3::new(0., 0., -0.15));
        assert!(
            careful_placement(
                &player,
                ItemKind::Box,
                held,
                Quat::IDENTITY,
                &[flat_floor()],
                &[player.aabb()]
            )
            .is_err()
        );
    }

    #[test]
    fn drop_and_throw_reject_player_penetration_and_releasing_through_walls() {
        let (mut app, player) = loose_app(&[]);
        let held = loose_item(&mut app, ItemKind::Ball, Vec3::new(0., 1.4, -0.1), true);
        press(&mut app, KeyCode::KeyQ);
        assert_eq!(app.world().resource::<Inventory>().carrying, Some(held));
        app.world_mut()
            .get_mut::<Transform>(held)
            .unwrap()
            .translation = Vec3::new(0., 1.4, -1.);
        {
            let mut collision = app.world_mut().resource_mut::<CollisionWorld>();
            collision.solids.push(Aabb::from_center(
                Vec3::new(0., 1.5, -0.6),
                Vec3::new(3., 3., 0.04),
            ));
            collision.static_count = 1;
        }
        press(&mut app, KeyCode::KeyG);
        assert_eq!(app.world().resource::<Inventory>().carrying, Some(held));
        assert_eq!(
            app.world().get::<Pickup>(held).unwrap().velocity,
            Vec3::ZERO
        );
        app.world_mut()
            .get_mut::<Transform>(held)
            .unwrap()
            .translation = Vec3::new(1.4, 1.4, 0.);
        press(&mut app, KeyCode::KeyG);
        assert!(app.world().resource::<Inventory>().carrying.is_none());
        let pickup = app.world().get::<Pickup>(held).unwrap();
        assert!(!pickup.held && pickup.velocity.z < -15.);
        assert!(
            !pickup
                .bounds_at(app.world().get::<Transform>(held).unwrap().translation)
                .overlaps(&app.world().get::<Player>(player).unwrap().aabb())
        );
        let dropped = Vec3::new(-1.4, 1.4, 0.);
        let bottle = loose_item(&mut app, ItemKind::Bottle, dropped, true);
        press(&mut app, KeyCode::KeyQ);
        assert!(app.world().resource::<Inventory>().carrying.is_none());
        assert_eq!(
            app.world().get::<Pickup>(bottle).unwrap().velocity,
            Vec3::ZERO
        );
        assert_eq!(
            app.world().get::<Transform>(bottle).unwrap().translation,
            dropped
        );
    }

    #[test]
    fn carrying_sweeps_the_full_bounds_without_tunneling_through_a_thin_wall() {
        let wall = Aabb::from_center(Vec3::new(0., 1.5, -1.2), Vec3::new(3., 3., 0.02));
        let from = Vec3::new(0., 1.3, -0.4);
        let position = unobstructed_carry_position(
            ItemKind::Box,
            from,
            Vec3::new(0., 1.3, -5.),
            Quat::IDENTITY,
            &[wall],
        );
        assert!(position.z < from.z && position.z > -0.88);
        assert!(!Pickup::box_bounds_at(position).overlaps(&wall));
    }

    #[test]
    fn footprint_support_covers_seams_but_rejects_an_interior_hole() {
        let bounds = Aabb::from_center(Vec3::new(0., 0.324, 0.), ItemKind::Box.size());
        let left = Aabb {
            min: Vec3::new(-1., -0.2, -1.),
            max: Vec3::new(0., 0., 1.),
        };
        let right = Aabb {
            min: Vec3::new(0., -0.2, -1.),
            max: Vec3::new(1., 0., 1.),
        };
        assert!(footprint_supported(&bounds, &[left, right]));
        let mut left_with_gap = left;
        left_with_gap.max.x = -0.04;
        let mut right_with_gap = right;
        right_with_gap.min.x = 0.04;
        assert!(!footprint_supported(
            &bounds,
            &[left_with_gap, right_with_gap]
        ));
    }

    #[test]
    fn small_bottle_passes_a_gap_that_blocks_a_box_and_ball() {
        let solids = [
            Aabb {
                min: Vec3::new(-2., -1., -3.),
                max: Vec3::new(-0.17, 3., -0.5),
            },
            Aabb {
                min: Vec3::new(0.17, -1., -3.),
                max: Vec3::new(2., 3., -0.5),
            },
        ];
        for kind in [
            ItemKind::Bottle,
            ItemKind::Box,
            ItemKind::Ball,
            ItemKind::WateringCan,
        ] {
            let mut position = Vec3::new(0., 1., -0.05);
            let mut velocity = Vec3::new(0., 0., -12.);
            let mut rotation = Quat::IDENTITY;
            step_loose_body(
                kind,
                &mut position,
                &mut rotation,
                &mut velocity,
                0.1,
                &solids,
            );
            if kind == ItemKind::Bottle {
                assert!(position.z < -1.);
            } else {
                assert!(
                    position.z > -0.5,
                    "{kind:?} tunneled into the gap: {position:?}"
                );
            }
            assert!(!solids.iter().any(|solid| prop_overlaps(
                kind,
                position,
                Quat::IDENTITY,
                solid
            )));
        }
    }

    #[test]
    fn ball_has_spherical_corner_collision_and_a_stronger_rebound_than_a_box() {
        let corner = Aabb {
            min: Vec3::splat(-1.),
            max: Vec3::ZERO,
        };
        let grazing = Vec3::new(0.16, 0.16, 0.);
        assert!(!prop_overlaps(
            ItemKind::Ball,
            grazing,
            Quat::IDENTITY,
            &corner
        ));
        assert!(prop_overlaps(
            ItemKind::Box,
            grazing,
            Quat::IDENTITY,
            &corner
        ));
        let wall = Aabb::from_center(Vec3::new(1., 1., 0.), Vec3::new(0.04, 6., 6.));
        for kind in [ItemKind::Ball, ItemKind::Box] {
            let mut position = Vec3::Y;
            let mut velocity = Vec3::X * 12.;
            let mut rotation = Quat::IDENTITY;
            let impact = step_loose_body(
                kind,
                &mut position,
                &mut rotation,
                &mut velocity,
                0.1,
                &[wall],
            );
            assert!(impact >= 12.);
            assert!(velocity.x < 0.);
            if kind == ItemKind::Ball {
                assert!(velocity.x < -8.);
            } else {
                assert!(velocity.x > -2.);
            }
            assert!(!prop_overlaps(kind, position, Quat::IDENTITY, &wall));
        }
    }

    #[test]
    fn real_move_player_uses_open_equipment_state_and_works_without_the_resource() {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .init_resource::<CollisionWorld>()
            .init_resource::<LaunchOptions>()
            .init_resource::<Session>()
            .init_resource::<Inventory>()
            .init_resource::<PlayerInput>()
            .add_message::<SoundCue>()
            .add_systems(Update, move_player);
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(1. / 60.));
        app.world_mut().resource_mut::<Inventory>().umbrella = true;
        app.world_mut().resource_mut::<PlayerInput>().run = true;
        let mut body = Player::new(Vec3::Y * 20.);
        body.vel.y = -12.;
        let player = app.world_mut().spawn(body).id();
        app.update();
        let after_normal = app.world().get::<Player>(player).unwrap().pos.y;
        assert!(
            20. - after_normal > 0.2,
            "Shift must not deploy an absent umbrella state"
        );
        app.init_resource::<crate::equipment::EquipmentState>();
        app.world_mut()
            .resource_mut::<crate::equipment::EquipmentState>()
            .umbrella_open = true;
        app.world_mut().resource_mut::<PlayerInput>().run = false;
        app.update();
        let after_glide = app.world().get::<Player>(player).unwrap().pos.y;
        assert!((after_normal - after_glide - 0.05).abs() < 0.00001);
        assert_eq!(app.world().get::<Player>(player).unwrap().vel.y, -3.);
        app.world_mut()
            .resource_mut::<crate::equipment::EquipmentState>()
            .umbrella_open = false;
        app.update();
        assert!(after_glide - app.world().get::<Player>(player).unwrap().pos.y > 0.05);
        app.world_mut()
            .resource_mut::<crate::equipment::EquipmentState>()
            .umbrella_open = true;
        for in_scene in [false, true] {
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                session.paused = !in_scene;
                session.in_scene = in_scene;
            }
            let before = app.world().get::<Player>(player).unwrap().pos;
            let speed = app.world().get::<Player>(player).unwrap().vel;
            app.update();
            let body = app.world().get::<Player>(player).unwrap();
            assert_eq!(body.pos, before);
            assert_eq!(body.vel, speed);
        }
    }

    #[test]
    fn pause_and_scenes_freeze_loose_actions() {
        for in_scene in [false, true] {
            let (mut app, _) = loose_app(&[flat_floor()]);
            let held = loose_item(&mut app, ItemKind::Box, Vec3::new(0., 1.3, -1.), true);
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                session.paused = !in_scene;
                session.in_scene = in_scene;
            }
            for key in [KeyCode::KeyV, KeyCode::KeyQ, KeyCode::KeyG] {
                press(&mut app, key);
            }
            assert_eq!(app.world().resource::<Inventory>().carrying, Some(held));
            assert!(app.world().get::<Pickup>(held).unwrap().held);
            assert_eq!(
                app.world().get::<Pickup>(held).unwrap().velocity,
                Vec3::ZERO
            );
        }
    }

    #[test]
    fn actual_g_throw_breaks_a_real_pane_before_the_same_tick_solver_and_retry_restores_it() {
        let plan = HousePlan::default();
        let glass = crate::glass::GlassState::from_plan(&plan);
        let pane = *glass
            .panes()
            .iter()
            .find(|pane| {
                let center = (pane.bounds.min + pane.bounds.max) * 0.5;
                (center.x + 9.).abs() < 0.01 && center.y < 3.
            })
            .unwrap();
        let center = (pane.bounds.min + pane.bounds.max) * 0.5;
        let mut app = App::new();
        app.insert_resource(plan)
            .insert_resource(glass)
            .init_resource::<CollisionWorld>()
            .init_resource::<Session>()
            .init_resource::<Inventory>()
            .init_resource::<PuzzleProgress>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time<Fixed>>()
            .add_message::<SoundCue>()
            .add_systems(
                Update,
                (rebuild_collisions, interact, move_pickups, restart).chain(),
            );
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(0.1));
        app.world_mut()
            .spawn(Player::new(center + Vec3::Z * 2.1 - Vec3::Y * 1.65));
        let mut neighbor = Neighbor::default();
        neighbor.body.pos = Vec3::new(-10.5, FLOOR_Y, 11.);
        let neighbor = app.world_mut().spawn(neighbor).id();
        let ball = loose_item(&mut app, ItemKind::Ball, center + Vec3::Z * 0.8, true);
        press(&mut app, KeyCode::KeyG);
        assert!(
            app.world()
                .resource::<crate::glass::GlassState>()
                .is_broken(pane.id)
        );
        assert!(
            !app.world()
                .resource::<CollisionWorld>()
                .solids
                .contains(&pane.bounds)
        );
        assert!(
            app.world().get::<Transform>(ball).unwrap().translation.z < pane.bounds.min.z - 0.3,
            "solver bounced on the collider that was just shattered"
        );
        assert_eq!(
            app.world().get::<Neighbor>(neighbor).unwrap().state,
            AlertState::Investigate
        );
        let cues: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<SoundCue>>()
            .drain()
            .collect();
        assert_eq!(
            cues.iter()
                .filter(|cue| matches!(cue, SoundCue::Glass(_)))
                .count(),
            1
        );
        app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught;
        press(&mut app, KeyCode::KeyR);
        assert!(
            !app.world()
                .resource::<crate::glass::GlassState>()
                .is_broken(pane.id)
        );
        assert!(
            app.world()
                .resource::<CollisionWorld>()
                .solids
                .contains(&pane.bounds)
        );
    }

    #[test]
    fn exposed_gust_is_finite_bounded_and_blocked_by_an_authored_roof() {
        let roof = Aabb::from_center(Vec3::Y * 3., Vec3::new(8., 0.2, 8.));
        assert_eq!(exposed_gust(Vec3::X * 5., Vec3::Y, &[roof]), Vec3::ZERO);
        let outdoors = exposed_gust(Vec3::X * 1000., Vec3::new(10., 1., 0.), &[roof]);
        assert_eq!(outdoors, Vec3::X * 12.);
        assert_eq!(
            exposed_gust(Vec3::splat(f32::NAN), Vec3::ZERO, &[]),
            Vec3::ZERO
        );
        assert_eq!(
            exposed_gust(Vec3::ONE, Vec3::splat(f32::INFINITY), &[]),
            Vec3::ZERO
        );
    }

    #[test]
    fn real_movement_and_careful_placement_emit_the_new_cues_once_at_action_edges() {
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .init_resource::<LaunchOptions>()
            .init_resource::<Session>()
            .init_resource::<Inventory>()
            .init_resource::<PlayerInput>()
            .insert_resource(CollisionWorld {
                solids: vec![flat_floor()],
                static_count: 1,
                ..default()
            })
            .add_message::<SoundCue>()
            .add_systems(Update, move_player);
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(1. / 60.));
        let mut player = Player::new(Vec3::ZERO);
        player.on_ground = true;
        app.world_mut().spawn(player);
        app.world_mut().resource_mut::<PlayerInput>().jump = true;
        let (mut jumps, mut landings) = (0, 0);
        for _ in 0..180 {
            app.update();
            for cue in app.world_mut().resource_mut::<Messages<SoundCue>>().drain() {
                match cue {
                    SoundCue::Jump(_) => jumps += 1,
                    SoundCue::Land(_, _) => landings += 1,
                    SoundCue::Impact(_) => panic!("landing emitted the legacy impact as well"),
                    _ => {}
                }
            }
        }
        assert_eq!((jumps, landings), (1, 1));
        let (mut app, player) = loose_app(&[flat_floor()]);
        loose_item(&mut app, ItemKind::Box, Vec3::new(0., 1.3, -0.9), true);
        aim(
            &mut app.world_mut().get_mut::<Player>(player).unwrap(),
            Vec3::new(0., 0., -1.5),
        );
        press(&mut app, KeyCode::KeyV);
        press(&mut app, KeyCode::KeyV);
        let cues: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<SoundCue>>()
            .drain()
            .collect();
        assert_eq!(
            cues.iter()
                .filter(|cue| matches!(cue, SoundCue::Place(_)))
                .count(),
            1
        );
    }

    #[test]
    fn loose_impact_alerts_the_neighbor_and_pause_freezes_the_same_physics() {
        let wall = Aabb::from_center(Vec3::new(1., 1., 0.), Vec3::new(0.04, 4., 4.));
        let mut app = App::new();
        app.init_resource::<Time<Fixed>>()
            .init_resource::<Session>()
            .insert_resource(CollisionWorld {
                solids: vec![wall],
                static_count: 1,
                ..default()
            })
            .add_message::<SoundCue>()
            .add_systems(Update, move_pickups);
        app.world_mut()
            .resource_mut::<Time<Fixed>>()
            .advance_by(std::time::Duration::from_secs_f32(0.1));
        app.world_mut().spawn(Player::new(Vec3::new(0., 0., 5.)));
        let mut neighbor = Neighbor::default();
        neighbor.body.pos = Vec3::new(-3., 0., 0.);
        let neighbor = app.world_mut().spawn(neighbor).id();
        let item = loose_item(&mut app, ItemKind::Box, Vec3::Y, false);
        app.world_mut().get_mut::<Pickup>(item).unwrap().velocity = Vec3::X * 12.;
        app.update();
        let neighbor = app.world().get::<Neighbor>(neighbor).unwrap();
        assert_eq!(neighbor.state, AlertState::Investigate);
        assert!(
            neighbor
                .target
                .distance(app.world().get::<Transform>(item).unwrap().translation)
                < 0.001
        );
        let before = *app.world().get::<Transform>(item).unwrap();
        let velocity = app.world().get::<Pickup>(item).unwrap().velocity;
        for in_scene in [false, true] {
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                session.paused = !in_scene;
                session.in_scene = in_scene;
            }
            app.update();
            assert_eq!(*app.world().get::<Transform>(item).unwrap(), before);
            assert_eq!(app.world().get::<Pickup>(item).unwrap().velocity, velocity);
        }
    }

    #[test]
    fn a_new_game_clears_capture_memory_and_clock_while_retry_preserves_them() {
        let memory = Vec3::new(-5., FLOOR_Y, 2.);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<HousePlan>()
            .init_resource::<CollisionWorld>()
            .init_resource::<Inventory>()
            .init_resource::<PuzzleProgress>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<RetryRequested>()
            .insert_resource(NewGameRequested(true))
            .insert_resource(LaunchOptions::default())
            .insert_resource(crate::atmosphere::WorldClock {
                hour: 23.,
                day: 4,
                ..default()
            })
            .insert_resource(Session {
                outcome: Outcome::Caught,
                last_capture: Some(memory),
                ..default()
            })
            .add_systems(Update, restart);
        app.world_mut().spawn(Player::new(memory));
        app.world_mut().spawn(Neighbor::default());
        app.update();
        assert_eq!(app.world().resource::<Session>().last_capture, None);
        assert!(!app.world().resource::<Session>().paused);
        assert_eq!(
            app.world().resource::<crate::atmosphere::WorldClock>().day,
            1
        );
        assert_eq!(
            app.world().resource::<crate::atmosphere::WorldClock>().hour,
            16.5
        );
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.outcome = Outcome::Caught;
            session.last_capture = Some(memory);
        }
        app.world_mut().resource_mut::<RetryRequested>().0 = true;
        app.world_mut()
            .resource_mut::<crate::atmosphere::WorldClock>()
            .hour = 22.;
        app.update();
        assert_eq!(app.world().resource::<Session>().last_capture, Some(memory));
        assert_eq!(
            app.world().resource::<crate::atmosphere::WorldClock>().hour,
            22.
        );
        assert!(!app.world().resource::<RetryRequested>().0);
    }

    #[test]
    fn retry_rebuilds_a_consistent_collision_snapshot_before_another_render_frame() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<HousePlan>()
            .init_resource::<CollisionWorld>()
            .init_resource::<Session>()
            .init_resource::<Inventory>()
            .init_resource::<PuzzleProgress>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<SoundCue>()
            .add_systems(Update, (interact, restart).chain());
        app.world_mut().spawn(Player::new(PLAYER_SPAWN));
        app.world_mut().spawn(Neighbor::default());
        app.world_mut().spawn((
            Pickup {
                kind: ItemKind::BlueKey,
                home: Vec3::new(-4.85, 1.1, 5.55),
                velocity: Vec3::ZERO,
                held: false,
            },
            Transform::from_xyz(-4.85, 1.1, 5.55),
            Visibility::Inherited,
        ));
        let plan = HousePlan::default();
        rebuild_static_collisions(
            &plan,
            &PuzzleProgress::default(),
            &mut app.world_mut().resource_mut::<CollisionWorld>(),
        );
        for _ in 0..32 {
            app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught;
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyR);
            app.update();
            let collision = app.world().resource::<CollisionWorld>();
            assert_eq!(collision.static_count, collision.solids.len());
            assert_eq!(collision.static_count, plan.colliders.len() + 4);
            assert!(collision.loose_boxes.is_empty());
            for door in MysteryDoor::ALL {
                assert!(collision.solids.contains(&Aabb::from_center(
                    door.center(),
                    Vec3::new(2.25, 2.6, 0.22)
                )));
            }
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            // No physics system is installed: this is the previously crashing
            // high-frame-rate gap between R and the next FixedUpdate.
            app.update();
        }
        assert_eq!(app.world().resource::<Session>().attempts, 33);
    }
    #[test]
    fn trolley_path_closes_without_corner_jumps() {
        for boundary in [0., 33., 56.6, 89.6, 113.2] {
            let a = train_pose(boundary - 0.001).0;
            let b = train_pose(boundary + 0.001).0;
            assert!(a.distance(b) < 0.003, "jump at {boundary}: {a:?} to {b:?}");
        }
    }
    fn puzzle_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<HousePlan>()
            .init_resource::<CollisionWorld>()
            .init_resource::<Session>()
            .init_resource::<Inventory>()
            .init_resource::<PuzzleProgress>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<SoundCue>()
            .add_systems(
                Update,
                (rebuild_collisions, interact, ladder_controls).chain(),
            );
        app.world_mut().spawn(Player::new(PLAYER_SPAWN));
        for (kind, pos) in [
            (ItemKind::BlueKey, Vec3::new(-4.85, 1.1, 5.55)),
            (ItemKind::Crowbar, Vec3::new(-8., 4.85, -6.9)),
            (ItemKind::GreenKey, Vec3::new(-8., 8.3, -7.4)),
            (ItemKind::RedKey, Vec3::new(-10.4, 15.4, -8.6)),
        ] {
            app.world_mut().spawn((
                Pickup {
                    kind,
                    home: pos,
                    velocity: Vec3::ZERO,
                    held: false,
                },
                Transform::from_translation(pos),
                Visibility::Inherited,
            ));
        }
        app
    }
    fn interact_at(app: &mut App, feet: Vec3, target: Vec3) {
        let mut query = app.world_mut().query::<&mut Player>();
        {
            let mut p = query.single_mut(app.world_mut()).expect("one test player");
            p.pos = feet;
            p.vel = Vec3::ZERO;
            let direction = (target - p.eye()).normalize();
            p.yaw = (-direction.x).atan2(-direction.z);
            p.pitch = direction.y.asin();
        }
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(KeyCode::KeyE);
        }
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }
    #[test]
    fn real_ecs_interactions_complete_all_keys_tower_and_basement() {
        let mut app = puzzle_app();
        interact_at(
            &mut app,
            Vec3::new(-4.85, FLOOR_Y, 7.2),
            Vec3::new(-4.85, 1.1, 5.55),
        );
        assert!(app.world().resource::<Inventory>().blue_key);
        interact_at(
            &mut app,
            Vec3::new(-8., 3.72, -5.2),
            Vec3::new(-8., 4.85, -6.9),
        );
        assert!(app.world().resource::<Inventory>().crowbar);
        interact_at(
            &mut app,
            Vec3::new(-8., 7.32, -2.5),
            MysteryDoor::Archive.center() + Vec3::Z * 0.5,
        );
        assert!(app.world().resource::<PuzzleProgress>().archive_open);
        interact_at(
            &mut app,
            Vec3::new(-8., 7.32, -5.8),
            Vec3::new(-8., 8.3, -7.4),
        );
        assert!(app.world().resource::<Inventory>().green_key);
        interact_at(
            &mut app,
            Vec3::new(-8., 14.52, -2.5),
            MysteryDoor::Greenhouse.center() + Vec3::Z * 0.5,
        );
        assert!(app.world().resource::<PuzzleProgress>().greenhouse_open);
        interact_at(
            &mut app,
            Vec3::new(-10.4, 14.52, -7.),
            Vec3::new(-10.4, 15.4, -8.6),
        );
        assert!(app.world().resource::<Inventory>().red_key);
        interact_at(
            &mut app,
            Vec3::new(2., 18.12, -2.),
            MysteryDoor::Tower.center() + Vec3::Z * 0.5,
        );
        assert!(app.world().resource::<PuzzleProgress>().tower_open);
        interact_at(
            &mut app,
            Vec3::new(2., 18.12, -5.2),
            Vec3::new(0.85, 19.2, -6.5),
        );
        {
            let mut q = app.world_mut().query::<&Player>();
            assert!((q.single(app.world()).expect("player").pos.y - 21.72).abs() < 0.01);
        }
        interact_at(
            &mut app,
            tower_landing(true),
            WINDMILL_SWITCH + Vec3::Z * 0.5,
        );
        assert!(app.world().resource::<PuzzleProgress>().windmill_stopped);
        interact_at(
            &mut app,
            Vec3::new(-8., 14.52, -5.8),
            GENERATOR + Vec3::Z * 0.85,
        );
        assert!(app.world().resource::<PuzzleProgress>().power_off);
        interact_at(&mut app, Vec3::new(-8.8, FLOOR_Y, -6.8), FREEZER + Vec3::Z);
        assert!(app.world().resource::<Inventory>().keycard);
        for _ in 0..2 {
            interact_at(
                &mut app,
                Vec3::new(-8., FLOOR_Y, -3.3),
                BASEMENT_DOOR + Vec3::Z * 0.45,
            );
        }
        assert!(app.world().resource::<PuzzleProgress>().basement_open);
        assert!(app.world().resource::<Session>().outcome == Outcome::Exploring);
    }
    #[test]
    fn opening_a_keyed_door_removes_its_collision_on_the_next_tick() {
        let mut app = puzzle_app();
        app.update();
        let center = MysteryDoor::Archive.center();
        assert!(!line_of_sight(
            center + Vec3::Z,
            center - Vec3::Z,
            &app.world().resource::<CollisionWorld>().solids
        ));
        app.world_mut().resource_mut::<Inventory>().blue_key = true;
        interact_at(&mut app, Vec3::new(-8., 7.32, -2.5), center + Vec3::Z * 0.5);
        app.update();
        assert!(line_of_sight(
            center + Vec3::Z,
            center - Vec3::Z,
            &app.world().resource::<CollisionWorld>().solids
        ));
    }
    #[test]
    fn interactions_cannot_reach_through_walls() {
        let p = Player::new(Vec3::ZERO);
        let target = p.eye() - Vec3::Z * 2.;
        assert!(can_interact(&p, target, &[]));
        let wall = Aabb::from_center(p.eye() - Vec3::Z, Vec3::new(3., 3., 0.2));
        assert!(!can_interact(&p, target, &[wall]));
        assert!(!can_interact(&p, p.eye() + Vec3::Z, &[]));
    }

    #[test]
    fn authored_mechanism_fronts_have_clear_standing_approaches_and_real_ecs_actions() {
        let mut app = puzzle_app();
        {
            let mut progress = app.world_mut().resource_mut::<PuzzleProgress>();
            progress.archive_open = true;
            progress.greenhouse_open = true;
            progress.tower_open = true;
        }
        app.update();
        for (id, feet, target) in [
            (0, tower_landing(true), WINDMILL_SWITCH + Vec3::Z * 0.5),
            (
                1,
                Vec3::new(-8., FLOOR_Y + STOREY * 4., -5.8),
                GENERATOR + Vec3::Z * 0.85,
            ),
            // The old centered approach floats over the basement stair hole
            // (x -9.2..-6.8). Reach the front from the intact western kitchen lane.
            (
                2,
                Vec3::new(-9.85, FLOOR_Y + 0.002, -6.65),
                FREEZER + Vec3::Z,
            ),
            (
                3,
                Vec3::new(TRAIN_SWITCH.x, FLOOR_Y + STOREY * 3., 5.),
                TRAIN_SWITCH + Vec3::Z * 0.7,
            ),
        ] {
            let mut player = Player::new(feet);
            aim(&mut player, target);
            let collision = app.world().resource::<CollisionWorld>();
            assert!(
                !collision
                    .solids
                    .iter()
                    .any(|solid| player.aabb().overlaps(solid)),
                "mechanism {id} approach intersects authored geometry"
            );
            let support = Aabb::from_center(feet - Vec3::Y * 0.01, Vec3::new(0.5, 0.03, 0.5));
            assert!(
                collision.solids.iter().any(|solid| support.overlaps(solid)),
                "mechanism {id} approach has no floor"
            );
            assert!(
                can_interact(&player, target, &collision.solids),
                "mechanism {id} is occluded by real HousePlan colliders"
            );
            interact_at(&mut app, feet, target);
            let progress = app.world().resource::<PuzzleProgress>();
            assert!(
                match id {
                    0 => progress.windmill_stopped,
                    1 => progress.power_off,
                    2 => app.world().resource::<Inventory>().keycard,
                    _ => progress.train_running,
                },
                "mechanism {id} did not respond to E"
            );
        }
    }
}
