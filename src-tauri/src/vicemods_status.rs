use serde::Deserialize;
use std::path::{Path, PathBuf};

const SCHEMA: u64 = 1;
const LIMIT: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(crate) enum Auth {
    #[serde(rename = "signedIn")]
    SignedIn,
    #[serde(rename = "offlineGrace")]
    OfflineGrace,
    #[serde(rename = "signedOut", other)]
    SignedOut,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct ModEntry {
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub on: bool,
    #[serde(default)]
    pub loaders: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Profile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub mods: Vec<ModEntry>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(crate) struct Method {
    pub id: String,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Install {
    pub id: String,
    #[serde(default)]
    pub root: Option<String>,
    #[serde(default)]
    pub program: Option<String>,
    #[serde(default)]
    pub vilauncher_build: Option<String>,
    #[serde(default)]
    pub vilauncher_builds: Vec<String>,
    #[serde(default)]
    pub method: Option<Method>,
    #[serde(default)]
    pub mods_on: u32,
    #[serde(default)]
    pub mods: Vec<ModEntry>,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default)]
    pub folders: Folders,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Folders {
    #[serde(default)]
    pub game: Option<String>,
    #[serde(default)]
    pub mods: Option<String>,
    #[serde(default)]
    pub launcher: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Status {
    pub schema: u64,
    #[serde(default)]
    pub app_version: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub supports: Vec<String>,
    pub auth: Auth,
    #[serde(default)]
    pub tester: bool,
    #[serde(default)]
    pub game_running: bool,
    #[serde(default)]
    pub installs: Vec<Install>,
}

impl Status {
    pub(crate) fn supports(&self, what: &str) -> bool {
        self.supports.iter().any(|s| s == what)
    }

    pub(crate) fn signed_in(&self) -> bool {
        matches!(self.auth, Auth::SignedIn | Auth::OfflineGrace)
    }

    pub(crate) fn linked(&self, build: &str) -> Option<&Install> {
        self.installs
            .iter()
            .find(|i| i.vilauncher_builds.iter().any(|b| b == build))
    }
}

pub(crate) fn data_dir() -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let start = std::env::var_os("VICEMODS_DATA_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("ViceMods"))
        })?;
    Some(follow_moves(start))
}

fn follow_moves(start: PathBuf) -> PathBuf {
    #[derive(Deserialize)]
    struct Config {
        #[serde(rename = "dataDir")]
        data_dir: Option<String>,
    }
    let pointer = |dir: &Path| -> Option<PathBuf> {
        let text = std::fs::read_to_string(dir.join("config.json")).ok()?;
        let config: Config = serde_json::from_str(&text).ok()?;
        config.data_dir.map(PathBuf::from)
    };
    let mut dir = start;
    for _ in 0..4 {
        match pointer(&dir) {
            Some(next) if next.is_absolute() && next != dir && next.is_dir() => dir = next,
            _ => break,
        }
    }
    dir
}

pub(crate) fn path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("integration").join("status.json"))
}

pub(crate) fn parse(bytes: &[u8]) -> Option<Status> {
    let status: Status = serde_json::from_slice(bytes).ok()?;
    (status.schema >= 1 && status.schema <= SCHEMA).then_some(status)
}

pub(crate) fn read() -> Option<Status> {
    if cfg!(test) {
        return None;
    }
    read_from(&path()?)
}

pub(crate) fn cached() -> Option<std::sync::Arc<Status>> {
    use std::sync::{Arc, Mutex, OnceLock};
    type Seen = Option<(
        PathBuf,
        Option<std::time::SystemTime>,
        u64,
        Option<Arc<Status>>,
    )>;
    static LAST: OnceLock<Mutex<Seen>> = OnceLock::new();
    if cfg!(test) {
        return None;
    }
    let path = path()?;
    let meta = std::fs::metadata(&path).ok();
    let key = (
        meta.as_ref().and_then(|m| m.modified().ok()),
        meta.as_ref().map_or(0, |m| m.len()),
    );
    let mut last = LAST.get_or_init(|| Mutex::new(None)).lock().unwrap();
    if let Some((seen, time, len, status)) = last.as_ref() {
        if *seen == path && (*time, *len) == key {
            return status.clone();
        }
    }
    let status = meta.and_then(|_| read_from(&path)).map(Arc::new);
    *last = Some((path, key.0, key.1, status.clone()));
    status
}

