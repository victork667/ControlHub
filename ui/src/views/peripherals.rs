use iced::widget::{
    button, column, container, horizontal_space, progress_bar, row, rule, scrollable, slider,
    text, text_input, toggler, vertical_slider,
};
use iced::{Alignment, Element, Length};
use shared_types::{AudioDeviceState, DeviceInfo, DeviceKind, MacroDefinition, EQ_BAND_FREQUENCIES_HZ};

use crate::app::Message;
use crate::icons;
use crate::theme::{
    card_style, danger_button_style, nav_button_style, pill_badge_style, primary_button_style,
    progress_bar_style, rule_style, secondary_button_style, segmented_group_style, slider_style,
    text_input_style, toggler_style, AppThemeMode, FONT_MONO, FONT_MONO_BOLD, FONT_UI_SEMIBOLD,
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
    pub macro_name: String,
    pub macro_trigger: String,
    pub macro_keys: String,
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
            macro_name: String::new(),
            macro_trigger: String::new(),
            macro_keys: String::new(),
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
    macros: &'a [MacroDefinition],
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    let segmented_tabs = container(
        row![
            tab_btn("Mouse", PeripheralTab::Mouse, state.active_tab, mode),
            tab_btn("Teclado", PeripheralTab::Keyboard, state.active_tab, mode),
            tab_btn("Headset & Áudio", PeripheralTab::Audio, state.active_tab, mode),
        ]
        .spacing(4),
    )
    .padding(4)
    .style(segmented_group_style(mode));

    let panel: Element<'a, Message> = match state.active_tab {
        PeripheralTab::Mouse => view_mouse(state, devices, mode),
        PeripheralTab::Keyboard => view_keyboard(state, devices, macros, mode),
        PeripheralTab::Audio => view_audio(state, audio, mode),
    };

    let mut content = column![segmented_tabs, panel].spacing(16);
    if let Some(msg) = &state.feedback {
        content = content.push(
            container(text(msg).size(13).font(FONT_MONO).color(t.status_ok))
                .padding([10, 14])
                .width(Length::Fill)
                .style(card_style(mode)),
        );
    }
    scrollable(content).height(Length::Fill).into()
}

fn tab_btn(
    label: &str,
    tab: PeripheralTab,
    active: PeripheralTab,
    mode: AppThemeMode,
) -> Element<'_, Message> {
    button(text(label).size(13).font(FONT_UI_SEMIBOLD))
        .padding([7, 18])
        .style(nav_button_style(mode, tab == active))
        .on_press(Message::SelectPeripheralTab(tab))
        .into()
}

