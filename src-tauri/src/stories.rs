use crate::save_fs::{self, Fingerprint};
use crate::save_ops::{self, Swap};
use crate::save_store::{self, FileSum, Meta, SlotInfo, Store, TITLE};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

pub(crate) const EXTENSION: &str = "dvrstory";
const FORMAT: u32 = 1;
const KIND: &str = "dvrstory";
const INFO: &str = "story.json";
const OPEN: &str = ".session";
const OPEN_FILE: &str = "session.json";
const MAX_NAME: usize = 40;
const MAX_BYTES: u64 = 256 << 20;
const MAX_FILES: usize = 8192;
const MAX_DEPTH: usize = 12;
const MAX_INFO: u64 = 4 << 20;

static BUSY: Mutex<()> = Mutex::new(());
static GAME_BUILDS: Mutex<BTreeMap<PathBuf, (String, String)>> = Mutex::new(BTreeMap::new());

fn hold() -> MutexGuard<'static, ()> {
    BUSY.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct Info {
    pub(crate) format: u32,
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) kind: String,
    pub(crate) made: u64,
    pub(crate) played: Option<u64>,
    pub(crate) from: Option<String>,
    pub(crate) family: String,
    pub(crate) port: String,
    pub(crate) build: String,
    pub(crate) game: String,
    pub(crate) slots: Vec<SlotInfo>,
    pub(crate) bytes: u64,
}

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub(crate) struct Here {
    pub(crate) family: String,
    pub(crate) port: String,
    pub(crate) build: String,
    pub(crate) game: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Shared {
    kind: String,
    format: u32,
    name: String,
    family: String,
    port: String,
    build: String,
    game: String,
    made: u64,
    slots: Vec<SlotInfo>,
    files: BTreeMap<String, FileSum>,
    sum: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Open {
    format: u32,
    story: String,
    name: String,
    data: PathBuf,
    store: PathBuf,
    dvr: u32,
    game: Option<u32>,
    at: u64,
    mine: BTreeMap<String, FileSum>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Refused {
    NotStory,
    Newer,
    Damaged,
    Empty,
    Game,
}

impl Refused {
    fn text(self) -> &'static str {
        match self {
            Refused::NotStory => msg_str!("This is not a story file from DVR."),
            Refused::Newer => {
                msg_str!("This story was made by a newer DVR. Update DVR, then try again.")
            }
            Refused::Damaged => {
                msg_str!("This story file is damaged or was changed after it was made.")
            }
            Refused::Empty => msg_str!("This story has no save in it."),
            Refused::Game => {
                msg_str!("This story is from another game build, so your game cannot load it.")
            }
        }
    }

    fn error(self) -> io::Error {
        io::Error::new(ErrorKind::InvalidData, self.text())
    }
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct Preview {
    pub(crate) refused: Option<Refused>,
    pub(crate) reason: Option<String>,
    pub(crate) name: String,
    pub(crate) family: String,
    pub(crate) port: String,
    pub(crate) build: String,
    pub(crate) game: String,
    pub(crate) made: u64,
    pub(crate) slots: Vec<SlotInfo>,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
    pub(crate) here: Here,
}

pub(crate) enum Start<'a> {
    Mine(&'a Path),
    Fresh,
    Copy(&'a str),
}

pub(crate) enum Pick<'a> {
    Mine(&'a Path),
    Story(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Settled {
    Clear,
    Finished,
    Waiting,
}

struct Parts {
    saves: PathBuf,
    storage: PathBuf,
}

impl Parts {
    fn live(data: &Path) -> Parts {
        let title = data.join(TITLE);
        Parts {
            saves: title.join("saves"),
            storage: title.join("storage"),
        }
    }

    fn kept(dir: &Path) -> Parts {
        Parts {
            saves: dir.join("saves"),
            storage: dir.join("storage"),
        }
    }
}

fn invalid(text: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, text)
}

fn gone() -> io::Error {
    io::Error::new(
        ErrorKind::NotFound,
        msg_str!("This story is no longer here."),
    )
}

pub(crate) fn in_game() -> io::Error {
    io::Error::other(msg_str!(
        "A story is still in the game. Close the game, then try again."
    ))
}

fn kept(relative: &Path) -> bool {
    !save_store::game_options(relative) && save_store::keep_storage(relative)
}

fn plain_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.bytes().all(|b| b.is_ascii_digit())
}

pub(crate) fn story_key(id: &str) -> String {
    format!("story-{id}")
}

pub(crate) fn clean_name(name: &str) -> io::Result<String> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = name.chars().count();
    if count == 0 || count > MAX_NAME || name.chars().any(char::is_control) {
        return Err(invalid(msg_str!(
            "Give the story a name of 1 to 40 characters."
        )));
    }
    Ok(name)
}

fn free_name(root: &Path, name: &str, except: Option<&str>) -> io::Result<()> {
    let wanted = name.to_lowercase();
    if list(root)
        .iter()
        .any(|info| Some(info.id.as_str()) != except && info.name.to_lowercase() == wanted)
    {
        return Err(io::Error::new(
            ErrorKind::AlreadyExists,
            msg_str!("Another story already has this name."),
        ));
    }
    Ok(())
}

fn story_dir(root: &Path, id: &str) -> io::Result<PathBuf> {
    let dir = root.join(id);
    if !plain_id(id) || !dir.join(INFO).is_file() {
        return Err(gone());
    }
    Ok(dir)
}

fn new_id(root: &Path) -> String {
    loop {
        let id = save_fs::nanos().to_string();
        if !save_fs::exists(&root.join(&id)) {
            return id;
        }
    }
}

fn pending_name(tag: &str) -> String {
    format!(".{tag}-{}-{}", std::process::id(), save_fs::nanos())
}

fn read_info(dir: &Path) -> Option<Info> {
    let bytes = fs::read(dir.join(INFO)).ok()?;
    let mut info: Info = serde_json::from_slice(&bytes).ok()?;
    info.id = dir.file_name()?.to_str()?.to_owned();
    Some(info)
}

fn write_info(dir: &Path, info: &Info) -> io::Result<()> {
    let text = serde_json::to_vec_pretty(info).map_err(io::Error::other)?;
    save_fs::write_small(&dir.join(INFO), &text)
}

fn tree_bytes(path: &Path) -> u64 {
    save_fs::walk(path, &save_fs::every)
        .ok()
        .flatten()
        .map_or(0, |listing| {
            listing.files.iter().map(|(_, bytes)| bytes).sum()
        })
}

fn describe(info: &mut Info, dir: &Path) {
    info.slots = save_store::slot_infos(&dir.join("saves"));
    info.bytes = tree_bytes(&dir.join("saves")) + tree_bytes(&dir.join("storage"));
}

fn sums(saves: &Fingerprint, storage: &Fingerprint) -> BTreeMap<String, FileSum> {
    let mut out = BTreeMap::new();
    for (part, found) in [("saves", saves), ("storage", storage)] {
        for (name, sum) in save_store::keyed(found) {
            out.insert(format!("{part}/{name}"), sum);
        }
    }
    out
}

fn sums_of(parts: &Parts) -> io::Result<BTreeMap<String, FileSum>> {
    Ok(sums(
        &save_fs::fingerprint(&parts.saves, &save_fs::every)?,
        &save_fs::fingerprint(&parts.storage, &kept)?,
    ))
}

fn copy_parts(from: &Parts, to: &Path) -> io::Result<BTreeMap<String, FileSum>> {
    let saves = save_fs::copy_verified(&from.saves, &to.join("saves"), &save_fs::every)?;
    fs::create_dir_all(to.join("saves"))?;
    let storage = save_fs::copy_verified(&from.storage, &to.join("storage"), &kept)?;
    fs::create_dir_all(to.join("storage"))?;
    Ok(sums(&saves, &storage))
}

fn stage_from(dir: &Path, stage: &Path, live_storage: &Path) -> io::Result<Vec<String>> {
    save_fs::copy_verified(&dir.join("saves"), &stage.join("saves"), &save_fs::every)?;
    fs::create_dir_all(stage.join("saves"))?;
    let storage = stage.join("storage");
    save_fs::copy_verified(&dir.join("storage"), &storage, &kept)?;
    save_fs::copy_verified(live_storage, &storage, &save_store::kept_live)?;
    fs::create_dir_all(&storage)?;
    Ok(save_store::slot_infos(&stage.join("saves"))
        .into_iter()
        .filter(|slot| slot.healthy)
        .map(|slot| slot.name)
        .collect())
}

fn publish(
    root: &Path,
    mut info: Info,
    fill: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<Info> {
    fs::create_dir_all(root)?;
    let pending = root.join(pending_name("pending"));
    fs::create_dir(&pending)?;
    let result = (|| {
        fill(&pending)?;
        fs::create_dir_all(pending.join("saves"))?;
        fs::create_dir_all(pending.join("storage"))?;
        info.format = FORMAT;
        info.id = new_id(root);
        describe(&mut info, &pending);
        write_info(&pending, &info)?;
        save_fs::rename_durable(&pending, &root.join(&info.id))?;
        Ok(info)
    })();
    if result.is_err() {
        let _ = save_fs::remove_retry(&pending);
    }
    result
}

pub(crate) fn list(root: &Path) -> Vec<Info> {
    let mut out: Vec<Info> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            entry.file_name().to_str().is_some_and(plain_id)
                && entry.file_type().is_ok_and(|kind| kind.is_dir())
        })
        .filter_map(|entry| read_info(&entry.path()))
        .collect();
    out.sort_by(|a, b| {
        b.played
            .unwrap_or(b.made)
            .cmp(&a.played.unwrap_or(a.made))
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

pub(crate) fn create(root: &Path, name: &str, start: Start, here: &Here) -> io::Result<Info> {
    let _held = hold();
    let name = clean_name(name)?;
    free_name(root, &name, None)?;
    let (from, kind) = match start {
        Start::Mine(data) => (Some(Parts::live(data)), "copy"),
        Start::Fresh => (None, "fresh"),
        Start::Copy(id) => (Some(Parts::kept(&story_dir(root, id)?)), "copy"),
    };
    let info = Info {
        name,
        kind: kind.to_owned(),
        made: save_fs::now_secs(),
        family: here.family.clone(),
        port: here.port.clone(),
        build: here.build.clone(),
        game: here.game.clone(),
        ..Info::default()
    };
    publish(root, info, |pending| match &from {
        Some(parts) => copy_parts(parts, pending).map(|_| ()),
        None => Ok(()),
    })
}

pub(crate) fn rename(root: &Path, id: &str, name: &str) -> io::Result<Info> {
    let _held = hold();
    let dir = story_dir(root, id)?;
    let name = clean_name(name)?;
    free_name(root, &name, Some(id))?;
    let mut info = read_info(&dir).ok_or_else(gone)?;
    info.name = name;
    write_info(&dir, &info)?;
    Ok(info)
}

pub(crate) fn remove(root: &Path, id: &str, deleted: &Path) -> io::Result<PathBuf> {
    let _held = hold();
    let dir = story_dir(root, id)?;
    if read_open(root).is_some_and(|open| open.story == id) {
        return Err(in_game());
    }
    let port = root
        .file_name()
        .map_or_else(|| "port".into(), |name| name.to_string_lossy().into_owned());
    let to = deleted
        .join(format!("{}-{}", std::process::id(), save_fs::nanos()))
        .join("stories")
        .join(port)
        .join(id);
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    save_fs::rename_durable(&dir, &to)?;
    Ok(to)
}

pub(crate) fn open_story(root: &Path) -> Option<String> {
    read_open(root).map(|open| open.story)
}

fn safe_part(part: &str) -> bool {
    let upper = part.to_ascii_uppercase();
    let stem = upper.split('.').next().unwrap_or_default();
    !part.is_empty()
        && part.len() <= 128
        && !part.starts_with(['.', ' '])
        && !part.ends_with(['.', ' '])
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_~. ()+".contains(&b))
        && !matches!(stem, "CON" | "PRN" | "AUX" | "NUL")
        && !(stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
}

fn safe_name(name: &str) -> bool {
    let mut parts = name.split('/');
    let top = parts.next().unwrap_or_default();
    let rest: Vec<&str> = parts.collect();
    (top == "saves" || top == "storage")
        && !rest.is_empty()
        && rest.len() <= MAX_DEPTH
        && rest.iter().all(|part| safe_part(part))
}

fn sha_hex(bytes: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, bytes);
    let mut sum = [0u8; 32];
    sum.copy_from_slice(digest.as_ref());
    save_fs::hex(&sum)
}

fn whole(files: &BTreeMap<String, FileSum>) -> String {
    let mut text = String::new();
    for (name, sum) in files {
        text.push_str(&format!("{name}\n{}\n{}\n", sum.bytes, sum.sha256));
    }
    sha_hex(text.as_bytes())
}

fn packed_files(parts: &Parts) -> io::Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    let mut total = 0u64;
    for (top, dir, keep) in [
        (
            "saves",
            &parts.saves,
            &save_fs::every as &dyn Fn(&Path) -> bool,
        ),
        ("storage", &parts.storage, &kept as &dyn Fn(&Path) -> bool),
    ] {
        let Some(listing) = save_fs::walk(dir, keep)? else {
            continue;
        };
        for (relative, bytes) in listing.files {
            let pieces: Vec<String> = relative
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect();
            let name = format!("{top}/{}", pieces.join("/"));
            if !safe_name(&name) {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    msg_str!("A file in this story has a name DVR cannot share."),
                ));
            }
            total += bytes;
            if out.len() >= MAX_FILES || total > MAX_BYTES {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    msg_str!("This story is too big to share."),
                ));
            }
            out.push((name, listing.root.join(relative)));
        }
    }
    Ok(out)
}

