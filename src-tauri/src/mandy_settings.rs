use crate::whiskey::{FieldView, Launch};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub(crate) const FILE: &str = "mandy-launch.json";
const PROFILE: &str = "app.mandy.launcher";
const OVERLAY: &str = "RTX40MFG-UI.ini";
const OVERLAY_SEEN: &str = "FirstLaunchMenuShown";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Send {
    Apart,
    Var(&'static str),
    Switch {
        var: &'static str,
        on: Option<&'static str>,
        off: Option<&'static str>,
    },
    Arg(&'static str),
}

pub(crate) struct Field {
    pub key: &'static str,
    pub group: &'static str,
    pub choices: &'static [&'static str],
    default: &'static str,
    send: Send,
}

const fn field(
    key: &'static str,
    group: &'static str,
    choices: &'static [&'static str],
    default: &'static str,
    send: Send,
) -> Field {
    Field {
        key,
        group,
        choices,
        default,
        send,
    }
}

const fn on_unless(key: &'static str, group: &'static str, var: &'static str) -> Field {
    field(
        key,
        group,
        &[],
        "on",
        Send::Switch {
            var,
            on: None,
            off: Some("0"),
        },
    )
}

const fn off_unless(key: &'static str, group: &'static str, var: &'static str) -> Field {
    field(
        key,
        group,
        &[],
        "off",
        Send::Switch {
            var,
            on: Some("1"),
            off: None,
        },
    )
}

pub(crate) const FIELDS: &[Field] = &[
    field(
        "console",
        "play",
        &["series-s", "series-x"],
        "series-s",
        Send::Apart,
    ),
    field("skip_intro", "play", &[], "on", Send::Apart),
    field(
        "display_mode",
        "picture",
        &["default", "borderless", "windowed"],
        "default",
        Send::Var("LEONIDA_DISPLAY_MODE"),
    ),
    field(
        "display",
        "picture",
        &["last", "primary"],
        "last",
        Send::Var("LEONIDA_DISPLAY"),
    ),
    on_unless("ultrawide", "picture", "LEONIDA_ULTRAWIDE"),
    field(
        "allow_tearing",
        "picture",
        &[],
        "on",
        Send::Switch {
            var: "LEONIDA_NO_TEARING",
            on: None,
            off: Some("1"),
        },
    ),
    off_unless("vsync", "picture", "LEONIDA_VSYNC"),
    field(
        "dlss_preset",
        "upscaling",
        &["default", "auto", "J", "K", "L", "M"],
        "default",
        Send::Var("LEONIDA_DLSS_PRESET"),
    ),
    on_unless("mfg_unlocker", "upscaling", "LEONIDA_MFG_UNLOCKER"),
    field(
        "perf_overlay",
        "overlay",
        &["default", "off", "small", "full"],
        "default",
        Send::Var("LEONIDA_FPS_PANEL"),
    ),
    field(
        "subrender_workers",
        "tuning",
        &["5", "6", "7", "8"],
        "8",
        Send::Var("LEONIDA_SUBRENDER_WORKERS"),
    ),
    on_unless("weather_fix", "tuning", "LEONIDA_WEATHER_FIX"),
    on_unless("rain_fix", "tuning", "LEONIDA_RAIN_FIX"),
    field(
        "stream_budget",
        "tuning",
        &[
            "auto", "2000", "2560", "2800", "3000", "3200", "3500", "4000",
        ],
        "auto",
        Send::Arg("--stream-budget"),
    ),
    field(
        "card_budget",
        "tuning",
        &["auto", "4096", "6144", "8192", "10240", "12288", "16384"],
        "auto",
        Send::Arg("--card-budget"),
    ),
    field(
        "kept_mips_mb",
        "tuning",
        &["auto", "96", "128", "256", "512"],
        "auto",
        Send::Var("LEONIDA_KEPT_MIPS_MB"),
    ),
    field(
        "dstorage_cache_gb",
        "tuning",
        &["auto", "2", "4", "6", "8"],
        "auto",
        Send::Var("LEONIDA_DSTORAGE_CACHE_GB"),
    ),
    off_unless("disable_native_mods", "tuning", "LEONIDA_NO_MODS"),
    off_unless("gpu_crash_diagnostics", "tuning", "LEONIDA_D3D12_DRED"),
    on_unless("ds_triggers", "controls", "LEONIDA_DS_TRIGGERS"),
    field(
        "ds_trigger_strength",
        "controls",
        &["off", "weak", "medium", "strong", "stronger", "max"],
        "strong",
        Send::Var("LEONIDA_DS_TRIGGER_STRENGTH"),
    ),
    on_unless("ds_haptics", "controls", "LEONIDA_DS_HAPTICS"),
    on_unless("ds_speaker", "controls", "LEONIDA_DS_SPEAKER"),
    field(
        "ds_touchpad",
        "controls",
        &["auto", "map", "swipes", "split", "off"],
        "auto",
        Send::Var("LEONIDA_DS_TOUCHPAD"),
    ),
    field(
        "ds_lightbar",
        "controls",
        &["dynamic", "off", "amber", "blue", "red", "magenta", "white"],
        "dynamic",
        Send::Var("LEONIDA_DS_LIGHTBAR"),
    ),
];

