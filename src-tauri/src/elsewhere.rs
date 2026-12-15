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
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Loose {
    pub launcher: String,
    pub program: PathBuf,
    pub data: Option<PathBuf>,
    pub cache: Option<PathBuf>,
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
}

pub(crate) const AMERICAS: &str = "Americas Launcher";

struct Slot {
    folder_key: &'static str,
    default_folder: &'static str,
    tag_key: &'static str,
    repo: &'static str,
    name: &'static str,
}

const AMERICAS_SLOTS: &[Slot] = &[
    Slot {
        folder_key: "CnfCommunityFolder",
        default_folder: "CNF-Larp-Community",
        tag_key: "CnfCommunityTag",
        repo: "larpcity/larp",
        name: "LarpCity",
    },
    Slot {
        folder_key: "CnfFolder",
        default_folder: "CNF-Larp",
        tag_key: "CnfTag",
        repo: "https://git.gtahub.st/recklessfish/CNF-Larp",
        name: "CNF",
    },
    Slot {
        folder_key: "CnfAmdFolder",
        default_folder: "CNF-Larp-AMD",
        tag_key: "CnfAmdTag",
        repo: "iceboerg00/larp-amd",
        name: "Larp AMD",
    },
    Slot {
        folder_key: "VodkaRoot",
        default_folder: "",
        tag_key: "",
        repo: "skuza-oss/vodka",
        name: "Vodka",
    },
    Slot {
        folder_key: "ReVIctoryFolder",
        default_folder: "",
        tag_key: "ReVIctoryTag",
        repo: "ReTerryDavis/ReVIctory",
        name: "ReVIctory",
    },
    Slot {
        folder_key: "MiniXsFolder",
        default_folder: "",
        tag_key: "",
        repo: "Androtim/MiniXS",
        name: "MiniXS",
    },
    Slot {
        folder_key: "NvidiaFolder",
        default_folder: "",
        tag_key: "",
        repo: "https://git.gtahub.st/TrustNo1/Darner",
        name: "Darner",
    },
    Slot {
        folder_key: "FoxHoundFolder",
        default_folder: "AmericasLauncher/foxhound",
        tag_key: "FoxHoundTag",
        repo: "readmet3xt-lab/foxhound",
        name: "FoxHound",
    },
];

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

fn push_game(out: &mut Vec<(String, PathBuf)>, from: &str, dir: PathBuf) {
    if game_dir_ok(&dir) && !out.iter().any(|(_, d)| d == &dir) {
        out.push((from.to_owned(), dir));
    }
}

