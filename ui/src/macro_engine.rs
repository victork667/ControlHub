use std::collections::HashSet;

use shared_types::{MacroDefinition, MacroStep};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    VIRTUAL_KEY, VK_0, VK_1, VK_2, VK_3, VK_4, VK_5, VK_6, VK_7, VK_8, VK_9, VK_A, VK_B, VK_C,
    VK_CONTROL, VK_D, VK_E, VK_ESCAPE, VK_F, VK_F1, VK_F10, VK_F11, VK_F12, VK_F2, VK_F3, VK_F4,
    VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_G, VK_H, VK_I, VK_J, VK_K, VK_L, VK_M, VK_MENU, VK_N,
    VK_O, VK_P, VK_Q, VK_R, VK_RETURN, VK_S, VK_SHIFT, VK_SPACE, VK_T, VK_TAB, VK_U, VK_V, VK_W,
    VK_X, VK_Y, VK_Z,
};

#[derive(Default)]
pub struct MacroRuntime {
    pressed_triggers: HashSet<u16>,
}

impl MacroRuntime {
    /// Detecta borda de subida de teclas gatilho e dispara macros via `SendInput`.
    pub fn poll_and_execute(&mut self, macros: &[MacroDefinition]) {
        for m in macros {
            let Some(vk) = parse_virtual_key(&m.trigger_key) else {
                continue;
            };
            let is_down = unsafe { (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0 };
            if is_down {
                if self.pressed_triggers.insert(vk.0) {
                    let steps = m.steps.clone();
                    std::thread::spawn(move || execute_steps(&steps));
                }
            } else {
                self.pressed_triggers.remove(&vk.0);
            }
        }
    }
}

/// Executa uma sequência de passos de macro no Windows usando `SendInput`.
pub fn execute_steps(steps: &[MacroStep]) {
    for step in steps {
        let Some(vk) = parse_virtual_key(&step.key) else {
            continue;
        };
        let down = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    ..Default::default()
                },
            },
        };
        let up = INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        };
        unsafe {
            let _ = SendInput(&[down], std::mem::size_of::<INPUT>() as i32);
            std::thread::sleep(std::time::Duration::from_millis(
                step.delay_ms.max(10) as u64,
            ));
            let _ = SendInput(&[up], std::mem::size_of::<INPUT>() as i32);
        }
    }
}

pub fn parse_virtual_key(name: &str) -> Option<VIRTUAL_KEY> {
    match name.trim().to_ascii_uppercase().as_str() {
        "A" => Some(VK_A),
        "B" => Some(VK_B),
        "C" => Some(VK_C),
        "D" => Some(VK_D),
        "E" => Some(VK_E),
        "F" => Some(VK_F),
        "G" => Some(VK_G),
        "H" => Some(VK_H),
        "I" => Some(VK_I),
        "J" => Some(VK_J),
        "K" => Some(VK_K),
        "L" => Some(VK_L),
        "M" => Some(VK_M),
        "N" => Some(VK_N),
        "O" => Some(VK_O),
        "P" => Some(VK_P),
        "Q" => Some(VK_Q),
        "R" => Some(VK_R),
        "S" => Some(VK_S),
        "T" => Some(VK_T),
        "U" => Some(VK_U),
        "V" => Some(VK_V),
        "W" => Some(VK_W),
        "X" => Some(VK_X),
        "Y" => Some(VK_Y),
        "Z" => Some(VK_Z),
        "0" => Some(VK_0),
        "1" => Some(VK_1),
        "2" => Some(VK_2),
        "3" => Some(VK_3),
        "4" => Some(VK_4),
        "5" => Some(VK_5),
        "6" => Some(VK_6),
        "7" => Some(VK_7),
        "8" => Some(VK_8),
        "9" => Some(VK_9),
        "F1" => Some(VK_F1),
        "F2" => Some(VK_F2),
        "F3" => Some(VK_F3),
        "F4" => Some(VK_F4),
        "F5" => Some(VK_F5),
        "F6" => Some(VK_F6),
        "F7" => Some(VK_F7),
        "F8" => Some(VK_F8),
        "F9" => Some(VK_F9),
        "F10" => Some(VK_F10),
        "F11" => Some(VK_F11),
        "F12" => Some(VK_F12),
        "CTRL" => Some(VK_CONTROL),
        "SHIFT" => Some(VK_SHIFT),
        "ALT" => Some(VK_MENU),
        "ENTER" => Some(VK_RETURN),
        "SPACE" => Some(VK_SPACE),
        "ESC" => Some(VK_ESCAPE),
        "TAB" => Some(VK_TAB),
        _ => None,
    }
}
