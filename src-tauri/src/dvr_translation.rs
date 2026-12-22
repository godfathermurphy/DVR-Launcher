use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(crate) const DLL: &str = "dvr_arabic.dll";
pub(crate) const PACK: &str = "dvr_arabic.pack";
pub(crate) const INI: &str = "dvr_arabic.ini";
const LOG: &str = "dvr_arabic.log";
const MAGIC: &[u8; 8] = b"DVRAPK01";
const PACK_VERSION: u32 = 2;
const HEADER: usize = 64;
const LEVEL_RECORD: usize = 20;
const ENTRY: u64 = 16;
const MAX_LEVELS: usize = 8;
pub(crate) const LEVELS: [&str; 3] = ["18plus", "medium", "clean"];
pub(crate) const LEVEL: &str = LEVELS[0];
pub(crate) const LINE_MIN: u32 = 20;
pub(crate) const LINE_MAX: u32 = 60;
pub(crate) const LINE_DEFAULT: u32 = 25;
pub(crate) const DEFAULT_INI: &str = "enabled=1\r\nlevel=18plus\r\nsubtitles=1\r\nalign=0\r\nlabels=1\r\nfont=1\r\nfont_probe=1\r\nsubtitle_line_em=25\r\nlog_movies=0\r\n";
const FLAGS: [&str; 7] = [
    "enabled",
    "subtitles",
    "align",
    "labels",
    "font",
    "font_probe",
    "log_movies",
];
pub(crate) const RELEASES: Option<&str> = Some("godfathermurphy/DVR-Launcher");
const RELEASE_PREFIX: &str = "arabic-";
const RELEASE_CAP: u64 = 512 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Problem {
    DllMissing,
    DllBad,
    PackMissing,
    PackBad,
    FolderMissing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
    Missing,
    Ready,
    Broken,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    Running,
    Missing,
    NoSource,
    SourceMissing,
    SourceBad,
    BadValue,
    Files(String),
}

impl Refusal {
    pub(crate) fn code(&self) -> &'static str {
        match self {
            Refusal::Running => "running",
            Refusal::Missing => "missing",
            Refusal::NoSource => "no_source",
            Refusal::SourceMissing => "source_missing",
            Refusal::SourceBad => "source_bad",
            Refusal::BadValue => "bad_value",
            Refusal::Files(_) => "files",
        }
    }

    pub(crate) fn detail(&self) -> Option<&str> {
        match self {
            Refusal::Files(detail) => Some(detail),
            _ => None,
        }
    }
}

fn files(error: impl std::fmt::Display) -> Refusal {
    Refusal::Files(error.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct PackInfo {
    pub lines: Vec<u64>,
    pub size: u64,
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    data.get(at..at + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub(crate) fn pack_lines(file: &mut (impl Read + Seek), len: u64) -> Option<Vec<u64>> {
    let mut head = [0u8; HEADER];
    file.seek(SeekFrom::Start(0)).ok()?;
    file.read_exact(&mut head).ok()?;
    if &head[..8] != MAGIC
        || u32_at(&head, 8)? != PACK_VERSION
        || u64::from(u32_at(&head, 48)?) != len
    {
        return None;
    }
    let count = u32_at(&head, 16)? as usize;
    let table = u64::from(u32_at(&head, 20)?);
    if count == 0 || count > MAX_LEVELS {
        return None;
    }
    let mut rows = vec![0u8; count * LEVEL_RECORD];
    if table.checked_add(rows.len() as u64)? > len {
        return None;
    }
    file.seek(SeekFrom::Start(table)).ok()?;
    file.read_exact(&mut rows).ok()?;
    let mut lines = Vec::with_capacity(LEVELS.len().max(count));
    for row in rows.chunks_exact(LEVEL_RECORD) {
        let n = u64::from(u32_at(row, 0)?);
        let entries = u64::from(u32_at(row, 4)?);
        let strings = u64::from(u32_at(row, 8)?);
        let size = u64::from(u32_at(row, 12)?);
        if entries + n * ENTRY > len || strings + size > len {
            return None;
        }
        lines.push(n);
    }
    lines.resize(lines.len().max(LEVELS.len()), 0);
    Some(lines)
}

pub(crate) fn read_pack(path: &Path) -> Result<PackInfo, Problem> {
    let mut file = fs::File::open(path).map_err(|_| Problem::PackMissing)?;
    let size = file.metadata().map_err(|_| Problem::PackBad)?.len();
    let lines = pack_lines(&mut file, size).ok_or(Problem::PackBad)?;
    Ok(PackInfo { lines, size })
}

fn dll_ok(path: &Path) -> Result<(), Problem> {
    let mut file = fs::File::open(path).map_err(|_| Problem::DllMissing)?;
    let mut mark = [0u8; 2];
    file.read_exact(&mut mark).map_err(|_| Problem::DllBad)?;
    if &mark == b"MZ" {
        Ok(())
    } else {
        Err(Problem::DllBad)
    }
}

pub(crate) fn present(dir: &Path) -> bool {
    dir.join(DLL).is_file() || dir.join(PACK).is_file()
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Settings {
    pub enabled: bool,
    pub level: &'static str,
    pub subtitles: bool,
    pub align: bool,
    pub labels: bool,
    pub font: bool,
    pub font_probe: bool,
    pub subtitle_line_em: f64,
    pub log_movies: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            enabled: true,
            level: LEVELS[0],
            subtitles: true,
            align: false,
            labels: true,
            font: true,
            font_probe: true,
            subtitle_line_em: f64::from(LINE_DEFAULT),
            log_movies: false,
        }
    }
}

fn flag(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

fn level_of(value: &str) -> Option<&'static str> {
    let level = value
        .trim()
        .to_ascii_lowercase()
        .replace(['+', '-', '_', ' '], "");
    match level.as_str() {
        "18plus" | "18" | "full" => Some(LEVELS[0]),
        "medium" | "mid" => Some(LEVELS[1]),
        "clean" | "cute" | "light" => Some(LEVELS[2]),
        _ => None,
    }
}

fn skipped(line: &str) -> bool {
    line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[')
}

fn flag_slot<'a>(s: &'a mut Settings, key: &str) -> Option<&'a mut bool> {
    Some(match key {
        "enabled" => &mut s.enabled,
        "subtitles" => &mut s.subtitles,
        "align" => &mut s.align,
        "labels" => &mut s.labels,
        "font" => &mut s.font,
        "font_probe" => &mut s.font_probe,
        "log_movies" => &mut s.log_movies,
        _ => return None,
    })
}

pub(crate) fn parse(text: &str) -> Settings {
    let mut s = Settings::default();
    for raw in text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if skipped(line) {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = value.trim();
        if let Some(slot) = flag_slot(&mut s, &key) {
            if let Some(on) = flag(value) {
                *slot = on;
            }
        } else if key == "level" {
            if let Some(level) = level_of(value) {
                s.level = level;
            }
        } else if key == "subtitle_line_em" {
            if let Some(size) = value
                .parse::<f64>()
                .ok()
                .filter(|x| (8.0..=200.0).contains(x))
            {
                s.subtitle_line_em = size;
            }
        }
    }
    s
}

pub(crate) fn with_value(text: &str, key: &str, value: &str) -> String {
    let eol = if text.contains("\r\n") || !text.contains('\n') {
        "\r\n"
    } else {
        "\n"
    };
    let mut found = false;
    let mut out: Vec<String> = text
        .lines()
        .map(|raw| {
            let line = raw.trim().trim_start_matches('\u{feff}');
            let same = !skipped(line)
                && line
                    .split_once('=')
                    .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key));
            if same {
                found = true;
                let bom = if raw.starts_with('\u{feff}') {
                    "\u{feff}"
                } else {
                    ""
                };
                format!("{bom}{key}={value}")
            } else {
                raw.to_owned()
            }
        })
        .collect();
    if !found {
        out.push(format!("{key}={value}"));
    }
    let mut joined = out.join(eol);
    joined.push_str(eol);
    joined
}

