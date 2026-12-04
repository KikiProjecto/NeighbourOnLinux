//! Small bounded impact puffs and restrained leaf motion, driven by game state.
use crate::{
    audio::SoundCue,
    game::{Art, GameSet, Outcome, Session},
    world::{Paint, Piece, Shape},
};
use bevy::prelude::*;

pub struct EffectsPlugin;
impl Plugin for EffectsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SuspenseState>()
            .add_systems(
                Startup,
                (setup_suspense_overlay, setup_dust_pool).after(GameSet::Setup),
            )
            .add_systems(
                Update,
                (spawn_impacts, update_suspense_overlay, animate)
                    .chain()
                    .after(GameSet::Presentation),
            );
    }
}

/// One low-cost, non-flashing presentation beat shared by alert, capture, and
/// escape moments. The effect is a single UI entity rather than a camera or
/// particle effect, so it remains bounded even when several cues arrive in one
/// frame.
#[derive(Component)]
struct SuspenseOverlay;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SuspenseBeat {
    Alert,
    Capture,
    Escape,
}

#[derive(Resource, Debug)]
struct SuspenseState {
    attempt: u32,
    beat: Option<SuspenseBeat>,
    elapsed: f32,
    duration: f32,
    strength: f32,
}

impl Default for SuspenseState {
    fn default() -> Self {
        Self {
            attempt: 0,
            beat: None,
            elapsed: 0.,
            duration: 0.,
            strength: 0.,
        }
    }
}

impl SuspenseState {
    fn reset(&mut self, attempt: u32) {
        self.attempt = attempt;
        self.beat = None;
        self.elapsed = 0.;
        self.duration = 0.;
        self.strength = 0.;
    }

    fn active(&self) -> bool {
        self.beat.is_some() && self.elapsed < self.duration
    }

    fn trigger(&mut self, beat: SuspenseBeat) {
        self.beat = Some(beat);
        self.elapsed = 0.;
        (self.duration, self.strength) = match beat {
            // A broad, quiet swell avoids an intrusive repeated flash during a chase.
            SuspenseBeat::Alert => (0.82, 0.16),
            // Capture is the strongest beat, but still stays below full-screen white.
            SuspenseBeat::Capture => (0.96, 0.28),
            // Escape gets a warmer, slower release instead of a victory flash.
            SuspenseBeat::Escape => (1.18, 0.19),
        };
    }
}

fn setup_suspense_overlay(
    mut commands: Commands,
    cameras: Query<Entity, With<crate::game::GameCamera>>,
) {
    let Ok(camera) = cameras.single() else {
        return;
    };
    commands.spawn((
        Name::new("Suspense presentation overlay"),
        UiTargetCamera(camera),
        SuspenseOverlay,
        // Above terminal menus for an edge-only accent; the transparent center
        // keeps result text and buttons readable.
        GlobalZIndex(31),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            bottom: px(0),
            border: UiRect::all(px(18)),
            ..default()
        },
        // The center stays readable; the border provides a restrained vignette.
        BackgroundColor(Color::srgba(0.16, 0.015, 0.01, 0.)),
        BorderColor::all(Color::srgba(0.55, 0.025, 0.015, 0.)),
    ));
}

