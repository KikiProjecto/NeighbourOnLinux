//! Main menu and a compact, original, neighbor-inspired gameplay HUD.
use crate::{
    LaunchOptions,
    equipment::EquipmentState,
    game::{GameCamera, GameSet, Outcome, Session},
    items::{Inventory, Pickup, PuzzleProgress},
    player::Player,
    save::{SaveRequests, SaveStatus},
    world::HousePlan,
};
use bevy::{
    ecs::system::SystemParam,
    input::mouse::{MouseScrollUnit, MouseWheel},
    input_focus::InputFocusSystems,
    picking::{Pickable, PickingSystems, hover::Hovered},
    prelude::*,
    ui::{InteractionDisabled, Pressed, UiSystems},
    ui_widgets::{Activate, ActivateOnPress, Button},
    window::PrimaryWindow,
};

/// The active presentation and input screen for the application.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppScreen {
    /// First-run welcome screen.
    #[default]
    Home,
    /// First-person exploration.
    Gameplay,
    /// Controls and preferences, with the caller's pause state preserved.
    Settings,
}

pub struct HudPlugin;
impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        let launch_screen = app
            .world()
            .get_resource::<LaunchOptions>()
            .map_or(AppScreen::Home, initial_screen);

        // Initialize synchronously during plugin construction: gameplay systems see
        // both the initial screen and paused state on their very first update.
        app.insert_resource(launch_screen)
            .init_resource::<HudMode>()
            .init_resource::<MenuFeedback>()
            .init_resource::<SettingsReturn>()
            .init_resource::<MenuFocus>()
            .init_resource::<MenuActivations>()
            .add_observer(queue_menu_activation)
            .add_systems(
                Startup,
                (setup_hud, apply_ui_typeface).chain().after(GameSet::Setup),
            )
            .add_systems(
                PreUpdate,
                handle_menu_input
                    .after(bevy::input::InputSystems)
                    .after(UiSystems::Focus)
                    .after(PickingSystems::Last)
                    .after(InputFocusSystems::Dispatch)
                    .before(GameSet::Controls),
            )
            .add_systems(
                Update,
                (
                    update_feedback,
                    update_hud,
                    update_responsive_layout,
                    sync_menu_focus,
                    style_menu_buttons,
                    scroll_menu,
                )
                    .chain()
                    .after(GameSet::Presentation)
                    .after(crate::scenes::SceneSet::Presentation),
            )
            .add_systems(PostUpdate, reveal_menu_focus.after(UiSystems::Layout));
        if launch_screen != AppScreen::Gameplay
            && let Some(mut session) = app.world_mut().get_resource_mut::<Session>()
        {
            session.paused = true;
        }
    }
}

fn initial_screen(options: &LaunchOptions) -> AppScreen {
    if options.menu_preview {
        AppScreen::Home
    } else if options.overview
        || options.inspect.is_some()
        || options.screenshot.is_some()
        || options.frames.is_some()
        || options.profile_encounter.is_some()
    {
        AppScreen::Gameplay
    } else {
        AppScreen::Home
    }
}

const INK: Color = Color::srgb(0.92, 0.89, 0.81);
const MUTED: Color = Color::srgb(0.66, 0.7, 0.66);
const ACCENT: Color = Color::srgb(0.93, 0.53, 0.27);
const PANEL: Color = Color::srgba(0.035, 0.047, 0.045, 0.97);
const STORAGE_SLOTS: u8 = 5;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum HudText {
    Notice,
    Prompt,
    Inventory,
    Slot(u8),
    OverlayBody,
    MenuTitle,
    MenuSubtitle,
    MenuMessage,
    Button(MenuAction),
}
#[derive(Resource, Default)]
struct HudMode {
    expanded: bool,
}
#[derive(Component)]
struct FocusReticle;
#[derive(Component)]
struct UiTypefaceText;
#[derive(Resource)]
struct UiTypeface(Handle<Font>);
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum UiSection {
    Gameplay,
    Guide,
    Menu,
    Page(MenuPage),
    Storage,
    Slots,
    Slot(u8),
}
#[derive(Component, Clone, Copy)]
enum ResponsivePanel {
    Overlay,
    Card,
    Guide,
    Storage,
    Prompt,
}
#[derive(Component)]
struct MenuCard;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MenuPage {
    Home,
    Pause,
    Result,
    Settings,
}
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum MenuAction {
    NewGame,
    Continue,
    LoadGame,
    SaveGame,
    Settings,
    Back,
    Pause,
    ReturnHome,
    TryAgain,
    MusicVolume,
    AmbienceVolume,
    EffectsVolume,
    MouseSensitivity,
    InvertY,
    ReducedMotion,
    ToggleHelp,
    Quit,
}
#[derive(Component)]
struct MenuButton {
    page: MenuPage,
    action: MenuAction,
    order: usize,
}
#[derive(Resource, Default)]
struct MenuFeedback {
    message: String,
    remaining: f32,
    last_save_message: String,
}
impl MenuFeedback {
    fn show(&mut self, message: impl Into<String>) {
        self.message = message.into();
        self.remaining = 4.5;
    }

    fn clear(&mut self, status: &SaveStatus) {
        self.message.clear();
        self.remaining = 0.;
        self.last_save_message.clone_from(&status.message);
    }
}
#[derive(Resource)]
struct SettingsReturn {
    screen: AppScreen,
    paused: bool,
}
impl Default for SettingsReturn {
    fn default() -> Self {
        Self {
            screen: AppScreen::Home,
            paused: true,
        }
    }
}
#[derive(Resource, Default)]
struct MenuFocus {
    page: Option<MenuPage>,
    entity: Option<Entity>,
    reveal: bool,
}
#[derive(Resource, Default)]
struct MenuActivations(Vec<Entity>);

fn queue_menu_activation(
    activate: On<Activate>,
    buttons: Query<(), With<MenuButton>>,
    mut activations: ResMut<MenuActivations>,
) {
    if buttons.contains(activate.entity) {
        activations.0.push(activate.entity);
    }
}

const CONTROLS: &str = "W A S D   Walk     Mouse   Look\nSHIFT   Run     CTRL / C   Crouch\nSPACE   Jump     E   Use / pick up\nG   Throw     V   Place     Q   Drop\nF   Flashlight     M   Music\nTAB   Known basement map\nESC   Pause / back     H   Field notes";
const EQUIPMENT_CONTROLS: &str =
    "U   Open / close umbrella (when owned)\nL   Switch lighter (when owned)";

fn text(value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    text_node(
        value,
        size,
        color,
        Node {
            // Auto lets text measure its content. A zero minimum becomes the
            // wrap width during Bevy's intrinsic measurement of an auto node.
            min_width: Val::Auto,
            max_width: percent(100),
            flex_basis: Val::Auto,
            flex_shrink: 0.,
            margin: UiRect::ZERO,
            ..default()
        },
    )
}

fn text_node(value: impl Into<String>, size: f32, color: Color, node: Node) -> impl Bundle {
    (
        Text::new(font_safe(&value.into())),
        TextFont::from_font_size(size),
        TextColor(color),
        UiTypefaceText,
        Pickable::IGNORE,
        node,
    )
}

/// Keep prompts from other modules consistent with the menu's punctuation.
fn font_safe(value: &str) -> String {
    value
        .replace('·', "/")
        .replace('—', "-")
        .replace('…', "...")
        .replace('’', "'")
        .replace(['“', '”'], "\"")
}

