use crate::dvr_mod_recipes::{self as book, Dest, Host, Recipe, Role};
use crate::notify::Ctx;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Family {
    Larp,
    Vodka,
    Victory,
    Darner,
    Mandy,
}

impl Family {
    pub(crate) const ALL: [Family; 5] = [
        Family::Vodka,
        Family::Larp,
        Family::Victory,
        Family::Darner,
        Family::Mandy,
    ];

    pub(crate) fn native_loader(self) -> bool {
        matches!(self, Family::Larp | Family::Vodka | Family::Mandy)
    }

    pub(crate) fn of(program: &Path) -> Option<Family> {
        let full = program.to_string_lossy().to_ascii_lowercase();
        let name = full.rsplit(['/', '\\']).next()?;
        match name {
            "larp.exe" => Some(Family::Larp),
            "vodka.exe" | "tequila.exe" => Some(Family::Vodka),
            "victory.exe" | "foxhound.exe" | "revictory.exe" | "oceandrive.exe" => {
                Some(Family::Victory)
            }
            "darner.exe" => Some(Family::Darner),
            "leonida.exe" => Some(Family::Mandy),
            _ => {
                let stem = name.strip_suffix(".exe")?;
                if crate::own_launcher::is_launcher_name(stem) {
                    None
                } else if stem.starts_with("vodka") || stem.starts_with("tequila") {
                    Some(Family::Vodka)
                } else if stem.starts_with("larp") {
                    Some(Family::Larp)
                } else if stem.starts_with("darner") {
                    Some(Family::Darner)
                } else if stem.starts_with("leonida") {
                    Some(Family::Mandy)
                } else if ["victory", "foxhound", "revictory", "oceandrive"]
                    .iter()
                    .any(|word| stem.starts_with(word))
                {
                    Some(Family::Victory)
                } else {
                    None
                }
            }
        }
    }
}

#[test]
fn a_ports_family_follows_its_runtime_not_its_front_end() {
    let of = |name: &str| Family::of(Path::new(name));
    assert_eq!(of(r"C:\x\vodka.exe"), Some(Family::Vodka));
    assert_eq!(of(r"C:\x\VODKA.exe"), Some(Family::Vodka));
    assert_eq!(of(r"C:\x\vodka-nightly.exe"), Some(Family::Vodka));
    assert_eq!(of(r"C:\x\larp-nerr.exe"), Some(Family::Larp));
    assert_eq!(of(r"C:\x\vodka-launcher.exe"), None);
    assert_eq!(of(r"C:\x\tequila.exe"), Some(Family::Vodka));
    assert_eq!(of(r"C:\x\tequila-launcher.exe"), None);
    assert_eq!(of(r"C:\x\bin\larp.exe"), Some(Family::Larp));
    assert_eq!(of(r"C:\x\Whiskey.exe"), None);
    assert_eq!(of(r"C:\x\notes.exe"), None);
    assert_eq!(of(r"C:\x\leonida.exe"), Some(Family::Mandy));
    assert_eq!(of(r"C:\x\leonida-launcher.exe"), None);
    assert_eq!(of(r"C:\x\mandy-launcher.exe"), None);
    assert_eq!(of(r"C:\x\Mandy.exe"), None);
}

const OFF: [&str; 2] = [".disabled", ".off"];
const MAX_SNIFF: u64 = 32 << 20;
const MAX_LISTED: usize = 200;
pub(crate) const WHISKEY_RECORD: &str = ".whiskey-addon.json";

#[derive(Clone, Serialize, Deserialize, Debug)]
pub(crate) struct Installed {
    pub id: String,
    pub tag: String,
    pub sha256: String,
    pub verified: bool,
    pub family: Family,
    pub files: Vec<PathBuf>,
    pub backups: Vec<(PathBuf, PathBuf)>,
    pub tool: Option<PathBuf>,
    #[serde(default)]
    pub off: bool,
    #[serde(default)]
    pub by: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub kind: Option<book::Kind>,
    #[serde(default)]
    pub parked: Vec<(PathBuf, PathBuf)>,
    #[serde(default)]
    pub uninstall: Option<Vec<String>>,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(default)]
    pub date: Option<String>,
}

#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct Managed {
    pub tool: &'static str,
    pub folder: String,
    pub mods: Vec<ManagedMod>,
}

#[derive(Serialize, Debug, PartialEq)]
pub(crate) struct ManagedMod {
    pub name: String,
    pub on: bool,
    pub version: Option<String>,
    pub path: PathBuf,
}

#[derive(Clone, Serialize, Debug)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Job {
    Running,
    Ready {
        preview: crate::dvr_mod_engine::Preview,
    },
    Done,
    Failed {
        error: String,
    },
}

#[derive(Serialize, Debug)]
pub(crate) struct ModState {
    pub id: String,
    pub families: Vec<Family>,
    pub nvidia_only: bool,
    pub needs: Option<String>,
    pub tool: bool,
    pub kind: book::Kind,
    pub fits: bool,
    pub installed: Option<Installed>,
    pub job: Option<Job>,
    pub note: Option<String>,
    pub progress: Option<crate::dvr_mod_engine::Progress>,
    pub previous: Option<String>,
    pub update: Option<crate::dvr_mod_engine::Update>,
    pub switchable: bool,
}

#[derive(Serialize, Debug)]
pub(crate) struct View {
    pub family: Option<Family>,
    pub mods: Vec<ModState>,
}

pub(crate) static JOBS: Mutex<BTreeMap<String, Job>> = Mutex::new(BTreeMap::new());
pub(crate) static NOTES: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

#[derive(Clone, Debug)]
pub(crate) struct Port {
    pub exe: PathBuf,
    pub family: Family,
    pub mods: Option<PathBuf>,
    pub found_mods: Vec<PathBuf>,
    pub game: Option<PathBuf>,
    pub reshade: Option<PathBuf>,
    pub reshade_ready: bool,
    pub version: Option<String>,
    pub nvidia: bool,
}

impl Port {
    pub(crate) fn from_program(exe: PathBuf) -> Option<Port> {
        Family::of(&exe).map(|family| Port {
            exe,
            family,
            mods: None,
            found_mods: Vec::new(),
            game: None,
            reshade: None,
            reshade_ready: false,
            version: None,
            nvidia: false,
        })
    }

    pub(crate) fn with_found_mods(mut self, mods: Vec<PathBuf>) -> Port {
        self.found_mods = mods;
        self
    }

    pub(crate) fn tequila(&self) -> bool {
        self.exe.file_name().is_some_and(|n| {
            n.to_string_lossy()
                .to_ascii_lowercase()
                .starts_with("tequila")
        })
    }

    pub(crate) fn mods_dirs(&self) -> Vec<PathBuf> {
        let mut out: Vec<PathBuf> = self.dir(Dest::Mods).into_iter().collect();
        for dir in &self.found_mods {
            add_path(&mut out, dir.clone());
        }
        out
    }

    fn look_in(&self, look: Dest) -> Vec<PathBuf> {
        match look {
            Dest::Mods => self.mods_dirs(),
            other => self.dir(other).into_iter().collect(),
        }
    }

    pub(crate) fn exe_dir(&self) -> PathBuf {
        self.exe.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    pub(crate) fn translation_runner(&self) -> PathBuf {
        match self.family {
            Family::Vodka => self.exe_dir(),
            _ => self.larp_root(),
        }
    }

    fn larp_root(&self) -> PathBuf {
        let dir = self.exe_dir();
        let in_bin = dir
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("bin"));
        if in_bin {
            dir.parent().map(Path::to_path_buf).unwrap_or(dir)
        } else {
            dir
        }
    }

    pub(crate) fn dir(&self, dest: Dest) -> Option<PathBuf> {
        Some(match dest {
            Dest::Exe | Dest::Vise => self.exe_dir(),
            Dest::Mods => match self.family {
                Family::Larp | Family::Mandy => self.larp_root().join("mods"),
                Family::Vodka => self
                    .mods
                    .clone()
                    .unwrap_or_else(|| self.exe_dir().join("mods")),
                Family::Victory => local_app_data()?.join("victory").join("mods"),
                Family::Darner => darner_home()?.join("mods"),
            },
            Dest::Root => self.larp_root(),
            Dest::Mfg => self.exe_dir().join("mfg"),
            Dest::Reshade => self.reshade.clone().unwrap_or_else(|| self.exe_dir()),
            Dest::Viper => viper_home()?,
            Dest::Game => self.game.clone().filter(|g| g.is_absolute())?,
        })
    }

    pub(crate) fn key(&self) -> String {
        match self.family {
            Family::Victory => "victory".into(),
            Family::Darner => "darner".into(),
            _ => {
                let path = self.larp_root().to_string_lossy().to_ascii_lowercase();
                let digest = ring::digest::digest(&ring::digest::SHA256, path.as_bytes());
                format!(
                    "{}-{}",
                    match self.family {
                        Family::Vodka => "vodka",
                        Family::Mandy => "mandy",
                        _ => "larp",
                    },
                    hex(&digest.as_ref()[..6])
                )
            }
        }
    }
}

fn viper_home() -> Option<PathBuf> {
    std::env::var_os("VIPER_HOME")
        .filter(|h| !h.is_empty() && !cfg!(test))
        .map(PathBuf::from)
        .or_else(|| local_app_data().map(|d| d.join("VIper")))
}

fn local_app_data() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
}

fn darner_home() -> Option<PathBuf> {
    std::env::var_os("DARNER_HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .or_else(|| local_app_data().map(|d| d.join("darner")))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn store() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("dvr-mods-store-{}", std::process::id()));
    }
    crate::launcher::workspace().join("dvr-mods")
}

pub(crate) fn manifest_path(port_key: &str, id: &str) -> PathBuf {
    store().join(port_key).join(format!("{id}.json"))
}

pub(crate) fn read_manifest(port_key: &str, id: &str) -> Option<Installed> {
    let own = fs::read_to_string(manifest_path(port_key, id))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok());
    if own.is_some() || cfg!(test) {
        return own;
    }
    adopt_tool(&store(), port_key, id)
}

fn adopt_tool(root: &Path, port_key: &str, id: &str) -> Option<Installed> {
    if !book::recipe(id).is_some_and(|r| r.kind == book::Kind::Tool) {
        return None;
    }
    let family = port_key.split('-').next()?;
    let found = fs::read_dir(root)
        .ok()?
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name != port_key && name.split('-').next() == Some(family)
        })
        .filter_map(|entry| fs::read_to_string(entry.path().join(format!("{id}.json"))).ok())
        .filter_map(|text| serde_json::from_str::<Installed>(&text).ok())
        .find(|m| m.tool.as_ref().is_some_and(|tool| tool.is_file()))?;
    let path = root.join(port_key).join(format!("{id}.json"));
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(&found) {
        let _ = fs::write(&path, text);
    }
    Some(found)
}

