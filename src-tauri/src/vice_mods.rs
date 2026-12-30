use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(crate) const DOWNLOAD_PAGE: &str = "https://vicemods6.com/download";
const API: &str = "https://api.vicemods6.com";
const INSTALLER_HOSTS: &[&str] = &["cdn.vicemods6.com", "dl.vicemods6.com"];
const INSTALLER_LIMIT: u64 = 300 * 1024 * 1024;
const PRODUCT: &str = "Vice Mods VI";
const PROGRAM: &str = "vm-app.exe";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Vice Mods VI";
const SCHEME_KEY: &str = r"Software\Classes\vicemods\shell\open\command";
const REFRESH: Duration = Duration::from_secs(3600);
const RETRY: Duration = Duration::from_secs(5 * 60);
const ANSWER_LIMIT: u64 = 4_000_000;

fn is_semver(v: &str) -> bool {
    if v.len() > 64 {
        return false;
    }
    let (rest, build) = match v.split_once('+') {
        Some((rest, build)) => (rest, Some(build)),
        None => (v, None),
    };
    let (core, pre) = match rest.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (rest, None),
    };
    let number = |n: &str| {
        !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && (n == "0" || !n.starts_with('0'))
    };
    let ident =
        |i: &str| !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| number(p))
        && pre.is_none_or(|pre| {
            pre.split('.')
                .all(|i| ident(i) && (!i.bytes().all(|b| b.is_ascii_digit()) || number(i)))
        })
        && build.is_none_or(|build| build.split('.').all(ident))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Registry {
    pub display_version: Option<String>,
    pub install_location: Option<String>,
    pub main_binary: Option<String>,
    pub display_icon: Option<String>,
    pub scheme_command: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Detected {
    pub installed: bool,
    pub version: Option<String>,
    pub program: Option<PathBuf>,
    pub scheme: bool,
}

fn unquote(s: &str) -> &str {
    let s = s.trim();
    s.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(s)
}

fn command_program(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let program = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => command.split(' ').next()?,
    };
    (!program.is_empty()).then(|| PathBuf::from(program))
}

fn icon_program(icon: &str) -> Option<PathBuf> {
    let icon = unquote(icon);
    let icon = match icon.rsplit_once(',') {
        Some((path, index)) if index.trim().parse::<i32>().is_ok() => unquote(path),
        _ => icon,
    };
    (!icon.is_empty()).then(|| PathBuf::from(icon))
}

