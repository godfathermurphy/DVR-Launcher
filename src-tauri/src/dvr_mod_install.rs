use crate::notify::Ctx;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Family {
    Larp,
    Vodka,
    Victory,
    Darner,
}

impl Family {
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
}

#[derive(Clone, Copy)]
enum Host {
    GitHub(&'static str),
    Gitea(&'static str, &'static str),
}

#[derive(Clone, Copy, PartialEq)]
enum Dest {
    ExeDir,
    ExeMods,
    ExeMfg,
    LarpMods,
    VictoryMods,
    DarnerMods,
}

#[derive(Clone, Copy)]
enum Take {
    File(&'static str),
    Folder(&'static str),
    Raw,
}

#[derive(Clone, Copy)]
struct Place {
    take: Take,
    dest: Dest,
    rename: Option<&'static str>,
}

#[derive(Clone, Copy)]
struct Plan {
    family: Family,
    asset: &'static str,
    places: &'static [Place],
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Files,
    Tool,
}

#[derive(Clone, Copy, PartialEq)]
enum Look {
    At(Dest),
    Root,
    Mods,
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Switch,
    Part,
    Parked,
    Extra,
}

#[derive(Clone, Copy)]
struct Mark {
    look: Look,
    name: &'static str,
    role: Role,
    inside: Option<&'static str>,
}

struct Recipe {
    id: &'static str,
    host: Host,
    sums: Option<&'static str>,
    kind: Kind,
    nvidia_only: bool,
    needs: Option<&'static str>,
    strip_top: bool,
    plans: &'static [Plan],
    marks: &'static [Mark],
    whiskey: Option<&'static str>,
}

const fn file(path: &'static str, dest: Dest) -> Place {
    Place {
        take: Take::File(path),
        dest,
        rename: None,
    }
}
const fn folder(path: &'static str, dest: Dest) -> Place {
    Place {
        take: Take::Folder(path),
        dest,
        rename: None,
    }
}
const fn raw(dest: Dest, rename: &'static str) -> Place {
    Place {
        take: Take::Raw,
        dest,
        rename: Some(rename),
    }
}

const KEROSENE_LARP: &[Place] = &[
    file("bin/xinput1_4.dll", Dest::ExeDir),
    folder("mods/", Dest::LarpMods),
];
const KEROSENE_VODKA: &[Place] = &[
    file("bin/xinput1_4.dll", Dest::ExeDir),
    folder("mods/", Dest::ExeMods),
];
const KEROSENE_VICTORY: &[Place] = &[folder("mods/", Dest::VictoryMods)];
const KEROSENE_DARNER: &[Place] = &[folder("mods/", Dest::DarnerMods)];
const WS_LARP: &[Place] = &[raw(Dest::LarpMods, "worldsmith.dll")];
const WS_VODKA: &[Place] = &[raw(Dest::ExeMods, "worldsmith.dll")];
const WS_VICTORY: &[Place] = &[raw(Dest::VictoryMods, "worldsmith.dll")];
const WS_DARNER: &[Place] = &[raw(Dest::DarnerMods, "worldsmith.dll")];
const ACH_LARP: &[Place] = &[raw(Dest::LarpMods, "Achievements.dll")];
const ACH_VODKA: &[Place] = &[raw(Dest::ExeMods, "Achievements.dll")];
const PS_LARP: &[Place] = &[file("for-CNF/winmm.dll", Dest::ExeDir)];
const PS_VODKA: &[Place] = &[file("for-VODKA/protagonist-swap.dll", Dest::ExeMods)];
const PS_DARNER: &[Place] = &[file("for-Darner/protagonist-swap.dll", Dest::DarnerMods)];
const MFG_LARP: &[Place] = &[file("MFGUnlocker.dll", Dest::ExeMfg)];
const MFG_VICTORY: &[Place] = &[file("MFGUnlocker.dll", Dest::VictoryMods)];
const MFG_DARNER: &[Place] = &[file("MFGUnlocker.dll", Dest::DarnerMods)];
const VISE_LARP: &[Place] = &[
    file("xinput1_4.dll", Dest::ExeDir),
    file("vise_core.dll", Dest::ExeDir),
    file("vise.ini", Dest::ExeDir),
    folder("profiles/", Dest::ExeDir),
    folder("plugins/", Dest::ExeDir),
    folder("scripts/lib/", Dest::ExeDir),
];
const MODMEE_LARP: &[Place] = &[folder("plugins/", Dest::ExeDir)];
const SIXM_LARP: &[Place] = &[
    file("sixm.dll", Dest::LarpMods),
    file("sixm_host.dll", Dest::LarpMods),
];
const SIXM_VODKA: &[Place] = &[
    file("sixm.dll", Dest::ExeMods),
    file("sixm_host.dll", Dest::ExeMods),
];
const MULTI_LARP: &[Place] = &[
    file("Multi.asi", Dest::LarpMods),
    folder("Multi/", Dest::LarpMods),
];
const MULTI_VODKA: &[Place] = &[
    file("Multi.asi", Dest::ExeMods),
    folder("Multi/", Dest::ExeMods),
];
const MULTI_VICTORY: &[Place] = &[
    file("Multi.asi", Dest::VictoryMods),
    folder("Multi/", Dest::VictoryMods),
];
const MULTI_DARNER: &[Place] = &[
    file("Multi.asi", Dest::DarnerMods),
    folder("Multi/", Dest::DarnerMods),
];
const TOOL: &[Place] = &[];

const fn mark(look: Look, name: &'static str) -> Mark {
    Mark {
        look,
        name,
        role: Role::Switch,
        inside: None,
    }
}
const fn part(look: Look, name: &'static str) -> Mark {
    Mark {
        look,
        name,
        role: Role::Part,
        inside: None,
    }
}
const fn parked(look: Look, name: &'static str) -> Mark {
    Mark {
        look,
        name,
        role: Role::Parked,
        inside: None,
    }
}
const fn extra(look: Look, name: &'static str) -> Mark {
    Mark {
        look,
        name,
        role: Role::Extra,
        inside: None,
    }
}

const KEROSENE_MARKS: &[Mark] = &[
    mark(Look::Mods, "Kerosene.asi"),
    extra(Look::Mods, "Kerosene/"),
];
const WS_MARKS: &[Mark] = &[mark(Look::Mods, "worldsmith.dll")];
const ACH_MARKS: &[Mark] = &[mark(Look::Mods, "Achievements.dll")];
const PS_MARKS: &[Mark] = &[mark(Look::Mods, "protagonist-swap.dll")];
const MFG_MARKS: &[Mark] = &[
    mark(Look::At(Dest::ExeMfg), "MFGUnlocker.dll"),
    mark(Look::At(Dest::ExeMfg), "winmm.dll"),
    mark(Look::Root, "mfg/MFGUnlocker.dll"),
    mark(Look::Mods, "MFGUnlocker.dll"),
];
const VISE_MARKS: &[Mark] = &[
    part(Look::At(Dest::ExeDir), "vise_core.dll"),
    part(Look::At(Dest::ExeDir), ".vise-install-manifest.json"),
    Mark {
        look: Look::At(Dest::ExeDir),
        name: "xinput1_4.dll",
        role: Role::Switch,
        inside: Some("vise_core.dll"),
    },
];
const MODMEE_MARKS: &[Mark] = &[
    mark(Look::At(Dest::ExeDir), "plugins/modmee.asi"),
    parked(Look::At(Dest::ExeDir), "plugins/disabled/modmee.asi"),
    parked(Look::At(Dest::ExeDir), "plugins/.disabled/modmee.asi"),
    extra(Look::At(Dest::ExeDir), "plugins/modmee_core/"),
];
const SIXM_MARKS: &[Mark] = &[
    mark(Look::Mods, "sixm.dll"),
    part(Look::Mods, "sixm_host.dll"),
];
const MULTI_MARKS: &[Mark] = &[mark(Look::Mods, "Multi.asi"), extra(Look::Mods, "Multi/")];
const NO_MARKS: &[Mark] = &[];

const ONLINE: &[&str] = &["sixm", "keroseneMulti"];

const RECIPES: &[Recipe] = &[
    Recipe {
        id: "sixm",
        host: Host::GitHub("traidy2222/sixm"),
        sums: Some("SHA256SUMS.txt"),
        kind: Kind::Files,
        nvidia_only: false,
        needs: None,
        strip_top: false,
        plans: &[
            Plan {
                family: Family::Larp,
                asset: "sixm-mod-*.zip",
                places: SIXM_LARP,
            },
            Plan {
                family: Family::Vodka,
                asset: "sixm-mod-*.zip",
                places: SIXM_VODKA,
            },
        ],
        marks: SIXM_MARKS,
        whiskey: None,
    },
    Recipe {
        id: "keroseneMulti",
        host: Host::GitHub("Satanas1275/Kerosene-multiplayer"),
        sums: None,
        kind: Kind::Files,
        nvidia_only: false,
        needs: Some("kerosene"),
        strip_top: false,
        plans: &[
            Plan {
                family: Family::Larp,
                asset: ".zip",
                places: MULTI_LARP,
            },
            Plan {
                family: Family::Vodka,
                asset: ".zip",
                places: MULTI_VODKA,
            },
            Plan {
                family: Family::Victory,
                asset: ".zip",
                places: MULTI_VICTORY,
            },
            Plan {
                family: Family::Darner,
                asset: ".zip",
                places: MULTI_DARNER,
            },
        ],
        marks: MULTI_MARKS,
        whiskey: None,
    },
    Recipe {
        id: "kerosene",
        host: Host::GitHub("ACDevkit/Kerosene"),
        sums: Some("-SHA256SUMS.txt"),
        kind: Kind::Files,
        nvidia_only: false,
        needs: None,
        strip_top: false,
        plans: &[
            Plan {
                family: Family::Larp,
                asset: "-larp.zip",
                places: KEROSENE_LARP,
            },
            Plan {
                family: Family::Vodka,
                asset: "-larp.zip",
                places: KEROSENE_VODKA,
            },
            Plan {
                family: Family::Victory,
                asset: "-victory-darner.zip",
                places: KEROSENE_VICTORY,
            },
            Plan {
                family: Family::Darner,
                asset: "-victory-darner.zip",
                places: KEROSENE_DARNER,
            },
        ],
        marks: KEROSENE_MARKS,
        whiskey: None,
    },
    Recipe {
        id: "worldsmith",
        host: Host::Gitea("https://git.gtahub.st", "WorldSmith/WorldSmithTrainerVI"),
        sums: None,
        kind: Kind::Files,
        nvidia_only: false,
        needs: None,
        strip_top: false,
        plans: &[
            Plan {
                family: Family::Larp,
                asset: "worldsmith.dll",
                places: WS_LARP,
            },
            Plan {
                family: Family::Vodka,
                asset: "worldsmith.dll",
                places: WS_VODKA,
            },
            Plan {
                family: Family::Victory,
                asset: "worldsmith.dll",
                places: WS_VICTORY,
            },
            Plan {
                family: Family::Darner,
                asset: "worldsmith.dll",
                places: WS_DARNER,
            },
        ],
        marks: WS_MARKS,
        whiskey: None,
    },
    Recipe {
        id: "achievements",
        host: Host::GitHub("Sumo1433/SumoNoir-Achievements"),
        sums: None,
        kind: Kind::Files,
        nvidia_only: false,
        needs: None,
        strip_top: false,
        plans: &[
            Plan {
                family: Family::Larp,
                asset: "Achievements.dll",
                places: ACH_LARP,
            },
            Plan {
                family: Family::Vodka,
                asset: "Achievements.dll",
                places: ACH_VODKA,
            },
        ],
        marks: ACH_MARKS,
        whiskey: None,
    },
    Recipe {
        id: "protagonistSwap",
        host: Host::GitHub("Sweet-Victory/protagonist-swap-mod"),
        sums: None,
        kind: Kind::Files,
        nvidia_only: false,
        needs: None,
        strip_top: false,
        plans: &[
            Plan {
                family: Family::Larp,
                asset: ".zip",
                places: PS_LARP,
            },
            Plan {
                family: Family::Vodka,
                asset: ".zip",
                places: PS_VODKA,
            },
            Plan {
                family: Family::Darner,
                asset: ".zip",
                places: PS_DARNER,
            },
        ],
        marks: PS_MARKS,
        whiskey: None,
    },
    Recipe {
        id: "mfgUnlocker",
        host: Host::GitHub("dashdogy/MFG-Unlocker"),
        sums: Some("SHA256SUMS.txt"),
        kind: Kind::Files,
        nvidia_only: true,
        needs: None,
        strip_top: false,
        plans: &[
            Plan {
                family: Family::Larp,
                asset: ".zip",
                places: MFG_LARP,
            },
            Plan {
                family: Family::Vodka,
                asset: ".zip",
                places: MFG_LARP,
            },
            Plan {
                family: Family::Victory,
                asset: ".zip",
                places: MFG_VICTORY,
            },
            Plan {
                family: Family::Darner,
                asset: ".zip",
                places: MFG_DARNER,
            },
        ],
        marks: MFG_MARKS,
        whiskey: Some("mfg"),
    },
    Recipe {
        id: "vise",
        host: Host::GitHub("letilav0/VISE"),
        sums: Some("SHA256SUMS.txt"),
        kind: Kind::Files,
        nvidia_only: false,
        needs: None,
        strip_top: true,
        plans: &[Plan {
            family: Family::Larp,
            asset: "-windows-x64.zip",
            places: VISE_LARP,
        }],
        marks: VISE_MARKS,
        whiskey: Some("vise-bundle"),
    },
    Recipe {
        id: "modmee",
        host: Host::GitHub("Modmee/modmee-character-editor"),
        sums: None,
        kind: Kind::Files,
        nvidia_only: false,
        needs: Some("vise"),
        strip_top: false,
        plans: &[Plan {
            family: Family::Larp,
            asset: ".zip",
            places: MODMEE_LARP,
        }],
        marks: MODMEE_MARKS,
        whiskey: None,
    },
    Recipe {
        id: "enmaArabic",
        host: Host::Gitea("https://git.gtahub.st", "enma/gta6-arabic"),
        sums: Some("CHECKSUMS.txt"),
        kind: Kind::Tool,
        nvidia_only: false,
        needs: None,
        strip_top: false,
        plans: &[
            Plan {
                family: Family::Larp,
                asset: ".exe",
                places: TOOL,
            },
            Plan {
                family: Family::Vodka,
                asset: ".exe",
                places: TOOL,
            },
        ],
        marks: NO_MARKS,
        whiskey: None,
    },
    Recipe {
        id: "larpTrainer",
        host: Host::GitHub("Yoshi-233/larp-trainer"),
        sums: None,
        kind: Kind::Tool,
        nvidia_only: false,
        needs: None,
        strip_top: false,
        plans: &[Plan {
            family: Family::Larp,
            asset: "larp-trainer.exe",
            places: TOOL,
        }],
        marks: NO_MARKS,
        whiskey: None,
    },
    Recipe {
        id: "controllerIcons",
        host: Host::GitHub("thyaguster/gta-vi-controller-icons-mod"),
        sums: Some("SHA256SUMS.txt"),
        kind: Kind::Tool,
        nvidia_only: false,
        needs: None,
        strip_top: false,
        plans: &[
            Plan {
                family: Family::Larp,
                asset: "GTA_VI_Button_Icons_Installer.exe",
                places: TOOL,
            },
            Plan {
                family: Family::Darner,
                asset: "GTA_VI_Button_Icons_Installer.exe",
                places: TOOL,
            },
        ],
        marks: NO_MARKS,
        whiskey: None,
    },
];

const LOADERS: [&str; 4] = ["xinput1_4.dll", "winmm.dll", "dxgi.dll", "version.dll"];
const MAX_DOWNLOAD: u64 = 256 << 20;
const OFF: [&str; 2] = [".disabled", ".off"];
const MAX_SNIFF: u64 = 32 << 20;
const MAX_LISTED: usize = 200;
const WHISKEY_RECORD: &str = ".whiskey-addon.json";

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
}

#[derive(Clone, Serialize, Debug)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Job {
    Running,
    Done,
    Failed { error: String },
}

#[derive(Serialize, Debug)]
pub(crate) struct ModState {
    pub id: &'static str,
    pub families: Vec<Family>,
    pub nvidia_only: bool,
    pub needs: Option<&'static str>,
    pub tool: bool,
    pub fits: bool,
    pub installed: Option<Installed>,
    pub job: Option<Job>,
    pub note: Option<String>,
}

#[derive(Serialize, Debug)]
pub(crate) struct View {
    pub family: Option<Family>,
    pub mods: Vec<ModState>,
}

static JOBS: Mutex<BTreeMap<String, Job>> = Mutex::new(BTreeMap::new());
static NOTES: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

#[derive(Clone, Debug)]
pub(crate) struct Port {
    pub exe: PathBuf,
    pub family: Family,
    pub mods: Option<PathBuf>,
    pub found_mods: Vec<PathBuf>,
}

impl Port {
    pub(crate) fn from_program(exe: PathBuf) -> Option<Port> {
        Family::of(&exe).map(|family| Port {
            exe,
            family,
            mods: None,
            found_mods: Vec::new(),
        })
    }

