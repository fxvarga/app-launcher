//! Main application state and logic

use crate::ai::models::{
    ChatHistory, ChatMessage, CopilotModel, CopilotSettings, DeviceFlowResponse, DEFAULT_MODELS,
};
use crate::ai::{
    clear_credentials, get_github_token, get_github_user, has_credentials, store_github_token,
    store_github_user, CopilotClient, DeviceFlowAuth,
};
use crate::discovery::AppEntry;
use crate::ipc::IpcCommand;
use crate::platform;
use crate::search::fuzzy_search;
use crate::ui::theme::{
    self, LEFT_PANEL_RATIO, OVERLAY_BACKGROUND, OVERLAY_PADDING, OVERLAY_RADIUS, SIDEBAR_ICON_GAP,
    SIDEBAR_ICON_PADDING_LEFT, SIDEBAR_ICON_SIZE, WINDOW_HEIGHT, WINDOW_WIDTH,
};

use iced::widget::{
    button, center, column, container, horizontal_space, image, row, scrollable, stack, text,
    text_input, vertical_space, Column, Image, Svg,
};
use iced::{
    border::Radius, keyboard, time, window, Background, Border, Color, ContentFit, Element, Event,
    Fill, Length, Subscription, Task, Theme,
};
use std::path::PathBuf;
use std::time::Duration;

/// Pinned apps that always appear at the top (case-insensitive partial match)
const PINNED_APPS: &[&str] = &[
    "Visual Studio Code",
    "Visual Studio 2022",
    "Microsoft Teams",
    "Outlook",
    "Microsoft Excel",
    "Visio",
    "PowerPoint",
];

/// Overlay state for left panel
#[derive(Debug, Clone, PartialEq)]
pub enum OverlayState {
    None,
    Settings,
    Chat,
}

/// Main application state
pub struct Launcher {
    /// Current search query
    search_query: String,
    /// All discovered applications
    all_apps: Vec<AppEntry>,
    /// Filtered apps based on search
    filtered_apps: Vec<AppEntry>,
    /// Path to current wallpaper
    wallpaper_path: Option<PathBuf>,
    /// Currently selected app index (for keyboard navigation)
    selected_index: usize,
    /// Whether window is currently visible
    is_visible: bool,
    /// Current time string for display
    current_time: String,
    /// Current overlay state
    overlay_state: OverlayState,
    /// Chat history and state
    chat_history: ChatHistory,
    /// Copilot settings
    copilot_settings: CopilotSettings,
    /// Device flow response (for settings)
    device_flow_response: Option<DeviceFlowResponse>,
    /// Available models
    available_models: Vec<(String, String)>,
    /// Device flow polling status
    device_flow_status: String,
    /// Is device flow in progress
    is_device_flow_in_progress: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// Search input changed
    SearchChanged(String),
    /// App was clicked to launch
    LaunchApp(usize),
    /// Apps were discovered
    AppsLoaded(Vec<AppEntry>),
    /// Keyboard event
    KeyPressed(keyboard::Key),
    /// IPC command received
    IpcCommand(IpcCommand),
    /// Focus search input
    FocusSearch,
    /// Time tick for clock update
    Tick,
    /// Window lost focus - close launcher
    WindowUnfocused,
    /// Open settings overlay
    OpenSettings,
    /// Open chat overlay
    OpenChat,
    /// Close current overlay
    CloseOverlay,
    /// Start GitHub device flow
    StartDeviceFlow,
    /// Device flow response received
    DeviceFlowStarted(Result<DeviceFlowResponse, String>),
    /// Poll for device flow token
    PollDeviceFlow,
    /// Device flow token received
    DeviceFlowTokenReceived(Result<(), String>),
    /// User info received after auth
    UserInfoReceived(Result<String, String>),
    /// Chat message input changed
    ChatInputChanged(String),
    /// Send chat message
    SendChatMessage,
    /// Chat response received
    ChatResponseReceived(Result<String, String>),
    /// Model selected in settings
    ModelSelected(String),
    /// Clear all credentials
    ClearCredentials,
    /// Toggle between overlays
    ToggleOverlay(OverlayState),
}

impl Launcher {
    /// Initialize the launcher
    pub fn new() -> (Self, Task<Message>) {
        let wallpaper_path = platform::wallpaper::get_wallpaper_path().ok();
        let apps = crate::discovery::load_cached_apps().unwrap_or_default();
        let sorted_apps = Self::sort_with_pinned(apps);

        let is_authenticated = has_credentials();
        let email = get_github_user().ok().flatten();

        let mut settings = CopilotSettings::default();
        settings.is_authenticated = is_authenticated;
        settings.email = email;

        let launcher = Self {
            search_query: String::new(),
            filtered_apps: sorted_apps.clone(),
            all_apps: sorted_apps,
            wallpaper_path,
            selected_index: 0,
            is_visible: true,
            current_time: Self::get_current_time(),
            overlay_state: OverlayState::None,
            chat_history: ChatHistory::default(),
            copilot_settings: settings,
            device_flow_response: None,
            available_models: DEFAULT_MODELS.to_vec(),
            device_flow_status: String::new(),
            is_device_flow_in_progress: false,
        };

        let task = Task::perform(
            async { crate::discovery::discover_apps().await },
            Message::AppsLoaded,
        );

        let focus_task = text_input::focus(text_input::Id::new("search"));

        (launcher, Task::batch([task, focus_task]))
    }

