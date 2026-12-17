#![cfg_attr(not(test), windows_subsystem = "windows")]

mod discord;
mod gfx;
mod install;
mod motion;
mod net;
mod report;
mod speed;
mod splash;
mod state;
mod store;
mod system;
mod texts;
mod update;
mod view;
mod waves;

use gfx::Gfx;
use state::{Nervus, Notice, Snapshot, lock, report};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;
use store::Store;
use system::Input;
use view::{Page, Pdf, View, Wish};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{BeginPaint, ClientToScreen, EndPaint, GetDC, InvalidateRect, PAINTSTRUCT, ReleaseDC};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateMutexW, CreateWaitableTimerExW, SetWaitableTimer, TIMER_ALL_ACCESS, WaitForSingleObject};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, Result, w};

const WEBSITE: &str = "https://synapselabs.studio";
const HIDDEN_CLASS: PCWSTR = w!("NervusCore");
const WINDOW_CLASS: PCWSTR = w!("NervusWindow");
/// Another start of Nervus asks this one to show its window.
const WM_SHOW: u32 = WM_APP + 1;
/// A round of measurements is done. `lparam` carries a boxed list of notices.
const WM_ROUND: u32 = WM_APP + 2;
const WM_TRAY: u32 = WM_APP + 3;
/// The report for the provider is done, `wparam` is its `Pdf` state.
const WM_REPORT: u32 = WM_APP + 4;
/// The speed test made progress.
const WM_SPEED: u32 = WM_APP + 5;
/// `nervus.exe --quit` asks the running one to end, for example before an update.
const WM_LEAVE: u32 = WM_APP + 6;
/// The search for a new version is over.
const WM_UPDATE: u32 = WM_APP + 7;
/// Timer of the window for pages that count seconds.
const SECONDS: usize = 1;
/// Milliseconds between two pictures while something moves.
const FRAME: i32 = 16;

static NERVUS: OnceLock<Mutex<Nervus>> = OnceLock::new();

struct Window {
    handle: HWND,
    gfx: Gfx,
    view: View,
    now: Snapshot,
    last_frame: Instant,
    /// Something lies on top of the whole window, so the waves rest.
    covered: bool,
    last_look: Instant,
    tracking: bool,
}

struct App {
    hidden: HWND,
    window: Option<Window>,
    input: Input,
    taskbar_created: u32,
    /// Start again after the end, with or without the window.
    restart: Option<Restart>,
}

#[derive(Clone, Copy, PartialEq)]
enum Restart {
    Window,
    Tray,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Windows may call back while the app is already borrowed, such a nested message is left alone.
fn with<T>(act: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|app| app.try_borrow_mut().ok()?.as_mut().map(act))
}

fn with_window<T>(act: impl FnOnce(&mut Window) -> T) -> Option<T> {
    with(|app| app.window.as_mut().map(act)).flatten()
}

fn nervus() -> &'static Mutex<Nervus> {
    NERVUS.get().expect("set before the first window")
}

fn low(value: isize) -> i32 {
    i32::from(value as i16)
}

fn high(value: isize) -> i32 {
    i32::from((value >> 16) as i16)
}

// ---- Tray ---------------------------------------------------------------------------------------

fn tray_icon(hidden: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: hidden, uID: 1, uCallbackMessage: WM_TRAY, ..Default::default() }
}

/// Copies a text into a fixed field, always with a zero at the end.
fn put(field: &mut [u16], text: &str) {
    let room = field.len() - 1;
    let mut end = 0;
    for (place, unit) in field[..room].iter_mut().zip(text.encode_utf16()) {
        *place = unit;
        end += 1;
    }
    field[end] = 0;
}

fn show_tray(hidden: HWND) {
    let mut data = tray_icon(hidden);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    put(&mut data.szTip, &lock(nervus()).tooltip());
    unsafe {
        data.hIcon = GetModuleHandleW(None).and_then(|m| LoadIconW(Some(m.into()), PCWSTR(1 as _))).unwrap_or_default();
        if !Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
        }
    }
}

