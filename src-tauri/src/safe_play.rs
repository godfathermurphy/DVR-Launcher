use crate::dvr_mod_engine::{move_file, parked_path, prune};
use crate::dvr_mod_install::{manifests, store, Port};
use crate::dvr_mod_recipes::Dest;
use std::fs;
use std::path::{Path, PathBuf};

type Moved = Vec<(PathBuf, PathBuf)>;

fn list_path(port: &Port) -> PathBuf {
    store().join(port.key()).join("paused.list")
}

fn files_in(dir: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
}

pub(crate) fn running_code(port: &Port) -> Moved {
    let mut files: Vec<PathBuf> = manifests(&port.key())
        .into_iter()
        .filter(|mod_| !mod_.off)
        .flat_map(|mod_| mod_.files)
        .collect();
    for dir in port.mods_dirs() {
        files.extend(files_in(&dir));
        files.extend(files_in(&dir.join("scripts")).map(|script| script.join("main.lua")));
    }
    if let Some(vise) = port.dir(Dest::Vise) {
        files.extend(files_in(&vise.join("plugins")));
        files.extend(files_in(&vise.join("scripts")));
        if vise.join("vise_core.dll").is_file() {
            files.push(vise.join("xinput1_4.dll"));
        }
    }
    if let Some(viper) = port.dir(Dest::Viper) {
        files.extend(files_in(&viper.join("mods")));
    }
    files.retain(|file| file.is_file());
    files.sort();
    files.dedup();
    files
        .into_iter()
        .filter_map(|file| parked_path(port, &file).map(|to| (file, free(to))))
        .collect()
}

fn free(to: PathBuf) -> PathBuf {
    let mut name = to.clone().into_os_string();
    let mut path = to;
    while path.exists() {
        name.push(".dvr");
        path = PathBuf::from(&name);
    }
    path
}

pub(crate) fn pause(port: &Port) -> Result<usize, String> {
    resume(port)?;
    let moves = running_code(port);
    if moves.is_empty() {
        return Ok(0);
    }
    let list = list_path(port);
    if let Some(parent) = list.parent() {
        fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let text = serde_json::to_string(&moves).map_err(|error| error.to_string())?;
    fs::write(&list, text).map_err(|error| error.to_string())?;
    for (live, to) in &moves {
        if let Err(error) = move_file(live, to) {
            resume(port)?;
            return Err(error);
        }
    }
    Ok(moves.len())
}

pub(crate) fn resume(port: &Port) -> Result<usize, String> {
    let list = list_path(port);
    let Ok(text) = fs::read_to_string(&list) else {
        return Ok(0);
    };
    let moves: Moved = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    let mut back = 0;
    let mut left = Moved::new();
    let mut failed = None;
    for (live, to) in moves {
        if !to.is_file() || live.exists() {
            continue;
        }
        match move_file(&to, &live) {
            Ok(()) => {
                prune(&to);
                back += 1;
            }
            Err(error) => {
                failed = Some(error);
                left.push((live, to));
            }
        }
    }
    if let Some(error) = failed {
        let text = serde_json::to_string(&left).map_err(|error| error.to_string())?;
        fs::write(&list, text).map_err(|error| error.to_string())?;
        return Err(error);
    }
    fs::remove_file(&list).map_err(|error| error.to_string())?;
    Ok(back)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(name: &str) -> (PathBuf, Port) {
        let root = std::env::temp_dir().join(format!("dvr-safe-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (file, text) in [
            ("vodka.exe", "exe"),
            ("mods/menu.asi", "menu"),
            ("mods/speed.dll", "speed"),
            ("mods/old.dll.disabled", "old"),
            ("mods/readme.txt", "read"),
            ("mods/scripts/taxi/main.lua", "taxi"),
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let port = Port::from_program(root.join("vodka.exe")).unwrap();
        let _ = fs::remove_file(list_path(&port));
        (root, port)
    }

    fn tree(dir: &Path) -> Vec<String> {
        let mut out: Vec<String> = files_in(dir)
            .flat_map(|path| {
                if path.is_dir() {
                    tree(&path)
                } else {
                    vec![format!(
                        "{}={}",
                        path.display(),
                        fs::read_to_string(&path).unwrap()
                    )]
                }
            })
            .collect();
        out.sort();
        out
    }

    #[test]
    fn mods_stop_for_one_session_and_come_back_as_they_were() {
        let (root, port) = port("once");
        let before = tree(&root);
        assert_eq!(pause(&port).unwrap(), 3);
        assert!(!root.join("mods/menu.asi").exists());
        assert!(!root.join("mods/speed.dll").exists());
        assert!(!root.join("mods/scripts/taxi/main.lua").exists());
        assert!(root.join("mods/readme.txt").exists());
        assert!(running_code(&port).is_empty());
        assert_eq!(resume(&port).unwrap(), 3);
        assert_eq!(tree(&root), before);
        assert_eq!(resume(&port).unwrap(), 0);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_session_cut_short_gives_the_mods_back_before_the_next_one() {
        let (root, port) = port("cut");
        let before = tree(&root);
        pause(&port).unwrap();
        pause(&port).unwrap();
        assert_eq!(resume(&port).unwrap(), 3);
        assert_eq!(tree(&root), before);
        pause(&port).unwrap();
        fs::write(root.join("mods/speed.dll"), "newer").unwrap();
        assert_eq!(pause(&port).unwrap(), 3);
        assert!(running_code(&port).is_empty());
        assert_eq!(resume(&port).unwrap(), 3);
        let read = |file: &str| fs::read_to_string(root.join(file)).unwrap();
        assert_eq!(read("mods/speed.dll"), "newer");
        assert_eq!(read("mods/speed.dll.disabled"), "speed");
        assert_eq!(read("mods/menu.asi"), "menu");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_mod_loader_put_there_by_hand_stops_too() {
        let (root, port) = port("loader");
        let loader = root.join("xinput1_4.dll");
        fs::write(&loader, "loader").unwrap();
        assert_eq!(pause(&port).unwrap(), 3);
        assert!(loader.exists());
        resume(&port).unwrap();
        fs::write(root.join("vise_core.dll"), "core").unwrap();
        let before = tree(&root);
        assert_eq!(pause(&port).unwrap(), 4);
        assert!(!loader.exists());
        assert_eq!(resume(&port).unwrap(), 4);
        assert_eq!(tree(&root), before);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_port_without_mods_has_nothing_to_stop() {
        let (root, port) = port("none");
        fs::remove_dir_all(root.join("mods")).unwrap();
        assert_eq!(pause(&port).unwrap(), 0);
        assert!(!list_path(&port).exists());
        fs::remove_dir_all(root).unwrap();
    }
}
