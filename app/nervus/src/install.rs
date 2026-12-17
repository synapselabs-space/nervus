//! Nervus installs, updates and removes itself. `Nervus-Setup.exe` is the same program under another name.

use crate::store::Store;
use crate::system;
use crate::texts::Texts;
use crate::{data_folder, end_running, net};
use std::error::Error;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Programs, IShellLinkW, ShellLink};
use windows::Win32::UI::WindowsAndMessaging::IDOK;
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, w};

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

/// The entry in the list of apps in the Windows settings.
const ENTRY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Nervus");
const LINK: &str = "Nervus.lnk";
const NO_WINDOW: u32 = 0x0800_0000;

fn folder() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()).map(|v| PathBuf::from(v).join("Programs").join("Nervus"))
}

/// The program that is installed. An update lies beside it as `nervus.new.exe`, the version before as `nervus.old.exe`.
fn program() -> Outcome<PathBuf> {
    Ok(folder().ok_or("LOCALAPPDATA is missing")?.join("nervus.exe"))
}

/// Whether this is the installed copy. Others, for example from a build, never update themselves.
pub fn installed() -> bool {
    let (Ok(own), Ok(program)) = (std::env::current_exe(), program()) else { return false };
    own.as_os_str().eq_ignore_ascii_case(program.as_os_str())
}

/// Browsers add numbers: `Nervus-Setup (1).exe`.
pub fn is_setup(own: &Path) -> bool {
    own.file_stem().is_some_and(|name| name.to_string_lossy().to_lowercase().contains("setup"))
}

/// Installs this program for the current user and starts it.
pub fn setup() -> Outcome {
    let data = std::fs::read(std::env::current_exe()?)?;
    let program = program()?;
    let first = !program.exists();
    std::fs::create_dir_all(folder().ok_or("LOCALAPPDATA is missing")?)?;
    prepare(&data)?;
    end_running()?;
    swap()?;
    link(&system::known_folder(&FOLDERID_Programs).ok_or("no start menu")?.join(LINK), &program)?;
    // A shortcut the user deleted does not come back with the next version.
    if first && let Some(desktop) = system::known_folder(&FOLDERID_Desktop) {
        link(&desktop.join(LINK), &program)?;
    }
    enlist()?;
    let quiet = std::env::args().any(|a| a == "--tray");
    Ok(launch(quiet)?)
}

/// Puts a new program beside the installed one.
pub fn prepare(data: &[u8]) -> std::io::Result<()> {
    let folder = folder().ok_or(std::io::ErrorKind::NotFound)?;
    std::fs::write(folder.join("nervus.new.exe"), data)
}

/// Exchanges the program. Windows allows to rename one that is running, so nothing is missing at any time.
pub fn swap() -> Outcome {
    let program = program()?;
    let (new, old) = (program.with_file_name("nervus.new.exe"), program.with_file_name("nervus.old.exe"));
    if program.exists() {
        patiently(|| if old.exists() { std::fs::remove_file(&old) } else { Ok(()) })?;
        patiently(|| std::fs::rename(&program, &old))?;
    }
    if let Err(e) = patiently(|| std::fs::rename(&new, &program)) {
        let _ = std::fs::rename(&old, &program);
        return Err(e.into());
    }
    Ok(())
}

/// A program that just ended or a virus scanner may hold a file for a moment.
fn patiently(act: impl Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    for _ in 0..20 {
        if act().is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    act()
}

/// Starts the installed program. If a new one does not even start, the version before comes back.
pub fn launch(quiet: bool) -> std::io::Result<()> {
    let program = program().map_err(|e| std::io::Error::other(e.to_string()))?;
    let start = || Command::new(&program).args(quiet.then_some("--tray")).spawn().map(drop);
    start().or_else(|e| {
        std::fs::rename(program.with_file_name("nervus.old.exe"), &program).map_err(|_| e)?;
        start()
    })
}

/// Runs at every start of the installed program: removes the version before and keeps the list of apps right.
pub fn tidy() -> Outcome {
    if let Some(folder) = folder() {
        for name in ["nervus.old.exe", "nervus.new.exe"] {
            let _ = std::fs::remove_file(folder.join(name));
        }
    }
    enlist()
}

fn enlist() -> Outcome {
    let program = program()?;
    let path = program.display();
    let size = std::fs::metadata(&program)?.len() / 1024;
    let folder = program.parent().map(|p| p.display().to_string()).unwrap_or_default();
    let texts = [
        (w!("DisplayName"), "Nervus".to_string()),
        (w!("DisplayVersion"), crate::view::VERSION.into()),
        (w!("Publisher"), "Synapse Labs".into()),
        (w!("DisplayIcon"), path.to_string()),
        (w!("InstallLocation"), folder),
        (w!("URLInfoAbout"), crate::WEBSITE.into()),
        (w!("UninstallString"), format!("\"{path}\" --uninstall")),
        (w!("QuietUninstallString"), format!("\"{path}\" --uninstall --quiet")),
    ];
    for (name, text) in texts {
        let text: Vec<u16> = text.encode_utf16().chain([0]).collect();
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, ENTRY, name, REG_SZ.0, Some(text.as_ptr().cast()), text.len() as u32 * 2).ok()? };
    }
    for (name, number) in [(w!("EstimatedSize"), size as u32), (w!("NoModify"), 1), (w!("NoRepair"), 1)] {
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, ENTRY, name, REG_DWORD.0, Some((&raw const number).cast()), 4).ok()? };
    }
    Ok(())
}

