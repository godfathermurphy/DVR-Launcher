use crate::notify::Ctx;
use serde::Deserialize;
use std::fs;
use std::io::Read;
#[cfg(windows)]
use std::io::Write;
#[cfg(target_os = "macos")]
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::Duration;

use crate::brand::{RELEASE_ASSET as ASSET, REPOSITORY};

pub const RELEASES: &str = "https://github.com/godfathermurphy/DVR-Launcher/releases";
const MANIFEST: &str = "latest.json";
pub const SELF_UPDATE: bool = cfg!(any(windows, target_os = "macos"));
const MAX_ANSWER: u64 = 1024 * 1024;
const MAX_BYTES: u64 = 1024 * 1024 * 1024;

#[derive(Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Clone, Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
}

#[cfg_attr(all(unix, not(target_os = "macos")), allow(dead_code))]
pub struct DownloadedUpdate {
    pub path: PathBuf,
    size: u64,
    digest: String,
    tag: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Install,
    Newer,
    Pulled,
    Unknown,
    NoAnswer,
}

pub(crate) fn verdict(downloaded: &str, latest: Option<Option<&str>>) -> Verdict {
    let Some(latest) = latest else {
        return Verdict::Unknown;
    };
    match (latest.and_then(version), version(downloaded)) {
        (Some(latest), Some(have)) if latest == have => Verdict::Install,
        (Some(latest), Some(have)) if latest > have => Verdict::Newer,
        (Some(_), Some(_)) => Verdict::Pulled,
        _ => Verdict::NoAnswer,
    }
}

fn newest_tag() -> Option<String> {
    match manifest_release().ok()? {
        Lookup::Found(release) => Some(release.tag_name),
        _ => None,
    }
}

const LATEST_FRESH: Duration = Duration::from_secs(15 * 60);
const LATEST_REFRESH: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
struct Latest {
    answer: Option<(std::time::Instant, Option<String>)>,
    asking: bool,
}

fn remember_latest(latest: &std::sync::Mutex<Latest>) {
    let tag = newest_tag();
    let mut latest = latest
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    latest.answer = Some((std::time::Instant::now(), tag));
    latest.asking = false;
}

#[derive(Default)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Release),
    Downloading,
    Downloaded(DownloadedUpdate),
    Failed(String),
    Limited(u64),
}

#[derive(Default)]
pub struct Updater {
    pub state: State,
    pub restart_requested: bool,
    pub restart_error: Option<String>,
    pub release: Option<Release>,
    pub progress: Arc<Progress>,
    result: Option<Receiver<Result<State, String>>>,
    checked_at: Option<std::time::Instant>,
    latest: Arc<std::sync::Mutex<Latest>>,
}

#[derive(Default)]
pub struct Progress {
    pub got: AtomicU64,
    pub total: AtomicU64,
}

impl Progress {
    pub fn read(&self) -> (u64, u64) {
        (
            self.got.load(Ordering::Relaxed),
            self.total.load(Ordering::Relaxed),
        )
    }
}

impl Updater {
    pub fn poll(&mut self) {
        let Some(result) = &self.result else { return };
        self.state = match result.try_recv() {
            Ok(Ok(state)) => state,
            Ok(Err(error)) => State::Failed(error),
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => {
                State::Failed(msg_str!("Update task stopped unexpectedly.").into())
            }
        };
        self.result = None;
        self.keep_release();
    }

    fn keep_release(&mut self) {
        match &self.state {
            State::Available(release) => self.release = Some(release.clone()),
            State::Current => self.release = None,
            _ => {}
        }
    }

    pub fn check(&mut self, ctx: &Ctx) {
        self.restart_requested = false;
        self.restart_error = None;
        self.checked_at = Some(std::time::Instant::now());
        self.start(ctx, State::Checking, check_release);
    }

