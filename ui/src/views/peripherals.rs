use iced::widget::{
    button, checkbox, column, container, horizontal_space, row, scrollable, slider, text,
};
use iced::{Alignment, Element, Length};
use shared_types::{AudioDeviceState, DeviceInfo, DeviceKind, EQ_BAND_FREQUENCIES_HZ};

use crate::app::Message;
use crate::theme::{
    card_style, checkbox_style, nav_button_style, primary_button_style, slider_style, AppThemeMode,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeripheralTab {
    Mouse,
    Keyboard,
    Audio,
}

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
            kb_rgb_hex: "#FFFFFF".to_string(),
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
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    let tabs = row![
        tab_btn("Mouse", PeripheralTab::Mouse, state.active_tab, mode),
        tab_btn("Teclado", PeripheralTab::Keyboard, state.active_tab, mode),
        tab_btn("Headset & Áudio", PeripheralTab::Audio, state.active_tab, mode),
    ]
    .spacing(8);

    let panel: Element<'a, Message> = match state.active_tab {
        PeripheralTab::Mouse => view_mouse(state, devices, mode),
        PeripheralTab::Keyboard => view_keyboard(state, devices, mode),
        PeripheralTab::Audio => view_audio(state, audio, mode),
    };

    let mut content = column![tabs, panel].spacing(16);
    if let Some(msg) = &state.feedback {
        content = content.push(text(msg).size(13).color(t.status_ok));
    }
    scrollable(content).height(Length::Fill).into()
}

fn tab_btn(label: &str, tab: PeripheralTab, active: PeripheralTab, mode: AppThemeMode) -> Element<'_, Message> {
    button(text(label).size(13))
        .padding([8, 16])
        .style(nav_button_style(mode, tab == active))
        .on_press(Message::SelectPeripheralTab(tab))
        .into()
}