fn notify(hidden: HWND, kind: NOTIFY_ICON_INFOTIP_FLAGS, title: &str, text: &str) {
    let mut data = tray_icon(hidden);
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = kind;
    put(&mut data.szInfoTitle, title);
    put(&mut data.szInfo, text);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
    }
}

fn tray_menu(hidden: HWND) {
    let (t, paused) = {
        let nervus = lock(nervus());
        (nervus.texts(), nervus.paused())
    };
    let pause = if paused { t.pick("Resume", "Fortsetzen") } else { t.pick("Pause", "Pausieren") };
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        for (id, label) in [(1, t.pick("Open", "Öffnen")), (4, t.pick("Settings", "Einstellungen")), (2, pause), (3, t.pick("Quit", "Beenden"))] {
            let _ = AppendMenuW(menu, MF_STRING, id, &HSTRING::from(label));
        }
        let mut at = POINT::default();
        let _ = GetCursorPos(&mut at);
        // Without this the menu stays open when the user clicks somewhere else.
        let _ = SetForegroundWindow(hidden);
        let choice = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, None, hidden, None);
        let _ = DestroyMenu(menu);
        match choice.0 {
            1 => open_window(),
            2 => {
                lock(nervus()).toggle_pause();
                listen();
                refresh();
            }
            4 => {
                open_window();
                with_window(|w| w.view.show(&mut w.gfx, Page::Settings));
            }
            3 => PostQuitMessage(0),
            _ => {}
        }
    }
}

// ---- Window -------------------------------------------------------------------------------------

fn open_window() {
    if let Some(Some(handle)) = with(|app| app.window.as_ref().map(|w| w.handle)) {
        unsafe {
            if IsIconic(handle).as_bool() {
                let _ = ShowWindow(handle, SW_RESTORE);
            }
            let _ = SetForegroundWindow(handle);
        }
        return;
    }
    if let Err(e) = create_window() {
        report("opening the window", e);
    }
}

fn create_window() -> Result<()> {
    unsafe {
        let module = GetModuleHandleW(None)?;
        let dpi = GetDpiForSystem();
        let scale = dpi as f32 / 96.0;
        let mut screen = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut screen).cast()), Default::default())?;
        let now = lock(nervus()).snapshot();
        let (wide, high, maximised) = now.options.window.unwrap_or((1172, 708, false));
        let mut frame = RECT { left: 0, top: 0, right: (wide as f32 * scale) as i32, bottom: (high as f32 * scale) as i32 };
        AdjustWindowRectExForDpi(&mut frame, WS_OVERLAPPEDWINDOW, false, Default::default(), dpi)?;
        let width = (frame.right - frame.left).min(screen.right - screen.left);
        let height = (frame.bottom - frame.top).min(screen.bottom - screen.top);
        let (x, y) = ((screen.left + screen.right - width) / 2, (screen.top + screen.bottom - height) / 2);
        let handle = CreateWindowExW(Default::default(), WINDOW_CLASS, w!("Nervus"), WS_OVERLAPPEDWINDOW, x, y, width, height, None, None, Some(module.into()), None)?;
        let dark = BOOL(1);
        let _ = DwmSetWindowAttribute(handle, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), size_of::<BOOL>() as u32);

        let mut client = RECT::default();
        GetClientRect(handle, &mut client)?;
        let mut animations = BOOL(1);
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut animations).cast()), Default::default());
        let gfx = match Gfx::new(client.right, client.bottom, GetDpiForWindow(handle) as f32 / 96.0) {
            Ok(gfx) => gfx,
            Err(e) => {
                let _ = DestroyWindow(handle);
                return Err(e);
            }
        };
        let view = View::new(!animations.as_bool(), true, &now);
        let mut window = Window { handle, gfx, view, now, last_frame: Instant::now(), covered: false, last_look: Instant::now(), tracking: false };
        // The first picture is ready before the window appears, so it never flashes white.
        window.view.frame(&mut window.gfx, &window.now, 0.0);
        with(|app| app.window = Some(window));
        let _ = ShowWindow(handle, if maximised { SW_SHOWMAXIMIZED } else { SW_SHOW });
        SetTimer(Some(handle), SECONDS, 1000, None);
        let _ = SetForegroundWindow(handle);
    }
    Ok(())
}

