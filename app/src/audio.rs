//! Original synthesized audio with distance/occlusion mixing and managed pause.
use crate::{
    LaunchOptions,
    atmosphere::WorldClock,
    game::{GameCamera, GameSet, Outcome, Session, Train},
    items::PuzzleProgress,
    player::Player,
    props::{InteractiveProp, PropKind},
    weather::{TORNADO_CENTER, WeatherShelter, WeatherState},
    world::{
        Aabb, CollisionWorld, GENERATOR, HousePlan, Paint, Shape, WINDMILL_SWITCH, line_of_sight,
    },
};
use bevy::{
    audio::{SpatialScale, Volume},
    ecs::system::SystemParam,
    prelude::*,
};

const EFFECT_RATE: u32 = 22050;
const STEP_VARIANTS: usize = 4;
const MAX_VOICES: usize = 24;
const MAX_NEW_VOICES: usize = 8;

#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum SoundCue {
    Step,
    Door,
    Pickup,
    Throw,
    Impact(Vec3),
    Alert,
    Caught,
    Win,
    Toggle,
    Ring,
    Read,
    NeighborStep(Vec3),
    /// Emitted by weather after the sound propagation delay; strength is 0..1.
    Thunder(Vec3, f32),
    Glass(Vec3),
    Jump(Vec3),
    /// Downward impact speed in metres/second (normalized 0..1 also accepted).
    Land(Vec3, f32),
    Umbrella,
    Lighter(bool),
    Place(Vec3),
}
#[derive(Resource)]
struct Sounds {
    effects: Vec<Handle<AudioSource>>,
    steps: [[Handle<AudioSource>; STEP_VARIANTS]; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
enum Effect {
    Door,
    Pickup,
    Throw,
    Impact,
    Alert,
    Caught,
    Win,
    Toggle,
    Ring,
    Read,
    Glass,
    Thunder,
    ThunderMuffled,
    Jump,
    Land,
    Umbrella,
    LighterOn,
    LighterOff,
    Place,
}
impl Effect {
    const ALL: [Self; 19] = [
        Self::Door,
        Self::Pickup,
        Self::Throw,
        Self::Impact,
        Self::Alert,
        Self::Caught,
        Self::Win,
        Self::Toggle,
        Self::Ring,
        Self::Read,
        Self::Glass,
        Self::Thunder,
        Self::ThunderMuffled,
        Self::Jump,
        Self::Land,
        Self::Umbrella,
        Self::LighterOn,
        Self::LighterOff,
        Self::Place,
    ];
    fn seconds(self) -> f32 {
        match self {
            Self::Thunder | Self::ThunderMuffled => 3.6,
            Self::Glass => 1.1,
            Self::Win => 1.8,
            Self::Caught => 0.6,
            Self::Alert | Self::Ring | Self::Umbrella => 0.5,
            Self::Door | Self::Pickup => 0.35,
            Self::Land | Self::LighterOn => 0.28,
            Self::Impact => 0.22,
            Self::Read => 0.2,
            Self::Throw | Self::Jump | Self::Place => 0.18,
            Self::Toggle | Self::LighterOff => 0.1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
enum FootSurface {
    Wood,
    Grass,
    Stone,
}

#[derive(Default)]
struct StepSequence([[u8; 3]; 2]);
impl StepSequence {
    fn next(&mut self, surface: FootSurface, neighbor: bool) -> (usize, f32) {
        const ORDER: [usize; 8] = [0, 2, 1, 3, 2, 0, 3, 1];
        let counter = &mut self.0[usize::from(neighbor)][surface as usize];
        let index = usize::from(*counter) % ORDER.len();
        *counter = counter.wrapping_add(1);
        (ORDER[index], [0.98, 1.025, 1., 1.04][index % 4])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shelter {
    Open,
    Covered,
    Inside,
    Underground,
}

/// Room volumes include the appended gardens, garage and nursery. An overhead
/// solid also catches porch roofs and covered outdoor walks outside named rooms.
pub(crate) fn shelter_at(plan: Option<&HousePlan>, feet: Vec3, solids: &[Aabb]) -> Shelter {
    if feet.y < -1.5 {
        return Shelter::Underground;
    }
    let eye = feet + Vec3::Y * 1.65;
    let room = plan.map_or("", |plan| plan.room_at(feet + Vec3::Y * 0.8));
    let outdoor = [
        "garden",
        "Garden",
        "courtyard",
        "yard",
        "passage",
        "apron",
        "roof",
        "Roof",
        "Court",
        "porch",
    ]
    .iter()
    .any(|word| room.contains(word));
    if !room.is_empty() && !outdoor {
        return Shelter::Inside;
    }
    if solids.iter().any(|bounds| {
        bounds.min.y > eye.y + 0.1
            && bounds.min.y < eye.y + 10.
            && eye.x > bounds.min.x
            && eye.x < bounds.max.x
            && eye.z > bounds.min.z
            && eye.z < bounds.max.z
    }) {
        Shelter::Covered
    } else {
        Shelter::Open
    }
}

/// Use the same rotated roof cache as visible rain and wet materials. The
/// fallback keeps small headless clients independent of weather presentation.
pub(crate) fn shelter_with_roofs(
    plan: Option<&HousePlan>,
    feet: Vec3,
    solids: &[Aabb],
    roofs: Option<&WeatherShelter>,
) -> Shelter {
    let shelter = shelter_at(plan, feet, solids);
    if shelter == Shelter::Open
        && roofs.is_some_and(|roofs| roofs.is_sheltered(feet + Vec3::Y * 1.65, solids))
    {
        Shelter::Covered
    } else {
        shelter
    }
}

fn surface_at(plan: Option<&HousePlan>, feet: Vec3) -> FootSurface {
    let Some(plan) = plan else {
        return FootSurface::Stone;
    };
    let mut closest = 0.22;
    let mut found = None;
    for piece in &plan.pieces {
        if !matches!(piece.shape, Shape::Box) || piece.transform.scale.y.abs() > 0.8 {
            continue;
        }
        let local = piece.transform.rotation.inverse() * (feet - piece.transform.translation);
        let half = piece.transform.scale.abs() * 0.5;
        let gap = (local.y - half.y).abs();
        if gap < closest && local.x.abs() <= half.x + 0.08 && local.z.abs() <= half.z + 0.08 {
            found = Some(match piece.paint {
                Paint::Wood | Paint::DarkWood | Paint::Trunk => FootSurface::Wood,
                Paint::Grass | Paint::Leaf => FootSurface::Grass,
                _ => FootSurface::Stone,
            });
            closest = gap;
        }
    }
    found.unwrap_or_else(|| {
        let room = plan.room_at(feet + Vec3::Y * 0.8);
        if [
            "Kitchen",
            "Bathroom",
            "Garage",
            "greenhouse",
            "courtyard",
            "basement",
            "apron",
        ]
        .iter()
        .any(|word| room.contains(word))
            || feet.y < -1.5
        {
            FootSurface::Stone
        } else if ["garden", "yard", "Court"]
            .iter()
            .any(|word| room.contains(word))
        {
            FootSurface::Grass
        } else {
            FootSurface::Wood
        }
    })
}

#[derive(Clone, Copy)]
enum Sample {
    Effect(Effect),
    Step(FootSurface, usize),
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum AudioCategory {
    Effects,
    Weather,
}

#[derive(Component, Clone, Copy)]
struct CueVoice {
    remaining: f32,
    gain: f32,
    source: Option<Vec3>,
    range: f32,
    priority: u8,
    category: AudioCategory,
    attempt: u32,
}
#[derive(Clone, Copy)]
struct CueRequest {
    sample: Sample,
    voice: CueVoice,
    speed: f32,
}
#[derive(Component)]
struct GameAudio;
#[derive(Component)]
struct Ambience(LoopKind);
#[derive(Clone, Copy)]
enum LoopKind {
    Wind,
    Night,
    House,
    Underground,
    Generator,
    Windmill,
    Train,
    Prop(Entity, PropKind),
    Rain(u8, bool),
    WeatherWind(bool),
    Tornado(bool),
}
pub struct SoundPlugin;
impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::music::MusicPlugin)
            .add_systems(Startup, setup_audio.after(GameSet::Setup))
            .add_systems(
                Update,
                (expire_voices, play_cues, mix_audio)
                    .chain()
                    .after(crate::scenes::SceneSet::Presentation),
            );
    }
}
fn setup_audio(
    mut commands: Commands,
    mut sources: ResMut<Assets<AudioSource>>,
    options: Res<LaunchOptions>,
    props: Query<(Entity, &InteractiveProp)>,
    cameras: Query<Entity, With<GameCamera>>,
) {
    if options.quiet {
        return;
    }
    let effects = Effect::ALL
        .into_iter()
        .map(|effect| {
            sources.add(AudioSource {
                bytes: effect_wav(effect).into(),
            })
        })
        .collect();
    let steps = [FootSurface::Wood, FootSurface::Grass, FootSurface::Stone].map(|surface| {
        std::array::from_fn(|variant| {
            sources.add(AudioSource {
                bytes: footstep_wav(surface, variant).into(),
            })
        })
    });
    commands.insert_resource(Sounds { effects, steps });
    if let Ok(camera) = cameras.single() {
        commands.entity(camera).insert(SpatialListener::new(0.7));
    }
    for kind in [
        LoopKind::Wind,
        LoopKind::Night,
        LoopKind::House,
        LoopKind::Underground,
        LoopKind::Generator,
        LoopKind::Windmill,
        LoopKind::Train,
    ] {
        spawn_loop(&mut commands, &mut sources, kind, ambient_wav(kind));
    }
    // Reuse samples for taps and appliances rather than synthesizing per frame.
    for prop_kind in [
        PropKind::Television,
        PropKind::Telephone,
        PropKind::Sink,
        PropKind::Shower,
        PropKind::Kettle,
    ] {
        let sample = sources.add(AudioSource {
            bytes: ambient_wav(LoopKind::Prop(Entity::PLACEHOLDER, prop_kind)).into(),
        });
        for (id, prop) in &props {
            if prop.kind == prop_kind {
                commands.spawn((
                    Name::new("Household sound"),
                    GameAudio,
                    Ambience(LoopKind::Prop(id, prop_kind)),
                    Transform::from_translation(prop.audio_position()),
                    AudioPlayer::new(sample.clone()),
                    PlaybackSettings::LOOP
                        .with_volume(Volume::Linear(0.))
                        .with_spatial(true)
                        .with_spatial_scale(SpatialScale::new(0.15)),
                ));
            }
        }
    }
    // Bright and low-pass versions are shared by a fixed set of spatial weather voices.
    for muffled in [false, true] {
        let rain = sources.add(AudioSource {
            bytes: ambient_wav(LoopKind::Rain(0, muffled)).into(),
        });
        for anchor in 0..2 {
            spawn_weather_loop(&mut commands, rain.clone(), LoopKind::Rain(anchor, muffled));
        }
        for kind in [LoopKind::WeatherWind(muffled), LoopKind::Tornado(muffled)] {
            let sample = sources.add(AudioSource {
                bytes: ambient_wav(kind).into(),
            });
            spawn_weather_loop(&mut commands, sample, kind);
        }
    }
}

fn spawn_weather_loop(commands: &mut Commands, source: Handle<AudioSource>, kind: LoopKind) {
    commands.spawn((
        Name::new("Weather sound layer"),
        GameAudio,
        Ambience(kind),
        Transform::IDENTITY,
        AudioPlayer::new(source),
        PlaybackSettings::LOOP
            .with_volume(Volume::Linear(0.))
            .with_spatial(true)
            .with_spatial_scale(SpatialScale::new(0.015)),
    ));
}
fn spawn_loop(
    commands: &mut Commands,
    sources: &mut Assets<AudioSource>,
    kind: LoopKind,
    bytes: Vec<u8>,
) {
    let source = sources.add(AudioSource {
        bytes: bytes.into(),
    });
    commands.spawn((
        Name::new("Environmental sound layer"),
        GameAudio,
        Ambience(kind),
        AudioPlayer::new(source),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.)),
    ));
}
#[derive(SystemParam)]
struct CueWorld<'w> {
    options: Res<'w, LaunchOptions>,
    session: Res<'w, Session>,
    time: Res<'w, Time>,
    collision: Res<'w, CollisionWorld>,
    plan: Option<Res<'w, HousePlan>>,
    roofs: Option<Res<'w, WeatherShelter>>,
}

fn expire_voices(
    mut commands: Commands,
    state: CueWorld,
    mut voices: Query<(Entity, &mut CueVoice)>,
) {
    for (entity, mut voice) in &mut voices {
        if voice.attempt != state.session.attempts
            || state.options.quiet
            || (state.session.outcome != Outcome::Exploring && voice.priority < 4)
        {
            commands.entity(entity).despawn();
        } else if !state.session.paused && !state.session.in_scene {
            voice.remaining -= bounded_audio_dt(state.time.delta_secs());
            if voice.remaining <= 0. {
                commands.entity(entity).despawn();
            }
        }
    }
}

fn cue_request(
    cue: SoundCue,
    player: Option<&Player>,
    state: &CueWorld,
    steps: &mut StepSequence,
) -> Option<CueRequest> {
    let effect = |effect: Effect,
                  gain: f32,
                  source: Option<Vec3>,
                  range: f32,
                  priority: u8,
                  category: AudioCategory| CueRequest {
        sample: Sample::Effect(effect),
        voice: CueVoice {
            remaining: effect.seconds() + 0.12,
            gain,
            source,
            range,
            priority,
            category,
            attempt: state.session.attempts,
        },
        speed: 1.,
    };
    let at = |effect_kind, gain, pos: Vec3, range, priority| {
        effect(
            effect_kind,
            gain,
            Some(pos),
            range,
            priority,
            AudioCategory::Effects,
        )
    };
    let local = |effect_kind, gain, priority| {
        effect(
            effect_kind,
            gain,
            None,
            0.,
            priority,
            AudioCategory::Effects,
        )
    };
    let plan = state.plan.as_deref();
    let request = match cue {
        SoundCue::Step | SoundCue::NeighborStep(_) => {
            let neighbor = matches!(cue, SoundCue::NeighborStep(_));
            let feet = if let SoundCue::NeighborStep(pos) = cue {
                pos
            } else {
                player?.pos
            };
            let surface = surface_at(plan, feet);
            let (variant, pitch) = steps.next(surface, neighbor);
            let gain = if neighbor {
                0.42
            } else {
                let player = player?;
                if player.crouching {
                    0.12
                } else {
                    0.22 * (player.vel.xz().length() / 4.5).clamp(0.7, 1.4)
                }
            };
            CueRequest {
                sample: Sample::Step(surface, variant),
                voice: CueVoice {
                    remaining: 0.38,
                    gain,
                    source: Some(feet + Vec3::Y * 0.12),
                    range: 17.,
                    priority: 0,
                    category: AudioCategory::Effects,
                    attempt: state.session.attempts,
                },
                speed: pitch,
            }
        }
        SoundCue::Door => local(Effect::Door, 0.45, 1),
        SoundCue::Pickup => local(Effect::Pickup, 0.4, 2),
        SoundCue::Throw => local(Effect::Throw, 0.4, 1),
        SoundCue::Impact(pos) => at(Effect::Impact, 0.45, pos + Vec3::Y * 0.1, 22., 1),
        SoundCue::Alert => local(Effect::Alert, 0.4, 3),
        SoundCue::Caught => local(Effect::Caught, 0.45, 4),
        SoundCue::Win => local(Effect::Win, 0.4, 4),
        SoundCue::Toggle => local(Effect::Toggle, 0.3, 1),
        SoundCue::Ring => local(Effect::Ring, 0.22, 2),
        SoundCue::Read => local(Effect::Read, 0.22, 2),
        SoundCue::Glass(pos) => at(Effect::Glass, 0.75, pos, 34., 3),
        SoundCue::Jump(pos) => at(Effect::Jump, 0.28, pos + Vec3::Y * 0.25, 13., 1),
        SoundCue::Land(pos, strength) => {
            let amount = if strength <= 1. {
                audio_unit(strength)
            } else {
                audio_unit(strength / 12.)
            };
            at(
                Effect::Land,
                0.16 + amount * 0.52,
                pos + Vec3::Y * 0.12,
                22.,
                1,
            )
        }
        SoundCue::Place(pos) => at(Effect::Place, 0.25, pos + Vec3::Y * 0.05, 13., 1),
        SoundCue::Umbrella | SoundCue::Lighter(_) => {
            let player = player?;
            let (sample, gain, side) = match cue {
                SoundCue::Umbrella => (Effect::Umbrella, 0.32, -0.3),
                SoundCue::Lighter(true) => (Effect::LighterOn, 0.32, 0.3),
                _ => (Effect::LighterOff, 0.22, 0.3),
            };
            let right = Vec3::new(player.yaw.cos(), 0., -player.yaw.sin());
            at(
                sample,
                gain,
                player.eye() + player.forward() * 0.4 + right * side,
                10.,
                1,
            )
        }
        SoundCue::Thunder(pos, strength) => {
            let player = player?;
            let shelter = shelter_with_roofs(
                plan,
                player.pos,
                &state.collision.solids,
                state.roofs.as_deref(),
            );
            let muffled = matches!(shelter, Shelter::Inside | Shelter::Underground)
                || player.eye().distance(pos) > 100.;
            let shelter_gain = match shelter {
                Shelter::Underground => 0.08,
                Shelter::Inside => 0.48,
                Shelter::Covered => 0.72,
                Shelter::Open => 1.,
            };
            effect(
                if muffled {
                    Effect::ThunderMuffled
                } else {
                    Effect::Thunder
                },
                0.8 * audio_unit(strength) * shelter_gain,
                Some(pos),
                550.,
                2,
                AudioCategory::Weather,
            )
        }
    };
    if request.voice.source.is_some_and(|pos| !pos.is_finite()) {
        None
    } else {
        Some(request)
    }
}

fn category_volume(category: AudioCategory, options: &LaunchOptions) -> f32 {
    if options.quiet {
        return 0.;
    }
    audio_unit(match category {
        AudioCategory::Effects => options.effects_volume,
        AudioCategory::Weather => options.ambience_volume,
    })
}

fn voice_gain(
    voice: &CueVoice,
    player: Option<&Player>,
    options: &LaunchOptions,
    solids: &[Aabb],
) -> f32 {
    let distance = voice.source.map_or(1., |source| {
        player.map_or(0., |player| {
            distance_gain(player.eye(), source, voice.range, solids)
        })
    });
    voice.gain * distance * category_volume(voice.category, options)
}

fn play_cues(
    mut commands: Commands,
    mut messages: MessageReader<SoundCue>,
    sounds: Option<Res<Sounds>>,
    state: CueWorld,
    players: Query<&Player>,
    voices: Query<(Entity, &CueVoice)>,
    mut steps: Local<StepSequence>,
) {
    let Some(sounds) = sounds else {
        messages.clear();
        return;
    };
    if state.options.quiet || state.session.paused || state.session.in_scene {
        messages.clear();
        return;
    }
    let player = players.single().ok();
    let mut pending: [Option<CueRequest>; MAX_NEW_VOICES] = [None; MAX_NEW_VOICES];
    for cue in messages.read() {
        if state.session.outcome != Outcome::Exploring
            && !matches!(cue, SoundCue::Caught | SoundCue::Win)
        {
            continue;
        }
        let Some(request) = cue_request(*cue, player, &state, &mut steps) else {
            continue;
        };
        if voice_gain(
            &request.voice,
            player,
            &state.options,
            &state.collision.solids,
        ) < 0.001
        {
            continue;
        }
        if let Some(slot) = pending.iter_mut().find(|slot| slot.is_none()) {
            *slot = Some(request);
        } else if let Some(slot) = pending
            .iter_mut()
            .min_by_key(|slot| slot.unwrap().voice.priority)
            && slot.unwrap().voice.priority < request.voice.priority
        {
            *slot = Some(request);
        }
    }
    pending.sort_by_key(|slot| {
        std::cmp::Reverse(slot.map_or(0, |request| request.voice.priority + 1))
    });
    let mut existing = [None; MAX_VOICES];
    let mut count = 0;
    for (entity, voice) in &voices {
        if count < MAX_VOICES {
            existing[count] = Some((entity, voice.priority));
        }
        count += 1;
    }
    for request in pending.into_iter().flatten() {
        if count >= MAX_VOICES {
            let victim = existing
                .iter_mut()
                .filter(|slot| slot.is_some_and(|(_, priority)| priority < request.voice.priority))
                .min_by_key(|slot| slot.unwrap().1);
            let Some(slot) = victim else { continue };
            commands.entity(slot.take().unwrap().0).despawn();
        } else {
            count += 1;
        }
        let handle = match request.sample {
            Sample::Effect(effect) => &sounds.effects[effect as usize],
            Sample::Step(surface, variant) => &sounds.steps[surface as usize][variant],
        };
        let gain = voice_gain(
            &request.voice,
            player,
            &state.options,
            &state.collision.solids,
        );
        let mut entity = commands.spawn((
            GameAudio,
            request.voice,
            AudioPlayer::new(handle.clone()),
            PlaybackSettings::DESPAWN
                .with_volume(Volume::Linear(gain))
                .with_speed(request.speed)
                .with_spatial(request.voice.source.is_some())
                .with_spatial_scale(SpatialScale::new(0.015)),
        ));
        if let Some(position) = request.voice.source {
            entity.insert(Transform::from_translation(position));
        }
    }
}
#[derive(SystemParam)]
struct MixState<'w> {
    options: Res<'w, LaunchOptions>,
    session: Res<'w, Session>,
    clock: Res<'w, WorldClock>,
    progress: Res<'w, PuzzleProgress>,
    basement: Res<'w, crate::basement::BasementProgress>,
    collision: Res<'w, CollisionWorld>,
    time: Res<'w, Time>,
    plan: Option<Res<'w, HousePlan>>,
    roofs: Option<Res<'w, WeatherShelter>>,
    weather: Option<Res<'w, WeatherState>>,
    equipment: Option<Res<'w, crate::equipment::EquipmentState>>,
}

#[derive(Clone, Copy)]
struct WeatherLevels {
    rain: f32,
    wind: f32,
    tornado: f32,
    bright: f32,
    muffled: f32,
}

type DryAudioData<'a> = (
    &'a mut AudioSink,
    Option<&'a Ambience>,
    Option<&'a CueVoice>,
);
type SpatialAudioData<'a> = (
    &'a mut SpatialAudioSink,
    Option<&'a Ambience>,
    Option<&'a CueVoice>,
    Option<&'a mut Transform>,
);
fn weather_levels(
    rain: f32,
    wind: f32,
    tornado: f32,
    shelter: Shelter,
    canopy: bool,
) -> WeatherLevels {
    let (bright, muffled) = match shelter {
        Shelter::Open if canopy => (0.18, 0.38),
        Shelter::Open => (1., 0.),
        Shelter::Covered => (0.16, 0.4),
        Shelter::Inside => (0., 0.19),
        Shelter::Underground => (0., 0.018),
    };
    WeatherLevels {
        rain: audio_unit(rain),
        wind: audio_unit(wind),
        tornado: audio_unit(tornado),
        bright,
        muffled,
    }
}
fn weather_gain(kind: LoopKind, levels: WeatherLevels) -> f32 {
    let (amount, muffled) = match kind {
        LoopKind::Rain(_, muffled) => (levels.rain * 0.25, muffled),
        LoopKind::WeatherWind(muffled) => (levels.wind.powi(2) * 0.34, muffled),
        LoopKind::Tornado(muffled) => (levels.tornado * 0.7, muffled),
        _ => return 0.,
    };
    amount
        * if muffled {
            levels.muffled
        } else {
            levels.bright
        }
}
fn weather_source(
    kind: LoopKind,
    feet: Vec3,
    plan: Option<&HousePlan>,
    weather: Option<&WeatherState>,
) -> Vec3 {
    if matches!(kind, LoopKind::Tornado(_)) {
        return TORNADO_CENTER + Vec3::Y * 5.;
    }
    let side = if matches!(kind, LoopKind::Rain(1, _)) {
        1.
    } else {
        -1.
    };
    let eye = feet + Vec3::Y * 1.65;
    let upwind = weather.map_or(Vec3::new(-0.88, 0., -0.46), |weather| {
        let gust = weather.gust_at(feet) * Vec3::new(1., 0., 1.);
        if gust.length_squared() > 0.001 {
            -gust.normalize()
        } else {
            Vec3::new(-0.88, 0., -0.46)
        }
    });
    if let Some(plan) = plan {
        let name = plan.room_at(feet + Vec3::Y * 0.8);
        if let Some(room) = plan.rooms.iter().rev().find(|room| room.name == name) {
            let side = if matches!(kind, LoopKind::WeatherWind(_)) {
                upwind.x
            } else {
                side
            };
            let x = if side < 0. {
                room.bounds.min.x - 0.8
            } else {
                room.bounds.max.x + 0.8
            };
            return Vec3::new(
                x,
                eye.y + 1.5,
                eye.z.clamp(room.bounds.min.z, room.bounds.max.z),
            );
        }
    }
    if matches!(kind, LoopKind::WeatherWind(_)) {
        eye + upwind * 5. + Vec3::Y * 2.
    } else {
        eye + Vec3::new(side * 5., 2.5, -3.)
    }
}

