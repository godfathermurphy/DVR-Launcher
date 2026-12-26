use serde::Serialize;
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

pub(crate) const PARTS: &[&str] = &[
    "repos",
    "target",
    "previous",
    "kept",
    "cache",
    "data",
    "checkpoints",
    "deleted-saves",
    "save-backups",
    "save-ops",
    "stories",
    "kept-stories",
    "dvr-mods",
    "dvr-arabic",
    "runtimes",
    "reshade",
    "add-ons",
    "add-on-sources",
    "online",
    "benchmark",
    "bench",
    "harness",
    "proton",
    "downloads",
    "logs",
    "agent",
    "cargo-home",
    "nv-heap-declined.txt",
    "mandy-launch.json",
    "pad-bridge-folders.txt",
];

pub(crate) const PORT_PARTS: &[&str] = &["repos", "target", "previous", "kept", "cache"];

pub(crate) const RECORDS: &[&str] = &[
    "target",
    "data",
    "dvr-mods",
    "dvr-arabic",
    "save-backups",
    "stories",
    "kept-stories",
    "online",
    "runtimes",
    "benchmark",
    "pad-bridge-folders.txt",
    "mandy-launch.json",
];

const SPARE: u64 = 1_000_000_000;
const COMFORT: u64 = 60_000_000_000;
const SMALLEST: u64 = 20_000_000_000;
const CHUNK: usize = 4 << 20;
const FLUSH_FROM: u64 = 8 << 20;
const WORKERS: usize = 6;
const TEXT_LIMIT: u64 = 8 << 20;
const TEXT_KINDS: [&str; 8] = ["json", "ini", "toml", "cfg", "conf", "list", "txt", "yaml"];
pub(crate) const PARTIAL: &str = "dvr-part";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Step {
    pub from: PathBuf,
    pub to: PathBuf,
}

impl Step {
    pub(crate) fn new(from: PathBuf, to: PathBuf) -> Step {
        Step { from, to }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Stuck {
    NoRoom { need: u64, free: u64 },
    Taken(PathBuf),
    Stopped,
    Failed(String),
}

impl From<std::io::Error> for Stuck {
    fn from(error: std::io::Error) -> Stuck {
        Stuck::Failed(error.to_string())
    }
}

pub(crate) struct Watch<'a> {
    pub stop: &'a dyn Fn() -> bool,
    pub moved: &'a dyn Fn(u64, u64),
}

struct Item {
    from: PathBuf,
    to: PathBuf,
    len: u64,
    modified: Option<SystemTime>,
    there: bool,
}

#[derive(Default)]
struct Tree {
    dirs: Vec<(PathBuf, PathBuf)>,
    files: Vec<Item>,
    links: Vec<(PathBuf, PathBuf, PathBuf)>,
    partial: Vec<PathBuf>,
}

#[derive(Default)]
pub(crate) struct Carried {
    renamed: Vec<Step>,
    made_dirs: Vec<PathBuf>,
    made_files: Vec<PathBuf>,
    made_links: Vec<PathBuf>,
    old: Tree,
    pub files: u64,
    pub bytes: u64,
}

fn same_name(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.to_lowercase() == b.to_lowercase()
    } else {
        a == b
    }
}

fn words(path: &Path) -> Vec<String> {
    path.components()
        .filter(|c| !matches!(c, Component::CurDir))
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect()
}

pub(crate) fn inside(inner: &Path, outer: &Path) -> bool {
    let (inner, outer) = (words(inner), words(outer));
    !outer.is_empty()
        && inner.len() >= outer.len()
        && inner.iter().zip(&outer).all(|(a, b)| same_name(a, b))
}

pub(crate) fn same(a: &Path, b: &Path) -> bool {
    inside(a, b) && inside(b, a)
}

pub(crate) fn rebased(path: &Path, steps: &[Step]) -> Option<PathBuf> {
    steps
        .iter()
        .filter(|step| inside(path, &step.from))
        .max_by_key(|step| words(&step.from).len())
        .map(|step| {
            let deep = step
                .from
                .components()
                .filter(|c| !matches!(c, Component::CurDir))
                .count();
            path.components()
                .filter(|c| !matches!(c, Component::CurDir))
                .skip(deep)
                .fold(step.to.clone(), |to, part| to.join(part))
        })
}

pub(crate) fn folder_for(chosen: &Path) -> PathBuf {
    let named = chosen
        .file_name()
        .is_some_and(|name| same_name(&name.to_string_lossy(), crate::brand::FOLDER));
    if named {
        chosen.to_path_buf()
    } else {
        chosen.join(crate::brand::FOLDER)
    }
}

pub(crate) fn holds_anything(path: &Path) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => {
            std::fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_some())
        }
        Ok(_) => true,
        Err(_) => false,
    }
}

pub(crate) fn writable(dir: &Path) -> std::io::Result<()> {
    let mut made = Vec::new();
    let mut missing = dir;
    while !missing.exists() {
        made.push(missing.to_path_buf());
        match missing.parent() {
            Some(up) => missing = up,
            None => break,
        }
    }
    let probe = dir.join(format!(".dvr-write-{}", std::process::id()));
    let tried = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&probe, b"dvr"));
    let _ = std::fs::remove_file(&probe);
    for dir in made {
        let _ = std::fs::remove_dir(dir);
    }
    tried
}

fn free_near(path: &Path) -> Option<u64> {
    crate::platform::free_bytes(path)
}

fn volume(path: &Path) -> String {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => prefix.as_os_str().to_string_lossy().to_lowercase(),
        _ => String::new(),
    }
}