pub(crate) fn value_for(key: &str, value: &str) -> Result<String, Refusal> {
    if FLAGS.contains(&key) {
        return flag(value)
            .map(|on| if on { "1" } else { "0" }.to_owned())
            .ok_or(Refusal::BadValue);
    }
    match key {
        "subtitle_line_em" => value
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|size| (LINE_MIN..=LINE_MAX).contains(size))
            .map(|size| size.to_string())
            .ok_or(Refusal::BadValue),
        _ => Err(Refusal::BadValue),
    }
}

pub(crate) fn set(mods: &Path, key: &str, value: &str, running: bool) -> Result<(), Refusal> {
    if running {
        return Err(Refusal::Running);
    }
    let value = value_for(key, value)?;
    if !mods.join(DLL).is_file() {
        return Err(Refusal::Missing);
    }
    let path = mods.join(INI);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => DEFAULT_INI.to_owned(),
        Err(error) => return Err(files(error)),
    };
    let text = with_value(&with_value(&text, key, &value), "level", LEVEL);
    fs::write(&path, text).map_err(files)
}

pub(crate) fn turn_off(dirs: &[PathBuf]) -> Vec<PathBuf> {
    dirs.iter()
        .filter(|dir| {
            dir.join(DLL).is_file()
                && fs::read_to_string(dir.join(INI))
                    .map(|text| parse(&text).enabled)
                    .unwrap_or(true)
                && set(dir, "enabled", "0", false).is_ok()
        })
        .cloned()
        .collect()
}

pub(crate) fn check_folder(dir: &Path) -> Result<PackInfo, Refusal> {
    if !dir.is_dir() {
        return Err(Refusal::SourceMissing);
    }
    let shown = |problem: Problem| match problem {
        Problem::DllMissing | Problem::PackMissing | Problem::FolderMissing => {
            Refusal::SourceMissing
        }
        Problem::DllBad | Problem::PackBad => Refusal::SourceBad,
    };
    dll_ok(&dir.join(DLL)).map_err(shown)?;
    read_pack(&dir.join(PACK)).map_err(shown)
}

fn copy_stamped(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::copy(from, to)?;
    if let Ok(at) = fs::metadata(from).and_then(|meta| meta.modified()) {
        fs::OpenOptions::new()
            .write(true)
            .open(to)?
            .set_modified(at)?;
    }
    Ok(())
}

