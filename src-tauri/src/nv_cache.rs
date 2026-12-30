use crate::places::{self, Carried, Step, Stuck, Watch};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

pub(crate) const FLAG: &str = "--nv-cache-links";
pub(crate) const FOLDER: &str = "nvidia-cache";
pub(crate) const NO_PRIVILEGE: i32 = 1314;

const SLOTS: u32 = 10;
const MAGIC: &[u8] = b"nvph";
const USED_AT: usize = 0x08;
const NAME_AT: usize = 0x11;
const HEAD: usize = 0x111;
const KIND: &str = ".nvph";
const OLD: &str = ".dvr-old";
const NEW: &str = ".dvr-new";
const LINK: &str = ".dvr-link";
const AWAY: &str = ".dvr-away";
const MARK: &str = "dvr-launcher-move.txt";
const NAMES: &str = "dvr-launcher-ports.txt";

const MADE: i32 = 0;
const REFUSED: i32 = 11;
const NOT_MADE: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Slot {
    kind: u32,
    program: u32,
}

impl Slot {
    fn parse(stem: &str) -> Option<Slot> {
        let plain = stem.len() == 16
            && stem
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
        plain.then(|| Slot {
            kind: u32::from_str_radix(&stem[..8], 16).unwrap_or_default(),
            program: u32::from_str_radix(&stem[8..], 16).unwrap_or_default(),
        })
    }

    fn of_file(name: &str) -> Option<Slot> {
        Slot::parse(name.strip_suffix(KIND)?)
    }

    fn stem(self) -> String {
        format!("{:08x}{:08x}", self.kind, self.program)
    }

    fn file(self) -> String {
        format!("{}{KIND}", self.stem())
    }

