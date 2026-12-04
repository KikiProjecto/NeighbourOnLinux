//! Connected, original service grounds. Coordinates are metres, feet on y = 0.
//! Geometry is appended by house::build before underground_start; the plugin
//! only stages loose props after the shared Art resource has been created.
use crate::{
    game::{Art, GameSet},
    items::ItemKind,
    world::{Aabb, HousePlan, Paint, Paint::*, Piece, Shape},
};
use bevy::prelude::*;

pub(crate) const WEST_GATE: Vec3 = Vec3::new(-19.5, 0., 8.5);
pub(crate) const EAST_GATE: Vec3 = Vec3::new(19.5, 0., 5.);
pub(crate) const EAST_YARD: Vec3 = Vec3::new(18., 0., 12.5);
const ROOF_Y: f32 = 3.6;
const STEPS: usize = 20;
const STEP_RUN: f32 = 0.46;
const STEP_RISE: f32 = ROOF_Y / STEPS as f32;
const GARAGE_STAIR_X: f32 = 31.6;
const GARDEN_ROOM: &str = "Service garden · herbs & wash yard";
const SHED_ROOM: &str = "Potting shed · painted tools & seed ledgers";
const COURTYARD_ROOM: &str = "Rear courtyard · drying lines & nursery";
const GREENHOUSE_ROOM: &str = "Nursery greenhouse · divided planting aisles";
const GARAGE_ROOM: &str = "Garage · repair bay & workbench";
const ROOF_ROOM: &str = "Garage roof · weather desk & service walk";

// Every home rests on authored collision, off the walking lines. Existing
// pickup retry/save handling applies to these props through spawn_pickup.
const MOVABLES: [(ItemKind, Vec3); 8] = [
    (ItemKind::WateringCan, Vec3::new(-29.6, 1.32, -12.9)),
    (ItemKind::Bottle, Vec3::new(-31.1, 1.4, -12.9)),
    (ItemKind::Box, Vec3::new(-27.2, 0.33, -7.3)),
    (ItemKind::WateringCan, Vec3::new(-5.8, 1.32, -31.7)),
    (ItemKind::Ball, Vec3::new(-18.7, 0.22, -24.3)),
    (ItemKind::Bottle, Vec3::new(28.15, 1.4, -11.9)),
    (ItemKind::Box, Vec3::new(23.2, 0.33, -11.6)),
    (ItemKind::Ball, Vec3::new(29.6, 0.22, -4.9)),
];

pub(crate) struct EnvironmentPlugin;
impl Plugin for EnvironmentPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Startup,
            (stage_movable_props, glaze_nursery).after(GameSet::Setup),
        );
    }
}

fn stage_movable_props(mut commands: Commands, art: Res<Art>) {
    for (kind, position) in MOVABLES {
        crate::game::spawn_pickup(&mut commands, &art, kind, position);
    }
}

