use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) const OFFER_PREBUILT: bool = true;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Prebuilt {
    pub tag: &'static str,
    pub url: &'static str,
    pub asset: &'static str,
    pub sha256: &'static str,
    pub replacements: &'static str,
}

impl Prebuilt {
    pub(crate) fn url(&self) -> String {
        self.url.replace("{tag}", self.tag)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Profile {
    pub id: &'static str,
    pub program: &'static str,
    pub prefix: &'static str,
    pub cache_var: &'static str,
    pub data_var: &'static str,
    pub frame_rate_var: &'static str,
    pub default_frame_rate: u32,
    pub dlss_model_var: &'static str,
    pub fsr_exposure_off: (&'static str, &'static str),
    pub shader_wait: (&'static str, &'static str),
    pub beside_program: &'static [(&'static str, &'static str)],
    pub kits: &'static [(&'static str, &'static str, &'static str)],
    pub streamline_var: Option<&'static str>,
    pub mfg_var: Option<&'static str>,
    pub bindings_var: Option<&'static str>,
    pub controls_ini_var: Option<&'static str>,
    pub mods_var: Option<&'static str>,
    pub replacements: Option<(&'static str, &'static str)>,
    pub stream_budget: &'static str,
    pub controls: &'static [(Controls, &'static [(&'static str, &'static str)])],
    pub shader_heap_command: Option<&'static str>,
    pub skip_intro: &'static [&'static str],
    pub clear_on_version_change: &'static [&'static str],
    pub first_run_folder: &'static str,
    pub broken_versions: &'static [&'static str],
    pub prebuilt: Option<Prebuilt>,
    pub base_env: &'static [(&'static str, &'static str)],
    pub game_dir_var: Option<&'static str>,
    pub collapse_fix: Option<&'static str>,
    pub shaders_first: Option<ShadersFirst>,
    pub switches: &'static [&'static str],
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ShadersFirst {
    pub command: &'static str,
    pub done_flag: &'static str,
}

pub(crate) const PROFILES: &[Profile] = &[LARP, MANDY];

const LARP: Profile = Profile {
    id: "larp",
    program: "larp",
    prefix: "LARP_",
    cache_var: "LARP_CACHE_DIR",
    data_var: "LARP_DATA_DIR",
    frame_rate_var: "LARP_FRAME_RATE",
    default_frame_rate: 60,
    dlss_model_var: "LARP_DLSS_PRESET",
    fsr_exposure_off: ("LARP_FSR_AUTO_EXPOSURE", "0"),
    shader_wait: ("LARP_PIPELINE_WAIT_MS", "8"),
    beside_program: &[("LARP_DLSS_PATH", "dlss"), ("LARP_FSR_PATH", "fsr")],
    kits: &[
        ("LARP_DLSS_PATH", "dlss", "nvngx_dlss.dll"),
        ("LARP_FSR_PATH", "fsr", "amd_fidelityfx_loader_dx12.dll"),
        ("LARP_XESS_PATH", "xess", "libxess.dll"),
        ("LARP_SDL_PATH", "sdl", "SDL3.dll"),
        ("LARP_DLSS_INT8_DIR", "dlss-int8", "dlssg_sm86.dll"),
        ("LARP_LATEWARP_PATH", "dlss", "nvngx_latewarp.dll"),
    ],
    streamline_var: Some("LARP_STREAMLINE_DIR"),
    mfg_var: Some("LARP_MFG_UNLOCKER"),
    bindings_var: Some("LARP_MNK_BINDINGS"),
    controls_ini_var: Some("LARP_CONTROLS_INI"),
    mods_var: Some("LARP_MODS_DIR"),
    replacements: Some(("LARP_SHADER_REPLACE", "shader-replace")),
    stream_budget: "--stream-budget",
    controls: &[
        (
            Controls::Keyboard,
            &[
                ("LARP_CONTROLS", "mnk"),
                ("LARP_PROMPTS", "keys"),
                ("LARP_MOUSE_CAMERA", "direct"),
                ("LARP_KEYBOARD_DRIVING", "1"),
                ("LARP_VEHICLE_AUTO_CENTER", "auto"),
            ],
        ),
        (
            Controls::Xbox,
            &[("LARP_CONTROLS", "pad"), ("LARP_PROMPTS", "xbox")],
        ),
        (
            Controls::PlayStation,
            &[
                ("LARP_CONTROLS", "pad"),
                ("LARP_PROMPTS", "playstation"),
                ("LARP_DS_TRIGGERS", "1"),
            ],
        ),
    ],
    shader_heap_command: Some("nv-profile"),
    skip_intro: &["-skipToIIS"],
    clear_on_version_change: &[],
    first_run_folder: "pipelines",
    broken_versions: &["2026.12.05"],
    prebuilt: Some(Prebuilt {
        tag: "2026.12.05.3",
        url: "https://pub-da8e4edb40894fb6b3e26e9cdffb1688.r2.dev/larp/{tag}/larp-win64.zip",
        asset: "larp-win64.zip",
        sha256: "3b52013c4a48c7a4df31032da8358b23bdf798f12def71d2b099cadfe11ed9ac",
        replacements: "bin/shader-replace",
    }),
    base_env: &[],
    game_dir_var: None,
    collapse_fix: Some(COLLAPSE_FIX),
    shaders_first: None,
    switches: &[
        "LARP_RT",
        "LARP_ULTRAWIDE",
        "LARP_WEATHER_FIX",
        "LARP_VSYNC",
        "LARP_NO_TEARING",
        "LARP_ASYNC_COMPUTE",
        "LARP_DSTORAGE_WORKERS",
        "LARP_LAZY_PIPELINES",
    ],
};

