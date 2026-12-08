use std::ffi::{c_char, c_void, CString};
use std::path::{Path, PathBuf};

use libloading::Library;
use windows::Win32::Foundation::HANDLE;

type PawnIoOpenFn = unsafe extern "system" fn(handle: *mut HANDLE) -> i32;
type PawnIoLoadFn = unsafe extern "system" fn(handle: HANDLE, blob: *const u8, size: usize) -> i32;
type PawnIoExecuteFn = unsafe extern "system" fn(
    handle: HANDLE,
    name: *const c_char,
    input: *const u64,
    in_size: usize,
    output: *mut u64,
    out_size: usize,
    return_size: *mut usize,
) -> i32;
type PawnIoCloseFn = unsafe extern "system" fn(handle: HANDLE) -> i32;

const MSR_IA32_THERM_STATUS: u64 = 0x19C;
const MSR_IA32_PACKAGE_THERM_STATUS: u64 = 0x1B1;
const MSR_TEMPERATURE_TARGET: u64 = 0x1A2;
const MSR_RAPL_POWER_UNIT: u64 = 0x606;
const MSR_PKG_POWER_LIMIT: u64 = 0x610;

/// Diagnóstico dos artefatos do `PawnIO` (`PawnIOLib.dll` + módulos `.bin`).
#[derive(Debug, Clone, Copy)]
pub struct PawnIoDiagnostics {
    pub driver_device_ok: bool,
    pub lib_present: bool,
    pub modules_present: bool,
}

/// Sessão carregada dinamicamente com `PawnIOLib.dll` para leitura/escrita segura de MSRs.
pub struct PawnIoSession {
    _lib: Library,
    handle: HANDLE,
    execute_fn: PawnIoExecuteFn,
    close_fn: PawnIoCloseFn,
}

unsafe impl Send for PawnIoSession {}
unsafe impl Sync for PawnIoSession {}

impl Drop for PawnIoSession {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.close_fn)(self.handle);
        }
    }
}

pub fn probe_diagnostics() -> PawnIoDiagnostics {
    let driver_device_ok = super::probe_pawnio_driver();
    let lib_present = find_pawnio_lib().is_some();
    let modules_present = find_module_blob("IntelMSR.bin").is_some()
        || find_module_blob("RyzenSMU.bin").is_some();
    PawnIoDiagnostics {
        driver_device_ok,
        lib_present,
        modules_present,
    }
}

fn find_pawnio_lib() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from(r"C:\Program Files\PawnIO\PawnIOLib.dll"),
        PathBuf::from(r"C:\ProgramData\ControlHub\PawnIO\PawnIOLib.dll"),
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("PawnIOLib.dll")))
            .unwrap_or_else(|| PathBuf::from("PawnIOLib.dll")),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

fn find_module_blob(filename: &str) -> Option<PathBuf> {
    let mut dirs = vec![
        PathBuf::from(r"C:\Program Files\PawnIO\modules"),
        PathBuf::from(r"C:\Program Files\PawnIO"),
        PathBuf::from(r"C:\ProgramData\ControlHub\modules"),
    ];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.join("modules"));
        }
    }
    dirs.into_iter()
        .map(|d| d.join(filename))
        .find(|p| p.is_file())
}

impl PawnIoSession {
    /// Abre sessão com `PawnIOLib.dll` e carrega módulo especificado (`IntelMSR.bin` ou `RyzenSMU.bin`).
    pub fn open_with_module(module_filename: &str) -> Result<Self, String> {
        if !super::probe_pawnio_driver() {
            return Err("driver \\\\.\\PawnIO não instalado".to_string());
        }
        let lib_path = find_pawnio_lib()
            .ok_or_else(|| "PawnIOLib.dll não encontrada em C:\\Program Files\\PawnIO".to_string())?;
        let module_path = find_module_blob(module_filename).ok_or_else(|| {
            format!(
                "módulo {module_filename} não encontrado em C:\\Program Files\\PawnIO\\modules"
            )
        })?;
        Self::open_from_paths(&lib_path, &module_path)
    }

