use crate::larp_schema::Def;
use crate::system::Vendor;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub(crate) struct Facts {
    pub vendor: Option<Vendor>,
    pub gpu: String,
    pub vram_gb: f64,
    pub threads: u32,
    pub ram_gb: f64,
    pub mfg_unlocker: bool,
    pub int8_frame_generation: bool,
    pub hags_on: Option<bool>,
    pub display: Option<(u32, u32)>,
    pub hz: Option<u32>,
    pub nvidia_driver: Option<(u32, u32)>,
    pub collapse_fix: Option<bool>,
    pub driver_bug_seen: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Pick {
    pub key: String,
    pub value: String,
    pub why: &'static str,
}

#[derive(Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub(crate) struct Record {
    pub set: BTreeMap<String, String>,
    pub mine: BTreeSet<String>,
}

pub(crate) const RECORD: &str = "dvr-auto.json";

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Measured {
    pub fps: f64,
    pub low: Option<f64>,
    pub vram: Option<f64>,
    pub busy: Option<f64>,
    pub minutes: f64,
    #[serde(default)]
    pub collapsed: Option<f64>,
    #[serde(default)]
    pub stepped: bool,
}

const CLEAN_MINUTES: f64 = 60.0;

pub(crate) fn clean_minutes(collapsed_at: f64) -> f64 {
    collapsed_at.max(CLEAN_MINUTES)
}

pub(crate) fn carry_collapse(m: &mut Measured, before: Option<&Measured>) {
    if m.collapsed.is_some() {
        return;
    }
    if let Some(before) = before.filter(|before| {
        before
            .collapsed
            .is_some_and(|at| m.minutes < clean_minutes(at))
    }) {
        m.collapsed = before.collapsed;
        m.stepped = before.stepped;
    }
}

pub(crate) fn measured_path(workspace: &Path, slug: &str) -> PathBuf {
    workspace
        .join("bench")
        .join("measured")
        .join(format!("{slug}.json"))
}

pub(crate) fn read_measured(path: &Path) -> Option<Measured> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

pub(crate) fn write_measured(path: &Path, m: &Measured) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string(m) {
        let _ = std::fs::write(path, text);
    }
}

fn step<'a>(ladder: &[&'a str], from: &str, by: isize) -> Option<&'a str> {
    let at = ladder.iter().position(|v| *v == from)? as isize + by;
    (0..ladder.len() as isize)
        .contains(&at)
        .then(|| ladder[at as usize])
}

const TEXTURES: &[&str] = &["full", "1 level down", "2 levels down"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Tier {
    Small,
    Gb6,
    Gb8,
    Gb12,
    Gb16,
}

pub(crate) fn tier(vram_gb: f64) -> Option<Tier> {
    let mb = vram_gb * 1024.0;
    (mb > 0.0).then_some(if mb < 5500.0 {
        Tier::Small
    } else if mb < 7000.0 {
        Tier::Gb6
    } else if mb < 9000.0 {
        Tier::Gb8
    } else if mb < 13500.0 {
        Tier::Gb12
    } else {
        Tier::Gb16
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Family {
    Rtx(u32),
    Radeon(u32),
    ArcB,
    Other,
}

fn number_after(name: &str, tag: &str) -> Option<u32> {
    let rest = &name[name.find(tag)? + tag.len()..];
    let digits: String = rest
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

pub(crate) fn family(f: &Facts) -> Family {
    let name = f.gpu.to_ascii_uppercase();
    match f.vendor {
        Some(Vendor::Nvidia) => rtx_generation(&f.gpu).map_or(Family::Other, Family::Rtx),
        Some(Vendor::Amd) => match number_after(&name, "RX") {
            Some(n) if n >= 9000 => Family::Radeon(4),
            Some(n) if n >= 7000 => Family::Radeon(3),
            Some(n) if n >= 6000 => Family::Radeon(2),
            _ => Family::Other,
        },
        Some(Vendor::Intel)
            if name.contains("ARC")
                && name.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| {
                    w.len() >= 4 && w.starts_with('B') && w[1..].chars().all(|c| c.is_ascii_digit())
                }) =>
        {
            Family::ArcB
        }
        _ => Family::Other,
    }
}

pub(crate) fn tuned(
    f: &Facts,
    defs: &[Def],
    m: Option<&Measured>,
    now: &dyn Fn(&str) -> String,
) -> Vec<Pick> {
    let mut out = picks(f, defs, now);
    settle(&mut out, f, m, defs, now);
    out
}

pub(crate) fn settle(
    out: &mut Vec<Pick>,
    f: &Facts,
    m: Option<&Measured>,
    defs: &[Def],
    now: &dyn Fn(&str) -> String,
) {
    if let Some(m) = m {
        adjust(out, m, defs, now);
        generation_by_measure(out, f, m, defs, now);
        hold_memory(out, m, now);
    }
    if card_full(m) {
        hold_load(out, now);
    }
}

pub(crate) const MEMORY_TIGHT: f64 = 0.80;
pub(crate) const MEMORY_FULL: f64 = 0.97;
const STUTTERS: f64 = 0.6;

fn hold_memory(out: &mut Vec<Pick>, m: &Measured, now: &dyn Fn(&str) -> String) {
    if m.vram.is_none_or(|v| v < MEMORY_TIGHT) {
        return;
    }
    keep_texture_down(out, now);
    let mode_now = now("upscaler_mode");
    if MODES.contains(&mode_now.as_str()) {
        out.retain(|p| p.key != "upscaler_mode" || mode_scale(&p.value) <= mode_scale(&mode_now));
    }
}

const FG_ROOM_BUSY: f64 = 75.0;
const FG_FULL_BUSY: f64 = 92.0;
pub(crate) const FG_FULL_VRAM: f64 = 0.92;

pub(crate) fn generation_most(f: &Facts) -> u32 {
    let dlss = f.hags_on != Some(false);
    match family(f) {
        Family::Rtx(g) if g >= 50 && dlss => 4,
        Family::Rtx(g) if g >= 40 && dlss && f.mfg_unlocker => 4,
        Family::Rtx(g) if g >= 40 => 2,
        Family::Rtx(_) if dlss && f.mfg_unlocker => 2,
        _ => 0,
    }
}

const RADEON_1440_GB: f64 = 15.0;

pub(crate) fn radeon(f: &Facts) -> bool {
    f.vendor == Some(Vendor::Amd)
}

fn res1440(f: &Facts, tier: Tier) -> Option<&'static str> {
    match f.vendor {
        Some(Vendor::Nvidia) if tier >= Tier::Gb12 => Some("res1440"),
        Some(Vendor::Amd) if f.vram_gb >= RADEON_1440_GB => Some("res1440Radeon"),
        _ => None,
    }
}

fn lowest_base(times: u32) -> f64 {
    match times {
        4 => 35.0,
        3 => 30.0,
        _ => 24.0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Room {
    Full,
    Tight,
    Free,
}

fn room(f: &Facts, m: &Measured) -> Option<Room> {
    let tier = tier(f.vram_gb)?;
    if m.collapsed.is_some()
        || m.busy.is_some_and(|b| b >= FG_FULL_BUSY)
        || m.vram.is_some_and(|v| v >= FG_FULL_VRAM)
    {
        return Some(Room::Full);
    }
    let memory_limit = if tier <= Tier::Gb8 { 0.80 } else { 0.85 };
    let free = m.busy.is_some_and(|b| b <= FG_ROOM_BUSY)
        && m.vram.map_or(tier >= Tier::Gb12, |v| v <= memory_limit);
    Some(if free { Room::Free } else { Room::Tight })
}

fn refresh(f: &Facts) -> f64 {
    f64::from(f.hz.filter(|&hz| (30..=1000).contains(&hz)).unwrap_or(60))
}

fn fitting(f: &Facts, m: &Measured) -> Option<u32> {
    let tier = tier(f.vram_gb)?;
    if room(f, m)? != Room::Free {
        return None;
    }
    let hz = refresh(f);
    (2..=generation_most(f)).rev().find(|&times| {
        let memory = times < 3 || tier >= Tier::Gb12 || m.vram.is_some_and(|v| v <= 0.75);
        memory && m.fps >= lowest_base(times) && m.fps * f64::from(times) <= hz * 1.05
    })
}

fn generation_by_measure(
    out: &mut Vec<Pick>,
    f: &Facts,
    m: &Measured,
    defs: &[Def],
    now: &dyn Fn(&str) -> String,
) {
    let offered = |key: &str, value: &str| {
        defs.iter()
            .any(|d| d.key == key && !d.launch_only && d.choices.iter().any(|c| c == value))
    };
    let current = now("frame_generation");
    let on = !(current.is_empty()
        || current.eq_ignore_ascii_case("off")
        || current.eq_ignore_ascii_case(crate::larp_settings::DEFAULT));
    let set = |out: &mut Vec<Pick>, value: &str, why: &'static str| {
        out.retain(|p| p.key != "frame_generation");
        if !current.eq_ignore_ascii_case(value) && offered("frame_generation", value) {
            out.push(Pick {
                key: "frame_generation".to_owned(),
                value: value.to_owned(),
                why,
            });
        }
    };
    let keep = |out: &mut Vec<Pick>| {
        if !on {
            out.retain(|p| p.key != "frame_generation");
        }
    };
    if m.collapsed.is_some() {
        keep(out);
        return;
    }
    if generation_most(f) < 2 {
        return;
    }
    let Some(room) = room(f, m) else {
        return;
    };
    if m.busy.is_none() && room != Room::Full {
        return;
    }
    match (room, fitting(f, m)) {
        (Room::Free, Some(times)) => {
            let why = match times {
                4 => "mfg4x",
                3 => "mfg3x",
                _ => "fgMeasured",
            };
            set(out, &format!("{times}x"), why);
            if times >= 3
                && matches!(family(f), Family::Rtx(_))
                && !now("frame_generator").eq_ignore_ascii_case("dlss")
                && offered("frame_generator", "dlss")
                && !out.iter().any(|p| p.key == "frame_generator")
            {
                out.push(Pick {
                    key: "frame_generator".to_owned(),
                    value: "dlss".to_owned(),
                    why: "mfgDlss",
                });
            }
        }
        _ => keep(out),
    }
}

pub(crate) fn texture_level(value: &str) -> Option<usize> {
    let value = if value == crate::larp_settings::DEFAULT {
        "full"
    } else {
        value
    };
    TEXTURES.iter().position(|t| *t == value)
}

fn keep_texture_down(out: &mut Vec<Pick>, now: &dyn Fn(&str) -> String) {
    let current = texture_level(&now("texture_detail"));
    out.retain(|p| p.key != "texture_detail" || texture_level(&p.value) >= current);
}

pub(crate) fn takes_a_step(m: &Measured) -> bool {
    !m.stepped && (m.collapsed.is_some() || m.vram.is_some_and(|v| v >= FG_FULL_VRAM))
}

fn adjust(out: &mut Vec<Pick>, m: &Measured, defs: &[Def], now: &dyn Fn(&str) -> String) {
    let collapse = m.collapsed.is_some() && !m.stepped;
    if !takes_a_step(m) {
        if m.collapsed.is_some() {
            keep_texture_down(out, now);
        }
        return;
    }
    let texture_now = now("texture_detail");
    let texture = out
        .iter()
        .find(|p| p.key == "texture_detail")
        .filter(|p| texture_level(&p.value) > texture_level(&texture_now))
        .map_or(texture_now, |p| p.value.clone());
    let texture = if texture == crate::larp_settings::DEFAULT {
        "full".to_owned()
    } else {
        texture
    };
    let offered = |key: &str, value: &str| {
        defs.iter()
            .any(|d| d.key == key && !d.launch_only && d.choices.iter().any(|c| c == value))
    };
    if let Some(next) = step(TEXTURES, &texture, 1) {
        if offered("texture_detail", next) {
            out.retain(|p| p.key != "texture_detail");
            out.push(Pick {
                key: "texture_detail".to_owned(),
                value: next.to_owned(),
                why: if collapse {
                    "texCollapse"
                } else {
                    "measuredVram"
                },
            });
        }
        return;
    }
    let mode_now = now("upscaler_mode");
    if let Some(next) = lighter_mode(&mode_now).filter(|next| offered("upscaler_mode", next)) {
        out.retain(|p| p.key != "upscaler_mode");
        out.push(Pick {
            key: "upscaler_mode".to_owned(),
            value: next.to_owned(),
            why: "measuredVram",
        });
    }
}

pub(crate) fn lighter_mode(now: &str) -> Option<&'static str> {
    match now {
        "native" | "ultra quality" => Some("quality"),
        "quality" => Some("balanced"),
        "balanced" => Some("performance"),
        _ => None,
    }
}

fn rtx_generation(gpu: &str) -> Option<u32> {
    let lower = gpu.to_ascii_lowercase();
    let at = lower.find("rtx")?;
    let rest = lower[at + 3..].trim_start();
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.len() >= 4 {
        return digits[..2].parse().ok();
    }
    if lower.contains("blackwell") {
        return Some(50);
    }
    Some(if lower.contains("ada") { 40 } else { 30 })
}

pub(crate) const CARD_FULL_BUSY: f64 = 85.0;

pub(crate) fn card_full(m: Option<&Measured>) -> bool {
    m.and_then(|m| m.busy).is_some_and(|b| b >= CARD_FULL_BUSY)
}

pub(crate) fn series_s_measured(f: &Facts, m: Option<&Measured>) -> Option<bool> {
    series_s(f).map(|s| s || card_full(m))
}

pub(crate) fn console_why_measured(f: &Facts, m: Option<&Measured>) -> Option<&'static str> {
    let why = console_why(f)?;
    Some(if why == "seriesX" && card_full(m) {
        "seriesSBusy"
    } else {
        why
    })
}

fn pixels(value: &str) -> u64 {
    value
        .split_once('x')
        .and_then(|(w, h)| Some(w.trim().parse::<u64>().ok()? * h.trim().parse::<u64>().ok()?))
        .unwrap_or(1920 * 1080)
}

pub(crate) fn hold_load(out: &mut Vec<Pick>, now: &dyn Fn(&str) -> String) {
    let mode_now = now("upscaler_mode");
    let mode_now = if MODES.contains(&mode_now.as_str()) {
        mode_scale(&mode_now)
    } else {
        mode_scale("quality")
    };
    let pixels_now = pixels(&now("resolution"));
    out.retain(|p| match p.key.as_str() {
        "resolution" => pixels(&p.value) <= pixels_now,
        "upscaler_mode" => mode_scale(&p.value) <= mode_now,
        _ => true,
    });
}

pub(crate) fn series_s(f: &Facts) -> Option<bool> {
    tier(f.vram_gb).map(|t| radeon(f) || t <= Tier::Gb12)
}

pub(crate) fn console_why(f: &Facts) -> Option<&'static str> {
    let series_s = series_s(f)?;
    Some(if radeon(f) {
        "seriesSRadeon"
    } else if series_s {
        "seriesS"
    } else {
        "seriesX"
    })
}

const NIGHT_GAMMA: &str = "30";

fn dark_nights(now: &dyn Fn(&str) -> String) -> bool {
    let gamma = now("gamma");
    gamma.eq_ignore_ascii_case(crate::larp_settings::DEFAULT)
        || gamma.trim().parse::<f64>().is_ok_and(|g| g < 30.0)
}

pub(crate) fn picks(f: &Facts, defs: &[Def], now: &dyn Fn(&str) -> String) -> Vec<Pick> {
    let mut out: Vec<Pick> = Vec::new();
    let mut want = |key: &str, value: &str, why: &'static str| {
        let Some(def) = defs.iter().find(|d| d.key == key && !d.launch_only) else {
            return false;
        };
        let offered =
            value == crate::larp_settings::DEFAULT || def.choices.iter().any(|c| c == value);
        if !offered || out.iter().any(|p| p.key == key) {
            return false;
        }
        out.push(Pick {
            key: key.to_owned(),
            value: value.to_owned(),
            why,
        });
        true
    };
    let is = |key: &str, value: &str| now(key).eq_ignore_ascii_case(value);
    let unset = |key: &str| is(key, crate::larp_settings::DEFAULT) || is(key, "off");
    let night = dark_nights(now);
    let family = family(f);
    let Some(tier) = tier(f.vram_gb) else {
        if night {
            want("gamma", NIGHT_GAMMA, "gammaNight");
        }
        return out;
    };
    if matches!(family, Family::Rtx(_)) && !is("upscaler", "dlss") {
        want("upscaler", "dlss", "rtx");
    } else if unset("upscaler") {
        match family {
            Family::Rtx(_) => {}
            Family::ArcB => {
                if !want("upscaler", "xess", "arc") {
                    want("upscaler", "fsr", "fsrAny");
                }
            }
            _ => {
                want("upscaler", "fsr", "fsrAny");
            }
        }
    }
    match tier {
        Tier::Gb8 => {
            want("upscaler_mode", "balanced", "modeBalanced");
        }
        Tier::Gb12 | Tier::Gb16 => {
            want("upscaler_mode", "quality", "modeQuality");
        }
        _ if is("upscaler_mode", "ultra performance") => {
            want("upscaler_mode", "performance", "noUltraPerf");
        }
        _ => {}
    }
    match tier {
        Tier::Small | Tier::Gb6 => {
            want("texture_detail", "2 levels down", "tex2");
        }
        Tier::Gb8 => {
            want("texture_detail", "1 level down", "tex1");
        }
        _ => {}
    }
    let wide = f.display.is_some_and(|(w, h)| h >= 1440 && w * 9 == h * 16);
    if tier <= Tier::Gb8 {
        if is("resolution", "3840x2160") {
            want("resolution", "1920x1080", "res1080");
        }
    } else if let Some(why) = res1440(f, tier).filter(|_| wide) {
        want("resolution", "2560x1440", why);
    }
    let own_frame_generation = matches!(family, Family::Rtx(g) if g >= 40);
    let unlocked = matches!(family, Family::Rtx(_)) && generation_most(f) >= 2;
    if tier >= Tier::Gb12 && is("frame_generation", crate::larp_settings::DEFAULT) {
        if own_frame_generation {
            want("frame_generation", "2x", "fg2x");
        } else if unlocked {
            want("frame_generation", "2x", "fgUnlocker");
        }
    }
    if is("ssro_sample_count", "1") {
        want("ssro_sample_count", crate::larp_settings::DEFAULT, "ssro");
    }
    if f.threads > 0 && f.threads <= 8 {
        want("crowd_density", "75%", "cpuLight");
        want("traffic_density", "75%", "cpuLight");
        want("draw_scale", "80%", "cpuLight");
    }
    if night {
        want("gamma", NIGHT_GAMMA, "gammaNight");
    }
    out
}

