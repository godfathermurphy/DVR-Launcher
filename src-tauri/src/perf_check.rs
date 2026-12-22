use crate::dvr_mod_install::{self as inst, Installed, Port};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};

pub(crate) const IN_WORLD_DRAWS: u32 = 1000;
pub(crate) const MIN_ROWS: usize = 24;
pub(crate) const FALL: f64 = 0.15;
const BEFORE_ROWS: usize = 12;
const ROW_SECS: f64 = 5.0;
const KEPT: usize = 40;
const FILE: &str = "perf-sessions.json";
const WAIT_MS: f64 = 20.0;
const MAX_HASHED: u64 = 512 << 20;
const STARTUP_ONLY: &[&str] = &["LARP_LAZY_PIPELINES", "VICTORY_PRELOAD", "DARNER_PRELOAD"];
const LOADED: &[&str] = &["asi", "dll"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Row {
    pub at: f64,
    pub fps: f64,
    pub prep: f64,
    pub gpu: f64,
    pub draws: u32,
}

impl Row {
    pub(crate) fn in_world(&self) -> bool {
        self.draws > IN_WORLD_DRAWS
    }
}

fn last_number(text: &str) -> Option<f64> {
    let token = text
        .rsplit(|c: char| c.is_whitespace() || c == '(' || c == ',' || c == ';' || c == ':')
        .find(|t| !t.is_empty())?;
    token.parse().ok().filter(|v: &f64| v.is_finite())
}

fn number_before(text: &str, marker: &str) -> Option<f64> {
    last_number(text.split_once(marker)?.0)
}

pub(crate) fn stamp(token: &str) -> Option<f64> {
    let t = token.trim().strip_suffix('Z')?;
    let (date, time) = t.split_once('T')?;
    let mut d = date.split('-');
    let y: i64 = d.next()?.parse().ok()?;
    let m: i64 = d.next()?.parse().ok()?;
    let day: i64 = d.next()?.parse().ok()?;
    if d.next().is_some() || !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    let (hms, frac) = time.split_once('.').unwrap_or((time, ""));
    let mut parts = hms.split(':');
    let h: i64 = parts.next()?.parse().ok()?;
    let mi: i64 = parts.next()?.parse().ok()?;
    let s: i64 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || h > 23 || mi > 59 || s > 60 {
        return None;
    }
    let frac: f64 = if frac.is_empty() {
        0.0
    } else if frac.chars().all(|c| c.is_ascii_digit()) {
        format!("0.{frac}").parse().ok()?
    } else {
        return None;
    };
    let yy = if m <= 2 { y - 1 } else { y };
    let era = yy.div_euclid(400);
    let yoe = yy - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some((days * 86_400 + h * 3600 + mi * 60 + s) as f64 + frac)
}

pub(crate) fn row(line: &str) -> Option<Row> {
    let (prefix, rest) = line.split_once(" fps, ")?;
    if !prefix.contains("_gpu::host") {
        return None;
    }
    let fps = last_number(prefix).filter(|v| *v >= 0.0)?;
    rest.split_once(" ms/frame")?;
    let draws = number_before(rest, " draws/frame")
        .filter(|d| *d >= 0.0)
        .map_or(0, |d| d as u32);
    Some(Row {
        at: line
            .split_whitespace()
            .next()
            .and_then(stamp)
            .unwrap_or(0.0),
        fps,
        prep: number_before(rest, " ms preparing").unwrap_or(0.0),
        gpu: number_before(rest, " ms on the GPU").unwrap_or(0.0),
        draws,
    })
}

pub(crate) fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

#[derive(Default)]
pub(crate) struct Recorder {
    rows: Vec<Row>,
    waits: usize,
    pub(crate) spawned: bool,
    pub(crate) settings: Option<String>,
    pub(crate) mods: Vec<ModMark>,
    pub(crate) test: Option<u32>,
    pub(crate) started: u64,
    pub(crate) build: Option<String>,
    pub(crate) neural: crate::dlss_nr::session::Seen,
}

pub(crate) fn build_id(line: &str) -> Option<String> {
    let at = line.find("BUILD-ID:")? + "BUILD-ID:".len();
    let id: String = line[at..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '.' || *c == '_')
        .collect();
    (!id.is_empty()).then_some(id)
}

impl Recorder {
    pub(crate) fn new(mods: Vec<ModMark>, test: Option<u32>) -> Self {
        Recorder {
            mods,
            test,
            started: now() as u64,
            ..Default::default()
        }
    }

    pub(crate) fn spawned(&mut self, settings: Option<String>) {
        if !self.spawned {
            self.spawned = true;
            self.settings = settings;
            self.started = now() as u64;
        }
    }

    pub(crate) fn observe(&mut self, line: &str) {
        self.observe_at(line, now());
    }

    pub(crate) fn observe_at(&mut self, line: &str, at: f64) {
        if self.build.is_none() && line.contains("BUILD-ID:") {
            self.build = build_id(&crate::telemetry::strip_ansi(line));
        }
        if line.contains("neural rendering:") {
            self.neural.observe(&crate::telemetry::strip_ansi(line));
        }
        if !line.contains("_gpu::host") {
            return;
        }
        let clean = crate::telemetry::strip_ansi(line);
        if let Some(mut found) = row(&clean) {
            if found.at == 0.0 {
                found.at = at;
            }
            self.rows.push(found);
        } else if crate::fast_start::pso_wait_ms(&clean).is_some_and(|ms| ms >= WAIT_MS) {
            self.waits += 1;
        }
    }

    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub(crate) fn waits(&self) -> usize {
        self.waits
    }
}

#[cfg(test)]
pub(crate) fn read_rows(text: &str) -> (Vec<Row>, usize) {
    let mut recorder = Recorder::default();
    for line in text.lines() {
        recorder.observe_at(line, 0.0);
    }
    let waits = recorder.waits;
    (recorder.rows, waits)
}

fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    match n {
        0 => 0.0,
        _ if n % 2 == 1 => sorted[n / 2],
        _ => (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0,
    }
}

fn mean(values: impl Iterator<Item = f64>) -> f64 {
    let (sum, n) = values.fold((0.0, 0usize), |(s, n), v| (s + v, n + 1));
    if n == 0 {
        0.0
    } else {
        sum / n as f64
    }
}

pub(crate) fn tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn step_secs(rows: &[Row]) -> f64 {
    let gaps: Vec<f64> = rows
        .windows(2)
        .map(|w| w[1].at - w[0].at)
        .filter(|g| *g > 0.5 && *g < 60.0)
        .collect();
    if gaps.len() < 3 {
        ROW_SECS
    } else {
        median(&gaps)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Stats {
    pub rows: u32,
    pub secs: u32,
    pub median: f64,
    pub mean: f64,
    pub low: f64,
    pub prep: f64,
    pub gpu: f64,
    pub draws: u32,
}

pub(crate) fn in_world(rows: &[Row]) -> Vec<Row> {
    rows.iter().copied().filter(Row::in_world).collect()
}

pub(crate) fn stats(rows: &[Row]) -> Option<Stats> {
    let world = in_world(rows);
    if world.is_empty() {
        return None;
    }
    let fps: Vec<f64> = world.iter().map(|r| r.fps).collect();
    Some(Stats {
        rows: world.len() as u32,
        secs: (world.len() as f64 * step_secs(rows)).round() as u32,
        median: tenth(median(&fps)),
        mean: tenth(mean(fps.iter().copied())),
        low: tenth(fps.iter().copied().fold(f64::INFINITY, f64::min)),
        prep: tenth(mean(world.iter().map(|r| r.prep))),
        gpu: tenth(mean(world.iter().map(|r| r.gpu))),
        draws: mean(world.iter().map(|r| f64::from(r.draws))).round() as u32,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Fall {
    pub at: u64,
    pub into: u32,
    pub before: f64,
    pub after: f64,
    pub lasted: u32,
}

pub(crate) fn fall_inside(rows: &[Row]) -> Option<Fall> {
    let world = in_world(rows);
    if world.len() < BEFORE_ROWS + MIN_ROWS {
        return None;
    }
    let fps: Vec<f64> = world.iter().map(|r| r.fps).collect();
    let mut best: Option<(f64, usize, f64, f64)> = None;
    for k in BEFORE_ROWS..=world.len() - MIN_ROWS {
        let before = median(&fps[..k]);
        let after = median(&fps[k..]);
        if before <= 0.0 {
            continue;
        }
        let fell = (before - after) / before;
        if best.is_none_or(|(b, ..)| fell > b) {
            best = Some((fell, k, before, after));
        }
    }
    let (fell, k, before, after) = best?;
    if fell <= FALL {
        return None;
    }
    let step = step_secs(rows);
    let into = if world[k].at > 0.0 && world[0].at > 0.0 {
        world[k].at - world[0].at
    } else {
        k as f64 * step
    };
    Some(Fall {
        at: world[k].at.max(0.0) as u64,
        into: into.max(0.0).round() as u32,
        before: tenth(before),
        after: tenth(after),
        lasted: ((world.len() - k) as f64 * step).round() as u32,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ModKind {
    Dvr,
    File,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ModMark {
    pub id: String,
    pub name: String,
    pub version: String,
    pub kind: ModKind,
    pub on: bool,
}

pub(crate) fn file_id(name: &str) -> String {
    format!("file:{}", name.to_ascii_lowercase())
}

fn dvr_name(m: &Installed) -> String {
    m.source
        .as_deref()
        .and_then(|s| s.trim_end_matches('/').rsplit('/').next())
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| m.id.clone())
}

fn dvr_version(m: &Installed) -> String {
    m.version
        .clone()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| m.tag.clone())
}

fn hash_file(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
    ctx.update(&meta.len().to_le_bytes());
    let mut file = std::fs::File::open(path).ok()?.take(MAX_HASHED);
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        ctx.update(&buf[..n]);
    }
    let digest = ctx.finish();
    Some(
        digest.as_ref()[..6]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

pub(crate) fn loads(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| LOADED.contains(&e.as_str()))
}

pub(crate) fn plain_files(port: &Port, owned: &[Installed]) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for dir in port.mods_dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !entry.file_type().is_ok_and(|t| t.is_file()) || !loads(&path) {
                continue;
            }
            let managed = owned.iter().any(|m| {
                m.files.iter().any(|f| inst::same_path(f, &path))
                    || m.parked
                        .iter()
                        .any(|(live, _)| inst::same_path(live, &path))
            });
            if managed {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if !out.iter().any(|(n, _)| n.eq_ignore_ascii_case(&name)) {
                out.push((name, path));
            }
        }
    }
    out.sort_by_key(|(n, _)| n.to_ascii_lowercase());
    out
}

pub(crate) fn mods_now(port: &Port) -> Vec<ModMark> {
    let owned = inst::manifests(&port.key());
    let mut out: Vec<ModMark> = owned
        .iter()
        .filter(|m| m.tag != "found")
        .map(|m| ModMark {
            id: m.id.clone(),
            name: dvr_name(m),
            version: dvr_version(m),
            kind: ModKind::Dvr,
            on: !m.off,
        })
        .collect();
    for (name, path) in plain_files(port, &owned) {
        out.push(ModMark {
            id: file_id(&name),
            version: hash_file(&path).unwrap_or_default(),
            name,
            kind: ModKind::File,
            on: true,
        });
    }
    out
}

pub(crate) fn settings_print(settings_ini: Option<&str>, env: &[(String, String)]) -> String {
    let mut lines: Vec<String> = settings_ini
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with(';') && !l.starts_with('#'))
        .map(|l| match l.split_once('=') {
            Some((k, v)) => format!("{}={}", k.trim(), v.trim()),
            None => l.to_owned(),
        })
        .collect();
    lines.sort();
    let mut switches: Vec<String> = env
        .iter()
        .filter(|(k, v)| {
            let switch = !k.is_empty()
                && k.contains('_')
                && k.chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
            let path = v.contains('\\') || v.contains('/') || v.contains(':');
            switch && !path && !STARTUP_ONLY.contains(&k.as_str())
        })
        .map(|(k, v)| format!("{k}={}", v.trim()))
        .collect();
    switches.sort();
    switches.dedup();
    let text = format!("{}\n--\n{}", lines.join("\n"), switches.join("\n"));
    let digest = ring::digest::digest(&ring::digest::SHA256, text.as_bytes());
    digest.as_ref()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum How {
    Added,
    Updated,
    SwitchedOn,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Change {
    pub id: String,
    pub name: String,
    pub kind: ModKind,
    pub how: How,
    pub from: Option<String>,
    pub to: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Verdict {
    #[default]
    Unmeasured,
    Short {
        secs: u32,
    },
    First,
    Test {
        step: u32,
    },
    Steady {
        base: f64,
        base_at: u64,
        pct: f64,
    },
    Drop {
        base: f64,
        base_at: u64,
        pct: f64,
        changes: Vec<Change>,
        start_like_before: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Session {
    pub at: u64,
    pub port: String,
    pub version: Option<String>,
    pub build: Option<String>,
    pub settings: String,
    pub settings_moved: bool,
    pub mods: Vec<ModMark>,
    pub stats: Option<Stats>,
    pub counts: bool,
    pub fall: Option<Fall>,
    pub waits: u32,
    pub test: Option<u32>,
    pub verdict: Verdict,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frames: Option<crate::frame_causes::Frames>,
}

pub(crate) struct Facts<'a> {
    pub port: &'a str,
    pub version: Option<String>,
    pub build: Option<String>,
    pub settings: String,
    pub settings_moved: bool,
    pub mods: Vec<ModMark>,
    pub test: Option<u32>,
    pub at: u64,
}

pub(crate) fn session(facts: Facts<'_>, rows: &[Row], waits: usize) -> Session {
    let stats = stats(rows);
    Session {
        at: facts.at,
        port: facts.port.to_owned(),
        version: facts.version,
        build: facts.build,
        settings: facts.settings,
        settings_moved: facts.settings_moved,
        mods: facts.mods,
        counts: stats.as_ref().is_some_and(|s| s.rows as usize >= MIN_ROWS),
        stats,
        fall: fall_inside(rows),
        waits: waits as u32,
        test: facts.test,
        verdict: Verdict::Unmeasured,
        frames: None,
    }
}

pub(crate) fn changes(base: &[ModMark], now: &[ModMark]) -> Vec<Change> {
    now.iter()
        .filter(|m| m.on)
        .filter_map(|m| {
            let before = base.iter().find(|b| b.id == m.id);
            let how = match before {
                None => How::Added,
                Some(b) if !b.on => How::SwitchedOn,
                Some(b) if b.version != m.version => How::Updated,
                Some(_) => return None,
            };
            Some(Change {
                id: m.id.clone(),
                name: m.name.clone(),
                kind: m.kind,
                how,
                from: before
                    .filter(|_| how == How::Updated)
                    .map(|b| b.version.clone()),
                to: m.version.clone(),
            })
        })
        .collect()
}

pub(crate) fn same_port(
    a: (&Option<String>, &Option<String>),
    b: (&Option<String>, &Option<String>),
) -> bool {
    a.0 == b.0 && (a.1.is_none() || b.1.is_none() || a.1 == b.1)
}

pub(crate) fn comparable(earlier: &Session, now: &Session) -> bool {
    earlier.counts
        && earlier.test.is_none()
        && !earlier.settings_moved
        && same_port(
            (&earlier.version, &earlier.build),
            (&now.version, &now.build),
        )
        && earlier.settings == now.settings
        && earlier.at < now.at
}

pub(crate) fn compare(history: &[Session], now: &Session) -> Verdict {
    let Some(stats) = &now.stats else {
        return Verdict::Unmeasured;
    };
    if !now.counts {
        return Verdict::Short { secs: stats.secs };
    }
    if let Some(step) = now.test {
        return Verdict::Test { step };
    }
    let earlier: Vec<&Session> = history.iter().filter(|e| comparable(e, now)).collect();
    let good = earlier
        .iter()
        .rev()
        .find(|e| !matches!(e.verdict, Verdict::Drop { .. }));
    let Some(base) = good.or(earlier.last()).copied() else {
        return Verdict::First;
    };
    let base_fps = base.stats.as_ref().map_or(0.0, |s| s.median);
    if base_fps <= 0.0 {
        return Verdict::First;
    }
    let pct = tenth((stats.median - base_fps) / base_fps * 100.0);
    if (base_fps - stats.median) / base_fps > FALL {
        Verdict::Drop {
            base: base_fps,
            base_at: base.at,
            pct,
            changes: changes(&base.mods, &now.mods),
            start_like_before: now
                .fall
                .as_ref()
                .is_some_and(|f| (base_fps - f.before) / base_fps <= FALL),
        }
    } else {
        Verdict::Steady {
            base: base_fps,
            base_at: base.at,
            pct,
        }
    }
}

pub(crate) fn path(state: &Path) -> PathBuf {
    state.join(FILE)
}

pub(crate) fn load(state: &Path) -> Vec<Session> {
    let mut sessions: Vec<Session> = std::fs::read_to_string(path(state))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    for frames in sessions.iter_mut().filter_map(|s| s.frames.as_mut()) {
        crate::frame_causes::renew_old_advice(frames);
    }
    sessions
}

pub(crate) fn write_atomic(file: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = file.with_extension("json.tmp");
    std::fs::write(&temp, text)?;
    std::fs::rename(&temp, file).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

pub(crate) fn save(state: &Path, all: &[Session]) -> Result<(), String> {
    let text = serde_json::to_string(all).map_err(|e| e.to_string())?;
    write_atomic(&path(state), &text).map_err(|e| e.to_string())
}

pub(crate) fn record(state: &Path, mut now: Session) -> Session {
    let mut all = load(state);
    now.verdict = compare(&all, &now);
    all.push(now.clone());
    let start = all.len().saturating_sub(KEPT);
    if let Ok(text) = serde_json::to_string(&all[start..]) {
        let _ = write_atomic(&path(state), &text);
    }
    now
}

fn minutes(secs: u32) -> String {
    let (m, s) = (secs / 60, secs % 60);
    match (m, s) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
    }
}

pub(crate) fn said(s: &Session) -> Vec<String> {
    let Some(stats) = &s.stats else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let now = stats.median;
    let main = match &s.verdict {
        Verdict::Unmeasured => return out,
        Verdict::Short { secs } => format!(
            "Frame check: {} in the open world, too short to compare (it needs about 2 minutes).",
            minutes(*secs)
        ),
        Verdict::First => format!(
            "Frame check: {now:.1} fps in the open world over {}. Later sessions with the same port version and settings are compared with it.",
            minutes(stats.secs)
        ),
        Verdict::Test { step } => format!(
            "Frame check: {now:.1} fps in the open world over {} (step {step} of the frame test).",
            minutes(stats.secs)
        ),
        Verdict::Steady { base, pct, .. } => format!(
            "Frame check: {now:.1} fps in the open world over {}, {} {base:.1} fps in your last comparable session.",
            minutes(stats.secs),
            if *pct >= 0.0 { format!("{pct:.1}% above") } else { format!("{:.1}% below", -pct) }
        ),
        Verdict::Drop {
            base,
            pct,
            changes,
            ..
        } => {
            let mut line = format!(
                "Frame check: {now:.1} fps in the open world over {}, {:.1}% below {base:.1} fps in your last good session with the same port version and settings.",
                minutes(stats.secs),
                -pct
            );
            if changes.is_empty() {
                line.push_str(" No mod changed since then: it may be something outside the game, a driver, the area played, or an option in a mod's own menu.");
            } else {
                let names: Vec<String> = changes
                    .iter()
                    .map(|c| {
                        let how = match c.how {
                            How::Added => "added",
                            How::Updated => "updated",
                            How::SwitchedOn => "switched on",
                        };
                        format!("{} ({how})", c.name)
                    })
                    .collect();
                line.push_str(&format!(
                    " Changed since then: {}. DVR's home screen offers a test to find which one it is.",
                    names.join(", ")
                ));
            }
            line
        }
    };
    out.push(main);
    if let Some(fall) = &s.fall {
        out.push(format!(
            "Frames fell {} into the open world, from {:.1} to {:.1} fps, and stayed there for {}. Mods load once at the start, so a change made in a mod's own menu (WorldSmith, for example), the area or something outside the game is the likely cause; DVR cannot see options changed inside a mod's menu.",
            minutes(fall.into),
            fall.before,
            fall.after,
            minutes(fall.lasted)
        ));
    }
    if s.settings_moved {
        out.push("The game's settings changed during this session, so it is not used to compare later sessions.".to_owned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("fixtures")
                .join("perf")
                .join(name),
        )
        .unwrap()
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 0.051
    }

    #[test]
    fn a_renderer_line_gives_its_numbers_and_time() {
        let line = "2026-12-16T23:20:56.634273Z  INFO larp_gpu::host: 13.8 fps, 72.6 ms/frame (23.5 ms preparing: copies 0.7 ms 1.1 MB; 3.5 ms on the GPU; 0.2 ms copying back 0.0 MB), 5514 draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 0 indirect executions";
        let r = row(line).unwrap();
        assert_eq!(r.fps, 13.8);
        assert_eq!(r.prep, 23.5);
        assert_eq!(r.gpu, 3.5);
        assert_eq!(r.draws, 5514);
        assert!(r.in_world());
        assert!(near(
            r.at,
            stamp("2026-12-16T23:20:56Z").unwrap() + 0.634273
        ));
        assert_eq!(stamp("1970-01-01T00:00:00Z"), Some(0.0));
        assert_eq!(stamp("2000-03-01T00:00:00Z"), Some(951_868_800.0));
        assert_eq!(stamp("2026-13-01T00:00:00Z"), None);
        assert!(
            row("INFO larp_gpu::host::sendprep: send as prepared last 5 s: frames=65").is_none()
        );
        assert!(row("INFO larp_gpu::host: times between presents over 68 frames").is_none());
        let menu = row("INFO larp_gpu::host: 34.3 fps, 29.1 ms/frame (1.5 ms preparing: copies 0.0 ms 0.0 MB; 0.0 ms on the GPU; 0.0 ms copying back 0.0 MB), 1 draws/frame; dropped per frame: 0 without a host pipeline (96157 being made), 0 indirect executions").unwrap();
        assert!(!menu.in_world());
        assert_eq!(menu.at, 0.0);
        let colored = "\x1b[2m2026-12-16T23:20:56.634273Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlarp_gpu::host\x1b[0m\x1b[2m:\x1b[0m 13.8 fps, 72.6 ms/frame (23.5 ms preparing: copies 0.7 ms 1.1 MB; 3.5 ms on the GPU; 0.2 ms copying back 0.0 MB), 5514 draws/frame";
        let mut rec = Recorder::default();
        rec.observe_at(colored, 7.0);
        rec.observe_at("\x1b[2mlarp_gpu::host\x1b[0m: hitch: frame interval exceeded threshold \x1b[3mdt_ms\x1b[0m\x1b[2m=\x1b[0m90 \x1b[3mpso_wait_ms\x1b[0m\x1b[2m=\x1b[0m45.3", 8.0);
        rec.observe_at("WARN larp_gpu::host: hitch: dt_ms=70 pso_wait_ms=0.0", 9.0);
        assert_eq!(rec.rows().len(), 1);
        assert_eq!(rec.rows()[0].fps, 13.8);
        assert_eq!(rec.waits(), 1);
    }

    struct Expect {
        file: &'static str,
        rows: u32,
        median: f64,
        mean: f64,
        prep: f64,
        gpu: f64,
        draws: u32,
    }

    #[test]
    fn the_five_real_sessions_give_the_measured_numbers() {
        let expected = [
            Expect {
                file: "vodka-0118r.log",
                rows: 16,
                median: 14.0,
                mean: 14.2,
                prep: 28.3,
                gpu: 2.7,
                draws: 5708,
            },
            Expect {
                file: "vodka-0118s.log",
                rows: 154,
                median: 23.6,
                mean: 23.4,
                prep: 20.0,
                gpu: 0.1,
                draws: 5837,
            },
            Expect {
                file: "vodka-0118t.log",
                rows: 81,
                median: 25.1,
                mean: 24.9,
                prep: 23.0,
                gpu: 0.0,
                draws: 5023,
            },
            Expect {
                file: "vodka-0118u.log",
                rows: 53,
                median: 24.8,
                mean: 24.7,
                prep: 23.2,
                gpu: 0.0,
                draws: 4095,
            },
            Expect {
                file: "vodka-0118v.log",
                rows: 107,
                median: 20.9,
                mean: 21.5,
                prep: 23.5,
                gpu: 0.3,
                draws: 3831,
            },
        ];
        for e in expected {
            let (rows, _) = read_rows(&fixture(e.file));
            let s = stats(&rows).unwrap();
            assert_eq!(s.rows, e.rows, "{}", e.file);
            assert!(near(s.median, e.median), "{} median {}", e.file, s.median);
            assert!(near(s.mean, e.mean), "{} mean {}", e.file, s.mean);
            assert!(near(s.prep, e.prep), "{} prep {}", e.file, s.prep);
            assert!(near(s.gpu, e.gpu), "{} gpu {}", e.file, s.gpu);
            assert_eq!(s.draws, e.draws, "{}", e.file);
        }
        let (short, _) = read_rows(&fixture("vodka-0118r.log"));
        assert!(stats(&short).unwrap().rows < MIN_ROWS as u32);
        let (t, _) = read_rows(&fixture("vodka-0118t.log"));
        let s = stats(&t).unwrap();
        assert!((390..=420).contains(&s.secs), "{}", s.secs);
    }

    #[test]
    fn a_drop_inside_one_session_is_found_with_its_start() {
        let (rows, waits) = read_rows(&fixture("vodka-0118v.log"));
        let fall = fall_inside(&rows).unwrap();
        assert!(near(fall.before, 24.6), "{fall:?}");
        assert!(near(fall.after, 17.7), "{fall:?}");
        assert!((240..=360).contains(&fall.into), "{fall:?}");
        assert!(fall.lasted >= 180, "{fall:?}");
        let world = in_world(&rows);
        assert!(fall.at as f64 > world[0].at && (fall.at as f64) < world[world.len() - 1].at);
        assert_eq!(waits, 1);
        for steady in [
            "vodka-0118s.log",
            "vodka-0118t.log",
            "vodka-0118u.log",
            "vodka-0118r.log",
        ] {
            let (rows, _) = read_rows(&fixture(steady));
            assert_eq!(fall_inside(&rows), None, "{steady}");
        }
    }

    fn mark(id: &str, version: &str, kind: ModKind, on: bool) -> ModMark {
        ModMark {
            id: id.into(),
            name: id.trim_start_matches("file:").into(),
            version: version.into(),
            kind,
            on,
        }
    }

    fn real(file: &str, at: u64, mods: Vec<ModMark>) -> Session {
        let (rows, waits) = read_rows(&fixture(file));
        session(
            Facts {
                port: "skuza-oss/vodka",
                version: Some("v0.7.6".into()),
                build: None,
                settings: "same".into(),
                settings_moved: false,
                mods,
                test: None,
                at,
            },
            &rows,
            waits,
        )
    }

    #[test]
    fn the_real_sessions_in_order_blame_kerosene_and_say_the_drop_came_mid_session() {
        let dir = std::env::temp_dir().join(format!("dvr-perf-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let vise = mark("vise", "v0.6.2", ModKind::Dvr, true);
        let hook = mark("vicehook", "v0.11.0", ModKind::Dvr, true);
        let menu = mark("file:vicemenu.asi", "aa11", ModKind::File, true);
        let kerosene = mark("file:kerosene.asi", "bb22", ModKind::File, true);
        let worldsmith = mark("worldsmith", "v2026.12.16", ModKind::Dvr, true);
        let all = vec![
            vise.clone(),
            hook.clone(),
            menu.clone(),
            kerosene.clone(),
            worldsmith.clone(),
        ];
        let r = record(&dir, real("vodka-0118r.log", 100, all));
        assert!(
            matches!(r.verdict, Verdict::Short { secs } if (75..=90).contains(&secs)),
            "{:?}",
            r.verdict
        );
        let s = record(&dir, real("vodka-0118s.log", 200, vec![]));
        assert_eq!(s.verdict, Verdict::First);
        let t = record(&dir, real("vodka-0118t.log", 300, vec![vise.clone()]));
        assert!(
            matches!(t.verdict, Verdict::Steady { base, .. } if near(base, 23.6)),
            "{:?}",
            t.verdict
        );
        let u = record(
            &dir,
            real(
                "vodka-0118u.log",
                400,
                vec![vise.clone(), hook.clone(), menu.clone()],
            ),
        );
        assert!(
            matches!(u.verdict, Verdict::Steady { base, .. } if near(base, 25.1)),
            "{:?}",
            u.verdict
        );
        let v = record(
            &dir,
            real("vodka-0118v.log", 500, vec![vise, hook, menu, kerosene]),
        );
        let Verdict::Drop {
            base,
            base_at,
            pct,
            changes,
            start_like_before,
        } = &v.verdict
        else {
            panic!("{:?}", v.verdict);
        };
        assert!(near(*base, 24.8));
        assert_eq!(*base_at, 400);
        assert!(*pct < -15.0 && *pct > -16.5, "{pct}");
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].id, "file:kerosene.asi");
        assert_eq!(changes[0].how, How::Added);
        assert!(*start_like_before);
        let lines = said(&v);
        assert!(lines[0].contains("kerosene.asi (added)"), "{lines:?}");
        assert!(lines[1].contains("WorldSmith"), "{lines:?}");
        let kept = load(&dir);
        assert_eq!(kept.len(), 5);
        assert_eq!(kept[4].verdict, v.verdict);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_same_version_and_settings_are_compared_and_a_drop_is_not_a_baseline() {
        let at = |at: u64, median: f64, version: &str, settings: &str| Session {
            at,
            version: Some(version.into()),
            settings: settings.into(),
            stats: Some(Stats {
                rows: 40,
                median,
                ..Default::default()
            }),
            counts: true,
            ..Default::default()
        };
        let mut history = vec![
            at(1, 30.0, "a", "x"),
            at(2, 10.0, "b", "x"),
            at(3, 10.0, "a", "y"),
        ];
        let now = at(4, 29.0, "a", "x");
        assert!(matches!(
            compare(&history, &now),
            Verdict::Steady { base_at: 1, .. }
        ));
        let rebuilt = Session {
            build: Some("926b76cb0a93-20261215054955".into()),
            ..at(4, 10.0, "a", "x")
        };
        let mut other_build = at(3, 10.0, "a", "x");
        other_build.build = Some("1111".into());
        assert_eq!(compare(&[other_build], &rebuilt), Verdict::First);
        assert_eq!(
            build_id(
                r#"INFO vodka: vodka build build="VODKA-BUILD-ID:926b76cb0a93-20261215054955;""#
            )
            .as_deref(),
            Some("926b76cb0a93-20261215054955")
        );
        let mut slow = at(5, 20.0, "a", "x");
        slow.mods = vec![mark("worldsmith", "1", ModKind::Dvr, true)];
        slow.verdict = compare(&history, &slow);
        let Verdict::Drop { changes, .. } = &slow.verdict else {
            panic!()
        };
        assert_eq!(changes[0].how, How::Added);
        history.push(slow);
        let mut again = at(6, 20.0, "a", "x");
        again.mods = vec![mark("worldsmith", "2", ModKind::Dvr, true)];
        let Verdict::Drop {
            base_at, changes, ..
        } = compare(&history, &again)
        else {
            panic!()
        };
        assert_eq!(base_at, 1, "the last good session stays the baseline");
        assert_eq!(changes[0].how, How::Added);
        let mut off = at(7, 20.0, "a", "x");
        off.mods = vec![mark("worldsmith", "2", ModKind::Dvr, false)];
        off.verdict = compare(&history, &off);
        history.push(off);
        history[0].mods = vec![mark("worldsmith", "2", ModKind::Dvr, false)];
        let mut on = at(8, 20.0, "a", "x");
        on.mods = vec![mark("worldsmith", "2", ModKind::Dvr, true)];
        let Verdict::Drop { changes, .. } = compare(&history, &on) else {
            panic!()
        };
        assert_eq!(changes[0].how, How::SwitchedOn);
        let mut same = at(9, 20.0, "a", "x");
        same.mods = history[0].mods.clone();
        let Verdict::Drop { changes, .. } = compare(&history, &same) else {
            panic!()
        };
        assert!(changes.is_empty());
        let mut short = at(10, 5.0, "a", "x");
        short.counts = false;
        short.stats.as_mut().unwrap().secs = 70;
        assert_eq!(compare(&history, &short), Verdict::Short { secs: 70 });
        let mut testing = at(11, 5.0, "a", "x");
        testing.test = Some(2);
        assert_eq!(compare(&history, &testing), Verdict::Test { step: 2 });
        assert_eq!(compare(&[], &at(12, 5.0, "a", "x")), Verdict::First);
        let mut updated = vec![mark("vise", "1", ModKind::Dvr, true)];
        let base = updated.clone();
        updated[0].version = "2".into();
        let found = super::changes(&base, &updated);
        assert_eq!(found[0].how, How::Updated);
        assert_eq!(found[0].from.as_deref(), Some("1"));
    }

    #[test]
    fn the_settings_print_follows_the_game_settings_and_dvrs_switches_only() {
        let ini = "[graphics]\nframe_rate = 60\n; note\nupscaler=dlss\n";
        let env = |extra: &str| -> Vec<(String, String)> {
            let mut v = vec![
                (
                    "VICTORY_DATA_DIR".to_owned(),
                    r"C:\Users\me\data".to_owned(),
                ),
                ("LARP_LAZY_PIPELINES".to_owned(), "1".to_owned()),
                ("RUST_BACKTRACE".to_owned(), "1".to_owned()),
                ("Path".to_owned(), "x".to_owned()),
            ];
            if !extra.is_empty() {
                let (k, val) = extra.split_once('=').unwrap();
                v.push((k.to_owned(), val.to_owned()));
            }
            v
        };
        let a = settings_print(Some(ini), &env(""));
        assert_eq!(a.len(), 16);
        assert_eq!(
            a,
            settings_print(
                Some("upscaler = dlss\n\nframe_rate=60\n[graphics]\n"),
                &env("")
            )
        );
        let mut lazy_off = env("");
        lazy_off[1].1 = "0".into();
        assert_eq!(
            a,
            settings_print(Some(ini), &lazy_off),
            "fast start is a start-up switch"
        );
        assert_ne!(a, settings_print(Some(ini), &env("LARP_RT=0")));
        assert_ne!(
            a,
            settings_print(Some("frame_rate=30\nupscaler=dlss"), &env(""))
        );
        assert_ne!(a, settings_print(None, &env("")));
    }

    #[test]
    fn plain_files_and_dvr_mods_are_told_apart_and_hashed() {
        let root = std::env::temp_dir().join(format!("dvr-perf-mods-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mods = root.join("Vodka").join("mods");
        std::fs::create_dir_all(mods.join("Kerosene")).unwrap();
        std::fs::write(root.join("Vodka").join("vodka.exe"), b"MZ").unwrap();
        std::fs::write(mods.join("Kerosene.asi"), b"MZ kerosene").unwrap();
        std::fs::write(mods.join("ViceHook.dll"), b"MZ hook").unwrap();
        std::fs::write(mods.join("ViceHook.log"), b"log").unwrap();
        std::fs::write(mods.join("Old.asi.disabled"), b"MZ").unwrap();
        let port = Port {
            mods: Some(mods.clone()),
            ..Port::from_program(root.join("Vodka").join("vodka.exe")).unwrap()
        };
        let owned = vec![Installed {
            id: "vicehook".into(),
            tag: "v0.11.0".into(),
            sha256: String::new(),
            verified: true,
            family: inst::Family::Vodka,
            files: vec![mods.join("ViceHook.dll")],
            backups: vec![],
            tool: None,
            off: false,
            by: None,
            version: None,
            source: Some("github.com/0x000null/vicehook".into()),
            kind: None,
            parked: vec![],
            uninstall: None,
            needs: vec![],
            date: None,
        }];
        let plain = plain_files(&port, &owned);
        let names: Vec<&str> = plain.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["Kerosene.asi"]);
        let first = hash_file(&mods.join("Kerosene.asi")).unwrap();
        std::fs::write(mods.join("Kerosene.asi"), b"MZ kerosene 2").unwrap();
        assert_ne!(first, hash_file(&mods.join("Kerosene.asi")).unwrap());
        assert_eq!(dvr_name(&owned[0]), "vicehook");
        assert_eq!(dvr_version(&owned[0]), "v0.11.0");
        assert_eq!(file_id("Kerosene.asi"), "file:kerosene.asi");
        let _ = std::fs::remove_dir_all(&root);
    }
}
