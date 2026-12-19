pub(crate) mod session;

use crate::launch_profile::Profile;
use crate::notify::Ctx;
use serde::Serialize;
use std::cell::Cell;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, UNIX_EPOCH};

pub(crate) const VERSION: &str = "310.9.16";
pub(crate) const DLL: &str = "nvngx_dlssnr.dll";
pub(crate) const SETTING: &str = "neural_rendering";
const DLSS_VAR: &str = "LARP_DLSS_PATH";
const MIN_DRIVER: (u32, u32) = (610, 88);
const MAX_MEMBER: u64 = 276_162_560;
const TAIL: u64 = 96 << 10;
const MAX_DIRECTORY: u64 = 16 << 20;
const LOCAL_SLACK: u64 = 30 + 2 * 0xFFFF;
const PART: &str = "nvngx_dlssnr.dll.dvr-part";
const RECORD: &str = "dlss-nr.txt";
const STOPPED: &str = "stopped";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Archive {
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

pub(crate) const ARCHIVE: Archive = Archive {
    url: "https://github.com/ShyVortex/dlss-unlocked/releases/download/NR-v0.10.11/dlss-unlocked-standalone-NR-v0.10.11.zip",
    size: 745_405_590,
    sha256: "ccdaeed76f8a1cf4247909b11635b79aa23a727012a7baf867c8b4796f7488e4",
};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Package {
    pub id: &'static str,
    pub folder: &'static str,
    pub member: &'static str,
    pub sha256: &'static str,
    pub size: u64,
    pub download: u64,
    pub signed: bool,
}

pub(crate) const SIGNED: Package = Package {
    id: "dlss-nr",
    folder: "dlss",
    member: "OptiScaler/streamline/nvngx_dlssnr.dll",
    sha256: "2bc19bc09a7b89dd44f73e2ac0108fcc586e2154bdd0830f242f4f040e28789f",
    size: 266_424_944,
    download: 182_609_524,
    signed: true,
};

pub(crate) const COMPAT: Package = Package {
    id: "dlss-nr-compat",
    folder: "dlss-nr-compat",
    member: DLL,
    sha256: "cdfa6c1ec784867182164c7836f324f087b5c9f374d0c9fe46f54999feabf3ed",
    size: 276_162_560,
    download: 192_378_673,
    signed: false,
};

pub(crate) const PACKAGES: [&Package; 2] = [&SIGNED, &COMPAT];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Card {
    Rtx20To40,
    Rtx50,
}

pub(crate) fn card(name: &str) -> Option<Card> {
    let upper = name.trim_end_matches('\0').to_ascii_uppercase();
    let words: Vec<&str> = upper.split_ascii_whitespace().collect();
    if let ["RTX", rest @ ..] | ["NVIDIA", "RTX", rest @ ..] = words.as_slice() {
        return workstation(rest);
    }
    let at = words.iter().position(|word| *word == "GEFORCE")?;
    if words.get(at + 1) != Some(&"RTX") {
        return None;
    }
    let model = words.get(at + 2)?;
    let digits = model
        .strip_suffix("TI")
        .or_else(|| model.strip_suffix('D'))
        .unwrap_or(model);
    match digits.as_bytes() {
        [b'2'..=b'4', b'0', b'1'..=b'9', b'0'..=b'9'] => Some(Card::Rtx20To40),
        [b'5', b'0', b'1'..=b'9', b'0'..=b'9'] => Some(Card::Rtx50),
        _ => None,
    }
}

fn workstation(model: &[&str]) -> Option<Card> {
    if matches!(
        model,
        ["PRO", "6000", "BLACKWELL", "WORKSTATION", "EDITION"]
            | [
                "PRO",
                "6000",
                "BLACKWELL",
                "MAX-Q",
                "WORKSTATION",
                "EDITION"
            ]
            | ["PRO", "4000", "BLACKWELL", "SFF", "EDITION"]
    ) {
        return Some(Card::Rtx50);
    }
    let model = match model {
        [base @ .., "LAPTOP" | "MOBILE", "GPU"] | [base @ .., "LAPTOP" | "MOBILE"] => base,
        _ => model,
    };
    let generation = |tail: &[&str]| matches!(tail, [] | ["GENERATION"]);
    match model {
        ["A400" | "A500" | "A1000" | "A2000" | "A3000" | "A4000" | "A4500" | "A5000" | "A5500"
        | "A6000"]
        | ["A1000", "6GB"]
        | ["A2000", "8GB" | "12GB"]
        | ["A3000", "12GB"] => Some(Card::Rtx20To40),
        ["2000" | "3000" | "3500" | "4000" | "5000" | "6000", "ADA", tail @ ..]
        | ["4000", "SFF", "ADA", tail @ ..]
            if generation(tail) =>
        {
            Some(Card::Rtx20To40)
        }
        ["PRO", "500" | "1000" | "2000" | "3000" | "4000" | "4500" | "5000" | "6000", "BLACKWELL", tail @ ..]
            if generation(tail) =>
        {
            Some(Card::Rtx50)
        }
        _ => None,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Gpu {
    pub nvidia: bool,
    pub name: String,
    pub driver: Option<(u32, u32)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Pc {
    pub windows: bool,
    pub wine: bool,
    pub gpus: Vec<Gpu>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub(crate) enum Unavailable {
    NotWindows,
    Wine,
    NoNvidia { card: Option<String> },
    NotRtx { card: String },
    OldDriver { card: String, found: String },
    NoDriver { card: String },
}

pub(crate) fn driver_text((major, minor): (u32, u32)) -> String {
    format!("{major}.{minor:02}")
}

pub(crate) fn choose(pc: &Pc) -> Result<(&'static Package, &Gpu), Unavailable> {
    if !pc.windows {
        return Err(Unavailable::NotWindows);
    }
    if pc.wine {
        return Err(Unavailable::Wine);
    }
    let Some(first) = pc.gpus.iter().find(|gpu| gpu.nvidia) else {
        return Err(Unavailable::NoNvidia {
            card: pc.gpus.first().map(|gpu| gpu.name.clone()),
        });
    };
    let Some((kind, gpu)) = pc
        .gpus
        .iter()
        .filter(|gpu| gpu.nvidia)
        .filter_map(|gpu| card(&gpu.name).map(|kind| (kind, gpu)))
        .max_by_key(|(kind, _)| *kind)
    else {
        return Err(Unavailable::NotRtx {
            card: first.name.clone(),
        });
    };
    if let Some(found) = gpu.driver.filter(|found| *found < MIN_DRIVER) {
        return Err(Unavailable::OldDriver {
            card: gpu.name.clone(),
            found: driver_text(found),
        });
    }
    match kind {
        Card::Rtx50 => Ok((&SIGNED, gpu)),
        Card::Rtx20To40 if gpu.driver.is_none() => Err(Unavailable::NoDriver {
            card: gpu.name.clone(),
        }),
        Card::Rtx20To40 => Ok((&COMPAT, gpu)),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Port {
    pub exe: PathBuf,
    pub kits: PathBuf,
    pub extras: Vec<PathBuf>,
    pub profile: Option<&'static Profile>,
    pub model: Option<PathBuf>,
}

impl Port {
    fn program(&self) -> PathBuf {
        self.exe
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
    }

    fn model_folder(&self) -> PathBuf {
        if let Some(model) = &self.model {
            return model.clone();
        }
        let program = self.program();
        let Some(profile) = self.profile else {
            return program.join(SIGNED.folder);
        };
        if let Some(found) = profile.folder_for(DLSS_VAR, &self.exe, Some(&self.kits)) {
            return found;
        }
        if program.join("nvngx_dlss.dll").is_file() {
            program
        } else {
            self.kits.join(SIGNED.folder)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place {
    pub dir: PathBuf,
    pub shared: bool,
    pub search: Vec<PathBuf>,
}

pub(crate) fn place(package: &Package, port: &Port) -> Place {
    let program = port.program();
    let model = port.model_folder();
    let dir = if package.signed {
        model.clone()
    } else {
        program.join(package.folder)
    };
    let mut search = vec![program, model];
    search.extend(port.extras.iter().cloned());
    Place {
        shared: package.signed && dir.starts_with(&port.kits),
        dir,
        search,
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub(crate) enum Blocked {
    Linked { path: String },
    NotLocal { path: String },
    SameFolder { path: String },
}

pub(crate) fn blocked(package: &Package, place: &Place) -> Option<Blocked> {
    for dir in place.search.iter().chain([&place.dir]) {
        if !local(dir) {
            return Some(Blocked::NotLocal {
                path: dir.display().to_string(),
            });
        }
        if let Some(link) = linked_part(dir) {
            return Some(Blocked::Linked {
                path: link.display().to_string(),
            });
        }
    }
    if !package.signed && place.search.iter().any(|dir| same_dir(dir, &place.dir)) {
        return Some(Blocked::SameFolder {
            path: place.dir.display().to_string(),
        });
    }
    None
}

fn linked_part(dir: &Path) -> Option<PathBuf> {
    let mut chain: Vec<&Path> = dir.ancestors().collect();
    chain.reverse();
    for part in chain {
        match fs::symlink_metadata(part) {
            Ok(meta) if is_link(&meta) => return Some(part.to_path_buf()),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
    None
}

#[cfg(windows)]
fn is_link(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_type().is_symlink() || meta.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn is_link(meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

#[cfg(windows)]
fn local(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, QueryDosDeviceW};
    let mut parts = path.components();
    let drive = match parts.next() {
        Some(Component::Prefix(prefix)) => match prefix.kind() {
            Prefix::Disk(drive) | Prefix::VerbatimDisk(drive) => drive,
            _ => return false,
        },
        _ => return false,
    };
    if parts.next() != Some(Component::RootDir)
        || !parts
            .all(|c| matches!(c, Component::Normal(name) if !name.to_string_lossy().contains(':')))
    {
        return false;
    }
    let name = [u16::from(drive), u16::from(b':'), 0];
    let mut target = [0u16; 1024];
    let written =
        unsafe { QueryDosDeviceW(name.as_ptr(), target.as_mut_ptr(), target.len() as u32) }
            as usize;
    let first = target[..written.min(target.len())]
        .split(|c| *c == 0)
        .next()
        .unwrap_or_default();
    let device = String::from_utf16_lossy(first);
    if !device
        .strip_prefix(r"\Device\")
        .is_some_and(|rest| !rest.is_empty() && !rest.contains('\\'))
    {
        return false;
    }
    let root = [u16::from(drive), u16::from(b':'), u16::from(b'\\'), 0];
    matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2 | 3 | 6)
}

#[cfg(not(windows))]
fn local(path: &Path) -> bool {
    path.is_absolute()
}

#[cfg(windows)]
pub(crate) fn wine() -> bool {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    let name: Vec<u16> = "ntdll.dll".encode_utf16().chain([0]).collect();
    let module = unsafe { GetModuleHandleW(name.as_ptr()) };
    !module.is_null()
        && unsafe { GetProcAddress(module, c"wine_get_version".as_ptr().cast()) }.is_some()
}

#[cfg(not(windows))]
pub(crate) fn wine() -> bool {
    false
}

pub(crate) fn supported(exe: &Path) -> bool {
    crate::launch_profile::program_says(exe, &[SETTING]).is_some_and(|seen| seen[0])
}

pub(crate) fn extras(kits: &Path) -> Vec<PathBuf> {
    [kits.join(SIGNED.folder), crate::streamline::default_dir()]
        .into_iter()
        .filter(|dir| !dir.as_os_str().is_empty() && dir.is_dir())
        .collect()
}

pub(crate) fn record_path() -> PathBuf {
    crate::dvr_runtimes::dir().join(RECORD)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn file_sha256(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 20];
    let mut read_total = 0u64;
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        read_total += read as u64;
        if read_total > MAX_MEMBER {
            return Err(io::Error::other("larger than any DLSS 5 file"));
        }
        digest.update(&buffer[..read]);
    }
    Ok(hex(digest.finish().as_ref()))
}

fn stamp(meta: &fs::Metadata) -> String {
    let modified = meta
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_nanos());
    format!("{}\t{modified}", meta.len())
}

fn record_lines(record: &Path, without: &str) -> Vec<String> {
    fs::read_to_string(record)
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.is_empty() && line.split('\t').next() != Some(without))
        .map(str::to_owned)
        .collect()
}

fn recorded(record: &Path, file: &Path, meta: &fs::Metadata, sha256: &str) -> bool {
    let line = format!("{}\t{}\t{sha256}", file.display(), stamp(meta));
    fs::read_to_string(record).is_ok_and(|text| text.lines().any(|l| l == line))
}

fn remember(record: &Path, file: &Path, sha256: &str) {
    let Ok(meta) = fs::metadata(file) else {
        return;
    };
    let key = file.display().to_string();
    let mut lines = record_lines(record, &key);
    lines.push(format!("{key}\t{}\t{sha256}", stamp(&meta)));
    if let Some(parent) = record.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(record, lines.join("\n") + "\n");
}

fn forget(record: &Path, file: &Path) {
    let lines = record_lines(record, &file.display().to_string());
    if record.is_file() {
        let _ = fs::write(record, lines.join("\n") + "\n");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
    Missing,
    Installed,
    Changed,
}

pub(crate) fn state(dir: &Path, package: &Package, record: &Path) -> State {
    let file = dir.join(DLL);
    let Ok(meta) = fs::metadata(&file) else {
        return State::Missing;
    };
    if !meta.is_file() || meta.len() != package.size {
        return State::Changed;
    }
    if recorded(record, &file, &meta, package.sha256) {
        return State::Installed;
    }
    match file_sha256(&file) {
        Ok(hash) if hash == package.sha256 => {
            remember(record, &file, package.sha256);
            State::Installed
        }
        _ => State::Changed,
    }
}

#[derive(Debug, Serialize)]
pub(crate) struct View {
    pub supported: bool,
    pub version: &'static str,
    pub package: Option<&'static str>,
    pub card: Option<String>,
    pub driver: Option<String>,
    pub min_driver: String,
    pub unavailable: Option<Unavailable>,
    pub download: u64,
    pub state: State,
    pub folder: Option<String>,
    pub shared: bool,
    pub blocked: Option<Blocked>,
    pub running: bool,
    pub present: Vec<&'static str>,
    pub last: Option<session::Outcome>,
    pub last_stale: bool,
}

pub(crate) fn view(port: &Port, pc: &Pc, supported: bool, running: bool, record: &Path) -> View {
    let present = PACKAGES
        .iter()
        .filter(|package| place(package, port).dir.join(DLL).is_file())
        .map(|package| package.id)
        .collect();
    let nvidia = pc.gpus.iter().find(|gpu| gpu.nvidia);
    let mut out = View {
        supported,
        version: VERSION,
        package: None,
        card: nvidia.map(|gpu| gpu.name.clone()),
        driver: nvidia.and_then(|gpu| gpu.driver).map(driver_text),
        min_driver: driver_text(MIN_DRIVER),
        unavailable: None,
        download: 0,
        state: State::Missing,
        folder: None,
        shared: false,
        blocked: None,
        running,
        present,
        last: None,
        last_stale: false,
    };
    match choose(pc) {
        Ok((package, gpu)) => {
            let at = place(package, port);
            out.package = Some(package.id);
            out.card = Some(gpu.name.clone());
            out.driver = gpu.driver.map(driver_text);
            out.download = package.download;
            out.state = state(&at.dir, package, record);
            out.folder = Some(at.dir.display().to_string());
            out.shared = at.shared;
            out.blocked = blocked(package, &at);
        }
        Err(why) => out.unavailable = Some(why),
    }
    out
}

pub(crate) fn remove(port: &Port, record: &Path) -> Result<Vec<&'static str>, String> {
    let mut removed = Vec::new();
    for package in PACKAGES {
        let at = place(package, port);
        let file = at.dir.join(DLL);
        if !file.is_file() {
            continue;
        }
        if let Some(link) = linked_part(&at.dir) {
            return Err(format!("{} is a link", link.display()));
        }
        fs::remove_file(&file).map_err(|error| error.to_string())?;
        forget(record, &file);
        let _ = fs::remove_file(at.dir.join(PART));
        if !package.signed && fs::read_dir(&at.dir).is_ok_and(|mut dir| dir.next().is_none()) {
            let _ = fs::remove_dir(&at.dir);
        }
        removed.push(package.id);
    }
    Ok(removed)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Failure {
    pub code: &'static str,
    pub detail: Option<String>,
}

impl Failure {
    fn new(code: &'static str) -> Failure {
        Failure { code, detail: None }
    }

    fn with(code: &'static str, detail: impl ToString) -> Failure {
        Failure {
            code,
            detail: Some(detail.to_string()),
        }
    }
}

impl From<Blocked> for Failure {
    fn from(blocked: Blocked) -> Failure {
        match blocked {
            Blocked::Linked { path } => Failure::with("linked", path),
            Blocked::NotLocal { path } => Failure::with("not_local", path),
            Blocked::SameFolder { path } => Failure::with("same_folder", path),
        }
    }
}

pub(crate) enum Answer {
    Part {
        total: u64,
        body: Box<dyn Read + Send>,
    },
    Whole {
        body: Box<dyn Read + Send>,
    },
    Refused,
}

pub(crate) trait Source {
    fn range(&self, from: u64, to: u64) -> Result<Answer, Failure>;
    fn whole(&self) -> Result<Box<dyn Read + Send>, Failure>;
}

pub(crate) fn content_range(value: &str) -> Option<(u64, u64, u64)> {
    let rest = value.trim().strip_prefix("bytes")?.trim_start();
    let (span, total) = rest.split_once('/')?;
    let (from, to) = span.split_once('-')?;
    Some((
        from.trim().parse().ok()?,
        to.trim().parse().ok()?,
        total.trim().parse().ok()?,
    ))
}

pub(crate) struct Http {
    pub url: &'static str,
}

fn transport(error: &ureq::Transport) -> Failure {
    Failure::with(
        "network",
        error
            .message()
            .map_or_else(|| error.kind().to_string(), str::to_owned),
    )
}

impl Http {
    fn request(&self) -> ureq::Request {
        crate::net::download_agent()
            .get(self.url)
            .set("User-Agent", crate::brand::USER_AGENT)
            .timeout(Duration::from_secs(3600))
    }
}

impl Source for Http {
    fn range(&self, from: u64, to: u64) -> Result<Answer, Failure> {
        match self
            .request()
            .set("Range", &format!("bytes={from}-{to}"))
            .call()
        {
            Ok(response) if response.status() == 206 => Ok(
                match response.header("Content-Range").and_then(content_range) {
                    Some((start, end, total)) if start == from && end == to => Answer::Part {
                        total,
                        body: Box::new(response.into_reader()),
                    },
                    _ => Answer::Refused,
                },
            ),
            Ok(response) if response.status() == 200 => Ok(Answer::Whole {
                body: Box::new(response.into_reader()),
            }),
            Ok(_) | Err(ureq::Error::Status(501, _)) => Ok(Answer::Refused),
            Err(ureq::Error::Status(416, _)) => Err(Failure::new("changed")),
            Err(ureq::Error::Status(code, _)) => {
                Err(Failure::with("server", format!("HTTP {code}")))
            }
            Err(ureq::Error::Transport(error)) => Err(transport(&error)),
        }
    }

    fn whole(&self) -> Result<Box<dyn Read + Send>, Failure> {
        match self.request().call() {
            Ok(response) if response.status() == 200 => Ok(Box::new(response.into_reader())),
            Ok(response) => Err(Failure::with(
                "server",
                format!("HTTP {}", response.status()),
            )),
            Err(ureq::Error::Status(code, _)) => {
                Err(Failure::with("server", format!("HTTP {code}")))
            }
            Err(ureq::Error::Transport(error)) => Err(transport(&error)),
        }
    }
}

pub(crate) struct Watch<'a> {
    pub progress: &'a dyn Fn(u64, u64, bool),
    pub stopped: &'a dyn Fn() -> bool,
    pub say: &'a dyn Fn(String),
}

struct Counted<'a, R> {
    inner: R,
    got: u64,
    total: u64,
    whole: bool,
    watch: &'a Watch<'a>,
    quit: &'a Cell<bool>,
    shown: Instant,
}

impl<'a, R: Read> Counted<'a, R> {
    fn new(inner: R, total: u64, whole: bool, watch: &'a Watch<'a>, quit: &'a Cell<bool>) -> Self {
        (watch.progress)(0, total, whole);
        Counted {
            inner,
            got: 0,
            total,
            whole,
            watch,
            quit,
            shown: Instant::now(),
        }
    }
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.quit.get() || (self.watch.stopped)() {
            return Err(io::Error::other(STOPPED));
        }
        let read = self.inner.read(buf)?;
        self.got += read as u64;
        if read == 0 || self.shown.elapsed() >= Duration::from_millis(250) {
            self.shown = Instant::now();
            (self.watch.progress)(self.got, self.total, self.whole);
        }
        Ok(read)
    }
}

fn read_failure(error: &io::Error, watch: &Watch) -> Failure {
    if (watch.stopped)() || error.to_string() == STOPPED {
        Failure::new(STOPPED)
    } else if error.to_string().to_ascii_lowercase().contains("checksum") {
        Failure::with("hash", error)
    } else {
        Failure::with("network", error)
    }
}

fn write_failure(error: &io::Error) -> Failure {
    Failure::with("write", error)
}

fn write_member(
    mut from: impl Read,
    part: &Path,
    package: &Package,
    watch: &Watch,
) -> Result<(), Failure> {
    let mut out = File::create(part).map_err(|e| write_failure(&e))?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 20];
    let limit = package.size.min(MAX_MEMBER);
    let mut got = 0u64;
    loop {
        let read = from
            .read(&mut buffer)
            .map_err(|e| read_failure(&e, watch))?;
        if read == 0 {
            break;
        }
        got += read as u64;
        if got > limit {
            return Err(Failure::with("hash", "larger than the pinned file"));
        }
        digest.update(&buffer[..read]);
        out.write_all(&buffer[..read])
            .map_err(|e| write_failure(&e))?;
    }
    let hash = hex(digest.finish().as_ref());
    if got != package.size || hash != package.sha256 {
        return Err(Failure::with("hash", format!("SHA-256 {hash}")));
    }
    out.sync_all().map_err(|e| write_failure(&e))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    pub name: String,
    pub flags: u16,
    pub method: u16,
    pub crc: u32,
    pub compressed: u64,
    pub size: u64,
    pub offset: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Directory {
    pub offset: u64,
    pub entries: Vec<Entry>,
}

pub(crate) enum Broken {
    Refused,
    Bad(&'static str),
    Failed(Failure),
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

fn end_record(tail: &[u8]) -> Option<usize> {
    let last = tail.len().checked_sub(22)?;
    let first = last.saturating_sub(0xFFFF);
    let found: Vec<usize> = (first..=last)
        .rev()
        .filter(|at| tail[*at..].starts_with(b"PK\x05\x06"))
        .collect();
    found
        .iter()
        .copied()
        .find(|at| {
            u16_at(tail, at + 20)
                .is_some_and(|comment| at + 22 + usize::from(comment) == tail.len())
        })
        .or_else(|| found.first().copied())
}

pub(crate) fn directory(
    tail: &[u8],
    tail_start: u64,
    archive_size: u64,
    more: &mut dyn FnMut(u64, u64) -> Result<Vec<u8>, Broken>,
) -> Result<Directory, Broken> {
    let bad = Broken::Bad;
    let end = end_record(tail).ok_or(bad("no end of central directory"))?;
    let mut count = u64::from(u16_at(tail, end + 10).ok_or(bad("short end record"))?);
    let mut size = u64::from(u32_at(tail, end + 12).ok_or(bad("short end record"))?);
    let mut offset = u64::from(u32_at(tail, end + 16).ok_or(bad("short end record"))?);
    let locator = end
        .checked_sub(20)
        .filter(|at| tail[*at..].starts_with(b"PK\x06\x07"));
    if let Some(at) = locator {
        let record_at = u64_at(tail, at + 8).ok_or(bad("short ZIP64 locator"))?;
        if record_at
            .checked_add(56)
            .is_none_or(|end| end > archive_size)
        {
            return Err(bad("ZIP64 record outside the archive"));
        }
        let record = match record_at.checked_sub(tail_start) {
            Some(inside) if inside + 56 <= tail.len() as u64 => {
                tail[inside as usize..inside as usize + 56].to_vec()
            }
            _ => more(record_at, record_at + 55)?,
        };
        if !record.starts_with(b"PK\x06\x06") {
            return Err(bad("no ZIP64 end record"));
        }
        count = u64_at(&record, 32).ok_or(bad("short ZIP64 record"))?;
        size = u64_at(&record, 40).ok_or(bad("short ZIP64 record"))?;
        offset = u64_at(&record, 48).ok_or(bad("short ZIP64 record"))?;
    } else if count == 0xFFFF || size == 0xFFFF_FFFF || offset == 0xFFFF_FFFF {
        return Err(bad("ZIP64 archive without its locator"));
    }
    if size == 0
        || size > MAX_DIRECTORY
        || offset
            .checked_add(size)
            .is_none_or(|end| end > archive_size)
    {
        return Err(bad("central directory outside the archive"));
    }
    let bytes = match offset.checked_sub(tail_start) {
        Some(inside) if inside + size <= tail.len() as u64 => {
            tail[inside as usize..(inside + size) as usize].to_vec()
        }
        _ => more(offset, offset + size - 1)?,
    };
    let mut entries = Vec::new();
    let mut at = 0usize;
    while (entries.len() as u64) < count && at + 46 <= bytes.len() {
        if !bytes[at..].starts_with(b"PK\x01\x02") {
            return Err(bad("broken central directory entry"));
        }
        let field = |n: usize| u16_at(&bytes, at + n).map(usize::from).unwrap_or(0);
        let (name_len, extra_len, comment_len) = (field(28), field(30), field(32));
        let name_at = at + 46;
        let extra_at = name_at + name_len;
        let next = extra_at + extra_len + comment_len;
        if next > bytes.len() {
            return Err(bad("central directory entry runs past its end"));
        }
        let mut entry = Entry {
            name: String::from_utf8_lossy(&bytes[name_at..extra_at]).replace('\\', "/"),
            flags: u16_at(&bytes, at + 8).unwrap_or(0),
            method: u16_at(&bytes, at + 10).unwrap_or(0),
            crc: u32_at(&bytes, at + 16).unwrap_or(0),
            compressed: u64::from(u32_at(&bytes, at + 20).unwrap_or(0)),
            size: u64::from(u32_at(&bytes, at + 24).unwrap_or(0)),
            offset: u64::from(u32_at(&bytes, at + 42).unwrap_or(0)),
        };
        zip64_sizes(&bytes[extra_at..extra_at + extra_len], &mut entry)?;
        entries.push(entry);
        at = next;
    }
    Ok(Directory { offset, entries })
}

fn zip64_sizes(extra: &[u8], entry: &mut Entry) -> Result<(), Broken> {
    let wide = |value: u64| value == 0xFFFF_FFFF;
    if !wide(entry.size) && !wide(entry.compressed) && !wide(entry.offset) {
        return Ok(());
    }
    let mut at = 0usize;
    while at + 4 <= extra.len() {
        let id = u16_at(extra, at).unwrap_or(0);
        let len = usize::from(u16_at(extra, at + 2).unwrap_or(0));
        let data = extra
            .get(at + 4..at + 4 + len)
            .ok_or(Broken::Bad("extra field runs past its end"))?;
        if id == 1 {
            let mut read = 0usize;
            for value in [&mut entry.size, &mut entry.compressed, &mut entry.offset] {
                if wide(*value) {
                    *value = u64_at(data, read).ok_or(Broken::Bad("short ZIP64 extra field"))?;
                    read += 8;
                }
            }
            return Ok(());
        }
        at += 4 + len;
    }
    Err(Broken::Bad("ZIP64 sizes without their extra field"))
}

fn small_range(
    src: &dyn Source,
    archive: &Archive,
    from: u64,
    to: u64,
    counted: &mut u64,
) -> Result<Vec<u8>, Broken> {
    match src.range(from, to).map_err(Broken::Failed)? {
        Answer::Part { total, body } if total == archive.size => {
            let want = to - from + 1;
            let mut bytes = Vec::with_capacity(want as usize);
            body.take(want)
                .read_to_end(&mut bytes)
                .map_err(|e| Broken::Failed(Failure::with("network", e)))?;
            *counted += bytes.len() as u64;
            if bytes.len() as u64 == want {
                Ok(bytes)
            } else {
                Err(Broken::Bad("the server sent fewer bytes than asked"))
            }
        }
        Answer::Part { .. } => Err(Broken::Failed(Failure::new("changed"))),
        Answer::Whole { .. } | Answer::Refused => Err(Broken::Refused),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Fetched {
    pub whole: bool,
    pub bytes: u64,
}

pub(crate) fn fetch(
    src: &dyn Source,
    archive: &Archive,
    package: &Package,
    part: &Path,
    work: &Path,
    watch: &Watch,
) -> Result<Fetched, Failure> {
    let mut counted = 0u64;
    let tail_start = archive.size.saturating_sub(TAIL);
    let found =
        small_range(src, archive, tail_start, archive.size - 1, &mut counted).and_then(|tail| {
            directory(&tail, tail_start, archive.size, &mut |from, to| {
                small_range(src, archive, from, to, &mut counted)
            })
        });
    let directory = match found {
        Ok(directory) => directory,
        Err(Broken::Failed(failure)) => return Err(failure),
        Err(Broken::Refused) => {
            (watch.say)("The server does not send parts of the release, so DVR downloads the whole archive and takes the one file from it.".into());
            return whole(src.whole()?, archive, package, part, work, watch, counted);
        }
        Err(Broken::Bad(why)) => {
            (watch.say)(format!("The release's file list could not be read in parts ({why}), so DVR downloads the whole archive and checks it."));
            return whole(src.whole()?, archive, package, part, work, watch, counted);
        }
    };
    let entry = directory
        .entries
        .iter()
        .find(|entry| entry.name == package.member)
        .ok_or_else(|| {
            Failure::with(
                "changed",
                format!("{} is not in the release", package.member),
            )
        })?;
    if entry.flags & 1 != 0 || !matches!(entry.method, 0 | 8) {
        return Err(Failure::with(
            "archive",
            format!("compression method {}", entry.method),
        ));
    }
    if entry.size != package.size {
        return Err(Failure::with("changed", format!("{} bytes", entry.size)));
    }
    let end = entry
        .offset
        .saturating_add(LOCAL_SLACK)
        .saturating_add(entry.compressed)
        .min(directory.offset)
        .min(archive.size);
    if end <= entry.offset {
        return Err(Failure::with(
            "archive",
            "the file lies outside the archive",
        ));
    }
    let to = end - 1;
    let body = match src.range(entry.offset, to)? {
        Answer::Part { total, body } if total == archive.size => body,
        Answer::Part { .. } => return Err(Failure::new("changed")),
        Answer::Whole { body } => return whole(body, archive, package, part, work, watch, counted),
        Answer::Refused => {
            return whole(src.whole()?, archive, package, part, work, watch, counted)
        }
    };
    (watch.say)(format!(
        "Downloading only {} from the release: {} of its {} bytes.",
        package.member,
        to + 1 - entry.offset,
        archive.size
    ));
    let quit = Cell::new(false);
    let mut reader = Counted::new(body, to + 1 - entry.offset, false, watch, &quit);
    let options = zip::ZipReadOptions::new()
        .override_compressed_size(entry.compressed)
        .override_uncompressed_size(entry.size)
        .override_crc(entry.crc);
    let mut file = zip::read::read_zipfile_from_stream_with_options(&mut reader, options)
        .map_err(|e| match e {
            zip::result::ZipError::Io(io) => read_failure(&io, watch),
            other => Failure::with("archive", other),
        })?
        .ok_or_else(|| Failure::with("archive", "no file where the list points"))?;
    let written = if file
        .name()
        .map(|name| name.replace('\\', "/"))
        .ok()
        .as_deref()
        == Some(package.member)
    {
        write_member(&mut file, part, package, watch)
    } else {
        Err(Failure::with(
            "changed",
            "another file where the list points",
        ))
    };
    if written.is_err() {
        quit.set(true);
    }
    drop(file);
    written?;
    Ok(Fetched {
        whole: false,
        bytes: counted + reader.got,
    })
}

fn whole(
    body: Box<dyn Read + Send>,
    archive: &Archive,
    package: &Package,
    part: &Path,
    work: &Path,
    watch: &Watch,
    counted: u64,
) -> Result<Fetched, Failure> {
    fs::create_dir_all(work).map_err(|e| write_failure(&e))?;
    let zip_path = work.join("dlss-unlocked.zip.part");
    let result = whole_into(body, archive, package, part, &zip_path, watch, counted);
    let _ = fs::remove_file(&zip_path);
    let _ = fs::remove_dir(work);
    result
}

fn whole_into(
    body: Box<dyn Read + Send>,
    archive: &Archive,
    package: &Package,
    part: &Path,
    zip_path: &Path,
    watch: &Watch,
    counted: u64,
) -> Result<Fetched, Failure> {
    let quit = Cell::new(false);
    let mut reader = Counted::new(body, archive.size, true, watch, &quit);
    let mut out = File::create(zip_path).map_err(|e| write_failure(&e))?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|e| read_failure(&e, watch))?;
        if read == 0 {
            break;
        }
        if reader.got > archive.size {
            return Err(Failure::with("changed", "larger than the pinned release"));
        }
        digest.update(&buffer[..read]);
        out.write_all(&buffer[..read])
            .map_err(|e| write_failure(&e))?;
    }
    drop(out);
    let hash = hex(digest.finish().as_ref());
    if reader.got != archive.size || hash != archive.sha256 {
        return Err(Failure::with("changed", format!("SHA-256 {hash}")));
    }
    let file = File::open(zip_path).map_err(|e| write_failure(&e))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| Failure::with("archive", e))?;
    let entry = zip.by_name(package.member).map_err(|_| {
        Failure::with(
            "changed",
            format!("{} is not in the release", package.member),
        )
    })?;
    if entry.size() != package.size {
        return Err(Failure::with("changed", format!("{} bytes", entry.size())));
    }
    write_member(entry, part, package, watch)?;
    Ok(Fetched {
        whole: true,
        bytes: counted + reader.got,
    })
}

pub(crate) fn install(
    src: &dyn Source,
    archive: &Archive,
    package: &Package,
    at: &Place,
    work: &Path,
    record: &Path,
    watch: &Watch,
) -> Result<Fetched, Failure> {
    if let Some(why) = blocked(package, at) {
        return Err(why.into());
    }
    fs::create_dir_all(&at.dir).map_err(|e| write_failure(&e))?;
    if let Some(why) = blocked(package, at) {
        return Err(why.into());
    }
    let part = at.dir.join(PART);
    let fetched =
        fetch(src, archive, package, &part, work, watch).and_then(|fetched| {
            match blocked(package, at) {
                Some(why) => Err(why.into()),
                None => Ok(fetched),
            }
        });
    let fetched = match fetched {
        Ok(fetched) => fetched,
        Err(failure) => {
            let _ = fs::remove_file(&part);
            return Err(failure);
        }
    };
    let target = at.dir.join(DLL);
    if let Err(error) = fs::rename(&part, &target) {
        let _ = fs::remove_file(&part);
        let code = if error.kind() == io::ErrorKind::PermissionDenied {
            "in_use"
        } else {
            "write"
        };
        return Err(Failure::with(code, error));
    }
    remember(record, &target, package.sha256);
    Ok(fetched)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Step {
    Connecting,
    Downloading,
    Done,
    Failed,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Fetch {
    pub repo: String,
    pub package: &'static str,
    pub step: Step,
    pub got: u64,
    pub total: u64,
    pub whole: bool,
    pub error: Option<Failure>,
}

static FETCH: Mutex<Option<Fetch>> = Mutex::new(None);
static STOP: AtomicBool = AtomicBool::new(false);

fn slot() -> MutexGuard<'static, Option<Fetch>> {
    FETCH.lock().unwrap_or_else(PoisonError::into_inner)
}

fn active(fetch: &Fetch) -> bool {
    matches!(fetch.step, Step::Connecting | Step::Downloading)
}

pub(crate) fn current() -> Option<Fetch> {
    slot().clone()
}

pub(crate) fn busy() -> bool {
    slot().as_ref().is_some_and(active)
}

pub(crate) fn stop() {
    if busy() {
        STOP.store(true, Ordering::SeqCst);
    }
}

pub(crate) fn start(
    repo: &str,
    package: &'static Package,
    at: Place,
    ctx: &Ctx,
    log: crate::dvr_runtimes::Log,
) -> Result<(), String> {
    {
        let mut slot = slot();
        if let Some(fetch) = slot.as_ref().filter(|fetch| active(fetch)) {
            return if fetch.repo == repo {
                Ok(())
            } else {
                Err(msg_str!(
                    "DLSS 5 is already downloading for another port. Wait for it to finish."
                )
                .into())
            };
        }
        STOP.store(false, Ordering::SeqCst);
        *slot = Some(Fetch {
            repo: repo.to_owned(),
            package: package.id,
            step: Step::Connecting,
            got: 0,
            total: package.download,
            whole: false,
            error: None,
        });
    }
    ctx.request_repaint();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let progress = |got: u64, total: u64, whole: bool| {
            if let Some(fetch) = slot().as_mut() {
                fetch.step = Step::Downloading;
                fetch.got = got;
                fetch.total = total;
                fetch.whole = whole;
            }
            ctx.request_repaint();
        };
        let stopped = || STOP.load(Ordering::SeqCst);
        let say = |line: String| log(format!("DLSS 5: {line}"));
        let watch = Watch {
            progress: &progress,
            stopped: &stopped,
            say: &say,
        };
        say(format!(
            "getting {} {VERSION} for {} into {}.",
            package.id,
            if package.signed {
                "RTX 50 cards"
            } else {
                "RTX 20, 30 and 40 cards"
            },
            at.dir.display()
        ));
        let work = crate::dvr_runtimes::dir().join("download").join("dlss-nr");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            install(
                &Http { url: ARCHIVE.url },
                &ARCHIVE,
                package,
                &at,
                &work,
                &record_path(),
                &watch,
            )
        }))
        .unwrap_or_else(|_| Err(Failure::with("write", "the download stopped unexpectedly")));
        match &result {
            Ok(done) => say(format!(
                "{} is ready in {} ({} bytes downloaded{}), SHA-256 checked.",
                DLL,
                at.dir.display(),
                done.bytes,
                if done.whole {
                    ", whole archive"
                } else {
                    ", only its part of the archive"
                }
            )),
            Err(failure) if failure.code == STOPPED => say("stopped, nothing was kept.".into()),
            Err(failure) => say(format!(
                "not installed ({}{}), nothing was kept.",
                failure.code,
                failure
                    .detail
                    .as_deref()
                    .map(|d| format!(": {d}"))
                    .unwrap_or_default()
            )),
        }
        if let Some(fetch) = slot().as_mut() {
            match result {
                Ok(done) => {
                    fetch.step = Step::Done;
                    fetch.whole = done.whole;
                }
                Err(failure) if failure.code == STOPPED => fetch.step = Step::Stopped,
                Err(failure) => {
                    fetch.step = Step::Failed;
                    fetch.error = Some(failure);
                }
            }
        }
        ctx.request_repaint();
    });
    Ok(())
}

#[cfg(test)]
mod tests;
