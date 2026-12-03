//! Original, skippable camera stories. Gameplay owns every authoritative value.
//!
//! UI should run after `SceneSet::Presentation` and hide while `Session::in_scene`.
//! A save restore must set `SceneRequests::suppress_intro` after replacing its data;
//! this also consumes the weather-arrival cue for the loaded attempt.
use crate::{
    LaunchOptions,
    ai::{AlertState, Neighbor},
    basement::BasementProgress,
    game::{GameCamera, GameSet, NewGameRequested, Outcome, RetryRequested, Session},
    items::{Inventory, PuzzleProgress},
    player::Player,
    ui::AppScreen,
    weather::WeatherState,
    world::{Aabb, HousePlan, Shape, line_of_sight, segment_hit},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use std::time::Duration;

pub struct ScenesPlugin;

/// The camera and scene flags are final for this Update before UI reads them.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SceneSet {
    Presentation,
}

/// Set after restoring a save, including saves with no puzzle progress.
/// Consumed once: cancel presentation and baseline all cues in the loaded attempt.
#[derive(Resource, Default)]
pub struct SceneRequests {
    pub suppress_intro: bool,
}

impl Plugin for ScenesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SceneRequests>()
            .init_resource::<Director>()
            .configure_sets(Update, SceneSet::Presentation.after(GameSet::Presentation))
            .add_systems(
                Startup,
                (baseline, setup_overlay).chain().after(GameSet::Setup),
            )
            // Also observe changes from last frame's UI/save work before controls
            // and FixedUpdate. Skip/finish happens later, after gameplay systems.
            .add_systems(
                PreUpdate,
                synchronize
                    .after(bevy::input::InputSystems)
                    .before(GameSet::Controls),
            )
            .add_systems(Update, record_retry.before(GameSet::Interact))
            .add_systems(
                Update,
                (synchronize, advance, present)
                    .chain()
                    .in_set(SceneSet::Presentation),
            );
    }
}

const SKIP_KEYS: [KeyCode; 4] = [
    KeyCode::Escape,
    KeyCode::Space,
    KeyCode::Enter,
    KeyCode::NumpadEnter,
];
const SKIP_GRACE: Duration = Duration::from_millis(250);
const FADE_SECONDS: f32 = 0.45;
const SHOT_HOLD_SECONDS: f32 = 0.5;
const STORM_RAIN: f32 = 0.75;
const STORM_CLOUD_COVER: f32 = 0.8;

fn bypass(options: &LaunchOptions) -> bool {
    !options.interactive() || options.showcase
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scene {
    Intro,
    Basement,
    Escape,
    Storm,
}

struct Shot {
    seconds: f32,
    from: Vec3,
    to: Vec3,
    target: Vec3,
    target_to: Vec3,
    caption: &'static str,
}

// These are original vignettes of the procedural house, not recreations of any
// existing game's cutscenes. All coordinates describe cameras, never actors.
const INTRO: [Shot; 3] = [
    Shot {
        seconds: 2.6,
        from: Vec3::new(-19., 5.2, 27.),
        to: Vec3::new(-17.8, 5.4, 25.8),
        target: Vec3::new(-2., 10., 3.),
        target_to: Vec3::new(-2., 8.5, 5.),
        caption: "Every evening, one window stayed awake.",
    },
    Shot {
        seconds: 2.4,
        from: Vec3::new(-1.3, 1.8, 18.4),
        to: Vec3::new(-0.8, 1.85, 16.9),
        target: Vec3::new(0.1, 1.45, 8.35),
        target_to: Vec3::new(0.15, 1.5, 8.35),
        caption: "Beyond the gate, a sound came from under the house.",
    },
    Shot {
        seconds: 2.2,
        from: Vec3::new(0.1, 1.8, 14.2),
        to: Vec3::new(0.1, 1.8, 12.8),
        target: Vec3::new(0.15, 1.5, 8.2),
        target_to: Vec3::new(0.15, 1.4, 8.2),
        caption: "You crossed the street. The question came with you.",
    },
];

const BASEMENT: [Shot; 2] = [
    Shot {
        seconds: 2.2,
        from: Vec3::new(-7.4, 1.75, -3.1),
        to: Vec3::new(-7.65, 1.65, -3.65),
        target: Vec3::new(-8., 1.1, -4.8),
        target_to: Vec3::new(-8., 0.35, -5.5),
        caption: "The latch fell silent. The house seemed to listen.",
    },
    Shot {
        seconds: 2.4,
        from: Vec3::new(-8., 1.42, -5.5),
        to: Vec3::new(-8., -0.15, -7.3),
        target: Vec3::new(-8., -1.8, -8.7),
        target_to: Vec3::new(-8., -3.2, -9.4),
        caption: "Below the last step, a much older question waited.",
    },
];

const ESCAPE: [Shot; 2] = [
    Shot {
        seconds: 2.6,
        from: Vec3::new(12.6, -2.55, 8.6),
        to: Vec3::new(12.25, -2.6, 7.9),
        target: Vec3::new(11.8, -3., 5.4),
        target_to: Vec3::new(11.8, -2.65, 5.4),
        caption: "Three circuits. One key. A way back to the street.",
    },
    Shot {
        seconds: 2.8,
        from: Vec3::new(-4., 2.3, 21.),
        to: Vec3::new(-4.5, 2.5, 22.),
        target: Vec3::new(-2., 7., 1.),
        target_to: Vec3::new(-2., 9., 3.),
        caption: "The house kept its window. You kept the way out.",
    },
];

const STORM: [Shot; 2] = [
    Shot {
        seconds: 2.6,
        from: Vec3::new(-18.5, 3.2, 24.8),
        to: Vec3::new(-17.9, 3.25, 24.1),
        target: Vec3::new(-7., 18., -5.),
        target_to: Vec3::new(-11., 25., -10.),
        caption: "The sky folded into a wall of rain.",
    },
    Shot {
        seconds: 2.6,
        from: Vec3::new(-14.5, 2.3, 17.4),
        to: Vec3::new(-14.15, 2.25, 17.1),
        target: Vec3::new(-10., 7., 6.),
        target_to: Vec3::new(-9., 2.3, 9.),
        caption: "For a moment, every window watched the weather.",
    },
];

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    (t * t * t * (t * (t * 6. - 15.) + 10.)).clamp(0., 1.)
}

impl Scene {
    fn title(self) -> &'static str {
        match self {
            Self::Intro => "THE LAST LIT WINDOW",
            Self::Basement => "A WAY BELOW",
            Self::Escape => "THE STREET WAS STILL THERE",
            Self::Storm => "WHEN THE SKY ARRIVED",
        }
    }

    fn shots(self) -> &'static [Shot] {
        match self {
            Self::Intro => &INTRO,
            Self::Basement => &BASEMENT,
            Self::Escape => &ESCAPE,
            Self::Storm => &STORM,
        }
    }

    fn duration(self) -> Duration {
        Duration::from_secs_f32(self.shots().iter().map(|shot| shot.seconds).sum())
    }

    fn frame(self, elapsed: Duration, reduced_motion: bool) -> (Transform, &'static str, f32) {
        let seconds = elapsed.min(self.duration()).as_secs_f32();
        let mut local = seconds;
        let shots = self.shots();
        let mut index = 0;
        while index + 1 < shots.len() && local >= shots[index].seconds {
            local -= shots[index].seconds;
            index += 1;
        }
        let shot = &shots[index];
        local = local.min(shot.seconds);
        let caption = shot.caption;
        let (pose, fade_time, fade_length) = if reduced_motion {
            // Keep one pose for the entire vignette, including caption changes.
            // Only the overall fade changes; there are no pans or shot cuts.
            let still = &self.shots()[0];
            (
                Transform::from_translation(still.from).looking_at(still.target, Vec3::Y),
                seconds,
                self.duration().as_secs_f32(),
            )
        } else {
            // The opening hold establishes the action; the closing hold lets
            // its caption settle. Position and gaze both stop before the fade.
            let eased = ease((local - SHOT_HOLD_SECONDS) / (shot.seconds - 2. * SHOT_HOLD_SECONDS));
            (
                Transform::from_translation(shot.from.lerp(shot.to, eased))
                    .looking_at(shot.target.lerp(shot.target_to, eased), Vec3::Y),
                local,
                shot.seconds,
            )
        };
        let visible = ease(fade_time.min(fade_length - fade_time) / FADE_SECONDS);
        (pose, caption, 1. - visible)
    }
}

