use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use shared_types::{CpuOcConfig, DeviceInfo};
use tracing::{info, warn};

use crate::hal::cpu::pawnio::PawnIoSession;
use crate::hal::cpu::{CpuDriver, CpuTelemetry, CpuVendor};

const MSR_PKG_POWER_LIMIT: u64 = 0x610;

/// Driver Intel MSR / Power Limits PL1-PL2 (usa `PawnIOLib.dll` + `IntelMSR.bin`).
pub struct IntelMsrDriver {
    info: DeviceInfo,
    pawnio_ok: bool,
    probe_live: bool,
    session: Mutex<Option<PawnIoSession>>,
    open_blocked: AtomicBool,
    baseline_pkg_limit: Mutex<Option<u64>>,
    applied: Mutex<Option<CpuOcConfig>>,
}

impl IntelMsrDriver {
    pub fn new(info: DeviceInfo, pawnio_ok: bool) -> Self {
        Self {
            info,
            pawnio_ok,
            probe_live: false,
            session: Mutex::new(None),
            open_blocked: AtomicBool::new(false),
            baseline_pkg_limit: Mutex::new(None),
            applied: Mutex::new(None),
        }
    }

    pub fn new_live(info: DeviceInfo, pawnio_ok: bool) -> Self {
        let mut drv = Self::new(info, pawnio_ok);
        drv.probe_live = true;
        drv
    }

    fn ensure_session(&self) -> Result<(), String> {
        let mut guard = self
            .session
            .lock()
            .map_err(|_| "falha de lock em IntelMsrDriver".to_string())?;
        if guard.is_some() {
            return Ok(());
        }
        match PawnIoSession::open_with_module("IntelMSR.bin") {
            Ok(sess) => {
                self.open_blocked.store(false, Ordering::Relaxed);
                *guard = Some(sess);
                Ok(())
            }
            Err(e) => {
                self.open_blocked.store(true, Ordering::Relaxed);
                Err(e)
            }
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
        self.pawnio_ok || (self.probe_live && crate::hal::cpu::probe_pawnio_driver())
    }

    fn read_telemetry(&self) -> CpuTelemetry {
        let temp_c = if !self.open_blocked.load(Ordering::Relaxed)
            && self.is_pawnio_available()
            && self.ensure_session().is_ok()
        {
            self.session
                .lock()
                .ok()
                .and_then(|g| g.as_ref().and_then(|s| s.read_intel_package_temp_c().ok()))
        } else {
            None
        };
        CpuTelemetry {
            temp_c,
            power_w: None,
            avg_clock_mhz: crate::hal::cpu::read_windows_cpu_clock_mhz(),
        }
    }

    fn apply_oc(&self, cfg: &CpuOcConfig) -> Result<(), String> {
        if !self.is_pawnio_available() {
            return Err(
                "driver \\\\.\\PawnIO não instalado; use 'Configurar Ambiente' ou instale namazso.PawnIO"
                    .to_string(),
            );
        }
        self.ensure_session()?;
        let guard = self
            .session
            .lock()
            .map_err(|_| "falha de lock em IntelMsrDriver".to_string())?;
        let sess = guard
            .as_ref()
            .ok_or_else(|| "sessão PawnIO indisponível".to_string())?;

        if let Ok(mut base) = self.baseline_pkg_limit.lock() {
            if base.is_none() {
                if let Ok(raw) = sess.read_msr(MSR_PKG_POWER_LIMIT) {
                    *base = Some(raw);
                }
            }
        }

        sess.apply_intel_pl1_pl2(cfg.pl1_watts, cfg.pl2_watts)?;
        if cfg.core_voltage_offset_mv != 0 {
            warn!(
                vcore_mv = cfg.core_voltage_offset_mv,
                "Intel MSR 0x150 OC Mailbox não alterado automaticamente por segurança contra lock Undervolt Protection"
            );
        }
        info!(
            pl1 = ?cfg.pl1_watts,
            pl2 = ?cfg.pl2_watts,
            "Limites reais Intel PL1/PL2 escritos em MSR 0x610 via PawnIO"
        );
        if let Ok(mut app) = self.applied.lock() {
            *app = Some(cfg.clone());
        }
        Ok(())
    }

    fn reset_to_stock(&self) -> Result<(), String> {
        if let (Ok(base), Ok(guard)) = (self.baseline_pkg_limit.lock(), self.session.lock()) {
            if let (Some(orig), Some(sess)) = (*base, guard.as_ref()) {
                let _ = sess.write_msr(MSR_PKG_POWER_LIMIT, orig);
            }
        }
        if let Ok(mut guard) = self.applied.lock() {
            *guard = None;
        }
        warn!("CPU Intel restaurada para limites Stock");
        Ok(())
    }
}
