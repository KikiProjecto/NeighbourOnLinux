use bevy::prelude::*;

use crate::world::Aabb;

pub const PLAYER_HALF_WIDTH: f32 = 0.35;
pub const STAND_HEIGHT: f32 = 1.8;
pub const CROUCH_HEIGHT: f32 = 1.1;
pub(crate) const EYE_BELOW_TOP: f32 = 0.15;
const GRAVITY: f32 = 20.0;
const JUMP_SPEED: f32 = 7.2;
const WALK_SPEED: f32 = 4.5;
const RUN_SPEED: f32 = 7.0;
const CROUCH_SPEED: f32 = 2.0;
const GROUND_ACCEL: f32 = 40.0;
const AIR_ACCEL: f32 = 10.0;
const STEP_HEIGHT: f32 = 0.45;
const LOOK_SENSITIVITY: f32 = 0.0025;
const COYOTE_TIME: f32 = 0.10;
const JUMP_BUFFER_TIME: f32 = 0.12;
const MAX_DT: f32 = 0.10;
const COLLISION_SUBSTEP_DISTANCE: f32 = 0.2;
const MAX_COLLISION_SUBSTEPS: usize = 64;
const MAX_COLLISION_DISTANCE: f32 = COLLISION_SUBSTEP_DISTANCE * MAX_COLLISION_SUBSTEPS as f32;
pub(crate) const MAX_PITCH: f32 = 1.45;

