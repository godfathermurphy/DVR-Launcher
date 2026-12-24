use super::invite::Token;
use super::Want;
use crate::dvr_mod_install::{Family, Port};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum HostMethod {
    SixmServer,
    InGameLog,
    InGameStatus,
    OwnServer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TokenKind {
    Pinned,
    InviteCode,
    Tunnel,
    Address,
    Lobby,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AutoJoin {
    LaunchFile,
    SettingsFile,
    Env,
    ModLink,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum VersionRule {
    Protocol,
    Same,
    AtLeast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Where {
    Console,
    JoinByLink,
    AddonPage,
    ModLauncher,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reach {
    NoRouterChange,
    PortForward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EnvValue {
    Address,
    Fixed(&'static str),
}

#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct Marks {
    pub loaded: &'static [&'static str],
    pub connected: &'static [&'static str],
    pub host_link: &'static str,
}

const NO_MARKS: Marks = Marks {
    loaded: &[],
    connected: &[],
    host_link: "",
};

#[derive(Debug, Serialize)]
pub(crate) struct Adapter {
    pub id: &'static str,
    pub code: u8,
    pub name: &'static str,
    pub wants: &'static [Want],
    pub story: bool,
    pub host: HostMethod,
    pub reach: Reach,
    pub host_port: u16,
    pub tokens: &'static [TokenKind],
    pub auto_join: AutoJoin,
    pub auto_tokens: &'static [TokenKind],
    pub env: &'static [(&'static str, EnvValue)],
    pub launch_env: &'static [(&'static str, &'static str)],
    pub link: &'static str,
    pub scheme: &'static str,
    pub files: &'static [&'static str],
    pub version: VersionRule,
    pub needs: &'static [(&'static str, &'static str)],
    pub verified: &'static [Family],
    pub paste: Where,
    pub marks: Marks,
    pub max_players: u32,
    pub warning: &'static str,
}

pub(crate) static ADAPTERS: &[Adapter] = &[
    Adapter {
        id: "sixm",
        code: 1,
        name: "FasterMP (SixM)",
        wants: &[Want::Servers],
        story: false,
        host: HostMethod::SixmServer,
        reach: Reach::NoRouterChange,
        host_port: 30120,
        tokens: &[TokenKind::Pinned, TokenKind::InviteCode],
        auto_join: AutoJoin::LaunchFile,
        auto_tokens: &[TokenKind::Pinned],
        env: &[],
        launch_env: &[],
        link: "",
        scheme: "",
        files: &[],
        version: VersionRule::Protocol,
        needs: &[],
        verified: &[Family::Larp, Family::Vodka],
        paste: Where::Console,
        marks: Marks {
            loaded: &["on: `mod sixm help`"],
            connected: &["net: sending our position, number 1:"],
            host_link: "",
        },
        max_players: 64,
        warning: "",
    },
    Adapter {
        id: "viceLink",
        code: 2,
        name: "Vice Link",
        wants: &[Want::Story, Want::Servers],
        story: true,
        host: HostMethod::InGameLog,
        reach: Reach::NoRouterChange,
        host_port: 27460,
        tokens: &[TokenKind::Tunnel, TokenKind::Address],
        auto_join: AutoJoin::None,
        auto_tokens: &[],
        env: &[],
        launch_env: &[],
        link: "",
        scheme: "",
        files: &["ViceLink.dll", "ViceLink/ViceLink.dll"],
        version: VersionRule::Same,
        needs: &[],
        verified: &[Family::Larp, Family::Vodka],
        paste: Where::JoinByLink,
        marks: Marks {
            loaded: &["Vice Link ", "proto v", ") starting"],
            connected: &["mp-net connected:"],
            host_link: "Friends join at ",
        },
        max_players: 6,
        warning: "",
    },
    Adapter {
        id: "keroseneMulti",
        code: 3,
        name: "Kerosene Multi",
        wants: &[Want::Lobby],
        story: false,
        host: HostMethod::InGameStatus,
        reach: Reach::NoRouterChange,
        host_port: 0,
        tokens: &[TokenKind::Lobby],
        auto_join: AutoJoin::SettingsFile,
        auto_tokens: &[TokenKind::Lobby],
        env: &[],
        launch_env: &[("VICTORY_NET", "1")],
        link: "",
        scheme: "",
        files: &[],
        version: VersionRule::AtLeast,
        needs: &[("kerosene", "0.10.0-alpha")],
        verified: &[Family::Victory],
        paste: Where::AddonPage,
        marks: NO_MARKS,
        max_players: 8,
        warning: "",
    },
    Adapter {
        id: "americasM",
        code: 4,
        name: "AmericasM",
        wants: &[Want::Servers],
        story: false,
        host: HostMethod::OwnServer,
        reach: Reach::PortForward,
        host_port: 30120,
        tokens: &[TokenKind::Address],
        auto_join: AutoJoin::Env,
        auto_tokens: &[TokenKind::Address],
        env: &[
            ("AMERICASM_SERVER", EnvValue::Address),
            ("AMERICASM_MP", EnvValue::Fixed("1")),
        ],
        launch_env: &[],
        link: "americasm://connect/{address}",
        scheme: "americasm",
        files: &["americasm.asi"],
        version: VersionRule::AtLeast,
        needs: &[],
        verified: &[Family::Larp, Family::Vodka],
        paste: Where::ModLauncher,
        marks: NO_MARKS,
        max_players: 64,
        warning: "",
    },
    Adapter {
        id: "viMp",
        code: 5,
        name: "VI:MP",
        wants: &[Want::Servers],
        story: false,
        host: HostMethod::OwnServer,
        reach: Reach::PortForward,
        host_port: 7788,
        tokens: &[TokenKind::Address],
        auto_join: AutoJoin::ModLink,
        auto_tokens: &[],
        env: &[],
        launch_env: &[],
        link: "vimp://connect/{address}",
        scheme: "vimp",
        files: &[],
        version: VersionRule::AtLeast,
        needs: &[],
        verified: &[Family::Larp],
        paste: Where::ModLauncher,
        marks: NO_MARKS,
        max_players: 32,
        warning: "removes_others",
    },
    Adapter {
        id: "revivedMp",
        code: 6,
        name: "ReVIvedMP",
        wants: &[Want::Servers],
        story: false,
        host: HostMethod::OwnServer,
        reach: Reach::PortForward,
        host_port: 7777,
        tokens: &[TokenKind::Address],
        auto_join: AutoJoin::ModLink,
        auto_tokens: &[],
        env: &[],
        launch_env: &[],
        link: "revivedmp://join?host={address}",
        scheme: "revivedmp",
        files: &[],
        version: VersionRule::Same,
        needs: &[],
        verified: &[Family::Larp, Family::Vodka],
        paste: Where::ModLauncher,
        marks: NO_MARKS,
        max_players: 48,
        warning: "",
    },
];

pub(crate) const LISTED_ONLY: &[(&str, &str)] = &[
    ("Sawgrass", "closed"),
    ("Brokestar", "own_runner"),
    ("PlaySixM", "closed"),
    ("Scarlett Server", "server_mods"),
    ("GotTwoApples", "replaced"),
    ("4 Players Co-op", "local"),
    ("Couch Co-op", "local"),
];

pub(crate) fn by_id(id: &str) -> Option<&'static Adapter> {
    ADAPTERS.iter().find(|a| a.id == id)
}