#[derive(Clone, Copy)]
struct Observation {
    attempt: u32,
    gate: bool,
    outcome: Outcome,
}

impl Observation {
    fn new(session: &Session, progress: &PuzzleProgress) -> Self {
        Self {
            attempt: session.attempts,
            gate: progress.basement_open,
            outcome: session.outcome,
        }
    }
}

struct CameraReturn {
    entity: Entity,
    original: Transform,
    last_scene_pose: Transform,
}

struct ActiveScene {
    scene: Scene,
    elapsed: Duration,
    presented: bool,
    released: bool,
    camera: Option<CameraReturn>,
}

#[derive(Resource, Default)]
struct Director {
    observed: Option<Observation>,
    active: Option<ActiveScene>,
    restore: Option<CameraReturn>,
    retry_attempt: Option<u32>,
    storm_attempt: Option<u32>,
}

impl Director {
    fn stop(&mut self, session: &mut Session, screen: AppScreen) {
        let active = self.active.take();
        if active.is_some() || session.in_scene {
            session.in_scene = false;
            session.paused = screen != AppScreen::Gameplay || session.outcome != Outcome::Exploring;
        }
        if let Some(camera) = active.and_then(|active| active.camera) {
            self.restore = Some(camera);
        }
    }

    fn start(&mut self, scene: Scene, session: &mut Session) {
        self.active = Some(ActiveScene {
            scene,
            elapsed: Duration::ZERO,
            presented: false,
            released: false,
            camera: None,
        });
        session.in_scene = true;
        session.paused = true;
    }
}

#[derive(SystemParam)]
struct Context<'w> {
    options: Res<'w, LaunchOptions>,
    screen: Res<'w, AppScreen>,
    progress: Res<'w, PuzzleProgress>,
    inventory: Res<'w, Inventory>,
    basement: Option<Res<'w, BasementProgress>>,
}

impl Context<'_> {
    fn fresh(&self) -> bool {
        let p = &self.progress;
        let i = &self.inventory;
        !p.archive_open
            && !p.greenhouse_open
            && !p.tower_open
            && !p.windmill_stopped
            && !p.power_off
            && !p.train_running
            && !p.boards_removed
            && !p.basement_open
            && !i.crowbar
            && !i.keycard
            && !i.umbrella
            && !i.lighter
            && !i.blue_key
            && !i.green_key
            && !i.red_key
            && i.carrying.is_none()
            && self.basement.as_ref().is_none_or(|p| {
                p.circuits == [false; 3]
                    && !p.service_key
                    && !p.escaped
                    && !p.map_known
                    && !p.map_open
            })
    }
}

#[derive(SystemParam)]
struct StormContext<'w, 's> {
    weather: Option<Res<'w, WeatherState>>,
    plan: Option<Res<'w, HousePlan>>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    players: Query<'w, 's, &'static Player, Without<Neighbor>>,
    neighbors: Query<'w, 's, &'static Neighbor>,
}

impl StormContext<'_, '_> {
    fn safe_arrival(&self) -> bool {
        if self.keys.get_pressed().next().is_some() {
            // A pending pause, jump, interaction or first movement key belongs
            // to gameplay. Wait for an idle moment before taking the camera.
            return false;
        }
        let Some(weather) = &self.weather else {
            // The original scene fixtures and lightweight game clients do not
            // need to install weather or its presentation systems.
            return false;
        };
        if !(STORM_RAIN..=1.).contains(&weather.rain)
            || !(STORM_CLOUD_COVER..=1.).contains(&weather.cloud_cover)
        {
            return false;
        }
        let (Some(plan), Ok(player)) = (&self.plan, self.players.single()) else {
            return false;
        };
        if !player.on_ground
            || !player.pos.is_finite()
            || !player.vel.is_finite()
            || player.pos.y < -0.05
            || player.vel.y.abs() > 0.25
            // Grounded wind drift remains safe; intentional movement is also
            // excluded above by held input, before its first physics tick.
            || Vec2::new(player.vel.x, player.vel.z).length_squared() > 1.
        {
            return false;
        }
        if self.neighbors.iter().any(|neighbor| {
            neighbor.state == AlertState::Chase
                || neighbor.awareness >= 0.6
                || neighbor.body.pos.distance_squared(player.pos) < 8. * 8.
        }) {
            return false;
        }
        // Sky exposure, rather than room names, excludes the house, shed,
        // glazed nursery, covered porch and underground while allowing roofs.
        let eye = player.eye();
        open_sky(eye, plan)
            && !plan
                .colliders
                .iter()
                .any(|solid| player.aabb().overlaps(solid))
    }

    fn chasing(&self) -> bool {
        self.neighbors
            .iter()
            .any(|neighbor| neighbor.state == AlertState::Chase)
    }
}

fn open_sky(eye: Vec3, plan: &HousePlan) -> bool {
    let sky = eye + Vec3::Y * 80.;
    if !line_of_sight(eye, sky, &plan.colliders) {
        return false;
    }
    // Some roofs, notably the angled porch canopy, are rendered boxes without
    // collision. Test their actual local box so a dry shelter stays indoors.
    let unit_box = Aabb::from_center(Vec3::ZERO, Vec3::ONE);
    !plan.pieces.iter().any(|piece| {
        if !matches!(piece.shape, Shape::Box)
            || !(piece.name.contains("roof") || piece.name.contains("Roof"))
        {
            return false;
        }
        let transform = &piece.transform;
        let local = |point| {
            (transform.rotation.conjugate() * (point - transform.translation)) / transform.scale
        };
        segment_hit(local(eye), local(sky), &unit_box).is_some()
    })
}

fn baseline(session: Res<Session>, progress: Res<PuzzleProgress>, mut director: ResMut<Director>) {
    // Startup Home, a direct Gameplay launch, or a loaded terminal save is a
    // baseline, not evidence that a new attempt has just begun.
    director.observed = Some(Observation::new(&session, &progress));
}

fn record_retry(
    session: Res<Session>,
    keys: Res<ButtonInput<KeyCode>>,
    new_game: Option<Res<NewGameRequested>>,
    retry: Option<Res<RetryRequested>>,
    mut director: ResMut<Director>,
) {
    // restart consumes the request in GameSet::Interact. Remember its intent
    // first, including escape retries that have no last_capture memory.
    if new_game.is_some_and(|request| request.0) {
        director.retry_attempt = None;
    } else if session.outcome != Outcome::Exploring
        && (retry.is_some_and(|request| request.0) || keys.just_pressed(KeyCode::KeyR))
    {
        director.retry_attempt = Some(session.attempts);
    }
}

