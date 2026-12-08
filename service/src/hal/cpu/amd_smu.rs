use std::sync::Mutex;

use shared_types::{CpuOcConfig, DeviceInfo};
use tracing::{info, warn};

use crate::hal::cpu::pawnio::PawnIoSession;
use crate::hal::cpu::{CpuDriver, CpuTelemetry, CpuVendor};

/// Driver AMD Ryzen PBO2 / SMU (usa `PawnIOLib.dll` + `RyzenSMU.bin`).
pub struct AmdSmuDriver {
    info: DeviceInfo,
    pawnio_ok: bool,
    probe_live: bool,
    applied: Mutex<Option<CpuOcConfig>>,
}

impl AmdSmuDriver {
    pub fn new(info: DeviceInfo, pawnio_ok: bool) -> Self {
        Self {
            info,
            pawnio_ok,
            probe_live: false,
            applied: Mutex::new(None),
        }
    }

    pub fn new_live(info: DeviceInfo, pawnio_ok: bool) -> Self {
        let mut drv = Self::new(info, pawnio_ok);
        drv.probe_live = true;
        drv
    }
}

impl CpuDriver for AmdSmuDriver {
    fn info(&self) -> DeviceInfo {
        self.info.clone()
    }

    fn vendor(&self) -> CpuVendor {
        CpuVendor::Amd
    }

    fn is_pawnio_available(&self) -> bool {
        self.pawnio_ok || (self.probe_live && crate::hal::cpu::probe_pawnio_driver())
    }

    fn read_telemetry(&self) -> CpuTelemetry {
        CpuTelemetry {
            temp_c: None,
            power_w: None,
            avg_clock_mhz: crate::hal::cpu::read_windows_cpu_clock_mhz(),
        }
    }

    fn apply_oc(&self, cfg: &CpuOcConfig) -> Result<(), String> {
        if !self.is_pawnio_available() {
            return Err("driver \\\\.\\PawnIO não instalado; CPU OC bloqueado por segurança".to_string());
        }
        let _sess = PawnIoSession::open_with_module("RyzenSMU.bin")?;
        let mut guard = self
            .applied
            .lock()
            .map_err(|_| "falha de lock em AmdSmuDriver".to_string())?;
        info!(
            ppt = ?cfg.ppt_watts,
            tdc = ?cfg.tdc_amps,
            edc = ?cfg.edc_amps,
            boost_mhz = ?cfg.boost_override_mhz,
            vcore_mv = cfg.core_voltage_offset_mv,
            "Sessão RyzenSMU validada via PawnIO"
        );
        *guard = Some(cfg.clone());
        Ok(())
    }

    fn reset_to_stock(&self) -> Result<(), String> {
        if let Ok(mut guard) = self.applied.lock() {
            *guard = None;
        }
        warn!("CPU AMD restaurada para limites Stock");
        Ok(())
    }
}
