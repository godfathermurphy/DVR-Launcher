use std::io::{self, Read, Write};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::brand;

const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;
const MAX_FRAME: usize = 1 << 20;
const REPLY_WAIT: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_secs(20);
const RESEND: Duration = Duration::from_secs(60);
const LINE_MAX: usize = 120;
const POLL: Duration = Duration::from_secs(1);
const SECRET_MAX: usize = 128;
const JOIN_ARG: &str = "--discord-join";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Party {
    pub id: String,
    pub size: (u32, u32),
    pub secret: Option<String>,
    pub details: String,
    pub state: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    Join(String),
    Request { user: String, name: String },
}

static ON_EVENT: std::sync::OnceLock<fn(Event)> = std::sync::OnceLock::new();

pub(crate) fn on_event(handler: fn(Event)) {
    let _ = ON_EVENT.set(handler);
}

fn deliver(event: Event) {
    if let Some(handler) = ON_EVENT.get() {
        handler(event);
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Doing {
    Launcher,
    Playing { name: Option<String>, since: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Show {
    Full,
    Port,
    Game,
    Launcher,
}

impl Show {
    pub(crate) fn from_name(name: &str) -> Show {
        match name {
            "port" => Show::Port,
            "game" => Show::Game,
            "launcher" => Show::Launcher,
            _ => Show::Full,
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Show::Full => "full",
            Show::Port => "port",
            Show::Game => "game",
            Show::Launcher => "launcher",
        }
    }

    fn app_id(self) -> &'static str {
        match self {
            Show::Launcher => brand::DISCORD_LAUNCHER_ID,
            _ => brand::DISCORD_APP_ID.trim(),
        }
    }
}

struct State {
    on: bool,
    show: Show,
    doing: Doing,
    started: bool,
    party: Option<Party>,
    answers: Vec<(String, bool)>,
    joining: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    on: false,
    show: Show::Full,
    doing: Doing::Launcher,
    started: false,
    party: None,
    answers: Vec::new(),
    joining: false,
});
static WAKE: Condvar = Condvar::new();

pub(crate) fn available() -> bool {
    !brand::DISCORD_APP_ID.trim().is_empty()
}

pub(crate) fn launched_for_join() -> bool {
    std::env::args().any(|a| a == JOIN_ARG)
}

pub(crate) fn configure(on: bool, show: &str) {
    if !available() {
        return;
    }
    if on {
        register_launch();
    }
    let mut state = STATE.lock().unwrap();
    state.on = on;
    state.show = Show::from_name(show);
    state.joining = state.joining || launched_for_join();
    if (on || state.joining) && !state.started {
        state.started = true;
        std::thread::Builder::new()
            .name("discord".into())
            .spawn(worker)
            .ok();
    }
    WAKE.notify_all();
}

pub(crate) fn playing(listed_name: Option<&str>, since: u64) {
    set(Doing::Playing {
        name: listed_name.map(str::to_owned),
        since,
    });
}

pub(crate) fn stopped_playing() {
    set(Doing::Launcher);
}

pub(crate) fn party(party: Option<Party>) {
    let mut state = STATE.lock().unwrap();
    if state.party != party {
        state.party = party;
        WAKE.notify_all();
    }
}

pub(crate) fn answer(user: &str, accept: bool) {
    if !user_id(user) {
        return;
    }
    let mut state = STATE.lock().unwrap();
    state.answers.push((user.to_owned(), accept));
    WAKE.notify_all();
}

pub(crate) fn listening() -> bool {
    let state = STATE.lock().unwrap();
    state.started && (state.on || state.joining)
}

fn user_id(text: &str) -> bool {
    (1..=24).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit())
}

fn app_for(doing: &Doing, show: Show, party: bool) -> &'static str {
    if party || matches!(doing, Doing::Launcher) {
        brand::DISCORD_LAUNCHER_ID
    } else {
        show.app_id()
    }
}

