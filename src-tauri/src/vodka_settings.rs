use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub(crate) const CONFIG: &str = "launcher-config.json";

pub(crate) const MANAGED: &[&str] = &[
    "LARP_DLSS_PRESET",
    "LARP_OWNED",
    "LARP_RT",
    "LARP_SUBRENDER_WORKERS",
    "LARP_LAZY_PIPELINES",
    "LARP_PERF_OVERLAY",
    "LARP_HIDE_PIPELINE_BANNER",
    "LARP_GAME_LANGUAGE",
    "LARP_ULTRAWIDE",
    "LARP_NO_TEARING",
    "LARP_VSYNC",
    "LARP_ASYNC_COMPUTE",
    "LARP_WEATHER_FIX",
    "LARP_RAIN_FIX",
    "LARP_DS_TRIGGERS",
    "LARP_DS_HAPTICS",
    "LARP_DS_TRIGGER_STRENGTH",
    "LARP_DS_LIGHTBAR",
    "LARP_MIP_BIAS",
    "LARP_KEPT_MIPS_MB",
    "LARP_DSTORAGE_CACHE_GB",
    "LARP_RESOLUTION",
    "LARP_NO_MODS",
    "LARP_DUALSENSE",
    "LARP_DS_SDL",
    "LARP_QUAD_PREWARM",
    "LARP_FRAME_CAP",
    "LARP_SHADOW_FIX",
    "LARP_ACHIEVEMENTS",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Switch,
    Choice(&'static [&'static str]),
    Number(&'static [&'static str]),
    Maybe(&'static [&'static str]),
}

pub(crate) struct Field {
    pub key: &'static str,
    pub group: &'static str,
    pub path: &'static str,
    pub kind: Kind,
    pub only: Only,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Only {
    Both,
    Vodka,
    Tequila,
}

const fn f(key: &'static str, group: &'static str, path: &'static str, kind: Kind) -> Field {
    Field {
        key,
        group,
        path,
        kind,
        only: Only::Both,
    }
}

const fn t(key: &'static str, group: &'static str, path: &'static str, kind: Kind) -> Field {
    Field {
        key,
        group,
        path,
        kind,
        only: Only::Tequila,
    }
}

const fn v(key: &'static str, group: &'static str, path: &'static str, kind: Kind) -> Field {
    Field {
        key,
        group,
        path,
        kind,
        only: Only::Vodka,
    }
}

const RESOLUTIONS: &[&str] = &[
    "default",
    "1280x720",
    "1664x936",
    "1920x1080",
    "2560x1440",
    "3440x1440",
    "3840x2160",
    "5120x1440",
];
const STRENGTH: &[&str] = &["off", "weak", "medium", "strong"];
const LIGHTBAR: &[&str] = &["dynamic", "off", "amber", "blue", "red", "magenta", "white"];

pub(crate) const FIELDS: &[Field] = &[
    f(
        "console",
        "play",
        "launch.console",
        Kind::Choice(&["series-s", "series-x"]),
    ),
    f("skip_intro", "play", "launch.skipIntro", Kind::Switch),
    f(
        "resolution",
        "picture",
        "launch.resolution",
        Kind::Choice(RESOLUTIONS),
    ),
    f("ultrawide", "picture", "launch.ultrawide", Kind::Switch),
    f(
        "allow_tearing",
        "picture",
        "launch.allowTearing",
        Kind::Switch,
    ),
    f("vsync", "picture", "launch.vsync", Kind::Switch),
    t(
        "shown_frame_cap",
        "picture",
        "launch.frameCap",
        Kind::Choice(&[
            "off", "auto", "30", "60", "90", "120", "144", "165", "180", "240",
        ]),
    ),
    t(
        "sharp_shadows",
        "picture",
        "launch.sharpShadows",
        Kind::Switch,
    ),
    f(
        "dlss_preset",
        "upscaling",
        "launch.dlssPreset",
        Kind::Choice(&["default", "J", "K", "L", "M"]),
    ),
    t("trophies", "play", "launch.trophies", Kind::Switch),
    f(
        "perf_overlay",
        "overlay",
        "launch.perfOverlay",
        Kind::Switch,
    ),
    v(
        "hide_pipeline_banner",
        "overlay",
        "launch.hidePipelineBanner",
        Kind::Switch,
    ),
    f(
        "async_compute",
        "tuning",
        "launch.asyncCompute",
        Kind::Switch,
    ),
    f(
        "lazy_pipelines",
        "tuning",
        "launch.lazyPipelines",
        Kind::Switch,
    ),
    f(
        "subrender_workers",
        "tuning",
        "launch.subrenderWorkers",
        Kind::Number(&["0", "5", "6", "7", "8"]),
    ),
    t(
        "cpu_profile",
        "tuning",
        "launch.cpuProfile",
        Kind::Choice(&["auto", "hybrid", "x3d", "safe", "custom"]),
    ),
    t("quad_prewarm", "tuning", "launch.quadPrewarm", Kind::Switch),
    f("weather_fix", "tuning", "launch.weatherFix", Kind::Switch),
    v("rain_fix", "tuning", "launch.rainFix", Kind::Switch),
    f(
        "stream_budget",
        "tuning",
        "launch.streamBudget",
        Kind::Maybe(&[
            "auto", "2000", "2560", "2800", "3000", "3200", "3500", "4000",
        ]),
    ),
    f(
        "card_budget",
        "tuning",
        "launch.cardBudget",
        Kind::Maybe(&["auto", "4096", "6144", "8192", "10240", "12288", "16384"]),
    ),
    f(
        "kept_mips_mb",
        "tuning",
        "launch.keptMipsMb",
        Kind::Maybe(&["auto", "96", "128", "256", "512"]),
    ),
    f(
        "dstorage_cache_gb",
        "tuning",
        "launch.dstorageCacheGb",
        Kind::Maybe(&["auto", "2", "4", "6", "8"]),
    ),
    v(
        "disable_native_mods",
        "tuning",
        "launch.disableNativeMods",
        Kind::Switch,
    ),
    v(
        "gpu_crash_diagnostics",
        "tuning",
        "launch.gpuCrashDiagnostics",
        Kind::Switch,
    ),
    v(
        "ds_input",
        "controls",
        "launch.dsInput",
        Kind::Choice(&["auto", "native", "sdl"]),
    ),
    f("ds_triggers", "controls", "launch.dsTriggers", Kind::Switch),
    f("ds_haptics", "controls", "launch.dsHaptics", Kind::Switch),
    f(
        "ds_trigger_strength",
        "controls",
        "launch.dsTriggerStrength",
        Kind::Choice(STRENGTH),
    ),
    f(
        "ds_lightbar",
        "controls",
        "launch.dsLightbar",
        Kind::Choice(LIGHTBAR),
    ),
];

pub(crate) fn fields(tequila: bool) -> impl Iterator<Item = &'static Field> {
    FIELDS.iter().filter(move |f| match f.only {
        Only::Both => true,
        Only::Vodka => !tequila,
        Only::Tequila => tequila,
    })
}