fn mix_audio(
    state: MixState,
    players: Query<&Player>,
    props: Query<&InteractiveProp>,
    trains: Query<&Transform, (With<Train>, Without<GameAudio>)>,
    mut sinks: Query<DryAudioData, With<GameAudio>>,
    mut spatial_sinks: Query<SpatialAudioData, With<GameAudio>>,
) {
    let Ok(player) = players.single() else {
        return;
    };
    let eye = player.eye();
    let underground = player.pos.y < -1.5;
    let shelter = shelter_with_roofs(
        state.plan.as_deref(),
        player.pos,
        &state.collision.solids,
        state.roofs.as_deref(),
    );
    let indoors = matches!(
        shelter,
        Shelter::Inside | Shelter::Covered | Shelter::Underground
    );
    let (rain, wind, tornado) = state.weather.as_deref().map_or((0., 0.25, 0.), |weather| {
        (weather.rain, weather.wind, weather.tornado)
    });
    let levels = weather_levels(
        rain,
        wind,
        tornado,
        shelter,
        state
            .equipment
            .as_deref()
            .is_some_and(|equipment| equipment.umbrella_open),
    );
    let daylight =
        (((state.clock.hour - 6.) / 24. * std::f32::consts::TAU).sin() * 3.).clamp(0., 1.);
    let dt = bounded_audio_dt(state.time.delta_secs());
    let frozen = state.session.paused || state.session.in_scene;
    for (mut sink, ambient, voice) in &mut sinks {
        if frozen || (ambient.is_some() && state.session.outcome != Outcome::Exploring) {
            sink.pause();
            continue;
        }
        sink.play();
        if let Some(voice) = voice {
            mix_sink(
                &mut *sink,
                voice_gain(voice, Some(player), &state.options, &state.collision.solids),
                dt,
            );
            continue;
        }
        let Some(ambient) = ambient else {
            continue;
        };
        let near = |pos: Vec3, range| distance_gain(eye, pos, range, &state.collision.solids);
        let gain = if state.session.outcome != Outcome::Exploring {
            0.
        } else {
            match ambient.0 {
                LoopKind::Wind => {
                    if underground {
                        0.
                    } else if indoors {
                        0.06
                    } else {
                        0.08 + levels.wind * 0.14
                    }
                }
                LoopKind::Night => {
                    (1. - daylight)
                        * (1. - levels.rain * 0.85)
                        * if underground {
                            0.
                        } else if indoors {
                            0.025
                        } else {
                            0.15
                        }
                }
                LoopKind::Underground => {
                    if underground {
                        if state.basement.circuits[2] {
                            0.4
                        } else {
                            0.25
                        }
                    } else {
                        0.
                    }
                }
                LoopKind::House => {
                    if underground {
                        0.
                    } else if indoors {
                        0.12
                    } else {
                        0.015
                    }
                }
                LoopKind::Generator => {
                    if state.progress.power_off {
                        0.
                    } else {
                        near(GENERATOR + Vec3::Z, 18.) * 0.38
                    }
                }
                LoopKind::Windmill => {
                    if state.progress.windmill_stopped {
                        0.
                    } else {
                        near(WINDMILL_SWITCH + Vec3::Z, 23.) * 0.3
                    }
                }
                LoopKind::Train => {
                    if state.progress.train_running {
                        trains
                            .single()
                            .map_or(0., |t| near(t.translation + Vec3::Y, 25.) * 0.3)
                    } else {
                        0.
                    }
                }
                LoopKind::Prop(id, _) => props
                    .get(id)
                    .map_or(0., |p| prop_gain(p, eye, &state.collision.solids)),
                LoopKind::Rain(_, _) | LoopKind::WeatherWind(_) | LoopKind::Tornado(_) => {
                    weather_gain(ambient.0, levels)
                }
            }
        };
        let gain = gain * category_volume(AudioCategory::Weather, &state.options);
        mix_sink(&mut *sink, gain, dt);
    }
    for (mut sink, ambient, voice, transform) in &mut spatial_sinks {
        if frozen || (ambient.is_some() && state.session.outcome != Outcome::Exploring) {
            sink.pause();
            continue;
        }
        if let Some(voice) = voice {
            mix_sink(
                &mut *sink,
                voice_gain(voice, Some(player), &state.options, &state.collision.solids),
                dt,
            );
            sink.play();
            continue;
        }
        let Some(ambient) = ambient else { continue };
        let (gain, speed, silent) = if let LoopKind::Prop(id, kind) = ambient.0 {
            let prop = props.get(id).ok();
            // Pressure also lowers the pitch of the last trickle. The same envelope
            // drives visuals, audibility and AI hearing instead of the switch flag.
            let speed = if matches!(kind, PropKind::Sink | PropKind::Shower) {
                0.82 + prop.map_or(0., InteractiveProp::audio_level) * 0.18
            } else {
                1.
            };
            (
                prop.map_or(0., |prop| prop_gain(prop, eye, &state.collision.solids)),
                speed,
                prop.is_none_or(|prop| prop.audio_level() == 0.),
            )
        } else {
            let position = weather_source(
                ambient.0,
                player.pos,
                state.plan.as_deref(),
                state.weather.as_deref(),
            );
            if let Some(mut transform) = transform {
                transform.translation = position;
            }
            sink.set_emitter_position(position * 0.015);
            let mut gain = weather_gain(ambient.0, levels);
            if matches!(ambient.0, LoopKind::Tornado(_)) {
                gain *= distance_gain(eye, position, 360., &state.collision.solids);
            }
            (gain, 1., gain == 0.)
        };
        let gain = gain * category_volume(AudioCategory::Weather, &state.options);
        sink.set_speed(speed);
        mix_sink(&mut *sink, gain, dt);
        if silent && sink.volume().to_linear() < 0.0005 {
            sink.set_volume(Volume::Linear(0.));
            sink.pause();
        } else {
            sink.play();
        }
    }
}

