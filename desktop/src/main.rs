#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod commands;
mod logic;
mod rename;
mod settings;
mod shell;
mod state;
mod tools;
mod ui;
slint::include_modules!();

use slint::{
    winit_030::{winit, EventResult, WinitWindowAccessor},
    ComponentHandle, Global,
};
use std::sync::Arc;

fn main() {
    let dir = match shell::data_folder() {
        Some(d) => d,
        None => return shell::error("There is no user folder (APPDATA or HOME)."),
    };
    // A second copy would run crash recovery on the journal of the first one's live batch.
    let Some(_only) = shell::single_instance(&dir) else { return };
    if let Err(e) = run(&dir) {
        shell::error(&format!("{}\n\n{e}", dir.display()));
        std::process::exit(1);
    }
}
fn run(dir: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let app = Arc::new(state::App::new(dir)?);
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build()?;
    let give_back = std::env::var_os("MEDIABOT_DATA").map(|_| shell::stay_behind());
    let active = give_back.is_none();
    slint::BackendSelector::new()
        .backend_name("winit".into())
        .renderer_name("software".into())
        .with_winit_window_attributes_hook(move |a| a.with_theme(Some(winit::window::Theme::Dark)).with_active(active))
        .select()?;
    #[cfg(not(windows))]
    slint::set_xdg_app_id("mediabot")?; // ties the window to its menu entry
    let w = MainWindow::new()?;
    let progress = Arc::new(|id: &str, p: mediabot_core::model::Progress| {
        let id = id.to_string();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(w) = ui::win() {
                w.progress(&id, p)
            }
        });
    });
    let me = ui::Win::start(w, commands::Ctx { app, progress }, rt.handle().clone());
    shell::place(me.w.window());
    let mut clipped = false;
    me.w.window().on_winit_window_event(move |window, event| {
        use winit::event::WindowEvent as E;
        let Some(w) = ui::win() else { return EventResult::Propagate };
        match event {
            E::Focused(true) => {
                if let Some(f) = &give_back {
                    f()
                }
            }
            E::ModifiersChanged(m) => w.shift.set(m.state().shift_key()),
            E::HoveredFile(_) => S::get(&w.w).set_drop_over(true),
            E::HoveredFileCancelled => S::get(&w.w).set_drop_over(false),
            E::DroppedFile(p) => {
                S::get(&w.w).set_drop_over(false);
                w.drop_file(p.clone())
            }
            // Windows never drew the part that was off the screen, and does not ask for it again
            E::Moved(_) => {
                let now = shell::partly_off_screen(window);
                if clipped || now {
                    S::get(&w.w).set_repaint(!S::get(&w.w).get_repaint())
                }
                clipped = now
            }
            _ => {}
        }
        EventResult::Propagate
    });
    shell::test_input();
    me.w.show()?;
    shell::mark(me.w.window(), dir);
    slint::run_event_loop()?;
    me.w.hide()?;
    me.finish();
    rt.shutdown_background();
    Ok(())
}