fn plain_path(path: &Path) -> String {
    let text = path.to_string_lossy().replace('/', "\\");
    let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
    text.trim_end_matches('\\').to_lowercase()
}

pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    plain_path(a) == plain_path(b)
}

fn add_path(list: &mut Vec<PathBuf>, dir: PathBuf) {
    if !list.iter().any(|known| same_path(known, &dir)) {
        list.push(dir);
    }
}

pub(crate) fn at(dir: &Path, name: &str) -> PathBuf {
    name.split('/')
        .fold(dir.to_path_buf(), |path, part| path.join(part))
}

fn mentions(path: &Path, text: &str) -> bool {
    let Ok(file) = File::open(path) else {
        return false;
    };
    let mut bytes = Vec::new();
    if file.take(MAX_SNIFF).read_to_end(&mut bytes).is_err() {
        return false;
    }
    let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    [text.as_bytes(), wide.as_slice()]
        .iter()
        .any(|needle| bytes.windows(needle.len()).any(|window| window == *needle))
}

fn read_capped(path: &Path, cap: u64) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(cap).read_to_end(&mut bytes).ok()?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    Some(String::from_utf8_lossy(bytes).into_owned())
}

fn local_folder(text: &str) -> Option<PathBuf> {
    let text = text.trim().trim_matches('"').trim();
    let separator = |c: char| c == '\\' || c == '/';
    let mut chars = text.chars();
    let doubled = chars.next().is_some_and(separator) && chars.next().is_some_and(separator);
    let path = Path::new(text);
    (path.is_absolute() && !doubled && !text.contains("://")).then(|| path.to_path_buf())
}

#[derive(Debug, PartialEq)]
pub(crate) struct Listed {
    layer: String,
    folders: Vec<PathBuf>,
}

fn parse_installs(text: &str) -> Vec<Listed> {
    text.lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split('|').collect();
            let [layer, _, target, mods] = fields.as_slice() else {
                return None;
            };
            let mods = local_folder(mods)?;
            Some(Listed {
                layer: layer.trim().to_ascii_lowercase(),
                folders: std::iter::once(mods).chain(local_folder(target)).collect(),
            })
        })
        .collect()
}

pub(crate) fn kerosene_listing() -> Vec<Listed> {
    local_app_data()
        .and_then(|dir| read_capped(&dir.join("Kerosene").join("installs.txt"), 1 << 20))
        .map(|text| parse_installs(&text))
        .unwrap_or_default()
}

fn kerosene_dirs(port: &Port, listed: &[Listed]) -> Vec<PathBuf> {
    let mut homes = vec![port.exe_dir(), port.larp_root()];
    homes.extend(port.mods_dirs());
    let word = match port.family {
        Family::Victory => Some("victory"),
        Family::Darner => Some("darner"),
        _ => None,
    };
    let mut out = Vec::new();
    for line in listed {
        let same_family = word.is_some_and(|w| line.layer.contains(w));
        for folder in &line.folders {
            if same_family || homes.iter().any(|home| same_path(home, folder)) {
                add_path(&mut out, folder.clone());
                add_path(&mut out, folder.join("mods"));
            }
        }
    }
    out
}

struct WhiskeyAddon {
    name: Option<String>,
    version: Option<String>,
    on: bool,
}

fn short_text(text: &str) -> bool {
    (1..=60).contains(&text.chars().count()) && !text.chars().any(char::is_control)
}

fn looks_like_version(text: &str) -> bool {
    let digits = text.strip_prefix(['v', 'V']).unwrap_or(text).chars().next();
    short_text(text) && digits.is_some_and(|c| c.is_ascii_digit())
}

fn whiskey_addon(dir: &Path) -> Option<WhiskeyAddon> {
    let text = read_capped(&dir.join(WHISKEY_RECORD), 64 << 10)?;
    let meta: serde_json::Value = serde_json::from_str(&text).ok()?;
    let text_of = |key: &str| {
        meta[key]
            .as_str()
            .map(str::trim)
            .filter(|s| short_text(s))
            .map(str::to_owned)
    };
    Some(WhiskeyAddon {
        name: text_of("name"),
        version: text_of("version").filter(|v| looks_like_version(v)),
        on: meta["enabled"].as_bool().unwrap_or(true),
    })
}

pub(crate) fn found_in_place(recipe: &Recipe, port: &Port) -> Option<Installed> {
    found_with(recipe, port, &kerosene_listing())
}

pub(crate) fn found_with(recipe: &Recipe, port: &Port, listed: &[Listed]) -> Option<Installed> {
    if recipe.marks.is_empty() {
        return None;
    }
    let kerosene = if recipe.id == "kerosene" {
        kerosene_dirs(port, listed)
    } else {
        Vec::new()
    };
    let (mut files, mut extras) = (Vec::new(), Vec::new());
    let mut by = None;
    let (mut switch_on, mut part_off) = (false, false);
    for mark in &recipe.marks {
        let mut dirs = port.look_in(mark.look);
        if mark.look == Dest::Mods {
            for dir in &kerosene {
                add_path(&mut dirs, dir.clone());
            }
        }
        let name = mark.name.trim_end_matches('/');
        let folder = name.len() < mark.name.len();
        let named = |path: &Path| {
            if folder {
                path.is_dir()
            } else {
                path.is_file()
                    && mark
                        .inside
                        .as_deref()
                        .is_none_or(|text| mentions(path, text))
            }
        };
        let (mut on, mut off) = (false, false);
        for dir in &dirs {
            let plain = Some(at(dir, name)).filter(|path| named(path));
            let mut parked: Vec<PathBuf> = OFF
                .iter()
                .map(|suffix| at(dir, &format!("{name}{suffix}")))
                .filter(|path| named(path))
                .collect();
            if mark.look == Dest::Mods && !folder && !name.contains('/') {
                let aside = dir.join("disabled").join(name);
                if named(&aside) {
                    parked.push(aside);
                }
            }
            if plain.is_none() && parked.is_empty() {
                continue;
            }
            let list = if mark.role == Role::Extra {
                &mut extras
            } else {
                &mut files
            };
            if let Some(path) = plain {
                if mark.role == Role::Parked {
                    off = true;
                } else {
                    on = true;
                }
                add_path(list, path);
            }
            off |= !parked.is_empty();
            for path in parked {
                add_path(list, path);
            }
            if mark.role != Role::Extra && kerosene.iter().any(|k| same_path(k, dir)) {
                by = Some("Kerosene".to_owned());
            }
        }
        match mark.role {
            Role::Part => part_off |= off && !on,
            Role::Switch | Role::Parked => switch_on |= on,
            Role::Extra => {}
        }
    }
    if files.is_empty() {
        return None;
    }
    for path in extras {
        add_path(&mut files, path);
    }
    let has_switch = recipe
        .marks
        .iter()
        .any(|m| matches!(m.role, Role::Switch | Role::Parked));
    let mut version = None;
    if let Some(record) = recipe
        .whiskey
        .as_deref()
        .and_then(|sub| whiskey_addon(&port.exe_dir().join(sub)))
    {
        by = Some("Whiskey".to_owned());
        version = record.version;
    }
    Some(Installed {
        id: recipe.id.clone(),
        tag: "found".into(),
        sha256: String::new(),
        verified: false,
        family: port.family,
        files,
        backups: Vec::new(),
        tool: None,
        off: (has_switch && !switch_on) || part_off,
        by,
        version,
        source: Some(recipe.key()),
        kind: Some(recipe.kind),
        parked: Vec::new(),
        uninstall: None,
        needs: Vec::new(),
        date: None,
    })
}

pub(crate) fn manifests(port_key: &str) -> Vec<Installed> {
    let mut out: Vec<Installed> = fs::read_dir(store().join(port_key))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let id = name.strip_suffix(".json")?.to_owned();
            read_manifest(port_key, &id).filter(|m| m.id == id)
        })
        .collect();
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

pub(crate) fn spot_mods(spots: &[crate::elsewhere::Spot], exe: &Path) -> Vec<PathBuf> {
    let root = crate::elsewhere::port_root(exe);
    let mut out = Vec::new();
    for spot in spots
        .iter()
        .filter(|s| same_path(Path::new(&s.program), exe) || same_path(Path::new(&s.folder), &root))
    {
        let home = Path::new(&spot.folder);
        if home.is_absolute() {
            add_path(&mut out, home.join("mods"));
        }
    }
    out
}

fn mods_in(folder: &Path) -> Vec<ManagedMod> {
    let mut mods: Vec<ManagedMod> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            let (rest, on) = OFF
                .iter()
                .find_map(|suffix| lower.strip_suffix(suffix))
                .map_or((lower.as_str(), true), |rest| (rest, false));
            let stem = rest.strip_suffix(".dll").filter(|s| !s.is_empty())?.len();
            Some(ManagedMod {
                name: name[..stem].to_owned(),
                on,
                version: None,
                path: entry.path(),
            })
        })
        .take(MAX_LISTED)
        .collect();
    mods.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then(b.on.cmp(&a.on))
    });
    mods
}

fn viper(game: &Path) -> Option<Managed> {
    if !game.join("viper.toml").is_file() {
        return None;
    }
    let folder = game.join("mods");
    let mods = mods_in(&folder);
    (!mods.is_empty()).then(|| Managed {
        tool: "VIper",
        mods,
        folder: folder.display().to_string(),
    })
}

fn whiskey_addons(port: &Port) -> Option<Managed> {
    let folder = port.exe_dir().join("addons");
    let mut mods: Vec<ManagedMod> = fs::read_dir(&folder)
        .ok()?
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .take(MAX_LISTED)
        .filter_map(|entry| {
            let record = whiskey_addon(&entry.path())?;
            Some(ManagedMod {
                name: record
                    .name
                    .unwrap_or_else(|| entry.file_name().to_string_lossy().into_owned()),
                on: record.on,
                version: record.version,
                path: entry.path(),
            })
        })
        .collect();
    if mods.is_empty() {
        return None;
    }
    mods.sort_by_key(|m| m.name.to_lowercase());
    Some(Managed {
        tool: "Whiskey",
        folder: folder.display().to_string(),
        mods,
    })
}

pub(crate) fn managed(port: Option<&Port>, game: Option<&Path>) -> Vec<Managed> {
    let game = game.filter(|g| g.is_absolute());
    [game.and_then(viper), port.and_then(whiskey_addons)]
        .into_iter()
        .flatten()
        .collect()
}

