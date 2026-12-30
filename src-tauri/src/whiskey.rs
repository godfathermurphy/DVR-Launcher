use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub(crate) const LAUNCHER: &str = "Whiskey.exe";
pub(crate) const LAUNCHER_NAME: &str = "Whiskey";
const CONFIG: &str = "whiskey-config.json";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Config {
    pub console: String,
    pub first_person: bool,
    pub skip_intro: bool,
    pub trainer: bool,
    pub weather_fix: bool,
    pub rain_fix: bool,
    pub language: String,
    pub resolution: String,
    pub display_mode: String,
    pub stretch: bool,
    pub hdr: bool,
    pub hdr_paper_white: String,
    pub hud_placement: String,
    pub hud_scale: String,
    pub perf_overlay: String,
    pub panel_corner: String,
    pub panel_scale: String,
    pub panel_opacity: String,
    pub panel_color: String,
    pub advisor: bool,
    pub texture_detail: String,
    pub motion_blur: String,
    pub exposure: String,
    pub fps_cap: String,
    pub upscaler: String,
    pub upscaler_scale: String,
    pub dlss_preset: String,
    pub sharpening: String,
    pub frame_gen: String,
    pub frame_generator: String,
    pub fg_backend: String,
    pub fg_camera: String,
    pub reflex: String,
    pub mfg_unlocker: bool,
    pub frame_warp: bool,
    pub frame_warp_reach: String,
    pub frame_warp_edge_pad: String,
    pub neural_rendering: bool,
    pub neural_rendering_scale: String,
    pub amd_rt_min_preset: bool,
    pub controls_mode: String,
    pub prompts: String,
    pub mouse_sens: String,
    pub invert_y: bool,
    pub wheel_invert: bool,
    pub vehicle_auto_center: String,
    pub keyboard_driving: String,
    pub hide_pad_cursor: bool,
    pub dualsense: bool,
    pub ds_trigger_strength: String,
    pub ds_lightbar: String,
    pub haptics_gain: String,
    pub optimize_6gb_vram: bool,
    pub ui_half_res: bool,
    pub whiskey_low_ram_12gb: bool,
    pub shader_rt_profile: String,
    pub vol_raymarch_low: bool,
    pub alpha_trans_low: bool,
    pub rt_fast_trace: bool,
    pub inflate_cache_mb: String,
    pub kept_mips_mb: String,
    pub stream_budget: String,
    pub card_budget: String,
    pub dstorage_cache_gb: String,
    pub pipeline_workers: String,
    pub keep_drawn_pipelines: bool,
    pub anti_freeze_wait: bool,
    pub streamline_vram_guard: bool,
    pub async_heap_reap: bool,
    pub dstorage_burst: bool,
    pub no_tearing: bool,
    pub force_af: String,
    pub extra_switches: String,
}

impl Default for Config {
    fn default() -> Self {
        let s = |text: &str| text.to_owned();
        Self {
            console: s("series-s"),
            first_person: false,
            skip_intro: true,
            trainer: true,
            weather_fix: false,
            rain_fix: false,
            language: s("default"),
            resolution: s("1920x1080"),
            display_mode: s("borderless"),
            stretch: false,
            hdr: false,
            hdr_paper_white: s("150"),
            hud_placement: s("default"),
            hud_scale: s("default"),
            perf_overlay: s("0"),
            panel_corner: s("top-left"),
            panel_scale: s("100"),
            panel_opacity: s("50"),
            panel_color: s("black"),
            advisor: true,
            texture_detail: s("full"),
            motion_blur: s("default"),
            exposure: s("default"),
            fps_cap: s("Uncap"),
            upscaler: s("dlss"),
            upscaler_scale: s("0.58"),
            dlss_preset: s("K"),
            sharpening: s("0.3"),
            frame_gen: s("2x"),
            frame_generator: s("dlss"),
            fg_backend: s("ngx"),
            fg_camera: s("default"),
            reflex: s("on"),
            mfg_unlocker: false,
            frame_warp: false,
            frame_warp_reach: s("1.9"),
            frame_warp_edge_pad: s("auto"),
            neural_rendering: false,
            neural_rendering_scale: s("100%"),
            amd_rt_min_preset: false,
            controls_mode: s("auto"),
            prompts: s("auto"),
            mouse_sens: s("1"),
            invert_y: false,
            wheel_invert: false,
            vehicle_auto_center: s("1"),
            keyboard_driving: s("default"),
            hide_pad_cursor: true,
            dualsense: false,
            ds_trigger_strength: s("medium"),
            ds_lightbar: s("dynamic"),
            haptics_gain: s("8"),
            optimize_6gb_vram: false,
            ui_half_res: false,
            whiskey_low_ram_12gb: false,
            shader_rt_profile: s("stock"),
            vol_raymarch_low: false,
            alpha_trans_low: false,
            rt_fast_trace: false,
            inflate_cache_mb: s("0"),
            kept_mips_mb: s("Auto"),
            stream_budget: s("Auto"),
            card_budget: s("Auto"),
            dstorage_cache_gb: s("Auto"),
            pipeline_workers: s("Auto"),
            keep_drawn_pipelines: false,
            anti_freeze_wait: false,
            streamline_vram_guard: false,
            async_heap_reap: false,
            dstorage_burst: false,
            no_tearing: false,
            force_af: s("16"),
            extra_switches: String::new(),
        }
    }
}

pub(crate) struct FieldDef {
    pub key: &'static str,
    pub group: &'static str,
    pub choices: &'static [&'static str],
}

const SWITCH: &[&str] = &[];

const fn field(
    key: &'static str,
    group: &'static str,
    choices: &'static [&'static str],
) -> FieldDef {
    FieldDef {
        key,
        group,
        choices,
    }
}

