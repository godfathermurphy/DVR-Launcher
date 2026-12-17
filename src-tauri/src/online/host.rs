use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PROGRAM: &str = "sixm-server.exe";
const SUMS: &str = "SHA256SUMS.txt";
const MAX_PROGRAM: u64 = 256 << 20;
const MAX_PLAYERS_SHOWN: usize = 64;
const KEPT_LINES: usize = 40;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    #[default]
    Off,
    Fetching,
    Starting,
    Running,
    Stopped,
    Failed,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct ServerState {
    pub phase: Phase,
    pub generation: u64,
    pub fingerprint: String,
    pub code: String,
    pub port: u16,
    pub players: Vec<String>,
    pub build: String,
    pub error: String,
    pub done: u64,
    pub total: u64,
    pub lines: Vec<String>,
}

struct Running {
    generation: u64,
    pid: u32,
    stdin: Option<ChildStdin>,
}

static STATE: Mutex<ServerState> = Mutex::new(ServerState {
    phase: Phase::Off,
    generation: 0,
    fingerprint: String::new(),
    code: String::new(),
    port: 0,
    players: Vec::new(),
    build: String::new(),
    error: String::new(),
    done: 0,
    total: 0,
    lines: Vec::new(),
});
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

#[derive(Default, Serialize, Deserialize)]
struct Kept {
    tag: String,
    sha256: String,
}

pub(crate) fn dir() -> PathBuf {
    super::store().join("sixm-server")
}

pub(crate) fn state() -> ServerState {
    STATE.lock().unwrap().clone()
}

fn update(generation: u64, f: impl FnOnce(&mut ServerState)) -> bool {
    let mut s = STATE.lock().unwrap();
    if s.generation != generation {
        return false;
    }
    f(&mut s);
    true
}

pub(crate) type Changed = Arc<dyn Fn() + Send + Sync>;

pub(crate) fn start(protocol: String, name: String, changed: Changed) -> u64 {
    stop();
    let generation = {
        let mut s = STATE.lock().unwrap();
        let generation = s.generation + 1;
        *s = ServerState {
            phase: Phase::Fetching,
            generation,
            ..ServerState::default()
        };
        generation
    };
    changed();
    std::thread::spawn(move || {
        let result = ensure_program(&protocol, generation, &changed)
            .and_then(|(exe, tag)| run(&exe, &tag, &name, generation, &changed));
        if let Err(error) = result {
            update(generation, |s| {
                s.phase = Phase::Failed;
                s.error = error;
            });
        }
        changed();
    });
    generation
}

pub(crate) fn stop() {
    let running = RUNNING.lock().unwrap().take();
    if let Some(r) = running {
        drop(r.stdin);
        crate::platform::stop_program(r.pid);
        update(r.generation, |s| {
            s.phase = Phase::Stopped;
            s.players.clear();
        });
    }
    crate::platform::stop_programs_under(&dir());
}

pub(crate) fn send(line: &str) -> bool {
    let mut running = RUNNING.lock().unwrap();
    let Some(stdin) = running.as_mut().and_then(|r| r.stdin.as_mut()) else {
        return false;
    };
    stdin
        .write_all(format!("{line}\n").as_bytes())
        .and_then(|()| stdin.flush())
        .is_ok()
}

fn kept_path() -> PathBuf {
    dir().join("dvr-server.json")
}