pub(crate) const TOP_VRAM_GB: f64 = 19.0;

pub(crate) fn beauty(
    f: &Facts,
    defs: &[Def],
    hdr: Option<bool>,
    now: &dyn Fn(&str) -> String,
) -> Vec<Pick> {
    let mut out: Vec<Pick> = Vec::new();
    let mut want = |key: &str, value: &str, why: &'static str| {
        let Some(def) = defs.iter().find(|d| d.key == key && !d.launch_only) else {
            return false;
        };
        let offered =
            value == crate::larp_settings::DEFAULT || def.choices.iter().any(|c| c == value);
        if !offered || out.iter().any(|p| p.key == key) {
            return false;
        }
        out.push(Pick {
            key: key.to_owned(),
            value: value.to_owned(),
            why,
        });
        true
    };
    let is = |key: &str, value: &str| now(key).eq_ignore_ascii_case(value);
    let unset = |key: &str| is(key, crate::larp_settings::DEFAULT) || is(key, "off");
    let night = dark_nights(now);
    let family = family(f);
    let Some(tier) = tier(f.vram_gb) else {
        if night {
            want("gamma", NIGHT_GAMMA, "gammaNight");
        }
        return out;
    };
    let top = f.vram_gb >= TOP_VRAM_GB;
    let mut upscaler = now("upscaler");
    if matches!(family, Family::Rtx(_)) && !is("upscaler", "dlss") {
        if want("upscaler", "dlss", "rtx") {
            upscaler = "dlss".to_owned();
        }
    } else if unset("upscaler") {
        match family {
            Family::Rtx(_) => {}
            Family::ArcB if want("upscaler", "xess", "arc") => upscaler = "xess".to_owned(),
            _ => {
                if want("upscaler", "fsr", "fsrAny") {
                    upscaler = "fsr".to_owned();
                }
            }
        }
    }
    let sixteen_nine = |(w, h): (u32, u32)| w * 9 == h * 16;
    let mut output = now("resolution").to_ascii_lowercase();
    let nvidia = f.vendor == Some(Vendor::Nvidia);
    let wanted = match (f.display, res1440(f, tier)) {
        (Some((3840, 2160)), _) if tier == Tier::Gb16 && nvidia => Some(("3840x2160", "res4k")),
        (Some(screen), Some(why)) if screen.1 >= 1440 && sixteen_nine(screen) => {
            Some(("2560x1440", why))
        }
        _ if tier <= Tier::Gb8 && is("resolution", "3840x2160") => Some(("1920x1080", "res1080")),
        _ => None,
    };
    if let Some((value, why)) = wanted {
        if want("resolution", value, why) {
            output = value.to_owned();
        }
    }
    let four_k = output == "3840x2160";
    let mode = match tier {
        Tier::Gb8 => Some(("balanced", "modeBalanced")),
        Tier::Gb12 => Some(("quality", "modeQuality")),
        Tier::Gb16 if radeon(f) => Some(("quality", "modeRadeon")),
        Tier::Gb16 if four_k && top => Some(("ultra quality", "modeUltraQuality")),
        Tier::Gb16 if four_k => Some(("quality", "mode4k")),
        Tier::Gb16 if top => Some(("native", "modeNative")),
        Tier::Gb16 => Some(("ultra quality", "modeUltraQuality")),
        _ if is("upscaler_mode", "ultra performance") => Some(("performance", "noUltraPerf")),
        _ => None,
    };
    let picture = output_size(&output).or(f.display);
    let mode = mode.map(|(value, why)| match picture {
        Some(size) if !inside_safe_size(size, value) => MODES
            .iter()
            .skip_while(|m| **m != value)
            .find(|m| inside_safe_size(size, m))
            .map_or((value, why), |m| (*m, "modeCap")),
        _ => (value, why),
    });
    let mut native = is("upscaler_mode", "native");
    if let Some((value, why)) = mode {
        if want("upscaler_mode", value, why) || is("upscaler_mode", value) {
            native = value == "native";
        }
    }
    match tier {
        Tier::Small | Tier::Gb6 => {
            want("texture_detail", "2 levels down", "tex2");
        }
        Tier::Gb8 => {
            want("texture_detail", "1 level down", "tex1");
        }
        _ if !is("texture_detail", "full")
            && !is("texture_detail", crate::larp_settings::DEFAULT) =>
        {
            want("texture_detail", "full", "texFull");
        }
        _ => {}
    }
    let scaled = !upscaler.eq_ignore_ascii_case("off")
        && !upscaler.eq_ignore_ascii_case(crate::larp_settings::DEFAULT);
    if scaled && unset("upscaler_sharpening") {
        want(
            "upscaler_sharpening",
            if native { "0.2" } else { "0.3" },
            "sharpen",
        );
    }
    let own_frame_generation = matches!(family, Family::Rtx(g) if g >= 40);
    let unlocked = matches!(family, Family::Rtx(_)) && generation_most(f) >= 2;
    if tier >= Tier::Gb12 && is("frame_generation", crate::larp_settings::DEFAULT) {
        if own_frame_generation {
            want("frame_generation", "2x", "fg2x");
        } else if unlocked {
            want("frame_generation", "2x", "fgUnlocker");
        }
    }
    match hdr {
        Some(true) if !is("hdr", "on") => {
            want("hdr", "on", "hdr");
        }
        Some(false) if is("hdr", "on") => {
            want("hdr", "off", "hdrOff");
        }
        _ => {}
    }
    if is("ssro_sample_count", "1") {
        want("ssro_sample_count", crate::larp_settings::DEFAULT, "ssro");
    }
    if f.threads > 0 && f.threads <= 8 {
        want("crowd_density", "75%", "cpuLight");
        want("traffic_density", "75%", "cpuLight");
        want("draw_scale", "80%", "cpuLight");
    }
    if night {
        want("gamma", NIGHT_GAMMA, "gammaNight");
    }
    out
}

pub(crate) const MODES: &[&str] = &[
    "native",
    "ultra quality",
    "quality",
    "balanced",
    "performance",
];

pub(crate) fn mode_scale(mode: &str) -> f64 {
    match mode {
        "native" => 1.0,
        "ultra quality" => 1.0 / 1.3,
        "quality" => 1.0 / 1.5,
        "balanced" => 1.0 / 1.7,
        "performance" => 0.5,
        _ => 1.0 / 3.0,
    }
}

fn inside_safe_size((w, h): (u32, u32), mode: &str) -> bool {
    let scale = mode_scale(mode);
    f64::from(w) * scale <= 2560.5 && f64::from(h) * scale <= 1440.5
}

pub(crate) fn output_size(value: &str) -> Option<(u32, u32)> {
    let value = value.trim().to_ascii_lowercase();
    if let Some((w, h)) = value.split_once('x') {
        return Some((w.trim().parse().ok()?, h.trim().parse().ok()?));
    }
    match value.as_str() {
        "720p" => Some((1280, 720)),
        "1080p" => Some((1920, 1080)),
        "1440p" => Some((2560, 1440)),
        "2160p" | "4k" => Some((3840, 2160)),
        _ => None,
    }
}

pub(crate) fn look_hint(
    hdr: Option<bool>,
    picks: &[Pick],
    now: &dyn Fn(&str) -> String,
) -> Option<&'static str> {
    if hdr == Some(true) {
        return None;
    }
    let after = |key: &str| {
        picks
            .iter()
            .find(|p| p.key == key)
            .map(|p| p.value.clone())
            .unwrap_or_else(|| now(key))
            .to_ascii_lowercase()
    };
    let small = after("resolution")
        .split('x')
        .nth(1)
        .and_then(|h| h.parse::<u32>().ok())
        .is_some_and(|h| h <= 1080);
    let soft = matches!(
        after("upscaler_mode").as_str(),
        "balanced" | "performance" | "ultra performance"
    );
    Some(if small || soft { "sharp" } else { "vivid" })
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Fit {
    pub id: &'static str,
    pub fit: &'static str,
    pub why: &'static str,
}

pub(crate) fn fits(f: &Facts, hdr: Option<bool>) -> Vec<Fit> {
    let roomy = tier(f.vram_gb).map(|t| t >= Tier::Gb12);
    let reshade = if hdr == Some(true) {
        ("good", "reshadeHdr")
    } else {
        ("best", "reshadeLight")
    };
    let mfg = match (family(f), roomy) {
        (Family::Rtx(_), Some(false)) => ("heavy", "mfg8gb"),
        (Family::Rtx(g), _) if g < 40 => ("best", "mfgOld"),
        (Family::Rtx(_), _) => ("good", "mfgMore"),
        _ => ("no", "mfgRtx"),
    };
    let screen = match hdr {
        Some(true) => ("best", "hdrOn"),
        Some(false) => ("no", "hdrOff"),
        None => ("good", "hdrUnknown"),
    };
    [
        ("reshade", reshade),
        ("mfgUnlocker", mfg),
        ("hdrLarp", screen),
    ]
    .into_iter()
    .map(|(id, (fit, why))| Fit { id, fit, why })
    .collect()
}

