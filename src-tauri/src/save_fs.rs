use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(crate) type Sum = (u64, [u8; 32]);
pub(crate) type Fingerprint = BTreeMap<PathBuf, Sum>;

pub(crate) const CRASHED: i32 = 86;
const WAITS_MS: [u64; 8] = [50, 100, 200, 400, 700, 1000, 1200, 1350];
const TEMP_MARK: &str = ".dvr-tmp-";
pub(crate) const TRASH: &str = ".trash-";

#[derive(Debug)]
pub(crate) enum Trouble {
    Redirected,
    Changed,
    NoSpace { drive: String, needed: u64 },
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Trouble::Redirected => {
                f.write_str(msg_str!("part of the story is a link to another folder"))
            }
            Trouble::Changed => f.write_str(msg_str!("the game was saving at the same time")),
            Trouble::NoSpace { drive, needed } => f.write_str(&msg!(
                "there isn't enough space on {drive} ({needed} needed)",
                needed = size_text(*needed)
            )),
        }
    }
}

impl std::error::Error for Trouble {}

pub(crate) fn trouble(kind: Trouble) -> io::Error {
    io::Error::other(kind)
}

pub(crate) fn trouble_of(error: &io::Error) -> Option<&Trouble> {
    error.get_ref()?.downcast_ref()
}

pub(crate) fn size_text(bytes: u64) -> String {
    const MB: u64 = 1 << 20;
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
    } else {
        format!("{} MB", bytes.div_ceil(MB).max(1))
    }
}

fn os_code(error: &io::Error, windows: &[i32], unix: &[i32]) -> bool {
    let codes = if cfg!(windows) { windows } else { unix };
    error
        .raw_os_error()
        .is_some_and(|code| codes.contains(&code))
}

fn in_use(error: &io::Error) -> bool {
    os_code(error, &[32, 33], &[16])
}

fn denied(error: &io::Error) -> bool {
    os_code(error, &[5], &[1, 13])
}

fn full(error: &io::Error) -> bool {
    os_code(error, &[39, 112], &[28])
}

pub(crate) fn busy(error: &io::Error) -> bool {
    os_code(error, &[5, 32, 33, 145], &[16])
}

pub(crate) fn code(error: &io::Error) -> &'static str {
    match trouble_of(error) {
        Some(Trouble::Redirected) => "redirected",
        Some(Trouble::Changed) => "changed",
        Some(Trouble::NoSpace { .. }) => "space",
        None if in_use(error) => "busy",
        None if denied(error) => "denied",
        None if full(error) => "space",
        None => "other",
    }
}

pub(crate) fn plain(error: &io::Error) -> String {
    if let Some(kind) = trouble_of(error) {
        return kind.to_string();
    }
    match code(error) {
        "busy" => msg_str!("a file is in use by another program").into(),
        "denied" => msg_str!("access to a file was refused").into(),
        "space" => msg_str!("the drive is full").into(),
        _ => error.to_string(),
    }
}

pub(crate) fn retry<T>(mut op: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut waits = WAITS_MS.iter();
    loop {
        match op() {
            Err(error) if busy(&error) => match waits.next() {
                Some(ms) => std::thread::sleep(Duration::from_millis(*ms)),
                None => return Err(error),
            },
            done => return done,
        }
    }
}

pub(crate) fn crash_point(step: &str) {
    if cfg!(debug_assertions) && std::env::var_os("DVR_SAVE_CRASH_AT").is_some_and(|at| at == step)
    {
        std::process::exit(CRASHED);
    }
}

pub(crate) fn nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}

pub(crate) fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[cfg(any(windows, test))]
pub(crate) fn is_link_tag(tag: u32) -> bool {
    tag & 0x2000_0000 != 0
}