fn glaze_nursery(
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut panes: Query<(&Name, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    // The shared Glass paint is opaque (also used by televisions and water).
    // One local material lets the planting aisles read through this building's
    // glazing while retaining the actual collision authored below.
    let glass = materials.add(StandardMaterial {
        base_color: Color::srgba(0.35, 0.66, 0.72, 0.23),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.19,
        cull_mode: None,
        ..default()
    });
    for (name, mut material) in &mut panes {
        if matches!(
            name.as_str(),
            "Nursery south glazing"
                | "Nursery west glazing"
                | "Nursery north glazing"
                | "Nursery east glazing"
                | "Nursery greenhouse glass roof"
        ) {
            material.0 = glass.clone();
        }
    }
}

pub(crate) fn build(h: &mut HousePlan) {
    service_garden(h);
    potting_shed(h);
    courtyard(h);
    greenhouse(h);
    garage(h);
    roof_route(h);
    navigation(h);
}

fn service_garden(h: &mut HousePlan) {
    h.room(
        GARDEN_ROOM,
        Vec3::new(-27.25, 1.65, -2.),
        Vec3::new(15.5, 3.3, 28.),
    );
    // The first new piece also marks the start of the appended geometry in
    // regression checks. The old picket slots became paving in house.rs.
    for z in [6.6, 10.4] {
        h.block(
            "Service garden gateway post",
            Vec3::new(-19.5, 1.45, z),
            Vec3::new(0.22, 2.9, 0.22),
            Teal,
            true,
        );
    }
    h.block(
        "Service garden gateway header",
        Vec3::new(-19.5, 2.85, 8.5),
        Vec3::new(0.25, 0.22, 4.2),
        Wood,
        true,
    );
    held_door(
        h,
        "Service gate held-open leaf",
        Vec3::new(-21.05, 0.7, 10.25),
        Vec3::new(3., 1.4, 0.12),
        Teal,
    );
    h.block(
        "Service garden outer fence",
        Vec3::new(-35., 0.8, -2.),
        Vec3::new(0.18, 1.6, 28.),
        DarkWood,
        true,
    );
    h.block(
        "Service garden front fence",
        Vec3::new(-27.25, 0.65, 12.),
        Vec3::new(15.5, 1.3, 0.18),
        Teal,
        true,
    );
    wall_z(
        h,
        "Service garden rear fence",
        [-35., -19.5],
        -16.,
        [-24.65, -21.35],
        2.9,
        DarkWood,
    );
    for z in [-14., -8., -2., 4., 10.] {
        h.deco(
            "Garden fence repair plate",
            Vec3::new(-34.88, 0.9, z),
            Vec3::new(0.035, 0.55, 1.2),
            PaleBlue,
        );
        h.beam(
            "Garden crooked fence cap",
            Vec3::new(-35., 1.65, z - 2.6),
            Vec3::new(-34.93, 1.76, z + 2.6),
            0.12,
            Cream,
        );
    }
    path(h, &[Vec3::new(-15., 0., 8.5), Vec3::new(-23., 0., 8.5)]);
    path(h, &[Vec3::new(-23., 0., 8.5), Vec3::new(-23., 0., -18.)]);
    path(h, &[Vec3::new(-23., 0., -10.), Vec3::new(-30., 0., -10.)]);
    path(h, &[Vec3::new(-23., 0., 8.5), Vec3::new(-34., 0., 8.5)]);
    path(h, &[Vec3::new(-34., 0., 8.5), Vec3::new(-34., 0., -3.)]);
    path(h, &[Vec3::new(-34., 0., -3.), Vec3::new(-30., 0., -3.)]);
    path(h, &[Vec3::new(-30., 0., -3.), Vec3::new(-30., 0., -10.)]);
    for (z, variety) in [(5., 0), (0., 1)] {
        raised_bed(h, Vec3::new(-29.5, 0., z), Vec2::new(5., 2.4), variety);
    }
    workbench(h, Vec3::new(-26.6, 0., 10.65), 3.2);
    for x in [-27.5, -26.5] {
        flower_pot(h, Vec3::new(x, 1.08, 10.65), 0.27, 0);
    }
    barrel(h, Vec3::new(-21.2, 0., -13.7), true);
    drain(h, Vec3::new(-24.9, 0.02, 3.0), 2.2);
    coiled_hose(h, Vec3::new(-34.78, 0.75, 0.3), Quat::from_rotation_y(1.57));
    mural(
        h,
        Vec3::new(-27.6, 1.45, 11.86),
        Quat::from_rotation_y(std::f32::consts::PI),
        0,
    );
    sign(h, Vec3::new(-23., 2.65, -15.78), Quat::IDENTITY, 0);
}

fn potting_shed(h: &mut HousePlan) {
    h.room(
        SHED_ROOM,
        Vec3::new(-30., 1.6, -10.),
        Vec3::new(8., 3.2, 8.),
    );
    wall_z(
        h,
        "Shed south wall",
        [-34., -26.],
        -6.,
        [-31.4, -28.6],
        3.2,
        Teal,
    );
    wall_x(
        h,
        "Shed east wall",
        [-14., -6.],
        -26.,
        [-11.4, -8.6],
        3.2,
        Wood,
    );
    h.block(
        "Shed west wall",
        Vec3::new(-34., 1.6, -10.),
        Vec3::new(0.18, 3.2, 8.),
        Teal,
        true,
    );
    h.block(
        "Shed north wall",
        Vec3::new(-30., 1.6, -14.),
        Vec3::new(8., 3.2, 0.18),
        Wood,
        true,
    );
    slab(
        h,
        "Shed solid roof",
        [-34.3, -25.7],
        [-14.3, -5.7],
        3.3,
        0.22,
        Roof,
    );
    for i in 0..13 {
        let x = -34.1 + i as f32 * 0.67;
        h.rotated(
            "Shed patched roof seam",
            Vec3::new(x, 3.34, -10.),
            Vec3::new(0.06, 0.035, 8.5),
            Quat::from_rotation_y((i % 3) as f32 * 0.004 - 0.004),
            if i % 4 == 0 { Metal } else { Cream },
        );
    }
    for (x, z, yaw) in [(-34.12, -13.95, 0.), (-25.88, -6.05, 0.)] {
        h.rotated(
            "Shed battered cornerboard",
            Vec3::new(x, 1.6, z),
            Vec3::new(0.19, 3.25, 0.19),
            Quat::from_rotation_z(yaw),
            Cream,
        );
    }
    held_door(
        h,
        "Shed east door held open",
        Vec3::new(-24.75, 1.25, -11.4),
        Vec3::new(2.5, 2.5, 0.12),
        PaleBlue,
    );
    held_door(
        h,
        "Shed south door held open",
        Vec3::new(-31.4, 1.25, -4.75),
        Vec3::new(0.12, 2.5, 2.5),
        Teal,
    );
    closed_window(
        h,
        Vec3::new(-32.6, 1.8, -5.87),
        Quat::IDENTITY,
        Vec2::new(1.5, 1.25),
    );
    for row in 0..8 {
        for (x, width) in [(-32.75, 2.35), (-27.25, 2.35)] {
            h.rotated(
                "Shed hand-painted siding",
                Vec3::new(x, 0.22 + row as f32 * 0.38, -5.885),
                Vec3::new(width, 0.035, 0.025),
                Quat::from_rotation_z(if row % 2 == 0 { 0.008 } else { -0.009 }),
                Cream,
            );
        }
    }
    workbench(h, Vec3::new(-30., 0., -12.9), 5.6);
    wash_basin(h, Vec3::new(-32., 1.09, -12.9));
    pegboard(h, Vec3::new(-29.65, 2., -13.83), 3.7);
    book(h, Vec3::new(-28., 1.16, -12.85), 0.12);
    shelf(h, Vec3::new(-33.45, 0., -8.1), Quat::from_rotation_y(1.57));
    flower_pot(h, Vec3::new(-27.3, 0., -12.9), 0.31, 1);
    lamp(h, Vec3::new(-30., 2.85, -9.1));
    mural(h, Vec3::new(-31.4, 2., -13.8), Quat::IDENTITY, 1);
    for z in [-9., -8.5] {
        h.beam(
            "Shed leaning rake handle",
            Vec3::new(-33.75, 0.08, z),
            Vec3::new(-33.5, 2.25, z + 0.1),
            0.065,
            Wood,
        );
        h.deco(
            "Shed rake crosspiece",
            Vec3::new(-33.5, 2.2, z + 0.1),
            Vec3::new(0.08, 0.09, 0.55),
            Metal,
        );
        for tooth in 0..5 {
            h.deco(
                "Shed rake tooth",
                Vec3::new(-33.46, 2.13, z - 0.12 + tooth as f32 * 0.11),
                Vec3::new(0.13, 0.12, 0.035),
                Metal,
            );
        }
    }
}

fn courtyard(h: &mut HousePlan) {
    h.room(
        COURTYARD_ROOM,
        Vec3::new(-1.5, 1.65, -24.),
        Vec3::new(47., 3.3, 20.),
    );
    h.room(
        "Garage rear apron · delivery lane",
        Vec3::new(28., 1.65, -19.),
        Vec3::new(12., 3.3, 12.),
    );
    h.room(
        "East service passage · open garage gate",
        Vec3::new(17.5, 1.4, 0.),
        Vec3::new(9., 2.8, 25.),
    );
    path(h, &[Vec3::new(-23., 0., -18.), Vec3::new(17., 0., -18.)]);
    path(h, &[Vec3::new(-15., 0., -18.), Vec3::new(-15., 0., -28.)]);
    path(h, &[Vec3::new(-15., 0., -28.), Vec3::new(0., 0., -28.)]);
    path(h, &[Vec3::new(0., 0., -18.), Vec3::new(0., 0., -31.5)]);
    // The east cross-path goes around the FOOT of the outdoor staircase.
    // A direct link at z=-18 would run into its solid risers.
    path(h, &[Vec3::new(17., 0., -18.), Vec3::new(17., 0., -24.)]);
    path(h, &[Vec3::new(17., 0., -24.), Vec3::new(26.5, 0., -24.)]);
    path(h, &[Vec3::new(26.5, 0., -24.), Vec3::new(26.5, 0., -13.)]);
    bench(h, Vec3::new(-20.7, 0., -23.0), Teal);
    book(h, Vec3::new(-20.7, 0.69, -22.9), -0.17);
    barrel(h, Vec3::new(-11.1, 0., -31.1), true);
    barrel(h, Vec3::new(10.6, 0., -30.7), false);
    raised_bed(h, Vec3::new(11.4, 0., -27.9), Vec2::new(4.4, 2.5), 2);
    // A shallow wash trough, clear of both the east-west path and nursery door.
    h.block(
        "Courtyard stone wash trough",
        Vec3::new(-10.8, 0.35, -20.5),
        Vec3::new(2.4, 0.7, 1.5),
        Concrete,
        true,
    );
    h.deco(
        "Courtyard trough water",
        Vec3::new(-10.8, 0.71, -20.5),
        Vec3::new(2.06, 0.035, 1.15),
        Glass,
    );
    for x in [-19., 11.] {
        h.block(
            "Courtyard drying-line post",
            Vec3::new(x, 1.95, -20.6),
            Vec3::new(0.14, 3.9, 0.14),
            Wood,
            true,
        );
    }
    h.beam(
        "Courtyard sagging clothesline",
        Vec3::new(-19., 3.8, -20.6),
        Vec3::new(-4., 3.45, -20.6),
        0.025,
        DarkWood,
    );
    h.beam(
        "Courtyard sagging clothesline",
        Vec3::new(-4., 3.45, -20.6),
        Vec3::new(11., 3.8, -20.6),
        0.025,
        DarkWood,
    );
    for (x, color) in [(-16., PaleBlue), (-12.5, Cream), (5., Teal), (8., White)] {
        h.rotated(
            "Courtyard drying cloth",
            Vec3::new(x, 3.04, -20.6),
            Vec3::new(1.15, 0.94, 0.045),
            Quat::from_rotation_z(x * 0.003),
            color,
        );
        for dx in [-0.42, 0.42] {
            h.deco(
                "Wooden clothes peg",
                Vec3::new(x + dx, 3.55, -20.57),
                Vec3::new(0.045, 0.14, 0.05),
                Wood,
            );
        }
    }
    mural(
        h,
        Vec3::new(-28., 1.65, -16.13),
        Quat::from_rotation_y(std::f32::consts::PI),
        2,
    );
    sign(h, Vec3::new(12., 0.95, -22.9), Quat::IDENTITY, 2);
    for (x, z, color) in [(-18.8, -26.8, Orange), (8.7, -31.6, Purple)] {
        flower_pot(h, Vec3::new(x, 0., z), 0.42, 2);
        h.sphere(
            "Courtyard enamel flower",
            Vec3::new(x, 0.91, z),
            Vec3::splat(0.18),
            color,
        );
    }
    drain(h, Vec3::new(25.1, 0.025, -16.4), 2.);
}

fn greenhouse(h: &mut HousePlan) {
    h.room(
        GREENHOUSE_ROOM,
        Vec3::new(-1., 1.7, -28.),
        Vec3::new(16., 3.4, 10.),
    );
    let glazing_start = h.colliders.len();
    wall_z(
        h,
        "Nursery south glazing",
        [-9., 7.],
        -23.,
        [-1.5, 1.5],
        3.4,
        Glass,
    );
    wall_x(
        h,
        "Nursery west glazing",
        [-33., -23.],
        -9.,
        [-29.4, -26.6],
        3.4,
        Glass,
    );
    h.block(
        "Nursery north glazing",
        Vec3::new(-1., 1.7, -33.),
        Vec3::new(16., 3.4, 0.1),
        Glass,
        true,
    );
    h.block(
        "Nursery east glazing",
        Vec3::new(7., 1.7, -28.),
        Vec3::new(0.1, 3.4, 10.),
        Glass,
        true,
    );
    slab(
        h,
        "Nursery greenhouse glass roof",
        [-9.2, 7.2],
        [-33.2, -22.8],
        3.55,
        0.15,
        Glass,
    );
    // Only the glazing authored above transmits sight. Register its exact
    // physical bounds before adding opaque mullions and the other fixtures.
    h.sight_transmitting
        .extend_from_slice(&h.colliders[glazing_start..]);
    for x in [-9., -6., -3., 0., 3.5, 7.] {
        h.block(
            "Nursery rear mullion",
            Vec3::new(x, 1.75, -32.91),
            Vec3::new(0.1, 3.5, 0.12),
            Cream,
            true,
        );
        h.beam(
            "Nursery roof rib",
            Vec3::new(x, 3.6, -33.1),
            Vec3::new(x + 0.08, 3.65, -22.9),
            0.11,
            Teal,
        );
        if x.abs() > 1.8 {
            h.deco(
                "Nursery front mullion",
                Vec3::new(x, 1.7, -22.88),
                Vec3::new(0.1, 3.4, 0.12),
                Teal,
            );
        }
    }
    for z in [-33., -30.7, -25.2, -23.] {
        for x in [-9., 7.] {
            h.deco(
                "Nursery side mullion",
                Vec3::new(x, 1.7, z),
                Vec3::new(0.16, 3.4, 0.1),
                Cream,
            );
        }
        h.deco(
            "Nursery roof crossbar",
            Vec3::new(-1., 3.63, z),
            Vec3::new(16.4, 0.1, 0.1),
            Teal,
        );
    }
    held_door(
        h,
        "Nursery south glazed door held open",
        Vec3::new(1.55, 1.25, -21.65),
        Vec3::new(0.1, 2.5, 2.7),
        PaleBlue,
    );
    held_door(
        h,
        "Nursery west glazed door held open",
        Vec3::new(-10.35, 1.25, -29.4),
        Vec3::new(2.7, 2.5, 0.1),
        Teal,
    );
    for (x, z, width, variety) in [
        (-5.1, -25.3, 4.5, 0),
        (4., -25.3, 3.1, 1),
        (4., -31., 3.1, 2),
    ] {
        raised_bed(h, Vec3::new(x, 0., z), Vec2::new(width, 1.8), variety);
    }
    workbench(h, Vec3::new(-5.4, 0., -31.7), 4.6);
    for x in [-4.9, -4.2] {
        flower_pot(h, Vec3::new(x, 1.08, -31.65), 0.22, 1);
    }
    book(h, Vec3::new(-3.7, 1.16, -31.5), -0.08);
    wash_basin(h, Vec3::new(-6.9, 1.09, -31.7));
    h.pipe(
        Vec3::new(-8.7, 0.25, -32.7),
        Vec3::new(-8.7, 2.85, -32.7),
        0.055,
        Orange,
    );
    h.pipe(
        Vec3::new(-8.7, 2.85, -32.7),
        Vec3::new(6.7, 2.85, -32.7),
        0.045,
        Orange,
    );
    for x in [-7.3, -4.2, 3.4, 5.4] {
        h.pipe(
            Vec3::new(x, 2.85, -32.7),
            Vec3::new(x, 2.85, -30.5),
            0.02,
            Metal,
        );
    }
    lamp(h, Vec3::new(0., 3.07, -28.));
    mural(h, Vec3::new(2.2, 1.8, -32.86), Quat::IDENTITY, 0);
    sign(h, Vec3::new(-2.5, 2.95, -22.81), Quat::IDENTITY, 1);
}

fn garage(h: &mut HousePlan) {
    h.room(
        GARAGE_ROOM,
        Vec3::new(28., 1.68, -7.),
        Vec3::new(12., 3.36, 12.),
    );
    for z in [3.1, 6.9] {
        h.block(
            "Garage gateway post",
            Vec3::new(19.5, 1.35, z),
            Vec3::new(0.2, 2.7, 0.2),
            Red,
            true,
        );
    }
    h.block(
        "Garage gateway header",
        Vec3::new(19.5, 2.65, 5.),
        Vec3::new(0.24, 0.18, 4.2),
        Cream,
        true,
    );
    held_door(
        h,
        "Garage gate held-open leaf",
        Vec3::new(21., 0.65, 6.9),
        Vec3::new(2.8, 1.3, 0.12),
        Red,
    );
    wall_z(
        h,
        "Garage bay wall",
        [22., 34.],
        -1.,
        [24., 29.],
        3.36,
        PaleBlue,
    );
    wall_z(
        h,
        "Garage rear wall",
        [22., 34.],
        -13.,
        [25.1, 27.9],
        3.36,
        Teal,
    );
    wall_x(
        h,
        "Garage west wall",
        [-13., -1.],
        22.,
        [-6.35, -3.65],
        3.36,
        PaleBlue,
    );
    h.block(
        "Garage east wall",
        Vec3::new(34., 1.68, -7.),
        Vec3::new(0.2, 3.36, 12.),
        PaleBlue,
        true,
    );
    held_door(
        h,
        "Garage side door held open",
        Vec3::new(23.25, 1.25, -6.4),
        Vec3::new(2.5, 2.5, 0.12),
        Red,
    );
    held_door(
        h,
        "Garage rear door held open",
        Vec3::new(25.05, 1.25, -11.75),
        Vec3::new(0.12, 2.5, 2.5),
        Teal,
    );
    for i in 0..4 {
        h.deco(
            "Garage raised shutter fold",
            Vec3::new(26.5, 2.75 + i as f32 * 0.14, -0.82),
            Vec3::new(5., 0.11, 0.2),
            Metal,
        );
    }
    for x in [23.8, 29.2] {
        h.deco(
            "Garage shutter runner",
            Vec3::new(x, 1.4, -0.83),
            Vec3::new(0.09, 2.8, 0.12),
            Metal,
        );
        for stripe in 0..8 {
            h.rotated(
                "Garage bay painted chevron",
                Vec3::new(x, 0.2 + stripe as f32 * 0.3, -0.73),
                Vec3::new(0.17, 0.075, 0.025),
                Quat::from_rotation_z(0.45),
                Yellow,
            );
        }
    }
    path(h, &[EAST_YARD, Vec3::new(18., 0., 5.)]);
    path(h, &[Vec3::new(18., 0., 5.), Vec3::new(26.5, 0., 5.)]);
    path(h, &[Vec3::new(26.5, 0., 5.), Vec3::new(26.5, 0., -13.)]);
    path(h, &[Vec3::new(21., 0., 5.), Vec3::new(21., 0., -5.)]);
    path(h, &[Vec3::new(21., 0., -5.), Vec3::new(26.5, 0., -5.)]);
    workbench(h, Vec3::new(28.5, 0., -11.9), 2.6);
    pegboard(h, Vec3::new(28.5, 2., -12.82), 2.8);
    book(h, Vec3::new(29.2, 1.16, -11.8), 0.05);
    lamp(h, Vec3::new(28.4, 2.88, -10.9));
    tool_cart(h, Vec3::new(23.9, 0., -8.7));
    spool(h, Vec3::new(32.95, 0., -11.95));
    drain(h, Vec3::new(24.1, 0.025, 0.1), 2.8);
    closed_window(
        h,
        Vec3::new(34.13, 1.85, -8.),
        Quat::from_rotation_y(1.57),
        Vec2::new(2.2, 1.2),
    );
    mural(h, Vec3::new(23.1, 1.75, -0.84), Quat::IDENTITY, 2);
    coiled_hose(h, Vec3::new(33.86, 1.8, -5.2), Quat::from_rotation_y(-1.57));
    for z in [-9.8, -8.8, -7.8] {
        h.deco(
            "Garage repair bay floor stripe",
            Vec3::new(23.9, 0.012, z),
            Vec3::new(2.8, 0.02, 0.065),
            Yellow,
        );
    }
}

fn roof_route(h: &mut HousePlan) {
    // Four rectangles leave x=30.1..33.2, z=-11.4..-1.9 completely OPEN.
    // A cosmetic roof over this opening would stop the upper stair flight.
    for (xs, zs) in [
        ([22., 30.1], [-13., -1.]),
        ([33.2, 34.], [-13., -1.]),
        ([30.1, 33.2], [-13., -11.4]),
        ([30.1, 33.2], [-1.9, -1.]),
    ] {
        slab(
            h,
            "Garage roof around stair opening",
            xs,
            zs,
            ROOF_Y,
            0.24,
            Wood,
        );
    }
    h.room(
        ROOF_ROOM,
        Vec3::new(26.4, 5., -7.5),
        Vec3::new(15.2, 2.8, 14.6),
    );
    // An internal, walkable 18 cm stair, not a ladder/teleport interaction.
    staircase(h, GARAGE_STAIR_X, -2.2, true);
    // Bridge clears a standing person underneath. Its far end continues into
    // the external stair; neither a parapet nor a slab crosses that landing.
    slab(
        h,
        "Garage roof service bridge",
        [18.8, 22.2],
        [-13.4, -11.],
        ROOF_Y,
        0.24,
        Wood,
    );
    staircase(h, 20., -13.4, false);
    for (center, size) in [
        (Vec3::new(28., 4.1, -0.95), Vec3::new(12.2, 1., 0.14)),
        (Vec3::new(28., 4.1, -13.05), Vec3::new(12.2, 1., 0.14)),
        (Vec3::new(34.05, 4.1, -7.), Vec3::new(0.14, 1., 12.)),
        (Vec3::new(21.95, 4.1, -6.), Vec3::new(0.14, 1., 10.)),
        (Vec3::new(30.04, 4.1, -6.65), Vec3::new(0.12, 1., 9.5)),
        (Vec3::new(33.26, 4.1, -6.65), Vec3::new(0.12, 1., 9.5)),
        (Vec3::new(20.5, 4.1, -10.96), Vec3::new(3.4, 1., 0.12)),
        (Vec3::new(18.77, 4.1, -12.2), Vec3::new(0.12, 1., 2.4)),
        (Vec3::new(21.72, 4.1, -13.44), Vec3::new(0.96, 1., 0.12)),
    ] {
        h.block("Garage roof safety rail", center, size, Teal, true);
        h.deco(
            "Roof rail worn cream cap",
            center + Vec3::Y * 0.52,
            Vec3::new(size.x, 0.07, size.z),
            Cream,
        );
    }
    for x in [19., 21.95] {
        h.block(
            "Garage bridge support",
            Vec3::new(x, 1.68, -11.15),
            Vec3::new(0.17, 3.36, 0.17),
            DarkWood,
            true,
        );
    }
    workbench(h, Vec3::new(24.7, ROOF_Y, -2.3), 2.4);
    book(h, Vec3::new(24.5, ROOF_Y + 1.16, -2.25), 0.2);
    flower_pot(h, Vec3::new(23., ROOF_Y, -7.8), 0.38, 2);
    bench(h, Vec3::new(24.2, ROOF_Y, -8.8), Red);
    h.pipe(
        Vec3::new(23.1, ROOF_Y, -3.8),
        Vec3::new(23.1, 6.8, -3.8),
        0.045,
        Metal,
    );
    for (end, paint) in [
        (Vec3::new(24.2, 6.8, -3.8), Red),
        (Vec3::new(22.7, 6.8, -3.8), Cream),
    ] {
        h.beam(
            "Roof weather vane",
            Vec3::new(23.1, 6.8, -3.8),
            end,
            0.07,
            paint,
        );
    }
    sign(h, Vec3::new(28.1, 4.2, -12.91), Quat::IDENTITY, 1);
    for i in 0..11 {
        h.deco(
            "Roof walking boards",
            Vec3::new(25.9, ROOF_Y + 0.009, -11.3 + i as f32 * 0.85),
            Vec3::new(7.4, 0.016, 0.025),
            Cream,
        );
    }
}

fn slab(
    h: &mut HousePlan,
    name: &'static str,
    xs: [f32; 2],
    zs: [f32; 2],
    top: f32,
    thickness: f32,
    paint: Paint,
) {
    h.block(
        name,
        Vec3::new(
            (xs[0] + xs[1]) * 0.5,
            top - thickness * 0.5,
            (zs[0] + zs[1]) * 0.5,
        ),
        Vec3::new(xs[1] - xs[0], thickness, zs[1] - zs[0]),
        paint,
        true,
    );
}

fn wall_z(
    h: &mut HousePlan,
    name: &'static str,
    span: [f32; 2],
    z: f32,
    opening: [f32; 2],
    height: f32,
    paint: Paint,
) {
    for [x0, x1] in [[span[0], opening[0]], [opening[1], span[1]]] {
        h.block(
            name,
            Vec3::new((x0 + x1) * 0.5, height * 0.5, z),
            Vec3::new(x1 - x0, height, 0.18),
            paint,
            true,
        );
    }
    h.block(
        name,
        Vec3::new((opening[0] + opening[1]) * 0.5, (height + 2.6) * 0.5, z),
        Vec3::new(opening[1] - opening[0], height - 2.6, 0.18),
        paint,
        true,
    );
    for x in opening {
        h.deco(
            "Service doorway casing",
            Vec3::new(x, 1.3, z + 0.12),
            Vec3::new(0.12, 2.6, 0.12),
            Cream,
        );
    }
}

fn wall_x(
    h: &mut HousePlan,
    name: &'static str,
    span: [f32; 2],
    x: f32,
    opening: [f32; 2],
    height: f32,
    paint: Paint,
) {
    for [z0, z1] in [[span[0], opening[0]], [opening[1], span[1]]] {
        h.block(
            name,
            Vec3::new(x, height * 0.5, (z0 + z1) * 0.5),
            Vec3::new(0.18, height, z1 - z0),
            paint,
            true,
        );
    }
    h.block(
        name,
        Vec3::new(x, (height + 2.6) * 0.5, (opening[0] + opening[1]) * 0.5),
        Vec3::new(0.18, height - 2.6, opening[1] - opening[0]),
        paint,
        true,
    );
    for z in opening {
        h.deco(
            "Service doorway casing",
            Vec3::new(x + 0.12, 1.3, z),
            Vec3::new(0.12, 2.6, 0.12),
            Cream,
        );
    }
}

/// Open leaves are real solids parked against a jamb, not invisible closed
/// doors or new puzzle locks. The walking aperture has full 2.6 m headroom.
fn held_door(h: &mut HousePlan, name: &'static str, p: Vec3, size: Vec3, paint: Paint) {
    h.block(name, p, size, paint, true);
    let across_x = size.x > size.z;
    let normal = if across_x { Vec3::Z } else { Vec3::X };
    let tangent = if across_x { Vec3::X } else { Vec3::Z };
    let width = if across_x { size.x } else { size.z };
    for side in [-1., 1.] {
        h.beam(
            "Held door panel border",
            p + tangent * (side * (width * 0.5 - 0.15)) - Vec3::Y * (size.y * 0.4) + normal * 0.075,
            p + tangent * (side * (width * 0.5 - 0.15)) + Vec3::Y * (size.y * 0.4) + normal * 0.075,
            0.055,
            Cream,
        );
    }
    h.beam(
        "Held door diagonal brace",
        p - tangent * (width * 0.38) - Vec3::Y * (size.y * 0.35) + normal * 0.08,
        p + tangent * (width * 0.38) + Vec3::Y * (size.y * 0.35) + normal * 0.08,
        0.08,
        Wood,
    );
    h.sphere(
        "Service door latch",
        p + tangent * (width * 0.34) + normal * 0.13,
        Vec3::splat(0.07),
        Metal,
    );
    for dy in [-0.75, 0.75] {
        h.deco(
            "Service door hinge",
            p - tangent * (width * 0.47) + Vec3::Y * dy + normal * 0.1,
            Vec3::new(0.12, 0.12, 0.12),
            Metal,
        );
    }
}

fn path(h: &mut HousePlan, points: &[Vec3]) {
    for pair in points.windows(2) {
        let delta = pair[1] - pair[0];
        let steps = (delta.xz().length() / 0.85).ceil().max(1.) as usize;
        let yaw = (-delta.x).atan2(-delta.z);
        for i in 0..steps {
            let t = (i as f32 + 0.5) / steps as f32;
            h.rotated(
                "Service path worn paver",
                pair[0].lerp(pair[1], t).with_y(0.02),
                Vec3::new(1.8, 0.035, 0.72),
                Quat::from_rotation_y(yaw + (i % 3) as f32 * 0.012 - 0.012),
                if i % 5 == 0 { Cream } else { Concrete },
            );
        }
    }
}

fn staircase(h: &mut HousePlan, x: f32, start_z: f32, ascending: bool) {
    for i in 0..STEPS {
        let top = if ascending {
            (i + 1) as f32 * STEP_RISE
        } else {
            (STEPS - i) as f32 * STEP_RISE
        };
        let z = start_z - (i as f32 + 0.5) * STEP_RUN;
        h.block(
            if ascending {
                "Garage internal stair riser"
            } else {
                "Garage outdoor stair riser"
            },
            Vec3::new(x, top * 0.5, z),
            Vec3::new(2.4, top, STEP_RUN),
            if ascending { DarkWood } else { Concrete },
            true,
        );
        h.deco(
            "Service stair painted nosing",
            Vec3::new(x, top + 0.008, z + STEP_RUN * 0.43),
            Vec3::new(2.35, 0.016, 0.055),
            Yellow,
        );
        for side in [-1., 1.] {
            if !ascending {
                h.block(
                    "Outdoor stair side guard",
                    Vec3::new(x + side * 1.3, top + 0.5, z),
                    Vec3::new(0.12, 1., STEP_RUN),
                    Teal,
                    true,
                );
            }
            if i % 4 == 0 {
                h.beam(
                    "Service stair handrail post",
                    Vec3::new(x + side * 1.3, top, z),
                    Vec3::new(x + side * 1.3, top + 1.05, z),
                    0.075,
                    Cream,
                );
            }
            if i + 1 < STEPS {
                let next_y = if ascending {
                    top + STEP_RISE
                } else {
                    top - STEP_RISE
                };
                h.beam(
                    "Service stair continuous handrail",
                    Vec3::new(x + side * 1.3, top + 1.05, z),
                    Vec3::new(x + side * 1.3, next_y + 1.05, z - STEP_RUN),
                    0.075,
                    Cream,
                );
            }
        }
    }
}

fn cylinder(
    h: &mut HousePlan,
    name: &'static str,
    p: Vec3,
    radius: f32,
    height: f32,
    paint: Paint,
    solid: bool,
) {
    h.pieces.push(Piece {
        name,
        transform: Transform::from_translation(p).with_scale(Vec3::new(radius, height, radius)),
        paint,
        shape: Shape::Cylinder,
    });
    if solid {
        h.colliders.push(Aabb::from_center(
            p,
            Vec3::new(radius * 2., height, radius * 2.),
        ));
    }
}

fn workbench(h: &mut HousePlan, p: Vec3, width: f32) {
    h.block(
        "Service workbench top",
        p + Vec3::Y,
        Vec3::new(width, 0.16, 1.2),
        Wood,
        true,
    );
    h.block(
        "Service workbench lower shelf",
        p + Vec3::Y * 0.28,
        Vec3::new(width - 0.2, 0.08, 1.),
        DarkWood,
        true,
    );
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            h.block(
                "Service workbench leg",
                p + Vec3::new(x * (width * 0.5 - 0.12), 0.48, z * 0.44),
                Vec3::new(0.14, 0.96, 0.14),
                Teal,
                true,
            );
        }
    }
    let drawers = (width / 1.3).floor().max(1.) as usize;
    for i in 0..drawers {
        let x = (i as f32 + 0.5) * width / drawers as f32 - width * 0.5;
        h.deco(
            "Service drawer apron",
            p + Vec3::new(x, 0.74, 0.55),
            Vec3::new(width / drawers as f32 - 0.06, 0.32, 0.06),
            PaleBlue,
        );
        h.deco(
            "Drawer pull",
            p + Vec3::new(x, 0.78, 0.65),
            Vec3::new(0.27, 0.045, 0.08),
            Metal,
        );
    }
    for dx in [-width * 0.36, width * 0.3] {
        h.deco(
            "Workbench end-grain patch",
            p + Vec3::new(dx, 1.087, 0.12),
            Vec3::new(0.24, 0.014, 0.56),
            Cream,
        );
    }
}

