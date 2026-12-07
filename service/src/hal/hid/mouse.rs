use hidapi::HidApi;
use shared_types::MouseConfig;

use crate::hal::hid::HidManager;

/// Driver HID para mouses (estágios DPI, polling rate e debounce).
pub struct MouseHidDriver;

impl MouseHidDriver {
    /// Valida estágios de DPI (`1..=5`, `[100..=32000]`), polling rate e debounce (`0..=20 ms`).
    pub fn validate(cfg: &MouseConfig) -> Result<(), String> {
        if cfg.dpi_stages.is_empty() || cfg.dpi_stages.len() > 5 {
            return Err("dpi_stages deve conter entre 1 e 5 estágios".to_string());
        }
        for &dpi in &cfg.dpi_stages {
            if !(100..=32000).contains(&dpi) || !dpi.is_multiple_of(50) {
                return Err(format!("DPI inválido ({dpi}): deve estar em [100, 32000] múltiplo de 50"));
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

    /// Constrói pacote HID de 16 bytes com estágio DPI ativo, polling rate e debounce.
    pub fn build_dpi_report(cfg: &MouseConfig) -> [u8; 16] {
        let mut packet = [0u8; 16];
        packet[0] = 0x00; // Report ID
        packet[1] = 0x10; // Set DPI & Polling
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

    /// Aplica configuração no dispositivo HID conectado.
    pub fn apply(cfg: &MouseConfig) -> Result<bool, String> {
        Self::validate(cfg)?;
        let report = Self::build_dpi_report(cfg);

        let api = HidApi::new().map_err(|e| format!("falha hidapi: {e}"))?;
        let device = HidManager::open_device(&api, &cfg.device_id, None)?;

        match device.write(&report) {
            Ok(_) => Ok(true),
            Err(_) => Ok(false),
        }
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
    fn rejects_out_of_range_dpi_or_debounce() {
        let cfg = MouseConfig {
            profile_id: "p1".to_string(),
            device_id: "mouse:046d:c094:0".to_string(),
            dpi_stages: vec![40000],
            active_stage_index: 0,
            polling_rate_hz: 1000,
            debounce_ms: 25,
        };
        assert!(MouseHidDriver::validate(&cfg).is_err());
    }
}
