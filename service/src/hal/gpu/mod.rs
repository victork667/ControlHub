pub mod nvapi_driver;

use shared_types::{DeviceInfo, DeviceKind, DriverBackend, GpuOcConfig};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_DESC1};

use crate::hal::gpu::nvapi_driver::NvapiDriver;
use crate::safety::clamps::GpuCapabilities;

/// Leituras em tempo real de uma GPU.
#[derive(Debug, Clone, Default)]
pub struct GpuTelemetry {
    pub temp_c: Option<f32>,
    pub hotspot_c: Option<f32>,
    pub core_clock_mhz: Option<u32>,
    pub mem_clock_mhz: Option<u32>,
    pub power_w: Option<f32>,
    pub utilization_pct: Option<u8>,
    pub fan_rpm: Vec<u32>,
}

/// Abstração unificada para drivers de GPU (NVIDIA NVAPI, AMD ADLX, DXGI fallback).
pub trait GpuDriver: Send + Sync {
    fn info(&self) -> DeviceInfo;
    fn capabilities(&self) -> GpuCapabilities;
    fn read_telemetry(&self) -> GpuTelemetry;
    fn apply_oc(&self, cfg: &GpuOcConfig) -> Result<(), String>;
    fn reset_to_stock(&self) -> Result<(), String>;
}

/// Driver somente-leitura baseado em DXGI quando DLL proprietária (NVAPI/ADLX) não está carregada.
pub struct DxgiFallbackGpu {
    info: DeviceInfo,
    caps: GpuCapabilities,
}

impl GpuDriver for DxgiFallbackGpu {
    fn info(&self) -> DeviceInfo {
        self.info.clone()
    }

    fn capabilities(&self) -> GpuCapabilities {
        self.caps
    }

    fn read_telemetry(&self) -> GpuTelemetry {
        GpuTelemetry::default()
    }

    fn apply_oc(&self, _cfg: &GpuOcConfig) -> Result<(), String> {
        Err("overclocking indisponível sem driver NVAPI/ADLX compatível".to_string())
    }

    fn reset_to_stock(&self) -> Result<(), String> {
        Ok(())
    }
}

/// Detecta a GPU dedicada principal via NVAPI (se NVIDIA) ou DXGI.
pub fn detect_primary_gpu() -> Option<Box<dyn GpuDriver>> {
    let dxgi_info = enumerate_dxgi_primary()?;

    if dxgi_info.vendor_id.eq_ignore_ascii_case("10de") {
        if let Some(nv) = NvapiDriver::try_init(dxgi_info.clone()) {
            return Some(Box::new(nv));
        }
    }

    Some(Box::new(DxgiFallbackGpu {
        info: dxgi_info,
        caps: GpuCapabilities::default(),
    }))
}

fn enumerate_dxgi_primary() -> Option<DeviceInfo> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut idx = 0u32;
        let mut best: Option<(u64, DeviceInfo)> = None;

        while let Ok(adapter) = factory.EnumAdapters1(idx) {
            idx += 1;
            let Ok(desc): Result<DXGI_ADAPTER_DESC1, _> = adapter.GetDesc1() else {
                continue;
            };
            // Ignora adaptador de software (Microsoft Basic Render Driver: 0x1414)
            if desc.VendorId == 0x1414 {
                continue;
            }
            let raw_name = String::from_utf16_lossy(&desc.Description);
            let name = raw_name.trim_end_matches('\0').trim().to_string();
            let vid = format!("{:04x}", desc.VendorId);
            let pid = format!("{:04x}", desc.DeviceId);
            let backend = match desc.VendorId {
                0x10DE => DriverBackend::Nvapi,
                0x1002 => DriverBackend::Adlx,
                0x8086 => DriverBackend::Igcl,
                _ => DriverBackend::Nvapi,
            };

            let caps = GpuCapabilities::default();
            let info = DeviceInfo {
                id: format!("gpu:{vid}:{pid}:0"),
                kind: DeviceKind::Gpu,
                vendor_id: vid,
                product_id: pid,
                serial_number: None,
                display_name: name,
                driver_backend: backend,
                connected: true,
                battery_percent: None,
                capabilities: serde_json::json!({
                    "core_offset_min_mhz": caps.core_offset_min_mhz,
                    "core_offset_max_mhz": caps.core_offset_max_mhz,
                    "mem_offset_min_mhz": caps.mem_offset_min_mhz,
                    "mem_offset_max_mhz": caps.mem_offset_max_mhz,
                    "power_limit_min_pct": caps.power_limit_min_pct,
                    "power_limit_max_pct": caps.power_limit_max_pct,
                    "temp_limit_min_c": caps.temp_limit_min_c,
                    "temp_limit_max_c": caps.temp_limit_max_c,
                }),
            };

            let vram = desc.DedicatedVideoMemory as u64;
            if best.as_ref().is_none_or(|(best_vram, _)| vram > *best_vram) {
                best = Some((vram, info));
            }
        }

        best.map(|(_, info)| info)
    }
}
