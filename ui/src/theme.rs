use iced::widget::{button, checkbox, container, slider, text_input};
use iced::{Background, Border, Color, Theme};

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
            Self::Dark => "Tema: Escuro",
            Self::Light => "Tema: Claro",
        }
    }

    pub fn tokens(self) -> ThemeTokens {
        match self {
            Self::Dark => ThemeTokens {
                bg_root: Color::from_rgb(0.039, 0.039, 0.043),       // #0A0A0B
                bg_sidebar: Color::from_rgb(0.063, 0.063, 0.071),    // #101012
                bg_surface: Color::from_rgb(0.086, 0.086, 0.094),    // #161618
                bg_elevated: Color::from_rgb(0.133, 0.133, 0.145),   // #222225
                border: Color::from_rgb(0.173, 0.173, 0.188),        // #2C2C30
                border_strong: Color::from_rgb(0.280, 0.280, 0.300), // #47474D
                text_primary: Color::from_rgb(0.965, 0.965, 0.973),  // #F6F6F8
                text_muted: Color::from_rgb(0.560, 0.560, 0.590),    // #8F8F96
                accent_bg: Color::from_rgb(0.965, 0.965, 0.973),     // #F6F6F8 (Branco puro)
                accent_fg: Color::from_rgb(0.039, 0.039, 0.043),     // #0A0A0B (Preto puro)
                status_ok: Color::from_rgb(0.180, 0.800, 0.443),     // #2ECC71
                status_warn: Color::from_rgb(0.953, 0.612, 0.071),   // #F39C12
                status_err: Color::from_rgb(0.906, 0.298, 0.235),    // #E74C3C
            },
            Self::Light => ThemeTokens {
                bg_root: Color::from_rgb(0.957, 0.957, 0.965),       // #F4F4F6
                bg_sidebar: Color::from_rgb(0.922, 0.922, 0.933),    // #EBEBEE
                bg_surface: Color::from_rgb(1.000, 1.000, 1.000),    // #FFFFFF
                bg_elevated: Color::from_rgb(0.890, 0.890, 0.906),   // #E3E3E7
                border: Color::from_rgb(0.820, 0.820, 0.843),        // #D1D1D7
                border_strong: Color::from_rgb(0.650, 0.650, 0.680), // #A6A6AD
                text_primary: Color::from_rgb(0.055, 0.055, 0.063),  // #0E0E10
                text_muted: Color::from_rgb(0.380, 0.380, 0.410),    // #616169
                accent_bg: Color::from_rgb(0.067, 0.067, 0.075),     // #111113 (Preto puro)
                accent_fg: Color::from_rgb(0.980, 0.980, 0.985),     // #FAFAFB (Branco puro)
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
    pub bg_sidebar: Color,
    pub bg_surface: Color,
    pub bg_elevated: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text_primary: Color,
    pub text_muted: Color,
    pub accent_bg: Color,
    pub accent_fg: Color,
    pub status_ok: Color,
    pub status_warn: Color,
    pub status_err: Color,
}

pub fn app_root_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(Background::Color(t.bg_root)),
        text_color: Some(t.text_primary),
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
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

pub fn tile_style(mode: AppThemeMode) -> impl Fn(&Theme) -> container::Style {
    let t = mode.tokens();
    move |_| container::Style {
        background: Some(Background::Color(t.bg_surface)),
        text_color: Some(t.text_primary),
        border: Border {
            color: t.border,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..Default::default()
    }
}

/// Botão de navegação lateral estilo Linux (flat quando inativo, sólido P&B quando ativo).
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
                    radius: 5.0.into(),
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
                    radius: 5.0.into(),
                },
                ..Default::default()
            }
        }
    }
}

/// Botão primário monocromático (Branco/Preto invertido de alto contraste).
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
                radius: 5.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Botão secundário com borda sutil 1px.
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
                radius: 5.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Botão de ação crítica / Reset Stock.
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
                radius: 5.0.into(),
            },
            ..Default::default()
        }
    }
}

/// Slider monocromático fino estilo Linux/Adwaita.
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
                border_width: 1.5,
                border_color: t.bg_surface,
            },
        }
    }
}

/// Checkbox monocromático.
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

/// Input de texto monocromático.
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
                radius: 5.0.into(),
            },
            icon: t.text_muted,
            placeholder: t.text_muted,
            value: t.text_primary,
            selection: t.border_strong,
        }
    }
}