pub(crate) fn audio_unit(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0., 1.)
    } else {
        0.
    }
}

pub(crate) fn bounded_audio_dt(dt: f32) -> f32 {
    if dt.is_finite() {
        dt.clamp(0., 0.05)
    } else {
        0.
    }
}

fn mix_sink(sink: &mut impl AudioSinkPlayback, gain: f32, dt: f32) {
    let volume = sink.volume().to_linear();
    let next = volume + (gain - volume) * (1. - (-10. * dt).exp());
    sink.set_volume(Volume::Linear(if next < 0.0001 && gain == 0. {
        0.
    } else {
        next
    }));
}

fn prop_gain(prop: &InteractiveProp, eye: Vec3, solids: &[crate::world::Aabb]) -> f32 {
    distance_gain(eye, prop.audio_position(), 17., solids) * prop.audio_level() * 0.4
}
fn distance_gain(eye: Vec3, source: Vec3, range: f32, solids: &[crate::world::Aabb]) -> f32 {
    let distance = eye.distance(source);
    if distance >= range {
        return 0.;
    }
    let gain = (1. - distance / range).clamp(0., 1.).powi(2);
    gain * if line_of_sight(eye, source, solids) {
        1.
    } else {
        0.3
    }
}
fn chime(seconds: f32, frequency: f32) -> Vec<u8> {
    let rate = 22050;
    let samples = (0..(seconds * rate as f32) as usize)
        .map(|i| {
            let t = i as f32 / rate as f32;
            ((t * frequency * std::f32::consts::TAU).sin() * (-t * 35.).exp() * 5000.) as i16
        })
        .collect::<Vec<_>>();
    create_wav(rate, &samples)
}
fn ring() -> Vec<u8> {
    let rate = 22050;
    let samples = (0..rate / 2)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let envelope = (t * 100.).min(1.) * ((0.5 - t) * 60.).min(1.);
            let tone =
                (t * 620. * std::f32::consts::TAU).sin() + (t * 830. * std::f32::consts::TAU).sin();
            (tone * envelope * 3500.) as i16
        })
        .collect::<Vec<_>>();
    create_wav(rate, &samples)
}
fn ambient_wav(kind: LoopKind) -> Vec<u8> {
    ambient_clip(kind, EFFECT_RATE, 8.)
}