fn clean_version(v: &str) -> Option<String> {
    let v = v.trim();
    (!v.is_empty()
        && v.len() <= 32
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-+".contains(c)))
    .then(|| v.to_owned())
}

pub(crate) fn from_registry(
    r: &Registry,
    exists: impl Fn(&Path) -> bool,
    local_app_data: Option<&Path>,
) -> Detected {
    let from_key = r
        .install_location
        .as_deref()
        .map(unquote)
        .filter(|dir| !dir.is_empty())
        .zip(r.main_binary.as_deref().map(unquote))
        .filter(|(_, exe)| !exe.is_empty() && !exe.contains(['\\', '/']))
        .map(|(dir, exe)| Path::new(dir).join(exe));
    let candidates = [
        from_key,
        r.display_icon.as_deref().and_then(icon_program),
        local_app_data.map(|dir| dir.join(PRODUCT).join(PROGRAM)),
        r.scheme_command.as_deref().and_then(command_program),
    ];
    let program = candidates
        .into_iter()
        .flatten()
        .filter(|p| p.is_absolute() || cfg!(not(windows)))
        .find(|p| exists(p));
    Detected {
        installed: program.is_some(),
        version: program
            .as_ref()
            .and(r.display_version.as_deref())
            .and_then(clean_version),
        scheme: r
            .scheme_command
            .as_deref()
            .and_then(command_program)
            .is_some_and(|p| exists(&p)),
        program,
    }
}

pub(crate) fn detect() -> Detected {
    if cfg!(test) || !cfg!(windows) {
        return Detected::default();
    }
    let read = |value: Option<&str>| {
        crate::platform::registry_string(false, UNINSTALL_KEY, value)
            .or_else(|| crate::platform::registry_string(true, UNINSTALL_KEY, value))
    };
    let registry = Registry {
        display_version: read(Some("DisplayVersion")),
        install_location: read(Some("InstallLocation")),
        main_binary: read(Some("MainBinaryName")),
        display_icon: read(Some("DisplayIcon")),
        scheme_command: crate::platform::registry_string(false, SCHEME_KEY, None)
            .or_else(|| crate::platform::registry_string(true, SCHEME_KEY, None)),
    };
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    from_registry(&registry, |p| p.is_file(), local.as_deref())
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Offer {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Deserialize)]
struct ReleaseWire {
    version: String,
    #[serde(default)]
    channel: String,
    #[serde(default)]
    artifacts: Vec<ArtifactWire>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ArtifactWire {
    #[serde(default)]
    target: String,
    #[serde(default)]
    arch: String,
    #[serde(default)]
    bundle: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    size_bytes: u64,
    #[serde(default)]
    sha256: String,
}

fn installer_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    INSTALLER_HOSTS.contains(&host)
        && url.len() <= 1024
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

fn version_key(v: &str) -> Option<(u64, u64, u64)> {
    let core = v.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(|p| p.parse::<u64>().ok());
    Some((parts.next()??, parts.next()??, parts.next()??))
}

pub(crate) fn parse_releases(bytes: &[u8]) -> Option<Offer> {
    let releases: Vec<Value> = serde_json::from_slice(bytes).ok()?;
    releases
        .into_iter()
        .filter_map(|v| serde_json::from_value::<ReleaseWire>(v).ok())
        .filter(|r| r.channel == "stable" && is_semver(&r.version))
        .filter_map(|r| {
            let a = r.artifacts.into_iter().find(|a| {
                a.target == "windows"
                    && a.arch == "x86_64"
                    && a.bundle == "nsis"
                    && installer_url(&a.url)
                    && a.size_bytes > 0
                    && a.size_bytes <= INSTALLER_LIMIT
                    && a.sha256.len() == 64
                    && a.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            })?;
            Some(Offer {
                version: r.version,
                url: a.url,
                size: a.size_bytes,
                sha256: a.sha256.to_ascii_lowercase(),
            })
        })
        .max_by_key(|o| version_key(&o.version))
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Install {
    Idle,
    Downloading { got: u64, total: u64 },
    Started,
    Failed { error: String },
}

#[derive(Default)]
struct OfferStore {
    offer: Option<Offer>,
    checked: u64,
    fetching: bool,
}

fn offer_store() -> &'static Mutex<OfferStore> {
    static STORE: OnceLock<Mutex<OfferStore>> = OnceLock::new();
    STORE.get_or_init(Default::default)
}

fn install_state() -> &'static Mutex<Install> {
    static STATE: OnceLock<Mutex<Install>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(Install::Idle))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn checked_at(answered: bool, now: u64) -> u64 {
    if answered {
        now
    } else {
        now.saturating_sub(REFRESH.as_secs() - RETRY.as_secs())
    }
}

fn agent() -> ureq::Agent {
    crate::net::builder()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent(crate::brand::USER_AGENT)
        .build()
}

fn get(path: &str) -> Option<Vec<u8>> {
    let response = agent().get(&format!("{API}{path}")).call().ok()?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(ANSWER_LIMIT + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= ANSWER_LIMIT).then_some(bytes)
}

fn offer(refresh: bool, changed: impl Fn() + Send + 'static) -> Option<Offer> {
    let mut s = offer_store().lock().unwrap();
    let stale = now().saturating_sub(s.checked) >= REFRESH.as_secs();
    if (stale || refresh) && !s.fetching && cfg!(windows) && !cfg!(test) {
        s.fetching = true;
        std::thread::spawn(move || {
            let offer = get("/v1/app/releases").and_then(|bytes| parse_releases(&bytes));
            let mut s = offer_store().lock().unwrap();
            s.fetching = false;
            s.checked = checked_at(offer.is_some(), now());
            if offer.is_some() {
                s.offer = offer;
            }
            drop(s);
            changed();
        });
    }
    s.offer.clone()
}

fn setup_name(version: &str) -> String {
    let version: String = version
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || ".-".contains(*c))
        .take(32)
        .collect();
    format!("Vice-Mods-VI-{version}-setup.exe")
}

