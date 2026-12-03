//! Original procedural character with shoulder/hip pivots and movement-driven gait.
use crate::{
    ai::{AlertState, Neighbor},
    audio::SoundCue,
    game::{Art, GameSet, Outcome, Session},
    motion::MotionHistory,
    player::Player,
    world::{NEIGHBOR_SPAWN, Paint, Shape},
};
use bevy::{ecs::system::SystemParam, prelude::*};

pub struct CharacterPlugin;
impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pose>()
            .add_systems(Update, animate.after(GameSet::Presentation));
    }
}
#[derive(Resource)]
struct Pose {
    stride: f32,
    strength: f32,
    age: f32,
    last: Vec3,
    step: i32,
    attempt: u32,
    alert: f32,
    listening: f32,
    last_outcome: Outcome,
    snap_joints: bool,
    capture_applied: bool,
}
impl Default for Pose {
    fn default() -> Self {
        Self {
            stride: 0.,
            strength: 0.,
            age: 0.,
            last: NEIGHBOR_SPAWN,
            step: 0,
            // Zero makes the first live frame behave like a retry, which
            // guarantees that stale transforms from a reused world cannot
            // leak into the first animation pose.
            attempt: 0,
            alert: 0.,
            listening: 0.,
            last_outcome: Outcome::Exploring,
            snap_joints: true,
            capture_applied: false,
        }
    }
}
#[derive(Component)]
struct Joint {
    rest: Transform,
    kind: JointKind,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum JointKind {
    Body,
    Head,
    Arm(f32),
    Leg(f32),
    Eyelid,
}
fn joint(commands: &mut Commands, parent: Entity, position: Vec3, kind: JointKind) -> Entity {
    let rest = Transform::from_translation(position);
    let id = commands
        .spawn((rest, Visibility::Inherited, Joint { rest, kind }))
        .id();
    commands.entity(parent).add_child(id);
    id
}

pub(crate) fn spawn_neighbor(commands: &mut Commands, art: &Art) {
    let root = commands
        .spawn((
            Name::new("Peterson / procedural articulated character"),
            Neighbor::default(),
            MotionHistory::new(NEIGHBOR_SPAWN),
            Transform::from_translation(NEIGHBOR_SPAWN),
            Visibility::Inherited,
        ))
        .id();
    let body = joint(commands, root, Vec3::Y * 0.9, JointKind::Body);
    art.child(
        commands,
        body,
        Vec3::new(0., 0.24, 0.),
        Vec3::new(0.46, 0.47, 0.28),
        Paint::Vest,
        Shape::Sphere,
    );
    art.child(
        commands,
        body,
        Vec3::new(0., -0.02, 0.),
        Vec3::new(0.75, 0.16, 0.46),
        Paint::Pants,
        Shape::Box,
    );
    art.child(
        commands,
        body,
        Vec3::new(0., 0.01, 0.245),
        Vec3::new(0.72, 0.07, 0.025),
        Paint::DarkWood,
        Shape::Box,
    );
    art.child(
        commands,
        body,
        Vec3::new(0., 0.01, 0.267),
        Vec3::new(0.1, 0.08, 0.03),
        Paint::Metal,
        Shape::Box,
    );
    art.child(
        commands,
        body,
        Vec3::new(0., 0.61, 0.),
        Vec3::new(0.16, 0.16, 0.15),
        Paint::Skin,
        Shape::Cylinder,
    );
    for side in [-1., 1.] {
        let collar = art.child(
            commands,
            body,
            Vec3::new(side * 0.13, 0.55, 0.2),
            Vec3::new(0.24, 0.17, 0.05),
            Paint::Cream,
            Shape::Box,
        );
        commands.entity(collar).insert(
            Transform::from_xyz(side * 0.13, 0.55, 0.2)
                .with_scale(Vec3::new(0.24, 0.17, 0.05))
                .with_rotation(Quat::from_rotation_z(side * 0.5)),
        );
        let arm = joint(
            commands,
            body,
            Vec3::new(side * 0.48, 0.46, 0.),
            JointKind::Arm(-side),
        );
        art.child(
            commands,
            arm,
            Vec3::new(0., -0.15, 0.),
            Vec3::new(0.15, 0.23, 0.16),
            Paint::Cream,
            Shape::Sphere,
        );
        art.child(
            commands,
            arm,
            Vec3::new(0., -0.36, 0.),
            Vec3::new(0.27, 0.1, 0.29),
            Paint::White,
            Shape::Box,
        );
        art.child(
            commands,
            arm,
            Vec3::new(0., -0.49, 0.015),
            Vec3::new(0.115, 0.19, 0.12),
            Paint::Skin,
            Shape::Sphere,
        );
        art.child(
            commands,
            arm,
            Vec3::new(0., -0.69, 0.04),
            Vec3::new(0.14, 0.16, 0.145),
            Paint::Black,
            Shape::Sphere,
        );
        art.child(
            commands,
            arm,
            Vec3::new(-side * 0.1, -0.67, 0.12),
            Vec3::new(0.06, 0.09, 0.06),
            Paint::Black,
            Shape::Sphere,
        );
        let leg = joint(
            commands,
            root,
            Vec3::new(side * 0.22, 0.86, 0.),
            JointKind::Leg(side),
        );
        art.child(
            commands,
            leg,
            Vec3::new(0., -0.35, 0.),
            Vec3::new(0.28, 0.7, 0.34),
            Paint::Pants,
            Shape::Box,
        );
        art.child(
            commands,
            leg,
            Vec3::new(0., -0.7, 0.),
            Vec3::new(0.29, 0.08, 0.35),
            Paint::DarkWood,
            Shape::Box,
        );
        art.child(
            commands,
            leg,
            Vec3::new(0., -0.76, 0.1),
            Vec3::new(0.32, 0.18, 0.55),
            Paint::Black,
            Shape::Box,
        );
        art.child(
            commands,
            leg,
            Vec3::new(0., -0.83, 0.1),
            Vec3::new(0.34, 0.035, 0.57),
            Paint::DarkWood,
            Shape::Box,
        );
    }
    for row in 0..2 {
        for col in 0..3 {
            let x = (col as f32 - 1.) * 0.22;
            let y = 0.2 + row as f32 * 0.22;
            let id = art.child(
                commands,
                body,
                Vec3::new(x, y, 0.272),
                Vec3::new(0.15, 0.15, 0.02),
                if (row + col) % 2 == 0 {
                    Paint::Teal
                } else {
                    Paint::PaleBlue
                },
                Shape::Box,
            );
            commands.entity(id).insert(
                Transform::from_xyz(x, y, 0.272)
                    .with_scale(Vec3::new(0.15, 0.15, 0.02))
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            );
        }
    }
    let head = joint(commands, body, Vec3::new(0., 0.88, 0.), JointKind::Head);
    art.child(
        commands,
        head,
        Vec3::ZERO,
        Vec3::new(0.32, 0.35, 0.285),
        Paint::Skin,
        Shape::Sphere,
    );
    art.child(
        commands,
        head,
        Vec3::new(0., -0.17, 0.04),
        Vec3::new(0.27, 0.17, 0.24),
        Paint::Skin,
        Shape::Sphere,
    );
    art.child(
        commands,
        head,
        Vec3::new(0., 0.23, -0.05),
        Vec3::new(0.34, 0.19, 0.29),
        Paint::Hair,
        Shape::Sphere,
    );
    art.child(
        commands,
        head,
        Vec3::new(-0.11, 0.32, 0.04),
        Vec3::new(0.21, 0.11, 0.24),
        Paint::Hair,
        Shape::Sphere,
    );
    art.child(
        commands,
        head,
        Vec3::new(0., -0.01, 0.29),
        Vec3::new(0.105, 0.13, 0.16),
        Paint::Skin,
        Shape::Sphere,
    );
    art.child(
        commands,
        head,
        Vec3::new(0., -0.2, 0.24),
        Vec3::new(0.15, 0.025, 0.025),
        Paint::DarkWood,
        Shape::Box,
    );
    for side in [-1., 1.] {
        art.child(
            commands,
            head,
            Vec3::new(side * 0.31, -0.01, -0.01),
            Vec3::new(0.075, 0.12, 0.08),
            Paint::Skin,
            Shape::Sphere,
        );
        art.child(
            commands,
            head,
            Vec3::new(side * 0.13, 0.07, 0.25),
            Vec3::new(0.095, 0.07, 0.045),
            Paint::White,
            Shape::Sphere,
        );
        art.child(
            commands,
            head,
            Vec3::new(side * 0.13, 0.07, 0.291),
            Vec3::new(0.034, 0.043, 0.015),
            Paint::Teal,
            Shape::Sphere,
        );
        art.child(
            commands,
            head,
            Vec3::new(side * 0.13, 0.07, 0.304),
            Vec3::new(0.016, 0.03, 0.008),
            Paint::Black,
            Shape::Sphere,
        );
        let lid = joint(
            commands,
            head,
            Vec3::new(side * 0.13, 0.13, 0.29),
            JointKind::Eyelid,
        );
        art.child(
            commands,
            lid,
            Vec3::ZERO,
            Vec3::new(0.1, 0.055, 0.025),
            Paint::Skin,
            Shape::Sphere,
        );
        let brow = art.child(
            commands,
            head,
            Vec3::new(side * 0.14, 0.19, 0.26),
            Vec3::new(0.19, 0.055, 0.06),
            Paint::Hair,
            Shape::Box,
        );
        commands.entity(brow).insert(
            Transform::from_xyz(side * 0.14, 0.19, 0.26)
                .with_scale(Vec3::new(0.19, 0.055, 0.06))
                .with_rotation(Quat::from_rotation_z(side * 0.22)),
        );
        let mustache = art.child(
            commands,
            head,
            Vec3::new(side * 0.09, -0.12, 0.28),
            Vec3::new(0.13, 0.055, 0.06),
            Paint::Hair,
            Shape::Sphere,
        );
        commands.entity(mustache).insert(
            Transform::from_xyz(side * 0.09, -0.12, 0.28)
                .with_scale(Vec3::new(0.13, 0.055, 0.06))
                .with_rotation(Quat::from_rotation_z(side * 0.15)),
        );
    }
}

#[derive(SystemParam)]
struct AnimationClock<'w> {
    time: Res<'w, Time>,
    fixed: Res<'w, Time<Fixed>>,
}
fn animate(
    clock: AnimationClock,
    session: Res<Session>,
    mut pose: ResMut<Pose>,
    players: Query<&Player>,
    mut neighbors: Query<(&Neighbor, &MotionHistory, &mut Transform)>,
    mut joints: Query<(&Joint, &mut Transform), Without<Neighbor>>,
    mut cues: MessageWriter<SoundCue>,
) {
    // Animation is presentation-only. Pausing and terminal result screens
    // must freeze every transform exactly; a caught pose is applied once on
    // the transition into the result screen, then remains static.
    if session.paused {
        return;
    }
    let retry = pose.attempt != session.attempts;
    if retry {
        *pose = Pose {
            attempt: session.attempts,
            ..default()
        };
    }
    let Ok((neighbor, history, mut root)) = neighbors.single_mut() else {
        return;
    };

    if session.outcome != Outcome::Exploring {
        if session.outcome == Outcome::Caught && !pose.capture_applied {
            apply_capture_pose(&mut joints);
            pose.capture_applied = true;
        }
        pose.last_outcome = session.outcome;
        return;
    }

    // A retry is the only legal way to leave a result state in the game, but
    // keeping this guard makes the local animation state robust in previews.
    if pose.last_outcome != Outcome::Exploring {
        pose.capture_applied = false;
        pose.last_outcome = Outcome::Exploring;
    }

    let dt = clock.time.delta_secs().clamp(0., 0.1);
    pose.age += dt;
    let position = history.position(neighbor.body.pos, clock.fixed.overstep_fraction());
    let distance = (position - pose.last).xz().length().min(0.5);
    pose.last = position;
    pose.stride += distance * 3.2;
    let target_strength = if neighbor.walking && distance > 0.0001 {
        1.
    } else {
        0.
    };
    pose.strength += (target_strength - pose.strength) * (1. - (-10. * dt).exp());
    let target_alert = match neighbor.state {
        AlertState::Patrol => 0.,
        AlertState::Investigate => 0.55,
        AlertState::Search => 0.72,
        AlertState::Chase => 1.,
    };
    pose.alert += (target_alert - pose.alert) * smooth_factor(dt, 7.);
    let target_listening = match neighbor.state {
        AlertState::Investigate | AlertState::Search if !neighbor.walking => 1.,
        AlertState::Investigate | AlertState::Search => 0.65,
        _ => 0.,
    };
    pose.listening += (target_listening - pose.listening) * smooth_factor(dt, 8.);
    root.translation = position;
    let facing = Quat::from_rotation_y(neighbor.facing.x.atan2(neighbor.facing.z));
    root.rotation = if retry {
        facing
    } else {
        root.rotation.slerp(facing, smooth_factor(dt, 12.))
    };
    let step = (pose.stride / std::f32::consts::PI).floor() as i32;
    if step != pose.step && distance > 0.0001 && neighbor.body.on_ground {
        cues.write(SoundCue::NeighborStep(neighbor.body.pos));
    }
    pose.step = step;
    let look = players.single().ok().map_or(0., |p| {
        let delta = p.eye() - neighbor.body.eye();
        let local = root.rotation.inverse() * delta;
        local.x.atan2(local.z).clamp(-0.45, 0.45)
    });
    let look_pitch = players.single().ok().map_or(0., |p| {
        let delta = p.eye() - neighbor.body.eye();
        let horizontal = Vec2::new(delta.x, delta.z).length().max(0.001);
        (-delta.y.atan2(horizontal)).clamp(-0.3, 0.3)
    });
    let investigation_look = {
        let delta = neighbor.target + Vec3::Y * 0.8 - neighbor.body.eye();
        let local = root.rotation.inverse() * delta;
        local.x.atan2(local.z).clamp(-0.65, 0.65)
    };
    let investigation_pitch = {
        let delta = neighbor.target + Vec3::Y * 0.8 - neighbor.body.eye();
        let horizontal = Vec2::new(delta.x, delta.z).length().max(0.001);
        (-delta.y.atan2(horizontal)).clamp(-0.3, 0.3)
    };
    let scan = (pose.age * 0.9).sin();
    let gait = pose.stride;
    let stride_sin = gait.sin();
    let stride_cos = gait.cos();
    let chase = if neighbor.state == AlertState::Chase {
        1.
    } else {
        0.
    };
    let investigation = if matches!(neighbor.state, AlertState::Investigate | AlertState::Search) {
        1.
    } else {
        0.
    };
    let smooth = smooth_factor(dt, 14.);
    for (joint, mut tf) in &mut joints {
        let mut target = joint.rest;
        match joint.kind {
            JointKind::Body => {
                let breath = (pose.age * 1.35).sin();
                target.translation.y += breath * (0.009 + pose.listening * 0.004)
                    + stride_sin.abs() * pose.strength * (0.018 + chase * 0.012);
                target.rotate_z(breath * 0.012 + scan * pose.listening * 0.018);
                target.rotate_x(
                    chase * (-0.12)
                        + investigation * (investigation_pitch * 0.12 + investigation_look * 0.04)
                        + stride_cos * pose.strength * (0.018 + chase * 0.025),
                );
                target.rotate_y(
                    look * pose.alert * 0.16
                        + investigation * investigation_look * 0.12
                        + scan * pose.listening * 0.07,
                );
            }
            JointKind::Head => {
                let listening_turn = scan * pose.listening * 0.18;
                let state_turn = if neighbor.state == AlertState::Patrol {
                    0.15
                } else {
                    1.
                };
                target.rotate_y(
                    look * state_turn + investigation * investigation_look * 0.8 + listening_turn,
                );
                target.rotate_x(
                    look_pitch * pose.alert
                        + investigation * investigation_pitch * 0.35
                        + pose.listening * scan * 0.045,
                );
                target.rotate_z((pose.age * 0.6).sin() * 0.018 + listening_turn * 0.18);
            }
            JointKind::Arm(side) => {
                let swing = stride_sin * side * pose.strength * (0.32 + chase * 0.26);
                let listen_lift = pose.listening * (0.035 + scan * 0.025);
                target.rotate_x(swing - chase * 0.2 + listen_lift);
                target.rotate_z(side * (-0.04 - chase * 0.06) + scan * pose.listening * 0.025);
                target.rotate_y(chase * stride_cos * side * 0.08);
            }
            JointKind::Leg(side) => {
                target.rotate_x(
                    stride_sin * side * pose.strength * (0.3 + chase * 0.18) - chase * 0.035,
                );
                target.rotate_z(side * pose.listening * scan * 0.018);
            }
            JointKind::Eyelid => {
                let blink = ((pose.age.rem_euclid(4.7) - 4.5) / 0.1).abs();
                let blink = (1. - blink).max(0.);
                target.translation.y -= blink * 0.06;
                target.scale.y += blink;
            }
        }
        if pose.snap_joints {
            *tf = target;
        } else {
            tf.translation = tf.translation.lerp(target.translation, smooth);
            tf.rotation = tf.rotation.slerp(target.rotation, smooth);
            tf.scale = tf.scale.lerp(target.scale, smooth);
        }
    }
    pose.snap_joints = false;
}

