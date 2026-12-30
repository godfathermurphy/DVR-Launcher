use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
mod closing;
#[cfg(windows)]
mod d3d12;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod windows_bar;

#[cfg(windows)]
pub(crate) use windows::is_reparse_point;

#[cfg(windows)]
pub(crate) use windows_bar::{
    hide_bar, in_front, is_front, keep_unfocused, show_bar, tree_in_front, Hotkey,
};

#[cfg(not(windows))]
pub(crate) fn in_front(_pid: u32, _ours: isize) -> bool {
    false
}

#[cfg(not(windows))]
pub(crate) fn is_front(_hwnd: isize) -> bool {
    false
}

#[cfg(not(windows))]
pub(crate) fn tree_in_front(_pid: u32) -> bool {
    false
}

#[cfg(not(windows))]
pub(crate) fn keep_unfocused(_hwnd: isize) {}

#[cfg(not(windows))]
pub(crate) fn show_bar(_hwnd: isize, _place: (i32, i32, i32, i32)) {}

#[cfg(not(windows))]
pub(crate) fn hide_bar(_hwnd: isize) {}

#[cfg(not(windows))]
pub(crate) struct Hotkey;

#[cfg(not(windows))]
impl Hotkey {
    pub(crate) fn ctrl_shift(_key: char) -> Option<Self> {
        None
    }

    pub(crate) fn combo(
        _id: i32,
        _ctrl: bool,
        _alt: bool,
        _shift: bool,
        _key: u16,
    ) -> Option<Self> {
        None
    }

    pub(crate) fn pressed(&self, wait: std::time::Duration) -> bool {
        std::thread::sleep(wait);
        false
    }
}

#[cfg(not(windows))]
pub(crate) fn is_reparse_point(_: &std::fs::Metadata) -> bool {
    false
}

pub(crate) trait IpcStream: std::io::Read + std::io::Write + Send {}

impl<T: std::io::Read + std::io::Write + Send> IpcStream for T {}

pub(crate) fn discord_ipc(index: u8, wait: std::time::Duration) -> Option<Box<dyn IpcStream>> {
    #[cfg(windows)]
    {
        windows::discord_pipe(index, wait).map(|pipe| Box::new(pipe) as Box<dyn IpcStream>)
    }
    #[cfg(unix)]
    {
        use std::os::unix::net::UnixStream;
        let name = format!("discord-ipc-{index}");
        discord_ipc_dirs(std::env::var_os)
            .into_iter()
            .find_map(|dir| {
                let stream = UnixStream::connect(dir.join(&name)).ok()?;
                stream.set_read_timeout(Some(wait)).ok()?;
                stream.set_write_timeout(Some(wait)).ok()?;
                Some(Box::new(stream) as Box<dyn IpcStream>)
            })
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = (index, wait);
        None
    }
}

#[cfg_attr(windows, allow(dead_code))]
fn discord_ipc_dirs(env: impl Fn(&'static str) -> Option<std::ffi::OsString>) -> Vec<PathBuf> {
    let mut bases: Vec<PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .into_iter()
        .filter_map(&env)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .collect();
    bases.push(PathBuf::from("/tmp"));
    let mut dirs = Vec::new();
    for base in bases {
        for dir in [
            base.clone(),
            base.join("app").join("com.discordapp.Discord"),
            base.join("snap.discord"),
        ] {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
    }
    dirs
}

pub(crate) fn configure_background_command(c: &mut Command) {
    #[cfg(windows)]
    windows::hide_window(c);
    #[cfg(not(windows))]
    let _ = c;
}

pub(crate) fn tool_dirs() -> Vec<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        macos::tool_dirs()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

pub(crate) fn with_tool_dirs(existing: Option<std::ffi::OsString>) -> Option<std::ffi::OsString> {
    let mut dirs = tool_dirs();
    if let Some(path) = existing.as_ref() {
        dirs.extend(std::env::split_paths(path).filter(|d| !d.as_os_str().is_empty()));
    }
    if dirs.is_empty() {
        return existing;
    }
    dirs.dedup();
    std::env::join_paths(dirs).ok().or(existing)
}

pub(crate) fn init_environment() {
    #[cfg(target_os = "macos")]
    {
        let current = std::env::var_os("PATH");
        if let Some(path) = macos::resolved_path(current.clone()) {
            std::env::set_var("PATH", path);
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::keep_child_programs_out_of_the_appimage();
        linux::avoid_blank_webview();
    }
}

pub(crate) fn attach_console() {
    #[cfg(windows)]
    windows::attach_console();
}

pub(crate) fn open_url(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::open_url(url).map_err(|error| msg!("Could not open the link: {error}"))
    }
    #[cfg(target_os = "macos")]
    {
        macos::open_url(url)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|error| msg!("Could not open the link: {error}"))
    }
}

pub(crate) fn registry_string(machine: bool, key: &str, value: Option<&str>) -> Option<String> {
    #[cfg(windows)]
    {
        windows::registry_string(machine, key, value)
    }
    #[cfg(not(windows))]
    {
        let _ = (machine, key, value);
        None
    }
}

pub(crate) fn system_tool(name: &str) -> PathBuf {
    let system = crate::dvr_runtimes::system32();
    let windows = system.parent().map(Path::to_path_buf).unwrap_or_default();
    [system, windows]
        .into_iter()
        .map(|dir| dir.join(name))
        .find(|path| path.is_absolute() && path.is_file())
        .unwrap_or_else(|| PathBuf::from(name))
}

pub(crate) fn on_path(name: &str) -> Command {
    if !cfg!(windows) || Path::new(name).components().count() != 1 {
        return Command::new(name);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let file = exe_name(name);
    let there = |dir: PathBuf| std::fs::symlink_metadata(dir.join(&file)).is_ok();
    if !std::env::split_paths(&path).any(there) {
        return Command::new(crate::dvr_runtimes::system32().join(file));
    }
    let mut c = Command::new(name);
    c.env("PATH", path);
    c
}

#[cfg(all(test, windows))]
#[test]
fn windows_own_tools_are_never_taken_from_beside_the_launcher() {
    for tool in [
        "cmd.exe",
        "reg.exe",
        "tasklist.exe",
        "taskkill.exe",
        "msiexec.exe",
        "explorer.exe",
        r"WindowsPowerShell\v1.0\powershell.exe",
    ] {
        let path = system_tool(tool);
        assert!(path.is_absolute() && path.is_file(), "{tool}");
        assert!(path.ends_with(tool), "{tool}");
    }
    assert_eq!(
        system_tool("no-such-tool.exe"),
        Path::new("no-such-tool.exe")
    );
    let found = on_path("cmd");
    assert_eq!(found.get_program(), "cmd");
    assert!(found.get_envs().any(|(name, _)| name == "PATH"));
    let missing = on_path("no-such-tool");
    assert!(Path::new(missing.get_program()).is_absolute());
}

pub(crate) fn open_folder(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new(system_tool("explorer.exe"))
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| msg!("Could not open {path}: {error}", path = path.display()))
    }
    #[cfg(target_os = "macos")]
    {
        macos::open_folder(path)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| msg!("Could not open {path}: {error}", path = path.display()))
    }
}

