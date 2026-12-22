#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod commands;
mod state;

use std::path::PathBuf;
use tauri::Manager;

/// Where everything is kept when it is not the user's profile: the folder of a test run, or `data` beside the
/// program when a `portable.txt` lies next to it. Stored keys stay in Windows Credential Manager in portable mode.
fn own_folder() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("MEDIABOT_DATA") {
        return Some(d.into());
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    dir.join("portable.txt").is_file().then(|| dir.join("data"))
}

/// End-to-end tests drive the window through this port. Set in code because WebView2 ignores its environment
/// variables in elevated processes, such as CI jobs. Test mode only.
fn test_port() -> Option<u16> {
    std::env::var_os("MEDIABOT_DATA")?;
    std::env::var("MEDIABOT_DEBUG_PORT").ok()?.parse().ok()
}

/// Without a window yet, a plain message box is the only way to explain why the program cannot start.
fn startup_error(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe { MessageBoxW(std::ptr::null_mut(), w(text).as_ptr(), w("MediaBot").as_ptr(), MB_ICONERROR) };
}

fn main() {
    let mut context = tauri::generate_context!();
    let own = own_folder();
    if own.is_some() {
        context.config_mut().app.windows.iter_mut().for_each(|w| w.create = false);
        // created in setup instead
    }
    let mut builder = tauri::Builder::default();
    // A second instance would run crash recovery on the journal of the first one's live batch.
    // Test mode has its own data directory and may run beside the installed app.
    if std::env::var_os("MEDIABOT_DATA").is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .setup(move |app| {
            let dir = match &own {
                Some(d) => d.clone(),
                None => app.path().app_data_dir()?,
            };
            match state::App::new(&dir) {
                Ok(state) => app.manage(state),
                Err(e) => {
                    startup_error(&format!("{}\n\n{e}", dir.display()));
                    std::process::exit(1);
                }
            };
            if own.is_some() {
                for w in app.config().app.windows.clone() {
                    let mut b = tauri::WebviewWindowBuilder::from_config(app, &w)?.data_directory(dir.join("webview"));
                    if let Some(port) = test_port() {
                        b = b.additional_browser_args(&format!(
                            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={port}"
                        ));
                    }
                    b.build()?;
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::settings_get,
            commands::settings_set,
            commands::secret_set,
            commands::secrets_present,
            commands::cancel,
            commands::test_tmdb,
            commands::test_opensubtitles,
            commands::test_ffprobe,
            commands::cache_clear,
            commands::confirmed_clear,
            commands::scan_files,
            commands::match_files,
            commands::search_titles,
            commands::resolve_match,
            commands::episode_list,
            commands::probe_files,
            commands::media_info,
            commands::preview,
            commands::format_check,
            commands::list_render,
            commands::execute,
            commands::history,
            commands::history_ops,
            commands::undo,
            commands::interrupted,
            commands::sub_existing,
            commands::sub_search,
            commands::sub_download,
            commands::checksums,
            commands::verify_load,
            commands::checksum_text,
            commands::save_text,
            commands::find_duplicates,
            commands::reveal,
            commands::open_link,
        ])
        .run(context)
        .expect("error while running MediaBot");
}
