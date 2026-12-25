use crate::save_wgs::container_folder;
use std::collections::HashSet;
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const TITLE: &str = "7952987A";
const MAX_DEPTH: usize = 6;
const MAX_FOLDERS: usize = 4000;
const MAX_MANIFEST: u64 = 1 << 20;
const MAX_DISPLAY: usize = 200;
const PICTURE_SCAN: u64 = 16 << 20;
const MAX_PICTURE: usize = 8 << 20;
const MANDY: &str = "Mandy";
const NEVER_COPY: &[&str] = &["settings.ini", "temp"];

fn invalid(message: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message)
}

fn linked(path: &Path) -> bool {
    crate::save_fs::is_link(path)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub relative: PathBuf,
    pub name: String,
    pub display: String,
    pub modified: Option<u64>,
    pub bytes: u64,
    blobs: Vec<String>,
    version: PathBuf,
}

pub fn parse_manifest(bytes: &[u8]) -> Option<Vec<String>> {
    let mut parts = Vec::new();
    let mut at = 0usize;
    while at < bytes.len() {
        let len = u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?) as usize;
        at += 4;
        let text = bytes.get(at..at.checked_add(len)?)?;
        parts.push(String::from_utf8(text.to_vec()).ok()?);
        at += len;
    }
    Some(parts)
}

pub fn manifest<'a>(parts: impl IntoIterator<Item = &'a str>) -> Vec<u8> {
    let mut out = Vec::new();
    for part in parts {
        out.extend_from_slice(&(part.len() as u32).to_le_bytes());
        out.extend_from_slice(part.as_bytes());
    }
    out
}

fn unix(time: io::Result<SystemTime>) -> Option<u64> {
    time.ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

fn version_number(name: &str, staged: bool) -> Option<u64> {
    let digits = name.strip_prefix(['v', 'V'])?;
    let digits = if staged {
        digits.strip_suffix(".new").unwrap_or(digits)
    } else {
        digits
    };
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

fn read_slot(container: &Path, relative: PathBuf) -> Option<Slot> {
    let folder = container.file_name()?.to_str()?;
    let mut versions: Vec<(u64, PathBuf)> = fs::read_dir(container)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let n = version_number(entry.file_name().to_str()?, false)?;
            let path = entry.path();
            (!linked(&path) && path.is_dir()).then_some((n, path))
        })
        .collect();
    versions.sort_by_key(|v| std::cmp::Reverse(v.0));
    versions.into_iter().find_map(|(_, version)| {
        let path = version.join("manifest");
        if linked(&path) || fs::metadata(&path).ok()?.len() > MAX_MANIFEST {
            return None;
        }
        let parts = parse_manifest(&fs::read(&path).ok()?)?;
        let [name, display, blobs @ ..] = parts.as_slice() else {
            return None;
        };
        if !folder.eq_ignore_ascii_case(&container_folder(name)) {
            return None;
        }
        let mut bytes = 0;
        for i in 0..blobs.len() {
            let blob = version.join(i.to_string());
            if linked(&blob) {
                return None;
            }
            let meta = fs::metadata(&blob).ok().filter(fs::Metadata::is_file)?;
            bytes += meta.len();
        }
        Some(Slot {
            relative: relative.clone(),
            name: name.clone(),
            display: if display.trim().is_empty() {
                name.clone()
            } else {
                display.clone()
            },
            modified: unix(fs::metadata(&path).and_then(|m| m.modified())),
            bytes,
            blobs: blobs.to_vec(),
            version,
        })
    })
}

fn looks_like_container(name: &str) -> bool {
    name.rsplit_once('~')
        .is_some_and(|(_, hash)| hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn containers(saves: &Path) -> Vec<(PathBuf, PathBuf)> {
    fn walk(
        saves: &Path,
        dir: &Path,
        depth: usize,
        budget: &mut usize,
        out: &mut Vec<(PathBuf, PathBuf)>,
    ) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if *budget == 0 {
                return;
            }
            *budget -= 1;
            let path = entry.path();
            if linked(&path) || !path.is_dir() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if looks_like_container(&name) {
                let relative = path.strip_prefix(saves).unwrap_or(&path).to_path_buf();
                out.push((path, relative));
            } else if depth < MAX_DEPTH {
                walk(saves, &path, depth + 1, budget, out);
            }
        }
    }
    let mut out = Vec::new();
    if !linked(saves) && saves.is_dir() {
        let mut budget = MAX_FOLDERS;
        walk(saves, saves, 1, &mut budget, &mut out);
    }
    out
}

