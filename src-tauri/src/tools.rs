use crate::platform;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

#[derive(Clone, Default, Debug)]
pub struct Tools {
    pub git: Option<PathBuf>,
    pub cargo: Option<PathBuf>,
    pub clt: bool,
}

impl Tools {
    pub fn ready(&self) -> bool {
        self.git.is_some() && self.cargo.is_some() && self.clt
    }

    pub fn missing(&self) -> Vec<&'static str> {
        let mut m = Vec::new();
        if !self.clt {
            m.push(BUILD_TOOLS);
        }
        if self.git.is_none() {
            m.push("Git");
        }
        if self.cargo.is_none() {
            m.push("Rust");
        }
        m
    }
}

#[cfg(windows)]
pub const BUILD_TOOLS: &str = msg_str!("C++ build tools");
#[cfg(target_os = "macos")]
pub const BUILD_TOOLS: &str = msg_str!("Xcode Command Line Tools");
#[cfg(all(unix, not(target_os = "macos")))]
pub const BUILD_TOOLS: &str = msg_str!("C compiler");

static FOUND: Mutex<Option<Tools>> = Mutex::new(None);

static CARGO_HOME: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn use_cargo_home(dir: PathBuf) {
    *CARGO_HOME.lock().unwrap() = Some(dir);
}

pub fn cargo_home_override() -> Option<PathBuf> {
    CARGO_HOME.lock().unwrap().clone()
}

pub fn player_cargo_home() -> Option<PathBuf> {
    env_path("CARGO_HOME").or_else(|| {
        env_path(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|home| home.join(".cargo"))
    })
}

pub fn cargo_home_writable(cargo_home: &Path) -> bool {
    let registry = cargo_home.join("registry");
    let mut folders = vec![registry.clone()];
    for sub in ["index", "cache"] {
        let dir = registry.join(sub);
        if let Ok(entries) = std::fs::read_dir(&dir) {
            folders.extend(
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.path())
                    .filter(|path| path.is_dir())
                    .take(4),
            );
        }
        folders.push(dir);
    }
    folders.iter().all(|dir| {
        let probe = dir.join(".vilauncher-write-probe");
        let ok = std::fs::create_dir_all(dir).is_ok() && std::fs::write(&probe, b"probe").is_ok();
        let _ = std::fs::remove_file(&probe);
        ok
    })
}

pub fn current() -> Option<Tools> {
    FOUND.lock().unwrap().clone()
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(PathBuf::from)
}

fn answers(program: &Path) -> bool {
    let mut c = program
        .to_str()
        .map_or_else(|| Command::new(program), platform::on_path);
    c.arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    platform::configure_background_command(&mut c);
    c.status().map(|s| s.success()).unwrap_or(false)
}

fn find(name: &str, places: &[Option<PathBuf>]) -> Option<PathBuf> {
    if answers(Path::new(name)) {
        return Some(PathBuf::from(name));
    }
    places
        .iter()
        .flatten()
        .find(|p| p.is_file() && answers(p))
        .cloned()
}

fn git_places() -> Vec<Option<PathBuf>> {
    #[cfg(windows)]
    {
        let pf = env_path("ProgramFiles");
        let pf86 = env_path("ProgramFiles(x86)");
        let local = env_path("LOCALAPPDATA");
        vec![
            pf.map(|p| p.join("Git").join("cmd").join("git.exe")),
            pf86.map(|p| p.join("Git").join("cmd").join("git.exe")),
            local.map(|p| p.join("Programs").join("Git").join("cmd").join("git.exe")),
        ]
    }
    #[cfg(not(windows))]
    {
        vec![
            Some(PathBuf::from("/opt/homebrew/bin/git")),
            Some(PathBuf::from("/usr/local/bin/git")),
            Some(PathBuf::from("/usr/bin/git")),
        ]
    }
}

