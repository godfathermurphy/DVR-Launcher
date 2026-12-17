use crate::save_fs;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const SAVE_PATH: &str = "7952987A/saves";
const POINTER: &str = "active-save";

pub fn delete_save(workspace: &Path, shared: Option<&Path>, source: &Path) -> io::Result<PathBuf> {
    let workspace = workspace.canonicalize()?;
    let source = source.canonicalize()?;
    let in_shared = shared
        .and_then(|dir| dir.canonicalize().ok())
        .and_then(|dir| source.strip_prefix(dir).ok().map(Path::to_path_buf))
        .filter(|rel| rel.ends_with(SAVE_PATH))
        .map(|rel| Path::new("shared-saves").join(rel));
    let relative = match &in_shared {
        Some(rel) => rel.as_path(),
        None => source.strip_prefix(&workspace).map_err(|_| {
            io::Error::new(
                ErrorKind::InvalidInput,
                msg_str!("The save is outside DVR Launcher’s workspace."),
            )
        })?,
    };
    let save_folder =
        (in_shared.is_some() || relative.starts_with("data")) && relative.ends_with(SAVE_PATH);
    let checkpoint = relative.parent() == Some(Path::new("checkpoints"))
        && relative
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("Checkpoint - "));
    if !(save_folder || checkpoint) || !source.is_dir() {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("This is not a DVR Launcher save folder."),
        ));
    }
    let deleted = workspace.join("deleted-saves");
    fs::create_dir_all(&deleted)?;
    if deleted.canonicalize()? != deleted {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("The deleted saves folder is redirected."),
        ));
    }
    let id = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let backup = deleted.join(format!("{}-{id}", std::process::id()));
    fs::create_dir(&backup)?;
    let destination = backup.join(relative);
    let kept = fs::create_dir_all(destination.parent().unwrap()).and_then(|()| {
        save_fs::rename_durable(&source, &destination).or_else(|error| {
            if in_shared.is_none() {
                return Err(error);
            }
            save_fs::copy_verified(&source, &destination, &save_fs::every).map(|_| ())
        })
    });
    if let Err(error) = kept {
        let _ = save_fs::remove_retry(&backup);
        return Err(error);
    }
    if save_fs::exists(&source) {
        save_fs::remove_retry(&source)?;
    }
    Ok(destination)
}

#[derive(Clone, PartialEq)]
pub enum LaunchSave {
    Continue,
    Fresh,
    Copy(PathBuf),
    Story(String),
}

pub(crate) struct Story {
    pub(crate) data: PathBuf,
    pub(crate) healed: Option<String>,
}

fn pointed(project: &Path, bytes: &[u8]) -> Option<PathBuf> {
    let id = std::str::from_utf8(bytes).ok()?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let profile = project.join("profiles").join(id);
    profile.is_dir().then_some(profile)
}

fn stories(project: &Path) -> Vec<PathBuf> {
    let mut profiles: Vec<PathBuf> = fs::read_dir(project.join("profiles"))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            !name.is_empty()
                && name.bytes().all(|b| b.is_ascii_digit())
                && entry.file_type().is_ok_and(|kind| kind.is_dir())
        })
        .map(|entry| entry.path())
        .collect();
    profiles.sort();
    let mut all = vec![project.to_path_buf()];
    all.extend(profiles);
    all
}

fn newest_save(data: &Path) -> Option<u64> {
    crate::save_transfer::newest(&crate::save_transfer::slots(&data.join(SAVE_PATH)))
}

