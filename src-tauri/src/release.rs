use crate::github::Error;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

pub(crate) const RECORD: &str = "release.json";
pub(crate) const FOLDER: &str = "from-release";
const MAX_BYTES: u64 = 8 * 1024 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Asset {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub digest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Release {
    pub tag: String,
    pub assets: Vec<Asset>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Kind {
    Zip,
    Program,
    Setup,
    Msi,
    Repo,
    Source,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Record {
    pub tag: String,
    pub asset: String,
    pub kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<crate::download::Source>,
}

pub(crate) fn read(target: &Path) -> Option<Record> {
    serde_json::from_slice(&std::fs::read(target.join(RECORD)).ok()?).ok()
}

pub(crate) fn write(target: &Path, record: &Record) -> Result<(), String> {
    let path = target.join(RECORD);
    let temporary = path.with_extension("tmp");
    let bytes = serde_json::to_vec(record).map_err(|error| error.to_string())?;
    std::fs::write(&temporary, bytes)
        .and_then(|_| std::fs::rename(&temporary, &path))
        .map_err(|error| format!("Could not record the release install: {error}"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Os {
    Windows,
    Macos,
    Linux,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pc {
    pub os: Os,
    pub arm: bool,
    pub windows10: bool,
}

impl Pc {
    pub(crate) fn this(os_build: Option<u32>) -> Pc {
        let os = if cfg!(windows) {
            Os::Windows
        } else if cfg!(target_os = "macos") {
            Os::Macos
        } else {
            Os::Linux
        };
        let os_build = os_build.or_else(|| {
            cfg!(windows)
                .then(crate::dvr_runtimes::windows_build)
                .filter(|build| *build > 0)
        });
        Pc {
            os,
            arm: cfg!(target_arch = "aarch64"),
            windows10: os == Os::Windows && os_build.is_some_and(|build| build < 22000),
        }
    }
}

pub(crate) fn home(repo: &str) -> Option<String> {
    crate::homes::of(repo).map(|home| home.link())
}

pub(crate) fn published_at(repo: &str) -> Option<String> {
    github_repo(repo).or_else(|| home(repo))
}

pub(crate) fn releases_url(repo: &str, count: usize) -> String {
    match crate::homes::of(repo) {
        Some(home) => home.api(&format!("releases?limit={count}")),
        None => format!("https://api.github.com/repos/{repo}/releases?per_page={count}"),
    }
}

pub(crate) fn release_url(repo: &str, tag: &str) -> String {
    match crate::homes::of(repo) {
        Some(home) => home.api(&format!("releases/tags/{tag}")),
        None => format!("https://api.github.com/repos/{repo}/releases/tags/{tag}"),
    }
}

type Rows = Vec<serde_json::Value>;

fn has_files(row: &serde_json::Value) -> bool {
    row["assets"].as_array().is_some_and(|all| !all.is_empty())
}

fn joined(lists: Vec<Rows>) -> Rows {
    let at = |row: &serde_json::Value| row["published_at"].as_str().unwrap_or("").to_owned();
    let mut lists = lists.into_iter();
    let mut all = lists.next().unwrap_or_default();
    let mut more = false;
    for mut row in lists.flatten() {
        more = true;
        match all
            .iter_mut()
            .find(|old| old["tag_name"] == row["tag_name"])
        {
            Some(old) => {
                let date = at(old).max(at(&row));
                if !has_files(old) && has_files(&row) {
                    std::mem::swap(old, &mut row);
                }
                old["published_at"] = date.into();
            }
            None => all.push(row),
        }
    }
    if more {
        all.sort_by_key(|row| std::cmp::Reverse(at(row)));
    }
    all
}

fn read_all<E: Send>(
    homes: &[crate::homes::Home],
    read: &(impl Fn(&crate::homes::Home) -> Result<Rows, E> + Sync),
) -> Vec<Result<Rows, E>> {
    std::thread::scope(|scope| {
        let waiting: Vec<_> = homes
            .iter()
            .map(|home| scope.spawn(move || read(home)))
            .collect();
        waiting
            .into_iter()
            .filter_map(|answer| answer.join().ok())
            .collect()
    })
}

pub(crate) fn from_every_home<E: Send>(
    repo: &str,
    read: impl Fn(&crate::homes::Home) -> Result<Rows, E> + Sync,
) -> Result<Rows, E> {
    let mut answers = read_all(&crate::homes::kept(repo), &read);
    if !answers.iter().flatten().flatten().any(has_files) {
        answers.extend(read_all(&crate::homes::spares(repo), &read));
    }
    let mut lists = Vec::new();
    let mut failed = None;
    for answer in answers {
        match answer {
            Ok(list) => lists.push(list),
            Err(error) => failed = failed.or(Some(error)),
        }
    }
    match failed {
        Some(error) if lists.is_empty() => Err(error),
        _ => Ok(joined(lists)),
    }
}

pub(crate) fn newest_rows(repo: &str, count: usize) -> Result<Rows, Error> {
    let read = |url: &str| {
        let body = crate::github::get(url, 4 * 1024 * 1024)?;
        serde_json::from_slice(&body).map_err(|error| Error::Other(format!("The answer: {error}")))
    };
    if home(repo).is_none() {
        return read(&releases_url(repo, count));
    }
    from_every_home(repo, |home| {
        read(&home.api(&format!("releases?limit={count}")))
    })
}

fn from_a_known_host(url: &str) -> bool {
    url.starts_with("https://github.com/") || crate::homes::serves(url)
}

fn digest_in(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hex, file) = line.trim().split_once(char::is_whitespace)?;
        let same = file.trim().trim_start_matches('*') == name;
        (same && hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| format!("sha256:{}", hex.to_ascii_lowercase()))
    })
}

pub(crate) fn with_digest(found: &Release, mut asset: Asset) -> Result<Asset, String> {
    let sums = found
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().starts_with("sha256sums"));
    let Some(sums) = sums.filter(|sums| asset.digest.is_none() && from_a_known_host(&sums.url))
    else {
        return Ok(asset);
    };
    let unread = |error: String| format!("Could not read {}: {error}", sums.name);
    let agent = crate::net::builder()
        .timeout(Duration::from_secs(15))
        .build();
    let list = crate::steady::open(agent, &sums.url, &sums.name, &|_| {})
        .map_err(|error| unread(error.to_string()))?;
    let mut bytes = Vec::new();
    list.take(1 << 20)
        .read_to_end(&mut bytes)
        .map_err(|error| unread(error.to_string()))?;
    asset.digest = digest_in(&String::from_utf8_lossy(&bytes), &asset.name);
    Ok(asset)
}

pub(crate) fn github_repo(repo: &str) -> Option<String> {
    let path = match repo.split_once("://") {
        None => repo,
        Some(("https", rest)) => rest
            .strip_prefix("github.com/")?
            .trim_end_matches('/')
            .trim_end_matches(".git"),
        Some(_) => return None,
    };
    let (owner, name) = path.split_once('/')?;
    let part = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    (part(owner) && part(name)).then(|| format!("{owner}/{name}"))
}

pub(crate) fn parse(body: &[u8]) -> Result<Release, String> {
    let json: serde_json::Value =
        serde_json::from_slice(body).map_err(|error| format!("GitHub's answer: {error}"))?;
    parse_release(&json)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Listed {
    pub release: Release,
    pub pre: bool,
    pub at: String,
}

pub(crate) fn parse_list(body: &[u8]) -> Result<Vec<Listed>, String> {
    let json: serde_json::Value =
        serde_json::from_slice(body).map_err(|error| format!("GitHub's answer: {error}"))?;
    Ok(listed_of(
        json.as_array()
            .ok_or("GitHub's answer is not a list of releases")?,
    ))
}

fn listed_of(rows: &[serde_json::Value]) -> Vec<Listed> {
    rows.iter()
        .filter(|release| release["draft"] != true)
        .filter_map(|release| {
            Some(Listed {
                release: parse_release(release).ok()?,
                pre: release["prerelease"] == true,
                at: release["published_at"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            })
        })
        .collect()
}

fn same_numbering(one: &str, other: &str) -> bool {
    let word = |tag: &str| -> String {
        tag.chars()
            .take_while(|c| !c.is_ascii_digit())
            .filter(char::is_ascii_alphabetic)
            .collect::<String>()
            .to_ascii_lowercase()
            .trim_end_matches('v')
            .to_owned()
    };
    let dated = |tag: &str| {
        crate::dvr_mod_recipes::version_key(tag)
            .first()
            .is_some_and(|major| *major >= 1000)
    };
    word(one) == word(other) && dated(one) == dated(other)
}

fn after(one: &Listed, other: &Listed) -> bool {
    use std::cmp::Ordering;
    let (a, b) = (&one.release.tag, &other.release.tag);
    if a == b {
        return false;
    }
    let numbers = same_numbering(a, b)
        .then(|| crate::dvr_mod_recipes::order(a, b))
        .flatten();
    match numbers {
        Some(Ordering::Greater) => true,
        Some(Ordering::Less) => false,
        _ if !one.at.is_empty() && !other.at.is_empty() => one.at > other.at,
        numbers => numbers.is_none(),
    }
}

fn newest_of<'a>(list: impl Iterator<Item = &'a Listed>) -> Option<&'a Listed> {
    list.fold(None, |best: Option<&Listed>, one| match best {
        Some(best) if after(best, one) || !after(one, best) => Some(best),
        _ => Some(one),
    })
}

fn only_its_launcher(listed: &Listed) -> bool {
    listed.release.tag.to_ascii_lowercase().contains("launcher")
        && listed
            .release
            .assets
            .iter()
            .any(|asset| crate::own_launcher::is_launcher_name(&asset.name))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Offer {
    pub tag: Option<String>,
    pub test: Option<String>,
}

pub(crate) fn offer(list: &[Listed], pc: &Pc, built: Option<&str>) -> Offer {
    let fits = |listed: &&Listed| {
        !only_its_launcher(listed) && choose(&listed.release.assets, pc).is_some()
    };
    let mut fitting: Vec<&Listed> = list.iter().filter(fits).collect();
    if fitting.is_empty() {
        fitting = list.iter().collect();
    }
    let finished = newest_of(fitting.iter().copied().filter(|listed| !listed.pre));
    let test = newest_of(fitting.iter().copied().filter(|listed| listed.pre));
    let (main, test) = match (finished, test) {
        (Some(main), Some(test)) => (main, after(test, main).then_some(test)),
        (Some(main), None) => (main, None),
        (None, Some(test)) => (test, None),
        (None, None) => return Offer::default(),
    };
    let tag_of = |listed: &Listed| listed.release.tag.clone();
    let Some(built) = built.map(str::trim).filter(|built| !built.is_empty()) else {
        return Offer {
            tag: Some(tag_of(main)),
            test: test.map(tag_of),
        };
    };
    let mine = list
        .iter()
        .find(|listed| listed.release.tag == built)
        .cloned()
        .unwrap_or_else(|| Listed {
            release: Release {
                tag: built.to_owned(),
                assets: Vec::new(),
            },
            pre: crate::dvr_mod_recipes::test_version(built),
            at: String::new(),
        });
    let main = Some(main).filter(|listed| after(listed, &mine));
    let test = test.filter(|listed| after(listed, &mine));
    if mine.pre {
        let next = newest_of(main.into_iter().chain(test));
        return Offer {
            tag: Some(next.map_or_else(|| built.to_owned(), tag_of)),
            test: None,
        };
    }
    Offer {
        tag: Some(main.map_or_else(|| built.to_owned(), tag_of)),
        test: test.map(tag_of),
    }
}

pub(crate) fn parse_companion(body: &[u8], tag: &str, pc: &Pc) -> Result<Option<Release>, String> {
    let json: serde_json::Value =
        serde_json::from_slice(body).map_err(|error| format!("GitHub's answer: {error}"))?;
    let prefix = format!("{tag}-");
    Ok(json
        .as_array()
        .ok_or("GitHub's answer is not a list of releases")?
        .iter()
        .filter(|release| release["draft"] != true)
        .filter(|release| {
            release["tag_name"]
                .as_str()
                .is_some_and(|name| name.trim().starts_with(&prefix))
        })
        .filter_map(|release| parse_release(release).ok())
        .find(|release| choose(&release.assets, pc).is_some()))
}

pub(crate) fn companion(repo: &str, tag: &str, pc: &Pc) -> Option<Release> {
    let rows = newest_rows(repo, PER_PAGE).ok()?;
    parse_companion(&serde_json::to_vec(&rows).ok()?, tag, pc)
        .ok()
        .flatten()
}

fn parse_release(json: &serde_json::Value) -> Result<Release, String> {
    let tag = json["tag_name"]
        .as_str()
        .filter(|tag| !tag.trim().is_empty())
        .ok_or("GitHub's answer has no release tag")?
        .trim()
        .to_owned();
    let assets = json["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|asset| {
            let name = asset["name"].as_str()?.to_owned();
            let url = asset["browser_download_url"].as_str()?;
            if !from_a_known_host(url) || !crate::build_zip::valid_component(&name) {
                return None;
            }
            Some(Asset {
                name,
                url: url.to_owned(),
                size: asset["size"].as_u64().unwrap_or(0),
                digest: asset["digest"].as_str().map(str::to_owned),
            })
        })
        .collect();
    Ok(Release {
        tag,
        assets: with_joined_parts(assets),
    })
}

fn part_of(name: &str) -> Option<(&str, usize)> {
    let (whole, number) = name.rsplit_once('.')?;
    let fits = whole.to_ascii_lowercase().ends_with(".zip")
        && number.len() == 3
        && number.bytes().all(|b| b.is_ascii_digit());
    fits.then(|| number.parse().ok())
        .flatten()
        .map(|number| (whole, number))
}

fn with_joined_parts(assets: Vec<Asset>) -> Vec<Asset> {
    let mut wholes: std::collections::BTreeMap<String, Vec<(usize, Asset)>> = Default::default();
    let mut out = Vec::new();
    for asset in assets {
        match part_of(&asset.name).map(|(whole, number)| (whole.to_owned(), number)) {
            Some((whole, number)) => wholes.entry(whole).or_default().push((number, asset)),
            None => out.push(asset),
        }
    }
    for (name, mut parts) in wholes {
        parts.sort_by_key(|(number, _)| *number);
        let Some(from) = parts[0].1.url.strip_suffix(".001").map(str::to_owned) else {
            continue;
        };
        let whole = parts.iter().enumerate().all(|(at, (number, part))| {
            *number == at + 1 && part.size > 0 && part.url == format!("{from}.{number:03}")
        });
        if whole && !out.iter().any(|asset| asset.name == name) {
            out.push(Asset {
                name,
                url: format!("{from}.001"),
                size: parts.iter().map(|(_, part)| part.size).sum(),
                digest: None,
            });
        }
    }
    out
}

pub(crate) const TAKEN_DOWN: &str = msg_str!(
    "GitHub took this project's repository down after a DMCA notice, so it can no longer be downloaded or updated. An installed copy can still be played."
);

pub(crate) const TAKEN_DOWN_INSTALL: &str = msg_str!(
    "GitHub took this project down after a DMCA notice, so the launcher can't download it. Pick another project."
);

const LATEST_KEPT: Duration = Duration::from_secs(5 * 60);

pub(crate) fn listed(repo: &str) -> Result<Vec<Listed>, String> {
    type Kept = std::collections::HashMap<String, (Instant, Vec<Listed>)>;
    static KEPT: std::sync::OnceLock<std::sync::Mutex<Kept>> = std::sync::OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    if let Some((at, list)) = kept.lock().unwrap().get(repo) {
        if at.elapsed() < LATEST_KEPT {
            return Ok(list.clone());
        }
    }
    let found = listed_now(repo)?;
    let mut kept = kept.lock().unwrap();
    kept.retain(|_, (at, _)| at.elapsed() < LATEST_KEPT);
    kept.insert(repo.to_owned(), (Instant::now(), found.clone()));
    Ok(found)
}

fn listed_now(repo: &str) -> Result<Vec<Listed>, String> {
    if home(repo).is_some() {
        let rows = newest_rows(repo, PER_PAGE)
            .map_err(|error| api_error(error).replace("GitHub", &host_name(repo)))?;
        let mut list = listed_of(&rows);
        list.retain(|listed| !listed.release.assets.is_empty());
        return Ok(with_the_finished_one(repo, list));
    }
    let url = releases_url(repo, PER_PAGE);
    match crate::github::get(&url, 4 * 1024 * 1024) {
        Ok(body) => parse_list(&body).map(|list| with_the_finished_one(repo, list)),
        Err(Error::Status(404)) => Ok(listed_in_spares(repo).unwrap_or_default()),
        Err(Error::Status(451)) => listed_in_spares(repo).ok_or_else(|| TAKEN_DOWN.into()),
        Err(error) => match listed_from_web(repo) {
            Ok(list) if !list.is_empty() => Ok(list),
            web => match (listed_in_spares(repo), web) {
                (Some(list), _) => Ok(list),
                (None, Err(web)) if web != TAKEN_DOWN => Err(api_error(error)),
                (None, web) => web,
            },
        },
    }
}

fn rows_of(home: &crate::homes::Home, count: usize) -> Result<Rows, Error> {
    let body = crate::github::get(
        &home.api(&format!("releases?limit={count}")),
        4 * 1024 * 1024,
    )?;
    serde_json::from_slice(&body).map_err(|error| Error::Other(format!("The answer: {error}")))
}

fn listed_in_spares(repo: &str) -> Option<Vec<Listed>> {
    let answers = read_all(&crate::homes::spares(repo), &|home| rows_of(home, PER_PAGE));
    let mut list = listed_of(&joined(answers.into_iter().flatten().collect()));
    list.retain(|listed| !listed.release.assets.is_empty());
    (!list.is_empty()).then_some(list)
}

fn release_at(home: &crate::homes::Home, tag: &str) -> Option<Release> {
    let listed = rows_of(home, PER_PAGE).ok().and_then(|rows| {
        listed_of(&rows)
            .into_iter()
            .find(|listed| listed.release.tag == tag)
    });
    match listed {
        Some(listed) => Some(listed.release),
        None if home.host == "github.com" => from_web(&home.path, tag).ok(),
        None => None,
    }
}

fn same_asset<'a>(asset: &Asset, others: &'a [Asset]) -> Option<&'a Asset> {
    others.iter().find(|other| {
        other.name == asset.name
            && other.url != asset.url
            && (asset.size == 0 || other.size == 0 || other.size == asset.size)
            && match (&asset.digest, &other.digest) {
                (Some(one), Some(two)) => one.eq_ignore_ascii_case(two),
                _ => true,
            }
    })
}

pub(crate) fn same_file_elsewhere(repo: &str, tag: &str, asset: &Asset) -> Vec<Asset> {
    let mut homes = crate::homes::kept(repo);
    homes.extend(crate::homes::spares(repo));
    let releases = std::thread::scope(|scope| {
        let asked: Vec<_> = homes
            .iter()
            .map(|home| scope.spawn(move || release_at(home, tag)))
            .collect();
        asked
            .into_iter()
            .filter_map(|answer| answer.join().ok().flatten())
            .collect::<Vec<Release>>()
    });
    releases
        .iter()
        .filter_map(|release| same_asset(asset, &release.assets))
        .map(|other| stand_in(asset, other))
        .collect()
}

fn stand_in(asset: &Asset, other: &Asset) -> Asset {
    Asset {
        size: if other.size == 0 {
            asset.size
        } else {
            other.size
        },
        digest: asset.digest.clone().or(other.digest.clone()),
        ..other.clone()
    }
}

pub(crate) fn download_from_any(
    repo: &str,
    tag: &str,
    asset: &Asset,
    to: &Path,
    say: &dyn Fn(String),
    watch: &dyn Fn(u64, Option<u64>),
) -> Result<(), String> {
    let Err(error) = download_watched(asset, to, say, watch) else {
        return Ok(());
    };
    let others = same_file_elsewhere(repo, tag, asset);
    for other in others {
        let host = crate::homes::host_of(&other.url);
        say(format!("{error} Trying the same file at {host}."));
        if download_watched(&other, to, say, watch).is_ok() {
            return Ok(());
        }
    }
    Err(error)
}

fn host_name(repo: &str) -> String {
    crate::homes::of(repo).map_or_else(|| "GitHub".to_owned(), |home| home.host)
}

const PER_PAGE: usize = 20;

fn with_the_finished_one(repo: &str, mut list: Vec<Listed>) -> Vec<Listed> {
    if list.len() < PER_PAGE || list.iter().any(|listed| !listed.pre) {
        return list;
    }
    let finished = match crate::homes::of(repo) {
        Some(home) => crate::github::get(&home.api("releases/latest"), 4 * 1024 * 1024)
            .ok()
            .and_then(|body| parse(&body).ok()),
        None => latest_from_web(repo).ok().flatten(),
    };
    if let Some(release) = finished {
        let at = list.last().map(|last| last.at.clone()).unwrap_or_default();
        list.push(Listed {
            release,
            pre: false,
            at,
        });
    }
    list
}

const WEB_TAGS: usize = 4;

fn listed_from_web(repo: &str) -> Result<Vec<Listed>, String> {
    let latest = latest_from_web(repo)?;
    let feed = crate::github_web::page(&format!("https://github.com/{repo}/releases.atom"))
        .map(|feed| crate::github_web::entries(&feed))
        .unwrap_or_default();
    let tags: Vec<(String, String)> = feed
        .into_iter()
        .filter_map(|entry| {
            let tag = percent_decode(tag_of_location(&entry.link)?);
            Some((tag, entry.updated.unwrap_or_default()))
        })
        .collect();
    let date_of = |tag: &str| {
        tags.iter()
            .find(|(listed, _)| listed == tag)
            .map(|(_, at)| at.clone())
            .unwrap_or_default()
    };
    let finished = latest.as_ref().map(|latest| latest.tag.as_str());
    let mut out: Vec<Listed> = web_tags(&tags, finished)
        .into_iter()
        .filter_map(|(tag, at, pre)| {
            Some(Listed {
                release: from_web(repo, &tag).ok()?,
                pre,
                at,
            })
        })
        .collect();
    out.extend(latest.map(|release| Listed {
        at: date_of(&release.tag),
        pre: false,
        release,
    }));
    Ok(out)
}

fn web_tags(tags: &[(String, String)], finished: Option<&str>) -> Vec<(String, String, bool)> {
    let at = tags
        .iter()
        .position(|(tag, _)| Some(tag.as_str()) == finished)
        .unwrap_or(tags.len());
    tags.iter()
        .enumerate()
        .filter(|(index, _)| *index != at)
        .take(WEB_TAGS)
        .map(|(index, (tag, published))| {
            let pre = index < at || crate::dvr_mod_recipes::test_version(tag);
            (tag.clone(), published.clone(), pre)
        })
        .collect()
}

fn release_of(list: &[Listed], tag: &str) -> Option<Release> {
    list.iter()
        .find(|listed| listed.release.tag == tag)
        .map(|listed| listed.release.clone())
}

pub(crate) fn next(repo: &str, pc: &Pc, built: Option<&str>) -> Result<Option<Release>, String> {
    let list = listed(repo)?;
    Ok([built, None].into_iter().find_map(|built| {
        offer(&list, pc, built)
            .tag
            .and_then(|tag| release_of(&list, &tag))
    }))
}

pub(crate) fn latest(repo: &str) -> Result<Option<Release>, String> {
    next(repo, &Pc::this(None), None)
}

pub(crate) fn offered(repo: &str, built: Option<&str>) -> Result<Offer, String> {
    Ok(offer(&listed(repo)?, &Pc::this(None), built))
}

pub(crate) fn took_another_file(repo: &str, tag: &str, installed: &str) -> bool {
    let Ok(list) = listed(repo) else {
        return false;
    };
    let Some(release) = release_of(&list, tag) else {
        return false;
    };
    let Some((right, _)) = choose(&release.assets, &Pc::this(None)) else {
        return false;
    };
    release
        .assets
        .iter()
        .find(|asset| asset.name == installed)
        .is_some_and(|asset| name_rank(right) == 0 && name_rank(asset) == 2)
}

pub(crate) fn latest_with(
    repo: &str,
    has: impl Fn(&[Asset]) -> bool,
) -> Result<Option<Release>, String> {
    let list = listed(repo)?;
    let having = |pre: bool| {
        newest_of(
            list.iter()
                .filter(|listed| listed.pre == pre && has(&listed.release.assets)),
        )
    };
    Ok(having(false)
        .or_else(|| having(true))
        .map(|listed| listed.release.clone()))
}

fn api_error(error: Error) -> String {
    match error {
        Error::Status(451) => TAKEN_DOWN.into(),
        Error::Limited(until) => format!(
            "GitHub limits requests from this network for {} more minutes; try again then",
            until.saturating_sub(crate::github::now()).div_ceil(60)
        ),
        Error::Status(status) => format!("GitHub answered {status}"),
        Error::TooLarge => "GitHub's answer was too long".into(),
        Error::Other(error) => error,
    }
}

const WEB_KEPT: Duration = Duration::from_secs(10 * 60);

pub(crate) fn latest_from_web(repo: &str) -> Result<Option<Release>, String> {
    type Kept = std::collections::HashMap<String, (Instant, Option<Release>)>;
    static KEPT: std::sync::OnceLock<std::sync::Mutex<Kept>> = std::sync::OnceLock::new();
    let kept = KEPT.get_or_init(Default::default);
    if let Some((at, release)) = kept.lock().unwrap().get(repo) {
        if at.elapsed() < WEB_KEPT {
            return Ok(release.clone());
        }
    }
    let agent = crate::net::builder()
        .timeout(Duration::from_secs(20))
        .redirects(0)
        .user_agent(crate::brand::USER_AGENT)
        .build();
    let failed = |error: ureq::Error| match error {
        ureq::Error::Status(451, _) => TAKEN_DOWN.to_owned(),
        ureq::Error::Status(code, _) => format!("GitHub answered {code}"),
        other => other.to_string(),
    };
    let page = |url: &str| -> Result<String, String> {
        let response = agent.get(url).call().map_err(failed)?;
        let mut html = Vec::new();
        response
            .into_reader()
            .take(4 * 1024 * 1024)
            .read_to_end(&mut html)
            .map_err(|error| error.to_string())?;
        Ok(String::from_utf8_lossy(&html).into_owned())
    };
    let raw = match agent
        .get(&format!("https://github.com/{repo}/releases/latest"))
        .call()
    {
        Ok(response) if (300..400).contains(&response.status()) => {
            match response.header("location").and_then(tag_of_location) {
                Some(raw) => Some(raw.to_owned()),
                None => newest_tag_of_page(&page(&format!("https://github.com/{repo}/releases"))?)
                    .map(str::to_owned),
            }
        }
        Ok(response) => return Err(format!("GitHub answered {}", response.status())),
        Err(ureq::Error::Status(404, _)) => None,
        Err(error) => return Err(failed(error)),
    };
    let release = match raw {
        None => None,
        Some(raw) => Some(Release {
            assets: assets_of_page(&page(&format!(
                "https://github.com/{repo}/releases/expanded_assets/{raw}"
            ))?),
            tag: percent_decode(&raw),
        }),
    };
    kept.lock()
        .unwrap()
        .insert(repo.to_owned(), (Instant::now(), release.clone()));
    Ok(release)
}

pub(crate) fn tag_of_location(location: &str) -> Option<&str> {
    let (_, rest) = location.split_once("/releases/tag/")?;
    let tag = rest.split(['?', '#', '/']).next()?;
    (!tag.is_empty()).then_some(tag)
}

fn newest_tag_of_page(html: &str) -> Option<&str> {
    html.split("href=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .filter(|href| href.starts_with('/') && !href.starts_with("//"))
        .find_map(tag_of_location)
}

fn assets_of_page(html: &str) -> Vec<Asset> {
    let mut assets: Vec<Asset> = Vec::new();
    for row in html.split("<li").skip(1) {
        let Some(href) = row
            .split("href=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .find(|href| {
                href.starts_with('/')
                    && !href.starts_with("//")
                    && href.contains("/releases/download/")
            })
        else {
            continue;
        };
        let name = percent_decode(href.rsplit('/').next().unwrap_or_default());
        if !crate::build_zip::valid_component(&name) || assets.iter().any(|a| a.name == name) {
            continue;
        }
        let digest = row.split("sha256:").skip(1).find_map(|rest| {
            let hex = rest.get(..64)?;
            hex.bytes()
                .all(|b| b.is_ascii_hexdigit())
                .then(|| format!("sha256:{hex}"))
        });
        assets.push(Asset {
            name,
            url: format!("https://github.com{href}"),
            size: 0,
            digest,
        });
    }
    assets
}

pub(crate) fn from_web(repo: &str, tag: &str) -> Result<Release, String> {
    let html = crate::github_web::page(&format!(
        "https://github.com/{repo}/releases/expanded_assets/{tag}"
    ))?;
    Ok(Release {
        tag: percent_decode(tag),
        assets: assets_of_page(&html),
    })
}

pub(crate) fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let byte = text
            .get(at + 1..at + 3)
            .filter(|_| bytes[at] == b'%')
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match byte {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn words(name: &str) -> Vec<String> {
    name.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

const WINDOWS_WORDS: &[&str] = &["win", "windows", "win32", "win64", "win10", "win11", "msvc"];
const MAC_WORDS: &[&str] = &["mac", "macos", "darwin", "osx", "apple", "dmg"];
const LINUX_WORDS: &[&str] = &[
    "linux", "ubuntu", "debian", "fedora", "appimage", "deb", "rpm", "flatpak",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Arch {
    X64,
    X86,
    Arm,
}

fn arch_of(name: &str, words: &[String]) -> Option<Arch> {
    let lower = name.to_ascii_lowercase();
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    if has(&["arm64", "aarch64", "arm"]) {
        Some(Arch::Arm)
    } else if lower.contains("x86_64")
        || lower.contains("x86-64")
        || has(&["x64", "amd64", "win64", "64bit"])
    {
        Some(Arch::X64)
    } else if has(&["x86", "i386", "i686", "win32", "32bit"]) {
        Some(Arch::X86)
    } else {
        None
    }
}

fn windows_variant(words: &[String]) -> Option<u8> {
    words.iter().enumerate().find_map(|(at, word)| {
        let next = words.get(at + 1).map(String::as_str);
        match (word.as_str(), next) {
            ("win10" | "windows10", _) | ("win" | "windows", Some("10")) => Some(10),
            ("win11" | "windows11", _) | ("win" | "windows", Some("11")) => Some(11),
            _ => None,
        }
    })
}

fn kind_of(name: &str, words: &[String], os: Os) -> Option<Kind> {
    let has = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
    if has(&["source", "src", "symbols", "pdb", "sig", "sha256", "sha512"]) {
        return None;
    }
    let lower = name.to_ascii_lowercase();
    let extension = lower.rsplit_once('.').map(|(_, ext)| ext)?;
    let others: &[&[&str]] = match os {
        Os::Windows => &[MAC_WORDS, LINUX_WORDS],
        Os::Macos => &[WINDOWS_WORDS, LINUX_WORDS],
        Os::Linux => &[WINDOWS_WORDS, MAC_WORDS],
    };
    let ours = match os {
        Os::Windows => WINDOWS_WORDS,
        Os::Macos => MAC_WORDS,
        Os::Linux => LINUX_WORDS,
    };
    if others.iter().any(|list| has(list)) && !has(ours) {
        return None;
    }
    match (os, extension) {
        (Os::Windows, "exe") if has(&["setup", "install", "installer"]) => Some(Kind::Setup),
        (Os::Windows, "exe") => Some(Kind::Program),
        (Os::Windows, "msi") => Some(Kind::Msi),
        (Os::Windows, "zip") => Some(Kind::Zip),
        (Os::Linux, "appimage") => Some(Kind::Program),
        (Os::Macos | Os::Linux, "zip") if has(ours) => Some(Kind::Zip),
        _ => None,
    }
}

static CARD: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub(crate) fn set_card(vendor: crate::system::Vendor) {
    use crate::system::Vendor;
    let code = match vendor {
        Vendor::Nvidia => 1,
        Vendor::Amd => 2,
        Vendor::Intel => 3,
        _ => 0,
    };
    CARD.store(code, std::sync::atomic::Ordering::Relaxed);
}

fn card() -> u8 {
    CARD.load(std::sync::atomic::Ordering::Relaxed)
}

pub(crate) fn amd_card() -> bool {
    card() == 2
}

fn card_of(words: &[String]) -> u8 {
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    if has(&["amd", "radeon"]) {
        2
    } else if has(&["arc", "intel"]) {
        3
    } else if has(&["nvidia", "geforce", "rtx", "cuda"]) {
        1
    } else {
        0
    }
}

fn card_rank(card: u8, made_for: u8) -> u8 {
    match (card, made_for) {
        (_, 0) => 1,
        (mine, theirs) if mine == theirs => 0,
        (0, 1) => 1,
        (0, _) => 2,
        _ => 3,
    }
}

fn is_patch(words: &[String]) -> bool {
    words.iter().any(|w| w == "update" || w == "patch")
}

pub(crate) fn choose<'a>(assets: &'a [Asset], pc: &Pc) -> Option<(&'a Asset, Kind)> {
    choose_for(assets, pc, card(), false)
}

pub(crate) fn choose_update<'a>(assets: &'a [Asset], pc: &Pc) -> Option<(&'a Asset, Kind)> {
    choose_for(assets, pc, card(), true)
}

fn choose_for<'a>(
    assets: &'a [Asset],
    pc: &Pc,
    card: u8,
    patch: bool,
) -> Option<(&'a Asset, Kind)> {
    let whole_build = assets.iter().any(|asset| {
        rank(&asset.name, pc).is_some_and(|((_, _, said), kind)| kind == Kind::Zip && said == 0)
            && card_rank(card, card_of(&words(&asset.name))) <= 1
            && name_rank(asset) == 0
    });
    assets
        .iter()
        .enumerate()
        .filter_map(|(at, asset)| {
            let ((variant_rank, arch_rank, kind_rank), kind) = rank(&asset.name, pc)?;
            let words = words(&asset.name);
            let mut card_rank = card_rank(card, card_of(&words));
            if whole_build && kind == Kind::Program {
                card_rank = card_rank.max(1);
            }
            let name_rank = name_rank(asset);
            let patch_rank = u8::from(is_patch(&words) != patch);
            Some((
                (
                    card_rank,
                    variant_rank,
                    arch_rank,
                    kind_rank,
                    name_rank,
                    patch_rank,
                    at,
                ),
                asset,
                kind,
            ))
        })
        .min_by_key(|(rank, _, _)| *rank)
        .map(|(_, asset, kind)| (asset, kind))
}

fn name_rank(asset: &Asset) -> u8 {
    let project = asset
        .url
        .split_once("/releases/download/")
        .and_then(|(page, _)| page.rsplit('/').next())
        .and_then(|name| name.rsplit("--").next())
        .map(crate::build_zip::product)
        .unwrap_or_default();
    let file = crate::build_zip::product(&asset.name);
    if project.is_empty() || file == project {
        0
    } else if file.starts_with(&project) || (!file.is_empty() && project.starts_with(&file)) {
        1
    } else {
        2
    }
}

pub(crate) fn rank(name: &str, pc: &Pc) -> Option<((u8, u8, u8), Kind)> {
    let words = words(name);
    let kind = kind_of(name, &words, pc.os)?;
    let arch = arch_of(name, &words);
    let arch_rank = match (pc.arm, arch) {
        (false, Some(Arch::Arm)) => return None,
        (false, Some(Arch::X64) | None) | (true, Some(Arch::Arm)) => 0,
        (false, Some(Arch::X86)) | (true, None) => 1,
        (true, Some(Arch::X64)) => 2,
        (true, Some(Arch::X86)) => 3,
    };
    let variant_rank = match (pc.os, windows_variant(&words)) {
        (Os::Windows, Some(10)) if pc.windows10 => 0,
        (Os::Windows, None) if pc.windows10 => 1,
        (Os::Windows, Some(_)) if pc.windows10 => 2,
        (Os::Windows, Some(10)) => 1,
        _ => 0,
    };
    let says_build = arch.is_some()
        || words.iter().any(|word| {
            word == "portable"
                || WINDOWS_WORDS.contains(&word.as_str())
                || MAC_WORDS.contains(&word.as_str())
                || LINUX_WORDS.contains(&word.as_str())
        });
    let kind_rank = match kind {
        Kind::Zip if says_build => 0,
        Kind::Program if says_build || pc.os == Os::Linux => 1,
        Kind::Setup => 2,
        Kind::Msi => 3,
        Kind::Zip => 4,
        Kind::Program | Kind::Repo | Kind::Source => 5,
    };
    Some(((variant_rank, arch_rank, kind_rank), kind))
}

pub(crate) fn unbuildable(repo: &Path) -> Option<String> {
    let manifest_at = |dir: &Path| dir.join("Cargo.toml").is_file();
    let children: Vec<PathBuf> = std::fs::read_dir(repo)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .map(|entry| entry.path())
                .filter(|path| !path.ends_with(".git"))
                .collect()
        })
        .unwrap_or_default();
    if !manifest_at(repo) && !children.iter().any(|dir| manifest_at(dir)) {
        return Some("it has no Rust source (no Cargo.toml at its top or one folder down)".into());
    }
    let nested: Vec<&PathBuf> = children.iter().filter(|dir| manifest_at(dir)).collect();
    let workspace = if manifest_at(repo) {
        repo.to_owned()
    } else if let [only] = nested.as_slice() {
        (*only).clone()
    } else {
        return None;
    };
    let config = workspace.join("tauri.conf.json");
    config
        .is_file()
        .then(|| tauri_unbuildable(repo, &config))
        .flatten()
}

