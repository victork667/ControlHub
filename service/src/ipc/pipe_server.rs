use std::path::PathBuf;
use std::sync::Arc;

use shared_types::{
    AudioConfig, CpuOcConfig, CpuPowerConfig, CreateProfileParams, DriverBackend,
    EnvironmentStatus, GpuOcConfig, HealthReport, KeyboardConfig, MacroStep, MouseConfig,
    RpcErrorCode, RpcRequest, RpcResponse, SetMonitorRefreshParams, WatchdogStatus,
    MAX_IPC_FRAME_BYTES,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::NamedPipeServer;
use tokio::sync::watch;
use tracing::{error, info, warn};

use crate::db::repository::SqliteRepository;
use crate::hal::audio::core_audio::{check_equalizer_apo_status, CoreAudioController};
use crate::hal::cpu::pawnio::probe_diagnostics;
use crate::hal::cpu::power_plan::CpuPowerController;
use crate::hal::cpu::CpuDriver;
use crate::hal::display::DisplayController;
use crate::hal::gpu::GpuDriver;
use crate::hal::hid::keyboard::KeyboardHidDriver;
use crate::hal::hid::mouse::MouseHidDriver;
use crate::hal::hid::HidManager;
use crate::ipc::security::{create_secure_pipe_instance, is_process_elevated};
use crate::safety::clamps::HardwareClampValidator;
use crate::safety::watchdog::OcBootWatchdog;
use crate::scm::query_scm_status;
use crate::telemetry::collector::TelemetryCollector;

/// Estado compartilhado atendido pelo servidor JSON-RPC.
#[derive(Clone)]
pub struct ServiceState {
    pub repo: SqliteRepository,
    pub pipe_name: String,
    pub data_dir: PathBuf,
    pub version: String,
    pub gpu: Option<Arc<dyn GpuDriver>>,
    pub cpu: Option<Arc<dyn CpuDriver>>,
    pub telemetry: Arc<TelemetryCollector>,
    pub running_as_service: bool,
    pub shutdown_tx: Option<watch::Sender<bool>>,
}

/// Servidor Named Pipe JSON-RPC 2.0 com enquadramento `u32_le + UTF-8 JSON`.
pub struct JsonRpcServer {
    state: Arc<ServiceState>,
}

impl JsonRpcServer {
    pub fn new(state: ServiceState) -> Self {
        Self {
            state: Arc::new(state),
        }
    }

    /// Executa o loop de aceitação de conexões no Named Pipe até sinal de desligamento.
    pub async fn run_until(&self, mut shutdown_rx: watch::Receiver<bool>) -> std::io::Result<()> {
        let mut server = create_secure_pipe_instance(&self.state.pipe_name, true)?;
        info!(pipe = %self.state.pipe_name, "Named Pipe JSON-RPC seguro escutando");

        loop {
            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        info!("Encerrando JsonRpcServer por sinal de desligamento");
                        return Ok(());
                    }
                }
                res = server.connect() => {
                    res?;
                    let connected = server;
                    server = create_secure_pipe_instance(&self.state.pipe_name, false)?;

                    let state = Arc::clone(&self.state);
                    tokio::spawn(async move {
                        if let Err(err) = handle_connection(connected, state).await {
                            warn!(error = %err, "Conexão Named Pipe encerrada com erro");
                        }
                    });
                }
            }
        }
    }
}

async fn handle_connection(
    mut pipe: NamedPipeServer,
    state: Arc<ServiceState>,
) -> std::io::Result<()> {
    let mut len_buf = [0u8; 4];

    loop {
        match pipe.read_exact(&mut len_buf).await {
            Ok(_) => {}
            Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(err) => return Err(err),
        }

        let frame_len = u32::from_le_bytes(len_buf) as usize;
        if frame_len == 0 || frame_len > MAX_IPC_FRAME_BYTES {
            warn!(frame_len, "Frame IPC fora do limite permitido; encerrando conexão");
            return Ok(());
        }

        let mut payload = vec![0u8; frame_len];
        pipe.read_exact(&mut payload).await?;

        let response = match serde_json::from_slice::<RpcRequest>(&payload) {
            Ok(req) => dispatch_request(req, &state),
            Err(err) => RpcResponse::err(
                "",
                RpcErrorCode::ValidationError,
                "VALIDATION_ERROR",
                Some(serde_json::json!({ "reason": err.to_string() })),
            ),
        };

        let resp_bytes = serde_json::to_vec(&response).unwrap_or_else(|e| {
            error!(error = %e, "Falha ao serializar RpcResponse");
            Vec::new()
        });
        let resp_len = (resp_bytes.len() as u32).to_le_bytes();
        pipe.write_all(&resp_len).await?;
        pipe.write_all(&resp_bytes).await?;
        pipe.flush().await?;
    }
}

