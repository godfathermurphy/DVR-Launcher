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
    pub hags_on: Option<bool>,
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

const MODES: &[&str] = &[
    "native",
    "ultra quality",
    "quality",
    "balanced",
    "performance",
    "ultra performance",
];
const TEXTURES: &[&str] = &["full", "1 level down", "2 levels down"];

pub(crate) fn tuned(f: &Facts, defs: &[Def], m: Option<&Measured>) -> Vec<Pick> {
    let mut out = picks(f, defs);
    if let Some(m) = m {
        adjust(&mut out, m, defs);
    }
    out
}

fn adjust(out: &mut Vec<Pick>, m: &Measured, defs: &[Def]) {
    let set = |out: &mut Vec<Pick>, key: &str, value: &str, why: &'static str| {
        let ok = defs
            .iter()
            .any(|d| d.key == key && !d.launch_only && d.choices.iter().any(|c| c == value));
        if !ok {
            return;
        }
        out.retain(|p| p.key != key);
        out.push(Pick {
            key: key.to_owned(),
            value: value.to_owned(),
            why,
        });
    };
    let now = |out: &Vec<Pick>, key: &str, default: &str| {
        out.iter()
            .find(|p| p.key == key)
            .map_or_else(|| default.to_owned(), |p| p.value.clone())
    };
    if m.vram.is_some_and(|v| v >= 0.92) {
        let texture = now(out, "texture_detail", "full");
        if let Some(next) = step(TEXTURES, &texture, 1) {
            set(out, "texture_detail", next, "measuredVram");
        }
    }
    let upscaled = out.iter().any(|p| p.key == "upscaler" && p.value != "off");
    let gpu_bound = m.busy.is_none_or(|b| b >= 85.0);
    let cpu_bound = m.busy.is_some_and(|b| b < 60.0);
    if m.fps < 28.0 {
        if gpu_bound && upscaled {
            let mode = now(out, "upscaler_mode", "balanced");
            if let Some(next) = step(MODES, &mode, 1) {
                set(out, "upscaler_mode", next, "measuredSlowGpu");
            }
        }
        if cpu_bound {
            set(out, "crowd_density", "75%", "measuredSlowCpu");
            set(out, "traffic_density", "75%", "measuredSlowCpu");
            set(out, "draw_scale", "80%", "measuredSlowCpu");
        }
    } else if m.fps >= 50.0
        && m.low.is_none_or(|l| l >= 42.0)
        && m.busy.is_some_and(|b| b < 75.0)
        && m.vram.is_none_or(|v| v < 0.85)
        && upscaled
    {
        let mode = now(out, "upscaler_mode", "balanced");
        if let Some(next) = step(MODES, &mode, -1).filter(|n| *n != "native") {
            set(out, "upscaler_mode", next, "measuredRoom");
        }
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

fn top_card(f: &Facts) -> bool {
    let lower = f.gpu.to_ascii_lowercase();
    f.vram_gb >= 15.5
        && ["4080", "4090", "5080", "5090", "7900", "9070"]
            .iter()
            .any(|m| lower.contains(m))
}

pub(crate) fn series_s(f: &Facts) -> Option<bool> {
    (f.vram_gb > 0.0).then_some(f.vram_gb < 11.0)
}

pub(crate) fn picks(f: &Facts, defs: &[Def]) -> Vec<Pick> {
    let mut out: Vec<Pick> = Vec::new();
    let mut want = |key: &str, value: &str, why: &'static str| {
        let Some(def) = defs.iter().find(|d| d.key == key && !d.launch_only) else {
            return false;
        };
        if !def.choices.iter().any(|c| c == value) || out.iter().any(|p| p.key == key) {
            return false;
        }
        out.push(Pick {
            key: key.to_owned(),
            value: value.to_owned(),
            why,
        });
        true
    };
    let rtx = (f.vendor == Some(Vendor::Nvidia))
        .then(|| rtx_generation(&f.gpu))
        .flatten();
    let arc = f.vendor == Some(Vendor::Intel) && f.gpu.to_ascii_lowercase().contains("arc");
    if f.vram_gb > 0.0 && f.vram_gb < 7.0 {
        want("texture_detail", "2 levels down", "vramLow");
    } else if f.ram_gb > 0.0 && f.ram_gb < 15.0 {
        want("texture_detail", "1 level down", "ramLow");
    }
    let upscaler = if rtx.is_some() {
        want("upscaler", "dlss", "rtx").then_some("dlss")
    } else if arc && want("upscaler", "xess", "arc") {
        Some("xess")
    } else {
        want("upscaler", "fsr", "fsrAny").then_some("fsr")
    };
    if upscaler.is_some() {
        if top_card(f) {
            want("upscaler_mode", "balanced", "topCard");
        } else {
            want("upscaler_mode", "performance", "speedFirst");
        }
    }
    let room = f.vram_gb >= 8.0;
    let native_fg = rtx.is_some_and(|g| g >= 40);
    let unlocked_fg = rtx.is_some_and(|g| (20..40).contains(&g)) && f.mfg_unlocker;
    let dlss_fg_blocked = f.hags_on == Some(false);
    if room && (native_fg || unlocked_fg) && !dlss_fg_blocked {
        if want(
            "frame_generator",
            "dlss",
            if native_fg { "fgNative" } else { "fgUnlocker" },
        ) {
            want(
                "frame_generation",
                "2x",
                if native_fg { "fgNative" } else { "fgUnlocker" },
            );
        }
    } else if room {
        let why = if dlss_fg_blocked && (native_fg || unlocked_fg) {
            "fgNoHags"
        } else {
            "fgAny"
        };
        let generator = if arc && want("frame_generator", "xess", "arc") {
            true
        } else {
            want("frame_generator", "fsr", why)
        };
        if generator {
            want("frame_generation", "2x", why);
        }
    }
    if f.threads > 0 && f.threads <= 8 {
        want("crowd_density", "75%", "cpuLight");
        want("traffic_density", "75%", "cpuLight");
        want("draw_scale", "80%", "cpuLight");
    } else if f.threads > 0 && f.threads <= 12 {
        want("crowd_density", "85%", "cpuMid");
        want("traffic_density", "85%", "cpuMid");
        want("draw_scale", "90%", "cpuMid");
    }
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
    std::fs::write(record_path(settings), text)
}