pub(crate) fn remove_managed(
    port: Option<&Port>,
    game: Option<&Path>,
    path: &Path,
) -> Result<(), String> {
    let hit = managed(port, game)
        .into_iter()
        .flat_map(|g| g.mods)
        .find(|m| same_path(&m.path, path))
        .ok_or("This mod is no longer there.")?;
    let gone = if hit.path.is_dir() {
        fs::remove_dir_all(&hit.path)
    } else {
        fs::remove_file(&hit.path)
    };
    gone.map_err(|e| {
        format!(
            "could not remove {} ({e}): is the game running?",
            hit.path.display()
        )
    })
}

fn job_key(port_key: &str, id: &str) -> String {
    crate::dvr_mod_engine::job_key(port_key, id)
}

pub(crate) fn view(port: Option<&Port>, nvidia: bool) -> View {
    let jobs = JOBS.lock().unwrap().clone();
    let notes = NOTES.lock().unwrap().clone();
    let listed = if port.is_some() {
        kerosene_listing()
    } else {
        Vec::new()
    };
    let key = port.map(Port::key);
    let updates = key
        .as_deref()
        .map(crate::dvr_mod_engine::cached_updates)
        .unwrap_or_default();
    let mods = book::recipes()
        .iter()
        .map(|r| {
            let families = r.families();
            let fits = port.is_some_and(|p| families.contains(&p.family))
                && (!r.nvidia_only || nvidia)
                && cfg!(windows);
            let installed = key
                .as_deref()
                .and_then(|k| read_manifest(k, &r.id))
                .or_else(|| port.and_then(|p| found_with(r, p, &listed)));
            let switchable = port.is_some_and(|p| {
                installed.as_ref().is_some_and(|m| {
                    m.tag != "found"
                        && (m.off
                            || m.files
                                .iter()
                                .any(|f| crate::dvr_mod_engine::parked_path(p, f).is_some()))
                })
            });
            let job = key.as_deref().map(|k| job_key(k, &r.id));
            ModState {
                id: r.id.clone(),
                families,
                nvidia_only: r.nvidia_only,
                needs: r.needs.first().map(|n| n.id.clone()),
                tool: r.kind != book::Kind::Files,
                kind: r.kind,
                fits,
                installed,
                job: job.as_ref().and_then(|k| jobs.get(k).cloned()),
                note: job.as_ref().and_then(|k| notes.get(k).cloned()),
                progress: job.as_deref().and_then(crate::dvr_mod_engine::progress_of),
                previous: key
                    .as_deref()
                    .and_then(|k| crate::dvr_mod_engine::previous_tag(k, &r.id)),
                update: updates.iter().find(|u| u.id == r.id).cloned(),
                switchable,
            }
        })
        .collect();
    View {
        family: port.map(|p| p.family),
        mods,
    }
}

pub(crate) fn start(id: &str, port: Port, remove: bool, ctx: &Ctx) -> Result<(), String> {
    use crate::dvr_mod_engine::{run, Step, Target};
    let recipe = book::recipe(id).ok_or_else(|| format!("Unknown mod: {id}"))?;
    if !remove && recipe.plan_for(port.family).is_none() {
        return Err("This mod does not support this port.".into());
    }
    let step = if remove { Step::Remove } else { Step::Install };
    run(Target::Recipe(recipe), port, step, ctx)
}

fn translation_hints(port: &Port, game: &Path, local: &Path) -> Vec<(PathBuf, String, bool)> {
    let game = game
        .display()
        .to_string()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_string();
    let runner = port.translation_runner();
    let remembered = local.join("GTA6Arabic");
    let mut out = vec![
        (remembered.join("game-path.txt"), game.clone(), true),
        (
            remembered.join("cnf-path.txt"),
            runner.display().to_string(),
            true,
        ),
    ];
    match port.family {
        Family::Vodka => out.push((
            runner.join("launcher-config.json"),
            serde_json::json!({ "paths": { "gameDir": game } }).to_string(),
            false,
        )),
        Family::Larp => out.push((runner.join("game-dir.txt"), game, false)),
        _ => {}
    }
    out
}

pub(crate) fn point_translation(port: &Port, game: &Path) {
    let Some(local) = local_app_data() else {
        return;
    };
    if game.as_os_str().is_empty() || !game.is_dir() {
        return;
    }
    for (path, text, replace) in translation_hints(port, game, &local) {
        if !replace && path.exists() {
            continue;
        }
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&path, text);
    }
}

pub(crate) fn open_tool(id: &str, port: &Port) -> Result<(), String> {
    open_tool_with(id, port, None)
}

pub(crate) fn open_tool_with(id: &str, port: &Port, file: Option<&Path>) -> Result<(), String> {
    let installed = read_manifest(&port.key(), id).ok_or("Not installed.")?;
    let tool = installed.tool.ok_or("Not a tool.")?;
    if !tool.is_file() {
        return Err("The program is gone: install it again.".into());
    }
    if id == crate::dvr_cars::TOOL {
        crate::dvr_cars::point(port, &tool);
    }
    let mut c = std::process::Command::new(&tool);
    if let Some(file) = file {
        c.arg(file);
    }
    if let Some(dir) = tool.parent() {
        c.current_dir(dir);
    }
    c.spawn().map(|_| ()).map_err(|e| {
        let name = tool.file_name().unwrap_or_default().to_string_lossy();
        crate::elevation::blocked_start(&e, &name).unwrap_or_else(|| e.to_string())
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ArabicStep {
    Install,
    MenusArabic,
    MenusEnglish,
    Remove,
}

fn arabic_args(step: ArabicStep, game: &Path, fresh: bool) -> Vec<String> {
    let game = game
        .display()
        .to_string()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_string();
    let mut args = match step {
        ArabicStep::Install => vec!["--install".to_owned(), game],
        ArabicStep::MenusArabic => vec!["--ui".to_owned(), game, "ar".to_owned()],
        ArabicStep::MenusEnglish => vec!["--ui".to_owned(), game, "en".to_owned()],
        ArabicStep::Remove => vec!["--uninstall".to_owned(), game],
    };
    if step == ArabicStep::Install && fresh {
        args.extend(["--ui".to_owned(), "ar".to_owned()]);
    }
    args
}

fn readable(text: String) -> Option<String> {
    let text = text.trim().to_owned();
    (!text.is_empty() && !text.contains('\u{FFFD}')).then_some(text)
}

fn installer_error(stderr: &str) -> Option<String> {
    let mut error: Option<String> = None;
    let mut shown = None;
    for line in stderr.lines() {
        if let Some(text) = line.strip_prefix("shown: ") {
            shown = readable(text.replace(" | ", "\n"));
        } else if let Some(text) = line.strip_prefix("error: ") {
            error = Some(text.to_owned());
        } else if let Some(error) = error.as_mut().filter(|_| shown.is_none()) {
            error.push('\n');
            error.push_str(line);
        }
    }
    shown.or_else(|| error.and_then(readable))
}

fn run_installer(program: &Path, args: &[String], note: &dyn Fn(String)) -> Result<(), String> {
    let mut c = std::process::Command::new(program);
    c.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if let Some(dir) = program.parent() {
        c.current_dir(dir);
    }
    crate::platform::configure_background_command(&mut c);
    let mut child = c.spawn().map_err(|e| {
        let name = program.file_name().unwrap_or_default().to_string_lossy();
        crate::elevation::blocked_start(&e, &name).unwrap_or_else(|| e.to_string())
    })?;
    let stderr = child.stderr.take();
    let errors = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut stream) = stderr {
            let _ = stream.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).replace("\r\n", "\n")
    });
    if let Some(out) = child.stdout.take() {
        let mut reader = BufReader::new(out);
        let mut line = Vec::new();
        while reader.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            if let Some(text) = readable(String::from_utf8_lossy(&line).into_owned()) {
                note(text);
            }
            line.clear();
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let errors = errors.join().unwrap_or_default();
    if status.success() {
        return Ok(());
    }
    Err(installer_error(&errors).unwrap_or_else(|| {
        crate::i18n::localize(msg_str!(
            "The translation's installer stopped with an error. Open it with the button to see why."
        ))
    }))
}

fn arabic_done(step: ArabicStep, game: &Path) -> Result<(), String> {
    let state = crate::arabic::translation(game);
    let fine = match step {
        ArabicStep::Install => state.translated && !state.broken,
        ArabicStep::MenusArabic => state.translated && state.menus == "ar",
        ArabicStep::MenusEnglish => state.translated && state.menus == "en",
        ArabicStep::Remove => !state.translated,
    };
    if fine {
        Ok(())
    } else {
        Err(crate::i18n::localize(msg_str!(
            "The translation's installer finished, but the game did not change. Open it with the button to see why."
        )))
    }
}

pub(crate) fn start_arabic(
    step: ArabicStep,
    port: Port,
    game: PathBuf,
    ours: Vec<PathBuf>,
    ctx: &Ctx,
) -> Result<(), String> {
    let id = "enmaArabic";
    let installed = read_manifest(&port.key(), id)
        .ok_or_else(|| crate::i18n::localize(msg_str!("Get the translation's installer first.")))?;
    let tool = installed
        .tool
        .filter(|tool| tool.is_file())
        .ok_or_else(|| {
            crate::i18n::localize(msg_str!(
                "The translation's installer is gone: get it again."
            ))
        })?;
    if game.as_os_str().is_empty() || !game.join(crate::launcher::EXE_NAME).is_file() {
        return Err(crate::i18n::localize(msg_str!(
            "Choose the game folder first: the translation is made in the game's own files."
        )));
    }
    let runner = port.translation_runner();
    let busy = [
        runner.as_path(),
        port.exe_dir().as_path(),
        tool.parent().unwrap_or(&tool),
    ]
    .into_iter()
    .any(crate::platform::programs_running_under);
    if busy {
        return Err(crate::i18n::localize(msg_str!(
            "Close the game, the port's own launcher and the translation's installer window first, then try again."
        )));
    }
    let key = job_key(&port.key(), id);
    {
        let mut jobs = JOBS.lock().unwrap();
        if matches!(jobs.get(&key), Some(Job::Running)) {
            return Ok(());
        }
        jobs.insert(key.clone(), Job::Running);
    }
    NOTES.lock().unwrap().remove(&key);
    ctx.request_repaint();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let fresh = !crate::arabic::game_translated(&game);
        let args = arabic_args(step, &game, fresh);
        let notes_key = key.clone();
        let painter = ctx.clone();
        let note = move |line: String| {
            NOTES.lock().unwrap().insert(notes_key.clone(), line);
            painter.request_repaint();
        };
        let result = run_installer(&tool, &args, &note).and_then(|()| arabic_done(step, &game));
        if step == ArabicStep::Install && crate::arabic::game_translated(&game) {
            crate::dvr_translation::turn_off(&ours);
        }
        if result.is_ok() && step == ArabicStep::Remove {
            crate::arabic::forget_cores(&port.exe);
        }
        let job = match result {
            Ok(()) => Job::Done,
            Err(error) => Job::Failed {
                error: crate::report::scrub(&error, &[]),
            },
        };
        JOBS.lock().unwrap().insert(key, job);
        ctx.request_repaint();
    });
    Ok(())
}

