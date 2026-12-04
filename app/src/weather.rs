//! Original, non-destructive weather. All geometry and materials are pooled at
//! startup; simulation time, sound delays and animation stop with the session.
use crate::{
    LaunchOptions,
    audio::SoundCue,
    game::{GameCamera, GameSet, Outcome, Session},
    player::Player,
    world::{Aabb, CollisionWorld, HousePlan, Paint, Shape, line_of_sight, segment_hit},
};
use bevy::{
    asset::RenderAssetUsages,
    ecs::system::SystemParam,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::PrimitiveTopology,
    prelude::*,
};
use serde::{Deserialize, Serialize};
use std::{f32::consts::TAU, str::FromStr};

pub const TORNADO_CENTER: Vec3 = Vec3::new(-43., 0., -39.);
pub const WEATHER_CYCLE_SECONDS: f32 = 300.;
const FUNNEL_HEIGHT: f32 = 48.;
const FLASH_SECONDS: f32 = 0.38;
const SOUND_SPEED: f32 = 343.;
const MAX_GUST: f32 = 12.;
const BOLT_SEGMENTS: usize = 26;
const RAIN_RADIUS: f32 = 12.;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum WeatherMode {
    #[default]
    Dynamic,
    Clear,
    Rain,
    Storm,
    Tornado,
}

impl FromStr for WeatherMode {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "dynamic" => Ok(Self::Dynamic),
            "clear" => Ok(Self::Clear),
            "rain" => Ok(Self::Rain),
            "storm" => Ok(Self::Storm),
            "tornado" => Ok(Self::Tornado),
            _ => Err("--weather expects dynamic, clear, rain, storm or tornado".into()),
        }
    }
}

/// Version-independent save data. Deliberately excludes a flash or queued sound:
/// loading never replays lightning or thunder from the frame that was saved.
/// Its all-zero default is valid clear weather for older save documents.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct WeatherSnapshot {
    pub mode: WeatherMode,
    pub elapsed: f32,
    pub cloud_cover: f32,
    pub rain: f32,
    pub wind: f32,
    pub tornado: f32,
    pub strike_in: f32,
    pub strike_sequence: u32,
}