fn ambient_clip(kind: LoopKind, rate: u32, seconds: f32) -> Vec<u8> {
    let mut rng = 87234;
    let mut filtered = 0.;
    let mut spray = 0.;
    let mut sheltered = 0.;
    let samples = (0..(rate as f32 * seconds) as usize)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let phase = t * std::f32::consts::TAU;
            filtered += (lcg_noise(&mut rng) - filtered) * 0.045;
            spray += (lcg_noise(&mut rng) - spray) * 0.38;
            let tone = match kind {
                LoopKind::Wind => filtered * (0.4 + 0.2 * (phase / 8.).sin()),
                LoopKind::Night => {
                    (phase * 2700.).sin()
                        * (phase * 18.).sin().max(0.).powi(8)
                        * (phase / 2.).sin().max(0.)
                        * 0.08
                }
                LoopKind::House => (phase * 55.).sin() * 0.035 + (phase * 82.5).sin() * 0.02,
                LoopKind::Underground => {
                    let drip = t.rem_euclid(1.6);
                    let echo =
                        (drip * 780. * std::f32::consts::TAU).sin() * (-drip * 19.).exp() * 0.15;
                    (phase * 41.25).sin() * 0.04 + filtered * 0.15 + echo
                }
                LoopKind::Generator => {
                    ((phase * 70.).sin() + (phase * 140.).sin() * 0.35)
                        * (0.1 + 0.02 * (phase * 8.).sin())
                }
                LoopKind::Windmill => {
                    filtered * (phase * 1.5).sin().max(0.) * 0.6 + (phase * 110.).sin() * 0.02
                }
                LoopKind::Train => {
                    filtered * 0.5 + (phase * 90.).sin() * (phase * 6.).sin().max(0.) * 0.1
                }
                LoopKind::Rain(_, _) => {
                    let drops = (phase * 37.).sin() * (phase * 53.).sin();
                    spray * 0.38 + lcg_noise(&mut rng) * 0.1 + drops * 0.014
                }
                LoopKind::WeatherWind(_) => {
                    let gust = 0.65 + (phase * 0.25).sin() * 0.22 + (phase * 0.625).sin() * 0.1;
                    (filtered * 0.8 + spray * 0.07 + (phase * 73.).sin() * 0.025) * gust
                }
                LoopKind::Tornado(_) => {
                    let churn = 0.75 + (phase * 6.).sin() * 0.15 + (phase * 0.375).sin() * 0.08;
                    ((phase * 33.).sin() * 0.11
                        + (phase * 49.).sin() * 0.045
                        + filtered * 0.8
                        + spray * 0.12)
                        * churn
                }
                LoopKind::Prop(_, PropKind::Telephone) => {
                    let gate = if t.rem_euclid(2.) < 0.6 { 1. } else { 0. };
                    ((phase * 620.).sin() + (phase * 830.).sin()) * 0.08 * gate
                }
                LoopKind::Prop(_, PropKind::Television) => {
                    lcg_noise(&mut rng) * 0.07 + (phase * 60.).sin() * 0.015
                }
                LoopKind::Prop(_, PropKind::Kettle) => {
                    filtered * 0.25 + (phase * 1800.).sin() * 0.025
                }
                LoopKind::Prop(_, PropKind::Shower) => {
                    let patter = (phase * 7.).sin() * (phase * 11.).sin();
                    spray * 0.32 + filtered * (0.5 + patter * 0.1)
                }
                LoopKind::Prop(_, PropKind::Sink) => {
                    let drip = t.rem_euclid(0.125);
                    let plink = (drip * 1350. * std::f32::consts::TAU).sin() * (-drip * 65.).exp();
                    filtered * 0.6 + spray * 0.12 + plink * 0.045
                }
                LoopKind::Prop(_, _) => filtered * 0.7 + lcg_noise(&mut rng) * 0.03,
            };
            sheltered += (tone - sheltered) * 0.024;
            let tone = if matches!(
                kind,
                LoopKind::Rain(_, true) | LoopKind::WeatherWind(true) | LoopKind::Tornado(true)
            ) {
                sheltered * 1.45
            } else {
                tone
            };
            // Short edge ramps suppress clicks when looping deterministic generated buffers.
            let envelope = (t * 50.).min(1.) * ((seconds - t) * 50.).min(1.);
            (tone * envelope * 32767.).clamp(-32767., 32767.) as i16
        })
        .collect::<Vec<_>>();
    create_wav(rate, &samples)
}

