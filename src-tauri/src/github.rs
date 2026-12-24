use std::collections::HashMap;
use std::io::Read;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DEFAULT_WAIT: u64 = 60;
const MAX_WAIT: u64 = 60 * 60;
const MAX_CACHED: usize = 32;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Error {
    Limited(u64),
    Status(u16),
    TooLarge,
    Other(String),
}

static LIMITED_UNTIL: Mutex<u64> = Mutex::new(0);
static STORE: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

pub(crate) fn set_store(dir: std::path::PathBuf) {
    if let Ok(text) = std::fs::read_to_string(dir.join("limited.txt")) {
        if let Ok(until) = text.trim().parse::<u64>() {
            limit_until(until.min(now() + MAX_WAIT));
        }
    }
    *STORE.lock().unwrap() = Some(dir);
}

fn stored_path(url: &str) -> Option<std::path::PathBuf> {
    let dir = STORE.lock().unwrap().clone()?;
    let digest = ring::digest::digest(&ring::digest::SHA256, url.as_bytes());
    let name: String = digest.as_ref()[..10]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Some(dir.join(format!("{name}.json")))
}

fn load_stored(url: &str) -> Option<(String, Vec<u8>)> {
    let text = std::fs::read_to_string(stored_path(url)?).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    (v["url"].as_str() == Some(url)).then_some(())?;
    Some((
        v["etag"].as_str()?.to_owned(),
        v["body"].as_str()?.as_bytes().to_vec(),
    ))
}

fn save_stored(url: &str, etag: &str, body: &[u8]) {
    let (Some(path), Ok(body)) = (stored_path(url), std::str::from_utf8(body)) else {
        return;
    };
    let text = serde_json::json!({ "url": url, "etag": etag, "body": body }).to_string();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, text);
}

pub(crate) fn remembered(url: &str) -> Option<Vec<u8>> {
    if let Some(cached) = cache().lock().unwrap().1.get(url) {
        return Some(cached.body.clone());
    }
    load_stored(url).map(|(_, body)| body)
}

struct Cached {
    etag: String,
    body: Vec<u8>,
    order: u64,
}

fn cache() -> &'static Mutex<(u64, HashMap<String, Cached>)> {
    static CACHE: OnceLock<Mutex<(u64, HashMap<String, Cached>)>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

pub(crate) fn limited_until() -> Option<u64> {
    let until = *LIMITED_UNTIL.lock().unwrap();
    (until > now()).then_some(until)
}

fn limit_until(until: u64) {
    let mut limited = LIMITED_UNTIL.lock().unwrap();
    *limited = (*limited).max(until);
    if let Some(dir) = STORE.lock().unwrap().clone() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("limited.txt"), limited.to_string());
    }
}

pub(crate) fn limit_of(
    status: u16,
    header: impl Fn(&str) -> Option<String>,
    body: &str,
    now: u64,
) -> Option<u64> {
    let number = |name: &str| header(name).and_then(|value| value.trim().parse::<u64>().ok());
    let clamp = |until: u64| until.clamp(now + 1, now + MAX_WAIT);
    if matches!(status, 403 | 429) {
        if let Some(seconds) = number("retry-after") {
            return Some(clamp(now + seconds));
        }
    }
    let spent = number("x-ratelimit-remaining") == Some(0);
    if spent && (matches!(status, 403 | 429) || (200..400).contains(&status)) {
        return Some(clamp(
            number("x-ratelimit-reset").unwrap_or(now + DEFAULT_WAIT),
        ));
    }
    let said = body.to_ascii_lowercase().contains("rate limit");
    (status == 429 || (status == 403 && said)).then(|| clamp(now + DEFAULT_WAIT))
}

fn agent() -> ureq::Agent {
    crate::net::builder()
        .timeout(Duration::from_secs(20))
        .redirects(0)
        .user_agent(crate::brand::USER_AGENT)
        .build()
}

fn body_of(response: ureq::Response, max_bytes: u64) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| Error::Other(error.to_string()))?;
    if bytes.len() as u64 > max_bytes {
        return Err(Error::TooLarge);
    }
    Ok(bytes)
}