    pub(crate) fn with_found_mods(mut self, mods: Vec<PathBuf>) -> Port {
        self.found_mods = mods;
        self
    }

    fn mods_dirs(&self) -> Vec<PathBuf> {
        let own = match self.family {
            Family::Larp => Dest::LarpMods,
            Family::Vodka => Dest::ExeMods,
            Family::Victory => Dest::VictoryMods,
            Family::Darner => Dest::DarnerMods,
        };
        let mut out: Vec<PathBuf> = self.dir(own).into_iter().collect();
        for dir in &self.found_mods {
            add_path(&mut out, dir.clone());
        }
        out
    }

    fn look_in(&self, look: Look) -> Vec<PathBuf> {
        match look {
            Look::At(dest) => self.dir(dest).into_iter().collect(),
            Look::Root => vec![self.larp_root()],
            Look::Mods => self.mods_dirs(),
        }
    }

    fn exe_dir(&self) -> PathBuf {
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

    fn dir(&self, dest: Dest) -> Option<PathBuf> {
        Some(match dest {
            Dest::ExeDir => self.exe_dir(),
            Dest::ExeMods => self
                .mods
                .clone()
                .unwrap_or_else(|| self.exe_dir().join("mods")),
            Dest::ExeMfg => self.exe_dir().join("mfg"),
            Dest::LarpMods => self.larp_root().join("mods"),
            Dest::VictoryMods => local_app_data()?.join("victory").join("mods"),
            Dest::DarnerMods => darner_home()?.join("mods"),
        })
    }

    fn key(&self) -> String {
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
                        _ => "larp",
                    },
                    hex(&digest.as_ref()[..6])
                )
            }
        }
    }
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

