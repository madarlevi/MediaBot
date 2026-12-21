#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod commands;
mod state;

use tauri::Manager;

/// Port and web view folder for end-to-end tests, which drive the window from outside. Set in code because
/// WebView2 ignores its environment variables in elevated processes, such as CI jobs. Test mode only.
fn test_webview() -> Option<(u16, std::path::PathBuf)> {
    let data = std::env::var_os("MEDIABOT_DATA")?;
    let port = std::env::var("MEDIABOT_DEBUG_PORT").ok()?.parse().ok()?;
    Some((port, std::path::Path::new(&data).join("webview")))
}

fn main() {
    let mut context = tauri::generate_context!();
    let test = test_webview();
    if test.is_some() {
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
            let dir = match std::env::var_os("MEDIABOT_DATA") {
                Some(d) => d.into(),
                None => app.path().app_data_dir()?,
            };
            app.manage(state::App::new(&dir)?);
            if let Some((port, folder)) = &test {
                for w in app.config().app.windows.clone() {
                    tauri::WebviewWindowBuilder::from_config(app, &w)?
                        .data_directory(folder.clone())
                        .additional_browser_args(&format!(
                            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={port}"
                        ))
                        .build()?;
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