fn synchronize(
    context: Context,
    storm: StormContext,
    mut session: ResMut<Session>,
    mut requests: ResMut<SceneRequests>,
    mut director: ResMut<Director>,
) {
    let now = Observation::new(&session, &context.progress);
    let previous = director.observed.replace(now);
    if previous.is_some_and(|previous| previous.attempt != now.attempt) {
        director.storm_attempt = None;
    }
    let suppress = std::mem::take(&mut requests.suppress_intro);
    if suppress {
        director.storm_attempt = Some(now.attempt);
    }
    if suppress || bypass(&context.options) || *context.screen != AppScreen::Gameplay {
        director.stop(&mut session, *context.screen);
        director.retry_attempt = None;
        return;
    }
    let Some(previous) = previous else {
        return;
    };

    if previous.attempt != now.attempt {
        let retried = director.retry_attempt.take() == Some(previous.attempt);
        director.stop(&mut session, *context.screen);
        if !retried
            && now.outcome == Outcome::Exploring
            && session.last_capture.is_none()
            && context.fresh()
        {
            director.start(Scene::Intro, &mut session);
        }
        // Progress/terminal values accompanying an attempt change belong to its
        // baseline. In particular, an already-open loaded gate is not an edge.
        return;
    }

    if let Some(active) = &director.active {
        let valid = match active.scene {
            Scene::Escape => now.outcome == Outcome::Escaped,
            Scene::Basement => now.outcome == Outcome::Exploring && now.gate,
            Scene::Intro => now.outcome == Outcome::Exploring,
            Scene::Storm => now.outcome == Outcome::Exploring && !storm.chasing(),
        };
        if !valid {
            director.stop(&mut session, *context.screen);
        }
    }
    let next = if previous.outcome != Outcome::Escaped && now.outcome == Outcome::Escaped {
        Some(Scene::Escape)
    } else if !previous.gate && now.gate && now.outcome == Outcome::Exploring {
        Some(Scene::Basement)
    } else {
        None
    };
    if let Some(scene) = next {
        director.stop(&mut session, *context.screen);
        director.start(scene, &mut session);
    }
    if director.active.is_none()
        && director.storm_attempt != Some(now.attempt)
        && now.outcome == Outcome::Exploring
        && !session.paused
        && !session.in_scene
        && storm.safe_arrival()
    {
        director.storm_attempt = Some(now.attempt);
        director.start(Scene::Storm, &mut session);
    }
    if director.active.is_some() {
        // UI, focus changes, or an external pause toggle cannot unfreeze a scene
        // before the fixed loop. We never pause Bevy's virtual or real clock.
        session.in_scene = true;
        session.paused = true;
    }
}

fn advance(
    time: Res<Time<Real>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    screen: Res<AppScreen>,
    mut session: ResMut<Session>,
    mut director: ResMut<Director>,
) {
    let Some(active) = &mut director.active else {
        return;
    };
    if !active.presented {
        active.presented = true;
        // Do not spend the launch frame's delta or accept its activating key.
        return;
    }
    active.elapsed = active.elapsed.saturating_add(time.delta());
    if !keys.any_pressed(SKIP_KEYS) {
        active.released = true;
    }
    let skipped =
        active.released && active.elapsed >= SKIP_GRACE && keys.any_just_pressed(SKIP_KEYS);
    if skipped || active.elapsed >= active.scene.duration() {
        director.stop(&mut session, *screen);
        if skipped {
            // UI runs next; the same Enter/Escape must not activate a menu.
            for key in SKIP_KEYS {
                keys.clear_just_pressed(key);
            }
        }
    }
}

#[derive(Component)]
struct SceneOverlay;

#[derive(Component)]
enum SceneLabel {
    Title,
    Caption,
    Skip,
}

impl SceneLabel {
    fn color(&self, alpha: f32) -> Color {
        let [r, g, b] = match self {
            Self::Title => [0.93, 0.64, 0.37],
            Self::Caption => [0.94, 0.92, 0.85],
            Self::Skip => [0.66, 0.7, 0.69],
        };
        Color::srgba(r, g, b, alpha)
    }
}

fn setup_overlay(
    mut commands: Commands,
    options: Res<LaunchOptions>,
    fonts: Option<ResMut<Assets<Font>>>,
    cameras: Query<Entity, With<GameCamera>>,
) {
    if bypass(&options) {
        return;
    }
    let (Some(mut fonts), Ok(camera)) = (fonts, cameras.single()) else {
        // Headless simulation needs neither rendering assets nor a camera.
        return;
    };
    let font = fonts.add(Font::from_bytes(
        include_bytes!("../assets/fonts/FiraSans-Medium.ttf").to_vec(),
    ));
    commands
        .spawn((
            Name::new("Original cinematic letterbox"),
            SceneOverlay,
            UiTargetCamera(camera),
            GlobalZIndex(1000),
            Visibility::Hidden,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::NONE),
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(0),
                    width: percent(100),
                    height: percent(10),
                    ..default()
                },
                BackgroundColor(Color::BLACK),
            ));
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: px(0),
                    width: percent(100),
                    min_height: percent(22),
                    padding: UiRect::all(px(18)),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    row_gap: px(7),
                    ..default()
                },
                BackgroundColor(Color::BLACK),
            ))
            .with_children(|bar| {
                for (tag, size) in [
                    (SceneLabel::Title, 14.),
                    (SceneLabel::Caption, 21.),
                    (SceneLabel::Skip, 12.),
                ] {
                    let color = tag.color(1.);
                    bar.spawn((
                        tag,
                        Text::new(""),
                        TextFont::from_font_size(size).with_font(font.clone()),
                        TextColor(color),
                        TextLayout::justify(Justify::Center),
                        Node {
                            // Auto width can resolve against empty Text before
                            // its first caption, leaving a min-content column.
                            // Give every line a real, bounded wrapping width.
                            width: percent(92),
                            min_width: px(0),
                            max_width: px(1000),
                            flex_shrink: 0.,
                            ..default()
                        },
                    ));
                }
            });
        });
}

