use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "ingame-bar";

const WIDTH: f64 = 520.0;
const HEIGHT: f64 = 40.0;
const TOP_GAP: f64 = 12.0;
const POLL: Duration = Duration::from_millis(250);

static APP: OnceLock<AppHandle> = OnceLock::new();
static SHOWN: Mutex<Showing> = Mutex::new(Showing::new());

#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct Info {
    name: String,
    build: Option<String>,
    started_at: u64,
    stopping: bool,
    hotkey: bool,
    collapse: bool,
    steps: bool,
}

struct Showing {
    generation: u64,
    info: Option<Info>,
    hidden: bool,
    warned: bool,
}

impl Showing {
    const fn new() -> Self {
        Self {
            generation: 0,
            info: None,
            hidden: false,
            warned: false,
        }
    }

    fn begin(&mut self, info: Info) -> u64 {
        if self.info.is_none() {
            self.hidden = false;
            self.warned = false;
        }
        self.generation += 1;
        self.info = Some(info);
        self.generation
    }

    fn current(&self, showing: u64) -> bool {
        self.generation == showing && self.info.is_some()
    }

    fn end(&mut self, showing: u64) -> bool {
        if !self.current(showing) {
            return false;
        }
        self.info = None;
        self.hidden = false;
        self.warned = false;
        true
    }
}

pub fn init(app: AppHandle) {
    let _ = APP.set(app);
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

pub fn build_label(built: Option<&str>) -> Option<String> {
    let built = built?.trim();
    if built.is_empty() || built == "local" {
        return None;
    }
    let commit = built.len() >= 12 && built.chars().all(|c| c.is_ascii_hexdigit());
    Some(if commit {
        built[..7].to_string()
    } else {
        built.chars().take(32).collect()
    })
}

pub fn info() -> Option<Info> {
    SHOWN.lock().unwrap().info.clone()
}

pub fn set_collapse(on: bool, steps: bool) {
    let mut shown = SHOWN.lock().unwrap();
    if shown.info.is_none() {
        return;
    }
    if on && !shown.warned {
        shown.hidden = false;
        shown.warned = true;
    }
    if let Some(info) = shown.info.as_mut() {
        info.collapse = on;
        info.steps = on && steps;
    }
}

pub fn mark_stopping() {
    if let Some(info) = SHOWN.lock().unwrap().info.as_mut() {
        info.stopping = true;
    }
}

pub fn show_launcher(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.show();
        let _ = main.unminimize();
        let _ = main.set_focus();
    }
}

pub fn follow(
    pid: u32,
    name: String,
    build: Option<String>,
    started_at: u64,
    running: impl Fn() -> bool + Send + 'static,
) {
    if !cfg!(windows) {
        return;
    }
    let Some(app) = APP.get().cloned() else {
        return;
    };
    let showing = SHOWN.lock().unwrap().begin(Info {
        name,
        build,
        started_at,
        stopping: false,
        hotkey: false,
        collapse: false,
        steps: false,
    });
    std::thread::spawn(move || watch(&app, pid, showing, &running));
}

fn watch(app: &AppHandle, pid: u32, showing: u64, running: &impl Fn() -> bool) {
    let mut hotkey: Option<crate::platform::Hotkey> = None;
    let mut window: Option<isize> = None;
    let mut placed: Option<Rect> = None;
    let mut visible = false;
    while SHOWN.lock().unwrap().current(showing) && running() {
        if hotkey.is_none() {
            hotkey = crate::platform::Hotkey::ctrl_shift('H');
            if let Some(info) = SHOWN.lock().unwrap().info.as_mut() {
                info.hotkey = hotkey.is_some();
            }
        }
        let pressed = match &hotkey {
            Some(keys) => keys.pressed(POLL),
            None => {
                std::thread::sleep(POLL);
                false
            }
        };
        let hidden = {
            let mut shown = SHOWN.lock().unwrap();
            if !shown.current(showing) {
                break;
            }
            if pressed {
                shown.hidden = !shown.hidden;
            }
            shown.hidden
        };
        let ours = window.unwrap_or(0);
        let game = crate::fullscreen::game_rect(pid);
        let splash =
            app.get_webview_window(crate::splash::LABEL).is_some() || crate::start_hold::showing();
        let wanted = !hidden && !splash && crate::platform::in_front(pid, ours);
        if ours != 0 && crate::platform::is_front(ours) {
            crate::fullscreen::focus_game(pid);
        }
        let (Some(game), true) = (game, wanted) else {
            if visible {
                if let Some(hwnd) = window {
                    crate::platform::hide_bar(hwnd);
                }
                visible = false;
            }
            continue;
        };
        if window.is_none() {
            window = open(app);
        }
        let Some(hwnd) = window else {
            continue;
        };
        let monitors = monitors(app);
        let Some(target) = place(game, &monitors) else {
            continue;
        };
        if !visible || placed != Some(target) {
            crate::platform::show_bar(hwnd, target);
            placed = Some(target);
            visible = true;
        }
    }
    let ended = SHOWN.lock().unwrap().end(showing);
    if ended {
        if let Some(window) = app.get_webview_window(LABEL) {
            let _ = window.close();
        }
    }
}

fn open(app: &AppHandle) -> Option<isize> {
    if let Some(window) = app.get_webview_window(LABEL) {
        return Some(native(&window)).filter(|hwnd| *hwnd != 0);
    }
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("index.html".into()))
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
        .focusable(false)
        .visible(false)
        .build()
        .ok()?;
    let hwnd = native(&window);
    crate::platform::keep_unfocused(hwnd);
    Some(hwnd).filter(|hwnd| *hwnd != 0)
}