fn list(steps: &[Step]) -> Result<Tree, Stuck> {
    let mut tree = Tree::default();
    let mut open: Vec<(PathBuf, PathBuf)> = Vec::new();
    let note = |from: PathBuf,
                to: PathBuf,
                tree: &mut Tree,
                open: &mut Vec<(PathBuf, PathBuf)>|
     -> Result<(), Stuck> {
        if crate::platform::is_dir_link(&from) && !from.is_file() {
            let points_at = std::fs::read_link(&from)?;
            let points_at = rebased(&points_at, steps).unwrap_or(points_at);
            tree.links.push((from, to, points_at));
            return Ok(());
        }
        let meta = match std::fs::metadata(&from) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(Stuck::Failed(format!("{}: {error}", from.display()))),
        };
        if meta.is_dir() {
            tree.dirs.push((from.clone(), to.clone()));
            open.push((from, to));
        } else if from.extension().is_some_and(|e| e == PARTIAL) {
            tree.partial.push(from);
        } else {
            tree.files.push(Item {
                from,
                to,
                len: meta.len(),
                modified: meta.modified().ok(),
                there: false,
            });
        }
        Ok(())
    };
    for step in steps {
        if std::fs::symlink_metadata(&step.from).is_ok() {
            note(step.from.clone(), step.to.clone(), &mut tree, &mut open)?;
        }
        while let Some((from, to)) = open.pop() {
            for entry in std::fs::read_dir(&from)
                .map_err(|error| Stuck::Failed(format!("{}: {error}", from.display())))?
            {
                let entry = entry?;
                note(
                    entry.path(),
                    to.join(entry.file_name()),
                    &mut tree,
                    &mut open,
                )?;
            }
        }
    }
    Ok(tree)
}

fn close_in_time(a: Option<SystemTime>, b: Option<SystemTime>) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    a.duration_since(b)
        .or_else(|_| b.duration_since(a))
        .is_ok_and(|gap| gap <= Duration::from_secs(2))
}

fn same_content(a: &Path, b: &Path) -> bool {
    let (Ok(mut a), Ok(mut b)) = (std::fs::File::open(a), std::fs::File::open(b)) else {
        return false;
    };
    let (mut left, mut right) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        let Ok(n) = a.read(&mut left) else {
            return false;
        };
        if n == 0 {
            return b.read(&mut right).is_ok_and(|n| n == 0);
        }
        if b.read_exact(&mut right[..n]).is_err() || left[..n] != right[..n] {
            return false;
        }
    }
}

const REPLACED: [&str; 3] = ["cache", "logs", "bench"];

fn may_replace(to: &Path, steps: &[Step]) -> bool {
    steps.iter().any(|step| {
        inside(to, &step.to)
            && step
                .to
                .file_name()
                .is_some_and(|name| REPLACED.iter().any(|part| name == *part))
    })
}

fn compare(tree: &mut Tree, steps: &[Step]) -> Result<(), Stuck> {
    for item in &mut tree.files {
        let Ok(meta) = std::fs::symlink_metadata(&item.to) else {
            continue;
        };
        if meta.is_file() && meta.len() == item.len {
            item.there = close_in_time(meta.modified().ok(), item.modified)
                || same_content(&item.from, &item.to);
        }
        if !item.there && (!meta.is_file() || !may_replace(&item.to, steps)) {
            return Err(Stuck::Taken(item.to.clone()));
        }
    }
    for (_, to) in &tree.dirs {
        if std::fs::symlink_metadata(to).is_ok_and(|meta| !meta.is_dir()) {
            return Err(Stuck::Taken(to.clone()));
        }
    }
    for (_, to, points_at) in &tree.links {
        if std::fs::symlink_metadata(to).is_ok()
            && std::fs::read_link(to).ok().as_ref() != Some(points_at)
        {
            return Err(Stuck::Taken(to.clone()));
        }
    }
    Ok(())
}

fn rename_into(from: &Path, to: &Path, done: &mut Vec<Step>) -> std::io::Result<()> {
    if std::fs::symlink_metadata(to).is_err() {
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::rename(from, to)?;
        done.push(Step::new(from.to_path_buf(), to.to_path_buf()));
        return Ok(());
    }
    if from.is_dir() && !crate::platform::is_dir_link(from) {
        let entries: Vec<_> = std::fs::read_dir(from)?.collect::<Result<_, _>>()?;
        for entry in entries {
            rename_into(&entry.path(), &to.join(entry.file_name()), done)?;
        }
        return std::fs::remove_dir(from);
    }
    let aside = to.with_extension(format!("{PARTIAL}-old"));
    std::fs::rename(to, &aside)?;
    match std::fs::rename(from, to) {
        Ok(()) => {
            let _ = std::fs::remove_file(aside);
            done.push(Step::new(from.to_path_buf(), to.to_path_buf()));
            Ok(())
        }
        Err(error) => {
            let _ = std::fs::rename(aside, to);
            Err(error)
        }
    }
}

fn rename_back(done: &mut Vec<Step>) {
    while let Some(step) = done.pop() {
        if let Some(parent) = step.from.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::rename(&step.to, &step.from);
    }
}

