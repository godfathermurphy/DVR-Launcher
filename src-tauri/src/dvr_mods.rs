use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const KEEP: Duration = Duration::from_secs(30 * 60);
const MAX_BODY: u64 = 2 << 20;
const MAX_REPOS: usize = 40;

#[derive(Clone, Serialize, Debug, PartialEq)]
pub(crate) struct Release {
    pub repo: String,
    pub tag: String,
    pub name: String,
    pub date: Option<String>,
    pub url: String,
    pub asset: Option<String>,
    pub size: Option<u64>,
    pub digest: Option<String>,
}

#[derive(Deserialize)]
struct Api {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    html_url: String,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

type Cache = HashMap<String, (Instant, Option<Release>)>;
static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn valid(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let ok = |s: Option<&str>| {
        s.is_some_and(|s| {
            !s.is_empty()
                && !s.starts_with('.')
                && s.len() <= 100
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
    };
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

fn parse(repo: &str, body: &[u8]) -> Option<Release> {
    let api: Api = serde_json::from_slice(body).ok()?;
    let first = api.assets.into_iter().next();
    Some(Release {
        repo: repo.to_string(),
        name: api
            .name
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| api.tag_name.clone()),
        tag: api.tag_name,
        date: api.published_at,
        url: api.html_url,
        size: first.as_ref().map(|a| a.size),
        digest: first.as_ref().and_then(|a| a.digest.clone()),
        asset: first.map(|a| a.name),
    })
}

fn gitea(repo: &str) -> Option<Release> {
    let name = repo.strip_prefix("git.gtahub.st/")?;
    if !valid(name) {
        return None;
    }
    let url = format!("https://git.gtahub.st/api/v1/repos/{name}/releases/latest");
    let response = ureq::get(&url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(Duration::from_secs(30))
        .call()
        .ok()?;
    let mut body = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(response.into_reader(), MAX_BODY),
        &mut body,
    )
    .ok()?;
    parse(repo, &body)
}

pub(crate) fn releases(repos: &[String]) -> Vec<Release> {
    let mut out = Vec::new();
    for repo in repos
        .iter()
        .filter(|r| r.starts_with("git.gtahub.st/"))
        .take(4)
    {
        let key = repo.to_ascii_lowercase();
        let kept = CACHE
            .lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .get(&key)
            .cloned();
        let found = match kept {
            Some((at, found)) if at.elapsed() < KEEP => found,
            _ => {
                let found = gitea(repo);
                CACHE
                    .lock()
                    .unwrap()
                    .get_or_insert_with(HashMap::new)
                    .insert(key, (Instant::now(), found.clone()));
                found
            }
        };
        out.extend(found);
    }
    for repo in repos.iter().filter(|r| valid(r)).take(MAX_REPOS) {
        let key = repo.to_ascii_lowercase();
        if let Some((at, kept)) = CACHE
            .lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .get(&key)
        {
            if at.elapsed() < KEEP {
                out.extend(kept.clone());
                continue;
            }
        }
        let url = format!("https://api.github.com/repos/{repo}/releases/latest");
        let found = match crate::github::get(&url, MAX_BODY) {
            Ok(body) => parse(repo, &body),
            Err(crate::github::Error::Status(404)) => None,
            Err(_) => break,
        };
        CACHE
            .lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .insert(key, (Instant::now(), found.clone()));
        out.extend(found);
    }
    out
}

#[derive(Clone, Serialize, Debug)]
pub(crate) struct LauncherRelease {
    pub tag: String,
    pub name: String,
    pub date: Option<String>,
    pub body: String,
    pub url: String,
    pub prerelease: bool,
    pub assets: Vec<LauncherAsset>,
}

#[derive(Clone, Serialize, Debug)]
pub(crate) struct LauncherAsset {
    pub name: String,
    pub size: u64,
    pub url: String,
}

#[derive(Deserialize)]
struct ApiFull {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<ApiFullAsset>,
}

#[derive(Deserialize)]
struct ApiFullAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

pub(crate) fn launcher_releases() -> Result<Vec<LauncherRelease>, String> {
    let url = format!(
        "https://api.github.com/repos/{}/releases?per_page=20",
        crate::brand::REPOSITORY
    );
    let body = match crate::github::get(&url, 4 << 20) {
        Ok(body) => body,
        Err(crate::github::Error::Status(404)) => return Ok(Vec::new()),
        Err(crate::github::Error::Limited(_)) => return Err("limited".into()),
        Err(_) => return Err("unavailable".into()),
    };
    let list: Vec<ApiFull> = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    Ok(list
        .into_iter()
        .filter(|r| !r.draft)
        .map(|r| LauncherRelease {
            name: r
                .name
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| r.tag_name.clone()),
            tag: r.tag_name,
            date: r.published_at,
            body: r.body.unwrap_or_default(),
            url: r.html_url,
            prerelease: r.prerelease,
            assets: r
                .assets
                .into_iter()
                .map(|a| LauncherAsset {
                    name: a.name,
                    size: a.size,
                    url: a.browser_download_url,
                })
                .collect(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_repo_names_are_asked() {
        assert!(valid("Tetn5/GTA6-Arabic"));
        assert!(valid("ACDevkit/Kerosene"));
        assert!(!valid("a/b/c"));
        assert!(!valid("../etc"));
        assert!(!valid("a/b?x=1"));
        assert!(!valid("noslash"));
    }

    #[test]
    fn reads_a_release() {
        let body = br#"{"tag_name":"v0.5","name":"GTA VI Arabic Localization v0.5","published_at":"2026-12-10T14:52:45Z","html_url":"https://github.com/Tetn5/GTA6-Arabic/releases/tag/v0.5","assets":[{"name":"GTA6-Arabic-v0.5.zip","size":19902596,"digest":"sha256:1491d104bc1290fea4c280624f9538e12f6c0a4cf8690980299c96216f86b401"}]}"#;
        let r = parse("Tetn5/GTA6-Arabic", body).unwrap();
        assert_eq!(r.tag, "v0.5");
        assert_eq!(r.asset.as_deref(), Some("GTA6-Arabic-v0.5.zip"));
        assert!(r.digest.unwrap().starts_with("sha256:"));
    }
}
