use crate::dvr_mod_install::Family;
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Serialize, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Dest {
    Exe,
    Mods,
    Root,
    Mfg,
    Vise,
    Reshade,
    Viper,
    Game,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    #[default]
    Files,
    Tool,
    Installer,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Role {
    #[default]
    Switch,
    Part,
    Parked,
    Extra,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Mark {
    pub look: Dest,
    pub name: String,
    #[serde(default)]
    pub role: Role,
    #[serde(default)]
    pub inside: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub(crate) struct Place {
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub asset: Option<String>,
    #[serde(default)]
    pub raw: bool,
    pub to: Dest,
    #[serde(default)]
    pub sub: Option<String>,
    #[serde(default)]
    pub rename: Option<String>,
    #[serde(default)]
    pub keep_prefix: bool,
    #[serde(default)]
    pub only: Option<String>,
    #[serde(default)]
    pub optional: bool,
    #[serde(default)]
    pub starts_vicehook: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Plan {
    pub families: Vec<Family>,
    #[serde(deserialize_with = "one_or_many")]
    pub asset: Vec<String>,
    #[serde(default)]
    pub places: Vec<Place>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Need {
    pub id: String,
    #[serde(default)]
    pub min: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Default)]
pub(crate) struct Run {
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub family_args: BTreeMap<Family, Vec<String>>,
    #[serde(default)]
    pub uninstall: Option<Vec<String>>,
    #[serde(default)]
    pub uninstall_file: Option<String>,
    #[serde(default)]
    pub slots: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Spot {
    pub to: Dest,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct IniKey {
    pub to: Dest,
    pub file: String,
    pub section: String,
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub when: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct FirstSetting {
    pub repo: String,
    pub families: Vec<Family>,
    pub file: String,
    #[serde(default)]
    pub section: String,
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub unless: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub(crate) struct Recipe {
    pub id: String,
    pub repo: String,
    #[serde(default)]
    pub signed: Option<Feed>,
    #[serde(default)]
    pub sums: Option<String>,
    #[serde(default)]
    pub sig: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default)]
    pub nvidia_only: bool,
    #[serde(default)]
    pub needs: Vec<Need>,
    #[serde(default)]
    pub strip_top: bool,
    #[serde(default)]
    pub keep: Vec<String>,
    #[serde(default)]
    pub skip: Vec<String>,
    pub plans: Vec<Plan>,
    #[serde(default)]
    pub marks: Vec<Mark>,
    #[serde(default)]
    pub whiskey: Option<String>,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    pub newest_only: bool,
    #[serde(default)]
    pub pre: bool,
    #[serde(default)]
    pub retire: Vec<Spot>,
    #[serde(default)]
    pub ini: Vec<IniKey>,
    #[serde(default)]
    pub run: Option<Run>,
    #[serde(default)]
    pub port_min: BTreeMap<Family, String>,
}

impl Recipe {
    pub(crate) fn families(&self) -> Vec<Family> {
        let mut out = Vec::new();
        for family in self.plans.iter().flat_map(|p| p.families.iter().copied()) {
            if !out.contains(&family) {
                out.push(family);
            }
        }
        if !out.contains(&Family::Mandy) && self.plan_for(Family::Mandy).is_some() {
            out.push(Family::Mandy);
        }
        out
    }

    pub(crate) fn plan_for(&self, family: Family) -> Option<&Plan> {
        let plan = |family: Family| self.plans.iter().find(|p| p.families.contains(&family));
        plan(family).or_else(|| {
            (family == Family::Mandy && self.kind == Kind::Files)
                .then(|| plan(Family::Larp).or_else(|| plan(Family::Vodka)))
                .flatten()
        })
    }

    pub(crate) fn key(&self) -> String {
        crate::dvr_mods::url_key(&self.repo)
    }

    pub(crate) fn keeps(&self, rel: &str) -> bool {
        let rel = rel.replace('\\', "/").to_ascii_lowercase();
        let name = rel.rsplit('/').next().unwrap_or(&rel).to_owned();
        self.keep.iter().any(|k| {
            let k = k.replace('\\', "/").to_ascii_lowercase();
            if k.contains('/') {
                rel.ends_with(&k)
            } else {
                name == k
            }
        })
    }
}

#[derive(Clone, Debug, Deserialize)]
struct Blocked {
    repo: String,
    why: String,
}

#[derive(Debug, Deserialize)]
struct Book {
    recipes: Vec<Recipe>,
    #[serde(default)]
    first_settings: Vec<FirstSetting>,
    #[serde(default)]
    blocked: Vec<Blocked>,
    #[serde(default)]
    gone: Vec<String>,
}

const BOOK: &str = include_str!("../catalog/recipes.json");

fn book() -> &'static Book {
    static LOADED: OnceLock<Book> = OnceLock::new();
    LOADED.get_or_init(|| {
        serde_json::from_str(BOOK).unwrap_or(Book {
            recipes: Vec::new(),
            first_settings: Vec::new(),
            blocked: Vec::new(),
            gone: Vec::new(),
        })
    })
}

pub(crate) fn recipes() -> &'static [Recipe] {
    &book().recipes
}

pub(crate) fn first_settings(
    source: &str,
    family: Family,
) -> impl Iterator<Item = &'static FirstSetting> {
    let key = crate::dvr_mods::url_key(source);
    book()
        .first_settings
        .iter()
        .filter(move |s| s.families.contains(&family) && crate::dvr_mods::url_key(&s.repo) == key)
}

pub(crate) fn with_first_setting(text: &str, setting: &FirstSetting) -> Option<String> {
    if crate::reshade::ini_get(text, &setting.section, &setting.key).is_some() {
        return None;
    }
    if !setting.section.is_empty() {
        return Some(crate::reshade::ini_set(
            text,
            &setting.section,
            &setting.key,
            &setting.value,
        ));
    }
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let at = lines
        .iter()
        .position(|l| l.trim_start().starts_with('['))
        .unwrap_or(lines.len());
    lines.insert(at, format!("{}={}", setting.key, setting.value));
    Some(lines.join("\r\n") + "\r\n")
}

pub(crate) fn recipe(id: &str) -> Option<&'static Recipe> {
    recipes().iter().find(|r| r.id == id)
}

pub(crate) fn recipe_for(repo: &str) -> Option<&'static Recipe> {
    let key = crate::dvr_mods::url_key(repo);
    recipes().iter().find(|r| r.key() == key)
}

pub(crate) fn blocked(repo: &str) -> Option<&'static str> {
    let key = crate::dvr_mods::url_key(repo);
    book()
        .blocked
        .iter()
        .find(|b| crate::dvr_mods::url_key(&b.repo) == key)
        .map(|b| b.why.as_str())
}

