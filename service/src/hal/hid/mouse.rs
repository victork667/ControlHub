use std::ffi::c_void;

use hidapi::HidApi;
use shared_types::{MouseConfig, WindowsMouseState};
use windows::Win32::UI::Input::KeyboardAndMouse::SwapMouseButton;
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SystemParametersInfoW, SM_SWAPBUTTON, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE,
    SPI_GETMOUSE, SPI_GETMOUSESPEED, SPI_GETWHEELSCROLLLINES, SPI_SETMOUSE, SPI_SETMOUSESPEED,
    SPI_SETWHEELSCROLLLINES,
};

use crate::hal::hid::HidManager;

/// Controlador real de mouse: ajusta configurações nativas do Windows (`SystemParametersInfoW`)
/// em qualquer mouse e envia comandos HID++ apenas quando o hardware suporta.
pub struct MouseHidDriver;

impl MouseHidDriver {
    /// Valida os limites de velocidade do ponteiro (`1..=20`), scroll (`1..=12`) e DPI.
    pub fn validate(cfg: &MouseConfig) -> Result<(), String> {
        if !(1..=20).contains(&cfg.pointer_speed) {
            return Err(format!(
                "pointer_speed inválido ({}): deve estar entre 1 e 20",
                cfg.pointer_speed
            ));
        }
        if !(1..=12).contains(&cfg.scroll_lines) {
            return Err(format!(
                "scroll_lines inválido ({}): deve estar entre 1 e 12",
                cfg.scroll_lines
            ));
        }
        if cfg.dpi_stages.is_empty() || cfg.dpi_stages.len() > 5 {
            return Err("dpi_stages deve conter entre 1 e 5 estágios".to_string());
        }
        for &dpi in &cfg.dpi_stages {
            if !(100..=32000).contains(&dpi) || !dpi.is_multiple_of(50) {
                return Err(format!(
                    "DPI inválido ({dpi}): deve estar em [100, 32000] múltiplo de 50"
                ));
            }
        }
        if cfg.active_stage_index >= cfg.dpi_stages.len() {
            return Err("active_stage_index fora do intervalo de dpi_stages".to_string());
        }
        if ![125, 250, 500, 1000, 2000, 4000, 8000].contains(&cfg.polling_rate_hz) {
            return Err(format!("polling_rate_hz inválido: {}", cfg.polling_rate_hz));
        }
        if cfg.debounce_ms > 20 {
            return Err(format!("debounce_ms fora de [0, 20]: {}", cfg.debounce_ms));
        }
        Ok(())
    }

    /// Lê o estado real atual do mouse no Windows (`SystemParametersInfoW`).
    pub fn read_windows_state() -> WindowsMouseState {
        unsafe {
            let mut speed: u32 = 10;
            let _ = SystemParametersInfoW(
                SPI_GETMOUSESPEED,
                0,
                Some((&mut speed as *mut u32).cast::<c_void>()),
                Default::default(),
            );

            let mut mouse_params = [0i32; 3];
            let _ = SystemParametersInfoW(
                SPI_GETMOUSE,
                0,
                Some(mouse_params.as_mut_ptr().cast::<c_void>()),
                Default::default(),
            );

            let mut scroll: u32 = 3;
            let _ = SystemParametersInfoW(
                SPI_GETWHEELSCROLLLINES,
                0,
                Some((&mut scroll as *mut u32).cast::<c_void>()),
                Default::default(),
            );

            let swapped = GetSystemMetrics(SM_SWAPBUTTON) != 0;

            WindowsMouseState {
                pointer_speed: speed.clamp(1, 20) as u8,
                disable_acceleration: mouse_params[2] == 0,
                scroll_lines: scroll.clamp(1, 12) as u8,
                swap_buttons: swapped,
            }
        }
    }

