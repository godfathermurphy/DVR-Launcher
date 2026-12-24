use std::collections::BTreeMap;
use std::sync::{OnceLock, RwLock};

const BUILT_IN: &str = include_str!("../homes.json");
const ONLINE: &str =
    "https://raw.githubusercontent.com/godfathermurphy/DVR-Launcher/main/src-tauri/homes.json";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Table {
    hosts: Vec<String>,
    moved: Vec<(String, String)>,
    renamed: Vec<(String, String)>,
    gone: Vec<String>,
    mirrors: BTreeMap<String, String>,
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
        format!("https://{}/api/v1/repos/{}/{rest}", self.host, self.path)
    }
}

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
    let moved: Vec<(String, String)> = json["homes"]
        .as_object()?
        .iter()
        .filter_map(|(repo, link)| {
            let repo = crate::release::github_repo(repo)?;
            let home = split(link.as_str()?).filter(|home| hosts.contains(&home.host))?;
            Some((repo, format!("{}/{}", home.host, home.path)))
        })
        .collect();
    let renamed = json["renamed"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(old, new)| {
            Some((
                crate::release::github_repo(old)?,
                crate::release::github_repo(new.as_str()?)?,
            ))
        })
        .collect();
    let gone = json["gone"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|repo| crate::release::github_repo(repo.as_str()?))
        .collect();
    (!hosts.is_empty()).then_some(Table {
        hosts,
        moved,
        renamed,
        gone,
        mirrors: BTreeMap::new(),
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
        let mut table = table().write().unwrap();
        table.hosts = fresh.hosts;
        table.moved = fresh.moved;
        table.renamed = fresh.renamed;
        table.gone = fresh.gone;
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
                .renamed
                .iter()
                .find(|(old, _)| old.eq_ignore_ascii_case(repo))
                .map(|(_, new)| new)
        })
        .cloned()
}

pub(crate) fn is_gone(repo: &str) -> bool {
    let table = table().read().unwrap();
    table
        .gone
        .iter()
        .any(|gone| gone.eq_ignore_ascii_case(repo))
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
mod tests {
    use super::*;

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
        assert_eq!(of("skuza-oss/vodka").unwrap().path, "skuza/vodka");
        assert!(!has_moved("dvr-test-homes/port"));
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
    fn a_broken_table_is_refused() {
        assert_eq!(parse(b"<html>"), None);
        assert_eq!(parse(br#"{"hosts":[],"homes":{}}"#), None);
        let odd = parse(
            br#"{"hosts":["git.a.org"],"homes":{"o/r":"git.b.org/o/r","o/s":"git.a.org/o/s","bad":"git.a.org/x/y"}}"#,
        )
        .unwrap();
        assert_eq!(odd.moved, [("o/s".to_owned(), "git.a.org/o/s".to_owned())]);
    }
}
