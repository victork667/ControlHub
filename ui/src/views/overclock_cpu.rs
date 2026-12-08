use iced::widget::{
    button, column, container, horizontal_space, row, rule, scrollable, slider, text, toggler,
};
use iced::{Alignment, Element, Length};
use shared_types::{DeviceInfo, DeviceKind};

use crate::app::Message;
use crate::theme::{
    card_style, danger_button_style, nav_button_style, pill_badge_style, primary_button_style,
    rule_style, segmented_group_style, slider_style, toggler_style, AppThemeMode, FONT_MONO,
    FONT_MONO_BOLD, FONT_UI_SEMIBOLD,
};

pub struct OverclockCpuState {
    pub power_plan: String,
    pub max_processor_pct: u8,
    pub turbo_boost_enabled: bool,
    pub ppt_watts: u16,
    pub tdc_amps: u16,
    pub edc_amps: u16,
    pub boost_override_mhz: i16,
    pub pl1_watts: u16,
    pub pl2_watts: u16,
    pub core_voltage_offset_mv: i16,
    pub feedback: Option<(String, bool)>,
}

impl Default for OverclockCpuState {
    fn default() -> Self {
        Self {
            power_plan: "balanced".to_string(),
            max_processor_pct: 100,
            turbo_boost_enabled: true,
            ppt_watts: 120,
            tdc_amps: 85,
            edc_amps: 130,
            boost_override_mhz: 0,
            pl1_watts: 125,
            pl2_watts: 180,
            core_voltage_offset_mv: 0,
            feedback: None,
        }
    }
}