fn read_kept() -> Kept {
    super::read_capped(&kept_path(), 64 * 1024)
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub(crate) fn protocol_of_tag(tag: &str) -> &str {
    tag.split('.').next().unwrap_or("")
}

fn ensure_program(
    protocol: &str,
    generation: u64,
    changed: &Changed,
) -> Result<(PathBuf, String), String> {
    if !cfg!(windows) {
        return Err("windows".into());
    }
    let dir = dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let exe = dir.join(PROGRAM);
    let kept = read_kept();
    let have = (exe.is_file() && protocol_of_tag(&kept.tag) == protocol).then(|| kept.tag.clone());
    let recipe = crate::dvr_mod_recipes::recipe("sixm").ok_or("catalog")?;
    let host = crate::dvr_mod_recipes::host_of(&recipe.repo).ok_or("catalog")?;
    let release = match crate::dvr_mod_install::latest(&host) {
        Ok(release) => release,
        Err(error) => return have.map(|tag| (exe, tag)).ok_or(error),
    };
    if protocol_of_tag(&release.tag_name) != protocol {
        return have
            .map(|tag| (exe.clone(), tag))
            .ok_or_else(|| "server_protocol".to_string());
    }
    if have.as_deref() == Some(release.tag_name.as_str())
        && crate::found_update::sha256_of(&exe).ok().as_deref() == Some(kept.sha256.as_str())
    {
        return Ok((exe, release.tag_name));
    }
    let asset = release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(PROGRAM))
        .ok_or("no_server_file")?;
    let want = crate::dvr_mod_install::expected_sha(&host, &release, asset, Some(SUMS))
        .ok_or("no_checksum")?;
    let part = dir.join("sixm-server.download");
    let urls = crate::dvr_mod_install::sources(&host, asset);
    let progress = |done: u64, total: Option<u64>| {
        let changed_now = update(generation, |s| {
            s.done = done;
            s.total = total.unwrap_or(asset.size);
        });
        if changed_now && done % (4 << 20) < (1 << 20) {
            changed();
        }
    };
    let got = crate::dvr_mod_install::download_first(&urls, &part, MAX_PROGRAM, &progress)?;
    if !crate::download::sha_matches(&want, &got) {
        let _ = std::fs::remove_file(&part);
        return Err("checksum".into());
    }
    std::fs::rename(&part, &exe).map_err(|e| {
        let _ = std::fs::remove_file(&part);
        e.to_string()
    })?;
    let text = serde_json::to_vec(&Kept {
        tag: release.tag_name.clone(),
        sha256: got,
    })
    .map_err(|e| e.to_string())?;
    super::write_atomic(&kept_path(), &text).map_err(|e| e.to_string())?;
    Ok((exe, release.tag_name))
}

fn hidden(command: &mut Command, dir: &Path) {
    command.current_dir(dir);
    crate::platform::configure_background_command(command);
}

fn run(
    exe: &Path,
    tag: &str,
    name: &str,
    generation: u64,
    changed: &Changed,
) -> Result<(), String> {
    let dir = dir();
    crate::platform::stop_programs_under(&dir);
    update(generation, |s| {
        s.phase = Phase::Starting;
        s.build = tag.to_owned();
    });
    changed();
    let mut init = Command::new(exe);
    init.arg("init")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hidden(&mut init, &dir);
    let mut child = init.spawn().map_err(|e| e.to_string())?;
    let until = std::time::Instant::now() + Duration::from_secs(60);
    loop {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            break;
        }
        if std::time::Instant::now() > until {
            let _ = child.kill();
            return Err("init_timeout".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let mut server = Command::new(exe);
    server
        .args(server_args(name))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    hidden(&mut server, &dir);
    let mut child = server.spawn().map_err(|e| e.to_string())?;
    tie_to_dvr(&child);
    let pid = child.id();
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    {
        let mut running = RUNNING.lock().unwrap();
        if STATE.lock().unwrap().generation != generation {
            let _ = child.kill();
            return Ok(());
        }
        *running = Some(Running {
            generation,
            pid,
            stdin: child.stdin.take(),
        });
    }
    for pipe in [
        stdout.map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        stderr.map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let changed = changed.clone();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(pipe).lines().map_while(Result::ok) {
                let asked = on_line(generation, &line);
                if asked {
                    send("invite");
                }
                changed();
            }
        });
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(5));
        let alive = RUNNING
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|r| r.generation == generation);
        if !alive {
            break;
        }
        if STATE.lock().unwrap().phase == Phase::Running {
            send("players --json");
        }
    });
    let status = child.wait().map_err(|e| e.to_string())?;
    let mine = {
        let mut running = RUNNING.lock().unwrap();
        let mine = running.as_ref().is_some_and(|r| r.generation == generation);
        if mine {
            *running = None;
        }
        mine
    };
    update(generation, |s| {
        s.players.clear();
        if mine && !status.success() && s.phase != Phase::Stopped {
            s.phase = Phase::Failed;
            if s.error.is_empty() {
                s.error = "exited".into();
            }
        } else {
            s.phase = Phase::Stopped;
        }
    });
    Ok(())
}

pub(crate) fn server_args(name: &str) -> Vec<String> {
    let name = super::invite::host_name(name);
    let name = if name.is_empty() {
        "DVR session".to_owned()
    } else {
        name
    };
    vec!["--who".into(), "private".into(), "--name".into(), name]
}