fn store() -> PathBuf {
    crate::launcher::workspace().join("dvr-mods")
}

fn manifest_path(port_key: &str, id: &str) -> PathBuf {
    store().join(port_key).join(format!("{id}.json"))
}

fn read_manifest(port_key: &str, id: &str) -> Option<Installed> {
    let own = fs::read_to_string(manifest_path(port_key, id))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok());
    if own.is_some() || cfg!(test) {
        return own;
    }
    adopt_tool(&store(), port_key, id)
}

fn adopt_tool(root: &Path, port_key: &str, id: &str) -> Option<Installed> {
    if !RECIPES.iter().any(|r| r.id == id && r.kind == Kind::Tool) {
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

fn same_path(a: &Path, b: &Path) -> bool {
    plain_path(a) == plain_path(b)
}

fn add_path(list: &mut Vec<PathBuf>, dir: PathBuf) {
    if !list.iter().any(|known| same_path(known, &dir)) {
        list.push(dir);
    }
}

fn at(dir: &Path, name: &str) -> PathBuf {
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
struct Listed {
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

fn kerosene_installs() -> Vec<Listed> {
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

fn found_in_place(recipe: &Recipe, port: &Port) -> Option<Installed> {
    found_with(recipe, port, &kerosene_installs())
}

fn found_with(recipe: &Recipe, port: &Port, listed: &[Listed]) -> Option<Installed> {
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
    for mark in recipe.marks {
        let mut dirs = port.look_in(mark.look);
        if mark.look == Look::Mods {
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
                path.is_file() && mark.inside.is_none_or(|text| mentions(path, text))
            }
        };
        let (mut on, mut off) = (false, false);
        for dir in &dirs {
            let plain = Some(at(dir, name)).filter(|path| named(path));
            let parked: Vec<PathBuf> = OFF
                .iter()
                .map(|suffix| at(dir, &format!("{name}{suffix}")))
                .filter(|path| named(path))
                .collect();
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
        .and_then(|sub| whiskey_addon(&port.exe_dir().join(sub)))
    {
        by = Some("Whiskey".to_owned());
        version = record.version;
    }
    Some(Installed {
        id: recipe.id.to_string(),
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
    })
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

fn job_key(port_key: &str, id: &str) -> String {
    format!("{port_key}/{id}")
}

pub(crate) fn view(port: Option<&Port>, nvidia: bool) -> View {
    let jobs = JOBS.lock().unwrap().clone();
    let notes = NOTES.lock().unwrap().clone();
    let listed = if port.is_some() {
        kerosene_installs()
    } else {
        Vec::new()
    };
    let mods = RECIPES
        .iter()
        .map(|r| {
            let families: Vec<Family> = r.plans.iter().map(|p| p.family).collect();
            let fits = port.is_some_and(|p| families.contains(&p.family))
                && (!r.nvidia_only || nvidia)
                && cfg!(windows);
            let key = port.map(Port::key);
            ModState {
                id: r.id,
                families,
                nvidia_only: r.nvidia_only,
                needs: r.needs,
                tool: r.kind == Kind::Tool,
                fits,
                installed: key
                    .as_deref()
                    .and_then(|k| read_manifest(k, r.id))
                    .or_else(|| port.and_then(|p| found_with(r, p, &listed))),
                job: key
                    .as_deref()
                    .and_then(|k| jobs.get(&job_key(k, r.id)).cloned()),
                note: key.and_then(|k| notes.get(&job_key(&k, r.id)).cloned()),
            }
        })
        .collect();
    View {
        family: port.map(|p| p.family),
        mods,
    }
}

pub(crate) fn start(id: &str, port: Port, remove: bool, ctx: &Ctx) -> Result<(), String> {
    let recipe = RECIPES
        .iter()
        .find(|r| r.id == id)
        .ok_or_else(|| format!("Unknown mod: {id}"))?;
    if !remove && !recipe.plans.iter().any(|p| p.family == port.family) {
        return Err("This mod does not support this port.".into());
    }
    if read_manifest(&port.key(), recipe.id).is_none() && found_in_place(recipe, &port).is_some() {
        return Err(msg_str!(
            "Another tool installed this mod on this port, so DVR leaves it as it is. Change or remove it with that tool."
        )
        .into());
    }
    let key = job_key(&port.key(), recipe.id);
    {
        let mut jobs = JOBS.lock().unwrap();
        if matches!(jobs.get(&key), Some(Job::Running)) {
            return Ok(());
        }
        jobs.insert(key.clone(), Job::Running);
    }
    ctx.request_repaint();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let result = if remove {
            uninstall(recipe, &port)
        } else {
            install(recipe, &port)
        };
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
    let installed = read_manifest(&port.key(), id).ok_or("Not installed.")?;
    let tool = installed.tool.ok_or("Not a tool.")?;
    if !tool.is_file() {
        return Err("The program is gone: install it again.".into());
    }
    let mut c = std::process::Command::new(&tool);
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

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
    #[serde(default)]
    uuid: Option<String>,
}

fn sources(host: Host, asset: &Asset) -> Vec<String> {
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
    };
    let gitea = Host::Gitea("https://git.gtahub.st", "enma/gta6-arabic");
    assert_eq!(
        sources(gitea, &asset(Some("0f71e555-36ea-416f-a726-f915938599ca"))),
        [
            "https://git.gtahub.st/attachments/0f71e555-36ea-416f-a726-f915938599ca",
            "https://git.gtahub.st/enma/gta6-arabic/releases/download/v1/GTA6-Arabic.exe",
        ]
    );
    assert_eq!(sources(gitea, &asset(Some("../x"))).len(), 1);
    assert_eq!(sources(gitea, &asset(None)).len(), 1);
    assert_eq!(
        sources(Host::GitHub("a/b"), &asset(Some("0f71e555"))).len(),
        1
    );
}

fn latest(host: Host) -> Result<Release, String> {
    let body = match host {
        Host::GitHub(repo) => crate::github::get(
            &format!("https://api.github.com/repos/{repo}/releases/latest"),
            4 << 20,
        )
        .map_err(|e| match e {
            crate::github::Error::Limited(_) => {
                "GitHub is limiting requests from this network: try again later.".to_string()
            }
            crate::github::Error::Status(code) => format!("GitHub answered {code}."),
            other => format!("{other:?}"),
        })?,
        Host::Gitea(base, repo) => {
            let response = crate::net::agent()
                .get(&format!("{base}/api/v1/repos/{repo}/releases/latest"))
                .set("User-Agent", crate::brand::USER_AGENT)
                .timeout(Duration::from_secs(60))
                .call()
                .map_err(|e| format!("could not read the release ({e})"))?;
            let mut out = Vec::new();
            response
                .into_reader()
                .take(4 << 20)
                .read_to_end(&mut out)
                .map_err(|e| e.to_string())?;
            out
        }
    };
    serde_json::from_slice(&body).map_err(|e| format!("unreadable release ({e})"))
}

fn plain_file_name(name: &str) -> bool {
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

fn pick<'a>(release: &'a Release, ending: &str) -> Option<&'a Asset> {
    let want = ending.to_ascii_lowercase();
    release.assets.iter().find(|a| {
        let name = a.name.to_ascii_lowercase();
        if let Some((head, tail)) = want.split_once('*') {
            name.len() >= head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail)
        } else if want.contains('-') || want.starts_with('.') {
            name.ends_with(&want)
        } else {
            name == want || name.ends_with(&want)
        }
    })
}

fn expected_sha(
    host: Host,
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
    let list = pick(release, sums?)?;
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
        sums_lookup(&text, &asset.name)
    })
}

fn sums_lookup(text: &str, name: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file.eq_ignore_ascii_case(name) && hash.len() == 64).then(|| hash.to_ascii_lowercase())
    })
}