pub fn view<'a>(
    state: &'a OverclockCpuState,
    devices: &'a [DeviceInfo],
    live_cpu_temp_c: Option<f32>,
    service_elevated: bool,
    watchdog_pending: bool,
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    let cpu = devices.iter().find(|d| d.kind == DeviceKind::Cpu);
    let cpu_name = cpu
        .map(|c| c.display_name.as_str())
        .unwrap_or("CPU não detectada");
    let vendor = cpu
        .and_then(|c| c.capabilities.get("vendor").and_then(|v| v.as_str()))
        .unwrap_or("intel");
    let pawnio_ok = cpu
        .and_then(|c| c.capabilities.get("pawnio_available").and_then(|v| v.as_bool()))
        .unwrap_or(false);

    let mut root = column![].spacing(16);

    let plan_picker = container(
        row![
            plan_btn("Economia", "power_saver", &state.power_plan, mode),
            plan_btn("Equilibrado", "balanced", &state.power_plan, mode),
            plan_btn("Alto Desempenho", "high_performance", &state.power_plan, mode),
        ]
        .spacing(4),
    )
    .padding(4)
    .style(segmented_group_style(mode));

    let temp_badge = live_cpu_temp_c
        .map(|c| format!("{c:.0} °C"))
        .unwrap_or_else(|| "-- °C".to_string());

    let power_card = container(
        column![
            row![
                text("ENERGIA & TURBO BOOST (WINDOWS POWER API)")
                    .size(11)
                    .font(FONT_MONO)
                    .color(t.text_muted),
                horizontal_space(),
                container(text(temp_badge).size(11).font(FONT_MONO_BOLD))
                    .padding([4, 8])
                    .style(pill_badge_style(mode)),
                container(text(cpu_name).size(12).font(FONT_MONO_BOLD))
                    .padding([4, 10])
                    .style(pill_badge_style(mode)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            rule::Rule::horizontal(1).style(rule_style(mode)),
            row![
                text("Plano de Energia Ativo").size(13).font(FONT_UI_SEMIBOLD),
                horizontal_space(),
                plan_picker,
            ]
            .align_y(Alignment::Center),
            cpu_slider_row(
                "Estado Máximo do Processador",
                format!("{}%", state.max_processor_pct),
                slider(20..=100, state.max_processor_pct, Message::SetCpuMaxPct)
                    .step(5u8)
                    .style(slider_style(mode)),
                mode,
            ),
            row![
                column![
                    text("Turbo Boost do Processador").size(13).font(FONT_UI_SEMIBOLD),
                    text("Permite clocks acima da frequência base sob carga (desligue para reduzir aquecimento)")
                        .size(11)
                        .color(t.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                toggler(state.turbo_boost_enabled)
                    .size(18)
                    .style(toggler_style(mode))
                    .on_toggle(Message::ToggleCpuTurbo),
            ]
            .align_y(Alignment::Center),
            row![
                horizontal_space(),
                button(text("Aplicar Energia CPU").size(13).font(FONT_UI_SEMIBOLD))
                    .padding([10, 18])
                    .style(primary_button_style(mode))
                    .on_press(Message::ApplyCpuPower),
            ],
        ]
        .spacing(14),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style(mode));

    root = root.push(power_card);

    if !pawnio_ok {
        root = root.push(
            container(
                row![
                    column![
                        text("PAWNIO DRIVER NÃO DETECTADO — MODO SOMENTE LEITURA")
                            .size(12)
                            .font(FONT_MONO_BOLD)
                            .color(t.status_warn),
                        text("Para liberar ajustes de PBO2 / PL1-PL2 e temperatura via MSR com segurança no Windows 11 (HVCI ativo), instale PawnIO + módulos.")
                            .size(12)
                            .color(t.text_muted),
                    ]
                    .spacing(4),
                    horizontal_space(),
                    button(text("Instalar Ambiente (Admin)").size(12).font(FONT_UI_SEMIBOLD))
                        .padding([7, 13])
                        .style(primary_button_style(mode))
                        .on_press(Message::LaunchEnvironmentSetup),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .padding(16)
            .width(Length::Fill)
            .style(card_style(mode)),
        );
    } else if !service_elevated {
        root = root.push(
            container(
                row![
                    column![
                        text("PAWNIO ATIVO — ELEVAÇÃO UAC NECESSÁRIA PARA MSR")
                            .size(12)
                            .font(FONT_MONO_BOLD)
                            .color(t.status_warn),
                        text("O driver kernel PawnIO está instalado no Windows, mas abrir \\\\.\\PawnIO requer que ControlHubService rode como Administrador/SYSTEM.")
                            .size(12)
                            .color(t.text_muted),
                    ]
                    .spacing(4),
                    horizontal_space(),
                    button(text("Elevar Serviço (UAC)").size(12).font(FONT_UI_SEMIBOLD))
                        .padding([7, 13])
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

    let mut controls = column![
        row![
            text("OVERCLOCK AVANÇADO (PBO2 / MSR VIA PAWNIO)")
                .size(11)
                .font(FONT_MONO)
                .color(t.text_muted),
            horizontal_space(),
            container(
                text(if pawnio_ok && service_elevated {
                    "MSR ATIVO"
                } else if pawnio_ok {
                    "REQUER ADMIN"
                } else {
                    "SOMENTE LEITURA"
                })
                .size(11)
                .font(FONT_MONO_BOLD)
            )
            .padding([4, 10])
            .style(pill_badge_style(mode)),
        ]
        .align_y(Alignment::Center),
        rule::Rule::horizontal(1).style(rule_style(mode)),
    ]
    .spacing(14);

    if vendor == "amd" {
        controls = controls
            .push(cpu_slider_row(
                "PPT Limit (Package Power)",
                format!("{} W", state.ppt_watts),
                slider(35..=300, state.ppt_watts, Message::SetCpuPpt)
                    .step(5u16)
                    .style(slider_style(mode)),
                mode,
            ))
            .push(cpu_slider_row(
                "TDC Limit (Thermal Current)",
                format!("{} A", state.tdc_amps),
                slider(30..=250, state.tdc_amps, Message::SetCpuTdc)
                    .step(5u16)
                    .style(slider_style(mode)),
                mode,
            ))
            .push(cpu_slider_row(
                "EDC Limit (Electrical Peak)",
                format!("{} A", state.edc_amps),
                slider(40..=300, state.edc_amps, Message::SetCpuEdc)
                    .step(5u16)
                    .style(slider_style(mode)),
                mode,
            ))
            .push(cpu_slider_row(
                "PBO2 Boost Override",
                format!("{:+} MHz", state.boost_override_mhz),
                slider(-200..=200, state.boost_override_mhz, Message::SetCpuBoost)
                    .step(25i16)
                    .style(slider_style(mode)),
                mode,
            ));
    } else {
        controls = controls
            .push(cpu_slider_row(
                "PL1 (Long Duration Power Limit)",
                format!("{} W", state.pl1_watts),
                slider(35..=350, state.pl1_watts, Message::SetCpuPl1)
                    .step(5u16)
                    .style(slider_style(mode)),
                mode,
            ))
            .push(cpu_slider_row(
                "PL2 (Short Turbo Power Limit)",
                format!("{} W", state.pl2_watts),
                slider(35..=400, state.pl2_watts, Message::SetCpuPl2)
                    .step(5u16)
                    .style(slider_style(mode)),
                mode,
            ));
    }

    controls = controls.push(cpu_slider_row(
        "Core Voltage Offset (Undervolt / Overvolt)",
        format!("{:+} mV", state.core_voltage_offset_mv),
        slider(-150..=50, state.core_voltage_offset_mv, Message::SetCpuVcoreOffset)
            .step(5i16)
            .style(slider_style(mode)),
        mode,
    ));

    let mut apply_btn = button(text("Aplicar Overclock CPU").size(13).font(FONT_UI_SEMIBOLD))
        .padding([10, 18])
        .style(primary_button_style(mode));
    if !watchdog_pending && pawnio_ok && service_elevated {
        apply_btn = apply_btn.on_press(Message::ApplyCpuOc);
    }

    let footer = row![
        button(text("Reset Stock").size(13).font(FONT_UI_SEMIBOLD))
            .padding([10, 16])
            .style(danger_button_style(mode))
            .on_press(Message::PanicResetAll),
        horizontal_space(),
        apply_btn,
    ]
    .align_y(Alignment::Center);

    root = root
        .push(
            container(controls)
                .padding(20)
                .width(Length::Fill)
                .style(card_style(mode)),
        )
        .push(footer);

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

fn plan_btn<'a>(
    label: &'a str,
    plan_key: &'a str,
    current: &'a str,
    mode: AppThemeMode,
) -> Element<'a, Message> {
    button(text(label).size(12).font(FONT_UI_SEMIBOLD))
        .padding([6, 12])
        .style(nav_button_style(mode, plan_key == current))
        .on_press(Message::SetCpuPowerPlan(plan_key.to_string()))
        .into()
}

fn cpu_slider_row<'a>(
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