/// Roteia uma requisição JSON-RPC 2.0 para o handler correspondente.
pub fn dispatch_request(req: RpcRequest, state: &ServiceState) -> RpcResponse {
    match req.method.as_str() {
        "system.health" => handle_health(&req.id, state),
        "system.environment" => handle_environment(&req.id, state),
        "system.shutdown" => handle_shutdown(&req.id, state),
        "device.list" => handle_list_devices(&req.id, state),
        "telemetry.get_snapshot" => {
            let snap = state.telemetry.collect_snapshot();
            RpcResponse::ok(&req.id, serde_json::to_value(snap).unwrap_or_default())
        }
        "audio.get_state" => {
            let audio = CoreAudioController::read_state();
            RpcResponse::ok(&req.id, serde_json::to_value(audio).unwrap_or_default())
        }
        "mouse.get_state" => {
            let m = MouseHidDriver::read_windows_state();
            RpcResponse::ok(&req.id, serde_json::to_value(m).unwrap_or_default())
        }
        "keyboard.get_state" => {
            let k = KeyboardHidDriver::read_windows_state();
            RpcResponse::ok(&req.id, serde_json::to_value(k).unwrap_or_default())
        }
        "display.list" => {
            let monitors = DisplayController::list_monitors();
            RpcResponse::ok(&req.id, serde_json::json!({ "monitors": monitors }))
        }
        "display.set_refresh" => handle_set_display_refresh(&req.id, req.params, state),
        "cpu.get_power" => {
            let p = CpuPowerController::read_state();
            RpcResponse::ok(&req.id, serde_json::to_value(p).unwrap_or_default())
        }
        "cpu.apply_power" => handle_apply_cpu_power(&req.id, req.params, state),
        "peripheral.apply_mouse" => handle_apply_mouse(&req.id, req.params, state),
        "peripheral.apply_keyboard" => handle_apply_keyboard(&req.id, req.params, state),
        "peripheral.apply_audio" => handle_apply_audio(&req.id, req.params, state),
        "overclock.apply_gpu" => handle_apply_gpu_oc(&req.id, req.params, state),
        "overclock.apply_cpu" => handle_apply_cpu_oc(&req.id, req.params, state),
        "overclock.confirm" => handle_confirm_oc(&req.id, state),
        "overclock.panic_reset" => handle_panic_reset(&req.id, state),
        "profile.list" => handle_list_profiles(&req.id, state),
        "profile.create" => handle_create_profile(&req.id, req.params, state),
        "profile.activate" => handle_activate_profile(&req.id, req.params, state),
        "profile.delete" => handle_delete_profile(&req.id, req.params, state),
        "profile.add_app_rule" => handle_add_app_rule(&req.id, req.params, state),
        "profile.list_app_rules" => handle_list_app_rules(&req.id, state),
        "profile.delete_app_rule" => handle_delete_app_rule(&req.id, req.params, state),
        "profile.activate_by_app" => handle_activate_by_app(&req.id, req.params, state),
        "profile.export" => handle_export_profile(&req.id, req.params, state),
        "profile.import" => handle_import_profile(&req.id, req.params, state),
        "macro.list" => handle_list_macros(&req.id, req.params, state),
        "macro.save" => handle_save_macro(&req.id, req.params, state),
        "macro.delete" => handle_delete_macro(&req.id, req.params, state),
        "audit.list" => match state.repo.list_recent_audit_logs(20) {
            Ok(logs) => RpcResponse::ok(&req.id, serde_json::json!({ "logs": logs })),
            Err(err) => RpcResponse::err(
                &req.id,
                RpcErrorCode::InternalError,
                "INTERNAL_ERROR",
                Some(serde_json::json!({ "reason": err.to_string() })),
            ),
        },
        _ => RpcResponse::err(
            &req.id,
            RpcErrorCode::MethodNotFound,
            "METHOD_NOT_FOUND",
            Some(serde_json::json!({ "method": req.method })),
        ),
    }
}

fn handle_health(id: &str, state: &ServiceState) -> RpcResponse {
    let sqlite_ok = state.repo.quick_check().unwrap_or(false);
    let watchdog_status = match state.repo.get_watchdog_status() {
        Ok(s) => s,
        Err(err) => {
            return RpcResponse::err(
                id,
                RpcErrorCode::InternalError,
                "INTERNAL_ERROR",
                Some(serde_json::json!({ "reason": err.to_string() })),
            );
        }
    };
    let active_profile_id = state
        .repo
        .get_active_profile_id()
        .unwrap_or_else(|_| crate::db::repository::STOCK_PROFILE_ID.to_string());

    let mut backends = vec![DriverBackend::HidGeneric, DriverBackend::CoreAudio];
    if let Some(gpu) = &state.gpu {
        backends.push(gpu.info().driver_backend);
    }
    if let Some(cpu) = &state.cpu {
        backends.push(cpu.info().driver_backend);
    }

    let report = HealthReport {
        service_version: state.version.clone(),
        pipe_name: state.pipe_name.clone(),
        sqlite_ok,
        watchdog_status,
        active_profile_id,
        loaded_backends: backends,
        is_elevated: is_process_elevated(),
        running_as_service: state.running_as_service,
    };

    RpcResponse::ok(id, serde_json::to_value(report).unwrap_or_default())
}

