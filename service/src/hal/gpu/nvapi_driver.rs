use std::ffi::c_void;
use std::sync::Mutex;

use libloading::{Library, Symbol};
use shared_types::{DeviceInfo, GpuOcConfig};
use tracing::{info, warn};

use crate::hal::gpu::{GpuDriver, GpuTelemetry};
use crate::safety::clamps::GpuCapabilities;

type NvapiQueryInterfaceFn = unsafe extern "C" fn(id: u32) -> *const c_void;
type NvapiInitializeFn = unsafe extern "C" fn() -> i32;
type NvapiEnumPhysicalGpusFn = unsafe extern "C" fn(handles: *mut *mut c_void, count: *mut u32) -> i32;
type NvapiGetThermalSettingsFn =
    unsafe extern "C" fn(handle: *mut c_void, sensor_idx: u32, info: *mut NvThermalSettings) -> i32;
type NvapiGetTachReadingFn = unsafe extern "C" fn(handle: *mut c_void, rpm: *mut u32) -> i32;
type NvapiGetDynamicPstatesFn =
    unsafe extern "C" fn(handle: *mut c_void, info: *mut NvDynamicPstatesInfoEx) -> i32;
type NvapiGetAllClockFreqsFn =
    unsafe extern "C" fn(handle: *mut c_void, clocks: *mut NvClockFrequencies) -> i32;

// Funções públicas da `nvml.dll` para leitura de energia e overclocking real (Core/Mem/Power)
type NvmlInitFn = unsafe extern "C" fn() -> i32;
type NvmlGetHandleByIndexFn = unsafe extern "C" fn(index: u32, device: *mut *mut c_void) -> i32;
type NvmlGetPowerUsageFn = unsafe extern "C" fn(device: *mut c_void, mw: *mut u32) -> i32;
type NvmlGetPowerLimitsFn =
    unsafe extern "C" fn(device: *mut c_void, min_mw: *mut u32, max_mw: *mut u32) -> i32;
type NvmlGetPowerDefaultFn = unsafe extern "C" fn(device: *mut c_void, default_mw: *mut u32) -> i32;
type NvmlSetPowerLimitFn = unsafe extern "C" fn(device: *mut c_void, limit_mw: u32) -> i32;
type NvmlSetClkOffsetFn = unsafe extern "C" fn(device: *mut c_void, offset_mhz: i32) -> i32;

const NVAPI_INITIALIZE_ID: u32 = 0x0150_E828;
const NVAPI_ENUM_PHYSICAL_GPUS_ID: u32 = 0xE5AC_921F;
const NVAPI_GPU_GET_THERMAL_SETTINGS_ID: u32 = 0xE364_0A56;
const NVAPI_GPU_GET_TACH_READING_ID: u32 = 0x5F60_8315;
const NVAPI_GPU_GET_DYNAMIC_PSTATES_INFO_EX_ID: u32 = 0x60DE_D2ED;
const NVAPI_GPU_GET_ALL_CLOCK_FREQUENCIES_ID: u32 = 0xDCB6_16C3;

const NVML_SUCCESS: i32 = 0;
const NVML_ERROR_NOT_SUPPORTED: i32 = 3;
const NVML_ERROR_NO_PERMISSION: i32 = 4;

#[repr(C)]
#[derive(Clone, Copy)]
struct NvSensor {
    controller: i32,
    default_min_temp: i32,
    default_max_temp: i32,
    current_temp: i32,
    target: i32,
}

#[repr(C)]
struct NvThermalSettings {
    version: u32,
    count: u32,
    sensors: [NvSensor; 3],
}