#[cfg(windows)]
fn wide(path: &Path) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    let text = path.as_os_str();
    let lossy = text.to_string_lossy();
    let mut out: Vec<u16> = Vec::with_capacity(text.len() + 9);
    if text.len() >= 240 && path.is_absolute() && !lossy.starts_with(r"\\?\") {
        let fixed = lossy.replace('/', "\\");
        match fixed.strip_prefix(r"\\") {
            Some(share) => out.extend(format!(r"\\?\UNC\{share}").encode_utf16()),
            None => out.extend(format!(r"\\?\{fixed}").encode_utf16()),
        }
    } else {
        out.extend(text.encode_wide());
    }
    out.push(0);
    out
}

#[cfg(windows)]
fn reparse_tag(path: &Path) -> Option<u32> {
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{FindClose, FindFirstFileW, WIN32_FIND_DATAW};
    let name = wide(path);
    unsafe {
        let mut data: WIN32_FIND_DATAW = std::mem::zeroed();
        let handle = FindFirstFileW(name.as_ptr(), &mut data);
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }
        FindClose(handle);
        Some(data.dwReserved0)
    }
}

#[cfg(windows)]
fn redirected(path: &Path, meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & 0x400 != 0 && reparse_tag(path).is_none_or(is_link_tag)
}

#[cfg(not(windows))]
fn redirected(_: &Path, meta: &fs::Metadata) -> bool {
    meta.file_type().is_symlink()
}

pub(crate) fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).map_or(true, |meta| redirected(path, &meta))
}

pub(crate) fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

pub(crate) struct Listing {
    pub(crate) root: PathBuf,
    pub(crate) dirs: Vec<PathBuf>,
    pub(crate) files: Vec<(PathBuf, u64)>,
}

pub(crate) fn every(_: &Path) -> bool {
    true
}

pub(crate) fn walk(root: &Path, keep: &dyn Fn(&Path) -> bool) -> io::Result<Option<Listing>> {
    let meta = match fs::symlink_metadata(root) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let root = if redirected(root, &meta) {
        let real = fs::canonicalize(root)?;
        let meta = fs::symlink_metadata(&real)?;
        if redirected(&real, &meta) {
            return Err(trouble(Trouble::Redirected));
        }
        if !meta.is_dir() {
            return Ok(None);
        }
        real
    } else if meta.is_dir() {
        root.to_path_buf()
    } else {
        return Ok(None);
    };
    let mut listing = Listing {
        root,
        dirs: Vec::new(),
        files: Vec::new(),
    };
    let mut pending = vec![PathBuf::new()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(listing.root.join(&dir))? {
            let entry = entry?;
            let relative = dir.join(entry.file_name());
            if !keep(&relative) {
                continue;
            }
            let meta = entry.metadata()?;
            if redirected(&entry.path(), &meta) {
                return Err(trouble(Trouble::Redirected));
            }
            if meta.is_dir() {
                listing.dirs.push(relative.clone());
                pending.push(relative);
            } else if meta.is_file() {
                listing.files.push((relative, meta.len()));
            }
        }
    }
    listing.dirs.sort();
    listing.files.sort();
    Ok(Some(listing))
}

pub(crate) fn has_files(root: &Path) -> bool {
    walk(root, &every).is_ok_and(|listing| listing.is_some_and(|l| !l.files.is_empty()))
}

fn digest(context: ring::digest::Context) -> [u8; 32] {
    let mut out = [0; 32];
    out.copy_from_slice(context.finish().as_ref());
    out
}

pub(crate) fn hex(sha: &[u8; 32]) -> String {
    sha.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn pump(source: &mut fs::File, mut out: impl FnMut(&[u8]) -> io::Result<()>) -> io::Result<Sum> {
    let mut context = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0; 1 << 16];
    let mut bytes = 0u64;
    loop {
        let n = match source.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(error) if error.kind() == ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        context.update(&buffer[..n]);
        out(&buffer[..n])?;
        bytes += n as u64;
    }
    Ok((bytes, digest(context)))
}

pub(crate) fn hash_file(path: &Path) -> io::Result<Sum> {
    pump(&mut fs::File::open(path)?, |_| Ok(()))
}

