use crate::dvr_cars::CarDrop;
use crate::dvr_mod_engine::{self as engine, Step};
use crate::dvr_mod_install::{
    self as inst, read_manifest, save, store, Asset, Family, Installed, Port, Release,
};
use crate::dvr_mod_recipes::{self as book, Dest, Host, Kind, Need};
use crate::dvr_mod_route::{self as route, Entry};
use crate::notify::Ctx;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

pub(crate) const PREFIX: &str = "own-";
const JOB: &str = "own-mod";
const MAX_FILES: usize = 4000;
const MAX_DEPTH: usize = 16;
const MAX_TOTAL: u64 = 2 << 30;
const MAX_SCAN: u64 = 64 << 20;
const MAX_PRESET: usize = 64 << 10;
const MAX_TEXT: usize = 6000;
const MAX_SUMS: u64 = 1 << 20;
const SHOWN: usize = 300;
const LISTED: usize = 80;
const SCAN_FOR: Duration = Duration::from_secs(15 * 60);
const PROGRAMS: &[&str] = &[
    "exe",
    "msi",
    "msp",
    "msix",
    "msixbundle",
    "appx",
    "appxbundle",
    "com",
    "scr",
    "pif",
    "cpl",
    "jar",
    "lnk",
];
const SCRIPTS: &[&str] = &[
    "bat", "cmd", "ps1", "psm1", "psd1", "vbs", "vbe", "jse", "wsf", "wsh", "hta", "reg",
];
const WANTED: &[&str] = &[
    "*.zip",
    "*.asi",
    "*.dll",
    "*.luau",
    "*.addon64",
    "*.addon",
    "*.ini",
];
const CONFIG: &[&str] = &["ini", "json", "cfg", "toml", "yaml", "yml", "txt", "xml"];
const CODE: &[&str] = &["dll", "asi", "luau", "addon64", "addon"];
const TEXT: &[&str] = &[
    "ini", "txt", "json", "cfg", "toml", "yaml", "yml", "xml", "md", "luau", "lua", "fx", "fxh",
    "log", "csv",
];
const OWN_LOADERS: &[(&str, &str)] = &[
    ("vicehook", "vicehook.dll"),
    ("vise", "vise_core.dll"),
    ("viper", "viper_core.dll"),
    ("scripthookvi", "scripthookvi.dll"),
];

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Check {
    Sums,
    Github,
    Unlisted,
    None,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct Item {
    pub to: Dest,
    pub rel: String,
    pub size: u64,
    pub sha256: String,
    pub replaces: bool,
    pub owner: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct Refused {
    pub name: String,
    pub why: &'static str,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct Listed {
    pub name: String,
    pub size: u64,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Review {
    pub id: String,
    pub name: String,
    pub link: Option<String>,
    pub tag: String,
    pub version: Option<String>,
    pub kind: &'static str,
    pub check: Option<Check>,
    pub files: Vec<Item>,
    pub more: usize,
    pub refused: Vec<Refused>,
    pub left_out: usize,
    pub deps: Vec<String>,
    pub updating: Option<String>,
    pub size: u64,
    pub notes: String,
    pub scan: bool,
    pub scan_error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Unknown {
    pub name: String,
    pub files: Vec<Listed>,
    pub more: usize,
    pub refused: Vec<Refused>,
    pub text_of: Option<String>,
    pub text: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum State {
    Running,
    Review { review: Box<Review> },
    Unknown { unknown: Unknown },
    Car { car: CarDrop },
    Failed { error: String, names: Vec<String> },
    Done { id: String, name: String },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct OwnMod {
    pub id: String,
    pub name: String,
    pub link: Option<String>,
    pub kind: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub added: u64,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct View {
    pub state: Option<State>,
    pub progress: Option<engine::Progress>,
    pub mods: Vec<OwnMod>,
    pub scan: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum Ask {
    Files(Vec<PathBuf>),
    Link(String),
}

#[derive(Debug, PartialEq)]
pub(crate) struct Failure {
    pub error: String,
    pub names: Vec<String>,
}

impl Failure {
    fn named(error: &str, name: impl Into<String>) -> Failure {
        Failure {
            error: error.to_owned(),
            names: vec![name.into()],
        }
    }
}

impl From<String> for Failure {
    fn from(error: String) -> Failure {
        Failure {
            error,
            names: Vec::new(),
        }
    }
}

impl From<&str> for Failure {
    fn from(error: &str) -> Failure {
        Failure::from(error.to_owned())
    }
}

#[derive(Debug)]
enum Payload {
    Disk(BTreeMap<String, PathBuf>),
    Zip(PathBuf),
}

#[derive(Debug)]
struct Gathered {
    name: String,
    entries: Vec<Entry>,
    payload: Payload,
}

#[derive(Debug, PartialEq)]
struct Plan {
    places: Vec<(String, Dest, String)>,
    needs: Vec<Need>,
    dropped: usize,
    refused: Vec<Refused>,
    kind: &'static str,
}

struct Staged {
    file: PathBuf,
    to: Dest,
    rel: String,
    size: u64,
    sha256: String,
}

struct Pending {
    port: Port,
    review: Review,
    staged: Vec<Staged>,
    needs: Vec<Need>,
    sha: String,
    date: Option<String>,
    stage: PathBuf,
}

enum Found {
    Review(Box<Pending>),
    Unknown(Unknown),
    Car(CarDrop),
}

enum Stop {
    Again(Box<Pending>),
    Fail(Failure),
}

static STATES: Mutex<BTreeMap<String, State>> = Mutex::new(BTreeMap::new());
static PENDING: Mutex<BTreeMap<String, Pending>> = Mutex::new(BTreeMap::new());

fn leaf(name: &str) -> &str {
    name.rsplit(['/', '\\']).next().unwrap_or(name)
}

fn ext(name: &str) -> String {
    leaf(name)
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

pub(crate) fn refusal(name: &str) -> Option<&'static str> {
    let kind = ext(name);
    if PROGRAMS.contains(&kind.as_str()) {
        Some("program")
    } else if SCRIPTS.contains(&kind.as_str()) {
        Some("script")
    } else {
        None
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn key_of(port: &Port) -> String {
    engine::job_key(&port.key(), JOB)
}

fn own_dir(port_key: &str) -> PathBuf {
    store().join(port_key).join("own")
}

fn card_path(port_key: &str, id: &str) -> PathBuf {
    own_dir(port_key).join("mods").join(format!("{id}.json"))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn repo_link(text: &str) -> Option<(Host, String)> {
    let text = text.trim().trim_matches(['<', '>', '"', '\'']);
    let text = text.split(['?', '#']).next()?;
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
        .unwrap_or(text);
    if rest.contains("://") || rest.contains('\\') || rest.contains(char::is_whitespace) {
        return None;
    }
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let mut parts = rest.split('/');
    let host = parts.next()?.to_ascii_lowercase();
    let owner = parts.next()?;
    let repo = parts.next()?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    let page = format!("https://{host}/{owner}/{repo}");
    let found = book::host_of(&page)?;
    Some((found, page))
}

fn slug(text: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    out.truncate(80);
    out.trim_end_matches('-').to_owned()
}

fn split_version(stem: &str) -> (String, Option<String>) {
    let stem = stem.trim();
    let Some(at) = stem.rfind(['-', '_', ' ']) else {
        return (stem.to_owned(), None);
    };
    let tail = &stem[at + 1..];
    let plain = tail.strip_prefix(['v', 'V']).unwrap_or(tail);
    let version = plain.starts_with(|c: char| c.is_ascii_digit())
        && plain.chars().all(|c| c.is_ascii_digit() || c == '.');
    let base = stem[..at].trim_end_matches(['-', '_', ' ']);
    if version && !base.is_empty() {
        (base.to_owned(), Some(plain.to_owned()))
    } else {
        (stem.to_owned(), None)
    }
}

fn local_id(name: &str, digest: &str) -> String {
    let base = slug(name);
    if base.is_empty() {
        format!("{PREFIX}local-{}", &digest[..digest.len().min(10)])
    } else {
        format!("{PREFIX}local-{base}")
    }
}

fn link_id(page: &str) -> String {
    let path = crate::dvr_mods::url_key(page);
    let rest = path.split_once('/').map_or(path.as_str(), |(_, r)| r);
    format!("{PREFIX}gh-{}", slug(rest))
}

fn is_link(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

fn stem_of(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() && path.is_file() => stem.to_owned(),
        _ => name,
    }
}

fn add_file(
    files: &mut BTreeMap<String, PathBuf>,
    total: &mut u64,
    rel: String,
    path: PathBuf,
    size: u64,
) -> Result<(), Failure> {
    if files.len() >= MAX_FILES {
        return Err("many".into());
    }
    *total = total.saturating_add(size);
    if *total > MAX_TOTAL {
        return Err("big".into());
    }
    if files.keys().any(|k| k.eq_ignore_ascii_case(&rel)) {
        return Err(Failure::named("twice", rel));
    }
    files.insert(rel, path);
    Ok(())
}

fn walk(
    dir: &Path,
    prefix: &str,
    depth: usize,
    files: &mut BTreeMap<String, PathBuf>,
    total: &mut u64,
) -> Result<(), Failure> {
    if depth > MAX_DEPTH {
        return Err("deep".into());
    }
    let mut list: Vec<fs::DirEntry> = fs::read_dir(dir)
        .map_err(|_| Failure::named("missing", prefix))?
        .flatten()
        .collect();
    list.sort_by_key(|e| e.file_name());
    for entry in list {
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = format!("{prefix}/{name}");
        if route::junk(&rel) {
            continue;
        }
        let meta =
            fs::symlink_metadata(entry.path()).map_err(|_| Failure::named("missing", &*rel))?;
        if is_link(&meta) {
            return Err(Failure::named("link", rel));
        }
        if meta.is_dir() {
            walk(&entry.path(), &rel, depth + 1, files, total)?;
        } else if meta.is_file() {
            add_file(files, total, rel, entry.path(), meta.len())?;
        }
    }
    Ok(())
}

fn zip_entries(path: &Path) -> Result<Vec<Entry>, Failure> {
    let file = File::open(path).map_err(|_| Failure::named("missing", stem_of(path)))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|_| "badzip")?;
    let mut out = Vec::new();
    let mut total = 0u64;
    for i in 0..zip.len() {
        let entry = zip.by_index_raw(i).map_err(|_| "badzip")?;
        let name = entry.name().map_err(|_| "badzip")?.to_string();
        if entry.is_symlink() {
            return Err(Failure::named("link", name));
        }
        if entry.is_dir() {
            continue;
        }
        if route::safe(&name).is_none() || name.contains('\0') {
            return Err(Failure::named("unsafe", name));
        }
        total = total.saturating_add(entry.size());
        if out.len() >= MAX_FILES {
            return Err("many".into());
        }
        if total > MAX_TOTAL {
            return Err("big".into());
        }
        out.push(Entry {
            name,
            size: entry.size(),
        });
    }
    Ok(out)
}

fn gather(paths: &[PathBuf]) -> Result<Gathered, Failure> {
    if paths.is_empty() {
        return Err("empty".into());
    }
    for path in paths {
        if !path.is_absolute() {
            return Err(Failure::named("unsafe", path.to_string_lossy()));
        }
        let meta =
            fs::symlink_metadata(path).map_err(|_| Failure::named("missing", stem_of(path)))?;
        if is_link(&meta) {
            return Err(Failure::named("link", stem_of(path)));
        }
    }
    let zipped: Vec<&PathBuf> = paths
        .iter()
        .filter(|p| p.is_file() && ext(&p.to_string_lossy()) == "zip")
        .collect();
    if paths.len() == 1 && zipped.len() == 1 {
        let path = paths[0].clone();
        return Ok(Gathered {
            name: stem_of(&path),
            entries: zip_entries(&path)?,
            payload: Payload::Zip(path),
        });
    }
    if !zipped.is_empty() {
        return Err("one_zip".into());
    }
    let mut files: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut total = 0u64;
    for path in paths {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or("unsafe")?;
        let meta = fs::symlink_metadata(path).map_err(|_| Failure::named("missing", &*name))?;
        if meta.is_dir() {
            walk(path, &name, 0, &mut files, &mut total)?;
        } else {
            add_file(&mut files, &mut total, name, path.clone(), meta.len())?;
        }
    }
    if files.is_empty() {
        return Err("empty".into());
    }
    let entries = files
        .iter()
        .map(|(name, path)| Entry {
            name: name.clone(),
            size: fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        })
        .collect();
    Ok(Gathered {
        name: stem_of(&paths[0]),
        entries,
        payload: Payload::Disk(files),
    })
}

struct Reader {
    disk: BTreeMap<String, PathBuf>,
    zip: Option<(zip::ZipArchive<File>, BTreeMap<String, usize>)>,
}

impl Reader {
    fn open(payload: Payload) -> Result<Reader, Failure> {
        match payload {
            Payload::Disk(disk) => Ok(Reader { disk, zip: None }),
            Payload::Zip(path) => {
                let file = File::open(&path).map_err(|_| "badzip")?;
                let mut zip = zip::ZipArchive::new(file).map_err(|_| "badzip")?;
                let mut index = BTreeMap::new();
                for i in 0..zip.len() {
                    let entry = zip.by_index_raw(i).map_err(|_| "badzip")?;
                    index.insert(entry.name().map_err(|_| "badzip")?.to_string(), i);
                }
                Ok(Reader {
                    disk: BTreeMap::new(),
                    zip: Some((zip, index)),
                })
            }
        }
    }

    fn stream(&mut self, name: &str) -> Option<Box<dyn Read + '_>> {
        if let Some(path) = self.disk.get(name) {
            return File::open(path).ok().map(|f| Box::new(f) as Box<dyn Read>);
        }
        let (zip, index) = self.zip.as_mut()?;
        let at = *index.get(name)?;
        zip.by_index(at).ok().map(|e| Box::new(e) as Box<dyn Read>)
    }

    fn text(&mut self, name: &str, cap: usize) -> Option<String> {
        let mut bytes = Vec::new();
        self.stream(name)?
            .take(cap as u64)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.contains(&0) {
            return None;
        }
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    fn copy(&mut self, name: &str, to: &Path, left: &mut u64) -> Result<(u64, String), String> {
        let mut from = self.stream(name).ok_or_else(|| format!("missing:{name}"))?;
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = File::create(to).map_err(|e| e.to_string())?;
        let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
        let mut buffer = vec![0u8; 1 << 20];
        let mut size = 0u64;
        loop {
            let n = from.read(&mut buffer).map_err(|_| "badzip".to_string())?;
            if n == 0 {
                break;
            }
            size += n as u64;
            if size > *left {
                return Err("big".into());
            }
            digest.update(&buffer[..n]);
            out.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
        }
        out.flush().map_err(|e| e.to_string())?;
        *left -= size;
        Ok((size, hex(digest.finish().as_ref())))
    }
}

fn is_preset(name: &str, text: &str) -> bool {
    ext(name) == "ini"
        && !leaf(name).eq_ignore_ascii_case("ReShade.ini")
        && text.lines().any(|line| {
            let line = line.trim_start().to_ascii_lowercase();
            line.starts_with("techniques=") || line.starts_with("techniques =")
        })
}

fn after_part(name: &str, part: &str) -> Option<String> {
    let parts: Vec<&str> = name.split('/').collect();
    let at = parts.iter().position(|p| p.eq_ignore_ascii_case(part))?;
    let rest = parts[at + 1..].join("/");
    (!rest.is_empty()).then_some(rest)
}

fn reshade_plan(kept: &[Entry], text_of: &mut dyn FnMut(&str) -> Option<String>) -> Option<Plan> {
    let mut places = Vec::new();
    let mut dropped = 0usize;
    let mut presets = 0usize;
    let mut shaders = 0usize;
    for e in kept {
        let name = route::safe(&e.name)?;
        let kind = ext(&name);
        if let Some(rest) = after_part(&name, "textures") {
            places.push((
                e.name.clone(),
                Dest::Reshade,
                format!("reshade-shaders/Textures/{rest}"),
            ));
        } else if let Some(rest) = after_part(&name, "shaders") {
            shaders += 1;
            places.push((
                e.name.clone(),
                Dest::Reshade,
                format!("reshade-shaders/Shaders/{rest}"),
            ));
        } else if kind == "fx" || kind == "fxh" {
            shaders += 1;
            places.push((
                e.name.clone(),
                Dest::Reshade,
                format!("reshade-shaders/Shaders/{}", leaf(&name)),
            ));
        } else if kind == "ini" {
            let text = text_of(&e.name)?;
            if !is_preset(&name, &text) {
                return None;
            }
            presets += 1;
            places.push((e.name.clone(), Dest::Reshade, leaf(&name).to_owned()));
        } else if route::is_doc(&name)
            || ["png", "jpg", "jpeg", "gif", "webp", "bmp"].contains(&kind.as_str())
        {
            dropped += 1;
        } else {
            return None;
        }
    }
    if presets + shaders == 0 {
        return None;
    }
    Some(Plan {
        places,
        needs: vec![Need {
            id: "reshade".into(),
            min: None,
        }],
        dropped,
        refused: Vec::new(),
        kind: "reshade",
    })
}

fn kind_of(places: &[(String, Dest, String)], needs: &[Need]) -> &'static str {
    let lower = |r: &str| format!("/{}", r.to_ascii_lowercase());
    if needs.iter().any(|n| n.id == "kerosene")
        || places
            .iter()
            .any(|(_, _, r)| lower(r).contains("/kerosene/addons/"))
    {
        "kerosene"
    } else if places
        .iter()
        .any(|(_, to, r)| *to == Dest::Vise && ext(r) == "asi")
    {
        "vise"
    } else if places.iter().any(|(_, to, _)| *to == Dest::Vise) {
        "vise_scripts"
    } else if places.iter().any(|(_, to, _)| *to == Dest::Reshade) {
        "reshade_addon"
    } else {
        "native"
    }
}

fn plan(
    entries: &[Entry],
    family: Family,
    text_of: &mut dyn FnMut(&str) -> Option<String>,
) -> Result<Plan, Failure> {
    let mut refused = Vec::new();
    let mut kept: Vec<Entry> = Vec::new();
    for e in entries {
        if e.name.ends_with('/') || e.name.ends_with('\\') {
            continue;
        }
        let clean = route::safe(&e.name).ok_or_else(|| Failure::named("unsafe", &*e.name))?;
        if route::junk(&clean) {
            continue;
        }
        match refusal(&clean) {
            Some(why) => refused.push(Refused { name: clean, why }),
            None => kept.push(e.clone()),
        }
    }
    if kept.is_empty() {
        return Err(if refused.is_empty() {
            "nothing".into()
        } else {
            Failure {
                error: "programs".into(),
                names: refused.into_iter().map(|r| r.name).collect(),
            }
        });
    }
    if let Some(mut found) = reshade_plan(&kept, text_of) {
        found.refused = refused;
        return Ok(found);
    }
    let left =
        |refused: &[Refused]| -> Vec<String> { refused.iter().map(|r| r.name.clone()).collect() };
    let routed = if kept.len() == 1 {
        route::raw(leaf(&kept[0].name), family)
    } else {
        route::zip(&kept, family)
    };
    let found = match routed {
        Ok(found) => found,
        Err(error) if error == "nothing" => {
            return Err(Failure {
                error,
                names: left(&refused),
            })
        }
        Err(error) => return Err(error.into()),
    };
    if found.kind != Kind::Files {
        return Err(Failure {
            error: "programs".into(),
            names: found.run.into_iter().collect(),
        });
    }
    let mut places: Vec<(String, Dest, String)> = Vec::new();
    for p in found.places {
        let from = p.from.unwrap_or_else(|| kept[0].name.clone());
        if let Some(why) = refusal(&p.rel) {
            refused.push(Refused { name: from, why });
            continue;
        }
        if places
            .iter()
            .any(|(_, to, rel)| *to == p.to && rel.eq_ignore_ascii_case(&p.rel))
        {
            continue;
        }
        places.push((from, p.to, p.rel));
    }
    if places.is_empty() {
        return Err(Failure {
            error: "nothing".into(),
            names: left(&refused),
        });
    }
    let kind = kind_of(&places, &found.needs);
    Ok(Plan {
        places,
        needs: found.needs,
        dropped: found.dropped.len(),
        refused,
        kind,
    })
}

fn target(port: &Port, to: Dest, rel: &str) -> Result<PathBuf, String> {
    let base = port.dir(to).ok_or(match to {
        Dest::Game => "game",
        _ => "port",
    })?;
    let rel = inst::safe_rel(rel).ok_or("unsafe")?;
    Ok(base.join(rel))
}

fn stage(
    reader: &mut Reader,
    places: &[(String, Dest, String)],
    dir: &Path,
    key: &str,
) -> Result<Vec<Staged>, Failure> {
    let _ = fs::remove_dir_all(dir);
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut left = MAX_TOTAL;
    let total = places.len() as u64;
    let mut out = Vec::new();
    for (n, (from, to, rel)) in places.iter().enumerate() {
        engine::set_progress(key, "read", n as u64, total, None);
        let name = leaf(rel);
        let name = if inst::plain_file_name(name) {
            name.to_owned()
        } else {
            format!("file.{}", ext(rel))
        };
        let file = dir.join(n.to_string()).join(name);
        let (size, sha256) = reader.copy(from, &file, &mut left)?;
        out.push(Staged {
            file,
            to: *to,
            rel: rel.clone(),
            size,
            sha256,
        });
    }
    Ok(out)
}

fn binary_needs(staged: &[Staged]) -> Vec<Need> {
    let shipped: Vec<String> = staged
        .iter()
        .map(|s| leaf(&s.rel).to_ascii_lowercase())
        .collect();
    let mut out: Vec<Need> = Vec::new();
    for s in staged
        .iter()
        .filter(|s| matches!(ext(&s.rel).as_str(), "dll" | "asi"))
    {
        let mut bytes = Vec::new();
        if File::open(&s.file)
            .and_then(|f| f.take(MAX_SCAN).read_to_end(&mut bytes))
            .is_err()
        {
            continue;
        }
        for n in route::needs_in_binary(&bytes) {
            let own = OWN_LOADERS
                .iter()
                .find(|(id, _)| *id == n.id)
                .map(|(_, file)| *file)
                .unwrap_or_default();
            if !shipped.iter().any(|s| s == own) && !out.iter().any(|m| m.id == n.id) {
                out.push(n);
            }
        }
    }
    out
}

fn combined(staged: &[Staged]) -> String {
    let mut lines: Vec<String> = staged
        .iter()
        .map(|s| format!("{}  {}\n", s.sha256, s.rel.to_ascii_lowercase()))
        .collect();
    lines.sort();
    let digest = ring::digest::digest(&ring::digest::SHA256, lines.concat().as_bytes());
    hex(digest.as_ref())
}

struct Meta {
    id: String,
    name: String,
    link: Option<String>,
    tag: String,
    version: Option<String>,
    notes: String,
    date: Option<String>,
    check: Option<Check>,
    sha: Option<String>,
}

fn is_sums(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("sha256")
        || lower.starts_with("checksums")
        || lower.ends_with(".sha256")
        || lower.ends_with(".sha256sum")
}

fn small_text(host: &Host, asset: &Asset) -> Option<String> {
    inst::sources(host, asset).iter().find_map(|url| {
        if !inst::from_mod_host(url) {
            return None;
        }
        let response = crate::net::agent()
            .get(url)
            .set("User-Agent", crate::brand::USER_AGENT)
            .timeout(Duration::from_secs(60))
            .call()
            .ok()?;
        let bytes = crate::net::capped(response, MAX_SUMS).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    })
}

fn sums_for(text: &str, list: &str, asset: &str) -> Option<String> {
    if let Some(found) = inst::sums_lookup(text, asset) {
        return Some(found);
    }
    let lower = list.to_ascii_lowercase();
    let mine = lower.starts_with(&asset.to_ascii_lowercase());
    let first = text.split_whitespace().next()?;
    (mine && first.len() == 64 && first.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| first.to_ascii_lowercase())
}

pub(crate) fn checked(
    listed: Option<&str>,
    lists: bool,
    digest: Option<&str>,
    got: &str,
) -> Result<Check, Failure> {
    let digest = digest
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(str::to_ascii_lowercase);
    match listed {
        Some(want) if want.eq_ignore_ascii_case(got) => Ok(Check::Sums),
        Some(_) => Err("sha".into()),
        None => {
            if digest.as_deref().is_some_and(|d| d != got) {
                return Err("sha".into());
            }
            Ok(if lists {
                Check::Unlisted
            } else if digest.is_some() {
                Check::Github
            } else {
                Check::None
            })
        }
    }
}

fn verify(host: &Host, release: &Release, asset: &Asset, got: &str) -> Result<Check, Failure> {
    let mut lists: Vec<&Asset> = release.assets.iter().filter(|a| is_sums(&a.name)).collect();
    let own = asset.name.to_ascii_lowercase();
    lists.sort_by_key(|a| !a.name.to_ascii_lowercase().starts_with(&own));
    let mut listed = None;
    for list in &lists {
        if let Some(text) = small_text(host, list) {
            if let Some(found) = sums_for(&text, &list.name, &asset.name) {
                listed = Some(found);
                break;
            }
        }
    }
    checked(
        listed.as_deref(),
        !lists.is_empty(),
        asset.digest.as_deref(),
        got,
    )
}

fn from_link(port: &Port, link: &str, key: &str) -> Result<(Gathered, Meta), Failure> {
    let (host, page) = repo_link(link).ok_or("notlink")?;
    engine::set_progress(key, "check", 0, 0, None);
    let release = inst::latest(&host)?;
    let names: Vec<&str> = release.assets.iter().map(|a| a.name.as_str()).collect();
    let patterns: Vec<String> = WANTED.iter().map(|s| (*s).to_owned()).collect();
    let repo_name = page.rsplit('/').next();
    let mut chosen = None;
    let mut last: Option<Failure> = None;
    for at in book::pick_all(&names, &patterns, &[], Some(port.family), repo_name) {
        let a = &release.assets[at];
        if !inst::plain_file_name(&a.name) || is_sums(&a.name) {
            continue;
        }
        if ext(&a.name) == "zip" && a.size > 0 {
            if let Some(list) = route::list_remote(&inst::sources(&host, a), a.size) {
                if let Err(f) = plan(&list, port.family, &mut |_| None) {
                    if matches!(f.error.as_str(), "family" | "programs" | "unsafe") {
                        last = Some(f);
                        continue;
                    }
                }
            }
        }
        chosen = Some(at);
        break;
    }
    let Some(at) = chosen else {
        if let Some(f) = last {
            return Err(f);
        }
        let programs: Vec<String> = release
            .assets
            .iter()
            .filter(|a| refusal(&a.name).is_some())
            .map(|a| a.name.clone())
            .collect();
        if !programs.is_empty() {
            return Err(Failure {
                error: "programs".into(),
                names: programs,
            });
        }
        if release
            .assets
            .iter()
            .any(|a| matches!(ext(&a.name).as_str(), "7z" | "rar"))
        {
            return Err("archive".into());
        }
        return Err(format!("noasset:{}", release.tag_name).into());
    };
    let asset = &release.assets[at];
    let dir = own_dir(&port.key()).join("download");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(&asset.name);
    let total = asset.size;
    let got = inst::download_first(
        &inst::sources(&host, asset),
        &path,
        engine::MAX_DOWNLOAD,
        &|done, all| engine::set_download(key, &asset.name, done, all.unwrap_or(total), None),
    )?;
    engine::set_progress(key, "check", 0, 0, None);
    let check = match verify(&host, &release, asset, &got) {
        Ok(check) => check,
        Err(f) => {
            let _ = fs::remove_file(&path);
            return Err(f);
        }
    };
    let mut gathered = gather(std::slice::from_ref(&path))?;
    let name = repo_name.unwrap_or(&gathered.name).to_owned();
    gathered.name = name.clone();
    Ok((
        gathered,
        Meta {
            id: link_id(&page),
            name,
            link: Some(page),
            tag: release.tag_name.clone(),
            version: Some(release.tag_name.clone()),
            notes: engine::plain_notes(release.body.as_deref().unwrap_or_default()),
            date: release.published_at.clone(),
            check: Some(check),
            sha: Some(got),
        },
    ))
}

fn unknown_of(
    name: &str,
    entries: &[Entry],
    reader: &mut Reader,
    refused: Vec<Refused>,
) -> Unknown {
    let files: Vec<Listed> = entries
        .iter()
        .take(LISTED)
        .map(|e| Listed {
            name: e.name.clone(),
            size: e.size,
        })
        .collect();
    let pick = if entries.len() == 1 {
        entries.first()
    } else {
        entries
            .iter()
            .find(|e| TEXT.contains(&ext(&e.name).as_str()) && !route::junk(&e.name))
    };
    let mut text_of = None;
    let mut text = None;
    if let Some(e) = pick {
        if let Some(found) = reader.text(&e.name, MAX_TEXT * 4) {
            let cut: String = found.chars().take(MAX_TEXT).collect();
            text_of = Some(e.name.clone());
            text = Some(cut);
        }
    }
    Unknown {
        name: name.to_owned(),
        more: entries.len().saturating_sub(files.len()),
        files,
        refused,
        text_of,
        text,
    }
}

fn inspect(port: &Port, ask: &Ask, key: &str) -> Result<Found, Failure> {
    let port_key = port.key();
    let (gathered, meta) = match ask {
        Ask::Files(paths) => {
            engine::set_progress(key, "read", 0, 0, None);
            (gather(paths)?, None)
        }
        Ask::Link(link) => {
            let (gathered, meta) = from_link(port, link, key)?;
            (gathered, Some(meta))
        }
    };
    let Gathered {
        name,
        entries,
        payload,
    } = gathered;
    if meta.is_none() && crate::dvr_cars::looks_like_car(entries.iter().map(|e| e.name.as_str())) {
        return cars_of(&port_key, &name, &entries, payload).map(Found::Car);
    }
    let mut reader = Reader::open(payload)?;
    let planned = plan(&entries, port.family, &mut |n| reader.text(n, MAX_PRESET));
    let planned = match planned {
        Ok(p) => p,
        Err(f) if f.error == "nothing" => {
            let refused = f
                .names
                .iter()
                .filter_map(|n| {
                    refusal(n).map(|why| Refused {
                        name: n.clone(),
                        why,
                    })
                })
                .collect();
            return Ok(Found::Unknown(unknown_of(
                &name,
                &entries,
                &mut reader,
                refused,
            )));
        }
        Err(f) => return Err(f),
    };
    let dir = own_dir(&port_key).join("stage");
    let staged = match stage(&mut reader, &planned.places, &dir, key) {
        Ok(staged) => staged,
        Err(f) => {
            let _ = fs::remove_dir_all(&dir);
            return Err(f);
        }
    };
    drop(reader);
    let digest = combined(&staged);
    let meta = match meta {
        Some(meta) => meta,
        None => {
            let (base, version) = split_version(&name);
            Meta {
                id: local_id(&base, &digest),
                name: base,
                link: None,
                tag: version.clone().unwrap_or_else(|| digest[..12].to_owned()),
                version,
                notes: String::new(),
                date: None,
                check: None,
                sha: None,
            }
        }
    };
    let previous = read_manifest(&port_key, &meta.id);
    let mine: Vec<PathBuf> = previous
        .as_ref()
        .map(|m| m.files.clone())
        .unwrap_or_default();
    let others: Vec<Installed> = inst::manifests(&port_key)
        .into_iter()
        .filter(|m| m.id != meta.id)
        .collect();
    let mut files = Vec::new();
    for s in &staged {
        let path = target(port, s.to, &s.rel)?;
        let ours = mine.iter().any(|m| inst::same_path(m, &path));
        let replaces = path.exists() && !ours;
        let owner = if replaces {
            others
                .iter()
                .find(|o| o.files.iter().any(|f| inst::same_path(f, &path)))
                .map(|o| o.id.clone())
        } else {
            None
        };
        files.push(Item {
            to: s.to,
            rel: s.rel.clone(),
            size: s.size,
            sha256: s.sha256.clone(),
            replaces,
            owner,
        });
    }
    let mut needs = planned.needs.clone();
    for n in binary_needs(&staged) {
        if !needs.iter().any(|m| m.id == n.id) {
            needs.push(n);
        }
    }
    needs.retain(|n| {
        n.id == "reshade"
            || book::recipe(&n.id).is_some_and(|r| r.families().contains(&port.family))
    });
    let deps = engine::missing_needs(&needs, port)?;
    let size = staged.iter().map(|s| s.size).sum();
    let more = files.len().saturating_sub(SHOWN);
    files.sort_by_key(|i| !i.replaces);
    files.truncate(SHOWN);
    let review = Review {
        id: meta.id.clone(),
        name: meta.name.clone(),
        link: meta.link.clone(),
        tag: meta.tag.clone(),
        version: meta.version.clone(),
        kind: planned.kind,
        check: meta.check,
        files,
        more,
        refused: planned.refused,
        left_out: planned.dropped,
        deps,
        updating: previous.map(|m| m.tag),
        size,
        notes: meta.notes.clone(),
        scan: defender().is_some(),
        scan_error: None,
    };
    Ok(Found::Review(Box::new(Pending {
        port: port.clone(),
        review,
        staged,
        needs,
        sha: meta.sha.unwrap_or(digest),
        date: meta.date,
        stage: dir,
    })))
}

fn cars_of(
    port_key: &str,
    name: &str,
    entries: &[Entry],
    payload: Payload,
) -> Result<CarDrop, Failure> {
    let files: Vec<(String, PathBuf)> = match payload {
        Payload::Disk(disk) => disk.into_iter().collect(),
        Payload::Zip(path) => {
            let root = own_dir(port_key).join("cars");
            let _ = fs::remove_dir_all(&root);
            let dir = root.join(now().to_string());
            let mut reader = Reader::open(Payload::Zip(path))?;
            let mut left = MAX_TOTAL;
            let mut out = Vec::new();
            for e in entries {
                let clean =
                    route::safe(&e.name).ok_or_else(|| Failure::named("unsafe", &*e.name))?;
                if route::junk(&clean) || refusal(&clean).is_some() {
                    continue;
                }
                let rel =
                    inst::safe_rel(&clean).ok_or_else(|| Failure::named("unsafe", &*clean))?;
                let to = dir.join(rel);
                reader
                    .copy(&e.name, &to, &mut left)
                    .map_err(Failure::from)?;
                out.push((clean, to));
            }
            out
        }
    };
    crate::dvr_cars::find(name, &files).ok_or_else(|| "nothing".into())
}

pub(crate) fn car_model(port: &Port, at: usize) -> Option<PathBuf> {
    match STATES.lock().unwrap().get(&key_of(port)) {
        Some(State::Car { car }) => car.models.get(at).map(|m| m.path.clone()),
        _ => None,
    }
}

fn clean(port_key: &str) {
    let own = own_dir(port_key);
    let _ = fs::remove_dir_all(own.join("stage"));
    let _ = fs::remove_dir_all(own.join("download"));
}

pub(crate) fn check(port: Port, ask: Ask, ctx: &Ctx) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("windows".into());
    }
    let key = key_of(&port);
    {
        let mut states = STATES.lock().unwrap();
        if matches!(states.get(&key), Some(State::Running)) {
            return Ok(());
        }
        states.insert(key.clone(), State::Running);
    }
    PENDING.lock().unwrap().remove(&key);
    ctx.request_repaint();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let port_key = port.key();
        clean(&port_key);
        let state = match inspect(&port, &ask, &key) {
            Ok(Found::Review(p)) => {
                let review = Box::new(p.review.clone());
                PENDING.lock().unwrap().insert(key.clone(), *p);
                State::Review { review }
            }
            Ok(Found::Unknown(unknown)) => {
                clean(&port_key);
                State::Unknown { unknown }
            }
            Ok(Found::Car(car)) => {
                clean(&port_key);
                State::Car { car }
            }
            Err(f) => {
                clean(&port_key);
                State::Failed {
                    error: crate::report::scrub(&f.error, &[]),
                    names: f
                        .names
                        .iter()
                        .map(|n| crate::report::scrub(n, &[]))
                        .collect(),
                }
            }
        };
        let _ = fs::remove_dir_all(own_dir(&port_key).join("download"));
        engine::clear_progress(&key);
        STATES.lock().unwrap().insert(key, state);
        ctx.request_repaint();
    });
    Ok(())
}

pub(crate) fn install(port: Port, scan: bool, ctx: &Ctx) -> Result<(), String> {
    let key = key_of(&port);
    let mut pending = PENDING.lock().unwrap().remove(&key).ok_or("waiting")?;
    pending.port = port;
    STATES.lock().unwrap().insert(key.clone(), State::Running);
    ctx.request_repaint();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let port_key = pending.port.key();
        let state = match finish(Box::new(pending), scan, &key, &ctx) {
            Ok((id, name)) => State::Done { id, name },
            Err(Stop::Again(p)) => {
                let review = Box::new(p.review.clone());
                PENDING.lock().unwrap().insert(key.clone(), *p);
                State::Review { review }
            }
            Err(Stop::Fail(f)) => {
                clean(&port_key);
                State::Failed {
                    error: crate::report::scrub(&f.error, &[]),
                    names: f.names,
                }
            }
        };
        engine::clear_progress(&key);
        STATES.lock().unwrap().insert(key, state);
        ctx.request_repaint();
    });
    Ok(())
}

pub(crate) fn cancel(port: &Port) {
    let key = key_of(port);
    let running = matches!(STATES.lock().unwrap().get(&key), Some(State::Running));
    if running {
        return;
    }
    PENDING.lock().unwrap().remove(&key);
    STATES.lock().unwrap().remove(&key);
    clean(&port.key());
}

fn finish(mut p: Box<Pending>, scan: bool, key: &str, ctx: &Ctx) -> Result<(String, String), Stop> {
    if scan {
        engine::set_progress(key, "scan", 0, 0, None);
        match defender_scan(&p.stage) {
            Scan::Clean => {}
            Scan::Threat => return Err(Stop::Fail("threat".into())),
            Scan::Failed(code) => {
                p.review.scan_error = Some(code);
                return Err(Stop::Again(p));
            }
        }
    }
    let fail = |e: String| Stop::Fail(Failure::from(e));
    engine::ensure_needs(&p.needs, &p.port, key, ctx).map_err(fail)?;
    let installed = write(&p, key).map_err(fail)?;
    let port_key = p.port.key();
    let card = OwnMod {
        id: installed.id.clone(),
        name: p.review.name.clone(),
        link: p.review.link.clone(),
        kind: p.review.kind.to_owned(),
        version: p.review.version.clone(),
        added: now(),
    };
    let path = card_path(&port_key, &card.id);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(&card) {
        let _ = fs::write(&path, text);
    }
    crate::menu_keys::settle(&p.port);
    let _ = fs::remove_dir_all(&p.stage);
    Ok((card.id, card.name))
}

fn keeps_config(path: &Path) -> bool {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| CONFIG.contains(&e.as_str()))
}

fn write(p: &Pending, key: &str) -> Result<Installed, String> {
    let port = &p.port;
    let port_key = port.key();
    let id = p.review.id.clone();
    if !id.starts_with(PREFIX) {
        return Err("unsafe".into());
    }
    let previous = read_manifest(&port_key, &id);
    let mine: Vec<PathBuf> = previous
        .as_ref()
        .map(|m| m.files.clone())
        .unwrap_or_default();
    let coded = p
        .staged
        .iter()
        .any(|s| CODE.contains(&ext(&s.rel).as_str()));
    let keep = |path: &Path| coded && keeps_config(path);
    let moved = match &previous {
        Some(old) if old.tag != p.review.tag => engine::set_aside(&port_key, &id, old, &keep)?,
        _ => Vec::new(),
    };
    let backup_root = store().join(&port_key).join("backup").join(&id);
    let mut backups = previous
        .as_ref()
        .map(|m| m.backups.clone())
        .unwrap_or_default();
    let first = backups.len();
    let mut written: Vec<PathBuf> = Vec::new();
    let mut created: Vec<PathBuf> = Vec::new();
    let undo = |created: &[PathBuf], backups: &[(PathBuf, PathBuf)]| {
        for path in created {
            let _ = fs::remove_file(path);
            engine::prune(path);
        }
        for (original, saved) in &backups[first..] {
            let _ = fs::copy(saved, original);
        }
        engine::put_back(&port_key, &id, &moved);
    };
    let total = p.staged.len() as u64;
    for (n, s) in p.staged.iter().enumerate() {
        engine::set_progress(key, "write", n as u64, total, None);
        let path = match target(port, s.to, &s.rel) {
            Ok(path) => path,
            Err(e) => {
                undo(&created, &backups);
                return Err(e);
            }
        };
        let ours = mine.iter().any(|m| inst::same_path(m, &path));
        if path.exists() && ours && keep(&path) {
            written.push(path);
            continue;
        }
        if path.exists() && !ours {
            let base = port.dir(s.to).unwrap_or_default();
            let rel = path
                .strip_prefix(&base)
                .map(Path::to_path_buf)
                .unwrap_or_else(|_| PathBuf::from(path.file_name().unwrap_or_default()));
            let saved = backup_root
                .join(format!("{:?}", s.to).to_ascii_lowercase())
                .join(rel);
            let copied = saved
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::copy(&path, &saved).map(|_| ()));
            if let Err(e) = copied {
                undo(&created, &backups);
                return Err(format!("could not keep a copy of {} ({e})", path.display()));
            }
            backups.push((path.clone(), saved));
        }
        if let Some(parent) = path.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                undo(&created, &backups);
                return Err(format!("could not make {} ({e})", parent.display()));
            }
        }
        let fresh = !path.exists();
        let tmp = path.with_file_name(format!(
            "{}.dvr-new",
            path.file_name().unwrap_or_default().to_string_lossy()
        ));
        let copied = fs::copy(&s.file, &tmp)
            .map(|_| ())
            .and_then(|()| engine::replace_file(&tmp, &path));
        if let Err(e) = copied {
            let _ = fs::remove_file(&tmp);
            undo(&created, &backups);
            return Err(format!(
                "could not write {} ({e}): is the game running?",
                path.display()
            ));
        }
        if fresh {
            created.push(path.clone());
        }
        written.push(path);
    }
    for old in mine
        .iter()
        .filter(|m| !written.iter().any(|w| inst::same_path(w, m)))
    {
        if old.is_file() {
            let _ = fs::remove_file(old);
            engine::prune(old);
        }
    }
    if port.family == Family::Darner && p.staged.iter().any(|s| s.to == Dest::Mods) {
        inst::darner_mods_on()?;
    }
    let installed = Installed {
        id: id.clone(),
        tag: p.review.tag.clone(),
        sha256: p.sha.clone(),
        verified: matches!(p.review.check, Some(Check::Sums | Check::Github)),
        family: port.family,
        files: written,
        backups,
        tool: None,
        off: false,
        by: None,
        version: None,
        source: p.review.link.as_deref().map(crate::dvr_mods::url_key),
        kind: Some(Kind::Files),
        parked: Vec::new(),
        uninstall: None,
        needs: p.needs.iter().map(|n| n.id.clone()).collect(),
        date: p.date.clone(),
    };
    save(&port_key, installed.clone())?;
    if let Some(old) = previous {
        if !moved.is_empty() {
            engine::remember_previous(&port_key, &id, old, moved);
        }
    }
    Ok(installed)
}