pub(crate) fn config_path() -> PathBuf {
    crate::launcher::workspace().join(FILE)
}

pub(crate) fn backup_path(path: &Path) -> PathBuf {
    path.with_file_name("mandy-launch.before-dvr.json")
}

fn a_display(value: &str) -> bool {
    value
        .strip_prefix(r"\\.\DISPLAY")
        .is_some_and(|n| !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()))
}

impl Field {
    fn takes(&self, value: &str) -> bool {
        if self.choices.is_empty() {
            return matches!(value, "on" | "off");
        }
        self.choices.contains(&value) || (self.key == "display" && a_display(value))
    }

    fn value(&self, saved: &Map<String, Value>) -> String {
        saved
            .get(self.key)
            .and_then(Value::as_str)
            .filter(|value| self.takes(value))
            .unwrap_or(self.default)
            .to_owned()
    }
}

pub(crate) fn view(path: &Path) -> Vec<FieldView> {
    let saved = crate::vodka_settings::stored(path);
    FIELDS
        .iter()
        .map(|field| {
            let value = field.value(&saved);
            let mut choices = field.choices.to_vec();
            if field.key == "display" {
                let screens = crate::platform::display_names();
                if screens.len() > 1 || a_display(&value) {
                    for name in screens.into_iter().chain([value.clone()]) {
                        if a_display(&name) && !choices.contains(&name.as_str()) {
                            choices.push(Box::leak(name.into_boxed_str()));
                        }
                    }
                }
            }
            FieldView {
                key: field.key,
                group: field.group,
                kind: if field.choices.is_empty() {
                    "switch"
                } else {
                    "choice"
                },
                choices,
                value,
            }
        })
        .collect()
}

pub(crate) fn save(path: &Path, key: &str, value: &str) -> Result<(), String> {
    let field = FIELDS
        .iter()
        .find(|field| field.key == key)
        .ok_or_else(|| format!("Unknown launcher setting: {key}"))?;
    if !field.takes(value) {
        return Err(format!("{value} is not one of {key}'s choices"));
    }
    crate::vodka_settings::write_value(path, key, Value::String(value.to_owned()))
}

fn from_its_launcher(config: &Map<String, Value>) -> Vec<(&'static str, String)> {
    let Some(launch) = config.get("launch").and_then(Value::as_object) else {
        return Vec::new();
    };
    let text = |name: &str| launch.get(name).and_then(Value::as_str).map(str::to_owned);
    let number = |name: &str| launch.get(name).and_then(Value::as_u64);
    let found = [
        ("console", text("console")),
        ("display_mode", text("displayMode")),
        ("display", text("gameDisplay")),
        ("dlss_preset", text("dlssPreset")),
        (
            "subrender_workers",
            number("subrenderWorkers").map(|n| n.to_string()),
        ),
        (
            "stream_budget",
            number("streamBudget").map(|n| n.to_string()),
        ),
        ("card_budget", number("cardBudget").map(|n| n.to_string())),
        (
            "dstorage_cache_gb",
            number("dstorageCacheGb").map(|n| n.to_string()),
        ),
    ];
    found
        .into_iter()
        .filter_map(|(key, value)| Some((key, value?)))
        .filter(|(key, value)| {
            FIELDS
                .iter()
                .any(|field| field.key == *key && field.takes(value))
        })
        .collect()
}

