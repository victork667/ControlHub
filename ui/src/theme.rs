use std::f32::consts::FRAC_PI_4;

use iced::font::{Family, Weight};
use iced::gradient::Linear;
use iced::widget::{button, checkbox, container, progress_bar, rule, slider, text_input, toggler};
use iced::{Background, Border, Color, Font, Gradient, Radians, Shadow, Theme, Vector};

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

    pub fn load_persisted() -> Self {
        let Some(path) = prefs_path() else {
            return Self::Dark;
        };
        match std::fs::read_to_string(path) {
            Ok(s) if s.trim() == "light" => Self::Light,
            _ => Self::Dark,
        }
    }

    pub fn persist(self) {
        if let Some(path) = prefs_path() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let val = match self {
                Self::Dark => "dark",
                Self::Light => "light",
            };
            let _ = std::fs::write(path, val);
        }
    }

    pub fn tokens(self) -> ThemeTokens {
        match self {
            Self::Dark => ThemeTokens {
                bg_root_top: Color::from_rgb(0.024, 0.024, 0.028),      // #060607
                bg_root_bottom: Color::from_rgb(0.055, 0.055, 0.067),   // #0E0E11
                bg_header_a: Color::from_rgb(0.043, 0.043, 0.051),      // #0B0B0D
                bg_header_b: Color::from_rgb(0.078, 0.078, 0.090),      // #141417
                bg_sidebar_top: Color::from_rgb(0.051, 0.051, 0.059),   // #0D0D0F
                bg_sidebar_bot: Color::from_rgb(0.028, 0.028, 0.033),   // #070708
                bg_surface_a: Color::from_rgb(0.102, 0.102, 0.118),     // #1A1A1E
                bg_surface_b: Color::from_rgb(0.059, 0.059, 0.067),     // #0F0F11
                bg_hero_a: Color::from_rgb(0.133, 0.133, 0.153),        // #222227
                bg_hero_b: Color::from_rgb(0.067, 0.067, 0.078),        // #111114
                bg_surface: Color::from_rgb(0.075, 0.075, 0.086),       // #131316
                bg_elevated: Color::from_rgb(0.145, 0.145, 0.165),      // #25252A
                border: Color::from_rgb(0.165, 0.165, 0.188),           // #2A2A30
                border_strong: Color::from_rgb(0.290, 0.290, 0.325),    // #4A4A53
                text_primary: Color::from_rgb(0.973, 0.973, 0.984),     // #F8F8FB
                text_muted: Color::from_rgb(0.550, 0.550, 0.595),       // #8C8C98
                accent_bg: Color::from_rgb(0.973, 0.973, 0.984),        // #F8F8FB
                accent_bg_dim: Color::from_rgb(0.780, 0.780, 0.820),    // #C7C7D1
                accent_fg: Color::from_rgb(0.031, 0.031, 0.035),        // #080809
                chart_grad_top: Color::from_rgba(1.0, 1.0, 1.0, 0.28),
                chart_grad_bot: Color::from_rgba(1.0, 1.0, 1.0, 0.01),
                shadow_color: Color::from_rgba(0.0, 0.0, 0.0, 0.45),
                status_ok: Color::from_rgb(0.180, 0.800, 0.443),        // #2ECC71
                status_warn: Color::from_rgb(0.953, 0.612, 0.071),      // #F39C12
                status_err: Color::from_rgb(0.920, 0.300, 0.280),       // #EB4D47
            },
            Self::Light => ThemeTokens {
                bg_root_top: Color::from_rgb(0.929, 0.929, 0.945),      // #EDEDF1
                bg_root_bottom: Color::from_rgb(0.976, 0.976, 0.984),   // #F9F9FB
                bg_header_a: Color::from_rgb(0.992, 0.992, 0.996),      // #FDFDFE
                bg_header_b: Color::from_rgb(0.945, 0.945, 0.961),      // #F1F1F5
                bg_sidebar_top: Color::from_rgb(0.949, 0.949, 0.961),   // #F2F2F5
                bg_sidebar_bot: Color::from_rgb(0.898, 0.898, 0.918),   // #E5E5EA
                bg_surface_a: Color::from_rgb(1.000, 1.000, 1.000),     // #FFFFFF
                bg_surface_b: Color::from_rgb(0.957, 0.957, 0.969),     // #F4F4F7
                bg_hero_a: Color::from_rgb(1.000, 1.000, 1.000),        // #FFFFFF
                bg_hero_b: Color::from_rgb(0.933, 0.933, 0.953),        // #EEEEF3
                bg_surface: Color::from_rgb(1.000, 1.000, 1.000),       // #FFFFFF
                bg_elevated: Color::from_rgb(0.890, 0.890, 0.914),      // #E3E3E9
                border: Color::from_rgb(0.824, 0.824, 0.851),           // #D2D2D9
                border_strong: Color::from_rgb(0.650, 0.650, 0.695),    // #A6A6B1
                text_primary: Color::from_rgb(0.047, 0.047, 0.055),     // #0C0C0E
                text_muted: Color::from_rgb(0.410, 0.410, 0.455),       // #686874
                accent_bg: Color::from_rgb(0.055, 0.055, 0.063),        // #0E0E10
                accent_bg_dim: Color::from_rgb(0.220, 0.220, 0.245),    // #38383E
                accent_fg: Color::from_rgb(0.980, 0.980, 0.988),        // #FAFAFC
                chart_grad_top: Color::from_rgba(0.05, 0.05, 0.06, 0.24),
                chart_grad_bot: Color::from_rgba(0.05, 0.05, 0.06, 0.01),
                shadow_color: Color::from_rgba(0.0, 0.0, 0.0, 0.08),
                status_ok: Color::from_rgb(0.086, 0.639, 0.290),        // #16A34A
                status_warn: Color::from_rgb(0.851, 0.467, 0.024),      // #D97706
                status_err: Color::from_rgb(0.863, 0.149, 0.149),       // #DC2626
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub bg_root_top: Color,
    pub bg_root_bottom: Color,
    pub bg_header_a: Color,
    pub bg_header_b: Color,
    pub bg_sidebar_top: Color,
    pub bg_sidebar_bot: Color,
    pub bg_surface_a: Color,
    pub bg_surface_b: Color,
    pub bg_hero_a: Color,
    pub bg_hero_b: Color,
    pub bg_surface: Color,
    pub bg_elevated: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent_bg: Color,
    pub accent_bg_dim: Color,
    pub accent_fg: Color,
    pub chart_grad_top: Color,
    pub chart_grad_bot: Color,
    pub shadow_color: Color,
    pub status_ok: Color,
    pub status_warn: Color,
    pub status_err: Color,
}

fn prefs_path() -> Option<std::path::PathBuf> {
    std::env::var("LOCALAPPDATA")
        .ok()
        .map(|d| std::path::PathBuf::from(d).join("ControlHub").join("theme.pref"))
}

pub fn status_dot_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(color)),
        border: Border {
            radius: 4.0.into(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn linear_bg(angle_rad: f32, a: Color, b: Color) -> Background {
    Background::Gradient(Gradient::Linear(
        Linear::new(Radians(angle_rad)).add_stop(0.0, a).add_stop(1.0, b),
    ))
}

pub fn app_root_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(linear_bg(FRAC_PI_4 * 3.0, t.bg_root_top, t.bg_root_bottom)),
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
        background: Some(linear_bg(FRAC_PI_4 * 2.0, t.bg_header_a, t.bg_header_b)),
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
        background: Some(linear_bg(std::f32::consts::PI, t.bg_sidebar_top, t.bg_sidebar_bot)),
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
        background: Some(linear_bg(FRAC_PI_4 * 3.0, t.bg_surface_a, t.bg_surface_b)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: t.shadow_color,
            offset: Vector::new(0.0, 4.0),
            blur_radius: 14.0,
        },
    }
}

pub fn hero_card_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(linear_bg(FRAC_PI_4 * 3.0, t.bg_hero_a, t.bg_hero_b)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border_strong,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: t.shadow_color,
            offset: Vector::new(0.0, 6.0),
            blur_radius: 16.0,
        },
    }
}

