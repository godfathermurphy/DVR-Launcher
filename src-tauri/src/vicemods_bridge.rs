use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::vicemods_status::{Install, Status};

const SCHEMA: u32 = 1;
const PROFILE_LIMIT: usize = 64 * 1024;
pub(crate) const PROFILE_ENV: &[&str] = &[
    "LARP_FRAME_RATE",
    "LARP_CONTROLS",
    "LARP_MOUSE_CAMERA",
    "LARP_KEYBOARD_DRIVING",
    "LARP_VEHICLE_AUTO_CENTER",
    "LARP_DLSS_PRESET",
    "LARP_FSR_AUTO_EXPOSURE",
    "LARP_PIPELINE_WAIT_MS",
    "LARP_STREAM_BUDGET",
    "LARP_CONSOLE",
    "LARP_SKIP_INTRO",
];
pub(crate) const PROFILE_FILE: &str = "launcher-profile.json";

pub(crate) fn runtime_of(repo: &str, program: &Path) -> &'static str {
    let stem = program
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if stem.starts_with("vodka") || stem.starts_with("tequila") {
        "vodka"
    } else if crate::launch_profile::for_program(program).is_some_and(|p| p.id == "larp")
        || stem == "larp"
        || stem == "larp-nerr"
    {
        "cnf-larp"
    } else if stem == "darner" {
        "darner"
    } else if repo.to_ascii_lowercase().contains("revictory") {
        "revictory"
    } else {
        "victory"
    }
}

pub(crate) fn has_loader(runtime: &str) -> bool {
    matches!(runtime, "cnf-larp" | "darner" | "revictory" | "vodka")
}

pub(crate) fn runtime_name(runtime: &str) -> &'static str {
    match runtime {
        "cnf-larp" => "larp",
        "vodka" => "VODKA",
        "darner" => "Darner",
        "revictory" => "ReVIctory",
        _ => "VIctory",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListBuild {
    pub id: String,
    pub name: String,
    pub runtime: &'static str,
    pub program: String,
    pub launcher_profile: String,
    pub profile: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct List<'a> {
    schema: u32,
    launcher: &'static str,
    launcher_version: &'static str,
    updated_at: String,
    game_root: Option<String>,
    builds: &'a [ListBuild],
}

pub(crate) fn list_json(
    builds: &[ListBuild],
    game_root: Option<&Path>,
    updated_at: &str,
) -> String {
    let list = List {
        schema: SCHEMA,
        launcher: "VILauncher",
        launcher_version: env!("CARGO_PKG_VERSION"),
        updated_at: updated_at.to_owned(),
        game_root: game_root
            .filter(|p| p.is_absolute())
            .map(|p| p.display().to_string()),
        builds,
    };
    serde_json::to_string_pretty(&list).unwrap_or_default()
}

pub(crate) fn sync_list(builds: &[ListBuild], game_root: Option<&Path>) {
    use std::sync::Mutex;
    static LAST: Mutex<String> = Mutex::new(String::new());
    let body = list_json(builds, game_root, "");
    let mut last = LAST.lock().unwrap();
    if *last == body {
        return;
    }
    let text = list_json(builds, game_root, &utc_now());
    match write_atomic(&list_path(), &text) {
        Ok(()) => *last = body,
        Err(error) => eprintln!("Could not write vicemods.json: {error}"),
    }
}

pub(crate) fn list_path() -> PathBuf {
    crate::settings_store::folder().join("vicemods.json")
}

pub(crate) fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}

pub(crate) fn utc_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    utc(secs)
}

fn utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LauncherProfile {
    schema: u32,
    owner: &'static str,
    data_dir: String,
    cache_dir: String,
    shader_replace_dir: Option<String>,
    env: std::collections::BTreeMap<String, String>,
}

fn plain_value(v: &str) -> bool {
    (1..=64).contains(&v.len()) && v.bytes().all(|b| (0x20..0x7f).contains(&b))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum OwnSaves {
    OneDrive,
    Link,
}

pub(crate) fn redirection(
    path: &Path,
    onedrive_roots: &[PathBuf],
    reparse: impl Fn(&Path) -> bool,
) -> Option<OwnSaves> {
    let mut found = None;
    for part in path.ancestors() {
        let named = part.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
            let n = n.to_ascii_lowercase();
            n == "onedrive" || n.starts_with("onedrive - ")
        });
        if named
            || onedrive_roots
                .iter()
                .any(|r| !r.as_os_str().is_empty() && part == r)
        {
            return Some(OwnSaves::OneDrive);
        }
        if found.is_none() && reparse(part) {
            found = Some(OwnSaves::Link);
        }
    }
    found
}