pub(crate) fn by_code(code: u8) -> Option<&'static Adapter> {
    ADAPTERS.iter().find(|a| a.code == code)
}

impl Adapter {
    pub(crate) fn takes(&self, token: &Token) -> bool {
        self.tokens.contains(&token.kind_of())
    }

    pub(crate) fn joins_by_itself(&self, token: &Token) -> bool {
        self.auto_join != AutoJoin::None && self.auto_tokens.contains(&token.kind_of())
    }

    pub(crate) fn automatic(&self) -> bool {
        !self.auto_tokens.is_empty()
    }

    pub(crate) fn verified_on(&self, family: Family) -> bool {
        self.verified.contains(&family)
    }

    pub(crate) fn mod_link(&self, token: &Token) -> Option<String> {
        let address = match token {
            Token::Address { address, .. } => address,
            _ => return None,
        };
        (!self.link.is_empty()).then(|| self.link.replace("{address}", address))
    }

    pub(crate) fn in_catalog(&self) -> bool {
        crate::dvr_mod_recipes::recipe(self.id).is_some()
    }

    pub(crate) fn can_be_installed(&self) -> bool {
        crate::dvr_mod_recipes::recipe(self.id)
            .is_some_and(|r| !crate::dvr_mod_recipes::gone(&r.repo))
    }