#[derive(Deserialize, Clone, Default, Debug)]
pub(crate) struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub assets: Vec<Asset>,
}

#[derive(Deserialize, Clone, Debug)]
pub(crate) struct Asset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub digest: Option<String>,
    #[serde(default)]
    pub uuid: Option<String>,
    #[serde(default)]
    pub size: u64,
}

pub(crate) fn sources(host: &Host, asset: &Asset) -> Vec<String> {
    let mut out = Vec::new();
    if let (Host::Gitea(base, _), Some(id)) = (host, asset.uuid.as_deref()) {
        if !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
        {
            out.push(format!("{base}/attachments/{id}"));
        }
    }
    out.push(asset.browser_download_url.clone());
    out
}

#[cfg(test)]
#[test]
fn gitea_files_come_straight_from_the_host_first() {
    let asset = |uuid: Option<&str>| Asset {
        name: "GTA6-Arabic.exe".into(),
        browser_download_url:
            "https://git.gtahub.st/enma/gta6-arabic/releases/download/v1/GTA6-Arabic.exe".into(),
        digest: None,
        uuid: uuid.map(String::from),
        size: 0,
    };
    let gitea = Host::Gitea("https://git.gtahub.st".into(), "enma/gta6-arabic".into());
    assert_eq!(
        sources(&gitea, &asset(Some("0f71e555-36ea-416f-a726-f915938599ca"))),
        [
            "https://git.gtahub.st/attachments/0f71e555-36ea-416f-a726-f915938599ca",
            "https://git.gtahub.st/enma/gta6-arabic/releases/download/v1/GTA6-Arabic.exe",
        ]
    );
    assert_eq!(sources(&gitea, &asset(Some("../x"))).len(), 1);
    assert_eq!(sources(&gitea, &asset(None)).len(), 1);
    assert_eq!(
        sources(&Host::GitHub("a/b".into()), &asset(Some("0f71e555"))).len(),
        1
    );
}

fn forge_get(url: &str) -> Result<Vec<u8>, String> {
    match crate::net::agent()
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(Duration::from_secs(60))
        .call()
    {
        Ok(response) => crate::net::capped(response, 4 << 20).map_err(|e| e.to_string()),
        Err(ureq::Error::Status(404, _)) => Err("norelease".into()),
        Err(ureq::Error::Status(451, _)) => Err("gone".into()),
        Err(e) => Err(format!("could not read the release ({e})")),
    }
}

fn gitlab_release(body: &[u8]) -> Result<Release, String> {
    let v: serde_json::Value =
        serde_json::from_slice(body).map_err(|e| format!("unreadable release ({e})"))?;
    let text = |value: &serde_json::Value| value.as_str().map(str::to_owned);
    let tag_name = text(&v["tag_name"]).ok_or("unreadable release")?;
    let assets = v["assets"]["links"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|link| {
            Some(Asset {
                name: text(&link["name"])?,
                browser_download_url: text(&link["direct_asset_url"])
                    .or_else(|| text(&link["url"]))?,
                digest: None,
                uuid: None,
                size: 0,
            })
        })
        .collect();
    Ok(Release {
        tag_name,
        body: text(&v["description"]),
        published_at: text(&v["released_at"]),
        assets,
    })
}

fn github_error(e: crate::github::Error) -> String {
    match e {
        crate::github::Error::Limited(_) => "limited".to_string(),
        crate::github::Error::Status(451) => "gone".to_string(),
        crate::github::Error::Status(404) => "norelease".to_string(),
        crate::github::Error::Status(code) => format!("GitHub answered {code}."),
        other => format!("{other:?}"),
    }
}

pub(crate) fn newest(host: &Host, pre: bool) -> Result<Release, String> {
    match host {
        Host::GitHub(repo) if pre => newest_in(
            &crate::github::get(
                &format!("https://api.github.com/repos/{repo}/releases?per_page=10"),
                4 << 20,
            )
            .map_err(github_error)?,
        ),
        _ => latest(host),
    }
}

fn newest_in(body: &[u8]) -> Result<Release, String> {
    let list: Vec<serde_json::Value> =
        serde_json::from_slice(body).map_err(|e| format!("unreadable release ({e})"))?;
    let release = list
        .into_iter()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .max_by(|a, b| {
            a["published_at"]
                .as_str()
                .unwrap_or_default()
                .cmp(b["published_at"].as_str().unwrap_or_default())
        })
        .ok_or("norelease")?;
    serde_json::from_value(release).map_err(|e| format!("unreadable release ({e})"))
}

#[cfg(test)]
#[test]
fn a_mod_with_only_pre_releases_takes_its_newest_published_one() {
    let body = br#"[
        {"tag_name":"v0.8.5-alpha.1","draft":false,"prerelease":true,"published_at":"2026-12-17T13:51:25Z","assets":[]},
        {"tag_name":"v0.9.0-alpha.1","draft":true,"prerelease":true,"published_at":null,"assets":[]},
        {"tag_name":"v0.8.6-alpha.1","draft":false,"prerelease":true,"published_at":"2026-12-17T23:42:48Z","assets":[{"name":"VI-Stance-v0.8.6-alpha.1-windows-x64.zip","browser_download_url":"https://github.com/embrayage/VI-Stance/releases/download/v0.8.6-alpha.1/VI-Stance-v0.8.6-alpha.1-windows-x64.zip","size":32619671}]}
    ]"#;
    let release = newest_in(body).unwrap();
    assert_eq!(release.tag_name, "v0.8.6-alpha.1");
    assert_eq!(release.assets[0].size, 32619671);
    assert_eq!(newest_in(b"[]").unwrap_err(), "norelease");
    assert_eq!(
        newest_in(br#"[{"tag_name":"v1","draft":true,"assets":[]}]"#).unwrap_err(),
        "norelease"
    );
    assert!(newest_in(b"{}").is_err());
}

fn signed_release(feed: &book::Feed) -> Result<Release, String> {
    let file = |name: &str| forge_get(&format!("{}/{name}", feed.from));
    let manifest = file("update.json")?;
    let signature = file("update.sig")?;
    let list = file("SHA256SUMS.txt")?;
    release_from(feed, &manifest, &signature, &list)
}

fn release_from(
    feed: &book::Feed,
    manifest: &[u8],
    signature: &[u8],
    list: &[u8],
) -> Result<Release, String> {
    let signature = std::str::from_utf8(signature).unwrap_or("").trim();
    let (Some(key), Some(signature)) = (unhex(&feed.key), unhex(signature)) else {
        return Err("signature".into());
    };
    ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
        .verify(manifest, &signature)
        .map_err(|_| "signature")?;
    #[derive(Deserialize)]
    struct Manifest {
        build: u32,
        sha256: String,
        host_sha256: String,
        #[serde(default)]
        servers: std::collections::BTreeMap<String, String>,
    }
    let m: Manifest =
        serde_json::from_slice(manifest).map_err(|e| format!("unreadable release ({e})"))?;
    let protocol = std::str::from_utf8(list)
        .unwrap_or("")
        .split_whitespace()
        .find_map(|word| {
            word.strip_prefix("sixm-mod-")?
                .strip_suffix(".zip")
                .filter(|p| {
                    p.strip_prefix('p')
                        .is_some_and(|n| n.parse::<u16>().is_ok())
                })
        })
        .ok_or("unreadable release")?;
    let files = [
        ("sixm.dll".to_owned(), m.sha256),
        ("sixm_host.dll".to_owned(), m.host_sha256),
    ];
    let assets = files
        .into_iter()
        .chain(m.servers)
        .filter(|(name, sha)| plain_file_name(name) && unhex(sha).is_some_and(|b| b.len() == 32))
        .map(|(name, sha)| Asset {
            browser_download_url: format!("{}/{name}", feed.from),
            digest: Some(format!("sha256:{}", sha.to_ascii_lowercase())),
            name,
            uuid: None,
            size: 0,
        })
        .collect();
    Ok(Release {
        tag_name: format!("{protocol}.{}", m.build),
        body: None,
        published_at: None,
        assets,
    })
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect()
}

#[cfg(test)]
#[test]
fn fastermp_builds_come_from_its_own_signed_list() {
    let Some(Host::Signed(feed)) = book::host_of(&book::recipe("sixm").unwrap().repo) else {
        panic!("sixm has a signed feed");
    };
    let manifest = include_bytes!("../fixtures/online/fastermp-update.json");
    let signature = include_bytes!("../fixtures/online/fastermp-update.sig");
    let list =
        b"022404afe5e40f6d772d8fde51262dd84f267c559ed7a7ffe51bf03e9db663d6  sixm-mod-p11.zip\n";
    let release = release_from(&feed, manifest, signature, list).unwrap();
    assert_eq!(release.tag_name, "p11.215");
    let names: Vec<&str> = release.assets.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "sixm.dll",
            "sixm_host.dll",
            "sixm-server-linux-x86_64",
            "sixm-server.exe"
        ]
    );
    let host = Host::Signed(feed.clone());
    assert_eq!(
        expected_sha(&host, &release, &release.assets[0], None).as_deref(),
        Some("c537232436688c358c5d05531b36d20e302765654b63ce9a02f4a53b6cd3f7fd")
    );
    assert_eq!(
        sources(&host, &release.assets[1]),
        ["https://fastermp.app/downloads/sixm_host.dll"]
    );
    let changed = String::from_utf8_lossy(manifest).replace("215", "216");
    for (m, s, l) in [
        (changed.as_bytes(), signature.as_slice(), list.as_slice()),
        (manifest.as_slice(), b"00".as_slice(), list.as_slice()),
        (manifest.as_slice(), b"no".as_slice(), list.as_slice()),
    ] {
        assert_eq!(release_from(&feed, m, s, l).unwrap_err(), "signature");
    }
    assert!(release_from(&feed, manifest, signature, b"").is_err());
}