fn inside(root: &Path, base: &Path, relative: &str) -> Option<PathBuf> {
    let mut path = base.to_owned();
    for part in Path::new(&relative.replace('\\', "/")).components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !path.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    path.starts_with(root).then_some(path)
}

fn tauri_unbuildable(repo: &Path, config: &Path) -> Option<String> {
    let text = std::fs::read_to_string(config).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let base = config.parent()?;
    let shown = |path: &str| path.replace('\\', "/");
    let missing = |path: &str| inside(repo, base, path).is_none_or(|full| !full.exists());
    let bundle = if json["bundle"].is_object() {
        &json["bundle"]
    } else {
        &json["tauri"]["bundle"]
    };
    let resources: Vec<&str> = match &bundle["resources"] {
        serde_json::Value::Array(list) => list.iter().filter_map(|v| v.as_str()).collect(),
        serde_json::Value::Object(map) => map.keys().map(String::as_str).collect(),
        _ => Vec::new(),
    };
    if let Some(resource) = resources
        .iter()
        .find(|path| !path.contains(['*', '?', '[']) && missing(path))
    {
        return Some(format!(
            "it is a Tauri app whose bundle takes {}, which is not in the repo (it comes with the maker's release)",
            shown(resource)
        ));
    }
    let front = json["build"]["frontendDist"]
        .as_str()
        .or_else(|| json["build"]["distDir"].as_str())?;
    (!front.contains("://") && missing(front)).then(|| {
        format!(
            "it is a Tauri app whose web front end ({}) is built with npm by `tauri build`, which the launcher does not run",
            shown(front)
        )
    })
}

