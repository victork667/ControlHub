pub mod keyboard;
pub mod mouse;

use std::collections::HashSet;

use hidapi::{DeviceInfo as RawHidInfo, HidApi};
use shared_types::{DeviceInfo, DeviceKind, DriverBackend};

/// Classifica uma interface USB HID pelo par `(usage_page, usage)`.
pub fn classify_hid_usage(usage_page: u16, usage: u16) -> Option<(DeviceKind, DriverBackend)> {
    match (usage_page, usage) {
        // QMK / VIA Raw HID (teclados programáveis)
        (0xFF60, _) => Some((DeviceKind::Keyboard, DriverBackend::HidQmk)),
        // Generic Desktop: Keyboard (0x01, 0x06)
        (0x01, 0x06) => Some((DeviceKind::Keyboard, DriverBackend::HidGeneric)),
        // Generic Desktop: Mouse (0x01, 0x02)
        (0x01, 0x02) => Some((DeviceKind::Mouse, DriverBackend::HidGeneric)),
        // Telephony / Consumer Audio Headset (0x0B, 0x05)
        (0x0B, 0x05) => Some((DeviceKind::Headset, DriverBackend::HidGeneric)),
        _ => None,
    }
}

/// Gerencia enumeração e comunicação USB HID com periféricos conectados.
pub struct HidManager;

impl HidManager {
    /// Enumera teclados, mouses e headsets USB HID deduplicados por VID/PID/Serial.
    pub fn enumerate_peripherals() -> Vec<DeviceInfo> {
        let Ok(api) = HidApi::new() else {
            return Vec::new();
        };

        let mut seen = HashSet::new();
        let mut devices = Vec::new();

        for raw in api.device_list() {
            if let Some(info) = map_raw_hid_device(raw) {
                let dedup_key = (
                    info.kind,
                    info.vendor_id.clone(),
                    info.product_id.clone(),
                    info.serial_number.clone().unwrap_or_default(),
                );
                if seen.insert(dedup_key) {
                    devices.push(info);
                }
            }
        }

        devices
    }

    /// Abre a primeira interface HID compatível para um `device_id` no formato `<kind>:<vid>:<pid>:<serial>`.
    pub fn open_device(
        api: &HidApi,
        device_id: &str,
        preferred_usage_page: Option<u16>,
    ) -> Result<hidapi::HidDevice, String> {
        let parts: Vec<&str> = device_id.split(':').collect();
        if parts.len() < 3 {
            return Err(format!("device_id inválido: {device_id}"));
        }
        let vid = u16::from_str_radix(parts[1], 16)
            .map_err(|_| format!("VID inválido em {device_id}"))?;
        let pid = u16::from_str_radix(parts[2], 16)
            .map_err(|_| format!("PID inválido em {device_id}"))?;

        let candidate = api
            .device_list()
            .find(|d| {
                d.vendor_id() == vid
                    && d.product_id() == pid
                    && preferred_usage_page.is_none_or(|up| d.usage_page() == up)
            })
            .or_else(|| {
                api.device_list()
                    .find(|d| d.vendor_id() == vid && d.product_id() == pid)
            });

        match candidate {
            Some(info) => info
                .open_device(api)
                .map_err(|e| format!("falha ao abrir dispositivo HID {device_id}: {e}")),
            None => Err(format!("dispositivo {device_id} não encontrado")),
        }
    }
}

fn map_raw_hid_device(raw: &RawHidInfo) -> Option<DeviceInfo> {
    let (kind, backend) = classify_hid_usage(raw.usage_page(), raw.usage())?;
    let vid = format!("{:04x}", raw.vendor_id());
    let pid = format!("{:04x}", raw.product_id());
    let serial = raw
        .serial_number()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let kind_str = match kind {
        DeviceKind::Keyboard => "keyboard",
        DeviceKind::Mouse => "mouse",
        DeviceKind::Headset => "headset",
        DeviceKind::Gpu => "gpu",
        DeviceKind::Cpu => "cpu",
    };

    let serial_suffix = serial.as_deref().unwrap_or("0");
    let id = format!("{kind_str}:{vid}:{pid}:{serial_suffix}");

    let product = raw
        .product_string()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Periférico USB HID");
    let manufacturer = raw
        .manufacturer_string()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let display_name = match manufacturer {
        Some(mfg) if !product.to_lowercase().contains(&mfg.to_lowercase()) => {
            format!("{mfg} {product}")
        }
        _ => product.to_string(),
    };

    let capabilities = match kind {
        DeviceKind::Mouse => serde_json::json!({
            "min_dpi": 100,
            "max_dpi": 32000,
            "supported_polling_rates_hz": [125, 250, 500, 1000, 2000, 4000, 8000]
        }),
        DeviceKind::Keyboard => serde_json::json!({
            "supports_qmk_via": backend == DriverBackend::HidQmk,
            "supported_polling_rates_hz": [125, 250, 500, 1000, 4000, 8000],
            "supports_rgb": true
        }),
        _ => serde_json::json!({}),
    };

    Some(DeviceInfo {
        id,
        kind,
        vendor_id: vid,
        product_id: pid,
        serial_number: serial,
        display_name,
        driver_backend: backend,
        connected: true,
        battery_percent: None,
        capabilities,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_hid_usages_accurately() {
        assert_eq!(
            classify_hid_usage(0xFF60, 0x61),
            Some((DeviceKind::Keyboard, DriverBackend::HidQmk))
        );
        assert_eq!(
            classify_hid_usage(0x01, 0x06),
            Some((DeviceKind::Keyboard, DriverBackend::HidGeneric))
        );
        assert_eq!(
            classify_hid_usage(0x01, 0x02),
            Some((DeviceKind::Mouse, DriverBackend::HidGeneric))
        );
        assert_eq!(
            classify_hid_usage(0x0B, 0x05),
            Some((DeviceKind::Headset, DriverBackend::HidGeneric))
        );
        assert_eq!(classify_hid_usage(0x01, 0x00), None);
    }
}