fn present(
    options: Res<LaunchOptions>,
    mut director: ResMut<Director>,
    mut cameras: Query<(Entity, &mut Transform), With<GameCamera>>,
    mut overlays: Query<(&mut Node, &mut Visibility, &mut BackgroundColor), With<SceneOverlay>>,
    mut labels: Query<(&SceneLabel, &mut Text, &mut TextColor)>,
) {
    if let Some(saved) = director.restore.take()
        && let Ok((_, mut transform)) = cameras.get_mut(saved.entity)
        && *transform == saved.last_scene_pose
    {
        // A gameplay/menu camera already written this frame wins. This fallback
        // also restores immediately when there is no other camera writer.
        *transform = saved.original;
    }
    let Some(active) = &mut director.active else {
        for (mut node, mut visibility, _) in &mut overlays {
            node.display = Display::None;
            visibility.set_if_neq(Visibility::Hidden);
        }
        return;
    };
    let (pose, caption, fade) = active.scene.frame(active.elapsed, options.reduced_motion);
    if let Ok((entity, mut transform)) = cameras.single_mut() {
        if active
            .camera
            .as_ref()
            .is_none_or(|saved| saved.entity != entity)
        {
            active.camera = Some(CameraReturn {
                entity,
                original: *transform,
                last_scene_pose: pose,
            });
        }
        if let Some(saved) = &mut active.camera {
            saved.last_scene_pose = pose;
        }
        transform.set_if_neq(pose);
    }
    for (mut node, mut visibility, mut background) in &mut overlays {
        node.display = Display::Flex;
        visibility.set_if_neq(Visibility::Inherited);
        background.set_if_neq(BackgroundColor(Color::srgba(0., 0., 0., fade)));
    }
    for (tag, mut text, mut color) in &mut labels {
        let value = match tag {
            SceneLabel::Title => active.scene.title(),
            SceneLabel::Caption => caption,
            SceneLabel::Skip => "Esc / Space / Enter to skip",
        };
        if text.0 != value {
            text.0 = value.into();
        }
        // A short caption dissolve leaves most of the shot available to read.
        // The title and skip hint stay visible through every camera transition.
        let alpha = if matches!(tag, SceneLabel::Caption) {
            ((1. - fade) * 3.).min(1.)
        } else {
            1.
        };
        color.set_if_neq(TextColor(tag.color(alpha)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ai::Neighbor,
        atmosphere::{AtmospherePlugin, WorldClock},
        basement::BasementPlugin,
        game::{Art, NeighborhoodPlugin, NewGameRequested, RetryRequested},
        items::{ItemKind, Pickup},
        player::Player,
        world::PLAYER_SPAWN,
    };
    use bevy::{
        ecs::schedule::Schedules, input::mouse::AccumulatedMouseMotion, time::TimeUpdateStrategy,
    };

    struct Rig {
        app: App,
        player: Entity,
        neighbor: Entity,
        pickup: Entity,
        camera: Entity,
    }

    impl Rig {
        fn new(options: LaunchOptions) -> Self {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(options)
                .insert_resource(AppScreen::Home)
                .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                    100,
                )))
                .init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<AccumulatedMouseMotion>()
                .init_resource::<Assets<Font>>()
                .init_resource::<ClearColor>()
                .init_resource::<GlobalAmbientLight>()
                .add_plugins((NeighborhoodPlugin, BasementPlugin, AtmospherePlugin));
            // Keep the real controls, fixed physics, AI, interaction, retry,
            // basement progression and clock systems. Replace only their asset-
            // and renderer-dependent Startup with explicit headless fixtures.
            app.world_mut().resource_mut::<Schedules>().remove(Startup);
            app.insert_resource(Art::test_fixture())
                .add_plugins(ScenesPlugin);
            app.world_mut().resource_mut::<Session>().paused = true;
            let player = app.world_mut().spawn(Player::new(PLAYER_SPAWN)).id();
            let neighbor = app.world_mut().spawn(Neighbor::default()).id();
            let pickup = app
                .world_mut()
                .spawn((
                    Pickup {
                        kind: ItemKind::Box,
                        home: Vec3::new(3., 2., 25.),
                        velocity: Vec3::ZERO,
                        held: false,
                    },
                    Transform::from_xyz(3., 2., 25.),
                    Visibility::Inherited,
                ))
                .id();
            let camera = app
                .world_mut()
                .spawn((GameCamera, Transform::from_xyz(0., 2., 28.)))
                .id();
            let mut rig = Self {
                app,
                player,
                neighbor,
                pickup,
                camera,
            };
            rig.frame();
            rig
        }

        fn frame(&mut self) {
            self.app.update();
            // MinimalPlugins deliberately has no InputPlugin; emulate its
            // per-frame edge clearing while retaining held keys.
            self.app
                .world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .clear();
        }

        fn synchronize(&mut self) {
            // Exercise the actual trigger without letting physics repair an
            // intentionally airborne/moving fixture between the two checks.
            let mut schedule = Schedule::default();
            schedule.add_systems(super::synchronize);
            schedule.run(self.app.world_mut());
        }

        fn weather(&mut self, rain: f32, cloud_cover: f32) {
            self.app.init_resource::<WeatherState>();
            let mut weather = self.app.world_mut().resource_mut::<WeatherState>();
            weather.rain = rain;
            weather.cloud_cover = cloud_cover;
        }

        fn ready_for_storm(&mut self) {
            {
                let mut player = self.app.world_mut().get_mut::<Player>(self.player).unwrap();
                *player = Player::new(PLAYER_SPAWN + Vec3::Y * 0.002);
                player.on_ground = true;
                player.yaw = 0.63;
                player.pitch = -0.17;
            }
            // Let the real gameplay camera establish the exact view to return
            // to before installing the optional weather resource.
            self.frame();
            self.weather(0.9, 0.95);
        }

        fn scene(&self) -> Option<Scene> {
            self.app
                .world()
                .resource::<Director>()
                .active
                .as_ref()
                .map(|active| active.scene)
        }

        fn press(&mut self, key: KeyCode) {
            self.app
                .world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
        }

        fn release_keys(&mut self) {
            self.app
                .world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
        }

        fn new_game(&mut self) {
            *self.app.world_mut().resource_mut::<AppScreen>() = AppScreen::Gameplay;
            self.app.world_mut().resource_mut::<NewGameRequested>().0 = true;
            self.frame();
        }

        fn prepare(&mut self, scene: Scene) {
            self.new_game();
            assert_eq!(self.scene(), Some(Scene::Intro));
            if scene == Scene::Intro {
                return;
            }
            self.finish(Some(KeyCode::Enter));
            if scene == Scene::Storm {
                self.ready_for_storm();
                self.frame();
                assert_eq!(self.scene(), Some(Scene::Storm));
                return;
            }
            {
                let mut p = self.app.world_mut().resource_mut::<PuzzleProgress>();
                p.boards_removed = true;
                p.basement_open = true;
            }
            {
                let mut i = self.app.world_mut().resource_mut::<Inventory>();
                i.crowbar = true;
                i.keycard = true;
            }
            if scene == Scene::Escape {
                self.app.world_mut().resource_mut::<Session>().outcome = Outcome::Escaped;
                let mut p = self.app.world_mut().resource_mut::<BasementProgress>();
                p.circuits = [true; 3];
                p.service_key = true;
                p.escaped = true;
            }
            self.frame();
            assert_eq!(self.scene(), Some(scene));
        }

        fn finish(&mut self, key: Option<KeyCode>) {
            if let Some(key) = key {
                self.release_keys();
                for _ in 0..3 {
                    self.frame();
                }
                self.press(key);
                // Test the event before our fixture clears frame edges.
                self.app.update();
                assert!(
                    !self
                        .app
                        .world()
                        .resource::<ButtonInput<KeyCode>>()
                        .just_pressed(key),
                    "a skip must be consumed before UI sees it"
                );
                self.release_keys();
            } else {
                for _ in 0..90 {
                    if self.scene().is_none() {
                        break;
                    }
                    self.frame();
                }
            }
            assert!(self.scene().is_none(), "a scene must have a bounded finish");
        }

        fn camera(&self) -> Transform {
            *self.app.world().get::<Transform>(self.camera).unwrap()
        }

        fn snapshot(&self) -> String {
            let world = self.app.world();
            let session = world.resource::<Session>();
            let inventory = world.resource::<Inventory>();
            let basement = world.resource::<BasementProgress>();
            let neighbor = world.get::<Neighbor>(self.neighbor).unwrap();
            let pickup = world.get::<Pickup>(self.pickup).unwrap();
            // Include the player's private jump/coyote timers through Debug,
            // as well as all progression, AI body, pickup and clock state.
            format!(
                "{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}|{:?}",
                world.get::<Player>(self.player).unwrap(),
                (
                    &neighbor.body,
                    neighbor.state,
                    neighbor.awareness,
                    neighbor.facing,
                    neighbor.target,
                    neighbor.walking,
                    neighbor.last_capture,
                ),
                (
                    pickup.kind,
                    pickup.home,
                    pickup.velocity,
                    pickup.held,
                    world.get::<Transform>(self.pickup),
                    world.get::<Visibility>(self.pickup),
                ),
                (
                    inventory.crowbar,
                    inventory.keycard,
                    inventory.umbrella,
                    inventory.lighter,
                    inventory.blue_key,
                    inventory.green_key,
                    inventory.red_key,
                    inventory.carrying,
                ),
                world.resource::<PuzzleProgress>(),
                (
                    basement.circuits,
                    basement.service_key,
                    basement.escaped,
                    basement.map_known,
                    basement.map_open,
                ),
                session.outcome as u8,
                (session.attempts, session.flashlight, session.last_capture),
                session.notice,
                session.notice_for,
                session.footstep_in,
                world.resource::<WorldClock>(),
            )
        }
    }

    #[test]
    fn all_three_skip_keys_and_natural_finishes_have_identical_authoritative_results() {
        for (scene, key) in [
            (Scene::Intro, KeyCode::Space),
            (Scene::Basement, KeyCode::Enter),
            (Scene::Escape, KeyCode::Escape),
        ] {
            let mut natural = Rig::new(LaunchOptions::default());
            natural.prepare(scene);
            let before = natural.snapshot();
            natural.finish(None);
            assert_eq!(natural.snapshot(), before, "natural {scene:?}");

            let mut skipped = Rig::new(LaunchOptions::default());
            skipped.prepare(scene);
            skipped.finish(Some(key));
            assert_eq!(skipped.snapshot(), before, "skipped {scene:?}");
            assert_eq!(skipped.camera(), natural.camera());
            for rig in [&skipped, &natural] {
                let session = rig.app.world().resource::<Session>();
                assert!(!session.in_scene);
                assert_eq!(session.paused, scene == Scene::Escape);
            }
        }
    }

    #[test]
    fn scenes_freeze_real_fixed_physics_ai_interactions_and_world_clock() {
        let mut rig = Rig::new(LaunchOptions::default());
        rig.prepare(Scene::Intro);
        rig.app
            .world_mut()
            .get_mut::<Player>(rig.player)
            .unwrap()
            .vel = Vec3::new(4., -2., 1.);
        rig.app
            .world_mut()
            .get_mut::<Pickup>(rig.pickup)
            .unwrap()
            .velocity = Vec3::new(3., -1., 2.);
        rig.app
            .world_mut()
            .get_mut::<Neighbor>(rig.neighbor)
            .unwrap()
            .awareness = 0.7;
        for key in [
            KeyCode::KeyW,
            KeyCode::Space,
            KeyCode::KeyE,
            KeyCode::KeyQ,
            KeyCode::KeyG,
            KeyCode::KeyF,
        ] {
            rig.press(key);
        }
        let before = rig.snapshot();
        let fixed_before = rig.app.world().resource::<Time<Fixed>>().elapsed();
        for _ in 0..12 {
            // A stray external toggle must be repaired before the fixed loop.
            rig.app.world_mut().resource_mut::<Session>().paused = false;
            rig.frame();
            let session = rig.app.world().resource::<Session>();
            assert!(session.paused && session.in_scene);
        }
        assert!(rig.app.world().resource::<Time<Fixed>>().elapsed() > fixed_before);
        assert_eq!(rig.snapshot(), before);
        rig.finish(Some(KeyCode::Enter));
        rig.press(KeyCode::KeyW);
        rig.frame();
        assert_ne!(
            rig.snapshot(),
            before,
            "the same simulation resumes after the scene"
        );
    }

    #[test]
    fn held_launch_keys_and_the_first_scene_frame_cannot_skip() {
        for key in SKIP_KEYS {
            let mut rig = Rig::new(LaunchOptions::default());
            rig.press(key);
            rig.new_game();
            assert_eq!(rig.scene(), Some(Scene::Intro));
            for _ in 0..6 {
                rig.frame();
            }
            assert_eq!(rig.scene(), Some(Scene::Intro), "held {key:?}");
            rig.release_keys();
            rig.frame();
            rig.press(key);
            rig.frame();
            assert!(rig.scene().is_none());
        }
    }

    #[test]
    fn home_settings_and_outcome_changes_cancel_without_replaying() {
        for screen in [AppScreen::Home, AppScreen::Settings] {
            for scene in [Scene::Intro, Scene::Escape] {
                let mut rig = Rig::new(LaunchOptions::default());
                rig.prepare(scene);
                *rig.app.world_mut().resource_mut::<AppScreen>() = screen;
                rig.frame();
                assert!(rig.scene().is_none());
                let session = rig.app.world().resource::<Session>();
                assert!(!session.in_scene && session.paused);
                *rig.app.world_mut().resource_mut::<AppScreen>() = AppScreen::Gameplay;
                rig.frame();
                assert!(rig.scene().is_none());
            }
        }
        let mut rig = Rig::new(LaunchOptions::default());
        rig.prepare(Scene::Intro);
        rig.app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught;
        rig.frame();
        assert!(rig.scene().is_none());
        assert!(rig.app.world().resource::<Session>().paused);
    }

    #[test]
    fn fresh_new_game_resets_active_scenes_and_capture_retries_keep_their_memory() {
        let mut rig = Rig::new(LaunchOptions::default());
        rig.prepare(Scene::Escape);
        rig.new_game();
        assert_eq!(rig.scene(), Some(Scene::Intro));
        assert_eq!(
            rig.app
                .world()
                .resource::<Director>()
                .active
                .as_ref()
                .unwrap()
                .elapsed,
            Duration::ZERO
        );
        assert!(!rig.app.world().resource::<PuzzleProgress>().basement_open);
        rig.finish(Some(KeyCode::Space));

        // A completed-run retry has no capture memory, but is still a retry.
        rig.app.world_mut().resource_mut::<Session>().outcome = Outcome::Escaped;
        rig.frame();
        assert_eq!(rig.scene(), Some(Scene::Escape));
        rig.app.world_mut().resource_mut::<RetryRequested>().0 = true;
        rig.frame();
        assert!(rig.scene().is_none());
        assert_eq!(rig.app.world().resource::<Session>().last_capture, None);

        let capture = Vec3::new(1., 2., 3.);
        {
            let mut session = rig.app.world_mut().resource_mut::<Session>();
            session.outcome = Outcome::Caught;
            session.last_capture = Some(capture);
        }
        rig.app.world_mut().resource_mut::<RetryRequested>().0 = true;
        rig.frame();
        assert!(rig.scene().is_none());
        assert_eq!(
            rig.app.world().resource::<Session>().last_capture,
            Some(capture)
        );
        assert!(!rig.app.world().resource::<Session>().in_scene);
        rig.new_game();
        assert_eq!(rig.scene(), Some(Scene::Intro));
        assert_eq!(rig.app.world().resource::<Session>().last_capture, None);
    }

    #[test]
    fn diagnostic_modes_bypass_flags_fonts_and_overlay_entirely() {
        let mut modes: Vec<LaunchOptions> = (0..6).map(|_| LaunchOptions::default()).collect();
        modes[0].overview = true;
        modes[1].screenshot = Some("unused.png".into());
        modes[2].frames = Some(1);
        modes[3].profile_encounter = Some("unused.csv".into());
        modes[4].inspect = Some(crate::Inspection::Basement);
        modes[5].showcase = true;
        for options in modes {
            let mut rig = Rig::new(options);
            rig.new_game();
            rig.app
                .world_mut()
                .resource_mut::<PuzzleProgress>()
                .basement_open = true;
            rig.frame();
            rig.app.world_mut().resource_mut::<Session>().outcome = Outcome::Escaped;
            rig.app.world_mut().resource_mut::<Session>().paused = false;
            rig.frame();
            assert!(rig.scene().is_none());
            let session = rig.app.world().resource::<Session>();
            assert!(!session.in_scene && !session.paused);
            assert_eq!(rig.app.world().resource::<Assets<Font>>().len(), 0);
            assert_eq!(
                rig.app
                    .world_mut()
                    .query::<&SceneOverlay>()
                    .iter(rig.app.world())
                    .count(),
                0
            );
        }
    }

    #[test]
    fn reduced_motion_uses_one_pose_across_captions_with_only_a_fade() {
        for scene in [Scene::Intro, Scene::Basement, Scene::Escape] {
            let mut rig = Rig::new(LaunchOptions {
                reduced_motion: true,
                ..default()
            });
            rig.prepare(scene);
            let still = rig.camera();
            let count = rig.app.world().entities().len();
            let mut fades = Vec::new();
            let mut captions = Vec::new();
            for _ in 0..34 {
                rig.frame();
                assert_eq!(rig.camera(), still);
                assert_eq!(rig.app.world().entities().len(), count);
                let mut query = rig
                    .app
                    .world_mut()
                    .query_filtered::<&BackgroundColor, With<SceneOverlay>>();
                let alpha = query.single(rig.app.world()).unwrap().0.to_srgba().alpha;
                assert!(alpha.is_finite() && (0.0..=1.0).contains(&alpha));
                fades.push(alpha);
                let mut query = rig.app.world_mut().query::<(&SceneLabel, &Text)>();
                for (tag, text) in query.iter(rig.app.world()) {
                    if matches!(tag, SceneLabel::Caption) && !captions.contains(&text.0) {
                        captions.push(text.0.clone());
                    }
                }
            }
            assert!(fades.iter().any(|alpha| *alpha > 0.) && fades.contains(&0.));
            assert_eq!(
                captions.len(),
                2,
                "captions advance without moving the camera"
            );
            rig.finish(None);
        }
    }

    #[test]
    fn scene_time_is_bounded_even_when_the_virtual_clock_is_paused_or_a_frame_stalls() {
        let mut rig = Rig::new(LaunchOptions::default());
        rig.prepare(Scene::Intro);
        rig.app.world_mut().resource_mut::<Time<Virtual>>().pause();
        let fixed = rig.app.world().resource::<Time<Fixed>>().elapsed();
        rig.app
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(60)));
        rig.frame();
        assert!(rig.scene().is_none());
        assert!(!rig.app.world().resource::<Session>().paused);
        assert_eq!(rig.app.world().resource::<Time<Fixed>>().elapsed(), fixed);
        assert!(rig.camera().translation.is_finite());
    }

    #[test]
    fn loaded_attempts_baseline_all_cues_and_clear_the_one_shot_request() {
        for (gate, outcome, increment_attempt) in [
            (false, Outcome::Exploring, true),
            (true, Outcome::Exploring, true),
            (true, Outcome::Escaped, true),
            (false, Outcome::Exploring, false),
            (true, Outcome::Exploring, false),
            (true, Outcome::Escaped, false),
        ] {
            let mut rig = Rig::new(LaunchOptions::default());
            rig.prepare(Scene::Intro);
            // Save restore is PostUpdate: the new values arrive between frames.
            {
                let mut session = rig.app.world_mut().resource_mut::<Session>();
                session.attempts += u32::from(increment_attempt);
                session.outcome = outcome;
                session.in_scene = false;
                session.paused = outcome != Outcome::Exploring;
            }
            rig.app
                .world_mut()
                .resource_mut::<PuzzleProgress>()
                .basement_open = gate;
            rig.app
                .world_mut()
                .resource_mut::<SceneRequests>()
                .suppress_intro = true;
            rig.frame();
            assert!(rig.scene().is_none());
            assert!(!rig.app.world().resource::<SceneRequests>().suppress_intro);
            assert!(!rig.app.world().resource::<Session>().in_scene);
            rig.frame();
            assert!(
                rig.scene().is_none(),
                "no deferred replay after the load frame"
            );
        }
    }

    #[test]
    fn starting_home_or_already_progressed_never_invents_an_intro() {
        let mut rig = Rig::new(LaunchOptions::default());
        for _ in 0..3 {
            rig.frame();
        }
        assert!(rig.scene().is_none());
        *rig.app.world_mut().resource_mut::<AppScreen>() = AppScreen::Gameplay;
        rig.frame();
        assert!(rig.scene().is_none());
        rig.app.world_mut().resource_mut::<Session>().attempts += 1;
        rig.app.world_mut().resource_mut::<Inventory>().blue_key = true;
        rig.frame();
        assert!(
            rig.scene().is_none(),
            "inventory is progression even with no open doors"
        );
        rig.app.world_mut().resource_mut::<Session>().attempts += 1;
        *rig.app.world_mut().resource_mut::<Inventory>() = Inventory::default();
        rig.app
            .world_mut()
            .resource_mut::<PuzzleProgress>()
            .basement_open = true;
        rig.frame();
        assert!(
            rig.scene().is_none(),
            "an attempt change baselines an already-open gate"
        );
    }

    #[test]
    fn escape_preempts_reveal_and_reveals_the_terminal_menu_only_after_finishing() {
        let mut rig = Rig::new(LaunchOptions::default());
        rig.prepare(Scene::Basement);
        rig.app.world_mut().resource_mut::<Session>().outcome = Outcome::Escaped;
        rig.frame();
        assert_eq!(rig.scene(), Some(Scene::Escape));
        assert!(rig.app.world().resource::<Session>().in_scene);
        rig.finish(None);
        let session = rig.app.world().resource::<Session>();
        assert!(session.outcome == Outcome::Escaped && session.paused && !session.in_scene);
        rig.frame();
        assert!(
            rig.scene().is_none(),
            "terminal outcome is not replayed every frame"
        );
    }

    #[test]
    fn overlay_and_bundled_font_are_reused_across_attempts() {
        let mut rig = Rig::new(LaunchOptions::default());
        let mut query = rig
            .app
            .world_mut()
            .query_filtered::<Entity, With<SceneOverlay>>();
        let overlay = query.single(rig.app.world()).unwrap();
        let count = rig.app.world().entities().len();
        for _ in 0..3 {
            rig.new_game();
            rig.finish(Some(KeyCode::Enter));
            assert_eq!(rig.app.world().entities().len(), count);
            assert_eq!(rig.app.world().resource::<Assets<Font>>().len(), 1);
            assert_eq!(
                rig.app.world().get::<Node>(overlay).unwrap().display,
                Display::None
            );
            assert_eq!(
                *rig.app.world().get::<Visibility>(overlay).unwrap(),
                Visibility::Hidden
            );
        }
        let mut query = rig
            .app
            .world_mut()
            .query_filtered::<&TextFont, With<SceneLabel>>();
        for font in query.iter(rig.app.world()) {
            let bevy::text::FontSource::Handle(handle) = &font.font else {
                panic!("scene text must use the bundled Fira Sans handle");
            };
            assert!(
                rig.app
                    .world()
                    .resource::<Assets<Font>>()
                    .contains(handle.id())
            );
        }
    }

    #[test]
    fn storm_arrival_requires_strong_rain_safe_ground_and_an_open_sky() {
        let mut rig = Rig::new(LaunchOptions::default());
        rig.new_game();
        rig.finish(Some(KeyCode::Enter));
        rig.ready_for_storm();
        rig.app.world_mut().remove_resource::<WeatherState>();
        rig.synchronize();
        assert!(
            rig.scene().is_none(),
            "weather remains an optional dependency"
        );
        for (rain, cloud) in [
            (0.749, 0.95),
            (0.9, 0.799),
            (f32::NAN, 1.),
            (1., f32::INFINITY),
            (1.01, 1.),
        ] {
            rig.weather(rain, cloud);
            rig.synchronize();
            assert!(rig.scene().is_none(), "weather {rain}/{cloud}");
        }
        rig.weather(STORM_RAIN, STORM_CLOUD_COVER);
        rig.app
            .world_mut()
            .get_mut::<Neighbor>(rig.neighbor)
            .unwrap()
            .body
            .pos = Vec3::new(80., 0., 80.);
        for (position, grounded, velocity) in [
            (PLAYER_SPAWN, false, Vec3::ZERO),
            (PLAYER_SPAWN, true, Vec3::Y * 2.),
            (PLAYER_SPAWN, true, Vec3::X * 2.),
            (Vec3::splat(f32::NAN), true, Vec3::ZERO),
            (Vec3::new(-2., 0.122, 0.), true, Vec3::ZERO),
            (Vec3::new(0., 0., -28.), true, Vec3::ZERO),
            (Vec3::new(-29., 0., -10.), true, Vec3::ZERO),
            (Vec3::new(26.5, 0., -5.), true, Vec3::ZERO),
            (Vec3::new(0., 0.24, 9.5), true, Vec3::ZERO),
            (Vec3::new(-8., -2., -7.3), true, Vec3::ZERO),
        ] {
            {
                let mut player = rig.app.world_mut().get_mut::<Player>(rig.player).unwrap();
                *player = Player::new(position);
                player.on_ground = grounded;
                player.vel = velocity;
            }
            rig.synchronize();
            assert!(rig.scene().is_none(), "unsafe player at {position:?}");
            assert!(
                rig.app
                    .world()
                    .resource::<Director>()
                    .storm_attempt
                    .is_none()
            );
        }
        {
            let mut player = rig.app.world_mut().get_mut::<Player>(rig.player).unwrap();
            *player = Player::new(PLAYER_SPAWN);
            player.on_ground = true;
            // The grounded weather controller can drift an idle player at
            // roughly 0.3 m/s; that must not starve the arrival vignette.
            player.vel = Vec3::new(0.24, 0., 0.18);
        }
        rig.synchronize();
        assert_eq!(rig.scene(), Some(Scene::Storm));
        assert_eq!(
            rig.app.world().get::<Player>(rig.player).unwrap().vel,
            Vec3::new(0.24, 0., 0.18),
            "starting a scene preserves the authoritative wind velocity"
        );
    }

    #[test]
    fn storm_arrival_waits_through_menus_pauses_diagnostics_and_existing_scenes() {
        let mut rig = Rig::new(LaunchOptions::default());
        rig.new_game();
        rig.finish(Some(KeyCode::Enter));
        rig.ready_for_storm();
        for screen in [AppScreen::Home, AppScreen::Settings] {
            *rig.app.world_mut().resource_mut::<AppScreen>() = screen;
            rig.synchronize();
            assert!(rig.scene().is_none());
        }
        *rig.app.world_mut().resource_mut::<AppScreen>() = AppScreen::Gameplay;
        rig.app.world_mut().resource_mut::<Session>().paused = true;
        rig.synchronize();
        assert!(rig.scene().is_none());
        assert!(rig.app.world().resource::<Session>().paused);
        rig.app.world_mut().resource_mut::<Session>().paused = false;
        for mode in 0..7 {
            {
                let mut options = rig.app.world_mut().resource_mut::<LaunchOptions>();
                *options = LaunchOptions::default();
                match mode {
                    0 => options.overview = true,
                    1 => options.screenshot = Some("unused.png".into()),
                    2 => options.frames = Some(1),
                    3 => options.profile_encounter = Some("unused.csv".into()),
                    4 => options.inspect = Some(crate::Inspection::Courtyard),
                    5 => options.showcase = true,
                    _ => options.menu_preview = true,
                }
            }
            rig.synchronize();
            assert!(rig.scene().is_none(), "diagnostic {mode}");
        }
        *rig.app.world_mut().resource_mut::<LaunchOptions>() = LaunchOptions::default();
        for key in [
            KeyCode::Escape,
            KeyCode::KeyW,
            KeyCode::Space,
            KeyCode::KeyE,
        ] {
            rig.press(key);
            rig.synchronize();
            assert!(rig.scene().is_none(), "pending gameplay key {key:?}");
            rig.release_keys();
        }
        assert!(
            rig.app
                .world()
                .resource::<Director>()
                .storm_attempt
                .is_none()
        );
        rig.synchronize();
        assert_eq!(rig.scene(), Some(Scene::Storm));

        for scene in [Scene::Intro, Scene::Basement, Scene::Escape] {
            let mut rig = Rig::new(LaunchOptions::default());
            rig.prepare(scene);
            rig.weather(0.9, 0.95);
            rig.app
                .world_mut()
                .get_mut::<Player>(rig.player)
                .unwrap()
                .on_ground = true;
            rig.synchronize();
            assert_eq!(rig.scene(), Some(scene));
            assert!(
                rig.app
                    .world()
                    .resource::<Director>()
                    .storm_attempt
                    .is_none()
            );
        }
    }

    #[test]
    fn storm_waits_for_neighbor_safety_and_cancels_immediately_if_a_chase_begins() {
        let mut rig = Rig::new(LaunchOptions::default());
        rig.new_game();
        rig.finish(Some(KeyCode::Enter));
        rig.ready_for_storm();
        for danger in 0..3 {
            {
                let mut neighbor = rig
                    .app
                    .world_mut()
                    .get_mut::<Neighbor>(rig.neighbor)
                    .unwrap();
                *neighbor = Neighbor::default();
                match danger {
                    0 => neighbor.state = AlertState::Chase,
                    1 => neighbor.awareness = 0.6,
                    _ => neighbor.body.pos = PLAYER_SPAWN + Vec3::X * 6.,
                }
            }
            rig.synchronize();
            assert!(rig.scene().is_none(), "neighbor danger {danger}");
            assert!(
                rig.app
                    .world()
                    .resource::<Director>()
                    .storm_attempt
                    .is_none()
            );
        }
        *rig.app
            .world_mut()
            .get_mut::<Neighbor>(rig.neighbor)
            .unwrap() = Neighbor::default();
        let original = rig.camera();
        rig.frame();
        assert_eq!(rig.scene(), Some(Scene::Storm));
        rig.app
            .world_mut()
            .get_mut::<Neighbor>(rig.neighbor)
            .unwrap()
            .state = AlertState::Chase;
        rig.frame();
        assert!(rig.scene().is_none());
        assert_eq!(rig.camera(), original);
        let session = rig.app.world().resource::<Session>();
        assert!(!session.in_scene && !session.paused);
        assert_eq!(
            rig.app.world().resource::<Director>().storm_attempt,
            Some(session.attempts)
        );
    }

    #[test]
    fn storm_skip_and_natural_finish_preserve_state_and_return_the_exact_player_camera() {
        for key in [
            None,
            Some(KeyCode::Escape),
            Some(KeyCode::Space),
            Some(KeyCode::Enter),
            Some(KeyCode::NumpadEnter),
        ] {
            let mut rig = Rig::new(LaunchOptions::default());
            rig.new_game();
            rig.finish(Some(KeyCode::Enter));
            rig.ready_for_storm();
            let original = rig.camera();
            let before = rig.snapshot();
            let weather = rig.app.world().resource::<WeatherState>().snapshot();
            rig.frame();
            assert_eq!(rig.scene(), Some(Scene::Storm));
            assert_eq!(
                rig.snapshot(),
                before,
                "starting the storm must not move actors"
            );
            rig.finish(key);
            assert_eq!(rig.snapshot(), before, "storm finish {key:?}");
            assert_eq!(
                rig.app.world().resource::<WeatherState>().snapshot(),
                weather
            );
            assert_eq!(rig.camera(), original, "storm camera return {key:?}");
            let session = rig.app.world().resource::<Session>();
            assert!(!session.paused && !session.in_scene);
            assert_eq!(
                rig.app.world().resource::<Director>().storm_attempt,
                Some(session.attempts)
            );
            for _ in 0..4 {
                rig.frame();
                assert!(
                    rig.scene().is_none(),
                    "ongoing rain cannot replay the vignette"
                );
            }
        }
    }

    #[test]
    fn storm_reduced_motion_keeps_one_still_and_advances_readable_captions() {
        let mut rig = Rig::new(LaunchOptions {
            reduced_motion: true,
            ..default()
        });
        rig.prepare(Scene::Storm);
        let original = rig
            .app
            .world()
            .resource::<Director>()
            .active
            .as_ref()
            .unwrap()
            .camera
            .as_ref()
            .unwrap()
            .original;
        let still = rig.camera();
        let entities = rig.app.world().entities().len();
        let before = rig.snapshot();
        let mut captions = Vec::new();
        for _ in 0..40 {
            rig.frame();
            assert_eq!(rig.scene(), Some(Scene::Storm));
            assert_eq!(rig.camera(), still);
            assert_eq!(rig.snapshot(), before);
            assert_eq!(rig.app.world().entities().len(), entities);
            let mut labels = rig
                .app
                .world_mut()
                .query::<(&SceneLabel, &Text, &TextColor)>();
            for (label, text, color) in labels.iter(rig.app.world()) {
                if matches!(label, SceneLabel::Caption)
                    && color.0.to_srgba().alpha > 0.95
                    && !captions.contains(&text.0)
                {
                    captions.push(text.0.clone());
                }
            }
        }
        assert_eq!(captions.len(), 2);
        rig.finish(None);
        assert_eq!(rig.camera(), original);
    }

    #[test]
    fn loaded_attempts_consume_storm_even_before_rain_arrives_and_new_games_reset_it() {
        for increment in [false, true] {
            let mut rig = Rig::new(LaunchOptions::default());
            rig.prepare(Scene::Storm);
            {
                let mut session = rig.app.world_mut().resource_mut::<Session>();
                session.attempts += u32::from(increment);
                session.in_scene = false;
                session.paused = false;
            }
            rig.weather(0., 0.);
            rig.app
                .world_mut()
                .resource_mut::<SceneRequests>()
                .suppress_intro = true;
            rig.frame();
            assert!(rig.scene().is_none());
            assert!(!rig.app.world().resource::<SceneRequests>().suppress_intro);
            rig.weather(0.95, 1.);
            for _ in 0..4 {
                rig.frame();
                assert!(rig.scene().is_none(), "loaded storm must not replay later");
            }
            rig.new_game();
            assert_eq!(rig.scene(), Some(Scene::Intro));
            assert!(
                rig.app
                    .world()
                    .resource::<Director>()
                    .storm_attempt
                    .is_none()
            );
            rig.finish(Some(KeyCode::Space));
            rig.app
                .world_mut()
                .get_mut::<Player>(rig.player)
                .unwrap()
                .on_ground = true;
            rig.frame();
            assert_eq!(rig.scene(), Some(Scene::Storm));
        }
    }

    #[test]
    fn retry_resets_the_storm_cue_without_replaying_the_intro() {
        let mut rig = Rig::new(LaunchOptions::default());
        rig.prepare(Scene::Storm);
        rig.finish(Some(KeyCode::Enter));
        let attempt = rig.app.world().resource::<Session>().attempts;
        {
            let mut session = rig.app.world_mut().resource_mut::<Session>();
            session.outcome = Outcome::Caught;
            session.last_capture = Some(Vec3::new(2., 0., 3.));
        }
        rig.app.world_mut().resource_mut::<RetryRequested>().0 = true;
        rig.frame();
        assert_eq!(rig.app.world().resource::<Session>().attempts, attempt + 1);
        assert!(rig.scene().is_none());
        assert!(
            rig.app
                .world()
                .resource::<Director>()
                .storm_attempt
                .is_none()
        );
        rig.app
            .world_mut()
            .get_mut::<Player>(rig.player)
            .unwrap()
            .on_ground = true;
        rig.frame();
        assert_eq!(rig.scene(), Some(Scene::Storm));
    }

    #[test]
    fn every_authored_camera_path_has_clearance_and_settled_opening_and_closing_holds() {
        let plan = HousePlan::default();
        assert!(
            !open_sky(Vec3::new(0., 1.89, 9.5), &plan),
            "the rendered porch canopy is shelter even without collision"
        );
        assert!(
            !open_sky(Vec3::new(0., 1.65, -28.), &plan),
            "glass nursery roofing is shelter"
        );
        assert!(
            open_sky(Vec3::new(26.5, 5.25, -5.), &plan),
            "the exposed garage rooftop can witness the storm"
        );
        for scene in [Scene::Intro, Scene::Basement, Scene::Escape, Scene::Storm] {
            let mut offset = 0.;
            for shot in scene.shots() {
                for solid in &plan.colliders {
                    let expanded = Aabb {
                        min: solid.min - Vec3::splat(0.12),
                        max: solid.max + Vec3::splat(0.12),
                    };
                    assert!(
                        segment_hit(shot.from, shot.to, &expanded).is_none(),
                        "camera {scene:?}: {:?} -> {:?} crosses {solid:?}",
                        shot.from,
                        shot.to
                    );
                }
                for local in [
                    0.1,
                    SHOT_HOLD_SECONDS - 0.05,
                    shot.seconds - SHOT_HOLD_SECONDS + 0.05,
                    shot.seconds - 0.1,
                ] {
                    let (pose, _, fade) =
                        scene.frame(Duration::from_secs_f32(offset + local), false);
                    let held = if local < SHOT_HOLD_SECONDS {
                        shot.from
                    } else {
                        shot.to
                    };
                    assert!(
                        pose.translation.distance(held) < 0.00001,
                        "unsettled {scene:?}"
                    );
                    assert!(pose.rotation.is_finite() && (0.0..=1.0).contains(&fade));
                }
                offset += shot.seconds;
            }
            let (last, _, _) = scene.frame(scene.duration(), false);
            assert!(last.translation.distance(scene.shots().last().unwrap().to) < 0.00001);
        }
        assert!((4.0..=6.0).contains(&Scene::Storm.duration().as_secs_f32()));
    }
}
