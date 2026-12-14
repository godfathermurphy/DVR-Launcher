use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use regex::Regex;
use serde::Serialize;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "start-hold";

const POLL: Duration = Duration::from_millis(200);
const ENOUGH: u64 = 300;
const LOOK_FOR: f64 = 240.0;
const QUIET: f64 = 40.0;
const STALL: f64 = 90.0;
const LONGEST: f64 = 2.0 * 60.0 * 60.0;
const FADE: Duration = Duration::from_millis(500);

const READY: [&str; 3] = [
    "startup queue drained",
    "the title gets its input",
    "it was held until every queued pipeline was made",
];
const QUEUED: &str = "those of the title's creations in earlier runs are queued";

static APP: OnceLock<AppHandle> = OnceLock::new();
static SHOWN: Mutex<Option<Info>> = Mutex::new(None);
static PLACED: Mutex<Option<Rect>> = Mutex::new(None);
static AIM: Mutex<Option<([f64; 4], f64)>> = Mutex::new(None);
static CURRENT: AtomicU64 = AtomicU64::new(0);
static SKIP: AtomicBool = AtomicBool::new(false);
static VISIBLE: AtomicBool = AtomicBool::new(false);

pub type Rect = (i32, i32, i32, i32);

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Info {
    name: String,
    made: u64,
    total: u64,
    left_secs: Option<u64>,
    keys: bool,
    ending: bool,
}

fn pattern(cell: &'static OnceLock<Regex>, text: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(text).expect("hold pattern"))
}

#[derive(Clone, Default)]
pub(crate) struct Signals {
    clock: Option<Instant>,
    queued: Option<u64>,
    making: Option<u64>,
    made: u64,
    counted_at: Option<Instant>,
    ready: bool,
    eta: crate::progress::Eta,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Reading {
    pub making: Option<u64>,
    pub queued: Option<u64>,
    pub made: u64,
    pub ready: bool,
    pub quiet_for: Option<f64>,
    pub left_secs: Option<u64>,
}

impl Signals {
    pub(crate) fn observe(&mut self, raw: &str) {
        if !raw.contains("pipeline") {
            return;
        }
        let line = crate::telemetry::strip_ansi(raw);
        let line = line.as_ref();
        if line.contains("_gpu::host") {
            static MAKING: OnceLock<Regex> = OnceLock::new();
            if let Some(making) = pattern(&MAKING, r"\((\d+) being made\)")
                .captures(line)
                .and_then(|m| m[1].parse::<u64>().ok())
            {
                self.count(making, Instant::now());
            }
            return;
        }
        if READY.iter().any(|mark| line.contains(mark)) {
            self.ready = true;
            return;
        }
        if line.contains(QUEUED) {
            static QUEUED_N: OnceLock<Regex> = OnceLock::new();
            if let Some(queued) = pattern(&QUEUED_N, r"\bqueued=(\d+)")
                .captures(line)
                .and_then(|m| m[1].parse().ok())
            {
                self.queued = Some(queued);
            }
        }
    }

    fn count(&mut self, making: u64, now: Instant) {
        match self.making {
            None => self.made = self.queued.unwrap_or(0).saturating_sub(making),
            Some(before) => self.made += before.saturating_sub(making),
        }
        self.making = Some(making);
        self.counted_at = Some(now);
        let at = now
            .saturating_duration_since(*self.clock.get_or_insert(now))
            .as_secs_f64();
        self.eta.note(
            at,
            crate::progress::Phase::Pipelines,
            self.made,
            self.made + making,
        );
    }

