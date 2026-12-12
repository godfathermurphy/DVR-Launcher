use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) const TRACKER_URL: &str = "https://portwatch-vi.xyz/data/tracker.json";
pub(crate) const COMMUNITY_URL: &str = "https://portwatch-vi.xyz/data/community.json";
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
    pub lab: Option<Lab>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Lab {
    pub score: f64,
    pub status: String,
    pub testers: u64,
    pub evidence: u64,
    pub works: Option<f64>,
    pub crashes_per_hour: Option<f64>,
    pub fps: Option<f64>,
    pub by_vendor: BTreeMap<String, (u64, Option<f64>)>,
}

impl Lab {
    pub(crate) fn ranked(&self) -> bool {
        self.status == "testing" && self.evidence >= 10
    }
}

pub(crate) fn parse_community(bytes: &[u8], out: &mut BTreeMap<String, Assessment>) {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return;
    };
    let Some(builds) = v["builds"].as_object() else {
        return;
    };
    for b in builds.values() {
        let Some(repo) = b["repo"].as_str().filter(|r| !r.trim().is_empty()) else {
            continue;
        };
        let Some(score) = number(&b["lab"]["score"]) else {
            continue;
        };
        let by_vendor = b["byVendor"]
            .as_object()
            .map(|m| {
                m.iter()
                    .map(|(k, x)| {
                        (
                            k.clone(),
                            (x["reports"].as_u64().unwrap_or(0), number(&x["fps"])),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let lab = Lab {
            score: score.clamp(0.0, 100.0),
            status: b["status"].as_str().unwrap_or("").to_owned(),
            testers: b["testers"].as_u64().unwrap_or(0),
            evidence: b["withEvidence"].as_u64().unwrap_or(0),
            works: number(&b["worksShare"]),
            crashes_per_hour: number(&b["crashesPerHour"]),
            fps: number(&b["gta"]["fps"]),
            by_vendor,
        };
        out.entry(key(repo)).or_default().lab = Some(lab);
    }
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

fn community_file(dir: &Path) -> PathBuf {
    dir.join("portwatch-community.json")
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
                lab: None,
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
    let mut out = std::fs::read(file(dir))
        .map(|b| parse(&b))
        .unwrap_or_default();
    if let Ok(bytes) = std::fs::read(community_file(dir)) {
        parse_community(&bytes, &mut out);
    }
    out
}

fn fetch(url: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let r = ureq::get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(std::time::Duration::from_secs(30))
        .call()
        .ok()?;
    let mut body = Vec::new();
    r.into_reader()
        .take(LIMIT + 1)
        .read_to_end(&mut body)
        .ok()?;
    (body.len() as u64 <= LIMIT).then_some(body)
}

pub(crate) fn refresh(dir: PathBuf, changed: impl Fn() + Send + 'static) {
    let recent = |path: PathBuf| {
        std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .is_some_and(|t| now().saturating_sub(t.as_secs()) < KEEP_SECS)
    };
    let fresh = recent(file(&dir)) && recent(community_file(&dir));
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
        let _ = std::fs::create_dir_all(&dir);
        let mut wrote = false;
        if let Some(body) = fetch(TRACKER_URL).filter(|b| !parse(b).is_empty()) {
            wrote |= std::fs::write(file(&dir), body).is_ok();
        }
        if let Some(body) = fetch(COMMUNITY_URL).filter(|b| {
            let mut probe = BTreeMap::new();
            parse_community(b, &mut probe);
            !probe.is_empty()
        }) {
            wrote |= std::fs::write(community_file(&dir), body).is_ok();
        }
        if wrote {
            changed();
        }
        *RUNNING.lock().unwrap() = false;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_lab_scores_from_player_reports() {
        let body = br#"{"builds":{
          "vodka":{"repo":"skuza-oss/vodka","status":"testing","lab":{"score":93.6},"testers":497,"withEvidence":30,"worksShare":0.96,"crashesPerHour":0.15,"gta":{"fps":33.9},"byVendor":{"NVIDIA":{"reports":253,"fps":33.9}}},
          "old":{"repo":"a/old","status":"retired","lab":{"score":70},"testers":9,"withEvidence":3},
          "noscore":{"repo":"a/none","status":"testing"}
        }}"#;
        let mut m = BTreeMap::new();
        parse_community(body, &mut m);
        let vodka = m["skuza-oss/vodka"].lab.as_ref().unwrap();
        assert_eq!(vodka.score, 93.6);
        assert!(vodka.ranked());
        assert_eq!(vodka.by_vendor["NVIDIA"], (253, Some(33.9)));
        assert!(!m["a/old"].lab.as_ref().unwrap().ranked());
        assert!(!m.contains_key("a/none"));
    }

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