pub(crate) fn copy_file(from: &Path, to: &Path) -> io::Result<Sum> {
    let mut source = fs::File::open(from)?;
    let modified = source.metadata()?.modified().ok();
    let mut target = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)?;
    let sum = pump(&mut source, |bytes| target.write_all(bytes))?;
    if let Some(at) = modified {
        let _ = target.set_modified(at);
    }
    target.sync_all()?;
    Ok(sum)
}

pub(crate) fn copy_over(from: &Path, to: &Path) -> io::Result<()> {
    let temp = temp_beside(to)?;
    let result = copy_file(from, &temp).and_then(|_| replace_durable(&temp, to));
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

pub(crate) fn fingerprint(root: &Path, keep: &dyn Fn(&Path) -> bool) -> io::Result<Fingerprint> {
    let mut out = Fingerprint::new();
    if let Some(listing) = walk(root, keep)? {
        for (file, _) in listing.files {
            let sum = hash_file(&listing.root.join(&file))?;
            out.insert(file, sum);
        }
    }
    Ok(out)
}

pub(crate) fn copy_verified(
    from: &Path,
    to: &Path,
    keep: &dyn Fn(&Path) -> bool,
) -> io::Result<Fingerprint> {
    copy_checked(from, to, keep, &mut || {})
}

pub(crate) fn copy_checked(
    from: &Path,
    to: &Path,
    keep: &dyn Fn(&Path) -> bool,
    between: &mut dyn FnMut(),
) -> io::Result<Fingerprint> {
    let Some(listing) = walk(from, keep)? else {
        return Ok(Fingerprint::new());
    };
    fs::create_dir_all(to)?;
    for dir in &listing.dirs {
        fs::create_dir_all(to.join(dir))?;
    }
    let mut copied = Fingerprint::new();
    for (file, _) in &listing.files {
        let sum = copy_file(&listing.root.join(file), &to.join(file))?;
        copied.insert(file.clone(), sum);
    }
    between();
    if fingerprint(from, keep)? != copied {
        return Err(trouble(Trouble::Changed));
    }
    sync_dir(to);
    for dir in &listing.dirs {
        sync_dir(&to.join(dir));
    }
    Ok(copied)
}

#[cfg(unix)]
pub(crate) fn sync_dir(dir: &Path) {
    if let Ok(file) = fs::File::open(dir) {
        let _ = file.sync_all();
    }
}

#[cfg(not(unix))]
pub(crate) fn sync_dir(_: &Path) {}

#[cfg(windows)]
fn move_path(from: &Path, to: &Path, replace: bool) -> io::Result<()> {
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };
    let (from, to) = (wide(from), wide(to));
    let flags = if replace {
        MOVEFILE_WRITE_THROUGH | MOVEFILE_REPLACE_EXISTING
    } else {
        MOVEFILE_WRITE_THROUGH
    };
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), flags) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(windows))]
fn move_path(from: &Path, to: &Path, replace: bool) -> io::Result<()> {
    if !replace && exists(to) {
        return Err(io::Error::from(ErrorKind::AlreadyExists));
    }
    fs::rename(from, to)?;
    for dir in [from.parent(), to.parent()].into_iter().flatten() {
        sync_dir(dir);
    }
    Ok(())
}

pub(crate) fn rename_durable(from: &Path, to: &Path) -> io::Result<()> {
    retry(|| move_path(from, to, false))
}

pub(crate) fn replace_durable(from: &Path, to: &Path) -> io::Result<()> {
    retry(|| move_path(from, to, true))
}

fn remove_now(path: &Path) -> io::Result<()> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if meta.file_type().is_symlink() {
        fs::remove_dir(path).or_else(|_| fs::remove_file(path))
    } else if meta.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

pub(crate) fn remove_retry(path: &Path) -> io::Result<()> {
    match retry(|| remove_now(path)) {
        Err(error) if busy(&error) => {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            if name.starts_with(TRASH) {
                return Err(error);
            }
            let aside =
                path.with_file_name(format!("{TRASH}{name}-{}-{}", std::process::id(), nanos()));
            rename_durable(path, &aside).map_err(|_| error)
        }
        done => done,
    }
}

pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn temp_beside(path: &Path) -> io::Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::from(ErrorKind::InvalidInput))?
        .to_string_lossy()
        .into_owned();
    Ok(path.with_file_name(format!(
        "{name}{TEMP_MARK}{}-{}",
        std::process::id(),
        nanos()
    )))
}

pub(crate) fn write_small(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temp = temp_beside(path)?;
    let result = write_new(&temp, bytes).and_then(|()| {
        crash_point("small-written");
        replace_durable(&temp, path)
    });
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

pub(crate) fn owner(rest: &str) -> Option<u32> {
    rest.split('-').next()?.parse().ok()
}

pub(crate) fn stale(pid: Option<u32>) -> bool {
    pid.is_none_or(|pid| pid != std::process::id() && !crate::platform::process_alive(pid))
}

pub(crate) fn sweep_temps(dir: &Path) -> usize {
    let mut removed = 0;
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let legacy = name.starts_with("active-save-") && name.ends_with(".tmp");
        let ours = name
            .split_once(TEMP_MARK)
            .is_some_and(|(_, rest)| stale(owner(rest)));
        if (legacy || ours)
            && entry.file_type().is_ok_and(|kind| kind.is_file())
            && fs::remove_file(entry.path()).is_ok()
        {
            removed += 1;
        }
    }
    removed
}