fn set(doing: Doing) {
    let mut state = STATE.lock().unwrap();
    if state.doing != doing {
        state.doing = doing;
        WAKE.notify_all();
    }
}

fn worker() {
    let mut link: Option<(Link, &'static str)> = None;
    let mut shown: Option<(String, Instant)> = None;
    let mut failed: Option<Instant> = None;
    loop {
        let (on, joining, show, doing, party, answers) = {
            let mut state = STATE.lock().unwrap();
            let answers = std::mem::take(&mut state.answers);
            (
                state.on,
                state.joining,
                state.show,
                state.doing.clone(),
                state.party.clone(),
                answers,
            )
        };
        let wanted = if on {
            match &party {
                Some(p) => Some(party_activity(&doing, p)),
                None => activity(&doing, show),
            }
        } else {
            None
        };
        let app = app_for(&doing, show, party.is_some() && on);
        let listen = (on || joining) && app == brand::DISCORD_LAUNCHER_ID;
        if link.as_ref().is_some_and(|(_, linked)| *linked != app) {
            if let Some((mut l, _)) = link.take() {
                let _ = l.set_activity(None);
            }
            shown = None;
        }
        let retry = failed.is_none_or(|at| at.elapsed() >= RETRY);
        if link.is_none() && (wanted.is_some() || listen) && retry {
            link = Link::connect(app).map(|mut l| {
                if app == brand::DISCORD_LAUNCHER_ID {
                    let _ = l.subscribe();
                }
                (l, app)
            });
            failed = link.is_none().then(Instant::now);
        }
        if let Some((l, _)) = link.as_mut() {
            let mut step = || -> io::Result<()> {
                for (user, accept) in &answers {
                    l.answer(user, *accept)?;
                }
                match &wanted {
                    Some(w) => {
                        let text = w.to_string();
                        let due = shown
                            .as_ref()
                            .is_none_or(|(last, at)| *last != text || at.elapsed() >= RESEND);
                        if due {
                            l.set_activity(Some(w))?;
                            shown = Some((text, Instant::now()));
                        }
                    }
                    None if shown.is_some() => {
                        l.set_activity(None)?;
                        shown = None;
                    }
                    None => {}
                }
                while let Some(event) = l.poll()? {
                    deliver(event);
                }
                Ok(())
            };
            if step().is_err() {
                link = None;
                shown = None;
                failed = Some(Instant::now());
            }
        }
        if !(on || joining) {
            if let Some((mut l, _)) = link.take() {
                let _ = l.set_activity(None);
            }
            shown = None;
        } else if link.as_ref().is_some_and(|_| wanted.is_none() && !listen) {
            link = None;
        }
        let wait = if link.is_some() { POLL } else { RETRY };
        let state = STATE.lock().unwrap();
        let _ = WAKE
            .wait_timeout_while(state, wait, |s| {
                s.on == on
                    && s.show == show
                    && s.doing == doing
                    && s.party == party
                    && s.answers.is_empty()
            })
            .unwrap();
    }
}

fn party_activity(doing: &Doing, party: &Party) -> Value {
    let mut value = json!({
        "details": cut(&party.details),
        "state": cut(&party.state),
        "party": { "id": party.id, "size": [party.size.0.max(1), party.size.1.max(party.size.0).max(1)] },
        "assets": { "small_image": brand::DISCORD_BADGE, "small_text": brand::NAME },
        "instance": false,
    });
    if let Doing::Playing { since, .. } = doing {
        value["timestamps"] = json!({ "start": since });
    }
    if let Some(secret) = party.secret.as_ref().filter(|s| s.len() <= SECRET_MAX) {
        value["secrets"] = json!({ "join": secret });
    }
    value
}

pub(crate) fn event_of(frame: &Value) -> Option<Event> {
    if frame["cmd"] != "DISPATCH" {
        return None;
    }
    let data = &frame["data"];
    match frame["evt"].as_str()? {
        "ACTIVITY_JOIN" => {
            let secret = data["secret"].as_str()?;
            (secret.len() <= SECRET_MAX && secret.is_ascii())
                .then(|| Event::Join(secret.to_owned()))
        }
        "ACTIVITY_JOIN_REQUEST" => {
            let user = &data["user"];
            let id = user["id"].as_str()?;
            if !user_id(id) {
                return None;
            }
            let name: String = user["global_name"]
                .as_str()
                .or_else(|| user["username"].as_str())
                .unwrap_or("")
                .chars()
                .filter(|c| !c.is_control())
                .take(32)
                .collect();
            Some(Event::Request {
                user: id.to_owned(),
                name,
            })
        }
        _ => None,
    }
}

#[cfg(windows)]
fn register_launch() {
    static DONE: std::sync::Once = std::sync::Once::new();
    DONE.call_once(|| {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let exe = exe.to_string_lossy().into_owned();
        let key = format!(r"Software\Classes\discord-{}", brand::DISCORD_LAUNCHER_ID);
        let command = launch_command(&exe);
        let open = format!(r"{key}\shell\open\command");
        if crate::platform::registry_string(false, &open, None).as_deref() == Some(command.as_str())
        {
            return;
        }
        let entries = [
            (
                key.clone(),
                None,
                format!("URL:Run game {} protocol", brand::DISCORD_LAUNCHER_ID),
            ),
            (key.clone(), Some("URL Protocol"), String::new()),
            (format!(r"{key}\DefaultIcon"), None, exe.clone()),
            (open, None, command),
        ];
        for (sub, name, value) in entries {
            set_value(&sub, name, &value);
        }
    });
}

#[cfg(windows)]
fn set_value(sub: &str, name: Option<&str>, value: &str) {
    use windows_sys::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (sub, data) = (wide(sub), wide(value));
    let name = name.map(wide);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            sub.as_ptr(),
            name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()),
            REG_SZ,
            data.as_ptr().cast(),
            (data.len() * 2) as u32,
        );
    }
}

