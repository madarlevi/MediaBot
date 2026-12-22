//! Windows details: one running copy, window position, Explorer.
use crate::ui;
use slint::{winit_030::WinitWindowAccessor, Window};
use std::path::{Path, PathBuf};
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONULL, MONITOR_DEFAULTTOPRIMARY},
    System::Threading::CreateMutexW,
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{
            EnumWindows, GetForegroundWindow, GetPropW, GetWindowRect, IsIconic, MessageBoxW, SetForegroundWindow,
            SetPropW, ShowWindow, SystemParametersInfoW, MB_ICONERROR, SPI_GETWORKAREA, SW_RESTORE,
        },
    },
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
/// Without a window, a plain message box is the only way to explain why the program cannot start.
pub fn error(text: &str) {
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("MediaBot").as_ptr(), MB_ICONERROR) };
}
pub fn profile() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("app.mediabot.desktop"))
}
/// Same folder, same name; copies with their own data folder may run side by side.
fn instance_name(dir: &Path) -> Vec<u16> {
    let p = std::path::absolute(dir).unwrap_or(dir.into()).to_string_lossy().to_lowercase();
    let h = p.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    wide(&format!("MediaBot-{h:016x}"))
}
/// `None` when another copy already uses this folder; its window is brought to the front.
pub fn single_instance(dir: &Path) -> Option<HANDLE> {
    let name = instance_name(dir);
    unsafe extern "system" fn find(h: HWND, name: LPARAM) -> i32 {
        if unsafe { GetPropW(h, name as *const u16) }.is_null() {
            return 1;
        }
        unsafe {
            if IsIconic(h) != 0 {
                ShowWindow(h, SW_RESTORE);
            }
            SetForegroundWindow(h);
        }
        0
    }
    unsafe {
        let m = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            EnumWindows(Some(find), name.as_ptr() as LPARAM);
            return None;
        }
        Some(m)
    }
}
fn handle(w: &Window) -> Option<HWND> {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    w.with_winit_window(|w| match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as HWND),
        _ => None,
    })?
}
/// Lets a second copy find this window.
pub fn mark(w: &Window, dir: &Path) {
    let name = instance_name(dir);
    let set = move || {
        if let Some(h) = ui::win().and_then(|w| handle(slint::ComponentHandle::window(&w.w))) {
            unsafe { SetPropW(h, name.as_ptr(), 1 as HANDLE) };
        }
    };
    let _ = w;
    slint::Timer::single_shot(std::time::Duration::from_millis(1), set);
}
/// A test run must not take the keyboard away from whoever is working on this computer. winit activates a window
/// again and again, so the focus goes back to the program that had it.
pub fn stay_behind() -> impl Fn() {
    let before = unsafe { GetForegroundWindow() } as usize;
    move || {
        unsafe { SetForegroundWindow(before as HWND) };
    }
}
/// Centred, and never larger than the screen.
pub fn place(w: &Window) {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0) } != 0;
    let mut dpi = (96, 96);
    unsafe {
        let main = MonitorFromWindow(std::ptr::null_mut(), MONITOR_DEFAULTTOPRIMARY);
        GetDpiForMonitor(main, MDT_EFFECTIVE_DPI, &mut dpi.0, &mut dpi.1);
    }
    let scale = dpi.0 as f32 / 96.0;
    if !ok || scale <= 0.0 {
        return;
    }
    let (sw, sh) = ((r.right - r.left) as f32 / scale, (r.bottom - r.top) as f32 / scale);
    let title = 32.0;
    let (ww, wh) = (1280f32.min(sw - 16.0), 800f32.min(sh - title - 8.0));
    w.set_size(slint::LogicalSize::new(ww, wh));
    let x = r.left as f32 + (sw - ww) / 2.0 * scale;
    let y = r.top as f32 + (sh - wh - title) / 2.0 * scale;
    w.set_position(slint::PhysicalPosition::new(x as i32, y as i32));
}
pub fn partly_off_screen(w: &Window) -> bool {
    let Some(h) = handle(w) else { return false };
    unsafe {
        let mut r = std::mem::zeroed::<RECT>();
        let mut m = std::mem::zeroed::<MONITORINFO>();
        m.cbSize = size_of::<MONITORINFO>() as u32;
        let on = MonitorFromWindow(h, MONITOR_DEFAULTTONULL);
        if on.is_null() || GetWindowRect(h, &mut r) == 0 || GetMonitorInfoW(on, &mut m) == 0 {
            return true;
        }
        let s = m.rcMonitor;
        r.left < s.left || r.top < s.top || r.right > s.right || r.bottom > s.bottom
    }
}
pub fn open_url(url: &str) -> std::io::Result<()> {
    std::process::Command::new("explorer").arg(url).spawn().map(|_| ())
}
pub fn show_in_folder(p: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    let p = p.to_string_lossy().replace('/', "\\");
    std::process::Command::new("explorer").raw_arg(format!("/select,\"{p}\"")).spawn().map(|_| ())
}
