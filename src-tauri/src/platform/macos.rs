use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::Duration;

pub(super) fn tool_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(home) = home {
        dirs.push(home.join(".cargo").join("bin"));
        dirs.push(home.join(".local").join("bin"));
        dirs.push(
            home.join(".rustup")
                .join("toolchains")
                .join("stable-aarch64-apple-darwin")
                .join("bin"),
        );
    }
    dirs.push(PathBuf::from("/opt/homebrew/bin"));
    dirs.push(PathBuf::from("/opt/homebrew/sbin"));
    dirs.push(PathBuf::from("/usr/local/bin"));
    dirs.push(PathBuf::from("/Library/Developer/CommandLineTools/usr/bin"));
    dirs.push(PathBuf::from("/usr/bin"));
    dirs.push(PathBuf::from("/bin"));
    dirs.retain(|dir| dir.is_dir());
    dirs
}

fn user_shell() -> PathBuf {
    std::env::var_os("SHELL")
        .map(PathBuf::from)
        .filter(|shell| shell.is_absolute() && shell.is_file())
        .unwrap_or_else(|| PathBuf::from("/bin/zsh"))
}

fn output_within(mut command: Command, limit: Duration) -> Option<Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let output = command.output();
        let _ = send.send(output.ok());
    });
    receive.recv_timeout(limit).ok()??.into()
}

fn login_path() -> Option<OsString> {
    let mut shell = Command::new(user_shell());
    shell.args(["-lc", "printf %s \"$PATH\""]);
    if let Some(output) = output_within(shell, Duration::from_secs(2)) {
        if let Some(path) = path_line(&String::from_utf8_lossy(&output.stdout)) {
            return Some(OsString::from(path));
        }
    }
    let mut helper = Command::new("/usr/libexec/path_helper");
    helper.arg("-s");
    let output = output_within(helper, Duration::from_secs(2))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("PATH=\""))?
        .split('"')
        .next()?;
    path_line(line).map(OsString::from)
}

fn path_line(text: &str) -> Option<String> {
    let line = text
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| line.contains('/') && !line.contains(' '))?;
    let valid = line.split(':').filter(|part| part.starts_with('/')).count();
    (valid > 0).then(|| line.to_owned())
}

pub(super) fn resolved_path(current: Option<OsString>) -> Option<OsString> {
    let mut dirs = tool_dirs();
    if let Some(login) = login_path() {
        dirs.extend(std::env::split_paths(&login));
    }
    if let Some(path) = current {
        dirs.extend(std::env::split_paths(&path));
    }
    dirs.retain(|dir| dir.is_absolute());
    dirs.dedup();
    std::env::join_paths(dirs).ok()
}

pub(super) fn open_url(url: &str) -> Result<(), String> {
    Command::new("/usr/bin/open")
        .arg(url)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not open the link: {error}"))
}

pub(super) fn open_folder(path: &Path) -> Result<(), String> {
    Command::new("/usr/bin/open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not open {}: {error}", path.display()))
}

pub(super) fn reveal(path: &Path) -> Result<(), String> {
    Command::new("/usr/bin/open")
        .args(["-R"])
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("Could not show {}: {error}", path.display()))
}

pub(super) fn free_bytes(dir: &Path) -> Option<u64> {
    let output = Command::new("/bin/df")
        .args(["-Pk"])
        .arg(dir)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let line = text.lines().nth(1)?;
    let available: u64 = line.split_whitespace().nth(3)?.parse().ok()?;
    available.checked_mul(1024)
}

fn pids_under(dir: &Path) -> Vec<u32> {
    let mut command = Command::new("/bin/ps");
    command.args(["-axo", "pid=,comm="]);
    let Ok(output) = command.output() else {
        return Vec::new();
    };
    let folder = dir.to_string_lossy();
    let folder = folder.trim_end_matches('/');
    let me = std::process::id();
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let (pid, command) = line.split_once(char::is_whitespace)?;
            let pid: u32 = pid.parse().ok()?;
            let command = command.trim();
            (pid != me && (command == folder || command.starts_with(&format!("{folder}/"))))
                .then_some(pid)
        })
        .collect()
}

pub(super) fn stop_programs_under(dir: &Path) {
    for pid in pids_under(dir) {
        signal(pid, "-TERM");
    }
    std::thread::sleep(Duration::from_millis(400));
    for pid in pids_under(dir) {
        signal(pid, "-KILL");
    }
}

pub(super) fn programs_running_under(dir: &Path) -> bool {
    !pids_under(dir).is_empty()
}

