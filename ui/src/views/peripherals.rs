use iced::widget::{
    button, column, container, horizontal_space, progress_bar, row, rule, scrollable, slider,
    text, text_input, toggler, vertical_slider,
};
use iced::{Alignment, Element, Length};
use shared_types::{
    AudioDeviceState, DeviceInfo, DeviceKind, DriverBackend, MacroDefinition, MonitorInfo,
    EQ_BAND_FREQUENCIES_HZ,
};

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
    Monitors,
    Audio,
}

pub struct PeripheralsState {
    pub active_tab: PeripheralTab,
    pub selected_mouse_id: Option<String>,
    pub selected_keyboard_id: Option<String>,
    pub mouse_pointer_speed: u8,
    pub mouse_disable_accel: bool,
    pub mouse_scroll_lines: u8,
    pub mouse_swap_buttons: bool,
    pub mouse_dpi: u16,
    pub mouse_polling_hz: u16,
    pub mouse_debounce_ms: u8,
    pub kb_repeat_delay: u8,
    pub kb_repeat_speed: u8,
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
    pub feedback: Option<(String, bool)>,
}

impl Default for PeripheralsState {
    fn default() -> Self {
        Self {
            active_tab: PeripheralTab::Mouse,
            selected_mouse_id: None,
            selected_keyboard_id: None,
            mouse_pointer_speed: 10,
            mouse_disable_accel: false,
            mouse_scroll_lines: 3,
            mouse_swap_buttons: false,
            mouse_dpi: 800,
            mouse_polling_hz: 1000,
            mouse_debounce_ms: 2,
            kb_repeat_delay: 1,
            kb_repeat_speed: 31,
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
    monitors: &'a [MonitorInfo],
    audio: Option<&'a AudioDeviceState>,
    macros: &'a [MacroDefinition],
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    let segmented_tabs = container(
        row![
            tab_btn("Mouse", PeripheralTab::Mouse, state.active_tab, mode),
            tab_btn("Teclado & Macros", PeripheralTab::Keyboard, state.active_tab, mode),
            tab_btn("Monitores (Hz)", PeripheralTab::Monitors, state.active_tab, mode),
            tab_btn("Headset & Áudio", PeripheralTab::Audio, state.active_tab, mode),
        ]
        .spacing(4),
    )
    .padding(4)
    .style(segmented_group_style(mode));

    let panel: Element<'a, Message> = match state.active_tab {
        PeripheralTab::Mouse => view_mouse(state, devices, mode),
        PeripheralTab::Keyboard => view_keyboard(state, devices, macros, mode),
        PeripheralTab::Monitors => view_monitors(monitors, mode),
        PeripheralTab::Audio => view_audio(state, audio, mode),
    };

    let mut content = column![segmented_tabs, panel].spacing(16);
    if let Some((msg, is_err)) = &state.feedback {
        let color = if *is_err { t.status_err } else { t.status_ok };
        content = content.push(
            container(text(msg).size(13).font(FONT_MONO).color(color))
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
        .padding([7, 16])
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
    let selected = state
        .selected_mouse_id
        .as_deref()
        .or_else(|| mice.first().map(|m| m.id.as_str()))
        .unwrap_or("mouse:default");

    let mut picker = row![text("DISPOSITIVOS").size(11).font(FONT_MONO).color(t.text_muted)]
        .spacing(8)
        .align_y(Alignment::Center);
    for m in &mice {
        picker = picker.push(
            button(text(&m.display_name).size(12))
                .padding([6, 12])
                .style(nav_button_style(mode, m.id == selected))
                .on_press(Message::SelectMouseDevice(m.id.clone())),
        );
    }

    let is_logitech = selected.contains(":046d:");

    let win_card = container(
        column![
            picker,
            rule::Rule::horizontal(1).style(rule_style(mode)),
            row![
                text("Sensibilidade do Ponteiro (Windows)").size(14).font(FONT_UI_SEMIBOLD),
                horizontal_space(),
                value_badge(format!("Nível {}/20", state.mouse_pointer_speed), mode),
            ]
            .align_y(Alignment::Center),
            slider(1..=20, state.mouse_pointer_speed, Message::SetMousePointerSpeed)
                .step(1u8)
                .style(slider_style(mode)),
            text("Altera imediatamente a velocidade do cursor no sistema (10 = padrão 1:1).")
                .size(11)
                .color(t.text_muted),
            rule::Rule::horizontal(1).style(rule_style(mode)),
            row![
                column![
                    text("Desativar Aceleração (Raw Input)").size(14).font(FONT_UI_SEMIBOLD),
                    text("Remove 'Aprimorar precisão do ponteiro' do Windows para mira linear.")
                        .size(11)
                        .color(t.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                toggler(state.mouse_disable_accel)
                    .size(18)
                    .style(toggler_style(mode))
                    .on_toggle(Message::ToggleMouseDisableAccel),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style(mode));

    let scroll_card = container(
        column![
            row![
                text("Linhas por Rolagem do Scroll").size(14).font(FONT_UI_SEMIBOLD),
                horizontal_space(),
                value_badge(format!("{} linhas", state.mouse_scroll_lines), mode),
            ]
            .align_y(Alignment::Center),
            slider(1..=12, state.mouse_scroll_lines, Message::SetMouseScrollLines)
                .step(1u8)
                .style(slider_style(mode)),
        ]
        .spacing(10),
    )
    .padding(18)
    .width(Length::FillPortion(1))
    .style(card_style(mode));

    let swap_card = container(
        column![
            row![
                column![
                    text("Inverter Botões (Canhoto)").size(14).font(FONT_UI_SEMIBOLD),
                    text("Troca botão esquerdo e direito imediatamente no Windows.")
                        .size(11)
                        .color(t.text_muted),
                ]
                .spacing(2),
                horizontal_space(),
                toggler(state.mouse_swap_buttons)
                    .size(18)
                    .style(toggler_style(mode))
                    .on_toggle(Message::ToggleMouseSwapButtons),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    )
    .padding(18)
    .width(Length::FillPortion(1))
    .style(card_style(mode));

    let mut cols = column![win_card, row![scroll_card, swap_card].spacing(14)].spacing(14);

    if is_logitech {
        cols = cols.push(
            container(
                column![
                    row![
                        text("DPI HARDWARE (LOGITECH HID++)").size(11).font(FONT_MONO).color(t.text_muted),
                        horizontal_space(),
                        value_badge(format!("{} DPI", state.mouse_dpi), mode),
                    ]
                    .align_y(Alignment::Center),
                    slider(100..=16000, state.mouse_dpi, Message::SetMouseDpi)
                        .step(50u16)
                        .style(slider_style(mode)),
                ]
                .spacing(10),
            )
            .padding(18)
            .width(Length::Fill)
            .style(card_style(mode)),
        );
    } else {
        cols = cols.push(
            container(
                text("Nota de Hardware: Este mouse USB usa protocolo HID padrão do Windows (não expõe ajuste de DPI/Polling de hardware via HID++ ou QMK). Os controles acima aplicam diretamente no sistema operacional.")
                    .size(12)
                    .color(t.text_muted),
            )
            .padding(14)
            .width(Length::Fill)
            .style(card_style(mode)),
        );
    }

    let footer = row![
        horizontal_space(),
        button(text("Aplicar Mouse").size(13).font(FONT_UI_SEMIBOLD))
            .padding([10, 20])
            .style(primary_button_style(mode))
            .on_press(Message::ApplyMouseConfig),
    ];

    cols.push(footer).into()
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

    let selected_kb = keyboards.iter().find(|k| Some(&k.id) == state.selected_keyboard_id.as_ref()).or(keyboards.first());
    let selected_kb_id = selected_kb.map(|k| k.id.as_str()).unwrap_or("");
    let is_qmk = selected_kb.is_some_and(|k| k.driver_backend == DriverBackend::HidQmk);

    let mut kb_picker = row![text("DISPOSITIVOS").size(11).font(FONT_MONO).color(t.text_muted)]
        .spacing(8)
        .align_y(Alignment::Center);
    for k in &keyboards {
        kb_picker = kb_picker.push(
            button(text(&k.display_name).size(12))
                .padding([6, 12])
                .style(nav_button_style(mode, k.id == selected_kb_id))
                .on_press(Message::SelectKeyboardDevice(k.id.clone())),
        );
    }

    let win_kb_card = container(
        column![
            kb_picker,
            rule::Rule::horizontal(1).style(rule_style(mode)),
            text("REPETIÇÃO DE TECLA (NATIVO WINDOWS)").size(11).font(FONT_MONO).color(t.text_muted),
            rule::Rule::horizontal(1).style(rule_style(mode)),
            row![
                text("Atraso antes de repetir").size(14).font(FONT_UI_SEMIBOLD),
                horizontal_space(),
                value_badge(format!("Nível {}/3", state.kb_repeat_delay), mode),
            ]
            .align_y(Alignment::Center),
            slider(0..=3, state.kb_repeat_delay, Message::SetKeyboardRepeatDelay)
                .step(1u8)
                .style(slider_style(mode)),
            row![
                text("Velocidade de repetição").size(14).font(FONT_UI_SEMIBOLD),
                horizontal_space(),
                value_badge(format!("{}/31", state.kb_repeat_speed), mode),
            ]
            .align_y(Alignment::Center),
            slider(0..=31, state.kb_repeat_speed, Message::SetKeyboardRepeatSpeed)
                .step(1u8)
                .style(slider_style(mode)),
            row![
                horizontal_space(),
                button(text("Aplicar Repetição Teclado").size(13).font(FONT_UI_SEMIBOLD))
                    .padding([9, 18])
                    .style(primary_button_style(mode))
                    .on_press(Message::ApplyKeyboardConfig),
            ],
        ]
        .spacing(12),
    )
    .padding(20)
    .width(Length::Fill)
    .style(card_style(mode));

    let mut cols = column![win_kb_card].spacing(14);

    if is_qmk {
        let qmk_card = container(
            column![
                text("ILUMINAÇÃO QMK / VIA DETECTADA").size(11).font(FONT_MONO).color(t.status_ok),
                row![
                    text("Efeito RGB").size(14).font(FONT_UI_SEMIBOLD),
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
                row![
                    text("Brilho RGB").size(14).font(FONT_UI_SEMIBOLD),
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
            .spacing(12),
        )
        .padding(18)
        .width(Length::Fill)
        .style(card_style(mode));
        cols = cols.push(qmk_card);
    }

    let mut macro_rows = column![
        text("MACROS REAIS (DISPARO VIA SENDINPUT — FUNCIONA GLOBALMENTE)").size(11).font(FONT_MONO).color(t.text_muted),
        text("Teclas válidas: A-Z, 0-9, F1-F12, CTRL, SHIFT, ALT, ENTER, SPACE, ESC, TAB. Separe a sequência com '+'.").size(11).color(t.text_muted),
        row![
            text_input("Nome (ex: Copiar)", &state.macro_name)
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
                .style(primary_button_style(mode))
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
                button(text("Testar").size(11).font(FONT_MONO))
                    .padding([5, 10])
                    .style(secondary_button_style(mode))
                    .on_press(Message::TestMacro(m.steps.clone())),
                button(icons::close(12.0, t.status_err))
                    .padding([5, 8])
                    .style(danger_button_style(mode))
                    .on_press(Message::DeleteMacro(m.id.clone())),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    cols.push(
        container(macro_rows)
            .padding(18)
            .width(Length::Fill)
            .style(card_style(mode)),
    )
    .into()
}

fn view_monitors<'a>(monitors: &'a [MonitorInfo], mode: AppThemeMode) -> Element<'a, Message> {
    let t = mode.tokens();
    if monitors.is_empty() {
        return container(
            text("Nenhum monitor ativo reportado pelo Windows.").size(13).color(t.text_muted),
        )
        .padding(20)
        .width(Length::Fill)
        .style(card_style(mode))
        .into();
    }

    let mut list = column![].spacing(14);
    for m in monitors {
        let mut hz_buttons = row![].spacing(6).align_y(Alignment::Center);
        for &hz in &m.supported_hz {
            let active = hz == m.current_hz;
            hz_buttons = hz_buttons.push(
                button(text(format!("{hz} Hz")).size(12).font(FONT_MONO_BOLD))
                    .padding([7, 14])
                    .style(nav_button_style(mode, active))
                    .on_press(Message::SetMonitorRefresh(m.device_name.clone(), hz)),
            );
        }

        let badge = if m.is_primary { "PRIMÁRIO" } else { "SECUNDÁRIO" };
        list = list.push(
            container(
                column![
                    row![
                        column![
                            text(&m.friendly_name).size(15).font(FONT_UI_SEMIBOLD),
                            text(format!(
                                "{} • {}x{} @ {} Hz",
                                m.device_name, m.width, m.height, m.current_hz
                            ))
                            .size(12)
                            .font(FONT_MONO)
                            .color(t.text_muted),
                        ]
                        .spacing(3),
                        horizontal_space(),
                        container(text(badge).size(10).font(FONT_MONO_BOLD))
                            .padding([4, 9])
                            .style(pill_badge_style(mode)),
                    ]
                    .align_y(Alignment::Center),
                    rule::Rule::horizontal(1).style(rule_style(mode)),
                    row![
                        text("TAXA DE ATUALIZAÇÃO (HZ)").size(11).font(FONT_MONO).color(t.text_muted),
                        horizontal_space(),
                        hz_buttons,
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(12),
            )
            .padding(20)
            .width(Length::Fill)
            .style(card_style(mode)),
        );
    }
    list.into()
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
    let apo_ok = audio.is_some_and(|a| a.equalizer_apo_installed);
    let apo_linked = audio.is_some_and(|a| a.equalizer_apo_linked);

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

    let apo_banner: Element<'a, Message> = if apo_ok && apo_linked {
        text("EqualizerAPO detectado e vinculado: filtro paramétrico ativo no áudio do Windows.")
            .size(11)
            .color(t.status_ok)
            .into()
    } else if apo_ok {
        row![
            text("EqualizerAPO instalado, mas ainda sem vínculo 'Include: controlhub_eq.txt' em config.txt (requer Admin).")
                .size(11)
                .color(t.status_warn),
            horizontal_space(),
            button(text("Vincular / Configurar (Admin)").size(11).font(FONT_UI_SEMIBOLD))
                .padding([5, 10])
                .style(secondary_button_style(mode))
                .on_press(Message::LaunchEnvironmentSetup),
        ]
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            text("EqualizerAPO não instalado — Volume/Mic/Mudo funcionam 100%, EQ 10 bandas exige EqualizerAPO.")
                .size(11)
                .color(t.status_warn),
            horizontal_space(),
            button(text("Instalar EqualizerAPO (Admin)").size(11).font(FONT_UI_SEMIBOLD))
                .padding([5, 10])
                .style(secondary_button_style(mode))
                .on_press(Message::LaunchEnvironmentSetup),
        ]
        .align_y(Alignment::Center)
        .into()
    };

    let eq_card = container(
        column![
            eq_presets,
            apo_banner,
            rule::Rule::horizontal(1).style(rule_style(mode)),
            eq_columns,
        ]
        .spacing(12),
    )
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

fn eq_preset_btn(
    label: &'static str,
    bands: [f32; 10],
    mode: AppThemeMode,
) -> Element<'static, Message> {
    button(text(label).size(12))
        .padding([5, 11])
        .style(secondary_button_style(mode))
        .on_press(Message::ApplyEqPreset(bands))
        .into()
}

fn mode_btn<'a>(label: &'a str, current: &'a str, mode: AppThemeMode) -> Element<'a, Message> {
    button(text(label).size(12).font(FONT_MONO))
        .padding([6, 12])
        .style(nav_button_style(mode, label == current))
        .on_press(Message::SetKeyboardRgbMode(label.to_string()))
        .into()
}