pub(crate) fn redirection_here(path: &Path) -> Option<OwnSaves> {
    let roots: Vec<PathBuf> = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    redirection(path, &roots, |part| {
        std::fs::symlink_metadata(part)
            .is_ok_and(|m| m.file_type().is_symlink() || crate::platform::is_reparse_point(&m))
    })
}

pub(crate) fn long_form(folder: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let canonical =
        std::fs::canonicalize(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    Ok(plain_spelling(&canonical))
}

fn plain_spelling(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

pub(crate) fn profile_root(program: &Path) -> Option<PathBuf> {
    let program = std::fs::canonicalize(program).ok()?;
    let runtime = program.parent()?;
    let configured = |dir: &Path| {
        [
            "options.ini",
            "game-dir.txt",
            "BUILD.txt",
            "series-x.cmd",
            "bindings.ini",
            "controls.example.ini",
        ]
        .iter()
        .any(|name| dir.join(name).is_file())
    };
    let bin = |dir: &Path| {
        dir.file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("bin"))
    };
    let root = runtime
        .ancestors()
        .take(3)
        .find(|dir| configured(dir))
        .unwrap_or_else(|| {
            runtime
                .ancestors()
                .take(2)
                .find(|dir| bin(dir))
                .and_then(Path::parent)
                .unwrap_or(runtime)
        });
    Some(plain_spelling(root))
}

pub(crate) fn profile_from(command: &Command) -> Option<LauncherProfile> {
    let mut data = None;
    let mut cache = None;
    let mut replace = None;
    let mut env = std::collections::BTreeMap::new();
    for (key, value) in command.get_envs() {
        let (Some(key), Some(value)) = (key.to_str(), value.and_then(|v| v.to_str())) else {
            continue;
        };
        match key {
            "LARP_DATA_DIR" => data = Some(value.to_owned()),
            "LARP_CACHE_DIR" => cache = Some(value.to_owned()),
            "LARP_SHADER_REPLACE" => replace = Some(value.to_owned()),
            _ if PROFILE_ENV.contains(&key) && plain_value(value) => {
                env.insert(key.to_owned(), value.to_owned());
            }
            _ => {}
        }
    }
    let absolute = |p: &String| Path::new(p).is_absolute();
    let (data, cache) = (data.filter(absolute)?, cache.filter(absolute)?);
    Some(LauncherProfile {
        schema: SCHEMA,
        owner: "VILauncher",
        data_dir: data,
        cache_dir: cache,
        shader_replace_dir: replace.filter(absolute),
        env,
    })
}

#[derive(Debug, PartialEq)]
pub(crate) enum Written {
    At(PathBuf),
    Refused(OwnSaves),
}

pub(crate) fn write_profile(program: &Path, profile: &LauncherProfile) -> Result<Written, String> {
    write_profile_checked(program, profile, redirection_here)
}

fn write_profile_checked(
    program: &Path,
    profile: &LauncherProfile,
    redirected: impl Fn(&Path) -> Option<OwnSaves>,
) -> Result<Written, String> {
    let dir = profile_root(program).ok_or_else(|| "the program is not there".to_owned())?;
    let mut profile = LauncherProfile {
        schema: profile.schema,
        owner: profile.owner,
        data_dir: long_form(Path::new(&profile.data_dir))?
            .display()
            .to_string(),
        cache_dir: long_form(Path::new(&profile.cache_dir))?
            .display()
            .to_string(),
        shader_replace_dir: profile
            .shader_replace_dir
            .as_deref()
            .map(Path::new)
            .filter(|p| p.is_dir())
            .and_then(|p| std::fs::canonicalize(p).ok())
            .map(|p| plain_spelling(&p).display().to_string()),
        env: profile.env.clone(),
    };
    profile.env.retain(|k, v| {
        PROFILE_ENV.contains(&k.as_str())
            && k.bytes().all(|b| !b.is_ascii_lowercase())
            && plain_value(v)
    });
    let folders = [
        Some(&profile.data_dir),
        Some(&profile.cache_dir),
        profile.shader_replace_dir.as_ref(),
    ];
    if let Some(why) = folders
        .into_iter()
        .flatten()
        .find_map(|f| redirected(Path::new(f)))
    {
        return Ok(Written::Refused(why));
    }
    let text = serde_json::to_string_pretty(&profile).map_err(|e| e.to_string())?;
    if text.len() > PROFILE_LIMIT {
        return Err("the launcher profile is larger than 64 KiB".into());
    }
    let path = dir.join(PROFILE_FILE);
    write_atomic(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Written::At(path))
}

pub(crate) fn is_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub(crate) fn is_build_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

fn encode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Link {
    Detect,
    Profile { profile: String },
    ProfileNew { install: String, name: String },
}

pub(crate) fn link_text(link: &Link) -> Result<String, String> {
    let bad = || msg_str!("Vice Mods VI would not take this link.").to_owned();
    let id = |s: &str| is_id(s).then(|| s.to_owned()).ok_or_else(bad);
    Ok(match link {
        Link::Detect => "vicemods://games/detect?src=vilauncher".to_owned(),
        Link::Profile { profile } => format!("vicemods://profile/{}?src=vilauncher", id(profile)?),
        Link::ProfileNew { install, name } => {
            let name = name.trim();
            if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
                return Err(bad());
            }
            format!(
                "vicemods://profile/new?install={}&name={}&src=vilauncher",
                id(install)?,
                encode(name)
            )
        }
    })
}