    fn all(self) -> impl Iterator<Item = Slot> {
        (0..SLOTS).map(move |by| Slot {
            program: self.program.wrapping_add(by),
            ..self
        })
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Entry {
    slot: Slot,
    owner: Option<String>,
    link: Option<PathBuf>,
    waiting: Option<PathBuf>,
    bytes: u64,
    modified: Option<SystemTime>,
    there: bool,
}

impl Entry {
    fn real(&self, folder: &Path) -> PathBuf {
        self.link
            .clone()
            .unwrap_or_else(|| folder.join(self.slot.file()))
    }
}

pub(crate) struct Family {
    pub program: String,
    base: u32,
    entries: Vec<Entry>,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Halt {
    Nothing,
    Already,
    Busy(String),
    NoLinks(String),
    Stuck(Stuck),
}

impl From<Stuck> for Halt {
    fn from(stuck: Stuck) -> Halt {
        Halt::Stuck(stuck)
    }
}

pub(crate) struct Moved {
    pub files: u64,
    pub bytes: u64,
    pub left: Vec<PathBuf>,
}

pub(crate) type Linker<'a> = &'a dyn Fn(&Path, &Path, &[Slot]) -> Result<(), String>;

fn without_prefix(path: PathBuf) -> PathBuf {
    let plain = path
        .to_string_lossy()
        .strip_prefix(r"\\?\")
        .filter(|rest| !rest.to_ascii_lowercase().starts_with(r"unc\"))
        .map(PathBuf::from);
    plain.unwrap_or(path)
}

pub(crate) fn folder() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join("NVIDIA")
        .join("DXCache");
    let real = std::fs::canonicalize(&dir)
        .ok()
        .filter(|dir| dir.is_dir())?;
    Some(without_prefix(real))
}

pub(crate) fn target_in(place: &Path, folder: &Path) -> PathBuf {
    let mut mark = 0x811c_9dc5u32;
    for byte in folder.to_string_lossy().to_lowercase().bytes() {
        mark = (mark ^ u32::from(byte)).wrapping_mul(0x0100_0193);
    }
    place.join(FOLDER).join(format!("{mark:08x}"))
}

fn ours(dir: &Path) -> bool {
    dir.is_absolute()
        && dir
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name == FOLDER)
}

fn head(path: &Path) -> Option<Vec<u8>> {
    let mut head = Vec::with_capacity(HEAD);
    std::fs::File::open(path)
        .ok()?
        .take(HEAD as u64)
        .read_to_end(&mut head)
        .ok()?;
    head.starts_with(MAGIC).then_some(head)
}

fn owner(path: &Path) -> Option<String> {
    named(&head(path)?)
}

fn named(head: &[u8]) -> Option<String> {
    let name = head.get(NAME_AT..)?;
    let end = name.iter().position(|byte| *byte == 0)?;
    let name = std::str::from_utf8(&name[..end]).ok()?.to_lowercase();
    name.ends_with(".exe").then_some(name)
}

fn filled(head: &[u8], bytes: u64) -> u64 {
    head.get(USED_AT..USED_AT + 8)
        .and_then(|used| used.try_into().ok())
        .map(u64::from_le_bytes)
        .filter(|used| (1..=bytes).contains(used))
        .unwrap_or(bytes)
}

pub(crate) fn main_files(folder: &Path, program: &str, at_least: u64) -> Vec<(PathBuf, u64)> {
    static KNOWN: Mutex<BTreeMap<String, u32>> = Mutex::new(BTreeMap::new());
    let known = || KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let program = program.to_lowercase();
    let large: Vec<(Slot, PathBuf, u64)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let slot = Slot::of_file(entry.file_name().to_str()?)?;
            let mut meta = entry.metadata().ok()?;
            if meta.file_type().is_symlink() {
                meta = std::fs::metadata(entry.path()).ok()?;
            }
            (meta.is_file() && meta.len() >= at_least).then(|| (slot, entry.path(), meta.len()))
        })
        .collect();
    let of_program = |first: Option<u32>| -> Vec<(Slot, PathBuf, u64)> {
        large
            .iter()
            .filter(|(slot, ..)| first.is_none_or(|first| slot.program == first))
            .filter_map(|(slot, path, bytes)| {
                let head = head(path)?;
                (named(&head)? == program).then(|| (*slot, path.clone(), filled(&head, *bytes)))
            })
            .collect()
    };
    let first = known().get(&program).copied();
    let mut found = first
        .map(|first| of_program(Some(first)))
        .unwrap_or_default();
    if found.is_empty() {
        found = of_program(None);
        let Some(first) = found.iter().map(|(slot, ..)| slot.program).min() else {
            return Vec::new();
        };
        found.retain(|(slot, ..)| slot.program == first);
        known().insert(program, first);
    }
    found.sort_by_key(|(slot, _, used)| (std::cmp::Reverse(*used), *slot));
    found
        .into_iter()
        .map(|(_, path, used)| (path, used))
        .collect()
}

fn names(folder: &Path) -> BTreeMap<u32, String> {
    std::fs::read_to_string(folder.join(NAMES))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter_map(|(base, name)| Some((u32::from_str_radix(base, 16).ok()?, name.to_owned())))
        .collect()
}

fn note_names(folder: &Path, fresh: &BTreeMap<u32, String>, away: bool) -> std::io::Result<()> {
    let mut all = names(folder);
    all.retain(|_, name| !fresh.values().any(|other| other == name));
    if away {
        all.extend(fresh.clone());
    }
    let text: Vec<String> = all
        .iter()
        .map(|(base, name)| format!("{base:08x} {name}"))
        .collect();
    std::fs::write(folder.join(NAMES), text.join("\n"))
}

pub(crate) fn scan(folder: &Path) -> Vec<Entry> {
    let names = names(folder);
    let noted = |slot: Slot| {
        names
            .iter()
            .find(|(base, _)| slot.program.wrapping_sub(**base) < SLOTS)
            .map(|(_, name)| name.clone())
    };
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|found| {
            let (path, name) = (found.path(), found.file_name());
            let name = name.to_str()?;
            let led = |path: &Path| std::fs::read_link(path).ok().map(without_prefix);
            if let Some(slot) = name.strip_suffix(AWAY).and_then(Slot::of_file) {
                return (!exists(&folder.join(slot.file()))).then(|| Entry {
                    slot,
                    owner: noted(slot),
                    link: None,
                    waiting: led(&path),
                    bytes: 0,
                    modified: None,
                    there: false,
                });
            }
            let slot = Slot::of_file(name)?;
            let link = led(&path);
            let meta = std::fs::metadata(&path).ok().filter(|meta| meta.is_file());
            Some(Entry {
                slot,
                owner: meta
                    .as_ref()
                    .and_then(|_| owner(&path))
                    .or_else(|| noted(slot)),
                link,
                waiting: led(&beside(folder, slot, AWAY)),
                bytes: meta.as_ref().map_or(0, std::fs::Metadata::len),
                modified: meta.as_ref().and_then(|meta| meta.modified().ok()),
                there: meta.is_some(),
            })
        })
        .collect()
}

pub(crate) fn family(entries: &[Entry], program: &str) -> Option<Family> {
    let program = program.to_lowercase();
    let named = |entry: &&Entry| entry.owner.as_deref() == Some(program.as_str());
    let mut base = entries
        .iter()
        .filter(named)
        .map(|entry| entry.slot.program)
        .min()?;
    for _ in 1..SLOTS {
        let below = base.wrapping_sub(1);
        let held = |entry: &Entry| {
            entry.slot.program == below
                && entry.owner.is_none()
                && (entry.there || entry.link.is_some() || entry.waiting.is_some())
        };
        if !entries.iter().any(held) {
            break;
        }
        base = below;
    }
    let entries = entries
        .iter()
        .filter(|entry| {
            entry.slot.program.wrapping_sub(base) < SLOTS
                && entry.owner.as_ref().is_none_or(|owner| *owner == program)
        })
        .cloned()
        .collect();
    Some(Family {
        program,
        base,
        entries,
    })
}

impl Family {
    pub(crate) fn bytes(&self) -> u64 {
        self.entries.iter().map(|entry| entry.bytes).sum()
    }

    pub(crate) fn home_bytes(&self) -> u64 {
        self.entries
            .iter()
            .filter(|entry| entry.link.is_none())
            .map(|entry| entry.bytes)
            .sum()
    }

    pub(crate) fn away(&self) -> Option<&Path> {
        self.entries
            .iter()
            .filter(|entry| entry.link.is_some() || entry.waiting.is_some())
            .max_by_key(|entry| (entry.link.is_some(), entry.bytes))
            .and_then(|entry| entry.link.as_deref().or(entry.waiting.as_deref()))
            .and_then(Path::parent)
    }