fn from_mod_host(url: &str) -> bool {
    [
        "https://github.com/",
        "https://git.gtahub.st/",
        "https://objects.githubusercontent.com/",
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
    assert!(!from_mod_host("http://github.com/a/b/x.zip"));
    assert!(!from_mod_host("https://github.com.evil.example/x.zip"));
    assert!(!from_mod_host("https://example.com/x.zip"));
}

fn download_first(urls: &[String], to: &Path) -> Result<String, String> {
    let mut failed = String::new();
    for url in urls {
        match download(url, to) {
            Ok(sha) => return Ok(sha),
            Err(error) => failed = error,
        }
    }
    let _ = fs::remove_file(to);
    Err(failed)
}

fn download(url: &str, to: &Path) -> Result<String, String> {
    if !from_mod_host(url) {
        return Err(format!(
            "refused a download from outside the mod's host: {url}"
        ));
    }
    let response = crate::net::agent()
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(Duration::from_secs(1800))
        .call()
        .map_err(|e| format!("could not download ({e})"))?;
    let mut body = response.into_reader();
    let mut out = File::create(to).map_err(|e| e.to_string())?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 20];
    let mut got = 0u64;
    loop {
        let read = body
            .read(&mut buffer)
            .map_err(|e| format!("the download stopped ({e})"))?;
        if read == 0 {
            break;
        }
        got += read as u64;
        if got > MAX_DOWNLOAD {
            return Err("the download is larger than expected".into());
        }
        digest.update(&buffer[..read]);
        out.write_all(&buffer[..read]).map_err(|e| e.to_string())?;
    }
    Ok(hex(digest.finish().as_ref()))
}

