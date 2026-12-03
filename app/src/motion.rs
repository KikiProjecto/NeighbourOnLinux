//! Render interpolation and eye height only; authoritative collision stays at 60 Hz.
use crate::{
    ai::Neighbor,
    player::{EYE_BELOW_TOP, Player, STAND_HEIGHT, bounded_dt},
};
use bevy::prelude::*;

/// Render-only first-person eye offset, independent of body interpolation.
#[derive(Resource, Default)]
pub struct EyeSmoothing {
    height: Option<f32>,
    attempt: u32,
}

impl EyeSmoothing {
    /// Pass `player.eye().y - player.pos.y` and render delta time, once per frame.
    /// A new attempt always snaps; otherwise freezing preserves the last offset.
    pub fn offset(
        &mut self,
        target_height: f32,
        dt: f32,
        attempt: u32,
        freeze: bool,
        reduced_motion: bool,
    ) -> f32 {
        let standing_eye = STAND_HEIGHT - EYE_BELOW_TOP;
        let target = if target_height.is_finite() {
            target_height.clamp(0.0, standing_eye)
        } else {
            self.height.unwrap_or(standing_eye)
        };
        let Some(current) = self.height.filter(|_| self.attempt == attempt) else {
            self.attempt = attempt;
            self.height = Some(target);
            return target;
        };
        if freeze {
            return current;
        }
        let height = if reduced_motion {
            target
        } else {
            // Exponential easing is independent of render frequency. On crouch,
            // the body shrinks immediately: keep the eye at least 1 cm inside
            // its new top so easing cannot peek through a low ceiling.
            let blend = -(-18.0 * bounded_dt(dt)).exp_m1();
            let eased = current + (target - current) * blend;
            let safe = eased.min(target + EYE_BELOW_TOP - 0.01);
            if (safe - target).abs() < 0.0001 {
                target
            } else {
                safe
            }
        };
        self.height = Some(height);
        height
    }
}