pub(crate) const FIELDS: &[FieldDef] = &[
    field("console", "play", &["series-s", "series-x"]),
    field("fps_cap", "play", &["30", "40", "60", "Uncap"]),
    field("skip_intro", "play", SWITCH),
    field("first_person", "play", SWITCH),
    field("trainer", "play", SWITCH),
    field(
        "language",
        "play",
        &["default", "en", "de", "fr", "es", "pt-BR", "ru", "zh-CN"],
    ),
    field(
        "resolution",
        "picture",
        &[
            "1280x720",
            "1600x900",
            "1664x936",
            "1920x1080",
            "2560x1440",
            "3440x1440",
            "3840x2160",
        ],
    ),
    field("display_mode", "picture", &["borderless", "windowed"]),
    field("stretch", "picture", SWITCH),
    field("hdr", "picture", SWITCH),
    field(
        "hdr_paper_white",
        "picture",
        &["100", "150", "200", "250", "300"],
    ),
    field(
        "exposure",
        "picture",
        &[
            "default", "-1.0", "-0.5", "-0.25", "+0.25", "+0.35", "+0.5", "+0.75", "+1.0", "+1.5",
        ],
    ),
    field(
        "hud_placement",
        "picture",
        &["default", "centered", "screen edges"],
    ),
    field(
        "hud_scale",
        "picture",
        &["default", "50%", "75%", "100%", "125%", "150%"],
    ),
    field("motion_blur", "picture", &["default", "off", "on"]),
    field(
        "texture_detail",
        "picture",
        &["full", "1 level down", "2 levels down"],
    ),
    field("force_af", "picture", &["0", "4", "8", "16"]),
    field("no_tearing", "picture", SWITCH),
    field("upscaler", "upscaling", &["dlss", "fsr", "off"]),
    field(
        "upscaler_scale",
        "upscaling",
        &["0.3333", "0.5", "0.5333", "0.58", "0.667", "0.77", "1.0"],
    ),
    field("dlss_preset", "upscaling", &["Default", "J", "K", "M"]),
    field(
        "sharpening",
        "upscaling",
        &["off", "0.1", "0.3", "0.5", "0.7", "1.0"],
    ),
    field("frame_gen", "upscaling", &["off", "2x", "3x", "4x", "5x"]),
    field("frame_generator", "upscaling", &["dlss", "fsr", "mvfg"]),
    field("fg_backend", "upscaling", &["ngx", "streamline"]),
    field("reflex", "upscaling", &["off", "on", "boost"]),
    field("mfg_unlocker", "upscaling", SWITCH),
    field("frame_warp", "upscaling", SWITCH),
    field(
        "frame_warp_reach",
        "upscaling",
        &["1.0", "1.5", "1.9", "2.5", "3.0", "4.0"],
    ),
    field("neural_rendering", "upscaling", SWITCH),
    field(
        "neural_rendering_scale",
        "upscaling",
        &["100%", "75%", "50%", "25%"],
    ),
    field("perf_overlay", "overlay", &["0", "mini", "1"]),
    field(
        "panel_corner",
        "overlay",
        &["top-left", "top-right", "bottom-left", "bottom-right"],
    ),
    field(
        "panel_scale",
        "overlay",
        &["70", "80", "90", "100", "120", "140"],
    ),
    field("panel_opacity", "overlay", &["0", "25", "50", "75", "100"]),
    field(
        "panel_color",
        "overlay",
        &[
            "black", "brown", "graphite", "midnight", "navy", "petrol", "forest", "wine", "plum",
            "violet",
        ],
    ),
    field("advisor", "overlay", SWITCH),
    field("optimize_6gb_vram", "tuning", SWITCH),
    field("whiskey_low_ram_12gb", "tuning", SWITCH),
    field(
        "shader_rt_profile",
        "tuning",
        &["stock", "balanced", "extreme"],
    ),
    field("ui_half_res", "tuning", SWITCH),
    field("vol_raymarch_low", "tuning", SWITCH),
    field("alpha_trans_low", "tuning", SWITCH),
    field("rt_fast_trace", "tuning", SWITCH),
    field("amd_rt_min_preset", "tuning", SWITCH),
    field("keep_drawn_pipelines", "tuning", SWITCH),
    field("anti_freeze_wait", "tuning", SWITCH),
    field("streamline_vram_guard", "tuning", SWITCH),
    field("async_heap_reap", "tuning", SWITCH),
    field("dstorage_burst", "tuning", SWITCH),
    field("inflate_cache_mb", "tuning", &["0", "96", "128", "192"]),
    field(
        "kept_mips_mb",
        "tuning",
        &["Auto", "96", "128", "192", "256", "512"],
    ),
    field(
        "stream_budget",
        "tuning",
        &[
            "Auto", "2000", "2150", "2560", "2800", "3000", "3200", "3500", "4000",
        ],
    ),
    field(
        "card_budget",
        "tuning",
        &["Auto", "4096", "6144", "8192", "10240", "12288"],
    ),
    field("weather_fix", "tuning", SWITCH),
    field("rain_fix", "tuning", SWITCH),
    field(
        "dstorage_cache_gb",
        "tuning",
        &["Auto", "2", "4", "6", "8", "12"],
    ),
    field("pipeline_workers", "tuning", &["Auto", "2", "4", "6"]),
    field("controls_mode", "controls", &["auto", "mnk", "pad"]),
    field(
        "prompts",
        "controls",
        &["auto", "xbox", "playstation", "keys"],
    ),
    field(
        "mouse_sens",
        "controls",
        &["0.25", "0.5", "0.75", "1", "1.25", "1.5", "2", "3"],
    ),
    field("invert_y", "controls", SWITCH),
    field("wheel_invert", "controls", SWITCH),
    field("vehicle_auto_center", "controls", &["1", "auto", "0"]),
    field("hide_pad_cursor", "controls", SWITCH),
    field("dualsense", "controls", SWITCH),
    field(
        "ds_trigger_strength",
        "controls",
        &["off", "weak", "medium", "strong"],
    ),
    field(
        "ds_lightbar",
        "controls",
        &["dynamic", "off", "amber", "blue", "red", "magenta", "white"],
    ),
    field(
        "haptics_gain",
        "controls",
        &["0", "4", "6", "8", "10", "12"],
    ),
];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct FieldView {
    pub key: &'static str,
    pub group: &'static str,
    pub kind: &'static str,
    pub choices: Vec<&'static str>,
    pub value: String,
}

fn as_text(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::Bool(on) => Some(if *on { "on" } else { "off" }.to_owned()),
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn stored(path: &Path) -> serde_json::Map<String, serde_json::Value> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| {
            serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')).ok()
        })
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default()
}

pub(crate) fn view(path: &Path) -> Vec<FieldView> {
    let saved = stored(path);
    let defaults = serde_json::to_value(Config::default()).unwrap_or_default();
    FIELDS
        .iter()
        .map(|f| {
            let value = saved
                .get(f.key)
                .and_then(as_text)
                .or_else(|| defaults.get(f.key).and_then(as_text))
                .unwrap_or_default();
            FieldView {
                key: f.key,
                group: f.group,
                kind: if f.choices.is_empty() {
                    "switch"
                } else {
                    "choice"
                },
                choices: f.choices.to_vec(),
                value,
            }
        })
        .collect()
}

pub(crate) fn save(path: &Path, key: &str, value: &str) -> Result<(), String> {
    let f = FIELDS
        .iter()
        .find(|f| f.key == key)
        .ok_or_else(|| format!("Unknown Whiskey setting: {key}"))?;
    let json = if f.choices.is_empty() {
        match value {
            "on" => serde_json::Value::Bool(true),
            "off" => serde_json::Value::Bool(false),
            _ => return Err(format!("{key} is on or off, not {value}")),
        }
    } else if f.choices.contains(&value) {
        serde_json::Value::String(value.to_owned())
    } else {
        return Err(format!("{value} is not one of {key}'s choices"));
    };
    let mut saved = stored(path);
    saved.insert(key.to_owned(), json);
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(saved))
        .map_err(|e| e.to_string())?;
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

const SCALES: &[(&str, &str)] = &[
    ("native", "1.0"),
    ("ultra quality", "0.77"),
    ("quality", "0.667"),
    ("balanced", "0.58"),
    ("performance", "0.5"),
    ("ultra performance", "0.3333"),
];

pub(crate) struct Machine {
    pub busy: Option<f64>,
    pub vram_gb: f64,
    pub ram_gb: f64,
    pub amd: bool,
    pub nvidia: bool,
}

pub(crate) fn recommended(m: &Machine) -> Vec<(&'static str, &'static str)> {
    let low_ram = m.ram_gb <= 13.0;
    let nvidia = m.nvidia && !m.amd;
    let yes = |flag: bool| if flag { "on" } else { "off" };
    let pick = |flag: bool, a: &'static str, b: &'static str| if flag { a } else { b };
    let small = m.vram_gb <= 6.5;
    let mid = !small && m.vram_gb <= 9.0;
    let big = !small && !mid;
    let full = m
        .busy
        .is_some_and(|b| b >= crate::auto_tune::CARD_FULL_BUSY);
    let store = if low_ram { "4" } else { "6" };
    let inflate = if low_ram { "128" } else { "192" };
    let mut out = vec![
        (
            "console",
            pick(big && !m.amd && !full, "series-x", "series-s"),
        ),
        (
            "resolution",
            pick(big && m.vram_gb >= 15.0 && !full, "2560x1440", "1920x1080"),
        ),
        ("upscaler", pick(nvidia, "dlss", "fsr")),
        ("upscaler_scale", pick(big, "0.667", "0.58")),
        ("dlss_preset", "K"),
        ("sharpening", pick(small, "0.5", "0.3")),
        ("frame_gen", pick(nvidia, "2x", "off")),
        ("frame_generator", pick(nvidia, "dlss", "fsr")),
        ("fg_backend", pick(nvidia, "streamline", "ngx")),
        ("reflex", pick(nvidia, "on", "off")),
        ("frame_warp", "off"),
        ("texture_detail", pick(small, "1 level down", "full")),
        ("motion_blur", "off"),
        ("optimize_6gb_vram", yes(small)),
        ("ui_half_res", yes(small)),
        ("whiskey_low_ram_12gb", yes(low_ram)),
        (
            "shader_rt_profile",
            if small {
                pick(nvidia, "extreme", "balanced")
            } else {
                pick(mid, "balanced", "stock")
            },
        ),
        ("vol_raymarch_low", yes(small)),
        ("alpha_trans_low", yes(small)),
        ("rt_fast_trace", yes(!big)),
        ("amd_rt_min_preset", yes(m.amd)),
        ("keep_drawn_pipelines", yes(!small)),
        ("anti_freeze_wait", "on"),
        ("streamline_vram_guard", "off"),
        ("async_heap_reap", "on"),
        ("dstorage_burst", "on"),
        ("inflate_cache_mb", pick(big, "192", inflate)),
        (
            "kept_mips_mb",
            if small {
                "128"
            } else if m.vram_gb >= 12.0 {
                "Auto"
            } else {
                "256"
            },
        ),
        ("stream_budget", "Auto"),
        ("dstorage_cache_gb", pick(big, "6", store)),
        ("pipeline_workers", pick(low_ram, "4", "Auto")),
        ("controls_mode", "auto"),
        ("prompts", "auto"),
    ];
    out.retain(|(key, value)| !(*key == "frame_gen" && *value == "off"));
    out
}

