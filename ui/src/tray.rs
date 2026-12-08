use std::mem::size_of;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, LoadIconW, PostMessageW, PostQuitMessage,
    RegisterClassW, SetForegroundWindow, TrackPopupMenu, TranslateMessage, IDI_APPLICATION,
    MF_SEPARATOR, MF_STRING, MSG, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK, WM_NULL, WM_RBUTTONUP,
    WM_USER, WNDCLASSW,
};

const WM_TRAY_CALLBACK: u32 = WM_USER + 42;
const CMD_RESTORE: usize = 1001;
const CMD_HIDE: usize = 1002;
const CMD_PANIC: usize = 1003;
const CMD_EXIT: usize = 1004;

static TRAY_SENDER: OnceLock<Mutex<Option<mpsc::Sender<TrayCommand>>>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    RestoreWindow,
    HideWindow,
    PanicReset,
    ExitApp,
}

/// Ícone nativo na bandeja do sistema Windows via `Shell_NotifyIconW`.
pub struct SystemTray {
    rx: Mutex<mpsc::Receiver<TrayCommand>>,
    hwnd_raw: Arc<AtomicUsize>,
}

impl SystemTray {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        let slot = TRAY_SENDER.get_or_init(|| Mutex::new(None));
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(tx);
        }

        let hwnd_raw = Arc::new(AtomicUsize::new(0));
        let hwnd_clone = Arc::clone(&hwnd_raw);

        let _ = thread::Builder::new()
            .name("controlhub-tray".to_string())
            .spawn(move || unsafe {
                run_tray_loop(hwnd_clone);
            });

        Self {
            rx: Mutex::new(rx),
            hwnd_raw,
        }
    }

    pub fn poll_command(&self) -> Option<TrayCommand> {
        self.rx.lock().ok()?.try_recv().ok()
    }
}

impl Drop for SystemTray {
    fn drop(&mut self) {
        let raw = self.hwnd_raw.load(Ordering::Relaxed);
        if raw != 0 {
            unsafe {
                let hwnd = HWND(raw as *mut core::ffi::c_void);
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

unsafe fn run_tray_loop(hwnd_out: Arc<AtomicUsize>) {
    let Ok(hmod) = GetModuleHandleW(None) else {
        return;
    };
    let hinst = HINSTANCE(hmod.0);
    let class_name = w!("ControlHubTrayHiddenWindow");

    let wc = WNDCLASSW {
        lpfnWndProc: Some(tray_wnd_proc),
        hInstance: hinst,
        lpszClassName: class_name,
        ..Default::default()
    };
    let _ = RegisterClassW(&wc);

    let Ok(hwnd) = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class_name,
        w!("ControlHubTray"),
        WINDOW_STYLE(0),
        0,
        0,
        0,
        0,
        None,
        None,
        hinst,
        None,
    ) else {
        return;
    };

    hwnd_out.store(hwnd.0 as usize, Ordering::Relaxed);

    let nid = build_notify_icon(hwnd);
    let _ = Shell_NotifyIconW(NIM_ADD, &nid);

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    hwnd_out.store(0, Ordering::Relaxed);
}

unsafe fn build_notify_icon(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut tip = [0u16; 128];
    let label: Vec<u16> = "ControlHub PC".encode_utf16().collect();
    let len = label.len().min(127);
    tip[..len].copy_from_slice(&label[..len]);

    let icon = LoadIconW(None, IDI_APPLICATION).unwrap_or_default();
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: icon,
        szTip: tip,
        ..Default::default()
    }
}

fn emit_cmd(cmd: TrayCommand) {
    if let Some(slot) = TRAY_SENDER.get() {
        if let Ok(guard) = slot.lock() {
            if let Some(ref tx) = *guard {
                let _ = tx.send(cmd);
            }
        }
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY_CALLBACK => {
            let event = (lparam.0 as u32) & 0xFFFF;
            if event == WM_LBUTTONDBLCLK {
                emit_cmd(TrayCommand::RestoreWindow);
            } else if event == WM_RBUTTONUP {
                show_context_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xFFFF {
                CMD_RESTORE => emit_cmd(TrayCommand::RestoreWindow),
                CMD_HIDE => emit_cmd(TrayCommand::HideWindow),
                CMD_PANIC => emit_cmd(TrayCommand::PanicReset),
                CMD_EXIT => emit_cmd(TrayCommand::ExitApp),
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn show_context_menu(hwnd: HWND) {
    let Ok(menu) = CreatePopupMenu() else {
        return;
    };
    let _ = AppendMenuW(menu, MF_STRING, CMD_RESTORE, PCWSTR(w!("Abrir / Restaurar ControlHub").as_ptr()));
    let _ = AppendMenuW(menu, MF_STRING, CMD_HIDE, PCWSTR(w!("Minimizar na Bandeja").as_ptr()));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, CMD_PANIC, PCWSTR(w!("Reset Stock (Panico)").as_ptr()));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, PCWSTR(w!("Sair").as_ptr()));

    let mut pt = POINT::default();
    if GetCursorPos(&mut pt).is_ok() {
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(
            menu,
            TPM_BOTTOMALIGN | TPM_LEFTALIGN | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    }
    let _ = DestroyMenu(menu);
}