pub(crate) fn build_needs_release(log: &[String]) -> bool {
    log.iter().any(|line| {
        line.contains("tauri build script failed")
            || (line.contains("resource path") && line.contains("doesn't exist"))
            || (line.contains("frontendDist") && line.contains("doesn't exist"))
    })
}

pub(crate) fn download(asset: &Asset, to: &Path, say: &dyn Fn(String)) -> Result<(), String> {
    download_watched(asset, to, say, &|_, _| {})
}

pub(crate) fn download_watched<'a>(
    asset: &Asset,
    to: &Path,
    say: &'a dyn Fn(String),
    watch: &dyn Fn(u64, Option<u64>),
) -> Result<(), String> {
    if !from_a_known_host(&asset.url) {
        return Err(format!("{} is not a download DVR knows", asset.url));
    }
    if asset.size > MAX_BYTES {
        return Err(format!(
            "{} is {} bytes, outside what the launcher downloads",
            asset.name, asset.size
        ));
    }
    let agent = crate::net::builder()
        .timeout_connect(Duration::from_secs(30))
        .timeout_read(Duration::from_secs(60))
        .build();
    let name = asset.name.clone();
    let open = move |url: &str| -> Result<Box<dyn Read + 'a>, String> {
        crate::steady::open(agent.clone(), url, &name, say)
            .map(|body| -> Box<dyn Read + 'a> { Box::new(body) })
            .map_err(|error| match *error {
                ureq::Error::Status(451, _) => TAKEN_DOWN.to_owned(),
                ureq::Error::Status(code, _) => {
                    format!("The server answered {code} for {name}")
                }
                other => format!("Could not download {name}: {other}"),
            })
    };
    let first = open(&asset.url)?;
    let size = (asset.size > 0).then_some(asset.size);
    let reader: Box<dyn Read + 'a> = match parts_from(asset) {
        Some(from) => Box::new(Parts {
            open,
            from,
            at: 1,
            left: asset.size,
            now: first,
        }),
        None => first,
    };
    let hex = save_watched(reader, &asset.name, size, MAX_BYTES, to, say, watch)?;
    if let Some(expected) = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
    {
        if !expected.eq_ignore_ascii_case(&hex) {
            let _ = std::fs::remove_file(to);
            return Err("The download does not match the release's SHA-256 checksum".into());
        }
    }
    Ok(())
}