pub(crate) fn mark_mine(settings: &Path, key: &str) {
    let mut record = read_record(settings);
    if record.mine.insert(key.to_owned()) {
        let _ = write_record(settings, &record);
    }
}

pub(crate) fn apply(
    text: &str,
    picks: &[Pick],
    record: &mut Record,
    defs: &[Def],
) -> (String, Vec<Pick>) {
    let mut text = text.to_owned();
    let mut done = Vec::new();
    for pick in picks {
        if record.mine.contains(&pick.key) {
            continue;
        }
        let now = crate::larp_settings::current(&text, &pick.key);
        let ours = record.set.get(&pick.key).is_some_and(|v| *v == now);
        if !now.eq_ignore_ascii_case(crate::larp_settings::DEFAULT) && !ours {
            continue;
        }
        if now != pick.value {
            if let Ok(changed) =
                crate::larp_settings::change_from(&text, &pick.key, &pick.value, defs)
            {
                text = changed;
            } else {
                continue;
            }
        }
        record.set.insert(pick.key.clone(), pick.value.clone());
        done.push(pick.clone());
    }
    (text, done)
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

    fn vodka() -> Vec<Def> {
        vec![
            def("upscaler", &["off", "dlss", "fsr", "xess"]),
            def(
                "upscaler_mode",
                &["native", "quality", "balanced", "performance"],
            ),
            def("frame_generation", &["off", "2x", "3x", "4x"]),
            def("frame_generator", &["dlss", "fsr", "xess"]),
            def("texture_detail", &["full", "1 level down", "2 levels down"]),
            def("crowd_density", &["75%", "85%", "100%"]),
            def("traffic_density", &["75%", "85%", "100%"]),
            def("draw_scale", &["80%", "90%", "100%"]),
        ]
    }

    fn get<'a>(p: &'a [Pick], key: &str) -> Option<&'a str> {
        p.iter().find(|p| p.key == key).map(|p| p.value.as_str())
    }

    #[test]
    fn rtx_generations_are_read_from_the_name() {
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 4060"), Some(40));
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 5090"), Some(50));
        assert_eq!(
            rtx_generation("NVIDIA GeForce RTX 3070 Laptop GPU"),
            Some(30)
        );
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 2060 SUPER"), Some(20));
        assert_eq!(rtx_generation("NVIDIA RTX 4000 Ada Generation"), Some(40));
        assert_eq!(rtx_generation("NVIDIA GeForce GTX 1080"), None);
    }

    #[test]
    fn an_rtx_40_gets_dlss_and_its_own_frame_generation() {
        let f = Facts {
            vendor: Some(Vendor::Nvidia),
            gpu: "NVIDIA GeForce RTX 4060".into(),
            vram_gb: 8.0,
            threads: 16,
            ram_gb: 32.0,
            hags_on: Some(true),
            ..Facts::default()
        };
        let p = picks(&f, &vodka());
        assert_eq!(get(&p, "upscaler"), Some("dlss"));
        assert_eq!(get(&p, "upscaler_mode"), Some("performance"));
        assert_eq!(get(&p, "frame_generator"), Some("dlss"));
        assert_eq!(get(&p, "frame_generation"), Some("2x"));
        assert_eq!(get(&p, "texture_detail"), None);
        assert_eq!(get(&p, "crowd_density"), None);
        assert_eq!(series_s(&f), Some(true));
    }

    #[test]
    fn without_gpu_scheduling_dlss_frame_generation_gives_way_to_fsr() {
        let f = Facts {
            vendor: Some(Vendor::Nvidia),
            gpu: "NVIDIA GeForce RTX 4090".into(),
            vram_gb: 24.0,
            threads: 32,
            ram_gb: 64.0,
            hags_on: Some(false),
            ..Facts::default()
        };
        let p = picks(&f, &vodka());
        assert_eq!(get(&p, "upscaler_mode"), Some("balanced"));
        assert_eq!(get(&p, "frame_generator"), Some("fsr"));
        assert_eq!(series_s(&f), Some(false));
    }

    #[test]
    fn an_rtx_30_needs_the_unlocker_for_dlss_frame_generation() {
        let mut f = Facts {
            vendor: Some(Vendor::Nvidia),
            gpu: "NVIDIA GeForce RTX 3080".into(),
            vram_gb: 10.0,
            threads: 12,
            ram_gb: 16.0,
            ..Facts::default()
        };
        assert_eq!(get(&picks(&f, &vodka()), "frame_generator"), Some("fsr"));
        assert_eq!(get(&picks(&f, &vodka()), "crowd_density"), Some("85%"));
        f.mfg_unlocker = true;
        assert_eq!(get(&picks(&f, &vodka()), "frame_generator"), Some("dlss"));
    }

    #[test]
    fn small_cards_and_weak_processors_are_eased() {
        let f = Facts {
            vendor: Some(Vendor::Amd),
            gpu: "AMD Radeon RX 6600".into(),
            vram_gb: 6.0,
            threads: 8,
            ram_gb: 16.0,
            ..Facts::default()
        };
        let p = picks(&f, &vodka());
        assert_eq!(get(&p, "upscaler"), Some("fsr"));
        assert_eq!(get(&p, "texture_detail"), Some("2 levels down"));
        assert_eq!(get(&p, "frame_generation"), None);
        assert_eq!(get(&p, "crowd_density"), Some("75%"));
        assert_eq!(get(&p, "draw_scale"), Some("80%"));
    }

    #[test]
    fn only_what_the_build_offers_is_picked() {
        let f = Facts {
            vendor: Some(Vendor::Intel),
            gpu: "Intel(R) Arc(TM) A770 Graphics".into(),
            vram_gb: 16.0,
            threads: 16,
            ram_gb: 32.0,
            ..Facts::default()
        };
        let larpcity = vec![
            def("upscaler", &["off", "dlss", "fsr", "dittosr"]),
            def("frame_generator", &["dlss", "fsr", "mvfg"]),
            def("frame_generation", &["off", "2x"]),
        ];
        let p = picks(&f, &larpcity);
        assert_eq!(get(&p, "upscaler"), Some("fsr"));
        assert_eq!(get(&p, "frame_generator"), Some("fsr"));
        assert_eq!(get(&p, "upscaler_mode"), None);
        assert_eq!(get(&picks(&f, &vodka()), "upscaler"), Some("xess"));
    }

    #[test]
    fn a_players_own_choice_is_never_overwritten() {
        let defs = vodka();
        let picks = vec![
            Pick {
                key: "upscaler".into(),
                value: "dlss".into(),
                why: "rtx",
            },
            Pick {
                key: "upscaler_mode".into(),
                value: "performance".into(),
                why: "speedFirst",
            },
            Pick {
                key: "frame_generation".into(),
                value: "2x".into(),
                why: "fgNative",
            },
        ];
        let text = "[picture]\nupscaler = default\nupscaler_mode = quality\n";
        let mut record = Record::default();
        record.mine.insert("frame_generation".into());
        let (out, done) = apply(text, &picks, &mut record, &defs);
        assert!(out.contains("upscaler = dlss"));
        assert!(out.contains("upscaler_mode = quality"));
        assert!(!out.contains("frame_generation"));
        assert_eq!(done.len(), 1);
        let picks2 = vec![Pick {
            key: "upscaler".into(),
            value: "fsr".into(),
            why: "fsrAny",
        }];
        let (out2, _) = apply(&out, &picks2, &mut record, &defs);
        assert!(out2.contains("upscaler = fsr"));
        let hand = out2.replace("upscaler = fsr", "upscaler = off");
        let (out3, done3) = apply(&hand, &picks2, &mut record, &defs);
        assert!(out3.contains("upscaler = off"));
        assert!(done3.is_empty());
    }

    fn larp() -> Vec<Def> {
        let mut defs = vodka();
        defs[1] = def(
            "upscaler_mode",
            &[
                "native",
                "quality",
                "balanced",
                "performance",
                "ultra performance",
            ],
        );
        defs
    }

    fn rtx_4060() -> Facts {
        Facts {
            vendor: Some(Vendor::Nvidia),
            gpu: "NVIDIA GeForce RTX 4060".into(),
            vram_gb: 8.0,
            threads: 16,
            ram_gb: 32.0,
            hags_on: Some(true),
            ..Facts::default()
        }
    }

    fn session(fps: f64, low: f64, vram: f64, busy: f64) -> Measured {
        Measured {
            fps,
            low: Some(low),
            vram: Some(vram),
            busy: Some(busy),
            minutes: 20.0,
        }
    }

    #[test]
    fn a_full_card_and_a_slow_session_tighten_the_settings() {
        let p = tuned(&rtx_4060(), &larp(), Some(&session(22.0, 15.0, 0.97, 98.0)));
        assert_eq!(get(&p, "texture_detail"), Some("1 level down"));
        assert_eq!(get(&p, "upscaler_mode"), Some("ultra performance"));
        assert_eq!(get(&p, "crowd_density"), None);
        assert!(p.iter().any(|x| x.why == "measuredVram"));
    }

    #[test]
    fn a_waiting_card_points_at_the_processor() {
        let p = tuned(&rtx_4060(), &larp(), Some(&session(22.0, 15.0, 0.5, 40.0)));
        assert_eq!(get(&p, "crowd_density"), Some("75%"));
        assert_eq!(get(&p, "traffic_density"), Some("75%"));
        assert_eq!(get(&p, "draw_scale"), Some("80%"));
        assert_eq!(get(&p, "upscaler_mode"), Some("performance"));
    }

    #[test]
    fn room_to_spare_raises_the_picture() {
        let p = tuned(&rtx_4060(), &larp(), Some(&session(60.0, 50.0, 0.6, 55.0)));
        assert_eq!(get(&p, "upscaler_mode"), Some("balanced"));
        let same = tuned(&rtx_4060(), &larp(), None);
        assert_eq!(get(&same, "upscaler_mode"), Some("performance"));
    }
}
