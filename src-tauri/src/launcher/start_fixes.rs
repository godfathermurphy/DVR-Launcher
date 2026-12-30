use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum RunCli {
    Victory,
    GameDir { console: bool, repo: bool },
}

pub(super) fn names_console_titles(bytes: &[u8]) -> bool {
    ["game_scarlett_master", "Xbox Series", "D3D12SDKVersion"]
        .iter()
        .any(|needle| {
            bytes
                .windows(needle.len())
                .any(|window| window == needle.as_bytes())
        })
}

fn names_flag(help: &str, flag: &str) -> bool {
    help.split(|c: char| c.is_whitespace() || matches!(c, ',' | '=' | '[' | ']' | '<'))
        .any(|word| word == flag)
}

pub(super) fn run_cli(run_help: &str) -> Option<RunCli> {
    if names_flag(run_help, "--execute") {
        Some(RunCli::Victory)
    } else if names_flag(run_help, "--game-dir") {
        Some(RunCli::GameDir {
            console: names_flag(run_help, "--console"),
            repo: names_flag(run_help, "--repo"),
        })
    } else {
        None
    }
}

pub(super) fn game_dir_args(
    console: bool,
    repo: bool,
    game_dir: &Path,
    series_s: bool,
    source: Option<&Path>,
) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec!["run".into(), "--game-dir".into(), game_dir.into()];
    if console && series_s {
        args.extend(["--console".into(), "series-s".into()]);
    }
    if let Some(source) = source.filter(|_| repo) {
        args.extend(["--repo".into(), source.into()]);
    }
    args
}

pub(super) fn dlss_preset(value: &str) -> Option<&'static str> {
    value
        .trim()
        .eq_ignore_ascii_case("auto")
        .then_some("default")
}

fn is_inside(inner: &Path, outer: &Path) -> bool {
    if outer.as_os_str().is_empty() {
        return false;
    }
    let norm = |path: &Path| -> Vec<String> {
        path.components()
            .filter(|component| !matches!(component, std::path::Component::CurDir))
            .map(|component| {
                let text = component.as_os_str().to_string_lossy().into_owned();
                if cfg!(windows) {
                    text.to_lowercase()
                } else {
                    text
                }
            })
            .collect()
    };
    let (inner, outer) = (norm(inner), norm(outer));
    inner.len() >= outer.len() && inner[..outer.len()] == outer[..]
}

pub(super) fn cache_outside_game(
    cache: PathBuf,
    game_dir: &Path,
    fallbacks: &[PathBuf],
) -> PathBuf {
    if !is_inside(&cache, game_dir) {
        return cache;
    }
    fallbacks
        .iter()
        .find(|fallback| !is_inside(fallback, game_dir))
        .cloned()
        .unwrap_or(cache)
}

