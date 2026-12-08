use std::sync::Arc;
use std::time::Duration;

use controlhub_service::db::repository::{SqliteRepository, STOCK_PROFILE_ID};
use controlhub_service::hal::cpu::intel_msr::IntelMsrDriver;
use controlhub_service::hal::cpu::CpuDriver;
use controlhub_service::hal::gpu::{GpuDriver, GpuTelemetry};
use controlhub_service::ipc::pipe_server::{dispatch_request, ServiceState};
use controlhub_service::safety::clamps::GpuCapabilities;
use controlhub_service::safety::watchdog::OcBootWatchdog;
use controlhub_service::telemetry::collector::TelemetryCollector;
use shared_types::{
    CpuPowerConfig, DeviceInfo, DeviceKind, DriverBackend, GpuOcConfig, RpcErrorCode, RpcRequest,
    WatchdogStatus,
};
use tempfile::tempdir;

struct FailingGpuDriver;

impl GpuDriver for FailingGpuDriver {
    fn info(&self) -> DeviceInfo {
        DeviceInfo {
            id: "gpu:10de:28a1:0".to_string(),
            kind: DeviceKind::Gpu,
            vendor_id: "10de".to_string(),
            product_id: "28a1".to_string(),
            serial_number: None,
            display_name: "Test RTX 4050".to_string(),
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
        GpuTelemetry {
            temp_c: Some(46.5),
            hotspot_c: Some(54.0),
            core_clock_mhz: Some(1920),
            mem_clock_mhz: Some(8000),
            power_w: Some(42.5),
            utilization_pct: Some(35),
            fan_rpm: Vec::new(),
        }
    }

    fn apply_oc(&self, _cfg: &GpuOcConfig) -> Result<(), String> {
        Err("NVML_ERROR_NO_PERMISSION".to_string())
    }

    fn reset_to_stock(&self) -> Result<(), String> {
        Ok(())
    }
}

fn build_state(
    dir: &std::path::Path,
    gpu: Option<Arc<dyn GpuDriver>>,
    cpu: Option<Arc<dyn CpuDriver>>,
) -> ServiceState {
    let repo = SqliteRepository::open(&dir.join("integration.db")).expect("open sqlite");
    let telemetry = Arc::new(TelemetryCollector::new(gpu.clone(), cpu.clone()));
    ServiceState {
        repo,
        pipe_name: r"\\.\pipe\controlhub-integration-test".to_string(),
        data_dir: dir.to_path_buf(),
        version: "0.1.0".to_string(),
        gpu,
        cpu,
        telemetry,
        running_as_service: false,
        shutdown_tx: None,
    }
}

#[test]
fn profile_export_import_and_cpu_power_persist_across_reopen() {
    let dir = tempdir().expect("tempdir");
    let state = build_state(dir.path(), None, None);

    let created = dispatch_request(
        RpcRequest::new(
            "1",
            "profile.create",
            serde_json::json!({ "name": "Competitive FPS", "description": "Alta taxa" }),
        ),
        &state,
    );
    assert!(created.error.is_none());
    let profile_id = created.result.unwrap()["id"].as_str().unwrap().to_string();

    state
        .repo
        .save_cpu_power_preset(&CpuPowerConfig {
            profile_id: profile_id.clone(),
            power_plan: "high_performance".to_string(),
            max_processor_pct: 95,
            turbo_boost_enabled: false,
        })
        .expect("save cpu power");

    state
        .repo
        .save_peripheral_config(
            &profile_id,
            "windows-mouse",
            "mouse_dpi",
            &serde_json::json!({
                "profile_id": profile_id,
                "device_id": "windows-mouse",
                "pointer_speed": 14,
                "disable_acceleration": true,
                "scroll_lines": 5,
                "swap_buttons": false,
                "dpi_stages": [800],
                "active_stage_index": 0,
                "polling_rate_hz": 1000,
                "debounce_ms": 2
            })
            .to_string(),
        )
        .expect("save peripheral config");

    let exported = dispatch_request(
        RpcRequest::new(
            "2",
            "profile.export",
            serde_json::json!({ "profile_id": profile_id }),
        ),
        &state,
    );
    let bundle = exported.result.expect("export bundle");
    assert_eq!(bundle["schema"], "controlhub.profile.v1");
    assert_eq!(bundle["cpu_power"]["max_processor_pct"], 95);

    let imported = dispatch_request(
        RpcRequest::new("3", "profile.import", serde_json::json!({ "bundle": bundle })),
        &state,
    );
    assert!(imported.error.is_none());
    let imported_id = imported.result.unwrap()["id"].as_str().unwrap().to_string();
    assert_ne!(imported_id, profile_id);

    drop(state);
    let reopened = SqliteRepository::open(&dir.path().join("integration.db")).expect("reopen");
    let loaded = reopened.load_profile_bundle(&imported_id).expect("load bundle");
    assert_eq!(loaded.mouse.expect("mouse").pointer_speed, 14);
    let cp = loaded.cpu_power.expect("cpu power");
    assert_eq!(cp.power_plan, "high_performance");
    assert_eq!(cp.max_processor_pct, 95);
    assert!(!cp.turbo_boost_enabled);
}

#[test]
fn watchdog_recovers_dirty_boot_and_rejects_unsafe_gpu_oc() {
    let dir = tempdir().expect("tempdir");
    let state = build_state(dir.path(), Some(Arc::new(FailingGpuDriver)), None);

    // Clamps devem barrar curva nao-monotonica / perigosa (RN-01)
    let bad_clamp = dispatch_request(
        RpcRequest::new(
            "c1",
            "overclock.apply_gpu",
            serde_json::json!({
                "profile_id": STOCK_PROFILE_ID,
                "device_id": "gpu:10de:28a1:0",
                "core_clock_offset_mhz": 900,
                "mem_clock_offset_mhz": 0,
                "power_limit_percent": 100,
                "temp_limit_celsius": 83,
                "voltage_offset_mv": 0,
                "zero_rpm_enabled": false,
                "fan_curve": null,
                "require_confirmation": true
            }),
        ),
        &state,
    );
    assert_eq!(
        bad_clamp.error.unwrap().code,
        RpcErrorCode::SafetyLimitExceeded as i32
    );

    // Simula crash enquanto Watchdog aguardava confirmacao (TEST-15)
    state
        .repo
        .set_watchdog_state(WatchdogStatus::PendingVerification, Some("other"), STOCK_PROFILE_ID)
        .expect("set pending");
    let recovered = OcBootWatchdog::recover_on_boot(&state.repo).expect("recover");
    assert_eq!(recovered.as_deref(), Some(STOCK_PROFILE_ID));
    assert_eq!(state.repo.get_watchdog_status().unwrap(), WatchdogStatus::Tripped);
}

#[test]
fn telemetry_stream_and_environment_rpc_remain_consistent_without_pawnio() {
    let dir = tempdir().expect("tempdir");
    let cpu_info = DeviceInfo {
        id: "cpu:8086:0000:0".to_string(),
        kind: DeviceKind::Cpu,
        vendor_id: "8086".to_string(),
        product_id: "0000".to_string(),
        serial_number: None,
        display_name: "Intel Core Test".to_string(),
        driver_backend: DriverBackend::IntelMsr,
        connected: true,
        battery_percent: None,
        capabilities: serde_json::json!({ "pawnio_available": false }),
    };
    let gpu: Arc<dyn GpuDriver> = Arc::new(FailingGpuDriver);
    let cpu: Arc<dyn CpuDriver> = Arc::new(IntelMsrDriver::new(cpu_info, false));
    let state = build_state(dir.path(), Some(gpu), Some(cpu));

    let env_resp = dispatch_request(
        RpcRequest::new("env1", "system.environment", serde_json::json!({})),
        &state,
    );
    assert!(env_resp.error.is_none());
    let env_val = env_resp.result.unwrap();
    assert!(env_val["eq_config_path"].as_str().unwrap().contains("controlhub_eq.txt"));

    for _ in 0..3 {
        let snap = state.telemetry.collect_snapshot();
        assert_eq!(snap.gpu_power_w, Some(42.5));
        assert!(snap.cpu_avg_clock_mhz.is_some());
        std::thread::sleep(Duration::from_millis(20));
    }
}
