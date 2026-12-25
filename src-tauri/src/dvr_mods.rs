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

const MISS_KEEP: Duration = Duration::from_secs(10 * 60);

type Cache = HashMap<String, (Instant, Option<Release>)>;
static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

fn kept_release(key: &str) -> Option<Option<Release>> {
    CACHE
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .get(key)
        .filter(|(until, _)| Instant::now() < *until)
        .map(|(_, found)| found.clone())
}

fn keep_release(key: String, found: &Option<Release>, keep: Duration) {
    CACHE
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(key, (Instant::now() + keep, found.clone()));
}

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
    let response = crate::net::agent()
        .get(&url)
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
    releases_with(repos, gitea, |url| crate::github::get(url, MAX_BODY))
}

fn releases_with(
    repos: &[String],
    gitea: impl Fn(&str) -> Option<Release>,
    github: impl Fn(&str) -> Result<Vec<u8>, crate::github::Error>,
) -> Vec<Release> {
    let mut out = Vec::new();
    for repo in repos
        .iter()
        .filter(|r| r.starts_with("git.gtahub.st/"))
        .take(4)
    {
        let key = repo.to_ascii_lowercase();
        let found = match kept_release(&key) {
            Some(found) => found,
            None => {
                let found = gitea(repo);
                let keep = if found.is_some() { KEEP } else { MISS_KEEP };
                keep_release(key, &found, keep);
                found
            }
        };
        out.extend(found);
    }
    for repo in repos.iter().filter(|r| valid(r)).take(MAX_REPOS) {
        let key = repo.to_ascii_lowercase();
        if let Some(found) = kept_release(&key) {
            out.extend(found);
            continue;
        }
        let url = format!("https://api.github.com/repos/{repo}/releases/latest");
        let (found, keep) = match github(&url) {
            Ok(body) => (parse(repo, &body), KEEP),
            Err(crate::github::Error::Status(404)) => (None, KEEP),
            Err(crate::github::Error::Status(451)) => {
                crate::dvr_mod_recipes::mark_gone(&format!("https://github.com/{repo}"));
                (None, KEEP)
            }
            Err(crate::github::Error::Limited(_)) => break,
            Err(_) => (None, MISS_KEEP),
        };
        keep_release(key, &found, keep);
        out.extend(found);
    }
    out
}