pub(crate) enum Scan {
    Clean,
    Threat,
    Failed(String),
}

#[cfg(any(windows, test))]
fn version_parts(name: &str) -> Vec<u64> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .map(|p| p.parse().unwrap_or(0))
        .collect()
}

#[cfg(windows)]
fn defender() -> Option<PathBuf> {
    let data = std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
    let platform = data
        .join("Microsoft")
        .join("Windows Defender")
        .join("Platform");
    let newest = fs::read_dir(platform)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("MpCmdRun.exe").is_file())
        .max_by_key(|p| version_parts(&p.file_name().unwrap_or_default().to_string_lossy()));
    newest.map(|p| p.join("MpCmdRun.exe")).or_else(|| {
        let files = std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
        Some(files.join("Windows Defender").join("MpCmdRun.exe")).filter(|p| p.is_file())
    })
}

#[cfg(not(windows))]
fn defender() -> Option<PathBuf> {
    None
}

pub(crate) fn scan_result(code: Option<i32>) -> Scan {
    match code {
        Some(0) => Scan::Clean,
        Some(2) => Scan::Threat,
        Some(other) => Scan::Failed(format!("0x{:08X}", other as u32)),
        None => Scan::Failed("stopped".into()),
    }
}

fn defender_scan(dir: &Path) -> Scan {
    let Some(program) = defender() else {
        return Scan::Failed("missing".into());
    };
    let mut command = std::process::Command::new(program);
    command
        .args(["-Scan", "-ScanType", "3", "-File"])
        .arg(dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    crate::platform::configure_background_command(&mut command);
    let Ok(mut child) = command.spawn() else {
        return Scan::Failed("start".into());
    };
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return scan_result(status.code()),
            Ok(None) if started.elapsed() < SCAN_FOR => {
                std::thread::sleep(Duration::from_millis(300));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Scan::Failed("time".into());
            }
        }
    }
}