pub struct MoveInput {
    pub forward: f32,
    pub strafe: f32,
    /// A press or held button; only its rising edge queues a jump.
    pub jump: bool,
    pub run: bool,
    pub crouch: bool,
    pub look: Vec2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct StepEvents {
    pub jumped: bool,
    pub landing_speed: Option<f32>,
}

#[derive(Component, Debug)]
pub struct Player {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub crouching: bool,
    jump_held: bool,
    jump_buffer: f32,
    coyote_time: f32,
    events: StepEvents,
}

impl Player {
    pub fn new(pos: Vec3) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            on_ground: false,
            crouching: false,
            jump_held: false,
            jump_buffer: 0.0,
            coyote_time: 0.0,
            events: StepEvents::default(),
        }
    }

    pub fn height(&self) -> f32 {
        if self.crouching {
            CROUCH_HEIGHT
        } else {
            STAND_HEIGHT
        }
    }

    pub fn aabb(&self) -> Aabb {
        Aabb {
            min: self.pos + Vec3::new(-PLAYER_HALF_WIDTH, 0.0, -PLAYER_HALF_WIDTH),
            max: self.pos + Vec3::new(PLAYER_HALF_WIDTH, self.height(), PLAYER_HALF_WIDTH),
        }
    }

    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::new(0.0, self.height() - EYE_BELOW_TOP, 0.0)
    }

    pub fn forward(&self) -> Vec3 {
        let pitch_cos = self.pitch.cos();
        Vec3::new(
            -self.yaw.sin() * pitch_cos,
            self.pitch.sin(),
            -self.yaw.cos() * pitch_cos,
        )
    }

    pub fn forward_flat(&self) -> Vec3 {
        Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos())
    }

    fn right_flat(&self) -> Vec3 {
        Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin())
    }

    pub fn step(&mut self, dt: f32, input: &MoveInput, colliders: &[Aabb]) {
        self.step_with_descent_limit(dt, input, colliders, None);
    }

    /// Cap downward velocity after gravity and before integrating vertical movement.
    /// `None` preserves normal movement; only finite positive limits are accepted.
    pub fn step_with_descent_limit(
        &mut self,
        dt: f32,
        input: &MoveInput,
        colliders: &[Aabb],
        descent_limit: Option<f32>,
    ) {
        self.step_with_wind(dt, input, colliders, descent_limit, Vec3::ZERO);
    }

    /// Wind is a bounded drift velocity, with a gentle vertical acceleration.
    /// It enters the target velocity before movement and respects all solids.
    pub fn step_with_wind(
        &mut self,
        dt: f32,
        input: &MoveInput,
        colliders: &[Aabb],
        descent_limit: Option<f32>,
        wind: Vec3,
    ) {
        self.step_with_wind_inner(dt, input, colliders, descent_limit, wind, None);
    }

    /// Production movement reuses a caller-owned buffer for the colliders near
    /// this tick's conservative swept body bounds. The slice-based public
    /// method above remains useful for small standalone simulations.
    pub(crate) fn step_with_wind_broadphase(
        &mut self,
        dt: f32,
        input: &MoveInput,
        colliders: &[Aabb],
        descent_limit: Option<f32>,
        wind: Vec3,
        candidates: &mut Vec<Aabb>,
    ) {
        self.step_with_wind_inner(
            dt,
            input,
            colliders,
            descent_limit,
            wind,
            Some(candidates),
        );
    }

    fn step_with_wind_inner(
        &mut self,
        dt: f32,
        input: &MoveInput,
        colliders: &[Aabb],
        descent_limit: Option<f32>,
        wind: Vec3,
        mut candidate_buffer: Option<&mut Vec<Aabb>>,
    ) {
        self.events = StepEvents::default();
        let dt = bounded_dt(dt);
        if dt == 0.0 {
            return;
        }
        self.yaw -= finite_or_zero(input.look.x) * LOOK_SENSITIVITY;
        self.pitch = (self.pitch - finite_or_zero(input.look.y) * LOOK_SENSITIVITY)
            .clamp(-MAX_PITCH, MAX_PITCH);

        self.jump_buffer = if input.jump && !self.jump_held {
            JUMP_BUFFER_TIME
        } else {
            (self.jump_buffer - dt).max(0.0)
        };
        self.jump_held = input.jump;
        self.coyote_time = if self.on_ground {
            COYOTE_TIME
        } else {
            (self.coyote_time - dt).max(0.0)
        };
        // A low ceiling must not allow standing up through solid geometry.
        let was_crouching = self.crouching;
        self.crouching = input.crouch;
        if was_crouching && !input.crouch {
            let stand_clearance = if let Some(buffer) = candidate_buffer.as_deref_mut() {
                let bounds = swept_body_bounds(self.pos, Vec3::ZERO, STAND_HEIGHT, 0.);
                collect_collision_candidates(colliders, bounds, buffer)
            } else {
                colliders
            };
            if stand_clearance
                .iter()
                .any(|collider| self.aabb().overlaps(collider))
            {
                self.crouching = true;
            }
        }

        let mut wish = self.forward_flat() * finite_or_zero(input.forward).clamp(-1.0, 1.0)
            + self.right_flat() * finite_or_zero(input.strafe).clamp(-1.0, 1.0);
        if wish.length_squared() > 0.0 {
            wish = wish.normalize();
        }
        let speed = if self.crouching {
            CROUCH_SPEED
        } else if input.run {
            RUN_SPEED
        } else {
            WALK_SPEED
        };
        let accel = if self.on_ground {
            GROUND_ACCEL
        } else {
            AIR_ACCEL
        };
        let wind = if wind.is_finite() {
            wind.clamp_length_max(12.)
        } else {
            Vec3::ZERO
        };
        self.vel.x = approach(self.vel.x, wish.x * speed + wind.x, accel * dt);
        self.vel.z = approach(self.vel.z, wish.z * speed + wind.z, accel * dt);
        self.vel.y += wind.y * dt;
        self.vel.y -= GRAVITY * dt;
        if self.on_ground || self.coyote_time > 0.0 {
            self.try_jump();
        }
        if let Some(limit) = descent_limit.filter(|limit| limit.is_finite() && *limit > 0.) {
            self.vel.y = self.vel.y.max(-limit);
        }

        let was_grounded = self.on_ground;
        let landing_speed = (-self.vel.y).max(0.);
        self.on_ground = false;
        let horizontal = bounded_horizontal_delta(Vec3::new(
            self.vel.x * dt,
            0.0,
            self.vel.z * dt,
        ));
        let vertical = bounded_vertical_delta(self.vel.y * dt);
        let movement = horizontal + Vec3::Y * vertical;
        let colliders = if let Some(buffer) = candidate_buffer.as_deref_mut() {
            let bounds = swept_body_bounds(self.pos, movement, STAND_HEIGHT, STEP_HEIGHT);
            collect_collision_candidates(colliders, bounds, buffer)
        } else {
            colliders
        };
        self.move_horizontal_with_step(horizontal, colliders, STEP_HEIGHT);
        self.move_vertical(vertical, colliders);
        // Landing can happen during this tick, after the initial jump check.
        if self.on_ground {
            if !was_grounded {
                self.events.landing_speed = Some(landing_speed);
            }
            self.try_jump();
        }
    }

    fn try_jump(&mut self) {
        if self.jump_buffer > 0.0 {
            self.vel.y = JUMP_SPEED;
            self.on_ground = false;
            // Both allowances are single-use, even if jump remains held.
            self.jump_buffer = 0.0;
            self.coyote_time = 0.0;
            self.events.jumped = true;
        }
    }

    pub(crate) fn step_events(&self) -> StepEvents {
        self.events
    }

    pub fn translate(&mut self, delta: Vec3, colliders: &[Aabb], step_height: f32) {
        if !delta.is_finite() || !step_height.is_finite() {
            return;
        }
        let horizontal = bounded_horizontal_delta(Vec3::new(delta.x, 0.0, delta.z));
        let vertical = bounded_vertical_delta(delta.y);
        self.move_horizontal_with_step(horizontal, colliders, step_height);
        self.on_ground = false;
        self.move_vertical(vertical, colliders);
    }

    /// Bounded collision-query variant for fixed-step actor movement.
    pub(crate) fn translate_with_broadphase(
        &mut self,
        delta: Vec3,
        colliders: &[Aabb],
        step_height: f32,
        candidates: &mut Vec<Aabb>,
    ) {
        if !delta.is_finite() || !step_height.is_finite() {
            return;
        }
        let horizontal = bounded_horizontal_delta(Vec3::new(delta.x, 0.0, delta.z));
        let vertical = bounded_vertical_delta(delta.y);
        let movement = horizontal + Vec3::Y * vertical;
        let bounds = swept_body_bounds(self.pos, movement, self.height(), step_height);
        let colliders = collect_collision_candidates(colliders, bounds, candidates);
        self.move_horizontal_with_step(horizontal, colliders, step_height);
        self.on_ground = false;
        self.move_vertical(vertical, colliders);
    }

    fn move_horizontal_with_step(&mut self, delta: Vec3, colliders: &[Aabb], step_height: f32) {
        let delta = bounded_horizontal_delta(delta);
        let steps = collision_substeps(delta);
        let delta = delta / steps as f32;
        for _ in 0..steps {
            self.pos.x += delta.x;
            self.resolve_horizontal(0, delta.x, colliders, step_height);
            self.pos.z += delta.z;
            self.resolve_horizontal(2, delta.z, colliders, step_height);
        }
    }

    fn resolve_horizontal(
        &mut self,
        axis: usize,
        amount: f32,
        colliders: &[Aabb],
        step_height: f32,
    ) {
        if amount == 0.0 {
            return;
        }
        for collider in colliders {
            if !self.aabb().overlaps(collider) {
                continue;
            }
            let rise = collider.max.y - self.pos.y;
            if rise > 0.0 && rise <= step_height && self.pos.y + self.height() > collider.max.y {
                let previous_y = self.pos.y;
                // A threshold can consist of stacked soil and floor slabs. Step to
                // the highest overlapping surface within reach in one operation.
                // Testing the lower slab first would reject the still-overlapping
                // upper slab forever, even though the combined rise is small.
                let body = self.aabb();
                self.pos.y = colliders
                    .iter()
                    .filter(|other| {
                        body.overlaps(other)
                            && other.max.y > previous_y
                            && other.max.y - previous_y <= step_height
                    })
                    .map(|other| other.max.y)
                    .fold(collider.max.y, f32::max);
                if !colliders.iter().any(|other| self.aabb().overlaps(other)) {
                    continue;
                }
                self.pos.y = previous_y;
            }
            if axis == 0 {
                if amount > 0.0 {
                    self.pos.x = collider.min.x - PLAYER_HALF_WIDTH - 0.001;
                } else {
                    self.pos.x = collider.max.x + PLAYER_HALF_WIDTH + 0.001;
                }
            } else if amount > 0.0 {
                self.pos.z = collider.min.z - PLAYER_HALF_WIDTH - 0.001;
            } else {
                self.pos.z = collider.max.z + PLAYER_HALF_WIDTH + 0.001;
            }
        }
    }

    fn move_vertical(&mut self, dy: f32, colliders: &[Aabb]) {
        let dy = bounded_vertical_delta(dy);
        let steps = collision_substeps(Vec3::new(0.0, dy, 0.0));
        let dy = dy / steps as f32;
        for _ in 0..steps {
            self.pos.y += dy;
            for collider in colliders {
                if !self.aabb().overlaps(collider) {
                    continue;
                }
                if dy > 0.0 {
                    self.pos.y = collider.min.y - self.height() - 0.001;
                } else {
                    self.pos.y = collider.max.y;
                    self.on_ground = true;
                }
                self.vel.y = 0.0;
            }
        }
    }
}

