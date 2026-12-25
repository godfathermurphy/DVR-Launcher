use crate::dvr_mods::CatalogMod;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(crate) const API: &str = "https://api.vicemods6.com";
pub(crate) const SITE: &str = "https://vicemods6.com/mods/";
const MEDIA: &str = "https://api.vicemods6.com/media/";
const PAGE_SIZE: usize = 48;
const MAX_PAGES: usize = 8;
const LIST_LIMIT: u64 = 4 << 20;
const DETAIL_LIMIT: u64 = 2 << 20;
const KEEP_SECS: u64 = 6 * 60 * 60;
const DETAIL_BUDGET: Duration = Duration::from_secs(40);
const DETAIL_WORKERS: usize = 4;
const CACHE_FILE: &str = "mods-vicemods.json";

pub(crate) const SOURCE_HOSTS: &[&str] = &[
    "github.com",
    "gitlab.com",
    "codeberg.org",
    "git.gtahub.st",
    "git.larpcity.xyz",
    "codefloe.com",
    "clearfieldswimming.com",
    "git.getmandy.ch",
];
const LABELS: &[&str] = &[
    "github",
    "source",
    "source code",
    "gitlab",
    "gitea",
    "codeberg",
    "repository",
    "repo",
];
const DEPENDENCIES: &[(&str, &str)] = &[
    ("vicemods/vicehook", "vicehook"),
    ("vicemods/vise-menu", "vise"),
    ("vicemods/kerosene", "kerosene"),
    ("vicemods/viper-support", "viper"),
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Vm6 {
    pub owner: String,
    pub slug: String,
    pub page: String,
    pub author: String,
    pub handle: String,
    pub verified: bool,
    pub thumb: Option<String>,
    pub size: Option<u64>,
    pub downloads: u64,
    pub followers: u64,
    pub rating: Option<f64>,
    pub ratings: u64,
    pub categories: Vec<String>,
    pub tags: Vec<String>,
    pub code: bool,
    pub builds: Vec<String>,
    pub published: Option<String>,
    pub kind: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Item {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub version: Option<String>,
    pub updated: Option<String>,
    pub nsfw: bool,
    pub card: Vm6,
    pub page_owner: String,
    pub page_slug: String,
    pub detail_for: Option<String>,
    pub source: Option<String>,
    pub license: Option<String>,
    pub deps: Vec<String>,
    pub warned: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Detail {
    pub source: Option<String>,
    pub license: Option<String>,
    pub deps: Vec<String>,
    pub warned: bool,
}

fn plain(s: &str, max: usize) -> Option<String> {
    let s = s.trim();
    (!s.is_empty() && s.chars().count() <= max && !s.chars().any(char::is_control))
        .then(|| s.to_owned())
}

fn text(v: &Value, max: usize) -> Option<String> {
    v.as_str().and_then(|s| plain(s, max))
}

fn id_pair(v: &Value) -> Option<(String, String)> {
    let owner = v["owner"].as_str()?;
    let slug = v["slug"].as_str()?;
    (crate::vicemods_bridge::is_id(owner) && crate::vicemods_bridge::is_id(slug))
        .then(|| (owner.to_owned(), slug.to_owned()))
}

pub(crate) fn media_url(url: &str) -> bool {
    url.starts_with(MEDIA)
        && url.len() <= 512
        && !url.contains("..")
        && !url.chars().any(|c| {
            c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>' | '\\')
        })
}

fn small(url: &str) -> String {
    if url.contains('?') {
        url.to_owned()
    } else {
        format!("{url}?w=640")
    }
}

fn builds_of(v: &Value) -> Vec<String> {
    let list: Vec<String> = match v {
        Value::String(s) => serde_json::from_str(s).unwrap_or_default(),
        Value::Array(a) => a
            .iter()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    };
    list.into_iter()
        .filter(|b| {
            (1..=16).contains(&b.len()) && b.chars().all(|c| c.is_ascii_digit() || c == '.')
        })
        .take(8)
        .collect()
}

fn words(v: &Value, max: usize) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str())
        .filter(|s| {
            (1..=32).contains(&s.len())
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | ' '))
        })
        .map(|s| s.to_ascii_lowercase())
        .take(max)
        .collect()
}

