use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use shared_types::RpcRequest;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::windows::named_pipe::ClientOptions;
use tokio::sync::watch;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::System::Services::{
    CloseServiceHandle, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx,
    RegisterServiceCtrlHandlerExW, SetServiceStatus, StartServiceCtrlDispatcherW,
    SC_MANAGER_CONNECT, SC_STATUS_PROCESS_INFO, SERVICE_ACCEPT_SHUTDOWN, SERVICE_ACCEPT_STOP,
    SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP, SERVICE_QUERY_STATUS, SERVICE_RUNNING,
    SERVICE_START_PENDING, SERVICE_STATUS, SERVICE_STATUS_HANDLE, SERVICE_STATUS_PROCESS,
    SERVICE_STOPPED, SERVICE_STOP_PENDING, SERVICE_TABLE_ENTRYW, SERVICE_WIN32_OWN_PROCESS,
};

pub const WINDOWS_SERVICE_NAME: &str = "ControlHubService";

struct ServiceRuntimeHooks {
    status_handle: usize,
    shutdown_tx: watch::Sender<bool>,
    runner: Box<dyn FnOnce(watch::Receiver<bool>) + Send + 'static>,
}

static SCM_HOOKS: OnceLock<Mutex<Option<ServiceRuntimeHooks>>> = OnceLock::new();

/// Consulta o Windows Service Control Manager para saber se `ControlHubService` está instalado/rodando.
pub fn query_scm_status() -> (bool, bool) {
    unsafe {
        let Ok(scm) = OpenSCManagerW(None, None, SC_MANAGER_CONNECT) else {
            return (false, false);
        };
        let name: Vec<u16> = WINDOWS_SERVICE_NAME
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let Ok(svc) = OpenServiceW(scm, PCWSTR(name.as_ptr()), SERVICE_QUERY_STATUS) else {
            let _ = CloseServiceHandle(scm);
            return (false, false);
        };
        let mut status = SERVICE_STATUS_PROCESS::default();
        let mut needed = 0u32;
        let buf = std::slice::from_raw_parts_mut(
            (&mut status as *mut SERVICE_STATUS_PROCESS).cast::<u8>(),
            std::mem::size_of::<SERVICE_STATUS_PROCESS>(),
        );
        let ok = QueryServiceStatusEx(svc, SC_STATUS_PROCESS_INFO, Some(buf), &mut needed).is_ok();
        let running = ok && status.dwCurrentState == SERVICE_RUNNING;
        let _ = CloseServiceHandle(svc);
        let _ = CloseServiceHandle(scm);
        (true, running)
    }
}

/// Pede educadamente à instância não-privilegiada anterior do serviço para encerrar antes do `--replace`.
pub async fn request_existing_service_shutdown(pipe_name: &str) {
    let Ok(mut client) = ClientOptions::new().open(pipe_name) else {
        return;
    };
    let req = RpcRequest::new("replace-shutdown", "system.shutdown", serde_json::json!({}));
    if let Ok(bytes) = serde_json::to_vec(&req) {
        let len = (bytes.len() as u32).to_le_bytes();
        let _ = client.write_all(&len).await;
        let _ = client.write_all(&bytes).await;
        let _ = client.flush().await;
        let mut ack = [0u8; 4];
        let _ = client.read(&mut ack).await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
}

/// Inicia o ciclo de vida nativo do Windows Service Control Manager (`--service`).
pub fn run_windows_service<F>(run_fn: F) -> Result<(), String>
where
    F: FnOnce(watch::Receiver<bool>) + Send + 'static,
{
    let (shutdown_tx, _) = watch::channel(false);
    let slot = SCM_HOOKS.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
        *guard = Some(ServiceRuntimeHooks {
            status_handle: 0,
            shutdown_tx,
            runner: Box::new(run_fn),
        });
    }

    let mut svc_name: Vec<u16> = WINDOWS_SERVICE_NAME
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let table = [
        SERVICE_TABLE_ENTRYW {
            lpServiceName: PWSTR(svc_name.as_mut_ptr()),
            lpServiceProc: Some(service_main),
        },
        SERVICE_TABLE_ENTRYW {
            lpServiceName: PWSTR::null(),
            lpServiceProc: None,
        },
    ];

    unsafe {
        StartServiceCtrlDispatcherW(table.as_ptr())
            .map_err(|e| format!("StartServiceCtrlDispatcherW falhou: {e}"))
    }
}

unsafe extern "system" fn service_main(_argc: u32, _argv: *mut PWSTR) {
    let name: Vec<u16> = WINDOWS_SERVICE_NAME
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let Ok(handle) = RegisterServiceCtrlHandlerExW(PCWSTR(name.as_ptr()), Some(service_ctrl_handler), None)
    else {
        return;
    };

    report_status(handle, SERVICE_START_PENDING, 0, 3000);

    let (shutdown_rx, runner) = {
        let Some(slot) = SCM_HOOKS.get() else {
            report_status(handle, SERVICE_STOPPED, 1, 0);
            return;
        };
        let Ok(mut guard) = slot.lock() else {
            report_status(handle, SERVICE_STOPPED, 1, 0);
            return;
        };
        let Some(mut hooks) = guard.take() else {
            report_status(handle, SERVICE_STOPPED, 1, 0);
            return;
        };
        hooks.status_handle = handle.0 as usize;
        let rx = hooks.shutdown_tx.subscribe();
        let runner = hooks.runner;
        // Re-armazena apenas o sender/handle para responder STOP/SHUTDOWN
        *guard = Some(ServiceRuntimeHooks {
            status_handle: handle.0 as usize,
            shutdown_tx: hooks.shutdown_tx,
            runner: Box::new(|_| {}),
        });
        (rx, runner)
    };

    report_status(handle, SERVICE_RUNNING, SERVICE_ACCEPT_STOP | SERVICE_ACCEPT_SHUTDOWN, 0);
    runner(shutdown_rx);
    report_status(handle, SERVICE_STOPPED, 0, 0);
}

unsafe extern "system" fn service_ctrl_handler(
    control: u32,
    _event_type: u32,
    _event_data: *mut c_void,
    _context: *mut c_void,
) -> u32 {
    if control == SERVICE_CONTROL_STOP || control == SERVICE_CONTROL_SHUTDOWN {
        if let Some(slot) = SCM_HOOKS.get() {
            if let Ok(guard) = slot.lock() {
                if let Some(ref hooks) = *guard {
                    let handle = SERVICE_STATUS_HANDLE(hooks.status_handle as *mut c_void);
                    report_status(handle, SERVICE_STOP_PENDING, 0, 5000);
                    let _ = hooks.shutdown_tx.send(true);
                }
            }
        }
        return 0;
    }
    0
}

unsafe fn report_status(
    handle: SERVICE_STATUS_HANDLE,
    state: windows::Win32::System::Services::SERVICE_STATUS_CURRENT_STATE,
    accepted: u32,
    wait_hint_ms: u32,
) {
    let status = SERVICE_STATUS {
        dwServiceType: SERVICE_WIN32_OWN_PROCESS,
        dwCurrentState: state,
        dwControlsAccepted: accepted,
        dwWin32ExitCode: 0,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        dwWaitHint: wait_hint_ms,
    };
    let _ = SetServiceStatus(handle, &status);
}