    pub(crate) fn installable_on(&self, family: Family) -> bool {
        match crate::dvr_mod_recipes::recipe(self.id) {
            Some(r) => r.plan_for(family).is_some(),
            None => !self.verified.is_empty(),
        }
    }

    pub(crate) fn found_outside(&self, mods: &[PathBuf]) -> bool {
        let file = self
            .files
            .iter()
            .any(|f| mods.iter().any(|d| d.join(f).is_file()));
        let scheme = !self.scheme.is_empty()
            && crate::platform::registry_string(
                false,
                &format!(r"Software\Classes\{}", self.scheme),
                Some("URL Protocol"),
            )
            .is_some();
        file || scheme
    }

    pub(crate) fn protocol_of(&self, version: &str) -> String {
        match self.version {
            VersionRule::Protocol => version
                .split('.')
                .next()
                .filter(|p| !p.is_empty() && p.len() < version.len())
                .unwrap_or("")
                .to_owned(),
            _ => String::new(),
        }
    }
}

pub(crate) fn for_want(want: Want, family: Option<Family>) -> Vec<&'static Adapter> {
    let mut list: Vec<&'static Adapter> = ADAPTERS
        .iter()
        .filter(|a| a.wants.contains(&want))
        .filter(|a| family.is_none_or(|f| a.installable_on(f)))
        .collect();
    list.sort_by_key(|a| {
        (
            a.reach != Reach::NoRouterChange,
            !a.automatic(),
            a.wants
                .iter()
                .position(|w| *w == want)
                .unwrap_or(usize::MAX),
            family.is_some_and(|f| !a.verified_on(f)),
        )
    });
    list
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Applied {
    File {
        path: PathBuf,
    },
    Settings {
        path: PathBuf,
        wrote: Vec<(String, String)>,
        before: Vec<(String, Option<String>)>,
    },
    Env,
    Manual,
}

pub(crate) struct Place<'a> {
    pub local_app_data: Option<PathBuf>,
    pub mods: Vec<PathBuf>,
    pub files: &'a [PathBuf],
}

impl Place<'_> {
    pub(crate) fn for_port(port: &Port, files: &[PathBuf]) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = files
            .iter()
            .filter_map(|f| f.parent().map(Path::to_path_buf))
            .collect();
        for dir in port.mods_dirs() {
            if !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        dirs
    }
}

pub(crate) fn local_app_data(command: &Command) -> Option<PathBuf> {
    command
        .get_envs()
        .find(|(k, _)| k.eq_ignore_ascii_case("LOCALAPPDATA"))
        .and_then(|(_, v)| v.map(PathBuf::from))
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
}

pub(crate) fn sixm_data(local: &Path) -> PathBuf {
    local.join("larp").join("mods-data").join("sixm")
}

pub(crate) fn launch_line(token: &Token) -> Option<String> {
    match token {
        Token::Pinned {
            address,
            fingerprint,
            mode,
        } => Some(format!("{address} {fingerprint} {}", mode.word())),
        _ => None,
    }
}

pub(crate) fn kerosene_settings(place: &Place) -> Option<PathBuf> {
    let from_files = place.files.iter().find_map(|f| {
        let name = f.file_name()?.to_string_lossy().to_ascii_lowercase();
        (name == "multi.asi").then(|| f.parent().map(|d| d.join("Multi").join("settings.ini")))?
    });
    from_files.or_else(|| {
        place
            .mods
            .iter()
            .map(|d| d.join("Multi").join("settings.ini"))
            .find(|p| p.is_file())
            .or_else(|| {
                place
                    .mods
                    .first()
                    .map(|d| d.join("Multi").join("settings.ini"))
            })
    })
}

