use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct ProjectUse {
    pub(crate) slug: String,
    pub(crate) repo: String,
    pub(crate) label: String,
    pub(crate) sources: u64,
    pub(crate) builds: u64,
    pub(crate) previous: u64,
    pub(crate) cache: u64,
    pub(crate) saves: u64,
    pub(crate) place: String,
}

pub(crate) struct Dirs {
    pub(crate) repo: String,
    pub(crate) label: String,
    pub(crate) slug: String,
    pub(crate) sources: PathBuf,
    pub(crate) builds: PathBuf,
    pub(crate) previous: Vec<PathBuf>,
    pub(crate) cache: PathBuf,
    pub(crate) saves: PathBuf,
    pub(crate) place: PathBuf,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub(crate) struct StorageView {
    pub(crate) total_bytes: u64,
    pub(crate) other_bytes: u64,
    pub(crate) free_bytes: Option<u64>,
    pub(crate) projects: Vec<ProjectUse>,
}

pub(crate) fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                stack.push(entry.path());
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

pub(crate) fn scan(workspace: &Path, rows: &[Dirs]) -> StorageView {
    let mut total_bytes = dir_size(workspace);
    let mut projects_total = 0u64;
    let projects = rows
        .iter()
        .map(|row| {
            let mut size = |dir: &Path| {
                let bytes = dir_size(dir);
                projects_total += bytes;
                if !crate::places::inside(dir, workspace) {
                    total_bytes += bytes;
                }
                bytes
            };
            ProjectUse {
                slug: row.slug.clone(),
                repo: row.repo.clone(),
                label: row.label.clone(),
                sources: size(&row.sources),
                builds: size(&row.builds),
                previous: row.previous.iter().map(|dir| size(dir)).sum(),
                cache: size(&row.cache),
                saves: size(&row.saves),
                place: row.place.display().to_string(),
            }
        })
        .collect::<Vec<_>>();
    StorageView {
        total_bytes,
        other_bytes: total_bytes.saturating_sub(projects_total),
        free_bytes: None,
        projects,
    }
}

pub(crate) fn may_clear(workspace: &Path, dir: &Path) -> bool {
    let inside = |root: &Path, dir: &Path| {
        dir.starts_with(root) && dir != root && !dir.starts_with(root.join("data"))
    };
    if dir
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
        || !inside(workspace, dir)
    {
        return false;
    }
    match (workspace.canonicalize(), dir.canonicalize()) {
        (Ok(root), Ok(real)) => inside(&root, &real),
        (_, Err(_)) => true,
        (Err(_), Ok(_)) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "vilauncher-storage-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, bytes: usize) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, vec![7u8; bytes]).unwrap();
    }

    #[test]
    fn dir_size_adds_up_nested_files() {
        let root = temp_root("size");
        write(&root.join("a.bin"), 10);
        write(&root.join("sub").join("b.bin"), 25);
        write(&root.join("sub").join("deeper").join("c.bin"), 7);
        assert_eq!(dir_size(&root), 42);
        assert_eq!(dir_size(&root.join("missing")), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn dir_size_skips_symlinks() {
        let root = temp_root("symlink");
        let outside = temp_root("symlink-target");
        write(&outside.join("big.bin"), 1000);
        write(&root.join("small.bin"), 5);
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        assert_eq!(dir_size(&root), 5);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn scan_splits_projects_and_other() {
        let ws = temp_root("scan");
        write(&ws.join("repos").join("a_b").join("src.rs"), 100);
        write(&ws.join("target").join("a_b").join("victory.exe"), 200);
        write(&ws.join("cache").join("a_b").join("shaders.bin"), 30);
        write(&ws.join("data").join("a_b").join("save.json"), 4);
        write(&ws.join("previous").join("a_b").join("victory.exe"), 50);
        write(&ws.join("repos").join("other_c").join("x.rs"), 11);
        write(&ws.join("checkpoints").join("note.txt"), 9);

        let away = temp_root("scan-away");
        write(&away.join("cache").join("a_b").join("shaders.bin"), 600);
        let row = |slug: &str, cache: &Path| Dirs {
            repo: slug.replace('_', "/"),
            label: slug.to_string(),
            slug: slug.to_string(),
            sources: ws.join("repos").join(slug),
            builds: ws.join("target").join(slug),
            previous: vec![ws.join("previous").join(slug), ws.join("kept").join(slug)],
            cache: cache.join("cache").join(slug),
            saves: ws.join("data").join(slug),
            place: cache.to_path_buf(),
        };
        let moved = scan(&ws, &[row("a_b", &away)]);
        assert_eq!(moved.projects[0].cache, 600);
        assert_eq!(moved.projects[0].place, away.display().to_string());
        assert_eq!(moved.total_bytes, 100 + 200 + 30 + 4 + 50 + 11 + 9 + 600);
        assert_eq!(moved.other_bytes, 30 + 11 + 9);
        let _ = std::fs::remove_dir_all(&away);
        let view = scan(&ws, &[row("a_b", &ws), row("missing_proj", &ws)]);

        assert_eq!(view.total_bytes, 100 + 200 + 30 + 4 + 50 + 11 + 9);
        assert_eq!(view.other_bytes, 11 + 9);
        assert_eq!(view.free_bytes, None);
        assert_eq!(view.projects.len(), 2);
        let a = &view.projects[0];
        assert_eq!(a.slug, "a_b");
        assert_eq!(a.label, "a_b");
        assert_eq!(a.sources, 100);
        assert_eq!(a.builds, 200);
        assert_eq!(a.previous, 50);
        assert_eq!(a.cache, 30);
        assert_eq!(a.saves, 4);
        let missing = &view.projects[1];
        assert_eq!(
            missing.sources + missing.builds + missing.cache + missing.saves,
            0
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn may_clear_only_inside_workspace_and_never_data() {
        let ws = Path::new(if cfg!(windows) { "C:\\ws" } else { "/ws" });
        assert!(may_clear(ws, &ws.join("cache").join("a_b")));
        assert!(may_clear(ws, &ws.join("previous").join("a_b")));
        assert!(!may_clear(ws, ws));
        assert!(!may_clear(ws, &ws.join("data").join("a_b")));
        assert!(!may_clear(ws, &ws.join("data")));
        assert!(!may_clear(
            ws,
            &ws.parent().unwrap().join("ws2").join("cache")
        ));
        assert!(!may_clear(
            ws,
            &ws.join("previous")
                .join("x_y")
                .join("..")
                .join("..")
                .join("..")
                .join("Documents")
        ));
    }

    #[test]
    fn may_clear_refuses_a_junction_that_leads_out() {
        let ws = temp_root("junction");
        let outside = temp_root("junction-target");
        std::fs::create_dir_all(ws.join("previous")).unwrap();
        let link = ws.join("previous").join("x_y");
        let made = if cfg!(windows) {
            std::process::Command::new("cmd")
                .args(["/C", "mklink", "/J"])
                .arg(&link)
                .arg(&outside)
                .output()
                .is_ok_and(|o| o.status.success())
        } else {
            false
        };
        if made {
            assert!(!may_clear(&ws, &link));
            let _ = std::fs::remove_dir(&link);
        }
        std::fs::create_dir_all(ws.join("previous").join("a_b")).unwrap();
        assert!(may_clear(&ws, &ws.join("previous").join("a_b")));
        let _ = std::fs::remove_dir_all(&ws);
        let _ = std::fs::remove_dir_all(&outside);
    }
}