    fn firsts(&self) -> BTreeSet<Slot> {
        self.entries
            .iter()
            .map(|entry| Slot {
                kind: entry.slot.kind,
                program: self.base,
            })
            .collect()
    }
}

fn beside(folder: &Path, slot: Slot, ending: &str) -> PathBuf {
    folder.join(format!("{}{ending}", slot.file()))
}

fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

fn closed(path: &Path) -> bool {
    let mut open = std::fs::OpenOptions::new();
    open.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        open.share_mode(0);
    }
    match open.open(path) {
        Ok(_) => true,
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

pub(crate) fn make_links(folder: &Path, target: &Path, firsts: &[Slot]) -> std::io::Result<()> {
    for slot in firsts.iter().flat_map(|first| first.all()) {
        let at = beside(folder, slot, LINK);
        if exists(&at) {
            std::fs::remove_file(&at)?;
        }
        #[cfg(windows)]
        std::os::windows::fs::symlink_file(target.join(slot.file()), &at)?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(target.join(slot.file()), &at)?;
    }
    Ok(())
}

pub(crate) fn command_args(folder: &Path, target: &Path, firsts: &[Slot]) -> Vec<String> {
    let mut args = vec![
        FLAG.to_owned(),
        folder.display().to_string(),
        target.display().to_string(),
    ];
    args.extend(firsts.iter().map(|slot| slot.stem()));
    args
}

fn asked(args: &[String]) -> Option<(PathBuf, PathBuf, Vec<Slot>)> {
    let [folder, target, firsts @ ..] = args else {
        return None;
    };
    let (folder, target) = (PathBuf::from(folder), PathBuf::from(target));
    let named = |dir: &Path, name: &str| {
        dir.file_name()
            .is_some_and(|part| part.eq_ignore_ascii_case(name))
    };
    let nvidia = folder.is_absolute()
        && named(&folder, "DXCache")
        && folder.parent().is_some_and(|dir| named(dir, "NVIDIA"));
    let firsts: Vec<Slot> = firsts
        .iter()
        .map(|stem| Slot::parse(stem))
        .collect::<Option<_>>()?;
    (nvidia && ours(&target) && !firsts.is_empty()).then_some((folder, target, firsts))
}

pub(crate) fn run_if_asked(args: &[String]) -> Option<i32> {
    if args.get(1).map(String::as_str) != Some(FLAG) {
        return None;
    }
    Some(match asked(&args[2..]) {
        None => REFUSED,
        Some((folder, target, firsts)) => match make_links(&folder, &target, &firsts) {
            Ok(()) => MADE,
            Err(_) => NOT_MADE,
        },
    })
}

fn settle_links(folder: &Path) {
    for entry in scan(folder) {
        let at = folder.join(entry.slot.file());
        let parked = beside(folder, entry.slot, AWAY);
        if let Some(link) = &entry.waiting {
            let back = link.parent().is_some_and(Path::is_dir);
            let kept = std::fs::metadata(link).map_or(0, |meta| meta.len());
            if entry.link.is_some() {
                let _ = std::fs::remove_file(&parked);
            } else if back
                && (!exists(&at) || (kept >= entry.bytes && std::fs::remove_file(&at).is_ok()))
            {
                let _ = std::fs::rename(&parked, &at);
            }
            continue;
        }
        let Some(dir) = entry.link.as_deref().and_then(Path::parent) else {
            continue;
        };
        if entry.there || !ours(dir) {
            continue;
        }
        if !dir.is_dir() {
            let _ = std::fs::rename(&at, &parked);
        } else if entry.owner.is_none() {
            let _ = std::fs::remove_file(&at);
        }
    }
}

pub(crate) fn heal(folder: &Path) {
    let names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|found| found.file_name().into_string().ok())
        .collect();
    for name in &names {
        let at = folder.join(name);
        let of = |ending: &str| name.strip_suffix(ending).and_then(Slot::of_file);
        if let Some(slot) = of(OLD) {
            let entry = folder.join(slot.file());
            let lost = exists(&entry) && std::fs::metadata(&entry).is_err();
            if lost && std::fs::metadata(&at).is_ok() {
                let _ = std::fs::remove_file(&entry);
            }
            if exists(&entry) {
                let _ = std::fs::remove_file(&at);
            } else {
                let _ = std::fs::rename(&at, &entry);
            }
        } else if of(LINK).is_some()
            || of(NEW).is_some()
            || of(&format!("{NEW}.{}", places::PARTIAL)).is_some()
        {
            let _ = std::fs::remove_file(&at);
        }
    }
    settle_links(folder);
    let linked: Vec<PathBuf> = scan(folder)
        .into_iter()
        .flat_map(|entry| [entry.link, entry.waiting])
        .flatten()
        .collect();
    if linked.is_empty() {
        let _ = std::fs::remove_file(folder.join(NAMES));
    }
    let mark = folder.join(MARK);
    let Ok(text) = std::fs::read_to_string(&mark) else {
        return;
    };
    let mut clean = true;
    for dir in text
        .lines()
        .map(|line| PathBuf::from(line.trim()))
        .filter(|dir| ours(dir))
    {
        clean &= crate::platform::drive_connected(&dir);
        for found in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let (path, name) = (found.path(), found.file_name());
            let Some(name) = name.to_str() else {
                continue;
            };
            let whole = name
                .strip_suffix(&format!(".{}", places::PARTIAL))
                .unwrap_or(name);
            let known = Slot::of_file(whole).is_some();
            if known && !linked.iter().any(|link| places::same(link, &path)) {
                clean &= std::fs::remove_file(&path).is_ok();
            }
        }
        if !linked.iter().any(|link| link.parent() == Some(&dir)) {
            leave(&dir);
        }
    }
    if clean {
        let _ = std::fs::remove_file(&mark);
    }
}