pub(crate) fn kerosene_status(settings: &Path) -> PathBuf {
    settings.with_file_name("status.ini")
}

pub(crate) fn lobby_keys(code: Option<&str>) -> Vec<(String, String)> {
    vec![
        ("enabled".into(), "1".into()),
        ("lobby_code".into(), code.unwrap_or("").to_owned()),
        ("lobby_public".into(), "0".into()),
        ("lobby_room".into(), String::new()),
        ("lobby_node".into(), String::new()),
    ]
}

pub(crate) fn apply_join(
    adapter: &Adapter,
    token: Option<&Token>,
    hosting: bool,
    place: &Place,
    command: &mut Command,
) -> Result<Applied, String> {
    match adapter.auto_join {
        AutoJoin::LaunchFile => {
            let Some(line) = token
                .filter(|t| adapter.joins_by_itself(t))
                .and_then(launch_line)
            else {
                return Ok(Applied::Manual);
            };
            let local = place
                .local_app_data
                .clone()
                .ok_or("no LOCALAPPDATA for the game")?;
            let path = sixm_data(&local).join("launch-join.txt");
            if line.len() > 512 {
                return Err("the join line is too long".into());
            }
            super::write_atomic(&path, line.as_bytes()).map_err(|e| e.to_string())?;
            command.env("SIXM_LAUNCH_JOIN", "1");
            Ok(Applied::File { path })
        }
        AutoJoin::SettingsFile => {
            let code = match token {
                Some(Token::Lobby { code }) => Some(code.as_str()),
                _ if hosting => None,
                _ => return Ok(Applied::Manual),
            };
            let path = kerosene_settings(place).ok_or("the mod's settings file was not found")?;
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            let wrote = lobby_keys(code);
            let before = wrote
                .iter()
                .map(|(k, _)| (k.clone(), ini_get(&text, k)))
                .collect();
            let changed = ini_set(&text, &wrote);
            super::write_atomic(&path, changed.as_bytes()).map_err(|e| e.to_string())?;
            Ok(Applied::Settings {
                path,
                wrote,
                before,
            })
        }
        AutoJoin::Env => {
            let Some(Token::Address { address, .. }) = token.filter(|t| adapter.joins_by_itself(t))
            else {
                return Ok(Applied::Manual);
            };
            for (name, value) in adapter.env {
                let value = match value {
                    EnvValue::Address => address.as_str(),
                    EnvValue::Fixed(v) => v,
                };
                command.env(name, value);
            }
            Ok(Applied::Env)
        }
        AutoJoin::ModLink | AutoJoin::None => Ok(Applied::Manual),
    }
}

pub(crate) fn launch_env(adapter: &Adapter, command: &mut Command) {
    for (name, value) in adapter.launch_env {
        command.env(name, value);
    }
}

pub(crate) fn undo(applied: &Applied) {
    match applied {
        Applied::File { path } => {
            let _ = std::fs::remove_file(path);
        }
        Applied::Settings {
            path,
            wrote,
            before,
        } => {
            let Ok(text) = std::fs::read_to_string(path) else {
                return;
            };
            let back: Vec<(String, Option<String>)> = before
                .iter()
                .filter(|(key, _)| {
                    wrote
                        .iter()
                        .find(|(k, _)| k == key)
                        .is_some_and(|(_, v)| ini_get(&text, key).as_deref() == Some(v.as_str()))
                })
                .cloned()
                .collect();
            if back.is_empty() {
                return;
            }
            let restored = ini_restore(&text, &back);
            if restored != text {
                let _ = super::write_atomic(path, restored.as_bytes());
            }
        }
        Applied::Env | Applied::Manual => {}
    }
}

fn split_line(line: &str) -> Option<(&str, &str)> {
    let trimmed = line.trim_start();
    if trimmed.starts_with('#') || trimmed.starts_with(';') || trimmed.starts_with('[') {
        return None;
    }
    let (key, value) = trimmed.split_once('=')?;
    Some((key.trim(), value))
}