    pub fn check_if_due(&mut self, ctx: &Ctx, every: Duration) -> bool {
        self.poll();
        let quiet = match &self.state {
            State::Idle | State::Current => true,
            State::Failed(_) => self.release.is_none(),
            State::Limited(until) => crate::github::now() >= *until,
            _ => false,
        };
        let due = self.checked_at.is_none_or(|at| at.elapsed() >= every);
        if quiet && due && self.result.is_none() {
            self.check(ctx);
            return true;
        }
        false
    }

    pub fn download(&mut self, ctx: &Ctx) {
        if !SELF_UPDATE {
            return;
        }
        let release = match (&self.state, &self.release) {
            (State::Available(release), _) => release.clone(),
            (State::Failed(_) | State::Limited(_), Some(release)) => release.clone(),
            _ => return,
        };
        self.restart_requested = true;
        self.restart_error = None;
        let progress = Arc::new(Progress::default());
        self.progress = progress.clone();
        let repaint = ctx.clone();
        let latest = self.latest.clone();
        self.start(ctx, State::Downloading, move || {
            let state = download_release(&release, &progress, &repaint)?;
            remember_latest(&latest);
            Ok(state)
        });
    }

    pub fn check_and_download(&mut self, ctx: &Ctx) {
        if !SELF_UPDATE {
            self.check(ctx);
            return;
        }
        self.restart_requested = true;
        self.restart_error = None;
        self.checked_at = Some(std::time::Instant::now());
        let progress = Arc::new(Progress::default());
        self.progress = progress.clone();
        let repaint = ctx.clone();
        let latest = self.latest.clone();
        self.start(ctx, State::Downloading, move || match check_release()? {
            State::Available(release) => {
                let state = download_release(&release, &progress, &repaint)?;
                remember_latest(&latest);
                Ok(state)
            }
            other => Ok(other),
        });
    }

    pub(crate) fn verdict_for(&self, update: &DownloadedUpdate) -> Verdict {
        let latest = self
            .latest
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let fresh = latest
            .answer
            .as_ref()
            .filter(|(at, _)| at.elapsed() < LATEST_FRESH)
            .map(|(_, tag)| tag.as_deref());
        verdict(&update.tag, fresh)
    }

    pub(crate) fn ask_latest(&self, ctx: &Ctx, older_than: Duration) {
        {
            let mut latest = self
                .latest
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let recent = latest
                .answer
                .as_ref()
                .is_some_and(|(at, _)| at.elapsed() < older_than);
            if latest.asking || recent {
                return;
            }
            latest.asking = true;
        }
        let latest = self.latest.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            remember_latest(&latest);
            ctx.request_repaint();
        });
    }

    pub(crate) fn keep_latest_fresh(&self, ctx: &Ctx) {
        if matches!(self.state, State::Downloaded(_)) {
            self.ask_latest(ctx, LATEST_REFRESH);
        }
    }

    fn start(
        &mut self,
        ctx: &Ctx,
        state: State,
        task: impl FnOnce() -> Result<State, String> + Send + 'static,
    ) {
        self.state = state;
        let (send, receive) = mpsc::channel();
        self.result = Some(receive);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(task());
            ctx.request_repaint();
        });
    }
}

fn agent() -> ureq::Agent {
    crate::net::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(crate::brand::USER_AGENT)
        .build()
}