pub fn slots(saves: &Path) -> Vec<Slot> {
    let mut out: Vec<Slot> = containers(saves)
        .into_iter()
        .filter_map(|(path, relative)| read_slot(&path, relative))
        .collect();
    out.sort_by(|a, b| {
        b.modified
            .cmp(&a.modified)
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Health {
    pub relative: PathBuf,
    pub name: String,
    pub display: String,
    pub modified: Option<u64>,
    pub bytes: u64,
    pub healthy: bool,
}

pub fn health(saves: &Path) -> Vec<Health> {
    let mut out: Vec<Health> = containers(saves)
        .into_iter()
        .map(|(path, relative)| {
            let newest = fs::read_dir(&path)
                .into_iter()
                .flatten()
                .flatten()
                .filter(|entry| !linked(&entry.path()) && entry.path().is_dir())
                .filter_map(|entry| version_number(entry.file_name().to_str()?, false))
                .max();
            match read_slot(&path, relative.clone()) {
                Some(slot) => Health {
                    healthy: slot
                        .version
                        .file_name()
                        .and_then(|name| version_number(name.to_str()?, false))
                        == newest,
                    relative,
                    name: slot.name,
                    display: slot.display,
                    modified: slot.modified,
                    bytes: slot.bytes,
                },
                None => {
                    let name = path
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    Health {
                        relative,
                        display: name.clone(),
                        name,
                        modified: None,
                        bytes: 0,
                        healthy: false,
                    }
                }
            }
        })
        .collect();
    out.sort_by(|a, b| a.relative.cmp(&b.relative));
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Larp,
    LarpEnv,
    Darner,
    Ignition,
    Fork,
    Folder,
}

impl Kind {
    pub fn code(self) -> &'static str {
        match self {
            Kind::Larp => "larp",
            Kind::LarpEnv => "larp_env",
            Kind::Darner => "darner",
            Kind::Ignition => "ignition",
            Kind::Fork => "fork",
            Kind::Folder => "folder",
        }
    }
}

#[derive(Debug)]
pub struct Source {
    pub kind: Kind,
    pub name: String,
    pub title: PathBuf,
    pub slots: Vec<Slot>,
}

impl Source {
    pub fn has_storage(&self) -> bool {
        let storage = self.title.join("storage");
        !linked(&storage) && storage.is_dir()
    }
}

#[derive(Default, Debug)]
pub struct Places {
    pub local: Option<PathBuf>,
    pub roaming: Option<PathBuf>,
    pub profile: Option<PathBuf>,
    pub larp_data_dir: Option<PathBuf>,
    pub leonida_data_dir: Option<PathBuf>,
    pub darner_data_dir: Option<PathBuf>,
    pub darner_home: Option<PathBuf>,
    pub extra: Vec<(String, PathBuf)>,
}

impl Places {
    pub fn from_env() -> Self {
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        Places {
            local: var("LOCALAPPDATA"),
            roaming: var("APPDATA"),
            profile: var("USERPROFILE"),
            larp_data_dir: var("LARP_DATA_DIR"),
            leonida_data_dir: var("LEONIDA_DATA_DIR"),
            darner_data_dir: var("DARNER_DATA_DIR"),
            darner_home: var("DARNER_HOME")
                .filter(|_| std::env::var_os("DARNER_HOME_PICKED").is_none_or(|v| v != "1")),
            extra: Vec::new(),
        }
    }

    fn darner(&self) -> Vec<PathBuf> {
        if let Some(data) = &self.darner_data_dir {
            return vec![data.clone()];
        }
        let mut homes = Vec::new();
        homes.extend(self.darner_home.clone());
        if let Some(local) = &self.local {
            let own = local.join("darner");
            if let Ok(text) = fs::read_to_string(own.join("folders.txt")) {
                if let Some(home) = text
                    .lines()
                    .rev()
                    .filter_map(|line| line.split_once('='))
                    .find(|(key, value)| key.trim() == "DARNER_HOME" && !value.trim().is_empty())
                {
                    homes.push(PathBuf::from(home.1.trim()));
                }
            }
            homes.push(own);
        }
        if let Some(profile) = &self.profile {
            homes.push(profile.join("AppData").join("LocalLow").join("darner"));
        }
        homes.into_iter().map(|home| home.join("data")).collect()
    }
}

fn is_own(path: &Path, own: &[PathBuf]) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let path = real(path);
    own.iter().any(|dir| {
        let dir = real(dir);
        path.starts_with(&dir) || dir.starts_with(&path)
    })
}

fn source_at(kind: Kind, name: String, title: PathBuf) -> Option<Source> {
    let slots = slots(&title.join("saves"));
    (!slots.is_empty()).then_some(Source {
        kind,
        name,
        title,
        slots,
    })
}

pub fn find(places: &Places, own: &[PathBuf]) -> Vec<Source> {
    let mut candidates: Vec<(Kind, String, PathBuf)> = places
        .extra
        .iter()
        .map(|(name, data)| (Kind::Folder, name.clone(), data.clone()))
        .collect();
    if let Some(local) = &places.local {
        candidates.push((Kind::Larp, String::new(), local.join("larp").join("data")));
        candidates.push((
            Kind::Fork,
            MANDY.to_owned(),
            local.join("leonida").join("data"),
        ));
    }
    if let Some(data) = &places.larp_data_dir {
        candidates.push((Kind::LarpEnv, String::new(), data.clone()));
    }
    if let Some(data) = &places.leonida_data_dir {
        candidates.push((Kind::Fork, MANDY.to_owned(), data.clone()));
    }
    if let Some(roaming) = &places.roaming {
        candidates.push((
            Kind::Fork,
            MANDY.to_owned(),
            roaming.join("app.mandy.launcher").join("data"),
        ));
    }
    for data in places.darner() {
        candidates.push((Kind::Darner, String::new(), data));
    }
    let mut roots: Vec<&PathBuf> = places.roaming.iter().chain(&places.local).collect();
    roots.dedup();
    for root in roots {
        let mut forks: Vec<(String, PathBuf)> = fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_str()?.to_owned();
                name.to_ascii_lowercase()
                    .contains("larp")
                    .then(|| (name, entry.path().join("data")))
            })
            .collect();
        forks.sort();
        for (name, data) in forks {
            candidates.push((Kind::Fork, name, data));
        }
    }
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for (kind, name, data) in candidates {
        let title = if data
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(TITLE))
        {
            data.clone()
        } else {
            data.join(TITLE)
        };
        let key = title
            .canonicalize()
            .unwrap_or_else(|_| title.clone())
            .to_string_lossy()
            .to_lowercase();
        if !seen.insert(key) || linked(&data) || is_own(&title, own) {
            continue;
        }
        found.extend(source_at(kind, name, title));
    }
    found
}

