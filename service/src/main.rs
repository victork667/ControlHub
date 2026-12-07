mod db;
mod hal;
mod ipc;
mod safety;
mod telemetry;

use std::path::PathBuf;
use std::sync::Arc;

use shared_types::DEFAULT_PIPE_NAME;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

use crate::db::repository::SqliteRepository;
use crate::hal::cpu::{detect_primary_cpu, CpuDriver};
use crate::hal::gpu::{detect_primary_gpu, GpuDriver};
use crate::ipc::pipe_server::{JsonRpcServer, ServiceState};
use crate::safety::watchdog::OcBootWatchdog;
use crate::telemetry::collector::TelemetryCollector;

fn resolve_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CONTROLHUB_DATA_DIR") {
        return PathBuf::from(dir);
    }
    if let Ok(program_data) = std::env::var("PROGRAMDATA") {
        return PathBuf::from(program_data).join("ControlHub");
    }
    PathBuf::from(".").join("data")
}

fn resolve_pipe_name() -> String {
    match std::env::var("CONTROLHUB_PIPE_NAME") {
        Ok(name) if name.starts_with(r"\\.\pipe\") => name,
        _ => DEFAULT_PIPE_NAME.to_string(),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let filter = EnvFilter::try_from_env("CONTROLHUB_LOG_LEVEL")
        .unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let data_dir = resolve_data_dir();
    let db_path = data_dir.join("controlhub.db");
    let pipe_name = resolve_pipe_name();

    info!(db_path = %db_path.display(), pipe_name = %pipe_name, "Iniciando ControlHubService");

    let repo = SqliteRepository::open(&db_path)?;
    if let Some(restored) = OcBootWatchdog::recover_on_boot(&repo)? {
        warn!(restored_profile = %restored, "Boot Watchdog detectou encerramento abrupto e restaurou Stock");
    }

    let gpu: Option<Arc<dyn GpuDriver>> = detect_primary_gpu().map(Arc::from);
    let cpu: Option<Arc<dyn CpuDriver>> = Some(Arc::from(detect_primary_cpu()));
    let telemetry = Arc::new(TelemetryCollector::new(gpu.clone(), cpu.clone()));

    let server = JsonRpcServer::new(ServiceState {
        repo,
        pipe_name,
        data_dir,
        version: env!("CARGO_PKG_VERSION").to_string(),
        gpu,
        cpu,
        telemetry,
    });

    tokio::select! {
        res = server.run() => {
            res?;
        }
        _ = tokio::signal::ctrl_c() => {
            info!("Sinal Ctrl+C recebido; encerrando ControlHubService");
        }
    }

    Ok(())
}
