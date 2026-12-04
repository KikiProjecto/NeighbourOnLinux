//! Original first-person sleeves and articulated hands, built from shared primitives.
//! The rig is a camera child: it never moves the camera or participates in collision.
use crate::{
    LaunchOptions,
    equipment::{EquipmentGrip, EquipmentState},
    game::{Art, GameCamera, Outcome, Session, UseInput},
    items::Inventory,
    motion::MotionHistory,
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

const REACH_SECONDS: f32 = 0.42;

pub struct AvatarPlugin;

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum AvatarSet {
    Spawn,
    Animate,
}

impl Plugin for AvatarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AvatarPose>().add_systems(
            PostUpdate,
            // Observe menu, interaction, retry, and cinematic changes from this
            // frame, then let the normal hierarchy propagate before rendering.
            (
                spawn_avatar.in_set(AvatarSet::Spawn),
                animate_avatar.in_set(AvatarSet::Animate),
            )
                .chain()
                .before(TransformSystems::Propagate),
        );
    }
}

#[derive(Component)]
struct AvatarAttached;
#[derive(Component)]
struct AvatarRoot;
#[derive(Component)]
pub(crate) struct AvatarMesh;

/// Equipment attaches here so its handle follows the same hierarchy as the palm.
#[derive(Component)]
pub(crate) struct AvatarHand {
    pub(crate) side: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum JointKind {
    Forearm(f32),
    Wrist(f32),
    Finger { side: f32, index: usize },
    Thumb(f32),
}

#[derive(Component)]
struct AvatarJoint {
    rest: Transform,
    kind: JointKind,
}

fn joint(
    commands: &mut Commands,
    parent: Entity,
    name: &'static str,
    rest: Transform,
    kind: JointKind,
) -> Entity {
    let entity = commands
        .spawn((
            Name::new(name),
            rest,
            Visibility::Inherited,
            AvatarJoint { rest, kind },
        ))
        .id();
    commands.entity(parent).add_child(entity);
    entity
}

fn part(
    commands: &mut Commands,
    art: &Art,
    parent: Entity,
    position: Vec3,
    size: Vec3,
    paint: Paint,
    shape: Shape,
) {
    let entity = art.child(commands, parent, position, size, paint, shape);
    // These flags belong on each mesh; putting them only on a parent does not
    // suppress the children's shadows. Receiving is disabled to avoid close
    // camera shadow-map acne while retaining the world's ordinary lighting.
    commands.entity(entity).insert((
        AvatarMesh,
        Visibility::Inherited,
        // Camera-relative geometry has a deliberately small near-plane
        // envelope. World-space culling must not discard the view model.
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

fn spawn_avatar(
    mut commands: Commands,
    art: Res<Art>,
    cameras: Query<Entity, (With<GameCamera>, Without<AvatarAttached>)>,
) {
    for camera in &cameras {
        let root = commands
            .spawn((
                Name::new("Player / original first-person hand rig"),
                AvatarRoot,
                Transform::IDENTITY,
                Visibility::Hidden,
            ))
            .id();
        commands.entity(camera).add_child(root);
        commands.entity(camera).insert(AvatarAttached);

        for side in [-1., 1.] {
            let forearm = joint(
                &mut commands,
                root,
                if side < 0. {
                    "Left forearm"
                } else {
                    "Right forearm"
                },
                Transform::from_xyz(side * 0.36, -0.46, -0.22).with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    side * 0.16,
                    0.24,
                    side * 0.06,
                )),
                JointKind::Forearm(side),
            );
            // Teal work sleeves, pale rolled cuffs, and a small ochre seam use
            // the project's original procedural primitives and shared paints.
            for (position, size, paint, shape) in [
                (
                    Vec3::new(0., 0., -0.065),
                    Vec3::new(0.07, 0.065, 0.13),
                    Paint::Teal,
                    Shape::Sphere,
                ),
                (
                    Vec3::new(0., 0., -0.148),
                    Vec3::new(0.126, 0.116, 0.034),
                    Paint::Cream,
                    Shape::Box,
                ),
                (
                    Vec3::new(side * 0.046, 0.046, -0.07),
                    Vec3::new(0.008, 0.008, 0.105),
                    Paint::Orange,
                    Shape::Box,
                ),
                (
                    Vec3::new(0., 0., -0.235),
                    Vec3::new(0.049, 0.044, 0.105),
                    Paint::Skin,
                    Shape::Sphere,
                ),
            ] {
                part(&mut commands, &art, forearm, position, size, paint, shape);
            }

            let wrist = joint(
                &mut commands,
                forearm,
                "Player wrist",
                Transform::from_xyz(0., 0., -0.33),
                JointKind::Wrist(side),
            );
            commands.entity(wrist).insert(AvatarHand { side });
            part(
                &mut commands,
                &art,
                wrist,
                Vec3::new(0., 0., -0.052),
                Vec3::new(0.052, 0.029, 0.071),
                Paint::Skin,
                Shape::Sphere,
            );

            for (index, length) in [0.061, 0.076, 0.071, 0.053].into_iter().enumerate() {
                let finger = joint(
                    &mut commands,
                    wrist,
                    "Player finger",
                    Transform::from_xyz((index as f32 - 1.5) * 0.023, 0., -0.109),
                    JointKind::Finger { side, index },
                );
                part(
                    &mut commands,
                    &art,
                    finger,
                    Vec3::new(0., 0., -length * 0.24),
                    Vec3::new(0.011, 0.012, length * 0.31),
                    Paint::Skin,
                    Shape::Sphere,
                );
                // A curved fingertip gives the silhouette a soft knuckle rather
                // than a rigid rectangular mitten, including in the carry pose.
                part(
                    &mut commands,
                    &art,
                    finger,
                    Vec3::new(0., -0.006, -length * 0.68),
                    Vec3::new(0.01, 0.011, length * 0.25),
                    Paint::Skin,
                    Shape::Sphere,
                );
            }
            let thumb = joint(
                &mut commands,
                wrist,
                "Player thumb",
                Transform::from_xyz(-side * 0.045, -0.003, -0.037)
                    .with_rotation(Quat::from_rotation_y(side * 0.65)),
                JointKind::Thumb(side),
            );
            part(
                &mut commands,
                &art,
                thumb,
                Vec3::new(0., 0., -0.025),
                Vec3::new(0.017, 0.019, 0.036),
                Paint::Skin,
                Shape::Sphere,
            );
        }
    }
}

#[derive(Resource, Clone, Debug, PartialEq)]
struct AvatarPose {
    attempt: u32,
    last_position: Option<Vec3>,
    phase: f32,
    movement: f32,
    strafe: f32,
    crouch: f32,
    pitch: f32,
    airborne: f32,
    carry: f32,
    reach_time: f32,
    left_grip: EquipmentGrip,
    right_grip: EquipmentGrip,
}
impl Default for AvatarPose {
    fn default() -> Self {
        Self {
            attempt: 0,
            last_position: None,
            phase: 0.,
            movement: 0.,
            strafe: 0.,
            crouch: 0.,
            pitch: 0.,
            airborne: 0.,
            carry: 0.,
            reach_time: REACH_SECONDS,
            left_grip: default(),
            right_grip: default(),
        }
    }
}

impl AvatarPose {
    fn reset(&mut self, player: &Player, position: Vec3, attempt: u32, carrying: bool) {
        *self = Self {
            attempt,
            last_position: Some(position),
            crouch: f32::from(player.crouching),
            pitch: finite_clamp(player.pitch, -1.48, 1.48),
            carry: f32::from(carrying),
            ..default()
        };
    }

    fn advance(
        &mut self,
        player: &Player,
        position: Vec3,
        dt: f32,
        reduced_motion: bool,
        carrying: bool,
        reaching: bool,
    ) {
        let dt = finite_clamp(dt, 0., 0.05);
        if dt == 0. {
            return;
        }
        let delta = position - self.last_position.unwrap_or(position);
        self.last_position = Some(position);
        if !delta.is_finite() || delta.length_squared() > 1. {
            // Ladders, teleports, and fall recovery do not count as footsteps.
            self.reset(player, position, self.attempt, carrying);
            return;
        }
        let distance = delta.xz().length();
        let velocity = Vec2::new(
            finite_clamp(player.vel.x, -7., 7.),
            finite_clamp(player.vel.z, -7., 7.),
        );
        // Velocity alone is insufficient: the controller can retain velocity
        // against a wall. Rendered displacement also avoids input-driven sway
        // when no fixed simulation step has actually moved the player.
        let speed = (distance / dt).min(velocity.length()).min(7.);
        let grounded_motion = player.on_ground && distance > 0.000_01;
        let target_movement = if grounded_motion { speed / 4.5 } else { 0. };
        let smooth = 1. - (-14. * dt).exp();
        if reduced_motion {
            // Clear existing motion immediately when the option is enabled.
            self.phase = 0.;
            self.movement = 0.;
            self.strafe = 0.;
            self.airborne = 0.;
        } else {
            if grounded_motion && speed > 0.01 {
                self.phase =
                    (self.phase + distance.min(0.3) * 3.8).rem_euclid(std::f32::consts::TAU);
            }
            self.movement += (target_movement - self.movement) * smooth;
            let yaw = finite_clamp(player.yaw, -1_000_000., 1_000_000.);
            let right = Vec3::new(yaw.cos(), 0., -yaw.sin());
            let target_strafe = if grounded_motion {
                (delta.dot(right) / dt / 7.).clamp(-1., 1.)
            } else {
                0.
            };
            self.strafe += (target_strafe - self.strafe) * smooth;
            let target_airborne = if player.on_ground {
                0.
            } else {
                finite_clamp(player.vel.y, -7., 7.) / 7.
            };
            self.airborne += (target_airborne - self.airborne) * smooth;
        }
        self.crouch += (f32::from(player.crouching) - self.crouch) * smooth;
        self.pitch += (finite_clamp(player.pitch, -1.48, 1.48) - self.pitch) * smooth;
        self.carry += (f32::from(carrying) - self.carry) * (1. - (-12. * dt).exp());
        self.reach_time = if reaching {
            dt
        } else {
            (self.reach_time + dt).min(REACH_SECONDS)
        };
    }

    fn reach(&self) -> f32 {
        if self.reach_time >= REACH_SECONDS {
            0.
        } else {
            (self.reach_time / REACH_SECONDS * std::f32::consts::PI)
                .sin()
                .powi(2)
        }
    }

    fn transform(&self, joint: &AvatarJoint) -> Transform {
        let mut transform = joint.rest;
        let reach = self.reach();
        let side = match joint.kind {
            JointKind::Forearm(side)
            | JointKind::Wrist(side)
            | JointKind::Finger { side, .. }
            | JointKind::Thumb(side) => side,
        };
        let grip = if side < 0. {
            self.left_grip
        } else {
            self.right_grip
        };
        match joint.kind {
            JointKind::Forearm(side) => {
                let gait = self.phase.sin() * self.movement;
                let bob = (self.phase * 2.).cos() * self.movement;
                let action = if side > 0. {
                    reach * (1. - self.carry * 0.6) * (1. - grip.amount)
                } else {
                    0.
                };
                // The whole reachable envelope stays below the targeting cone.
                // Pitch compensation is bounded and never counter-rotates the
                // camera or swings a torso/leg across a downward-facing aim.
                transform.translation += Vec3::new(
                    -side * (self.carry * 0.022 + action * 0.025) + self.strafe * 0.005,
                    self.carry * 0.062 + action * 0.042 + self.crouch * 0.018
                        - self.pitch.clamp(-0.7, 0.7) * 0.009
                        + bob * 0.003
                        - self.airborne * 0.007,
                    -self.carry * 0.025 - action * 0.12 + side * gait * 0.007,
                );
                transform.rotate_x(self.carry * 0.055 + action * 0.045 + side * gait * 0.012);
                transform.rotate_y(-side * self.carry * 0.035);
                transform.rotate_z(-self.strafe * 0.012);
                transform.translation +=
                    Vec3::new(-side * 0.018, 0.035 + grip.open * 0.014, -0.02) * grip.amount;
                transform.rotate_x(-0.14 * grip.amount);
                transform.rotate_y(-side * 0.16 * grip.amount);
            }
            JointKind::Wrist(side) => {
                transform.rotate_x(
                    -self.carry * 0.12 + reach * 0.07 * (1. - grip.amount) - grip.amount * 0.10,
                );
                transform.rotate_z(side * (0.04 + self.carry * 0.09 - grip.amount * 0.10));
            }
            JointKind::Finger { side, index } => {
                let extension = if side > 0. {
                    reach * (1. - self.carry) * (1. - grip.amount)
                } else {
                    0.
                };
                transform
                    .rotate_x(-0.22 - index as f32 * 0.035 - self.carry * 0.72 + extension * 0.2);
                transform.translation.x *= 1. - grip.amount * if side < 0. { 0.45 } else { 0.08 };
                transform.rotate_x(-grip.amount * if side < 0. { 1.08 } else { 0.85 });
            }
            JointKind::Thumb(side) => {
                transform.rotate_x(-self.carry * 0.3);
                transform.rotate_y(-side * self.carry * 0.25);
                transform.translation +=
                    Vec3::new(side * 0.023, -grip.strike * 0.009, -0.04) * grip.amount;
                transform.rotate_y(-side * grip.amount * 1.25);
                transform.rotate_x(-grip.strike * 0.24);
            }
        }
        transform
    }
}

fn finite_clamp(value: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        0.
    }
}

pub(crate) fn visible(screen: AppScreen, options: &LaunchOptions, session: &Session) -> bool {
    screen == AppScreen::Gameplay
        // --view selects overview framing even for the dedicated equipment
        // inspection. That one preset needs the real hand/tool hierarchy;
        // every other overview or room inspection still hides the view model.
        && (matches!(options.inspect, Some(crate::Inspection::Equipment))
            || (!options.overview && options.inspect.is_none()))
        && !session.in_scene
        && session.outcome == Outcome::Exploring
}

#[derive(SystemParam)]
struct AvatarView<'w> {
    time: Res<'w, Time>,
    fixed: Res<'w, Time<Fixed>>,
    options: Res<'w, LaunchOptions>,
    screen: Res<'w, AppScreen>,
    session: Res<'w, Session>,
    inventory: Res<'w, Inventory>,
    equipment: Option<Res<'w, EquipmentState>>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    use_input: Option<Res<'w, UseInput>>,
}

