// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod dns;
mod services;
#[cfg(windows)]
mod setup;
#[cfg(windows)]
mod single_instance;
mod sources;
mod storage;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, WindowEvent};

/// Tauri's hide()/show() only toggle the outer window; WebView2 keeps rendering and running page
/// timers unless its controller is told too. Hidden, the page reports `document.hidden` and idles.
fn set_page_visible(w: &tauri::WebviewWindow, visible: bool) {
    #[cfg(windows)]
    let _ = w.with_webview(move |pw| unsafe {
        let _ = pw.controller().SetIsVisible(visible);
    });
}

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        set_page_visible(&w, true);
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Tray icon with Open and Quit. Quit is the only way to stop DNS Lens while tray mode is on.
fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open DNS Lens", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit DNS Lens", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("DNS Lens")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0), // runs RunEvent::Exit, which stops the collector cleanly
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = e
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn main() {
    #[cfg(windows)]
    if single_instance::another_is_running() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    let worker: Arc<Mutex<Option<std::thread::JoinHandle<()>>>> = Arc::default();

    let app = tauri::Builder::default()
        .setup({
            let (stop, worker) = (stop.clone(), worker.clone());
            move |app| {
                let db_path = app
                    .path()
                    .local_data_dir()?
                    .join("DNSLens")
                    .join("dns-lens.sqlite3");
                // Read-only, so it never races the collector's first migration. No database yet
                // (first run) = off; a database that can't be read is reported, not silently off.
                let tray_read: Result<bool, String> = if !db_path.exists() {
                    Ok(false)
                } else {
                    storage::open_reader(&db_path)
                        .and_then(|c| storage::maintenance::get_setting(&c, commands::TRAY_KEY))
                        .map(|v| v.is_some_and(|v| v == "1"))
                        .map_err(|e| e.to_string())
                };
                let tray_on = tray_read.as_ref().is_ok_and(|on| *on);
                // Start hidden only when launched at login and tray mode is on; otherwise the
                // window would be unreachable.
                let hidden =
                    tray_on && std::env::args().any(|a| a == setup::autostart::BACKGROUND_ARG);
                // Re-point an existing start-at-login entry at this copy after a move. Never creates
                // one (that is the user's choice), and release only so a dev build never takes it.
                if tray_on && !cfg!(debug_assertions) && setup::autostart::points_at_other_copy() {
                    let _ = setup::autostart::set(true);
                }
                build_tray(app)?;
                if !hidden {
                    show_main(app.handle());
                } else if let Some(w) = app.get_webview_window("main") {
                    set_page_visible(&w, false);
                }
                let wake = Arc::new(AtomicBool::new(false));
                let collecting = Arc::new(AtomicBool::new(true));
                let mut initial = sources::SourceStatus::initial();
                if let Err(e) = &tray_read {
                    initial.recent_problems.push(sources::Problem {
                        at: std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_millis() as i64),
                        state: sources::SourceState::Degraded(format!(
                            "The background-collection setting could not be read ({e}), so it is off \
                             for this session: closing the window quits DNS Lens. History is safe. \
                             Restart DNS Lens to try again."
                        )),
                    });
                }
                let status = Arc::new(Mutex::new(initial));
                let handle = services::monitoring::spawn(
                    app.handle().clone(),
                    db_path.clone(),
                    status.clone(),
                    stop,
                    wake.clone(),
                    collecting.clone(),
                );
                app.manage(commands::AppState {
                    status,
                    reader: Mutex::new(None),
                    db_path,
                    wake,
                    collecting,
                    writer: Mutex::new(None),
                    pending_import: Mutex::new(None),
                    tray_mode: Arc::new(AtomicBool::new(tray_on)),
                });
                *worker.lock().unwrap() = Some(handle);
                Ok(())
            }
        })
        .on_window_event(|window, event| {
            let page = || window.app_handle().get_webview_window(window.label());
            match event {
                WindowEvent::CloseRequested { api, .. } => {
                    let tray = window
                        .try_state::<commands::AppState>()
                        .is_some_and(|s| s.tray_mode.load(Ordering::SeqCst));
                    if tray {
                        api.prevent_close(); // keep collecting; the tray icon brings it back
                        let _ = window.hide();
                        if let Some(w) = page() {
                            set_page_visible(&w, false);
                        }
                    }
                }
                // A second launch restores the window with Win32 calls (single_instance.rs),
                // bypassing show_main; focus is the signal that it is on screen again.
                WindowEvent::Focused(true) => {
                    if let Some(w) = page() {
                        set_page_visible(&w, true);
                    }
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::background_settings,
            commands::set_background,
            commands::get_status,
            commands::list_events,
            commands::get_event,
            commands::filter_options,
            commands::list_gaps,
            commands::overview,
            commands::set_collecting,
            commands::import_choose,
            commands::import_commit,
            commands::import_cancel,
            commands::export_events,
            commands::data_settings,
            commands::set_retention,
            commands::delete_history,
            commands::compact_database,
            commands::enable_dns_log,
            commands::browser_coverage,
            commands::set_browser_coverage,
            commands::export_diagnostics
        ])
        .build(tauri::generate_context!())
        .expect("failed to build DNS Lens");

    app.run(move |_, event| {
        if let RunEvent::Exit = event {
            stop.store(true, Ordering::SeqCst);
            if let Some(h) = worker.lock().unwrap().take() {
                let _ = h.join(); // closes the subscription and the database cleanly
            }
        }
    });
}