pub(crate) fn resolve_story(project: &Path, write: bool) -> Story {
    match fs::read(project.join(POINTER)) {
        Ok(bytes) => {
            if let Some(profile) = pointed(project, &bytes) {
                return Story {
                    data: profile,
                    healed: None,
                };
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            let elsewhere = !contains_files(&project.join(SAVE_PATH))
                && stories(project)
                    .iter()
                    .skip(1)
                    .any(|profile| contains_files(&profile.join(SAVE_PATH)));
            if !elsewhere {
                return Story {
                    data: project.to_path_buf(),
                    healed: None,
                };
            }
        }
        Err(_) => {}
    }
    pick_story(project, write)
}

fn pick_story(project: &Path, write: bool) -> Story {
    let best = stories(project)
        .into_iter()
        .filter(|data| contains_files(&data.join(SAVE_PATH)))
        .max_by_key(|data| newest_save(data));
    let data = best.clone().unwrap_or_else(|| project.to_path_buf());
    if !write {
        return Story { data, healed: None };
    }
    let pointer = project.join(POINTER);
    let written = if data == project {
        save_fs::remove_retry(&pointer)
    } else {
        let id = data
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        save_fs::write_small(&pointer, id.as_bytes())
    };
    let healed = best
        .filter(|_| written.is_ok())
        .and_then(|found| {
            crate::save_transfer::slots(&found.join(SAVE_PATH))
                .into_iter()
                .next()
        })
        .map(|slot| {
            let name = slot.display;
            msg!("Continue lost track of your story, so it now plays the one you saved last: {name}.")
        });
    Story { data, healed }
}

pub(crate) fn heal(project: &Path) -> Option<String> {
    if !project.is_dir() {
        return None;
    }
    resolve_story(project, true).healed
}

pub fn active_data(project: &Path) -> io::Result<PathBuf> {
    Ok(resolve_story(project, false).data)
}

pub fn active_save_folder(project: &Path) -> Option<PathBuf> {
    active_data(project).ok().map(|data| data.join(SAVE_PATH))
}

pub fn save_folder(project: &Path) -> Option<PathBuf> {
    let path = active_data(project).ok()?.join(SAVE_PATH);
    contains_files(&path).then_some(path)
}

pub fn previous_saves(project: &Path) -> Vec<(String, PathBuf)> {
    let active = resolve_story(project, false).data;
    let mut profiles: Vec<_> = fs::read_dir(project.join("profiles"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path != &active && contains_files(&path.join(SAVE_PATH)))
        .collect();
    profiles.sort_unstable_by(|a, b| b.cmp(a));
    let mut saves: Vec<_> = profiles
        .into_iter()
        .enumerate()
        .map(|(index, path)| {
            let name = msg!("Previous save {number}", number = index + 1);
            (name, path.join(SAVE_PATH))
        })
        .collect();
    let original = project.join(SAVE_PATH);
    if active != project && contains_files(&original) {
        saves.push((msg_str!("Original save").into(), original));
    }
    saves
}

pub(crate) fn contains_files(path: &Path) -> bool {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .any(|entry| {
            entry.file_type().is_ok_and(|kind| {
                kind.is_file() || (kind.is_dir() && contains_files(&entry.path()))
            })
        })
}

const TITLE_DIR: &str = "7952987A";

fn storage_beside(save: &Path) -> Option<PathBuf> {
    let title = save.parent()?;
    let is_save = save.file_name()? == "saves" && title.file_name()? == TITLE_DIR;
    let storage = title.join("storage");
    (is_save && contains_files(&storage)).then_some(storage)
}

fn copy_save(from: &Path, to: &Path) -> io::Result<()> {
    if !contains_files(from) {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            msg_str!("The selected save is empty or missing"),
        ));
    }
    save_fs::copy_verified(from, to, &save_fs::every).map(|_| ())
}

pub fn prepare(project: &Path, choice: &LaunchSave) -> io::Result<PathBuf> {
    if matches!(choice, LaunchSave::Continue | LaunchSave::Story(_)) {
        return active_data(project);
    }
    let id = save_fs::nanos().to_string();
    let profiles = project.join("profiles");
    fs::create_dir_all(&profiles)?;
    let data = profiles.join(&id);
    fs::create_dir(&data)?;
    let result = (|| {
        if let LaunchSave::Copy(source) = choice {
            copy_save(source, &data.join(SAVE_PATH))?;
            if let Some(storage) = storage_beside(source) {
                save_fs::copy_verified(
                    &storage,
                    &data.join(TITLE_DIR).join("storage"),
                    &crate::save_store::keep_storage,
                )?;
            }
        }
        save_fs::write_small(&project.join(POINTER), id.as_bytes())
    })();
    if let Err(error) = result {
        let _ = save_fs::remove_retry(&data);
        return Err(error);
    }
    Ok(data)
}

pub fn checkpoint(root: &Path, name: &str, source: &Path) -> io::Result<PathBuf> {
    let name = name.trim();
    if name.is_empty()
        || name.len() > 60
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " _-".contains(c))
    {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            msg_str!("Use 1–60 letters, numbers, spaces, hyphens or underscores."),
        ));
    }
    fs::create_dir_all(root)?;
    let destination = root.join(format!("Checkpoint - {name}"));
    if save_fs::exists(&destination) {
        return Err(io::Error::from(ErrorKind::AlreadyExists));
    }
    if !contains_files(source) {
        return Err(io::Error::new(
            ErrorKind::NotFound,
            msg_str!("The selected save is empty or missing"),
        ));
    }
    let pending = root.join(format!(
        ".pending-{}-{}",
        std::process::id(),
        save_fs::nanos()
    ));
    let result = save_fs::copy_verified(source, &pending, &save_fs::every)
        .and_then(|_| save_fs::rename_durable(&pending, &destination));
    if let Err(error) = result {
        let _ = save_fs::remove_retry(&pending);
        return Err(error);
    }
    Ok(destination)
}