pub(crate) fn install(from: &Path, mods: &Path, running: bool) -> Result<(), Refusal> {
    if running {
        return Err(Refusal::Running);
    }
    check_folder(from)?;
    fs::create_dir_all(mods).map_err(files)?;
    let staged: Vec<(PathBuf, PathBuf)> = [PACK, DLL]
        .into_iter()
        .map(|name| (mods.join(format!("{name}.new")), mods.join(name)))
        .collect();
    let clean = || {
        for (temp, _) in &staged {
            let _ = fs::remove_file(temp);
        }
    };
    for ((temp, _), name) in staged.iter().zip([PACK, DLL]) {
        if let Err(error) = copy_stamped(&from.join(name), temp) {
            clean();
            return Err(files(error));
        }
    }
    for (temp, target) in &staged {
        if let Err(error) = fs::rename(temp, target) {
            clean();
            return Err(files(error));
        }
    }
    let ini = mods.join(INI);
    let kept = ini.is_file();
    let text = if kept {
        fs::read_to_string(&ini).map_err(files)?
    } else {
        fs::read_to_string(from.join(INI))
            .ok()
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_INI.to_owned())
    };
    let fixed = with_value(&text, "level", LEVEL);
    if !kept || fixed != text {
        fs::write(&ini, fixed).map_err(files)?;
    }
    Ok(())
}

fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fs::copy(from, to)?;
    fs::remove_file(from)
}