fn setup_hud(
    mut commands: Commands,
    mut fonts: ResMut<Assets<Font>>,
    cameras: Query<Entity, With<GameCamera>>,
    options: Res<LaunchOptions>,
    screen: Res<AppScreen>,
    mut session: ResMut<Session>,
    mut mode: ResMut<HudMode>,
) {
    let font = fonts.add(Font::from_bytes(
        include_bytes!("../assets/fonts/FiraSans-Medium.ttf").to_vec(),
    ));
    commands.insert_resource(UiTypeface(font));
    mode.expanded = options.controls;
    if !session.in_scene {
        session.paused = *screen != AppScreen::Gameplay;
    }
    let Ok(camera) = cameras.single() else {
        return;
    };
    commands
        .spawn((
            Name::new("Neighbor-inspired menu and gameplay HUD"),
            UiTargetCamera(camera),
            fullscreen_node(),
        ))
        .with_children(|root| {
            root.spawn((
                UiSection::Gameplay,
                Visibility::Hidden,
                Node {
                    display: Display::None,
                    ..fullscreen_node()
                },
            ))
            .with_children(|game| {
                game.spawn(Node {
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..fullscreen_node()
                })
                .with_children(|center| {
                    center.spawn((
                        FocusReticle,
                        Node {
                            width: px(4),
                            height: px(4),
                            border: UiRect::all(px(1)),
                            ..default()
                        },
                        BorderColor::all(Color::srgba(0.06, 0.065, 0.055, 0.9)),
                        BackgroundColor(INK),
                    ));
                });
                game.spawn((
                    ResponsivePanel::Prompt,
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: px(24),
                        left: px(20),
                        right: px(20),
                        align_items: AlignItems::Center,
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6),
                        ..default()
                    },
                ))
                .with_children(|center| {
                    center.spawn((text("", 16., INK), HudText::Prompt));
                    center.spawn((
                        text("", 14., Color::srgb(0.94, 0.76, 0.52)),
                        HudText::Notice,
                    ));
                });
                game.spawn((
                    UiSection::Storage,
                    ResponsivePanel::Storage,
                    Visibility::Hidden,
                    Node {
                        display: Display::None,
                        position_type: PositionType::Absolute,
                        bottom: px(16),
                        left: px(16),
                        max_width: percent(90),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(6),
                        padding: UiRect::all(px(10)),
                        ..default()
                    },
                    BackgroundColor(PANEL),
                ))
                .with_children(|items| {
                    items.spawn(text("POCKETS", 10., MUTED));
                    items
                        .spawn((
                            UiSection::Slots,
                            Visibility::Hidden,
                            Node {
                                display: Display::None,
                                flex_direction: FlexDirection::Row,
                                flex_wrap: FlexWrap::Wrap,
                                column_gap: px(5),
                                row_gap: px(5),
                                ..default()
                            },
                        ))
                        .with_children(|slots| {
                            for index in 0..STORAGE_SLOTS {
                                slots
                                    .spawn((
                                        UiSection::Slot(index),
                                        Visibility::Hidden,
                                        Node {
                                            display: Display::None,
                                            min_height: px(34),
                                            padding: UiRect::axes(px(9), px(6)),
                                            border: UiRect::all(px(1)),
                                            align_items: AlignItems::Center,
                                            flex_shrink: 0.,
                                            ..default()
                                        },
                                        BorderColor::all(Color::srgba(0.75, 0.73, 0.62, 0.25)),
                                        BackgroundColor(Color::srgba(0.15, 0.15, 0.12, 0.8)),
                                    ))
                                    .with_children(|slot| {
                                        slot.spawn((text("", 12., INK), HudText::Slot(index)));
                                    });
                            }
                        });
                    items.spawn((text("", 12., MUTED), HudText::Inventory));
                });
                game.spawn((
                    UiSection::Guide,
                    ResponsivePanel::Guide,
                    GlobalZIndex(20),
                    Visibility::Hidden,
                    ScrollPosition::default(),
                    Node {
                        display: Display::None,
                        position_type: PositionType::Absolute,
                        right: px(16),
                        top: px(16),
                        width: px(350),
                        max_width: percent(90),
                        max_height: percent(90),
                        padding: UiRect::all(px(17)),
                        row_gap: px(9),
                        flex_direction: FlexDirection::Column,
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    BackgroundColor(PANEL),
                ))
                .with_children(|guide| {
                    guide.spawn(text("FIELD NOTES", 16., ACCENT));
                    guide.spawn(text(CONTROLS, 13., INK));
                    guide.spawn(text("CURRENT LEAD", 11., ACCENT));
                    guide.spawn((text("", 14., INK), HudText::OverlayBody));
                });
            });
            root.spawn((
                UiSection::Menu,
                ResponsivePanel::Overlay,
                GlobalZIndex(30),
                Visibility::Hidden,
                Node {
                    display: Display::None,
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(px(20)),
                    ..fullscreen_node()
                },
                BackgroundColor(Color::srgba(0.022, 0.028, 0.03, 0.88)),
            ))
            .with_children(|panel| {
                panel
                    .spawn((
                        MenuCard,
                        ResponsivePanel::Card,
                        ScrollPosition::default(),
                        Node {
                            width: px(520),
                            max_width: percent(100),
                            max_height: percent(100),
                            min_width: px(0),
                            min_height: px(0),
                            padding: UiRect::all(px(28)),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Stretch,
                            justify_content: JustifyContent::Start,
                            flex_shrink: 0.,
                            margin: UiRect::ZERO,
                            row_gap: px(10),
                            border: UiRect::left(px(3)),
                            overflow: Overflow::scroll_y(),
                            ..default()
                        },
                        BorderColor::all(ACCENT),
                        BackgroundColor(Color::srgba(0.055, 0.063, 0.057, 0.98)),
                    ))
                    .with_children(|card| {
                        card.spawn(text("A QUIET STREET. ONE VERY LOUD SECRET.", 11., MUTED));
                        card.spawn((text("", 33., INK), HudText::MenuTitle));
                        card.spawn(text("THE IMPOSSIBLE HOUSE", 12., ACCENT));
                        card.spawn((text("", 14., MUTED), HudText::MenuSubtitle));
                        for (page, actions) in [
                            (
                                MenuPage::Home,
                                &[
                                    MenuAction::NewGame,
                                    MenuAction::LoadGame,
                                    MenuAction::Settings,
                                    MenuAction::Quit,
                                ][..],
                            ),
                            (
                                MenuPage::Pause,
                                &[
                                    MenuAction::Continue,
                                    MenuAction::SaveGame,
                                    MenuAction::LoadGame,
                                    MenuAction::Settings,
                                    MenuAction::ReturnHome,
                                    MenuAction::Quit,
                                ][..],
                            ),
                            (
                                MenuPage::Result,
                                &[
                                    MenuAction::TryAgain,
                                    MenuAction::ReturnHome,
                                    MenuAction::Quit,
                                ][..],
                            ),
                        ] {
                            card.spawn(menu_page(page)).with_children(|buttons| {
                                for (order, &action) in actions.iter().enumerate() {
                                    buttons.spawn(menu_button(page, action, order));
                                }
                            });
                        }
                        card.spawn(menu_page(MenuPage::Settings))
                            .with_children(|settings| {
                                settings.spawn(text("PREFERENCES", 12., ACCENT));
                                for (order, action) in [
                                    MenuAction::MusicVolume,
                                    MenuAction::AmbienceVolume,
                                    MenuAction::EffectsVolume,
                                    MenuAction::MouseSensitivity,
                                    MenuAction::InvertY,
                                    MenuAction::ReducedMotion,
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    settings.spawn(menu_button(MenuPage::Settings, action, order));
                                }
                                settings.spawn(text(
                                    "ENTER / CLICK   Cycle     LEFT / RIGHT   Adjust",
                                    11.,
                                    MUTED,
                                ));
                                settings.spawn(text("CONTROLS", 12., ACCENT));
                                settings.spawn(text(CONTROLS, 13., INK));
                                settings.spawn(text(EQUIPMENT_CONTROLS, 13., INK));
                                settings.spawn(menu_button(
                                    MenuPage::Settings,
                                    MenuAction::Back,
                                    6,
                                ));
                            });
                        card.spawn((text("", 13., ACCENT), HudText::MenuMessage));
                        card.spawn(text(
                            "UP / DOWN   Choose     ENTER   Select     ESC   Back",
                            11.,
                            MUTED,
                        ));
                    });
            });
        });
}

fn fullscreen_node() -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(0),
        top: px(0),
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

fn menu_page(page: MenuPage) -> impl Bundle {
    (
        UiSection::Page(page),
        Visibility::Hidden,
        Node {
            display: Display::None,
            width: percent(100),
            min_width: px(0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Stretch,
            flex_shrink: 0.,
            row_gap: px(7),
            margin: UiRect::top(px(6)),
            ..default()
        },
    )
}

fn menu_button(page: MenuPage, action: MenuAction, order: usize) -> impl Bundle {
    (
        Button,
        ActivateOnPress,
        InteractionDisabled,
        MenuButton {
            page,
            action,
            order,
        },
        Hovered::default(),
        Node {
            width: percent(100),
            min_width: px(0),
            height: px(40),
            min_height: px(40),
            flex_shrink: 0.,
            flex_direction: FlexDirection::Row,
            margin: UiRect::ZERO,
            padding: UiRect::axes(px(13), px(8)),
            border: UiRect::left(px(3)),
            align_items: AlignItems::Center,
            ..default()
        },
        BorderColor::all(MUTED),
        BackgroundColor(Color::srgba(0.13, 0.14, 0.12, 0.94)),
        children![(
            text_node(
                "",
                15.,
                INK,
                Node {
                    width: percent(100),
                    min_width: Val::Auto,
                    max_width: percent(100),
                    flex_basis: px(0),
                    flex_grow: 1.,
                    flex_shrink: 1.,
                    margin: UiRect::ZERO,
                    ..default()
                }
            ),
            TextLayout::no_wrap(),
            HudText::Button(action),
        )],
    )
}

fn apply_ui_typeface(
    typeface: Res<UiTypeface>,
    mut labels: Query<&mut TextFont, With<UiTypefaceText>>,
) {
    for mut label in &mut labels {
        label.font = typeface.0.clone().into();
    }
}
fn gameplay_visible(screen: AppScreen, session: &Session) -> bool {
    screen == AppScreen::Gameplay
        && !session.in_scene
        && !session.paused
        && session.outcome == Outcome::Exploring
}

fn active_menu(screen: AppScreen, session: &Session) -> Option<MenuPage> {
    if session.in_scene {
        return None;
    }
    match screen {
        AppScreen::Home => Some(MenuPage::Home),
        AppScreen::Settings => Some(MenuPage::Settings),
        AppScreen::Gameplay if session.outcome != Outcome::Exploring => Some(MenuPage::Result),
        AppScreen::Gameplay if session.paused => Some(MenuPage::Pause),
        AppScreen::Gameplay => None,
    }
}

fn action_enabled(
    action: MenuAction,
    screen: AppScreen,
    session: &Session,
    save: &SaveStatus,
) -> bool {
    if session.in_scene {
        return false;
    }
    let page = active_menu(screen, session);
    match action {
        MenuAction::NewGame => page == Some(MenuPage::Home),
        MenuAction::Continue | MenuAction::SaveGame => page == Some(MenuPage::Pause),
        MenuAction::LoadGame => {
            save.available && matches!(page, Some(MenuPage::Home | MenuPage::Pause))
        }
        MenuAction::Settings => matches!(page, Some(MenuPage::Home | MenuPage::Pause)),
        MenuAction::Back
        | MenuAction::MusicVolume
        | MenuAction::AmbienceVolume
        | MenuAction::EffectsVolume
        | MenuAction::MouseSensitivity
        | MenuAction::InvertY
        | MenuAction::ReducedMotion => page == Some(MenuPage::Settings),
        MenuAction::Pause | MenuAction::ToggleHelp => gameplay_visible(screen, session),
        MenuAction::ReturnHome => matches!(page, Some(MenuPage::Pause | MenuPage::Result)),
        MenuAction::TryAgain => page == Some(MenuPage::Result),
        MenuAction::Quit => true,
    }
}

fn button_available(
    button: &MenuButton,
    node: &Node,
    visibility: &Visibility,
    screen: AppScreen,
    session: &Session,
    save: &SaveStatus,
) -> bool {
    active_menu(screen, session) == Some(button.page)
        && node.display != Display::None
        && *visibility != Visibility::Hidden
        && action_enabled(button.action, screen, session, save)
}

fn reconcile_focus(focus: &mut MenuFocus, page: Option<MenuPage>, candidates: &[(usize, Entity)]) {
    if focus.page != page
        || !candidates
            .iter()
            .any(|(_, entity)| Some(*entity) == focus.entity)
    {
        focus.page = page;
        focus.entity = candidates.first().map(|(_, entity)| *entity);
        focus.reveal = focus.entity.is_some();
    }
}

#[derive(SystemParam)]
struct MenuState<'w> {
    screen: ResMut<'w, AppScreen>,
    session: ResMut<'w, Session>,
    new_game: ResMut<'w, crate::game::NewGameRequested>,
    retry: ResMut<'w, crate::game::RetryRequested>,
    save_status: Res<'w, SaveStatus>,
    save_requests: ResMut<'w, SaveRequests>,
    settings_return: ResMut<'w, SettingsReturn>,
    options: ResMut<'w, LaunchOptions>,
    mode: ResMut<'w, HudMode>,
    feedback: ResMut<'w, MenuFeedback>,
    focus: ResMut<'w, MenuFocus>,
    exit: MessageWriter<'w, AppExit>,
}

