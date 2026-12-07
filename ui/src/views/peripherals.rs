use iced::widget::{button, checkbox, column, container, horizontal_space, row, slider, text};
use iced::{Alignment, Element, Length};
use shared_types::{AudioDeviceState, DeviceInfo, DeviceKind, EQ_BAND_FREQUENCIES_HZ};

use crate::app::Message;
use crate::theme::{card_style, ACCENT_CYAN, STATUS_OK, TEXT_MUTED};

/// Sub-abas do Hub de Periféricos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeripheralTab {
    Mouse,
    Keyboard,
    Audio,
}

/// Estado local de edição do Hub de Periféricos.
pub struct PeripheralsState {
    pub active_tab: PeripheralTab,
    pub selected_mouse_id: Option<String>,
    pub selected_keyboard_id: Option<String>,
    pub mouse_dpi: u16,
    pub mouse_polling_hz: u16,
    pub mouse_debounce_ms: u8,
    pub kb_polling_hz: u16,
    pub kb_brightness_pct: u8,
    pub kb_rgb_mode: String,
    pub kb_rgb_hex: String,
    pub master_vol_pct: u8,
    pub master_muted: bool,
    pub mic_vol_pct: u8,
    pub mic_muted: bool,
    pub sidetone_pct: u8,
    pub eq_bands_db: [f32; 10],
    pub feedback: Option<String>,
}

impl Default for PeripheralsState {
    fn default() -> Self {
        Self {
            active_tab: PeripheralTab::Mouse,
            selected_mouse_id: None,
            selected_keyboard_id: None,
            mouse_dpi: 800,
            mouse_polling_hz: 1000,
            mouse_debounce_ms: 2,
            kb_polling_hz: 1000,
            kb_brightness_pct: 80,
            kb_rgb_mode: "static".to_string(),
            kb_rgb_hex: "#06B6D4".to_string(),
            master_vol_pct: 80,
            master_muted: false,
            mic_vol_pct: 85,
            mic_muted: false,
            sidetone_pct: 0,
            eq_bands_db: [0.0; 10],
            feedback: None,
        }
    }
}

pub fn view<'a>(
    state: &'a PeripheralsState,
    devices: &'a [DeviceInfo],
    audio: Option<&'a AudioDeviceState>,
) -> Element<'a, Message> {
    let tabs = row![
        tab_btn("Mouse", PeripheralTab::Mouse, state.active_tab),
        tab_btn("Teclado", PeripheralTab::Keyboard, state.active_tab),
        tab_btn("Headset & Áudio", PeripheralTab::Audio, state.active_tab),
    ]
    .spacing(10);

    let panel: Element<'a, Message> = match state.active_tab {
        PeripheralTab::Mouse => view_mouse(state, devices),
        PeripheralTab::Keyboard => view_keyboard(state, devices),
        PeripheralTab::Audio => view_audio(state, audio),
    };

    let mut content = column![tabs, panel].spacing(16);
    if let Some(msg) = &state.feedback {
        content = content.push(text(msg).size(14).color(STATUS_OK));
    }
    content.into()
}

fn tab_btn(label: &str, tab: PeripheralTab, active: PeripheralTab) -> Element<'_, Message> {
    let text_label = if tab == active {
        format!("[{label}]")
    } else {
        label.to_string()
    };
    button(text(text_label))
        .on_press(Message::SelectPeripheralTab(tab))
        .into()
}