    pub(crate) fn reading(&self) -> Reading {
        let now = Instant::now();
        Reading {
            making: self.making,
            queued: self.queued,
            made: self.made,
            ready: self.ready,
            quiet_for: self
                .counted_at
                .map(|at| now.saturating_duration_since(at).as_secs_f64()),
            left_secs: self
                .clock
                .and_then(|clock| {
                    self.eta
                        .left(now.saturating_duration_since(clock).as_secs_f64())
                })
                .map(|secs| secs.ceil() as u64),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Wait,
    Hold,
    Free(Why),
    Never,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Ready,
    Made,
    Skipped,
    Quiet,
    Stalled,
    Longest,
}

impl Why {
    fn told(self) -> &'static str {
        match self {
            Why::Ready => "the port says the title has its pipelines",
            Why::Made => "every queued pipeline is made",
            Why::Skipped => "skipped with Esc or Play now",
            Why::Quiet => "the port stopped counting",
            Why::Stalled => "the count stopped going down",
            Why::Longest => "it ran for the longest time allowed",
        }
    }
}

#[derive(Default)]
struct Judge {
    held_at: Option<f64>,
    lowest: Option<(u64, f64)>,
}

impl Judge {
    fn step(&mut self, now: f64, r: &Reading, window: bool, skipped: bool) -> Step {
        let waiting = r.making.or(r.queued).unwrap_or(0);
        let Some(held_at) = self.held_at else {
            if r.ready || now > LOOK_FOR {
                return Step::Never;
            }
            if !window || waiting < ENOUGH {
                return Step::Wait;
            }
            self.held_at = Some(now);
            self.lowest = Some((waiting, now));
            return Step::Hold;
        };
        if skipped {
            return Step::Free(Why::Skipped);
        }
        if r.ready {
            return Step::Free(Why::Ready);
        }
        if r.making == Some(0) {
            return Step::Free(Why::Made);
        }
        let quiet = match r.quiet_for {
            Some(quiet) => quiet > QUIET,
            None => now - held_at > QUIET,
        };
        if quiet {
            return Step::Free(Why::Quiet);
        }
        match self.lowest {
            Some((lowest, _)) if waiting < lowest => self.lowest = Some((waiting, now)),
            Some((_, since)) if now - since > STALL => return Step::Free(Why::Stalled),
            _ => {}
        }
        if now - held_at > LONGEST {
            return Step::Free(Why::Longest);
        }
        Step::Hold
    }
}

pub fn init(app: AppHandle) {
    let _ = APP.set(app);
}

pub fn info() -> Option<Info> {
    SHOWN.lock().unwrap().clone()
}

pub fn showing() -> bool {
    VISIBLE.load(Ordering::Relaxed)
}

pub fn skip() {
    SKIP.store(true, Ordering::Relaxed);
}

pub fn button(rect: [f64; 4], scale: f64) {
    let scale = if scale.is_finite() && scale > 0.0 {
        scale.min(8.0)
    } else {
        1.0
    };
    if !rect
        .iter()
        .all(|v| v.is_finite() && (0.0..=20000.0).contains(v))
    {
        return;
    }
    *AIM.lock().unwrap() = Some((rect, scale));
    aim();
}

fn aim() {
    let placed = *PLACED.lock().unwrap();
    let wanted = *AIM.lock().unwrap();
    hooks::button(match (placed, wanted) {
        (Some(placed), Some((rect, scale))) => on_screen(placed, rect, scale),
        _ => (0, 0, 0, 0),
    });
}

fn on_screen(placed: Rect, rect: [f64; 4], scale: f64) -> Rect {
    let px = |v: f64| (v * scale).round() as i32;
    (
        placed.0 + px(rect[0]),
        placed.1 + px(rect[1]),
        px(rect[2]),
        px(rect[3]),
    )
}

pub fn follow(
    pid: u32,
    name: String,
    quit: crate::quit_hotkey::Setting,
    read: impl Fn() -> Option<Reading> + Send + 'static,
    log: impl Fn(String) + Send + 'static,
) {
    if !cfg!(windows) {
        return;
    }
    let Some(app) = APP.get().cloned() else {
        return;
    };
    let me = CURRENT.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || watch(&app, pid, me, &name, quit, &read, &log));
}

fn current(me: u64) -> bool {
    CURRENT.load(Ordering::Relaxed) == me
}

fn watch(
    app: &AppHandle,
    pid: u32,
    me: u64,
    name: &str,
    quit: crate::quit_hotkey::Setting,
    read: &impl Fn() -> Option<Reading>,
    log: &impl Fn(String),
) {
    let began = Instant::now();
    let mut judge = Judge::default();
    let mut window: Option<isize> = None;
    let mut placed: Option<Rect> = None;
    let mut visible = false;
    SKIP.store(false, Ordering::Relaxed);
    let held_from = loop {
        std::thread::sleep(POLL);
        if !current(me) {
            return;
        }
        let Some(reading) = read() else {
            return;
        };
        let game = crate::fullscreen::game_rect(pid);
        let now = began.elapsed().as_secs_f64();
        match judge.step(now, &reading, game.is_some(), false) {
            Step::Wait => continue,
            Step::Never | Step::Free(_) => return,
            Step::Hold => break reading,
        }
    };
    let held = Instant::now();
    *AIM.lock().unwrap() = None;
    let keys = hooks::start(pid, quit.0);
    log(format!(
        "Holding the controls until the port has made its pipelines ({} waiting){}. Esc or Play now skips it.",
        held_from.making.or(held_from.queued).unwrap_or(0),
        if keys { "" } else { "; keyboard and mouse could not be held, only covered" }
    ));
    let why = loop {
        if !current(me) {
            break None;
        }
        let Some(reading) = read() else {
            break None;
        };
        let skipped = SKIP.swap(false, Ordering::Relaxed) || hooks::skipped();
        let game = crate::fullscreen::game_rect(pid);
        let now = began.elapsed().as_secs_f64();
        if let Step::Free(why) = judge.step(now, &reading, game.is_some(), skipped) {
            break Some(why);
        }
        let making = reading.making.or(reading.queued).unwrap_or(0);
        *SHOWN.lock().unwrap() = Some(Info {
            name: name.to_string(),
            made: reading.made,
            total: reading.made + making,
            left_secs: reading.left_secs,
            keys,
            ending: false,
        });
        let ours = window.unwrap_or(0);
        if ours != 0 && crate::platform::is_front(ours) {
            crate::fullscreen::focus_game(pid);
        }
        let front = crate::platform::in_front(pid, ours);
        match game
            .filter(|_| front)
            .and_then(|game| cover(game, &monitors(app)))
        {
            Some(target) => {
                if window.is_none() {
                    window = open(app);
                }
                if let Some(hwnd) = window {
                    if !visible || placed != Some(target) {
                        *PLACED.lock().unwrap() = Some(target);
                        aim();
                        crate::platform::show_bar(hwnd, target);
                        placed = Some(target);
                        visible = true;
                        VISIBLE.store(true, Ordering::Relaxed);
                    }
                }
            }
            None => {
                if visible {
                    if let Some(hwnd) = window {
                        crate::platform::hide_bar(hwnd);
                    }
                    visible = false;
                    VISIBLE.store(false, Ordering::Relaxed);
                }
            }
        }
        std::thread::sleep(POLL);
    };
    if current(me) {
        hooks::stop();
    }
    if let Some(why) = why {
        log(format!(
            "Controls are back after {} s: {}.",
            held.elapsed().as_secs(),
            why.told()
        ));
    }
    if !current(me) {
        return;
    }
    if let Some(info) = SHOWN.lock().unwrap().as_mut() {
        info.ending = true;
    }
    if visible {
        std::thread::sleep(FADE);
    }
    if current(me) {
        *SHOWN.lock().unwrap() = None;
        *PLACED.lock().unwrap() = None;
        *AIM.lock().unwrap() = None;
        VISIBLE.store(false, Ordering::Relaxed);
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
        .inner_size(960.0, 540.0)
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

fn monitors(app: &AppHandle) -> Vec<Rect> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let (position, size) = (m.position(), m.size());
            (
                position.x,
                position.y,
                i32::try_from(size.width).unwrap_or(i32::MAX),
                i32::try_from(size.height).unwrap_or(i32::MAX),
            )
        })
        .collect()
}

