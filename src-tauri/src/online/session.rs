use super::adapter::{self, Adapter, Applied, AutoJoin, HostMethod, Place};
use super::host;
use super::invite::{self, Invite, Token};
use super::pairs::{self, Outcome, Pair};
use super::switch;
use crate::dvr_mod_install::Port;
use crate::notify::Ctx;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

const ARMED_FOR: u64 = 15 * 60;
const WATCH_EVERY: Duration = Duration::from_secs(2);
const LOG_TAIL: u64 = 512 * 1024;
const MAX_REQUESTS: usize = 10;

#[derive(Clone, Debug, Default)]
pub(crate) struct PlaceData {
    pub local: Option<PathBuf>,
    pub mods: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
}

impl PlaceData {
    fn place(&self) -> Place<'_> {
        Place {
            local_app_data: self.local.clone(),
            mods: self.mods.clone(),
            files: &self.files,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Base {
    pub protocol: String,
    pub version: String,
    pub game: String,
    pub family: String,
    pub host: String,
    pub mods: Vec<(String, String)>,
    pub cars: Vec<crate::car_notes::CarNote>,
}

#[derive(Clone, Debug)]
pub(crate) struct Session {
    pub id: String,
    pub repo: String,
    pub port_key: String,
    pub adapter: &'static Adapter,
    pub hosting: bool,
    pub base: Base,
    pub token: Option<Token>,
    pub password: String,
    pub started: u64,
    pub armed: Option<u64>,
    pub game_at: Option<u64>,
    pub game_over: bool,
    pub place: PlaceData,
    pub players: Vec<String>,
    pub count: u32,
    pub connected: bool,
    pub port_version: String,
    pub mod_version: String,
    pub port_previous: Option<String>,
    pub mod_previous: Option<String>,
    pub note: Option<String>,
    pub port: Option<Port>,
    pub before: Vec<(String, Option<bool>)>,
    pub switched: Vec<String>,
}

impl Session {
    pub(crate) fn new(
        repo: &str,
        port_key: &str,
        adapter: &'static Adapter,
        hosting: bool,
    ) -> Self {
        Session {
            id: super::random_hex(8),
            repo: repo.to_owned(),
            port_key: port_key.to_owned(),
            adapter,
            hosting,
            base: Base::default(),
            token: None,
            password: String::new(),
            started: super::now(),
            armed: None,
            game_at: None,
            game_over: false,
            place: PlaceData::default(),
            players: Vec::new(),
            count: 0,
            connected: false,
            port_version: String::new(),
            mod_version: String::new(),
            port_previous: None,
            mod_previous: None,
            note: None,
            port: None,
            before: Vec::new(),
            switched: Vec::new(),
        }
    }

    fn playing(&self) -> bool {
        self.game_at.is_some() && !self.game_over
    }
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Last {
    pub repo: String,
    pub mod_id: String,
    pub outcome: Outcome,
    pub offer: Option<pairs::Offer>,
    pub restored: Vec<String>,
    pub at: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(crate) struct Newest {
    pub repo: String,
    pub port: bool,
    pub mod_id: Option<String>,
}

#[derive(Default)]
struct Inbox {
    join: Option<String>,
    requests: Vec<(String, String)>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);
static LAST: Mutex<Option<Last>> = Mutex::new(None);
static INBOX: Mutex<Inbox> = Mutex::new(Inbox {
    join: None,
    requests: Vec::new(),
});
static UNDO: Mutex<Vec<(String, Applied)>> = Mutex::new(Vec::new());
static NEWEST: Mutex<Option<Newest>> = Mutex::new(None);
static RESTORE_AFTER: Mutex<Option<Newest>> = Mutex::new(None);
static CTX: Mutex<Option<Ctx>> = Mutex::new(None);

pub(crate) fn init(ctx: Ctx) {
    *CTX.lock().unwrap() = Some(ctx);
    crate::discord::on_event(on_discord);
    host::stop();
}

fn repaint() {
    if let Some(ctx) = CTX.lock().unwrap().as_ref() {
        ctx.request_repaint();
    }
}

pub(crate) fn changed() {
    refresh_server();
    sync_discord();
    repaint();
}

fn on_discord(event: crate::discord::Event) {
    {
        let mut inbox = INBOX.lock().unwrap();
        match event {
            crate::discord::Event::Join(secret) => inbox.join = Some(secret),
            crate::discord::Event::Request { user, name } => {
                inbox.requests.retain(|(u, _)| *u != user);
                inbox.requests.push((user, name));
                let extra = inbox.requests.len().saturating_sub(MAX_REQUESTS);
                inbox.requests.drain(..extra);
            }
        }
    }
    repaint();
}

pub(crate) fn take_join() -> Option<String> {
    INBOX.lock().unwrap().join.take()
}

pub(crate) fn answer(user: &str, accept: bool) {
    INBOX.lock().unwrap().requests.retain(|(u, _)| u != user);
    crate::discord::answer(user, accept);
    repaint();
}

pub(crate) fn current() -> Option<Session> {
    SESSION.lock().unwrap().clone()
}

pub(crate) fn begin(session: Session) {
    let hosting_server = session.hosting && session.adapter.host == HostMethod::SixmServer;
    let (protocol, name) = (session.base.protocol.clone(), session.base.host.clone());
    let old = SESSION.lock().unwrap().replace(session);
    if let Some(old) = old {
        finish_old(&old);
    }
    if hosting_server {
        host::start(protocol, name, std::sync::Arc::new(changed));
    }
    changed();
}

fn finish_old(old: &Session) {
    if old.hosting && old.adapter.host == HostMethod::SixmServer {
        host::stop();
    }
    if !old.playing() {
        undo_for(&old.repo);
        put_back(old);
    }
}

fn put_back(s: &Session) -> Vec<String> {
    let (Some(port), Some(intent)) = (
        s.port.as_ref(),
        switch::read().filter(|i| i.session == s.id),
    ) else {
        return Vec::new();
    };
    switch::finish(port, &intent).0
}

pub(crate) fn switch_others_off(repo: &str) -> Vec<String> {
    let Some(s) = current().filter(|s| s.repo == repo) else {
        return Vec::new();
    };
    let Some(port) = s.port.as_ref() else {
        return Vec::new();
    };
    if switch::begin(port, &s.id, repo, s.adapter.id, &s.before).is_err() {
        return Vec::new();
    }
    let off = switch::others_off(port, s.adapter.id);
    let id = s.id.clone();
    let noted = off.clone();
    update(|now| {
        if now.id == id {
            for o in &noted {
                if !now.switched.contains(o) {
                    now.switched.push(o.clone());
                }
            }
        }
    });
    off
}

pub(crate) fn end() {
    let old = SESSION.lock().unwrap().take();
    if let Some(old) = old {
        finish_old(&old);
    }
    changed();
}

pub(crate) fn update(f: impl FnOnce(&mut Session)) -> bool {
    let done = {
        let mut guard = SESSION.lock().unwrap();
        guard.as_mut().map(f).is_some()
    };
    if done {
        changed();
    }
    done
}

pub(crate) fn arm(repo: &str) -> bool {
    update(|s| {
        if s.repo == repo {
            s.armed = Some(super::now());
            s.game_over = false;
            s.connected = false;
        }
    }) && current().is_some_and(|s| s.repo == repo)
}

fn undo_for(repo: &str) {
    let mine: Vec<Applied> = {
        let mut list = UNDO.lock().unwrap();
        let (mine, rest): (Vec<_>, Vec<_>) = list.drain(..).partition(|(r, _)| r == repo);
        *list = rest;
        mine.into_iter().map(|(_, a)| a).collect()
    };
    for applied in mine.iter().rev() {
        adapter::undo(applied);
    }
}

pub(crate) fn on_launch(
    repo: &str,
    command: &mut Command,
    through_profile: bool,
) -> Option<String> {
    let session = current().filter(|s| s.repo == repo)?;
    let armed = session.hosting
        || session
            .armed
            .is_some_and(|at| super::now().saturating_sub(at) <= ARMED_FOR);
    if !armed {
        return None;
    }
    let mut place = session.place.clone();
    place.local = adapter::local_app_data(command).or(place.local);
    let a = session.adapter;
    let mut switched = Vec::new();
    if let Some(port) = session.port.as_ref() {
        if switch::begin(port, &session.id, repo, a.id, &session.before).is_ok() {
            switched = switch::others_off(port, a.id);
            switch::chosen_on(port, a.id);
        }
    }
    adapter::launch_env(a, command);
    let usable = !(through_profile && a.auto_join == AutoJoin::LaunchFile);
    let applied = if usable {
        adapter::apply_join(
            a,
            session.token.as_ref(),
            session.hosting,
            &place.place(),
            command,
        )
    } else {
        Ok(Applied::Manual)
    };
    let line = match &applied {
        Ok(Applied::Manual) | Err(_) if session.hosting => {
            format!(
                "Online: hosting a {} session; the invite is in DVR.",
                a.name
            )
        }
        Ok(Applied::Manual) => format!(
            "Online: joining with {}: paste the join line DVR copied, in the game.",
            a.name
        ),
        Ok(_) if session.hosting => format!(
            "Online: hosting a {} session; DVR set the mod up to make the lobby.",
            a.name
        ),
        Ok(_) => format!("Online: {} joins the friend's session by itself.", a.name),
        Err(error) => format!("Online: the join could not be set up ({error})."),
    };
    let line = if switched.is_empty() {
        line
    } else {
        format!(
            "{line} Off for this session, back on after it: {}.",
            switched.join(", ")
        )
    };
    if let Ok(done) = &applied {
        if *done != Applied::Manual {
            UNDO.lock().unwrap().push((repo.to_owned(), done.clone()));
        }
    }
    let now = super::now();
    let id = session.id.clone();
    update(|s| {
        if s.id == id {
            s.armed = None;
            s.game_at = Some(now);
            s.game_over = false;
            s.place = place.clone();
            s.note = applied.as_ref().err().cloned();
            for o in &switched {
                if !s.switched.contains(o) {
                    s.switched.push(o.clone());
                }
            }
        }
    });
    std::thread::spawn(move || watch(id));
    Some(line)
}

fn watch(id: String) {
    loop {
        std::thread::sleep(WATCH_EVERY);
        let Some(s) = current().filter(|s| s.id == id && s.playing()) else {
            break;
        };
        let seen = look(&s);
        let changed_now = {
            let mut guard = SESSION.lock().unwrap();
            match guard.as_mut().filter(|now| now.id == id) {
                Some(now) => apply_seen(now, seen),
                None => false,
            }
        };
        if changed_now {
            changed();
        }
    }
}

#[derive(Default)]
struct Seen {
    token: Option<Token>,
    connected: Option<bool>,
    count: Option<u32>,
}

fn apply_seen(s: &mut Session, seen: Seen) -> bool {
    let mut changed = false;
    if let Some(mut token) = seen.token.filter(|_| s.hosting) {
        if let Token::Tunnel { password, .. } = &mut token {
            password.clone_from(&s.password);
        }
        if s.token.as_ref() != Some(&token) {
            s.token = Some(token);
            changed = true;
        }
    }
    if let Some(c) = seen.connected.filter(|c| *c != s.connected) {
        s.connected = c;
        changed = true;
    }
    if let Some(n) = seen.count.filter(|n| *n != s.count) {
        s.count = n;
        changed = true;
    }
    changed
}

fn fresh(path: &std::path::Path, since: u64) -> bool {
    super::modified_secs(path).is_some_and(|at| at + 5 >= since)
}

fn look(s: &Session) -> Seen {
    let since = s.game_at.unwrap_or(s.started);
    let place = s.place.place();
    let a = s.adapter;
    match a.host {
        HostMethod::InGameStatus => {
            let Some(status) = adapter::kerosene_settings(&place)
                .map(|p| adapter::kerosene_status(&p))
                .filter(|p| fresh(p, since))
                .and_then(|p| super::read_capped(&p, 64 * 1024))
                .map(|t| adapter::lobby_status(&t))
            else {
                return Seen::default();
            };
            Seen {
                token: (status.role == "host" && !status.code.is_empty()).then(|| Token::Lobby {
                    code: status.code.clone(),
                }),
                connected: Some(status.state == "connected"),
                count: Some(status.players),
            }
        }
        HostMethod::InGameLog => {
            let Some(text) = adapter::vice_link_logs(&place)
                .into_iter()
                .find(|p| fresh(p, since))
                .and_then(|p| super::read_tail(&p, LOG_TAIL))
            else {
                return Seen::default();
            };
            Seen {
                token: adapter::host_link_in(a, &text),
                connected: Some(text.lines().any(|l| has_all(l, a.marks.connected))),
                count: None,
            }
        }
        HostMethod::SixmServer => {
            let connected = adapter::sixm_logs(&place, since)
                .into_iter()
                .filter(|p| fresh(p, since))
                .filter_map(|p| super::read_tail(&p, LOG_TAIL))
                .any(|t| t.lines().any(|l| has_all(l, a.marks.connected)));
            Seen {
                token: None,
                connected: Some(connected),
                count: None,
            }
        }
        HostMethod::OwnServer => Seen::default(),
    }
}

fn has_all(line: &str, all: &[&str]) -> bool {
    !all.is_empty() && all.iter().all(|p| line.contains(p))
}

fn refresh_server() {
    let server = host::state();
    let mut guard = SESSION.lock().unwrap();
    let Some(s) = guard
        .as_mut()
        .filter(|s| s.hosting && s.adapter.host == HostMethod::SixmServer)
    else {
        return;
    };
    if !server.code.is_empty() {
        let token = Token::InviteCode {
            code: server.code.clone(),
        };
        if s.token.as_ref() != Some(&token) {
            s.token = Some(token);
        }
    }
    s.players.clone_from(&server.players);
    s.count = server.players.len() as u32;
}

pub(crate) fn invite_of(s: &Session) -> Option<Invite> {
    let mut token = s.token.clone()?;
    if let (true, Token::Tunnel { password, .. } | Token::Address { password, .. }) =
        (s.hosting, &mut token)
    {
        password.clone_from(&s.password);
    }
    Some(Invite {
        game_mod: s.adapter.id,
        protocol: s.base.protocol.clone(),
        version: s.base.version.clone(),
        token,
        game: s.base.game.clone(),
        family: s.base.family.clone(),
        host: s.base.host.clone(),
        mods: s.base.mods.clone(),
    })
}

pub(crate) fn party_id(token: &Token) -> String {
    let hash = blake3::hash(token.line().as_bytes());
    hash.as_bytes()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn sync_discord() {
    let party = current().and_then(|s| {
        let invite = invite_of(&s)?;
        Some(crate::discord::Party {
            id: party_id(&invite.token),
            size: (s.count.max(1), s.adapter.max_players),
            secret: invite::secret(&invite),
            details: "Playing with friends".to_owned(),
            state: format!("{} session", s.adapter.name),
        })
    });
    crate::discord::party(party);
}

pub(crate) fn on_game_closed(repo: &str, lines: &[String]) {
    undo_for(repo);
    let Some(s) = current().filter(|s| s.repo == repo && s.game_at.is_some()) else {
        roll_forward_due(repo);
        return;
    };
    let since = s.game_at.unwrap_or(s.started);
    let place = s.place.place();
    let a = s.adapter;
    let status = (a.host == HostMethod::InGameStatus)
        .then(|| {
            adapter::kerosene_settings(&place)
                .map(|p| adapter::kerosene_status(&p))
                .filter(|p| fresh(p, since))
                .and_then(|p| super::read_capped(&p, 64 * 1024))
                .map(|t| adapter::lobby_status(&t))
        })
        .flatten();
    let mut texts: Vec<String> = Vec::new();
    match a.host {
        HostMethod::InGameLog => texts.extend(
            adapter::vice_link_logs(&place)
                .into_iter()
                .filter(|p| fresh(p, since))
                .filter_map(|p| super::read_tail(&p, LOG_TAIL)),
        ),
        HostMethod::SixmServer => texts.extend(
            adapter::sixm_logs(&place, since)
                .into_iter()
                .filter(|p| fresh(p, since))
                .filter_map(|p| super::read_tail(&p, LOG_TAIL)),
        ),
        HostMethod::InGameStatus | HostMethod::OwnServer => {}
    }
    let mut outcome = pairs::judge(
        a,
        lines
            .iter()
            .map(String::as_str)
            .chain(texts.iter().flat_map(|t| t.lines())),
        status.as_ref(),
    );
    if s.connected && outcome != Outcome::Worked {
        outcome = Outcome::Worked;
    }
    let offer = match outcome {
        Outcome::Worked => {
            let _ = pairs::record(
                &s.port_key,
                a.id,
                Pair {
                    port: s.port_version.clone(),
                    version: s.mod_version.clone(),
                    at: super::now(),
                },
            );
            None
        }
        Outcome::NotLoaded | Outcome::NoConnection => pairs::offer(
            &s.port_key,
            a.id,
            &s.port_version,
            &s.mod_version,
            s.port_previous.as_deref(),
            s.mod_previous.as_deref(),
        ),
        Outcome::Unknown => None,
    };
    let restored = put_back(&s);
    *LAST.lock().unwrap() = Some(Last {
        repo: repo.to_owned(),
        mod_id: a.id.to_owned(),
        outcome,
        offer,
        restored,
        at: super::now(),
    });
    roll_forward_due(repo);
    if s.hosting {
        end();
    } else {
        update(|now| {
            if now.id == s.id {
                now.game_over = true;
                now.connected = false;
            }
        });
    }
}

fn roll_forward_due(repo: &str) {
    let mut after = RESTORE_AFTER.lock().unwrap();
    if after.as_ref().is_some_and(|n| n.repo == repo) {
        *NEWEST.lock().unwrap() = after.take();
    }
}

pub(crate) fn restore_after(newest: Newest) {
    *RESTORE_AFTER.lock().unwrap() = Some(newest);
}

pub(crate) fn take_newest(repo: &str) -> Option<Newest> {
    let mut newest = NEWEST.lock().unwrap();
    if newest.as_ref().is_some_and(|n| n.repo == repo) {
        newest.take()
    } else {
        None
    }
}

pub(crate) fn last() -> Option<Last> {
    LAST.lock().unwrap().clone()
}

pub(crate) fn clear_last() {
    *LAST.lock().unwrap() = None;
    repaint();
}

fn adapter_view(a: &Adapter) -> Value {
    json!({
        "id": a.id,
        "name": a.name,
        "story": a.story,
        "wants": a.wants,
        "host": a.host,
        "auto_join": a.auto_join,
        "automatic": a.automatic(),
        "reach": a.reach,
        "host_port": a.host_port,
        "verified": a.verified.iter().map(|f| super::ready::invite_family(*f)).collect::<Vec<_>>(),
        "warning": a.warning,
        "link": !a.link.is_empty(),
        "paste": a.paste,
        "max_players": a.max_players,
        "in_catalog": a.in_catalog(),
    })
}

pub(crate) fn adapters_view() -> Value {
    Value::Array(adapter::ADAPTERS.iter().map(adapter_view).collect())
}

pub(crate) fn invite_text(invite: &Invite, cars: &[crate::car_notes::CarNote]) -> Option<String> {
    let text = invite::encode(invite).ok()?;
    let room = invite::MAX_TEXT.saturating_sub(text.len() + 1);
    Some(match crate::car_notes::encode(cars, room) {
        Some(block) => format!("{text} {block}"),
        None => text,
    })
}

pub(crate) fn session_view(s: &Session) -> Value {
    let invite = invite_of(s);
    let text = invite
        .as_ref()
        .and_then(|i| invite_text(i, if s.hosting { &s.base.cars } else { &[] }));
    let server = (s.hosting && s.adapter.host == HostMethod::SixmServer).then(host::state);
    let host_line = server
        .as_ref()
        .filter(|st| !st.fingerprint.is_empty() && st.port != 0)
        .map(|st| format!("join 127.0.0.1:{} {}", st.port, st.fingerprint));
    json!({
        "id": s.id,
        "repo": s.repo,
        "hosting": s.hosting,
        "adapter": adapter_view(s.adapter),
        "invite": text,
        "line": s.token.as_ref().map(Token::line),
        "password": if s.hosting { Some(s.password.clone()).filter(|p| !p.is_empty()) } else { s.token.as_ref().and_then(Token::password).map(str::to_owned) },
        "auto": s.token.as_ref().is_some_and(|t| s.adapter.joins_by_itself(t)),
        "host_line": host_line,
        "server": server,
        "players": s.players,
        "count": s.count,
        "connected": s.connected,
        "armed": s.armed.is_some(),
        "playing": s.playing(),
        "game_over": s.game_over,
        "note": s.note,
        "switched": s.switched,
        "base": {
            "version": s.base.version,
            "protocol": s.base.protocol,
            "game": s.base.game,
            "family": s.base.family,
            "host": s.base.host,
            "mods": s.base.mods.len(),
            "cars": s.base.cars.len(),
        },
        "discord": {
            "listening": crate::discord::listening(),
            "fits": invite.as_ref().and_then(invite::secret).is_some(),
        },
    })
}

pub(crate) fn view() -> Value {
    changed_quietly();
    let inbox = INBOX.lock().unwrap();
    json!({
        "session": current().as_ref().map(session_view),
        "last": last(),
        "discord_join": inbox.join.is_some(),
        "requests": inbox.requests.iter().map(|(id, name)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
        "newest": NEWEST.lock().unwrap().clone(),
        "adapters": adapters_view(),
        "listed_only": adapter::LISTED_ONLY.iter().map(|(name, why)| json!({ "name": name, "why": why })).collect::<Vec<_>>(),
    })
}

fn changed_quietly() {
    refresh_server();
}

pub(crate) fn badge() -> Value {
    let inbox = INBOX.lock().unwrap();
    let s = current();
    json!({
        "session": s.as_ref().map(|s| json!({ "repo": s.repo, "mod": s.adapter.id, "hosting": s.hosting, "count": s.count, "ready": s.token.is_some() })),
        "discord_join": inbox.join.is_some(),
        "requests": inbox.requests.len(),
        "last": last().map(|l| l.offer.is_some()),
        "newest": NEWEST.lock().unwrap().as_ref().map(|n| n.repo.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kerosene_session(dir: &std::path::Path) -> Session {
        let mut s = Session::new(
            "owner/port",
            "larp-1",
            adapter::by_id("keroseneMulti").unwrap(),
            false,
        );
        s.token = Some(Token::Lobby {
            code: "ABC234".into(),
        });
        s.place = PlaceData {
            local: None,
            mods: vec![dir.to_path_buf()],
            files: vec![dir.join("Multi.asi")],
        };
        s
    }

    #[test]
    fn a_session_arms_one_launch_writes_its_join_and_undoes_it_when_the_game_closes() {
        let dir = super::super::store().join("session-kerosene");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Multi")).unwrap();
        std::fs::write(dir.join("Multi.asi"), b"MZ").unwrap();
        let settings = dir.join("Multi").join("settings.ini");
        std::fs::write(&settings, "enabled=0\nlobby_code=\n").unwrap();
        begin(kerosene_session(&dir));
        let mut game = Command::new("larp.exe");
        assert_eq!(
            on_launch("owner/port", &mut game, false),
            None,
            "not armed yet"
        );
        assert!(arm("owner/port"));
        assert!(!arm("other/port"));
        assert_eq!(on_launch("other/port", &mut game, false), None);
        let line = on_launch("owner/port", &mut game, false).unwrap();
        assert!(line.contains("by itself"), "{line}");
        let text = std::fs::read_to_string(&settings).unwrap();
        assert!(text.contains("lobby_code=ABC234") && text.contains("enabled=1"));
        assert_eq!(
            on_launch("owner/port", &mut game, false),
            None,
            "one launch only"
        );
        std::fs::write(
            dir.join("Multi").join("status.ini"),
            "state=connected\nrole=client\ncode=ABC234\nplayers=2\n",
        )
        .unwrap();
        on_game_closed("owner/port", &[]);
        assert_eq!(
            std::fs::read_to_string(&settings).unwrap(),
            "enabled=0\nlobby_code=\n"
        );
        assert_eq!(last().unwrap().outcome, Outcome::Worked);
        assert!(current().unwrap().game_over);
        let view = view();
        assert_eq!(view["session"]["adapter"]["id"], "keroseneMulti");
        assert_eq!(view["session"]["line"], "ABC234");
        assert!(view["session"]["invite"]
            .as_str()
            .unwrap()
            .starts_with(invite::PREFIX));
        end();
        assert!(current().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_party_is_the_same_for_everyone_with_the_same_token() {
        let a = Token::Lobby {
            code: "ABC234".into(),
        };
        let b = Token::Lobby {
            code: "ABC235".into(),
        };
        assert_eq!(party_id(&a), party_id(&a.clone()));
        assert_ne!(party_id(&a), party_id(&b));
        assert_eq!(party_id(&a).len(), 16);
    }

    fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
        let at = text.find(start).unwrap();
        let rest = &text[at..];
        &rest[..rest.find(end).unwrap()]
    }

    #[test]
    fn the_story_goes_in_before_the_join_and_both_are_undone_after_the_game() {
        let source = include_str!("../launcher.rs").replace("\r\n", "\n");
        let play = between(&source, "\nfn play(\n", "\nfn play_through_vice_mods(");
        let pos = |needle: &str| {
            play.find(needle)
                .unwrap_or_else(|| panic!("play() lost {needle}"))
        };
        let story_in = pos("save_guard::story_in(");
        let join = pos("crate::online::session::on_launch(&p.repo, &mut c,");
        let start = pos("run_with(job, ctx, &mut c, spawned)");
        let story_out = pos("save_guard::story_out(");
        assert!(story_in < join && join < start && start < story_out);
        let standalone = pos("crate::online::session::on_launch(&p.repo, &mut command, false)");
        assert!(standalone < pos("run_with(job, ctx, &mut command, |pid| {"));
        let job = between(&source, "Kind::Play(choice) => {", "let agility_in_place");
        let played = job
            .find("play(&job, &ctx, &p, &mut launch, choice)")
            .unwrap();
        let closed = job.find("crate::online::session::on_game_closed(").unwrap();
        assert!(played < closed);
    }

    #[test]
    fn the_invite_carries_the_hosts_cars_beside_it_and_still_reads_alone() {
        use crate::car_notes::{self, CarNote};
        let invite = Invite {
            game_mod: "keroseneMulti",
            protocol: "p1".into(),
            version: "1.2.0".into(),
            token: Token::Lobby {
                code: "ABC234".into(),
            },
            game: "1.0.2.1".into(),
            family: "larp".into(),
            host: "Host".into(),
            mods: Vec::new(),
        };
        let cars = vec![CarNote {
            car: "adder".into(),
            name: "لمبو".into(),
            latin: String::new(),
            link: "https://e.com/a".into(),
        }];
        let text = invite_text(&invite, &cars).unwrap();
        assert_eq!(invite::parse_any(&text).unwrap().invite, invite);
        assert_eq!(car_notes::find(&text), cars);
        let plain = invite_text(&invite, &[]).unwrap();
        assert!(!plain.contains(car_notes::PREFIX));
        assert_eq!(invite::parse_any(&plain).unwrap().invite, invite);
        let many: Vec<CarNote> = (0..20)
            .map(|i| CarNote {
                car: format!("car{i}"),
                name: "ب".repeat(40),
                latin: "x".repeat(40),
                link: format!("https://example.com/{}", "a".repeat(200)),
            })
            .collect();
        let full = invite_text(&invite, &many).unwrap();
        assert!(full.len() <= invite::MAX_TEXT);
        assert_eq!(invite::parse_any(&full).unwrap().invite, invite);
        let found = car_notes::find(&full);
        assert!(!found.is_empty() && found.len() < many.len());
        assert_eq!(found[..], many[..found.len()]);
    }
}
