use std::borrow::Cow;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::http::{Request, Response};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "splash";
pub const SCHEME: &str = "vilsplash";

const FADE_IN_MS: u64 = 700;
const FADE_OUT_MS: u64 = 900;
const SETTLE: Duration = Duration::from_millis(1500);
const FRAME_WAIT: Duration = Duration::from_secs(4);
const LONGEST: Duration = Duration::from_secs(180);

static APP: OnceLock<AppHandle> = OnceLock::new();
static SHOWN: Mutex<Showing> = Mutex::new(Showing::new());
static DISMISSED: AtomicBool = AtomicBool::new(false);

type Picture = (Vec<u8>, &'static str, String);

struct Showing {
    generation: u64,
    picture: Option<Picture>,
    closing: bool,
}

impl Showing {
    const fn new() -> Self {
        Self {
            generation: 0,
            picture: None,
            closing: false,
        }
    }

    fn begin(&mut self, picture: Picture) -> u64 {
        self.generation += 1;
        self.picture = Some(picture);
        self.generation
    }

    fn current(&self, showing: u64) -> bool {
        self.generation == showing
    }

    fn end(&mut self, showing: u64) -> bool {
        if !self.current(showing) {
            return false;
        }
        self.picture = None;
        self.closing = true;
        true
    }
}

pub fn init(app: AppHandle) {
    let _ = APP.set(app);
}

fn splash_of(config: &str) -> Option<(String, String)> {
    let start = config.find("<ShellVisuals")?;
    let tag = &config[start..];
    let tag = &tag[..tag.find('>')?];
    let attribute = |name: &str| {
        let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        let value = &tag[at..];
        Some(value[..value.find('"')?].to_string())
    };
    let picture = attribute("SplashScreenImage")?;
    let safe = !picture.is_empty()
        && !picture.contains("..")
        && !picture.contains(':')
        && !picture.starts_with(['/', '\\']);
    if !safe {
        return None;
    }
    let colour = attribute("BackgroundColor")
        .filter(|c| {
            c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|d| d.is_ascii_hexdigit())
        })
        .unwrap_or_else(|| "#000000".into());
    Some((picture, colour))
}

fn kind_of(file: &Path) -> Option<&'static str> {
    match file.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        _ => None,
    }
}

pub fn cover_start(
    game_dir: &Path,
    pid: u32,
    fullscreen: bool,
    running: impl Fn() -> bool + Send + 'static,
) {
    if !cfg!(windows) {
        return;
    }
    let Some(app) = APP.get().cloned() else {
        return;
    };
    let Some((name, colour)) = std::fs::read_to_string(game_dir.join("MicrosoftGame.Config"))
        .ok()
        .as_deref()
        .and_then(splash_of)
    else {
        return;
    };
    let file = game_dir.join(name);
    let (Some(kind), Ok(bytes)) = (kind_of(&file), std::fs::read(&file)) else {
        return;
    };
    let showing = {
        let mut shown = SHOWN.lock().unwrap();
        DISMISSED.store(false, Ordering::Relaxed);
        shown.begin((bytes, kind, colour))
    };
    std::thread::spawn(move || {
        let Some(window) = open(&app) else {
            SHOWN.lock().unwrap().end(showing);
            return;
        };
        wait_for_game(pid, fullscreen, &running, showing);
        {
            let shown = SHOWN.lock().unwrap();
            if !shown.current(showing) {
                return;
            }
            let _ = window.eval("document.documentElement.classList.add('out')");
        }
        std::thread::sleep(Duration::from_millis(FADE_OUT_MS + 100));
        let mut shown = SHOWN.lock().unwrap();
        if shown.end(showing) {
            let _ = window.close();
        }
    });
}

