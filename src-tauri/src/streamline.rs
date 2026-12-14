use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::notify::Ctx;

pub(crate) const URL: &str = "https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip";
const ZIP_SIZE: u64 = 276_016_170;
const ZIP_SHA256: &str = "32041e51db0cab709a271b72a352281b690c2abbd669a827809401a5dd23956b";
#[cfg(windows)]
const SIGNER: &str = "NVIDIA Corporation";
const MARKER: &str = "verified.txt";

const BASE: [&str; 2] = ["sl.interposer.dll", "sl.common.dll"];
const FRAMEGEN: [&str; 4] = [
    "sl.dlss_g.dll",
    "nvngx_dlssg.dll",
    "sl.reflex.dll",
    "sl.pcl.dll",
];
const UPSCALE: [&str; 2] = ["sl.dlss.dll", "nvngx_dlss.dll"];

pub(crate) fn needed(framegen: bool, dlss: bool) -> Vec<&'static str> {
    let mut files: Vec<&'static str> = BASE.to_vec();
    if framegen {
        files.extend(FRAMEGEN);
    }
    if dlss {
        files.extend(UPSCALE);
    }
    files
}

pub(crate) fn default_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|dir| PathBuf::from(dir).join("Neptune").join("streamline"))
        .unwrap_or_default()
}

pub(crate) fn present(dir: &Path, files: &[&str]) -> Option<String> {
    if !dir.is_dir() {
        return Some(format!("no folder {}", dir.display()));
    }
    files
        .iter()
        .find(|file| !dir.join(file).is_file())
        .map(|file| format!("{file} is not in {}", dir.display()))
}

pub(crate) fn missing(dir: &Path, files: &[&str]) -> Option<String> {
    if !dir.is_dir() {
        return Some(format!("no folder {}", dir.display()));
    }
    let record = read_record(dir);
    for file in files {
        let path = dir.join(file);
        let Ok(meta) = fs::metadata(&path) else {
            return Some(format!("{file} is not in {}", dir.display()));
        };
        match record.get(*file) {
            Some((size, hash))
                if *size == meta.len() && file_sha256(&path).is_ok_and(|now| &now == hash) => {}
            _ => {
                return Some(format!(
                    "{file} is not checked as NVIDIA's: use Get NVIDIA's files"
                ))
            }
        }
    }
    None
}

fn read_record(dir: &Path) -> HashMap<String, (u64, String)> {
    fs::read_to_string(dir.join(MARKER))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let name = parts.next()?;
            let size = parts.next()?.parse().ok()?;
            let hash = parts.next()?.to_string();
            Some((name.to_string(), (size, hash)))
        })
        .collect()
}

fn file_sha256(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut context = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        context.update(&buffer[..read]);
    }
    Ok(hex(context.finish().as_ref()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn verify_and_record(dir: &Path, files: &[&str]) -> Result<(), String> {
    let mut lines = String::new();
    for file in files {
        let path = dir.join(file);
        signed_by_nvidia(&path)?;
        let size = fs::metadata(&path)
            .map_err(|error| msg!("{file} could not be read: {error}"))?
            .len();
        let hash = file_sha256(&path).map_err(|error| msg!("{file} could not be read: {error}"))?;
        lines.push_str(&format!("{file}\t{size}\t{hash}\n"));
    }
    fs::write(dir.join(MARKER), lines)
        .map_err(|error| msg!("could not record the checked files: {error}"))
}

#[cfg(windows)]
fn signed_by_nvidia(path: &Path) -> Result<(), String> {
    const SCRIPT: &str = "$s = Get-AuthenticodeSignature -LiteralPath $env:VL_SIGNED_FILE; if ($s.Status -ne 'Valid') { 'status:' + $s.Status } else { 'signer:' + $s.SignerCertificate.GetNameInfo('SimpleName', $false) }";
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let root = std::env::var_os("SystemRoot")
        .ok_or_else(|| msg!("{name}: the system folder is not known"))?;
    let powershell = PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let mut command = Command::new(powershell);
    command
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            SCRIPT,
        ])
        .env("VL_SIGNED_FILE", path)
        .stdin(std::process::Stdio::null());
    crate::launcher::hide_window(&mut command);
    let output = command
        .output()
        .map_err(|error| msg!("{name}: could not run the signature check ({error})"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.trim();
    if let Some(signer) = line.strip_prefix("signer:") {
        let signer = signer.trim();
        return if signer == SIGNER {
            Ok(())
        } else {
            Err(msg!(
                "{name} is signed by \"{signer}\", not by NVIDIA Corporation"
            ))
        };
    }
    let status = line.strip_prefix("status:").unwrap_or("unknown");
    Err(msg!("{name} is not validly signed ({status})"))
}

#[cfg(not(windows))]
fn signed_by_nvidia(_path: &Path) -> Result<(), String> {
    Err(msg_str!("NVIDIA's files are checked on Windows only.").to_string())
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Fetch {
    pub busy: bool,
    pub status: Option<String>,
    pub got: u64,
    pub total: u64,
}

pub(crate) type Shared = Arc<Mutex<Fetch>>;

fn lock(state: &Shared) -> std::sync::MutexGuard<'_, Fetch> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn start(state: &Shared, ctx: &Ctx, dir: PathBuf) {
    {
        let mut fetch = lock(state);
        if fetch.busy {
            return;
        }
        *fetch = Fetch {
            busy: true,
            status: Some(msg_str!("Connecting to GitHub…").to_string()),
            got: 0,
            total: ZIP_SIZE,
        };
    }
    let (state, ctx) = (state.clone(), ctx.clone());
    std::thread::spawn(move || {
        let set = |text: String| {
            lock(&state).status = Some(text);
            ctx.request_repaint();
        };
        let progress = |got: u64| {
            lock(&state).got = got;
            ctx.request_repaint();
        };
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            fetch_into(&dir, &progress, &set, &|| true)
        }));
        let status = match outcome {
            Ok(Ok(text)) => text,
            Ok(Err(error)) => error,
            Err(_) => {
                msg_str!("Getting NVIDIA's files stopped unexpectedly: nothing kept.").to_string()
            }
        };
        {
            let mut fetch = lock(&state);
            fetch.busy = false;
            fetch.status = Some(status);
        }
        ctx.request_repaint();
    });
}

