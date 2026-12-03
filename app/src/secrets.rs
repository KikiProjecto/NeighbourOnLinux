//! Original, optional quiet-shift pressure trim in the existing ventilation alcove.
//! No collision, inventory, circuit, door prerequisite, or escape state is changed here.
use crate::{
    audio::SoundCue,
    basement::{ROOMS, UndergroundMesh},
    game::{
        Art, GameSet, InteractionSet, Outcome, Session, can_interact, install_interactions,
        take_use_input,
    },
    player::Player,
    world::{CollisionWorld, HousePlan, Paint, Shape},
};
use bevy::{ecs::system::SystemParam, prelude::*};

const BALANCE: [u8; 3] = [1, 2, 0];
// Looking into the south-facing recess (+Z), screen-left is world +X.
const WHEEL_X: [f32; 3] = [0.5, 0., -0.5];
const WHEEL_Z: f32 = 3.535;
const WHEEL_LABELS: [&str; 3] = ["I", "II", "III"];
const CLUE: &str = "Quiet-shift balance card: left / middle / right = 1 / 2 / 0. A hollow ring means zero; count the raised strokes. Each wheel cycles 0 > 1 > 2 > 0. Reset below whenever you like.";
const RECORD: &str = "Quiet-shift record / M. Vale: \"Set the returns so we can hear the kettle. This trim only quiets the fan; the vault case still needs all three corridor breakers. Leave a cup for the next shift.\"";

/// Save these stable fields; bind `attempt` to the restored `Session.attempts`.
/// Animation and focus are deliberately transient.
#[derive(Resource, Clone, Debug, PartialEq, Eq)]
pub struct SecretProgress {
    pub dials: [u8; 3],
    pub discovered: bool,
    pub opened: bool,
    pub collected: bool,
    pub attempt: u32,
}

impl Default for SecretProgress {
    fn default() -> Self {
        Self {
            dials: [0; 3],
            discovered: false,
            opened: false,
            collected: false,
            attempt: 1,
        }
    }
}

impl SecretProgress {
    /// Attach restored progress to its session without discarding any saved fields.
    pub fn bind_attempt(&mut self, attempt: u32) {
        self.attempt = attempt;
    }
}

/// Runs within presentation, after the existing core/basement/household handlers.
/// Save after this set (or after all of `GameSet::Presentation`).
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SecretsSet {
    Update,
}

pub struct SecretsPlugin;

impl Plugin for SecretsPlugin {
    fn build(&self, app: &mut App) {
        install_interactions(app);
        app.init_resource::<SecretProgress>()
            .init_resource::<SecretAnimation>()
            .add_systems(Startup, setup.after(GameSet::Setup))
            .add_systems(Update, interact.in_set(InteractionSet::Secrets))
            .add_systems(
                Update,
                animate
                    .in_set(SecretsSet::Update)
                    .in_set(GameSet::Presentation)
                    .after(GameSet::Interact),
            );
    }
}

#[derive(Resource, Default)]
struct SecretAnimation {
    attempt: Option<u32>,
    amount: f32,
}

#[derive(Component)]
struct PanelVisual {
    rest: Transform,
    hinge: Vec3,
}

#[derive(Component)]
struct WheelRotor(usize);

#[derive(Component)]
struct MaintenanceRecord {
    original: bool,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Clue,
    Dial(usize),
    Reset,
    Record,
}

impl Target {
    fn local_point(self) -> Option<Vec3> {
        Some(match self {
            Self::Clue => Vec3::new(0., 2.55, 3.49),
            Self::Dial(index) => Vec3::new(*WHEEL_X.get(index)?, 0.47, WHEEL_Z),
            Self::Reset => Vec3::new(0., 0.16, 3.54),
            Self::Record => Vec3::new(0., 1.48, 3.54),
        })
    }

    fn available(self, progress: &SecretProgress, animation: &SecretAnimation) -> bool {
        match self {
            Self::Clue => true,
            Self::Dial(index) => index < 3 && !progress.opened,
            Self::Reset => !progress.opened,
            Self::Record => progress.opened && animation.amount >= 0.92,
        }
    }

    fn radius(self) -> f32 {
        match self {
            Self::Clue => 0.3,
            Self::Dial(_) => 0.135,
            Self::Reset => 0.085,
            Self::Record => 0.19,
        }
    }

    fn prompt(self, progress: &SecretProgress) -> String {
        match self {
            Self::Clue => "[E] Read the quiet-shift balance card".into(),
            Self::Dial(index) => format!(
                "[E] Turn pressure wheel {} ({} > {})",
                WHEEL_LABELS[index],
                progress.dials[index],
                (progress.dials[index] % 3 + 1) % 3,
            ),
            Self::Reset => "[E] Reset the three pressure wheels".into(),
            Self::Record if progress.collected => "[E] Re-read the quiet-shift carbon copy".into(),
            Self::Record => "[E] Read and collect the quiet-shift record".into(),
        }
    }
}

fn part(
    commands: &mut Commands,
    art: &Art,
    parent: Entity,
    position: Vec3,
    size: Vec3,
    paint: Paint,
) -> Entity {
    art.child(commands, parent, position, size, paint, Shape::Box)
}