impl WeatherSnapshot {
    pub fn validate(&self) -> Result<(), String> {
        if !self.elapsed.is_finite() || !(0.0..WEATHER_CYCLE_SECONDS).contains(&self.elapsed) {
            return Err("Weather elapsed time must be finite and in [0, 300)".into());
        }
        if [self.cloud_cover, self.rain, self.wind, self.tornado]
            .into_iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(&v))
        {
            return Err("Weather strengths must be finite and in [0, 1]".into());
        }
        if !self.strike_in.is_finite() || !(0.0..=30.0).contains(&self.strike_in) {
            return Err("Weather strike delay must be finite and in [0, 30]".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
struct PendingThunder {
    remaining: f32,
    position: Vec3,
    intensity: f32,
}

#[derive(Resource, Clone, Debug)]
pub struct WeatherState {
    pub cloud_cover: f32,
    pub rain: f32,
    pub wind: f32,
    pub tornado: f32,
    pub lightning: f32,
    mode: WeatherMode,
    elapsed: f32,
    attempt: Option<u32>,
    diagnostic: bool,
    strike_in: f32,
    strike_sequence: u32,
    flash_age: f32,
    strike_position: Vec3,
    thunder: Option<PendingThunder>,
    revision: u32,
}

impl Default for WeatherState {
    fn default() -> Self {
        Self {
            cloud_cover: 0.,
            rain: 0.,
            wind: 0.,
            tornado: 0.,
            lightning: 0.,
            mode: WeatherMode::Dynamic,
            elapsed: 0.,
            attempt: None,
            diagnostic: false,
            strike_in: 8.,
            strike_sequence: 0,
            flash_age: FLASH_SECONDS,
            strike_position: TORNADO_CENTER,
            thunder: None,
            revision: 0,
        }
    }
}

impl WeatherState {
    pub fn snapshot(&self) -> WeatherSnapshot {
        WeatherSnapshot {
            mode: self.mode,
            elapsed: self.elapsed,
            cloud_cover: self.cloud_cover,
            rain: self.rain,
            wind: self.wind,
            tornado: self.tornado,
            strike_in: self.strike_in,
            strike_sequence: self.strike_sequence,
        }
    }

    /// Call `snapshot.validate()` before restoring. Invalid input is also
    /// rejected defensively here, leaving the current weather unchanged.
    pub fn restore(&mut self, snapshot: &WeatherSnapshot, attempt: u32) {
        if snapshot.validate().is_err() {
            return;
        }
        *self = Self {
            mode: snapshot.mode,
            elapsed: snapshot.elapsed,
            cloud_cover: snapshot.cloud_cover,
            rain: snapshot.rain,
            wind: snapshot.wind,
            tornado: snapshot.tornado,
            strike_in: snapshot.strike_in,
            strike_sequence: snapshot.strike_sequence,
            attempt: Some(attempt),
            diagnostic: self.diagnostic,
            revision: self.revision.wrapping_add(1),
            ..default()
        };
    }

    /// Metres/second, with a smooth, finite core and at most 12 m/s total.
    /// The funnel stays in the distant field; this only supplies gentle gusts
    /// to consumers such as loose props, foliage and the umbrella.
    pub fn gust_at(&self, position: Vec3) -> Vec3 {
        if !position.is_finite() || position.abs().max_element() > 100_000. {
            return Vec3::ZERO;
        }
        let wind = unit(self.wind);
        let phase = finite(self.elapsed, 0.) / WEATHER_CYCLE_SECONDS * TAU;
        let ripple = (phase * 7. + position.x * 0.037 + position.z * 0.021).sin();
        let breeze = Vec3::new(0.88, 0., 0.46) * wind * (1.8 + ripple * 0.55);
        let offset = (position - TORNADO_CENTER) * Vec3::new(1., 0., 1.);
        let radius = offset.length();
        let core = 1. / (1. + radius * radius / 180.);
        let radial = offset / (radius * radius + 9.).sqrt();
        let tangent = Vec3::new(-radial.z, 0., radial.x);
        let vortex = (tangent * 8. - radial * 2.1 + Vec3::Y * 1.2) * core * unit(self.tornado);
        (breeze + vortex).clamp_length_max(MAX_GUST)
    }

    /// Mask hearing at the listener, using the same roofs as rain. A covered
    /// listener retains a little weather noise rather than receiving the full
    /// outdoor penalty. These are gameplay tuning values, independent of the
    /// player's position, audio sliders and whether a sound voice is playing.
    pub fn hearing_mask_at(
        &self,
        listener: Vec3,
        solids: &[Aabb],
        shelter: Option<&WeatherShelter>,
    ) -> f32 {
        if !listener.is_finite() || listener.abs().max_element() > 100_000. {
            return 0.;
        }
        let strength = unit(self.rain) * 0.6 + unit(self.wind) * 0.15;
        if strength == 0. {
            return 0.;
        }
        let covered = shelter.map_or_else(
            || sheltered_at(listener, solids),
            |shelter| shelter.is_sheltered(listener, solids),
        );
        strength * if covered { 0.2 } else { 1. }
    }

    pub(crate) fn sky_transmission(&self) -> f32 {
        (1. - unit(self.cloud_cover) * 0.48 - unit(self.rain) * 0.14 - unit(self.tornado) * 0.08)
            .clamp(0.3, 1.)
    }

    fn reset(&mut self, mode: WeatherMode, diagnostic: bool, attempt: u32) {
        *self = Self {
            mode,
            diagnostic,
            attempt: Some(attempt),
            revision: self.revision.wrapping_add(1),
            // Explicit severe modes have weather immediately and their first
            // isolated strike soon afterwards; never a rapid sequence.
            strike_in: if matches!(mode, WeatherMode::Storm | WeatherMode::Tornado) {
                1.2
            } else {
                8.
            },
            ..default()
        };
        self.sample();
    }

    fn sample(&mut self) {
        let strengths = match self.mode {
            WeatherMode::Dynamic if self.diagnostic => [0.; 4],
            WeatherMode::Dynamic => dynamic_sample(self.elapsed),
            WeatherMode::Clear => [0.; 4],
            WeatherMode::Rain => [0.86, 0.64, 0.38, 0.],
            WeatherMode::Storm => [1., 0.94, 0.78, 0.],
            WeatherMode::Tornado => [1., 1., 1., 1.],
        };
        [self.cloud_cover, self.rain, self.wind, self.tornado] = strengths;
    }

    fn advance(
        &mut self,
        dt: f32,
        frozen: bool,
        reduced_motion: bool,
        listener: Vec3,
    ) -> Option<PendingThunder> {
        if frozen || (self.diagnostic && self.mode == WeatherMode::Dynamic) {
            return None;
        }
        let dt = finite(dt, 0.).clamp(0., 0.1);
        if dt == 0. {
            return None;
        }
        self.elapsed = (self.elapsed + dt).rem_euclid(WEATHER_CYCLE_SECONDS);
        self.sample();
        self.flash_age = (self.flash_age + dt).min(FLASH_SECONDS);
        self.lightning = if reduced_motion {
            0.
        } else {
            let tail = 1. - self.flash_age / FLASH_SECONDS;
            tail * tail
        };
        let mut cue = None;
        if let Some(thunder) = &mut self.thunder {
            thunder.remaining -= dt;
            if thunder.remaining <= 0. {
                cue = self.thunder.take();
            }
        }
        // The one-slot delay must empty before another strike. A stall cannot
        // replay missed strikes, loop over elapsed time, or build a sound queue.
        if self.rain >= 0.8 && self.wind >= 0.62 {
            self.strike_in = (self.strike_in - dt).max(0.);
            if self.strike_in == 0. && self.thunder.is_none() && cue.is_none() {
                self.strike_sequence = self.strike_sequence.wrapping_add(1);
                self.strike_position = strike_position(self.strike_sequence);
                self.flash_age = 0.;
                self.lightning = if reduced_motion { 0. } else { 1. };
                let distance = if listener.is_finite() {
                    listener.distance(self.strike_position).min(900.)
                } else {
                    100.
                };
                self.thunder = Some(PendingThunder {
                    remaining: (distance / SOUND_SPEED).max(0.04),
                    position: self.strike_position,
                    intensity: (0.55 + self.wind * 0.3).clamp(0., 0.9),
                });
                self.strike_in = 8. + hash(self.strike_sequence) * 7.;
            }
        } else {
            self.strike_in = self.strike_in.max(3.);
        }
        cue
    }
}

fn finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}
fn unit(value: f32) -> f32 {
    finite(value, 0.).clamp(0., 1.)
}
fn ease(t: f32) -> f32 {
    let t = unit(t);
    t * t * (3. - 2. * t)
}
fn hash(seed: u32) -> f32 {
    let mut value = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    value = ((value >> ((value >> 28) + 4)) ^ value).wrapping_mul(277_803_737);
    ((value >> 22) ^ value) as f32 / u32::MAX as f32
}

fn dynamic_sample(elapsed: f32) -> [f32; 4] {
    const KEYS: [(f32, [f32; 4]); 11] = [
        (0., [0.; 4]),
        (30., [0.; 4]),
        (66., [0.86, 0., 0.24, 0.]),
        (104., [0.96, 0.66, 0.48, 0.]),
        (140., [1., 0.96, 0.8, 0.]),
        (176., [1., 1., 1., 1.]),
        (208., [1., 1., 1., 1.]),
        (228., [0.96, 0.82, 0.62, 0.]),
        (262., [0.78, 0., 0.22, 0.]),
        (288., [0.; 4]),
        (300., [0.; 4]),
    ];
    let elapsed = finite(elapsed, 0.).rem_euclid(WEATHER_CYCLE_SECONDS);
    for pair in KEYS.windows(2) {
        let [(start, a), (end, b)] = [pair[0], pair[1]];
        if elapsed <= end {
            let blend = ease((elapsed - start) / (end - start));
            return std::array::from_fn(|i| a[i] + (b[i] - a[i]) * blend);
        }
    }
    [0.; 4]
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WeatherSet {
    Setup,
    Transition,
    Presentation,
}

pub struct WeatherPlugin;
impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<WeatherState>()
            .init_resource::<WeatherShelter>()
            .configure_sets(
                Update,
                WeatherSet::Transition
                    .after(GameSet::Interact)
                    .before(crate::atmosphere::AtmosphereSet::Lighting)
                    .before(GameSet::Presentation),
            )
            .configure_sets(
                Update,
                WeatherSet::Presentation
                    .after(WeatherSet::Transition)
                    .after(GameSet::Presentation)
                    .after(crate::scenes::SceneSet::Presentation),
            )
            .add_systems(
                Startup,
                setup_weather
                    .after(GameSet::Setup)
                    .in_set(WeatherSet::Setup),
            )
            .add_systems(Update, transition_weather.in_set(WeatherSet::Transition))
            .add_systems(Update, present_weather.in_set(WeatherSet::Presentation));
    }
}

fn transition_weather(
    time: Res<Time>,
    options: Res<LaunchOptions>,
    session: Res<Session>,
    players: Query<&Player>,
    mut state: ResMut<WeatherState>,
    mut sounds: MessageWriter<SoundCue>,
) {
    if state.attempt != Some(session.attempts) {
        state.reset(options.weather, !options.interactive(), session.attempts);
    }
    // Diagnostics never silently drift into a storm just because a slow capture
    // took longer to render. Explicit modes still animate their active stage.
    state.diagnostic = !options.interactive();
    let listener = players.single().map_or(Vec3::ZERO, Player::eye);
    if let Some(thunder) = state.advance(
        time.delta_secs(),
        session.paused || session.in_scene || session.outcome != Outcome::Exploring,
        options.reduced_motion,
        listener,
    ) {
        sounds.write(SoundCue::Thunder(thunder.position, thunder.intensity));
    }
}

#[derive(Clone, Copy, Debug)]
struct Budget {
    clouds: usize,
    columns: usize,
    drops: usize,
    strands: usize,
    debris: usize,
    dust: usize,
}
impl Budget {
    fn new(low: bool) -> Self {
        if low {
            Self {
                clouds: 24,
                columns: 32,
                drops: 3,
                strands: 10,
                debris: 12,
                dust: 6,
            }
        } else {
            Self {
                clouds: 72,
                columns: 64,
                drops: 4,
                strands: 18,
                debris: 24,
                dust: 10,
            }
        }
    }
    #[cfg(test)]
    fn entities(self) -> usize {
        self.clouds
            + self.columns * (self.drops + 1)
            + 1
            + self.strands
            + self.debris
            + self.dust
            + BOLT_SEGMENTS
    }
}

#[derive(Component)]
enum WeatherPart {
    Cloud { index: usize, layer: usize },
    Funnel,
    Strand(usize),
    Debris(usize),
    Dust(usize),
    Rain { column: usize, drop: usize },
    Splash(usize),
    Bolt(usize),
}

#[derive(Clone, Copy, Default)]
struct RainColumn {
    point: Vec3,
    bottom: f32,
    top: f32,
    phase: f32,
    valid: bool,
}

/// Several authored sloping roofs are rendered boxes without a movement
/// collider (notably the porch). Reuse that exact box as a weather-only ray
/// surface, including its rotation, rather than raining through visible eaves.
struct RoofSurface {
    inverse: Mat4,
    bounds: Aabb,
    cell_x: i32,
    cell_z: i32,
    global: bool,
}

const ROOF_CELL_SIZE: f32 = 16.;
const ROOF_QUERY_RADIUS: i32 = 3;
const MAX_INDEXED_ROOF_EXTENT: f32 = 64.;

fn roof_cell(value: f32) -> i32 {
    (finite(value, 0.) / ROOF_CELL_SIZE).floor() as i32
}

impl RoofSurface {
    fn from_transform(transform: &Transform) -> Self {
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);
        for x in [-0.5, 0.5] {
            for y in [-0.5, 0.5] {
                for z in [-0.5, 0.5] {
                    let corner = transform.transform_point(Vec3::new(x, y, z));
                    min = min.min(corner);
                    max = max.max(corner);
                }
            }
        }
        Self {
            inverse: transform.to_matrix().inverse(),
            bounds: Aabb { min, max },
            cell_x: roof_cell(transform.translation.x),
            cell_z: roof_cell(transform.translation.z),
            global: false,
        }
    }
}