#[cfg(not(windows))]
fn register_launch() {}

#[cfg(any(windows, test))]
fn launch_command(exe: &str) -> String {
    format!("\"{exe}\" {JOIN_ARG}")
}

fn activity(doing: &Doing, show: Show) -> Option<Value> {
    let Doing::Playing { name, since } = doing else {
        return None;
    };
    let mut value = json!({ "timestamps": { "start": since } });
    let port = name.as_deref().map(cut);
    match show {
        Show::Full => {
            if let Some(port) = port {
                value["details"] = json!(port);
            }
            value["state"] = json!(brand::NAME);
            value["assets"] = json!({
                "small_image": brand::DISCORD_BADGE,
                "small_text": brand::NAME,
            });
        }
        Show::Port => {
            if let Some(port) = port {
                value["details"] = json!(port);
            }
        }
        Show::Game => {}
        Show::Launcher => {
            value["details"] = json!(brand::NAME);
        }
    }
    Some(value)
}

fn cut(text: &str) -> String {
    text.chars().take(LINE_MAX).collect()
}

fn encode(op: u32, body: &str) -> Vec<u8> {
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(body.as_bytes());
    frame
}

fn decode_header(head: [u8; 8]) -> io::Result<(u32, usize)> {
    let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    Ok((op, len))
}

struct Link {
    stream: Box<dyn crate::platform::IpcStream>,
    sent: u64,
    events: std::collections::VecDeque<Event>,
}

impl Link {
    fn connect(app_id: &str) -> Option<Link> {
        (0..10).find_map(|index| {
            let stream = crate::platform::discord_ipc(index, REPLY_WAIT)?;
            Link::handshake(stream, app_id).ok()
        })
    }

    fn handshake(stream: Box<dyn crate::platform::IpcStream>, app_id: &str) -> io::Result<Link> {
        let mut link = Link {
            stream,
            sent: 0,
            events: std::collections::VecDeque::new(),
        };
        link.send(HANDSHAKE, &json!({ "v": 1, "client_id": app_id }))?;
        link.frame()?;
        Ok(link)
    }