impl MenuState<'_> {
    fn clear_transients(&mut self) {
        self.mode.expanded = false;
        *self.focus = MenuFocus::default();
        self.feedback.clear(&self.save_status);
        self.session.prompt.clear();
        self.session.notice.clear();
        self.session.notice_for = 0.;
    }

    // Pointer, keyboard, and shortcut actions all pass through this validation.
    fn apply(&mut self, action: MenuAction, direction: f32) {
        if !action_enabled(action, *self.screen, &self.session, &self.save_status) {
            return;
        }
        match action {
            MenuAction::NewGame => {
                self.clear_transients();
                self.new_game.0 = true;
                *self.screen = AppScreen::Gameplay;
                // FixedUpdate must not advance the old run before restart resets it.
                self.session.paused = true;
            }
            MenuAction::TryAgain => {
                self.clear_transients();
                self.retry.0 = true;
                *self.screen = AppScreen::Gameplay;
                self.session.paused = false;
            }
            MenuAction::Continue => {
                self.session.paused = false;
                self.feedback.clear(&self.save_status);
                *self.focus = MenuFocus::default();
            }
            MenuAction::LoadGame => {
                self.clear_transients();
                self.save_requests.load = true;
                self.feedback.show("LOADING SAVED GAME...");
                // The save processor enters Gameplay only after a successful load.
            }
            MenuAction::SaveGame => {
                self.save_requests.save = true;
                self.feedback.show("SAVE REQUESTED");
            }
            MenuAction::Settings => {
                self.settings_return.screen = *self.screen;
                self.settings_return.paused = self.session.paused;
                *self.screen = AppScreen::Settings;
                self.session.paused = true;
                self.feedback.clear(&self.save_status);
                *self.focus = MenuFocus::default();
            }
            MenuAction::Back => {
                *self.screen = self.settings_return.screen;
                self.session.paused = self.settings_return.paused;
                self.feedback.clear(&self.save_status);
                *self.focus = MenuFocus::default();
            }
            MenuAction::Pause => {
                self.session.paused = true;
                self.mode.expanded = false;
                self.feedback.clear(&self.save_status);
            }
            MenuAction::ReturnHome => {
                let save = self.session.outcome == Outcome::Exploring;
                if save {
                    self.save_requests.save = true;
                }
                self.clear_transients();
                *self.screen = AppScreen::Home;
                self.session.paused = true;
                if save {
                    self.feedback.show("SAVE REQUESTED");
                }
            }
            MenuAction::MusicVolume => {
                self.options.music_volume =
                    cycle_setting(self.options.music_volume, 0., 1., 0.25, direction);
            }
            MenuAction::AmbienceVolume => {
                self.options.ambience_volume =
                    cycle_setting(self.options.ambience_volume, 0., 1., 0.25, direction);
            }
            MenuAction::EffectsVolume => {
                self.options.effects_volume =
                    cycle_setting(self.options.effects_volume, 0., 1., 0.25, direction);
            }
            MenuAction::MouseSensitivity => {
                self.options.mouse_sensitivity =
                    cycle_setting(self.options.mouse_sensitivity, 0.3, 2., 0.1, direction);
            }
            MenuAction::InvertY => self.options.invert_y = !self.options.invert_y,
            MenuAction::ReducedMotion => self.options.reduced_motion = !self.options.reduced_motion,
            MenuAction::ToggleHelp => self.mode.expanded = !self.mode.expanded,
            MenuAction::Quit => {
                self.exit.write(AppExit::Success);
            }
        }
    }
}

fn cycle_setting(current: f32, min: f32, max: f32, step: f32, direction: f32) -> f32 {
    let current = if current.is_finite() {
        current.clamp(min, max)
    } else {
        min
    };
    let next = (current / step).round() * step + step * direction;
    if next > max + 0.001 {
        min
    } else if next < min - 0.001 {
        max
    } else {
        ((next * 100.).round() / 100.).clamp(min, max)
    }
}

fn handle_menu_input(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    buttons: Query<(Entity, &MenuButton, Ref<Hovered>, &Node, &Visibility)>,
    mut activations: ResMut<MenuActivations>,
    mut state: MenuState,
) {
    // Drain even while menus are blocked so a scene cannot defer a stale click.
    let activated = std::mem::take(&mut activations.0);
    if !state.options.interactive() {
        // Authored captures and replays must not react to desktop keys/clicks
        // delivered when their window first receives focus.
        return;
    }
    if state.session.in_scene || state.new_game.0 || state.retry.0 {
        *state.focus = MenuFocus::default();
        return; // Scene skipping keeps its own keys, including Escape and Enter.
    }
    let page = active_menu(*state.screen, &state.session);
    let mut candidates: Vec<_> = buttons
        .iter()
        .filter(|(_, button, _, node, visibility)| {
            button_available(
                button,
                node,
                visibility,
                *state.screen,
                &state.session,
                &state.save_status,
            )
        })
        .map(|(entity, button, _, _, _)| (button.order, entity))
        .collect();
    candidates.sort_by_key(|(order, _)| *order);
    reconcile_focus(&mut state.focus, page, &candidates);
    for (_, entity) in &candidates {
        let Ok((_, _, hovered, _, _)) = buttons.get(*entity) else {
            continue;
        };
        if hovered.is_changed() && hovered.get() {
            state.focus.entity = Some(*entity);
            state.focus.reveal = false;
        }
    }
    // Activate is an event, so a press and release between frames still yields
    // exactly one action even after the widget has removed its Pressed marker.
    let clicked = activated.into_iter().find_map(|entity| {
        if !candidates.iter().any(|(_, candidate)| *candidate == entity) {
            return None;
        }
        let (_, button, _, _, _) = buttons.get(entity).ok()?;
        state.focus.entity = Some(entity);
        state.focus.reveal = false;
        Some(button.action)
    });
    // Consume these before GameSet::Controls/restart so one key produces one
    // action, including while title/settings screens cover a completed run.
    let escape = keys.clear_just_pressed(KeyCode::Escape);
    let retry = keys.clear_just_pressed(KeyCode::KeyR);
    let help = keys.clear_just_pressed(KeyCode::KeyH);
    if keys.clear_just_pressed(KeyCode::F10) {
        state.apply(MenuAction::Quit, 1.);
        return;
    }
    if escape {
        let action = match page {
            Some(MenuPage::Settings) => Some(MenuAction::Back),
            Some(MenuPage::Pause) => Some(MenuAction::Continue),
            Some(MenuPage::Result) => Some(MenuAction::ReturnHome),
            None if gameplay_visible(*state.screen, &state.session) => {
                if state.mode.expanded {
                    state.mode.expanded = false;
                    None
                } else {
                    Some(MenuAction::Pause)
                }
            }
            _ => None,
        };
        if let Some(action) = action {
            state.apply(action, 1.);
        }
        return;
    }
    if retry && page == Some(MenuPage::Result) {
        state.apply(MenuAction::TryAgain, 1.);
        return;
    }
    if help && gameplay_visible(*state.screen, &state.session) {
        state.apply(MenuAction::ToggleHelp, 1.);
        return;
    }
    let mut direction = 1.;
    let mut keyboard_action = None;
    if page.is_some() {
        let up = keys.clear_just_pressed(KeyCode::ArrowUp);
        let down = keys.clear_just_pressed(KeyCode::ArrowDown);
        if up != down && !candidates.is_empty() {
            let current = candidates
                .iter()
                .position(|(_, entity)| Some(*entity) == state.focus.entity)
                .unwrap_or(0);
            let next = if down {
                (current + 1) % candidates.len()
            } else {
                (current + candidates.len() - 1) % candidates.len()
            };
            state.focus.entity = Some(candidates[next].1);
            state.focus.reveal = true;
        }
        let enter =
            keys.clear_just_pressed(KeyCode::Enter) | keys.clear_just_pressed(KeyCode::NumpadEnter);
        let left = keys.clear_just_pressed(KeyCode::ArrowLeft);
        let right = keys.clear_just_pressed(KeyCode::ArrowRight);
        if let Some(entity) = state.focus.entity
            && let Ok((_, button, _, _, _)) = buttons.get(entity)
            && (enter || (left != right && is_preference(button.action)))
        {
            keyboard_action = Some(button.action);
            direction = if left && !enter { -1. } else { 1. };
        }
    }
    if let Some(action) = keyboard_action.or(clicked) {
        state.apply(action, direction);
    }
}

