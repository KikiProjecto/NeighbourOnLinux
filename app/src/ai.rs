//! A finite-state neighbor with occluded sight, hearing and graph-based navigation.
use crate::{
    player::Player,
    world::{Aabb, CollisionWorld, HousePlan, NEIGHBOR_SPAWN, RouteScratch, line_of_sight},
};
use bevy::prelude::*;

const STEP_HEIGHT: f32 = 0.26;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AlertState {
    #[default]
    Patrol,
    Investigate,
    Chase,
    Search,
}
#[derive(Component)]
pub struct Neighbor {
    pub body: Player,
    pub state: AlertState,
    pub awareness: f32,
    pub facing: Vec3,
    pub target: Vec3,
    pub walking: bool,
    pub last_capture: Option<Vec3>,
    route: Vec<Vec3>,
    waypoint: usize,
    patrol_index: usize,
    repath_in: f32,
    lost_for: f32,
    search_for: f32,
    hearing_mask: f32,
    noise_interest: f32,
    noise_hold: f32,
    route_candidates: Vec<Aabb>,
    route_search: RouteScratch,
    movement_candidates: Vec<Aabb>,
}
impl Default for Neighbor {
    fn default() -> Self {
        Self {
            body: Player::new(NEIGHBOR_SPAWN),
            state: AlertState::Patrol,
            awareness: 0.,
            facing: Vec3::Z,
            target: NEIGHBOR_SPAWN,
            walking: false,
            last_capture: None,
            route: vec![],
            waypoint: 0,
            patrol_index: 0,
            repath_in: 0.,
            lost_for: 0.,
            search_for: 0.,
            hearing_mask: 0.,
            noise_interest: 0.,
            noise_hold: 0.,
            route_candidates: Vec::new(),
            route_search: RouteScratch::default(),
            movement_candidates: Vec::new(),
        }
    }
}
impl Neighbor {
    /// Environmental masking reduces hearing range without granting knowledge
    /// of the player's location. Loud impacts remain useful during a storm.
    pub fn set_hearing_mask(&mut self, mask: f32) {
        self.hearing_mask = if mask.is_finite() {
            mask.clamp(0., 1.)
        } else {
            0.
        };
    }

    pub fn hear(&mut self, pos: Vec3, loudness: f32, colliders: &[crate::world::Aabb]) {
        if !pos.is_finite()
            || !loudness.is_finite()
            || loudness <= 0.
            || self.state == AlertState::Chase
        {
            return;
        }
        let radius = loudness.min(80.) * (1. - self.hearing_mask * 0.55);
        let distance = self.body.pos.distance(pos);
        if !distance.is_finite() || distance >= radius {
            return;
        }
        // Acoustic attenuation deliberately tests physical solids: an intact
        // pane transmits sight, but still muffles a distraction behind it.
        let wall_factor = if line_of_sight(self.body.eye(), pos + Vec3::Y, colliders) {
            1.
        } else {
            0.45
        };
        let interest = radius * wall_factor - distance;
        let same_source = self.target.distance_squared(pos) < 0.8_f32.powi(2);
        // A fresh loud distraction gets time to read. Background taps and
        // footsteps cannot continually redirect the route before he reaches it.
        if interest > 0.
            && (self.noise_hold <= 0. || same_source || interest >= self.noise_interest * 0.9)
        {
            let changed_target = self.state != AlertState::Investigate || !same_source;
            self.state = AlertState::Investigate;
            self.target = pos;
            self.search_for = 7.;
            if changed_target {
                self.repath_in = 0.;
            }
            self.noise_interest = interest;
            self.noise_hold = 1.5;
            self.awareness = self.awareness.max(0.2);
        }
    }
    pub fn tick(
        &mut self,
        dt: f32,
        player: &Player,
        plan: &HousePlan,
        collision: &CollisionWorld,
    ) -> bool {
        let mut candidates = std::mem::take(&mut self.movement_candidates);
        let caught = self.tick_with_candidates(dt, player, plan, collision, &mut candidates);
        self.movement_candidates = candidates;
        caught
    }

