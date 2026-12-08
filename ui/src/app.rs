use std::collections::VecDeque;
use std::time::Duration;

use iced::widget::{
    button, canvas, column, container, horizontal_space, mouse_area, progress_bar, row, rule,
    scrollable, text, vertical_space, Space,
};
use iced::{window, Alignment, Element, Length, Subscription, Task, Theme};
use shared_types::{
    AppProfileRule, AudioConfig, AudioDeviceState, AuditLogEntry, CpuOcConfig, CpuPowerConfig,
    CpuPowerState, DeviceInfo, DeviceKind, FanCurve, FanCurvePoint, GpuOcConfig, HealthReport,
    KeyboardConfig, MacroDefinition, MacroStep, MonitorInfo, MouseConfig, ProfileSummary,
    TelemetrySnapshot, WindowsKeyboardState, WindowsMouseState,
};

use crate::icons;
use crate::ipc_client::{IpcClientError, ServicePipeClient};
use crate::macro_engine::{execute_steps, MacroRuntime};
use crate::theme::{
    app_root_style, card_style, headerbar_style, hero_card_style, logo_badge_style,
    nav_button_style, pill_badge_style, progress_bar_style, rule_style, secondary_button_style,
    sidebar_style, status_dot_style, window_control_style, AppThemeMode, FONT_MONO,
    FONT_MONO_BOLD, FONT_UI_BOLD, FONT_UI_SEMIBOLD,
};
use crate::views::overclock_cpu::{self, OverclockCpuState};
use crate::views::overclock_gpu::{self, OverclockGpuState};
use crate::views::peripherals::{self, PeripheralTab, PeripheralsState};
use crate::views::profiles::{self, ProfilesState};
use crate::watcher::{is_panic_hotkey_pressed, ActiveWindowWatcher};
use crate::widgets::{telemetry_chart, watchdog_modal};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    Dashboard,
    Peripherals,
    OverclockGpu,
    OverclockCpu,
    Profiles,
}

#[derive(Debug, Clone)]
pub enum Message {
    WindowIdReady(Option<window::Id>),
    DragWindow,
    MinimizeWindow,
    MaximizeWindow,
    CloseWindow,
    Navigate(Route),
    ToggleTheme,
    RefreshServiceStatus,
    TelemetryTick,
    TelemetryLoaded(Result<TelemetrySnapshot, IpcClientError>),
    WatchdogSecondTick,
    HealthLoaded(Result<HealthReport, IpcClientError>),
    DevicesLoaded(Result<Vec<DeviceInfo>, IpcClientError>),
    ProfilesLoaded(Result<Vec<ProfileSummary>, IpcClientError>),
    AppRulesLoaded(Result<Vec<AppProfileRule>, IpcClientError>),
    AuditLogsLoaded(Result<Vec<AuditLogEntry>, IpcClientError>),
    MacrosLoaded(Result<Vec<MacroDefinition>, IpcClientError>),
    AudioStateLoaded(Result<AudioDeviceState, IpcClientError>),
    MouseStateLoaded(Result<WindowsMouseState, IpcClientError>),
    KeyboardStateLoaded(Result<WindowsKeyboardState, IpcClientError>),
    MonitorsLoaded(Result<Vec<MonitorInfo>, IpcClientError>),
    CpuPowerLoaded(Result<CpuPowerState, IpcClientError>),
    SelectPeripheralTab(PeripheralTab),
    SelectMouseDevice(String),
    SelectKeyboardDevice(String),
    SetMousePointerSpeed(u8),
    ToggleMouseDisableAccel(bool),
    SetMouseScrollLines(u8),
    ToggleMouseSwapButtons(bool),
    SetMouseDpi(u16),
    ApplyMouseConfig,
    MouseApplied(Result<bool, IpcClientError>),
    SetKeyboardRepeatDelay(u8),
    SetKeyboardRepeatSpeed(u8),
    SetKeyboardRgbMode(String),
    SetKeyboardBrightness(u8),
    ApplyKeyboardConfig,
    KeyboardApplied(Result<bool, IpcClientError>),
    TestMacro(Vec<MacroStep>),
    SetMonitorRefresh(String, u32),
    MonitorRefreshApplied(Result<MonitorInfo, IpcClientError>),
    SetMasterVolume(u8),
    ToggleMasterMute(bool),
    SetMicVolume(u8),
    ToggleMicMute(bool),
    SetEqBand(usize, f32),
    ApplyEqPreset([f32; 10]),
    ApplyAudioConfig,
    AudioApplied(Result<AudioDeviceState, IpcClientError>),
    SetGpuCoreOffset(i16),
    SetGpuMemOffset(i16),
    SetGpuPowerLimit(u8),
    SetGpuTempLimit(u8),
    ToggleGpuZeroRpm(bool),
    UpdateFanCurvePoint(usize, u8, u8),
    ApplyFanCurvePreset(Vec<FanCurvePoint>),
    ApplyGpuOc,
    GpuOcApplied(Result<String, IpcClientError>),
    SetCpuPowerPlan(String),
    SetCpuMaxPct(u8),
    ToggleCpuTurbo(bool),
    ApplyCpuPower,
    CpuPowerApplied(Result<CpuPowerState, IpcClientError>),
    SetCpuPpt(u16),
    SetCpuTdc(u16),
    SetCpuEdc(u16),
    SetCpuBoost(i16),
    SetCpuPl1(u16),
    SetCpuPl2(u16),
    SetCpuVcoreOffset(i16),
    ApplyCpuOc,
    CpuOcApplied(Result<String, IpcClientError>),
    ConfirmOcStability,
    PanicResetAll,
    WatchdogActionDone(Result<(), IpcClientError>),
    ProfileNameChanged(String),
    ProfileDescChanged(String),
    CreateProfile,
    ProfileCreated(Result<ProfileSummary, IpcClientError>),
    ActivateProfile(String),
    DeleteProfile(String),
    ProfileMutated(Result<(), IpcClientError>),
    RuleExeChanged(String),
    AddAppRule,
    DeleteAppRule(String),
    AppRuleMutated(Result<(), IpcClientError>),
    ExportProfile(String),
    ProfileExported(Result<String, IpcClientError>),
    MacroNameChanged(String),
    MacroTriggerChanged(String),
    MacroKeysChanged(String),
    SaveMacro,
    DeleteMacro(String),
    MacroMutated(Result<(), IpcClientError>),
    AutoSwitchedByApp(Result<bool, IpcClientError>),
}

pub struct ControlHubApp {
    window_id: Option<window::Id>,
    route: Route,
    theme_mode: AppThemeMode,
    client: ServicePipeClient,
    health: Option<HealthReport>,
    devices: Vec<DeviceInfo>,
    profiles: Vec<ProfileSummary>,
    app_rules: Vec<AppProfileRule>,
    audit_logs: Vec<AuditLogEntry>,
    macros: Vec<MacroDefinition>,
    monitors: Vec<MonitorInfo>,
    audio_state: Option<AudioDeviceState>,
    telemetry_history: VecDeque<TelemetrySnapshot>,
    telemetry_cache: canvas::Cache,
    watchdog_countdown_s: Option<u8>,
    watcher: ActiveWindowWatcher,
    macro_runtime: MacroRuntime,
    peripherals_state: PeripheralsState,
    gpu_state: OverclockGpuState,
    cpu_state: OverclockCpuState,
    profiles_state: ProfilesState,
    last_error: Option<String>,
    loading: bool,
}

