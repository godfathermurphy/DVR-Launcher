use crate::release::Kind;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const MOST: usize = 4;
const MOST_BYTES: u64 = 2_000_000_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Kept {
    pub tag: String,
    pub asset: String,
    pub url: String,
    pub kind: Kind,
    pub sha256: String,
    pub bytes: u64,
    pub at: u64,
}

fn note(dir: &Path, sha256: &str) -> PathBuf {
    dir.join(format!("{sha256}.json"))
}

fn file(dir: &Path, sha256: &str) -> PathBuf {
    dir.join(format!("{sha256}.bin"))
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(crate) fn list(dir: &Path) -> Vec<Kept> {
    let mut out: Vec<Kept> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|e| e == "json"))
        .filter_map(|entry| serde_json::from_slice::<Kept>(&std::fs::read(entry.path()).ok()?).ok())
        .filter(|kept| {
            is_sha256(&kept.sha256)
                && std::fs::metadata(file(dir, &kept.sha256))
                    .is_ok_and(|meta| meta.is_file() && meta.len() == kept.bytes)
        })
        .collect();
    out.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.tag.cmp(&a.tag)));
    out
}

pub(crate) fn remove(dir: &Path, tag: &str) {
    for kept in list(dir).into_iter().filter(|kept| kept.tag == tag) {
        let _ = std::fs::remove_file(note(dir, &kept.sha256));
        let _ = std::fs::remove_file(file(dir, &kept.sha256));
    }
}

pub(crate) fn keep(
    dir: &Path,
    from: &Path,
    tag: &str,
    (asset, url): (&str, &str),
    kind: Kind,
) -> std::io::Result<()> {
    if !matches!(kind, Kind::Zip | Kind::Program) {
        return Ok(());
    }
    let bytes = std::fs::metadata(from)?.len();
    if bytes > MOST_BYTES {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    let sha256 = crate::session_record::sha256_file(from)?;
    remove(dir, tag);
    let to = file(dir, &sha256);
    if std::fs::rename(from, &to).is_err() {
        std::fs::copy(from, &to)?;
    }
    let kept = Kept {
        tag: tag.to_owned(),
        asset: asset.to_owned(),
        url: url.to_owned(),
        kind,
        bytes,
        at: now(),
        sha256,
    };
    std::fs::write(note(dir, &kept.sha256), serde_json::to_vec(&kept)?)?;
    let mut total = 0;
    for (place, old) in list(dir).into_iter().enumerate() {
        total += old.bytes;
        if old.tag != tag && (place >= MOST || total > MOST_BYTES) {
            remove(dir, &old.tag);
        }
    }
    Ok(())
}

pub(crate) fn take(dir: &Path, tag: &str) -> Option<(Kept, PathBuf)> {
    let mut kept = list(dir).into_iter().find(|kept| kept.tag == tag)?;
    let path = file(dir, &kept.sha256);
    if crate::session_record::sha256_file(&path).ok()? != kept.sha256 {
        remove(dir, tag);
        return None;
    }
    kept.at = now();
    if let Ok(text) = serde_json::to_vec(&kept) {
        let _ = std::fs::write(note(dir, &kept.sha256), text);
    }
    Some((kept, path))
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-kept-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn save(root: &Path, tag: &str, text: &str) {
        let file = root.join("download.zip");
        std::fs::write(&file, text).unwrap();
        keep(&root.join("kept"), &file, tag, ("port.zip", "u"), Kind::Zip).unwrap();
        assert!(!file.exists());
        std::thread::sleep(std::time::Duration::from_millis(3));
    }

    #[test]
    fn the_last_versions_stay_and_the_oldest_goes() {
        let root = temp("last");
        let dir = root.join("kept");
        for n in 1..=5 {
            save(&root, &format!("v{n}"), &format!("build {n}"));
        }
        let tags = |dir: &Path| list(dir).into_iter().map(|k| k.tag).collect::<Vec<_>>();
        assert_eq!(tags(&dir), ["v5", "v4", "v3", "v2"]);
        let (kept, path) = take(&dir, "v2").unwrap();
        assert_eq!(kept.asset, "port.zip");
        assert_eq!(std::fs::read(path).unwrap(), b"build 2");
        std::thread::sleep(std::time::Duration::from_millis(3));
        save(&root, "v6", "build 6");
        assert_eq!(tags(&dir), ["v6", "v2", "v5", "v4"]);
        remove(&dir, "v5");
        assert_eq!(tags(&dir), ["v6", "v2", "v4"]);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 6);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_damaged_copy_is_never_used_and_setups_are_not_kept() {
        let root = temp("damaged");
        let dir = root.join("kept");
        save(&root, "v1", "good");
        let kept = list(&dir).remove(0);
        std::fs::write(file(&dir, &kept.sha256), "evil").unwrap();
        assert!(take(&dir, "v1").is_none());
        assert!(list(&dir).is_empty());
        let setup = root.join("setup.exe");
        std::fs::write(&setup, "s").unwrap();
        keep(&dir, &setup, "v2", ("setup.exe", "u"), Kind::Setup).unwrap();
        assert!(setup.exists() && list(&dir).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }
}