fn is_preference(action: MenuAction) -> bool {
    matches!(
        action,
        MenuAction::MusicVolume
            | MenuAction::AmbienceVolume
            | MenuAction::EffectsVolume
            | MenuAction::MouseSensitivity
            | MenuAction::InvertY
            | MenuAction::ReducedMotion
    )
}

fn update_feedback(time: Res<Time>, status: Res<SaveStatus>, mut feedback: ResMut<MenuFeedback>) {
    feedback.remaining = (feedback.remaining - time.delta_secs()).max(0.);
    if feedback.remaining == 0. {
        feedback.message.clear();
    }
    if feedback.last_save_message != status.message {
        feedback.last_save_message.clone_from(&status.message);
        if !status.message.is_empty() {
            feedback.show(status.message.clone());
        }
    }
}

fn sync_menu_focus(
    screen: Res<AppScreen>,
    session: Res<Session>,
    save: Res<SaveStatus>,
    new_game: Res<crate::game::NewGameRequested>,
    retry: Res<crate::game::RetryRequested>,
    buttons: Query<(Entity, &MenuButton, &Node, &Visibility)>,
    mut focus: ResMut<MenuFocus>,
) {
    if new_game.0 || retry.0 {
        *focus = MenuFocus::default();
        return;
    }
    let mut candidates: Vec<_> = buttons
        .iter()
        .filter(|(_, button, node, visibility)| {
            button_available(button, node, visibility, *screen, &session, &save)
        })
        .map(|(entity, button, _, _)| (button.order, entity))
        .collect();
    candidates.sort_by_key(|(order, _)| *order);
    reconcile_focus(&mut focus, active_menu(*screen, &session), &candidates);
}
#[derive(SystemParam)]
struct HudState<'w> {
    options: Res<'w, LaunchOptions>,
    session: Res<'w, Session>,
    screen: Res<'w, AppScreen>,
    mode: Res<'w, HudMode>,
    feedback: Res<'w, MenuFeedback>,
    save: Res<'w, SaveStatus>,
    new_game: Res<'w, crate::game::NewGameRequested>,
    retry: Res<'w, crate::game::RetryRequested>,
    progress: Res<'w, PuzzleProgress>,
    inventory: Res<'w, Inventory>,
    equipment: Option<Res<'w, EquipmentState>>,
    basement: Res<'w, crate::basement::BasementProgress>,
}

fn storage_keys(inventory: &Inventory, basement: &crate::basement::BasementProgress) -> String {
    let mut keys = Vec::new();
    if inventory.blue_key {
        keys.push("BLUE KEY");
    }
    if inventory.green_key {
        keys.push("GREEN KEY");
    }
    if inventory.red_key {
        keys.push("RED KEY");
    }
    if basement.service_key {
        keys.push("SERVICE KEY");
    }
    keys.join(" / ")
}

