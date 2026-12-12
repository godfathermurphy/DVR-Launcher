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

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub(crate) struct PortImage {
    pub repo: String,
    pub banner: Option<String>,
    pub avatar: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct ImageCache {
    at: u64,
    images: Vec<PortImage>,
}

const IMAGE_KEEP_SECS: u64 = 24 * 60 * 60;

fn image_cache_path() -> std::path::PathBuf {
    crate::launcher::workspace()
        .join("cache")
        .join("port-images.json")
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn og_image(html: &str) -> Option<String> {
    let at = html.find("property=\"og:image\"")?;
    let tag_start = html[..at].rfind('<')?;
    let tag_end = at + html[at..].find('>')?;
    let tag = &html[tag_start..tag_end];
    let content = tag.find("content=\"")? + "content=\"".len();
    let end = tag[content..].find('"')?;
    Some(tag[content..content + end].replace("&amp;", "&"))
}

fn banner_of(og: Option<String>) -> Option<String> {
    og.filter(|url| url.starts_with("https://repository-images.githubusercontent.com/"))
}

fn look_up_image(repo: &str) -> PortImage {
    let owner = repo.split('/').next().unwrap_or_default();
    let avatar = Some(format!("https://github.com/{owner}.png?size=400"));
    let html = ureq::get(&format!("https://github.com/{repo}"))
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(Duration::from_secs(20))
        .call()
        .ok()
        .and_then(|r| {
            let mut body = String::new();
            std::io::Read::read_to_string(
                &mut std::io::Read::take(r.into_reader(), 1 << 20),
                &mut body,
            )
            .ok()?;
            Some(body)
        });
    PortImage {
        repo: repo.to_string(),
        banner: html.as_deref().and_then(|h| banner_of(og_image(h))),
        avatar,
    }
}

pub(crate) fn port_images(repos: &[String]) -> Vec<PortImage> {
    let path = image_cache_path();
    let mut cache: ImageCache = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if now_secs().saturating_sub(cache.at) > IMAGE_KEEP_SECS {
        cache = ImageCache::default();
    }
    let mut changed = false;
    for repo in repos.iter().filter(|r| valid(r)).take(80) {
        if cache
            .images
            .iter()
            .any(|i| i.repo.eq_ignore_ascii_case(repo))
        {
            continue;
        }
        cache.images.push(look_up_image(repo));
        changed = true;
    }
    if changed {
        if cache.at == 0 {
            cache.at = now_secs();
        }
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string(&cache) {
            let _ = std::fs::write(&path, text);
        }
    }
    cache
        .images
        .into_iter()
        .filter(|i| repos.iter().any(|r| r.eq_ignore_ascii_case(&i.repo)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_repos_own_banner_only() {
        let custom = r#"<meta property="og:image" content="https://repository-images.githubusercontent.com/1/abc" /><meta name="x">"#;
        let generated =
            r#"<meta property="og:image" content="https://opengraph.githubassets.com/abc/o/r" />"#;
        assert_eq!(
            banner_of(og_image(custom)).as_deref(),
            Some("https://repository-images.githubusercontent.com/1/abc")
        );
        assert_eq!(banner_of(og_image(generated)), None);
        assert_eq!(og_image("<html></html>"), None);
    }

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