pub(crate) fn free_bytes(dir: &Path) -> Option<u64> {
    let existing = dir.ancestors().find(|d| d.is_dir())?;
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let name = wide(existing);
        let mut free = 0u64;
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                name.as_ptr(),
                &mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        (ok != 0).then_some(free)
    }
    #[cfg(not(windows))]
    {
        crate::platform::free_bytes(existing)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::process::Command;

    pub(crate) struct Temp(pub(crate) PathBuf);

    impl Temp {
        pub(crate) fn new(tag: &str) -> Temp {
            let dir = std::env::temp_dir().join(format!(
                "dvr-saves-{tag}-{}-{}",
                std::process::id(),
                nanos()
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

    pub(crate) fn child(test: &str, step: &str, dir: &Path) -> Option<i32> {
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", test, "--nocapture", "--test-threads=1"])
            .env("DVR_SAVE_CHILD", dir)
            .env("DVR_SAVE_CRASH_AT", step)
            .output()
            .unwrap()
            .status
            .code()
    }

    pub(crate) fn child_dir() -> Option<PathBuf> {
        std::env::var_os("DVR_SAVE_CHILD").map(PathBuf::from)
    }

    fn sha(bytes: &[u8]) -> [u8; 32] {
        let mut context = ring::digest::Context::new(&ring::digest::SHA256);
        context.update(bytes);
        digest(context)
    }

    #[test]
    fn copies_are_flushed_and_checked_file_by_file() {
        let t = Temp::new("copy");
        let from = t.0.join("saves");
        let version = from.join("0009000000000001/config/Slot01~0000000000000001/v1");
        fs::create_dir_all(&version).unwrap();
        fs::write(version.join("manifest"), b"manifest").unwrap();
        fs::write(version.join("0"), b"boat mission").unwrap();
        fs::create_dir_all(from.join("empty")).unwrap();
        let old = SystemTime::now() - Duration::from_secs(3 * 86_400);
        fs::File::options()
            .write(true)
            .open(version.join("0"))
            .unwrap()
            .set_modified(old)
            .unwrap();
        let to = t.0.join("copy");
        let sums = copy_verified(&from, &to, &every).unwrap();
        assert_eq!(sums.len(), 2);
        for (file, (bytes, sum)) in &sums {
            let expected = fs::read(from.join(file)).unwrap();
            assert_eq!(*bytes, expected.len() as u64);
            assert_eq!(*sum, sha(&expected));
            assert_eq!(fs::read(to.join(file)).unwrap(), expected);
        }
        assert!(to.join("empty").is_dir());
        let copied = fs::metadata(to.join(version.strip_prefix(&from).unwrap()).join("0"))
            .unwrap()
            .modified()
            .unwrap();
        assert!(copied.duration_since(old).unwrap_or_default() < Duration::from_secs(2));
        assert_eq!(fingerprint(&to, &every).unwrap(), sums);

        let file = version.join("0");
        let error = copy_checked(&from, &t.0.join("again"), &every, &mut || {
            fs::write(&file, b"jason's house").unwrap();
        })
        .unwrap_err();
        assert!(matches!(trouble_of(&error), Some(Trouble::Changed)));
        assert_eq!(code(&error), "changed");

        let data = t.0.join("data");
        let live = data.join("7952987A/saves");
        fs::create_dir_all(live.parent().unwrap()).unwrap();
        crate::save_store::tests::put_slot(&live, "Slot01", "Chapter 4", 1, &[b"boat"]);
        let mut store = crate::save_store::Store::at(t.0.join("store"));
        store.settle = Duration::ZERO;
        let changing = live.clone();
        store.between = Some(Box::new(move || {
            let blob = crate::save_store::tests::blob_of(&changing, "Slot01", 1);
            let mut text = fs::read(&blob).unwrap();
            text.push(b'!');
            fs::write(&blob, text).unwrap();
        }));
        let error = store
            .take(
                &crate::save_store::Source::of(&data),
                &crate::save_store::Meta::named("play"),
            )
            .unwrap_err();
        assert_eq!(code(&error), "changed");
        assert!(store.list().is_empty());
        assert!(fs::read_dir(&store.root)
            .unwrap()
            .flatten()
            .all(|e| !e.file_name().to_string_lossy().starts_with(".pending-")));
        assert!(
            copy_verified(&t.0.join("missing"), &t.0.join("none"), &every)
                .unwrap()
                .is_empty()
        );
        assert!(!t.0.join("none").exists());
    }

    #[cfg(windows)]
    #[test]
    fn renames_wait_for_a_file_held_open_and_never_retry_across_drives() {
        use std::os::windows::fs::OpenOptionsExt;
        let t = Temp::new("rename");
        let from = t.0.join("pending");
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("slot"), b"save").unwrap();
        let held = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(from.join("slot"))
            .unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(held);
        });
        let started = std::time::Instant::now();
        rename_durable(&from, &t.0.join("published")).unwrap();
        assert!(started.elapsed() >= Duration::from_millis(250));
        release.join().unwrap();
        assert_eq!(fs::read(t.0.join("published/slot")).unwrap(), b"save");
        assert!(!from.exists());

        let mut calls = 0;
        let started = std::time::Instant::now();
        let error = retry(|| -> io::Result<()> {
            calls += 1;
            Err(io::Error::from_raw_os_error(17))
        })
        .unwrap_err();
        assert_eq!((calls, error.raw_os_error()), (1, Some(17)));
        assert!(started.elapsed() < Duration::from_millis(40));

        let mut calls = 0;
        retry(|| {
            calls += 1;
            if calls < 3 {
                Err(io::Error::from_raw_os_error(32))
            } else {
                Ok(())
            }
        })
        .unwrap();
        assert_eq!(calls, 3);
        fs::create_dir_all(t.0.join("taken")).unwrap();
        fs::create_dir_all(t.0.join("other")).unwrap();
        assert!(rename_durable(&t.0.join("other"), &t.0.join("taken")).is_err());
        assert!(t.0.join("other").is_dir());
    }

    #[test]
    fn only_links_are_refused_and_cloud_files_are_read() {
        for tag in [0xA000_000C, 0xA000_0003, 0xA000_001D] {
            assert!(is_link_tag(tag), "{tag:#x}");
        }
        for tag in [
            0x9000_001A,
            0x9000_101A,
            0x9000_F01A,
            0x8000_0013,
            0x8000_0017,
            0x8000_001B,
        ] {
            assert!(!is_link_tag(tag), "{tag:#x}");
        }
        let t = Temp::new("links");
        let real = t.0.join("real");
        fs::create_dir_all(real.join("0009000000000001")).unwrap();
        fs::write(real.join("0009000000000001/slot"), b"save").unwrap();
        let saves = t.0.join("title").join("saves");
        fs::create_dir_all(saves.parent().unwrap()).unwrap();
        crate::platform::create_dir_link(&real, &saves).unwrap();
        let copied = copy_verified(&saves, &t.0.join("copy"), &every).unwrap();
        assert_eq!(copied.len(), 1);
        assert_eq!(
            fs::read(t.0.join("copy/0009000000000001/slot")).unwrap(),
            b"save"
        );

        let inside = t.0.join("inside");
        fs::create_dir_all(&inside).unwrap();
        fs::write(inside.join("slot"), b"mine").unwrap();
        crate::platform::create_dir_link(&real, &inside.join("elsewhere")).unwrap();
        let error = copy_verified(&inside, &t.0.join("copy2"), &every).unwrap_err();
        assert!(matches!(trouble_of(&error), Some(Trouble::Redirected)));
        assert_eq!(code(&error), "redirected");
        assert!(fingerprint(&inside, &every).is_err());
        assert!(is_link(&inside.join("elsewhere")) && !is_link(&inside.join("slot")));
        crate::platform::remove_dir_link(&inside.join("elsewhere")).unwrap();
        crate::platform::remove_dir_link(&saves).unwrap();
        assert!(real.join("0009000000000001/slot").is_file());
    }

    #[test]
    fn small_write_child() {
        let Some(dir) = child_dir() else {
            return;
        };
        write_small(&dir.join("active-save"), b"222").unwrap();
    }

    #[test]
    fn small_files_are_whole_or_old_after_a_crash() {
        let t = Temp::new("small");
        for id in ["111", "222"] {
            fs::create_dir_all(t.0.join("profiles").join(id)).unwrap();
        }
        let pointer = t.0.join("active-save");
        let temps = || {
            fs::read_dir(&t.0)
                .unwrap()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().contains(TEMP_MARK))
                .count()
        };
        write_small(&pointer, b"111").unwrap();
        assert_eq!(fs::read(&pointer).unwrap(), b"111");
        assert_eq!(temps(), 0);
        assert_eq!(
            child("save_fs::tests::small_write_child", "small-written", &t.0),
            Some(CRASHED)
        );
        assert_eq!(fs::read(&pointer).unwrap(), b"111");
        assert_eq!(temps(), 1);
        let report = crate::save_ops::recover(&crate::save_ops::Places {
            workspace: t.0.join("workspace"),
            homes: vec![t.0.clone()],
        });
        assert_eq!(report.removed, 1);
        assert!(report.healed.is_empty());
        assert_eq!(temps(), 0);
        assert_eq!(fs::read(&pointer).unwrap(), b"111");
        assert_eq!(
            child("save_fs::tests::small_write_child", "none", &t.0),
            Some(0)
        );
        assert_eq!(fs::read(&pointer).unwrap(), b"222");
        assert_eq!(temps(), 0);
    }

    #[test]
    fn a_locked_folder_is_set_aside_and_sizes_read_plainly() {
        let t = Temp::new("remove");
        let gone = t.0.join("gone");
        fs::create_dir_all(gone.join("a")).unwrap();
        fs::write(gone.join("a/file"), b"x").unwrap();
        remove_retry(&gone).unwrap();
        assert!(!gone.exists());
        remove_retry(&t.0.join("never-there")).unwrap();
        assert_eq!(size_text(200 << 20), "200 MB");
        assert_eq!(size_text(1), "1 MB");
        assert_eq!(size_text(3 << 30), "3.0 GB");
        assert_eq!(owner("42-7"), Some(42));
        assert!(!stale(Some(std::process::id())));
        assert!(stale(None));
        assert!(free_bytes(&t.0.join("not/yet/made")).is_some() || !cfg!(windows));
        assert_eq!(
            plain(&trouble(Trouble::NoSpace {
                drive: "C:".into(),
                needed: 700 << 20
            })),
            "there isn't enough space on C: (700 MB needed)"
        );
        assert_eq!(code(&io::Error::from_raw_os_error(17)), "other");
    }
}