fn parts_from(asset: &Asset) -> Option<String> {
    let from = asset.url.strip_suffix(".001")?;
    (!asset.name.ends_with(".001")).then(|| from.to_owned())
}

struct Parts<'a, F> {
    open: F,
    from: String,
    at: usize,
    left: u64,
    now: Box<dyn Read + 'a>,
}

impl<'a, F: FnMut(&str) -> Result<Box<dyn Read + 'a>, String>> Read for Parts<'a, F> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let read = self.now.read(buffer)?;
            self.left = self.left.saturating_sub(read as u64);
            if read > 0 || self.left == 0 || buffer.is_empty() {
                return Ok(read);
            }
            self.at += 1;
            let url = format!("{}.{:03}", self.from, self.at);
            self.now = (self.open)(&url).map_err(std::io::Error::other)?;
        }
    }
}

pub(crate) fn save_watched(
    reader: impl Read,
    name: &str,
    size: Option<u64>,
    max: u64,
    to: &Path,
    say: &dyn Fn(String),
    watch: &dyn Fn(u64, Option<u64>),
) -> Result<String, String> {
    let partial = to.with_extension("part");
    let result = (|| {
        let mut file = std::fs::File::create(&partial).map_err(|error| error.to_string())?;
        let mut reader = reader.take(size.unwrap_or(max) + 1);
        let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
        let mut buffer = vec![0u8; 1 << 20];
        let (mut got, mut told, mut watched) = (0u64, Instant::now(), Instant::now());
        watch(0, size);
        loop {
            let read = match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(read) => read,
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(format!("The download stopped at {got} bytes: {error}")),
            };
            got += read as u64;
            if got > max {
                return Err(format!("{name} is larger than the launcher downloads"));
            }
            digest.update(&buffer[..read]);
            file.write_all(&buffer[..read])
                .map_err(|error| error.to_string())?;
            if watched.elapsed() >= Duration::from_millis(500) {
                watched = Instant::now();
                watch(got, size);
            }
            if told.elapsed() > Duration::from_secs(2) {
                told = Instant::now();
                say(match size {
                    Some(size) => format!("Downloading {name}: {} of {} MB", got >> 20, size >> 20),
                    None => format!("Downloading {name}: {} MB", got >> 20),
                });
            }
        }
        watch(got, size.or(Some(got)));
        if let Some(size) = size.filter(|&size| got != size) {
            return Err(format!(
                "The download is {got} bytes, not the {size} the server gives"
            ));
        }
        let hex: String = digest
            .finish()
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        file.sync_all().map_err(|error| error.to_string())?;
        drop(file);
        std::fs::rename(&partial, to).map_err(|error| error.to_string())?;
        Ok(hex)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&partial);
    }
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Maker {
    Nsis,
    Inno,
}

pub(crate) fn setup_maker(bytes: &[u8]) -> Option<Maker> {
    let has = |needle: &[u8]| bytes.windows(needle.len()).any(|window| window == needle);
    if has(b"Nullsoft") {
        Some(Maker::Nsis)
    } else if has(b"Inno Setup") || has(b"JR.Inno.Setup") {
        Some(Maker::Inno)
    } else {
        None
    }
}

pub(crate) fn setup_maker_of(path: &Path) -> Option<Maker> {
    let mut start = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(4 * 1024 * 1024)
        .read_to_end(&mut start)
        .ok()?;
    setup_maker(&start)
}

pub(crate) fn setup_arguments(maker: Maker, folder: &Path) -> String {
    match maker {
        Maker::Nsis => format!("/S /D={}", folder.display()),
        Maker::Inno => format!(
            "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /CURRENTUSER /DIR=\"{}\"",
            folder.display()
        ),
    }
}