    fn command(&mut self, cmd: &str, args: Value, evt: Option<&str>) -> io::Result<Value> {
        self.sent += 1;
        let mut command = json!({
            "cmd": cmd,
            "args": args,
            "nonce": format!("{}-{}", std::process::id(), self.sent),
        });
        if let Some(evt) = evt {
            command["evt"] = json!(evt);
        }
        self.send(FRAME, &command)?;
        self.reply()
    }

    fn set_activity(&mut self, activity: Option<&Value>) -> io::Result<()> {
        let mut args = json!({ "pid": std::process::id() });
        if let Some(activity) = activity {
            args["activity"] = activity.clone();
        }
        self.command("SET_ACTIVITY", args, None).map(drop)
    }

    fn subscribe(&mut self) -> io::Result<()> {
        for evt in ["ACTIVITY_JOIN", "ACTIVITY_JOIN_REQUEST"] {
            self.command("SUBSCRIBE", json!({}), Some(evt))?;
        }
        Ok(())
    }

    fn answer(&mut self, user: &str, accept: bool) -> io::Result<()> {
        let cmd = if accept {
            "SEND_ACTIVITY_JOIN_INVITE"
        } else {
            "CLOSE_ACTIVITY_REQUEST"
        };
        self.command(cmd, json!({ "user_id": user }), None)
            .map(drop)
    }

