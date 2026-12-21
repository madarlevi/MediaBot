#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod commands;
mod state;

use tauri::Manager;

fn main() {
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
        .setup(|app| {
            let dir = match std::env::var_os("MEDIABOT_DATA") {
                Some(d) => d.into(),
                None => app.path().app_data_dir()?,
            };
            app.manage(state::App::new(&dir)?);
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
        .run(tauri::generate_context!())
        .expect("error while running MediaBot");
}
