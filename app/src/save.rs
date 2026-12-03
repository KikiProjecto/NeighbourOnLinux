//! Versioned, local checkpoints and independent preferences. ECS IDs never go on disk.
use crate::{
    LaunchOptions,
    ai::Neighbor,
    atmosphere::WorldClock,
    basement::BasementProgress,
    equipment::{EquipmentSet, EquipmentState},
    game::{NewGameRequested, Outcome, Session, rebuild_static_collisions},
    glass::{GlassSnapshot, GlassState},
    items::{Inventory, ItemKind, Pickup, PuzzleProgress},
    motion::MotionHistory,
    player::Player,
    props::{PropKind, PropSnapshot, capture_props, restore_props, validate_props},
    secrets::SecretProgress,
    ui::AppScreen,
    weather::{WeatherSnapshot, WeatherState},
    world::{Aabb, CollisionWorld, HousePlan, NEIGHBOR_SPAWN, PLAYER_SPAWN},
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const VERSION: u32 = 1;
const MAX_FILE_BYTES: u64 = 128 * 1024;
const AUTOSAVE_SECONDS: f32 = 20.;
static WRITE_ID: AtomicU64 = AtomicU64::new(0);

#[derive(Resource, Default)]
pub struct SaveStatus {
    pub available: bool,
    pub message: String,
}

#[derive(Resource, Default)]
pub struct SaveRequests {
    pub save: bool,
    pub load: bool,
}

pub struct SavePlugin;
impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        let players = app.world_mut().query::<&Player>();
        let pickups = app.world_mut().query::<&Pickup>();
        let options = app.world().resource::<LaunchOptions>();
        let directory = options
            .interactive()
            .then(|| data_directory(options))
            .flatten();
        let status = match &directory {
            Some(dir) => match read_save(dir, app.world().resource::<HousePlan>()) {
                Ok(Some(_)) => SaveStatus {
                    available: true,
                    message: "A saved journey is ready.".into(),
                },
                Ok(None) => SaveStatus {
                    available: false,
                    message: "No saved game yet.".into(),
                },
                Err(error) => SaveStatus {
                    available: false,
                    message: error,
                },
            },
            None => SaveStatus::default(),
        };
        let runtime = SaveRuntime {
            players,
            pickups,
            directory,
            preferences: Preferences::capture(options),
            fingerprint: None,
            checkpoint: Checkpoint::spawn(),
            attempt: 0,
            elapsed: 0.,
            retry_in: 0.,
            preferences_retry_in: 0.,
            started: false,
        };
        app.insert_resource(status)
            .insert_resource(runtime)
            .init_resource::<SaveRequests>()
            // Equipment also reconciles Update restarts and pickups in PostUpdate.
            .add_systems(PostUpdate, persist.after(EquipmentSet::Presentation));
    }
}

