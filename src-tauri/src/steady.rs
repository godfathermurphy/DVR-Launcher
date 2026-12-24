use std::io::{Error, ErrorKind, Read, Result as Io};
use std::time::Duration;

const FIRST_WAITS: [u64; 3] = [1, 2, 4];
const WAITS: [u64; 6] = [1, 2, 4, 8, 15, 30];
const FRESH: u64 = 1 << 20;

type Body = Box<dyn Read + Send + Sync>;

pub(crate) struct Steady<'a> {
    agent: ureq::Agent,
    url: String,
    name: String,
    say: &'a dyn Fn(String),
    body: Body,
    at: u64,
    cut_at: u64,
    size: Option<u64>,
    tries: usize,
}

enum Cut {
    Passing(Error),
    Lasting(Error),
}

pub(crate) fn open<'a>(
    agent: ureq::Agent,
    url: &str,
    name: &str,
    say: &'a dyn Fn(String),
) -> Result<Steady<'a>, Box<ureq::Error>> {
    let mut waits = FIRST_WAITS.iter();
    let response = loop {
        match asked(&agent, url, 0) {
            Ok(response) => break response,
            Err(error) => match waits.next().filter(|_| worth_a_first_retry(&error)) {
                Some(&wait) => {
                    say(format!("Could not start {name} ({error}). Trying again."));
                    pause(wait);
                }
                None => return Err(error),
            },
        }
    };
    Ok(Steady {
        size: length(&response),
        body: response.into_reader(),
        agent,
        url: url.to_owned(),
        name: name.to_owned(),
        say,
        at: 0,
        cut_at: 0,
        tries: 0,
    })
}

fn asked(agent: &ureq::Agent, url: &str, from: u64) -> Result<ureq::Response, Box<ureq::Error>> {
    let mut request = agent
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .set("Accept-Encoding", "identity");
    if from > 0 {
        request = request.set("Range", &format!("bytes={from}-"));
    }
    request.call().map_err(Box::new)
}

fn length(response: &ureq::Response) -> Option<u64> {
    response.header("Content-Length")?.trim().parse().ok()
}

fn range(response: &ureq::Response) -> Option<(u64, Option<u64>)> {
    let range = response.header("Content-Range")?.trim();
    let (span, total) = range.strip_prefix("bytes")?.trim().split_once('/')?;
    let start = span.split_once('-')?.0.trim().parse().ok()?;
    Some((start, total.trim().parse().ok()))
}

fn worth_a_first_retry(error: &ureq::Error) -> bool {
    match error {
        ureq::Error::Status(code, _) => matches!(code, 500 | 502 | 503 | 504),
        ureq::Error::Transport(transport) => {
            use ureq::ErrorKind::{ConnectionFailed, Dns, Io};
            matches!(transport.kind(), Dns | ConnectionFailed | Io)
                && !transport.to_string().contains("private network address")
        }
    }
}

fn pause(seconds: u64) {
    std::thread::sleep(if cfg!(test) {
        Duration::from_millis(5)
    } else {
        Duration::from_secs(seconds)
    });
}

