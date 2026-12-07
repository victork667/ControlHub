use iced::widget::{
    button, canvas, checkbox, column, container, horizontal_space, row, scrollable, slider, text,
};
use iced::{Alignment, Element, Length};
use shared_types::{DeviceInfo, DeviceKind, FanCurvePoint};

use crate::app::Message;
use crate::theme::{
    card_style, checkbox_style, danger_button_style, primary_button_style, slider_style,
    AppThemeMode,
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

    let mut apply_btn = button(text("Aplicar Overclock GPU").size(13))
        .padding([9, 18])
        .style(primary_button_style(mode));
    if !watchdog_pending && gpu.is_some() {
        apply_btn = apply_btn.on_press(Message::ApplyGpuOc);
    }

    let controls = container(
        column![
            text(format!("GPU Alvo: {gpu_name}")).size(15),
            row![
                text(format!("Core Clock Offset: {:+} MHz", state.core_offset_mhz)).size(14).width(220),
                slider(-500..=400, state.core_offset_mhz, Message::SetGpuCoreOffset)
                    .step(15i16)
                    .style(slider_style(mode)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text(format!("Memory Clock Offset: {:+} MHz", state.mem_offset_mhz)).size(14).width(220),
                slider(-1000..=2000, state.mem_offset_mhz, Message::SetGpuMemOffset)
                    .step(50i16)
                    .style(slider_style(mode)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text(format!("Power Limit: {}%", state.power_limit_pct)).size(14).width(220),
                slider(50..=133, state.power_limit_pct, Message::SetGpuPowerLimit)
                    .step(1u8)
                    .style(slider_style(mode)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                text(format!("Temp Limit: {} °C", state.temp_limit_c)).size(14).width(220),
                slider(60..=92, state.temp_limit_c, Message::SetGpuTempLimit)
                    .step(1u8)
                    .style(slider_style(mode)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            checkbox("Zero RPM abaixo de 50°C", state.zero_rpm)
                .style(checkbox_style(mode))
                .on_toggle(Message::ToggleGpuZeroRpm),
        ]
        .spacing(14),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style(mode));

    let curve_card = container(
        column![
            text("Curva de Ventoinha GPU (arraste os pontos)").size(15),
            text("Regra térmica (RN-01): temperaturas crescentes e mínimo 70% a partir de 85°C.")
                .size(12)
                .color(t.text_muted),
            fan_curve_canvas::view(&state.fan_points, live_temp_c, &state.fan_cache, mode),
            row![
                button(text("Reset Stock").size(13))
                    .padding([9, 16])
                    .style(danger_button_style(mode))
                    .on_press(Message::PanicResetAll),
                horizontal_space(),
                apply_btn,
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style(mode));

    let mut root = column![controls, curve_card].spacing(16);
    if let Some(msg) = &state.feedback {
        root = root.push(text(msg).size(13).color(t.status_ok));
    }
    scrollable(root).height(Length::Fill).into()
}