fn handle_environment(id: &str, state: &ServiceState) -> RpcResponse {
    let (service_scm_installed, service_scm_running) = query_scm_status();
    let pawnio = probe_diagnostics();
    let (equalizer_apo_installed, equalizer_apo_linked) = check_equalizer_apo_status();
    let status = EnvironmentStatus {
        service_elevated: is_process_elevated(),
        service_scm_installed,
        service_scm_running,
        pawnio_installed: pawnio.driver_device_ok,
        pawnio_lib_present: pawnio.lib_present,
        pawnio_modules_present: pawnio.modules_present,
        equalizer_apo_installed,
        equalizer_apo_linked,
        eq_config_path: state
            .data_dir
            .join("controlhub_eq.txt")
            .display()
            .to_string(),
    };
    RpcResponse::ok(id, serde_json::to_value(status).unwrap_or_default())
}

fn handle_shutdown(id: &str, state: &ServiceState) -> RpcResponse {
    if state.running_as_service {
        return RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "reason": "ControlHubService SCM deve ser parado via gerenciador de serviços" })),
        );
    }
    if let Some(ref tx) = state.shutdown_tx {
        let _ = tx.send(true);
    }
    RpcResponse::ok(id, serde_json::json!({ "shutting_down": true }))
}

fn handle_list_devices(id: &str, state: &ServiceState) -> RpcResponse {
    let mut devices = HidManager::enumerate_peripherals();
    if let Some(gpu) = &state.gpu {
        devices.push(gpu.info());
    }
    if let Some(cpu) = &state.cpu {
        let mut cpu_info = cpu.info();
        if let Some(obj) = cpu_info.capabilities.as_object_mut() {
            obj.insert(
                "pawnio_available".to_string(),
                serde_json::Value::Bool(cpu.is_pawnio_available()),
            );
        }
        devices.push(cpu_info);
    }
    if let Err(err) = state.repo.upsert_devices(&devices) {
        warn!(error = %err, "Falha ao persistir dispositivos enumerados");
    }
    RpcResponse::ok(id, serde_json::json!({ "devices": devices }))
}

fn handle_apply_gpu_oc(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let cfg: GpuOcConfig = match serde_json::from_value(params) {
        Ok(c) => c,
        Err(e) => {
            return RpcResponse::err(
                id,
                RpcErrorCode::ValidationError,
                "VALIDATION_ERROR",
                Some(serde_json::json!({ "reason": e.to_string() })),
            );
        }
    };

    let Some(gpu) = &state.gpu else {
        return RpcResponse::err(
            id,
            RpcErrorCode::DeviceNotFound,
            "E_DEVICE_NOT_FOUND",
            Some(serde_json::json!({ "device_id": cfg.device_id })),
        );
    };

    if let Err(reason) = HardwareClampValidator::validate_gpu_oc(&cfg, &gpu.capabilities()) {
        return RpcResponse::err(
            id,
            RpcErrorCode::SafetyLimitExceeded,
            "E_SAFETY_LIMIT_EXCEEDED",
            Some(serde_json::json!({ "reason": reason })),
        );
    }

    if state.repo.get_watchdog_status().ok() == Some(WatchdogStatus::PendingVerification) {
        return RpcResponse::err(
            id,
            RpcErrorCode::WatchdogPending,
            "E_WATCHDOG_PENDING",
            Some(serde_json::json!({ "remaining_seconds": 30 })),
        );
    }

    if cfg.require_confirmation {
        if let Err(err) = OcBootWatchdog::begin_transaction(&state.repo, &cfg.profile_id) {
            return RpcResponse::err(
                id,
                RpcErrorCode::InternalError,
                "INTERNAL_ERROR",
                Some(serde_json::json!({ "reason": err.to_string() })),
            );
        }
    }

    if let Err(err) = gpu.apply_oc(&cfg) {
        let _ = gpu.reset_to_stock();
        let _ = OcBootWatchdog::trip_and_reset(&state.repo, "user_ui");
        return RpcResponse::err(
            id,
            RpcErrorCode::DriverIoFailure,
            "E_DRIVER_IO_FAILURE",
            Some(serde_json::json!({ "reason": err })),
        );
    }

    if let Err(err) = state.repo.save_gpu_oc_preset(&cfg) {
        warn!(error = %err, "Falha ao persistir preset GPU OC");
    }

    let status_str = if cfg.require_confirmation {
        "pending_verification"
    } else {
        "idle"
    };

    RpcResponse::ok(
        id,
        serde_json::json!({
            "applied": true,
            "watchdog_status": status_str,
            "confirm_deadline_seconds": 30
        }),
    )
}