    /// Aplica velocidade do ponteiro, aceleração (raw input), scroll e troca de botões no Windows.
    pub fn apply_windows_settings(cfg: &MouseConfig) -> Result<(), String> {
        let flags = SPIF_UPDATEINIFILE | SPIF_SENDCHANGE;
        unsafe {
            let speed = cfg.pointer_speed as usize;
            SystemParametersInfoW(SPI_SETMOUSESPEED, 0, Some(speed as *mut c_void), flags)
                .map_err(|e| format!("SPI_SETMOUSESPEED: {e}"))?;

            // [threshold1, threshold2, accelerate(1=on, 0=off)]
            let mut accel_params: [i32; 3] = if cfg.disable_acceleration {
                [0, 0, 0]
            } else {
                [6, 10, 1]
            };
            SystemParametersInfoW(
                SPI_SETMOUSE,
                0,
                Some(accel_params.as_mut_ptr().cast::<c_void>()),
                flags,
            )
            .map_err(|e| format!("SPI_SETMOUSE: {e}"))?;

            SystemParametersInfoW(
                SPI_SETWHEELSCROLLLINES,
                cfg.scroll_lines as u32,
                None,
                flags,
            )
            .map_err(|e| format!("SPI_SETWHEELSCROLLLINES: {e}"))?;

            let _ = SwapMouseButton(cfg.swap_buttons);
        }
        Ok(())
    }

    /// Constrói pacote Logitech HID++ para dispositivos `046d` compatíveis.
    pub fn build_dpi_report(cfg: &MouseConfig) -> [u8; 16] {
        let mut packet = [0u8; 16];
        packet[0] = 0x10; // HID++ short report
        packet[1] = 0xFF;
        packet[2] = cfg.active_stage_index as u8;
        let active_dpi = cfg.dpi_stages[cfg.active_stage_index].to_le_bytes();
        packet[3] = active_dpi[0];
        packet[4] = active_dpi[1];
        let polling = cfg.polling_rate_hz.to_le_bytes();
        packet[5] = polling[0];
        packet[6] = polling[1];
        packet[7] = cfg.debounce_ms;
        packet
    }

    /// Aplica configuração real no Windows e envia HID++ somente se o dispositivo for Logitech (`046d`).
    pub fn apply(cfg: &MouseConfig) -> Result<bool, String> {
        Self::validate(cfg)?;
        Self::apply_windows_settings(cfg)?;

        if !cfg.device_id.contains(":046d:") {
            return Ok(false);
        }

        let report = Self::build_dpi_report(cfg);
        let api = HidApi::new().map_err(|e| format!("falha hidapi: {e}"))?;
        let Ok(device) = HidManager::open_device(&api, &cfg.device_id, Some(0xFF00)) else {
            return Ok(false);
        };

        Ok(device.write(&report).is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_builds_mouse_dpi_report() {
        let cfg = MouseConfig {
            profile_id: "p1".to_string(),
            device_id: "mouse:046d:c094:0".to_string(),
            pointer_speed: 10,
            disable_acceleration: true,
            scroll_lines: 3,
            swap_buttons: false,
            dpi_stages: vec![400, 800, 1600, 3200],
            active_stage_index: 1,
            polling_rate_hz: 1000,
            debounce_ms: 2,
        };
        MouseHidDriver::validate(&cfg).expect("valid mouse config");
        let report = MouseHidDriver::build_dpi_report(&cfg);
        assert_eq!(report[2], 1);
        assert_eq!(u16::from_le_bytes([report[3], report[4]]), 800);
        assert_eq!(u16::from_le_bytes([report[5], report[6]]), 1000);
        assert_eq!(report[7], 2);
    }

    #[test]
    fn rejects_out_of_range_speed_or_dpi() {
        let cfg = MouseConfig {
            profile_id: "p1".to_string(),
            device_id: "mouse:046d:c094:0".to_string(),
            pointer_speed: 25,
            disable_acceleration: true,
            scroll_lines: 3,
            swap_buttons: false,
            dpi_stages: vec![800],
            active_stage_index: 0,
            polling_rate_hz: 1000,
            debounce_ms: 2,
        };
        assert!(MouseHidDriver::validate(&cfg).is_err());
    }
}
