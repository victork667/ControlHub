use iced::widget::{
    button, column, container, horizontal_space, row, scrollable, slider, text,
};
use iced::{Alignment, Element, Length};
use shared_types::{DeviceInfo, DeviceKind};

use crate::app::Message;
use crate::theme::{
    card_style, danger_button_style, primary_button_style, slider_style, AppThemeMode,
};

pub struct OverclockCpuState {
    pub ppt_watts: u16,
    pub tdc_amps: u16,
    pub edc_amps: u16,
    pub boost_override_mhz: i16,
    pub pl1_watts: u16,
    pub pl2_watts: u16,
    pub core_voltage_offset_mv: i16,
    pub feedback: Option<String>,
}

impl Default for OverclockCpuState {
    fn default() -> Self {
        Self {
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

    if !pawnio_ok {
        root = root.push(
            container(
                column![
                    text("Driver PawnIO não detectado — Modo Somente Leitura").size(15).color(t.status_warn),
                    text("Para alterar PBO2/PL1-PL2/tensão com segurança no Windows 11 (compatível com HVCI), instale o driver assinado PawnIO.")
                        .size(13)
                        .color(t.text_muted),
                ]
                .spacing(4),
            )
            .padding(16)
            .width(Length::Fill)
            .style(card_style(mode)),
        );
    }

    let mut controls = column![text(format!("Processador: {cpu_name}")).size(15)].spacing(14);

    if vendor == "amd" {
        controls = controls
            .push(
                row![
                    text(format!("PPT Limit: {} W", state.ppt_watts)).size(14).width(220),
                    slider(35..=300, state.ppt_watts, Message::SetCpuPpt)
                        .step(5u16)
                        .style(slider_style(mode)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .push(
                row![
                    text(format!("TDC Limit: {} A", state.tdc_amps)).size(14).width(220),
                    slider(30..=250, state.tdc_amps, Message::SetCpuTdc)
                        .step(5u16)
                        .style(slider_style(mode)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .push(
                row![
                    text(format!("EDC Limit: {} A", state.edc_amps)).size(14).width(220),
                    slider(40..=300, state.edc_amps, Message::SetCpuEdc)
                        .step(5u16)
                        .style(slider_style(mode)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .push(
                row![
                    text(format!("Boost Override: {:+} MHz", state.boost_override_mhz)).size(14).width(220),
                    slider(-200..=200, state.boost_override_mhz, Message::SetCpuBoost)
                        .step(25i16)
                        .style(slider_style(mode)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            );
    } else {
        controls = controls
            .push(
                row![
                    text(format!("PL1 (Sustained): {} W", state.pl1_watts)).size(14).width(220),
                    slider(35..=350, state.pl1_watts, Message::SetCpuPl1)
                        .step(5u16)
                        .style(slider_style(mode)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .push(
                row![
                    text(format!("PL2 (Turbo): {} W", state.pl2_watts)).size(14).width(220),
                    slider(35..=400, state.pl2_watts, Message::SetCpuPl2)
                        .step(5u16)
                        .style(slider_style(mode)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            );
    }

    controls = controls.push(
        row![
            text(format!("Core Voltage Offset: {:+} mV", state.core_voltage_offset_mv)).size(14).width(220),
            slider(-150..=50, state.core_voltage_offset_mv, Message::SetCpuVcoreOffset)
                .step(5i16)
                .style(slider_style(mode)),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    );

    let mut apply_btn = button(text("Aplicar Overclock CPU").size(13))
        .padding([9, 18])
        .style(primary_button_style(mode));
    if !watchdog_pending && pawnio_ok {
        apply_btn = apply_btn.on_press(Message::ApplyCpuOc);
    }

    controls = controls.push(
        row![
            button(text("Reset Stock").size(13))
                .padding([9, 16])
                .style(danger_button_style(mode))
                .on_press(Message::PanicResetAll),
            horizontal_space(),
            apply_btn,
        ]
        .align_y(Alignment::Center),
    );

    root = root.push(
        container(controls)
            .padding(20)
            .width(Length::Fill)
            .style(card_style(mode)),
    );

    if let Some(msg) = &state.feedback {
        root = root.push(text(msg).size(13).color(t.status_ok));
    }

    scrollable(root).height(Length::Fill).into()
}
