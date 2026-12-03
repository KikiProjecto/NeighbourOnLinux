//! A copied maintenance map, opened by reading the entrance board and pressing Tab.
use super::{BasementProgress, CELL, FLOOR, Labyrinth, ROOMS, WIDTH, cell_center};
use crate::{
    game::{GameCamera, GameSet, Outcome, Session},
    player::Player,
};
use bevy::{ecs::system::SystemParam, prelude::*};

const INK: Color = Color::srgb(0.93, 0.92, 0.86);
const MUTED: Color = Color::srgb(0.67, 0.72, 0.69);
const ACCENT: Color = Color::srgb(0.94, 0.65, 0.32);
const PANEL: Color = Color::srgba(0.025, 0.037, 0.039, 0.97);
const CORRIDOR: Color = Color::srgb(0.075, 0.105, 0.105);
const CHAMBER: Color = Color::srgb(0.14, 0.19, 0.18);
const WALL: Color = Color::srgb(0.56, 0.62, 0.57);
const COMPLETE: Color = Color::srgb(0.62, 0.9, 0.54);
const LOCKED: Color = Color::srgb(0.85, 0.56, 0.43);
const CIRCUIT_COLORS: [Color; 3] = [
    Color::srgb(0.95, 0.51, 0.2),
    Color::srgb(0.18, 0.76, 0.79),
    Color::srgb(0.72, 0.5, 0.91),
];
const CELL_PERCENT: f32 = 100. / WIDTH as f32;
const MARKER_PERCENT: f32 = 4.6;
const WALL_PERCENT: f32 = 0.56;

#[derive(Component)]
struct MapPanel;
#[derive(Component)]
struct MapPlayer;
#[derive(Component)]
struct MapBreaker(usize);
#[derive(Component)]
struct MapStatus;
#[derive(Component)]
struct MapObjectiveStatus(usize);
#[derive(Component)]
struct MapTypefaceText;
#[derive(Resource)]
struct MapTypeface(Handle<Font>);

pub(super) fn install(app: &mut App) {
    app.add_systems(
        Startup,
        (setup, ApplyDeferred, apply_map_typeface)
            .chain()
            .after(GameSet::Setup),
    )
    .add_systems(
        Update,
        update.after(super::controls).after(GameSet::Presentation),
    );
}

fn label(value: &str, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextFont::from_font_size(size),
        TextColor(color),
        MapTypefaceText,
    )
}

fn rectangle(left: f32, top: f32, width: f32, height: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: percent(left),
        top: percent(top),
        width: percent(width),
        height: percent(height),
        ..default()
    }
}

fn cell_marker(code: &str, x: f32, z: f32, color: Color) -> impl Bundle {
    let left = (x / WIDTH as f32 * 100. - MARKER_PERCENT * 0.5).clamp(0., 100. - MARKER_PERCENT);
    let top = (z / WIDTH as f32 * 100. - MARKER_PERCENT * 0.5).clamp(0., 100. - MARKER_PERCENT);
    let mut node = rectangle(left, top, MARKER_PERCENT, MARKER_PERCENT);
    node.align_items = AlignItems::Center;
    node.justify_content = JustifyContent::Center;
    node.flex_direction = FlexDirection::Row;
    node.min_width = px(13.);
    node.min_height = px(13.);
    node.max_width = px(23.);
    node.max_height = px(23.);
    (
        Text::new(code),
        TextFont::from_font_size(9.),
        TextColor(Color::srgb(0.035, 0.045, 0.04)),
        MapTypefaceText,
        node,
        BackgroundColor(color),
    )
}

fn objective_label(index: usize) -> &'static str {
    match index {
        0 => "01  OLD BOILER ROOM / CIRCUIT",
        1 => "02  GENERATOR VAULT / CIRCUIT",
        2 => "03  VENTILATION / CIRCUIT",
        3 => "KEY  EVIDENCE VAULT",
        _ => "EXIT  SERVICE DOOR",
    }
}