pub(crate) fn latest(host: &Host) -> Result<Release, String> {
    let body = match host {
        Host::GitHub(repo) => crate::github::get(
            &format!("https://api.github.com/repos/{repo}/releases/latest"),
            4 << 20,
        )
        .map_err(github_error)?,
        Host::Signed(feed) => return signed_release(feed),
        Host::Gitea(base, repo) => {
            forge_get(&format!("{base}/api/v1/repos/{repo}/releases/latest"))?
        }
        Host::GitLab(path) => {
            let id = path.replace('/', "%2F");
            return gitlab_release(&forge_get(&format!(
                "https://gitlab.com/api/v4/projects/{id}/releases/permalink/latest"
            ))?);
        }
    };
    serde_json::from_slice(&body).map_err(|e| format!("unreadable release ({e})"))
}

pub(crate) fn plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_. ()+".contains(c))
}

#[cfg(test)]
#[test]
fn release_file_names_must_be_plain() {
    assert!(plain_file_name("GTA6-Arabic-v1.0.8-beta-2.exe"));
    assert!(plain_file_name("Kerosene-v0.11.1-alpha-larp.zip"));
    assert!(plain_file_name("worldsmith.dll"));
    for bad in [
        "../evil.exe",
        r"..\evil.exe",
        "a/b.exe",
        r"a\b.exe",
        "C:evil.exe",
        ".hidden",
        "",
    ] {
        assert!(!plain_file_name(bad), "{bad}");
    }
}

pub(crate) fn expected_sha(
    host: &Host,
    release: &Release,
    asset: &Asset,
    sums: Option<&str>,
) -> Option<String> {
    if let Some(d) = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
    {
        return Some(d.to_ascii_lowercase());
    }
    let sums = sums?;
    let list = if sums.contains("{asset}") {
        let name = sums.replace("{asset}", &asset.name);
        release
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(&name))?
    } else {
        let names: Vec<&str> = release.assets.iter().map(|a| a.name.as_str()).collect();
        &release.assets[book::pick_index(&names, &[sums.to_owned()], &[], None)?]
    };
    sources(host, list).iter().find_map(|url| {
        if !from_mod_host(url) {
            return None;
        }
        let response = crate::net::agent()
            .get(url)
            .set("User-Agent", crate::brand::USER_AGENT)
            .timeout(Duration::from_secs(60))
            .call()
            .ok()?;
        let mut text = String::new();
        response
            .into_reader()
            .take(1 << 20)
            .read_to_string(&mut text)
            .ok()?;
        sums_lookup(&text, &asset.name).or_else(|| {
            let first = text.split_whitespace().next()?;
            (sums.contains("{asset}")
                && first.len() == 64
                && first.chars().all(|c| c.is_ascii_hexdigit()))
            .then(|| first.to_ascii_lowercase())
        })
    })
}

fn key_bytes(hex: &str) -> Option<Vec<u8>> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..32)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok())
        .collect()
}

pub(crate) fn verify_sums(sums: &[u8], signature: &str, key: &str) -> bool {
    let Some(key) = key_bytes(key) else {
        return false;
    };
    let text = signature
        .trim()
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_");
    let Some(signature) = crate::share_settings::from_base64url(&text) else {
        return false;
    };
    signature.len() == 64
        && ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, key)
            .verify(sums, &signature)
            .is_ok()
}

fn small_file(host: &Host, asset: &Asset) -> Option<Vec<u8>> {
    sources(host, asset).iter().find_map(|url| {
        if !from_mod_host(url) {
            return None;
        }
        let response = crate::net::agent()
            .get(url)
            .set("User-Agent", crate::brand::USER_AGENT)
            .timeout(Duration::from_secs(60))
            .call()
            .ok()?;
        let mut bytes = Vec::new();
        response
            .into_reader()
            .take(1 << 20)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(bytes)
    })
}

pub(crate) fn signed_sums(
    host: &Host,
    release: &Release,
    sums: &str,
    sig: &str,
    key: &str,
) -> Result<String, String> {
    let find = |name: &str| {
        release
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(name))
    };
    let (Some(list), Some(signature)) = (find(sums), find(sig)) else {
        return Err("signature".into());
    };
    let text = small_file(host, list).ok_or("signature")?;
    let signature = small_file(host, signature)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or("signature")?;
    if !verify_sums(&text, &signature, key) {
        return Err("signature".into());
    }
    String::from_utf8(text).map_err(|_| "signature".into())
}

pub(crate) fn signed_sha(sums: &str, name: &str) -> Result<String, String> {
    sums_lookup(sums, name).ok_or_else(|| "signature".into())
}

#[cfg(test)]
#[test]
fn vice_link_release_sums_are_signed_with_its_own_key() {
    let sums = concat!(
        "a3b45bfbbdce90b83833fe6ee5d6971936383a0e08536d5500907712ddcb0b44  ViceLink-v0.24.0-FULL.zip\n",
        "83314dd2f9953e6943c1aa5d92732471bb845d4087f619743e76afce05044554  ViceLink-v0.24.0-UPDATE.zip\n",
        "6b03d2b7dac12e06c7c3890b165ef1b46909c71d0f01f0a51a3082477ea395e2  ViceLink-v0.24.0-source.zip\n",
        "132c1ef5d30d8640aa14235145480a6283b9c79ec1ffbaff40eca4ee4364b306  vicelink-server-windows-x86_64.exe\n",
        "51ba62399fea6af76a3fdae8eb528ecfbe9bd0b00ef37a2d8b27fca4818492b6  vicelink-server-linux-x86_64\n",
        "968cef8d40ca94fbdcd4e8418facde738190b9da37768ecf6bbc704fbb864613  ViceLink.dll (inside both zips: mods/ViceLink.dll)\n",
    );
    let sig = "imiiRLvceH9sPvC5U9ckd+wu5dux5NGLhKxF/jkNg8hat7HBMcEuR24ajE/FWbOe7Dh8RD8BfzjDZczgdU4tCw==\n";
    let key = book::recipe("viceLink").unwrap().key.as_deref().unwrap();
    assert!(verify_sums(sums.as_bytes(), sig, key));
    let mut changed = sums.as_bytes().to_vec();
    changed[0] = b'b';
    assert!(!verify_sums(&changed, sig, key));
    assert!(!verify_sums(sums.as_bytes(), "not base64!", key));
    assert!(!verify_sums(sums.as_bytes(), "AAAA", key));
    assert!(!verify_sums(sums.as_bytes(), sig, &"0".repeat(64)));
    assert!(!verify_sums(sums.as_bytes(), sig, "short"));
    assert_eq!(
        sums_lookup(sums, "ViceLink-v0.24.0-FULL.zip").as_deref(),
        Some("a3b45bfbbdce90b83833fe6ee5d6971936383a0e08536d5500907712ddcb0b44")
    );
    assert_eq!(
        signed_sha(sums, "ViceLink-v0.24.0-FULL.zip").as_deref(),
        Ok("a3b45bfbbdce90b83833fe6ee5d6971936383a0e08536d5500907712ddcb0b44")
    );
    assert_eq!(
        signed_sha(sums, "ViceLink-v0.99.0-FULL.zip").unwrap_err(),
        "signature",
        "a file the signed list does not name is never installed"
    );
}

pub(crate) fn sums_lookup(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file.eq_ignore_ascii_case(name) && hash.len() == 64).then(|| hash.to_ascii_lowercase())
    })
}

pub(crate) fn from_mod_host(url: &str) -> bool {
    [
        "https://github.com/",
        "https://git.gtahub.st/",
        "https://objects.githubusercontent.com/",
        "https://gitlab.com/",
        "https://codeberg.org/",
        "https://git.larpcity.xyz/",
        "https://codefloe.com/",
        "https://viper-mods.com/",
        "https://fastermp.app/downloads/",
    ]
    .iter()
    .any(|host| url.starts_with(host))
}

#[test]
fn mod_files_come_only_from_their_hosts() {
    assert!(from_mod_host(
        "https://github.com/a/b/releases/download/v1/x.zip"
    ));
    assert!(from_mod_host(
        "https://git.gtahub.st/enma/gta6-arabic/releases/download/v1/x.exe"
    ));
    assert!(from_mod_host(
        "https://viper-mods.com/mods/viper_trainer.dll?v=0.2.47"
    ));
    assert!(!from_mod_host("http://github.com/a/b/x.zip"));
    assert!(!from_mod_host("https://github.com.evil.example/x.zip"));
    assert!(from_mod_host("https://fastermp.app/downloads/sixm.dll"));
    assert!(!from_mod_host(
        "https://fastermp.app.evil.example/downloads/sixm.dll"
    ));
    assert!(!from_mod_host("https://example.com/x.zip"));
}

pub(crate) fn download_first(
    urls: &[String],
    to: &Path,
    cap: u64,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<String, String> {
    let mut failed = String::from("no download address");
    for url in urls {
        match download(url, to, cap, progress) {
            Ok(sha) => return Ok(sha),
            Err(error) => failed = error,
        }
    }
    let _ = fs::remove_file(to);
    Err(failed)
}

const RESUMES: u32 = 5;

fn content_range_total(header: Option<&str>) -> Option<u64> {
    header?.rsplit('/').next()?.trim().parse().ok()
}

fn content_range_start(header: Option<&str>) -> Option<u64> {
    let range = header?.trim().strip_prefix("bytes")?.trim();
    range.split(['-', '/']).next()?.trim().parse().ok()
}

fn download(
    url: &str,
    to: &Path,
    cap: u64,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<String, String> {
    if !from_mod_host(url) {
        return Err(format!(
            "refused a download from outside the mod's host: {url}"
        ));
    }
    let agent = crate::net::download_agent();
    let mut out = File::create(to).map_err(|e| e.to_string())?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 20];
    let (mut got, mut shown) = (0u64, 0u64);
    let mut total: Option<u64> = None;
    let mut resumes = 0u32;
    'request: loop {
        let mut request = agent.get(url).set("User-Agent", crate::brand::USER_AGENT);
        if got > 0 {
            request = request.set("Range", &format!("bytes={got}-"));
        }
        let response = match request.call() {
            Ok(response) => response,
            Err(_) if got > 0 && resumes < RESUMES => {
                resumes += 1;
                std::thread::sleep(Duration::from_secs(2));
                continue;
            }
            Err(e) => return Err(format!("could not download ({e})")),
        };
        let resumed_here = response.status() == 206
            && content_range_start(response.header("Content-Range")) == Some(got);
        if got > 0 && response.status() == 206 && !resumed_here {
            got = 0;
            shown = 0;
            digest = ring::digest::Context::new(&ring::digest::SHA256);
            out.set_len(0).map_err(|e| e.to_string())?;
            out.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
            if resumes >= RESUMES {
                return Err("the server could not continue the download".into());
            }
            resumes += 1;
            continue;
        }
        if got > 0 && response.status() != 206 {
            got = 0;
            shown = 0;
            digest = ring::digest::Context::new(&ring::digest::SHA256);
            out.set_len(0).map_err(|e| e.to_string())?;
            out.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        }
        if total.is_none() {
            total = if response.status() == 206 {
                content_range_total(response.header("Content-Range"))
            } else {
                response
                    .header("Content-Length")
                    .and_then(|n| n.trim().parse::<u64>().ok())
            };
            if total.is_some_and(|t| t > cap) {
                return Err("the download is larger than expected".into());
            }
            progress(got, total);
        }
        let mut body = response.into_reader();
        loop {
            let read = match body.read(&mut buffer) {
                Ok(0) if total.is_some_and(|t| got < t) && resumes < RESUMES => {
                    resumes += 1;
                    continue 'request;
                }
                Ok(0) => break 'request,
                Ok(read) => read,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) if resumes < RESUMES => {
                    resumes += 1;
                    std::thread::sleep(Duration::from_secs(2));
                    continue 'request;
                }
                Err(e) => return Err(format!("the download stopped ({e})")),
            };
            got += read as u64;
            if got > cap {
                return Err("the download is larger than expected".into());
            }
            digest.update(&buffer[..read]);
            out.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
            if got - shown >= 1 << 19 {
                shown = got;
                progress(got, total);
            }
        }
    }
    if let Some(t) = total.filter(|&t| got != t) {
        return Err(format!(
            "the download ended at {got} of {t} bytes: try again"
        ));
    }
    out.flush().map_err(|e| e.to_string())?;
    progress(got, total.or(Some(got)));
    Ok(hex(digest.finish().as_ref()))
}

