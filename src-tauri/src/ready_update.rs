use std::collections::HashSet;
use std::path::{Path, PathBuf};

const FRESH: &str = "app.new";
const OLD: &str = "app.old";
const PLAYER_FOLDERS: &[&str] = &[
    "data", "saves", "cache", "crashes", "mods", "mfg", "profiles",
];
const SETTINGS: &[&str] = &["ini", "cfg"];

#[derive(Debug)]
pub(crate) enum SwapError {
    Busy(std::io::Error),
    Failed(String),
}

pub(crate) fn fresh_dir(app: &Path) -> PathBuf {
    app.with_file_name(FRESH)
}

pub(crate) fn old_dir(app: &Path) -> PathBuf {
    app.with_file_name(OLD)
}

fn key(path: &Path) -> String {
    path.to_string_lossy()
        .replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}

pub(crate) fn mod_files(store: &Path) -> HashSet<String> {
    let mut out = HashSet::new();
    let Ok(ports) = std::fs::read_dir(store) else {
        return out;
    };
    for port in ports.flatten() {
        let Ok(manifests) = std::fs::read_dir(port.path()) else {
            continue;
        };
        for manifest in manifests.flatten() {
            let path = manifest.path();
            if !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            for file in value["files"].as_array().into_iter().flatten() {
                if let Some(file) = file.as_str() {
                    out.insert(key(Path::new(file)));
                }
            }
        }
    }
    out
}

fn is_setting(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SETTINGS.iter().any(|s| e.eq_ignore_ascii_case(s)))
}

fn is_json(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("json"))
}

fn in_player_folder(rel: &Path) -> bool {
    rel.components().next().is_some_and(|first| {
        let first = first.as_os_str().to_string_lossy();
        PLAYER_FOLDERS
            .iter()
            .any(|folder| first.eq_ignore_ascii_case(folder))
    })
}

fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    std::fs::copy(from, to)?;
    std::fs::remove_file(from)
}

fn files_under(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            files_under(root, &path, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            out.push(rel.to_path_buf());
        }
    }
}

pub(crate) fn carry(old: &Path, app: &Path, mods: &HashSet<String>, log: &dyn Fn(String)) -> usize {
    let mut left = 0;
    if let Ok(entries) = std::fs::read_dir(old) {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let whole = entry.file_type().is_ok_and(|t| t.is_dir())
                && in_player_folder(Path::new(&name))
                && !app.join(&name).exists();
            if whole {
                if let Err(error) = std::fs::rename(entry.path(), app.join(&name)) {
                    log(format!(
                        "Could not move {} into the new build: {error}",
                        entry.path().display()
                    ));
                }
            }
        }
    }
    let mut files = Vec::new();
    files_under(old, old, &mut files);
    for rel in files {
        let from = old.join(&rel);
        let to = app.join(&rel);
        let setting = is_setting(&rel);
        let keep = setting
            || ((in_player_folder(&rel) || is_json(&rel) || mods.contains(&key(&to)))
                && !to.exists());
        if !keep {
            if mods.contains(&key(&to)) {
                log(format!(
                    "The new build ships its own {}, so the mod's copy was not put back.",
                    rel.display()
                ));
            }
            continue;
        }
        if let Err(error) = move_file(&from, &to) {
            left += 1;
            log(format!(
                "Could not carry {} into the new build: {error}",
                rel.display()
            ));
        }
    }
    left
}

pub(crate) fn swap(app: &Path) -> Result<(), SwapError> {
    let fresh = fresh_dir(app);
    let old = old_dir(app);
    if old.exists() {
        std::fs::remove_dir_all(&old).map_err(|error| {
            SwapError::Failed(format!(
                "{} is left from an earlier update and could not be removed: {error}",
                old.display()
            ))
        })?;
    }
    if app.exists() {
        std::fs::rename(app, &old).map_err(SwapError::Busy)?;
    }
    if let Err(error) = std::fs::rename(&fresh, app) {
        if old.exists() {
            let _ = std::fs::rename(&old, app);
        }
        return Err(SwapError::Failed(format!(
            "could not put the new build in place: {error}"
        )));
    }
    Ok(())
}

pub(crate) fn tidy(app: &Path, mods: &HashSet<String>, log: &dyn Fn(String)) {
    let fresh = fresh_dir(app);
    if fresh.exists() {
        match std::fs::remove_dir_all(&fresh) {
            Ok(()) => log(format!(
                "Removed {}, an unfinished unpack from an earlier update.",
                fresh.display()
            )),
            Err(error) => log(format!("Could not remove {}: {error}", fresh.display())),
        }
    }
    let old = old_dir(app);
    if !old.is_dir() {
        return;
    }
    if !app.exists() {
        if std::fs::rename(&old, app).is_ok() {
            log(format!(
                "Put the previous build back from {}, left by an update that stopped halfway.",
                old.display()
            ));
        }
        return;
    }
    if carry(&old, app, mods, log) == 0 {
        if let Err(error) = std::fs::remove_dir_all(&old) {
            log(format!("Could not remove {}: {error}", old.display()));
        }
    }
}