#[cfg(windows)]
fn native(window: &tauri::WebviewWindow) -> isize {
    window.hwnd().map_or(0, |hwnd| hwnd.0 as isize)
}

#[cfg(not(windows))]
fn native(_window: &tauri::WebviewWindow) -> isize {
    0
}

pub type Rect = (i32, i32, i32, i32);

fn monitors(app: &AppHandle) -> Vec<(Rect, f64)> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let (position, size) = (m.position(), m.size());
            let rect = (
                position.x,
                position.y,
                i32::try_from(size.width).unwrap_or(i32::MAX),
                i32::try_from(size.height).unwrap_or(i32::MAX),
            );
            (rect, m.scale_factor())
        })
        .collect()
}

fn place(game: Rect, monitors: &[(Rect, f64)]) -> Option<Rect> {
    let (cx, cy) = (game.0 + game.2 / 2, game.1 + game.3 / 2);
    let contains = |r: &Rect| cx >= r.0 && cx < r.0 + r.2 && cy >= r.1 && cy < r.1 + r.3;
    let overlap = |r: &Rect| {
        let w = (game.0 + game.2).min(r.0 + r.2) - game.0.max(r.0);
        let h = (game.1 + game.3).min(r.1 + r.3) - game.1.max(r.1);
        i64::from(w.max(0)) * i64::from(h.max(0))
    };
    let (screen, scale) = monitors
        .iter()
        .find(|(r, _)| contains(r))
        .or_else(|| monitors.iter().max_by_key(|(r, _)| overlap(r)))?;
    let px = |logical: f64| (logical * scale).round() as i32;
    let (width, height) = (px(WIDTH).min(screen.2), px(HEIGHT));
    Some((
        screen.0 + (screen.2 - width) / 2,
        screen.1 + px(TOP_GAP),
        width,
        height,
    ))
}

#[test]
fn the_bar_sits_at_the_top_middle_of_the_games_screen() {
    let left = ((0, 0, 1920, 1080), 1.0);
    let right = ((1920, -200, 2560, 1440), 1.5);
    assert_eq!(
        place((1920, -200, 2560, 1440), &[left, right]),
        Some((1920 + (2560 - 780) / 2, -200 + 18, 780, 60))
    );
    assert_eq!(
        place((100, 100, 1280, 720), &[left, right]),
        Some(((1920 - 520) / 2, 12, 520, 40))
    );
    assert_eq!(
        place((1800, 1000, 400, 400), &[left, right]).map(|r| r.0),
        Some(1920 + (2560 - 780) / 2)
    );
    assert_eq!(place((0, 0, 10, 10), &[]), None);
}

#[test]
fn the_version_is_short() {
    assert_eq!(
        build_label(Some("0123456789abcdef0123456789abcdef01234567\n")),
        Some("0123456".into())
    );
    assert_eq!(build_label(Some("v1.4.2")), Some("v1.4.2".into()));
    assert_eq!(build_label(Some("local")), None);
    assert_eq!(build_label(Some("  ")), None);
    assert_eq!(build_label(None), None);
}

#[test]
fn a_restart_keeps_the_bar_and_its_choice() {
    let info = |name: &str| Info {
        name: name.into(),
        build: None,
        started_at: 1,
        stopping: false,
        hotkey: false,
        collapse: false,
        steps: false,
    };
    let mut shown = Showing::new();
    let first = shown.begin(info("a"));
    shown.hidden = true;
    let second = shown.begin(info("a"));
    assert!(shown.hidden, "hidden stays hidden across a restart");
    assert!(
        !shown.end(first),
        "the old watcher leaves the new one's bar"
    );
    assert!(shown.current(second));
    assert!(shown.end(second));
    assert!(shown.info.is_none() && !shown.hidden);
    let mut shown = Showing::new();
    shown.hidden = true;
    let third = shown.begin(info("b"));
    assert!(!shown.hidden && shown.current(third));
}

#[test]
fn a_collapse_brings_a_hidden_bar_back_once_a_session() {
    let info = Info {
        name: "a".into(),
        build: None,
        started_at: 1,
        stopping: false,
        hotkey: true,
        collapse: false,
        steps: false,
    };
    let mut shown = Showing::new();
    shown.begin(info.clone());
    shown.hidden = true;
    *SHOWN.lock().unwrap() = shown;
    set_collapse(true, true);
    assert!(!SHOWN.lock().unwrap().hidden);
    let now = SHOWN.lock().unwrap().info.clone().unwrap();
    assert!(now.collapse && now.steps);
    SHOWN.lock().unwrap().hidden = true;
    set_collapse(true, true);
    assert!(
        SHOWN.lock().unwrap().hidden,
        "hidden again by the player, it stays hidden"
    );
    set_collapse(false, true);
    assert_eq!(SHOWN.lock().unwrap().info.as_ref(), Some(&info));
    set_collapse(true, false);
    assert!(
        SHOWN.lock().unwrap().hidden,
        "a second fall in the same session does not bring it back"
    );
    let now = SHOWN.lock().unwrap().info.clone().unwrap();
    assert!(now.collapse && !now.steps);
    let showing = SHOWN.lock().unwrap().generation;
    assert!(SHOWN.lock().unwrap().end(showing));
    SHOWN.lock().unwrap().begin(info.clone());
    SHOWN.lock().unwrap().hidden = true;
    set_collapse(true, false);
    assert!(
        !SHOWN.lock().unwrap().hidden,
        "the next session's first fall does"
    );
    *SHOWN.lock().unwrap() = Showing::new();
}