#[cfg(test)]
#[test]
fn one_failing_repo_does_not_stop_the_release_lookup() {
    let body = br#"{"tag_name":"v1.1.0","name":"","published_at":"2026-12-10T00:00:00Z","html_url":"https://github.com/t-lookup/after/releases/tag/v1.1.0","assets":[]}"#;
    let repos: Vec<String> = [
        "t-lookup/moved",
        "t-lookup/after",
        "t-lookup/limited",
        "t-lookup/never",
    ]
    .iter()
    .map(|r| r.to_string())
    .collect();
    let asked = std::cell::RefCell::new(Vec::<String>::new());
    let found = releases_with(
        &repos,
        |_| None,
        |url| {
            asked.borrow_mut().push(url.to_owned());
            if url.contains("/moved/") {
                Err(crate::github::Error::Status(301))
            } else if url.contains("/limited/") {
                Err(crate::github::Error::Limited(0))
            } else {
                Ok(body.to_vec())
            }
        },
    );
    let tags: Vec<&str> = found.iter().map(|r| r.tag.as_str()).collect();
    assert_eq!(tags, ["v1.1.0"]);
    assert_eq!(asked.borrow().len(), 3);
    let again = releases_with(
        &repos,
        |_| None,
        |url| {
            asked.borrow_mut().push(url.to_owned());
            Err(crate::github::Error::Status(500))
        },
    );
    assert_eq!(again.len(), 1);
    let later: Vec<String> = asked.borrow()[3..].to_vec();
    assert_eq!(
        later,
        [
            "https://api.github.com/repos/t-lookup/limited/releases/latest",
            "https://api.github.com/repos/t-lookup/never/releases/latest"
        ]
    );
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
        Err(error) => {
            return launcher_releases_from_web().map_err(|_| {
                match error {
                    crate::github::Error::Limited(_) => "limited",
                    _ => "unavailable",
                }
                .to_owned()
            })
        }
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

pub(crate) fn launcher_releases_from_web() -> Result<Vec<LauncherRelease>, String> {
    let repo = crate::brand::REPOSITORY;
    let feed = crate::github_web::page(&format!("https://github.com/{repo}/releases.atom"))?;
    let listed: Vec<(String, crate::github_web::Entry)> = crate::github_web::entries(&feed)
        .into_iter()
        .filter_map(|entry| {
            let (_, rest) = entry.link.split_once("/releases/tag/")?;
            let tag = crate::release::percent_decode(rest.split(['?', '#']).next()?);
            crate::launcher::valid_branch(&tag).then_some((tag, entry))
        })
        .collect();
    let assets: Vec<Vec<LauncherAsset>> = std::thread::scope(|scope| {
        let waiting: Vec<_> = listed
            .iter()
            .map(|(tag, _)| {
                scope.spawn(move || {
                    crate::release::from_web(repo, tag)
                        .map(|release| {
                            release
                                .assets
                                .into_iter()
                                .map(|asset| LauncherAsset {
                                    name: asset.name,
                                    size: asset.size,
                                    url: asset.url,
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                })
            })
            .collect();
        waiting
            .into_iter()
            .map(|handle| handle.join().unwrap_or_default())
            .collect()
    });
    Ok(listed
        .into_iter()
        .zip(assets)
        .map(|((tag, entry), assets)| LauncherRelease {
            name: if entry.title.trim().is_empty() {
                tag.clone()
            } else {
                entry.title
            },
            url: format!("https://github.com/{repo}/releases/tag/{tag}"),
            tag,
            date: entry.updated,
            body: crate::github_web::notes_of_html(&entry.content),
            prerelease: false,
            assets,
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
    let html = crate::net::agent()
        .get(&format!("https://github.com/{repo}"))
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

const FORGES: &[&str] = &[
    "clearfieldswimming.com",
    "git.getmandy.ch",
    "git.gtahub.st",
    "git.larpcity.xyz",
    "codeberg.org",
];

fn forge_repo(url: &str) -> Option<(&'static str, &str)> {
    let rest = url.strip_prefix("https://")?.trim_end_matches('/');
    let (host, name) = rest.split_once('/')?;
    let host = FORGES.iter().find(|h| host.eq_ignore_ascii_case(h))?;
    let name = name.trim_end_matches(".git");
    valid(name).then_some((*host, name))
}

fn fetch_bytes(url: &str, limit: u64) -> Option<(String, Vec<u8>)> {
    let response = crate::net::agent()
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(Duration::from_secs(20))
        .call()
        .ok()?;
    let kind = response.content_type().to_ascii_lowercase();
    let mut body = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(response.into_reader(), limit + 1),
        &mut body,
    )
    .ok()?;
    (body.len() as u64 <= limit && !body.is_empty()).then_some((kind, body))
}

fn encode(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (chunk[0] as u32) << 16
            | (*chunk.get(1).unwrap_or(&0) as u32) << 8
            | *chunk.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ABC[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

fn image_data(url: &str, limit: u64) -> Option<String> {
    let (kind, body) = fetch_bytes(url, limit)?;
    let kind = match kind.as_str() {
        "image/png" | "image/jpeg" | "image/webp" | "image/gif" | "image/svg+xml" => kind,
        _ => return None,
    };
    Some(format!("data:{kind};base64,{}", encode(&body)))
}

fn look_up_forge(repo: &str, host: &str, name: &str) -> PortImage {
    let info = fetch_bytes(&format!("https://{host}/api/v1/repos/{name}"), MAX_BODY)
        .and_then(|(_, body)| serde_json::from_slice::<serde_json::Value>(&body).ok());
    let branch = info
        .as_ref()
        .and_then(|i| i["default_branch"].as_str())
        .filter(|b| valid(&format!("b/{b}")))
        .unwrap_or("main")
        .to_owned();
    let own = info
        .as_ref()
        .and_then(|i| i["avatar_url"].as_str())
        .filter(|u| u.starts_with(&format!("https://{host}/")))
        .and_then(|u| image_data(u, 1 << 20));
    let logo = own.or_else(|| {
        ["assets/logo.png", "logo.png", "assets/logo.svg", "logo.svg"]
            .iter()
            .find_map(|file| {
                image_data(
                    &format!("https://{host}/{name}/raw/branch/{branch}/{file}"),
                    1 << 20,
                )
            })
    });
    let owner = || {
        info.as_ref()
            .and_then(|i| i["owner"]["avatar_url"].as_str())
            .filter(|u| u.starts_with(&format!("https://{host}/")))
            .and_then(|u| image_data(u, 512 << 10))
    };
    PortImage {
        repo: repo.to_string(),
        banner: None,
        avatar: logo.or_else(owner),
    }
}

pub(crate) fn port_images(repos: &[String]) -> Vec<PortImage> {
    images_in(image_cache_path(), repos)
}

pub(crate) fn mod_images(repos: &[String]) -> Vec<PortImage> {
    images_in(image_cache_path().with_file_name("mod-images.json"), repos)
}

fn images_in(path: std::path::PathBuf, repos: &[String]) -> Vec<PortImage> {
    let mut cache: ImageCache = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if now_secs().saturating_sub(cache.at) > IMAGE_KEEP_SECS {
        cache = ImageCache::default();
    }
    let mut changed = false;
    for repo in repos
        .iter()
        .filter(|r| valid(r) || forge_repo(r).is_some())
        .take(80)
    {
        if cache
            .images
            .iter()
            .any(|i| i.repo.eq_ignore_ascii_case(repo))
        {
            continue;
        }
        cache.images.push(match forge_repo(repo) {
            Some((host, name)) => look_up_forge(repo, host, name),
            None => look_up_image(repo),
        });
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

const CATALOG_URL: &str =
    "https://raw.githubusercontent.com/dazacode/gta6-mods-catalog/main/data/index.json";
const CATALOG_KEEP_SECS: u64 = 6 * 60 * 60;
const FEED_LIMIT: u64 = 8 << 20;

#[derive(Clone, Serialize, Debug, PartialEq)]
pub(crate) struct CatalogMod {
    pub id: String,
    pub keys: Vec<String>,
    pub name: String,
    pub summary: String,
    pub category: String,
    pub kind: String,
    pub version: Option<String>,
    pub license: Option<String>,
    pub repo: String,
    pub trust: String,
    pub checked: bool,
    pub updated: Option<String>,
    #[serde(default)]
    pub adult: bool,
    #[serde(default)]
    pub works: Vec<String>,
    pub needs: Option<String>,
    pub direct: Option<crate::dvr_mod_engine::Direct>,
    pub install: Option<InstallHint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vm6: Option<Box<crate::vicemods_feed::Vm6>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub deps: Vec<String>,
}

#[derive(Clone, Serialize, Debug, PartialEq)]
pub(crate) struct InstallHint {
    pub id: String,
    pub recipe: bool,
    pub blocked: Option<String>,
    pub gone: bool,
    pub host: bool,
}

pub(crate) fn annotate(list: &mut [CatalogMod]) {
    use crate::dvr_mod_recipes as book;
    for m in list {
        let recipe = book::recipe_for(&m.repo);
        let free = recipe.is_none();
        m.install = Some(InstallHint {
            id: recipe.map_or_else(
                || crate::dvr_mod_engine::library_id(&m.repo),
                |r| r.id.clone(),
            ),
            recipe: !free,
            blocked: if free {
                book::blocked(&m.repo).map(str::to_owned)
            } else {
                None
            },
            gone: free && book::gone(&m.repo),
            host: !free || m.direct.is_some() || book::host_of(&m.repo).is_some(),
        });
    }
}

pub(crate) fn url_key(repo: &str) -> String {
    let lower = repo.trim().to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let rest = rest
        .strip_prefix("www.")
        .unwrap_or(rest)
        .trim_end_matches('/');
    rest.strip_suffix(".git")
        .unwrap_or(rest)
        .trim_end_matches('/')
        .to_owned()
}

fn has_word(words: &str, list: &[&str]) -> bool {
    let padded: String = format!(" {words} ")
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '+' {
                c
            } else {
                ' '
            }
        })
        .collect();
    list.iter().any(|w| padded.contains(&format!(" {w} ")))
}

pub(crate) fn is_adult(words: &str) -> bool {
    has_word(
        &words.to_lowercase(),
        &[
            "nsfw", "nude", "nudity", "naked", "adult", "18+", "porn", "sex", "sexy", "lewd",
        ],
    )
}

pub(crate) fn unlocks_paid_content(words: &str) -> bool {
    let words = words.to_lowercase();
    PAID_UNLOCKS.iter().any(|w| words.contains(w))
        || (words.contains("unlock") && has_word(&words, &["ued", "vvc"]))
}

const MAC_ONLY: &[&str] = &["macos", "apple silicon", "metal", " mac "];
const RUNTIME_WORDS: &[&str] = &[
    "runtime",
    "recompilation",
    "compatibility",
    "boot",
    "dlls",
    "sdk",
    "workspace",
    "emulat",
];
const SKIPPED: &[&str] = &["ports", "research"];
const FILE_KINDS: &[&str] = &["tool", "utility", "graphics", "audio", "patch"];

fn windows_listed(words: &str) -> bool {
    [
        "windows,",
        "windows and",
        "windows &",
        "windows /",
        "and windows",
        ", windows",
        "& windows",
        "for windows",
        "on windows",
    ]
    .iter()
    .any(|w| words.contains(w))
}

fn other_platform_only(words: &str) -> bool {
    let padded = format!(" {words} ");
    let elsewhere = MAC_ONLY.iter().any(|w| padded.contains(w)) || words.contains("linux");
    elsewhere && !windows_listed(words)
}

fn for_pc(e: &serde_json::Value, words: &str) -> bool {
    let targets: Vec<&str> = e["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str())
        .collect();
    if targets.iter().any(|t| matches!(*t, "pc-port" | "pc")) {
        return true;
    }
    let kind = e["kind"].as_str().unwrap_or("");
    targets.contains(&"xbox")
        && FILE_KINDS.contains(&kind)
        && !words.trim().is_empty()
        && !RUNTIME_WORDS.iter().any(|w| words.contains(w))
        && (!words.contains("ps5") || words.contains("xbox"))
}

pub(crate) fn parse_catalog(body: &[u8]) -> Vec<CatalogMod> {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let text = |e: &serde_json::Value, key: &str| e[key].as_str().map(str::to_owned);
    let mut out: Vec<CatalogMod> = v["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["status"].as_str() == Some("verified"))
        .filter_map(|e| {
            let name = text(e, "name")?;
            let summary = text(e, "summary").unwrap_or_default();
            let category = text(e, "category").unwrap_or_default();
            let kind = text(e, "kind").unwrap_or_default();
            let repo = text(e, "repo").filter(|r| r.starts_with("https://"))?;
            let words = format!("{name} {summary}").to_lowercase();
            let about = summary.to_lowercase();
            if SKIPPED.contains(&category.as_str())
                || kind == "launcher"
                || !for_pc(e, &about)
                || other_platform_only(&words)
                || unlocks_paid_content(&words)
            {
                return None;
            }
            let id = text(e, "id")?;
            Some(CatalogMod {
                keys: vec![id.clone()],
                id,
                name,
                summary,
                category,
                kind,
                version: text(e, "version"),
                license: text(e, "license"),
                repo,
                trust: text(e, "trust").unwrap_or_else(|| "D".into()),
                checked: e["artifacts"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x["sha256"].is_string())),
                updated: text(e, "updated"),
                adult: is_adult(&words),
                works: Vec::new(),
                needs: None,
                direct: None,
                install: None,
                vm6: None,
                deps: Vec::new(),
            })
        })
        .collect();
    out.sort_by(|a, b| a.trust.cmp(&b.trust).then_with(|| a.name.cmp(&b.name)));
    out
}

const PORTWATCH_URLS: &[&str] = &[
    "https://portwatch-vi.xyz/data/mods.json",
    "https://raw.githubusercontent.com/4lwayz/portwatch-vi/main/data/mods.json",
];
const PAID_UNLOCKS: &[&str] = &[
    "ultimate edition",
    "vintage vice city",
    "unlock dlc",
    "dlc unlock",
    "unlock paid",
];

fn portwatch_category(category: &str, words: &str) -> &'static str {
    let has = |list: &[&str]| list.iter().any(|w| words.contains(w));
    match category {
        "graphics" => "graphics",
        "menus" => "menus",
        "hooks" | "fixes" => "tools",
        "multiplayer" => "online",
        "fun" => "fun",
        _ if has(&["radio", "audio", "music", "sound", "voice", "ringtone"]) => "audio",
        _ if has(&["vehicle", " car", "cars", "speedometer", "drive", "garage"]) => "vehicles",
        _ if has(&[" map", "maps", "interior", "world"]) => "maps",
        _ => "scripts",
    }
}

fn flagged(flag: &serde_json::Value) -> bool {
    match flag {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(on) => *on,
        serde_json::Value::Number(n) => n.as_f64() != Some(0.0),
        serde_json::Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn players_vouch(vote: &serde_json::Value) -> bool {
    let yes = vote["yes"].as_u64().unwrap_or(0);
    let all = vote["n"].as_u64().unwrap_or(yes).max(yes);
    let own = u64::from(vote["dev"].as_bool().unwrap_or(false));
    yes.saturating_sub(own) > 0 && yes * 2 > all
}

#[cfg(test)]
#[test]
fn a_port_counts_as_working_only_when_players_besides_the_developer_say_so() {
    let body = br#"{"mods":[
        {"id":"coop","name":"Co-op","repo":"v/coop","category":"multiplayer","works":[{"build":"cnf","name":"LarpCity","yes":1,"n":4,"dev":true},{"build":"larp-amd","name":"larp-amd","yes":2,"n":2}],"gh":{"description":"Story co-op."}},
        {"id":"own","name":"Own word","repo":"o/own","category":"fun","works":[{"build":"vodka","name":"vodka","yes":1,"n":1,"dev":true}],"gh":{"description":"Fun."}},
        {"id":"split","name":"Split","repo":"s/split","category":"fun","works":[{"build":"cnf","name":"LarpCity","yes":2,"n":4,"dev":true},{"build":"vodka","name":"vodka","yes":3,"n":5,"dev":true}],"gh":{"description":"Fun."}}
    ]}"#;
    let mods = parse_portwatch(body);
    let seen = |id: &str| {
        let m = mods.iter().find(|m| m.id == id).unwrap();
        (m.works.clone(), m.trust.clone())
    };
    assert_eq!(
        seen("pw-coop"),
        (vec!["larp-amd".to_owned()], "B".to_owned())
    );
    assert_eq!(seen("pw-own"), (Vec::<String>::new(), "C".to_owned()));
    assert_eq!(seen("pw-split"), (vec!["vodka".to_owned()], "B".to_owned()));
}

pub(crate) fn parse_portwatch(body: &[u8]) -> Vec<CatalogMod> {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let text = |e: &serde_json::Value, key: &str| e[key].as_str().map(str::to_owned);
    v["mods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| !flagged(&m["hidden"]) && !flagged(&m["gh"]["archived"]))
        .filter_map(|m| {
            let category = text(m, "category").unwrap_or_default();
            if category == "launchers" {
                return None;
            }
            let name = text(m, "name")?;
            let gh = &m["gh"];
            let summary = text(gh, "lead")
                .filter(|s| !s.is_empty())
                .or_else(|| text(gh, "description"))
                .unwrap_or_default();
            let words = format!(" {name} {summary} ").to_lowercase();
            if unlocks_paid_content(&words) || other_platform_only(&words) {
                return None;
            }
            let repo = text(m, "repoUrl")
                .filter(|u| u.starts_with("https://"))
                .or_else(|| {
                    text(m, "repo")
                        .filter(|r| super_plain_repo(r))
                        .map(|r| format!("https://github.com/{r}"))
                })?;
            let works: Vec<String> = m["works"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|x| players_vouch(x))
                .filter_map(|x| x["name"].as_str().map(str::trim))
                .filter(|n| !n.is_empty() && n.len() <= 40)
                .map(str::to_owned)
                .collect();
            let tested = !works.is_empty();
            let id = format!("pw-{}", text(m, "id")?);
            Some(CatalogMod {
                keys: vec![id.clone()],
                id,
                category: portwatch_category(&category, &words).to_owned(),
                name,
                summary,
                kind: "mod".to_owned(),
                version: text(&gh["release"], "tag"),
                license: text(gh, "licence"),
                repo,
                trust: if tested { "B".into() } else { "C".into() },
                checked: false,
                updated: text(gh, "pushedAt").or_else(|| text(m, "listedAt")),
                adult: is_adult(&words),
                works,
                needs: None,
                direct: None,
                install: None,
                vm6: None,
                deps: Vec::new(),
            })
        })
        .collect()
}

const VIPER_URL: &str = "https://viper-mods.com/mods.json";
const VIPER_PAGE: &str = "https://viper-mods.com/mods/";
const VIPER_HOME: &str = "github.com/viper-community/viper";
const SOURCE_HOSTS: &[&str] = &["github.com", "gitlab.com", "codeberg.org"];

fn viper_slug(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn source_page(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(host, path)| {
            SOURCE_HOSTS.iter().any(|h| host.eq_ignore_ascii_case(h))
                && path.split('/').filter(|p| !p.is_empty()).count() >= 2
                && !path.contains("..")
                && !path.contains(['?', '#', '\\', ' '])
        })
}

fn viper_category(words: &str) -> &'static str {
    let has = |list: &[&str]| list.iter().any(|w| words.contains(w));
    if has(&["trainer", "menu"]) {
        "menus"
    } else if has(&["co-op", "coop", "multiplayer"]) {
        "online"
    } else if has(&["radio", "music", " ost "]) {
        "audio"
    } else if has(&["vehicle", "transmission", "wheel", "aircraft", "drive-by"]) {
        "vehicles"
    } else if has(&[
        " map ",
        "atlas",
        "waypoint",
        "doors",
        "safehouse",
        " house ",
    ]) {
        "maps"
    } else if has(&[
        " fps ",
        "performance",
        "first person",
        "camera",
        "screenshot",
        " vr ",
    ]) {
        "graphics"
    } else {
        "scripts"
    }
}

pub(crate) fn parse_viper(body: &[u8]) -> Vec<CatalogMod> {
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) else {
        return Vec::new();
    };
    let text = |e: &serde_json::Value, key: &str| {
        e[key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    v["mods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["status"].is_null())
        .filter_map(|m| {
            let slug = text(m, "id").filter(|id| viper_slug(id))?;
            let name = text(m, "name")?;
            let summary = text(m, "description").unwrap_or_default();
            let tags: Vec<String> = m["tags"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|t| t.as_str())
                .map(|t| t.trim().to_lowercase())
                .collect();
            let words = format!(" {name} {summary} ").to_lowercase();
            if unlocks_paid_content(&words) || other_platform_only(&words) {
                return None;
            }
            let source = text(m, "source")
                .filter(|s| source_page(s))
                .filter(|s| url_key(s) != VIPER_HOME);
            let named = format!(" {} {} ", name.to_lowercase(), tags.join(" "))
                .replace(['(', ')', '&', ','], " ");
            let id = format!("viper-{slug}");
            let direct = match (text(m, "url"), text(m, "sha256"), text(m, "file")) {
                (Some(url), Some(sha256), Some(file)) => Some(crate::dvr_mod_engine::Direct {
                    url,
                    sha256: sha256.to_ascii_lowercase(),
                    file,
                }),
                _ => None,
            }
            .filter(|d| {
                d.url.starts_with("https://viper-mods.com/")
                    && d.sha256.len() == 64
                    && d.sha256.chars().all(|c| c.is_ascii_hexdigit())
                    && crate::dvr_mod_install::plain_file_name(&d.file)
                    && d.file.to_ascii_lowercase().ends_with(".dll")
            });
            Some(CatalogMod {
                keys: vec![id.clone()],
                id,
                category: viper_category(&named).to_owned(),
                kind: "mod".to_owned(),
                version: text(m, "version"),
                license: text(m, "license"),
                trust: if source.is_some() { "B" } else { "C" }.to_owned(),
                repo: source.unwrap_or_else(|| format!("{VIPER_PAGE}{slug}")),
                checked: m["sha256"]
                    .as_str()
                    .is_some_and(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit())),
                updated: text(m, "publishedAt"),
                adult: is_adult(&words),
                works: Vec::new(),
                needs: Some("VIper".to_owned()),
                direct,
                install: None,
                vm6: None,
                deps: Vec::new(),
                name,
                summary,
            })
        })
        .collect()
}

const FROM_PORT_DOCS: &[(&str, &str, &str, &str, &str)] = &[(
    "VI-Ultrawide",
    "https://github.com/outcome/VI-Ultrawide",
    "graphics",
    "MIT",
    "A drop-in dxgi.dll that brings ultrawide and any-resolution support to build 1.0.2.1, with a properly scaled HUD. It works with VIctory, CNF / LARP, PengVIn, Mandy / Leonida and their forks; VODKA has it built in.",
)];

const CURATED: &str = include_str!("../catalog/curated.json");

#[derive(Deserialize)]
struct Curated {
    id: String,
    name: String,
    summary: String,
    category: String,
    #[serde(default)]
    license: Option<String>,
    repo: String,
    #[serde(default)]
    adult: bool,
    #[serde(default)]
    needs: Option<String>,
}

pub(crate) fn curated() -> Vec<CatalogMod> {
    serde_json::from_str::<Vec<Curated>>(CURATED)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.repo.starts_with("https://"))
        .map(|m| CatalogMod {
            keys: vec![m.id.clone()],
            id: m.id,
            name: m.name,
            summary: m.summary,
            category: m.category,
            kind: "mod".to_owned(),
            version: None,
            license: m.license,
            repo: m.repo,
            trust: "C".to_owned(),
            checked: false,
            updated: None,
            adult: m.adult,
            works: Vec::new(),
            needs: m.needs,
            direct: None,
            install: None,
            vm6: None,
            deps: Vec::new(),
        })
        .collect()
}

#[cfg(test)]
#[test]
fn every_curated_mod_has_a_safe_link_a_known_category_and_its_own_id() {
    let mods = curated();
    assert!(mods.len() >= 100, "{}", mods.len());
    let cats = [
        "menus", "tools", "scripts", "fun", "graphics", "audio", "vehicles", "maps", "online",
    ];
    let mut ids = std::collections::BTreeSet::new();
    for m in &mods {
        assert!(m.repo.starts_with("https://"), "{}", m.repo);
        assert!(
            cats.contains(&m.category.as_str()),
            "{} {}",
            m.id,
            m.category
        );
        assert!(!m.summary.is_empty() && !m.name.is_empty(), "{}", m.id);
        assert!(ids.insert(m.id.clone()), "{} twice", m.id);
        assert!(!hidden(&m.repo), "{}", m.repo);
    }
}

fn from_port_docs() -> Vec<CatalogMod> {
    FROM_PORT_DOCS
        .iter()
        .map(|(name, repo, category, license, summary)| CatalogMod {
            id: url_key(repo),
            keys: Vec::new(),
            name: (*name).to_owned(),
            summary: (*summary).to_owned(),
            category: (*category).to_owned(),
            kind: "mod".to_owned(),
            version: None,
            license: Some((*license).to_owned()),
            repo: (*repo).to_owned(),
            trust: "C".to_owned(),
            checked: false,
            updated: None,
            adult: false,
            works: Vec::new(),
            needs: None,
            direct: None,
            install: None,
            vm6: None,
            deps: Vec::new(),
        })
        .collect()
}

fn super_plain_repo(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let ok = |p: Option<&str>| {
        p.is_some_and(|p| {
            !p.is_empty()
                && !p.contains("..")
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        })
    };
    ok(parts.next()) && ok(parts.next()) && parts.next().is_none()
}

fn repo_key(repo: &str) -> String {
    repo.trim()
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .trim_start_matches("https://")
        .trim_start_matches("www.")
        .trim_start_matches("github.com/")
        .to_ascii_lowercase()
}

const HIDDEN: &[&str] = &[
    "geckomacabre/conch",
    "ianjos1993/tekilalaunchergtavi",
    "kxbqn03/sixm-pro",
    "jalquezar/scarlettlauncher",
    "poxaricky/vicemp-gtavi",
    "peagag/gta6-coop-mod",
    "altify-developing/altify-mp",
    "wesmagador/gta6-mp",
    "git.gtahub.st/saiukiawtff/sixonline",
];

fn hidden(repo: &str) -> bool {
    HIDDEN.contains(&repo_key(repo).as_str())
}

#[cfg(test)]
#[test]
fn unsafe_online_projects_never_reach_the_library() {
    let mod_at = |repo: &str| CatalogMod {
        id: repo.to_owned(),
        keys: Vec::new(),
        name: repo.to_owned(),
        summary: String::new(),
        category: "online".into(),
        kind: "mod".into(),
        version: None,
        license: None,
        repo: repo.to_owned(),
        trust: "C".into(),
        checked: false,
        updated: None,
        adult: false,
        works: Vec::new(),
        needs: None,
        direct: None,
        install: None,
        vm6: None,
        deps: Vec::new(),
    };
    let out = merge_catalogs(vec![vec![
        mod_at("https://github.com/Geckomacabre/conch"),
        mod_at("https://github.com/kxbqn03/sixm-pro/"),
        mod_at("https://git.gtahub.st/saiukiawtff/SixOnline"),
        mod_at("https://github.com/traidy2222/sixm"),
    ]]);
    let names: Vec<&str> = out.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["https://github.com/traidy2222/sixm"]);
}

fn name_key(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(crate) fn merge_catalogs(lists: Vec<Vec<CatalogMod>>) -> Vec<CatalogMod> {
    let mut out: Vec<CatalogMod> = Vec::new();
    for m in lists.into_iter().flatten().filter(|m| !hidden(&m.repo)) {
        let key = repo_key(&m.repo);
        let by_name = m.vm6.is_some() && !crate::vicemods_feed::plain_repo(&m.repo);
        let at = out
            .iter()
            .position(|o| repo_key(&o.repo) == key)
            .or_else(|| {
                let name = name_key(&m.name);
                out.iter().position(|o| {
                    by_name && o.vm6.is_none() && !name.is_empty() && name_key(&o.name) == name
                })
            });
        match at.map(|i| &mut out[i]) {
            Some(o) => {
                if m.updated > o.updated {
                    o.updated = m.updated.clone();
                    if m.version.is_some() {
                        o.version = m.version.clone();
                    }
                }
                if o.summary.is_empty() {
                    o.summary = m.summary;
                }
                if o.version.is_none() {
                    o.version = m.version;
                }
                if o.license.is_none() {
                    o.license = m.license;
                }
                o.adult |= m.adult;
                if o.direct.is_none() {
                    o.direct = m.direct;
                }
                if o.vm6.is_none() {
                    o.vm6 = m.vm6;
                }
                for dep in m.deps {
                    if !o.deps.contains(&dep) {
                        o.deps.push(dep);
                    }
                }
                for port in m.works {
                    if !o.works.contains(&port) {
                        o.works.push(port);
                    }
                }
                for k in m.keys {
                    if !o.keys.contains(&k) {
                        o.keys.push(k);
                    }
                }
            }
            None => out.push(m),
        }
    }
    for m in &mut out {
        let own = url_key(&m.repo);
        if !m.keys.contains(&own) {
            m.keys.push(own);
        }
    }
    out.sort_by(|a, b| a.trust.cmp(&b.trust).then_with(|| a.name.cmp(&b.name)));
    out
}

fn host_of(url: &str) -> Option<String> {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .filter(|host| !host.is_empty())
        .map(str::to_ascii_lowercase)
}

fn same_host(asked: &str, got: &str) -> bool {
    host_of(asked).is_some_and(|host| host_of(got) == Some(host))
}

fn fetch_feed(url: &str, parse: fn(&[u8]) -> Vec<CatalogMod>) -> Option<Vec<u8>> {
    let response = crate::net::agent()
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(Duration::from_secs(20))
        .call()
        .ok()?;
    if !same_host(url, response.get_url()) {
        return None;
    }
    let body = crate::net::capped(response, FEED_LIMIT).ok()?;
    (!parse(&body).is_empty()).then_some(body)
}

fn cached_feed(urls: &[&str], file: &str, parse: fn(&[u8]) -> Vec<CatalogMod>) -> Vec<CatalogMod> {
    let path = image_cache_path().with_file_name(file);
    let fresh = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age.as_secs() < CATALOG_KEEP_SECS);
    let kept = std::fs::read(&path).ok();
    if fresh {
        if let Some(found) = kept.as_deref().map(parse).filter(|f| !f.is_empty()) {
            return found;
        }
    }
    if let Some(body) = urls.iter().find_map(|url| fetch_feed(url, parse)) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, &body);
        return parse(&body);
    }
    kept.as_deref().map(parse).unwrap_or_default()
}

pub(crate) fn catalog() -> Vec<CatalogMod> {
    let mut lists: Vec<Vec<CatalogMod>> = std::thread::scope(|scope| {
        [
            scope.spawn(|| cached_feed(&[CATALOG_URL], "mods-catalog.json", parse_catalog)),
            scope
                .spawn(|| cached_feed(PORTWATCH_URLS, "mods-portwatch-live.json", parse_portwatch)),
            scope.spawn(|| cached_feed(&[VIPER_URL], "mods-viper.json", parse_viper)),
            scope.spawn(crate::vicemods_feed::catalog),
        ]
        .into_iter()
        .map(|waiting| waiting.join().unwrap_or_default())
        .collect()
    });
    let vice_mods = lists.pop().unwrap_or_default();
    lists.push(from_port_docs());
    lists.push(curated());
    lists.push(vice_mods);
    let mut out = merge_catalogs(lists);
    annotate(&mut out);
    out
}

#[cfg(test)]
#[test]
fn portwatch_mods_join_the_library_without_launchers_or_unlockers() {
    let body = br#"{"mods":[
        {"id":"speedo","name":"Speedometer","repo":"larbob1/Lards-Speedometer-","category":"other","works":[{"build":"vodka","name":"vodka","yes":3,"n":4},{"build":"cnf","name":"LarpCity","yes":0,"n":1}],"gh":{"lead":"A customizable speedometer for vehicles.","licence":"MIT","pushedAt":"2026-12-11T19:38:03Z","release":{"tag":"v0.8.0"}}},
        {"id":"lnch","name":"Some Launcher","repo":"a/b","category":"launchers","gh":{}},
        {"id":"paid","name":"Ultimate Edition unlocker","repo":"c/d","category":"fun","gh":{}},
        {"id":"ued","name":"VI Larp UED VVC Unlocker","repo":"q/u","category":"other","gh":{"description":"Windows installer with backup and restore."}},
        {"id":"evil","name":"Evil","repo":"x/../../y","category":"fun","gh":{}},
        {"id":"gl","name":"Trainer","repo":"g/h","repoUrl":"https://gitlab.com/g/h","category":"menus","gh":{"description":"Trainer"}},
        {"id":"hid","name":"Hidden","repo":"e/f","category":"fun","hidden":true,"gh":{}},
        {"id":"cops","name":"Leonida Patrol","repo":"z/patrol","category":"fun","gh":{"description":"Police mod: crack down on crime, traffic stops."}},
        {"id":"spicy","name":"Spicy outfits","repo":"s/p","category":"fun","gh":{"description":"NSFW outfits, 18+ only."}},
        {"id":"old","name":"Moved away","repo":"o/ld","category":"multiplayer","gh":{"archived":true,"description":"No longer developed here."}},
        {"id":"gone","name":"Gone","repo":"g/one","category":"fun","hidden":"gone","gh":null},
        {"id":"bridge","name":"Radio bridge","repo":"b/r","category":"fixes","gh":{"description":"Compatibility bridge for VODKA."}}
    ]}"#;
    let mods = parse_portwatch(body);
    let ids: Vec<&str> = mods.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        ids,
        ["pw-speedo", "pw-gl", "pw-cops", "pw-spicy", "pw-bridge"]
    );
    assert_eq!(mods[4].category, "tools");
    assert_eq!(mods[0].keys, ["pw-speedo"]);
    assert_eq!(mods[0].needs, None);
    assert_eq!(mods[0].works, ["vodka"]);
    assert_eq!(mods[2].category, "fun");
    assert!(!mods[2].adult);
    assert!(mods[3].adult);
    assert_eq!(mods[0].category, "vehicles");
    assert_eq!(mods[0].trust, "B");
    assert_eq!(mods[0].version.as_deref(), Some("v0.8.0"));
    assert_eq!(
        mods[0].repo,
        "https://github.com/larbob1/Lards-Speedometer-"
    );
    assert_eq!(mods[1].category, "menus");
    assert_eq!(mods[1].repo, "https://gitlab.com/g/h");
    let older = CatalogMod {
        id: "c-speedo".into(),
        keys: vec!["c-speedo".into()],
        name: "Speedometer".into(),
        summary: String::new(),
        category: "vehicles".into(),
        kind: "mod".into(),
        version: Some("v0.1.0".into()),
        license: None,
        repo: "https://github.com/larbob1/Lards-Speedometer-".into(),
        trust: "A".into(),
        checked: true,
        updated: Some("2026-12-01".into()),
        adult: false,
        works: Vec::new(),
        needs: None,
        direct: None,
        install: None,
        vm6: None,
        deps: Vec::new(),
    };
    let merged = merge_catalogs(vec![vec![older], mods]);
    assert_eq!(merged.len(), 5);
    let speedo = merged.iter().find(|m| m.id == "c-speedo").unwrap();
    assert_eq!(speedo.version.as_deref(), Some("v0.8.0"));
    assert!(!speedo.summary.is_empty());
    assert_eq!(
        speedo.keys,
        [
            "c-speedo",
            "pw-speedo",
            "github.com/larbob1/lards-speedometer-"
        ]
    );
    let trainer = merged.iter().find(|m| m.id == "pw-gl").unwrap();
    assert_eq!(trainer.keys, ["pw-gl", "gitlab.com/g/h"]);
}

#[cfg(test)]
#[test]
fn viper_store_mods_are_listed_with_their_page_and_need_viper() {
    let body = br#"{"version":1,"mods":[
        {"id":"spotify-radio","name":"Spotify Radio","description":"Your Spotify on the radio wheel.","source":"https://github.com/viper-mods/mod-spotify-radio","license":"MIT","version":"1.2.0","sha256":"2d108982eec064ad2956892521be90ee93d581571dcc504dc4685d0422fd3c50"},
        {"id":"noclip-menu","name":"Noclip Menu","description":"Fly through walls.","sha256":"bad"},
        {"id":"broken","name":"Broken","description":"Needs a rebuild.","status":"maintenance_required","source":"https://github.com/a/broken"},
        {"id":"Bad/Id","name":"Bad id","description":"x","source":"https://github.com/a/b"},
        {"id":"home","name":"Home","description":"Framework example.","source":"https://github.com/viper-community/viper"},
        {"id":"elsewhere","name":"Elsewhere","description":"Off-site.","source":"https://evil.example/a/b"},
        {"id":"unlock","name":"Ultimate Edition unlocker","description":"x","source":"https://github.com/u/e"},
        {"id":"gta6-nude","name":"GTA6 NUDE","description":"Removes clothing.","source":"https://github.com/n/u"},
        {"id":"couch-coop","name":"Couch Co-op","description":"Two players.","tags":["coop"],"source":"https://github.com/viper-community/viper/tree/main/mods/coop"}
    ]}"#;
    let mods = parse_viper(body);
    let ids: Vec<&str> = mods.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "viper-spotify-radio",
            "viper-noclip-menu",
            "viper-home",
            "viper-elsewhere",
            "viper-gta6-nude",
            "viper-couch-coop"
        ]
    );
    assert_eq!(
        mods[0].repo,
        "https://github.com/viper-mods/mod-spotify-radio"
    );
    assert_eq!(mods[0].category, "audio");
    assert_eq!(mods[0].trust, "B");
    assert!(mods[0].checked);
    assert_eq!(mods[0].needs.as_deref(), Some("VIper"));
    assert_eq!(mods[0].keys, ["viper-spotify-radio"]);
    assert_eq!(mods[1].repo, "https://viper-mods.com/mods/noclip-menu");
    assert_eq!(mods[1].category, "menus");
    assert_eq!(mods[1].trust, "C");
    assert!(!mods[1].checked);
    assert_eq!(mods[2].repo, "https://viper-mods.com/mods/home");
    assert_eq!(mods[3].repo, "https://viper-mods.com/mods/elsewhere");
    assert!(mods[4].adult);
    assert_eq!(mods[5].category, "online");
    assert!(parse_viper(b"not json").is_empty());
}