fn roof_surfaces(plan: &HousePlan) -> Vec<RoofSurface> {
    plan.pieces
        .iter()
        .filter(|piece| {
            matches!(piece.paint, Paint::Roof)
                && matches!(piece.shape, Shape::Box)
                && piece.transform.scale.x > 1.
                && piece.transform.scale.z > 1.
                && piece.transform.scale.y > 0.01
        })
        .map(|piece| RoofSurface::from_transform(&piece.transform))
        .collect()
}

/// Shared rain/wet-surface shelter cache, populated once from the authored
/// roofs. Moving objects and doors come from the caller's current solids.
#[derive(Resource, Default)]
pub struct WeatherShelter {
    roofs: Vec<RoofSurface>,
}

impl WeatherShelter {
    pub fn from_plan(plan: &HousePlan) -> Self {
        Self {
            roofs: index_roofs(roof_surfaces(plan)),
        }
    }

    /// Probe just above the visible surface (or from the player's eye). Using
    /// a mesh centre inside its own collider would classify that mesh as covered.
    pub fn is_sheltered(&self, position: Vec3, solids: &[Aabb]) -> bool {
        sheltered_at(position, solids)
            || indexed_roof_support(
                position,
                position.y.max(80.) + 40.,
                position.y + 0.03,
                &self.roofs,
            )
            .is_some()
    }

    /// Highest sky-facing surface, including render-only sloping roof boxes.
    pub fn support_height(
        &self,
        position: Vec3,
        sky: f32,
        bottom: f32,
        solids: &[Aabb],
    ) -> Option<f32> {
        if !position.is_finite() || !sky.is_finite() || !bottom.is_finite() || sky < bottom {
            return None;
        }
        [
            sky_support(position, sky, bottom, solids),
            indexed_roof_support(position, sky, bottom, &self.roofs),
        ]
        .into_iter()
        .flatten()
        .max_by(f32::total_cmp)
    }
}

/// Store each ordinary roof once in a coarse XZ center grid. Large roofs use a
/// global candidate set. Queries inspect a bounded neighborhood, then keep the
/// exact AABB and inverse-transform tests, so rotated-roof shelter is preserved.
fn index_roofs(roofs: Vec<RoofSurface>) -> Vec<RoofSurface> {
    let mut roofs = roofs;
    for roof in &mut roofs {
        roof.global = (roof.bounds.max.x - roof.bounds.min.x)
            .max(roof.bounds.max.z - roof.bounds.min.z)
            > MAX_INDEXED_ROOF_EXTENT;
    }
    roofs.sort_unstable_by_key(|roof| (!roof.global, roof.cell_x, roof.cell_z));
    roofs
}

fn indexed_roof_support(
    point: Vec3,
    sky: f32,
    bottom: f32,
    roofs: &[RoofSurface],
) -> Option<f32> {
    if !point.is_finite() {
        return None;
    }
    let global_end = roofs.partition_point(|roof| roof.global);
    let key_x = roof_cell(point.x);
    let key_z = roof_cell(point.z);
    let local = &roofs[global_end..];
    let min_x = key_x.saturating_sub(ROOF_QUERY_RADIUS);
    let max_x = key_x.saturating_add(ROOF_QUERY_RADIUS);
    let min_z = key_z.saturating_sub(ROOF_QUERY_RADIUS);
    let max_z = key_z.saturating_add(ROOF_QUERY_RADIUS);
    let candidates = (min_x..=max_x).flat_map(|cell_x| {
        let lower = (cell_x, min_z);
        let upper = (cell_x, max_z);
        let start = local.partition_point(|roof| (roof.cell_x, roof.cell_z) < lower);
        let end = local.partition_point(|roof| (roof.cell_x, roof.cell_z) <= upper);
        local[start..end].iter()
    });
    roof_support_candidates(
        point,
        sky,
        bottom,
        roofs[..global_end].iter().chain(candidates),
    )
}

fn roof_support_candidates<'a>(
    point: Vec3,
    sky: f32,
    bottom: f32,
    roofs: impl Iterator<Item = &'a RoofSurface>,
) -> Option<f32> {
    if !point.is_finite() || !sky.is_finite() || !bottom.is_finite() || sky < bottom {
        return None;
    }
    let unit_box = Aabb::from_center(Vec3::ZERO, Vec3::ONE);
    let mut highest: Option<f32> = None;
    for roof in roofs {
        if point.x < roof.bounds.min.x - 0.25
            || point.x > roof.bounds.max.x + 0.25
            || point.z < roof.bounds.min.z - 0.25
            || point.z > roof.bounds.max.z + 0.25
            || roof.bounds.max.y < bottom
            || roof.bounds.min.y > sky
        {
            continue;
        }
        for offset in [
            Vec3::ZERO,
            Vec3::X * 0.25,
            -Vec3::X * 0.25,
            Vec3::Z * 0.25,
            -Vec3::Z * 0.25,
            Vec3::new(0.25, 0., 0.25),
            Vec3::new(-0.25, 0., 0.25),
            Vec3::new(0.25, 0., -0.25),
            Vec3::new(-0.25, 0., -0.25),
        ] {
            let from = Vec3::new(point.x + offset.x, sky, point.z + offset.z);
            let to = Vec3::new(from.x, bottom, from.z);
            if let Some(t) = segment_hit(
                roof.inverse.transform_point3(from),
                roof.inverse.transform_point3(to),
                &unit_box,
            ) {
                let height = sky + (bottom - sky) * t;
                highest = Some(highest.map_or(height, |old| old.max(height)));
            }
        }
    }
    highest
}

#[derive(Resource)]
struct WeatherArt {
    budget: Budget,
    cloud_materials: [Handle<StandardMaterial>; 3],
    funnel_material: Handle<StandardMaterial>,
    strand_material: Handle<StandardMaterial>,
    rain_material: Handle<StandardMaterial>,
    splash_material: Handle<StandardMaterial>,
    dust_material: Handle<StandardMaterial>,
    columns: Vec<RainColumn>,
    solid_candidates: Vec<Aabb>,
    solid_scratch: Vec<Aabb>,
    origin: Vec3,
    refresh_age: f32,
    revision: u32,
    raining: bool,
    motion_phase: f32,
    motion_revision: u32,
}

fn flat_material(color: Color, alpha: bool) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        alpha_mode: if alpha {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        },
        unlit: true,
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 1.,
        ..default()
    }
}

fn pooled_part(
    commands: &mut Commands,
    name: &'static str,
    mesh: &Handle<Mesh>,
    material: &Handle<StandardMaterial>,
    part: WeatherPart,
) {
    commands.spawn((
        Name::new(name),
        Mesh3d(mesh.clone()),
        MeshMaterial3d(material.clone()),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        NotShadowReceiver,
        part,
    ));
}

#[derive(SystemParam)]
struct WeatherLifecycle<'w> {
    options: Res<'w, LaunchOptions>,
    session: Res<'w, Session>,
}

#[derive(SystemParam)]
struct WeatherEnvironment<'w> {
    clock: Res<'w, crate::atmosphere::WorldClock>,
    collision: Res<'w, CollisionWorld>,
    shelter: Res<'w, WeatherShelter>,
}