fn cargo_places(program: &str) -> Vec<Option<PathBuf>> {
    let name = platform::exe_name(program);
    let home = env_path(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    let mut places = vec![
        env_path("CARGO_HOME").map(|p| p.join("bin").join(&name)),
        home.map(|p| p.join(".cargo").join("bin").join(&name)),
    ];
    if cfg!(target_os = "macos") {
        places.push(Some(PathBuf::from("/opt/homebrew/bin").join(&name)));
    }
    places
}

pub fn detect() -> Tools {
    let t = Tools {
        git: find("git", &git_places()),
        cargo: find("cargo", &cargo_places("cargo")),
        clt: platform::build_tools_installed(),
    };
    let mut found = FOUND.lock().unwrap();
    if found.as_ref().is_some_and(|before| before.clt != t.clt) {
        platform::forget_msvc_env();
        platform::forget_build_env();
    }
    *found = Some(t.clone());
    t
}

fn command(path: Option<PathBuf>, name: &str) -> Command {
    let program = path.unwrap_or_else(|| PathBuf::from(name));
    let mut c = Command::new(&program);
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(t) = current() {
        for p in [t.git, t.cargo].into_iter().flatten() {
            if let Some(d) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                dirs.push(d.to_path_buf());
            }
        }
    }
    let msvc = platform::msvc_env();
    if let Some(vars) = &msvc {
        for (key, value) in vars {
            if !key.eq_ignore_ascii_case("PATH") {
                c.env(key, value);
            }
        }
    }
    let base_path = msvc
        .as_ref()
        .and_then(|vars| {
            vars.iter()
                .find(|(key, _)| key.eq_ignore_ascii_case("PATH"))
        })
        .map(|(_, value)| std::ffi::OsString::from(value))
        .or_else(|| std::env::var_os("PATH"));
    let mut value = if dirs.is_empty() {
        base_path
    } else {
        if let Some(path) = &base_path {
            dirs.extend(std::env::split_paths(path));
        }
        std::env::join_paths(dirs).ok()
    };
    value = platform::with_tool_dirs(value);
    if let Some(value) = value {
        c.env("PATH", value);
    }
    for (key, value) in platform::build_env() {
        c.env(key, value);
    }
    if let Some(home) = cargo_home_override() {
        c.env("CARGO_HOME", home);
    }
    c
}

pub fn git() -> Command {
    let mut c = command(current().and_then(|t| t.git), "git");
    c.args(SAFE_DIRECTORY);
    c.args(NO_REPO_PROGRAMS);
    c.arg("-c")
        .arg(format!("core.hooksPath={}", no_hooks().display()));
    if SYSTEM_CERTIFICATES.load(std::sync::atomic::Ordering::Relaxed) {
        c.args(platform::git_system_certificates());
    }
    c
}

const SAFE_DIRECTORY: [&str; 2] = ["-c", "safe.directory=*"];

const NO_REPO_PROGRAMS: [&str; 4] = [
    "-c",
    "core.fsmonitor=false",
    "-c",
    "protocol.ext.allow=never",
];

fn no_hooks() -> std::path::PathBuf {
    if cfg!(unix) {
        return std::path::PathBuf::from("/dev/null");
    }
    let dir = std::env::temp_dir().join("dvr-launcher-no-git-hooks");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(test)]
#[test]
fn git_never_runs_programs_a_repository_names() {
    let c = git();
    let args: Vec<String> = c
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert!(args.iter().any(|a| a == "core.fsmonitor=false"));
    assert!(args.iter().any(|a| a == "protocol.ext.allow=never"));
    assert!(args.iter().any(|a| a.starts_with("core.hooksPath=")));
    if cfg!(unix) {
        assert!(args.iter().any(|a| a == "core.hooksPath=/dev/null"));
    }
}

static SYSTEM_CERTIFICATES: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn use_system_certificates() -> bool {
    !platform::git_system_certificates().is_empty()
        && !SYSTEM_CERTIFICATES.swap(true, std::sync::atomic::Ordering::Relaxed)
}

pub fn certificate_problem<S: AsRef<str>>(lines: &[S]) -> bool {
    const NEEDLES: [&str; 5] = [
        "ssl certificate problem",
        "server certificate verification failed",
        "certificate verify failed",
        "certgetcertificatechain trust error",
        "sec_e_untrusted_root",
    ];
    lines.iter().any(|line| {
        let line = line.as_ref().to_ascii_lowercase();
        NEEDLES.iter().any(|needle| line.contains(needle))
    })
}

pub fn cargo() -> Command {
    command(current().and_then(|t| t.cargo), "cargo")
}

pub fn cargo_for(workspace: &Path) -> Command {
    let proxy = if pins_toolchain(workspace) {
        rustup().and_then(|rustup| rustup_cargo(&rustup))
    } else {
        None
    };
    let pinned = proxy.is_some();
    let mut c = command(proxy.or_else(|| current().and_then(|t| t.cargo)), "cargo");
    if pinned {
        c.env_remove("RUSTUP_TOOLCHAIN");
    }
    c
}

pub(crate) fn pins_toolchain(dir: &Path) -> bool {
    dir.ancestors()
        .any(|d| d.join("rust-toolchain.toml").is_file() || d.join("rust-toolchain").is_file())
}

fn rustup_cargo(rustup: &Path) -> Option<PathBuf> {
    let dir = match rustup.parent().filter(|d| !d.as_os_str().is_empty()) {
        Some(dir) => dir.to_path_buf(),
        None => cargo_places("rustup")
            .into_iter()
            .flatten()
            .find(|p| p.is_file())?
            .parent()?
            .to_path_buf(),
    };
    let cargo = dir.join(platform::exe_name("cargo"));
    cargo.is_file().then_some(cargo)
}