pub(crate) fn export(
    root: &Path,
    pick: Pick,
    name: &str,
    here: &Here,
    dest: &Path,
) -> io::Result<()> {
    let _held = hold();
    let (parts, mut shared) = match pick {
        Pick::Mine(data) => (
            Parts::live(data),
            Shared {
                name: clean_name(name)?,
                family: here.family.clone(),
                port: here.port.clone(),
                build: here.build.clone(),
                game: here.game.clone(),
                made: save_fs::now_secs(),
                ..Shared::default()
            },
        ),
        Pick::Story(id) => {
            let dir = story_dir(root, id)?;
            let info = read_info(&dir).ok_or_else(gone)?;
            let or_here =
                |own: String, here: &str| if own.is_empty() { here.to_owned() } else { own };
            (
                Parts::kept(&dir),
                Shared {
                    name: info.name,
                    family: or_here(info.family, &here.family),
                    port: or_here(info.port, &here.port),
                    build: or_here(info.build, &here.build),
                    game: or_here(info.game, &here.game),
                    made: info.made,
                    ..Shared::default()
                },
            )
        }
    };
    shared.kind = KIND.to_owned();
    shared.format = FORMAT;
    shared.slots = save_store::slot_infos(&parts.saves);
    let files = packed_files(&parts)?;
    if !files.iter().any(|(name, _)| name.starts_with("saves/")) {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            msg_str!("This story has no save yet, so there is nothing to share."),
        ));
    }
    let options = SimpleFileOptions::default();
    let mut archive = ZipWriter::new(io::Cursor::new(Vec::new()));
    for (name, path) in files {
        let mut bytes = Vec::new();
        File::open(&path)?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)?;
        shared.files.insert(
            name.clone(),
            FileSum {
                bytes: bytes.len() as u64,
                sha256: sha_hex(&bytes),
            },
        );
        archive
            .start_file(name, options)
            .map_err(io::Error::other)?;
        archive.write_all(&bytes)?;
    }
    shared.sum = whole(&shared.files);
    let text = serde_json::to_vec_pretty(&shared).map_err(io::Error::other)?;
    archive
        .start_file(INFO, options)
        .map_err(io::Error::other)?;
    archive.write_all(&text)?;
    let bytes = archive.finish().map_err(io::Error::other)?.into_inner();
    save_fs::write_small(dest, &bytes)
}