fn setup_weather(
    mut commands: Commands,
    lifecycle: WeatherLifecycle,
    plan: Option<Res<HousePlan>>,
    mut shelter: ResMut<WeatherShelter>,
    mut state: ResMut<WeatherState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let WeatherLifecycle { options, session } = lifecycle;
    if state.attempt != Some(session.attempts) {
        state.reset(options.weather, !options.interactive(), session.attempts);
    }
    *shelter = plan
        .as_deref()
        .map_or_else(WeatherShelter::default, WeatherShelter::from_plan);
    let budget = Budget::new(options.low_graphics);
    let solid_capacity = plan.as_deref().map_or(0, |plan| plan.colliders.len());
    let puff = meshes.add(Sphere::new(1.).mesh().uv(12, 7));
    let cube = meshes.add(Cuboid::default());
    let funnel = meshes.add(funnel_mesh());
    let splash = meshes.add(splash_mesh());
    let cloud_materials = std::array::from_fn(|_| {
        materials.add(flat_material(Color::srgba(0.5, 0.54, 0.57, 0.8), true))
    });
    let funnel_material = materials.add(flat_material(Color::srgb(0.21, 0.24, 0.24), false));
    let strand_material = materials.add(flat_material(Color::srgba(0.29, 0.31, 0.3, 0.55), true));
    let dust_material = materials.add(flat_material(Color::srgba(0.29, 0.27, 0.22, 0.35), true));
    let debris_materials = [
        materials.add(flat_material(Color::srgb(0.3, 0.22, 0.13), false)),
        materials.add(flat_material(Color::srgb(0.22, 0.3, 0.24), false)),
    ];
    let rain_material = materials.add(flat_material(Color::srgba(0.59, 0.73, 0.79, 0.42), true));
    let splash_material = materials.add(flat_material(Color::srgba(0.58, 0.68, 0.71, 0.34), true));
    let bolt_material = materials.add(flat_material(Color::srgb(0.82, 0.9, 1.), false));
    for index in 0..budget.clouds {
        let layer = index % 3;
        pooled_part(
            &mut commands,
            "Procedural weather cloud layer",
            &puff,
            &cloud_materials[layer],
            WeatherPart::Cloud { index, layer },
        );
    }
    pooled_part(
        &mut commands,
        "Original tapered storm funnel",
        &funnel,
        &funnel_material,
        WeatherPart::Funnel,
    );
    for index in 0..budget.strands {
        pooled_part(
            &mut commands,
            "Rotating funnel condensation",
            &puff,
            &strand_material,
            WeatherPart::Strand(index),
        );
    }
    for index in 0..budget.debris {
        pooled_part(
            &mut commands,
            "Harmless orbiting storm debris",
            &cube,
            &debris_materials[index % 2],
            WeatherPart::Debris(index),
        );
    }
    for index in 0..budget.dust {
        pooled_part(
            &mut commands,
            "Tornado ground dust skirt",
            &puff,
            &dust_material,
            WeatherPart::Dust(index),
        );
    }
    for column in 0..budget.columns {
        for drop in 0..budget.drops {
            pooled_part(
                &mut commands,
                "Reusable sheltered rain streak",
                &cube,
                &rain_material,
                WeatherPart::Rain { column, drop },
            );
        }
        pooled_part(
            &mut commands,
            "Reusable rain impact ring",
            &splash,
            &splash_material,
            WeatherPart::Splash(column),
        );
    }
    for index in 0..BOLT_SEGMENTS {
        pooled_part(
            &mut commands,
            "Pooled branching lightning segment",
            &cube,
            &bolt_material,
            WeatherPart::Bolt(index),
        );
    }
    commands.insert_resource(WeatherArt {
        budget,
        cloud_materials,
        funnel_material,
        strand_material,
        rain_material,
        splash_material,
        dust_material,
        columns: vec![RainColumn::default(); budget.columns],
        solid_candidates: Vec::with_capacity(solid_capacity),
        solid_scratch: Vec::with_capacity(solid_capacity),
        origin: Vec3::splat(f32::MAX),
        refresh_age: 1.,
        revision: 0,
        raining: false,
        motion_phase: state.elapsed / WEATHER_CYCLE_SECONDS * TAU,
        motion_revision: state.revision,
    });
}

/// A vertical support ray from the sky selects the *highest* hit. Sampling from
/// an eye downwards would find an indoor floor and incorrectly rain below its
/// roof. A small footprint also keeps slanted streaks clear of roof edges.
fn sky_support(point: Vec3, sky: f32, bottom: f32, solids: &[Aabb]) -> Option<f32> {
    if !point.is_finite() || !sky.is_finite() || !bottom.is_finite() || sky < bottom {
        return None;
    }
    solids
        .iter()
        .filter(|solid| {
            solid.max.y >= bottom
                && solid.max.y <= sky
                && point.x >= solid.min.x - 0.3
                && point.x <= solid.max.x + 0.3
                && point.z >= solid.min.z - 0.3
                && point.z <= solid.max.z + 0.3
        })
        .map(|solid| solid.max.y)
        .max_by(f32::total_cmp)
}

fn sheltered_at(eye: Vec3, solids: &[Aabb]) -> bool {
    !eye.is_finite()
        || !line_of_sight(
            eye + Vec3::Y * 0.03,
            Vec3::new(eye.x, eye.y.max(80.) + 40., eye.z),
            solids,
        )
}

#[cfg(test)]
fn roof_support(point: Vec3, sky: f32, bottom: f32, roofs: &[RoofSurface]) -> Option<f32> {
    roof_support_candidates(point, sky, bottom, roofs.iter())
}

fn column_offset(index: usize) -> Vec3 {
    let radius = (0.035 + hash(index as u32 * 31 + 9) * 0.965).sqrt() * RAIN_RADIUS;
    let angle = index as f32 * 2.399_963;
    Vec3::new(angle.cos() * radius, 0., angle.sin() * radius)
}

fn refresh_rain(
    art: &mut WeatherArt,
    eye: Vec3,
    state: &WeatherState,
    solids: &[Aabb],
    shelter: &WeatherShelter,
    dt: f32,
) {
    art.refresh_age = (art.refresh_age + finite(dt, 0.).clamp(0., 0.1)).min(1.);
    if unit(state.rain) <= 0.01 {
        if art.raining {
            for column in &mut art.columns {
                column.valid = false;
            }
            art.raining = false;
        }
        return;
    }
    let moved = art.origin.distance_squared(eye) >= 0.16;
    let changed_weather = art.revision != state.revision;
    // Collision snapshots are sampled at a bounded cadence. This avoids a
    // full solid-list scan on every render frame while keeping moving doors
    // and loose props visible to precipitation within 120 ms.
    if art.raining && !moved && !changed_weather && art.refresh_age < 0.12 {
        return;
    }
    let bottom = eye.y - 10.;
    let sky = (eye.y.max(80.) + 40.).max((eye.y + 9.).max(100.));
    let footprint = RAIN_RADIUS + 0.3;
    art.solid_scratch.clear();
    art.solid_scratch.extend(solids.iter().copied().filter(|solid| {
        solid.max.x >= eye.x - footprint
            && solid.min.x <= eye.x + footprint
            && solid.max.z >= eye.z - footprint
            && solid.min.z <= eye.z + footprint
            && solid.max.y >= bottom
            && solid.min.y <= sky
    }));
    std::mem::swap(&mut art.solid_candidates, &mut art.solid_scratch);
    let nearby_solids = &art.solid_candidates;
    let sheltered = shelter.is_sheltered(eye, nearby_solids);
    art.origin = eye;
    art.refresh_age = 0.;
    art.revision = state.revision;
    art.raining = true;
    for (index, column) in art.columns.iter_mut().enumerate() {
        let point = eye + column_offset(index);
        let top = eye.y + 9.;
        let lower = eye.y - 10.;
        let support = shelter.support_height(point, top.max(100.), lower, nearby_solids);
        *column = RainColumn {
            point,
            bottom: support.unwrap_or(lower) + 0.04,
            top,
            phase: column.phase,
            valid: !sheltered && support.is_some_and(|height| height < top - 0.4),
        };
    }
}