    pub(crate) fn tick_with_candidates(
        &mut self,
        dt: f32,
        player: &Player,
        plan: &HousePlan,
        collision: &CollisionWorld,
        candidates: &mut Vec<Aabb>,
    ) -> bool {
        let colliders = &collision.solids;
        let dt = crate::player::bounded_dt(dt);
        if dt == 0. || !player.pos.is_finite() || !self.body.pos.is_finite() {
            return false;
        }
        self.noise_hold = (self.noise_hold - dt).max(0.);
        self.noise_interest *= (-dt * 0.35).exp();
        let delta = player.eye() - self.body.eye();
        let distance = delta.length();
        let on_property = player.pos.z < 17.0;
        let in_cone = distance < 2.2 || delta.normalize_or_zero().dot(self.facing) > 0.35;
        let range = if player.crouching { 10.0 } else { 18.0 };
        let visible = on_property
            && distance < range
            && in_cone
            && collision.visible(self.body.eye(), player.eye());
        if visible {
            self.awareness =
                (self.awareness + dt * if player.crouching { 0.5 } else { 1.15 }).min(1.);
            self.target = player.pos;
            self.lost_for = 0.;
            self.search_for = 7.;
            if self.awareness >= 0.95 || distance < 3. {
                if self.state != AlertState::Chase {
                    self.repath_in = 0.;
                }
                self.state = AlertState::Chase;
            } else {
                self.state = AlertState::Investigate;
            }
        } else {
            self.awareness = (self.awareness - dt * 0.13).max(0.);
            self.lost_for += dt;
            if self.state == AlertState::Chase && self.lost_for > 2.4 {
                self.state = AlertState::Search;
                self.search_for = 7.;
            }
            if matches!(self.state, AlertState::Search | AlertState::Investigate) {
                self.search_for -= dt;
                if self.search_for <= 0. {
                    self.state = AlertState::Patrol;
                    self.repath_in = 0.;
                }
            }
        }
        if self.state == AlertState::Patrol
            && let Some(&id) = plan
                .patrol
                .get(self.patrol_index % plan.patrol.len().max(1))
        {
            self.target = if self.patrol_index.is_multiple_of(3) {
                self.last_capture.unwrap_or(plan.navigation[id].pos)
            } else {
                plan.navigation[id].pos
            };
            if flat_distance(self.body.pos, self.target) < 0.7
                && (self.body.pos.y - self.target.y).abs() < 0.7
            {
                self.patrol_index += 1;
                self.repath_in = 0.;
            }
        }
        self.repath_in -= dt;
        let direct = (self.target.y - self.body.pos.y).abs() < 0.45
            && clear_body_route(&self.body, self.target, colliders);
        if !direct && self.repath_in <= 0. {
            let body = &self.body;
            let route_candidates = &mut self.route_candidates;
            plan.route_where_with_scratch(self.body.pos, self.target, |from, to| {
                clear_navigation_edge_with_scratch(
                    body,
                    from,
                    to,
                    colliders,
                    route_candidates,
                )
            }, &mut self.route_search, &mut self.route);
            // Replanning midway through a long corridor must not send the
            // neighbor back to the node he just left every 0.9 seconds.
            self.waypoint = usize::from(self.route.get(1).is_some_and(|&next| {
                (next.y - self.body.pos.y).abs() < 0.5
                    && clear_navigation_edge_with_scratch(
                        &self.body,
                        self.body.pos,
                        next,
                        colliders,
                        &mut self.route_candidates,
                    )
            }));
            self.repath_in = 0.9;
        }
        let target = if direct {
            self.target
        } else {
            while self.waypoint < self.route.len()
                && flat_distance(self.body.pos, self.route[self.waypoint]) < 0.5
                && (self.body.pos.y - self.route[self.waypoint].y).abs() < 0.5
            {
                self.waypoint += 1;
            }
            self.route
                .get(self.waypoint)
                .copied()
                .unwrap_or(self.body.pos)
        };
        let to = Vec3::new(target.x - self.body.pos.x, 0., target.z - self.body.pos.z);
        self.walking = to.length() > 0.18;
        if self.walking {
            self.facing = to.normalize();
            let speed = match self.state {
                AlertState::Patrol => 1.7,
                AlertState::Investigate | AlertState::Search => 2.2,
                AlertState::Chase => 5.3,
            };
            let movement = self.facing * (speed * dt).min(to.length());
            self.body.vel.y = (self.body.vel.y - 20. * dt).max(-25.);
            self.body.translate_with_broadphase(
                movement + Vec3::Y * self.body.vel.y * dt,
                colliders,
                STEP_HEIGHT,
                candidates,
            );
            if self.body.on_ground {
                self.body.vel.y = 0.;
            }
        } else {
            self.body.vel.y = (self.body.vel.y - 20. * dt).max(-25.);
            self.body.translate_with_broadphase(
                Vec3::Y * self.body.vel.y * dt,
                colliders,
                STEP_HEIGHT,
                candidates,
            );
            if self.body.on_ground {
                self.body.vel.y = 0.;
            }
        }
        // Seeing through intact glazing does not let the neighbor reach through
        // it. Keep the catch check physical even when optical sight is clear.
        on_property
            && visible
            && distance < 1.35
            && line_of_sight(self.body.eye(), player.eye(), colliders)
    }
    pub fn reset(&mut self, last_capture: Option<Vec3>) {
        *self = Self {
            last_capture,
            ..Self::default()
        };
    }
}
fn flat_distance(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}
// Seeing a destination around a corner does not mean a full-width body fits.
// Use an expanded obstacle segment for movement, keeping optical LOS for sight.
fn clear_body_route(body: &Player, target: Vec3, colliders: &[crate::world::Aabb]) -> bool {
    let margin = crate::player::PLAYER_HALF_WIDTH + 0.06;
    let min_x = body.pos.x.min(target.x) - margin;
    let max_x = body.pos.x.max(target.x) + margin;
    let min_z = body.pos.z.min(target.z) - margin;
    let max_z = body.pos.z.max(target.z) + margin;
    !colliders.iter().any(|bounds| {
        // A low obstacle still needs a step with headroom. Only supporting
        // contact is excluded here; the movement probe validates actual steps.
        if bounds.max.y <= body.pos.y + 0.001 || bounds.min.y >= body.pos.y + body.height() {
            return false;
        }
        if bounds.max.x < min_x
            || bounds.min.x > max_x
            || bounds.max.z < min_z
            || bounds.min.z > max_z
        {
            return false;
        }
        let expanded = crate::world::Aabb {
            min: Vec3::new(bounds.min.x - margin, -1000., bounds.min.z - margin),
            max: Vec3::new(bounds.max.x + margin, 1000., bounds.max.z + margin),
        };
        crate::world::segment_hit(body.pos, target, &expanded).is_some()
    })
}