fn raised_bed(h: &mut HousePlan, p: Vec3, size: Vec2, variety: usize) {
    h.block(
        "Service raised planting bed",
        p + Vec3::Y * 0.3,
        Vec3::new(size.x, 0.6, size.y),
        DarkWood,
        true,
    );
    h.deco(
        "Service bed dark soil",
        p + Vec3::Y * 0.61,
        Vec3::new(size.x - 0.18, 0.04, size.y - 0.18),
        Trunk,
    );
    for sign in [-1., 1.] {
        h.deco(
            "Service planter rim",
            p + Vec3::new(0., 0.64, sign * size.y * 0.5),
            Vec3::new(size.x + 0.12, 0.1, 0.12),
            Wood,
        );
        h.deco(
            "Service planter end",
            p + Vec3::new(sign * size.x * 0.5, 0.64, 0.),
            Vec3::new(0.12, 0.1, size.y),
            Teal,
        );
    }
    let columns = (size.x / 0.8).floor() as usize;
    for i in 0..columns {
        for row in 0..2 {
            let root = p + Vec3::new(
                -size.x * 0.5 + 0.5 + i as f32 * 0.8,
                0.65,
                (row as f32 - 0.5) * size.y * 0.48,
            );
            plant(h, root, 0.55 + (i % 3) as f32 * 0.12, variety);
        }
    }
    let stake = p + Vec3::new(size.x * 0.5 - 0.3, 0.91, size.y * 0.5 - 0.15);
    h.deco(
        "Nursery label stake",
        stake,
        Vec3::new(0.035, 0.55, 0.035),
        Wood,
    );
    h.rotated(
        "Nursery painted seed label",
        stake + Vec3::Y * 0.24,
        Vec3::new(0.35, 0.19, 0.035),
        Quat::from_rotation_z(-0.09),
        Cream,
    );
    h.deco(
        "Nursery label color",
        stake + Vec3::new(-0.08, 0.24, 0.025),
        Vec3::new(0.06, 0.13, 0.015),
        [Teal, Orange, Purple][variety % 3],
    );
}