/// Ignore invalid/paused time and bound catch-up work without enlarging collision substeps.
pub(crate) fn bounded_dt(dt: f32) -> f32 {
    if dt.is_finite() {
        dt.clamp(0.0, MAX_DT)
    } else {
        0.0
    }
}

fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

fn collision_substeps(delta: Vec3) -> usize {
    ((delta.length() / COLLISION_SUBSTEP_DISTANCE).ceil() as usize)
        .clamp(1, MAX_COLLISION_SUBSTEPS)
}

fn bounded_horizontal_delta(delta: Vec3) -> Vec3 {
    let horizontal = Vec2::new(delta.x, delta.z);
    let scale = horizontal.abs().max_element();
    if scale > MAX_COLLISION_DISTANCE {
        let scaled = horizontal / scale;
        let direction = scaled / scaled.length();
        let bounded = direction * MAX_COLLISION_DISTANCE;
        Vec3::new(bounded.x, 0.0, bounded.y)
    } else {
        Vec3::new(horizontal.x, 0.0, horizontal.y)
    }
}

fn bounded_vertical_delta(delta: f32) -> f32 {
    delta.clamp(-MAX_COLLISION_DISTANCE, MAX_COLLISION_DISTANCE)
}

fn swept_body_bounds(position: Vec3, movement: Vec3, height: f32, step_height: f32) -> Aabb {
    let end = position + movement;
    let horizontal_margin = PLAYER_HALF_WIDTH + 0.002;
    Aabb {
        min: Vec3::new(
            position.x.min(end.x) - horizontal_margin,
            position.y.min(end.y) - 0.002,
            position.z.min(end.z) - horizontal_margin,
        ),
        max: Vec3::new(
            position.x.max(end.x) + horizontal_margin,
            position.y.max(end.y) + height + step_height + 0.002,
            position.z.max(end.z) + horizontal_margin,
        ),
    }
}