pub(crate) fn read_line(state: &mut ServerState, line: &str) -> bool {
    let line = line.trim_end();
    if !line.is_empty() {
        state.lines.push(line.chars().take(300).collect());
        if state.lines.len() > KEPT_LINES {
            state.lines.remove(0);
        }
    }
    let mut ask_invite = false;
    if let Some(at) = line.find("certificate sha256 ") {
        let fp: String = line[at + "certificate sha256 ".len()..]
            .chars()
            .take(64)
            .collect::<String>()
            .to_ascii_lowercase();
        if super::invite::fingerprint_ok(&fp) {
            state.fingerprint = fp;
            state.phase = Phase::Running;
            ask_invite = state.code.is_empty();
        }
        if let Some(on) = line.find("sixm-server on ") {
            let addr = line[on + "sixm-server on ".len()..]
                .split_whitespace()
                .next()
                .unwrap_or("");
            if let Some(port) = addr.rsplit_once(':').and_then(|(_, p)| p.parse().ok()) {
                state.port = port;
            }
        }
    }
    if let Some(at) = line.find("connect sixm-") {
        let word = line[at + "connect ".len()..]
            .split_whitespace()
            .next()
            .unwrap_or("");
        if let Some(code) = super::invite::sixm_code(word) {
            state.code = code;
        }
    }
    if let Some(at) = line.find("{\"sixm_status\"") {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&line[at..]) {
            state.players = value["players"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| p["name"].as_str())
                .map(super::invite::host_name)
                .filter(|n| !n.is_empty())
                .take(MAX_PLAYERS_SHOWN)
                .collect();
        }
    }
    ask_invite
}

fn on_line(generation: u64, line: &str) -> bool {
    let mut asked = false;
    update(generation, |s| asked = read_line(s, line));
    asked
}

#[cfg(windows)]
fn tie_to_dvr(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    static JOB: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return 0;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let set = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION as *const core::ffi::c_void,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if set == 0 {
            return 0;
        }
        job as usize
    });
    if job != 0 {
        unsafe {
            AssignProcessToJobObject(job as _, child.as_raw_handle() as _);
        }
    }
}

#[cfg(not(windows))]
fn tie_to_dvr(_: &std::process::Child) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_servers_own_lines_give_its_pin_code_port_and_players() {
        let mut s = ServerState::default();
        assert!(!read_line(&mut s, "12:00:00 settings from server.toml"));
        let fp = "AB".repeat(32);
        let started =
            format!("12:00:01 sixm-server on 0.0.0.0:30121 (UDP/QUIC); certificate sha256 {fp}");
        assert!(read_line(&mut s, &started));
        assert_eq!(s.fingerprint, "ab".repeat(32));
        assert_eq!(s.port, 30121);
        assert_eq!(s.phase, Phase::Running);
        read_line(
            &mut s,
            "12:00:02 send friends this; they type it into the F9 console in the game:",
        );
        read_line(&mut s, "    connect sixm-0a1b-2c3d-4e5f");
        assert_eq!(s.code, "sixm-0a1b-2c3d-4e5f");
        assert!(!read_line(&mut s, &started), "the code is asked for once");
        read_line(
            &mut s,
            r#"12:00:09 {"sixm_status":1,"players":[{"id":1,"name":"Pilot","key":"ab12"},{"id":2,"name":"<b>x</b>","key":"cd"}]}"#,
        );
        assert_eq!(s.players, ["Pilot", "bxb"]);
        read_line(&mut s, "    connect sixm-zzzz-zzzz-zzzu");
        assert_eq!(s.code, "sixm-0a1b-2c3d-4e5f");
        for n in 0..100 {
            read_line(&mut s, &format!("line {n}"));
        }
        assert_eq!(s.lines.len(), KEPT_LINES);
    }

    #[test]
    fn the_server_starts_private_under_a_plain_name() {
        assert_eq!(
            server_args("Abu \"Fahad\" & co"),
            ["--who", "private", "--name", "Abu Fahad co"]
        );
        assert_eq!(
            server_args("<>"),
            ["--who", "private", "--name", "DVR session"]
        );
        assert_eq!(protocol_of_tag("p11.199"), "p11");
    }
}
