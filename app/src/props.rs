//! Reusable household interactions. Authored pieces become stateful render hierarchies;
//! decorative animation never changes the player's collision controller.
use crate::{
    ai::Neighbor,
    audio::SoundCue,
    game::{
        Art, GameSet, InteractionSet, Outcome, Session, can_interact, install_interactions,
        take_use_input,
    },
    player::Player,
    world::{CollisionWorld, FLOOR_Y, Paint, Piece, STOREY, Shape},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use std::collections::{BTreeMap, BTreeSet, HashMap};

const MAX_PROP_DT: f32 = 0.05;
const SHOWER_OUTLET: Vec3 = Vec3::new(-0.6, 1.1, -0.15);
const SINK_OUTLET: Vec3 = Vec3::new(0., 0.49, -0.05);
const KETTLE_OUTLET: Vec3 = Vec3::new(0.4, 0.24, 0.);
const FLOW_EPSILON: f32 = 0.008;

/// Persistent commands only: animation, pressure and temporary ringing are rebuilt on load.
/// `id` is the piece's index in the authored HousePlan, never an ECS entity ID.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PropSnapshot {
    pub id: usize,
    pub active: bool,
    pub dial: u8,
}

pub fn capture_props(world: &mut World) -> Vec<PropSnapshot> {
    let mut props = world.query::<&InteractiveProp>();
    let mut snapshots: Vec<_> = props
        .iter(world)
        .filter(|prop| !prop.kind.transient())
        .map(|prop| PropSnapshot {
            id: prop.id,
            active: prop.active,
            dial: prop.dial,
        })
        .collect();
    snapshots.sort_unstable_by_key(|snapshot| snapshot.id);
    snapshots
}

/// Read-only validation, suitable for the parent's preflight before any load mutations.
/// Missing entries are valid: older saves reset those fixtures to startup defaults.
pub fn validate_props(world: &mut World, snapshots: &[PropSnapshot]) -> Result<(), String> {
    let mut props = world.query::<&InteractiveProp>();
    let mut known = BTreeMap::new();
    for prop in props.iter(world) {
        if known.insert(prop.id, prop.kind).is_some() {
            return Err(format!("Duplicate authored fixture id {}.", prop.id));
        }
    }
    let mut seen = BTreeSet::new();
    for snapshot in snapshots {
        if !seen.insert(snapshot.id) {
            return Err(format!("Duplicate saved fixture id {}.", snapshot.id));
        }
        let Some(kind) = known.get(&snapshot.id) else {
            return Err(format!("Unknown saved fixture id {}.", snapshot.id));
        };
        if snapshot.dial > 2 || (*kind != PropKind::Dial && snapshot.dial != 0) {
            return Err(format!("Invalid dial value for fixture {}.", snapshot.id));
        }
    }
    Ok(())
}

/// Validate the entire input first, then reset/apply all fixtures and their presentation.
/// Binding the supplied attempt prevents the animation system from discarding a load.
pub fn restore_props(
    world: &mut World,
    snapshots: &[PropSnapshot],
    attempt: u32,
) -> Result<(), String> {
    validate_props(world, snapshots)?;
    let saved: BTreeMap<_, _> = snapshots
        .iter()
        .map(|snapshot| (snapshot.id, snapshot))
        .collect();
    let reduced = world
        .get_resource::<crate::LaunchOptions>()
        .is_some_and(|options| options.reduced_motion);
    let mut props = world.query::<(Entity, &mut InteractiveProp, Option<&mut Transform>)>();
    // The temporary copy is confined to a load, never the animation loop.
    let mut restored = HashMap::new();
    for (entity, mut prop, transform) in props.iter_mut(world) {
        prop.reset(attempt);
        if let Some(snapshot) = saved.get(&prop.id) {
            prop.active = snapshot.active && !prop.kind.transient();
            prop.dial = snapshot.dial;
            prop.settle();
        }
        prop.noise_in = 1.2;
        if let Some(mut transform) = transform {
            *transform = root_transform(&prop, reduced);
        }
        restored.insert(entity, prop.clone());
    }
    let mut parts = world.query::<(
        &mut PropPart,
        &mut Transform,
        &mut Visibility,
        Option<&mut PointLight>,
    )>();
    for (mut part, mut transform, mut visibility, light) in parts.iter_mut(world) {
        let Some(prop) = restored.get(&part.owner) else {
            continue;
        };
        part.reset(prop);
        let (pose, shown) = part_pose(&part, prop, reduced);
        *transform = pose;
        *visibility = shown;
        if let Some(mut light) = light {
            light.intensity = 750. * prop.amount;
        }
    }
    if world.contains_resource::<Assets<StandardMaterial>>() {
        world.resource_scope(|world, mut materials: Mut<Assets<StandardMaterial>>| {
            let mut finishes = world.query::<(&InteractiveProp, &FixtureMaterial)>();
            for (prop, finish) in finishes.iter(world) {
                update_finish(&mut materials, prop, finish);
            }
        });
    }
    Ok(())
}

pub struct PropsPlugin;
impl Plugin for PropsPlugin {
    fn build(&self, app: &mut App) {
        install_interactions(app);
        app.add_systems(
            Startup,
            (stage_showcase, prepare_finishes)
                .chain()
                .after(GameSet::Setup),
        )
        .add_systems(Update, interact_props.in_set(InteractionSet::Props))
        .add_systems(
            Update,
            animate_props
                .after(GameSet::Interact)
                .before(GameSet::Presentation),
        );
    }
}

