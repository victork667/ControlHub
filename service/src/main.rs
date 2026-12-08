use std::path::PathBuf;
use std::sync::Arc;

use controlhub_service::db::repository::{SqliteRepository, STOCK_PROFILE_ID};
use controlhub_service::hal::cpu::{detect_primary_cpu, CpuDriver};
use controlhub_service::hal::gpu::{detect_primary_gpu, GpuDriver};
use controlhub_service::ipc::pipe_server::{reapply_profile_bundle, JsonRpcServer, ServiceState};
use controlhub_service::logging::{backup_database_if_needed, init_service_logging};
use controlhub_service::safety::watchdog::OcBootWatchdog;
use controlhub_service::scm::{request_existing_service_shutdown, run_windows_service};
use controlhub_service::telemetry::collector::TelemetryCollector;
use shared_types::DEFAULT_PIPE_NAME;
use tokio::sync::watch;
use tracing::{error, info, warn};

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

async fn run_service_runtime(
    running_as_service: bool,
    replace_existing: bool,
    shutdown_tx: watch::Sender<bool>,
    shutdown_rx: watch::Receiver<bool>,
) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = resolve_data_dir();
    init_service_logging(&data_dir);

    let db_path = data_dir.join("controlhub.db");
    backup_database_if_needed(&data_dir, &db_path);
    let pipe_name = resolve_pipe_name();

    if replace_existing {
        info!(pipe_name = %pipe_name, "Solicitando encerramento da instância anterior não elevada");
        request_existing_service_shutdown(&pipe_name).await;
    }

    info!(
        db_path = %db_path.display(),
        pipe_name = %pipe_name,
        running_as_service,
        "Iniciando ControlHubService"
    );

    let repo = SqliteRepository::open(&db_path)?;
    let restored = OcBootWatchdog::recover_on_boot(&repo)?;
    if let Some(ref pid) = restored {
        warn!(restored_profile = %pid, "Boot Watchdog detectou encerramento abrupto e restaurou Stock");
    }

    let gpu: Option<Arc<dyn GpuDriver>> = detect_primary_gpu().map(Arc::from);
    let cpu: Option<Arc<dyn CpuDriver>> = Some(Arc::from(detect_primary_cpu()));
    let telemetry = Arc::new(TelemetryCollector::new(gpu.clone(), cpu.clone()));

    let state = ServiceState {
        repo: repo.clone(),
        pipe_name,
        data_dir,
        version: env!("CARGO_PKG_VERSION").to_string(),
        gpu,
        cpu,
        telemetry,
        running_as_service,
        shutdown_tx: Some(shutdown_tx.clone()),
    };

    if restored.is_none() {
        if let Ok(active_pid) = repo.get_active_profile_id() {
            if active_pid != STOCK_PROFILE_ID {
                reapply_profile_bundle(&active_pid, &state);
            }
        }
    }

    let server = JsonRpcServer::new(state);
    if !running_as_service {
        let tx = shutdown_tx;
        tokio::spawn(async move {
            if tokio::signal::ctrl_c().await.is_ok() {
                info!("Sinal Ctrl+C recebido; encerrando ControlHubService");
                let _ = tx.send(true);
            }
        });
    }

    // Em modo --replace aguardamos breve liberação do handle anterior antes de falhar.
    let max_attempts = if replace_existing { 6 } else { 1 };
    for attempt in 1..=max_attempts {
        match server.run_until(shutdown_rx.clone()).await {
            Ok(()) => return Ok(()),
            Err(err) if attempt < max_attempts => {
                warn!(attempt, error = %err, "Pipe ocupado durante troca elevada; tentando novamente");
                tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            }
            Err(err) => return Err(Box::new(err)),
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let is_scm_service = args.iter().any(|a| a == "--service");
    let replace_existing = args.iter().any(|a| a == "--replace");

    if is_scm_service {
        run_windows_service(|scm_rx| {
            let Ok(rt) = tokio::runtime::Runtime::new() else {
                return;
            };
            let (tx, rx) = watch::channel(false);
            rt.spawn(async move {
                let mut forward = scm_rx;
                while !*forward.borrow() {
                    if forward.changed().await.is_err() {
                        break;
                    }
                }
                let _ = tx.send(true);
            });
            if let Err(err) = rt.block_on(run_service_runtime(
                true,
                false,
                watch::channel(false).0,
                rx,
            )) {
                error!(error = %err, "Falha fatal em ControlHubService (SCM)");
            }
        })
        .map_err(std::io::Error::other)?;
        return Ok(());
    }

    let rt = tokio::runtime::Runtime::new()?;
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    rt.block_on(run_service_runtime(
        false,
        replace_existing,
        shutdown_tx,
        shutdown_rx,
    ))
}