fn leave(dir: &Path) {
    let _ = std::fs::remove_dir(dir);
    let Some(up) = dir.parent() else {
        return;
    };
    let _ = std::fs::remove_dir(up);
    if let Some(place) = up.parent().filter(|place| {
        place
            .file_name()
            .is_some_and(|name| name == crate::brand::FOLDER)
    }) {
        let _ = std::fs::remove_dir(place);
    }
}

struct Piece {
    slot: Slot,
    from: PathBuf,
    lands: PathBuf,
    linked: bool,
    program: String,
    bytes: u64,
    modified: Option<SystemTime>,
}

impl Piece {
    fn unchanged(&self) -> bool {
        closed(&self.from)
            && std::fs::metadata(&self.from)
                .is_ok_and(|meta| meta.len() == self.bytes && meta.modified().ok() == self.modified)
    }
}

struct Plan {
    pieces: Vec<Piece>,
    swaps: Vec<Slot>,
    known: BTreeSet<Slot>,
    empty: Vec<Slot>,
    parked: Vec<Slot>,
    firsts: Vec<Slot>,
    before: BTreeSet<PathBuf>,
    names: BTreeMap<u32, String>,
}

fn plan(folder: &Path, target: Option<&Path>, programs: &[String]) -> Plan {
    let entries = scan(folder);
    let mut plan = Plan {
        pieces: Vec::new(),
        swaps: Vec::new(),
        known: BTreeSet::new(),
        empty: Vec::new(),
        parked: Vec::new(),
        firsts: Vec::new(),
        before: BTreeSet::new(),
        names: BTreeMap::new(),
    };
    let programs: BTreeSet<String> = programs.iter().map(|name| name.to_lowercase()).collect();
    for family in programs
        .iter()
        .filter_map(|program| family(&entries, program))
    {
        plan.names.insert(family.base, family.program.clone());
        for entry in &family.entries {
            let from = entry.real(folder);
            plan.known.insert(entry.slot);
            for link in [&entry.link, &entry.waiting].into_iter().flatten() {
                plan.before.extend(link.parent().map(Path::to_path_buf));
            }
            if entry.waiting.is_some() {
                plan.parked.push(entry.slot);
            }
            let lands = match target {
                Some(dir) => dir.join(entry.slot.file()),
                None if entry.link.is_none() => continue,
                None if !entry.there => {
                    plan.empty.push(entry.slot);
                    continue;
                }
                None => beside(folder, entry.slot, NEW),
            };
            if entry.there && !places::same(&from, &lands) {
                plan.pieces.push(Piece {
                    slot: entry.slot,
                    from,
                    lands,
                    linked: entry.link.is_some(),
                    program: family.program.clone(),
                    bytes: entry.bytes,
                    modified: entry.modified,
                });
            }
        }
        let Some(dir) = target else {
            continue;
        };
        for slot in family.firsts().into_iter().flat_map(Slot::all) {
            let right = family.entries.iter().any(|entry| {
                entry.slot == slot
                    && entry
                        .link
                        .as_deref()
                        .is_some_and(|link| places::same(link, &dir.join(slot.file())))
            });
            if !right {
                plan.swaps.push(slot);
            }
        }
        if !plan.swaps.is_empty() {
            plan.firsts.extend(family.firsts());
        }
    }
    if target.is_none() {
        plan.swaps = plan.pieces.iter().map(|piece| piece.slot).collect();
    }
    plan
}

fn swap(folder: &Path, plan: &Plan, ending: &str) -> Result<(), String> {
    let mut done: Vec<(Slot, bool)> = Vec::new();
    let mut failed = None;
    for slot in &plan.swaps {
        let entry = folder.join(slot.file());
        let (fresh, old) = (beside(folder, *slot, ending), beside(folder, *slot, OLD));
        let had = exists(&entry);
        if had && !plan.known.contains(slot) {
            continue;
        }
        let result = (|| {
            if had {
                std::fs::rename(&entry, &old)?;
            }
            std::fs::rename(&fresh, &entry).inspect_err(|_| {
                if had {
                    let _ = std::fs::rename(&old, &entry);
                }
            })
        })();
        match result {
            Ok(()) => done.push((*slot, had)),
            Err(error) => {
                failed = Some(format!("{}: {error}", entry.display()));
                break;
            }
        }
    }
    let Some(error) = failed else {
        return Ok(());
    };
    for (slot, had) in done.into_iter().rev() {
        let entry = folder.join(slot.file());
        let _ = std::fs::rename(&entry, beside(folder, slot, ending));
        if had {
            let _ = std::fs::rename(beside(folder, slot, OLD), &entry);
        }
    }
    Err(error)
}

fn drop_fresh(folder: &Path, plan: &Plan) {
    for slot in plan.firsts.iter().flat_map(|first| first.all()) {
        let _ = std::fs::remove_file(beside(folder, slot, LINK));
    }
    if plan.firsts.is_empty() {
        for piece in &plan.pieces {
            let _ = std::fs::remove_file(&piece.lands);
        }
    }
}

