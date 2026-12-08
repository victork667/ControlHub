use std::collections::BTreeSet;

use shared_types::MonitorInfo;
use windows::core::PCWSTR;
use windows::Win32::Graphics::Gdi::{
    ChangeDisplaySettingsExW, EnumDisplayDevicesW, EnumDisplaySettingsW, CDS_GLOBAL,
    CDS_UPDATEREGISTRY, DEVMODEW, DISP_CHANGE_SUCCESSFUL, DISPLAY_DEVICEW,
    DISPLAY_DEVICE_ATTACHED_TO_DESKTOP, DISPLAY_DEVICE_PRIMARY_DEVICE, DM_DISPLAYFREQUENCY,
    ENUM_CURRENT_SETTINGS, ENUM_DISPLAY_SETTINGS_MODE,
};

/// Controlador real de monitores e taxas de atualização (Hz) via Win32 GDI.
pub struct DisplayController;

impl DisplayController {
    /// Lista todos os monitores ativos no desktop e todas as taxas de atualização (Hz) suportadas.
    pub fn list_monitors() -> Vec<MonitorInfo> {
        let mut monitors = Vec::new();
        let mut adapter_idx = 0u32;

        loop {
            let mut dd = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            let ok = unsafe { EnumDisplayDevicesW(PCWSTR::null(), adapter_idx, &mut dd, 0).as_bool() };
            if !ok {
                break;
            }
            adapter_idx += 1;

            if (dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) == 0 {
                continue;
            }

            let dev_name = utf16_to_string(&dd.DeviceName);
            let mut current_mode = DEVMODEW {
                dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                ..Default::default()
            };
            let has_current = unsafe {
                EnumDisplaySettingsW(
                    PCWSTR(dd.DeviceName.as_ptr()),
                    ENUM_CURRENT_SETTINGS,
                    &mut current_mode,
                )
                .as_bool()
            };
            if !has_current {
                continue;
            }

            let cur_w = current_mode.dmPelsWidth;
            let cur_h = current_mode.dmPelsHeight;
            let cur_hz = current_mode.dmDisplayFrequency;

            let mut hz_set = BTreeSet::new();
            let mut mode_idx = 0u32;
            loop {
                let mut mode = DEVMODEW {
                    dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                    ..Default::default()
                };
                let ok_mode = unsafe {
                    EnumDisplaySettingsW(
                        PCWSTR(dd.DeviceName.as_ptr()),
                        ENUM_DISPLAY_SETTINGS_MODE(mode_idx),
                        &mut mode,
                    )
                    .as_bool()
                };
                if !ok_mode {
                    break;
                }
                mode_idx += 1;
                if mode.dmPelsWidth == cur_w
                    && mode.dmPelsHeight == cur_h
                    && mode.dmDisplayFrequency >= 24
                {
                    hz_set.insert(mode.dmDisplayFrequency);
                }
            }

            let mut monitor_dd = DISPLAY_DEVICEW {
                cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32,
                ..Default::default()
            };
            let friendly_name = unsafe {
                if EnumDisplayDevicesW(PCWSTR(dd.DeviceName.as_ptr()), 0, &mut monitor_dd, 0)
                    .as_bool()
                {
                    let name = utf16_to_string(&monitor_dd.DeviceString);
                    if name.is_empty() {
                        utf16_to_string(&dd.DeviceString)
                    } else {
                        name
                    }
                } else {
                    utf16_to_string(&dd.DeviceString)
                }
            };

            monitors.push(MonitorInfo {
                device_name: dev_name,
                friendly_name,
                width: cur_w,
                height: cur_h,
                current_hz: cur_hz,
                supported_hz: hz_set.into_iter().collect(),
                is_primary: (dd.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE) != 0,
            });
        }

        monitors
    }

    /// Altera imediatamente a taxa de atualização (Hz) de um monitor via `ChangeDisplaySettingsExW`.
    pub fn set_refresh_rate(device_name: &str, target_hz: u32) -> Result<MonitorInfo, String> {
        let monitors = Self::list_monitors();
        let target_mon = monitors
            .iter()
            .find(|m| m.device_name == device_name)
            .ok_or_else(|| format!("monitor não encontrado: {device_name}"))?;

        if !target_mon.supported_hz.contains(&target_hz) {
            return Err(format!(
                "taxa {target_hz} Hz não suportada por {} (suportadas: {:?})",
                target_mon.friendly_name, target_mon.supported_hz
            ));
        }

        let wide: Vec<u16> = device_name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut mode = DEVMODEW {
            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
            ..Default::default()
        };

        unsafe {
            if !EnumDisplaySettingsW(PCWSTR(wide.as_ptr()), ENUM_CURRENT_SETTINGS, &mut mode)
                .as_bool()
            {
                return Err("falha ao ler modo atual do monitor".to_string());
            }

            mode.dmDisplayFrequency = target_hz;
            mode.dmFields = DM_DISPLAYFREQUENCY;

            let res = ChangeDisplaySettingsExW(
                PCWSTR(wide.as_ptr()),
                Some(&mode),
                None,
                CDS_UPDATEREGISTRY | CDS_GLOBAL,
                None,
            );

            if res != DISP_CHANGE_SUCCESSFUL {
                return Err(format!("ChangeDisplaySettingsExW retornou código {}", res.0));
            }
        }

        Self::list_monitors()
            .into_iter()
            .find(|m| m.device_name == device_name)
            .ok_or_else(|| "monitor atualizado mas não localizado".to_string())
    }
}

fn utf16_to_string(slice: &[u16]) -> String {
    let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
    String::from_utf16_lossy(&slice[..end]).trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_at_least_one_active_display() {
        let monitors = DisplayController::list_monitors();
        assert!(!monitors.is_empty());
        assert!(monitors[0].current_hz > 0);
        assert!(!monitors[0].supported_hz.is_empty());
    }
}