const MANDY: Profile = Profile {
    id: "mandy",
    program: "leonida",
    prefix: "LEONIDA_",
    cache_var: "LEONIDA_CACHE_DIR",
    data_var: "LEONIDA_DATA_DIR",
    frame_rate_var: "LEONIDA_FRAME_RATE",
    default_frame_rate: 60,
    dlss_model_var: "LEONIDA_DLSS_PRESET",
    fsr_exposure_off: ("LEONIDA_FSR_AUTO_EXPOSURE", "0"),
    shader_wait: ("LEONIDA_PIPELINE_WAIT_MS", "8"),
    beside_program: &[("LEONIDA_DLSS_PATH", "dlss"), ("LEONIDA_FSR_PATH", "fsr")],
    kits: &[
        ("LEONIDA_DLSS_PATH", "dlss", "nvngx_dlss.dll"),
        ("LEONIDA_FSR_PATH", "fsr", "amd_fidelityfx_loader_dx12.dll"),
        ("LEONIDA_XESS_PATH", "xess", "libxess_fg.dll"),
        ("LEONIDA_SDL_PATH", "sdl", "SDL3.dll"),
        ("LEONIDA_LATEWARP_DIR", "dlss", "nvngx_latewarp.dll"),
    ],
    streamline_var: Some("LEONIDA_STREAMLINE_DIR"),
    mfg_var: Some("LEONIDA_MFG_UNLOCKER"),
    bindings_var: None,
    controls_ini_var: Some("LEONIDA_CONTROLS_INI"),
    mods_var: Some("LEONIDA_MODS"),
    replacements: None,
    stream_budget: "--stream-budget",
    controls: &[
        (
            Controls::Keyboard,
            &[
                ("LEONIDA_CONTROLS", "mnk"),
                ("LEONIDA_PROMPTS", "keys"),
                ("LEONIDA_MOUSE_CAMERA", "direct"),
                ("LEONIDA_KEYBOARD_DRIVING", "1"),
                ("LEONIDA_VEHICLE_AUTO_CENTER", "auto"),
            ],
        ),
        (
            Controls::Xbox,
            &[("LEONIDA_CONTROLS", "pad"), ("LEONIDA_PROMPTS", "xbox")],
        ),
        (
            Controls::PlayStation,
            &[
                ("LEONIDA_CONTROLS", "pad"),
                ("LEONIDA_PROMPTS", "playstation"),
                ("LEONIDA_DS_TRIGGERS", "1"),
            ],
        ),
    ],
    shader_heap_command: Some("nv-profile"),
    skip_intro: &["-skipToIIS"],
    clear_on_version_change: &[],
    first_run_folder: "pipelines",
    broken_versions: &[],
    prebuilt: None,
    base_env: &[
        ("LEONIDA_LOG", "info"),
        ("NO_COLOR", "1"),
        ("MANDY_LAUNCHER", "1"),
        ("LEONIDA_ONLINE_READS", "1"),
    ],
    game_dir_var: Some("LEONIDA_GAME_DIR"),
    collapse_fix: None,
    shaders_first: Some(ShadersFirst {
        command: "first-start",
        done_flag: "--first-start-tried",
    }),
    switches: &[
        "LEONIDA_ULTRAWIDE",
        "LEONIDA_WEATHER_FIX",
        "LEONIDA_VSYNC",
        "LEONIDA_NO_TEARING",
        "LEONIDA_DSTORAGE_WORKERS",
    ],
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Controls {
    #[default]
    Auto,
    Keyboard,
    Xbox,
    #[serde(rename = "playstation")]
    PlayStation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Options {
    pub dlss_model: Option<DlssModel>,
    pub fsr_auto_exposure: bool,
    pub smooth_shaders: bool,
    pub frame_rate: Option<u32>,
    pub stream_budget: bool,
    pub skip_intro: bool,
    pub controls: Controls,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            dlss_model: None,
            fsr_auto_exposure: true,
            smooth_shaders: false,
            frame_rate: None,
            stream_budget: false,
            skip_intro: true,
            controls: Controls::Auto,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum DlssModel {
    J,
    K,
    L,
    M,
}

impl DlssModel {
    fn letter(self) -> &'static str {
        match self {
            DlssModel::J => "J",
            DlssModel::K => "K",
            DlssModel::L => "L",
            DlssModel::M => "M",
        }
    }
}

pub(crate) const FRAME_RATES: &[u32] = &[30, 40, 60, 120];

pub(crate) const SMALL_CARD_GB: f64 = 10.0;

pub(crate) fn switch_word(value: &str) -> bool {
    matches!(
        bare_value(value).to_ascii_lowercase().as_str(),
        "0" | "1" | "true" | "false" | "on" | "off"
    )
}

pub(crate) fn frame_rate_of(value: &str) -> Option<u32> {
    bare_value(value)
        .parse::<u32>()
        .ok()
        .filter(|fps| FRAME_RATES.contains(fps))
}

type Said = std::collections::HashMap<
    (PathBuf, u64, Option<std::time::SystemTime>),
    std::collections::HashMap<String, bool>,
>;

pub(crate) fn program_says(exe: &Path, words: &[&str]) -> Option<Vec<bool>> {
    static SAID: std::sync::Mutex<Option<Said>> = std::sync::Mutex::new(None);
    let meta = std::fs::metadata(exe).ok()?;
    let stamp = (exe.to_path_buf(), meta.len(), meta.modified().ok());
    let known = |said: &std::collections::HashMap<String, bool>| -> Option<Vec<bool>> {
        words.iter().map(|w| said.get(*w).copied()).collect()
    };
    if let Some(found) = SAID
        .lock()
        .unwrap()
        .get_or_insert_with(Default::default)
        .get(&stamp)
        .and_then(known)
    {
        return Some(found);
    }
    let bytes = std::fs::read(exe).ok()?;
    let finder = aho_corasick::AhoCorasick::new(words).ok()?;
    let mut seen = vec![false; words.len()];
    for hit in finder.find_overlapping_iter(&bytes) {
        seen[hit.pattern().as_usize()] = true;
    }
    let mut cache = SAID.lock().unwrap();
    let said = cache
        .get_or_insert_with(Default::default)
        .entry(stamp)
        .or_default();
    for (word, found) in words.iter().zip(&seen) {
        said.insert((*word).to_owned(), *found);
    }
    Some(seen)
}

pub(crate) fn safe_switch(name: &str, value: &str) -> bool {
    let name = name.trim().to_ascii_uppercase();
    let value = bare_value(value);
    if value.is_empty() || (name.ends_with("_UNLOCKER") && switch_word(value)) {
        return true;
    }
    let names_a_program = name.ends_with("_DLL")
        || name.ends_with("_UNLOCKER")
        || value.to_ascii_lowercase().ends_with(".dll");
    let points_at_files = names_a_program
        || ["_PATH", "_DIR", "_HOME", "_CONFIG", "_REPLACE", "_FILE"]
            .iter()
            .any(|end| name.ends_with(end));
    if value
        .split(';')
        .any(|part| outside_this_pc(bare_value(part), points_at_files))
    {
        return false;
    }
    !names_a_program || Path::new(value).is_file()
}

fn bare_value(value: &str) -> &str {
    value.trim().trim_matches('"').trim()
}

const FOLDERS_SET_BY_DVR: &[&str] = &[
    "_DATA_DIR",
    "_CACHE_DIR",
    "_GAME_DIR",
    "_HOME",
    "_DATA_ROOT",
];

pub(crate) fn importable_switch(name: &str, value: &str, profile: Option<&Profile>) -> bool {
    let plain = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
    if !plain || bare_value(value).is_empty() || value.contains(['\n', '\r', '\0']) {
        return false;
    }
    if FOLDERS_SET_BY_DVR.iter().any(|end| name.ends_with(end)) {
        return false;
    }
    if let Some(profile) = profile {
        let word = profile.mfg_var == Some(name) && switch_word(value);
        if !name.starts_with(profile.prefix) || (profile.sets_itself(name) && !word) {
            return false;
        }
    }
    safe_switch(name, value)
}

#[cfg(test)]
#[test]
fn imported_switches_leave_dvrs_own_settings_and_folders_alone() {
    let larp = &PROFILES[0];
    assert!(importable_switch("LARP_TRAINER", "1", Some(larp)));
    assert!(!importable_switch("LARP_FRAME_RATE", "40", Some(larp)));
    assert!(!importable_switch("LARP_FRAME_RATE", "60", Some(larp)));
    for word in ["1", "0", "On", "off", "TRUE", "\"false\""] {
        assert!(
            importable_switch("LARP_MFG_UNLOCKER", word, Some(larp)),
            "{word}"
        );
    }
    let real = std::env::current_exe().unwrap();
    for value in [real.to_string_lossy().into_owned(), "yes".to_owned()] {
        assert!(
            !importable_switch("LARP_MFG_UNLOCKER", &value, Some(larp)),
            "{value}"
        );
    }
    for name in [
        "LARP_CACHE_DIR",
        "LARP_DATA_DIR",
        "LARP_GAME_DIR",
        "LARP_DLSS_PATH",
        "LARP_PROMPTS",
        "LARP_DS_TRIGGERS",
        "LARP_CONTROLS_INI",
        "LARP_MNK_BINDINGS",
        "LARP_MODS_DIR",
        "LARP_SHADER_REPLACE",
        "LARP_DLSS_PRESET",
    ] {
        assert!(!importable_switch(name, "1", Some(larp)), "{name}");
    }
    assert!(!importable_switch("VICTORY_TRAINER", "1", Some(larp)));
    assert!(importable_switch("VICTORY_TRAINER", "1", None));
    assert!(!importable_switch("VICTORY_HOME", "C:\\v", None));
    assert!(!importable_switch("VICTORY_DATA_DIR", "C:\\v", None));
    assert!(!importable_switch("larp_trainer", "1", Some(larp)));
    assert!(!importable_switch("LARP_TRAINER", " ", Some(larp)));
    assert!(!importable_switch(
        "LARP_TRAINER",
        "1\nLARP_X=2",
        Some(larp)
    ));
    assert!(importable_switch("LARP_DITTOSR_PATH", "D:\\sr", Some(larp)));
    assert!(!importable_switch(
        "LARP_DITTOSR_PATH",
        "\\\\203.0.113.5\\s",
        Some(larp)
    ));
    assert!(!importable_switch(
        "LARP_MFG_UNLOCKER_DLL",
        "C:\\nowhere\\MFGUnlocker.dll",
        Some(larp)
    ));
}

fn outside_this_pc(value: &str, points_at_files: bool) -> bool {
    let separator = |c: char| c == '\\' || c == '/';
    let mut chars = value.chars();
    let first = chars.next().is_some_and(separator);
    let second = chars.next().is_some_and(separator);
    (first && second)
        || value.replace('/', "\\").starts_with("\\??\\")
        || (points_at_files && (value.contains("://") || (cfg!(windows) && first)))
}

#[cfg(test)]
#[test]
fn switches_never_load_files_from_the_network() {
    assert!(safe_switch("LARP_FRAME_RATE", "60"));
    assert!(safe_switch("LARP_LOG", "info"));
    for (name, value) in [
        ("LARP_MFG_UNLOCKER", "\\\\203.0.113.5\\s\\MFGUnlocker.dll"),
        ("LARP_MFG_UNLOCKER", "/\\203.0.113.5\\s\\MFGUnlocker.dll"),
        (
            "LARP_MFG_UNLOCKER",
            "\\??\\UNC\\203.0.113.5\\s\\MFGUnlocker.dll",
        ),
        ("VICTORY_FSR_DLL", "//203.0.113.5/s/fsr.dll"),
        ("VICTORY_FSR_DLL", "\\/203.0.113.5/s/fsr.dll"),
        ("LARP_STREAMLINE_DIR", "\\\\?\\UNC\\host\\share"),
        ("LARP_STREAMLINE_DIR", "/\\h\\s"),
        ("LARP_STREAMLINE_DIR", "\\\\.\\UNC\\host\\share"),
        ("LARP_SDL_PATH", "/\\203.0.113.5\\s"),
        ("LARP_SDL_PATH", "\\/203.0.113.5/s"),
        ("LARP_SDL_PATH", "\\??\\UNC\\203.0.113.5\\s"),
        ("LARP_SDL_PATH", "/??/UNC/203.0.113.5/s"),
        ("LARP_DLSS_PATH", "https://example.com/dlss"),
        ("LARP_DLSS_PATH", "D:\\kits;\\\\203.0.113.5\\s"),
        ("LARP_DLSS_PATH", "\"\\\\203.0.113.5\\s\""),
        ("LARP_DLSS_PATH", "  //203.0.113.5/s"),
        ("VICTORY_STREAMLINE_DIR", "/\\203.0.113.5\\s"),
        ("VICTORY_STREAMLINE_DIR", "\\\\203.0.113.5\\s"),
        ("VICTORY_HOME", "\\\\203.0.113.5\\home"),
        ("VICTORY_HOME", "/\\203.0.113.5\\home"),
        ("VICTORY_CONFIG", "\\/203.0.113.5/victory.ini"),
        ("VICTORY_CONFIG", "\\??\\UNC\\203.0.113.5\\s\\victory.ini"),
        ("LARP_SHADERS", "\\\\203.0.113.5\\s"),
        ("LARP_SHADERS", "/\\203.0.113.5\\s"),
        ("LARP_SHADERS", "\\??\\UNC\\203.0.113.5\\s"),
        ("VICTORY_FSR_DLL", "C:\\nowhere\\fsr.dll"),
    ] {
        assert!(!safe_switch(name, value), "{name}={value}");
    }
    #[cfg(windows)]
    for (name, value) in [
        ("VICTORY_HOME", "\\203.0.113.5\\home"),
        ("VICTORY_CONFIG", "/victory.ini"),
        ("LARP_SDL_PATH", "\\s"),
    ] {
        assert!(!safe_switch(name, value), "{name}={value}");
    }
    for (name, value) in [
        ("LARP_CACHE_DIR", "D:\\Games\\cache"),
        ("LARP_CACHE_DIR", "D:/Games/cache"),
        ("VICTORY_HOME", "C:\\Users\\player\\Victory"),
        ("LARP_DLSS_PATH", "dlss"),
        ("LARP_LOG", "info"),
    ] {
        assert!(safe_switch(name, value), "{name}={value}");
    }
    let real = std::env::current_exe().unwrap();
    assert!(safe_switch("LARP_MFG_UNLOCKER", &real.to_string_lossy()));
    for (name, value) in [
        ("LARP_MFG_UNLOCKER", "1"),
        ("LARP_MFG_UNLOCKER", " Off "),
        ("LARP_MFG_UNLOCKER", "\"true\""),
    ] {
        assert!(safe_switch(name, value), "{name}={value}");
    }
    for (name, value) in [
        ("LARP_MFG_UNLOCKER", "yes"),
        ("LARP_MFG_UNLOCKER", "1.dll"),
        ("LARP_MFG_UNLOCKER_DLL", "1"),
        ("VICTORY_FSR_DLL", "on"),
    ] {
        assert!(!safe_switch(name, value), "{name}={value}");
    }
}
const STREAM_SHARE: f64 = 0.27;
const LARP_STREAM_FLOOR_MB: u32 = 2400;
pub(crate) const COLLAPSE_FIX: &str = "LARP_RESIDENCY_ALIAS_POOL";
const OF_THE_NATIVE_ENGINE: &str = "pc";

pub(crate) fn title_arg(arg: &str) -> bool {
    PROFILES
        .iter()
        .any(|profile| profile.skip_intro.contains(&arg))
}

pub(crate) fn stray_paths(args: &[String]) -> Vec<usize> {
    let end = args
        .iter()
        .position(|arg| arg == "--")
        .unwrap_or(args.len());
    let takes_value = |word: &str| {
        word.starts_with("--") && !word.contains('=') && !matches!(word, "--strict" | "--execute")
    };
    (0..end)
        .filter(|&at| looks_like_path(&args[at]) && (at == 0 || !takes_value(&args[at - 1])))
        .collect()
}

fn looks_like_path(word: &str) -> bool {
    let word = word.trim().trim_matches('"');
    let bytes = word.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    drive || word.starts_with("\\\\")
}

pub(crate) fn for_program(exe: &Path) -> Option<&'static Profile> {
    let stem = exe.file_stem()?.to_str()?;
    PROFILES
        .iter()
        .find(|profile| profile.program.eq_ignore_ascii_case(stem))
        .or_else(|| PROFILES.iter().find(|profile| is_fork_of(exe, profile)))
}

fn is_fork_of(exe: &Path, profile: &Profile) -> bool {
    mentions(exe, profile.data_var)
}

pub(crate) fn knows_collapse_fix(exe: &Path) -> bool {
    mentions(exe, COLLAPSE_FIX)
}

fn mentions(exe: &Path, needle: &'static str) -> bool {
    use std::collections::HashMap;
    use std::sync::Mutex;
    type Seen = HashMap<(PathBuf, u64, Option<std::time::SystemTime>, &'static str), bool>;
    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
    let Ok(meta) = std::fs::metadata(exe) else {
        return false;
    };
    if !meta.is_file() || meta.len() > 512 * 1024 * 1024 {
        return false;
    }
    let key = (exe.to_path_buf(), meta.len(), meta.modified().ok(), needle);
    if let Some(&known) = SEEN
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .get(&key)
    {
        return known;
    }
    let found = std::fs::read(exe).is_ok_and(|bytes| {
        let needle = needle.as_bytes();
        bytes.windows(needle.len()).any(|w| w == needle)
    });
    SEEN.lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(key, found);
    found
}

pub(crate) fn switches_in(exe: &Path) -> Option<Vec<&'static str>> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    type Seen = HashMap<(PathBuf, u64, Option<std::time::SystemTime>), Vec<&'static str>>;
    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
    let meta = std::fs::metadata(exe).ok()?;
    if !meta.is_file() || meta.len() > 512 * 1024 * 1024 {
        return None;
    }
    let key = (exe.to_path_buf(), meta.len(), meta.modified().ok());
    let mut seen = SEEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(found) = seen.get_or_insert_with(HashMap::new).get(&key) {
        return Some(found.clone());
    }
    let bytes = std::fs::read(exe).ok()?;
    let found: Vec<&'static str> = PROFILES
        .iter()
        .flat_map(|profile| profile.switches.iter().copied())
        .filter(|name| bytes.windows(name.len()).any(|w| w == name.as_bytes()))
        .collect();
    seen.get_or_insert_with(HashMap::new)
        .insert(key, found.clone());
    Some(found)
}

#[test]
fn port_options_offer_only_the_switches_the_program_reads() {
    let dir = std::env::temp_dir().join(format!("vil-switches-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let vodka = dir.join("vodka.exe");
    std::fs::write(
        &vodka,
        b"MZ LARP_DATA_DIR LARP_RTLARP_ULTRAWIDE LARP_WEATHER_FIX LARP_VSYNC LARP_NO_TEARING LARP_ASYNC_COMPUTE LARP_DSTORAGE_WORKERS LARP_LAZY_PIPELINES",
    )
    .unwrap();
    let cnf = dir.join("larp.exe");
    std::fs::write(&cnf, b"MZ LARP_DATA_DIR LARP_RT LARP_NO_TEARING").unwrap();
    assert_eq!(switches_in(&vodka).unwrap(), LARP.switches);
    let mandy = dir.join("leonida.exe");
    std::fs::write(
        &mandy,
        b"MZ LEONIDA_DATA_DIR LEONIDA_ULTRAWIDE LEONIDA_VSYNC",
    )
    .unwrap();
    assert_eq!(
        switches_in(&mandy).unwrap(),
        ["LEONIDA_ULTRAWIDE", "LEONIDA_VSYNC"]
    );
    assert_eq!(switches_in(&cnf).unwrap(), ["LARP_RT", "LARP_NO_TEARING"]);
    assert_eq!(switches_in(&dir.join("missing.exe")), None);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_renamed_fork_of_larp_is_larp() {
    let dir = std::env::temp_dir().join(format!("vil-fork-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let fork = dir.join("vodka.exe");
    std::fs::write(&fork, b"MZ...reads LARP_DATA_DIR at start...").unwrap();
    let other = dir.join("victory.exe");
    std::fs::write(&other, b"MZ...reads VICTORY_DATA_DIR...").unwrap();
    assert_eq!(for_program(&fork).map(|p| p.id), Some("larp"));
    assert!(for_program(&other).is_none());
    assert!(for_program(&dir.join("missing.exe")).is_none());
    let renamed = dir.join("my-build.exe");
    std::fs::write(&renamed, b"MZ...reads LEONIDA_DATA_DIR at start...").unwrap();
    assert_eq!(for_program(&renamed).map(|p| p.id), Some("mandy"));
    assert_eq!(
        for_program(&dir.join("leonida.exe")).map(|p| p.id),
        Some("mandy")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

pub(crate) fn has_compiled_replacements(dir: &Path) -> bool {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            e.path()
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("dxil"))
        })
}

pub(crate) fn checksum_matches(prebuilt: &Prebuilt, digest: &str) -> bool {
    digest.trim().eq_ignore_ascii_case(prebuilt.sha256)
}

pub(crate) fn install_replacements(
    prebuilt: &Prebuilt,
    zip: &Path,
    digest: &str,
    dest: &Path,
) -> Result<usize, String> {
    if !checksum_matches(prebuilt, digest) {
        return Err(format!(
            "{} does not match its SHA-256 checksum, so it was not used",
            prebuilt.asset
        ));
    }
    let file = std::fs::File::open(zip).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    let part = dest.with_extension("part");
    let _ = std::fs::remove_dir_all(&part);
    let prefix = Path::new(prebuilt.replacements);
    let result = (|| {
        let mut count = 0;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).map_err(|error| error.to_string())?;
            let Some(name) = entry.enclosed_name() else {
                continue;
            };
            let Ok(relative) = name.strip_prefix(prefix) else {
                continue;
            };
            if entry.is_dir() || relative.as_os_str().is_empty() {
                continue;
            }
            let to = part.join(relative);
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            }
            let mut out = std::fs::File::create(&to).map_err(|error| error.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|error| error.to_string())?;
            count += 1;
        }
        if !has_compiled_replacements(&part) {
            return Err(format!(
                "{} has no compiled replacement shaders in {}",
                prebuilt.asset, prebuilt.replacements
            ));
        }
        if dest.exists() {
            std::fs::remove_dir_all(dest).map_err(|error| error.to_string())?;
        }
        std::fs::rename(&part, dest).map_err(|error| error.to_string())?;
        Ok(count)
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&part);
    }
    result
}

pub(crate) struct Folders<'a> {
    pub cache: &'a Path,
    pub data: &'a Path,
    pub replacements: &'a [PathBuf],
    pub kits: Option<&'a Path>,
    pub streamline: Option<&'a Path>,
    pub bindings: Option<&'a Path>,
    pub controls: Option<&'a Path>,
    pub mods: Option<&'a Path>,
}

impl Profile {
    pub(crate) fn sets_itself(&self, name: &str) -> bool {
        let own = [
            Some(self.cache_var),
            Some(self.data_var),
            Some(self.frame_rate_var),
            Some(self.dlss_model_var),
            Some(self.fsr_exposure_off.0),
            Some(self.shader_wait.0),
            self.streamline_var,
            self.mfg_var,
            self.bindings_var,
            self.controls_ini_var,
            self.mods_var,
            self.replacements.map(|(var, _)| var),
            self.game_dir_var,
        ];
        own.contains(&Some(name))
            || self.beside_program.iter().any(|(var, _)| *var == name)
            || self.kits.iter().any(|(var, _, _)| *var == name)
            || self
                .controls
                .iter()
                .any(|(_, vars)| vars.iter().any(|(var, _)| *var == name))
    }

    pub(crate) fn folder_for(&self, var: &str, exe: &Path, kits: Option<&Path>) -> Option<PathBuf> {
        let dir = exe.parent().unwrap_or(Path::new("."));
        if let Some(beside) = self
            .beside_program
            .iter()
            .filter(|(name, _)| *name == var)
            .map(|(_, folder)| dir.join(folder))
            .find(|path| path.is_dir())
        {
            return Some(beside);
        }
        let kits = kits?;
        self.kits
            .iter()
            .filter(|(name, _, marker)| *name == var && !dir.join(marker).is_file())
            .map(|(_, folder, marker)| (kits.join(folder), marker))
            .filter(|(path, marker)| path.join(marker).is_file())
            .map(|(path, _)| path)
            .next_back()
    }

    pub(crate) fn dlss_folder_var(&self) -> &'static str {
        self.kits
            .iter()
            .find(|(_, _, marker)| *marker == "nvngx_dlss.dll")
            .map_or("LARP_DLSS_PATH", |(var, _, _)| *var)
    }

    pub(crate) fn makes_shaders_first(&self, exe: &Path) -> Option<&ShadersFirst> {
        self.shaders_first
            .as_ref()
            .filter(|first| mentions(exe, first.command))
    }

    pub(crate) fn shaders_done_flag(&self, exe: &Path) -> Option<&'static str> {
        self.shaders_first
            .as_ref()
            .map(|first| first.done_flag)
            .filter(|flag| mentions(exe, flag.trim_start_matches('-')))
    }

    pub(crate) fn offered_prebuilt(&self) -> Option<&Prebuilt> {
        self.prebuilt.as_ref().filter(|_| OFFER_PREBUILT)
    }

    pub(crate) fn stream_budget_mb(&self, vram_gb: Option<f64>) -> Option<u32> {
        let gb = vram_gb.filter(|gb| *gb > 0.0 && *gb < SMALL_CARD_GB)?;
        Some((gb * 1024.0 * STREAM_SHARE / 100.0).floor() as u32 * 100)
            .filter(|mb| *mb >= LARP_STREAM_FLOOR_MB)
    }

    pub(crate) fn shader_heap_mb(vram_gb: Option<f64>) -> u32 {
        if vram_gb.is_some_and(|gb| gb >= 11.0) {
            2048
        } else {
            1024
        }
    }

    pub(crate) fn is_broken(&self, version: &str) -> bool {
        self.broken_versions.contains(&version.trim())
    }

    pub(crate) fn replacements_for(&self, exe: &Path, others: &[PathBuf]) -> Option<PathBuf> {
        let (_, folder) = self.replacements?;
        let at = exe.parent()?;
        let places: Vec<PathBuf> = [Some(at), at.parent().and_then(Path::parent)]
            .into_iter()
            .flatten()
            .map(|dir| dir.join(folder))
            .chain(others.iter().cloned())
            .collect();
        places
            .iter()
            .find(|dir| has_compiled_replacements(dir))
            .or_else(|| places.iter().find(|dir| dir.is_dir()))
            .cloned()
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn command(
        &self,
        exe: &Path,
        game_exe: &Path,
        series_s: bool,
        vram_gb: Option<f64>,
        options: Options,
        folders: &Folders,
        switches: &str,
        args: &[String],
    ) -> Command {
        let mut command = Command::new(exe);
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with(self.prefix) {
                command.env_remove(name);
            }
        }
        command.env("VICEMODS_PLAY_MODE", "clean");
        command
            .env(self.cache_var, folders.cache)
            .env(self.data_var, folders.data);
        for (name, value) in self.base_env {
            command.env(name, value);
        }
        if let (Some(var), Some(game_dir)) = (self.game_dir_var, game_exe.parent()) {
            command.env(var, game_dir);
        }
        if let Some(fps) = options.frame_rate.filter(|fps| FRAME_RATES.contains(fps)) {
            command.env(self.frame_rate_var, fps.to_string());
        }
        if let Some(model) = options.dlss_model {
            command.env(self.dlss_model_var, model.letter());
        }
        let reads = |name: &'static str| !exe.is_file() || mentions(exe, name);
        if !options.fsr_auto_exposure && reads(self.fsr_exposure_off.0) {
            command.env(self.fsr_exposure_off.0, self.fsr_exposure_off.1);
        }
        if options.smooth_shaders && reads(self.shader_wait.0) {
            command.env(self.shader_wait.0, self.shader_wait.1);
        }
        let dir = exe.parent().unwrap_or(Path::new("."));
        let mut set: Vec<&str> = Vec::new();
        for (var, folder) in self.beside_program {
            let path = dir.join(folder);
            if path.is_dir() {
                command.env(var, path);
                set.push(var);
            }
        }
        if let Some(kits) = folders.kits {
            for (var, folder, marker) in self.kits {
                if set.contains(var) || dir.join(marker).is_file() {
                    continue;
                }
                let path = kits.join(folder);
                if path.join(marker).is_file() {
                    command.env(var, path);
                }
            }
        }
        if let (Some(var), Some(streamline)) = (self.streamline_var, folders.streamline) {
            command.env(var, streamline);
        }
        if let Some(var) = self.mfg_var.filter(|_| folders.streamline.is_some()) {
            let unlocker = dir.join("mfg").join("MFGUnlocker.dll");
            if unlocker.is_file() {
                command.env(var, unlocker);
            }
        }
        if let (Some((var, _)), Some(found)) = (
            self.replacements,
            self.replacements_for(exe, folders.replacements),
        ) {
            command.env(var, found);
        }
        if let Some((_, vars)) = self.controls.iter().find(|(c, _)| *c == options.controls) {
            for (name, value) in *vars {
                if crate::controls_preset::reads(exe, name) {
                    command.env(name, value);
                }
            }
        }
        for (var, path) in [
            (self.bindings_var, folders.bindings),
            (self.controls_ini_var, folders.controls),
            (self.mods_var, folders.mods),
        ] {
            if let (Some(var), Some(path)) = (var, path) {
                if safe_switch(var, &path.to_string_lossy()) && path.exists() {
                    command.env(var, path);
                }
            }
        }
        if let Some(fix) = self.collapse_fix {
            if vram_gb.is_some_and(|gb| gb > 0.0 && gb < SMALL_CARD_GB) && mentions(exe, fix) {
                command.env(fix, "1");
            }
        }
        for line in switches.lines() {
            if let Some((name, value)) = line.trim().split_once('=') {
                let name = name.trim();
                if name.starts_with(self.prefix)
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
                    && safe_switch(name, value)
                {
                    command.env(name, value.trim());
                }
            }
        }
        command.current_dir(dir);
        command
            .arg("run")
            .arg(game_exe)
            .arg("--execute")
            .args(["--console", if series_s { "series-s" } else { "series-x" }]);
        let stray = stray_paths(args);
        let args: Vec<String> = args
            .iter()
            .enumerate()
            .filter(|(at, _)| !stray.contains(at))
            .map(|(_, arg)| arg.clone())
            .collect();
        let split = args.iter().position(|arg| arg == "--");
        let (run_args, title_args) = match split {
            Some(at) => (&args[..at], &args[at + 1..]),
            None => (&args[..], &[][..]),
        };
        let ours = options
            .stream_budget
            .then(|| self.stream_budget_mb(vram_gb))
            .flatten();
        let (run_args, budget) = self.budget_args(run_args, ours);
        if let Some(mb) = budget {
            command.arg(self.stream_budget).arg(mb.to_string());
        }
        let (stray, run_args): (Vec<&String>, Vec<&String>) = run_args
            .into_iter()
            .partition(|arg| self.skip_intro.contains(&arg.as_str()));
        command.args(run_args);
        let skip = if options.skip_intro || !stray.is_empty() {
            self.skip_intro
        } else {
            &[]
        };
        if !skip.is_empty() || !title_args.is_empty() {
            command.arg("--").args(skip).args(title_args);
        }
        command
    }

    fn budget_args<'a>(
        &self,
        run_args: &'a [String],
        ours: Option<u32>,
    ) -> (Vec<&'a String>, Option<u32>) {
        let flag = self.stream_budget;
        let at = run_args.iter().position(|arg| {
            arg == flag
                || arg
                    .strip_prefix(flag)
                    .is_some_and(|rest| rest.starts_with('='))
        });
        let Some(at) = at else {
            return (run_args.iter().collect(), ours);
        };
        let joined = run_args[at] != flag;
        let value = if joined {
            run_args[at].split_once('=').map(|(_, value)| value)
        } else {
            run_args.get(at + 1).map(String::as_str)
        };
        let theirs = value.and_then(|value| value.trim().parse::<u32>().ok());
        match (ours, theirs) {
            (Some(mb), Some(given)) if mb < given => {
                let taken = if joined { 1 } else { 2 };
                let kept = run_args
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| *index < at || *index >= at + taken)
                    .map(|(_, arg)| arg)
                    .collect();
                (kept, Some(mb))
            }
            _ => (run_args.iter().collect(), None),
        }
    }

    pub(crate) fn clear_for_version(
        &self,
        cache: &Path,
        version: &str,
    ) -> std::io::Result<Vec<PathBuf>> {
        let note = cache.join("launcher-version.txt");
        let version = version.trim();
        let last = std::fs::read_to_string(&note).ok();
        let mut cleared = Vec::new();
        if last.as_deref().is_some_and(|last| last.trim() != version) {
            for folder in self.clear_on_version_change {
                let dir = cache.join(folder);
                if dir.starts_with(cache) && dir.is_dir() {
                    std::fs::remove_dir_all(&dir)?;
                    cleared.push(dir);
                }
            }
        }
        if last.as_deref().map(str::trim) != Some(version) {
            std::fs::create_dir_all(cache)?;
            std::fs::write(&note, version)?;
        }
        Ok(cleared)
    }

    pub(crate) fn first_run(&self, cache: &Path) -> bool {
        std::fs::read_dir(cache.join(self.first_run_folder)).map_or(true, |entries| {
            entries
                .flatten()
                .all(|entry| entry.file_name() == OF_THE_NATIVE_ENGINE)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn larp() -> &'static Profile {
        for_program(Path::new("x/release/LARP.exe")).unwrap()
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vil-profile-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn args(command: &Command) -> Vec<String> {
        command
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    fn env(command: &Command, name: &str) -> Option<Option<String>> {
        command
            .get_envs()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
    }

    #[test]
    fn the_collapse_fix_is_asked_for_on_small_cards_when_the_port_knows_it() {
        let root = temp("collapse-fix");
        let (cache, data) = (root.join("cache"), root.join("data"));
        let folders = Folders {
            cache: &cache,
            data: &data,
            replacements: &[],
            kits: None,
            streamline: None,
            bindings: None,
            controls: None,
            mods: None,
        };
        let game = Path::new("G:/game/title.exe");
        let knows = root.join("larp.exe");
        std::fs::write(&knows, b"MZ..LARP_DATA_DIR..LARP_RESIDENCY_ALIAS_POOL..").unwrap();
        let older = root.join("old").join("larp.exe");
        std::fs::create_dir_all(older.parent().unwrap()).unwrap();
        std::fs::write(&older, b"MZ..LARP_DATA_DIR..").unwrap();
        let run = |exe: &Path, vram: Option<f64>, switches: &str| {
            larp().command(
                exe,
                game,
                true,
                vram,
                Options::default(),
                &folders,
                switches,
                &[],
            )
        };
        let on = Some(Some("1".to_owned()));
        assert_eq!(env(&run(&knows, Some(8.0), ""), COLLAPSE_FIX), on);
        assert_eq!(
            env(&run(&knows, Some(7910.0 / 1024.0), ""), COLLAPSE_FIX),
            on
        );
        assert_eq!(env(&run(&knows, Some(12.0), ""), COLLAPSE_FIX), None);
        assert_eq!(env(&run(&knows, None, ""), COLLAPSE_FIX), None);
        assert_eq!(env(&run(&older, Some(8.0), ""), COLLAPSE_FIX), None);
        assert_eq!(
            env(
                &run(&knows, Some(8.0), "LARP_RESIDENCY_ALIAS_POOL=0"),
                COLLAPSE_FIX
            ),
            Some(Some("0".to_owned())),
            "the player's own switch wins"
        );
        assert!(knows_collapse_fix(&knows) && !knows_collapse_fix(&older));
        assert_eq!(for_program(&older).map(|p| p.id), Some("larp"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_game_path_left_in_the_launch_options_does_not_stop_the_port() {
        let root = temp("stray-path");
        let exe = root.join("vodka.exe");
        let (cache, data) = (root.join("cache"), root.join("data"));
        let folders = Folders {
            cache: &cache,
            data: &data,
            replacements: &[],
            kits: None,
            streamline: None,
            bindings: None,
            controls: None,
            mods: None,
        };
        let game = Path::new("C:/GTA6/GTA6.Xbox.v1.0.2.1/title.exe");
        let given: Vec<String> = [
            "C:\\GTA6\\GTA6.Xbox.v1.0.2.1",
            "--card-budget",
            "8192",
            "\"D:/Games/GTA6\"",
            "\\\\box\\games",
            "--strict",
            "E:\\GTA6",
            "-skipToIIS",
            "F:\\GTA6",
            "--save-dir",
            "E:\\saves",
            "--",
            "C:\\title-arg",
        ]
        .map(str::to_owned)
        .to_vec();
        assert_eq!(stray_paths(&given), [0, 3, 4, 6, 8]);
        let options = Options {
            skip_intro: false,
            ..Options::default()
        };
        let command = larp().command(&exe, game, false, None, options, &folders, "", &given);
        assert_eq!(
            args(&command)[3..],
            [
                "--console",
                "series-x",
                "--card-budget",
                "8192",
                "--strict",
                "--save-dir",
                "E:\\saves",
                "--",
                "-skipToIIS",
                "C:\\title-arg"
            ]
        );
        assert!(stray_paths(&["--fast".to_owned(), "series-s".to_owned()]).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_profile_is_chosen_by_its_programs_name() {
        assert_eq!(larp().id, "larp");
        assert!(for_program(Path::new("victory.exe")).is_none());
        let prebuilt = larp().prebuilt.as_ref().unwrap();
        assert!(prebuilt.url().contains("/larp/2026.12.05.3/larp-win64.zip"));
        assert_eq!(prebuilt.sha256.len(), 64);
        assert!(larp().is_broken("2026.12.05") && !larp().is_broken(prebuilt.tag));
        assert_eq!(larp().offered_prebuilt().is_some(), OFFER_PREBUILT);
    }

    #[test]
    fn larp_starts_as_its_own_launch_script_starts_it() {
        let root = temp("command");
        let bin = root.join("bin");
        std::fs::create_dir_all(bin.join("dlss")).unwrap();
        std::fs::create_dir_all(bin.join("shader-replace")).unwrap();
        let exe = bin.join("larp.exe");
        let (cache, data) = (root.join("cache"), root.join("data"));
        let folders = Folders {
            cache: &cache,
            data: &data,
            replacements: &[],
            kits: None,
            streamline: None,
            bindings: None,
            controls: None,
            mods: None,
        };
        let game = Path::new("G:/game/title.exe");
        let command = larp().command(
            &exe,
            game,
            false,
            None,
            Options::default(),
            &folders,
            "VICTORY_X=1\nLARP_LOG=info",
            &[],
        );
        assert_eq!(
            args(&command),
            [
                "run",
                &game.to_string_lossy(),
                "--execute",
                "--console",
                "series-x",
                "--",
                "-skipToIIS"
            ]
        );
        assert_eq!(
            env(&command, "VICEMODS_PLAY_MODE"),
            Some(Some("clean".into()))
        );
        assert_eq!(
            env(&command, "LARP_FRAME_RATE"),
            None,
            "the game's own F10 frame-rate cap stays free"
        );
        assert_eq!(env(&command, "LARP_LOG"), Some(Some("info".into())));
        assert!(env(&command, "VICTORY_X").is_none());
        assert!(env(&command, "LARP_DLSS_PATH").is_some());
        assert!(env(&command, "LARP_FSR_PATH").is_none());
        assert_eq!(
            env(&command, "LARP_SHADER_REPLACE"),
            Some(Some(
                bin.join("shader-replace").to_string_lossy().into_owned()
            ))
        );
        assert_eq!(command.get_current_dir(), Some(bin.as_path()));
        let options = Options {
            dlss_model: None,
            fsr_auto_exposure: true,
            smooth_shaders: false,
            frame_rate: Some(30),
            stream_budget: true,
            skip_intro: false,
            controls: Controls::Auto,
        };
        let own = ["--fast".to_owned(), "--".to_owned(), "-title".to_owned()];
        let command = larp().command(&exe, game, true, None, options, &folders, "", &own);
        assert_eq!(
            args(&command)[3..],
            ["--console", "series-s", "--fast", "--", "-title"]
        );
        let command = larp().command(&exe, game, true, Some(9.5), options, &folders, "", &own);
        assert_eq!(
            args(&command)[3..],
            [
                "--console",
                "series-s",
                "--stream-budget",
                "2600",
                "--fast",
                "--",
                "-title"
            ]
        );
        let command = larp().command(&exe, game, true, Some(8.0), options, &folders, "", &own);
        assert_eq!(
            args(&command)[3..],
            ["--console", "series-s", "--fast", "--", "-title"],
            "under larp's own floor DVR leaves the budget to the port"
        );
        assert_eq!(env(&command, "LARP_FRAME_RATE"), Some(Some("30".into())));
        let odd = Options {
            frame_rate: Some(7),
            ..options
        };
        let command = larp().command(&exe, game, true, None, odd, &folders, "", &[]);
        assert_eq!(env(&command, "LARP_FRAME_RATE"), None);
        let stray = ["-skipToIIS".to_owned(), "--fast".to_owned()];
        for skip_intro in [true, false] {
            let options = Options {
                skip_intro,
                ..Options::default()
            };
            let command = larp().command(&exe, game, false, None, options, &folders, "", &stray);
            let all = args(&command);
            let split = all.iter().position(|arg| arg == "--").unwrap();
            assert!(
                !all[..split].iter().any(|arg| arg == "-skipToIIS"),
                "{all:?}"
            );
            assert_eq!(all[split + 1..], ["-skipToIIS"], "{all:?}");
            assert!(all[..split].iter().any(|arg| arg == "--fast"));
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_stream_budget_is_lowered_only_above_the_ports_own_floor() {
        let p = larp();
        assert_eq!(p.stream_budget_mb(None), None);
        assert_eq!(p.stream_budget_mb(Some(0.0)), None);
        assert_eq!(p.stream_budget_mb(Some(4.0)), None);
        assert_eq!(p.stream_budget_mb(Some(6.0)), None);
        assert_eq!(
            p.stream_budget_mb(Some(7910.0 / 1024.0)),
            None,
            "the port picks 2380 MB by itself on this 7910 MiB card, and 2100 would starve it"
        );
        assert_eq!(p.stream_budget_mb(Some(8.0)), None);
        assert_eq!(p.stream_budget_mb(Some(9.0)), Some(2400));
        assert_eq!(p.stream_budget_mb(Some(9.5)), Some(2600));
        assert_eq!(p.stream_budget_mb(Some(9.9)), Some(2700));
        for tenths in 1..100 {
            let gb = f64::from(tenths) / 10.0;
            if let Some(mb) = p.stream_budget_mb(Some(gb)) {
                let the_ports_own = gb * 1024.0 * 0.83 / 3.0;
                assert!(
                    mb >= 2400 && f64::from(mb) < the_ports_own,
                    "{gb} GB: {mb} MB"
                );
            }
        }
        assert_eq!(p.stream_budget_mb(Some(10.0)), None);
        assert_eq!(p.stream_budget_mb(Some(12.0)), None);
        assert_eq!(p.stream_budget_mb(Some(24.0)), None);
        assert_eq!(Profile::shader_heap_mb(Some(8.0)), 1024);
        assert_eq!(Profile::shader_heap_mb(Some(11.9)), 2048);
        assert_eq!(Profile::shader_heap_mb(None), 1024);
        let root = temp("budget");
        let folders = Folders {
            cache: &root,
            data: &root,
            replacements: &[],
            kits: None,
            streamline: None,
            bindings: None,
            controls: None,
            mods: None,
        };
        let options = Options {
            stream_budget: true,
            ..Options::default()
        };
        let exe = root.join("larp.exe");
        let command = p.command(
            &exe,
            Path::new("g.exe"),
            true,
            Some(9.5),
            options,
            &folders,
            "",
            &[],
        );
        assert_eq!(args(&command)[5..7], ["--stream-budget", "2600"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn kits_fill_only_the_folders_the_build_does_not_carry() {
        let root = temp("kits");
        let bin = root.join("bin");
        let kits = root.join("kits");
        std::fs::create_dir_all(bin.join("dlss")).unwrap();
        std::fs::create_dir_all(bin.join("mfg")).unwrap();
        std::fs::write(bin.join("mfg").join("MFGUnlocker.dll"), b"x").unwrap();
        for (folder, marker) in [
            ("dlss", "nvngx_dlss.dll"),
            ("xess", "libxess.dll"),
            ("sdl", "SDL3.dll"),
        ] {
            std::fs::create_dir_all(kits.join(folder)).unwrap();
            std::fs::write(kits.join(folder).join(marker), b"x").unwrap();
        }
        let streamline = root.join("sl");
        let folders = Folders {
            cache: &root,
            data: &root,
            replacements: &[],
            kits: Some(&kits),
            streamline: Some(&streamline),
            bindings: None,
            controls: None,
            mods: None,
        };
        let exe = bin.join("vodka.exe");
        let command = larp().command(
            &exe,
            Path::new("G:/game/title.exe"),
            false,
            None,
            Options::default(),
            &folders,
            "",
            &[],
        );
        let env: std::collections::HashMap<String, String> = command
            .get_envs()
            .filter_map(|(k, v)| {
                Some((
                    k.to_string_lossy().into_owned(),
                    v?.to_string_lossy().into_owned(),
                ))
            })
            .collect();
        assert_eq!(
            env.get("LARP_DLSS_PATH").map(PathBuf::from),
            Some(bin.join("dlss"))
        );
        assert_eq!(
            env.get("LARP_XESS_PATH").map(PathBuf::from),
            Some(kits.join("xess"))
        );
        assert_eq!(
            env.get("LARP_SDL_PATH").map(PathBuf::from),
            Some(kits.join("sdl"))
        );
        assert!(!env.contains_key("LARP_FSR_PATH"));
        assert_eq!(
            env.get("LARP_STREAMLINE_DIR").map(PathBuf::from),
            Some(streamline.clone())
        );
        assert_eq!(
            env.get("LARP_MFG_UNLOCKER").map(PathBuf::from),
            Some(bin.join("mfg").join("MFGUnlocker.dll"))
        );
        std::fs::write(bin.join("SDL3.dll"), b"x").unwrap();
        let command = larp().command(
            &exe,
            Path::new("G:/game/title.exe"),
            false,
            None,
            Options::default(),
            &folders,
            "",
            &[],
        );
        assert!(!command.get_envs().any(|(k, _)| k == "LARP_SDL_PATH"));
    }

    #[test]
    fn the_dlss_folder_dvr_names_is_the_one_larp_is_started_with() {
        let root = temp("dlss-folder");
        let bin = root.join("bin");
        let kits = root.join("kits");
        std::fs::create_dir_all(&bin).unwrap();
        let exe = bin.join("vodka.exe");
        let folders = Folders {
            cache: &root,
            data: &root,
            replacements: &[],
            kits: Some(&kits),
            streamline: None,
            bindings: None,
            controls: None,
            mods: None,
        };
        let started = || {
            let command = larp().command(
                &exe,
                Path::new("G:/game/title.exe"),
                false,
                None,
                Options::default(),
                &folders,
                "",
                &[],
            );
            env(&command, "LARP_DLSS_PATH").flatten().map(PathBuf::from)
        };
        let named = || larp().folder_for("LARP_DLSS_PATH", &exe, Some(&kits));
        assert_eq!(named(), None);
        assert_eq!(started(), named());
        std::fs::create_dir_all(kits.join("dlss")).unwrap();
        std::fs::write(kits.join("dlss").join("nvngx_dlss.dll"), b"x").unwrap();
        assert_eq!(named(), Some(kits.join("dlss")));
        assert_eq!(started(), named());
        std::fs::write(bin.join("nvngx_dlss.dll"), b"x").unwrap();
        assert_eq!(named(), None);
        assert_eq!(started(), named());
        std::fs::remove_file(bin.join("nvngx_dlss.dll")).unwrap();
        std::fs::create_dir_all(bin.join("dlss")).unwrap();
        assert_eq!(named(), Some(bin.join("dlss")));
        assert_eq!(started(), named());
        assert_eq!(
            larp().folder_for("LARP_DLSS_PATH", &exe, None),
            Some(bin.join("dlss"))
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn controls_set_what_larps_own_launchers_set_under_the_players_switches() {
        let root = temp("controls");
        let folders = Folders {
            cache: &root,
            data: &root,
            replacements: &[],
            kits: None,
            streamline: None,
            bindings: None,
            controls: None,
            mods: None,
        };
        let exe = root.join("larp.exe");
        let start = |controls, switches: &str| {
            let options = Options {
                controls,
                ..Options::default()
            };
            larp().command(
                &exe,
                Path::new("g.exe"),
                false,
                None,
                options,
                &folders,
                switches,
                &[],
            )
        };
        let auto = start(Controls::Auto, "");
        assert!(env(&auto, "LARP_CONTROLS").is_none());
        let keys = start(Controls::Keyboard, "LARP_PROMPTS=xbox");
        assert_eq!(env(&keys, "LARP_CONTROLS"), Some(Some("mnk".into())));
        assert_eq!(env(&keys, "LARP_KEYBOARD_DRIVING"), Some(Some("1".into())));
        assert_eq!(env(&keys, "LARP_PROMPTS"), Some(Some("xbox".into())));
        let pad = start(Controls::PlayStation, "");
        assert_eq!(env(&pad, "LARP_CONTROLS"), Some(Some("pad".into())));
        assert_eq!(env(&pad, "LARP_PROMPTS"), Some(Some("playstation".into())));
        assert_eq!(env(&pad, "LARP_DS_TRIGGERS"), Some(Some("1".into())));
        let xbox = start(Controls::Xbox, "");
        assert_eq!(env(&xbox, "LARP_PROMPTS"), Some(Some("xbox".into())));
        assert!(env(&xbox, "LARP_DS_TRIGGERS").is_none());
        let old: Options = serde_json::from_str(r#"{"frame_rate":30}"#).unwrap();
        assert_eq!(old.controls, Controls::Auto);
        let ps: Options = serde_json::from_str(r#"{"controls":"playstation"}"#).unwrap();
        assert_eq!(ps.controls, Controls::PlayStation);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_found_programs_keys_and_mods_reach_it_under_the_players_switches() {
        let root = temp("keys");
        let bindings = root.join("bindings.ini");
        let controls = root.join("controls.ini");
        let mods = root.join("mods");
        std::fs::write(&bindings, "[keys]\njump = SPACE\n").unwrap();
        std::fs::write(&controls, "profile = classic\njump = B\n").unwrap();
        std::fs::create_dir_all(&mods).unwrap();
        let missing = root.join("gone.ini");
        let folders = Folders {
            cache: &root,
            data: &root,
            replacements: &[],
            kits: None,
            streamline: None,
            bindings: Some(&bindings),
            controls: Some(&controls),
            mods: Some(&mods),
        };
        let exe = root.join("vodka.exe");
        let start = |folders: &Folders, switches: &str| {
            larp().command(
                &exe,
                Path::new("g.exe"),
                false,
                None,
                Options::default(),
                folders,
                switches,
                &[],
            )
        };
        let command = start(&folders, "");
        let path = |p: &Path| Some(Some(p.to_string_lossy().into_owned()));
        assert_eq!(env(&command, "LARP_MNK_BINDINGS"), path(&bindings));
        assert_eq!(env(&command, "LARP_CONTROLS_INI"), path(&controls));
        assert_eq!(env(&command, "LARP_MODS_DIR"), path(&mods));
        let command = start(&folders, "LARP_MODS_DIR=D:\\mine");
        assert_eq!(
            env(&command, "LARP_MODS_DIR"),
            Some(Some("D:\\mine".into()))
        );
        let gone = Folders {
            bindings: Some(&missing),
            controls: None,
            mods: None,
            ..folders
        };
        let command = start(&gone, "");
        assert!(env(&command, "LARP_MNK_BINDINGS").is_none());
        assert!(env(&command, "LARP_CONTROLS_INI").is_none());
        let far = Path::new("\\\\203.0.113.5\\s\\bindings.ini");
        let network = Folders {
            bindings: Some(far),
            ..gone
        };
        assert!(env(&start(&network, ""), "LARP_MNK_BINDINGS").is_none());
        let unlocker = root.join("mfg").join("MFGUnlocker.dll");
        std::fs::create_dir_all(unlocker.parent().unwrap()).unwrap();
        std::fs::write(&unlocker, b"MZ").unwrap();
        assert_eq!(
            env(&start(&gone, ""), "LARP_MFG_UNLOCKER"),
            None,
            "without NVIDIA Streamline there is no DLSS frame generation to unlock"
        );
        let streamline = Folders {
            streamline: Some(&root),
            ..gone
        };
        assert_eq!(
            env(&start(&streamline, ""), "LARP_MFG_UNLOCKER"),
            path(&unlocker)
        );
        assert_eq!(
            env(
                &start(&streamline, "LARP_MFG_UNLOCKER=1"),
                "LARP_MFG_UNLOCKER"
            ),
            Some(Some("1".into()))
        );
        assert_eq!(
            env(
                &start(
                    &streamline,
                    "LARP_MFG_UNLOCKER=\\\\203.0.113.5\\s\\MFGUnlocker.dll"
                ),
                "LARP_MFG_UNLOCKER"
            ),
            path(&unlocker)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_players_own_stream_budget_is_kept_unless_the_launchers_is_lower() {
        let root = temp("own-budget");
        let folders = Folders {
            cache: &root,
            data: &root,
            replacements: &[],
            kits: None,
            streamline: None,
            bindings: None,
            controls: None,
            mods: None,
        };
        let options = Options {
            stream_budget: true,
            ..Options::default()
        };
        let exe = root.join("larp.exe");
        let run_on = |card: f64, given: &[&str]| {
            let words: Vec<String> = given.iter().map(|a| (*a).to_owned()).collect();
            let command = larp().command(
                &exe,
                Path::new("g.exe"),
                true,
                Some(card),
                options,
                &folders,
                "",
                &words,
            );
            args(&command)
        };
        let run = |given: &[&str]| run_on(9.0, given);
        let budgets = |all: &[String]| -> Vec<String> {
            all.iter()
                .take_while(|a| *a != "--")
                .enumerate()
                .filter(|(_, a)| a.starts_with("--stream-budget"))
                .map(|(i, a)| match a.split_once('=') {
                    Some((_, v)) => v.to_owned(),
                    None => all[i + 1].clone(),
                })
                .collect()
        };
        assert_eq!(budgets(&run(&["--stream-budget", "1800"])), ["1800"]);
        assert_eq!(
            budgets(&run(&["--fast", "--stream-budget", "2600"])),
            ["2400"],
            "the launcher's lower budget wins"
        );
        assert!(run(&["--fast", "--stream-budget", "2600"]).contains(&"--fast".to_owned()));
        assert_eq!(budgets(&run(&["--stream-budget=2600"])), ["2400"]);
        assert_eq!(budgets(&run(&["--stream-budget=1500"])), ["1500"]);
        assert_eq!(budgets(&run(&["--stream-budget", "default"])), ["default"]);
        assert_eq!(
            budgets(&run_on(8.0, &["--stream-budget", "2600"])),
            ["2600"],
            "under larp's floor DVR asks for nothing, so the player's own budget stays"
        );
        let title = run(&["--", "--stream-budget", "9000"]);
        assert_eq!(budgets(&title), ["2400"]);
        assert!(title.ends_with(&["--stream-budget".to_owned(), "9000".to_owned()]));
        let off = Options {
            stream_budget: false,
            ..options
        };
        let command = larp().command(
            &exe,
            Path::new("g.exe"),
            true,
            Some(8.0),
            off,
            &folders,
            "",
            &["--stream-budget".to_owned(), "2600".to_owned()],
        );
        assert_eq!(budgets(&args(&command)), ["2600"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_new_version_keeps_the_caches_the_port_keys_itself() {
        let cache = temp("cache");
        for folder in ["shaders", "pipelines", "dstorage", "images"] {
            std::fs::create_dir_all(cache.join(folder)).unwrap();
            std::fs::write(cache.join(folder).join("a"), b"x").unwrap();
        }
        assert!(larp().clear_for_version(&cache, "v1").unwrap().is_empty());
        assert!(!larp().first_run(&cache));
        assert!(larp().clear_for_version(&cache, "v2").unwrap().is_empty());
        for folder in ["shaders", "pipelines", "dstorage", "images"] {
            assert!(cache.join(folder).join("a").is_file(), "{folder}");
        }
        assert!(!larp().first_run(&cache));
        std::fs::remove_file(cache.join("pipelines").join("a")).unwrap();
        std::fs::create_dir_all(cache.join("pipelines").join("pc")).unwrap();
        assert!(
            larp().first_run(&cache),
            "what the native engine made is of no use to the stable one"
        );
        let _ = std::fs::remove_dir_all(&cache);
    }

    fn package(path: &Path) {
        use std::io::Write;
        let mut writer = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for (name, body) in [
            ("bin/larp.exe", "exe"),
            ("bin/shader-replace/a.compute.dxil", "dxil"),
            ("bin/shader-replace/a.compute.views", "views"),
            ("README.txt", "readme"),
        ] {
            writer.start_file(name, options).unwrap();
            writer.write_all(body.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
    }

    #[test]
    fn a_package_with_another_checksum_is_not_unpacked() {
        let root = temp("package-bad");
        let zip = root.join("larp-win64.zip");
        package(&zip);
        let dest = root.join("shader-replace");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("kept.dxil"), b"old").unwrap();
        let prebuilt = larp().prebuilt.as_ref().unwrap();
        assert!(!checksum_matches(prebuilt, &"0".repeat(64)));
        assert!(checksum_matches(prebuilt, &prebuilt.sha256.to_uppercase()));
        let error = install_replacements(prebuilt, &zip, &"0".repeat(64), &dest).unwrap_err();
        assert!(error.contains("SHA-256"), "{error}");
        assert!(dest.join("kept.dxil").is_file());
        assert!(!dest.join("a.compute.dxil").exists());
        assert!(!dest.with_extension("part").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_the_packages_replacement_shaders_are_unpacked() {
        let root = temp("package-good");
        let zip = root.join("larp-win64.zip");
        package(&zip);
        let dest = root.join("shader-replace");
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("stale.dxil"), b"old").unwrap();
        let prebuilt = Prebuilt {
            sha256: "ab".repeat(32).leak(),
            ..*larp().prebuilt.as_ref().unwrap()
        };
        let digest = "AB".repeat(32);
        assert_eq!(
            install_replacements(&prebuilt, &zip, &digest, &dest).unwrap(),
            2
        );
        assert_eq!(std::fs::read(dest.join("a.compute.dxil")).unwrap(), b"dxil");
        assert!(dest.join("a.compute.views").is_file());
        assert!(!dest.join("stale.dxil").exists() && !dest.join("larp.exe").exists());
        let exe = root.join("release").join("larp.exe");
        assert_eq!(
            larp().replacements_for(&exe, std::slice::from_ref(&dest)),
            Some(dest.clone())
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_upscalers_options_and_the_shader_wait_set_larps_switches() {
        let root = temp("upscaler");
        let folders = Folders {
            cache: &root,
            data: &root,
            replacements: &[],
            kits: None,
            streamline: None,
            bindings: None,
            controls: None,
            mods: None,
        };
        let exe = root.join("larp.exe");
        let start = |options: Options, switches: &str| {
            larp().command(
                &exe,
                Path::new("g.exe"),
                false,
                None,
                options,
                &folders,
                switches,
                &[],
            )
        };
        let plain = start(Options::default(), "");
        for var in [
            "LARP_DLSS_PRESET",
            "LARP_FSR_AUTO_EXPOSURE",
            "LARP_PIPELINE_WAIT_MS",
        ] {
            assert!(env(&plain, var).is_none(), "{var}");
        }
        let chosen = Options {
            dlss_model: Some(DlssModel::K),
            fsr_auto_exposure: false,
            smooth_shaders: true,
            ..Options::default()
        };
        let command = start(chosen, "");
        assert_eq!(env(&command, "LARP_DLSS_PRESET"), Some(Some("K".into())));
        assert_eq!(
            env(&command, "LARP_FSR_AUTO_EXPOSURE"),
            Some(Some("0".into()))
        );
        assert_eq!(
            env(&command, "LARP_PIPELINE_WAIT_MS"),
            Some(Some("8".into()))
        );
        let command = start(chosen, "LARP_DLSS_PRESET=L");
        assert_eq!(env(&command, "LARP_DLSS_PRESET"), Some(Some("L".into())));
        let quiet = root.join("vodka.exe");
        std::fs::write(&quiet, b"MZ..LARP_DATA_DIR..LARP_DLSS_PRESET..").unwrap();
        let command = larp().command(
            &quiet,
            Path::new("g.exe"),
            false,
            None,
            chosen,
            &folders,
            "",
            &[],
        );
        assert!(env(&command, "LARP_FSR_AUTO_EXPOSURE").is_none());
        assert!(env(&command, "LARP_PIPELINE_WAIT_MS").is_none());
        assert_eq!(env(&command, "LARP_DLSS_PRESET"), Some(Some("K".into())));
        let old: Options =
            serde_json::from_str(r#"{"frame_rate":30,"stream_budget":true,"skip_intro":true}"#)
                .unwrap();
        assert_eq!(
            (old.dlss_model, old.fsr_auto_exposure, old.smooth_shaders),
            (None, true, false)
        );
        let saved: Options = serde_json::from_str(r#"{"dlss_model":"M"}"#).unwrap();
        assert_eq!(saved.dlss_model, Some(DlssModel::M));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn compiled_replacements_are_dxil_files() {
        let dir = temp("dxil");
        std::fs::write(dir.join("a.compute.hlsl"), b"").unwrap();
        assert!(!has_compiled_replacements(&dir));
        std::fs::write(dir.join("a.compute.dxil"), b"").unwrap();
        assert!(has_compiled_replacements(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
