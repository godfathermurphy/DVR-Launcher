use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

pub const GRACE: Duration = Duration::from_secs(10);

const NAMED: [&str; 7] = [
    "shallow.lock",
    "index.lock",
    "HEAD.lock",
    "ORIG_HEAD.lock",
    "FETCH_HEAD.lock",
    "config.lock",
    "packed-refs.lock",
];

struct Run {
    id: u64,
    dir: Option<PathBuf>,
    repo: Option<String>,
    pid: u32,
}

static RUNNING: Mutex<Vec<Run>> = Mutex::new(Vec::new());
static NEXT: AtomicU64 = AtomicU64::new(0);

pub struct Running(u64);

impl Drop for Running {
    fn drop(&mut self) {
        if let Ok(mut running) = RUNNING.lock() {
            running.retain(|run| run.id != self.0);
        }
    }
}

pub fn started(dir: Option<&Path>, repo: Option<&str>, pid: u32) -> Running {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    if let Ok(mut running) = RUNNING.lock() {
        running.push(Run {
            id,
            dir: dir.map(Path::to_path_buf),
            repo: repo.map(str::to_owned),
            pid,
        });
    }
    Running(id)
}

pub fn busy(dir: &Path) -> bool {
    RUNNING
        .lock()
        .map(|running| running.iter().any(|run| run.dir.as_deref() == Some(dir)))
        .unwrap_or(true)
}

pub fn stop_for(repo: &str) {
    for pid in pids(|run| run.repo.as_deref() == Some(repo)) {
        crate::platform::stop_tree(pid);
    }
}

pub fn stop_all() {
    for pid in pids(|_| true) {
        crate::platform::stop_tree(pid);
    }
}

fn pids(which: impl Fn(&Run) -> bool) -> Vec<u32> {
    RUNNING
        .lock()
        .map(|running| {
            running
                .iter()
                .filter(|run| which(run))
                .map(|run| run.pid)
                .collect()
        })
        .unwrap_or_default()
}

pub fn stale_locks(git_dir: &Path, now: SystemTime, grace: Duration) -> Vec<PathBuf> {
    let mut found = Vec::new();
    collect(git_dir, &mut found, 0);
    found.retain(|path| {
        std::fs::symlink_metadata(path)
            .and_then(|meta| meta.modified())
            .map(|modified| now.duration_since(modified).unwrap_or(Duration::ZERO) >= grace)
            .unwrap_or(false)
    });
    found
}

fn collect(git_dir: &Path, found: &mut Vec<PathBuf>, depth: usize) {
    for name in NAMED {
        let path = git_dir.join(name);
        if path.is_file() {
            found.push(path);
        }
    }
    locks_under(&git_dir.join("refs"), found, 0);
    if depth < 4 {
        submodules(&git_dir.join("modules"), found, depth, 0);
    }
}

fn submodules(dir: &Path, found: &mut Vec<PathBuf>, depth: usize, level: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        if path.join("HEAD").is_file() {
            collect(&path, found, depth + 1);
        } else if level < 8 {
            submodules(&path, found, depth, level + 1);
        }
    }
}

fn locks_under(dir: &Path, found: &mut Vec<PathBuf>, level: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            if level < 16 {
                locks_under(&path, found, level + 1);
            }
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "lock") {
            found.push(path);
        }
    }
}

pub fn clear_stale(dir: &Path) -> Vec<String> {
    let git_dir = dir.join(".git");
    if busy(dir) || !git_dir.is_dir() {
        return Vec::new();
    }
    stale_locks(&git_dir, SystemTime::now(), GRACE)
        .into_iter()
        .filter(|path| std::fs::remove_file(path).is_ok())
        .map(|path| {
            path.strip_prefix(&git_dir)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn touch(path: &Path, age: Duration) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let file = std::fs::File::create(path).unwrap();
        file.set_modified(SystemTime::now() - age).unwrap();
    }

    #[test]
    fn old_locks_are_picked_and_fresh_ones_and_other_files_are_not() {
        let root = std::env::temp_dir().join(format!("vil-git-locks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let git = root.join(".git");
        let old = Duration::from_secs(600);
        touch(&git.join("shallow.lock"), old);
        touch(&git.join("index.lock"), old);
        touch(&git.join("refs/remotes/origin/main.lock"), old);
        touch(&git.join("modules/libs/engine/HEAD"), old);
        touch(&git.join("modules/libs/engine/index.lock"), old);
        touch(&git.join("HEAD.lock"), Duration::ZERO);
        touch(&git.join("HEAD"), old);
        touch(&git.join("objects/pack/pack-1.pack"), old);
        touch(&git.join("hooks/pre-commit.lock.sample"), old);

        let mut found: Vec<String> = stale_locks(&git, SystemTime::now(), GRACE)
            .iter()
            .map(|path| {
                path.strip_prefix(&git)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect();
        found.sort();
        assert_eq!(
            found,
            [
                "index.lock",
                "modules/libs/engine/index.lock",
                "refs/remotes/origin/main.lock",
                "shallow.lock",
            ]
        );

        let mut removed = clear_stale(&root);
        removed.sort();
        assert_eq!(removed.len(), 4, "{removed:?}");
        assert!(!git.join("shallow.lock").exists());
        assert!(git.join("HEAD.lock").exists());
        assert!(git.join("HEAD").exists());

        touch(&git.join("shallow.lock"), old);
        let run = started(Some(&root), Some("owner/repo"), u32::MAX);
        assert!(busy(&root));
        assert!(clear_stale(&root).is_empty());
        assert!(git.join("shallow.lock").exists());
        drop(run);
        assert!(!busy(&root));
        assert_eq!(clear_stale(&root), ["shallow.lock"]);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_without_git_has_no_locks() {
        let root = std::env::temp_dir().join(format!("vil-no-git-{}", std::process::id()));
        assert!(stale_locks(&root.join(".git"), SystemTime::now(), GRACE).is_empty());
        assert!(clear_stale(&root).is_empty());
    }
}