fn mark(folder: &Path, target: Option<&Path>, before: &BTreeSet<PathBuf>) -> std::io::Result<()> {
    let dirs: BTreeSet<String> = before
        .iter()
        .map(PathBuf::as_path)
        .chain(target)
        .map(|dir| dir.display().to_string())
        .collect();
    let text: Vec<String> = dirs.into_iter().collect();
    std::fs::write(folder.join(MARK), text.join("\n"))
}

fn lay(
    folder: &Path,
    target: Option<&Path>,
    plan: &Plan,
    link: Linker,
    say: &dyn Fn(String),
) -> Result<(), Halt> {
    if let Some(target) = target {
        std::fs::create_dir_all(target)
            .map_err(|error| Stuck::Failed(format!("{}: {error}", target.display())))?;
        link(folder, target, &plan.firsts).map_err(Halt::NoLinks)?;
        let missing = plan.swaps.iter().find(|slot| {
            std::fs::read_link(beside(folder, **slot, LINK))
                .ok()
                .is_none_or(|at| !places::same(&without_prefix(at), &target.join(slot.file())))
        });
        if let Some(slot) = missing {
            return Err(Stuck::Failed(format!("{} has no link", slot.file())).into());
        }
        say(format!(
            "{} links lead to {}.",
            plan.swaps.len(),
            target.display()
        ));
    }
    if let Some(piece) = plan.pieces.iter().find(|piece| !piece.unchanged()) {
        return Err(Halt::Busy(piece.program.clone()));
    }
    let ending = if target.is_some() { LINK } else { NEW };
    swap(folder, plan, ending).map_err(|error| Stuck::Failed(error).into())
}

pub(crate) fn carry(
    folder: &Path,
    target: Option<&Path>,
    programs: &[String],
    watch: &Watch,
    link: Linker,
    say: &dyn Fn(String),
) -> Result<Moved, Halt> {
    heal(folder);
    let plan = plan(folder, target, programs);
    if plan.known.is_empty() {
        return Err(Halt::Nothing);
    }
    if plan.pieces.is_empty()
        && plan.swaps.is_empty()
        && plan.empty.is_empty()
        && plan.parked.is_empty()
    {
        return Err(Halt::Already);
    }
    if let Some(piece) = plan.pieces.iter().find(|piece| !closed(&piece.from)) {
        return Err(Halt::Busy(piece.program.clone()));
    }
    if target.is_some() {
        for piece in &plan.pieces {
            let _ = std::fs::remove_file(&piece.lands);
        }
    }
    mark(folder, target, &plan.before)
        .and_then(|()| match target {
            Some(_) => note_names(folder, &plan.names, true),
            None => Ok(()),
        })
        .map_err(|error| Stuck::Failed(format!("{}: {error}", folder.display())))?;
    let steps: Vec<Step> = plan
        .pieces
        .iter()
        .map(|piece| Step::new(piece.from.clone(), piece.lands.clone()))
        .collect();
    let carried = if steps.is_empty() {
        Ok(Carried::default())
    } else {
        places::carry(&steps, true, watch)
    };
    let carried = match carried {
        Ok(carried) => carried,
        Err(stuck) => {
            heal(folder);
            return Err(stuck.into());
        }
    };
    if (watch.stop)() {
        carried.undo();
        heal(folder);
        return Err(Stuck::Stopped.into());
    }
    let (files, bytes) = (carried.files, carried.bytes);
    if let Err(halt) = lay(folder, target, &plan, link, say) {
        drop_fresh(folder, &plan);
        carried.undo();
        heal(folder);
        return Err(halt);
    }
    let mut left = Vec::new();
    let mut remove = |path: PathBuf| {
        if exists(&path) && std::fs::remove_file(&path).is_err() {
            left.push(path);
        }
    };
    for slot in &plan.swaps {
        remove(beside(folder, *slot, OLD));
    }
    for piece in plan.pieces.iter().filter(|piece| piece.linked) {
        remove(piece.from.clone());
    }
    for slot in &plan.empty {
        remove(folder.join(slot.file()));
    }
    for slot in &plan.parked {
        remove(beside(folder, *slot, AWAY));
    }
    if target.is_none() {
        let _ = note_names(folder, &plan.names, false);
    }
    heal(folder);
    Ok(Moved { files, bytes, left })
}

#[cfg(test)]
mod tests {
    use super::*;

    const VODKA: u32 = 0xe0df_0272;
    const LARP: u32 = 0x99a3_68bd;

    struct Fixture {
        root: PathBuf,
        folder: PathBuf,
        target: PathBuf,
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn name(kind: u32, program: u32) -> String {
        format!("{kind:08x}{program:08x}.nvph")
    }

    fn body(owner: &str, fill: u8, len: usize) -> Vec<u8> {
        let mut bytes = vec![0u8; HEAD];
        bytes[..4].copy_from_slice(MAGIC);
        bytes[NAME_AT..NAME_AT + owner.len()].copy_from_slice(owner.as_bytes());
        bytes.extend(vec![fill; len]);
        bytes
    }