pub(crate) fn parse_item(v: &Value) -> Option<Item> {
    let id = text(&v["id"], 64).filter(|s| s.chars().all(|c| c.is_ascii_alphanumeric()))?;
    let (owner, slug) = id_pair(&v["ref"])?;
    let (page_owner, page_slug) = id_pair(&v["page"]).unwrap_or((owner.clone(), slug.clone()));
    let name = text(&v["name"], 120)?;
    let author = &v["author"];
    let latest = &v["latestVersion"];
    let stats = &v["stats"];
    let card = Vm6 {
        page: format!("{SITE}{page_owner}/{page_slug}"),
        author: text(&author["displayName"], 64)
            .or_else(|| text(&author["handle"], 64))
            .unwrap_or_else(|| owner.clone()),
        handle: text(&author["handle"], 64)
            .filter(|h| crate::vicemods_bridge::is_id(h))
            .unwrap_or_default(),
        verified: author["verified"].as_bool().unwrap_or(false),
        thumb: text(&v["thumbnail"]["url"], 512)
            .filter(|u| media_url(u))
            .map(|u| small(&u)),
        size: latest["sizeBytes"].as_u64(),
        downloads: stats["downloads"].as_u64().unwrap_or(0),
        followers: stats["followers"].as_u64().unwrap_or(0),
        rating: stats["rating"]["avg"]
            .as_f64()
            .filter(|r| (0.0..=5.0).contains(r)),
        ratings: stats["rating"]["count"].as_u64().unwrap_or(0),
        categories: words(&v["categories"], 6),
        tags: words(&v["tags"], 12),
        code: v["hasCode"].as_bool().unwrap_or(false),
        builds: builds_of(&latest["gameBuilds"]),
        published: text(&v["publishedAt"], 40),
        kind: text(&v["kind"], 24)
            .filter(|k| k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
            .unwrap_or_default(),
        owner,
        slug,
    };
    Some(Item {
        id,
        name,
        summary: text(&v["summary"], 600).unwrap_or_default(),
        version: text(&latest["version"], 40),
        updated: text(&v["updatedAt"], 40),
        nsfw: v["nsfw"].as_bool().unwrap_or(false),
        card,
        page_owner,
        page_slug,
        ..Default::default()
    })
}

pub(crate) fn parse_list(body: &[u8]) -> Option<(Vec<Item>, Option<String>)> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let items = v["items"]
        .as_array()?
        .iter()
        .filter_map(parse_item)
        .collect();
    let next = text(&v["nextCursor"], 200).filter(|c| {
        c.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '=' | '.'))
    });
    Some((items, next))
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let at = lower.find(&format!(" {name}=\""))? + name.len() + 3;
    let end = tag[at..].find('"')?;
    Some(&tag[at..at + end])
}

fn labeled_links(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find("<strong>") {
        let start = from + at + "<strong>".len();
        let Some(len) = lower[start..].find("</strong>") else {
            break;
        };
        let label = lower[start..start + len]
            .trim()
            .trim_end_matches(':')
            .trim();
        let after = start + len + "</strong>".len();
        from = after;
        if !LABELS.contains(&label) {
            continue;
        }
        let rest = &lower[after..];
        let skipped = rest.len() - rest.trim_start_matches([' ', ':', '\n', '\t']).len();
        let open = after + skipped;
        if !lower[open..].starts_with("<a ") {
            continue;
        }
        let Some(close) = lower[open..].find('>') else {
            break;
        };
        if let Some(href) = attr(&html[open..open + close], "href") {
            out.push(decode_entities(href));
        }
    }
    out
}

fn plain_part(part: &str) -> bool {
    !part.is_empty()
        && part.len() <= 100
        && !part.starts_with('.')
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

pub(crate) fn normalize_source(url: &str) -> Option<String> {
    let rest = url.trim().strip_prefix("https://")?;
    let rest = rest.split(['?', '#']).next()?.trim_end_matches('/');
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let mut parts = rest.split('/');
    let host = parts.next()?.to_ascii_lowercase();
    if !SOURCE_HOSTS.contains(&host.as_str()) {
        return None;
    }
    let owner = parts.next()?;
    let name = parts.next()?;
    let name = name.strip_suffix(".git").unwrap_or(name);
    if !plain_part(owner) || !plain_part(name) {
        return None;
    }
    let tail: Vec<&str> = parts.collect();
    if tail.first() == Some(&"tree")
        && tail.len() >= 3
        && tail.len() <= 8
        && tail.iter().all(|p| plain_part(p))
    {
        return Some(format!("https://{host}/{owner}/{name}/{}", tail.join("/")));
    }
    Some(format!("https://{host}/{owner}/{name}"))
}

pub(crate) fn source_of(links: &Value, html: &str) -> Option<String> {
    let linked = ["source", "homepage", "repository"]
        .iter()
        .filter_map(|k| links[*k].as_str().map(str::to_owned));
    labeled_links(html)
        .into_iter()
        .chain(linked)
        .find_map(|u| normalize_source(&u))
}

pub(crate) fn plain_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                out.push(' ');
            }
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    decode_entities(&out)
}

