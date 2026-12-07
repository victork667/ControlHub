use std::path::Path;
use std::time::{Duration, Instant};

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_MENU, VK_R, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

const DEBOUNCE_DURATION: Duration = Duration::from_millis(1500);

/// Monitora o executável em foco no Windows com debounce de 1.500 ms (`RN-05`).
#[derive(Default)]
pub struct ActiveWindowWatcher {
    candidate_exe: Option<String>,
    candidate_since: Option<Instant>,
    last_dispatched_exe: Option<String>,
}

impl ActiveWindowWatcher {
    /// Atualiza a máquina de estado com o executável atual em foco e retorna `Some(exe)`
    /// somente quando o foco permanecer estável por >= 1.500 ms (`TEST-14`).
    pub fn evaluate(&mut self, current_exe: Option<String>, now: Instant) -> Option<String> {
        let exe = current_exe?;
        if self.candidate_exe.as_deref() != Some(exe.as_str()) {
            self.candidate_exe = Some(exe);
            self.candidate_since = Some(now);
            return None;
        }

        let since = self.candidate_since?;
        if now.duration_since(since) >= DEBOUNCE_DURATION
            && self.last_dispatched_exe.as_deref() != Some(exe.as_str())
        {
            self.last_dispatched_exe = Some(exe.clone());
            return Some(exe);
        }
        None
    }

    /// Consulta a janela em primeiro plano no Windows e retorna o nome do `.exe`.
    pub fn poll_foreground(&mut self) -> Option<String> {
        let exe = foreground_executable_name();
        self.evaluate(exe, Instant::now())
    }
}

/// Verifica se o atalho global de pânico `Ctrl + Shift + Alt + R` está pressionado.
pub fn is_panic_hotkey_pressed() -> bool {
    unsafe {
        let ctrl = (GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
        let shift = (GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
        let alt = (GetAsyncKeyState(VK_MENU.0 as i32) as u16 & 0x8000) != 0;
        let r_key = (GetAsyncKeyState(VK_R.0 as i32) as u16 & 0x8000) != 0;
        ctrl && shift && alt && r_key
    }
}

fn foreground_executable_name() -> Option<String> {
    unsafe {
        let hwnd: HWND = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }

        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(handle);

        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&full)
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_ascii_lowercase())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debounces_rapid_alt_tab_switches() {
        let mut watcher = ActiveWindowWatcher::default();
        let t0 = Instant::now();

        assert_eq!(watcher.evaluate(Some("cs2.exe".to_string()), t0), None);
        assert_eq!(
            watcher.evaluate(Some("cs2.exe".to_string()), t0 + Duration::from_millis(800)),
            None
        );
        // Troca antes de 1.5s cancela candidato anterior
        assert_eq!(
            watcher.evaluate(Some("discord.exe".to_string()), t0 + Duration::from_millis(900)),
            None
        );
        assert_eq!(
            watcher.evaluate(Some("discord.exe".to_string()), t0 + Duration::from_millis(2500)),
            Some("discord.exe".to_string())
        );
        // Não dispara repetidamente para o mesmo app
        assert_eq!(
            watcher.evaluate(Some("discord.exe".to_string()), t0 + Duration::from_millis(4000)),
            None
        );
    }
}