fn animate_avatar(
    view: AvatarView,
    mut pose: ResMut<AvatarPose>,
    players: Query<(&Player, Option<&MotionHistory>)>,
    mut roots: Query<&mut Visibility, With<AvatarRoot>>,
    mut joints: Query<(&AvatarJoint, &mut Transform)>,
) {
    let player = players
        .single()
        .ok()
        .filter(|(player, _)| player.pos.is_finite());
    let show = visible(*view.screen, &view.options, &view.session) && player.is_some();
    for mut visibility in &mut roots {
        visibility.set_if_neq(if show {
            // The rig owns its screen/scene gate. Do not inherit the render
            // camera entity's visibility, which need not match its active view.
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
    // Visibility may change during pause (e.g. settings or returning home), but
    // every local joint transform and the action clock remain exactly frozen.
    if view.session.paused {
        return;
    }
    if !show {
        pose.last_position = None;
        return;
    }
    let Some((player, history)) = player else {
        return;
    };
    let position = history.map_or(player.pos, |history| {
        history.position(player.pos, view.fixed.overstep_fraction())
    });
    if !position.is_finite() {
        for mut visibility in &mut roots {
            visibility.set_if_neq(Visibility::Hidden);
        }
        pose.last_position = None;
        return;
    }
    let carrying = view.inventory.carrying.is_some();
    if pose.attempt != view.session.attempts || pose.last_position.is_none() {
        pose.reset(player, position, view.session.attempts, carrying);
    } else {
        pose.advance(
            player,
            position,
            view.time.delta_secs(),
            view.options.reduced_motion,
            carrying,
            view.use_input
                .as_ref()
                .map_or_else(|| view.keys.just_pressed(KeyCode::KeyE), |input| input.0),
        );
    }
    pose.left_grip = view
        .equipment
        .as_ref()
        .map_or(default(), |state| state.grip(-1.));
    pose.right_grip = view
        .equipment
        .as_ref()
        .map_or(default(), |state| state.grip(1.));
    for (joint, mut transform) in &mut joints {
        transform.set_if_neq(pose.transform(joint));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::time::TimeUpdateStrategy;
    use std::time::Duration;

    fn avatar_app() -> (App, Entity, Entity) {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                1. / 60.,
            )))
            .insert_resource(LaunchOptions::default())
            .insert_resource(AppScreen::Gameplay)
            .insert_resource(Art::test_fixture())
            .init_resource::<Session>()
            .init_resource::<Inventory>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_plugins(AvatarPlugin);
        let mut player = Player::new(Vec3::ZERO);
        player.on_ground = true;
        let player = app.world_mut().spawn(player).id();
        let camera = app
            .world_mut()
            .spawn((GameCamera, Transform::from_xyz(8., 2., 4.)))
            .id();
        app.update();
        app.update();
        (app, player, camera)
    }

    fn snapshot(app: &mut App) -> Vec<(JointKind, Transform)> {
        app.world_mut()
            .query::<(&AvatarJoint, &Transform)>()
            .iter(app.world())
            .map(|(joint, transform)| (joint.kind, *transform))
            .collect()
    }

    fn walk(app: &mut App, player: Entity, velocity: Vec3, frames: usize) {
        for _ in 0..frames {
            {
                let mut player = app.world_mut().get_mut::<Player>(player).unwrap();
                player.vel = velocity;
                player.pos += velocity / 60.;
            }
            app.update();
        }
    }

    fn rig_visibility(app: &mut App) -> Visibility {
        *app.world_mut()
            .query_filtered::<&Visibility, With<AvatarRoot>>()
            .single(app.world())
            .unwrap()
    }

    #[test]
    fn consumed_use_input_still_animates_one_reach_and_expires() {
        let (mut app, _, _) = avatar_app();
        crate::game::install_interactions(&mut app);
        app.add_systems(
            Update,
            (|mut keys: ResMut<ButtonInput<KeyCode>>| {
                crate::game::take_use_input(&mut keys);
            })
            .in_set(crate::game::InteractionSet::Core),
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();
        assert!(app.world().resource::<AvatarPose>().reach() > 0.);
        assert!(app.world().resource::<UseInput>().0);
        assert!(
            !app.world()
                .resource::<ButtonInput<KeyCode>>()
                .just_pressed(KeyCode::KeyE)
        );
        for _ in 0..10 {
            app.update();
        }
        assert!(!app.world().resource::<UseInput>().0);
        assert!(app.world().resource::<AvatarPose>().reach() > 0.5);
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(app.world().resource::<AvatarPose>().reach(), 0.);
    }

    #[test]
    fn idle_and_blocked_input_are_still_but_actual_movement_animates() {
        let (mut app, player, _) = avatar_app();
        let idle = snapshot(&mut app);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        app.world_mut().get_mut::<Player>(player).unwrap().vel = -Vec3::Z * 4.5;
        for _ in 0..90 {
            app.update();
        }
        assert_eq!(snapshot(&mut app), idle, "wall pressure is not locomotion");
        walk(&mut app, player, -Vec3::Z * 4.5, 45);
        assert_ne!(snapshot(&mut app), idle);
        assert!(app.world().resource::<AvatarPose>().movement > 0.8);
        // Airborne horizontal travel does not keep advancing a walking cycle.
        app.world_mut().get_mut::<Player>(player).unwrap().on_ground = false;
        let phase = app.world().resource::<AvatarPose>().phase;
        walk(&mut app, player, -Vec3::Z * 4.5, 45);
        assert_eq!(app.world().resource::<AvatarPose>().phase, phase);
        assert!(app.world().resource::<AvatarPose>().movement < 0.001);
    }

    #[test]
    fn pause_freezes_transforms_and_action_state_until_resume() {
        let (mut app, player, _) = avatar_app();
        walk(&mut app, player, Vec3::X * 3., 20);
        let before = snapshot(&mut app);
        let pose = app.world().resource::<AvatarPose>().clone();
        app.world_mut().resource_mut::<Session>().paused = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.world_mut().resource_mut::<Inventory>().carrying = Some(player);
        app.world_mut().get_mut::<Player>(player).unwrap().crouching = true;
        for _ in 0..90 {
            app.update();
        }
        assert_eq!(snapshot(&mut app), before);
        assert_eq!(*app.world().resource::<AvatarPose>(), pose);
        assert_eq!(rig_visibility(&mut app), Visibility::Visible);
        *app.world_mut().resource_mut::<AppScreen>() = AppScreen::Settings;
        app.update();
        assert_eq!(rig_visibility(&mut app), Visibility::Hidden);
        assert_eq!(snapshot(&mut app), before);
    }

    #[test]
    fn both_equipment_grips_follow_the_hands_and_suppress_conflicting_reach() {
        let (mut app, _, _) = avatar_app();
        let idle = snapshot(&mut app);
        {
            let mut inventory = app.world_mut().resource_mut::<Inventory>();
            inventory.umbrella = true;
            inventory.lighter = true;
        }
        let mut equipment = EquipmentState::default();
        equipment.restore(true, true, app.world().resource::<Session>().attempts);
        app.insert_resource(equipment);
        app.update();
        let gripping = snapshot(&mut app);
        assert_ne!(gripping, idle);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        for _ in 0..10 {
            app.update();
        }
        assert!(app.world().resource::<AvatarPose>().reach() > 0.5);
        assert_eq!(
            snapshot(&mut app),
            gripping,
            "occupied hands keep their grip"
        );
        for (_, transform) in gripping {
            assert!(transform.translation.is_finite() && transform.rotation.is_finite());
            assert!((transform.rotation.length() - 1.).abs() < 0.000_01);
        }
    }

    #[test]
    fn reduced_motion_removes_existing_sway_and_preserves_reach_and_carry() {
        let (mut app, player, _) = avatar_app();
        let idle = snapshot(&mut app);
        walk(&mut app, player, -Vec3::Z * 4.5, 30);
        app.world_mut()
            .resource_mut::<LaunchOptions>()
            .reduced_motion = true;
        walk(&mut app, player, -Vec3::Z * 4.5, 30);
        assert_eq!(snapshot(&mut app), idle);
        assert_eq!(app.world().resource::<AvatarPose>().phase, 0.);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        for _ in 0..10 {
            app.update();
        }
        assert!(app.world().resource::<AvatarPose>().reach() > 0.5);
        assert_ne!(snapshot(&mut app), idle);
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(snapshot(&mut app), idle, "reach is a finite one-shot pulse");
        app.world_mut().resource_mut::<Inventory>().carrying = Some(player);
        for _ in 0..45 {
            app.update();
        }
        assert!(app.world().resource::<AvatarPose>().carry > 0.99);
        assert_ne!(snapshot(&mut app), idle);
        let pose = app.world().resource::<AvatarPose>();
        assert_eq!((pose.movement, pose.strafe, pose.airborne), (0., 0., 0.));
    }

    #[test]
    fn retry_resets_stride_carry_reach_and_crouch_to_a_fresh_attempt() {
        let (mut app, player, _) = avatar_app();
        let fresh = snapshot(&mut app);
        walk(&mut app, player, Vec3::X * 3., 20);
        app.world_mut().resource_mut::<Inventory>().carrying = Some(player);
        app.world_mut().get_mut::<Player>(player).unwrap().crouching = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        for _ in 0..8 {
            app.update();
        }
        assert_ne!(snapshot(&mut app), fresh);
        app.world_mut().resource_mut::<Session>().attempts += 1;
        app.world_mut().resource_mut::<Inventory>().carrying = None;
        let mut reset = Player::new(Vec3::ZERO);
        reset.on_ground = true;
        *app.world_mut().get_mut::<Player>(player).unwrap() = reset;
        app.update();
        assert_eq!(snapshot(&mut app), fresh);
        let pose = app.world().resource::<AvatarPose>();
        assert_eq!(pose.attempt, 2);
        assert_eq!(
            (pose.phase, pose.movement, pose.carry, pose.crouch),
            (0., 0., 0., 0.)
        );
        assert_eq!(pose.reach(), 0., "retry discards even a stale E edge");
    }

    #[test]
    fn retry_during_pause_freezes_first_then_resets_on_resume() {
        let (mut app, player, _) = avatar_app();
        let fresh = snapshot(&mut app);
        walk(&mut app, player, Vec3::X * 3., 20);
        let moving = snapshot(&mut app);
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.paused = true;
            session.attempts += 1;
        }
        app.world_mut().get_mut::<Player>(player).unwrap().pos = Vec3::ZERO;
        app.update();
        assert_eq!(snapshot(&mut app), moving);
        assert_eq!(app.world().resource::<AvatarPose>().attempt, 1);
        app.world_mut().resource_mut::<Session>().paused = false;
        app.update();
        assert_eq!(snapshot(&mut app), fresh);
        assert_eq!(app.world().resource::<AvatarPose>().attempt, 2);
    }

    #[test]
    fn visibility_follows_screen_scene_capture_and_outcome_on_the_same_frame() {
        let (mut app, _, _) = avatar_app();
        assert_eq!(rig_visibility(&mut app), Visibility::Visible);
        for screen in [AppScreen::Home, AppScreen::Settings] {
            *app.world_mut().resource_mut::<AppScreen>() = screen;
            app.update();
            assert_eq!(rig_visibility(&mut app), Visibility::Hidden);
        }
        *app.world_mut().resource_mut::<AppScreen>() = AppScreen::Gameplay;
        for mode in 0..6 {
            *app.world_mut().resource_mut::<LaunchOptions>() = LaunchOptions::default();
            *app.world_mut().resource_mut::<Session>() = Session::default();
            match mode {
                0 => app.world_mut().resource_mut::<LaunchOptions>().overview = true,
                1 => {
                    app.world_mut().resource_mut::<LaunchOptions>().inspect =
                        Some(crate::Inspection::Neighbor)
                }
                2 => {
                    // Inspection captures hide the rig via overview; an ordinary
                    // first-person screenshot should show the actual play view.
                    let mut options = app.world_mut().resource_mut::<LaunchOptions>();
                    options.screenshot = Some("capture.png".into());
                    options.overview = true;
                }
                3 => app.world_mut().resource_mut::<Session>().in_scene = true,
                4 => app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught,
                _ => app.world_mut().resource_mut::<Session>().outcome = Outcome::Escaped,
            }
            app.update();
            assert_eq!(rig_visibility(&mut app), Visibility::Hidden, "mode {mode}");
        }
        *app.world_mut().resource_mut::<Session>() = Session::default();
        app.world_mut().resource_mut::<LaunchOptions>().screenshot =
            Some("first-person.png".into());
        app.update();
        assert_eq!(rig_visibility(&mut app), Visibility::Visible);
        app.add_systems(Update, |mut screen: ResMut<AppScreen>| {
            *screen = AppScreen::Home
        });
        app.update();
        assert_eq!(
            rig_visibility(&mut app),
            Visibility::Hidden,
            "late UI transitions apply before rendering"
        );
    }

    #[test]
    fn camera_children_stay_finite_clear_of_aim_and_disable_all_mesh_shadows() {
        let (mut app, player, camera) = avatar_app();
        let initial_entities = app.world().entities().len();
        let root = app
            .world_mut()
            .query_filtered::<Entity, With<AvatarRoot>>()
            .single(app.world())
            .unwrap();
        assert_eq!(app.world().get::<ChildOf>(root).unwrap().parent(), camera);
        for crouching in [false, true] {
            for pitch in [-1.48, 0., 1.48] {
                for carrying in [false, true] {
                    {
                        let mut player = app.world_mut().get_mut::<Player>(player).unwrap();
                        player.crouching = crouching;
                        player.pitch = pitch;
                    }
                    app.world_mut()
                        .get_mut::<Transform>(camera)
                        .unwrap()
                        .rotation = Quat::from_euler(EulerRot::YXZ, 0.8, pitch, 0.);
                    app.world_mut().resource_mut::<Inventory>().carrying =
                        carrying.then_some(player);
                    {
                        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                        keys.reset_all();
                        keys.press(KeyCode::KeyE);
                    }
                    for _ in 0..32 {
                        walk(&mut app, player, -Vec3::Z * 7., 1);
                        app.world_mut()
                            .resource_mut::<ButtonInput<KeyCode>>()
                            .clear();
                        let camera_inverse = app
                            .world()
                            .get::<GlobalTransform>(camera)
                            .unwrap()
                            .affine()
                            .inverse();
                        let mut meshes = app.world_mut().query_filtered::<(
                            &GlobalTransform,
                            Option<&NotShadowCaster>,
                            Option<&NotShadowReceiver>,
                        ), With<AvatarMesh>>(
                        );
                        for (global, caster, receiver) in meshes.iter(app.world()) {
                            assert!(caster.is_some() && receiver.is_some());
                            // Unit-cube corners conservatively bound both unit
                            // spheres and the smaller unit boxes used here.
                            for x in [-1., 1.] {
                                for y in [-1., 1.] {
                                    for z in [-1., 1.] {
                                        let point = camera_inverse.transform_point3(
                                            global.transform_point(Vec3::new(x, y, z)),
                                        );
                                        assert!(point.is_finite());
                                        assert!(point.z < -0.1, "near-plane clearance: {point:?}");
                                        assert!(
                                            point.y < -0.1 * -point.z,
                                            "targeting-cone clearance: {point:?}"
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
            "no per-frame rig allocation"
        );
        for (_, transform) in snapshot(&mut app) {
            assert!(
                transform.translation.is_finite()
                    && transform.rotation.is_finite()
                    && transform.scale.is_finite()
            );
            assert!((transform.rotation.length() - 1.).abs() < 0.000_01);
        }
    }

    #[test]
    fn teleports_and_invalid_inputs_cannot_create_unbounded_poses() {
        let (mut app, player, _) = avatar_app();
        walk(&mut app, player, -Vec3::Z * 4.5, 20);
        app.world_mut().get_mut::<Player>(player).unwrap().pos += Vec3::X * 100.;
        app.update();
        assert_eq!(app.world().resource::<AvatarPose>().phase, 0.);
        assert_eq!(app.world().resource::<AvatarPose>().movement, 0.);
        {
            let mut player = app.world_mut().get_mut::<Player>(player).unwrap();
            player.vel = Vec3::splat(f32::INFINITY);
            player.pitch = f32::NAN;
            player.yaw = f32::NEG_INFINITY;
        }
        for _ in 0..20 {
            app.update();
        }
        for (_, transform) in snapshot(&mut app) {
            assert!(transform.translation.is_finite() && transform.rotation.is_finite());
        }
        let before = snapshot(&mut app);
        app.world_mut().get_mut::<Player>(player).unwrap().pos.x = f32::NAN;
        app.update();
        assert_eq!(rig_visibility(&mut app), Visibility::Hidden);
        assert_eq!(snapshot(&mut app), before);
        app.world_mut().despawn(player);
        app.update();
        assert_eq!(rig_visibility(&mut app), Visibility::Hidden);
    }
}