fn present_weather(
    lifecycle: WeatherLifecycle,
    time: Res<Time>,
    state: Res<WeatherState>,
    environment: WeatherEnvironment,
    cameras: Query<&Transform, (With<GameCamera>, Without<WeatherPart>)>,
    mut art: ResMut<WeatherArt>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut parts: Query<(&WeatherPart, &mut Transform, &mut Visibility), Without<GameCamera>>,
) {
    let WeatherLifecycle { options, session } = lifecycle;
    let WeatherEnvironment {
        clock,
        collision,
        shelter,
    } = environment;
    let eye = cameras
        .single()
        .map_or(Vec3::ZERO, |camera| camera.translation);
    if !eye.is_finite() {
        return;
    }
    refresh_rain(
        &mut art,
        eye,
        &state,
        &collision.solids,
        &shelter,
        time.delta_secs(),
    );
    let active = !session.paused && !session.in_scene && session.outcome == Outcome::Exploring;
    let motion_rate = if options.reduced_motion { 0.12 } else { 1. };
    if art.motion_revision != state.revision {
        art.motion_revision = state.revision;
        art.motion_phase = state.elapsed / WEATHER_CYCLE_SECONDS * TAU * motion_rate;
    } else if active {
        let dt = finite(time.delta_secs(), 0.).clamp(0., 0.1);
        art.motion_phase = (art.motion_phase
            + dt / WEATHER_CYCLE_SECONDS * TAU * motion_rate)
            .rem_euclid(TAU);
    }
    if active && unit(state.rain) > 0.01 {
        let dt = finite(time.delta_secs(), 0.).clamp(0., 0.1);
        let speed = 11. + unit(state.rain) * 6.;
        for column in art.columns.iter_mut().filter(|column| column.valid) {
            let height = (column.top - column.bottom).max(0.4);
            column.phase = (column.phase + dt * speed / height).fract();
        }
    }
    let daylight = ((clock.hour - 6.) / 24. * TAU).sin().max(0.);
    let cloud = unit(state.cloud_cover);
    let rain = unit(state.rain);
    let tornado = unit(state.tornado);
    let motion = art.motion_phase;
    let flash = if options.reduced_motion
        || session.paused
        || session.in_scene
        || session.outcome != Outcome::Exploring
    {
        0.
    } else {
        state.lightning
    };
    for (layer, handle) in art.cloud_materials.iter().enumerate() {
        if let Some(mut material) = materials.get_mut(handle) {
            let shade =
                (0.34 + daylight * 0.4) * (1. - cloud * 0.71) + layer as f32 * 0.025 + flash * 0.04;
            let color = Color::srgba(
                shade * 0.94,
                shade,
                shade * 1.04,
                (cloud * 1.4 - layer as f32 * 0.12).clamp(0., 0.94),
            );
            if material.base_color != color {
                material.base_color = color;
            }
        }
    }
    for (handle, alpha, color) in [
        (&art.funnel_material, 1., Vec3::new(0.2, 0.225, 0.23)),
        (&art.strand_material, 0.55, Vec3::new(0.3, 0.325, 0.32)),
        (&art.dust_material, 0.34, Vec3::new(0.3, 0.28, 0.23)),
        (&art.rain_material, 0.46 * rain, Vec3::new(0.58, 0.71, 0.77)),
        (
            &art.splash_material,
            0.4 * rain,
            Vec3::new(0.59, 0.69, 0.72),
        ),
    ] {
        if let Some(mut material) = materials.get_mut(handle) {
            let shade = color * (0.65 + daylight * 0.35);
            let base_color = Color::srgba(shade.x, shade.y, shade.z, alpha);
            if material.base_color != base_color {
                material.base_color = base_color;
            }
        }
    }
    for (part, mut transform, mut visibility) in &mut parts {
        match *part {
            WeatherPart::Cloud { index, layer } => {
                let cluster = index / 3;
                let a = cluster as f32 * 2.399_963 + layer as f32 * 0.45;
                let radius = 22. + hash(cluster as u32 * 13 + layer as u32) * 78.;
                let density = ease((cloud - layer as f32 * 0.12) * 1.5);
                if density <= 0.01 {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                }
                let drift = Vec3::new((motion + a).sin() * 9., 0., (motion + a).cos() * 6.);
                let target = Transform::from_translation(
                    Vec3::new(
                        a.cos() * radius - 12.,
                        48. + layer as f32 * 9.,
                        a.sin() * radius - 18.,
                    ) + drift,
                )
                .with_scale(
                    Vec3::new(
                        17. + hash(index as u32) * 13.,
                        2.8 + layer as f32 * 0.6,
                        10. + hash(index as u32 + 7) * 12.,
                    ) * density,
                );
                transform.set_if_neq(target);
                visibility.set_if_neq(Visibility::Inherited);
            }
            WeatherPart::Funnel => {
                if tornado <= 0.015 {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                }
                let target = Transform::from_translation(TORNADO_CENTER)
                    .with_rotation(Quat::from_rotation_y(motion * 28.))
                    .with_scale(Vec3::new(tornado, 0.2 + tornado * 0.8, tornado));
                transform.set_if_neq(target);
                visibility.set_if_neq(Visibility::Inherited);
            }
            WeatherPart::Strand(index) => {
                if tornado <= 0.025 {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                }
                let t = (index as f32 + 0.5) / art.budget.strands as f32;
                let y = 0.5 + t * (FUNNEL_HEIGHT - 1.);
                let angle = index as f32 * 2.4 + motion * (28. + index as f32 % 4.);
                let radius = funnel_radius(t) * tornado;
                let target = Transform::from_translation(
                    TORNADO_CENTER
                        + Vec3::new(
                            angle.cos() * radius,
                            y * (0.2 + 0.8 * tornado),
                            angle.sin() * radius,
                        ),
                )
                .with_rotation(Quat::from_rotation_y(-angle))
                .with_scale(Vec3::new(0.7 + t * 1.8, 0.8 + t * 0.9, 0.55 + t * 1.3) * tornado);
                transform.set_if_neq(target);
                visibility.set_if_neq(Visibility::Inherited);
            }
            WeatherPart::Debris(index) => {
                if tornado <= 0.04 {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                }
                let seed = hash(index as u32 + 190);
                let angle = index as f32 * 2.399_963 + motion * (40. + index as f32);
                let radius = (2.2 + seed * 7.) * tornado;
                let y = 0.5 + ((motion * 5. + seed * TAU).sin() * 0.5 + 0.5) * (2. + seed * 11.);
                let target = Transform::from_translation(
                    TORNADO_CENTER
                        + Vec3::new(angle.cos() * radius, y * tornado, angle.sin() * radius),
                )
                .with_rotation(Quat::from_euler(
                    EulerRot::XYZ,
                    angle * 1.3,
                    angle,
                    seed * TAU,
                ))
                .with_scale(Vec3::new(0.15 + seed * 0.4, 0.06, 0.12 + seed * 0.22) * tornado);
                transform.set_if_neq(target);
                visibility.set_if_neq(Visibility::Inherited);
            }
            WeatherPart::Dust(index) => {
                if tornado <= 0.025 {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                }
                let angle = index as f32 * TAU / art.budget.dust as f32 + motion * 22.;
                let radius = (3.1 + hash(index as u32) * 3.3) * tornado;
                let target = Transform::from_translation(
                    TORNADO_CENTER + Vec3::new(angle.cos() * radius, 0.35, angle.sin() * radius),
                )
                .with_rotation(Quat::from_rotation_y(-angle))
                .with_scale(Vec3::new(2.7, 0.48, 1.35) * tornado);
                transform.set_if_neq(target);
                visibility.set_if_neq(Visibility::Inherited);
            }
            WeatherPart::Rain { column, drop } => {
                let field = art.columns[column];
                let fill = (rain * art.budget.drops as f32).ceil() as usize;
                if rain <= 0.01 || !field.valid || drop >= fill {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                }
                let height = (field.top - field.bottom).max(0.4);
                let progress = (field.phase
                    + hash(column as u32 * 41 + 8)
                    + drop as f32 / art.budget.drops as f32)
                    .fract();
                let length = if options.reduced_motion {
                    0.22
                } else {
                    0.48 + rain * 0.34
                };
                let y = field.top - progress * height;
                let wind = state.gust_at(field.point) * 0.018;
                let bottom = Vec3::new(field.point.x, y.max(field.bottom), field.point.z);
                let top = bottom
                    + Vec3::new(-wind.x, length.min(field.top - bottom.y).max(0.01), -wind.z);
                transform.set_if_neq(beam_transform(bottom, top, 0.012 + rain * 0.006));
                visibility.set_if_neq(Visibility::Inherited);
            }
            WeatherPart::Splash(column) => {
                let field = art.columns[column];
                let progress = (field.phase + hash(column as u32 * 41 + 8)).fract();
                if rain <= 0.1 || !field.valid || progress >= 0.24 {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                }
                let size = 0.035 + progress * 0.9;
                let target = Transform::from_translation(Vec3::new(
                    field.point.x,
                    field.bottom,
                    field.point.z,
                ))
                .with_scale(Vec3::new(size, 1., size));
                transform.set_if_neq(target);
                visibility.set_if_neq(Visibility::Inherited);
            }
            WeatherPart::Bolt(index) => {
                if flash <= 0.025 {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                }
                let (from, to) = bolt_segment(index, state.strike_sequence, state.strike_position);
                transform.set_if_neq(beam_transform(
                    from,
                    to,
                    if index < 14 { 0.065 } else { 0.035 },
                ));
                visibility.set_if_neq(Visibility::Inherited);
            }
        }
    }
}