fn stage_showcase(
    options: Option<Res<crate::LaunchOptions>>,
    mut props: Query<&mut InteractiveProp>,
) {
    if options.is_some_and(|o| o.showcase) {
        for mut prop in &mut props {
            prop.active = true;
            prop.dial = u8::from(prop.kind == PropKind::Dial);
            prop.settle();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Television,
    Telephone,
    Lamp,
    Drawer,
    Wardrobe,
    Book,
    Apple,
    Painting,
    Sink,
    Shower,
    Kettle,
    Mailbox,
    Doorbell,
    Dial,
}
impl PropKind {
    pub fn from_piece(name: &str) -> Option<Self> {
        Some(match name {
            "CRT screen" => Self::Television,
            "Telephone" => Self::Telephone,
            "Lamp shade" => Self::Lamp,
            "Drawer pull" | "Dresser drawer" => Self::Drawer,
            "Wardrobe doors" => Self::Wardrobe,
            "Book" => Self::Book,
            "Apple" => Self::Apple,
            "Crooked painting frame" => Self::Painting,
            "Sink" => Self::Sink,
            "Shower valve" => Self::Shower,
            "Red kettle" => Self::Kettle,
            "Mailbox flag" => Self::Mailbox,
            "Porch doorbell" => Self::Doorbell,
            "Signal dial" => Self::Dial,
            _ => return None,
        })
    }
    fn label(self, on: bool) -> &'static str {
        match (self, on) {
            (Self::Television, false) => "Turn on TV / create a distraction",
            (Self::Television, true) => "Turn off TV",
            (Self::Telephone, _) => "Ring telephone / create a distraction",
            (Self::Lamp, false) => "Turn on lamp",
            (Self::Lamp, true) => "Turn off lamp",
            (Self::Drawer, false) => "Open drawer",
            (Self::Drawer, true) => "Close drawer",
            (Self::Wardrobe, false) => "Open cupboard / inspect note",
            (Self::Wardrobe, true) => "Close cupboard",
            (Self::Book, false) => "Open book / read clue",
            (Self::Book, true) => "Close book",
            (Self::Apple, _) => "Nudge apple",
            (Self::Painting, false) => "Tilt painting / inspect clue",
            (Self::Painting, true) => "Straighten painting",
            (Self::Sink, false) => "Turn on tap",
            (Self::Sink, true) => "Turn off tap",
            (Self::Shower, false) => "Turn shower ON",
            (Self::Shower, true) => "Turn shower OFF",
            (Self::Kettle, false) => "Open kettle spout / release steam",
            (Self::Kettle, true) => "Close kettle spout",
            (Self::Mailbox, false) => "Lower mailbox flag / read letter",
            (Self::Mailbox, true) => "Raise mailbox flag",
            (Self::Doorbell, _) => "Ring doorbell",
            (Self::Dial, _) => "Turn dial / trace machinery",
        }
    }
    pub fn continuous_audio(self) -> bool {
        matches!(
            self,
            Self::Television | Self::Telephone | Self::Sink | Self::Shower | Self::Kettle
        )
    }
    fn transient(self) -> bool {
        matches!(self, Self::Telephone | Self::Doorbell | Self::Apple)
    }
    fn water(self) -> bool {
        matches!(self, Self::Sink | Self::Shower)
    }
    fn loudness(self) -> f32 {
        match self {
            Self::Television => 17.,
            Self::Telephone | Self::Doorbell => 22.,
            Self::Sink | Self::Shower => 11.,
            _ => 3.,
        }
    }
}

#[derive(Component, Clone)]
pub struct InteractiveProp {
    pub id: usize,
    pub kind: PropKind,
    pub active: bool,
    pub position: Vec3,
    pub dial: u8,
    rest: Transform,
    amount: f32,
    pressure: f32,
    impact: f32,
    water_level: f32,
    needle: f32,
    phase: f32,
    wobble: f32,
    wobble_speed: f32,
    age: f32,
    noise_in: f32,
    attempt: u32,
}
impl InteractiveProp {
    fn new(kind: PropKind, piece: &Piece, id: usize) -> Self {
        let on = kind == PropKind::Lamp;
        Self {
            id,
            kind,
            active: on,
            position: piece.transform.translation,
            dial: 0,
            rest: Transform::from_translation(piece.transform.translation)
                .with_rotation(piece.transform.rotation),
            amount: u8::from(on) as f32,
            pressure: 0.,
            impact: 0.,
            water_level: 0.,
            needle: 0.,
            phase: 0.,
            wobble: 0.,
            wobble_speed: 0.,
            age: 0.,
            noise_in: 0.,
            attempt: 1,
        }
    }
    fn reset(&mut self, attempt: u32) {
        self.active = self.kind == PropKind::Lamp;
        self.dial = 0;
        self.age = 0.;
        self.phase = 0.;
        self.wobble = 0.;
        self.wobble_speed = 0.;
        self.noise_in = 0.;
        self.attempt = attempt;
        self.settle();
    }
    fn settle(&mut self) {
        self.amount = f32::from(self.active);
        self.needle = self.dial as f32;
        self.pressure = if self.kind.water() || self.kind == PropKind::Kettle {
            self.amount
        } else {
            0.
        };
        self.impact = self.pressure;
        self.water_level = self.pressure;
    }
    /// Actual flow, including the pressure tail after the switch is turned off.
    pub fn audio_level(&self) -> f32 {
        if self.kind.water() || self.kind == PropKind::Kettle {
            self.pressure
        } else if self.kind.continuous_audio() {
            self.amount
        } else {
            0.
        }
    }
    pub fn audio_position(&self) -> Vec3 {
        self.position
            + self.rest.rotation
                * match self.kind {
                    PropKind::Shower => SHOWER_OUTLET - Vec3::Y * 0.7,
                    PropKind::Sink => SINK_OUTLET - Vec3::Y * 0.2,
                    PropKind::Kettle => KETTLE_OUTLET,
                    _ => Vec3::Y * 0.15,
                }
    }
    fn advance(&mut self, dt: f32) {
        let dt = bounded_dt(dt);
        if dt == 0. {
            return;
        }
        self.age = (self.age + dt).min(3600.);
        // Every periodic decoration has a period dividing 120 seconds.
        self.phase = (self.phase + dt).rem_euclid(120.);
        if self.kind.transient()
            && self.age
                > if self.kind == PropKind::Telephone {
                    6.
                } else {
                    0.8
                }
        {
            self.active = false;
        }
        let target = if self.kind == PropKind::Doorbell && self.age > 0.18 {
            0.
        } else {
            f32::from(self.active)
        };
        self.amount = ease(self.amount, target, 9., dt);
        self.needle = ease(self.needle, self.dial as f32, 8., dt);
        if self.kind == PropKind::Apple {
            // Two bounded spring steps keep repeated nudges continuous in position.
            for _ in 0..2 {
                self.wobble_speed += (-120. * self.wobble - 10. * self.wobble_speed) * dt * 0.5;
                self.wobble += self.wobble_speed * dt * 0.5;
            }
            if self.wobble.abs() < 0.0001 && self.wobble_speed.abs() < 0.0001 {
                self.wobble = 0.;
                self.wobble_speed = 0.;
            }
        }
        if self.kind.water() || self.kind == PropKind::Kettle {
            let speed = if self.kind == PropKind::Sink { 5.5 } else { 4. };
            self.pressure = ease(self.pressure, self.amount, speed, dt);
            self.impact = ease(self.impact, self.pressure, 5., dt);
            self.water_level = ease(
                self.water_level,
                self.impact,
                if self.active { 0.65 } else { 1.1 },
                dt,
            );
        }
        self.noise_in = (self.noise_in - dt).max(0.);
    }
    fn aim(&self) -> Vec3 {
        self.position
            + match self.kind {
                PropKind::Sink | PropKind::Book | PropKind::Apple | PropKind::Kettle => {
                    Vec3::Y * 0.1
                }
                _ => Vec3::Z * 0.12,
            }
    }
    fn activate(&mut self) {
        if self.kind == PropKind::Dial {
            self.dial = (self.dial + 1) % 3;
            self.active = true;
        } else if matches!(
            self.kind,
            PropKind::Telephone | PropKind::Doorbell | PropKind::Apple
        ) {
            self.active = true;
        } else {
            self.active = !self.active;
        }
        if self.kind == PropKind::Apple {
            self.wobble_speed = (self.wobble_speed + 4.).min(8.);
        }
        self.age = 0.;
        if !self.kind.water() || self.pressure <= 0.04 {
            self.noise_in = 0.;
        }
    }
    fn clue(&self) -> &'static str {
        match self.kind {
            PropKind::Television => {
                if self.active {
                    "The TV can lure Peterson into the living room."
                } else {
                    "The TV is off."
                }
            }
            PropKind::Telephone => "The phone will ring for six seconds. Move away now.",
            PropKind::Drawer => {
                "Drawer note: blue for the archive, green for the greenhouse, red for the tower."
            }
            PropKind::Wardrobe => {
                "Cupboard note: follow the windmill shaft to the tower, then the cable to the generator."
            }
            PropKind::Book => {
                let floor = ((self.position.y - FLOOR_Y) / STOREY).floor() as i32;
                match floor {
                    0 => "Note: the blue key was left on the telephone table.",
                    1 => "Note: the workshop crowbar can remove the basement boards.",
                    2 => "Note: the blue archive holds the greenhouse key.",
                    3 => "Note: the station console controls the trolley outside.",
                    _ => {
                        "Note: stop the tower windmill, then cut the generator power to open the freezer."
                    }
                }
            }
            PropKind::Painting => {
                "Behind the frame: three colors, then windmill, generator, and ice. Follow the path to the basement."
            }
            PropKind::Mailbox => "Unsigned letter: why is there machinery above the child's room?",
            PropKind::Dial => match self.dial {
                0 => "Dial / WINDMILL: the shaft above the tower supplies the generator.",
                1 => "Dial / GENERATOR: the red cable leads to the greenhouse on floor 5.",
                _ => "Dial / FREEZER: cut the power before taking the basement keycard.",
            },
            PropKind::Shower => {
                if self.active {
                    "The shower is ON. Water pressure is rising; Peterson can hear it."
                } else {
                    "The shower is OFF. The last droplets are draining."
                }
            }
            PropKind::Sink => {
                if self.active {
                    "Water is running. The sound can attract Peterson."
                } else {
                    "The tap is off."
                }
            }
            PropKind::Kettle => {
                if self.active {
                    "Steam escapes from the warm kettle spout."
                } else {
                    "The kettle spout is closed."
                }
            }
            PropKind::Doorbell => "The porch bell rings. Peterson may hear it.",
            PropKind::Lamp => {
                if self.active {
                    "The lamp is on."
                } else {
                    "The lamp is off."
                }
            }
            PropKind::Apple => "The apple wobbles on the table.",
        }
    }
}

#[derive(Component)]
#[require(Visibility)]
struct PropPart {
    owner: Entity,
    rest: Transform,
    role: PartRole,
    particle: FlowParticle,
    attempt: u32,
}
#[derive(Clone, Copy)]
enum PartRole {
    Hinge(f32),
    Cover,
    Steam(u8),
    Drop(u8),
    Jet(u8),
    Splash(u8),
    Ripple(u8, u8),
    WaterSurface,
    Screen(u8),
    Bulb,
    Needle,
    Valve,
    Tap,
    KettleLid,
    KettleSpout,
    SpoutCap,
    Receiver,
    Button,
    Flag,
    Letter,
    Knob,
    Pull,
}

/// Each particle is a recycled slot. Its strength is latched at emission so droplets
/// already in flight can land after the pressure has reached zero.
#[derive(Clone, Copy, Default)]
struct FlowParticle {
    phase: f32,
    strength: f32,
}
impl FlowParticle {
    fn new(role: PartRole, strength: f32) -> Self {
        let slot = match role {
            PartRole::Steam(i) | PartRole::Drop(i) | PartRole::Splash(i) => i,
            PartRole::Ripple(i, _) => i,
            _ => 0,
        };
        Self {
            phase: (slot as f32 * 0.618_034).fract(),
            strength,
        }
    }
    fn advance(&mut self, dt: f32, duration: f32, emission: f32) {
        self.phase += bounded_dt(dt) / duration;
        if self.phase >= 1. {
            self.phase = self.phase.fract();
            self.strength = if emission > FLOW_EPSILON {
                emission
            } else {
                0.
            };
        }
    }
}
impl PropPart {
    fn new(owner: Entity, rest: Transform, role: PartRole) -> Self {
        Self {
            owner,
            rest,
            role,
            particle: FlowParticle::default(),
            attempt: 0,
        }
    }
    fn emission(&self, prop: &InteractiveProp) -> f32 {
        match self.role {
            PartRole::Splash(_) | PartRole::Ripple(_, _) => prop.impact,
            _ => prop.pressure,
        }
    }
    fn reset(&mut self, prop: &InteractiveProp) {
        self.particle = FlowParticle::new(self.role, self.emission(prop));
        self.attempt = prop.attempt;
    }
    fn advance(&mut self, prop: &InteractiveProp, dt: f32) {
        let duration = match self.role {
            PartRole::Steam(_) => 1.25,
            PartRole::Drop(_) if prop.kind == PropKind::Shower => 0.65,
            PartRole::Drop(_) => 0.36,
            PartRole::Splash(_) => 0.36,
            PartRole::Ripple(_, _) => 0.95,
            _ => return,
        };
        self.particle.advance(dt, duration, self.emission(prop));
    }
}

#[derive(Component)]
struct FixtureMaterial(Handle<StandardMaterial>);

