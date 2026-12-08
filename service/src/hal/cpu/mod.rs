pub mod amd_smu;
pub mod intel_msr;
pub mod pawnio;
pub mod power_plan;

use std::sync::Mutex;

use shared_types::{CpuOcConfig, DeviceInfo, DeviceKind, DriverBackend};
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::Power::{CallNtPowerInformation, ProcessorInformation};
use windows::Win32::System::Threading::GetSystemTimes;

/// Medidor incremental de uso percentual de CPU via `GetSystemTimes`.
#[derive(Default)]
pub struct CpuUsageMeter {
    prev: Mutex<Option<(u64, u64, u64)>>,
}

impl CpuUsageMeter {
    pub fn sample_pct(&self) -> Option<u8> {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe {
            GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()?;
        }
        let i = ((idle.dwHighDateTime as u64) << 32) | (idle.dwLowDateTime as u64);
        let k = ((kernel.dwHighDateTime as u64) << 32) | (kernel.dwLowDateTime as u64);
        let u = ((user.dwHighDateTime as u64) << 32) | (user.dwLowDateTime as u64);

        let mut guard = self.prev.lock().ok()?;
        let prev = *guard;
        *guard = Some((i, k, u));

        let (pi, pk, pu) = prev?;
        let d_idle = i.saturating_sub(pi);
        let d_total = k.saturating_sub(pk) + u.saturating_sub(pu);
        if d_total == 0 {
            return None;
        }
        let busy = d_total.saturating_sub(d_idle);
        Some(((busy * 100) / d_total).min(100) as u8)
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ProcessorPowerInformation {
    number: u32,
    max_mhz: u32,
    current_mhz: u32,
    mhz_limit: u32,
    max_idle_state: u32,
    current_idle_state: u32,
}

/// Lê a frequência média atual (MHz) dos núcleos lógicos via Windows Power API.
pub fn read_windows_cpu_clock_mhz() -> Option<u32> {
    let count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let mut buf = vec![ProcessorPowerInformation::default(); count];
    let byte_len = (buf.len() * std::mem::size_of::<ProcessorPowerInformation>()) as u32;
    let status = unsafe {
        CallNtPowerInformation(
            ProcessorInformation,
            None,
            0,
            Some(buf.as_mut_ptr().cast()),
            byte_len,
        )
    };
    if status.0 != 0 || buf.is_empty() {
        return None;
    }
    let sum: u64 = buf.iter().map(|p| p.current_mhz as u64).sum();
    Some((sum / buf.len() as u64) as u32)
}

use crate::hal::cpu::amd_smu::AmdSmuDriver;
use crate::hal::cpu::intel_msr::IntelMsrDriver;

/// Fabricante detectado via CPUID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuVendor {
    Amd,
    Intel,
    Unknown,
}

/// Leituras em tempo real de CPU.
#[derive(Debug, Clone, Default)]
pub struct CpuTelemetry {
    pub temp_c: Option<f32>,
    pub power_w: Option<f32>,
    pub avg_clock_mhz: Option<u32>,
}

/// Abstração unificada para drivers de tuning/overclocking de CPU.
pub trait CpuDriver: Send + Sync {
    fn info(&self) -> DeviceInfo;
    #[allow(dead_code)]
    fn vendor(&self) -> CpuVendor;
    fn is_pawnio_available(&self) -> bool;
    fn read_telemetry(&self) -> CpuTelemetry;
    fn apply_oc(&self, cfg: &CpuOcConfig) -> Result<(), String>;
    fn reset_to_stock(&self) -> Result<(), String>;
}

/// Verifica se o driver assinado `\\.\PawnIO` está instalado e carregado no kernel.
pub fn probe_pawnio_driver() -> bool {
    unsafe {
        let handle = CreateFileW(
            w!(r"\\.\PawnIO"),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            None,
        );
        match handle {
            Ok(h) => {
                let _ = CloseHandle(h);
                true
            }
            // ERROR_ACCESS_DENIED (5) confirma que o driver kernel PawnIO existe e está rodando,
            // exigindo apenas serviço elevado para abrir handle.
            Err(err) => err.code() == windows::core::HRESULT::from_win32(5),
        }
    }
}

/// Detecta fabricante e modelo da CPU via instrução CPUID x86_64.
pub fn detect_cpuid_info() -> (CpuVendor, String) {
    #[cfg(target_arch = "x86_64")]
    {
        let res0 = std::arch::x86_64::__cpuid(0);
        let mut vendor_bytes = [0u8; 12];
        vendor_bytes[0..4].copy_from_slice(&res0.ebx.to_le_bytes());
        vendor_bytes[4..8].copy_from_slice(&res0.edx.to_le_bytes());
        vendor_bytes[8..12].copy_from_slice(&res0.ecx.to_le_bytes());
        let vendor_str = String::from_utf8_lossy(&vendor_bytes);

        let vendor = match vendor_str.as_ref() {
            "AuthenticAMD" => CpuVendor::Amd,
            "GenuineIntel" => CpuVendor::Intel,
            _ => CpuVendor::Unknown,
        };

        let mut brand = Vec::with_capacity(48);
        for leaf in 0x8000_0002u32..=0x8000_0004u32 {
            let r = std::arch::x86_64::__cpuid(leaf);
            brand.extend_from_slice(&r.eax.to_le_bytes());
            brand.extend_from_slice(&r.ebx.to_le_bytes());
            brand.extend_from_slice(&r.ecx.to_le_bytes());
            brand.extend_from_slice(&r.edx.to_le_bytes());
        }
        let brand_str = String::from_utf8_lossy(&brand)
            .trim_end_matches('\0')
            .trim()
            .to_string();

        (
            vendor,
            if brand_str.is_empty() {
                "Processador x86_64".to_string()
            } else {
                brand_str
            },
        )
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        (CpuVendor::Unknown, "Processador".to_string())
    }
}

/// Cria o driver de CPU adequado (`AmdSmuDriver` ou `IntelMsrDriver`).
pub fn detect_primary_cpu() -> Box<dyn CpuDriver> {
    let (vendor, brand) = detect_cpuid_info();
    let pawnio_ok = probe_pawnio_driver();
    let logical_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(8);

    let (vid, backend) = match vendor {
        CpuVendor::Amd => ("1022", DriverBackend::AmdSmu),
        CpuVendor::Intel => ("8086", DriverBackend::IntelMsr),
        CpuVendor::Unknown => ("0000", DriverBackend::IntelMsr),
    };

    let info = DeviceInfo {
        id: format!("cpu:{vid}:0000:0"),
        kind: DeviceKind::Cpu,
        vendor_id: vid.to_string(),
        product_id: "0000".to_string(),
        serial_number: None,
        display_name: brand,
        driver_backend: backend,
        connected: true,
        battery_percent: None,
        capabilities: serde_json::json!({
            "vendor": match vendor { CpuVendor::Amd => "amd", CpuVendor::Intel => "intel", CpuVendor::Unknown => "unknown" },
            "logical_cores": logical_cores,
            "pawnio_available": pawnio_ok,
        }),
    };

    match vendor {
        CpuVendor::Amd => Box::new(AmdSmuDriver::new_live(info, pawnio_ok)),
        _ => Box::new(IntelMsrDriver::new_live(info, pawnio_ok)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cpuid_and_builds_cpu_device_info() {
        let drv = detect_primary_cpu();
        let info = drv.info();
        assert_eq!(info.kind, DeviceKind::Cpu);
        assert!(!info.display_name.is_empty());
    }
}