fn its_config() -> Map<String, Value> {
    std::env::var_os("APPDATA")
        .map(|base| {
            PathBuf::from(base)
                .join(PROFILE)
                .join(crate::vodka_settings::CONFIG)
        })
        .map(|path| crate::vodka_settings::stored(&path))
        .unwrap_or_default()
}

pub(crate) fn seed(path: &Path, series_s: bool, skip_intro: bool) -> Result<(), String> {
    seed_from(path, series_s, skip_intro, &its_config())
}

fn seed_from(
    path: &Path,
    series_s: bool,
    skip_intro: bool,
    config: &Map<String, Value>,
) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    save(
        path,
        "console",
        if series_s { "series-s" } else { "series-x" },
    )?;
    save(path, "skip_intro", if skip_intro { "on" } else { "off" })?;
    for (key, value) in from_its_launcher(config) {
        save(path, key, &value)?;
    }
    Ok(())
}

fn overlay_seen(text: &str) -> Option<String> {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let mut inside = false;
    let mut at = None;
    for (index, line) in lines.iter_mut().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            inside = trimmed.eq_ignore_ascii_case("[overlay]");
            if inside {
                at = Some(index + 1);
            }
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=').filter(|_| inside) else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case(OVERLAY_SEEN) {
            if value.trim() == "1" {
                return None;
            }
            *line = format!("{OVERLAY_SEEN}=1");
            return Some(lines.join("\r\n") + "\r\n");
        }
    }
    match at {
        Some(at) => lines.insert(at, format!("{OVERLAY_SEEN}=1")),
        None => lines.extend(["[Overlay]".to_owned(), format!("{OVERLAY_SEEN}=1")]),
    }
    Some(lines.join("\r\n") + "\r\n")
}

fn quiet_overlay(app: &Path) {
    let file = app.join(OVERLAY);
    let text = std::fs::read_to_string(&file).unwrap_or_default();
    if let Some(changed) = overlay_seen(&text) {
        let _ = std::fs::write(&file, changed);
    }
}

const NEURAL: &str = "nvngx_dlssnr.dll";