fn prepare_finishes(
    mut commands: Commands,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    props: Query<&InteractiveProp>,
    mut parts: Query<(&PropPart, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let Some(mut materials) = materials else {
        return;
    };
    let mut finishes = HashMap::new();
    for (part, mut surface) in &mut parts {
        if !matches!(part.role, PartRole::Bulb | PartRole::Screen(_)) {
            continue;
        }
        let Ok(prop) = props.get(part.owner) else {
            continue;
        };
        let handle = finishes.entry(part.owner).or_insert_with(|| {
            let mut material = StandardMaterial {
                perceptual_roughness: 0.3,
                ..default()
            };
            finish_values(&mut material, prop);
            let handle = materials.add(material);
            commands
                .entity(part.owner)
                .insert(FixtureMaterial(handle.clone()));
            handle
        });
        surface.0 = handle.clone();
    }
}

fn finish_colors(prop: &InteractiveProp) -> (Color, LinearRgba) {
    let amount = prop.amount;
    if prop.kind == PropKind::Television {
        (
            Color::srgb(
                0.12 + amount * 0.48,
                0.18 + amount * 0.7,
                0.22 + amount * 0.7,
            ),
            LinearRgba::rgb(0.35, 1., 1.3) * amount * 1.8,
        )
    } else {
        (
            Color::srgb(
                0.7 + amount * 0.3,
                0.55 + amount * 0.28,
                0.32 + amount * 0.15,
            ),
            LinearRgba::rgb(3., 1.5, 0.4) * amount,
        )
    }
}

fn finish_values(material: &mut StandardMaterial, prop: &InteractiveProp) {
    (material.base_color, material.emissive) = finish_colors(prop);
}

fn update_finish(
    materials: &mut Assets<StandardMaterial>,
    prop: &InteractiveProp,
    finish: &FixtureMaterial,
) {
    if let Some(mut material) = materials.get_mut(&finish.0) {
        let (color, emissive) = finish_colors(prop);
        if material.base_color != color || material.emissive != emissive {
            material.base_color = color;
            material.emissive = emissive;
        }
    }
}

fn part(
    commands: &mut Commands,
    art: &Art,
    owner: Entity,
    position: Vec3,
    size: Vec3,
    paint: Paint,
    role: PartRole,
) -> Entity {
    let shape = if matches!(
        role,
        PartRole::Bulb
            | PartRole::Steam(_)
            | PartRole::Drop(_)
            | PartRole::Splash(_)
            | PartRole::Ripple(_, _)
            | PartRole::WaterSurface
    ) {
        Shape::Sphere
    } else {
        Shape::Box
    };
    let id = art.child(commands, owner, position, size, paint, shape);
    commands.entity(id).insert(PropPart::new(
        owner,
        Transform::from_translation(position).with_scale(size),
        role,
    ));
    if matches!(
        role,
        PartRole::Steam(_)
            | PartRole::Drop(_)
            | PartRole::Jet(_)
            | PartRole::Splash(_)
            | PartRole::Ripple(_, _)
            | PartRole::WaterSurface
            | PartRole::Screen(_)
            | PartRole::Letter
    ) {
        commands.entity(id).insert(Visibility::Hidden);
    }
    id
}

fn pivot(commands: &mut Commands, owner: Entity, position: Vec3, role: PartRole) -> Entity {
    let rest = Transform::from_translation(position);
    let id = commands
        .spawn((
            rest,
            Visibility::Inherited,
            PropPart::new(owner, rest, role),
        ))
        .id();
    commands.entity(owner).add_child(id);
    id
}

fn valve_wheel(commands: &mut Commands, art: &Art, root: Entity) {
    let wheel = pivot(commands, root, Vec3::Z * 0.12, PartRole::Valve);
    art.child(
        commands,
        wheel,
        Vec3::ZERO,
        Vec3::splat(0.045),
        Paint::Red,
        Shape::Sphere,
    );
    art.child(
        commands,
        wheel,
        Vec3::new(0., 0.15, 0.025),
        Vec3::splat(0.03),
        Paint::Red,
        Shape::Sphere,
    );
    for i in 0..12 {
        let angle = i as f32 * std::f32::consts::TAU / 12.;
        let rim = art.child(
            commands,
            wheel,
            Vec3::new(angle.sin() * 0.15, angle.cos() * 0.15, 0.),
            Vec3::new(0.085, 0.027, 0.035),
            Paint::Metal,
            Shape::Box,
        );
        commands.entity(rim).insert(
            Transform::from_xyz(angle.sin() * 0.15, angle.cos() * 0.15, 0.)
                .with_rotation(Quat::from_rotation_z(-angle))
                .with_scale(Vec3::new(0.085, 0.027, 0.035)),
        );
    }
    for angle in [0., std::f32::consts::FRAC_PI_2] {
        let spoke = art.child(
            commands,
            wheel,
            Vec3::ZERO,
            Vec3::new(0.27, 0.02, 0.025),
            Paint::Metal,
            Shape::Box,
        );
        commands.entity(spoke).insert(
            Transform::from_rotation(Quat::from_rotation_z(angle))
                .with_scale(Vec3::new(0.27, 0.02, 0.025)),
        );
    }
}

fn water_parts(commands: &mut Commands, art: &Art, root: Entity, shower: bool) {
    let count = if shower { 48 } else { 14 };
    for i in 0..count {
        part(
            commands,
            art,
            root,
            Vec3::ZERO,
            Vec3::new(0.012, 0.032, 0.012),
            Paint::Glass,
            PartRole::Drop(i),
        );
    }
    for i in 0..if shower { 9 } else { 1 } {
        part(
            commands,
            art,
            root,
            Vec3::ZERO,
            Vec3::new(0.009, 1., 0.009),
            Paint::Glass,
            PartRole::Jet(i),
        );
    }
    for i in 0..if shower { 14 } else { 6 } {
        part(
            commands,
            art,
            root,
            Vec3::ZERO,
            Vec3::splat(0.014),
            Paint::PaleBlue,
            PartRole::Splash(i),
        );
    }
    for ring in 0..3 {
        for segment in 0..10 {
            part(
                commands,
                art,
                root,
                Vec3::ZERO,
                Vec3::new(0.03, 0.003, 0.018),
                Paint::PaleBlue,
                PartRole::Ripple(ring, segment),
            );
        }
    }
    part(
        commands,
        art,
        root,
        Vec3::ZERO,
        if shower {
            Vec3::new(1.14, 0.008, 0.46)
        } else {
            Vec3::new(0.38, 0.005, 0.31)
        },
        Paint::Glass,
        PartRole::WaterSurface,
    );
}

pub(crate) fn spawn_piece(commands: &mut Commands, art: &Art, piece: &Piece, seed: usize) -> bool {
    // These surfaces now belong to the animated painting/dial hierarchy.
    if matches!(
        piece.name,
        "Painting canvas" | "Painted apple" | "Signal dial needle"
    ) {
        return true;
    }
    let Some(kind) = PropKind::from_piece(piece.name) else {
        return false;
    };
    let prop = InteractiveProp::new(kind, piece, seed);
    let root = commands
        .spawn((
            Name::new(piece.name),
            prop.rest,
            Visibility::Inherited,
            prop,
        ))
        .id();
    if !matches!(
        kind,
        PropKind::Wardrobe | PropKind::Book | PropKind::Mailbox
    ) {
        art.child(
            commands,
            root,
            Vec3::ZERO,
            piece.transform.scale,
            if kind == PropKind::Television {
                Paint::Black
            } else {
                piece.paint
            },
            piece.shape,
        );
    }
    match kind {
        PropKind::Television => {
            for i in 0..7 {
                part(
                    commands,
                    art,
                    root,
                    Vec3::new(0., -0.29 + i as f32 * 0.09, 0.028),
                    Vec3::new(1., 0.025, 0.005),
                    Paint::Glow,
                    PartRole::Screen(i),
                );
            }
            let knob = pivot(
                commands,
                root,
                Vec3::new(0.57, -0.25, 0.055),
                PartRole::Knob,
            );
            art.child(
                commands,
                knob,
                Vec3::ZERO,
                Vec3::new(0.055, 0.055, 0.04),
                Paint::Metal,
                Shape::Sphere,
            );
            art.child(
                commands,
                knob,
                Vec3::Z * 0.04,
                Vec3::new(0.015, 0.07, 0.015),
                Paint::Cream,
                Shape::Box,
            );
        }
        PropKind::Telephone => {
            let receiver = pivot(commands, root, Vec3::new(0., 0.15, 0.), PartRole::Receiver);
            art.child(
                commands,
                receiver,
                Vec3::ZERO,
                Vec3::new(0.48, 0.08, 0.1),
                Paint::Black,
                Shape::Box,
            );
            for x in [-0.2, 0.2] {
                art.child(
                    commands,
                    receiver,
                    Vec3::new(x, -0.04, 0.),
                    Vec3::new(0.09, 0.07, 0.1),
                    Paint::Black,
                    Shape::Sphere,
                );
            }
            for i in 0..6 {
                art.child(
                    commands,
                    root,
                    Vec3::new(0.25, -0.04 - i as f32 * 0.045, 0.03),
                    Vec3::new(0.04, 0.025, 0.07),
                    Paint::Black,
                    Shape::Box,
                );
            }
        }
        PropKind::Lamp => {
            part(
                commands,
                art,
                root,
                Vec3::new(0., -0.15, 0.),
                Vec3::splat(0.1),
                Paint::Glow,
                PartRole::Bulb,
            );
            let lamp = commands
                .spawn((
                    PointLight {
                        intensity: 750.,
                        color: Color::srgb(1., 0.69, 0.37),
                        range: 8.,
                        radius: 0.12,
                        ..default()
                    },
                    Transform::from_xyz(0., -0.25, 0.),
                    Visibility::Inherited,
                    PropPart::new(root, Transform::from_xyz(0., -0.25, 0.), PartRole::Bulb),
                ))
                .id();
            commands.entity(root).add_child(lamp);
            part(
                commands,
                art,
                root,
                Vec3::new(0.17, -0.25, 0.),
                Vec3::new(0.012, 0.22, 0.012),
                Paint::Metal,
                PartRole::Pull,
            );
        }
        PropKind::Drawer => {
            art.child(
                commands,
                root,
                Vec3::new(0., -0.06, -0.065),
                Vec3::new(1.1, 0.3, 0.06),
                Paint::Wood,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::new(0., -0.2, -0.35),
                Vec3::new(1.02, 0.04, 0.6),
                Paint::DarkWood,
                Shape::Box,
            );
            for x in [-0.5, 0.5] {
                art.child(
                    commands,
                    root,
                    Vec3::new(x, -0.08, -0.35),
                    Vec3::new(0.04, 0.24, 0.6),
                    Paint::Wood,
                    Shape::Box,
                );
            }
            art.child(
                commands,
                root,
                Vec3::new(0., -0.17, -0.25),
                Vec3::new(0.45, 0.02, 0.23),
                Paint::Cream,
                Shape::Box,
            );
        }
        PropKind::Wardrobe => {
            for side in [-1., 1.] {
                let hinge = commands
                    .spawn((
                        Transform::from_xyz(side * 0.9, 0., 0.),
                        Visibility::Inherited,
                        PropPart::new(
                            root,
                            Transform::from_xyz(side * 0.9, 0., 0.),
                            PartRole::Hinge(side),
                        ),
                    ))
                    .id();
                commands.entity(root).add_child(hinge);
                art.child(
                    commands,
                    hinge,
                    Vec3::new(-side * 0.45, 0., 0.),
                    Vec3::new(0.88, 2.3, 0.09),
                    Paint::Wood,
                    Shape::Box,
                );
                art.child(
                    commands,
                    hinge,
                    Vec3::new(-side * 0.77, 0., 0.07),
                    Vec3::new(0.06, 0.21, 0.07),
                    Paint::Metal,
                    Shape::Box,
                );
                art.child(
                    commands,
                    hinge,
                    Vec3::new(-side * 0.45, 0., 0.06),
                    Vec3::new(0.6, 1.9, 0.025),
                    Paint::DarkWood,
                    Shape::Box,
                );
            }
            art.child(
                commands,
                root,
                Vec3::new(0., 0.32, 0.015),
                Vec3::new(0.42, 0.3, 0.015),
                Paint::Cream,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::new(0., -0.5, 0.05),
                Vec3::new(1.6, 0.07, 0.2),
                Paint::Wood,
                Shape::Box,
            );
        }
        PropKind::Book => {
            art.child(
                commands,
                root,
                Vec3::ZERO,
                Vec3::new(0.38, 0.09, 0.56),
                Paint::Cream,
                Shape::Box,
            );
            // The cover is hinged along the spine, rather than through its center.
            let cover = commands
                .spawn((
                    Transform::from_xyz(-0.2, 0.06, 0.),
                    Visibility::Inherited,
                    PropPart::new(root, Transform::from_xyz(-0.2, 0.06, 0.), PartRole::Cover),
                ))
                .id();
            commands.entity(root).add_child(cover);
            art.child(
                commands,
                cover,
                Vec3::X * 0.2,
                Vec3::new(0.4, 0.025, 0.6),
                Paint::Teal,
                Shape::Box,
            );
            for i in 0..4 {
                art.child(
                    commands,
                    root,
                    Vec3::new(0., 0.052, -0.18 + i as f32 * 0.1),
                    Vec3::new(0.25, 0.005, 0.012),
                    Paint::DarkWood,
                    Shape::Box,
                );
            }
        }
        PropKind::Apple => {
            art.child(
                commands,
                root,
                Vec3::Y * 0.17,
                Vec3::new(0.025, 0.1, 0.025),
                Paint::Trunk,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::new(0.06, 0.19, 0.),
                Vec3::new(0.09, 0.025, 0.035),
                Paint::Leaf,
                Shape::Sphere,
            );
        }
        PropKind::Painting => {
            art.child(
                commands,
                root,
                Vec3::Z * 0.07,
                Vec3::new(1.15, 1.24, 0.03),
                Paint::Cream,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::Z * 0.1,
                Vec3::new(0.4, 0.4, 0.02),
                [Paint::Red, Paint::Teal, Paint::Orange][seed % 3],
                Shape::Sphere,
            );
        }
        PropKind::Shower => {
            valve_wheel(commands, art, root);
            art.child(
                commands,
                root,
                SHOWER_OUTLET + Vec3::Y * 0.045,
                Vec3::new(0.18, 0.045, 0.18),
                Paint::Metal,
                Shape::Cylinder,
            );
            art.child(
                commands,
                root,
                SHOWER_OUTLET + Vec3::Y * 0.005,
                Vec3::new(0.155, 0.012, 0.155),
                Paint::Black,
                Shape::Cylinder,
            );
            for i in 0..9 {
                let angle = i as f32 * std::f32::consts::TAU / 8.;
                let radius = if i == 8 { 0. } else { 0.105 };
                art.child(
                    commands,
                    root,
                    SHOWER_OUTLET + Vec3::new(angle.cos() * radius, -0.01, angle.sin() * radius),
                    Vec3::splat(0.013),
                    Paint::Metal,
                    Shape::Sphere,
                );
            }
            water_parts(commands, art, root, true);
        }
        PropKind::Sink => {
            let tap = pivot(commands, root, Vec3::new(0.13, 0.45, -0.33), PartRole::Tap);
            art.child(
                commands,
                tap,
                Vec3::ZERO,
                Vec3::new(0.065, 0.04, 0.065),
                Paint::Metal,
                Shape::Sphere,
            );
            art.child(
                commands,
                tap,
                Vec3::X * 0.08,
                Vec3::new(0.19, 0.035, 0.035),
                Paint::Metal,
                Shape::Box,
            );
            art.child(
                commands,
                tap,
                Vec3::new(0.15, 0.025, 0.),
                Vec3::splat(0.022),
                Paint::Blue,
                Shape::Sphere,
            );
            art.child(
                commands,
                root,
                Vec3::new(0., 0.03, 0.),
                Vec3::new(0.07, 0.006, 0.07),
                Paint::Black,
                Shape::Cylinder,
            );
            water_parts(commands, art, root, false);
        }
        PropKind::Kettle => {
            for i in 0..12 {
                part(
                    commands,
                    art,
                    root,
                    Vec3::ZERO,
                    Vec3::splat(0.05),
                    Paint::White,
                    PartRole::Steam(i),
                );
            }
            let spout = pivot(
                commands,
                root,
                Vec3::new(0.17, 0.08, 0.),
                PartRole::KettleSpout,
            );
            let tube = art.child(
                commands,
                spout,
                Vec3::new(0.11, 0.07, 0.),
                Vec3::new(0.065, 0.27, 0.065),
                Paint::Red,
                Shape::Cylinder,
            );
            commands.entity(tube).insert(
                Transform::from_xyz(0.11, 0.07, 0.)
                    .with_rotation(Quat::from_rotation_z(-0.95))
                    .with_scale(Vec3::new(0.065, 0.27, 0.065)),
            );
            let cap_rest = Transform::from_xyz(0.2, 0.15, 0.);
            let cap = commands
                .spawn((
                    cap_rest,
                    Visibility::Inherited,
                    PropPart::new(root, cap_rest, PartRole::SpoutCap),
                ))
                .id();
            commands.entity(spout).add_child(cap);
            art.child(
                commands,
                cap,
                Vec3::new(0.025, 0.015, 0.),
                Vec3::new(0.04, 0.018, 0.07),
                Paint::Metal,
                Shape::Box,
            );
            let lid = pivot(
                commands,
                root,
                Vec3::new(-0.15, 0.18, 0.),
                PartRole::KettleLid,
            );
            art.child(
                commands,
                lid,
                Vec3::X * 0.15,
                Vec3::new(0.17, 0.025, 0.17),
                Paint::Red,
                Shape::Sphere,
            );
            art.child(
                commands,
                lid,
                Vec3::new(0.15, 0.055, 0.),
                Vec3::splat(0.045),
                Paint::Black,
                Shape::Sphere,
            );
            art.child(
                commands,
                root,
                Vec3::new(-0.24, 0.1, 0.),
                Vec3::new(0.08, 0.35, 0.08),
                Paint::Black,
                Shape::Box,
            );
        }
        PropKind::Dial => {
            let needle = pivot(commands, root, Vec3::Z * 0.07, PartRole::Needle);
            art.child(
                commands,
                needle,
                Vec3::Y * 0.11,
                Vec3::new(0.025, 0.29, 0.025),
                Paint::Red,
                Shape::Box,
            );
            art.child(
                commands,
                root,
                Vec3::Z * 0.085,
                Vec3::splat(0.045),
                Paint::Metal,
                Shape::Sphere,
            );
            let knob = pivot(commands, root, Vec3::new(0., -0.24, 0.09), PartRole::Knob);
            art.child(
                commands,
                knob,
                Vec3::ZERO,
                Vec3::new(0.055, 0.055, 0.04),
                Paint::Black,
                Shape::Sphere,
            );
            art.child(
                commands,
                knob,
                Vec3::Z * 0.04,
                Vec3::new(0.015, 0.07, 0.012),
                Paint::Cream,
                Shape::Box,
            );
            for angle in 0..12 {
                let a = angle as f32 * std::f32::consts::TAU / 12.;
                art.child(
                    commands,
                    root,
                    Vec3::new(a.sin() * 0.3, a.cos() * 0.3, 0.06),
                    Vec3::splat(0.03),
                    Paint::Black,
                    Shape::Box,
                );
            }
        }
        PropKind::Doorbell => {
            part(
                commands,
                art,
                root,
                Vec3::Z * 0.07,
                Vec3::splat(0.08),
                Paint::Glow,
                PartRole::Button,
            );
        }
        PropKind::Mailbox => {
            let flag = pivot(commands, root, Vec3::Y * -0.2, PartRole::Flag);
            art.child(
                commands,
                flag,
                Vec3::Y * 0.2,
                piece.transform.scale,
                piece.paint,
                piece.shape,
            );
            art.child(
                commands,
                root,
                Vec3::new(0.055, -0.2, 0.),
                Vec3::splat(0.035),
                Paint::Metal,
                Shape::Sphere,
            );
            part(
                commands,
                art,
                root,
                Vec3::new(-0.35, -0.3, 0.25),
                Vec3::new(0.32, 0.015, 0.18),
                Paint::Cream,
                PartRole::Letter,
            );
        }
    }
    true
}

fn interact_props(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    collision: Res<CollisionWorld>,
    players: Query<&Player>,
    mut session: ResMut<Session>,
    mut props: Query<(Entity, &mut InteractiveProp)>,
    mut neighbors: Query<&mut Neighbor>,
    mut cues: MessageWriter<SoundCue>,
) {
    if session.paused
        || session.in_scene
        || session.outcome != Outcome::Exploring
        || !session.prompt.is_empty()
    {
        return;
    }
    let Ok(player) = players.single() else {
        return;
    };
    let best = props
        .iter()
        .filter(|(_, prop)| can_interact(player, prop.aim(), &collision.solids))
        .min_by(|(_, a), (_, b)| {
            let score = |p: &InteractiveProp| {
                let delta = p.aim() - player.eye();
                (1. - player.forward().dot(delta.normalize_or_zero())) * 5. + delta.length() * 0.1
            };
            score(a).total_cmp(&score(b))
        })
        .map(|(entity, _)| entity);
    let Some(id) = best else {
        return;
    };
    let Ok((_, mut prop)) = props.get_mut(id) else {
        return;
    };
    session.prompt = format!("[E] {}", prop.kind.label(prop.active));
    if take_use_input(&mut keys) {
        prop.activate();
        session.tell(prop.clue());
        cues.write(match prop.kind {
            PropKind::Telephone | PropKind::Doorbell => SoundCue::Ring,
            PropKind::Book | PropKind::Painting | PropKind::Mailbox => SoundCue::Read,
            _ => SoundCue::Toggle,
        });
        // Water attracts through its actual pressure below; closing a dry valve
        // must not create another full-volume water distraction.
        if !prop.kind.water()
            && let Ok(mut neighbor) = neighbors.single_mut()
        {
            neighbor.hear(prop.position, prop.kind.loudness(), &collision.solids);
        }
    }
}

type PropPartData<'a> = (
    &'a mut PropPart,
    &'a mut Transform,
    &'a mut Visibility,
    Option<&'a mut PointLight>,
);