fn signal(pid: u32, name: &str) {
    let _ = Command::new("/bin/kill")
        .args([name, &pid.to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

pub(super) fn stop_program(pid: u32) {
    std::thread::spawn(move || {
        signal(pid, "-TERM");
        std::thread::sleep(Duration::from_secs(8));
        signal(pid, "-KILL");
    });
}

pub(super) fn other_launcher_running(me: u32) -> Result<bool, String> {
    let name = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.file_name().map(|name| name.to_owned()))
        .unwrap_or_default();
    let output = Command::new("/bin/ps")
        .args(["-A", "-o", "pid=,comm="])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|_| {
            "could not check whether DVR Launcher is running (ps failed), so Fix was not started"
                .to_string()
        })?;
    if !output.status.success() {
        return Err(
            "could not check whether DVR Launcher is running (ps failed), so Fix was not started"
                .into(),
        );
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text.lines().any(|line| {
        let line = line.trim();
        let (pid, command) = match line.split_once(char::is_whitespace) {
            Some((pid, command)) => (pid, command.trim()),
            None => return false,
        };
        let same_name = Path::new(command)
            .file_name()
            .is_some_and(|found| found == name);
        same_name && pid.parse::<u32>().ok().is_some_and(|pid| pid != me)
    }))
}

pub(super) fn local_time(seconds: u64) -> Option<String> {
    let output = Command::new("/bin/date")
        .args(["-r", &seconds.to_string(), "+%Y-%m-%d %H:%M"])
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub(super) fn game_search_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/Volumes") {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                roots.push(path);
            }
        }
    }
    roots.push(PathBuf::from("/Users/Shared"));
    roots.retain(|root| root.is_dir());
    roots
}

pub(super) fn moved_folder_candidates(saved: &Path, tail: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(entries) = std::fs::read_dir("/Volumes") {
        for entry in entries.flatten() {
            candidates.push(entry.path().join(tail));
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let home = PathBuf::from(home);
        if let Ok(rest) = saved.strip_prefix(&home) {
            candidates.push(home.join(rest));
        }
    }
    candidates
}

pub(super) fn drive_connected(dir: &Path) -> bool {
    let mut parts = dir.components();
    if parts.next().is_some_and(|c| c == Component::RootDir)
        && parts.next().is_some_and(|c| c.as_os_str() == "Volumes")
    {
        if let Some(volume) = parts.next() {
            return Path::new("/Volumes").join(volume).exists();
        }
    }
    true
}

pub(super) fn build_tools_installed() -> bool {
    let output = Command::new("/usr/bin/xcode-select")
        .arg("-p")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let Ok(output) = output else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if !PathBuf::from(&path).is_dir() {
        return false;
    }
    Command::new("/usr/bin/xcrun")
        .args(["--find", "clang"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|found| {
            found.status.success()
                && PathBuf::from(String::from_utf8_lossy(&found.stdout).trim()).is_file()
        })
        .unwrap_or(false)
}

static SDK_ROOT: std::sync::Mutex<Option<Option<String>>> = std::sync::Mutex::new(None);

pub(super) fn build_env() -> Vec<(String, String)> {
    if std::env::var_os("SDKROOT").is_some_and(|value| !value.is_empty()) {
        return Vec::new();
    }
    let mut cached = SDK_ROOT.lock().unwrap_or_else(|e| e.into_inner());
    cached
        .get_or_insert_with(sdk_path)
        .iter()
        .map(|path| ("SDKROOT".to_owned(), path.clone()))
        .collect()
}

pub(super) fn forget_build_env() {
    *SDK_ROOT.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn sdk_path() -> Option<String> {
    let selected = Command::new("/usr/bin/xcode-select")
        .arg("-p")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    if !PathBuf::from(String::from_utf8_lossy(&selected.stdout).trim()).is_dir() {
        return None;
    }
    let output = Command::new("/usr/bin/xcrun")
        .args(["--sdk", "macosx", "--show-sdk-path"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    Path::new(&path)
        .join("usr/include/assert.h")
        .is_file()
        .then_some(path)
}

pub(super) fn is_quarantined(path: &Path) -> bool {
    Command::new("/usr/bin/xattr")
        .args(["-p", "com.apple.quarantine"])
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub(super) fn clear_quarantine(path: &Path) -> bool {
    if !is_quarantined(path) {
        return false;
    }
    Command::new("/usr/bin/xattr")
        .args(["-d", "-r", "com.apple.quarantine"])
        .arg(path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tools_folders_are_all_absolute_and_existing() {
        for dir in tool_dirs() {
            assert!(dir.is_absolute(), "{}", dir.display());
            assert!(dir.is_dir(), "{}", dir.display());
        }
    }

    #[test]
    fn the_resolved_path_starts_with_the_tools_and_keeps_what_was_there() {
        let path = resolved_path(Some(OsString::from("/custom/bin"))).unwrap();
        let parts: Vec<PathBuf> = std::env::split_paths(&path).collect();
        assert!(parts.contains(&PathBuf::from("/usr/bin")));
        assert_eq!(parts.last(), Some(&PathBuf::from("/custom/bin")));
        assert!(parts.iter().all(|p| p.is_absolute()));
    }

    #[test]
    fn a_path_line_is_taken_from_noisy_shell_output() {
        let text = "Restored session: Nov 27\n/Users/someone/.cargo/bin:/usr/bin:/bin";
        assert_eq!(
            path_line(text).as_deref(),
            Some("/Users/someone/.cargo/bin:/usr/bin:/bin")
        );
        assert!(path_line("Welcome back!").is_none());
        assert!(path_line("").is_none());
    }

    #[test]
    fn a_folder_outside_volumes_is_on_the_boot_disk() {
        assert!(drive_connected(Path::new("/Users/someone/Games")));
        assert!(!drive_connected(Path::new(
            "/Volumes/No Such Volume Here/Games"
        )));
        assert!(drive_connected(Path::new("/Volumes")));
    }
}
