use std::path::Path;

use shared_types::{AudioConfig, AudioDeviceState, EQ_BAND_FREQUENCIES_HZ};
use windows::core::GUID;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, EDataFlow, IMMDeviceEnumerator, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

struct ComGuard;

impl ComGuard {
    fn new() -> Self {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        Self
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

const EQUALIZER_APO_CONFIG_TXT: &str = r"C:\Program Files\EqualizerAPO\config\config.txt";

/// Verifica se EqualizerAPO está instalado e se `config.txt` inclui o arquivo de EQ do ControlHub.
pub fn check_equalizer_apo_status() -> (bool, bool) {
    let apo_path = Path::new(EQUALIZER_APO_CONFIG_TXT);
    if !apo_path.is_file() {
        return (false, false);
    }
    let linked = std::fs::read_to_string(apo_path)
        .map(|txt| txt.to_ascii_lowercase().contains("controlhub_eq.txt"))
        .unwrap_or(false);
    (true, linked)
}

fn ensure_apo_config_linked(eq_path: &Path) -> bool {
    let apo_path = Path::new(EQUALIZER_APO_CONFIG_TXT);
    if !apo_path.is_file() {
        return false;
    }
    let Ok(existing) = std::fs::read_to_string(apo_path) else {
        return false;
    };
    if existing.to_ascii_lowercase().contains("controlhub_eq.txt") {
        return true;
    }
    let line = format!("\nInclude: {}\n", eq_path.display());
    std::fs::OpenOptions::new()
        .append(true)
        .open(apo_path)
        .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()))
        .is_ok()
}

/// Controlador nativo de endpoints de áudio via Windows Core Audio API + gerador de filtro APO.
pub struct CoreAudioController;

impl CoreAudioController {
    /// Lê o estado atual dos dispositivos padrão de saída (headset/caixa) e entrada (microfone).
    pub fn read_state() -> AudioDeviceState {
        let _com = ComGuard::new();
        let (out_name, master_vol, master_muted) = read_endpoint(eRender).unwrap_or((None, 100, false));
        let (in_name, mic_vol, mic_muted) = read_endpoint(eCapture).unwrap_or((None, 100, false));
        let (equalizer_apo_installed, equalizer_apo_linked) = check_equalizer_apo_status();

        AudioDeviceState {
            default_output_name: out_name,
            default_input_name: in_name,
            master_volume_pct: master_vol,
            master_muted,
            mic_volume_pct: mic_vol,
            mic_muted,
            equalizer_apo_installed,
            equalizer_apo_linked,
        }
    }

    /// Aplica volume master, volume de microfone, grava EQ 10 bandas e vincula ao EqualizerAPO se presente.
    pub fn apply(cfg: &AudioConfig, data_dir: &Path) -> Result<AudioDeviceState, String> {
        let _com = ComGuard::new();

        set_endpoint(eRender, cfg.master_volume_pct, cfg.master_muted)?;
        // Microfone pode estar desconectado em sistemas sem mic; não aborta o endpoint principal.
        let _ = set_endpoint(eCapture, cfg.mic_volume_pct, cfg.mic_muted);

        let eq_text = generate_parametric_eq_config(&cfg.eq_bands_db);
        let eq_path = data_dir.join("controlhub_eq.txt");
        if let Some(parent) = eq_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("erro ao criar pasta EQ: {e}"))?;
        }
        std::fs::write(&eq_path, eq_text).map_err(|e| format!("erro ao gravar EQ APO: {e}"))?;
        let _ = ensure_apo_config_linked(&eq_path);

        Ok(Self::read_state())
    }
}

/// Gera configuração de equalizador paramétrico 10 bandas compatível com EqualizerAPO.
pub fn generate_parametric_eq_config(bands_db: &[f32; 10]) -> String {
    let mut lines = Vec::with_capacity(12);
    lines.push("# ControlHub PC - Equalizador Parametrico 10 Bandas".to_string());
    lines.push("Preamp: 0 dB".to_string());

    for (idx, &freq) in EQ_BAND_FREQUENCIES_HZ.iter().enumerate() {
        let gain = bands_db[idx].clamp(-12.0, 12.0);
        lines.push(format!(
            "Filter {}: ON PK Fc {} Hz Gain {:.1} dB Q 1.41",
            idx + 1,
            freq,
            gain
        ));
    }

    lines.join("\n")
}

fn read_endpoint(flow: EDataFlow) -> Result<(Option<String>, u8, bool), String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("IMMDeviceEnumerator: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(flow, eConsole)
            .map_err(|e| format!("GetDefaultAudioEndpoint: {e}"))?;

        let name = device
            .OpenPropertyStore(STGM_READ)
            .ok()
            .and_then(|store| store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME).ok())
            .map(|prop| prop.to_string())
            .filter(|s| !s.is_empty());

        let endpoint_vol: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("IAudioEndpointVolume: {e}"))?;

        let scalar = endpoint_vol
            .GetMasterVolumeLevelScalar()
            .map_err(|e| format!("GetMasterVolumeLevelScalar: {e}"))?;
        let muted = endpoint_vol
            .GetMute()
            .map_err(|e| format!("GetMute: {e}"))?
            .as_bool();

        let pct = (scalar * 100.0).round().clamp(0.0, 100.0) as u8;
        Ok((name, pct, muted))
    }
}

fn set_endpoint(flow: EDataFlow, volume_pct: u8, muted: bool) -> Result<(), String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| format!("IMMDeviceEnumerator: {e}"))?;
        let device = enumerator
            .GetDefaultAudioEndpoint(flow, eConsole)
            .map_err(|e| format!("GetDefaultAudioEndpoint: {e}"))?;
        let endpoint_vol: IAudioEndpointVolume = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| format!("IAudioEndpointVolume: {e}"))?;

        let scalar = (volume_pct.min(100) as f32) / 100.0;
        endpoint_vol
            .SetMasterVolumeLevelScalar(scalar, std::ptr::null())
            .map_err(|e| format!("SetMasterVolumeLevelScalar: {e}"))?;
        endpoint_vol
            .SetMute(muted, std::ptr::null())
            .map_err(|e| format!("SetMute: {e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_clamped_10_band_parametric_eq() {
        let bands = [20.0, -25.0, 3.5, 0.0, -1.5, 2.0, 4.5, 6.0, -3.0, 1.0];
        let cfg = generate_parametric_eq_config(&bands);
        let filter_lines: Vec<&str> = cfg.lines().filter(|l| l.starts_with("Filter ")).collect();

        assert_eq!(filter_lines.len(), 10);
        assert!(filter_lines[0].contains("Fc 31 Hz Gain 12.0 dB"));
        assert!(filter_lines[1].contains("Fc 62 Hz Gain -12.0 dB"));
        assert!(filter_lines[9].contains("Fc 16000 Hz Gain 1.0 dB"));
    }
}