    /// Sort apps with pinned apps at the top
    fn sort_with_pinned(mut apps: Vec<AppEntry>) -> Vec<AppEntry> {
        // Separate pinned and regular apps
        let mut pinned = Vec::new();
        let mut regular = Vec::new();

        for app in apps.drain(..) {
            let app_name_lower = app.name.to_lowercase();
            let is_pinned = PINNED_APPS
                .iter()
                .any(|p| app_name_lower.contains(&p.to_lowercase()));

            if is_pinned {
                pinned.push(app);
            } else {
                regular.push(app);
            }
        }

        // Sort pinned apps by their order in PINNED_APPS
        pinned.sort_by(|a, b| {
            let a_idx = PINNED_APPS
                .iter()
                .position(|p| a.name.to_lowercase().contains(&p.to_lowercase()))
                .unwrap_or(999);
            let b_idx = PINNED_APPS
                .iter()
                .position(|p| b.name.to_lowercase().contains(&p.to_lowercase()))
                .unwrap_or(999);
            a_idx.cmp(&b_idx)
        });

        // Regular apps already sorted alphabetically
        pinned.extend(regular);
        pinned
    }

    /// Handle messages
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SearchChanged(query) => {
                self.search_query = query.clone();
                self.selected_index = 0; // Reset selection on search change
                if query.is_empty() {
                    self.filtered_apps = self.all_apps.clone();
                } else {
                    self.filtered_apps = fuzzy_search(&self.all_apps, &query);
                }
                // Scroll to top when searching
                scrollable::scroll_to(
                    scrollable::Id::new("app_list"),
                    scrollable::AbsoluteOffset { x: 0.0, y: 0.0 },
                )
            }

            Message::WindowUnfocused => {
                // Close launcher when clicking outside
                self.search_query.clear();
                self.filtered_apps = self.all_apps.clone();
                self.selected_index = 0;
                self.is_visible = false;
                window::get_latest().and_then(|id| window::minimize(id, true))
            }

            Message::LaunchApp(index) => {
                if let Some(app) = self.filtered_apps.get(index) {
                    if let Some(ref path) = app.exec_path {
                        let _ = std::process::Command::new("cmd")
                            .args(["/C", "start", "", path])
                            .spawn();
                    }
                }
                // Hide after launch
                self.search_query.clear();
                self.filtered_apps = self.all_apps.clone();
                self.is_visible = false;
                window::get_latest().and_then(|id| window::minimize(id, true))
            }

            Message::AppsLoaded(apps) => {
                let sorted_apps = Self::sort_with_pinned(apps);
                self.all_apps = sorted_apps.clone();
                if self.search_query.is_empty() {
                    self.filtered_apps = sorted_apps;
                } else {
                    self.filtered_apps = fuzzy_search(&self.all_apps, &self.search_query);
                }
                self.selected_index = 0;
                // Cache apps for next launch
                let apps_to_cache = self.all_apps.clone();
                Task::perform(
                    async move {
                        let _ = crate::discovery::cache_apps(&apps_to_cache).await;
                        apps_to_cache
                    },
                    |_| Message::FocusSearch,
                )
            }