impl ControlHubApp {
    pub fn new() -> (Self, Task<Message>) {
        let client = ServicePipeClient::default();
        let app = Self {
            window_id: None,
            route: Route::Dashboard,
            theme_mode: AppThemeMode::load_persisted(),
            client: client.clone(),
            health: None,
            devices: Vec::new(),
            profiles: Vec::new(),
            app_rules: Vec::new(),
            audit_logs: Vec::new(),
            macros: Vec::new(),
            monitors: Vec::new(),
            audio_state: None,
            telemetry_history: VecDeque::with_capacity(300),
            telemetry_cache: canvas::Cache::default(),
            watchdog_countdown_s: None,
            watcher: ActiveWindowWatcher::default(),
            macro_runtime: MacroRuntime::default(),
            peripherals_state: PeripheralsState::default(),
            gpu_state: OverclockGpuState::default(),
            cpu_state: OverclockCpuState::default(),
            profiles_state: ProfilesState::default(),
            last_error: None,
            loading: true,
        };
        let task = Task::batch([
            window::get_latest().map(Message::WindowIdReady),
            Self::refresh_task(client),
        ]);
        (app, task)
    }

    pub fn theme(&self) -> Theme {
        match self.theme_mode {
            AppThemeMode::Dark => Theme::Dark,
            AppThemeMode::Light => Theme::Light,
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let telemetry_sub =
            iced::time::every(Duration::from_millis(500)).map(|_| Message::TelemetryTick);
        if self.watchdog_countdown_s.is_some() {
            let wd_sub =
                iced::time::every(Duration::from_secs(1)).map(|_| Message::WatchdogSecondTick);
            Subscription::batch([telemetry_sub, wd_sub])
        } else {
            telemetry_sub
        }
    }

    fn refresh_task(client: ServicePipeClient) -> Task<Message> {
        let c1 = client.clone();
        let c2 = client.clone();
        let c3 = client.clone();
        let c4 = client.clone();
        let c5 = client.clone();
        let c6 = client.clone();
        let c7 = client.clone();
        let c8 = client.clone();
        let c9 = client.clone();
        let c10 = client;
        Task::batch([
            Task::perform(async move { c1.fetch_health().await }, Message::HealthLoaded),
            Task::perform(async move { c2.list_devices().await }, Message::DevicesLoaded),
            Task::perform(async move { c3.list_profiles().await }, Message::ProfilesLoaded),
            Task::perform(async move { c4.get_audio_state().await }, Message::AudioStateLoaded),
            Task::perform(async move { c5.list_app_rules().await }, Message::AppRulesLoaded),
            Task::perform(async move { c6.list_audit_logs().await }, Message::AuditLogsLoaded),
            Task::perform(async move { c7.get_mouse_state().await }, Message::MouseStateLoaded),
            Task::perform(async move { c8.get_keyboard_state().await }, Message::KeyboardStateLoaded),
            Task::perform(async move { c9.list_monitors().await }, Message::MonitorsLoaded),
            Task::perform(async move { c10.get_cpu_power().await }, Message::CpuPowerLoaded),
        ])
    }

    fn active_profile_id(&self) -> String {
        self.profiles
            .iter()
            .find(|p| p.is_active)
            .map(|p| p.id.clone())
            .or_else(|| self.health.as_ref().map(|h| h.active_profile_id.clone()))
            .unwrap_or_else(|| "00000000-0000-4000-8000-000000000001".to_string())
    }

    fn active_profile_name(&self) -> &str {
        self.profiles
            .iter()
            .find(|p| p.is_active)
            .map(|p| p.name.as_str())
            .unwrap_or("Stock")
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowIdReady(id) => {
                self.window_id = id;
                Task::none()
            }
            Message::DragWindow => {
                if let Some(id) = self.window_id {
                    window::drag(id)
                } else {
                    window::get_latest().and_then(window::drag)
                }
            }
            Message::MinimizeWindow => {
                if let Some(id) = self.window_id {
                    window::minimize(id, true)
                } else {
                    Task::none()
                }
            }
            Message::MaximizeWindow => {
                if let Some(id) = self.window_id {
                    window::toggle_maximize(id)
                } else {
                    Task::none()
                }
            }
            Message::CloseWindow => {
                if let Some(id) = self.window_id {
                    window::close(id)
                } else {
                    iced::exit()
                }
            }
            Message::Navigate(route) => {
                self.route = route;
                Task::none()
            }
            Message::ToggleTheme => {
                self.theme_mode = self.theme_mode.toggle();
                self.theme_mode.persist();
                self.telemetry_cache.clear();
                self.gpu_state.fan_cache.clear();
                Task::none()
            }
            Message::RefreshServiceStatus => {
                self.loading = true;
                self.last_error = None;
                Self::refresh_task(self.client.clone())
            }
            Message::TelemetryTick => {
                if self.health.is_none() {
                    return Task::none();
                }
                if is_panic_hotkey_pressed() {
                    return self.update(Message::PanicResetAll);
                }
                self.macro_runtime.poll_and_execute(&self.macros);
                let mut tasks = Vec::with_capacity(2);
                let c1 = self.client.clone();
                tasks.push(Task::perform(
                    async move { c1.get_telemetry_snapshot().await },
                    Message::TelemetryLoaded,
                ));
                if let Some(exe) = self.watcher.poll_foreground() {
                    let c2 = self.client.clone();
                    tasks.push(Task::perform(
                        async move { c2.activate_by_app(exe).await },
                        Message::AutoSwitchedByApp,
                    ));
                }
                Task::batch(tasks)
            }
            Message::TelemetryLoaded(Ok(snap)) => {
                if self.telemetry_history.len() >= 300 {
                    self.telemetry_history.pop_front();
                }
                self.telemetry_history.push_back(snap);
                self.telemetry_cache.clear();
                self.gpu_state.fan_cache.clear();
                Task::none()
            }
            Message::TelemetryLoaded(Err(_)) => Task::none(),
            Message::WatchdogSecondTick => {
                if let Some(rem) = self.watchdog_countdown_s {
                    if rem <= 1 {
                        self.watchdog_countdown_s = None;
                        let c = self.client.clone();
                        return Task::perform(
                            async move { c.panic_reset_all().await },
                            Message::WatchdogActionDone,
                        );
                    }
                    self.watchdog_countdown_s = Some(rem - 1);
                }
                Task::none()
            }
            Message::HealthLoaded(Ok(report)) => {
                self.loading = false;
                self.last_error = None;
                let was_offline = self.health.is_none();
                self.health = Some(report);
                if was_offline && self.devices.is_empty() {
                    let c2 = self.client.clone();
                    let c3 = self.client.clone();
                    let c4 = self.client.clone();
                    let c5 = self.client.clone();
                    let c6 = self.client.clone();
                    let c7 = self.client.clone();
                    let c8 = self.client.clone();
                    let c9 = self.client.clone();
                    let c10 = self.client.clone();
                    let c11 = self.client.clone();
                    let active_pid = self.active_profile_id();
                    return Task::batch([
                        Task::perform(async move { c2.list_devices().await }, Message::DevicesLoaded),
                        Task::perform(async move { c3.list_profiles().await }, Message::ProfilesLoaded),
                        Task::perform(async move { c4.get_audio_state().await }, Message::AudioStateLoaded),
                        Task::perform(async move { c5.list_app_rules().await }, Message::AppRulesLoaded),
                        Task::perform(async move { c6.list_audit_logs().await }, Message::AuditLogsLoaded),
                        Task::perform(async move { c7.list_macros(active_pid).await }, Message::MacrosLoaded),
                        Task::perform(async move { c8.get_mouse_state().await }, Message::MouseStateLoaded),
                        Task::perform(async move { c9.get_keyboard_state().await }, Message::KeyboardStateLoaded),
                        Task::perform(async move { c10.list_monitors().await }, Message::MonitorsLoaded),
                        Task::perform(async move { c11.get_cpu_power().await }, Message::CpuPowerLoaded),
                    ]);
                }
                Task::none()
            }
            Message::HealthLoaded(Err(err)) => {
                self.loading = false;
                self.health = None;
                self.last_error = Some(err.to_string());
                Task::none()
            }
            Message::DevicesLoaded(Ok(devices)) => {
                if self.peripherals_state.selected_mouse_id.is_none() {
                    self.peripherals_state.selected_mouse_id = devices
                        .iter()
                        .find(|d| d.kind == DeviceKind::Mouse)
                        .map(|d| d.id.clone());
                }
                if self.peripherals_state.selected_keyboard_id.is_none() {
                    self.peripherals_state.selected_keyboard_id = devices
                        .iter()
                        .find(|d| d.kind == DeviceKind::Keyboard)
                        .map(|d| d.id.clone());
                }
                self.devices = devices;
                Task::none()
            }
            Message::DevicesLoaded(Err(_)) => Task::none(),
            Message::ProfilesLoaded(Ok(profiles)) => {
                self.profiles = profiles;
                let pid = self.active_profile_id();
                let c = self.client.clone();
                Task::perform(async move { c.list_macros(pid).await }, Message::MacrosLoaded)
            }
            Message::ProfilesLoaded(Err(_)) => Task::none(),
            Message::AppRulesLoaded(Ok(rules)) => {
                self.app_rules = rules;
                Task::none()
            }
            Message::AppRulesLoaded(Err(_)) => Task::none(),
            Message::AuditLogsLoaded(Ok(logs)) => {
                self.audit_logs = logs;
                Task::none()
            }
            Message::AuditLogsLoaded(Err(_)) => Task::none(),
            Message::MacrosLoaded(Ok(macros)) => {
                self.macros = macros;
                Task::none()
            }
            Message::MacrosLoaded(Err(_)) => Task::none(),
            Message::AudioStateLoaded(Ok(audio)) => {
                self.peripherals_state.master_vol_pct = audio.master_volume_pct;
                self.peripherals_state.master_muted = audio.master_muted;
                self.peripherals_state.mic_vol_pct = audio.mic_volume_pct;
                self.peripherals_state.mic_muted = audio.mic_muted;
                self.audio_state = Some(audio);
                Task::none()
            }
            Message::AudioStateLoaded(Err(_)) => Task::none(),
            Message::MouseStateLoaded(Ok(st)) => {
                self.peripherals_state.mouse_pointer_speed = st.pointer_speed;
                self.peripherals_state.mouse_disable_accel = st.disable_acceleration;
                self.peripherals_state.mouse_scroll_lines = st.scroll_lines;
                self.peripherals_state.mouse_swap_buttons = st.swap_buttons;
                Task::none()
            }
            Message::MouseStateLoaded(Err(_)) => Task::none(),
            Message::KeyboardStateLoaded(Ok(st)) => {
                self.peripherals_state.kb_repeat_delay = st.repeat_delay;
                self.peripherals_state.kb_repeat_speed = st.repeat_speed;
                Task::none()
            }
            Message::KeyboardStateLoaded(Err(_)) => Task::none(),
            Message::MonitorsLoaded(Ok(mons)) => {
                self.monitors = mons;
                Task::none()
            }
            Message::MonitorsLoaded(Err(_)) => Task::none(),
            Message::CpuPowerLoaded(Ok(st)) => {
                self.cpu_state.power_plan = st.active_plan;
                self.cpu_state.max_processor_pct = st.max_processor_pct;
                self.cpu_state.turbo_boost_enabled = st.turbo_boost_enabled;
                Task::none()
            }
            Message::CpuPowerLoaded(Err(_)) => Task::none(),
            Message::SelectPeripheralTab(tab) => {
                self.peripherals_state.active_tab = tab;
                self.peripherals_state.feedback = None;
                if tab == PeripheralTab::Monitors {
                    let c = self.client.clone();
                    return Task::perform(async move { c.list_monitors().await }, Message::MonitorsLoaded);
                }
                Task::none()
            }
            Message::SelectMouseDevice(id) => {
                self.peripherals_state.selected_mouse_id = Some(id);
                Task::none()
            }
            Message::SelectKeyboardDevice(id) => {
                self.peripherals_state.selected_keyboard_id = Some(id);
                Task::none()
            }
            Message::SetMousePointerSpeed(v) => {
                self.peripherals_state.mouse_pointer_speed = v;
                Task::none()
            }
            Message::ToggleMouseDisableAccel(b) => {
                self.peripherals_state.mouse_disable_accel = b;
                Task::none()
            }
            Message::SetMouseScrollLines(v) => {
                self.peripherals_state.mouse_scroll_lines = v;
                Task::none()
            }
            Message::ToggleMouseSwapButtons(b) => {
                self.peripherals_state.mouse_swap_buttons = b;
                Task::none()
            }
            Message::SetMouseDpi(dpi) => {
                self.peripherals_state.mouse_dpi = dpi;
                Task::none()
            }
            Message::ApplyMouseConfig => {
                let device_id = self
                    .peripherals_state
                    .selected_mouse_id
                    .clone()
                    .unwrap_or_else(|| "windows-mouse".to_string());
                let cfg = MouseConfig {
                    profile_id: self.active_profile_id(),
                    device_id,
                    pointer_speed: self.peripherals_state.mouse_pointer_speed,
                    disable_acceleration: self.peripherals_state.mouse_disable_accel,
                    scroll_lines: self.peripherals_state.mouse_scroll_lines,
                    swap_buttons: self.peripherals_state.mouse_swap_buttons,
                    dpi_stages: vec![self.peripherals_state.mouse_dpi],
                    active_stage_index: 0,
                    polling_rate_hz: self.peripherals_state.mouse_polling_hz,
                    debounce_ms: self.peripherals_state.mouse_debounce_ms,
                };
                let c = self.client.clone();
                Task::perform(async move { c.apply_mouse(cfg).await }, Message::MouseApplied)
            }
            Message::MouseApplied(Ok(hw)) => {
                let msg = if hw {
                    "Sensibilidade do Windows e DPI HID++ aplicados no mouse!"
                } else {
                    "Velocidade do ponteiro, precisão, scroll e botões aplicados no Windows!"
                };
                self.peripherals_state.feedback = Some((msg.to_string(), false));
                Task::none()
            }
            Message::MouseApplied(Err(e)) => {
                self.peripherals_state.feedback = Some((format!("Erro ao aplicar mouse: {e}"), true));
                Task::none()
            }
            Message::SetKeyboardRepeatDelay(v) => {
                self.peripherals_state.kb_repeat_delay = v;
                Task::none()
            }
            Message::SetKeyboardRepeatSpeed(v) => {
                self.peripherals_state.kb_repeat_speed = v;
                Task::none()
            }
            Message::SetKeyboardRgbMode(mode) => {
                self.peripherals_state.kb_rgb_mode = mode;
                Task::none()
            }
            Message::SetKeyboardBrightness(b) => {
                self.peripherals_state.kb_brightness_pct = b;
                Task::none()
            }
            Message::ApplyKeyboardConfig => {
                let device_id = self
                    .peripherals_state
                    .selected_keyboard_id
                    .clone()
                    .unwrap_or_else(|| "windows-keyboard".to_string());
                let cfg = KeyboardConfig {
                    profile_id: self.active_profile_id(),
                    device_id,
                    repeat_delay: self.peripherals_state.kb_repeat_delay,
                    repeat_speed: self.peripherals_state.kb_repeat_speed,
                    polling_rate_hz: self.peripherals_state.kb_polling_hz,
                    rgb_mode: self.peripherals_state.kb_rgb_mode.clone(),
                    rgb_color_hex: self.peripherals_state.kb_rgb_hex.clone(),
                    brightness_pct: self.peripherals_state.kb_brightness_pct,
                    remaps: Vec::new(),
                };
                let c = self.client.clone();
                Task::perform(async move { c.apply_keyboard(cfg).await }, Message::KeyboardApplied)
            }
            Message::KeyboardApplied(Ok(hw)) => {
                let msg = if hw {
                    "Repetição Windows e iluminação QMK/VIA aplicadas no teclado!"
                } else {
                    "Atraso e velocidade de repetição de tecla aplicados no Windows!"
                };
                self.peripherals_state.feedback = Some((msg.to_string(), false));
                Task::none()
            }
            Message::KeyboardApplied(Err(e)) => {
                self.peripherals_state.feedback = Some((format!("Erro ao aplicar teclado: {e}"), true));
                Task::none()
            }
            Message::TestMacro(steps) => {
                execute_steps(&steps);
                self.peripherals_state.feedback = Some((
                    format!("Macro disparada via SendInput ({} passos).", steps.len()),
                    false,
                ));
                Task::none()
            }
            Message::SetMonitorRefresh(device_name, refresh_hz) => {
                let c = self.client.clone();
                Task::perform(
                    async move { c.set_monitor_refresh(device_name, refresh_hz).await },
                    Message::MonitorRefreshApplied,
                )
            }
            Message::MonitorRefreshApplied(Ok(updated)) => {
                if let Some(slot) = self
                    .monitors
                    .iter_mut()
                    .find(|m| m.device_name == updated.device_name)
                {
                    *slot = updated.clone();
                } else {
                    self.monitors.push(updated.clone());
                }
                self.peripherals_state.feedback = Some((
                    format!(
                        "Monitor '{}' alterado para {} Hz!",
                        updated.friendly_name, updated.current_hz
                    ),
                    false,
                ));
                Task::none()
            }
            Message::MonitorRefreshApplied(Err(e)) => {
                self.peripherals_state.feedback =
                    Some((format!("Erro ao alterar Hz do monitor: {e}"), true));
                Task::none()
            }
            Message::SetMasterVolume(v) => {
                self.peripherals_state.master_vol_pct = v;
                Task::none()
            }
            Message::ToggleMasterMute(m) => {
                self.peripherals_state.master_muted = m;
                Task::none()
            }
            Message::SetMicVolume(v) => {
                self.peripherals_state.mic_vol_pct = v;
                Task::none()
            }
            Message::ToggleMicMute(m) => {
                self.peripherals_state.mic_muted = m;
                Task::none()
            }
            Message::SetEqBand(idx, val) => {
                if idx < 10 {
                    self.peripherals_state.eq_bands_db[idx] = val;
                }
                Task::none()
            }
            Message::ApplyEqPreset(bands) => {
                self.peripherals_state.eq_bands_db = bands;
                Task::none()
            }
            Message::ApplyAudioConfig => {
                let cfg = AudioConfig {
                    profile_id: self.active_profile_id(),
                    master_volume_pct: self.peripherals_state.master_vol_pct,
                    master_muted: self.peripherals_state.master_muted,
                    mic_volume_pct: self.peripherals_state.mic_vol_pct,
                    mic_muted: self.peripherals_state.mic_muted,
                    sidetone_pct: self.peripherals_state.sidetone_pct,
                    eq_bands_db: self.peripherals_state.eq_bands_db,
                };
                let c = self.client.clone();
                Task::perform(async move { c.apply_audio(cfg).await }, Message::AudioApplied)
            }
            Message::AudioApplied(Ok(audio)) => {
                self.audio_state = Some(audio);
                self.peripherals_state.feedback =
                    Some(("Áudio Windows e filtro EQ 10 bandas aplicados!".to_string(), false));
                Task::none()
            }
            Message::AudioApplied(Err(e)) => {
                self.peripherals_state.feedback = Some((format!("Erro ao aplicar áudio: {e}"), true));
                Task::none()
            }
            Message::SetGpuCoreOffset(v) => {
                self.gpu_state.core_offset_mhz = v;
                Task::none()
            }
            Message::SetGpuMemOffset(v) => {
                self.gpu_state.mem_offset_mhz = v;
                Task::none()
            }
            Message::SetGpuPowerLimit(v) => {
                self.gpu_state.power_limit_pct = v;
                Task::none()
            }
            Message::SetGpuTempLimit(v) => {
                self.gpu_state.temp_limit_c = v;
                Task::none()
            }
            Message::ToggleGpuZeroRpm(v) => {
                self.gpu_state.zero_rpm = v;
                Task::none()
            }
            Message::UpdateFanCurvePoint(idx, temp_c, duty) => {
                if idx < self.gpu_state.fan_points.len() {
                    let min_t = if idx == 0 {
                        30
                    } else {
                        self.gpu_state.fan_points[idx - 1].temp_c + 1
                    };
                    let max_t = if idx + 1 >= self.gpu_state.fan_points.len() {
                        100
                    } else {
                        self.gpu_state.fan_points[idx + 1].temp_c - 1
                    };
                    let clamped_t = temp_c.clamp(min_t, max_t.max(min_t));
                    self.gpu_state.fan_points[idx].temp_c = clamped_t;
                    self.gpu_state.fan_points[idx].duty_percent = duty;
                    self.gpu_state.fan_cache.clear();
                }
                Task::none()
            }
            Message::ApplyFanCurvePreset(pts) => {
                self.gpu_state.fan_points = pts;
                self.gpu_state.fan_cache.clear();
                Task::none()
            }
            Message::ApplyGpuOc => {
                let Some(gpu) = self.devices.iter().find(|d| d.kind == DeviceKind::Gpu) else {
                    return Task::none();
                };
                let supports_fan = gpu
                    .capabilities
                    .get("supports_fan_control")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let cfg = GpuOcConfig {
                    profile_id: self.active_profile_id(),
                    device_id: gpu.id.clone(),
                    core_clock_offset_mhz: self.gpu_state.core_offset_mhz,
                    mem_clock_offset_mhz: self.gpu_state.mem_offset_mhz,
                    power_limit_percent: self.gpu_state.power_limit_pct,
                    temp_limit_celsius: self.gpu_state.temp_limit_c,
                    voltage_offset_mv: 0,
                    zero_rpm_enabled: supports_fan && self.gpu_state.zero_rpm,
                    fan_curve: supports_fan.then(|| FanCurve {
                        fan_index: 0,
                        hysteresis_celsius: 3,
                        step_delay_ms: 1000,
                        points: self.gpu_state.fan_points.clone(),
                    }),
                    require_confirmation: true,
                };
                let c = self.client.clone();
                Task::perform(async move { c.apply_gpu_oc(cfg).await }, Message::GpuOcApplied)
            }
            Message::GpuOcApplied(Ok(status)) => {
                if status == "pending_verification" {
                    self.watchdog_countdown_s = Some(30);
                }
                self.gpu_state.feedback = Some((
                    "Overclock GPU aplicado via NVML! Confirme estabilidade.".to_string(),
                    false,
                ));
                Task::none()
            }
            Message::GpuOcApplied(Err(e)) => {
                self.gpu_state.feedback = Some((format!("Erro GPU OC: {e}"), true));
                Task::none()
            }
            Message::SetCpuPowerPlan(plan) => {
                self.cpu_state.power_plan = plan;
                Task::none()
            }
            Message::SetCpuMaxPct(pct) => {
                self.cpu_state.max_processor_pct = pct;
                Task::none()
            }
            Message::ToggleCpuTurbo(enabled) => {
                self.cpu_state.turbo_boost_enabled = enabled;
                Task::none()
            }
            Message::ApplyCpuPower => {
                let cfg = CpuPowerConfig {
                    profile_id: self.active_profile_id(),
                    power_plan: self.cpu_state.power_plan.clone(),
                    max_processor_pct: self.cpu_state.max_processor_pct,
                    turbo_boost_enabled: self.cpu_state.turbo_boost_enabled,
                };
                let c = self.client.clone();
                Task::perform(async move { c.apply_cpu_power(cfg).await }, Message::CpuPowerApplied)
            }
            Message::CpuPowerApplied(Ok(st)) => {
                self.cpu_state.power_plan = st.active_plan.clone();
                self.cpu_state.max_processor_pct = st.max_processor_pct;
                self.cpu_state.turbo_boost_enabled = st.turbo_boost_enabled;
                self.cpu_state.feedback = Some((
                    format!(
                        "Energia CPU aplicada no Windows: plano '{}' | Máx {}% | Turbo {}",
                        st.active_plan,
                        st.max_processor_pct,
                        if st.turbo_boost_enabled { "ON" } else { "OFF" }
                    ),
                    false,
                ));
                Task::none()
            }
            Message::CpuPowerApplied(Err(e)) => {
                self.cpu_state.feedback = Some((format!("Erro Energia CPU: {e}"), true));
                Task::none()
            }
            Message::SetCpuPpt(v) => {
                self.cpu_state.ppt_watts = v;
                Task::none()
            }
            Message::SetCpuTdc(v) => {
                self.cpu_state.tdc_amps = v;
                Task::none()
            }
            Message::SetCpuEdc(v) => {
                self.cpu_state.edc_amps = v;
                Task::none()
            }
            Message::SetCpuBoost(v) => {
                self.cpu_state.boost_override_mhz = v;
                Task::none()
            }
            Message::SetCpuPl1(v) => {
                self.cpu_state.pl1_watts = v;
                Task::none()
            }
            Message::SetCpuPl2(v) => {
                self.cpu_state.pl2_watts = v;
                Task::none()
            }
            Message::SetCpuVcoreOffset(v) => {
                self.cpu_state.core_voltage_offset_mv = v;
                Task::none()
            }
            Message::ApplyCpuOc => {
                let vendor = self
                    .devices
                    .iter()
                    .find(|d| d.kind == DeviceKind::Cpu)
                    .and_then(|c| c.capabilities.get("vendor").and_then(|v| v.as_str()))
                    .unwrap_or("intel")
                    .to_string();
                let cfg = CpuOcConfig {
                    profile_id: self.active_profile_id(),
                    vendor: vendor.clone(),
                    ppt_watts: (vendor == "amd").then_some(self.cpu_state.ppt_watts),
                    tdc_amps: (vendor == "amd").then_some(self.cpu_state.tdc_amps),
                    edc_amps: (vendor == "amd").then_some(self.cpu_state.edc_amps),
                    boost_override_mhz: (vendor == "amd").then_some(self.cpu_state.boost_override_mhz),
                    pl1_watts: (vendor != "amd").then_some(self.cpu_state.pl1_watts),
                    pl2_watts: (vendor != "amd").then_some(self.cpu_state.pl2_watts),
                    core_voltage_offset_mv: self.cpu_state.core_voltage_offset_mv,
                    per_core_offsets: Vec::new(),
                };
                let c = self.client.clone();
                Task::perform(async move { c.apply_cpu_oc(cfg).await }, Message::CpuOcApplied)
            }
            Message::CpuOcApplied(Ok(status)) => {
                if status == "pending_verification" {
                    self.watchdog_countdown_s = Some(30);
                }
                self.cpu_state.feedback = Some((
                    "Overclock CPU aplicado! Confirme estabilidade.".to_string(),
                    false,
                ));
                Task::none()
            }
            Message::CpuOcApplied(Err(e)) => {
                self.cpu_state.feedback = Some((format!("Bloqueado / Erro CPU OC: {e}"), true));
                Task::none()
            }
            Message::ConfirmOcStability => {
                self.watchdog_countdown_s = None;
                let c = self.client.clone();
                Task::perform(
                    async move { c.confirm_oc_stability().await },
                    Message::WatchdogActionDone,
                )
            }
            Message::PanicResetAll => {
                self.watchdog_countdown_s = None;
                self.gpu_state.core_offset_mhz = 0;
                self.gpu_state.mem_offset_mhz = 0;
                self.gpu_state.power_limit_pct = 100;
                self.cpu_state.core_voltage_offset_mv = 0;
                self.cpu_state.boost_override_mhz = 0;
                let c = self.client.clone();
                Task::perform(
                    async move { c.panic_reset_all().await },
                    Message::WatchdogActionDone,
                )
            }
            Message::WatchdogActionDone(Ok(())) => {
                self.gpu_state.feedback =
                    Some(("Estado do Watchdog atualizado (Stock restaurado)!".to_string(), false));
                Self::refresh_task(self.client.clone())
            }
            Message::WatchdogActionDone(Err(e)) => {
                self.gpu_state.feedback = Some((format!("Erro Watchdog: {e}"), true));
                Task::none()
            }
            Message::ProfileNameChanged(v) => {
                self.profiles_state.new_name = v;
                Task::none()
            }
            Message::ProfileDescChanged(v) => {
                self.profiles_state.new_description = v;
                Task::none()
            }
            Message::CreateProfile => {
                let name = self.profiles_state.new_name.clone();
                let desc = self.profiles_state.new_description.clone();
                let c = self.client.clone();
                Task::perform(async move { c.create_profile(name, desc).await }, Message::ProfileCreated)
            }
            Message::ProfileCreated(Ok(_)) => {
                self.profiles_state.new_name.clear();
                self.profiles_state.new_description.clear();
                self.profiles_state.feedback = Some("Perfil criado!".to_string());
                let c = self.client.clone();
                Task::perform(async move { c.list_profiles().await }, Message::ProfilesLoaded)
            }
            Message::ProfileCreated(Err(e)) => {
                self.profiles_state.feedback = Some(format!("Erro ao criar perfil: {e}"));
                Task::none()
            }
            Message::ActivateProfile(id) => {
                let c = self.client.clone();
                Task::perform(async move { c.activate_profile(id).await }, Message::ProfileMutated)
            }
            Message::DeleteProfile(id) => {
                let c = self.client.clone();
                Task::perform(async move { c.delete_profile(id).await }, Message::ProfileMutated)
            }
            Message::ProfileMutated(Ok(())) => {
                let c = self.client.clone();
                Task::perform(async move { c.list_profiles().await }, Message::ProfilesLoaded)
            }
            Message::ProfileMutated(Err(e)) => {
                self.profiles_state.feedback = Some(format!("Erro no perfil: {e}"));
                Task::none()
            }
            Message::RuleExeChanged(v) => {
                self.profiles_state.new_rule_exe = v;
                Task::none()
            }
            Message::AddAppRule => {
                let exe = self.profiles_state.new_rule_exe.clone();
                let pid = self.active_profile_id();
                let c = self.client.clone();
                Task::perform(
                    async move { c.add_app_rule(pid, exe).await.map(|_| ()) },
                    Message::AppRuleMutated,
                )
            }
            Message::DeleteAppRule(id) => {
                let c = self.client.clone();
                Task::perform(async move { c.delete_app_rule(id).await }, Message::AppRuleMutated)
            }
            Message::AppRuleMutated(Ok(())) => {
                self.profiles_state.new_rule_exe.clear();
                let c = self.client.clone();
                Task::perform(async move { c.list_app_rules().await }, Message::AppRulesLoaded)
            }
            Message::AppRuleMutated(Err(e)) => {
                self.profiles_state.feedback = Some(format!("Erro na regra: {e}"));
                Task::none()
            }
            Message::ExportProfile(id) => {
                let c = self.client.clone();
                Task::perform(async move { c.export_profile(id).await }, Message::ProfileExported)
            }
            Message::ProfileExported(Ok(path)) => {
                self.profiles_state.feedback = Some(format!("Perfil exportado: {path}"));
                Task::none()
            }
            Message::ProfileExported(Err(e)) => {
                self.profiles_state.feedback = Some(format!("Erro ao exportar: {e}"));
                Task::none()
            }
            Message::MacroNameChanged(v) => {
                self.peripherals_state.macro_name = v;
                Task::none()
            }
            Message::MacroTriggerChanged(v) => {
                self.peripherals_state.macro_trigger = v;
                Task::none()
            }
            Message::MacroKeysChanged(v) => {
                self.peripherals_state.macro_keys = v;
                Task::none()
            }
            Message::SaveMacro => {
                let pid = self.active_profile_id();
                let name = self.peripherals_state.macro_name.clone();
                let trigger = self.peripherals_state.macro_trigger.clone();
                let keys = self.peripherals_state.macro_keys.clone();
                let c = self.client.clone();
                Task::perform(
                    async move { c.save_macro(pid, name, trigger, keys).await.map(|_| ()) },
                    Message::MacroMutated,
                )
            }
            Message::DeleteMacro(id) => {
                let c = self.client.clone();
                Task::perform(async move { c.delete_macro(id).await }, Message::MacroMutated)
            }
            Message::MacroMutated(Ok(())) => {
                self.peripherals_state.macro_name.clear();
                self.peripherals_state.macro_trigger.clear();
                self.peripherals_state.macro_keys.clear();
                self.peripherals_state.feedback = Some(("Macro atualizada!".to_string(), false));
                let pid = self.active_profile_id();
                let c = self.client.clone();
                Task::perform(async move { c.list_macros(pid).await }, Message::MacrosLoaded)
            }
            Message::MacroMutated(Err(e)) => {
                self.peripherals_state.feedback = Some((format!("Erro na macro: {e}"), true));
                Task::none()
            }
            Message::AutoSwitchedByApp(Ok(true)) => {
                let c = self.client.clone();
                Task::perform(async move { c.list_profiles().await }, Message::ProfilesLoaded)
            }
            Message::AutoSwitchedByApp(_) => Task::none(),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let mode = self.theme_mode;
        let t = mode.tokens();

        // Barra superior CSD estilo Linux (arrastável)
        let (status_color, status_text) = if self.health.is_some() {
            (t.status_ok, "ONLINE")
        } else {
            (t.status_err, "OFFLINE")
        };
        let status_dot = row![
            container(Space::new(8, 8)).style(status_dot_style(status_color)),
            text(status_text).size(11).font(FONT_MONO_BOLD).color(status_color),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let drag_region = mouse_area(
            row![
                container(text("CH").size(11).font(FONT_MONO_BOLD))
                    .padding([3, 7])
                    .style(logo_badge_style(mode)),
                text("ControlHub").size(13).font(FONT_UI_BOLD),
                text(format!("// {}", route_slug(self.route)))
                    .size(12)
                    .font(FONT_MONO)
                    .color(t.text_muted),
                horizontal_space(),
                container(status_dot)
                    .padding([3, 9])
                    .style(pill_badge_style(mode)),
                container(
                    text(format!("PERFIL: {}", self.active_profile_name()))
                        .size(11)
                        .font(FONT_MONO)
                )
                .padding([3, 9])
                .style(pill_badge_style(mode)),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Length::Fill),
        )
        .on_press(Message::DragWindow);

        let theme_icon = match mode {
            AppThemeMode::Dark => icons::sun(13.0, t.text_primary),
            AppThemeMode::Light => icons::moon(13.0, t.text_primary),
        };

        let headerbar = container(
            row![
                drag_region,
                button(
                    row![theme_icon, text(mode.label()).size(11).font(FONT_MONO_BOLD)]
                        .spacing(6)
                        .align_y(Alignment::Center),
                )
                .padding([5, 10])
                .style(secondary_button_style(mode))
                .on_press(Message::ToggleTheme),
                button(icons::minimize(13.0, t.text_muted))
                    .padding([6, 10])
                    .style(window_control_style(mode, false))
                    .on_press(Message::MinimizeWindow),
                button(icons::maximize(13.0, t.text_muted))
                    .padding([6, 10])
                    .style(window_control_style(mode, false))
                    .on_press(Message::MaximizeWindow),
                button(icons::close(13.0, t.text_primary))
                    .padding([6, 10])
                    .style(window_control_style(mode, true))
                    .on_press(Message::CloseWindow),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([8, 14])
        .width(Length::Fill)
        .style(headerbar_style(mode));

        let sidebar = container(
            column![
                text("MONITORAMENTO").size(10).font(FONT_MONO).color(t.text_muted),
                nav_button("Dashboard", Route::Dashboard, self.route, mode),
                rule::Rule::horizontal(1).style(rule_style(mode)),
                text("HARDWARE").size(10).font(FONT_MONO).color(t.text_muted),
                nav_button("Periféricos", Route::Peripherals, self.route, mode),
                nav_button("Overclock GPU", Route::OverclockGpu, self.route, mode),
                nav_button("Overclock CPU", Route::OverclockCpu, self.route, mode),
                rule::Rule::horizontal(1).style(rule_style(mode)),
                text("AUTOMAÇÃO").size(10).font(FONT_MONO).color(t.text_muted),
                nav_button("Perfis & Apps", Route::Profiles, self.route, mode),
                vertical_space(),
                rule::Rule::horizontal(1).style(rule_style(mode)),
                container(
                    column![
                        text("HOTKEY DE PÂNICO").size(10).font(FONT_MONO).color(t.text_muted),
                        text("Ctrl + Shift + Alt + R").size(11).font(FONT_MONO_BOLD),
                    ]
                    .spacing(2),
                )
                .padding([8, 4]),
            ]
            .spacing(8)
            .padding(16),
        )
        .width(220)
        .height(Length::Fill)
        .style(sidebar_style(mode));

        let content = container(self.view_route())
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(24);

        container(column![headerbar, row![sidebar, content]])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(app_root_style(mode))
            .into()
    }

    fn view_route(&self) -> Element<'_, Message> {
        let mode = self.theme_mode;
        let t = mode.tokens();
        let header = row![
            column![
                text(route_title(self.route)).size(24).font(FONT_UI_BOLD),
                text(route_subtitle(self.route)).size(12).color(t.text_muted),
            ]
            .spacing(2),
            horizontal_space(),
            button(
                row![
                    icons::refresh(13.0, t.text_primary),
                    text(if self.loading {
                        "Sincronizando..."
                    } else {
                        "Atualizar Hardware"
                    })
                    .size(12)
                    .font(FONT_UI_SEMIBOLD),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8, 14])
            .style(secondary_button_style(mode))
            .on_press(Message::RefreshServiceStatus),
        ]
        .align_y(Alignment::Center);

        let live_gpu_temp = self.telemetry_history.back().and_then(|s| s.gpu_temp_c);
        let live_gpu_power = self.telemetry_history.back().and_then(|s| s.gpu_power_w);

        let body: Element<'_, Message> = match self.route {
            Route::Dashboard => self.view_dashboard(),
            Route::Peripherals => peripherals::view(
                &self.peripherals_state,
                &self.devices,
                &self.monitors,
                self.audio_state.as_ref(),
                &self.macros,
                mode,
            ),
            Route::OverclockGpu => overclock_gpu::view(
                &self.gpu_state,
                &self.devices,
                live_gpu_temp,
                live_gpu_power,
                self.watchdog_countdown_s.is_some(),
                mode,
            ),
            Route::OverclockCpu => overclock_cpu::view(
                &self.cpu_state,
                &self.devices,
                self.watchdog_countdown_s.is_some(),
                mode,
            ),
            Route::Profiles => {
                profiles::view(&self.profiles_state, &self.profiles, &self.app_rules, mode)
            }
        };

        let mut layout = column![header].spacing(18);
        if let Some(rem) = self.watchdog_countdown_s {
            layout = layout.push(watchdog_modal::view(rem, live_gpu_temp, mode));
        }
        layout.push(body).into()
    }

    fn view_dashboard(&self) -> Element<'_, Message> {
        let mode = self.theme_mode;
        let t = mode.tokens();
        let latest = self.telemetry_history.back();

        let cpu_mhz = latest.and_then(|s| s.cpu_avg_clock_mhz).unwrap_or(0);
        let cpu_usage = latest.and_then(|s| s.cpu_usage_pct).unwrap_or(0);
        let gpu_temp = latest.and_then(|s| s.gpu_temp_c).unwrap_or(0.0);
        let gpu_clock = latest.and_then(|s| s.gpu_core_clock_mhz).unwrap_or(0);
        let gpu_mem = latest.and_then(|s| s.gpu_mem_clock_mhz).unwrap_or(0);
        let gpu_power = latest.and_then(|s| s.gpu_power_w);
        let gpu_util = latest.and_then(|s| s.gpu_utilization_pct).unwrap_or(0);
        let gpu_sub = match gpu_power {
            Some(w) if w > 0.0 => format!("VRAM: {gpu_mem} MHz • {w:.1} W"),
            _ => format!("VRAM: {gpu_mem} MHz"),
        };

        let metrics_row = row![
            metric_tile(
                "CPU CLOCK",
                if cpu_mhz > 0 { format!("{cpu_mhz} MHz") } else { "N/D".to_string() },
                cpu_usage as f32,
                &format!("Carga CPU: {cpu_usage}%"),
                mode,
            ),
            metric_tile(
                "GPU TEMP",
                if gpu_temp > 0.0 { format!("{gpu_temp:.1} °C") } else { "N/D".to_string() },
                gpu_temp.clamp(0.0, 100.0),
                "Sensor térmico NVAPI",
                mode,
            ),
            metric_tile(
                "GPU CLOCK",
                if gpu_clock > 0 { format!("{gpu_clock} MHz") } else { "N/D".to_string() },
                (gpu_clock as f32 / 2800.0 * 100.0).clamp(0.0, 100.0),
                &gpu_sub,
                mode,
            ),
            metric_tile(
                "CARGA GPU",
                format!("{gpu_util}%"),
                gpu_util as f32,
                &format!("{} dispositivos", self.devices.len()),
                mode,
            ),
        ]
        .spacing(12);

        let mut min_t: Option<f32> = None;
        let mut max_t: Option<f32> = None;
        for temp in self.telemetry_history.iter().filter_map(|s| s.gpu_temp_c) {
            min_t = Some(min_t.map_or(temp, |m| m.min(temp)));
            max_t = Some(max_t.map_or(temp, |m| m.max(temp)));
        }

        let live_temp_badge = if gpu_temp > 0.0 {
            format!("ATUAL {gpu_temp:.1}°C")
        } else {
            "ATUAL --°C".to_string()
        };
        let min_badge = min_t
            .map(|v| format!("MIN {v:.1}°C"))
            .unwrap_or_else(|| "MIN --°C".to_string());
        let max_badge = max_t
            .map(|v| format!("PICO {v:.1}°C"))
            .unwrap_or_else(|| "PICO --°C".to_string());

        let chart_card = container(
            column![
                row![
                    text("CURVA TÉRMICA GPU (500ms)").size(12).font(FONT_MONO).color(t.text_muted),
                    horizontal_space(),
                    container(text(min_badge).size(11).font(FONT_MONO).color(t.text_muted))
                        .padding([3, 8])
                        .style(pill_badge_style(mode)),
                    container(text(live_temp_badge).size(11).font(FONT_MONO_BOLD))
                        .padding([3, 9])
                        .style(pill_badge_style(mode)),
                    container(text(max_badge).size(11).font(FONT_MONO).color(t.text_muted))
                        .padding([3, 8])
                        .style(pill_badge_style(mode)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                telemetry_chart::view(&self.telemetry_history, &self.telemetry_cache, mode),
            ]
            .spacing(10),
        )
        .padding(18)
        .width(Length::Fill)
        .style(card_style(mode));

        // Coluna Esquerda: Inventário de Hardware
        let mut dev_col = column![text("HARDWARE & PERIFÉRICOS").size(11).font(FONT_MONO).color(t.text_muted)]
            .spacing(8)
            .width(Length::FillPortion(3));
        if self.devices.is_empty() {
            dev_col = dev_col.push(
                container(
                    text(self.last_error.as_deref().unwrap_or("Nenhum dispositivo listado."))
                        .size(13)
                        .color(t.text_muted),
                )
                .padding(14)
                .width(Length::Fill)
                .style(card_style(mode)),
            );
        } else {
            for d in &self.devices {
                let tag = match d.kind {
                    DeviceKind::Keyboard => "TECLADO",
                    DeviceKind::Mouse => "MOUSE",
                    DeviceKind::Headset => "ÁUDIO",
                    DeviceKind::Gpu => "GPU",
                    DeviceKind::Cpu => "CPU",
                };
                dev_col = dev_col.push(
                    container(
                        row![
                            container(text(tag).size(10).font(FONT_MONO_BOLD))
                                .padding([3, 8])
                                .style(pill_badge_style(mode)),
                            text(&d.display_name).size(13).font(FONT_UI_SEMIBOLD),
                            horizontal_space(),
                            text(format!("{}:{}", d.vendor_id, d.product_id))
                                .size(11)
                                .font(FONT_MONO)
                                .color(t.text_muted),
                        ]
                        .spacing(10)
                        .align_y(Alignment::Center),
                    )
                    .padding(12)
                    .width(Length::Fill)
                    .style(card_style(mode)),
                );
            }
        }

        // Coluna Direita: Saúde & Auditoria
        let health_info = if let Some(h) = &self.health {
            format!(
                "v{} • WAL {} • Watchdog {:?}",
                h.service_version,
                if h.sqlite_ok { "OK" } else { "ERR" },
                h.watchdog_status
            )
        } else {
            "ControlHubService offline".to_string()
        };

        let mut audit_col = column![
            text("SISTEMA & AUDITORIA").size(11).font(FONT_MONO).color(t.text_muted),
            container(
                column![
                    text(health_info).size(12).font(FONT_MONO),
                    rule::Rule::horizontal(1).style(rule_style(mode)),
                ]
                .spacing(8),
            )
            .padding(14)
            .width(Length::Fill)
            .style(card_style(mode)),
        ]
        .spacing(8)
        .width(Length::FillPortion(2));

        let mut logs_box = column![].spacing(6);
        if self.audit_logs.is_empty() {
            logs_box = logs_box.push(
                text("Nenhum evento registrado ainda.").size(12).font(FONT_MONO).color(t.text_muted),
            );
        } else {
            for log in self.audit_logs.iter().take(6) {
                logs_box = logs_box.push(
                    text(format!("{} • {}", log.action, log.outcome))
                        .size(11)
                        .font(FONT_MONO)
                        .color(t.text_muted),
                );
            }
        }
        audit_col = audit_col.push(
            container(logs_box)
                .padding(14)
                .width(Length::Fill)
                .style(card_style(mode)),
        );

        scrollable(
            column![metrics_row, chart_card, row![dev_col, audit_col].spacing(14)].spacing(16),
        )
        .height(Length::Fill)
        .into()
    }
}

fn metric_tile<'a>(
    label: &'a str,
    value: String,
    progress_pct: f32,
    subtitle: &str,
    mode: AppThemeMode,
) -> Element<'a, Message> {
    let t = mode.tokens();
    container(
        column![
            text(label).size(10).font(FONT_MONO).color(t.text_muted),
            text(value).size(24).font(FONT_MONO_BOLD),
            progress_bar(0.0..=100.0, progress_pct)
                .height(4)
                .style(progress_bar_style(mode)),
            text(subtitle.to_string()).size(11).color(t.text_muted),
        ]
        .spacing(8),
    )
    .padding(16)
    .width(Length::FillPortion(1))
    .style(hero_card_style(mode))
    .into()
}

fn nav_button(
    label: &str,
    target: Route,
    active: Route,
    mode: AppThemeMode,
) -> Element<'_, Message> {
    let is_active = target == active;
    let t = mode.tokens();
    let icon_color = if is_active { t.accent_fg } else { t.text_primary };
    let icon = match target {
        Route::Dashboard => icons::dashboard(15.0, icon_color),
        Route::Peripherals => icons::peripherals(15.0, icon_color),
        Route::OverclockGpu => icons::gpu(15.0, icon_color),
        Route::OverclockCpu => icons::cpu(15.0, icon_color),
        Route::Profiles => icons::profiles(15.0, icon_color),
    };