fn copy_one(
    item: &Item,
    buffer: &mut [u8],
    done: &AtomicU64,
    halt: &AtomicBool,
) -> Result<(), Stuck> {
    let told =
        |what: &Path, error: std::io::Error| Stuck::Failed(format!("{}: {error}", what.display()));
    let partial = {
        let mut name = item.to.as_os_str().to_owned();
        name.push(".");
        name.push(PARTIAL);
        PathBuf::from(name)
    };
    let copied = (|| {
        let mut source = std::fs::File::open(&item.from).map_err(|e| told(&item.from, e))?;
        let mut target = std::fs::File::create(&partial).map_err(|e| told(&item.to, e))?;
        let mut written = 0u64;
        loop {
            if halt.load(Ordering::Relaxed) {
                return Err(Stuck::Stopped);
            }
            let n = source.read(buffer).map_err(|e| told(&item.from, e))?;
            if n == 0 {
                break;
            }
            target
                .write_all(&buffer[..n])
                .map_err(|e| told(&item.to, e))?;
            written += n as u64;
            done.fetch_add(n as u64, Ordering::Relaxed);
        }
        if written != item.len {
            return Err(Stuck::Failed(format!(
                "{} changed while it was being copied",
                item.from.display()
            )));
        }
        if let Some(at) = item.modified {
            let _ = target.set_modified(at);
        }
        if item.len >= FLUSH_FROM {
            target.sync_all().map_err(|e| told(&item.to, e))?;
        }
        drop(target);
        let there = std::fs::metadata(&partial).map_err(|e| told(&item.to, e))?;
        if there.len() != item.len {
            return Err(Stuck::Failed(format!(
                "{} did not arrive whole",
                item.to.display()
            )));
        }
        std::fs::rename(&partial, &item.to).map_err(|e| told(&item.to, e))?;
        if let Ok(meta) = std::fs::metadata(&item.from) {
            if cfg!(unix) || meta.permissions().readonly() {
                let _ = std::fs::set_permissions(&item.to, meta.permissions());
            }
        }
        Ok(())
    })();
    if copied.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    copied
}

fn copy_all(tree: Tree, total: u64, watch: &Watch) -> (Carried, Result<(), Stuck>) {
    let mut carried = Carried {
        files: tree.files.len() as u64,
        bytes: tree.files.iter().map(|item| item.len).sum(),
        ..Carried::default()
    };
    let make_dir = |dir: &Path, made: &mut Vec<PathBuf>| -> Result<(), Stuck> {
        let mut missing: Vec<&Path> = dir.ancestors().take_while(|d| !d.exists()).collect();
        missing.reverse();
        for dir in missing {
            std::fs::create_dir(dir)
                .map_err(|error| Stuck::Failed(format!("{}: {error}", dir.display())))?;
            made.push(dir.to_path_buf());
        }
        Ok(())
    };
    let mut prepared = Ok(());
    for dir in tree
        .dirs
        .iter()
        .map(|(_, to)| to.as_path())
        .chain(tree.files.iter().filter_map(|item| item.to.parent()))
        .chain(tree.links.iter().filter_map(|(_, to, _)| to.parent()))
    {
        prepared = make_dir(dir, &mut carried.made_dirs);
        if prepared.is_err() {
            break;
        }
    }
    if prepared.is_err() {
        carried.old = tree;
        return (carried, prepared);
    }
    let (done, next) = (AtomicU64::new(0), AtomicUsize::new(0));
    let halt = AtomicBool::new(false);
    let made = Mutex::new(Vec::new());
    let problem: Mutex<Option<Stuck>> = Mutex::new(None);
    let files = &tree.files;
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..WORKERS)
            .map(|_| {
                scope.spawn(|| {
                    let mut buffer = vec![0u8; CHUNK];
                    while !halt.load(Ordering::Relaxed) {
                        let Some(item) = files.get(next.fetch_add(1, Ordering::Relaxed)) else {
                            break;
                        };
                        if item.there {
                            continue;
                        }
                        match copy_one(item, &mut buffer, &done, &halt) {
                            Ok(()) => made.lock().unwrap().push(item.to.clone()),
                            Err(stuck) => {
                                halt.store(true, Ordering::Relaxed);
                                let mut first = problem.lock().unwrap();
                                if first.is_none() {
                                    *first = Some(stuck);
                                }
                            }
                        }
                    }
                })
            })
            .collect();
        while workers.iter().any(|worker| !worker.is_finished()) {
            (watch.moved)(done.load(Ordering::Relaxed), total);
            if (watch.stop)() && !halt.swap(true, Ordering::Relaxed) {
                *problem.lock().unwrap() = Some(Stuck::Stopped);
            }
            std::thread::sleep(Duration::from_millis(if total < 1 << 20 { 5 } else { 150 }));
        }
    });
    carried.made_files = made.into_inner().unwrap();
    if let Some(stuck) = problem.into_inner().unwrap() {
        carried.old = tree;
        return (carried, Err(stuck));
    }
    for (from, to, points_at) in &tree.links {
        if std::fs::symlink_metadata(to).is_ok() || !points_at.is_dir() {
            continue;
        }
        if let Err(error) = crate::platform::create_dir_link(points_at, to) {
            let told = Stuck::Failed(format!("{}: {error}", from.display()));
            carried.old = tree;
            return (carried, Err(told));
        }
        carried.made_links.push(to.clone());
    }
    (watch.moved)(total, total);
    carried.old = tree;
    (carried, Ok(()))
}

fn crosses_drives(error: &std::io::Error) -> bool {
    error.raw_os_error() == Some(if cfg!(windows) { 17 } else { 18 })
}

