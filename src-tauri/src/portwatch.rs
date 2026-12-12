use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const TRACKER_URL: &str = "https://portwatch-vi.xyz/data/tracker.json";
const KEEP_SECS: u64 = 3 * 3600;
const LIMIT: u64 = 6_000_000;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Assessment {
    pub progress: f64,
    pub story: f64,
    pub fps: Option<f64>,
    pub stability: Option<f64>,
    pub taken_down: bool,
    pub proof: Option<String>,
}

static RUNNING: Mutex<bool> = Mutex::new(false);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn file(dir: &Path) -> PathBuf {
    dir.join("portwatch.json")
}

pub(crate) fn key(repo: &str) -> String {
    let r = repo.trim().trim_end_matches('/').trim_end_matches(".git");
    r.strip_prefix("https://github.com/")
        .unwrap_or(r)
        .to_ascii_lowercase()
}

fn number(v: &serde_json::Value) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

fn stability(v: &serde_json::Value) -> Option<f64> {
    if let Some(n) = number(v) {
        return Some(n.clamp(0.0, 1.0));
    }
    match v.as_str()?.trim().to_ascii_lowercase().as_str() {
        "never" | "stable" => Some(1.0),
        "rarely" => Some(0.8),
        "sometimes" => Some(0.5),
        "often" => Some(0.2),
        "always" => Some(0.0),
        _ => None,
    }
}

pub(crate) fn parse(bytes: &[u8]) -> BTreeMap<String, Assessment> {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for e in v["efforts"].as_array().into_iter().flatten() {
        let Some(repo) = e["repo"].as_str().filter(|r| !r.trim().is_empty()) else {
            continue;
        };
        let g = &e["gta"];
        let stage = |k: &str| number(&g[k]).unwrap_or(0.0).clamp(0.0, 1.0);
        let steps =
            (stage("loads") + stage("boots") + stage("menu") + stage("world") + stage("playable"))
                / 5.0;
        let story = stage("story");
        let render = stage("render");
        let stab = stability(&g["stability"]);
        let progress = steps * 0.45 + story * 0.3 + render * 0.15 + stab.unwrap_or(0.5) * 0.1;
        out.insert(
            key(repo),
            Assessment {
                progress: (progress * 1000.0).round() / 1000.0,
                story,
                fps: number(&g["fps"]).filter(|f| *f > 0.0),
                stability: stab,
                taken_down: e["stats"]["missing"].as_bool() == Some(true)
                    || !e["stats"]["dmca"].is_null(),
                proof: e["proof"]["label"].as_str().map(str::to_owned),
            },
        );
    }
    for n in v["nukedBuilds"].as_array().into_iter().flatten() {
        if let Some(repo) = n["repo"].as_str() {
            out.entry(key(repo))
                .or_insert_with(Assessment::default)
                .taken_down = true;
        }
    }
    out
}

pub(crate) fn load(dir: &Path) -> BTreeMap<String, Assessment> {
    std::fs::read(file(dir))
        .map(|b| parse(&b))
        .unwrap_or_default()
}

pub(crate) fn refresh(dir: PathBuf, changed: impl Fn() + Send + 'static) {
    let fresh = std::fs::metadata(file(&dir))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .is_some_and(|t| now().saturating_sub(t.as_secs()) < KEEP_SECS);
    if fresh {
        return;
    }
    {
        let mut running = RUNNING.lock().unwrap();
        if *running {
            return;
        }
        *running = true;
    }
    std::thread::spawn(move || {
        let got = ureq::get(TRACKER_URL)
            .set("User-Agent", crate::brand::USER_AGENT)
            .timeout(std::time::Duration::from_secs(30))
            .call()
            .ok()
            .and_then(|r| {
                use std::io::Read;
                let mut body = Vec::new();
                r.into_reader()
                    .take(LIMIT + 1)
                    .read_to_end(&mut body)
                    .ok()?;
                (body.len() as u64 <= LIMIT && !parse(&body).is_empty()).then_some(body)
            });
        if let Some(body) = got {
            let _ = std::fs::create_dir_all(&dir);
            if std::fs::write(file(&dir), body).is_ok() {
                changed();
            }
        }
        *RUNNING.lock().unwrap() = false;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_progress_story_and_takedowns() {
        let body = br#"{"efforts":[
          {"repo":"a/far","gta":{"loads":1,"boots":1,"menu":1,"world":1,"playable":1,"story":0.8,"render":0.75,"fps":20,"stability":1},"stats":{"missing":true,"dmca":{"date":"x"}},"proof":{"label":"36-minute playtest"}},
          {"repo":"https://github.com/B/Early","gta":{"loads":1,"boots":0.5,"menu":0,"world":0,"playable":0,"story":0,"render":0,"fps":0,"stability":"rarely"},"stats":{"missing":false}}
        ],"nukedBuilds":[{"repo":"c/gone"}]}"#;
        let m = parse(body);
        let far = &m["a/far"];
        assert!(far.progress > 0.9);
        assert_eq!(far.story, 0.8);
        assert_eq!(far.fps, Some(20.0));
        assert!(far.taken_down);
        assert_eq!(far.proof.as_deref(), Some("36-minute playtest"));
        let early = &m["b/early"];
        assert!(early.progress < 0.3);
        assert_eq!(early.stability, Some(0.8));
        assert_eq!(early.fps, None);
        assert!(!early.taken_down);
        assert!(m["c/gone"].taken_down);
    }
}