/// Brings tray and window up to date.
fn refresh() {
    let Some(hidden) = with(|app| app.hidden) else { return };
    show_tray(hidden);
    with_window(|w| {
        let new = lock(nervus()).snapshot();
        let old = std::mem::replace(&mut w.now, new);
        w.view.update(&mut w.gfx, &old, &w.now);
        w.covered = false;
    });
}

fn grant(wish: Wish) {
    let saved = match wish {
        Wish::Website => return system::open(WEBSITE),
        Wish::NoticeSettings => return system::open("ms-settings:notifications"),
        Wish::Folder => return system::open(&data_folder().to_string_lossy()),
        Wish::TestNotice => {
            let t = lock(nervus()).texts();
            let text = t.pick("Notifications work. This is what a warning looks like.", "Benachrichtigungen funktionieren. So sieht eine Warnung aus.");
            if let Some(hidden) = with(|app| app.hidden) {
                notify(hidden, NIIF_INFO, "Nervus", text);
            }
            true
        }
        Wish::Speed => {
            test_speed();
            true
        }
        Wish::Update => {
            look_for_update();
            true
        }
        Wish::Restart => {
            restart(Restart::Window);
            true
        }
        Wish::Report(period) => {
            write_report(period);
            true
        }
        Wish::Pause => {
            lock(nervus()).toggle_pause();
            true
        }
        Wish::Language(german) => lock(nervus()).set_language(german),
        Wish::Limits(limits) => lock(nervus()).set_limits(limits),
        Wish::Autostart(on) => system::set_autostart(on).inspect_err(|e| report("start with Windows", e)).is_ok(),
        Wish::Options(change) => {
            let mut nervus = lock(nervus());
            let mut options = nervus.options().clone();
            change(&mut options);
            nervus.set_options(options)
        }
    };
    with_window(|w| w.view.failed = !saved);
    listen();
    discord::sync(nervus());
    refresh();
}

/// Counts keys and clicks only while that is switched on and nothing is paused.
fn listen() {
    let (keys, mouse) = {
        let nervus = lock(nervus());
        let o = nervus.options();
        (o.keys && !nervus.paused(), o.mouse && !nervus.paused())
    };
    count_input();
    if let Some(Err(e)) = with(|app| app.input.listen(app.hidden, keys, mouse)) {
        report("listening to the input", e);
    }
}

/// Hands over what was pressed since the last time.
fn count_input() {
    if let Some(counts) = with(|app| app.input.take()) {
        lock(nervus()).count(counts);
    }
}

/// Fills the line on a thread of its own and shows how far it is.
fn test_speed() {
    let Some(hidden) = with(|app| app.hidden.0 as isize) else { return };
    let Some((link, at)) = lock(nervus()).start_speed() else { return };
    let tell = move || {
        let _ = unsafe { PostMessageW(Some(HWND(hidden as _)), WM_SPEED, WPARAM(0), LPARAM(0)) };
    };
    let started = std::thread::Builder::new().name("speed".into()).spawn(move || {
        let done = speed::run(link, at, |live| {
            lock(nervus()).show_speed(live);
            tell();
        });
        lock(nervus()).end_speed(done);
        tell();
    });
    if let Err(e) = started {
        report("starting the speed test", e);
        lock(nervus()).end_speed(speed::Live { stage: speed::Stage::Failed, ..Default::default() });
    }
}

/// Looks for a new version on a thread of its own.
fn look_for_update() {
    let Some(hidden) = with(|app| app.hidden.0 as isize) else { return };
    if !lock(nervus()).start_update() {
        return;
    }
    // A copy from a build must not replace the installed one.
    if !install::installed() {
        return lock(nervus()).end_update(update::Update::Failed);
    }
    let started = std::thread::Builder::new().name("update".into()).spawn(move || {
        let found = update::look();
        lock(nervus()).end_update(found);
        let _ = unsafe { PostMessageW(Some(HWND(hidden as _)), WM_UPDATE, WPARAM(0), LPARAM(0)) };
    });
    if let Err(e) = started {
        report("looking for updates", e);
        lock(nervus()).end_update(update::Update::Failed);
    }
}