#[cfg(test)]
#[test]
fn every_mod_gets_a_stable_key() {
    assert_eq!(
        url_key("https://www.GitHub.com/Outcome/VI-Ultrawide.git/"),
        "github.com/outcome/vi-ultrawide"
    );
    assert_eq!(url_key("https://gitlab.com/a/b/"), "gitlab.com/a/b");
    let docs = from_port_docs();
    assert!(docs.iter().all(|m| m.repo.starts_with("https://")));
    let merged = merge_catalogs(vec![docs]);
    let wide = merged.iter().find(|m| m.name == "VI-Ultrawide").unwrap();
    assert_eq!(wide.keys, ["github.com/outcome/vi-ultrawide"]);
    assert_eq!(wide.id, "github.com/outcome/vi-ultrawide");
}

#[cfg(test)]
#[test]
fn feeds_must_answer_from_the_host_that_was_asked() {
    assert!(same_host(
        "https://portwatch-vi.xyz/data/mods.json",
        "https://PortWatch-VI.xyz/data/mods.json?x=1"
    ));
    assert!(!same_host(
        "https://portwatch-vi.xyz/data/mods.json",
        "https://portwatch-vi.xyz.evil.example/data/mods.json"
    ));
    assert!(!same_host(
        "https://viper-mods.com/mods.json",
        "http://viper-mods.com/mods.json"
    ));
    assert!(!same_host("http://a.example/x", "http://a.example/x"));
    assert!(PORTWATCH_URLS
        .iter()
        .chain([&CATALOG_URL, &VIPER_URL])
        .all(|url| url.starts_with("https://")));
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
    fn pictures_are_encoded_like_the_standard() {
        assert_eq!(encode(b""), "");
        assert_eq!(encode(b"f"), "Zg==");
        assert_eq!(encode(b"fo"), "Zm8=");
        assert_eq!(encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn ports_off_github_are_looked_up_on_known_sites_only() {
        assert_eq!(
            forge_repo("https://clearfieldswimming.com/leonida/mandy"),
            Some(("clearfieldswimming.com", "leonida/mandy"))
        );
        assert_eq!(
            forge_repo("https://git.gtahub.st/recklessfish/CNF-Larp.git"),
            Some(("git.gtahub.st", "recklessfish/CNF-Larp"))
        );
        assert_eq!(forge_repo("https://evil.example/a/b"), None);
        assert_eq!(forge_repo("http://codeberg.org/a/b"), None);
        assert_eq!(forge_repo("https://codeberg.org/a/../b"), None);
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

    #[test]
    fn the_catalog_keeps_pc_mods_that_are_checked() {
        let body = br#"{"entries":[
          {"id":"a","name":"Save Garage","summary":"Save editor","category":"tools","kind":"tool","targets":["pc-port"],"status":"verified","repo":"https://github.com/x/save","trust":"A","artifacts":[{"sha256":"ab"}]},
          {"id":"b","name":"Port","summary":"a port","category":"ports","kind":"tool","targets":["pc-port"],"status":"verified","repo":"https://github.com/x/port","trust":"A"},
          {"id":"c","name":"Mac thing","summary":"runs on Apple Silicon","category":"tools","kind":"tool","targets":["pc-port"],"status":"verified","repo":"https://github.com/x/mac","trust":"A"},
          {"id":"d","name":"Menu","summary":"trainer","category":"scripts","kind":"menu","targets":["pc"],"status":"placeholder","repo":"https://github.com/x/menu","trust":"B"},
          {"id":"e","name":"Trainer","summary":"trainer","category":"scripts","kind":"menu","targets":["pc"],"status":"verified","repo":"https://github.com/x/trainer","trust":"B"}
        ]}"#;
        let found = parse_catalog(body);
        let names: Vec<&str> = found.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Save Garage", "Trainer"]);
        assert!(found[0].checked);
        assert!(!found[1].checked);
    }

    #[test]
    fn the_catalog_keeps_pc_tools_that_name_other_systems() {
        let body = br#"{"entries":[
          {"id":"1","name":"save-garage","summary":"Save editor for GTA VI story mode: PS5 saves through the console's own Data Transfer","category":"tools","kind":"tool","targets":["ps5-jailbreak","xbox","pc-port"],"status":"verified","repo":"https://github.com/x/1","trust":"A"},
          {"id":"2","name":"gta6-ps5-to-victory","summary":"transfer your PS5 save to PC","category":"scripts","kind":"utility","targets":["ps5-jailbreak","xbox","pc-port"],"status":"verified","repo":"https://github.com/x/2","trust":"A"},
          {"id":"3","name":"openRAGE","summary":"OpenIV alternative for Windows, Linux and Mac.","category":"tools","kind":"tool","targets":["ps5-jailbreak","pc-port"],"status":"verified","repo":"https://github.com/x/3","trust":"A"},
          {"id":"4","name":"nativ64","summary":"Windows host APIs reimplemented natively on Linux","category":"tools","kind":"tool","targets":["xbox","pc-port"],"status":"verified","repo":"https://github.com/x/4","trust":"A"},
          {"id":"5","name":"VIvid","summary":"GTA VI running natively on Apple Silicon, with Rust and Metal","category":"tools","kind":"tool","targets":["xbox","pc-port"],"status":"verified","repo":"https://github.com/x/5","trust":"A"},
          {"id":"6","name":"SixNG","summary":"Asset extractor for your own GTA VI install (Xbox Series, RPF9)","category":"tools","kind":"tool","targets":["xbox"],"status":"verified","repo":"https://github.com/x/6","trust":"A"},
          {"id":"7","name":"vesper","summary":"DirectX 12 compatibility and renderer-porting runtime for Xbox Series titles","category":"tools","kind":"tool","targets":["xbox"],"status":"verified","repo":"https://github.com/x/7","trust":"A"},
          {"id":"8","name":"gta6-mnk-mod","summary":"Mouse & keyboard for GTA VI on PS5 (chiaki-ng Remote Play)","category":"tools","kind":"tool","targets":["ps5-jailbreak","xbox"],"status":"verified","repo":"https://github.com/x/8","trust":"A"},
          {"id":"9","name":"VI-Patch","summary":"VI patches for PS5","category":"scripts","kind":"patch","targets":["ps5-jailbreak"],"status":"verified","repo":"https://github.com/x/9","trust":"A","updated":"2026-12-01"}
        ]}"#;
        let mut names: Vec<String> = parse_catalog(body).into_iter().map(|m| m.name).collect();
        names.sort();
        assert_eq!(
            names,
            ["SixNG", "gta6-ps5-to-victory", "openRAGE", "save-garage"]
        );
    }
}