pub(crate) fn uninstaller(folder: &Path) -> Option<(PathBuf, String)> {
    let nsis = folder.join("uninstall.exe");
    if nsis.is_file() {
        return Some((nsis, format!("/S _?={}", folder.display())));
    }
    let inno = folder.join("unins000.exe");
    inno.is_file()
        .then(|| (inno, "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART".to_owned()))
}

pub(crate) fn installed_program(folder: &Path, asset: &str) -> Option<PathBuf> {
    let squash = |s: &str| -> String {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let product: String = words(asset)
        .into_iter()
        .take_while(|word| {
            !word.starts_with(|c: char| c.is_ascii_digit())
                && !WINDOWS_WORDS.contains(&word.as_str())
                && ![
                    "x64",
                    "x86",
                    "amd64",
                    "arm64",
                    "setup",
                    "installer",
                    "portable",
                ]
                .contains(&word.as_str())
        })
        .collect();
    let mut programs: Vec<(PathBuf, u64)> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let size = entry.metadata().ok().filter(|m| m.is_file())?.len();
            (name.ends_with(".exe") && !name.starts_with("uninstall") && !name.starts_with("unins"))
                .then(|| (PathBuf::from(entry.file_name()), size))
        })
        .collect();
    programs.sort();
    if let [(only, _)] = programs.as_slice() {
        return Some(only.clone());
    }
    let named: Vec<&(PathBuf, u64)> = programs
        .iter()
        .filter(|(path, _)| {
            let stem = squash(&path.file_stem().unwrap_or_default().to_string_lossy());
            !product.is_empty()
                && !stem.is_empty()
                && (stem.contains(&product) || product.contains(&stem))
        })
        .collect();
    let pool: Vec<&(PathBuf, u64)> = if named.is_empty() {
        programs.iter().collect()
    } else {
        named
    };
    pool.into_iter()
        .max_by_key(|(_, size)| *size)
        .map(|(path, _)| path.clone())
}

const NOT_THE_PROGRAM: &[&str] = &[
    "redist",
    "vcredist",
    "vc_redist",
    "directx",
    "dxsetup",
    "dxwebsetup",
    "dotnet",
    "ndp",
    "windowsdesktop",
    "webview2",
    "uninstall",
    "unins",
    "setup",
    "install",
    "installer",
];