    fn open_from_paths(lib_path: &Path, module_path: &Path) -> Result<Self, String> {
        let blob = std::fs::read(module_path)
            .map_err(|e| format!("falha ao ler {}: {e}", module_path.display()))?;

        unsafe {
            let lib = Library::new(lib_path)
                .map_err(|e| format!("falha ao carregar {}: {e}", lib_path.display()))?;
            let open_fn = *lib
                .get::<PawnIoOpenFn>(b"pawnio_open\0")
                .map_err(|e| format!("símbolo pawnio_open ausente: {e}"))?;
            let load_fn = *lib
                .get::<PawnIoLoadFn>(b"pawnio_load\0")
                .map_err(|e| format!("símbolo pawnio_load ausente: {e}"))?;
            let execute_fn = *lib
                .get::<PawnIoExecuteFn>(b"pawnio_execute\0")
                .map_err(|e| format!("símbolo pawnio_execute ausente: {e}"))?;
            let close_fn = *lib
                .get::<PawnIoCloseFn>(b"pawnio_close\0")
                .map_err(|e| format!("símbolo pawnio_close ausente: {e}"))?;

            let mut handle = HANDLE::default();
            let hr = open_fn(&mut handle);
            if hr != 0 || handle.is_invalid() {
                if hr == 0x80070005u32 as i32 {
                    return Err(
                        "Permissão de Administrador necessária para acessar \\\\.\\PawnIO (eleve o serviço via UAC)"
                            .to_string(),
                    );
                }
                return Err(format!("pawnio_open falhou (HRESULT 0x{hr:08X})"));
            }

            let load_hr = load_fn(handle, blob.as_ptr(), blob.len());
            if load_hr != 0 {
                let _ = close_fn(handle);
                return Err(format!("pawnio_load({}) falhou (HRESULT 0x{load_hr:08X})", module_path.display()));
            }

            Ok(Self {
                _lib: lib,
                handle,
                execute_fn,
                close_fn,
            })
        }
    }

    pub fn execute(&self, fn_name: &str, input: &[u64], out_len: usize) -> Result<Vec<u64>, String> {
        let cname = CString::new(fn_name).map_err(|e| e.to_string())?;
        let mut output = vec![0u64; out_len];
        let mut returned = 0usize;
        let in_ptr = if input.is_empty() {
            std::ptr::null::<c_void>().cast::<u64>()
        } else {
            input.as_ptr()
        };
        let out_ptr = if out_len == 0 {
            std::ptr::null_mut::<u64>()
        } else {
            output.as_mut_ptr()
        };

        let hr = unsafe {
            (self.execute_fn)(
                self.handle,
                cname.as_ptr(),
                in_ptr,
                input.len(),
                out_ptr,
                out_len,
                &mut returned,
            )
        };
        if hr != 0 {
            return Err(format!("pawnio_execute({fn_name}) falhou (HRESULT 0x{hr:08X})"));
        }
        output.truncate(returned.min(output.len()));
        Ok(output)
    }

    pub fn read_msr(&self, msr: u64) -> Result<u64, String> {
        let out = self.execute("ioctl_read_msr", &[msr], 1)?;
        out.first()
            .copied()
            .ok_or_else(|| "ioctl_read_msr não retornou dado".to_string())
    }

    pub fn write_msr(&self, msr: u64, value: u64) -> Result<(), String> {
        let _ = self.execute("ioctl_write_msr", &[msr, value], 0)?;
        Ok(())
    }

    /// Lê temperatura real do pacote Intel (TjMax - digital readout em °C).
    pub fn read_intel_package_temp_c(&self) -> Result<f32, String> {
        let target = self.read_msr(MSR_TEMPERATURE_TARGET).unwrap_or(100 << 16);
        let tjmax = ((target >> 16) & 0xFF) as f32;
        let tjmax = if tjmax > 50.0 { tjmax } else { 100.0 };

        let therm = self
            .read_msr(MSR_IA32_PACKAGE_THERM_STATUS)
            .or_else(|_| self.read_msr(MSR_IA32_THERM_STATUS))?;
        if (therm & (1 << 31)) == 0 {
            return Err("leitura térmica digital IA32_THERM_STATUS inválida".to_string());
        }
        let delta = ((therm >> 16) & 0x7F) as f32;
        Ok((tjmax - delta).clamp(0.0, 125.0))
    }

    /// Aplica limites de potência PL1/PL2 reais no MSR `0x610` (`MSR_PKG_POWER_LIMIT`) via unidade RAPL (`0x606`).
    pub fn apply_intel_pl1_pl2(&self, pl1_watts: Option<u16>, pl2_watts: Option<u16>) -> Result<(), String> {
        let unit_msr = self.read_msr(MSR_RAPL_POWER_UNIT)?;
        let power_unit_exp = (unit_msr & 0x0F) as u32;
        let watts_per_tick = 1.0_f64 / ((1u64 << power_unit_exp) as f64);

        let mut pkg_lim = self.read_msr(MSR_PKG_POWER_LIMIT)?;
        if let Some(pl1) = pl1_watts {
            let ticks = (((pl1 as f64) / watts_per_tick).round() as u64).min(0x7FFF);
            pkg_lim = (pkg_lim & !0x7FFF) | ticks | (1 << 15);
        }
        if let Some(pl2) = pl2_watts {
            let ticks = (((pl2 as f64) / watts_per_tick).round() as u64).min(0x7FFF);
            pkg_lim = (pkg_lim & !(0x7FFF << 32)) | (ticks << 32) | (1 << 47);
        }
        self.write_msr(MSR_PKG_POWER_LIMIT, pkg_lim)
    }
}