pub fn copy_tree(from: &Path, to: &Path) -> io::Result<u64> {
    if !from.is_dir() {
        return Err(io::Error::from(ErrorKind::NotFound));
    }
    Ok(crate::save_fs::copy_verified(from, to, &crate::save_fs::every)?.len() as u64)
}

pub fn newest(slots: &[Slot]) -> Option<u64> {
    slots.iter().filter_map(|s| s.modified).max()
}

pub fn in_folder(folder: &Path) -> Option<Source> {
    let name = folder.file_name()?.to_string_lossy().into_owned();
    let kind = if folder.join("Ignition.exe").is_file() {
        Kind::Ignition
    } else {
        Kind::Folder
    };
    let mut titles = vec![folder.join("data").join(TITLE), folder.join(TITLE)];
    if name.eq_ignore_ascii_case(TITLE) {
        titles.push(folder.to_path_buf());
    }
    if name.eq_ignore_ascii_case("saves") {
        titles.extend(folder.parent().map(Path::to_path_buf));
    }
    titles
        .into_iter()
        .filter(|title| !linked(title))
        .find_map(|title| source_at(kind, name.clone(), title))
}

pub fn plan<'a>(slots: &'a [Slot], saves: &Path) -> Vec<(&'a Slot, PathBuf)> {
    let homes: HashSet<PathBuf> = self::slots(saves)
        .iter()
        .filter_map(|slot| slot.relative.parent().map(Path::to_path_buf))
        .collect();
    let home = (homes.len() == 1).then(|| homes.into_iter().next().unwrap());
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for slot in slots {
        let Some(parent) = slot.relative.parent() else {
            continue;
        };
        let parent = if saves.join(parent).is_dir() {
            parent.to_path_buf()
        } else {
            home.clone().unwrap_or_else(|| parent.to_path_buf())
        };
        let target = saves.join(parent).join(slot.relative.file_name().unwrap());
        let key = target.to_string_lossy().to_lowercase();
        if seen.insert(key) {
            out.push((slot, target));
        }
    }
    out
}

