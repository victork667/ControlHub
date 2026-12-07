use std::collections::VecDeque;
use std::time::Duration;

use iced::widget::{button, canvas, column, container, horizontal_space, row, scrollable, text};
use iced::{Alignment, Element, Length, Subscription, Task};
use shared_types::{
    AppProfileRule, AudioConfig, AudioDeviceState, AuditLogEntry, CpuOcConfig, DeviceInfo,
    DeviceKind, FanCurve, GpuOcConfig, HealthReport, KeyboardConfig, MouseConfig, ProfileSummary,
    TelemetrySnapshot,
};

use crate::ipc_client::{IpcClientError, ServicePipeClient};
use crate::theme::{
    app_root_style, card_style, sidebar_style, ACCENT_CYAN, STATUS_ERR, STATUS_OK, TEXT_MUTED,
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
    Navigate(Route),
    RefreshServiceStatus,
    TelemetryTick,
    TelemetryLoaded(Result<TelemetrySnapshot, IpcClientError>),
    WatchdogSecondTick,
    HealthLoaded(Result<HealthReport, IpcClientError>),
    DevicesLoaded(Result<Vec<DeviceInfo>, IpcClientError>),
    ProfilesLoaded(Result<Vec<ProfileSummary>, IpcClientError>),
    AppRulesLoaded(Result<Vec<AppProfileRule>, IpcClientError>),
    AuditLogsLoaded(Result<Vec<AuditLogEntry>, IpcClientError>),
    AudioStateLoaded(Result<AudioDeviceState, IpcClientError>),
    SelectPeripheralTab(PeripheralTab),
    SelectMouseDevice(String),
    SelectKeyboardDevice(String),
    SetMouseDpi(u16),
    SetMousePolling(u16),
    SetMouseDebounce(u8),
    ApplyMouseConfig,
    MouseApplied(Result<bool, IpcClientError>),
    SetKeyboardPolling(u16),
    SetKeyboardRgbMode(String),
    SetKeyboardBrightness(u8),
    ApplyKeyboardConfig,
    KeyboardApplied(Result<bool, IpcClientError>),
    SetMasterVolume(u8),
    ToggleMasterMute(bool),
    SetMicVolume(u8),
    ToggleMicMute(bool),
    SetEqBand(usize, f32),
    ApplyAudioConfig,
    AudioApplied(Result<AudioDeviceState, IpcClientError>),
    SetGpuCoreOffset(i16),
    SetGpuMemOffset(i16),
    SetGpuPowerLimit(u8),
    SetGpuTempLimit(u8),
    ToggleGpuZeroRpm(bool),
    UpdateFanCurvePoint(usize, u8, u8),
    ApplyGpuOc,
    GpuOcApplied(Result<String, IpcClientError>),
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
    AutoSwitchedByApp(Result<bool, IpcClientError>),
}