pub(crate) fn save(key: &str, installed: Installed) -> Result<(), String> {
    let path = manifest_path(key, &installed.id);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&installed).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())
}

pub(crate) fn safe_rel(name: &str) -> Option<PathBuf> {
    let path = PathBuf::from(name.replace('\\', "/"));
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Normal(p) => out.push(p),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

pub(crate) fn darner_mods_on() -> Result<(), String> {
    let home = darner_home().ok_or("Darner's folder is not known.")?;
    fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    let file = home.join("darner-settings.txt");
    let text = fs::read_to_string(&file).unwrap_or_default();
    if text
        .lines()
        .any(|l| l.trim().eq_ignore_ascii_case("DARNER_MODS=1"))
    {
        return Ok(());
    }
    let mut out = text;
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str("\r\n");
    }
    out.push_str("DARNER_MODS=1\r\n");
    fs::write(file, out).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn families_come_from_the_program() {
        assert_eq!(
            Family::of(Path::new(r"C:\Larp\bin\larp.exe")),
            Some(Family::Larp)
        );
        assert_eq!(
            Family::of(Path::new(r"C:\v\vodka.exe")),
            Some(Family::Vodka)
        );
        assert_eq!(
            Family::of(Path::new(r"C:\g\Darner.exe")),
            Some(Family::Darner)
        );
        assert_eq!(
            Family::of(Path::new(r"C:\g\victory.exe")),
            Some(Family::Victory)
        );
        assert_eq!(Family::of(Path::new(r"C:\g\other.exe")), None);
    }

    #[test]
    fn larp_root_is_above_bin() {
        let port = Port::from_program(PathBuf::from("C:/Larp/bin/larp.exe")).unwrap();
        assert_eq!(port.dir(Dest::Mods).unwrap(), PathBuf::from("C:/Larp/mods"));
        assert_eq!(port.dir(Dest::Exe).unwrap(), PathBuf::from("C:/Larp/bin"));
        assert_eq!(port.dir(Dest::Vise).unwrap(), PathBuf::from("C:/Larp/bin"));
        assert_eq!(port.dir(Dest::Root).unwrap(), PathBuf::from("C:/Larp"));
        assert_eq!(
            port.dir(Dest::Mfg).unwrap(),
            PathBuf::from("C:/Larp/bin/mfg")
        );
        assert_eq!(port.dir(Dest::Game), None);
        let flat = Port::from_program(PathBuf::from("C:/Vodka/vodka.exe")).unwrap();
        assert_eq!(
            flat.dir(Dest::Mods).unwrap(),
            PathBuf::from("C:/Vodka/mods")
        );
        assert_eq!(flat.dir(Dest::Vise).unwrap(), PathBuf::from("C:/Vodka"));
        assert_eq!(flat.dir(Dest::Reshade).unwrap(), PathBuf::from("C:/Vodka"));
        let americas = Port {
            mods: Some(PathBuf::from("C:/Users/me/AppData/Local/larp/mods")),
            ..flat
        };
        assert_eq!(
            americas.dir(Dest::Mods).unwrap(),
            PathBuf::from("C:/Users/me/AppData/Local/larp/mods")
        );
        assert_eq!(americas.dir(Dest::Exe).unwrap(), PathBuf::from("C:/Vodka"));
        let tequila = Port::from_program(PathBuf::from("C:/T/tequila.exe")).unwrap();
        assert!(tequila.tequila() && !americas.tequila());
    }

    #[test]
    fn unsafe_zip_paths_are_refused() {
        assert!(safe_rel("../evil.dll").is_none());
        assert!(safe_rel("/abs.dll").is_none());
        assert_eq!(
            safe_rel("Kerosene/a.txt"),
            Some(PathBuf::from("Kerosene/a.txt"))
        );
        assert_eq!(
            safe_rel(r"for-CNF\winmm.dll"),
            Some(PathBuf::from("for-CNF/winmm.dll"))
        );
    }

    #[test]
    fn checksum_lists_are_read() {
        let text = "31625a58fd42f284420ef4fe5c8d87adec7735cea2e54a761bf8f56189cd843b  Kerosene-0.11.0-alpha-victory-darner.zip\n62445e2197a55662655d963144290cd380a122e01d7e3689a072107523ceb257  Kerosene-0.11.0-alpha-larp.zip\n";
        assert_eq!(
            sums_lookup(text, "Kerosene-0.11.0-alpha-larp.zip").as_deref(),
            Some("62445e2197a55662655d963144290cd380a122e01d7e3689a072107523ceb257")
        );
        assert!(sums_lookup(text, "other.zip").is_none());
    }

    #[test]
    fn assets_are_matched_by_ending() {
        let names = [
            "Kerosene-0.11.0-alpha-SHA256SUMS.txt",
            "Kerosene-0.11.0-alpha-larp.zip",
            "Kerosene-0.11.0-alpha-victory-darner.zip",
        ];
        let pick = |pattern: &str| {
            names[book::pick_index(&names, &[pattern.to_owned()], &[], None).unwrap()]
        };
        assert_eq!(pick("-larp.zip"), "Kerosene-0.11.0-alpha-larp.zip");
        assert_eq!(
            pick("-victory-darner.zip"),
            "Kerosene-0.11.0-alpha-victory-darner.zip"
        );
        assert_eq!(
            pick("-SHA256SUMS.txt"),
            "Kerosene-0.11.0-alpha-SHA256SUMS.txt"
        );
        let kerosene = recipe("kerosene");
        for (family, want) in [
            (Family::Larp, "Kerosene-0.11.0-alpha-larp.zip"),
            (Family::Vodka, "Kerosene-0.11.0-alpha-larp.zip"),
            (Family::Darner, "Kerosene-0.11.0-alpha-victory-darner.zip"),
        ] {
            let plan = kerosene.plan_for(family).unwrap();
            assert_eq!(
                names[book::pick_index(&names, &plan.asset, &kerosene.skip, None).unwrap()],
                want
            );
        }
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-mod-found-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: PathBuf, bytes: &[u8]) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    fn port_at(exe: PathBuf) -> Port {
        Port::from_program(put(exe, b"MZ")).unwrap()
    }

    fn recipe(id: &str) -> &'static Recipe {
        book::recipe(id).unwrap()
    }

    fn found(id: &str, port: &Port) -> Option<Installed> {
        found_with(recipe(id), port, &[])
    }

    fn vise_loader() -> Vec<u8> {
        let mut bytes = b"MZ proxy".to_vec();
        bytes.extend(std::iter::repeat_n(0u8, 64));
        bytes.extend("vise_core.dll".encode_utf16().flat_map(u16::to_le_bytes));
        bytes
    }

    #[test]
    fn each_mod_is_found_by_its_own_marks() {
        let root = scratch("marks");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        for r in book::recipes() {
            assert!(found_with(r, &larp, &[]).is_none(), "{}", r.id);
        }
        put(root.join("Larp/mods/worldsmith.dll"), b"ws");
        put(root.join("Larp/mods/Achievements.dll"), b"ach");
        put(root.join("Larp/mods/Kerosene.asi"), b"menu");
        put(root.join("Larp/bin/plugins/modmee.asi"), b"modmee");
        for id in ["worldsmith", "achievements", "kerosene", "modmee"] {
            let hit = found(id, &larp).unwrap_or_else(|| panic!("{id} not found"));
            assert_eq!(
                (hit.tag.as_str(), hit.off, hit.by.as_deref()),
                ("found", false, None),
                "{id}"
            );
            assert_eq!(hit.files.len(), 1, "{id}");
        }
        assert!(found("mfgUnlocker", &larp).is_none());
        assert!(found("vise", &larp).is_none());

        let vodka = port_at(root.join("Vodka").join("vodka.exe"));
        put(root.join("Vodka/mods/protagonist-swap.dll"), b"swap");
        assert!(found("protagonistSwap", &vodka).is_some());
        assert!(found("worldsmith", &vodka).is_none());
        put(root.join("Vodka/mods/worldsmith.asi"), b"ws");
        let hit = found("worldsmith", &vodka).expect("VODKA's worldsmith.asi");
        assert!(!hit.off);
        put(root.join("Vodka/mods/ViceHook.dll"), b"hook");
        put(root.join("Vodka/mods/ViceMenu.asi"), b"menu");
        assert_eq!(found("vicehook", &vodka).unwrap().files.len(), 2);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn mfg_unlocker_is_found_where_each_launcher_puts_it() {
        let root = scratch("mfg");
        let cases: [(&str, &str); 5] = [
            ("dvr", "bin/mfg/MFGUnlocker.dll"),
            ("whiskey", "bin/mfg/winmm.dll"),
            ("larpcity", "mfg/MFGUnlocker.dll"),
            ("americas", "mods/MFGUnlocker.dll"),
            ("none", "bin/mods/MFGUnlocker.dll"),
        ];
        for (name, file) in cases {
            let port = port_at(root.join(name).join("bin").join("larp.exe"));
            put(at(&root.join(name), file), b"mfg");
            assert_eq!(
                found("mfgUnlocker", &port).is_some(),
                name != "none",
                "{name}"
            );
        }
        let flat = port_at(root.join("flat").join("vodka.exe"));
        put(root.join("flat/mfg/MFGUnlocker.dll"), b"mfg");
        assert_eq!(found("mfgUnlocker", &flat).unwrap().files.len(), 1);
        let release = root.join("AL/sources/vodka/target/release");
        let vodka = port_at(release.join("vodka.exe"));
        let vodka_root = root.join("larp");
        put(vodka_root.join("mods").join("MFGUnlocker.dll"), b"mfg");
        put(vodka_root.join("mods").join("worldsmith.dll"), b"ws");
        put(vodka_root.join("mods").join("Achievements.dll"), b"ach");
        for id in ["mfgUnlocker", "worldsmith", "achievements"] {
            assert!(found(id, &vodka).is_none(), "{id} before the spot");
        }
        let vodka = vodka.with_found_mods(vec![vodka_root.join("mods")]);
        for id in ["mfgUnlocker", "worldsmith", "achievements"] {
            assert!(
                found(id, &vodka).is_some(),
                "{id} in the spot's mods folder"
            );
        }
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn vise_is_found_by_its_core_its_manifest_or_its_own_loader() {
        let root = scratch("vise");
        let bin = |name: &str| root.join(name).join("bin");
        let core = port_at(bin("core").join("larp.exe"));
        put(bin("core").join("vise_core.dll"), b"core");
        let hit = found("vise", &core).unwrap();
        assert!(hit.off, "no loader: VISE does not start");

        let manifest = port_at(bin("manifest").join("larp.exe"));
        put(bin("manifest").join(".vise-install-manifest.json"), b"{}");
        assert!(found("vise", &manifest).is_some());

        let loader = port_at(bin("loader").join("larp.exe"));
        put(bin("loader").join("xinput1_4.dll"), &vise_loader());
        let hit = found("vise", &loader).unwrap();
        assert!(!hit.off);

        let other = port_at(bin("other").join("larp.exe"));
        put(
            bin("other").join("xinput1_4.dll"),
            b"MZ another mod's loader",
        );
        assert!(
            found("vise", &other).is_none(),
            "an xinput1_4.dll of another mod"
        );

        let parked = port_at(bin("parked").join("larp.exe"));
        put(bin("parked").join("vise_core.dll"), b"core");
        put(bin("parked").join("xinput1_4.dll.disabled"), &vise_loader());
        let hit = found("vise", &parked).unwrap();
        assert!(hit.off, "the loader is turned off");
        assert_eq!(hit.files.len(), 2);
        put(bin("parked").join("xinput1_4.dll"), &vise_loader());
        assert!(!found("vise", &parked).unwrap().off);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_disabled_mod_is_installed_but_off() {
        let root = scratch("off");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        put(root.join("Larp/mods/worldsmith.dll.disabled"), b"ws");
        let hit = found("worldsmith", &larp).unwrap();
        assert!(hit.off);
        assert!(hit.files[0].ends_with("worldsmith.dll.disabled"));
        put(root.join("Larp/mods/worldsmith.dll"), b"ws");
        assert!(!found("worldsmith", &larp).unwrap().off);

        put(root.join("Larp/mods/Kerosene.asi.off"), b"menu");
        assert!(found("kerosene", &larp).unwrap().off);

        put(root.join("Larp/bin/plugins/disabled/modmee.asi"), b"modmee");
        assert!(found("modmee", &larp).unwrap().off, "moved aside by VISE");
        put(root.join("Larp/bin/plugins/modmee.asi"), b"modmee");
        assert!(!found("modmee", &larp).unwrap().off);

        put(root.join("Larp/bin/vise_core.dll.disabled"), b"core");
        put(root.join("Larp/bin/xinput1_4.dll"), &vise_loader());
        assert!(found("vise", &larp).unwrap().off, "its core is turned off");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn tequilas_disabled_folder_counts_as_off() {
        let root = scratch("tequila");
        let tequila = port_at(root.join("Tequila").join("tequila.exe"));
        put(root.join("Tequila/mods/disabled/worldsmith.asi"), b"ws");
        let hit = found("worldsmith", &tequila).expect("a mod moved aside is still installed");
        assert!(hit.off);
        assert!(hit.files[0].ends_with("disabled/worldsmith.asi"));
        put(root.join("Tequila/mods/worldsmith.asi"), b"ws");
        assert!(!found("worldsmith", &tequila).unwrap().off);
        put(root.join("Tequila/mods/disabled/Kerosene.asi"), b"menu");
        assert!(found("kerosene", &tequila).unwrap().off);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_mods_folder_left_behind_is_not_an_install() {
        let root = scratch("folders");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        fs::create_dir_all(root.join("Larp/mods/Kerosene")).unwrap();
        fs::create_dir_all(root.join("Larp/bin/plugins/modmee_core")).unwrap();
        put(root.join("Larp/mods/kerosene.txt"), b"not a folder mark");
        for id in ["kerosene", "modmee"] {
            assert!(found(id, &larp).is_none(), "{id}: only its data is left");
        }
        put(root.join("Larp/mods/Kerosene.asi"), b"menu");
        put(
            root.join("Larp/bin/plugins/.disabled/modmee.asi"),
            b"modmee",
        );
        for (id, off) in [("kerosene", false), ("modmee", true)] {
            let hit = found(id, &larp).unwrap_or_else(|| panic!("{id}"));
            assert_eq!(hit.off, off, "{id}");
            assert_eq!(hit.files.len(), 2, "{id}: the mod and its folder");
            assert!(hit.files[1].is_dir(), "{id}");
        }
        let elsewhere = port_at(root.join("Other").join("bin").join("larp.exe"));
        put(root.join("Other/mods/Kerosene"), b"a file, not the folder");
        put(root.join("Other/mods/Kerosene.asi"), b"menu");
        assert_eq!(found("kerosene", &elsewhere).unwrap().files.len(), 1);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn kerosenes_own_list_points_at_its_copies() {
        let root = scratch("kerosene");
        let larp_root = root.join("Larp");
        let larp = port_at(larp_root.join("bin").join("larp.exe"));
        let list = format!(
            "larp|larp|{dir}|{mods}\r\n\r\nMiniXS|any|minixs|{minixs}\nnot a folder\n{mods}\nNerr|larp|{dir}|\\\\203.0.113.5\\s\\mods\nbandaid|larp|{dir}|\n",
            dir = larp_root.display(),
            mods = larp_root.join("mods").display(),
            minixs = root.join("minixs").join("mods").display(),
        );
        let listed = parse_installs(&list);
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].layer, "larp");
        assert_eq!(
            listed[0].folders,
            [larp_root.join("mods"), larp_root.clone()]
        );
        assert_eq!(listed[1].layer, "minixs");
        assert_eq!(listed[1].folders, [root.join("minixs").join("mods")]);
        assert!(found_with(recipe("kerosene"), &larp, &listed).is_none());
        put(larp_root.join("mods").join("Kerosene.asi"), b"menu");
        let hit = found_with(recipe("kerosene"), &larp, &listed).unwrap();
        assert_eq!(hit.by.as_deref(), Some("Kerosene"));
        assert_eq!(found("kerosene", &larp).unwrap().by, None);

        let victory = port_at(root.join("VIctory").join("victory.exe"));
        let home = root.join("victory-home").join("mods");
        put(home.join("Kerosene.asi"), b"menu");
        let listed = parse_installs(&format!(
            "VIctory / foxhound / Ocean Drive|vd|victory|{}\n",
            home.display()
        ));
        let hit = found_with(recipe("kerosene"), &victory, &listed).unwrap();
        assert_eq!(hit.by.as_deref(), Some("Kerosene"));
        let darner = port_at(root.join("Darner").join("darner.exe"));
        assert!(found_with(recipe("kerosene"), &darner, &listed).is_none());
        let elsewhere = port_at(root.join("Other").join("bin").join("larp.exe"));
        assert!(found_with(recipe("kerosene"), &elsewhere, &listed).is_none());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn whiskey_records_name_the_tool_and_its_add_ons() {
        let root = scratch("whiskey");
        let bin = root.join("WHISKEY LAUNCHER").join("bin");
        let port = port_at(bin.join("larp.exe"));
        put(bin.join("mfg").join("MFGUnlocker.dll"), b"mfg");
        put(
            bin.join("mfg").join(WHISKEY_RECORD),
            br#"{"version":"v1.4.0","source":"github"}"#,
        );
        let hit = found("mfgUnlocker", &port).unwrap();
        assert_eq!(hit.by.as_deref(), Some("Whiskey"));
        assert_eq!(hit.version.as_deref(), Some("v1.4.0"));

        put(bin.join("vise_core.dll"), b"core");
        put(bin.join(".vise-install-manifest.json"), b"{}");
        put(bin.join("xinput1_4.dll.disabled"), &vise_loader());
        put(
            bin.join("vise-bundle").join(WHISKEY_RECORD),
            br#"{"version":"VISE.zip","source":"local-zip"}"#,
        );
        let hit = found("vise", &port).unwrap();
        assert!(hit.off);
        assert_eq!(hit.by.as_deref(), Some("Whiskey"));
        assert_eq!(hit.version, None, "a file name is not a version");

        assert!(managed(Some(&port), None).is_empty());
        put(
            bin.join("addons").join("photo-mode").join(WHISKEY_RECORD),
            br#"{"name":"Photo Mode","version":"Custom Add-on","source":"local","enabled":false}"#,
        );
        put(
            bin.join("addons").join("photo-mode").join("photo.asi"),
            b"asi",
        );
        put(
            bin.join("addons").join("hud").join(WHISKEY_RECORD),
            br#"{"version":"2.1","source":"local-file"}"#,
        );
        fs::create_dir_all(bin.join("addons").join("empty")).unwrap();
        let list = managed(Some(&port), None);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].tool, "Whiskey");
        assert_eq!(
            list[0].mods,
            [
                ManagedMod {
                    name: "hud".into(),
                    on: true,
                    version: Some("2.1".into()),
                    path: bin.join("addons").join("hud"),
                },
                ManagedMod {
                    name: "Photo Mode".into(),
                    on: false,
                    version: None,
                    path: bin.join("addons").join("photo-mode"),
                },
            ]
        );
        remove_managed(Some(&port), None, &bin.join("addons").join("photo-mode")).unwrap();
        assert!(!bin.join("addons").join("photo-mode").exists());
        assert!(bin.join("addons").join("hud").is_dir());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_resumed_download_reads_its_whole_size_from_content_range() {
        assert_eq!(
            content_range_total(Some("bytes 1048576-547231897/547231898")),
            Some(547231898)
        );
        assert_eq!(content_range_total(Some("bytes */1000")), Some(1000));
        assert_eq!(content_range_total(Some("bytes 0-9/*")), None);
        assert_eq!(content_range_total(None), None);
        assert_eq!(
            content_range_start(Some("bytes 1048576-547231897/547231898")),
            Some(1048576)
        );
        assert_eq!(content_range_start(Some("bytes 0-9/10")), Some(0));
        assert_eq!(content_range_start(Some("bytes */1000")), None);
    }

    #[test]
    fn viper_lists_the_game_mods_it_manages() {
        let game = scratch("viper");
        put(game.join("viper.toml"), b"[mods]");
        put(game.join("mods").join("trainer.toml"), b"settings");
        assert!(managed(None, Some(&game)).is_empty(), "no mods to list");
        fs::remove_file(game.join("viper.toml")).unwrap();
        put(game.join("mods").join("trainer.dll"), b"a");
        put(game.join("mods").join("Camera.dll.disabled"), b"b");
        put(game.join("mods").join("Speed.DLL.off"), b"c");
        put(game.join("mods").join(".dll"), b"e");
        put(game.join("mods").join("notes.disabled"), b"f");
        put(game.join("mods").join(".backups").join("old.dll"), b"g");
        assert!(managed(None, Some(&game)).is_empty(), "no viper.toml");
        put(game.join("viper.toml"), b"[mods]");
        let list = managed(None, Some(&game));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].tool, "VIper");
        assert_eq!(list[0].folder, game.join("mods").display().to_string());
        let mod_named = |name: &str, on: bool, file: &str| ManagedMod {
            name: name.into(),
            on,
            version: None,
            path: game.join("mods").join(file),
        };
        assert_eq!(
            list[0].mods,
            [
                mod_named("Camera", false, "Camera.dll.disabled"),
                mod_named("Speed", false, "Speed.DLL.off"),
                mod_named("trainer", true, "trainer.dll"),
            ]
        );
        assert!(managed(None, Some(Path::new("relative"))).is_empty());
        remove_managed(None, Some(&game), &game.join("mods").join("trainer.dll")).unwrap();
        assert!(!game.join("mods").join("trainer.dll").exists());
        assert!(
            game.join("mods").join("trainer.toml").is_file(),
            "its settings stay"
        );
        assert!(
            remove_managed(None, Some(&game), &game.join("viper.toml")).is_err(),
            "only a listed mod can be removed"
        );
        assert!(game.join("viper.toml").is_file());
        let _ = fs::remove_dir_all(game);
    }

    #[test]
    fn a_found_mod_is_never_installed_a_second_time() {
        let root = scratch("twice");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        put(root.join("Larp/mods/worldsmith.dll.disabled"), b"ws");
        let ctx = Ctx::new(|| {});
        let refused = start("worldsmith", larp.clone(), false, &ctx).unwrap_err();
        assert!(
            refused.starts_with("Another tool installed this mod"),
            "{refused}"
        );
        let job = job_key(&larp.key(), "worldsmith");
        assert!(
            !JOBS.lock().unwrap().contains_key(&job),
            "no job was started"
        );
        assert_eq!(
            fs::read(root.join("Larp/mods/worldsmith.dll.disabled")).unwrap(),
            b"ws"
        );
        assert!(!root.join("Larp/mods/worldsmith.dll").exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn a_spots_mods_folder_is_only_the_one_beside_its_program() {
        use crate::elsewhere::Spot;
        let root = scratch("spot");
        let source = root.join("AmericasLauncher").join("sources").join("vodka");
        let exe = source.join("target").join("release").join("vodka.exe");
        let spot = |folder: &Path, program: &Path, data: Option<PathBuf>| Spot {
            launcher: "Americas Launcher".into(),
            repo: "skuza-oss/vodka".into(),
            label: "Vodka".into(),
            folder: folder.display().to_string(),
            program: program.display().to_string(),
            version: None,
            data: data.map(|d| d.display().to_string()),
            cache: None,
            ..Default::default()
        };
        let spots = [
            spot(&source, &exe, Some(root.join("larp").join("data"))),
            spot(
                &root.join("Other"),
                &root.join("Other").join("vodka.exe"),
                None,
            ),
            spot(Path::new(""), &exe, Some(PathBuf::from("data"))),
        ];
        assert_eq!(spot_mods(&spots, &exe), [source.join("mods")]);
        assert!(spot_mods(&spots, &root.join("Third").join("vodka.exe")).is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn online_mods_pick_their_own_release_file() {
        let names = [
            "sixm.dll",
            "sixm_host.dll",
            "sixm-server-linux-x86_64",
            "sixm-server.exe",
        ];
        let sixm = recipe("sixm");
        for family in [Family::Larp, Family::Vodka] {
            let plan = sixm.plan_for(family).unwrap();
            assert_eq!(
                names[book::pick_index(&names, &plan.asset, &sixm.skip, Some(family)).unwrap()],
                "sixm.dll"
            );
        }
        assert!(book::pick_index(&names, &["sixm-mod-*.tar".to_owned()], &[], None).is_none());
    }

    #[test]
    fn a_players_own_settings_stay_on_update() {
        assert!(recipe("keroseneMulti").keeps("C:/L/mods/Multi/settings.ini"));
        assert!(recipe("vise").keeps("C:/L/vise.ini"));
        assert!(recipe("vise").keeps(r"C:\L\plugins\vise-menu-settings.json"));
        assert!(recipe("vicehook").keeps("C:/V/mods/ViceMenu.ini"));
        assert!(!recipe("keroseneMulti").keeps("C:/L/mods/Multi.asi"));
        assert!(!recipe("sixm").keeps("C:/L/mods/settings.ini"));
    }

    #[cfg(windows)]
    #[test]
    fn the_translation_installer_is_told_where_the_game_and_the_port_are() {
        let local = PathBuf::from(r"C:\Users\p\AppData\Local");
        let game = Path::new(r"E:\Games\GTA6\");
        let vodka = Port::from_program(PathBuf::from(
            r"C:\DVR\target\vodka\from-release\app\vodka.exe",
        ))
        .unwrap();
        let hints = translation_hints(&vodka, game, &local);
        assert_eq!(
            hints[0],
            (
                local.join("GTA6Arabic").join("game-path.txt"),
                r"E:\Games\GTA6".to_string(),
                true
            )
        );
        assert_eq!(
            hints[1],
            (
                local.join("GTA6Arabic").join("cnf-path.txt"),
                r"C:\DVR\target\vodka\from-release\app".to_string(),
                true
            )
        );
        assert_eq!(
            hints[2].0,
            PathBuf::from(r"C:\DVR\target\vodka\from-release\app\launcher-config.json")
        );
        let config: serde_json::Value = serde_json::from_str(&hints[2].1).unwrap();
        assert_eq!(config["paths"]["gameDir"], r"E:\Games\GTA6");
        assert!(!hints[2].2);
        let larp = Port::from_program(PathBuf::from(r"C:\Games\Larp\bin\larp.exe")).unwrap();
        let hints = translation_hints(&larp, Path::new("E:/Games/GTA6"), &local);
        assert_eq!(hints[1].1, r"C:\Games\Larp");
        assert_eq!(
            hints[2],
            (
                PathBuf::from(r"C:\Games\Larp\game-dir.txt"),
                r"E:\Games\GTA6".to_string(),
                false
            )
        );
    }

    #[test]
    fn a_downloaded_installer_follows_its_port_to_a_new_folder() {
        let root = scratch("adopt-tool");
        let tool = put(root.join("old").join("GTA6-Arabic.exe"), b"MZ");
        let manifest = serde_json::json!({
            "id": "enmaArabic", "tag": "v1", "sha256": "x", "verified": true, "family": "vodka",
            "files": [tool], "backups": [], "tool": tool,
        });
        put(
            root.join("vodka-old").join("enmaArabic.json"),
            manifest.to_string().as_bytes(),
        );
        put(root.join("larp-other").join("kerosene.json"), b"{}");
        let adopted = adopt_tool(&root, "vodka-new", "enmaArabic").unwrap();
        assert_eq!(adopted.tool.as_deref(), Some(tool.as_path()));
        assert!(root.join("vodka-new").join("enmaArabic.json").is_file());
        assert!(adopt_tool(&root, "larp-new", "enmaArabic").is_none());
        assert!(adopt_tool(&root, "vodka-other", "kerosene").is_none());
        fs::remove_file(&tool).unwrap();
        assert!(adopt_tool(&root, "vodka-third", "enmaArabic").is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_translation_installer_gets_the_right_command() {
        let game = Path::new("E:/Games/GTA VI/");
        let dir = "E:\\Games\\GTA VI";
        assert_eq!(
            arabic_args(ArabicStep::Install, game, true),
            ["--install", dir, "--ui", "ar"]
        );
        assert_eq!(
            arabic_args(ArabicStep::Install, game, false),
            ["--install", dir]
        );
        assert_eq!(
            arabic_args(ArabicStep::MenusArabic, game, false),
            ["--ui", dir, "ar"]
        );
        assert_eq!(
            arabic_args(ArabicStep::MenusEnglish, game, true),
            ["--ui", dir, "en"]
        );
        assert_eq!(
            arabic_args(ArabicStep::Remove, game, false),
            ["--uninstall", dir]
        );
    }

    #[test]
    fn the_installers_own_words_explain_what_went_wrong() {
        assert_eq!(
            installer_error("error: اللعبة قيد التشغيل.\n").as_deref(),
            Some("اللعبة قيد التشغيل.")
        );
        assert_eq!(
            installer_error("error: Access denied\nshown: أغلق اللعبة | ثم أعد المحاولة\n")
                .as_deref(),
            Some("أغلق اللعبة\nثم أعد المحاولة")
        );
        assert_eq!(
            installer_error("error: first\nsecond line\n").as_deref(),
            Some("first\nsecond line")
        );
        assert_eq!(installer_error("error: \u{FFFD}\u{FFFD}\n"), None);
        assert_eq!(installer_error("nothing\n"), None);
    }

    #[cfg(windows)]
    #[test]
    fn the_installer_runs_without_a_window_and_its_lines_are_followed() {
        let cmd = std::env::var_os("ComSpec")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32\cmd.exe"));
        let lines = Mutex::new(Vec::new());
        let note = |line: String| lines.lock().unwrap().push(line);
        run_installer(&cmd, &["/C".into(), "echo one&& echo two".into()], &note).unwrap();
        assert_eq!(*lines.lock().unwrap(), ["one", "two"]);
        let error = run_installer(
            &cmd,
            &["/C".into(), "echo error: no game 1>&2&& exit /b 1".into()],
            &note,
        )
        .unwrap_err();
        assert_eq!(error, "no game");
        let error = run_installer(&cmd, &["/C".into(), "exit /b 3".into()], &note).unwrap_err();
        assert!(error.contains("installer"), "{error}");
    }
}