pub fn segmented_group_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(Background::Color(t.bg_root_top)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    }
}

pub fn pill_badge_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(linear_bg(FRAC_PI_4 * 3.0, t.bg_elevated, t.bg_surface_b)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border_strong,
            width: 1.0,
            radius: 7.0.into(),
        },
        ..Default::default()
    }
}

pub fn logo_badge_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(linear_bg(FRAC_PI_4 * 3.0, t.accent_bg, t.accent_bg_dim)),
        text_color: Some(t.accent_fg),
        border: Border {
            color: t.accent_bg,
            width: 1.0,
            radius: 7.0.into(),
        },
        shadow: Shadow {
            color: t.shadow_color,
            offset: Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
    }
}

pub fn nav_button_style(
    mode: AppThemeMode,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = mode.tokens();
    move |_, status| {
        if active {
            button::Style {
                background: Some(linear_bg(FRAC_PI_4 * 2.0, t.accent_bg, t.accent_bg_dim)),
                text_color: t.accent_fg,
                border: Border {
                    color: t.accent_bg,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                shadow: Shadow {
                    color: t.shadow_color,
                    offset: Vector::new(0.0, 2.0),
                    blur_radius: 8.0,
                },
            }
        } else {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(linear_bg(FRAC_PI_4 * 2.0, t.bg_elevated, t.bg_surface))
                }
                _ => None,
            };
            button::Style {
                background: bg,
                text_color: t.text_primary,
                border: Border {
                    color: Color::TRANSPARENT,
                    width: 1.0,
                    radius: 8.0.into(),
                },
                ..Default::default()
            }
        }
    }
}