fn same_place(a: &Path, b: &Path) -> bool {
    is_inside(a, b) && is_inside(b, a)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum CacheFamily {
    Larp,
    Victory,
}

impl CacheFamily {
    pub(crate) fn of(program: &Path) -> CacheFamily {
        use crate::dvr_mod_install::Family;
        if Family::of(program).is_some_and(Family::native_loader)
            || crate::launch_profile::for_program(program).is_some()
        {
            CacheFamily::Larp
        } else {
            CacheFamily::Victory
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CachePlaces {
    pub(crate) local: Option<PathBuf>,
    pub(crate) roaming: Option<PathBuf>,
    pub(crate) victory: Option<PathBuf>,
    pub(crate) americas: Option<PathBuf>,
}

const PLACES_KEPT: Duration = Duration::from_secs(30);

impl CachePlaces {
    fn here() -> CachePlaces {
        let var = |name: &str| {
            std::env::var_os(name)
                .map(PathBuf::from)
                .filter(|dir| dir.is_absolute())
        };
        let local = var("LOCALAPPDATA");
        let americas = local.as_deref().and_then(|local| {
            read_json(&local.join("AmericasLauncher").join("config.json"))
                .and_then(|config| json_path(&config["CustomCacheDir"], None))
        });
        CachePlaces {
            roaming: var("APPDATA"),
            victory: var("VICTORY_CACHE_DIR"),
            americas,
            local,
        }
    }

    pub(crate) fn now() -> CachePlaces {
        static KNOWN: Mutex<Option<(Instant, CachePlaces)>> = Mutex::new(None);
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((at, places)) = known.as_ref() {
            if at.elapsed() < PLACES_KEPT {
                return places.clone();
            }
        }
        let places = CachePlaces::here();
        *known = Some((Instant::now(), places.clone()));
        places
    }
}

fn read_json(file: &Path) -> Option<serde_json::Value> {
    let meta = std::fs::metadata(file).ok()?;
    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return None;
    }
    let text = std::fs::read_to_string(file).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn json_path(value: &serde_json::Value, base: Option<&Path>) -> Option<PathBuf> {
    let text = value.as_str()?.trim();
    if text.is_empty() {
        return None;
    }
    let path = PathBuf::from(text);
    match base {
        Some(base) if path.is_relative() => Some(base.join(path)),
        _ => path.is_absolute().then_some(path),
    }
}

const LAUNCHER_PROFILES: &[&str] = &[
    "app.skuza.vodka",
    "app.tequila.launcher",
    "app.vglalala.vodka-rdna",
    "app.mandy.launcher",
];

fn profile_cache(base: &Path, program: &Path, portable: bool) -> Option<PathBuf> {
    let config = read_json(&base.join("launcher-config.json"))?;
    let paths = &config["paths"];
    let chosen = json_path(&paths["larpExe"], Some(base))
        .or_else(|| json_path(&paths["leonidaExe"], Some(base)));
    match chosen {
        Some(exe) if !same_place(&exe, program) => return None,
        None if !portable => return None,
        _ => {}
    }
    Some(json_path(&paths["cacheDir"], Some(base)).unwrap_or_else(|| base.join("cache")))
}

pub(crate) fn larp_cache_beside(game_dir: &Path) -> Option<PathBuf> {
    let name = game_dir.file_name()?;
    let parent = game_dir
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())?;
    let mut folder = name.to_os_string();
    folder.push(".larp-cache");
    Some(parent.join(folder))
}

pub(crate) fn family_caches(
    program: &Path,
    beside: PathBuf,
    game_dir: &Path,
    places: &CachePlaces,
) -> Vec<PathBuf> {
    let mut list = vec![beside];
    match CacheFamily::of(program) {
        CacheFamily::Larp => {
            let dir = program.parent().unwrap_or(Path::new(""));
            let mut bases = vec![(dir.to_path_buf(), true)];
            let root = crate::elsewhere::port_root(program);
            if root != dir {
                bases.push((root, true));
            }
            if let Some(roaming) = &places.roaming {
                bases.extend(
                    LAUNCHER_PROFILES
                        .iter()
                        .map(|name| (roaming.join(name), false)),
                );
            }
            list.extend(
                bases
                    .iter()
                    .filter_map(|(base, portable)| profile_cache(base, program, *portable)),
            );
            list.extend(larp_cache_beside(game_dir));
            let own = crate::launch_profile::for_program(program)
                .filter(|profile| profile.id == "mandy")
                .map_or("larp", |profile| profile.program);
            list.extend(
                places
                    .local
                    .as_ref()
                    .map(|local| local.join(own).join("cache")),
            );
        }
        CacheFamily::Victory => {
            list.extend(places.victory.clone());
            list.extend(places.americas.clone());
            list.extend(
                places
                    .local
                    .as_ref()
                    .map(|local| local.join("victory").join("cache")),
            );
        }
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for dir in list {
        if dir.is_dir() && !out.iter().any(|known| same_place(known, &dir)) {
            out.push(dir);
        }
    }
    out
}

const DVR_MARKS: &[&str] = &[
    "launcher-version.txt",
    super::PREPARED_MARK,
    super::SHADERS_AHEAD_MARK,
    super::PRELOADED_MARK,
    super::PIPELINES_WARMED_MARK,
    crate::native_engine::PREPARED_MARK,
];

fn dvr_mark(name: &std::ffi::OsStr) -> bool {
    DVR_MARKS.iter().any(|mark| name.eq_ignore_ascii_case(mark))
}

pub(crate) fn cache_has_work(dir: &Path) -> bool {
    fn finds(dir: &Path, depth: u8) -> bool {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return false;
        };
        entries.flatten().any(|entry| {
            let Ok(kind) = entry.file_type() else {
                return false;
            };
            if kind.is_dir() {
                depth > 0 && finds(&entry.path(), depth - 1)
            } else {
                kind.is_file()
                    && !dvr_mark(&entry.file_name())
                    && entry.metadata().is_ok_and(|meta| meta.len() > 0)
            }
        })
    }
    finds(dir, 8)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Tally {
    pub(crate) files: u64,
    pub(crate) bytes: u64,
}

pub(crate) fn tally(dir: &Path) -> std::io::Result<Tally> {
    let mut found = Tally::default();
    let mut open = vec![dir.to_path_buf()];
    while let Some(next) = open.pop() {
        for entry in std::fs::read_dir(&next)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                open.push(entry.path());
            } else if kind.is_file() {
                found.files += 1;
                found.bytes += entry.metadata()?.len();
            }
        }
    }
    Ok(found)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum How {
    Move,
    Copy,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TakeError {
    Gone,
    InUse,
    OtherDrive,
    NoRoom { need: u64, free: u64 },
    Stopped,
    Changed,
    Full,
    Failed(String),
}

impl From<std::io::Error> for TakeError {
    fn from(error: std::io::Error) -> Self {
        let full = if cfg!(windows) { [112, 39] } else { [28, 28] };
        if error
            .raw_os_error()
            .is_some_and(|code| full.contains(&code))
        {
            TakeError::Full
        } else {
            TakeError::Failed(error.to_string())
        }
    }
}

pub(crate) const COPY_SPARE: u64 = 1 << 30;

pub(crate) fn room_for(need: u64, free: Option<u64>) -> Result<(), TakeError> {
    match free {
        Some(free) if free < need.saturating_add(COPY_SPARE) => {
            Err(TakeError::NoRoom { need, free })
        }
        _ => Ok(()),
    }
}

#[cfg(windows)]
fn volume_of(path: &Path) -> Option<String> {
    use std::path::{Component, Prefix};
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return None;
    };
    Some(match prefix.kind() {
        Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
            char::from(letter).to_ascii_lowercase().to_string()
        }
        Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => format!(
            "\\\\{}\\{}",
            server.to_string_lossy(),
            share.to_string_lossy()
        )
        .to_lowercase(),
        _ => prefix.as_os_str().to_string_lossy().to_lowercase(),
    })
}

#[cfg(unix)]
fn volume_of(path: &Path) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    path.ancestors()
        .find_map(|dir| std::fs::metadata(dir).ok())
        .map(|meta| meta.dev().to_string())
}

#[cfg(not(any(windows, unix)))]
fn volume_of(_: &Path) -> Option<String> {
    None
}

pub(crate) fn same_drive(a: &Path, b: &Path) -> bool {
    matches!((volume_of(a), volume_of(b)), (Some(x), Some(y)) if x == y)
}

pub(crate) struct Take<'a> {
    pub(crate) from: &'a Path,
    pub(crate) to: &'a Path,
    pub(crate) how: How,
    pub(crate) same_drive: bool,
    pub(crate) free: Option<u64>,
}

pub(crate) struct Watch<'a> {
    pub(crate) stop: &'a dyn Fn() -> bool,
    pub(crate) copied: &'a mut dyn FnMut(u64, u64),
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Taken {
    pub(crate) tally: Tally,
    pub(crate) links: u64,
}

const COPY_CHUNK: usize = 4 << 20;

fn sibling(to: &Path, suffix: &str) -> Result<PathBuf, TakeError> {
    let name = to
        .file_name()
        .ok_or_else(|| TakeError::Failed(format!("{} has no folder name", to.display())))?;
    let mut name = name.to_os_string();
    name.push(".");
    name.push(suffix);
    Ok(to.with_file_name(name))
}

fn leftovers(to: &Path) -> Result<(PathBuf, PathBuf), TakeError> {
    Ok((sibling(to, "dvr-copy")?, sibling(to, "dvr-empty")?))
}

fn put_back(aside: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::symlink_metadata(aside).is_err() {
        return Ok(());
    }
    if std::fs::symlink_metadata(to).is_ok() {
        let _ = remove_bare(aside);
        Ok(())
    } else {
        std::fs::rename(aside, to)
    }
}

fn crosses_drives(error: &std::io::Error) -> bool {
    error.raw_os_error() == Some(if cfg!(windows) { 17 } else { 18 })
}

pub(crate) fn take(job: &Take<'_>, watch: &mut Watch<'_>) -> Result<Taken, TakeError> {
    let (from, to) = (job.from, job.to);
    if !from.is_dir() || !cache_has_work(from) {
        return Err(TakeError::Gone);
    }
    if crate::platform::is_dir_link(to) || cache_has_work(to) {
        return Err(TakeError::InUse);
    }
    if is_inside(to, from) || is_inside(from, to) {
        return Err(TakeError::Gone);
    }
    if job.how == How::Move && !job.same_drive {
        return Err(TakeError::OtherDrive);
    }
    let before = tally(from)?;
    if job.how == How::Copy {
        room_for(before.bytes, job.free)?;
    }
    let parent = to
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .ok_or_else(|| TakeError::Failed(format!("{} has no parent folder", to.display())))?;
    std::fs::create_dir_all(parent)?;
    let (temp, aside) = leftovers(to)?;
    remove_ours(&temp)?;
    put_back(&aside, to)?;
    match job.how {
        How::Move => {
            swap_in(from, to, &aside)?;
            Ok(Taken {
                tally: before,
                links: 0,
            })
        }
        How::Copy => {
            let copied = copy_tree(from, &temp, before.bytes, watch).and_then(|(made, links)| {
                let (written, now) = (tally(&temp)?, tally(from)?);
                if made != before || written != before || now != before {
                    Err(TakeError::Changed)
                } else if (watch.stop)() {
                    Err(TakeError::Stopped)
                } else {
                    Ok(links)
                }
            });
            match copied.and_then(|links| swap_in(&temp, to, &aside).map(|()| links)) {
                Ok(links) => Ok(Taken {
                    tally: before,
                    links,
                }),
                Err(error) => {
                    let _ = remove_ours(&temp);
                    Err(error)
                }
            }
        }
    }
}