fn safe_rel(name: &str) -> Option<PathBuf> {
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

const MAX_EXPANDED: u64 = 1 << 30;

fn entries(zip_path: &Path, strip_top: bool) -> Result<Vec<(String, Vec<u8>)>, String> {
    entries_within(zip_path, strip_top, MAX_EXPANDED)
}

fn entries_within(
    zip_path: &Path,
    strip_top: bool,
    cap: u64,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let file = File::open(zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("not a zip ({e})"))?;
    let too_big = || format!("the download expands to more than {} MB", cap >> 20);
    let mut declared = 0u64;
    for i in 0..zip.len() {
        let entry = zip.by_index_raw(i).map_err(|e| e.to_string())?;
        declared = declared.saturating_add(entry.size());
        if declared > cap {
            return Err(too_big());
        }
    }
    let mut left = cap;
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let mut name = entry.name().map_err(|e| e.to_string())?.replace('\\', "/");
        if strip_top {
            match name.split_once('/') {
                Some((_, rest)) => name = rest.to_string(),
                None => continue,
            }
        }
        let mut data = Vec::new();
        (&mut entry)
            .take(left + 1)
            .read_to_end(&mut data)
            .map_err(|e| e.to_string())?;
        if data.len() as u64 > left {
            return Err(too_big());
        }
        left -= data.len() as u64;
        out.push((name, data));
    }
    Ok(out)
}

fn plan_files(
    recipe: &Recipe,
    plan: &Plan,
    port: &Port,
    archive: &Path,
    asset_name: &str,
) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    let mut out = Vec::new();
    let is_zip = asset_name.to_ascii_lowercase().ends_with(".zip");
    let zipped = if is_zip {
        entries(archive, recipe.strip_top)?
    } else {
        Vec::new()
    };
    for place in plan.places {
        let base = port
            .dir(place.dest)
            .ok_or("The port's folder is not known.")?;
        match place.take {
            Take::Raw => {
                let data = fs::read(archive).map_err(|e| e.to_string())?;
                out.push((base.join(place.rename.unwrap_or(asset_name)), data));
            }
            Take::File(path) => {
                let (_, data) = zipped
                    .iter()
                    .find(|(n, _)| n.eq_ignore_ascii_case(path))
                    .ok_or_else(|| format!("{path} is missing from the download"))?;
                let name = place
                    .rename
                    .map(str::to_string)
                    .unwrap_or_else(|| path.rsplit('/').next().unwrap_or(path).to_string());
                out.push((base.join(name), data.clone()));
            }
            Take::Folder(prefix) => {
                let keep_prefix =
                    matches!(prefix, "profiles/" | "plugins/" | "scripts/lib/" | "Multi/");
                let mut any = false;
                for (name, data) in &zipped {
                    if !name
                        .to_ascii_lowercase()
                        .starts_with(&prefix.to_ascii_lowercase())
                    {
                        continue;
                    }
                    let rel = if keep_prefix {
                        name.as_str()
                    } else {
                        &name[prefix.len()..]
                    };
                    if recipe.id == "modmee"
                        && !rel.to_ascii_lowercase().starts_with("plugins/modmee")
                    {
                        continue;
                    }
                    let rel = safe_rel(rel)
                        .ok_or_else(|| format!("unsafe path in the download: {name}"))?;
                    out.push((base.join(rel), data.clone()));
                    any = true;
                }
                if !any {
                    return Err(format!("{prefix} is missing from the download"));
                }
            }
        }
    }
    Ok(out)
}

