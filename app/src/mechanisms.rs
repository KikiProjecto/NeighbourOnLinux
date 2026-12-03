//! Visible control motion follows the authoritative puzzle state.
use crate::{
    LaunchOptions,
    game::{Art, GameSet, Outcome, Session},
    items::{Inventory, PuzzleProgress},
    world::{FLOOR_Y, FREEZER, GENERATOR, Paint, Shape, TRAIN_SWITCH, WINDMILL_SWITCH},
};
use bevy::prelude::*;

pub struct MechanismsPlugin;
impl Plugin for MechanismsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup.after(GameSet::Setup))
            .add_systems(Update, animate.after(GameSet::Interact));
    }
}

#[derive(Clone, Copy)]
enum Control {
    Windmill,
    Generator,
    Trolley,
    Freezer,
}
impl Control {
    fn active(self, progress: &PuzzleProgress, inventory: &Inventory) -> bool {
        match self {
            Self::Windmill => progress.windmill_stopped,
            Self::Generator => progress.power_off,
            Self::Trolley => progress.train_running,
            Self::Freezer => inventory.keycard,
        }
    }
}

#[derive(Component)]
struct ControlMotion {
    control: Control,
    rest: Transform,
    amount: f32,
    attempt: u32,
}

fn setup(mut commands: Commands, art: Res<Art>, pieces: Query<(Entity, &Name, &Transform)>) {
    for (position, control) in [
        (
            WINDMILL_SWITCH + Vec3::new(0.29, -0.12, 0.43),
            Control::Windmill,
        ),
        (GENERATOR + Vec3::new(0.6, -0.12, 0.81), Control::Generator),
        (
            TRAIN_SWITCH + Vec3::new(0.55, -0.22, 0.55),
            Control::Trolley,
        ),
    ] {
        let rest = Transform::from_translation(position);
        let base = commands
            .spawn((
                Name::new("Mechanical control mounting"),
                rest,
                Visibility::Inherited,
            ))
            .id();
        art.child(
            &mut commands,
            base,
            Vec3::ZERO,
            Vec3::new(0.28, 0.44, 0.045),
            Paint::Metal,
            Shape::Box,
        );
        for y in [-0.16, 0.16] {
            art.child(
                &mut commands,
                base,
                Vec3::new(0., y, 0.026),
                Vec3::new(0.12, 0.025, 0.008),
                Paint::Cream,
                Shape::Box,
            );
        }
        let lever_rest = Transform::from_xyz(0., 0., 0.07);
        let lever = commands
            .spawn((
                Name::new("Animated machinery lever"),
                lever_rest.with_rotation(Quat::from_rotation_z(0.7)),
                Visibility::Inherited,
                ControlMotion {
                    control,
                    rest: lever_rest,
                    amount: 0.,
                    attempt: 1,
                },
            ))
            .id();
        commands.entity(base).add_child(lever);
        art.child(
            &mut commands,
            lever,
            Vec3::Y * 0.115,
            Vec3::new(0.055, 0.28, 0.06),
            Paint::DarkWood,
            Shape::Box,
        );
        art.child(
            &mut commands,
            lever,
            Vec3::Y * 0.25,
            Vec3::new(0.12, 0.085, 0.11),
            Paint::Red,
            Shape::Sphere,
        );
    }

    // The authored refrigerator body remains solid; its visible upper door
    // swings around its actual left edge instead of rotating through its middle.
    for (entity, name, transform) in &pieces {
        if name.as_str() != "Freezer door" {
            continue;
        }
        let position = Vec3::new(FREEZER.x - 0.715, FLOOR_Y + 1.92, FREEZER.z + 0.68);
        let rest = Transform::from_translation(position);
        let hinge = commands
            .spawn((
                Name::new("Freezer door hinge"),
                rest,
                Visibility::Inherited,
                ControlMotion {
                    control: Control::Freezer,
                    rest,
                    amount: 0.,
                    attempt: 1,
                },
            ))
            .id();
        commands.entity(entity).insert(Transform {
            translation: transform.translation - position,
            ..*transform
        });
        commands.entity(hinge).add_child(entity);
        art.child(
            &mut commands,
            hinge,
            Vec3::new(1.17, 0., 0.08),
            Vec3::new(0.065, 0.35, 0.09),
            Paint::Metal,
            Shape::Box,
        );
    }
}

