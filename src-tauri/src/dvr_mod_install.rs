use crate::notify::Ctx;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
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

struct Recipe {
    id: &'static str,
    host: Host,
    sums: Option<&'static str>,
    kind: Kind,
    nvidia_only: bool,
    needs: Option<&'static str>,
    strip_top: bool,
    plans: &'static [Plan],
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
const TOOL: &[Place] = &[];

const RECIPES: &[Recipe] = &[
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
    },
];

const LOADERS: [&str; 4] = ["xinput1_4.dll", "winmm.dll", "dxgi.dll", "version.dll"];
const MAX_DOWNLOAD: u64 = 256 << 20;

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
}

#[derive(Serialize, Debug)]
pub(crate) struct View {
    pub family: Option<Family>,
    pub mods: Vec<ModState>,
}

static JOBS: Mutex<BTreeMap<String, Job>> = Mutex::new(BTreeMap::new());

#[derive(Clone, Debug)]
pub(crate) struct Port {
    pub exe: PathBuf,
    pub family: Family,
    pub mods: Option<PathBuf>,
}

impl Port {
    pub(crate) fn program(&self) -> &Path {
        &self.exe
    }

    pub(crate) fn from_program(exe: PathBuf) -> Option<Port> {
        Family::of(&exe).map(|family| Port {
            exe,
            family,
            mods: None,
        })
    }

    fn exe_dir(&self) -> PathBuf {
        self.exe.parent().map(Path::to_path_buf).unwrap_or_default()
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
    let text = fs::read_to_string(manifest_path(port_key, id)).ok()?;
    serde_json::from_str(&text).ok()
}

fn found_in_place(recipe: &Recipe, port: &Port) -> Option<Installed> {
    let plan = recipe.plans.iter().find(|p| p.family == port.family)?;
    let mut files = Vec::new();
    for place in plan.places {
        let name = match (place.take, place.rename) {
            (Take::Raw, Some(name)) => name,
            _ => return None,
        };
        let path = port.dir(place.dest)?.join(name);
        if !path.is_file() {
            return None;
        }
        files.push(path);
    }
    if files.is_empty() {
        return None;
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
    })
}

fn job_key(port_key: &str, id: &str) -> String {
    format!("{port_key}/{id}")
}

pub(crate) fn view(port: Option<&Port>, nvidia: bool) -> View {
    let jobs = JOBS.lock().unwrap().clone();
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
                    .or_else(|| port.and_then(|p| found_in_place(r, p))),
                job: key.and_then(|k| jobs.get(&job_key(&k, r.id)).cloned()),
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
        if want.contains('-') || want.starts_with('.') {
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
                let keep_prefix = matches!(prefix, "profiles/" | "plugins/" | "scripts/lib/");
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
    if let Some(need) = recipe.needs {
        if read_manifest(&key, need).is_none() {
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
        if recipe.id == "vise" && path.file_name().is_some_and(|n| n == "vise.ini") && path.exists()
        {
            continue;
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
    let installed = read_manifest(&key, recipe.id)
        .or_else(|| found_in_place(recipe, port))
        .ok_or("Not installed.")?;
    let dependents: Vec<&str> = RECIPES
        .iter()
        .filter(|r| r.needs == Some(recipe.id) && read_manifest(&key, r.id).is_some())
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
        let port = Port {
            exe: PathBuf::from("C:/Larp/bin/larp.exe"),
            family: Family::Larp,
            mods: None,
        };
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
        let flat = Port {
            exe: PathBuf::from("C:/Vodka/vodka.exe"),
            family: Family::Vodka,
            mods: None,
        };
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

    #[test]
    #[ignore]
    fn real_archives_map_to_the_right_places() {
        let dir = PathBuf::from(std::env::var("DVR_PROBE").unwrap());
        let larp = Port {
            exe: PathBuf::from("C:/Larp/bin/larp.exe"),
            family: Family::Larp,
            mods: None,
        };
        let vodka = Port {
            exe: PathBuf::from("C:/Vodka/vodka.exe"),
            family: Family::Vodka,
            mods: None,
        };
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
}