fn value_badge(label: String, mode: AppThemeMode) -> Element<'static, Message> {
    container(text(label).size(12).font(FONT_MONO_BOLD))
        .padding([4, 10])
        .style(pill_badge_style(mode))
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
                text("Nenhum mouse USB HID detectado").size(16).font(FONT_UI_SEMIBOLD),
                text("Conecte seu mouse e clique em Atualizar no topo.")
                    .size(13)
                    .color(t.text_muted),
            ]
            .spacing(6),
        )
        .padding(24)
        .width(Length::Fill)
        .style(card_style(mode))
        .into();
    }

    let selected = state.selected_mouse_id.as_deref().unwrap_or(&mice[0].id);
    let mut picker = row![text("DISPOSITIVO").size(11).font(FONT_MONO).color(t.text_muted)]
        .spacing(10)
        .align_y(Alignment::Center);
    for m in &mice {
        picker = picker.push(
            button(text(&m.display_name).size(13))
                .padding([6, 12])
                .style(nav_button_style(mode, m.id == selected))
                .on_press(Message::SelectMouseDevice(m.id.clone())),
        );
    }

    let dpi_presets = row![
        text("ESTÁGIOS RÁPIDOS").size(11).font(FONT_MONO).color(t.text_muted),
        horizontal_space(),
        dpi_btn(400, state.mouse_dpi, mode),
        dpi_btn(800, state.mouse_dpi, mode),
        dpi_btn(1600, state.mouse_dpi, mode),
        dpi_btn(3200, state.mouse_dpi, mode),
        dpi_btn(6400, state.mouse_dpi, mode),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let dpi_card = container(
        column![
            picker,
            rule::Rule::horizontal(1).style(rule_style(mode)),
            row![
                text("Sensibilidade do Sensor").size(14).font(FONT_UI_SEMIBOLD),
                horizontal_space(),
                value_badge(format!("{} DPI", state.mouse_dpi), mode),
            ]
            .align_y(Alignment::Center),
            slider(100..=16000, state.mouse_dpi, Message::SetMouseDpi)
                .step(50u16)
                .style(slider_style(mode)),
            dpi_presets,
        ]
        .spacing(14),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style(mode));

    let polling_card = container(
        column![
            row![
                text("Taxa de Polling USB").size(14).font(FONT_UI_SEMIBOLD),
                horizontal_space(),
                value_badge(format!("{} Hz", state.mouse_polling_hz), mode),
            ]
            .align_y(Alignment::Center),
            container(
                row![
                    polling_btn(125, state.mouse_polling_hz, Message::SetMousePolling, mode),
                    polling_btn(250, state.mouse_polling_hz, Message::SetMousePolling, mode),
                    polling_btn(500, state.mouse_polling_hz, Message::SetMousePolling, mode),
                    polling_btn(1000, state.mouse_polling_hz, Message::SetMousePolling, mode),
                ]
                .spacing(4),
            )
            .padding(4)
            .style(segmented_group_style(mode)),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::FillPortion(1))
    .style(card_style(mode));

    let debounce_card = container(
        column![
            row![
                text("Tempo de Debounce").size(14).font(FONT_UI_SEMIBOLD),
                horizontal_space(),
                value_badge(format!("{} ms", state.mouse_debounce_ms), mode),
            ]
            .align_y(Alignment::Center),
            slider(0..=20, state.mouse_debounce_ms, Message::SetMouseDebounce)
                .step(1u8)
                .style(slider_style(mode)),
            text("Valores menores reduzem latência de clique; aumente se houver duplo-clique.")
                .size(11)
                .color(t.text_muted),
        ]
        .spacing(10),
    )
    .padding(20)
    .width(Length::FillPortion(1))
    .style(card_style(mode));

    let footer = row![
        horizontal_space(),
        button(text("Aplicar Configuração Mouse").size(13).font(FONT_UI_SEMIBOLD))
            .padding([10, 20])
            .style(primary_button_style(mode))
            .on_press(Message::ApplyMouseConfig),
    ];

    column![dpi_card, row![polling_card, debounce_card].spacing(14), footer]
        .spacing(14)
        .into()
}

fn view_keyboard<'a>(
    state: &'a PeripheralsState,
    devices: &'a [DeviceInfo],
    macros: &'a [MacroDefinition],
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
                text("Nenhum teclado USB HID detectado").size(16).font(FONT_UI_SEMIBOLD),
                text("Conecte seu teclado e clique em Atualizar no topo.")
                    .size(13)
                    .color(t.text_muted),
            ]
            .spacing(6),
        )
        .padding(24)
        .width(Length::Fill)
        .style(card_style(mode))
        .into();
    }

    let selected = state
        .selected_keyboard_id
        .as_deref()
        .unwrap_or(&keyboards[0].id);
    let mut picker = row![text("DISPOSITIVO").size(11).font(FONT_MONO).color(t.text_muted)]
        .spacing(10)
        .align_y(Alignment::Center);
    for kb in &keyboards {
        picker = picker.push(
            button(text(&kb.display_name).size(13))
                .padding([6, 12])
                .style(nav_button_style(mode, kb.id == selected))
                .on_press(Message::SelectKeyboardDevice(kb.id.clone())),
        );
    }

    let swatches = row![
        text("COR RGB").size(11).font(FONT_MONO).color(t.text_muted),
        horizontal_space(),
        swatch_btn("#FFFFFF", "Branco", &state.kb_rgb_hex, mode),
        swatch_btn("#A1A1AA", "Prata", &state.kb_rgb_hex, mode),
        swatch_btn("#06B6D4", "Ciano", &state.kb_rgb_hex, mode),
        swatch_btn("#22C55E", "Verde", &state.kb_rgb_hex, mode),
        swatch_btn("#EF4444", "Vermelho", &state.kb_rgb_hex, mode),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let main_card = container(
        column![
            picker,
            rule::Rule::horizontal(1).style(rule_style(mode)),
            row![
                text("Polling Rate").size(14).font(FONT_UI_SEMIBOLD),
                horizontal_space(),
                container(
                    row![
                        polling_btn(125, state.kb_polling_hz, Message::SetKeyboardPolling, mode),
                        polling_btn(500, state.kb_polling_hz, Message::SetKeyboardPolling, mode),
                        polling_btn(1000, state.kb_polling_hz, Message::SetKeyboardPolling, mode),
                    ]
                    .spacing(4),
                )
                .padding(4)
                .style(segmented_group_style(mode)),
            ]
            .align_y(Alignment::Center),
            row![
                text("Efeito de Iluminação").size(14).font(FONT_UI_SEMIBOLD),
                horizontal_space(),
                container(
                    row![
                        mode_btn("static", &state.kb_rgb_mode, mode),
                        mode_btn("breathing", &state.kb_rgb_mode, mode),
                        mode_btn("wave", &state.kb_rgb_mode, mode),
                        mode_btn("off", &state.kb_rgb_mode, mode),
                    ]
                    .spacing(4),
                )
                .padding(4)
                .style(segmented_group_style(mode)),
            ]
            .align_y(Alignment::Center),
            swatches,
            row![
                text("Brilho dos LEDs").size(14).font(FONT_UI_SEMIBOLD),
                horizontal_space(),
                value_badge(format!("{}%", state.kb_brightness_pct), mode),
            ]
            .align_y(Alignment::Center),
            slider(0..=100, state.kb_brightness_pct, Message::SetKeyboardBrightness)
                .step(5u8)
                .style(slider_style(mode)),
            progress_bar(0.0..=100.0, state.kb_brightness_pct as f32)
                .height(4)
                .style(progress_bar_style(mode)),
        ]
        .spacing(14),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style(mode));

    let mut macro_rows = column![
        text("MACROS DO PERFIL").size(11).font(FONT_MONO).color(t.text_muted),
        row![
            text_input("Nome (ex: Compra Rápida)", &state.macro_name)
                .padding(8)
                .style(text_input_style(mode))
                .on_input(Message::MacroNameChanged)
                .width(Length::FillPortion(2)),
            text_input("Gatilho (ex: F9)", &state.macro_trigger)
                .padding(8)
                .style(text_input_style(mode))
                .on_input(Message::MacroTriggerChanged)
                .width(Length::FillPortion(1)),
            text_input("Sequência (ex: B + 4 + 2)", &state.macro_keys)
                .padding(8)
                .style(text_input_style(mode))
                .on_input(Message::MacroKeysChanged)
                .width(Length::FillPortion(2)),
            button(text("Salvar Macro").size(12).font(FONT_UI_SEMIBOLD))
                .padding([8, 14])
                .style(secondary_button_style(mode))
                .on_press(Message::SaveMacro),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    for m in macros {
        let seq: Vec<&str> = m.steps.iter().map(|s| s.key.as_str()).collect();
        macro_rows = macro_rows.push(
            row![
                container(text(&m.trigger_key).size(11).font(FONT_MONO_BOLD))
                    .padding([3, 8])
                    .style(pill_badge_style(mode)),
                text(&m.name).size(13).font(FONT_UI_SEMIBOLD),
                text(format!("-> {}", seq.join(" + ")))
                    .size(12)
                    .font(FONT_MONO)
                    .color(t.text_muted),
                horizontal_space(),
                button(icons::close(12.0, t.status_err))
                    .padding([5, 8])
                    .style(danger_button_style(mode))
                    .on_press(Message::DeleteMacro(m.id.clone())),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    let macros_card = container(macro_rows)
        .padding(18)
        .width(Length::Fill)
        .style(card_style(mode));

    let footer = row![
        horizontal_space(),
        button(text("Aplicar Configuração Teclado").size(13).font(FONT_UI_SEMIBOLD))
            .padding([10, 20])
            .style(primary_button_style(mode))
            .on_press(Message::ApplyKeyboardConfig),
    ];

    column![main_card, macros_card, footer].spacing(14).into()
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

    let output_card = container(
        column![
            row![
                text("SAÍDA (HEADSET)").size(11).font(FONT_MONO).color(t.text_muted),
                horizontal_space(),
                value_badge(format!("{}%", state.master_vol_pct), mode),
            ]
            .align_y(Alignment::Center),
            text(out_name).size(14).font(FONT_UI_SEMIBOLD),
            slider(0..=100, state.master_vol_pct, Message::SetMasterVolume)
                .step(1u8)
                .style(slider_style(mode)),
            row![
                text("Silenciar Saída").size(13).color(t.text_muted),
                horizontal_space(),
                toggler(state.master_muted)
                    .size(18)
                    .style(toggler_style(mode))
                    .on_toggle(Message::ToggleMasterMute),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(18)
    .width(Length::FillPortion(1))
    .style(card_style(mode));

    let input_card = container(
        column![
            row![
                text("ENTRADA (MICROFONE)").size(11).font(FONT_MONO).color(t.text_muted),
                horizontal_space(),
                value_badge(format!("{}%", state.mic_vol_pct), mode),
            ]
            .align_y(Alignment::Center),
            text(in_name).size(14).font(FONT_UI_SEMIBOLD),
            slider(0..=100, state.mic_vol_pct, Message::SetMicVolume)
                .step(1u8)
                .style(slider_style(mode)),
            row![
                text("Silenciar Microfone").size(13).color(t.text_muted),
                horizontal_space(),
                toggler(state.mic_muted)
                    .size(18)
                    .style(toggler_style(mode))
                    .on_toggle(Message::ToggleMicMute),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(18)
    .width(Length::FillPortion(1))
    .style(card_style(mode));

    // Equalizador Gráfico Vertical de 10 Bandas estilo Estúdio / PulseEffects
    let mut eq_columns = row![].spacing(8).align_y(Alignment::Center);
    for (idx, &freq) in EQ_BAND_FREQUENCIES_HZ.iter().enumerate() {
        let gain = state.eq_bands_db[idx];
        let freq_label = if freq >= 1000 {
            format!("{}k", freq / 1000)
        } else {
            format!("{freq}")
        };
        eq_columns = eq_columns.push(
            column![
                text(format!("{gain:+.1}")).size(11).font(FONT_MONO),
                container(
                    vertical_slider(-12.0..=12.0, gain, move |v| Message::SetEqBand(idx, v))
                        .step(0.5_f32)
                        .style(slider_style(mode)),
                )
                .height(145)
                .align_x(Alignment::Center),
                text(freq_label).size(11).font(FONT_MONO).color(t.text_muted),
            ]
            .spacing(8)
            .width(Length::FillPortion(1))
            .align_x(Alignment::Center),
        );
    }

    let eq_presets = row![
        text("Equalizador Paramétrico (10 Bandas)").size(15).font(FONT_UI_SEMIBOLD),
        horizontal_space(),
        eq_preset_btn("Flat", [0.0; 10], mode),
        eq_preset_btn("FPS Passos", [-2.0, -1.5, 0.0, 1.0, 2.5, 3.0, 4.5, 5.0, 3.0, 1.5], mode),
        eq_preset_btn("Graves+", [5.5, 4.5, 3.0, 1.0, 0.0, 0.0, 0.5, 1.0, 1.5, 1.0], mode),
        eq_preset_btn("Vocal", [-2.0, -1.0, 0.0, 2.0, 4.0, 4.0, 3.0, 1.5, 0.0, -1.0], mode),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let eq_card = container(column![eq_presets, rule::Rule::horizontal(1).style(rule_style(mode)), eq_columns].spacing(14))
        .padding(20)
        .width(Length::Fill)
        .style(card_style(mode));

    let footer = row![
        horizontal_space(),
        button(text("Aplicar Áudio & EQ").size(13).font(FONT_UI_SEMIBOLD))
            .padding([10, 20])
            .style(primary_button_style(mode))
            .on_press(Message::ApplyAudioConfig),
    ];

    column![row![output_card, input_card].spacing(14), eq_card, footer]
        .spacing(14)
        .into()
}

fn dpi_btn(dpi: u16, current: u16, mode: AppThemeMode) -> Element<'static, Message> {
    button(text(format!("{dpi}")).size(12).font(FONT_MONO))
        .padding([5, 10])
        .style(nav_button_style(mode, dpi == current))
        .on_press(Message::SetMouseDpi(dpi))
        .into()
}

fn swatch_btn<'a>(hex: &'a str, name: &'a str, current: &'a str, mode: AppThemeMode) -> Element<'a, Message> {
    button(text(name).size(12))
        .padding([5, 10])
        .style(nav_button_style(mode, hex == current))
        .on_press(Message::SetKeyboardRgbHex(hex.to_string()))
        .into()
}

fn eq_preset_btn(label: &'static str, bands: [f32; 10], mode: AppThemeMode) -> Element<'static, Message> {
    button(text(label).size(12))
        .padding([5, 11])
        .style(secondary_button_style(mode))
        .on_press(Message::ApplyEqPreset(bands))
        .into()
}

fn polling_btn(
    hz: u16,
    current: u16,
    on_click: fn(u16) -> Message,
    mode: AppThemeMode,
) -> Element<'static, Message> {
    button(text(format!("{hz} Hz")).size(12).font(FONT_MONO))
        .padding([6, 12])
        .style(nav_button_style(mode, hz == current))
        .on_press(on_click(hz))
        .into()
}

fn mode_btn<'a>(label: &'a str, current: &'a str, mode: AppThemeMode) -> Element<'a, Message> {
    button(text(label).size(12).font(FONT_MONO))
        .padding([6, 12])
        .style(nav_button_style(mode, label == current))
        .on_press(Message::SetKeyboardRgbMode(label.to_string()))
        .into()
}