pub(crate) fn ini_get(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| {
        let (k, v) = split_line(line)?;
        k.eq_ignore_ascii_case(key)
            .then(|| v.trim().trim_matches('"').trim().to_owned())
    })
}

fn newline(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

pub(crate) fn ini_set(text: &str, pairs: &[(String, String)]) -> String {
    let nl = newline(text);
    let mut done = vec![false; pairs.len()];
    let mut out: Vec<String> = text
        .lines()
        .map(|line| {
            let Some((k, _)) = split_line(line) else {
                return line.to_owned();
            };
            match pairs
                .iter()
                .position(|(key, _)| key.eq_ignore_ascii_case(k))
            {
                Some(i) if !done[i] => {
                    done[i] = true;
                    format!("{}={}", pairs[i].0, pairs[i].1)
                }
                _ => line.to_owned(),
            }
        })
        .collect();
    for (i, (key, value)) in pairs.iter().enumerate() {
        if !done[i] {
            out.push(format!("{key}={value}"));
        }
    }
    let mut joined = out.join(nl);
    joined.push_str(nl);
    joined
}

pub(crate) fn ini_restore(text: &str, back: &[(String, Option<String>)]) -> String {
    let set: Vec<(String, String)> = back
        .iter()
        .filter_map(|(k, v)| v.clone().map(|v| (k.clone(), v)))
        .collect();
    let gone: Vec<&str> = back
        .iter()
        .filter(|(_, v)| v.is_none())
        .map(|(k, _)| k.as_str())
        .collect();
    let nl = newline(text);
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            split_line(line).is_none_or(|(k, _)| !gone.iter().any(|g| g.eq_ignore_ascii_case(k)))
        })
        .collect();
    let mut base = kept.join(nl);
    base.push_str(nl);
    if set.is_empty() {
        base
    } else {
        ini_set(&base, &set)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct LobbyStatus {
    pub state: String,
    pub role: String,
    pub code: String,
    pub players: u32,
}

pub(crate) fn lobby_status(text: &str) -> LobbyStatus {
    LobbyStatus {
        state: ini_get(text, "state").unwrap_or_default(),
        role: ini_get(text, "role").unwrap_or_default(),
        code: ini_get(text, "code")
            .and_then(|c| super::invite::lobby_code(&c))
            .unwrap_or_default(),
        players: ini_get(text, "players")
            .and_then(|p| p.parse().ok())
            .unwrap_or(0)
            .min(999),
    }
}

pub(crate) fn vice_link_logs(place: &Place) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut add = |p: PathBuf| {
        if !out.contains(&p) {
            out.push(p);
        }
    };
    for f in place.files {
        let is_dll = f
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("ViceLink.dll"));
        if let (true, Some(dir)) = (is_dll, f.parent()) {
            add(dir.join("ViceLink").join("ViceLink.log"));
            add(dir.join("ViceLink.log"));
        }
    }
    for dir in &place.mods {
        add(dir.join("ViceLink").join("ViceLink.log"));
        if let Some(parent) = dir.parent() {
            add(parent.join("mods").join("ViceLink").join("ViceLink.log"));
        }
    }
    out
}

pub(crate) fn host_link_in(adapter: &Adapter, log: &str) -> Option<Token> {
    if adapter.marks.host_link.is_empty() {
        return None;
    }
    log.lines().rev().find_map(|line| {
        let at = line.find(adapter.marks.host_link)?;
        let name = super::invite::tunnel_from_link(&line[at..])?;
        Some(Token::Tunnel {
            name,
            password: String::new(),
        })
    })
}