fn handle_confirm_oc(id: &str, state: &ServiceState) -> RpcResponse {
    match OcBootWatchdog::confirm_stability(&state.repo) {
        Ok(()) => RpcResponse::ok(id, serde_json::json!({ "confirmed": true, "watchdog_status": "idle" })),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::InternalError,
            "INTERNAL_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_panic_reset(id: &str, state: &ServiceState) -> RpcResponse {
    if let Some(gpu) = &state.gpu {
        let _ = gpu.reset_to_stock();
    }
    if let Some(cpu) = &state.cpu {
        let _ = cpu.reset_to_stock();
    }
    match OcBootWatchdog::trip_and_reset(&state.repo, "panic_hotkey") {
        Ok(()) => RpcResponse::ok(id, serde_json::json!({ "reset": true, "watchdog_status": "idle" })),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::InternalError,
            "INTERNAL_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_apply_cpu_oc(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let cfg: CpuOcConfig = match serde_json::from_value(params) {
        Ok(c) => c,
        Err(e) => {
            return RpcResponse::err(
                id,
                RpcErrorCode::ValidationError,
                "VALIDATION_ERROR",
                Some(serde_json::json!({ "reason": e.to_string() })),
            );
        }
    };

    if let Err(reason) = HardwareClampValidator::validate_cpu_oc(&cfg) {
        return RpcResponse::err(
            id,
            RpcErrorCode::SafetyLimitExceeded,
            "E_SAFETY_LIMIT_EXCEEDED",
            Some(serde_json::json!({ "reason": reason })),
        );
    }

    let Some(cpu) = &state.cpu else {
        return RpcResponse::err(
            id,
            RpcErrorCode::DeviceNotFound,
            "E_DEVICE_NOT_FOUND",
            None,
        );
    };

    if !cpu.is_pawnio_available() {
        return RpcResponse::err(
            id,
            RpcErrorCode::HardwareUnsupported,
            "E_HARDWARE_UNSUPPORTED",
            Some(serde_json::json!({ "reason": r"Driver PawnIO não detectado (\\.\PawnIO)" })),
        );
    }

    if state.repo.get_watchdog_status().ok() == Some(WatchdogStatus::PendingVerification) {
        return RpcResponse::err(
            id,
            RpcErrorCode::WatchdogPending,
            "E_WATCHDOG_PENDING",
            Some(serde_json::json!({ "remaining_seconds": 30 })),
        );
    }

    if let Err(err) = OcBootWatchdog::begin_transaction(&state.repo, &cfg.profile_id) {
        return RpcResponse::err(
            id,
            RpcErrorCode::InternalError,
            "INTERNAL_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        );
    }

    if let Err(err) = cpu.apply_oc(&cfg) {
        let _ = cpu.reset_to_stock();
        let _ = OcBootWatchdog::trip_and_reset(&state.repo, "user_ui");
        return RpcResponse::err(
            id,
            RpcErrorCode::DriverIoFailure,
            "E_DRIVER_IO_FAILURE",
            Some(serde_json::json!({ "reason": err })),
        );
    }

    let _ = state.repo.save_cpu_oc_preset(&cfg);
    RpcResponse::ok(
        id,
        serde_json::json!({
            "applied": true,
            "watchdog_status": "pending_verification",
            "confirm_deadline_seconds": 30
        }),
    )
}

fn handle_apply_mouse(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let cfg: MouseConfig = match serde_json::from_value(params) {
        Ok(c) => c,
        Err(e) => {
            return RpcResponse::err(
                id,
                RpcErrorCode::ValidationError,
                "VALIDATION_ERROR",
                Some(serde_json::json!({ "reason": e.to_string() })),
            );
        }
    };
    if let Err(reason) = MouseHidDriver::validate(&cfg) {
        return RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "reason": reason })),
        );
    }

    let hardware_written = match MouseHidDriver::apply(&cfg) {
        Ok(hw) => hw,
        Err(reason) => {
            return RpcResponse::err(
                id,
                RpcErrorCode::DriverIoFailure,
                "E_DRIVER_IO_FAILURE",
                Some(serde_json::json!({ "reason": reason })),
            );
        }
    };
    let json = serde_json::to_string(&cfg).unwrap_or_else(|_| "{}".to_string());
    if let Err(err) = state
        .repo
        .save_peripheral_config(&cfg.profile_id, &cfg.device_id, "mouse_dpi", &json)
    {
        return RpcResponse::err(
            id,
            RpcErrorCode::InternalError,
            "INTERNAL_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        );
    }
    let _ = state.repo.log_audit(
        "user_ui",
        "peripheral.apply_mouse",
        &cfg.device_id,
        "{}",
        &json,
        "success",
    );

    RpcResponse::ok(
        id,
        serde_json::json!({
            "applied": true,
            "hardware_written": hardware_written,
            "device_id": cfg.device_id,
        }),
    )
}