fn now_nanos() -> io::Result<u128> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos())
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn copy_slot(slot: &Slot, target: &Path) -> io::Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| invalid(msg_str!("This slot is damaged.")))?;
    fs::create_dir_all(parent)?;
    if linked(parent) {
        return Err(invalid(msg_str!("The save folder is redirected.")));
    }
    let id = format!("{}-{}", std::process::id(), now_nanos()?);
    let staged = parent.join(format!(".vil-new-{id}"));
    let gone = parent.join(format!(".vil-gone-{id}"));
    fs::create_dir(&staged)?;
    let result = (|| {
        let version = staged.join("v1");
        fs::create_dir(&version)?;
        for i in 0..slot.blobs.len() {
            crate::save_fs::copy_file(
                &slot.version.join(i.to_string()),
                &version.join(i.to_string()),
            )?;
        }
        let bytes = fs::read(slot.version.join("manifest"))?;
        write_new(&version.join("manifest"), &bytes)?;
        if let Some(at) = slot.modified {
            let file = fs::OpenOptions::new()
                .write(true)
                .open(version.join("manifest"))?;
            let _ = file.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(at));
        }
        let had = fs::symlink_metadata(target).is_ok();
        if had {
            if linked(target) {
                return Err(invalid(msg_str!("The save folder is redirected.")));
            }
            crate::save_fs::rename_durable(target, &gone)?;
        }
        if let Err(error) = crate::save_fs::rename_durable(&staged, target) {
            if had {
                let _ = crate::save_fs::rename_durable(&gone, target);
            }
            return Err(error);
        }
        let _ = crate::save_fs::remove_retry(&gone);
        Ok(())
    })();
    if result.is_err() {
        let _ = crate::save_fs::remove_retry(&staged);
    }
    result
}

fn merge_tree(from: &Path, to: &Path) -> io::Result<usize> {
    fs::create_dir_all(to)?;
    if linked(to) {
        return Err(invalid(msg_str!("The save folder is redirected.")));
    }
    let mut copied = 0;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if NEVER_COPY
            .iter()
            .any(|never| name.to_string_lossy().eq_ignore_ascii_case(never))
        {
            continue;
        }
        let path = entry.path();
        if linked(&path) {
            continue;
        }
        let destination = to.join(&name);
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copied += merge_tree(&path, &destination)?;
        } else if kind.is_file() {
            if linked(&destination) && fs::symlink_metadata(&destination).is_ok() {
                return Err(invalid(msg_str!("The save folder is redirected.")));
            }
            crate::save_fs::copy_over(&path, &destination)?;
            copied += 1;
        }
    }
    Ok(copied)
}

#[derive(Debug, PartialEq)]
pub struct Imported {
    pub slots: usize,
    pub storage_files: usize,
}

pub fn import(source: &Source, dest: &Path) -> io::Result<Imported> {
    if is_own(&source.title, &[dest.to_path_buf()]) {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("Those are this build's own saves."),
        ));
    }
    let saves = dest.join("saves");
    let mut imported = 0;
    for (slot, target) in plan(&source.slots, &saves) {
        copy_slot(slot, &target)?;
        imported += 1;
    }
    let storage = source.title.join("storage");
    let storage_files = if source.has_storage() {
        merge_tree(&storage, &dest.join("storage"))?
    } else {
        0
    };
    Ok(Imported {
        slots: imported,
        storage_files,
    })
}

pub fn slot_at(saves: &Path, relative: &str) -> io::Result<Slot> {
    let relative = PathBuf::from(relative);
    let missing = || {
        io::Error::new(
            ErrorKind::NotFound,
            msg_str!("This slot is no longer in the save, or some of its files are missing."),
        )
    };
    if relative.as_os_str().is_empty()
        || !relative
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
    {
        return Err(missing());
    }
    let mut path = saves.to_path_buf();
    for part in relative.components() {
        path.push(part);
        if linked(&path) {
            return Err(missing());
        }
    }
    read_slot(&path, relative).ok_or_else(missing)
}

pub fn rename(saves: &Path, relative: &str, display: &str) -> io::Result<()> {
    let display = display.trim();
    if display.is_empty()
        || display.chars().count() > MAX_DISPLAY
        || display.chars().any(char::is_control)
    {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("Use 1–200 characters for the name."),
        ));
    }
    let slot = slot_at(saves, relative)?;
    if slot.display == display {
        return Ok(());
    }
    let container = slot
        .version
        .parent()
        .ok_or_else(|| invalid(msg_str!("This slot is damaged.")))?;
    let highest = fs::read_dir(container)?
        .flatten()
        .filter_map(|e| version_number(e.file_name().to_str()?, true))
        .max()
        .unwrap_or(0);
    let n = highest
        .checked_add(1)
        .ok_or_else(|| invalid(msg_str!("This slot is damaged.")))?;
    let staged = container.join(format!("v{n}.new"));
    let done = container.join(format!("v{n}"));
    fs::create_dir(&staged)?;
    let result = (|| {
        for i in 0..slot.blobs.len() {
            crate::save_fs::copy_file(
                &slot.version.join(i.to_string()),
                &staged.join(i.to_string()),
            )?;
        }
        let parts = [slot.name.as_str(), display]
            .into_iter()
            .chain(slot.blobs.iter().map(String::as_str));
        write_new(&staged.join("manifest"), &manifest(parts))?;
        crate::save_fs::rename_durable(&staged, &done)
    })();
    if result.is_err() {
        let _ = crate::save_fs::remove_retry(&staged);
    }
    result
}