fn update_suspense_overlay(
    mut cues: MessageReader<SoundCue>,
    time: Res<Time>,
    session: Res<Session>,
    mut state: ResMut<SuspenseState>,
    mut overlay: Query<
        (
            &mut Visibility,
            &mut Node,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        With<SuspenseOverlay>,
    >,
) {
    let Ok((mut visibility, mut node, mut background, mut border)) = overlay.single_mut() else {
        // This is valid for headless tests and capture modes that do not create a camera.
        for _ in cues.read() {}
        return;
    };

    if state.attempt != session.attempts {
        state.reset(session.attempts);
    }

    // Always consume cues, but never create or continue a visual beat while a
    // menu/pause state is active. This also prevents a stale cue after unpausing.
    if session.paused {
        for _ in cues.read() {}
        state.reset(session.attempts);
        hide_overlay(&mut visibility, &mut background, &mut border);
        return;
    }

    // Keep one deterministic beat alive per frame. Later cues may replace it,
    // but no additional entities are spawned and no event queue is replayed.
    for cue in cues.read() {
        let Some(beat) = valid_beat(*cue, session.outcome) else {
            continue;
        };
        state.trigger(beat);
    }

    if !state.active() {
        state.reset(session.attempts);
        hide_overlay(&mut visibility, &mut background, &mut border);
        return;
    }

    state.elapsed += time.delta_secs().clamp(0., 0.1);
    if state.elapsed >= state.duration {
        state.reset(session.attempts);
        hide_overlay(&mut visibility, &mut background, &mut border);
        return;
    }

    let progress = (state.elapsed / state.duration).clamp(0., 1.);
    // One smooth hill per cue: no strobing, no random phase, and a short
    // low-frequency presentation that remains comfortable at high frame rates.
    let envelope = (std::f32::consts::PI * progress).sin().max(0.) * state.strength;
    let edge = 18. + 10. * envelope;
    node.border = UiRect::all(px(edge));
    *visibility = Visibility::Inherited;

    let (fill, rim) = match state.beat.expect("active suspense beat has a kind") {
        SuspenseBeat::Alert => (
            Color::srgba(0.16, 0.045, 0.012, envelope * 0.16),
            Color::srgba(0.92, 0.32, 0.045, envelope),
        ),
        SuspenseBeat::Capture => (
            Color::srgba(0.28, 0.012, 0.008, envelope * 0.2),
            Color::srgba(0.98, 0.12, 0.035, envelope),
        ),
        SuspenseBeat::Escape => (
            Color::srgba(0.18, 0.11, 0.025, envelope * 0.14),
            Color::srgba(1.0, 0.67, 0.19, envelope),
        ),
    };
    background.0 = fill;
    *border = BorderColor::all(rim);
}

fn valid_beat(cue: SoundCue, outcome: Outcome) -> Option<SuspenseBeat> {
    match (cue, outcome) {
        (SoundCue::Alert, Outcome::Exploring) => Some(SuspenseBeat::Alert),
        (SoundCue::Caught, Outcome::Caught) => Some(SuspenseBeat::Capture),
        (SoundCue::Win, Outcome::Escaped) => Some(SuspenseBeat::Escape),
        _ => None,
    }
}

fn hide_overlay(
    visibility: &mut Visibility,
    background: &mut BackgroundColor,
    border: &mut BorderColor,
) {
    *visibility = Visibility::Hidden;
    background.0 = Color::srgba(0.16, 0.015, 0.01, 0.);
    *border = BorderColor::all(Color::srgba(0.55, 0.025, 0.015, 0.));
}
#[derive(Component)]
pub(crate) struct LeafSway {
    rest: Transform,
    phase: f32,
}
#[derive(Component)]
struct Dust {
    velocity: Vec3,
    remaining: f32,
    attempt: u32,
    size: f32,
}

#[derive(Component)]
struct DustSlot {
    size: f32,
}

const MAX_DUST: usize = 128;

fn setup_dust_pool(mut commands: Commands, art: Res<Art>) {
    let mesh = art.mesh(Shape::Sphere);
    let material = art.material(Paint::Cream);
    for index in 0..MAX_DUST {
        let size = 0.025 + (index % 3) as f32 * 0.012;
        commands.spawn((
            Name::new("Impact dust"),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_scale(Vec3::splat(size)),
            Visibility::Hidden,
            DustSlot { size },
        ));
    }
}

pub(crate) fn decorate(commands: &mut Commands, entity: Entity, piece: &Piece, seed: usize) {
    if piece.name == "Angular tree canopy" {
        commands.entity(entity).insert(LeafSway {
            rest: piece.transform,
            phase: seed as f32 * 1.7,
        });
    }
}
fn spawn_impacts(
    mut commands: Commands,
    mut cues: MessageReader<SoundCue>,
    session: Res<Session>,
    mut slots: Query<(Entity, &DustSlot, &mut Transform, &mut Visibility), Without<Dust>>,
    mut free_slots: Local<Vec<Entity>>,
) {
    free_slots.clear();
    let mut collected = false;
    for cue in cues.read() {
        let SoundCue::Impact(position) = cue else {
            continue;
        };
        if session.paused
            || session.outcome != Outcome::Exploring
            || !position.is_finite()
            || position.abs().max_element() > 100_000.
        {
            continue;
        }
        if !collected {
            if free_slots.capacity() < MAX_DUST {
                free_slots.reserve(MAX_DUST - free_slots.capacity());
            }
            free_slots.extend(slots.iter_mut().map(|(entity, _, _, _)| entity));
            collected = true;
        }
        for i in 0..6 {
            let Some(entity) = free_slots.pop() else {
                break;
            };
            let angle = i as f32 * std::f32::consts::TAU / 6.;
            let Ok((_, slot, mut transform, mut visibility)) = slots.get_mut(entity) else {
                continue;
            };
            let size = slot.size;
            *transform = Transform::from_translation(*position + Vec3::Y * 0.03)
                .with_scale(Vec3::splat(size));
            visibility.set_if_neq(Visibility::Inherited);
            commands.entity(entity).insert(Dust {
                velocity: Vec3::new(angle.sin() * 0.7, 0.3 + i as f32 * 0.04, angle.cos() * 0.7),
                remaining: 0.5,
                attempt: session.attempts,
                size,
            });
        }
    }
}
fn animate(
    time: Res<Time>,
    session: Res<Session>,
    mut commands: Commands,
    mut age: Local<f32>,
    mut dust: Query<(Entity, &mut Dust, &mut Transform, &mut Visibility)>,
    mut leaves: Query<(&LeafSway, &mut Transform), Without<Dust>>,
) {
    if session.paused || session.outcome != Outcome::Exploring {
        return;
    }
    let dt = crate::player::bounded_dt(time.delta_secs());
    *age = (*age + dt).rem_euclid(10. * std::f32::consts::PI);
    for (entity, mut dust, mut tf, mut visibility) in &mut dust {
        if dust.attempt != session.attempts {
            dust.remaining = 0.;
        }
        if dust.remaining <= 0. {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        dust.remaining -= dt;
        if dust.remaining <= 0. {
            dust.remaining = 0.;
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        if dt == 0. {
            continue;
        }
        let decay = (-3. * dt).exp();
        tf.translation += dust.velocity * ((1. - decay) / 3.);
        dust.velocity *= decay;
        tf.scale = Vec3::splat(dust.size * (dust.remaining / 0.5).sqrt());
    }
    for (leaf, mut tf) in &mut leaves {
        let mut target = leaf.rest;
        target.rotate_z((*age * 0.8 + leaf.phase).sin() * 0.014);
        target.translation.x += (*age * 0.6 + leaf.phase).sin() * 0.035;
        tf.set_if_neq(target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suspense_app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(0.1),
            ))
            .init_resource::<Session>()
            .init_resource::<SuspenseState>()
            .add_message::<SoundCue>()
            .add_systems(Update, update_suspense_overlay);
        app.world_mut().spawn((
            SuspenseOverlay,
            Visibility::Hidden,
            Node::default(),
            BackgroundColor(Color::srgba(0., 0., 0., 0.)),
            BorderColor::all(Color::srgba(0., 0., 0., 0.)),
        ));
        app
    }

    fn overlay_visibility(app: &mut App) -> Visibility {
        let mut overlay = app
            .world_mut()
            .query_filtered::<&Visibility, With<SuspenseOverlay>>();
        *overlay.single(app.world()).expect("one suspense overlay")
    }

    fn overlay_count(app: &mut App) -> usize {
        let mut overlay = app
            .world_mut()
            .query_filtered::<Entity, With<SuspenseOverlay>>();
        overlay.iter(app.world()).count()
    }

    #[test]
    fn matching_cue_starts_the_capture_beat() {
        let mut app = suspense_app();
        app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught;
        // An alert is not a capture cue; the matching existing event is.
        app.world_mut().write_message(SoundCue::Alert);
        app.world_mut().write_message(SoundCue::Caught);
        app.update();

        assert_eq!(overlay_visibility(&mut app), Visibility::Inherited);
        let state = app.world().resource::<SuspenseState>();
        assert_eq!(state.beat, Some(SuspenseBeat::Capture));
        assert!(state.active());
        assert_eq!(overlay_count(&mut app), 1);
    }

    #[test]
    fn alert_and_escape_cues_select_their_matching_beats() {
        let mut app = suspense_app();
        app.world_mut().write_message(SoundCue::Alert);
        app.update();
        assert_eq!(
            app.world().resource::<SuspenseState>().beat,
            Some(SuspenseBeat::Alert)
        );

        app.world_mut().resource_mut::<Session>().outcome = Outcome::Escaped;
        app.world_mut().write_message(SoundCue::Win);
        app.update();
        assert_eq!(
            app.world().resource::<SuspenseState>().beat,
            Some(SuspenseBeat::Escape)
        );
        assert_eq!(overlay_visibility(&mut app), Visibility::Inherited);
    }

    #[test]
    fn repeated_alerts_reuse_the_overlay_and_the_beat_cleans_up() {
        let mut app = suspense_app();
        let before = overlay_count(&mut app);
        for _ in 0..256 {
            app.world_mut().write_message(SoundCue::Alert);
        }
        app.update();
        assert_eq!(overlay_count(&mut app), before);
        assert_eq!(overlay_visibility(&mut app), Visibility::Inherited);

        for _ in 0..12 {
            app.update();
        }
        assert_eq!(overlay_visibility(&mut app), Visibility::Hidden);
        assert!(!app.world().resource::<SuspenseState>().active());
        assert_eq!(overlay_count(&mut app), 1);
    }

    #[test]
    fn pausing_clears_the_beat_and_discards_cues_until_resumed() {
        let mut app = suspense_app();
        app.world_mut().write_message(SoundCue::Alert);
        app.update();
        assert_eq!(overlay_visibility(&mut app), Visibility::Inherited);

        app.world_mut().resource_mut::<Session>().paused = true;
        app.world_mut().write_message(SoundCue::Alert);
        app.update();
        assert_eq!(overlay_visibility(&mut app), Visibility::Hidden);
        assert!(!app.world().resource::<SuspenseState>().active());

        app.world_mut().resource_mut::<Session>().paused = false;
        app.update();
        assert_eq!(overlay_visibility(&mut app), Visibility::Hidden);
        assert!(!app.world().resource::<SuspenseState>().active());
    }

    #[test]
    fn retry_attempt_change_removes_a_terminal_beat() {
        let mut app = suspense_app();
        app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught;
        app.world_mut().write_message(SoundCue::Caught);
        app.update();
        assert_eq!(overlay_visibility(&mut app), Visibility::Inherited);

        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.attempts += 1;
            session.outcome = Outcome::Exploring;
        }
        app.update();
        assert_eq!(overlay_visibility(&mut app), Visibility::Hidden);
        let state = app.world().resource::<SuspenseState>();
        assert_eq!(state.attempt, 2);
        assert!(!state.active());
    }

    #[test]
    fn impact_bursts_are_capped_pause_and_expire() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1. / 60.),
            ))
            .init_resource::<Session>()
            .insert_resource(Art::test_fixture())
            .add_message::<SoundCue>()
            .add_plugins(EffectsPlugin);
        app.update();
        for _ in 0..100 {
            app.world_mut().write_message(SoundCue::Impact(Vec3::ZERO));
        }
        app.update();
        let count = app.world_mut().query::<&Dust>().iter(app.world()).count();
        assert_eq!(count, 128);
        app.world_mut().resource_mut::<Session>().paused = true;
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(
            app.world_mut().query::<&Dust>().iter(app.world()).count(),
            count
        );
        app.world_mut().resource_mut::<Session>().paused = false;
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(
            app.world_mut().query::<&Dust>().iter(app.world()).count(),
            0
        );
    }
}
