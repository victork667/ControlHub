use std::path::PathBuf;
use std::sync::Arc;

use shared_types::{
    AudioConfig, CreateProfileParams, DriverBackend, HealthReport, KeyboardConfig, MouseConfig,
    RpcErrorCode, RpcRequest, RpcResponse, MAX_IPC_FRAME_BYTES,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use tracing::{error, info, warn};

use crate::db::repository::SqliteRepository;
use crate::hal::audio::core_audio::CoreAudioController;
use crate::hal::hid::keyboard::KeyboardHidDriver;
use crate::hal::hid::mouse::MouseHidDriver;
use crate::hal::hid::HidManager;

/// Estado compartilhado atendido pelo servidor JSON-RPC.
#[derive(Clone)]
pub struct ServiceState {
    pub repo: SqliteRepository,
    pub pipe_name: String,
    pub data_dir: PathBuf,
    pub version: String,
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

    /// Executa o loop de aceitação de conexões no Named Pipe até cancelamento.
    pub async fn run(&self) -> std::io::Result<()> {
        let mut server = create_pipe_instance(&self.state.pipe_name, true)?;
        info!(pipe = %self.state.pipe_name, "Named Pipe JSON-RPC escutando");

        loop {
            server.connect().await?;
            let connected = server;
            server = create_pipe_instance(&self.state.pipe_name, false)?;

            let state = Arc::clone(&self.state);
            tokio::spawn(async move {
                if let Err(err) = handle_connection(connected, state).await {
                    warn!(error = %err, "Conexão Named Pipe encerrada com erro");
                }
            });
        }
    }
}

fn create_pipe_instance(pipe_name: &str, first: bool) -> std::io::Result<NamedPipeServer> {
    let mut opts = ServerOptions::new();
    opts.first_pipe_instance(first);
    opts.create(pipe_name)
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
        "device.list" => handle_list_devices(&req.id, state),
        "audio.get_state" => {
            let audio = CoreAudioController::read_state();
            RpcResponse::ok(&req.id, serde_json::to_value(audio).unwrap_or_default())
        }
        "peripheral.apply_mouse" => handle_apply_mouse(&req.id, req.params, state),
        "peripheral.apply_keyboard" => handle_apply_keyboard(&req.id, req.params, state),
        "peripheral.apply_audio" => handle_apply_audio(&req.id, req.params, state),
        "profile.list" => handle_list_profiles(&req.id, state),
        "profile.create" => handle_create_profile(&req.id, req.params, state),
        "profile.activate" => handle_activate_profile(&req.id, req.params, state),
        "profile.delete" => handle_delete_profile(&req.id, req.params, state),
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

    let report = HealthReport {
        service_version: state.version.clone(),
        pipe_name: state.pipe_name.clone(),
        sqlite_ok,
        watchdog_status,
        active_profile_id,
        loaded_backends: vec![DriverBackend::HidGeneric, DriverBackend::CoreAudio],
    };

    RpcResponse::ok(id, serde_json::to_value(report).unwrap_or_default())
}

fn handle_list_devices(id: &str, state: &ServiceState) -> RpcResponse {
    let devices = HidManager::enumerate_peripherals();
    if let Err(err) = state.repo.upsert_devices(&devices) {
        warn!(error = %err, "Falha ao persistir dispositivos enumerados");
    }
    RpcResponse::ok(id, serde_json::json!({ "devices": devices }))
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

    let hardware_written = MouseHidDriver::apply(&cfg).unwrap_or(false);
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

    let hardware_written = KeyboardHidDriver::apply(&cfg).unwrap_or(false);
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
        Ok(()) => RpcResponse::ok(id, serde_json::json!({ "activated": true, "profile_id": profile_id })),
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn dispatches_system_health_and_profile_crud() {
        let dir = tempdir().expect("tempdir");
        let repo = SqliteRepository::open(&dir.path().join("test.db")).expect("open");
        let state = ServiceState {
            repo,
            pipe_name: r"\\.\pipe\controlhub-test".to_string(),
            data_dir: dir.path().to_path_buf(),
            version: "0.1.0".to_string(),
        };

        let health_req = RpcRequest::new("1", "system.health", serde_json::json!({}));
        let health_resp = dispatch_request(health_req, &state);
        assert!(health_resp.error.is_none());
        let result = health_resp.result.expect("result");
        assert_eq!(result["sqlite_ok"], true);

        let create_req = RpcRequest::new(
            "2",
            "profile.create",
            serde_json::json!({ "name": "FPS Competitivo", "description": "800 DPI + EQ" }),
        );
        let create_resp = dispatch_request(create_req, &state);
        assert!(create_resp.error.is_none());
        let new_id = create_resp.result.expect("created")["id"]
            .as_str()
            .unwrap()
            .to_string();

        let act_req = RpcRequest::new("3", "profile.activate", serde_json::json!({ "profile_id": new_id }));
        assert!(dispatch_request(act_req, &state).error.is_none());

        let del_req = RpcRequest::new("4", "profile.delete", serde_json::json!({ "profile_id": new_id }));
        assert!(dispatch_request(del_req, &state).error.is_none());
    }
}