fn collect_collision_candidates<'a>(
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

fn approach(current: f32, target: f32, max_delta: f32) -> f32 {
    if current < target {
        (current + max_delta).min(target)
    } else {
        (current - max_delta).max(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DT: f32 = 1.0 / 60.0;

    fn idle(crouch: bool) -> MoveInput {
        MoveInput {
            forward: 0.,
            strafe: 0.,
            jump: false,
            run: false,
            crouch,
            look: Vec2::ZERO,
        }
    }

    fn floor() -> Aabb {
        Aabb::from_center(Vec3::new(0., -0.25, 0.), Vec3::new(20., 0.5, 20.))
    }

    fn walk_off_ledge() -> Player {
        let ledge = Aabb {
            min: Vec3::new(-5., -1., -5.),
            max: Vec3::new(0., 0., 5.),
        };
        let mut p = Player::new(Vec3::new(-0.4, 0., 0.));
        p.step(DT, &idle(false), &[ledge]);
        assert!(p.on_ground);
        let mut input = idle(false);
        input.strafe = 1.;
        input.run = true;
        for _ in 0..30 {
            p.step(DT, &input, &[ledge]);
            if !p.on_ground {
                assert!(p.pos.x >= PLAYER_HALF_WIDTH);
                return p;
            }
        }
        panic!("did not leave the ledge: {p:?}");
    }

    #[test]
    fn buffered_press_jumps_on_landing_without_another_press() {
        let mut p = Player::new(Vec3::Y * 0.3);
        p.vel.y = -4.;
        let mut input = idle(false);
        input.jump = true;
        p.step(DT, &input, &[floor()]);
        assert!(p.vel.y < 0.);
        input.jump = false;
        for _ in 0..6 {
            p.step(DT, &input, &[floor()]);
            if p.vel.y > 0. {
                assert_eq!(p.vel.y, JUMP_SPEED);
                assert_eq!(p.pos.y, 0.);
                assert!(!p.on_ground);
                p.step(DT, &input, &[floor()]);
                assert!(p.pos.y > 0.);
                return;
            }
        }
        panic!("buffered jump was lost on landing: {p:?}");
    }

    #[test]
    fn buffered_press_expires_before_a_late_landing() {
        let mut p = Player::new(Vec3::Y * 1.5);
        let mut input = idle(false);
        input.jump = true;
        p.step(DT, &input, &[floor()]);
        input.jump = false;
        for _ in 0..90 {
            p.step(DT, &input, &[floor()]);
            assert!(p.vel.y <= 0.);
        }
        assert!(p.on_ground);
        assert_eq!(p.pos.y, 0.);
    }

    #[test]
    fn coyote_jump_is_available_briefly_and_consumed_once() {
        let mut p = walk_off_ledge();
        for _ in 0..3 {
            p.step(DT, &idle(false), &[]);
        }
        let mut input = idle(false);
        input.jump = true;
        p.step(DT, &input, &[]);
        assert_eq!(p.vel.y, JUMP_SPEED);
        assert!(!p.on_ground);
        input.jump = false;
        p.step(DT, &input, &[]);
        let speed = p.vel.y;
        input.jump = true;
        p.step(DT, &input, &[]);
        assert!(p.vel.y < speed, "a second press granted an air jump");
    }

    #[test]
    fn coyote_window_expires_and_spawning_airborne_grants_no_jump() {
        let mut p = walk_off_ledge();
        for _ in 0..7 {
            p.step(DT, &idle(false), &[]);
        }
        let mut input = idle(false);
        input.jump = true;
        p.step(DT, &input, &[]);
        assert!(p.vel.y < 0.);
        let mut airborne = Player::new(Vec3::Y);
        airborne.step(DT, &input, &[]);
        assert!(airborne.vel.y < 0.);
    }

    #[test]
    fn holding_jump_does_not_repeat_on_landing_but_a_new_press_does() {
        let mut p = Player::new(Vec3::ZERO);
        p.step(DT, &idle(false), &[floor()]);
        let mut input = idle(false);
        input.jump = true;
        let mut jumps = 0;
        for _ in 0..180 {
            let previous_speed = p.vel.y;
            p.step(DT, &input, &[floor()]);
            if previous_speed <= 0. && p.vel.y > 0. {
                jumps += 1;
            }
        }
        assert_eq!(jumps, 1);
        assert!(p.on_ground);
        input.jump = false;
        p.step(DT, &input, &[floor()]);
        input.jump = true;
        p.step(DT, &input, &[floor()]);
        assert_eq!(p.vel.y, JUMP_SPEED);
    }

    #[test]
    fn crouch_cannot_stand_through_a_low_ceiling() {
        let floor = Aabb::from_center(Vec3::new(0., -0.25, 0.), Vec3::new(10., 0.5, 10.));
        let ceiling = Aabb::from_center(Vec3::new(0., 1.6, 0.), Vec3::new(4., 0.3, 4.));
        let mut p = Player::new(Vec3::ZERO);
        p.crouching = true;
        p.step(1. / 60., &idle(false), &[floor, ceiling]);
        assert!(p.crouching);
        assert!(p.pos.y.abs() < 0.01);
    }

    #[test]
    fn crouch_releases_only_after_the_whole_body_clears_the_ceiling() {
        let ceiling = Aabb::from_center(Vec3::new(0., 1.6, 0.), Vec3::new(2., 0.3, 4.));
        let solids = [floor(), ceiling];
        let mut p = Player::new(Vec3::ZERO);
        p.crouching = true;
        let mut input = idle(false);
        input.strafe = 1.;
        for _ in 0..90 {
            p.step(DT, &input, &solids);
            assert!(!solids.iter().any(|c| p.aabb().overlaps(c)));
            if p.pos.x - PLAYER_HALF_WIDTH < ceiling.max.x {
                assert!(p.crouching);
            }
        }
        assert!(!p.crouching);
        assert!(p.pos.x - PLAYER_HALF_WIDTH >= ceiling.max.x);
    }

    #[test]
    fn diagonal_stacked_step_corners_are_walkable_in_either_collider_order() {
        let lower = Aabb {
            min: Vec3::new(0.5, 0., 0.5),
            max: Vec3::new(2., 0.12, 2.),
        };
        let upper = Aabb {
            min: Vec3::new(0.5, 0.12, 0.5),
            max: Vec3::new(2., 0.3, 2.),
        };
        for solids in [[floor(), lower, upper], [upper, lower, floor()]] {
            let mut p = Player::new(Vec3::ZERO);
            let mut input = idle(false);
            input.forward = -1.;
            input.strafe = 1.;
            for _ in 0..30 {
                p.step(DT, &input, &solids);
                assert!(!solids.iter().any(|c| p.aabb().overlaps(c)), "{p:?}");
            }
            assert!(p.pos.x > 1. && p.pos.z > 1., "blocked at {p:?}");
            assert!((p.pos.y - 0.3).abs() < 0.001);
        }
    }

    #[test]
    fn stepping_respects_headroom_and_allows_the_crouched_route() {
        let step = Aabb {
            min: Vec3::new(0.5, 0., -2.),
            max: Vec3::new(3., 0.3, 2.),
        };
        let ceiling = Aabb {
            min: Vec3::new(-1., 1.9, -2.),
            max: Vec3::new(3., 2.1, 2.),
        };
        let solids = [floor(), step, ceiling];
        for crouch in [false, true] {
            let mut p = Player::new(Vec3::ZERO);
            let mut input = idle(crouch);
            input.strafe = 1.;
            for _ in 0..60 {
                p.step(DT, &input, &solids);
                assert!(!solids.iter().any(|c| p.aabb().overlaps(c)), "{p:?}");
                assert!(p.eye().y < ceiling.min.y);
            }
            if crouch {
                assert!(p.pos.x > 1.);
                assert!((p.pos.y - 0.3).abs() < 0.001);
            } else {
                assert!(p.pos.x + PLAYER_HALF_WIDTH <= step.min.x);
                assert_eq!(p.pos.y, 0.);
            }
        }
    }

    #[test]
    fn high_speed_translation_does_not_tunnel_through_thin_walls() {
        let wall = Aabb::from_center(Vec3::new(2., 1., 0.), Vec3::new(0.1, 3., 8.));
        let mut p = Player::new(Vec3::ZERO);
        p.translate(Vec3::X * 20., &[wall], 0.);
        assert!(p.pos.x < 1.61);
    }

    #[test]
    fn high_speed_vertical_translation_does_not_tunnel_through_floor_or_ceiling() {
        let ceiling = Aabb::from_center(Vec3::new(0., 2.1, 0.), Vec3::new(4., 0.02, 4.));
        let mut p = Player::new(Vec3::ZERO);
        p.translate(Vec3::Y * 20., &[floor(), ceiling], 0.);
        assert!(p.pos.y + p.height() <= ceiling.min.y);
        assert!(!p.aabb().overlaps(&ceiling));
        p.translate(Vec3::NEG_Y * 20., &[floor(), ceiling], 0.);
        assert_eq!(p.pos.y, 0.);
        assert!(p.on_ground);
    }

    #[test]
    fn invalid_or_zero_dt_is_inert_and_does_not_consume_a_jump_press() {
        let mut p = Player::new(Vec3::ZERO);
        p.step(DT, &idle(false), &[floor()]);
        let mut input = idle(true);
        input.forward = 1.;
        input.jump = true;
        input.look = Vec2::ONE;
        for dt in [0., -1., f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            p.step(dt, &input, &[floor()]);
            assert_eq!(p.pos, Vec3::ZERO);
            assert_eq!(p.vel, Vec3::ZERO);
            assert_eq!(p.yaw, 0.);
            assert_eq!(p.pitch, 0.);
            assert!(!p.crouching);
            assert!(p.on_ground);
        }
        p.step(DT, &input, &[floor()]);
        assert_eq!(p.vel.y, JUMP_SPEED);
    }

    #[test]
    fn oversized_dt_is_bounded_without_tunneling() {
        let wall = Aabb::from_center(Vec3::new(0.8, 1., 0.), Vec3::new(0.02, 3., 8.));
        let solids = [floor(), wall];
        let mut reference = Player::new(Vec3::ZERO);
        let mut stalled = Player::new(Vec3::ZERO);
        let mut input = idle(false);
        input.strafe = 1.;
        input.run = true;
        reference.vel.x = RUN_SPEED;
        stalled.vel.x = RUN_SPEED;
        reference.step(MAX_DT, &input, &solids);
        stalled.step(f32::MAX, &input, &solids);
        assert_eq!(reference.pos, stalled.pos);
        assert_eq!(reference.vel, stalled.vel);
        assert!(stalled.pos.x + PLAYER_HALF_WIDTH < wall.min.x);
        assert!(stalled.pos.is_finite() && stalled.vel.is_finite());
    }

    #[test]
    fn nonfinite_input_and_translation_do_not_poison_the_body() {
        let mut p = Player::new(Vec3::ZERO);
        let mut input = idle(false);
        input.forward = f32::NAN;
        input.strafe = f32::INFINITY;
        input.look = Vec2::new(f32::NEG_INFINITY, f32::NAN);
        p.step(DT, &input, &[floor()]);
        assert!(p.pos.is_finite() && p.vel.is_finite());
        assert!(p.yaw.is_finite() && p.pitch.is_finite());
        for delta in [Vec3::splat(f32::NAN), Vec3::splat(f32::INFINITY)] {
            p.translate(delta, &[floor()], STEP_HEIGHT);
            assert_eq!(p.pos, Vec3::ZERO);
        }
    }

    #[test]
    fn glide_caps_real_distance_before_movement_even_when_opened_in_a_fast_fall() {
        let mut p = Player::new(Vec3::Y * 20.);
        p.vel.y = -24.;
        let start = p.pos.y;
        for _ in 0..60 {
            let before = p.pos.y;
            p.step_with_descent_limit(DT, &idle(false), &[], Some(3.));
            assert!((before - p.pos.y - 3. * DT).abs() < 0.00001);
            assert_eq!(p.vel.y, -3.);
        }
        assert!((start - p.pos.y - 3.).abs() < 0.0001);
        p.step(DT, &idle(false), &[]);
        assert!(p.vel.y < -3., "closing the umbrella restores gravity");
    }

    #[test]
    fn glide_preserves_jump_ascent_and_still_lands_on_solids() {
        let mut p = Player::new(Vec3::ZERO);
        p.on_ground = true;
        let mut input = idle(false);
        input.jump = true;
        p.step_with_descent_limit(DT, &input, &[floor()], Some(3.));
        assert_eq!(p.vel.y, JUMP_SPEED);
        assert!(p.pos.y > 0.);
        input.jump = false;
        for _ in 0..180 {
            p.step_with_descent_limit(DT, &input, &[floor()], Some(3.));
        }
        assert!(p.on_ground);
        assert_eq!(p.pos.y, 0.);
        assert_eq!(p.vel.y, 0.);
    }

    #[test]
    fn movement_edges_report_one_jump_and_one_landing_without_held_key_repeats() {
        let mut p = Player::new(Vec3::ZERO);
        p.on_ground = true;
        let mut input = idle(false);
        input.jump = true;
        let (mut jumps, mut landings) = (0, 0);
        for _ in 0..180 {
            p.step(DT, &input, &[floor()]);
            let events = p.step_events();
            jumps += usize::from(events.jumped);
            if let Some(speed) = events.landing_speed {
                assert!(speed > 6.);
                landings += 1;
            }
        }
        assert_eq!((jumps, landings), (1, 1));
        let mut buffered = Player::new(Vec3::Y * 0.04);
        buffered.vel.y = -4.;
        buffered.step(DT, &input, &[floor()]);
        assert!(buffered.step_events().jumped);
        assert!(buffered.step_events().landing_speed.is_some());
        assert_eq!(buffered.vel.y, JUMP_SPEED);
    }

    #[test]
    fn wind_drift_uses_collision_and_never_bypasses_the_real_glide_cap() {
        let wall = Aabb::from_center(Vec3::new(1., 2., 0.), Vec3::new(0.08, 8., 8.));
        let mut p = Player::new(Vec3::Y * 5.);
        p.vel.y = -20.;
        let start = p.pos.y;
        for _ in 0..60 {
            p.step_with_wind(DT, &idle(false), &[wall], Some(3.), Vec3::new(9., -6., 0.));
            assert!(!p.aabb().overlaps(&wall));
            assert!(p.vel.y >= -3.);
        }
        assert!(p.pos.x > 0.2 && p.pos.x + PLAYER_HALF_WIDTH < wall.min.x);
        assert!((start - p.pos.y - 3.).abs() < 0.0001);
        let mut invalid = Player::new(Vec3::Y * 5.);
        invalid.step_with_wind(DT, &idle(false), &[], None, Vec3::splat(f32::NAN));
        assert!(invalid.pos.is_finite() && invalid.vel.is_finite());
        assert_eq!(invalid.pos.x, 0.);
    }
}