impl Steady<'_> {
    pub(crate) fn size(&self) -> Option<u64> {
        self.size
    }

    fn again(&self) -> Result<Body, Cut> {
        let response = asked(&self.agent, &self.url, self.at).map_err(|error| {
            let text = Error::other(error.to_string());
            match *error {
                ureq::Error::Status(429, _) => Cut::Passing(text),
                ref other if worth_a_first_retry(other) => Cut::Passing(text),
                _ => Cut::Lasting(text),
            }
        })?;
        let (start, total) = if response.status() == 206 {
            range(&response).ok_or_else(|| {
                Cut::Lasting(Error::other("the server did not say where it carries on"))
            })?
        } else {
            (0, length(&response))
        };
        if matches!((self.size, total), (Some(was), Some(now)) if was != now) {
            return Err(Cut::Lasting(Error::other(
                "the file changed on the server while it was downloading",
            )));
        }
        let mut body = response.into_reader();
        let Some(known) = self.at.checked_sub(start) else {
            return Err(Cut::Lasting(Error::other(
                "the server carried on from the wrong place",
            )));
        };
        let skipped = std::io::copy(&mut (&mut body).take(known), &mut std::io::sink())
            .map_err(Cut::Passing)?;
        if skipped != known {
            return Err(Cut::Passing(ErrorKind::UnexpectedEof.into()));
        }
        Ok(body)
    }

    fn carry_on(&mut self, mut error: Error) -> Io<()> {
        loop {
            let Some(&wait) = WAITS.get(self.tries) else {
                return Err(error);
            };
            self.tries += 1;
            (self.say)(format!(
                "The connection was cut at {} MB of {} ({error}). Carrying on from there: try {} of {}.",
                self.at >> 20,
                self.name,
                self.tries,
                WAITS.len()
            ));
            pause(wait);
            match self.again() {
                Ok(body) => {
                    self.body = body;
                    self.cut_at = self.at;
                    return Ok(());
                }
                Err(Cut::Passing(next)) => error = next,
                Err(Cut::Lasting(last)) => return Err(last),
            }
        }
    }
}

