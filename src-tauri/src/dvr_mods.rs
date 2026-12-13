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

const FORGES: &[&str] = &[
    "clearfieldswimming.com",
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
    let response = ureq::get(url)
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

#[derive(Clone, Serialize, Debug, PartialEq)]
pub(crate) struct CatalogMod {
    pub id: String,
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
            {
                return None;
            }
            Some(CatalogMod {
                id: text(e, "id")?,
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
            })
        })
        .collect();
    out.sort_by(|a, b| a.trust.cmp(&b.trust).then_with(|| a.name.cmp(&b.name)));
    out
}

pub(crate) fn catalog() -> Vec<CatalogMod> {
    let path = image_cache_path().with_file_name("mods-catalog.json");
    let fresh = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age.as_secs() < CATALOG_KEEP_SECS);
    let kept = std::fs::read(&path).ok();
    if fresh {
        if let Some(found) = kept.as_deref().map(parse_catalog).filter(|f| !f.is_empty()) {
            return found;
        }
    }
    let fetched = ureq::get(CATALOG_URL)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(Duration::from_secs(20))
        .call()
        .ok()
        .and_then(|r| {
            use std::io::Read;
            let mut body: Vec<u8> = Vec::new();
            r.into_reader()
                .take(8 << 20)
                .read_to_end(&mut body)
                .ok()
                .map(|_| body)
        })
        .filter(|body: &Vec<u8>| !parse_catalog(body).is_empty());
    if let Some(body) = fetched {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, &body);
        return parse_catalog(&body);
    }
    kept.as_deref().map(parse_catalog).unwrap_or_default()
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