pub(crate) fn clear_downloads(dir: &Path, keep: Option<&Path>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_msi = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("msi"));
        if keep.is_some_and(|k| k == path) || is_msi {
            continue;
        }
        if entry.file_type().is_ok_and(|t| t.is_file()) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dvr-ready-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }

    #[test]
    fn an_update_keeps_the_players_settings_saves_and_mods_and_takes_the_new_program() {
        let root = temp("carry");
        let app = root.join("app");
        let old = old_dir(&app);
        put(&old.join("game.exe"), "old program");
        put(&old.join("settings.ini"), "player settings");
        put(&old.join("bindings.cfg"), "player keys");
        put(&old.join("readme.txt"), "old readme");
        put(&old.join("data").join("slot1.sav"), "story");
        put(&old.join("mods").join("mine.asi"), "player mod");
        put(&old.join("mods").join("bundled.asi"), "old bundled");
        put(&old.join("mfg").join("MFGUnlocker.dll"), "dvr mod");
        put(&old.join("vise.json"), "mod settings");
        put(&old.join("xinput1_4.dll"), "dvr mod file");
        put(&app.join("game.exe"), "new program");
        put(&app.join("settings.ini"), "new defaults");
        put(&app.join("mods").join("bundled.asi"), "new bundled");
        let mut mods = HashSet::new();
        mods.insert(key(&app.join("xinput1_4.dll")));
        let left = carry(&old, &app, &mods, &|_| {});
        assert_eq!(left, 0);
        assert_eq!(read(&app.join("game.exe")), "new program");
        assert_eq!(read(&app.join("settings.ini")), "player settings");
        assert_eq!(read(&app.join("bindings.cfg")), "player keys");
        assert_eq!(read(&app.join("data").join("slot1.sav")), "story");
        assert_eq!(read(&app.join("mods").join("mine.asi")), "player mod");
        assert_eq!(read(&app.join("mods").join("bundled.asi")), "new bundled");
        assert_eq!(read(&app.join("mfg").join("MFGUnlocker.dll")), "dvr mod");
        assert_eq!(read(&app.join("vise.json")), "mod settings");
        assert_eq!(read(&app.join("xinput1_4.dll")), "dvr mod file");
        assert!(!app.join("readme.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_new_build_takes_the_place_of_the_old_one_and_a_failed_swap_puts_the_old_one_back() {
        let root = temp("swap");
        let app = root.join("app");
        put(&app.join("game.exe"), "old program");
        put(&fresh_dir(&app).join("game.exe"), "new program");
        swap(&app).unwrap();
        assert_eq!(read(&app.join("game.exe")), "new program");
        assert_eq!(read(&old_dir(&app).join("game.exe")), "old program");
        std::fs::remove_dir_all(old_dir(&app)).unwrap();
        let failed = swap(&app);
        assert!(matches!(failed, Err(SwapError::Failed(_))));
        assert_eq!(read(&app.join("game.exe")), "new program");
        assert!(!old_dir(&app).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn leftovers_of_an_update_that_stopped_halfway_are_finished_or_undone() {
        let root = temp("tidy");
        let app = root.join("app");
        put(&fresh_dir(&app).join("half.dll"), "half");
        put(&old_dir(&app).join("game.exe"), "old program");
        tidy(&app, &HashSet::new(), &|_| {});
        assert!(!fresh_dir(&app).exists());
        assert_eq!(read(&app.join("game.exe")), "old program");
        assert!(!old_dir(&app).exists());
        put(&old_dir(&app).join("saves").join("slot.sav"), "story");
        tidy(&app, &HashSet::new(), &|_| {});
        assert_eq!(read(&app.join("saves").join("slot.sav")), "story");
        assert!(!old_dir(&app).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn dvr_mod_files_are_read_from_every_manifest() {
        let root = temp("manifests");
        put(
            &root.join("larp-abc").join("mfgUnlocker.json"),
            r#"{"id":"mfgUnlocker","files":["C:\\Ports\\app\\mfg\\MFGUnlocker.dll","C:/Ports/app/mfg/mfg.ini"]}"#,
        );
        put(&root.join("larp-abc").join("notes.txt"), "not a manifest");
        put(&root.join("vodka-def").join("broken.json"), "{");
        let files = mod_files(&root);
        assert!(files.contains(&key(Path::new(r"c:\ports\app\mfg\mfgunlocker.dll"))));
        assert!(files.contains(&key(Path::new(r"C:\Ports\app\mfg\mfg.ini"))));
        assert_eq!(files.len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn old_downloads_go_and_only_installers_needed_to_uninstall_stay() {
        let root = temp("downloads");
        put(&root.join("larp-v1.3.0-windows-FULL.zip"), "old");
        put(&root.join("larp-v1.3.1-windows-FULL.zip"), "new");
        put(&root.join("port.msi"), "uninstall");
        clear_downloads(&root, Some(&root.join("larp-v1.3.1-windows-FULL.zip")));
        assert!(!root.join("larp-v1.3.0-windows-FULL.zip").exists());
        assert!(root.join("larp-v1.3.1-windows-FULL.zip").exists());
        assert!(root.join("port.msi").exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