pub fn active_save_path(project: &Path) -> io::Result<PathBuf> {
    Ok(active_data(project)?.join(SAVE_PATH))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now_nanos() -> io::Result<u128> {
        Ok(SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos())
    }

    #[test]
    fn a_copied_save_takes_its_storage_along() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!(
            "vilauncher-save-storage-{}-{}",
            std::process::id(),
            now_nanos()?
        ));
        fs::create_dir(&root)?;
        let result = (|| {
            let other = root.join("other");
            fs::create_dir_all(other.join(SAVE_PATH))?;
            fs::write(other.join(SAVE_PATH).join("slot"), b"save")?;
            fs::create_dir_all(other.join(TITLE_DIR).join("storage"))?;
            fs::write(other.join(TITLE_DIR).join("storage/meta"), b"meta")?;
            let project = root.join("project");
            let data = prepare(&project, &LaunchSave::Copy(other.join(SAVE_PATH)))?;
            assert_eq!(fs::read(data.join(SAVE_PATH).join("slot"))?, b"save");
            assert_eq!(
                fs::read(data.join(TITLE_DIR).join("storage/meta"))?,
                b"meta"
            );
            let checkpoint = root.join("checkpoints").join("Checkpoint - a");
            fs::create_dir_all(&checkpoint)?;
            fs::write(checkpoint.join("slot"), b"cp")?;
            let data = prepare(&project, &LaunchSave::Copy(checkpoint))?;
            assert!(!data.join(TITLE_DIR).join("storage").exists());
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }

    #[test]
    fn deleting_a_checkpoint_preserves_its_contents_and_rejects_other_folders() -> io::Result<()> {
        let root =
            std::env::temp_dir().join(format!("vilauncher-deleted-saves-{}", std::process::id()));
        fs::create_dir(&root)?;
        let result = (|| {
            let checkpoint = root.join("checkpoints/Checkpoint - Example");
            fs::create_dir_all(&checkpoint)?;
            fs::write(checkpoint.join("manifest"), b"example")?;
            assert!(delete_save(&root, None, &root.join("checkpoints")).is_err());
            let deleted = delete_save(&root, None, &checkpoint)?;
            assert!(!checkpoint.exists());
            assert_eq!(fs::read(deleted.join("manifest"))?, b"example");
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }

    #[test]
    fn deleting_a_shared_save_keeps_it_in_the_workspace() -> io::Result<()> {
        let root =
            std::env::temp_dir().join(format!("vilauncher-shared-saves-{}", std::process::id()));
        let workspace = root.join("workspace");
        let shared = root.join("shared");
        fs::create_dir_all(&workspace)?;
        let result = (|| {
            let save = shared.join(SAVE_PATH);
            fs::create_dir_all(&save)?;
            fs::write(save.join("slot"), b"shared")?;
            assert!(delete_save(&workspace, None, &save).is_err());
            assert!(delete_save(&workspace, Some(&shared), &shared.join("7952987A")).is_err());
            let deleted = delete_save(&workspace, Some(&shared), &save)?;
            assert!(!save.exists());
            assert!(deleted.starts_with(workspace.canonicalize()?.join("deleted-saves")));
            assert!(deleted.ends_with(Path::new("shared-saves").join(SAVE_PATH)));
            assert_eq!(fs::read(deleted.join("slot"))?, b"shared");
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }

    #[test]
    fn fresh_and_copied_profiles_preserve_original_and_checkpoint() -> io::Result<()> {
        let root = std::env::temp_dir().join(format!("vilauncher-saves-{}", std::process::id()));
        fs::create_dir(&root)?;
        let result = (|| {
            let project = root.join("project");
            let original = project.join(SAVE_PATH);
            fs::create_dir_all(&original)?;
            fs::write(original.join("slot"), b"original")?;
            let checkpoints = root.join("checkpoints");
            checkpoint(&checkpoints, "Intro complete", &original)?;
            assert!(checkpoint(&checkpoints, "Intro complete", &original).is_err());
            assert!(fs::read_dir(&checkpoints)?
                .flatten()
                .all(|e| !e.file_name().to_string_lossy().starts_with(".pending-")));

            let fresh = prepare(&project, &LaunchSave::Fresh)?;
            assert_eq!(active_data(&project)?, fresh);
            assert!(save_folder(&project).is_none());
            assert_eq!(
                previous_saves(&project),
                vec![("Original save".into(), original.clone())]
            );

            let snapshot = checkpoints.join("Checkpoint - Intro complete");
            let copied = prepare(&project, &LaunchSave::Copy(snapshot.clone()))?;
            let slot = copied.join(SAVE_PATH).join("slot");
            assert_eq!(prepare(&project, &LaunchSave::Continue)?, copied);
            assert_eq!(fs::read(&slot)?, b"original");
            fs::write(slot, b"changed")?;
            assert_eq!(fs::read(snapshot.join("slot"))?, b"original");
            assert_eq!(fs::read(original.join("slot"))?, b"original");
            assert!(prepare(&project, &LaunchSave::Copy(root.join("missing"))).is_err());
            assert_eq!(active_data(&project)?, copied);
            Ok(())
        })();
        fs::remove_dir_all(root)?;
        result
    }

    fn story(data: &Path, name: &str, display: &str, age_days: u64) {
        let version = data
            .join(SAVE_PATH)
            .join("0009000000000001")
            .join("config")
            .join(crate::save_wgs::container_folder(name))
            .join("v1");
        fs::create_dir_all(&version).unwrap();
        fs::write(version.join("0"), name.as_bytes()).unwrap();
        fs::write(
            version.join("manifest"),
            crate::save_transfer::manifest([name, display, "data"]),
        )
        .unwrap();
        let when = SystemTime::now() - std::time::Duration::from_secs(age_days * 86_400);
        fs::File::options()
            .write(true)
            .open(version.join("manifest"))
            .unwrap()
            .set_modified(when)
            .unwrap();
    }

    #[test]
    fn a_damaged_pointer_heals_to_the_story_with_the_newest_save() {
        let root = std::env::temp_dir().join(format!(
            "dvr-pointer-heal-{}-{}",
            std::process::id(),
            save_fs::nanos()
        ));
        let damaged: [&[u8]; 4] = [b"", b"\0\0\0", b"abc", b"424242"];
        for (n, bad) in damaged.iter().enumerate() {
            let project = root.join(format!("port{n}"));
            story(&project, "Root", "Chapter 1", 30);
            let older = project.join("profiles").join("100");
            story(&older, "Old", "Chapter 2", 20);
            let newer = project.join("profiles").join("200");
            story(&newer, "New", "Chapter 3", 1);
            fs::create_dir_all(project.join("profiles").join("300")).unwrap();
            let pointer = project.join(POINTER);
            fs::write(&pointer, bad).unwrap();

            assert_eq!(resolve_story(&project, false).data, newer);
            assert_eq!(fs::read(&pointer).unwrap(), *bad);
            let listed: Vec<PathBuf> = previous_saves(&project)
                .into_iter()
                .map(|(_, path)| path)
                .collect();
            assert_eq!(
                listed,
                vec![older.join(SAVE_PATH), project.join(SAVE_PATH)],
                "{bad:?}"
            );

            let note = heal(&project).expect("the player is told once");
            assert!(note.contains("Chapter 3"), "{note}");
            assert_eq!(fs::read(&pointer).unwrap(), b"200");
            assert_eq!(heal(&project), None);
            assert_eq!(active_data(&project).unwrap(), newer);
            assert_eq!(save_folder(&project), Some(newer.join(SAVE_PATH)));
        }

        let lost = root.join("lost");
        let only = lost.join("profiles").join("500");
        story(&only, "Only", "Chapter 9", 2);
        assert_eq!(resolve_story(&lost, false).data, only);
        assert!(heal(&lost).is_some_and(|note| note.contains("Chapter 9")));
        assert_eq!(fs::read(lost.join(POINTER)).unwrap(), b"500");

        let plain = root.join("plain");
        story(&plain, "Root", "Chapter 1", 3);
        story(&plain.join("profiles").join("600"), "Other", "Chapter 4", 1);
        assert_eq!(resolve_story(&plain, false).data, plain);
        assert_eq!(heal(&plain), None);
        assert!(!plain.join(POINTER).exists());

        let fresh = root.join("fresh");
        story(&fresh, "Root", "Chapter 1", 3);
        let empty = fresh.join("profiles").join("700");
        fs::create_dir_all(&empty).unwrap();
        fs::write(fresh.join(POINTER), b"700").unwrap();
        assert_eq!(resolve_story(&fresh, false).data, empty);
        assert_eq!(heal(&fresh), None);

        let nothing = root.join("nothing");
        fs::create_dir_all(&nothing).unwrap();
        fs::write(nothing.join(POINTER), b"abc").unwrap();
        assert_eq!(heal(&nothing), None);
        assert!(!nothing.join(POINTER).exists());
        assert_eq!(active_data(&nothing).unwrap(), nothing);
        let _ = fs::remove_dir_all(&root);
    }
}