fn objective_state(progress: &BasementProgress, index: usize) -> (&'static str, Color) {
    match index {
        0..=2 if progress.circuits[index] => ("LIVE", COMPLETE),
        0..=2 => ("OFFLINE", MUTED),
        3 if progress.service_key => ("SECURED", COMPLETE),
        3 if progress.powered() => ("UNLOCKED", ACCENT),
        3 => ("SEALED", LOCKED),
        _ if progress.powered() && progress.service_key => ("READY", COMPLETE),
        _ => ("LOCKED", LOCKED),
    }
}

fn status_text(progress: &BasementProgress) -> String {
    let restored = progress.circuits.iter().filter(|on| **on).count();
    let key = if progress.service_key {
        "SECURED"
    } else {
        "NEEDED"
    };
    let exit = if progress.powered() && progress.service_key {
        "READY"
    } else {
        "LOCKED"
    };
    format!("POWER {restored}/3     SERVICE KEY {key}     EXIT {exit}")
}

fn setup(
    mut commands: Commands,
    mut fonts: ResMut<Assets<Font>>,
    cameras: Query<Entity, With<GameCamera>>,
) {
    let typeface = fonts.add(Font::from_bytes(
        include_bytes!("../../assets/fonts/FiraSans-Medium.ttf").to_vec(),
    ));
    commands.insert_resource(MapTypeface(typeface));
    let Ok(camera) = cameras.single() else {
        return;
    };
    let maze = Labyrinth::default();

    commands
        .spawn((
            Name::new("Underground maintenance map"),
            UiTargetCamera(camera),
            MapPanel,
            Visibility::Hidden,
            GlobalZIndex(10),
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                top: percent(10),
                width: percent(94),
                max_width: px(470),
                max_height: percent(88),
                overflow: Overflow::scroll_y(),
                padding: UiRect::all(px(15)),
                row_gap: px(8),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(PANEL),
        ))
        .with_children(|panel| {
            panel.spawn(label("MAINTENANCE MAP", 18., INK));
            panel
                .spawn(Node {
                    width: percent(100),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|header| {
                    header.spawn(label("UNDERGROUND / LEVEL B2", 10., MUTED));
                    header.spawn(label("NORTH ^", 10., MUTED));
                });
            panel.spawn((
                Node {
                    width: percent(100),
                    height: px(2),
                    ..default()
                },
                BackgroundColor(ACCENT),
            ));

            panel
                .spawn((
                    Name::new("Responsive maintenance map canvas"),
                    Node {
                        width: percent(100),
                        aspect_ratio: Some(1.),
                        flex_shrink: 0.,
                        ..default()
                    },
                    BackgroundColor(CORRIDOR),
                ))
                .with_children(|canvas| {
                    // The 2x2 floor plates distinguish named chambers from the narrower
                    // passages without changing the generated labyrinth or its routes.
                    for room in ROOMS {
                        canvas.spawn((
                            rectangle(
                                room.x as f32 * CELL_PERCENT + 0.35,
                                room.z as f32 * CELL_PERCENT + 0.35,
                                CELL_PERCENT * 2. - 0.7,
                                CELL_PERCENT * 2. - 0.7,
                            ),
                            BackgroundColor(CHAMBER),
                        ));
                    }
                    for (z, row) in maze.passages.iter().enumerate() {
                        for (x, &passages) in row.iter().enumerate() {
                            let left = x as f32 * CELL_PERCENT;
                            let top = z as f32 * CELL_PERCENT;
                            if x == 0 {
                                canvas.spawn((
                                    rectangle(left, top, WALL_PERCENT, CELL_PERCENT),
                                    BackgroundColor(WALL),
                                ));
                            }
                            if z == 0 {
                                canvas.spawn((
                                    rectangle(left, top, CELL_PERCENT, WALL_PERCENT),
                                    BackgroundColor(WALL),
                                ));
                            }
                            if passages & 2 == 0 {
                                canvas.spawn((
                                    rectangle(
                                        (x + 1) as f32 * CELL_PERCENT - WALL_PERCENT,
                                        top,
                                        WALL_PERCENT,
                                        CELL_PERCENT,
                                    ),
                                    BackgroundColor(WALL),
                                ));
                            }
                            if passages & 4 == 0 {
                                canvas.spawn((
                                    rectangle(
                                        left,
                                        (z + 1) as f32 * CELL_PERCENT - WALL_PERCENT,
                                        CELL_PERCENT,
                                        WALL_PERCENT,
                                    ),
                                    BackgroundColor(WALL),
                                ));
                            }
                        }
                    }

                    // Lettered markers retain color coding while remaining identifiable
                    // without relying on color alone.
                    for (index, room_index, code) in [(0, 0, "B"), (1, 3, "G"), (2, 8, "V")] {
                        let room = ROOMS[room_index];
                        canvas.spawn((
                            MapBreaker(index),
                            cell_marker(
                                code,
                                room.x as f32 + 1.,
                                room.z as f32 + 1.,
                                CIRCUIT_COLORS[index],
                            ),
                        ));
                    }
                    canvas.spawn(cell_marker(
                        "K",
                        ROOMS[10].x as f32 + 1.,
                        ROOMS[10].z as f32 + 1.,
                        ACCENT,
                    ));
                    canvas.spawn(cell_marker(
                        "X",
                        ROOMS[11].x as f32 + 1.,
                        ROOMS[11].z as f32 + 1.,
                        Color::srgb(0.55, 0.81, 0.91),
                    ));
                    canvas.spawn(cell_marker(
                        "S",
                        super::ENTRY.0 as f32 + 0.5,
                        super::ENTRY.1 as f32 + 0.5,
                        Color::srgb(0.78, 0.83, 0.78),
                    ));

                    let mut player_marker = rectangle(0., 0., MARKER_PERCENT, MARKER_PERCENT);
                    player_marker.align_items = AlignItems::Center;
                    player_marker.justify_content = JustifyContent::Center;
                    player_marker.min_width = px(14.);
                    player_marker.min_height = px(14.);
                    player_marker.max_width = px(25.);
                    player_marker.max_height = px(25.);
                    canvas.spawn((
                        MapPlayer,
                        Text::new("P"),
                        TextFont::from_font_size(10.),
                        TextColor(Color::srgb(0.035, 0.045, 0.04)),
                        MapTypefaceText,
                        player_marker,
                        BackgroundColor(Color::srgb(1., 0.87, 0.37)),
                    ));
                });

            panel.spawn(label(
                "P YOU     S STAIRS     B / G / V CIRCUITS     K KEY     X EXIT",
                10.,
                INK,
            ));
            panel.spawn((
                MapStatus,
                label(
                    "POWER 0/3     SERVICE KEY NEEDED     EXIT LOCKED",
                    11.,
                    ACCENT,
                ),
            ));
            panel.spawn((
                Node {
                    width: percent(100),
                    height: px(1),
                    margin: UiRect::vertical(px(2)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.68, 0.76, 0.7, 0.3)),
            ));

            for index in 0..5 {
                panel
                    .spawn((
                        Node {
                            width: percent(100),
                            min_height: px(19),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            column_gap: px(8),
                            ..default()
                        },
                        Name::new(format!("Map objective {}", index + 1)),
                    ))
                    .with_children(|row| {
                        row.spawn(label(objective_label(index), 10., INK));
                        let (state, color) = if index < 3 {
                            ("OFFLINE", MUTED)
                        } else if index == 3 {
                            ("SEALED", LOCKED)
                        } else {
                            ("LOCKED", LOCKED)
                        };
                        row.spawn((MapObjectiveStatus(index), label(state, 10., color)));
                    });
            }
            panel.spawn(label("TAB / CLOSE MAP", 10., MUTED));
        });
}

fn apply_map_typeface(
    typeface: Res<MapTypeface>,
    mut labels: Query<&mut TextFont, With<MapTypefaceText>>,
) {
    for mut label in &mut labels {
        label.font = typeface.0.clone().into();
    }
}

#[derive(SystemParam)]
struct MapState<'w> {
    progress: Res<'w, BasementProgress>,
    session: Res<'w, Session>,
}