pub fn picture(slot: &Slot) -> Option<(&'static str, Vec<u8>)> {
    let mut files: Vec<(u64, PathBuf)> = (0..slot.blobs.len())
        .map(|i| slot.version.join(i.to_string()))
        .filter_map(|path| Some((fs::metadata(&path).ok()?.len(), path)))
        .collect();
    files.sort();
    for (_, path) in files {
        let mut bytes = Vec::new();
        let Ok(file) = fs::File::open(&path) else {
            continue;
        };
        if file.take(PICTURE_SCAN).read_to_end(&mut bytes).is_err() {
            continue;
        }
        if let Some(found) = find_picture(&bytes) {
            return Some(found);
        }
    }
    None
}

fn find_picture(bytes: &[u8]) -> Option<(&'static str, Vec<u8>)> {
    const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF];
    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    for (kind, signature, extent) in [
        (
            "image/jpeg",
            JPEG,
            jpeg_extent as fn(&[u8]) -> Option<(usize, u32, u32)>,
        ),
        ("image/png", PNG, png_extent),
    ] {
        let mut from = 0;
        for _ in 0..8 {
            let Some(at) = position(&bytes[from..], signature).map(|i| i + from) else {
                break;
            };
            if let Some((len, width, height)) = extent(&bytes[at..]) {
                if width >= 96 && height >= 54 && len <= MAX_PICTURE {
                    return Some((kind, bytes[at..at + len].to_vec()));
                }
            }
            from = at + 1;
        }
    }
    None
}

fn position(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn be16(b: &[u8], at: usize) -> Option<u32> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?) as u32)
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn png_extent(b: &[u8]) -> Option<(usize, u32, u32)> {
    let mut at = 8;
    if b.get(at + 4..at + 8)? != b"IHDR" {
        return None;
    }
    let (width, height) = (be32(b, at + 8)?, be32(b, at + 12)?);
    loop {
        let len = be32(b, at)? as usize;
        let kind = b.get(at + 4..at + 8)?;
        at = at.checked_add(12 + len)?;
        if at > b.len() {
            return None;
        }
        if kind == b"IEND" {
            return Some((at, width, height));
        }
    }
}

fn jpeg_extent(b: &[u8]) -> Option<(usize, u32, u32)> {
    let mut at = 2;
    let mut size = None;
    loop {
        if *b.get(at)? != 0xFF {
            return None;
        }
        while *b.get(at + 1)? == 0xFF {
            at += 1;
        }
        let marker = *b.get(at + 1)?;
        match marker {
            0xD9 => {
                let (width, height) = size?;
                return Some((at + 2, width, height));
            }
            0x01 | 0xD0..=0xD7 => at += 2,
            _ => {
                let len = be16(b, at + 2)? as usize;
                if len < 2 {
                    return None;
                }
                if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
                    size = Some((be16(b, at + 7)?, be16(b, at + 5)?));
                }
                at = at.checked_add(2 + len)?;
                if marker == 0xDA {
                    loop {
                        if *b.get(at)? == 0xFF && !matches!(*b.get(at + 1)?, 0x00 | 0xD0..=0xD7) {
                            break;
                        }
                        at += 1;
                    }
                }
            }
        }
    }
}

