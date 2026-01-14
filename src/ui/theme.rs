//! Theme constants matching the design specifications

// Window dimensions
pub const WINDOW_WIDTH: f32 = 850.0;
pub const WINDOW_HEIGHT: f32 = 520.0;
pub const WINDOW_RADIUS: f32 = 18.0;

// Left panel (wallpaper) - 62% of width
pub const LEFT_PANEL_RATIO: f32 = 0.62;

// Right panel padding
pub const PANEL_PADDING: u16 = 22;

// Search bar
pub const SEARCH_RADIUS: f32 = 12.0;
pub const SEARCH_FONT_SIZE: f32 = 15.0;

// App list
pub const APP_LIST_TOP_MARGIN: u16 = 18;
pub const APP_ITEM_SPACING: u16 = 6;
pub const APP_ITEM_RADIUS: f32 = 10.0;
pub const APP_ITEM_PADDING_V: f32 = 10.0;
pub const APP_ITEM_PADDING_H: f32 = 14.0;

// App list item
pub const APP_ICON_SIZE: f32 = 32.0;
pub const APP_ICON_TEXT_GAP: u16 = 16;
pub const APP_NAME_FONT_SIZE: f32 = 14.0;

// Selection colors
pub const SELECTED_BG: (f32, f32, f32, f32) = (1.0, 1.0, 1.0, 0.18);
pub const HOVER_BG: (f32, f32, f32, f32) = (1.0, 1.0, 1.0, 0.10);

// Overlay styles
pub const OVERLAY_BACKGROUND: (f32, f32, f32, f32) = (0.10, 0.10, 0.10, 0.95);
pub const OVERLAY_RADIUS: f32 = 12.0;
pub const OVERLAY_PADDING: u16 = 20;

// Icon sizes for left panel
pub const SIDEBAR_ICON_SIZE: f32 = 28.0;
pub const SIDEBAR_ICON_GAP: f32 = 20.0;
pub const SIDEBAR_ICON_PADDING_LEFT: f32 = 15.0;

// Chat interface
pub const CHAT_INPUT_HEIGHT: f32 = 100.0;
pub const CHAT_MESSAGE_SPACING: u16 = 10;
pub const CHAT_BUTTON_SIZE: u16 = 40;

// Settings interface
pub const SETTINGS_BUTTON_HEIGHT: f32 = 40.0;
pub const SETTINGS_INPUT_HEIGHT: f32 = 36.0;
pub const SETTINGS_SECTION_GAP: u16 = 16;
pub const SETTINGS_CODE_FONT_SIZE: f32 = 24.0;
