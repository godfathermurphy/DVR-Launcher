use crate::dvr_mod_recipes::{page_of, Host};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const KEEP: Duration = Duration::from_secs(30 * 60);
const MAX_TEXT: usize = 200_000;
const MAX_BODY: u64 = 2 << 20;
const README_NAMES: &[&str] = &["README.md", "readme.md", "Readme.md", "README.MD"];

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Picture {
    pub url: String,
    pub thumb: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Creator {
    pub name: String,
    pub handle: Option<String>,
    pub bio: Option<String>,
    pub projects: Option<u64>,
    pub followers: Option<u64>,
    pub joined: Option<String>,
    pub verified: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Vm6Detail {
    pub description: String,
    pub media: Vec<Picture>,
    pub changelog: Option<String>,
    pub license: Option<String>,
    pub builds: Vec<String>,
    pub versions: Option<u64>,
    pub creator: Option<Creator>,
    pub needs: Vec<String>,
    pub warned: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Latest {
    pub tag: String,
    pub name: Option<String>,
    pub date: Option<String>,
    pub notes: String,
    pub url: Option<String>,
    pub all: Option<String>,
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct RepoDetail {
    pub page: String,
    pub about: Option<String>,
    pub readme: Option<String>,
    pub raw_base: String,
    pub page_base: String,
    pub stars: Option<u64>,
    pub license: Option<String>,
    pub owner: Option<String>,
    pub owner_page: Option<String>,
    pub avatar: Option<String>,
    pub created: Option<String>,
    pub pushed: Option<String>,
    pub topics: Vec<String>,
    pub latest: Option<Latest>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Details {
    pub vm6: Option<Vm6Detail>,
    pub repo: Option<RepoDetail>,
}

fn clip(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_owned();
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}

fn text(v: &Value, max: usize) -> Option<String> {
    v.as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| clip(s, max))
}

fn https(v: &Value) -> Option<String> {
    text(v, 1024).filter(|u| {
        u.starts_with("https://")
            && !u.chars().any(|c| {
                c.is_whitespace() || c.is_control() || matches!(c, '"' | '\'' | '<' | '>' | '\\')
            })
    })
}

pub(crate) fn parse_vm6(body: &[u8]) -> Option<Vm6Detail> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let media = v["media"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["kind"].as_str().is_none_or(|k| k == "image"))
        .filter_map(|m| {
            let url = https(&m["url"]).filter(|u| crate::vicemods_feed::media_url(u))?;
            Some(Picture {
                thumb: https(&m["thumbUrl"]).filter(|u| crate::vicemods_feed::media_url(u)),
                url,
            })
        })
        .take(24)
        .collect();
    let c = &v["creator"];
    let creator = text(&c["displayName"], 64)
        .or_else(|| text(&c["handle"], 64))
        .map(|name| Creator {
            name,
            handle: text(&c["handle"], 64).filter(|h| crate::vicemods_bridge::is_id(h)),
            bio: text(&c["bio"], 600),
            projects: c["projects"].as_u64(),
            followers: c["followers"].as_u64(),
            joined: text(&c["joinedAt"], 40),
            verified: c["verified"].as_bool().unwrap_or(false),
        });
    Some(Vm6Detail {
        description: text(&v["descriptionHtml"], MAX_TEXT).unwrap_or_default(),
        media,
        changelog: text(&v["changelogLatestHtml"], 40_000),
        license: text(&v["license"], 64).map(|l| {
            l.strip_prefix("LicenseRef-")
                .map(str::to_owned)
                .unwrap_or(l)
        }),
        builds: v["builds"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|b| text(&b["version"], 16))
            .filter(|b| b.chars().all(|c| c.is_ascii_digit() || c == '.'))
            .take(8)
            .collect(),
        versions: v["versionsCount"].as_u64(),
        creator,
        needs: v["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| text(&d["name"], 64))
            .take(8)
            .collect(),
        warned: v["contentWarnings"]
            .as_array()
            .is_some_and(|w| !w.is_empty())
            || v["nsfw"].as_bool().unwrap_or(false),
    })
}

fn total_size(assets: &Value) -> Option<u64> {
    let sizes: Vec<u64> = assets
        .as_array()?
        .iter()
        .filter_map(|a| a["size"].as_u64())
        .collect();
    (!sizes.is_empty()).then(|| sizes.iter().sum())
}

pub(crate) fn parse_release(body: &[u8], all: &str) -> Option<Latest> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let v = match &v {
        Value::Array(list) => list.first()?.clone(),
        _ => v,
    };
    Some(Latest {
        tag: text(&v["tag_name"], 120)?,
        name: text(&v["name"], 200),
        date: text(&v["published_at"], 40).or_else(|| text(&v["released_at"], 40)),
        notes: text(&v["body"], MAX_TEXT)
            .or_else(|| text(&v["description"], MAX_TEXT))
            .unwrap_or_default(),
        url: https(&v["html_url"]).or_else(|| https(&v["_links"]["self"])),
        all: Some(all.to_owned()),
        size: total_size(&v["assets"]),
    })
}

pub(crate) fn parse_repo(body: &[u8], host: &Host) -> Option<RepoDetail> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let (page, branch) = match host {
        Host::GitHub(path) => (format!("https://github.com/{path}"), "HEAD".to_owned()),
        Host::Gitea(base, path) => (
            format!("{base}/{path}"),
            text(&v["default_branch"], 100).unwrap_or_else(|| "main".to_owned()),
        ),
        Host::GitLab(path) => (
            format!("https://gitlab.com/{path}"),
            text(&v["default_branch"], 100).unwrap_or_else(|| "main".to_owned()),
        ),
        Host::Signed(_) => return None,
    };
    let branch: String = branch
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
        .collect();
    let (raw_base, page_base) = match host {
        Host::GitHub(path) => (
            format!("https://raw.githubusercontent.com/{path}/{branch}/"),
            format!("https://github.com/{path}/blob/{branch}/"),
        ),
        Host::Gitea(base, path) => (
            format!("{base}/{path}/raw/branch/{branch}/"),
            format!("{base}/{path}/src/branch/{branch}/"),
        ),
        Host::GitLab(path) => (
            format!("https://gitlab.com/{path}/-/raw/{branch}/"),
            format!("https://gitlab.com/{path}/-/blob/{branch}/"),
        ),
        Host::Signed(_) => return None,
    };
    let owner = &v["owner"];
    let license = text(&v["license"]["spdx_id"], 64)
        .filter(|l| l != "NOASSERTION")
        .or_else(|| text(&v["license"]["name"], 64));
    Some(RepoDetail {
        page,
        about: text(&v["description"], 600),
        readme: None,
        raw_base,
        page_base,
        stars: v["stargazers_count"]
            .as_u64()
            .or_else(|| v["stars_count"].as_u64())
            .or_else(|| v["star_count"].as_u64()),
        license,
        owner: text(&owner["login"], 64)
            .or_else(|| text(&owner["username"], 64))
            .or_else(|| text(&v["namespace"]["name"], 64)),
        owner_page: https(&owner["html_url"]).or_else(|| https(&v["namespace"]["web_url"])),
        avatar: https(&owner["avatar_url"]).or_else(|| https(&v["avatar_url"])),
        created: text(&v["created_at"], 40),
        pushed: text(&v["pushed_at"], 40)
            .or_else(|| text(&v["updated_at"], 40))
            .or_else(|| text(&v["last_activity_at"], 40)),
        topics: v["topics"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| text(t, 40))
            .take(12)
            .collect(),
        latest: None,
    })
}

fn get_plain(url: &str, limit: u64) -> Option<Vec<u8>> {
    let response = crate::net::agent()
        .get(url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .timeout(Duration::from_secs(20))
        .call()
        .ok()?;
    crate::net::capped(response, limit).ok()
}

fn get_api(url: &str, host: &Host) -> Option<Vec<u8>> {
    match host {
        Host::GitHub(_) => crate::github::get(url, MAX_BODY).ok(),
        _ => get_plain(url, MAX_BODY),
    }
}

fn readme(raw_base: &str) -> Option<String> {
    README_NAMES.iter().find_map(|name| {
        let bytes = get_plain(&format!("{raw_base}{name}"), 1 << 20)?;
        let text = String::from_utf8(bytes).ok()?;
        (!text.trim_start().starts_with("<!DOCTYPE") && !text.trim().is_empty())
            .then(|| clip(&text, MAX_TEXT))
    })
}

fn repo_detail(source: &str) -> Option<RepoDetail> {
    let host = page_of(source)?;
    let (info, release, all) = match &host {
        Host::GitHub(path) => (
            format!("https://api.github.com/repos/{path}"),
            format!("https://api.github.com/repos/{path}/releases/latest"),
            format!("https://github.com/{path}/releases"),
        ),
        Host::Gitea(base, path) => (
            format!("{base}/api/v1/repos/{path}"),
            format!("{base}/api/v1/repos/{path}/releases/latest"),
            format!("{base}/{path}/releases"),
        ),
        Host::GitLab(path) => {
            let id = path.replace('/', "%2F");
            (
                format!("https://gitlab.com/api/v4/projects/{id}"),
                format!("https://gitlab.com/api/v4/projects/{id}/releases?per_page=1"),
                format!("https://gitlab.com/{path}/-/releases"),
            )
        }
        Host::Signed(_) => return None,
    };
    let mut detail = get_api(&info, &host)
        .and_then(|b| parse_repo(&b, &host))
        .or_else(|| parse_repo(b"{}", &host))?;
    detail.readme = readme(&detail.raw_base);
    detail.latest = get_api(&release, &host).and_then(|b| parse_release(&b, &all));
    Some(detail)
}

fn vm6_detail(owner: &str, slug: &str) -> Option<Vm6Detail> {
    if !crate::vicemods_bridge::is_id(owner) || !crate::vicemods_bridge::is_id(slug) {
        return None;
    }
    let url = format!("{}/v1/mods/{owner}/{slug}", crate::vicemods_feed::API);
    let response = crate::net::agent()
        .get(&url)
        .set("User-Agent", crate::brand::USER_AGENT)
        .set("Accept", "application/json")
        .timeout(Duration::from_secs(20))
        .call()
        .ok()?;
    if !response
        .get_url()
        .starts_with(&format!("{}/", crate::vicemods_feed::API))
    {
        return None;
    }
    parse_vm6(&crate::net::capped(response, MAX_BODY).ok()?)
}

type Kept = HashMap<String, (Instant, Details)>;
static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

pub(crate) fn details(source: &str, vm6: Option<(&str, &str)>) -> Details {
    let key = format!(
        "{}|{}",
        crate::dvr_mods::url_key(source),
        vm6.map(|(o, s)| format!("{o}/{s}")).unwrap_or_default()
    );
    if let Some((_, kept)) = KEPT
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .get(&key)
        .filter(|(at, _)| at.elapsed() < KEEP)
    {
        return kept.clone();
    }
    let found = std::thread::scope(|scope| {
        let vm6 = scope.spawn(move || vm6.and_then(|(o, s)| vm6_detail(o, s)));
        let repo = repo_detail(source);
        Details {
            vm6: vm6.join().ok().flatten(),
            repo,
        }
    });
    if found.vm6.is_some() || found.repo.is_some() {
        KEPT.lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .insert(key, (Instant::now(), found.clone()));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_vice_mods_page_with_only_its_own_pictures() {
        let body = br#"{"descriptionHtml":"<p><strong>GitHub:</strong> <a href=\"https://github.com/sweetbellly/heavy-weight-kerosene\">github.com/sweetbellly/heavy-weight-kerosene</a></p>","media":[
            {"id":"1","kind":"image","url":"https://api.vicemods6.com/media/media/01A/01B.webp","thumbUrl":"https://api.vicemods6.com/media/media/01A/01B.webp?w=640","width":1692,"height":952},
            {"id":"2","kind":"image","url":"https://evil.example/x.png","thumbUrl":null},
            {"id":"3","kind":"video","url":"https://api.vicemods6.com/media/media/01A/01C.mp4"}
        ],"license":"LicenseRef-Custom","builds":[{"version":"1.0.2.1","source":"declared"},{"version":"<b>","source":"x"}],"versionsCount":2,
        "creator":{"handle":"apizpudin","displayName":"ApizPudin","avatarUrl":null,"verified":false,"bio":null,"projects":1,"followers":0,"joinedAt":"2026-12-10T23:53:23.450Z"},
        "changelogLatestHtml":"<ul><li>Order prompts line up.</li></ul>","contentWarnings":[],"nsfw":false,
        "dependencies":[{"ref":"vicemods/kerosene","name":"Kerosene","relation":"required"}]}"#;
        let d = parse_vm6(body).unwrap();
        assert_eq!(d.media.len(), 1);
        assert_eq!(
            d.media[0].thumb.as_deref(),
            Some("https://api.vicemods6.com/media/media/01A/01B.webp?w=640")
        );
        assert_eq!(d.license.as_deref(), Some("Custom"));
        assert_eq!(d.builds, ["1.0.2.1"]);
        assert_eq!(d.versions, Some(2));
        assert_eq!(d.creator.as_ref().unwrap().name, "ApizPudin");
        assert_eq!(d.needs, ["Kerosene"]);
        assert!(!d.warned);
        assert!(d.description.contains("heavy-weight-kerosene"));
        let warned = br#"{"descriptionHtml":"x","contentWarnings":[{"kind":"nudity"}]}"#;
        assert!(parse_vm6(warned).unwrap().warned);
        assert!(parse_vm6(b"not json").is_none());
    }

    #[test]
    fn reads_a_repo_and_its_latest_release_on_each_site() {
        let gh = Host::GitHub("ACDevkit/Kerosene".into());
        let repo = br#"{"description":"Trainer","stargazers_count":387,"license":{"spdx_id":"MIT"},"owner":{"login":"ACDevkit","html_url":"https://github.com/ACDevkit","avatar_url":"https://avatars.githubusercontent.com/u/1?v=4"},"created_at":"2026-11-01T00:00:00Z","pushed_at":"2026-12-15T00:00:00Z","topics":["gta6","trainer"]}"#;
        let r = parse_repo(repo, &gh).unwrap();
        assert_eq!(r.page, "https://github.com/ACDevkit/Kerosene");
        assert_eq!(
            r.raw_base,
            "https://raw.githubusercontent.com/ACDevkit/Kerosene/HEAD/"
        );
        assert_eq!(r.stars, Some(387));
        assert_eq!(r.license.as_deref(), Some("MIT"));
        assert_eq!(r.owner.as_deref(), Some("ACDevkit"));
        assert_eq!(r.topics, ["gta6", "trainer"]);
        let gitea = Host::Gitea(
            "https://git.gtahub.st".into(),
            "rdtg/native-settings".into(),
        );
        let r = parse_repo(
            br#"{"default_branch":"dev","stars_count":4,"owner":{"username":"rdtg"}}"#,
            &gitea,
        )
        .unwrap();
        assert_eq!(
            r.raw_base,
            "https://git.gtahub.st/rdtg/native-settings/raw/branch/dev/"
        );
        assert_eq!(r.stars, Some(4));
        assert_eq!(r.owner.as_deref(), Some("rdtg"));
        let release = br#"{"tag_name":"v0.13.0","name":"Kerosene 0.13.0","published_at":"2026-12-14T00:00:00Z","body":"Fixes","html_url":"https://github.com/ACDevkit/Kerosene/releases/tag/v0.13.0","assets":[{"size":10},{"size":5}]}"#;
        let l = parse_release(release, "https://github.com/ACDevkit/Kerosene/releases").unwrap();
        assert_eq!(l.tag, "v0.13.0");
        assert_eq!(l.size, Some(15));
        assert_eq!(l.notes, "Fixes");
        let gitlab =
            br#"[{"tag_name":"1.2","description":"Notes","released_at":"2026-12-01T00:00:00Z"}]"#;
        let l = parse_release(gitlab, "https://gitlab.com/a/b/-/releases").unwrap();
        assert_eq!((l.tag.as_str(), l.notes.as_str()), ("1.2", "Notes"));
        assert!(parse_release(b"[]", "x").is_none());
    }
}