/// Exchanges the program and starts the new one as soon as this one has saved everything.
fn restart(how: Restart) {
    match install::swap() {
        Ok(()) => {
            with(|app| app.restart = Some(how));
            unsafe { PostQuitMessage(0) };
        }
        Err(e) => {
            report("installing the update", e);
            lock(nervus()).end_update(update::Update::Failed);
        }
    }
}

/// Runs after every round: new versions arrive by themselves and start while the window is closed.
fn keep_up_to_date() {
    if !install::installed() {
        return;
    }
    let (due, may_restart) = {
        let nervus = lock(nervus());
        (nervus.update_due(), nervus.may_restart())
    };
    if due {
        look_for_update();
    }
    if may_restart && with(|app| app.window.is_none() && app.restart.is_none()).unwrap_or(false) {
        restart(Restart::Tray);
    }
}

/// Writes the PDF beside everything else, a year of data takes a moment.
fn write_report(period: usize) {
    let Some(hidden) = with(|app| app.hidden.0 as isize) else { return };
    let (range, open, t) = {
        let mut nervus = lock(nervus());
        nervus.save();
        (nervus.range(period), nervus.open_outage(), nervus.texts())
    };
    let work = move || -> std::result::Result<Pdf, Box<dyn std::error::Error>> {
        let mut data = report::Data::read(&Store::open(&data_folder().join("nervus.db"))?, &range.0, &range.1)?;
        data.outages.extend(open);
        let Some(pdf) = report::pdf(&data, t) else { return Ok(Pdf::Empty) };
        let folder = system::documents().unwrap_or_else(data_folder).join("Nervus");
        std::fs::create_dir_all(&folder)?;
        let file = folder.join(format!("Nervus-{}-{}.pdf", t.pick("Report", "Bericht"), chrono::Local::now().format("%Y-%m-%d-%H%M%S")));
        std::fs::write(&file, pdf)?;
        system::open(&file.to_string_lossy());
        Ok(Pdf::Done)
    };
    let started = std::thread::Builder::new().name("report".into()).spawn(move || {
        let state = work().unwrap_or_else(|e| {
            report("writing the report", e);
            Pdf::Failed
        });
        let _ = unsafe { PostMessageW(Some(HWND(hidden as _)), WM_REPORT, WPARAM(state as usize), LPARAM(0)) };
    });
    if let Err(e) = started {
        report("writing the report", e);
        with_window(|w| w.view.pdf = Pdf::Failed);
    }
}

impl Window {
    fn place(&self, lparam: LPARAM) -> (f32, f32) {
        (low(lparam.0) as f32 / self.gfx.scale, high(lparam.0) as f32 / self.gfx.scale)
    }

    fn wants_frames(&mut self) -> bool {
        if unsafe { IsIconic(self.handle) }.as_bool() || !self.view.moves(&self.now) {
            return false;
        }
        if self.view.only_waves() {
            if self.last_look.elapsed().as_millis() > 300 {
                self.last_look = Instant::now();
                self.covered = !self.in_sight();
            }
            return !self.covered;
        }
        true
    }

    /// Whether at least a part of the waves can be seen.
    fn in_sight(&self) -> bool {
        let area = self.gfx.whole();
        [(0.4, 0.2), (0.7, 0.25), (0.95, 0.35)].into_iter().any(|(x, y)| unsafe {
            let mut at = POINT { x: (area.right as f32 * x) as i32, y: (area.bottom as f32 * y) as i32 };
            let _ = ClientToScreen(self.handle, &mut at);
            WindowFromPoint(at) == self.handle
        })
    }