fn create_wav(sample_rate: u32, samples: &[i16]) -> Vec<u8> {
    pcm_wav(sample_rate, 1, samples)
}

pub(crate) fn pcm_wav(sample_rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    let data_len = (samples.len() * 2) as u32;
    let file_len = 36 + data_len;

    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&file_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    let byte_rate = sample_rate * u32::from(channels) * 2;
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

fn lcg_noise(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*state >> 16) as f32 / 32767.5) - 1.0
}

fn footstep_wav(surface: FootSurface, variant: usize) -> Vec<u8> {
    let seconds = match surface {
        FootSurface::Wood => 0.16,
        FootSurface::Grass => 0.2,
        FootSurface::Stone => 0.12,
    };
    let mut rng = 12345 + surface as u32 * 173 + variant as u32 * 7919;
    let mut low = 0.;
    synth_pcm(EFFECT_RATE, seconds, |t| {
        let noise = lcg_noise(&mut rng);
        low += (noise - low) * 0.24;
        let roll = (t - 0.025 - variant as f32 * 0.003).max(0.);
        let pitch = 1. + variant as f32 * 0.055;
        let phase = std::f32::consts::TAU * t * pitch;
        match surface {
            FootSurface::Wood => {
                (phase * 105.).sin() * (-t * 32.).exp() * 0.32
                    + (phase * 390.).sin() * (-t * 52.).exp() * 0.055
                    + low * (-roll * 45.).exp() * 0.22
            }
            FootSurface::Grass => {
                low * (-t * 18.).exp() * 0.62
                    + noise * (-roll * 28.).exp() * 0.085
                    + (phase * 72.).sin() * (-t * 45.).exp() * 0.12
            }
            FootSurface::Stone => {
                (phase * 83.).sin() * (-t * 48.).exp() * 0.34
                    + noise * (-t * 80.).exp() * 0.2
                    + (phase * 1270.).sin() * (-roll * 95.).exp() * 0.035
            }
        }
    })
}

fn synth_pcm(rate: u32, seconds: f32, mut sample: impl FnMut(f32) -> f32) -> Vec<u8> {
    let count = (rate as f32 * seconds) as usize;
    let samples: Vec<_> = (0..count)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let value = sample(t);
            let edge = (t / 0.002).min(1.) * ((seconds - t) / 0.04).clamp(0., 1.);
            if i == 0 || i + 1 == count {
                0
            } else {
                (value / (1. + value.abs()) * edge * 30000.) as i16
            }
        })
        .collect();
    create_wav(rate, &samples)
}

fn effect_wav(effect: Effect) -> Vec<u8> {
    match effect {
        Effect::Door => gen_door_wav(),
        Effect::Pickup => gen_key_wav(),
        Effect::Throw => gen_throw_wav(),
        Effect::Impact => gen_impact_wav(),
        Effect::Alert => gen_alert_wav(),
        Effect::Caught => gen_caught_wav(),
        Effect::Win => gen_win_wav(),
        Effect::Toggle => chime(0.1, 620.),
        Effect::Ring => ring(),
        Effect::Read => chime(0.2, 340.),
        _ => detail_wav(effect, EFFECT_RATE),
    }
}