#[cfg(test)]
#[test]
fn every_library_card_knows_how_its_mod_installs() {
    let card = |repo: &str| CatalogMod {
        id: repo.to_owned(),
        keys: Vec::new(),
        name: repo.to_owned(),
        summary: String::new(),
        category: "tools".into(),
        kind: "mod".into(),
        version: None,
        license: None,
        repo: repo.to_owned(),
        trust: "C".into(),
        checked: false,
        updated: None,
        adult: false,
        works: Vec::new(),
        needs: None,
        direct: None,
        install: None,
        vm6: None,
        deps: Vec::new(),
    };
    let mut list = vec![
        card("https://github.com/letilav0/VISE"),
        card("https://github.com/sebastttt/NoVignette"),
        card("https://github.com/ultimatejeeves/vodka-tube"),
        card("https://github.com/larpcity/larp"),
        card("https://github.com/sebbeeee/foxhound"),
        card("https://vicemods6.com/mods/someone/other"),
        card("https://git.gtahub.st/SunBurnOffical/SunBurn"),
    ];
    annotate(&mut list);
    let hint = |i: usize| list[i].install.clone().unwrap();
    assert_eq!((hint(0).id.as_str(), hint(0).recipe), ("vise", true));
    assert_eq!(hint(1).id, "lib-github-com-sebastttt-novignette");
    assert!(hint(1).host && !hint(1).recipe && !hint(1).gone && hint(1).blocked.is_none());
    assert_eq!(hint(2).blocked.as_deref(), Some("patch_exe"));
    assert!(hint(3).gone, "taken down by the DMCA notice");
    assert!(hint(4).gone);
    assert!(!hint(5).host);
    assert!(hint(6).host);
    let viper = parse_viper(br#"{"mods":[
        {"id":"radio","name":"Radio","description":"x","file":"radio.dll","url":"https://viper-mods.com/mods/radio.dll?v=1.0","sha256":"2D108982EEC064AD2956892521BE90EE93D581571DCC504DC4685D0422FD3C50"},
        {"id":"far","name":"Far","description":"x","file":"far.dll","url":"https://evil.example/far.dll","sha256":"2d108982eec064ad2956892521be90ee93d581571dcc504dc4685d0422fd3c50"},
        {"id":"odd","name":"Odd","description":"x","file":"../odd.dll","url":"https://viper-mods.com/x","sha256":"2d108982eec064ad2956892521be90ee93d581571dcc504dc4685d0422fd3c50"}
    ]}"#);
    let direct = viper[0].direct.clone().unwrap();
    assert_eq!(direct.file, "radio.dll");
    assert_eq!(
        direct.sha256,
        "2d108982eec064ad2956892521be90ee93d581571dcc504dc4685d0422fd3c50"
    );
    assert!(viper[1].direct.is_none() && viper[2].direct.is_none());
}