fn plant(h: &mut HousePlan, p: Vec3, height: f32, variety: usize) {
    h.beam(
        "Seedling stalk",
        p,
        p + Vec3::new(0.04, height, 0.),
        0.026,
        Leaf,
    );
    for (level, side) in [(0.3, -1.), (0.55, 1.), (0.8, -1.)] {
        h.sphere(
            "Service garden pointed leaves",
            p + Vec3::new(side * 0.12, height * level, side * 0.035),
            Vec3::new(0.19, 0.055, 0.1),
            if variety == 1 { Grass } else { Leaf },
        );
    }
    if variety != 0 {
        h.sphere(
            "Nursery fruit",
            p + Vec3::new(0.07, height * 0.82, 0.05),
            Vec3::splat(0.09),
            if variety == 1 { Orange } else { Purple },
        );
    }
}

fn flower_pot(h: &mut HousePlan, p: Vec3, radius: f32, variety: usize) {
    cylinder(
        h,
        "Service terracotta pot",
        p + Vec3::Y * radius * 0.75,
        radius,
        radius * 1.5,
        Orange,
        false,
    );
    cylinder(
        h,
        "Terracotta pot rolled rim",
        p + Vec3::Y * radius * 1.5,
        radius * 1.08,
        0.065,
        Cream,
        false,
    );
    cylinder(
        h,
        "Flower pot soil",
        p + Vec3::Y * (radius * 1.5 + 0.015),
        radius * 0.85,
        0.035,
        Trunk,
        false,
    );
    plant(
        h,
        p + Vec3::Y * (radius * 1.5 + 0.04),
        radius * 1.2,
        variety,
    );
}

