use std::sync::atomic::{AtomicBool, Ordering};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

pub const LABEL: &str = "tray-menu";
const WIDTH: f64 = 300.0;
const HEIGHT: f64 = 500.0;

static READY: AtomicBool = AtomicBool::new(false);

pub fn available() -> bool {
    READY.load(Ordering::Relaxed)
}

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id("dvr")
        .tooltip(crate::brand::NAME)
        .on_tray_icon_event(|tray, event| {
            let app = tray.app_handle();
            match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } => {
                    hide_menu(app);
                    show_main(app);
                }
                TrayIconEvent::Click {
                    button: MouseButton::Right,
                    button_state: MouseButtonState::Up,
                    position,
                    ..
                } => {
                    let app = app.clone();
                    std::thread::spawn(move || open_menu(&app, position));
                }
                _ => {}
            }
        });
    if let Some(icon) = app.default_window_icon().cloned() {
        tray = tray.icon(icon);
    }
    tray.build(app)?;
    READY.store(true, Ordering::Relaxed);
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(4));
        let _ = menu_window(&app);
    });
    Ok(())
}

static BUILDING: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn menu_window(app: &AppHandle) -> Option<WebviewWindow> {
    let _one = BUILDING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(w) = app.get_webview_window(LABEL) {
        return Some(w);
    }
    let w = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
        .title(crate::brand::NAME)
        .inner_size(WIDTH, HEIGHT)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        .build()
        .ok()?;
    let hide = w.clone();
    w.on_window_event(move |event| {
        if let tauri::WindowEvent::Focused(false) = event {
            let _ = hide.hide();
        }
    });
    Some(w)
}

pub fn show_main(app: &AppHandle) {
    if let Some(shared) = app.try_state::<crate::Shared>() {
        if let Ok(mut state) = shared.app.try_lock() {
            let ctx = state.ctx.clone();
            state
                .updater
                .check_if_due(&ctx, std::time::Duration::from_secs(60));
        }
    }
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.unminimize();
        let _ = main.set_focus();
    }
}

pub fn hide_menu(app: &AppHandle) {
    if let Some(menu) = app.get_webview_window(LABEL) {
        let _ = menu.hide();
    }
}

fn open_menu(app: &AppHandle, at: PhysicalPosition<f64>) {
    let Some(window) = menu_window(app) else {
        return;
    };
    let scale = window
        .monitor_from_point(at.x, at.y)
        .ok()
        .flatten()
        .map_or(1.0, |m| m.scale_factor());
    let (w, h) = (WIDTH * scale, HEIGHT * scale);
    let mut x = at.x - w;
    let mut y = at.y - h - 8.0 * scale;
    if let Ok(Some(m)) = window.monitor_from_point(at.x, at.y) {
        let area = m.work_area();
        let (left, top) = (f64::from(area.position.x), f64::from(area.position.y));
        let (right, bottom) = (
            left + f64::from(area.size.width),
            top + f64::from(area.size.height),
        );
        let gap = 8.0 * scale;
        x = x.min(right - w - gap).max(left + gap);
        y = y.min(bottom - h - gap).max(top + gap);
    }
    let _ = window.set_position(PhysicalPosition::new(x, y));
    let _ = window.emit_to(LABEL, "dvr://tray-open", ());
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn act(app: &AppHandle, what: &str) -> Result<(), String> {
    hide_menu(app);
    match what {
        "quit" => {
            app.exit(0);
            Ok(())
        }
        "open" => {
            show_main(app);
            Ok(())
        }
        "play" => app
            .emit_to("main", "dvr://tray", "play")
            .map_err(|e| e.to_string()),
        screen
            if [
                "home", "ports", "pc", "runtime", "mods", "progress", "settings",
            ]
            .contains(&screen) =>
        {
            show_main(app);
            app.emit_to("main", "dvr://tray", screen)
                .map_err(|e| e.to_string())
        }
        other => Err(format!("unknown: {other}")),
    }
}