fn swap_in(from: &Path, to: &Path, aside: &Path) -> Result<(), TakeError> {
    let parked = std::fs::symlink_metadata(to).is_ok();
    if parked {
        std::fs::rename(to, aside)?;
    }
    if let Err(error) = std::fs::rename(from, to) {
        if parked {
            let _ = std::fs::rename(aside, to);
        }
        return Err(if crosses_drives(&error) {
            TakeError::OtherDrive
        } else {
            error.into()
        });
    }
    if parked {
        let _ = remove_bare(aside);
    }
    Ok(())
}

fn copy_tree(
    from: &Path,
    to: &Path,
    total: u64,
    watch: &mut Watch<'_>,
) -> Result<(Tally, u64), TakeError> {
    std::fs::create_dir(to)?;
    let mut buffer = vec![0; COPY_CHUNK];
    let mut made = Tally::default();
    let mut links = 0;
    let mut open = vec![(from.to_path_buf(), to.to_path_buf())];
    while let Some((source, target)) = open.pop() {
        for entry in std::fs::read_dir(&source)? {
            if (watch.stop)() {
                return Err(TakeError::Stopped);
            }
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = target.join(entry.file_name());
            if kind.is_dir() {
                std::fs::create_dir(&path)?;
                open.push((entry.path(), path));
            } else if kind.is_file() {
                made.bytes +=
                    copy_file(&entry.path(), &path, &mut buffer, made.bytes, total, watch)?;
                made.files += 1;
            } else {
                links += 1;
            }
        }
    }
    Ok((made, links))
}

fn copy_file(
    from: &Path,
    to: &Path,
    buffer: &mut [u8],
    before: u64,
    total: u64,
    watch: &mut Watch<'_>,
) -> Result<u64, TakeError> {
    let mut source = std::fs::File::open(from)?;
    let modified = source.metadata().and_then(|meta| meta.modified()).ok();
    let mut target = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)?;
    let mut written = 0u64;
    loop {
        if (watch.stop)() {
            return Err(TakeError::Stopped);
        }
        let read = match source.read(buffer) {
            Ok(0) => break,
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.into()),
        };
        target.write_all(&buffer[..read])?;
        written += read as u64;
        (watch.copied)(before + written, total);
    }
    target.flush()?;
    if let Some(modified) = modified {
        let _ = target.set_modified(modified);
    }
    Ok(written)
}

fn remove_ours(path: &Path) -> std::io::Result<()> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if meta.file_type().is_symlink() || crate::platform::is_reparse_point(&meta) {
        return std::fs::remove_file(path).or_else(|_| std::fs::remove_dir(path));
    }
    if !meta.is_dir() {
        return std::fs::remove_file(path);
    }
    for entry in std::fs::read_dir(path)? {
        remove_ours(&entry?.path())?;
    }
    std::fs::remove_dir(path)
}

fn remove_bare(dir: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let meta = std::fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() || crate::platform::is_reparse_point(&meta) {
            std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir(&path))?;
        } else if meta.is_dir() {
            remove_bare(&path)?;
        } else if meta.len() == 0 || dvr_mark(&entry.file_name()) {
            std::fs::remove_file(&path)?;
        }
    }
    std::fs::remove_dir(dir)
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct CacheSource {
    pub(crate) path: String,
    pub(crate) launcher: String,
    pub(crate) label: String,
    pub(crate) same_drive: bool,
    #[serde(skip)]
    program: PathBuf,
}

#[derive(Debug, Serialize)]
pub(crate) struct MeasuredSource {
    #[serde(flatten)]
    source: CacheSource,
    files: u64,
    bytes: u64,
    room: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct CacheOffer {
    target: String,
    drive: String,
    free: Option<u64>,
    sources: Vec<MeasuredSource>,
}

pub(crate) struct CachePlan {
    target: PathBuf,
    sources: Vec<CacheSource>,
}

fn free_near(dir: &Path) -> Option<u64> {
    dir.ancestors()
        .find(|up| up.is_dir())
        .and_then(crate::platform::free_bytes)
}

impl CachePlan {
    pub(crate) fn measure(self) -> Result<CacheOffer, String> {
        let free = free_near(&self.target);
        let sources: Vec<MeasuredSource> = self
            .sources
            .into_iter()
            .filter_map(|source| {
                let found = tally(Path::new(&source.path)).ok()?;
                Some(MeasuredSource {
                    room: room_for(found.bytes, free).is_ok(),
                    files: found.files,
                    bytes: found.bytes,
                    source,
                })
            })
            .filter(|source| source.bytes > 0)
            .collect();
        if sources.is_empty() {
            return Err(take_error_text(TakeError::Gone, ""));
        }
        Ok(CacheOffer {
            drive: super::drive_label(&self.target),
            target: self.target.display().to_string(),
            free,
            sources,
        })
    }
}

impl super::App {
    fn cache_plan_for(&self, p: &super::Project) -> Option<CachePlan> {
        let key = super::project_key(&p.repo);
        if p.runs_standalone() || self.saved.cache_offers_declined.contains(&key) {
            return None;
        }
        let mut spots: Vec<(String, String, PathBuf, Option<PathBuf>)> = self
            .saved
            .found_elsewhere
            .iter()
            .filter(|spot| super::project_key(&spot.repo) == key && !spot.program.is_empty())
            .map(|spot| {
                (
                    spot.launcher.clone(),
                    spot.label.clone(),
                    PathBuf::from(&spot.program),
                    spot.cache.as_ref().map(PathBuf::from),
                )
            })
            .collect();
        if let Some(local) = p.local_exe.as_deref().map(Path::new) {
            if !spots
                .iter()
                .any(|(_, _, program, _)| same_place(program, local))
            {
                spots.push((String::new(), p.name.clone(), local.to_path_buf(), None));
            }
        }
        if spots.is_empty() {
            return None;
        }
        {
            let job = self.job.lock().unwrap_or_else(PoisonError::into_inner);
            if job.running && job.repo.as_deref() == Some(p.repo.as_str()) {
                return None;
            }
        }
        let exe = super::project_exe(p).ok()?;
        let game = PathBuf::from(self.saved.game_dir.trim());
        let target = super::run_cache(&p.repo, &game);
        if crate::platform::is_dir_link(&target) || cache_has_work(&target) {
            return None;
        }
        let family = CacheFamily::of(&exe);
        let others: Vec<PathBuf> = self
            .saved
            .found_elsewhere
            .iter()
            .filter(|spot| super::project_key(&spot.repo) != key && !spot.program.is_empty())
            .flat_map(|spot| {
                let beside = Path::new(&spot.program)
                    .parent()
                    .and_then(super::found_cache_dir);
                spot.cache
                    .as_ref()
                    .map(PathBuf::from)
                    .into_iter()
                    .chain(beside)
            })
            .collect();
        let mut sources: Vec<CacheSource> = Vec::new();
        for (launcher, label, program, own) in spots {
            if CacheFamily::of(&program) != family {
                continue;
            }
            let dirs = own
                .filter(|dir| dir.is_dir())
                .into_iter()
                .chain(super::found_cache_dirs(&program, &game));
            for dir in dirs {
                let known = sources
                    .iter()
                    .any(|source| same_place(Path::new(&source.path), &dir));
                let claimed = others.iter().any(|other| same_place(other, &dir));
                if known
                    || claimed
                    || is_inside(&dir, &target)
                    || is_inside(&target, &dir)
                    || !cache_has_work(&dir)
                {
                    continue;
                }
                sources.push(CacheSource {
                    path: dir.display().to_string(),
                    launcher: launcher.clone(),
                    label: label.clone(),
                    same_drive: same_drive(&dir, &target),
                    program: program.clone(),
                });
            }
        }
        (!sources.is_empty()).then_some(CachePlan { target, sources })
    }