pub(crate) fn carry(steps: &[Step], copy_only: bool, watch: &Watch) -> Result<Carried, Stuck> {
    let steps: Vec<Step> = steps
        .iter()
        .filter(|step| std::fs::symlink_metadata(&step.from).is_ok())
        .cloned()
        .collect();
    if let Some(step) = steps
        .iter()
        .find(|step| inside(&step.to, &step.from) || inside(&step.from, &step.to))
    {
        return Err(Stuck::Failed(format!(
            "{} and {} are one inside the other",
            step.from.display(),
            step.to.display()
        )));
    }
    let mut tree = list(&steps)?;
    compare(&mut tree, &steps)?;
    let near = steps
        .iter()
        .all(|step| volume(&step.from) == volume(&step.to));
    if near && !copy_only {
        let mut renamed = Vec::new();
        let result = steps
            .iter()
            .try_for_each(|step| rename_into(&step.from, &step.to, &mut renamed));
        match result {
            Ok(()) => {
                return Ok(Carried {
                    renamed,
                    files: tree.files.len() as u64,
                    bytes: tree.files.iter().map(|item| item.len).sum(),
                    ..Carried::default()
                })
            }
            Err(error) => {
                rename_back(&mut renamed);
                if !crosses_drives(&error) {
                    return Err(Stuck::Failed(error.to_string()));
                }
            }
        }
    }
    let total: u64 = tree
        .files
        .iter()
        .filter(|item| !item.there)
        .map(|item| item.len)
        .sum();
    if let Some(free) = steps.first().and_then(|step| free_near(&step.to)) {
        if free < total.saturating_add(SPARE) {
            return Err(Stuck::NoRoom {
                need: total.saturating_add(SPARE),
                free,
            });
        }
    }
    let (carried, result) = copy_all(tree, total, watch);
    match result {
        Ok(()) => Ok(carried),
        Err(stuck) => {
            carried.undo();
            Err(stuck)
        }
    }
}

fn remove_one(path: &Path) -> bool {
    if std::fs::remove_file(path).is_ok() {
        return true;
    }
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return true;
    };
    let mut permissions = meta.permissions();
    if permissions.readonly() {
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        let _ = std::fs::set_permissions(path, permissions);
    }
    std::fs::remove_file(path).is_ok()
}

fn remove_many(files: &[&Path]) -> Vec<PathBuf> {
    let next = AtomicUsize::new(0);
    let left = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..WORKERS.min(files.len().max(1)) {
            scope.spawn(|| {
                while let Some(path) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if !remove_one(path) {
                        left.lock().unwrap().push(path.to_path_buf());
                    }
                }
            });
        }
    });
    left.into_inner().unwrap()
}

impl Carried {
    pub(crate) fn undo(mut self) {
        rename_back(&mut self.renamed);
        for link in &self.made_links {
            let _ = crate::platform::remove_dir_link(link);
        }
        let files: Vec<&Path> = self.made_files.iter().map(PathBuf::as_path).collect();
        remove_many(&files);
        for dir in self.made_dirs.iter().rev() {
            let _ = std::fs::remove_dir(dir);
        }
    }

    pub(crate) fn clear_old(&self) -> Vec<PathBuf> {
        for (from, _, _) in &self.old.links {
            if crate::platform::is_dir_link(from) {
                let _ = crate::platform::remove_dir_link(from);
            }
        }
        let files: Vec<&Path> = self
            .old
            .files
            .iter()
            .map(|item| item.from.as_path())
            .chain(self.old.partial.iter().map(PathBuf::as_path))
            .collect();
        let mut left = remove_many(&files);
        for wait in [1, 2, 4] {
            if left.is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_secs(wait));
            let again = left.clone();
            left = remove_many(&again.iter().map(PathBuf::as_path).collect::<Vec<_>>());
        }
        for (from, _) in self.old.dirs.iter().rev() {
            let _ = std::fs::remove_dir(from);
        }
        left
    }
}

pub(crate) fn clear_leftover(root: &Path) -> bool {
    let steps = [Step::new(root.to_path_buf(), root.to_path_buf())];
    if std::fs::symlink_metadata(root).is_err() {
        return true;
    }
    let Ok(old) = list(&steps) else {
        return false;
    };
    let carried = Carried {
        old,
        ..Carried::default()
    };
    carried.clear_old().is_empty() && std::fs::symlink_metadata(root).is_err()
}

pub(crate) fn drop_twins(old: &Path, new: &Path) {
    let Ok(entries) = std::fs::read_dir(old) else {
        return;
    };
    if same(old, new) || crate::platform::is_dir_link(old) {
        return;
    }
    for path in entries.flatten().map(|entry| entry.path()) {
        let twin = path.file_name().map(|name| new.join(name));
        if path.is_file() && twin.is_some_and(|twin| twin.is_file() && same_content(&path, &twin)) {
            let _ = std::fs::remove_file(&path);
        }
    }
    let _ = std::fs::remove_dir(old);
}

struct Swap {
    find: String,
    put: String,
    whole: bool,
}

pub(crate) struct Rewrite {
    swaps: Vec<Swap>,
}

impl Rewrite {
    pub(crate) fn new(steps: &[Step], names: &[(String, String)]) -> Rewrite {
        let mut swaps = Vec::new();
        for step in steps {
            let (from, to) = (
                step.from.to_string_lossy().into_owned(),
                step.to.to_string_lossy().into_owned(),
            );
            let mut spelled = vec![(from.clone(), to.clone())];
            if from.contains('\\') || to.contains('\\') {
                spelled.push((from.replace('\\', "\\\\"), to.replace('\\', "\\\\")));
                spelled.push((from.replace('\\', "/"), to.replace('\\', "/")));
            }
            for (find, put) in spelled {
                swaps.push(Swap {
                    find: find.to_ascii_lowercase(),
                    put,
                    whole: true,
                });
            }
        }
        for (find, put) in names {
            swaps.push(Swap {
                find: find.to_ascii_lowercase(),
                put: put.clone(),
                whole: false,
            });
        }
        swaps.retain(|swap| !swap.find.is_empty());
        swaps.sort_by_key(|swap| std::cmp::Reverse(swap.find.len()));
        Rewrite { swaps }
    }