fn slot_label(inventory: &Inventory, slot: u8, carried_label: &'static str) -> &'static str {
    match slot {
        0 if inventory.crowbar => "CROWBAR",
        1 if inventory.keycard => "KEYCARD",
        2 if inventory.umbrella => "UMBRELLA",
        3 if inventory.lighter => "LIGHTER",
        4 if inventory.carrying.is_some() => carried_label,
        _ => "",
    }
}

fn has_storage(inventory: &Inventory, basement: &crate::basement::BasementProgress) -> bool {
    inventory.crowbar
        || inventory.keycard
        || inventory.umbrella
        || inventory.lighter
        || inventory.carrying.is_some()
        || inventory.blue_key
        || inventory.green_key
        || inventory.red_key
        || basement.service_key
}

fn button_label(action: MenuAction, options: &LaunchOptions, save: &SaveStatus) -> String {
    match action {
        MenuAction::NewGame => "NEW GAME".into(),
        MenuAction::Continue => "CONTINUE".into(),
        MenuAction::LoadGame if save.available => "LOAD GAME".into(),
        MenuAction::LoadGame => "LOAD GAME / NO SAVE FOUND".into(),
        MenuAction::SaveGame => "SAVE GAME".into(),
        MenuAction::Settings => "SETTINGS / CONTROLS".into(),
        MenuAction::Back => "BACK".into(),
        MenuAction::Pause => "PAUSE".into(),
        MenuAction::ReturnHome => "MAIN MENU".into(),
        MenuAction::TryAgain => "TRY AGAIN".into(),
        MenuAction::MusicVolume => format!("MUSIC / {:.0}%", options.music_volume * 100.),
        MenuAction::AmbienceVolume => format!("AMBIENCE / {:.0}%", options.ambience_volume * 100.),
        MenuAction::EffectsVolume => format!("EFFECTS / {:.0}%", options.effects_volume * 100.),
        MenuAction::MouseSensitivity => {
            format!("MOUSE SENSITIVITY / {:.1}x", options.mouse_sensitivity)
        }
        MenuAction::InvertY => {
            format!("INVERT Y / {}", if options.invert_y { "ON" } else { "OFF" })
        }
        MenuAction::ReducedMotion => format!(
            "REDUCED MOTION / {}",
            if options.reduced_motion { "ON" } else { "OFF" }
        ),
        MenuAction::ToggleHelp => "FIELD NOTES".into(),
        MenuAction::Quit => "QUIT".into(),
    }
}

type HudTextNodes<'w, 's> = Query<
    'w,
    's,
    (&'static HudText, &'static mut Text, &'static mut Node),
    (Without<UiSection>, Without<FocusReticle>),
>;
type HudSectionNodes<'w, 's> = Query<
    'w,
    's,
    (
        &'static UiSection,
        &'static mut Node,
        &'static mut Visibility,
    ),
    (Without<HudText>, Without<FocusReticle>),
>;
type ReticleNodes<'w, 's> = Query<
    'w,
    's,
    (&'static mut Node, &'static mut BackgroundColor),
    (With<FocusReticle>, Without<HudText>, Without<UiSection>),
>;

fn update_hud(
    state: HudState,
    mut texts: HudTextNodes,
    mut sections: HudSectionNodes,
    mut reticles: ReticleNodes,
    plan: Option<Res<HousePlan>>,
    players: Query<&Player>,
    pickups: Query<&Pickup>,
) {
    let HudState {
        options,
        session,
        screen,
        mode,
        feedback,
        save,
        new_game,
        retry,
        progress,
        inventory,
        equipment,
        basement,
    } = state;
    let resetting = new_game.0 || retry.0;
    let playing = !resetting && gameplay_visible(*screen, &session);
    let page = if resetting {
        None
    } else {
        active_menu(*screen, &session)
    };
    let carried_label = inventory
        .carrying
        .and_then(|entity| pickups.get(entity).ok())
        .map_or("Item", |pickup| pickup.kind.label());
    for (tag, mut label, mut node) in &mut texts {
        let value = match *tag {
            HudText::Notice if playing && feedback.remaining > 0. => feedback.message.clone(),
            HudText::Notice if playing && session.notice_for > 0. => session.notice.clone(),
            HudText::Notice => String::new(),
            HudText::Prompt if playing => {
                if inventory.carrying.is_some() {
                    let mut prompt = format!("CARRYING {}", carried_label.to_uppercase());
                    if !session.prompt.is_empty() {
                        prompt.push('\n');
                        prompt.push_str(&session.prompt);
                    }
                    // The game supplies [V] only for a valid placement surface.
                    // An isolated UI can still offer the unconditional actions.
                    if !["[G]", "[Q]", "[V]"]
                        .into_iter()
                        .any(|hint| session.prompt.contains(hint))
                    {
                        prompt.push_str("\n[G] THROW / [Q] DROP");
                    }
                    prompt
                } else {
                    session.prompt.clone()
                }
            }
            HudText::Prompt => String::new(),
            HudText::Inventory => storage_keys(&inventory, &basement),
            HudText::Slot(slot) => slot_label(&inventory, slot, carried_label).to_uppercase(),
            HudText::OverlayBody if playing && mode.expanded => {
                let objective = if progress.basement_open {
                    basement.objective()
                } else {
                    format!("HOUSE / {}", progress.objective(&inventory))
                };
                let mut notes = if let Some(plan) = plan.as_deref()
                    && let Ok(player) = players.single()
                {
                    format!("LOCATION / {}\n{objective}", plan.room_at(player.pos))
                } else {
                    objective
                };
                if inventory.umbrella {
                    notes.push('\n');
                    notes.push_str(
                        match equipment.as_deref().map(|state| state.umbrella_open) {
                            Some(true) => "UMBRELLA / OPEN   [U] CLOSE",
                            Some(false) => "UMBRELLA / CLOSED   [U] OPEN",
                            None => "[U] OPEN / CLOSE UMBRELLA",
                        },
                    );
                }
                if inventory.lighter {
                    notes.push('\n');
                    notes.push_str(match equipment.as_deref().map(|state| state.lighter_on) {
                        Some(true) => "LIGHTER / LIT   [L] SWITCH OFF",
                        Some(false) => "LIGHTER / OFF   [L] LIGHT",
                        None => "[L] SWITCH LIGHTER",
                    });
                }
                notes
            }
            HudText::OverlayBody => String::new(),
            HudText::MenuTitle => match page {
                Some(MenuPage::Settings) => "SETTINGS",
                Some(MenuPage::Pause) => "PAUSED",
                Some(MenuPage::Result) if session.outcome == Outcome::Caught => "HE FOUND YOU.",
                Some(MenuPage::Result) => "YOU MADE IT OUT.",
                _ => "HELLO, NEIGHBOR.",
            }
            .into(),
            HudText::MenuSubtitle => match page {
                Some(MenuPage::Home) => "The house across the street is never quite asleep.",
                Some(MenuPage::Settings) => "Make yourself comfortable before you step outside.",
                Some(MenuPage::Pause) => "Take a breath. He is still somewhere in there.",
                Some(MenuPage::Result) if session.outcome == Outcome::Caught => {
                    "He remembers where you were caught. Try a different route."
                }
                Some(MenuPage::Result) => {
                    "The circuits are restored. You escaped with the service key."
                }
                _ => "",
            }
            .into(),
            HudText::MenuMessage if feedback.remaining > 0. => feedback.message.clone(),
            HudText::MenuMessage if page == Some(MenuPage::Result) => "R / TRY AGAIN".into(),
            HudText::MenuMessage => String::new(),
            HudText::Button(action) => button_label(action, &options, &save),
        };
        let value = font_safe(&value);
        let display = if value.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
        if label.0 != value {
            label.0 = value;
        }
    }
    for (section, mut node, mut visibility) in &mut sections {
        let show = match *section {
            UiSection::Gameplay => playing,
            UiSection::Guide => playing && mode.expanded,
            UiSection::Menu => page.is_some(),
            UiSection::Page(group) => page == Some(group),
            UiSection::Storage => playing && has_storage(&inventory, &basement),
            UiSection::Slots => {
                playing
                    && (0..STORAGE_SLOTS)
                        .any(|slot| !slot_label(&inventory, slot, carried_label).is_empty())
            }
            UiSection::Slot(slot) => {
                playing && !slot_label(&inventory, slot, carried_label).is_empty()
            }
        };
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        visibility.set_if_neq(if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (mut node, mut color) in &mut reticles {
        let focused = !session.prompt.is_empty();
        let size = px(if focused { 7. } else { 4. });
        if node.width != size {
            node.width = size;
        }
        if node.height != size {
            node.height = size;
        }
        color.set_if_neq(BackgroundColor(if focused { ACCENT } else { INK }));
    }
}

type MenuButtonAppearance<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static MenuButton,
        &'static Hovered,
        Has<Pressed>,
        Has<InteractionDisabled>,
        &'static mut BackgroundColor,
        &'static mut BorderColor,
    ),
>;

fn style_menu_buttons(
    screen: Res<AppScreen>,
    session: Res<Session>,
    save: Res<SaveStatus>,
    focus: Res<MenuFocus>,
    mut commands: Commands,
    mut buttons: MenuButtonAppearance,
    mut labels: Query<(&HudText, &ChildOf, &mut TextColor)>,
) {
    for (entity, button, hovered, pressed, disabled, mut background, mut border) in &mut buttons {
        let enabled = focus.page == Some(button.page)
            && action_enabled(button.action, *screen, &session, &save);
        if enabled == disabled {
            if enabled {
                commands.entity(entity).remove::<InteractionDisabled>();
            } else {
                commands.entity(entity).insert(InteractionDisabled);
            }
        }
        if !enabled && pressed {
            commands.entity(entity).remove::<Pressed>();
        }
        let focused = enabled && focus.entity == Some(entity);
        let fill = if !enabled {
            Color::srgba(0.09, 0.10, 0.09, 0.8)
        } else if pressed {
            Color::srgba(0.45, 0.27, 0.17, 0.98)
        } else if focused || hovered.get() {
            Color::srgba(0.31, 0.21, 0.15, 0.98)
        } else {
            Color::srgba(0.13, 0.14, 0.12, 0.94)
        };
        background.set_if_neq(BackgroundColor(fill));
        border.set_if_neq(BorderColor::all(if focused {
            ACCENT
        } else if enabled {
            Color::srgba(0.93, 0.53, 0.27, 0.32)
        } else {
            Color::srgba(0.40, 0.43, 0.40, 0.25)
        }));
    }
    for (tag, parent, mut color) in &mut labels {
        if let HudText::Button(action) = *tag {
            let enabled = action_enabled(action, *screen, &session, &save);
            color.set_if_neq(TextColor(if !enabled {
                MUTED
            } else if focus.entity == Some(parent.parent()) {
                ACCENT
            } else {
                INK
            }));
        }
    }
}

fn update_responsive_layout(
    windows: Query<&Window, With<PrimaryWindow>>,
    scale: Option<Res<UiScale>>,
    inventory: Res<Inventory>,
    basement: Res<crate::basement::BasementProgress>,
    mut panels: Query<(&ResponsivePanel, &mut Node)>,
) {
    let scale = scale.as_ref().map_or(1., |scale| scale.0).max(0.1);
    let size = windows.single().map_or(Vec2::new(1280., 720.), |window| {
        Vec2::new(window.width(), window.height())
    }) / scale;
    let compact = size.x < 600. || size.y < 600.;
    let inset = if compact { 12. } else { 20. };
    for (panel, mut node) in &mut panels {
        match panel {
            ResponsivePanel::Overlay => node.padding = UiRect::all(px(inset)),
            ResponsivePanel::Card => {
                node.padding = UiRect::all(px(if compact { 16. } else { 28. }));
                node.row_gap = px(if compact { 7. } else { 10. });
            }
            ResponsivePanel::Guide => {
                node.top = px(inset);
                node.right = px(inset);
                node.padding = UiRect::all(px(if compact { 12. } else { 17. }));
            }
            ResponsivePanel::Storage => {
                node.bottom = px(inset);
                node.left = px(inset);
            }
            ResponsivePanel::Prompt => {
                node.left = px(inset);
                node.right = px(inset);
                node.bottom = px(if has_storage(&inventory, &basement) {
                    if size.x < 600. { 156. } else { 118. }
                } else {
                    inset
                });
            }
        }
    }
}

fn scroll_menu(
    mut wheel: MessageReader<MouseWheel>,
    screen: Res<AppScreen>,
    session: Res<Session>,
    mode: Res<HudMode>,
    mut scrolls: Query<(
        &mut ScrollPosition,
        &ComputedNode,
        Option<&MenuCard>,
        Option<&UiSection>,
    )>,
) {
    let delta: f32 = wheel
        .read()
        .map(|event| {
            -event.y
                * if event.unit == MouseScrollUnit::Line {
                    32.
                } else {
                    1.
                }
        })
        .sum();
    if delta == 0. || session.in_scene {
        return;
    }
    let menu = active_menu(*screen, &session).is_some();
    let guide = gameplay_visible(*screen, &session) && mode.expanded;
    for (mut scroll, computed, card, section) in &mut scrolls {
        if (card.is_some() && menu) || (matches!(section, Some(UiSection::Guide)) && guide) {
            let max = ((computed.content_size().y - computed.size().y)
                * computed.inverse_scale_factor())
            .max(0.);
            scroll.0.y = (scroll.0.y + delta).clamp(0., max);
        }
    }
}

fn reveal_menu_focus(
    mut focus: ResMut<MenuFocus>,
    buttons: Query<(&MenuButton, &ComputedNode, &UiGlobalTransform)>,
    mut cards: Query<(&ComputedNode, &UiGlobalTransform, &mut ScrollPosition), With<MenuCard>>,
) {
    if !focus.reveal {
        return;
    }
    let Some(entity) = focus.entity else {
        return;
    };
    let Ok((action, button, button_transform)) = buttons.get(entity) else {
        return;
    };
    let Ok((card, card_transform, mut scroll)) = cards.single_mut() else {
        return;
    };
    if action.order == 0 {
        // Opening a menu shows its heading as fonts/layout settle. Subsequent
        // keyboard navigation can scroll the longer settings page as needed.
        scroll.0.y = 0.;
        focus.reveal = false;
        return;
    }
    if button.size().y <= 0. || card.size().y <= 0. {
        return;
    }
    let scale = card.inverse_scale_factor();
    let card_top = card_transform.translation.y - card.size().y * 0.5 + 8. / scale;
    let card_bottom = card_transform.translation.y + card.size().y * 0.5 - 8. / scale;
    let button_top = button_transform.translation.y - button.size().y * 0.5;
    let button_bottom = button_transform.translation.y + button.size().y * 0.5;
    let delta = if button_top < card_top {
        button_top - card_top
    } else if button_bottom > card_bottom {
        button_bottom - card_bottom
    } else {
        0.
    };
    let max = ((card.content_size().y - card.size().y) * scale).max(0.);
    scroll.0.y = (scroll.0.y + delta * scale).clamp(0., max);
    focus.reveal = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        camera::NormalizedRenderTarget,
        input::{
            ButtonState,
            keyboard::{Key, KeyboardInput},
        },
        input_focus::{InputFocus, dispatch_focused_input},
        picking::{
            backend::HitData,
            events::{Pointer, PointerPress, PointerRelease},
            pointer::{Location, PointerButton, PointerId},
        },
        ui_widgets::ButtonPlugin,
    };
    use std::time::Duration;

    fn hud_app() -> App {
        let mut app = App::new();
        app.insert_resource(LaunchOptions::default())
            .init_resource::<Session>()
            .init_resource::<crate::game::NewGameRequested>()
            .init_resource::<crate::game::RetryRequested>()
            .init_resource::<SaveStatus>()
            .init_resource::<SaveRequests>()
            .init_resource::<Inventory>()
            .init_resource::<PuzzleProgress>()
            .init_resource::<crate::basement::BasementProgress>()
            .init_resource::<Assets<Font>>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Time>()
            .add_message::<AppExit>()
            .add_message::<MouseWheel>()
            .add_plugins((ButtonPlugin, HudPlugin));
        app.world_mut().spawn(GameCamera);
        app.update();
        app
    }

    fn button(app: &mut App, page: MenuPage, action: MenuAction) -> Entity {
        let world = app.world_mut();
        world
            .query::<(Entity, &MenuButton)>()
            .iter(world)
            .find(|(_, button)| button.page == page && button.action == action)
            .unwrap()
            .0
    }

    fn click(app: &mut App, page: MenuPage, action: MenuAction) {
        let entity = button(app, page, action);
        let pointer = Pointer::new(
            PointerId::Mouse,
            Location {
                target: NormalizedRenderTarget::None {
                    width: 1280,
                    height: 720,
                },
                position: Vec2::ZERO,
            },
        );
        let hit = HitData::new(entity, 0., None, None);
        app.world_mut().trigger(PointerPress {
            entity,
            pointer: pointer.clone(),
            button: PointerButton::Primary,
            hit: hit.clone(),
            count: 1,
        });
        app.world_mut().flush();
        app.world_mut().trigger(PointerRelease {
            entity,
            pointer,
            button: PointerButton::Primary,
            hit,
        });
        app.world_mut().flush();
        // Both edges occur before the next UI update, just like a fast click.
        assert!(app.world().get::<Pressed>(entity).is_none());
        app.update();
    }

    fn tap(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }

    fn focused_action(app: &App) -> Option<MenuAction> {
        app.world()
            .resource::<MenuFocus>()
            .entity
            .and_then(|entity| app.world().get::<MenuButton>(entity))
            .map(|button| button.action)
    }

    fn section_display(app: &mut App, section: UiSection) -> Display {
        let world = app.world_mut();
        world
            .query::<(&UiSection, &Node)>()
            .iter(world)
            .find(|(tag, _)| **tag == section)
            .unwrap()
            .1
            .display
    }

    fn label(app: &mut App, tag: HudText) -> (String, Display) {
        let world = app.world_mut();
        let (_, text, node) = world
            .query::<(&HudText, &Text, &Node)>()
            .iter(world)
            .find(|(candidate, _, _)| **candidate == tag)
            .unwrap();
        (text.0.clone(), node.display)
    }

    fn enter_gameplay(app: &mut App) {
        *app.world_mut().resource_mut::<AppScreen>() = AppScreen::Gameplay;
        app.world_mut().resource_mut::<Session>().paused = false;
        app.update();
    }

    #[test]
    fn initial_screen_respects_preview_before_all_other_diagnostics() {
        assert_eq!(initial_screen(&LaunchOptions::default()), AppScreen::Home);
        for options in [
            LaunchOptions {
                overview: true,
                ..default()
            },
            LaunchOptions {
                screenshot: Some("capture.png".into()),
                ..default()
            },
            LaunchOptions {
                frames: Some(1),
                ..default()
            },
            LaunchOptions {
                profile_encounter: Some("profile.csv".into()),
                ..default()
            },
            LaunchOptions {
                inspect: Some(crate::Inspection::Neighbor),
                ..default()
            },
        ] {
            assert_eq!(initial_screen(&options), AppScreen::Gameplay);
            assert_eq!(
                initial_screen(&LaunchOptions {
                    menu_preview: true,
                    ..options
                }),
                AppScreen::Home
            );
        }
    }

    #[test]
    fn startup_runs_headlessly_with_disjoint_queries_and_one_fullscreen_root() {
        let mut app = hud_app();
        assert_eq!(*app.world().resource::<AppScreen>(), AppScreen::Home);
        assert!(app.world().resource::<Session>().paused);
        assert_eq!(
            section_display(&mut app, UiSection::Page(MenuPage::Home)),
            Display::Flex
        );
        for page in [MenuPage::Pause, MenuPage::Result, MenuPage::Settings] {
            assert_eq!(
                section_display(&mut app, UiSection::Page(page)),
                Display::None
            );
        }
        assert_eq!(
            section_display(&mut app, UiSection::Gameplay),
            Display::None
        );
        let font = app.world().resource::<UiTypeface>().0.clone();
        let world = app.world_mut();
        let root = world
            .query_filtered::<&Node, (With<UiTargetCamera>, Without<ChildOf>)>()
            .single(world)
            .unwrap();
        assert_eq!(root.position_type, PositionType::Absolute);
        assert_eq!((root.width, root.height), (percent(100), percent(100)));
        assert!(
            world
                .query_filtered::<&TextFont, With<UiTypefaceText>>()
                .iter(world)
                .all(|label| label.font == font.clone().into())
        );
    }

    #[test]
    fn keyboard_skips_unavailable_and_hidden_buttons_and_shows_focus() {
        let mut app = hud_app();
        assert_eq!(focused_action(&app), Some(MenuAction::NewGame));
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(focused_action(&app), Some(MenuAction::Settings));
        let entity = app.world().resource::<MenuFocus>().entity.unwrap();
        assert_eq!(
            *app.world().get::<BorderColor>(entity).unwrap(),
            BorderColor::all(ACCENT)
        );
        app.world_mut().get_mut::<Node>(entity).unwrap().display = Display::None;
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(focused_action(&app), Some(MenuAction::Quit));
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(focused_action(&app), Some(MenuAction::NewGame));
        tap(&mut app, KeyCode::ArrowUp);
        assert_eq!(focused_action(&app), Some(MenuAction::Quit));
    }

    #[test]
    fn pointer_cannot_activate_disabled_load_or_buttons_on_hidden_pages() {
        let mut app = hud_app();
        click(&mut app, MenuPage::Home, MenuAction::LoadGame);
        click(&mut app, MenuPage::Pause, MenuAction::SaveGame);
        click(&mut app, MenuPage::Result, MenuAction::TryAgain);
        let requests = app.world().resource::<SaveRequests>();
        assert!(!requests.load && !requests.save);
        assert!(!app.world().resource::<crate::game::RetryRequested>().0);
        assert_eq!(*app.world().resource::<AppScreen>(), AppScreen::Home);
    }

    #[test]
    fn load_only_queues_when_available_and_waits_for_the_save_processor() {
        let mut app = hud_app();
        app.world_mut().resource_mut::<SaveStatus>().available = true;
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(focused_action(&app), Some(MenuAction::LoadGame));
        tap(&mut app, KeyCode::Enter);
        assert!(app.world().resource::<SaveRequests>().load);
        assert_eq!(*app.world().resource::<AppScreen>(), AppScreen::Home);
        assert!(app.world().resource::<Session>().paused);
        assert!(!app.world().resource::<crate::game::NewGameRequested>().0);
    }

    #[test]
    fn pause_can_save_and_return_home_saves_only_an_exploring_run() {
        let mut app = hud_app();
        enter_gameplay(&mut app);
        tap(&mut app, KeyCode::Escape);
        assert!(app.world().resource::<Session>().paused);
        assert_eq!(
            section_display(&mut app, UiSection::Gameplay),
            Display::None
        );
        click(&mut app, MenuPage::Pause, MenuAction::SaveGame);
        assert!(app.world().resource::<SaveRequests>().save);
        app.world_mut().resource_mut::<SaveRequests>().save = false;
        click(&mut app, MenuPage::Pause, MenuAction::ReturnHome);
        assert!(app.world().resource::<SaveRequests>().save);
        assert_eq!(*app.world().resource::<AppScreen>(), AppScreen::Home);
        for outcome in [Outcome::Caught, Outcome::Escaped] {
            *app.world_mut().resource_mut::<AppScreen>() = AppScreen::Gameplay;
            app.world_mut().resource_mut::<Session>().outcome = outcome;
            app.world_mut().resource_mut::<SaveRequests>().save = false;
            app.update();
            click(&mut app, MenuPage::Result, MenuAction::ReturnHome);
            assert!(!app.world().resource::<SaveRequests>().save);
        }
    }

    #[test]
    fn keyboard_and_pointer_settings_back_restore_home_or_paused_gameplay() {
        let mut app = hud_app();
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        assert_eq!(*app.world().resource::<AppScreen>(), AppScreen::Settings);
        tap(&mut app, KeyCode::Escape);
        assert_eq!(*app.world().resource::<AppScreen>(), AppScreen::Home);
        assert!(app.world().resource::<Session>().paused);
        enter_gameplay(&mut app);
        tap(&mut app, KeyCode::Escape);
        click(&mut app, MenuPage::Pause, MenuAction::Settings);
        click(&mut app, MenuPage::Settings, MenuAction::Back);
        assert_eq!(*app.world().resource::<AppScreen>(), AppScreen::Gameplay);
        assert!(app.world().resource::<Session>().paused);
        tap(&mut app, KeyCode::Escape);
        assert!(!app.world().resource::<Session>().paused);
    }

    #[test]
    fn settings_change_live_values_and_sensitivity_wraps_within_its_range() {
        let mut app = hud_app();
        click(&mut app, MenuPage::Home, MenuAction::Settings);
        let music = app.world().resource::<LaunchOptions>().music_volume;
        tap(&mut app, KeyCode::Enter);
        assert_ne!(app.world().resource::<LaunchOptions>().music_volume, music);
        click(&mut app, MenuPage::Settings, MenuAction::AmbienceVolume);
        click(&mut app, MenuPage::Settings, MenuAction::EffectsVolume);
        assert_eq!(app.world().resource::<LaunchOptions>().ambience_volume, 0.);
        assert_eq!(app.world().resource::<LaunchOptions>().effects_volume, 0.);
        app.world_mut()
            .resource_mut::<LaunchOptions>()
            .mouse_sensitivity = 2.;
        click(&mut app, MenuPage::Settings, MenuAction::MouseSensitivity);
        assert_eq!(
            app.world().resource::<LaunchOptions>().mouse_sensitivity,
            0.3
        );
        tap(&mut app, KeyCode::ArrowLeft);
        assert_eq!(
            app.world().resource::<LaunchOptions>().mouse_sensitivity,
            2.
        );
        click(&mut app, MenuPage::Settings, MenuAction::InvertY);
        tap(&mut app, KeyCode::ArrowDown);
        tap(&mut app, KeyCode::Enter);
        let options = app.world().resource::<LaunchOptions>();
        assert!(options.invert_y && options.reduced_motion);
        assert!(
            label(&mut app, HudText::Button(MenuAction::ReducedMotion))
                .0
                .ends_with("ON")
        );
    }

    #[test]
    fn pointer_focus_then_enter_activates_each_preference_once() {
        let mut app = hud_app();
        app.init_resource::<InputFocus>()
            .add_message::<KeyboardInput>()
            .add_systems(
                PreUpdate,
                dispatch_focused_input::<KeyboardInput>.in_set(InputFocusSystems::Dispatch),
            );
        let window = app
            .world_mut()
            .spawn((Window::default(), PrimaryWindow))
            .id();
        click(&mut app, MenuPage::Home, MenuAction::Settings);

        for action in [MenuAction::MusicVolume, MenuAction::InvertY] {
            click(&mut app, MenuPage::Settings, action);
            let entity = button(&mut app, MenuPage::Settings, action);
            app.insert_resource(InputFocus::from_entity(entity));
            app.world_mut()
                .resource_mut::<Messages<KeyboardInput>>()
                .write(KeyboardInput {
                    key_code: KeyCode::Enter,
                    logical_key: Key::Enter,
                    state: ButtonState::Pressed,
                    text: None,
                    repeat: false,
                    window,
                });
            tap(&mut app, KeyCode::Enter);
            app.update(); // A deferred activation must not run again next frame.
            let options = app.world().resource::<LaunchOptions>();
            if action == MenuAction::MusicVolume {
                // Default 70% -> pointer 100% -> Enter 0%, with no second step.
                assert_eq!(options.music_volume, 0.);
            } else {
                assert!(!options.invert_y);
            }
            assert!(app.world().resource::<MenuActivations>().0.is_empty());
        }
    }

    #[test]
    fn a_stationary_pointer_does_not_steal_keyboard_focus() {
        let mut app = hud_app();
        click(&mut app, MenuPage::Home, MenuAction::Settings);
        let music = button(&mut app, MenuPage::Settings, MenuAction::MusicVolume);
        app.world_mut().entity_mut(music).insert(Hovered(true));
        app.update();
        assert_eq!(focused_action(&app), Some(MenuAction::MusicVolume));
        tap(&mut app, KeyCode::ArrowDown);
        assert_eq!(focused_action(&app), Some(MenuAction::AmbienceVolume));
        app.update();
        assert_eq!(focused_action(&app), Some(MenuAction::AmbienceVolume));
    }

    #[test]
    fn fresh_start_and_retry_use_distinct_requests_and_clear_stale_ui() {
        for retry in [false, true] {
            let mut app = hud_app();
            if retry {
                enter_gameplay(&mut app);
                app.world_mut().resource_mut::<Session>().outcome = Outcome::Caught;
                app.update();
            }
            app.world_mut().resource_mut::<HudMode>().expanded = true;
            app.world_mut()
                .resource_mut::<MenuFeedback>()
                .show("old feedback");
            {
                let mut session = app.world_mut().resource_mut::<Session>();
                session.prompt = "old prompt".into();
                session.notice = "old notice".into();
                session.notice_for = 99.;
                session.last_capture = Some(Vec3::ONE);
            }
            if retry {
                tap(&mut app, KeyCode::KeyR);
            } else {
                click(&mut app, MenuPage::Home, MenuAction::NewGame);
            }
            assert_eq!(
                app.world().resource::<crate::game::RetryRequested>().0,
                retry
            );
            assert_eq!(
                app.world().resource::<crate::game::NewGameRequested>().0,
                !retry
            );
            assert_eq!(*app.world().resource::<AppScreen>(), AppScreen::Gameplay);
            assert_eq!(app.world().resource::<Session>().paused, !retry);
            assert!(app.world().resource::<Session>().prompt.is_empty());
            assert!(app.world().resource::<Session>().notice.is_empty());
            assert!(!app.world().resource::<HudMode>().expanded);
            assert!(app.world().resource::<MenuFeedback>().message.is_empty());
            assert_eq!(focused_action(&app), None);
            // Resetting authoritative capture memory belongs to game::restart.
            assert_eq!(
                app.world().resource::<Session>().last_capture,
                Some(Vec3::ONE)
            );
        }
    }

    #[test]
    fn scenes_hide_hud_and_every_menu_and_leave_skip_keys_to_the_director() {
        let mut app = hud_app();
        enter_gameplay(&mut app);
        app.world_mut().resource_mut::<Session>().in_scene = true;
        app.world_mut().resource_mut::<Session>().paused = true;
        app.world_mut().resource_mut::<SaveStatus>().available = true;
        for key in [
            KeyCode::Escape,
            KeyCode::Enter,
            KeyCode::KeyH,
            KeyCode::KeyR,
            KeyCode::F10,
        ] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
        }
        click(&mut app, MenuPage::Pause, MenuAction::SaveGame);
        assert!(app.world().resource::<Session>().paused);
        assert!(!app.world().resource::<SaveRequests>().save);
        assert!(!app.world().resource::<SaveRequests>().load);
        assert!(!app.world().resource::<crate::game::RetryRequested>().0);
        assert!(app.world().resource::<Messages<AppExit>>().is_empty());
        assert!(
            app.world()
                .resource::<ButtonInput<KeyCode>>()
                .just_pressed(KeyCode::Escape)
        );
        assert_eq!(focused_action(&app), None);
        for section in [
            UiSection::Gameplay,
            UiSection::Guide,
            UiSection::Menu,
            UiSection::Page(MenuPage::Pause),
            UiSection::Page(MenuPage::Result),
        ] {
            assert_eq!(section_display(&mut app, section), Display::None);
        }
    }

    #[test]
    fn a_scene_start_in_presentation_hides_ui_in_the_same_update() {
        let mut app = hud_app();
        enter_gameplay(&mut app);
        app.add_systems(
            Update,
            (|mut session: ResMut<Session>| {
                session.in_scene = true;
            })
            .in_set(crate::scenes::SceneSet::Presentation),
        );
        app.update();
        assert_eq!(
            section_display(&mut app, UiSection::Gameplay),
            Display::None
        );
        assert_eq!(section_display(&mut app, UiSection::Menu), Display::None);
    }

    #[test]
    fn storage_only_shows_owned_items_and_contextual_text_disappears() {
        let mut app = hud_app();
        enter_gameplay(&mut app);
        assert_eq!(section_display(&mut app, UiSection::Storage), Display::None);
        app.world_mut().resource_mut::<Inventory>().crowbar = true;
        app.world_mut().resource_mut::<Inventory>().lighter = true;
        app.world_mut().resource_mut::<Inventory>().blue_key = true;
        app.world_mut().resource_mut::<Session>().prompt = "[E] OPEN".into();
        app.world_mut().resource_mut::<Session>().notice_for = 1.;
        app.update();
        assert_eq!(section_display(&mut app, UiSection::Storage), Display::Flex);
        assert_eq!(section_display(&mut app, UiSection::Slot(0)), Display::Flex);
        assert_eq!(section_display(&mut app, UiSection::Slot(1)), Display::None);
        assert_eq!(section_display(&mut app, UiSection::Slot(3)), Display::Flex);
        assert_eq!(section_display(&mut app, UiSection::Slot(4)), Display::None);
        assert_eq!(label(&mut app, HudText::Slot(3)).0, "LIGHTER");
        assert_eq!(label(&mut app, HudText::Inventory).0, "BLUE KEY");
        assert_eq!(label(&mut app, HudText::Prompt).1, Display::Flex);
        app.world_mut().resource_mut::<Session>().prompt.clear();
        app.world_mut().resource_mut::<Session>().notice_for = 0.;
        app.update();
        assert_eq!(
            label(&mut app, HudText::Prompt),
            (String::new(), Display::None)
        );
        assert_eq!(
            label(&mut app, HudText::Notice),
            (String::new(), Display::None)
        );
        app.world_mut().resource_mut::<SaveStatus>().message = "Journey saved.".into();
        app.update();
        assert_eq!(label(&mut app, HudText::Notice).0, "Journey saved.");
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs(5));
        app.update();
        assert_eq!(label(&mut app, HudText::Notice).1, Display::None);
    }

    #[test]
    fn carried_props_show_their_actual_label_and_fallback_throw_drop_context() {
        let mut app = hud_app();
        enter_gameplay(&mut app);
        for kind in [
            crate::items::ItemKind::Box,
            crate::items::ItemKind::Bottle,
            crate::items::ItemKind::Ball,
            crate::items::ItemKind::WateringCan,
        ] {
            let entity = app
                .world_mut()
                .spawn(Pickup {
                    kind,
                    home: Vec3::ZERO,
                    velocity: Vec3::ZERO,
                    held: true,
                })
                .id();
            app.world_mut().resource_mut::<Inventory>().carrying = Some(entity);
            app.world_mut().resource_mut::<Session>().prompt = "[E] OPEN".into();
            app.update();
            assert_eq!(section_display(&mut app, UiSection::Slot(4)), Display::Flex);
            assert_eq!(
                label(&mut app, HudText::Slot(4)).0,
                kind.label().to_uppercase()
            );
            assert_eq!(
                label(&mut app, HudText::Prompt).0,
                format!(
                    "CARRYING {}\n[E] OPEN\n[G] THROW / [Q] DROP",
                    kind.label().to_uppercase(),
                )
            );
            // Carry actions remain useful when no target is under the reticle.
            app.world_mut().resource_mut::<Session>().prompt.clear();
            app.update();
            assert_eq!(
                label(&mut app, HudText::Prompt).0,
                format!(
                    "CARRYING {}\n[G] THROW / [Q] DROP",
                    kind.label().to_uppercase()
                )
            );
        }
        app.world_mut().resource_mut::<Inventory>().carrying = None;
        app.update();
        assert_eq!(section_display(&mut app, UiSection::Slot(4)), Display::None);
        assert_eq!(section_display(&mut app, UiSection::Storage), Display::None);
        assert_eq!(
            label(&mut app, HudText::Prompt),
            (String::new(), Display::None)
        );

        // An isolated UI fixture may supply an inventory entity without Pickup.
        let entity = app.world_mut().spawn_empty().id();
        app.world_mut().resource_mut::<Inventory>().carrying = Some(entity);
        app.update();
        assert_eq!(label(&mut app, HudText::Slot(4)).0, "ITEM");
        let prompt = label(&mut app, HudText::Prompt).0;
        assert!(prompt.contains("[G] THROW / [Q] DROP"));
        assert!(!prompt.contains("[V]"));
    }

    #[test]
    fn carry_prompt_preserves_game_placement_validity_without_duplicate_controls() {
        let mut app = hud_app();
        enter_gameplay(&mut app);
        let entity = app
            .world_mut()
            .spawn(Pickup {
                kind: crate::items::ItemKind::Bottle,
                home: Vec3::ZERO,
                velocity: Vec3::ZERO,
                held: true,
            })
            .id();
        app.world_mut().resource_mut::<Inventory>().carrying = Some(entity);
        for game_prompt in [
            "[V] Place carefully · [Q] Drop · [G] Throw",
            "[Q] Drop · [G] Throw",
            "[E] Open archive\n[Q] Drop · [G] Throw",
            "[Q] Drop",
        ] {
            app.world_mut().resource_mut::<Session>().prompt = game_prompt.into();
            app.update();
            let prompt = label(&mut app, HudText::Prompt).0;
            assert_eq!(
                prompt,
                format!("CARRYING BOTTLE\n{}", font_safe(game_prompt))
            );
            for hint in ["[G]", "[Q]", "[V]"] {
                assert_eq!(
                    prompt.matches(hint).count(),
                    game_prompt.matches(hint).count()
                );
            }
            assert_eq!(app.world().resource::<Session>().prompt, game_prompt);
        }
    }

    #[test]
    fn equipment_state_is_owned_only_guidance_inside_expanded_notes() {
        let mut app = hud_app();
        enter_gameplay(&mut app);
        app.world_mut().resource_mut::<Inventory>().umbrella = true;
        app.world_mut().resource_mut::<Inventory>().lighter = true;
        app.world_mut().resource_mut::<Session>().notice_for = 0.;
        tap(&mut app, KeyCode::KeyH);
        let notes = label(&mut app, HudText::OverlayBody).0;
        assert!(notes.contains("[U] OPEN / CLOSE UMBRELLA"));
        assert!(notes.contains("[L] SWITCH LIGHTER"));

        // Optional equipment state can appear after standalone UI startup.
        app.insert_resource(EquipmentState::default());
        {
            let mut equipment = app.world_mut().resource_mut::<EquipmentState>();
            equipment.umbrella_open = false;
            equipment.lighter_on = false;
        }
        app.update();
        let notes = label(&mut app, HudText::OverlayBody).0;
        assert!(notes.contains("UMBRELLA / CLOSED   [U] OPEN"));
        assert!(notes.contains("LIGHTER / OFF   [L] LIGHT"));
        {
            let mut equipment = app.world_mut().resource_mut::<EquipmentState>();
            equipment.umbrella_open = true;
            equipment.lighter_on = true;
        }
        app.update();
        let notes = label(&mut app, HudText::OverlayBody).0;
        assert!(notes.contains("UMBRELLA / OPEN   [U] CLOSE"));
        assert!(notes.contains("LIGHTER / LIT   [L] SWITCH OFF"));
        assert_eq!(label(&mut app, HudText::Slot(2)).0, "UMBRELLA");
        assert_eq!(label(&mut app, HudText::Slot(3)).0, "LIGHTER");
        assert_eq!(label(&mut app, HudText::Prompt).1, Display::None);
        assert_eq!(label(&mut app, HudText::Notice).1, Display::None);

        tap(&mut app, KeyCode::KeyH);
        assert_eq!(section_display(&mut app, UiSection::Guide), Display::None);
        assert_eq!(label(&mut app, HudText::OverlayBody).1, Display::None);
        app.world_mut().resource_mut::<Inventory>().umbrella = false;
        app.world_mut().resource_mut::<Inventory>().lighter = false;
        tap(&mut app, KeyCode::KeyH);
        let notes = label(&mut app, HudText::OverlayBody).0;
        assert!(!notes.contains("UMBRELLA"));
        assert!(!notes.contains("LIGHTER"));
    }

    #[test]
    fn compact_windows_keep_a_bounded_scrollable_menu_with_wrapping_storage() {
        let mut app = hud_app();
        app.world_mut().spawn((
            Window {
                resolution: (320, 360).into(),
                ..default()
            },
            PrimaryWindow,
        ));
        app.update();
        let world = app.world_mut();
        let card = world
            .query_filtered::<&Node, With<MenuCard>>()
            .single(world)
            .unwrap();
        assert_eq!(card.max_width, percent(100));
        assert_eq!(card.max_height, percent(100));
        assert_eq!(card.overflow.y, OverflowAxis::Scroll);
        assert_eq!(card.padding, UiRect::all(px(16)));
        let slots = world
            .query::<(&UiSection, &Node)>()
            .iter(world)
            .find(|(tag, _)| **tag == UiSection::Slots)
            .unwrap()
            .1;
        assert_eq!(slots.flex_wrap, FlexWrap::Wrap);
        assert_eq!(
            world
                .query::<&UiSection>()
                .iter(world)
                .filter(|section| matches!(section, UiSection::Slot(_)))
                .count(),
            usize::from(STORAGE_SLOTS)
        );
    }
}
