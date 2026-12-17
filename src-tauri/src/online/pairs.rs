use super::adapter::{Adapter, LobbyStatus};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Pair {
    pub port: String,
    pub version: String,
    pub at: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Book {
    #[serde(default)]
    ports: BTreeMap<String, BTreeMap<String, Pair>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Outcome {
    Worked,
    NoConnection,
    NotLoaded,
    Unknown,
}

fn path() -> PathBuf {
    super::store().join("known-good.json")
}

fn load() -> Book {
    super::read_capped(&path(), 1 << 20)
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn line_has(line: &str, all: &[&str]) -> bool {
    !all.is_empty() && all.iter().all(|piece| line.contains(piece))
}

pub(crate) fn judge<'a>(
    adapter: &Adapter,
    lines: impl IntoIterator<Item = &'a str>,
    status: Option<&LobbyStatus>,
) -> Outcome {
    if adapter.marks.loaded.is_empty() && adapter.marks.connected.is_empty() {
        return match status {
            Some(s) if s.state == "connected" => Outcome::Worked,
            Some(s) if !s.state.is_empty() && s.state != "off" => Outcome::NoConnection,
            Some(_) => Outcome::NotLoaded,
            None => Outcome::Unknown,
        };
    }
    let (mut loaded, mut connected, mut any) = (false, false, false);
    for line in lines {
        any = true;
        loaded |= line_has(line, adapter.marks.loaded);
        connected |= line_has(line, adapter.marks.connected);
        if connected {
            break;
        }
    }
    if connected {
        Outcome::Worked
    } else if loaded {
        Outcome::NoConnection
    } else if any {
        Outcome::NotLoaded
    } else {
        Outcome::Unknown
    }
}

pub(crate) fn record(port_key: &str, mod_id: &str, pair: Pair) -> Result<(), String> {
    if pair.port.is_empty() && pair.version.is_empty() {
        return Ok(());
    }
    let mut book = load();
    book.ports
        .entry(port_key.to_owned())
        .or_default()
        .insert(mod_id.to_owned(), pair);
    let text = serde_json::to_vec_pretty(&book).map_err(|e| e.to_string())?;
    super::write_atomic(&path(), &text).map_err(|e| e.to_string())
}

pub(crate) fn last_good(port_key: &str, mod_id: &str) -> Option<Pair> {
    load().ports.get(port_key)?.get(mod_id).cloned()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Offer {
    pub mod_id: String,
    pub good: Pair,
    pub port_now: String,
    pub mod_now: String,
    pub port_back: bool,
    pub mod_back: bool,
}

pub(crate) fn offer(
    port_key: &str,
    mod_id: &str,
    port_now: &str,
    mod_now: &str,
    port_previous: Option<&str>,
    mod_previous: Option<&str>,
) -> Option<Offer> {
    let good = last_good(port_key, mod_id)?;
    let port_differs = !good.port.is_empty() && good.port != port_now;
    let mod_differs = !good.version.is_empty() && good.version != mod_now;
    if !port_differs && !mod_differs {
        return None;
    }
    let port_back = port_differs && port_previous == Some(good.port.as_str());
    let mod_back = mod_differs && mod_previous == Some(good.version.as_str());
    let reachable = (!port_differs || port_back) && (!mod_differs || mod_back);
    reachable.then(|| Offer {
        mod_id: mod_id.to_owned(),
        good,
        port_now: port_now.to_owned(),
        mod_now: mod_now.to_owned(),
        port_back,
        mod_back,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::adapter::by_id;

    #[test]
    fn the_logs_say_whether_the_mod_loaded_and_connected() {
        let sixm = by_id("sixm").unwrap();
        let worked = [
            "[larp] mods: first tick",
            "[sixm] on: `mod sixm help`",
            "[sixm] net: sending our position, number 1: (1.0, 2.0, 3.0)",
        ];
        assert_eq!(judge(sixm, worked, None), Outcome::Worked);
        assert_eq!(
            judge(sixm, worked[..2].iter().copied(), None),
            Outcome::NoConnection
        );
        assert_eq!(judge(sixm, ["something else"], None), Outcome::NotLoaded);
        assert_eq!(judge(sixm, [], None), Outcome::Unknown);
        let vice = by_id("viceLink").unwrap();
        let vice_log = [
            "12:00:00.000 Vice Link 0.24.0 (build 412, proto v7) starting",
            "12:01:00.000 mp-net connected: id=2 server='x' host='y' max=6 caps=0x3",
        ];
        assert_eq!(judge(vice, vice_log, None), Outcome::Worked);
        assert_eq!(
            judge(vice, ["Vice Link is great"], None),
            Outcome::NotLoaded
        );
        let multi = by_id("keroseneMulti").unwrap();
        let status = |state: &str| LobbyStatus {
            state: state.into(),
            ..LobbyStatus::default()
        };
        assert_eq!(
            judge(multi, [], Some(&status("connected"))),
            Outcome::Worked
        );
        assert_eq!(
            judge(multi, [], Some(&status("error"))),
            Outcome::NoConnection
        );
        assert_eq!(judge(multi, [], Some(&status("off"))), Outcome::NotLoaded);
        assert_eq!(judge(multi, [], None), Outcome::Unknown);
    }

    #[test]
    fn a_pair_that_worked_is_offered_only_when_dvr_can_go_back_to_it() {
        let _ = std::fs::remove_file(path());
        assert_eq!(offer("larp-1", "sixm", "1.2", "p11.199", None, None), None);
        record(
            "larp-1",
            "sixm",
            Pair {
                port: "1.1".into(),
                version: "p11.198".into(),
                at: 5,
            },
        )
        .unwrap();
        assert_eq!(last_good("larp-1", "sixm").unwrap().port, "1.1");
        assert_eq!(offer("larp-1", "sixm", "1.1", "p11.198", None, None), None);
        let both = offer(
            "larp-1",
            "sixm",
            "1.2",
            "p11.199",
            Some("1.1"),
            Some("p11.198"),
        )
        .unwrap();
        assert!(both.port_back && both.mod_back);
        let port_only = offer("larp-1", "sixm", "1.2", "p11.198", Some("1.1"), None).unwrap();
        assert!(port_only.port_back && !port_only.mod_back);
        assert_eq!(
            offer(
                "larp-1",
                "sixm",
                "1.2",
                "p11.199",
                Some("1.0"),
                Some("p11.198")
            ),
            None
        );
        assert_eq!(
            offer("larp-2", "sixm", "1.2", "p11.199", Some("1.1"), None),
            None
        );
    }
}
