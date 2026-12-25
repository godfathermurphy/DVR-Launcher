use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Spot {
    pub launcher: String,
    pub repo: String,
    pub label: String,
    pub folder: String,
    pub program: String,
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bindings: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controls: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mods: Option<String>,
}

impl Spot {
    pub(crate) fn keys(&self) -> Keys {
        let path = |value: &Option<String>| {
            value
                .as_deref()
                .map(str::trim)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        Keys {
            bindings: path(&self.bindings),
            controls: path(&self.controls),
            mods: path(&self.mods),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Keys {
    pub bindings: Option<PathBuf>,
    pub controls: Option<PathBuf>,
    pub mods: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Loose {
    pub launcher: String,
    pub program: PathBuf,
    pub data: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub bindings: Option<PathBuf>,
    pub controls: Option<PathBuf>,
    pub mods: Option<PathBuf>,
    pub repo: Option<String>,
    pub hint: Option<String>,
    pub id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Carry {
    pub launcher: String,
    pub repo: String,
    pub from: Vec<PathBuf>,
    pub switches: Vec<(String, String)>,
    pub args: Vec<String>,
    pub series_s: Option<bool>,
    pub frame_rate: Option<u32>,
    pub not_carried: Vec<String>,
}

impl Carry {
    pub(crate) fn is_empty(&self) -> bool {
        self.switches.is_empty()
            && self.args.is_empty()
            && self.series_s.is_none()
            && self.frame_rate.is_none()
            && self.not_carried.is_empty()
    }

    pub(crate) fn set(&mut self, name: &str, value: &str) {
        self.not_carried.retain(|known| known != name);
        self.switches.retain(|(known, _)| known != name);
        self.switches
            .push((name.to_owned(), value.trim().to_owned()));
    }

    pub(crate) fn leave(&mut self, name: &str) {
        self.switches.retain(|(known, _)| known != name);
        if !self.not_carried.iter().any(|known| known == name) {
            self.not_carried.push(name.to_owned());
        }
    }

    pub(crate) fn take(
        &mut self,
        name: &str,
        value: &str,
        profile: Option<&crate::launch_profile::Profile>,
    ) {
        if let Some(profile) = profile.filter(|p| p.frame_rate_var == name) {
            match crate::launch_profile::frame_rate_of(value) {
                Some(fps) => {
                    self.not_carried.retain(|known| known != name);
                    self.frame_rate = (fps != profile.default_frame_rate).then_some(fps);
                }
                None if value.trim().is_empty() => {}
                None => {
                    self.frame_rate = None;
                    self.leave(name);
                }
            }
            return;
        }
        if crate::launch_profile::importable_switch(name, value, profile) {
            self.set(name, value);
        } else if profile.is_some_and(|p| p.mfg_var == Some(name)) && !value.trim().is_empty() {
            self.leave(name);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Imported {
    pub repo: String,
    #[serde(default)]
    pub launcher: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub switches: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub console: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame_rate: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_carried: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct GameOffer {
    pub dir: String,
    pub launcher: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct KitFrom {
    pub id: String,
    pub from: String,
}

#[derive(Debug, Default)]
pub(crate) struct Scan {
    pub spots: Vec<Spot>,
    pub game_dirs: Vec<(String, PathBuf)>,
    pub kit_roots: Vec<PathBuf>,
    pub workspaces: Vec<(String, PathBuf)>,
    pub loose: Vec<Loose>,
    pub carried: Vec<Carry>,
    pub languages: Vec<(String, String)>,
}

pub(crate) const AMERICAS: &str = "Americas Launcher";

pub(crate) struct AmericasHome {
    pub data: PathBuf,
    pub local: PathBuf,
    pub roaming: Option<PathBuf>,
}

impl AmericasHome {
    pub(crate) fn on_this_pc(local: &Path, roaming: Option<&Path>) -> AmericasHome {
        AmericasHome {
            data: local.to_path_buf(),
            local: local.to_path_buf(),
            roaming: roaming.map(Path::to_path_buf),
        }
    }

    pub(crate) fn portable(install: &Path, local: &Path, roaming: Option<&Path>) -> AmericasHome {
        AmericasHome {
            data: install.join("LauncherData"),
            local: local.to_path_buf(),
            roaming: roaming.map(Path::to_path_buf),
        }
    }

    fn root(&self) -> PathBuf {
        self.data.join("AmericasLauncher")
    }

    fn runners(&self, config: &serde_json::Value) -> PathBuf {
        config["CustomRunnersDir"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| self.root())
    }

    fn config(&self) -> Option<serde_json::Value> {
        read_json(&self.root().join("config.json"))
    }
}

#[derive(Clone, Copy)]
enum Base {
    Data,
    Local,
}

#[derive(Clone, Copy)]
enum Where {
    Chosen,
    Or(Base, &'static str),
    Fixed(Base, &'static str),
    Inside(&'static str),
}

struct Slot {
    folder_key: &'static str,
    linked_key: &'static str,
    place: Where,
    tag_key: &'static str,
    repo: &'static str,
    name: &'static str,
    cnf: bool,
    roaming_data: &'static str,
}

const SLOT: Slot = Slot {
    folder_key: "",
    linked_key: "",
    place: Where::Chosen,
    tag_key: "",
    repo: "",
    name: "",
    cnf: false,
    roaming_data: "",
};

pub(crate) const LARPCITY: &str = "larpcity/larp";

const AMERICAS_SLOTS: &[Slot] = &[
    Slot {
        folder_key: "CnfCommunityFolder",
        place: Where::Or(Base::Data, "CNF-Larp-Community"),
        tag_key: "CnfCommunityTag",
        repo: LARPCITY,
        name: "LarpCity",
        cnf: true,
        ..SLOT
    },
    Slot {
        folder_key: "CnfFolder",
        place: Where::Or(Base::Data, "CNF-Larp"),
        tag_key: "CnfTag",
        repo: "https://git.gtahub.st/recklessfish/CNF-Larp",
        name: "CNF",
        cnf: true,
        ..SLOT
    },
    Slot {
        folder_key: "CnfAmdFolder",
        place: Where::Or(Base::Data, "CNF-Larp-AMD"),
        tag_key: "CnfAmdTag",
        repo: "iceboerg00/larp-amd",
        name: "Larp AMD",
        cnf: true,
        ..SLOT
    },
    Slot {
        place: Where::Fixed(Base::Local, "gimzzylarp"),
        tag_key: "CnfGimzzyTag",
        repo: "https://git.gtahub.st/gimzzy/GimzzyLarp",
        name: "Gimzzy",
        roaming_data: "GimzzyLarp",
        ..SLOT
    },
    Slot {
        folder_key: "VodkaRoot",
        repo: "skuza-oss/vodka",
        name: "Vodka",
        ..SLOT
    },
    Slot {
        folder_key: "ReVIctoryFolder",
        tag_key: "ReVIctoryTag",
        repo: "ReTerryDavis/ReVIctory",
        name: "ReVIctory",
        ..SLOT
    },
    Slot {
        folder_key: "MiniXsFolder",
        linked_key: "MiniXsLinkedDir",
        place: Where::Inside("minixs"),
        repo: "Androtim/MiniXS",
        name: "MiniXS",
        ..SLOT
    },
    Slot {
        folder_key: "NvidiaFolder",
        repo: DARNER,
        name: "Darner",
        ..SLOT
    },
    Slot {
        folder_key: "FoxHoundFolder",
        place: Where::Or(Base::Data, "AmericasLauncher/foxhound"),
        tag_key: "FoxHoundTag",
        repo: "readmet3xt-lab/foxhound",
        name: "FoxHound",
        ..SLOT
    },
];

const DARNER: &str = "https://git.gtahub.st/TrustNo1/Darner";

const AMERICAS_RUNNERS: &[(&str, &str)] = &[
    ("vodka", "skuza-oss/vodka"),
    ("vodka-rdna", "VGLALALA/vodka-rdna"),
    ("sandbar", "SandBar-developer/VIctory-SandBar"),
    ("victory-bogdy", "ByBogdy/victory-bogdy"),
    ("nvidia", DARNER),
];

const CUSTOM_RUNNERS: &[(&str, &str)] = &[
    ("custom", "CustomRunnerGitUrl"),
    ("custom2", "CustomRunner2GitUrl"),
    ("custom3", "CustomRunner3GitUrl"),
];

const VODKA_RDNA_HOME: &str = "app.vglalala.vodka-rdna";

pub(crate) fn first_language(languages: &[(String, String)]) -> Option<crate::i18n::Locale> {
    languages
        .iter()
        .find_map(|(_, tag)| crate::i18n::Locale::matching(tag))
}

pub(crate) fn read_json(path: &Path) -> Option<serde_json::Value> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 4 * 1024 * 1024 {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

pub(crate) fn text_of(value: &serde_json::Value, key: &str) -> Option<String> {
    value[key]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub(crate) fn on_this_pc(path: &Path) -> bool {
    let text = path.to_string_lossy();
    crate::launch_profile::safe_switch("DVR_FOUND_PATH", &text) && path.is_absolute()
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
}

pub(crate) fn version_of(text: &str) -> Option<String> {
    text.split(|c: char| c.is_whitespace() || c == '(' || c == ')' || c == ',')
        .map(|w| w.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-'))
        .find(|w| {
            let digits = w
                .strip_prefix('v')
                .or_else(|| w.strip_prefix('V'))
                .unwrap_or(w);
            digits.contains('.')
                && digits.starts_with(|c: char| c.is_ascii_digit())
                && digits
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        })
        .map(|w| {
            let w = w.strip_prefix('V').unwrap_or(w);
            if w.starts_with('v') {
                w.to_owned()
            } else {
                format!("v{w}")
            }
        })
}

pub(crate) fn build_note(folder: &Path) -> Option<String> {
    let text = std::fs::read_to_string(folder.join("BUILD.txt")).ok()?;
    text.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(|l| l.trim_start_matches('\u{feff}').to_owned())
}

fn read_text(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let text = text.trim().trim_start_matches('\u{feff}').trim();
    (!text.is_empty()).then(|| text.to_owned())
}

pub(crate) fn game_dir_ok(dir: &Path) -> bool {
    dir.join(crate::launcher::EXE_NAME).is_file()
}

pub(crate) fn push_game(out: &mut Vec<(String, PathBuf)>, from: &str, dir: PathBuf) {
    if game_dir_ok(&dir) && !out.iter().any(|(_, d)| d == &dir) {
        out.push((from.to_owned(), dir));
    }
}

pub(crate) fn package_controls(program: &Path) -> Option<PathBuf> {
    let larp =
        crate::dvr_mod_install::Family::of(program) == Some(crate::dvr_mod_install::Family::Larp);
    if !larp {
        return None;
    }
    let root = port_root(program);
    [
        root.join("controls.ini"),
        root.join("data").join("7952987A").join("controls.ini"),
        root.join("bin").join("controls.ini"),
    ]
    .into_iter()
    .find(|p| p.is_file())
}

fn slot_folder(slot: &Slot, config: &serde_json::Value, home: &AmericasHome) -> Option<PathBuf> {
    let linked = (!slot.linked_key.is_empty())
        .then(|| text_of(config, slot.linked_key))
        .flatten();
    if let Some(linked) = linked.map(PathBuf::from).filter(|dir| on_this_pc(dir)) {
        return Some(linked);
    }
    let chosen = (!slot.folder_key.is_empty())
        .then(|| text_of(config, slot.folder_key))
        .flatten()
        .map(PathBuf::from);
    let base = |base: Base| match base {
        Base::Data => home.data.clone(),
        Base::Local => home.local.clone(),
    };
    match slot.place {
        Where::Chosen => chosen,
        Where::Or(at, name) => Some(chosen.unwrap_or_else(|| base(at).join(name))),
        Where::Fixed(at, name) => Some(base(at).join(name)),
        Where::Inside(name) => Some(chosen.unwrap_or_else(|| home.local.clone()).join(name)),
    }
}

fn console_word(word: Option<&str>) -> Option<bool> {
    match word.map(|w| w.trim().to_ascii_lowercase()).as_deref() {
        Some("s") => Some(true),
        Some("x") => Some(false),
        _ => None,
    }
}

fn hdr_switches(hdr: &serde_json::Value, carry: &mut Carry) {
    if !hdr.is_object() {
        return;
    }
    if hdr["Enable"].as_bool() == Some(true) {
        carry.set("LARP_HDR", "1");
    }
    if let Some(nits) = hdr["PeakNits"]
        .as_i64()
        .filter(|n| (200..=10000).contains(n))
    {
        carry.set("LARP_HDR_MAX_NITS", &nits.to_string());
    }
    if let Some(white) = hdr["PaperWhite"]
        .as_i64()
        .filter(|n| (80..=500).contains(n))
    {
        carry.set("LARP_HDR_PAPER_WHITE", &white.to_string());
    }
}

pub(crate) fn americas(config: &serde_json::Value, home: &AmericasHome, scan: &mut Scan) {
    let text = |key: &str| text_of(config, key);
    if let Some(dir) = text("GameFolder") {
        push_game(&mut scan.game_dirs, AMERICAS, PathBuf::from(dir));
    }
    if let Some(exe) = text("GameExe") {
        if let Some(dir) = Path::new(&exe).parent() {
            push_game(&mut scan.game_dirs, AMERICAS, dir.to_path_buf());
        }
    }
    if let Some(language) = text("Language").filter(|l| !l.eq_ignore_ascii_case("en")) {
        scan.languages.push((AMERICAS.to_owned(), language));
    }
    let config_file = home.root().join("config.json");
    let cnf_console = console_word(text("OneClickCnfConsole").as_deref());
    for slot in AMERICAS_SLOTS {
        let Some(folder) = slot_folder(slot, config, home) else {
            continue;
        };
        if !folder.is_dir() {
            continue;
        }
        let own = slot.repo.rsplit('/').next().unwrap_or(slot.repo);
        let Some(program) = crate::find_builds::find_program(&folder, own) else {
            continue;
        };
        let note = build_note(&folder);
        let version = note.as_deref().and_then(version_of).or_else(|| {
            (!slot.tag_key.is_empty())
                .then(|| text(slot.tag_key))
                .flatten()
        });
        if let Some(dir) = read_text(&folder.join("game-dir.txt")) {
            push_game(&mut scan.game_dirs, AMERICAS, PathBuf::from(dir));
        }
        let data = (!slot.roaming_data.is_empty() && !folder.join("data").is_dir())
            .then_some(home.roaming.as_ref())
            .flatten()
            .map(|roaming| roaming.join(slot.roaming_data).join("data"))
            .filter(|dir| dir.is_dir());
        scan.kit_roots.push(folder.clone());
        scan.spots.push(Spot {
            launcher: AMERICAS.to_owned(),
            repo: slot.repo.to_owned(),
            label: note.unwrap_or_else(|| slot.name.to_owned()),
            folder: folder.display().to_string(),
            controls: package_controls(&program).map(|p| p.display().to_string()),
            program: program.display().to_string(),
            version,
            data: data.map(|d| d.display().to_string()),
            ..Spot::default()
        });
        let mut carry = Carry {
            launcher: AMERICAS.to_owned(),
            repo: slot.repo.to_owned(),
            from: vec![config_file.clone()],
            series_s: cnf_console.filter(|_| slot.cnf),
            ..Carry::default()
        };
        if slot.repo == LARPCITY {
            hdr_switches(&config["CommunityHdr"], &mut carry);
        }
        if !carry.is_empty() {
            scan.carried.push(carry);
        }
    }
    americas_runners(config, home, scan);
}

pub(crate) fn inside(dir: &Path, relative: &str) -> Option<PathBuf> {
    let rel = Path::new(relative.trim());
    let plain = rel
        .components()
        .all(|part| matches!(part, std::path::Component::Normal(_)));
    (plain && !relative.trim().is_empty()).then(|| dir.join(rel))
}

struct Release {
    exe: String,
    active: bool,
    url: String,
}

fn release_record(dir: &Path) -> Option<Release> {
    let text = std::fs::read_to_string(dir.join(".al-release.txt")).ok()?;
    let mut exe = String::new();
    let mut active = true;
    let mut url = String::new();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim().to_ascii_lowercase().as_str() {
            "exe" => exe = value.to_owned(),
            "active" => active = value != "0",
            "url" => url = value.to_owned(),
            _ => {}
        }
    }
    (!exe.is_empty()).then_some(Release { exe, active, url })
}

fn same_repo(a: &str, b: &str) -> bool {
    let n = crate::find_builds::normalize_remote;
    matches!((n(a), n(b)), (Some(x), Some(y)) if x == y)
}

fn runner_repo(id: &str, config: &serde_json::Value) -> Option<String> {
    if let Some((_, key)) = CUSTOM_RUNNERS.iter().find(|(custom, _)| *custom == id) {
        return text_of(config, key);
    }
    AMERICAS_RUNNERS
        .iter()
        .find(|(runner, _)| *runner == id)
        .map(|(_, repo)| (*repo).to_owned())
}

fn runner_ids(runners: &Path, config: &serde_json::Value) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for folder in ["sources", "releases"] {
        for entry in std::fs::read_dir(runners.join(folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                ids.push(entry.file_name().to_string_lossy().to_lowercase());
            }
        }
    }
    if let Some(linked) = config["LinkedRunners"].as_object() {
        ids.extend(linked.keys().map(|id| id.trim().to_lowercase()));
    }
    ids.retain(|id| !id.is_empty());
    ids.sort();
    ids.dedup();
    ids
}

fn runner_programs(
    id: &str,
    runners: &Path,
    config: &serde_json::Value,
    repo: Option<&str>,
) -> Vec<(PathBuf, PathBuf)> {
    let mut out: Vec<(PathBuf, PathBuf)> = Vec::new();
    let linked = config["LinkedRunners"].as_object().and_then(|linked| {
        linked
            .iter()
            .find(|(key, _)| key.trim().eq_ignore_ascii_case(id))
            .and_then(|(_, exe)| exe.as_str())
            .map(str::trim)
            .filter(|exe| !exe.is_empty())
            .map(PathBuf::from)
    });
    if let Some(exe) = linked.filter(|exe| on_this_pc(exe) && exe.is_file()) {
        out.push((exe.clone(), port_root(&exe)));
    }
    let release_dir = runners.join("releases").join(id);
    let release = release_record(&release_dir)
        .filter(|r| r.url.is_empty() || repo.is_none_or(|repo| same_repo(&r.url, repo)))
        .and_then(|r| Some((inside(&release_dir, &r.exe)?, r.active)))
        .filter(|(exe, _)| exe.is_file());
    if let Some((exe, true)) = &release {
        out.push((exe.clone(), release_dir.clone()));
    }
    let source = runners.join("sources").join(id);
    if source.is_dir() {
        let marker = read_text(&source.join(".al-exe.txt")).and_then(|rel| inside(&source, &rel));
        if let Some(exe) = marker
            .filter(|p| p.is_file())
            .or_else(|| crate::find_builds::find_program(&source, id))
        {
            out.push((exe, source.clone()));
        }
    }
    if let Some((exe, false)) = release {
        out.push((exe, release_dir));
    }
    let mut seen: Vec<PathBuf> = Vec::new();
    out.retain(|(exe, _)| {
        let new = !seen.contains(exe);
        seen.push(exe.clone());
        new
    });
    out
}

fn value_text(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(text) => Some(text.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn runner_options(
    options: &serde_json::Value,
    id: &str,
    places: &[(&str, String)],
    profile: Option<&crate::launch_profile::Profile>,
    carry: &mut Carry,
) {
    let Some(entry) = options["runners"].as_object().and_then(|runners| {
        runners
            .iter()
            .find(|(key, _)| key.trim().eq_ignore_ascii_case(id))
            .map(|(_, entry)| entry)
    }) else {
        return;
    };
    let fill = |raw: &str| {
        places.iter().fold(raw.to_owned(), |text, (word, value)| {
            text.replace(word, value)
        })
    };
    if let Some(env) = entry["env"].as_object() {
        for (name, value) in env {
            let Some(raw) = value_text(value) else {
                continue;
            };
            if raw.trim().is_empty() || raw.contains("{file:") {
                continue;
            }
            let name = name.trim().to_ascii_uppercase();
            carry.take(&name, &fill(&raw), profile);
        }
    }
    if let Some(extra) = value_text(&entry["extraArgs"]) {
        let extra = fill(extra.trim());
        if !extra.trim().is_empty() && !extra.contains(['\n', '\r', '\0']) {
            carry.args.push(extra.trim().to_owned());
        }
    }
}

fn resolution_switch(word: &str, carry: &mut Carry) {
    let word = word.trim();
    if word.is_empty() || word.eq_ignore_ascii_case("default") {
        return;
    }
    if carry
        .switches
        .iter()
        .any(|(name, _)| name == "LARP_RESOLUTION")
    {
        return;
    }
    if word.eq_ignore_ascii_case("ultrawide") {
        if !carry
            .switches
            .iter()
            .any(|(name, _)| name == "LARP_ULTRAWIDE")
        {
            carry.set("LARP_ULTRAWIDE", "1");
        }
        return;
    }
    let size = word.split_once(['x', 'X']).is_some_and(|(w, h)| {
        !w.is_empty()
            && !h.is_empty()
            && w.bytes().all(|b| b.is_ascii_digit())
            && h.bytes().all(|b| b.is_ascii_digit())
    });
    if size {
        carry.set("LARP_RESOLUTION", word);
    }
}

fn americas_runners(config: &serde_json::Value, home: &AmericasHome, scan: &mut Scan) {
    let runners = home.runners(config);
    let vodka_root = text_of(config, "VodkaRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.data.join("larp"));
    let rdna_root = home.roaming.as_ref().map(|r| r.join(VODKA_RDNA_HOME));
    let options_file = home.root().join("launch-options.json");
    let options = read_json(&options_file).unwrap_or_default();
    let game_folder = text_of(config, "GameFolder")
        .map(|dir| dir.trim_end_matches(['\\', '/']).to_owned())
        .unwrap_or_default();
    let game_exe = text_of(config, "GameExe").unwrap_or_default();
    for id in runner_ids(&runners, config) {
        let repo = runner_repo(&id, config);
        let programs = runner_programs(&id, &runners, config, repo.as_deref());
        let Some((_, run_dir)) = programs.first().cloned() else {
            continue;
        };
        let root = match id.as_str() {
            "vodka" => Some(vodka_root.clone()),
            "vodka-rdna" => rdna_root.clone(),
            _ => None,
        };
        let vodka = root.is_some();
        for (program, _) in programs {
            scan.loose.push(Loose {
                launcher: AMERICAS.to_owned(),
                program,
                data: root.as_ref().map(|r| r.join("data")),
                cache: root.as_ref().map(|r| r.join("cache")),
                mods: root.as_ref().map(|r| r.join("mods")),
                repo: repo.clone(),
                ..Loose::default()
            });
        }
        let Some(repo) = repo else {
            continue;
        };
        let places = [
            (
                "{sourceDir}",
                run_dir
                    .display()
                    .to_string()
                    .trim_end_matches(['\\', '/'])
                    .to_owned(),
            ),
            ("{gameFolder}", game_folder.clone()),
            ("{gameExe}", game_exe.clone()),
        ];
        let profile = vodka.then(|| &crate::launch_profile::PROFILES[0]);
        let mut carry = Carry {
            launcher: AMERICAS.to_owned(),
            repo,
            from: vec![options_file.clone()],
            ..Carry::default()
        };
        runner_options(&options, &id, &places, profile, &mut carry);
        if vodka {
            let key = if id == "vodka-rdna" {
                "vodka-rdna"
            } else {
                "vodka"
            };
            let console = config["ConsoleMode"][key].as_str();
            if let Some(series_s) = console_word(console) {
                carry.series_s = Some(series_s);
                carry.from.push(home.root().join("config.json"));
            }
            if let Some(size) = config["Resolution"][key].as_str() {
                let before = carry.switches.len();
                resolution_switch(size, &mut carry);
                if carry.switches.len() != before
                    && !carry.from.contains(&home.root().join("config.json"))
                {
                    carry.from.push(home.root().join("config.json"));
                }
            }
        }
        if !carry.is_empty() {
            carry.from.retain(|file| file.is_file());
            scan.carried.push(carry);
        }
    }
}

const PROGRAMS: &[&str] = &[
    "larp.exe",
    "vodka.exe",
    "vodka-continued.exe",
    "tequila.exe",
    "victory.exe",
    "foxhound.exe",
    "revictory.exe",
    "oceandrive.exe",
    "darner.exe",
    "vesper.exe",
    "valhalla.exe",
    "minixs.exe",
    "jaxe.exe",
    "sixmoon.exe",
    "leonida.exe",
];

const SKIP: &[&str] = &[
    "$recycle.bin",
    ".fingerprint",
    ".git",
    "appdata",
    "build",
    "cache",
    "data",
    "deps",
    "dstorage",
    "dvr launcher",
    "epic games",
    "google",
    "incremental",
    "microsoft",
    "mozilla",
    "node_modules",
    "nvidia corporation",
    "packages",
    "pipelines",
    "programdata",
    "saves",
    "shaders",
    "src",
    "steamapps",
    "system volume information",
    "temp",
    "tmp",
    "users",
    "windows",
    "windowsapps",
];

const FRONT_ENDS: &[&str] = &[
    "americaslauncher.exe",
    "vodka-launcher.exe",
    "vodka-continued-launcher.exe",
    "tequila-launcher.exe",
];

const MAX_FOLDERS: usize = 60_000;

struct Walk {
    seen: usize,
    found: Vec<PathBuf>,
    front_ends: Vec<PathBuf>,
    started: std::time::Instant,
}

impl Walk {
    fn new() -> Walk {
        Walk {
            seen: 0,
            found: Vec::new(),
            front_ends: Vec::new(),
            started: std::time::Instant::now(),
        }
    }

    fn spent(&self) -> bool {
        self.seen >= MAX_FOLDERS || self.started.elapsed().as_secs() >= 90
    }

    fn go(&mut self, dir: &Path, depth: usize) {
        if self.spent() {
            return;
        }
        self.seen += 1;
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if kind.is_file() {
                if PROGRAMS.contains(&name.as_str()) {
                    self.found.push(entry.path());
                } else if FRONT_ENDS.contains(&name.as_str()) {
                    self.front_ends.push(entry.path());
                }
            } else if kind.is_dir() && depth > 0 && !SKIP.contains(&name.as_str()) {
                self.go(&entry.path(), depth - 1);
            }
        }
    }
}

pub(crate) struct Searched {
    pub programs: Vec<PathBuf>,
    pub front_ends: Vec<PathBuf>,
}

pub(crate) fn search_all(roots: &[(PathBuf, usize)]) -> Searched {
    let mut walk = Walk::new();
    let mut done: Vec<PathBuf> = Vec::new();
    for (root, depth) in roots {
        if done.contains(root) || !root.is_dir() {
            continue;
        }
        done.push(root.clone());
        walk.go(root, *depth);
    }
    for list in [&mut walk.found, &mut walk.front_ends] {
        list.sort();
        list.dedup();
    }
    Searched {
        programs: walk.found,
        front_ends: walk.front_ends,
    }
}

fn search_roots(local: &Path, roaming: Option<&Path>, games: &[PathBuf]) -> Vec<(PathBuf, usize)> {
    let mut roots: Vec<(PathBuf, usize)> = vec![(local.to_path_buf(), 5)];
    if let Some(roaming) = roaming {
        roots.push((roaming.to_path_buf(), 3));
    }
    if let Some(home) = env_dir("USERPROFILE") {
        for sub in ["Desktop", "Downloads", "Documents", "Games", "OneDrive"] {
            roots.push((home.join(sub), 5));
        }
        roots.push((home.clone(), 2));
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(dir) = env_dir(var) {
            roots.push((dir, 3));
        }
    }
    for game in games {
        roots.push((game.clone(), 5));
        if let Some(parent) = game.parent() {
            roots.push((parent.to_path_buf(), 4));
        }
    }
    for letter in b'C'..=b'Z' {
        let drive = PathBuf::from(format!("{}:\\", letter as char));
        if drive.is_dir() {
            roots.push((drive, 4));
        }
    }
    roots
}

fn named(path: &Path, name: &str) -> bool {
    path.file_name()
        .is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(name))
}

fn built_output(dir: &Path) -> bool {
    (named(dir, "release") || named(dir, "debug"))
        && dir.parent().is_some_and(|t| named(t, "target"))
}

pub(crate) fn port_root(program: &Path) -> PathBuf {
    let dir = program.parent().unwrap_or(program).to_path_buf();
    if named(&dir, "bin") {
        return dir.parent().map(Path::to_path_buf).unwrap_or(dir);
    }
    if built_output(&dir) {
        if let Some(checkout) = dir.parent().and_then(Path::parent) {
            return checkout.to_path_buf();
        }
    }
    dir
}

fn in_workspace(program: &Path, workspaces: &[(String, PathBuf)]) -> bool {
    workspaces.iter().any(|(_, dir)| {
        let mut parts = program.components();
        dir.components()
            .any(|part| matches!(part, std::path::Component::Normal(_)))
            && dir.components().all(|part| {
                parts
                    .next()
                    .is_some_and(|own| own.as_os_str().eq_ignore_ascii_case(part.as_os_str()))
            })
    })
}

fn predecessors(scan: &mut Scan) {
    let (local, roaming) = (crate::brand::local_base(), crate::brand::roaming_base());
    for (name, dir) in crate::launcher::predecessor_game_dirs(&roaming) {
        push_game(&mut scan.game_dirs, &name, dir);
    }
    scan.workspaces
        .extend(crate::launcher::predecessor_workspaces(&local, &roaming));
}

pub(crate) fn scan() -> Scan {
    let mut out = Scan::default();
    if !cfg!(windows) {
        predecessors(&mut out);
        return out;
    }
    let (Some(local), roaming) = (env_dir("LOCALAPPDATA"), env_dir("APPDATA")) else {
        return out;
    };
    let home = AmericasHome::on_this_pc(&local, roaming.as_deref());
    let mut vodka_sources = vec![home.root().join("sources").join("vodka")];
    if let Some(config) = home.config() {
        americas(&config, &home, &mut out);
        vodka_sources.push(home.runners(&config).join("sources").join("vodka"));
    }
    if let Some(roaming) = roaming.as_deref() {
        crate::elsewhere_profiles::profiles(roaming, &mut out);
    }
    crate::elsewhere_profiles::legacy_profiles(&mut out);
    crate::elsewhere_profiles::whiskey(&local, &mut out);
    crate::elsewhere_profiles::xsemu(&local, &mut out);
    predecessors(&mut out);
    for extra in ["victory", "VILauncher", "Mandyhub", "VI Launcher"] {
        let dir = local.join(extra);
        if dir.is_dir() {
            out.kit_roots.push(dir);
        }
    }
    let games: Vec<PathBuf> = out.game_dirs.iter().map(|(_, d)| d.clone()).collect();
    let roots = search_roots(&local, roaming.as_deref(), &games);
    let searched = search_all(&roots);
    take_found(
        &mut out,
        searched,
        &local,
        roaming.as_deref(),
        &mut vodka_sources,
    );
    let mut wide = big_folders();
    wide.extend(
        roots
            .into_iter()
            .map(|(dir, _)| dir)
            .filter(|dir| !games.contains(dir)),
    );
    out.kit_roots.extend(games);
    tidy_kit_roots(&mut out.kit_roots, &wide);
    out
}

pub(crate) fn take_found(
    out: &mut Scan,
    searched: Searched,
    local: &Path,
    roaming: Option<&Path>,
    vodka_sources: &mut Vec<PathBuf>,
) {
    for front in &searched.front_ends {
        let Some(dir) = front.parent() else {
            continue;
        };
        let name = front
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if name == "americaslauncher.exe" {
            if !dir.join("portable.txt").is_file() {
                continue;
            }
            let home = AmericasHome::portable(dir, local, roaming);
            if let Some(config) = home.config() {
                vodka_sources.push(home.runners(&config).join("sources").join("vodka"));
                americas(&config, &home, out);
            }
        } else if crate::elsewhere_profiles::portable(dir) {
            let home = crate::elsewhere_profiles::portable_home(&name);
            crate::elsewhere_profiles::vodka_like(home, dir, out);
        }
    }
    let known: Vec<PathBuf> = out
        .spots
        .iter()
        .map(|s| PathBuf::from(&s.program))
        .chain(out.loose.iter().map(|l| l.program.clone()))
        .collect();
    let vodka_data = local.join("larp").join("data");
    for program in searched.programs {
        if known.contains(&program) || in_workspace(&program, &out.workspaces) {
            continue;
        }
        let root = port_root(&program);
        let own_data = crate::launcher::found_data_dir(program.parent().unwrap_or(&root));
        let vodka = program
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("vodka.exe"));
        let under_americas = vodka_sources.iter().any(|dir| program.starts_with(dir));
        let data = (vodka && under_americas && !own_data.is_dir() && vodka_data.is_dir())
            .then(|| vodka_data.clone());
        let home = data
            .as_ref()
            .and_then(|d| d.parent())
            .map(Path::to_path_buf);
        out.loose.push(Loose {
            launcher: if under_americas {
                AMERICAS.to_owned()
            } else {
                String::new()
            },
            controls: package_controls(&program),
            program,
            cache: home.as_ref().map(|r| r.join("cache")),
            mods: home.as_ref().map(|r| r.join("mods")),
            data,
            ..Loose::default()
        });
    }
    let mut lent: Vec<PathBuf> = Vec::new();
    for loose in &out.loose {
        let Some(dir) = loose.program.parent() else {
            continue;
        };
        lent.push(dir.to_path_buf());
        let bin = port_root(&loose.program).join("bin");
        if !built_output(dir) && bin.is_dir() {
            lent.push(bin);
        }
    }
    out.kit_roots.extend(lent);
}

fn big_folders() -> Vec<PathBuf> {
    [
        "USERPROFILE",
        "LOCALAPPDATA",
        "APPDATA",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "SystemRoot",
    ]
    .iter()
    .filter_map(|name| std::env::var_os(name).map(PathBuf::from))
    .collect()
}

pub(crate) fn tidy_kit_roots(roots: &mut Vec<PathBuf>, big: &[PathBuf]) {
    let mut seen: Vec<PathBuf> = Vec::new();
    roots.retain(|root| {
        let key = PathBuf::from(root.to_string_lossy().to_lowercase());
        let wide = root.parent().is_none()
            || big.iter().any(|b| {
                b.to_string_lossy()
                    .eq_ignore_ascii_case(&root.to_string_lossy())
            });
        let keep = !wide && !seen.contains(&key);
        seen.push(key);
        keep
    });
}

const OWN_FRONT_ENDS: &[(&str, &str)] = &[
    ("whiskey.exe", "thelucyyferr/whiskey"),
    ("tequila-launcher.exe", "recompdev/tequila"),
    ("vodka-continued-launcher.exe", "ClemEsBot1/vodka-continued"),
    ("mandy-launcher.exe", "ProjectLeonida/mandy"),
];

const SHARED_FRONT_ENDS: &[(&str, &str)] = &[("vodka-launcher.exe", "skuza-oss/vodka")];

const GAME_FOLDER_PORTS: &[(&str, &str)] = &[
    ("cool_fox", "DoubleGhosty/cool_fox"),
    ("foxhound", "readmet3xt-lab/foxhound"),
    ("revictory", "ReTerryDavis/ReVIctory"),
    ("victory-amd", "eikkapine/jaxe"),
    ("sixmoon", "srmooon/sixmoon"),
    ("mandy", "ProjectLeonida/mandy"),
];

fn has_file(dir: &Path, name: &str) -> bool {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            e.file_name().to_string_lossy().eq_ignore_ascii_case(name)
                && e.file_type().is_ok_and(|t| t.is_file())
        })
}

fn by_front_end<'a>(
    program: &Path,
    ends: &[(&str, &str)],
    list: &'a [crate::find_builds::Candidate<'a>],
) -> Option<&'a crate::find_builds::Candidate<'a>> {
    let root = port_root(program);
    let dir = program.parent()?;
    ends.iter()
        .filter(|(name, _)| has_file(dir, name) || has_file(&root, name))
        .find_map(|(_, repo)| crate::find_builds::match_remote(repo, list))
}

fn in_game_folder<'a>(
    program: &Path,
    list: &'a [crate::find_builds::Candidate<'a>],
) -> Option<&'a crate::find_builds::Candidate<'a>> {
    for dir in program.ancestors().skip(1).take(5) {
        let Some(name) = dir.file_name().map(|n| n.to_string_lossy().to_lowercase()) else {
            continue;
        };
        let Some((_, repo)) = GAME_FOLDER_PORTS.iter().find(|(folder, _)| *folder == name) else {
            continue;
        };
        if dir.parent().is_some_and(game_dir_ok) {
            return crate::find_builds::match_remote(repo, list);
        }
    }
    None
}

fn notes(root: &Path) -> String {
    let mut text = String::new();
    for name in ["BUILD.txt", "README.txt", "README.md", "VERSION.txt"] {
        let path = root.join(name);
        if std::fs::metadata(&path).is_ok_and(|m| m.len() <= 256 * 1024) {
            text.push_str(
                &std::fs::read_to_string(&path)
                    .unwrap_or_default()
                    .to_lowercase(),
            );
            text.push('\n');
        }
    }
    text
}

fn named_in<'a>(
    notes: &str,
    list: &'a [crate::find_builds::Candidate<'a>],
    keep: impl Fn(&str) -> bool,
) -> Option<&'a crate::find_builds::Candidate<'a>> {
    list.iter()
        .enumerate()
        .filter_map(|(index, c)| {
            let full = crate::find_builds::normalize_remote(c.repo)?.to_lowercase();
            let path = full
                .split_once('/')
                .map_or(full.as_str(), |(_, p)| p)
                .to_owned();
            (path.contains('/') && path.len() > 5 && keep(&path))
                .then(|| notes.find(&path).map(|at| (path.len(), at, index, c)))
                .flatten()
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)).then(b.2.cmp(&a.2)))
        .map(|(_, _, _, c)| c)
}

fn by_shared_front_end<'a>(
    program: &Path,
    notes: &str,
    list: &'a [crate::find_builds::Candidate<'a>],
) -> Option<&'a crate::find_builds::Candidate<'a>> {
    let root = port_root(program);
    let dir = program.parent()?;
    SHARED_FRONT_ENDS
        .iter()
        .filter(|(name, _)| has_file(dir, name) || has_file(&root, name))
        .find_map(|(_, repo)| {
            let family = repo.rsplit('/').next().unwrap_or(repo).to_lowercase();
            let fork = |path: &str| path.rsplit('/').next().is_some_and(|n| n.contains(&family));
            named_in(notes, list, fork).or_else(|| crate::find_builds::match_remote(repo, list))
        })
}

impl Loose {
    pub(crate) fn identify<'a>(
        &self,
        list: &'a [crate::find_builds::Candidate<'a>],
    ) -> Option<&'a crate::find_builds::Candidate<'a>> {
        use crate::find_builds::{match_name, match_remote, origin_remote};
        if let Some(found) = self
            .repo
            .as_deref()
            .and_then(|repo| match_remote(repo, list))
        {
            return Some(found);
        }
        let program = self.program.as_path();
        for dir in program.ancestors().skip(1).take(6) {
            if dir.join(".git").exists() {
                if let Some(found) = origin_remote(dir).and_then(|r| match_remote(&r, list)) {
                    return Some(found);
                }
            }
        }
        let root = port_root(program);
        let notes = notes(&root);
        let found = by_front_end(program, OWN_FRONT_ENDS, list)
            .or_else(|| in_game_folder(program, list))
            .or_else(|| by_shared_front_end(program, &notes, list))
            .or_else(|| {
                self.hint
                    .as_deref()
                    .and_then(|repo| match_remote(repo, list))
            })
            .or_else(|| named_in(&notes, list, |_| true))
            .or_else(|| {
                root.file_name()
                    .and_then(|n| match_name(&n.to_string_lossy(), list))
            });
        if found.is_some() {
            return found;
        }
        let stem = program
            .file_stem()
            .map(|s| s.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        (!matches!(stem.as_str(), "larp" | "victory"))
            .then(|| match_name(&stem, list))
            .flatten()
            .or_else(|| self.id.as_deref().and_then(|id| match_name(id, list)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn this_machine() {
        let scan = scan();
        for s in &scan.spots {
            println!(
                "spot {} | {} | {} | {:?} | {}",
                s.launcher, s.repo, s.label, s.version, s.program
            );
        }
        for (from, dir) in &scan.game_dirs {
            println!("game {from} | {}", dir.display());
        }
        for (name, dir) in &scan.workspaces {
            println!("workspace {name} | {}", dir.display());
        }
        for l in &scan.loose {
            println!(
                "loose {} | {} | {:?}",
                l.launcher,
                l.program.display(),
                l.data
            );
        }
        println!("kit roots {}", scan.kit_roots.len());
    }

    #[test]
    #[ignore]
    fn search_timing() {
        let local = env_dir("LOCALAPPDATA").unwrap();
        let roaming = env_dir("APPDATA");
        for (root, depth) in search_roots(&local, roaming.as_deref(), &[]) {
            let mut walk = Walk::new();
            walk.go(&root, depth);
            println!(
                "root {} depth {depth}: {} folders, {} ms, {} found",
                root.display(),
                walk.seen,
                walk.started.elapsed().as_millis(),
                walk.found.len()
            );
            for f in &walk.found {
                println!("  {}", f.display());
            }
        }
    }

    #[test]
    fn reads_versions_from_build_notes() {
        assert_eq!(
            version_of("LarpCity v1.3.0 - Windows NVIDIA (UPDATE)").as_deref(),
            Some("v1.3.0")
        );
        assert_eq!(
            version_of("Vodka 0.9.2-beta for AMD").as_deref(),
            Some("v0.9.2-beta")
        );
        assert_eq!(version_of("Official builds only"), None);
    }

    #[test]
    fn finds_the_americas_larpcity_build_with_its_version_and_game() {
        let root = std::env::temp_dir().join(format!("dvr-elsewhere-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let build = root.join("CNF-Larp-Community");
        let game = root.join("Game");
        std::fs::create_dir_all(build.join("bin")).unwrap();
        std::fs::create_dir_all(build.join("data")).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        std::fs::write(build.join("bin").join("larp.exe"), b"x").unwrap();
        std::fs::write(
            build.join("BUILD.txt"),
            "LarpCity v1.3.0 - Windows NVIDIA (UPDATE)\nBranch: x\n",
        )
        .unwrap();
        std::fs::write(game.join(crate::launcher::EXE_NAME), b"x").unwrap();
        std::fs::write(
            build.join("game-dir.txt"),
            format!("\u{feff}{}\n", game.display()),
        )
        .unwrap();
        let config = serde_json::json!({ "CnfCommunityFolder": "", "CnfCommunityTag": "v1.2.0", "GameFolder": "" });
        let mut scan = Scan::default();
        americas(&config, &AmericasHome::on_this_pc(&root, None), &mut scan);
        assert_eq!(scan.spots.len(), 1);
        let spot = &scan.spots[0];
        assert_eq!(spot.repo, "larpcity/larp");
        assert_eq!(spot.version.as_deref(), Some("v1.3.0"));
        assert!(spot.program.ends_with("larp.exe"));
        assert_eq!(scan.game_dirs.len(), 1);
        assert_eq!(scan.game_dirs[0].1, game);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ignores_missing_folders_and_games_without_the_program() {
        let root = std::env::temp_dir().join(format!("dvr-elsewhere-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("NotAGame")).unwrap();
        let config =
            serde_json::json!({ "GameFolder": root.join("NotAGame").display().to_string() });
        let mut scan = Scan::default();
        americas(&config, &AmericasHome::on_this_pc(&root, None), &mut scan);
        assert!(scan.spots.is_empty());
        assert!(scan.game_dirs.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn finds_vodka_from_americas_with_its_saves_in_larp() {
        let local =
            std::env::temp_dir().join(format!("dvr-elsewhere-vodka-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&local);
        let release = local
            .join("AmericasLauncher")
            .join("sources")
            .join("vodka")
            .join("target")
            .join("release");
        std::fs::create_dir_all(&release).unwrap();
        std::fs::write(release.join("vodka.exe"), b"x").unwrap();
        std::fs::create_dir_all(local.join("larp").join("data")).unwrap();
        let mut scan = Scan::default();
        americas(
            &serde_json::json!({}),
            &AmericasHome::on_this_pc(&local, None),
            &mut scan,
        );
        assert_eq!(scan.loose.len(), 1);
        let found = &scan.loose[0];
        assert_eq!(found.launcher, AMERICAS);
        assert!(found.program.ends_with("vodka.exe"));
        assert_eq!(
            found.data.as_deref(),
            Some(local.join("larp").join("data").as_path())
        );
        assert_eq!(
            port_root(&found.program),
            local.join("AmericasLauncher").join("sources").join("vodka")
        );
        let _ = std::fs::remove_dir_all(&local);
    }

    #[test]
    fn a_port_unpacked_by_hand_is_found_and_named() {
        use crate::find_builds::Candidate;
        let root = std::env::temp_dir().join(format!("dvr-elsewhere-hand-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let vodka = root.join("Games").join("my vodka");
        let larp = root.join("Games").join("Larp");
        std::fs::create_dir_all(&vodka).unwrap();
        std::fs::create_dir_all(larp.join("bin")).unwrap();
        std::fs::write(vodka.join("vodka.exe"), b"x").unwrap();
        std::fs::write(larp.join("bin").join("larp.exe"), b"x").unwrap();
        std::fs::write(
            larp.join("README.txt"),
            "Builds come only from https://github.com/larpcity/larp/releases. Based on CNF.",
        )
        .unwrap();
        let list = [
            Candidate {
                repo: "https://git.gtahub.st/recklessfish/CNF-Larp",
                name: "CNF",
                mirror: None,
            },
            Candidate {
                repo: "larpcity/larp",
                name: "LarpCity",
                mirror: None,
            },
            Candidate {
                repo: "skuza-oss/vodka",
                name: "Vodka",
                mirror: None,
            },
        ];
        let found = search_all(&[(root.clone(), 4)]).programs;
        assert_eq!(found.len(), 2);
        let names: Vec<&str> = found
            .iter()
            .filter_map(|p| identify(p, &list))
            .map(|c| c.repo)
            .collect();
        assert!(names.contains(&"larpcity/larp"));
        assert!(names.contains(&"skuza-oss/vodka"));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn identify<'a>(
        program: &Path,
        list: &'a [crate::find_builds::Candidate<'a>],
    ) -> Option<&'a crate::find_builds::Candidate<'a>> {
        Loose {
            program: program.to_path_buf(),
            ..Loose::default()
        }
        .identify(list)
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-elsewhere-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn file(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn quoted(path: &Path) -> String {
        serde_json::to_string(&path.display().to_string()).unwrap()
    }

    #[test]
    fn a_portable_americas_install_brings_its_ports_options_console_and_language() {
        let root = temp("portable");
        let local = root.join("Local");
        let install = root.join("AL");
        let data = install.join("LauncherData");
        let home = data.join("AmericasLauncher");
        let game = root.join("Game");
        file(&game.join(crate::launcher::EXE_NAME), "MZ");
        file(&install.join("AmericasLauncher.exe"), "MZ");
        file(&install.join("portable.txt"), "");
        let city = data.join("CNF-Larp-Community");
        file(&city.join("bin").join("larp.exe"), "MZ");
        file(&city.join("controls.ini"), "profile = classic\n");
        let vodka = home
            .join("sources")
            .join("vodka")
            .join("target")
            .join("release")
            .join("vodka.exe");
        file(&vodka, "MZ");
        let sandbar = home.join("releases").join("sandbar");
        file(&sandbar.join("victory.exe"), "MZ");
        file(
            &sandbar.join(".al-release.txt"),
            "tag=v2.1\nexe=victory.exe\nasset=sandbar.zip\nprerelease=0\nactive=1\nurl=https://github.com/SandBar-developer/VIctory-SandBar\n",
        );
        let stale = home.join("releases").join("custom");
        file(&stale.join("victory.exe"), "MZ");
        file(
            &stale.join(".al-release.txt"),
            "tag=v1\nexe=victory.exe\nactive=1\nurl=https://github.com/someone/else\n",
        );
        let escape = home.join("releases").join("custom2");
        file(&escape.join(".al-release.txt"), "exe=..\\..\\evil.exe\n");
        let bogdy = root.join("Mine").join("bogdy").join("victory.exe");
        file(&bogdy, "MZ");
        file(
            &home.join("config.json"),
            &format!(
                r#"{{
  "GameFolder": {game},
  "GameExe": "",
  "CnfCommunityTag": "v1.3.0",
  "CommunityHdr": {{ "Enable": true, "PeakNits": 1000, "PaperWhite": 200, "MonitorId": "x", "MonitorName": "Screen" }},
  "OneClickCnfConsole": "s",
  "LinkedRunners": {{ "victory-bogdy": {bogdy} }},
  "ConsoleMode": {{ "vodka": "x" }},
  "Resolution": {{ "vodka": "2560x1440" }},
  "CustomRunnerGitUrl": "https://github.com/me/my-victory",
  "Language": "zh-Hant",
  "VodkaRoot": ""
}}"#,
                game = quoted(&game),
                bogdy = quoted(&bogdy),
            ),
        );
        file(
            &home.join("launch-options.json"),
            r#"{
  "runners": {
    "Vodka": {
      "env": {
        "LARP_RT_FAST_TRACE": "1",
        "LARP_DATA_DIR": "C:\\elsewhere",
        "LARP_SHADER_REPLACE": "{sourceDir}\\shader-replace",
        "LARP_FG_NOTE": "{file:notes.txt}",
        "LARP_EMPTY": "",
        "LARP_PIPELINE_WORKERS": 6
      },
      "extraArgs": "-- -skipToIIS"
    },
    "sandbar": {
      "env": { "VICTORY_ASYNC_SUBMIT": "1", "VICTORY_HOME": "D:\\v" },
      "extraArgs": ""
    }
  }
}"#,
        );
        let mut scan = Scan::default();
        let searched = Searched {
            programs: vec![vodka.clone()],
            front_ends: vec![install.join("AmericasLauncher.exe")],
        };
        let mut vodka_sources = Vec::new();
        take_found(&mut scan, searched, &local, None, &mut vodka_sources);
        assert_eq!(vodka_sources, vec![home.join("sources").join("vodka")]);
        assert_eq!(scan.game_dirs, vec![(AMERICAS.to_owned(), game.clone())]);
        assert_eq!(
            scan.languages,
            vec![(AMERICAS.to_owned(), "zh-Hant".to_owned())]
        );
        let spot = scan.spots.iter().find(|s| s.repo == LARPCITY).unwrap();
        assert_eq!(spot.folder, city.display().to_string());
        assert_eq!(
            spot.controls.as_deref(),
            Some(city.join("controls.ini").display().to_string().as_str())
        );
        let found_vodka = scan.loose.iter().find(|l| l.program == vodka).unwrap();
        assert_eq!(found_vodka.repo.as_deref(), Some("skuza-oss/vodka"));
        assert_eq!(
            found_vodka.mods.as_deref(),
            Some(data.join("larp").join("mods").as_path())
        );
        assert_eq!(
            found_vodka.data.as_deref(),
            Some(data.join("larp").join("data").as_path())
        );
        assert_eq!(
            scan.loose.iter().filter(|l| l.program == vodka).count(),
            1,
            "the search does not add it twice"
        );
        let found_sandbar = scan
            .loose
            .iter()
            .find(|l| l.program == sandbar.join("victory.exe"))
            .unwrap();
        assert_eq!(
            found_sandbar.repo.as_deref(),
            Some("SandBar-developer/VIctory-SandBar")
        );
        assert!(found_sandbar.data.is_none());
        assert!(scan
            .loose
            .iter()
            .any(|l| l.program == bogdy && l.repo.as_deref() == Some("ByBogdy/victory-bogdy")));
        assert!(
            !scan.loose.iter().any(|l| l.program.starts_with(&stale)),
            "a release from another repository is not that runner"
        );
        let carried = |repo: &str| scan.carried.iter().find(|c| c.repo == repo).unwrap();
        let larpcity = carried(LARPCITY);
        assert_eq!(larpcity.series_s, Some(true));
        assert_eq!(
            larpcity.switches,
            vec![
                ("LARP_HDR".to_owned(), "1".to_owned()),
                ("LARP_HDR_MAX_NITS".to_owned(), "1000".to_owned()),
                ("LARP_HDR_PAPER_WHITE".to_owned(), "200".to_owned()),
            ]
        );
        let vodka_carry = carried("skuza-oss/vodka");
        assert_eq!(
            vodka_carry.switches,
            vec![
                ("LARP_PIPELINE_WORKERS".to_owned(), "6".to_owned()),
                ("LARP_RT_FAST_TRACE".to_owned(), "1".to_owned()),
                ("LARP_RESOLUTION".to_owned(), "2560x1440".to_owned()),
            ]
        );
        assert_eq!(vodka_carry.args, vec!["-- -skipToIIS".to_owned()]);
        assert_eq!(vodka_carry.series_s, Some(false));
        assert_eq!(
            vodka_carry.from,
            vec![home.join("launch-options.json"), home.join("config.json")]
        );
        let sandbar_carry = carried("SandBar-developer/VIctory-SandBar");
        assert_eq!(
            sandbar_carry.switches,
            vec![("VICTORY_ASYNC_SUBMIT".to_owned(), "1".to_owned())]
        );
        assert!(sandbar_carry.series_s.is_none());
        assert!(scan.kit_roots.contains(&city));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn gimzzy_and_minixs_have_their_own_folders() {
        let root = temp("gimzzy");
        let local = root.join("Local");
        let roaming = root.join("Roaming");
        let gimzzy = local.join("gimzzylarp");
        file(&gimzzy.join("bin").join("larp.exe"), "MZ");
        file(&gimzzy.join("play.cmd"), "@echo off\n");
        let saves = roaming.join("GimzzyLarp").join("data");
        std::fs::create_dir_all(saves.join("7952987A")).unwrap();
        let minixs = local.join("minixs").join("MiniXS.exe");
        file(&minixs, "MZ");
        let home = AmericasHome::on_this_pc(&local, Some(&roaming));
        let mut scan = Scan::default();
        americas(
            &serde_json::json!({ "CnfGimzzyTag": "v0.4", "MiniXsFolder": "" }),
            &home,
            &mut scan,
        );
        let gimzzy_spot = scan
            .spots
            .iter()
            .find(|s| s.repo == "https://git.gtahub.st/gimzzy/GimzzyLarp")
            .unwrap();
        assert_eq!(gimzzy_spot.version.as_deref(), Some("v0.4"));
        assert_eq!(
            gimzzy_spot.data.as_deref(),
            Some(saves.display().to_string().as_str())
        );
        let mini = scan
            .spots
            .iter()
            .find(|s| s.repo == "Androtim/MiniXS")
            .unwrap();
        assert_eq!(mini.program, minixs.display().to_string());
        std::fs::create_dir_all(gimzzy.join("data")).unwrap();
        let linked = root.join("Elsewhere").join("minixs");
        file(&linked.join("MiniXS.exe"), "MZ");
        let mut scan = Scan::default();
        americas(
            &serde_json::json!({ "MiniXsLinkedDir": linked.display().to_string() }),
            &home,
            &mut scan,
        );
        let gimzzy_spot = scan
            .spots
            .iter()
            .find(|s| s.repo.contains("GimzzyLarp"))
            .unwrap();
        assert!(gimzzy_spot.data.is_none(), "its own data folder wins");
        let mini = scan
            .spots
            .iter()
            .find(|s| s.repo == "Androtim/MiniXS")
            .unwrap();
        assert_eq!(
            mini.program,
            linked.join("MiniXS.exe").display().to_string()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_americas_own_vodka_gets_the_shared_larp_data_and_loose_folders_lend_their_kits() {
        let root = temp("guess");
        let local = root.join("Local");
        std::fs::create_dir_all(local.join("larp").join("data")).unwrap();
        let sources = local.join("AmericasLauncher").join("sources").join("vodka");
        let americas_vodka = sources.join("target").join("release").join("vodka.exe");
        file(&americas_vodka, "MZ");
        let other = root.join("Downloads").join("vodka-win64").join("vodka.exe");
        file(&other, "MZ");
        let city = root.join("Games").join("Larp");
        let city_exe = city.join("bin").join("larp.exe");
        file(&city_exe, "MZ");
        file(&city.join("controls.ini"), "jump = B\n");
        let mut scan = Scan::default();
        let searched = Searched {
            programs: vec![americas_vodka.clone(), other.clone(), city_exe.clone()],
            front_ends: Vec::new(),
        };
        take_found(
            &mut scan,
            searched,
            &local,
            None,
            &mut vec![sources.clone()],
        );
        let get = |p: &Path| scan.loose.iter().find(|l| l.program == p).unwrap();
        assert_eq!(get(&americas_vodka).launcher, AMERICAS);
        assert_eq!(
            get(&americas_vodka).data.as_deref(),
            Some(local.join("larp").join("data").as_path())
        );
        assert_eq!(
            get(&americas_vodka).mods.as_deref(),
            Some(local.join("larp").join("mods").as_path())
        );
        assert!(get(&other).data.is_none() && get(&other).launcher.is_empty());
        assert_eq!(
            get(&city_exe).controls.as_deref(),
            Some(city.join("controls.ini").as_path())
        );
        assert!(get(&other).controls.is_none());
        for kit_root in [
            americas_vodka.parent().unwrap().to_path_buf(),
            other.parent().unwrap().to_path_buf(),
            city.join("bin"),
        ] {
            assert!(scan.kit_roots.contains(&kit_root), "{}", kit_root.display());
        }
        assert!(
            !scan.kit_roots.contains(&sources),
            "a source checkout is not walked for kits"
        );
        assert!(!scan.kit_roots.contains(&city));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn kit_roots_skip_whole_drives_big_folders_and_repeats() {
        let big = vec![
            PathBuf::from("C:\\Users\\me"),
            PathBuf::from("C:\\Users\\me\\Downloads"),
        ];
        let mut roots = vec![
            PathBuf::from("D:\\Games\\Larp"),
            PathBuf::from("C:\\Users\\me"),
            PathBuf::from("d:\\games\\larp"),
            PathBuf::from(if cfg!(windows) { "E:\\" } else { "/" }),
            PathBuf::from("D:\\Games\\Larp\\bin"),
            PathBuf::from("c:\\users\\me\\downloads"),
            PathBuf::from("C:\\Users\\me\\Downloads\\vodka-win64"),
        ];
        tidy_kit_roots(&mut roots, &big);
        assert_eq!(
            roots,
            vec![
                PathBuf::from("D:\\Games\\Larp"),
                PathBuf::from("D:\\Games\\Larp\\bin"),
                PathBuf::from("C:\\Users\\me\\Downloads\\vodka-win64"),
            ]
        );
    }

    fn candidates() -> Vec<crate::find_builds::Candidate<'static>> {
        use crate::find_builds::Candidate;
        [
            ("skuza-oss/vodka", "Vodka"),
            ("VGLALALA/vodka-rdna", "Vodka-RDNA"),
            ("recompdev/tequila", "Tequila"),
            ("thelucyyferr/whiskey", "Whiskey"),
            ("larpcity/larp", "LarpCity"),
            ("lameloball2813-ui/cool-fox", "cool-fox"),
            ("DoubleGhosty/cool_fox", "cool_fox"),
            ("ReTerryDavis/ReVIctory", "ReVIctory"),
            ("Marvisak/VIctory", "VIctory"),
            (DARNER, "Darner"),
            ("Androtim/MiniXS", "MiniXS"),
            ("iceboerg00/larp-amd", "larp AMD"),
            ("srmooon/sixmoon", "sixmoon"),
            ("eikkapine/jaxe", "jaxe"),
            ("ProjectLeonida/mandy", "Mandy"),
        ]
        .into_iter()
        .map(|(repo, name)| Candidate {
            repo,
            name,
            mirror: match repo {
                "skuza-oss/vodka" => Some("https://git.gtahub.st/skuza/vodka"),
                "ProjectLeonida/mandy" => Some("https://git.getmandy.ch/Mandy/Mandy"),
                _ => None,
            },
        })
        .collect()
    }

    const VODKA_README: &str = include_str!("../fixtures/elsewhere/vodka-0.6.3-README.md");

    #[test]
    fn vodkas_own_readme_and_launcher_name_vodka_and_not_a_port_it_credits() {
        let root = temp("vodka-readme");
        let list = candidates();
        let install = root.join("VODKA");
        file(&install.join("vodka.exe"), "MZ");
        file(&install.join("vodka-launcher.exe"), "MZ");
        file(&install.join("README.md"), VODKA_README);
        assert_eq!(
            identify(&install.join("vodka.exe"), &list).map(|c| c.repo),
            Some("skuza-oss/vodka")
        );
        let profile = |program: &Path, hint: &str| Loose {
            program: program.to_path_buf(),
            hint: Some(hint.to_owned()),
            ..Loose::default()
        };
        let copied = root.join("Copied").join("vodka.exe");
        file(&copied, "MZ");
        file(&copied.with_file_name("README.md"), VODKA_README);
        assert_eq!(
            profile(&copied, "skuza-oss/vodka")
                .identify(&list)
                .map(|c| c.repo),
            Some("skuza-oss/vodka")
        );
        let rdna = root.join("vodka-rdna-win64");
        file(&rdna.join("vodka.exe"), "MZ");
        file(&rdna.join("vodka-launcher.exe"), "MZ");
        file(
            &rdna.join("README.md"),
            "[VODKA](https://github.com/skuza-oss/vodka) made to run on AMD Radeon cards.\n\nDownload vodka-rdna-win64.zip from the [newest release](https://github.com/VGLALALA/vodka-rdna/releases).\n\n- [recompdev/Tequila](https://github.com/recompdev/tequila/tree/b1bafc7)\n- `iceboerg00/larp-amd`\n- [VIctory](https://github.com/Marvisak/VIctory)\n",
        );
        assert_eq!(
            profile(&rdna.join("vodka.exe"), "skuza-oss/vodka")
                .identify(&list)
                .map(|c| c.repo),
            Some("VGLALALA/vodka-rdna"),
            "the folder's own launcher and notes outrank the profile that points at it"
        );
        let tequila = root.join("Tequila").join("tequila.exe");
        file(&tequila, "MZ");
        file(
            &tequila.with_file_name("README.md"),
            "Tequila, a fork of [VODKA](https://github.com/skuza-oss/vodka).",
        );
        assert_eq!(
            profile(&tequila, "recompdev/tequila")
                .identify(&list)
                .map(|c| c.repo),
            Some("recompdev/tequila")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ports_installed_inside_the_game_folder_are_searched_and_named() {
        let root = temp("rafa");
        let list = candidates();
        let game = root.join("GTA6");
        file(&game.join(crate::launcher::EXE_NAME), "MZ");
        let leonida = game
            .join("mandy")
            .join("d3d12")
            .join("target")
            .join("diag")
            .join("leonida.exe");
        let sixmoon = game.join("sixmoon").join("sixmoon.exe");
        let jaxe = game.join("victory-amd").join("jaxe-amd").join("jaxe.exe");
        for exe in [&leonida, &sixmoon, &jaxe] {
            file(exe, "MZ");
        }
        let roots = search_roots(&root.join("Local"), None, std::slice::from_ref(&game));
        assert!(roots.contains(&(game.clone(), 5)));
        let found = search_all(&[(game.clone(), 5)]).programs;
        for exe in [&leonida, &sixmoon, &jaxe] {
            assert!(found.contains(exe), "{}", exe.display());
        }
        assert_eq!(
            identify(&leonida, &list).map(|c| c.repo),
            Some("ProjectLeonida/mandy")
        );
        assert_eq!(
            identify(&sixmoon, &list).map(|c| c.repo),
            Some("srmooon/sixmoon")
        );
        assert_eq!(
            identify(&jaxe, &list).map(|c| c.repo),
            Some("eikkapine/jaxe")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn front_ends_beside_a_program_name_their_port() {
        let root = temp("front-ends");
        let list = candidates();
        let whiskey = root.join("WHISKEY LAUNCHER");
        file(&whiskey.join("Whiskey.exe"), "MZ");
        file(&whiskey.join("bin").join("larp.exe"), "MZ");
        file(
            &whiskey.join("README.txt"),
            "Based on LarpCity: https://github.com/larpcity/larp",
        );
        let tequila = root.join("tequila-win64");
        file(&tequila.join("tequila.exe"), "MZ");
        file(&tequila.join("tequila-launcher.exe"), "MZ");
        file(
            &tequila.join("README.md"),
            "Tequila, a fork of [VODKA](https://github.com/skuza-oss/vodka).",
        );
        let vodka = root.join("VODKA");
        file(&vodka.join("vodka.exe"), "MZ");
        file(&vodka.join("vodka-launcher.exe"), "MZ");
        let rdna = root.join("rdna");
        file(&rdna.join("vodka.exe"), "MZ");
        file(&rdna.join("vodka-launcher.exe"), "MZ");
        file(
            &rdna.join("README.md"),
            "[VODKA](https://github.com/skuza-oss/vodka) made to run on AMD Radeon cards.\n\nDownload vodka-rdna-win64.zip from the [newest release](https://github.com/VGLALALA/vodka-rdna/releases).",
        );
        let repo_of = |exe: PathBuf| identify(&exe, &list).map(|c| c.repo);
        assert_eq!(
            repo_of(whiskey.join("bin").join("larp.exe")),
            Some("thelucyyferr/whiskey")
        );
        assert_eq!(
            repo_of(tequila.join("tequila.exe")),
            Some("recompdev/tequila")
        );
        assert_eq!(repo_of(vodka.join("vodka.exe")), Some("skuza-oss/vodka"));
        assert_eq!(repo_of(rdna.join("vodka.exe")), Some("VGLALALA/vodka-rdna"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn ports_inside_the_game_folder_are_named_by_their_folder() {
        let root = temp("in-game");
        let list = candidates();
        let game = root.join("GTA6");
        file(&game.join(crate::launcher::EXE_NAME), "MZ");
        let fox = game.join("cool_fox").join("victory.exe");
        file(&fox, "MZ");
        let revictory = game.join("revictory").join("victory.exe");
        file(&revictory, "MZ");
        let loose = root.join("cool_fox").join("victory.exe");
        file(&loose, "MZ");
        assert_eq!(
            identify(&fox, &list).map(|c| c.repo),
            Some("DoubleGhosty/cool_fox")
        );
        assert_eq!(
            identify(&revictory, &list).map(|c| c.repo),
            Some("ReTerryDavis/ReVIctory")
        );
        assert_eq!(
            identify(&loose, &list).map(|c| c.repo),
            Some("lameloball2813-ui/cool-fox"),
            "outside a game folder the name alone decides, as before"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_most_specific_repository_named_in_the_notes_wins() {
        use crate::find_builds::Candidate;
        let root = temp("longest");
        let list = [
            Candidate {
                repo: "skuza-oss/vodka",
                name: "Vodka",
                mirror: None,
            },
            Candidate {
                repo: "skuza-oss/vodka-nightly",
                name: "Vodka nightly",
                mirror: None,
            },
        ];
        let dir = root.join("nightly");
        file(&dir.join("vodka.exe"), "MZ");
        file(
            &dir.join("BUILD.txt"),
            "Built from https://github.com/skuza-oss/vodka-nightly at abc123\n",
        );
        assert_eq!(
            identify(&dir.join("vodka.exe"), &list).map(|c| c.repo),
            Some("skuza-oss/vodka-nightly")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_first_language_dvr_has_wins_and_unknown_ones_are_skipped() {
        use crate::i18n::Locale;
        let tags = |list: &[&str]| -> Vec<(String, String)> {
            list.iter()
                .map(|tag| ("x".to_owned(), (*tag).to_owned()))
                .collect()
        };
        assert_eq!(first_language(&tags(&["th", "uk", "ar"])), Some(Locale::Ar));
        assert_eq!(first_language(&tags(&["zh-Hant"])), Some(Locale::ZhTw));
        assert_eq!(first_language(&tags(&["zh-Hans"])), Some(Locale::ZhCn));
        assert_eq!(first_language(&tags(&["pt"])), Some(Locale::PtBr));
        assert_eq!(first_language(&tags(&["it", "ko"])), None);
        assert_eq!(first_language(&[]), None);
    }

    #[test]
    fn spots_keep_their_keys_and_mods_and_older_records_still_read() {
        let old: Spot = serde_json::from_str(
            r#"{"launcher":"Americas Launcher","repo":"larpcity/larp","label":"LarpCity","folder":"C:\\L","program":"C:\\L\\bin\\larp.exe","version":"v1.3.0"}"#,
        )
        .unwrap();
        assert_eq!(old.keys(), Keys::default());
        let spot = Spot {
            bindings: Some("D:\\Game\\bindings.ini".into()),
            controls: Some(" ".into()),
            mods: Some("D:\\Vodka\\mods".into()),
            ..old
        };
        let keys = spot.keys();
        assert_eq!(keys.bindings, Some(PathBuf::from("D:\\Game\\bindings.ini")));
        assert_eq!(keys.controls, None);
        assert_eq!(keys.mods, Some(PathBuf::from("D:\\Vodka\\mods")));
        let text = serde_json::to_string(&spot).unwrap();
        assert!(text.contains("\"mods\"") && !text.contains("\"data\""));
    }

    #[test]
    fn programs_in_an_earlier_launchers_folder_are_left_to_its_own_adoption() {
        let local = std::env::temp_dir().join("Local");
        let old = vec![("VILauncher".to_owned(), local.join("VILauncher"))];
        let built = local
            .join("vilauncher")
            .join("target")
            .join("owner_port")
            .join("release")
            .join("valhalla.exe");
        assert!(in_workspace(&built, &old));
        assert!(!in_workspace(
            &local.join("VILauncher2").join("valhalla.exe"),
            &old
        ));
        assert!(!in_workspace(&local.join("valhalla.exe"), &old));
        for root in [
            PathBuf::new(),
            local.ancestors().last().unwrap().to_path_buf(),
        ] {
            assert!(!in_workspace(&built, &[("VILauncher".to_owned(), root)]));
        }
        assert!(!in_workspace(&built, &[]));
    }
}