fn version(tag: &str) -> Option<[u32; 3]> {
    let mut parts = tag.strip_prefix('v').unwrap_or(tag).split('.');
    let mut version = [0; 3];
    for number in &mut version {
        let part = parts.next()?;
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(version)
}

fn check_release() -> Result<State, String> {
    let release = match manifest_release()? {
        Lookup::Found(release) => release,
        Lookup::Limited(until) => return Ok(State::Limited(until)),
        Lookup::Missing => match api_release()? {
            Lookup::Found(release) => release,
            Lookup::Limited(until) => return Ok(State::Limited(until)),
            Lookup::Missing => return Ok(State::Current),
        },
    };
    let available = version(&release.tag_name)
        .ok_or(msg_str!("The release tag is not a supported version."))?;
    let current =
        version(env!("CARGO_PKG_VERSION")).ok_or(msg_str!("The installed version is invalid."))?;
    if available > current && (!SELF_UPDATE || pick_asset(&release, ASSET).is_ok()) {
        Ok(State::Available(release))
    } else {
        Ok(State::Current)
    }
}

enum Lookup {
    Found(Release),
    Missing,
    Limited(u64),
}

#[derive(Deserialize)]
struct Manifest {
    tag_name: String,
    assets: Vec<ManifestAsset>,
}

#[derive(Deserialize)]
struct ManifestAsset {
    name: String,
    size: u64,
    sha256: String,
}

fn parse_manifest(bytes: &[u8]) -> Option<Release> {
    let manifest: Manifest = serde_json::from_slice(bytes).ok()?;
    version(&manifest.tag_name)?;
    Some(Release {
        tag_name: manifest.tag_name,
        assets: manifest
            .assets
            .into_iter()
            .map(|asset| {
                let hex = asset.sha256.len() == 64
                    && asset.sha256.bytes().all(|byte| byte.is_ascii_hexdigit());
                Asset {
                    name: asset.name,
                    size: asset.size,
                    digest: hex.then(|| format!("sha256:{}", asset.sha256)),
                }
            })
            .collect(),
    })
}

fn manifest_release() -> Result<Lookup, String> {
    let url = format!("{RELEASES}/latest/download/{MANIFEST}");
    match agent().get(&url).call() {
        Ok(response) => {
            let mut bytes = Vec::new();
            response
                .into_reader()
                .take(MAX_ANSWER)
                .read_to_end(&mut bytes)
                .map_err(|error| error.to_string())?;
            Ok(parse_manifest(&bytes).map_or(Lookup::Missing, Lookup::Found))
        }
        Err(ureq::Error::Status(status, response)) => {
            let header = |name: &str| response.header(name).map(str::to_owned);
            Ok(
                match crate::github::limit_of(status, header, "", crate::github::now()) {
                    Some(until) => Lookup::Limited(until),
                    None => Lookup::Missing,
                },
            )
        }
        Err(error) => Err(error.to_string()),
    }
}

fn api_release() -> Result<Lookup, String> {
    let url = format!("https://api.github.com/repos/{REPOSITORY}/releases/latest");
    match crate::github::get(&url, MAX_ANSWER) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Lookup::Found)
            .map_err(|error| error.to_string()),
        Err(crate::github::Error::Status(404)) => Ok(Lookup::Missing),
        Err(crate::github::Error::Limited(until)) => Ok(Lookup::Limited(until)),
        Err(crate::github::Error::Status(status)) => Err(msg!(
            "GitHub answered the update check with an error (HTTP {status})."
        )),
        Err(crate::github::Error::TooLarge) => {
            Err(msg_str!("GitHub’s answer to the update check was too large.").into())
        }
        Err(crate::github::Error::Other(error)) => Err(error),
    }
}

pub fn limit_message(until: u64, now: u64) -> String {
    if until <= now {
        return msg_str!("GitHub was limiting requests from your network. Try again now, or download the update from the releases page.").into();
    }
    let minutes = (until - now).div_ceil(60);
    msg!("GitHub is limiting requests from your network right now. Try again in {minutes} min, or download the update from the releases page.")
}

fn pick_asset<'a>(release: &'a Release, asset_name: &str) -> Result<&'a Asset, String> {
    release
        .assets
        .iter()
        .find(|asset| asset.name == asset_name)
        .ok_or_else(|| msg!("This release has no {file} download.", file = asset_name))
}

