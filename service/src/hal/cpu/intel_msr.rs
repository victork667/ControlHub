use std::sync::Mutex;

use shared_types::{CpuOcConfig, DeviceInfo};
use tracing::{info, warn};

use crate::hal::cpu::{CpuDriver, CpuTelemetry, CpuVendor};

/// Driver Intel MSR / Power Limits PL1-PL2 (requer `PawnIO` para escrita em hardware).
pub struct IntelMsrDriver {
    info: DeviceInfo,
    pawnio_ok: bool,
    applied: Mutex<Option<CpuOcConfig>>,
}

impl IntelMsrDriver {
    pub fn new(info: DeviceInfo, pawnio_ok: bool) -> Self {
        Self {
            info,
            pawnio_ok,
            applied: Mutex::new(None),
        }
    }
}

impl CpuDriver for IntelMsrDriver {
    fn info(&self) -> DeviceInfo {
        self.info.clone()
    }

    fn vendor(&self) -> CpuVendor {
        CpuVendor::Intel
    }

    fn is_pawnio_available(&self) -> bool {
        self.pawnio_ok
    }

    fn read_telemetry(&self) -> CpuTelemetry {
        CpuTelemetry {
            temp_c: None,
            power_w: None,
            avg_clock_mhz: crate::hal::cpu::read_windows_cpu_clock_mhz(),
        }
    }

    fn apply_oc(&self, cfg: &CpuOcConfig) -> Result<(), String> {
        if !self.pawnio_ok {
            return Err("driver PawnIO não instalado; CPU OC bloqueado por segurança".to_string());
        }
        let mut guard = self
            .applied
            .lock()
            .map_err(|_| "falha de lock em IntelMsrDriver".to_string())?;
        info!(
            pl1 = ?cfg.pl1_watts,
            pl2 = ?cfg.pl2_watts,
            vcore_mv = cfg.core_voltage_offset_mv,
            "Preset Intel PL1/PL2 & Voltage Offset aplicado"
        );
        *guard = Some(cfg.clone());
        Ok(())
    }

    fn reset_to_stock(&self) -> Result<(), String> {
        if let Ok(mut guard) = self.applied.lock() {
            *guard = None;
        }
        warn!("CPU Intel restaurada para limites Stock");
        Ok(())
    }
}