fn open_package(path: &Path) -> Result<(ZipArchive<File>, Shared), Refused> {
    let file = File::open(path).map_err(|_| Refused::NotStory)?;
    if file.metadata().map_or(0, |meta| meta.len()) > MAX_BYTES + MAX_INFO {
        return Err(Refused::Damaged);
    }
    let mut archive = ZipArchive::new(file).map_err(|_| Refused::NotStory)?;
    if archive.len() > MAX_FILES * 2 + 1 {
        return Err(Refused::Damaged);
    }
    let shared: Shared = {
        let entry = archive.by_name(INFO).map_err(|_| Refused::NotStory)?;
        if entry.size() > MAX_INFO {
            return Err(Refused::Damaged);
        }
        let mut bytes = Vec::new();
        entry
            .take(MAX_INFO + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Refused::Damaged)?;
        serde_json::from_slice(&bytes).map_err(|_| Refused::NotStory)?
    };
    if shared.kind != KIND {
        return Err(Refused::NotStory);
    }
    if shared.format > FORMAT {
        return Err(Refused::Newer);
    }
    let total = shared
        .files
        .values()
        .try_fold(0u64, |total, sum| total.checked_add(sum.bytes));
    let plain_sum =
        |sum: &FileSum| sum.sha256.len() == 64 && sum.sha256.bytes().all(|b| b.is_ascii_hexdigit());
    if shared.format == 0
        || shared.files.len() > MAX_FILES
        || total.is_none_or(|total| total > MAX_BYTES)
        || !shared
            .files
            .iter()
            .all(|(name, sum)| safe_name(name) && plain_sum(sum))
        || whole(&shared.files) != shared.sum
    {
        return Err(Refused::Damaged);
    }
    if !shared.files.keys().any(|name| name.starts_with("saves/")) {
        return Err(Refused::Empty);
    }
    Ok((archive, shared))
}

fn each_file(
    archive: &mut ZipArchive<File>,
    shared: &Shared,
    mut put: impl FnMut(&str, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let mut seen = BTreeSet::new();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|_| Refused::Damaged.error())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry
            .name()
            .map_err(|_| Refused::Damaged.error())?
            .into_owned();
        if name == INFO {
            continue;
        }
        let Some(sum) = shared.files.get(&name) else {
            return Err(Refused::Damaged.error());
        };
        if entry.is_symlink()
            || entry.enclosed_name().is_none()
            || entry.size() != sum.bytes
            || !seen.insert(name.clone())
        {
            return Err(Refused::Damaged.error());
        }
        let mut bytes = Vec::new();
        (&mut entry)
            .take(sum.bytes + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Refused::Damaged.error())?;
        if bytes.len() as u64 != sum.bytes || sha_hex(&bytes) != sum.sha256 {
            return Err(Refused::Damaged.error());
        }
        put(&name, &bytes)?;
    }
    if seen.len() != shared.files.len() {
        return Err(Refused::Damaged.error());
    }
    Ok(())
}