fn keeps(recipe: &Recipe, path: &Path) -> bool {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    match recipe.id {
        "vise" => name == "vise.ini",
        "keroseneMulti" => name == "settings.ini",
        _ => false,
    }
}

fn online_conflict(recipe: &Recipe, port: &Port) -> Option<&'static str> {
    if !ONLINE.contains(&recipe.id) {
        return None;
    }
    let key = port.key();
    ONLINE.iter().copied().find(|id| {
        *id != recipe.id
            && (read_manifest(&key, id).is_some()
                || RECIPES
                    .iter()
                    .find(|r| r.id == *id)
                    .is_some_and(|r| found_in_place(r, port).is_some()))
    })
}

fn ours_elsewhere(port_key: &str, except: &str) -> Vec<PathBuf> {
    let dir = store().join(port_key);
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let id = name.strip_suffix(".json")?.to_string();
            (id != except)
                .then(|| read_manifest(port_key, &id))
                .flatten()
        })
        .flat_map(|m| m.files)
        .collect()
}

fn install(recipe: &Recipe, port: &Port) -> Result<(), String> {
    if !cfg!(windows) {
        return Err("Mods are installed on Windows only.".into());
    }
    let plan = recipe
        .plans
        .iter()
        .find(|p| p.family == port.family)
        .ok_or("This mod does not support this port.")?;
    let key = port.key();
    if read_manifest(&key, recipe.id).is_none() && found_in_place(recipe, port).is_some() {
        return Err(format!("found:{}", recipe.id));
    }
    if let Some(other) = online_conflict(recipe, port) {
        return Err(format!("online:{other}"));
    }
    if let Some(need) = recipe.needs {
        let have = read_manifest(&key, need).is_some()
            || RECIPES
                .iter()
                .find(|r| r.id == need)
                .is_some_and(|r| found_in_place(r, port).is_some());
        if !have {
            return Err(format!("needs:{need}"));
        }
    }
    let release = latest(recipe.host)?;
    let asset = pick(&release, plan.asset)
        .ok_or_else(|| format!("the release {} has no file for this port", release.tag_name))?;
    if !plain_file_name(&asset.name) {
        return Err(format!(
            "the release file {:?} is not a plain file name: nothing was installed",
            asset.name
        ));
    }
    let expected = expected_sha(recipe.host, &release, asset, recipe.sums);
    let work = store().join("download");
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let archive = work.join(&asset.name);
    let got = download_first(&sources(recipe.host, asset), &archive)?;
    if let Some(want) = &expected {
        if &got != want {
            let _ = fs::remove_file(&archive);
            return Err(format!(
                "the download is not the published one (SHA-256 {got}): nothing was installed"
            ));
        }
    }
    let previous = read_manifest(&key, recipe.id);
    if recipe.kind == Kind::Tool {
        let dir = store().join(&key).join("tools").join(recipe.id);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let tool = dir.join(&asset.name);
        fs::copy(&archive, &tool).map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&archive);
        return save(
            &key,
            Installed {
                id: recipe.id.into(),
                tag: release.tag_name,
                sha256: got,
                verified: expected.is_some(),
                family: port.family,
                files: vec![tool.clone()],
                backups: Vec::new(),
                tool: Some(tool),
                off: false,
                by: None,
                version: None,
            },
        );
    }
    let files = plan_files(recipe, plan, port, &archive, &asset.name)?;
    let _ = fs::remove_file(&archive);
    let mine: Vec<PathBuf> = previous
        .as_ref()
        .map(|m| m.files.clone())
        .unwrap_or_default();
    let others = ours_elsewhere(&key, recipe.id);
    for (path, _) in &files {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        if path.exists() && !mine.contains(path) && LOADERS.contains(&name.as_str()) {
            let owner = if others.contains(path) {
                "another mod installed by DVR"
            } else {
                "another mod"
            };
            return Err(format!("conflict:{name}:{owner}"));
        }
    }
    let backup_root = store().join(&key).join("backup").join(recipe.id);
    let mut backups = previous
        .as_ref()
        .map(|m| m.backups.clone())
        .unwrap_or_default();
    let mut written = Vec::new();
    for (path, data) in &files {
        if path.exists() && keeps(recipe, path) {
            if mine.contains(path) {
                written.push(path.clone());
            }
            continue;
        }
        if path.exists() && !mine.contains(path) {
            let rel = path
                .strip_prefix(port.dir(Dest::ExeDir).unwrap_or_default())
                .map(Path::to_path_buf)
                .unwrap_or_else(|_| PathBuf::from(path.file_name().unwrap_or_default()));
            let saved = backup_root.join(rel);
            if let Some(parent) = saved.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(path, &saved).map_err(|e| e.to_string())?;
            backups.push((path.clone(), saved));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("could not make {} ({e})", parent.display()))?;
        }
        fs::write(path, data).map_err(|e| {
            format!(
                "could not write {} ({e}): is the game running?",
                path.display()
            )
        })?;
        written.push(path.clone());
    }
    for old in mine.iter().filter(|p| !written.contains(p)) {
        let _ = fs::remove_file(old);
    }
    if port.family == Family::Darner {
        darner_mods_on()?;
    }
    save(
        &key,
        Installed {
            id: recipe.id.into(),
            tag: release.tag_name,
            sha256: got,
            verified: expected.is_some(),
            family: port.family,
            files: written,
            backups,
            tool: None,
            off: false,
            by: None,
            version: None,
        },
    )
}

fn save(key: &str, installed: Installed) -> Result<(), String> {
    let path = manifest_path(key, &installed.id);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(&installed).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| e.to_string())
}