fn blend(amount: f32, active: bool, dt: f32) -> f32 {
    let dt = if dt.is_finite() {
        dt.clamp(0., 0.1)
    } else {
        0.
    };
    let target = f32::from(active);
    let next = amount + (target - amount) * (1. - (-8. * dt).exp());
    if (next - target).abs() < 0.0005 {
        target
    } else {
        next
    }
}

fn animate(
    time: Res<Time>,
    session: Res<Session>,
    progress: Res<PuzzleProgress>,
    inventory: Res<Inventory>,
    options: Option<Res<LaunchOptions>>,
    mut controls: Query<(&mut ControlMotion, &mut Transform)>,
) {
    if session.paused || session.in_scene || session.outcome != Outcome::Exploring {
        return;
    }
    for (mut motion, mut transform) in &mut controls {
        let active = motion.control.active(&progress, &inventory);
        if motion.attempt != session.attempts {
            motion.amount = f32::from(active);
            motion.attempt = session.attempts;
        } else {
            motion.amount = blend(motion.amount, active, time.delta_secs());
        }
        let mut target = motion.rest;
        // Reduced motion preserves the lever/hinge's useful state transition;
        // the ordinary mode adds only a tiny spring settle to the lever handle.
        let spring = if options.as_ref().is_some_and(|o| o.reduced_motion) {
            0.
        } else {
            (motion.amount * std::f32::consts::PI).sin() * 0.035
        };
        match motion.control {
            Control::Freezer => target.rotate_y(-motion.amount * 1.35),
            _ => target.rotate_z(0.7 - motion.amount * 1.4 + spring),
        }
        transform.set_if_neq(target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_animate_both_directions_and_bound_stalled_frames() {
        let first = blend(0., true, 1. / 60.);
        assert!(first > 0. && first < 0.2);
        let mut amount = first;
        for _ in 0..120 {
            amount = blend(amount, true, 1. / 60.);
        }
        assert_eq!(amount, 1.);
        let closing = blend(amount, false, 1. / 60.);
        assert!(closing < 1. && closing > 0.8);
        assert_eq!(blend(0., true, f32::INFINITY), 0.);
        assert_eq!(blend(0., true, 80.), blend(0., true, 0.1));
    }

    #[test]
    fn pause_and_retry_control_the_real_mechanism_system() {
        let mut app = App::new();
        app.insert_resource(Time::<()>::default())
            .init_resource::<Session>()
            .init_resource::<PuzzleProgress>()
            .init_resource::<Inventory>()
            .add_systems(Update, animate);
        let entity = app
            .world_mut()
            .spawn((
                Transform::IDENTITY,
                ControlMotion {
                    control: Control::Freezer,
                    rest: Transform::IDENTITY,
                    amount: 0.,
                    attempt: 1,
                },
            ))
            .id();
        app.world_mut().resource_mut::<Inventory>().keycard = true;
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(0.05));
        app.update();
        let moved = *app.world().get::<Transform>(entity).unwrap();
        assert!(moved.rotation.angle_between(Quat::IDENTITY) > 0.1);
        app.world_mut().resource_mut::<Session>().paused = true;
        app.update();
        assert_eq!(*app.world().get::<Transform>(entity).unwrap(), moved);
        app.world_mut().resource_mut::<Session>().paused = false;
        app.world_mut().resource_mut::<Session>().attempts += 1;
        app.world_mut().resource_mut::<Inventory>().keycard = false;
        app.update();
        assert_eq!(
            *app.world().get::<Transform>(entity).unwrap(),
            Transform::IDENTITY
        );
    }
}