fn view_mouse<'a>(state: &'a PeripheralsState, devices: &'a [DeviceInfo]) -> Element<'a, Message> {
    let mice: Vec<&DeviceInfo> = devices.iter().filter(|d| d.kind == DeviceKind::Mouse).collect();
    if mice.is_empty() {
        return container(
            column![
                text("Nenhum mouse USB HID detectado").size(16),
                text("Conecte seu mouse e clique em Reconectar / Atualizar.").color(TEXT_MUTED),
            ]
            .spacing(6),
        )
        .padding(16)
        .width(Length::Fill)
        .style(card_style)
        .into();
    }

    let selected = state
        .selected_mouse_id
        .as_deref()
        .unwrap_or(&mice[0].id);

    let mut picker = row![text("Dispositivo:").color(TEXT_MUTED)].spacing(8).align_y(Alignment::Center);
    for m in &mice {
        let label = if m.id == selected {
            format!("* {}", m.display_name)
        } else {
            m.display_name.clone()
        };
        picker = picker.push(
            button(text(label).size(13)).on_press(Message::SelectMouseDevice(m.id.clone())),
        );
    }

    let polling_row = row![
        text("Polling Rate:").width(140),
        polling_btn(125, state.mouse_polling_hz, Message::SetMousePolling),
        polling_btn(250, state.mouse_polling_hz, Message::SetMousePolling),
        polling_btn(500, state.mouse_polling_hz, Message::SetMousePolling),
        polling_btn(1000, state.mouse_polling_hz, Message::SetMousePolling),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        column![
            picker,
            row![
                text(format!("DPI Ativo: {} DPI", state.mouse_dpi)).width(180),
                slider(100..=16000, state.mouse_dpi, Message::SetMouseDpi).step(50u16),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            polling_row,
            row![
                text(format!("Debounce: {} ms", state.mouse_debounce_ms)).width(180),
                slider(0..=20, state.mouse_debounce_ms, Message::SetMouseDebounce).step(1u8),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                horizontal_space(),
                button(text("Aplicar Mouse")).on_press(Message::ApplyMouseConfig),
            ],
        ]
        .spacing(14),
    )
    .padding(16)
    .width(Length::Fill)
    .style(card_style)
    .into()
}

fn view_keyboard<'a>(state: &'a PeripheralsState, devices: &'a [DeviceInfo]) -> Element<'a, Message> {
    let keyboards: Vec<&DeviceInfo> = devices
        .iter()
        .filter(|d| d.kind == DeviceKind::Keyboard)
        .collect();

    if keyboards.is_empty() {
        return container(
            column![
                text("Nenhum teclado USB HID detectado").size(16),
                text("Conecte seu teclado e clique em Reconectar / Atualizar.").color(TEXT_MUTED),
            ]
            .spacing(6),
        )
        .padding(16)
        .width(Length::Fill)
        .style(card_style)
        .into();
    }

    let selected = state
        .selected_keyboard_id
        .as_deref()
        .unwrap_or(&keyboards[0].id);

    let mut picker = row![text("Dispositivo:").color(TEXT_MUTED)].spacing(8).align_y(Alignment::Center);
    for kb in &keyboards {
        let label = if kb.id == selected {
            format!("* {}", kb.display_name)
        } else {
            kb.display_name.clone()
        };
        picker = picker.push(
            button(text(label).size(13)).on_press(Message::SelectKeyboardDevice(kb.id.clone())),
        );
    }

    let rgb_modes = row![
        text("Modo RGB:").width(140),
        mode_btn("static", &state.kb_rgb_mode),
        mode_btn("breathing", &state.kb_rgb_mode),
        mode_btn("wave", &state.kb_rgb_mode),
        mode_btn("off", &state.kb_rgb_mode),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        column![
            picker,
            row![
                text("Polling Rate:").width(140),
                polling_btn(125, state.kb_polling_hz, Message::SetKeyboardPolling),
                polling_btn(500, state.kb_polling_hz, Message::SetKeyboardPolling),
                polling_btn(1000, state.kb_polling_hz, Message::SetKeyboardPolling),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            rgb_modes,
            row![
                text(format!("Brilho RGB: {}%", state.kb_brightness_pct)).width(180),
                slider(0..=100, state.kb_brightness_pct, Message::SetKeyboardBrightness).step(5u8),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                horizontal_space(),
                button(text("Aplicar Teclado")).on_press(Message::ApplyKeyboardConfig),
            ],
        ]
        .spacing(14),
    )
    .padding(16)
    .width(Length::Fill)
    .style(card_style)
    .into()
}

fn view_audio<'a>(
    state: &'a PeripheralsState,
    audio: Option<&'a AudioDeviceState>,
) -> Element<'a, Message> {
    let out_name = audio
        .and_then(|a| a.default_output_name.as_deref())
        .unwrap_or("Saída padrão não detectada");
    let in_name = audio
        .and_then(|a| a.default_input_name.as_deref())
        .unwrap_or("Microfone padrão não detectado");

    let mut eq_col = column![text("Equalizador Paramétrico 10 Bandas (dB)").size(16).color(ACCENT_CYAN)].spacing(6);
    for (idx, &freq) in EQ_BAND_FREQUENCIES_HZ.iter().enumerate() {
        let gain = state.eq_bands_db[idx];
        eq_col = eq_col.push(
            row![
                text(format!("{freq} Hz")).width(80).size(13),
                slider(-12.0..=12.0, gain, move |v| Message::SetEqBand(idx, v)).step(0.5_f32),
                text(format!("{gain:+.1} dB")).width(70).size(13),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
    }

    container(
        column![
            text(format!("Saída (Headset): {out_name}")).size(15),
            row![
                text(format!("Volume Master: {}%", state.master_vol_pct)).width(180),
                slider(0..=100, state.master_vol_pct, Message::SetMasterVolume).step(1u8),
                checkbox("Mudo", state.master_muted).on_toggle(Message::ToggleMasterMute),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            text(format!("Entrada (Microfone): {in_name}")).size(15),
            row![
                text(format!("Ganho Mic: {}%", state.mic_vol_pct)).width(180),
                slider(0..=100, state.mic_vol_pct, Message::SetMicVolume).step(1u8),
                checkbox("Mudo", state.mic_muted).on_toggle(Message::ToggleMicMute),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            eq_col,
            row![
                horizontal_space(),
                button(text("Aplicar Áudio & EQ")).on_press(Message::ApplyAudioConfig),
            ],
        ]
        .spacing(12),
    )
    .padding(16)
    .width(Length::Fill)
    .style(card_style)
    .into()
}

fn polling_btn(hz: u16, current: u16, on_click: fn(u16) -> Message) -> Element<'static, Message> {
    let label = if hz == current {
        format!("[{hz} Hz]")
    } else {
        format!("{hz} Hz")
    };
    button(text(label).size(13)).on_press(on_click(hz)).into()
}

fn mode_btn<'a>(mode: &'a str, current: &'a str) -> Element<'a, Message> {
    let label = if mode == current {
        format!("[{mode}]")
    } else {
        mode.to_string()
    };
    button(text(label).size(13))
        .on_press(Message::SetKeyboardRgbMode(mode.to_string()))
        .into()
}
