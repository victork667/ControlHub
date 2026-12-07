use iced::widget::{
    button, canvas, column, container, horizontal_space, row, rule, scrollable, slider, text,
    toggler,
};
use iced::{Alignment, Element, Length};
use shared_types::{DeviceInfo, DeviceKind, FanCurvePoint};

use crate::app::Message;
use crate::theme::{
    card_style, danger_button_style, pill_badge_style, primary_button_style, rule_style,
    secondary_button_style, slider_style, toggler_style, AppThemeMode, FONT_MONO,
    FONT_MONO_BOLD, FONT_UI_SEMIBOLD,
};
use crate::widgets::fan_curve_canvas;

pub struct OverclockGpuState {
    pub core_offset_mhz: i16,
    pub mem_offset_mhz: i16,
    pub power_limit_pct: u8,
    pub temp_limit_c: u8,
    pub zero_rpm: bool,
    pub fan_points: Vec<FanCurvePoint>,
    pub fan_cache: canvas::Cache,
    pub feedback: Option<String>,
}

impl Default for OverclockGpuState {
    fn default() -> Self {
        Self {
            core_offset_mhz: 0,
            mem_offset_mhz: 0,
            power_limit_pct: 100,
            temp_limit_c: 83,
            zero_rpm: true,
            fan_points: vec![
                FanCurvePoint { temp_c: 40, duty_percent: 0 },
                FanCurvePoint { temp_c: 55, duty_percent: 40 },
                FanCurvePoint { temp_c: 70, duty_percent: 65 },
                FanCurvePoint { temp_c: 85, duty_percent: 90 },
            ],
            fan_cache: canvas::Cache::default(),
            feedback: None,
        }
    }
}