#[derive(SystemParam)]
struct PropAnimationState<'w> {
    time: Res<'w, Time>,
    session: Res<'w, Session>,
    options: Option<Res<'w, crate::LaunchOptions>>,
    collision: Res<'w, CollisionWorld>,
    materials: Option<ResMut<'w, Assets<StandardMaterial>>>,
}

fn animate_props(
    state: PropAnimationState,
    mut props: Query<(
        &mut InteractiveProp,
        &mut Transform,
        Option<&FixtureMaterial>,
    )>,
    mut parts: Query<PropPartData, Without<InteractiveProp>>,
    mut neighbors: Query<&mut Neighbor>,
) {
    let PropAnimationState {
        time,
        session,
        options,
        collision,
        materials,
    } = state;
    if session.paused || session.in_scene || session.outcome != Outcome::Exploring {
        return;
    }
    let dt = bounded_dt(time.delta_secs());
    let reduced = options.is_some_and(|options| options.reduced_motion);
    let mut materials = materials;
    for (mut prop, mut tf, finish) in &mut props {
        if prop.attempt != session.attempts {
            prop.reset(session.attempts);
        }
        prop.advance(dt);
        tf.set_if_neq(root_transform(&prop, reduced));
        if let (Some(materials), Some(finish)) = (materials.as_deref_mut(), finish) {
            update_finish(materials, &prop, finish);
        }
        let audible = prop.audio_level();
        if audible > 0.04 && prop.kind.continuous_audio() && prop.noise_in <= 0. {
            if let Ok(mut neighbor) = neighbors.single_mut() {
                neighbor.hear(
                    prop.position,
                    prop.kind.loudness() * audible.sqrt(),
                    &collision.solids,
                );
            }
            prop.noise_in = 1.2;
        }
    }
    for (mut part, mut tf, mut visible, light) in &mut parts {
        let Ok((prop, _, _)) = props.get(part.owner) else {
            continue;
        };
        if part.attempt != prop.attempt {
            part.reset(prop);
        }
        part.advance(prop, dt);
        let (target, shown) = part_pose(&part, prop, reduced);
        tf.set_if_neq(target);
        visible.set_if_neq(shown);
        if let Some(mut lamp) = light {
            let intensity = 750. * prop.amount;
            if lamp.intensity != intensity {
                lamp.intensity = intensity;
            }
        }
    }
}