pub(crate) fn defaults(tequila: bool) -> Value {
    serde_json::json!({
        "launch": {
            "console": "series-s",
            "resolution": "default",
            "skipIntro": true,
            "streamBudget": null,
            "cardBudget": null,
            "keptMipsMb": null,
            "dlssPreset": "default",
            "dlssInt8": "off",
            "subrenderWorkers": 0,
            "cpuProfile": "custom",
            "quadPrewarm": roomy_memory(),
            "frameCap": "off",
            "sharpShadows": false,
            "trophies": true,
            "lazyPipelines": false,
            "perfOverlay": false,
            "hidePipelineBanner": false,
            "gameLanguage": "auto",
            "ultrawide": false,
            "disableNativeMods": false,
            "allowTearing": true,
            "vsync": false,
            "asyncCompute": true,
            "weatherFix": tequila,
            "rainFix": !tequila,
            "gpuCrashDiagnostics": false,
            "dsInput": "auto",
            "dsTriggers": true,
            "dsTriggerStrength": "strong",
            "dsLightbar": "dynamic",
            "dsHaptics": true,
            "dstorageCacheGb": null,
        }
    })
}

const NEWER: &[(&str, &str)] = &[
    ("quad_prewarm", "LARP_QUAD_PREWARM"),
    ("shown_frame_cap", "LARP_FRAME_CAP"),
    ("sharp_shadows", "LARP_SHADOW_FIX"),
    ("trophies", "LARP_ACHIEVEMENTS"),
];

fn tequila_knows(app: &Path, name: &str) -> bool {
    let exe = app.join("tequila.exe");
    crate::launch_profile::program_says(&exe, &[name]).is_none_or(|said| said == [true])
}

pub(crate) fn shown_for(app: &Path, tequila: bool, key: &str) -> bool {
    !tequila
        || NEWER
            .iter()
            .find(|(field, _)| *field == key)
            .is_none_or(|(_, name)| tequila_knows(app, name))
}

const PREWARM_FROM: u64 = 40 << 30;

fn roomy_memory() -> bool {
    crate::platform::physical_memory().is_some_and(|(total, _)| total >= PREWARM_FROM)
}

fn choice_mark(tequila: bool, path: &str) -> Option<&'static str> {
    match (tequila, path) {
        (true, "launch.weatherFix") => Some("launch.weatherFixReviewed"),
        (true, "launch.quadPrewarm") => Some("launch.prewarmReviewed"),
        (false, "launch.rainFix") => Some("rainFixDefaultV090"),
        _ => None,
    }
}

pub(crate) fn rain_fix_by_default(app: &Path) -> bool {
    app.parent()
        .and_then(Path::parent)
        .and_then(crate::release::read)
        .and_then(|record| crate::found_update::semver(&record.tag))
        .is_none_or(|version| version >= (0, 9, 0))
}

pub(crate) fn config_path(app: &Path, tequila: bool) -> Option<PathBuf> {
    let beside = app.join(CONFIG);
    if beside.is_file() {
        return Some(beside);
    }
    let base = std::env::var_os("APPDATA")?;
    let id = if tequila {
        "app.tequila.launcher"
    } else {
        "app.skuza.vodka"
    };
    Some(PathBuf::from(base).join(id).join(CONFIG))
}

pub(crate) fn stored(path: &Path) -> Map<String, Value> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')).ok())
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

fn at<'a>(root: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(root, |node, part| node.get(part))
}

fn put(root: &mut Map<String, Value>, path: &str, value: Value) {
    let mut parts: Vec<&str> = path.split('.').collect();
    let last = parts.pop().unwrap_or(path);
    let mut node = root;
    for part in parts {
        let entry = node
            .entry(part.to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(Map::new());
        }
        node = entry.as_object_mut().unwrap();
    }
    node.insert(last.to_owned(), value);
}

