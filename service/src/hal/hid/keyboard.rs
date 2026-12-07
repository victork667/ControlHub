use hidapi::HidApi;
use shared_types::KeyboardConfig;

use crate::hal::hid::HidManager;

/// Driver HID para teclados (QMK/VIA Raw HID e relatórios genéricos).
pub struct KeyboardHidDriver;

impl KeyboardHidDriver {
    /// Valida os parâmetros de configuração do teclado.
    pub fn validate(cfg: &KeyboardConfig) -> Result<(), String> {
        if ![125, 250, 500, 1000, 2000, 4000, 8000].contains(&cfg.polling_rate_hz) {
            return Err(format!("polling_rate_hz inválido: {}", cfg.polling_rate_hz));
        }
        if cfg.brightness_pct > 100 {
            return Err(format!("brightness_pct fora de [0, 100]: {}", cfg.brightness_pct));
        }
        parse_hex_rgb(&cfg.rgb_color_hex)?;
        Ok(())
    }

    /// Constrói pacote VIA/QMK Raw HID de 33 bytes (Report ID 0x00 + 32 bytes payload) para cor RGB.
    pub fn build_rgb_report(cfg: &KeyboardConfig) -> Result<[u8; 33], String> {
        let (r, g, b) = parse_hex_rgb(&cfg.rgb_color_hex)?;
        let mut packet = [0u8; 33];
        packet[0] = 0x00; // Report ID
        packet[1] = 0x07; // VIA LIGHTING_SET_VALUE
        packet[2] = 0x01; // Brightness
        packet[3] = ((cfg.brightness_pct as u16 * 255) / 100) as u8;
        packet[4] = r;
        packet[5] = g;
        packet[6] = b;
        packet[7] = match cfg.rgb_mode.as_str() {
            "static" => 0x01,
            "breathing" => 0x02,
            "wave" => 0x03,
            _ => 0x00,
        };
        Ok(packet)
    }

    /// Aplica configuração no hardware quando interface QMK/VIA está disponível.
    /// Retorna `Ok(true)` se escreveu no HID ou `Ok(false)` se o teclado não expõe canal vendor gravável.
    pub fn apply(cfg: &KeyboardConfig) -> Result<bool, String> {
        Self::validate(cfg)?;
        let report = Self::build_rgb_report(cfg)?;

        let api = HidApi::new().map_err(|e| format!("falha hidapi: {e}"))?;
        let device = match HidManager::open_device(&api, &cfg.device_id, Some(0xFF60)) {
            Ok(dev) => dev,
            Err(_) => return Ok(false),
        };

        match device.write(&report) {
            Ok(_) => Ok(true),
            Err(_) => Ok(false),
        }
    }
}

fn parse_hex_rgb(hex: &str) -> Result<(u8, u8, u8), String> {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return Err(format!("rgb_color_hex inválido: {hex}"));
    }
    let r = u8::from_str_radix(&clean[0..2], 16).map_err(|_| format!("hex inválido: {hex}"))?;
    let g = u8::from_str_radix(&clean[2..4], 16).map_err(|_| format!("hex inválido: {hex}"))?;
    let b = u8::from_str_radix(&clean[4..6], 16).map_err(|_| format!("hex inválido: {hex}"))?;
    Ok((r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_qmk_rgb_report() {
        let cfg = KeyboardConfig {
            profile_id: "p1".to_string(),
            device_id: "keyboard:feed:0000:0".to_string(),
            polling_rate_hz: 1000,
            rgb_mode: "static".to_string(),
            rgb_color_hex: "#06B6D4".to_string(),
            brightness_pct: 100,
            remaps: Vec::new(),
        };
        let report = KeyboardHidDriver::build_rgb_report(&cfg).expect("build report");
        assert_eq!(report[0], 0x00);
        assert_eq!(report[1], 0x07);
        assert_eq!(report[3], 255);
        assert_eq!(report[4], 0x06);
        assert_eq!(report[5], 0xB6);
        assert_eq!(report[6], 0xD4);
        assert_eq!(report[7], 0x01);
    }

    #[test]
    fn rejects_invalid_hex_or_polling_rate() {
        let mut cfg = KeyboardConfig {
            profile_id: "p1".to_string(),
            device_id: "keyboard:feed:0000:0".to_string(),
            polling_rate_hz: 333,
            rgb_mode: "static".to_string(),
            rgb_color_hex: "#06B6D4".to_string(),
            brightness_pct: 80,
            remaps: Vec::new(),
        };
        assert!(KeyboardHidDriver::validate(&cfg).is_err());

        cfg.polling_rate_hz = 1000;
        cfg.rgb_color_hex = "ZZZZZZ".to_string();
        assert!(KeyboardHidDriver::validate(&cfg).is_err());
    }
}
