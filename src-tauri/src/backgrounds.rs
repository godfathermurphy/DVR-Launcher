use std::path::{Path, PathBuf};

const SHOWN: usize = 24;

pub fn folder() -> PathBuf {
    crate::brand::local_base()
        .join(crate::brand::FOLDER)
        .join("backgrounds")
}

pub fn pictures() -> Vec<PathBuf> {
    let mut files = in_folder(&folder());
    files.truncate(SHOWN);
    files
}

fn in_folder(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.retain(|f| {
        let e = f
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        e == "jpg" || e == "jpeg" || e == "png" || e == "webp"
    });
    files.sort();
    files
}

pub(crate) fn bring_over(local: &Path, to: &Path) -> (usize, Vec<String>) {
    let mut count = 0;
    let mut from: Vec<String> = Vec::new();
    for (name, old) in crate::brand::PREDECESSORS {
        let mut here = 0;
        for file in in_folder(&local.join(old).join("backgrounds")) {
            if count + here >= SHOWN {
                break;
            }
            let Some(file_name) = file.file_name() else {
                continue;
            };
            let target = to.join(file_name);
            let brought = if target.exists() {
                let size = |path: &Path| std::fs::metadata(path).ok().map(|m| m.len());
                size(&target) == size(&file)
            } else {
                copy_picture(&file, &target)
            };
            if brought {
                here += 1;
            }
        }
        if here > 0 {
            count += here;
            if !from.iter().any(|known| known == name) {
                from.push((*name).to_owned());
            }
        }
    }
    (count, from)
}

fn copy_picture(file: &Path, target: &Path) -> bool {
    let (Some(folder), Some(name)) = (target.parent(), target.file_name()) else {
        return false;
    };
    let partial = folder.join(format!("{}.part", name.to_string_lossy()));
    let copied = std::fs::create_dir_all(folder)
        .and_then(|_| std::fs::copy(file, &partial))
        .and_then(|_| std::fs::rename(&partial, target));
    if copied.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    copied.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_of_the_earlier_launchers_are_copied_once_and_never_over_the_players_own() {
        let root = std::env::temp_dir().join(format!("dvr-backgrounds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let local = root.join("local");
        let to = root.join("dvr").join("backgrounds");
        let old = |folder: &str, name: &str, bytes: &[u8]| {
            let dir = local.join(folder).join("backgrounds");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(name), bytes).unwrap();
        };
        old("VILauncher", "city.jpg", b"jpeg");
        old("VILauncher", "notes.txt", b"text");
        old("VI Launcher", "beach.PNG", b"png");
        old("Mandyhub", "city.jpg", b"another city");
        old("Mandyhub", "night.webp", b"webp");
        old("Mandyhub", "mine.png", b"theirs");
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("mine.png"), b"the player's own").unwrap();
        let from = vec!["VILauncher".to_owned(), "Mandyhub".to_owned()];
        for _ in 0..2 {
            assert_eq!(bring_over(&local, &to), (3, from.clone()));
            let mut names: Vec<String> = std::fs::read_dir(&to)
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            assert_eq!(names, ["beach.PNG", "city.jpg", "mine.png", "night.webp"]);
        }
        assert_eq!(std::fs::read(to.join("city.jpg")).unwrap(), b"jpeg");
        assert_eq!(
            std::fs::read(to.join("mine.png")).unwrap(),
            b"the player's own"
        );
        assert!(local.join("Mandyhub/backgrounds/night.webp").is_file());
        assert_eq!(bring_over(&root.join("nowhere"), &to), (0, Vec::new()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