pub(crate) struct Settings {
    value: Value,
    tequila: bool,
}

impl Settings {
    pub(crate) fn read(path: &Path, tequila: bool) -> Settings {
        Settings {
            value: Value::Object(stored(path)),
            tequila,
        }
    }

    pub(crate) fn chosen(&self, path: &str) -> Option<bool> {
        let stored = at(&self.value, path)?.as_bool()?;
        let picked = choice_mark(self.tequila, path)
            .is_none_or(|mark| at(&self.value, mark).and_then(Value::as_bool) == Some(true));
        (stored || picked).then_some(stored)
    }

    fn raw(&self, path: &str) -> Value {
        let stored = choice_mark(self.tequila, path).is_none() || self.chosen(path).is_some();
        match at(&self.value, path).filter(|_| stored) {
            Some(found) => found.clone(),
            None => at(&defaults(self.tequila), path)
                .cloned()
                .unwrap_or(Value::Null),
        }
    }

    pub(crate) fn text(&self, path: &str) -> String {
        match self.raw(path) {
            Value::String(text) => text,
            Value::Number(n) => n.to_string(),
            Value::Bool(on) => if on { "on" } else { "off" }.to_owned(),
            _ => String::new(),
        }
    }

    pub(crate) fn flag(&self, path: &str) -> bool {
        self.raw(path).as_bool().unwrap_or(false)
    }

    pub(crate) fn number(&self, path: &str) -> Option<u64> {
        self.raw(path).as_u64()
    }

    pub(crate) fn float(&self, path: &str) -> Option<f64> {
        self.raw(path).as_f64()
    }
}