fn card(port_key: &str, id: &str) -> Option<OwnMod> {
    let text = fs::read_to_string(card_path(port_key, id)).ok()?;
    serde_json::from_str::<OwnMod>(&text)
        .ok()
        .filter(|c| c.id == id)
}

pub(crate) fn mods(port: &Port) -> Vec<OwnMod> {
    let key = port.key();
    let mut out: Vec<OwnMod> = inst::manifests(&key)
        .into_iter()
        .filter(|m| m.id.starts_with(PREFIX))
        .map(|m| {
            card(&key, &m.id).unwrap_or_else(|| OwnMod {
                id: m.id.clone(),
                name: m.id.trim_start_matches(PREFIX).to_owned(),
                link: m.source.as_ref().map(|s| format!("https://{s}")),
                kind: "native".into(),
                version: None,
                added: 0,
            })
        })
        .collect();
    out.sort_by_key(|m| m.name.to_lowercase());
    out
}

pub(crate) fn view(port: Option<&Port>) -> View {
    let Some(port) = port else {
        return View {
            state: None,
            progress: None,
            mods: Vec::new(),
            scan: false,
        };
    };
    let key = key_of(port);
    View {
        state: STATES.lock().unwrap().get(&key).cloned(),
        progress: engine::progress_of(&key),
        mods: mods(port),
        scan: defender().is_some(),
    }
}

