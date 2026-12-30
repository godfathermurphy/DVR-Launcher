use std::collections::HashSet;
use std::path::{Path, PathBuf};

const FRESH: &str = "app.new";
const OLD: &str = "app.old";
const PLAYER_FOLDERS: &[&str] = &[
    "data",
    "saves",
    "cache",
    "crashes",
    "mods",
    "mfg",
    "profiles",
    "plugins",
    "scripts",
    "reshade-shaders",
];
const PROGRAM_FOLDER: &str = "bin";
const PARKED: &[&str] = &["off", "disabled"];
const VISE: &[&str] = &["vise_core.dll", "xinput1_4.dll", "vicehook.dll"];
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
    let mut parts = rel
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned());
    let first = parts.next();
    let place = match first {
        Some(first) if first.eq_ignore_ascii_case(PROGRAM_FOLDER) => parts.next(),
        first => first,
    };
    place.is_some_and(|place| {
        PLAYER_FOLDERS
            .iter()
            .any(|folder| place.eq_ignore_ascii_case(folder))
    })
}

fn turned_on(path: &Path) -> PathBuf {
    let parked = path
        .extension()
        .is_some_and(|e| PARKED.iter().any(|p| e.eq_ignore_ascii_case(p)));
    if parked {
        path.with_extension("")
    } else {
        path.to_path_buf()
    }
}

fn shipped(list: &Path) -> Option<HashSet<String>> {
    let text = std::fs::read_to_string(list).ok()?;
    let files: Vec<String> = serde_json::from_str(&text).ok()?;
    Some(files.iter().map(|file| key(Path::new(file))).collect())
}

fn added_by_hand(old: &Path, rel: &Path, shipped: Option<&HashSet<String>>) -> bool {
    let rel = turned_on(rel);
    let code = rel
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("dll") || e.eq_ignore_ascii_case("asi"));
    if !code {
        return false;
    }
    if let Some(shipped) = shipped {
        return !shipped.contains(&key(&rel));
    }
    let beside = old.join(&rel).with_file_name(VISE[0]);
    beside.is_file()
        && rel
            .file_name()
            .is_some_and(|name| VISE.iter().any(|v| name.eq_ignore_ascii_case(v)))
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
    crate::native_engine::leave_the_old_one_behind(old);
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
    let shipped = shipped(&old.with_file_name(OLD_SHIPPED));
    let by_hand: HashSet<PathBuf> = files
        .iter()
        .filter(|rel| added_by_hand(old, rel, shipped.as_ref()))
        .cloned()
        .collect();
    for rel in files {
        let from = old.join(&rel);
        let to = app.join(&rel);
        let setting = is_setting(&rel);
        let of_a_mod = mods.contains(&key(&turned_on(&to)));
        let keep = setting
            || ((in_player_folder(&rel)
                || is_json(&rel)
                || of_a_mod
                || by_hand.contains(&rel)
                || crate::native_engine::made_beside_the_port(&rel))
                && !to.exists());
        if !keep {
            if of_a_mod {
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
    if !fresh.is_dir() {
        return Err(SwapError::Failed(format!(
            "could not put the new build in place: {} is not there",
            fresh.display()
        )));
    }
    if app.exists() {
        if old.exists() {
            std::fs::remove_dir_all(&old).map_err(|error| {
                SwapError::Failed(format!(
                    "{} is left from an earlier update and could not be removed: {error}",
                    old.display()
                ))
            })?;
        }
        std::fs::rename(app, &old).map_err(SwapError::Busy)?;
    }
    if let Err(error) = std::fs::rename(&fresh, app) {
        if old.exists() {
            let _ = rename_patiently(&old, app);
        }
        return Err(SwapError::Busy(error));
    }
    let list = app.with_file_name(OLD_SHIPPED);
    if old.exists() && std::fs::rename(app.with_file_name(SHIPPED), &list).is_err() {
        let _ = std::fs::remove_file(&list);
    }
    Ok(())
}

const WAITS: &[u64] = if cfg!(test) {
    &[20, 40]
} else {
    &[400, 800, 1600, 3200]
};

pub(crate) fn rename_patiently(from: &Path, to: &Path) -> std::io::Result<()> {
    for wait in WAITS {
        match std::fs::rename(from, to) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                std::thread::sleep(std::time::Duration::from_millis(*wait));
            }
            done => return done,
        }
    }
    std::fs::rename(from, to)
}

const SHIPPED: &str = "app-files.json";
const OLD_SHIPPED: &str = "app.old-files.json";
const NEEDED: &[&str] = &["exe", "dll", "dxil"];

pub(crate) fn remember_files(app: &Path) {
    let mut files = Vec::new();
    files_under(app, app, &mut files);
    let needed: Vec<String> = files
        .iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|e| NEEDED.iter().any(|n| e.eq_ignore_ascii_case(n)))
        })
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .collect();
    if let Ok(text) = serde_json::to_string(&needed) {
        let _ = std::fs::write(app.with_file_name(SHIPPED), text);
    }
}

pub(crate) fn missing_files(app: &Path) -> Vec<String> {
    let listed: Vec<String> = std::fs::read_to_string(app.with_file_name(SHIPPED))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    listed
        .into_iter()
        .filter(|file| !app.join(file).is_file())
        .collect()
}