    pub(crate) fn cache_from(&self, p: &super::Project) -> Vec<CacheSource> {
        self.cache_plan_for(p)
            .map(|plan| plan.sources)
            .unwrap_or_default()
    }

    pub(crate) fn cache_plan(&self, repo: &str) -> Result<CachePlan, String> {
        let p = self.project(repo)?;
        self.cache_plan_for(&p).ok_or_else(|| {
            msg_str!("That shader cache is not offered for this port any more.").into()
        })
    }

    pub(crate) fn take_cache(&mut self, repo: &str, from: &str, how: How) -> Result<u64, String> {
        let p = self.project(repo)?;
        if self.job_running().0 {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        let source = self
            .cache_plan_for(&p)
            .into_iter()
            .flat_map(|plan| plan.sources)
            .find(|source| same_place(Path::new(&source.path), Path::new(from)))
            .ok_or(msg_str!(
                "That shader cache is not offered for this port any more."
            ))?;
        if how == How::Move && !source.same_drive {
            return Err(take_error_text(TakeError::OtherDrive, ""));
        }
        let ctx = self.ctx.clone();
        self.start(
            &ctx,
            p,
            super::Kind::TakeCache {
                from: PathBuf::from(&source.path),
                program: source.program,
                how,
            },
        );
        let job = self.job.lock().unwrap_or_else(PoisonError::into_inner);
        if job.generation != self.next_generation {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        Ok(job.generation)
    }

    pub(crate) fn decline_cache_offer(&mut self, repo: &str) -> Result<(), String> {
        let p = self.project(repo)?;
        let key = super::project_key(&p.repo);
        if !self.saved.cache_offers_declined.contains(&key) {
            self.saved.cache_offers_declined.push(key);
        }
        let busy = {
            let job = self.job.lock().unwrap_or_else(PoisonError::into_inner);
            job.running && job.repo.as_deref() == Some(p.repo.as_str())
        };
        let to = super::run_cache(&p.repo, Path::new(self.saved.game_dir.trim()));
        if let (false, Ok((temp, aside))) = (busy, leftovers(&to)) {
            let _ = put_back(&aside, &to);
            if std::fs::symlink_metadata(&temp).is_ok() {
                std::thread::spawn(move || {
                    let _ = remove_ours(&temp);
                });
            }
        }
        Ok(())
    }
}

fn gb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1_073_741_824.0)
}

fn take_error_text(error: TakeError, drive: &str) -> String {
    match error {
        TakeError::Gone => msg_str!("That shader cache is no longer there, so nothing was changed.").into(),
        TakeError::InUse => msg_str!("This port's shader cache folder is not empty any more, so nothing was changed.").into(),
        TakeError::OtherDrive => msg_str!("That shader cache is on another drive, so it can only be copied. Nothing was changed.").into(),
        TakeError::NoRoom { need, free } => msg!(
            "There is not enough free space on {drive}: the shader cache needs {need} GB and {free} GB is free. Nothing was copied. Free some space, then try again.",
            need = gb(need.saturating_add(COPY_SPARE)),
            free = gb(free)
        ),
        TakeError::Stopped => msg_str!("Stopped").into(),
        TakeError::Changed => msg_str!("The shader cache changed while it was being copied, so the copy was removed and nothing was changed. Close the other launcher and its game, then try again.").into(),
        TakeError::Full => msg_str!("The drive filled up while the shader cache was being copied, so the copy was removed and nothing was changed. Free some space, then try again.").into(),
        TakeError::Failed(error) => msg!("The shader cache could not be brought over ({error}), so nothing was changed."),
    }
}

pub(super) fn take_cache_job(
    job: &Arc<Mutex<super::Job>>,
    ctx: &crate::notify::Ctx,
    p: &super::Project,
    l: &super::Launch,
    from: &Path,
    program: &Path,
    how: How,
) -> Result<(), String> {
    super::stage(
        job,
        ctx,
        match how {
            How::Move => msg_str!("Moving the shader cache"),
            How::Copy => msg_str!("Copying the shader cache"),
        },
    );
    let to = super::run_cache(&p.repo, &l.game_dir);
    let running = [
        Some(program.to_path_buf()),
        crate::arabic::core_name(program),
    ]
    .into_iter()
    .flatten()
    .find(|exe| exe.is_file() && crate::platform::pid_of_program(exe).is_some());
    if let Some(exe) = running {
        return Err(msg!(
            "{program} is still running, and it uses that shader cache. Close it, then try again: nothing was changed.",
            program = exe.display()
        ));
    }
    let same = same_drive(from, &to);
    let free = (how == How::Copy).then(|| free_near(&to)).flatten();
    job.lock().unwrap().log.push(format!(
        "{} the shader cache {} into {}{}.",
        if how == How::Move {
            "Moving"
        } else {
            "Copying"
        },
        from.display(),
        to.display(),
        free.map_or_else(String::new, |free| format!(" ({} GB free there)", gb(free)))
    ));
    job.lock().unwrap().stoppable = true;
    let stop = || job.lock().unwrap().stopped;
    let mut copied = |done: u64, total: u64| {
        if job.lock().unwrap().progress.copied(done, total) {
            ctx.request_repaint();
        }
    };
    let result = take(
        &Take {
            from,
            to: &to,
            how,
            same_drive: same,
            free,
        },
        &mut Watch {
            stop: &stop,
            copied: &mut copied,
        },
    );
    {
        let mut j = job.lock().unwrap();
        j.stoppable = false;
        j.progress.reset();
    }
    match result {
        Ok(taken) => {
            let mut j = job.lock().unwrap();
            j.stopped = false;
            j.log.push(format!(
                "{} {} files ({} GB) into {}; the next Play starts from this cache.",
                if how == How::Move { "Moved" } else { "Copied" },
                taken.tally.files,
                gb(taken.tally.bytes),
                to.display()
            ));
            if taken.links > 0 {
                j.log.push(format!(
                    "Left out {} links in the cache folder: they point somewhere else.",
                    taken.links
                ));
            }
            Ok(())
        }
        Err(TakeError::Stopped) => {
            job.lock().unwrap().log.push(format!(
                "Stopped: the part copied so far was removed, {} is as it was, and {} is untouched.",
                to.display(),
                from.display()
            ));
            Err("stopped".into())
        }
        Err(error) => Err(take_error_text(error, &super::drive_label(&to))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VICTORY_RUN: &str = "Prepare, map and bind a title executable; with --execute, run it

Usage: vesper.exe run [OPTIONS] <EXE> [-- <TITLE_ARGS>...]

Arguments:
  <EXE>
  [TITLE_ARGS]...  Arguments for the title, after `--`

Options:
      --unimplemented <UNIMPLEMENTED>  What unimplemented imports do when called [default: trap]
      --strict                         Disable host pass-through
      --execute                        Actually start the title. Without it, stop after binding
      --console <CONSOLE>              The console model the title sees [default: series-x]
  -h, --help                           Print help
";

    const ANYXBOXX_RUN: &str = "Build VIctory and launch it on your own game folder

Usage: anyxboxx.exe run [OPTIONS] --game-dir <GAME_DIR>

Options:
      --game-dir <GAME_DIR>          Folder of the game package
      --console <CONSOLE>            The console the title sees [default: series-x]
      --victory-exe <VICTORY_EXE>    Use this victory.exe
      --repo <REPO>                  Repository root
  -h, --help                         Print help
";

    #[test]
    fn a_renamed_fork_and_a_wrapper_are_told_from_their_run_help() {
        assert_eq!(run_cli(VICTORY_RUN), Some(RunCli::Victory));
        assert_eq!(
            run_cli(ANYXBOXX_RUN),
            Some(RunCli::GameDir {
                console: true,
                repo: true
            })
        );
        assert_eq!(
            run_cli("Usage: tool run [OPTIONS] <FILE>\n  --verbose"),
            None
        );
        assert_eq!(run_cli("the --execute-later flag"), None);
    }

    #[test]
    fn only_a_program_about_console_titles_is_asked_for_its_run_help() {
        assert!(names_console_titles(
            b"..Run an Xbox Series title natively on Windows.."
        ));
        assert!(names_console_titles(b"must hold game_scarlett_master.exe"));
        assert!(names_console_titles(b"\0D3D12SDKVersion\0"));
        assert!(!names_console_titles(b"a bevy game"));
    }

    #[test]
    fn a_game_dir_wrapper_gets_the_folder_and_the_console() {
        let game = Path::new("G:/GTA6");
        let source = Path::new("C:/ws/repos/x");
        let args = game_dir_args(true, true, game, true, Some(source));
        let text: Vec<_> = args
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            text,
            [
                "run",
                "--game-dir",
                "G:/GTA6",
                "--console",
                "series-s",
                "--repo",
                "C:/ws/repos/x"
            ]
        );
        let args = game_dir_args(false, false, game, true, Some(source));
        assert_eq!(args.len(), 3);
        let args = game_dir_args(true, true, game, false, None);
        assert_eq!(args.len(), 3);
    }

    #[test]
    fn an_auto_dlss_preset_is_said_as_the_default_model() {
        assert_eq!(dlss_preset("auto"), Some("default"));
        assert_eq!(dlss_preset(" AUTO "), Some("default"));
        assert_eq!(dlss_preset("k"), None);
        assert_eq!(dlss_preset(""), None);
    }

    #[test]
    fn a_cache_inside_the_game_folder_moves_outside() {
        let game = PathBuf::from("C:/Games/GTA6");
        let inside = game.join("DVR Launcher/cache/git-a3a0");
        let local = PathBuf::from("C:/Users/p/AppData/Local/DVR Launcher/cache/git-a3a0");
        let temp = PathBuf::from("C:/Temp/DVR Launcher-cache/git-a3a0");
        assert_eq!(
            cache_outside_game(inside.clone(), &game, &[local.clone(), temp.clone()]),
            local
        );
        assert_eq!(
            cache_outside_game(inside.clone(), &game, &[game.join("x"), temp.clone()]),
            temp
        );
        let outside = PathBuf::from("C:/Games/GTA6-cache/git-a3a0");
        assert_eq!(
            cache_outside_game(outside.clone(), &game, std::slice::from_ref(&local)),
            outside
        );
        assert_eq!(
            cache_outside_game(inside.clone(), Path::new(""), &[local]),
            inside
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_game_folder_is_compared_without_case_on_windows() {
        let game = PathBuf::from(r"C:\Users\p\Documents\GTA6");
        let inside = PathBuf::from(r"c:\users\P\documents\gta6\DVR Launcher\cache\x");
        let local = PathBuf::from(r"C:\Users\p\AppData\Local\DVR Launcher\cache\x");
        assert_eq!(
            cache_outside_game(inside, &game, std::slice::from_ref(&local)),
            local
        );
    }

    fn fresh(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "dvr-cache-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn pattern(len: usize) -> Vec<u8> {
        (0..len).map(|at| (at % 251) as u8).collect()
    }

    const FILES: [(&str, usize); 5] = [
        ("pipelines/library.bin", 300_000),
        ("shaders/a/1.dxil", 4096),
        ("shaders/a/2.dxil", 0),
        ("dstorage/index.dat", 9_000_001),
        ("images/game.img", 12),
    ];

    fn fill(cache: &Path) -> Tally {
        for (file, len) in FILES {
            let path = cache.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, pattern(len)).unwrap();
        }
        tally(cache).unwrap()
    }

    fn same_files(a: &Path, b: &Path) {
        for (file, len) in FILES {
            assert_eq!(std::fs::read(a.join(file)).unwrap(), pattern(len), "{file}");
            assert_eq!(std::fs::read(b.join(file)).unwrap(), pattern(len), "{file}");
        }
    }

    fn idle() -> impl Fn() -> bool {
        || false
    }

    #[test]
    fn only_real_cache_files_count_as_a_cache() {
        let root = fresh("work");
        assert!(!cache_has_work(&root.join("missing")));
        let dir = root.join("cache");
        std::fs::create_dir_all(dir.join("pipelines").join("deep")).unwrap();
        assert!(!cache_has_work(&dir));
        std::fs::write(dir.join("launcher-version.txt"), "v1.3.0").unwrap();
        std::fs::write(dir.join("DVR-PREPARED.TXT"), "123 456 G:/game").unwrap();
        std::fs::write(
            dir.join("pipelines").join(super::super::PRELOADED_MARK),
            "preloaded\n",
        )
        .unwrap();
        std::fs::write(dir.join("pipelines").join("deep").join("empty.bin"), b"").unwrap();
        assert!(!cache_has_work(&dir));
        std::fs::write(dir.join("pipelines").join("deep").join("library.bin"), b"x").unwrap();
        assert!(cache_has_work(&dir));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_cache_on_the_same_drive_is_moved_in_one_step() {
        let root = fresh("move");
        let from = root.join("CNF-Larp-Community").join("cache");
        let before = fill(&from);
        assert_eq!(
            before,
            Tally {
                files: 5,
                bytes: 9_304_109
            }
        );
        let to = root.join("DVR").join("cache").join("larpcity_larp");
        std::fs::create_dir_all(to.join("pipelines")).unwrap();
        std::fs::write(to.join("launcher-version.txt"), "v1.3.1").unwrap();
        assert!(same_drive(&from, &to));
        let mut calls = 0;
        let taken = take(
            &Take {
                from: &from,
                to: &to,
                how: How::Move,
                same_drive: true,
                free: Some(0),
            },
            &mut Watch {
                stop: &idle(),
                copied: &mut |_, _| calls += 1,
            },
        )
        .unwrap();
        assert_eq!(taken.tally, before);
        assert_eq!(calls, 0);
        assert!(!from.exists());
        assert_eq!(tally(&to).unwrap(), before);
        assert!(!to.join("launcher-version.txt").exists());
        assert!(!sibling(&to, "dvr-empty").unwrap().exists());
        assert!(!sibling(&to, "dvr-copy").unwrap().exists());
        for (file, len) in FILES {
            assert_eq!(
                std::fs::read(to.join(file)).unwrap(),
                pattern(len),
                "{file}"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_cache_on_another_drive_is_copied_and_the_source_stays_as_it_was() {
        let root = fresh("copy");
        let from = root.join("VODKA").join("cache");
        let before = fill(&from);
        let stamp = std::fs::metadata(from.join("dstorage/index.dat"))
            .unwrap()
            .modified()
            .unwrap();
        let to = root.join("DVR").join("cache").join("skuza-oss_vodka");
        let moving = Take {
            from: &from,
            to: &to,
            how: How::Move,
            same_drive: false,
            free: None,
        };
        let mut seen = (0, 0);
        assert_eq!(
            take(
                &moving,
                &mut Watch {
                    stop: &idle(),
                    copied: &mut |_, _| {}
                }
            ),
            Err(TakeError::OtherDrive)
        );
        assert!(!to.exists());
        let taken = take(
            &Take {
                how: How::Copy,
                free: Some(before.bytes + COPY_SPARE),
                ..moving
            },
            &mut Watch {
                stop: &idle(),
                copied: &mut |done, total| seen = (done, total),
            },
        )
        .unwrap();
        assert_eq!(taken.tally, before);
        assert_eq!(seen, (before.bytes, before.bytes));
        assert_eq!(tally(&from).unwrap(), before);
        assert_eq!(tally(&to).unwrap(), before);
        same_files(&from, &to);
        let copied = std::fs::metadata(to.join("dstorage/index.dat"))
            .unwrap()
            .modified()
            .unwrap();
        let apart = copied
            .duration_since(stamp)
            .unwrap_or_else(|early| early.duration());
        assert!(apart < Duration::from_secs(2), "{apart:?}");
        assert!(!sibling(&to, "dvr-copy").unwrap().exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_cache_on_a_real_second_drive_is_never_moved_and_copies_whole() {
        let Some(build) = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
        else {
            return;
        };
        let dvr = fresh("drive-dvr");
        if same_drive(&build, &dvr) {
            let _ = std::fs::remove_dir_all(&dvr);
            return;
        }
        let other = build.join(format!(
            "dvr-cache-drive-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let from = other.join("cache");
        let before = fill(&from);
        let to = dvr.join("cache").join("p");
        let wrong = take(
            &Take {
                from: &from,
                to: &to,
                how: How::Move,
                same_drive: true,
                free: None,
            },
            &mut Watch {
                stop: &idle(),
                copied: &mut |_, _| {},
            },
        );
        assert_eq!(wrong, Err(TakeError::OtherDrive));
        assert!(!to.exists());
        assert_eq!(tally(&from).unwrap(), before);
        let taken = take(
            &Take {
                from: &from,
                to: &to,
                how: How::Copy,
                same_drive: false,
                free: None,
            },
            &mut Watch {
                stop: &idle(),
                copied: &mut |_, _| {},
            },
        );
        let copied = tally(&to);
        let _ = std::fs::remove_dir_all(&other);
        let _ = std::fs::remove_dir_all(&dvr);
        assert_eq!(taken.unwrap().tally, before);
        assert_eq!(copied.unwrap(), before);
    }

    #[test]
    fn a_copy_left_by_a_closed_launcher_is_cleared_before_the_next_one() {
        let root = fresh("leftover");
        let from = root.join("Other").join("cache");
        let before = fill(&from);
        let to = root.join("DVR").join("cache").join("p");
        let (temp, aside) = leftovers(&to).unwrap();
        std::fs::create_dir_all(temp.join("pipelines")).unwrap();
        std::fs::write(temp.join("pipelines").join("half.bin"), pattern(5000)).unwrap();
        std::fs::create_dir_all(&aside).unwrap();
        std::fs::write(aside.join("launcher-version.txt"), "v1").unwrap();
        let taken = take(
            &Take {
                from: &from,
                to: &to,
                how: How::Copy,
                same_drive: true,
                free: None,
            },
            &mut Watch {
                stop: &idle(),
                copied: &mut |_, _| {},
            },
        )
        .unwrap();
        assert_eq!(taken.tally, before);
        assert_eq!(tally(&to).unwrap(), before);
        assert!(!temp.exists() && !aside.exists());
        assert!(!to.join("pipelines").join("half.bin").exists());
        same_files(&from, &to);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn drives_are_told_apart_by_their_letter_or_share() {
        assert!(same_drive(Path::new(r"C:\a"), Path::new(r"c:\b\c")));
        assert!(same_drive(Path::new(r"\\?\C:\a"), Path::new(r"C:\b")));
        assert!(!same_drive(Path::new(r"C:\a"), Path::new(r"D:\a")));
        assert!(same_drive(
            Path::new(r"\\nas\games\a"),
            Path::new(r"\\NAS\Games\b")
        ));
        assert!(!same_drive(
            Path::new(r"\\nas\games\a"),
            Path::new(r"\\nas\other\a")
        ));
        assert!(!same_drive(Path::new("relative"), Path::new(r"C:\a")));
    }

    #[test]
    fn a_copy_that_does_not_fit_is_refused_before_anything_is_written() {
        let root = fresh("full");
        let from = root.join("Other").join("cache");
        let before = fill(&from);
        let dvr = root.join("DVR");
        let to = dvr.join("cache").join("p");
        let free = before.bytes + COPY_SPARE - 1;
        let refused = take(
            &Take {
                from: &from,
                to: &to,
                how: How::Copy,
                same_drive: false,
                free: Some(free),
            },
            &mut Watch {
                stop: &idle(),
                copied: &mut |_, _| panic!("nothing is copied"),
            },
        );
        assert_eq!(
            refused,
            Err(TakeError::NoRoom {
                need: before.bytes,
                free
            })
        );
        assert!(!dvr.exists());
        assert_eq!(tally(&from).unwrap(), before);
        assert!(room_for(10, Some(10 + COPY_SPARE)).is_ok());
        assert!(room_for(u64::MAX, None).is_ok());
        let text = take_error_text(
            TakeError::NoRoom {
                need: 9_985_798_963,
                free: 4 << 30,
            },
            "D:",
        );
        assert!(
            text.contains("on D:") && text.contains("10.3 GB") && text.contains("4.0 GB"),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_stopped_copy_is_removed_and_nothing_else_changes() {
        let root = fresh("stop");
        let from = root.join("Other").join("cache");
        let before = fill(&from);
        let to = root.join("DVR").join("cache").join("p");
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("launcher-version.txt"), "v1").unwrap();
        let done = std::cell::Cell::new(0u64);
        let stop = || done.get() > 5_000_000;
        let result = take(
            &Take {
                from: &from,
                to: &to,
                how: How::Copy,
                same_drive: true,
                free: None,
            },
            &mut Watch {
                stop: &stop,
                copied: &mut |copied, _| done.set(copied),
            },
        );
        assert_eq!(result, Err(TakeError::Stopped));
        assert!(done.get() > 5_000_000 && done.get() < before.bytes);
        assert!(!sibling(&to, "dvr-copy").unwrap().exists());
        assert_eq!(tally(&to).unwrap(), Tally { files: 1, bytes: 2 });
        assert_eq!(tally(&from).unwrap(), before);
        same_files(&from, &from);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_cache_that_changes_while_it_is_copied_is_not_swapped_in() {
        let root = fresh("changed");
        let from = root.join("Other").join("cache");
        let before = fill(&from);
        let to = root.join("DVR").join("cache").join("p");
        let late = from.join("pipelines").join("late.bin");
        let result = take(
            &Take {
                from: &from,
                to: &to,
                how: How::Copy,
                same_drive: true,
                free: None,
            },
            &mut Watch {
                stop: &idle(),
                copied: &mut |_, _| {
                    if !late.exists() {
                        std::fs::write(&late, b"written meanwhile").unwrap();
                    }
                },
            },
        );
        assert_eq!(result, Err(TakeError::Changed));
        assert!(!to.exists());
        assert!(!sibling(&to, "dvr-copy").unwrap().exists());
        assert_eq!(tally(&from).unwrap().files, before.files + 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn a_copy_that_cannot_read_a_file_is_removed_and_nothing_else_changes() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = fresh("locked");
        let from = root.join("Other").join("cache");
        let before = fill(&from);
        let to = root.join("DVR").join("cache").join("p");
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(from.join("shaders/a/1.dxil"))
            .unwrap();
        let result = take(
            &Take {
                from: &from,
                to: &to,
                how: How::Copy,
                same_drive: true,
                free: None,
            },
            &mut Watch {
                stop: &idle(),
                copied: &mut |_, _| {},
            },
        );
        drop(held);
        assert!(matches!(result, Err(TakeError::Failed(_))), "{result:?}");
        assert!(!to.exists());
        assert!(!sibling(&to, "dvr-copy").unwrap().exists());
        assert_eq!(tally(&from).unwrap(), before);
        same_files(&from, &from);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_full_drive_during_the_copy_is_told_apart_from_other_errors() {
        let full = std::io::Error::from_raw_os_error(if cfg!(windows) { 112 } else { 28 });
        assert_eq!(TakeError::from(full), TakeError::Full);
        let gone = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert!(matches!(TakeError::from(gone), TakeError::Failed(_)));
    }

    #[test]
    fn each_port_family_looks_in_its_own_cache_places() {
        let root = fresh("places");
        let game = root.join("Games").join("GTA6");
        std::fs::create_dir_all(&game).unwrap();
        let (local, roaming) = (root.join("Local"), root.join("Roaming"));
        let places = CachePlaces {
            local: Some(local.clone()),
            roaming: Some(roaming.clone()),
            victory: Some(root.join("VictoryEnv")),
            americas: Some(root.join("AmericasCustom")),
        };
        let make = |path: &Path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"MZ").unwrap();
        };
        let made = |dir: PathBuf| {
            std::fs::create_dir_all(&dir).unwrap();
            dir
        };

        let larp = root.join("LarpCity").join("bin").join("larp.exe");
        make(&larp);
        let beside = root.join("LarpCity").join("cache");
        let game_cache = made(root.join("Games").join("GTA6.larp-cache"));
        let local_cache = made(local.join("larp").join("cache"));
        assert_eq!(
            family_caches(&larp, beside.clone(), &game, &places),
            vec![game_cache.clone(), local_cache.clone()]
        );
        made(beside.clone());
        assert_eq!(
            family_caches(&larp, beside.clone(), &game, &places),
            vec![beside, game_cache.clone(), local_cache.clone()]
        );

        let vodka = root.join("VODKA").join("vodka.exe");
        make(&vodka);
        let vodka_cache = made(root.join("VodkaCache"));
        let profile = made(roaming.join("app.skuza.vodka"));
        std::fs::write(
            profile.join("launcher-config.json"),
            serde_json::json!({ "paths": { "larpExe": vodka, "cacheDir": vodka_cache } })
                .to_string(),
        )
        .unwrap();
        assert_eq!(
            family_caches(&vodka, root.join("VODKA").join("cache"), &game, &places),
            vec![vodka_cache.clone(), game_cache.clone(), local_cache.clone()]
        );

        let tequila = root.join("Tequila").join("tequila.exe");
        make(&tequila);
        let elsewhere = made(roaming.join("app.tequila.launcher"));
        made(elsewhere.join("cache"));
        std::fs::write(
            elsewhere.join("launcher-config.json"),
            serde_json::json!({ "paths": { "larpExe": root.join("Old").join("tequila.exe") } })
                .to_string(),
        )
        .unwrap();
        let portable = made(root.join("Tequila").join("profile-cache"));
        std::fs::write(
            root.join("Tequila").join("launcher-config.json"),
            "\u{feff}{\"paths\":{\"cacheDir\":\"profile-cache\"}}",
        )
        .unwrap();
        assert_eq!(
            family_caches(&tequila, root.join("Tequila").join("cache"), &game, &places),
            vec![portable, game_cache.clone(), local_cache.clone()]
        );

        let victory = root.join("ReVIctory").join("victory.exe");
        make(&victory);
        let americas = made(root.join("AmericasCustom"));
        let victory_cache = made(local.join("victory").join("cache"));
        assert_eq!(
            family_caches(
                &victory,
                root.join("ReVIctory").join("cache"),
                &game,
                &places
            ),
            vec![americas.clone(), victory_cache.clone()]
        );
        let env = made(root.join("VictoryEnv"));
        assert_eq!(
            family_caches(
                &victory,
                root.join("ReVIctory").join("cache"),
                &game,
                &places
            ),
            vec![env, americas, victory_cache]
        );
        assert_eq!(
            larp_cache_beside(Path::new("E:/gta vi/GTA6.Xbox.v1.0.2.1")),
            Some(PathBuf::from("E:/gta vi/GTA6.Xbox.v1.0.2.1.larp-cache"))
        );
        assert_eq!(larp_cache_beside(Path::new("")), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    const OFFER_ROOT: &str = "DVR_TEST_CACHE_OFFER_ROOT";
    #[cfg(windows)]
    const OFFER_TEST: &str =
        "launcher::start_fixes::tests::a_port_dvr_installed_takes_the_cache_found_with_another_launcher";

    #[cfg(windows)]
    #[test]
    fn a_port_dvr_installed_takes_the_cache_found_with_another_launcher() {
        let Some(root) =
            super::super::parallel_install_tests::in_own_process(OFFER_ROOT, OFFER_TEST)
        else {
            return;
        };
        std::env::set_var("LOCALAPPDATA", root.join("Local"));
        std::env::set_var("APPDATA", root.join("Roaming"));
        std::env::remove_var("VICTORY_CACHE_DIR");
        super::super::set_install_dir(root.join("workspace").to_str().unwrap());
        let repo = "larpcity/larp";
        let installed = super::super::target_dir(repo);
        std::fs::create_dir_all(&installed).unwrap();
        std::fs::write(installed.join("larp.exe"), b"MZ").unwrap();
        super::super::record_rust_install(
            repo,
            &super::super::RustInstall {
                executable: Some(PathBuf::from("larp.exe")),
                victory: true,
            },
        )
        .unwrap();
        let other = root.join("CNF-Larp-Community");
        std::fs::create_dir_all(other.join("bin")).unwrap();
        std::fs::write(other.join("bin").join("larp.exe"), b"MZ").unwrap();
        let source = other.join("cache");
        let before = fill(&source);
        let vodka_cache = root.join("Local").join("larp").join("cache");
        fill(&vodka_cache);
        let project = super::super::Project {
            name: "LarpCity".into(),
            repo: repo.into(),
            ..super::super::test_project()
        };
        let unrelated = super::super::Project {
            name: "Other".into(),
            repo: "owner/other".into(),
            ..super::super::test_project()
        };
        let mut app = super::super::App::without_background(
            crate::notify::Ctx::new(|| {}),
            super::super::Saved {
                custom: vec![project.clone()],
                found_elsewhere: vec![
                    crate::elsewhere::Spot {
                        launcher: crate::elsewhere::AMERICAS.into(),
                        repo: repo.into(),
                        label: "LarpCity v1.3.0".into(),
                        folder: other.display().to_string(),
                        program: other.join("bin").join("larp.exe").display().to_string(),
                        version: Some("v1.3.0".into()),
                        data: None,
                        cache: None,
                        ..Default::default()
                    },
                    crate::elsewhere::Spot {
                        launcher: crate::elsewhere::AMERICAS.into(),
                        repo: "skuza-oss/vodka".into(),
                        label: "Vodka".into(),
                        folder: root.join("sources").join("vodka").display().to_string(),
                        program: root
                            .join("sources")
                            .join("vodka")
                            .join("vodka.exe")
                            .display()
                            .to_string(),
                        version: None,
                        data: None,
                        cache: Some(vodka_cache.display().to_string()),
                        ..Default::default()
                    },
                ],
                ..super::super::Saved::default()
            },
        );
        let target = super::super::run_cache(repo, Path::new(""));
        let offered = app.cache_from(&project);
        assert_eq!(offered.len(), 1, "{offered:?}");
        assert!(same_place(Path::new(&offered[0].path), &source));
        assert_eq!(offered[0].launcher, crate::elsewhere::AMERICAS);
        assert!(offered[0].same_drive);
        let offer = app.cache_plan(repo).unwrap().measure().unwrap();
        assert_eq!(offer.sources.len(), 1);
        assert_eq!(
            (offer.sources[0].files, offer.sources[0].bytes),
            (before.files, before.bytes)
        );
        assert!(app.cache_from(&unrelated).is_empty());
        let end = Instant::now() + Duration::from_secs(60);
        let (left, _) = leftovers(&target).unwrap();
        fill(&left);
        app.decline_cache_offer(repo).unwrap();
        assert!(app.saved.cache_offers_declined.contains(&repo.to_string()));
        assert!(app.cache_from(&project).is_empty());
        assert!(app.cache_plan(repo).is_err());
        assert!(app
            .take_cache(repo, &source.display().to_string(), How::Move)
            .is_err());
        while left.exists() {
            assert!(Instant::now() < end, "the half copy was not removed");
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(tally(&source).unwrap(), before);
        app.saved.cache_offers_declined.clear();
        assert_eq!(app.cache_from(&project).len(), 1);
        assert!(app
            .take_cache(
                repo,
                &root.join("elsewhere").display().to_string(),
                How::Move
            )
            .is_err());
        let generation = app
            .take_cache(repo, &source.display().to_string(), How::Move)
            .unwrap();
        while app.job.lock().unwrap().running {
            assert!(Instant::now() < end, "the move did not finish");
            std::thread::sleep(Duration::from_millis(20));
        }
        {
            let job = app.job.lock().unwrap();
            assert_eq!(job.generation, generation);
            assert!(!job.failed, "{:?}", job.log);
            assert_eq!(job.stage, "Shader cache moved: ready to play");
        }
        assert!(!source.exists());
        assert_eq!(tally(&target).unwrap(), before);
        assert!(app.cache_from(&project).is_empty());

        let unpacked = root.join("Unpacked").join("bin").join("larp.exe");
        std::fs::create_dir_all(unpacked.parent().unwrap()).unwrap();
        std::fs::write(&unpacked, b"MZ").unwrap();
        let game = root.join("Games").join("GTA6");
        std::fs::create_dir_all(&game).unwrap();
        let beside_game = root.join("Games").join("GTA6.larp-cache");
        let kept = fill(&beside_game);
        app.saved.game_dir = game.display().to_string();
        app.saved.custom.push(super::super::Project {
            name: "Unpacked".into(),
            repo: "owner/unpacked".into(),
            ..super::super::test_project()
        });
        app.saved
            .found_programs
            .insert("owner/unpacked".into(), unpacked.display().to_string());
        let in_place = app.project("owner/unpacked").unwrap();
        assert_eq!(
            in_place.local_exe.as_deref(),
            Some(unpacked.to_str().unwrap())
        );
        let offered = app.cache_from(&in_place);
        assert_eq!(offered.len(), 1, "{offered:?}");
        assert!(same_place(Path::new(&offered[0].path), &beside_game));
        let copy_to = super::super::run_cache("owner/unpacked", &game);
        app.take_cache("owner/unpacked", &offered[0].path, How::Copy)
            .unwrap();
        while app.job.lock().unwrap().running {
            assert!(Instant::now() < end, "the copy did not finish");
            std::thread::sleep(Duration::from_millis(20));
        }
        {
            let job = app.job.lock().unwrap();
            assert!(!job.failed, "{:?}", job.log);
            assert_eq!(job.stage, "Shader cache copied: ready to play");
        }
        assert_eq!(tally(&copy_to).unwrap(), kept);
        assert_eq!(tally(&beside_game).unwrap(), kept);
        same_files(&copy_to, &beside_game);
        assert!(app.cache_from(&in_place).is_empty());
    }
}