pub(crate) const SIZE: u64 = ZIP_SIZE;

pub(crate) fn fetch_watched(
    dir: &Path,
    progress: &dyn Fn(u64),
    keep_going: &dyn Fn() -> bool,
) -> Result<String, String> {
    fetch_into(dir, progress, &|_| {}, keep_going)
}

fn fetch_into(
    dir: &Path,
    progress: &dyn Fn(u64),
    say: &dyn Fn(String),
    keep_going: &dyn Fn() -> bool,
) -> Result<String, String> {
    if dir.as_os_str().is_empty() {
        return Err(msg_str!(
            "LOCALAPPDATA is not set, so there is no folder to keep NVIDIA's files in."
        )
        .to_string());
    }
    let files = needed(true, true);
    let dir_text = dir.display().to_string();
    if dir.is_dir() && files.iter().all(|file| dir.join(file).is_file()) {
        say(msg!("Checking the files already in {dir_text}…"));
        if verify_and_record(dir, &files).is_ok() {
            return Ok(msg!(
                "NVIDIA's files are ready in {dir_text}, signed by NVIDIA Corporation."
            ));
        }
    }
    fs::create_dir_all(dir)
        .map_err(|error| msg!("Could not create {dir_text}: {error}. Nothing was kept."))?;
    let work = dir
        .parent()
        .unwrap_or(dir)
        .join(format!("streamline-download-{}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work)
        .map_err(|error| msg!("Could not create a download folder: {error}. Nothing was kept."))?;
    let result = download_and_check(&work, dir, &files, progress, say, keep_going);
    let _ = fs::remove_dir_all(&work);
    result.map(|()| msg!("NVIDIA's files are ready in {dir_text}, signed by NVIDIA Corporation."))
}

fn download_and_check(
    work: &Path,
    dir: &Path,
    files: &[&str],
    progress: &dyn Fn(u64),
    say: &dyn Fn(String),
    keep_going: &dyn Fn() -> bool,
) -> Result<(), String> {
    let zip_path = work.join("streamline-sdk.zip");
    let response = crate::net::download_agent()
        .get(URL)
        .set("User-Agent", "DVR Launcher")
        .timeout(Duration::from_secs(3600))
        .call()
        .map_err(|error| match error {
            ureq::Error::Status(code, _) => msg!("GitHub answered {code}: nothing was downloaded."),
            other => msg!("Could not reach GitHub: {other}. Nothing was kept."),
        })?;
    let mut body = response.into_reader();
    let mut out = File::create(&zip_path)
        .map_err(|error| msg!("Could not write the download: {error}. Nothing was kept."))?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 20];
    let mut got: u64 = 0;
    let mut shown = Instant::now();
    loop {
        let read = body.read(&mut buffer).map_err(|error| {
            msg!("The download stopped at {got} bytes ({error}). Nothing was kept.")
        })?;
        if read == 0 {
            break;
        }
        if !keep_going() {
            return Err(crate::dvr_kits::STOPPED.into());
        }
        got += read as u64;
        if got > ZIP_SIZE {
            return Err(
                msg_str!("The download is larger than NVIDIA's release: nothing kept.").to_string(),
            );
        }
        digest.update(&buffer[..read]);
        out.write_all(&buffer[..read])
            .map_err(|error| msg!("Could not write the download: {error}. Nothing was kept."))?;
        if shown.elapsed() > Duration::from_millis(400) {
            shown = Instant::now();
            progress(got);
            let (done, total) = (got >> 20, ZIP_SIZE >> 20);
            say(msg!(
                "Downloading NVIDIA's Streamline SDK: {done} of {total} MB"
            ));
        }
    }
    drop(out);
    if got != ZIP_SIZE {
        return Err(msg!(
            "The download ended early at {got} bytes: nothing kept."
        ));
    }
    let hash = hex(digest.finish().as_ref());
    if hash != ZIP_SHA256 {
        return Err(
            msg_str!("The download's SHA-256 is not NVIDIA's release's: nothing kept.").to_string(),
        );
    }
    say(msg_str!("Checking NVIDIA's signatures…").to_string());
    let mut archive =
        zip::ZipArchive::new(File::open(&zip_path).map_err(|error| error.to_string())?)
            .map_err(|error| msg!("Could not read the SDK: {error}. Nothing was kept."))?;
    let mut extracted = Vec::new();
    for file in files {
        let wanted = format!("bin/x64/{file}");
        let mut found = None;
        for index in 0..archive.len() {
            let name = archive
                .by_index(index)
                .ok()
                .and_then(|entry| entry.name().ok().map(|name| name.replace('\\', "/")))
                .unwrap_or_default();
            if name.eq_ignore_ascii_case(&wanted)
                || name.to_ascii_lowercase().ends_with(&format!("/{wanted}"))
            {
                found = Some(index);
                break;
            }
        }
        let index = found.ok_or_else(|| msg!("{file} is not in the SDK: nothing kept."))?;
        let fresh = work.join(file);
        let mut entry = archive.by_index(index).map_err(|error| {
            msg!("Could not read {file} from the SDK: {error}. Nothing was kept.")
        })?;
        let mut out = File::create(&fresh)
            .map_err(|error| msg!("Could not write {file}: {error}. Nothing was kept."))?;
        io::copy(&mut entry, &mut out)
            .map_err(|error| msg!("Could not write {file}: {error}. Nothing was kept."))?;
        drop(out);
        extracted.push(*file);
    }
    for file in &extracted {
        signed_by_nvidia(&work.join(file))?;
    }
    let _ = fs::remove_file(dir.join(MARKER));
    for file in &extracted {
        fs::rename(work.join(file), dir.join(file))
            .or_else(|_| fs::copy(work.join(file), dir.join(file)).map(|_| ()))
            .map_err(|error| msg!("Could not keep {file}: {error}. The files are not usable until Get NVIDIA's files runs again."))?;
    }
    verify_and_record(dir, files)
}

#[cfg(test)]
pub(crate) fn record_for_tests(dir: &Path, files: &[&str]) {
    let mut lines = String::new();
    for file in files {
        let path = dir.join(file);
        if let (Ok(meta), Ok(hash)) = (fs::metadata(&path), file_sha256(&path)) {
            lines.push_str(&format!("{file}\t{}\t{hash}\n", meta.len()));
        }
    }
    fs::write(dir.join(MARKER), lines).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vl-streamline-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_files_for_each_switch_are_the_ones_neptune_checks() {
        assert_eq!(needed(false, false), ["sl.interposer.dll", "sl.common.dll"]);
        assert_eq!(needed(true, false).len(), 6);
        assert_eq!(needed(true, true).len(), 8);
        assert!(needed(false, true).contains(&"nvngx_dlss.dll"));
    }

    #[test]
    fn a_file_is_used_only_once_its_record_matches_its_contents() {
        let dir = scratch("record");
        let files = needed(false, false);
        for file in &files {
            fs::write(dir.join(file), b"not really a dll").unwrap();
        }
        assert!(missing(&dir, &files).is_some_and(|why| why.contains("not checked as NVIDIA's")));
        record_for_tests(&dir, &files);
        assert_eq!(missing(&dir, &files), None);
        fs::write(dir.join(files[0]), b"NOT really a dll").unwrap();
        assert!(missing(&dir, &files).is_some_and(|why| why.contains(files[0])));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_missing_file_is_named() {
        let dir = scratch("missing");
        let why = missing(&dir, &needed(false, false)).unwrap();
        assert!(why.contains("sl.interposer.dll is not in"), "{why}");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    #[ignore]
    fn real_download_keeps_nvidia_signed_files() {
        let dir = default_dir();
        let result = fetch_into(&dir, &|_| {}, &|line| eprintln!("{line}"), &|| true);
        let files = needed(true, true);
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(missing(&dir, &files), None);
    }
}