pub fn view<'a>(
    state: &'a OverclockGpuState,
    devices: &'a [DeviceInfo],
    live_temp_c: Option<f32>,
    watchdog_pending: bool,
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    let gpu = devices.iter().find(|d| d.kind == DeviceKind::Gpu);
    let gpu_name = gpu
        .map(|g| g.display_name.as_str())
        .unwrap_or("Nenhuma GPU dedicada detectada");

    let mut apply_btn = button(text("Aplicar Overclock GPU").size(13).font(FONT_UI_SEMIBOLD))
        .padding([10, 18])
        .style(primary_button_style(mode));
    if !watchdog_pending && gpu.is_some() {
        apply_btn = apply_btn.on_press(Message::ApplyGpuOc);
    }

    let controls_col = container(
        column![
            row![
                text("GPU ALVO").size(11).font(FONT_MONO).color(t.text_muted),
                horizontal_space(),
                container(text(gpu_name).size(12).font(FONT_MONO_BOLD))
                    .padding([4, 10])
                    .style(pill_badge_style(mode)),
            ]
            .align_y(Alignment::Center),
            rule::Rule::horizontal(1).style(rule_style(mode)),
            slider_row(
                "Core Clock Offset",
                format!("{:+} MHz", state.core_offset_mhz),
                slider(-500..=400, state.core_offset_mhz, Message::SetGpuCoreOffset)
                    .step(15i16)
                    .style(slider_style(mode)),
                mode,
            ),
            slider_row(
                "Memory Clock Offset",
                format!("{:+} MHz", state.mem_offset_mhz),
                slider(-1000..=2000, state.mem_offset_mhz, Message::SetGpuMemOffset)
                    .step(50i16)
                    .style(slider_style(mode)),
                mode,
            ),
            slider_row(
                "Power Limit",
                format!("{}%", state.power_limit_pct),
                slider(50..=133, state.power_limit_pct, Message::SetGpuPowerLimit)
                    .step(1u8)
                    .style(slider_style(mode)),
                mode,
            ),
            slider_row(
                "Limite Térmico",
                format!("{} °C", state.temp_limit_c),
                slider(60..=92, state.temp_limit_c, Message::SetGpuTempLimit)
                    .step(1u8)
                    .style(slider_style(mode)),
                mode,
            ),
            rule::Rule::horizontal(1).style(rule_style(mode)),
            row![
                column![
                    text("Zero RPM (< 50°C)").size(13).font(FONT_UI_SEMIBOLD),
                    text("Mantém ventoinhas paradas em carga leve").size(11).color(t.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                toggler(state.zero_rpm)
                    .size(18)
                    .style(toggler_style(mode))
                    .on_toggle(Message::ToggleGpuZeroRpm),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(14),
    )
    .padding(20)
    .width(Length::FillPortion(1))
    .style(card_style(mode));

    let presets_row = row![
        text("CURVA DE FAN").size(11).font(FONT_MONO).color(t.text_muted),
        horizontal_space(),
        fan_preset_btn(
            "Silencioso",
            vec![
                FanCurvePoint { temp_c: 45, duty_percent: 0 },
                FanCurvePoint { temp_c: 62, duty_percent: 35 },
                FanCurvePoint { temp_c: 76, duty_percent: 60 },
                FanCurvePoint { temp_c: 86, duty_percent: 80 },
            ],
            mode,
        ),
        fan_preset_btn(
            "Balanceado",
            vec![
                FanCurvePoint { temp_c: 40, duty_percent: 0 },
                FanCurvePoint { temp_c: 55, duty_percent: 40 },
                FanCurvePoint { temp_c: 70, duty_percent: 65 },
                FanCurvePoint { temp_c: 85, duty_percent: 90 },
            ],
            mode,
        ),
        fan_preset_btn(
            "Turbo",
            vec![
                FanCurvePoint { temp_c: 35, duty_percent: 35 },
                FanCurvePoint { temp_c: 50, duty_percent: 60 },
                FanCurvePoint { temp_c: 68, duty_percent: 85 },
                FanCurvePoint { temp_c: 82, duty_percent: 100 },
            ],
            mode,
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let curve_col = container(
        column![
            presets_row,
            rule::Rule::horizontal(1).style(rule_style(mode)),
            fan_curve_canvas::view(&state.fan_points, live_temp_c, &state.fan_cache, mode),
            text("Arraste os pontos • Regra RN-01: mínimo 70% a partir de 85°C.")
                .size(11)
                .font(FONT_MONO)
                .color(t.text_muted),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::FillPortion(1))
    .style(card_style(mode));

    let footer = row![
        button(text("Reset Stock (Pânico)").size(13).font(FONT_UI_SEMIBOLD))
            .padding([10, 16])
            .style(danger_button_style(mode))
            .on_press(Message::PanicResetAll),
        horizontal_space(),
        apply_btn,
    ]
    .align_y(Alignment::Center);

    let mut root = column![row![controls_col, curve_col].spacing(14), footer].spacing(16);
    if let Some(msg) = &state.feedback {
        root = root.push(
            container(text(msg).size(13).font(FONT_MONO).color(t.status_ok))
                .padding([10, 14])
                .width(Length::Fill)
                .style(card_style(mode)),
        );
    }
    scrollable(root).height(Length::Fill).into()
}

fn slider_row<'a>(
    label: &'a str,
    value_str: String,
    widget: impl Into<Element<'a, Message>>,
    mode: AppThemeMode,
) -> Element<'a, Message> {
    column![
        row![
            text(label).size(13).font(FONT_UI_SEMIBOLD),
            horizontal_space(),
            container(text(value_str).size(12).font(FONT_MONO_BOLD))
                .padding([3, 8])
                .style(pill_badge_style(mode)),
        ]
        .align_y(Alignment::Center),
        widget.into(),
    ]
    .spacing(6)
    .into()
}

fn fan_preset_btn(
    label: &'static str,
    points: Vec<FanCurvePoint>,
    mode: AppThemeMode,
) -> Element<'static, Message> {
    button(text(label).size(11))
        .padding([4, 10])
        .style(secondary_button_style(mode))
        .on_press(Message::ApplyFanCurvePreset(points))
        .into()
}
