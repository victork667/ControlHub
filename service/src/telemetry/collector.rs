use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use shared_types::TelemetrySnapshot;

use crate::hal::cpu::{CpuDriver, CpuUsageMeter};
use crate::hal::gpu::GpuDriver;

/// Coletor de métricas em tempo real de GPU e CPU.
pub struct TelemetryCollector {
    gpu: Option<Arc<dyn GpuDriver>>,
    cpu: Option<Arc<dyn CpuDriver>>,
    cpu_meter: CpuUsageMeter,
}

impl TelemetryCollector {
    pub fn new(gpu: Option<Arc<dyn GpuDriver>>, cpu: Option<Arc<dyn CpuDriver>>) -> Self {
        Self {
            gpu,
            cpu,
            cpu_meter: CpuUsageMeter::default(),
        }
    }

    /// Coleta um snapshot instantâneo de sensores sem bloquear operações de escrita.
    pub fn collect_snapshot(&self) -> TelemetrySnapshot {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);

        let gpu_t = self.gpu.as_ref().map(|g| g.read_telemetry()).unwrap_or_default();
        let cpu_t = self.cpu.as_ref().map(|c| c.read_telemetry()).unwrap_or_default();

        TelemetrySnapshot {
            timestamp_ms,
            cpu_temp_c: cpu_t.temp_c,
            cpu_power_w: cpu_t.power_w,
            cpu_avg_clock_mhz: cpu_t.avg_clock_mhz,
            cpu_usage_pct: self.cpu_meter.sample_pct(),
            gpu_temp_c: gpu_t.temp_c,
            gpu_hotspot_c: gpu_t.hotspot_c,
            gpu_core_clock_mhz: gpu_t.core_clock_mhz,
            gpu_mem_clock_mhz: gpu_t.mem_clock_mhz,
            gpu_power_w: gpu_t.power_w,
            gpu_utilization_pct: gpu_t.utilization_pct,
            gpu_fan_rpm: gpu_t.fan_rpm,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hal::gpu::GpuTelemetry;
    use crate::safety::clamps::GpuCapabilities;
    use shared_types::{DeviceInfo, DeviceKind, DriverBackend, GpuOcConfig};

    struct MockGpu;
    impl GpuDriver for MockGpu {
        fn info(&self) -> DeviceInfo {
            DeviceInfo {
                id: "gpu:10de:2684:0".to_string(),
                kind: DeviceKind::Gpu,
                vendor_id: "10de".to_string(),
                product_id: "2684".to_string(),
                serial_number: None,
                display_name: "Mock RTX 4090".to_string(),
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
                temp_c: Some(58.0),
                hotspot_c: Some(67.5),
                core_clock_mhz: Some(2520),
                mem_clock_mhz: Some(10500),
                power_w: Some(210.0),
                utilization_pct: Some(74),
                fan_rpm: vec![1450],
            }
        }
        fn apply_oc(&self, _cfg: &GpuOcConfig) -> Result<(), String> {
            Ok(())
        }
        fn reset_to_stock(&self) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn collects_gpu_telemetry_snapshot() {
        let collector = TelemetryCollector::new(Some(Arc::new(MockGpu)), None);
        let snap = collector.collect_snapshot();
        assert!(snap.timestamp_ms > 0);
        assert_eq!(snap.gpu_temp_c, Some(58.0));
        assert_eq!(snap.gpu_fan_rpm, vec![1450]);
    }
}