pub(crate) fn install(dir: &Path, changed: impl Fn() + Send + 'static) -> Result<(), String> {
    if !cfg!(windows) {
        return Err(msg_str!("Vice Mods VI runs on Windows only.").into());
    }
    let offer = offer_store().lock().unwrap().offer.clone().ok_or(msg_str!(
        "The Vice Mods VI setup is not known yet. Open its download page instead."
    ))?;
    {
        let mut state = install_state().lock().unwrap();
        if matches!(*state, Install::Downloading { .. }) {
            return Ok(());
        }
        *state = Install::Downloading {
            got: 0,
            total: offer.size,
        };
    }
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        let result = download(&offer, &dir, &changed).and_then(|setup| start(&setup));
        *install_state().lock().unwrap() = match result {
            Ok(()) => Install::Started,
            Err(error) => Install::Failed { error },
        };
        changed();
    });
    Ok(())
}

fn download(offer: &Offer, dir: &Path, changed: &dyn Fn()) -> Result<PathBuf, String> {
    let failed = |error: String| msg!("Could not download the Vice Mods VI setup: {error}");
    std::fs::create_dir_all(dir).map_err(|e| failed(e.to_string()))?;
    let path = dir.join(setup_name(&offer.version));
    let part = path.with_extension("part");
    let response = agent()
        .get(&offer.url)
        .call()
        .map_err(|e| failed(e.to_string()))?;
    let mut reader = response.into_reader().take(offer.size + 1);
    let mut file = std::fs::File::create(&part).map_err(|e| failed(e.to_string()))?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 16];
    let mut got = 0u64;
    let mut shown = 0u64;
    loop {
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                return Err(failed(e.to_string()));
            }
        };
        digest.update(&buffer[..read]);
        if let Err(e) = file.write_all(&buffer[..read]) {
            let _ = std::fs::remove_file(&part);
            return Err(failed(e.to_string()));
        }
        got += read as u64;
        if got - shown >= 512 * 1024 {
            shown = got;
            *install_state().lock().unwrap() = Install::Downloading {
                got,
                total: offer.size,
            };
            changed();
        }
    }
    drop(file);
    let hex: String = digest
        .finish()
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if got != offer.size || hex != offer.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(msg_str!(
            "The downloaded Vice Mods VI setup does not match its published SHA-256 checksum, so it was not started."
        )
        .into());
    }
    let _ = std::fs::remove_file(&path);
    std::fs::rename(&part, &path).map_err(|e| failed(e.to_string()))?;
    Ok(path)
}

fn start(program: &Path) -> Result<(), String> {
    let name = program
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let command = || {
        let mut command = std::process::Command::new(program);
        if let Some(dir) = program.parent().filter(|d| d.is_dir()) {
            command.current_dir(dir);
        }
        command
    };
    match command().spawn() {
        Ok(_) => Ok(()),
        Err(error) if crate::platform::needs_elevation(&error) => {
            crate::elevation::start_detached(command(), move |not| not.say(&name))
        }
        Err(error) => {
            let program = program.display();
            Err(crate::elevation::blocked_start(&error, &name)
                .unwrap_or_else(|| msg!("Could not start {program}: {error}")))
        }
    }
}

