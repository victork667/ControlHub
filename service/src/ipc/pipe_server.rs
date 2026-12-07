use std::sync::Arc;

use shared_types::{
    HealthReport, RpcErrorCode, RpcRequest, RpcResponse, MAX_IPC_FRAME_BYTES,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use tracing::{error, info, warn};

use crate::db::repository::SqliteRepository;

/// Estado compartilhado atendido pelo servidor JSON-RPC.
#[derive(Clone)]
pub struct ServiceState {
    pub repo: SqliteRepository,
    pub pipe_name: String,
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
        "profile.list" => handle_list_profiles(&req.id, state),
        "device.list" => RpcResponse::ok(&req.id, serde_json::json!({ "devices": [] })),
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
        loaded_backends: Vec::new(),
    };

    RpcResponse::ok(id, serde_json::to_value(report).unwrap_or_default())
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

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn dispatches_system_health_and_profile_list() {
        let dir = tempdir().expect("tempdir");
        let repo = SqliteRepository::open(&dir.path().join("test.db")).expect("open");
        let state = ServiceState {
            repo,
            pipe_name: r"\\.\pipe\controlhub-test".to_string(),
            version: "0.1.0".to_string(),
        };

        let health_req = RpcRequest::new("1", "system.health", serde_json::json!({}));
        let health_resp = dispatch_request(health_req, &state);
        assert!(health_resp.error.is_none());
        let result = health_resp.result.expect("result");
        assert_eq!(result["sqlite_ok"], true);
        assert_eq!(result["watchdog_status"], "idle");

        let prof_req = RpcRequest::new("2", "profile.list", serde_json::json!({}));
        let prof_resp = dispatch_request(prof_req, &state);
        assert!(prof_resp.error.is_none());
        assert_eq!(prof_resp.result.expect("profiles")["profiles"].as_array().unwrap().len(), 1);
    }
}
