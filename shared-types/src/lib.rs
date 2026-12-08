use serde::{Deserialize, Serialize};

/// Named Pipe padrão para comunicação local entre `controlhub-ui` e `controlhub-service`.
pub const DEFAULT_PIPE_NAME: &str = r"\\.\pipe\controlhub-ipc-v1";

/// Limite rígido de frame IPC (1 MiB) para prevenir alocação excessiva.
pub const MAX_IPC_FRAME_BYTES: usize = 1_048_576;

/// Categorias de dispositivos gerenciadas pelo ControlHub PC.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    Keyboard,
    Mouse,
    Headset,
    Gpu,
    Cpu,
}

/// Backend HAL responsável pelo dispositivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriverBackend {
    HidQmk,
    HidGeneric,
    CoreAudio,
    Nvapi,
    Adlx,
    Igcl,
    AmdSmu,
    IntelMsr,
}

/// Representação de um dispositivo detectado pelo serviço.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: String,
    pub kind: DeviceKind,
    pub vendor_id: String,
    pub product_id: String,
    pub serial_number: Option<String>,
    pub display_name: String,
    pub driver_backend: DriverBackend,
    pub connected: bool,
    pub battery_percent: Option<u8>,
    pub capabilities: serde_json::Value,
}

/// Perfil unificado persistido em SQLite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub is_default: bool,
    pub is_active: bool,
    pub created_at: String,
    pub updated_at: String,
}

/// Configuração de mouse (controle nativo Windows + suporte HID++ quando disponível).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseConfig {
    pub profile_id: String,
    pub device_id: String,
    pub pointer_speed: u8,
    pub disable_acceleration: bool,
    pub scroll_lines: u8,
    pub swap_buttons: bool,
    pub dpi_stages: Vec<u16>,
    pub active_stage_index: usize,
    pub polling_rate_hz: u16,
    pub debounce_ms: u8,
}

/// Estado real atual do mouse no Windows (`SystemParametersInfoW`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsMouseState {
    pub pointer_speed: u8,
    pub disable_acceleration: bool,
    pub scroll_lines: u8,
    pub swap_buttons: bool,
}

/// Remapeamento de tecla por código HID Usage ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyRemap {
    pub source_usage_id: u16,
    pub target_usage_id: u16,
}

/// Configuração de teclado (repetição de tecla Windows + QMK/VIA quando disponível).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyboardConfig {
    pub profile_id: String,
    pub device_id: String,
    pub repeat_delay: u8,
    pub repeat_speed: u8,
    pub polling_rate_hz: u16,
    pub rgb_mode: String,
    pub rgb_color_hex: String,
    pub brightness_pct: u8,
    pub remaps: Vec<KeyRemap>,
}

/// Estado real de repetição do teclado no Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowsKeyboardState {
    pub repeat_delay: u8,
    pub repeat_speed: u8,
}

/// Informações e taxas de atualização reais de um monitor Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub device_name: String,
    pub friendly_name: String,
    pub width: u32,
    pub height: u32,
    pub current_hz: u32,
    pub supported_hz: Vec<u32>,
    pub is_primary: bool,
}

/// Parâmetros para alterar a taxa de atualização (Hz) de um monitor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetMonitorRefreshParams {
    pub device_name: String,
    pub refresh_hz: u32,
}

/// Configuração real de energia e Turbo Boost da CPU via Windows Power API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuPowerConfig {
    pub profile_id: String,
    pub power_plan: String,
    pub max_processor_pct: u8,
    pub turbo_boost_enabled: bool,
}

/// Estado atual do plano de energia e limites da CPU no Windows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuPowerState {
    pub active_plan: String,
    pub max_processor_pct: u8,
    pub turbo_boost_enabled: bool,
}

/// Frequências padrão ISO (Hz) do equalizador paramétrico de 10 bandas.
pub const EQ_BAND_FREQUENCIES_HZ: [u16; 10] = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

/// Configuração de áudio e equalizador paramétrico 10 bandas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioConfig {
    pub profile_id: String,
    pub master_volume_pct: u8,
    pub master_muted: bool,
    pub mic_volume_pct: u8,
    pub mic_muted: bool,
    pub sidetone_pct: u8,
    pub eq_bands_db: [f32; 10],
}

/// Estado atual dos endpoints padrão de áudio no Windows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioDeviceState {
    pub default_output_name: Option<String>,
    pub default_input_name: Option<String>,
    pub master_volume_pct: u8,
    pub master_muted: bool,
    pub mic_volume_pct: u8,
    pub mic_muted: bool,
    pub equalizer_apo_installed: bool,
    #[serde(default)]
    pub equalizer_apo_linked: bool,
}

/// Payload para criação de novo perfil unificado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CreateProfileParams {
    pub name: String,
    pub description: String,
}

/// Regra de troca automática de perfil por executável em foco.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppProfileRule {
    pub id: String,
    pub profile_id: String,
    pub executable_name: String,
    pub priority: i32,
    pub enabled: bool,
}

/// Registro da trilha de auditoria persistida em SQLite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: i64,
    pub timestamp: String,
    pub actor: String,
    pub action: String,
    pub target_id: String,
    pub outcome: String,
}