pub(crate) fn americas(config: &serde_json::Value, local: &Path, scan: &mut Scan) {
    let text = |key: &str| {
        config[key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    if let Some(dir) = text("GameFolder") {
        push_game(&mut scan.game_dirs, AMERICAS, PathBuf::from(dir));
    }
    if let Some(exe) = text("GameExe") {
        if let Some(dir) = Path::new(&exe).parent() {
            push_game(&mut scan.game_dirs, AMERICAS, dir.to_path_buf());
        }
    }
    for slot in AMERICAS_SLOTS {
        let folder = match text(slot.folder_key) {
            Some(dir) => PathBuf::from(dir),
            None if !slot.default_folder.is_empty() => local.join(slot.default_folder),
            None => continue,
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
        scan.kit_roots.push(folder.clone());
        scan.spots.push(Spot {
            launcher: AMERICAS.to_owned(),
            repo: slot.repo.to_owned(),
            label: note.unwrap_or_else(|| slot.name.to_owned()),
            folder: folder.display().to_string(),
            program: program.display().to_string(),
            version,
            data: None,
            cache: None,
        });
    }
    americas_sources(config, local, scan);
}

fn americas_sources(config: &serde_json::Value, local: &Path, scan: &mut Scan) {
    let text = |key: &str| {
        config[key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
    };
    let root = text("CustomRunnersDir").unwrap_or_else(|| local.join("AmericasLauncher"));
    let vodka_root = text("VodkaRoot").unwrap_or_else(|| local.join("larp"));
    let Ok(entries) = std::fs::read_dir(root.join("sources")) else {
        return;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let id = entry.file_name().to_string_lossy().to_lowercase();
        let marker = read_text(&dir.join(".al-exe.txt")).map(|rel| dir.join(rel));
        let program = marker
            .filter(|p| p.is_file())
            .or_else(|| crate::find_builds::find_program(&dir, &id));
        let Some(program) = program else {
            continue;
        };
        let vodka = id == "vodka";
        scan.loose.push(Loose {
            launcher: AMERICAS.to_owned(),
            program,
            data: vodka.then(|| vodka_root.join("data")),
            cache: vodka.then(|| vodka_root.join("cache")),
        });
    }
}

const PROGRAMS: &[&str] = &[
    "larp.exe",
    "vodka.exe",
    "victory.exe",
    "foxhound.exe",
    "revictory.exe",
    "oceandrive.exe",
    "darner.exe",
    "vesper.exe",
    "valhalla.exe",
    "minixs.exe",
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

const MAX_FOLDERS: usize = 60_000;

struct Walk {
    seen: usize,
    found: Vec<PathBuf>,
    started: std::time::Instant,
}

impl Walk {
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
                }
            } else if kind.is_dir() && depth > 0 && !SKIP.contains(&name.as_str()) {
                self.go(&entry.path(), depth - 1);
            }
        }
    }
}

pub(crate) fn search(roots: &[(PathBuf, usize)]) -> Vec<PathBuf> {
    let mut walk = Walk {
        seen: 0,
        found: Vec::new(),
        started: std::time::Instant::now(),
    };
    let mut done: Vec<PathBuf> = Vec::new();
    for (root, depth) in roots {
        if done.contains(root) || !root.is_dir() {
            continue;
        }
        done.push(root.clone());
        walk.go(root, *depth);
    }
    walk.found.sort();
    walk.found.dedup();
    walk.found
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

pub(crate) fn port_root(program: &Path) -> PathBuf {
    let dir = program.parent().unwrap_or(program).to_path_buf();
    let named = |p: &Path, n: &str| {
        p.file_name()
            .is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(n))
    };
    if named(&dir, "bin") {
        return dir.parent().map(Path::to_path_buf).unwrap_or(dir);
    }
    if named(&dir, "release") || named(&dir, "debug") {
        if let Some(target) = dir.parent().filter(|t| named(t, "target")) {
            return target.parent().map(Path::to_path_buf).unwrap_or(dir);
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
    if let Some(config) = read_text(&local.join("AmericasLauncher").join("config.json"))
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    {
        americas(&config, &local, &mut out);
    }
    predecessors(&mut out);
    for extra in ["victory", "VILauncher", "Mandyhub", "VI Launcher"] {
        let dir = local.join(extra);
        if dir.is_dir() {
            out.kit_roots.push(dir);
        }
    }
    let games: Vec<PathBuf> = out.game_dirs.iter().map(|(_, d)| d.clone()).collect();
    let known: Vec<PathBuf> = out
        .spots
        .iter()
        .map(|s| PathBuf::from(&s.program))
        .chain(out.loose.iter().map(|l| l.program.clone()))
        .collect();
    let vodka_data = local.join("larp").join("data");
    for program in search(&search_roots(&local, roaming.as_deref(), &games)) {
        if known.contains(&program) || in_workspace(&program, &out.workspaces) {
            continue;
        }
        let root = port_root(&program);
        let own_data = crate::launcher::found_data_dir(program.parent().unwrap_or(&root));
        let vodka = program
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("vodka.exe"));
        let data = (vodka && !own_data.is_dir() && vodka_data.is_dir()).then(|| vodka_data.clone());
        out.loose.push(Loose {
            launcher: String::new(),
            program,
            cache: data
                .as_ref()
                .and_then(|d| d.parent())
                .map(|r| r.join("cache")),
            data,
        });
    }
    out.kit_roots.extend(games);
    out
}

pub(crate) fn identify<'a>(
    program: &Path,
    list: &'a [crate::find_builds::Candidate<'a>],
) -> Option<&'a crate::find_builds::Candidate<'a>> {
    use crate::find_builds::{match_name, match_remote, normalize_remote, origin_remote};
    for dir in program.ancestors().skip(1).take(6) {
        if dir.join(".git").exists() {
            if let Some(found) = origin_remote(dir).and_then(|r| match_remote(&r, list)) {
                return Some(found);
            }
        }
    }
    let root = port_root(program);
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
    let by_text = list
        .iter()
        .filter_map(|c| {
            let full = normalize_remote(c.repo)?.to_lowercase();
            let path = full
                .split_once('/')
                .map_or(full.as_str(), |(_, p)| p)
                .to_owned();
            (path.contains('/') && path.len() > 5)
                .then(|| text.find(&path).map(|at| (at, c)))
                .flatten()
        })
        .min_by_key(|(at, _)| *at)
        .map(|(_, c)| c);
    if by_text.is_some() {
        return by_text;
    }
    if let Some(found) = root
        .file_name()
        .and_then(|n| match_name(&n.to_string_lossy(), list))
    {
        return Some(found);
    }
    let stem = program.file_stem()?.to_string_lossy().to_lowercase();
    if matches!(stem.as_str(), "larp" | "victory") {
        return None;
    }
    match_name(&stem, list)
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
            let mut walk = Walk {
                seen: 0,
                found: Vec::new(),
                started: std::time::Instant::now(),
            };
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
        americas(&config, &root, &mut scan);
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
        americas(&config, &root, &mut scan);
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
        americas(&serde_json::json!({}), &local, &mut scan);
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
        let found = search(&[(root.clone(), 4)]);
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
