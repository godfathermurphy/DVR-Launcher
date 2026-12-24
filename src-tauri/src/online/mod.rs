pub(crate) mod adapter;
pub(crate) mod host;
pub(crate) mod invite;
pub(crate) mod pairs;
pub(crate) mod ready;
pub(crate) mod servers;
pub(crate) mod session;
pub(crate) mod switch;

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Want {
    Story,
    Servers,
    Lobby,
}

pub(crate) fn store() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join(format!("dvr-online-{}", std::process::id()));
    }
    crate::launcher::workspace().join("online")
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(crate) fn random_hex(bytes: usize) -> String {
    use ring::rand::SecureRandom;
    let mut buf = vec![0u8; bytes];
    if ring::rand::SystemRandom::new().fill(&mut buf).is_err() {
        let seed = format!("{:?}{}", std::time::SystemTime::now(), std::process::id());
        let hash = blake3::hash(seed.as_bytes());
        buf.iter_mut()
            .zip(hash.as_bytes().iter().cycle())
            .for_each(|(b, h)| *b = *h);
    }
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .ok_or_else(|| std::io::Error::other("no folder"))?;
    std::fs::create_dir_all(dir)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let part = dir.join(format!(".{name}.dvr-{}.part", random_hex(4)));
    let written = (|| {
        let mut file = std::fs::File::create(&part)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&part, path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

pub(crate) fn read_capped(path: &Path, cap: u64) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(cap).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

pub(crate) fn read_tail(path: &Path, cap: u64) -> Option<String> {
    use std::io::{Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len > cap {
        file.seek(SeekFrom::Start(len - cap)).ok()?;
    }
    let mut bytes = Vec::new();
    file.take(cap).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

pub(crate) fn modified_secs(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
}

pub(crate) fn game_build(game_dir: &Path) -> Option<String> {
    let names = ["microsoftgame.config", "appxmanifest.xml"];
    let entries: Vec<PathBuf> = std::fs::read_dir(game_dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    names.iter().find_map(|wanted| {
        let path = entries.iter().find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(wanted))
        })?;
        identity_version(&read_capped(path, 512 * 1024)?)
    })
}

pub(crate) fn identity_version(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let at = lower.find("<identity")?;
    let end = lower[at..].find('>')? + at;
    let tag = &text[at..end];
    let key = tag.to_ascii_lowercase().find("version=\"")?;
    let rest = &tag[key + "version=\"".len()..];
    let value = &rest[..rest.find('"')?];
    clean_build(value)
}

pub(crate) fn clean_build(text: &str) -> Option<String> {
    let text = text.trim();
    let fine = (1..=16).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && !text.starts_with('.')
        && !text.ends_with('.')
        && !text.contains("..");
    fine.then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_game_build_is_read_from_the_identity_tag() {
        let config = r#"<?xml version="1.0"?><Game configVersion="1"><Identity Name="RockstarGamesInc.28872443D20A7" Publisher="CN=X" Version="1.0.2.1" /></Game>"#;
        assert_eq!(identity_version(config).as_deref(), Some("1.0.2.1"));
        let dir = store().join("game-build");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("MicrosoftGame.Config"), config).unwrap();
        assert_eq!(game_build(&dir).as_deref(), Some("1.0.2.1"));
        assert_eq!(identity_version("<Identity Version=\"1.0;rm\"/>"), None);
        assert_eq!(identity_version("<Game/>"), None);
        assert_eq!(clean_build("1..2"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_atomic_write_leaves_no_part_file() {
        let dir = store().join("atomic");
        let path = dir.join("a.txt");
        write_atomic(&path, b"one").unwrap();
        write_atomic(&path, b"two").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "two");
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["a.txt"]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