pub(crate) fn view(
    path: &Path,
    tequila: bool,
    rain_by_default: bool,
) -> Vec<crate::whiskey::FieldView> {
    let s = Settings::read(path, tequila);
    fields(tequila)
        .map(|field| {
            let value = match field.kind {
                Kind::Switch => {
                    let is_on = match field.path {
                        "launch.rainFix" => s.chosen(field.path).unwrap_or(rain_by_default),
                        path => s.flag(path),
                    };
                    if is_on { "on" } else { "off" }.to_owned()
                }
                Kind::Maybe(_) => s
                    .number(field.path)
                    .map_or_else(|| "auto".to_owned(), |n| n.to_string()),
                _ => s.text(field.path),
            };
            let mut choices: Vec<&'static str> = match field.kind {
                Kind::Switch => Vec::new(),
                Kind::Choice(c) | Kind::Number(c) | Kind::Maybe(c) => c.to_vec(),
            };
            if !choices.is_empty() && !choices.contains(&value.as_str()) {
                choices.push(Box::leak(value.clone().into_boxed_str()));
            }
            crate::whiskey::FieldView {
                key: field.key,
                group: field.group,
                kind: if matches!(field.kind, Kind::Switch) {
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

pub(crate) fn save(path: &Path, tequila: bool, key: &str, value: &str) -> Result<(), String> {
    let field = fields(tequila)
        .find(|f| f.key == key)
        .ok_or_else(|| format!("Unknown launcher setting: {key}"))?;
    let json = match field.kind {
        Kind::Switch => match value {
            "on" => Value::Bool(true),
            "off" => Value::Bool(false),
            _ => return Err(format!("{key} is on or off, not {value}")),
        },
        Kind::Choice(choices) if choices.contains(&value) => Value::String(value.to_owned()),
        Kind::Number(choices) if choices.contains(&value) => {
            Value::from(value.parse::<u64>().map_err(|e| e.to_string())?)
        }
        Kind::Maybe(choices) if choices.contains(&value) => match value {
            "auto" => Value::Null,
            _ => Value::from(value.parse::<u64>().map_err(|e| e.to_string())?),
        },
        _ => return Err(format!("{value} is not one of {key}'s choices")),
    };
    if let Some(mark) = choice_mark(tequila, field.path) {
        write_value(path, mark, Value::Bool(true))?;
    }
    write_value(path, field.path, json)
}

pub(crate) fn write_value(path: &Path, at_path: &str, json: Value) -> Result<(), String> {
    let mut saved = stored(path);
    put(&mut saved, at_path, json);
    let text = serde_json::to_string_pretty(&Value::Object(saved)).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let temporary = path.with_extension("json.dvr-tmp");
    std::fs::write(&temporary, text).map_err(|e| e.to_string())?;
    std::fs::rename(&temporary, path).map_err(|e| {
        let _ = std::fs::remove_file(&temporary);
        e.to_string()
    })
}

pub(crate) fn seed(
    path: &Path,
    tequila: bool,
    series_s: bool,
    skip_intro: bool,
) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    if tequila {
        write_value(path, "launch.cpuProfile", Value::String("auto".into()))?;
    }
    write_value(
        path,
        "launch.console",
        Value::String(if series_s { "series-s" } else { "series-x" }.to_owned()),
    )?;
    write_value(path, "launch.skipIntro", Value::Bool(skip_intro))
}

fn on(flag: bool) -> &'static str {
    if flag {
        "1"
    } else {
        "0"
    }
}

const AUTO_SIZES: &[(u32, u32)] = &[
    (3840, 2400),
    (3840, 2160),
    (3440, 1440),
    (2560, 1600),
    (2560, 1440),
    (1920, 1200),
    (1920, 1080),
    (1680, 1050),
    (1664, 936),
    (1280, 800),
    (1280, 720),
];

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Host {
    pub screen: Option<(u32, u32)>,
    pub vram_gb: Option<f64>,
    pub cpu: crate::cpu_profile::Cpu,
}

impl Host {
    pub(crate) fn this(vram_gb: Option<f64>) -> Host {
        Host {
            screen: crate::platform::primary_screen(),
            vram_gb,
            cpu: crate::cpu_profile::here(),
        }
    }
}

fn screen_size(series_s: bool, host: &Host) -> Option<String> {
    let (width, height) = host.screen.filter(|(w, h)| w >= h)?;
    let (own, most) = if series_s {
        ((1920, 1080), 2560 * 1440)
    } else {
        ((3840, 2160), 3840 * 2400)
    };
    let area = |(w, h): (u32, u32)| w * h;
    let best = AUTO_SIZES
        .iter()
        .copied()
        .filter(|size| size.0 <= width && size.1 <= height && area(*size) <= most)
        .max_by_key(|size| (size.0 * height == size.1 * width, area(*size)))?;
    let heavier = area(best) * 5 > area(own) * 6;
    let room = host
        .vram_gb
        .is_some_and(|gb| gb >= crate::launch_profile::SMALL_CARD_GB);
    (best != own && (room || !heavier)).then(|| format!("{}x{}", best.0, best.1))
}

fn typed_variables(text: &str) -> Vec<(String, String)> {
    let Some(profile) = crate::launch_profile::PROFILES.first() else {
        return Vec::new();
    };
    let free = [
        profile.frame_rate_var,
        profile.fsr_exposure_off.0,
        profile.shader_wait.0,
    ];
    text.split(';')
        .filter_map(|part| {
            let (name, value) = part.split_once('=')?;
            Some((name.trim().to_ascii_uppercase(), value.trim().to_owned()))
        })
        .filter(|(name, value)| {
            name.starts_with(profile.prefix)
                && !MANAGED.contains(&name.as_str())
                && (free.contains(&name.as_str()) || !profile.sets_itself(name))
                && crate::launch_profile::importable_switch(name, value, None)
        })
        .collect()
}

fn own_extras(s: &Settings) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::new();
    let flag = |path: &str| at(&s.value, path).and_then(Value::as_bool);
    let word = |path: &str, usual: &str| {
        let text = s.text(path).trim().to_owned();
        (!text.is_empty() && text != usual).then_some(text)
    };
    if let Some(model) = word("launch.rrPreset", "auto") {
        out.push(("LARP_RR_PRESET", model));
    }
    if flag("launch.resizableBar") == Some(false) {
        out.push(("LARP_RESIZABLE_BAR", "off".to_owned()));
    }
    if flag("launch.noLetterbox") == Some(true) {
        out.push(("LARP_NO_LETTERBOX", "1".to_owned()));
    }
    if flag("launch.steadierSound") == Some(true) {
        out.push(("LARP_AUDIO_BUFFER_MS", "150".to_owned()));
        out.push(("LARP_AUDIO_MMCSS", "1".to_owned()));
    }
    if let Some(screen) = word("launch.gameDisplay", "last") {
        out.push(("LARP_DISPLAY", screen));
    }
    out
}

pub(crate) fn launch(
    path: &Path,
    tequila: bool,
    app: &Path,
    game_dir: &Path,
    host: &Host,
) -> crate::whiskey::Launch {
    let s = Settings::read(path, tequila);
    let mut env: Vec<(String, String)> = Vec::new();
    let mut set = |name: &str, value: &str| env.push((name.to_owned(), value.to_owned()));
    set("LARP_GAME_DIR", &game_dir.to_string_lossy());
    let own_replace = PathBuf::from(s.text("paths.shaderReplace"));
    let replace = if own_replace.is_absolute() && own_replace.is_dir() {
        Some(own_replace)
    } else {
        Some(app.join("shader-replace")).filter(|dir| dir.is_dir())
    };
    if let Some(dir) = replace {
        set("LARP_SHADER_REPLACE", &dir.to_string_lossy());
    }
    let resolution = s.text("launch.resolution");
    let ultrawide = s.flag("launch.ultrawide");
    if resolution != "default" && !resolution.is_empty() {
        set("LARP_RESOLUTION", &resolution);
    } else if !tequila && !ultrawide {
        if let Some(size) = screen_size(s.text("launch.console") == "series-s", host) {
            set("LARP_RESOLUTION", &size);
        }
    }
    let dlss_int8 = s.text("launch.dlssInt8");
    if dlss_int8 != "off" && !dlss_int8.is_empty() {
        set("LARP_DLSS_INT8", &dlss_int8);
        let dir = app.join("dlss-int8");
        if dir.is_dir() {
            set("LARP_DLSS_INT8_DIR", &dir.to_string_lossy());
        }
    }
    set("LARP_RT", "hardware");
    if ultrawide || !tequila {
        set("LARP_ULTRAWIDE", on(ultrawide));
    }
    if !tequila && s.flag("launch.disableNativeMods") {
        set("LARP_NO_MODS", "1");
    }
    if let Some(bias) = s.float("launch.mipBias") {
        set("LARP_MIP_BIAS", &bias.to_string());
    }
    if !tequila && s.flag("launch.gpuCrashDiagnostics") {
        set("LARP_D3D12_DRED", "1");
    }
    if !tequila {
        match s.text("launch.dsInput").as_str() {
            "native" => {
                set("LARP_DUALSENSE", "native");
                set("LARP_DS_SDL", "0");
            }
            "sdl" => {
                set("LARP_DUALSENSE", "auto");
                set("LARP_DS_SDL", "1");
            }
            _ => {}
        }
    }
    let preset = s.text("launch.dlssPreset");
    if preset != "default" && !preset.is_empty() {
        set("LARP_DLSS_PRESET", &preset);
    }
    let pair = tequila
        .then(|| crate::cpu_profile::pair(&s.text("launch.cpuProfile"), host.cpu))
        .flatten();
    let own_workers = s.number("launch.subrenderWorkers").unwrap_or(0);
    let workers = match pair.map_or(own_workers, |pair| pair.workers) {
        0 => 0,
        n => n.clamp(5, 8),
    };
    if workers != 0 {
        set("LARP_SUBRENDER_WORKERS", &workers.to_string());
    }
    set("LARP_LAZY_PIPELINES", on(s.flag("launch.lazyPipelines")));
    set("LARP_PERF_OVERLAY", on(s.flag("launch.perfOverlay")));
    if !tequila && s.flag("launch.hidePipelineBanner") {
        set("LARP_HIDE_PIPELINE_BANNER", "1");
    }
    let language = s.text("launch.gameLanguage");
    if !tequila && !language.is_empty() && language != "auto" {
        set("LARP_GAME_LANGUAGE", &language);
    }
    if !s.flag("launch.allowTearing") {
        set("LARP_NO_TEARING", "1");
    }
    if s.flag("launch.vsync") {
        set("LARP_VSYNC", "1");
    }
    if tequila {
        let knows = |name: &str| tequila_knows(app, name);
        if s.flag("launch.trophies") && knows("LARP_ACHIEVEMENTS") {
            set("LARP_ACHIEVEMENTS", "1");
        }
        if knows("LARP_QUAD_PREWARM") {
            set("LARP_QUAD_PREWARM", on(s.flag("launch.quadPrewarm")));
        }
        let cap = s.text("launch.frameCap");
        if cap != "off" && !cap.is_empty() && knows("LARP_FRAME_CAP") {
            set("LARP_FRAME_CAP", &cap);
        }
        let model = s.text("launch.rrPreset");
        if ["D", "E", "F"].contains(&model.as_str()) {
            set("LARP_DLSS_RR_PRESET", &model);
            set("LARP_RR_PRESET", &model);
        }
        if s.flag("launch.sharpShadows") && knows("LARP_SHADOW_FIX") {
            set("LARP_SHADOW_FIX", "1");
        }
    }
    if !pair.map_or(s.flag("launch.asyncCompute"), |pair| pair.async_compute) {
        set("LARP_ASYNC_COMPUTE", "0");
    }
    if !tequila {
        set("LARP_WEATHER_FIX", on(s.flag("launch.weatherFix")));
        if let Some(rain) = s.chosen("launch.rainFix") {
            set("LARP_RAIN_FIX", on(rain));
        }
    } else if let Some(weather) = s.chosen("launch.weatherFix") {
        set("LARP_WEATHER_FIX", on(weather));
    }
    if !s.flag("launch.dsTriggers") {
        set("LARP_DS_TRIGGERS", "0");
    }
    if !s.flag("launch.dsHaptics") {
        set("LARP_DS_HAPTICS", "0");
    }
    let strength = s.text("launch.dsTriggerStrength");
    if STRENGTH.contains(&strength.as_str()) {
        set("LARP_DS_TRIGGER_STRENGTH", &strength);
    }
    let lightbar = s.text("launch.dsLightbar");
    if lightbar != "dynamic" && !lightbar.is_empty() {
        set("LARP_DS_LIGHTBAR", &lightbar);
    }
    if let Some(mb) = s.number("launch.keptMipsMb") {
        set("LARP_KEPT_MIPS_MB", &mb.to_string());
    }
    if let Some(gb) = s.number("launch.dstorageCacheGb") {
        set("LARP_DSTORAGE_CACHE_GB", &gb.to_string());
    }
    if !tequila {
        for (name, value) in own_extras(&s) {
            set(name, &value);
        }
        for (name, value) in typed_variables(&s.text("launch.customEnv")) {
            set(&name, &value);
        }
    }
    let mut args = Vec::new();
    if let Some(mb) = s.number("launch.cardBudget") {
        args.extend(["--card-budget".to_owned(), mb.to_string()]);
    }
    crate::whiskey::Launch {
        series_s: s.text("launch.console") == "series-s",
        skip_intro: s.flag("launch.skipIntro"),
        stream_budget: s
            .number("launch.streamBudget")
            .and_then(|mb| u32::try_from(mb).ok()),
        args,
        managed: MANAGED,
        env,
    }
}

pub(crate) fn tune_value(path: &Path, tequila: bool, key: &str) -> Option<String> {
    if key != "resolution" {
        return None;
    }
    let s = Settings::read(path, tequila);
    Some(s.text("launch.resolution")).filter(|r| r != "default" && !r.is_empty())
}

pub(crate) fn tuned_to(key: &str, value: &str) -> Option<(&'static str, String)> {
    (key == "resolution" && RESOLUTIONS.contains(&value) && value != "default")
        .then(|| ("resolution", value.to_owned()))
}

pub(crate) fn backup_path(path: &Path) -> PathBuf {
    path.with_file_name("launcher-config.before-dvr.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-vodka-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn value<'a>(l: &'a crate::whiskey::Launch, name: &str) -> Option<&'a str> {
        l.env
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    #[test]
    fn dvr_starts_vodka_and_tequila_the_way_their_launchers_do() {
        let app = scratch("launch");
        std::fs::create_dir_all(app.join("shader-replace")).unwrap();
        let path = app.join(CONFIG);
        let l = launch(&path, false, &app, Path::new("E:/Game"), &Host::default());
        assert!(l.series_s && l.skip_intro);
        assert_eq!(l.stream_budget, None);
        assert!(l.args.is_empty());
        assert_eq!(value(&l, "LARP_RT"), Some("hardware"));
        assert_eq!(value(&l, "LARP_ULTRAWIDE"), Some("0"));
        assert_eq!(value(&l, "LARP_LAZY_PIPELINES"), Some("0"));
        assert_eq!(value(&l, "LARP_PERF_OVERLAY"), Some("0"));
        assert_eq!(value(&l, "LARP_SUBRENDER_WORKERS"), None);
        assert_eq!(value(&l, "LARP_DS_TRIGGER_STRENGTH"), Some("strong"));
        assert_eq!(value(&l, "LARP_NO_TEARING"), None);
        assert!(value(&l, "LARP_SHADER_REPLACE").is_some());
        assert_eq!(value(&l, "LARP_OWNED"), None);
        let t = launch(&path, true, &app, Path::new("E:/Game"), &Host::default());
        assert_eq!(value(&t, "LARP_SUBRENDER_WORKERS"), None);
        assert_eq!(value(&t, "LARP_WEATHER_FIX"), None);
        assert_eq!(value(&t, "LARP_RAIN_FIX"), None);
        assert_eq!(value(&l, "LARP_WEATHER_FIX"), Some("0"));
        assert_eq!(value(&l, "LARP_RAIN_FIX"), None);
        std::fs::write(
            &path,
            "{\"paths\":{\"gameDir\":\"C:\\\\G\"},\"launch\":{\"console\":\"series-x\",\"skipIntro\":false,\"streamBudget\":3000,\"cardBudget\":8192,\"ultimateEdition\":true,\"vicePack\":true,\"allowTearing\":false,\"vsync\":true,\"asyncCompute\":false,\"weatherFix\":true,\"rainFix\":true,\"dsInput\":\"native\",\"resolution\":\"2560x1440\",\"dlssPreset\":\"K\",\"keptMipsMb\":256}}",
        )
        .unwrap();
        let l = launch(&path, false, &app, Path::new("E:/Game"), &Host::default());
        assert!(!l.series_s && !l.skip_intro);
        assert_eq!(l.stream_budget, Some(3000));
        assert_eq!(l.args, ["--card-budget", "8192"]);
        for (name, want) in [
            ("LARP_NO_TEARING", "1"),
            ("LARP_VSYNC", "1"),
            ("LARP_ASYNC_COMPUTE", "0"),
            ("LARP_WEATHER_FIX", "1"),
            ("LARP_RAIN_FIX", "1"),
            ("LARP_DUALSENSE", "native"),
            ("LARP_DS_SDL", "0"),
            ("LARP_RESOLUTION", "2560x1440"),
            ("LARP_DLSS_PRESET", "K"),
            ("LARP_KEPT_MIPS_MB", "256"),
        ] {
            assert_eq!(value(&l, name), Some(want), "{name}");
        }
        assert_eq!(value(&l, "LARP_OWNED"), None);
        let t = launch(&path, true, &app, Path::new("E:/Game"), &Host::default());
        assert_eq!(value(&t, "LARP_RAIN_FIX"), None);
        assert_eq!(value(&t, "LARP_DUALSENSE"), None);
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    fn with_no_size_chosen_the_picture_fits_the_screen_as_vodkas_launcher_does() {
        let on = |screen: (u32, u32), vram_gb: f64| Host {
            screen: Some(screen),
            vram_gb: Some(vram_gb),
            ..Host::default()
        };
        for (screen, s, x) in [
            ((3840, 2400), Some("1920x1200"), Some("3840x2400")),
            ((3840, 2160), Some("2560x1440"), None),
            ((3440, 1440), Some("2560x1440"), Some("3440x1440")),
            ((2880, 1800), Some("1920x1200"), Some("2560x1600")),
            ((5120, 1440), Some("2560x1440"), Some("3440x1440")),
            ((2560, 1440), Some("2560x1440"), Some("2560x1440")),
            ((2560, 1080), None, Some("1920x1080")),
            ((1920, 1080), None, Some("1920x1080")),
            ((1280, 800), Some("1280x800"), Some("1280x800")),
            ((1366, 768), Some("1280x720"), Some("1280x720")),
            ((1080, 1920), None, None),
        ] {
            assert_eq!(
                screen_size(true, &on(screen, 16.0)).as_deref(),
                s,
                "{screen:?}"
            );
            assert_eq!(
                screen_size(false, &on(screen, 16.0)).as_deref(),
                x,
                "{screen:?}"
            );
        }
        assert_eq!(screen_size(true, &on((2560, 1440), 7.7)), None);
        assert_eq!(
            screen_size(false, &on((2560, 1440), 7.7)).as_deref(),
            Some("2560x1440")
        );
        assert_eq!(
            screen_size(true, &on((1280, 800), 4.0)).as_deref(),
            Some("1280x800")
        );
        assert_eq!(screen_size(false, &Host::default()), None);
        let app = scratch("screen");
        let path = app.join(CONFIG);
        let host = on((1920, 1080), 16.0);
        let size = |text: &str, tequila: bool| {
            std::fs::write(&path, text).unwrap();
            let l = launch(&path, tequila, &app, Path::new("E:/Game"), &host);
            value(&l, "LARP_RESOLUTION").map(str::to_owned)
        };
        let x = "{\"launch\":{\"console\":\"series-x\"}}";
        assert_eq!(size(x, false).as_deref(), Some("1920x1080"));
        assert_eq!(size(x, true), None);
        assert_eq!(
            size(
                "{\"launch\":{\"console\":\"series-x\",\"resolution\":\"3840x2160\"}}",
                false
            )
            .as_deref(),
            Some("3840x2160")
        );
        assert_eq!(
            size(
                "{\"launch\":{\"console\":\"series-x\",\"ultrawide\":true}}",
                false
            ),
            None
        );
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    fn what_the_player_set_in_the_ports_own_launcher_reaches_the_game() {
        let app = scratch("extras");
        let path = app.join(CONFIG);
        let host = Host::default();
        let start = |tequila: bool, text: &str| {
            std::fs::write(&path, text).unwrap();
            launch(&path, tequila, &app, Path::new("E:/Game"), &host)
        };
        let l = start(
            false,
            r#"{"launch":{"rrPreset":"F","resizableBar":false,"noLetterbox":true,"steadierSound":true,"gameDisplay":"primary","customEnv":"LARP_FG_CAR_FIX=0; larp_kills_go_on=all;LARP_PIPELINE_WAIT_MS=8;LARP_RESOLUTION=1280x720;LARP_DATA_DIR=C:\\x;LARP_DLSS_PATH=C:\\x;PATH=C:\\x;LARP_EMPTY="}}"#,
        );
        for (name, want) in [
            ("LARP_RR_PRESET", "F"),
            ("LARP_RESIZABLE_BAR", "off"),
            ("LARP_NO_LETTERBOX", "1"),
            ("LARP_AUDIO_BUFFER_MS", "150"),
            ("LARP_AUDIO_MMCSS", "1"),
            ("LARP_DISPLAY", "primary"),
            ("LARP_FG_CAR_FIX", "0"),
            ("LARP_KILLS_GO_ON", "all"),
            ("LARP_PIPELINE_WAIT_MS", "8"),
        ] {
            assert_eq!(value(&l, name), Some(want), "{name}");
        }
        for name in [
            "LARP_RESOLUTION",
            "LARP_DATA_DIR",
            "LARP_DLSS_PATH",
            "PATH",
            "LARP_EMPTY",
        ] {
            assert_eq!(value(&l, name), None, "{name}");
        }
        let l = start(
            false,
            r#"{"launch":{"rrPreset":"auto","resizableBar":true,"gameDisplay":"last","customEnv":""}}"#,
        );
        for name in ["LARP_RR_PRESET", "LARP_RESIZABLE_BAR", "LARP_DISPLAY"] {
            assert_eq!(value(&l, name), None, "{name}");
        }
        let l = start(
            true,
            r#"{"launch":{"rrPreset":"F","noLetterbox":true,"gameDisplay":"primary","customEnv":"LARP_FG_CAR_FIX=0"}}"#,
        );
        assert_eq!(value(&l, "LARP_RR_PRESET"), Some("F"));
        for name in ["LARP_NO_LETTERBOX", "LARP_DISPLAY", "LARP_FG_CAR_FIX"] {
            assert_eq!(value(&l, name), None, "{name}");
        }
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    fn vodkas_own_settings_are_shown_and_changed_in_its_own_file() {
        let app = scratch("fields");
        let path = app.join(CONFIG);
        let fresh = view(&path, false, true);
        let get = |v: &[crate::whiskey::FieldView], key: &str| {
            v.iter().find(|f| f.key == key).unwrap().value.clone()
        };
        assert_eq!(get(&fresh, "console"), "series-s");
        assert_eq!(get(&fresh, "stream_budget"), "auto");
        assert_eq!(get(&fresh, "subrender_workers"), "0");
        assert!(view(&path, true, true).iter().all(|f| f.key != "rain_fix"));
        assert_eq!(get(&view(&path, true, true), "subrender_workers"), "0");
        assert_eq!(get(&fresh, "rain_fix"), "on");
        assert_eq!(get(&view(&path, true, true), "weather_fix"), "on");
        std::fs::write(
            &path,
            "{\"paths\":{\"gameDir\":\"C:\\\\G\"},\"theme\":{\"preset\":\"x\"}}",
        )
        .unwrap();
        save(&path, false, "stream_budget", "3000").unwrap();
        save(&path, false, "vsync", "on").unwrap();
        save(&path, false, "subrender_workers", "6").unwrap();
        assert!(save(&path, false, "subrender_workers", "16").is_err());
        assert!(save(&path, false, "ultimate_edition", "on").is_err());
        assert!(save(&path, true, "rain_fix", "on").is_err());
        assert!(save(&path, false, "stream_budget", "1234").is_err());
        let after = view(&path, false, true);
        assert_eq!(get(&after, "stream_budget"), "3000");
        assert_eq!(get(&after, "vsync"), "on");
        assert_eq!(get(&after, "subrender_workers"), "6");
        save(&path, false, "stream_budget", "auto").unwrap();
        assert_eq!(get(&view(&path, false, true), "stream_budget"), "auto");
        let kept = stored(&path);
        assert_eq!(kept["paths"]["gameDir"], "C:\\G");
        assert_eq!(kept["theme"]["preset"], "x");
        assert_eq!(kept["launch"]["subrenderWorkers"], 6);
        let other = app.join("other").join(CONFIG);
        seed(&other, false, false, true).unwrap();
        assert_eq!(get(&view(&other, false, true), "console"), "series-x");
        seed(&other, false, true, false).unwrap();
        assert_eq!(
            get(&view(&other, false, true), "console"),
            "series-x",
            "seed only fills a missing file"
        );
        assert_eq!(
            tuned_to("resolution", "2560x1440"),
            Some(("resolution", "2560x1440".to_owned()))
        );
        assert_eq!(tuned_to("upscaler", "dlss"), None);
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    fn tequila_starts_with_what_its_own_launcher_gives_it() {
        let dir = scratch("tequila-start");
        let path = dir.join(CONFIG);
        let app = dir.join("app");
        let host = |hybrid| Host {
            cpu: crate::cpu_profile::Cpu {
                hybrid,
                x3d: false,
                threads: 20,
            },
            ..Host::default()
        };
        let start = |hybrid| launch(&path, true, &app, Path::new("E:/Game"), &host(hybrid));
        let plain = start(true);
        assert_eq!(value(&plain, "LARP_ULTRAWIDE"), None);
        assert_eq!(value(&plain, "LARP_SUBRENDER_WORKERS"), None);
        assert_eq!(value(&plain, "LARP_ASYNC_COMPUTE"), None);
        assert_eq!(
            value(&plain, "LARP_QUAD_PREWARM"),
            Some(on(roomy_memory())),
            "the engine's own default prepares twice as much, whatever the memory"
        );
        assert_eq!(value(&plain, "LARP_FRAME_CAP"), None);
        seed(&path, true, true, true).unwrap();
        let auto = start(true);
        assert_eq!(value(&auto, "LARP_SUBRENDER_WORKERS"), Some("8"));
        assert_eq!(value(&auto, "LARP_ASYNC_COMPUTE"), Some("0"));
        let one_kind = start(false);
        assert_eq!(value(&one_kind, "LARP_SUBRENDER_WORKERS"), None);
        assert_eq!(value(&one_kind, "LARP_ASYNC_COMPUTE"), None);
        save(&path, true, "cpu_profile", "custom").unwrap();
        save(&path, true, "subrender_workers", "6").unwrap();
        save(&path, true, "shown_frame_cap", "auto").unwrap();
        save(&path, true, "ultrawide", "on").unwrap();
        save(&path, true, "quad_prewarm", "on").unwrap();
        write_value(&path, "launch.rrPreset", "F".into()).unwrap();
        let own = start(true);
        assert_eq!(value(&own, "LARP_SUBRENDER_WORKERS"), Some("6"));
        assert_eq!(value(&own, "LARP_FRAME_CAP"), Some("auto"));
        assert_eq!(value(&own, "LARP_ULTRAWIDE"), Some("1"));
        assert_eq!(value(&own, "LARP_QUAD_PREWARM"), Some("1"));
        assert_eq!(value(&own, "LARP_DLSS_RR_PRESET"), Some("F"));
        assert_eq!(value(&plain, "LARP_DLSS_RR_PRESET"), None);
        assert!(save(&path, false, "cpu_profile", "auto").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_fix_an_old_launcher_saved_as_off_is_left_to_the_port_until_it_is_chosen() {
        let dir = scratch("old-off");
        let path = dir.join(CONFIG);
        let app = dir.join("app");
        let old = "{\"launch\":{\"weatherFix\":false,\"rainFix\":false}}";
        for (tequila, key, name) in [
            (false, "rain_fix", "LARP_RAIN_FIX"),
            (true, "weather_fix", "LARP_WEATHER_FIX"),
        ] {
            std::fs::write(&path, old).unwrap();
            let sent = || {
                launch(&path, tequila, &app, Path::new("E:/Game"), &Host::default())
                    .env
                    .into_iter()
                    .find(|(k, _)| k == name)
                    .map(|(_, v)| v)
            };
            let shown = |by_default: bool| {
                view(&path, tequila, by_default)
                    .into_iter()
                    .find(|f| f.key == key)
                    .unwrap()
                    .value
            };
            assert_eq!(sent(), None, "{name}");
            assert_eq!(shown(true), "on", "{name}");
            save(&path, tequila, key, "off").unwrap();
            assert_eq!(sent().as_deref(), Some("0"), "{name}");
            assert_eq!(shown(true), "off", "{name}");
            save(&path, tequila, key, "on").unwrap();
            assert_eq!(sent().as_deref(), Some("1"), "{name}");
        }
        std::fs::write(&path, old).unwrap();
        assert!(view(&path, false, false)
            .iter()
            .any(|f| f.key == "rain_fix" && f.value == "off"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