fn mismatch(shared: &Shared, here: &Here) -> Option<Refused> {
    (!shared.game.is_empty() && !here.game.is_empty() && shared.game != here.game)
        .then_some(Refused::Game)
}

pub(crate) fn preview(path: &Path, here: &Here) -> Preview {
    let refused = |why: Refused| Preview {
        refused: Some(why),
        reason: Some(crate::i18n::localize(why.text())),
        name: String::new(),
        family: String::new(),
        port: String::new(),
        build: String::new(),
        game: String::new(),
        made: 0,
        slots: Vec::new(),
        files: 0,
        bytes: 0,
        here: here.clone(),
    };
    let (mut archive, shared) = match open_package(path) {
        Ok(found) => found,
        Err(why) => return refused(why),
    };
    if let Err(error) = each_file(&mut archive, &shared, |_, _| Ok(())) {
        let mut out = refused(Refused::Damaged);
        if error.kind() != ErrorKind::InvalidData {
            out.reason = Some(save_fs::plain(&error));
        }
        return out;
    }
    let why = mismatch(&shared, here);
    Preview {
        refused: why,
        reason: why.map(|why| crate::i18n::localize(why.text())),
        bytes: shared.files.values().map(|sum| sum.bytes).sum(),
        files: shared.files.len(),
        name: shared.name,
        family: shared.family,
        port: shared.port,
        build: shared.build,
        game: shared.game,
        made: shared.made,
        slots: shared.slots,
        here: here.clone(),
    }
}

pub(crate) fn import(root: &Path, path: &Path, name: &str, here: &Here) -> io::Result<Info> {
    let _held = hold();
    let name = clean_name(name)?;
    free_name(root, &name, None)?;
    let (mut archive, shared) = open_package(path).map_err(Refused::error)?;
    if let Some(why) = mismatch(&shared, here) {
        return Err(why.error());
    }
    let info = Info {
        name,
        kind: "import".to_owned(),
        made: save_fs::now_secs(),
        from: Some(shared.name.clone()),
        family: shared.family.clone(),
        port: shared.port.clone(),
        build: shared.build.clone(),
        game: shared.game.clone(),
        ..Info::default()
    };
    publish(root, info, |pending| {
        each_file(&mut archive, &shared, |name, bytes| {
            let target = name
                .split('/')
                .fold(pending.to_path_buf(), |path, part| path.join(part));
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)?;
            file.write_all(bytes)?;
            file.sync_all()
        })
    })
}

fn read_open(root: &Path) -> Option<Open> {
    let bytes = fs::read(root.join(OPEN).join(OPEN_FILE)).ok()?;
    serde_json::from_slice::<Open>(&bytes)
        .ok()
        .filter(|open| plain_id(&open.story))
}

fn close(root: &Path) -> io::Result<()> {
    let open = root.join(OPEN);
    save_fs::remove_retry(&open.join(OPEN_FILE))?;
    save_fs::crash_point("story-closing");
    save_fs::remove_retry(&open)
}

fn live_is_mine(open: &Open) -> io::Result<bool> {
    Ok(sums_of(&Parts::live(&open.data))? == open.mine)
}

pub(crate) fn begin(
    root: &Path,
    workspace: &Path,
    store: &Store,
    data: &Path,
    id: &str,
    meta: &Meta,
) -> io::Result<()> {
    let _held = hold();
    if settle_held(root, workspace)? == Settled::Waiting {
        return Err(in_game());
    }
    let dir = story_dir(root, id)?;
    let info = read_info(&dir).ok_or_else(gone)?;
    let pending = root.join(pending_name("session-pending"));
    let parked = (|| {
        fs::create_dir_all(&pending)?;
        let mine = copy_parts(&Parts::live(data), &pending)?;
        let open = Open {
            format: FORMAT,
            story: id.to_owned(),
            name: info.name.clone(),
            data: data.to_path_buf(),
            store: store.root.clone(),
            dvr: std::process::id(),
            game: None,
            at: save_fs::now_secs(),
            mine,
        };
        let text = serde_json::to_vec_pretty(&open).map_err(io::Error::other)?;
        save_fs::write_new(&pending.join(OPEN_FILE), &text)?;
        save_fs::rename_durable(&pending, &root.join(OPEN))?;
        Ok(open)
    })();
    let open = match parked {
        Ok(open) => open,
        Err(error) => {
            let _ = save_fs::remove_retry(&pending);
            return Err(error);
        }
    };
    save_fs::crash_point("story-parked");
    let live_storage = data.join(TITLE).join("storage");
    let swap = Swap {
        workspace,
        store,
        data,
        meta: meta.clone(),
        op: "story",
        story: None,
    };
    match save_ops::swap_story(&swap, |stage| stage_from(&dir, stage, &live_storage)) {
        Ok(_) => {
            save_fs::crash_point("story-in");
            Ok(())
        }
        Err(error) => {
            if live_is_mine(&open).unwrap_or(false) {
                let _ = close(root);
            }
            Err(error)
        }
    }
}

pub(crate) fn note_game(root: &Path, pid: u32) {
    let _held = hold();
    if let Some(mut open) = read_open(root) {
        open.game = Some(pid);
        if let Ok(text) = serde_json::to_vec_pretty(&open) {
            let _ = save_fs::write_small(&root.join(OPEN).join(OPEN_FILE), &text);
        }
    }
}

fn replace_dir(next: &Path, dir: &Path, id: &str) -> io::Result<()> {
    if !save_fs::exists(dir) {
        return save_fs::rename_durable(next, dir);
    }
    let old = dir.with_file_name(format!(
        ".old-{id}-{}-{}",
        std::process::id(),
        save_fs::nanos()
    ));
    save_fs::rename_durable(dir, &old)?;
    save_fs::crash_point("story-aside");
    if let Err(error) = save_fs::rename_durable(next, dir) {
        let _ = save_fs::rename_durable(&old, dir);
        return Err(error);
    }
    let _ = save_fs::remove_retry(&old);
    Ok(())
}