    pub(crate) fn text(&self, text: &str) -> Option<String> {
        let low = text.to_ascii_lowercase();
        let mut hits: Vec<(usize, &Swap)> = Vec::new();
        for swap in &self.swaps {
            for (at, _) in low.match_indices(&swap.find) {
                let end = low[at + swap.find.len()..].chars().next();
                let ends = end.is_none_or(|c| "\\/\"'\r\n\t;,<>|\0".contains(c));
                if (!swap.whole || ends)
                    && !hits
                        .iter()
                        .any(|(b, s)| at < b + s.find.len() && *b < at + swap.find.len())
                {
                    hits.push((at, swap));
                }
            }
        }
        if hits.is_empty() {
            return None;
        }
        hits.sort_by_key(|(at, _)| *at);
        let mut out = String::with_capacity(text.len());
        let mut from = 0;
        for (at, swap) in hits {
            out.push_str(&text[from..at]);
            out.push_str(&swap.put);
            from = at + swap.find.len();
        }
        out.push_str(&text[from..]);
        Some(out)
    }

    pub(crate) fn value(&self, value: serde_json::Value) -> serde_json::Value {
        use serde_json::Value;
        match value {
            Value::String(text) => Value::String(self.text(&text).unwrap_or(text)),
            Value::Array(items) => {
                Value::Array(items.into_iter().map(|item| self.value(item)).collect())
            }
            Value::Object(map) => Value::Object(
                map.into_iter()
                    .map(|(key, item)| (self.text(&key).unwrap_or(key), self.value(item)))
                    .collect(),
            ),
            other => other,
        }
    }

    fn plan(&self, roots: &[PathBuf]) -> Vec<(PathBuf, Vec<u8>, String)> {
        let mut out = Vec::new();
        let mut open: Vec<PathBuf> = roots.to_vec();
        let mut seen = BTreeSet::new();
        while let Some(path) = open.pop() {
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if !seen.insert(path.clone()) || crate::platform::is_dir_link(&path) {
                continue;
            }
            if meta.is_dir() {
                open.extend(
                    std::fs::read_dir(&path)
                        .into_iter()
                        .flatten()
                        .flatten()
                        .map(|entry| entry.path()),
                );
                continue;
            }
            let readable = path.extension().is_some_and(|kind| {
                TEXT_KINDS
                    .iter()
                    .any(|known| kind.eq_ignore_ascii_case(known))
            });
            if !readable || meta.len() > TEXT_LIMIT {
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            let Some(new) = std::str::from_utf8(&bytes)
                .ok()
                .and_then(|text| self.text(text))
            else {
                continue;
            };
            out.push((path, bytes, new));
        }
        out
    }
}

#[derive(Default)]
pub(crate) struct Rewritten {
    files: Vec<(PathBuf, Vec<u8>)>,
    dirs: Vec<Step>,
}

impl Rewritten {
    pub(crate) fn count(&self) -> usize {
        self.files.len()
    }