pub struct ControlHubApp {
    route: Route,
    client: ServicePipeClient,
    health: Option<HealthReport>,
    devices: Vec<DeviceInfo>,
    profiles: Vec<ProfileSummary>,
    app_rules: Vec<AppProfileRule>,
    audit_logs: Vec<AuditLogEntry>,
    audio_state: Option<AudioDeviceState>,
    telemetry_history: VecDeque<TelemetrySnapshot>,
    telemetry_cache: canvas::Cache,
    watchdog_countdown_s: Option<u8>,
    watcher: ActiveWindowWatcher,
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
            route: Route::Dashboard,
            client: client.clone(),
            health: None,
            devices: Vec::new(),
            profiles: Vec::new(),
            app_rules: Vec::new(),
            audit_logs: Vec::new(),
            audio_state: None,
            telemetry_history: VecDeque::with_capacity(300),
            telemetry_cache: canvas::Cache::default(),
            watchdog_countdown_s: None,
            watcher: ActiveWindowWatcher::default(),
            peripherals_state: PeripheralsState::default(),
            gpu_state: OverclockGpuState::default(),
            cpu_state: OverclockCpuState::default(),
            profiles_state: ProfilesState::default(),
            last_error: None,
            loading: true,
        };
        let task = Self::refresh_task(client);
        (app, task)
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
        let c6 = client;
        Task::batch([
            Task::perform(async move { c1.fetch_health().await }, Message::HealthLoaded),
            Task::perform(async move { c2.list_devices().await }, Message::DevicesLoaded),
            Task::perform(async move { c3.list_profiles().await }, Message::ProfilesLoaded),
            Task::perform(async move { c4.get_audio_state().await }, Message::AudioStateLoaded),
            Task::perform(async move { c5.list_app_rules().await }, Message::AppRulesLoaded),
            Task::perform(async move { c6.list_audit_logs().await }, Message::AuditLogsLoaded),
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

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Navigate(route) => {
                self.route = route;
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
                    return Task::batch([
                        Task::perform(async move { c2.list_devices().await }, Message::DevicesLoaded),
                        Task::perform(async move { c3.list_profiles().await }, Message::ProfilesLoaded),
                        Task::perform(async move { c4.get_audio_state().await }, Message::AudioStateLoaded),
                        Task::perform(async move { c5.list_app_rules().await }, Message::AppRulesLoaded),
                        Task::perform(async move { c6.list_audit_logs().await }, Message::AuditLogsLoaded),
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
                Task::none()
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
            Message::AudioStateLoaded(Ok(audio)) => {
                self.peripherals_state.master_vol_pct = audio.master_volume_pct;
                self.peripherals_state.master_muted = audio.master_muted;
                self.peripherals_state.mic_vol_pct = audio.mic_volume_pct;
                self.peripherals_state.mic_muted = audio.mic_muted;
                self.audio_state = Some(audio);
                Task::none()
            }
            Message::AudioStateLoaded(Err(_)) => Task::none(),
            Message::SelectPeripheralTab(tab) => {
                self.peripherals_state.active_tab = tab;
                self.peripherals_state.feedback = None;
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
            Message::SetMouseDpi(dpi) => {
                self.peripherals_state.mouse_dpi = dpi;
                Task::none()
            }
            Message::SetMousePolling(hz) => {
                self.peripherals_state.mouse_polling_hz = hz;
                Task::none()
            }
            Message::SetMouseDebounce(ms) => {
                self.peripherals_state.mouse_debounce_ms = ms;
                Task::none()
            }
            Message::ApplyMouseConfig => {
                let Some(device_id) = self.peripherals_state.selected_mouse_id.clone() else {
                    return Task::none();
                };
                let cfg = MouseConfig {
                    profile_id: self.active_profile_id(),
                    device_id,
                    dpi_stages: vec![self.peripherals_state.mouse_dpi],
                    active_stage_index: 0,
                    polling_rate_hz: self.peripherals_state.mouse_polling_hz,
                    debounce_ms: self.peripherals_state.mouse_debounce_ms,
                };
                let c = self.client.clone();
                Task::perform(async move { c.apply_mouse(cfg).await }, Message::MouseApplied)
            }
            Message::MouseApplied(Ok(hw)) => {
                self.peripherals_state.feedback = Some(if hw {
                    "Mouse atualizado no hardware e salvo no perfil!".to_string()
                } else {
                    "Configuração do mouse salva no perfil (HID padrão somente leitura).".to_string()
                });
                Task::none()
            }
            Message::MouseApplied(Err(e)) => {
                self.peripherals_state.feedback = Some(format!("Erro ao aplicar mouse: {e}"));
                Task::none()
            }
            Message::SetKeyboardPolling(hz) => {
                self.peripherals_state.kb_polling_hz = hz;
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
                let Some(device_id) = self.peripherals_state.selected_keyboard_id.clone() else {
                    return Task::none();
                };
                let cfg = KeyboardConfig {
                    profile_id: self.active_profile_id(),
                    device_id,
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
                self.peripherals_state.feedback = Some(if hw {
                    "Teclado atualizado via QMK/VIA e salvo no perfil!".to_string()
                } else {
                    "Configuração do teclado salva no perfil.".to_string()
                });
                Task::none()
            }
            Message::KeyboardApplied(Err(e)) => {
                self.peripherals_state.feedback = Some(format!("Erro ao aplicar teclado: {e}"));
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
                    Some("Áudio Windows e filtro EQ 10 bandas aplicados!".to_string());
                Task::none()
            }
            Message::AudioApplied(Err(e)) => {
                self.peripherals_state.feedback = Some(format!("Erro ao aplicar áudio: {e}"));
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
            Message::ApplyGpuOc => {
                let Some(gpu) = self.devices.iter().find(|d| d.kind == DeviceKind::Gpu) else {
                    return Task::none();
                };
                let cfg = GpuOcConfig {
                    profile_id: self.active_profile_id(),
                    device_id: gpu.id.clone(),
                    core_clock_offset_mhz: self.gpu_state.core_offset_mhz,
                    mem_clock_offset_mhz: self.gpu_state.mem_offset_mhz,
                    power_limit_percent: self.gpu_state.power_limit_pct,
                    temp_limit_celsius: self.gpu_state.temp_limit_c,
                    voltage_offset_mv: 0,
                    zero_rpm_enabled: self.gpu_state.zero_rpm,
                    fan_curve: Some(FanCurve {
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
                self.gpu_state.feedback = Some("Overclock GPU aplicado! Confirme estabilidade.".to_string());
                Task::none()
            }
            Message::GpuOcApplied(Err(e)) => {
                self.gpu_state.feedback = Some(format!("Bloqueado / Erro GPU OC: {e}"));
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
                self.cpu_state.feedback = Some("Overclock CPU aplicado! Confirme estabilidade.".to_string());
                Task::none()
            }
            Message::CpuOcApplied(Err(e)) => {
                self.cpu_state.feedback = Some(format!("Bloqueado / Erro CPU OC: {e}"));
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
                self.gpu_state.feedback = Some("Estado do Watchdog atualizado!".to_string());
                Self::refresh_task(self.client.clone())
            }
            Message::WatchdogActionDone(Err(e)) => {
                self.gpu_state.feedback = Some(format!("Erro Watchdog: {e}"));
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
            Message::AutoSwitchedByApp(Ok(true)) => {
                let c = self.client.clone();
                Task::perform(async move { c.list_profiles().await }, Message::ProfilesLoaded)
            }
            Message::AutoSwitchedByApp(_) => Task::none(),
        }
    }

    pub fn view(&self) -> Element<'_, Message> {
        let sidebar = container(
            column![
                text("ControlHub PC").size(22).color(ACCENT_CYAN),
                text("Rust Nativo v0.1 (Ctrl+Shift+Alt+R)").size(11).color(TEXT_MUTED),
                nav_button("Dashboard", Route::Dashboard, self.route),
                nav_button("Periféricos", Route::Peripherals, self.route),
                nav_button("Overclock GPU", Route::OverclockGpu, self.route),
                nav_button("Overclock CPU", Route::OverclockCpu, self.route),
                nav_button("Perfis & Apps", Route::Profiles, self.route),
            ]
            .spacing(10)
            .padding(16),
        )
        .width(220)
        .height(Length::Fill)
        .style(sidebar_style);

        let content = container(self.view_route())
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(24);

        container(row![sidebar, content])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(app_root_style)
            .into()
    }

    fn view_route(&self) -> Element<'_, Message> {
        let header = row![
            text(route_title(self.route)).size(24),
            horizontal_space(),
            button(text(if self.loading {
                "Sincronizando..."
            } else {
                "Atualizar Hardware"
            }))
            .on_press(Message::RefreshServiceStatus)
        ]
        .align_y(Alignment::Center);

        let live_gpu_temp = self.telemetry_history.back().and_then(|s| s.gpu_temp_c);

        let body: Element<'_, Message> = match self.route {
            Route::Dashboard => self.view_dashboard(),
            Route::Peripherals => peripherals::view(
                &self.peripherals_state,
                &self.devices,
                self.audio_state.as_ref(),
            ),
            Route::OverclockGpu => overclock_gpu::view(
                &self.gpu_state,
                &self.devices,
                live_gpu_temp,
                self.watchdog_countdown_s.is_some(),
            ),
            Route::OverclockCpu => overclock_cpu::view(
                &self.cpu_state,
                &self.devices,
                self.watchdog_countdown_s.is_some(),
            ),
            Route::Profiles => profiles::view(&self.profiles_state, &self.profiles, &self.app_rules),
        };

        let mut layout = column![header].spacing(16);
        if let Some(rem) = self.watchdog_countdown_s {
            layout = layout.push(watchdog_modal::view(rem, live_gpu_temp));
        }
        layout.push(body).into()
    }

    fn view_dashboard(&self) -> Element<'_, Message> {
        let latest = self.telemetry_history.back();
        let gpu_temp = latest
            .and_then(|s| s.gpu_temp_c)
            .map(|t| format!("{t:.1} °C"))
            .unwrap_or_else(|| "N/D".to_string());
        let gpu_rpm = latest
            .and_then(|s| s.gpu_fan_rpm.first().copied())
            .map(|r| format!("{r} RPM"))
            .unwrap_or_else(|| "N/D".to_string());
        let gpu_clock = latest
            .and_then(|s| s.gpu_core_clock_mhz)
            .map(|c| format!("{c} MHz"))
            .unwrap_or_else(|| "N/D".to_string());
        let gpu_util = latest
            .and_then(|s| s.gpu_utilization_pct)
            .map(|u| format!("{u}%"))
            .unwrap_or_else(|| "N/D".to_string());
        let cpu_clock = latest
            .and_then(|s| s.cpu_avg_clock_mhz)
            .map(|c| format!("{c} MHz"))
            .unwrap_or_else(|| "N/D".to_string());

        let status_card = if let Some(health) = &self.health {
            container(
                column![
                    text("ControlHubService Conectado").size(18).color(STATUS_OK),
                    text(format!(
                        "Versão: {} | Dispositivos: {} | CPU: {} | GPU: {} ({}) | Fan: {} | Uso GPU: {}",
                        health.service_version, self.devices.len(), cpu_clock, gpu_temp, gpu_clock, gpu_rpm, gpu_util
                    )),
                    text(format!("SQLite WAL íntegro: {} | Watchdog: {:?}", health.sqlite_ok, health.watchdog_status)).color(TEXT_MUTED),
                ]
                .spacing(6),
            )
            .padding(16)
            .width(Length::Fill)
            .style(card_style)
        } else {
            let msg = self
                .last_error
                .as_deref()
                .unwrap_or("Aguardando resposta do ControlHubService...");
            container(
                column![
                    text("Serviço Offline").size(18).color(STATUS_ERR),
                    text(msg).color(TEXT_MUTED),
                ]
                .spacing(6),
            )
            .padding(16)
            .width(Length::Fill)
            .style(card_style)
        };

        let chart_card = container(
            column![
                text("Telemetria Térmica GPU (Tempo Real - 500ms)").size(16),
                telemetry_chart::view(&self.telemetry_history, &self.telemetry_cache),
            ]
            .spacing(8),
        )
        .padding(16)
        .width(Length::Fill)
        .style(card_style);

        let mut dev_list = column![text("Hardware & Periféricos Detectados").size(18)].spacing(8);
        for d in &self.devices {
            dev_list = dev_list.push(
                container(
                    row![
                        text(&d.display_name).size(15),
                        horizontal_space(),
                        text(format!("{:?} ({}:{})", d.kind, d.vendor_id, d.product_id))
                            .size(13)
                            .color(TEXT_MUTED),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding(10)
                .width(Length::Fill)
                .style(card_style),
            );
        }

        let mut audit_list = column![text("Auditoria Recente").size(18)].spacing(6);
        if self.audit_logs.is_empty() {
            audit_list = audit_list.push(text("Nenhum evento registrado ainda.").size(13).color(TEXT_MUTED));
        } else {
            for log in self.audit_logs.iter().take(5) {
                audit_list = audit_list.push(
                    text(format!("[{}] {} -> {} ({})", log.timestamp, log.actor, log.action, log.outcome))
                        .size(12)
                        .color(TEXT_MUTED),
                );
            }
        }

        scrollable(column![status_card, chart_card, dev_list, audit_list].spacing(16))
            .height(Length::Fill)
            .into()
    }
}

fn nav_button(label: &str, target: Route, active: Route) -> Element<'_, Message> {
    let prefix = if target == active { "> " } else { "  " };
    button(text(format!("{prefix}{label}")))
        .width(Length::Fill)
        .on_press(Message::Navigate(target))
        .into()
}

fn route_title(route: Route) -> &'static str {
    match route {
        Route::Dashboard => "Dashboard de Sistema",
        Route::Peripherals => "Hub de Periféricos & Áudio",
        Route::OverclockGpu => "Overclocking GPU",
        Route::OverclockCpu => "Overclocking CPU",
        Route::Profiles => "Perfis & Regras por Aplicativo",
    }
}