fn detail_wav(effect: Effect, rate: u32) -> Vec<u8> {
    let mut rng = 0x3a71_09c5_u32.wrapping_add(effect as u32 * 7919);
    let mut low = 0.;
    let mut deep = 0.;
    let mut muffle = 0.;
    synth_pcm(rate, effect.seconds(), |t| {
        let noise = lcg_noise(&mut rng);
        low += (noise - low) * 0.1;
        deep += (noise - deep) * 0.008;
        let phase = std::f32::consts::TAU * t;
        let tone = match effect {
            Effect::Glass => {
                let mut shards = 0.;
                for i in 0..7 {
                    let age = t - i as f32 * 0.035;
                    if age >= 0. {
                        let frequency = 1370. + i as f32 * 631. + (i * i) as f32 * 23.;
                        shards += (age * frequency * std::f32::consts::TAU).sin()
                            * (-age * (8. + i as f32 * 2.)).exp()
                            * 0.052;
                    }
                }
                shards + noise * (-t * 55.).exp() * 0.4 + low * (-t * 9.).exp() * 0.1
            }
            Effect::Thunder | Effect::ThunderMuffled => {
                let crack = (-t * 35.).exp()
                    + (-(t - 0.17).max(0.) * 45.).exp() * f32::from(t >= 0.17) * 0.4;
                (noise * crack * 0.5
                    + low * (-t * 1.1).exp() * 0.52
                    + deep * (-t * 0.65).exp() * 1.7
                    + ((phase * 38.).sin() + (phase * 57.).sin() * 0.4) * (-t * 1.8).exp() * 0.14)
                    * (0.85 + (phase * 1.7).sin() * 0.15)
            }
            Effect::Jump => {
                low * (-t * 24.).exp() * 0.38
                    + (phase * (110. + t * 45.)).sin() * (-t * 30.).exp() * 0.12
            }
            Effect::Land => {
                (phase * 57.).sin() * (-t * 18.).exp() * 0.45
                    + low * (-t * 23.).exp() * 0.5
                    + noise * (-t * 95.).exp() * 0.14
            }
            Effect::Umbrella => {
                let snap = (-(t - 0.16).max(0.) * 55.).exp() * f32::from(t >= 0.16);
                low * (-t * 9.).exp() * 0.45
                    + noise * snap * 0.24
                    + (phase * 460.).sin() * (-t * 34.).exp() * 0.055
            }
            Effect::LighterOn => {
                let ratchet = t.rem_euclid(0.035);
                noise * (-ratchet * 420.).exp() * f32::from(t < 0.105) * 0.5
                    + low * (-t * 16.).exp() * 0.19
                    + (phase * 1730.).sin() * (-t * 100.).exp() * 0.09
            }
            Effect::LighterOff => {
                (phase * 1420.).sin() * (-t * 120.).exp() * 0.15 + low * (-t * 45.).exp() * 0.23
            }
            Effect::Place => {
                (phase * 96.).sin() * (-t * 42.).exp() * 0.28 + low * (-t * 55.).exp() * 0.17
            }
            _ => 0.,
        };
        muffle += (tone - muffle) * 0.021;
        if effect == Effect::ThunderMuffled {
            muffle * 1.5
        } else {
            tone
        }
    })
}