/// Raised monochrome strokes: zero is an empty square ring, never an absent mark.
fn count_marks(
    commands: &mut Commands,
    art: &Art,
    parent: Entity,
    name: String,
    position: Vec3,
    count: u8,
) {
    let root = commands
        .spawn((
            Name::new(name),
            Transform::from_translation(position),
            Visibility::Inherited,
        ))
        .id();
    commands.entity(parent).add_child(root);
    if count == 0 {
        for (offset, size) in [
            (Vec3::new(-0.025, 0., 0.), Vec3::new(0.012, 0.07, 0.01)),
            (Vec3::new(0.025, 0., 0.), Vec3::new(0.012, 0.07, 0.01)),
            (Vec3::new(0., -0.029, 0.), Vec3::new(0.05, 0.012, 0.01)),
            (Vec3::new(0., 0.029, 0.), Vec3::new(0.05, 0.012, 0.01)),
        ] {
            part(commands, art, root, offset, size, Paint::Cream);
        }
    } else {
        for index in 0..count {
            part(
                commands,
                art,
                root,
                Vec3::X * (f32::from(index) - f32::from(count - 1) * 0.5) * 0.026,
                Vec3::new(0.014, 0.07, 0.01),
                Paint::Cream,
            );
        }
    }
}

fn setup(
    mut commands: Commands,
    art: Res<Art>,
    plan: Res<HousePlan>,
    geometry: Query<(Entity, &Name, &Transform)>,
) {
    let Some(panel) = plan
        .pieces
        .iter()
        .find(|p| p.name == "Hidden service panel")
    else {
        return;
    };
    // Mark the actual authored leaf and latch; never spawn a second panel.
    if !geometry
        .iter()
        .any(|(_, name, _)| name.as_str() == panel.name)
    {
        return;
    }
    let hinge = panel.transform.translation + Vec3::Y * panel.transform.scale.y * 0.5;
    for (entity, name, transform) in &geometry {
        if matches!(
            name.as_str(),
            "Hidden service panel" | "Hidden service panel latch"
        ) {
            commands.entity(entity).insert(PanelVisual {
                rest: *transform,
                hinge,
            });
        }
    }

    let room = ROOMS[8].center();
    let root = commands
        .spawn((
            Name::new("Quiet-shift pressure trim"),
            Transform::from_translation(room),
            Visibility::Inherited,
            UndergroundMesh {
                center: room + Vec3::new(0., 1.5, 3.45),
                radius: 1.7,
            },
        ))
        .id();

    for (index, x) in WHEEL_X.into_iter().enumerate() {
        let target = Target::Dial(index);
        let position = target.local_point().expect("authored wheel index");
        let plate = part(
            &mut commands,
            &art,
            root,
            Vec3::new(x, 0.49, 3.58),
            Vec3::new(0.44, 0.55, 0.035),
            Paint::Black,
        );
        commands.entity(plate).insert(target);
        count_marks(
            &mut commands,
            &art,
            root,
            format!("Pressure wheel {} identity", index + 1),
            Vec3::new(x, 0.72, 3.55),
            index as u8 + 1,
        );
        for value in 0..3 {
            let angle = f32::from(value) * std::f32::consts::TAU / 3.;
            count_marks(
                &mut commands,
                &art,
                root,
                format!("Pressure wheel {} index {value}", index + 1),
                Vec3::new(x + angle.sin() * 0.193, 0.47 + angle.cos() * 0.193, 3.55),
                value,
            );
        }

        let rotor = commands
            .spawn((
                Name::new(format!("Pressure handwheel {}", WHEEL_LABELS[index])),
                Transform::from_translation(position),
                Visibility::Inherited,
                WheelRotor(index),
            ))
            .id();
        commands.entity(root).add_child(rotor);
        // Twelve rim segments and three spokes read as a handwheel, not a button.
        for segment in 0..12 {
            let angle = segment as f32 * std::f32::consts::TAU / 12.;
            let id = part(
                &mut commands,
                &art,
                rotor,
                Vec3::new(angle.sin() * 0.12, angle.cos() * 0.12, 0.),
                Vec3::new(0.073, 0.025, 0.035),
                Paint::Metal,
            );
            commands.entity(id).insert(
                Transform::from_xyz(angle.sin() * 0.12, angle.cos() * 0.12, 0.)
                    .with_rotation(Quat::from_rotation_z(-angle))
                    .with_scale(Vec3::new(0.073, 0.025, 0.035)),
            );
        }
        for spoke in 0..3 {
            let angle = spoke as f32 * std::f32::consts::TAU / 3.;
            let id = part(
                &mut commands,
                &art,
                rotor,
                Vec3::ZERO,
                Vec3::ONE,
                Paint::Metal,
            );
            commands.entity(id).insert(
                Transform::from_xyz(angle.sin() * 0.06, angle.cos() * 0.06, 0.)
                    .with_rotation(Quat::from_rotation_z(-angle))
                    .with_scale(Vec3::new(0.022, 0.12, 0.035)),
            );
        }
        art.child(
            &mut commands,
            rotor,
            Vec3::new(0., 0., -0.008),
            Vec3::new(0.043, 0.043, 0.028),
            Paint::Cream,
            Shape::Sphere,
        );
        part(
            &mut commands,
            &art,
            rotor,
            Vec3::new(0., 0.105, -0.025),
            Vec3::new(0.033, 0.1, 0.018),
            Paint::Cream,
        );
    }

    let card = part(
        &mut commands,
        &art,
        root,
        Vec3::new(0., 2.55, 3.52),
        Vec3::new(1.28, 0.33, 0.035),
        Paint::DarkWood,
    );
    commands
        .entity(card)
        .insert((Name::new("Quiet-shift balance card"), Target::Clue));
    for (index, value) in BALANCE.into_iter().enumerate() {
        let x = (1. - index as f32) * 0.4;
        count_marks(
            &mut commands,
            &art,
            root,
            format!("Balance card wheel {}", index + 1),
            Vec3::new(x, 2.64, 3.49),
            index as u8 + 1,
        );
        count_marks(
            &mut commands,
            &art,
            root,
            format!("Balance card target {value}"),
            Vec3::new(x, 2.48, 3.49),
            value,
        );
    }
    let reset = part(
        &mut commands,
        &art,
        root,
        Vec3::new(0., 0.16, 3.565),
        Vec3::new(0.17, 0.09, 0.055),
        Paint::Metal,
    );
    commands
        .entity(reset)
        .insert((Name::new("Pressure trim reset catch"), Target::Reset));

    // The carbon copy stays in the recess so a collected note can be read again.
    let copy = part(
        &mut commands,
        &art,
        root,
        Vec3::new(0., 1.48, 3.565),
        Vec3::new(0.43, 0.57, 0.012),
        Paint::Cream,
    );
    commands.entity(copy).insert((
        Name::new("Quiet-shift carbon copy"),
        Target::Record,
        MaintenanceRecord { original: false },
        Visibility::Hidden,
    ));
    let page = commands
        .spawn((
            Name::new("Quiet-shift maintenance record"),
            Transform::from_xyz(0., 1.48, 3.54),
            Visibility::Hidden,
            MaintenanceRecord { original: true },
        ))
        .id();
    commands.entity(root).add_child(page);
    part(
        &mut commands,
        &art,
        page,
        Vec3::ZERO,
        Vec3::new(0.39, 0.53, 0.012),
        Paint::White,
    );
    for line in 0..5 {
        part(
            &mut commands,
            &art,
            page,
            Vec3::new(-0.02, 0.16 - line as f32 * 0.065, -0.012),
            Vec3::new(if line == 4 { 0.15 } else { 0.29 }, 0.012, 0.008),
            Paint::Black,
        );
    }
}