fn beam_transform(from: Vec3, to: Vec3, width: f32) -> Transform {
    let delta = to - from;
    Transform::from_translation((from + to) * 0.5)
        .with_rotation(Quat::from_rotation_arc(Vec3::Y, delta.normalize_or_zero()))
        .with_scale(Vec3::new(width, delta.length().max(0.001), width))
}

fn strike_position(sequence: u32) -> Vec3 {
    TORNADO_CENTER
        + Vec3::new(
            -9. - hash(sequence) * 15.,
            0.15,
            (hash(sequence.wrapping_add(77)) - 0.5) * 18.,
        )
}
fn bolt_node(node: usize, sequence: u32, ground: Vec3) -> Vec3 {
    let t = node as f32 / 14.;
    let jitter = if node == 14 { 0. } else { 1. };
    ground
        + Vec3::new(
            (1. - t) * 6. + (hash(sequence.wrapping_add(node as u32 * 71)) - 0.5) * 3. * jitter,
            (1. - t) * 49.,
            (hash(sequence.wrapping_add(node as u32 * 19 + 90)) - 0.5) * 2.6 * jitter,
        )
}
fn bolt_segment(index: usize, sequence: u32, ground: Vec3) -> (Vec3, Vec3) {
    if index < 14 {
        return (
            bolt_node(index, sequence, ground),
            bolt_node(index + 1, sequence, ground),
        );
    }
    let branch = (index - 14) / 4;
    let segment = (index - 14) % 4;
    let root = bolt_node(4 + branch * 3, sequence, ground);
    let direction = Vec3::new(if branch.is_multiple_of(2) { -8. } else { 9. }, -11., 3.);
    let point = |node: usize| {
        root + direction * (node as f32 / 4.)
            + Vec3::X
                * if node == 0 {
                    0.
                } else {
                    (hash(sequence.wrapping_add((branch * 39 + node * 13) as u32)) - 0.5) * 1.8
                }
    };
    (point(segment), point(segment + 1))
}

fn funnel_radius(t: f32) -> f32 {
    0.42 + t.powf(1.45) * 8.2
}