pub(crate) fn int8_frame_generation(switches: &str, kit: bool) -> bool {
    let on = |name: &str| {
        switches
            .lines()
            .filter_map(|line| line.split_once('='))
            .rev()
            .find(|(key, _)| key.trim() == name)
            .is_some_and(|(_, value)| {
                !matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "" | "0" | "false" | "off" | "no"
                )
            })
    };
    kit && on("LARP_DLSS_INT8") && on("LARP_DLSS_INT8_FG")
}

pub(crate) fn dlss_failed(log: &[String]) -> bool {
    log.iter().any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.contains("dlss error 6") || lower.contains("no supported gpu found")
    })
}

pub(crate) fn blackwell(gpu: &str) -> bool {
    let name = gpu.to_ascii_lowercase();
    name.contains("blackwell")
        || name.match_indices("rtx 50").any(|(at, found)| {
            let rest = &name.as_bytes()[at + found.len()..];
            rest.len() >= 2
                && rest[0].is_ascii_digit()
                && rest[1].is_ascii_digit()
                && rest.get(2).is_none_or(|b| !b.is_ascii_digit())
        })
}

pub(crate) fn shows_driver_bug(log: &str) -> bool {
    let log = log.to_ascii_lowercase();
    log.contains("ptxas fatal")
        || log.contains("llvm error: out of memory")
        || log
            .lines()
            .any(|line| line.contains("0x8007000e") && line.contains("pipeline"))
}

pub(crate) fn dlss_guard(f: &Facts, now: &dyn Fn(&str) -> String, failed: bool) -> Vec<Pick> {
    let is = |key: &str, value: &str| now(key).eq_ignore_ascii_case(value);
    let name = f.gpu.to_ascii_uppercase();
    let cannot = match f.vendor {
        Some(Vendor::Nvidia) => name.contains("GTX") || name.contains("MX"),
        Some(_) => true,
        None => false,
    };
    let frame_generation = match family(f) {
        Family::Rtx(g) => g >= 40 || f.mfg_unlocker || f.int8_frame_generation,
        _ => false,
    };
    let mut out = Vec::new();
    if cannot && is("upscaler", "dlss") {
        out.push(Pick {
            key: "upscaler".into(),
            value: "fsr".into(),
            why: "noDlss",
        });
    }
    if (failed || (f.vendor.is_some() && !frame_generation)) && is("frame_generator", "dlss") {
        out.push(Pick {
            key: "frame_generator".into(),
            value: "fsr".into(),
            why: "noDlss",
        });
    }
    out
}

pub(crate) fn changes(picks: &[Pick], now: &dyn Fn(&str) -> String) -> Vec<(Pick, String)> {
    picks
        .iter()
        .filter_map(|p| {
            let from = now(&p.key);
            (!from.eq_ignore_ascii_case(&p.value)).then(|| (p.clone(), from))
        })
        .collect()
}

pub(crate) fn backup_path(settings: &Path) -> PathBuf {
    settings.with_file_name("settings.before-dvr.ini")
}

fn no_file_path(settings: &Path) -> PathBuf {
    settings.with_file_name("settings.before-dvr.none")
}

fn record_backup_path(settings: &Path) -> PathBuf {
    settings.with_file_name("dvr-auto.before-dvr.json")
}

pub(crate) fn has_backup(settings: &Path) -> bool {
    backup_path(settings).is_file() || no_file_path(settings).is_file()
}

pub(crate) fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let part = path.with_extension("dvr-part");
    std::fs::write(&part, text)?;
    std::fs::rename(&part, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&part);
    })
}

