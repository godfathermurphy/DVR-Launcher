use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant};

const BUILT_IN: &str = include_str!("../homes.json");
const ONLINE: &str =
    "https://raw.githubusercontent.com/godfathermurphy/DVR-Launcher/main/src-tauri/homes.json";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Table {
    edition: u64,
    hosts: Vec<String>,
    moved: Vec<(String, String)>,
    copies: Vec<(String, Vec<String>)>,
    spares: Vec<(String, Vec<String>)>,
    archive: Option<String>,
    renamed: Vec<(String, String)>,
    gone: Vec<String>,
    reports: Vec<(String, String)>,
    mirrors: BTreeMap<String, String>,
    saved: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Home {
    pub host: String,
    pub path: String,
}

impl Home {
    pub(crate) fn link(&self) -> String {
        format!("https://{}/{}", self.host, self.path)
    }

    pub(crate) fn api(&self, rest: &str) -> String {
        if self.host == GITHUB {
            return format!("https://api.github.com/repos/{}/{rest}", self.path);
        }
        format!("https://{}/api/v1/repos/{}/{rest}", self.host, self.path)
    }
}

const GITHUB: &str = "github.com";

fn plain(link: &str) -> &str {
    let link = link.trim();
    let link = link.strip_prefix("https://").unwrap_or(link);
    let link = link.trim_end_matches('/');
    link.strip_suffix(".git").unwrap_or(link)
}

fn split(link: &str) -> Option<Home> {
    let (host, path) = plain(link).split_once('/')?;
    let host_fits = host.contains('.')
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b));
    (host_fits && crate::release::github_repo(path).as_deref() == Some(path)).then(|| Home {
        host: host.to_ascii_lowercase(),
        path: path.to_owned(),
    })
}

fn parse(body: &[u8]) -> Option<Table> {
    let json: serde_json::Value = serde_json::from_slice(body).ok()?;
    let hosts: Vec<String> = json["hosts"]
        .as_array()?
        .iter()
        .filter_map(|host| host.as_str())
        .filter(|host| split(&format!("{host}/owner/name")).is_some())
        .map(str::to_ascii_lowercase)
        .collect();
    let known = |link: &serde_json::Value| -> Option<String> {
        let home = split(link.as_str()?).filter(|home| hosts.contains(&home.host))?;
        Some(format!("{}/{}", home.host, home.path))
    };
    let moved: Vec<(String, String)> = json["homes"]
        .as_object()?
        .iter()
        .filter_map(|(repo, link)| Some((crate::release::github_repo(repo)?, known(link)?)))
        .collect();
    let kept_in = |key: &str, fits: &dyn Fn(&serde_json::Value) -> Option<String>| {
        json[key]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(repo, links)| {
                Some((
                    crate::release::github_repo(repo)?,
                    links.as_array()?.iter().filter_map(fits).collect(),
                ))
            })
            .collect::<Vec<(String, Vec<String>)>>()
    };
    let copies = kept_in("copies", &known);
    let spares = kept_in("spares", &|link| {
        known(link).or_else(|| {
            let home = split(link.as_str()?).filter(|home| home.host == GITHUB)?;
            Some(format!("{}/{}", home.host, home.path))
        })
    });
    let archive = json["archive"]
        .as_str()
        .filter(|archive| known(&serde_json::json!(format!("{archive}/name"))).is_some())
        .map(str::to_owned);
    let renamed = json["renamed"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(old, new)| {
            let old =
                crate::release::github_repo(old).or_else(|| split(old).map(|home| home.link()))?;
            Some((old, crate::release::github_repo(new.as_str()?)?))
        })
        .collect();
    let gone = json["gone"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|repo| crate::release::github_repo(repo.as_str()?))
        .collect();
    let reports = json["reports"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(build, repo)| {
            let repo = repo.as_str()?;
            let repo = crate::release::github_repo(repo)
                .or_else(|| split(repo).map(|home| home.link()))?;
            Some((build.clone(), repo))
        })
        .collect();
    (!hosts.is_empty()).then_some(Table {
        edition: json["edition"].as_u64().unwrap_or(0),
        hosts,
        moved,
        copies,
        spares,
        archive,
        renamed,
        gone,
        reports,
        mirrors: BTreeMap::new(),
        saved: BTreeMap::new(),
    })
}