pub(crate) fn create_dir_link(target: &Path, link: &Path) -> Result<(), String> {
    if link.exists() || is_dir_link(link) {
        return Err(format!("{} is already there", link.display()));
    }
    if let Some(parent) = link.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    #[cfg(windows)]
    {
        windows::create_junction(target, link)
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link).map_err(|error| error.to_string())
    }
}

pub(crate) fn is_dir_link(path: &Path) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    {
        meta.file_type().is_symlink() || is_reparse_point(&meta)
    }
    #[cfg(not(windows))]
    {
        meta.file_type().is_symlink()
    }
}

pub(crate) fn remove_dir_link(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        std::fs::remove_dir(path)
    }
    #[cfg(not(windows))]
    {
        std::fs::remove_file(path)
    }
}

pub(crate) fn reveal(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        macos::reveal(path)
    }
    #[cfg(windows)]
    {
        if path.is_dir() {
            open_folder(path)
        } else {
            Command::new(system_tool("explorer.exe"))
                .arg(format!("/select,{}", path.display()))
                .spawn()
                .map(|_| ())
                .map_err(|error| msg!("Could not show {path}: {error}", path = path.display()))
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        match path.parent().filter(|_| !path.is_dir()) {
            Some(parent) => open_folder(parent),
            None => open_folder(path),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CommitCharge {
    pub limit_gb: f64,
    pub used_gb: f64,
}

pub(crate) fn boost_program(pid: u32) {
    #[cfg(windows)]
    windows::boost_program(pid);
    #[cfg(not(windows))]
    let _ = pid;
}

pub(crate) fn lift_idle_workers(parent: u32) -> usize {
    #[cfg(windows)]
    return windows::lift_idle_workers(parent);
    #[cfg(not(windows))]
    {
        let _ = parent;
        0
    }
}

#[cfg(any(windows, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayKind {
    Leave,
    Background,
}

#[cfg(any(windows, test))]
const LEAVE_NAMES: &[&str] = &[
    "audiodg",
    "fl",
    "fl64",
    "flstudio",
    "obs32",
    "obs64",
    "explorer",
    "dwm",
    "csrss",
    "winlogon",
    "fontdrvhost",
    "sihost",
    "ctfmon",
    "textinputhost",
    "startmenuexperiencehost",
    "shellexperiencehost",
    "searchhost",
    "runtimebroker",
    "applicationframehost",
    "systemsettings",
    "taskmgr",
    "conhost",
    "openconsole",
    "dllhost",
    "lockapp",
    "securityhealthsystray",
    "nvcontainer",
    "nvdisplay.container",
    "amdrsserv",
    "rtss",
    "presentmon",
    "steam",
    "xboxservice",
    "gamebarftserver",
    "gamebar",
    "dsx",
    "hidhide",
    "rewasd",
    "rewasdengine",
    "x360ce",
    "joytokey",
    "lghub",
    "lghub_agent",
    "lghub_system_tray",
    "icue",
    "parsecd",
    "sunshine",
    "vlc",
    "foobar2000",
    "musicbee",
    "aimp",
];
#[cfg(any(windows, test))]
const LEAVE_WORDS: &[&str] = &[
    "audio",
    "asio",
    "sound",
    "equalizer",
    "voicemeeter",
    "vb-audio",
    "fl studio",
    "goxlr",
    "wavelink",
    "wave link",
    "sonar",
    "nahimic",
    "dolby",
    "realtek",
    "creative",
    "discord",
    "lightcord",
    "vesktop",
    "teamspeak",
    "ts3client",
    "mumble",
    "zoom",
    "teams",
    "skype",
    "whatsapp",
    "telegram",
    "guilded",
    "signal",
    "viber",
    "slack",
    "obs studio",
    "streamlabs",
    "xsplit",
    "medal",
    "outplayed",
    "bandicam",
    "shadowplay",
    "nvidia share",
    "nvidia overlay",
    "nvidia app",
    "radeon",
    "twitch",
    "elgato",
    "spotify",
    "apple music",
    "itunes",
    "deezer",
    "tidal",
    "winamp",
    "media player",
    "potplayer",
    "mpc-hc",
    "steam",
    "gameinput",
    "controller",
    "gamepad",
    "dualsense",
    "dualshock",
    "ds4windows",
    "dualsensex",
    "8bitdo",
    "g hub",
    "razer",
    "steelseries",
    "armoury",
    "wooting",
    "rivatuner",
    "afterburner",
    "frameview",
    "parsec",
    "moonlight",
];

#[cfg(any(windows, test))]
pub(crate) fn play_kind(name: &str, about: &str) -> PlayKind {
    let name = name.trim().to_ascii_lowercase();
    let about = about.trim().to_lowercase();
    let says = |words: &[&str]| words.iter().any(|w| name.contains(w) || about.contains(w));
    if LEAVE_NAMES.contains(&name.as_str()) || says(LEAVE_WORDS) {
        PlayKind::Leave
    } else {
        PlayKind::Background
    }
}

pub(crate) fn play_mode(
    game: u32,
    alive: impl Fn() -> bool + Send + 'static,
    log: impl Fn(String) + Send + 'static,
) {
    #[cfg(windows)]
    windows::play_mode(game, alive, log);
    #[cfg(not(windows))]
    let _ = (game, alive, log);
}

pub(crate) struct Awake {
    #[cfg(windows)]
    _held: windows::Awake,
}

pub(crate) fn keep_awake() -> Awake {
    Awake {
        #[cfg(windows)]
        _held: windows::keep_awake(),
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn family_of(root: u32, parents: &[(u32, u32)]) -> std::collections::HashSet<u32> {
    let mut family = std::collections::HashSet::from([root]);
    loop {
        let before = family.len();
        for &(pid, parent) in parents {
            if pid != parent && family.contains(&parent) {
                family.insert(pid);
            }
        }
        if family.len() == before {
            return family;
        }
    }
}

#[test]
fn the_launchers_own_windows_are_part_of_its_family() {
    let parents = [
        (10, 1),
        (20, 10),
        (21, 20),
        (22, 20),
        (30, 1),
        (31, 30),
        (40, 40),
    ];
    let family = family_of(10, &parents);
    assert_eq!(family, std::collections::HashSet::from([10, 20, 21, 22]));
    assert_eq!(
        family_of(40, &parents),
        std::collections::HashSet::from([40])
    );
}

pub(crate) fn trim_other_programs() -> usize {
    #[cfg(windows)]
    {
        windows::trim_other_programs()
    }
    #[cfg(not(windows))]
    {
        0
    }
}

pub(crate) fn processor_records() -> Vec<u8> {
    #[cfg(windows)]
    {
        windows::processor_records()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub(crate) fn trim_quiet_programs() -> usize {
    #[cfg(windows)]
    {
        windows::trim_quiet_programs()
    }
    #[cfg(not(windows))]
    {
        0
    }
}

pub(crate) fn on_hdd(path: &Path) -> bool {
    #[cfg(windows)]
    {
        windows::on_hdd(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        false
    }
}

pub(crate) fn physical_memory() -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        windows::physical_memory()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub(crate) fn commit_charge() -> Option<CommitCharge> {
    #[cfg(windows)]
    {
        windows::commit_charge()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub(crate) struct GraphicsFeatures {
    pub mesh_shaders: Option<bool>,
    pub upload_heaps: Option<bool>,
    pub shader_model: Option<String>,
    pub windows_build: Option<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Card {
    pub name: String,
    pub vendor_id: u32,
    pub memory: u64,
}

pub(crate) fn is_gui_program(path: &Path) -> bool {
    use std::io::Read;
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    let mut head = Vec::new();
    if file.take(4096).read_to_end(&mut head).is_err() {
        return false;
    }
    gui_subsystem(&head)
}

fn gui_subsystem(head: &[u8]) -> bool {
    let Some(at) = head
        .get(0x3c..0x40)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    else {
        return false;
    };
    if head.get(at..at + 4) != Some(b"PE\0\0".as_slice()) {
        return false;
    }
    let subsystem = at + 24 + 68;
    head.get(subsystem..subsystem + 2)
        .is_some_and(|b| u16::from_le_bytes([b[0], b[1]]) == 2)
}

#[cfg(test)]
#[test]
fn windowed_programs_are_told_apart_from_console_runtimes() {
    let pe = |subsystem: u16| {
        let mut head = vec![0u8; 512];
        head[0] = b'M';
        head[1] = b'Z';
        head[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        head[0x80..0x84].copy_from_slice(b"PE\0\0");
        head[0x80 + 24 + 68..0x80 + 24 + 70].copy_from_slice(&subsystem.to_le_bytes());
        head
    };
    assert!(gui_subsystem(&pe(2)));
    assert!(!gui_subsystem(&pe(3)));
    assert!(!gui_subsystem(b"MZ not a program"));
    assert!(!gui_subsystem(&[]));
}

pub(crate) fn display_names() -> Vec<String> {
    #[cfg(windows)]
    {
        windows::display_names()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub(crate) fn hdr_on() -> Option<bool> {
    #[cfg(windows)]
    {
        d3d12::hdr_on()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(windows)]
pub(crate) fn file_signer(path: &std::path::Path) -> Result<String, String> {
    windows::file_signer(path)
}

#[cfg(windows)]
pub(crate) fn hardware_report(cards: &[String]) -> serde_json::Value {
    windows::hardware_report(cards)
}

pub(crate) fn cards() -> Vec<Card> {
    #[cfg(windows)]
    {
        d3d12::cards()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub(crate) fn graphics_features() -> GraphicsFeatures {
    #[cfg(windows)]
    {
        d3d12::graphics_features()
    }
    #[cfg(not(windows))]
    {
        GraphicsFeatures::default()
    }
}

pub(crate) fn primary_screen() -> Option<(u32, u32)> {
    #[cfg(windows)]
    {
        windows::primary_screen()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub(crate) fn exit_signal(status: &std::process::ExitStatus) -> Option<i32> {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.signal()
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        None
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProcessPeak {
    pub ram_bytes: Option<u64>,
    pub vram_bytes: Option<u64>,
}

impl ProcessPeak {
    pub(crate) fn merge(&mut self, other: ProcessPeak) {
        let max = |a: Option<u64>, b: Option<u64>| match (a, b) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        self.ram_bytes = max(self.ram_bytes, other.ram_bytes);
        self.vram_bytes = max(self.vram_bytes, other.vram_bytes);
    }
}

pub(crate) struct ProcessProbe {
    #[cfg(windows)]
    inner: windows::ProcessProbe,
    #[cfg(all(unix, not(target_os = "macos")))]
    pid: u32,
    peak: ProcessPeak,
}

impl ProcessProbe {
    pub(crate) fn new(pid: u32) -> Self {
        #[cfg(target_os = "macos")]
        let _ = pid;
        Self {
            #[cfg(windows)]
            inner: windows::ProcessProbe::new(pid),
            #[cfg(all(unix, not(target_os = "macos")))]
            pid,
            peak: ProcessPeak::default(),
        }
    }

    pub(crate) fn sample(&mut self) {
        #[cfg(windows)]
        let now = self.inner.sample();
        #[cfg(all(unix, not(target_os = "macos")))]
        let now = linux::sample_process(self.pid);
        #[cfg(target_os = "macos")]
        let now = ProcessPeak::default();
        self.peak.merge(now);
    }

    pub(crate) fn peak(&self) -> ProcessPeak {
        self.peak
    }
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn process_tree(root: u32, processes: &[(u32, u32)]) -> Vec<u32> {
    let mut tree = vec![root];
    let mut i = 0;
    while i < tree.len() {
        let parent = tree[i];
        for (pid, ppid) in processes {
            if *ppid == parent && *pid != parent && !tree.contains(pid) {
                tree.push(*pid);
            }
        }
        i += 1;
    }
    tree
}

#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
pub(crate) fn vm_hwm_bytes(status: &str) -> Option<u64> {
    let line = status.lines().find(|l| l.starts_with("VmHWM:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

#[cfg_attr(not(all(unix, not(target_os = "macos"))), allow(dead_code))]
pub(crate) fn stat_parent(stat: &str) -> Option<u32> {
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(1)?.parse().ok()
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn gpu_memory_of(pids: &[u32], instances: &[(String, u64)]) -> Option<u64> {
    let mut found = false;
    let mut total = 0u64;
    for (name, bytes) in instances {
        let pid = name
            .strip_prefix("pid_")
            .and_then(|rest| rest.split('_').next())
            .and_then(|pid| pid.parse::<u32>().ok());
        if pid.is_some_and(|pid| pids.contains(&pid)) {
            found = true;
            total = total.saturating_add(*bytes);
        }
    }
    found.then_some(total)
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn commit_from_pages(
    limit_pages: usize,
    used_pages: usize,
    page_bytes: usize,
) -> Option<CommitCharge> {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    if limit_pages == 0 || page_bytes == 0 {
        return None;
    }
    let gb = |pages: usize| (pages as f64 * page_bytes as f64 / GIB * 10.0).round() / 10.0;
    Some(CommitCharge {
        limit_gb: gb(limit_pages),
        used_gb: gb(used_pages),
    })
}

pub(crate) fn free_bytes(dir: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        windows::free_bytes(dir)
    }
    #[cfg(target_os = "macos")]
    {
        macos::free_bytes(dir)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = dir;
        None
    }
}

pub(crate) fn drives() -> Vec<crate::places::Drive> {
    #[cfg(windows)]
    {
        windows::drives()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub(crate) fn run_setup(program: &Path, arguments: &str) -> Result<i32, crate::elevation::NotRun> {
    #[cfg(windows)]
    {
        windows::run_setup(program, arguments)
    }
    #[cfg(not(windows))]
    {
        let _ = (program, arguments);
        Err(crate::elevation::NotRun::Failed(
            "A Windows setup runs on Windows only.".into(),
        ))
    }
}

pub(crate) fn run_as_administrator(
    program: &Path,
    arguments: &str,
) -> Result<i32, crate::elevation::NotRun> {
    #[cfg(windows)]
    {
        windows::run_as_administrator(program, arguments)
    }
    #[cfg(not(windows))]
    {
        let _ = (program, arguments);
        Err(crate::elevation::NotRun::Failed(
            "Starting a program as administrator is for Windows only.".into(),
        ))
    }
}

pub(crate) fn needs_elevation(error: &std::io::Error) -> bool {
    cfg!(windows) && error.raw_os_error() == Some(740)
}

pub(crate) fn run_elevated(
    c: &Command,
    started: impl FnOnce(u32),
) -> Result<std::process::ExitStatus, crate::elevation::NotRun> {
    #[cfg(windows)]
    {
        windows::run_elevated(c, started)
    }
    #[cfg(not(windows))]
    {
        let _ = (c, started);
        Err(crate::elevation::NotRun::Failed(
            "Starting a program as administrator is for Windows only.".into(),
        ))
    }
}

pub(crate) fn registry_dword(machine: bool, key: &str, value: &str) -> Option<u32> {
    #[cfg(windows)]
    {
        windows::registry_dword(machine, key, value)
    }
    #[cfg(not(windows))]
    {
        let _ = (machine, key, value);
        None
    }
}

pub(crate) fn zone_identifier(path: &Path) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        windows::zone_identifier(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

pub(crate) fn stop_programs_under(dir: &Path) {
    #[cfg(windows)]
    {
        windows::stop_programs_under(dir);
    }
    #[cfg(target_os = "macos")]
    {
        macos::stop_programs_under(dir);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::stop_programs_under(dir);
    }
}

pub(crate) fn git_system_certificates() -> &'static [&'static str] {
    #[cfg(windows)]
    {
        &windows::GIT_SYSTEM_CERTIFICATES
    }
    #[cfg(not(windows))]
    {
        &[]
    }
}

pub(crate) fn own_process_group(c: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    #[cfg(windows)]
    windows::hide_window(c);
}

pub(crate) struct Family {
    #[cfg(windows)]
    job: Option<windows::KillJob>,
}

impl Family {
    pub(crate) fn of(child: &std::process::Child) -> Family {
        #[cfg(not(windows))]
        let _ = child;
        Family {
            #[cfg(windows)]
            job: windows::KillJob::of(child),
        }
    }

    pub(crate) fn alive(&self) -> bool {
        #[cfg(windows)]
        return self.job.as_ref().is_some_and(windows::KillJob::alive);
        #[cfg(not(windows))]
        false
    }

    pub(crate) fn end(&self, child: &mut std::process::Child) {
        #[cfg(windows)]
        if let Some(job) = &self.job {
            job.end();
            return;
        }
        let _ = child.kill();
    }
}

pub(crate) fn stop_tree(pid: u32) {
    #[cfg(windows)]
    {
        let mut c = Command::new(system_tool("taskkill.exe"));
        c.args(["/PID", &pid.to_string(), "/T", "/F"]);
        windows::hide_window(&mut c);
        let _ = c.spawn();
    }
    #[cfg(unix)]
    {
        let group = format!("-{pid}");
        let _ = Command::new("kill").args(["-TERM", "--", &group]).status();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let _ = Command::new("kill").args(["-KILL", "--", &group]).status();
        });
    }
}

pub(crate) fn running_of(programs: &[String]) -> Option<String> {
    #[cfg(windows)]
    {
        windows::running_of(programs)
    }
    #[cfg(not(windows))]
    {
        let _ = programs;
        None
    }
}

pub(crate) fn programs_running_under(dir: &Path) -> bool {
    #[cfg(windows)]
    {
        windows::programs_running_under(dir)
    }
    #[cfg(target_os = "macos")]
    {
        macos::programs_running_under(dir)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::programs_running_under(dir)
    }
}

pub(crate) fn stop_program(pid: u32) {
    #[cfg(windows)]
    {
        closing::stop_program(pid);
    }
    #[cfg(target_os = "macos")]
    {
        macos::stop_program(pid);
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::stop_program(pid);
    }
}

pub(crate) fn native_game_of(root: u32, shown: &dyn Fn(u32) -> bool) -> Option<u32> {
    #[cfg(windows)]
    {
        closing::native_game_of(root, shown)
    }
    #[cfg(not(windows))]
    {
        let _ = (root, shown);
        None
    }
}

pub(crate) fn end_program(pid: u32) {
    #[cfg(windows)]
    {
        closing::end_program(pid);
    }
    #[cfg(not(windows))]
    {
        stop_program(pid);
    }
}

pub(crate) struct Playing {
    #[cfg(windows)]
    group: closing::Playing,
}

impl Playing {
    pub(crate) fn of(child: &std::process::Child) -> Playing {
        #[cfg(not(windows))]
        let _ = child;
        Playing {
            #[cfg(windows)]
            group: closing::Playing::of(child),
        }
    }

    pub(crate) fn wait(
        &self,
        child: &mut std::process::Child,
    ) -> std::io::Result<std::process::ExitStatus> {
        #[cfg(windows)]
        {
            self.group.wait(child)
        }
        #[cfg(not(windows))]
        {
            child.wait()
        }
    }

    pub(crate) fn heir(&self) -> Option<u32> {
        #[cfg(windows)]
        {
            self.group.heir()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }

    pub(crate) fn wait_for(&self, pid: u32) -> std::io::Result<std::process::ExitStatus> {
        #[cfg(windows)]
        {
            self.group.wait_for(pid)
        }
        #[cfg(not(windows))]
        {
            let _ = pid;
            Ok(std::process::ExitStatus::default())
        }
    }

    pub(crate) fn end_rest(&self) {
        #[cfg(windows)]
        self.group.end_rest();
    }
}

pub(crate) fn pid_of_program(exe: &Path) -> Option<u32> {
    #[cfg(windows)]
    {
        windows::pid_of_program(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        None
    }
}

pub(crate) fn process_alive(pid: u32) -> bool {
    #[cfg(windows)]
    {
        windows::process_alive(pid)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        false
    }
}

pub(crate) fn other_launcher_running(me: u32) -> Result<bool, String> {
    #[cfg(windows)]
    {
        windows::other_launcher_running(me)
    }
    #[cfg(target_os = "macos")]
    {
        macos::other_launcher_running(me)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::other_launcher_running(me)
    }
}

pub(crate) fn local_time(seconds: u64) -> Option<String> {
    #[cfg(windows)]
    {
        crate::build_activity::local_time(seconds)
    }
    #[cfg(target_os = "macos")]
    {
        macos::local_time(seconds)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = seconds;
        None
    }
}

pub(crate) fn game_search_roots() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        windows::game_search_roots()
    }
    #[cfg(target_os = "macos")]
    {
        macos::game_search_roots()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::game_search_roots()
    }
}

pub(crate) fn home_folder() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .filter(|home| home.is_dir())
}

pub(crate) fn moved_folder_candidates(saved: &Path, tail: &Path) -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        windows::moved_folder_candidates(saved, tail)
    }
    #[cfg(target_os = "macos")]
    {
        macos::moved_folder_candidates(saved, tail)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = saved;
        vec![PathBuf::from("/").join(tail)]
    }
}

pub(crate) fn drive_connected(dir: &Path) -> bool {
    #[cfg(windows)]
    {
        windows::drive_connected(dir)
    }
    #[cfg(target_os = "macos")]
    {
        macos::drive_connected(dir)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::drive_connected(dir)
    }
}

pub(crate) fn prefer_high_performance_gpu(exe: &Path) -> Result<bool, String> {
    #[cfg(windows)]
    {
        windows::prefer_high_performance_gpu(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Ok(false)
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn gpu_preference_with_high_performance(existing: Option<&str>) -> Option<String> {
    let existing = existing.unwrap_or_default().trim();
    if existing
        .split(';')
        .any(|setting| setting.trim().starts_with("GpuPreference="))
    {
        return None;
    }
    let mut value = existing.to_owned();
    if !value.is_empty() && !value.ends_with(';') {
        value.push(';');
    }
    value.push_str("GpuPreference=2;");
    Some(value)
}

#[cfg(test)]
#[test]
fn a_programs_own_graphics_choice_is_kept() {
    assert_eq!(
        gpu_preference_with_high_performance(None).as_deref(),
        Some("GpuPreference=2;")
    );
    assert_eq!(
        gpu_preference_with_high_performance(Some("SwapEffectUpgradeEnable=1;")).as_deref(),
        Some("SwapEffectUpgradeEnable=1;GpuPreference=2;")
    );
    assert_eq!(
        gpu_preference_with_high_performance(Some("AutoHDREnable=1")).as_deref(),
        Some("AutoHDREnable=1;GpuPreference=2;")
    );
    assert_eq!(
        gpu_preference_with_high_performance(Some("GpuPreference=1;")),
        None
    );
    assert_eq!(
        gpu_preference_with_high_performance(Some("SwapEffectUpgradeEnable=1;GpuPreference=0;")),
        None
    );
}

pub(crate) fn exe_name(stem: &str) -> String {
    if cfg!(windows) {
        format!("{stem}.exe")
    } else {
        stem.to_owned()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Binary {
    Windows,
    Native,
    Script,
    Unknown,
}

pub(crate) fn binary_kind(path: &Path) -> Binary {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(path) else {
        return Binary::Unknown;
    };
    let mut magic = [0u8; 4];
    let read = file.read(&mut magic).unwrap_or(0);
    if read >= 2 && &magic[..2] == b"MZ" {
        return Binary::Windows;
    }
    if read >= 2 && &magic[..2] == b"#!" {
        return Binary::Script;
    }
    if read == 4 {
        let m = u32::from_be_bytes(magic);
        if matches!(
            m,
            0xfeed_face | 0xfeed_facf | 0xcefa_edfe | 0xcffa_edfe | 0xcafe_babe | 0xbeba_feca
        ) {
            return Binary::Native;
        }
    }
    if read == 4 {
        let m = u32::from_le_bytes(magic);
        if matches!(m, 0xfeed_face | 0xfeed_facf) {
            return Binary::Native;
        }
    }
    Binary::Unknown
}

pub(crate) fn program_for(path: &Path) -> (PathBuf, Option<PathBuf>) {
    if path.extension().is_some_and(|ext| ext == "app") && path.is_dir() {
        let macos = path.join("Contents").join("MacOS");
        if let Ok(entries) = std::fs::read_dir(&macos) {
            if let Some(found) = entries.flatten().map(|e| e.path()).find(|p| p.is_file()) {
                return (found, Some(macos));
            }
        }
    }
    (path.to_path_buf(), path.parent().map(Path::to_path_buf))
}

pub(crate) fn build_tools_installed() -> bool {
    #[cfg(windows)]
    {
        windows::build_tools_installed()
    }
    #[cfg(target_os = "macos")]
    {
        macos::build_tools_installed()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        linux::build_tools_installed()
    }
}

pub(crate) fn build_tools_missing() -> Vec<&'static str> {
    #[cfg(windows)]
    {
        windows::build_tools_missing()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub(crate) fn msvc_env() -> Option<Vec<(String, String)>> {
    #[cfg(windows)]
    {
        windows::msvc_env()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub(crate) fn forget_msvc_env() {
    #[cfg(windows)]
    windows::forget_msvc_env();
}

pub(crate) fn build_env() -> Vec<(String, String)> {
    #[cfg(target_os = "macos")]
    {
        macos::build_env()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Vec::new()
    }
}

pub(crate) fn forget_build_env() {
    #[cfg(target_os = "macos")]
    macos::forget_build_env();
}

pub(crate) fn build_tools_modify() -> Option<(PathBuf, String)> {
    #[cfg(windows)]
    {
        windows::build_tools_modify()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub(crate) fn is_program(path: &Path) -> bool {
    path.is_file() || (path.extension().is_some_and(|ext| ext == "app") && path.is_dir())
}

pub(crate) fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            let mut permissions = meta.permissions();
            permissions.set_mode(permissions.mode() | 0o755);
            let _ = std::fs::set_permissions(path, permissions);
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

pub(crate) fn clear_quarantine(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::clear_quarantine(path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        false
    }
}

pub(crate) fn is_quarantined(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::is_quarantined(path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_mode_never_touches_audio_voice_streaming_music_or_controller_programs() {
        for (name, about) in [
            ("FL64", "FL Studio"),
            ("voicemeeter8x64", ""),
            ("explorer", "Windows Explorer"),
            ("Premium", "Lightcord"),
            ("Discord", "Discord"),
            ("Spotify", "Spotify"),
            ("obs64", "OBS Studio"),
            ("GameInputRedistService", ""),
            ("GameInputRawInputProxy", ""),
            ("steam", "Steam"),
            ("steamwebhelper", "Steam Client WebHelper"),
            ("XboxService", ""),
            ("DS4Windows", "DS4Windows"),
            ("sb0490_t", "Creative Sound Blaster Tray"),
            ("RtkAudUService64", "Realtek HD Audio Universal Service"),
            ("lghub_agent", "LGHUB Agent"),
            ("parsecd", "Parsec"),
            ("Telegram", "Telegram Desktop"),
            ("WhatsApp", ""),
            ("vlc", "VLC media player"),
        ] {
            assert_eq!(play_kind(name, about), PlayKind::Leave, "{name}");
        }
        for (name, about) in [
            ("brave", "Brave Browser"),
            ("chrome", "Google Chrome"),
            ("msedgewebview2", "Microsoft Edge WebView2"),
            ("claude", "Claude"),
            ("WidgetService", ""),
            ("SnippingTool", ""),
        ] {
            assert_eq!(play_kind(name, about), PlayKind::Background, "{name}");
        }
    }

    #[test]
    fn discord_sockets_are_looked_for_in_the_runtime_and_temporary_folders() {
        let env = |key: &str| match key {
            "XDG_RUNTIME_DIR" => Some("/run/user/1000".into()),
            "TMPDIR" => Some("".into()),
            _ => None,
        };
        let dirs = discord_ipc_dirs(env);
        assert_eq!(dirs[0], PathBuf::from("/run/user/1000"));
        assert!(dirs.contains(&PathBuf::from("/run/user/1000/app/com.discordapp.Discord")));
        assert!(dirs.contains(&PathBuf::from("/run/user/1000/snap.discord")));
        assert!(dirs.contains(&PathBuf::from("/tmp")));
        assert!(!dirs.contains(&PathBuf::from("")));
    }

    #[cfg(windows)]
    #[test]
    fn registry_numbers_are_read_only_from_dword_values() {
        let version = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        assert!(registry_dword(true, version, "CurrentMajorVersionNumber").is_some_and(|v| v >= 10));
        assert_eq!(registry_dword(true, version, "ProductName"), None);
        assert_eq!(registry_dword(true, version, "NoSuchValueForDvr"), None);
        assert_eq!(registry_dword(true, r"SOFTWARE\NoSuchKeyForDvr", "x"), None);
    }

    #[test]
    fn requires_elevation_is_told_apart_on_windows_only() {
        let elevation = std::io::Error::from_raw_os_error(740);
        assert_eq!(needs_elevation(&elevation), cfg!(windows));
        let other = std::io::Error::from_raw_os_error(5);
        assert!(!needs_elevation(&other));
    }

    #[test]
    fn a_process_tree_follows_parents_once() {
        let processes = [(10, 1), (11, 10), (12, 11), (13, 1), (14, 12), (10, 14)];
        assert_eq!(process_tree(10, &processes), vec![10, 11, 12, 14]);
        assert_eq!(process_tree(99, &processes), vec![99]);
    }

    #[test]
    fn linux_peaks_and_parents_are_read_from_proc() {
        let status = "Name:\tvictory\nVmPeak:\t 9000 kB\nVmHWM:\t  4194304 kB\nVmRSS:\t 100 kB\n";
        assert_eq!(vm_hwm_bytes(status), Some(4 << 30));
        assert_eq!(vm_hwm_bytes("Name:\tzombie\n"), None);
        assert_eq!(
            stat_parent("1234 (my game (x)) S 999 1234 1234 0"),
            Some(999)
        );
        assert_eq!(stat_parent("garbage"), None);
    }

    #[test]
    fn gpu_memory_is_summed_over_the_games_processes() {
        let instances = [
            ("pid_100_luid_0x0_0x1_phys_0".to_string(), 3u64 << 30),
            ("pid_100_luid_0x0_0x2_phys_0".to_string(), 1 << 20),
            ("pid_101_luid_0x0_0x1_phys_0".to_string(), 1 << 30),
            ("pid_1000_luid_0x0_0x1_phys_0".to_string(), 7 << 30),
            ("_Total".to_string(), 99),
        ];
        assert_eq!(
            gpu_memory_of(&[100, 101], &instances),
            Some((4 << 30) + (1 << 20))
        );
        assert_eq!(gpu_memory_of(&[5], &instances), None);
        let mut peak = ProcessPeak {
            ram_bytes: Some(5),
            vram_bytes: None,
        };
        peak.merge(ProcessPeak {
            ram_bytes: Some(3),
            vram_bytes: Some(8),
        });
        assert_eq!(
            peak,
            ProcessPeak {
                ram_bytes: Some(5),
                vram_bytes: Some(8)
            }
        );
    }

    #[test]
    fn this_process_can_be_sampled() {
        let mut probe = ProcessProbe::new(std::process::id());
        probe.sample();
        if cfg!(target_os = "macos") {
            assert_eq!(probe.peak(), ProcessPeak::default());
        } else {
            assert!(probe.peak().ram_bytes.is_some_and(|bytes| bytes > 0));
        }
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vilauncher-platform-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn binaries_are_recognised_by_their_first_bytes() {
        let dir = temp("kind");
        let pe = dir.join("a.exe");
        std::fs::write(&pe, b"MZ\x90\x00rest").unwrap();
        assert_eq!(binary_kind(&pe), Binary::Windows);
        let macho = dir.join("a");
        std::fs::write(&macho, [0xcf, 0xfa, 0xed, 0xfe, 0, 0, 0, 0]).unwrap();
        assert_eq!(binary_kind(&macho), Binary::Native);
        let fat = dir.join("b");
        std::fs::write(&fat, [0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 0]).unwrap();
        assert_eq!(binary_kind(&fat), Binary::Native);
        let script = dir.join("c.sh");
        std::fs::write(&script, b"#!/bin/sh\n").unwrap();
        assert_eq!(binary_kind(&script), Binary::Script);
        let other = dir.join("d.txt");
        std::fs::write(&other, b"hello").unwrap();
        assert_eq!(binary_kind(&other), Binary::Unknown);
        assert_eq!(binary_kind(&dir.join("missing")), Binary::Unknown);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_bundle_runs_the_program_inside_it() {
        let dir = temp("bundle");
        let app = dir.join("Game.app");
        let macos = app.join("Contents").join("MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::write(macos.join("game"), b"x").unwrap();
        let (program, cwd) = program_for(&app);
        assert_eq!(program, macos.join("game"));
        assert_eq!(cwd, Some(macos));
        let plain = dir.join("victory");
        std::fs::write(&plain, b"x").unwrap();
        assert_eq!(program_for(&plain), (plain.clone(), Some(dir.clone())));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_exe_suffix_follows_the_system() {
        let name = exe_name("victory");
        if cfg!(windows) {
            assert_eq!(name, "victory.exe");
        } else {
            assert_eq!(name, "victory");
        }
    }
}