fn remove_if_there(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

pub(crate) fn keep_backup(settings: &Path, text: Option<&str>) -> std::io::Result<()> {
    if has_backup(settings) {
        return Ok(());
    }
    match std::fs::read_to_string(record_path(settings)) {
        Ok(record) => write_atomic(&record_backup_path(settings), &record)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    match text {
        Some(text) => write_atomic(&backup_path(settings), text),
        None => write_atomic(&no_file_path(settings), ""),
    }
}

pub(crate) fn restore_backup(settings: &Path) -> std::io::Result<bool> {
    let none = no_file_path(settings);
    let backup = backup_path(settings);
    if none.is_file() {
        remove_if_there(settings)?;
        std::fs::remove_file(&none)?;
    } else {
        let text = match std::fs::read_to_string(&backup) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        };
        crate::larp_settings::write(settings, &text)?;
        std::fs::remove_file(&backup)?;
    }
    let saved = record_backup_path(settings);
    match std::fs::read_to_string(&saved) {
        Ok(record) => {
            write_atomic(&record_path(settings), &record)?;
            std::fs::remove_file(&saved)?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            remove_if_there(&record_path(settings))?
        }
        Err(error) => return Err(error),
    }
    Ok(true)
}

#[derive(Clone, Debug)]
pub(crate) struct Guard {
    pub facts: Facts,
    pub defs: Vec<Def>,
    pub path: PathBuf,
}

pub(crate) fn guard_dlss(guard: &Guard, failed: bool) -> std::io::Result<Option<String>> {
    let text = match std::fs::read_to_string(&guard.path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let now = |key: &str| crate::larp_settings::current(&text, key);
    let picks = dlss_guard(&guard.facts, &now, failed);
    if picks.is_empty() {
        return Ok(None);
    }
    let mut record = read_record(&guard.path);
    let (changed, done) = apply_all(&text, &picks, &mut record, &guard.defs);
    if done.is_empty() {
        return Ok(None);
    }
    keep_backup(&guard.path, Some(&text))?;
    crate::larp_settings::write(&guard.path, &changed)?;
    write_record(&guard.path, &record)?;
    Ok(Some(guard_note(&guard.facts, &done, failed)))
}

fn guard_note(f: &Facts, done: &[Pick], failed: bool) -> String {
    let keys: Vec<&str> = done.iter().map(|p| p.key.as_str()).collect();
    if failed {
        "DLSS frame generation failed on this PC in the last session (error 6: no card it supports was found), so frame generation now uses FSR. DLSS upscaling stays on.".to_owned()
    } else if matches!(family(f), Family::Rtx(_)) {
        format!(
            "This graphics card ({}) runs DLSS upscaling but not DLSS frame generation, so frame generation now uses FSR.",
            f.gpu
        )
    } else {
        format!(
            "This graphics card ({}) cannot run DLSS, so {} now use FSR.",
            f.gpu,
            keys.join(" and ")
        )
    }
}

fn collapse_picks(
    f: &Facts,
    defs: &[Def],
    m: &Measured,
    mine: &BTreeSet<String>,
    now: &dyn Fn(&str) -> String,
) -> Vec<(Pick, String)> {
    changes(&tuned(f, defs, Some(m), now), now)
        .into_iter()
        .filter(|(pick, _)| {
            matches!(pick.why, "fgCollapse" | "texCollapse" | "measuredVram")
                && !mine.contains(&pick.key)
        })
        .collect()
}

pub(crate) fn wants_a_step(m: &Measured) -> bool {
    let stuttered = m.low.is_some_and(|low| low < m.fps * STUTTERS);
    !m.stepped && (m.collapsed.is_some() || (stuttered && m.vram.is_some_and(|v| v >= MEMORY_FULL)))
}

pub(crate) fn note_players_changes(guard: &Guard, before: &str) -> Vec<String> {
    let Ok(after) = std::fs::read_to_string(&guard.path) else {
        return Vec::new();
    };
    let mut said = Vec::new();
    for def in guard.defs.iter().filter(|d| !d.launch_only) {
        let was = crate::larp_settings::current(before, &def.key);
        let is = crate::larp_settings::current(&after, &def.key);
        if !was.eq_ignore_ascii_case(&is) {
            mark_mine(&guard.path, &def.key);
            said.push(format!("{} {was} -> {is}", def.key));
        }
    }
    said
}

pub(crate) fn guard_collapse(guard: &Guard, m: &Measured) -> std::io::Result<Option<String>> {
    if !wants_a_step(m) {
        return Ok(None);
    }
    let text = match std::fs::read_to_string(&guard.path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let now = |key: &str| crate::larp_settings::current(&text, key);
    let mut record = read_record(&guard.path);
    let lower = collapse_picks(&guard.facts, &guard.defs, m, &record.mine, &now);
    let picks: Vec<Pick> = lower.iter().map(|(pick, _)| pick.clone()).collect();
    let (changed, done) = apply_all(&text, &picks, &mut record, &guard.defs);
    if done.is_empty() {
        return Ok(None);
    }
    keep_backup(&guard.path, Some(&text))?;
    crate::larp_settings::write(&guard.path, &changed)?;
    write_record(&guard.path, &record)?;
    let said: Vec<String> = lower
        .iter()
        .filter(|(pick, _)| done.iter().any(|d| d.key == pick.key))
        .map(|(pick, from)| format!("{} {from} -> {}", pick.key, pick.value))
        .collect();
    let why = m.collapsed.map_or_else(
        || {
            format!(
                "The card's memory reached {:.0}% in the last session",
                m.vram.unwrap_or_default() * 100.0
            )
        },
        |minute| {
            format!("The frame rate collapsed at minute {minute:.0} of a recent session when the card's memory filled")
        },
    );
    Ok(Some(format!(
        "{why}, so DVR lowered the game's settings for this start: {}. Choose the best settings for me has Undo to put them back.",
        said.join(", ")
    )))
}

pub(crate) fn lowers_after_collapse(guard: &Guard) -> bool {
    let Ok(text) = std::fs::read_to_string(&guard.path) else {
        return false;
    };
    let now = |key: &str| crate::larp_settings::current(&text, key);
    let fell = Measured {
        collapsed: Some(1.0),
        ..Measured::default()
    };
    let mine = read_record(&guard.path).mine;
    !collapse_picks(&guard.facts, &guard.defs, &fell, &mine, &now).is_empty()
}

pub(crate) fn apply_all(
    text: &str,
    picks: &[Pick],
    record: &mut Record,
    defs: &[Def],
) -> (String, Vec<Pick>) {
    let mut text = text.to_owned();
    let mut done = Vec::new();
    for pick in picks {
        if let Ok(changed) = crate::larp_settings::change_from(&text, &pick.key, &pick.value, defs)
        {
            text = changed;
            record.set.insert(pick.key.clone(), pick.value.clone());
            record.mine.remove(&pick.key);
            done.push(pick.clone());
        }
    }
    (text, done)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Advice {
    pub key: &'static str,
    pub value: Option<String>,
}

pub(crate) fn larpcity_version(build_txt: &str) -> Option<(u32, u32, u32)> {
    let first = build_txt.lines().next()?;
    if !first.contains("LarpCity") {
        return None;
    }
    let at = first.find(" v")? + 2;
    let mut parts = first[at..]
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .next()?
        .split('.')
        .map(|n| n.parse::<u32>().ok());
    Some((
        parts.next()??,
        parts.next()??,
        parts.next().flatten().unwrap_or(0),
    ))
}

pub(crate) fn advice(
    f: &Facts,
    larpcity: Option<(u32, u32, u32)>,
    measured: Option<&Measured>,
    now: &dyn Fn(&str) -> String,
) -> Vec<Advice> {
    let mut out = Vec::new();
    let mut say = |key: &'static str, value: Option<String>| out.push(Advice { key, value });
    let tier = tier(f.vram_gb);
    if let Some(minute) = measured.and_then(|m| m.collapsed) {
        say("collapse", Some(format!("{minute:.0}")));
    }
    let small = tier.is_some_and(|t| t <= Tier::Gb8);
    if larpcity.is_some_and(|v| v < (1, 3, 1)) && small {
        say("update", Some("v1.3.1".to_owned()));
    } else if f.collapse_fix == Some(false) && small {
        say("updateFix", None);
    }
    if let Some((major, minor)) = f
        .nvidia_driver
        .filter(|v| (616..621).contains(&v.0))
        .filter(|_| blackwell(&f.gpu) && f.driver_bug_seen)
    {
        say("driver", Some(format!("{major}.{minor:02}")));
    }
    let output = now("resolution");
    let wide_output = output
        .split_once('x')
        .and_then(|(w, h)| w.parse::<u32>().ok().zip(h.parse::<u32>().ok()))
        .is_some_and(|(_, h)| (1440..2160).contains(&h));
    if wide_output && tier.is_some_and(|t| t <= Tier::Gb8) {
        say("res8gb", None);
    }
    let dlss = f.hags_on != Some(false);
    let free = measured.is_none_or(|m| room(f, m) == Some(Room::Free));
    let unlocks = Facts {
        mfg_unlocker: true,
        ..f.clone()
    };
    match family(f) {
        Family::Rtx(g) if g < 40 && !f.mfg_unlocker => {
            if dlss && free && tier.is_some_and(|t| t >= Tier::Gb12) {
                say("unlockFg", None);
            } else {
                say("noFg", None);
            }
        }
        Family::Rtx(g)
            if g < 50
                && !f.mfg_unlocker
                && dlss
                && measured
                    .and_then(|m| fitting(&unlocks, m))
                    .is_some_and(|times| times >= 3) =>
        {
            say("unlockMfg", None);
        }
        _ => {}
    }
    if measured.is_none() && generation_most(f) >= 3 {
        say("mfgMeasure", None);
    }
    let generating = now("frame_generation");
    if radeon(f)
        && !(generating.is_empty()
            || generating.eq_ignore_ascii_case("off")
            || generating.eq_ignore_ascii_case(crate::larp_settings::DEFAULT))
    {
        say("radeonFg", None);
    }
    if f.ram_gb > 0.0 && f.ram_gb <= 16.5 {
        say("ram16", None);
    }
    if f.threads > 0 && f.threads <= 8 {
        say("cpu8", None);
    }
    say("firstBuild", None);
    out
}

pub(crate) fn record_path(settings: &Path) -> PathBuf {
    settings.with_file_name(RECORD)
}

pub(crate) fn read_record(settings: &Path) -> Record {
    std::fs::read_to_string(record_path(settings))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub(crate) fn write_record(settings: &Path, record: &Record) -> std::io::Result<()> {
    let text = serde_json::to_string_pretty(record).map_err(std::io::Error::other)?;
    write_atomic(&record_path(settings), &text)
}

pub(crate) fn mark_mine(settings: &Path, key: &str) {
    let mut record = read_record(settings);
    if record.mine.insert(key.to_owned()) {
        let _ = write_record(settings, &record);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def(key: &str, choices: &[&str]) -> Def {
        Def {
            key: key.into(),
            untested: false,
            label: String::new(),
            about: String::new(),
            choices: choices.iter().map(|c| (*c).to_string()).collect(),
            env: None,
            launch_only: false,
        }
    }

    #[test]
    fn a_card_that_was_full_last_session_keeps_series_s_and_gets_no_heavier_picture() {
        let f = Facts {
            vendor: Some(crate::system::Vendor::Nvidia),
            gpu: "NVIDIA GeForce RTX 5070 Ti".into(),
            vram_gb: 16.0,
            threads: 16,
            hags_on: Some(true),
            ..Default::default()
        };
        let full = Measured {
            fps: 34.0,
            low: Some(26.0),
            vram: Some(0.45),
            busy: Some(89.0),
            minutes: 8.0,
            collapsed: None,
            stepped: false,
        };
        let room = Measured {
            busy: Some(60.0),
            ..full
        };
        assert_eq!(series_s(&f), Some(false));
        assert_eq!(series_s_measured(&f, Some(&full)), Some(true));
        assert_eq!(console_why_measured(&f, Some(&full)), Some("seriesSBusy"));
        assert_eq!(series_s_measured(&f, Some(&room)), Some(false));
        assert_eq!(console_why_measured(&f, None), Some("seriesX"));
        let mut out = vec![
            Pick {
                key: "resolution".into(),
                value: "2560x1440".into(),
                why: "res1440",
            },
            Pick {
                key: "upscaler_mode".into(),
                value: "ultra quality".into(),
                why: "modeQuality",
            },
            Pick {
                key: "upscaler_mode".into(),
                value: "balanced".into(),
                why: "modeBalanced",
            },
        ];
        let now = |key: &str| match key {
            "resolution" => "1920x1080".to_owned(),
            "upscaler_mode" => "quality".to_owned(),
            _ => crate::larp_settings::DEFAULT.to_owned(),
        };
        hold_load(&mut out, &now);
        assert_eq!(
            out.iter().map(|p| p.value.as_str()).collect::<Vec<_>>(),
            ["balanced"]
        );
    }

    fn larp() -> Vec<Def> {
        vec![
            def("upscaler", &["off", "dlss", "fsr", "dittosr"]),
            def(
                "upscaler_mode",
                &[
                    "native",
                    "ultra quality",
                    "quality",
                    "balanced",
                    "performance",
                    "ultra performance",
                ],
            ),
            def("frame_generation", &["off", "2x", "3x", "4x"]),
            def("frame_generator", &["dlss", "fsr", "mvfg"]),
            def("texture_detail", &["full", "1 level down", "2 levels down"]),
            def("resolution", &["3840x2160", "2560x1440", "1920x1080"]),
            def("ssro_sample_count", &["1", "2", "4", "8"]),
        ]
    }

    fn vodka() -> Vec<Def> {
        let mut defs = larp();
        defs.push(def("crowd_density", &["75%", "85%", "100%"]));
        defs.push(def("traffic_density", &["75%", "85%", "100%"]));
        defs.push(def("draw_scale", &["80%", "90%", "100%"]));
        defs
    }

    fn get<'a>(p: &'a [Pick], key: &str) -> Option<&'a str> {
        p.iter().find(|p| p.key == key).map(|p| p.value.as_str())
    }

    fn fresh(_: &str) -> String {
        "default".to_owned()
    }

    fn card(gpu: &str, vendor: Vendor, vram_gb: f64) -> Facts {
        Facts {
            vendor: Some(vendor),
            gpu: gpu.into(),
            vram_gb,
            threads: 20,
            ram_gb: 32.0,
            hags_on: Some(true),
            display: Some((2560, 1440)),
            ..Facts::default()
        }
    }

    fn beautiful() -> Vec<Def> {
        let mut defs = vodka();
        defs.push(def(
            "upscaler_sharpening",
            &["off", "0.1", "0.2", "0.3", "0.4"],
        ));
        defs.push(def("hdr", &["off", "on"]));
        defs
    }

    fn only(key: &'static str, value: &'static str) -> impl Fn(&str) -> String {
        move |k: &str| {
            if k == key {
                value.to_owned()
            } else {
                "default".to_owned()
            }
        }
    }

    #[test]
    fn the_most_beautiful_picture_stays_inside_the_safe_table() {
        let defs = beautiful();
        let small = card("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 8.0);
        let p = beauty(&small, &defs, None, &fresh);
        assert_eq!(get(&p, "upscaler"), Some("dlss"));
        assert_eq!(get(&p, "upscaler_mode"), Some("balanced"));
        assert_eq!(get(&p, "texture_detail"), Some("1 level down"));
        assert_eq!(get(&p, "frame_generation"), None);
        assert_eq!(get(&p, "resolution"), None);
        assert_eq!(get(&p, "upscaler_sharpening"), Some("0.3"));
        assert_eq!(get(&p, "hdr"), None);
        let mid = card("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0);
        let p = beauty(&mid, &defs, Some(true), &fresh);
        assert_eq!(get(&p, "upscaler_mode"), Some("quality"));
        assert_eq!(get(&p, "resolution"), Some("2560x1440"));
        assert_eq!(get(&p, "frame_generation"), Some("2x"));
        assert_eq!(get(&p, "hdr"), Some("on"));
        assert_eq!(get(&p, "texture_detail"), None);
        let mut big = card("NVIDIA GeForce RTX 4080", Vendor::Nvidia, 16.0);
        big.display = Some((3840, 2160));
        let p = beauty(&big, &defs, Some(false), &fresh);
        assert_eq!(get(&p, "resolution"), Some("3840x2160"));
        assert_eq!(get(&p, "upscaler_mode"), Some("quality"));
        assert_eq!(get(&p, "hdr"), None);
        let top = card("NVIDIA GeForce RTX 4090", Vendor::Nvidia, 24.0);
        let p = beauty(&top, &defs, None, &fresh);
        assert_eq!(get(&p, "upscaler_mode"), Some("native"));
        assert_eq!(get(&p, "upscaler_sharpening"), Some("0.2"));
        let mut top_4k = top.clone();
        top_4k.display = Some((3840, 2160));
        let p = beauty(&top_4k, &defs, None, &fresh);
        assert_eq!(get(&p, "upscaler_mode"), Some("quality"));
        assert_eq!(
            p.iter().find(|x| x.key == "upscaler_mode").map(|x| x.why),
            Some("modeCap")
        );
        let mut top_wide = top.clone();
        top_wide.display = Some((3440, 1440));
        assert_eq!(
            get(&beauty(&top_wide, &defs, None, &fresh), "upscaler_mode"),
            Some("quality")
        );
        let mut wide = big.clone();
        wide.display = Some((3440, 1440));
        assert_eq!(
            get(&beauty(&wide, &defs, None, &fresh), "upscaler_mode"),
            Some("quality")
        );
        assert_eq!(output_size("1440p"), Some((2560, 1440)));
        assert_eq!(output_size("3440x1440"), Some((3440, 1440)));
        assert_eq!(output_size("default"), None);
        let mut twelve_4k = mid.clone();
        twelve_4k.display = Some((3840, 2160));
        assert_eq!(
            get(&beauty(&twelve_4k, &defs, None, &fresh), "resolution"),
            Some("2560x1440")
        );
        assert_eq!(
            get(&beauty(&mid, &defs, Some(false), &only("hdr", "on")), "hdr"),
            Some("off")
        );
        assert_eq!(
            get(
                &beauty(&mid, &defs, None, &only("upscaler_sharpening", "0.6")),
                "upscaler_sharpening"
            ),
            None
        );
        assert_eq!(
            get(
                &beauty(&mid, &defs, None, &only("texture_detail", "2 levels down")),
                "texture_detail"
            ),
            Some("full")
        );
        let rx = card("AMD Radeon RX 7800 XT", Vendor::Amd, 16.0);
        let p = beauty(&rx, &defs, None, &fresh);
        assert_eq!(get(&p, "upscaler"), Some("fsr"));
        assert_eq!(get(&p, "upscaler_mode"), Some("quality"));
        assert_eq!(get(&p, "frame_generation"), None);
        let six = card("NVIDIA GeForce RTX 2060", Vendor::Nvidia, 6.0);
        assert_eq!(
            get(
                &beauty(
                    &six,
                    &defs,
                    None,
                    &only("upscaler_mode", "ultra performance")
                ),
                "upscaler_mode"
            ),
            Some("performance")
        );
        assert_eq!(
            get(&beauty(&six, &defs, None, &fresh), "texture_detail"),
            Some("2 levels down")
        );
        let mut few = mid.clone();
        few.threads = 8;
        assert_eq!(
            get(&beauty(&few, &defs, None, &fresh), "crowd_density"),
            Some("75%")
        );
        assert!(beauty(&mid, &larp(), Some(true), &fresh)
            .iter()
            .all(|p| p.key != "hdr" && p.key != "upscaler_sharpening"));
    }

    #[test]
    fn graphics_mods_are_rated_for_the_card_and_the_screen() {
        let fit = |f: &Facts, hdr: Option<bool>, id: &str| {
            fits(f, hdr)
                .into_iter()
                .find(|x| x.id == id)
                .map(|x| (x.fit, x.why))
                .unwrap()
        };
        let rtx3080 = card("NVIDIA GeForce RTX 3080", Vendor::Nvidia, 10.0);
        assert_eq!(fit(&rtx3080, None, "mfgUnlocker"), ("best", "mfgOld"));
        let rtx5050 = card("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 8.0);
        assert_eq!(fit(&rtx5050, None, "mfgUnlocker"), ("heavy", "mfg8gb"));
        let rtx4090 = card("NVIDIA GeForce RTX 4090", Vendor::Nvidia, 24.0);
        assert_eq!(fit(&rtx4090, None, "mfgUnlocker"), ("good", "mfgMore"));
        let rx = card("AMD Radeon RX 7800 XT", Vendor::Amd, 16.0);
        assert_eq!(fit(&rx, None, "mfgUnlocker"), ("no", "mfgRtx"));
        assert_eq!(fit(&rx, Some(true), "hdrLarp"), ("best", "hdrOn"));
        assert_eq!(fit(&rx, Some(false), "hdrLarp"), ("no", "hdrOff"));
        assert_eq!(fit(&rx, None, "hdrLarp"), ("good", "hdrUnknown"));
        assert_eq!(fit(&rx, Some(true), "reshade"), ("good", "reshadeHdr"));
        assert_eq!(fit(&rx, Some(false), "reshade"), ("best", "reshadeLight"));
    }

    #[test]
    fn the_reshade_look_follows_the_picture() {
        let p = |pairs: &[(&str, &str)]| {
            pairs
                .iter()
                .map(|(k, v)| Pick {
                    key: (*k).into(),
                    value: (*v).into(),
                    why: "x",
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(look_hint(Some(true), &[], &fresh), None);
        assert_eq!(
            look_hint(None, &p(&[("resolution", "1920x1080")]), &fresh),
            Some("sharp")
        );
        assert_eq!(
            look_hint(
                Some(false),
                &p(&[("resolution", "2560x1440"), ("upscaler_mode", "balanced")]),
                &fresh
            ),
            Some("sharp")
        );
        assert_eq!(
            look_hint(
                None,
                &p(&[("resolution", "2560x1440"), ("upscaler_mode", "quality")]),
                &fresh
            ),
            Some("vivid")
        );
    }

    #[test]
    fn dlss_is_taken_off_cards_that_cannot_run_it_or_after_it_failed() {
        let ini = |up: &'static str, fg: &'static str| {
            move |key: &str| match key {
                "upscaler" => up.to_owned(),
                "frame_generator" => fg.to_owned(),
                _ => String::new(),
            }
        };
        let keys = |picks: Vec<Pick>| {
            picks
                .into_iter()
                .map(|p| (p.key, p.value))
                .collect::<Vec<_>>()
        };
        let gtx = card("NVIDIA GeForce GTX 1660 SUPER", Vendor::Nvidia, 6.0);
        assert_eq!(
            keys(dlss_guard(&gtx, &ini("dlss", "dlss"), false)),
            [
                ("upscaler".to_owned(), "fsr".to_owned()),
                ("frame_generator".to_owned(), "fsr".to_owned())
            ]
        );
        let rtx30 = card("NVIDIA GeForce RTX 3060", Vendor::Nvidia, 12.0);
        assert_eq!(
            keys(dlss_guard(&rtx30, &ini("dlss", "dlss"), false)),
            [("frame_generator".to_owned(), "fsr".to_owned())]
        );
        let mut unlocked = rtx30.clone();
        unlocked.mfg_unlocker = true;
        assert!(dlss_guard(&unlocked, &ini("dlss", "dlss"), false).is_empty());
        let mut int8 = rtx30.clone();
        int8.int8_frame_generation = true;
        assert!(dlss_guard(&int8, &ini("dlss", "dlss"), false).is_empty());
        assert!(int8_frame_generation(
            "LARP_DLSS_INT8=1\nLARP_DLSS_INT8_FG=1",
            true
        ));
        assert!(!int8_frame_generation(
            "LARP_DLSS_INT8=1\nLARP_DLSS_INT8_FG=1",
            false
        ));
        assert!(!int8_frame_generation(
            "LARP_DLSS_INT8=1\nLARP_DLSS_INT8_FG=0",
            true
        ));
        assert!(!int8_frame_generation("LARP_DLSS_INT8_FG=1", true));
        let rtx50 = card("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 8.0);
        assert!(dlss_guard(&rtx50, &ini("dlss", "dlss"), false).is_empty());
        assert_eq!(
            keys(dlss_guard(&rtx50, &ini("dlss", "dlss"), true)),
            [("frame_generator".to_owned(), "fsr".to_owned())],
            "a failed frame generation check leaves DLSS upscaling alone"
        );
        let amd = card("AMD Radeon RX 7800 XT", Vendor::Amd, 16.0);
        assert_eq!(
            keys(dlss_guard(&amd, &ini("dlss", "fsr"), false)),
            [("upscaler".to_owned(), "fsr".to_owned())]
        );
        assert!(dlss_guard(&Facts::default(), &ini("dlss", "dlss"), false).is_empty());
        assert!(dlss_failed(&[
            "DLSS error 6 - No supported GPU found.".to_owned()
        ]));
        assert!(!dlss_failed(&["DLSS ready".to_owned()]));
    }

    #[test]
    fn the_dlss_guard_keeps_a_way_back_and_names_frame_generation_alone() {
        let dir = std::env::temp_dir().join(format!("dvr-dlss-guard-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.ini");
        let ini = "[picture]\r\nupscaler = dlss\r\nframe_generator = dlss\r\n";
        std::fs::write(&path, ini).unwrap();
        let mut facts = card("NVIDIA GeForce RTX 3060", Vendor::Nvidia, 12.0);
        facts.int8_frame_generation = true;
        let guard = Guard {
            facts: facts.clone(),
            defs: larp(),
            path: path.clone(),
        };
        assert_eq!(guard_dlss(&guard, false).unwrap(), None);
        assert!(!has_backup(&path));
        facts.int8_frame_generation = false;
        let guard = Guard { facts, ..guard };
        let note = guard_dlss(&guard, false).unwrap().unwrap();
        assert!(note.contains("not DLSS frame generation"), "{note}");
        let now = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            crate::larp_settings::current(&now, "frame_generator"),
            "fsr"
        );
        assert_eq!(crate::larp_settings::current(&now, "upscaler"), "dlss");
        assert_eq!(std::fs::read_to_string(backup_path(&path)).unwrap(), ini);
        assert!(restore_backup(&path).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), ini);
        assert!(!record_path(&path).exists());
        assert!(!restore_backup(&path).unwrap());

        std::fs::remove_file(&path).unwrap();
        keep_backup(&path, None).unwrap();
        std::fs::write(&path, "[picture]\r\nupscaler = fsr\r\n").unwrap();
        write_record(&path, &Record::default()).unwrap();
        assert!(restore_backup(&path).unwrap());
        assert!(!path.exists());
        assert!(!record_path(&path).exists());

        let mut kept = Record::default();
        kept.mine.insert("upscaler".into());
        write_record(&path, &kept).unwrap();
        keep_backup(&path, Some("[picture]\r\n")).unwrap();
        write_record(&path, &Record::default()).unwrap();
        assert!(restore_backup(&path).unwrap());
        assert_eq!(read_record(&path), kept);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rtx_generations_are_read_from_the_name() {
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 4060"), Some(40));
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 5050"), Some(50));
        assert_eq!(
            rtx_generation("NVIDIA GeForce RTX 3070 Laptop GPU"),
            Some(30)
        );
        assert_eq!(rtx_generation("NVIDIA RTX 4000 Ada Generation"), Some(40));
        assert_eq!(rtx_generation("NVIDIA GeForce GTX 1080"), None);
    }

    #[test]
    fn memory_tiers_follow_the_larpcity_table() {
        assert_eq!(tier(7910.0 / 1024.0), Some(Tier::Gb8));
        assert_eq!(tier(6.0), Some(Tier::Gb6));
        assert_eq!(tier(12.0), Some(Tier::Gb12));
        assert_eq!(tier(16.0), Some(Tier::Gb16));
        assert_eq!(tier(0.0), None);
        let s = |gb| series_s(&card("NVIDIA GeForce RTX 4070", Vendor::Nvidia, gb));
        assert_eq!(s(8.0), Some(true));
        assert_eq!(s(12.0), Some(true));
        assert_eq!(s(16.0), Some(false));
        for gb in [8.0, 12.0, 16.0, 20.0, 24.0] {
            let rx = card("AMD Radeon RX 7900 XTX", Vendor::Amd, gb);
            assert_eq!(series_s(&rx), Some(true), "{gb}");
            assert_eq!(console_why(&rx), Some("seriesSRadeon"));
        }
        assert_eq!(
            series_s(&card("AMD Radeon RX 9070 XT", Vendor::Amd, 0.0)),
            None
        );
    }

    fn ported() -> Vec<Def> {
        let mut defs = beautiful();
        defs.retain(|d| d.key != "upscaler");
        defs.push(def("upscaler", &["off", "dlss", "fsr", "xess"]));
        defs
    }

    fn all(p: &[Pick]) -> Vec<(&str, &str, &str)> {
        let mut out: Vec<(&str, &str, &str)> = p
            .iter()
            .map(|p| (p.key.as_str(), p.value.as_str(), p.why))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn an_nvidia_8_gb_card_gets_exactly_the_8_gb_table() {
        let f = card("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0);
        assert_eq!(
            all(&picks(&f, &ported(), &fresh)),
            [
                ("texture_detail", "1 level down", "tex1"),
                ("upscaler", "dlss", "rtx"),
                ("upscaler_mode", "balanced", "modeBalanced"),
            ]
        );
        assert_eq!(
            all(&beauty(&f, &ported(), None, &fresh)),
            [
                ("texture_detail", "1 level down", "tex1"),
                ("upscaler", "dlss", "rtx"),
                ("upscaler_mode", "balanced", "modeBalanced"),
                ("upscaler_sharpening", "0.3", "sharpen"),
            ]
        );
        assert_eq!(
            (series_s(&f), console_why(&f)),
            (Some(true), Some("seriesS"))
        );
        assert_eq!(generation_most(&f), 2);
    }

    #[test]
    fn a_16_gb_rdna3_radeon_gets_fsr_quality_1440p_series_s_and_no_frame_generation() {
        let mut f = card("AMD Radeon RX 7800 XT", Vendor::Amd, 16.0);
        assert_eq!(family(&f), Family::Radeon(3));
        f.hz = Some(144);
        let want = [
            ("resolution", "2560x1440", "res1440Radeon"),
            ("upscaler", "fsr", "fsrAny"),
            ("upscaler_mode", "quality", "modeQuality"),
        ];
        assert_eq!(all(&picks(&f, &ported(), &fresh)), want);
        let room = Measured {
            fps: 34.0,
            low: Some(27.0),
            vram: Some(0.6),
            busy: Some(60.0),
            minutes: 30.0,
            collapsed: None,
            stepped: false,
        };
        assert_eq!(all(&tuned(&f, &ported(), Some(&room), &fresh)), want);
        f.display = Some((3840, 2160));
        assert_eq!(
            all(&beauty(&f, &ported(), None, &fresh)),
            [
                ("resolution", "2560x1440", "res1440Radeon"),
                ("upscaler", "fsr", "fsrAny"),
                ("upscaler_mode", "quality", "modeRadeon"),
                ("upscaler_sharpening", "0.3", "sharpen"),
            ]
        );
        assert_eq!(
            (series_s(&f), console_why(&f)),
            (Some(true), Some("seriesSRadeon"))
        );
        assert_eq!(generation_most(&f), 0);
        let top = card("AMD Radeon RX 7900 XTX", Vendor::Amd, 24.0);
        assert_eq!(
            get(&beauty(&top, &ported(), None, &fresh), "upscaler_mode"),
            Some("quality"),
            "no native or ultra quality on Radeon"
        );
    }

    #[test]
    fn a_16_gb_rdna4_radeon_keeps_frame_generation_as_the_player_set_it() {
        let f = card("AMD Radeon RX 9070 XT", Vendor::Amd, 16.0);
        assert_eq!(family(&f), Family::Radeon(4));
        assert_eq!(
            all(&picks(&f, &ported(), &fresh)),
            [
                ("resolution", "2560x1440", "res1440Radeon"),
                ("upscaler", "fsr", "fsrAny"),
                ("upscaler_mode", "quality", "modeQuality"),
            ]
        );
        let on = only("frame_generation", "2x");
        for p in [
            picks(&f, &ported(), &on),
            beauty(&f, &ported(), None, &on),
            tuned(&f, &ported(), Some(&collapsed_at(20.0)), &on),
        ] {
            assert!(p.iter().all(|x| x.key != "frame_generation"), "{p:?}");
        }
        let keys = |a: Vec<Advice>| a.into_iter().map(|a| a.key).collect::<Vec<_>>();
        assert!(keys(advice(&f, None, None, &on)).contains(&"radeonFg"));
        assert!(!keys(advice(&f, None, None, &fresh)).contains(&"radeonFg"));
        assert!(
            !keys(advice(&f, None, None, &only("frame_generation", "off"))).contains(&"radeonFg")
        );
        let rtx = card("NVIDIA GeForce RTX 4080", Vendor::Nvidia, 16.0);
        assert!(!keys(advice(&rtx, None, None, &on)).contains(&"radeonFg"));
        let mut small = f.clone();
        small.vram_gb = 12.0;
        assert_eq!(
            get(&picks(&small, &ported(), &fresh), "resolution"),
            None,
            "Whiskey's AMD table keeps 1080p under 15 GB"
        );
        assert_eq!(console_why(&small), Some("seriesSRadeon"));
    }

    #[test]
    fn an_8_gb_rdna2_radeon_gets_the_8_gb_table_with_fsr() {
        let f = card("AMD Radeon RX 6600 XT", Vendor::Amd, 8.0);
        assert_eq!(family(&f), Family::Radeon(2));
        assert_eq!(
            all(&picks(&f, &ported(), &fresh)),
            [
                ("texture_detail", "1 level down", "tex1"),
                ("upscaler", "fsr", "fsrAny"),
                ("upscaler_mode", "balanced", "modeBalanced"),
            ]
        );
        assert_eq!(
            get(
                &picks(&f, &ported(), &only("resolution", "3840x2160")),
                "resolution"
            ),
            Some("1920x1080")
        );
        assert_eq!(
            (series_s(&f), console_why(&f)),
            (Some(true), Some("seriesSRadeon"))
        );
        assert!(dlss_guard(&f, &only("upscaler", "dlss"), false)
            .iter()
            .any(|p| p.key == "upscaler" && p.value == "fsr"));
    }

    #[test]
    fn an_intel_arc_card_gets_xess_and_nothing_without_a_source() {
        let f = card("Intel(R) Arc(TM) B580 Graphics", Vendor::Intel, 12.0);
        assert_eq!(family(&f), Family::ArcB);
        assert_eq!(
            all(&picks(&f, &ported(), &fresh)),
            [
                ("upscaler", "xess", "arc"),
                ("upscaler_mode", "quality", "modeQuality"),
            ]
        );
        assert_eq!(
            all(&beauty(&f, &ported(), None, &fresh)),
            [
                ("upscaler", "xess", "arc"),
                ("upscaler_mode", "quality", "modeQuality"),
                ("upscaler_sharpening", "0.3", "sharpen"),
            ]
        );
        assert_eq!(
            (series_s(&f), console_why(&f)),
            (Some(true), Some("seriesS"))
        );
        assert_eq!(generation_most(&f), 0);
        assert_eq!(
            get(&picks(&f, &larp(), &fresh), "upscaler"),
            Some("fsr"),
            "a build without XeSS gets FSR"
        );
    }

    const SOURCES: &[(&str, &str)] = &[
        (
            "rtx",
            "DLSS on RTX: vodka README, Native DLSS Frame Generation",
        ),
        (
            "arc",
            "XeSS on Arc: vodka settings.rs upscaler choices; larpcity B580 XeSS +15%",
        ),
        (
            "fsrAny",
            "FSR on Radeon: vodka v0.7.0, v0.7.5, v0.7.6 notes, start with FSR",
        ),
        (
            "noDlss",
            "DLSS needs an RTX card: vodka settings.rs frame_generator about",
        ),
        (
            "modeBalanced",
            "8 GB: larpcity table; whiskey app.js 0.58 at 9 GB or less",
        ),
        (
            "modeQuality",
            "10 GB+: larpcity table; whiskey app.js 0.667; vodka Series S Auto is Quality",
        ),
        (
            "modeRadeon",
            "Radeon 16 GB+: whiskey app.js 0.667; vodka#255 FSR Quality; vodka#1509, #2238",
        ),
        (
            "modeUltraQuality",
            "NVIDIA 16 GB+: larpcity safe-size table",
        ),
        ("modeNative", "NVIDIA 20 GB+: vodka README DLAA on Series X"),
        ("mode4k", "4K on 16 GB: larpcity safe-size table"),
        (
            "modeCap",
            "picture over 2560x1440: larpcity safe-size table",
        ),
        (
            "noUltraPerf",
            "ultra performance shoreline artifacts: larpcity reports",
        ),
        ("tex1", "8 GB: larpcity table, 1 level down"),
        ("tex2", "under 8 GB: larpcity table, 2 levels down"),
        ("texFull", "10 GB+: larpcity table, full"),
        ("res1080", "4K on 8 GB: larpcity reports 2 to 12 fps"),
        ("res1440", "NVIDIA 10 GB+: larpcity 7 reports"),
        (
            "res1440Radeon",
            "Radeon 15 GB+: whiskey app.js 2560x1440 at 15 GB",
        ),
        (
            "res4k",
            "NVIDIA 16 GB and a 4K screen: larpcity safe-size table",
        ),
        (
            "fg2x",
            "RTX 40/50 10 GB+: larpcity 6 reports; vodka graphics-presets.ts 2x",
        ),
        (
            "fgUnlocker",
            "MFG Unlocker: vodka graphics-presets.ts useMfgUnlocker with DLSS FG 2x",
        ),
        ("fgMeasured", "measured room: DVR session measurement"),
        (
            "mfg3x",
            "measured room: DVR session measurement, RTX 50 or MFG Unlocker",
        ),
        (
            "mfg4x",
            "measured room: DVR session measurement, RTX 50 or MFG Unlocker",
        ),
        (
            "mfgDlss",
            "3x and 4x: vodka settings.rs frame_generation about",
        ),
        (
            "measuredVram",
            "measured card memory: DVR session measurement",
        ),
        ("texCollapse", "measured collapse: DVR session measurement"),
        (
            "sharpen",
            "0.3: whiskey app.js sharpening; tequila RECOMMENDED_CONFIG 0.2 native",
        ),
        ("hdr", "Windows HDR on: vodka README HDR"),
        ("hdrOff", "Windows HDR off: vodka README HDR"),
        ("ssro", "1 sample blocky sun shadows: larpcity reports"),
        (
            "cpuLight",
            "8 threads or fewer: vodka graphics-presets.ts Performance draw 80%",
        ),
        ("seriesS", "12 GB or less: larpcity table"),
        (
            "seriesX",
            "NVIDIA 16 GB+: larpcity table; tequila RECOMMENDED_CONFIG Series X",
        ),
        (
            "seriesSRadeon",
            "Radeon: vodka config.rs default, diagnose.rs Series S; vodka#2479, #2775, #3494",
        ),
        (
            "seriesSBusy",
            "DVR's own measure of the last session: the card 85% busy or more; a 16 GB RTX 5070 Ti at 85-100% on Series S dropped below the frame-generation floor",
        ),
    ];

    fn settled(
        f: &Facts,
        hdr: Option<bool>,
        m: Option<&Measured>,
        now: &dyn Fn(&str) -> String,
    ) -> Vec<Pick> {
        let mut out = beauty(f, &ported(), hdr, now);
        settle(&mut out, f, m, &ported(), now);
        out
    }

    #[test]
    fn no_pick_is_made_without_a_source() {
        let source = |why: &str| SOURCES.iter().any(|(key, _)| *key == why);
        let cards = [
            ("NVIDIA GeForce GTX 1660 SUPER", Vendor::Nvidia, 6.0),
            ("NVIDIA GeForce RTX 2060", Vendor::Nvidia, 6.0),
            ("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 8.0),
            ("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0),
            ("NVIDIA GeForce RTX 3080", Vendor::Nvidia, 10.0),
            ("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0),
            ("NVIDIA GeForce RTX 5070", Vendor::Nvidia, 12.0),
            ("NVIDIA GeForce RTX 4080", Vendor::Nvidia, 16.0),
            ("NVIDIA GeForce RTX 5090", Vendor::Nvidia, 32.0),
            ("AMD Radeon RX 6600", Vendor::Amd, 8.0),
            ("AMD Radeon RX 6700 XT", Vendor::Amd, 12.0),
            ("AMD Radeon RX 6800 XT", Vendor::Amd, 16.0),
            ("AMD Radeon RX 7600", Vendor::Amd, 8.0),
            ("AMD Radeon RX 7800 XT", Vendor::Amd, 16.0),
            ("AMD Radeon RX 7900 XT", Vendor::Amd, 20.0),
            ("AMD Radeon RX 7900 XTX", Vendor::Amd, 24.0),
            ("AMD Radeon RX 9060 XT", Vendor::Amd, 16.0),
            ("AMD Radeon RX 9070 GRE", Vendor::Amd, 12.0),
            ("AMD Radeon RX 9070 XT", Vendor::Amd, 16.0),
            ("Intel(R) Arc(TM) B570 Graphics", Vendor::Intel, 10.0),
            ("Intel(R) Arc(TM) B580 Graphics", Vendor::Intel, 12.0),
        ];
        let sessions = [
            None,
            Some(Measured {
                fps: 34.0,
                low: Some(27.0),
                vram: Some(0.6),
                busy: Some(60.0),
                minutes: 30.0,
                collapsed: None,
                stepped: false,
            }),
            Some(Measured {
                fps: 20.0,
                low: Some(12.0),
                vram: Some(0.97),
                busy: Some(99.0),
                minutes: 30.0,
                collapsed: None,
                stepped: false,
            }),
            Some(collapsed_at(20.0)),
        ];
        let states: [&dyn Fn(&str) -> String; 4] = [
            &fresh,
            &only("resolution", "3840x2160"),
            &only("upscaler_mode", "ultra performance"),
            &only("ssro_sample_count", "1"),
        ];
        for (gpu, vendor, gb) in cards {
            for display in [(1920, 1080), (2560, 1440), (3440, 1440), (3840, 2160)] {
                for threads in [8, 20] {
                    let mut f = card(gpu, vendor, gb);
                    f.display = Some(display);
                    f.threads = threads;
                    f.hz = Some(144);
                    for m in &sessions {
                        for now in states {
                            for hdr in [None, Some(true), Some(false)] {
                                for p in tuned(&f, &ported(), m.as_ref(), now)
                                    .into_iter()
                                    .chain(settled(&f, hdr, m.as_ref(), now))
                                    .chain(dlss_guard(&f, &only("upscaler", "dlss"), false))
                                {
                                    assert!(source(p.why), "{gpu} {gb}: {p:?}");
                                    if vendor == Vendor::Amd {
                                        assert_ne!(p.key, "frame_generation", "{gpu}: {p:?}");
                                        assert!(
                                            !matches!(
                                                p.value.as_str(),
                                                "native" | "ultra quality" | "3840x2160" | "dlss"
                                            ),
                                            "{gpu}: {p:?}"
                                        );
                                    }
                                }
                            }
                        }
                    }
                    if let Some(why) = console_why(&f) {
                        assert!(source(why), "{gpu}: {why}");
                    }
                }
            }
        }
    }

    #[test]
    fn an_8_gb_card_gets_the_pinned_preset_without_frame_generation() {
        let f = card("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 7910.0 / 1024.0);
        let p = picks(&f, &larp(), &fresh);
        assert_eq!(get(&p, "upscaler"), Some("dlss"));
        assert_eq!(get(&p, "upscaler_mode"), Some("balanced"));
        assert_eq!(get(&p, "texture_detail"), Some("1 level down"));
        assert_eq!(get(&p, "frame_generation"), None);
        assert_eq!(get(&p, "frame_generator"), None);
        assert_eq!(get(&p, "resolution"), None);
        let at_4k = |key: &str| {
            if key == "resolution" {
                "3840x2160".to_owned()
            } else {
                "default".to_owned()
            }
        };
        assert_eq!(
            get(&picks(&f, &larp(), &at_4k), "resolution"),
            Some("1920x1080")
        );
        let on_fsr = |key: &str| {
            if key == "upscaler" {
                "fsr".to_owned()
            } else {
                "default".to_owned()
            }
        };
        let rtx = card(
            "NVIDIA GeForce RTX 4060 Ti",
            Vendor::Nvidia,
            7939.0 / 1024.0,
        );
        assert_eq!(
            get(&picks(&rtx, &larp(), &on_fsr), "upscaler"),
            Some("dlss")
        );
        let radeon = card("AMD Radeon RX 7600", Vendor::Amd, 8.0);
        assert_eq!(get(&picks(&radeon, &larp(), &on_fsr), "upscaler"), None);
    }

    #[test]
    fn bigger_cards_get_quality_1440p_and_their_own_frame_generation() {
        let f = card("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0);
        let p = picks(&f, &larp(), &fresh);
        assert_eq!(get(&p, "upscaler_mode"), Some("quality"));
        assert_eq!(get(&p, "resolution"), Some("2560x1440"));
        assert_eq!(get(&p, "frame_generation"), Some("2x"));
        assert_eq!(get(&p, "texture_detail"), None);
        let rtx30 = card("NVIDIA GeForce RTX 3080 Ti", Vendor::Nvidia, 12.0);
        assert_eq!(
            get(&picks(&rtx30, &larp(), &fresh), "frame_generation"),
            None
        );
        let set = |key: &str| {
            if key == "frame_generation" {
                "3x".to_owned()
            } else {
                "default".to_owned()
            }
        };
        assert_eq!(get(&picks(&f, &larp(), &set), "frame_generation"), None);
    }

    #[test]
    fn harmful_values_are_undone_and_never_proposed() {
        let f = card("AMD Radeon RX 6600", Vendor::Amd, 6.0);
        let now = |key: &str| match key {
            "upscaler_mode" => "ultra performance".to_owned(),
            "ssro_sample_count" => "1".to_owned(),
            "upscaler" => "dittosr".to_owned(),
            _ => "default".to_owned(),
        };
        let p = picks(&f, &larp(), &now);
        assert_eq!(get(&p, "upscaler_mode"), Some("performance"));
        assert_eq!(get(&p, "ssro_sample_count"), Some("default"));
        assert_eq!(get(&p, "texture_detail"), Some("2 levels down"));
        assert_eq!(get(&p, "upscaler"), None);
        for gb in [6.0, 8.0, 12.0, 24.0] {
            let p = tuned(
                &card("NVIDIA GeForce RTX 4060", Vendor::Nvidia, gb),
                &larp(),
                Some(&Measured {
                    fps: 15.0,
                    low: Some(9.0),
                    vram: Some(0.99),
                    busy: Some(99.0),
                    minutes: 30.0,
                    collapsed: None,
                    stepped: false,
                }),
                &fresh,
            );
            assert!(
                p.iter().all(|x| x.value != "ultra performance"),
                "{gb}: {p:?}"
            );
        }
    }

    #[test]
    fn a_full_card_drops_texture_detail_one_more_level() {
        let f = card("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0);
        let full = Measured {
            fps: 25.0,
            low: Some(18.0),
            vram: Some(0.97),
            busy: Some(90.0),
            minutes: 20.0,
            collapsed: None,
            stepped: false,
        };
        let p = tuned(&f, &larp(), Some(&full), &fresh);
        assert_eq!(get(&p, "texture_detail"), Some("2 levels down"));
        assert!(p.iter().any(|x| x.why == "measuredVram"));
        let calm = Measured {
            vram: Some(0.6),
            ..full
        };
        assert_eq!(
            get(&tuned(&f, &larp(), Some(&calm), &fresh), "texture_detail"),
            Some("1 level down")
        );
    }

    #[test]
    fn a_session_whose_frame_rate_collapsed_steps_the_next_start_down() {
        let rtx40 = card("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0);
        let fell = Measured {
            fps: 38.0,
            low: Some(30.0),
            vram: None,
            busy: Some(70.0),
            minutes: 40.0,
            collapsed: Some(18.0),
            stepped: false,
        };
        let with = |key: &str| match key {
            "frame_generation" => "2x".to_owned(),
            "texture_detail" => "full".to_owned(),
            _ => "default".to_owned(),
        };
        let p = tuned(&rtx40, &larp(), Some(&fell), &with);
        assert_eq!(get(&p, "frame_generation"), None);
        assert!(p
            .iter()
            .any(|x| x.key == "texture_detail" && x.why == "texCollapse"));
        let steady = Measured {
            collapsed: None,
            ..fell
        };
        let p = tuned(&rtx40, &larp(), Some(&steady), &with);
        assert!(!p
            .iter()
            .any(|x| x.why == "fgCollapse" || x.why == "texCollapse"));
        let said = advice(&rtx40, None, Some(&fell), &fresh);
        assert_eq!(
            said.first().map(|a| (a.key, a.value.as_deref())),
            Some(("collapse", Some("18")))
        );
        assert!(!advice(&rtx40, None, Some(&steady), &fresh)
            .iter()
            .any(|a| a.key == "collapse"));
    }

    fn collapsed_at(minute: f64) -> Measured {
        Measured {
            fps: 30.0,
            low: Some(22.0),
            vram: Some(0.9),
            busy: Some(80.0),
            minutes: 25.0,
            collapsed: Some(minute),
            stepped: false,
        }
    }

    #[test]
    fn a_collapse_never_turns_frame_generation_off() {
        let rtx30 = card("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 8.0);
        assert!(generation_most(&rtx30) < 2);
        let fsr = |key: &str| match key {
            "frame_generation" => "2x".to_owned(),
            "frame_generator" => "fsr".to_owned(),
            _ => "default".to_owned(),
        };
        let p = tuned(&rtx30, &larp(), Some(&collapsed_at(20.0)), &fsr);
        assert!(p.iter().all(|x| x.key != "frame_generation"), "{p:?}");
        let big = card("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0);
        assert_eq!(
            get(&picks(&big, &larp(), &fresh), "frame_generation"),
            Some("2x")
        );
        assert_eq!(
            get(
                &tuned(&big, &larp(), Some(&collapsed_at(20.0)), &fresh),
                "frame_generation"
            ),
            None,
            "no frame generation is proposed while a collapse is remembered"
        );
    }

    #[test]
    fn full_memory_costs_one_step_for_each_measured_session() {
        let f = card("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0);
        let full = Measured {
            fps: 60.0,
            low: Some(50.0),
            vram: Some(0.97),
            busy: Some(90.0),
            minutes: 30.0,
            ..Measured::default()
        };
        assert!(takes_a_step(&full));
        let first = |key: &str| match key {
            "texture_detail" => "full".to_owned(),
            "upscaler_mode" => "quality".to_owned(),
            _ => "default".to_owned(),
        };
        let picks = tuned(&f, &larp(), Some(&full), &first);
        let texture = get(&picks, "texture_detail").unwrap().to_owned();
        assert_ne!(texture, "full");
        let after = |key: &str| get(&picks, key).map_or_else(|| first(key), str::to_owned);
        let used = Measured {
            stepped: true,
            ..full
        };
        assert!(!takes_a_step(&used));
        assert!(changes(&tuned(&f, &larp(), Some(&used), &after), &after)
            .iter()
            .all(|(pick, _)| pick.key != "texture_detail" && pick.key != "upscaler_mode"));
    }

    #[test]
    fn a_step_taken_for_a_collapse_is_neither_taken_again_nor_undone() {
        let rtx40 = card("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0);
        let stepped = Measured {
            vram: Some(0.85),
            minutes: 12.0,
            stepped: true,
            ..collapsed_at(18.0)
        };
        let lowered = |key: &str| match key {
            "frame_generation" => "off".to_owned(),
            "texture_detail" => "2 levels down".to_owned(),
            _ => "default".to_owned(),
        };
        let p = tuned(&rtx40, &larp(), Some(&stepped), &lowered);
        assert!(
            changes(&p, &lowered)
                .iter()
                .all(|(pick, _)| pick.key != "texture_detail" && pick.key != "frame_generation"),
            "{p:?}"
        );
        let big = card("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0);
        let once = |key: &str| match key {
            "texture_detail" => "1 level down".to_owned(),
            _ => "default".to_owned(),
        };
        assert_eq!(
            get(
                &tuned(&big, &larp(), Some(&stepped), &once),
                "texture_detail"
            ),
            None,
            "one step for one collapse"
        );
        let new_fall = Measured {
            stepped: false,
            ..stepped
        };
        assert_eq!(
            get(
                &tuned(&big, &larp(), Some(&new_fall), &once),
                "texture_detail"
            ),
            Some("2 levels down")
        );
    }

    #[test]
    fn the_next_start_after_a_collapse_lowers_only_the_collapse_picks() {
        let dir = std::env::temp_dir().join(format!("dvr-collapse-step-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.ini");
        let ini = "[picture]\r\nupscaler = fsr\r\nupscaler_mode = performance\r\nframe_generation = 2x\r\nframe_generator = fsr\r\ntexture_detail = full\r\n";
        std::fs::write(&path, ini).unwrap();
        let guard = Guard {
            facts: card("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 8.0),
            defs: larp(),
            path: path.clone(),
        };
        assert!(lowers_after_collapse(&guard));
        let fell = collapsed_at(20.0);
        let note = guard_collapse(&guard, &fell).unwrap().unwrap();
        assert!(note.contains("minute 20"), "{note}");
        assert!(!note.contains("frame_generation"), "{note}");
        assert!(
            note.contains("texture_detail full -> 2 levels down"),
            "{note}"
        );
        let now = std::fs::read_to_string(&path).unwrap();
        let value = |key: &str| crate::larp_settings::current(&now, key);
        assert_eq!(value("frame_generation"), "2x");
        assert_eq!(value("texture_detail"), "2 levels down");
        assert_eq!(value("upscaler"), "fsr", "only the collapse picks change");
        assert_eq!(value("upscaler_mode"), "performance");
        assert_eq!(std::fs::read_to_string(backup_path(&path)).unwrap(), ini);
        assert_eq!(
            read_record(&path)
                .set
                .get("texture_detail")
                .map(String::as_str),
            Some("2 levels down")
        );
        assert!(!lowers_after_collapse(&guard), "nothing is left to lower");
        let stepped = Measured {
            stepped: true,
            ..fell
        };
        std::fs::write(&path, ini).unwrap();
        assert_eq!(guard_collapse(&guard, &stepped).unwrap(), None);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), ini);
        assert!(restore_backup(&path).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), ini);
        std::fs::remove_file(&path).unwrap();
        assert!(!lowers_after_collapse(&guard));
        assert_eq!(guard_collapse(&guard, &fell).unwrap(), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    fn full_card(low: f64) -> Measured {
        Measured {
            fps: 40.0,
            low: Some(low),
            vram: Some(0.99),
            busy: None,
            minutes: 40.0,
            collapsed: None,
            stepped: false,
        }
    }

    #[test]
    fn a_full_card_that_stuttered_lowers_the_next_start_even_without_a_collapse() {
        let dir = std::env::temp_dir().join(format!("dvr-full-card-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.ini");
        let ini =
            "[picture]\nupscaler_mode = quality\nframe_generation = 2x\ntexture_detail = full\n";
        std::fs::write(&path, ini).unwrap();
        let guard = Guard {
            facts: card("NVIDIA GeForce RTX 5060", Vendor::Nvidia, 8.0),
            defs: larp(),
            path: path.clone(),
        };
        let value = |key: &str| {
            crate::larp_settings::current(&std::fs::read_to_string(&path).unwrap(), key)
        };
        assert_eq!(
            guard_collapse(&guard, &full_card(32.0)).unwrap(),
            None,
            "a full card that plays smoothly is left alone"
        );
        let note = guard_collapse(&guard, &full_card(9.0)).unwrap().unwrap();
        assert!(note.contains("memory reached 99%"), "{note}");
        assert_ne!(value("texture_detail"), "full");
        assert_eq!(value("frame_generation"), "2x");

        let lowest = TEXTURES.last().unwrap();
        std::fs::write(&path, ini.replace("= full", &format!("= {lowest}"))).unwrap();
        guard_collapse(&guard, &full_card(9.0)).unwrap().unwrap();
        assert_eq!(value("upscaler_mode"), "balanced");
        assert_eq!(value("frame_generation"), "2x");

        std::fs::write(&path, ini).unwrap();
        mark_mine(&path, "texture_detail");
        assert_eq!(
            guard_collapse(&guard, &full_card(9.0)).unwrap(),
            None,
            "the player's own choice stays"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_tight_card_is_never_given_heavier_settings() {
        let big = card("NVIDIA GeForce RTX 5060", Vendor::Nvidia, 8.0);
        let light = |key: &str| match key {
            "texture_detail" => "2 levels down".to_owned(),
            "upscaler_mode" => "performance".to_owned(),
            _ => "default".to_owned(),
        };
        let tight = Measured {
            vram: Some(0.88),
            ..full_card(32.0)
        };
        let raised = changes(&tuned(&big, &larp(), Some(&tight), &light), &light);
        assert!(
            raised
                .iter()
                .all(|(p, _)| p.key != "texture_detail" && p.key != "upscaler_mode"),
            "{raised:?}"
        );
    }

    #[test]
    fn an_unknown_card_load_leaves_the_frame_generation_pick_alone() {
        let big = card("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0);
        let unknown = Measured {
            vram: Some(0.6),
            ..full_card(32.0)
        };
        assert_eq!(
            get(
                &tuned(&big, &larp(), Some(&unknown), &fresh),
                "frame_generation"
            ),
            get(&picks(&big, &larp(), &fresh), "frame_generation")
        );
    }

    #[test]
    fn what_the_player_changed_inside_the_game_becomes_their_own_choice() {
        let dir = std::env::temp_dir().join(format!("dvr-own-choice-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.ini");
        let before = "[picture]\nupscaler_mode = balanced\ntexture_detail = 1 level down\n";
        let after = before.replace("1 level down", "full");
        std::fs::write(&path, &after).unwrap();
        let guard = Guard {
            facts: card("NVIDIA GeForce RTX 5060", Vendor::Nvidia, 8.0),
            defs: larp(),
            path: path.clone(),
        };
        assert_eq!(
            note_players_changes(&guard, before),
            ["texture_detail 1 level down -> full"]
        );
        let mine = read_record(&path).mine;
        assert!(mine.contains("texture_detail") && !mine.contains("upscaler_mode"));
        assert!(note_players_changes(&guard, &after).is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_collapse_is_kept_until_a_session_plays_clean_past_it() {
        let before = Measured {
            stepped: true,
            ..collapsed_at(18.0)
        };
        let short = Measured {
            minutes: 12.0,
            collapsed: None,
            ..before
        };
        let mut next = Measured {
            stepped: false,
            ..short
        };
        carry_collapse(&mut next, Some(&before));
        assert_eq!((next.collapsed, next.stepped), (Some(18.0), true));
        let mut long = Measured {
            minutes: 61.0,
            stepped: false,
            ..short
        };
        carry_collapse(&mut long, Some(&before));
        assert_eq!((long.collapsed, long.stepped), (None, false));
        let late = Measured {
            collapsed: Some(80.0),
            ..before
        };
        let mut hour = Measured {
            minutes: 70.0,
            stepped: false,
            ..short
        };
        carry_collapse(&mut hour, Some(&late));
        assert_eq!(hour.collapsed, Some(80.0), "not yet past minute 80");
        let mut again = Measured {
            collapsed: Some(25.0),
            stepped: false,
            ..short
        };
        carry_collapse(&mut again, Some(&before));
        assert_eq!(
            (again.collapsed, again.stepped),
            (Some(25.0), false),
            "a new fall is stepped down again"
        );
        let mut first = short;
        carry_collapse(&mut first, None);
        assert_eq!(first.collapsed, None);
        assert_eq!((clean_minutes(18.0), clean_minutes(80.0)), (60.0, 80.0));
        let read: Measured = serde_json::from_str(
            r#"{"fps":30.0,"low":null,"vram":0.9,"busy":80.0,"minutes":25.0,"collapsed":18.0}"#,
        )
        .unwrap();
        assert!(!read.stepped, "files from before keep working");
    }

    #[test]
    fn builds_without_the_collapse_fix_are_told_to_update() {
        let mut small = card("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0);
        let keys = |f: &Facts, larpcity| -> Vec<&'static str> {
            advice(f, larpcity, None, &fresh)
                .iter()
                .map(|a| a.key)
                .collect()
        };
        assert!(
            !keys(&small, None).contains(&"updateFix"),
            "unknown build: no advice"
        );
        small.collapse_fix = Some(true);
        assert!(!keys(&small, None).contains(&"updateFix"));
        small.collapse_fix = Some(false);
        assert!(keys(&small, None).contains(&"updateFix"));
        let older = keys(&small, Some((1, 3, 0)));
        assert!(older.contains(&"update") && !older.contains(&"updateFix"));
        let mut big = card("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0);
        big.collapse_fix = Some(false);
        assert!(!keys(&big, None).contains(&"updateFix"));
    }

    #[test]
    fn frame_generation_follows_the_last_session_and_the_screen() {
        let mut rtx50 = card("NVIDIA GeForce RTX 5070", Vendor::Nvidia, 12.0);
        rtx50.hz = Some(144);
        let room = Measured {
            fps: 31.0,
            low: Some(24.0),
            vram: Some(0.7),
            busy: Some(60.0),
            minutes: 20.0,
            collapsed: None,
            stepped: false,
        };
        let p = tuned(&rtx50, &larp(), Some(&room), &fresh);
        assert_eq!(get(&p, "frame_generation"), Some("3x"));
        assert_eq!(get(&p, "frame_generator"), Some("dlss"));
        assert!(p.iter().any(|x| x.why == "mfg3x"));
        let quick = Measured { fps: 36.0, ..room };
        assert_eq!(
            get(
                &tuned(&rtx50, &larp(), Some(&quick), &fresh),
                "frame_generation"
            ),
            Some("4x")
        );
        let faster = Measured { fps: 40.0, ..room };
        assert_eq!(
            get(
                &tuned(&rtx50, &larp(), Some(&faster), &fresh),
                "frame_generation"
            ),
            Some("3x"),
            "4x of 40 is over a 144 Hz screen"
        );
        let mut at_60 = rtx50.clone();
        at_60.hz = Some(60);
        assert_eq!(
            get(
                &tuned(&at_60, &larp(), Some(&room), &fresh),
                "frame_generation"
            ),
            Some("2x")
        );
        assert_eq!(
            get(
                &tuned(&at_60, &larp(), Some(&faster), &fresh),
                "frame_generation"
            ),
            None,
            "a game already near 60 on a 60 Hz screen gains nothing"
        );
        let on = |value: &'static str| {
            move |key: &str| {
                if key == "frame_generation" {
                    value.to_owned()
                } else {
                    "default".to_owned()
                }
            }
        };
        let over = tuned(&at_60, &larp(), Some(&faster), &on("2x"));
        assert_eq!(get(&over, "frame_generation"), None);
        let busy = Measured {
            busy: Some(85.0),
            ..room
        };
        assert_eq!(
            get(
                &tuned(&rtx50, &larp(), Some(&busy), &fresh),
                "frame_generation"
            ),
            None,
            "no room on the card: the 12 GB table's 2x is not proposed"
        );
        assert_eq!(
            get(
                &tuned(&rtx50, &larp(), Some(&busy), &on("2x")),
                "frame_generation"
            ),
            None,
            "a busy card keeps what the player chose"
        );
        let full = Measured {
            busy: Some(97.0),
            ..room
        };
        let kept = tuned(&rtx50, &larp(), Some(&full), &on("4x"));
        assert_eq!(get(&kept, "frame_generation"), None);
        let mut rtx40 = card("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0);
        rtx40.hz = Some(144);
        assert_eq!(
            get(
                &tuned(&rtx40, &larp(), Some(&room), &fresh),
                "frame_generation"
            ),
            Some("2x")
        );
        rtx40.mfg_unlocker = true;
        assert_eq!(
            get(
                &tuned(&rtx40, &larp(), Some(&room), &fresh),
                "frame_generation"
            ),
            Some("3x")
        );
        let rtx30 = card("NVIDIA GeForce RTX 3080", Vendor::Nvidia, 12.0);
        assert_eq!(
            get(
                &tuned(&rtx30, &larp(), Some(&room), &fresh),
                "frame_generation"
            ),
            None
        );
        let mut radeon = card("AMD Radeon RX 7800 XT", Vendor::Amd, 16.0);
        radeon.hz = Some(144);
        let p = tuned(&radeon, &larp(), Some(&room), &fresh);
        assert_eq!(get(&p, "frame_generation"), None);
        assert_eq!(get(&p, "frame_generator"), None);
        let mut small = card("NVIDIA GeForce RTX 5060", Vendor::Nvidia, 8.0);
        small.hz = Some(144);
        assert_eq!(
            get(
                &tuned(&small, &larp(), Some(&room), &fresh),
                "frame_generation"
            ),
            Some("3x")
        );
        let tight = Measured {
            vram: Some(0.78),
            ..room
        };
        assert_eq!(
            get(
                &tuned(&small, &larp(), Some(&tight), &fresh),
                "frame_generation"
            ),
            Some("2x"),
            "8 GB with little memory to spare stays at 2x"
        );
        let mut no_hags = rtx50.clone();
        no_hags.hags_on = Some(false);
        assert_eq!(
            get(
                &tuned(&no_hags, &larp(), Some(&room), &fresh),
                "frame_generation"
            ),
            Some("2x")
        );
    }

    #[test]
    fn the_mfg_unlocker_is_proposed_where_it_adds_frames() {
        let keys = |a: Vec<Advice>| a.into_iter().map(|a| a.key).collect::<Vec<_>>();
        let mut rtx30 = card("NVIDIA GeForce RTX 3080", Vendor::Nvidia, 10.0);
        rtx30.hz = Some(144);
        let told = keys(advice(&rtx30, None, None, &fresh));
        assert!(told.contains(&"unlockFg"), "{told:?}");
        assert!(!told.contains(&"noFg"));
        assert_eq!(
            get(&picks(&rtx30, &larp(), &fresh), "frame_generation"),
            None
        );
        let small = card("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 8.0);
        let told = keys(advice(&small, None, None, &fresh));
        assert!(told.contains(&"noFg") && !told.contains(&"unlockFg"));
        let mut no_hags = rtx30.clone();
        no_hags.hags_on = Some(false);
        assert!(!keys(advice(&no_hags, None, None, &fresh)).contains(&"unlockFg"));
        let busy = Measured {
            fps: 28.0,
            low: Some(20.0),
            vram: Some(0.7),
            busy: Some(88.0),
            minutes: 20.0,
            collapsed: None,
            stepped: false,
        };
        assert!(!keys(advice(&rtx30, None, Some(&busy), &fresh)).contains(&"unlockFg"));
        let mut unlocked = rtx30.clone();
        unlocked.mfg_unlocker = true;
        let told = keys(advice(&unlocked, None, None, &fresh));
        assert!(!told.contains(&"unlockFg") && !told.contains(&"noFg"));
        assert!(!told.contains(&"mfgMeasure"), "RTX 30 stays at 2x");
        let p = picks(&unlocked, &larp(), &fresh);
        assert_eq!(get(&p, "frame_generation"), Some("2x"));
        assert!(p.iter().any(|x| x.why == "fgUnlocker"));
        let room = Measured {
            fps: 33.0,
            busy: Some(50.0),
            vram: Some(0.6),
            ..busy
        };
        assert_eq!(
            get(
                &tuned(&unlocked, &larp(), Some(&room), &fresh),
                "frame_generation"
            ),
            Some("2x")
        );
        let mut rtx40 = card("NVIDIA GeForce RTX 4070 SUPER", Vendor::Nvidia, 12.0);
        rtx40.hz = Some(165);
        assert!(keys(advice(&rtx40, None, Some(&room), &fresh)).contains(&"unlockMfg"));
        assert!(!keys(advice(&rtx40, None, None, &fresh)).contains(&"unlockMfg"));
        let slow = Measured { fps: 26.0, ..room };
        assert!(!keys(advice(&rtx40, None, Some(&slow), &fresh)).contains(&"unlockMfg"));
        rtx40.hz = Some(60);
        assert!(!keys(advice(&rtx40, None, Some(&room), &fresh)).contains(&"unlockMfg"));
        let rtx50 = card("NVIDIA GeForce RTX 5070", Vendor::Nvidia, 12.0);
        let told = keys(advice(&rtx50, None, Some(&room), &fresh));
        assert!(!told.contains(&"unlockMfg") && !told.contains(&"unlockFg"));
    }

    #[test]
    fn mfg_cards_are_told_to_measure_first() {
        let rtx50 = card("NVIDIA GeForce RTX 5080", Vendor::Nvidia, 16.0);
        let keys = |a: Vec<Advice>| a.into_iter().map(|a| a.key).collect::<Vec<_>>();
        assert!(keys(advice(&rtx50, None, None, &fresh)).contains(&"mfgMeasure"));
        let played = Measured {
            fps: 30.0,
            low: Some(24.0),
            vram: Some(0.6),
            busy: Some(55.0),
            minutes: 15.0,
            collapsed: None,
            stepped: false,
        };
        assert!(!keys(advice(&rtx50, None, Some(&played), &fresh)).contains(&"mfgMeasure"));
        let rtx40 = card("NVIDIA GeForce RTX 4080", Vendor::Nvidia, 16.0);
        assert!(!keys(advice(&rtx40, None, None, &fresh)).contains(&"mfgMeasure"));
    }

    #[test]
    fn weak_processors_are_eased_only_where_the_build_has_the_options() {
        let mut f = card("NVIDIA GeForce RTX 3060", Vendor::Nvidia, 12.0);
        f.threads = 8;
        assert_eq!(
            get(&picks(&f, &vodka(), &fresh), "crowd_density"),
            Some("75%")
        );
        assert_eq!(get(&picks(&f, &larp(), &fresh), "crowd_density"), None);
        f.threads = 12;
        assert_eq!(get(&picks(&f, &vodka(), &fresh), "crowd_density"), None);
    }

    #[test]
    fn changes_list_only_what_differs_and_apply_records_it() {
        let defs = larp();
        let text = "[picture]\nupscaler = dlss\nupscaler_mode = performance\n";
        let now = |key: &str| crate::larp_settings::current(text, key);
        let f = card("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0);
        let p = picks(&f, &defs, &now);
        let list = changes(&p, &now);
        assert!(list.iter().all(|(pick, _)| pick.key != "upscaler"));
        assert!(list
            .iter()
            .any(|(pick, from)| pick.key == "upscaler_mode" && from == "performance"));
        let mut record = Record::default();
        record.mine.insert("upscaler_mode".into());
        let picked: Vec<Pick> = list.into_iter().map(|(pick, _)| pick).collect();
        let (out, done) = apply_all(text, &picked, &mut record, &defs);
        assert!(out.contains("upscaler_mode = balanced"));
        assert!(out.contains("texture_detail = 1 level down"));
        assert_eq!(done.len(), picked.len());
        assert!(!record.mine.contains("upscaler_mode"));
        assert_eq!(
            record.set.get("upscaler_mode").map(String::as_str),
            Some("balanced")
        );
    }

    #[test]
    fn advice_names_the_larpcity_update_for_small_cards() {
        let f = card("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 7.7);
        let v = larpcity_version("LarpCity v1.3.0 - Windows NVIDIA (UPDATE)\nBranch: x\n");
        assert_eq!(v, Some((1, 3, 0)));
        let keys = |a: Vec<Advice>| a.into_iter().map(|a| a.key).collect::<Vec<_>>();
        assert!(keys(advice(&f, v, None, &fresh)).contains(&"update"));
        assert!(!keys(advice(&f, Some((1, 3, 1)), None, &fresh)).contains(&"update"));
        assert!(!keys(advice(
            &card("NVIDIA GeForce RTX 4080", Vendor::Nvidia, 16.0),
            v,
            None,
            &fresh
        ))
        .contains(&"update"));
        assert_eq!(larpcity_version("Vodka build 3\n"), None);
        assert!(keys(advice(
            &card("NVIDIA GeForce RTX 3070", Vendor::Nvidia, 8.0),
            None,
            None,
            &fresh
        ))
        .contains(&"noFg"));
    }

    #[test]
    fn advice_names_the_bad_nvidia_drivers_and_1440p_on_8_gb() {
        let mut f = card("NVIDIA GeForce RTX 5050", Vendor::Nvidia, 7.7);
        let keys = |a: &[Advice]| a.iter().map(|a| a.key).collect::<Vec<_>>();
        f.nvidia_driver = Some((616, 56));
        let at_1440 = |key: &str| {
            if key == "resolution" {
                "2560x1440".to_owned()
            } else {
                "default".to_owned()
            }
        };
        assert!(!keys(&advice(&f, None, None, &at_1440)).contains(&"driver"));
        f.driver_bug_seen = true;
        let a = advice(&f, None, None, &at_1440);
        assert!(keys(&a).contains(&"driver"));
        assert!(keys(&a).contains(&"res8gb"));
        assert_eq!(
            a.iter()
                .find(|a| a.key == "driver")
                .and_then(|a| a.value.as_deref()),
            Some("616.56")
        );
        f.nvidia_driver = Some((621, 47));
        assert!(!keys(&advice(&f, None, None, &at_1440)).contains(&"driver"));
        let mut ada = card("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 7.7);
        ada.nvidia_driver = Some((616, 56));
        ada.driver_bug_seen = true;
        assert!(!keys(&advice(&ada, None, None, &at_1440)).contains(&"driver"));
        assert!(blackwell("NVIDIA GeForce RTX 5060 Laptop GPU"));
        assert!(!blackwell("NVIDIA RTX 500 Ada Generation Laptop GPU"));
        assert!(shows_driver_bug(
            "ptxas fatal   : Memory allocation failure"
        ));
        assert!(shows_driver_bug(
            "host pipeline: refused 191ecaed 0x8007000E"
        ));
        assert!(!shows_driver_bug(
            "using -Od variant for one shader, driver=616.56"
        ));
        assert!(!keys(&advice(&f, None, None, &fresh)).contains(&"res8gb"));
        let big = card("NVIDIA GeForce RTX 4080", Vendor::Nvidia, 16.0);
        assert!(!keys(&advice(&big, None, None, &at_1440)).contains(&"res8gb"));
    }

    fn with_gamma() -> Vec<Def> {
        let mut defs = larp();
        defs.extend(
            crate::larp_settings::static_defs()
                .into_iter()
                .filter(|d| d.key == "gamma"),
        );
        defs
    }

    #[test]
    fn dark_nights_get_gamma_30_only_where_the_port_has_gamma() {
        let defs = with_gamma();
        let f = card("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0);
        let gamma = |p: Vec<Pick>| {
            p.into_iter()
                .find(|p| p.key == "gamma")
                .map(|p| (p.value, p.why))
        };
        let night = Some(("30".to_owned(), "gammaNight"));
        assert_eq!(gamma(picks(&f, &defs, &fresh)), night);
        assert_eq!(gamma(picks(&f, &defs, &only("gamma", "15"))), night);
        assert_eq!(gamma(picks(&f, &defs, &only("gamma", "29"))), night);
        assert_eq!(gamma(picks(&f, &defs, &only("gamma", "30"))), None);
        assert_eq!(gamma(beauty(&f, &defs, None, &fresh)), night);
        assert_eq!(gamma(beauty(&f, &defs, None, &only("gamma", "30"))), None);
        assert_eq!(gamma(picks(&Facts::default(), &defs, &fresh)), night);
        assert_eq!(gamma(picks(&f, &larp(), &fresh)), None);
        assert_eq!(gamma(beauty(&f, &larp(), None, &fresh)), None);
    }

    #[test]
    fn undo_puts_the_old_gamma_back() {
        let defs = with_gamma();
        let f = card("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.0);
        let dir = std::env::temp_dir().join(format!("dvr-night-gamma-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.ini");
        let ini = "[picture]\r\ngamma = 15\r\n";
        std::fs::write(&path, ini).unwrap();
        let now = |key: &str| crate::larp_settings::current(ini, key);
        let wanted: Vec<Pick> = changes(&tuned(&f, &defs, None, &now), &now)
            .into_iter()
            .map(|(pick, _)| pick)
            .collect();
        let mut record = read_record(&path);
        let (changed, done) = apply_all(ini, &wanted, &mut record, &defs);
        assert!(done.iter().any(|p| p.key == "gamma" && p.value == "30"));
        keep_backup(&path, Some(ini)).unwrap();
        crate::larp_settings::write(&path, &changed).unwrap();
        write_record(&path, &record).unwrap();
        let after = std::fs::read_to_string(&path).unwrap();
        assert_eq!(crate::larp_settings::current(&after, "gamma"), "30");
        let by_hand = crate::larp_settings::change_from(&after, "gamma", "22", &defs).unwrap();
        assert_eq!(crate::larp_settings::current(&by_hand, "gamma"), "22");
        assert!(restore_backup(&path).unwrap());
        let back = std::fs::read_to_string(&path).unwrap();
        assert_eq!(back, ini);
        assert_eq!(crate::larp_settings::current(&back, "gamma"), "15");
        std::fs::remove_dir_all(&dir).ok();
    }
}