fn table() -> &'static RwLock<Table> {
    static TABLE: OnceLock<RwLock<Table>> = OnceLock::new();
    TABLE.get_or_init(|| RwLock::new(parse(BUILT_IN.as_bytes()).unwrap_or_default()))
}

pub(crate) fn refresh() {
    let body = crate::github::get(ONLINE, 256 * 1024)
        .ok()
        .or_else(|| crate::github::remembered(ONLINE));
    if let Some(fresh) = body.and_then(|body| parse(&body)) {
        table().write().unwrap().take(fresh);
    }
    learn_saved();
}

const SAVED_PAGES: usize = 8;
const SAVED_KEPT: Duration = Duration::from_secs(6 * 60 * 60);

fn learn_saved() {
    static LEARNED: Mutex<Option<Instant>> = Mutex::new(None);
    let mut learned = LEARNED.lock().unwrap();
    if learned.is_some_and(|at| at.elapsed() < SAVED_KEPT) {
        return;
    }
    let Some(archive) = table().read().unwrap().archive.clone() else {
        return;
    };
    let Some((host, name)) = archive.split_once('/') else {
        return;
    };
    let pages: Vec<Option<Vec<u8>>> = std::thread::scope(|scope| {
        let asked: Vec<_> = (1..=SAVED_PAGES)
            .map(|page| {
                let url = format!("https://{host}/api/v1/orgs/{name}/repos?limit=50&page={page}");
                scope.spawn(move || {
                    crate::github::get(&url, 4 * 1024 * 1024)
                        .ok()
                        .or_else(|| crate::github::remembered(&url))
                })
            })
            .collect();
        asked
            .into_iter()
            .map(|answer| answer.join().ok().flatten())
            .collect()
    });
    let whole = pages.iter().all(Option::is_some);
    let found: BTreeMap<String, String> = pages
        .iter()
        .flatten()
        .flat_map(|body| saved_in(host, body))
        .collect();
    if !found.is_empty() {
        table().write().unwrap().saved = found;
        if whole {
            *learned = Some(Instant::now());
        }
    }
}

fn saved_in(host: &str, body: &[u8]) -> Vec<(String, String)> {
    let rows: Vec<serde_json::Value> = serde_json::from_slice(body).unwrap_or_default();
    rows.iter()
        .filter(|row| row["release_counter"].as_u64().unwrap_or(0) > 0)
        .filter_map(|row| {
            let link = format!("{host}/{}", row["full_name"].as_str()?);
            let home = split(&link)?;
            let (_, name) = home.path.split_once('/')?;
            Some((name.to_ascii_lowercase(), link))
        })
        .collect()
}

pub(crate) fn saved_copy(repo: &str) -> Option<Home> {
    let repo = crate::release::github_repo(repo)?;
    let table = table().read().unwrap();
    let link = table
        .saved
        .get(&repo.replace('/', "--").to_ascii_lowercase())?;
    split(link)
}

impl Table {
    fn take(&mut self, fresh: Table) {
        if fresh.edition < self.edition {
            return;
        }
        let mirrors = std::mem::take(&mut self.mirrors);
        let saved = std::mem::take(&mut self.saved);
        *self = Table {
            mirrors,
            saved,
            ..fresh
        };
    }
}

pub(crate) fn learn_mirrors<'a>(listed: impl Iterator<Item = (&'a str, &'a str)>) {
    let found: Vec<(String, String)> = listed
        .filter_map(|(repo, mirror)| {
            let repo = crate::release::github_repo(repo)?.to_ascii_lowercase();
            let home = split(mirror)?;
            Some((repo, format!("{}/{}", home.host, home.path)))
        })
        .collect();
    let mut table = table().write().unwrap();
    let hosts = table.hosts.clone();
    table.mirrors.extend(found.into_iter().filter(|(_, link)| {
        hosts
            .iter()
            .any(|host| link.starts_with(&format!("{host}/")))
    }));
}

pub(crate) fn of(repo: &str) -> Option<Home> {
    let table = table().read().unwrap();
    match crate::release::github_repo(repo) {
        Some(repo) => table
            .moved
            .iter()
            .find(|(old, _)| old.eq_ignore_ascii_case(&repo))
            .map(|(_, link)| link)
            .or_else(|| table.mirrors.get(&repo.to_ascii_lowercase()))
            .and_then(|link| split(link)),
        None => repo
            .starts_with("https://")
            .then(|| split(repo))
            .flatten()
            .filter(|home| table.hosts.contains(&home.host)),
    }
}