pub(crate) fn swap_patiently(app: &Path) -> Result<(), SwapError> {
    for wait in WAITS {
        match swap(app) {
            Err(SwapError::Busy(_)) => std::thread::sleep(std::time::Duration::from_millis(*wait)),
            done => return done,
        }
    }
    swap(app)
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

    #[test]
    fn a_file_taken_after_the_install_is_named() {
        let root = std::env::temp_dir().join(format!("dvr-shipped-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let app = root.join("app");
        std::fs::create_dir_all(app.join("shader-replace")).unwrap();
        for name in ["vodka.exe", "shader-replace/a.dxil", "README.md"] {
            std::fs::write(app.join(name), b"x").unwrap();
        }
        assert!(missing_files(&app).is_empty());
        remember_files(&app);
        assert!(missing_files(&app).is_empty());
        std::fs::remove_file(app.join("README.md")).unwrap();
        std::fs::remove_file(app.join("vodka.exe")).unwrap();
        std::fs::remove_file(app.join("shader-replace/a.dxil")).unwrap();
        let mut gone = missing_files(&app);
        gone.sort();
        assert_eq!(gone, ["shader-replace/a.dxil", "vodka.exe"]);
        std::fs::remove_dir_all(root).unwrap();
    }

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
    fn what_a_native_engine_made_beside_the_port_stays_and_its_old_programs_go() {
        let root = temp("native");
        let app = root.join("app");
        let old = old_dir(&app);
        for (file, text) in [
            ("tequila.exe", "old program"),
            ("native/render.pack", "made from the game"),
            ("native/render.pack.from", "for this card"),
            ("native/prepared.txt", "done"),
            ("native/tequila.exe", "the game's program"),
            ("scripts/native/leonida-native.exe", "old engine"),
            ("scripts/native/pipeline-recipes.bin", "old list"),
            ("scripts/mine.luau", "a player's"),
        ] {
            put(&old.join(file), text);
        }
        put(&app.join("tequila.exe"), "new program");
        put(&app.join("native").join("leonida-native.exe"), "new engine");
        assert_eq!(carry(&old, &app, &HashSet::new(), &|_| {}), 0);
        assert_eq!(read(&app.join("native/render.pack")), "made from the game");
        assert_eq!(read(&app.join("native/render.pack.from")), "for this card");
        assert_eq!(read(&app.join("native/prepared.txt")), "done");
        assert!(!app.join("native/tequila.exe").exists());
        assert!(!app.join("scripts/native").exists());
        assert_eq!(read(&app.join("scripts/mine.luau")), "a player's");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn mods_put_there_by_hand_survive_a_version_change() {
        for listed in [true, false] {
            let root = temp(&format!("by-hand-{listed}"));
            let app = root.join("app");
            put(&app.join("vodka.exe"), "old program");
            put(&app.join("runtime.dll"), "old runtime");
            put(&app.join("dropped.dll"), "only in the old build");
            if listed {
                remember_files(&app);
            }
            for name in [
                "vise_core.dll",
                "xinput1_4.dll.off",
                "ViceHook.dll",
                "plugins/vise-menu.asi",
                "plugins/.disabled/hello.asi",
                "scripts/lib/shop.luau",
                "bin/plugins/other.asi",
                "reshade-shaders/Shaders/a.fx",
            ] {
                put(&app.join(name), name);
            }
            put(&fresh_dir(&app).join("vodka.exe"), "new program");
            put(&fresh_dir(&app).join("runtime.dll"), "new runtime");
            swap(&app).unwrap();
            remember_files(&app);
            assert_eq!(carry(&old_dir(&app), &app, &HashSet::new(), &|_| {}), 0);
            for name in [
                "vise_core.dll",
                "xinput1_4.dll.off",
                "ViceHook.dll",
                "plugins/vise-menu.asi",
                "plugins/.disabled/hello.asi",
                "scripts/lib/shop.luau",
                "bin/plugins/other.asi",
                "reshade-shaders/Shaders/a.fx",
            ] {
                assert_eq!(read(&app.join(name)), name, "{listed}");
            }
            assert_eq!(read(&app.join("vodka.exe")), "new program");
            assert_eq!(read(&app.join("runtime.dll")), "new runtime");
            assert!(!app.join("dropped.dll").exists());
            assert!(missing_files(&app).is_empty());
            std::fs::remove_dir_all(old_dir(&app)).unwrap();
            put(&fresh_dir(&app).join("vodka.exe"), "newer program");
            swap(&app).unwrap();
            remember_files(&app);
            carry(&old_dir(&app), &app, &HashSet::new(), &|_| {});
            assert_eq!(read(&app.join("ViceHook.dll")), "ViceHook.dll");
            assert!(!app.join("runtime.dll").exists());
            std::fs::remove_dir_all(root).unwrap();
        }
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
    fn a_new_build_that_is_held_is_tried_again_and_never_costs_the_old_one() {
        let root = temp("held");
        let app = root.join("app");
        put(&fresh_dir(&app).join("game.exe"), "new program");
        put(&old_dir(&app).join("game.exe"), "old program");
        swap(&app).unwrap();
        assert_eq!(read(&app.join("game.exe")), "new program");
        assert_eq!(read(&old_dir(&app).join("game.exe")), "old program");

        #[cfg(windows)]
        {
            put(&fresh_dir(&app).join("game.exe"), "newer program");
            let held = std::fs::File::open(fresh_dir(&app).join("game.exe")).unwrap();
            assert!(matches!(swap(&app), Err(SwapError::Busy(_))));
            assert_eq!(read(&app.join("game.exe")), "new program");
            drop(held);
            swap_patiently(&app).unwrap();
            assert_eq!(read(&app.join("game.exe")), "newer program");
        }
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