pub(crate) fn sixm_logs(place: &Place, since: u64) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for dir in &place.mods {
        let p = dir.join("sixm-host.log");
        if !out.contains(&p) {
            out.push(p);
        }
    }
    if let Some(local) = &place.local_app_data {
        let logs = local.join("larp").join("logs");
        let mut runs: Vec<(u64, PathBuf)> = std::fs::read_dir(&logs)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name().is_some_and(|n| {
                    let n = n.to_string_lossy().to_ascii_lowercase();
                    n.starts_with("run-") && n.ends_with(".log")
                })
            })
            .filter_map(|p| Some((super::modified_secs(&p)?, p)))
            .filter(|(at, _)| *at + 5 >= since)
            .collect();
        runs.sort();
        out.extend(runs.into_iter().rev().take(2).map(|(_, p)| p));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::invite::Mode;

    fn temp(name: &str) -> PathBuf {
        let dir = super::super::store().join("adapter").join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_table_is_consistent() {
        for (i, a) in ADAPTERS.iter().enumerate() {
            assert!(!a.tokens.is_empty() && !a.wants.is_empty(), "{}", a.id);
            assert!(
                a.auto_tokens.iter().all(|t| a.tokens.contains(t)),
                "{}",
                a.id
            );
            let manual = matches!(a.auto_join, AutoJoin::None | AutoJoin::ModLink);
            assert_eq!(manual, a.auto_tokens.is_empty(), "{}", a.id);
            assert_eq!(
                a.auto_join == AutoJoin::ModLink,
                !a.link.is_empty() && a.env.is_empty(),
                "{}",
                a.id
            );
            assert_eq!(a.auto_join == AutoJoin::Env, !a.env.is_empty(), "{}", a.id);
            assert!(
                a.link.is_empty() || a.link.starts_with(&format!("{}://", a.scheme)),
                "{}",
                a.id
            );
            assert!(
                a.in_catalog() || !a.files.is_empty() || !a.scheme.is_empty(),
                "{}",
                a.id
            );
            assert!(ADAPTERS[..i]
                .iter()
                .all(|b| b.id != a.id && b.code != a.code));
            assert_eq!(by_id(a.id).unwrap().code, a.code);
            assert_eq!(by_code(a.code).unwrap().id, a.id);
        }
        assert!(by_id("sixm").unwrap().in_catalog());
        assert!(!by_id("sixm").unwrap().can_be_installed());
        assert!(by_id("keroseneMulti").unwrap().can_be_installed());
        assert!(by_id("keroseneMulti").unwrap().in_catalog());
        let vice = by_id("viceLink").unwrap();
        assert!(vice.in_catalog());
        assert!(vice.installable_on(Family::Larp) && vice.installable_on(Family::Vodka));
        assert!(crate::dvr_mod_recipes::recipe("viceLink").is_some_and(|r| r.online));
        assert_eq!(by_id("sixm").unwrap().protocol_of("p11.199"), "p11");
        assert_eq!(by_id("sixm").unwrap().protocol_of("p11"), "");
        assert_eq!(by_id("viceLink").unwrap().protocol_of("0.24.0"), "");
    }

    #[test]
    fn each_wish_lists_the_mods_the_port_can_take() {
        let servers: Vec<&str> = for_want(Want::Servers, None).iter().map(|a| a.id).collect();
        assert_eq!(
            servers,
            ["sixm", "viceLink", "americasM", "viMp", "revivedMp"]
        );
        let story: Vec<&str> = for_want(Want::Story, None).iter().map(|a| a.id).collect();
        assert_eq!(story, ["viceLink"]);
        let lobby: Vec<&str> = for_want(Want::Lobby, Some(Family::Victory))
            .iter()
            .map(|a| a.id)
            .collect();
        assert_eq!(lobby, ["keroseneMulti"]);
        assert!(for_want(Want::Servers, Some(Family::Victory))
            .iter()
            .all(|a| a.id != "sixm"));
    }

    #[test]
    fn the_sixm_join_file_is_written_whole_and_only_this_command_gets_the_switch() {
        let local = temp("sixm");
        let place = Place {
            local_app_data: Some(local.clone()),
            mods: Vec::new(),
            files: &[],
        };
        let sixm = by_id("sixm").unwrap();
        let token = Token::Pinned {
            address: "203.0.113.10:30120".into(),
            fingerprint: "ab".repeat(32),
            mode: Mode::Story,
        };
        let mut game = Command::new("larp.exe");
        let other = Command::new("larp.exe");
        let applied = apply_join(sixm, Some(&token), false, &place, &mut game).unwrap();
        let path = sixm_data(&local).join("launch-join.txt");
        assert_eq!(applied, Applied::File { path: path.clone() });
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            format!("203.0.113.10:30120 {} story", "ab".repeat(32))
        );
        let set: Vec<_> = game.get_envs().collect();
        assert_eq!(set.len(), 1);
        assert_eq!(set[0].0, "SIXM_LAUNCH_JOIN");
        assert_eq!(set[0].1.unwrap(), "1");
        assert_eq!(other.get_envs().count(), 0);
        assert!(std::env::var_os("SIXM_LAUNCH_JOIN").is_none());
        let leftovers: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(leftovers.len(), 1);
        undo(&applied);
        assert!(!path.exists());
        let code = Token::InviteCode {
            code: "sixm-0a1b-2c3d-4e5f".into(),
        };
        let mut plain = Command::new("larp.exe");
        assert_eq!(
            apply_join(sixm, Some(&code), false, &place, &mut plain).unwrap(),
            Applied::Manual
        );
        assert_eq!(plain.get_envs().count(), 0);
    }

    #[test]
    fn the_lobby_code_goes_in_and_comes_back_out_after_the_session() {
        let dir = temp("kerosene");
        let asi = dir.join("Multi.asi");
        std::fs::write(&asi, b"MZ").unwrap();
        let settings = dir.join("Multi").join("settings.ini");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        let original = "# Kerosene Multi\r\nenabled=0\r\nnodes_url=https://x/nodes.json\r\nlobby_code=\r\nlobby_room=public::abc\r\nname=Pilot\r\n";
        std::fs::write(&settings, original).unwrap();
        let files = [asi];
        let place = Place {
            local_app_data: None,
            mods: vec![dir.clone()],
            files: &files,
        };
        let multi = by_id("keroseneMulti").unwrap();
        let token = Token::Lobby {
            code: "ABC234".into(),
        };
        let mut game = Command::new("larp.exe");
        let applied = apply_join(multi, Some(&token), false, &place, &mut game).unwrap();
        let text = std::fs::read_to_string(&settings).unwrap();
        assert!(text.contains("\r\nenabled=1\r\n") && text.contains("\r\nlobby_code=ABC234\r\n"));
        assert!(text.contains("\r\nlobby_room=\r\n") && text.contains("name=Pilot"));
        assert!(text.contains("lobby_public=0") && text.contains("lobby_node="));
        assert_eq!(game.get_envs().count(), 0);
        undo(&applied);
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), original);
        let host = apply_join(multi, None, true, &place, &mut game).unwrap();
        assert_eq!(
            ini_get(&std::fs::read_to_string(&settings).unwrap(), "lobby_code").as_deref(),
            Some("")
        );
        let changed = ini_set(
            &std::fs::read_to_string(&settings).unwrap(),
            &[("lobby_code".into(), "ZZZ999".into())],
        );
        std::fs::write(&settings, &changed).unwrap();
        undo(&host);
        let after = std::fs::read_to_string(&settings).unwrap();
        assert_eq!(ini_get(&after, "lobby_code").as_deref(), Some("ZZZ999"));
        assert_eq!(ini_get(&after, "enabled").as_deref(), Some("0"));
        assert!(ini_get(&after, "lobby_public").is_none());
    }

    #[test]
    fn the_status_and_the_host_link_are_read_from_the_mods_own_files() {
        let status = lobby_status(
            "# Kerosene Multi\nstate=connected\nrole=host\nnode=EU\ncode=abc234\nplayers=3\n",
        );
        assert_eq!(status.code, "ABC234");
        assert_eq!(status.players, 3);
        assert_eq!(lobby_status("code=../../x\n").code, "");
        let vice = by_id("viceLink").unwrap();
        let log = "12:00:01.000 [server] Friends join at https://old-link.trycloudflare.com (public IP hidden)\n12:30:00.000 [server] Friends join at https://ready-apple.trycloudflare.com (public IP hidden)\n";
        assert_eq!(
            host_link_in(vice, log),
            Some(Token::Tunnel {
                name: "ready-apple".into(),
                password: String::new()
            })
        );
        assert_eq!(
            host_link_in(vice, "[server] Friends join at https://x.example.com"),
            None
        );
        assert_eq!(host_link_in(by_id("sixm").unwrap(), log), None);
    }
}