pub(crate) fn kept(repo: &str) -> Vec<Home> {
    let mut homes: Vec<Home> = of(repo).into_iter().collect();
    let table = table().read().unwrap();
    let copies = table
        .copies
        .iter()
        .filter(|(old, _)| old.eq_ignore_ascii_case(repo))
        .flat_map(|(_, links)| links)
        .filter_map(|link| split(link));
    for copy in copies {
        if !homes.is_empty() && !homes.contains(&copy) {
            homes.push(copy);
        }
    }
    homes
}

pub(crate) fn spares(repo: &str) -> Vec<Home> {
    let kept = kept(repo);
    let saved = saved_copy(repo).map(|home| home.link());
    let table = table().read().unwrap();
    let mut links: Vec<String> = table
        .spares
        .iter()
        .filter(|(old, _)| old.eq_ignore_ascii_case(repo))
        .flat_map(|(_, links)| links.clone())
        .chain(table.mirrors.get(&repo.to_ascii_lowercase()).cloned())
        .chain(saved)
        .collect();
    if let (Some(archive), Some(home)) = (&table.archive, kept.first()) {
        let first = crate::release::github_repo(repo);
        links.extend(first.map(|repo| format!("{archive}/{}", repo.replace('/', "--"))));
        let path = home.path.replace('/', "--");
        links.push(format!("{archive}/{}--{path}", home.host));
    }
    let mut out: Vec<Home> = Vec::new();
    for spare in links.iter().filter_map(|link| split(link)) {
        if !kept.contains(&spare) && !out.contains(&spare) {
            out.push(spare);
        }
    }
    out
}

pub(crate) fn has_moved(repo: &str) -> bool {
    let Some(repo) = crate::release::github_repo(repo) else {
        return false;
    };
    let table = table().read().unwrap();
    table
        .moved
        .iter()
        .any(|(old, _)| old.eq_ignore_ascii_case(&repo))
}

pub(crate) fn first_name(repo: &str) -> Option<String> {
    let link = plain(repo);
    let table = table().read().unwrap();
    table
        .moved
        .iter()
        .find(|(_, home)| home.eq_ignore_ascii_case(link))
        .map(|(old, _)| old)
        .or_else(|| {
            table
                .copies
                .iter()
                .find(|(_, copies)| copies.iter().any(|copy| copy.eq_ignore_ascii_case(link)))
                .map(|(old, _)| old)
        })
        .or_else(|| {
            table
                .renamed
                .iter()
                .find(|(old, _)| plain(old).eq_ignore_ascii_case(link))
                .map(|(_, new)| new)
        })
        .cloned()
}

pub(crate) fn reported_as(build: &str) -> Option<String> {
    let table = table().read().unwrap();
    table
        .reports
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(build))
        .map(|(_, repo)| repo.clone())
}

pub(crate) fn is_gone(repo: &str) -> bool {
    let table = table().read().unwrap();
    table
        .gone
        .iter()
        .any(|gone| gone.eq_ignore_ascii_case(repo))
}

