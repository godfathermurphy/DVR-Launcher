use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const COMMITS: usize = 20;
const TAGS: usize = 30;
const RELEASES: usize = 100;
const PAGES: usize = 20;
const OLDER_TAGS: usize = 10;
const KEPT: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Debug)]
pub(crate) struct Source {
    pub github: Option<String>,
    pub branch: Option<String>,
    pub clone_url: String,
    pub releases: Option<crate::release::Pc>,
}

impl Source {
    fn key(&self) -> String {
        format!(
            "{:?}|{:?}|{}|{:?}",
            self.github, self.branch, self.clone_url, self.releases
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Version {
    pub id: String,
    pub commit: Option<String>,
    pub tag: Option<String>,
    pub title: String,
    pub date: Option<String>,
    pub prerelease: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub here: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct Versions {
    pub kind: &'static str,
    pub versions: Vec<Version>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Wanted {
    Commit(String),
    Tag(String),
    Release(String),
}

impl Wanted {
    pub(crate) fn parse(id: &str) -> Option<Wanted> {
        let (kind, value) = id.split_once(':')?;
        match kind {
            "commit" if is_sha(value) => Some(Wanted::Commit(value.to_ascii_lowercase())),
            "tag" if crate::launcher::valid_branch(value) => Some(Wanted::Tag(value.to_owned())),
            "release" if crate::launcher::valid_branch(value) => {
                Some(Wanted::Release(value.to_owned()))
            }
            _ => None,
        }
    }
}

fn is_sha(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

type Cached = (Instant, Versions);

fn cache() -> &'static Mutex<HashMap<String, Cached>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Cached>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

fn shown() -> &'static Mutex<HashMap<String, Vec<String>>> {
    static SHOWN: OnceLock<Mutex<HashMap<String, Vec<String>>>> = OnceLock::new();
    SHOWN.get_or_init(Default::default)
}

pub(crate) fn get(source: &Source) -> Result<Versions, String> {
    let key = source.key();
    {
        let mut cache = cache().lock().unwrap();
        cache.retain(|_, (at, _)| at.elapsed() < KEPT);
        if let Some((_, list)) = cache.get(&key) {
            return Ok(list.clone());
        }
    }
    let list = fetch(source)?;
    let ids = list.versions.iter().map(|v| v.id.clone()).collect();
    shown().lock().unwrap().insert(key.clone(), ids);
    let mut cache = cache().lock().unwrap();
    if cache.len() >= 32 {
        let oldest = cache
            .iter()
            .min_by_key(|(_, (at, _))| *at)
            .map(|(key, _)| key.clone());
        if let Some(oldest) = oldest {
            cache.remove(&oldest);
        }
    }
    cache.insert(key, (Instant::now(), list.clone()));
    Ok(list)
}

pub(crate) fn with_kept(
    got: Result<Versions, String>,
    source: &Source,
    kept: Vec<crate::kept_versions::Kept>,
) -> Result<Versions, String> {
    if source.releases.is_none() || kept.is_empty() {
        return got;
    }
    let mut list = match got {
        Ok(list) if list.kind != "releases" => return Ok(list),
        Ok(list) => list,
        Err(_) => Versions {
            kind: "releases",
            versions: Vec::new(),
        },
    };
    for old in kept {
        let known = list
            .versions
            .iter_mut()
            .find(|v| v.tag.as_deref() == Some(old.tag.as_str()));
        match known {
            Some(version) => version.here = Some(old.bytes),
            None => list.versions.push(Version {
                id: format!("release:{}", old.tag),
                commit: None,
                title: String::new(),
                tag: Some(old.tag),
                date: None,
                prerelease: false,
                here: Some(old.bytes),
            }),
        }
    }
    Ok(list)
}

pub(crate) fn listed(source: &Source, id: &str) -> bool {
    shown()
        .lock()
        .unwrap()
        .get(&source.key())
        .is_some_and(|ids| ids.iter().any(|listed| listed == id))
}

fn fetch(source: &Source) -> Result<Versions, String> {
    match (&source.github, source.releases) {
        (Some(repo), Some(pc)) => {
            let versions = match every_release(repo).map(|list| parse_releases(&list, &pc)) {
                Err(error) if error != "unavailable" && crate::release::home(repo).is_none() => {
                    releases_from_web(repo, &pc).map_err(|_| error)?
                }
                other => other?,
            };
            Ok(Versions {
                kind: "releases",
                versions,
            })
        }
        (None, Some(_)) => Err("unavailable".into()),
        (Some(repo), None) if crate::release::home(repo).is_none() => {
            let branch = source
                .branch
                .as_deref()
                .map(|b| format!("&sha={b}"))
                .unwrap_or_default();
            let from_api = api(&format!(
                "https://api.github.com/repos/{repo}/commits?per_page={COMMITS}{branch}"
            ))
            .and_then(|commits| {
                let tags = api(&format!(
                    "https://api.github.com/repos/{repo}/tags?per_page={TAGS}"
                ))
                .unwrap_or_else(|_| b"[]".to_vec());
                parse_commits(&commits, &tags)
            });
            let versions = match from_api {
                Err(error) if error != "unavailable" => {
                    commits_from_web(repo, source).map_err(|_| error)?
                }
                other => other?,
            };
            Ok(Versions {
                kind: "commits",
                versions,
            })
        }
        (_, None) => Ok(Versions {
            kind: "commits",
            versions: parse_ls_remote(&ls_remote(source)?, source.branch.as_deref()),
        }),
    }
}

fn every_release(repo: &str) -> Result<Vec<serde_json::Value>, String> {
    if crate::release::home(repo).is_some() {
        return crate::release::from_every_home(repo, |home| {
            let url = home.api(&format!("releases?limit={RELEASES}"));
            pages(|page| api(&format!("{url}&page={page}")), true)
        });
    }
    let url = crate::release::releases_url(repo, RELEASES);
    pages(|page| api(&format!("{url}&page={page}")), false)
}

fn pages(
    read: impl Fn(usize) -> Result<Vec<u8>, String>,
    until_empty: bool,
) -> Result<Vec<serde_json::Value>, String> {
    let mut all = Vec::new();
    for page in 1..=PAGES {
        let body = match read(page) {
            Ok(body) => body,
            Err(_) if page > 1 => break,
            Err(error) => return Err(error),
        };
        let mut rows: Vec<serde_json::Value> =
            serde_json::from_slice(&body).map_err(|_| "error")?;
        let last = rows.is_empty() || (!until_empty && rows.len() < RELEASES);
        all.append(&mut rows);
        if last {
            break;
        }
    }
    Ok(all)
}

fn api(url: &str) -> Result<Vec<u8>, String> {
    use crate::github::Error;
    crate::github::get(url, 4 * 1024 * 1024).map_err(|error| {
        match error {
            Error::Limited(_) | Error::Status(403 | 429) => "rateLimit",
            Error::Status(404 | 451) | Error::TooLarge => "unavailable",
            _ => "error",
        }
        .to_owned()
    })
}

fn tag_in_link(link: &str) -> Option<String> {
    let (_, rest) = link.split_once("/releases/tag/")?;
    let raw = rest.split(['?', '#']).next()?;
    let tag = crate::release::percent_decode(raw);
    crate::launcher::valid_branch(&tag).then_some(tag)
}

fn releases_from_web(repo: &str, pc: &crate::release::Pc) -> Result<Vec<Version>, String> {
    let feed = crate::github_web::page(&format!("https://github.com/{repo}/releases.atom"))?;
    let listed: Vec<(String, crate::github_web::Entry)> = crate::github_web::entries(&feed)
        .into_iter()
        .filter_map(|entry| Some((tag_in_link(&entry.link)?, entry)))
        .take(RELEASES)
        .collect();
    let fits: Vec<Result<bool, String>> = std::thread::scope(|scope| {
        let waiting: Vec<_> = listed
            .iter()
            .map(|(tag, _)| {
                scope.spawn(move || {
                    crate::release::from_web(repo, tag)
                        .map(|release| crate::release::choose(&release.assets, pc).is_some())
                })
            })
            .collect();
        waiting
            .into_iter()
            .map(|handle| handle.join().unwrap_or_else(|_| Err("error".into())))
            .collect()
    });
    if !fits.is_empty() && fits.iter().all(Result::is_err) {
        return Err(fits
            .into_iter()
            .find_map(Result::err)
            .unwrap_or_else(|| "error".into()));
    }
    Ok(listed
        .into_iter()
        .zip(fits)
        .filter(|(_, fit)| *fit == Ok(true))
        .map(|((tag, entry), _)| Version {
            here: None,
            id: format!("release:{tag}"),
            commit: None,
            title: if entry.title == tag {
                String::new()
            } else {
                entry.title
            },
            prerelease: crate::dvr_mod_recipes::test_version(&tag),
            tag: Some(tag),
            date: entry.updated,
        })
        .collect())
}

fn commits_of_feed(feed: &str) -> Vec<Version> {
    crate::github_web::entries(feed)
        .into_iter()
        .filter_map(|entry| {
            let sha = entry.id.rsplit('/').next()?.to_ascii_lowercase();
            is_sha(&sha).then(|| Version {
                here: None,
                id: format!("commit:{sha}"),
                commit: Some(sha),
                tag: None,
                title: entry.title.lines().next().unwrap_or("").trim().to_owned(),
                date: entry.updated,
                prerelease: false,
            })
        })
        .take(COMMITS)
        .collect()
}

fn commits_from_web(repo: &str, source: &Source) -> Result<Vec<Version>, String> {
    let url = match source
        .branch
        .as_deref()
        .filter(|branch| crate::launcher::valid_branch(branch))
    {
        Some(branch) => format!("https://github.com/{repo}/commits/{branch}.atom"),
        None => format!("https://github.com/{repo}/commits.atom"),
    };
    let commits = commits_of_feed(&crate::github_web::page(&url)?);
    if commits.is_empty() {
        return Err("error".into());
    }
    let tags = ls_remote(source)
        .map(|text| refs_of_ls_remote(&text, source.branch.as_deref()).1)
        .unwrap_or_default();
    Ok(with_tags(commits, &tags))
}

fn with_tags(mut out: Vec<Version>, tags: &[(String, String)]) -> Vec<Version> {
    for version in &mut out {
        if version.tag.is_none() {
            version.tag = tags
                .iter()
                .find(|(_, sha)| version.commit.as_deref() == Some(sha.as_str()))
                .map(|(name, _)| name.clone());
        }
    }
    let mut older = 0;
    for (name, sha) in tags {
        if older == OLDER_TAGS {
            break;
        }
        if out
            .iter()
            .any(|v| v.commit.as_deref() == Some(sha.as_str()))
        {
            continue;
        }
        out.push(Version {
            here: None,
            id: format!("tag:{name}"),
            commit: Some(sha.clone()),
            tag: Some(name.clone()),
            title: String::new(),
            date: None,
            prerelease: false,
        });
        older += 1;
    }
    out
}

fn ls_remote(source: &Source) -> Result<String, String> {
    let head = match &source.branch {
        Some(b) if crate::launcher::valid_branch(b) => format!("refs/heads/{b}"),
        _ => "HEAD".to_owned(),
    };
    let mut c = crate::tools::git();
    c.args(["ls-remote", "--"])
        .arg(&source.clone_url)
        .arg(head)
        .arg("refs/tags/*")
        .env("GIT_TERMINAL_PROMPT", "0");
    crate::launcher::hide_window(&mut c);
    let out = c.output().map_err(|_| "error".to_owned())?;
    if !out.status.success() {
        return Err("unavailable".into());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn parse_ls_remote(text: &str, branch: Option<&str>) -> Vec<Version> {
    let (head, tags) = refs_of_ls_remote(text, branch);
    let mut out: Vec<Version> = head
        .map(|sha| Version {
            here: None,
            id: format!("commit:{sha}"),
            tag: tags.iter().find(|(_, c)| *c == sha).map(|(t, _)| t.clone()),
            commit: Some(sha),
            title: String::new(),
            date: None,
            prerelease: false,
        })
        .into_iter()
        .collect();
    for (tag, sha) in tags {
        if out
            .iter()
            .any(|v| v.commit.as_deref() == Some(sha.as_str()))
        {
            continue;
        }
        out.push(Version {
            here: None,
            id: format!("tag:{tag}"),
            commit: Some(sha),
            tag: Some(tag),
            title: String::new(),
            date: None,
            prerelease: false,
        });
        if out.len() > COMMITS {
            break;
        }
    }
    out
}

type Refs = (Option<String>, Vec<(String, String)>);

fn refs_of_ls_remote(text: &str, branch: Option<&str>) -> Refs {
    let head_ref = branch.map_or("HEAD".to_owned(), |b| format!("refs/heads/{b}"));
    let mut head = None;
    let mut tags: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let Some((sha, name)) = line.split_once('\t') else {
            continue;
        };
        let (sha, name) = (sha.trim(), name.trim());
        if !is_sha(sha) {
            continue;
        }
        if name == head_ref {
            head = Some(sha.to_ascii_lowercase());
        } else if let Some(tag) = name.strip_prefix("refs/tags/") {
            let (tag, peeled) = match tag.strip_suffix("^{}") {
                Some(tag) => (tag, true),
                None => (tag, false),
            };
            if !crate::launcher::valid_branch(tag) {
                continue;
            }
            match tags.iter_mut().find(|(name, _)| name == tag) {
                Some(entry) if peeled => entry.1 = sha.to_ascii_lowercase(),
                Some(_) => {}
                None => tags.push((tag.to_owned(), sha.to_ascii_lowercase())),
            }
        }
    }
    tags.sort_by(|a, b| newer_first(&a.0, &b.0));
    (head, tags)
}

fn numbers(tag: &str) -> Vec<u64> {
    tag.split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .take(8)
        .filter_map(|part| part.parse().ok())
        .collect()
}

fn newer_first(a: &str, b: &str) -> std::cmp::Ordering {
    let (na, nb) = (numbers(a), numbers(b));
    nb.is_empty()
        .cmp(&na.is_empty())
        .reverse()
        .then_with(|| nb.cmp(&na))
        .then_with(|| a.cmp(b))
}

fn parse_commits(commits: &[u8], tags: &[u8]) -> Result<Vec<Version>, String> {
    let commits: serde_json::Value = serde_json::from_slice(commits).map_err(|_| "error")?;
    let tags: serde_json::Value = serde_json::from_slice(tags).unwrap_or_default();
    let tags: Vec<(String, String)> = tags
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tag| {
            let name = tag["name"].as_str()?.trim();
            let sha = tag["commit"]["sha"].as_str()?;
            (crate::launcher::valid_branch(name) && is_sha(sha))
                .then(|| (name.to_owned(), sha.to_ascii_lowercase()))
        })
        .collect();
    let out: Vec<Version> = commits
        .as_array()
        .ok_or("error")?
        .iter()
        .filter_map(|c| {
            let sha = c["sha"]
                .as_str()
                .filter(|s| is_sha(s))?
                .to_ascii_lowercase();
            let message = c["commit"]["message"].as_str().unwrap_or("");
            let date = c["commit"]["committer"]["date"]
                .as_str()
                .or_else(|| c["commit"]["author"]["date"].as_str())
                .map(str::to_owned);
            Some(Version {
                here: None,
                id: format!("commit:{sha}"),
                tag: None,
                commit: Some(sha),
                title: message.lines().next().unwrap_or("").trim().to_owned(),
                date,
                prerelease: false,
            })
        })
        .take(COMMITS)
        .collect();
    Ok(with_tags(out, &tags))
}

fn parse_releases(list: &[serde_json::Value], pc: &crate::release::Pc) -> Vec<Version> {
    list.iter()
        .filter(|r| r["draft"] != true)
        .filter_map(|r| {
            let release = crate::release::parse(&serde_json::to_vec(r).ok()?).ok()?;
            crate::release::choose(&release.assets, pc)?;
            if !crate::launcher::valid_branch(&release.tag) {
                return None;
            }
            let name = r["name"].as_str().unwrap_or("").trim();
            Some(Version {
                here: None,
                id: format!("release:{}", release.tag),
                commit: None,
                title: if name == release.tag {
                    String::new()
                } else {
                    name.to_owned()
                },
                tag: Some(release.tag),
                date: r["published_at"].as_str().map(str::to_owned),
                prerelease: r["prerelease"] == true,
            })
        })
        .collect()
}

fn pins() -> &'static Mutex<HashMap<String, Wanted>> {
    static PINS: OnceLock<Mutex<HashMap<String, Wanted>>> = OnceLock::new();
    PINS.get_or_init(Default::default)
}

pub(crate) fn pin(repo: &str, wanted: Wanted) {
    pins().lock().unwrap().insert(repo.to_owned(), wanted);
}

pub(crate) fn unpin(repo: &str) {
    pins().lock().unwrap().remove(repo);
}

pub(crate) fn release_pinned(repo: &str) -> Option<String> {
    match pinned(repo)? {
        Wanted::Release(tag) => Some(tag),
        _ => None,
    }
}

pub(crate) fn commit_or_tag_pinned(repo: &str) -> bool {
    matches!(pinned(repo), Some(Wanted::Commit(_) | Wanted::Tag(_)))
}

fn pinned(repo: &str) -> Option<Wanted> {
    pins().lock().unwrap().get(repo).cloned()
}

pub(crate) struct Held(String);

impl Drop for Held {
    fn drop(&mut self) {
        unpin(&self.0);
    }
}

pub(crate) fn hold(repo: &str) -> Held {
    Held(repo.to_owned())
}

pub(crate) fn refspec(repo: &str) -> Option<String> {
    match pinned(repo)? {
        Wanted::Commit(sha) => Some(sha),
        Wanted::Tag(tag) => Some(format!("refs/tags/{tag}")),
        Wanted::Release(_) => None,
    }
}

pub(crate) fn release_wanted(
    repo: &str,
    github: &str,
    pc: &crate::release::Pc,
    built: Option<&str>,
) -> Result<Option<crate::release::Release>, String> {
    let Some(Wanted::Release(tag)) = pinned(repo) else {
        return crate::release::next(github, pc, built);
    };
    let read = |url: &str| crate::github::get(url, 4 * 1024 * 1024);
    let answer = if crate::release::home(github).is_some() {
        crate::release::from_every_home(github, |home| {
            let body = read(&home.api(&format!("releases/tags/{tag}")))?;
            let row = serde_json::from_slice(&body)
                .map_err(|error| crate::github::Error::Other(error.to_string()))?;
            Ok(vec![row])
        })
        .map(|rows| rows[0].to_string().into_bytes())
    } else {
        read(&crate::release::release_url(github, &tag))
    };
    match answer {
        Ok(body) => crate::release::parse(&body).map(Some),
        Err(crate::github::Error::Status(404)) => {
            Err(format!("The release {tag} is no longer published."))
        }
        Err(error) if crate::release::home(github).is_some() => {
            Err(format!("Could not read the release {tag}: {error:?}"))
        }
        Err(error) => match crate::release::from_web(github, &tag) {
            Ok(release) if !release.assets.is_empty() => Ok(Some(release)),
            _ => Err(match error {
                crate::github::Error::Limited(_) => {
                    "GitHub limits requests from this network; try again in a few minutes".into()
                }
                error => format!("Could not read the release {tag}: {error:?}"),
            }),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(c: char) -> String {
        c.to_string().repeat(40)
    }

    #[test]
    fn versions_kept_on_this_pc_show_even_without_the_net() {
        let source = Source {
            github: Some("o/port".into()),
            branch: None,
            clone_url: "https://github.com/o/port".into(),
            releases: Some(crate::release::Pc::this(None)),
        };
        let kept = |tag: &str| crate::kept_versions::Kept {
            tag: tag.into(),
            asset: "port.zip".into(),
            url: String::new(),
            kind: crate::release::Kind::Zip,
            sha256: "a".repeat(64),
            bytes: 7,
            at: 1,
        };
        let offline = with_kept(Err("error".into()), &source, vec![kept("v2"), kept("v1")]);
        let offline = offline.unwrap();
        assert_eq!(offline.versions.len(), 2);
        assert_eq!(offline.versions[0].id, "release:v2");
        assert_eq!(offline.versions[0].here, Some(7));
        let online = with_kept(Ok(offline), &source, vec![kept("v2")]).unwrap();
        assert_eq!(online.versions.len(), 2);
        assert!(with_kept(Err("error".into()), &source, Vec::new()).is_err());
        let git = Source {
            releases: None,
            ..source
        };
        assert!(with_kept(Err("error".into()), &git, vec![kept("v2")]).is_err());
    }

    #[test]
    fn ids_are_checked_before_git_sees_them() {
        assert_eq!(
            Wanted::parse(&format!("commit:{}", sha('A'))),
            Some(Wanted::Commit(sha('a')))
        );
        assert_eq!(Wanted::parse("tag:v1.2"), Some(Wanted::Tag("v1.2".into())));
        assert_eq!(
            Wanted::parse("release:v1.0.14"),
            Some(Wanted::Release("v1.0.14".into()))
        );
        for bad in [
            "commit:main",
            "commit:abc",
            "tag:--upload-pack=x",
            "tag:a..b",
            "release:",
            "branch:main",
            "v1.2",
        ] {
            assert_eq!(Wanted::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn commits_are_named_by_their_tags_and_older_tags_follow() {
        let commits = format!(
            r#"[{{"sha":"{}","commit":{{"message":"Fix the menu\n\nBody","committer":{{"date":"2026-11-30T10:00:00Z"}}}}}},
                {{"sha":"{}","commit":{{"message":"Second","author":{{"date":"2026-11-29T10:00:00Z"}}}}}},
                {{"sha":"main","commit":{{"message":"not a commit"}}}}]"#,
            sha('b'),
            sha('c')
        );
        let tags = format!(
            r#"[{{"name":"v2.0","commit":{{"sha":"{}"}}}},{{"name":"v1.0","commit":{{"sha":"{}"}}}},{{"name":"--bad","commit":{{"sha":"{}"}}}}]"#,
            sha('c'),
            sha('d'),
            sha('e')
        );
        let list = parse_commits(commits.as_bytes(), tags.as_bytes()).unwrap();
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].id, format!("commit:{}", sha('b')));
        assert_eq!(list[0].title, "Fix the menu");
        assert_eq!(list[0].date.as_deref(), Some("2026-11-30T10:00:00Z"));
        assert_eq!(list[1].tag.as_deref(), Some("v2.0"));
        assert_eq!(list[1].date.as_deref(), Some("2026-11-29T10:00:00Z"));
        assert_eq!(list[2].id, "tag:v1.0");
        assert_eq!(list[2].commit, Some(sha('d')));
    }

    #[test]
    fn releases_without_a_download_for_this_pc_are_left_out() {
        let body = r#"[
            {"tag_name":"v1.1","name":"Spring","draft":false,"prerelease":true,"published_at":"2026-11-01T00:00:00Z",
             "assets":[{"name":"App_1.1_x64-setup.exe","browser_download_url":"https://github.com/o/r/releases/download/v1.1/App_1.1_x64-setup.exe","size":1}]},
            {"tag_name":"v1.0","name":"v1.0","draft":false,
             "assets":[{"name":"source.tar.gz","browser_download_url":"https://github.com/o/r/releases/download/v1.0/source.tar.gz","size":1}]},
            {"tag_name":"v0.9","draft":true,
             "assets":[{"name":"App_0.9_x64-setup.exe","browser_download_url":"https://github.com/o/r/releases/download/v0.9/App_0.9_x64-setup.exe","size":1}]}
        ]"#;
        let pc = crate::release::Pc {
            os: crate::release::Os::Windows,
            arm: false,
            windows10: false,
        };
        let body: Vec<serde_json::Value> = serde_json::from_str(body).unwrap();
        let list = parse_releases(&body, &pc);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "release:v1.1");
        assert_eq!(list[0].title, "Spring");
        assert!(list[0].prerelease);
    }

    #[test]
    fn ls_remote_lists_the_head_then_tags_newest_first() {
        let text = format!(
            "{b}\trefs/heads/main\n{c}\trefs/tags/v1.2\n{d}\trefs/tags/v1.10\n{e}\trefs/tags/v1.10^{{}}\n{f}\trefs/tags/nightly\n{b}\trefs/tags/v1.11\n",
            b = sha('b'),
            c = sha('c'),
            d = sha('d'),
            e = sha('e'),
            f = sha('f')
        );
        let list = parse_ls_remote(&text, Some("main"));
        let ids: Vec<&str> = list.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                format!("commit:{}", sha('b')).as_str(),
                "tag:v1.10",
                "tag:v1.2",
                "tag:nightly"
            ]
        );
        assert_eq!(list[0].tag.as_deref(), Some("v1.11"));
        assert_eq!(list[1].commit, Some(sha('e')));
    }

    #[test]
    fn a_pin_names_the_fetch_and_ends_with_the_install() {
        let repo = "test/versions-pin";
        assert_eq!(refspec(repo), None);
        pin(repo, Wanted::Tag("v1.0".into()));
        {
            let _held = hold(repo);
            assert_eq!(refspec(repo).as_deref(), Some("refs/tags/v1.0"));
        }
        assert_eq!(refspec(repo), None);
        pin(repo, Wanted::Commit(sha('a')));
        assert_eq!(refspec(repo), Some(sha('a')));
        pin(repo, Wanted::Release("v2".into()));
        assert_eq!(refspec(repo), None);
        unpin(repo);
    }

    #[test]
    fn only_listed_ids_are_installed() {
        let source = Source {
            github: Some("o/r".into()),
            branch: None,
            clone_url: "https://github.com/o/r.git".into(),
            releases: None,
        };
        assert!(!listed(&source, "tag:v1"));
        shown()
            .lock()
            .unwrap()
            .insert(source.key(), vec!["tag:v1".into()]);
        assert!(listed(&source, "tag:v1"));
        assert!(!listed(&source, "tag:v2"));
        let other = Source {
            branch: Some("dev".into()),
            ..source.clone()
        };
        assert!(!listed(&other, "tag:v1"));
    }

    #[test]
    fn github_pages_stand_in_when_the_api_is_limited() {
        assert_eq!(
            tag_in_link("https://github.com/o/r/releases/tag/v0.2.0").as_deref(),
            Some("v0.2.0")
        );
        assert_eq!(
            tag_in_link("https://github.com/o/r/releases/tag/release/1.0").as_deref(),
            Some("release/1.0")
        );
        assert_eq!(tag_in_link("https://github.com/o/r/releases/tag/--x"), None);
        assert_eq!(tag_in_link("https://github.com/o/r/commit/abc"), None);
        let feed = format!(
            r#"<feed><entry>
    <id>tag:github.com,2008:Grit::Commit/{b}</id>
    <link type="text/html" rel="alternate" href="https://github.com/o/r/commit/{b}"/>
    <title>
        Fix the menu
    </title>
    <updated>2026-12-12T14:37:47Z</updated>
  </entry><entry>
    <id>tag:github.com,2008:Grit::Commit/main</id>
    <link href="https://github.com/o/r/commit/main"/>
    <title>not a commit</title>
  </entry></feed>"#,
            b = sha('b')
        );
        let commits = commits_of_feed(&feed);
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].title, "Fix the menu");
        assert_eq!(commits[0].date.as_deref(), Some("2026-12-12T14:37:47Z"));
        let list = with_tags(
            commits,
            &[("v1.1".into(), sha('b')), ("v1.0".into(), sha('c'))],
        );
        let ids: Vec<&str> = list.iter().map(|v| v.id.as_str()).collect();
        assert_eq!(ids, [format!("commit:{}", sha('b')).as_str(), "tag:v1.0"]);
        assert_eq!(list[0].tag.as_deref(), Some("v1.1"));
    }