pub(crate) fn play_link(build: &str, profile: Option<&str>) -> Result<String, String> {
    if !is_build_id(build) || profile.is_some_and(|p| !is_id(p)) {
        return Err(msg_str!("Vice Mods VI would not take this link.").to_owned());
    }
    let mut link = format!("vicemods://play?mode=modded&build={build}");
    if let Some(p) = profile {
        link.push_str(&format!("&profile={p}"));
    }
    link.push_str("&src=vilauncher");
    Ok(link)
}

pub(crate) fn needs(link: &Link) -> &'static str {
    match link {
        Link::Detect => "games/detect",
        Link::Profile { .. } => "profile",
        Link::ProfileNew { .. } => "profile/new",
    }
}

pub(crate) fn send(text: &str) -> Result<(), String> {
    if !crate::vice_mods::detect().scheme {
        return Err(msg_str!("Vice Mods VI is not installed on this PC.").into());
    }
    crate::platform::open_url(text)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Step {
    Missing,
    SignedOut,
    NotLinked,
    Ready,
    Unknown,
}

pub(crate) fn step(installed: bool, status: Option<&Status>, install: Option<&Install>) -> Step {
    match (installed, status) {
        (false, _) => Step::Missing,
        (true, None) => Step::Unknown,
        (true, Some(s)) if !s.signed_in() => Step::SignedOut,
        (true, Some(_)) if install.is_none() => Step::NotLinked,
        _ => Step::Ready,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct PresetMod {
    #[serde(rename = "ref")]
    pub reference: String,
    pub name: String,
    pub version: String,
    pub on: bool,
    pub works: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct PresetView {
    pub id: String,
    pub name: String,
    pub count: usize,
    pub mods: Vec<PresetMod>,
}

pub(crate) fn works_on(loaders: &[String], runtime: &str) -> bool {
    loaders.is_empty() || loaders.iter().any(|l| l == runtime || l == "vm6-native-v1")
}

pub(crate) fn presets_of(
    install: &Install,
    preset: Option<&str>,
    runtime: &str,
) -> (Vec<PresetView>, Vec<PresetMod>) {
    let mods_of = |p: &crate::vicemods_status::Profile| -> Vec<PresetMod> {
        p.mods
            .iter()
            .map(|m| PresetMod {
                reference: m.reference.clone(),
                name: m
                    .name
                    .clone()
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| {
                        m.reference
                            .rsplit('/')
                            .next()
                            .unwrap_or_default()
                            .to_owned()
                    }),
                version: m.version.clone(),
                on: m.on,
                works: works_on(&m.loaders, runtime),
            })
            .collect()
    };
    let presets = install
        .profiles
        .iter()
        .map(|p| PresetView {
            id: p.id.clone(),
            name: p.name.clone(),
            count: p.mods.iter().filter(|m| m.on).count(),
            mods: mods_of(p),
        })
        .collect();
    let mods = preset
        .and_then(|id| install.profiles.iter().find(|p| p.id == id))
        .map(mods_of)
        .unwrap_or_default();
    (presets, mods)
}

pub(crate) fn app_installed() -> bool {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    static LAST: OnceLock<Mutex<Option<(Instant, bool)>>> = OnceLock::new();
    let mut last = LAST.get_or_init(|| Mutex::new(None)).lock().unwrap();
    if let Some((at, installed)) = *last {
        if at.elapsed() < Duration::from_secs(5) {
            return installed;
        }
    }
    let installed = crate::vice_mods::detect().installed;
    *last = Some((Instant::now(), installed));
    installed
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ModsFolder {
    pub path: String,
    pub kind: &'static str,
}

fn mods_folder(install: &Install) -> Option<ModsFolder> {
    let some = |s: &Option<String>| s.clone().filter(|p| !p.trim().is_empty());
    let f = &install.folders;
    some(&f.launcher)
        .map(|path| ModsFolder {
            path,
            kind: "loader",
        })
        .or_else(|| some(&f.mods).map(|path| ModsFolder { path, kind: "mods" }))
        .or_else(|| {
            some(&f.game)
                .or_else(|| some(&install.root))
                .map(|path| ModsFolder { path, kind: "game" })
        })
}

fn same_path(a: &str, b: &Path) -> bool {
    let norm = |s: &str| {
        let s = s.replace('/', "\\");
        let s = s.strip_prefix(r"\\?\").unwrap_or(&s);
        s.trim_end_matches('\\').to_lowercase()
    };
    norm(a) == norm(&b.to_string_lossy())
}

fn set_up_for<'a>(status: &'a Status, program: &Path) -> Option<&'a Install> {
    let given = |s: &'a Option<String>| s.as_deref().filter(|p| !p.trim().is_empty());
    if let Some(found) = status
        .installs
        .iter()
        .find(|i| given(&i.program).is_some_and(|p| same_path(p, program)))
    {
        return Some(found);
    }
    let root = crate::elsewhere::port_root(program);
    let mut by_root = status.installs.iter().filter(|i| {
        given(&i.root).is_some_and(|r| same_path(r, &root))
            && given(&i.program).is_none_or(|p| {
                same_path(
                    &crate::elsewhere::port_root(Path::new(p)).to_string_lossy(),
                    &root,
                )
            })
    });
    let first = by_root.next()?;
    by_root.next().is_none().then_some(first)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Problem {
    FolderMissing { folder: String },
    NoLoader,
    Moved,
    PresetGone,
}

fn problem(
    install: &Install,
    id: &str,
    program: &Path,
    chosen: Option<&str>,
    found: bool,
    presets_known: bool,
    exists: &dyn Fn(&Path) -> bool,
) -> Option<Problem> {
    if let Some(root) = install.root.as_deref().filter(|r| !r.is_empty()) {
        if !exists(Path::new(root)) {
            return Some(Problem::FolderMissing {
                folder: root.to_owned(),
            });
        }
    }
    if install.method.is_none() {
        return Some(Problem::NoLoader);
    }
    if install.vilauncher_build.as_deref() == Some(id) {
        if let Some(old) = install.program.as_deref().filter(|p| !p.is_empty()) {
            if !same_path(old, program) && !exists(Path::new(old)) {
                return Some(Problem::Moved);
            }
        }
    }
    if chosen.is_some() && presets_known && !found {
        return Some(Problem::PresetGone);
    }
    None
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct BuildView {
    pub repo: String,
    pub name: String,
    pub id: String,
    pub runtime: &'static str,
    pub loader: bool,
    pub step: Step,
    pub presets_known: bool,
    pub supports: Vec<String>,
    pub install: Option<String>,
    pub preset: Option<String>,
    pub preset_name: Option<String>,
    pub count: usize,
    pub presets: Vec<PresetView>,
    pub mods: Vec<PresetMod>,
    pub own_saves: Option<OwnSaves>,
    pub problem: Option<Problem>,
    pub folder: Option<ModsFolder>,
    pub unlinked_install: Option<String>,
}

pub(crate) fn build_view(
    repo: &str,
    name: &str,
    id: &str,
    program: &Path,
    chosen: Option<&str>,
    installed: bool,
    status: Option<&Status>,
) -> BuildView {
    build_view_with(repo, name, id, program, chosen, installed, status, &|p| {
        p.exists()
    })
}

#[allow(clippy::too_many_arguments)]
fn build_view_with(
    repo: &str,
    name: &str,
    id: &str,
    program: &Path,
    chosen: Option<&str>,
    installed: bool,
    status: Option<&Status>,
    exists: &dyn Fn(&Path) -> bool,
) -> BuildView {
    let runtime = runtime_of(repo, program);
    let install = status.and_then(|s| s.linked(id));
    let presets_known = status.is_some_and(|s| s.supports("profile"));
    let preset = chosen
        .filter(|_| presets_known)
        .and_then(|c| install?.profiles.iter().find(|p| p.id == c))
        .map(|p| p.id.clone());
    let (presets, mods) = install
        .filter(|_| presets_known)
        .map(|i| presets_of(i, preset.as_deref(), runtime))
        .unwrap_or_default();
    let found = presets.iter().find(|p| Some(&p.id) == preset.as_ref());
    let step = step(installed, status, install);
    let unlinked_install = status
        .filter(|_| step == Step::NotLinked)
        .and_then(|s| set_up_for(s, program))
        .map(|i| i.id.clone())
        .filter(|i| is_id(i));
    let problem = install
        .filter(|_| step == Step::Ready && has_loader(runtime))
        .and_then(|i| {
            problem(
                i,
                id,
                program,
                chosen,
                preset.is_some(),
                presets_known,
                exists,
            )
        });
    BuildView {
        repo: repo.to_owned(),
        name: name.to_owned(),
        id: id.to_owned(),
        runtime: runtime_name(runtime),
        loader: has_loader(runtime),
        step,
        presets_known,
        supports: status.map(|s| s.supports.clone()).unwrap_or_default(),
        install: install.map(|i| i.id.clone()).filter(|i| is_id(i)),
        preset_name: found.map(|p| p.name.clone()),
        count: found.map_or(0, |p| p.count),
        preset,
        presets,
        mods,
        own_saves: None,
        problem,
        folder: install
            .filter(|_| step == Step::Ready && has_loader(runtime))
            .and_then(mods_folder),
        unlinked_install,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vicemods_status::{parse, tests::SAMPLE};

    #[test]
    fn runtimes_from_the_program_and_the_repo() {
        assert_eq!(
            runtime_of("larpcity/larp", Path::new("C:/t/larp.exe")),
            "cnf-larp"
        );
        assert_eq!(
            runtime_of("x/darner", Path::new("C:/t/Darner.exe")),
            "darner"
        );
        assert_eq!(
            runtime_of("a/ReVIctory", Path::new("C:/t/victory.exe")),
            "revictory"
        );
        assert_eq!(
            runtime_of("a/VIctory-Neo", Path::new("C:/t/victory.exe")),
            "victory"
        );
        assert!(has_loader("cnf-larp") && !has_loader("victory"));
        assert_eq!(
            runtime_of("skuza-oss/vodka", Path::new("D:/t/vodka/vodka.exe")),
            "vodka"
        );
        assert!(has_loader("vodka"));
        for program in [
            "D:/t/tequila/tequila.exe",
            "D:/t/Tequila.exe",
            "D:/t/vodka-rdna.exe",
            "D:/t/vodka-ar-core.exe",
        ] {
            assert_eq!(
                runtime_of("recompdev/tequila", Path::new(program)),
                "vodka",
                "{program}"
            );
        }
    }

    #[test]
    fn an_install_made_for_another_launchers_folder_is_offered_for_linking() {
        let exe = Path::new("C:/Users/p/AppData/Local/CNF-Larp-Community/bin/larp.exe");
        let status = |installs: serde_json::Value| {
            let mut v = serde_json::json!({ "schema": 1, "auth": "signedIn", "tester": true });
            v["installs"] = installs;
            parse(v.to_string().as_bytes()).unwrap()
        };
        let view = |s: &Status| {
            build_view_with(
                "larpcity/larp",
                "LarpCity",
                "larpcity_larp",
                exe,
                None,
                true,
                Some(s),
                &|_| true,
            )
        };
        let by_program = status(serde_json::json!([
            { "id": "01A", "program": r"C:\Games\Other\larp.exe" },
            { "id": "01B", "program": r"c:/users/p/appdata/local/cnf-larp-community/BIN/larp.exe", "method": { "id": "cnf-larp" } }
        ]));
        let v = view(&by_program);
        assert_eq!(v.step, Step::NotLinked);
        assert_eq!(v.unlinked_install.as_deref(), Some("01B"));
        assert_eq!(v.install, None);

        let by_root = status(serde_json::json!([
            { "id": "01C", "root": r"C:\Users\p\AppData\Local\CNF-Larp-Community\" }
        ]));
        assert_eq!(view(&by_root).unlinked_install.as_deref(), Some("01C"));

        let two = status(serde_json::json!([
            { "id": "01C", "root": r"C:\Users\p\AppData\Local\CNF-Larp-Community" },
            { "id": "01D", "root": r"C:\Users\p\AppData\Local\CNF-Larp-Community" }
        ]));
        assert_eq!(
            view(&two).unlinked_install,
            None,
            "two candidates: no guess"
        );

        let other_program = status(serde_json::json!([
            { "id": "01E", "root": r"C:\Users\p\AppData\Local\CNF-Larp-Community", "program": "D:/Elsewhere/bin/larp.exe" }
        ]));
        assert_eq!(view(&other_program).unlinked_install, None);

        let linked = status(serde_json::json!([
            { "id": "01F", "program": exe.display().to_string(), "vilauncherBuilds": ["larpcity_larp"] }
        ]));
        let v = view(&linked);
        assert_eq!((v.step, v.unlinked_install), (Step::Ready, None));

        let bad_id = status(serde_json::json!([
            { "id": "../01G", "program": exe.display().to_string() }
        ]));
        assert_eq!(view(&bad_id).unlinked_install, None);
    }

    #[test]
    fn the_list_has_the_contract_shape() {
        let builds = [ListBuild {
            id: "larpcity_larp".into(),
            name: "larp".into(),
            runtime: "cnf-larp",
            program: r"D:\V\target\larpcity_larp\release\larp.exe".into(),
            launcher_profile: r"D:\V\target\larpcity_larp\release\launcher-profile.json".into(),
            profile: Some("p1".into()),
        }];
        let text = list_json(
            &builds,
            Some(Path::new(r"D:\GTA VI")),
            "2026-12-08T20:00:00Z",
        );
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["schema"], 1);
        assert_eq!(v["launcher"], "VILauncher");
        assert_eq!(v["builds"][0]["id"], "larpcity_larp");
        assert_eq!(v["builds"][0]["runtime"], "cnf-larp");
        assert_eq!(v["builds"][0]["profile"], "p1");
        assert!(v["builds"][0]["launcherProfile"]
            .as_str()
            .unwrap()
            .ends_with("launcher-profile.json"));
        let none = list_json(&[], Some(Path::new("relative")), "x");
        assert!(serde_json::from_str::<serde_json::Value>(&none).unwrap()["gameRoot"].is_null());
    }

    #[test]
    fn times_are_written_in_utc() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(1_796_760_000), "2026-12-08T20:00:00Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn the_profile_takes_only_allowlisted_plain_values() {
        let (data, cache) = if cfg!(windows) {
            (r"C:\V\data\x\default", r"C:\V\cache\x")
        } else {
            ("/v/data/x/default", "/v/cache/x")
        };
        let mut c = Command::new("larp");
        c.env("LARP_DATA_DIR", data)
            .env("LARP_CACHE_DIR", cache)
            .env("LARP_FRAME_RATE", "60")
            .env("LARP_CONTROLS", "pad")
            .env("LARP_DLSS_PATH", "C:\\x\\dlss")
            .env("LARP_SKIP_INTRO", "x".repeat(65))
            .env("LARP_CONSOLE", "")
            .env("LARP_PROMPTS", "ps")
            .env("VICEMODS_PLAY_MODE", "clean");
        let p = profile_from(&c).expect("a profile");
        assert_eq!(p.data_dir, data);
        assert_eq!(p.cache_dir, cache);
        assert_eq!(p.shader_replace_dir, None);
        assert_eq!(
            p.env.keys().collect::<Vec<_>>(),
            ["LARP_CONTROLS", "LARP_FRAME_RATE"]
        );
        let mut relative = Command::new("larp");
        relative
            .env("LARP_DATA_DIR", "data")
            .env("LARP_CACHE_DIR", cache);
        assert!(profile_from(&relative).is_none());
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vl-vm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        plain_spelling(&std::fs::canonicalize(&dir).unwrap())
    }

    fn program_at(dir: &Path, relative: &str) -> PathBuf {
        let exe = dir.join(relative);
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"MZ").unwrap();
        exe
    }

    #[test]
    fn the_profile_goes_where_the_loader_reads_it() {
        let dir = scratch("root");
        let flat = program_at(&dir, "flat/larp.exe");
        assert_eq!(profile_root(&flat).unwrap(), dir.join("flat"));
        let bin = program_at(&dir, "binpkg/bin/larp.exe");
        assert_eq!(profile_root(&bin).unwrap(), dir.join("binpkg"));
        let x64 = program_at(&dir, "x64pkg/bin/x64/larp.exe");
        assert_eq!(profile_root(&x64).unwrap(), dir.join("x64pkg"));
        let configured = program_at(&dir, "cfgpkg/runtime/release/larp.exe");
        std::fs::write(dir.join("cfgpkg/options.ini"), "").unwrap();
        assert_eq!(profile_root(&configured).unwrap(), dir.join("cfgpkg"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_profile_is_written_once_at_the_root_in_long_form() {
        let dir = scratch("profile");
        let exe = program_at(&dir, "pkg/bin/x64/larp.exe");
        let mut c = Command::new("larp");
        c.env("LARP_DATA_DIR", dir.join("pkg").join("..").join("data"))
            .env("LARP_CACHE_DIR", dir.join("cache"))
            .env("LARP_SHADER_REPLACE", dir.join("not-there"))
            .env("LARP_FRAME_RATE", "40")
            .env("LARP_CONTROLS", "");
        let p = profile_from(&c).unwrap();
        let written = write_profile_checked(&exe, &p, |_| None).unwrap();
        assert_eq!(written, Written::At(dir.join("pkg").join(PROFILE_FILE)));
        assert!(!dir.join("pkg/bin/x64").join(PROFILE_FILE).exists());
        assert!(!dir.join("pkg/bin").join(PROFILE_FILE).exists());
        let v: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join("pkg").join(PROFILE_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(v["schema"], 1);
        assert_eq!(v["owner"], "VILauncher");
        assert_eq!(v["dataDir"], dir.join("data").display().to_string());
        assert!(!v["dataDir"].as_str().unwrap().starts_with(r"\?\"));
        assert_eq!(v["cacheDir"], dir.join("cache").display().to_string());
        assert!(v["shaderReplaceDir"].is_null());
        let env = v["env"].as_object().unwrap();
        assert_eq!(env.keys().collect::<Vec<_>>(), ["LARP_FRAME_RATE"]);
        assert!(env.values().all(|v| !v.as_str().unwrap().is_empty()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_through_onedrive_or_a_link_is_never_written() {
        let dir = scratch("refused");
        let exe = program_at(&dir, "release/larp.exe");
        let mut c = Command::new("larp");
        c.env("LARP_DATA_DIR", dir.join("data"))
            .env("LARP_CACHE_DIR", dir.join("cache"));
        let p = profile_from(&c).unwrap();
        let written = write_profile_checked(&exe, &p, |_| Some(OwnSaves::OneDrive)).unwrap();
        assert_eq!(written, Written::Refused(OwnSaves::OneDrive));
        assert!(!dir.join("release").join(PROFILE_FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_path_check_finds_onedrive_and_reparse_points() {
        let none = |_: &Path| false;
        let base = Path::new("/home/p/VILauncher/data/x");
        assert_eq!(redirection(base, &[], none), None);
        assert_eq!(
            redirection(Path::new("/home/p/OneDrive/VILauncher/data"), &[], none),
            Some(OwnSaves::OneDrive)
        );
        assert_eq!(
            redirection(
                Path::new("/home/p/OneDrive - Contoso/VILauncher"),
                &[],
                none
            ),
            Some(OwnSaves::OneDrive)
        );
        assert_eq!(
            redirection(
                Path::new("/home/p/Docs/VILauncher"),
                &[PathBuf::from("/home/p/Docs")],
                none
            ),
            Some(OwnSaves::OneDrive)
        );
        let junction = |p: &Path| p == Path::new("/home/p/VILauncher");
        assert_eq!(redirection(base, &[], junction), Some(OwnSaves::Link));
        assert_eq!(redirection(base, &[PathBuf::new()], none), None);
    }

    #[test]
    fn links_are_built_only_from_checked_parts() {
        assert_eq!(
            link_text(&Link::Detect).unwrap(),
            "vicemods://games/detect?src=vilauncher"
        );
        assert_eq!(
            link_text(&Link::ProfileNew {
                install: "01M".into(),
                name: "Driving & fun".into()
            })
            .unwrap(),
            "vicemods://profile/new?install=01M&name=Driving+%26+fun&src=vilauncher"
        );
        for bad in [
            Link::Profile {
                profile: "../x".into(),
            },
            Link::Profile {
                profile: "a b".into(),
            },
            Link::ProfileNew {
                install: "01M".into(),
                name: " ".into(),
            },
            Link::ProfileNew {
                install: "01M".into(),
                name: "x".repeat(65),
            },
        ] {
            assert!(link_text(&bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            play_link("larpcity_larp", Some("p1")).unwrap(),
            "vicemods://play?mode=modded&build=larpcity_larp&profile=p1&src=vilauncher"
        );
        assert!(play_link("Larp/City", None).is_err());
        assert_eq!(needs(&Link::Detect), "games/detect");
        assert_eq!(
            needs(&Link::Profile {
                profile: "p1".into()
            }),
            "profile"
        );
        assert_eq!(
            link_text(&Link::Profile {
                profile: "p1".into()
            })
            .unwrap(),
            "vicemods://profile/p1?src=vilauncher"
        );
    }

    #[test]
    fn a_build_steps_from_missing_to_ready() {
        let s = parse(SAMPLE.as_bytes()).unwrap();
        let install = s.linked("larpcity_larp");
        assert_eq!(step(false, Some(&s), install), Step::Missing);
        assert_eq!(step(true, None, None), Step::Unknown);
        assert_eq!(step(true, Some(&s), None), Step::NotLinked);
        assert_eq!(step(true, Some(&s), install), Step::Ready);
        let out = parse(br#"{"schema": 1, "auth": "signedOut", "tester": true}"#).unwrap();
        assert_eq!(step(true, Some(&out), None), Step::SignedOut);
        let no_tester = parse(br#"{"schema": 1, "auth": "signedIn", "tester": false}"#).unwrap();
        assert_eq!(step(true, Some(&no_tester), None), Step::NotLinked);
    }

    #[test]
    fn the_mods_folder_is_the_loaders_then_mods_then_the_game_folder() {
        let s = parse(SAMPLE.as_bytes()).unwrap();
        let mut i = s.installs[0].clone();
        assert_eq!(
            mods_folder(&i),
            Some(ModsFolder {
                path: "D:\\GTA VI".into(),
                kind: "game"
            })
        );
        i.folders.mods = Some("D:\\GTA VI\\mods".into());
        assert_eq!(mods_folder(&i).map(|f| f.kind), Some("mods"));
        i.folders.launcher = Some("D:\\larp\\plugins".into());
        assert_eq!(
            mods_folder(&i),
            Some(ModsFolder {
                path: "D:\\larp\\plugins".into(),
                kind: "loader"
            })
        );
        i.folders.launcher = Some(" ".into());
        assert_eq!(mods_folder(&i).map(|f| f.kind), Some("mods"));
        i.folders.mods = None;
        i.root = None;
        assert_eq!(mods_folder(&i), None);
    }

    #[test]
    fn a_set_up_build_says_what_in_vice_mods_is_in_the_way() {
        let s = parse(SAMPLE.as_bytes()).unwrap();
        let exe = Path::new("D:/VILauncher/target/larpcity_larp/release/larp.exe");
        let view = |chosen, status: &Status, exists: &dyn Fn(&Path) -> bool| {
            build_view_with(
                "larpcity/larp",
                "larp",
                "larpcity_larp",
                exe,
                chosen,
                true,
                Some(status),
                exists,
            )
            .problem
        };
        let all = |_: &Path| true;
        assert_eq!(view(Some("p1"), &s, &all), None);
        assert_eq!(view(None, &s, &all), None);
        let no_game = |p: &Path| !p.to_string_lossy().starts_with("D:\\GTA VI");
        assert_eq!(
            view(Some("gone"), &s, &no_game),
            Some(Problem::FolderMissing {
                folder: "D:\\GTA VI".into()
            })
        );
        assert_eq!(view(Some("gone"), &s, &all), Some(Problem::PresetGone));
        let mut bare = s.clone();
        bare.installs[0].method = None;
        assert_eq!(view(Some("p1"), &bare, &all), Some(Problem::NoLoader));
        let mut moved = s.clone();
        moved.installs[0].program = Some("E:\\Old\\larp.exe".into());
        assert_eq!(view(Some("p1"), &moved, &all), None);
        let old_gone = |p: &Path| !p.to_string_lossy().starts_with("E:\\Old");
        assert_eq!(view(Some("p1"), &moved, &old_gone), Some(Problem::Moved));
        let mut spelled = s.clone();
        spelled.installs[0].program =
            Some("d:/vilauncher/target/larpcity_larp/release/LARP.exe".into());
        let none_but_game = |p: &Path| p.to_string_lossy().starts_with("D:\\GTA VI");
        assert_eq!(view(Some("p1"), &spelled, &none_but_game), None);
        let out = parse(br#"{"schema": 1, "auth": "signedOut"}"#).unwrap();
        assert_eq!(view(Some("p1"), &out, &|_: &Path| false), None);
    }

    #[test]
    fn a_build_shows_its_preset_only_when_the_app_lists_it() {
        let s = parse(SAMPLE.as_bytes()).unwrap();
        let exe = Path::new("D:/VILauncher/target/larpcity_larp/release/larp.exe");
        let view = |chosen, status| {
            build_view(
                "larpcity/larp",
                "larp",
                "larpcity_larp",
                exe,
                chosen,
                true,
                status,
            )
        };
        let v = view(Some("p1"), Some(&s));
        assert_eq!(
            (v.preset.as_deref(), v.preset_name.as_deref()),
            (Some("p1"), Some("Driving"))
        );
        assert_eq!(
            (v.count, v.step, v.loader, v.runtime),
            (1, Step::Ready, true, "larp")
        );
        assert_eq!(v.install.as_deref(), Some("01M"));
        assert_eq!(view(Some("gone"), Some(&s)).preset, None);
        assert_eq!(view(None, Some(&s)).preset, None);
        let old = parse(br#"{"schema": 1, "auth": "signedIn", "tester": true}"#).unwrap();
        let v = view(Some("p1"), Some(&old));
        assert!(!v.presets_known && v.preset.is_none() && v.presets.is_empty());
        assert_eq!(view(Some("p1"), None).step, Step::Unknown);
    }

    #[test]
    fn a_preset_says_which_mods_load_on_the_build() {
        let s = parse(SAMPLE.as_bytes()).unwrap();
        let install = s.linked("larpcity_larp").unwrap();
        let (presets, mods) = presets_of(install, Some("p1"), "cnf-larp");
        assert_eq!(presets[0].name, "Driving");
        assert_eq!(presets[0].count, 1);
        assert!(mods[0].works);
        let (_, mods) = presets_of(install, Some("p1"), "darner");
        assert!(!mods[0].works);
        let (_, none) = presets_of(install, None, "cnf-larp");
        assert!(none.is_empty());
    }
}