    button(
        row![icon, text(label).size(13).font(FONT_UI_SEMIBOLD)]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([9, 12])
    .style(nav_button_style(mode, is_active))
    .on_press(Message::Navigate(target))
    .into()
}

fn route_slug(route: Route) -> &'static str {
    match route {
        Route::Dashboard => "dashboard",
        Route::Peripherals => "peripherals",
        Route::OverclockGpu => "gpu-tuning",
        Route::OverclockCpu => "cpu-tuning",
        Route::Profiles => "profiles",
    }
}

fn route_title(route: Route) -> &'static str {
    match route {
        Route::Dashboard => "Monitoramento & Sistema",
        Route::Peripherals => "Hub de Periféricos & Áudio",
        Route::OverclockGpu => "Overclocking & Curva GPU",
        Route::OverclockCpu => "Tuning & Energia CPU",
        Route::Profiles => "Perfis & Automação",
    }
}

fn route_subtitle(route: Route) -> &'static str {
    match route {
        Route::Dashboard => "Telemetria em tempo real via Named Pipe e inventário USB/PCI",
        Route::Peripherals => "Mouse HID, teclado QMK/VIA e mixer paramétrico de 10 bandas",
        Route::OverclockGpu => "Ajuste de clocks, limite de energia e curva térmica com Watchdog 30s",
        Route::OverclockCpu => "Limites PBO2 / PL1-PL2 e tensão via driver assinado PawnIO",
        Route::Profiles => "Perfis unificados e troca automática por aplicativo em foco",
    }
}