fn barrel(h: &mut HousePlan, p: Vec3, water: bool) {
    cylinder(
        h,
        "Service rain barrel",
        p + Vec3::Y * 0.59,
        0.47,
        1.18,
        if water { Teal } else { Wood },
        true,
    );
    for y in [0.12, 0.59, 1.1] {
        cylinder(
            h,
            "Rain barrel hoop",
            p + Vec3::Y * y,
            0.49,
            0.05,
            Metal,
            false,
        );
    }
    cylinder(
        h,
        "Rain barrel inset lid",
        p + Vec3::Y * 1.19,
        0.43,
        0.04,
        if water { Glass } else { DarkWood },
        false,
    );
    h.pipe(
        p + Vec3::new(0.35, 0.26, 0.22),
        p + Vec3::new(0.6, 0.26, 0.22),
        0.045,
        Metal,
    );
    h.deco(
        "Rain barrel tap handle",
        p + Vec3::new(0.5, 0.33, 0.22),
        Vec3::new(0.18, 0.04, 0.04),
        Red,
    );
}

fn wash_basin(h: &mut HousePlan, p: Vec3) {
    h.deco("Sink", p, Vec3::new(0.9, 0.04, 0.78), Metal);
    for side in [-1., 1.] {
        h.deco(
            "Service basin side rim",
            p + Vec3::new(side * 0.45, 0.045, 0.),
            Vec3::new(0.045, 0.09, 0.82),
            Cream,
        );
        h.deco(
            "Service basin end rim",
            p + Vec3::new(0., 0.045, side * 0.39),
            Vec3::new(0.92, 0.09, 0.045),
            Cream,
        );
    }
    h.pipe(
        p + Vec3::new(0., 0.03, -0.3),
        p + Vec3::new(0., 0.48, -0.3),
        0.04,
        Metal,
    );
    h.pipe(
        p + Vec3::new(0., 0.48, -0.3),
        p + Vec3::new(0., 0.48, 0.),
        0.04,
        Metal,
    );
    cylinder(
        h,
        "Wash basin drain",
        p + Vec3::Y * 0.025,
        0.055,
        0.012,
        Black,
        false,
    );
}

fn book(h: &mut HousePlan, p: Vec3, angle: f32) {
    h.rotated(
        "Book",
        p,
        Vec3::new(0.4, 0.12, 0.6),
        Quat::from_rotation_y(angle),
        Teal,
    );
    h.rotated(
        "Service ledger bookmark",
        p + Vec3::new(0.03, -0.02, 0.34),
        Vec3::new(0.06, 0.015, 0.17),
        Quat::from_rotation_y(angle),
        Red,
    );
}

fn lamp(h: &mut HousePlan, p: Vec3) {
    h.sphere("Lamp shade", p, Vec3::new(0.32, 0.12, 0.32), Cream);
    h.pipe(p + Vec3::Y * 0.08, p + Vec3::Y * 0.28, 0.035, Metal);
}

fn bench(h: &mut HousePlan, p: Vec3, paint: Paint) {
    h.block(
        "Courtyard slatted bench seat",
        p + Vec3::Y * 0.55,
        Vec3::new(3.4, 0.16, 0.85),
        paint,
        true,
    );
    h.block(
        "Courtyard slatted bench back",
        p + Vec3::new(0., 0.98, -0.4),
        Vec3::new(3.4, 0.75, 0.12),
        paint,
        true,
    );
    for x in [-1.35, 1.35] {
        h.block(
            "Courtyard bench foot",
            p + Vec3::new(x, 0.23, 0.),
            Vec3::new(0.15, 0.46, 0.66),
            DarkWood,
            true,
        );
    }
    for x in [-1.4, -0.7, 0., 0.7, 1.4] {
        h.deco(
            "Bench painted slat joint",
            p + Vec3::new(x, 0.64, 0.),
            Vec3::new(0.025, 0.015, 0.84),
            Cream,
        );
    }
}

fn drain(h: &mut HousePlan, p: Vec3, length: f32) {
    h.deco(
        "Service drainage channel",
        p,
        Vec3::new(0.38, 0.025, length),
        Black,
    );
    for i in 0..(length / 0.18) as usize {
        h.deco(
            "Drain iron crossbar",
            p + Vec3::new(0., 0.022, -length * 0.5 + i as f32 * 0.18),
            Vec3::new(0.36, 0.025, 0.045),
            Metal,
        );
    }
}

fn shelf(h: &mut HousePlan, p: Vec3, q: Quat) {
    for side in [-1., 1.] {
        h.block(
            "Service shelving upright",
            p + q * Vec3::new(side * 0.75, 1.1, 0.),
            Vec3::new(0.12, 2.2, 0.12),
            Teal,
            true,
        );
    }
    for level in 0..3 {
        let y = 0.28 + level as f32 * 0.7;
        h.rotated(
            "Service potting shelf",
            p + Vec3::Y * y,
            Vec3::new(1.7, 0.08, 0.65),
            q,
            Wood,
        );
        for i in 0..3 {
            flower_pot(
                h,
                p + q * Vec3::new(-0.5 + i as f32 * 0.5, y + 0.04, 0.),
                0.16,
                level,
            );
        }
    }
}

fn pegboard(h: &mut HousePlan, p: Vec3, width: f32) {
    h.deco(
        "Service tool pegboard",
        p,
        Vec3::new(width, 1.05, 0.08),
        Wood,
    );
    for column in 0..(width / 0.24) as usize {
        for row in 0..4 {
            h.deco(
                "Tool board drilled hole",
                p + Vec3::new(
                    -width * 0.5 + 0.14 + column as f32 * 0.24,
                    -0.36 + row as f32 * 0.24,
                    0.048,
                ),
                Vec3::new(0.028, 0.028, 0.01),
                Black,
            );
        }
    }
    for i in 0..4 {
        let x = (i as f32 - 1.5) * width * 0.21;
        let q = Quat::from_rotation_z(-0.14 + i as f32 * 0.08);
        h.rotated(
            "Service hanging tool grip",
            p + Vec3::new(x, -0.05, 0.09),
            Vec3::new(0.07, 0.54, 0.065),
            q,
            if i % 2 == 0 { Red } else { Teal },
        );
        h.rotated(
            "Service hanging tool head",
            p + Vec3::new(x, 0.24, 0.1),
            Vec3::new(0.27, 0.12, 0.065),
            q,
            Metal,
        );
        h.deco(
            "Service peg hook",
            p + Vec3::new(x, 0.32, 0.11),
            Vec3::new(0.035, 0.065, 0.12),
            Metal,
        );
    }
}

fn spool(h: &mut HousePlan, p: Vec3) {
    cylinder(
        h,
        "Garage cable spool core",
        p + Vec3::Y * 0.42,
        0.37,
        0.7,
        DarkWood,
        true,
    );
    for y in [0.12, 0.78] {
        cylinder(
            h,
            "Garage cable spool flange",
            p + Vec3::Y * y,
            0.55,
            0.09,
            Wood,
            false,
        );
    }
    for y in [0.25, 0.36, 0.47, 0.58] {
        cylinder(
            h,
            "Garage coiled cable",
            p + Vec3::Y * y,
            0.4,
            0.075,
            Orange,
            false,
        );
    }
}

fn tool_cart(h: &mut HousePlan, p: Vec3) {
    h.block(
        "Garage repair trolley chassis",
        p + Vec3::Y * 0.42,
        Vec3::new(1.9, 0.52, 2.8),
        Red,
        true,
    );
    h.deco(
        "Repair trolley work mat",
        p + Vec3::Y * 0.7,
        Vec3::new(1.7, 0.045, 2.6),
        Black,
    );
    for x in [-0.85, 0.85] {
        for z in [-1.1, 1.1] {
            h.sphere(
                "Repair trolley rubber caster",
                p + Vec3::new(x, 0.18, z),
                Vec3::splat(0.18),
                Black,
            );
            h.deco(
                "Repair trolley caster bracket",
                p + Vec3::new(x, 0.3, z),
                Vec3::new(0.08, 0.2, 0.08),
                Metal,
            );
        }
    }
    h.beam(
        "Repair trolley bent handle",
        p + Vec3::new(-0.75, 0.6, -1.25),
        p + Vec3::new(-0.75, 1.15, -1.5),
        0.065,
        Metal,
    );
    h.beam(
        "Repair trolley bent handle",
        p + Vec3::new(0.75, 0.6, -1.25),
        p + Vec3::new(0.75, 1.15, -1.5),
        0.065,
        Metal,
    );
    h.beam(
        "Repair trolley handle grip",
        p + Vec3::new(-0.75, 1.15, -1.5),
        p + Vec3::new(0.75, 1.15, -1.5),
        0.075,
        DarkWood,
    );
    for i in 0..3 {
        h.rotated(
            "Repair trolley timber offcut",
            p + Vec3::new(0., 0.79 + i as f32 * 0.08, 0.2),
            Vec3::new(1.4, 0.07, 0.28),
            Quat::from_rotation_y(i as f32 * 0.09 - 0.08),
            Cream,
        );
    }
}