fn uninstall(recipe: &Recipe, port: &Port) -> Result<(), String> {
    let key = port.key();
    let installed = read_manifest(&key, recipe.id).ok_or("Not installed.")?;
    let dependents: Vec<&str> = RECIPES
        .iter()
        .filter(|r| {
            r.needs == Some(recipe.id)
                && (read_manifest(&key, r.id).is_some() || found_in_place(r, port).is_some())
        })
        .map(|r| r.id)
        .collect();
    if let Some(d) = dependents.first() {
        return Err(format!("needed-by:{d}"));
    }
    for file in &installed.files {
        if file.exists() {
            fs::remove_file(file).map_err(|e| {
                format!(
                    "could not remove {} ({e}): is the game running?",
                    file.display()
                )
            })?;
        }
        let mut dir = file.parent();
        while let Some(d) = dir {
            if fs::remove_dir(d).is_err() {
                break;
            }
            dir = d.parent();
        }
    }
    for (original, saved) in &installed.backups {
        if saved.is_file() && !original.exists() {
            let _ = fs::copy(saved, original);
        }
    }
    let _ = fs::remove_dir_all(store().join(&key).join("backup").join(recipe.id));
    if let Some(tool) = &installed.tool {
        if let Some(dir) = tool.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }
    fs::remove_file(manifest_path(&key, recipe.id)).map_err(|e| e.to_string())
}