fn bounded_dt(dt: f32) -> f32 {
    if dt.is_finite() {
        dt.clamp(0., MAX_PROP_DT)
    } else {
        0.
    }
}

fn ease(value: f32, target: f32, rate: f32, dt: f32) -> f32 {
    let value = value + (target - value) * (1. - (-rate * dt).exp());
    if (value - target).abs() < 0.0005 {
        target
    } else {
        value
    }
}

fn root_transform(prop: &InteractiveProp, reduced: bool) -> Transform {
    let mut target = prop.rest;
    match prop.kind {
        PropKind::Drawer => target.translation += prop.rest.rotation * Vec3::Z * prop.amount * 0.55,
        PropKind::Painting => target.rotate_local_z(prop.amount * 0.28),
        PropKind::Apple => {
            target.rotate_local_z(prop.wobble * if reduced { 0.2 } else { 1. });
        }
        _ => {}
    }
    target
}

fn surface_position(prop: &InteractiveProp) -> Vec3 {
    if prop.kind == PropKind::Shower {
        Vec3::new(-1.1, -0.68 + prop.water_level * 0.065, 0.05)
    } else {
        Vec3::new(0., 0.028 + prop.water_level * 0.025, 0.)
    }
}

fn impact_position(prop: &InteractiveProp) -> Vec3 {
    let outlet = if prop.kind == PropKind::Shower {
        SHOWER_OUTLET
    } else {
        SINK_OUTLET
    };
    Vec3::new(outlet.x, surface_position(prop).y + 0.012, outlet.z)
}