    fn frame(&mut self) {
        // After a rest the movement goes on where it stopped.
        let seconds = self.last_frame.elapsed().as_secs_f32().min(0.05);
        self.last_frame = Instant::now();
        let area = self.view.frame(&mut self.gfx, &self.now, seconds);
        unsafe {
            let dc = GetDC(Some(self.handle));
            self.gfx.show(dc, area);
            ReleaseDC(Some(self.handle), dc);
        }
    }
}

unsafe extern "system" fn window_proc(handle: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(handle, &mut paint);
                with_window(|w| {
                    if w.view.stale() {
                        w.frame();
                    }
                    w.gfx.show(dc, w.gfx.whole());
                });
                let _ = EndPaint(handle, &paint);
                return LRESULT(0);
            }
            WM_SIZE if wparam.0 as u32 != SIZE_MINIMIZED => {
                with_window(|w| {
                    if let Err(e) = w.gfx.resize(low(lparam.0), high(lparam.0), GetDpiForWindow(handle) as f32 / 96.0) {
                        report("resizing", e);
                    }
                    w.view.redraw();
                });
                let _ = InvalidateRect(Some(handle), None, false);
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let r = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(handle, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                return LRESULT(0);
            }
            WM_GETMINMAXINFO => {
                let dpi = GetDpiForWindow(handle);
                let mut frame = RECT { left: 0, top: 0, right: 480 * dpi as i32 / 96, bottom: 620 * dpi as i32 / 96 };
                let _ = AdjustWindowRectExForDpi(&mut frame, WS_OVERLAPPEDWINDOW, false, Default::default(), dpi);
                (*(lparam.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: frame.right - frame.left, y: frame.bottom - frame.top };
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                with_window(|w| {
                    let place = w.place(lparam);
                    w.view.mouse_move(Some(place));
                    if !w.tracking {
                        let mut track = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: handle, dwHoverTime: 0 };
                        w.tracking = TrackMouseEvent(&mut track).is_ok();
                    }
                });
                return LRESULT(0);
            }
            WM_MOUSELEAVE => {
                with_window(|w| {
                    w.tracking = false;
                    w.view.mouse_move(None);
                });
                return LRESULT(0);
            }
            WM_SETCURSOR if lparam.0 as u32 & 0xFFFF == HTCLIENT => {
                let hand = with_window(|w| w.view.over_something()).unwrap_or(false);
                SetCursor(LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }).ok());
                return LRESULT(1);
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetCapture(handle);
                let wishes = with_window(|w| {
                    let place = w.place(lparam);
                    w.view.press(&mut w.gfx, place, &w.now)
                });
                wishes.into_iter().flatten().for_each(grant);
                return LRESULT(0);
            }
            WM_LBUTTONUP => {
                // The release of the mouse arrives as WM_CAPTURECHANGED.
                let _ = ReleaseCapture();
                return LRESULT(0);
            }
            WM_CAPTURECHANGED => {
                with_window(|w| w.view.release(&w.now)).flatten().into_iter().for_each(grant);
                return LRESULT(0);
            }
            WM_MOUSEWHEEL => {
                with_window(|w| w.view.wheel(high(wparam.0 as isize) as f32 / WHEEL_DELTA as f32));
                return LRESULT(0);
            }
            WM_CHAR => {
                with_window(|w| w.view.key(wparam.0 as u32, &w.now)).flatten().into_iter().for_each(grant);
                return LRESULT(0);
            }
            WM_TIMER if wparam.0 == SECONDS => {
                with_window(|w| {
                    if w.view.counts() {
                        w.view.redraw();
                    }
                });
                return LRESULT(0);
            }
            WM_CLOSE => remember_size(handle),
            WM_ACTIVATE => {
                with_window(|w| w.covered = false);
            }
            // The window and everything it needed is freed, only the measurement goes on.
            WM_DESTROY => {
                let window = with(|app| app.window.take()).flatten();
                drop(window);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(handle, message, wparam, lparam)
    }
}

