use super::invite::{self, Invite, Mode, Token};
use serde::Serialize;
use serde_json::Value;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const KEEP: Duration = Duration::from_secs(45);
const LIMIT: u64 = 6 << 20;
const MOST: usize = 600;
const NAME_MAX: usize = 90;

struct Source {
    adapter: &'static str,
    url: &'static str,
    read: fn(&Value) -> Option<Row>,
}

const SOURCES: &[Source] = &[
    Source {
        adapter: "sixm",
        url: "https://sixm-servers.vercel.app/api/servers",
        read: sixm_row,
    },
    Source {
        adapter: "viMp",
        url: "https://masterlist.vimp.app/servers",
        read: vimp_row,
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Free,
    Story,
    Any,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Row {
    pub adapter: &'static str,
    pub name: String,
    pub players: u32,
    pub max: u32,
    pub kind: Kind,
    pub locked: bool,
    pub official: bool,
    pub version: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct List {
    pub servers: Vec<Row>,
    pub failed: Vec<&'static str>,
}

fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

fn clean_name(text: &str) -> String {
    let kept: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !hidden(*c))
        .collect();
    let joined = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    joined.chars().take(NAME_MAX).collect()
}

fn count(value: &Value) -> u32 {
    let n = match value {
        Value::Array(list) => list.len() as u64,
        other => other.as_u64().unwrap_or(0),
    };
    n.min(100_000) as u32
}

fn split_kind(name: &str) -> (&str, Kind) {
    for (end, kind) in [(" (free roam)", Kind::Free), (" (story mode)", Kind::Story)] {
        let at = name.len().saturating_sub(end.len());
        if name.is_char_boundary(at) && at > 0 && name[at..].eq_ignore_ascii_case(end) {
            return (&name[..at], kind);
        }
    }
    (name, Kind::Any)
}

fn invite_text(
    adapter: &'static str,
    protocol: String,
    version: &str,
    token: Token,
) -> Option<String> {
    let invite = Invite {
        game_mod: adapter,
        protocol,
        version: version.to_owned(),
        token,
        game: String::new(),
        family: String::new(),
        host: String::new(),
        mods: Vec::new(),
    };
    let text = invite::encode(&invite).ok()?;
    invite::decode(&text)
        .is_ok_and(|back| back.invite == invite)
        .then_some(text)
}

fn sixm_row(server: &Value) -> Option<Row> {
    let full = clean_name(server["name"].as_str()?);
    let (name, kind) = split_kind(&full);
    let protocol = format!("p{}", server["version"].as_u64()?);
    let token = Token::Pinned {
        address: server["join"].as_str()?.to_owned(),
        fingerprint: server["fingerprint"].as_str()?.to_ascii_lowercase(),
        mode: match kind {
            Kind::Free => Mode::Free,
            Kind::Story => Mode::Story,
            Kind::Any => Mode::Any,
        },
    };
    Some(Row {
        adapter: "sixm",
        name: name.to_owned(),
        players: count(&server["players"]),
        max: count(&server["max_players"]),
        kind,
        locked: false,
        official: false,
        version: protocol.clone(),
        text: invite_text("sixm", protocol, "", token)?,
    })
}

fn vimp_row(server: &Value) -> Option<Row> {
    let version = server["version"].as_str()?;
    let address = format!("{}:{}", server["ip"].as_str()?, server["port"].as_u64()?);
    let token = Token::Address {
        address,
        password: String::new(),
    };
    Some(Row {
        adapter: "viMp",
        name: clean_name(server["name"].as_str()?),
        players: count(&server["players"]),
        max: count(&server["max_players"]),
        kind: Kind::Any,
        locked: server["locked"].as_bool().unwrap_or(false),
        official: server["official"].as_bool().unwrap_or(false),
        version: version.to_owned(),
        text: invite_text("viMp", String::new(), version, token)?,
    })
}

fn rows(source: &Source, answer: &Value) -> Option<Vec<Row>> {
    let list = answer["servers"].as_array()?;
    Some(
        list.iter()
            .filter_map(source.read)
            .filter(|row| !row.name.is_empty())
            .take(MOST)
            .collect(),
    )
}

fn ask(source: &Source) -> Option<Vec<Row>> {
    let response = crate::net::builder()
        .timeout_connect(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .redirects(0)
        .build()
        .get(source.url)
        .set("User-Agent", "DVR-Launcher")
        .call()
        .ok()?;
    let bytes = crate::net::capped(response, LIMIT).ok()?;
    rows(source, &serde_json::from_slice(&bytes).ok()?)
}

fn joined(answers: Vec<(&'static str, Option<Vec<Row>>)>) -> List {
    let mut list = List {
        servers: Vec::new(),
        failed: Vec::new(),
    };
    for (adapter, answer) in answers {
        match answer {
            Some(rows) => list.servers.extend(rows),
            None => list.failed.push(adapter),
        }
    }
    list.servers.sort_by(|a, b| {
        (b.players, a.name.to_lowercase()).cmp(&(a.players, b.name.to_lowercase()))
    });
    list
}

pub(crate) fn list() -> List {
    static LAST: Mutex<Option<(Instant, List)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    if let Some((at, list)) = &*last {
        if at.elapsed() < KEEP && list.failed.is_empty() {
            return list.clone();
        }
    }
    let answers = std::thread::scope(|scope| {
        let asked: Vec<_> = SOURCES
            .iter()
            .map(|source| (source.adapter, scope.spawn(|| ask(source))))
            .collect();
        asked
            .into_iter()
            .map(|(adapter, thread)| (adapter, thread.join().ok().flatten()))
            .collect()
    });
    let list = joined(answers);
    *last = Some((Instant::now(), list.clone()));
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn both_lists_become_invites_the_launcher_already_understands() {
        let fp = "AB".repeat(32);
        let six = json!({ "store": "x", "servers": [
            { "name": "Night\u{202e} City\n (Free Roam)", "address": null, "port": 1, "join": "203.0.113.9:30120", "players": ["a", "b"], "max_players": 64, "fingerprint": fp, "version": 11 },
            { "name": "bad address", "join": "203.0.113.9;calc", "players": [], "max_players": 4, "fingerprint": fp, "version": 11 },
            { "name": "bad key", "join": "203.0.113.9:1", "players": [], "max_players": 4, "fingerprint": "12", "version": 11 },
            { "name": "\u{200b}", "join": "203.0.113.9:1", "players": [], "max_players": 4, "fingerprint": fp, "version": 11 },
            7
        ]});
        let vi = json!({ "servers": [
            { "name": "Roleplay", "ip": "203.0.113.7", "port": 7788, "players": 9, "max_players": 32, "version": "0.3.9-beta.2", "locked": true, "official": true, "verified": true },
            { "name": "odd version", "ip": "203.0.113.7", "port": 7788, "players": 9, "max_players": 32, "version": "0.3 && x" }
        ]});
        let list = joined(vec![
            ("sixm", rows(&SOURCES[0], &six)),
            ("viMp", rows(&SOURCES[1], &vi)),
        ]);
        assert!(list.failed.is_empty());
        let names: Vec<_> = list.servers.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["Roleplay", "Night City"]);
        assert!(list.servers[0].locked && list.servers[0].official);
        let night = &list.servers[1];
        assert_eq!((night.players, night.max, night.kind), (2, 64, Kind::Free));
        let back = invite::parse_any(&night.text).unwrap().invite;
        assert_eq!((back.game_mod, back.protocol.as_str()), ("sixm", "p11"));
        assert_eq!(
            back.token,
            Token::Pinned {
                address: "203.0.113.9:30120".into(),
                fingerprint: "ab".repeat(32),
                mode: Mode::Free,
            }
        );
        let role = invite::parse_any(&list.servers[0].text).unwrap().invite;
        assert_eq!(
            (role.game_mod, role.version.as_str()),
            ("viMp", "0.3.9-beta.2")
        );
    }

    #[test]
    fn a_list_that_does_not_answer_leaves_the_other_one() {
        let vi = json!({ "servers": [{ "name": "One", "ip": "203.0.113.7", "port": 7788, "players": 0, "max_players": 32, "version": "0.3.8" }] });
        let list = joined(vec![
            ("sixm", rows(&SOURCES[0], &json!({ "error": "down" }))),
            ("viMp", rows(&SOURCES[1], &vi)),
        ]);
        assert_eq!(list.failed, ["sixm"]);
        assert_eq!(list.servers.len(), 1);
    }

    #[test]
    #[ignore = "reads the public lists"]
    fn the_real_lists_are_read() {
        let list = list();
        println!("{} servers, failed {:?}", list.servers.len(), list.failed);
        assert!(!list.servers.is_empty());
    }
}