#[cfg(test)]
fn clear_navigation_edge(
    body: &Player,
    from: Vec3,
    to: Vec3,
    colliders: &[crate::world::Aabb],
) -> bool {
    clear_navigation_edge_with_scratch(body, from, to, colliders, &mut Vec::new())
}

fn clear_navigation_edge_with_scratch(
    body: &Player,
    from: Vec3,
    to: Vec3,
    colliders: &[crate::world::Aabb],
    nearby: &mut Vec<Aabb>,
) -> bool {
    let mut probe = Player::new(from);
    probe.crouching = body.crouching;
    if (from.y - to.y).abs() < 0.01
        && !colliders.iter().any(|bounds| probe.aabb().overlaps(bounds))
        && clear_body_route(&probe, to, colliders)
    {
        return true;
    }

    // A conservative ray can touch an extra riser or a stepable threshold even
    // on a link whose authored endpoints have equal heights. Resolve these
    // ambiguous links with the same body and step controller as actual motion.
    let margin = Vec3::new(
        crate::player::PLAYER_HALF_WIDTH + 0.06,
        0.6,
        crate::player::PLAYER_HALF_WIDTH + 0.06,
    );
    let sweep = crate::world::Aabb {
        min: from.min(to) - margin,
        max: from.max(to) + margin + Vec3::Y * body.height(),
    };
    nearby.clear();
    nearby.extend(
        colliders
            .iter()
            .filter(|bounds| bounds.overlaps(&sweep))
            .copied(),
    );
    // A tread center is not necessarily the supported height of the entire
    // footprint. Lift only onto overlapping support within one legal step;
    // never use vertical penetration resolution to pop through a closed gate.
    let footprint = probe.aabb();
    probe.pos.y = nearby
        .iter()
        .filter(|bounds| {
            bounds.max.y <= from.y + STEP_HEIGHT
                && footprint.min.x < bounds.max.x
                && footprint.max.x > bounds.min.x
                && footprint.min.z < bounds.max.z
                && footprint.max.z > bounds.min.z
        })
        .map(|bounds| bounds.max.y)
        .fold(from.y, f32::max);
    if nearby.iter().any(|bounds| probe.aabb().overlaps(bounds)) {
        return false;
    }
    let steps = (flat_distance(from, to) / 0.1).ceil() as usize + 60;
    for _ in 0..steps {
        let delta = (to - probe.pos).with_y(0.);
        if delta.length() < 0.08 && (probe.pos.y - to.y).abs() < 0.5 {
            return !nearby.iter().any(|bounds| probe.aabb().overlaps(bounds));
        }
        let movement = delta.normalize_or_zero() * delta.length().min(0.1);
        probe.vel.y = (probe.vel.y - 20. / 30.).max(-25.);
        probe.translate(movement + Vec3::Y * probe.vel.y / 30., nearby, STEP_HEIGHT);
        if probe.on_ground {
            probe.vel.y = 0.;
        }
        if probe.pos.y < sweep.min.y || probe.pos.y > sweep.max.y - body.height() {
            return false;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Aabb;
    #[test]
    fn detects_in_front_but_not_through_walls_or_across_safe_street() {
        let plan = HousePlan::default();
        let mut n = Neighbor::default();
        n.body.pos = Vec3::ZERO;
        let p = Player::new(Vec3::new(0., 0., 4.));
        let floor = Aabb::from_center(Vec3::new(0., -0.25, 0.), Vec3::new(40., 0.5, 40.));
        let collision = CollisionWorld {
            solids: vec![floor],
            ..default()
        };
        for _ in 0..60 {
            n.tick(1. / 60., &p, &plan, &collision);
        }
        assert_eq!(n.state, AlertState::Chase);
        let mut n = Neighbor::default();
        n.body.pos = Vec3::ZERO;
        let collision = CollisionWorld {
            solids: vec![Aabb::from_center(
                Vec3::new(0., 1., 2.),
                Vec3::new(8., 4., 0.5),
            )],
            ..default()
        };
        for _ in 0..10 {
            n.tick(1. / 60., &p, &plan, &collision);
        }
        assert_eq!(n.awareness, 0.);
        let p = Player::new(Vec3::new(0., 0., 24.));
        assert!(!n.tick(1. / 60., &p, &plan, &CollisionWorld::default()));
    }
    #[test]
    fn noise_changes_patrol_to_investigation() {
        let mut n = Neighbor::default();
        let pos = n.body.pos + Vec3::X * 3.;
        n.hear(pos, 10., &[]);
        assert_eq!(n.state, AlertState::Investigate);
        assert_eq!(n.target, pos);
    }

    #[test]
    fn a_fresh_loud_distraction_is_not_stolen_by_a_quiet_continuous_tap() {
        let mut neighbor = Neighbor::default();
        let glass = neighbor.body.pos + Vec3::X * 8.;
        let tap = neighbor.body.pos - Vec3::X * 2.;
        neighbor.hear(glass, 24., &[]);
        neighbor.hear(tap, 8., &[]);
        assert_eq!(neighbor.target, glass);
        neighbor.noise_hold = 0.;
        neighbor.hear(tap, 8., &[]);
        assert_eq!(neighbor.target, tap);
        neighbor.state = AlertState::Chase;
        neighbor.hear(glass, 40., &[]);
        assert_eq!(neighbor.target, tap);
    }

    #[test]
    fn storm_masks_ordinary_noise_but_glass_can_still_be_heard_and_walls_still_occlude() {
        let mut neighbor = Neighbor::default();
        let sound = neighbor.body.pos + Vec3::X * 10.;
        neighbor.set_hearing_mask(1.);
        neighbor.hear(sound, 14., &[]);
        assert_eq!(neighbor.state, AlertState::Patrol);
        neighbor.hear(sound, 26., &[]);
        assert_eq!(neighbor.target, sound);
        neighbor.reset(None);
        neighbor.set_hearing_mask(1.);
        let wall = Aabb::from_center(
            neighbor.body.pos + Vec3::new(5., 1., 0.),
            Vec3::new(0.2, 5., 8.),
        );
        neighbor.hear(sound, 26., &[wall]);
        assert_eq!(neighbor.state, AlertState::Patrol);
        neighbor.set_hearing_mask(f32::NAN);
        assert_eq!(neighbor.hearing_mask, 0.);
    }

    #[test]
    fn invalid_time_and_noise_are_inert_and_repeated_sources_keep_the_route() {
        let plan = HousePlan::default();
        let player = Player::new(crate::world::PLAYER_SPAWN);
        let collision = CollisionWorld {
            solids: plan.colliders.clone(),
            ..default()
        };
        let mut neighbor = Neighbor::default();
        let before = neighbor.body.pos;
        for dt in [0., -1., f32::NAN, f32::INFINITY] {
            assert!(!neighbor.tick(dt, &player, &plan, &collision));
            assert_eq!(neighbor.body.pos, before);
        }
        neighbor.hear(Vec3::NAN, 20., &[]);
        neighbor.hear(before + Vec3::X, f32::INFINITY, &[]);
        assert_eq!(neighbor.state, AlertState::Patrol);
        let source = before + Vec3::X * 3.;
        neighbor.hear(source, 12., &[]);
        neighbor.repath_in = 0.65;
        neighbor.hear(source, 12., &[]);
        assert_eq!(neighbor.repath_in, 0.65);
    }

    #[test]
    fn closed_short_edge_selects_and_walks_the_open_detour_then_reopens() {
        let mut plan = HousePlan {
            pieces: vec![],
            colliders: vec![],
            sight_transmitting: vec![],
            rooms: vec![],
            navigation: vec![],
            patrol: vec![],
            underground_start: 0,
        };
        let start = Vec3::ZERO;
        let middle = Vec3::new(2., 0., 0.);
        let goal = Vec3::new(4., 0., 0.);
        let detour = [
            Vec3::new(0., 0., 3.),
            Vec3::new(2., 0., 3.),
            Vec3::new(4., 0., 3.),
        ];
        for position in [start, middle, goal, detour[0], detour[1], detour[2]] {
            plan.node(position);
        }
        for (from, to) in [(0, 1), (1, 2), (0, 3), (3, 4), (4, 5), (5, 2)] {
            plan.link(from, to);
        }
        let floor = Aabb::from_center(Vec3::new(2., -0.25, 1.5), Vec3::new(20., 0.5, 20.));
        let gate = Aabb::from_center(Vec3::new(1., 1.2, 0.), Vec3::new(0.22, 2.4, 1.6));
        let mut collision = CollisionWorld {
            solids: vec![floor, gate],
            ..default()
        };
        let body = Player::new(start);
        for (from, to) in [(start, goal), (goal, start)] {
            let route = plan.route_where(from, to, |a, b| {
                clear_navigation_edge(&body, a, b, &collision.solids)
            });
            assert_eq!(route.len(), 5);
            assert!(route.contains(&detour[1]));
            assert!(!route.contains(&middle));
        }

        let player = Player::new(crate::world::PLAYER_SPAWN);
        let mut neighbor = Neighbor {
            body: Player::new(start),
            state: AlertState::Investigate,
            target: goal,
            search_for: 1000.,
            ..default()
        };
        let mut used_detour = false;
        let mut arrived = false;
        for _ in 0..600 {
            neighbor.tick(1. / 60., &player, &plan, &collision);
            used_detour |= neighbor.body.pos.z > 1.5;
            assert!(!neighbor.body.aabb().overlaps(&gate));
            if neighbor.body.pos.distance(goal) < 0.5 {
                arrived = true;
                break;
            }
        }
        assert!(used_detour && arrived, "stuck at {:?}", neighbor.body.pos);

        // An entirely sealed graph must not fall back to a known blocked link.
        collision.solids.push(Aabb::from_center(
            Vec3::new(0., 1.2, 1.5),
            Vec3::new(2., 2.4, 0.22),
        ));
        assert!(
            plan.route_where(start, goal, |a, b| {
                clear_navigation_edge(&body, a, b, &collision.solids)
            })
            .is_empty()
        );
        collision.solids = vec![floor];
        assert_eq!(
            plan.route_where(start, goal, |a, b| {
                clear_navigation_edge(&body, a, b, &collision.solids)
            }),
            vec![start, middle, goal]
        );
    }

    #[test]
    fn clearance_steps_from_nominal_support_but_requires_full_body_headroom() {
        let body = Player::new(Vec3::ZERO);
        let floor = Aabb::from_center(Vec3::new(1., -0.25, 0.), Vec3::new(10., 0.5, 10.));
        let threshold = Aabb::from_center(Vec3::new(1., 0.1, 0.), Vec3::new(0.5, 0.2, 2.));
        let ceiling = Aabb::from_center(Vec3::new(1., 2., 0.), Vec3::new(3., 0.2, 2.));
        for (from, to) in [(Vec3::ZERO, Vec3::X * 2.), (Vec3::X * 2., Vec3::ZERO)] {
            assert!(clear_navigation_edge(&body, from, to, &[floor, threshold]));
            assert!(!clear_navigation_edge(
                &body,
                from,
                to,
                &[floor, threshold, ceiling]
            ));
            assert!(clear_navigation_edge(
                &body,
                Vec3::X,
                to,
                &[floor, threshold]
            ));
        }

        let plan = HousePlan::default();
        let last_tread = Vec3::new(-8., crate::basement::FLOOR, -9.475);
        let landing = crate::basement::cell_center(5, 5);
        for (from, to) in [(last_tread, landing), (landing, last_tread)] {
            assert!(
                clear_navigation_edge(&body, from, to, &plan.colliders),
                "nominal basement tread rejected: {from:?} -> {to:?}"
            );
        }
    }

    #[test]
    fn clearance_filter_preserves_house_floors_and_underground_routes_both_directions() {
        let plan = HousePlan::default();
        let body = Player::new(NEIGHBOR_SPAWN);
        let destinations = (0..=5)
            .map(|level| {
                Vec3::new(
                    2.5,
                    crate::world::FLOOR_Y + level as f32 * crate::world::STOREY,
                    5.2,
                )
            })
            .chain(crate::basement::ROOMS.iter().map(|room| room.center()));
        for destination in destinations {
            for (from, to) in [(body.pos, destination), (destination, body.pos)] {
                let route = plan.route_where(from, to, |a, b| {
                    clear_navigation_edge(&body, a, b, &plan.colliders)
                });
                assert!(
                    !route.is_empty(),
                    "disconnected {from:?} -> {to:?}; rejected authored links: {:?}",
                    plan.route(from, to)
                        .windows(2)
                        .filter(|pair| {
                            !clear_navigation_edge(&body, pair[0], pair[1], &plan.colliders)
                        })
                        .map(|pair| {
                            let mut probe = Player::new(pair[0]);
                            probe.crouching = body.crouching;
                            let hits: Vec<_> = plan
                                .colliders
                                .iter()
                                .filter(|bounds| !clear_body_route(&probe, pair[1], &[**bounds]))
                                .collect();
                            (pair[0], pair[1], hits)
                        })
                        .collect::<Vec<_>>()
                );
            }
        }
    }

    #[test]
    fn neighbor_can_follow_the_stairs_and_navigate_to_a_distant_underground_room() {
        let plan = HousePlan::default();
        let collision = CollisionWorld {
            solids: plan.colliders.clone(),
            ..default()
        };
        let mut neighbor = Neighbor::default();
        neighbor.body.pos = Vec3::new(-8., crate::world::FLOOR_Y, -4.4);
        let player = Player::new(crate::world::PLAYER_SPAWN);
        for destination in [
            crate::basement::cell_center(5, 5),
            Vec3::new(-8., crate::world::FLOOR_Y, -4.4),
            crate::basement::cell_center(0, 0),
        ] {
            neighbor.state = AlertState::Investigate;
            neighbor.target = destination;
            neighbor.search_for = 1000.;
            neighbor.repath_in = 0.;
            let mut arrived = false;
            for _ in 0..12000 {
                neighbor.tick(1. / 60., &player, &plan, &collision);
                if flat_distance(neighbor.body.pos, destination) < 0.6
                    && (neighbor.body.pos.y - destination.y).abs() < 0.6
                {
                    arrived = true;
                    break;
                }
            }
            assert!(
                arrived,
                "neighbor stuck at {:?}, heading to {destination:?}",
                neighbor.body.pos
            );
        }
    }
}