static GONE: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

pub(crate) fn gone(repo: &str) -> bool {
    let key = crate::dvr_mods::url_key(repo);
    book()
        .gone
        .iter()
        .any(|g| crate::dvr_mods::url_key(g) == key)
        || GONE.lock().unwrap().contains(&key)
}

pub(crate) fn mark_gone(repo: &str) {
    GONE.lock().unwrap().insert(crate::dvr_mods::url_key(repo));
}

fn one_or_many<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Either::deserialize(d)? {
        Either::One(one) => vec![one],
        Either::Many(many) => many,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Host {
    GitHub(String),
    Gitea(String, String),
    GitLab(String),
    Signed(Feed),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Feed {
    pub from: String,
    pub key: String,
}

const GITEA: &[&str] = &[
    "git.gtahub.st",
    "git.larpcity.xyz",
    "codeberg.org",
    "codefloe.com",
];

fn plain_part(part: &str) -> bool {
    !part.is_empty()
        && part.len() <= 100
        && !part.starts_with('.')
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

pub(crate) fn host_of(repo: &str) -> Option<Host> {
    let feed = recipe_for(repo).and_then(|r| r.signed.clone());
    feed.map(Host::Signed).or_else(|| page_of(repo))
}

pub(crate) fn page_of(repo: &str) -> Option<Host> {
    let rest = repo.trim().strip_prefix("https://")?;
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let rest = rest.trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let mut parts = rest.split('/');
    let host = parts.next()?.to_ascii_lowercase();
    let owner = parts.next()?;
    let name = parts.next()?;
    if parts.next().is_some() || !plain_part(owner) || !plain_part(name) {
        return None;
    }
    let path = format!("{owner}/{name}");
    if host == "github.com" {
        Some(Host::GitHub(path))
    } else if host == "gitlab.com" {
        Some(Host::GitLab(path))
    } else if GITEA.contains(&host.as_str()) {
        Some(Host::Gitea(format!("https://{host}"), path))
    } else {
        None
    }
}

pub(crate) const SKIPPED_WORDS: &[&str] = &[
    "sdk", "source", "src", "symbols", "pdb", "debug", "dbg", "linux", "macos", "mac", "darwin",
    "osx", "arm64", "aarch64", "server", "headers",
];

fn tokens(name: &str) -> Vec<String> {
    name.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect()
}

pub(crate) fn skipped(name: &str, extra: &[String]) -> bool {
    let words = tokens(name);
    words.iter().any(|w| {
        SKIPPED_WORDS.contains(&w.as_str()) || extra.iter().any(|e| e.eq_ignore_ascii_case(w))
    })
}

pub(crate) fn glob(pattern: &str, name: &str) -> bool {
    let pattern = pattern.to_ascii_lowercase();
    let name = name.to_ascii_lowercase();
    let pattern = if pattern.contains('*') {
        pattern
    } else {
        format!("*{pattern}")
    };
    let pieces: Vec<&str> = pattern.split('*').collect();
    let (first, last) = (pieces[0], pieces[pieces.len() - 1]);
    if !name.starts_with(first) || name.len() < first.len() + last.len() || !name.ends_with(last) {
        return false;
    }
    let mut rest = &name[first.len()..name.len() - last.len()];
    for piece in &pieces[1..pieces.len() - 1] {
        match rest.find(piece) {
            Some(at) => rest = &rest[at + piece.len()..],
            None => return false,
        }
    }
    true
}

pub(crate) fn family_words(family: Family) -> &'static [&'static str] {
    match family {
        Family::Larp => &["larp", "cnf", "larpcity", "whiskey"],
        Family::Vodka => &["vodka", "tequila"],
        Family::Victory => &["victory", "foxhound", "revictory", "oceandrive"],
        Family::Darner => &["darner", "justcity"],
        Family::Mandy => &["mandy", "leonida"],
    }
}

fn kin(family: Family) -> &'static [Family] {
    match family {
        Family::Larp => &[Family::Vodka],
        Family::Vodka => &[Family::Larp],
        Family::Victory => &[Family::Darner],
        Family::Darner => &[Family::Victory],
        Family::Mandy => &[Family::Larp, Family::Vodka],
    }
}

pub(crate) fn names_family(name: &str, family: Family) -> bool {
    let words = tokens(name);
    family_words(family).iter().any(|w| {
        words.iter().any(|t| {
            t.strip_prefix(w)
                .is_some_and(|rest| rest.len() <= 3 && rest.chars().all(|c| c.is_ascii_digit()))
        })
    })
}

pub(crate) fn names_any_family(name: &str) -> bool {
    Family::ALL.into_iter().any(|f| names_family(name, f))
}

pub(crate) fn pick_index(
    names: &[&str],
    patterns: &[String],
    skip: &[String],
    family: Option<Family>,
) -> Option<usize> {
    pick_all(names, patterns, skip, family, None)
        .first()
        .copied()
}

fn named_after(name: &str, repo: &str) -> bool {
    let words = tokens(name).concat();
    let wanted: Vec<String> = tokens(repo).into_iter().filter(|t| t.len() >= 3).collect();
    !wanted.is_empty() && wanted.iter().all(|w| words.contains(w.as_str()))
}

pub(crate) fn pick_all(
    names: &[&str],
    patterns: &[String],
    skip: &[String],
    family: Option<Family>,
    repo: Option<&str>,
) -> Vec<usize> {
    let mut ranked: Vec<(usize, usize)> = Vec::new();
    for (at, name) in names.iter().enumerate() {
        if skipped(name, skip) {
            continue;
        }
        if let Some(rank) = patterns.iter().position(|p| glob(p, name)) {
            ranked.push((rank, at));
        }
    }
    if let Some(family) = family {
        let own: Vec<(usize, usize)> = ranked
            .iter()
            .copied()
            .filter(|(_, at)| names_family(names[*at], family))
            .collect();
        if !own.is_empty() {
            ranked = own;
        } else {
            let plain: Vec<(usize, usize)> = ranked
                .iter()
                .copied()
                .filter(|(_, at)| !names_any_family(names[*at]))
                .collect();
            if !plain.is_empty() {
                ranked = plain;
            } else {
                ranked.retain(|(_, at)| kin(family).iter().any(|k| names_family(names[*at], *k)));
            }
        }
    }
    let mut ranked: Vec<(bool, usize, usize)> = ranked
        .into_iter()
        .map(|(rank, at)| (repo.is_some_and(|r| !named_after(names[at], r)), rank, at))
        .collect();
    ranked.sort();
    ranked.into_iter().map(|(_, _, at)| at).collect()
}

fn split_version(tag: &str) -> (Vec<u64>, &str) {
    let mut out = Vec::new();
    let mut digits = String::new();
    let mut started = false;
    for (at, c) in tag.char_indices() {
        if c.is_ascii_digit() {
            digits.push(c);
            started = true;
        } else {
            if !digits.is_empty() {
                out.push(digits.parse().unwrap_or(u64::MAX));
                digits.clear();
            }
            if started && c != '.' {
                return (out, &tag[at..]);
            }
        }
    }
    if !digits.is_empty() {
        out.push(digits.parse().unwrap_or(u64::MAX));
    }
    (out, "")
}

pub(crate) fn version_key(tag: &str) -> Vec<u64> {
    split_version(tag).0
}

fn stage_of(word: &str) -> Option<i8> {
    match word {
        "dev" | "test" | "nightly" | "snapshot" => Some(-5),
        "alpha" => Some(-4),
        "beta" => Some(-3),
        "pre" | "preview" | "prerelease" => Some(-2),
        "rc" => Some(-1),
        _ => None,
    }
}

fn ending(rest: &str) -> (i8, Vec<u64>) {
    let mut stage = None;
    let mut numbers = Vec::new();
    for token in rest
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
    {
        let token = token.to_ascii_lowercase();
        let word = token.trim_end_matches(|c: char| c.is_ascii_digit());
        let number = &token[word.len()..];
        let known = stage_of(word);
        stage = stage.or(known);
        let hash = known.is_none() && !word.is_empty() && token.len() >= 7;
        if word.bytes().all(|b| b.is_ascii_alphabetic()) && !hash {
            if let Ok(number) = number.parse() {
                numbers.push(number);
            }
        }
    }
    (stage.unwrap_or(0), numbers)
}

pub(crate) fn test_version(tag: &str) -> bool {
    let (numbers, rest) = split_version(tag);
    !numbers.is_empty() && ending(rest).0 < 0
}

fn compare(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    let len = a.len().max(b.len());
    for i in 0..len {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        match x.cmp(&y) {
            std::cmp::Ordering::Equal => continue,
            other => return other,
        }
    }
    std::cmp::Ordering::Equal
}

pub(crate) fn order(one: &str, other: &str) -> Option<std::cmp::Ordering> {
    let ((a, a_rest), (b, b_rest)) = (split_version(one), split_version(other));
    if a.is_empty() || b.is_empty() {
        return None;
    }
    let ((a_stage, a_numbers), (b_stage, b_numbers)) = (ending(a_rest), ending(b_rest));
    Some(
        compare(&a, &b)
            .then(a_stage.cmp(&b_stage))
            .then_with(|| compare(&a_numbers, &b_numbers)),
    )
}

pub(crate) fn newer(latest: &str, installed: &str) -> bool {
    order(latest, installed).map_or_else(
        || !latest.trim().eq_ignore_ascii_case(installed.trim()),
        std::cmp::Ordering::is_gt,
    )
}

pub(crate) fn at_least(have: &str, min: &str) -> Option<bool> {
    let (a, b) = (version_key(have), version_key(min));
    if a.is_empty() || b.is_empty() {
        return None;
    }
    Some(compare(&a, &b) != std::cmp::Ordering::Less)
}

pub(crate) fn install_order(
    root: &[Need],
    needs_of: &dyn Fn(&str) -> Option<Vec<Need>>,
) -> Result<Vec<Need>, String> {
    fn visit(
        need: &Need,
        needs_of: &dyn Fn(&str) -> Option<Vec<Need>>,
        path: &mut Vec<String>,
        out: &mut Vec<Need>,
    ) -> Result<(), String> {
        if path.contains(&need.id) {
            return Err(format!("cycle:{}", need.id));
        }
        let below = needs_of(&need.id).ok_or_else(|| format!("unknown-need:{}", need.id))?;
        path.push(need.id.clone());
        for next in &below {
            visit(next, needs_of, path, out)?;
        }
        path.pop();
        match out.iter_mut().find(|n| n.id == need.id) {
            Some(known) => {
                let higher = match (&known.min, &need.min) {
                    (Some(a), Some(b)) => at_least(b, a) == Some(true),
                    (None, Some(_)) => true,
                    _ => false,
                };
                if higher {
                    known.min = need.min.clone();
                }
            }
            None => out.push(need.clone()),
        }
        Ok(())
    }
    let mut out = Vec::new();
    for need in root {
        visit(need, needs_of, &mut Vec::new(), &mut out)?;
    }
    Ok(out)
}

const KEROSENE_ADDON: &[&str] = &[
    "addon for kerosene",
    "add-on for kerosene",
    "plugin for kerosene",
    "extension for kerosene",
    "requires kerosene",
    "require kerosene",
    "needs kerosene",
    "kerosene is required",
    "kerosene required",
    "kerosene addon",
    "kerosene add-on",
];

pub(crate) fn kerosene_addon(text: &str) -> bool {
    let lower = text
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    KEROSENE_ADDON.iter().any(|phrase| {
        lower.match_indices(phrase).any(|(at, _)| {
            let before = &lower[..at];
            !["not ", "n't ", "no ", "without "]
                .iter()
                .any(|n| before.ends_with(n))
        })
    })
}

pub(crate) fn needs_in_text(text: &str) -> Vec<Need> {
    let mut out: Vec<Need> = Vec::new();
    if kerosene_addon(text) {
        out.push(Need {
            id: "kerosene".to_owned(),
            min: None,
        });
    }
    for clause in text.split([';', '\n']).flat_map(|part| part.split(". ")) {
        let lower = clause.trim().to_ascii_lowercase();
        if lower.starts_with("nothing")
            || lower.starts_with("no ")
            || lower.starts_with("without")
            || lower.starts_with("not ")
        {
            continue;
        }
        for (word, id) in [("ViceHook", "vicehook"), ("VISE", "vise")] {
            let Some(at) = find_word(clause, word) else {
                continue;
            };
            let after = clause[at + word.len()..].trim_start();
            if after.starts_with("(included") || after.starts_with("is in the download") {
                continue;
            }
            let before = clause[..at].to_ascii_lowercase();
            if before.ends_with("no ") || before.ends_with("without ") || before.contains(" or ") {
                continue;
            }
            let version: String = after
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            let version = version.trim_end_matches('.').to_owned();
            let min = (version.contains('.')
                && version.chars().next().is_some_and(|c| c.is_ascii_digit()))
            .then_some(version);
            if !out.iter().any(|n| n.id == id) {
                out.push(Need {
                    id: id.to_owned(),
                    min,
                });
            }
        }
    }
    out
}

fn find_word(text: &str, word: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(at) = text[from..].find(word) {
        let at = from + at;
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '-');
        if edge(before) && edge(after) {
            return Some(at);
        }
        from = at + word.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_settings_fill_only_what_is_missing() {
        let of = |repo: &str, family| first_settings(repo, family).collect::<Vec<_>>();
        let palm = "https://github.com/Raxu14/palmline";
        assert_eq!(of(palm, Family::Mandy).len(), 3);
        assert!(of(palm, Family::Larp).is_empty());
        for s in &book().first_settings {
            assert_eq!(s.families, [Family::Mandy], "{}", s.repo);
            assert!(
                !s.file.contains("..") && !s.file.starts_with('/'),
                "{}",
                s.file
            );
            assert!(host_of(&s.repo).is_some(), "{}", s.repo);
        }
        let open = of(palm, Family::Mandy)[0];
        assert_eq!(
            with_first_setting("", open).as_deref(),
            Some("key_open=78\r\n")
        );
        assert_eq!(with_first_setting("key_open=41\r\n", open), None);
        assert_eq!(
            with_first_setting("[more]\r\na=1\r\n", open).as_deref(),
            Some("key_open=78\r\n[more]\r\na=1\r\n")
        );
        let menu = of("https://github.com/PEVsufferer/VImenu", Family::Mandy)[0];
        let text = with_first_setting("", menu).unwrap();
        assert_eq!(
            crate::reshade::ini_get(&text, "controls", "key_toggle_menu").as_deref(),
            Some("0x79")
        );
        assert_eq!(with_first_setting(&text, menu), None);
    }

    #[test]
    fn the_recipe_book_loads_and_every_recipe_is_whole() {
        let list = recipes();
        assert!(list.len() >= 20, "{}", list.len());
        let mut ids = BTreeSet::new();
        for r in list {
            assert!(ids.insert(r.id.clone()), "{} twice", r.id);
            assert!(host_of(&r.repo).is_some(), "{}: {}", r.id, r.repo);
            assert!(!r.plans.is_empty(), "{}", r.id);
            for plan in &r.plans {
                assert!(!plan.families.is_empty(), "{}", r.id);
                assert!(!plan.asset.is_empty(), "{}", r.id);
                assert_eq!(
                    r.kind == Kind::Files,
                    !plan.places.is_empty(),
                    "{}: files need places, tools and installers none",
                    r.id
                );
                for place in &plan.places {
                    let takes = [place.file.is_some(), place.folder.is_some(), place.raw]
                        .iter()
                        .filter(|t| **t)
                        .count();
                    assert_eq!(takes, 1, "{}: one of file, folder or raw", r.id);
                }
            }
            for need in &r.needs {
                assert!(
                    need.id == "reshade" || recipe(&need.id).is_some(),
                    "{} needs {}",
                    r.id,
                    need.id
                );
            }
            if r.kind == Kind::Installer {
                assert!(r.run.is_some(), "{}", r.id);
            }
            assert_eq!(
                r.sig.is_some(),
                r.key.is_some(),
                "{}: a signature needs its key",
                r.id
            );
            if let Some(key) = &r.key {
                assert!(r.sums.is_some(), "{}: a signature signs the sums", r.id);
                assert!(
                    key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()),
                    "{}",
                    r.id
                );
            }
        }
        for id in [
            "vise",
            "vicehook",
            "viceEmotes",
            "worldsmith",
            "kerosene",
            "truekeys",
            "viper",
            "viceGarage",
            "viStance",
            "drivingOverhaul",
            "villainFps",
            "persistentCars",
            "vehicleCare",
            "vehicleUnlock",
            "phoneKit",
            "realGarages",
            "gta6Wheel",
            "wheelBridge",
            "safeExit",
            "leonidaMap",
            "czft",
        ] {
            assert!(recipe(id).is_some(), "{id}");
        }
        let czft = recipe("czft").unwrap();
        assert_eq!(czft.kind, Kind::Tool);
        assert_eq!(
            czft.run.as_ref().and_then(|r| r.file.as_deref()),
            Some("Czft.exe")
        );
        assert_eq!(czft.families(), [Family::Larp, Family::Vodka]);
        assert!(czft.plan_for(Family::Mandy).is_none());
        let hook = recipe("vicehook").unwrap();
        assert!(hook.families().contains(&Family::Mandy));
        assert!(hook.plan_for(Family::Mandy).is_some());
        assert!(recipe("safeExit")
            .unwrap()
            .plan_for(Family::Mandy)
            .is_some());
        assert_eq!(
            pick_index(
                &["Czft-v1.4.0.zip", "Source code.zip"],
                &czft.plan_for(Family::Vodka).unwrap().asset,
                &czft.skip,
                None
            ),
            Some(0)
        );
    }

    #[test]
    fn needs_come_first_in_order_and_a_loop_is_refused() {
        let table: BTreeMap<&str, Vec<Need>> = [
            ("emotes", vec![need("vise", Some("0.6.2"))]),
            ("vise", vec![]),
            ("multi", vec![need("kerosene", None)]),
            ("kerosene", vec![need("vicehook", None)]),
            ("vicehook", vec![]),
            ("a", vec![need("b", None)]),
            ("b", vec![need("a", None)]),
        ]
        .into_iter()
        .collect();
        let of = |id: &str| table.get(id).cloned();
        let order = install_order(&[need("multi", None)], &of).unwrap();
        let ids: Vec<&str> = order.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["vicehook", "kerosene", "multi"]);
        let order =
            install_order(&[need("emotes", None), need("vise", Some("0.5.0"))], &of).unwrap();
        assert_eq!(order[0], need("vise", Some("0.6.2")));
        assert_eq!(order[1].id, "emotes");
        assert_eq!(
            install_order(&[need("a", None)], &of).unwrap_err(),
            "cycle:a"
        );
        assert_eq!(
            install_order(&[need("ghost", None)], &of).unwrap_err(),
            "unknown-need:ghost"
        );
        let real = |id: &str| recipe(id).map(|r| r.needs.clone());
        let order = install_order(&[need("keroseneMulti", None)], &real).unwrap();
        assert_eq!(order.last().unwrap().id, "keroseneMulti");
        assert!(order.iter().position(|n| n.id == "kerosene").unwrap() < order.len() - 1);
    }

    fn need(id: &str, min: Option<&str>) -> Need {
        Need {
            id: id.into(),
            min: min.map(str::to_owned),
        }
    }

    #[test]
    fn versions_compare_by_their_numbers() {
        assert!(newer("v0.6.2", "0.6.1"));
        assert!(!newer("0.6.2", "v0.6.2"));
        assert!(newer("v0.13.0-alpha", "v0.11.1-alpha"));
        assert!(newer("v2026.12.16", "v2026.12.11"));
        assert!(newer("NR-v0.10.15", "NR-v0.10.9"));
        assert!(newer("p11.198", "p11.197"));
        assert!(newer("1.0.0", "1.0.0-rc.1"));
        assert!(!newer("1.0.0-rc.1", "1.0.0"));
        assert!(newer("release3", "release2"));
        assert!(newer("latest", "older"));
        assert_eq!(at_least("v0.6.2", "0.6.2"), Some(true));
        assert_eq!(at_least("0.5.9", "0.6.2"), Some(false));
        assert_eq!(at_least("found", "0.6.2"), None);
        assert_eq!(version_key("ViceHook v0.11.0 (x64)"), [0, 11, 0]);
    }

    #[test]
    fn test_versions_follow_each_other_and_end_at_the_finished_one() {
        for (latest, installed) in [
            ("v0.9.0-rc.4", "v0.8.1"),
            ("v0.9.0-rc.4", "v0.9.0-rc.3"),
            ("v0.9.0-rc.10", "v0.9.0-rc.9"),
            ("v0.9.0", "v0.9.0-rc.4"),
            ("v0.9.0-rc.1", "v0.9.0-beta.7"),
            ("v1.0.8-beta-3", "v1.0.8-beta-2"),
            ("v0.8.6-alpha.2", "v0.8.6-alpha.1"),
            ("v0.3.1-test.46", "v0.3.1-test.45"),
            ("v2026.12.19-ma.3", "v2026.12.19-ma.2"),
            ("2026-12-08.4", "2026-12-08.3"),
            ("snapshot-2026-12-01", "snapshot-2026-11-24"),
            ("v0.7.3.post1", "v0.7.3"),
            ("v0.5.0-p5", "v0.5.0-p4"),
            ("arabic-3", "arabic-2"),
        ] {
            assert!(newer(latest, installed), "{latest} after {installed}");
            assert!(!newer(installed, latest), "{installed} before {latest}");
        }
        for (one, other) in [
            ("v1.0.14", "1.0.14"),
            ("v1.0.14-windows", "v1.0.14"),
            ("dev-2026.12.16-124-6372f99", "dev-2026.12.16-124-abc1234"),
        ] {
            assert!(!newer(one, other), "{one} and {other}");
            assert!(!newer(other, one), "{other} and {one}");
        }
        for tag in ["v0.9.0-rc.4", "v1.5.0-pre.2", "v0.6.6-alpha", "0.3-beta"] {
            assert!(test_version(tag), "{tag}");
        }
        for tag in ["v0.8.1", "v0.7.3.post1", "stage21", "latest", "v2-avx2"] {
            assert!(!test_version(tag), "{tag}");
        }
    }

    #[test]
    fn asset_names_match_their_patterns() {
        assert!(glob(
            "VISE-Runner-Bundle-*-windows-x64.zip",
            "VISE-Runner-Bundle-0.6.2-windows-x64.zip"
        ));
        assert!(!glob(
            "VISE-Runner-Bundle-*-windows-x64.zip",
            "VISE-Linux-Runner-Bundle-0.6.2-linux-x64.tar.gz"
        ));
        assert!(glob("-larp.zip", "Kerosene-0.13.0-alpha-larp.zip"));
        assert!(glob("worldsmith.dll", "worldsmith.dll"));
        assert!(!glob("worldsmith.dll", "worldsmith.asi"));
        assert!(glob("sixm-mod-*.zip", "sixm-mod-p11.zip"));
        assert!(!glob("sixm-mod-*.zip", "sixm-server-p11.zip"));
        assert!(glob("a*b*c", "a-x-b-y-c"));
        assert!(!glob("a*b*c", "a-c-b"));
    }

    #[test]
    fn vise_takes_the_runner_bundle_never_the_sdk_in_the_order_github_lists_them() {
        let names = [
            "SHA256SUMS.txt",
            "VISE-Developer-SDK-0.6.2-windows-x64.zip",
            "VISE-Linux-Runner-Bundle-0.6.2-linux-x64.tar.gz",
            "VISE-Runner-Bundle-0.6.2-windows-x64.zip",
        ];
        let vise = recipe("vise").unwrap();
        for family in [Family::Larp, Family::Vodka] {
            let plan = vise.plan_for(family).unwrap();
            let at = pick_index(&names, &plan.asset, &vise.skip, None).unwrap();
            assert_eq!(names[at], "VISE-Runner-Bundle-0.6.2-windows-x64.zip");
        }
        let old = ["-windows-x64.zip".to_owned()];
        assert_eq!(
            names[pick_index(&names, &old, &[], None).unwrap()],
            "VISE-Runner-Bundle-0.6.2-windows-x64.zip",
            "even the old pattern skips the SDK now"
        );
        let hook = [
            "garage-1.1.0.zip",
            "garage-1.1.0.zip.sha256",
            "ViceHook-0.11.0-windows-x64.zip",
            "ViceHook-0.11.0-windows-x64.zip.sha256",
            "ViceHook-loader-0.11.0-x64.zip",
            "ViceHook-loader-0.11.0-x64.zip.sha256",
        ];
        let vicehook = recipe("vicehook").unwrap();
        let plan = vicehook.plan_for(Family::Vodka).unwrap();
        assert_eq!(
            hook[pick_index(&hook, &plan.asset, &vicehook.skip, None).unwrap()],
            "ViceHook-0.11.0-windows-x64.zip"
        );
        let emotes = ["VI-Emotes-v1.1.1-hotfix.zip", "VI-Emotes-v1.1.1.zip"];
        let r = recipe("viceEmotes").unwrap();
        let plan = r.plan_for(Family::Vodka).unwrap();
        assert_eq!(
            emotes[pick_index(&emotes, &plan.asset, &r.skip, None).unwrap()],
            "VI-Emotes-v1.1.1.zip"
        );
        let emotes = [
            "VI-Emotes-v1.2.1-hotfix.zip",
            "VI-Emotes-v1.2-update.zip",
            "VI-Emotes-v1.2.1.zip",
        ];
        assert_eq!(
            emotes[pick_index(&emotes, &plan.asset, &r.skip, None).unwrap()],
            "VI-Emotes-v1.2.1.zip"
        );
        assert!(r.keeps("plugins/vi-emotes-pose.ini"));
        assert!(r.keeps("scripts/.data/vi_emotes.json"));
    }

    #[test]
    fn car_mods_take_their_own_release_file() {
        let pick = |id: &str, family: Family, names: &[&'static str]| {
            let r = recipe(id).unwrap();
            let plan = r.plan_for(family).unwrap();
            pick_index(names, &plan.asset, &r.skip, None).map(|at| names[at])
        };
        let hook = [
            "garage-1.2.0.zip",
            "garage-1.2.0.zip.sha256",
            "ViceHook-0.21.1-windows-x64.zip",
            "ViceHook-0.21.1-windows-x64.zip.sha256",
            "ViceHook-loader-0.21.1-x64.zip",
            "vicehook-0.21.1.vsix",
        ];
        assert_eq!(
            pick("viceGarage", Family::Victory, &hook),
            Some("garage-1.2.0.zip")
        );
        assert_eq!(
            pick("vicehook", Family::Victory, &hook),
            Some("ViceHook-0.21.1-windows-x64.zip")
        );
        assert_eq!(
            recipe_for("https://github.com/0x000NULL/vicehook")
                .unwrap()
                .id,
            "vicehook",
            "a library card for ViceHook's page stays ViceHook"
        );
        let villain = [
            "SHA256SUMS.txt",
            "Villain-FPV-v1.5.2-linux-x64.tar.gz",
            "Villain-FPV-v1.5.2-windows-x64.zip",
            "villain_fpv.dll",
            "villain_fpv.so",
        ];
        assert_eq!(
            pick("villainFps", Family::Larp, &villain),
            Some("villain_fpv.dll")
        );
        let stance = [
            "VI-Stance-v0.8.2-alpha.1-phone-addon.zip",
            "VI-Stance-v0.8.2-alpha.1-windows-x64.zip",
            "SHA256SUMS.txt",
        ];
        assert_eq!(
            pick("viStance", Family::Vodka, &stance),
            Some("VI-Stance-v0.8.2-alpha.1-windows-x64.zip")
        );
        assert!(recipe("viStance").unwrap().pre);
        assert!(!recipe("vicehook").unwrap().pre);
        let kit = [
            "dazacode.phone-kit-0.3.0.zip",
            "dazacode.phone-vi-menu-0.3.0.zip",
            "dazacode.phone-wallet-0.3.0.zip",
            "SHA256SUMS.txt",
        ];
        assert_eq!(
            pick("phoneKit", Family::Vodka, &kit),
            Some("dazacode.phone-kit-0.3.0.zip")
        );
        assert_eq!(
            pick("gta6Wheel", Family::Vodka, &["gta6_wheel.dll", "README.md"]),
            Some("gta6_wheel.dll")
        );
        let cars = ["PersistentCars-v1.0.0.zip", "SHA256SUMS-cars-v1.0.0.txt"];
        assert_eq!(
            pick("persistentCars", Family::Darner, &cars),
            Some("PersistentCars-v1.0.0.zip")
        );
        let sums = ["SHA256SUMS-*.txt".to_owned()];
        assert_eq!(pick_index(&cars, &sums, &[], None), Some(1));
        let order = install_order(
            &[Need {
                id: "realGarages".into(),
                min: None,
            }],
            &|id: &str| recipe(id).map(|r| r.needs.clone()),
        )
        .unwrap();
        let ids: Vec<&str> = order.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["vise", "phoneKit", "realGarages"]);
        assert_eq!(order[0].min.as_deref(), Some("0.6.0"));
        assert!(recipe("vehicleCare")
            .unwrap()
            .keeps("mods/vehicle-care.ini"));
        let map = recipe("leonidaMap").unwrap();
        assert!(map.keeps("mods/LeonidaMap/progress.json"));
        assert!(!map.keeps("mods/LeonidaMap/data/calibration.json"));
        assert!(recipe("wheelBridge").unwrap().keeps("WheelBridge.ini"));
    }

    #[test]
    fn a_ports_own_build_is_preferred_then_a_plain_one_then_a_kin() {
        let generic: Vec<String> = ["*.zip", "*.asi", "*.dll"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let riptide = [
            "Riptide-larp.zip",
            "Riptide-vodka.zip",
            "Riptide-darner.zip",
        ];
        let at = |names: &[&str], f| {
            pick_index(names, &generic, &[], Some(f)).map(|i| names[i].to_owned())
        };
        assert_eq!(
            at(&riptide, Family::Vodka).as_deref(),
            Some("Riptide-vodka.zip")
        );
        assert_eq!(
            at(&riptide, Family::Larp).as_deref(),
            Some("Riptide-larp.zip")
        );
        assert_eq!(
            at(&riptide, Family::Darner).as_deref(),
            Some("Riptide-darner.zip")
        );
        assert_eq!(
            at(&riptide, Family::Victory).as_deref(),
            Some("Riptide-darner.zip")
        );
        let kerosene = [
            "Kerosene-0.13.0-alpha-larp.zip",
            "Kerosene-0.13.0-alpha-victory-darner.zip",
        ];
        assert_eq!(
            at(&kerosene, Family::Vodka).as_deref(),
            Some("Kerosene-0.13.0-alpha-larp.zip")
        );
        let mixed = ["Mod-source.zip", "Mod.asi", "Mod-v2.zip", "Mod-debug.zip"];
        assert_eq!(at(&mixed, Family::Larp).as_deref(), Some("Mod-v2.zip"));
        let store = [
            "control_lab.zip",
            "home_panel.zip",
            "iFruit-Devkit.zip",
            "ifruit_store.dll",
            "SHA256SUMS.txt",
        ];
        let order = pick_all(
            &store,
            &generic,
            &[],
            Some(Family::Larp),
            Some("iFruit-Store"),
        );
        assert_eq!(
            store[order[0]], "ifruit_store.dll",
            "the file named after the mod comes first"
        );
        assert_eq!(order.len(), 4);
        let ghst = [
            "ghst-previews.zip",
            "ghst-trainer-v0.5.9.zip",
            "ghst-trainer.dll",
        ];
        let order = pick_all(
            &ghst,
            &generic,
            &[],
            Some(Family::Vodka),
            Some("ghst-trainer"),
        );
        assert_eq!(
            order.iter().map(|i| ghst[*i]).collect::<Vec<_>>(),
            [
                "ghst-trainer-v0.5.9.zip",
                "ghst-trainer.dll",
                "ghst-previews.zip"
            ]
        );
        let only_mac = ["Mod-macos-arm64.zip"];
        assert_eq!(at(&only_mac, Family::Larp), None);
        assert!(names_family("worldsmith-larp2.zip", Family::Larp));
        assert!(!names_family("larping.zip", Family::Larp));
    }

    #[test]
    fn repos_on_known_forges_are_read_and_others_refused() {
        assert_eq!(
            host_of("https://github.com/letilav0/VISE"),
            Some(Host::GitHub("letilav0/VISE".into()))
        );
        assert_eq!(
            host_of("https://git.gtahub.st/WorldSmith/WorldSmithTrainerVI.git"),
            Some(Host::Gitea(
                "https://git.gtahub.st".into(),
                "WorldSmith/WorldSmithTrainerVI".into()
            ))
        );
        assert_eq!(
            host_of("https://gitlab.com/derksniff/gta6-sprint"),
            Some(Host::GitLab("derksniff/gta6-sprint".into()))
        );
        assert_eq!(host_of("http://github.com/a/b"), None);
        assert_eq!(host_of("https://github.com/a/b/tree/main/x"), None);
        assert_eq!(host_of("https://evil.example/a/b"), None);
        assert_eq!(host_of("https://github.com/../b"), None);
    }

    #[test]
    fn taken_down_and_blocked_repos_are_known() {
        assert!(gone("https://github.com/larpcity/larp"));
        assert!(gone("https://github.com/tyr0nsur/Darner/"));
        assert!(!gone("https://github.com/skuza-oss/vodka"));
        assert!(!gone("https://github.com/t-gone/fork"));
        mark_gone("https://github.com/t-gone/fork");
        assert!(gone("https://GitHub.com/t-gone/fork.git"));
        assert_eq!(
            blocked("https://github.com/ultimatejeeves/vodka-tube"),
            Some("patch_exe")
        );
        assert_eq!(blocked("https://github.com/ACDevkit/Kerosene"), None);
    }

    #[test]
    fn needs_are_read_from_the_curated_words() {
        let ids = |text: &str| -> Vec<(String, Option<String>)> {
            needs_in_text(text)
                .into_iter()
                .map(|n| (n.id, n.min))
                .collect()
        };
        assert_eq!(
            ids("ViceHook 0.9.0+"),
            [("vicehook".into(), Some("0.9.0".into()))]
        );
        assert_eq!(
            ids("VISE 0.5.0+ (vise_core.dll next to vodka.exe)"),
            [("vise".into(), Some("0.5.0".into()))]
        );
        assert_eq!(ids("ViceHook (included in the zip)"), []);
        assert_eq!(ids("Nothing else (VISE is in the download)"), []);
        assert_eq!(
            ids("Windows 10/11; No ViceHook, Kerosene or VC++ runtime needed."),
            []
        );
        assert_eq!(
            ids("Ultimate ASI Loader x64 or VISE; the Spotify desktop app"),
            []
        );
        assert_eq!(ids("ScriptHook VI, or VISE 0.3.2+ (host ABI 1.1)"), []);
        assert_eq!(
            ids("ViceHook 0.3.2+ and Kerosene 0.10.1+"),
            [("vicehook".into(), Some("0.3.2".into()))]
        );
        assert_eq!(ids("VISE"), [("vise".into(), None)]);
        assert_eq!(ids("vise-luau plugin"), []);
    }
}