pub(crate) fn remove(
    mods: &Path,
    backup: &Path,
    running: bool,
) -> Result<Option<PathBuf>, Refusal> {
    if running {
        return Err(Refusal::Running);
    }
    let found: Vec<&str> = [DLL, PACK, INI, LOG]
        .into_iter()
        .filter(|name| mods.join(name).is_file())
        .collect();
    if found.is_empty() {
        return Ok(None);
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut to = backup.join(stamp.to_string());
    let mut n = 1;
    while to.exists() {
        to = backup.join(format!("{stamp}-{n}"));
        n += 1;
    }
    fs::create_dir_all(&to).map_err(files)?;
    for name in found {
        move_file(&mods.join(name), &to.join(name)).map_err(files)?;
    }
    Ok(Some(to))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Folder(PathBuf),
    Release(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SourceKind {
    Folder,
    Release,
}

pub(crate) fn source(folder: Option<PathBuf>) -> Option<Source> {
    folder
        .map(Source::Folder)
        .or_else(|| RELEASES.map(|repo| Source::Release(repo.to_owned())))
}

impl Source {
    pub(crate) fn files(&self, data: &Path) -> Result<PathBuf, Refusal> {
        match self {
            Source::Folder(dir) => Ok(dir.clone()),
            Source::Release(repo) => fetch(repo, &data.join("release")),
        }
    }
}

fn get(url: &str, cap: u64) -> Result<Vec<u8>, Refusal> {
    let response = crate::net::agent()
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(Duration::from_secs(300))
        .call()
        .map_err(files)?;
    let bytes = crate::net::capped(response, cap).map_err(files)?;
    if bytes.len() as u64 > cap {
        return Err(Refusal::SourceBad);
    }
    Ok(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn pick_release(
    list: Vec<crate::dvr_mod_install::Release>,
) -> Option<crate::dvr_mod_install::Release> {
    list.into_iter()
        .find(|r| r.tag_name.starts_with(RELEASE_PREFIX))
}

fn releases(repo: &str) -> Result<Vec<crate::dvr_mod_install::Release>, Refusal> {
    let url = format!("https://api.github.com/repos/{repo}/releases?per_page=50");
    let body =
        crate::github::get(&url, 4 << 20).map_err(|error| Refusal::Files(format!("{error:?}")))?;
    serde_json::from_slice(&body).map_err(|_| Refusal::SourceBad)
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Pack {
    tag: String,
    dll: String,
    pack: String,
    notes: String,
    date: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Packs {
    at: u64,
    list: Vec<Pack>,
}

const PACKS_EVERY: u64 = 3 * 60 * 60;
const PACKS_RETRY: u64 = 20 * 60;

fn packs_file(data: &Path) -> PathBuf {
    data.join("packs.json")
}

fn packs_of(list: Vec<crate::dvr_mod_install::Release>) -> Vec<Pack> {
    list.into_iter()
        .filter(|r| r.tag_name.starts_with(RELEASE_PREFIX))
        .filter_map(|r| {
            let digest = |name: &str| {
                r.assets
                    .iter()
                    .find(|a| a.name.eq_ignore_ascii_case(name))?
                    .digest
                    .as_deref()?
                    .strip_prefix("sha256:")
                    .map(str::to_ascii_lowercase)
            };
            Some(Pack {
                dll: digest(DLL)?,
                pack: digest(PACK)?,
                notes: r.body.clone().unwrap_or_default(),
                date: r.published_at.clone(),
                tag: r.tag_name,
            })
        })
        .collect()
}

fn known_packs(data: &Path) -> Packs {
    fs::read_to_string(packs_file(data))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub(crate) fn look_for_packs(data: &Path, now: u64) {
    let Some(Source::Release(repo)) = source(remembered(data)) else {
        return;
    };
    let mut known = known_packs(data);
    if known.at <= now && now - known.at < PACKS_EVERY {
        return;
    }
    known.at = now;
    match releases(&repo) {
        Ok(list) => known.list = packs_of(list),
        Err(_) => known.at = now.saturating_sub(PACKS_EVERY - PACKS_RETRY),
    }
    if let Ok(text) = serde_json::to_string(&known) {
        let _ = fs::create_dir_all(data);
        let _ = fs::write(packs_file(data), text);
    }
}

fn sha_of(path: &Path) -> Option<String> {
    type Known = BTreeMap<PathBuf, (u64, Option<SystemTime>, String)>;
    static KNOWN: Mutex<Known> = Mutex::new(BTreeMap::new());
    let size = fs::metadata(path).ok()?.len();
    let time = modified(path);
    if let Some((s, t, sha)) = KNOWN.lock().unwrap().get(path) {
        if *s == size && *t == time {
            return Some(sha.clone());
        }
    }
    let mut file = fs::File::open(path).ok()?;
    let mut context = ring::digest::Context::new(&ring::digest::SHA256);
    let mut chunk = vec![0u8; 1 << 20];
    loop {
        match file.read(&mut chunk).ok()? {
            0 => break,
            read => context.update(&chunk[..read]),
        }
    }
    let sha = hex(context.finish().as_ref());
    KNOWN
        .lock()
        .unwrap()
        .insert(path.to_path_buf(), (size, time, sha.clone()));
    Some(sha)
}

fn update_among(packs: &[Pack], mods: &Path) -> Option<crate::dvr_mod_engine::Update> {
    let newest = packs.first()?;
    let (dll, pack) = (sha_of(&mods.join(DLL))?, sha_of(&mods.join(PACK))?);
    let at = packs.iter().position(|p| p.pack == pack && p.dll == dll)?;
    (at > 0).then(|| crate::dvr_mod_engine::Update {
        id: "dvrArabic".into(),
        key: String::new(),
        tag: packs[at].tag.clone(),
        latest: newest.tag.clone(),
        notes: newest.notes.clone(),
        date: newest.date.clone(),
    })
}

pub(crate) fn pack_update(data: &Path, mods: &Path) -> Option<crate::dvr_mod_engine::Update> {
    if !matches!(source(remembered(data)), Some(Source::Release(_))) || !present(mods) {
        return None;
    }
    update_among(&known_packs(data).list, mods)
}

fn fetch(repo: &str, into: &Path) -> Result<PathBuf, Refusal> {
    let list = releases(repo)?;
    let release = pick_release(list).ok_or(Refusal::SourceMissing)?;
    let tag: String = release
        .tag_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    let dir = into.join(if tag.is_empty() { "latest" } else { &tag });
    fs::create_dir_all(&dir).map_err(files)?;
    for name in [DLL, PACK, INI] {
        let Some(asset) = release
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(name))
        else {
            if name == INI {
                continue;
            }
            return Err(Refusal::SourceMissing);
        };
        let bytes = get(&asset.browser_download_url, RELEASE_CAP)?;
        if let Some(want) = asset
            .digest
            .as_deref()
            .and_then(|d| d.strip_prefix("sha256:"))
        {
            let got = hex(ring::digest::digest(&ring::digest::SHA256, &bytes).as_ref());
            if !got.eq_ignore_ascii_case(want) {
                return Err(Refusal::SourceBad);
            }
        }
        fs::write(dir.join(name), &bytes).map_err(files)?;
    }
    check_folder(&dir)?;
    Ok(dir)
}

pub(crate) fn data_dir() -> PathBuf {
    crate::launcher::workspace().join("dvr-arabic")
}

fn source_file(data: &Path) -> PathBuf {
    data.join("source.json")
}

pub(crate) fn remembered(data: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(source_file(data)).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let folder = value.get("folder")?.as_str()?.trim();
    (!folder.is_empty()).then(|| PathBuf::from(folder))
}

pub(crate) fn remember(data: &Path, folder: &Path) -> Result<(), Refusal> {
    fs::create_dir_all(data).map_err(files)?;
    let text = serde_json::json!({ "folder": folder.display().to_string() }).to_string();
    fs::write(source_file(data), text).map_err(files)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct FileInfo {
    pub name: &'static str,
    pub present: bool,
    pub size: u64,
    pub modified: Option<u64>,
}

fn secs(at: SystemTime) -> Option<u64> {
    at.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

fn file_info(dir: &Path, name: &'static str) -> FileInfo {
    match fs::metadata(dir.join(name)) {
        Ok(meta) if meta.is_file() => FileInfo {
            name,
            present: true,
            size: meta.len(),
            modified: meta.modified().ok().and_then(secs),
        },
        _ => FileInfo {
            name,
            present: false,
            size: 0,
            modified: None,
        },
    }
}

type HashKey = (PathBuf, u64, u128);

static HASHES: Mutex<BTreeMap<HashKey, [u8; 32]>> = Mutex::new(BTreeMap::new());

fn fingerprint(path: &Path) -> Option<[u8; 32]> {
    let meta = fs::metadata(path).ok()?;
    let at = meta
        .modified()
        .ok()
        .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    let key = (path.to_path_buf(), meta.len(), at);
    if let Some(hash) = HASHES.lock().unwrap().get(&key) {
        return Some(*hash);
    }
    let mut hasher = blake3::Hasher::new();
    hasher.update_reader(fs::File::open(path).ok()?).ok()?;
    let hash = *hasher.finalize().as_bytes();
    let mut hashes = HASHES.lock().unwrap();
    if hashes.len() > 64 {
        hashes.clear();
    }
    hashes.insert(key, hash);
    Some(hash)
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (fs::metadata(a), fs::metadata(b)) {
        (Ok(x), Ok(y)) if x.len() == y.len() => {
            matches!((fingerprint(a), fingerprint(b)), (Some(x), Some(y)) if x == y)
        }
        _ => false,
    }
}

fn modified(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|meta| meta.modified()).ok()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct SourceView {
    pub kind: SourceKind,
    pub place: String,
    pub problem: Option<Problem>,
    pub lines: Vec<u64>,
    pub size: u64,
    pub modified: Option<u64>,
    pub differs: bool,
    pub newer: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct View {
    pub state: State,
    pub problem: Option<Problem>,
    pub folder: String,
    pub files: Vec<FileInfo>,
    pub lines: Vec<u64>,
    pub settings: Settings,
    pub own_settings: bool,
    pub source: Option<SourceView>,
    pub running: bool,
    pub enma: Option<bool>,
    pub levels: [&'static str; 3],
    pub line_min: u32,
    pub line_max: u32,
    pub line_default: u32,
}

fn folder_view(dir: &Path, mods: &Path, installed: bool) -> SourceView {
    let mut view = SourceView {
        kind: SourceKind::Folder,
        place: dir.display().to_string(),
        problem: None,
        lines: vec![0; LEVELS.len()],
        size: 0,
        modified: None,
        differs: false,
        newer: false,
    };
    if !dir.is_dir() {
        view.problem = Some(Problem::FolderMissing);
        return view;
    }
    let pack = read_pack(&dir.join(PACK));
    view.problem = dll_ok(&dir.join(DLL))
        .err()
        .or(pack.as_ref().err().copied());
    if let Ok(pack) = &pack {
        view.lines = pack.lines.clone();
        view.size = pack.size;
    }
    view.modified = [DLL, PACK]
        .iter()
        .filter_map(|name| modified(&dir.join(name)).and_then(secs))
        .max();
    if installed && view.problem.is_none() {
        for name in [DLL, PACK] {
            let (theirs, ours) = (dir.join(name), mods.join(name));
            if same_file(&theirs, &ours) {
                continue;
            }
            view.differs = true;
            if let (Some(a), Some(b)) = (modified(&theirs), modified(&ours)) {
                view.newer |= a > b;
            }
        }
    }
    view
}

pub(crate) fn view(
    mods: &Path,
    source: Option<&Source>,
    running: bool,
    enma: Option<bool>,
) -> View {
    let dll = dll_ok(&mods.join(DLL));
    let pack = read_pack(&mods.join(PACK));
    let (state, problem) = match (&dll, &pack) {
        (Ok(()), Ok(_)) => (State::Ready, None),
        (Err(Problem::DllMissing), Err(Problem::PackMissing)) => (State::Missing, None),
        (Err(problem), _) | (_, Err(problem)) => (State::Broken, Some(*problem)),
    };
    let ini = fs::read_to_string(mods.join(INI)).ok();
    let source = source.map(|source| match source {
        Source::Folder(dir) => folder_view(dir, mods, state == State::Ready),
        Source::Release(repo) => SourceView {
            kind: SourceKind::Release,
            place: repo.clone(),
            problem: None,
            lines: vec![0; LEVELS.len()],
            size: 0,
            modified: None,
            differs: false,
            newer: false,
        },
    });
    View {
        state,
        problem,
        folder: mods.display().to_string(),
        files: [DLL, PACK, INI]
            .into_iter()
            .map(|name| file_info(mods, name))
            .collect(),
        lines: pack
            .map(|p| p.lines)
            .unwrap_or_else(|_| vec![0; LEVELS.len()]),
        settings: ini.as_deref().map(parse).unwrap_or_default(),
        own_settings: ini.is_some(),
        source,
        running,
        enma,
        levels: LEVELS,
        line_min: LINE_MIN,
        line_max: LINE_MAX,
        line_default: LINE_DEFAULT,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn root(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dvr-translation-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn an_older_pack_is_found_by_its_files_and_offered_the_newest() {
        let mods = root("pack-update");
        let hex = |bytes: &[u8]| {
            let file = mods.join(format!("{}.bin", String::from_utf8_lossy(bytes)));
            fs::write(&file, bytes).unwrap();
            sha_of(&file).unwrap()
        };
        let release = |tag: &str, dll: &[u8], pack: &[u8]| {
            serde_json::json!({
                "tag_name": tag, "body": "notes", "published_at": "2026-12-20T00:00:00Z",
                "assets": [
                    { "name": DLL, "browser_download_url": "https://x/1", "digest": format!("sha256:{}", hex(dll)) },
                    { "name": PACK, "browser_download_url": "https://x/2", "digest": format!("sha256:{}", hex(pack)) },
                ],
            })
        };
        let list = serde_json::from_value(serde_json::json!([
            release("v0.1.23", b"launcher", b"launcher"),
            release("arabic-3", b"dll", b"pack three"),
            release("arabic-2", b"dll", b"pack two"),
        ]))
        .unwrap();
        let packs = packs_of(list);
        assert_eq!(
            packs.iter().map(|p| p.tag.as_str()).collect::<Vec<_>>(),
            ["arabic-3", "arabic-2"]
        );
        assert!(update_among(&packs, &mods).is_none());
        fs::write(mods.join(DLL), b"dll").unwrap();
        fs::write(mods.join(PACK), b"pack two").unwrap();
        let found = update_among(&packs, &mods).unwrap();
        assert_eq!(
            (found.tag.as_str(), found.latest.as_str()),
            ("arabic-2", "arabic-3")
        );
        fs::write(mods.join(PACK), b"pack three!").unwrap();
        assert!(
            update_among(&packs, &mods).is_none(),
            "a pack built by hand is left alone"
        );
        fs::write(mods.join(PACK), b"pack three").unwrap();
        assert!(update_among(&packs, &mods).is_none());
        let _ = fs::remove_dir_all(&mods);
    }

    fn pack(lines: [u32; 3]) -> Vec<u8> {
        let table = HEADER;
        let mut at = table + 3 * LEVEL_RECORD;
        let mut rows = Vec::new();
        for n in lines {
            let entries = at;
            at += n as usize * ENTRY as usize;
            rows.push((n, entries as u32, at as u32));
        }
        let total = at + 8;
        let mut out = vec![0u8; total];
        out[..8].copy_from_slice(MAGIC);
        out[8..12].copy_from_slice(&PACK_VERSION.to_le_bytes());
        out[12..16].copy_from_slice(&(HEADER as u32).to_le_bytes());
        out[16..20].copy_from_slice(&3u32.to_le_bytes());
        out[20..24].copy_from_slice(&(table as u32).to_le_bytes());
        out[48..52].copy_from_slice(&(total as u32).to_le_bytes());
        for (i, (n, entries, strings)) in rows.into_iter().enumerate() {
            let o = table + i * LEVEL_RECORD;
            out[o..o + 4].copy_from_slice(&n.to_le_bytes());
            out[o + 4..o + 8].copy_from_slice(&entries.to_le_bytes());
            out[o + 8..o + 12].copy_from_slice(&strings.to_le_bytes());
            out[o + 12..o + 16].copy_from_slice(&8u32.to_le_bytes());
        }
        out
    }

    fn lay(dir: &Path, lines: [u32; 3], ini: Option<&str>) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(DLL), b"MZ\x90\x00 dvr arabic").unwrap();
        fs::write(dir.join(PACK), pack(lines)).unwrap();
        if let Some(ini) = ini {
            fs::write(dir.join(INI), ini).unwrap();
        }
    }

    #[test]
    fn the_pack_header_gives_the_lines_of_each_level() {
        let data = pack([197_051, 0, 0]);
        let len = data.len() as u64;
        assert_eq!(
            pack_lines(&mut Cursor::new(data.clone()), len),
            Some(vec![197_051, 0, 0])
        );
        assert_eq!(
            pack_lines(
                &mut Cursor::new(pack([5, 3, 2])),
                pack([5, 3, 2]).len() as u64
            ),
            Some(vec![5, 3, 2])
        );
        assert_eq!(pack_lines(&mut Cursor::new(data.clone()), len + 1), None);
        let mut bad = data.clone();
        bad[0] = b'X';
        assert_eq!(pack_lines(&mut Cursor::new(bad), len), None);
        let mut old = data.clone();
        old[8..12].copy_from_slice(&1u32.to_le_bytes());
        assert_eq!(pack_lines(&mut Cursor::new(old), len), None);
        let mut wide = data.clone();
        wide[16..20].copy_from_slice(&9u32.to_le_bytes());
        assert_eq!(pack_lines(&mut Cursor::new(wide), len), None);
        let mut over = data.clone();
        over[HEADER..HEADER + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(pack_lines(&mut Cursor::new(over), len), None);
        assert_eq!(pack_lines(&mut Cursor::new(data[..40].to_vec()), 40), None);
    }

    #[test]
    #[ignore]
    fn the_built_pack_reads_like_the_mod_reads_it() {
        let path = std::env::var("DVR_ARABIC_PACK").unwrap();
        let info = read_pack(Path::new(&path)).unwrap();
        assert_eq!(info.lines.len(), 3);
        assert!(info.lines[0] > 0);
        assert_eq!(info.size, fs::metadata(&path).unwrap().len());
    }

    #[test]
    fn settings_read_like_the_mod_reads_them() {
        assert_eq!(parse(DEFAULT_INI), Settings::default());
        assert_eq!(parse(""), Settings::default());
        let s = parse("\u{feff}enabled = off\n; note\n[main]\nlevel=Clean\nsubtitles=no\nsubtitle_line_em=40\nalign=maybe\nfont_probe=0\nlog_movies=yes\nwho=me\n");
        assert!(!s.enabled);
        assert_eq!(s.level, "clean");
        assert!(!s.subtitles);
        assert!(!s.align);
        assert!(!s.font_probe);
        assert!(s.log_movies);
        assert_eq!(s.subtitle_line_em, 40.0);
        assert_eq!(parse("level=18+").level, "18plus");
        assert_eq!(parse("level=mid").level, "medium");
        assert_eq!(parse("subtitle_line_em=500").subtitle_line_em, 25.0);
        assert_eq!(parse("level=x\nlevel=medium").level, "medium");
    }

    #[test]
    fn writing_a_setting_keeps_every_line_it_does_not_know() {
        let text = "# mine\r\nenabled=1\r\nlevel=18plus\r\ncolour=blue\r\n\r\n";
        assert_eq!(
            with_value(text, "enabled", "0"),
            "# mine\r\nenabled=0\r\nlevel=18plus\r\ncolour=blue\r\n\r\n"
        );
        assert_eq!(
            with_value("a=1\nb=2", "subtitle_line_em", "40"),
            "a=1\nb=2\nsubtitle_line_em=40\n"
        );
        assert_eq!(with_value("", "font", "0"), "font=0\r\n");
        assert_eq!(
            with_value(
                "\u{feff}Level = medium\r\nx=1\r\nlevel=clean\r\n",
                "level",
                "18plus"
            ),
            "\u{feff}level=18plus\r\nx=1\r\nlevel=18plus\r\n"
        );
        assert_eq!(
            with_value("; level=clean\r\n", "level", "medium"),
            "; level=clean\r\nlevel=medium\r\n"
        );
        let all = with_value(DEFAULT_INI, "align", "1");
        assert_eq!(all.lines().count(), DEFAULT_INI.lines().count());
        assert!(parse(&all).align);
    }

    #[test]
    fn only_values_the_mod_takes_are_written() {
        assert_eq!(value_for("enabled", "off"), Ok("0".into()));
        assert_eq!(value_for("labels", "1"), Ok("1".into()));
        assert_eq!(value_for("level", "18plus"), Err(Refusal::BadValue));
        assert_eq!(value_for("subtitle_line_em", "20"), Ok("20".into()));
        assert_eq!(value_for("subtitle_line_em", "60"), Ok("60".into()));
        assert_eq!(value_for("subtitle_line_em", "19"), Err(Refusal::BadValue));
        assert_eq!(
            value_for("subtitle_line_em", "34.5"),
            Err(Refusal::BadValue)
        );
        assert_eq!(value_for("level", "kids"), Err(Refusal::BadValue));
        assert_eq!(value_for("enabled", "maybe"), Err(Refusal::BadValue));
        assert_eq!(value_for("path", "1"), Err(Refusal::BadValue));
    }

    #[test]
    fn a_setting_is_written_to_the_ini_with_the_one_level() {
        let mods = root("set");
        lay(
            &mods,
            [10, 0, 4],
            Some("enabled=1\r\nlevel=clean\r\nmine=keep\r\n"),
        );
        set(&mods, "enabled", "0", false).unwrap();
        set(&mods, "subtitle_line_em", "48", false).unwrap();
        let text = fs::read_to_string(mods.join(INI)).unwrap();
        assert_eq!(
            text,
            "enabled=0\r\nlevel=18plus\r\nmine=keep\r\nsubtitle_line_em=48\r\n"
        );
        assert_eq!(set(&mods, "level", "clean", false), Err(Refusal::BadValue));
        assert_eq!(fs::read_to_string(mods.join(INI)).unwrap(), text);
        fs::remove_file(mods.join(INI)).unwrap();
        set(&mods, "font", "off", false).unwrap();
        let fresh = parse(&fs::read_to_string(mods.join(INI)).unwrap());
        assert!(!fresh.font && fresh.enabled && fresh.subtitles);
        assert_eq!(fresh.level, LEVEL);
        fs::remove_file(mods.join(DLL)).unwrap();
        assert_eq!(set(&mods, "font", "on", false), Err(Refusal::Missing));
        let _ = fs::remove_dir_all(&mods);
    }

    #[test]
    fn nothing_changes_while_the_game_runs() {
        let base = root("running");
        let (from, mods, backup) = (base.join("dist"), base.join("mods"), base.join("removed"));
        lay(&from, [7, 0, 0], Some(DEFAULT_INI));
        assert_eq!(install(&from, &mods, true), Err(Refusal::Running));
        assert!(!mods.join(DLL).exists());
        install(&from, &mods, false).unwrap();
        let before = fs::read(mods.join(INI)).unwrap();
        assert_eq!(set(&mods, "enabled", "0", true), Err(Refusal::Running));
        assert_eq!(fs::read(mods.join(INI)).unwrap(), before);
        assert_eq!(remove(&mods, &backup, true), Err(Refusal::Running));
        assert!(mods.join(DLL).is_file() && mods.join(PACK).is_file());
        assert!(!backup.exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn install_update_and_remove_from_a_folder() {
        let base = root("install");
        let (from, mods, backup) = (
            base.join("dist"),
            base.join("port").join("mods"),
            base.join("removed"),
        );
        assert_eq!(check_folder(&from), Err(Refusal::SourceMissing));
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join(DLL), b"not a dll").unwrap();
        fs::write(from.join(PACK), pack([3, 0, 0])).unwrap();
        assert_eq!(check_folder(&from), Err(Refusal::SourceBad));
        assert_eq!(install(&from, &mods, false), Err(Refusal::SourceBad));
        assert!(!mods.exists());
        lay(&from, [3, 0, 0], Some("enabled=1\r\nlevel=18plus\r\n"));
        let missing = view(&mods, None, false, None);
        assert_eq!(missing.state, State::Missing);
        assert_eq!(missing.settings, Settings::default());
        assert_eq!(missing.enma, None);
        install(&from, &mods, false).unwrap();
        let ready = view(
            &mods,
            Some(&Source::Folder(from.clone())),
            false,
            Some(true),
        );
        assert_eq!(ready.state, State::Ready);
        assert_eq!(ready.lines, vec![3, 0, 0]);
        assert_eq!(ready.enma, Some(true));
        assert!(ready.own_settings);
        assert!(ready.files.iter().all(|f| f.present));
        let source = ready.source.unwrap();
        assert_eq!(source.lines, vec![3, 0, 0]);
        assert!(!source.differs && !source.newer && source.problem.is_none());
        set(&mods, "align", "0", false).unwrap();
        let ini = fs::read_to_string(mods.join(INI)).unwrap();
        fs::write(mods.join(INI), with_value(&ini, "level", "medium")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        fs::write(from.join(PACK), pack([9, 2, 0])).unwrap();
        let later = view(
            &mods,
            Some(&Source::Folder(from.clone())),
            false,
            Some(false),
        )
        .source
        .unwrap();
        assert!(later.differs && later.newer);
        install(&from, &mods, false).unwrap();
        let updated = view(
            &mods,
            Some(&Source::Folder(from.clone())),
            false,
            Some(false),
        );
        assert_eq!(updated.lines, vec![9, 2, 0]);
        assert!(!updated.settings.align);
        assert_eq!(updated.settings.level, LEVEL);
        assert_eq!(updated.enma, Some(false));
        assert!(!updated.source.unwrap().differs);
        assert!(!mods.join(format!("{PACK}.new")).exists());
        fs::write(mods.join(LOG), b"log").unwrap();
        let kept = remove(&mods, &backup, false).unwrap().unwrap();
        assert!(kept.starts_with(&backup));
        for name in [DLL, PACK, INI, LOG] {
            assert!(!mods.join(name).exists());
            assert!(kept.join(name).is_file());
        }
        assert_eq!(view(&mods, None, false, None).state, State::Missing);
        assert_eq!(remove(&mods, &backup, false), Ok(None));
        install(&from, &mods, false).unwrap();
        assert_eq!(
            fs::read_to_string(mods.join(INI)).unwrap(),
            "enabled=1\r\nlevel=18plus\r\n"
        );
        remove(&mods, &backup, false).unwrap();
        fs::write(from.join(INI), "enabled=1\r\nlevel=clean\r\n").unwrap();
        install(&from, &mods, false).unwrap();
        assert_eq!(
            fs::read_to_string(mods.join(INI)).unwrap(),
            "enabled=1\r\nlevel=18plus\r\n"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn enma_turns_ours_off_only_where_it_is_on() {
        let base = root("off");
        let (on, off, fresh, none) = (
            base.join("on"),
            base.join("off"),
            base.join("fresh"),
            base.join("none"),
        );
        lay(
            &on,
            [4, 0, 0],
            Some("enabled=1\r\nlevel=18plus\r\nalign=1\r\n"),
        );
        lay(&off, [4, 0, 0], Some("enabled=0\r\nlevel=18plus\r\n"));
        lay(&fresh, [4, 0, 0], None);
        fs::create_dir_all(&none).unwrap();
        let before = fs::read(off.join(INI)).unwrap();
        let done = turn_off(&[on.clone(), off.clone(), fresh.clone(), none.clone()]);
        assert_eq!(done, vec![on.clone(), fresh.clone()]);
        assert_eq!(
            fs::read_to_string(on.join(INI)).unwrap(),
            "enabled=0\r\nlevel=18plus\r\nalign=1\r\n"
        );
        let made = parse(&fs::read_to_string(fresh.join(INI)).unwrap());
        assert!(!made.enabled && made.subtitles);
        assert_eq!(fs::read(off.join(INI)).unwrap(), before);
        assert!(!none.join(INI).exists());
        assert!(turn_off(&[on]).is_empty());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn a_half_installed_translation_is_broken_and_says_which_file() {
        let mods = root("broken");
        fs::write(mods.join(DLL), b"MZ").unwrap();
        let v = view(&mods, None, false, None);
        assert_eq!(
            (v.state, v.problem),
            (State::Broken, Some(Problem::PackMissing))
        );
        fs::write(mods.join(PACK), b"DVRAPK01 short").unwrap();
        let v = view(&mods, None, false, None);
        assert_eq!(
            (v.state, v.problem),
            (State::Broken, Some(Problem::PackBad))
        );
        fs::remove_file(mods.join(DLL)).unwrap();
        fs::write(mods.join(PACK), pack([1, 0, 0])).unwrap();
        let v = view(&mods, None, false, None);
        assert_eq!(
            (v.state, v.problem),
            (State::Broken, Some(Problem::DllMissing))
        );
        let gone = view(&mods, Some(&Source::Folder(mods.join("nope"))), false, None);
        assert_eq!(gone.source.unwrap().problem, Some(Problem::FolderMissing));
        let _ = fs::remove_dir_all(&mods);
    }

    #[test]
    fn the_newest_arabic_release_is_picked_over_launcher_releases() {
        let list: Vec<crate::dvr_mod_install::Release> = serde_json::from_str(
            r#"[{"tag_name":"v0.1.19","assets":[]},{"tag_name":"arabic-2","assets":[]},{"tag_name":"arabic-1","assets":[]}]"#,
        )
        .unwrap();
        assert_eq!(
            pick_release(list).map(|r| r.tag_name),
            Some("arabic-2".to_owned())
        );
        let none: Vec<crate::dvr_mod_install::Release> =
            serde_json::from_str(r#"[{"tag_name":"v0.1.19","assets":[]}]"#).unwrap();
        assert!(pick_release(none).is_none());
    }

    #[test]
    fn the_chosen_folder_is_remembered_and_comes_before_releases() {
        let data = root("source");
        assert_eq!(remembered(&data), None);
        assert_eq!(
            source(None),
            RELEASES.map(|r| Source::Release(r.to_owned()))
        );
        remember(&data, Path::new("D:\\dvr-arabic\\dist")).unwrap();
        let folder = remembered(&data).unwrap();
        assert_eq!(folder, PathBuf::from("D:\\dvr-arabic\\dist"));
        assert_eq!(
            source(Some(folder.clone())),
            Some(Source::Folder(folder.clone()))
        );
        assert_eq!(Source::Folder(folder.clone()).files(&data), Ok(folder));
        assert_eq!(Refusal::Files("denied".into()).detail(), Some("denied"));
        assert_eq!(Refusal::Running.code(), "running");
        let _ = fs::remove_dir_all(&data);
    }
}