pub(crate) fn host_of(url: &str) -> String {
    plain(url)
        .split('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

pub(crate) fn serves(url: &str) -> bool {
    let Some((host, path)) = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
    else {
        return false;
    };
    path.contains("/releases/download/")
        && table()
            .read()
            .unwrap()
            .hosts
            .iter()
            .any(|known| known.eq_ignore_ascii_case(host))
}

#[cfg(test)]
pub(crate) fn save_for_tests(host: &str, body: &[u8]) {
    let found = saved_in(host, body);
    table().write().unwrap().saved.extend(found);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_on_github_has_its_saved_copy_to_fall_back_on() {
        save_for_tests(
            "git.gtahub.st",
            br#"[{"full_name":"github/OneMore--Port","release_counter":5},
                 {"full_name":"github/OnlySource--Port","release_counter":0}]"#,
        );
        assert!(kept("OneMore/Port").is_empty());
        let spare: Vec<String> = spares("onemore/port").iter().map(Home::link).collect();
        assert_eq!(spare, ["https://git.gtahub.st/github/OneMore--Port"]);
        assert!(saved_copy("OnlySource/Port").is_none());
        assert!(spares("OnlySource/Port").is_empty());
        assert_eq!(
            host_of("https://Git.gtahub.st/a/b/releases/download/v1/x.zip"),
            "git.gtahub.st"
        );
    }

    #[test]
    fn the_ports_people_play_most_have_more_than_one_place() {
        for repo in [
            "skuza-oss/vodka",
            "ProjectLeonida/mandy",
            "recompdev/tequila",
            "larpcity/larp",
            "ClemEsBot1/vodka-continued",
            "ByBogdy/victory-bogdy",
        ] {
            let github = usize::from(of(repo).is_none());
            let places = github + kept(repo).len() + spares(repo).len();
            assert!(places >= 2, "{repo} has {places}");
        }
    }

    #[test]
    fn the_shipped_table_reads_whole() {
        let json: serde_json::Value = serde_json::from_str(BUILT_IN).unwrap();
        let table = parse(BUILT_IN.as_bytes()).unwrap();
        assert_eq!(table.hosts.len(), json["hosts"].as_array().unwrap().len());
        assert_eq!(table.moved.len(), json["homes"].as_object().unwrap().len());
        let home = of("LarpCity/larp").unwrap();
        assert_eq!(home.link(), "https://git.larpcity.xyz/larpcity/larp");
        assert_eq!(
            home.api("releases"),
            "https://git.larpcity.xyz/api/v1/repos/larpcity/larp/releases"
        );
        assert_eq!(
            table
                .copies
                .iter()
                .map(|(_, links)| links.len())
                .sum::<usize>(),
            json["copies"]
                .as_object()
                .unwrap()
                .values()
                .map(|links| links.as_array().unwrap().len())
                .sum::<usize>()
        );
        assert_eq!(table.archive.as_deref(), Some("git.gtahub.st/github"));
        assert_eq!(
            first_name("https://git.gtahub.st/github/skuza-oss--vodka").as_deref(),
            Some("skuza-oss/vodka")
        );
        assert!(has_moved("skuza-oss/vodka") && !has_moved("skuza-oss/vodka-runtimes"));
        assert_eq!(
            first_name("https://git.larpcity.xyz/larpcity/larp.git").as_deref(),
            Some("larpcity/larp")
        );
        assert_eq!(first_name("larpcity/larp"), None);
        assert_eq!(
            table.renamed.len(),
            json["renamed"].as_object().unwrap().len()
        );
        assert_eq!(
            first_name("kylepelham/el1xr").as_deref(),
            Some("bonemeld/El1xr")
        );
        assert_eq!(first_name("bonemeld/El1xr"), None);
        for link in [
            "https://git.getmandy.ch/Mandy/Mandy",
            "https://git.getmandy.ch/mandy/mandy.git",
            "MandyFR/mandy",
            "https://clearfieldswimming.com/leonida/mandy",
        ] {
            assert_eq!(
                first_name(link).as_deref(),
                Some("ProjectLeonida/mandy"),
                "{link}"
            );
        }
        let mandy = spares("ProjectLeonida/mandy");
        assert_eq!(
            mandy[0].api("releases"),
            "https://api.github.com/repos/MandyFR/mandy/releases"
        );
        assert_eq!(
            table.spares.len(),
            json["spares"].as_object().unwrap().len()
        );
        assert!(is_gone("Brcly/TuxBox") && !is_gone("skuza-oss/vodka"));
    }

    #[test]
    fn a_link_on_a_known_site_is_its_own_home_and_others_are_not() {
        assert_eq!(
            of("https://git.gtahub.st/recklessfish/CNF-Larp")
                .unwrap()
                .path,
            "recklessfish/CNF-Larp"
        );
        for other in [
            "https://github.com/larpcity-other/larp",
            "https://gitlab.com/group/project",
            "https://git.gtahub.st.example.org/a/b",
            "https://git.gtahub.st/a",
            "https://git.gtahub.st/a/b/c",
            "http://git.gtahub.st/a/b",
            "owner/project",
        ] {
            assert_eq!(of(other), None, "{other}");
        }
    }

    #[test]
    fn a_listed_mirror_becomes_the_home_of_a_port() {
        assert_eq!(of("dvr-test-homes/port"), None);
        learn_mirrors(
            [
                (
                    "dvr-test-homes/port",
                    "https://git.gtahub.st/github/dvr--port",
                ),
                ("dvr-test-homes/far", "https://gitlab.com/dvr/far"),
                ("skuza-oss/vodka", "https://git.gtahub.st/github/old--vodka"),
            ]
            .into_iter(),
        );
        assert_eq!(of("DVR-test-homes/port").unwrap().path, "github/dvr--port");
        assert_eq!(of("dvr-test-homes/far"), None);
        assert_eq!(
            of("skuza-oss/vodka").unwrap().path,
            "github/git.vodka.build--skuza--vodka"
        );
        assert!(!has_moved("dvr-test-homes/port"));
    }

    #[test]
    fn a_port_with_a_home_has_copies_to_fall_back_on() {
        let paths =
            |homes: Vec<Home>| -> Vec<String> { homes.into_iter().map(|home| home.path).collect() };
        assert_eq!(
            paths(kept("Skuza-OSS/vodka")),
            [
                "github/git.vodka.build--skuza--vodka",
                "github/skuza-oss--vodka"
            ]
        );
        assert_eq!(paths(kept("larpcity/larp")), ["larpcity/larp"]);
        assert_eq!(
            paths(spares("larpcity/larp")),
            [
                "github/larpcity--larp",
                "github/git.larpcity.xyz--larpcity--larp"
            ]
        );
        assert_eq!(
            paths(spares("https://git.victorybogdy.com/one/port")),
            ["github/git.victorybogdy.com--one--port"]
        );
        assert!(kept("recompdev/tequila").is_empty());
        assert_eq!(
            paths(spares("recompdev/tequila")),
            ["github/recompdev--tequila"]
        );
    }

    #[test]
    fn only_release_files_of_known_sites_are_taken() {
        assert!(serves(
            "https://git.gtahub.st/skuza/vodka/releases/download/v0.9.2/vodka-win64.zip"
        ));
        assert!(!serves("https://git.gtahub.st/skuza/vodka/raw/a.zip"));
        assert!(!serves(
            "https://git.gtahub.st.example.org/a/b/releases/download/v1/a.zip"
        ));
        assert!(!serves(
            "http://git.gtahub.st/a/b/releases/download/v1/a.zip"
        ));
    }

    #[test]
    fn an_older_table_never_replaces_a_newer_one() {
        let table = |edition: &str, home: &str| {
            parse(
                format!(
                    r#"{{{edition}"hosts":["git.a.org"],"homes":{{"o/r":"git.a.org/{home}"}}}}"#
                )
                .as_bytes(),
            )
            .unwrap()
        };
        let mut now = table(r#""edition":2,"#, "o/now");
        now.mirrors.insert("o/x".into(), "git.a.org/o/x".into());
        for older in ["", r#""edition":1,"#] {
            now.take(table(older, "o/old"));
            assert_eq!(now.moved[0].1, "git.a.org/o/now");
        }
        for newer in ["2", "3"] {
            let home = format!("o/new{newer}");
            now.take(table(&format!(r#""edition":{newer},"#), &home));
            assert_eq!(now.moved[0].1, format!("git.a.org/{home}"));
        }
        assert_eq!(now.mirrors.len(), 1);
        assert!(super::parse(BUILT_IN.as_bytes()).unwrap().edition > 0);
    }

    #[test]
    fn a_broken_table_is_refused() {
        assert_eq!(parse(b"<html>"), None);
        assert_eq!(parse(br#"{"hosts":[],"homes":{}}"#), None);
        let odd = parse(
            br#"{"hosts":["git.a.org"],"homes":{"o/r":"git.b.org/o/r","o/s":"git.a.org/o/s","bad":"git.a.org/x/y"}}"#,
        )
        .unwrap();
        assert_eq!(odd.moved, [("o/s".to_owned(), "git.a.org/o/s".to_owned())]);
        let odd = parse(
            br#"{"hosts":["git.a.org"],"homes":{},"copies":{"o/r":["git.b.org/o/r","git.a.org/o/r"],"o/s":7},"archive":"git.b.org/all"}"#,
        )
        .unwrap();
        assert_eq!(
            odd.copies,
            [("o/r".to_owned(), vec!["git.a.org/o/r".to_owned()])]
        );
        assert_eq!(odd.archive, None);
    }
}