pub(crate) fn get(url: &str, max_bytes: u64) -> Result<Vec<u8>, Error> {
    let now_at = moves().lock().unwrap().get(url).cloned();
    let url = now_at.as_deref().unwrap_or(url);
    match fetch(url, max_bytes, HOPS) {
        Err(Error::Limited(until)) => remembered(url).ok_or(Error::Limited(until)),
        other => other,
    }
}

const HOPS: usize = 3;

fn moves() -> &'static Mutex<HashMap<String, String>> {
    static MOVES: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    MOVES.get_or_init(Default::default)
}

fn moved_to(url: &str, status: u16, location: Option<&str>) -> Option<String> {
    let location = location.filter(|_| matches!(status, 301 | 302 | 307 | 308))?;
    let end = url.strip_prefix("https://")?.find('/')? + "https://".len();
    let site = &url[..end];
    let to = if location.starts_with('/') && !location.starts_with("//") {
        format!("{site}{location}")
    } else {
        location.to_owned()
    };
    (to != url && to.starts_with(&format!("{site}/"))).then_some(to)
}

fn fetch(url: &str, max_bytes: u64, hops: usize) -> Result<Vec<u8>, Error> {
    let on_github = url.starts_with("https://api.github.com/");
    if let Some(until) = limited_until().filter(|_| on_github) {
        return Err(Error::Limited(until));
    }
    let known = cache().lock().unwrap().1.contains_key(url);
    if !known {
        if let Some((etag, body)) = load_stored(url) {
            let mut cache = cache().lock().unwrap();
            let (counter, entries) = &mut *cache;
            *counter += 1;
            entries.insert(
                url.to_owned(),
                Cached {
                    etag,
                    body,
                    order: *counter,
                },
            );
        }
    }
    let etag = cache()
        .lock()
        .unwrap()
        .1
        .get(url)
        .map(|cached| cached.etag.clone());
    let mut request = agent()
        .get(url)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28");
    if let Some(etag) = &etag {
        request = request.set("If-None-Match", etag);
    }
    match request.call() {
        Ok(response) => {
            let header = |name: &str| response.header(name).map(str::to_owned);
            if let Some(until) =
                limit_of(response.status(), header, "", now()).filter(|_| on_github)
            {
                limit_until(until);
            }
            if response.status() == 304 {
                return cache()
                    .lock()
                    .unwrap()
                    .1
                    .get(url)
                    .map(|cached| cached.body.clone())
                    .ok_or(Error::Status(304));
            }
            if let Some(to) =
                moved_to(url, response.status(), response.header("location")).filter(|_| hops > 0)
            {
                let body = fetch(&to, max_bytes, hops - 1)?;
                moves().lock().unwrap().insert(url.to_owned(), to);
                return Ok(body);
            }
            if !(200..300).contains(&response.status()) {
                return Err(Error::Status(response.status()));
            }
            let etag = response.header("ETag").map(str::to_owned);
            let body = body_of(response, max_bytes)?;
            if let Some(etag) = etag {
                save_stored(url, &etag, &body);
                let mut cache = cache().lock().unwrap();
                let (counter, entries) = &mut *cache;
                *counter += 1;
                if entries.len() >= MAX_CACHED && !entries.contains_key(url) {
                    let oldest = entries
                        .iter()
                        .min_by_key(|(_, cached)| cached.order)
                        .map(|(key, _)| key.clone());
                    if let Some(oldest) = oldest {
                        entries.remove(&oldest);
                    }
                }
                entries.insert(
                    url.to_owned(),
                    Cached {
                        etag,
                        body: body.clone(),
                        order: *counter,
                    },
                );
            }
            Ok(body)
        }
        Err(ureq::Error::Status(304, _)) => cache()
            .lock()
            .unwrap()
            .1
            .get(url)
            .map(|cached| cached.body.clone())
            .ok_or(Error::Status(304)),
        Err(ureq::Error::Status(status, response)) => {
            let headers: Vec<(String, String)> =
                ["retry-after", "x-ratelimit-remaining", "x-ratelimit-reset"]
                    .iter()
                    .filter_map(|name| {
                        response
                            .header(name)
                            .map(|v| (name.to_string(), v.to_owned()))
                    })
                    .collect();
            let text = body_of(response, 64 * 1024)
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_default();
            let header = |name: &str| {
                headers
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, value)| value.clone())
            };
            match limit_of(status, header, &text, now()).filter(|_| on_github) {
                Some(until) => {
                    limit_until(until);
                    Err(Error::Limited(until))
                }
                None => Err(Error::Status(status)),
            }
        }
        Err(error) => Err(Error::Other(error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    }

    #[test]
    fn a_renamed_project_is_followed_on_the_same_site_only() {
        let from = "https://api.github.com/repos/old/port/releases?per_page=20";
        let to = "https://api.github.com/repositories/1466/releases?per_page=20";
        assert_eq!(moved_to(from, 301, Some(to)).as_deref(), Some(to));
        assert_eq!(
            moved_to(from, 307, Some("/repositories/1466/releases")).as_deref(),
            Some("https://api.github.com/repositories/1466/releases")
        );
        assert_eq!(moved_to(from, 200, Some(to)), None);
        assert_eq!(moved_to(from, 301, None), None);
        assert_eq!(moved_to(from, 301, Some(from)), None);
        for away in [
            "https://api.github.com.example.org/x",
            "http://api.github.com/x",
            "//example.org/x",
        ] {
            assert_eq!(moved_to(from, 301, Some(away)), None, "{away}");
        }
    }

    #[test]
    #[ignore = "reads the network"]
    fn a_renamed_project_answers() {
        let url = crate::release::releases_url("jadeowaowa/scarlett-layer", 3);
        assert!(get(&url, 4 << 20).unwrap().starts_with(b"["));
        assert!(moves().lock().unwrap().contains_key(&url));
    }

    #[test]
    fn a_spent_hour_waits_for_github_s_reset() {
        let now = 1_000_000;
        let reset = (now + 1200).to_string();
        let spent = [
            ("x-ratelimit-remaining", "0"),
            ("x-ratelimit-reset", reset.as_str()),
        ];
        assert_eq!(limit_of(403, headers(&spent), "", now), Some(now + 1200));
        assert_eq!(limit_of(429, headers(&spent), "", now), Some(now + 1200));
        assert_eq!(limit_of(200, headers(&spent), "", now), Some(now + 1200));
    }

    #[test]
    fn retry_after_wins_and_waits_are_bounded() {
        let now = 1_000_000;
        let both = [
            ("retry-after", "30"),
            ("x-ratelimit-remaining", "0"),
            ("x-ratelimit-reset", "5"),
        ];
        assert_eq!(limit_of(403, headers(&both), "", now), Some(now + 30));
        let past = [("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "5")];
        assert_eq!(limit_of(403, headers(&past), "", now), Some(now + 1));
        let far = [("retry-after", "999999")];
        assert_eq!(limit_of(429, headers(&far), "", now), Some(now + MAX_WAIT));
    }

    #[test]
    fn only_a_rate_limit_is_a_limit() {
        let now = 1_000_000;
        assert_eq!(
            limit_of(429, headers(&[]), "", now),
            Some(now + DEFAULT_WAIT)
        );
        assert_eq!(
            limit_of(
                403,
                headers(&[]),
                "{\"message\":\"API rate limit exceeded for 1.2.3.4.\"}",
                now
            ),
            Some(now + DEFAULT_WAIT)
        );
        assert_eq!(
            limit_of(403, headers(&[]), "Resource not accessible", now),
            None
        );
        let left = [
            ("x-ratelimit-remaining", "12"),
            ("x-ratelimit-reset", "2000000"),
        ];
        assert_eq!(limit_of(403, headers(&left), "", now), None);
        assert_eq!(limit_of(200, headers(&left), "", now), None);
        assert_eq!(limit_of(404, headers(&[]), "", now), None);
    }

    #[test]
    fn answers_survive_a_restart_on_disk() {
        let dir = std::env::temp_dir().join(format!("dvr-github-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        *STORE.lock().unwrap() = Some(dir.clone());
        let url = "https://api.github.com/repos/owner/name/releases/latest";
        assert_eq!(remembered(url), None);
        save_stored(url, "W/\"abc\"", br#"{"tag_name":"v1.3.1"}"#);
        assert_eq!(
            load_stored(url),
            Some(("W/\"abc\"".to_owned(), br#"{"tag_name":"v1.3.1"}"#.to_vec()))
        );
        assert_eq!(remembered(url), Some(br#"{"tag_name":"v1.3.1"}"#.to_vec()));
        assert_eq!(load_stored("https://api.github.com/other"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
