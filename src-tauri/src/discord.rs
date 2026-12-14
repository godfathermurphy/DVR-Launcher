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
}

static STATE: Mutex<State> = Mutex::new(State {
    on: false,
    show: Show::Full,
    doing: Doing::Launcher,
    started: false,
});
static WAKE: Condvar = Condvar::new();

pub(crate) fn available() -> bool {
    !brand::DISCORD_APP_ID.trim().is_empty()
}

pub(crate) fn configure(on: bool, show: &str) {
    if !available() {
        return;
    }
    let mut state = STATE.lock().unwrap();
    state.on = on;
    state.show = Show::from_name(show);
    if on && !state.started {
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

fn set(doing: Doing) {
    let mut state = STATE.lock().unwrap();
    if state.doing != doing {
        state.doing = doing;
        WAKE.notify_all();
    }
}

fn worker() {
    let mut link: Option<(Link, Show)> = None;
    let mut shown: Option<(String, Instant)> = None;
    loop {
        let (on, show, doing) = {
            let state = STATE.lock().unwrap();
            (state.on, state.show, state.doing.clone())
        };
        if link
            .as_ref()
            .is_some_and(|(_, linked)| linked.app_id() != show.app_id())
        {
            if let Some((mut l, _)) = link.take() {
                let _ = l.set_activity(None);
            }
            shown = None;
        }
        if let Some(wanted) = activity(&doing, show).filter(|_| on) {
            let text = wanted.to_string();
            let due = shown
                .as_ref()
                .is_none_or(|(last, at)| *last != text || at.elapsed() >= RESEND);
            if due {
                if link.is_none() {
                    link = Link::connect(show.app_id()).map(|l| (l, show));
                }
                if let Some((l, _)) = link.as_mut() {
                    match l.set_activity(Some(&wanted)) {
                        Ok(()) => shown = Some((text, Instant::now())),
                        Err(_) => (link, shown) = (None, None),
                    }
                }
            }
        } else if let Some((mut l, _)) = link.take() {
            let _ = l.set_activity(None);
            shown = None;
        }
        let state = STATE.lock().unwrap();
        let _ = WAKE
            .wait_timeout_while(state, RETRY, |s| {
                s.on == on && s.show == show && s.doing == doing
            })
            .unwrap();
    }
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
}

impl Link {
    fn connect(app_id: &str) -> Option<Link> {
        (0..10).find_map(|index| {
            let stream = crate::platform::discord_ipc(index, REPLY_WAIT)?;
            Link::handshake(stream, app_id).ok()
        })
    }

    fn handshake(stream: Box<dyn crate::platform::IpcStream>, app_id: &str) -> io::Result<Link> {
        let mut link = Link { stream, sent: 0 };
        link.send(HANDSHAKE, &json!({ "v": 1, "client_id": app_id }))?;
        link.reply()?;
        Ok(link)
    }

    fn set_activity(&mut self, activity: Option<&Value>) -> io::Result<()> {
        self.sent += 1;
        let mut args = json!({ "pid": std::process::id() });
        if let Some(activity) = activity {
            args["activity"] = activity.clone();
        }
        let command = json!({
            "cmd": "SET_ACTIVITY",
            "args": args,
            "nonce": format!("{}-{}", std::process::id(), self.sent),
        });
        self.send(FRAME, &command)?;
        self.reply().map(drop)
    }

    fn send(&mut self, op: u32, body: &Value) -> io::Result<()> {
        self.stream.write_all(&encode(op, &body.to_string()))?;
        self.stream.flush()
    }

    fn reply(&mut self) -> io::Result<Value> {
        loop {
            let mut head = [0u8; 8];
            self.stream.read_exact(&mut head)?;
            let (op, len) = decode_header(head)?;
            let mut body = vec![0u8; len];
            self.stream.read_exact(&mut body)?;
            match op {
                CLOSE => {
                    return Err(io::Error::new(
                        io::ErrorKind::ConnectionAborted,
                        "closed by Discord",
                    ))
                }
                PING => {
                    let body = String::from_utf8_lossy(&body).into_owned();
                    self.stream.write_all(&encode(PONG, &body))?;
                    self.stream.flush()?;
                }
                _ => return Ok(serde_json::from_slice(&body).unwrap_or(Value::Null)),
            }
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
}
