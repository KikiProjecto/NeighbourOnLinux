//! Original wrist-mounted equipment built entirely from shared procedural art.
//!
//! U operates the left-hand umbrella; L operates the right-hand pocket lighter.
//! Both can be held together. A loose carried prop owns both hands: picking one
//! up closes/extinguishes and stows both tools, including the umbrella's glide.
//! Saves restore the two public flags with `restore(..., session.attempts)`.
use crate::{
    LaunchOptions,
    audio::SoundCue,
    avatar::{self, AvatarHand, AvatarMesh, AvatarSet},
    game::{Art, GameSet, Outcome, Session},
    items::Inventory,
    player::Player,
    ui::AppScreen,
    world::{Paint, Shape},
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    ecs::system::SystemParam,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
    transform::TransformSystems,
};
use std::f32::consts::{PI, TAU};

const OPEN_SECONDS: f32 = 0.42;
const LID_SECONDS: f32 = 0.24;
const DRAW_SECONDS: f32 = 0.18;
const SPARK_SECONDS: f32 = 0.11;
const IGNITE_SECONDS: f32 = 0.07;
const RIBS: usize = 10;
const HUB: Vec3 = Vec3::new(0., 1.10, -0.32);
const SOCKET: Vec3 = Vec3::new(0., -0.008, -0.108);

pub struct EquipmentPlugin;

/// Ordering hooks for integrations that restore state or inspect its visuals.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EquipmentSet {
    Controls,
    Presentation,
}

impl Plugin for EquipmentPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EquipmentState>()
            .add_message::<SoundCue>()
            .add_systems(Startup, stage_showcase.after(GameSet::Setup))
            .add_systems(
                PreUpdate,
                equipment_controls
                    .after(GameSet::Controls)
                    .in_set(EquipmentSet::Controls),
            )
            .add_systems(
                PostUpdate,
                (advance_equipment, spawn_equipment, animate_equipment)
                    .chain()
                    .after(AvatarSet::Spawn)
                    .before(AvatarSet::Animate)
                    .before(TransformSystems::Propagate)
                    .in_set(EquipmentSet::Presentation),
            )
            .add_systems(Last, report_equipment_capture);
    }
}

#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub struct EquipmentState {
    pub umbrella_open: bool,
    pub lighter_on: bool,
    attempt: Option<u32>,
    umbrella_fold: f32,
    lighter_lid: f32,
    umbrella_hold: f32,
    lighter_hold: f32,
    ignition_age: f32,
    phase: f32,
}

impl EquipmentState {
    /// Restore authoritative flags and bind the loaded attempt without replaying
    /// ignition or mistaking a load for a retry. The caller validates ownership.
    pub fn restore(&mut self, umbrella_open: bool, lighter_on: bool, attempt: u32) {
        *self = Self {
            umbrella_open,
            lighter_on,
            attempt: Some(attempt),
            umbrella_fold: f32::from(umbrella_open),
            lighter_lid: f32::from(lighter_on),
            umbrella_hold: f32::from(umbrella_open),
            lighter_hold: f32::from(lighter_on),
            ignition_age: if lighter_on { SPARK_SECONDS } else { 0. },
            ..default()
        };
    }

    /// Bind flags already assigned by a loader to its new session attempt.
    pub fn bind_attempt(&mut self, attempt: u32) {
        self.restore(self.umbrella_open, self.lighter_on, attempt);
    }

    fn synchronize_attempt(&mut self, attempt: u32) -> bool {
        match self.attempt {
            None => {
                self.bind_attempt(attempt);
                true
            }
            Some(previous) if previous != attempt => {
                *self = Self {
                    attempt: Some(attempt),
                    ..default()
                };
                true
            }
            _ => false,
        }
    }

    fn reconcile(&mut self, inventory: &Inventory) {
        let hands_free = inventory.carrying.is_none();
        self.umbrella_open &= inventory.umbrella && hands_free;
        self.lighter_on &= inventory.lighter && hands_free;
        // Stowed tools begin folded when drawn again. This also prevents a
        // partly open canopy crossing the aim during a quick pickup/drop.
        if !inventory.umbrella || !hands_free {
            self.umbrella_hold = 0.;
            self.umbrella_fold = 0.;
        }
        if !inventory.lighter || !hands_free {
            self.lighter_hold = 0.;
            self.lighter_lid = 0.;
            self.ignition_age = 0.;
        }
    }

    fn advance(&mut self, dt: f32, reduced_motion: bool, inventory: &Inventory) {
        let dt = bounded(dt, 0., 0.05);
        if dt == 0. {
            return;
        }
        let hands_free = inventory.carrying.is_none();
        let umbrella_target = f32::from(inventory.umbrella && hands_free);
        let lighter_target = f32::from(inventory.lighter && hands_free);
        if reduced_motion {
            self.umbrella_fold = f32::from(self.umbrella_open);
            self.lighter_lid = f32::from(self.lighter_on);
            self.umbrella_hold = umbrella_target;
            self.lighter_hold = lighter_target;
            self.ignition_age = if self.lighter_on { SPARK_SECONDS } else { 0. };
            self.phase = 0.;
            return;
        }
        self.umbrella_fold = approach(
            self.umbrella_fold,
            f32::from(self.umbrella_open),
            dt / OPEN_SECONDS,
        );
        self.lighter_lid = approach(
            self.lighter_lid,
            f32::from(self.lighter_on),
            dt / LID_SECONDS,
        );
        self.umbrella_hold = approach(self.umbrella_hold, umbrella_target, dt / DRAW_SECONDS);
        self.lighter_hold = approach(self.lighter_hold, lighter_target, dt / DRAW_SECONDS);
        self.ignition_age = if self.lighter_on && self.lighter_lid >= 0.8 {
            (self.ignition_age + dt).min(SPARK_SECONDS)
        } else {
            0.
        };
        self.phase = (self.phase + dt * 7.).rem_euclid(TAU);
    }

    pub(crate) fn grip(&self, side: f32) -> EquipmentGrip {
        if side < 0. {
            EquipmentGrip {
                amount: self.umbrella_hold,
                open: self.umbrella_fold,
                strike: 0.,
            }
        } else {
            let strike = if self.sparking() {
                (self.ignition_age / SPARK_SECONDS * PI).sin()
            } else {
                0.
            };
            EquipmentGrip {
                amount: self.lighter_hold,
                open: self.lighter_lid,
                strike,
            }
        }
    }