/// The window opens next time the way it was closed.
fn remember_size(handle: HWND) {
    let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let dpi = unsafe { GetDpiForWindow(handle) };
    let mut frame = RECT::default();
    unsafe {
        if GetWindowPlacement(handle, &mut place).is_err() || AdjustWindowRectExForDpi(&mut frame, WS_OVERLAPPEDWINDOW, false, Default::default(), dpi).is_err() {
            return;
        }
    }
    let r = place.rcNormalPosition;
    let size = |outer: i32, frame: i32| ((outer - frame) as f32 * 96.0 / dpi.max(96) as f32).round() as i32;
    let maximised = place.showCmd == SW_SHOWMAXIMIZED.0 as u32 || place.flags == WPF_RESTORETOMAXIMIZED;
    let window = Some((size(r.right - r.left, frame.right - frame.left), size(r.bottom - r.top, frame.bottom - frame.top), maximised));
    let mut nervus = lock(nervus());
    if nervus.options().window != window {
        let options = state::Options { window, ..nervus.options().clone() };
        nervus.set_options(options);
    }
}

unsafe extern "system" fn hidden_proc(handle: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_SHOW => open_window(),
        WM_LEAVE => unsafe { PostQuitMessage(0) },
        WM_ROUND => {
            let notices = unsafe { Box::from_raw(lparam.0 as *mut Vec<Notice>) };
            count_input();
            refresh();
            let t = lock(nervus()).texts();
            for notice in *notices {
                let (kind, (title, text)) = match notice {
                    Notice::Warning(rule, value) => (NIIF_WARNING, t.notice(rule, value)),
                    Notice::Played(session) => (NIIF_INFO, t.played(&session)),
                };
                notify(handle, kind, &title, &text);
            }
            keep_up_to_date();
        }
        WM_SPEED | WM_UPDATE => refresh(),
        WM_REPORT => {
            let state = [Pdf::None, Pdf::Working, Pdf::Done, Pdf::Empty, Pdf::Failed][wparam.0.min(4)];
            with_window(|w| {
                w.view.pdf = state;
                w.view.redraw();
            });
        }
        WM_INPUT => {
            with(|app| app.input.message(lparam.0, net::awake()));
            // Windows frees the data of the message there.
            return unsafe { DefWindowProcW(handle, message, wparam, lparam) };
        }
        WM_TRAY => match lparam.0 as u32 {
            WM_LBUTTONUP => open_window(),
            WM_RBUTTONUP => tray_menu(handle),
            _ => {}
        },
        WM_ENDSESSION if wparam.0 != 0 => {
            count_input();
            lock(nervus()).close();
        }
        _ => {
            // Explorer was restarted and lost all tray icons.
            if with(|app| app.taskbar_created == message).unwrap_or(false) {
                show_tray(handle);
            }
            return unsafe { DefWindowProcW(handle, message, wparam, lparam) };
        }
    }
    LRESULT(0)
}

// ---- Start --------------------------------------------------------------------------------------

fn data_folder() -> PathBuf {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    set("NERVUS_HOME").unwrap_or_else(|| set("LOCALAPPDATA").unwrap_or_default().join("studio.synapselabs.nervus"))
}

/// Two different data folders never disturb each other, so a test can run beside the real one.
fn instance() -> HSTRING {
    let folder: u64 = std::env::var_os("NERVUS_HOME").map_or(0, |v| v.to_string_lossy().bytes().fold(5381, |h, b| h.wrapping_mul(33) ^ u64::from(b)));
    HSTRING::from(format!("studio.synapselabs.nervus{}", if folder == 0 { String::new() } else { format!(".{folder:x}") }))
}

/// Asks the running Nervus to end and waits until it has saved everything.
fn end_running() -> Result<()> {
    unsafe {
        let name = instance();
        let mutex = CreateMutexW(None, true, &HSTRING::from(format!("Local\\{name}")))?;
        let runs = GetLastError() == ERROR_ALREADY_EXISTS;
        if runs && let Ok(other) = FindWindowW(HIDDEN_CLASS, &name) {
            PostMessageW(Some(other), WM_LEAVE, WPARAM(0), LPARAM(0))?;
            // The running one holds it until the end.
            WaitForSingleObject(mutex, 8000);
        }
        CloseHandle(mutex)
    }
}