    #[test]
    #[ignore = "reads github.com"]
    fn the_web_lists_work_on_a_real_project() {
        let pc = crate::release::Pc {
            os: crate::release::Os::Windows,
            arm: false,
            windows10: false,
        };
        let releases = releases_from_web("recompdev/tequila", &pc).unwrap();
        assert!(!releases.is_empty(), "{releases:?}");
        assert!(releases.iter().all(|v| v.id.starts_with("release:")));
        let source = Source {
            github: Some("recompdev/tequila".into()),
            branch: None,
            clone_url: "https://github.com/recompdev/tequila.git".into(),
            releases: None,
        };
        let commits = commits_from_web("recompdev/tequila", &source).unwrap();
        assert!(!commits.is_empty());
        assert!(commits[0].commit.is_some() && commits[0].date.is_some());
        let found = crate::release::from_web("recompdev/tequila", "v0.2.0").unwrap();
        assert!(found
            .assets
            .iter()
            .any(|a| a.name == "tequila-win64.zip" && a.digest.is_some()));
        let ours = crate::dvr_mods::launcher_releases_from_web().unwrap();
        assert!(!ours.is_empty() && !ours[0].body.is_empty());
        assert!(ours[0].assets.iter().any(|a| a.name.ends_with(".exe")));
    }

