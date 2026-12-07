use iced::widget::container;
use iced::{Border, Color, Theme};

pub const BG_PRIMARY: Color = Color::from_rgb(0.043, 0.059, 0.090); // #0B0F17
pub const BG_SURFACE: Color = Color::from_rgb(0.075, 0.102, 0.149); // #131A26
pub const BG_SIDEBAR: Color = Color::from_rgb(0.055, 0.075, 0.114); // #0E131D
pub const BORDER_SUBTLE: Color = Color::from_rgb(0.149, 0.196, 0.275); // #263246
pub const TEXT_PRIMARY: Color = Color::from_rgb(0.945, 0.961, 0.976); // #F1F5F9
pub const TEXT_MUTED: Color = Color::from_rgb(0.580, 0.639, 0.722); // #94A3B8
pub const ACCENT_CYAN: Color = Color::from_rgb(0.024, 0.714, 0.831); // #06B6D4
pub const STATUS_OK: Color = Color::from_rgb(0.133, 0.773, 0.369); // #22C55E
#[allow(dead_code)]
pub const STATUS_WARN: Color = Color::from_rgb(0.961, 0.620, 0.043); // #F59E0B
pub const STATUS_ERR: Color = Color::from_rgb(0.937, 0.267, 0.267); // #EF4444

pub fn app_root_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_PRIMARY.into()),
        text_color: Some(TEXT_PRIMARY),
        ..Default::default()
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_SIDEBAR.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(BG_SURFACE.into()),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}
