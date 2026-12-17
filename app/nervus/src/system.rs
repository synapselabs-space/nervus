//! Small questions to Windows: which program is in front, which key is that, start with Windows.

use crate::texts::Texts;
use std::path::PathBuf;
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HWND};
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyNameTextW, VIRTUAL_KEY};
use windows::Win32::UI::Input::*;
use windows::Win32::UI::Shell::{FOLDERID_Documents, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetShellWindow, GetWindowThreadProcessId, RI_KEY_BREAK, RI_KEY_E0, SW_SHOWNORMAL};
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR, Result, w};

use std::collections::HashMap;

/// Parts of Windows itself that are in front while nobody uses a program.
const SHELL: [&str; 6] = ["lockapp", "logonui", "dwm", "searchhost", "startmenuexperiencehost", "shellexperiencehost"];

/// Full path of the program in the foreground.
pub fn foreground() -> Option<String> {
    unsafe {
        let window = GetForegroundWindow();
        let mut pid = 0;
        GetWindowThreadProcessId(window, Some(&mut pid));
        if window.is_invalid() || pid == 0 {
            return None;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut name = [0u16; 1024];
        let mut length = name.len() as u32;
        let found = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut length);
        let _ = CloseHandle(process);
        found.ok()?;
        let path = String::from_utf16_lossy(&name[..length as usize]);
        let program = program_name(&path).to_lowercase();
        let desktop = program == "explorer" && window == GetShellWindow();
        (!desktop && !SHELL.contains(&program.as_str())).then_some(path)
    }
}

pub fn program_name(path: &str) -> &str {
    let file = path.rsplit('\\').next().unwrap_or(path);
    match file.len().checked_sub(4).and_then(|end| file.split_at_checked(end)) {
        Some((name, end)) if end.eq_ignore_ascii_case(".exe") => name,
        _ => file,
    }
}

/// Opens a web page, a folder, a file or a page of the Windows settings.
pub fn open(target: &str) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), None, None, SW_SHOWNORMAL) };
}

pub fn documents() -> Option<PathBuf> {
    known_folder(&FOLDERID_Documents)
}

/// A folder of the user, wherever it was moved to.
pub fn known_folder(which: &GUID) -> Option<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(which, KF_FLAG_DEFAULT, None).ok()?;
        let text = path.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(path.0.cast()));
        text.map(PathBuf::from)
    }
}

// ---- Start with Windows -------------------------------------------------------------------------

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const APPROVED: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
const NAME: PCWSTR = w!("Nervus");

pub fn autostart() -> bool {
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, None, None) != ERROR_SUCCESS {
            return false;
        }
        // The Task Manager has a switch of its own. An odd first byte means it is off.
        let mut state = [0u8; 12];
        let mut size = state.len() as u32;
        let read = RegGetValueW(HKEY_CURRENT_USER, APPROVED, NAME, RRF_RT_REG_BINARY, None, Some(state.as_mut_ptr().cast()), Some(&mut size));
        read != ERROR_SUCCESS || state[0] & 1 == 0
    }
}

pub fn set_autostart(on: bool) -> std::result::Result<(), Box<dyn std::error::Error>> {
    unsafe {
        if on {
            let command: Vec<u16> = format!("\"{}\" --tray", std::env::current_exe()?.display()).encode_utf16().chain([0]).collect();
            RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(command.as_ptr().cast()), command.len() as u32 * 2).ok()?;
            // Forget an earlier "off" from the Task Manager, otherwise the switch would do nothing.
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, APPROVED, NAME);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME).ok()?;
        }
    }
    Ok(())
}

// ---- Keys and mouse -----------------------------------------------------------------------------

/// The label of a key. Windows only knows its own language, so keys with a word on them are named here.
/// Letters and signs depend on the keyboard and come from Windows.
pub fn key_name(code: u16, t: Texts) -> String {
    let word = match code {
        0x01 => t.pick("Esc", "Esc"),
        0x0E => t.pick("Backspace", "Rücktaste"),
        0x0F => t.pick("Tab", "Tab"),
        0x1C => t.pick("Enter", "Eingabe"),
        0x1D => t.pick("Ctrl", "Strg"),
        0x2A => t.pick("Shift", "Umschalt"),
        0x36 => t.pick("Right Shift", "Umschalt rechts"),
        0x38 => t.pick("Alt", "Alt"),
        0x39 => t.pick("Space", "Leertaste"),
        0x3A => t.pick("Caps Lock", "Feststelltaste"),
        0x9C => t.pick("Num Enter", "Num Eingabe"),
        0x9D => t.pick("Right Ctrl", "Strg rechts"),
        0xB7 => t.pick("Print Screen", "Druck"),
        0xB8 => t.pick("Alt Gr", "Alt Gr"),
        0xC7 => t.pick("Home", "Pos1"),
        0xC8 => t.pick("Up", "Pfeil hoch"),
        0xC9 => t.pick("Page Up", "Bild hoch"),
        0xCB => t.pick("Left", "Pfeil links"),
        0xCD => t.pick("Right", "Pfeil rechts"),
        0xCF => t.pick("End", "Ende"),
        0xD0 => t.pick("Down", "Pfeil runter"),
        0xD1 => t.pick("Page Down", "Bild runter"),
        0xD2 => t.pick("Insert", "Einfg"),
        0xD3 => t.pick("Delete", "Entf"),
        0xDB => t.pick("Windows", "Windows"),
        0xDC => t.pick("Right Windows", "Windows rechts"),
        0xDD => t.pick("Menu", "Menü"),
        _ => "",
    };
    if !word.is_empty() {
        return word.into();
    }
    let place = i32::from(code & 127) << 16 | i32::from(code >> 7) << 24;
    let mut name = [0u16; 64];
    match unsafe { GetKeyNameTextW(place, &mut name) } {
        n if n > 0 => String::from_utf16_lossy(&name[..n as usize]),
        _ => format!("#{code}"),
    }
}