    pub(crate) fn undo(&mut self) {
        while let Some(step) = self.dirs.pop() {
            let _ = std::fs::rename(&step.to, &step.from);
        }
        while let Some((path, bytes)) = self.files.pop() {
            let _ = put(&path, &bytes);
        }
    }
}

fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let partial = path.with_extension(PARTIAL);
    let result = std::fs::write(&partial, bytes).and_then(|()| std::fs::rename(&partial, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}

pub(crate) fn rewrite(
    how: &Rewrite,
    roots: &[PathBuf],
    dirs: &[Step],
    trash: &Path,
) -> Result<Rewritten, String> {
    let mut done = Rewritten::default();
    for (path, before, after) in how.plan(roots) {
        if let Err(error) = put(&path, after.as_bytes()) {
            done.undo();
            return Err(format!("{}: {error}", path.display()));
        }
        done.files.push((path, before));
    }
    for step in dirs {
        if !step.from.is_dir() || same(&step.from, &step.to) {
            continue;
        }
        let cleared = if std::fs::symlink_metadata(&step.to).is_ok() {
            let stamp = SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let aside = trash.join(format!("records-{stamp}"));
            std::fs::create_dir_all(trash).and_then(|()| std::fs::rename(&step.to, &aside))
        } else {
            Ok(())
        };
        if let Err(error) = cleared.and_then(|()| std::fs::rename(&step.from, &step.to)) {
            done.undo();
            return Err(format!("{}: {error}", step.from.display()));
        }
        done.dirs.push(step.clone());
    }
    Ok(done)
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct Drive {
    pub root: String,
    pub name: Option<String>,
    pub free: u64,
    pub total: u64,
    pub media: Option<&'static str>,
    pub system: bool,
    pub folder: String,
}

pub(crate) fn drives() -> Vec<Drive> {
    let mut found = crate::platform::drives();
    found.retain(|drive| drive.total >= SMALLEST);
    found
}

pub(crate) fn suggest(drives: &[Drive], last: Option<&Path>, main: &Path) -> PathBuf {
    let of = |place: &Path| {
        drives
            .iter()
            .filter(|drive| inside(place, Path::new(&drive.root)))
            .max_by_key(|drive| drive.root.len())
    };
    if let Some(last) = last {
        if of(last).is_some_and(|drive| drive.free >= COMFORT / 2) {
            return last.to_path_buf();
        }
    }
    match of(main) {
        None => return main.to_path_buf(),
        Some(drive) if drive.free >= COMFORT => return main.to_path_buf(),
        Some(_) => {}
    }
    let roomiest = |wanted: &dyn Fn(&Drive) -> bool| {
        drives
            .iter()
            .filter(|drive| wanted(drive))
            .max_by_key(|drive| drive.free)
    };
    let best = roomiest(&|drive| drive.media != Some("HDD") && drive.free >= COMFORT)
        .or_else(|| roomiest(&|_| true));
    match best {
        Some(drive) if !inside(main, Path::new(&drive.root)) => PathBuf::from(&drive.folder),
        _ => main.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-places-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn quiet() -> Watch<'static> {
        Watch {
            stop: &|| false,
            moved: &|_, _| {},
        }
    }

    fn port(root: &Path) -> Vec<Step> {
        let (old, new) = (root.join("old"), root.join("new"));
        write(&old.join("target/a_b/app/port.exe"), b"program");
        write(&old.join("cache/a_b/shaders/one.bin"), &[1; 5000]);
        write(&old.join("cache/a_b/empty.bin"), b"");
        std::fs::create_dir_all(old.join("cache/a_b/nothing")).unwrap();
        ["target", "cache", "kept"]
            .iter()
            .map(|part| Step::new(old.join(part).join("a_b"), new.join(part).join("a_b")))
            .collect()
    }

    #[test]
    fn a_port_moves_by_copy_and_the_old_files_go_only_when_told() {
        let root = temp("copy");
        let steps = port(&root);
        let seen = Mutex::new(Vec::new());
        let carried = carry(
            &steps,
            true,
            &Watch {
                stop: &|| false,
                moved: &|done, total| seen.lock().unwrap().push((done, total)),
            },
        )
        .unwrap();
        assert_eq!((carried.files, carried.bytes), (3, 5007));
        assert_eq!(seen.lock().unwrap().last(), Some(&(5007, 5007)));
        let new = root.join("new");
        assert_eq!(
            std::fs::read(new.join("target/a_b/app/port.exe")).unwrap(),
            b"program"
        );
        assert!(new.join("cache/a_b/nothing").is_dir());
        assert!(new.join("cache/a_b/empty.bin").is_file());
        assert!(root.join("old/cache/a_b/shaders/one.bin").is_file());
        let (before, after) = (
            std::fs::metadata(root.join("old/cache/a_b/shaders/one.bin")).unwrap(),
            std::fs::metadata(new.join("cache/a_b/shaders/one.bin")).unwrap(),
        );
        assert!(close_in_time(before.modified().ok(), after.modified().ok()));
        assert!(carried.clear_old().is_empty());
        assert!(!root.join("old/cache/a_b").exists());
        assert!(!root.join("old/target/a_b").exists());
        assert!(root.join("old/cache").is_dir());
        assert!(new.join("cache/a_b/shaders/one.bin").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_move_on_one_drive_renames_and_can_go_back() {
        let root = temp("rename");
        let steps = port(&root);
        let carried = carry(&steps, false, &quiet()).unwrap();
        assert!(!carried.renamed.is_empty());
        assert!(root.join("new/target/a_b/app/port.exe").is_file());
        assert!(!root.join("old/target/a_b").exists());
        carried.undo();
        assert!(root.join("old/target/a_b/app/port.exe").is_file());
        assert!(root.join("old/cache/a_b/shaders/one.bin").is_file());
        assert!(!root.join("new/target/a_b").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_stopped_copy_leaves_the_old_place_whole_and_the_new_one_clean() {
        let root = temp("stop");
        let steps = port(&root);
        write(
            &root.join("old/cache/a_b/big.bin"),
            &vec![7u8; 3 * CHUNK + 11],
        );
        let stuck = carry(
            &steps,
            true,
            &Watch {
                stop: &|| true,
                moved: &|_, _| {},
            },
        );
        if let Err(stuck) = stuck {
            assert_eq!(stuck, Stuck::Stopped);
            assert!(!root.join("new").exists());
        }
        assert!(root.join("old/cache/a_b/big.bin").is_file());
        assert!(root.join("old/target/a_b/app/port.exe").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn files_already_in_the_new_place_are_never_overwritten() {
        let root = temp("taken");
        let steps = port(&root);
        let theirs = root.join("new/target/a_b/app/port.exe");
        write(&theirs, b"another program");
        for copy_only in [true, false] {
            assert_eq!(
                carry(&steps, copy_only, &quiet()).err(),
                Some(Stuck::Taken(theirs.clone()))
            );
        }
        assert_eq!(std::fs::read(&theirs).unwrap(), b"another program");
        assert!(root.join("old/target/a_b/app/port.exe").is_file());
        assert!(!root.join("new/cache").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_second_try_reuses_what_the_first_one_brought() {
        let root = temp("again");
        let steps = port(&root);
        carry(&steps, true, &quiet()).unwrap();
        let total = AtomicU64::new(9);
        let carried = carry(
            &steps,
            true,
            &Watch {
                stop: &|| false,
                moved: &|_, all| total.store(all, Ordering::Relaxed),
            },
        )
        .unwrap();
        assert_eq!(total.load(Ordering::Relaxed), 0);
        carried.undo();
        assert!(root.join("new/target/a_b/app/port.exe").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_main_folder_merges_with_a_cache_that_moved_earlier() {
        let root = temp("merge");
        let (old, new) = (root.join("old"), root.join("new"));
        write(&old.join("cache/github/list.json"), b"fresh list");
        write(&new.join("cache/github/list.json"), b"old");
        write(&new.join("cache/a_b/shaders.bin"), b"shaders");
        for copy_only in [true, false] {
            write(&old.join("cache/menu-keys.json"), b"{}");
            let steps = [Step::new(old.join("cache"), new.join("cache"))];
            let carried = carry(&steps, copy_only, &quiet()).unwrap();
            assert_eq!(
                std::fs::read(new.join("cache/github/list.json")).unwrap(),
                b"fresh list"
            );
            assert!(new.join("cache/a_b/shaders.bin").is_file());
            assert!(new.join("cache/menu-keys.json").is_file());
            carried.clear_old();
            assert!(!old.join("cache").exists());
            write(&old.join("cache/github/list.json"), b"fresh list");
            let _ = std::fs::remove_file(new.join("cache/menu-keys.json"));
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_cannot_move_into_itself() {
        let root = temp("inside");
        write(&root.join("old/repos/a/x"), b"x");
        let steps = [Step::new(root.join("old"), root.join("old/deeper"))];
        assert!(matches!(
            carry(&steps, true, &quiet()),
            Err(Stuck::Failed(_))
        ));
        assert!(root.join("old/repos/a/x").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn folder_links_stay_links_and_what_they_point_to_stays() {
        let root = temp("links");
        let theirs = root.join("theirs");
        write(&theirs.join("big.bin"), b"data");
        let (old, new) = (root.join("old/repos"), root.join("new/repos"));
        std::fs::create_dir_all(&old).unwrap();
        crate::platform::create_dir_link(&theirs, &old.join("adopted")).unwrap();
        write(&old.join("inner/real/file.txt"), b"in");
        crate::platform::create_dir_link(&old.join("inner/real"), &old.join("own")).unwrap();
        let steps = [Step::new(old.clone(), new.clone())];
        let carried = carry(&steps, true, &quiet()).unwrap();
        assert!(crate::platform::is_dir_link(&new.join("adopted")));
        assert!(carried.clear_old().is_empty());
        assert!(!old.exists());
        assert!(theirs.join("big.bin").is_file());
        assert_eq!(std::fs::read(new.join("adopted/big.bin")).unwrap(), b"data");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn read_only_files_move_and_the_old_ones_can_go() {
        let root = temp("readonly");
        let from = root.join("old/repos/a/.git/objects/pack.idx");
        write(&from, b"object");
        let mut permissions = std::fs::metadata(&from).unwrap().permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&from, permissions).unwrap();
        let steps = [Step::new(root.join("old/repos"), root.join("new/repos"))];
        let carried = carry(&steps, true, &quiet()).unwrap();
        let to = root.join("new/repos/a/.git/objects/pack.idx");
        assert!(std::fs::metadata(&to).unwrap().permissions().readonly());
        assert!(carried.clear_old().is_empty());
        assert!(!from.exists());
        assert!(remove_one(&to));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn records_written_again_under_the_old_name_go_only_when_the_new_place_has_them() {
        let root = temp("twins");
        let (old, new) = (root.join("vodka-old"), root.join("vodka-new"));
        write(&old.join("czft.json"), b"same");
        write(&new.join("czft.json"), b"same");
        write(&new.join("vise.json"), b"kept");
        drop_twins(&old, &new);
        assert!(!old.exists());
        assert!(new.join("czft.json").is_file() && new.join("vise.json").is_file());
        write(&old.join("czft.json"), b"other");
        write(&old.join("mine.json"), b"mine");
        drop_twins(&old, &new);
        assert!(old.join("czft.json").is_file() && old.join("mine.json").is_file());
        drop_twins(&new, &new);
        assert!(new.join("vise.json").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_leftover_folder_goes_without_touching_what_its_links_point_to() {
        let root = temp("leftover");
        write(&root.join("theirs/a.bin"), b"keep");
        write(&root.join("old/cache/a_b/x/y.bin"), b"go");
        crate::platform::create_dir_link(&root.join("theirs"), &root.join("old/cache/a_b/link"))
            .unwrap();
        write(
            &root.join("old/cache/a_b/shaders/two.bin.dvr-part"),
            &[2; 40],
        );
        assert!(clear_leftover(&root.join("old/cache/a_b")));
        assert!(!root.join("old/cache/a_b").exists());
        assert!(root.join("theirs/a.bin").is_file());
        assert!(clear_leftover(&root.join("never")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    fn swap() -> Rewrite {
        Rewrite::new(
            &[
                Step::new(
                    PathBuf::from(r"C:\Users\me\AppData\Local\DVR Launcher\target\a_b"),
                    PathBuf::from(r"F:\DVR Launcher\target\a_b"),
                ),
                Step::new(
                    PathBuf::from(r"C:\Users\me\AppData\Local\DVR Launcher\cache\a_b"),
                    PathBuf::from(r"F:\DVR Launcher\cache\a_b"),
                ),
            ],
            &[("vodka-0011aa".into(), "vodka-ff22bb".into())],
        )
    }

    #[cfg(windows)]
    #[test]
    fn records_follow_the_port_in_every_spelling() {
        let swap = swap();
        for (before, after) in [
            (
                r#""C:\\Users\\me\\AppData\\Local\\DVR Launcher\\target\\a_b\\app\\x.dll""#,
                r#""F:\\DVR Launcher\\target\\a_b\\app\\x.dll""#,
            ),
            (
                r"root=c:\users\ME\appdata\local\dvr launcher\target\a_b\app",
                r"root=F:\DVR Launcher\target\a_b\app",
            ),
            (
                "C:/Users/me/AppData/Local/DVR Launcher/target/a_b",
                "F:/DVR Launcher/target/a_b",
            ),
            (
                "one C:/Users/me/AppData/Local/DVR Launcher/cache/a_b/s; two vodka-0011aa end",
                "one F:/DVR Launcher/cache/a_b/s; two vodka-ff22bb end",
            ),
        ] {
            assert_eq!(swap.text(before).as_deref(), Some(after));
        }
        for untouched in [
            r"C:\Users\me\AppData\Local\DVR Launcher\target\a_b2\app",
            r"C:\Users\me\AppData\Local\DVR Launcher\target\other",
            "عربي بلا مسار",
        ] {
            assert_eq!(swap.text(untouched), None, "{untouched}");
        }
        assert_eq!(
            swap.text("\u{645}\u{633}\u{627}\u{631} C:/Users/me/AppData/Local/DVR Launcher/target/a_b/\u{645}\u{648}\u{62f}")
                .as_deref(),
            Some("\u{645}\u{633}\u{627}\u{631} F:/DVR Launcher/target/a_b/\u{645}\u{648}\u{62f}")
        );
    }

    #[cfg(windows)]
    #[test]
    fn records_are_rewritten_on_disk_and_can_be_put_back() {
        let root = temp("records");
        let mods = root.join("dvr-mods");
        let text = r#"{"files":["C:\\Users\\me\\AppData\\Local\\DVR Launcher\\target\\a_b\\x.dll"],"port":"vodka-0011aa"}"#;
        write(&mods.join("vodka-0011aa/menu.json"), text.as_bytes());
        write(&mods.join("vodka-0011aa/notes.log"), text.as_bytes());
        write(&mods.join("vodka-ff22bb/stale.json"), b"{}");
        let dirs = [Step::new(
            mods.join("vodka-0011aa"),
            mods.join("vodka-ff22bb"),
        )];
        let mut done = rewrite(
            &swap(),
            std::slice::from_ref(&mods),
            &dirs,
            &root.join("trash"),
        )
        .unwrap();
        assert_eq!(done.count(), 1);
        let moved = std::fs::read_to_string(mods.join("vodka-ff22bb/menu.json")).unwrap();
        assert_eq!(
            moved,
            r#"{"files":["F:\\DVR Launcher\\target\\a_b\\x.dll"],"port":"vodka-ff22bb"}"#
        );
        assert!(!mods.join("vodka-ff22bb/stale.json").exists());
        assert_eq!(
            std::fs::read_to_string(mods.join("vodka-ff22bb/notes.log")).unwrap(),
            text
        );
        done.undo();
        assert_eq!(
            std::fs::read_to_string(mods.join("vodka-0011aa/menu.json")).unwrap(),
            text
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn a_path_follows_the_deepest_step() {
        let steps = [
            Step::new(PathBuf::from(r"C:\ws"), PathBuf::from(r"D:\ws")),
            Step::new(PathBuf::from(r"C:\ws\cache"), PathBuf::from(r"E:\c")),
        ];
        assert_eq!(
            rebased(Path::new(r"c:\WS\cache\a\b"), &steps),
            Some(PathBuf::from(r"E:\c\a\b"))
        );
        assert_eq!(
            rebased(Path::new(r"C:\ws"), &steps),
            Some(PathBuf::from(r"D:\ws"))
        );
        assert_eq!(rebased(Path::new(r"C:\ws2\a"), &steps), None);
        assert_eq!(
            folder_for(Path::new(r"F:\")),
            PathBuf::from(r"F:\").join(crate::brand::FOLDER)
        );
        assert_eq!(
            folder_for(&PathBuf::from(r"F:\").join(crate::brand::FOLDER)),
            PathBuf::from(r"F:\").join(crate::brand::FOLDER)
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_new_port_goes_where_there_is_room() {
        let drive = |root: &str, free: u64, media: &'static str| Drive {
            root: root.into(),
            name: None,
            free: free * 1_000_000_000,
            total: 1_000_000_000_000,
            media: Some(media),
            system: root == r"C:\",
            folder: format!(r"{root}DVR Launcher"),
        };
        let main = Path::new(r"C:\Users\me\AppData\Local\DVR Launcher");
        let full = [
            drive(r"C:\", 45, "SSD"),
            drive(r"D:\", 900, "HDD"),
            drive(r"F:\", 456, "SSD"),
        ];
        assert_eq!(
            suggest(&full, None, main),
            PathBuf::from(r"F:\DVR Launcher")
        );
        let roomy = [drive(r"C:\", 300, "SSD"), drive(r"F:\", 456, "SSD")];
        assert_eq!(suggest(&roomy, None, main), main);
        let last = Path::new(r"D:\Games\DVR Launcher");
        assert_eq!(suggest(&full, Some(last), main), last);
        assert_eq!(suggest(&roomy, Some(last), main), main);
        assert_eq!(suggest(&[], None, main), main);
        assert_eq!(suggest(&[drive(r"C:\", 5, "SSD")], None, main), main);
    }

    #[test]
    fn every_folder_the_launcher_writes_moves_with_it() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let find = regex::Regex::new(
            r#"\b(?:workspace\(\)|workspace|ws)\s*\.join\("([^"/.]+(?:\.txt)?)"\)"#,
        )
        .unwrap();
        let elsewhere = [
            "updates",
            "controls",
            "trash",
            "System32",
            "SysWOW64",
            "scripts",
            "patches",
            "rust-toolchain",
        ];
        let mut open = vec![src];
        let mut missing = BTreeSet::new();
        while let Some(path) = open.pop() {
            if path.is_dir() {
                open.extend(
                    std::fs::read_dir(&path)
                        .unwrap()
                        .flatten()
                        .map(|e| e.path()),
                );
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).unwrap();
                for found in find.captures_iter(&text) {
                    let name = found[1].to_string();
                    if !PARTS.contains(&name.as_str()) && !elsewhere.contains(&name.as_str()) {
                        missing.insert(name);
                    }
                }
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }
}