fn keep_progress(root: &Path, open: &Open) -> io::Result<()> {
    let dir = root.join(&open.story);
    let next = root.join(format!(
        ".next-{}-{}-{}",
        open.story,
        std::process::id(),
        save_fs::nanos()
    ));
    fs::create_dir_all(&next)?;
    let result = (|| {
        copy_parts(&Parts::live(&open.data), &next)?;
        let mut info = read_info(&dir).unwrap_or_else(|| Info {
            format: FORMAT,
            name: open.name.clone(),
            kind: "copy".to_owned(),
            made: open.at,
            ..Info::default()
        });
        info.id = open.story.clone();
        info.played = Some(save_fs::now_secs());
        describe(&mut info, &next);
        write_info(&next, &info)?;
        replace_dir(&next, &dir, &open.story)
    })();
    if result.is_err() {
        let _ = save_fs::remove_retry(&next);
    }
    result
}

fn finish_held(root: &Path, workspace: &Path) -> io::Result<()> {
    let Some(open) = read_open(root) else {
        tidy(root);
        return Ok(());
    };
    if !live_is_mine(&open)? {
        keep_progress(root, &open)?;
        save_fs::crash_point("story-kept");
        let store = Store::at(open.store.clone());
        let parked = root.join(OPEN);
        let live_storage = open.data.join(TITLE).join("storage");
        let swap = Swap {
            workspace,
            store: &store,
            data: &open.data,
            meta: Meta {
                reason: "play",
                ..Meta::default()
            },
            op: "story",
            story: Some(story_key(&open.story)),
        };
        save_ops::swap_story(&swap, |stage| stage_from(&parked, stage, &live_storage))?;
        save_fs::crash_point("story-out");
        if !live_is_mine(&open)? {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                msg_str!("Your story did not come out as expected, so it was put back."),
            ));
        }
    }
    close(root)
}

#[cfg(test)]
pub(crate) fn finish(root: &Path, workspace: &Path) -> io::Result<()> {
    let _held = hold();
    finish_held(root, workspace)
}

fn settle_held(root: &Path, workspace: &Path) -> io::Result<Settled> {
    tidy(root);
    let Some(open) = read_open(root) else {
        return Ok(Settled::Clear);
    };
    let other_dvr = open.dvr != std::process::id() && !save_fs::stale(Some(open.dvr));
    let game = open.game.is_some_and(|pid| !save_fs::stale(Some(pid)));
    if other_dvr || game {
        return Ok(Settled::Waiting);
    }
    finish_held(root, workspace)?;
    Ok(Settled::Finished)
}

pub(crate) fn settle(root: &Path, workspace: &Path) -> io::Result<Settled> {
    let _held = hold();
    settle_held(root, workspace)
}

pub(crate) fn roots(all: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = fs::read_dir(all)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            !entry.file_name().to_string_lossy().starts_with('.')
                && entry.file_type().is_ok_and(|kind| kind.is_dir())
        })
        .map(|entry| entry.path())
        .collect();
    out.sort();
    out
}

fn owner_after(rest: &str, skip: usize) -> Option<u32> {
    rest.split('-').nth(skip)?.parse().ok()
}

fn tidy(root: &Path) {
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if name == OPEN {
            if !save_fs::exists(&path.join(OPEN_FILE)) {
                let _ = save_fs::remove_retry(&path);
            }
        } else if let Some(rest) = name
            .strip_prefix(".pending-")
            .or_else(|| name.strip_prefix(".session-pending-"))
        {
            if save_fs::stale(owner_after(rest, 0)) {
                let _ = save_fs::remove_retry(&path);
            }
        } else if let Some(rest) = name.strip_prefix(".next-") {
            if save_fs::stale(owner_after(rest, 1)) {
                let _ = save_fs::remove_retry(&path);
            }
        } else if let Some(rest) = name.strip_prefix(".old-") {
            if !save_fs::stale(owner_after(rest, 1)) {
                continue;
            }
            let Some(id) = rest.split('-').next().filter(|id| plain_id(id)) else {
                continue;
            };
            let home = root.join(id);
            if save_fs::exists(&home) {
                let _ = save_fs::remove_retry(&path);
            } else {
                let _ = save_fs::rename_durable(&path, &home);
            }
        } else if name.starts_with(save_fs::TRASH) {
            let _ = save_fs::remove_retry(&path);
        }
    }
    save_fs::sweep_temps(root);
}

