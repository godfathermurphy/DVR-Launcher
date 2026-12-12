use std::path::Path;
use std::process::{Command, Stdio};

pub(super) fn keep_child_programs_out_of_the_appimage() {
    let Some(appdir) = std::env::var_os("APPDIR") else {
        return;
    };
    let appdir = appdir.to_string_lossy().into_owned();
    if let Some(path) = std::env::var_os("LD_LIBRARY_PATH") {
        let cleaned = without_folder(&path.to_string_lossy(), &appdir);
        if cleaned.is_empty() {
            std::env::remove_var("LD_LIBRARY_PATH");
        } else {
            std::env::set_var("LD_LIBRARY_PATH", cleaned);
        }
    }
}

fn without_folder(path: &str, folder: &str) -> String {
    path.split(':')
        .filter(|entry| !entry.is_empty() && !entry.starts_with(folder))
        .collect::<Vec<_>>()
        .join(":")
}

fn other_pids(me: u32) -> Result<Vec<u32>, std::io::Error> {
    Ok(std::fs::read_dir("/proc")?
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse::<u32>().ok())
        .filter(|pid| *pid != me)
        .collect())
}

pub(super) fn sample_process(pid: u32) -> super::ProcessPeak {
    let parents: Vec<(u32, u32)> = other_pids(std::process::id())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|child| {
            let stat = std::fs::read_to_string(format!("/proc/{child}/stat")).ok()?;
            Some((child, super::stat_parent(&stat)?))
        })
        .collect();
    let ram_bytes = super::process_tree(pid, &parents)
        .into_iter()
        .filter_map(|p| std::fs::read_to_string(format!("/proc/{p}/status")).ok())
        .filter_map(|status| super::vm_hwm_bytes(&status))
        .max();
    super::ProcessPeak {
        ram_bytes,
        vram_bytes: None,
    }
}

pub(super) fn stop_programs_under(dir: &Path) {
    for pid in other_pids(std::process::id()).unwrap_or_default() {
        let in_dir =
            std::fs::read_link(format!("/proc/{pid}/exe")).is_ok_and(|exe| exe.starts_with(dir));
        if in_dir {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
        }
    }
}

pub(super) fn programs_running_under(dir: &Path) -> bool {
    let Ok(pids) = other_pids(std::process::id()) else {
        return true;
    };
    pids.into_iter().any(|pid| {
        std::fs::read_link(format!("/proc/{pid}/exe")).is_ok_and(|exe| exe.starts_with(dir))
    })
}

pub(super) fn stop_program(pid: u32) {
    let _ = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(8));
        if Path::new(&format!("/proc/{pid}")).exists() {
            let _ = Command::new("kill")
                .args(["-KILL", &pid.to_string()])
                .status();
        }
    });
}

pub(super) fn other_launcher_running(me: u32) -> Result<bool, String> {
    let pids = other_pids(me).map_err(|_| {
        "could not check whether DVR Launcher is running (/proc unreadable), so Fix was not started"
            .to_string()
    })?;
    Ok(pids.into_iter().any(|pid| {
        std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .is_ok_and(|name| name.trim() == "DVR Launcher")
    }))
}

pub(super) fn build_tools_installed() -> bool {
    Command::new("cc")
        .arg("--version")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub(super) fn avoid_blank_webview() {
    if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
}

#[cfg(test)]
mod tests {
    use super::without_folder;

    #[test]
    fn appimage_folders_are_taken_out_and_the_rest_kept() {
        let path = "/tmp/.mount_X/usr/lib:/usr/local/lib::/tmp/.mount_X/usr/lib64:/opt/x";
        assert_eq!(
            without_folder(path, "/tmp/.mount_X"),
            "/usr/local/lib:/opt/x"
        );
        assert_eq!(without_folder("/tmp/.mount_X/usr/lib", "/tmp/.mount_X"), "");
    }
}

pub(super) fn drive_connected(dir: &Path) -> bool {
    let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    removable_mounted(dir, &mounts)
}

fn removable_mounted(dir: &Path, mounts: &str) -> bool {
    let text = dir.to_string_lossy();
    let removable = ["/media/", "/run/media/", "/mnt/"]
        .iter()
        .any(|root| text.starts_with(root));
    if !removable {
        return true;
    }
    mounts
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .map(|point| point.replace(r"\040", " "))
        .filter(|point| !["/", "/media", "/run", "/run/media", "/mnt"].contains(&point.as_str()))
        .any(|point| dir.starts_with(&point))
}

pub(super) fn game_search_roots() -> Vec<std::path::PathBuf> {
    let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    disk_roots(&mounts)
        .into_iter()
        .filter(|root| root.is_dir())
        .collect()
}

fn disk_roots(mounts: &str) -> Vec<std::path::PathBuf> {
    const ROOTS: [&str; 3] = ["/media/", "/run/media/", "/mnt/"];
    let mut roots: Vec<std::path::PathBuf> = mounts
        .lines()
        .filter_map(|line| line.split_whitespace().nth(1))
        .map(|point| point.replace(r"\040", " "))
        .filter(|point| ROOTS.iter().any(|root| point.starts_with(root)))
        .map(std::path::PathBuf::from)
        .collect();
    if roots.is_empty() {
        roots = ROOTS
            .iter()
            .map(|root| std::path::PathBuf::from(root.trim_end_matches('/')))
            .collect();
    }
    roots.dedup();
    roots
}

#[cfg(test)]
mod drive_tests {
    use super::{disk_roots, removable_mounted};
    use std::path::{Path, PathBuf};

    #[test]
    fn the_game_is_searched_on_the_mounted_disks() {
        let mounts = "/dev/sda2 / ext4 rw 0 0\nproc /proc proc rw 0 0\n/dev/sdb1 /media/me/SSD\\040Two ext4 rw 0 0\n/dev/sdc1 /mnt/games ext4 rw 0 0\n";
        assert_eq!(
            disk_roots(mounts),
            vec![
                PathBuf::from("/media/me/SSD Two"),
                PathBuf::from("/mnt/games")
            ]
        );
        assert_eq!(
            disk_roots("/dev/sda2 / ext4 rw 0 0\n"),
            vec![
                PathBuf::from("/media"),
                PathBuf::from("/run/media"),
                PathBuf::from("/mnt")
            ]
        );
    }

    #[test]
    fn unplugged_disks_are_seen() {
        let mounts = "/dev/sda2 / ext4 rw 0 0\n/dev/sdb1 /media/me/SSD\\040Two ext4 rw 0 0\n";
        assert!(removable_mounted(
            Path::new("/media/me/SSD Two/VIL"),
            mounts
        ));
        assert!(!removable_mounted(Path::new("/media/me/Other/VIL"), mounts));
        assert!(removable_mounted(Path::new("/home/me/VIL"), mounts));
    }
}
