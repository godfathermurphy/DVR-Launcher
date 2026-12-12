use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

pub const LABEL: &str = "updater";

const WIDTH: f64 = 460.0;
const HEIGHT: f64 = 280.0;

pub static QUITTING: AtomicBool = AtomicBool::new(false);

pub fn open(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.unminimize();
        return window.set_focus();
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let built = WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html".into()))
            .title(crate::brand::NAME)
            .inner_size(WIDTH, HEIGHT)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .decorations(false)
            .background_color(tauri::window::Color(11, 9, 16, 255))
            .center()
            .focused(true)
            .build();
        let Ok(window) = built else {
            return;
        };
        let handle = app.clone();
        window.on_window_event(move |event| {
            if matches!(event, WindowEvent::Destroyed) && !QUITTING.load(Ordering::Relaxed) {
                show_launcher(&handle);
            }
        });
        if let Some(main) = app.get_webview_window("main") {
            let _ = main.hide();
        }
    });
    Ok(())
}

pub fn close(app: &AppHandle) {
    show_launcher(app);
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.close();
    }
}

fn show_launcher(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.unminimize();
        let _ = main.set_focus();
    }
}