/// Ponto da curva de ventoinha (temperatura em °C -> duty cycle em %).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FanCurvePoint {
    pub temp_c: u8,
    pub duty_percent: u8,
}

/// Curva de ventoinha com histerese e atraso de degrau.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FanCurve {
    pub fan_index: u8,
    pub hysteresis_celsius: u8,
    pub step_delay_ms: u16,
    pub points: Vec<FanCurvePoint>,
}

/// Configuração de overclocking e curva térmica de GPU.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuOcConfig {
    pub profile_id: String,
    pub device_id: String,
    pub core_clock_offset_mhz: i16,
    pub mem_clock_offset_mhz: i16,
    pub power_limit_percent: u8,
    pub temp_limit_celsius: u8,
    pub voltage_offset_mv: i16,
    pub zero_rpm_enabled: bool,
    pub fan_curve: Option<FanCurve>,
    pub require_confirmation: bool,
}

/// Configuração de tuning/overclocking de CPU (AMD PBO2 ou Intel PL/MSR).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CpuOcConfig {
    pub profile_id: String,
    pub vendor: String,
    pub ppt_watts: Option<u16>,
    pub tdc_amps: Option<u16>,
    pub edc_amps: Option<u16>,
    pub boost_override_mhz: Option<i16>,
    pub pl1_watts: Option<u16>,
    pub pl2_watts: Option<u16>,
    pub core_voltage_offset_mv: i16,
    pub per_core_offsets: Vec<i16>,
}

/// Estado do Watchdog de estabilidade de overclock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatchdogStatus {
    Idle,
    PendingVerification,
    Tripped,
}

/// Snapshot de telemetria emitido pelo serviço a cada 500 ms.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub timestamp_ms: i64,
    pub cpu_temp_c: Option<f32>,
    pub cpu_power_w: Option<f32>,
    pub cpu_avg_clock_mhz: Option<u32>,
    pub cpu_usage_pct: Option<u8>,
    pub gpu_temp_c: Option<f32>,
    pub gpu_hotspot_c: Option<f32>,
    pub gpu_core_clock_mhz: Option<u32>,
    pub gpu_mem_clock_mhz: Option<u32>,
    pub gpu_power_w: Option<f32>,
    pub gpu_utilization_pct: Option<u8>,
    pub gpu_fan_rpm: Vec<u32>,
}

/// Passo individual de uma macro de teclado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroStep {
    pub action: String,
    pub key: String,
    pub delay_ms: u32,
}

/// Definição de macro vinculada a um perfil.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroDefinition {
    pub id: String,
    pub profile_id: String,
    pub name: String,
    pub trigger_key: String,
    pub steps: Vec<MacroStep>,
    pub repeat_mode: String,
}

/// Diagnóstico retornado por `system.health`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthReport {
    pub service_version: String,
    pub pipe_name: String,
    pub sqlite_ok: bool,
    pub watchdog_status: WatchdogStatus,
    pub active_profile_id: String,
    pub loaded_backends: Vec<DriverBackend>,
    #[serde(default)]
    pub is_elevated: bool,
    #[serde(default)]
    pub running_as_service: bool,
}

/// Estado real do ambiente local (privilégios, serviço Windows, PawnIO e EqualizerAPO).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvironmentStatus {
    pub service_elevated: bool,
    pub service_scm_installed: bool,
    pub service_scm_running: bool,
    pub pawnio_installed: bool,
    pub pawnio_lib_present: bool,
    pub pawnio_modules_present: bool,
    pub equalizer_apo_installed: bool,
    pub equalizer_apo_linked: bool,
    pub eq_config_path: String,
}

/// Códigos de erro padronizados JSON-RPC 2.0 do ControlHub.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(i32)]
pub enum RpcErrorCode {
    ValidationError = -32602,
    MethodNotFound = -32601,
    InternalError = -32603,
    DeviceNotFound = -32001,
    SafetyLimitExceeded = -32002,
    HardwareUnsupported = -32003,
    WatchdogPending = -32004,
    DriverIoFailure = -32005,
    ServiceUnavailable = -32006,
}

/// Requisição JSON-RPC 2.0.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcRequest {
    pub jsonrpc: String,
    pub id: String,
    pub method: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

impl RpcRequest {
    pub fn new(id: impl Into<String>, method: impl Into<String>, params: serde_json::Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id: id.into(),
            method: method.into(),
            params,
        }
    }
}

/// Objeto de erro JSON-RPC 2.0.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcErrorObject {
    pub code: i32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
}

/// Resposta JSON-RPC 2.0.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcResponse {
    pub jsonrpc: String,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcErrorObject>,
}

impl RpcResponse {
    pub fn ok(id: impl Into<String>, result: serde_json::Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id: id.into(),
            result: Some(result),
            error: None,
        }
    }

    pub fn err(
        id: impl Into<String>,
        code: RpcErrorCode,
        message: impl Into<String>,
        data: Option<serde_json::Value>,
    ) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id: id.into(),
            result: None,
            error: Some(RpcErrorObject {
                code: code as i32,
                message: message.into(),
                data,
            }),
        }
    }
}
