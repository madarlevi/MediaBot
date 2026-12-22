//! Linux details: one running copy, links and folders.
use crate::ui;
use slint::{winit_030::WinitWindowAccessor, ComponentHandle, Window};
use std::{
    fs::File,
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    process::Command,
};

pub fn error(text: &str) {
    eprintln!("{text}");
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("MediaBot").set_description(text).show();
}
pub fn profile() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    Some(base.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")))?.join("mediabot"))
}
/// `None` when another copy already uses this folder; that one is asked to come to the front.
pub fn single_instance(dir: &Path) -> Option<File> {
    let _ = std::fs::create_dir_all(dir);
    let socket = dir.join("show.sock");
    // a folder that cannot be written is reported when the database is opened
    let Ok(lock) = File::create(dir.join("lock")) else { return File::open("/dev/null").ok() };
    if let Err(std::fs::TryLockError::WouldBlock) = lock.try_lock() {
        let _ = UnixStream::connect(socket);
        return None;
    }
    let _ = std::fs::remove_file(&socket); // left behind by a crash
    if let Ok(l) = UnixListener::bind(socket) {
        std::thread::spawn(move || {
            for _ in l.incoming().map_while(Result::ok) {
                let _ = slint::invoke_from_event_loop(|| {
                    if let Some(w) = ui::win() {
                        w.w.window().set_minimized(false);
                        w.w.window().with_winit_window(|w| w.focus_window());
                    }
                });
            }
        });
    }
    Some(lock)
}
pub fn mark(_: &Window, _: &Path) {}
pub fn stay_behind() -> impl Fn() {
    || {}
}
pub fn place(w: &Window) {
    w.set_size(slint::LogicalSize::new(1280.0, 800.0));
}
pub fn partly_off_screen(_: &Window) -> bool {
    false
}
fn xdg_open(what: impl AsRef<std::ffi::OsStr>) -> std::io::Result<()> {
    let mut c = Command::new("xdg-open").arg(what).spawn()?;
    std::thread::spawn(move || c.wait());
    Ok(())
}
pub fn open_url(url: &str) -> std::io::Result<()> {
    xdg_open(url)
}
pub fn show_in_folder(p: &Path) -> std::io::Result<()> {
    xdg_open(p.parent().unwrap_or(p))
}
