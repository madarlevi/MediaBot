//! What differs between operating systems, and where the data is kept.
use crate::ui;
use std::path::PathBuf;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
#[cfg(not(windows))]
mod unix;
#[cfg(not(windows))]
pub use unix::*;

/// The folder of a test run, `data` beside the program when a `portable.txt` lies next to it, or the user's
/// profile. Keys stay in the system's password store in portable mode too.
pub fn data_folder() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("MEDIABOT_DATA") {
        return Some(d.into());
    }
    let exe = std::env::current_exe().ok()?;
    if exe.with_file_name("portable.txt").is_file() {
        return Some(exe.with_file_name("data"));
    }
    profile()
}
/// The language of the system. A test run can name one, so that it does not depend on the machine.
pub fn locale() -> String {
    std::env::var_os("MEDIABOT_DATA")
        .and_then(|_| std::env::var("MEDIABOT_LOCALE").ok())
        .or_else(sys_locale::get_locale)
        .unwrap_or_default()
}
/// End-to-end tests cannot drag files from Explorer, so in test mode lines on standard input stand in for a drop:
/// paths separated by tabs.
pub fn test_input() {
    if std::env::var_os("MEDIABOT_DATA").is_none() {
        return;
    }
    std::thread::spawn(|| {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let paths: Vec<PathBuf> = line.split('\t').map(PathBuf::from).collect();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(w) = ui::win() {
                    w.drop_files(paths)
                }
            });
        }
    });
}