#[derive(Component)]
pub(crate) struct MotionHistory {
    previous: Vec3,
}
impl MotionHistory {
    pub(crate) fn new(position: Vec3) -> Self {
        Self { previous: position }
    }
    pub(crate) fn position(&self, current: Vec3, alpha: f32) -> Vec3 {
        // Ladders, retry and fall recovery teleport, rather than gliding through walls.
        if self.previous.distance_squared(current) > 1. {
            current
        } else {
            self.previous.lerp(current, alpha.clamp(0., 1.))
        }
    }
}
pub(crate) fn record_movement(
    mut players: Query<(&Player, &mut MotionHistory), Without<Neighbor>>,
    mut neighbors: Query<(&Neighbor, &mut MotionHistory), Without<Player>>,
) {
    for (player, mut history) in &mut players {
        history.previous = player.pos;
    }
    for (neighbor, mut history) in &mut neighbors {
        history.previous = neighbor.body.pos;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eye_height(crouching: bool) -> f32 {
        let mut p = Player::new(Vec3::ZERO);
        p.crouching = crouching;
        p.eye().y - p.pos.y
    }

    #[test]
    fn eye_height_eases_monotonically_at_different_render_rates() {
        let crouched = eye_height(true);
        let standing = eye_height(false);
        let mut results = Vec::new();
        for hz in [30, 60, 120] {
            let mut smoothing = EyeSmoothing::default();
            assert_eq!(smoothing.offset(crouched, 0., 1, false, false), crouched);
            let mut previous = crouched;
            for _ in 0..hz / 5 {
                let height = smoothing.offset(standing, 1. / hz as f32, 1, false, false);
                assert!(height > previous && height < standing);
                previous = height;
            }
            results.push(previous);
        }
        assert!(
            results
                .iter()
                .all(|height| (height - results[0]).abs() < 0.00001)
        );
    }

    #[test]
    fn crouching_eye_stays_inside_the_immediately_shortened_collision_body() {
        let mut p = Player::new(Vec3::ZERO);
        let mut smoothing = EyeSmoothing::default();
        smoothing.offset(eye_height(false), 0., 1, false, false);
        p.crouching = true;
        let ceiling = crate::world::Aabb::from_center(
            Vec3::new(0., p.height() + 0.05, 0.),
            Vec3::new(4., 0.1, 4.),
        );
        let mut previous = eye_height(false);
        for _ in 0..60 {
            let height = smoothing.offset(eye_height(true), 1. / 60., 1, false, false);
            assert!(height <= previous && height >= eye_height(true));
            assert!(p.pos.y + height < ceiling.min.y);
            assert!(!p.aabb().overlaps(&ceiling));
            previous = height;
        }
        assert_eq!(previous, eye_height(true));
        assert_eq!(p.height(), crate::player::CROUCH_HEIGHT);
    }

    #[test]
    fn pause_freezes_eye_height_and_resume_continues_from_it() {
        let mut smoothing = EyeSmoothing::default();
        smoothing.offset(eye_height(true), 0., 1, false, false);
        let halfway = smoothing.offset(eye_height(false), 1. / 60., 1, false, false);
        for dt in [1. / 60., 5., f32::NAN] {
            assert_eq!(
                smoothing.offset(eye_height(false), dt, 1, true, false),
                halfway
            );
        }
        assert!(smoothing.offset(eye_height(false), 1. / 60., 1, false, false) > halfway);
    }

    #[test]
    fn attempt_changes_snap_even_while_paused_and_restart_the_easing() {
        let mut smoothing = EyeSmoothing::default();
        smoothing.offset(eye_height(true), 0., 1, false, false);
        smoothing.offset(eye_height(false), 1. / 60., 1, false, false);
        assert_eq!(
            smoothing.offset(eye_height(false), 0., 2, true, false),
            eye_height(false)
        );
        assert_eq!(
            smoothing.offset(eye_height(true), 0., 3, true, false),
            eye_height(true)
        );
        assert!(smoothing.offset(eye_height(false), 1. / 60., 3, false, false) > eye_height(true));
    }

    #[test]
    fn reduced_motion_snaps_and_respects_pause() {
        let mut smoothing = EyeSmoothing::default();
        smoothing.offset(eye_height(true), 0., 1, false, false);
        assert_eq!(
            smoothing.offset(eye_height(false), 1. / 60., 1, false, true),
            eye_height(false)
        );
        assert_eq!(
            smoothing.offset(eye_height(true), 1. / 60., 1, true, true),
            eye_height(false)
        );
        assert_eq!(
            smoothing.offset(eye_height(true), 0., 1, false, true),
            eye_height(true)
        );
    }

    #[test]
    fn invalid_eye_inputs_stay_finite_and_large_dt_is_bounded() {
        let mut smoothing = EyeSmoothing::default();
        assert!(
            smoothing
                .offset(f32::NAN, f32::NAN, 0, false, false)
                .is_finite()
        );
        smoothing.offset(eye_height(true), 0., 1, false, false);
        for dt in [0., -1., f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(
                smoothing.offset(eye_height(false), dt, 1, false, false),
                eye_height(true)
            );
        }
        let mut reference = EyeSmoothing::default();
        reference.offset(eye_height(true), 0., 1, false, false);
        assert_eq!(
            smoothing.offset(eye_height(false), f32::MAX, 1, false, false),
            reference.offset(eye_height(false), 0.1, 1, false, false)
        );
        for target in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::MAX,
            -f32::MAX,
        ] {
            let height = smoothing.offset(target, 1. / 60., 1, false, false);
            assert!(height.is_finite());
            assert!((0.0..=eye_height(false)).contains(&height));
        }
    }

    #[test]
    fn renders_between_fixed_positions_without_changing_the_body() {
        let history = MotionHistory::new(Vec3::ZERO);
        let body = Vec3::new(0.1, 0., 0.);
        for alpha in [0., 0.25, 0.5, 0.75, 1.] {
            assert!((history.position(body, alpha).x - 0.1 * alpha).abs() < 0.00001);
        }
        assert_eq!(body, Vec3::X * 0.1);
    }
    #[test]
    fn ladder_retry_and_fall_recovery_snap_to_the_new_location() {
        let history = MotionHistory::new(Vec3::ZERO);
        for destination in [Vec3::Y * 3.6, Vec3::Z * 28., Vec3::Y * -15.] {
            assert_eq!(history.position(destination, 0.2), destination);
        }
    }
}