fn open(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    let closing = SHOWN.lock().unwrap().closing;
    if let Some(window) = app.get_webview_window(LABEL) {
        if !closing {
            let _ = window.eval("location.reload()");
            return Some(window);
        }
        let since = Instant::now();
        while app.get_webview_window(LABEL).is_some() {
            if since.elapsed() >= Duration::from_secs(3) {
                return None;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    SHOWN.lock().unwrap().closing = false;
    let url = format!("http://{SCHEME}.localhost/").parse().ok()?;
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::CustomProtocol(url))
        .title(crate::brand::NAME)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .visible(false)
        .build()
        .ok()?;
    let monitor = app
        .primary_monitor()
        .ok()
        .flatten()
        .or_else(|| window.current_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let _ = window.set_position(*monitor.position());
        let _ = window.set_size(*monitor.size());
    }
    let _ = window.show();
    Some(window)
}

fn wait_for_game(pid: u32, fullscreen: bool, running: &impl Fn() -> bool, showing: u64) {
    let started = Instant::now();
    std::thread::sleep(Duration::from_millis(FADE_IN_MS));
    let mut shown: Option<Instant> = None;
    let mut ready: Option<Instant> = None;
    while started.elapsed() < LONGEST
        && !DISMISSED.load(Ordering::Relaxed)
        && SHOWN.lock().unwrap().current(showing)
        && running()
    {
        match crate::fullscreen::game_window(pid) {
            Some(borderless) => {
                let since = *shown.get_or_insert_with(Instant::now);
                let placed = !fullscreen || borderless || since.elapsed() >= FRAME_WAIT;
                if placed && ready.get_or_insert_with(Instant::now).elapsed() >= SETTLE {
                    return;
                }
            }
            None => {
                shown = None;
                ready = None;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

pub fn serve(request: Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> {
    let reply = |status: u16, kind: &str, body: Vec<u8>| {
        Response::builder()
            .status(status)
            .header("Content-Type", kind)
            .header("Cache-Control", "no-store")
            .body(Cow::Owned(body))
            .unwrap()
    };
    let shown = SHOWN.lock().unwrap();
    match (request.uri().path(), shown.picture.as_ref()) {
        ("/picture", Some((bytes, kind, _))) => reply(200, kind, bytes.clone()),
        ("/", Some((_, _, colour))) => {
            reply(200, "text/html; charset=utf-8", page(colour).into_bytes())
        }
        ("/dismiss", _) => {
            DISMISSED.store(true, Ordering::Relaxed);
            reply(204, "text/plain", Vec::new())
        }
        _ => reply(404, "text/plain", Vec::new()),
    }
}

fn page(colour: &str) -> String {
    format!(
        r#"<!doctype html>
<html><head><meta charset="utf-8"><style>
html,body{{margin:0;height:100%;overflow:hidden;background:transparent;cursor:none;user-select:none}}
#s{{position:fixed;inset:0;background:{colour};opacity:0;
  transition:opacity {FADE_IN_MS}ms cubic-bezier(.33,0,.2,1)}}
#s img{{width:100%;height:100%;object-fit:contain;transform:scale(1.015);
  transition:transform 2400ms cubic-bezier(.16,1,.3,1)}}
.in #s{{opacity:1}}
.in #s img{{transform:none}}
.out #s{{opacity:0;transition:opacity {FADE_OUT_MS}ms cubic-bezier(.65,0,.35,1)}}
@media (prefers-reduced-motion:reduce){{#s img{{transform:none;transition:none}}}}
</style></head><body><div id="s"><img alt="" src="/picture"></div><script>
const img=document.querySelector('img');
const show=()=>requestAnimationFrame(()=>document.documentElement.classList.add('in'));
img.decode().then(show,show);
addEventListener('mousedown',()=>fetch('/dismiss').catch(()=>{{}}));
</script></body></html>"#
    )
}

#[test]
fn reads_the_splash_from_the_game_config() {
    let config = r##"<Game><ShellVisuals DefaultDisplayName="Game" Square150x150Logo="logo.png" BackgroundColor="#1a0b2E" SplashScreenImage="xbs_splash.png" StoreLogo="store.png" /></Game>"##;
    assert_eq!(
        splash_of(config),
        Some(("xbs_splash.png".into(), "#1a0b2E".into()))
    );
    let plain = r#"<ShellVisuals SplashScreenImage="art\splash.png" BackgroundColor="black"/>"#;
    assert_eq!(
        splash_of(plain),
        Some(("art\\splash.png".into(), "#000000".into()))
    );
    for bad in ["..\\up.png", "C:\\x.png", "/etc/x.png", ""] {
        let config = format!(r#"<ShellVisuals SplashScreenImage="{bad}"/>"#);
        assert_eq!(splash_of(&config), None, "{bad}");
    }
    assert_eq!(
        splash_of(r#"<ShellVisuals Square44x44Logo="a.png"/>"#),
        None
    );
    assert_eq!(kind_of(Path::new("a.PNG")), Some("image/png"));
    assert_eq!(kind_of(Path::new("a.gif")), None);
}

#[test]
fn the_page_carries_the_colour_and_fades() {
    let html = page("#123456");
    assert!(html.contains("background:#123456"));
    assert!(html.contains(&format!("{FADE_OUT_MS}ms")));
}

#[test]
fn an_older_showing_never_ends_a_newer_one() {
    let picture = || (vec![1u8], "image/png", "#000000".to_string());
    let mut shown = Showing::new();
    let first = shown.begin(picture());
    assert!(shown.current(first));
    let second = shown.begin(picture());
    assert!(!shown.current(first));
    assert!(
        !shown.end(first),
        "the first showing must leave the second's window"
    );
    assert!(shown.picture.is_some() && !shown.closing);
    assert!(shown.end(second));
    assert!(shown.picture.is_none() && shown.closing);
    let third = shown.begin(picture());
    assert!(!shown.end(second));
    assert!(shown.current(third) && shown.picture.is_some());
}