fn funnel_mesh() -> Mesh {
    let mut positions = Vec::<[f32; 3]>::with_capacity(20 * 24 * 6);
    let mut normals = Vec::<[f32; 3]>::with_capacity(20 * 24 * 6);
    let mut colors = Vec::<[f32; 4]>::with_capacity(20 * 24 * 6);
    for row in 0..20 {
        for side in 0..24 {
            for (r, s) in [
                (row, side),
                (row + 1, side),
                (row + 1, side + 1),
                (row, side),
                (row + 1, side + 1),
                (row, side + 1),
            ] {
                let t = r as f32 / 20.;
                let a = s as f32 / 24. * TAU;
                let ripple = (a * 3. + t * 19.).sin() * 0.075 + (a * 7. - t * 25.).cos() * 0.04;
                let radius = funnel_radius(t) * (1. + ripple);
                positions.push([
                    a.cos() * radius + (t * 5.).sin() * t * 1.4,
                    t * FUNNEL_HEIGHT,
                    a.sin() * radius,
                ]);
                normals.push(Vec3::new(a.cos(), -0.18, a.sin()).normalize().to_array());
                let shade = 0.78 + 0.18 * (a * 3. + t * 20.).sin();
                colors.push([shade, shade, shade, 1.]);
            }
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

fn splash_mesh() -> Mesh {
    let mut positions = Vec::<[f32; 3]>::with_capacity(16 * 6);
    for side in 0..16 {
        for (step, radius) in [
            (side, 0.76),
            (side + 1, 0.76),
            (side + 1, 1.),
            (side, 0.76),
            (side + 1, 1.),
            (side, 1.),
        ] {
            let angle = step as f32 / 16. * TAU;
            positions.push([angle.cos() * radius, 0., angle.sin() * radius]);
        }
    }
    let normals = vec![[0., 1., 0.]; positions.len()];
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weather_app(mode: WeatherMode, low_graphics: bool) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(0.05),
            ))
            .insert_resource(LaunchOptions {
                weather: mode,
                low_graphics,
                ..default()
            })
            .init_resource::<Session>()
            .init_resource::<crate::atmosphere::WorldClock>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(CollisionWorld {
                solids: vec![Aabb::from_center(
                    Vec3::new(0., -0.2, 0.),
                    Vec3::new(200., 0.4, 200.),
                )],
                ..default()
            })
            .add_message::<SoundCue>()
            .add_plugins(WeatherPlugin);
        app.world_mut()
            .spawn((GameCamera, Transform::from_xyz(-22., 5., -16.)));
        app.update();
        app
    }

    #[test]
    fn dynamic_cycle_orders_clouds_rain_storm_tornado_and_recovery() {
        assert_eq!(dynamic_sample(20.), [0.; 4]);
        let overcast = dynamic_sample(66.);
        assert!(overcast[0] > 0.8 && overcast[1] == 0.);
        let rain = dynamic_sample(104.);
        assert!(rain[1] > 0.6 && rain[2] < 0.62 && rain[3] == 0.);
        let storm = dynamic_sample(140.);
        assert!(storm[1] > 0.9 && storm[2] > 0.7 && storm[3] == 0.);
        assert_eq!(dynamic_sample(190.)[3], 1.);
        assert_eq!(dynamic_sample(228.)[3], 0.);
        assert_eq!(dynamic_sample(262.)[1], 0.);
        assert_eq!(dynamic_sample(300.), [0.; 4]);
        for step in 1..30_000 {
            let a = dynamic_sample((step - 1) as f32 * 0.01);
            let b = dynamic_sample(step as f32 * 0.01);
            assert!(a.into_iter().zip(b).all(|(a, b)| (a - b).abs() < 0.002));
        }
    }

    #[test]
    fn diagnostics_are_stably_clear_but_explicit_modes_start_immediately() {
        let mut state = WeatherState::default();
        state.reset(WeatherMode::Dynamic, true, 1);
        let original = state.snapshot();
        for _ in 0..10_000 {
            state.advance(0.1, false, false, Vec3::ZERO);
        }
        assert_eq!(state.snapshot(), original);
        for mode in [WeatherMode::Rain, WeatherMode::Storm, WeatherMode::Tornado] {
            state.reset(mode, true, 1);
            assert!(state.rain > 0.6 && state.cloud_cover > 0.8);
            assert_eq!(state.tornado == 1., mode == WeatherMode::Tornado);
        }
        assert!("unknown".parse::<WeatherMode>().is_err());
        assert_eq!(
            "dynamic".parse::<WeatherMode>().unwrap(),
            WeatherMode::default()
        );
    }

    #[test]
    fn freeze_reset_and_restore_do_not_replay_transient_weather() {
        let mut state = WeatherState::default();
        state.reset(WeatherMode::Tornado, false, 2);
        state.advance(0.1, false, false, Vec3::ZERO);
        let saved = state.snapshot();
        for _ in 0..100 {
            assert!(state.advance(20., true, false, Vec3::ZERO).is_none());
        }
        assert_eq!(saved, state.snapshot());
        let serialized = serde_json::to_string(&saved).unwrap();
        let decoded: WeatherSnapshot = serde_json::from_str(&serialized).unwrap();
        assert_eq!(saved, decoded);
        state.restore(&decoded, 9);
        assert_eq!(state.snapshot(), decoded);
        assert_eq!(state.attempt, Some(9));
        assert!(state.thunder.is_none() && state.lightning == 0.);
        state.reset(WeatherMode::Dynamic, false, 10);
        assert_eq!(state.elapsed, 0.);
        assert_eq!(state.rain, 0.);
        assert!(WeatherSnapshot::default().validate().is_ok());
    }

    #[test]
    fn session_pause_scene_and_both_results_freeze_then_new_attempt_resets() {
        let mut app = weather_app(WeatherMode::Storm, false);
        app.world_mut().resource_mut::<WeatherState>().strike_in = 0.;
        app.update();
        let saved = app.world().resource::<WeatherState>().snapshot();
        let pending = app
            .world()
            .resource::<WeatherState>()
            .thunder
            .unwrap()
            .remaining;
        for reason in 0..4 {
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                session.paused = reason == 0;
                session.in_scene = reason == 1;
                session.outcome = match reason {
                    2 => Outcome::Caught,
                    3 => Outcome::Escaped,
                    _ => Outcome::Exploring,
                };
            }
            for _ in 0..5 {
                app.update();
            }
            let state = app.world().resource::<WeatherState>();
            assert_eq!(state.snapshot(), saved);
            assert_eq!(state.thunder.unwrap().remaining, pending);
        }
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.attempts = 2;
            session.paused = false;
            session.in_scene = false;
            session.outcome = Outcome::Exploring;
        }
        app.update();
        let state = app.world().resource::<WeatherState>();
        assert_eq!(state.attempt, Some(2));
        assert_eq!(state.strike_sequence, 0);
        assert!(state.elapsed <= 0.1 && state.lightning == 0. && state.thunder.is_none());
        assert!(state.rain > 0.9);
        // A loaded attempt is bound, rather than mistaken for another retry.
        app.world_mut().resource_mut::<Session>().attempts = 9;
        app.world_mut()
            .resource_mut::<WeatherState>()
            .restore(&saved, 9);
        app.update();
        let state = app.world().resource::<WeatherState>();
        assert_eq!(state.attempt, Some(9));
        assert!(state.elapsed > saved.elapsed);
        assert!(state.thunder.is_none() && state.lightning == 0.);
    }

    #[test]
    fn invalid_snapshots_and_gust_inputs_cannot_introduce_nonfinite_values() {
        let mut state = WeatherState::default();
        state.reset(WeatherMode::Tornado, false, 1);
        let before = state.snapshot();
        for value in [f32::NAN, f32::INFINITY, -1., 2.] {
            let mut snapshot = before.clone();
            snapshot.rain = value;
            assert!(snapshot.validate().is_err());
            state.restore(&snapshot, 2);
            assert_eq!(state.snapshot(), before);
        }
        for position in [
            TORNADO_CENTER,
            TORNADO_CENTER + Vec3::X * 0.001,
            Vec3::ZERO,
            Vec3::splat(f32::MAX),
            Vec3::splat(f32::NAN),
        ] {
            let gust = state.gust_at(position);
            assert!(gust.is_finite() && gust.length() <= MAX_GUST + 0.0001);
        }
        state.wind = f32::NAN;
        state.tornado = f32::INFINITY;
        assert!(state.gust_at(TORNADO_CENTER).is_finite());
        for dt in [f32::NAN, f32::INFINITY, -3., 60.] {
            state.advance(dt, false, false, Vec3::ZERO);
            assert!(state.elapsed.is_finite() && state.elapsed <= 0.1);
        }
    }

    #[test]
    fn sky_support_stops_rain_above_roofs_and_allows_exposed_rooftops() {
        let ground = Aabb::from_center(Vec3::new(0., -0.2, 0.), Vec3::new(100., 0.4, 100.));
        let roof = Aabb::from_center(Vec3::new(0., 4., 0.), Vec3::new(8., 0.3, 8.));
        let solids = [ground, roof];
        assert!(sheltered_at(Vec3::new(0., 1.65, 0.), &solids));
        assert!(!sheltered_at(Vec3::new(0., 5.8, 0.), &solids));
        assert!(!sheltered_at(Vec3::new(10., 1.65, 0.), &solids));
        assert_eq!(sky_support(Vec3::ZERO, 100., -1., &solids), Some(4.15));
        assert_eq!(sky_support(Vec3::X * 10., 100., -1., &solids), Some(0.));
        assert!(sheltered_at(Vec3::new(10., -4., 0.), &solids));
        let opening = [
            ground,
            Aabb::from_center(Vec3::new(-3., 4., 0.), Vec3::new(2., 0.3, 8.)),
            Aabb::from_center(Vec3::new(3., 4., 0.), Vec3::new(2., 0.3, 8.)),
        ];
        assert!(!sheltered_at(Vec3::Y * 1.65, &opening));
    }

    #[test]
    fn rotated_decorative_roofs_and_authored_porch_also_shelter_rain() {
        let transform = Transform::from_xyz(0., 4., 0.)
            .with_rotation(Quat::from_rotation_z(0.25))
            .with_scale(Vec3::new(8., 0.24, 6.));
        let roofs = [RoofSurface::from_transform(&transform)];
        let left = roof_support(Vec3::new(-2., 1.65, 0.), 100., 1.68, &roofs).unwrap();
        let right = roof_support(Vec3::new(2., 1.65, 0.), 100., 1.68, &roofs).unwrap();
        assert!(right > left && left > 3.);
        assert!(roof_support(Vec3::new(0., 6., 0.), 100., 6.03, &roofs).is_none());
        assert!(roof_support(Vec3::new(10., 1.65, 0.), 100., 1.68, &roofs).is_none());
        let plan = HousePlan::default();
        let roofs = roof_surfaces(&plan);
        let porch = Vec3::new(0., 1.65, 10.3);
        assert!(roof_support(porch, 100., porch.y + 0.03, &roofs).unwrap() > 3.);
    }

    #[test]
    fn hearing_mask_follows_listener_roofs_and_exposed_rooftops() {
        let state = WeatherState {
            rain: 1.,
            wind: 1.,
            ..default()
        };
        let ear = Vec3::Y * 1.65;
        let roof = Aabb::from_center(Vec3::Y * 4., Vec3::new(8., 0.3, 6.));
        let outdoor = state.hearing_mask_at(ear, &[], None);
        let covered = state.hearing_mask_at(ear, &[roof], None);
        assert_eq!(outdoor, 0.75);
        assert!((covered - 0.15).abs() < 0.0001);
        assert_eq!(state.hearing_mask_at(Vec3::Y * 5.8, &[roof], None), outdoor);
        let slopes = WeatherShelter {
            roofs: vec![RoofSurface::from_transform(
                &Transform::from_xyz(0., 4., 0.)
                    .with_rotation(Quat::from_rotation_z(0.25))
                    .with_scale(Vec3::new(8., 0.24, 6.)),
            )],
        };
        assert_eq!(state.hearing_mask_at(ear, &[], Some(&slopes)), covered);
        assert_eq!(
            state.hearing_mask_at(Vec3::new(10., 1.65, 0.), &[], Some(&slopes)),
            outdoor
        );
        let plan = HousePlan::default();
        let shelter = WeatherShelter::from_plan(&plan);
        assert_eq!(
            state.hearing_mask_at(Vec3::new(0., 1.65, 10.3), &plan.colliders, Some(&shelter)),
            covered,
            "the render-only porch roof also protects the listener"
        );
    }

    #[test]
    fn sheltered_listener_hears_ordinary_noise_while_storm_does_not_reveal_its_source() {
        use crate::ai::{AlertState, Neighbor};

        let state = WeatherState {
            rain: 1.,
            wind: 1.,
            ..default()
        };
        let noise = Vec3::X * 10.;
        let roof = Aabb::from_center(Vec3::Y * 4., Vec3::new(30., 0.3, 6.));
        let mut neighbor = Neighbor::default();
        neighbor.body.pos = Vec3::ZERO;
        let initial_target = neighbor.target;
        neighbor.set_hearing_mask(state.hearing_mask_at(neighbor.body.eye(), &[], None));
        assert_eq!(
            neighbor.target, initial_target,
            "weather supplies no target"
        );
        neighbor.hear(noise, 14., &[]);
        assert_eq!(neighbor.state, AlertState::Patrol);
        assert_eq!(neighbor.target, initial_target);

        neighbor.set_hearing_mask(state.hearing_mask_at(neighbor.body.eye(), &[roof], None));
        neighbor.hear(noise, 14., &[roof]);
        assert_eq!(neighbor.state, AlertState::Investigate);
        assert_eq!(neighbor.target, noise);

        neighbor.reset(None);
        neighbor.body.pos = Vec3::ZERO;
        neighbor.set_hearing_mask(state.hearing_mask_at(neighbor.body.eye(), &[], None));
        neighbor.hear(noise, 26., &[]);
        assert_eq!(neighbor.target, noise, "loud glass still carries outdoors");

        neighbor.reset(None);
        neighbor.body.pos = Vec3::ZERO;
        let wall = Aabb::from_center(Vec3::new(5., 1.5, 0.), Vec3::new(0.2, 5., 8.));
        neighbor.set_hearing_mask(state.hearing_mask_at(neighbor.body.eye(), &[wall], None));
        neighbor.hear(noise, 26., &[wall]);
        assert_eq!(neighbor.state, AlertState::Patrol, "walls still attenuate");
    }

    #[test]
    fn hearing_mask_is_finite_bounded_and_clear_weather_stays_clear() {
        let mut state = WeatherState::default();
        let ear = Vec3::Y * 1.65;
        let roof = Aabb::from_center(Vec3::Y * 4., Vec3::new(8., 0.3, 6.));
        assert_eq!(state.hearing_mask_at(ear, &[roof], None), 0.);
        for strength in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -2., 0., 0.5, 2.] {
            state.rain = strength;
            state.wind = strength;
            for solids in [&[][..], &[roof][..]] {
                let mask = state.hearing_mask_at(ear, solids, None);
                assert!(mask.is_finite() && (0.0..=0.75).contains(&mask));
            }
        }
        for invalid in [Vec3::NAN, Vec3::INFINITY, Vec3::splat(100_001.)] {
            assert_eq!(state.hearing_mask_at(invalid, &[], None), 0.);
        }
    }

    #[test]
    fn pooled_precipitation_hides_under_a_roof_and_returns_above_its_surface() {
        let mut app = weather_app(WeatherMode::Rain, false);
        let roof = Aabb::from_center(Vec3::new(0., 7., 0.), Vec3::new(200., 0.3, 200.));
        app.world_mut()
            .resource_mut::<CollisionWorld>()
            .solids
            .push(roof);
        app.update();
        {
            let world = app.world_mut();
            let mut query = world.query::<(&WeatherPart, &Visibility)>();
            assert!(query.iter(world).all(|(part, visibility)| {
                !matches!(part, WeatherPart::Rain { .. } | WeatherPart::Splash(_))
                    || *visibility == Visibility::Hidden
            }));
        }
        {
            let world = app.world_mut();
            let mut query = world.query_filtered::<&mut Transform, With<GameCamera>>();
            query.single_mut(world).unwrap().translation.y = 9.;
        }
        app.update();
        let world = app.world_mut();
        assert!(
            world
                .resource::<WeatherArt>()
                .columns
                .iter()
                .all(|column| { column.valid && column.bottom > roof.max.y })
        );
        let mut query = world.query::<(&WeatherPart, &Visibility, &Transform)>();
        assert!(query.iter(world).any(|(part, visibility, transform)| {
            matches!(part, WeatherPart::Rain { .. })
                && *visibility == Visibility::Inherited
                && transform.translation.y > roof.max.y
        }));
    }

    #[test]
    fn thunder_uses_distance_delay_and_one_bounded_nonstrobing_flash() {
        let mut state = WeatherState::default();
        state.reset(WeatherMode::Storm, false, 1);
        state.strike_in = 0.;
        let listener = TORNADO_CENTER + Vec3::X * 100.;
        assert!(state.advance(0.01, false, false, listener).is_none());
        let delay = state.thunder.unwrap().remaining;
        assert!((delay - listener.distance(state.strike_position) / SOUND_SPEED).abs() < 0.001);
        let mut flashes = 0;
        let mut cues = 0;
        let mut previous = 0.;
        for _ in 0..100 {
            if state.lightning > previous {
                flashes += 1;
            }
            previous = state.lightning;
            cues += usize::from(state.advance(0.01, false, false, listener).is_some());
        }
        assert_eq!(flashes, 1);
        assert_eq!(cues, 1);
        assert_eq!(state.lightning, 0.);
        state.strike_in = 0.;
        state.advance(0.1, false, true, listener);
        assert_eq!(state.lightning, 0.);
        assert!(state.thunder.is_some());
    }

    #[test]
    fn pooled_entities_and_assets_do_not_grow_during_storms_or_retries() {
        for (low, expected) in [(false, 471), (true, 207)] {
            let mut app = weather_app(WeatherMode::Tornado, low);
            assert_eq!(Budget::new(low).entities(), expected);
            for frame in 0..300 {
                if frame % 60 == 0 {
                    app.world_mut().resource_mut::<Session>().attempts += 1;
                }
                app.update();
            }
            let world = app.world_mut();
            let mut query = world.query::<(&WeatherPart, &Transform)>();
            assert_eq!(query.iter(world).count(), expected);
            assert!(query.iter(world).all(|(_, transform)| {
                transform.translation.is_finite()
                    && transform.rotation.is_finite()
                    && transform.scale.is_finite()
            }));
            assert_eq!(world.resource::<Assets<Mesh>>().len(), 4);
            assert_eq!(world.resource::<Assets<StandardMaterial>>().len(), 11);
        }
    }

    #[test]
    fn procedural_geometry_and_branch_segments_stay_finite() {
        assert_eq!(funnel_mesh().count_vertices(), 20 * 24 * 6);
        assert_eq!(splash_mesh().count_vertices(), 16 * 6);
        for index in 0..BOLT_SEGMENTS {
            let (from, to) = bolt_segment(index, u32::MAX, TORNADO_CENTER);
            let transform = beam_transform(from, to, 0.05);
            assert!(transform.translation.is_finite() && transform.rotation.is_finite());
            assert!(transform.scale.is_finite() && transform.scale.y > 0.);
        }
    }
}
