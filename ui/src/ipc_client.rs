use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use shared_types::{
    AppProfileRule, AudioConfig, AudioDeviceState, AuditLogEntry, CpuOcConfig, CpuPowerConfig,
    CpuPowerState, CreateProfileParams, DeviceInfo, EnvironmentStatus, GpuOcConfig, HealthReport,
    KeyboardConfig, MacroDefinition, MacroStep, MonitorInfo, MouseConfig, ProfileSummary,
    RpcRequest, RpcResponse, TelemetrySnapshot, WindowsKeyboardState, WindowsMouseState,
    DEFAULT_PIPE_NAME, MAX_IPC_FRAME_BYTES,
};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::ClientOptions;
use windows::core::{w, PCWSTR};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SPAWN_COOLDOWN_MS: u64 = 4_000;
const UAC_GRACE_MS: u64 = 10_000;
static LAST_SPAWN_EPOCH_MS: AtomicU64 = AtomicU64::new(0);
static LAST_UAC_EPOCH_MS: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Error, Clone)]
pub enum IpcClientError {
    #[error("serviço ControlHub indisponível ({0})")]
    ServiceUnavailable(String),
    #[error("erro de protocolo IPC: {0}")]
    Protocol(String),
    #[error("erro RPC ({code}): {message}")]
    Rpc { code: i32, message: String },
}

/// Cliente assíncrono para comunicação com o `ControlHubService` via Named Pipe.
#[derive(Debug, Clone)]
pub struct ServicePipeClient {
    pipe_name: String,
}

impl Default for ServicePipeClient {
    fn default() -> Self {
        Self::new(DEFAULT_PIPE_NAME)
    }
}

impl ServicePipeClient {
    pub fn new(pipe_name: impl Into<String>) -> Self {
        Self {
            pipe_name: pipe_name.into(),
        }
    }

    pub async fn fetch_health(&self) -> Result<HealthReport, IpcClientError> {
        match self.send_rpc("system.health", serde_json::json!({})).await {
            Ok(val) => {
                serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
            }
            Err(IpcClientError::ServiceUnavailable(reason)) => {
                // Breve retry antes de iniciar cópia não elevada (evita corrida durante troca UAC/SCM)
                tokio::time::sleep(std::time::Duration::from_millis(350)).await;
                if let Ok(val) = self.send_rpc("system.health", serde_json::json!({})).await {
                    return serde_json::from_value(val)
                        .map_err(|e| IpcClientError::Protocol(e.to_string()));
                }
                if should_try_auto_spawn() && try_spawn_sibling_service() {
                    tokio::time::sleep(std::time::Duration::from_millis(750)).await;
                    let val = self.send_rpc("system.health", serde_json::json!({})).await?;
                    return serde_json::from_value(val)
                        .map_err(|e| IpcClientError::Protocol(e.to_string()));
                }
                Err(IpcClientError::ServiceUnavailable(reason))
            }
            Err(err) => Err(err),
        }
    }