pub(crate) fn launch(path: &Path, app: &Path, kits: &Path) -> Launch {
    let saved = crate::vodka_settings::stored(path);
    let value = |key: &str| {
        FIELDS
            .iter()
            .find(|field| field.key == key)
            .map(|field| field.value(&saved))
            .unwrap_or_default()
    };
    let mut env: Vec<(String, String)> = Vec::new();
    let mut args = Vec::new();
    let mut stream_budget = None;
    for field in FIELDS {
        let value = field.value(&saved);
        if value == field.default {
            continue;
        }
        match field.send {
            Send::Apart => {}
            Send::Var(var) => env.push((var.to_owned(), value)),
            Send::Switch { var, on, off } => {
                if let Some(value) = if value == "on" { on } else { off } {
                    env.push((var.to_owned(), value.to_owned()));
                }
            }
            Send::Arg("--stream-budget") => stream_budget = value.parse().ok(),
            Send::Arg(name) => args.extend([name.to_owned(), value]),
        }
    }
    let mut folder = |var: &str, places: &[PathBuf]| {
        if let Some(dir) = places.iter().find(|dir| dir.join(NEURAL).is_file()) {
            env.push((var.to_owned(), dir.to_string_lossy().into_owned()));
        }
    };
    folder(
        "LEONIDA_DLSS_NR_DIR",
        &[app.join("dlssnr"), app.join("dlss"), kits.join("dlss")],
    );
    folder(
        "LEONIDA_DLSS_NR_COMPAT_DIR",
        &[app.join("dlss-nr-compat"), kits.join("dlss-nr-compat")],
    );
    if value("mfg_unlocker") == "on" && app.join("mfg").join("MFGUnlocker.dll").is_file() {
        quiet_overlay(app);
    }
    Launch {
        series_s: value("console") == "series-s",
        skip_intro: value("skip_intro") == "on",
        stream_budget,
        args,
        managed: &[],
        env,
    }
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub(crate) struct FrameTool {
    name: &'static str,
    version: Option<String>,
    used: bool,
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub(crate) struct FrameTools {
    found: Vec<FrameTool>,
    way: String,
    why: String,
    held: bool,
    warning: Option<String>,
}

const TOOLS_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

fn read_frame_tools(said: &str) -> Option<FrameTools> {
    let told: Value = said
        .lines()
        .rev()
        .map(str::trim)
        .filter(|line| line.starts_with('{'))
        .find_map(|line| serde_json::from_str(line).ok())?;
    let chosen = told.get("chosen")?;
    let word = |key: &str| chosen.get(key).and_then(Value::as_str).map(str::to_owned);
    let tool = |key: &str, name: &'static str, used: bool| {
        let tool = told.get(key).filter(|tool| tool.is_object())?;
        Some(FrameTool {
            name,
            version: tool
                .get("version")
                .and_then(Value::as_str)
                .map(str::to_owned),
            used,
        })
    };
    let unlocker = chosen.get("mfg_unlocker").and_then(Value::as_bool) == Some(true);
    let why = word("backend_why")?;
    Some(FrameTools {
        found: [
            tool("mfg_unlocker", "MFG Unlocker", unlocker),
            tool("optiscaler", "OptiScaler", why == "optiscaler"),
        ]
        .into_iter()
        .flatten()
        .collect(),
        way: word("backend")?,
        why,
        held: chosen.get("frame_generation_held").and_then(Value::as_bool) == Some(true),
        warning: told
            .get("lines")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .find(|line| line.get("level").and_then(Value::as_str) == Some("warn"))
            .and_then(|line| line.get("text").and_then(Value::as_str))
            .map(str::to_owned),
    })
}

pub(crate) fn frame_tools(exe: &Path, env: &[(String, String)]) -> Option<FrameTools> {
    use std::io::Read;
    use std::process::Stdio;
    let mut command = std::process::Command::new(exe);
    command
        .args(["fg-tools", "--json"])
        .current_dir(exe.parent()?)
        .env("NO_COLOR", "1")
        .envs(env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    crate::platform::configure_background_command(&mut command);
    let mut child = command.spawn().ok()?;
    let mut said = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = said.read_to_end(&mut text);
        String::from_utf8_lossy(&text).into_owned()
    });
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if started.elapsed() < TOOLS_WAIT => {
                std::thread::sleep(std::time::Duration::from_millis(40));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    read_frame_tools(&reader.join().ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_generation_report_is_read() {
        let said = concat!(
            "INFO leonida: looking\n",
            r#"{"card":"rtx20_30","mfg_unlocker":{"path":"C:\\Game\\mfg\\MFGUnlocker.dll","version":"1.4"},"optiscaler":null,"chosen":{"mfg_unlocker":true,"mfg_unlocker_why":"auto","backend":"streamline","backend_why":"mfg_unlocker","frame_generation_held":false},"note":null,"lines":[{"level":"info","text":"a"},{"level":"warn","text":"b"}],"summary":"s"}"#,
            "\n"
        );
        let tools = read_frame_tools(said).unwrap();
        assert_eq!(
            tools.found,
            [FrameTool {
                name: "MFG Unlocker",
                version: Some("1.4".into()),
                used: true
            }]
        );
        assert_eq!(
            (tools.way.as_str(), tools.why.as_str(), tools.held),
            ("streamline", "mfg_unlocker", false)
        );
        assert_eq!(tools.warning.as_deref(), Some("b"));
        assert_eq!(read_frame_tools("error: unrecognized subcommand"), None);
        assert_eq!(read_frame_tools("{}"), None);
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-mandy-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn only_what_the_player_chose_reaches_the_game() {
        let app = scratch("launch");
        let path = app.join(FILE);
        let kits = app.join("kits");
        let plain = launch(&path, &app, &kits);
        assert!(plain.series_s && plain.skip_intro);
        assert!(plain.env.is_empty() && plain.args.is_empty());
        assert_eq!(plain.stream_budget, None);
        for (key, value) in [
            ("console", "series-x"),
            ("skip_intro", "off"),
            ("display", r"\\.\DISPLAY2"),
            ("display_mode", "windowed"),
            ("allow_tearing", "off"),
            ("vsync", "on"),
            ("mfg_unlocker", "off"),
            ("subrender_workers", "6"),
            ("stream_budget", "2800"),
            ("card_budget", "8192"),
            ("ultrawide", "on"),
        ] {
            save(&path, key, value).unwrap();
        }
        assert!(save(&path, "display", r"\\server\share").is_err());
        assert!(save(&path, "vsync", "maybe").is_err());
        assert!(save(&path, "unknown", "on").is_err());
        let chosen = launch(&path, &app, &kits);
        assert!(!chosen.series_s && !chosen.skip_intro);
        assert_eq!(chosen.stream_budget, Some(2800));
        assert_eq!(chosen.args, ["--card-budget", "8192"]);
        let env: Vec<(&str, &str)> = chosen
            .env
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        assert_eq!(
            env,
            [
                ("LEONIDA_DISPLAY_MODE", "windowed"),
                ("LEONIDA_DISPLAY", r"\\.\DISPLAY2"),
                ("LEONIDA_NO_TEARING", "1"),
                ("LEONIDA_VSYNC", "1"),
                ("LEONIDA_MFG_UNLOCKER", "0"),
                ("LEONIDA_SUBRENDER_WORKERS", "6"),
            ]
        );
        std::fs::create_dir_all(kits.join("dlss")).unwrap();
        std::fs::write(kits.join("dlss").join(NEURAL), b"MZ").unwrap();
        assert!(launch(&path, &app, &kits)
            .env
            .iter()
            .any(|(name, value)| name == "LEONIDA_DLSS_NR_DIR" && value.ends_with("dlss")));
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    fn the_choices_made_in_its_own_launcher_come_along_once() {
        let app = scratch("seed");
        let path = app.join(FILE);
        let config = serde_json::json!({ "launch": {
            "console": "series-x", "streamBudget": 3000, "cardBudget": null,
            "dlssPreset": "K", "displayMode": "windowed", "gameDisplay": "odd", "subrenderWorkers": 8,
        }});
        seed_from(&path, true, false, config.as_object().unwrap()).unwrap();
        let view = view(&path);
        let value = |key: &str| {
            view.iter()
                .find(|field| field.key == key)
                .map(|field| field.value.clone())
                .unwrap()
        };
        assert_eq!(value("console"), "series-x");
        assert_eq!(value("skip_intro"), "off");
        assert_eq!(value("stream_budget"), "3000");
        assert_eq!(value("dlss_preset"), "K");
        assert_eq!(value("display_mode"), "windowed");
        assert_eq!(value("display"), "last");
        save(&path, "console", "series-s").unwrap();
        seed_from(&path, false, true, config.as_object().unwrap()).unwrap();
        assert!(launch(&path, &app, &app).series_s);
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    fn the_unlockers_first_menu_stays_closed() {
        assert_eq!(
            overlay_seen("").as_deref(),
            Some("[Overlay]\r\nFirstLaunchMenuShown=1\r\n")
        );
        assert_eq!(
            overlay_seen("[Other]\r\nFirstLaunchMenuShown=0\r\n[Overlay]\r\nKey=1\r\n").as_deref(),
            Some("[Other]\r\nFirstLaunchMenuShown=0\r\n[Overlay]\r\nFirstLaunchMenuShown=1\r\nKey=1\r\n")
        );
        assert_eq!(
            overlay_seen("[overlay]\nfirstlaunchmenushown = 0\n").as_deref(),
            Some("[overlay]\r\nFirstLaunchMenuShown=1\r\n")
        );
        assert_eq!(overlay_seen("[Overlay]\nFirstLaunchMenuShown=1\n"), None);
    }
}