fn handle_apply_keyboard(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let cfg: KeyboardConfig = match serde_json::from_value(params) {
        Ok(c) => c,
        Err(e) => {
            return RpcResponse::err(
                id,
                RpcErrorCode::ValidationError,
                "VALIDATION_ERROR",
                Some(serde_json::json!({ "reason": e.to_string() })),
            );
        }
    };
    if let Err(reason) = KeyboardHidDriver::validate(&cfg) {
        return RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "reason": reason })),
        );
    }

    let hardware_written = match KeyboardHidDriver::apply(&cfg) {
        Ok(hw) => hw,
        Err(reason) => {
            return RpcResponse::err(
                id,
                RpcErrorCode::DriverIoFailure,
                "E_DRIVER_IO_FAILURE",
                Some(serde_json::json!({ "reason": reason })),
            );
        }
    };
    let json = serde_json::to_string(&cfg).unwrap_or_else(|_| "{}".to_string());
    if let Err(err) = state
        .repo
        .save_peripheral_config(&cfg.profile_id, &cfg.device_id, "keyboard_rgb", &json)
    {
        return RpcResponse::err(
            id,
            RpcErrorCode::InternalError,
            "INTERNAL_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        );
    }
    let _ = state.repo.log_audit(
        "user_ui",
        "peripheral.apply_keyboard",
        &cfg.device_id,
        "{}",
        &json,
        "success",
    );

    RpcResponse::ok(
        id,
        serde_json::json!({
            "applied": true,
            "hardware_written": hardware_written,
            "device_id": cfg.device_id,
        }),
    )
}

fn handle_apply_audio(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let cfg: AudioConfig = match serde_json::from_value(params) {
        Ok(c) => c,
        Err(e) => {
            return RpcResponse::err(
                id,
                RpcErrorCode::ValidationError,
                "VALIDATION_ERROR",
                Some(serde_json::json!({ "reason": e.to_string() })),
            );
        }
    };
    match CoreAudioController::apply(&cfg, &state.data_dir) {
        Ok(audio_state) => {
            let json = serde_json::to_string(&cfg).unwrap_or_else(|_| "{}".to_string());
            let _ = state
                .repo
                .save_peripheral_config(&cfg.profile_id, "windows-audio", "audio_eq", &json);
            let _ = state.repo.log_audit(
                "user_ui",
                "peripheral.apply_audio",
                &cfg.profile_id,
                "{}",
                &json,
                "success",
            );
            RpcResponse::ok(id, serde_json::to_value(audio_state).unwrap_or_default())
        }
        Err(reason) => RpcResponse::err(
            id,
            RpcErrorCode::DriverIoFailure,
            "E_DRIVER_IO_FAILURE",
            Some(serde_json::json!({ "reason": reason })),
        ),
    }
}