impl NvThermalSettings {
    fn new() -> Self {
        let size = std::mem::size_of::<Self>() as u32;
        Self {
            version: size | (2 << 16),
            count: 0,
            sensors: [NvSensor {
                controller: 0,
                default_min_temp: 0,
                default_max_temp: 0,
                current_temp: 0,
                target: 0,
            }; 3],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NvDynamicPstateUtil {
    present: u32,
    percentage: u32,
}

#[repr(C)]
struct NvDynamicPstatesInfoEx {
    version: u32,
    flags: u32,
    utilization: [NvDynamicPstateUtil; 8],
}

impl NvDynamicPstatesInfoEx {
    fn new() -> Self {
        let size = std::mem::size_of::<Self>() as u32;
        Self {
            version: size | (1 << 16),
            flags: 0,
            utilization: [NvDynamicPstateUtil {
                present: 0,
                percentage: 0,
            }; 8],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct NvClockDomain {
    present: u32,
    frequency_khz: u32,
}

#[repr(C)]
struct NvClockFrequencies {
    version: u32,
    clock_type: u32,
    domain: [NvClockDomain; 32],
}

impl NvClockFrequencies {
    fn new() -> Self {
        let size = std::mem::size_of::<Self>() as u32;
        Self {
            version: size | (2 << 16),
            clock_type: 0,
            domain: [NvClockDomain {
                present: 0,
                frequency_khz: 0,
            }; 32],
        }
    }
}

struct NvmlHandles {
    _lib: Library,
    device: usize,
    default_power_mw: u32,
    get_power_usage: Option<NvmlGetPowerUsageFn>,
    set_power_limit: Option<NvmlSetPowerLimitFn>,
    set_gpc_offset: Option<NvmlSetClkOffsetFn>,
    set_mem_offset: Option<NvmlSetClkOffsetFn>,
}

/// Driver NVIDIA via `nvapi64.dll` (sensores/clocks) + `nvml.dll` (energia e OC real).
pub struct NvapiDriver {
    info: DeviceInfo,
    caps: GpuCapabilities,
    _lib: Library,
    gpu_handle: usize,
    get_thermal: Option<NvapiGetThermalSettingsFn>,
    get_tach: Option<NvapiGetTachReadingFn>,
    get_pstates: Option<NvapiGetDynamicPstatesFn>,
    get_clocks: Option<NvapiGetAllClockFreqsFn>,
    nvml: Option<NvmlHandles>,
    applied_state: Mutex<Option<GpuOcConfig>>,
}

impl NvapiDriver {
    pub fn try_init(mut info: DeviceInfo) -> Option<Self> {
        unsafe {
            let lib = Library::new("nvapi64.dll").ok()?;
            let query_iface: Symbol<NvapiQueryInterfaceFn> = lib.get(b"nvapi_QueryInterface\0").ok()?;

            let init_ptr = query_iface(NVAPI_INITIALIZE_ID);
            if init_ptr.is_null() {
                return None;
            }
            let init_fn: NvapiInitializeFn = std::mem::transmute(init_ptr);
            if init_fn() != 0 {
                return None;
            }

            let enum_ptr = query_iface(NVAPI_ENUM_PHYSICAL_GPUS_ID);
            if enum_ptr.is_null() {
                return None;
            }
            let enum_fn: NvapiEnumPhysicalGpusFn = std::mem::transmute(enum_ptr);
            let mut handles = [std::ptr::null_mut::<c_void>(); 64];
            let mut count = 0u32;
            if enum_fn(handles.as_mut_ptr(), &mut count) != 0 || count == 0 {
                return None;
            }

            let thermal_ptr = query_iface(NVAPI_GPU_GET_THERMAL_SETTINGS_ID);
            let get_thermal = (!thermal_ptr.is_null())
                .then(|| std::mem::transmute::<*const c_void, NvapiGetThermalSettingsFn>(thermal_ptr));

            let tach_ptr = query_iface(NVAPI_GPU_GET_TACH_READING_ID);
            let get_tach = (!tach_ptr.is_null())
                .then(|| std::mem::transmute::<*const c_void, NvapiGetTachReadingFn>(tach_ptr));

            let pstates_ptr = query_iface(NVAPI_GPU_GET_DYNAMIC_PSTATES_INFO_EX_ID);
            let get_pstates = (!pstates_ptr.is_null())
                .then(|| std::mem::transmute::<*const c_void, NvapiGetDynamicPstatesFn>(pstates_ptr));

            let clocks_ptr = query_iface(NVAPI_GPU_GET_ALL_CLOCK_FREQUENCIES_ID);
            let get_clocks = (!clocks_ptr.is_null())
                .then(|| std::mem::transmute::<*const c_void, NvapiGetAllClockFreqsFn>(clocks_ptr));

            // Verifica suporte a leitura/controle de fan (notebooks costumam retornar erro no tach)
            let mut supports_fan_control = false;
            if let Some(tach_fn) = get_tach {
                let mut rpm = 0u32;
                supports_fan_control = tach_fn(handles[0], &mut rpm) == 0;
            }

            let (nvml, mut caps) = init_nvml();
            if let Some(ref n) = nvml {
                if n.default_power_mw > 0 {
                    caps.power_limit_min_pct = caps.power_limit_min_pct.max(20);
                }
            }

            info.capabilities = serde_json::json!({
                "core_offset_min_mhz": caps.core_offset_min_mhz,
                "core_offset_max_mhz": caps.core_offset_max_mhz,
                "mem_offset_min_mhz": caps.mem_offset_min_mhz,
                "mem_offset_max_mhz": caps.mem_offset_max_mhz,
                "power_limit_min_pct": caps.power_limit_min_pct,
                "power_limit_max_pct": caps.power_limit_max_pct,
                "temp_limit_min_c": caps.temp_limit_min_c,
                "temp_limit_max_c": caps.temp_limit_max_c,
                "supports_fan_control": supports_fan_control,
                "default_power_w": nvml.as_ref().map(|n| n.default_power_mw / 1000).unwrap_or(0),
            });

            info!(
                gpu = %info.display_name,
                nvml_ready = nvml.is_some(),
                supports_fan_control,
                "Driver NVIDIA (NVAPI + NVML) inicializado"
            );

            Some(Self {
                info,
                caps,
                _lib: lib,
                gpu_handle: handles[0] as usize,
                get_thermal,
                get_tach,
                get_pstates,
                get_clocks,
                nvml,
                applied_state: Mutex::new(None),
            })
        }
    }
}

unsafe fn init_nvml() -> (Option<NvmlHandles>, GpuCapabilities) {
    let mut caps = GpuCapabilities::default();
    let Ok(lib) = Library::new("nvml.dll") else {
        return (None, caps);
    };

    let Ok(init_sym) = lib.get::<NvmlInitFn>(b"nvmlInit_v2\0") else {
        return (None, caps);
    };
    if init_sym() != NVML_SUCCESS {
        return (None, caps);
    }

    let Ok(get_handle) = lib.get::<NvmlGetHandleByIndexFn>(b"nvmlDeviceGetHandleByIndex_v2\0") else {
        return (None, caps);
    };
    let mut dev = std::ptr::null_mut::<c_void>();
    if get_handle(0, &mut dev) != NVML_SUCCESS || dev.is_null() {
        return (None, caps);
    }

    let mut default_mw = 60_000u32;
    if let Ok(def_fn) = lib.get::<NvmlGetPowerDefaultFn>(b"nvmlDeviceGetPowerManagementDefaultLimit\0") {
        let _ = def_fn(dev, &mut default_mw);
    }
    if let Ok(lim_fn) = lib.get::<NvmlGetPowerLimitsFn>(b"nvmlDeviceGetPowerManagementLimitConstraints\0") {
        let (mut min_mw, mut max_mw) = (0u32, 0u32);
        if lim_fn(dev, &mut min_mw, &mut max_mw) == NVML_SUCCESS && default_mw > 0 {
            caps.power_limit_min_pct = ((min_mw * 100) / default_mw).clamp(10, 100) as u8;
            caps.power_limit_max_pct = ((max_mw * 100) / default_mw).clamp(100, 135) as u8;
        }
    }

    let get_power_usage = lib.get::<NvmlGetPowerUsageFn>(b"nvmlDeviceGetPowerUsage\0").ok().map(|s| *s);
    let set_power_limit = lib.get::<NvmlSetPowerLimitFn>(b"nvmlDeviceSetPowerManagementLimit\0").ok().map(|s| *s);
    let set_gpc_offset = lib.get::<NvmlSetClkOffsetFn>(b"nvmlDeviceSetGpcClkVfOffset\0").ok().map(|s| *s);
    let set_mem_offset = lib.get::<NvmlSetClkOffsetFn>(b"nvmlDeviceSetMemClkVfOffset\0").ok().map(|s| *s);

    (
        Some(NvmlHandles {
            _lib: lib,
            device: dev as usize,
            default_power_mw: default_mw,
            get_power_usage,
            set_power_limit,
            set_gpc_offset,
            set_mem_offset,
        }),
        caps,
    )
}

fn map_nvml_error(op: &str, code: i32) -> String {
    match code {
        NVML_ERROR_NO_PERMISSION => format!(
            "{op}: Permissão de Administrador necessária (execute o ControlHubService como Administrador)"
        ),
        NVML_ERROR_NOT_SUPPORTED => {
            format!("{op}: Recurso bloqueado pela VBIOS/driver desta GPU")
        }
        other => format!("{op}: erro NVML código {other}"),
    }
}

impl GpuDriver for NvapiDriver {
    fn info(&self) -> DeviceInfo {
        self.info.clone()
    }

    fn capabilities(&self) -> GpuCapabilities {
        self.caps
    }

    fn read_telemetry(&self) -> GpuTelemetry {
        let mut telemetry = GpuTelemetry::default();
        let handle = self.gpu_handle as *mut c_void;

        if let Some(thermal_fn) = self.get_thermal {
            let mut settings = NvThermalSettings::new();
            let status = unsafe { thermal_fn(handle, 15, &mut settings) };
            if status == 0 && settings.count > 0 {
                telemetry.temp_c = Some(settings.sensors[0].current_temp as f32);
            }
        }

        if let Some(tach_fn) = self.get_tach {
            let mut rpm = 0u32;
            let status = unsafe { tach_fn(handle, &mut rpm) };
            if status == 0 {
                telemetry.fan_rpm.push(rpm);
            }
        }

        if let Some(pstates_fn) = self.get_pstates {
            let mut info = NvDynamicPstatesInfoEx::new();
            if unsafe { pstates_fn(handle, &mut info) } == 0 && info.utilization[0].present != 0 {
                telemetry.utilization_pct = Some(info.utilization[0].percentage.min(100) as u8);
            }
        }

        if let Some(clocks_fn) = self.get_clocks {
            let mut clocks = NvClockFrequencies::new();
            if unsafe { clocks_fn(handle, &mut clocks) } == 0 {
                if clocks.domain[0].present != 0 {
                    telemetry.core_clock_mhz = Some(clocks.domain[0].frequency_khz / 1000);
                }
                if clocks.domain[4].present != 0 {
                    telemetry.mem_clock_mhz = Some(clocks.domain[4].frequency_khz / 1000);
                }
            }
        }

        if let Some(nvml) = &self.nvml {
            if let Some(pwr_fn) = nvml.get_power_usage {
                let mut mw = 0u32;
                if unsafe { pwr_fn(nvml.device as *mut c_void, &mut mw) } == NVML_SUCCESS {
                    telemetry.power_w = Some(mw as f32 / 1000.0);
                }
            }
        }

        telemetry
    }

    fn apply_oc(&self, cfg: &GpuOcConfig) -> Result<(), String> {
        let nvml = self
            .nvml
            .as_ref()
            .ok_or_else(|| "nvml.dll indisponível para aplicar overclock real".to_string())?;
        let dev = nvml.device as *mut c_void;

        if let Some(set_pwr) = nvml.set_power_limit {
            let target_mw = (nvml.default_power_mw as u64 * cfg.power_limit_percent as u64 / 100) as u32;
            let rc = unsafe { set_pwr(dev, target_mw) };
            if rc != NVML_SUCCESS {
                return Err(map_nvml_error("Power Limit", rc));
            }
        }

        if let Some(set_gpc) = nvml.set_gpc_offset {
            let rc = unsafe { set_gpc(dev, cfg.core_clock_offset_mhz as i32) };
            if rc != NVML_SUCCESS {
                return Err(map_nvml_error("Core Clock Offset", rc));
            }
        }

        if let Some(set_mem) = nvml.set_mem_offset {
            let rc = unsafe { set_mem(dev, cfg.mem_clock_offset_mhz as i32) };
            if rc != NVML_SUCCESS {
                return Err(map_nvml_error("Memory Clock Offset", rc));
            }
        }

        let mut guard = self
            .applied_state
            .lock()
            .map_err(|_| "falha de lock em NvapiDriver".to_string())?;
        *guard = Some(cfg.clone());
        info!(
            core_offset = cfg.core_clock_offset_mhz,
            mem_offset = cfg.mem_clock_offset_mhz,
            power_limit = cfg.power_limit_percent,
            "Overclock GPU aplicado em hardware via NVML"
        );
        Ok(())
    }

    fn reset_to_stock(&self) -> Result<(), String> {
        if let Some(nvml) = &self.nvml {
            let dev = nvml.device as *mut c_void;
            unsafe {
                if let Some(set_gpc) = nvml.set_gpc_offset {
                    let _ = set_gpc(dev, 0);
                }
                if let Some(set_mem) = nvml.set_mem_offset {
                    let _ = set_mem(dev, 0);
                }
                if let Some(set_pwr) = nvml.set_power_limit {
                    let _ = set_pwr(dev, nvml.default_power_mw);
                }
            }
        }
        if let Ok(mut guard) = self.applied_state.lock() {
            *guard = None;
        }
        warn!("GPU restaurada para clocks e energia Stock via NVML");
        Ok(())
    }
}