fn view_mouse<'a>(
    state: &'a PeripheralsState,
    devices: &'a [DeviceInfo],
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    let mice: Vec<&DeviceInfo> = devices.iter().filter(|d| d.kind == DeviceKind::Mouse).collect();
    if mice.is_empty() {
        return container(
            column![
                text("Nenhum mouse USB HID detectado").size(16),
                text("Conecte seu mouse e clique em Atualizar Hardware.").size(13).color(t.text_muted),
            ]
            .spacing(6),
        )
        .padding(20)
        .width(Length::Fill)
        .style(card_style(mode))
        .into();
    }

    let selected = state.selected_mouse_id.as_deref().unwrap_or(&mice[0].id);
    let mut picker = row![text("Dispositivo:").size(13).color(t.text_muted)]
        .spacing(8)
        .align_y(Alignment::Center);
    for m in &mice {
        let active = m.id == selected;
        picker = picker.push(
            button(text(&m.display_name).size(13))
                .padding([6, 12])
                .style(nav_button_style(mode, active))
                .on_press(Message::SelectMouseDevice(m.id.clone())),
        );
    }

    let polling_row = row![
        text("Polling Rate").size(14).width(160),
        polling_btn(125, state.mouse_polling_hz, Message::SetMousePolling, mode),
        polling_btn(250, state.mouse_polling_hz, Message::SetMousePolling, mode),
        polling_btn(500, state.mouse_polling_hz, Message::SetMousePolling, mode),
        polling_btn(1000, state.mouse_polling_hz, Message::SetMousePolling, mode),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        column![
            picker,
            row![
                text(format!("DPI Ativo: {} DPI", state.mouse_dpi)).size(14).width(160),
                slider(100..=16000, state.mouse_dpi, Message::SetMouseDpi)
                    .step(50u16)
                    .style(slider_style(mode)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            polling_row,
            row![
                text(format!("Debounce: {} ms", state.mouse_debounce_ms)).size(14).width(160),
                slider(0..=20, state.mouse_debounce_ms, Message::SetMouseDebounce)
                    .step(1u8)
                    .style(slider_style(mode)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                horizontal_space(),
                button(text("Aplicar Mouse").size(13))
                    .padding([9, 18])
                    .style(primary_button_style(mode))
                    .on_press(Message::ApplyMouseConfig),
            ],
        ]
        .spacing(16),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style(mode))
    .into()
}

fn view_keyboard<'a>(
    state: &'a PeripheralsState,
    devices: &'a [DeviceInfo],
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    let keyboards: Vec<&DeviceInfo> = devices
        .iter()
        .filter(|d| d.kind == DeviceKind::Keyboard)
        .collect();

    if keyboards.is_empty() {
        return container(
            column![
                text("Nenhum teclado USB HID detectado").size(16),
                text("Conecte seu teclado e clique em Atualizar Hardware.").size(13).color(t.text_muted),
            ]
            .spacing(6),
        )
        .padding(20)
        .width(Length::Fill)
        .style(card_style(mode))
        .into();
    }

    let selected = state
        .selected_keyboard_id
        .as_deref()
        .unwrap_or(&keyboards[0].id);
    let mut picker = row![text("Dispositivo:").size(13).color(t.text_muted)]
        .spacing(8)
        .align_y(Alignment::Center);
    for kb in &keyboards {
        let active = kb.id == selected;
        picker = picker.push(
            button(text(&kb.display_name).size(13))
                .padding([6, 12])
                .style(nav_button_style(mode, active))
                .on_press(Message::SelectKeyboardDevice(kb.id.clone())),
        );
    }

    let rgb_modes = row![
        text("Modo RGB").size(14).width(160),
        mode_btn("static", &state.kb_rgb_mode, mode),
        mode_btn("breathing", &state.kb_rgb_mode, mode),
        mode_btn("wave", &state.kb_rgb_mode, mode),
        mode_btn("off", &state.kb_rgb_mode, mode),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    container(
        column![
            picker,
            row![
                text("Polling Rate").size(14).width(160),
                polling_btn(125, state.kb_polling_hz, Message::SetKeyboardPolling, mode),
                polling_btn(500, state.kb_polling_hz, Message::SetKeyboardPolling, mode),
                polling_btn(1000, state.kb_polling_hz, Message::SetKeyboardPolling, mode),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            rgb_modes,
            row![
                text(format!("Brilho RGB: {}%", state.kb_brightness_pct)).size(14).width(160),
                slider(0..=100, state.kb_brightness_pct, Message::SetKeyboardBrightness)
                    .step(5u8)
                    .style(slider_style(mode)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                horizontal_space(),
                button(text("Aplicar Teclado").size(13))
                    .padding([9, 18])
                    .style(primary_button_style(mode))
                    .on_press(Message::ApplyKeyboardConfig),
            ],
        ]
        .spacing(16),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style(mode))
    .into()
}

fn view_audio<'a>(
    state: &'a PeripheralsState,
    audio: Option<&'a AudioDeviceState>,
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    let out_name = audio
        .and_then(|a| a.default_output_name.as_deref())
        .unwrap_or("Saída padrão não detectada");
    let in_name = audio
        .and_then(|a| a.default_input_name.as_deref())
        .unwrap_or("Microfone padrão não detectado");

    let mut eq_col = column![text("Equalizador Paramétrico 10 Bandas (dB)").size(15)].spacing(8);
    for (idx, &freq) in EQ_BAND_FREQUENCIES_HZ.iter().enumerate() {
        let gain = state.eq_bands_db[idx];
        eq_col = eq_col.push(
            row![
                text(format!("{freq} Hz")).width(72).size(13).color(t.text_muted),
                slider(-12.0..=12.0, gain, move |v| Message::SetEqBand(idx, v))
                    .step(0.5_f32)
                    .style(slider_style(mode)),
                text(format!("{gain:+.1} dB")).width(68).size(13),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        );
    }

    container(
        column![
            text(format!("Saída (Headset): {out_name}")).size(14).color(t.text_muted),
            row![
                text(format!("Volume Master: {}%", state.master_vol_pct)).size(14).width(160),
                slider(0..=100, state.master_vol_pct, Message::SetMasterVolume)
                    .step(1u8)
                    .style(slider_style(mode)),
                checkbox("Mudo", state.master_muted)
                    .style(checkbox_style(mode))
                    .on_toggle(Message::ToggleMasterMute),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            text(format!("Entrada (Microfone): {in_name}")).size(14).color(t.text_muted),
            row![
                text(format!("Ganho Mic: {}%", state.mic_vol_pct)).size(14).width(160),
                slider(0..=100, state.mic_vol_pct, Message::SetMicVolume)
                    .step(1u8)
                    .style(slider_style(mode)),
                checkbox("Mudo", state.mic_muted)
                    .style(checkbox_style(mode))
                    .on_toggle(Message::ToggleMicMute),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            eq_col,
            row![
                horizontal_space(),
                button(text("Aplicar Áudio & EQ").size(13))
                    .padding([9, 18])
                    .style(primary_button_style(mode))
                    .on_press(Message::ApplyAudioConfig),
            ],
        ]
        .spacing(14),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style(mode))
    .into()
}

fn polling_btn(
    hz: u16,
    current: u16,
    on_click: fn(u16) -> Message,
    mode: AppThemeMode,
) -> Element<'static, Message> {
    let active = hz == current;
    button(text(format!("{hz} Hz")).size(12))
        .padding([6, 12])
        .style(nav_button_style(mode, active))
        .on_press(on_click(hz))
        .into()
}

fn mode_btn<'a>(label: &'a str, current: &'a str, mode: AppThemeMode) -> Element<'a, Message> {
    button(text(label).size(12))
        .padding([6, 12])
        .style(nav_button_style(mode, label == current))
        .on_press(Message::SetKeyboardRgbMode(label.to_string()))
        .into()
}