fn cover(game: Rect, monitors: &[Rect]) -> Option<Rect> {
    if game.2 <= 0 || game.3 <= 0 {
        return None;
    }
    let (cx, cy) = (game.0 + game.2 / 2, game.1 + game.3 / 2);
    let screen = monitors
        .iter()
        .find(|r| cx >= r.0 && cx < r.0 + r.2 && cy >= r.1 && cy < r.1 + r.3)?;
    let left = game.0.max(screen.0);
    let top = game.1.max(screen.1);
    let right = (game.0 + game.2).min(screen.0 + screen.2);
    let bottom = (game.1 + game.3).min(screen.1 + screen.3);
    (right > left && bottom > top).then_some((left, top, right - left, bottom - top))
}

#[cfg(windows)]
mod hooks {
    use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU8, Ordering};
    use std::time::Duration;

    use windows_sys::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId, PeekMessageW,
        PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, KBDLLHOOKSTRUCT, LLKHF_ALTDOWN,
        MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_KEYDOWN, WM_KEYUP,
        WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEWHEEL,
        WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_XBUTTONDOWN,
        WM_XBUTTONUP,
    };

    static LOCKED: AtomicBool = AtomicBool::new(false);
    static SKIPPED: AtomicBool = AtomicBool::new(false);
    static GAME: AtomicU32 = AtomicU32::new(0);
    static THREAD: AtomicU32 = AtomicU32::new(0);
    static QUIT: AtomicU32 = AtomicU32::new(0);
    static BUTTONS: AtomicU8 = AtomicU8::new(0);
    static BUTTON: [AtomicI32; 4] = [
        AtomicI32::new(0),
        AtomicI32::new(0),
        AtomicI32::new(0),
        AtomicI32::new(0),
    ];
    static KEYS: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];

    const ESCAPE: u32 = 0x1B;

    pub(super) fn start(pid: u32, quit: Option<crate::quit_hotkey::Combo>) -> bool {
        stop();
        GAME.store(pid, Ordering::Relaxed);
        QUIT.store(quit.map_or(0, pack), Ordering::Relaxed);
        for key in &KEYS {
            key.store(false, Ordering::Relaxed);
        }
        BUTTONS.store(0, Ordering::Relaxed);
        SKIPPED.store(false, Ordering::Relaxed);
        for edge in &BUTTON {
            edge.store(0, Ordering::Relaxed);
        }
        LOCKED.store(true, Ordering::Relaxed);
        let (sent, got) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let mut msg: MSG = std::mem::zeroed();
            PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            let keys_hook =
                SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), std::ptr::null_mut(), 0);
            let mouse_hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), std::ptr::null_mut(), 0);
            let hooked = !keys_hook.is_null() && !mouse_hook.is_null();
            let _ = sent.send((GetCurrentThreadId(), hooked));
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
            for hook in [keys_hook, mouse_hook] {
                if !hook.is_null() {
                    UnhookWindowsHookEx(hook);
                }
            }
        });
        match got.recv_timeout(Duration::from_secs(2)) {
            Ok((thread, hooked)) => {
                THREAD.store(thread, Ordering::Relaxed);
                if !hooked {
                    stop();
                }
                hooked
            }
            Err(_) => {
                LOCKED.store(false, Ordering::Relaxed);
                false
            }
        }
    }

    pub(super) fn stop() {
        LOCKED.store(false, Ordering::Relaxed);
        let thread = THREAD.swap(0, Ordering::Relaxed);
        if thread != 0 {
            for _ in 0..20 {
                if unsafe { PostThreadMessageW(thread, WM_QUIT, 0, 0) } != 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }

    pub(super) fn skipped() -> bool {
        SKIPPED.swap(false, Ordering::Relaxed)
    }

    pub(super) fn button(rect: super::Rect) {
        let (left, top, width, height) = rect;
        for (edge, value) in
            BUTTON
                .iter()
                .zip([left, top, left + width.max(0), top + height.max(0)])
        {
            edge.store(value, Ordering::Relaxed);
        }
    }

    fn pack(combo: crate::quit_hotkey::Combo) -> u32 {
        u32::from(combo.key)
            | (u32::from(combo.ctrl) << 16)
            | (u32::from(combo.alt) << 17)
            | (u32::from(combo.shift) << 18)
            | (1 << 19)
    }

    fn down(key: i32) -> bool {
        let state = unsafe { GetAsyncKeyState(key) };
        state < 0
    }

    fn game_in_front() -> bool {
        let game = GAME.load(Ordering::Relaxed);
        unsafe {
            let front = GetForegroundWindow();
            if front.is_null() || game == 0 {
                return false;
            }
            let mut owner = 0u32;
            GetWindowThreadProcessId(front, &mut owner);
            owner == game
        }
    }

    fn passes(key: u32, alt: bool) -> bool {
        if alt || matches!(key, 0x10..=0x12 | 0xA0..=0xA5 | 0x5B | 0x5C | 0x2C | 0xA6..=0xB7) {
            return true;
        }
        if down(0x5B) || down(0x5C) {
            return true;
        }
        let ctrl = down(0x11);
        if key == ESCAPE && ctrl {
            return true;
        }
        let quit = QUIT.load(Ordering::Relaxed);
        quit != 0
            && key == quit & 0xFFFF
            && ctrl == ((quit >> 16) & 1 == 1)
            && down(0x12) == ((quit >> 17) & 1 == 1)
            && down(0x10) == ((quit >> 18) & 1 == 1)
    }

    unsafe extern "system" fn keyboard(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let info = &*(lparam as *const KBDLLHOOKSTRUCT);
            let message = wparam as u32;
            let key = info.vkCode & 0xFF;
            let slot = &KEYS[key as usize];
            if message == WM_KEYUP || message == WM_SYSKEYUP {
                if slot.swap(false, Ordering::Relaxed) {
                    return 1;
                }
            } else if (message == WM_KEYDOWN || message == WM_SYSKEYDOWN)
                && LOCKED.load(Ordering::Relaxed)
                && game_in_front()
                && !passes(key, info.flags & LLKHF_ALTDOWN != 0)
            {
                if key == ESCAPE {
                    SKIPPED.store(true, Ordering::Relaxed);
                }
                slot.store(true, Ordering::Relaxed);
                return 1;
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }

    fn bit(message: u32) -> Option<(u8, bool)> {
        match message {
            WM_LBUTTONDOWN => Some((1, true)),
            WM_LBUTTONUP => Some((1, false)),
            WM_RBUTTONDOWN => Some((2, true)),
            WM_RBUTTONUP => Some((2, false)),
            WM_MBUTTONDOWN => Some((4, true)),
            WM_MBUTTONUP => Some((4, false)),
            WM_XBUTTONDOWN => Some((8, true)),
            WM_XBUTTONUP => Some((8, false)),
            _ => None,
        }
    }

    fn on_button(x: i32, y: i32) -> bool {
        let [left, top, right, bottom] = [0, 1, 2, 3].map(|i| BUTTON[i].load(Ordering::Relaxed));
        right > left && bottom > top && x >= left && x < right && y >= top && y < bottom
    }

    unsafe extern "system" fn mouse(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if code >= 0 {
            let info = &*(lparam as *const MSLLHOOKSTRUCT);
            let message = wparam as u32;
            let held = || LOCKED.load(Ordering::Relaxed) && game_in_front();
            match bit(message) {
                Some((bit, false)) => {
                    if BUTTONS.fetch_and(!bit, Ordering::Relaxed) & bit != 0 {
                        return 1;
                    }
                }
                Some((bit, true)) if held() => {
                    if bit == 1 && on_button(info.pt.x, info.pt.y) {
                        SKIPPED.store(true, Ordering::Relaxed);
                    }
                    BUTTONS.fetch_or(bit, Ordering::Relaxed);
                    return 1;
                }
                None if (message == WM_MOUSEWHEEL || message == WM_MOUSEHWHEEL) && held() => {
                    return 1;
                }
                _ => {}
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
    }
}

#[cfg(not(windows))]
mod hooks {
    pub(super) fn start(_pid: u32, _quit: Option<crate::quit_hotkey::Combo>) -> bool {
        false
    }
    pub(super) fn stop() {}
    pub(super) fn skipped() -> bool {
        false
    }
    pub(super) fn button(_rect: super::Rect) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host(making: u64) -> String {
        format!("\x1b[2m2026\x1b[0m INFO larp_gpu::host: 31.0 fps, 32.3 ms/frame (1.0 ms preparing), 11 draws/frame; dropped per frame: 0 without a host pipeline ({making} being made), 0 indirect executions")
    }

    #[test]
    fn the_ports_lines_are_read() {
        let mut signals = Signals::default();
        signals.observe("INFO larp_gpu::pipeline::make: pipelines: those of the title's creations in earlier runs are queued listed=93849 drawn_only=false queued=93849 ms=812");
        assert_eq!(signals.reading().queued, Some(93849));
        signals.observe(&host(93728));
        let first = signals.reading();
        assert_eq!((first.making, first.made), (Some(93728), 121));
        signals.observe(&host(40823));
        assert_eq!(signals.reading().made, 93849 - 40823);
        signals.observe(&host(41000));
        let more = signals.reading();
        assert_eq!(
            (more.making, more.made),
            (Some(41000), 93849 - 40823),
            "new work adds to the total, not to what is made"
        );
        assert!(!more.ready);
        signals.observe("INFO larp_gpu::host: mod loaded (3 being made)");
        assert_eq!(
            signals.reading().making,
            Some(41000),
            "only the host's count"
        );
        signals.observe("INFO larp::mods: pipeline (5 being made)");
        assert_eq!(signals.reading().making, Some(41000));
        for ready in [
            "INFO larp_gpu::pipeline::make: pipelines: startup queue drained, switching to steady workers made=12",
            "INFO larp_gpu::pipeline::make: pipelines: every queued one is made, the title gets its input made=94461",
            "INFO larp_gpu::pipeline::make: pipelines: the title's render phases are built, it was held until every queued pipeline was made ms=9",
        ] {
            let mut signals = Signals::default();
            signals.observe(ready);
            assert!(signals.reading().ready, "{ready}");
        }
    }

    fn reading(making: Option<u64>, quiet_for: Option<f64>) -> Reading {
        Reading {
            making,
            quiet_for,
            ..Reading::default()
        }
    }

    #[test]
    fn it_holds_only_for_a_real_queue_once_the_window_is_up() {
        let mut judge = Judge::default();
        assert_eq!(
            judge.step(1.0, &reading(Some(90000), Some(0.0)), false, false),
            Step::Wait
        );
        assert_eq!(
            judge.step(2.0, &reading(Some(12), Some(0.0)), true, false),
            Step::Wait
        );
        assert_eq!(
            judge.step(3.0, &reading(Some(90000), Some(0.0)), true, false),
            Step::Hold
        );
        let mut late = Judge::default();
        assert_eq!(
            late.step(
                LOOK_FOR + 1.0,
                &reading(Some(90000), Some(0.0)),
                true,
                false
            ),
            Step::Never
        );
        let mut ready = Judge::default();
        let done = Reading {
            ready: true,
            ..reading(Some(90000), Some(0.0))
        };
        assert_eq!(ready.step(1.0, &done, true, false), Step::Never);
        let mut queued = Judge::default();
        let listed = Reading {
            queued: Some(5000),
            ..Reading::default()
        };
        assert_eq!(queued.step(1.0, &listed, true, false), Step::Hold);
        assert_eq!(
            queued.step(QUIET + 2.0, &listed, true, false),
            Step::Free(Why::Quiet)
        );
    }

    #[test]
    fn it_lets_go_when_done_skipped_quiet_or_stuck() {
        let held = || {
            let mut judge = Judge::default();
            assert_eq!(
                judge.step(0.0, &reading(Some(50000), Some(0.0)), true, false),
                Step::Hold
            );
            judge
        };
        assert_eq!(
            held().step(5.0, &reading(Some(0), Some(0.0)), true, false),
            Step::Free(Why::Made)
        );
        assert_eq!(
            held().step(5.0, &reading(Some(40000), Some(0.0)), true, true),
            Step::Free(Why::Skipped)
        );
        let ready = Reading {
            ready: true,
            ..reading(Some(10), Some(0.0))
        };
        assert_eq!(
            held().step(5.0, &ready, true, false),
            Step::Free(Why::Ready)
        );
        assert_eq!(
            held().step(60.0, &reading(Some(40000), Some(QUIET + 1.0)), true, false),
            Step::Free(Why::Quiet)
        );
        let mut stuck = held();
        assert_eq!(
            stuck.step(10.0, &reading(Some(40000), Some(1.0)), true, false),
            Step::Hold
        );
        assert_eq!(
            stuck.step(
                10.0 + STALL - 1.0,
                &reading(Some(40000), Some(1.0)),
                true,
                false
            ),
            Step::Hold
        );
        assert_eq!(
            stuck.step(
                10.0 + STALL + 1.0,
                &reading(Some(40000), Some(1.0)),
                true,
                false
            ),
            Step::Free(Why::Stalled)
        );
        let mut moving = held();
        let mut left = 50000;
        let mut at = 0.0;
        while at < LONGEST - 10.0 {
            at += 60.0;
            left -= 1;
            assert_eq!(
                moving.step(at, &reading(Some(left), Some(1.0)), true, false),
                Step::Hold
            );
        }
        assert_eq!(
            moving.step(
                LONGEST + 1.0,
                &reading(Some(left - 1), Some(1.0)),
                true,
                false
            ),
            Step::Free(Why::Longest)
        );
        assert_eq!(
            held().step(5.0, &reading(Some(40000), Some(0.0)), false, false),
            Step::Hold,
            "the hold stays while the game is behind another window"
        );
    }

    #[test]
    fn the_play_now_button_is_found_on_the_screen() {
        assert_eq!(
            on_screen((1920, -200, 2560, 1440), [100.0, 50.5, 120.0, 44.0], 1.5),
            (1920 + 150, -200 + 76, 180, 66)
        );
        assert_eq!(
            on_screen((0, 0, 1920, 1080), [10.0, 20.0, 30.0, 40.0], 1.0),
            (10, 20, 30, 40)
        );
    }

    #[test]
    fn the_cover_sits_on_the_games_screen() {
        let screens = [(0, 0, 1920, 1080), (1920, -200, 2560, 1440)];
        assert_eq!(
            cover((0, 0, 1920, 1080), &screens),
            Some((0, 0, 1920, 1080))
        );
        assert_eq!(
            cover((1920, -200, 2560, 1440), &screens),
            Some((1920, -200, 2560, 1440))
        );
        assert_eq!(
            cover((100, 100, 1280, 720), &screens),
            Some((100, 100, 1280, 720))
        );
        assert_eq!(
            cover((-8, -8, 1936, 1096), &screens),
            Some((0, 0, 1920, 1080))
        );
        assert_eq!(cover((0, 0, 0, 0), &screens), None);
        assert_eq!(cover((5000, 5000, 100, 100), &screens), None);
    }
}
