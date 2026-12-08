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
    pub feedback: Option<(String, bool)>,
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
    live_power_w: Option<f32>,
    service_elevated: bool,
    watchdog_pending: bool,
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    let gpu = devices.iter().find(|d| d.kind == DeviceKind::Gpu);
    let gpu_name = gpu
        .map(|g| g.display_name.as_str())
        .unwrap_or("Nenhuma GPU dedicada detectada");

    let cap_i16 = |key: &str, default: i16| -> i16 {
        gpu.and_then(|g| g.capabilities.get(key).and_then(|v| v.as_i64()))
            .map(|v| v as i16)
            .unwrap_or(default)
    };
    let cap_u8 = |key: &str, default: u8| -> u8 {
        gpu.and_then(|g| g.capabilities.get(key).and_then(|v| v.as_u64()))
            .map(|v| v as u8)
            .unwrap_or(default)
    };
    let supports_fan_control = gpu
        .and_then(|g| g.capabilities.get("supports_fan_control").and_then(|v| v.as_bool()))
        .unwrap_or(false);
    let default_power_w = gpu
        .and_then(|g| g.capabilities.get("default_power_w").and_then(|v| v.as_u64()))
        .unwrap_or(0);

    let core_min = cap_i16("core_offset_min_mhz", -500);
    let core_max = cap_i16("core_offset_max_mhz", 400).max(core_min + 15);
    let mem_min = cap_i16("mem_offset_min_mhz", -1000);
    let mem_max = cap_i16("mem_offset_max_mhz", 2000).max(mem_min + 50);
    let pwr_min = cap_u8("power_limit_min_pct", 50);
    let pwr_max = cap_u8("power_limit_max_pct", 125).max(pwr_min.saturating_add(1));
    let pwr_val = state.power_limit_pct.clamp(pwr_min, pwr_max);
    let temp_min = cap_u8("temp_limit_min_c", 60);
    let temp_max = cap_u8("temp_limit_max_c", 92).max(temp_min.saturating_add(1));

    let mut apply_btn = button(text("Aplicar Overclock GPU").size(13).font(FONT_UI_SEMIBOLD))
        .padding([10, 18])
        .style(primary_button_style(mode));
    if !watchdog_pending && gpu.is_some() {
        apply_btn = apply_btn.on_press(Message::ApplyGpuOc);
    }

    let power_badge = live_power_w
        .map(|w| format!("{w:.1} W"))
        .unwrap_or_else(|| "-- W".to_string());

    let mut controls_inner = column![
        row![
            text("GPU ALVO").size(11).font(FONT_MONO).color(t.text_muted),
            horizontal_space(),
            container(text(power_badge).size(11).font(FONT_MONO_BOLD))
                .padding([4, 8])
                .style(pill_badge_style(mode)),
            container(text(gpu_name).size(12).font(FONT_MONO_BOLD))
                .padding([4, 10])
                .style(pill_badge_style(mode)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        rule::Rule::horizontal(1).style(rule_style(mode)),
        slider_row(
            "Core Clock Offset",
            format!("{:+} MHz", state.core_offset_mhz),
            slider(core_min..=core_max, state.core_offset_mhz.clamp(core_min, core_max), Message::SetGpuCoreOffset)
                .step(15i16)
                .style(slider_style(mode)),
            mode,
        ),
        slider_row(
            "Memory Clock Offset",
            format!("{:+} MHz", state.mem_offset_mhz),
            slider(mem_min..=mem_max, state.mem_offset_mhz.clamp(mem_min, mem_max), Message::SetGpuMemOffset)
                .step(50i16)
                .style(slider_style(mode)),
            mode,
        ),
        slider_row(
            if default_power_w > 0 { "Power Limit (NVML)" } else { "Power Limit" },
            if default_power_w > 0 {
                let target_w = (default_power_w as f32) * (pwr_val as f32) / 100.0;
                format!("{pwr_val}% (~{target_w:.0} W)")
            } else {
                format!("{pwr_val}%")
            },
            slider(pwr_min..=pwr_max, pwr_val, Message::SetGpuPowerLimit)
                .step(1u8)
                .style(slider_style(mode)),
            mode,
        ),
        slider_row(
            "Limite Térmico",
            format!("{} °C", state.temp_limit_c),
            slider(temp_min..=temp_max, state.temp_limit_c.clamp(temp_min, temp_max), Message::SetGpuTempLimit)
                .step(1u8)
                .style(slider_style(mode)),
            mode,
        ),
        text("Escrita de clock/energia via NVML requer ControlHubService como Administrador no Windows.")
            .size(11)
            .color(t.text_muted),
    ]
    .spacing(14);

    if supports_fan_control {
        controls_inner = controls_inner
            .push(rule::Rule::horizontal(1).style(rule_style(mode)))
            .push(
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
            );
    }

    let controls_col = container(controls_inner)
        .padding(20)
        .width(Length::FillPortion(1))
        .style(card_style(mode));

    let curve_col = if supports_fan_control {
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

        container(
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
        .style(card_style(mode))
    } else {
        let temp_txt = live_temp_c
            .map(|c| format!("Temperatura atual da GPU: {c:.0} °C"))
            .unwrap_or_else(|| "Temperatura atual da GPU: -- °C".to_string());
        container(
            column![
                row![
                    text("CONTROLE DE VENTOINHA").size(11).font(FONT_MONO).color(t.text_muted),
                    horizontal_space(),
                    container(text("BIOS / EC").size(11).font(FONT_MONO_BOLD))
                        .padding([4, 10])
                        .style(pill_badge_style(mode)),
                ]
                .align_y(Alignment::Center),
                rule::Rule::horizontal(1).style(rule_style(mode)),
                text("Curva de ventoinha gerenciada pelo BIOS/EC do notebook (sem controle manual via software).")
                    .size(13)
                    .font(FONT_UI_SEMIBOLD),
                text("Em notebooks, o controlador embarcado (EC) controla as ventoinhas diretamente para proteção térmica e não expõe interface NVAPI de PWM.")
                    .size(12)
                    .color(t.text_muted),
                text(temp_txt).size(12).font(FONT_MONO).color(t.text_primary),
            ]
            .spacing(12),
        )
        .padding(20)
        .width(Length::FillPortion(1))
        .style(card_style(mode))
    };

    let footer = row![
        button(text("Reset Stock (Pânico)").size(13).font(FONT_UI_SEMIBOLD))
            .padding([10, 16])
            .style(danger_button_style(mode))
            .on_press(Message::PanicResetAll),
        horizontal_space(),
        apply_btn,
    ]
    .align_y(Alignment::Center);

    let mut root = column![].spacing(16);
    if !service_elevated {
        root = root.push(
            container(
                row![
                    column![
                        text("SERVIÇO SEM PRIVILÉGIO ADMINISTRATIVO — NVML GPU OC BLOQUEADO")
                            .size(12)
                            .font(FONT_MONO_BOLD)
                            .color(t.status_warn),
                        text("Leitura de temperatura/watts funciona normalmente, mas alterar Core/Memory Offset e Power Limit via NVML exige elevar o ControlHubService.")
                            .size(12)
                            .color(t.text_muted),
                    ]
                    .spacing(3),
                    horizontal_space(),
                    button(text("Elevar Serviço (UAC)").size(12).font(FONT_UI_SEMIBOLD))
                        .padding([8, 14])
                        .style(primary_button_style(mode))
                        .on_press(Message::ElevateServiceUac),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding(16)
            .width(Length::Fill)
            .style(card_style(mode)),
        );
    }
    root = root.push(row![controls_col, curve_col].spacing(14)).push(footer);
    if let Some((msg, is_err)) = &state.feedback {
        let color = if *is_err { t.status_err } else { t.status_ok };
        root = root.push(
            container(text(msg).size(13).font(FONT_MONO).color(color))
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