fn download_release(release: &Release, progress: &Progress, ctx: &Ctx) -> Result<State, String> {
    let asset = pick_asset(release, ASSET)?;
    let digest = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .ok_or(msg_str!(
            "GitHub did not provide a SHA-256 checksum for the download."
        ))?;
    if !size_accepted(asset.size) {
        return Err(msg_str!("The download size is outside the supported limit.").into());
    }
    let url = format!("{RELEASES}/download/{}/{ASSET}", release.tag_name);
    let body = match crate::steady::open(crate::net::download_agent(), &url, ASSET, &|_| {}) {
        Ok(body) => body,
        Err(error) => match *error {
            ureq::Error::Status(status, response) => {
                let header = |name: &str| response.header(name).map(str::to_owned);
                return match crate::github::limit_of(status, header, "", crate::github::now()) {
                    Some(until) => Ok(State::Limited(until)),
                    None => Err(ureq::Error::Status(status, response).to_string()),
                };
            }
            other => return Err(other.to_string()),
        },
    };
    progress.total.store(asset.size, Ordering::Relaxed);
    let reader = body.take(asset.size + 1);
    let mut told = 0u64;
    let step = (asset.size / 100).max(1);
    let bytes = read_counting(reader, asset.size, |got| {
        progress.got.store(got, Ordering::Relaxed);
        if got - told >= step {
            told = got;
            ctx.request_repaint();
        }
    })
    .map_err(|error| error.to_string())?;
    if !matches_asset(&bytes, asset.size, digest) {
        return Err(
            msg_str!("The download did not match GitHub’s size and SHA-256 checksum.").into(),
        );
    }
    let updates = crate::default_workspace().join("updates");
    for old in crate::housekeeping::other_updates(&updates, &release.tag_name) {
        let _ = fs::remove_dir_all(old);
    }
    let folder = updates.join(&release.tag_name);
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let temporary = folder.join(format!("{ASSET}.{}.tmp", std::process::id()));
    let executable = folder.join(ASSET);
    fs::write(&temporary, bytes).map_err(|error| error.to_string())?;
    if let Err(error) = fs::rename(&temporary, &executable) {
        let _ = fs::remove_file(temporary);
        return Err(error.to_string());
    }
    Ok(State::Downloaded(DownloadedUpdate {
        tag: release.tag_name.clone(),
        path: executable,
        size: asset.size,
        digest: digest.to_owned(),
    }))
}

fn size_accepted(size: u64) -> bool {
    size > 0 && size <= MAX_BYTES
}

fn read_counting(
    mut reader: impl Read,
    size: u64,
    mut got: impl FnMut(u64),
) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(size as usize);
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let read = match reader.read(&mut chunk) {
            Ok(0) => return Ok(bytes),
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        bytes.extend_from_slice(&chunk[..read]);
        got(bytes.len() as u64);
    }
}

