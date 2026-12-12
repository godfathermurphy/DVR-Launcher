use serde::{Deserialize, Serialize};

pub const KEPT: usize = 20;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionRecord {
    pub at: u64,
    pub b: Option<String>,
    pub os: String,
    pub osb: Option<String>,
    pub run: Option<String>,
    pub gpu: Option<String>,
    pub gvend: String,
    pub drv: Option<String>,
    pub vram: Option<u32>,
    pub ram: Option<u32>,
    pub cpu: Option<String>,
    pub cfg: LaunchCfg,
    pub fps: Option<FpsStats>,
    pub len: u64,
    pub exit: ExitKind,
    pub code: Option<i32>,
    pub signal: Option<i32>,
    pub starts: u32,
    pub mem: MemPeak,
    pub tel: Option<Telemetry>,
    pub diag: Option<Diag>,
}

impl SessionRecord {
    pub fn tidy(&mut self) {
        fn none_if_empty(value: &mut Option<String>) {
            if value.as_deref().is_some_and(|v| v.trim().is_empty()) {
                *value = None;
            }
        }
        for value in [
            &mut self.b,
            &mut self.osb,
            &mut self.run,
            &mut self.gpu,
            &mut self.drv,
            &mut self.cpu,
            &mut self.cfg.up,
            &mut self.cfg.preset,
            &mut self.cfg.msav,
        ] {
            none_if_empty(value);
        }
        if let Some(tel) = &mut self.tel {
            none_if_empty(&mut tel.rv);
        }
        if let Some(diag) = &mut self.diag {
            none_if_empty(&mut diag.agi);
        }
        if let Some(fps) = &mut self.fps {
            fps.t1 = fps.t1.min(self.len.max(fps.t0));
            fps.t0 = fps.t0.min(fps.t1);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LaunchCfg {
    pub rt: Option<bool>,
    pub up: Option<String>,
    pub fg: Option<bool>,
    pub preset: Option<String>,
    pub scale: Option<f64>,
    pub ss: Option<bool>,
    pub msav: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FpsStats {
    pub n: u32,
    pub t0: u64,
    pub t1: u64,
    pub avg: f64,
    pub med: f64,
    pub p5: f64,
    pub p1: f64,
    pub bands: Vec<u32>,
    pub iv: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExitKind {
    Ok,
    Crash,
    Stopped,
    Killed,
    #[default]
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemPeak {
    pub ram: Option<f64>,
    pub vram: Option<f64>,
    pub vlim: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Telemetry {
    pub rv: Option<String>,
    pub ttff: Option<f64>,
    pub shp: Option<f64>,
    pub pmade: Option<u32>,
    pub ploaded: Option<u32>,
    pub prej: Option<u32>,
    pub prefused: Option<u32>,
    pub mguard: Option<u32>,
    pub devrm: Option<u32>,
    pub dips: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Diag {
    pub kp: Option<Vec<String>>,
    pub fix: Option<Vec<String>>,
    pub agi: Option<String>,
    pub sw: Option<u32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProcessExit {
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

impl ProcessExit {
    pub(crate) fn of(status: &std::process::ExitStatus) -> Self {
        Self {
            code: status.code(),
            signal: crate::platform::exit_signal(status),
        }
    }
}

const ENDED_FROM_OUTSIDE: &[i32] = &[9, 15, 1, 2];

pub fn classify(
    exit: Option<ProcessExit>,
    stopped_by_player: bool,
    ended_by_launcher: bool,
    through_runner: bool,
) -> ExitKind {
    if stopped_by_player {
        return ExitKind::Stopped;
    }
    if ended_by_launcher {
        return ExitKind::Killed;
    }
    let Some(exit) = exit else {
        return ExitKind::Unknown;
    };
    if through_runner {
        return ExitKind::Unknown;
    }
    match (exit.code, exit.signal) {
        (Some(0), _) => ExitKind::Ok,
        (_, Some(signal)) if ENDED_FROM_OUTSIDE.contains(&signal) => ExitKind::Killed,
        (None, None) => ExitKind::Unknown,
        _ => ExitKind::Crash,
    }
}

pub fn build_id(built_from: Option<&str>, archive_sha256: Option<&str>) -> Option<String> {
    let hex = |s: &str, len: usize| {
        s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit()) && !s.is_empty()
    };
    if let Some(sha) = archive_sha256.map(str::trim).filter(|s| hex(s, 64)) {
        return Some(format!("zip:{}", sha.to_ascii_lowercase()));
    }
    let commit = built_from?.trim();
    hex(commit, 40).then(|| format!("git:{}", commit.to_ascii_lowercase()))
}

pub fn sha256_file(path: &std::path::Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut context = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        context.update(&buffer[..read]);
    }
    Ok(context
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn env<'a>(envs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    envs.iter()
        .rev()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.trim())
}

fn on(value: &str) -> bool {
    !matches!(value, "" | "0" | "false" | "off")
}

pub struct LaunchFacts<'a> {
    pub envs: &'a [(String, String)],
    pub args: &'a [String],
    pub native_menu: Option<&'a str>,
    pub metalfx: bool,
    pub preset: Option<&'a str>,
    pub memory_saver: Option<&'a str>,
}

fn dlss_mode(mode: Option<&str>) -> String {
    match mode.map(str::to_ascii_lowercase).as_deref() {
        Some("quality") => "dlss-q".into(),
        Some("balanced") => "dlss-b".into(),
        Some("performance") => "dlss-p".into(),
        Some("ultra_performance" | "ultraperformance" | "ultra-performance") => "dlss-up".into(),
        Some("dlaa") => "dlaa".into(),
        _ => "dlss".into(),
    }
}

#[derive(Debug, Default, PartialEq)]
struct NativePlay {
    series_s: bool,
    dlss: Option<bool>,
    mode: Option<String>,
    fg: Option<bool>,
}

fn native_play(args: &[String], menu: &[(String, String)]) -> NativePlay {
    let mut out = NativePlay::default();
    let mut sets: Vec<(String, String)> = Vec::new();
    let value = |i: usize, inline: Option<&str>| -> Option<String> {
        inline
            .map(str::to_owned)
            .or_else(|| args.get(i + 1).filter(|v| !v.starts_with("--")).cloned())
    };
    let mut i = 0;
    while i < args.len() {
        let (flag, inline) = args[i]
            .split_once('=')
            .filter(|(flag, _)| flag.starts_with("--"))
            .map_or((args[i].as_str(), None), |(flag, v)| (flag, Some(v)));
        let skip = usize::from(inline.is_none());
        match flag {
            "--series-s" => out.series_s = true,
            "--console" => {
                out.series_s = value(i, inline).as_deref() == Some("series-s");
                i += skip;
            }
            "--dlss" => {
                let mode = value(i, inline);
                out.dlss = mode.as_deref().map(|m| m != "off");
                out.mode = mode.filter(|m| m != "off");
                i += skip;
            }
            "--framegen" => {
                out.fg = value(i, inline).map(|n| !matches!(n.as_str(), "0" | "off"));
                i += skip;
            }
            "--set" => {
                if let Some((k, v)) = value(i, inline)
                    .as_deref()
                    .and_then(|kv| kv.split_once('='))
                {
                    sets.push((k.trim().to_owned(), v.trim().to_owned()));
                }
                i += skip;
            }
            _ => {}
        }
        i += 1;
    }
    let saved = |k: &str| {
        menu.iter()
            .rev()
            .find(|(n, _)| n == k)
            .map(|(_, v)| v.as_str())
    };
    if let Some(console) = saved("VICTORY_MENU_CONSOLE") {
        out.series_s = console == "series-s";
    }
    if let Some(mode) = saved("VICTORY_MENU_DLSS").filter(|m| !m.is_empty()) {
        out.dlss = Some(mode != "off");
        out.mode = (mode != "off").then(|| mode.to_owned());
    }
    if let Some(n) = saved("VICTORY_MENU_FRAMEGEN") {
        out.fg = Some(n.parse::<u32>().is_ok_and(|n| (1..=6).contains(&n)));
    }
    let plain = menu.iter().filter(|(k, _)| !k.starts_with("VICTORY_MENU_"));
    for (k, v) in plain.chain(sets.iter()) {
        match k.as_str() {
            "VICTORY_DLSS" => out.dlss = Some(on(v)),
            "VICTORY_DLSS_MODE" if !v.is_empty() => out.mode = Some(v.clone()),
            "VICTORY_FRAMEGEN" | "VICTORY_FSR_FRAMEGEN" => out.fg = Some(on(v)),
            "VICTORY_FRAMEGEN_X" if v == "0" => out.fg = Some(false),
            _ => {}
        }
    }
    out
}

pub fn launch_cfg(facts: &LaunchFacts) -> LaunchCfg {
    let envs = facts.envs;
    let rt = Some(env(envs, "VICTORY_BVH_BUILDER").is_some_and(on));
    let menu: Option<Vec<(String, String)>> = facts.native_menu.map(|text| {
        text.lines()
            .filter_map(|line| line.trim().split_once('='))
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .collect()
    });
    let scale = env(envs, "VICTORY_RENDER_SCALE")
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0);
    if facts.native_menu.is_some() || facts.args.first().is_some_and(|a| a == "play") {
        let native = native_play(facts.args, menu.as_deref().unwrap_or(&[]));
        let up = match native.dlss {
            Some(true) if facts.metalfx => Some("metalfx".to_string()),
            Some(true) => Some(dlss_mode(native.mode.as_deref())),
            _ if env(envs, "VICTORY_FSR_DLL").is_some() => Some("fsr".to_string()),
            _ => None,
        };
        return LaunchCfg {
            rt,
            up,
            fg: native.fg,
            preset: facts.preset.map(str::to_owned),
            scale,
            ss: Some(native.series_s),
            msav: facts.memory_saver.map(str::to_owned),
        };
    }
    let source = menu.as_deref().unwrap_or(envs);
    let dlss = env(source, "VICTORY_DLSS").is_some_and(on);
    let up = if dlss && facts.metalfx {
        Some("metalfx".to_string())
    } else if dlss {
        Some(dlss_mode(env(source, "VICTORY_DLSS_MODE")))
    } else if env(envs, "VICTORY_FSR_DLL").is_some() {
        Some("fsr".to_string())
    } else {
        None
    };
    let fg = Some(env(source, "VICTORY_FRAMEGEN").is_some_and(on));
    let console = facts
        .args
        .iter()
        .position(|a| a == "--console")
        .and_then(|i| facts.args.get(i + 1))
        .map(String::as_str)
        .or_else(|| facts.args.iter().find_map(|a| a.strip_prefix("--console=")));
    let ss = console.map(|c| c == "series-s");
    LaunchCfg {
        rt,
        up,
        fg,
        preset: facts.preset.map(str::to_owned),
        scale,
        ss,
        msav: facts.memory_saver.map(str::to_owned),
    }
}

pub fn gb(bytes: u64) -> f64 {
    (bytes as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0
}

pub fn vram_limit(peak_gb: Option<f64>, card_gb: Option<f64>) -> Option<bool> {
    let (peak, card) = (peak_gb?, card_gb.filter(|c| *c > 0.0)?);
    Some(peak >= card * 0.95)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exit(code: Option<i32>, signal: Option<i32>) -> Option<ProcessExit> {
        Some(ProcessExit { code, signal })
    }

    #[test]
    fn exits_are_classified_with_the_players_stop_first() {
        assert_eq!(
            classify(exit(Some(0), None), false, false, false),
            ExitKind::Ok
        );
        assert_eq!(
            classify(exit(Some(1), None), false, false, false),
            ExitKind::Crash
        );
        assert_eq!(
            classify(exit(Some(-1073741819), None), false, false, false),
            ExitKind::Crash
        );
        assert_eq!(
            classify(exit(None, Some(11)), false, false, false),
            ExitKind::Crash
        );
        assert_eq!(
            classify(exit(None, Some(9)), false, false, false),
            ExitKind::Killed
        );
        assert_eq!(
            classify(exit(Some(1), None), true, false, false),
            ExitKind::Stopped
        );
        assert_eq!(
            classify(exit(Some(1), None), true, true, true),
            ExitKind::Stopped
        );
        assert_eq!(
            classify(exit(Some(1), None), false, true, false),
            ExitKind::Killed
        );
        assert_eq!(classify(None, false, false, false), ExitKind::Unknown);
        assert_eq!(
            classify(exit(Some(0), None), false, false, true),
            ExitKind::Unknown
        );
        assert_eq!(
            classify(exit(None, None), false, false, false),
            ExitKind::Unknown
        );
    }

    #[test]
    fn build_ids_are_a_commit_or_the_archives_hash() {
        let commit = "3F9C2E1A".repeat(5);
        assert_eq!(
            build_id(Some(&format!("{commit}\n")), None),
            Some(format!("git:{}", commit.to_ascii_lowercase()))
        );
        assert_eq!(build_id(Some("source"), None), None);
        assert_eq!(build_id(Some("zip"), None), None);
        assert_eq!(build_id(Some("abc123"), None), None);
        assert_eq!(build_id(None, None), None);
        let sha = "ab".repeat(32);
        assert_eq!(
            build_id(Some("zip"), Some(&sha)),
            Some(format!("zip:{sha}"))
        );
        assert_eq!(build_id(Some("source"), Some("not hex")), None);
    }

    #[test]
    fn a_files_sha256_is_its_digest() {
        let dir = std::env::temp_dir().join(format!("vil-sha-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("build.zip");
        std::fs::write(&file, b"abc").unwrap();
        assert_eq!(
            sha256_file(&file).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let big = vec![7u8; 200_000];
        std::fs::write(&file, &big).unwrap();
        let expected: String = ring::digest::digest(&ring::digest::SHA256, &big)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(sha256_file(&file).unwrap(), expected);
        std::fs::remove_dir_all(dir).unwrap();
        assert!(sha256_file(std::path::Path::new("/no/such/file.zip")).is_err());
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn the_launch_configuration_is_read_from_what_was_set() {
        let envs = pairs(&[
            ("VICTORY_BVH_BUILDER", "1"),
            ("VICTORY_DLSS", "1"),
            ("VICTORY_DLSS_MODE", "quality"),
            ("VICTORY_FRAMEGEN", "1"),
            ("VICTORY_RENDER_SCALE", "0.75"),
        ]);
        let args: Vec<String> = ["run", "x", "--console", "series-s"]
            .map(String::from)
            .to_vec();
        let cfg = launch_cfg(&LaunchFacts {
            envs: &envs,
            args: &args,
            native_menu: None,
            metalfx: false,
            preset: Some("Balanced"),
            memory_saver: Some("light"),
        });
        assert_eq!(
            cfg,
            LaunchCfg {
                rt: Some(true),
                up: Some("dlss-q".into()),
                fg: Some(true),
                preset: Some("Balanced".into()),
                scale: Some(0.75),
                ss: Some(true),
                msav: Some("light".into()),
            }
        );
        let none = launch_cfg(&LaunchFacts {
            envs: &[],
            args: &["--console=series-x".to_string()],
            native_menu: None,
            metalfx: false,
            preset: None,
            memory_saver: None,
        });
        assert_eq!(none.rt, Some(false));
        assert_eq!(none.fg, Some(false));
        assert_eq!(none.up, None);
        assert_eq!(none.ss, Some(false));
        assert_eq!(none.scale, None);
        let fsr = pairs(&[
            ("VICTORY_FSR_DLL", "C:/fsr.dll"),
            ("VICTORY_BVH_BUILDER", "0"),
        ]);
        let cfg = launch_cfg(&LaunchFacts {
            envs: &fsr,
            args: &[],
            native_menu: None,
            metalfx: false,
            preset: None,
            memory_saver: None,
        });
        assert_eq!(
            (cfg.up.as_deref(), cfg.rt, cfg.ss),
            (Some("fsr"), Some(false), None)
        );
        let mac = pairs(&[("VICTORY_DLSS", "1")]);
        let cfg = launch_cfg(&LaunchFacts {
            envs: &mac,
            args: &[],
            native_menu: None,
            metalfx: true,
            preset: None,
            memory_saver: None,
        });
        assert_eq!(cfg.up.as_deref(), Some("metalfx"));
        let cfg = launch_cfg(&LaunchFacts {
            envs: &[],
            args: &[],
            native_menu: Some(
                "VICTORY_DLSS=1\nVICTORY_DLSS_MODE=performance\nVICTORY_FRAMEGEN=1\n",
            ),
            metalfx: false,
            preset: None,
            memory_saver: None,
        });
        assert_eq!((cfg.up.as_deref(), cfg.fg), (Some("dlss-p"), Some(true)));
    }

    #[test]
    fn a_native_play_session_records_its_options_the_menu_and_set() {
        let args: Vec<String> = [
            "play",
            "G:/GTA6/game_scarlett_master.exe",
            "--set",
            "VICTORY_FULLSCREEN=1",
            "--series-s",
            "--dlss",
            "performance",
            "--framegen",
            "3",
            "--fg-type",
            "dlss",
            "--set",
            "VICTORY_NATIVE_1440P=1",
            "--set",
            "VICTORY_DLSS_MODE=performance",
        ]
        .map(String::from)
        .to_vec();
        let facts = |menu: Option<&str>, args: &[String]| {
            launch_cfg(&LaunchFacts {
                envs: &[],
                args,
                native_menu: menu,
                metalfx: false,
                preset: Some("custom"),
                memory_saver: Some("normal"),
            })
        };
        let cfg = facts(Some(""), &args);
        assert_eq!(
            (cfg.up.as_deref(), cfg.fg, cfg.ss),
            (Some("dlss-p"), Some(true), Some(true))
        );
        let menu =
            "VICTORY_MENU_CONSOLE=series-x\nVICTORY_MENU_DLSS=quality\nVICTORY_MENU_FRAMEGEN=0\n";
        let cfg = facts(Some(menu), &args);
        assert_eq!(
            (cfg.up.as_deref(), cfg.fg, cfg.ss),
            (Some("dlss-p"), Some(false), Some(false))
        );
        let cfg = facts(Some("VICTORY_MENU_DLSS=off\n"), &args[..2]);
        assert_eq!((cfg.up, cfg.fg), (None, None));
        let cfg = facts(None, &args[..2]);
        assert_eq!((cfg.up, cfg.fg, cfg.ss), (None, None, Some(false)));
        let inline: Vec<String> = [
            "play",
            "x",
            "--dlss=dlaa",
            "--framegen=2",
            "--set=VICTORY_FRAMEGEN=0",
        ]
        .map(String::from)
        .to_vec();
        let cfg = facts(None, &inline);
        assert_eq!((cfg.up.as_deref(), cfg.fg), (Some("dlaa"), Some(false)));
    }

    #[test]
    fn memory_is_in_gigabytes_and_the_limit_is_95_percent_of_the_card() {
        assert_eq!(gb(11 * 1024 * 1024 * 1024 + 400 * 1024 * 1024), 11.4);
        assert_eq!(vram_limit(Some(11.5), Some(12.0)), Some(true));
        assert_eq!(vram_limit(Some(11.3), Some(12.0)), Some(false));
        assert_eq!(vram_limit(None, Some(12.0)), None);
        assert_eq!(vram_limit(Some(3.0), None), None);
        assert_eq!(vram_limit(Some(3.0), Some(0.0)), None);
    }

    #[test]
    fn tidy_records_have_no_empty_texts_and_no_reading_after_the_end() {
        let mut record = SessionRecord {
            gpu: Some(" ".into()),
            cpu: Some("CPU".into()),
            cfg: LaunchCfg {
                preset: Some(String::new()),
                ..Default::default()
            },
            tel: Some(Telemetry {
                rv: Some(String::new()),
                ..Default::default()
            }),
            len: 300,
            fps: Some(FpsStats {
                t0: 130,
                t1: 302,
                ..Default::default()
            }),
            ..Default::default()
        };
        record.tidy();
        assert_eq!((record.gpu, record.cpu.as_deref()), (None, Some("CPU")));
        assert_eq!(record.cfg.preset, None);
        assert_eq!(record.tel.unwrap().rv, None);
        let fps = record.fps.unwrap();
        assert_eq!((fps.t0, fps.t1), (130, 300));
    }

    #[test]
    fn records_serialize_with_the_benchmark_keys() {
        let record = SessionRecord {
            exit: ExitKind::Stopped,
            ..Default::default()
        };
        let json = serde_json::to_value(&record).unwrap();
        for key in [
            "b", "os", "osb", "run", "gpu", "gvend", "drv", "vram", "ram", "cpu", "cfg", "fps",
            "len", "exit", "mem", "tel", "diag",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
        assert_eq!(json["exit"], "stopped");
        let back: SessionRecord = serde_json::from_str(r#"{"exit":"ok","len":5}"#).unwrap();
        assert_eq!((back.exit, back.len, back.fps), (ExitKind::Ok, 5, None));
    }
}