#[derive(Resource)]
struct SaveRuntime {
    players: QueryState<&'static Player>,
    pickups: QueryState<&'static Pickup>,
    directory: Option<PathBuf>,
    preferences: Preferences,
    fingerprint: Option<RunProgress>,
    checkpoint: Checkpoint,
    attempt: u32,
    elapsed: f32,
    retry_in: f32,
    preferences_retry_in: f32,
    started: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Preferences {
    version: u32,
    music: f32,
    ambience: f32,
    effects: f32,
    sensitivity: f32,
    invert_y: bool,
    reduced_motion: bool,
}
impl Preferences {
    fn capture(options: &LaunchOptions) -> Self {
        Self {
            version: VERSION,
            music: options.music_volume,
            ambience: options.ambience_volume,
            effects: options.effects_volume,
            sensitivity: options.mouse_sensitivity,
            invert_y: options.invert_y,
            reduced_motion: options.reduced_motion,
        }
    }
    fn validate(&self) -> Result<(), String> {
        if self.version != VERSION {
            return Err("The settings file uses an unsupported version.".into());
        }
        if [self.music, self.ambience, self.effects]
            .into_iter()
            .any(|value| !value.is_finite() || !(0.0..=1.).contains(&value))
            || !self.sensitivity.is_finite()
            || !(0.3..=2.).contains(&self.sensitivity)
        {
            return Err("The settings file contains invalid values.".into());
        }
        Ok(())
    }
    fn apply(&self, options: &mut LaunchOptions, arguments: &[String]) {
        let specified = |flag: &str| arguments.iter().any(|argument| argument == flag);
        if !specified("--music-volume") {
            options.music_volume = self.music;
        }
        if !specified("--ambience-volume") {
            options.ambience_volume = self.ambience;
        }
        if !specified("--effects-volume") {
            options.effects_volume = self.effects;
        }
        if !specified("--mouse-sensitivity") {
            options.mouse_sensitivity = self.sensitivity;
        }
        if !specified("--invert-y") {
            options.invert_y = self.invert_y;
        }
        if !specified("--reduced-motion") {
            options.reduced_motion = self.reduced_motion;
        }
    }
}

pub fn load_preferences(options: &mut LaunchOptions, arguments: &[String]) {
    if !options.interactive() {
        return;
    }
    let Some(directory) = data_directory(options) else {
        return;
    };
    let loaded = read_document::<Preferences>(&directory.join("preferences.json"));
    match loaded {
        Ok(Some(preferences)) => match preferences.validate() {
            Ok(()) => preferences.apply(options, arguments),
            Err(error) => eprintln!("{error} Using default settings."),
        },
        Ok(None) => {}
        Err(error) => eprintln!("Settings could not be loaded: {error}"),
    }
}

fn data_directory(options: &LaunchOptions) -> Option<PathBuf> {
    if let Some(path) = &options.data_dir {
        return Some(path.clone());
    }
    if let Some(path) = std::env::var_os("NEIGHBOUR_DATA_DIR").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(path));
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .filter(|p| !p.is_empty())
            .map(|path| PathBuf::from(path).join("NeighbourOnLinux"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
            .map(|path| path.join("NeighbourOnLinux"))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Gear {
    crowbar: bool,
    keycard: bool,
    umbrella: bool,
    #[serde(default)]
    lighter: bool,
    blue_key: bool,
    green_key: bool,
    red_key: bool,
}
impl Gear {
    fn capture(inventory: &Inventory) -> Self {
        Self {
            crowbar: inventory.crowbar,
            keycard: inventory.keycard,
            umbrella: inventory.umbrella,
            lighter: inventory.lighter,
            blue_key: inventory.blue_key,
            green_key: inventory.green_key,
            red_key: inventory.red_key,
        }
    }
    fn inventory(&self) -> Inventory {
        Inventory {
            crowbar: self.crowbar,
            keycard: self.keycard,
            umbrella: self.umbrella,
            lighter: self.lighter,
            blue_key: self.blue_key,
            green_key: self.green_key,
            red_key: self.red_key,
            carrying: None,
        }
    }
    fn owns(&self, kind: ItemKind) -> bool {
        match kind {
            ItemKind::Crowbar => self.crowbar,
            ItemKind::Umbrella => self.umbrella,
            ItemKind::Lighter => self.lighter,
            ItemKind::BlueKey => self.blue_key,
            ItemKind::GreenKey => self.green_key,
            ItemKind::RedKey => self.red_key,
            ItemKind::Box | ItemKind::Bottle | ItemKind::Ball | ItemKind::WateringCan => false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct HouseProgress {
    archive_open: bool,
    greenhouse_open: bool,
    tower_open: bool,
    windmill_stopped: bool,
    power_off: bool,
    train_running: bool,
    boards_removed: bool,
    basement_open: bool,
}
impl HouseProgress {
    fn capture(progress: &PuzzleProgress) -> Self {
        Self {
            archive_open: progress.archive_open,
            greenhouse_open: progress.greenhouse_open,
            tower_open: progress.tower_open,
            windmill_stopped: progress.windmill_stopped,
            power_off: progress.power_off,
            train_running: progress.train_running,
            boards_removed: progress.boards_removed,
            basement_open: progress.basement_open,
        }
    }
    fn progress(&self) -> PuzzleProgress {
        PuzzleProgress {
            archive_open: self.archive_open,
            greenhouse_open: self.greenhouse_open,
            tower_open: self.tower_open,
            windmill_stopped: self.windmill_stopped,
            power_off: self.power_off,
            train_running: self.train_running,
            boards_removed: self.boards_removed,
            basement_open: self.basement_open,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct UndergroundProgress {
    circuits: [bool; 3],
    service_key: bool,
    map_known: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct SecretState {
    dials: [u8; 3],
    discovered: bool,
    opened: bool,
    collected: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct RunProgress {
    gear: Gear,
    house: HouseProgress,
    underground: UndergroundProgress,
    secret: SecretState,
}
impl RunProgress {
    fn capture(world: &World) -> Self {
        let underground = world.resource::<BasementProgress>();
        let secret = world.resource::<SecretProgress>();
        Self {
            gear: Gear::capture(world.resource::<Inventory>()),
            house: HouseProgress::capture(world.resource::<PuzzleProgress>()),
            underground: UndergroundProgress {
                circuits: underground.circuits,
                service_key: underground.service_key,
                map_known: underground.map_known,
            },
            secret: SecretState {
                dials: secret.dials,
                discovered: secret.discovered,
                opened: secret.opened,
                collected: secret.collected,
            },
        }
    }
    fn validate(&self) -> Result<(), String> {
        let gear = &self.gear;
        let house = &self.house;
        let underground = &self.underground;
        let secret = &self.secret;
        let inconsistent = (house.archive_open && !gear.blue_key)
            || (house.greenhouse_open && !gear.green_key)
            || (house.tower_open && !gear.red_key)
            || (house.power_off && !house.windmill_stopped)
            || (gear.keycard && !house.power_off)
            || (house.boards_removed && !gear.crowbar)
            || (house.basement_open && !(house.boards_removed && gear.keycard))
            || (underground.service_key && !underground.circuits.iter().all(|on| *on))
            || (!house.basement_open
                && (underground.circuits.iter().any(|on| *on)
                    || underground.map_known
                    || secret.discovered
                    || secret.opened
                    || secret.collected))
            || secret.dials.iter().any(|dial| *dial > 2)
            || (secret.collected && !secret.opened);
        if inconsistent {
            Err("The saved game contains inconsistent puzzle progress.".into())
        } else {
            Ok(())
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    position: [f32; 3],
    yaw: f32,
    pitch: f32,
    crouching: bool,
}
impl Checkpoint {
    fn spawn() -> Self {
        Self {
            position: PLAYER_SPAWN.to_array(),
            yaw: 0.,
            pitch: 0.25,
            crouching: false,
        }
    }
    fn capture(player: &Player) -> Self {
        Self {
            position: player.pos.to_array(),
            yaw: player.yaw.rem_euclid(std::f32::consts::TAU),
            pitch: player.pitch,
            crouching: player.crouching,
        }
    }
    fn player(&self) -> Player {
        let mut player = Player::new(Vec3::from_array(self.position));
        player.yaw = self.yaw;
        player.pitch = self.pitch;
        player.crouching = self.crouching;
        player.on_ground = true;
        player
    }
    fn validate(&self, progress: &RunProgress, solids: &[Aabb]) -> Result<(), String> {
        let position = Vec3::from_array(self.position);
        if !position.is_finite()
            || !self.yaw.is_finite()
            || !self.pitch.is_finite()
            || self.pitch.abs() > 1.49
            || self.yaw.abs() > 10_000.
            || position.x.abs() > 155.
            || position.z.abs() > 155.
            || !(-4.21..=28.).contains(&position.y)
            || (position.y < -0.5 && !progress.house.basement_open)
        {
            return Err("The saved checkpoint is outside the playable world.".into());
        }
        if position.distance_squared(NEIGHBOR_SPAWN) < 3.5_f32.powi(2) {
            return Err("The saved checkpoint is too close to the Neighbor's return point.".into());
        }
        let player = self.player();
        let support = Aabb {
            min: position + Vec3::new(-0.28, -0.08, -0.28),
            max: position + Vec3::new(0.28, 0.002, 0.28),
        };
        if solids.iter().any(|solid| player.aabb().overlaps(solid))
            || !solids.iter().any(|solid| support.overlaps(solid))
        {
            return Err("The saved checkpoint is blocked or has no safe footing.".into());
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct SaveDocument {
    version: u32,
    progress: RunProgress,
    checkpoint: Checkpoint,
    hour: f32,
    day: u32,
    day_length: f32,
    flashlight: bool,
    #[serde(default)]
    equipment: EquipmentFlags,
    #[serde(default)]
    props: Vec<PropSnapshot>,
    #[serde(default)]
    glass: GlassSnapshot,
    #[serde(default)]
    weather: WeatherSnapshot,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default, deny_unknown_fields)]
struct EquipmentFlags {
    umbrella_open: bool,
    lighter_on: bool,
}

impl SaveDocument {
    fn capture(world: &mut World, checkpoint: Checkpoint) -> Self {
        let props = capture_props(world);
        let equipment =
            world
                .get_resource::<EquipmentState>()
                .map_or_else(EquipmentFlags::default, |state| EquipmentFlags {
                    umbrella_open: state.umbrella_open,
                    lighter_on: state.lighter_on,
                });
        let glass = world
            .get_resource::<GlassState>()
            .map_or_else(GlassSnapshot::default, GlassState::snapshot);
        let weather = world
            .get_resource::<WeatherState>()
            .map_or_else(WeatherSnapshot::default, WeatherState::snapshot);
        let clock = world.resource::<WorldClock>();
        Self {
            version: VERSION,
            progress: RunProgress::capture(world),
            checkpoint,
            hour: clock.hour,
            day: clock.day,
            day_length: clock.day_length,
            flashlight: world.resource::<Session>().flashlight,
            equipment,
            props,
            glass,
            weather,
        }
    }
    fn validate(&self, plan: &HousePlan) -> Result<(), String> {
        if self.version != VERSION {
            return Err("This saved game uses an unsupported version. Start a new game.".into());
        }
        if !self.hour.is_finite()
            || !(0.0..24.).contains(&self.hour)
            || self.day == 0
            || self.day > 1_000_000
            || !self.day_length.is_finite()
            || self.day_length < 24.
        {
            return Err("The saved game contains an invalid world clock.".into());
        }
        self.progress.validate()?;
        self.weather.validate()?;
        self.glass.validate(plan)?;
        if (self.equipment.umbrella_open && !self.progress.gear.umbrella)
            || (self.equipment.lighter_on && !self.progress.gear.lighter)
        {
            return Err("The saved equipment is active without its owned tool.".into());
        }
        let mut ids = std::collections::HashSet::with_capacity(self.props.len());
        if self.props.len() > plan.pieces.len()
            || self.props.iter().any(|snapshot| {
                snapshot.dial > 2
                    || !ids.insert(snapshot.id)
                    || plan
                        .pieces
                        .get(snapshot.id)
                        .and_then(|piece| PropKind::from_piece(piece.name))
                        .is_none_or(|kind| snapshot.dial != 0 && kind != PropKind::Dial)
            })
        {
            return Err(
                "The saved household fixtures contain invalid or repeated controls.".into(),
            );
        }
        let mut collision = CollisionWorld::default();
        rebuild_static_collisions(plan, &self.progress.house.progress(), &mut collision);
        crate::glass::append_colliders(plan, &self.glass, &mut collision);
        self.checkpoint.validate(&self.progress, &collision.solids)
    }
}

fn read_document<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>, String> {
    let mut file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("The file could not be opened: {error}")),
    };
    let mut bytes = Vec::new();
    // Read at most the limit plus one; metadata alone cannot bound a growing file.
    (&mut file)
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("The file could not be read: {error}"))?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Err("The saved file is too large.".into());
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|_| "The saved file is incomplete or damaged.".into())
}

fn read_save(directory: &Path, plan: &HousePlan) -> Result<Option<SaveDocument>, String> {
    let document = read_document::<SaveDocument>(&directory.join("save.json"))?;
    if let Some(document) = &document {
        document.validate(plan)?;
    }
    Ok(document)
}

fn write_document<T: Serialize>(directory: &Path, name: &str, document: &T) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(document).map_err(|e| e.to_string())?;
    fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let serial = WRITE_ID.fetch_add(1, Ordering::Relaxed);
    let temporary = directory.join(format!(".{name}-{}-{serial}.tmp", std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, directory.join(name))?;
        Ok::<(), std::io::Error>(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result.map_err(|error| error.to_string())
}

fn persist(world: &mut World) {
    let mut runtime = world
        .remove_resource::<SaveRuntime>()
        .expect("save runtime installed");
    let requests = std::mem::take(&mut *world.resource_mut::<SaveRequests>());
    if let Some(directory) = runtime.directory.take() {
        persist_enabled(world, &mut runtime, &directory, requests);
        runtime.directory = Some(directory);
    }
    world.insert_resource(runtime);
}

fn persist_enabled(
    world: &mut World,
    runtime: &mut SaveRuntime,
    directory: &Path,
    requests: SaveRequests,
) {
    let dt = world
        .get_resource::<Time>()
        .map_or(0., |time| time.delta_secs().min(0.1));
    runtime.elapsed += dt;
    runtime.retry_in = (runtime.retry_in - dt).max(0.);
    runtime.preferences_retry_in = (runtime.preferences_retry_in - dt).max(0.);
    let preferences = Preferences::capture(world.resource::<LaunchOptions>());
    if preferences != runtime.preferences && runtime.preferences_retry_in <= 0. {
        match preferences
            .validate()
            .and_then(|()| write_document(directory, "preferences.json", &preferences))
        {
            Ok(()) => runtime.preferences = preferences,
            Err(error) => {
                runtime.preferences_retry_in = 10.;
                world.resource_mut::<SaveStatus>().message =
                    format!("Settings could not be saved: {error}");
            }
        }
    }
    if requests.load {
        match read_save(directory, world.resource::<HousePlan>()) {
            Ok(Some(document)) => match restore(world, &document) {
                Ok(()) => {
                    runtime.checkpoint = document.checkpoint;
                    runtime.fingerprint = Some(document.progress);
                    runtime.attempt = world.resource::<Session>().attempts;
                    runtime.started = true;
                    runtime.elapsed = 0.;
                    let mut status = world.resource_mut::<SaveStatus>();
                    status.available = true;
                    status.message = "Saved journey loaded.".into();
                }
                Err(error) => {
                    let mut status = world.resource_mut::<SaveStatus>();
                    status.available = false;
                    status.message = error;
                }
            },
            Ok(None) => {
                let mut status = world.resource_mut::<SaveStatus>();
                status.available = false;
                status.message = "No saved game yet.".into();
            }
            Err(error) => {
                let mut status = world.resource_mut::<SaveStatus>();
                status.available = false;
                status.message = error;
            }
        }
        return;
    }
    let session = world.resource::<Session>();
    if session.in_scene
        || session.outcome != Outcome::Exploring
        || world.resource::<NewGameRequested>().0
    {
        return;
    }
    if session.attempts != runtime.attempt {
        runtime.attempt = session.attempts;
        runtime.fingerprint = None;
        runtime.checkpoint = Checkpoint::spawn();
        runtime.elapsed = 0.;
    }
    let gameplay = *world.resource::<AppScreen>() == AppScreen::Gameplay;
    if gameplay {
        runtime.started = true;
    }
    if !runtime.started {
        return;
    }

    let progress = RunProgress::capture(world);
    let candidate = runtime
        .players
        .single(world)
        .ok()
        .map(|player| (player.on_ground, Checkpoint::capture(player)));
    if let Some((grounded, checkpoint)) = candidate {
        // Reuse the static portion of the existing collision snapshot. Boxes are
        // deliberately excluded, and ordinary frames allocate no collider copy.
        let collision = world.resource::<CollisionWorld>();
        let solids = &collision.solids[..collision.static_count];
        let body = checkpoint.player().aabb();
        let occupied_on_load = runtime.pickups.iter(world).any(|pickup| {
            pickup.kind.is_carryable() && pickup.bounds_at(pickup.home).overlaps(&body)
        });
        if grounded && !occupied_on_load && checkpoint.validate(&progress, solids).is_ok() {
            runtime.checkpoint = checkpoint;
        }
    }
    let quitting = world
        .get_resource::<Messages<AppExit>>()
        .is_some_and(|messages| !messages.is_empty());
    let automatic = gameplay
        && !world.resource::<Session>().paused
        && (runtime.fingerprint.as_ref() != Some(&progress) || runtime.elapsed >= AUTOSAVE_SECONDS);
    if !(requests.save || quitting || (automatic && runtime.retry_in <= 0.)) {
        return;
    }
    let document = SaveDocument::capture(world, runtime.checkpoint.clone());
    let result = document
        .validate(world.resource::<HousePlan>())
        .and_then(|()| write_document(directory, "save.json", &document));
    match result {
        Ok(()) => {
            runtime.fingerprint = Some(document.progress);
            runtime.elapsed = 0.;
            runtime.retry_in = 0.;
            let mut status = world.resource_mut::<SaveStatus>();
            status.available = true;
            status.message = "Journey saved.".into();
            if requests.save && gameplay {
                world.resource_mut::<Session>().tell("Journey saved.");
            }
        }
        Err(error) => {
            runtime.retry_in = 10.;
            world.resource_mut::<SaveStatus>().message =
                format!("The journey could not be saved: {error}");
            if requests.save {
                world
                    .resource_mut::<Session>()
                    .tell("The journey could not be saved.");
            }
        }
    }
}

fn restore(world: &mut World, document: &SaveDocument) -> Result<(), String> {
    // Complete validation before mutating any authoritative state.
    document.validate(world.resource::<HousePlan>())?;
    validate_props(world, &document.props)?;
    let body = document.checkpoint.player().aabb();
    let mut pickups = world.query::<&Pickup>();
    if pickups
        .iter(world)
        .any(|pickup| pickup.kind.is_carryable() && pickup.bounds_at(pickup.home).overlaps(&body))
    {
        return Err("The saved checkpoint would be blocked by a returning loose object.".into());
    }
    let mut players = world.query::<(Entity, &Player)>();
    let player_entity = players
        .single(world)
        .map_err(|_| "No unique player is ready to load.".to_string())?
        .0;
    let attempts = world.resource::<Session>().attempts.saturating_add(1);
    let mut glass = GlassState::from_plan(world.resource::<HousePlan>());
    glass.restore(&document.glass, attempts)?;
    // Fixture IDs and values were checked before any state changed. Bind the
    // new attempt here so the ordinary retry reset cannot discard this load.
    restore_props(world, &document.props, attempts)?;
    let mut equipment = EquipmentState::default();
    equipment.restore(
        document.equipment.umbrella_open,
        document.equipment.lighter_on,
        attempts,
    );
    world.insert_resource(equipment);
    world.insert_resource(glass);
    let mut weather = WeatherState::default();
    weather.restore(&document.weather, attempts);
    world.insert_resource(weather);
    world.insert_resource(document.progress.gear.inventory());
    world.insert_resource(document.progress.house.progress());
    let mut underground = BasementProgress::default();
    underground.circuits = document.progress.underground.circuits;
    underground.service_key = document.progress.underground.service_key;
    underground.map_known = document.progress.underground.map_known;
    underground.bind_attempt(attempts);
    world.insert_resource(underground);
    let secret = &document.progress.secret;
    let mut restored_secret = SecretProgress {
        dials: secret.dials,
        discovered: secret.discovered,
        opened: secret.opened,
        collected: secret.collected,
        ..default()
    };
    restored_secret.bind_attempt(attempts);
    world.insert_resource(restored_secret);
    world.insert_resource(Session {
        attempts,
        flashlight: document.flashlight,
        notice: String::new(),
        notice_for: 0.,
        ..default()
    });
    world
        .resource_mut::<Session>()
        .tell("Back at your last safe checkpoint.");
    {
        let mut clock = world.resource_mut::<WorldClock>();
        clock.hour = document.hour;
        clock.day = document.day;
        clock.day_length = document.day_length;
    }
    world.entity_mut(player_entity).insert((
        document.checkpoint.player(),
        MotionHistory::new(Vec3::from_array(document.checkpoint.position)),
    ));
    let mut neighbors = world.query::<(&mut Neighbor, Option<&mut MotionHistory>)>();
    for (mut neighbor, history) in neighbors.iter_mut(world) {
        neighbor.reset(None);
        if let Some(mut history) = history {
            *history = MotionHistory::new(neighbor.body.pos);
        }
    }
    let mut pickups = world.query::<(&mut Pickup, &mut Transform, &mut Visibility)>();
    for (mut pickup, mut transform, mut visibility) in pickups.iter_mut(world) {
        pickup.held = false;
        pickup.velocity = Vec3::ZERO;
        transform.translation = pickup.home;
        transform.rotation = Quat::IDENTITY;
        *visibility = if document.progress.gear.owns(pickup.kind) {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    let mut collision = CollisionWorld::default();
    rebuild_static_collisions(
        world.resource::<HousePlan>(),
        world.resource::<PuzzleProgress>(),
        &mut collision,
    );
    crate::glass::append_colliders(
        world.resource::<HousePlan>(),
        &document.glass,
        &mut collision,
    );
    world.insert_resource(collision);
    world.resource_mut::<NewGameRequested>().0 = false;
    if let Some(mut request) = world.get_resource_mut::<crate::game::RetryRequested>() {
        request.0 = false;
    }
    if let Some(mut requests) = world.get_resource_mut::<crate::scenes::SceneRequests>() {
        requests.suppress_intro = true;
    }
    world.insert_resource(AppScreen::Gameplay);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDirectory(PathBuf);
    impl TestDirectory {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "neighbour-save-test-{}-{}",
                std::process::id(),
                WRITE_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TestDirectory {
        fn drop(&mut self) {
            // Cleanup is restricted to this uniquely named test directory.
            if let (Ok(path), Ok(parent)) =
                (self.0.canonicalize(), std::env::temp_dir().canonicalize())
                && path.parent() == Some(parent.as_path())
                && path
                    .file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with("neighbour-save-test-"))
            {
                let _ = fs::remove_dir_all(path);
            }
        }
    }

    fn fixture_world() -> World {
        let mut world = World::new();
        populate(&mut world);
        world
    }

    fn populate(world: &mut World) {
        world.insert_resource(HousePlan::default());
        world.insert_resource(LaunchOptions::default());
        world.insert_resource(Inventory::default());
        world.insert_resource(PuzzleProgress::default());
        world.insert_resource(BasementProgress::default());
        world.insert_resource(SecretProgress::default());
        world.insert_resource(WorldClock::default());
        world.insert_resource(Session::default());
        world.insert_resource(NewGameRequested::default());
        world.insert_resource(AppScreen::Home);
        let mut collision = CollisionWorld::default();
        rebuild_static_collisions(
            world.resource::<HousePlan>(),
            world.resource::<PuzzleProgress>(),
            &mut collision,
        );
        world.insert_resource(collision);
        world.spawn(Player::new(PLAYER_SPAWN));
    }

    #[test]
    fn checkpoint_round_trip_restores_progress_clock_owned_items_and_no_entity_ids() {
        let directory = TestDirectory::new();
        let mut source = fixture_world();
        let carried = source.spawn_empty().id();
        {
            let mut inventory = source.resource_mut::<Inventory>();
            inventory.crowbar = true;
            inventory.blue_key = true;
            inventory.keycard = true;
            inventory.carrying = Some(carried);
        }
        {
            let mut house = source.resource_mut::<PuzzleProgress>();
            house.archive_open = true;
            house.windmill_stopped = true;
            house.power_off = true;
            house.boards_removed = true;
            house.basement_open = true;
        }
        source.resource_mut::<BasementProgress>().circuits = [true; 3];
        source.resource_mut::<BasementProgress>().service_key = true;
        source.resource_mut::<SecretProgress>().opened = true;
        source.resource_mut::<SecretProgress>().collected = true;
        source.resource_mut::<WorldClock>().hour = 22.75;
        let document = SaveDocument::capture(&mut source, Checkpoint::spawn());
        document.validate(source.resource::<HousePlan>()).unwrap();
        write_document(&directory.0, "save.json", &document).unwrap();
        let text = fs::read_to_string(directory.0.join("save.json")).unwrap();
        assert!(!text.contains("carrying") && !text.contains("Entity"));

        let mut destination = fixture_world();
        let pickup = destination
            .spawn((
                Pickup {
                    kind: ItemKind::BlueKey,
                    home: Vec3::ONE,
                    velocity: Vec3::X,
                    held: true,
                },
                Transform::default(),
                Visibility::Inherited,
            ))
            .id();
        let loaded = read_save(&directory.0, destination.resource::<HousePlan>())
            .unwrap()
            .unwrap();
        restore(&mut destination, &loaded).unwrap();
        assert!(destination.resource::<Inventory>().crowbar);
        assert!(destination.resource::<Inventory>().carrying.is_none());
        assert!(destination.resource::<PuzzleProgress>().basement_open);
        assert!(destination.resource::<BasementProgress>().service_key);
        assert!(destination.resource::<SecretProgress>().collected);
        assert_eq!(destination.resource::<WorldClock>().hour, 22.75);
        assert_eq!(
            *destination.get::<Visibility>(pickup).unwrap(),
            Visibility::Hidden
        );
        assert!(!destination.get::<Pickup>(pickup).unwrap().held);
        assert_eq!(
            destination.resource::<SecretProgress>().attempt,
            destination.resource::<Session>().attempts
        );
    }

    fn add_shower(world: &mut World) -> Entity {
        let (id, piece) = world
            .resource::<HousePlan>()
            .pieces
            .iter()
            .enumerate()
            .find(|(_, piece)| piece.name == "Shower valve")
            .map(|(id, piece)| (id, piece.clone()))
            .unwrap();
        let mut queue = bevy::ecs::world::CommandQueue::default();
        {
            let mut commands = Commands::new(&mut queue, world);
            assert!(crate::props::spawn_piece(
                &mut commands,
                &crate::game::Art::test_fixture(),
                &piece,
                id,
            ));
        }
        queue.apply(world);
        world
            .query_filtered::<Entity, With<crate::props::InteractiveProp>>()
            .single(world)
            .unwrap()
    }

    #[test]
    fn equipment_and_running_shower_survive_a_checkpoint_without_ecs_ids() {
        let mut source = fixture_world();
        let shower = add_shower(&mut source);
        source
            .get_mut::<crate::props::InteractiveProp>(shower)
            .unwrap()
            .active = true;
        source.resource_mut::<Inventory>().umbrella = true;
        source.resource_mut::<Inventory>().lighter = true;
        let mut equipment = EquipmentState::default();
        equipment.restore(true, true, 1);
        source.insert_resource(equipment);
        let mut glass = GlassState::from_plan(source.resource::<HousePlan>());
        let pane = glass.panes()[0].id;
        glass
            .restore(&GlassSnapshot { broken: vec![pane] }, 1)
            .unwrap();
        source.insert_resource(glass);
        let weather_snapshot = WeatherSnapshot {
            mode: crate::weather::WeatherMode::Storm,
            cloud_cover: 1.,
            rain: 1.,
            wind: 0.8,
            strike_in: 7.,
            ..default()
        };
        let mut weather = WeatherState::default();
        weather.restore(&weather_snapshot, 1);
        source.insert_resource(weather);
        let document = SaveDocument::capture(&mut source, Checkpoint::spawn());
        document.validate(source.resource::<HousePlan>()).unwrap();
        let encoded = serde_json::to_vec(&document).unwrap();
        let loaded: SaveDocument = serde_json::from_slice(&encoded).unwrap();
        let mut destination = fixture_world();
        let destination_shower = add_shower(&mut destination);
        restore(&mut destination, &loaded).unwrap();
        assert!(destination.resource::<Inventory>().lighter);
        assert!(destination.resource::<EquipmentState>().lighter_on);
        assert!(destination.resource::<EquipmentState>().umbrella_open);
        assert!(
            destination
                .get::<crate::props::InteractiveProp>(destination_shower)
                .unwrap()
                .active
        );
        assert_eq!(capture_props(&mut destination), document.props);
        assert_eq!(
            destination.resource::<GlassState>().snapshot(),
            document.glass
        );
        assert_eq!(
            destination.resource::<WeatherState>().snapshot(),
            weather_snapshot
        );
    }

    #[test]
    fn earlier_version_one_documents_default_new_tools_and_fixtures_safely() {
        let mut world = fixture_world();
        let shower = add_shower(&mut world);
        let document = SaveDocument::capture(&mut world, Checkpoint::spawn());
        let mut value = serde_json::to_value(&document).unwrap();
        value.as_object_mut().unwrap().remove("equipment");
        value.as_object_mut().unwrap().remove("props");
        value.as_object_mut().unwrap().remove("glass");
        value.as_object_mut().unwrap().remove("weather");
        value["progress"]["gear"]
            .as_object_mut()
            .unwrap()
            .remove("lighter");
        let loaded: SaveDocument = serde_json::from_value(value).unwrap();
        loaded.validate(world.resource::<HousePlan>()).unwrap();
        world.resource_mut::<Inventory>().lighter = true;
        world.resource_mut::<Inventory>().umbrella = true;
        let mut equipment = EquipmentState::default();
        equipment.restore(true, true, 1);
        world.insert_resource(equipment);
        world
            .get_mut::<crate::props::InteractiveProp>(shower)
            .unwrap()
            .active = true;
        let mut glass = GlassState::from_plan(world.resource::<HousePlan>());
        let pane = glass.panes()[0].id;
        glass
            .restore(&GlassSnapshot { broken: vec![pane] }, 1)
            .unwrap();
        world.insert_resource(glass);
        let mut weather = WeatherState::default();
        weather.rain = 1.;
        weather.lightning = 1.;
        world.insert_resource(weather);
        restore(&mut world, &loaded).unwrap();
        assert!(!world.resource::<Inventory>().lighter);
        assert!(!world.resource::<EquipmentState>().lighter_on);
        assert!(!world.resource::<EquipmentState>().umbrella_open);
        assert!(world.resource::<GlassState>().snapshot().broken.is_empty());
        assert_eq!(world.resource::<WeatherState>().rain, 0.);
        assert_eq!(world.resource::<WeatherState>().lightning, 0.);
        assert!(
            !world
                .get::<crate::props::InteractiveProp>(shower)
                .unwrap()
                .active
        );
        assert!(loaded.props.is_empty());
    }

    #[test]
    fn omitted_equipment_switches_default_independently_and_still_require_ownership() {
        let mut world = fixture_world();
        let mut value =
            serde_json::to_value(SaveDocument::capture(&mut world, Checkpoint::spawn())).unwrap();
        for field in ["umbrella_open", "lighter_on"] {
            value["equipment"] = serde_json::json!({});
            value["equipment"][field] = true.into();
            let mut loaded: SaveDocument = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(loaded.equipment.umbrella_open, field == "umbrella_open");
            assert_eq!(loaded.equipment.lighter_on, field == "lighter_on");
            assert!(loaded.validate(world.resource::<HousePlan>()).is_err());
            loaded.progress.gear.umbrella = true;
            loaded.progress.gear.lighter = true;
            loaded.validate(world.resource::<HousePlan>()).unwrap();
        }
        value["equipment"] = serde_json::json!({});
        let loaded: SaveDocument = serde_json::from_value(value).unwrap();
        assert_eq!(loaded.equipment, EquipmentFlags::default());
    }

    #[test]
    fn invalid_fixture_and_equipment_data_cannot_partly_restore_a_run() {
        fn live_snapshot(world: &mut World) -> SaveDocument {
            let mut players = world.query::<&Player>();
            let checkpoint = Checkpoint::capture(players.single(world).unwrap());
            SaveDocument::capture(world, checkpoint)
        }
        fn assert_rejected(world: &mut World, document: &SaveDocument, before: &SaveDocument) {
            assert!(restore(world, document).is_err());
            assert_eq!(&live_snapshot(world), before);
            assert_eq!(world.resource::<Session>().attempts, 1);
            assert_eq!(*world.resource::<AppScreen>(), AppScreen::Home);
            assert!(!world.contains_resource::<EquipmentState>());
            assert!(!world.contains_resource::<GlassState>());
            assert!(!world.contains_resource::<WeatherState>());
        }
        let mut world = fixture_world();
        let shower = add_shower(&mut world);
        world
            .get_mut::<crate::props::InteractiveProp>(shower)
            .unwrap()
            .active = true;
        let before = live_snapshot(&mut world);
        let mut document = SaveDocument::capture(&mut world, Checkpoint::spawn());
        document.props[0].active = false;
        document.progress.gear.blue_key = true;
        document.hour = 8.;
        document.validate(world.resource::<HousePlan>()).unwrap();
        document.weather.rain = 1.1;
        assert_rejected(&mut world, &document, &before);
        document.weather.rain = 0.;
        document.glass.broken.push(usize::MAX);
        assert_rejected(&mut world, &document, &before);
        document.glass.broken.clear();
        document.equipment.lighter_on = true;
        assert_rejected(&mut world, &document, &before);
        document.equipment.lighter_on = false;
        document.equipment.umbrella_open = true;
        assert_rejected(&mut world, &document, &before);
        document.equipment.umbrella_open = false;
        document.props[0].dial = 1;
        assert!(document.validate(world.resource::<HousePlan>()).is_err());
        assert_rejected(&mut world, &document, &before);
        document.props[0].dial = 0;
        document.props.push(document.props[0].clone());
        assert_rejected(&mut world, &document, &before);
        document.props.pop();
        document.props[0].id = usize::MAX;
        assert_rejected(&mut world, &document, &before);
        // This ID is valid in the plan but its fixture is absent from this world.
        document.props[0].id = world
            .resource::<HousePlan>()
            .pieces
            .iter()
            .position(|piece| piece.name == "Lamp shade")
            .unwrap();
        document.validate(world.resource::<HousePlan>()).unwrap();
        assert_rejected(&mut world, &document, &before);
    }

    #[test]
    fn missing_corrupt_unsupported_and_interrupted_files_are_distinct_safe_cases() {
        let directory = TestDirectory::new();
        let mut world = fixture_world();
        let plan = HousePlan::default();
        assert!(read_save(&directory.0, &plan).unwrap().is_none());
        fs::write(directory.0.join("save.json"), b"{partial").unwrap();
        assert!(
            read_save(&directory.0, &plan)
                .unwrap_err()
                .contains("damaged")
        );
        let mut document = SaveDocument::capture(&mut world, Checkpoint::spawn());
        for version in [0, VERSION + 1] {
            document.version = version;
            write_document(&directory.0, "save.json", &document).unwrap();
            assert!(
                read_save(&directory.0, &plan)
                    .unwrap_err()
                    .contains("unsupported")
            );
        }
        document.version = VERSION;
        write_document(&directory.0, "save.json", &document).unwrap();
        fs::write(directory.0.join(".save.json-interrupted.tmp"), b"{partial").unwrap();
        assert_eq!(read_save(&directory.0, &plan).unwrap().unwrap(), document);
        document.hour = 9.;
        write_document(&directory.0, "save.json", &document).unwrap();
        assert_eq!(read_save(&directory.0, &plan).unwrap().unwrap().hour, 9.);
    }

    #[test]
    fn invalid_progress_and_blocked_checkpoints_do_not_mutate_a_running_game() {
        let mut world = fixture_world();
        let before = RunProgress::capture(&world);
        let mut document = SaveDocument::capture(&mut world, Checkpoint::spawn());
        document.progress.house.basement_open = true;
        assert!(restore(&mut world, &document).is_err());
        assert_eq!(RunProgress::capture(&world), before);
        document.progress = before;
        document.checkpoint.position = [0., 80., 0.];
        assert!(restore(&mut world, &document).is_err());
        document.checkpoint.position = [0., 0.6, 0.];
        assert!(restore(&mut world, &document).is_err());
        document.checkpoint.position = [f32::NAN, 0., 0.];
        assert!(restore(&mut world, &document).is_err());
    }

    #[test]
    fn loading_cannot_place_the_player_inside_a_reset_box_or_the_neighbor() {
        let mut world = fixture_world();
        let mut document = SaveDocument::capture(&mut world, Checkpoint::spawn());
        world.spawn(Pickup {
            kind: ItemKind::Box,
            home: PLAYER_SPAWN + Vec3::Y * 0.32,
            velocity: Vec3::ZERO,
            held: true,
        });
        assert!(
            restore(&mut world, &document)
                .unwrap_err()
                .contains("returning loose object")
        );
        assert_eq!(world.resource::<Session>().attempts, 1);
        document.checkpoint.position = NEIGHBOR_SPAWN.to_array();
        assert!(
            document
                .validate(world.resource::<HousePlan>())
                .unwrap_err()
                .contains("Neighbor")
        );
    }

    #[test]
    fn preferences_are_independent_and_explicit_cli_values_win() {
        let mut options = LaunchOptions {
            music_volume: 0.8,
            ..default()
        };
        let preferences = Preferences {
            music: 0.25,
            sensitivity: 1.7,
            reduced_motion: true,
            ..Preferences::capture(&options)
        };
        preferences.validate().unwrap();
        preferences.apply(&mut options, &["--music-volume".into(), "0.8".into()]);
        assert_eq!(options.music_volume, 0.8);
        assert_eq!(options.mouse_sensitivity, 1.7);
        assert!(options.reduced_motion);
        let mut invalid = preferences;
        invalid.effects = f32::INFINITY;
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn diagnostic_runs_do_not_create_or_load_player_data() {
        let directory = TestDirectory::new();
        let mut source = fixture_world();
        source.resource_mut::<Inventory>().blue_key = true;
        let document = SaveDocument::capture(&mut source, Checkpoint::spawn());
        write_document(&directory.0, "save.json", &document).unwrap();
        let preferences = Preferences {
            music: 0.,
            ..Preferences::capture(&LaunchOptions::default())
        };
        write_document(&directory.0, "preferences.json", &preferences).unwrap();
        let save_bytes = fs::read(directory.0.join("save.json")).unwrap();
        let preferences_bytes = fs::read(directory.0.join("preferences.json")).unwrap();
        for mut options in [
            LaunchOptions {
                frames: Some(1),
                ..default()
            },
            LaunchOptions {
                screenshot: Some("unused.png".into()),
                ..default()
            },
            LaunchOptions {
                inspect: Some(crate::Inspection::Weather),
                ..default()
            },
            LaunchOptions {
                overview: true,
                ..default()
            },
            LaunchOptions {
                menu_preview: true,
                ..default()
            },
            LaunchOptions {
                profile_encounter: Some("unused.json".into()),
                ..default()
            },
        ] {
            options.data_dir = Some(directory.0.clone());
            load_preferences(&mut options, &[]);
            assert_eq!(options.music_volume, 0.7);
            assert!(!options.interactive());
            let mut app = App::new();
            app.add_plugins(MinimalPlugins);
            populate(app.world_mut());
            app.insert_resource(options).add_plugins(SavePlugin);
            assert!(!app.world().resource::<SaveStatus>().available);
            app.world_mut().resource_mut::<SaveRequests>().load = true;
            app.update();
            assert!(!app.world().resource::<Inventory>().blue_key);
            assert_eq!(app.world().resource::<Session>().attempts, 1);
            app.world_mut().insert_resource(AppScreen::Gameplay);
            app.world_mut().resource_mut::<LaunchOptions>().music_volume = 0.2;
            app.world_mut().resource_mut::<SaveRequests>().save = true;
            app.update();
            assert_eq!(fs::read(directory.0.join("save.json")).unwrap(), save_bytes);
            assert_eq!(
                fs::read(directory.0.join("preferences.json")).unwrap(),
                preferences_bytes
            );
            assert_eq!(fs::read_dir(&directory.0).unwrap().count(), 2);
        }
    }

    #[test]
    fn checkpoint_waits_for_equipment_to_stow_after_an_update_pickup() {
        let directory = TestDirectory::new();
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        populate(app.world_mut());
        app.insert_resource(LaunchOptions {
            data_dir: Some(directory.0.clone()),
            ..default()
        })
        .insert_resource(crate::game::Art::test_fixture())
        .init_resource::<ButtonInput<KeyCode>>()
        // Register persistence first to exercise its explicit scheduling dependency.
        .add_plugins((SavePlugin, crate::equipment::EquipmentPlugin));
        app.world_mut().insert_resource(AppScreen::Gameplay);
        app.world_mut().resource_mut::<Inventory>().umbrella = true;
        app.world_mut().resource_mut::<Inventory>().lighter = true;
        app.world_mut()
            .resource_mut::<EquipmentState>()
            .restore(true, true, 1);
        let carried = app.world_mut().spawn_empty().id();
        app.add_systems(Update, move |mut inventory: ResMut<Inventory>| {
            inventory.carrying = Some(carried);
        });
        app.world_mut().resource_mut::<SaveRequests>().save = true;
        app.update();
        let saved = read_save(&directory.0, app.world().resource::<HousePlan>())
            .unwrap()
            .unwrap();
        assert!(saved.progress.gear.umbrella && saved.progress.gear.lighter);
        assert_eq!(saved.equipment, EquipmentFlags::default());
    }

    #[test]
    fn real_plugin_saves_from_pause_and_loads_after_a_separate_launch() {
        fn application(directory: &Path) -> App {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins);
            populate(app.world_mut());
            app.insert_resource(LaunchOptions {
                data_dir: Some(directory.into()),
                low_graphics: true,
                ..default()
            });
            app.init_resource::<Assets<Mesh>>()
                .init_resource::<Assets<StandardMaterial>>()
                .add_message::<crate::audio::SoundCue>()
                .add_plugins((crate::weather::WeatherPlugin, SavePlugin));
            app
        }
        let directory = TestDirectory::new();
        let mut first = application(&directory.0);
        first.update();
        assert!(
            !directory.0.join("save.json").exists(),
            "title screen created a run"
        );
        first.world_mut().insert_resource(AppScreen::Gameplay);
        first.world_mut().resource_mut::<Inventory>().blue_key = true;
        first
            .world_mut()
            .resource_mut::<PuzzleProgress>()
            .archive_open = true;
        let weather_snapshot = WeatherSnapshot {
            mode: crate::weather::WeatherMode::Storm,
            elapsed: 140.,
            cloud_cover: 1.,
            rain: 0.94,
            wind: 0.78,
            strike_in: 7.,
            strike_sequence: 4,
            ..default()
        };
        first
            .world_mut()
            .resource_mut::<WeatherState>()
            .restore(&weather_snapshot, 1);
        first.world_mut().resource_mut::<Session>().paused = true;
        first.world_mut().resource_mut::<SaveRequests>().save = true;
        first.update();
        assert!(first.world().resource::<SaveStatus>().available);
        drop(first);

        let mut second = application(&directory.0);
        assert!(second.world().resource::<SaveStatus>().available);
        assert!(!second.world().resource::<Inventory>().blue_key);
        second.world_mut().resource_mut::<SaveRequests>().load = true;
        second.update();
        assert_eq!(*second.world().resource::<AppScreen>(), AppScreen::Gameplay);
        assert!(second.world().resource::<Inventory>().blue_key);
        assert!(second.world().resource::<PuzzleProgress>().archive_open);
        assert!(!second.world().resource::<Session>().paused);
        assert_eq!(
            second.world().resource::<WeatherState>().snapshot(),
            weather_snapshot
        );
        second.world_mut().resource_mut::<Session>().paused = true;
        second.update();
        assert!(second.world().resource::<PuzzleProgress>().archive_open);
        assert_eq!(
            second.world().resource::<WeatherState>().snapshot(),
            weather_snapshot
        );
        assert_eq!(second.world().resource::<WeatherState>().lightning, 0.);
    }
}
