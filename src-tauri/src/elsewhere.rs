use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Spot {
    pub launcher: String,
    pub repo: String,
    pub label: String,
    pub folder: String,
    pub program: String,
    pub version: Option<String>,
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
        folder_key: "FoxHoundFolder",
        default_folder: "",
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
        });
    }
}

fn vilauncher_like(name: &str, settings: &Path, scan: &mut Scan) {
    let Some(text) = std::fs::read_to_string(settings).ok() else {
        return;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
        return;
    };
    for key in ["game_dir", "gameDir", "game_folder"] {
        if let Some(dir) = v[key].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            push_game(&mut scan.game_dirs, name, PathBuf::from(dir));
        }
    }
    if let Some(dir) = v["install_dir"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        scan.workspaces.push((name.to_owned(), PathBuf::from(dir)));
    }
}

pub(crate) fn scan() -> Scan {
    let mut out = Scan::default();
    if !cfg!(windows) {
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
    if let Some(roaming) = roaming.as_deref() {
        vilauncher_like(
            "VILauncher",
            &roaming.join("VILauncher").join("settings.json"),
            &mut out,
        );
        vilauncher_like(
            "Mandyhub",
            &roaming.join("Mandyhub").join("settings.json"),
            &mut out,
        );
    }
    for (name, folder) in [
        ("VILauncher", "VI Launcher"),
        ("VILauncher", "VILauncher"),
        ("Mandyhub", "Mandyhub"),
    ] {
        let dir = local.join(folder);
        if dir.join("repos").is_dir() {
            out.workspaces.push((name.to_owned(), dir));
        }
    }
    for extra in ["victory", "VILauncher", "Mandyhub", "VI Launcher"] {
        let dir = local.join(extra);
        if dir.is_dir() {
            out.kit_roots.push(dir);
        }
    }
    let games: Vec<PathBuf> = out.game_dirs.iter().map(|(_, d)| d.clone()).collect();
    out.kit_roots.extend(games);
    out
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
        println!("kit roots {}", scan.kit_roots.len());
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
}
