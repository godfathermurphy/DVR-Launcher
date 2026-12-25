use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) const VERSION: &str = "0.7.3";
const PACKAGE: &str = "virage-v0.7.3-win-x64";
const URL: &str =
    "https://github.com/VIrage-bench/VIrage/releases/download/v0.7.3/virage-v0.7.3-win-x64.zip";
const SHA256: &str = "157326c0b9a89ea5d6f0e2a7c1322a75779559e3c521ba218e2f1e714ef6be3d";
const SIZE: u64 = 6_748_613;
const MAX_UNPACKED: u64 = 200 << 20;
const NEEDED: &[&str] = &["virage.exe", "tools/virage.dll", "manifest.json"];
const RECORD: &str = "dvr.json";
const REPORT: &str = "run.json";
const MAX_VARIANTS: usize = 3;
const POLL: Duration = Duration::from_millis(250);
const STARTS: usize = 3;
pub(crate) const CURRENT: &str = "current";
const PS5_PRO: &str = "ps5-pro";

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Track {
    pub id: &'static str,
    #[serde(skip)]
    zone: bool,
    pub minutes: u32,
}

const fn track(id: &'static str, zone: bool, minutes: u32) -> Track {
    Track { id, zone, minutes }
}

pub(crate) const TRACKS: &[Track] = &[
    track("virage-reference", false, 11),
    track("atlantic", false, 6),
    track("atlantic-day-night", false, 12),
    track("abismo-key-road", true, 2),
    track("vice-city-downtown-1", true, 2),
    track("atlantic-coast", true, 2),
    track("port-gellhorn-road", true, 2),
    track("jason-house", true, 2),
    track("fast-drive", true, 4),
    track("emerald-spring", true, 2),
];

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Variant {
    pub resolution: String,
    pub profile: String,
    pub upscaler: String,
    pub upscaler_mode: String,
    pub texture_detail: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Request {
    pub track: String,
    pub repeats: u8,
    pub warmup: bool,
    pub uncapped: bool,
    #[serde(default)]
    pub variants: Vec<Variant>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Choices {
    pub resolution: Vec<String>,
    pub profile: Vec<String>,
    pub upscaler: Vec<String>,
    pub upscaler_mode: Vec<String>,
    pub texture_detail: Vec<String>,
}

pub(crate) fn choices(defs: &[crate::larp_schema::Def]) -> Choices {
    let of = |key: &str| {
        defs.iter()
            .find(|d| d.key == key)
            .map(|d| d.choices.clone())
            .unwrap_or_default()
    };
    let mut profile = vec!["series-s".to_owned(), "series-x".to_owned()];
    if of("picture_preset").iter().any(|choice| choice == PS5_PRO) {
        profile.push(PS5_PRO.to_owned());
    }
    Choices {
        resolution: of("resolution"),
        profile,
        upscaler: of("upscaler"),
        upscaler_mode: of("upscaler_mode"),
        texture_detail: of("texture_detail"),
    }
}

pub(crate) fn check(request: &Request, choices: &Choices) -> Result<(), String> {
    let offered = |value: &str, list: &[String]| {
        value == CURRENT
            || value == crate::larp_settings::DEFAULT
            || list.iter().any(|c| c == value)
    };
    let known = TRACKS.iter().any(|t| t.id == request.track);
    let series = matches!(request.repeats, 1 | 3 | 5) && request.variants.len() <= MAX_VARIANTS;
    let values = request.variants.iter().all(|v| {
        (v.profile == CURRENT || choices.profile.contains(&v.profile))
            && offered(&v.resolution, &choices.resolution)
            && offered(&v.upscaler, &choices.upscaler)
            && offered(&v.upscaler_mode, &choices.upscaler_mode)
            && offered(&v.texture_detail, &choices.texture_detail)
    });
    if known && series && values {
        Ok(())
    } else {
        Err(msg_str!(
            "This benchmark cannot be run: one of its choices is not offered by this port."
        )
        .into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Step {
    pub variant: usize,
    pub repeat: u8,
}

pub(crate) fn plan(request: &Request) -> Vec<Step> {
    (0..=request.variants.len())
        .flat_map(|variant| {
            (u8::from(!request.warmup)..=request.repeats)
                .map(move |repeat| Step { variant, repeat })
        })
        .collect()
}

pub(crate) fn root() -> PathBuf {
    crate::launcher::workspace().join("benchmark")
}

fn package_in(root: &Path) -> PathBuf {
    root.join("tool").join(PACKAGE)
}

fn runs_in(root: &Path) -> PathBuf {
    root.join("runs")
}

fn whole(package: &Path) -> bool {
    NEEDED.iter().all(|name| package.join(name).is_file())
}

pub(crate) fn installed() -> bool {
    whole(&package_in(&root()))
}

pub(crate) fn install(root: &Path, watch: &dyn Fn(u64) -> bool) -> Result<PathBuf, String> {
    let package = package_in(root);
    if whole(&package) {
        return Ok(package);
    }
    let bytes = crate::dvr_kits::fetch(URL, SIZE, watch)?;
    let got = crate::diagnose::sha256(&bytes);
    if got != SHA256 {
        return Err(format!(
            "the benchmark tool's download is not the expected one (SHA-256 {got}): nothing was kept"
        ));
    }
    let tool = root.join("tool");
    fs::create_dir_all(&tool).map_err(|e| e.to_string())?;
    let staging = tool.join(format!(".{PACKAGE}-{}", crate::online::random_hex(4)));
    let placed = unpack(&bytes, &staging).and_then(|()| {
        let fresh = staging.join(PACKAGE);
        if !whole(&fresh) {
            return Err("the benchmark tool's download is not complete".into());
        }
        if package.exists() {
            fs::remove_dir_all(&package).map_err(|e| e.to_string())?;
        }
        fs::rename(&fresh, &package).map_err(|e| e.to_string())
    });
    let _ = fs::remove_dir_all(&staging);
    placed.map(|()| package)
}

fn unpack(bytes: &[u8], to: &Path) -> Result<(), String> {
    use std::io::Read;
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("the download is not a readable archive ({e})"))?;
    let mut left = MAX_UNPACKED;
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(|e| e.to_string())?;
        let Some(name) = entry.enclosed_name() else {
            return Err("the download has a file outside its own folder".into());
        };
        let path = to.join(name);
        if entry.is_dir() {
            fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let mut file = fs::File::create(&path).map_err(|e| e.to_string())?;
        let written =
            std::io::copy(&mut entry.take(left + 1), &mut file).map_err(|e| e.to_string())?;
        left = left
            .checked_sub(written)
            .ok_or("the download is larger than expected")?;
    }
    Ok(())
}

pub(crate) struct Port<'a> {
    pub play: &'a Command,
    pub prefix: &'static str,
    pub native: bool,
    pub game: &'a Path,
    pub cache: &'a Path,
    pub settings: &'a str,
    pub version: Option<String>,
    pub repo: &'a str,
}

fn var_of(prefix: &str, key: &str) -> String {
    format!("{prefix}{}", key.to_ascii_uppercase())
}

fn changes(variant: Option<&Variant>, uncapped: bool) -> Vec<(&'static str, String)> {
    let mut changes = vec![("frame_generation", "off".to_owned())];
    if uncapped {
        changes.push(("frame_rate", "unlimited".to_owned()));
    }
    let Some(v) = variant else {
        return changes;
    };
    if v.profile != CURRENT {
        let preset = if v.profile == PS5_PRO {
            PS5_PRO
        } else {
            crate::larp_settings::DEFAULT
        };
        changes.push(("picture_preset", preset.to_owned()));
    }
    for (key, value) in [
        ("resolution", &v.resolution),
        ("upscaler", &v.upscaler),
        ("upscaler_mode", &v.upscaler_mode),
        ("texture_detail", &v.texture_detail),
    ] {
        if value != CURRENT {
            changes.push((key, value.clone()));
        }
    }
    changes
}

fn edited(text: &str, changes: &[(&'static str, String)], pro: bool) -> String {
    changes
        .iter()
        .filter(|(key, _)| pro || *key != "picture_preset")
        .fold(text.to_owned(), |text, (key, value)| {
            crate::larp_settings::set(&text, key, value, crate::larp_settings::Section::Picture)
        })
}

fn env_of(command: &Command, name: &str) -> Option<String> {
    command
        .get_envs()
        .find(|(key, _)| key.eq_ignore_ascii_case(OsStr::new(name)))
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned())
}

fn run_args(play: &Command) -> Vec<String> {
    let args: Vec<String> = play
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let from = args
        .iter()
        .position(|arg| arg == "--execute")
        .map_or(args.len(), |at| at + 1);
    args[from..]
        .iter()
        .take_while(|arg| *arg != "--")
        .cloned()
        .collect()
}

fn with_console(mut args: Vec<String>, variant: Option<&Variant>) -> Vec<String> {
    let Some(profile) = variant
        .map(|v| v.profile.as_str())
        .filter(|p| *p != CURRENT)
    else {
        return args;
    };
    let console = if profile == PS5_PRO {
        "series-x"
    } else {
        profile
    };
    match args.iter().position(|arg| arg == "--console") {
        Some(at) if at + 1 < args.len() => args[at + 1] = console.to_owned(),
        _ => args
            .splice(0..0, ["--console".to_owned(), console.to_owned()])
            .for_each(drop),
    }
    args
}

const SHOWN: &[&str] = &[
    "resolution",
    "picture_preset",
    "upscaler",
    "upscaler_mode",
    "texture_detail",
    "frame_rate",
    "reflex",
    "hdr",
];

fn snapshot(
    runner: &Command,
    prefix: &str,
    ini: &str,
    args: &[String],
) -> BTreeMap<String, String> {
    let mut found: BTreeMap<String, String> = SHOWN
        .iter()
        .map(|key| {
            let value = env_of(runner, &var_of(prefix, key))
                .map(|value| {
                    if *key == "frame_rate" && value == "1000" {
                        "unlimited".to_owned()
                    } else {
                        value
                    }
                })
                .unwrap_or_else(|| crate::larp_settings::current(ini, key));
            ((*key).to_owned(), value)
        })
        .collect();
    let console = args
        .iter()
        .position(|arg| arg == "--console")
        .and_then(|at| args.get(at + 1))
        .cloned()
        .unwrap_or_else(|| "series-x".into());
    let preset = found.remove("picture_preset");
    let profile = if preset.as_deref() == Some(PS5_PRO) && console == "series-x" {
        PS5_PRO.to_owned()
    } else {
        console
    };
    found.insert("profile".into(), profile);
    found
}

pub(crate) struct Prepared {
    pub command: Command,
    pub settings: BTreeMap<String, String>,
}

pub(crate) fn prepare(
    package: &Path,
    port: &Port<'_>,
    track: &str,
    variant: Option<&Variant>,
    uncapped: bool,
    scratch: &Path,
    run: &Path,
) -> Result<Prepared, String> {
    let track = TRACKS
        .iter()
        .find(|t| t.id == track)
        .ok_or("unknown benchmark track")?;
    let mut file = package.join("tracks");
    if track.zone {
        file.push("zones");
    }
    file.push(format!("{}.toml", track.id));
    if !file.is_file() {
        return Err(format!(
            "the benchmark track is missing: {}",
            file.display()
        ));
    }
    let changes = changes(variant, uncapped);
    let ini = edited(port.settings, &changes, port.native);
    let ini_file = scratch.join(crate::larp_settings::FILE);
    let title = ini_file.parent().unwrap_or(scratch).to_path_buf();
    fs::create_dir_all(&title).map_err(|e| e.to_string())?;
    fs::write(&ini_file, &ini).map_err(|e| e.to_string())?;

    let mut command = Command::new(package.join("virage.exe"));
    command.current_dir(package).stdin(Stdio::null());
    for (name, value) in port.play.get_envs() {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    for (key, value) in &changes {
        let name = var_of(port.prefix, key);
        command.env_remove(&name);
        let by_name = port.native || *key == "resolution";
        if by_name && value != crate::larp_settings::DEFAULT {
            let value = if *key == "frame_rate" && value == "unlimited" {
                "1000"
            } else {
                value
            };
            command.env(&name, value);
        }
    }
    for (key, value) in [("MFG_UNLOCKER", "0"), ("LUA", "0"), ("NO_MODS", "1")] {
        command.env(format!("{}{key}", port.prefix), value);
    }
    for name in [
        "LEONIDA_BENCHMARK_DLL",
        "BENCHMARK_BOOT_FALLBACK",
        "VIRAGE_SCOUT",
    ] {
        command.env_remove(name);
    }
    let args = with_console(run_args(port.play), variant);
    let settings = snapshot(&command, port.prefix, &ini, &args);
    command
        .arg("--track")
        .arg(&file)
        .arg("--executable")
        .arg(port.play.get_program())
        .arg("--game")
        .arg(port.game)
        .arg("--title-settings")
        .arg(&title)
        .arg("--runs")
        .arg(run)
        .arg("--cache")
        .arg(port.cache)
        .args(["--env-prefix", port.prefix, "--load-dlls-env"]);
    if port.native {
        command.args(["LEONIDA_BENCHMARK_DLL", "--no-inject"]);
    } else {
        command.arg(format!("{}LOAD_DLLS", port.prefix));
    }
    command.args(["--startup-timeout", "900"]);
    command.args(args.iter().map(|arg| format!("--arg={arg}")));
    Ok(Prepared { command, settings })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Record {
    pub batch: String,
    pub repo: String,
    pub track: String,
    pub variant: usize,
    pub repeat: u8,
    pub warmup: bool,
    pub started: u64,
    #[serde(default)]
    pub secs: Option<u64>,
    pub status: String,
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
    #[serde(default)]
    pub port: Option<String>,
    pub virage: String,
    #[serde(default)]
    pub card: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Numbers {
    pub fps: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Pass {
    pub name: String,
    pub status: String,
    pub numbers: Option<Numbers>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Entry {
    pub id: String,
    #[serde(flatten)]
    pub record: Record,
    pub track_hash: Option<String>,
    pub numbers: Option<Numbers>,
    pub passes: Vec<Pass>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Overview {
    pub ready: bool,
    pub version: &'static str,
    pub mb: u32,
    pub active: bool,
    pub tracks: &'static [Track],
    pub choices: Choices,
    pub now: BTreeMap<String, String>,
    pub runs: Vec<Entry>,
}

static RUNNING: Mutex<Option<String>> = Mutex::new(None);

pub(crate) fn numbers(summary: &Value) -> Option<Numbers> {
    let get = |key: &str| {
        summary
            .get(key)
            .and_then(Value::as_f64)
            .filter(|n| *n > 0.0)
    };
    Some(Numbers {
        fps: get("fps_mean")?,
        p95_ms: get("frametime_p95_ms")?,
        p99_ms: get("frametime_p99_ms")?,
    })
}

fn report(run: &Path) -> Option<(PathBuf, Value)> {
    fs::read_dir(run).ok()?.flatten().find_map(|entry| {
        let dir = entry.path();
        let text = fs::read_to_string(dir.join(REPORT)).ok()?;
        Some((dir, serde_json::from_str(&text).ok()?))
    })
}

fn passes(report: &Value) -> Vec<Pass> {
    let Some(list) = report.get("passes").and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .map(|pass| {
            let text = |key: &str| pass.get(key).and_then(Value::as_str).unwrap_or_default();
            let part = Path::new(text("part"))
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .filter(|stem| !stem.is_empty());
            Pass {
                name: part.unwrap_or_else(|| text("name").to_owned()),
                status: text("status").to_owned(),
                numbers: pass.get("summary").and_then(numbers),
            }
        })
        .collect()
}

pub(crate) fn entries(root: &Path, repo: &str) -> Vec<Entry> {
    let running = RUNNING.lock().unwrap().clone();
    let mut found: Vec<Entry> = fs::read_dir(runs_in(root))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let dir = entry.path();
            let id = dir.file_name()?.to_str()?.to_owned();
            let text = fs::read_to_string(dir.join(RECORD)).ok()?;
            let mut record: Record = serde_json::from_str(&text).ok()?;
            if !record.repo.eq_ignore_ascii_case(repo) {
                return None;
            }
            if record.status == "running" && running.as_deref() != Some(id.as_str()) {
                record.status = "interrupted".into();
            }
            let report = report(&dir).map(|(_, report)| report);
            Some(Entry {
                id,
                record,
                track_hash: report
                    .as_ref()
                    .and_then(|r| r.pointer("/track/sha256"))
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                numbers: report
                    .as_ref()
                    .and_then(|r| r.get("summary"))
                    .and_then(numbers),
                passes: report.as_ref().map(passes).unwrap_or_default(),
            })
        })
        .collect();
    found.sort_by(|a, b| (b.record.started, &b.id).cmp(&(a.record.started, &a.id)));
    found
}

pub(crate) fn remove(root: &Path, id: &str) -> Result<(), String> {
    let plain = !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    let dir = runs_in(root).join(id);
    if !plain || !dir.join(RECORD).is_file() {
        return Err(msg_str!("That benchmark result is not on this PC any more.").into());
    }
    if RUNNING.lock().unwrap().as_deref() == Some(id) {
        return Err(msg_str!("Wait for the current job to finish.").into());
    }
    fs::remove_dir_all(&dir).map_err(|e| msg!("Could not delete the benchmark result: {e}"))
}

pub(crate) fn save_picture(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let png = path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        && bytes.starts_with(b"\x89PNG\r\n\x1a\n");
    if !png {
        return Err(msg_str!("Only a PNG picture can be saved here.").into());
    }
    fs::write(path, bytes).map_err(|e| msg!("Could not save the picture: {e}"))
}

fn write_record(dir: &Path, record: &Record) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(record).map_err(|e| e.to_string())?;
    crate::online::write_atomic(&dir.join(RECORD), &text).map_err(|e| e.to_string())
}

pub(crate) fn card_in(log: &str) -> Option<String> {
    log.lines().find_map(|line| {
        let rest = line.strip_prefix("gpu  ")?;
        let name = rest.split(" (vendor ").next()?.trim();
        (rest.contains(" (vendor ") && !name.is_empty() && name.len() <= 80)
            .then(|| name.to_owned())
    })
}

pub(crate) struct Runner<'a> {
    pub root: &'a Path,
    pub package: &'a Path,
    pub port: &'a Port<'a>,
    pub request: &'a Request,
    pub stopped: &'a dyn Fn() -> bool,
    pub on_step: &'a dyn Fn(usize, usize, Step),
    pub say: &'a dyn Fn(String),
}

impl Runner<'_> {
    pub(crate) fn run(&self) -> Result<(), String> {
        let batch = crate::online::random_hex(6);
        let scratch = self.root.join("scratch").join(&batch);
        let done = self.steps(&batch, &scratch);
        *RUNNING.lock().unwrap() = None;
        let _ = fs::remove_dir_all(&scratch);
        done
    }

    fn steps(&self, batch: &str, scratch: &Path) -> Result<(), String> {
        let plan = plan(self.request);
        for (at, step) in plan.iter().enumerate() {
            if (self.stopped)() {
                return Err(crate::dvr_kits::STOPPED.into());
            }
            (self.on_step)(at + 1, plan.len(), *step);
            self.step(batch, scratch, *step)?;
        }
        Ok(())
    }

    fn step(&self, batch: &str, scratch: &Path, step: Step) -> Result<(), String> {
        for start in 1..=STARTS {
            if self.start(batch, scratch, step, start == STARTS)? {
                break;
            }
            (self.say)(format!(
                "The game closed before the measured flight began: the benchmark tool can start before the world has loaded. Starting this run again ({} of {STARTS}).",
                start + 1
            ));
        }
        Ok(())
    }

    fn start(&self, batch: &str, scratch: &Path, step: Step, last: bool) -> Result<bool, String> {
        let started = crate::online::now();
        let id = format!("{started}-{}", crate::online::random_hex(4));
        let dir = runs_in(self.root).join(&id);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let variant = step
            .variant
            .checked_sub(1)
            .and_then(|at| self.request.variants.get(at));
        let prepared = prepare(
            self.package,
            self.port,
            &self.request.track,
            variant,
            self.request.uncapped,
            &scratch.join(step.variant.to_string()),
            &dir,
        )?;
        let mut record = Record {
            batch: batch.to_owned(),
            repo: self.port.repo.to_owned(),
            track: self.request.track.clone(),
            variant: step.variant,
            repeat: step.repeat,
            warmup: step.repeat == 0,
            started,
            secs: None,
            status: "running".into(),
            code: None,
            reason: None,
            settings: prepared.settings,
            port: self.port.version.clone(),
            virage: VERSION.into(),
            card: None,
        };
        write_record(&dir, &record)?;
        *RUNNING.lock().unwrap() = Some(id);
        let ended = watch(prepared.command, &dir, self.stopped);
        *RUNNING.lock().unwrap() = None;
        record.secs = Some(crate::online::now().saturating_sub(started));
        let found = report(&dir);
        let too_early = ended == Ended::Closed
            && found
                .as_ref()
                .is_some_and(|(_, report)| closed_before_the_flight(report));
        if too_early && !last {
            let _ = fs::remove_dir_all(&dir);
            return Ok(false);
        }
        if let Some((run, _)) = &found {
            record.card = fs::read_to_string(run.join("victory.log"))
                .ok()
                .as_deref()
                .and_then(card_in);
        }
        let failed = judge(&mut record, &ended, found.as_ref().map(|(_, r)| r));
        if let Some((run, _)) = &found {
            tidy(run);
        }
        write_record(&dir, &record)?;
        if ended == Ended::Stopped {
            return Err(crate::dvr_kits::STOPPED.into());
        }
        match failed {
            Some(why) => {
                (self.say)(format!("Benchmark run failed: {why}"));
                Err(why)
            }
            None => Ok(true),
        }
    }
}

fn closed_before_the_flight(report: &Value) -> bool {
    let flew = report
        .get("passes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|pass| pass.get("events")?.as_array())
        .flatten()
        .any(|event| event.get("name").and_then(Value::as_str) == Some("flight"));
    report.pointer("/failure/code").and_then(Value::as_str) == Some("game_exited") && !flew
}

fn judge(record: &mut Record, ended: &Ended, report: Option<&Value>) -> Option<String> {
    let text = |path: &str| {
        report
            .and_then(|r| r.pointer(path))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    record.reason = text("/reason");
    record.code = text("/failure/code");
    match ended {
        Ended::Stopped => {
            record.status = "cancelled".into();
            None
        }
        Ended::NotStarted(why) => {
            record.status = "failed".into();
            record.reason = Some(why.clone());
            Some(why.clone())
        }
        Ended::Closed => match text("/status").as_deref() {
            Some(kept @ ("complete" | "contaminated")) => {
                record.status = kept.to_owned();
                None
            }
            Some("cancelled") => {
                record.status = "cancelled".into();
                None
            }
            _ => {
                record.status = "failed".into();
                let why = record.reason.clone().unwrap_or_else(|| {
                    "the benchmark tool left no result; its own words are in runner-errors.log"
                        .to_owned()
                });
                record.reason = Some(why.clone());
                Some(why)
            }
        },
    }
}

fn tidy(run: &Path) {
    let _ = fs::remove_dir_all(run.join("data"));
    let _ = fs::remove_dir_all(run.join("metrics"));
    for name in ["virage.dll", "presents.csv"] {
        let _ = fs::remove_file(run.join(name));
    }
}

#[derive(Debug, PartialEq)]
enum Ended {
    Closed,
    Stopped,
    NotStarted(String),
}

fn watch(mut command: Command, dir: &Path, stopped: &dyn Fn() -> bool) -> Ended {
    let log = |name: &str| fs::File::create(dir.join(name)).map(Stdio::from);
    let (Ok(out), Ok(err)) = (log("runner.log"), log("runner-errors.log")) else {
        return Ended::NotStarted("could not write the benchmark's log files".into());
    };
    command.stdout(out).stderr(err);
    crate::platform::configure_background_command(&mut command);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            return Ended::NotStarted(format!("could not start the benchmark tool: {error}"))
        }
    };
    let family = crate::platform::Family::of(&child);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => break,
        }
        if stopped() {
            family.end(&mut child);
            let _ = child.wait();
            return Ended::Stopped;
        }
        std::thread::sleep(POLL);
    }
    let since = Instant::now();
    while family.alive() && since.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(POLL);
    }
    family.end(&mut child);
    if stopped() {
        Ended::Stopped
    } else {
        Ended::Closed
    }
}

pub(crate) fn now_values(
    prefix: &str,
    env: &[(impl AsRef<OsStr>, impl AsRef<OsStr>)],
    series_s: bool,
    ini: &str,
) -> BTreeMap<String, String> {
    let mut play = Command::new("port");
    play.envs(env.iter().map(|(name, value)| (name, value)));
    let console = if series_s { "series-s" } else { "series-x" };
    snapshot(&play, prefix, ini, &["--console".into(), console.into()])
}

pub(crate) fn overview(
    repo: &str,
    active: bool,
    choices: Choices,
    now: BTreeMap<String, String>,
) -> Overview {
    Overview {
        ready: installed(),
        version: VERSION,
        mb: SIZE.div_ceil(1 << 20) as u32,
        active,
        tracks: TRACKS,
        choices,
        now,
        runs: entries(&root(), repo),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn current() -> Variant {
        Variant {
            resolution: CURRENT.into(),
            profile: CURRENT.into(),
            upscaler: CURRENT.into(),
            upscaler_mode: CURRENT.into(),
            texture_detail: CURRENT.into(),
        }
    }

    fn request(variants: Vec<Variant>) -> Request {
        Request {
            track: "jason-house".into(),
            repeats: 3,
            warmup: true,
            uncapped: true,
            variants,
        }
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-virage-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn a_series_plays_every_setup_in_turn_with_its_warm_up_first() {
        let one = request(vec![current()]);
        let steps: Vec<_> = plan(&one).iter().map(|s| (s.variant, s.repeat)).collect();
        assert_eq!(
            steps,
            [
                (0, 0),
                (0, 1),
                (0, 2),
                (0, 3),
                (1, 0),
                (1, 1),
                (1, 2),
                (1, 3)
            ]
        );
        let plain = Request {
            warmup: false,
            repeats: 1,
            variants: Vec::new(),
            ..one
        };
        assert_eq!(
            plan(&plain),
            [Step {
                variant: 0,
                repeat: 1
            }]
        );
    }

    #[test]
    fn only_choices_the_port_offers_are_run() {
        let offered = choices(crate::larp_schema::mandy());
        assert_eq!(offered.profile, ["series-s", "series-x", "ps5-pro"]);
        assert!(offered.resolution.iter().any(|r| r == "1920x1080"));
        let with = |change: fn(&mut Variant)| {
            let mut v = current();
            change(&mut v);
            check(&request(vec![v]), &offered)
        };
        assert!(with(|_| {}).is_ok());
        assert!(with(|v| v.upscaler = "dlss".into()).is_ok());
        assert!(with(|v| v.upscaler = "magic".into()).is_err());
        assert!(with(|v| v.profile = "default".into()).is_err());
        let mut wrong = request(Vec::new());
        wrong.track = "../secret".into();
        assert!(check(&wrong, &offered).is_err());
        wrong = request(Vec::new());
        wrong.repeats = 2;
        assert!(check(&wrong, &offered).is_err());
        assert!(check(&request(vec![current(); 4]), &offered).is_err());
        let larp = choices(&crate::larp_settings::static_defs());
        assert_eq!(larp.profile, ["series-s", "series-x"]);
    }

    fn play(program: &str, prefix: &str) -> Command {
        let mut c = Command::new(program);
        c.args([
            "run",
            "C:\\Game\\game_scarlett_master.exe",
            "--execute",
            "--console",
            "series-s",
            "--stream-budget",
            "3000",
            "--",
            "-skipToIIS",
        ]);
        c.env(format!("{prefix}DATA_DIR"), "C:\\saves");
        c.env(format!("{prefix}RESOLUTION"), "2560x1440");
        c.env(format!("{prefix}FRAME_GENERATION"), "4x");
        c
    }

    fn package(root: &Path) -> PathBuf {
        let package = root.join("tool");
        fs::create_dir_all(package.join("tracks").join("zones")).unwrap();
        fs::write(package.join("tracks").join("virage-reference.toml"), "").unwrap();
        fs::write(
            package
                .join("tracks")
                .join("zones")
                .join("jason-house.toml"),
            "",
        )
        .unwrap();
        package
    }

    #[test]
    fn mandy_is_measured_through_its_own_benchmark_entry() {
        let root = temp("mandy");
        let package = package(&root);
        let play = play("C:\\Mandy\\leonida.exe", "LEONIDA_");
        let ini = "[picture]\nframe_generation = 4x\nupscaler = fsr\nupscaler_mode = quality\n";
        let port = Port {
            play: &play,
            prefix: "LEONIDA_",
            native: true,
            game: Path::new("C:\\Game\\game_scarlett_master.exe"),
            cache: Path::new("C:\\cache"),
            settings: ini,
            version: None,
            repo: "git.getmandy.ch/Mandy/Mandy",
        };
        let mut v = current();
        v.profile = "ps5-pro".into();
        v.upscaler = "dlss".into();
        v.resolution = "1920x1080".into();
        let made = prepare(
            &package,
            &port,
            "jason-house",
            Some(&v),
            true,
            &root.join("scratch"),
            &root.join("run"),
        )
        .unwrap();
        let args = args(&made.command);
        for part in [
            ["--load-dlls-env", "LEONIDA_BENCHMARK_DLL"],
            ["--env-prefix", "LEONIDA_"],
            ["--executable", "C:\\Mandy\\leonida.exe"],
            ["--arg=--console", "--arg=series-x"],
            ["--arg=--stream-budget", "--arg=3000"],
        ] {
            assert!(args.windows(2).any(|w| w == part), "{part:?} in {args:?}");
        }
        assert!(args.iter().any(|a| a == "--no-inject"));
        assert!(!args.iter().any(|a| a.contains("skipToIIS")));
        let env = |name: &str| env_of(&made.command, name);
        assert_eq!(env("LEONIDA_FRAME_GENERATION").as_deref(), Some("off"));
        assert_eq!(env("LEONIDA_FRAME_RATE").as_deref(), Some("1000"));
        assert_eq!(env("LEONIDA_RESOLUTION").as_deref(), Some("1920x1080"));
        assert_eq!(env("LEONIDA_NO_MODS").as_deref(), Some("1"));
        assert_eq!(env("LEONIDA_MFG_UNLOCKER").as_deref(), Some("0"));
        let kept =
            fs::read_to_string(root.join("scratch").join(crate::larp_settings::FILE)).unwrap();
        let now = |key: &str| crate::larp_settings::current(&kept, key);
        assert_eq!(now("frame_generation"), "off");
        assert_eq!(now("frame_rate"), "unlimited");
        assert_eq!(now("picture_preset"), "ps5-pro");
        assert_eq!(now("upscaler_mode"), "quality");
        let shown = |key: &str| made.settings.get(key).map(String::as_str);
        assert_eq!(shown("profile"), Some("ps5-pro"));
        assert_eq!(shown("resolution"), Some("1920x1080"));
        assert_eq!(shown("frame_rate"), Some("unlimited"));
        assert_eq!(shown("upscaler"), Some("dlss"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_larp_port_is_measured_through_the_tools_own_loading() {
        let root = temp("larp");
        let package = package(&root);
        let play = play("C:\\Vodka\\vodka.exe", "LARP_");
        let port = Port {
            play: &play,
            prefix: "LARP_",
            native: false,
            game: Path::new("C:\\Game\\game_scarlett_master.exe"),
            cache: Path::new("C:\\cache"),
            settings: "",
            version: None,
            repo: "skuza-oss/vodka",
        };
        let made = prepare(
            &package,
            &port,
            "virage-reference",
            None,
            false,
            &root.join("scratch"),
            &root.join("run"),
        )
        .unwrap();
        let args = args(&made.command);
        assert!(args
            .windows(2)
            .any(|w| w == ["--load-dlls-env", "LARP_LOAD_DLLS"]));
        assert!(args
            .windows(2)
            .any(|w| w == ["--arg=--console", "--arg=series-s"]));
        assert!(!args.iter().any(|a| a == "--no-inject"));
        assert_eq!(env_of(&made.command, "LARP_FRAME_GENERATION"), None);
        assert_eq!(
            made.settings.get("resolution").map(String::as_str),
            Some("2560x1440")
        );
        assert_eq!(
            made.settings.get("frame_rate").map(String::as_str),
            Some("default")
        );
        fs::remove_dir_all(&root).unwrap();
    }

    fn record(repo: &str, started: u64, status: &str) -> Record {
        Record {
            batch: "b".into(),
            repo: repo.into(),
            track: "jason-house".into(),
            variant: 0,
            repeat: 1,
            warmup: false,
            started,
            secs: None,
            status: status.into(),
            code: None,
            reason: None,
            settings: BTreeMap::new(),
            port: None,
            virage: VERSION.into(),
            card: None,
        }
    }

    #[test]
    fn results_are_read_newest_first_and_one_can_be_deleted() {
        let root = temp("history");
        let make = |id: &str, r: &Record, report: Option<&str>| {
            let dir = runs_in(&root).join(id);
            fs::create_dir_all(dir.join("inside")).unwrap();
            write_record(&dir, r).unwrap();
            if let Some(report) = report {
                fs::write(dir.join("inside").join(REPORT), report).unwrap();
            }
        };
        let done = r#"{"status":"complete","track":{"sha256":"abc"},"summary":{"fps_mean":61.5,"frametime_p95_ms":20.0,"frametime_p99_ms":25.0},"passes":[{"name":"day-night","part":"zones/jason-house","status":"complete","summary":{"fps_mean":61.5,"frametime_p95_ms":20.0,"frametime_p99_ms":25.0}}]}"#;
        make("1-a", &record("A/b", 1, "complete"), Some(done));
        make("2-b", &record("a/B", 2, "running"), None);
        make("3-c", &record("other/port", 3, "complete"), None);
        let found = entries(&root, "a/b");
        assert_eq!(
            found.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["2-b", "1-a"]
        );
        assert_eq!(found[0].record.status, "interrupted");
        assert_eq!(found[1].track_hash.as_deref(), Some("abc"));
        assert_eq!(found[1].numbers.map(|n| n.fps), Some(61.5));
        assert_eq!(found[1].passes[0].name, "jason-house");
        assert!(remove(&root, "../runs").is_err());
        assert!(remove(&root, "9-z").is_err());
        remove(&root, "1-a").unwrap();
        assert_eq!(entries(&root, "a/b").len(), 1);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_card_is_read_from_the_ports_own_line() {
        let log = "cpu  x\ngpu            NVIDIA GeForce RTX 3070 (vendor 0x10de, driver 1)\n";
        assert_eq!(card_in(log).as_deref(), Some("NVIDIA GeForce RTX 3070"));
        assert_eq!(card_in("gpu  ready\n"), None);
    }

    #[test]
    fn only_a_game_that_closed_before_the_flight_is_started_again() {
        let report = |code: &str, events: Value| {
            serde_json::json!({
                "status": "failed",
                "failure": { "code": code, "game_exit_code": 3221225477u32 },
                "passes": [{ "name": "day-night", "events": events }],
            })
        };
        let early = serde_json::json!([]);
        let flying = serde_json::json!([
            { "event": "phase", "name": "warmup" },
            { "event": "phase", "name": "flight" },
        ]);
        assert!(closed_before_the_flight(&report(
            "game_exited",
            early.clone()
        )));
        assert!(!closed_before_the_flight(&report("game_exited", flying)));
        assert!(!closed_before_the_flight(&report("timeout", early)));
        assert!(!closed_before_the_flight(
            &serde_json::json!({ "status": "complete", "passes": [] })
        ));
    }

    #[test]
    fn how_a_run_ended_comes_from_the_tools_own_report() {
        let read = |ended: Ended, report: &str| {
            let mut r = record("a/b", 1, "running");
            let report = serde_json::from_str(report).ok();
            let failed = judge(&mut r, &ended, report.as_ref()).is_some();
            (r.status, r.code, failed)
        };
        assert_eq!(
            read(Ended::Closed, r#"{"status":"complete"}"#),
            ("complete".into(), None, false)
        );
        assert_eq!(
            read(Ended::Closed, r#"{"status":"contaminated"}"#),
            ("contaminated".into(), None, false)
        );
        assert_eq!(
            read(
                Ended::Closed,
                r#"{"status":"failed","reason":"The game ended","failure":{"code":"game_exited"}}"#
            ),
            ("failed".into(), Some("game_exited".into()), true)
        );
        assert_eq!(read(Ended::Closed, ""), ("failed".into(), None, true));
        assert_eq!(
            read(Ended::Stopped, r#"{"status":"capturing"}"#),
            ("cancelled".into(), None, false)
        );
    }

    #[test]
    #[ignore = "network"]
    fn the_tool_arrives_whole_from_its_release() {
        let root = temp("install");
        let package = install(&root, &|_| true).unwrap();
        for track in TRACKS {
            let dir = if track.zone { "tracks/zones" } else { "tracks" };
            let file = package.join(dir).join(format!("{}.toml", track.id));
            assert!(file.is_file(), "{}", file.display());
        }
        let mut help = Command::new(package.join("virage.exe"));
        help.arg("--help").current_dir(&package);
        crate::platform::configure_background_command(&mut help);
        let said = help.output().unwrap();
        let said = String::from_utf8_lossy(&said.stdout).into_owned();
        for flag in [
            "--track",
            "--executable",
            "--game",
            "--title-settings",
            "--runs",
            "--cache",
            "--no-inject",
            "--load-dlls-env",
            "--env-prefix",
            "--startup-timeout",
        ] {
            assert!(said.contains(flag), "{flag} in {said}");
        }
        assert_eq!(install(&root, &|_| false).unwrap(), package);
        fs::remove_dir_all(&root).unwrap();
    }
}