fn update(
    state: MapState,
    players: Query<&Player>,
    mut panels: Query<&mut Visibility, With<MapPanel>>,
    mut markers: Query<&mut Node, With<MapPlayer>>,
    mut breakers: Query<(&MapBreaker, &mut BackgroundColor)>,
    mut status: Query<&mut Text, (With<MapStatus>, Without<MapObjectiveStatus>)>,
    mut objectives: Query<(&MapObjectiveStatus, &mut Text, &mut TextColor), Without<MapStatus>>,
) {
    let MapState { progress, session } = state;
    let Ok(player) = players.single() else {
        return;
    };
    let visible = !session.paused
        && progress.map_open
        && player.pos.y < FLOOR + 3.
        && session.outcome == Outcome::Exploring;
    for mut panel in &mut panels {
        panel.set_if_neq(if visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if !visible {
        return;
    }

    let origin = cell_center(0, 0) - Vec3::splat(CELL * 0.5);
    for mut marker in &mut markers {
        let left = (((player.pos.x - origin.x) / CELL) / WIDTH as f32 * 100.
            - MARKER_PERCENT * 0.5)
            .clamp(0., 100. - MARKER_PERCENT);
        let top = (((player.pos.z - origin.z) / CELL) / WIDTH as f32 * 100. - MARKER_PERCENT * 0.5)
            .clamp(0., 100. - MARKER_PERCENT);
        let wanted_left = percent(left);
        let wanted_top = percent(top);
        if marker.left != wanted_left {
            marker.left = wanted_left;
        }
        if marker.top != wanted_top {
            marker.top = wanted_top;
        }
    }
    for (breaker, mut color) in &mut breakers {
        color.set_if_neq(BackgroundColor(circuit_color(
            breaker.0,
            progress.circuits[breaker.0],
        )));
    }
    let value = status_text(&progress);
    for mut text in &mut status {
        if text.0 != value {
            text.0 = value.clone();
        }
    }
    for (objective, mut text, mut text_color) in &mut objectives {
        let (value, color) = objective_state(&progress, objective.0);
        if text.0 != value {
            text.0 = value.into();
        }
        text_color.set_if_neq(TextColor(color));
    }
}

fn circuit_color(index: usize, restored: bool) -> Color {
    if restored {
        COMPLETE
    } else {
        CIRCUIT_COLORS[index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_text_tracks_power_key_and_exit_progression() {
        let mut progress = BasementProgress::default();
        assert_eq!(
            status_text(&progress),
            "POWER 0/3     SERVICE KEY NEEDED     EXIT LOCKED"
        );
        progress.circuits = [true, false, true];
        assert_eq!(
            status_text(&progress),
            "POWER 2/3     SERVICE KEY NEEDED     EXIT LOCKED"
        );
        progress.circuits = [true; 3];
        assert_eq!(
            status_text(&progress),
            "POWER 3/3     SERVICE KEY NEEDED     EXIT LOCKED"
        );
        progress.service_key = true;
        assert_eq!(
            status_text(&progress),
            "POWER 3/3     SERVICE KEY SECURED     EXIT READY"
        );
    }

    #[test]
    fn objective_states_explain_circuit_and_locked_room_progress() {
        let mut progress = BasementProgress::default();
        assert_eq!(objective_state(&progress, 0), ("OFFLINE", MUTED));
        assert_eq!(objective_state(&progress, 3), ("SEALED", LOCKED));
        assert_eq!(objective_state(&progress, 4), ("LOCKED", LOCKED));

        progress.circuits = [true, false, false];
        assert_eq!(objective_state(&progress, 0), ("LIVE", COMPLETE));
        progress.circuits = [true; 3];
        assert_eq!(objective_state(&progress, 3), ("UNLOCKED", ACCENT));
        progress.service_key = true;
        assert_eq!(objective_state(&progress, 3), ("SECURED", COMPLETE));
        assert_eq!(objective_state(&progress, 4), ("READY", COMPLETE));
    }

    #[test]
    fn completed_circuit_markers_use_the_shared_high_contrast_color() {
        for (index, &color) in CIRCUIT_COLORS.iter().enumerate() {
            assert_eq!(circuit_color(index, true), COMPLETE);
            assert_eq!(circuit_color(index, false), color);
        }
    }
}