pub(crate) fn read_from(path: &Path) -> Option<Status> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    parse(&bytes)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const SAMPLE: &str = r#"{
      "schema": 1,
      "appVersion": "0.2.14",
      "updatedAt": "2026-12-08T20:00:00Z",
      "supports": ["games/detect", "play", "play?profile", "profile", "profile/new", "profile/import", "profile/mod", "install?profile"],
      "auth": "signedIn",
      "tester": true,
      "gameRunning": false,
      "somethingNew": {"ignored": true},
      "installs": [
        {
          "id": "01M",
          "root": "D:\\GTA VI",
          "program": "D:\\VILauncher\\target\\larpcity_larp\\release\\larp.exe",
          "vilauncherBuild": "larpcity_larp",
          "vilauncherBuilds": ["larpcity_larp"],
          "method": { "id": "cnf-larp", "version": "3.1.4" },
          "modsOn": 3,
          "mods": [{ "ref": "maksim-mods/menyoo", "version": "1.2.0", "on": true, "loaders": ["cnf-larp"] }],
          "profiles": [
            { "id": "p1", "name": "Driving", "active": true,
              "mods": [{ "ref": "maksim-mods/menyoo", "version": "1.2.0", "on": true, "loaders": ["cnf-larp"] }] }
          ]
        },
        { "id": "01N", "program": "C:/Games/Darner/darner.exe" }
      ]
    }"#;

    #[test]
    fn reads_the_contract_sample_and_ignores_unknown_keys() {
        let s = parse(SAMPLE.as_bytes()).expect("reads");
        assert_eq!(s.auth, Auth::SignedIn);
        assert!(s.supports.iter().any(|x| x == "play") && s.tester && !s.game_running);
        let i = s.linked("larpcity_larp").expect("by build id");
        assert_eq!(i.mods_on, 3);
        assert_eq!(i.profiles[0].name, "Driving");
        assert_eq!(i.mods[0].loaders, ["cnf-larp"]);
    }

    #[test]
    fn refuses_a_newer_schema_and_malformed_files() {
        assert!(parse(br#"{"schema": 2, "auth": "signedIn"}"#).is_none());
        assert!(parse(br#"{"schema": 0, "auth": "signedIn"}"#).is_none());
        assert!(parse(br#"{"schema": "1", "auth": "signedIn"}"#).is_none());
        let odd = parse(br#"{"schema": 1, "auth": "maybe"}"#).unwrap();
        assert_eq!(odd.auth, Auth::SignedOut);
        let shared = parse(
            br#"{"schema": 1, "auth": "signedIn", "installs": [{"id": "01M", "vilauncherBuild": "c_other", "vilauncherBuilds": ["a_larp", "b_cnf"]}]}"#,
        )
        .unwrap();
        assert_eq!(shared.linked("b_cnf").map(|i| i.id.as_str()), Some("01M"));
        assert_eq!(shared.linked("a_larp").map(|i| i.id.as_str()), Some("01M"));
        assert!(shared.linked("c_other").is_none());
        assert!(parse(br#"{"schema": 1}"#).is_none());
        assert!(parse(b"not json").is_none());
        let old = parse(br#"{"schema": 1, "auth": "offlineGrace"}"#).unwrap();
        assert!(
            old.auth == Auth::OfflineGrace && old.installs.is_empty() && old.supports.is_empty()
        );
    }

    #[test]
    fn follows_a_moved_data_folder() {
        let root = std::env::temp_dir().join(format!("vl-vm-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (first, moved, again) = (
            root.join("ViceMods"),
            root.join("Moved"),
            root.join("Again"),
        );
        for dir in [&first, &moved, &again] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let point = |from: &Path, to: serde_json::Value| {
            let config = serde_json::json!({ "dataDir": to, "apiUrl": "http://localhost:8787" });
            std::fs::write(from.join("config.json"), config.to_string()).unwrap();
        };
        assert_eq!(follow_moves(first.clone()), first);
        std::fs::write(first.join("config.json"), "{}").unwrap();
        assert_eq!(follow_moves(first.clone()), first);
        point(&first, moved.to_string_lossy().into());
        assert_eq!(follow_moves(first.clone()), moved);
        point(&moved, again.to_string_lossy().into());
        assert_eq!(follow_moves(first.clone()), again);
        point(&again, root.join("gone").to_string_lossy().into());
        assert_eq!(follow_moves(first.clone()), again);
        point(&again, "relative".into());
        assert_eq!(follow_moves(first.clone()), again);
        point(&again, first.to_string_lossy().into());
        let looped = follow_moves(first.clone());
        assert!([&first, &moved, &again].contains(&&looped));
        std::fs::write(moved.join("config.json"), "not json").unwrap();
        assert_eq!(follow_moves(first.clone()), moved);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_or_huge_file_reads_as_none() {
        let dir = std::env::temp_dir().join(format!("vl-vm-status-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(read_from(&dir.join("status.json")).is_none());
        let big = dir.join("big.json");
        std::fs::write(&big, vec![b' '; (LIMIT + 10) as usize]).unwrap();
        assert!(read_from(&big).is_none());
        let ok = dir.join("ok.json");
        std::fs::write(&ok, SAMPLE).unwrap();
        assert!(read_from(&ok).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
