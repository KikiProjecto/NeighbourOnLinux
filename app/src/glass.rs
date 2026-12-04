//! Original front-window glazing. Sill piece indices are stable save IDs;
//! panes and a fixed shard pool are separate entities, never house pieces.
use crate::{
    LaunchOptions,
    ai::Neighbor,
    audio::SoundCue,
    game::{GameSet, Outcome, Session},
    items::{Inventory, ItemKind},
    player::Player,
    world::{Aabb, CollisionWorld, HousePlan, segment_hit},
};
use bevy::{ecs::system::SystemParam, prelude::*, transform::TransformSystems};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const MAX_SHARDS: usize = 96;
const SHARDS_PER_BREAK: usize = 12;
const SHARD_SECONDS: f32 = 3.5;
const BREAK_SPEED: f32 = 6.;
const STRIKE_REACH: f32 = 2.6;

pub struct GlassPlugin;
impl Plugin for GlassPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GlassState>()
            .add_systems(Startup, setup.after(GameSet::Setup))
            .add_systems(
                Update,
                crowbar
                    .after(GameSet::Interact)
                    .before(GameSet::Presentation),
            )
            .add_systems(PostUpdate, visuals.before(TransformSystems::Propagate));
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct GlassSnapshot {
    #[serde(default)]
    pub broken: Vec<usize>,
}
impl GlassSnapshot {
    pub fn validate(&self, plan: &HousePlan) -> Result<(), String> {
        GlassState::from_plan(plan).validate(self)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Pane {
    pub id: usize,
    pub bounds: Aabb,
}
#[derive(Clone, Copy)]
struct BreakEffect {
    position: Vec3,
    impulse: Vec3,
    serial: u64,
}
#[derive(Resource, Default)]
pub struct GlassState {
    panes: Vec<Pane>,
    broken: BTreeSet<usize>,
    attempt: Option<u32>,
    revision: u64,
    reset_revision: u64,
    effects: Vec<BreakEffect>,
    serial: u64,
}
impl GlassState {
    pub fn from_plan(plan: &HousePlan) -> Self {
        let panes = plan
            .pieces
            .iter()
            .enumerate()
            .filter_map(|(id, piece)| {
                let sill = piece.transform.translation;
                // Skip central bays so doors and the ordinary central route remain
                // untouched. Backdrop houses and service windows use other planes.
                if piece.name != "Window drip sill"
                    || (sill.z - 8.24).abs() > 0.025
                    || sill.x.abs() < 2.
                    || sill.x.abs() > 11.8
                    || !(0.3..18.).contains(&sill.y)
                {
                    return None;
                }
                let size = Vec3::new(
                    (piece.transform.scale.x - 0.46).clamp(0.5, 1.65),
                    1.68,
                    0.045,
                );
                Some(Pane {
                    id,
                    bounds: Aabb::from_center(sill + Vec3::new(0., 0.96, -0.07), size),
                })
            })
            .collect();
        Self {
            panes,
            effects: Vec::with_capacity(MAX_SHARDS / SHARDS_PER_BREAK),
            ..default()
        }
    }

    pub fn snapshot(&self) -> GlassSnapshot {
        GlassSnapshot {
            broken: self.broken.iter().copied().collect(),
        }
    }

    pub fn restore(&mut self, snapshot: &GlassSnapshot, attempt: u32) -> Result<(), String> {
        self.validate(snapshot)?;
        self.broken = snapshot.broken.iter().copied().collect();
        self.attempt = Some(attempt);
        self.effects.clear();
        self.revision = self.revision.wrapping_add(1);
        self.reset_revision = self.reset_revision.wrapping_add(1);
        Ok(())
    }

    fn validate(&self, snapshot: &GlassSnapshot) -> Result<(), String> {
        let mut seen = BTreeSet::new();
        if snapshot.broken.len() > self.panes.len()
            || snapshot
                .broken
                .iter()
                .any(|id| !seen.insert(*id) || !self.panes.iter().any(|pane| pane.id == *id))
        {
            return Err("The saved glass contains unknown or repeated front-window IDs.".into());
        }
        Ok(())
    }

    pub fn panes(&self) -> &[Pane] {
        &self.panes
    }
    pub fn is_broken(&self, id: usize) -> bool {
        self.broken.contains(&id)
    }
    pub fn intact_bounds(&self) -> impl Iterator<Item = Aabb> + '_ {
        self.panes
            .iter()
            .filter(|pane| !self.is_broken(pane.id))
            .map(|pane| pane.bounds)
    }
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn synchronize_attempt(&mut self, attempt: u32) {
        if self.attempt != Some(attempt) {
            self.broken.clear();
            self.effects.clear();
            self.attempt = Some(attempt);
            self.revision = self.revision.wrapping_add(1);
            self.reset_revision = self.reset_revision.wrapping_add(1);
        }
    }

    fn shatter(&mut self, id: usize, impulse: Vec3) -> Option<Vec3> {
        let pane = *self.panes.iter().find(|pane| pane.id == id)?;
        if !impulse.is_finite() || !self.broken.insert(id) {
            return None;
        }
        self.revision = self.revision.wrapping_add(1);
        self.serial = self.serial.wrapping_add(1);
        if self.effects.len() < MAX_SHARDS / SHARDS_PER_BREAK {
            self.effects.push(BreakEffect {
                position: (pane.bounds.min + pane.bounds.max) * 0.5,
                impulse: bounded_impulse(impulse),
                serial: self.serial,
            });
        }
        Some((pane.bounds.min + pane.bounds.max) * 0.5)
    }

    /// Sweep a fast prop before its solid collision solver. A closer wall,
    /// door, or other prop must stop it before it can break a pane behind it.
    pub(crate) fn shatter_sweep(
        &mut self,
        kind: ItemKind,
        from: Vec3,
        to: Vec3,
        half: Vec3,
        velocity: Vec3,
        solids: &[Aabb],
    ) -> Option<Vec3> {
        if !from.is_finite()
            || !to.is_finite()
            || !half.is_finite()
            || half.min_element() < 0.
            || !velocity.is_finite()
            || from.abs().max_element() > 100_000.
            || to.abs().max_element() > 100_000.
            || half.max_element() > 100_000.
            || velocity.abs().max_element() > 100_000.
            || velocity.z.abs() < BREAK_SPEED
            || kind.mass() * velocity.z.powi(2) * 0.5 < 4.
        {
            return None;
        }
        let (hit, pane) = self
            .panes
            .iter()
            .filter(|pane| !self.is_broken(pane.id))
            .filter_map(|pane| {
                sweep_hit(kind, from, to, pane.bounds, half).map(|hit| (hit, *pane))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        if solids
            .iter()
            .filter(|solid| **solid != pane.bounds)
            .any(|solid| {
                sweep_hit(kind, from, to, *solid, half)
                    .is_some_and(|wall| wall + 0.0001 < hit)
            })
        {
            return None;
        }
        self.shatter(pane.id, velocity)
    }

    fn aimed_pane(&self, player: &Player, solids: &[Aabb]) -> Option<Pane> {
        let from = player.eye();
        let to = from + player.forward() * STRIKE_REACH;
        if !from.is_finite() || !to.is_finite() {
            return None;
        }
        let (hit, pane) = self
            .panes
            .iter()
            .filter(|pane| !self.is_broken(pane.id))
            .filter_map(|pane| segment_hit(from, to, &pane.bounds).map(|hit| (hit, *pane)))
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        if solids
            .iter()
            .filter(|solid| **solid != pane.bounds)
            .any(|solid| segment_hit(from, to, solid).is_some_and(|wall| wall + 0.0001 < hit))
        {
            return None;
        }
        Some(pane)
    }

    /// Idempotent front-pane overlay; preserve registered static glazing and
    /// keep loose objects outside the static prefix.
    pub(crate) fn apply_colliders(&self, collision: &mut CollisionWorld) {
        collision.solids.truncate(collision.static_count);
        collision
            .solids
            .retain(|solid| !self.panes.iter().any(|pane| pane.bounds == *solid));
        collision
            .sight_transmitting
            .retain(|bounds| !self.panes.iter().any(|pane| pane.bounds == *bounds));
        for bounds in self.intact_bounds() {
            collision.solids.push(bounds);
            collision.sight_transmitting.push(bounds);
        }
        collision.static_count = collision.solids.len();
        collision
            .solids
            .extend(collision.loose_boxes.iter().map(|(_, bounds)| *bounds));
    }
}

fn bounded_impulse(impulse: Vec3) -> Vec3 {
    let scale = impulse.abs().max_element();
    if !scale.is_finite() || scale == 0. {
        return Vec3::ZERO;
    }
    let normalized = impulse / scale;
    let maximum_scale = 20. / normalized.length();
    if scale > maximum_scale {
        normalized * maximum_scale
    } else {
        impulse
    }
}

fn expanded(bounds: Aabb, half: Vec3) -> Aabb {
    Aabb {
        min: bounds.min - half,
        max: bounds.max + half,
    }
}

fn sweep_hit(kind: ItemKind, from: Vec3, to: Vec3, bounds: Aabb, half: Vec3) -> Option<f32> {
    if kind == ItemKind::Ball {
        swept_sphere_hit(from, to, bounds, kind.size().x * 0.5)
    } else {
        segment_hit(from, to, &expanded(bounds, half))
    }
}

/// Conservative broadphase followed by a rounded-box distance test. This
/// matches the ball's spherical collider at window corners instead of treating
/// it as the larger enclosing cube used by other carried props.
fn swept_sphere_hit(from: Vec3, to: Vec3, bounds: Aabb, radius: f32) -> Option<f32> {
    if !from.is_finite() || !to.is_finite() || !radius.is_finite() || radius < 0. {
        return None;
    }
    let broadphase = expanded(bounds, Vec3::splat(radius));
    segment_hit(from, to, &broadphase)?;
    let distance_squared = |t: f32| {
        let position = from.lerp(to, t);
        position.distance_squared(position.clamp(bounds.min, bounds.max))
    };
    let radius_squared = radius * radius;
    if distance_squared(0.) <= radius_squared {
        return Some(0.);
    }

    // Distance to an AABB along a segment is convex. Ternary search finds its
    // closest point; bisection then returns the first sphere contact on entry.
    let (mut left, mut right) = (0., 1.);
    for _ in 0..32 {
        let a = left + (right - left) / 3.;
        let b = right - (right - left) / 3.;
        if distance_squared(a) <= distance_squared(b) {
            right = b;
        } else {
            left = a;
        }
    }
    let closest = (left + right) * 0.5;
    let tolerance = radius_squared * 1e-5 + 1e-7;
    if distance_squared(closest) > radius_squared + tolerance {
        return None;
    }
    let (mut outside, mut inside) = (0., closest);
    for _ in 0..24 {
        let middle = (outside + inside) * 0.5;
        if distance_squared(middle) <= radius_squared + tolerance {
            inside = middle;
        } else {
            outside = middle;
        }
    }
    Some(inside)
}

/// Use after the ordinary static rebuild when validating/loading a checkpoint.
/// A default snapshot installs all authored panes. Unknown IDs are rejected by
/// GlassSnapshot::validate before the parent mutates a running save.
pub fn append_colliders(
    plan: &HousePlan,
    snapshot: &GlassSnapshot,
    collision: &mut CollisionWorld,
) {
    let mut state = GlassState::from_plan(plan);
    state.broken = snapshot.broken.iter().copied().collect();
    state.apply_colliders(collision);
}

#[derive(Component)]
struct PaneVisual(usize);
#[derive(Component)]
struct Shard {
    remaining: f32,
    velocity: Vec3,
    spin: Vec3,
    floor: f32,
    settled: bool,
}

fn setup(
    mut commands: Commands,
    plan: Res<HousePlan>,
    session: Res<Session>,
    mut glass: ResMut<GlassState>,
    mut collision: ResMut<CollisionWorld>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    *glass = GlassState::from_plan(&plan);
    glass.synchronize_attempt(session.attempts);
    glass.apply_colliders(&mut collision);
    let pane_mesh = meshes.add(Cuboid::default());
    let material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.48, 0.78, 0.83, 0.2),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.12,
        metallic: 0.15,
        reflectance: 0.65,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    for pane in glass.panes() {
        commands.spawn((
            Name::new("Breakable front window"),
            PaneVisual(pane.id),
            Mesh3d(pane_mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation((pane.bounds.min + pane.bounds.max) * 0.5)
                .with_scale(pane.bounds.max - pane.bounds.min),
            Visibility::Inherited,
        ));
    }
    let shard_mesh = meshes.add(Triangle3d::new(
        Vec3::new(-0.5, -0.3, 0.),
        Vec3::new(0.5, -0.25, 0.),
        Vec3::new(-0.15, 0.55, 0.),
    ));
    for _ in 0..MAX_SHARDS {
        commands.spawn((
            Name::new("Reusable window shard"),
            Shard {
                remaining: 0.,
                velocity: Vec3::ZERO,
                spin: Vec3::ZERO,
                floor: 0.,
                settled: false,
            },
            Mesh3d(shard_mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
}

#[derive(SystemParam)]
struct CrowbarUser<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    inventory: Res<'w, Inventory>,
    players: Query<'w, 's, &'static Player>,
}

fn crowbar(
    user: CrowbarUser,
    options: Option<Res<LaunchOptions>>,
    mut session: ResMut<Session>,
    mut glass: ResMut<GlassState>,
    mut collision: ResMut<CollisionWorld>,
    mut neighbors: Query<&mut Neighbor>,
    mut sound: MessageWriter<SoundCue>,
) {
    let CrowbarUser {
        keys,
        inventory,
        players,
    } = user;
    glass.synchronize_attempt(session.attempts);
    if session.paused
        || session.in_scene
        || session.outcome != Outcome::Exploring
        || options
            .as_ref()
            .is_some_and(|options| !options.interactive())
        || !inventory.crowbar
        || inventory.carrying.is_some()
    {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    let Some(pane) = glass.aimed_pane(player, &collision.solids) else {
        return;
    };
    if session.prompt.is_empty() {
        session.prompt.push_str("[B] Break window with crowbar");
    }
    if keys.just_pressed(KeyCode::KeyB)
        && let Some(position) = glass.shatter(pane.id, player.forward() * 8.)
    {
        glass.apply_colliders(&mut collision);
        emit_break(position, &collision, &mut neighbors, &mut sound);
        session.prompt.clear();
    }
}

pub(crate) fn emit_break(
    position: Vec3,
    collision: &CollisionWorld,
    neighbors: &mut Query<&mut Neighbor>,
    sound: &mut MessageWriter<SoundCue>,
) {
    for mut neighbor in neighbors.iter_mut() {
        neighbor.hear(position, 26., &collision.solids);
    }
    sound.write(SoundCue::Glass(position));
}

fn visuals(
    time: Res<Time>,
    session: Res<Session>,
    mut glass: ResMut<GlassState>,
    collision: Res<CollisionWorld>,
    mut panes: Query<(&PaneVisual, &mut Visibility), Without<Shard>>,
    mut shards: Query<
        (Entity, &mut Shard, &mut Transform, &mut Visibility),
        Without<PaneVisual>,
    >,
    mut epoch: Local<Option<(u32, u64)>>,
    mut pane_revision: Local<Option<u64>>,
    mut shard_candidates: Local<Vec<(Entity, f32)>>,
) {
    glass.synchronize_attempt(session.attempts);
    if *pane_revision != Some(glass.revision) {
        for (pane, mut visibility) in &mut panes {
            visibility.set_if_neq(if glass.is_broken(pane.0) {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
        }
        *pane_revision = Some(glass.revision);
    }
    let active = !session.paused && !session.in_scene && session.outcome == Outcome::Exploring;
    let dt = if active {
        crate::player::bounded_dt(time.delta_secs())
    } else {
        0.
    };
    let current_epoch = (session.attempts, glass.reset_revision);
    let reset = *epoch != Some(current_epoch);
    *epoch = Some(current_epoch);
    for (_, mut shard, mut transform, mut visibility) in &mut shards {
        if reset {
            shard.remaining = 0.;
            shard.velocity = Vec3::ZERO;
            shard.spin = Vec3::ZERO;
            shard.settled = false;
        }
        if shard.remaining > 0. && dt > 0. {
            shard.remaining -= dt;
            if !shard.settled {
                shard.velocity.y -= 16. * dt;
                transform.translation += shard.velocity * dt;
                if transform.translation.y <= shard.floor {
                    transform.translation.y = shard.floor;
                    shard.velocity = Vec3::ZERO;
                    shard.spin = Vec3::ZERO;
                    shard.settled = true;
                }
                transform.rotation *= Quat::from_scaled_axis(shard.spin * dt);
            }
        }
        if shard.remaining <= 0. {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
    if !active {
        return;
    }
    for effect in glass.effects.drain(..) {
        let floor = shard_floor(
            effect.position + effect.impulse.normalize_or_zero() * 0.6,
            &collision.solids,
        );
        shard_candidates.clear();
        if shard_candidates.capacity() < MAX_SHARDS {
            shard_candidates.reserve(MAX_SHARDS);
        }
        shard_candidates.extend(shards.iter().map(|(entity, shard, _, _)| (*entity, shard.remaining)));
        shard_candidates.sort_unstable_by(|a, b| {
            let a_hidden = a.1 <= 0.;
            let b_hidden = b.1 <= 0.;
            b_hidden
                .cmp(&a_hidden)
                .then_with(|| a.1.total_cmp(&b.1))
                .then_with(|| a.0.index().cmp(&b.0.index()))
        });
        for (index, (entity, _)) in shard_candidates.iter().take(SHARDS_PER_BREAK).enumerate() {
            if let Ok((_, mut shard, mut transform, mut visibility)) = shards.get_mut(*entity) {
                let phase = index as f32 * 2.39996 + effect.serial as f32 * 0.37;
                shard.remaining = SHARD_SECONDS;
                shard.velocity = Vec3::new(
                    phase.sin() * 2.,
                    1.2 + (index % 4) as f32 * 0.4,
                    phase.cos(),
                ) + effect.impulse * 0.16;
                shard.spin = Vec3::new(phase.cos() * 4., phase.sin() * 3., 2.);
                shard.floor = floor;
                shard.settled = false;
                *transform = Transform::from_translation(
                    effect.position + Vec3::new(phase.sin() * 0.55, phase.cos() * 0.65, 0.),
                )
                .with_scale(Vec3::splat(0.12 + (index % 3) as f32 * 0.055));
                *visibility = Visibility::Inherited;
            }
        }
    }
}

fn shard_floor(position: Vec3, solids: &[Aabb]) -> f32 {
    let end = position - Vec3::Y * 40.;
    solids
        .iter()
        .filter_map(|solid| {
            segment_hit(position - Vec3::Y * 0.05, end, solid).map(|_| solid.max.y + 0.025)
        })
        .filter(|height| *height < position.y - 0.1)
        .fold(-20., f32::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        game::rebuild_static_collisions_with_glass, items::PuzzleProgress, world::line_of_sight,
    };

    fn front_pane(glass: &GlassState) -> Pane {
        *glass
            .panes()
            .iter()
            .find(|pane| {
                let center = (pane.bounds.min + pane.bounds.max) * 0.5;
                (center.x + 9.).abs() < 0.01 && center.y < 3.
            })
            .expect("authored ground-floor west window")
    }
    fn center(pane: Pane) -> Vec3 {
        (pane.bounds.min + pane.bounds.max) * 0.5
    }

    #[test]
    fn actual_front_pane_transmits_sight_but_blocks_movement_until_broken_both_directions() {
        let plan = HousePlan::default();
        let mut glass = GlassState::from_plan(&plan);
        glass.synchronize_attempt(1);
        let pane = front_pane(&glass);
        let center = center(pane);
        let mut collision = CollisionWorld::default();
        rebuild_static_collisions_with_glass(
            &plan,
            &PuzzleProgress::default(),
            &mut collision,
            Some(&glass),
        );
        for direction in [-1., 1.] {
            let from = center + Vec3::Z * (2. * direction);
            let to = center - Vec3::Z * (2. * direction);
            assert!(collision.visible(from, to));
            assert!(!line_of_sight(from, to, &collision.solids));
            let mut player = Player::new(from - Vec3::Y * 0.55);
            player.crouching = true;
            player.translate(to - from, &collision.solids, 0.);
            assert!((player.pos.z - center.z) * direction > 0.);
        }
        let throw_from = center + Vec3::Z;
        assert!(
            glass
                .shatter_sweep(
                    ItemKind::Ball,
                    throw_from,
                    throw_from - Vec3::Z * 2.,
                    Vec3::splat(0.21),
                    -Vec3::Z * 18.,
                    &collision.solids
                )
                .is_some()
        );
        glass.apply_colliders(&mut collision);
        assert!(glass.is_broken(pane.id));
        assert!(!collision.sight_transmitting.contains(&pane.bounds));
        assert!(!collision.solids.contains(&pane.bounds));
        for direction in [-1., 1.] {
            let from = center + Vec3::Z * (2. * direction);
            let to = center - Vec3::Z * (2. * direction);
            assert!(collision.visible(from, to));
            assert!(line_of_sight(from, to, &collision.solids));
            let mut player = Player::new(from - Vec3::Y * 0.55);
            player.crouching = true;
            player.translate(to - from, &collision.solids, 0.);
            assert!((player.pos.z - center.z) * direction < -1.);
            assert!(
                !collision
                    .solids
                    .iter()
                    .any(|solid| player.aabb().overlaps(solid))
            );
        }
    }

    #[test]
    fn neighbor_sees_through_intact_and_broken_panes_but_only_intact_panes_muffle_noise() {
        let plan = HousePlan::default();
        let mut glass = GlassState::from_plan(&plan);
        let pane = front_pane(&glass);
        let center = center(pane);
        let mut collision = CollisionWorld::default();
        for broken in [false, true] {
            if broken {
                glass.shatter(pane.id, Vec3::Z).unwrap();
            }
            rebuild_static_collisions_with_glass(
                &plan,
                &PuzzleProgress::default(),
                &mut collision,
                Some(&glass),
            );
            for direction in [-1., 1.] {
                let from = center + Vec3::Z * (2. * direction) - Vec3::Y * 1.65;
                let to = center - Vec3::Z * (2. * direction) - Vec3::Y * 1.65;
                let mut neighbor = Neighbor::default();
                neighbor.body.pos = from;
                neighbor.facing = (to - from).normalize();
                neighbor.tick(1. / 60., &Player::new(to), &plan, &collision);
                assert!(neighbor.awareness > 0., "broken={broken}, side={direction}");

                let mut listener = Neighbor::default();
                listener.body.pos = from;
                listener.hear(to, 8., &collision.solids);
                assert_eq!(
                    listener.state == crate::ai::AlertState::Investigate,
                    broken,
                    "broken={broken}, side={direction}"
                );

                let mut close_neighbor = Neighbor::default();
                close_neighbor.body.pos = center + Vec3::Z * (0.65 * direction) - Vec3::Y * 1.65;
                close_neighbor.facing = Vec3::NEG_Z * direction;
                let close_player =
                    Player::new(center - Vec3::Z * (0.65 * direction) - Vec3::Y * 1.65);
                assert_eq!(
                    close_neighbor.tick(1. / 60., &close_player, &plan, &collision),
                    broken,
                    "intact glass must stop a catch: broken={broken}, side={direction}"
                );
            }
        }
    }

    #[test]
    fn slow_props_vertical_impacts_and_earlier_walls_cannot_break_glass() {
        let plan = HousePlan::default();
        let mut glass = GlassState::from_plan(&plan);
        let pane = front_pane(&glass);
        let from = center(pane) + Vec3::Z * 2.;
        let to = center(pane) - Vec3::Z;
        let mut collision = CollisionWorld::default();
        rebuild_static_collisions_with_glass(
            &plan,
            &PuzzleProgress::default(),
            &mut collision,
            Some(&glass),
        );
        for velocity in [-Vec3::Z * 2., -Vec3::Y * 20., Vec3::splat(f32::NAN)] {
            assert!(
                glass
                    .shatter_sweep(
                        ItemKind::Box,
                        from,
                        to,
                        Vec3::splat(0.32),
                        velocity,
                        &collision.solids
                    )
                    .is_none()
            );
        }
        collision.solids.push(Aabb::from_center(
            center(pane) + Vec3::Z,
            Vec3::new(4., 4., 0.08),
        ));
        assert!(
            glass
                .shatter_sweep(
                    ItemKind::Box,
                    from,
                    to,
                    Vec3::splat(0.32),
                    -Vec3::Z * 18.,
                    &collision.solids
                )
                .is_none()
        );
        assert!(!glass.is_broken(pane.id));
        assert!(glass.effects.is_empty());
    }

    #[test]
    fn snapshots_validate_atomically_bind_loads_and_reset_on_a_fresh_attempt() {
        let plan = HousePlan::default();
        let mut glass = GlassState::from_plan(&plan);
        let pane = front_pane(&glass);
        assert!(glass.shatter(pane.id, Vec3::Z).is_some());
        let snapshot = glass.snapshot();
        snapshot.validate(&plan).unwrap();
        let json = serde_json::to_string(&snapshot).unwrap();
        let decoded: GlassSnapshot = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, snapshot);
        for invalid in [
            GlassSnapshot {
                broken: vec![usize::MAX],
            },
            GlassSnapshot {
                broken: vec![pane.id, pane.id],
            },
        ] {
            assert!(invalid.validate(&plan).is_err());
            assert!(glass.restore(&invalid, 7).is_err());
            assert_eq!(glass.snapshot(), snapshot);
        }
        glass.restore(&decoded, 7).unwrap();
        glass.synchronize_attempt(7);
        assert_eq!(glass.snapshot(), snapshot);
        assert!(
            glass.effects.is_empty(),
            "loading must not replay glass audio or particles"
        );
        glass.synchronize_attempt(8);
        assert_eq!(glass.snapshot(), GlassSnapshot::default());
    }

    #[test]
    fn default_and_broken_overlays_are_idempotent_and_preserve_fixture_indices() {
        let plan = HousePlan::default();
        let before = plan.pieces.len();
        let mut glass = GlassState::from_plan(&plan);
        glass.synchronize_attempt(1);
        assert!(!glass.panes.is_empty());
        assert!(
            glass
                .panes
                .iter()
                .all(|pane| center(*pane).x.abs() >= 2. && center(*pane).y < 18.)
        );
        let pane = front_pane(&glass);
        let assert_nursery = |collision: &CollisionWorld| {
            assert!(!plan.sight_transmitting.is_empty());
            for bounds in &plan.sight_transmitting {
                assert_eq!(
                    collision
                        .sight_transmitting
                        .iter()
                        .filter(|other| *other == bounds)
                        .count(),
                    1
                );
                assert_eq!(
                    collision
                        .solids
                        .iter()
                        .filter(|solid| *solid == bounds)
                        .count(),
                    1
                );
            }
        };
        let mut collision = CollisionWorld::default();
        crate::game::rebuild_static_collisions(&plan, &PuzzleProgress::default(), &mut collision);
        assert_eq!(collision.sight_transmitting, plan.sight_transmitting);
        let base = collision.static_count;
        let mut world = World::new();
        let loose = world.spawn_empty().id();
        let loose_bounds = Aabb::from_center(Vec3::new(50., 1., 50.), Vec3::splat(0.64));
        collision.loose_boxes.push((loose, loose_bounds));
        collision.solids.push(loose_bounds);
        for _ in 0..3 {
            append_colliders(&plan, &GlassSnapshot::default(), &mut collision);
            assert_nursery(&collision);
            assert_eq!(collision.solids.len(), collision.static_count + 1);
            assert_eq!(collision.solids.last(), Some(&loose_bounds));
        }
        assert_eq!(collision.static_count, base + glass.panes.len());
        assert_eq!(
            collision.sight_transmitting.len(),
            plan.sight_transmitting.len() + glass.panes.len()
        );
        glass.shatter(pane.id, Vec3::Z).unwrap();
        let broken = glass.snapshot();
        broken.validate(&plan).unwrap();
        for _ in 0..3 {
            append_colliders(&plan, &broken, &mut collision);
            glass.apply_colliders(&mut collision);
            assert_nursery(&collision);
            assert_eq!(collision.solids.len(), collision.static_count + 1);
            assert_eq!(collision.solids.last(), Some(&loose_bounds));
        }
        assert_eq!(collision.static_count, base + glass.panes.len() - 1);
        assert_eq!(
            collision.sight_transmitting.len(),
            plan.sight_transmitting.len() + glass.panes.len() - 1
        );
        assert!(!collision.sight_transmitting.contains(&pane.bounds));
        assert!(!collision.solids.contains(&pane.bounds));

        // Checkpoint append follows a fresh static rebuild as keyed gates
        // change. Each rebuild must restore the nursery before the overlay.
        for open in [true, false, true] {
            let progress = PuzzleProgress {
                basement_open: open,
                archive_open: open,
                greenhouse_open: open,
                tower_open: open,
                ..default()
            };
            crate::game::rebuild_static_collisions(&plan, &progress, &mut collision);
            assert_eq!(collision.sight_transmitting, plan.sight_transmitting);
            let base = collision.static_count;
            append_colliders(&plan, &broken, &mut collision);
            glass.apply_colliders(&mut collision);
            assert_nursery(&collision);
            assert_eq!(collision.static_count, base + glass.panes.len() - 1);
            assert_eq!(collision.solids.len(), collision.static_count);
            assert!(!collision.solids.contains(&pane.bounds));
        }

        glass.restore(&broken, 7).unwrap();
        glass.synchronize_attempt(7);
        rebuild_static_collisions_with_glass(
            &plan,
            &PuzzleProgress::default(),
            &mut collision,
            Some(&glass),
        );
        assert_nursery(&collision);
        assert!(!collision.solids.contains(&pane.bounds));
        glass.synchronize_attempt(8);
        glass.apply_colliders(&mut collision);
        append_colliders(&plan, &GlassSnapshot::default(), &mut collision);
        assert_nursery(&collision);
        assert_eq!(collision.static_count, base + glass.panes.len());
        assert_eq!(
            collision.sight_transmitting.len(),
            plan.sight_transmitting.len() + glass.panes.len()
        );
        assert!(collision.solids.contains(&pane.bounds));
        assert!(collision.sight_transmitting.contains(&pane.bounds));
        assert_eq!(before, plan.pieces.len());
    }

    #[test]
    fn actual_b_input_requires_free_hands_crowbar_and_an_unpaused_visible_pane() {
        let plan = HousePlan::default();
        let glass = GlassState::from_plan(&plan);
        let pane = front_pane(&glass);
        let mut collision = CollisionWorld::default();
        rebuild_static_collisions_with_glass(
            &plan,
            &PuzzleProgress::default(),
            &mut collision,
            Some(&glass),
        );
        let mut app = App::new();
        app.insert_resource(glass)
            .insert_resource(collision)
            .init_resource::<Session>()
            .init_resource::<Inventory>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<SoundCue>()
            .add_systems(Update, crowbar);
        app.world_mut()
            .spawn(Player::new(center(pane) + Vec3::Z * 2. - Vec3::Y * 1.65));
        let press = |app: &mut App| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyB);
            app.update();
        };
        press(&mut app);
        assert!(!app.world().resource::<GlassState>().is_broken(pane.id));
        app.world_mut().resource_mut::<Inventory>().crowbar = true;
        let held = app.world_mut().spawn_empty().id();
        app.world_mut().resource_mut::<Inventory>().carrying = Some(held);
        press(&mut app);
        assert!(!app.world().resource::<GlassState>().is_broken(pane.id));
        app.world_mut().resource_mut::<Inventory>().carrying = None;
        app.world_mut().resource_mut::<Session>().in_scene = true;
        press(&mut app);
        assert!(!app.world().resource::<GlassState>().is_broken(pane.id));
        app.world_mut().resource_mut::<Session>().in_scene = false;
        app.world_mut().resource_mut::<Session>().paused = true;
        press(&mut app);
        assert!(!app.world().resource::<GlassState>().is_broken(pane.id));
        app.world_mut().resource_mut::<Session>().paused = false;
        press(&mut app);
        assert!(app.world().resource::<GlassState>().is_broken(pane.id));
        assert!(
            !app.world()
                .resource::<CollisionWorld>()
                .solids
                .contains(&pane.bounds)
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
    }

    #[test]
    fn real_shards_are_pooled_capped_paused_and_cleared_by_retry_or_load() {
        let mut app = App::new();
        app.init_resource::<HousePlan>()
            .init_resource::<CollisionWorld>()
            .init_resource::<GlassState>()
            .init_resource::<Session>()
            .init_resource::<Time>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_systems(Startup, setup)
            .add_systems(PostUpdate, visuals);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_secs_f32(0.05));
        app.update();
        let ids: Vec<_> = app
            .world()
            .resource::<GlassState>()
            .panes
            .iter()
            .map(|pane| pane.id)
            .collect();
        for id in ids {
            app.world_mut()
                .resource_mut::<GlassState>()
                .shatter(id, Vec3::Z * 10.);
        }
        assert!(
            app.world().resource::<GlassState>().effects.len() <= MAX_SHARDS / SHARDS_PER_BREAK
        );
        app.update();
        let count = app
            .world_mut()
            .query_filtered::<Entity, With<Shard>>()
            .iter(app.world())
            .count();
        assert_eq!(count, MAX_SHARDS);
        let snapshot: Vec<_> = app
            .world_mut()
            .query::<(&Shard, &Transform)>()
            .iter(app.world())
            .map(|(shard, transform)| (shard.remaining, *transform))
            .collect();
        app.world_mut().resource_mut::<Session>().paused = true;
        app.update();
        let paused: Vec<_> = app
            .world_mut()
            .query::<(&Shard, &Transform)>()
            .iter(app.world())
            .map(|(shard, transform)| (shard.remaining, *transform))
            .collect();
        assert_eq!(snapshot, paused);
        assert!(snapshot.iter().any(|(remaining, _)| *remaining > 0.));
        let saved = app.world().resource::<GlassState>().snapshot();
        app.world_mut()
            .resource_mut::<GlassState>()
            .restore(&saved, 1)
            .unwrap();
        app.update();
        assert!(
            app.world_mut()
                .query::<&Shard>()
                .iter(app.world())
                .all(|shard| shard.remaining <= 0.)
        );
        assert_eq!(app.world().resource::<GlassState>().snapshot(), saved);
        app.world_mut().resource_mut::<Session>().attempts += 1;
        app.update();
        assert!(
            app.world_mut()
                .query::<(&Shard, &Visibility)>()
                .iter(app.world())
                .all(|(shard, visibility)| shard.remaining <= 0.
                    && *visibility == Visibility::Hidden)
        );
        assert_eq!(
            app.world().resource::<GlassState>().snapshot(),
            GlassSnapshot::default()
        );
        assert_eq!(app.world().resource::<Assets<Mesh>>().len(), 2);
        assert_eq!(app.world().resource::<Assets<StandardMaterial>>().len(), 1);
    }
}