fn part_pose(part: &PropPart, prop: &InteractiveProp, reduced: bool) -> (Transform, Visibility) {
    let mut target = part.rest;
    let mut shown = true;
    let amount = prop.amount;
    let t = part.particle.phase;
    let strength = part.particle.strength;
    let ornamental = if reduced { 0.18 } else { 1. };
    match part.role {
        PartRole::Hinge(side) => target.rotate_local_y(side * amount * 1.65),
        PartRole::Cover => target.rotate_local_z(amount * 2.6),
        PartRole::Needle => target.rotate_local_z(-0.9 + prop.needle * 0.9),
        PartRole::Valve => target.rotate_local_z(-amount * std::f32::consts::TAU * 0.75),
        PartRole::Tap => target.rotate_local_z(-amount * 1.15),
        PartRole::KettleLid => target.rotate_local_z(amount * 0.38),
        PartRole::KettleSpout => target.rotate_local_z(amount * 0.08),
        PartRole::SpoutCap => target.rotate_local_z(amount * 1.65),
        PartRole::Flag => target.rotate_local_x(-amount * 1.4),
        PartRole::Letter => {
            target.translation.z += amount * 0.25;
            target.translation.y += amount * 0.08;
            target.scale *= amount;
            shown = amount > 0.001;
        }
        PartRole::Button => target.translation.z -= amount * 0.045,
        PartRole::Pull => {
            target.translation.y -= amount * 0.055;
            target.rotate_local_z(amount * 0.12);
        }
        PartRole::Knob => {
            let turn = if prop.kind == PropKind::Dial {
                prop.needle * 0.9
            } else {
                amount * 2.2
            };
            target.rotate_local_z(-turn);
        }
        PartRole::Receiver => {
            let beat = prop.phase.rem_euclid(2.);
            let ringing = if beat < 0.6 {
                (beat / 0.6 * std::f32::consts::PI).sin().powi(2)
            } else {
                0.
            };
            let vibration = if reduced {
                0.
            } else {
                (prop.phase * std::f32::consts::TAU * 7.).sin() * 0.025
            };
            target.translation.y += amount * (0.025 + ringing * 0.035);
            target.rotate_local_z(amount * ringing * vibration);
        }
        PartRole::Bulb => target.scale *= 0.85 + amount * 0.15,
        PartRole::Screen(i) => {
            let wave = if reduced {
                0.
            } else {
                (prop.phase * std::f32::consts::TAU + i as f32).sin()
            };
            target.translation.y += wave * 0.008;
            target.scale.x *= amount * (0.94 + wave * 0.025);
            target.scale.y *= amount.sqrt();
            shown = amount > 0.001;
        }
        PartRole::Jet(i) => {
            let shower = prop.kind == PropKind::Shower;
            let angle = i as f32 * std::f32::consts::TAU / 8.;
            let radius = if shower && i != 8 { 0.1 } else { 0. };
            let offset = Vec3::new(angle.cos() * radius, 0., angle.sin() * radius);
            let start = if shower { SHOWER_OUTLET } else { SINK_OUTLET } + offset;
            let end = if shower {
                start - Vec3::Y * (0.22 + prop.pressure * 0.8) + offset * prop.pressure * 0.9
            } else {
                impact_position(prop)
            };
            let direction = end - start;
            target.translation = (start + end) * 0.5;
            target.rotation = Quat::from_rotation_arc(Vec3::Y, direction.normalize_or_zero());
            let width = if shower { 0.008 } else { 0.025 } * prop.pressure.sqrt();
            target.scale = Vec3::new(width, direction.length(), width);
            shown = prop.pressure > FLOW_EPSILON;
        }
        PartRole::Drop(i) => {
            let shower = prop.kind == PropKind::Shower;
            let angle = i as f32 * 2.399_963;
            let radius = if shower {
                0.045 + (i % 7) as f32 * 0.012
            } else {
                0.012
            };
            let radial = Vec3::new(angle.cos(), 0., angle.sin());
            let start = if shower { SHOWER_OUTLET } else { SINK_OUTLET };
            let height = start.y - impact_position(prop).y;
            target.translation =
                start + radial * (radius + t * t * if shower { 0.22 } else { 0.025 });
            target.translation.y -= height * (t * 0.3 + t * t * 0.7);
            let fade = (t * 14.).min(1.) * ((1. - t) * 16.).min(1.);
            target.scale *= fade * strength.sqrt();
            target.scale.y *= 1. + t * 1.8;
            shown = strength > FLOW_EPSILON && (!reduced || i % 4 == 0);
        }
        PartRole::Splash(i) => {
            let angle = i as f32 * 2.399_963;
            let radius = 0.025
                + t * if prop.kind == PropKind::Shower {
                    0.25
                } else {
                    0.12
                };
            target.translation =
                impact_position(prop) + Vec3::new(angle.cos() * radius, 0., angle.sin() * radius);
            target.translation.y += 4. * t * (1. - t) * 0.13 * strength * ornamental;
            target.scale *= (1. - t) * strength.sqrt();
            shown = strength > FLOW_EPSILON && (!reduced || i % 3 == 0);
        }
        PartRole::Ripple(_, segment) => {
            let angle = segment as f32 * std::f32::consts::TAU / 10.;
            let radius = 0.025
                + t * if prop.kind == PropKind::Shower {
                    0.34
                } else {
                    0.17
                };
            target.translation = impact_position(prop)
                + Vec3::new(angle.cos() * radius, -0.003, angle.sin() * radius);
            target.rotation = Quat::from_rotation_y(-angle - std::f32::consts::FRAC_PI_2);
            target.scale.x = radius * 0.27 * (1. - t) * strength * ornamental;
            target.scale.z *= (1. - t) * strength;
            shown = strength > FLOW_EPSILON;
        }
        PartRole::WaterSurface => {
            target.translation = surface_position(prop);
            target.scale.y *= 0.3 + prop.water_level * 0.7;
            target.scale.x *= prop.water_level.sqrt();
            target.scale.z *= prop.water_level.sqrt();
            shown = prop.water_level > 0.003;
        }
        PartRole::Steam(i) => {
            target.translation = KETTLE_OUTLET
                + Vec3::new(
                    (t * std::f32::consts::TAU + i as f32).sin() * t * 0.08 * ornamental,
                    t * 0.65,
                    t * 0.035,
                );
            target.scale *= (t * 8.).min(1.) * (0.35 + t * 1.4) * (1. - t) * strength.sqrt();
            shown = strength > FLOW_EPSILON && (!reduced || i % 3 == 0);
        }
    }
    (
        target,
        if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> App {
        app_with_options(default())
    }
    fn app_with_options(options: crate::LaunchOptions) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                std::time::Duration::from_secs_f32(1. / 60.),
            ))
            .insert_resource(Art::test_fixture())
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(options)
            .init_resource::<Session>()
            .init_resource::<crate::world::HousePlan>()
            .init_resource::<CollisionWorld>()
            .init_resource::<ButtonInput<KeyCode>>()
            .add_message::<SoundCue>()
            .add_systems(
                Startup,
                (|mut commands: Commands,
                  art: Res<Art>,
                  plan: Res<crate::world::HousePlan>,
                  mut collision: ResMut<CollisionWorld>| {
                    collision.solids = plan.colliders.clone();
                    for (index, piece) in plan.pieces.iter().enumerate() {
                        spawn_piece(&mut commands, &art, piece, index);
                    }
                    commands.spawn(Player::new(crate::world::PLAYER_SPAWN));
                    commands.spawn(Neighbor::default());
                })
                .in_set(GameSet::Setup),
            )
            .add_plugins(PropsPlugin);
        app.update();
        app.update();
        app
    }
    fn aim_at(player: &mut Player, point: Vec3) {
        let direction = (point - player.eye()).normalize();
        player.yaw = (-direction.x).atan2(-direction.z);
        player.pitch = direction.y.asin();
    }
    fn fixture(kind: PropKind) -> InteractiveProp {
        InteractiveProp::new(
            kind,
            &Piece {
                name: "Test fixture",
                transform: Transform::IDENTITY,
                paint: Paint::Metal,
                shape: Shape::Box,
            },
            17,
        )
    }
    fn find_prop(app: &mut App, kind: PropKind) -> Entity {
        app.world_mut()
            .query::<(Entity, &InteractiveProp)>()
            .iter(app.world())
            .find(|(_, prop)| prop.kind == kind)
            .unwrap()
            .0
    }
    fn frames(app: &mut App, count: usize) {
        for _ in 0..count {
            app.update();
        }
    }

    #[test]
    fn valve_pressure_and_dial_reverse_smoothly_with_bounded_time() {
        let mut shower = fixture(PropKind::Shower);
        shower.activate();
        for dt in [f32::NAN, f32::INFINITY, -1.] {
            shower.advance(dt);
            assert_eq!(shower.amount, 0.);
            assert_eq!(shower.pressure, 0.);
        }
        shower.advance(80.);
        assert_eq!(shower.age, MAX_PROP_DT);
        assert!(shower.amount > 0. && shower.amount < 0.5);
        assert!(shower.pressure > 0. && shower.pressure < shower.amount);
        for _ in 0..90 {
            shower.advance(1. / 60.);
        }
        let pressure = shower.pressure;
        let amount = shower.amount;
        shower.activate();
        assert_eq!(shower.pressure, pressure);
        assert_eq!(shower.amount, amount);
        shower.advance(1. / 60.);
        assert!(shower.amount < amount && shower.amount > 0.);
        assert!(shower.audio_level() > 0.5);
        for _ in 0..240 {
            shower.advance(1. / 60.);
        }
        assert_eq!(shower.audio_level(), 0.);
        let mut dial = fixture(PropKind::Dial);
        for expected in [1, 2, 0] {
            let before = dial.needle;
            dial.activate();
            assert_eq!(dial.dial, expected);
            assert_eq!(dial.needle, before);
            dial.advance(1. / 60.);
            assert!((dial.needle - before).abs() < 0.3);
            assert_ne!(dial.needle, expected as f32);
            for _ in 0..90 {
                dial.advance(1. / 60.);
            }
            assert_eq!(dial.needle, expected as f32);
        }
    }

    #[test]
    fn emitted_droplets_finish_their_fall_after_pressure_stops() {
        let mut drop = FlowParticle {
            phase: 0.3,
            strength: 1.,
        };
        drop.advance(0.05, 0.65, 0.);
        assert!(drop.phase > 0.3);
        assert_eq!(drop.strength, 1.);
        for _ in 0..14 {
            drop.advance(0.05, 0.65, 0.);
        }
        assert_eq!(drop.strength, 0.);
    }

    #[test]
    fn shower_off_keeps_a_visible_tail_then_stops_audio_and_neighbor_lures() {
        let mut app = app();
        let shower = find_prop(&mut app, PropKind::Shower);
        app.world_mut()
            .get_mut::<InteractiveProp>(shower)
            .unwrap()
            .activate();
        frames(&mut app, 120);
        let before = app.world().get::<InteractiveProp>(shower).unwrap().clone();
        assert!(before.water_level > 0.5);
        let valve = app
            .world_mut()
            .query::<(Entity, &PropPart)>()
            .iter(app.world())
            .find(|(_, part)| part.owner == shower && matches!(part.role, PartRole::Valve))
            .unwrap()
            .0;
        let open_valve = *app.world().get::<Transform>(valve).unwrap();
        app.world_mut()
            .get_mut::<InteractiveProp>(shower)
            .unwrap()
            .activate();
        app.update();
        let prop = app.world().get::<InteractiveProp>(shower).unwrap();
        assert!(!prop.active);
        assert!(prop.audio_level() > 0.7);
        assert_ne!(*app.world().get::<Transform>(valve).unwrap(), open_valve);
        assert!(
            app.world_mut()
                .query::<(&PropPart, &Visibility)>()
                .iter(app.world())
                .any(|(part, visibility)| part.owner == shower
                    && matches!(part.role, PartRole::Drop(_))
                    && *visibility == Visibility::Inherited)
        );
        frames(&mut app, 360);
        assert_eq!(
            app.world()
                .get::<InteractiveProp>(shower)
                .unwrap()
                .audio_level(),
            0.
        );
        assert!(
            app.world_mut()
                .query::<(&PropPart, &Visibility)>()
                .iter(app.world())
                .filter(|(part, _)| part.owner == shower
                    && matches!(
                        part.role,
                        PartRole::Drop(_)
                            | PartRole::Jet(_)
                            | PartRole::Splash(_)
                            | PartRole::Ripple(_, _)
                    ))
                .all(|(_, visibility)| *visibility == Visibility::Hidden)
        );
        let neighbor = app
            .world_mut()
            .query_filtered::<Entity, With<Neighbor>>()
            .single(app.world())
            .unwrap();
        let mut npc = Neighbor::default();
        npc.body.pos = before.position - Vec3::Y * 0.5 + Vec3::Z;
        let target = npc.target;
        *app.world_mut().get_mut::<Neighbor>(neighbor).unwrap() = npc;
        frames(&mut app, 150);
        assert_eq!(
            app.world().get::<Neighbor>(neighbor).unwrap().target,
            target
        );
        app.world_mut()
            .get_mut::<InteractiveProp>(shower)
            .unwrap()
            .activate();
        frames(&mut app, 90);
        assert_eq!(
            app.world().get::<Neighbor>(neighbor).unwrap().target,
            before.position
        );
    }

    #[test]
    fn every_interaction_animates_with_fixed_entity_and_material_counts() {
        let mut app = app();
        app.world_mut()
            .resource_mut::<crate::LaunchOptions>()
            .reduced_motion = true;
        let roots: Vec<_> = app
            .world_mut()
            .query::<(Entity, &InteractiveProp, &Transform)>()
            .iter(app.world())
            .map(|(entity, prop, transform)| (entity, prop.kind, *transform))
            .collect();
        let parts: HashMap<_, _> = app
            .world_mut()
            .query::<(Entity, &PropPart, &Transform)>()
            .iter(app.world())
            .map(|(entity, part, transform)| (entity, (part.owner, *transform)))
            .collect();
        let count = app.world().entities().len();
        let material_count = app.world().resource::<Assets<StandardMaterial>>().len();
        assert!(
            material_count > 0,
            "fixture finishes were not prepared after spawning"
        );
        for (entity, _, _) in &roots {
            app.world_mut()
                .get_mut::<InteractiveProp>(*entity)
                .unwrap()
                .activate();
        }
        app.update();
        for (entity, _, _) in &roots {
            let prop = app.world().get::<InteractiveProp>(*entity).unwrap();
            assert!(
                prop.amount > 0. && prop.amount < 1.,
                "interaction snapped for {:?}",
                prop.kind
            );
        }
        let mut responded = BTreeSet::new();
        // Observe the whole transition: a momentary button may already have
        // returned to its rest pose by an arbitrary later sample.
        for _ in 0..21 {
            for (entity, _, rest) in &roots {
                let root_changed = app.world().get::<Transform>(*entity).unwrap() != rest;
                let child_changed = parts.iter().any(|(part, (owner, rest))| {
                    owner == entity && app.world().get::<Transform>(*part).unwrap() != rest
                });
                if root_changed || child_changed {
                    responded.insert(*entity);
                }
            }
            app.update();
        }
        for (entity, kind, _) in &roots {
            assert!(
                responded.contains(entity),
                "{kind:?} has no animated response"
            );
        }
        frames(&mut app, 300);
        assert_eq!(app.world().entities().len(), count);
        assert_eq!(
            app.world().resource::<Assets<StandardMaterial>>().len(),
            material_count
        );
    }

    #[test]
    fn doorbell_button_depresses_returns_and_retriggers_without_snapping() {
        let mut app = app();
        let bell = find_prop(&mut app, PropKind::Doorbell);
        let point = app.world().get::<InteractiveProp>(bell).unwrap().aim();
        let player = app
            .world_mut()
            .query_filtered::<Entity, With<Player>>()
            .single(app.world())
            .unwrap();
        {
            let mut player = app.world_mut().get_mut::<Player>(player).unwrap();
            *player = Player::new(point.with_y(FLOOR_Y) + Vec3::Z * 1.5);
            aim_at(&mut player, point);
        }
        let button = app
            .world_mut()
            .query::<(Entity, &PropPart)>()
            .iter(app.world())
            .find(|(_, part)| part.owner == bell && matches!(part.role, PartRole::Button))
            .unwrap()
            .0;
        let rest = *app.world().get::<Transform>(button).unwrap();
        assert!(app.world().get::<Visibility>(button).is_some());
        for _ in 0..2 {
            app.world_mut().resource_mut::<Messages<SoundCue>>().clear();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyE);
            assert_eq!(*app.world().get::<Transform>(button).unwrap(), rest);
            app.update();
            let pressed = app.world().get::<Transform>(button).unwrap().translation.z;
            assert!(
                pressed < rest.translation.z && pressed > rest.translation.z - 0.045,
                "button did not ease into its press: rest {}, pressed {pressed}",
                rest.translation.z
            );
            assert_eq!(
                app.world_mut()
                    .resource_mut::<Messages<SoundCue>>()
                    .drain()
                    .collect::<Vec<_>>(),
                vec![SoundCue::Ring]
            );
            // Holding the same E edge cannot ring again.
            app.update();
            assert!(
                app.world_mut()
                    .resource_mut::<Messages<SoundCue>>()
                    .drain()
                    .next()
                    .is_none()
            );
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            let before = *app.world().get::<Transform>(button).unwrap();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyE);
            assert_eq!(*app.world().get::<Transform>(button).unwrap(), before);
            app.update();
            let retriggered = app.world().get::<Transform>(button).unwrap().translation.z;
            assert!(retriggered < before.translation.z && retriggered > rest.translation.z - 0.045);
            assert_eq!(
                app.world_mut()
                    .resource_mut::<Messages<SoundCue>>()
                    .drain()
                    .collect::<Vec<_>>(),
                vec![SoundCue::Ring]
            );
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            frames(&mut app, 120);
            assert_eq!(*app.world().get::<Transform>(button).unwrap(), rest);
        }
    }

    #[test]
    fn pause_scene_and_result_freeze_water_and_control_parts() {
        let mut app = app();
        let shower = find_prop(&mut app, PropKind::Shower);
        app.world_mut()
            .get_mut::<InteractiveProp>(shower)
            .unwrap()
            .activate();
        frames(&mut app, 40);
        for state in 0..3 {
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                session.paused = state == 0;
                session.in_scene = state == 1;
                session.outcome = if state == 2 {
                    Outcome::Caught
                } else {
                    Outcome::Exploring
                };
            }
            let before = app.world().get::<InteractiveProp>(shower).unwrap().clone();
            let parts: Vec<_> = app
                .world_mut()
                .query::<(Entity, &PropPart, &Transform)>()
                .iter(app.world())
                .filter(|(_, part, _)| part.owner == shower)
                .map(|(entity, _, transform)| (entity, *transform))
                .collect();
            frames(&mut app, 20);
            let after = app.world().get::<InteractiveProp>(shower).unwrap();
            assert_eq!(after.age, before.age);
            assert_eq!(after.pressure, before.pressure);
            assert_eq!(after.water_level, before.water_level);
            for (entity, transform) in parts {
                assert_eq!(*app.world().get::<Transform>(entity).unwrap(), transform);
            }
        }
    }

    #[test]
    fn snapshots_are_authored_sorted_persistent_and_bind_the_loaded_attempt() {
        let mut app = app();
        let shower = find_prop(&mut app, PropKind::Shower);
        let dial = find_prop(&mut app, PropKind::Dial);
        let phone = find_prop(&mut app, PropKind::Telephone);
        for entity in [shower, dial, phone] {
            app.world_mut()
                .get_mut::<InteractiveProp>(entity)
                .unwrap()
                .activate();
        }
        let snapshots = capture_props(app.world_mut());
        assert!(snapshots.windows(2).all(|pair| pair[0].id < pair[1].id));
        let phone_id = app.world().get::<InteractiveProp>(phone).unwrap().id;
        assert!(snapshots.iter().all(|snapshot| snapshot.id != phone_id));
        let plan = app.world().resource::<crate::world::HousePlan>();
        for snapshot in &snapshots {
            assert!(PropKind::from_piece(plan.pieces[snapshot.id].name).is_some());
        }
        assert!(
            serde_json::from_str::<Vec<PropSnapshot>>(&serde_json::to_string(&snapshots).unwrap())
                .unwrap()
                == snapshots
        );
        restore_props(app.world_mut(), &snapshots, 42).unwrap();
        assert_eq!(capture_props(app.world_mut()), snapshots);
        assert!(!app.world().get::<InteractiveProp>(phone).unwrap().active);
        assert!(
            app.world()
                .get::<InteractiveProp>(shower)
                .unwrap()
                .audio_level()
                > 0.9
        );
        app.world_mut().resource_mut::<Session>().attempts = 42;
        app.update();
        assert_eq!(capture_props(app.world_mut()), snapshots);
        restore_props(app.world_mut(), &[], 43).unwrap();
        app.world_mut().resource_mut::<Session>().attempts = 43;
        app.update();
        assert!(
            app.world_mut()
                .query::<&InteractiveProp>()
                .iter(app.world())
                .all(|prop| prop.active == (prop.kind == PropKind::Lamp)
                    && prop.dial == 0
                    && prop.attempt == 43)
        );
        assert_eq!(
            app.world()
                .get::<InteractiveProp>(shower)
                .unwrap()
                .audio_level(),
            0.
        );
    }

    #[test]
    fn restore_rejects_all_invalid_input_before_mutating_any_fixture() {
        let mut app = app();
        let shower = find_prop(&mut app, PropKind::Shower);
        app.world_mut()
            .get_mut::<InteractiveProp>(shower)
            .unwrap()
            .activate();
        frames(&mut app, 40);
        let before = capture_props(app.world_mut());
        let first = before[0].clone();
        let invalid = [
            vec![first.clone(), first.clone()],
            vec![PropSnapshot {
                id: usize::MAX,
                ..first.clone()
            }],
            vec![PropSnapshot {
                dial: 3,
                ..first.clone()
            }],
        ];
        let prop_before = app.world().get::<InteractiveProp>(shower).unwrap().clone();
        let pose_before = *app.world().get::<Transform>(shower).unwrap();
        for snapshots in invalid {
            assert!(validate_props(app.world_mut(), &snapshots).is_err());
            assert!(restore_props(app.world_mut(), &snapshots, 900).is_err());
            assert_eq!(capture_props(app.world_mut()), before);
            let prop = app.world().get::<InteractiveProp>(shower).unwrap();
            assert_eq!(prop.amount, prop_before.amount);
            assert_eq!(prop.pressure, prop_before.pressure);
            assert_eq!(prop.age, prop_before.age);
            assert_eq!(prop.attempt, prop_before.attempt);
            assert_eq!(*app.world().get::<Transform>(shower).unwrap(), pose_before);
        }
        let shower_id = prop_before.id;
        assert!(
            validate_props(
                app.world_mut(),
                &[PropSnapshot {
                    id: shower_id,
                    active: true,
                    dial: 1
                }]
            )
            .is_err()
        );
    }

    #[test]
    fn bathroom_showcase_starts_with_visible_pressurized_water() {
        let mut app = app_with_options(crate::LaunchOptions {
            showcase: true,
            inspect: Some(crate::Inspection::Bathroom),
            ..default()
        });
        let shower = find_prop(&mut app, PropKind::Shower);
        let prop = app.world().get::<InteractiveProp>(shower).unwrap();
        assert!(prop.active && prop.pressure > 0.9 && prop.water_level > 0.9);
        let visible_drops = app
            .world_mut()
            .query::<(&PropPart, &Visibility)>()
            .iter(app.world())
            .filter(|(part, visibility)| {
                part.owner == shower
                    && matches!(part.role, PartRole::Drop(_))
                    && **visibility == Visibility::Inherited
            })
            .count();
        assert_eq!(visible_drops, 48);
    }
    #[test]
    fn every_household_target_has_a_clear_approach_without_standing_in_furniture() {
        let plan = crate::world::HousePlan::default();
        for piece in &plan.pieces {
            let Some(kind) = PropKind::from_piece(piece.name) else {
                continue;
            };
            let prop = InteractiveProp::new(kind, piece, 0);
            let floor = FLOOR_Y + 0.002 + ((prop.position.y - FLOOR_Y) / STOREY).floor() * STOREY;
            let mut reachable = false;
            for radius in [0.8, 1.3, 1.8, 2.2] {
                for i in 0..32 {
                    let angle = i as f32 * std::f32::consts::TAU / 32.;
                    let mut p = Player::new(Vec3::new(
                        prop.position.x + angle.sin() * radius,
                        floor,
                        prop.position.z + angle.cos() * radius,
                    ));
                    aim_at(&mut p, prop.aim());
                    if !plan.colliders.iter().any(|c| p.aabb().overlaps(c))
                        && can_interact(&p, prop.aim(), &plan.colliders)
                    {
                        reachable = true;
                    }
                }
            }
            assert!(
                reachable,
                "{} {:?} has no reachable interaction at {:?}",
                piece.name, kind, piece.transform.translation
            );
        }
    }
    #[test]
    fn every_authored_household_object_responds_to_the_actual_e_handler() {
        let mut app = app();
        let plan = crate::world::HousePlan::default();
        let player_id = app
            .world_mut()
            .query_filtered::<Entity, With<Player>>()
            .single(app.world())
            .unwrap();
        let ids: Vec<_> = app
            .world_mut()
            .query_filtered::<Entity, With<InteractiveProp>>()
            .iter(app.world())
            .collect();
        for id in ids {
            let prop = app.world().get::<InteractiveProp>(id).unwrap();
            let kind = prop.kind;
            let target = prop.aim();
            let position = prop.position;
            let before = prop.active;
            let floor = FLOOR_Y + 0.002 + ((position.y - FLOOR_Y) / STOREY).floor() * STOREY;
            let mut approach = None;
            for radius in [0.8, 1.3, 1.8, 2.2] {
                for i in 0..32 {
                    let angle = i as f32 * std::f32::consts::TAU / 32.;
                    let mut p = Player::new(Vec3::new(
                        position.x + angle.sin() * radius,
                        floor,
                        position.z + angle.cos() * radius,
                    ));
                    aim_at(&mut p, target);
                    if !plan.colliders.iter().any(|c| p.aabb().overlaps(c))
                        && can_interact(&p, target, &plan.colliders)
                    {
                        approach = Some(p);
                        break;
                    }
                }
                if approach.is_some() {
                    break;
                }
            }
            *app.world_mut().get_mut::<Player>(player_id).unwrap() =
                approach.expect("clear authored approach");
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(KeyCode::KeyE);
            app.update();
            let prop = app.world().get::<InteractiveProp>(id).unwrap();
            if matches!(
                kind,
                PropKind::Telephone | PropKind::Doorbell | PropKind::Apple | PropKind::Dial
            ) {
                assert!(prop.active, "{kind:?} did not activate at {position:?}");
            } else {
                assert_ne!(
                    prop.active, before,
                    "{kind:?} did not toggle at {position:?}"
                );
            }
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
        }
    }
    #[test]
    fn real_ecs_tv_attracts_neighbor_and_paused_props_freeze_then_retry_resets() {
        let mut app = app();
        let tv = app
            .world_mut()
            .query::<(Entity, &InteractiveProp)>()
            .iter(app.world())
            .find(|(_, p)| p.kind == PropKind::Television)
            .map(|(e, _)| e)
            .unwrap();
        let target = app.world().get::<InteractiveProp>(tv).unwrap().aim();
        let player_id = app
            .world_mut()
            .query_filtered::<Entity, With<Player>>()
            .single(app.world())
            .unwrap();
        let mut p = app.world_mut().get_mut::<Player>(player_id).unwrap();
        p.pos = Vec3::new(-8., FLOOR_Y, 2.5);
        aim_at(&mut p, target);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();
        assert!(app.world().get::<InteractiveProp>(tv).unwrap().active);
        assert_eq!(
            app.world_mut()
                .query::<&Neighbor>()
                .single(app.world())
                .unwrap()
                .state,
            crate::ai::AlertState::Investigate
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut().resource_mut::<Session>().paused = true;
        let age = app.world().get::<InteractiveProp>(tv).unwrap().age;
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(app.world().get::<InteractiveProp>(tv).unwrap().age, age);
        app.world_mut().resource_mut::<Session>().paused = false;
        app.world_mut().resource_mut::<Session>().attempts += 1;
        app.update();
        assert!(!app.world().get::<InteractiveProp>(tv).unwrap().active);
        assert!(
            app.world_mut()
                .query::<&InteractiveProp>()
                .iter(app.world())
                .filter(|p| p.kind == PropKind::Lamp)
                .all(|p| p.active)
        );
    }
    #[test]
    fn water_particles_are_bounded_and_door_animation_settles_without_drift() {
        let mut app = app();
        let ids: Vec<_> = app
            .world_mut()
            .query::<(Entity, &InteractiveProp)>()
            .iter(app.world())
            .map(|(e, _)| e)
            .collect();
        let count = app.world().entities().len();
        for &id in &ids {
            app.world_mut()
                .get_mut::<InteractiveProp>(id)
                .unwrap()
                .activate();
        }
        for _ in 0..120 {
            app.update();
        }
        assert_eq!(app.world().entities().len(), count);
        for &id in &ids {
            app.world_mut()
                .get_mut::<InteractiveProp>(id)
                .unwrap()
                .active = false;
        }
        for _ in 0..120 {
            app.update();
        }
        for &id in &ids {
            let p = app.world().get::<InteractiveProp>(id).unwrap();
            assert!(p.amount < 0.001, "{:?} failed to settle", p.kind);
            let tf = app.world().get::<Transform>(id).unwrap();
            assert!(tf.translation.distance(p.rest.translation) < 0.001);
        }
    }
    #[test]
    fn interactions_change_state_and_timed_distractions_can_be_retriggered() {
        let piece = Piece {
            name: "Telephone",
            transform: Transform::IDENTITY,
            paint: Paint::Black,
            shape: Shape::Box,
        };
        let mut phone = InteractiveProp::new(PropKind::Telephone, &piece, 0);
        phone.activate();
        phone.age = 5.;
        phone.activate();
        assert!(phone.active);
        assert_eq!(phone.age, 0.);
        let mut lamp = InteractiveProp::new(PropKind::Lamp, &piece, 1);
        assert!(lamp.active);
        lamp.activate();
        assert!(!lamp.active);
        lamp.activate();
        assert!(lamp.active);
        let mut dial = InteractiveProp::new(PropKind::Dial, &piece, 2);
        for expected in [1, 2, 0] {
            dial.activate();
            assert_eq!(dial.dial, expected);
        }
    }
    #[test]
    fn authored_house_has_interactions_across_all_main_floors() {
        let plan = crate::world::HousePlan::default();
        let interactive: Vec<_> = plan
            .pieces
            .iter()
            .filter(|p| PropKind::from_piece(p.name).is_some())
            .collect();
        assert!(
            interactive.len() >= 35,
            "{} interactive household objects",
            interactive.len()
        );
        for name in [
            "CRT screen",
            "Telephone",
            "Sink",
            "Shower valve",
            "Dresser drawer",
            "Wardrobe doors",
            "Signal dial",
            "Porch doorbell",
        ] {
            assert!(interactive.iter().any(|p| p.name == name), "missing {name}");
        }
    }
}