pub(crate) fn recommended_tuning(m: &Machine) -> Vec<(&'static str, &'static str)> {
    recommended(m)
        .into_iter()
        .filter(|(key, _)| FIELDS.iter().any(|f| f.key == *key && f.group == "tuning"))
        .collect()
}

pub(crate) fn tune_field(key: &str) -> Option<&'static str> {
    Some(match key {
        "upscaler" => "upscaler",
        "upscaler_mode" => "upscaler_scale",
        "upscaler_sharpening" => "sharpening",
        "texture_detail" => "texture_detail",
        "resolution" => "resolution",
        "frame_generation" => "frame_gen",
        "frame_generator" => "frame_generator",
        "hdr" => "hdr",
        _ => return None,
    })
}

fn nearest<'a>(choices: &[&'a str], want: f64) -> Option<&'a str> {
    choices
        .iter()
        .filter_map(|c| c.parse::<f64>().ok().map(|n| (*c, (n - want).abs())))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(c, _)| c)
}

fn choices_of(field: &str) -> &'static [&'static str] {
    FIELDS
        .iter()
        .find(|f| f.key == field)
        .map(|f| f.choices)
        .unwrap_or(&[])
}

pub(crate) fn tune_value(key: &str, cfg: &Config) -> Option<String> {
    Some(match key {
        "upscaler" => cfg.upscaler.clone(),
        "upscaler_mode" => {
            let scale: f64 = cfg.upscaler_scale.parse().ok()?;
            SCALES
                .iter()
                .filter_map(|(mode, s)| s.parse::<f64>().ok().map(|n| (*mode, (n - scale).abs())))
                .min_by(|a, b| a.1.total_cmp(&b.1))?
                .0
                .to_owned()
        }
        "upscaler_sharpening" => cfg.sharpening.clone(),
        "texture_detail" => cfg.texture_detail.clone(),
        "resolution" => cfg.resolution.clone(),
        "frame_generation" => cfg.frame_gen.clone(),
        "hdr" => if cfg.hdr { "on" } else { "off" }.to_owned(),
        _ => return None,
    })
}

pub(crate) fn tuned_to(key: &str, value: &str) -> Option<(&'static str, String)> {
    let field = tune_field(key)?;
    let choices = choices_of(field);
    let value = match key {
        "upscaler_mode" => SCALES.iter().find(|(mode, _)| *mode == value)?.1.to_owned(),
        "upscaler_sharpening" => match value {
            "off" | "default" => "off".to_owned(),
            _ => nearest(choices, value.parse().ok()?)?.to_owned(),
        },
        "hdr" => match value {
            "on" | "off" => value.to_owned(),
            _ => return None,
        },
        _ => value.to_owned(),
    };
    (choices.is_empty() || choices.contains(&value.as_str())).then_some((field, value))
}

pub(crate) fn backup_path(path: &Path) -> PathBuf {
    path.with_file_name("whiskey-config.before-dvr.json")
}

pub(crate) fn root_of(exe: &Path) -> Option<PathBuf> {
    let name = exe.file_name()?.to_string_lossy().to_ascii_lowercase();
    if name != "larp.exe" {
        return None;
    }
    let dir = exe.parent()?;
    if dir.join(LAUNCHER).is_file() {
        return Some(dir.to_path_buf());
    }
    if !dir
        .file_name()?
        .to_string_lossy()
        .eq_ignore_ascii_case("bin")
    {
        return None;
    }
    let root = dir.parent()?;
    root.join(LAUNCHER).is_file().then(|| root.to_path_buf())
}

pub(crate) fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(base).join("Whiskey").join(CONFIG))
}

pub(crate) fn read(path: &Path) -> Config {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(text.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Launch {
    pub series_s: bool,
    pub skip_intro: bool,
    pub stream_budget: Option<u32>,
    pub args: Vec<String>,
    pub managed: &'static [&'static str],
    pub env: Vec<(String, String)>,
}

pub(crate) const MANAGED: &[&str] = &[
    "LARP_LANGUAGE",
    "LARP_FIRST_PERSON",
    "LARP_RESOLUTION",
    "LARP_DISPLAY_MODE",
    "LARP_BORDERLESS_EXACT",
    "LARP_STRETCH",
    "LARP_HDR",
    "LARP_HDR_PAPER_WHITE",
    "LARP_HUD_PLACEMENT",
    "LARP_HUD_SCALE",
    "LARP_PERF_OVERLAY",
    "LARP_PANEL_CORNER",
    "LARP_PANEL_SCALE",
    "LARP_PANEL_OPACITY",
    "LARP_PANEL_COLOR",
    "LARP_NO_ADVISOR",
    "LARP_MOTION_BLUR",
    "LARP_EXPOSURE",
    "LARP_FRAME_RATE",
    "LARP_UPSCALER",
    "LARP_UPSCALER_SCALE",
    "LARP_DLSS_PRESET",
    "LARP_SHARPENING",
    "LARP_REFLEX",
    "LARP_TEXTURE_DETAIL",
    "LARP_FRAME_GENERATION",
    "LARP_FRAME_GENERATOR",
    "LARP_FG_BACKEND",
    "LARP_PRESENT_QUEUE",
    "LARP_MFG_UNLOCKER",
    "LARP_FRAME_WARP",
    "LARP_FRAME_WARP_MAX_DEG",
    "LARP_FRAME_WARP_EDGE_PAD",
    "LARP_DLSS_NR",
    "LARP_DLSS_NR_SCALE",
    "LARP_KEEP_WORLD_LOAD",
    "LARP_KEEP_DRAWN_PIPELINES",
    "LARP_QUAD_PREWARM",
    "LARP_PIPELINE_WAIT_MS",
    "LARP_STREAMLINE_VRAM_GUARD",
    "WHISKEY_ASYNC_HEAP_REAP",
    "WHISKEY_DSTORAGE_BURST",
    "WHISKEY_UNLOCK_DLC",
    "LARP_PIPELINE_WORKERS",
    "LARP_PRELOAD_THREADS",
    "LARP_PRELOAD_CPU",
    "LARP_DSTORAGE_CACHE_GB",
    "LARP_XMA_PRIORITY",
    "LARP_TITLE_WATCHDOG",
    "LARP_SEND_AS_PREPARED",
    "LARP_HOST_FLOAT",
    "LARP_ASYNC_RESIDENT",
    "LARP_SHED_DXIL",
    "LARP_UI_HALF",
    "LARP_EXTREME_TUNE",
    "LARP_TIER_A_TUNE",
    "LARP_VOL_RAYMARCH_LOW",
    "LARP_ALPHA_TRANS_LOW",
    "LARP_RT_TLAS_FAST_TRACE",
    "LARP_INFLATE_CACHE_MB",
    "LARP_KEPT_MIPS_MB",
    "LARP_WHISKEY_LOW_RAM",
    "LARP_DRIVER_CACHE_QUIET",
    "LARP_DSTORAGE_STAGING_MB",
    "LARP_DSTORAGE_WORKERS",
    "LARP_CONTROLS",
    "LARP_PROMPTS",
    "LARP_MOUSE_SENS",
    "LARP_MOUSE_INVERT_Y",
    "LARP_WHEEL_SCROLL_INVERT",
    "LARP_VEHICLE_AUTO_CENTER",
    "LARP_MAP_MOUSE",
    "LARP_DS_TRIGGERS",
    "LARP_DS_HAPTICS",
    "LARP_DS_TRIGGER_STRENGTH",
    "LARP_DS_LIGHTBAR",
    "LARP_HAPTICS_GAIN_DB",
    "LARP_DUALSENSE",
    "LARP_NO_TEARING",
    "LARP_TRAINER",
    "LARP_FORCE_AF",
];

fn beside_or_in_bin(root: &Path, name: &str) -> PathBuf {
    let direct = root.join(name);
    if direct.is_dir() {
        return direct;
    }
    root.join("bin").join(name)
}

fn mfg_file(root: &Path) -> Option<PathBuf> {
    [root.join("mfg"), root.join("bin").join("mfg")]
        .iter()
        .flat_map(|dir| [dir.join("winmm.dll"), dir.join("MFGUnlocker.dll")])
        .find(|file| file.is_file())
}

fn latewarp_installed(root: &Path) -> bool {
    let local = ["dlss", "dlss-latewarp", "streamline"].iter().any(|name| {
        root.join(name).join("nvngx_latewarp.dll").is_file()
            || root
                .join("bin")
                .join(name)
                .join("nvngx_latewarp.dll")
                .is_file()
    });
    local || (!cfg!(test) && latewarp_on_this_pc())
}

fn latewarp_on_this_pc() -> bool {
    crate::dvr_kits::by_id("frameWarp").is_some_and(crate::dvr_kits::found)
        || std::fs::read_dir(r"C:\ProgramData\NVIDIA\NGX\models\latewarp").is_ok_and(|entries| {
            entries
                .flatten()
                .any(|entry| entry.path().join("nvngx_latewarp.dll").is_file())
        })
}

fn set(env: &mut Vec<(String, String)>, name: &str, value: &str) {
    env.push((name.to_owned(), value.to_owned()));
}

fn on(flag: bool) -> &'static str {
    if flag {
        "1"
    } else {
        "0"
    }
}