    pub async fn get_environment_status(&self) -> Result<EnvironmentStatus, IpcClientError> {
        let val = self
            .send_rpc("system.environment", serde_json::json!({}))
            .await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn list_profiles(&self) -> Result<Vec<ProfileSummary>, IpcClientError> {
        let val = self.send_rpc("profile.list", serde_json::json!({})).await?;
        let profiles = val
            .get("profiles")
            .cloned()
            .unwrap_or_else(|| serde_json::Value::Array(Vec::new()));
        serde_json::from_value(profiles).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn list_devices(&self) -> Result<Vec<DeviceInfo>, IpcClientError> {
        let val = self.send_rpc("device.list", serde_json::json!({})).await?;
        let devices = val
            .get("devices")
            .cloned()
            .unwrap_or_else(|| serde_json::Value::Array(Vec::new()));
        serde_json::from_value(devices).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn get_audio_state(&self) -> Result<AudioDeviceState, IpcClientError> {
        let val = self.send_rpc("audio.get_state", serde_json::json!({})).await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn get_mouse_state(&self) -> Result<WindowsMouseState, IpcClientError> {
        let val = self.send_rpc("mouse.get_state", serde_json::json!({})).await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn get_keyboard_state(&self) -> Result<WindowsKeyboardState, IpcClientError> {
        let val = self.send_rpc("keyboard.get_state", serde_json::json!({})).await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn list_monitors(&self) -> Result<Vec<MonitorInfo>, IpcClientError> {
        let val = self.send_rpc("display.list", serde_json::json!({})).await?;
        let mons = val
            .get("monitors")
            .cloned()
            .unwrap_or_else(|| serde_json::Value::Array(Vec::new()));
        serde_json::from_value(mons).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn set_monitor_refresh(
        &self,
        device_name: String,
        refresh_hz: u32,
    ) -> Result<MonitorInfo, IpcClientError> {
        let val = self
            .send_rpc(
                "display.set_refresh",
                serde_json::json!({ "device_name": device_name, "refresh_hz": refresh_hz }),
            )
            .await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn get_cpu_power(&self) -> Result<CpuPowerState, IpcClientError> {
        let val = self.send_rpc("cpu.get_power", serde_json::json!({})).await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn apply_cpu_power(&self, cfg: CpuPowerConfig) -> Result<CpuPowerState, IpcClientError> {
        let params = serde_json::to_value(cfg).map_err(|e| IpcClientError::Protocol(e.to_string()))?;
        let val = self.send_rpc("cpu.apply_power", params).await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn apply_mouse(&self, cfg: MouseConfig) -> Result<bool, IpcClientError> {
        let params = serde_json::to_value(cfg).map_err(|e| IpcClientError::Protocol(e.to_string()))?;
        let val = self.send_rpc("peripheral.apply_mouse", params).await?;
        Ok(val.get("hardware_written").and_then(|v| v.as_bool()).unwrap_or(false))
    }

    pub async fn apply_keyboard(&self, cfg: KeyboardConfig) -> Result<bool, IpcClientError> {
        let params = serde_json::to_value(cfg).map_err(|e| IpcClientError::Protocol(e.to_string()))?;
        let val = self.send_rpc("peripheral.apply_keyboard", params).await?;
        Ok(val.get("hardware_written").and_then(|v| v.as_bool()).unwrap_or(false))
    }

    pub async fn apply_audio(&self, cfg: AudioConfig) -> Result<AudioDeviceState, IpcClientError> {
        let params = serde_json::to_value(cfg).map_err(|e| IpcClientError::Protocol(e.to_string()))?;
        let val = self.send_rpc("peripheral.apply_audio", params).await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn create_profile(&self, name: String, description: String) -> Result<ProfileSummary, IpcClientError> {
        let params = serde_json::to_value(CreateProfileParams { name, description })
            .map_err(|e| IpcClientError::Protocol(e.to_string()))?;
        let val = self.send_rpc("profile.create", params).await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn activate_profile(&self, profile_id: String) -> Result<(), IpcClientError> {
        self.send_rpc("profile.activate", serde_json::json!({ "profile_id": profile_id }))
            .await?;
        Ok(())
    }

    pub async fn delete_profile(&self, profile_id: String) -> Result<(), IpcClientError> {
        self.send_rpc("profile.delete", serde_json::json!({ "profile_id": profile_id }))
            .await?;
        Ok(())
    }

    pub async fn get_telemetry_snapshot(&self) -> Result<TelemetrySnapshot, IpcClientError> {
        let val = self
            .send_rpc("telemetry.get_snapshot", serde_json::json!({}))
            .await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn apply_gpu_oc(&self, cfg: GpuOcConfig) -> Result<String, IpcClientError> {
        let params = serde_json::to_value(cfg).map_err(|e| IpcClientError::Protocol(e.to_string()))?;
        let val = self.send_rpc("overclock.apply_gpu", params).await?;
        Ok(val
            .get("watchdog_status")
            .and_then(|v| v.as_str())
            .unwrap_or("idle")
            .to_string())
    }

    pub async fn confirm_oc_stability(&self) -> Result<(), IpcClientError> {
        self.send_rpc("overclock.confirm", serde_json::json!({}))
            .await?;
        Ok(())
    }

    pub async fn panic_reset_all(&self) -> Result<(), IpcClientError> {
        self.send_rpc("overclock.panic_reset", serde_json::json!({}))
            .await?;
        Ok(())
    }

    pub async fn apply_cpu_oc(&self, cfg: CpuOcConfig) -> Result<String, IpcClientError> {
        let params = serde_json::to_value(cfg).map_err(|e| IpcClientError::Protocol(e.to_string()))?;
        let val = self.send_rpc("overclock.apply_cpu", params).await?;
        Ok(val
            .get("watchdog_status")
            .and_then(|v| v.as_str())
            .unwrap_or("idle")
            .to_string())
    }

    pub async fn list_app_rules(&self) -> Result<Vec<AppProfileRule>, IpcClientError> {
        let val = self
            .send_rpc("profile.list_app_rules", serde_json::json!({}))
            .await?;
        let rules = val
            .get("rules")
            .cloned()
            .unwrap_or_else(|| serde_json::Value::Array(Vec::new()));
        serde_json::from_value(rules).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn add_app_rule(
        &self,
        profile_id: String,
        executable_name: String,
    ) -> Result<AppProfileRule, IpcClientError> {
        let val = self
            .send_rpc(
                "profile.add_app_rule",
                serde_json::json!({ "profile_id": profile_id, "executable_name": executable_name }),
            )
            .await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn delete_app_rule(&self, rule_id: String) -> Result<(), IpcClientError> {
        self.send_rpc("profile.delete_app_rule", serde_json::json!({ "rule_id": rule_id }))
            .await?;
        Ok(())
    }

    pub async fn activate_by_app(&self, executable_name: String) -> Result<bool, IpcClientError> {
        let val = self
            .send_rpc(
                "profile.activate_by_app",
                serde_json::json!({ "executable_name": executable_name }),
            )
            .await?;
        Ok(val.get("switched").and_then(|v| v.as_bool()).unwrap_or(false))
    }

    pub async fn list_audit_logs(&self) -> Result<Vec<AuditLogEntry>, IpcClientError> {
        let val = self.send_rpc("audit.list", serde_json::json!({})).await?;
        let logs = val
            .get("logs")
            .cloned()
            .unwrap_or_else(|| serde_json::Value::Array(Vec::new()));
        serde_json::from_value(logs).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn list_macros(&self, profile_id: String) -> Result<Vec<MacroDefinition>, IpcClientError> {
        let val = self
            .send_rpc("macro.list", serde_json::json!({ "profile_id": profile_id }))
            .await?;
        let macros = val
            .get("macros")
            .cloned()
            .unwrap_or_else(|| serde_json::Value::Array(Vec::new()));
        serde_json::from_value(macros).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn save_macro(
        &self,
        profile_id: String,
        name: String,
        trigger_key: String,
        keys_sequence: String,
    ) -> Result<MacroDefinition, IpcClientError> {
        let steps: Vec<MacroStep> = keys_sequence
            .split('+')
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .map(|k| MacroStep {
                action: "tap".to_string(),
                key: k.to_string(),
                delay_ms: 25,
            })
            .collect();
        let val = self
            .send_rpc(
                "macro.save",
                serde_json::json!({
                    "profile_id": profile_id,
                    "name": name,
                    "trigger_key": trigger_key,
                    "steps": steps,
                    "repeat_mode": "once",
                }),
            )
            .await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    pub async fn delete_macro(&self, macro_id: String) -> Result<(), IpcClientError> {
        self.send_rpc("macro.delete", serde_json::json!({ "macro_id": macro_id }))
            .await?;
        Ok(())
    }

    pub async fn export_profile(&self, profile_id: String) -> Result<String, IpcClientError> {
        let val = self
            .send_rpc("profile.export", serde_json::json!({ "profile_id": profile_id }))
            .await?;
        let name = val
            .get("profile")
            .and_then(|p| p.get("name"))
            .and_then(|n| n.as_str())
            .unwrap_or("profile")
            .replace(' ', "_");
        let dir = std::env::var("USERPROFILE")
            .map(|h| std::path::PathBuf::from(h).join("Downloads"))
            .unwrap_or_else(|_| std::path::PathBuf::from("."));
        let path = dir.join(format!("{name}.controlhub.json"));
        let pretty = serde_json::to_string_pretty(&val)
            .map_err(|e| IpcClientError::Protocol(e.to_string()))?;
        std::fs::write(&path, pretty).map_err(|e| IpcClientError::Protocol(e.to_string()))?;
        Ok(path.display().to_string())
    }

    pub async fn import_profile_from_input(
        &self,
        path_or_json: String,
    ) -> Result<ProfileSummary, IpcClientError> {
        let trimmed = path_or_json.trim();
        if trimmed.is_empty() {
            return Err(IpcClientError::Protocol(
                "Informe o caminho do arquivo .controlhub.json ou cole o JSON".to_string(),
            ));
        }
        let raw_json = if trimmed.starts_with('{') {
            trimmed.to_string()
        } else {
            let candidate = std::path::PathBuf::from(trimmed);
            let resolved = if candidate.is_file() {
                candidate
            } else if let Ok(home) = std::env::var("USERPROFILE") {
                std::path::PathBuf::from(home).join("Downloads").join(trimmed)
            } else {
                candidate
            };
            std::fs::read_to_string(&resolved).map_err(|e| {
                IpcClientError::Protocol(format!("Falha ao ler '{}': {e}", resolved.display()))
            })?
        };
        let bundle: serde_json::Value = serde_json::from_str(&raw_json)
            .map_err(|e| IpcClientError::Protocol(format!("JSON inválido: {e}")))?;
        let val = self
            .send_rpc("profile.import", serde_json::json!({ "bundle": bundle }))
            .await?;
        serde_json::from_value(val).map_err(|e| IpcClientError::Protocol(e.to_string()))
    }

    /// Envia uma requisição JSON-RPC 2.0 enquadrada (`u32_le + JSON`) e lê a resposta.
    pub async fn send_rpc(
        &self,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, IpcClientError> {
        let mut client = ClientOptions::new()
            .open(&self.pipe_name)
            .map_err(|e| IpcClientError::ServiceUnavailable(e.to_string()))?;

        let req = RpcRequest::new(uuid::Uuid::new_v4().to_string(), method, params);
        let req_bytes =
            serde_json::to_vec(&req).map_err(|e| IpcClientError::Protocol(e.to_string()))?;
        let req_len = (req_bytes.len() as u32).to_le_bytes();

        client
            .write_all(&req_len)
            .await
            .map_err(|e| IpcClientError::ServiceUnavailable(e.to_string()))?;
        client
            .write_all(&req_bytes)
            .await
            .map_err(|e| IpcClientError::ServiceUnavailable(e.to_string()))?;
        client
            .flush()
            .await
            .map_err(|e| IpcClientError::ServiceUnavailable(e.to_string()))?;

        let mut len_buf = [0u8; 4];
        client
            .read_exact(&mut len_buf)
            .await
            .map_err(|e| IpcClientError::Protocol(e.to_string()))?;

        let frame_len = u32::from_le_bytes(len_buf) as usize;
        if frame_len == 0 || frame_len > MAX_IPC_FRAME_BYTES {
            return Err(IpcClientError::Protocol(format!(
                "frame inválido: {frame_len} bytes"
            )));
        }

        let mut resp_bytes = vec![0u8; frame_len];
        client
            .read_exact(&mut resp_bytes)
            .await
            .map_err(|e| IpcClientError::Protocol(e.to_string()))?;

        let resp: RpcResponse = serde_json::from_slice(&resp_bytes)
            .map_err(|e| IpcClientError::Protocol(e.to_string()))?;

        if let Some(err) = resp.error {
            let detailed = err
                .data
                .as_ref()
                .and_then(|d| d.get("reason"))
                .and_then(|v| v.as_str())
                .map(|r| format!("{}: {r}", err.message))
                .unwrap_or(err.message);
            return Err(IpcClientError::Rpc {
                code: err.code,
                message: detailed,
            });
        }

        Ok(resp.result.unwrap_or(serde_json::Value::Null))
    }
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn mark_uac_grace() {
    LAST_UAC_EPOCH_MS.store(now_epoch_ms(), Ordering::SeqCst);
}

fn should_try_auto_spawn() -> bool {
    let now_ms = now_epoch_ms();
    let uac_ts = LAST_UAC_EPOCH_MS.load(Ordering::Relaxed);
    if now_ms.saturating_sub(uac_ts) < UAC_GRACE_MS {
        return false;
    }
    let prev = LAST_SPAWN_EPOCH_MS.load(Ordering::Relaxed);
    if now_ms.saturating_sub(prev) < SPAWN_COOLDOWN_MS {
        return false;
    }
    LAST_SPAWN_EPOCH_MS
        .compare_exchange(prev, now_ms, Ordering::SeqCst, Ordering::Relaxed)
        .is_ok()
}

fn try_spawn_sibling_service() -> bool {
    let Ok(exe_path) = std::env::current_exe() else {
        return false;
    };
    let Some(dir) = exe_path.parent() else {
        return false;
    };
    let service_exe = dir.join("controlhub-service.exe");
    if !service_exe.is_file() {
        return false;
    }
    std::process::Command::new(service_exe)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .is_ok()
}

/// Solicita UAC padrão do Windows para reiniciar o `controlhub-service.exe` elevado.
pub fn request_service_elevation_uac() -> Result<(), String> {
    let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = exe_path
        .parent()
        .ok_or_else(|| "diretório da UI indisponível".to_string())?;
    let service_exe = dir.join("controlhub-service.exe");
    if !service_exe.is_file() {
        return Err(format!(
            "Binário '{}' não encontrado.",
            service_exe.display()
        ));
    }

    let file_w: Vec<u16> = service_exe
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let dir_w: Vec<u16> = dir
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let h = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            PCWSTR(file_w.as_ptr()),
            w!("--replace"),
            PCWSTR(dir_w.as_ptr()),
            SW_HIDE,
        )
    };
    if (h.0 as isize) > 32 {
        mark_uac_grace();
        Ok(())
    } else {
        Err("Solicitação UAC cancelada ou recusada pelo usuário.".to_string())
    }
}

/// Abre `scripts/setup-environment.ps1` com UAC para instalar PawnIO, EqualizerAPO e ControlHubService.
pub fn launch_setup_environment_uac() -> Result<(), String> {
    let exe_path = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut script_path = None;
    let mut cur = exe_path.parent();
    while let Some(dir) = cur {
        let cand = dir.join("scripts").join("setup-environment.ps1");
        if cand.is_file() {
            script_path = Some(cand);
            break;
        }
        cur = dir.parent();
    }
    let script = script_path
        .ok_or_else(|| "Script 'scripts/setup-environment.ps1' não localizado.".to_string())?;
    let args = format!(
        "-NoProfile -ExecutionPolicy Bypass -File \"{}\"",
        script.display()
    );
    let args_w: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    let dir_w: Vec<u16> = script
        .parent()
        .unwrap_or_else(|| std::path::Path::new("."))
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let h = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            w!("powershell.exe"),
            PCWSTR(args_w.as_ptr()),
            PCWSTR(dir_w.as_ptr()),
            SW_SHOWNORMAL,
        )
    };
    if (h.0 as isize) > 32 {
        mark_uac_grace();
        Ok(())
    } else {
        Err("Execução elevada do instalador cancelada pelo usuário.".to_string())
    }
}