fn gen_door_wav() -> Vec<u8> {
    let rate = 22050u32;
    let count = (rate as f32 * 0.35) as usize;
    let mut samples = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / rate as f32;
        let env = if t < 0.05 {
            t / 0.05
        } else {
            (1.0 - (t - 0.05) / 0.3).max(0.0)
        };
        let wobble = (2.0 * std::f32::consts::PI * 8.0 * t).sin() * 15.0;
        let freq = 130.0 + t * 90.0 + wobble;
        let phase = 2.0 * std::f32::consts::PI * freq * t;
        let tone = phase.sin() * 0.6 + (phase * 2.0).sin() * 0.3;
        let val = tone * env * 0.5;
        samples.push((val.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    create_wav(rate, &samples)
}

fn gen_key_wav() -> Vec<u8> {
    let rate = 22050u32;
    let count = (rate as f32 * 0.35) as usize;
    let mut samples = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / rate as f32;
        let env1 = (-t * 12.0).exp();
        let env2 = if t > 0.08 {
            (-(t - 0.08) * 10.0).exp()
        } else {
            0.0
        };
        let tone1 = (2.0 * std::f32::consts::PI * 1318.5 * t).sin() * env1;
        let tone2 = (2.0 * std::f32::consts::PI * 1975.5 * t).sin() * env2;
        let val = (tone1 * 0.5 + tone2 * 0.5) * 0.6;
        samples.push((val.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    create_wav(rate, &samples)
}

fn gen_throw_wav() -> Vec<u8> {
    let rate = 22050u32;
    let count = (rate as f32 * 0.16) as usize;
    let mut samples = Vec::with_capacity(count);
    let mut rng = 54321u32;
    for i in 0..count {
        let t = i as f32 / rate as f32;
        let env = (-(t - 0.06).powi(2) / 0.003).exp();
        let freq = 280.0 - t * 800.0;
        let tone = (2.0 * std::f32::consts::PI * freq.max(50.0) * t).sin() * 0.4;
        let noise = lcg_noise(&mut rng) * 0.6;
        let val = (tone + noise) * env * 0.5;
        samples.push((val.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    create_wav(rate, &samples)
}

fn gen_impact_wav() -> Vec<u8> {
    let rate = 22050u32;
    let count = (rate as f32 * 0.22) as usize;
    let mut samples = Vec::with_capacity(count);
    let mut rng = 98765u32;
    for i in 0..count {
        let t = i as f32 / rate as f32;
        let env = (-t * 18.0).exp();
        let freq = 85.0 - t * 200.0;
        let tone = (2.0 * std::f32::consts::PI * freq.max(35.0) * t).sin();
        let click = if t < 0.015 {
            lcg_noise(&mut rng) * 0.5
        } else {
            0.0
        };
        let val = (tone * 0.7 + click) * env * 0.65;
        samples.push((val.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    create_wav(rate, &samples)
}

fn gen_alert_wav() -> Vec<u8> {
    let rate = 22050u32;
    let count = (rate as f32 * 0.5) as usize;
    let mut samples = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / rate as f32;
        let env = if t < 0.04 {
            t / 0.04
        } else {
            (1.0 - (t - 0.04) / 0.46).max(0.0)
        };
        let tone1 = (2.0 * std::f32::consts::PI * 220.0 * t).sin();
        let tone2 = (2.0 * std::f32::consts::PI * 311.1 * t).sin();
        let tone3 = (2.0 * std::f32::consts::PI * 622.2 * t).sin();
        let val = (tone1 * 0.4 + tone2 * 0.4 + tone3 * 0.2) * env * 0.55;
        samples.push((val.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    create_wav(rate, &samples)
}

fn gen_caught_wav() -> Vec<u8> {
    let rate = 22050u32;
    let count = (rate as f32 * 0.6) as usize;
    let mut samples = Vec::with_capacity(count);
    let mut rng = 13579u32;
    for i in 0..count {
        let t = i as f32 / rate as f32;
        let env = (-t * 6.0).exp();
        let freq = 70.0 - t * 40.0;
        let tone = (2.0 * std::f32::consts::PI * freq.max(30.0) * t).sin();
        let noise = if t < 0.12 {
            lcg_noise(&mut rng) * (1.0 - t / 0.12) * 0.6
        } else {
            0.0
        };
        let val = (tone * 0.65 + noise) * env * 0.7;
        samples.push((val.clamp(-1.0, 1.0) * 32767.0) as i16);
    }
    create_wav(rate, &samples)
}

fn gen_win_wav() -> Vec<u8> {
    drone(1.8, 98.0, 0.3)
}
fn drone(seconds: f32, base: f32, gain: f32) -> Vec<u8> {
    let rate = 22050;
    let samples = (0..(seconds * rate as f32) as usize)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let fade = (t * 2.).min(1.) * ((seconds - t) * 2.).min(1.);
            let pulse = 0.65 + 0.35 * (t * 0.7).sin();
            let tone = (t * base * std::f32::consts::TAU).sin() * 0.55
                + (t * base * 1.007 * std::f32::consts::TAU).sin() * 0.3
                + (t * base * 1.498 * std::f32::consts::TAU).sin() * 0.15;
            (tone * gain * fade * pulse * 32767.) as i16
        })
        .collect::<Vec<_>>();
    create_wav(rate, &samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_plan() -> HousePlan {
        HousePlan {
            pieces: vec![],
            colliders: vec![],
            sight_transmitting: vec![],
            rooms: vec![],
            navigation: vec![],
            patrol: vec![],
            underground_start: 0,
        }
    }
    fn cue_fixture() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1. / 60.),
            ))
            .init_resource::<LaunchOptions>()
            .init_resource::<Session>()
            .init_resource::<CollisionWorld>()
            .insert_resource(Sounds {
                effects: vec![Handle::default(); Effect::ALL.len()],
                steps: std::array::from_fn(|_| std::array::from_fn(|_| Handle::default())),
            })
            .add_message::<SoundCue>()
            .add_systems(Update, (expire_voices, play_cues).chain());
        app.world_mut().spawn(Player::new(Vec3::new(0., 0., 20.)));
        app.update();
        app
    }
    fn voice_count(app: &mut App) -> usize {
        app.world_mut()
            .query::<&CueVoice>()
            .iter(app.world())
            .count()
    }
    fn pcm_samples(wav: &[u8]) -> Vec<i16> {
        wav[44..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|sample| i16::from_le_bytes(*sample))
            .collect()
    }
    fn brightness(wav: &[u8]) -> f32 {
        let samples = pcm_samples(wav);
        samples
            .windows(2)
            .map(|pair| (f32::from(pair[1]) - f32::from(pair[0])).abs())
            .sum::<f32>()
            / samples.len() as f32
    }

    #[test]
    fn detailed_effects_are_distinct_finite_mono_pcm_with_quiet_edges() {
        let mut fingerprints = std::collections::HashSet::new();
        for effect in [
            Effect::Glass,
            Effect::Thunder,
            Effect::ThunderMuffled,
            Effect::Jump,
            Effect::Land,
            Effect::Umbrella,
            Effect::LighterOn,
            Effect::LighterOff,
            Effect::Place,
        ] {
            // Short, low-rate previews exercise the same synthesis and full envelope.
            let wav = detail_wav(effect, 6000);
            assert_eq!(&wav[..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert_eq!(u16::from_le_bytes(wav[22..24].try_into().unwrap()), 1);
            assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 6000);
            assert_eq!(wav.len(), 44 + (6000. * effect.seconds()) as usize * 2);
            assert_eq!(&wav[44..46], &[0, 0]);
            assert_eq!(&wav[wav.len() - 2..], &[0, 0]);
            let peak = pcm_samples(&wav)
                .into_iter()
                .map(i16::unsigned_abs)
                .max()
                .unwrap();
            assert!(peak > 200 && peak < 28000, "{effect:?}: {peak}");
            assert!(fingerprints.insert(wav.iter().fold(0_u64, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(u64::from(*byte))
            })));
        }
        assert!(
            brightness(&detail_wav(Effect::ThunderMuffled, 6000))
                < brightness(&detail_wav(Effect::Thunder, 6000)) * 0.35
        );
    }

    #[test]
    fn footsteps_use_the_support_surface_and_do_not_repeat_adjacent_variants() {
        let mut plan = empty_plan();
        for (x, paint, expected) in [
            (0., Paint::Wood, FootSurface::Wood),
            (4., Paint::Grass, FootSurface::Grass),
            (8., Paint::Concrete, FootSurface::Stone),
        ] {
            plan.block(
                "Walking surface",
                Vec3::new(x, -0.05, 0.),
                Vec3::new(2., 0.1, 2.),
                paint,
                true,
            );
            assert_eq!(surface_at(Some(&plan), Vec3::new(x, 0.002, 0.)), expected);
        }
        let mut sequence = StepSequence::default();
        let mut fingerprints = std::collections::HashSet::new();
        for surface in [FootSurface::Wood, FootSurface::Grass, FootSurface::Stone] {
            for variant in 0..STEP_VARIANTS {
                let wav = footstep_wav(surface, variant);
                assert!(
                    pcm_samples(&wav)
                        .into_iter()
                        .any(|sample| sample.unsigned_abs() > 500)
                );
                assert!(fingerprints.insert(wav.iter().fold(0_u64, |hash, byte| {
                    hash.wrapping_mul(31).wrapping_add(u64::from(*byte))
                })));
            }
            for neighbor in [false, true] {
                let mut previous = None;
                let mut used = std::collections::HashSet::new();
                for _ in 0..64 {
                    let (variant, pitch) = sequence.next(surface, neighbor);
                    assert_ne!(previous, Some(variant));
                    assert!((0.95..1.05).contains(&pitch));
                    previous = Some(variant);
                    used.insert(variant);
                }
                assert_eq!(used.len(), STEP_VARIANTS);
            }
        }
    }

    #[test]
    fn weather_layers_use_rooms_roofs_canopies_and_actual_funnel_position() {
        let plan = HousePlan::default();
        assert_eq!(
            shelter_at(Some(&plan), Vec3::new(28., 0., -7.), &plan.colliders),
            Shelter::Inside
        );
        assert_eq!(
            shelter_at(Some(&plan), Vec3::new(-22., 0., -2.), &plan.colliders),
            Shelter::Open
        );
        let roof = Aabb::from_center(Vec3::new(0., 3., 0.), Vec3::new(8., 0.2, 8.));
        assert_eq!(shelter_at(None, Vec3::ZERO, &[roof]), Shelter::Covered);
        assert_eq!(shelter_at(None, Vec3::Y * -3., &[]), Shelter::Underground);
        let roofs = WeatherShelter::from_plan(&plan);
        let porch = Vec3::new(0., 0., 10.3);
        assert_eq!(
            shelter_with_roofs(Some(&plan), porch, &plan.colliders, Some(&roofs)),
            Shelter::Covered,
            "the rendered sloping porch roof must muffle rain as well as stop it"
        );
        assert_eq!(
            shelter_with_roofs(None, Vec3::new(0., 6., 10.3), &[], Some(&roofs)),
            Shelter::Open,
            "the same roof must not cover a listener above it"
        );
        for (bright, muffled) in [
            (LoopKind::Rain(0, false), LoopKind::Rain(0, true)),
            (LoopKind::WeatherWind(false), LoopKind::WeatherWind(true)),
            (LoopKind::Tornado(false), LoopKind::Tornado(true)),
        ] {
            let total = |shelter, canopy| {
                let levels = weather_levels(1., 1., 1., shelter, canopy);
                weather_gain(bright, levels) + weather_gain(muffled, levels)
            };
            assert!(total(Shelter::Open, false) > total(Shelter::Covered, false));
            assert!(total(Shelter::Covered, false) > total(Shelter::Inside, false));
            assert!(total(Shelter::Inside, false) > total(Shelter::Underground, false));
            assert!(total(Shelter::Open, true) < total(Shelter::Open, false));
            assert_eq!(
                weather_gain(bright, weather_levels(0., 0., 0., Shelter::Open, false)),
                0.
            );
            let open = ambient_clip(bright, 6000, 0.5);
            let sheltered = ambient_clip(muffled, 6000, 0.5);
            assert!(brightness(&sheltered) < brightness(&open) * 0.4);
        }
        assert_eq!(
            weather_source(LoopKind::Tornado(false), Vec3::ZERO, None, None),
            TORNADO_CENTER + Vec3::Y * 5.
        );
        assert_eq!(
            weather_source(LoopKind::Tornado(false), Vec3::splat(50.), None, None),
            TORNADO_CENTER + Vec3::Y * 5.
        );
        let source = weather_source(
            LoopKind::Rain(0, false),
            Vec3::new(28., 0., -7.),
            Some(&plan),
            None,
        );
        assert!(
            source.x < 22.,
            "rain should originate outside the garage wall"
        );
    }

    #[test]
    fn effects_weather_and_score_volume_controls_are_independent_and_finite() {
        let mut options = LaunchOptions::default();
        let mut voice = CueVoice {
            remaining: 1.,
            gain: 0.5,
            source: None,
            range: 0.,
            priority: 1,
            category: AudioCategory::Effects,
            attempt: 1,
        };
        options.effects_volume = 0.;
        options.ambience_volume = 0.7;
        options.music_volume = 1.;
        assert_eq!(voice_gain(&voice, None, &options, &[]), 0.);
        voice.category = AudioCategory::Weather;
        assert_eq!(voice_gain(&voice, None, &options, &[]), 0.35);
        options.music_volume = 0.;
        assert_eq!(voice_gain(&voice, None, &options, &[]), 0.35);
        options.quiet = true;
        assert_eq!(voice_gain(&voice, None, &options, &[]), 0.);
        options.quiet = false;
        options.ambience_volume = f32::NAN;
        assert_eq!(voice_gain(&voice, None, &options, &[]), 0.);
        for value in [f32::NAN, f32::INFINITY, -1.] {
            assert_eq!(audio_unit(value), 0.);
        }
        assert_eq!(audio_unit(3.), 1.);
    }

    #[test]
    fn cue_bursts_are_bounded_prioritized_and_expire_without_an_audio_device() {
        let mut app = cue_fixture();
        for _ in 0..8 {
            for _ in 0..100 {
                app.world_mut()
                    .write_message(SoundCue::Thunder(Vec3::new(0., 4., 22.), 1.));
            }
            app.update();
            assert!(voice_count(&mut app) <= MAX_VOICES);
        }
        assert_eq!(voice_count(&mut app), MAX_VOICES);
        app.world_mut().write_message(SoundCue::Caught);
        app.update();
        assert!(
            app.world_mut()
                .query::<&CueVoice>()
                .iter(app.world())
                .any(|voice| voice.priority == 4)
        );
        assert_eq!(voice_count(&mut app), MAX_VOICES);
        for scene in [false, true] {
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                session.paused = !scene;
                session.in_scene = scene;
            }
            let before: Vec<_> = app
                .world_mut()
                .query::<(Entity, &CueVoice)>()
                .iter(app.world())
                .map(|(entity, voice)| (entity, voice.remaining))
                .collect();
            for _ in 0..12 {
                app.world_mut()
                    .write_message(SoundCue::Glass(Vec3::new(0., 1., 22.)));
                app.update();
            }
            assert_eq!(voice_count(&mut app), before.len());
            for (entity, remaining) in before {
                assert_eq!(
                    app.world().get::<CueVoice>(entity).unwrap().remaining,
                    remaining
                );
            }
        }
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.paused = false;
            session.in_scene = false;
        }
        for _ in 0..250 {
            app.update();
        }
        assert_eq!(voice_count(&mut app), 0);
        app.world_mut()
            .write_message(SoundCue::Jump(Vec3::new(0., 0., 20.)));
        app.update();
        assert_eq!(voice_count(&mut app), 1);
        app.world_mut().resource_mut::<Session>().attempts += 1;
        app.update();
        assert_eq!(voice_count(&mut app), 0);
        app.world_mut().resource_mut::<LaunchOptions>().quiet = true;
        app.world_mut().write_message(SoundCue::Umbrella);
        app.update();
        assert_eq!(voice_count(&mut app), 0);
    }

    #[test]
    fn quiet_startup_skips_synthesis_and_new_cues_have_spatial_emitters() {
        let mut quiet = App::new();
        quiet
            .add_plugins(MinimalPlugins)
            .insert_resource(LaunchOptions {
                quiet: true,
                ..default()
            })
            .init_resource::<Assets<AudioSource>>()
            .add_systems(Startup, setup_audio);
        quiet.update();
        assert_eq!(quiet.world().resource::<Assets<AudioSource>>().len(), 0);
        assert!(!quiet.world().contains_resource::<Sounds>());
        let mut app = cue_fixture();
        for cue in [
            SoundCue::Glass(Vec3::new(0., 1., 21.)),
            SoundCue::Jump(Vec3::new(0., 0., 20.)),
            SoundCue::Land(Vec3::new(0., 0., 20.), 8.),
            SoundCue::Umbrella,
            SoundCue::Lighter(true),
            SoundCue::Lighter(false),
            SoundCue::Place(Vec3::new(0., 1., 21.)),
        ] {
            app.world_mut().resource_mut::<Session>().attempts += 1;
            app.world_mut().write_message(cue);
            app.update();
            assert_eq!(voice_count(&mut app), 1, "cue {cue:?} did not play");
            let (voice, settings, transform) = app
                .world_mut()
                .query::<(&CueVoice, &PlaybackSettings, &Transform)>()
                .single(app.world())
                .unwrap();
            assert!(settings.spatial);
            assert_eq!(voice.source, Some(transform.translation));
            assert!(settings.volume.to_linear() > 0.);
        }
    }

    fn audio_fixture() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<AudioSource>>()
            .init_resource::<LaunchOptions>()
            .add_systems(
                Startup,
                (|mut commands: Commands| {
                    let art = crate::game::Art::test_fixture();
                    for id in [9, 12] {
                        crate::props::spawn_piece(
                            &mut commands,
                            &art,
                            &crate::world::Piece {
                                name: "Shower valve",
                                transform: Transform::from_xyz(id as f32, 2., 0.),
                                paint: crate::world::Paint::Metal,
                                shape: crate::world::Shape::Box,
                            },
                            id,
                        );
                    }
                    commands.spawn((GameCamera, Transform::IDENTITY));
                })
                .in_set(GameSet::Setup),
            )
            .add_systems(Startup, setup_audio.after(GameSet::Setup));
        app.update();
        app
    }

    #[test]
    fn household_audio_uses_spatial_emitters_and_shared_fixed_samples() {
        let mut app = audio_fixture();
        let listener_count = app
            .world_mut()
            .query::<&SpatialListener>()
            .iter(app.world())
            .count();
        assert_eq!(listener_count, 1);
        let emitters: Vec<_> = app
            .world_mut()
            .query::<(&Ambience, &PlaybackSettings, &AudioPlayer, &Transform)>()
            .iter(app.world())
            .filter_map(|(ambient, settings, player, transform)| {
                if let LoopKind::Prop(id, PropKind::Shower) = ambient.0 {
                    Some((id, *settings, player.0.clone(), *transform))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(emitters.len(), 2);
        assert_eq!(emitters[0].2, emitters[1].2);
        for (entity, settings, _, transform) in emitters {
            assert!(settings.spatial);
            assert_eq!(settings.volume.to_linear(), 0.);
            assert_eq!(
                transform.translation,
                app.world()
                    .get::<InteractiveProp>(entity)
                    .unwrap()
                    .audio_position()
            );
        }
        let count = app.world().entities().len();
        let sources = app.world().resource::<Assets<AudioSource>>().len();
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(app.world().entities().len(), count);
        assert_eq!(app.world().resource::<Assets<AudioSource>>().len(), sources);
    }

    #[test]
    fn water_gain_follows_pressure_tail_instead_of_the_active_flag() {
        let mut app = audio_fixture();
        crate::props::restore_props(
            app.world_mut(),
            &[crate::props::PropSnapshot {
                id: 9,
                active: true,
                dial: 0,
            }],
            1,
        )
        .unwrap();
        let shower = app
            .world_mut()
            .query::<(Entity, &InteractiveProp)>()
            .iter(app.world())
            .find(|(_, prop)| prop.id == 9)
            .unwrap()
            .0;
        let prop = app.world().get::<InteractiveProp>(shower).unwrap();
        let eye = prop.audio_position() + Vec3::Z;
        let flowing = prop_gain(prop, eye, &[]);
        assert!(flowing > 0.);
        app.world_mut()
            .get_mut::<InteractiveProp>(shower)
            .unwrap()
            .active = false;
        assert_eq!(
            prop_gain(
                app.world().get::<InteractiveProp>(shower).unwrap(),
                eye,
                &[]
            ),
            flowing
        );
        crate::props::restore_props(app.world_mut(), &[], 1).unwrap();
        assert_eq!(
            prop_gain(
                app.world().get::<InteractiveProp>(shower).unwrap(),
                eye,
                &[]
            ),
            0.
        );
        for dt in [f32::NAN, f32::INFINITY, -1.] {
            assert_eq!(bounded_audio_dt(dt), 0.);
        }
        assert_eq!(bounded_audio_dt(30.), 0.05);
    }

    #[test]
    fn generated_background_layers_are_valid_bounded_non_silent_pcm() {
        for kind in [
            LoopKind::Wind,
            LoopKind::Night,
            LoopKind::House,
            LoopKind::Underground,
            LoopKind::Generator,
            LoopKind::Windmill,
            LoopKind::Train,
            LoopKind::Prop(Entity::PLACEHOLDER, PropKind::Television),
            LoopKind::Prop(Entity::PLACEHOLDER, PropKind::Telephone),
            LoopKind::Prop(Entity::PLACEHOLDER, PropKind::Sink),
            LoopKind::Prop(Entity::PLACEHOLDER, PropKind::Shower),
            LoopKind::Prop(Entity::PLACEHOLDER, PropKind::Kettle),
        ] {
            let wav = ambient_wav(kind);
            assert_eq!(&wav[..4], b"RIFF");
            assert_eq!(&wav[8..12], b"WAVE");
            assert_eq!(wav.len(), 44 + 22050 * 8 * 2);
            let peak = wav[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|x| i16::from_le_bytes([x[0], x[1]]).unsigned_abs())
                .max()
                .unwrap();
            assert!(
                peak > 100 && peak < 30000,
                "silent or clipping loop: peak {peak}"
            );
            assert_eq!(&wav[44..46], &[0, 0]);
        }
    }
    #[test]
    fn source_distance_and_walls_reduce_sound_without_leaking_past_range() {
        let source = Vec3::new(0., 1., 0.);
        let near = Vec3::new(0., 1., 2.);
        let wall = crate::world::Aabb::from_center(Vec3::new(0., 1., 1.), Vec3::new(5., 4., 0.2));
        assert!(distance_gain(near, source, 10., &[wall]) < distance_gain(near, source, 10., &[]));
        assert!(
            distance_gain(near, source, 10., &[])
                > distance_gain(Vec3::new(0., 1., 8.), source, 10., &[])
        );
        assert_eq!(distance_gain(Vec3::X * 30., source, 10., &[]), 0.);
    }
}
