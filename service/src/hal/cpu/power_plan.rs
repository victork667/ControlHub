use shared_types::{CpuPowerConfig, CpuPowerState};
use windows::core::GUID;
use windows::Win32::Foundation::LocalFree;
use windows::Win32::System::Power::{
    PowerGetActiveScheme, PowerReadACValueIndex, PowerSetActiveScheme, PowerWriteACValueIndex,
};
use windows::Win32::System::Registry::HKEY;

const GUID_BALANCED: GUID = GUID::from_u128(0x381b4222_f694_41f0_9685_ff5bb260df2e);
const GUID_HIGH_PERF: GUID = GUID::from_u128(0x8c5e7fda_e8bf_4a96_9a85_a6e23a8c635c);
const GUID_POWER_SAVER: GUID = GUID::from_u128(0xa1841308_3541_4fab_bc81_f71556f20b4a);

const SUB_PROCESSOR: GUID = GUID::from_u128(0x54533251_82be_4824_96c1_47b60b740d00);
const PROCTHROTTLEMAX: GUID = GUID::from_u128(0xbc5038f7_23e0_4960_96da_33abaf5935ec);
const PERFBOOSTMODE: GUID = GUID::from_u128(0xbe337238_0d82_4146_a960_4f3749d470c7);

/// Controlador real de energia, clock máximo (%) e Turbo Boost da CPU via `PowrProf.dll`.
pub struct CpuPowerController;

impl CpuPowerController {
    /// Lê o esquema de energia ativo, estado máximo da CPU (%) e status do Turbo Boost.
    pub fn read_state() -> CpuPowerState {
        unsafe {
            let mut active_ptr: *mut GUID = std::ptr::null_mut();
            if PowerGetActiveScheme(HKEY::default(), &mut active_ptr).0 != 0 || active_ptr.is_null() {
                return CpuPowerState {
                    active_plan: "balanced".to_string(),
                    max_processor_pct: 100,
                    turbo_boost_enabled: true,
                };
            }
            let active_guid = *active_ptr;
            let _ = LocalFree(windows::Win32::Foundation::HLOCAL(active_ptr.cast()));

            let active_plan = if active_guid == GUID_HIGH_PERF {
                "high_performance"
            } else if active_guid == GUID_POWER_SAVER {
                "power_saver"
            } else {
                "balanced"
            }
            .to_string();

            let mut max_pct: u32 = 100;
            let _ = PowerReadACValueIndex(
                HKEY::default(),
                Some(&active_guid),
                Some(&SUB_PROCESSOR),
                Some(&PROCTHROTTLEMAX),
                &mut max_pct,
            );

            let mut boost_mode: u32 = 2;
            let _ = PowerReadACValueIndex(
                HKEY::default(),
                Some(&active_guid),
                Some(&SUB_PROCESSOR),
                Some(&PERFBOOSTMODE),
                &mut boost_mode,
            );

            CpuPowerState {
                active_plan,
                max_processor_pct: max_pct.clamp(20, 100) as u8,
                turbo_boost_enabled: boost_mode != 0,
            }
        }
    }

    /// Aplica plano de energia, limite de % do processador e Turbo Boost imediatamente no Windows.
    pub fn apply(cfg: &CpuPowerConfig) -> Result<CpuPowerState, String> {
        let target_guid = match cfg.power_plan.as_str() {
            "high_performance" => GUID_HIGH_PERF,
            "power_saver" => GUID_POWER_SAVER,
            _ => GUID_BALANCED,
        };
        let clamped_pct = cfg.max_processor_pct.clamp(20, 100) as u32;
        let boost_val = if cfg.turbo_boost_enabled { 2u32 } else { 0u32 };

        unsafe {
            let err_plan = PowerSetActiveScheme(HKEY::default(), Some(&target_guid));
            if err_plan.0 != 0 {
                return Err(format!("PowerSetActiveScheme erro {}", err_plan.0));
            }
            let err_max = PowerWriteACValueIndex(
                HKEY::default(),
                &target_guid,
                Some(&SUB_PROCESSOR),
                Some(&PROCTHROTTLEMAX),
                clamped_pct,
            );
            if err_max.0 != 0 {
                return Err(format!("PowerWriteACValueIndex PROCTHROTTLEMAX erro {}", err_max.0));
            }
            let _ = PowerWriteACValueIndex(
                HKEY::default(),
                &target_guid,
                Some(&SUB_PROCESSOR),
                Some(&PERFBOOSTMODE),
                boost_val,
            );
            // Re-ativa o esquema para aplicar os novos índices imediatamente no kernel
            let _ = PowerSetActiveScheme(HKEY::default(), Some(&target_guid));
        }

        Ok(Self::read_state())
    }
}