impl Read for Steady<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> Io<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        loop {
            let error = match self.body.read(buffer) {
                Ok(0) if self.size.is_some_and(|size| self.at < size) => {
                    Error::new(ErrorKind::UnexpectedEof, "the server ended it early")
                }
                Ok(read) => {
                    self.at += read as u64;
                    if self.at - self.cut_at >= FRESH {
                        self.tries = 0;
                    }
                    return Ok(read);
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => error,
            };
            self.carry_on(error)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io::Write;
    use std::sync::mpsc::{channel, Receiver};

    #[derive(Clone, Copy)]
    enum Answer {
        Cut(usize),
        CutNoRange(usize),
        Whole,
        Status(u16),
        Drop,
        Grown,
    }

    fn file() -> Vec<u8> {
        (0..3_000_000u32).map(|n| (n * 7 % 251) as u8).collect()
    }

    fn server(answers: Vec<Answer>) -> (String, Receiver<Option<u64>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/port.zip", listener.local_addr().unwrap());
        let (asked, seen) = channel();
        std::thread::spawn(move || {
            let file = file();
            for answer in answers {
                let (mut client, _) = listener.accept().unwrap();
                let (mut text, mut byte) = (Vec::new(), [0u8]);
                while !text.ends_with(b"\r\n\r\n") && client.read(&mut byte).unwrap_or(0) == 1 {
                    text.push(byte[0]);
                }
                let text = String::from_utf8_lossy(&text).to_ascii_lowercase();
                let from = text
                    .lines()
                    .find_map(|line| line.strip_prefix("range: bytes="))
                    .map(|range| range.trim_end_matches('-').parse::<u64>().unwrap());
                let _ = asked.send(from);
                let whole = |more: usize| {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        file.len() + more
                    )
                };
                let (head, body) = match answer {
                    Answer::Drop => continue,
                    Answer::Status(code) => (
                        format!(
                            "HTTP/1.1 {code} No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        ),
                        &[][..],
                    ),
                    Answer::Grown => (whole(9), &file[..]),
                    Answer::CutNoRange(to) => (whole(0), &file[..to]),
                    Answer::Cut(_) | Answer::Whole => {
                        let to = match answer {
                            Answer::Cut(to) => to,
                            _ => file.len(),
                        };
                        match from.unwrap_or(0) as usize {
                            0 => (whole(0), &file[..to]),
                            start => (
                                format!(
                                    "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{}/{}\r\nConnection: close\r\n\r\n",
                                    file.len() - start,
                                    file.len() - 1,
                                    file.len()
                                ),
                                &file[start..to],
                            ),
                        }
                    }
                };
                let _ = client.write_all(head.as_bytes());
                let _ = client.write_all(body);
            }
        });
        (url, seen)
    }

    fn fetched(answers: Vec<Answer>) -> (Result<Vec<u8>, String>, Vec<Option<u64>>, usize) {
        let (url, seen) = server(answers);
        let told = RefCell::new(0);
        let say = |_: String| *told.borrow_mut() += 1;
        let agent = ureq::AgentBuilder::new()
            .timeout_read(Duration::from_secs(10))
            .build();
        let result = open(agent, &url, "port.zip", &say)
            .map_err(|error| error.to_string())
            .and_then(|mut steady| {
                let mut bytes = Vec::new();
                steady
                    .read_to_end(&mut bytes)
                    .map(|_| bytes)
                    .map_err(|error| error.to_string())
            });
        let told = *told.borrow();
        (result, seen.try_iter().collect(), told)
    }

    #[test]
    fn a_cut_download_carries_on_from_where_it_stopped() {
        let (got, asked, told) = fetched(vec![
            Answer::Cut(1_000_000),
            Answer::Cut(1_700_000),
            Answer::Whole,
        ]);
        assert!(got.unwrap() == file());
        assert_eq!(asked, [None, Some(1_000_000), Some(1_700_000)]);
        assert_eq!(told, 2);
    }

    #[test]
    fn a_server_that_cannot_carry_on_is_read_again_without_repeating_bytes() {
        let (got, asked, _) = fetched(vec![
            Answer::Cut(1_200_000),
            Answer::CutNoRange(2_000_000),
            Answer::Whole,
        ]);
        assert!(got.unwrap() == file());
        assert_eq!(asked, [None, Some(1_200_000), Some(2_000_000)]);
    }

    #[test]
    fn a_busy_or_absent_server_is_asked_again() {
        let (got, asked, _) = fetched(vec![
            Answer::Status(503),
            Answer::Drop,
            Answer::Cut(500_000),
            Answer::Status(502),
            Answer::Drop,
            Answer::Whole,
        ]);
        assert!(got.unwrap() == file());
        assert_eq!(asked[..3], [None, None, None]);
        assert_eq!(asked.last(), Some(&Some(500_000)));
    }

    #[test]
    fn a_missing_or_changed_file_is_not_asked_for_again() {
        let (got, asked, told) = fetched(vec![Answer::Status(404), Answer::Whole]);
        assert!(got.unwrap_err().contains("404"));
        assert_eq!((asked.len(), told), (1, 0));
        let (got, asked, _) = fetched(vec![Answer::Cut(500_000), Answer::Grown, Answer::Whole]);
        assert!(got.unwrap_err().contains("changed on the server"));
        assert_eq!(asked.len(), 2);
    }

    #[test]
    #[ignore = "reads the network"]
    fn a_real_port_carries_on_after_a_cut_and_matches_its_checksum() {
        let url =
            "https://git.gtahub.st/AlphaJack/vodka_backup/releases/download/v0.9.2/vodka-win64.zip";
        let mut steady = open(crate::net::download_agent(), url, "vodka", &|_| {}).unwrap();
        let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
        let mut buffer = vec![0u8; 1 << 20];
        let mut cuts = [9 << 20, 18 << 20].into_iter().peekable();
        loop {
            let read = steady.read(&mut buffer).unwrap();
            if read == 0 {
                break;
            }
            digest.update(&buffer[..read]);
            if cuts.next_if(|&cut| steady.at >= cut).is_some() {
                steady.body = Box::new(std::io::empty());
            }
        }
        assert!(cuts.peek().is_none());
        let hex: String = digest
            .finish()
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            hex,
            "8661734d7297ecf32f295c882f81f193d0ed5b208aa2a840608133d46a92fb3c"
        );
    }

    #[test]
    fn a_connection_that_never_holds_ends_with_an_error() {
        let mut answers = vec![Answer::Cut(500_000)];
        answers.extend([Answer::Status(502); 12]);
        let (got, asked, told) = fetched(answers);
        assert!(got.unwrap_err().contains("502"));
        assert_eq!((asked.len(), told), (1 + WAITS.len(), WAITS.len()));
    }
}