pub(crate) fn run(port: Port, id: &str, step: Step, ctx: &Ctx) -> Result<(), String> {
    let key = port.key();
    if !id.starts_with(PREFIX) || read_manifest(&key, id).is_none() {
        return Err("notinstalled".into());
    }
    match step {
        Step::On | Step::Off => engine::set_on(id, &port, step == Step::On)?,
        Step::Remove => {
            engine::uninstall(id, &port)?;
            let _ = fs::remove_file(card_path(&key, id));
        }
        Step::Rollback => engine::rollback(id, &port)?,
        Step::Install => {
            let link = card(&key, id)
                .and_then(|c| c.link)
                .or_else(|| {
                    read_manifest(&key, id)?
                        .source
                        .map(|s| format!("https://{s}"))
                })
                .ok_or("nolink")?;
            return check(port, Ask::Link(link), ctx);
        }
        _ => return Err("step".into()),
    }
    ctx.request_repaint();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(names: &[&str]) -> Vec<Entry> {
        names
            .iter()
            .map(|n| Entry {
                name: (*n).to_owned(),
                size: 10,
            })
            .collect()
    }

    fn no_text(_: &str) -> Option<String> {
        None
    }

    fn placed(p: &Plan) -> Vec<(Dest, String)> {
        let mut out: Vec<(Dest, String)> = p
            .places
            .iter()
            .map(|(_, to, rel)| (*to, rel.clone()))
            .collect();
        out.sort();
        out
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-own-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: PathBuf, bytes: &[u8]) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn github_links_of_every_shape_name_the_same_repo() {
        let page = |text: &str| repo_link(text).map(|(_, page)| page);
        let want = Some("https://github.com/Owner/My-Mod".to_owned());
        for text in [
            "https://github.com/Owner/My-Mod",
            "https://github.com/Owner/My-Mod/",
            "https://github.com/Owner/My-Mod.git",
            "http://github.com/Owner/My-Mod",
            "https://www.github.com/Owner/My-Mod",
            "github.com/Owner/My-Mod",
            "  <https://github.com/Owner/My-Mod>  ",
            "https://github.com/Owner/My-Mod/releases",
            "https://github.com/Owner/My-Mod/releases/latest",
            "https://github.com/Owner/My-Mod/releases/tag/v1.2.0",
            "https://github.com/Owner/My-Mod/releases/download/v1/x.zip",
            "https://github.com/Owner/My-Mod/tree/main/src",
            "https://github.com/Owner/My-Mod?tab=readme-ov-file#install",
            "https://GitHub.com/Owner/My-Mod",
        ] {
            assert_eq!(page(text), want, "{text}");
        }
        assert!(matches!(
            repo_link("https://github.com/Owner/My-Mod"),
            Some((Host::GitHub(path), _)) if path == "Owner/My-Mod"
        ));
        assert!(matches!(
            repo_link("https://git.gtahub.st/enma/gta6-arabic/releases"),
            Some((Host::Gitea(..), _))
        ));
    }

    #[test]
    fn links_that_are_not_a_repo_are_refused() {
        for text in [
            "",
            "https://github.com/Owner",
            "https://github.com/",
            "https://example.com/a/b",
            "https://github.com.evil.example/a/b",
            "https://evil.example/github.com/a/b",
            "file:///C:/mods/a/b",
            "javascript:alert(1)",
            "ftp://github.com/a/b",
            "https://github.com/../b",
            "https://github.com/a/..",
            r"https://github.com\a\b",
            "https://github.com/a b/c",
            "C:\\mods\\x.zip",
        ] {
            assert!(repo_link(text).is_none(), "{text}");
        }
    }

    #[test]
    fn single_files_are_known_by_their_kind() {
        let one = |name: &str| plan(&list(&[name]), Family::Vodka, &mut no_text);
        let p = one("NoVignette.asi").unwrap();
        assert_eq!(placed(&p), [(Dest::Mods, "NoVignette.asi".into())]);
        assert_eq!(p.kind, "native");
        let p = one("Trainer.dll").unwrap();
        assert_eq!(placed(&p), [(Dest::Mods, "Trainer.dll".into())]);
        let p = one("police.luau").unwrap();
        assert_eq!(placed(&p), [(Dest::Vise, "scripts/police.luau".into())]);
        assert_eq!(p.kind, "vise_scripts");
        assert_eq!(p.needs[0].id, "vise");
        let p = one("hdr.addon64").unwrap();
        assert_eq!(placed(&p), [(Dest::Reshade, "hdr.addon64".into())]);
        assert_eq!(p.kind, "reshade_addon");
        assert_eq!(
            plan(&list(&["police.luau"]), Family::Victory, &mut no_text)
                .unwrap_err()
                .error,
            "family"
        );
        assert_eq!(one("notes.ini").unwrap_err().error, "nothing");
        assert_eq!(one("mod.7z").unwrap_err().error, "archive");
    }

    #[test]
    fn a_program_is_refused_whatever_windows_would_trim_from_its_name() {
        for name in [
            "mods/tool.exe.",
            "mods/tool.exe ",
            "mods/tool.exe. .",
            "mods/run.cmd..",
        ] {
            let p = plan(&list(&["mods/Mod.asi", name]), Family::Vodka, &mut no_text).unwrap();
            assert_eq!(placed(&p), [(Dest::Mods, "Mod.asi".into())], "{name}");
            assert_eq!(p.refused.len(), 1, "{name}");
        }
        assert_eq!(route::safe("mods/... /a.dll"), None);
        assert_eq!(
            route::safe("Mod v1./a.dll").as_deref(),
            Some("Mod v1/a.dll")
        );
    }

    #[test]
    fn archives_with_a_known_layout_go_where_the_port_reads_them() {
        let p = plan(
            &list(&[
                "Pack/mods/Mod.asi",
                "Pack/mods/Mod/data.bin",
                "Pack/README.md",
            ]),
            Family::Larp,
            &mut no_text,
        )
        .unwrap();
        assert_eq!(
            placed(&p),
            [
                (Dest::Mods, "Mod.asi".into()),
                (Dest::Mods, "Mod/data.bin".into())
            ]
        );
        assert_eq!(p.dropped, 1);
        let p = plan(
            &list(&[
                "plugins/Police.asi",
                "scripts/police.luau",
                "scripts/police/cars.json",
            ]),
            Family::Vodka,
            &mut no_text,
        )
        .unwrap();
        assert_eq!(p.kind, "vise");
        assert_eq!(
            placed(&p),
            [
                (Dest::Vise, "plugins/Police.asi".into()),
                (Dest::Vise, "scripts/police.luau".into()),
                (Dest::Vise, "scripts/police/cars.json".into()),
            ]
        );
        let p = plan(
            &list(&["HeavyWeight.asi", "Kerosene/addons/heavy-weight/addon.json"]),
            Family::Vodka,
            &mut no_text,
        )
        .unwrap();
        assert_eq!(p.kind, "kerosene");
        assert!(p.needs.iter().any(|n| n.id == "kerosene"));
    }

    #[test]
    fn programs_installers_and_scripts_are_never_placed() {
        let p = plan(
            &list(&[
                "Pack/Mod.asi",
                "Pack/Configurator.exe",
                "Pack/setup.msi",
                "Pack/install.bat",
                "Pack/fix.ps1",
                "Pack/run.cmd",
                "Pack/hello.vbs",
                "Pack/screen.scr",
                "Pack/mods/inner/tool.exe",
            ]),
            Family::Larp,
            &mut no_text,
        )
        .unwrap();
        assert!(p.places.iter().all(|(_, _, rel)| refusal(rel).is_none()));
        let refused: Vec<&str> = p.refused.iter().map(|r| r.name.as_str()).collect();
        for name in [
            "Pack/Configurator.exe",
            "Pack/setup.msi",
            "Pack/install.bat",
            "Pack/fix.ps1",
            "Pack/run.cmd",
            "Pack/hello.vbs",
            "Pack/screen.scr",
            "Pack/mods/inner/tool.exe",
        ] {
            assert!(refused.contains(&name), "{name}");
        }
        assert_eq!(
            p.refused
                .iter()
                .find(|r| r.name.ends_with(".exe"))
                .unwrap()
                .why,
            "program"
        );
        assert_eq!(
            p.refused
                .iter()
                .find(|r| r.name.ends_with(".ps1"))
                .unwrap()
                .why,
            "script"
        );
        let only = plan(
            &list(&["Tool/Tool.exe", "Tool/Setup.msi", "Tool/go.bat"]),
            Family::Larp,
            &mut no_text,
        )
        .unwrap_err();
        assert_eq!(only.error, "programs");
        assert_eq!(only.names.len(), 3);
        for name in [
            "a.exe", "a.MSI", "a.Bat", "a.cmd", "a.ps1", "a.vbs", "a.scr",
        ] {
            assert!(refusal(name).is_some(), "{name}");
        }
        for name in ["a.asi", "a.dll", "a.luau", "a.ini", "a.json"] {
            assert!(refusal(name).is_none(), "{name}");
        }
    }

    #[test]
    fn unsafe_paths_in_an_archive_refuse_the_whole_mod() {
        for bad in [
            "../evil.asi",
            "mods/../../evil.asi",
            "/abs/evil.asi",
            "C:/Windows/evil.dll",
            r"C:\Windows\evil.dll",
            r"..\evil.asi",
        ] {
            let got = plan(&list(&["ok.asi", bad]), Family::Larp, &mut no_text).unwrap_err();
            assert_eq!(got.error, "unsafe", "{bad}");
        }
    }

    #[test]
    fn a_reshade_preset_is_known_by_what_it_holds() {
        let mut text = |name: &str| {
            Some(
                if name.ends_with("Vivid.ini") || name.ends_with("Warm.ini") {
                    "Techniques=Vibrance@Vibrance.fx\r\nTechniqueSorting=Vibrance@Vibrance.fx\r\n"
                        .to_owned()
                } else {
                    "[Settings]\r\nSpeed=2\r\n".to_owned()
                },
            )
        };
        let p = plan(&list(&["Vivid.ini"]), Family::Larp, &mut text).unwrap();
        assert_eq!(p.kind, "reshade");
        assert_eq!(placed(&p), [(Dest::Reshade, "Vivid.ini".into())]);
        assert_eq!(p.needs[0].id, "reshade");
        let p = plan(
            &list(&[
                "Looks/Warm.ini",
                "Looks/reshade-shaders/Shaders/Warm.fx",
                "Looks/reshade-shaders/Textures/lut.png",
                "Looks/preview.jpg",
                "Looks/README.md",
            ]),
            Family::Vodka,
            &mut text,
        )
        .unwrap();
        assert_eq!(
            placed(&p),
            [
                (Dest::Reshade, "Warm.ini".into()),
                (Dest::Reshade, "reshade-shaders/Shaders/Warm.fx".into()),
                (Dest::Reshade, "reshade-shaders/Textures/lut.png".into()),
            ]
        );
        assert_eq!(p.dropped, 2);
        assert_eq!(
            plan(&list(&["Speed.ini"]), Family::Larp, &mut text)
                .unwrap_err()
                .error,
            "nothing"
        );
        assert!(!is_preset("ReShade.ini", "Techniques=A@A.fx"));
    }

    #[test]
    fn version_words_leave_the_mod_name() {
        assert_eq!(
            split_version("PandaMart-5.2.1"),
            ("PandaMart".into(), Some("5.2.1".into()))
        );
        assert_eq!(
            split_version("My Mod v2"),
            ("My Mod".into(), Some("2".into()))
        );
        assert_eq!(split_version("Police"), ("Police".into(), None));
        assert_eq!(split_version("x-alpha"), ("x-alpha".into(), None));
        assert_eq!(local_id("PandaMart", "abc"), "own-local-pandamart");
        assert_eq!(local_id("شرطة", "0123456789abcdef"), "own-local-0123456789");
        assert_eq!(
            link_id("https://github.com/Owner/My_Mod"),
            "own-gh-owner-my-mod"
        );
    }

    #[test]
    fn checksums_decide_what_is_trusted() {
        let sha = "a".repeat(64);
        let other = "b".repeat(64);
        let digest = format!("sha256:{sha}");
        assert_eq!(checked(Some(&sha), true, None, &sha), Ok(Check::Sums));
        assert_eq!(
            checked(Some(&other), true, None, &sha).unwrap_err().error,
            "sha"
        );
        assert_eq!(checked(None, true, None, &sha), Ok(Check::Unlisted));
        assert_eq!(checked(None, false, Some(&digest), &sha), Ok(Check::Github));
        assert_eq!(
            checked(None, false, Some(&format!("sha256:{other}")), &sha)
                .unwrap_err()
                .error,
            "sha"
        );
        assert_eq!(checked(None, false, None, &sha), Ok(Check::None));
        assert_eq!(
            sums_for(
                &format!("{sha}  Mod.zip\n{other} *Other.zip\n"),
                "SHA256SUMS.txt",
                "mod.zip"
            ),
            Some(sha.clone())
        );
        assert_eq!(
            sums_for(&format!("{sha}\n"), "Mod.zip.sha256", "Mod.zip"),
            Some(sha.clone())
        );
        assert_eq!(sums_for(&format!("{sha}\n"), "SHA256SUMS", "Mod.zip"), None);
        assert!(is_sums("SHA256SUMS.txt"));
        assert!(is_sums("Mod.zip.sha256"));
        assert!(is_sums("checksums.txt"));
        assert!(!is_sums("Mod.zip"));
    }

    #[test]
    fn defender_answers_are_read_plainly() {
        assert!(matches!(scan_result(Some(0)), Scan::Clean));
        assert!(matches!(scan_result(Some(2)), Scan::Threat));
        assert!(
            matches!(scan_result(Some(-2147024891)), Scan::Failed(code) if code == "0x80070005")
        );
        assert!(matches!(scan_result(None), Scan::Failed(_)));
        assert_eq!(version_parts("4.18.25010.11-0"), [4, 18, 25010, 11, 0]);
    }

    #[test]
    fn dropped_folders_and_archives_are_read_without_following_anything() {
        let root = scratch("gather");
        let folder = root.join("RadioSubs-1.2");
        put(folder.join("mods").join("radio_subs.asi"), b"MZ");
        put(folder.join("mods").join("radio_subs").join("a.ini"), b"[a]");
        put(folder.join(".git").join("HEAD"), b"x");
        let got = gather(std::slice::from_ref(&folder)).unwrap();
        let names: Vec<&str> = got.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "RadioSubs-1.2/mods/radio_subs.asi",
                "RadioSubs-1.2/mods/radio_subs/a.ini"
            ]
        );
        assert_eq!(got.name, "RadioSubs-1.2");
        assert_eq!(
            gather(&[PathBuf::from("relative/x.asi")])
                .unwrap_err()
                .error,
            "unsafe"
        );
        assert_eq!(
            gather(&[root.join("nothing-here.asi")]).unwrap_err().error,
            "missing"
        );
        let archive = root.join("Pack.zip");
        {
            let mut w = zip::ZipWriter::new(File::create(&archive).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            w.start_file("Pack/Mod.asi", o).unwrap();
            w.write_all(b"MZ").unwrap();
            w.finish().unwrap();
        }
        let got = gather(std::slice::from_ref(&archive)).unwrap();
        assert_eq!(got.entries[0].name, "Pack/Mod.asi");
        assert_eq!(
            gather(&[archive.clone(), folder.clone()])
                .unwrap_err()
                .error,
            "one_zip"
        );
        let linked = root.join("Linked.zip");
        {
            let mut w = zip::ZipWriter::new(File::create(&linked).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            w.add_symlink("mods/evil.asi", "../../Windows/System32/x.dll", o)
                .unwrap();
            w.finish().unwrap();
        }
        let err = gather(std::slice::from_ref(&linked)).unwrap_err();
        assert_eq!(err.error, "link");
        assert_eq!(err.names, ["mods/evil.asi"]);
        let escape = root.join("Escape.zip");
        {
            let mut w = zip::ZipWriter::new(File::create(&escape).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            w.start_file("../../evil.asi", o).unwrap();
            w.write_all(b"MZ").unwrap();
            w.finish().unwrap();
        }
        assert_eq!(
            gather(std::slice::from_ref(&escape)).unwrap_err().error,
            "unsafe"
        );
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&root, folder.join("mods").join("loop")).unwrap();
            assert_eq!(
                gather(std::slice::from_ref(&folder)).unwrap_err().error,
                "link"
            );
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_own_mod_is_reviewed_installed_switched_and_removed_like_any_mod() {
        let root = scratch("flow");
        let exe = put(root.join("Vodka").join("vodka.exe"), b"MZ");
        let port = Port::from_program(exe).unwrap();
        let mods = root.join("Vodka").join("mods");
        put(mods.join("Taken.asi"), b"theirs");
        let drop = root.join("drop").join("Police-1.0");
        put(drop.join("Police.asi"), b"MZ police");
        put(drop.join("Taken.asi"), b"mine");
        put(drop.join("Police.ini"), b"[police]\r\nspeed=2\r\n");
        put(drop.join("install.bat"), b"echo hi");
        let key = key_of(&port);
        let found = inspect(&port, &Ask::Files(vec![drop.clone()]), &key).unwrap();
        let Found::Review(pending) = found else {
            panic!("not reviewed")
        };
        let review = pending.review.clone();
        assert_eq!(review.id, "own-local-police");
        assert_eq!(review.tag, "1.0");
        assert_eq!(review.kind, "native");
        assert_eq!(
            review.refused,
            [Refused {
                name: "Police-1.0/install.bat".into(),
                why: "script"
            }]
        );
        let taken = review.files.iter().find(|i| i.rel == "Taken.asi").unwrap();
        assert!(taken.replaces);
        assert_eq!(
            taken.sha256,
            hex(ring::digest::digest(&ring::digest::SHA256, b"mine").as_ref())
        );
        assert_eq!(review.files.len(), 3);
        assert!(review.files.iter().all(|i| i.to == Dest::Mods));
        let installed = write(&pending, &key).unwrap();
        assert_eq!(fs::read(mods.join("Taken.asi")).unwrap(), b"mine");
        assert_eq!(fs::read(mods.join("Police.asi")).unwrap(), b"MZ police");
        assert!(!mods.join("install.bat").exists());
        assert_eq!(installed.backups.len(), 1);
        assert!(read_manifest(&port.key(), "own-local-police").is_some());
        engine::set_on("own-local-police", &port, false).unwrap();
        assert!(!mods.join("Police.asi").exists());
        assert!(mods.join("Police.asi.disabled").exists());
        engine::set_on("own-local-police", &port, true).unwrap();
        assert!(mods.join("Police.asi").exists());
        engine::uninstall("own-local-police", &port).unwrap();
        assert!(!mods.join("Police.asi").exists());
        assert!(!mods.join("Police.ini").exists());
        assert_eq!(fs::read(mods.join("Taken.asi")).unwrap(), b"theirs");
        assert!(read_manifest(&port.key(), "own-local-police").is_none());
        let _ = fs::remove_dir_all(own_dir(&port.key()));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_new_version_keeps_the_old_one_to_go_back_to() {
        let root = scratch("again");
        let exe = put(root.join("Larp").join("bin").join("larp.exe"), b"MZ");
        let port = Port::from_program(exe).unwrap();
        let mods = root.join("Larp").join("mods");
        let key = key_of(&port);
        let first = put(root.join("drop").join("Speed-1.0.asi"), b"one");
        let Found::Review(p) = inspect(&port, &Ask::Files(vec![first]), &key).unwrap() else {
            panic!("not reviewed")
        };
        assert_eq!(p.review.id, "own-local-speed");
        assert!(p.review.updating.is_none());
        write(&p, &key).unwrap();
        assert_eq!(fs::read(mods.join("Speed-1.0.asi")).unwrap(), b"one");
        let second = put(root.join("drop2").join("Speed-1.1.asi"), b"two");
        let Found::Review(p) = inspect(&port, &Ask::Files(vec![second]), &key).unwrap() else {
            panic!("not reviewed")
        };
        assert_eq!(p.review.updating.as_deref(), Some("1.0"));
        write(&p, &key).unwrap();
        assert!(!mods.join("Speed-1.0.asi").exists());
        assert_eq!(fs::read(mods.join("Speed-1.1.asi")).unwrap(), b"two");
        assert_eq!(
            engine::previous_tag(&port.key(), "own-local-speed").as_deref(),
            Some("1.0")
        );
        engine::rollback("own-local-speed", &port).unwrap();
        assert_eq!(fs::read(mods.join("Speed-1.0.asi")).unwrap(), b"one");
        assert!(!mods.join("Speed-1.1.asi").exists());
        engine::uninstall("own-local-speed", &port).unwrap();
        let _ = fs::remove_dir_all(own_dir(&port.key()));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn something_unknown_is_shown_not_guessed() {
        let root = scratch("unknown");
        let exe = put(root.join("Vodka").join("vodka.exe"), b"MZ");
        let port = Port::from_program(exe).unwrap();
        let file = put(
            root.join("drop").join("notes.ini"),
            b"[Mystery]\r\nvalue=1\r\n",
        );
        let found = inspect(&port, &Ask::Files(vec![file]), &key_of(&port)).unwrap();
        let Found::Unknown(u) = found else {
            panic!("guessed")
        };
        assert_eq!(u.files[0].name, "notes.ini");
        assert_eq!(u.text_of.as_deref(), Some("notes.ini"));
        assert!(u.text.unwrap().contains("[Mystery]"));
        let tool = put(root.join("drop2").join("Tool.exe"), b"MZ");
        match inspect(&port, &Ask::Files(vec![tool]), &key_of(&port)) {
            Err(f) => assert_eq!(
                f,
                Failure {
                    error: "programs".into(),
                    names: vec!["Tool.exe".into()]
                }
            ),
            Ok(_) => panic!("a program was taken as a mod"),
        }
        let mixed = root.join("drop3");
        put(mixed.join("notes.txt"), b"hello");
        put(mixed.join("setup.exe"), b"MZ");
        let Found::Unknown(u) = inspect(&port, &Ask::Files(vec![mixed]), &key_of(&port)).unwrap()
        else {
            panic!("guessed")
        };
        assert_eq!(
            u.refused,
            [Refused {
                name: "drop3/setup.exe".into(),
                why: "program"
            }]
        );
        assert_eq!(u.text_of.as_deref(), Some("drop3/notes.txt"));
        let _ = fs::remove_dir_all(own_dir(&port.key()));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_car_model_goes_to_czft_and_never_into_the_mods_folder() {
        let root = scratch("cars");
        let exe = put(root.join("Vodka").join("vodka.exe"), b"MZ");
        let port = Port::from_program(exe).unwrap();
        let key = key_of(&port);
        let folder = root.join("drop").join("Adder");
        let model = put(folder.join("adder_hi.yft"), b"yft");
        put(folder.join("adder.yft"), b"yft");
        put(folder.join("adder.ytd"), b"ytd");
        put(folder.join("readme.txt"), b"hello");
        let Found::Car(car) = inspect(&port, &Ask::Files(vec![folder.clone()]), &key).unwrap()
        else {
            panic!("a car model was taken as a mod")
        };
        assert_eq!(car.name, "Adder");
        assert_eq!(car.models.len(), 1);
        assert_eq!(car.models[0].name, "Adder/adder_hi.yft");
        assert_eq!(car.models[0].pictures, Some(true));
        assert_eq!(car.models[0].path, model);
        assert!(!root.join("Vodka").join("mods").exists());

        let blend = put(root.join("drop2").join("car.blend"), b"blend");
        let Found::Car(car) = inspect(&port, &Ask::Files(vec![blend]), &key).unwrap() else {
            panic!("a Blender file was taken as a mod")
        };
        assert!(car.models.is_empty());
        assert_eq!(car.export, ["car.blend"]);

        let archive = root.join("Banshee.zip");
        {
            let mut w = zip::ZipWriter::new(File::create(&archive).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            for (name, bytes) in [
                ("Banshee/banshee_hi.yft", &b"yft"[..]),
                ("Banshee/banshee+hi.ytd", &b"ytd"[..]),
                ("Banshee/Setup.exe", &b"MZ"[..]),
            ] {
                w.start_file(name, o).unwrap();
                w.write_all(bytes).unwrap();
            }
            w.finish().unwrap();
        }
        let Found::Car(car) = inspect(&port, &Ask::Files(vec![archive]), &key).unwrap() else {
            panic!("a zipped car was taken as a mod")
        };
        let unpacked = &car.models[0].path;
        assert!(unpacked.starts_with(own_dir(&port.key()).join("cars")));
        assert_eq!(fs::read(unpacked).unwrap(), b"yft");
        assert_eq!(car.models[0].pictures, Some(true));
        assert!(!unpacked.with_file_name("Setup.exe").exists());

        assert_eq!(car_model(&port, 0), None);
        STATES
            .lock()
            .unwrap()
            .insert(key.clone(), State::Car { car: car.clone() });
        assert_eq!(car_model(&port, 0).as_ref(), Some(unpacked));
        assert_eq!(car_model(&port, 1), None);
        cancel(&port);
        assert_eq!(car_model(&port, 0), None);

        let mixed = root.join("drop3");
        put(mixed.join("Tuner.asi"), b"MZ");
        put(mixed.join("tuner.glb"), b"glb");
        assert!(matches!(
            inspect(&port, &Ask::Files(vec![mixed]), &key).unwrap(),
            Found::Review(_)
        ));
        let _ = fs::remove_dir_all(own_dir(&port.key()));
        let _ = fs::remove_dir_all(&root);
    }
}