fn start() -> std::result::Result<(), Box<dyn std::error::Error>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let asked = |what: &str| std::env::args().any(|a| a == what);
        if asked("--quit") {
            return Ok(end_running()?);
        }
        if asked("--uninstall") {
            return install::uninstall();
        }
        if install::is_setup(&std::env::current_exe()?) {
            return install::setup();
        }
        let name = instance();
        let mutex = CreateMutexW(None, true, &HSTRING::from(format!("Local\\{name}")))?;
        let runs = GetLastError() == ERROR_ALREADY_EXISTS;
        if runs {
            if let Ok(other) = FindWindowW(HIDDEN_CLASS, &name) {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                PostMessageW(Some(other), WM_SHOW, WPARAM(0), LPARAM(0))?;
            }
            return Ok(());
        }
        let folder = data_folder();
        std::fs::create_dir_all(&folder)?;
        state::log_into(&folder);
        if install::installed()
            && let Err(e) = install::tidy()
        {
            report("the list of apps", e);
        }
        let shared = NERVUS.get_or_init(|| Mutex::new(Nervus::open(Store::open(&folder.join("nervus.db")).expect("opening nervus.db")).expect("reading nervus.db")));

        let module = GetModuleHandleW(None)?;
        let icon = LoadIconW(Some(module.into()), PCWSTR(1 as _))?;
        for (class, proc) in [(HIDDEN_CLASS, hidden_proc as unsafe extern "system" fn(_, _, _, _) -> _), (WINDOW_CLASS, window_proc)] {
            let class = WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: module.into(), hIcon: icon, lpszClassName: class, ..Default::default() };
            if RegisterClassExW(&class) == 0 {
                return Err(windows::core::Error::from_thread().into());
            }
        }
        let hidden = CreateWindowExW(Default::default(), HIDDEN_CLASS, &name, Default::default(), 0, 0, 0, 0, None, None, Some(module.into()), None)?;
        let taskbar_created = RegisterWindowMessageW(w!("TaskbarCreated"));
        APP.with(|app| *app.borrow_mut() = Some(App { hidden, window: None, input: Input::default(), taskbar_created, restart: None }));
        show_tray(hidden);
        listen();
        discord::sync(shared);
        if !asked("--tray") {
            open_window();
        }

        let target = hidden.0 as isize;
        std::thread::Builder::new().name("measure".into()).stack_size(256 * 1024).spawn(move || {
            state::measure(shared, |notices| {
                let list = Box::into_raw(Box::new(notices));
                if PostMessageW(Some(HWND(target as _)), WM_ROUND, WPARAM(0), LPARAM(list as isize)).is_err() {
                    drop(Box::from_raw(list));
                }
            })
        })?;
        run()?;

        let _ = Shell_NotifyIconW(NIM_DELETE, &tray_icon(hidden));
        discord::leave();
        count_input();
        lock(shared).close();
        let _ = CloseHandle(mutex);
        if let Some(how) = with(|app| app.restart).flatten() {
            install::launch(how == Restart::Tray)?;
        }
    }
    Ok(())
}

/// Sleeps until a message arrives, or until the next picture is due while something moves.
unsafe fn run() -> Result<()> {
    unsafe {
        let timer = CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)?;
        let mut ticking = false;
        loop {
            let wants = with_window(Window::wants_frames).unwrap_or(false);
            if wants != ticking {
                ticking = wants;
                // A period of 0 lets the timer fire once more and then rest.
                SetWaitableTimer(timer, &-1, if wants { FRAME } else { 0 }, None, None, false)?;
            }
            let timers = [timer];
            let woken = MsgWaitForMultipleObjectsEx(Some(if ticking { &timers } else { &[] }), u32::MAX, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            if ticking && woken == WAIT_OBJECT_0 {
                with_window(Window::frame);
            }
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                if message.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

fn main() {
    if let Err(e) = start() {
        report("start", &e);
        unsafe { MessageBoxW(None, &HSTRING::from(format!("Nervus could not start.\n\n{e}")), w!("Nervus"), MB_ICONERROR) };
    }
}
