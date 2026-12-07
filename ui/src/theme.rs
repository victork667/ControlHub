use iced::font::{Family, Weight};
use iced::widget::{button, checkbox, container, progress_bar, rule, slider, text_input, toggler};
use iced::{Background, Border, Color, Font, Theme};

pub const FONT_UI_BOLD: Font = Font {
    weight: Weight::Bold,
    ..Font::DEFAULT
};

pub const FONT_UI_SEMIBOLD: Font = Font {
    weight: Weight::Semibold,
    ..Font::DEFAULT
};

pub const FONT_MONO: Font = Font::MONOSPACE;

pub const FONT_MONO_BOLD: Font = Font {
    family: Family::Monospace,
    weight: Weight::Bold,
    ..Font::DEFAULT
};

/// Modo de tema da interface (Linux Monochrome Dark / Light).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppThemeMode {
    #[default]
    Dark,
    Light,
}

impl AppThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "CLARO",
            Self::Light => "ESCURO",
        }
    }

    pub fn tokens(self) -> ThemeTokens {
        match self {
            Self::Dark => ThemeTokens {
                bg_root: Color::from_rgb(0.031, 0.031, 0.035),       // #080809
                bg_header: Color::from_rgb(0.047, 0.047, 0.055),     // #0C0C0E
                bg_sidebar: Color::from_rgb(0.047, 0.047, 0.055),    // #0C0C0E
                bg_surface: Color::from_rgb(0.075, 0.075, 0.086),    // #131316
                bg_elevated: Color::from_rgb(0.125, 0.125, 0.141),   // #202024
                border: Color::from_rgb(0.157, 0.157, 0.176),        // #28282D
                border_strong: Color::from_rgb(0.260, 0.260, 0.290), // #42424A
                text_primary: Color::from_rgb(0.969, 0.969, 0.980),  // #F7F7FA
                text_muted: Color::from_rgb(0.530, 0.530, 0.570),    // #878791
                accent_bg: Color::from_rgb(0.969, 0.969, 0.980),     // #F7F7FA
                accent_fg: Color::from_rgb(0.031, 0.031, 0.035),     // #080809
                chart_fill: Color::from_rgba(1.0, 1.0, 1.0, 0.10),
                status_ok: Color::from_rgb(0.180, 0.800, 0.443),     // #2ECC71
                status_warn: Color::from_rgb(0.953, 0.612, 0.071),   // #F39C12
                status_err: Color::from_rgb(0.920, 0.300, 0.280),    // #EB4D47
            },
            Self::Light => ThemeTokens {
                bg_root: Color::from_rgb(0.953, 0.953, 0.961),       // #F3F3F5
                bg_header: Color::from_rgb(0.980, 0.980, 0.988),     // #FAFAFC
                bg_sidebar: Color::from_rgb(0.925, 0.925, 0.937),    // #ECECEF
                bg_surface: Color::from_rgb(1.000, 1.000, 1.000),    // #FFFFFF
                bg_elevated: Color::from_rgb(0.894, 0.894, 0.910),   // #E4E4E8
                border: Color::from_rgb(0.835, 0.835, 0.855),        // #D5D5DA
                border_strong: Color::from_rgb(0.660, 0.660, 0.700), // #A8A8B3
                text_primary: Color::from_rgb(0.047, 0.047, 0.055),  // #0C0C0E
                text_muted: Color::from_rgb(0.400, 0.400, 0.440),    // #666670
                accent_bg: Color::from_rgb(0.055, 0.055, 0.063),     // #0E0E10
                accent_fg: Color::from_rgb(0.980, 0.980, 0.988),     // #FAFAFC
                chart_fill: Color::from_rgba(0.05, 0.05, 0.06, 0.10),
                status_ok: Color::from_rgb(0.086, 0.639, 0.290),     // #16A34A
                status_warn: Color::from_rgb(0.851, 0.467, 0.024),   // #D97706
                status_err: Color::from_rgb(0.863, 0.149, 0.149),    // #DC2626
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub bg_root: Color,
    pub bg_header: Color,
    pub bg_sidebar: Color,
    pub bg_surface: Color,
    pub bg_elevated: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent_bg: Color,
    pub accent_fg: Color,
    pub chart_fill: Color,
    pub status_ok: Color,
    pub status_warn: Color,
    pub status_err: Color,
}

pub fn app_root_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(Background::Color(t.bg_root)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border_strong,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn headerbar_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(Background::Color(t.bg_header)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn sidebar_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(Background::Color(t.bg_sidebar)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn card_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(Background::Color(t.bg_surface)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn segmented_group_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(Background::Color(t.bg_root)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

pub fn pill_badge_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(Background::Color(t.bg_elevated)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border_strong,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

pub fn nav_button_style(mode: AppThemeMode, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = mode.tokens();
    move |_, status| {
        if active {
            button::Style {
                background: Some(Background::Color(t.accent_bg)),
                text_color: t.accent_fg,
                border: Border {
                    color: t.accent_bg,
                    width: 1.0,
                    radius: 7.0.into(),
                },
                ..Default::default()
            }
        } else {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => Some(Background::Color(t.bg_elevated)),
                _ => None,
            };
            button::Style {
                background: bg,
                text_color: t.text_primary,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 1.0,
                    radius: 7.0.into(),
                },
                ..Default::default()
            }
        }
    }
}

pub fn primary_button_style(mode: AppThemeMode) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = mode.tokens();
    move |_, status| {
        let (bg, border_c) = match status {
            button::Status::Disabled => (t.bg_elevated, t.border),
            button::Status::Hovered => (t.border_strong, t.border_strong),
            _ => (t.accent_bg, t.accent_bg),
        };
        let fg = match status {
            button::Status::Disabled => t.text_muted,
            button::Status::Hovered => t.text_primary,
            _ => t.accent_fg,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border_c,
                width: 1.0,
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn secondary_button_style(mode: AppThemeMode) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = mode.tokens();
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => t.bg_elevated,
            _ => t.bg_surface,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: t.text_primary,
            border: Border {
                color: t.border_strong,
                width: 1.0,
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn window_control_style(mode: AppThemeMode, is_close: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = mode.tokens();
    move |_, status| {
        let (bg, fg) = match status {
            button::Status::Hovered | button::Status::Pressed if is_close => (Some(Background::Color(t.status_err)), Color::WHITE),
            button::Status::Hovered | button::Status::Pressed => (Some(Background::Color(t.bg_elevated)), t.text_primary),
            _ => (None, t.text_muted),
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                radius: 5.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

pub fn danger_button_style(mode: AppThemeMode) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = mode.tokens();
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => t.status_err,
            _ => t.bg_surface,
        };
        let fg = match status {
            button::Status::Hovered | button::Status::Pressed => Color::WHITE,
            _ => t.status_err,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: t.status_err,
                width: 1.0,
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn slider_style(mode: AppThemeMode) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    let t = mode.tokens();
    move |_, status| {
        let handle_bg = match status {
            slider::Status::Hovered | slider::Status::Dragged => t.accent_bg,
            _ => t.text_primary,
        };
        slider::Style {
            rail: slider::Rail {
                backgrounds: (Background::Color(t.accent_bg), Background::Color(t.border)),
                width: 4.0,
                border: Border {
                    radius: 2.0.into(),
                    ..Default::default()
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 7.0 },
                background: Background::Color(handle_bg),
                border_width: 2.0,
                border_color: t.bg_surface,
            },
        }
    }
}

pub fn toggler_style(mode: AppThemeMode) -> impl Fn(&Theme, toggler::Status) -> toggler::Style {
    let t = mode.tokens();
    move |_, status| {
        let is_on = matches!(
            status,
            toggler::Status::Active { is_toggled: true }
                | toggler::Status::Hovered { is_toggled: true }
        );
        toggler::Style {
            background: if is_on { t.accent_bg } else { t.bg_elevated },
            background_border_width: 1.0,
            background_border_color: if is_on { t.accent_bg } else { t.border_strong },
            foreground: if is_on { t.accent_fg } else { t.text_muted },
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
        }
    }
}

pub fn progress_bar_style(mode: AppThemeMode) -> impl Fn(&Theme) -> progress_bar::Style {
    let t = mode.tokens();
    move |_| progress_bar::Style {
        background: Background::Color(t.bg_elevated),
        bar: Background::Color(t.accent_bg),
        border: Border {
            radius: 3.0.into(),
            ..Default::default()
        },
    }
}

pub fn rule_style(mode: AppThemeMode) -> impl Fn(&Theme) -> rule::Style {
    let t = mode.tokens();
    move |_| rule::Style {
        color: t.border,
        width: 1,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
    }
}

#[allow(dead_code)]
pub fn checkbox_style(mode: AppThemeMode) -> impl Fn(&Theme, checkbox::Status) -> checkbox::Style {
    let t = mode.tokens();
    move |_, status| {
        let is_checked = matches!(
            status,
            checkbox::Status::Active { is_checked: true }
                | checkbox::Status::Hovered { is_checked: true }
        );
        checkbox::Style {
            background: Background::Color(if is_checked { t.accent_bg } else { t.bg_surface }),
            icon_color: t.accent_fg,
            border: Border {
                color: if is_checked { t.accent_bg } else { t.border_strong },
                width: 1.0,
                radius: 4.0.into(),
            },
            text_color: Some(t.text_primary),
        }
    }
}

pub fn text_input_style(mode: AppThemeMode) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    let t = mode.tokens();
    move |_, status| {
        let border_c = match status {
            text_input::Status::Focused => t.accent_bg,
            text_input::Status::Hovered => t.border_strong,
            _ => t.border,
        };
        text_input::Style {
            background: Background::Color(t.bg_root),
            border: Border {
                color: border_c,
                width: 1.0,
                radius: 7.0.into(),
            },
            icon: t.text_muted,
            placeholder: t.text_muted,
            value: t.text_primary,
            selection: t.border_strong,
        }
    }
}