fn smooth_factor(dt: f32, rate: f32) -> f32 {
    (1. - (-rate * dt).exp()).clamp(0., 1.)
}

fn apply_capture_pose(joints: &mut Query<(&Joint, &mut Transform), Without<Neighbor>>) {
    for (joint, mut tf) in joints.iter_mut() {
        let mut target = joint.rest;
        match joint.kind {
            JointKind::Body => {
                target.translation.y -= 0.025;
                target.rotate_x(-0.18);
                target.rotate_z(0.045);
            }
            JointKind::Head => {
                target.rotate_x(0.24);
                target.rotate_z(-0.08);
            }
            JointKind::Arm(side) => {
                target.rotate_x(-0.3 + side * 0.08);
                target.rotate_z(side * -0.22);
            }
            JointKind::Leg(side) => {
                target.rotate_x(-0.11);
                target.rotate_z(side * 0.035);
            }
            JointKind::Eyelid => {
                target.translation.y -= 0.045;
                target.scale.y += 0.65;
            }
        }
        // The result screen is a hard presentation boundary. The pose is
        // intentionally committed once, so subsequent frames are frozen.
        *tf = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn animation_app() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1. / 60.),
            ))
            .add_systems(FixedUpdate, crate::motion::record_movement)
            .init_resource::<Session>()
            .insert_resource(Art::test_fixture())
            .add_message::<SoundCue>()
            .add_plugins(CharacterPlugin)
            .add_systems(Startup, |mut commands: Commands, art: Res<Art>| {
                spawn_neighbor(&mut commands, &art);
            });
        app.update();
        app.update();
        let id = app
            .world_mut()
            .query_filtered::<Entity, With<Neighbor>>()
            .single(app.world())
            .unwrap();
        (app, id)
    }

    fn joint_transform(app: &mut App, matches: impl Fn(JointKind) -> bool) -> Transform {
        let mut query = app.world_mut().query::<(&Joint, &Transform)>();
        query
            .iter(app.world())
            .find_map(|(joint, transform)| matches(joint.kind).then_some(*transform))
            .expect("requested articulated joint exists")
    }

    fn joint_snapshot(app: &mut App) -> Vec<(Entity, Transform)> {
        let mut query = app.world_mut().query::<(Entity, &Joint, &Transform)>();
        query
            .iter(app.world())
            .map(|(entity, _, transform)| (entity, *transform))
            .collect()
    }

    fn finite(transform: Transform) -> bool {
        [
            transform.translation.x,
            transform.translation.y,
            transform.translation.z,
            transform.rotation.x,
            transform.rotation.y,
            transform.rotation.z,
            transform.rotation.w,
            transform.scale.x,
            transform.scale.y,
            transform.scale.z,
        ]
        .into_iter()
        .all(f32::is_finite)
    }

    #[test]
    fn articulated_pose_tracks_motion_and_freezes_on_pause() {
        let (mut app, id) = animation_app();
        for _ in 0..15 {
            let mut n = app.world_mut().get_mut::<Neighbor>(id).unwrap();
            n.body.pos.z += 0.03;
            n.walking = true;
            app.update();
        }
        assert!(app.world().resource::<Pose>().strength > 0.5);
        let transforms: Vec<_> = app
            .world_mut()
            .query::<(Entity, &Joint, &Transform)>()
            .iter(app.world())
            .map(|(id, _, tf)| (id, *tf))
            .collect();
        let root_transform = *app.world().get::<Transform>(id).unwrap();
        assert!(transforms.len() >= 8);
        app.world_mut().resource_mut::<Session>().paused = true;
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(*app.world().get::<Transform>(id).unwrap(), root_transform);
        for (id, tf) in transforms {
            assert_eq!(*app.world().get::<Transform>(id).unwrap(), tf);
        }
    }

    #[test]
    fn idle_breath_and_alert_staging_change_the_articulated_pose() {
        let (mut app, _id) = animation_app();
        let idle_body = joint_transform(&mut app, |kind| matches!(kind, JointKind::Body));
        for _ in 0..36 {
            app.update();
        }
        let breathing_body = joint_transform(&mut app, |kind| matches!(kind, JointKind::Body));
        assert!((breathing_body.translation.y - idle_body.translation.y).abs() > 0.001);

        fn staged_pose(state: AlertState) -> (Transform, Transform, Transform) {
            let (mut app, id) = animation_app();
            {
                let mut neighbor = app.world_mut().get_mut::<Neighbor>(id).unwrap();
                neighbor.state = state;
                neighbor.target = NEIGHBOR_SPAWN + Vec3::new(2., 0., 1.);
            }
            for _ in 0..70 {
                app.update();
            }
            (
                joint_transform(&mut app, |kind| matches!(kind, JointKind::Body)),
                joint_transform(&mut app, |kind| matches!(kind, JointKind::Head)),
                joint_transform(
                    &mut app,
                    |kind| matches!(kind, JointKind::Arm(side) if side < 0.),
                ),
            )
        }

        // Every state starts from the same transforms and reaches the same
        // animation time, so these comparisons isolate state-driven staging.
        let (patrol_body, patrol_head, patrol_arm) = staged_pose(AlertState::Patrol);
        let (listen_body, listen_head, listen_arm) = staged_pose(AlertState::Investigate);
        let (chase_body, chase_head, chase_arm) = staged_pose(AlertState::Chase);
        assert!(listen_body.rotation.angle_between(patrol_body.rotation) > 0.04);
        assert!(listen_head.rotation.angle_between(patrol_head.rotation) > 0.04);
        assert!(listen_arm.rotation.angle_between(patrol_arm.rotation) > 0.02);
        assert!(chase_body.rotation.angle_between(listen_body.rotation) > 0.04);
        assert!(chase_head.rotation.angle_between(listen_head.rotation) > 0.04);
        assert!(chase_arm.rotation.angle_between(listen_arm.rotation) > 0.04);
    }

    #[test]
    fn patrol_gait_animates_legs_from_travel_distance() {
        let (mut app, id) = animation_app();
        let resting_leg = joint_transform(
            &mut app,
            |kind| matches!(kind, JointKind::Leg(side) if side > 0.),
        );
        for _ in 0..18 {
            {
                let mut neighbor = app.world_mut().get_mut::<Neighbor>(id).unwrap();
                neighbor.walking = true;
                neighbor.body.pos.z += 0.04;
            }
            app.update();
        }
        let walking_leg = joint_transform(
            &mut app,
            |kind| matches!(kind, JointKind::Leg(side) if side > 0.),
        );
        assert!(walking_leg.rotation.angle_between(resting_leg.rotation) > 0.05);
        assert!(app.world().resource::<Pose>().strength > 0.5);
    }

    #[test]
    fn capture_pose_is_committed_once_then_result_freezes() {
        let (mut app, id) = animation_app();
        app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught;
        app.update();
        let captured = joint_snapshot(&mut app);
        let captured_root = *app.world().get::<Transform>(id).unwrap();
        let body = joint_transform(&mut app, |kind| matches!(kind, JointKind::Body));
        assert!(body.rotation.angle_between(Transform::IDENTITY.rotation) > 0.05);
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(*app.world().get::<Transform>(id).unwrap(), captured_root);
        for (entity, transform) in captured {
            assert_eq!(*app.world().get::<Transform>(entity).unwrap(), transform);
        }
    }

    #[test]
    fn retry_resets_local_animation_and_restores_finite_joint_transforms() {
        let (mut app, id) = animation_app();
        {
            let mut neighbor = app.world_mut().get_mut::<Neighbor>(id).unwrap();
            neighbor.state = AlertState::Chase;
            neighbor.walking = true;
            neighbor.facing = Vec3::X;
        }
        for _ in 0..35 {
            app.world_mut().get_mut::<Neighbor>(id).unwrap().body.pos.x += 0.03;
            app.update();
        }
        app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught;
        app.update();
        assert!(app.world().resource::<Pose>().stride > 0.);

        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.attempts += 1;
            session.outcome = Outcome::Exploring;
        }
        {
            let mut neighbor = app.world_mut().get_mut::<Neighbor>(id).unwrap();
            neighbor.reset(None);
            neighbor.walking = false;
        }
        app.update();

        let (attempt, stride, alert, capture_applied) = {
            let pose = app.world().resource::<Pose>();
            (pose.attempt, pose.stride, pose.alert, pose.capture_applied)
        };
        assert_eq!(attempt, app.world().resource::<Session>().attempts);
        assert!(stride.abs() < 0.0001);
        assert!(alert < 0.001);
        assert!(!capture_applied);
        let body = joint_transform(&mut app, |kind| matches!(kind, JointKind::Body));
        assert!(body.rotation.angle_between(Quat::IDENTITY) < 0.005);
        for (_, transform) in joint_snapshot(&mut app) {
            assert!(
                finite(transform),
                "non-finite joint transform: {transform:?}"
            );
        }
        let root = *app.world().get::<Transform>(id).unwrap();
        assert!(finite(root), "non-finite root transform: {root:?}");
        assert!(root.rotation.angle_between(Quat::IDENTITY) < 0.001);
    }
}