fn link(place: &Path, program: &Path) -> windows::core::Result<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(program))?;
        if let Some(folder) = program.parent() {
            link.SetWorkingDirectory(&HSTRING::from(folder))?;
        }
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(place), true)
    }
}

/// Removes Nervus, and the measurements if the user wants that.
pub fn uninstall() -> Outcome {
    // A copy from somewhere else must not remove the installed one.
    if !installed() {
        return Err("this copy is not installed".into());
    }
    let quiet = std::env::args().any(|a| a == "--quiet");
    let Some(measurements) = (if quiet { Some(false) } else { ask()? }) else { return Ok(()) };
    end_running()?;
    let _ = system::set_autostart(false);
    for place in [&FOLDERID_Programs, &FOLDERID_Desktop] {
        if let Some(folder) = system::known_folder(place) {
            let _ = std::fs::remove_file(folder.join(LINK));
        }
    }
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, ENTRY);
    }
    if measurements {
        let folder = data_folder();
        for name in ["nervus.db", "nervus.db-wal", "nervus.db-shm", "nervus.db-journal", "errors.txt"] {
            let _ = std::fs::remove_file(folder.join(name));
        }
        // Only goes away if nothing else is in it.
        let _ = std::fs::remove_dir(folder);
    }
    // A program cannot delete itself, so this waits two seconds and then removes it.
    let folder = folder().ok_or("LOCALAPPDATA is missing")?;
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    Command::new(format!(r"{system}\System32\cmd.exe"))
        .raw_arg(r#"/d /c "ping -n 3 127.0.0.1 >nul & del /f /q "%NERVUS_FOLDER%\nervus*.exe" & rmdir "%NERVUS_FOLDER%"""#)
        .env("NERVUS_FOLDER", &folder)
        .current_dir(system)
        .creation_flags(NO_WINDOW)
        .spawn()?;
    Ok(())
}

/// Returns whether the measurements go too, or nothing if the user changed their mind.
fn ask() -> Outcome<Option<bool>> {
    let language = Store::open(&data_folder().join("nervus.db")).ok().and_then(|s| s.setting("language").ok().flatten());
    let t = Texts { german: language.map_or_else(net::windows_is_german, |l| l == "de") };
    let title = HSTRING::from(t.pick("Remove Nervus from this PC?", "Nervus von diesem PC entfernen?"));
    let text = HSTRING::from(t.pick("Finished PDF reports stay in your documents.", "Fertige PDF-Berichte bleiben in deinen Dokumenten."));
    let check = HSTRING::from(t.pick("Also delete my measurements and settings", "Auch meine Messwerte und Einstellungen löschen"));
    let remove = HSTRING::from(t.pick("Remove", "Entfernen"));
    let buttons = [TASKDIALOG_BUTTON { nButtonID: IDOK.0, pszButtonText: PCWSTR(remove.as_ptr()) }];
    let mut config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hInstance: unsafe { windows::Win32::System::LibraryLoader::GetModuleHandleW(None)? }.into(),
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        dwCommonButtons: TDCBF_CANCEL_BUTTON,
        pszWindowTitle: w!("Nervus"),
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        pszVerificationText: PCWSTR(check.as_ptr()),
        cButtons: 1,
        pButtons: buttons.as_ptr(),
        nDefaultButton: IDOK.0,
        ..Default::default()
    };
    // The icon of the program.
    config.Anonymous1.pszMainIcon = PCWSTR(1 as _);
    let (mut choice, mut checked) = (0, BOOL(0));
    unsafe { TaskDialogIndirect(&config, Some(&mut choice), None, Some(&mut checked))? };
    Ok((choice == IDOK.0).then_some(checked.as_bool()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setup_is_known_by_its_name() {
        assert!(is_setup(Path::new(r"C:\a\Nervus-Setup.exe")) && is_setup(Path::new("nervus-setup (2).exe")));
        assert!(!is_setup(Path::new(r"C:\Setup\nervus.exe")));
        assert!(!installed(), "the tests never run from there");
    }
}