fn number(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

#[derive(Clone, Copy)]
struct Host {
    amd: bool,
    threads: usize,
    version: (u64, u64, u64),
}

const NEWEST: (u64, u64, u64) = (u64::MAX, 0, 0);

fn program(root: &Path) -> PathBuf {
    let beside = root.join("larp.exe");
    if beside.is_file() {
        return beside;
    }
    root.join("bin").join("larp.exe")
}

fn version_at(root: &Path) -> (u64, u64, u64) {
    let recorded = root
        .parent()
        .and_then(Path::parent)
        .and_then(crate::release::read)
        .and_then(|record| crate::found_update::semver(&record.tag));
    recorded
        .or_else(|| {
            crate::found_update::version_of(&program(root))
                .and_then(|version| crate::found_update::semver(&version))
        })
        .unwrap_or(NEWEST)
}

pub(crate) fn known_fields(root: &Path, fields: Vec<FieldView>) -> Vec<FieldView> {
    const NEEDS: &[(&str, &str)] = &[
        ("card_budget", "card-budget"),
        ("weather_fix", "LARP_WEATHER_FIX"),
        ("rain_fix", "LARP_RAIN_FIX"),
    ];
    let words: Vec<&str> = NEEDS.iter().map(|(_, word)| *word).collect();
    let said = crate::launch_profile::program_says(&program(root), &words);
    fields
        .into_iter()
        .filter(|field| {
            NEEDS
                .iter()
                .position(|(key, _)| *key == field.key)
                .is_none_or(|at| said.as_ref().is_some_and(|said| said[at]))
        })
        .collect()
}

pub(crate) fn launch(cfg: &Config, root: &Path, game_dir: &Path) -> Launch {
    let host = Host {
        amd: crate::release::amd_card(),
        threads: std::thread::available_parallelism().map_or(4, usize::from),
        version: version_at(root),
    };
    launch_for(cfg, root, game_dir, host)
}

fn dlss_model(cfg: &Config, version: (u64, u64, u64)) -> Option<&str> {
    let chosen = cfg.dlss_preset.trim();
    if !chosen.is_empty() && !chosen.eq_ignore_ascii_case("default") {
        return Some(chosen);
    }
    if version < (0, 7, 6) {
        return None;
    }
    let scale: f64 = cfg.upscaler_scale.trim().parse().unwrap_or(0.58);
    Some(match scale {
        s if s <= 0.38 => "L",
        s if s <= 0.55 => "M",
        _ => "K",
    })
}

fn chosen_number(text: &str) -> Option<u32> {
    let text = text.trim();
    (!text.eq_ignore_ascii_case("auto") && !text.eq_ignore_ascii_case("default"))
        .then(|| number(text))
        .flatten()
}

fn launch_for(cfg: &Config, root: &Path, game_dir: &Path, host: Host) -> Launch {
    let Host {
        amd,
        threads,
        version,
    } = host;
    let mut env = Vec::new();
    let e = &mut env;
    set(e, "LARP_GAME_DIR", &game_dir.to_string_lossy());
    let replace = beside_or_in_bin(root, "shader-replace");
    if replace.is_dir() {
        set(e, "LARP_SHADER_REPLACE", &replace.to_string_lossy());
    }
    if cfg.language != "default" {
        set(e, "LARP_LANGUAGE", &cfg.language);
    }
    if cfg.first_person {
        set(e, "LARP_FIRST_PERSON", "on");
    }
    let resolution = cfg.resolution.trim();
    if !["", "auto", "default"].contains(&resolution.to_ascii_lowercase().as_str()) {
        set(e, "LARP_RESOLUTION", resolution);
    }
    set(e, "LARP_DISPLAY_MODE", &cfg.display_mode);
    if cfg.display_mode == "borderless" {
        set(e, "LARP_BORDERLESS_EXACT", "1");
    }
    if cfg.stretch {
        set(e, "LARP_STRETCH", "1");
    }
    if cfg.hdr {
        set(e, "LARP_HDR", "1");
        set(e, "LARP_HDR_PAPER_WHITE", &cfg.hdr_paper_white);
    }
    if cfg.hud_placement != "default" {
        set(e, "LARP_HUD_PLACEMENT", &cfg.hud_placement);
    }
    if cfg.hud_scale != "default" {
        set(e, "LARP_HUD_SCALE", &cfg.hud_scale);
    }
    set(e, "LARP_PERF_OVERLAY", &cfg.perf_overlay);
    set(e, "LARP_PANEL_CORNER", &cfg.panel_corner);
    set(e, "LARP_PANEL_SCALE", &cfg.panel_scale);
    set(e, "LARP_PANEL_OPACITY", &cfg.panel_opacity);
    set(e, "LARP_PANEL_COLOR", &cfg.panel_color);
    set(e, "LARP_NO_ADVISOR", on(!cfg.advisor));
    if cfg.motion_blur != "default" {
        set(e, "LARP_MOTION_BLUR", &cfg.motion_blur);
    }
    if cfg.exposure != "default" {
        set(e, "LARP_EXPOSURE", &cfg.exposure);
    }
    let fps = if cfg.fps_cap.eq_ignore_ascii_case("Uncap") {
        "240"
    } else {
        cfg.fps_cap.as_str()
    };
    set(e, "LARP_FRAME_RATE", fps);
    set(e, "LARP_UPSCALER", &cfg.upscaler);
    if cfg.upscaler != "off" {
        set(e, "LARP_UPSCALER_SCALE", &cfg.upscaler_scale);
    }
    if let Some(model) = dlss_model(cfg, version).filter(|_| cfg.upscaler == "dlss") {
        set(e, "LARP_DLSS_PRESET", model);
    }
    let sharpening = if cfg.sharpening == "off" {
        "0"
    } else {
        cfg.sharpening.as_str()
    };
    set(e, "LARP_SHARPENING", sharpening);
    set(e, "LARP_REFLEX", &cfg.reflex);
    set(e, "LARP_TEXTURE_DETAIL", &cfg.texture_detail);
    let mfg = mfg_file(root).filter(|_| !amd && cfg.mfg_unlocker);
    let xess = cfg.frame_generator == "xess";
    let own_steps = xess || (cfg.frame_generator == "mvfg" && version >= (0, 7, 6));
    let frame_gen = match cfg.frame_gen.as_str() {
        "3x" | "4x" | "5x" | "6x" if mfg.is_none() && !own_steps => "2x",
        other => other,
    };
    let backend = if amd || matches!(cfg.fg_backend.as_str(), "ngx" | "native") {
        "ngx"
    } else {
        "streamline"
    };
    set(e, "LARP_FRAME_GENERATION", frame_gen);
    if frame_gen != "off" {
        let generator = if amd && cfg.frame_generator == "dlss" {
            "fsr"
        } else {
            cfg.frame_generator.as_str()
        };
        set(e, "LARP_FRAME_GENERATOR", generator);
    }
    let xess_steps = match frame_gen {
        "2x" => Some("2"),
        "3x" => Some("3"),
        "4x" | "5x" | "6x" => Some("4"),
        _ => None,
    };
    if let Some(steps) = xess_steps.filter(|_| xess) {
        set(e, "LARP_XESS_FG", steps);
        set(e, "LARP_MFG_UNLOCKER", "0");
    } else {
        set(e, "LARP_FG_BACKEND", backend);
        if frame_gen != "off" {
            set(e, "LARP_PRESENT_QUEUE", "1");
        }
        if backend == "streamline" && matches!(cfg.fg_camera.trim(), "projection" | "real") {
            set(e, "LARP_FG_CAMERA", cfg.fg_camera.trim());
        }
        match &mfg {
            _ if backend == "ngx" && !amd && cfg.mfg_unlocker => {
                set(e, "LARP_MFG_UNLOCKER", "1");
            }
            Some(file) => {
                set(e, "LARP_MFG_UNLOCKER", "1");
                set(e, "LARP_MFG_UNLOCKER_DLL", &file.to_string_lossy());
            }
            None => set(e, "LARP_MFG_UNLOCKER", "0"),
        }
    }
    if !amd && cfg.frame_warp && latewarp_installed(root) {
        set(e, "LARP_FRAME_WARP", "1");
        if !cfg.frame_warp_reach.trim().is_empty() {
            set(e, "LARP_FRAME_WARP_MAX_DEG", cfg.frame_warp_reach.trim());
        }
        let pad = cfg.frame_warp_edge_pad.trim();
        if !pad.is_empty() && !pad.eq_ignore_ascii_case("auto") {
            set(e, "LARP_FRAME_WARP_EDGE_PAD", pad);
        }
    }
    if !amd && cfg.neural_rendering {
        set(e, "LARP_DLSS_NR", "1");
        let scale = cfg.neural_rendering_scale.trim();
        if matches!(scale, "100%" | "75%" | "50%" | "25%") {
            set(e, "LARP_DLSS_NR_SCALE", scale);
        }
    }
    if amd && cfg.amd_rt_min_preset {
        set(e, "LARP_TIER_A_TUNE", "1");
        set(e, "LARP_RT_TLAS_FAST_TRACE", "1");
    }
    set(e, "LARP_KEEP_WORLD_LOAD", "1");
    if cfg.keep_drawn_pipelines {
        set(e, "LARP_KEEP_DRAWN_PIPELINES", "1");
        if !cfg.whiskey_low_ram_12gb {
            set(e, "LARP_QUAD_PREWARM", "1");
        }
    } else {
        set(e, "LARP_KEEP_DRAWN_PIPELINES", "0");
    }
    if cfg.whiskey_low_ram_12gb {
        set(e, "LARP_PRELOAD_NO_DEPTH", "drawn");
    }
    if cfg.anti_freeze_wait {
        set(e, "LARP_PIPELINE_WAIT_MS", "16");
    }
    if cfg.streamline_vram_guard || cfg.optimize_6gb_vram {
        set(e, "LARP_STREAMLINE_VRAM_GUARD", "1");
    }
    if cfg.async_heap_reap {
        set(e, "WHISKEY_ASYNC_HEAP_REAP", "1");
    }
    if cfg.dstorage_burst {
        set(e, "WHISKEY_DSTORAGE_BURST", "1");
    }
    if cfg.pipeline_workers != "Auto" {
        if let Some(workers) = number(&cfg.pipeline_workers) {
            set(e, "LARP_PRELOAD_THREADS", &workers.to_string());
        }
    }
    if cfg.dstorage_cache_gb != "Auto" {
        if let Some(gb) = number(&cfg.dstorage_cache_gb) {
            set(e, "LARP_DSTORAGE_CACHE_GB", &gb.to_string());
        }
    }
    set(e, "LARP_XMA_PRIORITY", "1");
    set(e, "LARP_TITLE_WATCHDOG", "0");
    if version < (0, 7, 6) || cfg.whiskey_low_ram_12gb || cfg.optimize_6gb_vram {
        set(e, "LARP_SEND_AS_PREPARED", "0");
    }
    set(e, "LARP_HOST_FLOAT", "1");
    set(e, "LARP_ASYNC_RESIDENT", "1");
    set(e, "LARP_SHED_DXIL", "1");
    set(e, "LARP_UI_HALF", on(cfg.ui_half_res));
    match cfg.shader_rt_profile.as_str() {
        "extreme" => set(e, "LARP_EXTREME_TUNE", "1"),
        "balanced" if cfg.optimize_6gb_vram => set(e, "LARP_TIER_A_TUNE", "1"),
        _ => {}
    }
    if cfg.vol_raymarch_low {
        set(e, "LARP_VOL_RAYMARCH_LOW", "1");
    }
    if cfg.alpha_trans_low {
        set(e, "LARP_ALPHA_TRANS_LOW", "1");
    }
    if cfg.rt_fast_trace {
        set(e, "LARP_RT_TLAS_FAST_TRACE", "1");
    }
    if let Some(mb) = number(&cfg.inflate_cache_mb) {
        set(e, "LARP_INFLATE_CACHE_MB", &mb.to_string());
    }
    if cfg.kept_mips_mb != "Auto" {
        if let Some(mb) = number(&cfg.kept_mips_mb) {
            set(e, "LARP_KEPT_MIPS_MB", &mb.to_string());
        }
    }
    if cfg.whiskey_low_ram_12gb {
        set(e, "LARP_WHISKEY_LOW_RAM", "1");
        set(e, "LARP_DRIVER_CACHE_QUIET", "1");
        let staging = if version < (0, 7, 1) { "64" } else { "48" };
        set(e, "LARP_DSTORAGE_STAGING_MB", staging);
        let six = threads >= 12 && version >= (0, 7, 6);
        set(e, "LARP_DSTORAGE_WORKERS", if six { "6" } else { "4" });
        if cfg.dstorage_cache_gb == "Auto" {
            let cache = if version < (0, 7, 9) { "2" } else { "8" };
            set(e, "LARP_DSTORAGE_CACHE_GB", cache);
        }
    }
    set(e, "LARP_CONTROLS", &cfg.controls_mode);
    set(e, "LARP_PROMPTS", &cfg.prompts);
    set(e, "LARP_MOUSE_SENS", &cfg.mouse_sens);
    set(e, "LARP_MOUSE_INVERT_Y", on(cfg.invert_y));
    set(e, "LARP_WHEEL_SCROLL_INVERT", on(cfg.wheel_invert));
    set(e, "LARP_VEHICLE_AUTO_CENTER", &cfg.vehicle_auto_center);
    match cfg.keyboard_driving.to_ascii_lowercase().as_str() {
        "on" => set(e, "LARP_KEYBOARD_DRIVING", "1"),
        "off" => set(e, "LARP_KEYBOARD_DRIVING", "0"),
        _ => {}
    }
    if cfg.hide_pad_cursor {
        set(e, "LARP_MAP_MOUSE", "0");
    }
    if cfg.dualsense {
        set(e, "LARP_DS_TRIGGERS", "1");
        let haptics = if version < (0, 7, 6) { "1" } else { "auto" };
        set(e, "LARP_DS_HAPTICS", haptics);
        set(e, "LARP_DS_TRIGGER_STRENGTH", &cfg.ds_trigger_strength);
        set(e, "LARP_DS_LIGHTBAR", &cfg.ds_lightbar);
        set(e, "LARP_HAPTICS_GAIN_DB", &cfg.haptics_gain);
    } else {
        set(e, "LARP_DUALSENSE", "0");
        set(e, "LARP_DS_TRIGGERS", "0");
        set(e, "LARP_DS_HAPTICS", "0");
    }
    if cfg.no_tearing {
        set(e, "LARP_NO_TEARING", "1");
    }
    if cfg.trainer {
        set(e, "LARP_TRAINER", "1");
    }
    if cfg.weather_fix {
        set(e, "LARP_WEATHER_FIX", "1");
    }
    if cfg.rain_fix {
        set(e, "LARP_RAIN_FIX", "1");
    }
    if let Some(af) = number(&cfg.force_af).filter(|af| *af > 0) {
        set(e, "LARP_FORCE_AF", &af.to_string());
    }
    for line in cfg.extra_switches.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let name = name.trim();
        let name = if name.starts_with("LARP_") {
            name.to_owned()
        } else {
            format!("LARP_{name}")
        };
        let value = value.trim();
        if name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
            && crate::launch_profile::safe_switch(&name, value)
        {
            env.push((name, value.to_owned()));
        }
    }
    let stream_budget = chosen_number(&cfg.stream_budget).filter(|mb| *mb >= 1024);
    let card_budget = chosen_number(&cfg.card_budget)
        .filter(|mb| *mb >= 2048)
        .filter(|_| {
            crate::launch_profile::program_says(&program(root), &["card-budget"])
                .is_some_and(|said| said[0])
        });
    Launch {
        series_s: cfg.console == "series-s",
        skip_intro: cfg.skip_intro,
        stream_budget,
        args: card_budget
            .map(|mb| vec!["--card-budget".to_owned(), mb.to_string()])
            .unwrap_or_default(),
        managed: MANAGED,
        env,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changes_toward(
        path: &Path,
        wanted: Vec<(&'static str, &'static str)>,
    ) -> Vec<(&'static str, String, String)> {
        let now = view(path);
        wanted
            .into_iter()
            .filter_map(|(key, want)| {
                let from = now.iter().find(|f| f.key == key)?.value.clone();
                (from != want).then(|| (key, from, want.to_owned()))
            })
            .collect()
    }

    fn tuning_changes(path: &Path, m: &Machine) -> Vec<(&'static str, String, String)> {
        changes_toward(path, recommended_tuning(m))
    }

    fn recommended_changes(path: &Path, m: &Machine) -> Vec<(&'static str, String, String)> {
        changes_toward(path, recommended(m))
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-whiskey-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn value<'a>(l: &'a Launch, name: &str) -> Option<&'a str> {
        l.env
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    fn host(amd: bool, version: (u64, u64, u64)) -> Host {
        Host {
            amd,
            threads: 20,
            version,
        }
    }

    #[test]
    fn every_whiskey_version_starts_with_its_own_launchers_values() {
        let root = scratch("versions");
        let game = Path::new("E:/Game");
        let plain = Config::default();
        let low = Config {
            whiskey_low_ram_12gb: true,
            keep_drawn_pipelines: true,
            dualsense: true,
            ..Config::default()
        };
        for (version, split, staging, workers, cache, haptics) in [
            ((0, 7, 0), false, "64", "4", "2", "1"),
            ((0, 7, 2), false, "48", "4", "2", "1"),
            ((0, 7, 5), false, "48", "4", "2", "1"),
            ((0, 7, 6), true, "48", "6", "2", "auto"),
            ((0, 7, 9), true, "48", "6", "8", "auto"),
            (NEWEST, true, "48", "6", "8", "auto"),
        ] {
            let l = launch_for(&plain, &root, game, host(false, version));
            let off = (!split).then_some("0");
            assert_eq!(value(&l, "LARP_SEND_AS_PREPARED"), off, "{version:?}");
            assert_eq!(value(&l, "LARP_PRELOAD_NO_DEPTH"), None);
            assert_eq!(value(&l, "LARP_STREAMLINE_VRAM_GUARD"), None);
            let l = launch_for(&low, &root, game, host(false, version));
            assert_eq!(value(&l, "LARP_SEND_AS_PREPARED"), Some("0"));
            assert_eq!(value(&l, "LARP_PRELOAD_NO_DEPTH"), Some("drawn"));
            assert_eq!(value(&l, "LARP_KEEP_DRAWN_PIPELINES"), Some("1"));
            assert_eq!(value(&l, "LARP_QUAD_PREWARM"), None);
            assert_eq!(value(&l, "LARP_DSTORAGE_STAGING_MB"), Some(staging));
            assert_eq!(value(&l, "LARP_DSTORAGE_WORKERS"), Some(workers));
            assert_eq!(value(&l, "LARP_DSTORAGE_CACHE_GB"), Some(cache));
            assert_eq!(value(&l, "LARP_DS_HAPTICS"), Some(haptics));
        }
        let few = Host {
            threads: 8,
            ..host(false, (0, 7, 9))
        };
        let l = launch_for(&low, &root, game, few);
        assert_eq!(value(&l, "LARP_DSTORAGE_WORKERS"), Some("4"));
        let model = |scale: &str, preset: &str, version| {
            let cfg = Config {
                upscaler_scale: scale.into(),
                dlss_preset: preset.into(),
                ..Config::default()
            };
            value(
                &launch_for(&cfg, &root, game, host(false, version)),
                "LARP_DLSS_PRESET",
            )
            .map(str::to_owned)
        };
        for (scale, want) in [
            ("0.3333", "L"),
            ("0.5", "M"),
            ("0.5333", "M"),
            ("0.58", "K"),
            ("1.0", "K"),
        ] {
            assert_eq!(
                model(scale, "Default", (0, 7, 9)).as_deref(),
                Some(want),
                "{scale}"
            );
            assert_eq!(model(scale, "Default", (0, 7, 5)), None, "{scale}");
            assert_eq!(model(scale, "J", (0, 7, 9)).as_deref(), Some("J"));
        }
        let small = Config {
            optimize_6gb_vram: true,
            ..Config::default()
        };
        let l = launch_for(&small, &root, game, host(false, (0, 7, 9)));
        assert_eq!(value(&l, "LARP_STREAMLINE_VRAM_GUARD"), Some("1"));
        assert_eq!(value(&l, "LARP_SEND_AS_PREPARED"), Some("0"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn what_the_player_set_in_whiskey_itself_is_not_left_out() {
        let root = scratch("own-choices");
        let game = Path::new("E:/Game");
        let cfg = Config {
            resolution: "Auto".into(),
            card_budget: "6144".into(),
            weather_fix: true,
            rain_fix: true,
            keyboard_driving: "off".into(),
            fg_backend: "streamline".into(),
            fg_camera: "projection".into(),
            frame_gen: "3x".into(),
            frame_generator: "xess".into(),
            ..Config::default()
        };
        let l = launch_for(&cfg, &root, game, host(false, (0, 7, 9)));
        assert_eq!(value(&l, "LARP_RESOLUTION"), None);
        assert_eq!(value(&l, "LARP_WEATHER_FIX"), Some("1"));
        assert_eq!(value(&l, "LARP_RAIN_FIX"), Some("1"));
        assert_eq!(value(&l, "LARP_KEYBOARD_DRIVING"), Some("0"));
        assert_eq!(value(&l, "LARP_XESS_FG"), Some("3"));
        assert_eq!(value(&l, "LARP_MFG_UNLOCKER"), Some("0"));
        assert_eq!(value(&l, "LARP_FG_BACKEND"), None);
        assert!(
            l.args.is_empty(),
            "a program that does not know the option would not start"
        );
        std::fs::write(root.join("larp.exe"), b"MZ --card-budget").unwrap();
        let l = launch_for(&cfg, &root, game, host(false, (0, 7, 9)));
        assert_eq!(l.args, ["--card-budget", "6144"]);
        let shown = known_fields(&root, view(&root.join("none.json")));
        assert!(shown.iter().any(|f| f.key == "card_budget"));
        assert!(shown.iter().all(|f| f.key != "rain_fix"));
        assert_eq!(shown.len(), FIELDS.len() - 2);
        std::fs::create_dir_all(root.join("mfg")).unwrap();
        let file = root.join("mfg").join("MFGUnlocker.dll");
        std::fs::write(&file, b"MZ").unwrap();
        let unlocked = Config {
            frame_generator: "dlss".into(),
            mfg_unlocker: true,
            ..cfg
        };
        let l = launch_for(&unlocked, &root, game, host(false, (0, 7, 9)));
        assert_eq!(value(&l, "LARP_FRAME_GENERATION"), Some("3x"));
        assert_eq!(value(&l, "LARP_FG_CAMERA"), Some("projection"));
        assert_eq!(value(&l, "LARP_MFG_UNLOCKER"), Some("1"));
        assert_eq!(
            value(&l, "LARP_MFG_UNLOCKER_DLL"),
            Some(file.to_string_lossy().as_ref())
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn whiskeys_version_comes_from_the_install_record() {
        let target = scratch("record");
        let app = target.join("from-release").join("app");
        std::fs::create_dir_all(&app).unwrap();
        assert_eq!(version_at(&app), NEWEST);
        std::fs::write(app.join("CHANGELOG.md"), "# Changes\n\n## [0.7.3]\n").unwrap();
        std::fs::write(app.join("larp.exe"), b"MZ").unwrap();
        assert_eq!(version_at(&app), (0, 7, 3));
        crate::release::write(
            &target,
            &crate::release::Record {
                tag: "v0.7.2".into(),
                asset: "Whiskey-v0.7.2-NVIDIA-windows.zip".into(),
                kind: crate::release::Kind::Zip,
                source: None,
            },
        )
        .unwrap();
        assert_eq!(version_at(&app), (0, 7, 2));
        let _ = std::fs::remove_dir_all(&target);
    }

    #[test]
    fn whiskeys_own_settings_are_shown_and_changed_in_its_own_file() {
        let root = scratch("fields");
        let path = root.join("Whiskey").join(CONFIG);
        let fresh = view(&path);
        assert_eq!(fresh.len(), FIELDS.len());
        let get =
            |v: &[FieldView], key: &str| v.iter().find(|f| f.key == key).unwrap().value.clone();
        assert_eq!(get(&fresh, "optimize_6gb_vram"), "off");
        assert_eq!(get(&fresh, "pipeline_workers"), "Auto");
        assert_eq!(get(&fresh, "fps_cap"), "Uncap");
        assert_eq!(get(&fresh, "console"), "series-s");
        assert!(FIELDS.iter().all(|f| f.key != "unlock_dlc"));
        let defaults = serde_json::to_value(Config::default()).unwrap();
        assert!(
            FIELDS.iter().all(|f| defaults.get(f.key).is_some()),
            "every field has Whiskey's default"
        );
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "{\"game_dir\":\"C:\\\\G\",\"theme\":\"light\",\"optimize_6gb_vram\":true}",
        )
        .unwrap();
        save(&path, "optimize_6gb_vram", "off").unwrap();
        save(&path, "fps_cap", "40").unwrap();
        assert!(save(&path, "fps_cap", "45").is_err());
        assert!(save(&path, "unlock_dlc", "on").is_err());
        assert!(save(&path, "skip_intro", "maybe").is_err());
        let after = view(&path);
        assert_eq!(get(&after, "optimize_6gb_vram"), "off");
        assert_eq!(get(&after, "fps_cap"), "40");
        let kept = stored(&path);
        assert_eq!(kept["theme"], "light");
        assert_eq!(kept["game_dir"], "C:\\G");
        assert_eq!(kept["optimize_6gb_vram"], false);
        let cfg = read(&path);
        assert!(!cfg.optimize_6gb_vram);
        assert_eq!(cfg.fps_cap, "40");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn best_settings_land_in_whiskeys_own_settings() {
        let cfg = Config::default();
        assert_eq!(
            tune_value("upscaler_mode", &cfg).as_deref(),
            Some("balanced")
        );
        assert_eq!(tune_value("frame_generation", &cfg).as_deref(), Some("2x"));
        assert_eq!(tune_value("hdr", &cfg).as_deref(), Some("off"));
        assert_eq!(tune_value("ssro_sample_count", &cfg), None);
        assert_eq!(
            tuned_to("upscaler_mode", "balanced"),
            Some(("upscaler_scale", "0.58".to_owned()))
        );
        assert_eq!(
            tuned_to("upscaler_mode", "native"),
            Some(("upscaler_scale", "1.0".to_owned()))
        );
        assert_eq!(
            tuned_to("upscaler_sharpening", "0.3"),
            Some(("sharpening", "0.3".to_owned()))
        );
        assert_eq!(
            tuned_to("upscaler_sharpening", "0.2"),
            Some(("sharpening", "0.3".to_owned()))
        );
        assert_eq!(
            tuned_to("texture_detail", "full"),
            Some(("texture_detail", "full".to_owned()))
        );
        assert_eq!(
            tuned_to("resolution", "2560x1440"),
            Some(("resolution", "2560x1440".to_owned()))
        );
        assert_eq!(tuned_to("resolution", "5120x1440"), None);
        assert_eq!(tuned_to("upscaler", "xess"), None);
        assert_eq!(tuned_to("hdr", "on"), Some(("hdr", "on".to_owned())));
        assert_eq!(tuned_to("crowd_density", "75%"), None);
    }

    #[test]
    fn whiskeys_own_runtime_is_found_behind_its_launcher() {
        let root = scratch("root");
        let larp = root.join("bin").join("larp.exe");
        std::fs::create_dir_all(larp.parent().unwrap()).unwrap();
        std::fs::write(&larp, b"MZ").unwrap();
        assert_eq!(root_of(&larp), None);
        std::fs::write(root.join(LAUNCHER), b"MZ").unwrap();
        assert_eq!(root_of(&larp), Some(root.clone()));
        assert_eq!(root_of(&root.join(LAUNCHER)), None);
        let beside = root.join("larp.exe");
        std::fs::write(&beside, b"MZ").unwrap();
        assert_eq!(root_of(&beside), Some(root.clone()));
        let alone = scratch("alone");
        std::fs::write(alone.join("larp.exe"), b"MZ").unwrap();
        assert_eq!(root_of(&alone.join("larp.exe")), None);
        let _ = std::fs::remove_dir_all(&alone);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn dvr_starts_whiskey_the_way_its_launcher_does() {
        let root = scratch("launch");
        std::fs::create_dir_all(root.join("shader-replace")).unwrap();
        let l = launch_for(
            &Config::default(),
            &root,
            Path::new("E:/Game"),
            host(false, (0, 7, 2)),
        );
        assert!(l.series_s);
        assert!(l.skip_intro);
        assert_eq!(l.stream_budget, None);
        for (name, want) in [
            ("LARP_GAME_DIR", "E:/Game"),
            ("LARP_RESOLUTION", "1920x1080"),
            ("LARP_DISPLAY_MODE", "borderless"),
            ("LARP_BORDERLESS_EXACT", "1"),
            ("LARP_FRAME_RATE", "240"),
            ("LARP_UPSCALER", "dlss"),
            ("LARP_UPSCALER_SCALE", "0.58"),
            ("LARP_DLSS_PRESET", "K"),
            ("LARP_SHARPENING", "0.3"),
            ("LARP_REFLEX", "on"),
            ("LARP_TEXTURE_DETAIL", "full"),
            ("LARP_FRAME_GENERATION", "2x"),
            ("LARP_FRAME_GENERATOR", "dlss"),
            ("LARP_FG_BACKEND", "ngx"),
            ("LARP_PRESENT_QUEUE", "1"),
            ("LARP_MFG_UNLOCKER", "0"),
            ("LARP_KEEP_WORLD_LOAD", "1"),
            ("LARP_KEEP_DRAWN_PIPELINES", "0"),
            ("LARP_SHED_DXIL", "1"),
            ("LARP_UI_HALF", "0"),
            ("LARP_INFLATE_CACHE_MB", "0"),
            ("LARP_NO_ADVISOR", "0"),
            ("LARP_TRAINER", "1"),
            ("LARP_FORCE_AF", "16"),
            ("LARP_MAP_MOUSE", "0"),
            ("LARP_DUALSENSE", "0"),
        ] {
            assert_eq!(value(&l, name), Some(want), "{name}");
        }
        assert_eq!(
            value(&l, "LARP_SHADER_REPLACE"),
            Some(root.join("shader-replace").to_string_lossy().as_ref())
        );
        for never in [
            "WHISKEY_UNLOCK_DLC",
            "LARP_HDR",
            "LARP_EXTREME_TUNE",
            "LARP_TIER_A_TUNE",
            "LARP_PIPELINE_WORKERS",
            "LARP_PIPELINE_WAIT_MS",
            "LARP_WHISKEY_LOW_RAM",
            "LARP_DSTORAGE_CACHE_GB",
            "LARP_KEPT_MIPS_MB",
            "LARP_FRAME_WARP",
        ] {
            assert_eq!(value(&l, never), None, "{never}");
        }
        let many = Config {
            frame_gen: "4x".into(),
            mfg_unlocker: true,
            frame_warp: true,
            frame_warp_edge_pad: "0.1".into(),
            neural_rendering: true,
            neural_rendering_scale: "50%".into(),
            amd_rt_min_preset: true,
            ..Config::default()
        };
        let l = launch_for(&many, &root, Path::new("E:/Game"), host(false, (0, 7, 2)));
        assert_eq!(value(&l, "LARP_FRAME_GENERATION"), Some("2x"));
        assert_eq!(value(&l, "LARP_MFG_UNLOCKER"), Some("1"));
        assert_eq!(value(&l, "LARP_MFG_UNLOCKER_DLL"), None);
        assert_eq!(value(&l, "LARP_FRAME_WARP"), None);
        assert_eq!(value(&l, "LARP_TIER_A_TUNE"), None);
        std::fs::create_dir_all(root.join("mfg")).unwrap();
        std::fs::write(root.join("mfg").join("MFGUnlocker.dll"), b"MZ").unwrap();
        std::fs::create_dir_all(root.join("dlss")).unwrap();
        std::fs::write(root.join("dlss").join("nvngx_latewarp.dll"), b"MZ").unwrap();
        let l = launch_for(&many, &root, Path::new("E:/Game"), host(false, (0, 7, 2)));
        assert_eq!(value(&l, "LARP_FRAME_GENERATION"), Some("4x"));
        assert_eq!(value(&l, "LARP_MFG_UNLOCKER"), Some("1"));
        assert_eq!(value(&l, "LARP_FRAME_WARP"), Some("1"));
        assert_eq!(value(&l, "LARP_FRAME_WARP_MAX_DEG"), Some("1.9"));
        assert_eq!(value(&l, "LARP_FRAME_WARP_EDGE_PAD"), Some("0.1"));
        assert_eq!(value(&l, "LARP_DLSS_NR"), Some("1"));
        assert_eq!(value(&l, "LARP_DLSS_NR_SCALE"), Some("50%"));
        let amd = launch_for(&many, &root, Path::new("E:/Game"), host(true, (0, 7, 2)));
        assert_eq!(
            value(&amd, "LARP_DLSS_NR"),
            None,
            "the AMD edition has no DLSS 5"
        );
        assert_eq!(value(&amd, "LARP_FRAME_GENERATION"), Some("2x"));
        assert_eq!(value(&amd, "LARP_FRAME_GENERATOR"), Some("fsr"));
        assert_eq!(value(&amd, "LARP_MFG_UNLOCKER"), Some("0"));
        assert_eq!(value(&amd, "LARP_FRAME_WARP"), None);
        assert_eq!(value(&amd, "LARP_TIER_A_TUNE"), Some("1"));
        assert_eq!(value(&amd, "LARP_RT_TLAS_FAST_TRACE"), Some("1"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn whiskeys_own_rules_tune_it_for_this_pc() {
        let get = |m: &Machine, key: &str| {
            recommended_tuning(m)
                .into_iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v)
        };
        let this_pc = Machine {
            busy: None,
            vram_gb: 8.0,
            ram_gb: 32.0,
            amd: false,
            nvidia: true,
        };
        assert_eq!(get(&this_pc, "whiskey_low_ram_12gb"), Some("off"));
        assert_eq!(get(&this_pc, "pipeline_workers"), Some("Auto"));
        assert_eq!(get(&this_pc, "dstorage_cache_gb"), Some("6"));
        assert_eq!(get(&this_pc, "shader_rt_profile"), Some("balanced"));
        assert_eq!(get(&this_pc, "keep_drawn_pipelines"), Some("on"));
        assert_eq!(get(&this_pc, "amd_rt_min_preset"), Some("off"));
        let small = Machine {
            busy: None,
            vram_gb: 6.0,
            ram_gb: 12.0,
            amd: false,
            nvidia: true,
        };
        assert_eq!(get(&small, "whiskey_low_ram_12gb"), Some("on"));
        assert_eq!(get(&small, "pipeline_workers"), Some("4"));
        assert_eq!(get(&small, "optimize_6gb_vram"), Some("on"));
        assert_eq!(get(&small, "shader_rt_profile"), Some("extreme"));
        assert_eq!(get(&small, "stream_budget"), Some("Auto"));
        assert_eq!(get(&small, "kept_mips_mb"), Some("128"));
        let big = Machine {
            busy: None,
            vram_gb: 16.0,
            ram_gb: 32.0,
            amd: true,
            nvidia: false,
        };
        assert_eq!(get(&big, "shader_rt_profile"), Some("stock"));
        assert_eq!(get(&big, "amd_rt_min_preset"), Some("on"));
        assert_eq!(get(&big, "rt_fast_trace"), Some("off"));
        assert_eq!(get(&big, "kept_mips_mb"), Some("Auto"));
        let eight = Machine {
            busy: None,
            vram_gb: 8.0,
            ram_gb: 32.0,
            amd: false,
            nvidia: true,
        };
        assert_eq!(get(&eight, "kept_mips_mb"), Some("256"));
        let full = |m: &Machine, key: &str| {
            recommended(m)
                .into_iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v)
        };
        for (key, want) in [
            ("console", "series-s"),
            ("resolution", "1920x1080"),
            ("upscaler", "dlss"),
            ("upscaler_scale", "0.58"),
            ("dlss_preset", "K"),
            ("sharpening", "0.3"),
            ("frame_gen", "2x"),
            ("frame_generator", "dlss"),
            ("fg_backend", "streamline"),
            ("reflex", "on"),
            ("texture_detail", "full"),
            ("motion_blur", "off"),
        ] {
            assert_eq!(full(&this_pc, key), Some(want), "{key}");
        }
        assert_eq!(full(&small, "texture_detail"), Some("1 level down"));
        for m in [&this_pc, &small, &big] {
            assert_eq!(full(m, "fps_cap"), None, "the frame cap stays the player's");
        }
        assert_eq!(full(&big, "console"), Some("series-s"), "Radeon");
        let rtx = Machine {
            amd: false,
            nvidia: true,
            ..big
        };
        assert_eq!(full(&rtx, "console"), Some("series-x"));
        let rtx_full = Machine {
            busy: Some(89.0),
            ..rtx
        };
        assert_eq!(
            full(&rtx_full, "console"),
            Some("series-s"),
            "the card was full last session"
        );
        assert_eq!(full(&rtx_full, "resolution"), Some("1920x1080"));
        let rtx_room = Machine {
            busy: Some(70.0),
            ..rtx
        };
        assert_eq!(full(&rtx_room, "console"), Some("series-x"));
        assert_eq!(full(&big, "resolution"), Some("2560x1440"));
        assert_eq!(full(&big, "upscaler_scale"), Some("0.667"));
        assert_eq!(full(&big, "reflex"), Some("off"));
        assert_eq!(full(&big, "upscaler"), Some("fsr"));
        assert_eq!(
            full(&big, "frame_gen"),
            None,
            "frame generation is never turned off"
        );
        assert!(recommended_tuning(&this_pc)
            .iter()
            .all(|(k, _)| *k != "console"));
        for m in [&this_pc, &small, &big] {
            for (key, value) in recommended(m) {
                let field = FIELDS.iter().find(|f| f.key == key).unwrap();
                assert!(
                    field.choices.is_empty() || field.choices.contains(&value),
                    "{key}={value}"
                );
                assert_ne!(key, "unlock_dlc");
            }
        }
        let root = scratch("tuning");
        let path = root.join(CONFIG);
        std::fs::write(
            &path,
            "{\"whiskey_low_ram_12gb\":true,\"pipeline_workers\":\"4\"}",
        )
        .unwrap();
        let changes = tuning_changes(&path, &this_pc);
        assert!(changes.contains(&("whiskey_low_ram_12gb", "on".to_owned(), "off".to_owned())));
        assert!(changes.iter().all(|(k, _, _)| *k != "fps_cap"));
        let every = recommended_changes(&path, &this_pc);
        assert!(every.iter().all(|(k, _, _)| *k != "fps_cap"));
        assert!(every.contains(&("fg_backend", "ngx".to_owned(), "streamline".to_owned())));
        assert!(changes.contains(&("pipeline_workers", "4".to_owned(), "Auto".to_owned())));
        let fixed = Config {
            pipeline_workers: "6".into(),
            ..Config::default()
        };
        let l = launch_for(&fixed, &root, Path::new("E:/Game"), host(false, (0, 7, 2)));
        assert_eq!(value(&l, "LARP_PRELOAD_THREADS"), Some("6"));
        assert_eq!(value(&l, "LARP_PIPELINE_WORKERS"), None);
        assert!(l.managed.contains(&"LARP_PIPELINE_WORKERS"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_players_own_choices_in_whiskey_carry_over() {
        let root = scratch("choices");
        let path = root.join(CONFIG);
        std::fs::write(
            &path,
            "\u{feff}{\"console\":\"series-x\",\"skip_intro\":false,\"fps_cap\":\"40\",\"optimize_6gb_vram\":false,\"whiskey_low_ram_12gb\":false,\"dstorage_cache_gb\":\"Auto\",\"shader_rt_profile\":\"extreme\",\"hdr\":true,\"frame_gen\":\"off\",\"stream_budget\":\"3000\",\"unlock_dlc\":true,\"extra_switches\":\"FOO=1\\n# note\\nLARP_BAR=2\\nlarp_bad=3\",\"has_configured\":true}",
        )
        .unwrap();
        let cfg = read(&path);
        let l = launch(&cfg, &root, Path::new("E:/Game"));
        assert!(!l.series_s);
        assert!(!l.skip_intro);
        assert_eq!(l.stream_budget, Some(3000));
        assert_eq!(value(&l, "LARP_FRAME_RATE"), Some("40"));
        assert_eq!(value(&l, "LARP_TIER_A_TUNE"), None);
        assert_eq!(value(&l, "LARP_EXTREME_TUNE"), Some("1"));
        assert_eq!(value(&l, "LARP_WHISKEY_LOW_RAM"), None);
        assert_eq!(value(&l, "LARP_DSTORAGE_CACHE_GB"), None);
        assert_eq!(value(&l, "LARP_HDR"), Some("1"));
        assert_eq!(value(&l, "LARP_HDR_PAPER_WHITE"), Some("150"));
        assert_eq!(value(&l, "LARP_FRAME_GENERATOR"), None);
        assert_eq!(value(&l, "LARP_FOO"), Some("1"));
        assert_eq!(value(&l, "LARP_BAR"), Some("2"));
        assert_eq!(value(&l, "LARP_larp_bad"), None);
        assert!(l.env.iter().all(|(k, _)| !k.contains("UNLOCK_DLC")));
        assert_eq!(read(&root.join("missing.json")), Config::default());
        std::fs::write(&path, "not json").unwrap();
        assert_eq!(read(&path), Config::default());
        let _ = std::fs::remove_dir_all(&root);
    }
}