            Message::KeyPressed(key) => {
                if key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                    self.search_query.clear();
                    self.filtered_apps = self.all_apps.clone();
                    self.selected_index = 0;
                    self.is_visible = false;
                    return window::get_latest().and_then(|id| window::minimize(id, true));
                }
                if key == keyboard::Key::Named(keyboard::key::Named::ArrowDown) {
                    if !self.filtered_apps.is_empty() {
                        self.selected_index = (self.selected_index + 1) % self.filtered_apps.len();
                    }
                    return self.scroll_to_selected();
                }
                if key == keyboard::Key::Named(keyboard::key::Named::ArrowUp) {
                    if !self.filtered_apps.is_empty() {
                        if self.selected_index == 0 {
                            self.selected_index = self.filtered_apps.len() - 1;
                        } else {
                            self.selected_index -= 1;
                        }
                    }
                    return self.scroll_to_selected();
                }
                if key == keyboard::Key::Named(keyboard::key::Named::Enter) {
                    // Launch selected result
                    if !self.filtered_apps.is_empty() {
                        if let Some(ref path) = self.filtered_apps[self.selected_index].exec_path {
                            let _ = std::process::Command::new("cmd")
                                .args(["/C", "start", "", path])
                                .spawn();
                        }
                        self.search_query.clear();
                        self.filtered_apps = self.all_apps.clone();
                        self.selected_index = 0;
                        self.is_visible = false;
                        return window::get_latest().and_then(|id| window::minimize(id, true));
                    }
                }
                Task::none()
            }

            Message::FocusSearch => text_input::focus(text_input::Id::new("search")),

            Message::Tick => {
                self.current_time = Self::get_current_time();
                Task::none()
            }

            Message::IpcCommand(cmd) => match cmd {
                IpcCommand::Toggle => {
                    if self.is_visible {
                        self.hide_window()
                    } else {
                        self.show_window()
                    }
                }
                IpcCommand::Show => self.show_window(),
                IpcCommand::Hide => self.hide_window(),
                IpcCommand::Quit => window::get_latest().and_then(window::close),
            },

            Message::OpenSettings => {
                self.overlay_state = OverlayState::Settings;
                self.device_flow_status.clear();
                self.is_device_flow_in_progress = false;
                Task::none()
            }

            Message::OpenChat => {
                self.overlay_state = OverlayState::Chat;
                Task::none()
            }

            Message::CloseOverlay => {
                self.overlay_state = OverlayState::None;
                self.device_flow_status.clear();
                self.is_device_flow_in_progress = false;
                Task::none()
            }

            Message::StartDeviceFlow => {
                self.is_device_flow_in_progress = true;
                self.device_flow_status = "Starting device flow...".to_string();
                Task::perform(
                    async {
                        let auth = DeviceFlowAuth::new();
                        auth.start_device_flow().await
                    },
                    Message::DeviceFlowStarted,
                )
            }

            Message::DeviceFlowStarted(result) => {
                match result {
                    Ok(response) => {
                        self.device_flow_response = Some(response);
                        self.device_flow_status = format!(
                            "Go to {} and enter code: {}",
                            self.device_flow_response
                                .as_ref()
                                .map(|r| &r.verification_uri)
                                .unwrap_or(""),
                            self.device_flow_response
                                .as_ref()
                                .map(|r| &r.user_code)
                                .unwrap_or("")
                        );
                        self.is_device_flow_in_progress = true;
                        Task::perform(
                            async {
                                let auth = DeviceFlowAuth::new();
                                let device_code = ""; // This will be set from the response
                                let interval = 5;
                                auth.poll_for_token(device_code, interval).await.map(|_| ())
                            },
                            Message::DeviceFlowTokenReceived,
                        )
                    }
                    Err(e) => {
                        self.device_flow_status = format!("Error: {}", e);
                        self.is_device_flow_in_progress = false;
                        Task::none()
                    }
                }
            }

            Message::PollDeviceFlow => {
                if let Some(ref response) = self.device_flow_response {
                    self.device_flow_status = format!(
                        "Waiting for authorization... (Code: {})",
                        response.user_code
                    );
                    Task::perform(
                        async {
                            let auth = DeviceFlowAuth::new();
                            auth.poll_for_token("", response.interval).await
                        },
                        Message::DeviceFlowTokenReceived,
                    )
                } else {
                    Task::none()
                }
            }

            Message::DeviceFlowTokenReceived(result) => match result {
                Ok(_) => {
                    self.device_flow_status = "Authenticated successfully!".to_string();
                    self.is_device_flow_in_progress = false;
                    self.copilot_settings.is_authenticated = true;
                    Task::perform(
                        async {
                            let token = get_github_token().ok().flatten()?;
                            let auth = DeviceFlowAuth::new();
                            auth.get_user_info(&token).await
                        },
                        Message::UserInfoReceived,
                    )
                }
                Err(e) => {
                    self.device_flow_status = format!("Error: {}", e);
                    self.is_device_flow_in_progress = false;
                    Task::none()
                }
            },

            Message::UserInfoReceived(result) => {
                if let Ok(username) = result {
                    self.copilot_settings.email = Some(username);
                    let _ = store_github_user(&username);
                }
                Task::none()
            }

            Message::ChatInputChanged(input) => {
                if self.overlay_state == OverlayState::Chat {
                    self.chat_history.messages.push(ChatMessage {
                        role: "user".to_string(),
                        content: input.clone(),
                    });
                }
                Task::none()
            }

            Message::SendChatMessage => {
                if let Some(last_msg) = self.chat_history.messages.last() {
                    let prompt = last_msg.content.clone();
                    let model = self.copilot_settings.selected_model.clone();
                    Task::perform(
                        async move {
                            let token = get_github_token().ok().flatten()?;
                            let mut client = CopilotClient::new(token);
                            let _ = client.authenticate().await.ok()?;
                            client.ask(&prompt, &model).await.ok()
                        },
                        Message::ChatResponseReceived,
                    )
                } else {
                    Task::none()
                }
            }

            Message::ChatResponseReceived(result) => {
                match result {
                    Ok(response) => {
                        self.chat_history.messages.push(ChatMessage {
                            role: "assistant".to_string(),
                            content: response,
                        });
                    }
                    Err(e) => {
                        self.chat_history.messages.push(ChatMessage {
                            role: "assistant".to_string(),
                            content: format!("Error: {}", e),
                        });
                    }
                }
                Task::none()
            }

            Message::ModelSelected(model) => {
                self.copilot_settings.selected_model = model;
                Task::none()
            }

            Message::ClearCredentials => {
                let _ = clear_credentials();
                self.copilot_settings.is_authenticated = false;
                self.copilot_settings.email = None;
                self.device_flow_status = "Credentials cleared".to_string();
                Task::none()
            }

            Message::ToggleOverlay(state) => {
                if self.overlay_state == state {
                    self.overlay_state = OverlayState::None;
                } else {
                    self.overlay_state = state;
                }
                Task::none()
            }
        }
    }

    /// Show the launcher window
    fn show_window(&mut self) -> Task<Message> {
        self.is_visible = true;
        self.search_query.clear();
        self.filtered_apps = self.all_apps.clone();
        self.selected_index = 0;

        // Restore and focus window
        Task::batch([
            window::get_latest().and_then(|id| window::minimize(id, false)),
            window::get_latest().and_then(window::gain_focus),
            text_input::focus(text_input::Id::new("search")),
        ])
    }

    /// Hide the launcher window
    fn hide_window(&mut self) -> Task<Message> {
        self.is_visible = false;
        window::get_latest().and_then(|id| window::minimize(id, true))
    }

    /// Build the view
    pub fn view(&self) -> Element<'_, Message> {
        // Left panel: Wallpaper with sidebar overlay
        let left_panel = self.view_left_panel();

        // Right panel: Search + App list
        let right_panel = self.view_right_panel();

        // Main layout: two panels side by side
        let content = row![left_panel, right_panel]
            .width(WINDOW_WIDTH)
            .height(WINDOW_HEIGHT);

        // Wrap in a container with rounded corners and border
        // clip(true) ensures content is clipped to rounded corners
        container(content)
            .width(WINDOW_WIDTH)
            .height(WINDOW_HEIGHT)
            .clip(true)
            .style(|_theme| container::Style {
                background: Some(Background::Color(Color::TRANSPARENT)),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.1),
                    width: 1.0,
                    radius: Radius::from(theme::WINDOW_RADIUS),
                },
                ..Default::default()
            })
            .into()
    }

    /// Left panel with wallpaper, icons, and overlay (rounded corners)
    fn view_left_panel(&self) -> Element<'_, Message> {
        let panel_width = WINDOW_WIDTH * LEFT_PANEL_RATIO;

        let wallpaper: Element<Message> = if let Some(ref path) = self.wallpaper_path {
            container(
                Image::new(path.clone())
                    .content_fit(ContentFit::Cover)
                    .width(Length::Fixed(panel_width))
                    .height(WINDOW_HEIGHT),
            )
            .width(Length::Fixed(panel_width))
            .height(WINDOW_HEIGHT)
            .clip(true)
            .style(|_| container::Style {
                border: Border {
                    radius: Radius {
                        top_left: theme::WINDOW_RADIUS,
                        top_right: 0.0,
                        bottom_right: 0.0,
                        bottom_left: theme::WINDOW_RADIUS,
                    },
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        } else {
            container(horizontal_space())
                .width(Length::Fixed(panel_width))
                .height(WINDOW_HEIGHT)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgb(0.2, 0.25, 0.35))),
                    border: Border {
                        radius: Radius {
                            top_left: theme::WINDOW_RADIUS,
                            top_right: 0.0,
                            bottom_right: 0.0,
                            bottom_left: theme::WINDOW_RADIUS,
                        },
                        ..Default::default()
                    },
                    ..Default::default()
                })
                .into()
        };

        let icons_column = self.view_sidebar_icons();

        let icons_container = container(icons_column)
            .align_y(iced::Alignment::Center)
            .padding([0, 0, 0, SIDEBAR_ICON_PADDING_LEFT as u16]);

        let clock_or_overlay: Element<Message> = if self.overlay_state == OverlayState::Settings {
            self.view_settings_overlay()
        } else if self.overlay_state == OverlayState::Chat {
            self.view_chat_overlay()
        } else {
            self.view_clock()
        };

        let center_content = center(clock_or_overlay)
            .width(Length::Fixed(panel_width))
            .height(WINDOW_HEIGHT);

        stack![wallpaper, icons_container, center_content].into()
    }

    /// Sidebar icons (chat and settings)
    fn view_sidebar_icons(&self) -> Element<'_, Message> {
        let chat_icon = self.view_icon_button(
            "chat",
            Message::OpenChat,
            self.overlay_state == OverlayState::Chat,
        );

        let settings_icon = self.view_icon_button(
            "settings",
            Message::OpenSettings,
            self.overlay_state == OverlayState::Settings,
        );

        let spacer = vertical_space(Length::Fixed(SIDEBAR_ICON_GAP));

        column![chat_icon, spacer, settings_icon]
            .align_x(iced::Alignment::Start)
            .into()
    }

    /// Icon button with hover effect
    fn view_icon_button(
        &self,
        icon_type: &str,
        message: Message,
        is_active: bool,
    ) -> Element<'_, Message> {
        let icon_text = match icon_type {
            "chat" => "💬",
            "settings" => "⚙",
            _ => "?",
        };

        let bg_color = if is_active {
            Color::from_rgba(1.0, 1.0, 1.0, 0.2)
        } else {
            Color::TRANSPARENT
        };

        let btn = button(text(icon_text).size(SIDEBAR_ICON_SIZE).color(Color::WHITE))
            .on_press(message)
            .width(Length::Fixed(SIDEBAR_ICON_SIZE + 10.0))
            .height(Length::Fixed(SIDEBAR_ICON_SIZE + 10.0))
            .style(move |_theme, status| {
                let bg = if is_active || matches!(status, button::Status::Hovered) {
                    bg_color
                } else {
                    Color::TRANSPARENT
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    border: Border {
                        radius: Radius::from(8.0),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            });

        btn.into()
    }

    /// Clock display
    fn view_clock(&self) -> Element<'_, Message> {
        let clock_text = text(&self.current_time)
            .size(72.0)
            .color(Color::WHITE)
            .font(iced::Font {
                family: iced::font::Family::Monospace,
                weight: iced::font::Weight::Bold,
                ..Default::default()
            });

        let clock_with_shadow =
            container(clock_text)
                .padding([15, 25])
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.4))),
                    border: Border {
                        radius: Radius::from(12.0),
                        ..Default::default()
                    },
                    ..Default::default()
                });

        clock_with_shadow.into()
    }

    /// Settings overlay
    fn view_settings_overlay(&self) -> Element<'_, Message> {
        let close_btn = button(text("✕").size(20.0).color(Color::WHITE))
            .on_press(Message::CloseOverlay)
            .style(|_theme, _status| button::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.1))),
                border: Border {
                    radius: Radius::from(15.0),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                ..Default::default()
            })
            .width(Length::Fixed(30.0))
            .height(Length::Fixed(30.0));

        let title = text("GitHub Copilot Settings")
            .size(22.0)
            .color(Color::WHITE)
            .weight(iced::font::Weight::Bold);

        let email_display = if let Some(ref email) = self.copilot_settings.email {
            text(format!("Connected as: {}", email))
                .size(14.0)
                .color(Color::from_rgba(0.7, 0.9, 0.7, 1.0))
        } else {
            text("Not connected")
                .size(14.0)
                .color(Color::from_rgba(0.9, 0.7, 0.7, 1.0))
        };

        let connect_btn = if !self.copilot_settings.is_authenticated {
            button(
                text("Connect GitHub Copilot")
                    .size(16.0)
                    .color(Color::WHITE),
            )
            .on_press(Message::StartDeviceFlow)
            .padding([10, 20])
            .style(|_theme, _status| button::Style {
                background: Some(Background::Color(Color::from_rgb(0.2, 0.2, 0.2))),
                border: Border {
                    radius: Radius::from(8.0),
                    width: 1.0,
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.2),
                },
                text_color: Color::WHITE,
                ..Default::default()
            })
        } else {
            button(text("Disconnect").size(16.0).color(Color::WHITE))
                .on_press(Message::ClearCredentials)
                .padding([10, 20])
                .style(|_theme, _status| button::Style {
                    background: Some(Background::Color(Color::from_rgba(0.8, 0.2, 0.2, 0.8))),
                    border: Border {
                        radius: Radius::from(8.0),
                        width: 0.0,
                        color: Color::TRANSPARENT,
                    },
                    text_color: Color::WHITE,
                    ..Default::default()
                })
        };

        let device_flow_info = if self.is_device_flow_in_progress {
            column![text(&self.device_flow_status)
                .size(14.0)
                .color(Color::from_rgba(0.9, 0.9, 0.7, 1.0)),]
        } else {
            column![]
        };

        let model_section = if self.copilot_settings.is_authenticated {
            let model_buttons: Vec<Element<Message>> = self
                .available_models
                .iter()
                .map(|(id, name)| {
                    let is_selected = id == &self.copilot_settings.selected_model;
                    let btn = button(text(name.clone()).size(14.0).color(if is_selected {
                        Color::from_rgba(0.3, 0.8, 1.0, 1.0)
                    } else {
                        Color::WHITE
                    }))
                    .on_press(Message::ModelSelected(id.clone()))
                    .padding([8, 16])
                    .style(move |_theme, _status| button::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            if is_selected { 1.0 } else { 0.0 },
                            if is_selected { 1.0 } else { 1.0 },
                            if is_selected { 1.0 } else { 1.0 },
                            if is_selected { 0.2 } else { 0.1 },
                        ))),
                        border: Border {
                            radius: Radius::from(6.0),
                            width: if is_selected { 1.0 } else { 0.0 },
                            color: if is_selected {
                                Color::from_rgba(0.3, 0.8, 1.0, 1.0)
                            } else {
                                Color::TRANSPARENT
                            },
                        },
                        ..Default::default()
                    });
                    btn.into()
                })
                .collect();

            column![
                text("Select Model:").size(16.0).color(Color::WHITE),
                column::with_children(model_buttons).spacing(8),
            ]
        } else {
            column![]
        };

        let content = column![
            close_btn,
            horizontal_space(),
            title,
            vertical_space(Length::Fixed(20.0)),
            email_display,
            vertical_space(Length::Fixed(15.0)),
            connect_btn,
            vertical_space(Length::Fixed(15.0)),
            device_flow_info,
            vertical_space(Length::Fixed(20.0)),
            model_section,
        ]
        .spacing(8)
        .align_x(iced::Alignment::Center);

        container(content)
            .width(Length::Fixed(panel_width * 0.9))
            .height(Length::Fixed(WINDOW_HEIGHT * 0.85))
            .padding(OVERLAY_PADDING)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    OVERLAY_BACKGROUND.0,
                    OVERLAY_BACKGROUND.1,
                    OVERLAY_BACKGROUND.2,
                    OVERLAY_BACKGROUND.3,
                ))),
                border: Border {
                    radius: Radius::from(OVERLAY_RADIUS),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    }

    /// Chat overlay
    fn view_chat_overlay(&self) -> Element<'_, Message> {
        let close_btn = button(text("✕").size(20.0).color(Color::WHITE))
            .on_press(Message::CloseOverlay)
            .style(|_theme, _status| button::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.1))),
                border: Border {
                    radius: Radius::from(15.0),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                ..Default::default()
            })
            .width(Length::Fixed(30.0))
            .height(Length::Fixed(30.0));

        let title = text(format!(
            "Copilot Chat ({})",
            self.copilot_settings.selected_model
        ))
        .size(18.0)
        .color(Color::WHITE)
        .weight(iced::font::Weight::Bold);

        let messages: Vec<Element<Message>> = self
            .chat_history
            .messages
            .iter()
            .enumerate()
            .map(|(idx, msg)| {
                let is_user = msg.role == "user";
                let msg_content = container(
                    text(&msg.content)
                        .size(14.0)
                        .color(if is_user {
                            Color::WHITE
                        } else {
                            Color::from_rgba(0.8, 0.9, 1.0, 1.0)
                        })
                        .width(Fill),
                )
                .padding(12)
                .width(Fill)
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(
                        if is_user { 0.2 } else { 0.15 },
                        if is_user { 0.25 } else { 0.2 },
                        if is_user { 0.35 } else { 0.25 },
                        0.8,
                    ))),
                    border: Border {
                        radius: Radius::from(10.0),
                        ..Default::default()
                    },
                    ..Default::default()
                });
                container(msg_content)
                    .width(Fill)
                    .align_x(if is_user {
                        iced::Alignment::End
                    } else {
                        iced::Alignment::Start
                    })
                    .into()
            })
            .collect();

        let chat_column = if messages.is_empty() {
            column![text("Ask me anything...")
                .size(16.0)
                .color(Color::from_rgba(0.6, 0.6, 0.6, 1.0))]
        } else {
            column::with_children(messages).spacing(10)
        };

        let chat_area = scrollable(
            container(chat_column)
                .width(Fill)
                .padding([10, 0])
                .height(Length::Fixed(WINDOW_HEIGHT * 0.5)),
        )
        .id(scrollable::Id::new("chat_messages"))
        .style(|theme, status| {
            let mut style = scrollable::default(theme, status);
            style.vertical_rail.background = None;
            style.vertical_rail.border = Border::default();
            style.vertical_rail.scroller.color = Color::TRANSPARENT;
            style
        });

        let input_field = text_input("Type a message...", "")
            .id(text_input::Id::new("chat_input"))
            .on_input(Message::ChatInputChanged)
            .padding([12, 16])
            .size(14.0)
            .width(Fill)
            .style(|_theme, _status| text_input::Style {
                background: Background::Color(Color::from_rgba(0.15, 0.15, 0.2, 0.9)),
                border: Border {
                    radius: Radius::from(10.0),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                icon: Color::from_rgba(0.5, 0.5, 0.5, 1.0),
                placeholder: Color::from_rgba(0.5, 0.5, 0.5, 0.7),
                value: Color::WHITE,
                selection: Color::from_rgba(0.3, 0.5, 0.8, 0.3),
            });

        let send_btn = button(text("Send").size(14.0).color(Color::WHITE))
            .on_press(Message::SendChatMessage)
            .padding([12, 20])
            .style(|_theme, _status| button::Style {
                background: Some(Background::Color(Color::from_rgb(0.2, 0.4, 0.7))),
                border: Border {
                    radius: Radius::from(10.0),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                text_color: Color::WHITE,
                ..Default::default()
            });

        let input_row = row![input_field, send_btn]
            .spacing(10)
            .align_y(iced::Alignment::Center);

        let content = column![
            row![close_btn, horizontal_space(), title].spacing(10),
            vertical_space(Length::Fixed(10.0)),
            chat_area,
            vertical_space(Length::Fixed(10.0)),
            input_row,
        ]
        .spacing(8)
        .align_x(iced::Alignment::Center);

        container(content)
            .width(Length::Fixed(panel_width * 0.9))
            .height(Length::Fixed(WINDOW_HEIGHT * 0.85))
            .padding(OVERLAY_PADDING)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(
                    OVERLAY_BACKGROUND.0,
                    OVERLAY_BACKGROUND.1,
                    OVERLAY_BACKGROUND.2,
                    OVERLAY_BACKGROUND.3,
                ))),
                border: Border {
                    radius: Radius::from(OVERLAY_RADIUS),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    }

    /// Right panel with search and app list
    fn view_right_panel(&self) -> Element<'_, Message> {
        let panel_width = WINDOW_WIDTH * (1.0 - LEFT_PANEL_RATIO);

        // Search bar
        let search = text_input("Search...", &self.search_query)
            .id(text_input::Id::new("search"))
            .on_input(Message::SearchChanged)
            .padding([12, 18])
            .size(theme::SEARCH_FONT_SIZE)
            .width(Fill)
            .style(|_theme, _status| text_input::Style {
                background: Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.92)),
                border: Border {
                    radius: Radius::from(theme::SEARCH_RADIUS),
                    width: 0.0,
                    color: Color::TRANSPARENT,
                },
                icon: Color::from_rgb(0.4, 0.4, 0.4),
                placeholder: Color::from_rgb(0.5, 0.5, 0.5),
                value: Color::from_rgb(0.2, 0.2, 0.2),
                selection: Color::from_rgba(0.3, 0.5, 0.8, 0.3),
            });

        // App list
        let app_list = self.view_app_list();

        // Combine into column
        let content = column![search, app_list]
            .spacing(theme::APP_LIST_TOP_MARGIN)
            .padding(theme::PANEL_PADDING);

        container(content)
            .width(Length::Fixed(panel_width))
            .height(WINDOW_HEIGHT)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.24, 0.28, 0.36, 0.85))),
                border: Border {
                    radius: Radius {
                        top_left: 0.0,
                        top_right: theme::WINDOW_RADIUS,
                        bottom_right: theme::WINDOW_RADIUS,
                        bottom_left: 0.0,
                    },
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
    }

    /// Scrollable app list
    fn view_app_list(&self) -> Element<'_, Message> {
        let items: Vec<Element<Message>> = self
            .filtered_apps
            .iter()
            .enumerate()
            .map(|(idx, app)| self.view_app_item(idx, app))
            .collect();

        let list = Column::with_children(items).spacing(theme::APP_ITEM_SPACING);

        scrollable(list)
            .id(scrollable::Id::new("app_list"))
            .height(Fill)
            .style(|theme, status| {
                let mut style = scrollable::default(theme, status);
                // Hide the scrollbar by making rails invisible
                style.vertical_rail.background = None;
                style.vertical_rail.border = Border::default();
                style.vertical_rail.scroller.color = Color::TRANSPARENT;
                style.horizontal_rail.background = None;
                style.horizontal_rail.border = Border::default();
                style.horizontal_rail.scroller.color = Color::TRANSPARENT;
                style
            })
            .into()
    }

    /// Scroll to keep selected item visible
    fn scroll_to_selected(&self) -> Task<Message> {
        // Calculate the approximate y offset based on item height and spacing
        let item_height = theme::APP_ICON_SIZE + (theme::APP_ITEM_PADDING_V * 2.0);
        let total_height = item_height + theme::APP_ITEM_SPACING as f32;
        let offset = self.selected_index as f32 * total_height;

        // Scroll to that offset
        scrollable::scroll_to(
            scrollable::Id::new("app_list"),
            scrollable::AbsoluteOffset { x: 0.0, y: offset },
        )
    }

    /// Single app list item
    fn view_app_item<'a>(&'a self, index: usize, app: &'a AppEntry) -> Element<'a, Message> {
        let is_selected = index == self.selected_index;

        // App icon (placeholder circle if no icon)
        let icon_element: Element<Message> = if let Some(ref icon_data) = app.icon_data {
            // If we have icon data, display it
            let handle =
                image::Handle::from_rgba(icon_data.width, icon_data.height, icon_data.rgba.clone());
            Image::new(handle)
                .width(theme::APP_ICON_SIZE)
                .height(theme::APP_ICON_SIZE)
                .content_fit(ContentFit::Contain)
                .into()
        } else {
            // Placeholder circle with first letter
            let first_char = app.name.chars().next().unwrap_or('?');
            container(
                text(first_char.to_string())
                    .size(14.0)
                    .style(|_| text::Style {
                        color: Some(Color::from_rgba(0.2, 0.2, 0.3, 1.0)),
                    }),
            )
            .width(theme::APP_ICON_SIZE)
            .height(theme::APP_ICON_SIZE)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.85))),
                border: Border {
                    radius: Radius::from(theme::APP_ICON_SIZE / 2.0),
                    ..Default::default()
                },
                ..Default::default()
            })
            .into()
        };

        // App name
        let name = text(&app.name)
            .size(theme::APP_NAME_FONT_SIZE)
            .style(|_| text::Style {
                color: Some(Color::WHITE),
            });

        let row_content = row![icon_element, name]
            .spacing(theme::APP_ICON_TEXT_GAP)
            .align_y(iced::Alignment::Center);

        let item = container(row_content)
            .padding([
                theme::APP_ITEM_PADDING_V as u16,
                theme::APP_ITEM_PADDING_H as u16,
            ])
            .width(Fill);

        // Use button for hover effect
        button(item)
            .on_press(Message::LaunchApp(index))
            .width(Fill)
            .style(move |_theme, status| {
                let bg_color = if is_selected {
                    Color::from_rgba(
                        theme::SELECTED_BG.0,
                        theme::SELECTED_BG.1,
                        theme::SELECTED_BG.2,
                        theme::SELECTED_BG.3,
                    )
                } else if matches!(status, button::Status::Hovered) {
                    Color::from_rgba(
                        theme::HOVER_BG.0,
                        theme::HOVER_BG.1,
                        theme::HOVER_BG.2,
                        theme::HOVER_BG.3,
                    )
                } else {
                    Color::TRANSPARENT
                };

                button::Style {
                    background: Some(Background::Color(bg_color)),
                    text_color: Color::WHITE,
                    border: Border {
                        radius: Radius::from(theme::APP_ITEM_RADIUS),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            })
            .into()
    }

    /// Get current time formatted for display
    fn get_current_time() -> String {
        let now = chrono::Local::now();
        now.format("%H:%M").to_string()
    }

    /// Subscriptions for keyboard events, IPC, and time
    pub fn subscription(&self) -> Subscription<Message> {
        let keyboard_sub = iced::event::listen_with(|event, _status, _id| match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                Some(Message::KeyPressed(key))
            }
            _ => None,
        });

        let ipc_sub = iced::Subscription::run(ipc_subscription);

        // Update clock every second
        let time_sub = time::every(Duration::from_secs(1)).map(|_| Message::Tick);

        // Listen for window unfocus events
        let unfocus_sub = iced::event::listen_with(|event, _status, _id| match event {
            Event::Window(window::Event::Unfocused) => Some(Message::WindowUnfocused),
            _ => None,
        });

        Subscription::batch([keyboard_sub, ipc_sub, time_sub, unfocus_sub])
    }

    /// Theme with transparent background for rounded corners
    pub fn theme(&self) -> Theme {
        // Use a custom palette with transparent background
        Theme::custom(
            "Transparent Dark".to_string(),
            iced::theme::Palette {
                background: Color::TRANSPARENT,
                text: Color::WHITE,
                primary: Color::from_rgb(0.3, 0.5, 0.8),
                success: Color::from_rgb(0.3, 0.8, 0.3),
                danger: Color::from_rgb(0.8, 0.3, 0.3),
            },
        )
    }
}

/// Stream IPC commands from the background thread
fn ipc_subscription() -> impl iced::futures::Stream<Item = Message> {
    iced::futures::stream::unfold(IpcState::NotStarted, |state| async move {
        match state {
            IpcState::NotStarted => {
                // Try to get the receiver
                if let Some(rx) = crate::take_ipc_receiver() {
                    Some((Message::FocusSearch, IpcState::Running(rx)))
                } else {
                    // Wait and try again
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    Some((Message::FocusSearch, IpcState::NotStarted))
                }
            }
            IpcState::Running(rx) => {
                // Poll for commands
                loop {
                    match rx.recv_timeout(std::time::Duration::from_millis(100)) {
                        Ok(cmd) => {
                            return Some((Message::IpcCommand(cmd), IpcState::Running(rx)));
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            // Yield to let other async tasks run
                            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                            continue;
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                            // Channel closed - this shouldn't happen normally
                            return None;
                        }
                    }
                }
            }
        }
    })
}

/// State machine for IPC subscription
enum IpcState {
    NotStarted,
    Running(std::sync::mpsc::Receiver<crate::ipc::IpcCommand>),
}