fn coiled_hose(h: &mut HousePlan, p: Vec3, q: Quat) {
    for turn in 0..3 {
        let radius = 0.27 + turn as f32 * 0.075;
        for i in 0..12 {
            let a = i as f32 * std::f32::consts::TAU / 12.;
            let b = (i + 1) as f32 * std::f32::consts::TAU / 12.;
            h.beam(
                "Wall hose painted coil",
                p + q * Vec3::new(a.cos() * radius, a.sin() * radius, turn as f32 * 0.025),
                p + q * Vec3::new(b.cos() * radius, b.sin() * radius, turn as f32 * 0.025),
                0.045,
                Teal,
            );
        }
    }
    h.beam(
        "Wall hose loose end",
        p + q * Vec3::new(0.4, 0., 0.),
        p + q * Vec3::new(0.42, -0.63, 0.04),
        0.045,
        Teal,
    );
    h.rotated(
        "Wall hose brass nozzle",
        p + q * Vec3::new(0.42, -0.65, 0.04),
        Vec3::new(0.075, 0.16, 0.075),
        q,
        Yellow,
    );
}

fn closed_window(h: &mut HousePlan, p: Vec3, q: Quat, size: Vec2) {
    h.rotated(
        "Service closed window glass",
        p,
        Vec3::new(size.x, size.y, 0.05),
        q,
        Glass,
    );
    for side in [-1., 1.] {
        h.rotated(
            "Service window side frame",
            p + q * Vec3::new(side * size.x * 0.5, 0., 0.04),
            Vec3::new(0.1, size.y + 0.18, 0.1),
            q,
            Cream,
        );
        h.rotated(
            "Service window horizontal frame",
            p + q * Vec3::new(0., side * size.y * 0.5, 0.04),
            Vec3::new(size.x + 0.18, 0.1, 0.1),
            q,
            Cream,
        );
    }
    h.rotated(
        "Service window central mullion",
        p + q * Vec3::Z * 0.06,
        Vec3::new(0.07, size.y, 0.08),
        q,
        Cream,
    );
    h.rotated(
        "Service window deep sill",
        p + q * Vec3::new(0., -size.y * 0.5 - 0.07, 0.12),
        Vec3::new(size.x + 0.3, 0.08, 0.36),
        q,
        Wood,
    );
}

/// Original seed, tool and rain-bird panels. All marks follow the crooked
/// board's transform; no flat decal or generated stock painting crosses a door.
fn mural(h: &mut HousePlan, p: Vec3, facing: Quat, motif: usize) {
    let q = facing * Quat::from_rotation_z(-0.065 + motif as f32 * 0.045);
    h.rotated(
        "Service mural backing",
        p,
        Vec3::new(2.4, 1.45, 0.11),
        q,
        DarkWood,
    );
    h.rotated(
        "Service mural painted board",
        p + q * Vec3::Z * 0.075,
        Vec3::new(2.18, 1.24, 0.035),
        q,
        Cream,
    );
    let local = |x, y| p + q * Vec3::new(x, y, 0.13);
    match motif % 3 {
        0 => {
            h.beam(
                "Mural seedling stem",
                local(-0.1, -0.47),
                local(0.1, 0.4),
                0.045,
                Teal,
            );
            for (x, y, side) in [(-0.25, -0.2, -1.), (0.25, 0., 1.), (-0.17, 0.23, -1.)] {
                h.rotated(
                    "Mural painted leaf",
                    local(x, y),
                    Vec3::new(0.46, 0.17, 0.025),
                    q * Quat::from_rotation_z(side * 0.45),
                    Leaf,
                );
            }
            painted_dot(h, local(0.76, 0.29), q, Vec2::new(0.16, 0.16), Yellow);
            for x in [-0.8, -0.55, 0.6] {
                h.beam(
                    "Mural seed furrow",
                    local(x - 0.08, -0.43),
                    local(x + 0.08, -0.39),
                    0.025,
                    Wood,
                );
            }
        }
        1 => {
            h.beam(
                "Mural rake handle",
                local(-0.65, -0.44),
                local(0.24, 0.4),
                0.075,
                Red,
            );
            h.beam(
                "Mural wrench handle",
                local(0.62, -0.43),
                local(-0.22, 0.38),
                0.075,
                Teal,
            );
            h.beam(
                "Mural rake crosspiece",
                local(0.05, 0.43),
                local(0.49, 0.19),
                0.065,
                DarkWood,
            );
            for x in [-0.3, -0.12, 0.06] {
                h.beam(
                    "Mural rake tine",
                    local(x + 0.35, 0.4 - x * 0.5),
                    local(x + 0.46, 0.55 - x * 0.5),
                    0.04,
                    DarkWood,
                );
            }
            painted_dot(h, local(-0.26, 0.41), q, Vec2::new(0.18, 0.18), Teal);
            painted_dot(h, local(-0.3, 0.49), q, Vec2::new(0.11, 0.12), Cream);
        }
        _ => {
            painted_dot(h, local(-0.25, -0.1), q, Vec2::new(0.38, 0.22), Teal);
            painted_dot(h, local(0.13, 0.08), q, Vec2::new(0.18, 0.18), Teal);
            painted_dot(h, local(0.19, 0.12), q, Vec2::new(0.035, 0.035), Black);
            h.beam(
                "Mural rain bird beak",
                local(0.26, 0.05),
                local(0.49, 0.02),
                0.07,
                Orange,
            );
            h.beam(
                "Mural rain bird tail",
                local(-0.51, -0.08),
                local(-0.85, 0.14),
                0.1,
                Teal,
            );
            for x in [-0.38, -0.15] {
                h.beam(
                    "Mural bird leg",
                    local(x, -0.24),
                    local(x + 0.04, -0.46),
                    0.035,
                    DarkWood,
                );
            }
            for x in [0.65, 0.85] {
                h.beam(
                    "Mural falling rain",
                    local(x, 0.47),
                    local(x - 0.09, 0.18),
                    0.04,
                    PaleBlue,
                );
            }
        }
    }
    for x in [-1.02, 1.02] {
        painted_dot(h, local(x, 0.49), q, Vec2::splat(0.03), Metal);
    }
}

fn painted_dot(h: &mut HousePlan, p: Vec3, q: Quat, size: Vec2, paint: Paint) {
    h.pieces.push(Piece {
        name: "Service mural brush mark",
        transform: Transform::from_translation(p)
            .with_rotation(q)
            .with_scale(Vec3::new(size.x, size.y, 0.017)),
        paint,
        shape: Shape::Sphere,
    });
}

fn sign(h: &mut HousePlan, p: Vec3, facing: Quat, motif: usize) {
    let q = facing * Quat::from_rotation_z(-0.06);
    h.rotated(
        "Service painted wayfinding board",
        p,
        Vec3::new(1.45, 0.4, 0.07),
        q,
        Cream,
    );
    for i in 0..3 {
        h.rotated(
            "Service sign hand-painted dash",
            p + q * Vec3::new(-0.48 + i as f32 * 0.21, 0., 0.045),
            Vec3::new(0.11, 0.06 + i as f32 * 0.025, 0.015),
            q,
            [Teal, Red, Purple][motif % 3],
        );
    }
    h.beam(
        "Service sign arrow",
        p + q * Vec3::new(0.17, 0., 0.05),
        p + q * Vec3::new(0.55, 0., 0.05),
        0.04,
        DarkWood,
    );
    for side in [-1., 1.] {
        h.beam(
            "Service sign arrowhead",
            p + q * Vec3::new(0.43, side * 0.1, 0.05),
            p + q * Vec3::new(0.55, 0., 0.05),
            0.04,
            DarkWood,
        );
    }
}

fn chain(h: &mut HousePlan, from: usize, points: &[Vec3]) -> Vec<usize> {
    let mut previous = from;
    points
        .iter()
        .map(|&position| {
            let id = h.node(position);
            h.link(previous, id);
            previous = id;
            id
        })
        .collect()
}

fn existing_node(h: &HousePlan, position: Vec3) -> usize {
    h.navigation
        .iter()
        .position(|node| node.pos.abs_diff_eq(position, 0.001))
        .expect("house authors the yard anchor before the service routes")
}

