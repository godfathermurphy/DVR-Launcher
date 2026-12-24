use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const KEEP_SECS: u64 = 24 * 3600;
const PER_RUN: usize = 12;
const KEEP_FOR_PLAYER: u64 = 35;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub(crate) struct Count {
    pub total: u64,
    pub at: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cards: Vec<String>,
}

static RUNNING: Mutex<bool> = Mutex::new(false);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn file(dir: &Path) -> PathBuf {
    dir.join("downloads.json")
}

pub(crate) fn load(dir: &Path) -> BTreeMap<String, Count> {
    std::fs::read(file(dir))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub(crate) fn github_repo(repo: &str) -> Option<String> {
    let r = repo.trim().trim_end_matches('/').trim_end_matches(".git");
    let r = r
        .strip_prefix("https://github.com/")
        .or_else(|| r.strip_prefix("http://github.com/"))
        .unwrap_or(r);
    let parts: Vec<&str> = r.split('/').collect();
    let ok = parts.len() == 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        });
    ok.then(|| format!("{}/{}", parts[0], parts[1]))
}

pub(crate) fn sum_downloads(releases: &serde_json::Value) -> u64 {
    releases
        .as_array()
        .map(|list| {
            list.iter()
                .flat_map(|r| r["assets"].as_array().cloned().unwrap_or_default())
                .filter_map(|a| a["download_count"].as_u64())
                .sum()
        })
        .unwrap_or(0)
}

pub(crate) fn asset_cards(releases: &serde_json::Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in releases.as_array().into_iter().flatten().take(5) {
        for a in r["assets"].as_array().into_iter().flatten() {
            for c in crate::portwatch::cards_from_name(a["name"].as_str().unwrap_or("")) {
                if !out.iter().any(|x| x == c) {
                    out.push(c.to_owned());
                }
            }
        }
    }
    out
}

type Fetched = (u64, Vec<String>, Option<u64>);

fn fetch(repo: &str) -> Result<Fetched, String> {
    if crate::release::home(repo).is_some() {
        let rows = crate::release::newest_rows(repo, 30).map_err(|e| format!("{e:?}"))?;
        let rows = serde_json::Value::Array(rows);
        return Ok((sum_downloads(&rows), asset_cards(&rows), None));
    }
    let url = crate::release::releases_url(repo, 30);
    let response = crate::net::agent()
        .get(&url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(20))
        .call();
    match response {
        Ok(r) => {
            let left = r
                .header("x-ratelimit-remaining")
                .and_then(|v| v.parse::<u64>().ok());
            let body = crate::net::json(r).map_err(|e| e.to_string())?;
            Ok((sum_downloads(&body), asset_cards(&body), left))
        }
        Err(ureq::Error::Status(404 | 451, _)) => Ok((0, Vec::new(), None)),
        Err(ureq::Error::Status(403, r)) => {
            let limited = r.header("x-ratelimit-remaining") == Some("0");
            let text = crate::net::capped(r, 1 << 20)
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_default();
            if !limited && text.contains("blocked") {
                Ok((0, Vec::new(), None))
            } else {
                Err("rate limited".into())
            }
        }
        Err(e) => Err(e.to_string()),
    }
}

pub(crate) fn refresh(dir: PathBuf, repos: Vec<String>, changed: impl Fn() + Send + 'static) {
    {
        let mut running = RUNNING.lock().unwrap();
        if *running {
            return;
        }
        *running = true;
    }
    std::thread::spawn(move || {
        let mut counts = load(&dir);
        let mut stale: Vec<String> = repos
            .iter()
            .filter_map(|r| github_repo(r))
            .filter(|r| {
                counts
                    .get(r)
                    .is_none_or(|c| now().saturating_sub(c.at) >= KEEP_SECS)
            })
            .collect();
        stale.sort_by_key(|r| counts.get(r).map(|c| c.at).unwrap_or(0));
        stale.dedup();
        let mut wrote = false;
        for repo in stale.into_iter().take(PER_RUN) {
            match fetch(&repo) {
                Ok((total, cards, left)) => {
                    counts.insert(
                        repo,
                        Count {
                            total,
                            at: now(),
                            cards,
                        },
                    );
                    wrote = true;
                    if left.is_some_and(|l| l < KEEP_FOR_PLAYER) {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        if wrote {
            let _ = std::fs::create_dir_all(&dir);
            if let Ok(text) = serde_json::to_vec(&counts) {
                let _ = std::fs::write(file(&dir), text);
            }
            changed();
        }
        *RUNNING.lock().unwrap() = false;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_github_repositories_are_asked() {
        assert_eq!(
            github_repo("larpcity/larp").as_deref(),
            Some("larpcity/larp")
        );
        assert_eq!(
            github_repo("https://github.com/skuza-oss/vodka.git").as_deref(),
            Some("skuza-oss/vodka")
        );
        assert_eq!(
            github_repo("https://git.gtahub.st/recklessfish/CNF-Larp"),
            None
        );
        assert_eq!(github_repo("a/b/c"), None);
    }

    #[test]
    fn adds_every_asset_of_every_release() {
        let body = serde_json::json!([
            { "assets": [{ "download_count": 10 }, { "download_count": 5 }] },
            { "assets": [{ "download_count": 7 }] },
            { "assets": [] }
        ]);
        assert_eq!(sum_downloads(&body), 22);
        assert_eq!(
            sum_downloads(&serde_json::json!({ "message": "Not Found" })),
            0
        );
    }

    #[test]
    fn cards_come_from_release_file_names() {
        let body = serde_json::json!([
            { "assets": [{ "name": "Port-AMD-v2.zip" }, { "name": "Port-NVIDIA-v2.zip" }] },
            { "assets": [{ "name": "port-arc-b580.7z" }] }
        ]);
        assert_eq!(asset_cards(&body), vec!["AMD", "NVIDIA", "Intel"]);
        let plain = serde_json::json!([{ "assets": [{ "name": "Port-v2.zip" }] }]);
        assert!(asset_cards(&plain).is_empty());
    }
}