pub(crate) fn game_build(game_dir: &Path) -> String {
    let exe = game_dir.join(crate::launcher::EXE_NAME);
    let Ok(meta) = fs::metadata(&exe) else {
        return String::new();
    };
    if crate::arabic::game_translated(game_dir) {
        return crate::arabic::RETAIL[..16].to_owned();
    }
    let stamp = format!(
        "{}:{:?}",
        meta.len(),
        meta.modified()
            .ok()
            .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
    );
    if let Some((known, build)) = GAME_BUILDS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&exe)
    {
        if *known == stamp {
            return build.clone();
        }
    }
    let build = crate::arabic::game_hash(&exe)
        .map(|hash| hash.chars().take(16).collect::<String>())
        .unwrap_or_default();
    GAME_BUILDS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(exe, (stamp, build.clone()));
    build
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_fs::tests::{child, child_dir, Temp};
    use crate::save_fs::CRASHED;
    use crate::save_store::tests::put_story;
    use crate::save_store::Source;
    use std::time::Duration;

    const DEAD: u32 = 4_000_000_003;

    struct Place {
        root: PathBuf,
        workspace: PathBuf,
        data: PathBuf,
        store: Store,
    }

    fn place(dir: &Path) -> Place {
        let workspace = dir.join("workspace");
        let mut store = Store::at(workspace.join("save-backups").join("port"));
        store.settle = Duration::ZERO;
        Place {
            root: workspace.join("stories").join("port"),
            data: workspace.join("data").join("port"),
            workspace,
            store,
        }
    }

    fn here(game: &str) -> Here {
        Here {
            family: "larp".into(),
            port: "Example port".into(),
            build: "v1.0".into(),
            game: game.into(),
        }
    }

    fn meta() -> Meta {
        Meta {
            reason: "play",
            ..Meta::default()
        }
    }

    fn live(data: &Path) -> BTreeMap<String, FileSum> {
        sums_of(&Parts::live(data)).unwrap()
    }

    fn kept_sums(root: &Path, id: &str) -> BTreeMap<String, FileSum> {
        sums_of(&Parts::kept(&root.join(id))).unwrap()
    }

    fn game_options(data: &Path, text: &str) {
        let settings = data.join(TITLE).join("storage").join("settings");
        fs::create_dir_all(&settings).unwrap();
        fs::write(settings.join("options"), text).unwrap();
    }

    fn options_of(data: &Path) -> String {
        fs::read_to_string(data.join(TITLE).join("storage/settings/options")).unwrap()
    }

    fn leftovers(root: &Path) -> Vec<String> {
        fs::read_dir(root)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with('.'))
            .collect()
    }

    fn mine_and_story(p: &Place) -> (BTreeMap<String, FileSum>, Info) {
        put_story(&p.data, "Slot01", "Chapter 3", b"my own story");
        game_options(&p.data, "ultra");
        let mine = live(&p.data);
        let story = create(&p.root, "Co-op", Start::Fresh, &here("aa")).unwrap();
        (mine, story)
    }

    #[test]
    fn names_are_checked_and_never_reused() {
        let t = Temp::new("story-names");
        let p = place(&t.0);
        assert_eq!(
            clean_name("  Co-op   with  Kai ").unwrap(),
            "Co-op with Kai"
        );
        assert!(clean_name("   ").is_err());
        assert!(clean_name(&"x".repeat(41)).is_err());
        assert!(clean_name("bad\u{7}name").is_err());
        assert_eq!(clean_name("قصة جديدة").unwrap(), "قصة جديدة");
        let first = create(&p.root, "Co-op", Start::Fresh, &here("")).unwrap();
        assert!(create(&p.root, "co-OP", Start::Fresh, &here("")).is_err());
        let second = create(&p.root, "Second", Start::Fresh, &here("")).unwrap();
        assert!(rename(&p.root, &second.id, "CO-OP").is_err());
        assert_eq!(rename(&p.root, &second.id, "Third").unwrap().name, "Third");
        assert_eq!(rename(&p.root, &first.id, "co-op").unwrap().name, "co-op");
        assert!(rename(&p.root, "../x", "Other").is_err());
        assert!(rename(&p.root, "123", "Other").is_err());
    }

    #[test]
    fn stories_are_made_from_my_story_fresh_or_another_story_and_removed_safely() {
        let t = Temp::new("story-make");
        let p = place(&t.0);
        put_story(&p.data, "Slot01", "Chapter 2", b"mine");
        game_options(&p.data, "high");
        fs::create_dir_all(p.data.join(TITLE).join("storage").join("temp")).unwrap();
        fs::write(p.data.join(TITLE).join("storage/temp/junk"), b"x").unwrap();
        let copy = create(&p.root, "Copy", Start::Mine(&p.data), &here("aa")).unwrap();
        assert_eq!(copy.kind, "copy");
        assert_eq!(copy.slots.len(), 1);
        assert_eq!(copy.slots[0].display, "Chapter 2");
        assert_eq!(kept_sums(&p.root, &copy.id), live(&p.data));
        assert!(!p.root.join(&copy.id).join("storage/settings").exists());
        assert!(!p.root.join(&copy.id).join("storage/temp").exists());
        let fresh = create(&p.root, "Fresh", Start::Fresh, &here("aa")).unwrap();
        assert!(fresh.slots.is_empty());
        assert!(p.root.join(&fresh.id).join("saves").is_dir());
        let again = create(&p.root, "Again", Start::Copy(&copy.id), &here("aa")).unwrap();
        assert_eq!(kept_sums(&p.root, &again.id), kept_sums(&p.root, &copy.id));
        assert!(create(&p.root, "Ghost", Start::Copy("42"), &here("aa")).is_err());
        assert_eq!(list(&p.root).len(), 3);
        let deleted = p.workspace.join("deleted-saves");
        let kept = remove(&p.root, &again.id, &deleted).unwrap();
        assert!(kept.join(INFO).is_file());
        assert!(!p.root.join(&again.id).exists());
        assert_eq!(list(&p.root).len(), 2);
        assert!(leftovers(&p.root).is_empty(), "{:?}", leftovers(&p.root));
    }

    type Change = dyn Fn(&str, Vec<u8>) -> Option<(String, Vec<u8>)>;

    fn rezip(from: &Path, to: &Path, change: &Change) {
        let mut archive = ZipArchive::new(File::open(from).unwrap()).unwrap();
        let mut out = ZipWriter::new(File::create(to).unwrap());
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            if let Some((name, bytes)) = change(&name, bytes) {
                out.start_file(name, SimpleFileOptions::default()).unwrap();
                out.write_all(&bytes).unwrap();
            }
        }
        out.finish().unwrap();
    }

    fn edit_info(bytes: Vec<u8>, edit: impl Fn(&mut serde_json::Value)) -> Vec<u8> {
        let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        edit(&mut value);
        serde_json::to_vec(&value).unwrap()
    }

    #[test]
    fn a_shared_story_comes_back_whole_as_a_new_story_and_bad_files_are_refused() {
        let t = Temp::new("story-share");
        let p = place(&t.0);
        put_story(&p.data, "Slot01", "Chapter 4", b"friend story");
        game_options(&p.data, "low");
        let file = t.0.join("friend.dvrstory");
        export(
            &p.root,
            Pick::Mine(&p.data),
            "Kai's story",
            &here("aa11"),
            &file,
        )
        .unwrap();
        let other = place(&t.0.join("other"));
        let seen = preview(&file, &here("aa11"));
        assert_eq!(seen.refused, None);
        assert_eq!(seen.name, "Kai's story");
        assert_eq!(seen.port, "Example port");
        assert_eq!(seen.game, "aa11");
        assert_eq!(seen.slots[0].display, "Chapter 4");
        let added = import(&other.root, &file, "From Kai", &here("aa11")).unwrap();
        assert_eq!(added.kind, "import");
        assert_eq!(added.from.as_deref(), Some("Kai's story"));
        assert_eq!(kept_sums(&other.root, &added.id), live(&p.data));
        assert!(!other.root.join(&added.id).join("storage/settings").exists());
        assert!(import(&other.root, &file, "from kai", &here("aa11")).is_err());
        let twice = import(&other.root, &file, "From Kai 2", &here("")).unwrap();
        assert_ne!(twice.id, added.id);
        assert_eq!(kept_sums(&other.root, &added.id), live(&p.data));

        let mine = create(&p.root, "Shared again", Start::Mine(&p.data), &here("aa11")).unwrap();
        let again = t.0.join("again.dvrstory");
        export(&p.root, Pick::Story(&mine.id), "", &here("bb22"), &again).unwrap();
        assert_eq!(preview(&again, &here("aa11")).name, "Shared again");

        assert_eq!(preview(&file, &here("bb22")).refused, Some(Refused::Game));
        assert!(import(&other.root, &file, "Wrong game", &here("bb22")).is_err());
        let refused = |name: &str, change: &Change| {
            let bad = t.0.join(name);
            rezip(&file, &bad, change);
            preview(&bad, &here("aa11")).refused
        };
        assert_eq!(
            refused("tampered.dvrstory", &|name, mut bytes| {
                if name.starts_with("saves/") && name.ends_with("/0") {
                    bytes[0] ^= 1;
                }
                Some((name.to_owned(), bytes))
            }),
            Some(Refused::Damaged)
        );
        assert_eq!(
            refused("missing.dvrstory", &|name, bytes| {
                (!name.ends_with("manifest")).then(|| (name.to_owned(), bytes))
            }),
            Some(Refused::Damaged)
        );
        assert_eq!(
            refused("extra.dvrstory", &|name, bytes| {
                Some(if name == INFO {
                    (name.to_owned(), bytes)
                } else {
                    (name.replace("saves/", "storage/"), bytes)
                })
            }),
            Some(Refused::Damaged)
        );
        assert_eq!(
            refused("sum.dvrstory", &|name, bytes| {
                Some(if name == INFO {
                    let bytes = edit_info(bytes, |v| v["sum"] = "0".repeat(64).into());
                    (name.to_owned(), bytes)
                } else {
                    (name.to_owned(), bytes)
                })
            }),
            Some(Refused::Damaged)
        );
        assert_eq!(
            refused("climb.dvrstory", &|name, bytes| {
                Some(if name == INFO {
                    let bytes = edit_info(bytes, |v| {
                        let files = v["files"].as_object_mut().unwrap();
                        let (key, sum) = files
                            .iter()
                            .next()
                            .map(|(k, s)| (k.clone(), s.clone()))
                            .unwrap();
                        files.remove(&key);
                        files.insert("saves/../../evil".into(), sum);
                    });
                    (name.to_owned(), bytes)
                } else {
                    (name.to_owned(), bytes)
                })
            }),
            Some(Refused::Damaged)
        );
        assert_eq!(
            refused("newer.dvrstory", &|name, bytes| {
                Some(if name == INFO {
                    (
                        name.to_owned(),
                        edit_info(bytes, |v| v["format"] = 99.into()),
                    )
                } else {
                    (name.to_owned(), bytes)
                })
            }),
            Some(Refused::Newer)
        );
        assert_eq!(
            refused("other.dvrstory", &|name, bytes| {
                Some(if name == INFO {
                    (
                        name.to_owned(),
                        edit_info(bytes, |v| v["kind"] = "zip".into()),
                    )
                } else {
                    (name.to_owned(), bytes)
                })
            }),
            Some(Refused::NotStory)
        );
        fs::write(t.0.join("plain.dvrstory"), b"not a zip").unwrap();
        assert_eq!(
            preview(&t.0.join("plain.dvrstory"), &here("aa11")).refused,
            Some(Refused::NotStory)
        );
        let empty = create(&p.root, "Empty", Start::Fresh, &here("aa11")).unwrap();
        assert!(export(
            &p.root,
            Pick::Story(&empty.id),
            "",
            &here("aa11"),
            &t.0.join("e.dvrstory")
        )
        .is_err());
        assert_eq!(list(&other.root).len(), 2);
        assert!(
            leftovers(&other.root).is_empty(),
            "{:?}",
            leftovers(&other.root)
        );
    }

    fn story_with(p: &Place, t: &Path, name: &str, slot: &str, blob: &[u8]) -> Info {
        let from = t.join(format!("from-{slot}"));
        put_story(&from, slot, "Chapter 1", blob);
        create(&p.root, name, Start::Mine(&from), &here("aa")).unwrap()
    }

    #[test]
    fn a_session_plays_the_story_and_puts_my_story_back_exactly() {
        let t = Temp::new("story-session");
        let p = place(&t.0);
        put_story(&p.data, "Slot01", "Chapter 3", b"my own story");
        game_options(&p.data, "ultra");
        let mine = live(&p.data);
        let story = story_with(&p, &t.0, "Co-op", "Slot09", b"co-op start");
        let before = kept_sums(&p.root, &story.id);

        begin(&p.root, &p.workspace, &p.store, &p.data, &story.id, &meta()).unwrap();
        assert_eq!(open_story(&p.root).as_deref(), Some(story.id.as_str()));
        assert_eq!(live(&p.data), before);
        assert_eq!(options_of(&p.data), "ultra");
        assert!(remove(&p.root, &story.id, &p.workspace.join("deleted-saves")).is_err());
        assert_eq!(
            settle(&p.root, &p.workspace).unwrap(),
            Settled::Finished,
            "a session this DVR left open with no game running is finished"
        );
        assert_eq!(live(&p.data), mine);

        begin(&p.root, &p.workspace, &p.store, &p.data, &story.id, &meta()).unwrap();
        put_story(&p.data, "Slot10", "Chapter 2", b"co-op progress");
        game_options(&p.data, "medium");
        let played = live(&p.data);
        let source = Source {
            story: story_key(&story.id),
            ..Source::of(&p.data)
        };
        p.store.take(&source, &meta()).unwrap();
        finish(&p.root, &p.workspace).unwrap();

        assert_eq!(live(&p.data), mine);
        assert_eq!(
            options_of(&p.data),
            "medium",
            "game options stay with the player"
        );
        assert_eq!(kept_sums(&p.root, &story.id), played);
        let info = &list(&p.root)[0];
        assert!(info.played.is_some());
        assert_eq!(info.slots.len(), 2);
        assert_eq!(open_story(&p.root), None);
        assert!(leftovers(&p.root).is_empty(), "{:?}", leftovers(&p.root));
        let copies = p.store.list();
        assert!(copies.iter().any(|copy| copy.story == story_key(&story.id)));
        assert!(copies
            .iter()
            .filter(|copy| copy.story == "root")
            .all(|copy| copy.snapshot.as_ref().is_some_and(|s| s.slots.len() == 1)));
        assert!(copies.iter().any(|copy| copy.story == "root"));
    }

    #[test]
    fn a_shared_story_whose_sizes_wrap_around_is_damaged() {
        let t = Temp::new("story-wrap");
        let path = t.0.join("wrap.story");
        let sum = |bytes: u64| FileSum {
            bytes,
            sha256: sha_hex(b""),
        };
        let mut shared = Shared {
            kind: KIND.to_owned(),
            format: FORMAT,
            ..Shared::default()
        };
        shared.files.insert("saves/a".into(), sum(1 << 40));
        shared
            .files
            .insert("saves/b".into(), sum(u64::MAX - (1 << 40) + 9));
        shared.sum = whole(&shared.files);
        let mut writer = ZipWriter::new(File::create(&path).unwrap());
        writer
            .start_file(INFO, SimpleFileOptions::default())
            .unwrap();
        writer
            .write_all(&serde_json::to_vec(&shared).unwrap())
            .unwrap();
        writer.finish().unwrap();
        assert!(matches!(open_package(&path), Err(Refused::Damaged)));
    }

    #[test]
    fn a_session_waits_while_the_game_still_runs() {
        let t = Temp::new("story-wait");
        let p = place(&t.0);
        let (mine, story) = mine_and_story(&p);
        begin(&p.root, &p.workspace, &p.store, &p.data, &story.id, &meta()).unwrap();
        put_story(&p.data, "Slot02", "Chapter 1", b"played");
        let played = live(&p.data);
        note_game(&p.root, std::process::id());
        assert_eq!(settle(&p.root, &p.workspace).unwrap(), Settled::Waiting);
        assert!(begin(&p.root, &p.workspace, &p.store, &p.data, &story.id, &meta()).is_err());
        assert_ne!(live(&p.data), mine);
        note_game(&p.root, DEAD);
        assert_eq!(settle(&p.root, &p.workspace).unwrap(), Settled::Finished);
        assert_eq!(live(&p.data), mine);
        assert_eq!(settle(&p.root, &p.workspace).unwrap(), Settled::Clear);
        assert_eq!(kept_sums(&p.root, &story.id), played);
    }

    #[test]
    fn session_child() {
        let Some(dir) = child_dir() else {
            return;
        };
        let p = place(&dir);
        let id = fs::read_to_string(dir.join("id")).unwrap();
        if dir.join("finish").exists() {
            let _ = finish(&p.root, &p.workspace);
        } else {
            let _ = begin(&p.root, &p.workspace, &p.store, &p.data, &id, &meta());
        }
    }

    #[test]
    fn a_crash_at_any_step_puts_my_story_back_at_the_next_start_and_keeps_the_progress() {
        let begin_steps = [
            "story-parked",
            "intent-written",
            "saves-aside",
            "storage-placed",
            "swapped",
            "story-in",
        ];
        let finish_steps = [
            "story-aside",
            "story-kept",
            "intent-written",
            "saves-aside",
            "storage-placed",
            "swapped",
            "story-out",
            "story-closing",
        ];
        for (step, finishing) in begin_steps
            .iter()
            .map(|s| (*s, false))
            .chain(finish_steps.iter().map(|s| (*s, true)))
        {
            let t = Temp::new("story-crash");
            let p = place(&t.0);
            let (mine, story) = mine_and_story(&p);
            fs::write(t.0.join("id"), &story.id).unwrap();
            if finishing {
                begin(&p.root, &p.workspace, &p.store, &p.data, &story.id, &meta()).unwrap();
                put_story(&p.data, "Slot07", "Chapter 5", b"co-op progress");
                fs::write(t.0.join("finish"), b"").unwrap();
            }
            let played = live(&p.data);
            let story_before = kept_sums(&p.root, &story.id);
            assert_eq!(
                child("stories::tests::session_child", step, &t.0),
                Some(CRASHED),
                "{step}"
            );
            let progressed = step == "story-in";
            if progressed {
                put_story(&p.data, "Slot08", "Chapter 6", b"played after the crash");
            }
            let expected_story = if finishing {
                played
            } else if progressed {
                live(&p.data)
            } else {
                story_before
            };
            save_ops::recover(&save_ops::Places {
                workspace: p.workspace.clone(),
                homes: vec![p.data.clone()],
            });
            if let Some(mut open) = read_open(&p.root) {
                open.dvr = DEAD;
                let text = serde_json::to_vec(&open).unwrap();
                fs::write(p.root.join(OPEN).join(OPEN_FILE), text).unwrap();
            }
            let settled = settle(&p.root, &p.workspace).unwrap();
            assert_ne!(settled, Settled::Waiting, "{step}");
            assert_eq!(live(&p.data), mine, "{step}: my story is back");
            assert_eq!(
                kept_sums(&p.root, &story.id),
                expected_story,
                "{step}: progress kept"
            );
            assert_eq!(open_story(&p.root), None, "{step}");
            assert!(
                leftovers(&p.root).is_empty(),
                "{step}: {:?}",
                leftovers(&p.root)
            );
            assert_eq!(list(&p.root).len(), 1, "{step}");
            let title = p.data.join(TITLE);
            let dotted: Vec<String> = fs::read_dir(&title)
                .unwrap()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.starts_with('.'))
                .collect();
            assert!(dotted.is_empty(), "{step}: {dotted:?}");
        }
    }

    #[test]
    fn game_builds_are_read_once_and_the_translated_game_counts_as_retail() {
        let t = Temp::new("story-build");
        assert_eq!(game_build(&t.0), "");
        fs::write(t.0.join(crate::launcher::EXE_NAME), b"MZ game").unwrap();
        let build = game_build(&t.0);
        assert_eq!(build.len(), 16);
        assert_eq!(game_build(&t.0), build);
        fs::create_dir_all(t.0.join(crate::arabic::BACKUP)).unwrap();
        fs::write(t.0.join(crate::arabic::BACKUP).join("state.json"), b"{}").unwrap();
        assert_eq!(game_build(&t.0), crate::arabic::RETAIL[..16]);
    }

    #[test]
    fn package_names_stay_inside_the_story() {
        assert!(safe_name(
            "saves/0009000000000001/config/Slot01~0000000000000001/v1/0"
        ));
        assert!(safe_name("storage/profile/stats.dat"));
        for bad in [
            "saves",
            "other/x",
            "saves/../x",
            "saves/.hidden",
            "saves/CON",
            "saves/com1.txt",
            "saves/a\\b",
            "saves/a:b",
            "saves//x",
            "storage/x.",
        ] {
            assert!(!safe_name(bad), "{bad}");
        }
    }
}