    fn fixture(test: &str) -> Fixture {
        let root = std::env::temp_dir().join(format!("dvr-nv-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("NVIDIA").join("DXCache");
        std::fs::create_dir_all(&folder).unwrap();
        let folder = without_prefix(std::fs::canonicalize(&folder).unwrap());
        let target = folder
            .parent()
            .and_then(Path::parent)
            .unwrap()
            .join("Other")
            .join(FOLDER)
            .join("0000abcd");
        let write =
            |file: String, bytes: Vec<u8>| std::fs::write(folder.join(file), bytes).unwrap();
        write(name(0x0002_a918, VODKA), body("vodka.exe", 1, 5000));
        write(name(0x5d8a_a918, VODKA), body("vodka.exe", 2, 9000));
        write(name(0x5d8a_a918, VODKA + 1), body("vodka.exe", 3, 700));
        write(name(0xac14_a918, VODKA + 2), b"nvph\0\x0f\x0f\x0f".to_vec());
        write(name(0x5d8a_a918, LARP), body("larp.exe", 4, 800));
        write(name(0x5d8a_a918, VODKA + 40), body("chrome.exe", 5, 60));
        std::fs::write(folder.join("Omniverse"), b"x").unwrap();
        Fixture {
            root,
            folder,
            target,
        }
    }

    #[test]
    fn a_programs_first_files_are_found_with_what_they_hold() {
        let fixture = fixture("main-files");
        let found = |program: &str, at_least: u64| -> Vec<(String, u64)> {
            main_files(&fixture.folder, program, at_least)
                .into_iter()
                .map(|(path, used)| {
                    let name = path.file_name().unwrap().to_string_lossy().into_owned();
                    (name, used)
                })
                .collect()
        };
        let whole = |len: u64| len + HEAD as u64;
        let both = vec![
            (name(0x5d8a_a918, VODKA), whole(9000)),
            (name(0x0002_a918, VODKA), whole(5000)),
        ];
        assert_eq!(found("Vodka.exe", 0), both, "not the second process's file");
        assert_eq!(found("vodka.exe", 0), both, "the place is known by now");
        assert_eq!(found("vodka.exe", 8000), both[..1]);
        assert!(found("tequila.exe", 0).is_empty());
        let path = fixture.folder.join(name(0x5d8a_a918, VODKA));
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[USED_AT..USED_AT + 8].copy_from_slice(&4000u64.to_le_bytes());
        std::fs::write(&path, &bytes).unwrap();
        assert_eq!(
            found("vodka.exe", 0),
            vec![
                (name(0x0002_a918, VODKA), whole(5000)),
                (name(0x5d8a_a918, VODKA), 4000),
            ],
            "only the part in use, the fullest first"
        );
        bytes[USED_AT..USED_AT + 8].copy_from_slice(&u64::MAX.to_le_bytes());
        assert_eq!(filled(&bytes, 700), 700, "a wrong count is not believed");
    }

    fn can_link(fixture: &Fixture) -> bool {
        let probe = [Slot {
            kind: 1,
            program: 1,
        }];
        let made = make_links(&fixture.folder, &fixture.target, &probe);
        heal(&fixture.folder);
        match made {
            Ok(()) => true,
            Err(error) => {
                assert_eq!(error.raw_os_error(), Some(NO_PRIVILEGE));
                false
            }
        }
    }

    fn linker(folder: &Path, target: &Path, firsts: &[Slot]) -> Result<(), String> {
        make_links(folder, target, firsts).map_err(|error| error.to_string())
    }

    fn go(fixture: &Fixture, home: bool, link: Linker, stop: bool) -> Result<Moved, Halt> {
        carry(
            &fixture.folder,
            (!home).then_some(fixture.target.as_path()),
            &["Vodka.exe".to_owned(), "vodka-ar-core.exe".to_owned()],
            &Watch {
                stop: &|| stop,
                moved: &|_, _| {},
            },
            link,
            &|_| {},
        )
    }

    fn all(dir: &Path) -> Vec<(String, bool, Vec<u8>)> {
        let mut found: Vec<(String, bool, Vec<u8>)> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| {
                (
                    entry.file_name().into_string().unwrap(),
                    std::fs::read_link(entry.path()).is_ok(),
                    std::fs::read(entry.path()).unwrap_or_default(),
                )
            })
            .collect();
        found.sort();
        found
    }

    #[test]
    fn files_belong_to_the_program_named_inside_them() {
        let f = fixture("owner");
        let entries = scan(&f.folder);
        assert_eq!(entries.len(), 6);
        let vodka = family(&entries, "VODKA.exe").unwrap();
        assert_eq!((vodka.base, vodka.entries.len()), (VODKA, 4));
        assert_eq!(vodka.home_bytes(), vodka.bytes());
        assert!(vodka.away().is_none());
        assert_eq!(vodka.firsts().len(), 3);
        assert_eq!(family(&entries, "larp.exe").unwrap().entries.len(), 1);
        assert!(family(&entries, "leonida.exe").is_none());
    }

    #[test]
    fn only_the_ports_files_leave_and_they_come_back() {
        let f = fixture("there-and-back");
        if !can_link(&f) {
            return;
        }
        let before = all(&f.folder);
        let moved = go(&f, false, &linker, false).unwrap();
        assert_eq!((moved.files, moved.left.len()), (4, 0));
        let entries = scan(&f.folder);
        let vodka = family(&entries, "vodka.exe").unwrap();
        assert_eq!(vodka.entries.len(), 30);
        assert_eq!(
            (vodka.home_bytes(), vodka.away()),
            (0, Some(f.target.as_path()))
        );
        assert_eq!(family(&entries, "larp.exe").unwrap().away(), None);
        for (file, _, bytes) in &before {
            assert_eq!(&std::fs::read(f.folder.join(file)).unwrap(), bytes);
        }
        assert_eq!(all(&f.target).len(), 4);
        assert_eq!(go(&f, false, &linker, false).err(), Some(Halt::Already));

        let grown = body("vodka.exe", 9, 40);
        let slot = f.folder.join(name(0x5d8a_a918, VODKA + 5));
        std::fs::write(&slot, &grown).unwrap();
        assert!(f.target.join(name(0x5d8a_a918, VODKA + 5)).is_file());

        go(&f, true, &linker, false).unwrap();
        let mut after = before;
        after.push((name(0x5d8a_a918, VODKA + 5), false, grown));
        after.sort();
        assert_eq!(all(&f.folder), after);
        assert!(!f.target.exists() && !f.target.parent().unwrap().exists());
    }

    #[test]
    fn nothing_changes_when_the_links_are_refused_or_the_player_stops() {
        let f = fixture("refused");
        let before = all(&f.folder);
        let no = |_: &Path, _: &Path, _: &[Slot]| Err("no".to_owned());
        assert_eq!(
            go(&f, false, &no, false).err(),
            Some(Halt::NoLinks("no".into()))
        );
        assert_eq!(all(&f.folder), before);
        assert!(!f.target.exists());
        assert_eq!(
            go(&f, false, &linker, true).err(),
            Some(Halt::Stuck(Stuck::Stopped))
        );
        assert_eq!(all(&f.folder), before);
        assert!(!f.target.exists());
        assert_eq!(go(&f, true, &linker, false).err(), Some(Halt::Already));
        let none = carry(
            &f.folder,
            Some(&f.target),
            &["leonida.exe".into()],
            &Watch {
                stop: &|| false,
                moved: &|_, _| {},
            },
            &linker,
            &|_| {},
        );
        assert_eq!(none.err(), Some(Halt::Nothing));
    }

    #[test]
    fn a_file_that_changed_during_the_copy_is_not_replaced() {
        let f = fixture("changed");
        let written = f.folder.join(name(0x5d8a_a918, VODKA));
        let busy = |folder: &Path, target: &Path, firsts: &[Slot]| {
            std::fs::write(&written, body("vodka.exe", 7, 12_000)).unwrap();
            linker(folder, target, firsts)
        };
        if !can_link(&f) {
            return;
        }
        assert_eq!(
            go(&f, false, &busy, false).err(),
            Some(Halt::Busy("vodka.exe".into()))
        );
        assert_eq!(
            std::fs::read(&written).unwrap(),
            body("vodka.exe", 7, 12_000)
        );
        assert_eq!(all(&f.folder).len(), 7);
        assert!(!f.target.exists());
    }

    #[cfg(windows)]
    #[test]
    fn a_file_the_driver_holds_stops_the_move() {
        use std::os::windows::fs::OpenOptionsExt;
        let f = fixture("held");
        let before = all(&f.folder);
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(f.folder.join(name(0x5d8a_a918, VODKA)))
            .unwrap();
        assert_eq!(
            go(&f, false, &linker, false).err(),
            Some(Halt::Busy("vodka.exe".into()))
        );
        drop(held);
        assert_eq!(all(&f.folder), before);
    }

    #[cfg(windows)]
    #[test]
    fn a_first_file_whose_name_cannot_be_read_still_belongs_to_the_port() {
        use std::os::windows::fs::OpenOptionsExt;
        let f = fixture("held-first");
        let before = all(&f.folder);
        let hold = |kind: u32| {
            std::fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(f.folder.join(name(kind, VODKA)))
                .unwrap()
        };
        let held = [hold(0x5d8a_a918), hold(0x0002_a918)];
        let vodka = family(&scan(&f.folder), "vodka.exe").unwrap();
        assert_eq!((vodka.base, vodka.entries.len()), (VODKA, 4));
        assert_eq!(
            go(&f, false, &linker, false).err(),
            Some(Halt::Busy("vodka.exe".into()))
        );
        drop(held);
        assert_eq!(all(&f.folder), before);
    }

    #[test]
    fn links_wait_while_their_folder_is_gone_and_come_back_with_it() {
        let f = fixture("waiting");
        if !can_link(&f) {
            return;
        }
        go(&f, false, &linker, false).unwrap();
        let moved = all(&f.folder);
        let place = f.target.parent().unwrap().parent().unwrap().to_path_buf();
        let hidden = place.with_file_name("Gone");
        let slot = Slot {
            kind: 0x5d8a_a918,
            program: VODKA,
        };
        let (first, parked) = (f.folder.join(slot.file()), beside(&f.folder, slot, AWAY));

        std::fs::rename(&place, &hidden).unwrap();
        heal(&f.folder);
        heal(&f.folder);
        assert!(!exists(&first) && exists(&parked));
        std::fs::write(&first, body("vodka.exe", 8, 30)).unwrap();
        let vodka = family(&scan(&f.folder), "vodka.exe").unwrap();
        assert_eq!(vodka.away(), Some(f.target.as_path()));
        assert_eq!(vodka.home_bytes(), (HEAD + 30) as u64);
        std::fs::rename(&hidden, &place).unwrap();
        heal(&f.folder);
        assert_eq!(all(&f.folder), moved);

        std::fs::rename(&place, &hidden).unwrap();
        heal(&f.folder);
        let grown = body("vodka.exe", 8, 20_000);
        std::fs::write(&first, &grown).unwrap();
        std::fs::rename(&hidden, &place).unwrap();
        heal(&f.folder);
        assert!(std::fs::read_link(&first).is_err() && exists(&parked));
        assert_eq!(std::fs::read(&first).unwrap(), grown);
        go(&f, false, &linker, false).unwrap();
        assert!(std::fs::read_link(&first).is_ok() && !exists(&parked));
        assert_eq!(std::fs::read(&first).unwrap(), grown);

        std::fs::remove_dir_all(&place).unwrap();
        go(&f, true, &linker, false).unwrap();
        let left = all(&f.folder);
        assert!(left
            .iter()
            .all(|(file, link, _)| !link && !file.contains(".dvr-")));
        assert!(!f.folder.join(NAMES).exists() && !f.folder.join(MARK).exists());
    }

    #[test]
    fn a_port_is_known_while_its_drive_is_away() {
        let f = fixture("unplugged");
        if !can_link(&f) {
            return;
        }
        let larp = all(&f.folder)
            .into_iter()
            .find(|(file, ..)| *file == name(0x5d8a_a918, LARP));
        go(&f, false, &linker, false).unwrap();
        let place = f.target.parent().unwrap().parent().unwrap().to_path_buf();
        let gone = place.with_file_name("Gone");
        std::fs::rename(&place, &gone).unwrap();
        let vodka = family(&scan(&f.folder), "vodka.exe").unwrap();
        assert_eq!(
            (vodka.base, vodka.bytes(), vodka.away()),
            (VODKA, 0, Some(f.target.as_path()))
        );
        go(&f, true, &linker, false).unwrap();
        let left = all(&f.folder);
        assert!(left.iter().all(|(_, link, _)| !link));
        assert!(left.contains(&larp.unwrap()));
        assert!(!f.folder.join(NAMES).exists());
        assert!(family(&scan(&f.folder), "vodka.exe").is_none());
    }

    #[test]
    fn no_link_is_left_behind_when_the_first_file_comes_later() {
        let f = fixture("later");
        if !can_link(&f) {
            return;
        }
        let firsts = [0x5d8a_a918, 0x0002_a918].map(|kind| f.folder.join(name(kind, VODKA)));
        for first in &firsts {
            std::fs::remove_file(first).unwrap();
        }
        go(&f, false, &linker, false).unwrap();
        for first in &firsts {
            std::fs::write(first, body("vodka.exe", 6, 90)).unwrap();
        }
        go(&f, true, &linker, false).unwrap();
        assert!(all(&f.folder).iter().all(|(_, link, _)| !link));
        assert!(!f.folder.join(NAMES).exists());
        assert!(!f.target.exists());
    }

    #[test]
    fn a_move_cut_off_half_way_is_put_right() {
        let f = fixture("cut-off");
        let before = all(&f.folder);
        let (first, second) = (name(0x0002_a918, VODKA), name(0x5d8a_a918, VODKA));
        std::fs::create_dir_all(&f.target).unwrap();
        std::fs::copy(f.folder.join(&second), f.target.join(&second)).unwrap();
        std::fs::write(f.target.join(format!("{first}.dvr-part")), b"half").unwrap();
        std::fs::write(f.target.join("mine.txt"), b"keep").unwrap();
        std::fs::rename(
            f.folder.join(&first),
            f.folder.join(format!("{first}{OLD}")),
        )
        .unwrap();
        std::fs::write(f.folder.join(format!("{second}{NEW}")), b"half").unwrap();
        mark(&f.folder, Some(&f.target), &BTreeSet::new()).unwrap();
        heal(&f.folder);
        assert_eq!(all(&f.folder), before);
        assert_eq!(all(&f.target).len(), 1);
    }

    #[test]
    fn the_helper_only_takes_nvidias_folder_and_dvrs_own() {
        let root = if cfg!(windows) { r"C:\u" } else { "/u" };
        let folder = Path::new(root).join("NVIDIA").join("DXCache");
        let target = target_in(&Path::new(root).join("DVR Launcher"), &folder);
        let firsts = [Slot {
            kind: 0x5d8a_a918,
            program: VODKA,
        }];
        let args = command_args(&folder, &target, &firsts);
        assert_eq!(
            asked(&args[1..]),
            Some((folder.clone(), target.clone(), firsts.to_vec()))
        );
        for (folder, target, stem) in [
            (Path::new(root), target.as_path(), "5d8aa918e0df0272"),
            (&folder, Path::new(root), "5d8aa918e0df0272"),
            (&folder, &target, r"..\..\evil0000"),
            (&folder, &target, "5d8aa918e0df0272.nvph"),
        ] {
            assert_eq!(
                asked(&[
                    folder.display().to_string(),
                    target.display().to_string(),
                    stem.into()
                ]),
                None
            );
        }
        assert_eq!(asked(&args[1..3]), None);
        assert_eq!(run_if_asked(&["dvr".into(), "--other".into()]), None);
    }
}
