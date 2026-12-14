use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::brand;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct BuildInfo {
    pub id: String,
    pub author: Option<String>,
    pub rank: Option<u64>,
    pub score: Option<f64>,
    pub score_delta: Option<f64>,
    pub confidence: Option<String>,
    pub coverage: Option<f64>,
    pub status: Option<String>,
    pub os: Option<String>,
    pub bench_gpu: Option<String>,
    pub reference_rig: bool,
    pub events_7d: Option<u64>,
    pub last_event_at: Option<String>,
    pub updated_at: Option<String>,
}

fn text(v: &serde_json::Value) -> Option<String> {
    v.as_str()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

impl BuildInfo {
    pub(crate) fn read(b: &serde_json::Value) -> Self {
        Self {
            id: text(&b["id"]).unwrap_or_default(),
            author: text(&b["author"]),
            rank: b["rank"].as_u64(),
            score: b["score"].as_f64(),
            score_delta: b["scoreDelta"].as_f64(),
            confidence: text(&b["confidence"]).map(|c| c.to_ascii_lowercase()),
            coverage: b["coverage"].as_f64(),
            status: text(&b["status"]),
            os: text(&b["os"]).map(|os| os.to_ascii_lowercase()),
            bench_gpu: text(&b["benchmark"]["gpu"]),
            reference_rig: b["benchmark"]["referenceRig"].as_bool() == Some(true),
            events_7d: b["repo"]["eventsLast7d"].as_u64(),
            last_event_at: text(&b["repo"]["lastEventAt"]),
            updated_at: text(&b["updatedAt"]),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Event {
    pub kind: String,
    pub title: String,
    pub actor: Option<String>,
    pub created_at: String,
    pub time_is_estimate: bool,
    pub source_url: Option<String>,
    pub url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Feed {
    pub events: Vec<Event>,
    pub url: Option<String>,
}

fn https(v: &serde_json::Value) -> Option<String> {
    text(v).filter(|url| url.starts_with("https://"))
}

pub(crate) fn parse_feed(body: &serde_json::Value) -> Feed {
    let items = body
        .as_array()
        .or_else(|| body["events"].as_array())
        .or_else(|| body["activity"].as_array())
        .or_else(|| body["items"].as_array())
        .or_else(|| body["data"].as_array());
    let events = items
        .map(|items| {
            items
                .iter()
                .filter_map(|e| {
                    Some(Event {
                        kind: text(&e["kind"])?.to_ascii_lowercase(),
                        title: crate::launcher::clean_text(&text(&e["title"]).unwrap_or_default()),
                        actor: text(&e["actor"]),
                        created_at: text(&e["createdAt"])?,
                        time_is_estimate: e["timeIsEstimate"].as_bool() == Some(true),
                        source_url: https(&e["sourceUrl"]),
                        url: https(&e["url"]),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Feed {
        events,
        url: https(&body["url"]),
    }
}

fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 100
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

static CACHE: Mutex<Option<HashMap<String, (Instant, Feed)>>> = Mutex::new(None);
const KEEP: Duration = Duration::from_secs(300);

pub(crate) fn feed(id: &str) -> Result<Feed, String> {
    if !plain_id(id) {
        return Err("unavailable".into());
    }
    if let Some((at, feed)) = CACHE.lock().unwrap().as_ref().and_then(|c| c.get(id)) {
        if at.elapsed() < KEEP {
            return Ok(feed.clone());
        }
    }
    let key = brand::activity_key().ok_or("unavailable")?;
    let name = brand::ACTIVITY_NAME;
    let body: serde_json::Value = crate::net::agent()
        .get(brand::ACTIVITY_FEED)
        .query("build", id)
        .query("limit", "10")
        .set("User-Agent", brand::USER_AGENT)
        .set("X-API-Key", &key)
        .timeout(Duration::from_secs(20))
        .call()
        .map_err(|error| {
            let error = match error {
                ureq::Error::Status(code, _) => format!("HTTP {code}"),
                other => other.kind().to_string(),
            };
            msg!("{name} could not be reached: {error}.")
        })
        .and_then(|response| {
            crate::net::json(response)
                .map_err(|error| msg!("{name} sent something unreadable: {error}."))
        })?;
    let feed = parse_feed(&body);
    CACHE
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(id.to_owned(), (Instant::now(), feed.clone()));
    Ok(feed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_info_reads_the_documented_fields() {
        let b = serde_json::json!({
            "id": "vodka", "name": "vodka", "author": "skuza-oss",
            "rank": 1, "score": 84, "scoreDelta": null,
            "confidence": "High", "coverage": 0.9,
            "status": "Playable", "verified": true,
            "vendors": ["nvidia"], "os": "windows", "summary": "...",
            "benchmark": { "gpu": "NVIDIA RTX 5050 Laptop 8 GB", "avgFps": 28.2, "referenceRig": false },
            "repo": { "url": "https://github.com/a/b", "stars": 42, "lastEventAt": "2026-12-08T01:00:00Z", "eventsLast7d": 3 },
            "updatedAt": "2026-12-08T01:10:00Z", "retiredAt": null,
            "url": "https://activity.wtf/builds/vodka"
        });
        let info = BuildInfo::read(&b);
        assert_eq!(info.id, "vodka");
        assert_eq!(info.author.as_deref(), Some("skuza-oss"));
        assert_eq!(info.score, Some(84.0));
        assert_eq!(info.score_delta, None);
        assert_eq!(info.confidence.as_deref(), Some("high"));
        assert_eq!(info.status.as_deref(), Some("Playable"));
        assert_eq!(info.os.as_deref(), Some("windows"));
        assert_eq!(
            info.bench_gpu.as_deref(),
            Some("NVIDIA RTX 5050 Laptop 8 GB")
        );
        assert!(!info.reference_rig);
        assert_eq!(info.events_7d, Some(3));
        assert_eq!(
            BuildInfo::read(&serde_json::json!({ "score": null })).score,
            None
        );
    }

    #[test]
    fn feed_reads_events_and_drops_unplain_links() {
        let body = serde_json::json!({ "events": [
            { "id": "1", "kind": "release", "title": "v0.4.1", "actor": "skuza-oss",
              "createdAt": "2026-12-09T08:12:00Z", "timeIsEstimate": false,
              "build": { "id": "vodka" },
              "sourceUrl": "https://github.com/a/b/releases/tag/v0.4.1",
              "url": "https://activity.wtf/activity?build=vodka" },
            { "id": "2", "kind": "commit", "title": "Fix", "createdAt": "2026-12-08T00:00:00Z",
              "timeIsEstimate": true, "sourceUrl": "javascript:alert(1)" },
            { "id": "3", "title": "no kind" }
        ], "nextBefore": "x", "url": "https://activity.wtf/activity?build=vodka" });
        let feed = parse_feed(&body);
        assert_eq!(feed.events.len(), 2);
        assert_eq!(feed.events[0].kind, "release");
        assert_eq!(feed.events[0].title, "v0.4.1");
        assert!(feed.events[1].time_is_estimate);
        assert_eq!(feed.events[1].source_url, None);
        assert_eq!(
            feed.url.as_deref(),
            Some("https://activity.wtf/activity?build=vodka")
        );
    }

    #[test]
    fn only_plain_ids_are_asked_for() {
        assert!(plain_id("vodka"));
        assert!(plain_id("a-b_c.1"));
        assert!(!plain_id(""));
        assert!(!plain_id("a/../b"));
        assert!(!plain_id("a?key=x"));
    }
}