fn license_name(s: &str) -> Option<String> {
    let s = plain(s, 64)?;
    Some(
        s.strip_prefix("LicenseRef-")
            .map(str::to_owned)
            .unwrap_or(s),
    )
}

pub(crate) fn parse_detail(body: &[u8], summary: &str) -> Option<Detail> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let html = v["descriptionHtml"].as_str().unwrap_or_default();
    let mut deps: Vec<String> = Vec::new();
    for d in v["dependencies"].as_array().into_iter().flatten() {
        if d["relation"].as_str().is_some_and(|r| r != "required") {
            continue;
        }
        let Some(reference) = d["ref"].as_str() else {
            continue;
        };
        if let Some((_, id)) = DEPENDENCIES
            .iter()
            .find(|(r, _)| r.eq_ignore_ascii_case(reference))
        {
            if !deps.iter().any(|x| x == id) {
                deps.push((*id).to_owned());
            }
        }
    }
    let about = format!("{summary}\n{}", plain_text(html));
    if crate::dvr_mod_recipes::kerosene_addon(&about) && !deps.iter().any(|x| x == "kerosene") {
        deps.push("kerosene".to_owned());
    }
    Some(Detail {
        source: source_of(&v["links"], html),
        license: v["license"].as_str().and_then(license_name),
        deps,
        warned: v["contentWarnings"]
            .as_array()
            .is_some_and(|w| !w.is_empty())
            || v["nsfw"].as_bool().unwrap_or(false),
    })
}

fn category(item: &Item) -> &'static str {
    let tags = &item.card.tags;
    let has = |list: &[&str]| tags.iter().any(|t| list.contains(&t.as_str()));
    if has(&["menu", "trainer", "mod-menu"]) {
        return "menus";
    }
    if has(&["coop", "co-op", "multiplayer"]) {
        return "online";
    }
    for c in &item.card.categories {
        let found = match c.as_str() {
            "vehicles" => "vehicles",
            "audio" => "audio",
            "visuals" | "environment" => "graphics",
            "world" => "maps",
            "tools" | "ui" => "tools",
            "scripts" => "scripts",
            "gameplay" | "characters" | "weapons" => "fun",
            _ => continue,
        };
        return found;
    }
    "scripts"
}

pub(crate) fn plain_repo(source: &str) -> bool {
    crate::dvr_mod_recipes::host_of(source).is_some()
}

pub(crate) fn to_catalog(items: &[Item]) -> Vec<CatalogMod> {
    items
        .iter()
        .filter(|m| !crate::dvr_mods::unlocks_paid_content(&format!(" {} {} ", m.name, m.summary)))
        .map(|m| {
            let id = format!("vm6-{}-{}", m.card.owner, m.card.slug).to_ascii_lowercase();
            let words = format!("{} {}", m.name, m.summary);
            CatalogMod {
                keys: vec![id.clone()],
                id,
                name: m.name.clone(),
                summary: m.summary.clone(),
                category: category(m).to_owned(),
                kind: "mod".to_owned(),
                version: m.version.clone(),
                license: m.license.clone(),
                repo: m.source.clone().unwrap_or_else(|| m.card.page.clone()),
                trust: if m.source.as_deref().is_some_and(plain_repo) {
                    "B"
                } else {
                    "C"
                }
                .to_owned(),
                checked: false,
                updated: m.updated.clone(),
                adult: m.nsfw || m.warned || crate::dvr_mods::is_adult(&words),
                works: Vec::new(),
                needs: None,
                direct: None,
                install: None,
                vm6: Some(Box::new(m.card.clone())),
                deps: m.deps.clone(),
            }
        })
        .collect()
}

