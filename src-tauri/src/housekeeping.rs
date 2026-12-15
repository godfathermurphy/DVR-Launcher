use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PREVIOUS_KEEP: Duration = Duration::from_secs(7 * 24 * 60 * 60);
const CARGO_OUTPUTS: &[&str] = &["release", "debug", "diag"];
const CARGO_FILES: &[&str] = &[".rustc_info.json", "CACHEDIR.TAG"];

fn secs(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub(crate) fn old_updates(updates: &Path, running: &str) -> Vec<PathBuf> {
    let Some(now) = crate::found_update::semver(running) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(updates) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| {
            crate::found_update::semver(&e.file_name().to_string_lossy())
                .is_some_and(|tag| tag <= now)
        })
        .map(|e| e.path())
        .collect()
}

pub(crate) fn other_updates(updates: &Path, keep: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(updates) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| e.file_name().to_string_lossy() != keep)
        .map(|e| e.path())
        .collect()
}

pub(crate) fn stale_staging(exe: &Path, pid: u32) -> Vec<PathBuf> {
    let (Some(dir), Some(stem)) = (exe.parent(), exe.file_stem()) else {
        return Vec::new();
    };
    let prefix = format!("{}.vilauncher-", stem.to_string_lossy()).to_lowercase();
    let mine = format!("{prefix}{pid}.tmp");
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            name.starts_with(&prefix) && name.ends_with(".tmp") && name != mine
        })
        .map(|e| e.path())
        .collect()
}

fn stamp_of(previous: &Path) -> Option<String> {
    let meta = std::fs::metadata(previous).ok()?;
    Some(format!(
        "{} {}",
        meta.len(),
        meta.modified().map(secs).unwrap_or(0)
    ))
}

pub(crate) fn previous_due(previous: &Path, since: &Path, now: SystemTime) -> bool {
    let Some(stamp) = stamp_of(previous) else {
        let _ = std::fs::remove_file(since);
        return false;
    };
    let recorded = std::fs::read_to_string(since).unwrap_or_default();
    let mut parts = recorded.splitn(2, ' ');
    let at = parts.next().and_then(|t| t.trim().parse::<u64>().ok());
    let same = parts.next().map(str::trim) == Some(stamp.as_str());
    match at {
        Some(at) if same => secs(now).saturating_sub(at) >= PREVIOUS_KEEP.as_secs(),
        _ => {
            let _ = std::fs::write(since, format!("{} {stamp}", secs(now)));
            false
        }
    }
}

pub(crate) fn drop_cargo_outputs(target: &Path, log: &dyn Fn(String)) {
    for name in CARGO_OUTPUTS {
        let dir = target.join(name);
        if dir.is_dir() && !crate::platform::is_dir_link(&dir) {
            match std::fs::remove_dir_all(&dir) {
                Ok(()) => log(format!(
                    "Removed {}, the source build's files: the port now runs its ready build.",
                    dir.display()
                )),
                Err(error) => log(format!("Could not remove {}: {error}", dir.display())),
            }
        }
    }
    for name in CARGO_FILES {
        let _ = std::fs::remove_file(target.join(name));
    }
}

pub(crate) fn on_start() {
    let updates = crate::default_workspace().join("updates");
    for dir in old_updates(&updates, env!("CARGO_PKG_VERSION")) {
        let _ = std::fs::remove_dir_all(dir);
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    for file in stale_staging(&exe, std::process::id()) {
        let _ = std::fs::remove_file(file);
    }
    let previous = exe.with_extension("vilauncher-previous.exe");
    let since = exe.with_extension("vilauncher-previous.since");
    if previous_due(&previous, &since, SystemTime::now()) && std::fs::remove_file(&previous).is_ok()
    {
        let _ = std::fs::remove_file(&since);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dvr-housekeeping-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn update_downloads_up_to_the_running_version_are_old_and_a_newer_one_stays() {
        let root = temp("updates");
        for tag in ["v0.1.9", "v0.1.11", "v0.1.12", "v0.1.13", "notes"] {
            std::fs::create_dir_all(root.join(tag)).unwrap();
        }
        let mut old: Vec<String> = old_updates(&root, "0.1.12")
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        old.sort();
        assert_eq!(old, ["v0.1.11", "v0.1.12", "v0.1.9"]);
        let mut other: Vec<String> = other_updates(&root, "v0.1.13")
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        other.sort();
        assert_eq!(other, ["notes", "v0.1.11", "v0.1.12", "v0.1.9"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_staging_files_left_by_other_runs_are_stale() {
        let root = temp("staging");
        let exe = root.join("DVR-Launcher.exe");
        for name in [
            "DVR-Launcher.exe",
            "DVR-Launcher.vilauncher-111.tmp",
            "DVR-Launcher.vilauncher-222.tmp",
            "DVR-Launcher.vilauncher-previous.exe",
            "other.tmp",
        ] {
            std::fs::write(root.join(name), b"x").unwrap();
        }
        let stale: Vec<String> = stale_staging(&exe, 222)
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(stale, ["DVR-Launcher.vilauncher-111.tmp"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_previous_version_goes_a_week_after_it_was_replaced_and_a_newer_backup_starts_again() {
        let root = temp("previous");
        let previous = root.join("DVR-Launcher.vilauncher-previous.exe");
        let since = root.join("DVR-Launcher.vilauncher-previous.since");
        let start = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        assert!(!previous_due(&previous, &since, start));
        std::fs::write(&previous, b"0.1.11").unwrap();
        assert!(!previous_due(&previous, &since, start));
        assert!(!previous_due(
            &previous,
            &since,
            start + Duration::from_secs(6 * 86_400)
        ));
        assert!(previous_due(
            &previous,
            &since,
            start + Duration::from_secs(8 * 86_400)
        ));
        std::fs::write(&previous, b"0.1.12 longer").unwrap();
        assert!(!previous_due(
            &previous,
            &since,
            start + Duration::from_secs(9 * 86_400)
        ));
        assert!(previous_due(
            &previous,
            &since,
            start + Duration::from_secs(17 * 86_400)
        ));
        std::fs::remove_file(&previous).unwrap();
        assert!(!previous_due(
            &previous,
            &since,
            start + Duration::from_secs(18 * 86_400)
        ));
        assert!(!since.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_port_on_its_ready_build_loses_the_source_builds_files_and_keeps_the_ready_one() {
        let root = temp("cargo");
        for dir in ["release/deps", "debug", "from-release/app"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("release/vodka.exe"), b"old").unwrap();
        std::fs::write(root.join("from-release/app/vodka.exe"), b"ready").unwrap();
        std::fs::write(root.join(".rustc_info.json"), b"{}").unwrap();
        std::fs::write(root.join("built-from.txt"), b"v1").unwrap();
        drop_cargo_outputs(&root, &|_| {});
        assert!(!root.join("release").exists() && !root.join("debug").exists());
        assert!(!root.join(".rustc_info.json").exists());
        assert!(root.join("from-release/app/vodka.exe").is_file());
        assert!(root.join("built-from.txt").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }
}
