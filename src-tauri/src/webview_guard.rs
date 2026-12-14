#![cfg_attr(not(windows), allow(dead_code))]

use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::WebviewWindow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    Page,
    PageStuck,
    Drawing,
    Browser,
    Other(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fix {
    Reload,
    ReloadIn(Duration),
    Reshow,
    Nothing,
}

const RELOAD_GAP: Duration = Duration::from_secs(30);

pub(crate) fn fix_for(failure: Failure, since_last_reload: Option<Duration>) -> Fix {
    match (failure, since_last_reload) {
        (Failure::Page | Failure::PageStuck, Some(gap)) if gap < RELOAD_GAP => {
            Fix::ReloadIn(RELOAD_GAP - gap)
        }
        (Failure::Page | Failure::PageStuck, _) => Fix::Reload,
        (Failure::Drawing, _) => Fix::Reshow,
        (Failure::Browser | Failure::Other(_), _) => Fix::Nothing,
    }
}

pub(crate) fn describe(failure: Failure) -> String {
    match failure {
        Failure::Page => "The launcher's page process stopped; the page was opened again.".into(),
        Failure::PageStuck => {
            "The launcher's page stopped answering; the page was opened again.".into()
        }
        Failure::Drawing => {
            "The launcher's drawing process (GPU) stopped; the window was drawn again.".into()
        }
        Failure::Browser => {
            "The launcher's web view stopped; restart DVR if the window stays empty.".into()
        }
        Failure::Other(kind) => format!("A launcher web view helper stopped (kind {kind})."),
    }
}

static LAST_RELOAD: AtomicU64 = AtomicU64::new(0);

static STALE: AtomicBool = AtomicBool::new(false);

const LOG_MOST: u64 = 256 * 1024;

pub(crate) fn hidden(visible: Option<bool>, minimized: Option<bool>) -> bool {
    !visible.unwrap_or(false) || minimized.unwrap_or(true)
}

fn take_stale() -> bool {
    STALE.swap(false, Ordering::Relaxed)
}

pub(crate) fn record(line: &str) {
    record_in(&crate::launcher::workspace().join("logs"), line);
}

pub(crate) fn record_in(logs: &Path, line: &str) {
    let path = logs.join("window.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > LOG_MOST) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            let half = text.len() / 2;
            let keep = (half..=text.len())
                .find(|&at| text.is_char_boundary(at))
                .unwrap_or(text.len());
            let cut = text[keep..].find('\n').map_or(keep, |at| keep + at + 1);
            let _ = std::fs::write(&path, &text[cut..]);
        }
    }
    if std::fs::create_dir_all(logs).is_err() {
        return;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let stamp = crate::job_log::history_stamp(SystemTime::now());
        let _ = writeln!(file, "{stamp} {}", line.trim());
    }
}
static RELOAD_PLANNED: AtomicBool = AtomicBool::new(false);

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn since_last_reload() -> Option<Duration> {
    match LAST_RELOAD.load(Ordering::Relaxed) {
        0 => None,
        at => Some(Duration::from_secs(now_secs().saturating_sub(at))),
    }
}

#[cfg(windows)]
fn failure_of(kind: i32) -> Failure {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
        COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE,
    };
    match kind {
        k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED.0 => Failure::Page,
        k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED.0 => Failure::Page,
        k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE.0 => {
            Failure::PageStuck
        }
        k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED.0 => Failure::Drawing,
        k if k == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED.0 => Failure::Browser,
        other => Failure::Other(other),
    }
}

pub(crate) fn watch(window: &WebviewWindow, note: Arc<dyn Fn(String) + Send + Sync>) {
    #[cfg(windows)]
    {
        let target = window.clone();
        let _ = window.with_webview(move |webview| {
            use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_PROCESS_FAILED_KIND;
            use webview2_com::ProcessFailedEventHandler;
            let Ok(core) = (unsafe { webview.controller().CoreWebView2() }) else {
                return;
            };
            let handler = ProcessFailedEventHandler::create(Box::new(move |sender, args| {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                if let Some(args) = args {
                    unsafe { args.ProcessFailedKind(&mut kind)? };
                }
                let failure = failure_of(kind.0);
                note(describe(failure));
                match fix_for(failure, since_last_reload()) {
                    Fix::Reload => {
                        LAST_RELOAD.store(now_secs(), Ordering::Relaxed);
                        if let Some(core) = sender {
                            unsafe { core.Reload()? };
                        }
                    }
                    Fix::ReloadIn(wait) => {
                        if !RELOAD_PLANNED.swap(true, Ordering::Relaxed) {
                            note(format!(
                                "It stopped again within 30 s of the last reload, so the page is opened again in {} s.",
                                wait.as_secs().max(1)
                            ));
                            let window = target.clone();
                            std::thread::spawn(move || {
                                std::thread::sleep(wait);
                                let again = window.clone();
                                let planned = window.run_on_main_thread(move || {
                                    RELOAD_PLANNED.store(false, Ordering::Relaxed);
                                    LAST_RELOAD.store(now_secs(), Ordering::Relaxed);
                                    reload(&again);
                                });
                                if planned.is_err() {
                                    RELOAD_PLANNED.store(false, Ordering::Relaxed);
                                }
                            });
                        }
                    }
                    Fix::Reshow => {
                        let window = target.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(1500));
                            let again = window.clone();
                            let _ = window.run_on_main_thread(move || reshow(&again));
                        });
                    }
                    Fix::Nothing => {}
                }
                Ok(())
            }));
            let mut token = 0i64;
            let _ = unsafe { core.add_ProcessFailed(&handler, &mut token) };
        });
    }
    #[cfg(not(windows))]
    let _ = (window, note);
}