pub fn primary_button_style(mode: AppThemeMode) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = mode.tokens();
    move |_, status| match status {
        button::Status::Disabled => button::Style {
            background: Some(Background::Color(t.bg_elevated)),
            text_color: t.text_muted,
            border: Border {
                color: t.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        },
        button::Status::Hovered | button::Status::Pressed => button::Style {
            background: Some(linear_bg(FRAC_PI_4 * 2.0, t.accent_bg_dim, t.accent_bg)),
            text_color: t.accent_fg,
            border: Border {
                color: t.accent_bg,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow {
                color: t.shadow_color,
                offset: Vector::new(0.0, 3.0),
                blur_radius: 10.0,
            },
        },
        _ => button::Style {
            background: Some(linear_bg(FRAC_PI_4 * 2.0, t.accent_bg, t.accent_bg_dim)),
            text_color: t.accent_fg,
            border: Border {
                color: t.accent_bg,
                width: 1.0,
                radius: 8.0.into(),
            },
            shadow: Shadow {
                color: t.shadow_color,
                offset: Vector::new(0.0, 2.0),
                blur_radius: 8.0,
            },
        },
    }
}

pub fn secondary_button_style(
    mode: AppThemeMode,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = mode.tokens();
    move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => {
                linear_bg(FRAC_PI_4 * 3.0, t.bg_elevated, t.bg_surface)
            }
            _ => linear_bg(FRAC_PI_4 * 3.0, t.bg_surface_a, t.bg_surface_b),
        };
        button::Style {
            background: Some(bg),
            text_color: t.text_primary,
            border: Border {
                color: t.border_strong,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn window_control_style(
    mode: AppThemeMode,
    is_close: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let t = mode.tokens();
    move |_, status| {
        let (bg, fg) = match status {
            button::Status::Hovered | button::Status::Pressed if is_close => {
                (Some(Background::Color(t.status_err)), Color::WHITE)
            }
            button::Status::Hovered | button::Status::Pressed => {
                (Some(Background::Color(t.bg_elevated)), t.text_primary)
            }
            _ => (None, t.text_muted),
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                radius: 6.0.into(),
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
            button::Status::Hovered | button::Status::Pressed => Background::Color(t.status_err),
            _ => linear_bg(FRAC_PI_4 * 3.0, t.bg_surface_a, t.bg_surface_b),
        };
        let fg = match status {
            button::Status::Hovered | button::Status::Pressed => Color::WHITE,
            _ => t.status_err,
        };
        button::Style {
            background: Some(bg),
            text_color: fg,
            border: Border {
                color: t.status_err,
                width: 1.0,
                radius: 8.0.into(),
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
                backgrounds: (
                    linear_bg(FRAC_PI_4 * 2.0, t.accent_bg_dim, t.accent_bg),
                    Background::Color(t.border),
                ),
                width: 5.0,
                border: Border {
                    radius: 3.0.into(),
                    ..Default::default()
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 7.5 },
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
        background: Background::Color(t.bg_root_top),
        bar: linear_bg(FRAC_PI_4 * 2.0, t.accent_bg_dim, t.accent_bg),
        border: Border {
            color: t.border,
            width: 0.5,
            radius: 3.0.into(),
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

pub fn text_input_style(
    mode: AppThemeMode,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    let t = mode.tokens();
    move |_, status| {
        let border_c = match status {
            text_input::Status::Focused => t.accent_bg,
            text_input::Status::Hovered => t.border_strong,
            _ => t.border,
        };
        text_input::Style {
            background: Background::Color(t.bg_root_top),
            border: Border {
                color: border_c,
                width: 1.0,
                radius: 8.0.into(),
            },
            icon: t.text_muted,
            placeholder: t.text_muted,
            value: t.text_primary,
            selection: t.border_strong,
        }
    }
}