    #[test]
    fn every_page_of_releases_is_read() {
        let rows = |from: usize, count: usize| {
            let rows: Vec<serde_json::Value> = (from..from + count)
                .map(|n| serde_json::json!({ "tag_name": format!("v{n}") }))
                .collect();
            Ok(serde_json::to_vec(&rows).unwrap())
        };
        let github = pages(
            |page| match page {
                1 => rows(0, RELEASES),
                2 => rows(RELEASES, 7),
                _ => panic!("page {page} was asked for"),
            },
            false,
        );
        assert_eq!(github.unwrap().len(), RELEASES + 7);
        let home = pages(
            |page| match page {
                1 => rows(0, 50),
                2 => rows(50, 18),
                _ => rows(0, 0),
            },
            true,
        );
        assert_eq!(home.unwrap()[67]["tag_name"], "v67");
        let cut = |page| match page {
            1 => rows(0, RELEASES),
            _ => Err("rateLimit".to_owned()),
        };
        assert_eq!(pages(cut, false).unwrap().len(), RELEASES);
        assert_eq!(
            pages(|_| Err("unavailable".into()), true).unwrap_err(),
            "unavailable"
        );
        assert!(pages(|_| Ok(b"{}".to_vec()), true).is_err());
    }

    #[test]
    #[ignore = "reads the network"]
    fn every_release_of_vodka_can_be_picked() {
        let source = Source {
            github: Some("skuza-oss/vodka".into()),
            branch: None,
            clone_url: String::new(),
            releases: Some(crate::release::Pc {
                os: crate::release::Os::Windows,
                arm: false,
                windows10: false,
            }),
        };
        let list = get(&source).unwrap().versions;
        println!("{}", list.len());
        assert!(list.len() >= 39);
        for tag in ["v0.9.2", "v0.9.0", "v0.7.5", "v0.6.0", "v0.4.9", "v0.4.3"] {
            let id = format!("release:{tag}");
            assert!(listed(&source, &id), "{tag}");
            pin("dvr-test/every", Wanted::parse(&id).unwrap());
            let pc = source.releases.unwrap();
            let found = release_wanted("dvr-test/every", "skuza-oss/vodka", &pc, None)
                .unwrap()
                .unwrap();
            unpin("dvr-test/every");
            assert_eq!(found.tag, tag);
            assert!(crate::release::choose(&found.assets, &pc).is_some());
        }
    }

    #[test]
    fn a_failed_list_is_not_kept_so_trying_again_asks_again() {
        let source = Source {
            github: None,
            branch: None,
            clone_url: String::new(),
            releases: Some(crate::release::Pc {
                os: crate::release::Os::Windows,
                arm: false,
                windows10: false,
            }),
        };
        assert_eq!(get(&source).unwrap_err(), "unavailable");
        assert!(!cache().lock().unwrap().contains_key(&source.key()));
    }
}