#[derive(Serialize, Deserialize, Default)]
struct Cache {
    at: u64,
    items: Vec<Item>,
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn cache_path() -> PathBuf {
    crate::launcher::workspace().join("cache").join(CACHE_FILE)
}

fn read_cache(path: &Path) -> Option<Cache> {
    let bytes = std::fs::read(path).ok()?;
    (bytes.len() as u64 <= 16 << 20)
        .then(|| serde_json::from_slice(&bytes).ok())
        .flatten()
}

fn fetch(url: &str, limit: u64) -> Option<Vec<u8>> {
    let response = crate::net::agent()
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .set("Accept", "application/json")
        .timeout(Duration::from_secs(20))
        .call()
        .ok()?;
    if !response.get_url().starts_with(&format!("{API}/")) {
        return None;
    }
    crate::net::capped(response, limit).ok()
}

fn fetch_list(get: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<Vec<Item>> {
    let mut out: Vec<Item> = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..MAX_PAGES {
        let mut url = format!("{API}/v1/mods?limit={PAGE_SIZE}");
        if let Some(c) = &cursor {
            url.push_str("&cursor=");
            url.push_str(c);
        }
        let (items, next) = parse_list(&get(&url)?)?;
        for item in items {
            if !out.iter().any(|o| o.id == item.id) {
                out.push(item);
            }
        }
        match next {
            Some(n) if Some(&n) != cursor.as_ref() => cursor = Some(n),
            _ => return Some(out),
        }
    }
    Some(out)
}

fn carry(item: &mut Item, old: &Item) {
    item.detail_for = old.detail_for.clone();
    item.source = old.source.clone();
    item.license = old.license.clone();
    item.deps = old.deps.clone();
    item.warned = old.warned;
}

fn apply(item: &mut Item, detail: Detail) {
    item.detail_for = item.updated.clone().or_else(|| Some(String::new()));
    item.source = detail.source;
    item.license = detail.license;
    item.deps = detail.deps;
    item.warned = detail.warned;
}

pub(crate) fn refresh_with(
    old: &[Item],
    get: &(dyn Fn(&str) -> Option<Vec<u8>> + Sync),
    budget: Duration,
) -> Option<Vec<Item>> {
    let mut items = fetch_list(get)?;
    for item in &mut items {
        if let Some(prev) = old.iter().find(|o| o.id == item.id) {
            if prev.detail_for.is_some() && prev.detail_for == item.updated {
                carry(item, prev);
            } else if prev.detail_for.is_some() {
                carry(item, prev);
                item.detail_for = None;
            }
        }
    }
    let todo: Vec<usize> = (0..items.len())
        .filter(|i| items[*i].detail_for.is_none())
        .collect();
    let started = std::time::Instant::now();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let found: std::sync::Mutex<Vec<(usize, Detail)>> = std::sync::Mutex::new(Vec::new());
    let read = &items;
    std::thread::scope(|scope| {
        for _ in 0..DETAIL_WORKERS {
            scope.spawn(|| loop {
                if started.elapsed() > budget {
                    return;
                }
                let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&i) = todo.get(at) else {
                    return;
                };
                let m = &read[i];
                let url = format!("{API}/v1/mods/{}/{}", m.page_owner, m.page_slug);
                if let Some(detail) = get(&url).and_then(|b| parse_detail(&b, &m.summary)) {
                    found.lock().unwrap().push((i, detail));
                }
            });
        }
    });
    for (i, detail) in found.into_inner().unwrap() {
        apply(&mut items[i], detail);
    }
    Some(items)
}

pub(crate) fn items() -> Vec<Item> {
    let path = cache_path();
    let kept = read_cache(&path);
    if let Some(cache) = kept.as_ref() {
        if now().saturating_sub(cache.at) < KEEP_SECS && !cache.items.is_empty() {
            return cache.items.clone();
        }
    }
    let old = kept.map(|c| c.items).unwrap_or_default();
    match refresh_with(
        &old,
        &|url| {
            fetch(
                url,
                if url.contains("/v1/mods?") {
                    LIST_LIMIT
                } else {
                    DETAIL_LIMIT
                },
            )
        },
        DETAIL_BUDGET,
    ) {
        Some(items) if !items.is_empty() => {
            let cache = Cache {
                at: now(),
                items: items.clone(),
            };
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if let Ok(text) = serde_json::to_vec(&cache) {
                let _ = std::fs::write(&path, text);
            }
            items
        }
        _ => old,
    }
}

pub(crate) fn catalog() -> Vec<CatalogMod> {
    to_catalog(&items())
}

pub(crate) fn install_link(owner: &str, slug: &str) -> Option<String> {
    (crate::vicemods_bridge::is_id(owner) && crate::vicemods_bridge::is_id(slug))
        .then(|| format!("vicemods://install/{owner}/{slug}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE_ONE: &str = r#"{"items":[
        {"id":"01M9H7ETQYAMG86MZZYTMKCRZ4","ref":{"owner":"vicemods","slug":"heavy-weight"},"page":{"owner":"opensource","slug":"heavy-weight"},"name":"Heavy Weight","summary":"Body-shape and physique addon for Kerosene.","kind":"plugin","categories":["gameplay","characters"],"tags":["kerosene","physique"],"thumbnail":{"url":"https://api.vicemods6.com/media/media/01M9H7ETQYAMG86MZZYTMKCRZ4/01M9H7FFG7CSBXGBS78RDZQD1B.webp","width":1692,"height":952,"alt":"Heavy Weight"},"author":{"handle":"opensource","displayName":"OpenSource","avatarUrl":null,"verified":false,"kind":"user"},"latestVersion":{"id":"01M9HN3NCP5VQ3FDZ2K50HF0QS","version":"1.0.1","channel":"release","publishedAt":"2026-12-11T04:17:34.343Z","gameBuilds":"[\"1.0.2.1\"]","sizeBytes":1375181},"stats":{"downloads":21,"followers":3,"rating":{"avg":4.5,"count":2}},"compat":"unknown","hasCode":true,"nsfw":false,"featured":false,"publishedAt":"2026-12-11T00:19:47.025Z","updatedAt":"2026-12-11T04:17:34.343Z"},
        {"id":"01M9QQ","ref":{"owner":"sineqz","slug":"nacht-ohne-gesetz"},"name":"The Purge Heist","summary":"Everyone vs everyone.","kind":"plugin","categories":["world"],"tags":[],"thumbnail":{"url":"https://evil.example/x.png"},"author":{"handle":"sineqz","displayName":"Sineqz"},"latestVersion":{"version":"2.0","gameBuilds":["1.0.2.1","<b>"]},"stats":{"downloads":5,"followers":0,"rating":{"avg":null,"count":0}},"hasCode":true,"nsfw":true,"updatedAt":"2026-12-12T00:00:00.000Z"},
        {"id":"01BAD","ref":{"owner":"a/b","slug":"x"},"name":"Bad ref","summary":"x"}
    ],"nextCursor":"eyJvIjo0OH0","total":3}"#;
    const PAGE_TWO: &str = r#"{"items":[
        {"id":"01M9ZZ","ref":{"owner":"vicemods","slug":"vise-menu"},"page":{"owner":"opensource","slug":"vise-menu"},"name":"VISE Menu","summary":"Trainer menu.","kind":"plugin","categories":["gameplay","tools"],"tags":["menu","trainer"],"thumbnail":{"url":"https://api.vicemods6.com/media/media/01M9ZZ/01M9ZY.png?w=320"},"author":{"handle":"opensource","displayName":"OpenSource"},"latestVersion":{"version":"0.5.2","gameBuilds":"[\"1.0.2.1\"]","sizeBytes":12609193},"stats":{"downloads":1806,"followers":3,"rating":{"avg":1,"count":2}},"hasCode":true,"nsfw":false,"updatedAt":"2026-12-15T09:44:05.960Z"},
        {"id":"01M9UE","ref":{"owner":"someone","slug":"ue-unlock"},"name":"Ultimate Edition unlocker","summary":"Unlock paid content.","categories":["gameplay"],"tags":[],"author":{"handle":"someone"},"latestVersion":{"version":"1.0"},"stats":{},"updatedAt":"2026-12-15T00:00:00.000Z"}
    ],"nextCursor":null,"total":5}"#;
    const HEAVY: &str = r#"{"descriptionHtml":"<p><strong>GitHub:</strong> <a href=\"https://github.com/sweetbellly/heavy-weight-kerosene\" rel=\"nofollow ugc noopener\" target=\"_blank\">github.com/sweetbellly/heavy-weight-kerosene</a></p>\n<h3>Heavy Weight</h3><p>Body-shape and physique customization addon for <strong>Kerosene</strong>.</p>","links":{},"license":"GPL-3.0-or-later","dependencies":[],"contentWarnings":[]}"#;
    const PURGE: &str = r#"{"descriptionHtml":"<p>No police.</p>","links":{"homepage":"https://pulse-system.store/","discord":"https://discord.gg/x"},"license":"LicenseRef-Custom","dependencies":[{"ref":"vicemods/vise-menu","name":"VISE Menu","range":"^0.3.3","relation":"required"},{"ref":"launcher:vm6-native-v1","relation":"required"}],"contentWarnings":[{"kind":"violence"}]}"#;
    const VISE: &str = r#"{"descriptionHtml":"<p><strong>GitHub:</strong> <a href=\"https://github.com/letilav0/VISE\">github.com/letilav0/VISE</a></p><p>Runs on <a href=\"https://github.com/0x000NULL/vicehook\">ViceHook</a>.</p>","links":{"source":"https://github.com/figa-0/vm6-mod/tree/8d9e344d/menyoo"},"license":"MIT","dependencies":[{"ref":"vicemods/vicehook","relation":"required"},{"ref":"vicemods/mod-menu","relation":"optional"}]}"#;

    fn fake(url: &str) -> Option<Vec<u8>> {
        let body = if url.ends_with("/v1/mods?limit=48") {
            PAGE_ONE
        } else if url.ends_with("&cursor=eyJvIjo0OH0") {
            PAGE_TWO
        } else if url.ends_with("/opensource/heavy-weight") {
            HEAVY
        } else if url.ends_with("/sineqz/nacht-ohne-gesetz") {
            PURGE
        } else if url.ends_with("/opensource/vise-menu") {
            VISE
        } else {
            return None;
        };
        Some(body.as_bytes().to_vec())
    }

    #[test]
    fn reads_every_page_of_the_public_list() {
        let (items, next) = parse_list(PAGE_ONE.as_bytes()).unwrap();
        assert_eq!(next.as_deref(), Some("eyJvIjo0OH0"));
        assert_eq!(items.len(), 2);
        let heavy = &items[0];
        assert_eq!(
            (heavy.card.owner.as_str(), heavy.card.slug.as_str()),
            ("vicemods", "heavy-weight")
        );
        assert_eq!(
            (heavy.page_owner.as_str(), heavy.page_slug.as_str()),
            ("opensource", "heavy-weight")
        );
        assert_eq!(
            heavy.card.page,
            "https://vicemods6.com/mods/opensource/heavy-weight"
        );
        assert_eq!(
            heavy.card.thumb.as_deref(),
            Some("https://api.vicemods6.com/media/media/01M9H7ETQYAMG86MZZYTMKCRZ4/01M9H7FFG7CSBXGBS78RDZQD1B.webp?w=640")
        );
        assert_eq!(heavy.card.builds, ["1.0.2.1"]);
        assert_eq!(heavy.card.size, Some(1375181));
        assert_eq!(heavy.card.rating, Some(4.5));
        assert_eq!(heavy.card.author, "OpenSource");
        assert_eq!(heavy.version.as_deref(), Some("1.0.1"));
        let purge = &items[1];
        assert_eq!(
            purge.card.page,
            "https://vicemods6.com/mods/sineqz/nacht-ohne-gesetz"
        );
        assert_eq!(purge.card.thumb, None);
        assert_eq!(purge.card.builds, ["1.0.2.1"]);
        assert!(purge.nsfw);
        assert!(parse_list(b"not json").is_none());
        assert!(parse_list(br#"{"items":[],"nextCursor":"../x"}"#)
            .unwrap()
            .1
            .is_none());
    }

    #[test]
    fn finds_the_authors_own_source_before_any_other_link() {
        let none = Value::Null;
        let html = r#"<p><strong>GitHub:</strong> <a href="https://github.com/joeplenty/menyoo-dx12" rel="nofollow">github.com/joeplenty/menyoo-dx12</a></p><p>Credits: <a href="https://github.com/ACDevkit/Kerosene">Kerosene</a></p>"#;
        let links =
            serde_json::json!({"source":"https://github.com/figa-0/vm6-mod/tree/8d9e344d/menyoo"});
        assert_eq!(
            source_of(&links, html).as_deref(),
            Some("https://github.com/joeplenty/menyoo-dx12")
        );
        let release = serde_json::json!({"source":"https://github.com/Geovannisz/leonida-exchange/releases/latest"});
        assert_eq!(
            source_of(&release, "").as_deref(),
            Some("https://github.com/Geovannisz/leonida-exchange")
        );
        let gitea = r#"<p><strong>Source:</strong> <a href="https://git.gtahub.st/rdtg/native-settings">x</a></p>"#;
        assert_eq!(
            source_of(&none, gitea).as_deref(),
            Some("https://git.gtahub.st/rdtg/native-settings")
        );
        let tree = r#"<p><strong>GitHub</strong>: <a href="https://github.com/viper-community/viper/tree/main/mods/examples/better-outfit-layers">x</a></p>"#;
        assert_eq!(
            source_of(&none, tree).as_deref(),
            Some("https://github.com/viper-community/viper/tree/main/mods/examples/better-outfit-layers")
        );
        let credits_only = r#"<p>Runs on <strong><a href="https://github.com/0x000NULL/vicehook">ViceHook</a></strong>.</p>"#;
        assert_eq!(source_of(&none, credits_only), None);
        let shop = serde_json::json!({"homepage":"https://pulse-system.store/"});
        assert_eq!(source_of(&shop, ""), None);
        assert_eq!(normalize_source("http://github.com/a/b"), None);
        assert_eq!(normalize_source("https://github.com/a/../b"), None);
        assert_eq!(
            normalize_source("https://github.com.evil.example/a/b"),
            None
        );
        assert_eq!(
            normalize_source("https://www.GitHub.com/a/b.git?tab=readme#top").as_deref(),
            Some("https://github.com/a/b")
        );
        assert_eq!(
            normalize_source("https://gitlab.com/Derksniff/sprint/-/tree/main").as_deref(),
            Some("https://gitlab.com/Derksniff/sprint")
        );
    }

    #[test]
    fn needs_come_from_the_dependency_list_and_from_addon_wording() {
        let heavy = parse_detail(HEAVY.as_bytes(), "Body-shape addon.").unwrap();
        assert_eq!(heavy.deps, ["kerosene"]);
        assert_eq!(
            heavy.source.as_deref(),
            Some("https://github.com/sweetbellly/heavy-weight-kerosene")
        );
        assert!(!heavy.warned);
        let purge = parse_detail(PURGE.as_bytes(), "").unwrap();
        assert_eq!(purge.deps, ["vise"]);
        assert_eq!(purge.license.as_deref(), Some("Custom"));
        assert_eq!(purge.source, None);
        assert!(purge.warned);
        let vise = parse_detail(VISE.as_bytes(), "").unwrap();
        assert_eq!(vise.deps, ["vicehook"]);
        let credit = br#"{"descriptionHtml":"<p>Bodyguard behaviour is partly based on <strong>Kerosene</strong> by ACDevkit.</p><p>It does not require Kerosene.</p>"}"#;
        assert!(parse_detail(credit, "").unwrap().deps.is_empty());
    }

    #[test]
    fn the_list_is_read_once_and_details_only_when_a_mod_changed() {
        let asked = std::sync::Mutex::new(Vec::<String>::new());
        let get = |url: &str| {
            asked.lock().unwrap().push(url.to_owned());
            fake(url)
        };
        let first = refresh_with(&[], &get, Duration::from_secs(30)).unwrap();
        let ids: Vec<&str> = first.iter().map(|m| m.card.slug.as_str()).collect();
        assert_eq!(
            ids,
            [
                "heavy-weight",
                "nacht-ohne-gesetz",
                "vise-menu",
                "ue-unlock"
            ]
        );
        assert!(first[..3].iter().all(|m| m.detail_for.is_some()));
        assert_eq!(first[3].detail_for, None);
        assert_eq!(asked.lock().unwrap().len(), 6);
        asked.lock().unwrap().clear();
        let mut older = first.clone();
        older[2].detail_for = Some("2026-01-01T00:00:00.000Z".into());
        let again = refresh_with(&older, &get, Duration::from_secs(30)).unwrap();
        let details: Vec<String> = asked
            .lock()
            .unwrap()
            .iter()
            .filter(|u| !u.contains("/v1/mods?"))
            .cloned()
            .collect();
        assert_eq!(
            details,
            [
                "https://api.vicemods6.com/v1/mods/opensource/vise-menu",
                "https://api.vicemods6.com/v1/mods/someone/ue-unlock"
            ]
        );
        assert_eq!(again[0].source, first[0].source);
        assert!(refresh_with(&[], &|_: &str| None, Duration::from_secs(1)).is_none());
    }

    #[test]
    fn cards_join_the_library_once_with_the_right_install_path_and_gate() {
        let items = refresh_with(&[], &fake, Duration::from_secs(30)).unwrap();
        let cards = to_catalog(&items);
        let ids: Vec<&str> = cards.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "vm6-vicemods-heavy-weight",
                "vm6-sineqz-nacht-ohne-gesetz",
                "vm6-vicemods-vise-menu"
            ]
        );
        assert_eq!(
            cards[0].repo,
            "https://github.com/sweetbellly/heavy-weight-kerosene"
        );
        assert_eq!(cards[0].trust, "B");
        assert_eq!(cards[0].deps, ["kerosene"]);
        assert_eq!(cards[0].category, "fun");
        assert!(!cards[0].adult);
        assert_eq!(
            cards[1].repo,
            "https://vicemods6.com/mods/sineqz/nacht-ohne-gesetz"
        );
        assert_eq!(cards[1].trust, "C");
        assert!(
            cards[1].adult,
            "nsfw and content warnings stay behind the 18+ gate"
        );
        assert_eq!(cards[1].category, "maps");
        assert_eq!(cards[2].category, "menus");
        let curated = CatalogMod {
            vm6: None,
            deps: Vec::new(),
            ..cards[2].clone()
        };
        let curated = CatalogMod {
            id: "vise".into(),
            keys: vec!["vise".into()],
            name: "VISE".into(),
            repo: "https://github.com/letilav0/VISE".into(),
            ..curated
        };
        let same_name = CatalogMod {
            id: "pw-purge".into(),
            keys: vec!["pw-purge".into()],
            name: "The Purge Heist".into(),
            repo: "https://github.com/someone/purge".into(),
            adult: false,
            vm6: None,
            deps: Vec::new(),
            ..cards[1].clone()
        };
        let other_heavy = CatalogMod {
            id: "pw-heavy".into(),
            keys: vec!["pw-heavy".into()],
            repo: "https://github.com/else/heavy".into(),
            vm6: None,
            deps: Vec::new(),
            ..cards[0].clone()
        };
        let merged =
            crate::dvr_mods::merge_catalogs(vec![vec![curated, same_name, other_heavy], cards]);
        assert_eq!(merged.len(), 4);
        let vise = merged.iter().find(|m| m.id == "vise").unwrap();
        assert_eq!(vise.vm6.as_ref().unwrap().slug, "vise-menu");
        assert_eq!(vise.deps, ["vicehook"]);
        assert!(vise.keys.contains(&"vm6-vicemods-vise-menu".to_owned()));
        let purge = merged.iter().find(|m| m.id == "pw-purge").unwrap();
        assert_eq!(purge.vm6.as_ref().unwrap().slug, "nacht-ohne-gesetz");
        assert!(purge.adult);
        assert!(merged.iter().any(|m| m.id == "pw-heavy" && m.vm6.is_none()));
        assert!(merged.iter().any(|m| m.id == "vm6-vicemods-heavy-weight"));
        let mut annotated = merged;
        crate::dvr_mods::annotate(&mut annotated);
        let hint = |id: &str| {
            annotated
                .iter()
                .find(|m| m.id == id)
                .unwrap()
                .install
                .clone()
                .unwrap()
        };
        assert!(hint("vm6-vicemods-heavy-weight").host);
        assert!(hint("vise").recipe);
        let page_only = to_catalog(&items[1..2]);
        let mut page_only = crate::dvr_mods::merge_catalogs(vec![page_only]);
        crate::dvr_mods::annotate(&mut page_only);
        assert!(
            !page_only[0].install.as_ref().unwrap().host,
            "no public source: the card offers the Vice Mods VI app"
        );
    }
}