pub fn data_url(kind: &str, bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4 + kind.len() + 13);
    out.push_str("data:");
    out.push_str(kind);
    out.push_str(";base64,");
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16
            | (*chunk.get(1).unwrap_or(&0) as u32) << 8
            | *chunk.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= chunk.len() {
                ABC[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(tag: &str) -> Temp {
            let dir = std::env::temp_dir().join(format!(
                "vil-save-transfer-{tag}-{}-{}",
                std::process::id(),
                now_nanos().unwrap()
            ));
            fs::create_dir_all(&dir).unwrap();
            Temp(dir)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn put_slot(
        title: &Path,
        user: &str,
        name: &str,
        display: &str,
        v: u32,
        data: &[impl AsRef<[u8]>],
    ) -> PathBuf {
        let container = title
            .join("saves")
            .join(user)
            .join("config")
            .join(container_folder(name));
        let version = container.join(format!("v{v}"));
        fs::create_dir_all(&version).unwrap();
        let names: Vec<String> = (0..data.len()).map(|i| format!("blob{i}")).collect();
        for (i, bytes) in data.iter().enumerate() {
            fs::write(version.join(i.to_string()), bytes.as_ref()).unwrap();
        }
        let parts = [name, display]
            .into_iter()
            .chain(names.iter().map(String::as_str));
        fs::write(version.join("manifest"), manifest(parts)).unwrap();
        container
    }

    #[test]
    fn manifests_read_back_and_reject_damage() {
        let bytes = manifest(["Slot01", "Vice City", "data"]);
        assert_eq!(
            parse_manifest(&bytes).unwrap(),
            ["Slot01", "Vice City", "data"]
        );
        assert!(parse_manifest(&bytes[..bytes.len() - 1]).is_none());
        assert!(parse_manifest(&[9, 0, 0, 0, b'a']).is_none());
        assert_eq!(parse_manifest(&[]).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn slots_take_the_highest_whole_version() {
        let t = Temp::new("slots");
        let title = t.0.join(TITLE);
        let container = put_slot(&title, "u1", "Slot01", "Old name", 1, &[b"one"]);
        put_slot(&title, "u1", "Slot01", "New name", 2, &[b"two!"]);
        fs::create_dir_all(container.join("v3")).unwrap();
        fs::write(
            container.join("v3/manifest"),
            manifest(["Slot01", "Broken", "a"]),
        )
        .unwrap();
        fs::create_dir_all(container.join("v4.new")).unwrap();
        let wrong = title.join("saves/u1/config/Other~0000000000000000/v1");
        fs::create_dir_all(&wrong).unwrap();
        fs::write(wrong.join("manifest"), manifest(["Slot02", "x"])).unwrap();
        let found = slots(&title.join("saves"));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].display, "New name");
        assert_eq!(found[0].bytes, 4);
        assert_eq!(
            found[0].relative,
            Path::new("u1")
                .join("config")
                .join(container_folder("Slot01"))
        );
    }

    #[test]
    fn finds_larp_darner_and_forks_but_not_our_own() {
        let t = Temp::new("find");
        let local = t.0.join("Local");
        let roaming = t.0.join("Roaming");
        put_slot(
            &local.join("larp/data").join(TITLE),
            "u",
            "A",
            "A",
            1,
            &[b"a"],
        );
        put_slot(
            &local.join("darner/data").join(TITLE),
            "u",
            "B",
            "B",
            1,
            &[b"b"],
        );
        put_slot(
            &roaming.join("GimzzyLarp/data").join(TITLE),
            "u",
            "C",
            "C",
            1,
            &[b"c"],
        );
        fs::create_dir_all(roaming.join("larp-empty/data").join(TITLE).join("saves")).unwrap();
        let ws = t.0.join("DVR Launcher");
        put_slot(
            &ws.join("data/build").join(TITLE),
            "u",
            "D",
            "D",
            1,
            &[b"d"],
        );
        let places = Places {
            local: Some(local.clone()),
            roaming: Some(roaming),
            larp_data_dir: Some(ws.join("data/build")),
            ..Places::default()
        };
        let found = find(&places, &[ws]);
        let kinds: Vec<_> = found.iter().map(|s| (s.kind, s.name.as_str())).collect();
        assert_eq!(
            kinds,
            [
                (Kind::Larp, ""),
                (Kind::Darner, ""),
                (Kind::Fork, "GimzzyLarp")
            ]
        );
        assert!(found.iter().all(|s| s.slots.len() == 1));
    }

    #[test]
    fn darner_data_dir_wins_and_folders_txt_is_read() {
        let t = Temp::new("darner");
        let local = t.0.join("Local");
        let picked = t.0.join("Games/darner-home");
        fs::create_dir_all(local.join("darner")).unwrap();
        fs::write(
            local.join("darner/folders.txt"),
            format!("DARNER_HOME={}\r\n", picked.display()),
        )
        .unwrap();
        put_slot(&picked.join("data").join(TITLE), "u", "A", "A", 1, &[b"a"]);
        let places = Places {
            local: Some(local),
            ..Places::default()
        };
        let found = find(&places, &[]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind, Kind::Darner);
        let set = Places {
            darner_data_dir: Some(t.0.join("elsewhere")),
            ..Places::default()
        };
        assert_eq!(set.darner(), [t.0.join("elsewhere")]);
    }

    #[test]
    fn finds_stories_in_other_launchers_and_other_ports() {
        let t = Temp::new("extra");
        let americas = t.0.join("CNF-Larp-Community").join("data");
        put_slot(&americas.join(TITLE), "u", "A", "Chapter 1", 5, &[b"a"]);
        let port = t.0.join("ws").join("data").join("vodka");
        put_slot(&port.join(TITLE), "u", "B", "Chapter 2", 9, &[b"b"]);
        let places = Places {
            extra: vec![
                ("LarpCity · Americas Launcher".into(), americas.clone()),
                ("Vodka".into(), port.join(TITLE)),
                ("Empty".into(), t.0.join("nothing")),
            ],
            ..Places::default()
        };
        let found = find(&places, &[]);
        let names: Vec<&str> = found.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["LarpCity · Americas Launcher", "Vodka"]);
        assert!(newest(&found[1].slots).is_some());
        let copy = t.0.join("copy");
        assert!(copy_tree(&found[0].title.join("saves"), &copy).unwrap() >= 1);
        assert_eq!(slots(&copy).len(), 1);
        assert!(find(&places, &[t.0.join("ws")])
            .iter()
            .all(|s| s.name != "Vodka"));
    }

    #[test]
    fn a_picked_folder_is_read_at_any_level() {
        let t = Temp::new("picked");
        let ignition = t.0.join("Ignition");
        put_slot(
            &ignition.join("data").join(TITLE),
            "u",
            "A",
            "A",
            1,
            &[b"a"],
        );
        fs::write(ignition.join("Ignition.exe"), b"").unwrap();
        let source = in_folder(&ignition).unwrap();
        assert_eq!(source.kind, Kind::Ignition);
        assert_eq!(source.title, ignition.join("data").join(TITLE));
        let title = ignition.join("data").join(TITLE);
        assert_eq!(in_folder(&title).unwrap().kind, Kind::Folder);
        assert_eq!(in_folder(&title.join("saves")).unwrap().title, title);
        assert!(in_folder(&t.0).is_none());
    }

    #[test]
    fn import_copies_saves_and_storage_only_and_leaves_the_source() {
        let t = Temp::new("import");
        let from = t.0.join("larp/data").join(TITLE);
        put_slot(
            &from,
            "larp-user",
            "Slot01",
            "Vice City",
            3,
            &[b"save data".as_slice(), b"more"],
        );
        put_slot(&from, "larp-user", "Slot02", "Keys", 1, &[b"x"]);
        fs::create_dir_all(from.join("storage/profile")).unwrap();
        fs::write(from.join("storage/profile/stats"), b"theirs").unwrap();
        fs::write(from.join("storage/settings.ini"), b"no").unwrap();
        fs::create_dir_all(from.join("temp")).unwrap();
        fs::write(from.join("temp/junk"), b"no").unwrap();
        fs::write(from.join("settings.ini"), b"no").unwrap();
        let before = fs::read_dir(&from).unwrap().count();

        let dest = t.0.join("ws/data/build").join(TITLE);
        put_slot(&dest, "0009000000000001", "Slot02", "Mine", 5, &[b"mine"]);
        fs::create_dir_all(dest.join("storage")).unwrap();
        fs::write(dest.join("storage/only-mine"), b"kept").unwrap();

        let source = in_folder(&t.0.join("larp")).unwrap();
        assert!(source.has_storage());
        let home = Path::new("0009000000000001").join("config");
        let planned: Vec<_> = plan(&source.slots, &dest.join("saves"))
            .into_iter()
            .map(|(_, target)| target)
            .collect();
        assert!(planned
            .iter()
            .all(|p| p.starts_with(dest.join("saves").join(&home))));

        let done = import(&source, &dest).unwrap();
        assert_eq!(
            done,
            Imported {
                slots: 2,
                storage_files: 1
            }
        );
        let now = slots(&dest.join("saves"));
        assert_eq!(now.len(), 2);
        let two = now.iter().find(|s| s.name == "Slot02").unwrap();
        assert_eq!(two.display, "Keys");
        assert!(two.version.ends_with("v1"));
        let one = now.iter().find(|s| s.name == "Slot01").unwrap();
        assert_eq!(fs::read(one.version.join("0")).unwrap(), b"save data");
        assert_eq!(
            fs::read(dest.join("storage/profile/stats")).unwrap(),
            b"theirs"
        );
        assert_eq!(fs::read(dest.join("storage/only-mine")).unwrap(), b"kept");
        assert!(!dest.join("storage/settings.ini").exists());
        assert!(!dest.join("settings.ini").exists());
        assert!(!dest.join("temp").exists());
        let leftovers = fs::read_dir(dest.join("saves").join(&home))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(".vil-"))
            .count();
        assert_eq!(leftovers, 0);
        assert_eq!(fs::read_dir(&from).unwrap().count(), before);
        assert_eq!(slots(&from.join("saves")).len(), 2);
        let own = Source {
            kind: Kind::Folder,
            name: String::new(),
            title: dest.clone(),
            slots: slots(&dest.join("saves")),
        };
        assert!(import(&own, &dest).is_err());
    }

    #[test]
    fn a_fresh_build_gets_the_source_layout() {
        let t = Temp::new("fresh");
        let from = t.0.join("from").join(TITLE);
        put_slot(&from, "u7", "Slot01", "A", 1, &[b"a"]);
        let source = in_folder(&from).unwrap();
        let dest = t.0.join("to").join(TITLE);
        import(&source, &dest).unwrap();
        assert!(dest
            .join("saves/u7/config")
            .join(container_folder("Slot01"))
            .join("v1/manifest")
            .is_file());
    }

    #[test]
    fn rename_writes_a_new_version_the_way_larp_does() {
        let t = Temp::new("rename");
        let title = t.0.join(TITLE);
        let container = put_slot(&title, "u", "Slot01", "Vice City", 2, &[b"data0", b"data1"]);
        fs::create_dir_all(container.join("v7.new")).unwrap();
        let saves = title.join("saves");
        let relative = slots(&saves)[0].relative.to_string_lossy().into_owned();
        rename(&saves, &relative, "  Leonida Keys ").unwrap();
        let v8 = container.join("v8");
        assert_eq!(
            parse_manifest(&fs::read(v8.join("manifest")).unwrap()).unwrap(),
            ["Slot01", "Leonida Keys", "blob0", "blob1"]
        );
        assert_eq!(fs::read(v8.join("1")).unwrap(), b"data1");
        assert!(container.join("v2/manifest").is_file());
        assert!(!container.join("v8.new").exists());
        let now = slot_at(&saves, &relative).unwrap();
        assert_eq!(now.display, "Leonida Keys");
        assert_eq!(now.name, "Slot01");
        rename(&saves, &relative, "Leonida Keys").unwrap();
        assert!(!container.join("v9").exists());
        assert!(rename(&saves, &relative, "   ").is_err());
        assert!(rename(&saves, &relative, &"x".repeat(201)).is_err());
        assert!(rename(&saves, &relative, "a\nb").is_err());
        assert!(rename(&saves, "../x", "a").is_err());
        assert!(rename(&saves, "u/config/Nope~0000000000000000", "a").is_err());
    }

    #[test]
    fn rename_refuses_a_slot_missing_files() {
        let t = Temp::new("rename-missing");
        let title = t.0.join(TITLE);
        let container = put_slot(&title, "u", "Slot01", "A", 1, &[b"a", b"b"]);
        fs::remove_file(container.join("v1/1")).unwrap();
        let relative = Path::new("u/config").join(container_folder("Slot01"));
        assert!(rename(&title.join("saves"), &relative.to_string_lossy(), "B").is_err());
        assert!(!container.join("v2").exists());
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut chunk = |kind: &[u8], data: &[u8]| {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            out.extend_from_slice(&[0; 4]);
        };
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
        chunk(b"IHDR", &ihdr);
        chunk(b"IDAT", &[1, 2, 3]);
        chunk(b"IEND", &[]);
        out
    }

    fn jpeg(width: u16, height: u16) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0];
        out.extend_from_slice(&[0xFF, 0xC0, 0, 11, 8]);
        out.extend_from_slice(&height.to_be_bytes());
        out.extend_from_slice(&width.to_be_bytes());
        out.extend_from_slice(&[1, 1, 0x11, 0]);
        out.extend_from_slice(&[
            0xFF, 0xDA, 0, 2, 1, 0xFF, 0x00, 2, 0xFF, 0xD3, 3, 0xFF, 0xD9,
        ]);
        out
    }

    #[test]
    fn pictures_are_found_by_their_structure() {
        let mut blob = b"header".to_vec();
        blob.extend(png(16, 16));
        let big = png(320, 180);
        blob.extend(&big);
        blob.extend(b"trailer");
        assert_eq!(find_picture(&blob), Some(("image/png", big)));
        let photo = jpeg(640, 360);
        let mut blob = vec![0; 10];
        blob.extend(&photo);
        blob.extend([0xAB; 5]);
        assert_eq!(find_picture(&blob), Some(("image/jpeg", photo)));
        assert_eq!(find_picture(b"no picture here"), None);
        let cut = jpeg(640, 360);
        assert_eq!(find_picture(&cut[..cut.len() - 2]), None);
    }

    #[test]
    fn a_slot_picture_comes_from_its_data_files() {
        let t = Temp::new("picture");
        let title = t.0.join(TITLE);
        let mut data = vec![7u8; 30];
        data.extend(png(200, 120));
        put_slot(&title, "u", "Slot01", "A", 1, &[b"small".as_slice(), &data]);
        let slot = &slots(&title.join("saves"))[0];
        let (kind, bytes) = picture(slot).unwrap();
        assert_eq!(kind, "image/png");
        assert!(data_url(kind, &bytes).starts_with("data:image/png;base64,iVBORw0KGgo"));
        assert_eq!(data_url("x", b"f"), "data:x;base64,Zg==");
    }
}