pub fn rustc() -> Command {
    let beside = current()
        .and_then(|t| t.cargo)
        .or_else(rustup)
        .map(|found| found.with_file_name(platform::exe_name("rustc")));
    command(beside, "rustc")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolchainProblem {
    NoDefault,
    Broken(String),
    NotInstalled(String),
}

fn quoted_after(text: &str, marker: &str) -> Option<String> {
    let quotes = ['\'', '`', '"'];
    let rest = &text[text.find(marker)? + marker.len()..];
    let rest = rest.trim_start().strip_prefix(quotes)?;
    let end = rest.find(quotes)?;
    Some(rest[..end].trim().to_owned()).filter(|name| !name.is_empty())
}

pub fn toolchain_problem(output: &str) -> Option<ToolchainProblem> {
    let lower = output.to_ascii_lowercase();
    if lower.contains("missing manifest in toolchain") {
        let name = quoted_after(output, "missing manifest in toolchain")
            .unwrap_or_else(|| "stable".into());
        return Some(ToolchainProblem::Broken(name));
    }
    if lower.contains("no default is configured")
        || lower.contains("no default toolchain")
        || lower.contains("could not choose a version of")
    {
        return Some(ToolchainProblem::NoDefault);
    }
    if lower.contains("is not applicable to the") {
        if let Some(name) = quoted_after(output, "is not applicable to the") {
            return Some(ToolchainProblem::Broken(name));
        }
    }
    if lower.contains("is not installed for the toolchain") {
        if let Some(name) = quoted_after(output, "is not installed for the toolchain") {
            return Some(ToolchainProblem::Broken(name));
        }
    }
    if lower.contains("is not installed") {
        if let Some(name) = quoted_after(output, "toolchain") {
            return Some(ToolchainProblem::NotInstalled(name));
        }
    }
    None
}

pub fn toolchain_repair(problem: &ToolchainProblem) -> Vec<Vec<String>> {
    let args = |list: &[&str]| list.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    match problem {
        ToolchainProblem::NoDefault => vec![args(&["default", "stable"])],
        ToolchainProblem::Broken(name) => vec![
            args(&["toolchain", "uninstall", name]),
            args(&["toolchain", "install", name]),
        ],
        ToolchainProblem::NotInstalled(name) => vec![args(&["toolchain", "install", name])],
    }
}

pub fn rustup_home() -> Option<PathBuf> {
    env_path("RUSTUP_HOME").or_else(|| {
        env_path(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(|home| home.join(".rustup"))
    })
}

pub fn rustup_toolchains() -> Option<PathBuf> {
    rustup_home().map(|home| home.join("toolchains"))
}

pub fn disk_full(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ["(os error 112)", "(os error 39)", "no space left on device"]
        .iter()
        .any(|needle| lower.contains(needle))
        || (cfg!(unix) && lower.contains("(os error 28)"))
        || lower.contains("not enough space on the disk")
}

pub fn download_failed(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "could not download file",
        "error downloading file",
        "error sending request for url",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

pub fn rustc_host(version_output: &str) -> Option<&str> {
    version_output
        .lines()
        .find_map(|line| line.trim().strip_prefix("host:"))
        .map(str::trim)
}

pub fn is_windows_gnu(triple: &str) -> bool {
    triple.contains("-windows-gnu")
}

pub fn msvc_toolchain(name: &str) -> String {
    for gnu in ["-pc-windows-gnullvm", "-pc-windows-gnu"] {
        if let Some(stem) = name.strip_suffix(gnu) {
            return format!("{stem}-pc-windows-msvc");
        }
    }
    if name.contains("-pc-windows-") {
        return name.to_owned();
    }
    let arch = if std::env::consts::ARCH == "aarch64" {
        "aarch64"
    } else {
        "x86_64"
    };
    format!("{name}-{arch}-pc-windows-msvc")
}

pub fn transient_network_error<S: AsRef<str>>(lines: &[S]) -> bool {
    const PASSING: [&str; 19] = [
        "returned error: 500",
        "returned error: 502",
        "returned error: 503",
        "returned error: 504",
        "returned error: 429",
        "recv failure",
        "connection was reset",
        "connection reset",
        "connection timed out",
        "operation timed out",
        "could not resolve host",
        "failed to connect to",
        "early eof",
        "rpc failed",
        "unexpected disconnect",
        "the remote end hung up unexpectedly",
        "ssl_read",
        "schannel: failed to receive",
        "http/2 stream",
    ];
    lines.iter().any(|line| {
        let line = line.as_ref().to_ascii_lowercase();
        PASSING.iter().any(|needle| line.contains(needle))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepoGone {
    TakenDown,
    Removed,
}

pub fn repository_gone<S: AsRef<str>>(lines: &[S]) -> Option<RepoGone> {
    const TAKEN_DOWN: [&str; 3] = [
        "dmca",
        "unavailable for legal reasons",
        "returned error: 451",
    ];
    const REMOVED: [&str; 5] = [
        "repository not found",
        "repository unavailable",
        "access to this repository has been disabled",
        "returned error: 404",
        "returned error: 403",
    ];
    let lower: Vec<String> = lines
        .iter()
        .map(|line| line.as_ref().to_ascii_lowercase())
        .collect();
    let has = |needles: &[&str]| {
        lower
            .iter()
            .any(|line| needles.iter().any(|needle| line.contains(needle)))
    };
    if has(&TAKEN_DOWN) {
        Some(RepoGone::TakenDown)
    } else if has(&REMOVED)
        || lower
            .iter()
            .any(|line| line.starts_with("fatal: repository '") && line.ends_with("' not found"))
    {
        Some(RepoGone::Removed)
    } else {
        None
    }
}

pub fn has_manager() -> bool {
    #[cfg(windows)]
    {
        answers(Path::new("winget"))
    }
    #[cfg(not(windows))]
    {
        true
    }
}

pub const LINUX_PACKAGES_HINT: &str = msg_str!("Install Git and a C compiler with the system's package manager, then press Fix and verify again: on Debian and Ubuntu `sudo apt install git build-essential curl`, on Fedora `sudo dnf install git gcc curl`, on Arch `sudo pacman -S git base-devel curl`.");

#[cfg(not(windows))]
fn rustup_steps(downloader: &'static str) -> Vec<Step> {
    let dir = crate::brand::private_temp();
    let _ = std::fs::create_dir_all(&dir);
    let script = dir.join("rustup-init.sh");
    let download: Vec<String> = if downloader.ends_with("wget") {
        vec![
            "--https-only".into(),
            "-q".into(),
            "-O".into(),
            script.display().to_string(),
            "https://sh.rustup.rs".into(),
        ]
    } else {
        vec![
            "--proto".into(),
            "=https".into(),
            "--tlsv1.2".into(),
            "-sSfL".into(),
            "https://sh.rustup.rs".into(),
            "-o".into(),
            script.display().to_string(),
        ]
    };
    vec![
        Step {
            what: "Rust",
            program: downloader,
            args: download,
            opens_installer: false,
        },
        Step {
            what: "Rust",
            program: "/bin/sh",
            args: vec![script.display().to_string(), "-y".into()],
            opens_installer: false,
        },
    ]
}

pub fn rustup() -> Option<PathBuf> {
    find("rustup", &cargo_places("rustup"))
}

pub fn by_hand_hint(missing: &[&str]) -> String {
    if cfg!(all(unix, not(target_os = "macos"))) && missing.iter().any(|what| *what != "Rust") {
        return LINUX_PACKAGES_HINT.to_string();
    }
    let steps: Vec<String> = missing
        .iter()
        .map(|what| format!("{what} from {}", manual_install_page(what)))
        .collect();
    let winget = if cfg!(windows) {
        " A winget install can report success while the tool does not run."
    } else {
        ""
    };
    format!(
        "Install {} by hand, then press Fix again.{winget}",
        steps.join("; ")
    )
}

pub fn manual_install_page(what: &str) -> &'static str {
    match what {
        "Git" => "https://git-scm.com/download/win",
        "Rust" => "https://rustup.rs",
        _ => "https://visualstudio.microsoft.com/visual-cpp-build-tools/",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WingetOutcome {
    AlreadyInstalled,
    RestartToFinish,
    Cancelled,
    Blocked,
    Failed,
}

fn exit_code(error: &str) -> Option<u32> {
    let lower = error.to_ascii_lowercase();
    let rest = lower[lower.find("exit code")? + "exit code".len()..].trim_start_matches([':', ' ']);
    if let Some(hex) = rest.strip_prefix("0x") {
        let hex: String = hex.chars().take_while(char::is_ascii_hexdigit).collect();
        return u32::from_str_radix(&hex, 16).ok();
    }
    let digits: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    digits
        .parse::<u32>()
        .ok()
        .or_else(|| digits.parse::<i32>().ok().map(|code| code as u32))
}

pub fn winget_outcome(error: &str) -> WingetOutcome {
    exit_code(error).map_or(WingetOutcome::Failed, winget_code_outcome)
}

pub fn winget_code_outcome(code: u32) -> WingetOutcome {
    match code {
        0x8A15_002B | 0x8A15_0061 | 0x8A15_010D => WingetOutcome::AlreadyInstalled,
        0x8A15_0109 | 0x8A15_010B | 3010 | 1641 => WingetOutcome::RestartToFinish,
        0x8A15_010C | 1602 | 1223 => WingetOutcome::Cancelled,
        0x8A15_0102 | 0x8A15_010A | 1618 => WingetOutcome::Blocked,
        _ => WingetOutcome::Failed,
    }
}

pub fn winget_exit_outcome(code: Option<i32>) -> WingetOutcome {
    code.map_or(WingetOutcome::Failed, |code| {
        winget_code_outcome(code as u32)
    })
}

pub fn winget_already_installed(error: &str) -> bool {
    winget_outcome(error) == WingetOutcome::AlreadyInstalled
}

pub struct Step {
    pub what: &'static str,
    pub program: &'static str,
    pub args: Vec<String>,
    pub opens_installer: bool,
}

pub fn install_steps(t: &Tools) -> Vec<Step> {
    #[cfg(windows)]
    {
        let common = [
            "--exact",
            "--source",
            "winget",
            "--accept-package-agreements",
            "--accept-source-agreements",
        ];
        let mut steps = Vec::new();
        let mut step = |what: &'static str, id: &str, extra: &[&str]| {
            let mut args: Vec<String> = vec!["install".into(), "--id".into(), id.into()];
            args.extend(common.iter().map(|s| s.to_string()));
            args.extend(extra.iter().map(|s| s.to_string()));
            steps.push(Step {
                what,
                program: "winget",
                args,
                opens_installer: false,
            });
        };
        if t.git.is_none() {
            step("Git", "Git.Git", &["--silent"]);
        }
        if !t.clt {
            step(
                BUILD_TOOLS,
                "Microsoft.VisualStudio.2022.BuildTools",
                &[
                    "--override",
                    "--wait --passive --norestart --add Microsoft.VisualStudio.Workload.VCTools --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 --includeRecommended",
                ],
            );
        }
        if t.cargo.is_none() && rustup().is_none() {
            step("Rust", "Rustlang.Rustup", &["--silent"]);
        }
        steps
    }
    #[cfg(target_os = "macos")]
    {
        let mut steps = Vec::new();
        if !t.clt {
            steps.push(Step {
                what: BUILD_TOOLS,
                program: "/usr/bin/xcode-select",
                args: vec!["--install".into()],
                opens_installer: true,
            });
        }
        if t.git.is_none() && answers(Path::new("/opt/homebrew/bin/brew")) {
            steps.push(Step {
                what: "Git",
                program: "/opt/homebrew/bin/brew",
                args: vec!["install".into(), "git".into()],
                opens_installer: false,
            });
        }
        if t.cargo.is_none() && rustup().is_none() {
            steps.extend(rustup_steps("/usr/bin/curl"));
        }
        steps
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if t.cargo.is_some() || rustup().is_some() {
            return Vec::new();
        }
        let downloader = ["curl", "wget"]
            .into_iter()
            .find(|program| answers(Path::new(program)));
        match downloader {
            Some(downloader) => rustup_steps(downloader),
            None => Vec::new(),
        }
    }
}

pub fn wait_until_installed(what: &str, seconds: u64) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    loop {
        let now = detect();
        let done = match what {
            "Rust" => now.cargo.is_some(),
            "Git" => now.git.is_some(),
            _ => now.clt,
        };
        if done {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

pub fn git_version() -> Option<String> {
    let t = current()?;
    let mut c = command(t.git, "git");
    c.arg("--version");
    let out = c.output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
#[cfg(test)]
mod tests {
    #[test]
    fn every_git_command_trusts_its_folder() {
        let args: Vec<_> = super::git()
            .arg("status")
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args[..2], ["-c", "safe.directory=*"]);
        assert_eq!(args.last().map(String::as_str), Some("status"));
    }

    #[test]
    fn a_certificate_git_cannot_check_is_told_apart() {
        assert!(super::certificate_problem(&[
            "Cloning into 'repos/monte-alt_vesper'...",
            "fatal: unable to access 'https://github.com/monte-alt/vesper.git/': SSL certificate problem: unable to get local issuer certificate",
        ]));
        assert!(super::certificate_problem(&[
            "fatal: unable to access 'https://github.com/a/b.git/': SSL certificate problem: self signed certificate in certificate chain",
        ]));
        assert!(super::certificate_problem(&[
            "fatal: unable to access 'https://github.com/a/b.git/': server certificate verification failed. CAfile: none CRLfile: none",
        ]));
        assert!(!super::certificate_problem(&[
            "fatal: unable to access 'https://github.com/a/b.git/': schannel: failed to receive handshake, SSL/TLS connection failed",
        ]));
        assert!(!super::certificate_problem(&[
            "fatal: unable to access 'https://github.com/a/b.git/': Could not resolve host: github.com",
            "fatal: repository 'https://github.com/a/b.git/' not found",
        ]));
        assert!(!super::transient_network_error(&[
            "fatal: unable to access 'https://github.com/a/b.git/': SSL certificate problem: unable to get local issuer certificate",
        ]));
    }

    #[test]
    fn a_toolchain_file_in_the_workspace_or_above_pins_the_toolchain() {
        let root = std::env::temp_dir().join(format!("vil-pin-{}", std::process::id()));
        let workspace = root.join("repo").join("crates");
        std::fs::create_dir_all(&workspace).unwrap();
        assert!(!super::pins_toolchain(&workspace));
        let file = root.join("repo").join("rust-toolchain.toml");
        std::fs::write(&file, "[toolchain]\nchannel = \"1.98.1\"\n").unwrap();
        assert!(super::pins_toolchain(&workspace));
        assert!(super::pins_toolchain(&root.join("repo")));
        std::fs::remove_file(&file).unwrap();
        std::fs::write(workspace.join("rust-toolchain"), "1.98.1\n").unwrap();
        assert!(super::pins_toolchain(&workspace));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rustups_own_cargo_is_the_one_beside_it() {
        let dir = std::env::temp_dir().join(format!("vil-proxy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rustup = dir.join(super::platform::exe_name("rustup"));
        assert_eq!(super::rustup_cargo(&rustup), None);
        let cargo = dir.join(super::platform::exe_name("cargo"));
        std::fs::write(&cargo, b"").unwrap();
        assert_eq!(super::rustup_cargo(&rustup), Some(cargo));
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;

    #[test]
    fn a_missing_tool_is_named_with_its_install_page() {
        let hint = by_hand_hint(&["Rust"]);
        assert!(hint.contains("Rust from https://rustup.rs"), "{hint}");
        assert!(hint.contains("press Fix again"));
        if !cfg!(all(unix, not(target_os = "macos"))) {
            assert!(by_hand_hint(&["Git", "Rust"]).contains("git-scm.com"));
        }
    }

    #[cfg(windows)]
    #[test]
    fn the_developer_environment_puts_the_linker_on_the_path() {
        let Some(vars) = platform::msvc_env() else {
            return;
        };
        let value = |name: &str| {
            vars.iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(name))
                .map(|(_, value)| value.to_lowercase())
                .unwrap_or_default()
        };
        assert!(
            value("path").contains("hostx64"),
            "PATH has no linker folder"
        );
        assert!(!value("lib").is_empty(), "LIB is not set");
    }

    #[test]
    fn linux_install_steps_get_rust_for_the_account() {
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let steps = install_steps(&Tools::default());
            if !steps.is_empty() {
                assert!(steps.iter().all(|step| step.what == "Rust"));
                assert!(steps[0].args.iter().any(|a| a == "https://sh.rustup.rs"));
            }
            assert_eq!(by_hand_hint(&["Git"]), LINUX_PACKAGES_HINT);
        }
    }

    #[test]
    fn a_failed_download_is_told_apart_from_a_damaged_toolchain() {
        assert!(download_failed("info: syncing channel updates for 1.98.1-x86_64-pc-windows-msvc\nerror: could not download file from 'https://static.rust-lang.org/dist/channel-rust-1.98.1.toml.sha256' to 'C:\\x\\.rustup\\tmp\\i0e_file': error downloading file: error sending request for url (https://static.rust-lang.org/dist/channel-rust-1.98.1.toml.sha256): client error (Connect): An existing connection was forcibly closed by the remote host. (os error 10054)"));
        assert!(!download_failed(
            "error: missing manifest in toolchain 'stable-x86_64-pc-windows-msvc'"
        ));
    }

    #[test]
    fn toolchain_problems_are_read_from_rustups_answer() {
        let broken = "error: process didn't exit successfully: `rustc -vV` (exit code: 1)\n--- stderr\nerror: missing manifest in toolchain 'stable-x86_64-pc-windows-msvc'\nhelp: this may happen if the toolchain installation was interrupted";
        assert_eq!(
            toolchain_problem(broken),
            Some(ToolchainProblem::Broken(
                "stable-x86_64-pc-windows-msvc".into()
            ))
        );
        assert_eq!(
            toolchain_repair(&ToolchainProblem::Broken(
                "stable-x86_64-pc-windows-msvc".into()
            )),
            vec![
                vec!["toolchain", "uninstall", "stable-x86_64-pc-windows-msvc"],
                vec!["toolchain", "install", "stable-x86_64-pc-windows-msvc"],
            ]
        );
        let no_default = "error: rustup could not choose a version of cargo to run, because one wasn't specified explicitly, and no default is configured.\nhelp: run 'rustup default stable' to download the latest stable release of Rust and set it as your default toolchain.";
        assert_eq!(
            toolchain_problem(no_default),
            Some(ToolchainProblem::NoDefault)
        );
        assert_eq!(
            toolchain_repair(&ToolchainProblem::NoDefault),
            vec![vec!["default", "stable"]]
        );
        assert_eq!(
            toolchain_problem(
                "error: toolchain 'nightly-2025-06-01-x86_64-pc-windows-msvc' is not installed"
            ),
            Some(ToolchainProblem::NotInstalled(
                "nightly-2025-06-01-x86_64-pc-windows-msvc".into()
            ))
        );
        assert_eq!(toolchain_problem("error[E0463]: can't find crate"), None);
        let half = "error: the 'cargo.exe' binary, normally provided by the 'cargo' component, is not applicable to the '1.98.1-x86_64-pc-windows-msvc' toolchain";
        let pinned = ToolchainProblem::Broken("1.98.1-x86_64-pc-windows-msvc".into());
        assert_eq!(toolchain_problem(half), Some(pinned.clone()));
        assert_eq!(
            toolchain_repair(&pinned),
            vec![
                vec!["toolchain", "uninstall", "1.98.1-x86_64-pc-windows-msvc"],
                vec!["toolchain", "install", "1.98.1-x86_64-pc-windows-msvc"],
            ]
        );
        assert_eq!(
            toolchain_problem("error: the 'cargo' binary, normally provided by the 'cargo' component, is not installed for the toolchain 'stable-x86_64-unknown-linux-gnu'"),
            Some(ToolchainProblem::Broken("stable-x86_64-unknown-linux-gnu".into()))
        );
    }

    #[test]
    fn a_full_drive_is_told_from_the_error_code() {
        assert!(disk_full("error: failed to extract package: There is not enough space on the disk. (os error 112)"));
        assert!(disk_full("error: failed to extract package: Il n'y a pas assez d'espace sur le disque. (os error 112)"));
        assert!(disk_full(
            "error: failed to write: No space left on device (os error 28)"
        ));
        assert!(!disk_full(
            "error: failed to extract package: Access is denied. (os error 5)"
        ));
        assert!(!disk_full("error[E0308]: mismatched types"));
    }

    #[test]
    fn a_mingw_toolchain_gets_its_msvc_twin() {
        let version = "rustc 1.91.0 (f8297e351 2025-10-28)\nbinary: rustc\nhost: x86_64-pc-windows-gnu\nrelease: 1.91.0";
        let host = rustc_host(version).unwrap();
        assert_eq!(host, "x86_64-pc-windows-gnu");
        assert!(is_windows_gnu(host));
        assert!(is_windows_gnu("aarch64-pc-windows-gnullvm"));
        assert!(!is_windows_gnu("x86_64-pc-windows-msvc"));
        assert!(!is_windows_gnu("x86_64-unknown-linux-gnu"));
        assert_eq!(
            msvc_toolchain("stable-x86_64-pc-windows-gnu"),
            "stable-x86_64-pc-windows-msvc"
        );
        assert_eq!(
            msvc_toolchain("nightly-2025-01-01-x86_64-pc-windows-gnullvm"),
            "nightly-2025-01-01-x86_64-pc-windows-msvc"
        );
        assert_eq!(
            msvc_toolchain("stable-x86_64-pc-windows-msvc"),
            "stable-x86_64-pc-windows-msvc"
        );
        assert!(msvc_toolchain("1.85.0").starts_with("1.85.0-"));
        assert!(msvc_toolchain("1.85.0").ends_with("-pc-windows-msvc"));
    }

    #[test]
    fn passing_network_errors_are_told_from_lasting_ones() {
        assert!(transient_network_error(&[
            "fatal: unable to access 'https://codeberg.org/x/y/': The requested URL returned error: 504"
        ]));
        assert!(transient_network_error(&[
            "fatal: unable to access 'https://github.com/x/y.git/': Recv failure: Connection was reset"
        ]));
        assert!(transient_network_error(&[
            "error: RPC failed; curl 92 HTTP/2 stream 0 was not closed cleanly"
        ]));
        assert!(!transient_network_error(&[
            "remote: Repository not found.",
            "fatal: repository 'https://github.com/x/y.git/' not found"
        ]));
        assert!(!transient_network_error(&[
            "fatal: unable to access 'https://x/': The requested URL returned error: 403"
        ]));
    }

    #[test]
    fn a_taken_down_or_removed_repository_is_told_apart() {
        assert_eq!(
            repository_gone(&[
                "Cloning into '<private>\repos\trustno1-coder_VIctory-NVIDIA'...",
                "remote: Repository unavailable due to DMCA takedown.",
                "remote: See the takedown notice for more details:",
                "remote:   https://github.com/github/dmca/blob/master/2026/12/2026-12-01-take-two-2.md.",
                "fatal: unable to access 'https://github.com/trustno1-coder/VIctory-NVIDIA.git/': The requested URL returned error: 403",
            ]),
            Some(RepoGone::TakenDown)
        );
        assert_eq!(
            repository_gone(&[
                "fatal: unable to access 'https://x/y.git/': The requested URL returned error: 451"
            ]),
            Some(RepoGone::TakenDown)
        );
        assert_eq!(
            repository_gone(&[
                "remote: Repository not found.",
                "fatal: repository 'https://github.com/x/y.git/' not found"
            ]),
            Some(RepoGone::Removed)
        );
        assert_eq!(
            repository_gone(&["fatal: repository 'https://github.com/x/y.git/' not found"]),
            Some(RepoGone::Removed)
        );
        assert_eq!(
            repository_gone(&[
                "fatal: unable to access 'https://x/': The requested URL returned error: 403"
            ]),
            Some(RepoGone::Removed)
        );
        assert_eq!(
            repository_gone(&[
                "fatal: unable to access 'https://x/': The requested URL returned error: 504"
            ]),
            None
        );
        assert_eq!(repository_gone(&["error: some other failure"]), None);
    }

    #[test]
    fn a_cargo_folder_that_refuses_writing_is_found() {
        let root =
            std::env::temp_dir().join(format!("vilauncher-cargo-home-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert!(cargo_home_writable(&root));
        assert!(root.join("registry").join("cache").is_dir());
        let blocked = root.join("blocked");
        std::fs::create_dir_all(&blocked).unwrap();
        std::fs::write(blocked.join("registry"), b"not a folder").unwrap();
        assert!(!cargo_home_writable(&blocked));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn winget_nothing_to_upgrade_counts_as_installed() {
        assert!(winget_already_installed(
            "\"winget\" ended with exit code: 0x8a15002b"
        ));
        assert!(winget_already_installed("ended with exit code: 0x8A15002B"));
        assert!(!winget_already_installed(
            "\"winget\" ended with exit code: 0x8a150011"
        ));
        assert!(!winget_already_installed("could not start winget"));
    }

    #[test]
    fn winget_results_are_read_from_the_exit_code() {
        use WingetOutcome::*;
        let ended = |code: &str| format!("\"winget\" ended with exit code: {code}");
        assert_eq!(winget_outcome(&ended("0x8a15002b")), AlreadyInstalled);
        assert_eq!(winget_outcome(&ended("0x8a150061")), AlreadyInstalled);
        assert_eq!(winget_outcome(&ended("0x8a15010d")), AlreadyInstalled);
        assert_eq!(winget_outcome(&ended("0x8a150109")), RestartToFinish);
        assert_eq!(winget_outcome(&ended("3010")), RestartToFinish);
        assert_eq!(winget_outcome(&ended("0x8a15010c")), Cancelled);
        assert_eq!(winget_outcome(&ended("1223")), Cancelled);
        assert_eq!(winget_outcome(&ended("1618")), Blocked);
        assert_eq!(winget_outcome(&ended("0x8a150102")), Blocked);
        assert_eq!(winget_outcome(&ended("-1978335189")), AlreadyInstalled);
        assert_eq!(winget_outcome(&ended("0x8a150011")), Failed);
        assert_eq!(winget_outcome(&ended("1")), Failed);
        assert_eq!(
            winget_outcome("could not start \"winget\": not found"),
            Failed
        );
        assert_eq!(winget_exit_outcome(Some(-1978335189)), AlreadyInstalled);
        assert_eq!(
            winget_exit_outcome(Some(0x8A15_0061_u32 as i32)),
            AlreadyInstalled
        );
        assert_eq!(
            winget_exit_outcome(Some(0x8A15_010D_u32 as i32)),
            AlreadyInstalled
        );
        assert_eq!(winget_exit_outcome(Some(0x8A15_010C_u32 as i32)), Cancelled);
        assert_eq!(winget_exit_outcome(Some(3010)), RestartToFinish);
        assert_eq!(winget_exit_outcome(Some(1)), Failed);
        assert_eq!(winget_exit_outcome(None), Failed);
        assert_eq!(winget_code_outcome(0x8A15_002B), AlreadyInstalled);
    }

    #[cfg(windows)]
    #[test]
    fn the_build_tools_install_adds_the_sdk_and_never_restarts_the_pc() {
        let steps = install_steps(&Tools {
            git: Some("git".into()),
            cargo: Some("cargo".into()),
            clt: false,
        });
        assert_eq!(steps.len(), 1);
        let override_args = steps[0]
            .args
            .iter()
            .skip_while(|arg| *arg != "--override")
            .nth(1)
            .expect("an --override");
        for part in [
            "--wait",
            "--norestart",
            "Microsoft.VisualStudio.Workload.VCTools",
            "--includeRecommended",
        ] {
            assert!(override_args.contains(part), "{override_args}");
        }
    }
}
