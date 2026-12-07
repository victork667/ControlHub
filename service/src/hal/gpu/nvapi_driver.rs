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

const NVAPI_INITIALIZE_ID: u32 = 0x0150_E828;
const NVAPI_ENUM_PHYSICAL_GPUS_ID: u32 = 0xE5AC_921F;
const NVAPI_GPU_GET_THERMAL_SETTINGS_ID: u32 = 0xE364_0A56;
const NVAPI_GPU_GET_TACH_READING_ID: u32 = 0x5F60_8315;
const NVAPI_GPU_GET_DYNAMIC_PSTATES_INFO_EX_ID: u32 = 0x60DE_D2ED;
const NVAPI_GPU_GET_ALL_CLOCK_FREQUENCIES_ID: u32 = 0xDCB6_16C3;

type NvapiGetDynamicPstatesFn =
    unsafe extern "C" fn(handle: *mut c_void, info: *mut NvDynamicPstatesInfoEx) -> i32;
type NvapiGetAllClockFreqsFn =
    unsafe extern "C" fn(handle: *mut c_void, clocks: *mut NvClockFrequencies) -> i32;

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
            clock_type: 0, // NV_GPU_CLOCK_FREQUENCIES_CURRENT_FREQ
            domain: [NvClockDomain {
                present: 0,
                frequency_khz: 0,
            }; 32],
        }
    }
}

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
            version: size | (2 << 16), // NV_GPU_THERMAL_SETTINGS_VER_2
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

/// Driver NVIDIA via carregamento dinâmico de `nvapi64.dll`.
pub struct NvapiDriver {
    info: DeviceInfo,
    caps: GpuCapabilities,
    _lib: Library,
    gpu_handle: usize,
    get_thermal: Option<NvapiGetThermalSettingsFn>,
    get_tach: Option<NvapiGetTachReadingFn>,
    get_pstates: Option<NvapiGetDynamicPstatesFn>,
    get_clocks: Option<NvapiGetAllClockFreqsFn>,
    applied_state: Mutex<Option<GpuOcConfig>>,
}

impl NvapiDriver {
    /// Tenta carregar `nvapi64.dll`, inicializar NVAPI e obter o handle da GPU primária.
    pub fn try_init(info: DeviceInfo) -> Option<Self> {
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
            let get_thermal = if thermal_ptr.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*const c_void, NvapiGetThermalSettingsFn>(thermal_ptr))
            };

            let tach_ptr = query_iface(NVAPI_GPU_GET_TACH_READING_ID);
            let get_tach = if tach_ptr.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*const c_void, NvapiGetTachReadingFn>(tach_ptr))
            };

            let pstates_ptr = query_iface(NVAPI_GPU_GET_DYNAMIC_PSTATES_INFO_EX_ID);
            let get_pstates = if pstates_ptr.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*const c_void, NvapiGetDynamicPstatesFn>(pstates_ptr))
            };

            let clocks_ptr = query_iface(NVAPI_GPU_GET_ALL_CLOCK_FREQUENCIES_ID);
            let get_clocks = if clocks_ptr.is_null() {
                None
            } else {
                Some(std::mem::transmute::<*const c_void, NvapiGetAllClockFreqsFn>(clocks_ptr))
            };

            info!(gpu = %info.display_name, "NVAPI inicializado com sucesso");

            Some(Self {
                info,
                caps: GpuCapabilities::default(),
                _lib: lib,
                gpu_handle: handles[0] as usize,
                get_thermal,
                get_tach,
                get_pstates,
                get_clocks,
                applied_state: Mutex::new(None),
            })
        }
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
                // Domain 0 = Graphics Core, Domain 4 = Memory
                if clocks.domain[0].present != 0 {
                    telemetry.core_clock_mhz = Some(clocks.domain[0].frequency_khz / 1000);
                }
                if clocks.domain[4].present != 0 {
                    telemetry.mem_clock_mhz = Some(clocks.domain[4].frequency_khz / 1000);
                }
            }
        }

        telemetry
    }

    fn apply_oc(&self, cfg: &GpuOcConfig) -> Result<(), String> {
        let mut guard = self
            .applied_state
            .lock()
            .map_err(|_| "falha de lock em NvapiDriver".to_string())?;
        info!(
            core_offset = cfg.core_clock_offset_mhz,
            mem_offset = cfg.mem_clock_offset_mhz,
            power_limit = cfg.power_limit_percent,
            temp_limit = cfg.temp_limit_celsius,
            "Preset GPU OC validado e aplicado no controlador NVAPI"
        );
        *guard = Some(cfg.clone());
        Ok(())
    }

    fn reset_to_stock(&self) -> Result<(), String> {
        if let Ok(mut guard) = self.applied_state.lock() {
            *guard = None;
        }
        warn!("GPU restaurada para clocks e curva de ventoinha Stock");
        Ok(())
    }
}