fn navigation(h: &mut HousePlan) {
    let west_yard = existing_node(h, Vec3::new(-15., 0., 12.));
    let east_yard = existing_node(h, EAST_YARD);
    let garden = chain(
        h,
        west_yard,
        &[
            Vec3::new(-15., 0., 8.5),
            WEST_GATE,
            Vec3::new(-23., 0., 8.5),
            Vec3::new(-23., 0., -3.),
            Vec3::new(-23., 0., -10.),
            Vec3::new(-23., 0., -16.),
            Vec3::new(-23., 0., -18.),
        ],
    );
    let shed = chain(
        h,
        garden[4],
        &[Vec3::new(-26., 0., -10.), Vec3::new(-30., 0., -10.)],
    );
    let allotments = chain(
        h,
        garden[2],
        &[
            Vec3::new(-30., 0., 8.5),
            Vec3::new(-34., 0., 8.5),
            Vec3::new(-34., 0., -3.),
            Vec3::new(-30., 0., -3.),
            Vec3::new(-30., 0., -6.),
        ],
    );
    h.link(allotments[4], shed[1]);
    let rear = chain(
        h,
        garden[6],
        &[
            Vec3::new(-15., 0., -18.),
            Vec3::new(0., 0., -18.),
            Vec3::new(17., 0., -18.),
            Vec3::new(17., 0., -24.),
            Vec3::new(20., 0., -24.),
            Vec3::new(26.5, 0., -24.),
            Vec3::new(26.5, 0., -15.),
            Vec3::new(26.5, 0., -13.),
            Vec3::new(26.5, 0., -8.),
            Vec3::new(26.5, 0., -5.),
            Vec3::new(26.5, 0., -1.),
            Vec3::new(26.5, 0., 5.),
            Vec3::new(21., 0., 5.),
            EAST_GATE,
            Vec3::new(18., 0., 5.),
        ],
    );
    h.link(rear[14], east_yard);
    let nursery = chain(
        h,
        rear[0],
        &[
            Vec3::new(-15., 0., -28.),
            Vec3::new(-9., 0., -28.),
            Vec3::new(-7.2, 0., -28.),
            Vec3::new(0., 0., -28.),
            Vec3::new(0., 0., -31.5),
        ],
    );
    let front_door = chain(h, rear[1], &[Vec3::new(0., 0., -23.)]);
    h.link(front_door[0], nursery[3]);
    let side_door = chain(
        h,
        rear[9],
        &[
            Vec3::new(24., 0., -5.),
            Vec3::new(22., 0., -5.),
            Vec3::new(21., 0., -5.),
        ],
    );
    h.link(side_door[2], rear[12]);
    let bottom = chain(
        h,
        rear[9],
        &[
            Vec3::new(28.5, 0., -5.),
            Vec3::new(28.5, 0., -1.8),
            Vec3::new(GARAGE_STAIR_X, 0., -1.8),
        ],
    );
    let mut previous = bottom[2];
    for i in 0..STEPS {
        let id = h.node(Vec3::new(
            GARAGE_STAIR_X,
            (i + 1) as f32 * STEP_RISE,
            -2.2 - (i as f32 + 0.5) * STEP_RUN,
        ));
        h.link(previous, id);
        previous = id;
    }
    let roof = chain(
        h,
        previous,
        &[
            Vec3::new(GARAGE_STAIR_X, ROOF_Y, -12.2),
            Vec3::new(27.4, ROOF_Y, -12.2),
            Vec3::new(23.4, ROOF_Y, -12.2),
            Vec3::new(20., ROOF_Y, -12.2),
            Vec3::new(20., ROOF_Y, -13.4),
        ],
    );
    previous = roof[4];
    for i in 0..STEPS {
        let id = h.node(Vec3::new(
            20.,
            (STEPS - i) as f32 * STEP_RISE,
            -13.4 - (i as f32 + 0.5) * STEP_RUN,
        ));
        h.link(previous, id);
        previous = id;
    }
    let foot = chain(h, previous, &[Vec3::new(20., 0., -23.2)]);
    h.link(foot[0], rear[4]);
    // Keep the weather desk branch last: this also brackets the service graph
    // independently of the underground graph which is appended afterwards.
    chain(
        h,
        roof[1],
        &[Vec3::new(27.4, ROOF_Y, -5.), Vec3::new(25.6, ROOF_Y, -5.)],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ai::{AlertState, Neighbor},
        glass::GlassState,
        player::{MoveInput, PLAYER_HALF_WIDTH, Player, STAND_HEIGHT},
        props::PropKind,
        world::{CollisionWorld, line_of_sight, segment_hit},
    };

    fn node_at(plan: &HousePlan, point: Vec3) -> usize {
        plan.navigation
            .iter()
            .position(|node| node.pos.abs_diff_eq(point, 0.001))
            .unwrap_or_else(|| panic!("missing service-route node at {point:?}"))
    }

    fn service_nodes(plan: &HousePlan) -> std::ops::RangeInclusive<usize> {
        node_at(plan, Vec3::new(-15., 0., 8.5))..=node_at(plan, Vec3::new(25.6, ROOF_Y, -5.))
    }

    fn first_service_piece(plan: &HousePlan) -> usize {
        plan.pieces
            .iter()
            .position(|piece| piece.name == "Service garden gateway post")
            .expect("service geometry must be appended to the house")
    }

    #[test]
    fn static_optical_registration_contains_only_the_nine_authored_nursery_glazing_solids() {
        let plan = HousePlan::default();
        let glazing: Vec<_> = plan
            .pieces
            .iter()
            .filter(|piece| {
                matches!(
                    piece.name,
                    "Nursery south glazing"
                        | "Nursery west glazing"
                        | "Nursery north glazing"
                        | "Nursery east glazing"
                        | "Nursery greenhouse glass roof"
                )
            })
            .map(|piece| Aabb::from_center(piece.transform.translation, piece.transform.scale))
            .collect();
        assert_eq!(glazing.len(), 9);
        assert_eq!(plan.sight_transmitting, glazing);
        let glass = GlassState::from_plan(&plan);
        for bounds in &glazing {
            assert_eq!(
                plan.colliders
                    .iter()
                    .filter(|solid| *solid == bounds)
                    .count(),
                1
            );
            assert!(glass.panes().iter().all(|pane| pane.bounds != *bounds));
        }
    }

    #[test]
    fn actual_nursery_transmits_sight_both_ways_but_blocks_bodies_reach_sound_and_breaking() {
        let plan = HousePlan::default();
        let collision = CollisionWorld {
            solids: plan.colliders.clone(),
            sight_transmitting: plan.sight_transmitting.clone(),
            static_count: plan.colliders.len(),
            ..default()
        };
        let mut glass = GlassState::from_plan(&plan);
        for (name, normal) in [
            ("Nursery north glazing", Vec3::Z),
            ("Nursery east glazing", Vec3::X),
        ] {
            let piece = plan.pieces.iter().find(|piece| piece.name == name).unwrap();
            let point = piece.transform.translation.with_y(1.65);
            for side in [-1., 1.] {
                let from = point + normal * (1.5 * side);
                let to = point - normal * (1.5 * side);
                let forward = -normal * side;
                assert!(collision.visible(from, to), "{name}, side={side}");
                assert!(!line_of_sight(from, to, &collision.solids));
                let mut player = Player::new(from.with_y(0.005));
                assert!(
                    !collision
                        .solids
                        .iter()
                        .any(|solid| player.aabb().overlaps(solid))
                );
                player.translate(to - from, &collision.solids, 0.);
                assert!((player.pos - point).dot(normal) * side > PLAYER_HALF_WIDTH);
                assert!(
                    !collision
                        .solids
                        .iter()
                        .any(|solid| player.aabb().overlaps(solid))
                );

                let target = Player::new(to.with_y(0.005));
                let mut neighbor = Neighbor::default();
                neighbor.body.pos = from.with_y(0.005);
                neighbor.facing = forward;
                neighbor.tick(1. / 60., &target, &plan, &collision);
                assert!(neighbor.awareness > 0., "{name}, side={side}");
                let movement = target.pos - neighbor.body.pos;
                neighbor.body.translate(movement, &collision.solids, 0.26);
                assert!((neighbor.body.pos - point).dot(normal) * side > PLAYER_HALF_WIDTH);

                let mut listener = Neighbor::default();
                listener.body.pos = from.with_y(0.005);
                listener.hear(target.pos, 6., &collision.solids);
                assert_eq!(listener.state, AlertState::Patrol);
                listener.hear(target.pos, 6., &[]);
                assert_eq!(listener.state, AlertState::Investigate);

                // Close enough for a catch or E reach in open air. Sight must
                // not grant either action through the intact nursery wall.
                let near_target = Player::new((point + forward * 0.6).with_y(0.005));
                let mut near = Neighbor::default();
                near.body.pos = (point - forward * 0.6).with_y(0.005);
                near.body.yaw = (-forward.x).atan2(-forward.z);
                near.facing = forward;
                assert!(crate::game::can_interact(
                    &near.body,
                    near_target.eye(),
                    &[]
                ));
                assert!(!crate::game::can_interact(
                    &near.body,
                    near_target.eye(),
                    &collision.solids
                ));
                assert!(!near.tick(1. / 60., &near_target, &plan, &collision));
                assert!(near.awareness > 0.);
                assert!(
                    glass
                        .shatter_sweep(
                            ItemKind::Box,
                            from,
                            to,
                            Vec3::splat(0.32),
                            forward * 18.,
                            &collision.solids,
                        )
                        .is_none()
                );
            }
        }
        assert!(glass.snapshot().broken.is_empty());
        for (name, normal) in [
            ("Nursery rear mullion", Vec3::Z),
            ("Garage west wall", Vec3::X),
        ] {
            let piece = plan.pieces.iter().find(|piece| piece.name == name).unwrap();
            let bounds = Aabb::from_center(piece.transform.translation, piece.transform.scale);
            assert!(!collision.sight_transmitting.contains(&bounds));
            for side in [-1., 1.] {
                let from = piece.transform.translation + normal * (1.5 * side);
                let to = piece.transform.translation - normal * (1.5 * side);
                assert!(!collision.visible(from, to), "opaque {name}, side={side}");
                assert!(!line_of_sight(from, to, &collision.solids));
            }
        }
    }

    #[test]
    fn room_volumes_describe_the_garden_interiors_and_roof_separately() {
        let plan = HousePlan::default();
        for (point, expected) in [
            (Vec3::new(-23., 0.9, 8.5), GARDEN_ROOM),
            (Vec3::new(-30., 0.9, -10.), SHED_ROOM),
            (Vec3::new(-15., 0.9, -18.), COURTYARD_ROOM),
            (Vec3::new(0., 0.9, -28.), GREENHOUSE_ROOM),
            (Vec3::new(26.5, 0.9, -5.), GARAGE_ROOM),
            (Vec3::new(27.4, ROOF_Y + 0.9, -12.2), ROOF_ROOM),
        ] {
            assert_eq!(plan.room_at(point), expected, "room at {point:?}");
        }
        // The raised roof volume must not swallow the ground-level repair bay.
        assert_ne!(plan.room_at(Vec3::new(27.4, 1., -12.2)), ROOF_ROOM);
    }

    #[test]
    fn gateways_and_doors_have_wide_clearance_but_adjacent_walls_are_solid() {
        let plan = HousePlan::default();
        for (center, tangent) in [
            (WEST_GATE, Vec3::Z),
            (EAST_GATE, Vec3::Z),
            (Vec3::new(-23., 0., -16.), Vec3::X),
            (Vec3::new(-26., 0., -10.), Vec3::Z),
            (Vec3::new(-30., 0., -6.), Vec3::X),
            (Vec3::new(0., 0., -23.), Vec3::X),
            (Vec3::new(-9., 0., -28.), Vec3::Z),
            (Vec3::new(26.5, 0., -1.), Vec3::X),
            (Vec3::new(22., 0., -5.), Vec3::Z),
            (Vec3::new(26.5, 0., -13.), Vec3::X),
        ] {
            for offset in [-0.75, 0., 0.75] {
                let player = Player::new(center + tangent * offset + Vec3::Y * 0.005);
                assert!(
                    !plan
                        .colliders
                        .iter()
                        .any(|solid| player.aabb().overlaps(solid)),
                    "blocked standing doorway at {:?}",
                    player.pos,
                );
            }
        }
        for wall in [
            Vec3::new(-19.5, 0.6, 1.6),
            Vec3::new(19.5, 0.6, -1.),
            Vec3::new(-34., 1.3, -10.),
            Vec3::new(-30., 1.3, -14.),
            Vec3::new(-26., 1.3, -7.),
            Vec3::new(0., 1.3, -33.),
            Vec3::new(7., 1.3, -28.),
            Vec3::new(22., 1.3, -8.),
            Vec3::new(34., 1.3, -7.),
        ] {
            assert!(
                plan.colliders.iter().any(|solid| solid.contains(wall)),
                "missing wall at {wall:?}"
            );
        }
    }

    #[test]
    fn every_service_navigation_link_clears_walls_and_standing_headroom() {
        let plan = HousePlan::default();
        for id in service_nodes(&plan) {
            let from = plan.navigation[id].pos;
            for &next in &plan.navigation[id].links {
                let to = plan.navigation[next].pos;
                // Sweep a standing upper body, expanded in X/Z by its true
                // width. The lower 46 cm is handled by the step controller;
                // the extra 18 cm overhead covers early contact with a tread.
                let base = 0.46;
                let upper = STAND_HEIGHT + STEP_RISE + 0.01;
                for solid in &plan.colliders {
                    let swept = Aabb {
                        min: solid.min
                            - Vec3::new(PLAYER_HALF_WIDTH, upper - base, PLAYER_HALF_WIDTH),
                        max: solid.max + Vec3::new(PLAYER_HALF_WIDTH, 0., PLAYER_HALF_WIDTH),
                    };
                    assert!(
                        segment_hit(from + Vec3::Y * base, to + Vec3::Y * base, &swept).is_none(),
                        "service link {from:?} -> {to:?} crosses {solid:?}",
                    );
                }
                assert!(
                    plan.navigation[next].links.contains(&id),
                    "one-way service link"
                );
            }
        }
    }

    #[test]
    fn roof_opening_exposes_the_flight_and_leaves_a_supported_top_landing() {
        let plan = HousePlan::default();
        let start = first_service_piece(&plan);
        let roof: Vec<_> = plan.pieces[start..plan.underground_start]
            .iter()
            .filter(|piece| piece.name == "Garage roof around stair opening")
            .map(|piece| Aabb::from_center(piece.transform.translation, piece.transform.scale))
            .collect();
        assert_eq!(roof.len(), 4);
        let stairwell = Aabb {
            min: Vec3::new(30.2, 3.37, -11.3),
            max: Vec3::new(33.1, 3.59, -2.),
        };
        assert!(roof.iter().all(|slab| !slab.overlaps(&stairwell)));
        assert!(
            roof.iter()
                .any(|slab| slab.contains(Vec3::new(GARAGE_STAIR_X, 3.5, -12.2)))
        );
        for i in 0..STEPS {
            let tread = Vec3::new(
                GARAGE_STAIR_X,
                (i + 1) as f32 * STEP_RISE,
                -2.2 - (i as f32 + 0.5) * STEP_RUN,
            );
            let eye_to_head = Aabb {
                min: tread + Vec3::new(-0.3, 0.46, -0.3),
                max: tread + Vec3::new(0.3, STAND_HEIGHT + STEP_RISE, 0.3),
            };
            assert!(
                !plan
                    .colliders
                    .iter()
                    .any(|solid| eye_to_head.overlaps(solid)),
                "headroom at tread {i}"
            );
        }
    }

    fn walk_to(player: &mut Player, destination: Vec3, solids: &[Aabb]) {
        for _ in 0..1200 {
            let direction = (destination - player.pos).with_y(0.);
            if direction.length() < 0.13 && (player.pos.y - destination.y).abs() < 0.4 {
                return;
            }
            if direction.length_squared() > 0.0001 {
                player.yaw = (-direction.x).atan2(-direction.z);
            }
            let previous = player.pos;
            player.step(
                1. / 60.,
                &MoveInput {
                    forward: if direction.length() > 0.07 { 1. } else { 0. },
                    strafe: 0.,
                    jump: false,
                    run: false,
                    crouch: false,
                    look: Vec2::ZERO,
                },
                solids,
            );
            assert!(
                player.pos.distance(previous) < 0.55,
                "route teleported instead of walking"
            );
            assert!(player.pos.y >= -0.02, "route fell below the outdoor ground");
        }
        panic!(
            "walking route stuck at {:?}, trying to reach {destination:?}",
            player.pos
        );
    }

    fn walk_graph_route(plan: &HousePlan, player: &mut Player, destination: Vec3) {
        let route = plan.route(player.pos, destination);
        assert!(
            !route.is_empty(),
            "disconnected service destination {destination:?}"
        );
        assert!(route.last().unwrap().distance(destination) < 0.01);
        for point in route {
            walk_to(player, point, &plan.colliders);
        }
    }

    #[test]
    fn walking_loop_reaches_shed_nursery_garage_and_roof_without_jumps() {
        let plan = HousePlan::default();
        let mut player = Player::new(Vec3::new(-15., 0., 12.));
        for stop in [
            WEST_GATE,
            Vec3::new(-30., 0., -10.),
            Vec3::new(-30., 0., -6.),
            Vec3::new(-34., 0., -3.),
            Vec3::new(-23., 0., 8.5),
            Vec3::new(-23., 0., -18.),
            Vec3::new(0., 0., -28.),
            Vec3::new(26.5, 0., -5.),
            Vec3::new(GARAGE_STAIR_X, 0., -1.8),
            Vec3::new(GARAGE_STAIR_X, ROOF_Y, -12.2),
            Vec3::new(25.6, ROOF_Y, -5.),
            Vec3::new(20., ROOF_Y, -12.2),
            Vec3::new(20., 0., -24.),
            EAST_GATE,
            EAST_YARD,
        ] {
            walk_graph_route(&plan, &mut player, stop);
        }
        assert!(player.pos.y.abs() < 0.01);
    }

    #[test]
    fn external_stairs_also_climb_and_internal_stairs_descend() {
        let plan = HousePlan::default();
        let mut player = Player::new(Vec3::new(20., 0., -24.));
        for stop in [
            Vec3::new(20., ROOF_Y, -12.2),
            Vec3::new(GARAGE_STAIR_X, ROOF_Y, -12.2),
            Vec3::new(GARAGE_STAIR_X, 0., -1.8),
            Vec3::new(26.5, 0., -5.),
        ] {
            walk_graph_route(&plan, &mut player, stop);
        }
        assert!(player.pos.y.abs() < 0.01);
    }

    #[test]
    fn carryable_homes_are_supported_clear_and_use_only_shared_prop_kinds() {
        let plan = HousePlan::default();
        for (kind, home) in MOVABLES {
            assert!(matches!(
                kind,
                ItemKind::Bottle | ItemKind::Ball | ItemKind::WateringCan | ItemKind::Box
            ));
            let body = Aabb::from_center(home, kind.size());
            assert!(
                !plan.colliders.iter().any(|solid| solid.overlaps(&body)),
                "{kind:?} home intersects solid"
            );
            let probe = Aabb {
                min: body.min - Vec3::Y * 0.035,
                max: body.max.with_y(body.min.y + 0.005),
            };
            assert!(
                plan.colliders.iter().any(|solid| solid.overlaps(&probe)),
                "{kind:?} has no supporting surface"
            );
        }
    }

    #[test]
    fn new_fixtures_stay_aboveground_and_clear_the_basement_entrance() {
        let plan = HousePlan::default();
        let first = first_service_piece(&plan);
        assert!(first < plan.underground_start);
        assert_eq!(
            plan.pieces[plan.underground_start].name,
            "Labyrinth concrete floor"
        );
        let new_pieces = &plan.pieces[first..plan.underground_start];
        let entrance = Aabb {
            min: Vec3::new(-9.3, -1., -9.7),
            max: Vec3::new(-6.7, 3., -4.9),
        };
        for piece in new_pieces {
            assert!(piece.transform.is_finite() && piece.transform.scale.cmpgt(Vec3::ZERO).all());
            let bounds = Aabb::from_center(piece.transform.translation, piece.transform.scale);
            assert!(
                !bounds.overlaps(&entrance),
                "new geometry touches the basement entrance: {}",
                piece.name
            );
        }
        for fixture in ["Lamp shade", "Drawer pull", "Book", "Sink"] {
            assert!(
                new_pieces.iter().any(
                    |piece| piece.name == fixture && PropKind::from_piece(piece.name).is_some()
                ),
                "missing reusable interaction {fixture}"
            );
        }
        assert!(!new_pieces.iter().any(|piece| piece.name == "Shower valve"));
    }
}