    fn sparking(&self) -> bool {
        self.lighter_on
            && self.lighter_lid >= 0.8
            && self.ignition_age > 0.
            && self.ignition_age < SPARK_SECONDS
    }

    fn burning(&self) -> bool {
        self.lighter_on && self.lighter_lid >= 0.8 && self.ignition_age >= IGNITE_SECONDS
    }

    fn flicker(&self, reduced_motion: bool) -> f32 {
        if reduced_motion {
            1.
        } else {
            1. + self.phase.sin() * 0.035 + (self.phase * 3.).sin() * 0.018
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct EquipmentGrip {
    pub(crate) amount: f32,
    pub(crate) open: f32,
    pub(crate) strike: f32,
}

fn bounded(value: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        0.
    }
}

fn approach(current: f32, target: f32, step: f32) -> f32 {
    let current = bounded(current, 0., 1.);
    current + (target - current).clamp(-step, step)
}

fn stage_showcase(
    options: Res<LaunchOptions>,
    session: Res<Session>,
    mut inventory: ResMut<Inventory>,
    mut state: ResMut<EquipmentState>,
) {
    // A normal interactive --showcase never grants gameplay items. Diagnostic
    // inspection/overview still obey visibility policy; Equipment is the sole
    // inspection exception. Diagnostic runs already bypass save persistence.
    if options.showcase && !options.interactive() {
        inventory.umbrella = true;
        inventory.lighter = true;
        state.restore(true, true, session.attempts);
    }
}

fn equipment_controls(
    options: Res<LaunchOptions>,
    screen: Res<AppScreen>,
    keys: Res<ButtonInput<KeyCode>>,
    inventory: Res<Inventory>,
    mut session: ResMut<Session>,
    mut state: ResMut<EquipmentState>,
    mut sound: MessageWriter<SoundCue>,
) {
    let changed_attempt = state.synchronize_attempt(session.attempts);
    state.reconcile(&inventory);
    if changed_attempt
        || !options.interactive()
        || *screen != AppScreen::Gameplay
        || session.paused
        || session.in_scene
        || session.outcome != Outcome::Exploring
    {
        return;
    }
    let umbrella = keys.just_pressed(KeyCode::KeyU);
    let lighter = keys.just_pressed(KeyCode::KeyL);
    if inventory.carrying.is_some() {
        if umbrella || lighter {
            session.tell("Your hands are full. Drop or throw the object before using equipment.");
        }
        return;
    }
    if umbrella {
        if inventory.umbrella {
            state.umbrella_open = !state.umbrella_open;
            sound.write(SoundCue::Umbrella);
        } else {
            session.tell("Find an umbrella before opening it.");
        }
    }
    if lighter {
        if inventory.lighter {
            state.lighter_on = !state.lighter_on;
            sound.write(SoundCue::Lighter(state.lighter_on));
        } else {
            session.tell("Find a pocket lighter before lighting it.");
        }
    }
}

#[derive(SystemParam)]
struct EquipmentView<'w> {
    time: Res<'w, Time>,
    options: Res<'w, LaunchOptions>,
    screen: Res<'w, AppScreen>,
    session: Res<'w, Session>,
    inventory: Res<'w, Inventory>,
}

fn advance_equipment(view: EquipmentView, mut state: ResMut<EquipmentState>) {
    // Restarts, pickups, scene entry and save restores can happen after controls.
    state.synchronize_attempt(view.session.attempts);
    state.reconcile(&view.inventory);
    if !view.session.paused && avatar::visible(*view.screen, &view.options, &view.session) {
        state.advance(
            view.time.delta_secs(),
            view.options.reduced_motion,
            &view.inventory,
        );
    }
}

#[derive(Component)]
struct EquipmentAttached;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum EquipmentRoot {
    Umbrella,
    Lighter,
}

#[derive(Component)]
struct EquipmentMesh {
    #[cfg(test)]
    shape: Shape,
}

#[derive(Component, Clone, Copy, Debug)]
enum EquipmentPart {
    Canopy,
    Rib(usize),
    Brace(usize),
    Hem(usize),
    Runner,
    Lid,
    Striker,
    Flame(bool),
    Spark(usize),
    Light,
}

fn part(
    commands: &mut Commands,
    art: &Art,
    parent: Entity,
    position: Vec3,
    size: Vec3,
    paint: Paint,
    shape: Shape,
) -> Entity {
    let entity = art.child(commands, parent, position, size, paint, shape);
    commands.entity(entity).insert((
        EquipmentMesh {
            #[cfg(test)]
            shape,
        },
        Visibility::Inherited,
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
    entity
}

fn segment(from: Vec3, to: Vec3, radius: f32) -> Transform {
    let delta = to - from;
    let length = delta.length().max(0.0001);
    Transform::from_translation((from + to) * 0.5)
        .with_rotation(Quat::from_rotation_arc(Vec3::Y, delta / length))
        .with_scale(Vec3::new(radius, length, radius))
}

fn beam(
    commands: &mut Commands,
    art: &Art,
    parent: Entity,
    from: Vec3,
    to: Vec3,
    radius: f32,
    paint: Paint,
) {
    let entity = part(
        commands,
        art,
        parent,
        Vec3::ZERO,
        Vec3::ONE,
        paint,
        Shape::Cylinder,
    );
    commands.entity(entity).insert(segment(from, to, radius));
}

fn spawn_equipment(
    mut commands: Commands,
    art: Res<Art>,
    hands: Query<(Entity, &AvatarHand), Without<EquipmentAttached>>,
) {
    for (hand, socket) in &hands {
        let kind = if socket.side < 0. {
            EquipmentRoot::Umbrella
        } else {
            EquipmentRoot::Lighter
        };
        let root = commands
            .spawn((
                Name::new(match kind {
                    EquipmentRoot::Umbrella => "Equipment / original folding rainpost umbrella",
                    EquipmentRoot::Lighter => "Equipment / original brass pocket lighter",
                }),
                kind,
                Transform::from_translation(SOCKET),
                Visibility::Hidden,
            ))
            .id();
        commands.entity(hand).add_child(root);
        commands.entity(hand).insert(EquipmentAttached);
        match kind {
            EquipmentRoot::Umbrella => spawn_umbrella(&mut commands, &art, root),
            EquipmentRoot::Lighter => spawn_lighter(&mut commands, &art, root),
        }
    }
}

fn spawn_umbrella(commands: &mut Commands, art: &Art, root: Entity) {
    beam(
        commands,
        art,
        root,
        Vec3::new(0., -0.08, 0.),
        HUB + Vec3::Y * 0.045,
        0.006,
        Paint::Metal,
    );
    part(
        commands,
        art,
        root,
        Vec3::new(0., -0.025, 0.),
        Vec3::new(0.016, 0.15, 0.016),
        Paint::DarkWood,
        Shape::Cylinder,
    );
    // A curved wooden J handle, not a floating shaft or a world pickup mesh.
    for i in 0..12 {
        let point = |step: usize| {
            let angle = PI + step as f32 / 12. * PI;
            Vec3::new(
                0.038 + angle.cos() * 0.038,
                -0.095 + angle.sin() * 0.038,
                0.,
            )
        };
        beam(
            commands,
            art,
            root,
            point(i),
            point(i + 1),
            0.013,
            Paint::DarkWood,
        );
    }
    beam(
        commands,
        art,
        root,
        Vec3::new(0.076, -0.095, 0.),
        Vec3::new(0.076, -0.06, 0.),
        0.013,
        Paint::DarkWood,
    );
    part(
        commands,
        art,
        root,
        HUB + Vec3::Y * 0.02,
        Vec3::new(0.018, 0.055, 0.018),
        Paint::Metal,
        Shape::Cone,
    );
    let canopy = part(
        commands,
        art,
        root,
        HUB,
        Vec3::ONE,
        Paint::Teal,
        Shape::Cone,
    );
    commands.entity(canopy).insert(EquipmentPart::Canopy);
    let runner = part(
        commands,
        art,
        root,
        Vec3::ZERO,
        Vec3::ONE,
        Paint::Cream,
        Shape::Cylinder,
    );
    commands.entity(runner).insert(EquipmentPart::Runner);
    for i in 0..RIBS {
        for (role, paint, shape) in [
            (EquipmentPart::Rib(i), Paint::Metal, Shape::Cylinder),
            (EquipmentPart::Brace(i), Paint::Metal, Shape::Cylinder),
            (
                EquipmentPart::Hem(i),
                if i % 2 == 0 {
                    Paint::Cream
                } else {
                    Paint::Blue
                },
                Shape::Cylinder,
            ),
        ] {
            let entity = part(commands, art, root, Vec3::ZERO, Vec3::ONE, paint, shape);
            commands.entity(entity).insert(role);
        }
    }
}

fn spawn_lighter(commands: &mut Commands, art: &Art, root: Entity) {
    part(
        commands,
        art,
        root,
        Vec3::ZERO,
        Vec3::new(0.08, 0.13, 0.037),
        Paint::Yellow,
        Shape::Box,
    );
    part(
        commands,
        art,
        root,
        Vec3::new(0., -0.007, 0.020),
        Vec3::new(0.055, 0.085, 0.005),
        Paint::Teal,
        Shape::Box,
    );
    part(
        commands,
        art,
        root,
        Vec3::new(0., 0.008, 0.024),
        Vec3::new(0.025, 0.008, 0.003),
        Paint::Cream,
        Shape::Box,
    );
    part(
        commands,
        art,
        root,
        Vec3::new(-0.013, 0.071, 0.),
        Vec3::new(0.032, 0.022, 0.026),
        Paint::Metal,
        Shape::Box,
    );
    part(
        commands,
        art,
        root,
        Vec3::new(-0.013, 0.086, 0.),
        Vec3::new(0.005, 0.012, 0.005),
        Paint::Black,
        Shape::Cylinder,
    );
    for x in [-0.024, -0.014, -0.004] {
        part(
            commands,
            art,
            root,
            Vec3::new(x, 0.074, 0.014),
            Vec3::splat(0.003),
            Paint::Black,
            Shape::Sphere,
        );
    }
    let lid = commands
        .spawn((
            Name::new("Lighter / hinged lid"),
            EquipmentPart::Lid,
            Transform::from_xyz(0.04, 0.066, 0.),
            Visibility::Inherited,
        ))
        .id();
    commands.entity(root).add_child(lid);
    part(
        commands,
        art,
        lid,
        Vec3::new(-0.04, 0.018, 0.),
        Vec3::new(0.082, 0.036, 0.040),
        Paint::Yellow,
        Shape::Box,
    );
    part(
        commands,
        art,
        lid,
        Vec3::new(-0.04, 0.001, 0.),
        Vec3::new(0.069, 0.004, 0.029),
        Paint::Black,
        Shape::Box,
    );
    let wheel = part(
        commands,
        art,
        root,
        Vec3::ZERO,
        Vec3::ONE,
        Paint::Metal,
        Shape::Cylinder,
    );
    commands.entity(wheel).insert(EquipmentPart::Striker);
    for inner in [false, true] {
        let flame = part(
            commands,
            art,
            root,
            Vec3::ZERO,
            Vec3::ONE,
            if inner { Paint::Glow } else { Paint::Orange },
            Shape::Cone,
        );
        commands.entity(flame).insert(EquipmentPart::Flame(inner));
    }
    for i in 0..5 {
        let spark = part(
            commands,
            art,
            root,
            Vec3::ZERO,
            Vec3::ONE,
            Paint::Glow,
            Shape::Box,
        );
        commands.entity(spark).insert(EquipmentPart::Spark(i));
    }
    let light = commands
        .spawn((
            Name::new("Lighter / warm flame light"),
            EquipmentPart::Light,
            PointLight {
                color: Color::srgb(1., 0.54, 0.20),
                intensity: 0.,
                range: 4.5,
                radius: 0.018,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(-0.013, 0.14, 0.035),
            Visibility::Inherited,
        ))
        .id();
    commands.entity(root).add_child(light);
}

fn canopy_dimensions(open: f32) -> (f32, f32) {
    // Smoothstep flattens the fabric as the runner spreads the hinged ribs.
    let open = open * open * (3. - 2. * open);
    (0.045 + open * 0.635, 0.72 - open * 0.48)
}

fn rim(index: usize, radius: f32, drop: f32) -> Vec3 {
    let angle = index as f32 / RIBS as f32 * TAU;
    HUB + Vec3::new(angle.cos() * radius, -drop, angle.sin() * radius)
}

fn part_transform(part: EquipmentPart, state: &EquipmentState, reduced_motion: bool) -> Transform {
    let (radius, drop) = canopy_dimensions(state.umbrella_fold);
    let runner_y = 0.28 + state.umbrella_fold * 0.33;
    let runner = Vec3::new(0., runner_y, HUB.z * runner_y / HUB.y);
    match part {
        EquipmentPart::Canopy => Transform::from_translation(HUB - Vec3::Y * drop * 0.5)
            .with_scale(Vec3::new(radius, drop, radius)),
        EquipmentPart::Rib(i) => segment(
            HUB - Vec3::Y * 0.008,
            rim(i, radius, drop) - Vec3::Y * 0.008,
            0.004,
        ),
        EquipmentPart::Brace(i) => segment(
            runner,
            HUB.lerp(rim(i, radius, drop), 0.57) - Vec3::Y * 0.015,
            0.003,
        ),
        EquipmentPart::Hem(i) => segment(rim(i, radius, drop), rim(i + 1, radius, drop), 0.009),
        EquipmentPart::Runner => {
            Transform::from_translation(runner).with_scale(Vec3::new(0.017, 0.035, 0.017))
        }
        EquipmentPart::Lid => Transform::from_xyz(0.04, 0.066, 0.)
            .with_rotation(Quat::from_rotation_z(-state.lighter_lid * 2.25)),
        EquipmentPart::Striker => Transform::from_xyz(0.023, 0.079, 0.)
            .with_rotation(
                Quat::from_rotation_z(PI * 0.5)
                    * Quat::from_rotation_y(state.grip(1.).strike * 1.8),
            )
            .with_scale(Vec3::new(0.013, 0.016, 0.013)),
        EquipmentPart::Flame(inner) => {
            let flicker = state.flicker(reduced_motion);
            let height = if inner { 0.045 } else { 0.072 } * flicker;
            let radius = if inner { 0.010 } else { 0.016 };
            // Bring the emissive core toward the viewer so the opaque amber
            // shell cannot completely enclose and hide the brighter flame.
            Transform::from_xyz(-0.013, 0.094 + height * 0.5, if inner { 0.012 } else { 0. })
                .with_rotation(Quat::from_rotation_z(if reduced_motion {
                    0.
                } else {
                    state.phase.sin() * 0.035
                }))
                .with_scale(Vec3::new(radius, height, radius))
        }
        EquipmentPart::Spark(i) => {
            let age = bounded(state.ignition_age / SPARK_SECONDS, 0., 1.);
            let angle = (i as f32 * 0.62) + 0.35;
            Transform::from_xyz(
                0.023 + angle.cos() * age * 0.04,
                0.09 + angle.sin() * age * 0.06 - age * age * 0.02,
                0.012 + i as f32 * 0.002,
            )
            .with_rotation(Quat::from_rotation_z(-angle))
            .with_scale(Vec3::new(0.002, 0.012 * (1. - age) + 0.001, 0.002))
        }
        EquipmentPart::Light => Transform::from_xyz(-0.013, 0.14, 0.035),
    }
}

type EquipmentVisual<'a> = (
    Option<&'a EquipmentRoot>,
    Option<&'a EquipmentPart>,
    &'a mut Transform,
    &'a mut Visibility,
    Option<&'a mut PointLight>,
);
type EquipmentVisualFilter = Or<(With<EquipmentRoot>, With<EquipmentPart>)>;

fn animate_equipment(
    view: EquipmentView,
    state: Res<EquipmentState>,
    players: Query<&Player>,
    mut visuals: Query<EquipmentVisual, EquipmentVisualFilter>,
) {
    let show = avatar::visible(*view.screen, &view.options, &view.session)
        && players.single().is_ok_and(|player| player.pos.is_finite())
        && view.inventory.carrying.is_none();
    for (root, part, mut transform, mut visibility, light) in &mut visuals {
        if let Some(root) = root {
            let (owned, hold) = match root {
                EquipmentRoot::Umbrella => (view.inventory.umbrella, state.umbrella_hold),
                EquipmentRoot::Lighter => (view.inventory.lighter, state.lighter_hold),
            };
            visibility.set_if_neq(if show && owned && hold > 0. {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
            if !view.session.paused && show {
                transform.set_if_neq(Transform::from_translation(
                    SOCKET - Vec3::Y * (1. - hold) * 0.12,
                ));
            }
        }
        if let Some(part) = part {
            let visible = match part {
                EquipmentPart::Flame(_) => state.burning(),
                EquipmentPart::Spark(_) => state.sparking() && !view.options.reduced_motion,
                _ => true,
            };
            visibility.set_if_neq(if visible {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
            if !view.session.paused && show {
                transform.set_if_neq(part_transform(*part, &state, view.options.reduced_motion));
            }
        }
        if let Some(mut light) = light {
            let intensity = if show && view.inventory.lighter && state.burning() {
                85. * state.flicker(view.options.reduced_motion)
            } else {
                0.
            };
            if light.intensity != intensity {
                light.intensity = intensity;
            }
        }
    }
}

/// A single report for the explicitly requested equipment inspection. It runs
/// after real transform/visibility propagation so native captures can verify
/// extraction, rather than just reporting the inventory's ownership flags.
#[derive(SystemParam)]
struct EquipmentCaptureView<'w> {
    options: Res<'w, LaunchOptions>,
    screen: Res<'w, AppScreen>,
    session: Res<'w, Session>,
}

// Count authored meshes even when a headless app has no visibility pipeline.
type CaptureVisibility<'a> = (Option<&'a InheritedVisibility>, Option<&'a ViewVisibility>);

fn report_equipment_capture(
    view: EquipmentCaptureView,
    state: Res<EquipmentState>,
    players: Query<&Player>,
    hands: Query<CaptureVisibility, With<AvatarMesh>>,
    tools: Query<CaptureVisibility, With<EquipmentMesh>>,
    mut frame: Local<u8>,
) {
    if !matches!(view.options.inspect, Some(crate::Inspection::Equipment)) || *frame >= 8 {
        return;
    }
    *frame += 1;
    if *frame != 8 {
        return;
    }
    let hand_count = hands
        .iter()
        .filter(|(inherited, view)| {
            inherited.is_some_and(|inherited| inherited.get())
                && view.is_some_and(|view| view.get())
        })
        .count();
    let tool_count = tools
        .iter()
        .filter(|(inherited, view)| {
            inherited.is_some_and(|inherited| inherited.get())
                && view.is_some_and(|view| view.get())
        })
        .count();
    info!(
        "Equipment capture: screen={:?}, scene={}, paused={}, player={}, umbrella={}, lighter={}, rendered_hands={hand_count}/{}, rendered_tools={tool_count}/{}",
        *view.screen,
        view.session.in_scene,
        view.session.paused,
        players.single().is_ok_and(|player| player.pos.is_finite()),
        state.umbrella_open,
        state.lighter_on,
        hands.iter().count(),
        tools.iter().count(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Inspection, avatar::AvatarPlugin, game::GameCamera};
    use bevy::{
        asset::AssetPlugin,
        camera::{CameraPlugin, visibility::VisibleEntities},
        mesh::MeshPlugin,
        time::TimeUpdateStrategy,
    };
    use std::{any::TypeId, time::Duration};

    #[test]
    fn capture_report_runs_without_time_inventory_or_render_plugins() {
        let mut app = App::new();
        app.insert_resource(LaunchOptions {
            inspect: Some(Inspection::Equipment),
            ..default()
        })
        .insert_resource(AppScreen::Gameplay)
        .init_resource::<Session>()
        .init_resource::<EquipmentState>()
        .add_systems(Update, report_equipment_capture);
        app.world_mut().spawn(AvatarMesh);
        app.world_mut().spawn(EquipmentMesh { shape: Shape::Box });
        for _ in 0..9 {
            app.update();
        }
        assert_eq!(
            app.world_mut()
                .query_filtered::<CaptureVisibility, With<EquipmentMesh>>()
                .iter(app.world())
                .count(),
            1
        );
    }

    fn equipment_app(options: LaunchOptions) -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            AssetPlugin::default(),
            MeshPlugin,
            CameraPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
            1. / 60.,
        )))
        .insert_resource(options)
        .insert_resource(AppScreen::Gameplay)
        .insert_resource(Art::test_fixture())
        .init_resource::<Session>()
        .init_resource::<Inventory>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_plugins((AvatarPlugin, EquipmentPlugin));
        let mut player = Player::new(Vec3::ZERO);
        player.on_ground = true;
        let player = app.world_mut().spawn(player).id();
        let camera = app
            .world_mut()
            .spawn((
                GameCamera,
                Camera3d::default(),
                Projection::Perspective(PerspectiveProjection {
                    fov: 75_f32.to_radians(),
                    aspect_ratio: 16. / 9.,
                    ..default()
                }),
                Transform::from_xyz(8., 2., 4.),
            ))
            .id();
        app.update();
        app.update();
        (app, player, camera)
    }

    fn own_tools(app: &mut App) {
        let mut inventory = app.world_mut().resource_mut::<Inventory>();
        inventory.umbrella = true;
        inventory.lighter = true;
    }

    fn press(app: &mut App, keys: &[KeyCode]) {
        {
            let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            input.reset_all();
            for key in keys {
                input.press(*key);
            }
        }
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
    }

    fn settle(app: &mut App) {
        for _ in 0..40 {
            app.update();
        }
    }

    fn flags(app: &App) -> (bool, bool) {
        let state = app.world().resource::<EquipmentState>();
        (state.umbrella_open, state.lighter_on)
    }

    fn light(app: &mut App) -> PointLight {
        *app.world_mut()
            .query_filtered::<&PointLight, With<EquipmentPart>>()
            .single(app.world())
            .unwrap()
    }

    fn roots(app: &mut App) -> Vec<(EquipmentRoot, Visibility)> {
        app.world_mut()
            .query::<(&EquipmentRoot, &Visibility)>()
            .iter(app.world())
            .map(|(root, visibility)| (*root, *visibility))
            .collect()
    }

    fn snapshot(app: &mut App) -> Vec<(Entity, Transform)> {
        app.world_mut()
            .query_filtered::<(Entity, &Transform), Or<(
                With<EquipmentPart>, With<EquipmentRoot>, With<AvatarHand>,
            )>>()
            .iter(app.world())
            .map(|(entity, transform)| (entity, *transform))
            .collect()
    }

    fn render_candidates(app: &mut App, camera: Entity, hands: bool) -> Vec<Entity> {
        let visible = app
            .world()
            .get::<VisibleEntities>(camera)
            .unwrap()
            .get(TypeId::of::<Mesh3d>())
            .to_vec();
        app.world_mut()
            .query::<(
                Entity,
                Option<&AvatarMesh>,
                Option<&EquipmentMesh>,
                &InheritedVisibility,
                &ViewVisibility,
            )>()
            .iter(app.world())
            .filter_map(|(entity, hand, tool, inherited, view)| {
                let selected = if hands {
                    hand.is_some()
                } else {
                    tool.is_some()
                };
                (selected && inherited.get() && view.get() && visible.contains(&entity))
                    .then_some(entity)
            })
            .collect()
    }

    #[test]
    fn actual_camera_transform_and_visibility_pipeline_extracts_hands_and_both_tools() {
        // Exercise the real CLI path: --view also enables overview framing.
        // Hand-built options without that flag previously missed the native
        // capture's entirely hidden hand and tool hierarchy.
        let (options, _) = crate::parse_args(
            [
                "--view",
                "equipment",
                "--showcase",
                "--screenshot",
                "equipment.png",
                "--time",
                "21",
                "--quiet",
            ]
            .into_iter()
            .map(String::from),
        )
        .unwrap();
        assert!(options.overview);
        let capture_fov = crate::game::camera_fov(&options);
        assert_eq!(capture_fov, 75_f32.to_radians());
        let (mut app, player, camera) = equipment_app(options);
        if let Projection::Perspective(projection) =
            &mut *app.world_mut().get_mut::<Projection>(camera).unwrap()
        {
            projection.fov = capture_fov;
        }
        let camera_pose =
            Transform::from_xyz(-2., 1.65, 16.).looking_at(Vec3::new(-2., 3., -2.), Vec3::Y);
        *app.world_mut().get_mut::<Transform>(camera).unwrap() = camera_pose;
        app.world_mut().get_mut::<Player>(player).unwrap().pos = Vec3::new(-2., 0., 16.);
        // An active camera can itself be hidden as an entity. The view model
        // owns its screen gate and must still be extracted for that camera.
        *app.world_mut().get_mut::<Visibility>(camera).unwrap() = Visibility::Hidden;
        settle(&mut app);
        let hands = render_candidates(&mut app, camera, true);
        let tools = render_candidates(&mut app, camera, false);
        assert!(
            hands.len() >= 20,
            "hands must reach the camera's render list"
        );
        assert!(
            tools.len() >= 40,
            "both procedural tools must reach the render list"
        );
        assert_eq!(flags(&app), (true, true));
        assert!(light(&mut app).intensity > 0.);

        let clip_from_world = app
            .world()
            .get::<Projection>(camera)
            .unwrap()
            .get_clip_from_view()
            * app
                .world()
                .get::<GlobalTransform>(camera)
                .unwrap()
                .affine()
                .inverse();
        let on_screen = |position: Vec3| {
            let clip = clip_from_world * position.extend(1.);
            clip.w > 0.1 && (clip.x / clip.w).abs() < 1. && (clip.y / clip.w).abs() < 1.
        };
        assert!(hands.iter().any(|entity| {
            on_screen(
                app.world()
                    .get::<GlobalTransform>(*entity)
                    .unwrap()
                    .translation(),
            )
        }));
        let (mut canopy, mut body, mut flame) = (false, false, false);
        for (part, global, inherited, view) in app
            .world_mut()
            .query::<(
                &EquipmentPart,
                &GlobalTransform,
                &InheritedVisibility,
                &ViewVisibility,
            )>()
            .iter(app.world())
        {
            if inherited.get() && view.get() && on_screen(global.translation()) {
                match part {
                    EquipmentPart::Canopy => canopy = true,
                    EquipmentPart::Striker => body = true,
                    EquipmentPart::Flame(_) => flame = true,
                    _ => {}
                }
            }
        }
        assert!(
            canopy && body && flame,
            "canopy, lighter and flame must be in frame: canopy={canopy}, body={body}, flame={flame}"
        );
        app.world_mut().resource_mut::<Session>().in_scene = true;
        app.update();
        assert!(render_candidates(&mut app, camera, true).is_empty());
        assert!(render_candidates(&mut app, camera, false).is_empty());
        assert_eq!(light(&mut app).intensity, 0.);
        app.world_mut().resource_mut::<Session>().in_scene = false;
        app.world_mut().resource_mut::<LaunchOptions>().inspect = Some(Inspection::Neighbor);
        app.update();
        assert!(render_candidates(&mut app, camera, true).is_empty());
        assert!(render_candidates(&mut app, camera, false).is_empty());
    }

    #[test]
    fn equipment_sound_is_only_emitted_for_successful_input_edges() {
        let (mut app, _, _) = equipment_app(default());
        let drain = |app: &mut App| {
            app.world_mut()
                .resource_mut::<Messages<SoundCue>>()
                .drain()
                .collect::<Vec<_>>()
        };
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        assert!(drain(&mut app).is_empty());
        own_tools(&mut app);
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        assert_eq!(
            drain(&mut app),
            vec![SoundCue::Umbrella, SoundCue::Lighter(true)]
        );
        app.update();
        assert!(drain(&mut app).is_empty(), "held buttons are silent");
        press(&mut app, &[KeyCode::KeyL]);
        assert_eq!(drain(&mut app), vec![SoundCue::Lighter(false)]);
        app.world_mut().resource_mut::<Session>().paused = true;
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        assert!(drain(&mut app).is_empty());
        let attempt = app.world().resource::<Session>().attempts;
        app.world_mut()
            .resource_mut::<EquipmentState>()
            .restore(true, true, attempt);
        app.update();
        assert!(drain(&mut app).is_empty(), "restores are silent");
        app.world_mut().resource_mut::<Session>().paused = false;
        let prop = app.world_mut().spawn_empty().id();
        app.world_mut().resource_mut::<Inventory>().carrying = Some(prop);
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        assert!(drain(&mut app).is_empty(), "hands-full refusals are silent");
    }

    #[test]
    fn owned_tools_toggle_independently_once_per_edge_and_revoke_cleanly() {
        let (mut app, _, _) = equipment_app(default());
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        assert_eq!(flags(&app), (false, false));
        app.world_mut().resource_mut::<Inventory>().umbrella = true;
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        assert_eq!(flags(&app), (true, false));
        settle(&mut app);
        assert_eq!(flags(&app), (true, false), "held U is not a repeat toggle");
        app.world_mut().resource_mut::<Inventory>().lighter = true;
        press(&mut app, &[KeyCode::KeyL]);
        assert_eq!(flags(&app), (true, true));
        settle(&mut app);
        assert!(light(&mut app).intensity > 0.);
        press(&mut app, &[KeyCode::KeyU]);
        assert_eq!(flags(&app), (false, true));
        press(&mut app, &[KeyCode::KeyL]);
        assert_eq!(flags(&app), (false, false));
        assert_eq!(light(&mut app).intensity, 0., "extinguish immediately");
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        *app.world_mut().resource_mut::<Inventory>() = Inventory::default();
        app.update();
        assert_eq!(flags(&app), (false, false));
        assert!(
            roots(&mut app)
                .iter()
                .all(|(_, v)| *v == Visibility::Hidden)
        );
        assert_eq!(light(&mut app).intensity, 0.);
    }

    #[test]
    fn menus_pause_scenes_results_and_all_diagnostics_block_equipment_input() {
        let (mut app, _, _) = equipment_app(default());
        own_tools(&mut app);
        for mode in 0..12 {
            *app.world_mut().resource_mut::<LaunchOptions>() = LaunchOptions::default();
            *app.world_mut().resource_mut::<AppScreen>() = AppScreen::Gameplay;
            *app.world_mut().resource_mut::<Session>() = Session::default();
            match mode {
                0 => *app.world_mut().resource_mut::<AppScreen>() = AppScreen::Home,
                1 => *app.world_mut().resource_mut::<AppScreen>() = AppScreen::Settings,
                2 => app.world_mut().resource_mut::<Session>().paused = true,
                3 => app.world_mut().resource_mut::<Session>().in_scene = true,
                4 => app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught,
                5 => app.world_mut().resource_mut::<Session>().outcome = Outcome::Escaped,
                6 => app.world_mut().resource_mut::<LaunchOptions>().overview = true,
                7 => {
                    app.world_mut().resource_mut::<LaunchOptions>().inspect =
                        Some(Inspection::Neighbor)
                }
                8 => {
                    app.world_mut().resource_mut::<LaunchOptions>().inspect =
                        Some(Inspection::Equipment)
                }
                9 => {
                    app.world_mut().resource_mut::<LaunchOptions>().screenshot =
                        Some("capture.png".into())
                }
                10 => app.world_mut().resource_mut::<LaunchOptions>().frames = Some(4),
                _ => app.world_mut().resource_mut::<LaunchOptions>().menu_preview = true,
            }
            press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
            assert_eq!(flags(&app), (false, false), "input gate {mode}");
        }
    }

    #[test]
    fn a_loose_prop_closes_stows_and_disarms_tools_without_touching_the_prop() {
        let (mut app, _, _) = equipment_app(default());
        own_tools(&mut app);
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        settle(&mut app);
        let prop = app.world_mut().spawn_empty().id();
        app.world_mut().resource_mut::<Inventory>().carrying = Some(prop);
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        assert_eq!(flags(&app), (false, false), "no invisible glide or flame");
        assert_eq!(app.world().resource::<Inventory>().carrying, Some(prop));
        assert!(
            app.world()
                .resource::<Session>()
                .notice
                .contains("hands are full")
        );
        assert!(
            roots(&mut app)
                .iter()
                .all(|(_, v)| *v == Visibility::Hidden)
        );
        assert_eq!(light(&mut app).intensity, 0.);
        assert_eq!(
            app.world().resource::<EquipmentState>().grip(-1.).amount,
            0.
        );
        assert_eq!(app.world().resource::<EquipmentState>().grip(1.).amount, 0.);
        app.world_mut().resource_mut::<Inventory>().carrying = None;
        settle(&mut app);
        assert_eq!(
            flags(&app),
            (false, false),
            "dropping does not relight or reopen"
        );
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        assert_eq!(flags(&app), (true, true));
        app.add_systems(Update, move |mut inventory: ResMut<Inventory>| {
            inventory.carrying = Some(prop);
        });
        app.update();
        assert_eq!(
            flags(&app),
            (false, false),
            "late pickup disarms before rendering"
        );
        assert_eq!(light(&mut app).intensity, 0.);
    }

    #[test]
    fn retries_discard_state_and_stale_edges_but_restore_and_bind_preserve_loads() {
        let (mut app, _, _) = equipment_app(default());
        own_tools(&mut app);
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        settle(&mut app);
        app.world_mut().resource_mut::<Session>().attempts += 1;
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        assert_eq!(flags(&app), (false, false));
        assert_eq!(light(&mut app).intensity, 0.);
        let attempt = app.world().resource::<Session>().attempts;
        app.world_mut()
            .resource_mut::<EquipmentState>()
            .restore(true, true, attempt);
        app.update();
        assert_eq!(flags(&app), (true, true));
        assert!(
            !app.world().resource::<EquipmentState>().sparking(),
            "load is not a new strike"
        );
        assert!(light(&mut app).intensity > 0.);
        let next = attempt + 1;
        app.world_mut().resource_mut::<Session>().attempts = next;
        app.world_mut()
            .resource_mut::<EquipmentState>()
            .bind_attempt(next);
        app.update();
        assert_eq!(flags(&app), (true, true));
        // A restart in Update must be reconciled before this frame is rendered.
        app.add_systems(Update, |mut session: ResMut<Session>| session.attempts += 1);
        app.update();
        assert_eq!(flags(&app), (false, false));
        assert_eq!(light(&mut app).intensity, 0.);
    }

    #[test]
    fn pause_freezes_pose_ignition_and_flicker_but_hidden_views_extinguish_the_light() {
        let (mut app, _, _) = equipment_app(default());
        own_tools(&mut app);
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        settle(&mut app);
        app.world_mut().resource_mut::<Session>().paused = true;
        let before = snapshot(&mut app);
        let state = app.world().resource::<EquipmentState>().clone();
        let intensity = light(&mut app).intensity;
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        settle(&mut app);
        assert_eq!(*app.world().resource::<EquipmentState>(), state);
        assert_eq!(snapshot(&mut app), before);
        assert_eq!(light(&mut app).intensity, intensity);
        *app.world_mut().resource_mut::<AppScreen>() = AppScreen::Settings;
        app.update();
        assert_eq!(snapshot(&mut app), before);
        assert!(
            roots(&mut app)
                .iter()
                .all(|(_, v)| *v == Visibility::Hidden)
        );
        assert_eq!(light(&mut app).intensity, 0.);
        *app.world_mut().resource_mut::<AppScreen>() = AppScreen::Gameplay;
        app.update();
        assert_eq!(light(&mut app).intensity, intensity);
        app.world_mut().resource_mut::<Session>().attempts += 1;
        app.update();
        assert_eq!(flags(&app), (false, false));
        assert_eq!(
            snapshot(&mut app),
            before,
            "paused retry keeps local transforms frozen"
        );
        app.world_mut().resource_mut::<Session>().paused = false;
        app.update();
        assert_ne!(snapshot(&mut app), before);
        assert_eq!(light(&mut app).intensity, 0.);
    }

    #[test]
    fn lid_precedes_the_finite_spark_then_flame_and_reduced_motion_is_steady() {
        let (mut app, _, _) = equipment_app(default());
        own_tools(&mut app);
        press(&mut app, &[KeyCode::KeyL]);
        assert!(!app.world().resource::<EquipmentState>().burning());
        assert_eq!(light(&mut app).intensity, 0.);
        let mut saw_spark = false;
        for _ in 0..36 {
            app.update();
            let state = app.world().resource::<EquipmentState>();
            if state.sparking() {
                assert!(state.lighter_lid >= 0.8);
                saw_spark = true;
            }
        }
        assert!(saw_spark);
        assert!(!app.world().resource::<EquipmentState>().sparking());
        assert!(app.world().resource::<EquipmentState>().burning());
        let before = light(&mut app).intensity;
        app.update();
        assert_ne!(light(&mut app).intensity, before);
        app.world_mut()
            .resource_mut::<LaunchOptions>()
            .reduced_motion = true;
        press(&mut app, &[KeyCode::KeyU]);
        let still = snapshot(&mut app);
        let intensity = light(&mut app).intensity;
        settle(&mut app);
        assert_eq!(snapshot(&mut app), still);
        assert_eq!(light(&mut app).intensity, intensity);
        let state = app.world().resource::<EquipmentState>();
        assert_eq!(
            (state.umbrella_fold, state.lighter_lid, state.phase),
            (1., 1., 0.)
        );
        assert!(!state.sparking());
        press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
        let state = app.world().resource::<EquipmentState>();
        assert_eq!((state.umbrella_fold, state.lighter_lid), (0., 0.));
        assert_eq!(light(&mut app).intensity, 0.);
    }

    #[test]
    fn showcase_grants_are_diagnostic_and_equipment_is_the_only_inspection_exception() {
        let (app, _, _) = equipment_app(LaunchOptions {
            showcase: true,
            ..default()
        });
        assert_eq!(flags(&app), (false, false));
        assert!(!app.world().resource::<Inventory>().umbrella);
        assert!(!app.world().resource::<Inventory>().lighter);
        let (mut app, _, _) = equipment_app(LaunchOptions {
            inspect: Some(Inspection::Equipment),
            showcase: true,
            screenshot: Some("equipment.png".into()),
            ..default()
        });
        assert!(!app.world().resource::<LaunchOptions>().interactive());
        assert_eq!(flags(&app), (true, true));
        assert!(
            roots(&mut app)
                .iter()
                .all(|(_, v)| *v == Visibility::Inherited)
        );
        assert!(light(&mut app).intensity > 0.);
        for view in [
            Inspection::Neighbor,
            Inspection::Kitchen,
            Inspection::Basement,
        ] {
            app.world_mut().resource_mut::<LaunchOptions>().inspect = Some(view);
            app.update();
            assert!(
                roots(&mut app)
                    .iter()
                    .all(|(_, v)| *v == Visibility::Hidden)
            );
            assert_eq!(light(&mut app).intensity, 0.);
        }
        app.world_mut().resource_mut::<LaunchOptions>().inspect = Some(Inspection::Equipment);
        app.world_mut().resource_mut::<LaunchOptions>().overview = true;
        app.update();
        assert!(
            roots(&mut app)
                .iter()
                .all(|(_, v)| *v == Visibility::Inherited),
            "the real --view equipment CLI includes overview"
        );
        assert!(light(&mut app).intensity > 0.);
        app.world_mut().resource_mut::<Session>().in_scene = true;
        app.update();
        assert!(
            roots(&mut app)
                .iter()
                .all(|(_, v)| *v == Visibility::Hidden)
        );
        assert_eq!(light(&mut app).intensity, 0.);
    }

    #[test]
    fn transitions_bound_time_finish_and_keep_every_visual_transform_finite() {
        let inventory = Inventory {
            umbrella: true,
            lighter: true,
            ..default()
        };
        let mut state = EquipmentState::default();
        state.bind_attempt(1);
        state.umbrella_open = true;
        state.lighter_on = true;
        let before = state.clone();
        for dt in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1., 0.] {
            state.advance(dt, false, &inventory);
            assert_eq!(state, before);
        }
        state.advance(100., false, &inventory);
        assert!((state.umbrella_fold - 0.05 / OPEN_SECONDS).abs() < 0.000_01);
        let mut parts = vec![
            EquipmentPart::Canopy,
            EquipmentPart::Runner,
            EquipmentPart::Lid,
            EquipmentPart::Striker,
            EquipmentPart::Flame(false),
            EquipmentPart::Flame(true),
            EquipmentPart::Light,
        ];
        for i in 0..RIBS {
            parts.extend([
                EquipmentPart::Rib(i),
                EquipmentPart::Brace(i),
                EquipmentPart::Hem(i),
            ]);
        }
        parts.extend((0..5).map(EquipmentPart::Spark));
        for on in [true, false, true, false] {
            state.umbrella_open = on;
            state.lighter_on = on;
            for _ in 0..80 {
                state.advance(1. / 60., false, &inventory);
                assert!((0. ..=1.).contains(&state.umbrella_fold));
                assert!((0. ..=1.).contains(&state.lighter_lid));
                for part in &parts {
                    let transform = part_transform(*part, &state, false);
                    assert!(transform.translation.is_finite());
                    assert!(transform.rotation.is_finite());
                    assert!(transform.scale.is_finite() && transform.scale.cmpgt(Vec3::ZERO).all());
                    assert!((transform.rotation.length() - 1.).abs() < 0.000_1);
                }
            }
            assert_eq!(
                (state.umbrella_fold, state.lighter_lid),
                (f32::from(on), f32::from(on))
            );
            assert!(
                !state.sparking(),
                "spark terminates even while lighter remains on"
            );
        }
    }

    #[test]
    fn both_tools_follow_their_wrists_without_allocating_per_frame_or_covering_aim() {
        let (mut app, player, camera) = equipment_app(default());
        own_tools(&mut app);
        settle(&mut app);
        let initial_entities = app.world().entities().len();
        let attachments: Vec<_> = app
            .world_mut()
            .query::<(Entity, &EquipmentRoot, &ChildOf)>()
            .iter(app.world())
            .map(|(entity, root, parent)| (entity, *root, parent.parent()))
            .collect();
        assert_eq!(attachments.len(), 2);
        for (_, root, wrist) in attachments {
            let side = app.world().get::<AvatarHand>(wrist).unwrap().side;
            assert_eq!(side < 0., root == EquipmentRoot::Umbrella);
            let forearm = app.world().get::<ChildOf>(wrist).unwrap().parent();
            let rig = app.world().get::<ChildOf>(forearm).unwrap().parent();
            assert_eq!(app.world().get::<ChildOf>(rig).unwrap().parent(), camera);
        }
        for pitch in [-1.48, 0., 1.48] {
            app.world_mut().get_mut::<Player>(player).unwrap().pitch = pitch;
            for crouching in [false, true] {
                app.world_mut().get_mut::<Player>(player).unwrap().crouching = crouching;
                for _ in 0..2 {
                    press(&mut app, &[KeyCode::KeyU, KeyCode::KeyL]);
                    for _ in 0..32 {
                        app.update();
                        let camera_inverse = app
                            .world()
                            .get::<GlobalTransform>(camera)
                            .unwrap()
                            .affine()
                            .inverse();
                        let mut meshes = app.world_mut().query::<(
                            &EquipmentMesh,
                            &GlobalTransform,
                            Option<&NotShadowCaster>,
                            Option<&NotShadowReceiver>,
                        )>();
                        for (mesh, global, caster, receiver) in meshes.iter(app.world()) {
                            assert!(caster.is_some() && receiver.is_some());
                            let extent = match mesh.shape {
                                Shape::Box => Vec3::splat(0.5),
                                Shape::Sphere => Vec3::ONE,
                                Shape::Cone | Shape::Cylinder => Vec3::new(1., 0.5, 1.),
                            };
                            for x in [-1., 1.] {
                                for y in [-1., 1.] {
                                    for z in [-1., 1.] {
                                        let point = camera_inverse.transform_point3(
                                            global.transform_point(Vec3::new(x, y, z) * extent),
                                        );
                                        assert!(point.is_finite());
                                        assert!(
                                            point.z < -0.1,
                                            "equipment near-plane clearance: {point:?}"
                                        );
                                        assert!(
                                            point.x.abs() > -point.z * 0.10
                                                || point.y.abs() > -point.z * 0.10,
                                            "equipment targeting-cone clearance: {point:?}"
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(
            app.world().entities().len(),
            initial_entities,
            "reusable ignition and folding entities"
        );
        let warm = light(&mut app).color.to_srgba();
        assert!(warm.red > warm.green && warm.green > warm.blue);
        assert!(!light(&mut app).shadow_maps_enabled);
    }
}