#[cfg(windows)]
static PLACED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn placed() -> bool {
    #[cfg(windows)]
    {
        PLACED.load(Ordering::Relaxed)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
pub fn install_on_exit(update: &DownloadedUpdate) -> Result<(), String> {
    if PLACED.load(Ordering::Relaxed) {
        return Ok(());
    }
    swap_in(update, None)
}

#[cfg(not(windows))]
pub fn install_on_exit(_update: &DownloadedUpdate) -> Result<(), String> {
    Ok(())
}

#[cfg(windows)]
pub fn restart_with(update: &DownloadedUpdate, quiet: bool) -> Result<(), String> {
    if PLACED.load(Ordering::Relaxed) {
        return Err(msg_str!("No update is ready.").into());
    }
    swap_in(update, Some(quiet))
}

#[cfg(windows)]
fn swap_in(update: &DownloadedUpdate, start: Option<bool>) -> Result<(), String> {
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let staged = executable.with_extension(format!("vilauncher-{}.tmp", std::process::id()));
    let backup = executable.with_extension("vilauncher-previous.exe");
    let source = fs::File::open(&update.path)
        .map_err(|error| msg!("Could not open the downloaded update: {error}"))?;
    let mut bytes = Vec::new();
    source
        .take(update.size + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if !matches_asset(&bytes, update.size, &update.digest) {
        return Err(msg_str!(
            "The downloaded update changed on disk. Check for updates and download it again."
        )
        .into());
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged)
        .map_err(|error| msg!("Could not stage the update beside DVR Launcher: {error}"))?;
    let write_result = file.write_all(&bytes).and_then(|_| file.sync_all());
    drop(file);
    let result = (|| -> Result<(), String> {
        write_result.map_err(|error| msg!("Could not save the staged update: {error}"))?;
        match fs::remove_file(&backup) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(msg!("Could not remove the previous update backup: {error}")),
        }
        fs::rename(&executable, &backup)
            .map_err(|error| msg!("Could not move the running launcher aside: {error}"))?;
        let restore = |message: String| match fs::rename(&backup, &executable) {
            Ok(()) => message,
            Err(error) => msg!(
                "{message} Could not restore the previous version: {error}. Backup: {path}",
                path = backup.display()
            ),
        };
        fs::rename(&staged, &executable)
            .map_err(|error| restore(msg!("Could not put the update in place: {error}")))?;
        if let Some(quiet) = start {
            if let Err(error) = std::process::Command::new(&executable)
                .arg("--updated")
                .arg(format!("--after={}", std::process::id()))
                .args(quiet.then_some("--hidden"))
                .spawn()
            {
                let error = crate::elevation::blocked_start(&error, crate::brand::NAME)
                    .unwrap_or_else(|| error.to_string());
                return Err(restore(msg!("Could not start the new version: {error}")));
            }
        }
        PLACED.store(true, Ordering::Relaxed);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
}

#[cfg(target_os = "macos")]
fn copy_bundle(from: &PathBuf, to: &Path) -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/ditto")
        .arg(from)
        .arg(to)
        .status()
        .map_err(|error| format!("ditto did not run: {error}"))?;
    status
        .success()
        .then_some(())
        .ok_or_else(|| "ditto could not copy the new app bundle".to_string())
}

#[cfg(target_os = "macos")]
fn clear_quarantine(path: &Path) {
    let _ = std::process::Command::new("/usr/bin/xattr")
        .args(["-dr", "com.apple.quarantine"])
        .arg(path)
        .status();
}

#[cfg(target_os = "macos")]
pub fn restart_with(update: &DownloadedUpdate, quiet: bool) -> Result<(), String> {
    fn quoted(path: &std::path::Path) -> String {
        format!("'{}'", path.display().to_string().replace('\'', "'\\''"))
    }

    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let bundle = exe
        .ancestors()
        .find(|part| part.extension().is_some_and(|ext| ext == "app"))
        .ok_or("The launcher is not running from an .app bundle, so it cannot replace itself.")?
        .to_path_buf();
    let parent = bundle
        .parent()
        .ok_or("The app bundle has no folder.")?
        .to_path_buf();
    let name = bundle
        .file_name()
        .ok_or("The app bundle has no name.")?
        .to_owned();
    let stem = name.to_string_lossy().trim_end_matches(".app").to_owned();
    let backup = parent.join(format!(".{stem}.previous"));
    let source = fs::File::open(&update.path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    source
        .take(update.size + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if !matches_asset(&bytes, update.size, &update.digest) {
        return Err(
            "The downloaded update changed on disk. Check for updates and download it again."
                .into(),
        );
    }
    let staging = update
        .path
        .with_file_name(format!("staged-{}", std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|error| error.to_string())?;
    let unpack = std::process::Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(&update.path)
        .arg("-C")
        .arg(&staging)
        .status()
        .map_err(|error| format!("Could not unpack the update: {error}"))?;
    if !unpack.success() {
        return Err("The downloaded update could not be unpacked.".into());
    }
    let staged_app = fs::read_dir(&staging)
        .map_err(|error| error.to_string())?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| path.extension().is_some_and(|ext| ext == "app") && path.is_dir())
        .ok_or("The update archive holds no .app bundle.")?;
    let program = staged_app.join("Contents").join("MacOS");
    let ok = fs::read_dir(&program)
        .ok()
        .map(|mut entries| entries.any(|e| e.is_ok_and(|e| e.path().is_file())))
        .unwrap_or(false);
    if !ok {
        return Err("The update's app bundle holds no program.".into());
    }

    let target = parent.join(format!(".{stem}.incoming.app"));
    if parent_is_read_only(&parent) {
        let script = format!(
            "rm -rf {target} && /usr/bin/ditto {staged} {target} && rm -rf {bundle} && mv {target} {bundle}",
            target = quoted(&target),
            staged = quoted(&staged_app),
            bundle = quoted(&bundle),
        );
        let script = script.replace('\\', "\\\\").replace('"', "\\\"");
        let status = std::process::Command::new("/usr/bin/osascript")
            .args([
                "-e",
                &format!("do shell script \"{script}\" with administrator privileges"),
            ])
            .status()
            .map_err(|error| {
                format!("{error} (the update is ready in {})", staged_app.display())
            })?;
        if !status.success() {
            return Err(format!(
                "macOS did not allow replacing the app. Move it to a folder you own, or install the update from {} yourself.",
                staged_app.display()
            ));
        }
    } else {
        let _ = fs::remove_dir_all(&target);
        if let Err(error) = copy_bundle(&staged_app, &target) {
            let _ = fs::remove_dir_all(&target);
            return Err(format!("Could not put the update in place: {error}"));
        }
        clear_quarantine(&target);
        let _ = fs::remove_dir_all(&backup);
        if let Err(error) = fs::rename(&bundle, &backup) {
            let _ = fs::remove_dir_all(&target);
            return Err(format!(
                "Could not move the running launcher aside: {error}"
            ));
        }
        if let Err(error) = fs::rename(&target, &bundle) {
            let _ = fs::rename(&backup, &bundle);
            let _ = fs::remove_dir_all(&target);
            return Err(format!("Could not put the update in place: {error}"));
        }
    }
    let started = std::process::Command::new("/usr/bin/open")
        .args(["-n"])
        .arg(&bundle)
        .args(["--args", "--updated"])
        .args(quiet.then_some("--hidden"))
        .spawn();
    let _ = fs::remove_dir_all(&staging);
    match started {
        Ok(_) => Ok(()),
        Err(error) => Err(format!(
            "The update is in place but could not be started: {error}. Open DVR Launcher from Applications."
        )),
    }
}

#[cfg(target_os = "macos")]
fn parent_is_read_only(parent: &std::path::Path) -> bool {
    let probe = parent.join(format!(".vilauncher-write-{}", std::process::id()));
    match fs::write(&probe, b"probe") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            false
        }
        Err(_) => true,
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn restart_with(_update: &DownloadedUpdate, _quiet: bool) -> Result<(), String> {
    Err(format!("Download the new version from {RELEASES}."))
}

fn matches_asset(bytes: &[u8], size: u64, sha256: &str) -> bool {
    let actual = ring::digest::digest(&ring::digest::SHA256, bytes);
    let actual: String = actual
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    bytes.len() as u64 == size && actual.eq_ignore_ascii_case(sha256)
}

#[cfg(test)]
#[test]
fn release_links_follow_the_brand() {
    assert_eq!(
        RELEASES,
        format!("https://github.com/{REPOSITORY}/releases")
    );
    assert_eq!(RELEASES, format!("{}/releases", crate::brand::SOURCE_URL));
}

#[cfg(test)]
fn release_fixture(tag: &str) -> Release {
    Release {
        tag_name: tag.into(),
        assets: Vec::new(),
    }
}

#[cfg(test)]
#[test]
fn a_running_launcher_checks_again_only_when_quiet_and_due() {
    let ctx = Ctx::new(|| {});
    let mut busy = Updater {
        state: State::Downloading,
        ..Updater::default()
    };
    assert!(!busy.check_if_due(&ctx, Duration::ZERO));
    let mut fresh = Updater {
        state: State::Current,
        checked_at: Some(std::time::Instant::now()),
        ..Updater::default()
    };
    assert!(!fresh.check_if_due(&ctx, Duration::from_secs(3600)));
    let mut limited = Updater {
        state: State::Limited(crate::github::now() + 600),
        ..Updater::default()
    };
    assert!(!limited.check_if_due(&ctx, Duration::ZERO));
    let mut found = Updater {
        state: State::Available(release_fixture("v9.0.0")),
        ..Updater::default()
    };
    assert!(!found.check_if_due(&ctx, Duration::ZERO));
    let mut failed_download = Updater {
        state: State::Failed("offline".into()),
        release: Some(release_fixture("v9.0.0")),
        ..Updater::default()
    };
    assert!(!failed_download.check_if_due(&ctx, Duration::ZERO));
}

#[cfg(test)]
#[test]
fn the_release_found_is_kept_through_its_download_and_a_failure() {
    let mut updater = Updater {
        state: State::Available(release_fixture("v9.0.0")),
        ..Updater::default()
    };
    updater.keep_release();
    updater.state = State::Failed("offline".into());
    updater.keep_release();
    assert_eq!(
        updater.release.as_ref().map(|r| r.tag_name.as_str()),
        Some("v9.0.0")
    );
    updater.state = State::Current;
    updater.keep_release();
    assert!(updater.release.is_none());
}

#[cfg(test)]
#[test]
fn compares_stable_versions_numerically() {
    assert!(version("v0.10.0") > version("0.2.0"));
    assert_eq!(version("v0.2.0"), version("0.2.0"));
    assert!(version("v0.3.0-beta").is_none());
    assert!(version("v0.3.0/other").is_none());
}

#[cfg(test)]
#[test]
fn a_downloaded_update_installs_only_while_it_is_the_latest_release() {
    assert_eq!(verdict("v0.1.12", Some(Some("v0.1.12"))), Verdict::Install);
    assert_eq!(verdict("v0.1.12", Some(Some("0.1.12"))), Verdict::Install);
    assert_eq!(verdict("v0.1.12", Some(Some("v0.1.13"))), Verdict::Newer);
    assert_eq!(verdict("v0.1.12", Some(Some("v0.1.11"))), Verdict::Pulled);
    assert_eq!(verdict("v0.1.12", Some(None)), Verdict::NoAnswer);
    assert_eq!(verdict("v0.1.12", Some(Some("nightly"))), Verdict::NoAnswer);
    assert_eq!(verdict("v0.1.12", None), Verdict::Unknown);
    let updater = Updater::default();
    let update = DownloadedUpdate {
        path: PathBuf::from("dvr.exe"),
        size: 1,
        digest: String::new(),
        tag: "v0.1.12".into(),
    };
    assert_eq!(updater.verdict_for(&update), Verdict::Unknown);
    updater.latest.lock().unwrap().answer = Some((std::time::Instant::now(), None));
    assert_eq!(updater.verdict_for(&update), Verdict::NoAnswer);
    updater.latest.lock().unwrap().answer =
        Some((std::time::Instant::now(), Some("v0.1.12".into())));
    assert_eq!(updater.verdict_for(&update), Verdict::Install);
    let old = std::time::Instant::now().checked_sub(LATEST_FRESH + Duration::from_secs(1));
    if let Some(old) = old {
        updater.latest.lock().unwrap().answer = Some((old, Some("v0.1.12".into())));
        assert_eq!(updater.verdict_for(&update), Verdict::Unknown);
    }
}

#[cfg(test)]
#[test]
fn the_system_s_asset_is_picked_from_a_release() {
    let release = Release {
        tag_name: "v1.2.3".into(),
        assets: vec![
            Asset {
                name: "DVR-Launcher.exe".into(),
                size: 1,
                digest: None,
            },
            Asset {
                name: "DVR-Launcher-macos.app.tar.gz".into(),
                size: 2,
                digest: None,
            },
        ],
    };
    let picked = pick_asset(&release, ASSET);
    if cfg!(windows) {
        assert_eq!(picked.unwrap().size, 1);
    } else if cfg!(target_os = "macos") {
        assert_eq!(picked.unwrap().size, 2);
    } else {
        assert!(picked.is_err());
    }
    assert!(pick_asset(&release, "DVR-Launcher-linux").is_err());
}

#[cfg(test)]
#[test]
fn rejects_changed_or_truncated_downloads() {
    let known = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert!(matches_asset(b"abc", 3, known));
    assert!(!matches_asset(b"abd", 3, known));
    assert!(!matches_asset(b"abc", 4, known));
}

#[cfg(test)]
#[test]
fn a_download_read_goes_on_after_an_interruption() {
    struct Flaky {
        parts: Vec<std::io::Result<Vec<u8>>>,
    }
    impl Read for Flaky {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            if self.parts.is_empty() {
                return Ok(0);
            }
            let part = self.parts.remove(0)?;
            out[..part.len()].copy_from_slice(&part);
            Ok(part.len())
        }
    }
    let interrupted = || Err(std::io::Error::from(std::io::ErrorKind::Interrupted));
    let reader = Flaky {
        parts: vec![
            interrupted(),
            Ok(b"ab".to_vec()),
            interrupted(),
            Ok(b"c".to_vec()),
        ],
    };
    let mut seen = Vec::new();
    let bytes = read_counting(reader, 3, |got| seen.push(got)).unwrap();
    assert_eq!(bytes, b"abc");
    assert_eq!(seen, [2, 3]);

    let broken = Flaky {
        parts: vec![Ok(b"a".to_vec()), Err(std::io::Error::other("reset"))],
    };
    assert!(read_counting(broken, 3, |_| {}).is_err());
}

#[cfg(test)]
#[test]
fn the_manifest_describes_the_release_as_the_api_does() {
    let digest = "ab".repeat(32);
    let manifest = format!(
        r#"{{"version":"9.1.0","tag_name":"v9.1.0","assets":[
            {{"name":"DVR-Launcher.exe","size":12,"sha256":"{digest}","url":"{RELEASES}/download/v9.1.0/DVR-Launcher.exe"}},
            {{"name":"DVR-Launcher-macos.app.tar.gz","size":34,"sha256":"not hex"}}]}}"#
    );
    let release = parse_manifest(manifest.as_bytes()).unwrap();
    assert_eq!(release.tag_name, "v9.1.0");
    assert_eq!(release.assets[0].name, "DVR-Launcher.exe");
    assert_eq!(release.assets[0].size, 12);
    assert_eq!(release.assets[0].digest, Some(format!("sha256:{digest}")));
    assert_eq!(release.assets[1].digest, None);
    assert!(parse_manifest(b"<html>").is_none());
    assert!(parse_manifest(br#"{"tag_name":"nightly","assets":[]}"#).is_none());
}

#[cfg(test)]
#[test]
fn release_files_the_size_of_2_1_are_accepted() {
    assert!(size_accepted(87_407_104));
    assert!(size_accepted(148_879_395));
    assert!(size_accepted(600 * 1024 * 1024));
    assert!(!size_accepted(0));
    assert!(!size_accepted(MAX_BYTES + 1));
}

#[cfg(test)]
#[test]
fn the_limit_message_counts_the_minutes_left() {
    assert!(limit_message(1_000 + 61, 1_000).contains("Try again in 2 min"));
    assert!(limit_message(1_000 + 5, 1_000).contains("Try again in 1 min"));
    assert!(limit_message(1_000, 1_000).contains("Try again now"));
}