pub(crate) fn open_app() -> Result<(), String> {
    match detect().program {
        Some(program) => start(&program),
        None => Err(msg_str!("Vice Mods VI is not installed on this PC.").into()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ModHandoff {
    Sent,
    Installing,
    Missing,
}

static WAITING_LINK: Mutex<Option<String>> = Mutex::new(None);

fn send_when_installed() {
    std::thread::spawn(|| {
        for _ in 0..(20 * 60 / 3) {
            std::thread::sleep(Duration::from_secs(3));
            if matches!(*install_state().lock().unwrap(), Install::Failed { .. }) {
                break;
            }
            if detect().scheme {
                std::thread::sleep(Duration::from_secs(2));
                if let Some(link) = WAITING_LINK.lock().unwrap().take() {
                    let _ = crate::platform::open_url(&link);
                }
                return;
            }
        }
        WAITING_LINK.lock().unwrap().take();
    });
}

pub(crate) fn install_mod(
    owner: &str,
    slug: &str,
    dir: &Path,
    changed: impl Fn() + Send + 'static,
) -> Result<ModHandoff, String> {
    let link = crate::vicemods_feed::install_link(owner, slug).ok_or("vm6:link")?;
    if !cfg!(windows) {
        return Err("windows".into());
    }
    if detect().scheme {
        crate::platform::open_url(&link)?;
        return Ok(ModHandoff::Sent);
    }
    if offer_store().lock().unwrap().offer.is_none() {
        return Ok(ModHandoff::Missing);
    }
    let first = WAITING_LINK.lock().unwrap().replace(link).is_none();
    install(dir, changed)?;
    if first {
        send_when_installed();
    }
    Ok(ModHandoff::Installing)
}

pub(crate) fn store_failure(log: &str) -> Option<u32> {
    let line = log
        .lines()
        .rev()
        .find(|l| l.contains("sign-in failed") || l.contains("signed in"))?;
    if !line.contains("sign-in failed") || !line.contains("credential store") {
        return None;
    }
    let code = line
        .split("error code")
        .nth(1)
        .and_then(|rest| {
            rest.trim_start()
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .and_then(|n| n.parse::<u32>().ok())
        })
        .unwrap_or(0);
    Some(code)
}

fn sign_in_failure() -> Option<u32> {
    if cfg!(test) {
        return None;
    }
    let path = crate::vicemods_status::data_dir()?
        .join("logs")
        .join("vice-mods.log");
    let mut file = std::fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let from = size.saturating_sub(128 << 10);
    std::io::Seek::seek(&mut file, std::io::SeekFrom::Start(from)).ok()?;
    let mut bytes = Vec::new();
    file.take(128 << 10).read_to_end(&mut bytes).ok()?;
    store_failure(&String::from_utf8_lossy(&bytes))
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct View {
    pub available: bool,
    pub installed: bool,
    pub version: Option<String>,
    pub offer: Option<OfferView>,
    pub install: Install,
    pub download_page: &'static str,
    pub state: crate::vicemods_bridge::Step,
    pub builds: Vec<crate::vicemods_bridge::BuildView>,
    pub sign_in_store_error: Option<u32>,
    pub vault: Option<crate::win_vault::Vault>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct OfferView {
    pub version: String,
    pub size: u64,
}

pub(crate) fn view(
    refresh: bool,
    builds: Vec<crate::vicemods_bridge::BuildView>,
    status: Option<&crate::vicemods_status::Status>,
    changed: impl Fn() + Send + 'static,
) -> View {
    use crate::vicemods_bridge::Step;
    let detected = detect();
    let state = match (detected.installed, status) {
        (false, _) => Step::Missing,
        (true, None) => Step::Unknown,
        (true, Some(s)) if !s.signed_in() => Step::SignedOut,
        _ => Step::Ready,
    };
    let offer = offer(refresh, changed);
    let install = install_state().lock().unwrap().clone();
    let sign_in_store_error = (state == Step::SignedOut).then(sign_in_failure).flatten();
    View {
        available: cfg!(windows),
        installed: detected.installed,
        version: detected.version,
        offer: offer.map(|o| OfferView {
            version: o.version,
            size: o.size,
        }),
        install,
        download_page: DOWNLOAD_PAGE,
        vault: sign_in_store_error.and_then(|_| crate::win_vault::seen()),
        sign_in_store_error,
        state,
        builds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn finds_the_app_from_the_registry() {
        let exe =
            |p: &Path| p == Path::new(r"C:\Users\p\AppData\Local\Vice Mods VI\Vice Mods VI.exe");
        let local = PathBuf::from(r"C:\Users\p\AppData\Local");
        let key = Registry {
            display_version: Some("0.2.10".into()),
            install_location: Some(r#""C:\Users\p\AppData\Local\Vice Mods VI""#.into()),
            main_binary: Some("Vice Mods VI.exe".into()),
            display_icon: Some(
                r#""C:\Users\p\AppData\Local\Vice Mods VI\Vice Mods VI.exe""#.into(),
            ),
            scheme_command: Some(
                r#""C:\Users\p\AppData\Local\Vice Mods VI\Vice Mods VI.exe" "%1""#.into(),
            ),
        };
        if cfg!(windows) {
            let found = from_registry(&key, exe, None);
            assert!(found.installed && found.scheme);
            assert_eq!(found.version.as_deref(), Some("0.2.10"));
            assert_eq!(
                found.program.as_deref(),
                Some(Path::new(
                    r"C:\Users\p\AppData\Local\Vice Mods VI\Vice Mods VI.exe"
                ))
            );
            let icon = Registry {
                display_icon: Some(
                    r"C:\Users\p\AppData\Local\Vice Mods VI\Vice Mods VI.exe,0".into(),
                ),
                ..Default::default()
            };
            assert!(from_registry(&icon, exe, None).installed);
            let vm_app =
                |p: &Path| p == Path::new(r"C:\Users\p\AppData\Local\Vice Mods VI\vm-app.exe");
            let found = from_registry(&Registry::default(), vm_app, Some(&local));
            assert!(found.installed && !found.scheme && found.version.is_none());
            assert!(!from_registry(&Registry::default(), exe, Some(&local)).installed);
        }
        let gone = from_registry(&key, |_| false, Some(&local));
        assert_eq!(gone, Detected::default());
        assert_eq!(
            from_registry(&Registry::default(), |_| false, None),
            Detected::default()
        );
    }

    #[test]
    fn reads_commands_and_icons() {
        assert_eq!(
            command_program(r#""C:\A B\x.exe" "%1""#),
            Some(PathBuf::from(r"C:\A B\x.exe"))
        );
        assert_eq!(
            command_program(r#"C:\x.exe "%1""#),
            Some(PathBuf::from(r"C:\x.exe"))
        );
        assert_eq!(command_program("  "), None);
        assert_eq!(
            icon_program(r#""C:\A B\x.exe",0"#),
            Some(PathBuf::from(r"C:\A B\x.exe"))
        );
        assert_eq!(
            icon_program(r"C:\A, B\x.exe"),
            Some(PathBuf::from(r"C:\A, B\x.exe"))
        );
        assert_eq!(clean_version(" 0.2.10 "), Some("0.2.10".into()));
        assert_eq!(clean_version("0.2.10 <b>"), None);
    }

    #[test]
    fn offers_the_newest_stable_windows_setup() {
        let artifact = |url: &str, sha: &str| json!({ "target": "windows", "arch": "x86_64", "bundle": "nsis", "url": url, "sizeBytes": 14059896, "sha256": sha });
        let sha = "c2a614782d035123e35cac91a4889860d42114b988f59a21e3b52bd4532618bb";
        let bytes = serde_json::to_vec(&json!([
            { "version": "0.2.9", "channel": "stable", "artifacts": [artifact("https://cdn.vicemods6.com/app/stable/0.2.9/s.exe", sha)] },
            { "version": "0.2.10", "channel": "stable", "notesMd": "x", "artifacts": [
                { "target": "macos", "arch": "aarch64", "bundle": "dmg", "url": "https://cdn.vicemods6.com/a.dmg", "sizeBytes": 1, "sha256": sha },
                artifact("https://cdn.vicemods6.com/app/stable/0.2.10/Vice%20Mods%20VI_0.2.10_x64-setup.exe", &sha.to_uppercase())
            ] },
            { "version": "0.3.0", "channel": "beta", "artifacts": [artifact("https://cdn.vicemods6.com/b.exe", sha)] },
            { "version": "0.4.0", "channel": "stable", "artifacts": [artifact("https://example.com/evil.exe", sha)] },
            { "version": "0.5.0", "channel": "stable", "artifacts": [artifact("https://cdn.vicemods6.com/short.exe", "abc")] },
            { "version": "x", "channel": "stable" }
        ]))
        .unwrap();
        let offer = parse_releases(&bytes).unwrap();
        assert_eq!(offer.version, "0.2.10");
        assert_eq!(offer.size, 14059896);
        assert_eq!(offer.sha256, sha);
        assert!(offer.url.ends_with("0.2.10_x64-setup.exe"));
        assert_eq!(parse_releases(b"{}"), None);
        assert_eq!(parse_releases(b"[]"), None);
        assert!(!installer_url("https://cdn.vicemods6.com.evil.com/x.exe"));
        assert!(!installer_url("http://cdn.vicemods6.com/x.exe"));
        assert!(installer_url("https://dl.vicemods6.com/app/x.exe"));
        assert_eq!(setup_name("0.2.10"), "Vice-Mods-VI-0.2.10-setup.exe");
        assert_eq!(setup_name(r"..\..\x"), "Vice-Mods-VI-....x-setup.exe");
    }

    #[test]
    fn a_sign_in_that_windows_would_not_store_is_found_in_the_app_log() {
        let log = "[2026-12-16][21:43:41][vm_app][INFO] starting Vice Mods VI version=0.3.4\n\
            [2026-12-16][21:44:28][vm_app::backend::real][WARN] sign-in failed: Internal error: credential store: Platform failure: Windows error code 8\n\
            [2026-12-16][21:48:26][vm_app::deeplink][INFO] deep link received kind=Discriminant(2)\n";
        assert_eq!(store_failure(log), Some(8));
        let other = "[x][vm_app::backend::real][WARN] sign-in failed: sign-in was denied\n";
        assert_eq!(store_failure(other), None);
        let later = format!("{log}[y][vm_app::backend::real][INFO] signed in\n");
        assert_eq!(store_failure(&later), None);
        assert_eq!(store_failure("nothing here"), None);
        let no_code = "[z][WARN] sign-in failed: Internal error: credential store: locked\n";
        assert_eq!(store_failure(no_code), Some(0));
    }

    #[test]
    fn a_mod_goes_to_the_app_only_through_its_own_install_link() {
        assert_eq!(
            crate::vicemods_feed::install_link("vicemods", "heavy-weight").as_deref(),
            Some("vicemods://install/vicemods/heavy-weight")
        );
        assert_eq!(crate::vicemods_feed::install_link("a/b", "c"), None);
        assert_eq!(crate::vicemods_feed::install_link("a", "c?x=1"), None);
        assert_eq!(crate::vicemods_feed::install_link("", "c"), None);
        let answer = install_mod("vicemods", "heavy-weight", Path::new("unused"), || {});
        if cfg!(windows) {
            assert_eq!(answer, Ok(ModHandoff::Missing));
        } else {
            assert_eq!(answer, Err("windows".to_owned()));
        }
        assert_eq!(
            install_mod("../x", "y", Path::new("unused"), || {}),
            Err("vm6:link".to_owned())
        );
    }

    #[test]
    fn the_row_says_where_the_player_stands() {
        use crate::vicemods_bridge::Step;
        let v = view(false, Vec::new(), None, || {});
        assert_eq!(v.available, cfg!(windows));
        assert!(!v.installed);
        assert_eq!(v.install, Install::Idle);
        assert_eq!(v.state, Step::Missing);
        assert!(v.builds.is_empty());
        assert_eq!((v.sign_in_store_error, v.vault), (None, None));
    }
}