fn handle_list_profiles(id: &str, state: &ServiceState) -> RpcResponse {
    match state.repo.list_profiles() {
        Ok(profiles) => RpcResponse::ok(id, serde_json::json!({ "profiles": profiles })),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::InternalError,
            "INTERNAL_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_create_profile(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let req: CreateProfileParams = match serde_json::from_value(params) {
        Ok(p) => p,
        Err(e) => {
            return RpcResponse::err(
                id,
                RpcErrorCode::ValidationError,
                "VALIDATION_ERROR",
                Some(serde_json::json!({ "reason": e.to_string() })),
            );
        }
    };
    match state.repo.create_profile(&req.name, &req.description) {
        Ok(profile) => RpcResponse::ok(id, serde_json::to_value(profile).unwrap_or_default()),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_activate_profile(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let Some(profile_id) = params.get("profile_id").and_then(|v| v.as_str()) else {
        return RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "field": "profile_id" })),
        );
    };
    match state.repo.activate_profile(profile_id) {
        Ok(()) => {
            reapply_profile_bundle(profile_id, state);
            RpcResponse::ok(id, serde_json::json!({ "activated": true, "profile_id": profile_id }))
        }
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_delete_profile(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let Some(profile_id) = params.get("profile_id").and_then(|v| v.as_str()) else {
        return RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "field": "profile_id" })),
        );
    };
    match state.repo.delete_profile(profile_id) {
        Ok(()) => RpcResponse::ok(id, serde_json::json!({ "deleted": true, "profile_id": profile_id })),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_add_app_rule(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let Some(profile_id) = params.get("profile_id").and_then(|v| v.as_str()) else {
        return RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "field": "profile_id" })),
        );
    };
    let Some(exe) = params.get("executable_name").and_then(|v| v.as_str()) else {
        return RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "field": "executable_name" })),
        );
    };
    match state.repo.add_app_rule(profile_id, exe) {
        Ok(rule) => RpcResponse::ok(id, serde_json::to_value(rule).unwrap_or_default()),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_list_app_rules(id: &str, state: &ServiceState) -> RpcResponse {
    match state.repo.list_app_rules() {
        Ok(rules) => RpcResponse::ok(id, serde_json::json!({ "rules": rules })),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::InternalError,
            "INTERNAL_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_delete_app_rule(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let Some(rule_id) = params.get("rule_id").and_then(|v| v.as_str()) else {
        return RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "field": "rule_id" })),
        );
    };
    match state.repo.delete_app_rule(rule_id) {
        Ok(()) => RpcResponse::ok(id, serde_json::json!({ "deleted": true })),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::InternalError,
            "INTERNAL_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_activate_by_app(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let Some(exe) = params.get("executable_name").and_then(|v| v.as_str()) else {
        return RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "field": "executable_name" })),
        );
    };
    match state.repo.find_profile_for_executable(exe) {
        Ok(Some(profile_id)) => {
            if let Err(err) = state.repo.activate_profile(&profile_id) {
                return RpcResponse::err(
                    id,
                    RpcErrorCode::InternalError,
                    "INTERNAL_ERROR",
                    Some(serde_json::json!({ "reason": err.to_string() })),
                );
            }
            reapply_profile_bundle(&profile_id, state);
            let _ = state.repo.log_audit(
                "auto_watcher",
                "profile.activate_by_app",
                &profile_id,
                "{}",
                &serde_json::json!({ "executable": exe }).to_string(),
                "success",
            );
            RpcResponse::ok(id, serde_json::json!({ "switched": true, "profile_id": profile_id }))
        }
        Ok(None) => RpcResponse::ok(id, serde_json::json!({ "switched": false })),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::InternalError,
            "INTERNAL_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_export_profile(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let Some(profile_id) = params.get("profile_id").and_then(|v| v.as_str()) else {
        return RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "field": "profile_id" })),
        );
    };
    match state.repo.export_profile_json(profile_id) {
        Ok(bundle) => RpcResponse::ok(id, bundle),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_import_profile(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let payload = params.get("bundle").cloned().unwrap_or(params);
    match state.repo.import_profile_json(&payload) {
        Ok(profile) => {
            let _ = state.repo.log_audit(
                "user_ui",
                "profile.import",
                &profile.id,
                "{}",
                &serde_json::to_string(&profile).unwrap_or_else(|_| "{}".to_string()),
                "success",
            );
            RpcResponse::ok(id, serde_json::to_value(profile).unwrap_or_default())
        }
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

/// Reaplica configurações salvas do perfil (mouse, teclado, áudio/EQ e plano de energia CPU).
pub fn reapply_profile_bundle(profile_id: &str, state: &ServiceState) {
    let Ok(bundle) = state.repo.load_profile_bundle(profile_id) else {
        return;
    };
    if let Some(ref m) = bundle.mouse {
        if MouseHidDriver::validate(m).is_ok() {
            let _ = MouseHidDriver::apply(m);
        }
    }
    if let Some(ref k) = bundle.keyboard {
        if KeyboardHidDriver::validate(k).is_ok() {
            let _ = KeyboardHidDriver::apply(k);
        }
    }
    if let Some(ref a) = bundle.audio {
        let _ = CoreAudioController::apply(a, &state.data_dir);
    }
    if let Some(ref cp) = bundle.cpu_power {
        let _ = CpuPowerController::apply(cp);
    }
}

fn handle_list_macros(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let profile_id = params
        .get("profile_id")
        .and_then(|v| v.as_str())
        .unwrap_or(crate::db::repository::STOCK_PROFILE_ID);
    match state.repo.list_macros(profile_id) {
        Ok(macros) => RpcResponse::ok(id, serde_json::json!({ "macros": macros })),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::InternalError,
            "INTERNAL_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_save_macro(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let profile_id = params
        .get("profile_id")
        .and_then(|v| v.as_str())
        .unwrap_or(crate::db::repository::STOCK_PROFILE_ID);
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let trigger = params
        .get("trigger_key")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let repeat_mode = params
        .get("repeat_mode")
        .and_then(|v| v.as_str())
        .unwrap_or("once");
    let steps: Vec<MacroStep> = params
        .get("steps")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();

    match state
        .repo
        .save_macro(profile_id, name, trigger, &steps, repeat_mode)
    {
        Ok(m) => RpcResponse::ok(id, serde_json::to_value(m).unwrap_or_default()),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_delete_macro(id: &str, params: serde_json::Value, state: &ServiceState) -> RpcResponse {
    let Some(macro_id) = params.get("macro_id").and_then(|v| v.as_str()) else {
        return RpcResponse::err(
            id,
            RpcErrorCode::ValidationError,
            "VALIDATION_ERROR",
            Some(serde_json::json!({ "field": "macro_id" })),
        );
    };
    match state.repo.delete_macro(macro_id) {
        Ok(()) => RpcResponse::ok(id, serde_json::json!({ "deleted": true })),
        Err(err) => RpcResponse::err(
            id,
            RpcErrorCode::InternalError,
            "INTERNAL_ERROR",
            Some(serde_json::json!({ "reason": err.to_string() })),
        ),
    }
}

fn handle_set_display_refresh(
    id: &str,
    params: serde_json::Value,
    state: &ServiceState,
) -> RpcResponse {
    let req: SetMonitorRefreshParams = match serde_json::from_value(params) {
        Ok(p) => p,
        Err(e) => {
            return RpcResponse::err(
                id,
                RpcErrorCode::ValidationError,
                "VALIDATION_ERROR",
                Some(serde_json::json!({ "reason": e.to_string() })),
            );
        }
    };
    match DisplayController::set_refresh_rate(&req.device_name, req.refresh_hz) {
        Ok(mon) => {
            let _ = state.repo.log_audit(
                "user_ui",
                "display.set_refresh",
                &req.device_name,
                "{}",
                &serde_json::json!({ "refresh_hz": req.refresh_hz }).to_string(),
                "success",
            );
            RpcResponse::ok(id, serde_json::to_value(mon).unwrap_or_default())
        }
        Err(reason) => RpcResponse::err(
            id,
            RpcErrorCode::DriverIoFailure,
            "E_DRIVER_IO_FAILURE",
            Some(serde_json::json!({ "reason": reason })),
        ),
    }
}

fn handle_apply_cpu_power(
    id: &str,
    params: serde_json::Value,
    state: &ServiceState,
) -> RpcResponse {
    let cfg: CpuPowerConfig = match serde_json::from_value(params) {
        Ok(c) => c,
        Err(e) => {
            return RpcResponse::err(
                id,
                RpcErrorCode::ValidationError,
                "VALIDATION_ERROR",
                Some(serde_json::json!({ "reason": e.to_string() })),
            );
        }
    };
    match CpuPowerController::apply(&cfg) {
        Ok(new_state) => {
            let _ = state.repo.save_cpu_power_preset(&cfg);
            let _ = state.repo.log_audit(
                "user_ui",
                "cpu.apply_power",
                &cfg.profile_id,
                "{}",
                &serde_json::to_string(&cfg).unwrap_or_else(|_| "{}".to_string()),
                "success",
            );
            RpcResponse::ok(id, serde_json::to_value(new_state).unwrap_or_default())
        }
        Err(reason) => RpcResponse::err(
            id,
            RpcErrorCode::DriverIoFailure,
            "E_DRIVER_IO_FAILURE",
            Some(serde_json::json!({ "reason": reason })),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hal::gpu::GpuTelemetry;
    use crate::safety::clamps::GpuCapabilities;
    use shared_types::{DeviceInfo, DeviceKind};
    use tempfile::tempdir;

    struct FailingGpu;
    impl GpuDriver for FailingGpu {
        fn info(&self) -> DeviceInfo {
            DeviceInfo {
                id: "gpu:10de:2684:0".to_string(),
                kind: DeviceKind::Gpu,
                vendor_id: "10de".to_string(),
                product_id: "2684".to_string(),
                serial_number: None,
                display_name: "Mock GPU".to_string(),
                driver_backend: DriverBackend::Nvapi,
                connected: true,
                battery_percent: None,
                capabilities: serde_json::json!({}),
            }
        }
        fn capabilities(&self) -> GpuCapabilities {
            GpuCapabilities::default()
        }
        fn read_telemetry(&self) -> GpuTelemetry {
            GpuTelemetry::default()
        }
        fn apply_oc(&self, _cfg: &GpuOcConfig) -> Result<(), String> {
            Err("nvapi error -104".to_string())
        }
        fn reset_to_stock(&self) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn dispatches_system_health_and_profile_crud() {
        let dir = tempdir().expect("tempdir");
        let repo = SqliteRepository::open(&dir.path().join("test.db")).expect("open");
        let telemetry = Arc::new(TelemetryCollector::new(None, None));
        let state = ServiceState {
            repo,
            pipe_name: r"\\.\pipe\controlhub-test".to_string(),
            data_dir: dir.path().to_path_buf(),
            version: "0.1.0".to_string(),
            gpu: None,
            cpu: None,
            telemetry,
            running_as_service: false,
            shutdown_tx: None,
        };

        let health_req = RpcRequest::new("1", "system.health", serde_json::json!({}));
        let health_resp = dispatch_request(health_req, &state);
        assert!(health_resp.error.is_none());
        assert_eq!(health_resp.result.expect("result")["sqlite_ok"], true);

        let create_req = RpcRequest::new(
            "2",
            "profile.create",
            serde_json::json!({ "name": "FPS Competitivo", "description": "800 DPI + EQ" }),
        );
        let new_id = dispatch_request(create_req, &state).result.unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();

        assert!(dispatch_request(
            RpcRequest::new("3", "profile.activate", serde_json::json!({ "profile_id": new_id })),
            &state
        )
        .error
        .is_none());

        assert!(dispatch_request(
            RpcRequest::new("4", "profile.delete", serde_json::json!({ "profile_id": new_id })),
            &state
        )
        .error
        .is_none());
    }

    #[test]
    fn rolls_back_watchdog_when_gpu_driver_fails() {
        let dir = tempdir().expect("tempdir");
        let repo = SqliteRepository::open(&dir.path().join("oc_fail.db")).expect("open");
        let gpu: Arc<dyn GpuDriver> = Arc::new(FailingGpu);
        let telemetry = Arc::new(TelemetryCollector::new(Some(gpu.clone()), None));
        let state = ServiceState {
            repo,
            pipe_name: r"\\.\pipe\controlhub-test".to_string(),
            data_dir: dir.path().to_path_buf(),
            version: "0.1.0".to_string(),
            gpu: Some(gpu),
            cpu: None,
            telemetry,
            running_as_service: false,
            shutdown_tx: None,
        };

        let req = RpcRequest::new(
            "10",
            "overclock.apply_gpu",
            serde_json::json!({
                "profile_id": "00000000-0000-4000-8000-000000000001",
                "device_id": "gpu:10de:2684:0",
                "core_clock_offset_mhz": 100,
                "mem_clock_offset_mhz": 400,
                "power_limit_percent": 110,
                "temp_limit_celsius": 83,
                "voltage_offset_mv": 0,
                "zero_rpm_enabled": true,
                "fan_curve": null,
                "require_confirmation": true
            }),
        );
        let resp = dispatch_request(req, &state);
        assert_eq!(resp.error.unwrap().code, RpcErrorCode::DriverIoFailure as i32);
        assert_eq!(state.repo.get_watchdog_status().unwrap(), WatchdogStatus::Idle);
    }

    #[test]
    fn degrades_gracefully_on_cpu_oc_when_pawnio_missing() {
        use crate::hal::cpu::{amd_smu::AmdSmuDriver, CpuDriver};
        let dir = tempdir().expect("tempdir");
        let repo = SqliteRepository::open(&dir.path().join("cpu_nopawn.db")).expect("open");
        let cpu_info = DeviceInfo {
            id: "cpu:1022:0000:0".to_string(),
            kind: DeviceKind::Cpu,
            vendor_id: "1022".to_string(),
            product_id: "0000".to_string(),
            serial_number: None,
            display_name: "AMD Ryzen 7".to_string(),
            driver_backend: DriverBackend::AmdSmu,
            connected: true,
            battery_percent: None,
            capabilities: serde_json::json!({}),
        };
        let cpu: Arc<dyn CpuDriver> = Arc::new(AmdSmuDriver::new(cpu_info, false));
        let telemetry = Arc::new(TelemetryCollector::new(None, Some(cpu.clone())));
        let state = ServiceState {
            repo,
            pipe_name: r"\\.\pipe\controlhub-test".to_string(),
            data_dir: dir.path().to_path_buf(),
            version: "0.1.0".to_string(),
            gpu: None,
            cpu: Some(cpu),
            telemetry,
            running_as_service: false,
            shutdown_tx: None,
        };

        let req = RpcRequest::new(
            "11",
            "overclock.apply_cpu",
            serde_json::json!({
                "profile_id": "00000000-0000-4000-8000-000000000001",
                "vendor": "amd",
                "ppt_watts": 120,
                "tdc_amps": 85,
                "edc_amps": 130,
                "boost_override_mhz": 100,
                "pl1_watts": null,
                "pl2_watts": null,
                "core_voltage_offset_mv": -20,
                "per_core_offsets": []
            }),
        );
        let resp = dispatch_request(req, &state);
        assert_eq!(resp.error.unwrap().code, RpcErrorCode::HardwareUnsupported as i32);
    }
}