fn focused(player: &Player, target: Target, collision: &CollisionWorld) -> Option<f32> {
    let point = ROOMS[8].center() + target.local_point()?;
    let delta = point - player.eye();
    let forward = player.forward();
    if !delta.is_finite() || !forward.is_finite() || !can_interact(player, point, &collision.solids)
    {
        return None;
    }
    // The core cone supplies reach/occlusion; a small reticle footprint keeps
    // adjacent wheels and empty gaps distinct even at arm's length.
    let along = delta.dot(forward);
    let miss = (delta - forward * along).length();
    (along > 0. && miss <= target.radius() && forward.dot(delta.normalize_or_zero()) >= 0.97)
        .then_some(miss)
}

#[derive(SystemParam)]
struct SecretContext<'w> {
    animation: Res<'w, SecretAnimation>,
    collision: Res<'w, CollisionWorld>,
}

fn interact(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut session: ResMut<Session>,
    mut progress: ResMut<SecretProgress>,
    context: SecretContext,
    players: Query<&Player>,
    targets: Query<&Target>,
    mut sound: MessageWriter<SoundCue>,
) {
    let SecretContext {
        animation,
        collision,
    } = context;
    // Retry/new game must reset even on the pause or result screen.
    if progress.attempt != session.attempts {
        *progress = SecretProgress::default();
        progress.bind_attempt(session.attempts);
        return;
    }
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
    let Some((target, _)) = targets
        .iter()
        .copied()
        .filter(|target| target.available(&progress, &animation))
        .filter_map(|target| focused(player, target, &collision).map(|score| (target, score)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
    else {
        return;
    };
    session.prompt = target.prompt(&progress);
    if !take_use_input(&mut keys) {
        return;
    }
    progress.discovered = true;
    let cue = match target {
        Target::Clue => {
            session.tell(CLUE);
            session.notice_for = 12.;
            SoundCue::Read
        }
        Target::Dial(index) => {
            progress.dials[index] = (progress.dials[index] % 3 + 1) % 3;
            if progress.dials == BALANCE {
                progress.opened = true;
                session.tell("The returns settle into a quiet hum. The service panel lifts; a maintenance record is tucked behind it.");
                SoundCue::Door
            } else {
                session.tell(format!(
                    "Quiet-shift wheels: {} / {} / {}. Compare the raised marks with the card above; the reset catch is below.",
                    progress.dials[0], progress.dials[1], progress.dials[2],
                ));
                SoundCue::Toggle
            }
        }
        Target::Reset => {
            progress.dials = [0; 3];
            session.tell(
                "All three pressure wheels are back at zero. The balance card remains above them.",
            );
            SoundCue::Toggle
        }
        Target::Record => {
            let first = !progress.collected;
            progress.collected = true;
            session.tell(RECORD);
            session.notice_for = 14.;
            if first {
                SoundCue::Pickup
            } else {
                SoundCue::Read
            }
        }
    };
    sound.write(cue);
}

fn animate(
    time: Res<Time>,
    session: Res<Session>,
    progress: Res<SecretProgress>,
    mut animation: ResMut<SecretAnimation>,
    mut panels: Query<(&PanelVisual, &mut Transform)>,
    mut wheels: Query<(&WheelRotor, &mut Transform), Without<PanelVisual>>,
    mut records: Query<(&MaintenanceRecord, &mut Visibility)>,
) {
    let reset = animation.attempt != Some(progress.attempt);
    if reset {
        animation.attempt = Some(progress.attempt);
        animation.amount = f32::from(progress.opened);
    } else if session.paused || session.in_scene || session.outcome != Outcome::Exploring {
        return;
    } else {
        let wanted = f32::from(progress.opened);
        animation.amount += (wanted - animation.amount) * (1. - (-7. * time.delta_secs()).exp());
        if (wanted - animation.amount).abs() < 0.0005 {
            animation.amount = wanted;
        }
    }
    let swing = Quat::from_rotation_x(animation.amount * 1.35);
    for (panel, mut transform) in &mut panels {
        let mut pose = panel.rest;
        pose.translation = panel.hinge + swing * (panel.rest.translation - panel.hinge);
        pose.rotation = swing * panel.rest.rotation;
        transform.set_if_neq(pose);
    }
    for (wheel, mut transform) in &mut wheels {
        if let Some(value) = progress.dials.get(wheel.0) {
            let mut pose = *transform;
            pose.rotation =
                Quat::from_rotation_z(-f32::from(value % 3) * std::f32::consts::TAU / 3.);
            transform.set_if_neq(pose);
        }
    }
    for (record, mut visibility) in &mut records {
        visibility.set_if_neq(
            if progress.opened
                && (!record.original || !progress.collected)
                && animation.amount >= 0.92
            {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        LaunchOptions,
        basement::{self, BasementPlugin, BasementProgress, FLOOR},
        game::NeighborhoodPlugin,
        items::{Inventory, ItemKind, MysteryDoor, Pickup, PuzzleProgress},
        props::PropsPlugin,
        world::{Aabb, BASEMENT_DOOR, FLOOR_Y, FREEZER, GENERATOR, WINDMILL_SWITCH},
    };
    use std::time::Duration;

    fn app() -> App {
        app_with_plugin_order(false)
    }

    fn app_with_plugin_order(reversed: bool) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_secs_f32(1. / 60.),
            ))
            .insert_resource(LaunchOptions {
                quiet: true,
                ..default()
            })
            .insert_resource(crate::ui::AppScreen::Gameplay)
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<Font>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<bevy::input::mouse::AccumulatedMouseMotion>();
        if reversed {
            app.add_plugins((
                SecretsPlugin,
                PropsPlugin,
                BasementPlugin,
                NeighborhoodPlugin,
            ));
        } else {
            app.add_plugins((
                NeighborhoodPlugin,
                BasementPlugin,
                PropsPlugin,
                SecretsPlugin,
            ));
        }
        // Exercise real startup/interaction/presentation systems without AI
        // movement or fixed physics changing the deliberate test approach.
        app.configure_sets(FixedUpdate, GameSet::Simulation.run_if(|| false));
        app.update();
        app.update();
        app
    }

    fn player_id(app: &mut App) -> Entity {
        app.world_mut()
            .query_filtered::<Entity, With<Player>>()
            .single(app.world())
            .unwrap()
    }

    fn aim(app: &mut App, feet: Vec3, point: Vec3) {
        let id = player_id(app);
        let mut player = app.world_mut().get_mut::<Player>(id).unwrap();
        *player = Player::new(feet);
        let direction = (point - player.eye()).normalize();
        player.yaw = (-direction.x).atan2(-direction.z);
        player.pitch = direction.y.asin();
    }

    fn press(app: &mut App) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }

    fn activate_at(app: &mut App, feet: Vec3, point: Vec3) {
        aim(app, feet, point);
        let id = player_id(app);
        let player = app.world().get::<Player>(id).unwrap();
        let collision = app.world().resource::<CollisionWorld>();
        assert!(
            !collision
                .solids
                .iter()
                .any(|solid| player.aabb().overlaps(solid)),
            "approach is inside a solid: {feet:?}"
        );
        assert!(
            can_interact(player, point, &collision.solids),
            "unreachable test target: {point:?}"
        );
        press(app);
    }

    fn activate(app: &mut App, target: Target) {
        let room = ROOMS[8].center();
        activate_at(
            app,
            room + Vec3::new(0., 0., 2.2),
            room + target.local_point().unwrap(),
        );
    }

    fn solve(app: &mut App) {
        activate(app, Target::Dial(0));
        activate(app, Target::Dial(1));
        activate(app, Target::Dial(1));
        assert!(app.world().resource::<SecretProgress>().opened);
    }

    fn settle(app: &mut App) {
        for _ in 0..75 {
            app.update();
        }
    }

    fn named(app: &mut App, label: &str) -> Entity {
        app.world_mut()
            .query::<(Entity, &Name)>()
            .iter(app.world())
            .find(|(_, name)| name.as_str() == label)
            .map(|(id, _)| id)
            .unwrap()
    }

    #[test]
    fn real_clue_wheels_panel_and_collectible_work_without_core_progress() {
        let mut app = app();
        let panel = named(&mut app, "Hidden service panel");
        let latch = named(&mut app, "Hidden service panel latch");
        let closed = *app.world().get::<Transform>(panel).unwrap();
        let closed_latch = *app.world().get::<Transform>(latch).unwrap();
        let collision = app.world().resource::<CollisionWorld>().solids.clone();
        let entity_count = app.world().entities().len();
        assert_eq!(
            app.world_mut()
                .query::<&PanelVisual>()
                .iter(app.world())
                .count(),
            2
        );
        activate(&mut app, Target::Clue);
        assert!(app.world().resource::<SecretProgress>().discovered);
        assert!(
            app.world()
                .resource::<Session>()
                .notice
                .contains("1 / 2 / 0")
        );
        assert_eq!(app.world().resource::<SecretProgress>().dials, [0; 3]);
        for wheel in 1..=3 {
            for value in 0..3 {
                let id = named(&mut app, &format!("Pressure wheel {wheel} index {value}"));
                assert_eq!(
                    app.world().get::<Children>(id).unwrap().len(),
                    if value == 0 { 4 } else { value }
                );
            }
        }
        let left = named(&mut app, "Pressure handwheel I");
        let right = named(&mut app, "Pressure handwheel III");
        assert!(
            app.world().get::<Transform>(left).unwrap().translation.x
                > app.world().get::<Transform>(right).unwrap().translation.x,
            "wheel I must appear on the left when looking into the +Z alcove"
        );
        solve(&mut app);
        assert_eq!(app.world().resource::<SecretProgress>().dials, BALANCE);
        let moving = *app.world().get::<Transform>(panel).unwrap();
        assert_ne!(moving, closed);
        assert!(app.world().resource::<SecretAnimation>().amount < 0.92);
        activate(&mut app, Target::Record);
        assert!(!app.world().resource::<SecretProgress>().collected);
        settle(&mut app);
        assert!(app.world().resource::<SecretAnimation>().amount > 0.99);
        assert_ne!(*app.world().get::<Transform>(panel).unwrap(), moving);
        assert_ne!(*app.world().get::<Transform>(latch).unwrap(), closed_latch);
        let page = named(&mut app, "Quiet-shift maintenance record");
        assert_eq!(
            *app.world().get::<Visibility>(page).unwrap(),
            Visibility::Inherited
        );
        activate(&mut app, Target::Record);
        assert!(app.world().resource::<SecretProgress>().collected);
        assert!(
            app.world()
                .resource::<Session>()
                .notice
                .contains("three corridor breakers")
        );
        assert_eq!(
            *app.world().get::<Visibility>(page).unwrap(),
            Visibility::Hidden
        );
        activate(&mut app, Target::Record);
        assert!(
            app.world()
                .resource::<Session>()
                .prompt
                .contains("carbon copy")
        );
        assert_eq!(app.world().resource::<CollisionWorld>().solids, collision);
        assert!(!app.world().resource::<PuzzleProgress>().basement_open);
        assert!(!app.world().resource::<BasementProgress>().powered());
        assert!(!app.world().resource::<Inventory>().keycard);
        assert!(app.world().resource::<Session>().outcome == Outcome::Exploring);
        assert_eq!(app.world().entities().len(), entity_count);
        let id = player_id(&mut app);
        app.world_mut().get_mut::<Player>(id).unwrap().yaw += std::f32::consts::PI;
        app.update();
        assert!(app.world().resource::<Session>().prompt.is_empty());
    }

    #[test]
    fn wrong_settings_wrap_and_reset_safely_and_an_e_edge_is_claimed_once() {
        let mut app = app();
        let room = ROOMS[8].center();
        aim(
            &mut app,
            room + Vec3::new(0., 0., 2.2),
            room + Target::Dial(0).local_point().unwrap(),
        );
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();
        assert_eq!(app.world().resource::<SecretProgress>().dials, [1, 0, 0]);
        assert!(
            !app.world()
                .resource::<ButtonInput<KeyCode>>()
                .just_pressed(KeyCode::KeyE)
        );
        app.update();
        assert_eq!(app.world().resource::<SecretProgress>().dials, [1, 0, 0]);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        for expected in [2, 0, 1, 2, 0] {
            activate(&mut app, Target::Dial(0));
            assert_eq!(
                app.world().resource::<SecretProgress>().dials,
                [expected, 0, 0]
            );
        }
        for _ in 0..12 {
            activate(&mut app, Target::Dial(2));
            activate(&mut app, Target::Dial(1));
            assert!(!app.world().resource::<SecretProgress>().opened);
            activate(&mut app, Target::Reset);
            assert_eq!(app.world().resource::<SecretProgress>().dials, [0; 3]);
        }
        solve(&mut app);
        let solved = app.world().resource::<SecretProgress>().clone();
        activate(&mut app, Target::Reset);
        activate(&mut app, Target::Dial(2));
        assert_eq!(*app.world().resource::<SecretProgress>(), solved);
    }

    #[test]
    fn every_secret_target_can_be_focused_while_standing_inside_the_niche() {
        let mut app = app();
        let room = ROOMS[8].center();
        let feet = room + Vec3::new(0., 0., 3.15);
        for target in [
            Target::Clue,
            Target::Dial(2),
            Target::Reset,
            Target::Dial(0),
            Target::Dial(1),
            Target::Dial(1),
        ] {
            activate_at(&mut app, feet, room + target.local_point().unwrap());
        }
        assert!(app.world().resource::<SecretProgress>().opened);
        settle(&mut app);
        activate_at(&mut app, feet, room + Target::Record.local_point().unwrap());
        assert!(app.world().resource::<SecretProgress>().collected);
    }

    #[test]
    fn pause_results_and_scenes_freeze_input_and_an_opening_panel() {
        for (paused, outcome, in_scene) in [
            (true, Outcome::Exploring, false),
            (false, Outcome::Caught, false),
            (false, Outcome::Escaped, false),
            (false, Outcome::Exploring, true),
        ] {
            let mut app = app();
            activate(&mut app, Target::Dial(0));
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                session.paused = paused;
                session.outcome = outcome;
                session.in_scene = in_scene;
            }
            let before = app.world().resource::<SecretProgress>().clone();
            let notice = app.world().resource::<Session>().notice.clone();
            activate(&mut app, Target::Dial(1));
            activate(&mut app, Target::Clue);
            assert_eq!(*app.world().resource::<SecretProgress>(), before);
            assert_eq!(app.world().resource::<Session>().notice, notice);
            assert!(app.world().resource::<Session>().prompt.is_empty());
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                session.paused = false;
                session.outcome = Outcome::Exploring;
                session.in_scene = false;
            }
            activate(&mut app, Target::Dial(1));
            activate(&mut app, Target::Dial(1));
            let panel = named(&mut app, "Hidden service panel");
            let pose = *app.world().get::<Transform>(panel).unwrap();
            let amount = app.world().resource::<SecretAnimation>().amount;
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                session.paused = paused;
                session.outcome = outcome;
                session.in_scene = in_scene;
            }
            let solved = app.world().resource::<SecretProgress>().clone();
            activate(&mut app, Target::Record);
            settle(&mut app);
            assert_eq!(*app.world().resource::<SecretProgress>(), solved);
            assert_eq!(*app.world().get::<Transform>(panel).unwrap(), pose);
            assert_eq!(app.world().resource::<SecretAnimation>().amount, amount);
        }
    }

    #[test]
    fn retry_resets_before_pause_and_restored_attempt_binding_keeps_saved_progress() {
        let mut app = app();
        solve(&mut app);
        settle(&mut app);
        activate(&mut app, Target::Record);
        let mut saved = app.world().resource::<SecretProgress>().clone();
        let panel = named(&mut app, "Hidden service panel");
        let rest = app.world().get::<PanelVisual>(panel).unwrap().rest;
        {
            let mut session = app.world_mut().resource_mut::<Session>();
            session.attempts = 2;
            session.paused = true;
        }
        activate(&mut app, Target::Clue);
        assert_eq!(
            *app.world().resource::<SecretProgress>(),
            SecretProgress {
                attempt: 2,
                ..default()
            }
        );
        assert_eq!(*app.world().get::<Transform>(panel).unwrap(), rest);
        assert_eq!(app.world().resource::<SecretAnimation>().amount, 0.);
        assert!(app.world().resource::<Session>().prompt.is_empty());
        let page = named(&mut app, "Quiet-shift maintenance record");
        assert_eq!(
            *app.world().get::<Visibility>(page).unwrap(),
            Visibility::Hidden
        );
        saved.bind_attempt(11);
        app.world_mut().resource_mut::<Session>().attempts = 11;
        app.world_mut().insert_resource(saved.clone());
        app.update();
        assert_eq!(*app.world().resource::<SecretProgress>(), saved);
        assert_eq!(app.world().resource::<SecretAnimation>().amount, 1.);
        assert_ne!(*app.world().get::<Transform>(panel).unwrap(), rest);
        assert_eq!(
            *app.world().get::<Visibility>(page).unwrap(),
            Visibility::Hidden
        );
        app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        assert_eq!(
            *app.world().resource::<SecretProgress>(),
            SecretProgress {
                attempt: 12,
                ..default()
            }
        );
        assert_eq!(*app.world().get::<Transform>(panel).unwrap(), rest);
    }

    #[test]
    fn gaps_wrong_facing_distance_walls_and_invalid_targets_do_not_activate() {
        let mut app = app();
        let room = ROOMS[8].center();
        let entry = room + Vec3::new(0., 0., 2.2);
        let wheel = room + Target::Dial(0).local_point().unwrap();
        app.world_mut().spawn(Target::Dial(usize::MAX));
        activate_at(&mut app, entry, room + Vec3::new(-0.25, 0.47, WHEEL_Z));
        assert_eq!(
            *app.world().resource::<SecretProgress>(),
            SecretProgress::default()
        );
        assert!(app.world().resource::<Session>().prompt.is_empty());
        aim(&mut app, room + Vec3::new(0., 0., -0.5), wheel);
        press(&mut app);
        assert_eq!(
            *app.world().resource::<SecretProgress>(),
            SecretProgress::default()
        );
        aim(&mut app, entry, wheel);
        let id = player_id(&mut app);
        app.world_mut().get_mut::<Player>(id).unwrap().yaw += std::f32::consts::PI;
        press(&mut app);
        assert_eq!(
            *app.world().resource::<SecretProgress>(),
            SecretProgress::default()
        );
        aim(&mut app, entry, wheel);
        app.world_mut().get_mut::<Player>(id).unwrap().yaw = f32::NAN;
        press(&mut app);
        assert_eq!(
            *app.world().resource::<SecretProgress>(),
            SecretProgress::default()
        );
        aim(&mut app, entry, wheel);
        {
            let mut collision = app.world_mut().resource_mut::<CollisionWorld>();
            collision.solids.push(Aabb::from_center(
                room + Vec3::new(0., 1.4, 2.8),
                Vec3::new(1.4, 2.8, 0.12),
            ));
            // This is authored occluding geometry, rather than a loose-object
            // snapshot that the core interaction handler refreshes each frame.
            collision.static_count = collision.solids.len();
        }
        press(&mut app);
        assert_eq!(
            *app.world().resource::<SecretProgress>(),
            SecretProgress::default()
        );
        assert!(app.world().resource::<Session>().prompt.is_empty());
    }

    #[test]
    fn a_valid_core_pickup_keeps_its_prompt_and_exclusively_handles_e() {
        let mut app = app();
        let room = ROOMS[8].center();
        let point = room + Target::Dial(0).local_point().unwrap();
        let pickup = app
            .world_mut()
            .spawn((
                Pickup {
                    kind: ItemKind::BlueKey,
                    home: point,
                    velocity: Vec3::ZERO,
                    held: false,
                },
                Transform::from_translation(point),
                Visibility::Inherited,
            ))
            .id();
        activate(&mut app, Target::Dial(0));
        assert!(app.world().resource::<Inventory>().blue_key);
        assert_eq!(
            *app.world().get::<Visibility>(pickup).unwrap(),
            Visibility::Hidden
        );
        assert!(
            app.world()
                .resource::<Session>()
                .prompt
                .contains("Pick up Blue key")
        );
        assert_eq!(
            *app.world().resource::<SecretProgress>(),
            SecretProgress::default()
        );
    }

    fn basement_approach(app: &App, point: Vec3) -> Vec3 {
        let collision = &app.world().resource::<CollisionWorld>().solids;
        (0..32)
            .find_map(|index| {
                let angle = index as f32 * std::f32::consts::TAU / 32.;
                let mut player = Player::new(
                    point.with_y(FLOOR) + Vec3::new(angle.cos(), 0., angle.sin()) * 1.8,
                );
                let delta = (point - player.eye()).normalize();
                player.yaw = (-delta.x).atan2(-delta.z);
                player.pitch = delta.y.asin();
                (!collision.iter().any(|solid| player.aabb().overlaps(solid))
                    && can_interact(&player, point, collision))
                .then_some(player.pos)
            })
            .expect("authored basement control has a clear standing approach")
    }

    fn basement_control(app: &mut App, point: Vec3) {
        let feet = basement_approach(app, point);
        activate_at(app, feet, point);
    }

    fn loose_prop(app: &mut App, position: Vec3, held: bool) -> Entity {
        let entity = app
            .world_mut()
            .spawn((
                Pickup {
                    kind: ItemKind::Bottle,
                    home: position,
                    velocity: Vec3::ZERO,
                    held,
                },
                Transform::from_translation(position),
                Visibility::Inherited,
            ))
            .id();
        if held {
            app.world_mut().resource_mut::<Inventory>().carrying = Some(entity);
        }
        entity
    }

    #[test]
    fn pickup_beside_breaker_or_key_case_owns_the_prompt_and_the_only_e_action() {
        for (point, circuits) in [
            (basement::circuit_position(0), [false; 3]),
            (basement::key_position(), [true; 3]),
        ] {
            let mut app = app();
            app.world_mut()
                .resource_mut::<PuzzleProgress>()
                .basement_open = true;
            app.world_mut().resource_mut::<BasementProgress>().circuits = circuits;
            let feet = basement_approach(&app, point);
            aim(&mut app, feet, point);
            let id = player_id(&mut app);
            let player = app.world().get::<Player>(id).unwrap();
            let right = Vec3::new(player.yaw.cos(), 0., -player.yaw.sin());
            // Beside the control, so the loose collider does not itself hide it.
            let position = point + (player.eye() - point).normalize() * 0.6 + right * 0.32;
            let item = loose_prop(&mut app, position, false);
            aim(&mut app, feet, position);
            app.update();
            assert!(can_interact(
                app.world().get::<Player>(id).unwrap(),
                point,
                &app.world().resource::<CollisionWorld>().solids,
            ));
            assert_eq!(
                app.world().resource::<Session>().prompt,
                "[E] Pick up Bottle"
            );
            app.world_mut().resource_mut::<Messages<SoundCue>>().clear();
            press(&mut app);
            assert_eq!(app.world().resource::<Inventory>().carrying, Some(item));
            assert!(app.world().get::<Pickup>(item).unwrap().held);
            assert_eq!(
                app.world().resource::<Session>().prompt,
                "[E] Pick up Bottle"
            );
            assert_eq!(
                app.world().resource::<BasementProgress>().circuits,
                circuits
            );
            assert!(!app.world().resource::<BasementProgress>().service_key);
            assert_eq!(
                app.world_mut()
                    .resource_mut::<Messages<SoundCue>>()
                    .drain()
                    .collect::<Vec<_>>(),
                vec![SoundCue::Pickup],
            );
        }
    }

    fn adjacent_fixture(app: &mut App, position: Vec3) -> Entity {
        app.world_mut().resource_scope(|world, art: Mut<Art>| {
            crate::props::spawn_piece(
                &mut world.commands(),
                &art,
                &crate::world::Piece {
                    name: "Porch doorbell",
                    transform: Transform::from_translation(position).with_scale(Vec3::splat(0.2)),
                    paint: Paint::Metal,
                    shape: Shape::Box,
                },
                usize::MAX,
            );
        });
        app.world_mut().flush();
        app.world_mut()
            .query::<(Entity, &crate::props::InteractiveProp)>()
            .iter(app.world())
            .find(|(_, prop)| prop.id == usize::MAX)
            .unwrap()
            .0
    }

    #[test]
    fn a_gate_reserves_its_adjacent_fixture_regardless_of_plugin_registration_order() {
        for reversed in [false, true] {
            let mut app = app_with_plugin_order(reversed);
            let point = MysteryDoor::Archive.center() + Vec3::Z * 0.5;
            let fixture = adjacent_fixture(&mut app, point + Vec3::X * 0.35);
            aim(&mut app, Vec3::new(-8., 7.32, -2.5), point);
            app.update();
            assert_eq!(
                app.world().resource::<Session>().prompt,
                "[E] Open Blue archive"
            );
            app.world_mut().resource_mut::<Inventory>().blue_key = true;
            app.world_mut().resource_mut::<Messages<SoundCue>>().clear();
            press(&mut app);
            assert!(app.world().resource::<PuzzleProgress>().archive_open);
            assert!(
                !app.world()
                    .get::<crate::props::InteractiveProp>(fixture)
                    .unwrap()
                    .active
            );
            assert_eq!(
                app.world_mut()
                    .resource_mut::<Messages<SoundCue>>()
                    .drain()
                    .collect::<Vec<_>>(),
                vec![SoundCue::Door],
            );
            // The previous reservation must expire on the next update.
            app.update();
            assert_eq!(
                app.world().resource::<Session>().prompt,
                "[E] Ring doorbell"
            );
            press(&mut app);
            assert!(
                app.world()
                    .get::<crate::props::InteractiveProp>(fixture)
                    .unwrap()
                    .active
            );
        }
    }

    #[test]
    fn basement_gate_reserves_its_adjacent_fixture_even_when_its_use_is_refused() {
        for reversed in [false, true] {
            let mut app = app_with_plugin_order(reversed);
            app.world_mut()
                .resource_mut::<PuzzleProgress>()
                .basement_open = true;
            let point = basement::exit_position();
            let fixture = adjacent_fixture(&mut app, point + Vec3::X * 0.35);
            let feet = basement_approach(&app, point);
            aim(&mut app, feet, point);
            app.update();
            assert_eq!(
                app.world().resource::<Session>().prompt,
                "[E] Unlock the service exit"
            );
            app.world_mut().resource_mut::<Messages<SoundCue>>().clear();
            press(&mut app);
            assert_eq!(
                app.world().resource::<Session>().prompt,
                "[E] Unlock the service exit"
            );
            assert!(
                app.world()
                    .resource::<Session>()
                    .notice
                    .contains("needs restored power")
            );
            assert!(
                !app.world()
                    .get::<crate::props::InteractiveProp>(fixture)
                    .unwrap()
                    .active
            );
            assert_eq!(
                app.world_mut()
                    .resource_mut::<Messages<SoundCue>>()
                    .drain()
                    .collect::<Vec<_>>(),
                vec![SoundCue::Read]
            );
        }
    }

    #[test]
    fn holding_and_release_plus_e_never_also_use_a_basement_control() {
        for release in [KeyCode::KeyQ, KeyCode::KeyG, KeyCode::KeyV] {
            let mut app = app();
            app.world_mut()
                .resource_mut::<PuzzleProgress>()
                .basement_open = true;
            let point = basement::circuit_position(0);
            let feet = basement_approach(&app, point);
            aim(&mut app, feet, point);
            let id = player_id(&mut app);
            let player = app.world().get::<Player>(id).unwrap();
            let right = Vec3::new(player.yaw.cos(), 0., -player.yaw.sin());
            let collision = &app.world().resource::<CollisionWorld>().solids;
            let position = [right, -right]
                .into_iter()
                .map(|side| player.eye() + side * 0.75)
                .find(|position| {
                    let bounds = Aabb::from_center(*position, ItemKind::Bottle.size());
                    !bounds.overlaps(&player.aabb())
                        && !collision.iter().any(|solid| bounds.overlaps(solid))
                        && crate::world::line_of_sight(player.eye(), *position, collision)
                })
                .expect("held bottle has a clear release beside the player");
            let held = loose_prop(&mut app, position, true);
            app.update();
            assert!(
                app.world()
                    .resource::<Session>()
                    .prompt
                    .contains("[Q] Drop")
            );
            press(&mut app);
            assert_eq!(
                app.world().resource::<BasementProgress>().circuits,
                [false; 3]
            );
            {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.press(release);
                keys.press(KeyCode::KeyE);
            }
            app.update();
            assert!(
                !app.world()
                    .resource::<ButtonInput<KeyCode>>()
                    .just_pressed(KeyCode::KeyE)
            );
            assert_eq!(
                app.world().resource::<BasementProgress>().circuits,
                [false; 3]
            );
            assert!(
                app.world()
                    .resource::<Session>()
                    .prompt
                    .contains("[Q] Drop")
            );
            let blocked_place = release == KeyCode::KeyV;
            assert_eq!(app.world().get::<Pickup>(held).unwrap().held, blocked_place);
            assert_eq!(
                app.world().resource::<Inventory>().carrying,
                blocked_place.then_some(held)
            );
            if release == KeyCode::KeyG {
                assert!(app.world().get::<Pickup>(held).unwrap().velocity.length() > 8.);
            }
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            if !blocked_place {
                app.update();
                assert!(
                    app.world()
                        .resource::<Session>()
                        .prompt
                        .contains("Restore circuit 1")
                );
                press(&mut app);
                assert!(app.world().resource::<BasementProgress>().circuits[0]);
            }
        }
    }

    #[test]
    fn the_real_house_and_basement_escape_work_with_the_secret_ignored_or_collected() {
        for collect in [false, true] {
            let mut app = app();
            if collect {
                solve(&mut app);
                settle(&mut app);
                activate(&mut app, Target::Record);
            }
            let optional = app.world().resource::<SecretProgress>().clone();
            for (feet, point) in [
                (Vec3::new(-4.85, FLOOR_Y, 7.2), Vec3::new(-4.85, 1.1, 5.55)),
                (Vec3::new(-8., 3.72, -5.2), Vec3::new(-8., 4.85, -6.9)),
                (
                    Vec3::new(-8., 7.32, -2.5),
                    MysteryDoor::Archive.center() + Vec3::Z * 0.5,
                ),
                (Vec3::new(-8., 7.32, -5.8), Vec3::new(-8., 8.3, -7.4)),
                (
                    Vec3::new(-8., 14.52, -2.5),
                    MysteryDoor::Greenhouse.center() + Vec3::Z * 0.5,
                ),
                (Vec3::new(-10.4, 14.52, -7.), Vec3::new(-10.4, 15.4, -8.6)),
                (
                    Vec3::new(2., 18.12, -2.),
                    MysteryDoor::Tower.center() + Vec3::Z * 0.5,
                ),
                (Vec3::new(2., 18.12, -5.2), Vec3::new(0.85, 19.2, -6.5)),
                (
                    crate::world::tower_landing(true),
                    WINDMILL_SWITCH + Vec3::Z * 0.5,
                ),
                (Vec3::new(-8., 14.52, -5.8), GENERATOR + Vec3::Z * 0.85),
                (Vec3::new(-8.8, FLOOR_Y, -6.8), FREEZER + Vec3::Z * 0.9),
                (
                    Vec3::new(-8., FLOOR_Y, -3.3),
                    BASEMENT_DOOR + Vec3::Z * 0.45,
                ),
                (
                    Vec3::new(-8., FLOOR_Y, -3.3),
                    BASEMENT_DOOR + Vec3::Z * 0.45,
                ),
            ] {
                activate_at(&mut app, feet, point);
            }
            assert!(app.world().resource::<PuzzleProgress>().basement_open);
            basement_control(&mut app, basement::exit_position());
            assert!(app.world().resource::<Session>().outcome == Outcome::Exploring);
            for index in [2, 0, 1] {
                basement_control(&mut app, basement::circuit_position(index));
            }
            basement_control(&mut app, basement::key_position());
            assert!(app.world().resource::<BasementProgress>().service_key);
            basement_control(&mut app, basement::exit_position());
            assert!(app.world().resource::<Session>().outcome == Outcome::Escaped);
            assert_eq!(*app.world().resource::<SecretProgress>(), optional);
        }
    }
}