#[cfg(windows)]
fn reload(window: &WebviewWindow) {
    let _ = window.with_webview(|webview| unsafe {
        if let Ok(core) = webview.controller().CoreWebView2() {
            let _ = core.Reload();
        }
    });
}

#[cfg(windows)]
pub(crate) fn reshow(window: &WebviewWindow) {
    if hidden(window.is_visible().ok(), window.is_minimized().ok()) {
        STALE.store(true, Ordering::Relaxed);
        return;
    }
    let _ = window.with_webview(|webview| unsafe {
        let controller = webview.controller();
        let _ = controller.SetIsVisible(false);
        let _ = controller.SetIsVisible(true);
        let _ = controller.NotifyParentWindowPositionChanged();
    });
}

pub(crate) fn redraw_if_stale(window: &WebviewWindow) {
    if !take_stale() {
        return;
    }
    record("The window came back after its drawing was lost while hidden; it was drawn again.");
    #[cfg(windows)]
    {
        let window = window.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            let again = window.clone();
            let _ = window.run_on_main_thread(move || reshow(&again));
        });
    }
    #[cfg(not(windows))]
    let _ = window;
}

pub(crate) fn nudge(window: &WebviewWindow) {
    #[cfg(windows)]
    let _ = window.with_webview(|webview| unsafe {
        let _ = webview.controller().NotifyParentWindowPositionChanged();
    });
    #[cfg(not(windows))]
    let _ = window;
}

#[test]
fn a_dead_page_is_opened_again_but_never_in_a_loop() {
    assert_eq!(fix_for(Failure::Page, None), Fix::Reload);
    assert_eq!(
        fix_for(Failure::PageStuck, Some(Duration::from_secs(31))),
        Fix::Reload
    );
    assert_eq!(
        fix_for(Failure::Page, Some(Duration::from_secs(5))),
        Fix::ReloadIn(Duration::from_secs(25))
    );
    assert_eq!(
        fix_for(Failure::PageStuck, Some(Duration::from_secs(29))),
        Fix::ReloadIn(Duration::from_secs(1))
    );
    assert_eq!(
        fix_for(Failure::Page, Some(Duration::from_secs(30))),
        Fix::Reload
    );
}

#[test]
fn a_window_that_was_hidden_is_drawn_when_it_comes_back() {
    assert!(hidden(Some(false), Some(false)));
    assert!(hidden(Some(true), Some(true)));
    assert!(hidden(None, None));
    assert!(!hidden(Some(true), Some(false)));
    STALE.store(true, Ordering::Relaxed);
    assert!(take_stale());
    assert!(!take_stale());
}

#[test]
fn window_events_are_kept_in_a_small_log() {
    let dir = std::env::temp_dir().join(format!("dvr-window-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    record_in(&dir, "first");
    record_in(&dir, "second");
    let text = std::fs::read_to_string(dir.join("window.log")).unwrap();
    assert_eq!(text.lines().count(), 2);
    assert!(text.lines().next().unwrap().ends_with(" first"));
    let big = "x".repeat(1000);
    for _ in 0..300 {
        record_in(&dir, &big);
    }
    let size = std::fs::metadata(dir.join("window.log")).unwrap().len();
    assert!(size <= LOG_MOST + 2000, "{size}");
    let text = std::fs::read_to_string(dir.join("window.log")).unwrap();
    assert!(text
        .lines()
        .all(|l| l.ends_with(&big) || l.ends_with("second") || l.ends_with("first")));
    let _ = std::fs::remove_dir_all(&dir);
    let arabic = "\u{0646}\u{0627}\u{0641}\u{0630}\u{0629} \u{0627}\u{0644}\u{0644}\u{0639}\u{0628}\u{0629} ".repeat(150);
    for _ in 0..200 {
        record_in(&dir, &arabic);
    }
    let size = std::fs::metadata(dir.join("window.log")).unwrap().len();
    assert!(size <= LOG_MOST + 4000, "{size}");
    let text = std::fs::read_to_string(dir.join("window.log")).unwrap();
    assert!(text.lines().count() > 10);
    assert!(text.lines().all(|l| l.ends_with(arabic.trim())));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_lost_drawing_process_redraws_the_window() {
    assert_eq!(fix_for(Failure::Drawing, None), Fix::Reshow);
    assert_eq!(fix_for(Failure::Browser, None), Fix::Nothing);
    assert_eq!(fix_for(Failure::Other(4), None), Fix::Nothing);
}