fn darner_mods_on() -> Result<(), String> {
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
    fn a_mod_archive_is_expanded_only_up_to_the_cap() {
        let dir = std::env::temp_dir().join(format!("dvr-mod-cap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let archive = dir.join("mod.zip");
        let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        for name in ["top/a.dll", "top/b.dll"] {
            writer.start_file(name, options).unwrap();
            writer.write_all(&[7u8; 600]).unwrap();
        }
        writer.finish().unwrap();
        let read = entries_within(&archive, true, 2000).unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].0, "a.dll");
        assert_eq!(read[1].1.len(), 600);
        let refused = entries_within(&archive, true, 1000).unwrap_err();
        assert!(refused.contains("expands to more than"), "{refused}");
        fs::remove_dir_all(&dir).ok();
    }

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
        assert_eq!(
            port.dir(Dest::LarpMods).unwrap(),
            PathBuf::from("C:/Larp/mods")
        );
        assert_eq!(
            port.dir(Dest::ExeDir).unwrap(),
            PathBuf::from("C:/Larp/bin")
        );
        assert_eq!(
            port.dir(Dest::ExeMfg).unwrap(),
            PathBuf::from("C:/Larp/bin/mfg")
        );
        let flat = Port::from_program(PathBuf::from("C:/Vodka/vodka.exe")).unwrap();
        assert_eq!(
            flat.dir(Dest::ExeMods).unwrap(),
            PathBuf::from("C:/Vodka/mods")
        );
        let americas = Port {
            mods: Some(PathBuf::from("C:/Users/me/AppData/Local/larp/mods")),
            ..flat
        };
        assert_eq!(
            americas.dir(Dest::ExeMods).unwrap(),
            PathBuf::from("C:/Users/me/AppData/Local/larp/mods")
        );
        assert_eq!(
            americas.dir(Dest::ExeDir).unwrap(),
            PathBuf::from("C:/Vodka")
        );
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
        let release = Release {
            tag_name: "v1".into(),
            assets: vec![
                Asset {
                    name: "Kerosene-0.11.0-alpha-SHA256SUMS.txt".into(),
                    browser_download_url: String::new(),
                    digest: None,
                    uuid: None,
                },
                Asset {
                    name: "Kerosene-0.11.0-alpha-larp.zip".into(),
                    browser_download_url: String::new(),
                    digest: None,
                    uuid: None,
                },
                Asset {
                    name: "Kerosene-0.11.0-alpha-victory-darner.zip".into(),
                    browser_download_url: String::new(),
                    digest: None,
                    uuid: None,
                },
            ],
        };
        assert_eq!(
            pick(&release, "-larp.zip").unwrap().name,
            "Kerosene-0.11.0-alpha-larp.zip"
        );
        assert_eq!(
            pick(&release, "-victory-darner.zip").unwrap().name,
            "Kerosene-0.11.0-alpha-victory-darner.zip"
        );
        assert_eq!(
            pick(&release, "-SHA256SUMS.txt").unwrap().name,
            "Kerosene-0.11.0-alpha-SHA256SUMS.txt"
        );
    }

    #[test]
    fn every_recipe_has_a_plan() {
        for r in RECIPES {
            assert!(!r.plans.is_empty(), "{}", r.id);
            assert_eq!(
                r.kind == Kind::Tool,
                r.plans.iter().all(|p| p.places.is_empty()),
                "{}",
                r.id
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
        RECIPES.iter().find(|r| r.id == id).unwrap()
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
        for r in RECIPES {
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
                },
                ManagedMod {
                    name: "Photo Mode".into(),
                    on: false,
                    version: None,
                },
            ]
        );
        let _ = fs::remove_dir_all(root);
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
        let mod_named = |name: &str, on: bool| ManagedMod {
            name: name.into(),
            on,
            version: None,
        };
        assert_eq!(
            list[0].mods,
            [
                mod_named("Camera", false),
                mod_named("Speed", false),
                mod_named("trainer", true),
            ]
        );
        assert!(managed(None, Some(Path::new("relative"))).is_empty());
        let _ = fs::remove_dir_all(game);
    }

    #[test]
    fn a_found_mod_is_never_installed_a_second_time() {
        let root = scratch("twice");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        put(root.join("Larp/mods/worldsmith.dll.disabled"), b"ws");
        let ctx = Ctx::new(|| {});
        for remove in [false, true] {
            let refused = start("worldsmith", larp.clone(), remove, &ctx).unwrap_err();
            assert!(
                refused.starts_with("Another tool installed this mod"),
                "{refused}"
            );
        }
        let job = job_key(&larp.key(), "worldsmith");
        assert!(
            !JOBS.lock().unwrap().contains_key(&job),
            "no job was started"
        );
        if cfg!(windows) {
            assert_eq!(
                install(recipe("worldsmith"), &larp).unwrap_err(),
                "found:worldsmith"
            );
        }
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
    #[ignore]
    fn real_archives_map_to_the_right_places() {
        let dir = PathBuf::from(std::env::var("DVR_PROBE").unwrap());
        let larp = Port::from_program(PathBuf::from("C:/Larp/bin/larp.exe")).unwrap();
        let vodka = Port::from_program(PathBuf::from("C:/Vodka/vodka.exe")).unwrap();
        let cases = [
            ("kerosene", "Kerosene-0.11.0-alpha-larp.zip", &larp),
            ("kerosene", "Kerosene-0.11.0-alpha-larp.zip", &vodka),
            ("protagonistSwap", "ProtagonistSwapMod-alpha2.2.zip", &larp),
            ("protagonistSwap", "ProtagonistSwapMod-alpha2.2.zip", &vodka),
            ("mfgUnlocker", "mfg.zip", &larp),
            ("vise", "VISE-Runner-Bundle-0.4.0-windows-x64.zip", &larp),
            ("modmee", "modmee.zip", &larp),
        ];
        for (id, file, port) in cases {
            let recipe = RECIPES.iter().find(|r| r.id == id).unwrap();
            let plan = recipe
                .plans
                .iter()
                .find(|p| p.family == port.family)
                .unwrap();
            let files = plan_files(recipe, plan, port, &dir.join(file), file).unwrap();
            println!("== {id} on {:?}: {} files", port.family, files.len());
            for (path, data) in files.iter().take(6) {
                println!("   {} ({} bytes)", path.display(), data.len());
            }
        }
    }

    fn zip_at(path: &Path, files: &[(&str, &[u8])]) {
        use std::io::Write as _;
        let mut zip = zip::ZipWriter::new(fs::File::create(path).unwrap());
        for (name, data) in files {
            if name.ends_with('/') {
                zip.add_directory(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
            } else {
                zip.start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(data).unwrap();
            }
        }
        zip.finish().unwrap();
    }

    #[test]
    fn online_mods_pick_their_own_release_file() {
        let asset = |name: &str| Asset {
            name: name.into(),
            browser_download_url: String::new(),
            digest: None,
            uuid: None,
        };
        let release = Release {
            tag_name: "p11.197".into(),
            assets: vec![
                asset("SHA256SUMS.txt"),
                asset("SixM-Windows-Launcher.zip"),
                asset("sixm-server-p11.zip"),
                asset("sixm-mod-p11.zip"),
                asset("sixm.dll"),
            ],
        };
        assert_eq!(
            pick(&release, "sixm-mod-*.zip").unwrap().name,
            "sixm-mod-p11.zip"
        );
        let later = Release {
            tag_name: "p12.1".into(),
            assets: vec![asset("sixm-server-p12.zip"), asset("sixm-mod-p12.zip")],
        };
        assert_eq!(
            pick(&later, "sixm-mod-*.zip").unwrap().name,
            "sixm-mod-p12.zip"
        );
        assert!(pick(&release, "sixm-mod-*.tar").is_none());
    }

    #[test]
    fn online_mods_land_beside_the_mods_their_port_loads() {
        let root = scratch("online");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        let vodka = port_at(root.join("Vodka").join("vodka.exe"));
        let sixm = root.join("sixm-mod-p11.zip");
        zip_at(
            &sixm,
            &[
                ("README.txt", b"r"),
                ("LICENSE.txt", b"l"),
                ("host-source.json", b"{}"),
                ("sixm.dll", b"MZ client"),
                ("sixm_host.dll", b"MZ host"),
            ],
        );
        let multi = root.join("kerosene-multiplayer-1.1.1.zip");
        zip_at(
            &multi,
            &[
                ("Multi.asi", b"MZ multi"),
                ("Multi/", b""),
                ("Multi/settings.ini", b"enabled=0\n"),
                ("README.md", b"r"),
                ("LICENSE", b"l"),
            ],
        );
        let files = |id: &str, port: &Port, archive: &Path| {
            let r = recipe(id);
            let plan = r.plans.iter().find(|p| p.family == port.family).unwrap();
            let name = archive.file_name().unwrap().to_string_lossy().into_owned();
            let mut got: Vec<PathBuf> = plan_files(r, plan, port, archive, &name)
                .unwrap()
                .into_iter()
                .map(|(path, _)| path)
                .collect();
            got.sort();
            got
        };
        let larp_mods = root.join("Larp").join("mods");
        let vodka_mods = root.join("Vodka").join("mods");
        assert_eq!(
            files("sixm", &larp, &sixm),
            vec![larp_mods.join("sixm.dll"), larp_mods.join("sixm_host.dll")]
        );
        assert_eq!(
            files("sixm", &vodka, &sixm),
            vec![
                vodka_mods.join("sixm.dll"),
                vodka_mods.join("sixm_host.dll")
            ]
        );
        assert_eq!(
            files("keroseneMulti", &larp, &multi),
            vec![
                larp_mods.join("Multi").join("settings.ini"),
                larp_mods.join("Multi.asi")
            ]
        );
        assert_eq!(
            files("keroseneMulti", &vodka, &multi),
            vec![
                vodka_mods.join("Multi").join("settings.ini"),
                vodka_mods.join("Multi.asi")
            ]
        );
        assert_eq!(recipe("keroseneMulti").needs, Some("kerosene"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_players_own_settings_stay_on_update() {
        assert!(keeps(
            recipe("keroseneMulti"),
            Path::new("C:/L/mods/Multi/settings.ini")
        ));
        assert!(keeps(recipe("vise"), Path::new("C:/L/vise.ini")));
        assert!(!keeps(
            recipe("keroseneMulti"),
            Path::new("C:/L/mods/Multi.asi")
        ));
        assert!(!keeps(recipe("sixm"), Path::new("C:/L/mods/settings.ini")));
    }

    #[test]
    fn one_online_mod_per_port() {
        let root = scratch("one-online");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        assert_eq!(online_conflict(recipe("keroseneMulti"), &larp), None);
        put(root.join("Larp").join("mods").join("sixm.dll"), b"MZ");
        put(root.join("Larp").join("mods").join("sixm_host.dll"), b"MZ");
        assert_eq!(
            online_conflict(recipe("keroseneMulti"), &larp),
            Some("sixm")
        );
        assert_eq!(online_conflict(recipe("sixm"), &larp), None);
        assert_eq!(online_conflict(recipe("kerosene"), &larp), None);
        let _ = fs::remove_dir_all(&root);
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