/// What was pressed since the last time it was collected. Only sums.
#[derive(Default)]
pub struct Counts {
    pub keys: HashMap<u16, u64>,
    pub clicks: [u64; 5],
    pub travel: f64,
}

/// Counts input of keyboard and mouse. Windows only reports it while the switches are on.
#[derive(Default)]
pub struct Input {
    keyboard: bool,
    mouse: bool,
    counts: Counts,
    /// Keys that are held down, with the time of their last repetition.
    held: HashMap<u16, f64>,
}

impl Input {
    /// Registers or releases the devices, so nothing arrives for a switch that is off.
    pub fn listen(&mut self, window: HWND, keyboard: bool, mouse: bool) -> Result<()> {
        for (now, want, usage) in [(&mut self.keyboard, keyboard, 6), (&mut self.mouse, mouse, 2)] {
            if *now != want {
                let device = RAWINPUTDEVICE {
                    usUsagePage: 1,
                    usUsage: usage,
                    dwFlags: if want { RIDEV_INPUTSINK } else { RIDEV_REMOVE },
                    hwndTarget: if want { window } else { HWND::default() },
                };
                unsafe { RegisterRawInputDevices(&[device], size_of::<RAWINPUTDEVICE>() as u32)? };
                *now = want;
            }
        }
        self.held.clear();
        Ok(())
    }

    pub fn take(&mut self) -> Counts {
        std::mem::take(&mut self.counts)
    }

    pub fn message(&mut self, handle: isize, now: f64) {
        let mut raw = RAWINPUT::default();
        let mut size = size_of::<RAWINPUT>() as u32;
        let read = unsafe { GetRawInputData(HRAWINPUT(handle as _), RID_INPUT, Some((&raw mut raw).cast()), &mut size, size_of::<RAWINPUTHEADER>() as u32) };
        if read == u32::MAX || read == 0 {
            return;
        }
        if raw.header.dwType == RIM_TYPEMOUSE.0 && self.mouse {
            let m = unsafe { raw.data.mouse };
            self.moved(unsafe { m.Anonymous.Anonymous.usButtonFlags }, m.usFlags.0, m.lLastX, m.lLastY);
        } else if raw.header.dwType == RIM_TYPEKEYBOARD.0 && self.keyboard {
            let k = unsafe { raw.data.keyboard };
            self.pressed(k.MakeCode, k.Flags, VIRTUAL_KEY(k.VKey), now);
        }
    }

    fn moved(&mut self, buttons: u16, flags: u16, x: i32, y: i32) {
        for (i, n) in self.counts.clicks.iter_mut().enumerate() {
            *n += u64::from(buttons >> (2 * i) & 1);
        }
        // Touch screens and remote sessions send places instead of distances.
        if flags & 1 == 0 {
            self.counts.travel += f64::from(x).hypot(f64::from(y));
        }
    }

    fn pressed(&mut self, scan: u16, flags: u16, key: VIRTUAL_KEY, now: f64) {
        if scan == 0 || scan >= 128 || key.0 == 255 {
            return;
        }
        let code = scan + if u32::from(flags) & RI_KEY_E0 != 0 { 128 } else { 0 };
        if u32::from(flags) & RI_KEY_BREAK != 0 {
            self.held.remove(&code);
            return;
        }
        // A held key repeats quickly and counts once. The release can get lost, for example when the
        // screen is locked, then the next press comes much later than a repetition.
        if self.held.insert(code, now).is_none_or(|last| now - last > 1.5) {
            *self.counts.keys.entry(code).or_default() += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_counts_once() {
        let mut input = Input::default();
        let key = VIRTUAL_KEY(65);
        for at in [0.0, 0.5, 0.53, 0.56] {
            input.pressed(30, 0, key, at);
        }
        input.pressed(30, 1, key, 0.6);
        input.pressed(30, 0, key, 0.7);
        // The release got lost.
        input.pressed(30, 0, key, 60.0);
        input.pressed(28, 2, key, 61.0);
        input.pressed(0, 0, key, 62.0);
        let counts = input.take();
        assert_eq!((counts.keys[&30], counts.keys[&156], counts.keys.len()), (3, 1, 2));
        assert!(input.take().keys.is_empty());
    }

    #[test]
    fn only_presses_and_distances_count() {
        let mut input = Input::default();
        input.moved(0b01, 0, 3, 4);
        input.moved(0b10, 0, 0, 0);
        input.moved(0b0100, 1, 900, 900);
        input.moved(0x0400, 0, 0, 0);
        let counts = input.take();
        assert_eq!((counts.clicks, counts.travel), ([1, 1, 0, 0, 0], 5.0));
    }

    #[test]
    fn programs_lose_their_folder() {
        assert_eq!(program_name(r"C:\a\Game.EXE"), "Game");
        assert_eq!(program_name("ü"), "ü");
        assert!(!key_name(30, Texts { german: true }).is_empty());
        assert_eq!([false, true].map(|german| key_name(0x39, Texts { german })), ["Space", "Leertaste"]);
    }
}