pub(crate) fn prebuilt_program(repo: &Path, names: &[&str], os: Os) -> Option<PathBuf> {
    let squash = |s: &str| -> String {
        s.chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let names: Vec<String> = names
        .iter()
        .map(|name| squash(name))
        .filter(|name| !name.is_empty())
        .collect();
    let is_program = |path: &Path, is_dir: bool| {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_ascii_lowercase();
        let extension = name.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
        let fits = match os {
            Os::Windows => !is_dir && extension == "exe",
            Os::Linux => !is_dir && extension == "appimage",
            Os::Macos => is_dir && extension == "app",
        };
        let squashed = squash(&name);
        fits && !NOT_THE_PROGRAM
            .iter()
            .any(|word| squashed.contains(&squash(word)))
    };
    let mut found: Vec<(u8, u8, PathBuf)> = Vec::new();
    let mut folders: Vec<PathBuf> = Vec::new();
    let mut queue = vec![(repo.to_owned(), 0u8)];
    while let Some((dir, depth)) = queue.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
            if name.starts_with('.') {
                continue;
            }
            if is_program(&path, is_dir) {
                let stem = squash(&path.file_stem().unwrap_or_default().to_string_lossy());
                let named = if names.contains(&stem) {
                    0
                } else if !stem.is_empty()
                    && names
                        .iter()
                        .any(|n| stem.contains(n.as_str()) || n.contains(&stem))
                {
                    1
                } else {
                    2
                };
                if let Ok(relative) = path.strip_prefix(repo) {
                    found.push((named, depth, relative.to_owned()));
                }
            } else if is_dir
                && depth == 0
                && !NOT_THE_PROGRAM.iter().any(|word| name.contains(word))
            {
                folders.push(path);
            }
        }
        if depth == 0 {
            queue.extend(folders.drain(..).map(|folder| (folder, 1)));
        }
    }
    found.sort();
    match found.as_slice() {
        [] => None,
        [(_, _, only)] => Some(only.clone()),
        [(named, depth, first), (next_named, next_depth, _), ..] => {
            let clear = *named < 2 && (named, depth) != (next_named, next_depth);
            clear.then(|| first.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str) -> Asset {
        Asset {
            name: name.into(),
            url: format!("https://github.com/o/r/releases/download/v1/{name}"),
            size: 1,
            digest: None,
        }
    }

    fn assets(names: &[&str]) -> Vec<Asset> {
        names.iter().map(|name| asset(name)).collect()
    }

    const WIN11: Pc = Pc {
        os: Os::Windows,
        arm: false,
        windows10: false,
    };
    const WIN10: Pc = Pc {
        os: Os::Windows,
        arm: false,
        windows10: true,
    };
    const MAC: Pc = Pc {
        os: Os::Macos,
        arm: true,
        windows10: false,
    };
    const LINUX: Pc = Pc {
        os: Os::Linux,
        arm: false,
        windows10: false,
    };

    fn chosen(list: &[Asset], pc: &Pc) -> Option<(String, Kind)> {
        choose(list, pc).map(|(asset, kind)| (asset.name.clone(), kind))
    }

    #[test]
    fn tequila_and_whiskey_ready_builds_are_found() {
        assert_eq!(
            chosen(&assets(&["SHA256SUMS.txt", "tequila-win64.zip"]), &WIN11),
            Some(("tequila-win64.zip".into(), Kind::Zip))
        );
        assert_eq!(
            chosen(&assets(&["Whiskey-v0.4.2-windows.zip"]), &WIN11),
            Some(("Whiskey-v0.4.2-windows.zip".into(), Kind::Zip))
        );
    }

    #[test]
    fn larps_linux_zip_is_found_in_the_pre_release_beside_its_windows_release() {
        let entry = |tag: &str, pre: bool, files: &[&str]| {
            let files: Vec<String> = files
                .iter()
                .map(|name| {
                    format!(
                        r#"{{"name":"{name}","browser_download_url":"https://github.com/larpcity/larp/releases/download/{tag}/{name}","size":1}}"#
                    )
                })
                .collect();
            format!(
                r#"{{"tag_name":"{tag}","draft":false,"prerelease":{pre},"assets":[{}]}}"#,
                files.join(",")
            )
        };
        let list = format!(
            "[{},{},{},{},{},{}]",
            entry("v1.2.5-rc.1", true, &["larp-v1.2.5-rc.1-windows-FULL.zip"]),
            entry(
                "v1.2.4",
                false,
                &[
                    "larp-v1.2.4-windows-FULL.zip",
                    "larp-v1.2.4-windows-UPDATE.zip"
                ]
            ),
            entry(
                "v1.2.4-linux",
                true,
                &[
                    "larp-v1.2.4-linux-linux-FULL.zip",
                    "larp-v1.2.4-linux-linux-UPDATE.zip"
                ]
            ),
            entry(
                "v1.2.4-amd",
                true,
                &["larp-v1.2.4-amd-windows-amd-FULL.zip"]
            ),
            entry("v1.2.3", false, &["larp-v1.2.3-windows-FULL.zip"]),
            entry(
                "v1.2.3-linux.1",
                true,
                &["larp-v1.2.3-linux.1-linux-FULL.zip"]
            ),
        );
        let found = parse_companion(list.as_bytes(), "v1.2.4", &LINUX)
            .unwrap()
            .unwrap();
        assert_eq!(found.tag, "v1.2.4-linux");
        assert_eq!(
            chosen(&found.assets, &LINUX),
            Some(("larp-v1.2.4-linux-linux-FULL.zip".into(), Kind::Zip))
        );
        let found = parse_companion(list.as_bytes(), "v1.2.3", &LINUX)
            .unwrap()
            .unwrap();
        assert_eq!(found.tag, "v1.2.3-linux.1");
        assert!(parse_companion(list.as_bytes(), "v1.2.5", &LINUX)
            .unwrap()
            .is_none());
        assert!(parse_companion(list.as_bytes(), "v1.2.4", &MAC)
            .unwrap()
            .is_none());
    }

    #[test]
    fn mandys_zip_is_taken_and_never_its_own_launcher() {
        let list = assets(&["Mandy.exe", "SHA256SUMS.txt", "mandy-win64.zip"]);
        assert_eq!(
            chosen(&list, &WIN11),
            Some(("mandy-win64.zip".into(), Kind::Zip))
        );
    }

    #[test]
    fn furrvi_takes_the_plain_setup_and_windows_10_its_own() {
        let furrvi = assets(&[
            "FurrVI-Win10_1.0.14_x64-setup.exe",
            "FurrVI_1.0.14_x64-setup.exe",
            "high-end-pc.json",
            "low-end-pc.json",
            "mid-tier-pc.json",
        ]);
        assert_eq!(
            chosen(&furrvi, &WIN11),
            Some(("FurrVI_1.0.14_x64-setup.exe".into(), Kind::Setup))
        );
        assert_eq!(
            chosen(&furrvi, &WIN10),
            Some(("FurrVI-Win10_1.0.14_x64-setup.exe".into(), Kind::Setup))
        );
        assert_eq!(chosen(&furrvi, &MAC), None);
        assert_eq!(chosen(&furrvi, &LINUX), None);
        let only10 = assets(&["FurrVI-Win10_1.0.14_x64-setup.exe"]);
        assert!(chosen(&only10, &WIN11).is_some());
    }

    #[test]
    fn a_portable_build_wins_over_a_setup_and_extras_lose_to_both() {
        let list = assets(&[
            "app_1.2_x64-setup.exe",
            "app_1.2_x64_en-US.msi",
            "app-windows-x64.zip",
            "Source code.zip",
        ]);
        assert_eq!(
            chosen(&list, &WIN11),
            Some(("app-windows-x64.zip".into(), Kind::Zip))
        );
        let extras = assets(&[
            "presets.zip",
            "app_1.2_x64_en-US.msi",
            "app_1.2_x64-setup.exe",
        ]);
        assert_eq!(
            chosen(&extras, &WIN11),
            Some(("app_1.2_x64-setup.exe".into(), Kind::Setup))
        );
        let msi = assets(&["presets.zip", "app_1.2_x64_en-US.msi"]);
        assert_eq!(chosen(&msi, &WIN11).map(|c| c.1), Some(Kind::Msi));
    }

    #[test]
    fn the_processor_and_system_must_fit() {
        let list = assets(&[
            "app-windows-arm64.zip",
            "app-linux-x86_64.zip",
            "app-macos-universal.zip",
            "app-x86_64-pc-windows-msvc.zip",
            "app.sha256",
        ]);
        assert_eq!(
            chosen(&list, &WIN11).unwrap().0,
            "app-x86_64-pc-windows-msvc.zip"
        );
        assert_eq!(chosen(&list, &MAC).unwrap().0, "app-macos-universal.zip");
        assert_eq!(chosen(&list, &LINUX).unwrap().0, "app-linux-x86_64.zip");
        let linux = assets(&["App-1.0-x86_64.AppImage", "app_1.0_amd64.deb"]);
        assert_eq!(
            chosen(&linux, &LINUX),
            Some(("App-1.0-x86_64.AppImage".into(), Kind::Program))
        );
        let arm_only = assets(&["app-windows-arm64.zip"]);
        assert_eq!(chosen(&arm_only, &WIN11), None);
    }

    #[test]
    fn list_ids_and_github_links_name_the_repo() {
        assert_eq!(
            github_repo("furrVIco/furrVI-launcher").as_deref(),
            Some("furrVIco/furrVI-launcher")
        );
        assert_eq!(
            github_repo("https://github.com/o/r.git").as_deref(),
            Some("o/r")
        );
        assert_eq!(github_repo("https://codeberg.org/o/r"), None);
        assert_eq!(github_repo("https://github.com/o/r.git#folder"), None);
        assert_eq!(github_repo("archive://00ff"), None);
        assert_eq!(github_repo("o/../x"), None);
    }

    #[test]
    fn github_s_answer_gives_the_tag_and_its_downloads() {
        let body = br#"{"tag_name":"v1.0.14","assets":[
            {"name":"FurrVI_1.0.14_x64-setup.exe","size":17362499,"digest":"sha256:ab",
             "browser_download_url":"https://github.com/furrVIco/furrVI-launcher/releases/download/v1.0.14/FurrVI_1.0.14_x64-setup.exe"},
            {"name":"evil.exe","size":1,"browser_download_url":"https://example.com/evil.exe"},
            {"name":"..","size":1,"browser_download_url":"https://github.com/o/r/releases/download/v1/.."}
        ]}"#;
        let release = parse(body).unwrap();
        assert_eq!(release.tag, "v1.0.14");
        assert_eq!(release.assets.len(), 1);
        assert_eq!(release.assets[0].size, 17362499);
        assert_eq!(release.assets[0].digest.as_deref(), Some("sha256:ab"));
    }

    #[test]
    fn github_s_release_page_gives_the_downloads_while_the_api_is_limited() {
        let digest = "5ad48935537c2363603096dfeac63eb1190d7d8998aa559de5a0ecee452485fe";
        let html = format!(
            r#"<ul>
        <li data-view-component="true" class="Box-row d-flex">
          <a href="/furrVIco/furrVI-launcher/releases/download/v1.0.20/FurrVI-Win10_1.0.20_x64-setup.exe" rel="nofollow" data-turbo="false" class="wb-break-all">
    <span data-view-component="true" class="Truncate-text">sha256:{digest}</span>
</div></li>
        <li data-view-component="true" class="Box-row d-flex">
          <a href="/furrVIco/furrVI-launcher/releases/download/v1.0.20/FurrVI_1.0.20_x64-setup.exe" rel="nofollow">
</div></li>
        <li data-view-component="true" class="Box-row d-flex">
          <a href="/furrVIco/furrVI-launcher/archive/refs/tags/v1.0.20.zip" rel="nofollow">Source code</a>
</div></li>
        <li><a href="//example.com/releases/download/v1/evil.exe">x</a></li>
        <li><a href="/o/r/releases/download/v1/..">x</a></li>
</ul>"#
        );
        let assets = assets_of_page(&html);
        let names: Vec<&str> = assets.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "FurrVI-Win10_1.0.20_x64-setup.exe",
                "FurrVI_1.0.20_x64-setup.exe"
            ]
        );
        assert_eq!(
            assets[0].url,
            "https://github.com/furrVIco/furrVI-launcher/releases/download/v1.0.20/FurrVI-Win10_1.0.20_x64-setup.exe"
        );
        assert_eq!(assets[0].digest, Some(format!("sha256:{digest}")));
        assert_eq!(assets[1].digest, None);
        assert_eq!(assets[0].size, 0);
        let pc = Pc {
            os: Os::Windows,
            arm: false,
            windows10: false,
        };
        let (chosen, kind) = choose(&assets, &pc).unwrap();
        assert_eq!(
            (chosen.name.as_str(), kind),
            ("FurrVI_1.0.20_x64-setup.exe", Kind::Setup)
        );
    }

    #[test]
    fn the_latest_redirect_names_the_tag_or_no_release() {
        let at = "https://github.com/furrVIco/furrVI-launcher/releases/tag/v1.0.20";
        assert_eq!(tag_of_location(at), Some("v1.0.20"));
        assert_eq!(
            tag_of_location("https://github.com/o/r/releases/tag/v1%2Bx?x=1"),
            Some("v1%2Bx")
        );
        assert_eq!(percent_decode("v1%2Bx"), "v1+x");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(
            tag_of_location("https://github.com/octocat/Hello-World/releases"),
            None
        );
    }

    #[test]
    fn github_s_release_list_page_names_the_newest_release() {
        let html = r#"<div><a href="/jadeowaowa/scarlett-layer/releases/tag/v0.69.0-pre" class="Link--primary">v0.69.0-pre</a>
<a href="/jadeowaowa/scarlett-layer/releases/tag/v0.69.0-pre">again</a>
<a href="/jadeowaowa/scarlett-layer/releases/tag/v1.0.0-scarlett-layer">older</a></div>"#;
        assert_eq!(newest_tag_of_page(html), Some("v0.69.0-pre"));
        assert_eq!(
            newest_tag_of_page("<p>There aren't any releases here</p>"),
            None
        );
    }

    #[test]
    fn a_repo_with_only_pre_releases_installs_the_newest_that_is_not_a_draft() {
        let body = br#"[
            {"tag_name":"v0.70.0-draft","draft":true,"prerelease":true,"assets":[]},
            {"tag_name":"v0.69.0-pre","draft":false,"prerelease":true,"assets":[
                {"name":"scarlett-layer-v0.69.0-pre-win64.zip","size":2687044,
                 "browser_download_url":"https://github.com/o/r/releases/download/v0.69.0-pre/scarlett-layer-v0.69.0-pre-win64.zip"}]},
            {"tag_name":"v1.0.0-scarlett-layer","draft":false,"prerelease":true,"assets":[]}
        ]"#;
        let list = parse_list(body).unwrap();
        assert_eq!(list.len(), 2);
        let release = release_of(&list, "v0.69.0-pre").unwrap();
        assert_eq!(release.assets.len(), 1);
        assert_eq!(offered_to(&list, None), (Some("v0.69.0-pre"), None));
        assert_eq!(
            offered_to(&list, Some("v0.68.0-pre")).0,
            Some("v0.69.0-pre")
        );
        assert_eq!(parse_list(b"[]").unwrap(), []);
        assert!(parse_list(b"{}").is_err());
    }

    const PC: Pc = Pc {
        os: Os::Windows,
        arm: false,
        windows10: false,
    };

    fn offered_to<'a>(
        list: &'a [Listed],
        built: Option<&'a str>,
    ) -> (Option<&'a str>, Option<&'a str>) {
        let got = offer(list, &PC, built);
        let known = |tag: Option<String>| {
            let tag = tag?;
            list.iter()
                .map(|listed| listed.release.tag.as_str())
                .chain(built)
                .find(|known| *known == tag)
        };
        (known(got.tag), known(got.test))
    }

    fn line(tag: &str, pre: bool, at: &str, files: &[&str]) -> Listed {
        Listed {
            release: Release {
                tag: tag.into(),
                assets: files
                    .iter()
                    .map(|name| Asset {
                        name: (*name).into(),
                        url: String::new(),
                        size: 0,
                        digest: None,
                    })
                    .collect(),
            },
            pre,
            at: at.into(),
        }
    }

    #[test]
    fn a_test_release_is_offered_apart_and_never_as_a_step_back() {
        let zip = &["SHA256SUMS.txt", "vodka-win64.zip"][..];
        let mut list = vec![
            line("v0.9.0-rc.4", true, "2026-12-21T09:47:21Z", zip),
            line("v0.9.0-rc.3", true, "2026-12-21T07:46:05Z", zip),
            line("v0.8.1", false, "2026-12-19T05:31:10Z", zip),
            line("v0.8.0", false, "2026-12-19T04:17:15Z", zip),
        ];
        let rc = Some("v0.9.0-rc.4");
        assert_eq!(offered_to(&list, None), (Some("v0.8.1"), rc));
        assert_eq!(offered_to(&list, Some("v0.8.1")), (Some("v0.8.1"), rc));
        assert_eq!(offered_to(&list, Some("v0.8.0")), (Some("v0.8.1"), rc));
        assert_eq!(offered_to(&list, Some("v0.9.0-rc.3")), (rc, None));
        assert_eq!(offered_to(&list, rc), (rc, None));
        assert_eq!(offered_to(&list, Some("v0.9.0-rc.1")), (rc, None));
        list.insert(0, line("v0.9.0", false, "2026-12-23T01:00:00Z", zip));
        assert_eq!(offered_to(&list, rc), (Some("v0.9.0"), None));
        assert_eq!(offered_to(&list, Some("v0.8.1")), (Some("v0.9.0"), None));
        list.insert(0, line("v0.8.2", false, "2026-12-24T01:00:00Z", zip));
        assert_eq!(offered_to(&list, Some("v0.9.0")), (Some("v0.9.0"), None));
    }

    #[test]
    fn a_project_that_also_releases_its_launcher_still_offers_the_port() {
        let port = &["LinkoArts-build.zip"][..];
        let own = &["LICENSE", "licenses.zip", "LinkoArts-Launcher.exe"][..];
        let list = [
            line("v0.50.0", true, "2026-12-21T20:13:09Z", port),
            line("v0.49.11", true, "2026-12-21T18:32:11Z", port),
            line("launcher-v0.8.45", false, "2026-12-21T22:28:25Z", own),
        ];
        assert_eq!(offered_to(&list, None), (Some("v0.50.0"), None));
        assert_eq!(offered_to(&list, Some("v0.49.11")).0, Some("v0.50.0"));
        assert_eq!(
            offered_to(&list, Some("launcher-v0.8.44")).0,
            Some("v0.50.0")
        );
    }

    #[test]
    fn a_tool_beside_the_port_is_never_taken_for_it() {
        let taken = |repo: &str, names: &[&str]| {
            let assets: Vec<Asset> = names
                .iter()
                .map(|name| Asset {
                    name: (*name).into(),
                    url: format!("https://github.com/{repo}/releases/download/v1/{name}"),
                    size: 0,
                    digest: None,
                })
                .collect();
            choose(&assets, &PC).map(|(asset, _)| asset.name.clone())
        };
        assert_eq!(
            taken(
                "skuza-oss/vodka",
                &[
                    "SHA256SUMS.txt",
                    "virage-v0.7.3.post1-source.zip",
                    "virage-v0.7.3.post1-win-x64.zip",
                    "VODKA-Setup.exe",
                    "vodka-win64.zip",
                ]
            )
            .as_deref(),
            Some("vodka-win64.zip")
        );
        assert_eq!(
            taken(
                "VGLALALA/vodka-rdna",
                &[
                    "SHA256SUMS.txt",
                    "vodka-nr-win64.zip",
                    "vodka-rdna-win64.zip"
                ]
            )
            .as_deref(),
            Some("vodka-rdna-win64.zip")
        );
    }

    #[test]
    #[ignore = "reads the release lists saved in DVR_RELEASE_LISTS"]
    fn compare_choices_on_saved_lists() {
        let folder = std::env::var("DVR_RELEASE_LISTS").unwrap();
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let Ok(list) = parse_list(&std::fs::read(&path).unwrap()) else {
                continue;
            };
            for one in list.iter().take(8) {
                let assets = &one.release.assets;
                let bare: Vec<Asset> = assets
                    .iter()
                    .cloned()
                    .map(|a| Asset {
                        url: String::new(),
                        ..a
                    })
                    .collect();
                let new = choose(assets, &PC).map(|(a, _)| a.name.clone());
                let old = choose(&bare, &PC).map(|(a, _)| a.name.clone());
                if new != old {
                    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                    println!("{name} {}: {old:?} -> {new:?}", one.release.tag);
                }
            }
        }
    }

    #[test]
    fn a_release_without_a_file_for_this_pc_is_not_offered() {
        let list = [
            line(
                "v1.1.0",
                false,
                "2026-12-21T00:00:00Z",
                &["port-linux-x86_64.tar.gz"],
            ),
            line("v1.0.0", false, "2026-12-20T00:00:00Z", &["port-win64.zip"]),
        ];
        assert_eq!(offered_to(&list, Some("v1.0.0")).0, Some("v1.0.0"));
        let none = [line("v2", false, "2026-12-21T00:00:00Z", &[])];
        assert_eq!(offered_to(&none, None).0, Some("v2"));
        assert_eq!(offered_to(&[], None), (None, None));
    }

    #[test]
    fn a_project_that_changed_how_it_numbers_goes_by_date() {
        let zip = &["port-win64.zip"][..];
        let list = [
            line("v1.0.0", false, "2026-12-21T00:00:00Z", zip),
            line("v2026.12.16", false, "2026-12-16T00:00:00Z", zip),
        ];
        assert_eq!(offered_to(&list, Some("v2026.12.16")).0, Some("v1.0.0"));
        assert_eq!(offered_to(&list, Some("nightly")).0, Some("v1.0.0"));
    }

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("vilauncher-release-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_repo_without_rust_or_a_tauri_app_missing_its_files_is_not_built() {
        let none = temp("none");
        std::fs::write(none.join("README.md"), "ready-made programs").unwrap();
        assert!(unbuildable(&none).unwrap().contains("no Rust source"));

        let furrvi = temp("furrvi");
        let app = furrvi.join("src-tauri");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::create_dir_all(furrvi.join("resources")).unwrap();
        std::fs::write(app.join("Cargo.toml"), "[package]").unwrap();
        std::fs::write(furrvi.join("resources/manifest.json"), "{}").unwrap();
        let config = r#"{"build":{"frontendDist":"../dist"},"bundle":{"resources":{
            "../resources/manifest.json":"manifest.json",
            "..\\..\\dist\\README.txt":"furrvi/README.txt"}}}"#;
        std::fs::write(app.join("tauri.conf.json"), config).unwrap();
        let why = unbuildable(&furrvi).unwrap();
        assert!(why.contains("../../dist/README.txt"), "{why}");

        let config =
            r#"{"build":{"frontendDist":"../dist"},"bundle":{"resources":["../resources/*"]}}"#;
        std::fs::write(app.join("tauri.conf.json"), config).unwrap();
        assert!(unbuildable(&furrvi).unwrap().contains("../dist"));
        std::fs::create_dir_all(furrvi.join("dist")).unwrap();
        assert_eq!(unbuildable(&furrvi), None);

        let plain = temp("plain");
        std::fs::write(plain.join("Cargo.toml"), "[workspace]").unwrap();
        assert_eq!(unbuildable(&plain), None);
        for dir in [none, furrvi, plain] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn tauri_s_missing_resource_in_a_build_log_calls_for_the_release() {
        let log = vec![
            "  thread 'main' (35560) panicked at build.rs:7:92:".to_string(),
            "  tauri build script failed: resource path `..\\..\\dist\\README.txt` doesn't exist"
                .to_string(),
        ];
        assert!(build_needs_release(&log));
        assert!(!build_needs_release(&[
            "error[E0425]: cannot find value".to_string()
        ]));
    }

    #[test]
    fn the_setup_s_maker_and_its_program_are_found() {
        assert_eq!(
            setup_maker(b"MZ....<assemblyIdentity name=\"Nullsoft.NSIS.exehead\""),
            Some(Maker::Nsis)
        );
        assert_eq!(setup_maker(b"MZ....JR.Inno.Setup"), Some(Maker::Inno));
        assert_eq!(setup_maker(b"MZ...."), None);
        let folder = PathBuf::from(r"C:\Games\DVR Launcher\target\x\from-release\app");
        assert_eq!(
            setup_arguments(Maker::Nsis, &folder),
            format!("/S /D={}", folder.display())
        );

        let installed = temp("installed");
        std::fs::write(installed.join("uninstall.exe"), b"MZ").unwrap();
        std::fs::write(installed.join("FurrVI.exe"), b"MZ").unwrap();
        assert_eq!(
            installed_program(&installed, "FurrVI_1.0.14_x64-setup.exe"),
            Some(PathBuf::from("FurrVI.exe"))
        );
        std::fs::write(installed.join("helper.exe"), b"MZ-larger").unwrap();
        assert_eq!(
            installed_program(&installed, "FurrVI-Win10_1.0.14_x64-setup.exe"),
            Some(PathBuf::from("FurrVI.exe"))
        );
        assert!(uninstaller(&installed).is_some());
        let _ = std::fs::remove_dir_all(installed);
    }

    #[test]
    fn a_repo_s_own_program_is_found_by_its_name() {
        let repo = temp("prebuilt");
        for file in [
            "RAZDA4A XEN Launcher.exe",
            "RAZDA4A_XEN.exe",
            "VC_redist.x64.exe",
            "unins000.exe",
            "README.md",
        ] {
            std::fs::write(repo.join(file), b"MZ").unwrap();
        }
        std::fs::create_dir_all(repo.join("redist")).unwrap();
        std::fs::write(repo.join("redist/dxwebsetup.exe"), b"MZ").unwrap();
        let names = ["RAZDA4A-XEN", "RAZDA4A XEN"];
        assert_eq!(
            prebuilt_program(&repo, &names, Os::Windows),
            Some(PathBuf::from("RAZDA4A_XEN.exe"))
        );
        assert_eq!(prebuilt_program(&repo, &names, Os::Linux), None);
        assert_eq!(prebuilt_program(&repo, &names, Os::Macos), None);
        assert_eq!(prebuilt_program(&repo, &["Other"], Os::Windows), None);
        let lone = temp("prebuilt-lone");
        std::fs::create_dir_all(lone.join("bin")).unwrap();
        std::fs::write(lone.join("bin/game.exe"), b"MZ").unwrap();
        std::fs::write(lone.join("bin/vcredist_x64.exe"), b"MZ").unwrap();
        assert_eq!(
            prebuilt_program(&lone, &["Other"], Os::Windows),
            Some(PathBuf::from("bin").join("game.exe"))
        );
        let empty = temp("prebuilt-empty");
        assert_eq!(prebuilt_program(&empty, &names, Os::Windows), None);
        for dir in [repo, lone, empty] {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn a_record_round_trips() {
        let dir = temp("record");
        let record = Record {
            tag: "v1.0.14".into(),
            asset: "FurrVI_1.0.14_x64-setup.exe".into(),
            kind: Kind::Setup,
            source: None,
        };
        write(&dir, &record).unwrap();
        assert_eq!(read(&dir), Some(record));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn each_card_gets_its_own_build_and_an_update_takes_the_patch() {
        let assets: Vec<Asset> = [
            "larp-v1.3.1-amd-windows-amd-FULL.zip",
            "larp-v1.3.1-amd-windows-amd-UPDATE.zip",
            "larp-v1.3.1-arc-windows-arc-FULL.zip",
            "larp-v1.3.1-arc-windows-arc-UPDATE.zip",
            "larp-v1.3.1-linux-linux-FULL.zip",
            "larp-v1.3.1-windows-FULL.zip",
            "larp-v1.3.1-windows-UPDATE.zip",
            "SHA256SUMS.txt",
        ]
        .iter()
        .map(|name| Asset {
            name: (*name).into(),
            url: String::new(),
            size: 1,
            digest: None,
        })
        .collect();
        let pc = Pc {
            os: Os::Windows,
            arm: false,
            windows10: false,
        };
        let pick = |card, patch| choose_for(&assets, &pc, card, patch).map(|(a, _)| a.name.clone());
        assert_eq!(
            pick(1, false).as_deref(),
            Some("larp-v1.3.1-windows-FULL.zip")
        );
        assert_eq!(
            pick(1, true).as_deref(),
            Some("larp-v1.3.1-windows-UPDATE.zip")
        );
        assert_eq!(
            pick(2, false).as_deref(),
            Some("larp-v1.3.1-amd-windows-amd-FULL.zip")
        );
        assert_eq!(
            pick(2, true).as_deref(),
            Some("larp-v1.3.1-amd-windows-amd-UPDATE.zip")
        );
        assert_eq!(
            pick(3, true).as_deref(),
            Some("larp-v1.3.1-arc-windows-arc-UPDATE.zip")
        );
        assert_eq!(
            pick(0, false).as_deref(),
            Some("larp-v1.3.1-windows-FULL.zip")
        );
    }

    #[test]
    fn a_tag_newer_than_the_finished_one_is_a_test_version_without_the_api() {
        let tags: Vec<(String, String)> = [
            ("nightly-eb7e42", "2026-12-20"),
            ("v1.7.0", "2026-12-19"),
            ("v1.6.0", "2026-12-10"),
            ("v1.5.0-rc.1", "2026-12-02"),
            ("v1.5.0", "2026-12-01"),
        ]
        .iter()
        .map(|(tag, at)| ((*tag).to_owned(), (*at).to_owned()))
        .collect();
        let read = |finished: Option<&str>| -> Vec<(String, bool)> {
            web_tags(&tags, finished)
                .into_iter()
                .map(|(tag, _, pre)| (tag, pre))
                .collect()
        };
        let named = |list: &[(&str, bool)]| -> Vec<(String, bool)> {
            list.iter()
                .map(|(tag, pre)| ((*tag).to_owned(), *pre))
                .collect()
        };
        assert_eq!(
            read(Some("v1.6.0")),
            named(&[
                ("nightly-eb7e42", true),
                ("v1.7.0", true),
                ("v1.5.0-rc.1", true),
                ("v1.5.0", false),
            ])
        );
        assert!(read(Some("v0.9")).iter().all(|(_, pre)| *pre));
        assert!(read(None).iter().all(|(_, pre)| *pre));
    }

    #[test]
    fn vodka_is_read_from_its_own_home_and_others_stay_on_github() {
        assert_eq!(
            home("Skuza-OSS/vodka").as_deref(),
            Some("https://git.gtahub.st/github/git.vodka.build--skuza--vodka")
        );
        assert_eq!(home("skuza-oss/vodka-runtimes"), None);
        assert_eq!(
            releases_url("skuza-oss/vodka", 20),
            "https://git.gtahub.st/api/v1/repos/github/git.vodka.build--skuza--vodka/releases?limit=20"
        );
        assert_eq!(
            release_url("skuza-oss/vodka", "v0.9.2"),
            "https://git.gtahub.st/api/v1/repos/github/git.vodka.build--skuza--vodka/releases/tags/v0.9.2"
        );
        assert_eq!(
            releases_url("recompdev/tequila", 20),
            "https://api.github.com/repos/recompdev/tequila/releases?per_page=20"
        );
        let link = |path: &str| from_a_known_host(&format!("https://git.gtahub.st/{path}"));
        assert!(link("skuza/vodka/releases/download/v0.9.2/vodka-win64.zip"));
        assert!(!link("skuza/vodka/raw/branch/main/a.zip"));
        assert!(!from_a_known_host(
            "https://git.gtahub.st.example.org/skuza/vodka/releases/download/v1/a.zip"
        ));
        let hex = "8661734d7297ecf32f295c882f81f193d0ed5b208aa2a840608133d46a92fb3c";
        let sums = format!(
            "{hex}  vodka-win64.zip\n{}  VODKA-Setup.exe\n",
            "4".repeat(64)
        );
        assert_eq!(
            digest_in(&sums, "vodka-win64.zip"),
            Some(format!("sha256:{hex}"))
        );
        assert_eq!(digest_in(&sums, "win64.zip"), None);
    }

    fn row(tag: &str, at: &str, file: Option<&str>) -> serde_json::Value {
        let assets: Vec<serde_json::Value> = file
            .map(|from| {
                serde_json::json!({
                    "name": "port-win64.zip",
                    "browser_download_url":
                        format!("https://git.gtahub.st/{from}/releases/download/{tag}/port-win64.zip"),
                })
            })
            .into_iter()
            .collect();
        serde_json::json!({ "tag_name": tag, "published_at": at, "assets": assets })
    }

    #[test]
    fn releases_kept_in_two_places_become_one_list() {
        let list = joined(vec![
            vec![
                row("v3", "2026-12-23", Some("a/new")),
                row("v2", "1970-01-01", None),
                row("v1", "1970-01-01", Some("a/new")),
            ],
            vec![
                row("v2", "2026-12-21", Some("a/old")),
                row("v1", "2026-12-09", Some("a/old")),
                row("v1.5", "2026-12-10", Some("a/old")),
                row("v3", "2026-12-20", None),
            ],
        ]);
        let shown: Vec<(&str, &str, bool)> = list
            .iter()
            .map(|row| {
                let url = row["assets"][0]["browser_download_url"].as_str().unwrap();
                (
                    row["tag_name"].as_str().unwrap(),
                    row["published_at"].as_str().unwrap(),
                    url.contains("/a/new/"),
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("v3", "2026-12-23", true),
                ("v2", "2026-12-21", false),
                ("v1.5", "2026-12-10", false),
                ("v1", "2026-12-09", true),
            ]
        );
    }

    #[test]
    fn a_port_whose_home_is_gone_is_read_from_its_kept_copy() {
        let tags = |rows: Rows| -> Vec<String> {
            rows.iter()
                .map(|row| row["tag_name"].as_str().unwrap().to_owned())
                .collect()
        };
        let copy = "github/git.larpcity.xyz--larpcity--larp";
        let from = |home: Option<Rows>| {
            from_every_home("larpcity/larp", |at| match at.path.as_str() {
                "larpcity/larp" => home.clone().ok_or(404),
                path if path == copy => Ok(vec![row("v2", "2026-12-20", Some(copy))]),
                _ => Err(410),
            })
        };
        assert_eq!(tags(from(None).unwrap()), ["v2"]);
        assert_eq!(tags(from(Some(Vec::new())).unwrap()), ["v2"]);
        let whole = vec![row("v3", "2026-12-22", Some("larpcity/larp"))];
        assert_eq!(tags(from(Some(whole)).unwrap()), ["v3"]);
        assert_eq!(
            from_every_home("larpcity/larp", |at| Err::<Rows, u16>(
                if at.path == "larpcity/larp" { 404 } else { 410 }
            )),
            Err(404)
        );
    }

    #[test]
    #[ignore = "reads the network"]
    fn every_moved_port_has_a_kept_copy_with_a_windows_build() {
        for repo in [
            "larpcity/larp",
            "iceboerg00/larp-amd",
            "ByBogdy/victory-bogdy",
            "ProjectLeonida/mandy",
        ] {
            let rows = from_every_home(repo, |home| {
                if !home.path.starts_with("github/") && home.host != "github.com" {
                    return Err("gone".to_owned());
                }
                let body = crate::github::get(&home.api("releases?limit=20"), 4 * 1024 * 1024)
                    .map_err(|error| format!("{error:?}"))?;
                serde_json::from_slice(&body).map_err(|error| error.to_string())
            })
            .unwrap();
            let offer = offer(&listed_of(&rows), &WIN11, None);
            println!("{repo}: {} releases, {offer:?}", rows.len());
            assert!(offer.tag.is_some(), "{repo}");
        }
    }

    #[test]
    fn a_split_zip_is_one_download_and_its_parts_are_read_in_order() {
        let file = |name: &str, size: u64| {
            serde_json::json!({
                "name": name,
                "size": size,
                "browser_download_url":
                    format!("https://git.victorybogdy.com/b/victory-bogdy/releases/download/v3/{name}"),
            })
        };
        let zip = "victory-bogdy-v3-windows-x64.zip";
        let body = |parts: &[usize]| {
            let mut assets = vec![file("SHA256SUMS.txt", 9), file("victory-amd.exe", 7)];
            assets.extend(parts.iter().map(|n| file(&format!("{zip}.{n:03}"), 4)));
            serde_json::to_vec(&serde_json::json!({ "tag_name": "v3", "assets": assets })).unwrap()
        };
        let release = parse(&body(&[2, 1, 3])).unwrap();
        let joined = release.assets.last().unwrap();
        assert_eq!((joined.name.as_str(), joined.size), (zip, 12));
        assert!(joined.url.ends_with("windows-x64.zip.001"));
        for card in [0, 1, 2, 3] {
            let (asset, kind) = choose_for(&release.assets, &WIN11, card, false).unwrap();
            assert_eq!((asset.name.as_str(), kind), (zip, Kind::Zip), "card {card}");
        }
        assert_eq!(parse(&body(&[1, 3])).unwrap().assets.len(), 2);
        let mut opened = Vec::new();
        let mut parts = Parts {
            open: |url: &str| -> Result<Box<dyn Read>, String> {
                opened.push(url.to_owned());
                Ok(Box::new(std::io::Cursor::new(url.as_bytes()[..3].to_vec())))
            },
            from: parts_from(joined).unwrap(),
            at: 1,
            left: 9,
            now: Box::new(std::io::Cursor::new(b"one".to_vec())),
        };
        let mut text = String::new();
        parts.read_to_string(&mut text).unwrap();
        drop(parts);
        assert_eq!(text, "onehtthtt");
        assert_eq!(opened.len(), 2);
        assert!(opened[0].ends_with(".zip.002") && opened[1].ends_with(".zip.003"));
        assert_eq!(parts_from(&release.assets[1]), None);
    }

    #[test]
    fn the_same_file_elsewhere_has_its_name_size_and_checksum() {
        let asset = |url: &str, size, digest: Option<&str>| Asset {
            name: "mandy-win64.zip".into(),
            url: url.into(),
            size,
            digest: digest.map(str::to_owned),
        };
        let wanted = asset("https://a.example/1", 10, Some("sha256:AA"));
        let others = [
            asset("https://a.example/1", 10, None),
            asset("https://b.example/1", 11, None),
            asset("https://c.example/1", 10, Some("sha256:bb")),
            asset("https://d.example/1", 10, Some("sha256:aa")),
        ];
        assert_eq!(
            same_asset(&wanted, &others).map(|a| a.url.as_str()),
            Some("https://d.example/1")
        );
        assert!(same_asset(&wanted, &others[..3]).is_none());
        let copy = asset("https://github.com/e/e/releases/download/v1/1", 0, None);
        let taken = stand_in(&wanted, same_asset(&wanted, &[copy]).unwrap());
        assert_eq!((taken.size, taken.digest), (10, wanted.digest));
        assert!(taken.url.starts_with("https://github.com/e/"));
    }

    #[test]
    #[ignore = "reads the network"]
    fn a_real_release_takes_its_checksum_from_its_own_list() {
        crate::homes::refresh();
        let pc = Pc::this(None);
        for repo in ["ProjectLeonida/mandy", "larpcity/larp", "skuza-oss/vodka"] {
            let found = latest(repo).unwrap().unwrap();
            let (asset, _) = choose(&found.assets, &pc).unwrap();
            let known = with_digest(&found, asset.clone()).unwrap();
            println!("{repo} {} {} {:?}", found.tag, known.name, known.digest);
            assert!(known.digest.is_some(), "{repo}");
        }
    }

    #[test]
    #[ignore = "reads the network"]
    fn the_ports_people_play_most_are_whole_at_their_other_places() {
        crate::homes::refresh();
        for repo in [
            "skuza-oss/vodka",
            "ProjectLeonida/mandy",
            "recompdev/tequila",
            "larpcity/larp",
            "ClemEsBot1/vodka-continued",
            "ByBogdy/victory-bogdy",
            "ReTerryDavis/ReVIctory",
            "DoubleGhosty/cool_fox",
        ] {
            println!(
                "{repo} spares {:?}",
                crate::homes::spares(repo)
                    .iter()
                    .map(|home| home.link())
                    .collect::<Vec<_>>()
            );
            let Some(found) = next(repo, &WIN11, None).unwrap() else {
                panic!("{repo} has nothing for Windows");
            };
            let (asset, _) = choose_for(&found.assets, &WIN11, 1, false).unwrap();
            let asset = with_digest(&found, asset.clone()).unwrap();
            let others = same_file_elsewhere(repo, &found.tag, &asset);
            println!(
                "{repo} {} {} from {} | also {:?}",
                found.tag,
                asset.name,
                crate::homes::host_of(&asset.url),
                others
                    .iter()
                    .map(|a| crate::homes::host_of(&a.url))
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    #[ignore = "reads the network"]
    fn every_moved_port_offers_a_windows_build_from_its_home() {
        for (repo, ready) in [
            ("skuza-oss/vodka", true),
            ("larpcity/larp", true),
            ("iceboerg00/larp-amd", true),
            ("ByBogdy/victory-bogdy", true),
            ("ProjectLeonida/mandy", true),
            ("https://git.gtahub.st/recklessfish/CNF-Larp", true),
            ("DekompileDisDih/larp-xmem", false),
            ("lobomfz/VIctory-xmem", false),
            ("a76374915-coder/smoothlarp", false),
        ] {
            let found = next(repo, &WIN11, None).unwrap();
            for card in [1, 2, 3] {
                let chosen = found
                    .as_ref()
                    .and_then(|found| choose_for(&found.assets, &WIN11, card, false));
                println!(
                    "{repo} card {card}: {:?} {:?}",
                    found.as_ref().map(|found| &found.tag),
                    chosen
                        .as_ref()
                        .map(|(asset, kind)| (&asset.name, asset.size, kind))
                );
                assert_eq!(chosen.is_some(), ready, "{repo}");
            }
        }
    }

    #[test]
    #[ignore = "reads the network"]
    fn vodka_updates_from_its_home() {
        let repo = "skuza-oss/vodka";
        let offer = offered(repo, Some("v0.8.1")).unwrap();
        println!("{offer:?}");
        let found = next(repo, &Pc::this(None), Some("v0.8.1"))
            .unwrap()
            .unwrap();
        let (asset, kind) = choose(&found.assets, &Pc::this(None)).unwrap();
        let asset = with_digest(&found, asset.clone()).unwrap();
        println!("{} {kind:?} {asset:?}", found.tag);
        assert!(crate::homes::serves(&asset.url));
        assert_eq!(found.tag, "v0.9.2");
        assert_eq!(
            asset.digest.as_deref(),
            Some("sha256:8661734d7297ecf32f295c882f81f193d0ed5b208aa2a840608133d46a92fb3c")
        );
        let to = std::env::temp_dir().join(format!("dvr-home-{}.zip", std::process::id()));
        download(&asset, &to, &|_| {}).unwrap();
        let size = std::fs::metadata(&to).unwrap().len();
        assert!(size > 1 << 20 && (asset.size == 0 || asset.size == size));
        std::fs::remove_file(&to).unwrap();
    }
}