    fn poll(&mut self) -> io::Result<Option<Event>> {
        loop {
            if let Some(event) = self.events.pop_front() {
                return Ok(Some(event));
            }
            let mut head = [0u8; 8];
            match self.stream.read(&mut head[..1]) {
                Ok(0) => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "closed by Discord",
                    ))
                }
                Ok(_) => {}
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                    ) =>
                {
                    return Ok(None)
                }
                Err(e) => return Err(e),
            }
            self.stream.read_exact(&mut head[1..])?;
            if let Some(event) = self.body(head)?.as_ref().and_then(event_of) {
                self.events.push_back(event);
            }
        }
    }

    fn reply(&mut self) -> io::Result<Value> {
        loop {
            let frame = self.frame()?;
            if frame["cmd"] == "DISPATCH" {
                if let Some(event) = event_of(&frame) {
                    self.events.push_back(event);
                }
                continue;
            }
            if frame["evt"] == "ERROR" {
                return Err(io::Error::other(
                    frame["data"]["message"]
                        .as_str()
                        .unwrap_or("Discord refused")
                        .to_owned(),
                ));
            }
            return Ok(frame);
        }
    }

    fn send(&mut self, op: u32, body: &Value) -> io::Result<()> {
        self.stream.write_all(&encode(op, &body.to_string()))?;
        self.stream.flush()
    }

    fn frame(&mut self) -> io::Result<Value> {
        loop {
            let mut head = [0u8; 8];
            self.stream.read_exact(&mut head)?;
            if let Some(frame) = self.body(head)? {
                return Ok(frame);
            }
        }
    }

    fn body(&mut self, head: [u8; 8]) -> io::Result<Option<Value>> {
        let (op, len) = decode_header(head)?;
        let mut body = vec![0u8; len];
        self.stream.read_exact(&mut body)?;
        match op {
            CLOSE => Err(io::Error::new(
                io::ErrorKind::ConnectionAborted,
                "closed by Discord",
            )),
            PING => {
                let body = String::from_utf8_lossy(&body).into_owned();
                self.stream.write_all(&encode(PONG, &body))?;
                self.stream.flush()?;
                Ok(None)
            }
            _ => Ok(Some(serde_json::from_slice(&body).unwrap_or(Value::Null))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex as StdMutex};

    struct FakeDiscord {
        answers: io::Cursor<Vec<u8>>,
        written: Arc<StdMutex<Vec<u8>>>,
    }

    impl Read for FakeDiscord {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.answers.read(buf)
        }
    }

    impl Write for FakeDiscord {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.written.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn fake(
        answers: &[(u32, &str)],
    ) -> (Box<dyn crate::platform::IpcStream>, Arc<StdMutex<Vec<u8>>>) {
        let bytes = answers
            .iter()
            .flat_map(|(op, body)| encode(*op, body))
            .collect();
        let written = Arc::new(StdMutex::new(Vec::new()));
        let stream = FakeDiscord {
            answers: io::Cursor::new(bytes),
            written: written.clone(),
        };
        (Box::new(stream), written)
    }

    fn frames(bytes: &[u8]) -> Vec<(u32, Value)> {
        let mut out = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            let (op, len) = decode_header(rest[..8].try_into().unwrap()).unwrap();
            out.push((op, serde_json::from_slice(&rest[8..8 + len]).unwrap()));
            rest = &rest[8 + len..];
        }
        out
    }

    #[test]
    fn a_frame_is_its_kind_and_length_little_endian_then_the_json() {
        let frame = encode(FRAME, r#"{"a":1}"#);
        assert_eq!(&frame[..4], &[1, 0, 0, 0]);
        assert_eq!(&frame[4..8], &[7, 0, 0, 0]);
        assert_eq!(&frame[8..], br#"{"a":1}"#);
        assert_eq!(
            decode_header(frame[..8].try_into().unwrap()).unwrap(),
            (FRAME, 7)
        );
    }

    #[test]
    fn an_oversized_frame_is_refused() {
        let mut head = [0u8; 8];
        head[4..].copy_from_slice(&((MAX_FRAME as u32) + 1).to_le_bytes());
        assert!(decode_header(head).is_err());
    }

    #[test]
    fn the_handshake_sends_the_app_id_and_reads_ready() {
        let (stream, written) = fake(&[(FRAME, r#"{"evt":"READY"}"#)]);
        Link::handshake(stream, "123456789012345678").unwrap();
        let sent = frames(&written.lock().unwrap());
        assert_eq!(
            sent,
            vec![(
                HANDSHAKE,
                json!({ "v": 1, "client_id": "123456789012345678" })
            )]
        );
    }

    #[test]
    fn a_close_frame_ends_the_connection() {
        let (stream, _) = fake(&[(CLOSE, r#"{"code":4000,"message":"Invalid Client ID"}"#)]);
        assert!(Link::handshake(stream, "x").is_err());
    }

    #[test]
    fn set_activity_sends_the_pid_and_activity_and_answers_pings() {
        let (stream, written) = fake(&[
            (FRAME, r#"{"evt":"READY"}"#),
            (PING, r#"{"p":1}"#),
            (FRAME, r#"{"cmd":"SET_ACTIVITY"}"#),
            (FRAME, r#"{"cmd":"SET_ACTIVITY"}"#),
        ]);
        let mut link = Link::handshake(stream, "1").unwrap();
        let shown = activity(
            &Doing::Playing {
                name: None,
                since: 1,
            },
            Show::Full,
        )
        .unwrap();
        link.set_activity(Some(&shown)).unwrap();
        link.set_activity(None).unwrap();
        let sent = frames(&written.lock().unwrap());
        assert_eq!(sent.len(), 4);
        let (op, set) = &sent[1];
        assert_eq!(*op, FRAME);
        assert_eq!(set["cmd"], "SET_ACTIVITY");
        assert_eq!(set["args"]["pid"], std::process::id());
        assert_eq!(set["args"]["activity"], shown);
        assert_eq!(sent[2], (PONG, json!({ "p": 1 })));
        assert!(sent[3].1["args"].get("activity").is_none());
        assert_ne!(set["nonce"], sent[3].1["nonce"]);
    }

    #[test]
    fn the_activity_shows_only_while_playing_in_english_as_chosen() {
        let playing = |name: Option<&str>| Doing::Playing {
            name: name.map(str::to_owned),
            since: 1_800_000_000,
        };
        assert_eq!(activity(&Doing::Launcher, Show::Full), None);
        let full = activity(&playing(Some("VIctory")), Show::Full).unwrap();
        assert_eq!(full["details"], "VIctory");
        assert_eq!(full["state"], brand::NAME);
        assert_eq!(full["timestamps"]["start"], 1_800_000_000u64);
        assert_eq!(full["assets"]["small_image"], brand::DISCORD_BADGE);
        let port = activity(&playing(Some("VIctory")), Show::Port).unwrap();
        assert_eq!(port["details"], "VIctory");
        assert!(port.get("state").is_none() && port.get("assets").is_none());
        let game = activity(&playing(Some("VIctory")), Show::Game).unwrap();
        assert!(game.get("details").is_none() && game.get("state").is_none());
        let launcher = activity(&playing(Some("VIctory")), Show::Launcher).unwrap();
        assert_eq!(launcher["details"], brand::NAME);
        assert_ne!(Show::Launcher.app_id(), Show::Game.app_id());
        let custom = activity(&playing(None), Show::Full).unwrap();
        assert!(custom.get("details").is_none());
        let long = activity(&playing(Some(&"x".repeat(500))), Show::Port).unwrap();
        assert_eq!(long["details"].as_str().unwrap().chars().count(), LINE_MAX);
        for name in ["full", "port", "game", "launcher"] {
            assert_eq!(Show::from_name(name).name(), name);
        }
        assert_eq!(Show::from_name("anything"), Show::Full);
    }

    struct Quiet(io::Cursor<Vec<u8>>, Arc<StdMutex<Vec<u8>>>);

    impl Read for Quiet {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.0.read(buf)? {
                0 => Err(io::ErrorKind::TimedOut.into()),
                n => Ok(n),
            }
        }
    }

    impl Write for Quiet {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.1.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn quiet(answers: &[(u32, &str)]) -> (Link, Arc<StdMutex<Vec<u8>>>) {
        let bytes = answers
            .iter()
            .flat_map(|(op, body)| encode(*op, body))
            .collect();
        let written = Arc::new(StdMutex::new(Vec::new()));
        let stream = Quiet(io::Cursor::new(bytes), written.clone());
        let link = Link::handshake(Box::new(stream), "1").unwrap();
        (link, written)
    }

    #[test]
    fn joins_are_subscribed_and_a_join_or_a_request_arrives_as_an_event() {
        let join = r#"{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN","data":{"secret":"DVRJ1.abc.def"}}"#;
        let (mut link, written) = quiet(&[
            (FRAME, r#"{"cmd":"DISPATCH","evt":"READY"}"#),
            (
                FRAME,
                r#"{"cmd":"SUBSCRIBE","data":{"evt":"ACTIVITY_JOIN"}}"#,
            ),
            (FRAME, join),
            (
                FRAME,
                r#"{"cmd":"SUBSCRIBE","data":{"evt":"ACTIVITY_JOIN_REQUEST"}}"#,
            ),
            (PING, r#"{"p":2}"#),
            (
                FRAME,
                r#"{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN_REQUEST","data":{"user":{"id":"80351110224678912","username":"friend","global_name":"Friend\u0007"}}}"#,
            ),
        ]);
        link.subscribe().unwrap();
        assert_eq!(
            link.poll().unwrap(),
            Some(Event::Join("DVRJ1.abc.def".into()))
        );
        assert_eq!(
            link.poll().unwrap(),
            Some(Event::Request {
                user: "80351110224678912".into(),
                name: "Friend".into()
            })
        );
        assert_eq!(link.poll().unwrap(), None);
        let sent = frames(&written.lock().unwrap());
        assert_eq!(sent[1].1["cmd"], "SUBSCRIBE");
        assert_eq!(sent[1].1["evt"], "ACTIVITY_JOIN");
        assert_eq!(sent[2].1["evt"], "ACTIVITY_JOIN_REQUEST");
        assert_eq!(sent[3], (PONG, json!({ "p": 2 })));
    }

    #[test]
    fn a_request_is_answered_by_the_user_id_only() {
        let (mut link, written) = quiet(&[
            (FRAME, r#"{"evt":"READY"}"#),
            (FRAME, r#"{"cmd":"SEND_ACTIVITY_JOIN_INVITE"}"#),
            (FRAME, r#"{"cmd":"CLOSE_ACTIVITY_REQUEST"}"#),
            (
                FRAME,
                r#"{"cmd":"SET_ACTIVITY","evt":"ERROR","data":{"code":4000,"message":"bad"}}"#,
            ),
        ]);
        link.answer("42", true).unwrap();
        link.answer("43", false).unwrap();
        assert!(link.set_activity(None).is_err());
        let sent = frames(&written.lock().unwrap());
        assert_eq!(sent[1].1["cmd"], "SEND_ACTIVITY_JOIN_INVITE");
        assert_eq!(sent[1].1["args"], json!({ "user_id": "42" }));
        assert_eq!(sent[2].1["cmd"], "CLOSE_ACTIVITY_REQUEST");
        assert_eq!(sent[2].1["args"], json!({ "user_id": "43" }));
    }

    #[test]
    fn an_open_session_shows_its_party_and_join_secret_under_dvrs_own_app() {
        let party = Party {
            id: "a1b2c3".into(),
            size: (2, 6),
            secret: Some("DVRJ1.abc.def".into()),
            details: "Playing with friends".into(),
            state: "Vice Link".into(),
        };
        let playing = Doing::Playing {
            name: None,
            since: 7,
        };
        let shown = party_activity(&playing, &party);
        assert_eq!(shown["party"], json!({ "id": "a1b2c3", "size": [2, 6] }));
        assert_eq!(shown["secrets"], json!({ "join": "DVRJ1.abc.def" }));
        assert_eq!(shown["timestamps"]["start"], 7);
        assert_eq!(shown["instance"], false);
        let long = Party {
            secret: Some("x".repeat(SECRET_MAX + 1)),
            size: (9, 2),
            ..party.clone()
        };
        let idle = party_activity(&Doing::Launcher, &long);
        assert!(idle.get("secrets").is_none() && idle.get("timestamps").is_none());
        assert_eq!(idle["party"]["size"], json!([9, 9]));
        assert_eq!(
            app_for(&playing, Show::Full, true),
            brand::DISCORD_LAUNCHER_ID
        );
        assert_eq!(app_for(&playing, Show::Game, false), Show::Game.app_id());
        assert_eq!(
            app_for(&Doing::Launcher, Show::Game, false),
            brand::DISCORD_LAUNCHER_ID
        );
        assert_eq!(
            launch_command(r"C:\Apps\DVR Launcher\DVR-Launcher.exe"),
            r#""C:\Apps\DVR Launcher\DVR-Launcher.exe" --discord-join"#
        );
    }

    #[test]
    fn only_well_formed_events_are_taken() {
        let event = |text: &str| event_of(&serde_json::from_str(text).unwrap());
        assert_eq!(
            event(r#"{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN","data":{"secret":"s"}}"#),
            Some(Event::Join("s".into()))
        );
        let long = format!(
            r#"{{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN","data":{{"secret":"{}"}}}}"#,
            "x".repeat(SECRET_MAX + 1)
        );
        assert_eq!(event(&long), None);
        assert_eq!(
            event(
                r#"{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN_REQUEST","data":{"user":{"id":"12ab"}}}"#
            ),
            None
        );
        assert_eq!(
            event(r#"{"cmd":"SET_ACTIVITY","evt":"ACTIVITY_JOIN","data":{"secret":"s"}}"#),
            None
        );
        assert_eq!(event(r#"{"cmd":"DISPATCH","evt":"READY"}"#), None);
        assert!(user_id("80351110224678912") && !user_id("") && !user_id("1 2"));
    }
}
