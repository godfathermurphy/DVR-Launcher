use crate::save_fs::{self, Fingerprint, Trouble};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

pub(crate) const TITLE: &str = "7952987A";
pub(crate) const SNAPSHOT: &str = "snapshot.json";
const STATUS: &str = "status.json";
const DAMAGED: &str = "damaged.json";
const TURNING: &str = "turning.json";
const FORMAT: u32 = 1;
pub(crate) const BUDGET: u64 = 1 << 30;
const SPARE: u64 = 500 << 20;
const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;
const WEEK: u64 = 7 * DAY;
pub(crate) const TURNING_PIN: &str = "turning";
pub(crate) const DURING: &str = "during";
const LEGACY: &str = "";
const LEGACY_STORAGE: &str = "storage";
const ATTEMPTS: usize = 4;

pub(crate) const REASONS: &[&str] = &[
    "play",
    "update",
    "rollback",
    "uninstall",
    "move",
    "shared",
    "switch",
    "import",
    "bring",
    "xbox",
    "restore",
    "rename",
    "deleted",
    "modded",
    "caught",
    "first",
    "kept",
    "recovered",
    "manual",
];

pub(crate) fn parse_id(id: &str) -> Option<(u64, &str, u32)> {
    let (at, rest) = id.split_once('-')?;
    if at.is_empty() || !at.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (reason, n) = match rest.split_once('-') {
        Some((reason, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
            (reason, n.parse().ok()?)
        }
        Some(_) => return None,
        None => (rest, 1),
    };
    if REASONS.contains(&reason) || reason == LEGACY_STORAGE {
        Some((at.parse().ok()?, reason, n))
    } else {
        None
    }
}

pub(crate) fn backup_time(at: Option<u64>, now: u64) -> u64 {
    at.filter(|at| at.abs_diff(now) < DAY).unwrap_or(now)
}

fn name_of(relative: &Path) -> String {
    relative
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn first_of(relative: &Path) -> String {
    relative
        .components()
        .next()
        .map(|part| part.as_os_str().to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

pub(crate) fn keep_storage(relative: &Path) -> bool {
    let name = name_of(relative);
    name != "temp" && name != "settings.ini" && !name.ends_with(".dmp")
}

pub(crate) fn game_options(relative: &Path) -> bool {
    first_of(relative) == "settings"
}

pub(crate) fn kept_live(relative: &Path) -> bool {
    let first = first_of(relative);
    first == "settings" || !keep_storage(Path::new(&first))
}

fn outside_markers(relative: &Path) -> bool {
    relative.components().nth(1).is_some() || {
        let name = name_of(relative);
        name != DAMAGED && name != TURNING
    }
}

pub(crate) fn profile_of(data: &Path) -> String {
    let in_profiles = data
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|name| name == "profiles");
    match data.file_name().and_then(|name| name.to_str()) {
        Some(id) if in_profiles && !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) => {
            id.to_owned()
        }
        _ => "root".to_owned(),
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Source {
    pub(crate) data: PathBuf,
    pub(crate) saves: PathBuf,
    pub(crate) storage: PathBuf,
    pub(crate) story: String,
}

impl Source {
    pub(crate) fn of(data: &Path) -> Source {
        let title = data.join(TITLE);
        Source {
            data: data.to_path_buf(),
            saves: title.join("saves"),
            storage: title.join("storage"),
            story: profile_of(data),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Meta {
    pub(crate) reason: &'static str,
    pub(crate) pin: bool,
    pub(crate) moment: Option<&'static str>,
    pub(crate) outcome: Option<&'static str>,
    pub(crate) repo: Option<String>,
    pub(crate) port: Option<String>,
    pub(crate) build: Option<String>,
    pub(crate) at: Option<u64>,
}

impl Meta {
    #[cfg(test)]
    pub(crate) fn named(reason: &'static str) -> Meta {
        Meta {
            reason,
            ..Meta::default()
        }
    }

    pub(crate) fn pinned(reason: &'static str) -> Meta {
        Meta {
            reason,
            pin: true,
            ..Meta::default()
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Taken {
    pub(crate) id: Option<String>,
    pub(crate) at: Option<u64>,
    pub(crate) made: bool,
    pub(crate) live: Fingerprint,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct SlotInfo {
    pub(crate) name: String,
    pub(crate) display: String,
    pub(crate) modified: Option<u64>,
    pub(crate) bytes: u64,
    pub(crate) healthy: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct Signature {
    pub(crate) files: u64,
    pub(crate) bytes: u64,
    pub(crate) newest: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct FileSum {
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct Snapshot {
    pub(crate) format: u32,
    pub(crate) seq: u64,
    pub(crate) at: u64,
    pub(crate) reason: String,
    pub(crate) moment: Option<String>,
    pub(crate) outcome: Option<String>,
    pub(crate) repo: Option<String>,
    pub(crate) port: Option<String>,
    pub(crate) build: Option<String>,
    pub(crate) data: String,
    pub(crate) profile: String,
    pub(crate) story: String,
    pub(crate) slots: Vec<SlotInfo>,
    pub(crate) newest: Option<u64>,
    pub(crate) bytes: u64,
    pub(crate) signature: Signature,
    pub(crate) pinned: Option<String>,
    pub(crate) files: BTreeMap<String, FileSum>,
}

#[derive(Clone, Debug)]
pub(crate) struct Copy {
    pub(crate) id: String,
    pub(crate) at: u64,
    pub(crate) reason: String,
    pub(crate) seq: u64,
    pub(crate) story: String,
    pub(crate) pins: Vec<String>,
    pub(crate) damaged: bool,
    pub(crate) legacy: bool,
    pub(crate) bytes: u64,
    pub(crate) storage: Option<PathBuf>,
    pub(crate) snapshot: Option<Snapshot>,
    pub(crate) clock: bool,
}

impl Copy {
    pub(crate) fn healthy(&self) -> bool {
        !self.damaged
            && self.snapshot.as_ref().is_none_or(|snapshot| {
                !snapshot.slots.is_empty() && snapshot.slots.iter().all(|slot| slot.healthy)
            })
    }

    pub(crate) fn has_storage(&self) -> bool {
        !self.legacy || self.storage.is_some()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub(crate) struct Status {
    pub(crate) at: Option<u64>,
    pub(crate) reason: Option<String>,
    pub(crate) ok: bool,
    pub(crate) code: Option<String>,
    pub(crate) problem: Option<String>,
    pub(crate) last_copy: Option<u64>,
    pub(crate) over_budget: Option<u64>,
}

static BUSY: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
static FREED: Condvar = Condvar::new();
static STATUSES: Mutex<BTreeMap<PathBuf, Status>> = Mutex::new(BTreeMap::new());

struct Held(PathBuf);

impl Drop for Held {
    fn drop(&mut self) {
        BUSY.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.0);
        FREED.notify_all();
    }
}

pub(crate) fn copying(root: &Path) -> bool {
    BUSY.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .contains(root)
}

pub(crate) fn damaged_error() -> io::Error {
    io::Error::new(
        ErrorKind::InvalidData,
        msg_str!("This safe copy is damaged, so it was not used."),
    )
}

fn missing_error() -> io::Error {
    io::Error::new(ErrorKind::NotFound, msg_str!("This safe copy is missing."))
}

fn slash(path: &Path) -> String {
    path.components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

pub(crate) fn keyed(sums: &Fingerprint) -> BTreeMap<String, FileSum> {
    sums.iter()
        .map(|(path, (bytes, sha))| {
            (
                slash(path),
                FileSum {
                    bytes: *bytes,
                    sha256: save_fs::hex(sha),
                },
            )
        })
        .collect()
}

fn prefixed(part: &str, sums: &Fingerprint) -> Fingerprint {
    sums.iter()
        .map(|(relative, sum)| (Path::new(part).join(relative), *sum))
        .collect()
}

fn joined(saves: &Fingerprint, storage: &Fingerprint) -> Fingerprint {
    let mut all = prefixed("saves", saves);
    all.extend(prefixed("storage", storage));
    all
}

pub(crate) fn story_fingerprint(source: &Source) -> io::Result<Fingerprint> {
    Ok(joined(
        &save_fs::fingerprint(&source.saves, &save_fs::every)?,
        &save_fs::fingerprint(&source.storage, &keep_storage)?,
    ))
}

fn copy_fingerprint(dir: &Path) -> io::Result<Fingerprint> {
    Ok(joined(
        &save_fs::fingerprint(&dir.join("saves"), &save_fs::every)?,
        &save_fs::fingerprint(&dir.join("storage"), &save_fs::every)?,
    ))
}

fn tree_bytes(path: &Path, keep: &dyn Fn(&Path) -> bool) -> u64 {
    save_fs::walk(path, keep)
        .ok()
        .flatten()
        .map_or(0, |listing| {
            listing.files.iter().map(|(_, bytes)| bytes).sum()
        })
}

pub(crate) fn slot_infos(saves: &Path) -> Vec<SlotInfo> {
    crate::save_transfer::health(saves)
        .into_iter()
        .map(|slot| SlotInfo {
            name: slot.name,
            display: slot.display,
            modified: slot.modified,
            bytes: slot.bytes,
            healthy: slot.healthy,
        })
        .collect()
}

fn signature(saves: &Path, copied: &Fingerprint) -> Signature {
    let mut signature = Signature::default();
    for (path, (bytes, _)) in copied {
        let Ok(relative) = path.strip_prefix("saves") else {
            continue;
        };
        signature.files += 1;
        signature.bytes += bytes;
        let modified = fs::metadata(saves.join(relative))
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|time| time.as_secs());
        signature.newest = signature.newest.max(modified);
    }
    signature
}

struct Facts {
    slots: Vec<SlotInfo>,
    newest: Option<u64>,
    bytes: u64,
}

impl Facts {
    fn of(snapshot: &Snapshot) -> Facts {
        Facts {
            slots: snapshot.slots.clone(),
            newest: snapshot.newest,
            bytes: snapshot.signature.bytes,
        }
    }
}

fn worse(before: &Facts, after: &Facts) -> bool {
    after.slots.len() < before.slots.len()
        || before.slots.iter().filter(|slot| slot.healthy).any(|slot| {
            !after
                .slots
                .iter()
                .any(|now| now.name == slot.name && now.healthy)
        })
        || match (before.newest, after.newest) {
            (Some(was), Some(now)) => now < was,
            (Some(_), None) => true,
            _ => false,
        }
        || after.bytes.saturating_mul(2) < before.bytes
}

pub(crate) struct Store {
    pub(crate) root: PathBuf,
    pub(crate) free: fn(&Path) -> Option<u64>,
    pub(crate) settle: Duration,
    pub(crate) budget: u64,
    pub(crate) remove: fn(&Path) -> io::Result<()>,
    pub(crate) between: Option<Box<dyn Fn() + Send + Sync>>,
}

impl Store {
    pub(crate) fn at(root: PathBuf) -> Store {
        Store {
            root,
            free: save_fs::free_bytes,
            settle: Duration::from_secs(2),
            budget: BUDGET,
            remove: save_fs::remove_retry,
            between: None,
        }
    }

    fn hold(&self) -> Held {
        let mut busy = BUSY.lock().unwrap_or_else(PoisonError::into_inner);
        while busy.contains(&self.root) {
            busy = FREED.wait(busy).unwrap_or_else(PoisonError::into_inner);
        }
        busy.insert(self.root.clone());
        Held(self.root.clone())
    }

    pub(crate) fn list(&self) -> Vec<Copy> {
        let mut found = Vec::new();
        let mut storages: BTreeMap<(u64, u32), PathBuf> = BTreeMap::new();
        for entry in fs::read_dir(&self.root).into_iter().flatten().flatten() {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if name.starts_with('.') || !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            match parse_id(&name) {
                Some((at, LEGACY_STORAGE, n)) => {
                    storages.insert((at, n), entry.path());
                }
                Some((at, reason, n)) => found.push((name.clone(), at, reason.to_owned(), n)),
                None => {}
            }
        }
        let mut copies: Vec<Copy> = found
            .into_iter()
            .map(|(id, at, reason, n)| self.read_copy(id, at, reason, n, &mut storages))
            .collect();
        copies.sort_by(|a, b| (b.seq, b.at, &b.id).cmp(&(a.seq, a.at, &a.id)));
        let now = save_fs::now_secs();
        let mut previous: Option<u64> = None;
        for copy in copies.iter_mut().rev().filter(|copy| copy.seq > 0) {
            copy.clock = copy.at > now + 300 || previous.is_some_and(|before| copy.at < before);
            previous = Some(copy.at);
        }
        copies
    }

    fn read_copy(
        &self,
        id: String,
        at: u64,
        reason: String,
        n: u32,
        storages: &mut BTreeMap<(u64, u32), PathBuf>,
    ) -> Copy {
        let dir = self.root.join(&id);
        let described = save_fs::exists(&dir.join(SNAPSHOT));
        let snapshot: Option<Snapshot> = fs::read(dir.join(SNAPSHOT))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok());
        let legacy = !described && !dir.join("saves").is_dir();
        let damaged = save_fs::exists(&dir.join(DAMAGED))
            || (described && snapshot.is_none())
            || (!described && !legacy);
        let mut pins = Vec::new();
        if let Some(pin) = snapshot.as_ref().and_then(|s| s.pinned.clone()) {
            pins.push(pin);
        }
        if legacy && reason != "play" {
            pins.push(reason.clone());
        }
        if save_fs::exists(&dir.join(TURNING)) {
            pins.push(TURNING_PIN.to_owned());
        }
        let storage = if legacy && reason == "import" {
            storages.remove(&(at, n))
        } else {
            None
        };
        let bytes = match &snapshot {
            Some(snapshot) => snapshot.bytes,
            None => {
                tree_bytes(&dir, &outside_markers)
                    + storage
                        .as_deref()
                        .map_or(0, |storage| tree_bytes(storage, &save_fs::every))
            }
        };
        Copy {
            seq: snapshot.as_ref().map_or(0, |s| s.seq),
            story: snapshot
                .as_ref()
                .map_or_else(|| LEGACY.to_owned(), |s| s.story.clone()),
            id,
            at,
            reason,
            pins,
            damaged,
            legacy,
            bytes,
            storage,
            snapshot,
            clock: false,
        }
    }

    pub(crate) fn find(&self, id: &str) -> io::Result<Copy> {
        if parse_id(id).is_none_or(|(_, reason, _)| reason == LEGACY_STORAGE) {
            return Err(missing_error());
        }
        self.list()
            .into_iter()
            .find(|copy| copy.id == id)
            .ok_or_else(missing_error)
    }

    fn same_saves(&self, copy: &Copy, saves: &Fingerprint) -> bool {
        match &copy.snapshot {
            Some(snapshot) => {
                let recorded: BTreeMap<&str, &FileSum> = snapshot
                    .files
                    .iter()
                    .filter_map(|(name, sum)| Some((name.strip_prefix("saves/")?, sum)))
                    .collect();
                let live = keyed(saves);
                recorded.len() == live.len()
                    && live
                        .iter()
                        .all(|(name, sum)| recorded.get(name.as_str()) == Some(&sum))
                    && self.still_there(copy, &recorded)
            }
            None => save_fs::fingerprint(&self.root.join(&copy.id), &outside_markers)
                .is_ok_and(|copied| copied == *saves),
        }
    }

    fn still_there(&self, copy: &Copy, recorded: &BTreeMap<&str, &FileSum>) -> bool {
        let Ok(Some(listing)) =
            save_fs::walk(&self.root.join(&copy.id).join("saves"), &save_fs::every)
        else {
            return false;
        };
        listing.files.len() == recorded.len()
            && listing.files.iter().all(|(path, bytes)| {
                recorded
                    .get(slash(path).as_str())
                    .is_some_and(|sum| sum.bytes == *bytes)
            })
    }

    pub(crate) fn take(&self, source: &Source, meta: &Meta) -> io::Result<Taken> {
        let _held = self.hold();
        let result = self.take_held(source, meta);
        self.record(meta.reason, &result);
        result
    }

    fn take_held(&self, source: &Source, meta: &Meta) -> io::Result<Taken> {
        let saves = save_fs::fingerprint(&source.saves, &save_fs::every)?;
        let storage = save_fs::fingerprint(&source.storage, &keep_storage)?;
        let live = joined(&saves, &storage);
        if saves.is_empty() {
            return Ok(Taken {
                live,
                ..Taken::default()
            });
        }
        let copies = self.list();
        if let Some(newest) = copies
            .iter()
            .find(|copy| copy.story == source.story && !copy.damaged)
        {
            let pinned_alike = !meta.pin || newest.pins.iter().any(|pin| pin == meta.reason);
            if pinned_alike && self.same_saves(newest, &saves) {
                return Ok(Taken {
                    id: Some(newest.id.clone()),
                    at: Some(newest.at),
                    made: false,
                    live,
                });
            }
        }
        if save_fs::exists(&self.root) && save_fs::is_link(&self.root) {
            return Err(save_fs::trouble(Trouble::Redirected));
        }
        let total: u64 = live.values().map(|(bytes, _)| bytes).sum();
        let needed = total.saturating_mul(2).saturating_add(SPARE);
        if (self.free)(&self.root).is_some_and(|free| free < needed) {
            return Err(save_fs::trouble(Trouble::NoSpace {
                drive: crate::launcher::drive_label(&self.root),
                needed,
            }));
        }
        fs::create_dir_all(&self.root)?;
        let real = |path: &Path| fs::canonicalize(path).ok();
        if let (Some(root), Some(from)) = (real(&self.root), real(&source.data)) {
            if root.starts_with(&from) {
                return Err(save_fs::trouble(Trouble::Redirected));
            }
        }
        let mut attempt = 0;
        let (pending, copied) = loop {
            let pending = self.root.join(format!(
                ".pending-{}-{}",
                std::process::id(),
                save_fs::nanos()
            ));
            fs::create_dir(&pending)?;
            match self.fill(&pending, source) {
                Ok(copied) => break (pending, copied),
                Err(error) => {
                    let _ = save_fs::remove_retry(&pending);
                    let changed = matches!(save_fs::trouble_of(&error), Some(Trouble::Changed));
                    attempt += 1;
                    if changed && attempt < ATTEMPTS {
                        std::thread::sleep(self.settle);
                        continue;
                    }
                    return Err(error);
                }
            }
        };
        save_fs::crash_point("copy-filled");
        let published = self.publish_new(&pending, source, meta, &copies, &copied);
        if published.is_err() && !save_fs::exists(&pending.join(SNAPSHOT)) {
            let _ = save_fs::remove_retry(&pending);
        }
        let (id, at) = published?;
        self.prune(save_fs::now_secs());
        Ok(Taken {
            id: Some(id),
            at: Some(at),
            made: true,
            live: copied,
        })
    }

    fn fill(&self, pending: &Path, source: &Source) -> io::Result<Fingerprint> {
        let mut between = || {
            if let Some(hook) = &self.between {
                hook();
            }
        };
        let saves = save_fs::copy_checked(
            &source.saves,
            &pending.join("saves"),
            &save_fs::every,
            &mut between,
        )?;
        if saves.is_empty() {
            return Err(save_fs::trouble(Trouble::Changed));
        }
        let storage =
            save_fs::copy_verified(&source.storage, &pending.join("storage"), &keep_storage)?;
        fs::create_dir_all(pending.join("storage"))?;
        Ok(joined(&saves, &storage))
    }

    fn publish_new(
        &self,
        pending: &Path,
        source: &Source,
        meta: &Meta,
        copies: &[Copy],
        copied: &Fingerprint,
    ) -> io::Result<(String, u64)> {
        let slots = slot_infos(&pending.join("saves"));
        let at = backup_time(meta.at, save_fs::now_secs());
        let snapshot = Snapshot {
            format: FORMAT,
            seq: copies.iter().map(|copy| copy.seq).max().unwrap_or(0) + 1,
            at,
            reason: meta.reason.to_owned(),
            moment: meta.moment.map(str::to_owned),
            outcome: meta.outcome.map(str::to_owned),
            repo: meta.repo.clone(),
            port: meta.port.clone(),
            build: meta.build.clone(),
            data: source.data.display().to_string(),
            profile: profile_of(&source.data),
            story: source.story.clone(),
            newest: slots.iter().filter_map(|slot| slot.modified).max(),
            bytes: copied.values().map(|(bytes, _)| bytes).sum(),
            signature: signature(&pending.join("saves"), copied),
            pinned: meta.pin.then(|| meta.reason.to_owned()),
            files: keyed(copied),
            slots,
        };
        let text = serde_json::to_vec_pretty(&snapshot).map_err(io::Error::other)?;
        save_fs::write_new(&pending.join(SNAPSHOT), &text)?;
        save_fs::sync_dir(pending);
        save_fs::crash_point("copy-described");
        if let Some(before) = copies
            .iter()
            .find(|copy| copy.story == source.story && !copy.damaged)
        {
            if let Some(was) = before.snapshot.as_ref() {
                if worse(&Facts::of(was), &Facts::of(&snapshot)) {
                    self.pin_turning(before, copies);
                }
            }
        }
        let id = self.publish(pending, at, meta.reason)?;
        save_fs::crash_point("copy-published");
        Ok((id, at))
    }

    fn publish(&self, pending: &Path, at: u64, reason: &str) -> io::Result<String> {
        let mut tries = 0;
        loop {
            let id = self.free_id(at, reason);
            match save_fs::rename_durable(pending, &self.root.join(&id)) {
                Ok(()) => return Ok(id),
                Err(_) if tries < 3 && save_fs::exists(&self.root.join(&id)) => tries += 1,
                Err(error) => return Err(error),
            }
        }
    }

    fn free_id(&self, at: u64, reason: &str) -> String {
        let taken = |id: &str| {
            save_fs::exists(&self.root.join(id))
                || save_fs::exists(&self.root.join(format!("{}{id}", save_fs::TRASH)))
        };
        let mut id = format!("{at}-{reason}");
        let mut n = 1;
        while taken(&id) {
            n += 1;
            id = format!("{at}-{reason}-{n}");
        }
        id
    }

    fn pin_turning(&self, copy: &Copy, copies: &[Copy]) {
        if copy.pins.iter().any(|pin| pin == TURNING_PIN) {
            return;
        }
        let mut turning: Vec<&Copy> = copies
            .iter()
            .filter(|other| {
                other.story == copy.story && other.pins.iter().any(|pin| pin == TURNING_PIN)
            })
            .collect();
        turning.sort_by_key(|other| (other.seq, other.at));
        while turning.len() >= 10 {
            let oldest = turning.remove(0);
            let _ = save_fs::remove_retry(&self.root.join(&oldest.id).join(TURNING));
        }
        let note = serde_json::json!({ "at": save_fs::now_secs() }).to_string();
        let _ = save_fs::write_small(&self.root.join(&copy.id).join(TURNING), note.as_bytes());
    }

    pub(crate) fn mark_damaged(&self, id: &str) {
        let note = serde_json::json!({ "at": save_fs::now_secs() }).to_string();
        let _ = save_fs::write_small(&self.root.join(id).join(DAMAGED), note.as_bytes());
    }

    pub(crate) fn verify(&self, copy: &Copy) -> io::Result<()> {
        if copy.damaged {
            return Err(damaged_error());
        }
        let dir = self.root.join(&copy.id);
        let whole = match &copy.snapshot {
            Some(snapshot) => keyed(&copy_fingerprint(&dir)?) == snapshot.files,
            None => {
                save_fs::walk(&dir, &outside_markers)?.is_some_and(|l| !l.files.is_empty())
                    && copy.storage.as_deref().is_none_or(save_fs::has_files)
            }
        };
        if whole {
            return Ok(());
        }
        self.mark_damaged(&copy.id);
        Err(damaged_error())
    }

    pub(crate) fn prune(&self, now: u64) {
        let copies = self.list();
        let stories: BTreeSet<&str> = copies.iter().map(|copy| copy.story.as_str()).collect();
        let frozen: BTreeSet<&str> = stories
            .into_iter()
            .filter(|story| {
                copies
                    .iter()
                    .find(|copy| copy.story == *story && copy.healthy())
                    .is_none_or(|newest| self.verify(newest).is_err())
            })
            .collect();
        let items: Vec<Item> = copies.iter().map(Item::of).collect();
        let (keep, over) = plan(&items, now, self.budget);
        let mut status = self.status();
        if status.over_budget != over {
            status.over_budget = over;
            self.save_status(status);
        }
        for copy in copies
            .iter()
            .filter(|copy| !keep.contains(&copy.id) && !frozen.contains(copy.story.as_str()))
        {
            self.discard(&self.root.join(&copy.id));
            if let Some(storage) = &copy.storage {
                self.discard(storage);
            }
        }
    }

    fn discard(&self, dir: &Path) {
        let Some(name) = dir.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            return;
        };
        let trash = dir.with_file_name(format!("{}{name}", save_fs::TRASH));
        if save_fs::exists(&trash) {
            let _ = (self.remove)(&trash);
        }
        if save_fs::rename_durable(dir, &trash).is_ok() {
            let _ = (self.remove)(&trash);
        }
    }

    pub(crate) fn stage_copy(
        &self,
        copy: &Copy,
        stage: &Path,
        live_storage: &Path,
    ) -> io::Result<Vec<String>> {
        let dir = self.root.join(&copy.id);
        let (saves, storage) = if copy.legacy {
            (dir.clone(), copy.storage.clone())
        } else {
            (dir.join("saves"), Some(dir.join("storage")))
        };
        let filter: &dyn Fn(&Path) -> bool = if copy.legacy {
            &outside_markers
        } else {
            &save_fs::every
        };
        let staged = save_fs::copy_verified(&saves, &stage.join("saves"), filter)?;
        fs::create_dir_all(stage.join("saves"))?;
        if let Some(snapshot) = &copy.snapshot {
            let recorded: BTreeMap<String, FileSum> = snapshot
                .files
                .iter()
                .filter(|(name, _)| name.starts_with("saves/"))
                .map(|(name, sum)| (name.clone(), sum.clone()))
                .collect();
            if keyed(&prefixed("saves", &staged)) != recorded {
                self.mark_damaged(&copy.id);
                return Err(damaged_error());
            }
        }
        if let Some(storage) = storage {
            let target = stage.join("storage");
            save_fs::copy_verified(&storage, &target, &|relative| {
                !game_options(relative) && keep_storage(relative)
            })?;
            save_fs::copy_verified(live_storage, &target, &kept_live)?;
            fs::create_dir_all(&target)?;
        }
        Ok(match &copy.snapshot {
            Some(snapshot) => snapshot
                .slots
                .iter()
                .filter(|slot| slot.healthy)
                .map(|slot| slot.name.clone())
                .collect(),
            None => slot_infos(&stage.join("saves"))
                .into_iter()
                .filter(|slot| slot.healthy)
                .map(|slot| slot.name)
                .collect(),
        })
    }

    pub(crate) fn status(&self) -> Status {
        if let Some(known) = STATUSES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&self.root)
        {
            return known.clone();
        }
        let status = fs::read(self.root.join(STATUS))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Status>(&bytes).ok())
            .unwrap_or_else(|| Status {
                ok: true,
                last_copy: self.list().iter().map(|copy| copy.at).max(),
                ..Status::default()
            });
        STATUSES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(self.root.clone(), status.clone());
        status
    }

    fn save_status(&self, status: Status) {
        if let Ok(text) = serde_json::to_vec_pretty(&status) {
            if fs::create_dir_all(&self.root).is_ok() {
                let _ = save_fs::write_small(&self.root.join(STATUS), &text);
            }
        }
        STATUSES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(self.root.clone(), status);
    }

    fn record(&self, reason: &str, result: &io::Result<Taken>) {
        let mut status = self.status();
        status.at = Some(save_fs::now_secs());
        status.reason = Some(reason.to_owned());
        match result {
            Ok(taken) => {
                status.ok = true;
                status.code = None;
                status.problem = None;
                if let Some(at) = taken.at {
                    status.last_copy = Some(status.last_copy.map_or(at, |known| known.max(at)));
                }
            }
            Err(error) => {
                status.ok = false;
                status.code = Some(save_fs::code(error).to_owned());
                status.problem = Some(save_fs::plain(error));
            }
        }
        self.save_status(status);
    }

    pub(crate) fn publish_pending(&self, pending: &Path) -> bool {
        let Some(snapshot) = fs::read(pending.join(SNAPSHOT))
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Snapshot>(&bytes).ok())
        else {
            return false;
        };
        if !REASONS.contains(&snapshot.reason.as_str())
            || copy_fingerprint(pending).map_or(true, |found| keyed(&found) != snapshot.files)
        {
            return false;
        }
        self.publish(pending, snapshot.at, &snapshot.reason).is_ok()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Item {
    pub(crate) id: String,
    pub(crate) seq: u64,
    pub(crate) at: u64,
    pub(crate) story: String,
    pub(crate) pins: Vec<String>,
    pub(crate) healthy: bool,
    pub(crate) bytes: u64,
    pub(crate) during: bool,
}

impl Item {
    fn of(copy: &Copy) -> Item {
        Item {
            id: copy.id.clone(),
            seq: copy.seq,
            at: copy.at,
            story: copy.story.clone(),
            pins: copy.pins.clone(),
            healthy: copy.healthy(),
            bytes: copy.bytes,
            during: copy
                .snapshot
                .as_ref()
                .is_some_and(|snapshot| snapshot.moment.as_deref() == Some(DURING)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Why {
    Weekly,
    Daily,
    Recent,
    Pin,
    Guard,
}

fn mark<'a>(why: &mut BTreeMap<&'a str, Why>, id: &'a str, reason: Why) {
    let known = why.entry(id).or_insert(reason);
    if *known < reason {
        *known = reason;
    }
}

pub(crate) fn plan(items: &[Item], now: u64, budget: u64) -> (BTreeSet<String>, Option<u64>) {
    let mut why: BTreeMap<&str, Why> = BTreeMap::new();
    let age = |item: &Item| now.saturating_sub(item.at);
    let mut stories: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
    for item in items {
        stories.entry(item.story.as_str()).or_default().push(item);
    }
    for list in stories.values_mut() {
        list.sort_by(|a, b| (b.seq, b.at, &b.id).cmp(&(a.seq, a.at, &a.id)));
        for item in list.iter().take(3) {
            mark(&mut why, &item.id, Why::Guard);
        }
        if let Some(item) = list.iter().find(|item| item.healthy) {
            mark(&mut why, &item.id, Why::Guard);
        }
        let mut kinds: BTreeMap<&str, Vec<&Item>> = BTreeMap::new();
        for item in list.iter() {
            for pin in &item.pins {
                kinds.entry(pin.as_str()).or_default().push(item);
            }
        }
        for (kind, pinned) in &kinds {
            for (n, item) in pinned.iter().enumerate() {
                let reason = match *kind {
                    TURNING_PIN => (n < 10).then_some(Why::Guard),
                    "deleted" => (age(item) <= 60 * DAY).then_some(Why::Pin),
                    _ if n < 5 => Some(Why::Guard),
                    _ => (age(item) <= 180 * DAY).then_some(Why::Pin),
                };
                if let Some(reason) = reason {
                    mark(&mut why, &item.id, reason);
                }
            }
        }
        let plain: Vec<&Item> = list
            .iter()
            .copied()
            .filter(|item| item.pins.is_empty())
            .collect();
        let recent: Vec<&Item> = plain
            .iter()
            .copied()
            .filter(|item| age(item) <= 2 * DAY)
            .collect();
        let mut hours = BTreeSet::new();
        let sessions = recent.iter().filter(|item| !item.during).count();
        for item in &recent {
            if (!item.during && sessions <= 30) || hours.insert(item.at / HOUR) {
                mark(&mut why, &item.id, Why::Recent);
            }
        }
        let mut days = BTreeSet::new();
        let mut weeks = BTreeSet::new();
        for item in &plain {
            if age(item) <= 30 * DAY && days.insert(item.at / DAY) {
                mark(&mut why, &item.id, Why::Daily);
            }
            if age(item) <= 183 * DAY && weeks.insert(item.at / WEEK) {
                mark(&mut why, &item.id, Why::Weekly);
            }
        }
    }
    let sizes: BTreeMap<&str, u64> = items
        .iter()
        .map(|item| (item.id.as_str(), item.bytes))
        .collect();
    let mut total: u64 = why
        .keys()
        .map(|id| sizes.get(id).copied().unwrap_or(0))
        .sum();
    for level in [Why::Weekly, Why::Daily] {
        let mut cheap: Vec<&Item> = items
            .iter()
            .filter(|item| why.get(item.id.as_str()) == Some(&level))
            .collect();
        cheap.sort_by(|a, b| (a.seq, a.at, &a.id).cmp(&(b.seq, b.at, &b.id)));
        for item in cheap {
            if total <= budget {
                break;
            }
            why.remove(item.id.as_str());
            total = total.saturating_sub(item.bytes);
        }
    }
    let over = (total > budget).then_some(total);
    (why.into_keys().map(str::to_owned).collect(), over)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::save_fs::tests::{child, child_dir, Temp};
    use crate::save_fs::CRASHED;
    use std::time::SystemTime;

    pub(crate) fn container_of(saves: &Path, name: &str) -> PathBuf {
        saves
            .join("0009000000000001")
            .join("config")
            .join(crate::save_wgs::container_folder(name))
    }

    pub(crate) fn put_slot(
        saves: &Path,
        name: &str,
        display: &str,
        version: u32,
        blobs: &[&[u8]],
    ) -> PathBuf {
        let container = container_of(saves, name);
        let dir = container.join(format!("v{version}"));
        fs::create_dir_all(&dir).unwrap();
        let names: Vec<String> = (0..blobs.len()).map(|i| format!("blob{i}")).collect();
        for (i, bytes) in blobs.iter().enumerate() {
            fs::write(dir.join(i.to_string()), bytes).unwrap();
        }
        let parts = [name, display]
            .into_iter()
            .chain(names.iter().map(String::as_str));
        fs::write(dir.join("manifest"), crate::save_transfer::manifest(parts)).unwrap();
        container
    }

    pub(crate) fn blob_of(saves: &Path, name: &str, version: u32) -> PathBuf {
        container_of(saves, name)
            .join(format!("v{version}"))
            .join("0")
    }

    pub(crate) fn put_story(data: &Path, name: &str, display: &str, blob: &[u8]) {
        let title = data.join(TITLE);
        put_slot(&title.join("saves"), name, display, 1, &[blob]);
        fs::create_dir_all(title.join("storage").join("profile")).unwrap();
        fs::write(
            title.join("storage").join("profile").join("stats"),
            format!("{name}:{}", blob.len()),
        )
        .unwrap();
    }

    fn quiet(root: PathBuf) -> Store {
        let mut store = Store::at(root);
        store.settle = Duration::ZERO;
        store
    }

    fn aged(file: &Path, days: u64) {
        fs::File::options()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(SystemTime::now() - Duration::from_secs(days * DAY))
            .unwrap();
    }

    fn snapshot_of(dir: &Path) -> Snapshot {
        serde_json::from_slice(&fs::read(dir.join(SNAPSHOT)).unwrap()).unwrap()
    }

    #[test]
    fn a_copy_holds_saves_and_storage_but_not_settings_temp_or_dumps() {
        let t = Temp::new("hold");
        let data = t.0.join("data");
        let title = data.join(TITLE);
        put_slot(
            &title.join("saves"),
            "Slot01",
            "Chapter 4",
            1,
            &[b"boat", b"mission"],
        );
        let storage = title.join("storage");
        for dir in ["profile", "temp", "settings"] {
            fs::create_dir_all(storage.join(dir)).unwrap();
        }
        fs::write(storage.join("profile/stats"), b"stats").unwrap();
        fs::write(storage.join("profile/crash.dmp"), b"dump").unwrap();
        fs::write(storage.join("temp/crash"), b"crash").unwrap();
        fs::write(storage.join("settings.ini"), b"graphics").unwrap();
        fs::write(storage.join("settings/options"), b"options").unwrap();
        fs::create_dir_all(title.join("temp")).unwrap();
        fs::write(title.join("temp/crash"), b"crash").unwrap();
        fs::write(title.join("settings.ini"), b"graphics").unwrap();

        let store = quiet(t.0.join("store"));
        let taken = store
            .take(&Source::of(&data), &Meta::named("play"))
            .unwrap();
        assert!(taken.made);
        let dir = store.root.join(taken.id.unwrap());
        assert!(dir.join(SNAPSHOT).is_file());
        assert!(!dir.join("saves").join(SNAPSHOT).exists());
        let blob = container_of(&dir.join("saves"), "Slot01").join("v1/0");
        assert_eq!(fs::read(blob).unwrap(), b"boat");
        assert_eq!(
            fs::read(dir.join("storage/profile/stats")).unwrap(),
            b"stats"
        );
        assert_eq!(
            fs::read(dir.join("storage/settings/options")).unwrap(),
            b"options"
        );
        for gone in [
            "storage/temp",
            "storage/settings.ini",
            "storage/profile/crash.dmp",
            "temp",
            "settings.ini",
        ] {
            assert!(!dir.join(gone).exists(), "{gone}");
        }
        let snapshot = snapshot_of(&dir);
        assert_eq!((snapshot.format, snapshot.seq), (1, 1));
        assert_eq!(snapshot.reason, "play");
        assert_eq!(
            (snapshot.profile.as_str(), snapshot.story.as_str()),
            ("root", "root")
        );
        assert_eq!(snapshot.data, data.display().to_string());
        assert!(snapshot
            .files
            .keys()
            .all(|name| name.starts_with("saves/") || name.starts_with("storage/")));
        assert!(snapshot.files.contains_key("storage/profile/stats"));
        assert!(!snapshot
            .files
            .keys()
            .any(|name| name.contains("temp") || name.contains(".dmp") || name.ends_with(".ini")));
        assert_eq!(snapshot.slots.len(), 1);
        assert!(snapshot.slots[0].healthy && snapshot.slots[0].display == "Chapter 4");
        assert_eq!(snapshot.signature.files, 3);
        assert_eq!(
            snapshot.signature.bytes,
            snapshot.slots[0].bytes + {
                fs::metadata(container_of(&title.join("saves"), "Slot01").join("v1/manifest"))
                    .unwrap()
                    .len()
            }
        );
        let list = store.list();
        assert_eq!(list.len(), 1);
        assert!(list[0].healthy() && !list[0].legacy && list[0].pins.is_empty());
        store.verify(&list[0]).unwrap();
        assert_eq!(store.status().last_copy, Some(list[0].at));
        assert!(store.status().ok);
    }

    #[test]
    fn an_unchanged_story_makes_no_new_copy() {
        let t = Temp::new("unchanged");
        let data = t.0.join("data");
        put_story(&data, "Slot01", "Chapter 4", b"boat mission");
        let store = quiet(t.0.join("store"));
        let source = Source::of(&data);
        let first = store.take(&source, &Meta::named("play")).unwrap();
        assert!(first.made);
        let again = store.take(&source, &Meta::named("play")).unwrap();
        assert!(!again.made);
        assert_eq!(again.id, first.id);
        fs::write(
            data.join(TITLE).join("storage/profile/stats"),
            b"more stats",
        )
        .unwrap();
        let storage_only = store.take(&source, &Meta::named("play")).unwrap();
        assert!(!storage_only.made);
        assert_eq!(storage_only.id, first.id);
        assert_eq!(store.list().len(), 1);
        let pinned = store.take(&source, &Meta::pinned("update")).unwrap();
        assert!(pinned.made);
        let pinned_again = store.take(&source, &Meta::pinned("update")).unwrap();
        assert!(!pinned_again.made);
        assert_eq!(pinned_again.id, pinned.id);
        fs::write(
            blob_of(&data.join(TITLE).join("saves"), "Slot01", 1),
            b"jason's house",
        )
        .unwrap();
        let changed = store.take(&source, &Meta::named("play")).unwrap();
        assert!(changed.made);
        assert_ne!(changed.id, first.id);
        assert_eq!(store.list().len(), 3);
        assert!(store
            .take(&Source::of(&t.0.join("empty")), &Meta::named("play"))
            .unwrap()
            .id
            .is_none());
    }

    #[test]
    fn an_unreadable_newest_copy_counts_as_changed() {
        let t = Temp::new("unreadable");
        let data = t.0.join("data");
        put_story(&data, "Slot01", "Chapter 4", b"boat mission");
        let store = quiet(t.0.join("store"));
        let source = Source::of(&data);
        let first = store
            .take(&source, &Meta::named("play"))
            .unwrap()
            .id
            .unwrap();
        fs::write(store.root.join(&first).join(SNAPSHOT), b"{ not json").unwrap();
        assert!(store.list()[0].damaged);
        let second = store.take(&source, &Meta::named("play")).unwrap();
        assert!(second.made);
        let second = second.id.unwrap();
        let copied = blob_of(&store.root.join(&second).join("saves"), "Slot01", 1);
        fs::remove_file(copied).unwrap();
        let third = store.take(&source, &Meta::named("play")).unwrap();
        assert!(third.made);
        assert_ne!(third.id.as_deref(), Some(second.as_str()));
        assert_eq!(store.list().len(), 3);
    }

    fn item(id: &str, seq: u64, at: u64, story: &str, pins: &[&str], healthy: bool) -> Item {
        Item {
            id: id.to_owned(),
            seq,
            at,
            story: story.to_owned(),
            pins: pins.iter().map(|pin| (*pin).to_owned()).collect(),
            healthy,
            during: false,
            bytes: 10,
        }
    }

    #[test]
    fn copies_made_while_playing_thin_out_to_one_an_hour() {
        let now = 1_800_000_000 / HOUR * HOUR + HOUR - 60;
        let mut items: Vec<Item> = (0..40)
            .map(|n| Item {
                during: true,
                ..item(
                    &format!("d{n:02}"),
                    100 - n,
                    now - n * 180,
                    "root",
                    &[],
                    true,
                )
            })
            .collect();
        items.push(item("after", 200, now, "root", &[], true));
        let (keep, _) = plan(&items, now, BUDGET);
        assert!(["after", "d00", "d01"].iter().all(|id| keep.contains(*id)));
        assert!(keep.len() <= 6, "{keep:?}");
        assert!(keep.contains("d20"), "{keep:?}");
    }

    #[test]
    fn retention_keeps_two_days_then_daily_then_weekly() {
        let now = 1_800_000_000 - 1_800_000_000 % DAY + 13 * HOUR;
        let step = 240 * DAY / 300;
        let items: Vec<Item> = (0..300u64)
            .map(|k| item(&format!("c{k}"), 300 - k, now - k * step, "root", &[], true))
            .collect();
        let (keep, over) = plan(&items, now, BUDGET);
        assert_eq!(over, None);
        let mut expected = BTreeSet::new();
        let (mut days, mut weeks) = (BTreeSet::new(), BTreeSet::new());
        for (k, entry) in items.iter().enumerate() {
            let age = now - entry.at;
            let mut kept = k < 3 || age <= 2 * DAY;
            if age <= 30 * DAY && days.insert(entry.at / DAY) {
                kept = true;
            }
            if age <= 183 * DAY && weeks.insert(entry.at / WEEK) {
                kept = true;
            }
            if kept {
                expected.insert(entry.id.clone());
            }
        }
        assert_eq!(keep, expected);
        assert!(keep.len() > 40 && keep.len() < 80, "{}", keep.len());
        for entry in &items {
            let age = now - entry.at;
            if age > 183 * DAY {
                assert!(
                    !keep.contains(&entry.id),
                    "{} is {} days old",
                    entry.id,
                    age / DAY
                );
            }
            if age <= 2 * DAY {
                assert!(keep.contains(&entry.id));
            }
        }
        for day in 3..30 {
            let kept = items
                .iter()
                .filter(|entry| (now - entry.at) / DAY == day && keep.contains(&entry.id))
                .count();
            let had = items
                .iter()
                .filter(|entry| (now - entry.at) / DAY == day)
                .count();
            assert!(kept <= had.min(2), "day {day}: {kept} of {had}");
        }
        let total = keep.len() as u64 * 10;
        let (trimmed, over) = plan(&items, now, total - 50);
        assert_eq!(over, None);
        assert_eq!(trimmed.len(), keep.len() - 5);
        let mut weekly: Vec<&Item> = items
            .iter()
            .filter(|entry| keep.contains(&entry.id) && now - entry.at > 30 * DAY)
            .collect();
        weekly.sort_by_key(|entry| entry.seq);
        for oldest in weekly.iter().take(5) {
            assert!(!trimmed.contains(&oldest.id));
        }
        let (_, over) = plan(&items, now, 0);
        assert!(over.is_some());
    }

    #[test]
    fn retention_never_drops_pinned_copies_or_the_newest_healthy_one() {
        let now = 1_800_000_000;
        let mut items = Vec::new();
        for (n, seq) in (21..=30u64).rev().enumerate() {
            items.push(item(
                &format!("damaged{seq}"),
                seq,
                now - n as u64 * DAY,
                "root",
                &[],
                false,
            ));
        }
        items.push(item("healthy", 20, now - 300 * DAY, "root", &[], true));
        for seq in 10..20u64 {
            items.push(item(
                &format!("old{seq}"),
                seq,
                now - (320 - seq) * DAY,
                "root",
                &[],
                true,
            ));
        }
        for seq in 1..=7u64 {
            items.push(item(
                &format!("update{seq}"),
                seq,
                now - (410 - seq) * DAY,
                "root",
                &["update"],
                true,
            ));
        }
        items.push(item(
            "import",
            8,
            now - 100 * DAY,
            "root",
            &["import"],
            true,
        ));
        items.push(item(
            "deleted",
            9,
            now - 70 * DAY,
            "root",
            &["deleted"],
            true,
        ));
        items.push(item(
            "turning",
            0,
            now - 900 * DAY,
            "root",
            &[TURNING_PIN],
            true,
        ));
        for budget in [BUDGET, 0] {
            let (keep, _) = plan(&items, now, budget);
            for id in [
                "damaged30",
                "damaged29",
                "damaged28",
                "healthy",
                "import",
                "turning",
            ] {
                assert!(keep.contains(id), "{id} with budget {budget}");
            }
            for seq in 3..=7 {
                assert!(keep.contains(&format!("update{seq}")), "update{seq}");
            }
            for id in ["update1", "update2", "deleted"] {
                assert!(!keep.contains(id), "{id}");
            }
            for seq in 10..20 {
                assert!(!keep.contains(&format!("old{seq}")));
            }
        }
    }

    fn two_slots(data: &Path) -> PathBuf {
        let saves = data.join(TITLE).join("saves");
        for (name, fill) in [("Slot01", 1u8), ("Slot02", 2u8)] {
            let container = put_slot(&saves, name, name, 1, &[&[fill; 1000]]);
            aged(&container.join("v1/manifest"), 2);
        }
        saves
    }

    #[test]
    fn a_copy_that_looks_worse_pins_the_one_before_it() {
        type Change = fn(&Path);
        let changes: [(&str, Change); 5] = [
            ("fewer slots", |saves| {
                fs::remove_dir_all(container_of(saves, "Slot02")).unwrap();
            }),
            ("a damaged slot", |saves| {
                let broken = container_of(saves, "Slot01").join("v2");
                fs::create_dir_all(&broken).unwrap();
                fs::write(
                    broken.join("manifest"),
                    crate::save_transfer::manifest(["Slot01", "Slot01", "blob0"]),
                )
                .unwrap();
            }),
            ("the newest time going back", |saves| {
                fs::write(blob_of(saves, "Slot01", 1), [7u8; 1000]).unwrap();
                for name in ["Slot01", "Slot02"] {
                    aged(&container_of(saves, name).join("v1/manifest"), 10);
                }
            }),
            ("the size halving", |saves| {
                for name in ["Slot01", "Slot02"] {
                    fs::write(blob_of(saves, name, 1), b"tiny").unwrap();
                }
            }),
            ("a normal save", |saves| {
                fs::write(blob_of(saves, "Slot01", 1), [9u8; 1000]).unwrap();
                aged(&container_of(saves, "Slot01").join("v1/manifest"), 0);
            }),
        ];
        for (n, (what, change)) in changes.iter().enumerate() {
            let t = Temp::new("worse");
            let data = t.0.join("data");
            let saves = two_slots(&data);
            let store = quiet(t.0.join("store"));
            let source = Source::of(&data);
            let before = store
                .take(&source, &Meta::named("play"))
                .unwrap()
                .id
                .unwrap();
            change(&saves);
            let after = store.take(&source, &Meta::named("play")).unwrap();
            assert!(after.made, "{what}");
            let after = after.id.unwrap();
            let pins = |id: &str| {
                store
                    .list()
                    .into_iter()
                    .find(|copy| copy.id == id)
                    .unwrap()
                    .pins
            };
            let turning = |id: &str| pins(id).iter().any(|pin| pin == TURNING_PIN);
            assert_eq!(turning(&before), n < 4, "{what}");
            assert!(!turning(&after), "{what}");
        }
    }

    #[test]
    fn copies_are_ordered_by_sequence_when_the_clock_goes_back() {
        let t = Temp::new("clock");
        let data = t.0.join("data");
        let saves = data.join(TITLE).join("saves");
        put_story(&data, "Slot01", "Chapter 1", b"first");
        let store = quiet(t.0.join("store"));
        let now = save_fs::now_secs();
        let source = Source::of(&data);
        let mut ids = Vec::new();
        for (n, at) in [now, now - 3600, now + 3000].into_iter().enumerate() {
            fs::write(blob_of(&saves, "Slot01", 1), format!("save {n}")).unwrap();
            let meta = Meta {
                at: Some(at),
                ..Meta::named("play")
            };
            ids.push(store.take(&source, &meta).unwrap().id.unwrap());
        }
        let list = store.list();
        let order: Vec<&str> = list.iter().map(|copy| copy.id.as_str()).collect();
        assert_eq!(order, [ids[2].as_str(), ids[1].as_str(), ids[0].as_str()]);
        let seqs: Vec<u64> = list.iter().map(|copy| copy.seq).collect();
        assert_eq!(seqs, [3, 2, 1]);
        assert!(list[0].clock && list[1].clock && !list[2].clock);

        let old = now - 400 * DAY;
        let items: Vec<Item> = (1..=5u64)
            .map(|seq| {
                item(
                    &format!("s{seq}"),
                    seq,
                    old - seq * HOUR,
                    "root",
                    &[],
                    seq == 1,
                )
            })
            .collect();
        let (keep, _) = plan(&items, now, BUDGET);
        let kept: BTreeSet<&str> = keep.iter().map(String::as_str).collect();
        assert_eq!(kept, BTreeSet::from(["s5", "s4", "s3", "s1"]));
    }

    #[test]
    fn pruning_never_shows_a_half_removed_copy() {
        let t = Temp::new("trash");
        let mut store = quiet(t.0.join("save-backups").join("port"));
        store.remove = |_| Err(io::Error::other("held by another program"));
        let now = save_fs::now_secs();
        for k in 0..6u64 {
            let copy = store.root.join(format!("{}-play", now - (400 + k) * DAY));
            fs::create_dir_all(copy.join("0009000000000001")).unwrap();
            fs::write(copy.join("0009000000000001/slot"), format!("save {k}")).unwrap();
        }
        assert_eq!(store.list().len(), 6);
        store.prune(now);
        let listed: Vec<String> = store.list().into_iter().map(|copy| copy.id).collect();
        assert_eq!(listed.len(), 3);
        let trash: Vec<String> = fs::read_dir(&store.root)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(save_fs::TRASH))
            .collect();
        assert_eq!(trash.len(), 3, "{trash:?}");
        let report = crate::save_ops::recover(&crate::save_ops::Places {
            workspace: t.0.clone(),
            homes: Vec::new(),
        });
        assert_eq!(report.removed, 3);
        assert_eq!(fs::read_dir(&store.root).unwrap().count(), 3);
        let again: Vec<String> = store.list().into_iter().map(|copy| copy.id).collect();
        assert_eq!(again, listed);
    }

    #[test]
    fn retention_is_per_story() {
        let now = 1_800_000_000;
        let mut items = Vec::new();
        for k in 1..=5u64 {
            items.push(item(
                &format!("main{k}"),
                k,
                now - k * HOUR,
                "root",
                &[],
                true,
            ));
        }
        for k in 0..40u64 {
            items.push(item(
                &format!("test{k}"),
                6 + k,
                now - 1800 - k * 1800,
                "123",
                &[],
                true,
            ));
        }
        let (keep, _) = plan(&items, now, BUDGET);
        for k in 1..=5 {
            assert!(keep.contains(&format!("main{k}")));
        }
        let tests = keep.iter().filter(|id| id.starts_with("test")).count();
        assert!((20..40).contains(&tests), "{tests}");

        let t = Temp::new("stories");
        let store = quiet(t.0.join("store"));
        let main = t.0.join("data");
        put_story(&main, "Slot01", "Chapter 4", b"main story");
        let profile = main.join("profiles").join("123");
        put_story(&profile, "Slot01", "Chapter 4", b"main story");
        let first = store
            .take(&Source::of(&main), &Meta::named("play"))
            .unwrap();
        let other = store
            .take(&Source::of(&profile), &Meta::named("play"))
            .unwrap();
        assert!(first.made && other.made);
        assert_eq!(store.list().len(), 2);
        let modded = Source {
            story: "modded".into(),
            ..Source::of(&t.0.join("release").join("data"))
        };
        put_story(&modded.data, "Slot01", "Chapter 4", b"main story");
        assert!(store.take(&modded, &Meta::pinned("modded")).unwrap().made);
        let stories: BTreeSet<String> = store.list().into_iter().map(|copy| copy.story).collect();
        assert_eq!(
            stories,
            BTreeSet::from(["root".into(), "123".into(), "modded".into()])
        );
    }

    #[test]
    fn old_copies_without_a_description_still_list_and_restore() {
        assert_eq!(
            parse_id("1700000000-import"),
            Some((1_700_000_000, "import", 1))
        );
        assert_eq!(
            parse_id("1700000000-restore-3"),
            Some((1_700_000_000, "restore", 3))
        );
        assert_eq!(
            parse_id("1700000000-update"),
            Some((1_700_000_000, "update", 1))
        );
        assert_eq!(
            parse_id("1700000000-storage"),
            Some((1_700_000_000, "storage", 1))
        );
        for bad in [
            "1700000000-import-x",
            "x-import",
            ".pending-1-2",
            "1-other",
            "-play",
        ] {
            assert_eq!(parse_id(bad), None, "{bad}");
        }
        let t = Temp::new("legacy");
        let store = quiet(t.0.join("save-backups").join("port"));
        let now = save_fs::now_secs();
        let (played, imported) = (now - 3 * DAY, now - 2 * DAY);
        let play = store.root.join(format!("{played}-play"));
        put_slot(&play, "Slot01", "Chapter 1", 1, &[b"played"]);
        let import = store.root.join(format!("{imported}-import"));
        put_slot(&import, "Slot01", "Chapter 2", 1, &[b"imported"]);
        let kept_storage = store.root.join(format!("{imported}-storage"));
        fs::create_dir_all(kept_storage.join("profile")).unwrap();
        fs::write(kept_storage.join("profile/stats"), b"old stats").unwrap();

        let list = store.list();
        assert_eq!(list.len(), 2);
        let found = |id: &str| list.iter().find(|copy| copy.id == id).unwrap();
        let import_id = format!("{imported}-import");
        let play_id = format!("{played}-play");
        assert!(found(&import_id).legacy && found(&play_id).legacy);
        assert_eq!(found(&import_id).pins, ["import"]);
        assert!(found(&play_id).pins.is_empty());
        assert_eq!(
            found(&import_id).storage.as_deref(),
            Some(kept_storage.as_path())
        );
        assert!(found(&import_id).has_storage() && !found(&play_id).has_storage());
        assert!(found(&import_id).bytes > 0);

        let data = t.0.join("data");
        put_story(&data, "Slot09", "Chapter 9", b"now");
        let live = data.join(TITLE);
        fs::create_dir_all(live.join("storage/settings")).unwrap();
        fs::write(live.join("storage/settings/options"), b"my options").unwrap();
        let workspace = t.0.join("workspace");
        crate::save_ops::restore(&workspace, &store, &data, &import_id, Meta::default()).unwrap();
        assert_eq!(
            fs::read(blob_of(&live.join("saves"), "Slot01", 1)).unwrap(),
            b"imported"
        );
        assert!(!container_of(&live.join("saves"), "Slot09").exists());
        assert_eq!(
            fs::read(live.join("storage/profile/stats")).unwrap(),
            b"old stats"
        );
        assert_eq!(
            fs::read(live.join("storage/settings/options")).unwrap(),
            b"my options"
        );

        crate::save_ops::restore(&workspace, &store, &data, &play_id, Meta::default()).unwrap();
        assert_eq!(
            fs::read(blob_of(&live.join("saves"), "Slot01", 1)).unwrap(),
            b"played"
        );
        assert_eq!(
            fs::read(live.join("storage/profile/stats")).unwrap(),
            b"old stats"
        );
        let leftovers: Vec<String> = fs::read_dir(&live)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with('.'))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
        assert!(store
            .list()
            .iter()
            .any(|copy| copy.reason == "restore" && copy.pins == ["restore"]));
    }

    #[test]
    fn pending_child() {
        let Some(dir) = child_dir() else {
            return;
        };
        let store = quiet(dir.join("save-backups").join("port"));
        let _ = store.take(&Source::of(&dir.join("data")), &Meta::named("play"));
    }

    #[test]
    fn a_finished_pending_copy_is_published_at_start() {
        let t = Temp::new("pending");
        let data = t.0.join("data");
        put_story(&data, "Slot01", "Chapter 4", b"boat mission");
        let store = quiet(t.0.join("save-backups").join("port"));
        let places = crate::save_ops::Places {
            workspace: t.0.clone(),
            homes: Vec::new(),
        };
        let pending = || {
            fs::read_dir(&store.root)
                .unwrap()
                .flatten()
                .filter(|entry| entry.file_name().to_string_lossy().starts_with(".pending-"))
                .count()
        };
        assert_eq!(
            child("save_store::tests::pending_child", "copy-described", &t.0),
            Some(CRASHED)
        );
        assert!(store.list().is_empty());
        assert_eq!(pending(), 1);
        let report = crate::save_ops::recover(&places);
        assert_eq!(report.published, 1);
        assert_eq!(pending(), 0);
        let list = store.list();
        assert_eq!(list.len(), 1);
        store.verify(&list[0]).unwrap();
        assert_eq!(
            store
                .take(&Source::of(&data), &Meta::named("play"))
                .unwrap()
                .id,
            Some(list[0].id.clone())
        );

        fs::write(
            blob_of(&data.join(TITLE).join("saves"), "Slot01", 1),
            b"keys",
        )
        .unwrap();
        assert_eq!(
            child("save_store::tests::pending_child", "copy-filled", &t.0),
            Some(CRASHED)
        );
        assert_eq!(pending(), 1);
        let report = crate::save_ops::recover(&places);
        assert_eq!((report.published, report.removed), (0, 1));
        assert_eq!(pending(), 0);
        assert_eq!(store.list().len(), 1);
    }

    #[test]
    fn no_copy_is_tried_without_enough_free_space() {
        let t = Temp::new("space");
        let data = t.0.join("data");
        put_story(&data, "Slot01", "Chapter 4", b"boat mission");
        let mut store = quiet(t.0.join("store"));
        store.free = |_| Some(100 << 20);
        let error = store
            .take(&Source::of(&data), &Meta::named("play"))
            .unwrap_err();
        assert_eq!(save_fs::code(&error), "space");
        assert!(
            save_fs::plain(&error).starts_with("there isn't enough space on "),
            "{error}"
        );
        assert!(store.list().is_empty());
        assert!(fs::read_dir(&store.root)
            .unwrap()
            .flatten()
            .all(|entry| entry.file_name() == STATUS));
        let status = store.status();
        assert!(!status.ok);
        assert_eq!(status.code.as_deref(), Some("space"));
        assert!(status.problem.unwrap().contains("needed"));
        store.free = |_| None;
        assert!(
            store
                .take(&Source::of(&data), &Meta::named("play"))
                .unwrap()
                .made
        );
        assert!(store.status().ok);
    }

    #[test]
    fn a_damaged_copy_is_never_restored() {
        let t = Temp::new("damaged");
        let data = t.0.join("data");
        put_story(&data, "Slot01", "Chapter 4", b"boat mission");
        let store = quiet(t.0.join("save-backups").join("port"));
        let source = Source::of(&data);
        let id = store
            .take(&source, &Meta::named("play"))
            .unwrap()
            .id
            .unwrap();
        put_story(&data, "Slot02", "Chapter 5", b"jason's house");
        let before = story_fingerprint(&source).unwrap();
        let copied = blob_of(&store.root.join(&id).join("saves"), "Slot01", 1);
        let mut bytes = fs::read(&copied).unwrap();
        bytes[0] ^= 1;
        fs::write(&copied, bytes).unwrap();
        let workspace = t.0.join("workspace");
        let error =
            crate::save_ops::restore(&workspace, &store, &data, &id, Meta::default()).unwrap_err();
        assert_eq!(error.to_string(), damaged_error().to_string());
        let copy = store.find(&id).unwrap();
        assert!(copy.damaged && !copy.healthy());
        assert_eq!(story_fingerprint(&source).unwrap(), before);
        assert!(fs::read_dir(data.join(TITLE))
            .unwrap()
            .flatten()
            .all(|entry| !entry.file_name().to_string_lossy().starts_with('.')));
        assert!(
            !workspace.join("save-ops").exists()
                || fs::read_dir(workspace.join("save-ops")).unwrap().count() == 0
        );
        let again =
            crate::save_ops::restore(&workspace, &store, &data, &id, Meta::default()).unwrap_err();
        assert_eq!(again.to_string(), damaged_error().to_string());
    }
}
