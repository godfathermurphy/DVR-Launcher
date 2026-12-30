use crate::dvr_mod_install::{
    self as inst, at, read_manifest, save, store, Asset, Family, Installed, Job, Port,
};
use crate::dvr_mod_recipes::{self as book, Dest, Kind, Need, Recipe};
use crate::dvr_mod_route::{self as route, Entry, Placed};
use crate::notify::Ctx;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub(crate) const MAX_DOWNLOAD: u64 = 2 << 30;
const MAX_EXPANDED: u64 = 6 << 30;
const MAX_SCAN: u64 = 64 << 20;
const UPDATE_EVERY: u64 = 3 * 60 * 60;
const RETRY_AFTER: u64 = 20 * 60;
const LOOKUP_KEPT: Duration = Duration::from_secs(10 * 60);
const MAX_NOTES: usize = 6000;
const GENERIC: &[&str] = &["*.zip", "*.asi", "*.dll", "*.luau", "*.addon64", "*.exe"];
const CONFIG_KEEP: &[&str] = &["ini", "json", "cfg", "toml", "yaml", "yml"];

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Direct {
    pub url: String,
    pub sha256: String,
    pub file: String,
}

#[derive(Clone, Debug)]
pub(crate) enum Target {
    Recipe(&'static Recipe),
    Library {
        source: String,
        direct: Option<Direct>,
        needs: Vec<Need>,
    },
}

impl Target {
    pub(crate) fn id(&self) -> String {
        match self {
            Target::Recipe(r) => r.id.clone(),
            Target::Library { source, .. } => library_id(source),
        }
    }

    pub(crate) fn source(&self) -> &str {
        match self {
            Target::Recipe(r) => &r.repo,
            Target::Library { source, .. } => source,
        }
    }

    fn recipe(&self) -> Option<&'static Recipe> {
        match self {
            Target::Recipe(r) => Some(r),
            Target::Library { .. } => None,
        }
    }
}

pub(crate) fn library_id(source: &str) -> String {
    let key = crate::dvr_mods::url_key(source);
    let mut out = String::from("lib-");
    let mut dash = false;
    for c in key.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            dash = false;
        } else if !dash {
            out.push('-');
            dash = true;
        }
    }
    out.truncate(120);
    out.trim_end_matches('-').to_owned()
}

fn plain_direct(d: &Direct) -> bool {
    d.url.starts_with("https://viper-mods.com/")
        && d.sha256.len() == 64
        && d.sha256.chars().all(|c| c.is_ascii_hexdigit())
        && inst::plain_file_name(&d.file)
        && d.file.to_ascii_lowercase().ends_with(".dll")
}

#[cfg(test)]
pub(crate) fn target_for(
    source: &str,
    direct: Option<Direct>,
    needs_text: Option<&str>,
) -> Result<Target, String> {
    target_with(source, direct, needs_text, &[])
}

pub(crate) fn target_with(
    source: &str,
    direct: Option<Direct>,
    needs_text: Option<&str>,
    deps: &[String],
) -> Result<Target, String> {
    let target = target_from_text(source, direct, needs_text)?;
    Ok(match target {
        Target::Library {
            source,
            direct,
            mut needs,
        } => {
            for id in deps {
                let known = id == "reshade" || book::recipe(id).is_some();
                if known && !needs.iter().any(|n| &n.id == id) {
                    needs.push(Need {
                        id: id.clone(),
                        min: None,
                    });
                }
            }
            Target::Library {
                source,
                direct,
                needs,
            }
        }
        recipe => recipe,
    })
}

fn target_from_text(
    source: &str,
    direct: Option<Direct>,
    needs_text: Option<&str>,
) -> Result<Target, String> {
    if let Some(r) = book::recipe_for(source) {
        return Ok(Target::Recipe(r));
    }
    if let Some(why) = book::blocked(source) {
        return Err(format!("blocked:{why}"));
    }
    if book::gone(source) {
        return Err("gone".into());
    }
    let direct = direct.filter(plain_direct);
    if direct.is_none() && book::host_of(source).is_none() {
        return Err("nohost".into());
    }
    let mut needs = needs_text.map(book::needs_in_text).unwrap_or_default();
    if direct.is_some() && !needs.iter().any(|n| n.id == "viper") {
        needs.push(Need {
            id: "viper".into(),
            min: None,
        });
    }
    Ok(Target::Library {
        source: source.trim().to_owned(),
        direct,
        needs,
    })
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct Progress {
    pub phase: &'static str,
    pub done: u64,
    pub total: u64,
    pub dep: Option<String>,
    pub file: Option<String>,
    pub speed: Option<u64>,
    pub left: Option<u64>,
}

struct Rate {
    file: String,
    sample: (Instant, u64),
    speed: Option<f64>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub(crate) struct Preview {
    pub tag: String,
    pub kind: Kind,
    pub files: Vec<(Dest, String)>,
    pub more: usize,
    pub left_out: usize,
    pub deps: Vec<String>,
    pub run: Option<String>,
    pub size: Option<u64>,
    pub notes: String,
}

#[derive(Clone)]
struct Fetch {
    name: String,
    urls: Vec<String>,
    size: Option<u64>,
    sha: Option<String>,
}

#[derive(Clone)]
struct Prepared {
    target: Target,
    port: Port,
    id: String,
    tag: String,
    notes: String,
    date: Option<String>,
    kind: Kind,
    main: Fetch,
    extra: Vec<Fetch>,
    remote: Option<Vec<Entry>>,
    local: Option<(PathBuf, String)>,
    needs: Vec<Need>,
    replace: bool,
}

static PROGRESS: Mutex<BTreeMap<String, Progress>> = Mutex::new(BTreeMap::new());
static RATES: Mutex<BTreeMap<String, Rate>> = Mutex::new(BTreeMap::new());
static PENDING: Mutex<BTreeMap<String, Prepared>> = Mutex::new(BTreeMap::new());

pub(crate) fn progress_of(key: &str) -> Option<Progress> {
    PROGRESS.lock().unwrap().get(key).cloned()
}

pub(crate) fn set_progress(
    key: &str,
    phase: &'static str,
    done: u64,
    total: u64,
    dep: Option<&str>,
) {
    RATES.lock().unwrap().remove(key);
    PROGRESS.lock().unwrap().insert(
        key.to_owned(),
        Progress {
            phase,
            done,
            total,
            dep: dep.map(str::to_owned),
            file: None,
            speed: None,
            left: None,
        },
    );
}

fn pace(rate: &mut Rate, now: Instant, done: u64, total: u64) -> (Option<u64>, Option<u64>) {
    let seconds = now.duration_since(rate.sample.0).as_secs_f64();
    if seconds >= 1.0 && done >= rate.sample.1 {
        let fresh = (done - rate.sample.1) as f64 / seconds;
        rate.speed = Some(rate.speed.map_or(fresh, |old| old * 0.6 + fresh * 0.4));
        rate.sample = (now, done);
    }
    let speed = rate.speed.filter(|s| *s >= 1.0);
    let left = speed
        .filter(|_| total > done)
        .map(|s| ((total - done) as f64 / s).ceil() as u64);
    (speed.map(|s| s as u64), left)
}

pub(crate) fn set_download(key: &str, file: &str, done: u64, total: u64, dep: Option<&str>) {
    let now = Instant::now();
    let (speed, left) = {
        let mut rates = RATES.lock().unwrap();
        let rate = rates.entry(key.to_owned()).or_insert_with(|| Rate {
            file: file.to_owned(),
            sample: (now, done),
            speed: None,
        });
        if rate.file != file || done < rate.sample.1 {
            *rate = Rate {
                file: file.to_owned(),
                sample: (now, done),
                speed: None,
            };
        }
        pace(rate, now, done, total)
    };
    PROGRESS.lock().unwrap().insert(
        key.to_owned(),
        Progress {
            phase: "download",
            done,
            total,
            dep: dep.map(str::to_owned),
            file: Some(file.to_owned()),
            speed,
            left,
        },
    );
}

pub(crate) fn clear_progress(key: &str) {
    RATES.lock().unwrap().remove(key);
    PROGRESS.lock().unwrap().remove(key);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Step {
    Install,
    Replace,
    Confirm,
    Cancel,
    Remove,
    Rollback,
    On,
    Off,
    Open,
}

pub(crate) fn job_key(port_key: &str, id: &str) -> String {
    format!("{port_key}/{id}")
}

pub(crate) fn run(target: Target, port: Port, step: Step, ctx: &Ctx) -> Result<(), String> {
    let id = target.id();
    let key = job_key(&port.key(), &id);
    match step {
        Step::Cancel => {
            PENDING.lock().unwrap().remove(&key);
            inst::JOBS.lock().unwrap().remove(&key);
            ctx.request_repaint();
            return Ok(());
        }
        Step::On | Step::Off => {
            set_on(&id, &port, step == Step::On)?;
            ctx.request_repaint();
            return Ok(());
        }
        Step::Open => return inst::open_tool(&id, &port),
        _ => {}
    }
    if let Some(r) = target.recipe() {
        if step != Step::Remove
            && read_manifest(&port.key(), &r.id).is_none()
            && inst::found_in_place(r, &port).is_some()
        {
            return Err(msg_str!(
                "Another tool installed this mod on this port, so DVR leaves it as it is. Change or remove it with that tool."
            )
            .into());
        }
    }
    let pending = if step == Step::Confirm {
        Some(
            PENDING
                .lock()
                .unwrap()
                .remove(&key)
                .ok_or("Nothing is waiting to be installed.")?,
        )
    } else {
        None
    };
    {
        let mut jobs = inst::JOBS.lock().unwrap();
        if matches!(jobs.get(&key), Some(Job::Running)) {
            return Ok(());
        }
        jobs.insert(key.clone(), Job::Running);
    }
    inst::NOTES.lock().unwrap().remove(&key);
    ctx.request_repaint();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let painter = ctx.clone();
        let result = match step {
            Step::Remove => uninstall(&id, &port).map(|()| None),
            Step::Rollback => rollback(&id, &port).map(|()| None),
            Step::Confirm => match pending {
                Some(p) => finish(p, &key, &painter),
                None => Err("Nothing is waiting to be installed.".into()),
            },
            _ => begin(target, port, &key, step == Step::Replace, &painter),
        };
        clear_progress(&key);
        let job = match result {
            Ok(None) => Job::Done,
            Ok(Some(preview)) => Job::Ready { preview },
            Err(error) => Job::Failed {
                error: crate::report::scrub(&error, &[]),
            },
        };
        inst::JOBS.lock().unwrap().insert(key, job);
        ctx.request_repaint();
    });
    Ok(())
}

fn begin(
    target: Target,
    port: Port,
    key: &str,
    replace: bool,
    ctx: &Ctx,
) -> Result<Option<Preview>, String> {
    if !cfg!(windows) {
        return Err("windows".into());
    }
    set_progress(key, "check", 0, 0, None);
    let mut prepared = prepare(&target, &port)?;
    prepared.replace = replace;
    let updating = read_manifest(&port.key(), &prepared.id).is_some();
    let ask = !updating
        && match &target {
            Target::Recipe(r) => r.kind == Kind::Installer,
            Target::Library { .. } => true,
        };
    if ask {
        let mut prepared = prepared;
        if prepared.target.recipe().is_none()
            && is_zip(&prepared.main.name)
            && prepared.remote.is_none()
        {
            let work = download_dir(&port.key()).join(&prepared.id);
            let _ = fs::remove_dir_all(&work);
            let (path, sha) = fetch_to(&prepared.main, &work, key, None)?;
            let entries = route::list_local(&path)?;
            prepared.kind = route::zip(&entries, port.family)?.kind;
            prepared.remote = Some(entries);
            prepared.local = Some((path, sha));
        }
        let preview = preview(&prepared)?;
        PENDING.lock().unwrap().insert(key.to_owned(), prepared);
        return Ok(Some(preview));
    }
    finish(prepared, key, ctx)
}

fn prepare(target: &Target, port: &Port) -> Result<Prepared, String> {
    let family = port.family;
    if let Target::Library {
        direct: Some(direct),
        needs,
        ..
    } = target
    {
        return Ok(Prepared {
            target: target.clone(),
            port: port.clone(),
            id: target.id(),
            tag: version_in_url(&direct.url).unwrap_or_else(|| "store".into()),
            notes: String::new(),
            date: None,
            kind: Kind::Files,
            main: Fetch {
                name: direct.file.clone(),
                urls: vec![direct.url.clone()],
                size: None,
                sha: Some(direct.sha256.to_ascii_lowercase()),
            },
            extra: Vec::new(),
            remote: None,
            local: None,
            needs: needs.clone(),
            replace: false,
        });
    }
    let recipe = target.recipe();
    if let Some(r) = recipe {
        if r.nvidia_only && !port.nvidia {
            return Err("nvidia".into());
        }
        if let Some(min) = r.port_min.get(&family) {
            if !port.tequila() {
                if let Some(have) = &port.version {
                    if book::at_least(have, min) == Some(false) {
                        return Err(format!("port-min:{min}"));
                    }
                }
            }
        }
    }
    let host = book::host_of(target.source()).ok_or("nohost")?;
    let release = match inst::newest(&host, recipe.is_some_and(|r| r.pre)) {
        Ok(release) => release,
        Err(error) if error == "gone" => {
            book::mark_gone(target.source());
            return Err(error);
        }
        Err(error) => return Err(error),
    };
    let names: Vec<&str> = release.assets.iter().map(|a| a.name.as_str()).collect();
    let mut listed: Option<(Option<Vec<Entry>>, Kind)> = None;
    let (at, kind, extra_names, needs) = match recipe {
        Some(r) => {
            let plan = r.plan_for(family).ok_or("family")?;
            let at = book::pick_index(&names, &plan.asset, &r.skip, None)
                .ok_or_else(|| format!("noasset:{}", release.tag_name))?;
            let extra: Vec<String> = plan.places.iter().filter_map(|p| p.asset.clone()).collect();
            (at, r.kind, extra, r.needs.clone())
        }
        None => {
            let patterns: Vec<String> = GENERIC.iter().map(|s| (*s).to_owned()).collect();
            let repo_name = target.source().trim_end_matches('/').rsplit('/').next();
            let mut last = format!("noasset:{}", release.tag_name);
            let mut chosen = None;
            for at in book::pick_all(&names, &patterns, &[], Some(family), repo_name) {
                let a = &release.assets[at];
                if !inst::plain_file_name(&a.name) {
                    continue;
                }
                let remote = if is_zip(&a.name) && a.size > 0 {
                    route::list_remote(&inst::sources(&host, a), a.size)
                } else {
                    None
                };
                match generic_route(&a.name, remote.as_deref(), family) {
                    Ok(found) => {
                        listed = Some((remote, found.map_or(Kind::Files, |r| r.kind)));
                        chosen = Some(at);
                        break;
                    }
                    Err(error) => last = error,
                }
            }
            let at = chosen.ok_or(last)?;
            let needs = match target {
                Target::Library { needs, .. } => needs.clone(),
                Target::Recipe(_) => Vec::new(),
            };
            (at, Kind::Files, Vec::new(), needs)
        }
    };
    let asset = &release.assets[at];
    if !inst::plain_file_name(&asset.name) {
        return Err(format!(
            "the release file {:?} is not a plain file name: nothing was installed",
            asset.name
        ));
    }
    let sums = recipe.and_then(|r| r.sums.as_deref());
    let signed = match recipe
        .and_then(|r| Some((r.sums.as_deref()?, r.sig.as_deref()?, r.key.as_deref()?)))
    {
        Some((sums, sig, key)) => Some(inst::signed_sums(&host, &release, sums, sig, key)?),
        None => None,
    };
    let fetch = |a: &Asset| -> Result<Fetch, String> {
        Ok(Fetch {
            name: a.name.clone(),
            urls: inst::sources(&host, a),
            size: (a.size > 0).then_some(a.size),
            sha: match &signed {
                Some(list) => Some(inst::signed_sha(list, &a.name)?),
                None => inst::expected_sha(&host, &release, a, sums),
            },
        })
    };
    let main = fetch(asset)?;
    let mut extra = Vec::new();
    for name in extra_names {
        if let Some(a) = release
            .assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(&name))
        {
            if inst::plain_file_name(&a.name) {
                extra.push(fetch(a)?);
            }
        }
    }
    let (remote, kind) = listed.unwrap_or((None, kind));
    Ok(Prepared {
        target: target.clone(),
        port: port.clone(),
        id: target.id(),
        tag: release.tag_name.clone(),
        notes: plain_notes(release.body.as_deref().unwrap_or_default()),
        date: release.published_at.clone(),
        kind,
        main,
        extra,
        remote,
        local: None,
        needs,
        replace: false,
    })
}

fn version_in_url(url: &str) -> Option<String> {
    let (_, query) = url.split_once("?v=")?;
    let v: String = query
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        .collect();
    (!v.is_empty()).then_some(v)
}

fn is_zip(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".zip")
}

fn generic_route(
    name: &str,
    entries: Option<&[Entry]>,
    family: Family,
) -> Result<Option<route::Route>, String> {
    if is_zip(name) {
        match entries {
            Some(list) => route::zip(list, family).map(Some),
            None => Ok(None),
        }
    } else {
        route::raw(name, family).map(Some)
    }
}

pub(crate) fn plain_notes(body: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in body.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("\r\n", "\n");
    let mut lines: Vec<&str> = Vec::new();
    for line in out.lines() {
        let blank = line.trim().is_empty();
        if blank && lines.last().is_none_or(|l| l.trim().is_empty()) {
            continue;
        }
        lines.push(line.trim_end());
    }
    let mut text = lines.join("\n").trim().to_owned();
    if text.chars().count() > MAX_NOTES {
        text = text.chars().take(MAX_NOTES).collect::<String>() + "…";
    }
    text
}

#[derive(Clone, Debug, PartialEq)]
enum From {
    Entry(String),
    Main,
    Extra(String),
}

type Writes = Vec<(PathBuf, From)>;

fn dest_dir(port: &Port, to: Dest, sub: Option<&str>) -> Result<PathBuf, String> {
    let base = port.dir(to).ok_or_else(|| match to {
        Dest::Game => "game".to_string(),
        _ => "The port's folder is not known.".to_string(),
    })?;
    Ok(match sub {
        Some(sub) => at(&base, sub),
        None => base,
    })
}

fn stripped(name: &str, strip_top: bool) -> Option<String> {
    let name = name.replace('\\', "/");
    if name.ends_with('/') {
        return None;
    }
    if strip_top {
        name.split_once('/').map(|(_, rest)| rest.to_owned())
    } else {
        Some(name)
    }
}

fn layout(p: &Prepared, entries: &[Entry]) -> Result<(Writes, Vec<String>, Vec<Need>), String> {
    let port = &p.port;
    let mut out: Writes = Vec::new();
    if let Target::Library {
        direct: Some(direct),
        ..
    } = &p.target
    {
        let dir = dest_dir(port, Dest::Viper, Some("mods"))?;
        out.push((dir.join(&direct.file), From::Main));
        return Ok((out, Vec::new(), Vec::new()));
    }
    match p.target.recipe() {
        Some(r) if r.kind == Kind::Files => {
            let plan = r.plan_for(port.family).ok_or("family")?;
            let mut names: Vec<(String, String)> = entries
                .iter()
                .filter_map(|e| stripped(&e.name, r.strip_top).map(|s| (e.name.clone(), s)))
                .collect();
            if !r.strip_top && !fits(plan, &names) {
                if let Some(inner) = one_top(&names) {
                    names = inner;
                }
            }
            let native = port.family.native_loader();
            let mut handed = Vec::new();
            for place in &plan.places {
                if place.starts_vicehook && native {
                    continue;
                }
                let base = dest_dir(port, place.to, place.sub.as_deref())?;
                if place.raw {
                    let name = place
                        .rename
                        .clone()
                        .unwrap_or_else(|| place.asset.clone().unwrap_or(p.main.name.clone()));
                    match &place.asset {
                        Some(asset) => {
                            if p.extra.iter().any(|f| f.name.eq_ignore_ascii_case(asset)) {
                                out.push((at(&base, &name), From::Extra(asset.clone())));
                            } else if !place.optional {
                                return Err(format!("{asset} is missing from the release"));
                            }
                        }
                        None => out.push((at(&base, &name), From::Main)),
                    }
                } else if let Some(file) = &place.file {
                    match names.iter().find(|(_, n)| n.eq_ignore_ascii_case(file)) {
                        Some((orig, _)) => {
                            let name = place.rename.clone().unwrap_or_else(|| {
                                file.rsplit('/').next().unwrap_or(file).to_owned()
                            });
                            out.push((at(&base, &name), From::Entry(orig.clone())));
                        }
                        None if place.optional => {}
                        None => return Err(format!("{file} is missing from the download")),
                    }
                } else if let Some(prefix) = &place.folder {
                    let lower = prefix.to_ascii_lowercase();
                    let only = place.only.as_deref().map(str::to_ascii_lowercase);
                    let mut any = false;
                    for (orig, name) in &names {
                        let name_lower = name.to_ascii_lowercase();
                        if !name_lower.starts_with(&lower) {
                            continue;
                        }
                        if only.as_deref().is_some_and(|o| !name_lower.starts_with(o)) {
                            continue;
                        }
                        let rel = if place.keep_prefix {
                            name.as_str()
                        } else {
                            &name[prefix.len()..]
                        };
                        let rel = inst::safe_rel(rel)
                            .ok_or_else(|| format!("unsafe path in the download: {name}"))?;
                        if r.id != "vicehook" && place.to == Dest::Mods && vicehook_part(&rel) {
                            handed.push(name.clone());
                            any = true;
                            continue;
                        }
                        out.push((base.join(rel), From::Entry(orig.clone())));
                        any = true;
                    }
                    if !any && !place.optional {
                        return Err(format!("{prefix} is missing from the download"));
                    }
                }
            }
            let needs = if handed.is_empty() {
                Vec::new()
            } else {
                vec![Need {
                    id: "vicehook".into(),
                    min: None,
                }]
            };
            Ok((out, Vec::new(), needs))
        }
        Some(_) => Ok((out, Vec::new(), Vec::new())),
        None => {
            let found = if is_zip(&p.main.name) {
                route::zip(entries, port.family)?
            } else {
                route::raw(&p.main.name, port.family)?
            };
            if found.kind != Kind::Files {
                return Ok((out, found.dropped, found.needs));
            }
            for Placed { from, to, rel } in &found.places {
                let base = dest_dir(port, *to, None)?;
                let rel = inst::safe_rel(rel).ok_or_else(|| format!("unsafe path: {rel}"))?;
                let source = match from {
                    Some(name) => From::Entry(name.clone()),
                    None => From::Main,
                };
                out.push((base.join(rel), source));
            }
            Ok((out, found.dropped, found.needs))
        }
    }
}

fn fits(plan: &book::Plan, names: &[(String, String)]) -> bool {
    plan.places
        .iter()
        .filter(|place| !place.optional && !place.raw)
        .all(|place| {
            if let Some(file) = &place.file {
                names.iter().any(|(_, n)| n.eq_ignore_ascii_case(file))
            } else if let Some(prefix) = &place.folder {
                let lower = prefix.to_ascii_lowercase();
                names
                    .iter()
                    .any(|(_, n)| n.to_ascii_lowercase().starts_with(&lower))
            } else {
                true
            }
        })
}

fn one_top(names: &[(String, String)]) -> Option<Vec<(String, String)>> {
    let top = names.first()?.1.split_once('/')?.0.to_owned();
    names
        .iter()
        .map(|(orig, name)| {
            let (head, rest) = name.split_once('/')?;
            (head == top && !rest.is_empty()).then(|| (orig.clone(), rest.to_owned()))
        })
        .collect()
}

fn vicehook_part(rel: &Path) -> bool {
    rel.components().count() == 1
        && rel.file_name().is_some_and(|n| {
            let n = n.to_string_lossy();
            n.eq_ignore_ascii_case("ViceHook.dll") || n.eq_ignore_ascii_case("ViceMenu.asi")
        })
}

fn label(port: &Port, path: &Path) -> (Dest, String) {
    for to in [Dest::Mods, Dest::Viper, Dest::Game, Dest::Exe, Dest::Root] {
        if let Some(base) = port.dir(to) {
            if let Ok(rel) = path.strip_prefix(&base) {
                return (to, rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    (
        Dest::Root,
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
    )
}

fn preview(p: &Prepared) -> Result<Preview, String> {
    let entries = p.remote.clone().unwrap_or_default();
    let known = !is_zip(&p.main.name) || p.remote.is_some() || p.target.recipe().is_some();
    let (writes, dropped, found_needs) = if known {
        layout(p, &entries)?
    } else {
        (Vec::new(), Vec::new(), Vec::new())
    };
    let mut needs = p.needs.clone();
    for n in found_needs {
        if !needs.iter().any(|m| m.id == n.id) {
            needs.push(n);
        }
    }
    let deps = missing_needs(&needs, &p.port)?;
    let shown = 14;
    let files: Vec<(Dest, String)> = writes
        .iter()
        .take(shown)
        .map(|(path, _)| label(&p.port, path))
        .collect();
    let run = match p.kind {
        Kind::Files => None,
        _ => Some(run_name(p, &entries)),
    };
    Ok(Preview {
        tag: p.tag.clone(),
        kind: p.kind,
        more: writes.len().saturating_sub(shown),
        left_out: dropped.len(),
        files,
        deps,
        run,
        size: p.main.size,
        notes: p.notes.clone(),
    })
}

fn run_name(p: &Prepared, entries: &[Entry]) -> String {
    if let Some(file) = p
        .target
        .recipe()
        .and_then(|r| r.run.as_ref())
        .and_then(|r| r.file.clone())
    {
        return file;
    }
    if is_zip(&p.main.name) {
        if let Ok(found) = route::zip(entries, p.port.family) {
            if let Some(run) = found.run {
                return run.rsplit('/').next().unwrap_or(&run).to_owned();
            }
        }
    }
    p.main.name.clone()
}

pub(crate) fn missing_needs(needs: &[Need], port: &Port) -> Result<Vec<String>, String> {
    let order = book::install_order(needs, &needs_of)?;
    Ok(order
        .into_iter()
        .filter(|n| match have(&n.id, port) {
            Have::Missing => true,
            Have::Ours(tag) => n
                .min
                .as_deref()
                .is_some_and(|m| book::at_least(&tag, m) == Some(false)),
            Have::Theirs(_) => false,
        })
        .map(|n| n.id)
        .collect())
}

fn needs_of(id: &str) -> Option<Vec<Need>> {
    if id == "reshade" {
        return Some(Vec::new());
    }
    book::recipe(id).map(|r| r.needs.clone())
}

#[derive(Debug, PartialEq)]
enum Have {
    Ours(String),
    Theirs(Option<String>),
    Missing,
}

fn have(id: &str, port: &Port) -> Have {
    if id == "reshade" {
        return if port.reshade_ready {
            Have::Theirs(None)
        } else {
            Have::Missing
        };
    }
    if let Some(m) = read_manifest(&port.key(), id) {
        return Have::Ours(m.tag);
    }
    let Some(r) = book::recipe(id) else {
        return Have::Missing;
    };
    match inst::found_in_place(r, port) {
        Some(found) => Have::Theirs(found.version),
        None => Have::Missing,
    }
}

pub(crate) fn ensure_needs(
    needs: &[Need],
    port: &Port,
    key: &str,
    ctx: &Ctx,
) -> Result<(), String> {
    if needs.is_empty() {
        return Ok(());
    }
    let order = book::install_order(needs, &needs_of)?;
    for need in order {
        let min = need.min.as_deref();
        let todo = match have(&need.id, port) {
            Have::Ours(tag) => min.is_some_and(|m| book::at_least(&tag, m) == Some(false)),
            Have::Theirs(version) => {
                if let (Some(v), Some(m)) = (version.as_deref(), min) {
                    if book::at_least(v, m) == Some(false) {
                        return Err(format!("needs:{}:{m}", need.id));
                    }
                }
                false
            }
            Have::Missing => true,
        };
        if !todo {
            continue;
        }
        if need.id == "reshade" {
            return Err("needs:reshade".into());
        }
        let r = book::recipe(&need.id).ok_or_else(|| format!("needs:{}", need.id))?;
        if !r.families().contains(&port.family) {
            return Err(format!("needs:{}", need.id));
        }
        set_progress(key, "dep", 0, 0, Some(&r.id));
        let prepared = prepare(&Target::Recipe(r), port)?;
        install_prepared(prepared, key, Some(&r.id), ctx)?;
        if let Some(m) = min {
            if let Have::Ours(tag) = have(&need.id, port) {
                if book::at_least(&tag, m) == Some(false) {
                    return Err(format!("needs:{}:{m}", need.id));
                }
            }
        }
    }
    Ok(())
}

fn finish(p: Prepared, key: &str, ctx: &Ctx) -> Result<Option<Preview>, String> {
    let mut needs = p.needs.clone();
    if p.target.recipe().is_none() && p.remote.is_some() {
        if let Ok((_, _, found)) = layout(&p, p.remote.as_deref().unwrap_or_default()) {
            for n in found {
                if !needs.iter().any(|m| m.id == n.id) {
                    needs.push(n);
                }
            }
        }
    }
    ensure_needs(&needs, &p.port, key, ctx)?;
    let port = p.port.clone();
    install_prepared(p, key, None, ctx)?;
    crate::menu_keys::settle(&port);
    Ok(None)
}

fn download_dir(port_key: &str) -> PathBuf {
    store().join(port_key).join("download")
}

fn fetch_to(
    f: &Fetch,
    dir: &Path,
    key: &str,
    dep: Option<&str>,
) -> Result<(PathBuf, String), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(&f.name);
    let total = f.size.unwrap_or(0);
    let got = inst::download_first(&f.urls, &path, MAX_DOWNLOAD, &|done, all| {
        set_download(key, &f.name, done, all.unwrap_or(total), dep);
    })?;
    if let Some(want) = &f.sha {
        if &got != want {
            let _ = fs::remove_file(&path);
            return Err(format!(
                "the download is not the published one (SHA-256 {got}): nothing was installed"
            ));
        }
    }
    Ok((path, got))
}

fn install_prepared(p: Prepared, key: &str, dep: Option<&str>, ctx: &Ctx) -> Result<(), String> {
    let port_key = p.port.key();
    if let Some(r) = p.target.recipe().filter(|r| r.newest_only) {
        if read_manifest(&port_key, &r.id).is_some_and(|m| book::newer(&m.tag, &p.tag)) {
            return Ok(());
        }
    }
    let work = download_dir(&port_key).join(&p.id);
    let (archive, sha) = match p.local.clone().filter(|(path, _)| path.is_file()) {
        Some(found) => found,
        None => {
            let _ = fs::remove_dir_all(&work);
            fetch_to(&p.main, &work, key, dep)?
        }
    };
    let mut extras: BTreeMap<String, PathBuf> = BTreeMap::new();
    for f in &p.extra {
        let (path, _) = fetch_to(f, &work, key, dep)?;
        extras.insert(f.name.to_ascii_lowercase(), path);
    }
    ctx.request_repaint();
    let result = match p.kind {
        Kind::Files => apply_files(&p, &archive, &extras, &sha, key, dep, ctx),
        Kind::Tool | Kind::Installer => apply_program(&p, &archive, &sha, key, dep),
    };
    let _ = fs::remove_dir_all(&work);
    result
}

fn zip_index(archive: &Path) -> Result<(zip::ZipArchive<File>, BTreeMap<String, usize>), String> {
    let file = File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("not a zip ({e})"))?;
    let mut index = BTreeMap::new();
    let mut declared = 0u64;
    for i in 0..zip.len() {
        let entry = zip.by_index_raw(i).map_err(|e| e.to_string())?;
        declared = declared.saturating_add(entry.size());
        index.insert(entry.name().map_err(|e| e.to_string())?.to_string(), i);
    }
    if declared > MAX_EXPANDED {
        return Err(format!(
            "the download expands to more than {} MB",
            MAX_EXPANDED >> 20
        ));
    }
    Ok((zip, index))
}

struct Source<'a> {
    zip: Option<(zip::ZipArchive<File>, BTreeMap<String, usize>)>,
    archive: &'a Path,
    extras: &'a BTreeMap<String, PathBuf>,
    left: u64,
}

impl Source<'_> {
    fn copy(&mut self, from: &From, to: &Path) -> Result<u64, String> {
        let tmp = to.with_extension(format!(
            "{}dvr-new",
            to.extension()
                .map(|e| format!("{}.", e.to_string_lossy()))
                .unwrap_or_default()
        ));
        let written = {
            let mut out = File::create(&tmp).map_err(|e| {
                format!(
                    "could not write {} ({e}): is the game running?",
                    to.display()
                )
            })?;
            let copied = match from {
                From::Main => copy_capped(
                    &mut File::open(self.archive).map_err(|e| e.to_string())?,
                    &mut out,
                    self.left,
                ),
                From::Extra(name) => {
                    let path = self
                        .extras
                        .get(&name.to_ascii_lowercase())
                        .ok_or_else(|| format!("{name} was not downloaded"))?;
                    copy_capped(
                        &mut File::open(path).map_err(|e| e.to_string())?,
                        &mut out,
                        self.left,
                    )
                }
                From::Entry(name) => {
                    let (zip, index) = self.zip.as_mut().ok_or("not a zip")?;
                    let at = *index
                        .get(name)
                        .ok_or_else(|| format!("{name} is missing from the download"))?;
                    let mut entry = zip.by_index(at).map_err(|e| e.to_string())?;
                    copy_capped(&mut entry, &mut out, self.left)
                }
            };
            match copied {
                Ok(n) => n,
                Err(e) => {
                    drop(out);
                    let _ = fs::remove_file(&tmp);
                    return Err(e);
                }
            }
        };
        self.left = self.left.saturating_sub(written);
        if let Err(e) = replace_file(&tmp, to) {
            let _ = fs::remove_file(&tmp);
            return Err(format!(
                "could not write {} ({e}): is the game running?",
                to.display()
            ));
        }
        Ok(written)
    }

    fn bytes(&mut self, from: &From, cap: u64) -> Option<Vec<u8>> {
        let mut out = Vec::new();
        match from {
            From::Main => File::open(self.archive)
                .ok()?
                .take(cap)
                .read_to_end(&mut out)
                .ok()?,
            From::Extra(_) => return None,
            From::Entry(name) => {
                let (zip, index) = self.zip.as_mut()?;
                let entry = zip.by_index(*index.get(name)?).ok()?;
                entry.take(cap).read_to_end(&mut out).ok()?
            }
        };
        Some(out)
    }
}

pub(crate) fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) if to.exists() => {
            fs::remove_file(to)?;
            fs::rename(from, to)
        }
        Err(e) => Err(e),
    }
}

fn copy_capped(from: &mut dyn Read, to: &mut dyn Write, cap: u64) -> Result<u64, String> {
    let mut buffer = vec![0u8; 1 << 20];
    let mut total = 0u64;
    loop {
        let n = from
            .read(&mut buffer)
            .map_err(|e| format!("could not read the download ({e})"))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > cap {
            return Err(format!(
                "the download expands to more than {} MB",
                MAX_EXPANDED >> 20
            ));
        }
        to.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
    }
    to.flush().map_err(|e| e.to_string())?;
    Ok(total)
}

fn keeps(p: &Prepared, path: &Path) -> bool {
    match p.target.recipe() {
        Some(r) => {
            let text = path.to_string_lossy();
            r.keeps(&text)
        }
        None => path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .is_some_and(|e| CONFIG_KEEP.contains(&e.as_str())),
    }
}

fn previous_dir(port_key: &str, id: &str) -> PathBuf {
    store().join(port_key).join("previous").join(id)
}

#[derive(Serialize, Deserialize)]
struct Kept {
    manifest: Installed,
    moved: Vec<(PathBuf, PathBuf)>,
}

fn read_kept(port_key: &str, id: &str) -> Option<Kept> {
    let text = fs::read_to_string(previous_dir(port_key, id).join("previous.json")).ok()?;
    serde_json::from_str(&text).ok()
}

pub(crate) fn previous_tag(port_key: &str, id: &str) -> Option<String> {
    read_kept(port_key, id).map(|k| k.manifest.tag)
}

pub(crate) fn previous_version(port_key: &str, id: &str) -> Option<String> {
    read_kept(port_key, id).map(|k| k.manifest.version.unwrap_or(k.manifest.tag))
}

pub(crate) fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fs::copy(from, to).map_err(|e| format!("could not keep {} ({e})", from.display()))?;
    fs::remove_file(from).map_err(|e| {
        let _ = fs::remove_file(to);
        format!(
            "could not move {} ({e}): is the game running?",
            from.display()
        )
    })
}

fn keep_previous(p: &Prepared, old: &Installed) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    set_aside(&p.port.key(), &p.id, old, &|path| keeps(p, path))
}

pub(crate) fn set_aside(
    port_key: &str,
    id: &str,
    old: &Installed,
    keep: &dyn Fn(&Path) -> bool,
) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let dir = previous_dir(port_key, id);
    let _ = fs::remove_dir_all(&dir);
    let files = dir.join("files");
    let mut moved = Vec::new();
    for (n, path) in old.files.iter().enumerate() {
        if !path.is_file() || keep(path) {
            continue;
        }
        let kept = files.join(n.to_string());
        if let Err(e) = move_file(path, &kept) {
            restore_moved(&moved);
            return Err(e);
        }
        moved.push((path.clone(), kept));
    }
    Ok(moved)
}

fn restore_moved(moved: &[(PathBuf, PathBuf)]) {
    for (original, kept) in moved {
        if kept.is_file() {
            let _ = fs::remove_file(original);
            let _ = move_file(kept, original);
        }
    }
}

pub(crate) fn remember_previous(
    port_key: &str,
    id: &str,
    old: Installed,
    moved: Vec<(PathBuf, PathBuf)>,
) {
    let kept = Kept {
        manifest: old,
        moved,
    };
    let path = previous_dir(port_key, id).join("previous.json");
    if let Ok(text) = serde_json::to_string_pretty(&kept) {
        let _ = fs::write(path, text);
    }
}

pub(crate) fn put_back(port_key: &str, id: &str, moved: &[(PathBuf, PathBuf)]) {
    restore_moved(moved);
    let _ = fs::remove_dir_all(previous_dir(port_key, id));
}

fn loader_conflict(path: &Path, mine: &[PathBuf], others: &[Installed]) -> Option<String> {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    if !route::LOADERS.contains(&name.as_str()) {
        return None;
    }
    let parked = [".off", ".disabled"]
        .iter()
        .map(|s| PathBuf::from(format!("{}{s}", path.display())))
        .find(|p| p.exists());
    let taken = path.exists() || parked.is_some();
    if !taken || mine.iter().any(|m| inst::same_path(m, path)) {
        return None;
    }
    let owner = others
        .iter()
        .find(|o| o.files.iter().any(|f| inst::same_path(f, path)))
        .map(|o| o.id.as_str())
        .unwrap_or_default();
    Some(format!("conflict:{name}:{owner}"))
}

fn apply_files(
    p: &Prepared,
    archive: &Path,
    extras: &BTreeMap<String, PathBuf>,
    sha: &str,
    key: &str,
    dep: Option<&str>,
    ctx: &Ctx,
) -> Result<(), String> {
    let port = &p.port;
    let port_key = port.key();
    let entries = if is_zip(&p.main.name) {
        route::list_local(archive)?
    } else {
        Vec::new()
    };
    let (writes, _, route_needs) = layout(p, &entries)?;
    if writes.is_empty() {
        return Err("nothing".into());
    }
    let mut source = Source {
        zip: if is_zip(&p.main.name) {
            Some(zip_index(archive)?)
        } else {
            None
        },
        archive,
        extras,
        left: MAX_EXPANDED,
    };
    if p.target.recipe().is_none() {
        let mut needs = route_needs;
        let shipped: Vec<String> = writes
            .iter()
            .filter_map(|(path, _)| path.file_name())
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .collect();
        for (path, from) in &writes {
            let ext = path
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if ext != "dll" && ext != "asi" {
                continue;
            }
            if let Some(bytes) = source.bytes(from, MAX_SCAN) {
                for n in route::needs_in_binary(&bytes) {
                    let own = match n.id.as_str() {
                        "vicehook" => "vicehook.dll",
                        "vise" => "vise_core.dll",
                        "viper" => "viper_core.dll",
                        _ => "scripthookvi.dll",
                    };
                    if !shipped.iter().any(|s| s == own) && !needs.iter().any(|m| m.id == n.id) {
                        needs.push(n);
                    }
                }
            }
        }
        needs.retain(|n| book::recipe(&n.id).is_some_and(|r| r.families().contains(&port.family)));
        ensure_needs(&needs, port, key, ctx)?;
    }
    if let Some(r) = p.target.recipe() {
        if r.online {
            if let Some(other) = online_conflict(r, port) {
                return Err(format!("online:{other}"));
            }
        }
    }
    let previous = read_manifest(&port_key, &p.id);
    let mine: Vec<PathBuf> = previous
        .as_ref()
        .map(|m| m.files.clone())
        .unwrap_or_default();
    let others: Vec<Installed> = inst::manifests(&port_key)
        .into_iter()
        .filter(|m| m.id != p.id)
        .collect();
    for (path, _) in &writes {
        if let Some(conflict) = loader_conflict(path, &mine, &others) {
            if !p.replace {
                return Err(conflict);
            }
        }
    }
    let moved = match &previous {
        Some(old) if old.tag != p.tag => keep_previous(p, old)?,
        _ => Vec::new(),
    };
    let result = write_all(p, &mut source, &writes, previous.as_ref(), sha, key, dep);
    match result {
        Ok(installed) => {
            if !moved.is_empty() {
                if let Some(old) = previous {
                    let kept = Kept {
                        manifest: old,
                        moved,
                    };
                    let path = previous_dir(&port_key, &p.id).join("previous.json");
                    if let Ok(text) = serde_json::to_string_pretty(&kept) {
                        let _ = fs::write(path, text);
                    }
                }
            }
            save(&port_key, installed)
        }
        Err(error) => {
            restore_moved(&moved);
            let _ = fs::remove_dir_all(previous_dir(&port_key, &p.id));
            Err(error)
        }
    }
}

fn write_all(
    p: &Prepared,
    source: &mut Source,
    writes: &Writes,
    previous: Option<&Installed>,
    sha: &str,
    key: &str,
    dep: Option<&str>,
) -> Result<Installed, String> {
    let port = &p.port;
    let port_key = port.key();
    let mine: Vec<PathBuf> = previous.map(|m| m.files.clone()).unwrap_or_default();
    let backup_root = store().join(&port_key).join("backup").join(&p.id);
    let mut backups = previous.map(|m| m.backups.clone()).unwrap_or_default();
    let mut written: Vec<PathBuf> = Vec::new();
    let mut created: Vec<PathBuf> = Vec::new();
    let total = writes.len() as u64;
    let undo = |created: &[PathBuf], backups: &[(PathBuf, PathBuf)], first: usize| {
        for path in created {
            let _ = fs::remove_file(path);
        }
        for (original, saved) in &backups[first..] {
            let _ = fs::copy(saved, original);
        }
    };
    let first_backup = backups.len();
    if let Some(r) = p.target.recipe() {
        for spot in &r.retire {
            let Ok(base) = dest_dir(port, spot.to, None) else {
                continue;
            };
            let path = at(&base, &spot.name);
            if path.is_file() && !mine.iter().any(|m| inst::same_path(m, &path)) {
                let saved = backup_root.join("retired").join(&spot.name);
                move_file(&path, &saved)?;
                backups.push((path, saved));
            }
        }
    }
    for (n, (path, from)) in writes.iter().enumerate() {
        set_progress(key, "write", n as u64, total, dep);
        let ours = mine.iter().any(|m| inst::same_path(m, path));
        if path.exists() && keeps(p, path) {
            if ours {
                written.push(path.clone());
            }
            continue;
        }
        if path.exists() && !ours {
            let rel = path
                .strip_prefix(port.dir(Dest::Exe).unwrap_or_default())
                .map(Path::to_path_buf)
                .unwrap_or_else(|_| PathBuf::from(path.file_name().unwrap_or_default()));
            let saved = backup_root.join(rel);
            if let Some(parent) = saved.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if let Err(e) = fs::copy(path, &saved) {
                undo(&created, &backups, first_backup);
                return Err(e.to_string());
            }
            backups.push((path.clone(), saved));
        }
        if let Some(parent) = path.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                undo(&created, &backups, first_backup);
                return Err(format!("could not make {} ({e})", parent.display()));
            }
        }
        let fresh = !path.exists();
        if let Err(e) = source.copy(from, path) {
            undo(&created, &backups, first_backup);
            return Err(e);
        }
        if fresh {
            created.push(path.clone());
        }
        written.push(path.clone());
    }
    let mut set_up: Vec<PathBuf> = Vec::new();
    if let Some(r) = p.target.recipe() {
        for ini in &r.ini {
            let Ok(base) = dest_dir(port, ini.to, None) else {
                continue;
            };
            if let Some(when) = &ini.when {
                if !at(&base, when).is_file() {
                    continue;
                }
            }
            let path = at(&base, &ini.file);
            set_up.push(path.clone());
            let before = fs::read_to_string(&path).ok();
            if before
                .as_deref()
                .is_some_and(|t| crate::reshade::ini_get(t, &ini.section, &ini.key).is_some())
            {
                continue;
            }
            let text = crate::reshade::ini_set(
                before.as_deref().unwrap_or(""),
                &ini.section,
                &ini.key,
                &ini.value,
            );
            if fs::write(&path, text).is_ok() && before.is_none() {
                written.push(path);
            }
        }
    }
    if let Some(mods) = port.dir(Dest::Mods) {
        for setting in book::first_settings(p.target.source(), port.family) {
            if setting
                .unless
                .as_deref()
                .is_some_and(|other| at(&mods, other).exists())
            {
                continue;
            }
            let path = at(&mods, &setting.file);
            set_up.push(path.clone());
            let before = match fs::read_to_string(&path) {
                Ok(text) => Some(text),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(_) => continue,
            };
            let Some(text) = book::with_first_setting(before.as_deref().unwrap_or(""), setting)
            else {
                continue;
            };
            if let Some(parent) = path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            if fs::write(&path, text).is_ok() && before.is_none() {
                written.push(path);
            }
        }
    }
    for path in set_up {
        let listed = |files: &[PathBuf]| files.iter().any(|f| inst::same_path(f, &path));
        if path.is_file() && listed(&mine) && !listed(&written) {
            written.push(path);
        }
    }
    for old in mine
        .iter()
        .filter(|m| !written.iter().any(|w| inst::same_path(w, m)))
    {
        if old.is_file() {
            let _ = fs::remove_file(old);
            prune(old);
        }
    }
    if port.family == Family::Darner
        && writes
            .iter()
            .any(|(path, _)| port.dir(Dest::Mods).is_some_and(|m| path.starts_with(m)))
    {
        inst::darner_mods_on()?;
    }
    let needs: Vec<String> = p.needs.iter().map(|n| n.id.clone()).collect();
    Ok(Installed {
        id: p.id.clone(),
        tag: p.tag.clone(),
        sha256: sha.to_owned(),
        verified: p.main.sha.is_some(),
        family: port.family,
        files: written,
        backups,
        tool: None,
        off: false,
        by: None,
        version: None,
        source: Some(crate::dvr_mods::url_key(p.target.source())),
        kind: Some(Kind::Files),
        parked: Vec::new(),
        uninstall: None,
        needs,
        date: p.date.clone(),
    })
}

pub(crate) fn prune(file: &Path) {
    let mut dir = file.parent();
    while let Some(d) = dir {
        if fs::remove_dir(d).is_err() {
            break;
        }
        dir = d.parent();
    }
}

const TOGETHER: &[&str] = &[
    "github.com/tadikwa/twinport",
    "github.com/galacticlink/friendzone",
    "github.com/vyksav/4playerscoop",
];

pub(crate) fn coop_mods(port: &Port) -> Vec<(String, String)> {
    let key = port.key();
    let curated = crate::dvr_mods::curated();
    let listed = |source: &str| {
        let wanted = crate::dvr_mods::url_key(source);
        curated
            .iter()
            .find(|m| crate::dvr_mods::url_key(&m.repo) == wanted)
    };
    let together = |source: &str| {
        let wanted = crate::dvr_mods::url_key(source);
        TOGETHER.contains(&wanted.as_str())
            || listed(source).is_some_and(|m| m.category == "online")
    };
    let name_of = |source: &str| {
        listed(source).map_or_else(
            || {
                crate::dvr_mods::url_key(source)
                    .rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            },
            |m| m.name.clone(),
        )
    };
    let mut out: Vec<(String, String)> = Vec::new();
    for r in book::recipes() {
        if !(r.online || together(&r.repo)) {
            continue;
        }
        let on = read_manifest(&key, &r.id)
            .or_else(|| inst::found_in_place(r, port))
            .is_some_and(|m| !m.off);
        if on {
            out.push((r.id.clone(), name_of(&r.repo)));
        }
    }
    for m in inst::manifests(&key) {
        if m.off || book::recipe(&m.id).is_some() {
            continue;
        }
        if let Some(source) = m.source.as_deref().filter(|s| together(s)) {
            out.push((m.id.clone(), name_of(source)));
        }
    }
    out
}

fn online_conflict(recipe: &Recipe, port: &Port) -> Option<String> {
    let key = port.key();
    book::recipes()
        .iter()
        .filter(|r| r.online && r.id != recipe.id)
        .find(|r| {
            read_manifest(&key, &r.id)
                .or_else(|| inst::found_in_place(r, port))
                .is_some_and(|m| !m.off)
        })
        .map(|r| r.id.clone())
}

fn fill(text: &str, port: &Port) -> Result<String, String> {
    let mut out = text.to_owned();
    for (word, to) in [
        ("{game}", Dest::Game),
        ("{exe}", Dest::Exe),
        ("{root}", Dest::Root),
        ("{mods}", Dest::Mods),
    ] {
        if out.contains(word) {
            let dir = port.dir(to).ok_or_else(|| match to {
                Dest::Game => "game".to_string(),
                _ => "The port's folder is not known.".to_string(),
            })?;
            let shown = dir.display().to_string().replace('/', "\\");
            out = out.replace(word, shown.trim_end_matches('\\'));
        }
    }
    Ok(out)
}

fn tools_dir(port_key: &str, id: &str) -> PathBuf {
    store().join(port_key).join("tools").join(id)
}

fn extract_all(archive: &Path, into: &Path) -> Result<Vec<PathBuf>, String> {
    let (mut zip, index) = zip_index(archive)?;
    let mut out = Vec::new();
    let mut left = MAX_EXPANDED;
    for (name, at) in index {
        if name.ends_with('/') || name.ends_with('\\') {
            continue;
        }
        let rel =
            inst::safe_rel(&name).ok_or_else(|| format!("unsafe path in the download: {name}"))?;
        let path = into.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut entry = zip.by_index(at).map_err(|e| e.to_string())?;
        let mut file = File::create(&path).map_err(|e| e.to_string())?;
        left = left.saturating_sub(copy_capped(&mut entry, &mut file, left)?);
        out.push(path);
    }
    Ok(out)
}

fn apply_program(
    p: &Prepared,
    archive: &Path,
    sha: &str,
    key: &str,
    dep: Option<&str>,
) -> Result<(), String> {
    let port = &p.port;
    let port_key = port.key();
    let dir = tools_dir(&port_key, &p.id);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    set_progress(key, "write", 0, 0, dep);
    let (files, program) = if is_zip(&p.main.name) {
        let files = extract_all(archive, &dir)?;
        let entries = route::list_local(archive)?;
        let wanted = run_name(p, &entries).to_ascii_lowercase();
        let program = files
            .iter()
            .filter(|f| {
                f.file_name()
                    .is_some_and(|n| n.to_string_lossy().to_ascii_lowercase() == wanted)
            })
            .min_by_key(|f| f.components().count())
            .cloned()
            .ok_or_else(|| format!("{wanted} is missing from the download"))?;
        (files, program)
    } else {
        let tool = dir.join(&p.main.name);
        fs::copy(archive, &tool).map_err(|e| e.to_string())?;
        (vec![tool.clone()], tool)
    };
    let mut uninstall = None;
    if p.kind == Kind::Installer {
        let spec = p
            .target
            .recipe()
            .and_then(|r| r.run.clone())
            .unwrap_or_default();
        for slot in &spec.slots {
            let path = port.dir(Dest::Exe).unwrap_or_default().join(slot);
            let others: Vec<Installed> = inst::manifests(&port_key)
                .into_iter()
                .filter(|m| m.id != p.id)
                .collect();
            if let Some(conflict) = loader_conflict(&path, &[], &others) {
                if !p.replace {
                    return Err(conflict);
                }
            }
        }
        let mut args: Vec<String> = Vec::new();
        for arg in spec
            .args
            .iter()
            .chain(spec.family_args.get(&port.family).into_iter().flatten())
        {
            args.push(fill(arg, port)?);
        }
        if spec.family_args.contains_key(&Family::Vodka) && port.tequila() {
            let extra = spec
                .family_args
                .get(&Family::Vodka)
                .cloned()
                .unwrap_or_default();
            args.retain(|a| !extra.contains(a));
        }
        set_progress(key, "run", 0, 0, dep);
        let code = run_visible(&program, &args)?;
        if code != Some(0) {
            return Err(format!(
                "installer:{}",
                code.map_or("-".to_string(), |c| c.to_string())
            ));
        }
        if let Some(list) = &spec.uninstall {
            let mut command = vec![program.display().to_string()];
            for arg in list {
                command.push(fill(arg, port)?);
            }
            uninstall = Some(command);
        } else if let Some(file) = &spec.uninstall_file {
            uninstall = Some(vec![fill(file, port)?]);
        }
    }
    let _ = files;
    save(
        &port_key,
        Installed {
            id: p.id.clone(),
            tag: p.tag.clone(),
            sha256: sha.to_owned(),
            verified: p.main.sha.is_some(),
            family: port.family,
            files: vec![program.clone()],
            backups: Vec::new(),
            tool: Some(program),
            off: false,
            by: None,
            version: None,
            source: Some(crate::dvr_mods::url_key(p.target.source())),
            kind: Some(p.kind),
            parked: Vec::new(),
            uninstall,
            needs: p.needs.iter().map(|n| n.id.clone()).collect(),
            date: p.date.clone(),
        },
    )
}

#[cfg(windows)]
pub(crate) fn wrapper_script(program: &Path, args: &[String]) -> Result<String, String> {
    let bad = |text: &str| text.contains(['"', '%', '\r', '\n']);
    let shown = program.display().to_string();
    let dir = program
        .parent()
        .map(|d| d.display().to_string())
        .unwrap_or_default();
    if bad(&shown) || bad(&dir) || args.iter().any(|a| bad(a)) {
        return Err("A path holds a character the installer's window cannot take.".into());
    }
    let script = program
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .is_some_and(|e| e == "bat" || e == "cmd");
    let quoted: Vec<String> = args
        .iter()
        .map(|a| {
            if a.contains([' ', '&', '(', ')', '^', '|', '<', '>', '!']) {
                format!("\"{a}\"")
            } else {
                a.clone()
            }
        })
        .collect();
    let call = if script { "call " } else { "" };
    let mut line = format!("{call}\"{shown}\"");
    if !quoted.is_empty() {
        line.push(' ');
        line.push_str(&quoted.join(" "));
    }
    Ok([
        "@echo off".to_owned(),
        "chcp 65001 >nul".to_owned(),
        format!("cd /d \"{dir}\""),
        line,
        "set \"dvr_code=%errorlevel%\"".to_owned(),
        "if not \"%dvr_code%\"==\"0\" pause".to_owned(),
        "if \"%dvr_code%\"==\"0\" timeout /t 4 >nul".to_owned(),
        "exit /b %dvr_code%".to_owned(),
        String::new(),
    ]
    .join("\r\n"))
}

#[cfg(any(windows, test))]
fn console_program(path: &Path) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut head = vec![0u8; 4096];
    let Ok(n) = file.read(&mut head) else {
        return false;
    };
    head.truncate(n);
    if head.get(..2) != Some(b"MZ") || head.len() < 0x40 {
        return false;
    }
    let pe = u32::from_le_bytes([head[0x3c], head[0x3d], head[0x3e], head[0x3f]]) as usize;
    let at = pe + 24 + 68;
    head.get(pe..pe + 4) == Some(b"PE\0\0")
        && head
            .get(at..at + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            == Some(3)
}

#[cfg(windows)]
fn run_visible(program: &Path, args: &[String]) -> Result<Option<i32>, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
    let ext = program
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let dir = program.parent().map(Path::to_path_buf).unwrap_or_default();
    let name = program
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if ext == "bat" || ext == "cmd" || console_program(program) {
        let script = dir.join("dvr-run.cmd");
        fs::write(&script, wrapper_script(program, args)?).map_err(|e| e.to_string())?;
        let shell = std::env::var_os("ComSpec")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows\System32\cmd.exe"));
        let mut c = std::process::Command::new(shell);
        c.raw_arg(format!("/D /S /C \"\"{}\"\"", script.display()))
            .current_dir(&dir)
            .creation_flags(CREATE_NEW_CONSOLE);
        let status = c
            .spawn()
            .map_err(|e| {
                crate::elevation::blocked_start(&e, &name).unwrap_or_else(|| e.to_string())
            })?
            .wait()
            .map_err(|e| e.to_string())?;
        let _ = fs::remove_file(&script);
        return Ok(status.code());
    }
    let mut c = std::process::Command::new(program);
    c.args(args).current_dir(&dir);
    match c.spawn() {
        Ok(mut child) => child.wait().map(|s| s.code()).map_err(|e| e.to_string()),
        Err(e) if e.raw_os_error() == Some(740) => crate::platform::run_elevated(&c, |_| {})
            .map(|s| s.code())
            .map_err(|not| not.say(&name)),
        Err(e) => Err(crate::elevation::blocked_start(&e, &name).unwrap_or_else(|| e.to_string())),
    }
}

#[cfg(not(windows))]
fn run_visible(_: &Path, _: &[String]) -> Result<Option<i32>, String> {
    Err("windows".into())
}

fn dependents(id: &str, port: &Port) -> Option<String> {
    let key = port.key();
    for other in inst::manifests(&key) {
        if other.id != id && other.needs.iter().any(|n| n == id) {
            return Some(other.id);
        }
    }
    book::recipes()
        .iter()
        .filter(|r| r.id != id && r.needs.iter().any(|n| n.id == id))
        .find(|r| read_manifest(&key, &r.id).is_some() || inst::found_in_place(r, port).is_some())
        .map(|r| r.id.clone())
}

fn shared_elsewhere(path: &Path, port_key: &str, id: &str) -> bool {
    let Ok(dirs) = fs::read_dir(store()) else {
        return false;
    };
    dirs.flatten()
        .map(|d| d.file_name().to_string_lossy().into_owned())
        .filter(|k| k != port_key)
        .filter_map(|k| read_manifest(&k, id))
        .any(|m| m.files.iter().any(|f| inst::same_path(f, path)))
}

fn remove_found(id: &str, port: &Port) -> Result<(), String> {
    let recipe = book::recipe(id).ok_or("Not installed.")?;
    let found = inst::found_in_place(recipe, port).ok_or("Not installed.")?;
    if let Some(d) = dependents(id, port) {
        return Err(format!("needed-by:{d}"));
    }
    let key = port.key();
    if found.files.iter().any(|f| shared_elsewhere(f, &key, id)) {
        return Err(msg_str!(
            "This mod's files belong to DVR's install on another port that uses the same folder. Remove it from that port."
        )
        .into());
    }
    for file in found.files.iter().filter(|f| f.is_file()) {
        fs::remove_file(file).map_err(|e| {
            format!(
                "could not remove {} ({e}): is the game running?",
                file.display()
            )
        })?;
        prune(file);
    }
    if let Some(sub) = recipe.whiskey.as_deref() {
        let addon = port.exe_dir().join(sub);
        if addon.join(inst::WHISKEY_RECORD).is_file() {
            fs::remove_dir_all(&addon).map_err(|e| {
                format!(
                    "could not remove {} ({e}): is the game running?",
                    addon.display()
                )
            })?;
        }
    }
    let _ = fs::remove_file(inst::manifest_path(&key, id));
    Ok(())
}

pub(crate) fn uninstall(id: &str, port: &Port) -> Result<(), String> {
    let key = port.key();
    let installed = match read_manifest(&key, id) {
        Some(m) if m.tag != "found" => m,
        _ => return remove_found(id, port),
    };
    if let Some(d) = dependents(id, port) {
        return Err(format!("needed-by:{d}"));
    }
    if let Some(command) = installed.uninstall.as_ref().filter(|c| !c.is_empty()) {
        let program = PathBuf::from(&command[0]);
        if program.is_file() {
            let code = run_visible(&program, &command[1..])?;
            if code != Some(0) {
                return Err(format!(
                    "installer:{}",
                    code.map_or("-".to_string(), |c| c.to_string())
                ));
            }
        }
    }
    for file in &installed.files {
        if installed.tool.as_ref() == Some(file) {
            continue;
        }
        if shared_elsewhere(file, &key, id) {
            continue;
        }
        if file.is_file() {
            fs::remove_file(file).map_err(|e| {
                format!(
                    "could not remove {} ({e}): is the game running?",
                    file.display()
                )
            })?;
        }
        prune(file);
    }
    for (original, saved) in &installed.backups {
        if saved.is_file() && !original.exists() {
            if let Some(parent) = original.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::copy(saved, original);
        }
    }
    let _ = fs::remove_dir_all(store().join(&key).join("backup").join(id));
    let _ = fs::remove_dir_all(previous_dir(&key, id));
    if let Some(tool) = &installed.tool {
        if let Some(dir) = tool.parent() {
            let tools = tools_dir(&key, id);
            if dir.starts_with(&tools) || inst::same_path(dir, &tools) {
                let _ = fs::remove_dir_all(&tools);
            } else {
                let _ = fs::remove_dir_all(dir);
            }
        }
    }
    fs::remove_file(inst::manifest_path(&key, id)).map_err(|e| e.to_string())
}

pub(crate) fn rollback(id: &str, port: &Port) -> Result<(), String> {
    let key = port.key();
    let kept = read_kept(&key, id).ok_or("rollback")?;
    let current = read_manifest(&key, id).ok_or("Not installed.")?;
    let moved = |file: &Path| kept.moved.iter().any(|(o, _)| inst::same_path(o, file));
    let shared = |file: &Path| kept.manifest.files.iter().any(|f| inst::same_path(f, file));
    for file in &current.files {
        if current.tool.as_ref() == Some(file) || (shared(file) && !moved(file)) {
            continue;
        }
        if file.is_file() {
            fs::remove_file(file).map_err(|e| {
                format!(
                    "could not remove {} ({e}): is the game running?",
                    file.display()
                )
            })?;
        }
    }
    for (original, saved) in &kept.moved {
        if saved.is_file() {
            move_file(saved, original)?;
        }
    }
    for file in &current.files {
        if !file.exists() {
            prune(file);
        }
    }
    let mut manifest = kept.manifest;
    manifest.off = false;
    manifest.parked.clear();
    save(&key, manifest)?;
    let _ = fs::remove_dir_all(previous_dir(&key, id));
    Ok(())
}

fn under(path: &Path, dir: &Path) -> bool {
    path.parent().is_some_and(|p| inst::same_path(p, dir))
}

pub(crate) fn parked_path(port: &Port, file: &Path) -> Option<PathBuf> {
    let name = file.file_name()?.to_string_lossy().into_owned();
    let ext = file
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let parent = file.parent()?;
    if let Some(vise) = port.dir(Dest::Vise) {
        if ext == "asi" && under(file, &vise.join("plugins")) {
            return Some(parent.join(".disabled").join(&name));
        }
        if ext == "luau" && under(file, &vise.join("scripts")) {
            return Some(parent.join(".disabled").join(&name));
        }
        let apps = vise.join("scripts").join("phone_kit").join("apps");
        if name.eq_ignore_ascii_case("app.json") && under(parent, &apps) {
            return Some(parent.join(format!("{name}.off")));
        }
    }
    if name.eq_ignore_ascii_case("main.lua")
        && port
            .mods_dirs()
            .iter()
            .any(|m| under(parent, &m.join("scripts")))
    {
        return Some(parent.join(format!("{name}.off")));
    }
    let in_mods = port.mods_dirs().iter().any(|m| under(file, m));
    if in_mods && (ext == "dll" || ext == "asi") {
        return Some(if port.tequila() {
            parent.join("disabled").join(&name)
        } else if matches!(port.family, Family::Vodka | Family::Mandy) {
            parent.join(format!("{name}.disabled"))
        } else {
            parent.join(format!("{name}.off"))
        });
    }
    if let Some(viper) = port.dir(Dest::Viper) {
        if ext == "dll" && under(file, &viper.join("mods")) {
            return Some(parent.join(format!("{name}.off")));
        }
    }
    let loader = route::LOADERS.iter().any(|l| name.eq_ignore_ascii_case(l));
    if ext == "addon64"
        || ext == "addon"
        || (loader && port.dir(Dest::Exe).is_some_and(|e| under(file, &e)))
    {
        return Some(parent.join(format!("{name}.off")));
    }
    None
}

pub(crate) fn set_on(id: &str, port: &Port, on: bool) -> Result<(), String> {
    let key = port.key();
    let mut m = read_manifest(&key, id).ok_or("Not installed.")?;
    if m.tag == "found" {
        return Err(format!("found:{id}"));
    }
    if m.off != on {
        return Ok(());
    }
    if on {
        for (live, parked) in &m.parked {
            if live.exists() {
                return Err(format!(
                    "conflict:{}:",
                    live.file_name().unwrap_or_default().to_string_lossy()
                ));
            }
            if parked.exists() {
                move_file(parked, live)?;
                prune(parked);
            }
        }
        for file in &mut m.files {
            if let Some((live, _)) = m.parked.iter().find(|(_, p)| inst::same_path(p, file)) {
                *file = live.clone();
            }
        }
        m.parked.clear();
        m.off = false;
    } else {
        let mut parked: Vec<(PathBuf, PathBuf)> = Vec::new();
        for file in &m.files {
            if !file.is_file() {
                continue;
            }
            if let Some(to) = parked_path(port, file) {
                let moved = if to.exists() {
                    Err("switch".to_string())
                } else {
                    move_file(file, &to)
                };
                if let Err(e) = moved {
                    for (live, p) in &parked {
                        let _ = move_file(p, live);
                    }
                    return Err(e);
                }
                parked.push((file.clone(), to));
            }
        }
        if parked.is_empty() {
            return Err("switch".into());
        }
        for file in &mut m.files {
            if let Some((_, to)) = parked.iter().find(|(l, _)| inst::same_path(l, file)) {
                *file = to.clone();
            }
        }
        m.parked = parked;
        m.off = true;
    }
    save(&key, m)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct Update {
    pub id: String,
    pub key: String,
    pub tag: String,
    pub latest: String,
    pub notes: String,
    pub date: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct UpdateCache {
    at: u64,
    list: Vec<Update>,
}

fn updates_path(port_key: &str) -> PathBuf {
    store().join(port_key).join("update-check.cache")
}

pub(crate) fn cached_updates(port_key: &str) -> Vec<Update> {
    read_updates(port_key)
        .list
        .into_iter()
        .filter(|u| read_manifest(port_key, &u.id).is_some_and(|m| m.tag == u.tag))
        .collect()
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn due(at: u64, now: u64, force: bool) -> bool {
    force || now.saturating_sub(at) >= UPDATE_EVERY || at > now
}

fn newest_known(host: &book::Host, pre: bool) -> Result<inst::Release, String> {
    type Kept = std::collections::HashMap<String, (Instant, inst::Release)>;
    static KEPT: std::sync::LazyLock<Mutex<Kept>> = std::sync::LazyLock::new(Default::default);
    let key = format!("{host:?} {pre}");
    if let Some((at, release)) = KEPT.lock().unwrap().get(&key) {
        if at.elapsed() < LOOKUP_KEPT {
            return Ok(release.clone());
        }
    }
    let release = match (inst::newest(host, pre), host) {
        (Err(error), book::Host::GitHub(repo)) if error == "limited" => {
            let web = crate::release::latest_from_web(repo)
                .map_err(|_| error)?
                .ok_or("norelease")?;
            inst::Release {
                tag_name: web.tag,
                body: None,
                published_at: None,
                assets: Vec::new(),
            }
        }
        (found, _) => found?,
    };
    KEPT.lock()
        .unwrap()
        .insert(key, (Instant::now(), release.clone()));
    Ok(release)
}

fn read_updates(port_key: &str) -> UpdateCache {
    fs::read_to_string(updates_path(port_key))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn look_up(
    mods: &[Installed],
    before: &[Update],
    newest: impl Fn(&book::Host, bool) -> Result<inst::Release, String>,
) -> (Vec<Update>, bool) {
    let mut list = Vec::new();
    let mut missed = false;
    for m in mods.iter().filter(|m| m.tag != "found") {
        let recipe = book::recipe(&m.id);
        let source = match (recipe, &m.source) {
            (Some(r), _) => r.repo.clone(),
            (None, Some(s)) => format!("https://{s}"),
            (None, None) => continue,
        };
        let Some(host) = book::host_of(&source) else {
            continue;
        };
        match newest(&host, recipe.is_some_and(|r| r.pre)) {
            Ok(release) if book::newer(&release.tag_name, &m.tag) => list.push(Update {
                id: m.id.clone(),
                key: crate::dvr_mods::url_key(&source),
                tag: m.tag.clone(),
                latest: release.tag_name.clone(),
                notes: plain_notes(release.body.as_deref().unwrap_or_default()),
                date: release.published_at.clone(),
            }),
            Ok(_) => {}
            Err(error) if error == "norelease" || error == "gone" => {}
            Err(_) => {
                missed = true;
                list.extend(
                    before
                        .iter()
                        .find(|u| u.id == m.id && u.tag == m.tag)
                        .cloned(),
                );
            }
        }
    }
    (list, missed)
}

pub(crate) fn check_updates(port: &Port, force: bool) -> Vec<Update> {
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let key = port.key();
    let cache = read_updates(&key);
    if !due(cache.at, now(), force) {
        return cached_updates(&key);
    }
    let mods = inst::manifests(&key);
    if mods.is_empty() {
        return Vec::new();
    }
    let (list, missed) = look_up(&mods, &cache.list, newest_known);
    let at = if missed {
        now().saturating_sub(UPDATE_EVERY - RETRY_AFTER)
    } else {
        now()
    };
    let cache = UpdateCache { at, list };
    if let Some(parent) = updates_path(&key).parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string(&cache) {
        let _ = fs::write(updates_path(&key), text);
    }
    cache.list
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct LibMod {
    pub id: String,
    pub key: String,
    pub installed: Option<Installed>,
    pub job: Option<Job>,
    pub progress: Option<Progress>,
    pub note: Option<String>,
    pub previous: Option<String>,
    pub update: Option<Update>,
    pub switchable: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct LibView {
    pub family: Option<Family>,
    pub reshade: bool,
    pub game: bool,
    pub mods: Vec<LibMod>,
    pub menus: Vec<crate::menu_keys::MenuKey>,
}

pub(crate) fn library(port: Option<&Port>) -> LibView {
    let Some(port) = port else {
        return LibView {
            family: None,
            reshade: false,
            game: false,
            mods: Vec::new(),
            menus: Vec::new(),
        };
    };
    let key = port.key();
    let jobs = inst::JOBS.lock().unwrap().clone();
    let notes = inst::NOTES.lock().unwrap().clone();
    let updates = cached_updates(&key);
    let mut out: Vec<LibMod> = Vec::new();
    let entry = |id: &str, source: String, installed: Option<Installed>| {
        let job_key = job_key(&key, id);
        let switchable = installed.as_ref().is_some_and(|m| {
            m.tag != "found" && (m.off || m.files.iter().any(|f| parked_path(port, f).is_some()))
        });
        LibMod {
            id: id.to_owned(),
            key: crate::dvr_mods::url_key(&source),
            installed,
            job: jobs.get(&job_key).cloned(),
            progress: progress_of(&job_key),
            note: notes.get(&job_key).cloned(),
            previous: previous_tag(&key, id),
            update: updates.iter().find(|u| u.id == id).cloned(),
            switchable,
        }
    };
    for m in inst::manifests(&key) {
        let source = book::recipe(&m.id)
            .map(|r| r.repo.clone())
            .or_else(|| m.source.as_ref().map(|s| format!("https://{s}")))
            .unwrap_or_default();
        let id = m.id.clone();
        out.push(entry(&id, source, Some(m)));
    }
    let listed = inst::kerosene_listing();
    for r in book::recipes() {
        if out.iter().any(|m| m.id == r.id) {
            continue;
        }
        let found = inst::found_with(r, port, &listed);
        let busy = jobs.contains_key(&job_key(&key, &r.id));
        if found.is_some() || busy {
            out.push(entry(&r.id, r.repo.clone(), found));
        }
    }
    let prefix = format!("{key}/");
    for job in jobs.keys().filter_map(|k| k.strip_prefix(&prefix)) {
        if job.starts_with("lib-") && !out.iter().any(|m| m.id == job) {
            out.push(entry(job, String::new(), None));
        }
    }
    LibView {
        family: Some(port.family),
        reshade: port.reshade_ready,
        game: port.dir(Dest::Game).is_some(),
        mods: out,
        menus: crate::menu_keys::lines(port),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_lookup_keeps_the_update_already_known() {
        let mods: Vec<Installed> = [
            ("lib-a", "github.com/a/one", "v1.0.0"),
            ("lib-b", "github.com/b/two", "v1.0.8-beta-2"),
            ("lib-c", "github.com/c/three", "v3"),
            ("lib-d", "github.com/d/four", "found"),
        ]
        .into_iter()
        .map(|(id, source, tag)| {
            serde_json::from_value(serde_json::json!({
                "id": id, "tag": tag, "source": source, "family": "larp", "files": [],
                "sha256": "", "verified": false, "backups": [], "tool": null
            }))
            .unwrap()
        })
        .collect();
        let release = |tag: &str| {
            Ok(inst::Release {
                tag_name: tag.into(),
                body: Some("Fixes".into()),
                published_at: None,
                assets: Vec::new(),
            })
        };
        let online = |host: &book::Host, _: bool| match host {
            book::Host::GitHub(repo) if repo == "a/one" => release("v1.1.0"),
            book::Host::GitHub(repo) if repo == "b/two" => release("v1.0.8-beta-3"),
            book::Host::GitHub(repo) if repo == "c/three" => Err("norelease".into()),
            _ => panic!("a mod found elsewhere is not looked up"),
        };
        let (known, missed) = look_up(&mods, &[], online);
        assert!(!missed);
        let seen: Vec<_> = known
            .iter()
            .map(|u| (u.id.as_str(), u.latest.as_str()))
            .collect();
        assert_eq!(seen, [("lib-a", "v1.1.0"), ("lib-b", "v1.0.8-beta-3")]);
        let (kept, missed) = look_up(&mods, &known, |_, _| Err("limited".into()));
        assert!(missed);
        assert_eq!(kept, known);
        let mut updated = mods.clone();
        updated[0].tag = "v1.1.0".into();
        let (kept, _) = look_up(&updated, &known, |_, _| Err("limited".into()));
        assert_eq!(kept.len(), 1);
    }

    #[test]
    fn library_ids_are_stable_and_plain() {
        assert_eq!(
            library_id("https://github.com/Alexr03/x3Vice"),
            "lib-github-com-alexr03-x3vice"
        );
        assert_eq!(
            library_id("https://GitHub.com/Alexr03/x3Vice.git/"),
            "lib-github-com-alexr03-x3vice"
        );
        assert!(inst::plain_file_name(&format!(
            "{}.json",
            library_id("https://git.gtahub.st/a/b")
        )));
    }

    #[test]
    fn needs_listed_by_the_library_card_are_installed_first() {
        let deps = vec![
            "kerosene".to_owned(),
            "vise".to_owned(),
            "made-up".to_owned(),
            "kerosene".to_owned(),
        ];
        match target_with(
            "https://github.com/sweetbellly/heavy-weight-kerosene",
            None,
            None,
            &deps,
        )
        .unwrap()
        {
            Target::Library { needs, .. } => {
                let ids: Vec<&str> = needs.iter().map(|n| n.id.as_str()).collect();
                assert_eq!(ids, ["kerosene", "vise"]);
            }
            Target::Recipe(_) => panic!("a library mod"),
        }
        match target_with(
            "https://github.com/a/addon",
            None,
            Some("A body-shape addon for Kerosene."),
            &[],
        )
        .unwrap()
        {
            Target::Library { needs, .. } => {
                let ids: Vec<&str> = needs.iter().map(|n| n.id.as_str()).collect();
                assert_eq!(ids, ["kerosene"]);
            }
            Target::Recipe(_) => panic!("a library mod"),
        }
        assert!(matches!(
            target_with("https://github.com/letilav0/VISE", None, None, &deps),
            Ok(Target::Recipe(r)) if r.id == "vise"
        ));
        let order = book::install_order(
            &[
                Need {
                    id: "keroseneMulti".into(),
                    min: None,
                },
                Need {
                    id: "vise".into(),
                    min: None,
                },
            ],
            &needs_of,
        )
        .unwrap();
        let ids: Vec<&str> = order.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["vicehook", "kerosene", "keroseneMulti", "vise"]);
    }

    #[test]
    fn library_entries_resolve_to_recipes_blocks_or_generic_installs() {
        assert!(matches!(
            target_for("https://github.com/letilav0/VISE", None, None),
            Ok(Target::Recipe(r)) if r.id == "vise"
        ));
        assert_eq!(
            target_for("https://github.com/ultimatejeeves/vodka-tube", None, None).unwrap_err(),
            "blocked:patch_exe"
        );
        assert_eq!(
            target_for("https://github.com/larpcity/larp", None, None).unwrap_err(),
            "gone"
        );
        assert_eq!(
            target_for("https://evil.example/a/b", None, None).unwrap_err(),
            "nohost"
        );
        match target_for(
            "https://github.com/sebastttt/NoVignette",
            None,
            Some("ViceHook.dll"),
        )
        .unwrap()
        {
            Target::Library { needs, direct, .. } => {
                assert_eq!(
                    needs,
                    [Need {
                        id: "vicehook".into(),
                        min: None
                    }]
                );
                assert!(direct.is_none());
            }
            other => panic!("{other:?}"),
        }
        let store = Direct {
            url: "https://viper-mods.com/mods/viper_trainer.dll?v=0.2.47".into(),
            sha256: "2d108982eec064ad2956892521be90ee93d581571dcc504dc4685d0422fd3c50".into(),
            file: "viper_trainer.dll".into(),
        };
        match target_for(
            "https://viper-mods.com/mods/default-mod",
            Some(store.clone()),
            None,
        )
        .unwrap()
        {
            Target::Library { needs, direct, .. } => {
                assert_eq!(direct, Some(store.clone()));
                assert_eq!(needs[0].id, "viper");
            }
            other => panic!("{other:?}"),
        }
        let evil = Direct {
            url: "https://evil.example/x.dll".into(),
            ..store
        };
        assert_eq!(
            target_for("https://viper-mods.com/mods/x", Some(evil), None).unwrap_err(),
            "nohost"
        );
    }

    #[test]
    fn release_notes_are_shown_as_plain_text() {
        let body =
            "<p align=\"center\"><img src=\"x\"></p>\r\n\r\n\r\n### Fixes\r\n- one &amp; two\r\n";
        assert_eq!(plain_notes(body), "### Fixes\n- one & two");
        let long = "a".repeat(MAX_NOTES + 10);
        assert_eq!(plain_notes(&long).chars().count(), MAX_NOTES + 1);
    }

    #[test]
    fn updates_are_looked_for_at_most_every_six_hours() {
        assert!(due(0, 100_000, false));
        assert!(!due(100_000, 100_000 + 3600, false));
        assert!(due(100_000, 100_000 + 3600, true));
        assert!(due(100_000, 100_000 + UPDATE_EVERY, false));
        assert!(
            due(200_000, 100_000, false),
            "a clock set back does not stop the check"
        );
    }

    #[cfg(windows)]
    #[test]
    fn the_installer_window_runs_the_mods_own_command() {
        let script = wrapper_script(
            Path::new(r"C:\DVR\tools\truekeys\truekeys-installer.exe"),
            &[
                "--install".into(),
                r"E:\Games\GTA VI".into(),
                "--vodka".into(),
            ],
        )
        .unwrap();
        assert!(script.contains("\"C:\\DVR\\tools\\truekeys\\truekeys-installer.exe\" --install \"E:\\Games\\GTA VI\" --vodka\r\n"), "{script}");
        assert!(script.contains("cd /d \"C:\\DVR\\tools\\truekeys\""));
        assert!(script.contains("exit /b %dvr_code%"));
        let bat = wrapper_script(Path::new(r"C:\T\Setup_Arabic.bat"), &[]).unwrap();
        assert!(
            bat.contains("call \"C:\\T\\Setup_Arabic.bat\"\r\n"),
            "{bat}"
        );
        assert!(wrapper_script(Path::new(r"C:\T\a.exe"), &["100%".into()]).is_err());
        assert!(wrapper_script(Path::new(r"C:\T\a.exe"), &["say \"hi\"".into()]).is_err());
    }

    #[test]
    fn a_console_program_is_told_from_a_window_program() {
        let dir = std::env::temp_dir().join(format!("dvr-engine-pe-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let pe = |subsystem: u16| {
            let mut b = vec![0u8; 512];
            b[0] = b'M';
            b[1] = b'Z';
            b[0x3c] = 0x80;
            b[0x80..0x84].copy_from_slice(b"PE\0\0");
            let at = 0x80 + 24 + 68;
            b[at..at + 2].copy_from_slice(&subsystem.to_le_bytes());
            b
        };
        fs::write(dir.join("cli.exe"), pe(3)).unwrap();
        fs::write(dir.join("gui.exe"), pe(2)).unwrap();
        fs::write(dir.join("text.exe"), b"not a program").unwrap();
        assert!(console_program(&dir.join("cli.exe")));
        assert!(!console_program(&dir.join("gui.exe")));
        assert!(!console_program(&dir.join("text.exe")));
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod apply_tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-engine-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: PathBuf, bytes: &[u8]) -> PathBuf {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    fn port_at(exe: PathBuf) -> Port {
        Port::from_program(put(exe, b"MZ")).unwrap()
    }

    fn zip_at(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    fn prepared(target: Target, port: &Port, main: &str, tag: &str) -> Prepared {
        let kind = target.recipe().map_or(Kind::Files, |r| r.kind);
        Prepared {
            id: target.id(),
            target,
            port: port.clone(),
            tag: tag.into(),
            notes: String::new(),
            date: None,
            kind,
            main: Fetch {
                name: main.into(),
                urls: Vec::new(),
                size: None,
                sha: None,
            },
            extra: Vec::new(),
            remote: None,
            local: None,
            needs: Vec::new(),
            replace: false,
        }
    }

    fn recipe(id: &str) -> Target {
        Target::Recipe(book::recipe(id).unwrap())
    }

    fn targets(p: &Prepared, names: &[&str]) -> Vec<PathBuf> {
        let entries: Vec<Entry> = names
            .iter()
            .map(|n| Entry {
                name: (*n).into(),
                size: 1,
            })
            .collect();
        let mut out: Vec<PathBuf> = layout(p, &entries)
            .unwrap()
            .0
            .into_iter()
            .map(|(t, _)| t)
            .collect();
        out.sort();
        out
    }

    #[test]
    fn online_mods_land_beside_the_mods_their_port_loads() {
        let root = scratch("online");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        let vodka = port_at(root.join("Vodka").join("vodka.exe"));
        let sixm = [
            "README.txt",
            "LICENSE.txt",
            "host-source.json",
            "sixm.dll",
            "sixm_host.dll",
        ];
        let larp_mods = root.join("Larp").join("mods");
        let vodka_mods = root.join("Vodka").join("mods");
        assert_eq!(
            targets(
                &prepared(recipe("sixm"), &larp, "sixm-mod-p11.zip", "p11"),
                &sixm
            ),
            [larp_mods.join("sixm.dll"), larp_mods.join("sixm_host.dll")]
        );
        assert_eq!(
            targets(
                &prepared(recipe("sixm"), &vodka, "sixm-mod-p11.zip", "p11"),
                &sixm
            ),
            [
                vodka_mods.join("sixm.dll"),
                vodka_mods.join("sixm_host.dll")
            ]
        );
        let multi = ["Multi.asi", "Multi/settings.ini", "README.md", "LICENSE"];
        assert_eq!(
            targets(
                &prepared(recipe("keroseneMulti"), &larp, "m.zip", "1"),
                &multi
            ),
            [
                larp_mods.join("Multi").join("settings.ini"),
                larp_mods.join("Multi.asi")
            ]
        );
        assert_eq!(
            book::recipe("keroseneMulti").unwrap().needs[0].id,
            "kerosene"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn vise_vicehook_worldsmith_and_emotes_go_where_each_port_reads_them() {
        let root = scratch("places");
        let vodka = port_at(root.join("Vodka").join("vodka.exe"));
        let larp = port_at(root.join("LMB").join("bin").join("larp.exe"));
        let bundle = [
            "VISE-Runner-Bundle-0.6.2-windows-x64/Install-VISE.cmd",
            "VISE-Runner-Bundle-0.6.2-windows-x64/plugins/vise-menu.asi",
            "VISE-Runner-Bundle-0.6.2-windows-x64/plugins/.disabled/hello.asi",
            "VISE-Runner-Bundle-0.6.2-windows-x64/profiles/1.0.2.1.json",
            "VISE-Runner-Bundle-0.6.2-windows-x64/scripts/lib/vise_helpers.luau",
            "VISE-Runner-Bundle-0.6.2-windows-x64/scripts/examples/chaos.luau",
            "VISE-Runner-Bundle-0.6.2-windows-x64/ViceHook.dll",
            "VISE-Runner-Bundle-0.6.2-windows-x64/vise_core.dll",
            "VISE-Runner-Bundle-0.6.2-windows-x64/vise-bundle.json",
            "VISE-Runner-Bundle-0.6.2-windows-x64/vise.ini",
            "VISE-Runner-Bundle-0.6.2-windows-x64/xinput1_4.dll",
        ];
        let v = root.join("Vodka");
        assert_eq!(
            targets(
                &prepared(
                    recipe("vise"),
                    &vodka,
                    "VISE-Runner-Bundle-0.6.2-windows-x64.zip",
                    "v0.6.2"
                ),
                &bundle
            ),
            [
                v.join("ViceHook.dll"),
                v.join("plugins").join(".disabled").join("hello.asi"),
                v.join("plugins").join("vise-menu.asi"),
                v.join("profiles").join("1.0.2.1.json"),
                v.join("scripts").join("lib").join("vise_helpers.luau"),
                v.join("vise-bundle.json"),
                v.join("vise.ini"),
                v.join("vise_core.dll"),
                v.join("xinput1_4.dll"),
            ]
        );
        let hook = [
            "bin/ViceHook.dll",
            "bin/ViceMenu.asi",
            "docs/INSTALL.md",
            "SDK/lib/ViceHook.lib",
            "install.bat",
        ];
        assert_eq!(
            targets(
                &prepared(
                    recipe("vicehook"),
                    &vodka,
                    "ViceHook-0.11.0-windows-x64.zip",
                    "v0.11.0"
                ),
                &hook
            ),
            [
                v.join("mods").join("ViceHook.dll"),
                v.join("mods").join("ViceMenu.asi")
            ]
        );
        assert_eq!(
            targets(
                &prepared(
                    recipe("worldsmith"),
                    &vodka,
                    "worldsmith.asi",
                    "v2026.12.16"
                ),
                &[]
            ),
            [v.join("mods").join("worldsmith.asi")]
        );
        assert_eq!(
            targets(
                &prepared(recipe("worldsmith"), &larp, "worldsmith.dll", "v2026.12.16"),
                &[]
            ),
            [root.join("LMB").join("mods").join("worldsmith.dll")]
        );
        let emotes = [
            "plugins/vi-emotes-pose.asi",
            "scripts/vi_emotes.luau",
            "scripts/vi_emotes/poses/a.vian",
        ];
        let bin = root.join("LMB").join("bin");
        assert_eq!(
            targets(
                &prepared(
                    recipe("viceEmotes"),
                    &larp,
                    "VI-Emotes-v1.1.1.zip",
                    "v1.1.1"
                ),
                &emotes
            ),
            [
                bin.join("plugins").join("vi-emotes-pose.asi"),
                bin.join("scripts")
                    .join("vi_emotes")
                    .join("poses")
                    .join("a.vian"),
                bin.join("scripts").join("vi_emotes.luau"),
            ]
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn car_mods_go_where_their_loader_reads_them() {
        let root = scratch("cars");
        let vodka = port_at(root.join("Vodka").join("vodka.exe"));
        let larp = port_at(root.join("LMB").join("bin").join("larp.exe"));
        let v = root.join("Vodka");
        let m = v.join("mods");
        let bin = root.join("LMB").join("bin");
        let place = |id: &str, port: &Port, main: &str, names: &[&str]| {
            targets(&prepared(recipe(id), port, main, "v1"), names)
        };
        assert_eq!(
            place(
                "viceGarage",
                &vodka,
                "garage-1.2.0.zip",
                &[
                    "scripts/garage/main.lua",
                    "scripts/garage/manifest.ini",
                    "scripts/garage/README.md"
                ]
            ),
            [
                m.join("scripts").join("garage").join("README.md"),
                m.join("scripts").join("garage").join("main.lua"),
                m.join("scripts").join("garage").join("manifest.ini"),
            ]
        );
        assert_eq!(
            place(
                "viStance",
                &larp,
                "VI-Stance-v0.8.6-alpha.1-windows-x64.zip",
                &[
                    "plugins/vi-stance.asi",
                    "plugins/vi-stance/ui/vi_stance.luau",
                    "scripts/lib/vise_stance_app.luau"
                ]
            ),
            [
                bin.join("plugins")
                    .join("vi-stance")
                    .join("ui")
                    .join("vi_stance.luau"),
                bin.join("plugins").join("vi-stance.asi"),
                bin.join("scripts").join("lib").join("vise_stance_app.luau"),
            ]
        );
        assert_eq!(
            place(
                "drivingOverhaul",
                &vodka,
                "DrivingOverhaul-v0.1.4.zip",
                &["DrivingOverhaul.asi", "README.md", "LICENSE"]
            ),
            [m.join("DrivingOverhaul.asi")]
        );
        assert_eq!(
            place("villainFps", &vodka, "villain_fpv.dll", &[]),
            [m.join("villain_fpv.dll")]
        );
        assert_eq!(
            place(
                "persistentCars",
                &larp,
                "PersistentCars-v1.0.0.zip",
                &[
                    "README.md",
                    "mods/PersistentCars.asi",
                    "mods/PersistentCars/sounds/open.wav"
                ]
            ),
            [
                root.join("LMB")
                    .join("mods")
                    .join("PersistentCars")
                    .join("sounds")
                    .join("open.wav"),
                root.join("LMB").join("mods").join("PersistentCars.asi"),
            ]
        );
        let mut care = prepared(recipe("vehicleCare"), &vodka, "vehicle-care.asi", "v1.1.0");
        care.extra.push(Fetch {
            name: "vehicle-care.ini".into(),
            urls: Vec::new(),
            size: None,
            sha: None,
        });
        assert_eq!(
            targets(&care, &[]),
            [m.join("vehicle-care.asi"), m.join("vehicle-care.ini")]
        );
        assert_eq!(
            place(
                "vehicleUnlock",
                &vodka,
                "all-vehicle-unlock-register-1.13.0.zip",
                &[
                    "mods/AVURKeyless.asi",
                    "mods/scripts/all-vehicle-unlock-register/main.lua",
                    "mods/scripts/all-vehicle-unlock-register/pricecap.txt"
                ]
            ),
            [
                m.join("AVURKeyless.asi"),
                m.join("scripts")
                    .join("all-vehicle-unlock-register")
                    .join("main.lua"),
                m.join("scripts")
                    .join("all-vehicle-unlock-register")
                    .join("pricecap.txt"),
            ]
        );
        assert_eq!(
            place(
                "phoneKit",
                &vodka,
                "dazacode.phone-kit-0.3.0.zip",
                &[
                    "dazacode.phone-kit/mod.json",
                    "dazacode.phone-kit/plugins/phone-kit.asi",
                    "dazacode.phone-kit/plugins/PhoneKit/phone-kit-host.exe",
                    "dazacode.phone-kit/scripts/phone_kit_runtime.luau"
                ]
            ),
            [
                v.join("plugins")
                    .join("PhoneKit")
                    .join("phone-kit-host.exe"),
                v.join("plugins").join("phone-kit.asi"),
                v.join("scripts").join("phone_kit_runtime.luau"),
            ]
        );
        assert_eq!(
            place(
                "realGarages",
                &vodka,
                "real-garages-vi-0.8.0.zip",
                &[
                    "scripts/real_garages.luau",
                    "scripts/lib/real_garages_core.luau",
                    "scripts/phone_kit/apps/sunshine/app.json",
                    "LICENSE"
                ]
            ),
            [
                v.join("scripts").join("lib").join("real_garages_core.luau"),
                v.join("scripts")
                    .join("phone_kit")
                    .join("apps")
                    .join("sunshine")
                    .join("app.json"),
                v.join("scripts").join("real_garages.luau"),
            ]
        );
        assert_eq!(
            place("gta6Wheel", &vodka, "gta6_wheel.dll", &[]),
            [m.join("gta6_wheel.dll")]
        );
        assert_eq!(
            place(
                "wheelBridge",
                &vodka,
                "WheelBridge-0.7.3-beta.zip",
                &[
                    "WheelBridge-0.7.3-beta/WheelBridge.asi",
                    "WheelBridge-0.7.3-beta/WheelBridge.ini",
                    "WheelBridge-0.7.3-beta/WheelBridge/skins/classic/skin.ini",
                    "WheelBridge-0.7.3-beta/START-HERE.txt"
                ]
            ),
            [
                m.join("WheelBridge")
                    .join("skins")
                    .join("classic")
                    .join("skin.ini"),
                m.join("WheelBridge.asi"),
                m.join("WheelBridge.ini"),
            ]
        );
        assert_eq!(
            place("safeExit", &vodka, "SafeExit.dll", &[]),
            [m.join("SafeExit.dll")]
        );
        assert_eq!(
            place(
                "leonidaMap",
                &vodka,
                "Leonida-Map-Tracker-1.29.zip",
                &[
                    "Leonida-Map-Tracker-1.29/README.md",
                    "Leonida-Map-Tracker-1.29/mods/LeonidaMap/data/calibration.json",
                    "Leonida-Map-Tracker-1.29/mods/LeonidaNativeMap.asi"
                ]
            ),
            [
                m.join("LeonidaMap").join("data").join("calibration.json"),
                m.join("LeonidaNativeMap.asi"),
            ]
        );
        for id in ["gta6Wheel", "wheelBridge", "safeExit", "leonidaMap"] {
            assert!(book::recipe(id).unwrap().plan_for(Family::Larp).is_none());
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn lua_mods_and_phone_apps_switch_off_by_their_one_entry_file() {
        let root = scratch("lua-off");
        let vodka = port_at(root.join("Vodka").join("vodka.exe"));
        let v = root.join("Vodka");
        let garage = v.join("mods").join("scripts").join("garage");
        assert_eq!(
            parked_path(&vodka, &garage.join("main.lua")),
            Some(garage.join("main.lua.off"))
        );
        assert_eq!(parked_path(&vodka, &garage.join("manifest.ini")), None);
        assert_eq!(
            parked_path(&vodka, &v.join("mods").join("main.lua")),
            None,
            "only a mod's own folder under scripts"
        );
        let app = v
            .join("scripts")
            .join("phone_kit")
            .join("apps")
            .join("sunshine");
        assert_eq!(
            parked_path(&vodka, &app.join("app.json")),
            Some(app.join("app.json.off"))
        );
        assert_eq!(parked_path(&vodka, &app.join("index.html")), None);
        assert_eq!(
            parked_path(&vodka, &v.join("scripts").join("real_garages.luau")),
            Some(
                v.join("scripts")
                    .join(".disabled")
                    .join("real_garages.luau")
            )
        );
        let lua = put(garage.join("main.lua"), b"-- garage");
        put(garage.join("manifest.ini"), b"id = garage");
        save(
            &vodka.key(),
            Installed {
                id: "viceGarage".into(),
                tag: "v0.21.1".into(),
                sha256: String::new(),
                verified: true,
                family: Family::Vodka,
                files: vec![lua.clone(), garage.join("manifest.ini")],
                backups: Vec::new(),
                tool: None,
                off: false,
                by: None,
                version: None,
                source: None,
                kind: Some(Kind::Files),
                parked: Vec::new(),
                uninstall: None,
                needs: Vec::new(),
                date: None,
            },
        )
        .unwrap();
        set_on("viceGarage", &vodka, false).unwrap();
        assert!(!lua.exists());
        assert!(garage.join("main.lua.off").is_file());
        assert!(garage.join("manifest.ini").is_file());
        let found = inst::found_in_place(book::recipe("viceGarage").unwrap(), &vodka).unwrap();
        assert!(found.off);
        set_on("viceGarage", &vodka, true).unwrap();
        assert!(lua.is_file());
        uninstall("viceGarage", &vodka).unwrap();
        assert!(!garage.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn vice_link_follows_its_mods_folder_keeps_player_files_and_rolls_back() {
        let root = scratch("vicelink");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        let mods = root.join("Larp").join("mods");
        let first = root.join("first.zip");
        zip_at(
            &first,
            &[
                ("Install-ViceLink.cmd", b"@echo off"),
                ("install.ps1", b"param()"),
                ("README.md", b"readme"),
                ("mods/ViceLink.dll", b"MZ link 1"),
                ("mods/ViceLink/rvas.json", b"{\"v\":1}"),
                ("mods/ViceLink/cloudflared.exe", b"MZ tunnel"),
            ],
        );
        let second = root.join("second.zip");
        zip_at(
            &second,
            &[
                ("ViceLink-v0.25.0/Install-ViceLink.cmd", b"@echo off"),
                ("ViceLink-v0.25.0/mods/ViceLink.dll", b"MZ link 2"),
                ("ViceLink-v0.25.0/mods/ViceLink/rvas.json", b"{\"v\":2}"),
                ("ViceLink-v0.25.0/mods/ViceLink/fonts.dat", b"fonts"),
                ("ViceLink-v0.25.0/mods/ViceLink/mp.ini", b"name = default"),
            ],
        );
        put(mods.join("GotTwoApplesMP.dll"), b"MZ old");
        let stray = root
            .join("Larp")
            .join("bin")
            .join("mods")
            .join("ViceLink.dll");
        put(stray.clone(), b"MZ stray");
        let ctx = Ctx::new(|| {});
        let key = "test/vicelink";
        assert!(coop_mods(&larp).is_empty());
        let p1 = prepared(
            recipe("viceLink"),
            &larp,
            "ViceLink-v0.24.0-FULL.zip",
            "v0.24.0",
        );
        apply_files(&p1, &first, &BTreeMap::new(), "aa", key, None, &ctx).unwrap();
        assert_eq!(fs::read(mods.join("ViceLink.dll")).unwrap(), b"MZ link 1");
        assert!(mods.join("ViceLink").join("cloudflared.exe").is_file());
        assert!(!mods.join("GotTwoApplesMP.dll").exists());
        assert!(
            !stray.exists(),
            "a copy LarpCity would load twice is set aside"
        );
        assert!(!mods.join("README.md").exists() && !mods.join("install.ps1").exists());
        assert_eq!(
            coop_mods(&larp),
            [("viceLink".to_owned(), "Vice Link".to_owned())]
        );
        set_on("viceLink", &larp, false).unwrap();
        assert!(
            coop_mods(&larp).is_empty(),
            "a switched off mod asks nothing at Play"
        );
        set_on("viceLink", &larp, true).unwrap();
        assert_eq!(coop_mods(&larp).len(), 1);

        put(mods.join("ViceLink").join("mp.ini"), b"name = player");
        put(mods.join("ViceLink").join("account.dat"), b"sealed");
        let p2 = prepared(
            recipe("viceLink"),
            &larp,
            "ViceLink-v0.25.0-FULL.zip",
            "v0.25.0",
        );
        apply_files(&p2, &second, &BTreeMap::new(), "bb", key, None, &ctx).unwrap();
        assert_eq!(fs::read(mods.join("ViceLink.dll")).unwrap(), b"MZ link 2");
        assert!(
            mods.join("ViceLink").join("fonts.dat").is_file(),
            "a new file in their mods folder comes along, even inside a top folder"
        );
        assert_eq!(
            fs::read(mods.join("ViceLink").join("mp.ini")).unwrap(),
            b"name = player"
        );
        assert_eq!(
            fs::read(mods.join("ViceLink").join("account.dat")).unwrap(),
            b"sealed"
        );
        assert_eq!(
            previous_tag(&larp.key(), "viceLink").as_deref(),
            Some("v0.24.0")
        );

        rollback("viceLink", &larp).unwrap();
        assert_eq!(fs::read(mods.join("ViceLink.dll")).unwrap(), b"MZ link 1");
        assert!(mods.join("ViceLink").join("cloudflared.exe").is_file());
        assert_eq!(
            fs::read(mods.join("ViceLink").join("mp.ini")).unwrap(),
            b"name = player"
        );

        uninstall("viceLink", &larp).unwrap();
        assert!(!mods.join("ViceLink.dll").exists());
        assert!(!mods.join("ViceLink").join("rvas.json").exists());
        assert_eq!(
            fs::read(mods.join("ViceLink").join("mp.ini")).unwrap(),
            b"name = player"
        );
        assert_eq!(
            fs::read(mods.join("ViceLink").join("account.dat")).unwrap(),
            b"sealed"
        );
        assert!(mods.join("GotTwoApplesMP.dll").is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_mod_that_renamed_its_file_never_loads_twice() {
        let ctx = Ctx::new(|| {});
        for by_hand in [false, true] {
            let root = scratch(if by_hand { "renamed-hand" } else { "renamed" });
            let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
            let mods = root.join("Larp").join("mods");
            let (old, new) = (mods.join("villain_fps.dll"), mods.join("villain_fpv.dll"));
            let ini = mods.join("villain_fps.ini");
            let key = "test/renamed";
            let mut first = prepared(recipe("villainFps"), &larp, "villain_fpv.dll", "v1.4.0");
            if by_hand {
                put(old.clone(), b"MZ by hand");
            } else {
                let file = root.join("first.dll");
                put(file.clone(), b"MZ first");
                apply_files(&first, &file, &BTreeMap::new(), "a", key, None, &ctx).unwrap();
                fs::rename(&new, &old).unwrap();
                let mut record = read_manifest(&larp.key(), "villainFps").unwrap();
                record.files = vec![old.clone()];
                save(&larp.key(), record).unwrap();
            }
            put(ini.clone(), b"manual = true");
            let file = root.join("second.dll");
            put(file.clone(), b"MZ second");
            first.tag = "v1.5.2".into();
            apply_files(&first, &file, &BTreeMap::new(), "b", key, None, &ctx).unwrap();
            assert_eq!(fs::read(&new).unwrap(), b"MZ second");
            assert!(!old.exists(), "by hand {by_hand}");
            assert_eq!(fs::read(&ini).unwrap(), b"manual = true");
            if !by_hand {
                rollback("villainFps", &larp).unwrap();
                assert!(old.is_file() && !new.exists());
            }
        }
    }

    #[test]
    fn a_first_setting_is_made_once_and_the_players_change_outlives_an_update() {
        let root = scratch("firstset");
        let layer = root.join("Mandy").join("bin").join("leonida.exe");
        let port = Port {
            family: Family::Mandy,
            ..port_at(layer.clone())
        };
        let mods = port.dir(Dest::Mods).unwrap();
        let zip = root.join("sea.zip");
        zip_at(&zip, &[("VI-SeaLevel.asi", b"MZ sea")]);
        let ctx = Ctx::new(|| {});
        let key = "test/sealevel";
        let ini = mods.join("VI-SeaLevel.ini");
        let first = prepared(recipe("seaLevel"), &port, "VI-SeaLevel.zip", "v1.0.0");
        apply_files(&first, &zip, &BTreeMap::new(), "aa", key, None, &ctx).unwrap();
        assert_eq!(fs::read_to_string(&ini).unwrap(), "menu_key=F9\r\n");
        put(ini.clone(), b"menu_key=F2\r\nheight=4\r\n");
        let next = prepared(recipe("seaLevel"), &port, "VI-SeaLevel.zip", "v1.1.0");
        apply_files(&next, &zip, &BTreeMap::new(), "bb", key, None, &ctx).unwrap();
        assert_eq!(
            fs::read_to_string(&ini).unwrap(),
            "menu_key=F2\r\nheight=4\r\n"
        );
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        let there = prepared(recipe("seaLevel"), &larp, "VI-SeaLevel.zip", "v1.0.0");
        apply_files(&there, &zip, &BTreeMap::new(), "aa", key, None, &ctx).unwrap();
        assert!(!larp
            .dir(Dest::Mods)
            .unwrap()
            .join("VI-SeaLevel.ini")
            .exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_download_shows_its_speed_and_time_left_from_real_bytes() {
        let start = Instant::now();
        let mut rate = Rate {
            file: "VI-Emotes-v1.2.1.zip".into(),
            sample: (start, 0),
            speed: None,
        };
        assert_eq!(pace(&mut rate, start, 0, 100 << 20), (None, None));
        let one = start + std::time::Duration::from_secs(2);
        let (speed, left) = pace(&mut rate, one, 20 << 20, 100 << 20);
        assert_eq!(speed, Some(10 << 20), "20 MB in 2 seconds");
        assert_eq!(left, Some(8), "80 MB left at 10 MB a second");
        let two = one + std::time::Duration::from_secs(1);
        let (speed, _) = pace(&mut rate, two, 40 << 20, 100 << 20);
        let speed = speed.unwrap() as i64;
        assert!(
            (speed - (14 << 20)).abs() <= 1,
            "the new second counts for 40 percent: {speed}"
        );
        let (_, left) = pace(&mut rate, two, 100 << 20, 100 << 20);
        assert_eq!(left, None, "nothing left");
    }

    #[test]
    fn a_mod_another_tool_put_in_can_be_removed() {
        let root = scratch("found-remove");
        let bin = root.join("WHISKEY LAUNCHER").join("bin");
        let larp = port_at(bin.join("larp.exe"));
        put(bin.join("mfg").join("MFGUnlocker.dll"), b"mfg");
        put(
            bin.join("mfg").join(inst::WHISKEY_RECORD),
            br#"{"version":"v1.4.0","source":"github"}"#,
        );
        let mfg = book::recipe("mfgUnlocker").unwrap();
        assert!(inst::found_in_place(mfg, &larp).is_some());
        uninstall("mfgUnlocker", &larp).unwrap();
        assert!(
            !bin.join("mfg").exists(),
            "Whiskey's add-on folder goes with its record"
        );
        assert!(inst::found_in_place(mfg, &larp).is_none());

        let vodka = port_at(root.join("Vodka").join("vodka.exe"));
        let mods = root.join("Vodka").join("mods");
        put(mods.join("Kerosene.asi"), b"menu");
        put(mods.join("Kerosene").join("settings.json"), b"mine");
        put(mods.join("Other.asi"), b"other");
        let kerosene = book::recipe("kerosene").unwrap();
        assert!(inst::found_in_place(kerosene, &vodka).is_some());
        uninstall("kerosene", &vodka).unwrap();
        assert!(!mods.join("Kerosene.asi").exists());
        assert_eq!(
            fs::read(mods.join("Kerosene").join("settings.json")).unwrap(),
            b"mine",
            "the mod's own settings folder stays"
        );
        assert!(mods.join("Other.asi").is_file());
        assert!(inst::found_in_place(kerosene, &vodka).is_none());

        put(mods.join("Kerosene.asi"), b"menu");
        save(
            "test-found-other-port",
            Installed {
                id: "kerosene".into(),
                tag: "v1".into(),
                sha256: String::new(),
                verified: false,
                family: vodka.family,
                files: vec![mods.join("Kerosene.asi")],
                backups: Vec::new(),
                tool: None,
                off: false,
                by: None,
                version: None,
                source: None,
                kind: None,
                parked: Vec::new(),
                uninstall: None,
                needs: Vec::new(),
                date: None,
            },
        )
        .unwrap();
        let refused = uninstall("kerosene", &vodka).unwrap_err();
        assert!(refused.contains("another port"), "{refused}");
        assert!(
            mods.join("Kerosene.asi").is_file(),
            "another port's DVR install keeps its file"
        );
        let _ = fs::remove_dir_all(store().join("test-found-other-port"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn one_online_mod_per_port() {
        let root = scratch("one-online");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        let multi = book::recipe("keroseneMulti").unwrap();
        assert_eq!(online_conflict(multi, &larp), None);
        put(root.join("Larp").join("mods").join("sixm.dll"), b"MZ");
        put(root.join("Larp").join("mods").join("sixm_host.dll"), b"MZ");
        assert_eq!(online_conflict(multi, &larp).as_deref(), Some("sixm"));
        assert_eq!(online_conflict(book::recipe("sixm").unwrap(), &larp), None);
        let mods = root.join("Larp").join("mods");
        for name in ["sixm.dll", "sixm_host.dll"] {
            fs::rename(mods.join(name), mods.join(format!("{name}.off"))).unwrap();
        }
        assert_eq!(
            online_conflict(multi, &larp),
            None,
            "an online mod that is off"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn vise_installs_on_vodka_updates_rolls_back_switches_and_comes_out_clean() {
        let root = scratch("vise-vodka");
        let vodka = port_at(root.join("Vodka").join("vodka.exe"));
        let v = root.join("Vodka");
        let mut loader = b"MZ proxy ".to_vec();
        loader.extend("vise_core.dll".encode_utf16().flat_map(u16::to_le_bytes));
        let make = |path: &Path, core: &[u8]| {
            zip_at(
                path,
                &[
                    ("VISE/xinput1_4.dll", &loader),
                    ("VISE/vise_core.dll", core),
                    ("VISE/ViceHook.dll", b"MZ bridge"),
                    ("VISE/vise.ini", b"[core]\nfresh=1\n"),
                    ("VISE/profiles/1.0.2.1.json", b"{}"),
                    ("VISE/plugins/vise-menu.asi", b"MZ menu"),
                    ("VISE/scripts/lib/vise_helpers.luau", b"return {}"),
                ],
            )
        };
        let first = root.join("first.zip");
        let second = root.join("second.zip");
        make(&first, b"MZ core 1");
        make(&second, b"MZ core 2");
        put(v.join("vise.ini"), b"[core]\nmine=1\n");
        put(
            v.join("plugins").join("ViceHook.dll"),
            b"MZ old standalone hook",
        );
        let ctx = Ctx::new(|| {});
        let key = "test/vise";
        let p1 = prepared(
            recipe("vise"),
            &vodka,
            "VISE-Runner-Bundle-0.6.1-windows-x64.zip",
            "v0.6.1",
        );
        apply_files(&p1, &first, &BTreeMap::new(), "aa", key, None, &ctx).unwrap();
        assert_eq!(fs::read(v.join("vise_core.dll")).unwrap(), b"MZ core 1");
        assert_eq!(
            fs::read(v.join("vise.ini")).unwrap(),
            b"[core]\nmine=1\n",
            "the player's vise.ini stays"
        );
        assert!(
            !v.join("plugins").join("ViceHook.dll").exists(),
            "the standalone ViceHook copy is set aside"
        );
        let ini = fs::read_to_string(v.join("ViceHook.ini")).unwrap();
        assert!(ini.contains("reload_key") && ini.contains("145"), "{ini}");
        let m = read_manifest(&vodka.key(), "vise").unwrap();
        assert_eq!(m.tag, "v0.6.1");
        assert!(m.files.iter().all(|f| !f.ends_with("vise.ini")));

        let p2 = prepared(
            recipe("vise"),
            &vodka,
            "VISE-Runner-Bundle-0.6.2-windows-x64.zip",
            "v0.6.2",
        );
        apply_files(&p2, &second, &BTreeMap::new(), "bb", key, None, &ctx).unwrap();
        assert_eq!(fs::read(v.join("vise_core.dll")).unwrap(), b"MZ core 2");
        assert_eq!(
            previous_tag(&vodka.key(), "vise").as_deref(),
            Some("v0.6.1")
        );

        set_on("vise", &vodka, false).unwrap();
        assert!(!v.join("xinput1_4.dll").exists());
        assert!(
            v.join("xinput1_4.dll.off").is_file(),
            "VISE's own off switch"
        );
        assert!(v
            .join("plugins")
            .join(".disabled")
            .join("vise-menu.asi")
            .is_file());
        assert!(v.join("vise_core.dll").is_file());
        assert!(read_manifest(&vodka.key(), "vise").unwrap().off);
        set_on("vise", &vodka, true).unwrap();
        assert!(v.join("xinput1_4.dll").is_file());
        assert!(v.join("plugins").join("vise-menu.asi").is_file());

        rollback("vise", &vodka).unwrap();
        assert_eq!(fs::read(v.join("vise_core.dll")).unwrap(), b"MZ core 1");
        assert_eq!(read_manifest(&vodka.key(), "vise").unwrap().tag, "v0.6.1");
        assert_eq!(previous_tag(&vodka.key(), "vise"), None);

        uninstall("vise", &vodka).unwrap();
        assert!(!v.join("vise_core.dll").exists());
        assert!(!v.join("xinput1_4.dll").exists());
        assert_eq!(fs::read(v.join("vise.ini")).unwrap(), b"[core]\nmine=1\n");
        assert_eq!(
            fs::read(v.join("plugins").join("ViceHook.dll")).unwrap(),
            b"MZ old standalone hook",
            "the set-aside copy comes back"
        );
        assert!(read_manifest(&vodka.key(), "vise").is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_foreign_loader_is_never_overwritten_unless_the_player_says_replace() {
        let root = scratch("slot");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        let slot = put(
            root.join("Larp").join("bin").join("dxgi.dll"),
            b"MZ someone else",
        );
        let archive = put(root.join("dxgi.dll"), b"MZ ultrawide");
        let ultrawide = || {
            prepared(
                Target::Recipe(book::recipe("viUltrawide").unwrap()),
                &larp,
                "dxgi.dll",
                "v1",
            )
        };
        let apply = |p: &Prepared| {
            apply_files(
                p,
                &archive,
                &BTreeMap::new(),
                "x",
                "test/k",
                None,
                &Ctx::new(|| {}),
            )
        };
        assert_eq!(apply(&ultrawide()).unwrap_err(), "conflict:dxgi.dll:");
        assert_eq!(fs::read(&slot).unwrap(), b"MZ someone else");
        let owner: Installed = serde_json::from_value(serde_json::json!({
            "id": "reshade-like", "tag": "v1", "sha256": "x", "verified": false, "family": "larp",
            "files": [slot.clone()], "backups": [], "tool": null
        }))
        .unwrap();
        assert_eq!(
            loader_conflict(&slot, &[], &[owner]).as_deref(),
            Some("conflict:dxgi.dll:reshade-like")
        );
        let mut replace = ultrawide();
        replace.replace = true;
        apply(&replace).unwrap();
        assert_eq!(fs::read(&slot).unwrap(), b"MZ ultrawide");
        uninstall("viUltrawide", &larp).unwrap();
        assert_eq!(
            fs::read(&slot).unwrap(),
            b"MZ someone else",
            "the replaced loader comes back from its backup"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn kerosene_on_a_port_that_loads_mods_itself_leaves_the_loader_slot_alone() {
        let root = scratch("kero-vodka");
        let vodka = port_at(root.join("Vodka").join("vodka.exe"));
        let vise_loader = put(root.join("Vodka").join("xinput1_4.dll"), b"MZ vise loader");
        let archive = root.join("Kerosene-0.13.0-larp.zip");
        zip_at(
            &archive,
            &[
                ("install.bat", b"@echo off"),
                ("INSTALL-larp.txt", b"read me"),
                ("bin/xinput1_4.dll", b"MZ kerosene loader"),
                ("mods/ViceHook.dll", b"MZ hook 0.10.1"),
                ("mods/Kerosene.asi", b"MZ kerosene"),
                ("mods/Kerosene/lang/en.json", b"{}"),
            ],
        );
        let p = prepared(
            recipe("kerosene"),
            &vodka,
            "Kerosene-0.13.0-larp.zip",
            "v0.13.0",
        );
        let entries = route::list_local(&archive).unwrap();
        let (writes, _, needs) = layout(&p, &entries).unwrap();
        let names: Vec<String> = writes
            .iter()
            .map(|(path, _)| label(&vodka, path).1)
            .collect();
        assert_eq!(names, ["Kerosene.asi", "Kerosene/lang/en.json"]);
        assert_eq!(
            needs.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
            ["vicehook"]
        );
        assert!(book::recipe("kerosene")
            .unwrap()
            .needs
            .iter()
            .any(|n| n.id == "vicehook"));
        apply_files(
            &p,
            &archive,
            &BTreeMap::new(),
            "x",
            "test/kv",
            None,
            &Ctx::new(|| {}),
        )
        .unwrap();
        let mods = root.join("Vodka").join("mods");
        assert_eq!(fs::read(&vise_loader).unwrap(), b"MZ vise loader");
        assert!(mods.join("Kerosene.asi").is_file());
        assert!(mods.join("Kerosene").join("lang").join("en.json").is_file());
        assert!(
            !mods.join("ViceHook.dll").exists(),
            "ViceHook comes from its own recipe, newest wins"
        );
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        let p = prepared(
            recipe("kerosene"),
            &larp,
            "Kerosene-0.13.0-larp.zip",
            "v0.13.0",
        );
        let (writes, _, _) = layout(&p, &entries).unwrap();
        assert!(writes
            .iter()
            .all(|(path, _)| !path.ends_with("xinput1_4.dll")));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn each_port_family_switches_a_mod_off_its_own_way() {
        let root = scratch("switch");
        let cases = [
            ("vodka", root.join("V").join("vodka.exe"), "x.asi.disabled"),
            (
                "tequila",
                root.join("T").join("tequila.exe"),
                "disabled/x.asi",
            ),
            (
                "larp",
                root.join("L").join("bin").join("larp.exe"),
                "x.asi.off",
            ),
        ];
        for (name, exe, parked) in cases {
            let port = port_at(exe);
            let mods = port.dir(Dest::Mods).unwrap();
            let archive = root.join(format!("{name}.zip"));
            zip_at(
                &archive,
                &[
                    ("Mod-1.0/mods/x.asi", b"MZ plain"),
                    ("Mod-1.0/mods/x.ini", b"a=1"),
                ],
            );
            let target = target_for("https://github.com/t-switch/x", None, None).unwrap();
            let p = prepared(target, &port, "Mod-1.0.zip", "v1");
            apply_files(
                &p,
                &archive,
                &BTreeMap::new(),
                "x",
                "test/s",
                None,
                &Ctx::new(|| {}),
            )
            .unwrap();
            let id = library_id("https://github.com/t-switch/x");
            assert!(mods.join("x.asi").is_file(), "{name}");
            set_on(&id, &port, false).unwrap();
            assert!(!mods.join("x.asi").exists(), "{name}");
            assert!(at(&mods, parked).is_file(), "{name}: {parked}");
            assert!(mods.join("x.ini").is_file(), "{name}: settings stay");
            set_on(&id, &port, true).unwrap();
            assert!(mods.join("x.asi").is_file(), "{name}");
            uninstall(&id, &port).unwrap();
            assert!(
                !mods.join("x.asi").exists() && !mods.join("x.ini").exists(),
                "{name}"
            );
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_needed_mod_cannot_be_removed_first() {
        let root = scratch("needed");
        let larp = port_at(root.join("Larp").join("bin").join("larp.exe"));
        put(root.join("Larp/mods/Kerosene.asi"), b"MZ");
        let multi = root.join("multi.zip");
        zip_at(
            &multi,
            &[("Multi.asi", b"MZ"), ("Multi/settings.ini", b"a")],
        );
        let p = prepared(recipe("keroseneMulti"), &larp, "m.zip", "1.1.1");
        apply_files(
            &p,
            &multi,
            &BTreeMap::new(),
            "x",
            "test/n",
            None,
            &Ctx::new(|| {}),
        )
        .unwrap();
        assert_eq!(
            dependents("kerosene", &larp).as_deref(),
            Some("keroseneMulti")
        );
        let _ = fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod survey {
    use super::*;

    #[test]
    #[ignore]
    fn the_whole_library_routes() {
        let Ok(path) = std::env::var("DVR_LISTINGS") else {
            return;
        };
        let data: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
        let mut tally: BTreeMap<String, usize> = BTreeMap::new();
        let patterns: Vec<String> = GENERIC.iter().map(|s| (*s).to_owned()).collect();
        for (key, info) in data.as_object().unwrap() {
            let source = format!("https://{key}");
            let outcome = |family: Family| -> String {
                if let Some(r) = book::recipe_for(&source) {
                    return if r.plan_for(family).is_some() {
                        "recipe".into()
                    } else {
                        "recipe-other-port".into()
                    };
                }
                if let Some(why) = book::blocked(&source) {
                    return format!("blocked:{why}");
                }
                let names: Vec<String> = info["assets"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| a.as_str().unwrap().to_owned())
                    .collect();
                let refs: Vec<&str> = names.iter().map(String::as_str).collect();
                let repo_name = key.rsplit('/').next();
                let order = book::pick_all(&refs, &patterns, &[], Some(family), repo_name);
                if order.is_empty() {
                    return "noasset".into();
                }
                let mut tried = String::new();
                for at in order {
                    let name = refs[at];
                    let route = if is_zip(name) {
                        match &info["zips"][name] {
                            serde_json::Value::Array(list) => {
                                let entries: Vec<Entry> = list
                                    .iter()
                                    .map(|e| Entry {
                                        name: e[0].as_str().unwrap().to_owned(),
                                        size: e[1].as_u64().unwrap_or(0),
                                    })
                                    .collect();
                                route::zip(&entries, family)
                            }
                            _ => {
                                tried = format!("unlisted [{name}]");
                                continue;
                            }
                        }
                    } else {
                        route::raw(name, family)
                    };
                    match route {
                        Ok(r) => {
                            let shown: Vec<String> = r
                                .places
                                .iter()
                                .take(5)
                                .map(|p| format!("{:?}/{}", p.to, p.rel))
                                .collect();
                            return format!(
                                "{} [{name}] {} needs={:?} run={:?}",
                                format!("{:?}", r.kind).to_lowercase(),
                                shown.join(" "),
                                r.needs.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(),
                                r.run
                            );
                        }
                        Err(e) => {
                            tried = format!("err:{e} [{name}]");
                            continue;
                        }
                    };
                }
                tried
            };
            let larp = outcome(Family::Larp);
            let vodka = outcome(Family::Vodka);
            println!("{key}: larp={larp} vodka={vodka}");
            let kind = |o: &str| o.split([' ', '[']).next().unwrap_or("").to_owned();
            *tally.entry(format!("larp {}", kind(&larp))).or_default() += 1;
            *tally.entry(format!("vodka {}", kind(&vodka))).or_default() += 1;
        }
        for (k, v) in tally {
            println!("TALLY {k}: {v}");
        }
    }
}

#[cfg(test)]
mod live {
    use super::*;

    #[test]
    #[ignore]
    fn real_releases_resolve_to_a_plan_before_anything_is_downloaded() {
        let dir = std::env::temp_dir().join(format!("dvr-live-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let program = std::env::var("DVR_LIVE_PORT").unwrap_or_else(|_| "vodka".into());
        let from = std::env::var("DVR_LIVE_FROM").map_or(0, |n| n.parse().unwrap());
        let exe = dir.join("Port").join(format!("{program}.exe"));
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, b"MZ").unwrap();
        let mut vodka = Port::from_program(exe).unwrap();
        vodka.game = Some(dir.join("Game"));
        let sources = [
            "https://github.com/letilav0/VISE",
            "https://github.com/0x000NULL/vicehook",
            "https://github.com/skicarver522/VI-Emotes",
            "https://git.gtahub.st/WorldSmith/WorldSmithTrainerVI",
            "https://github.com/FiveNine/truekeys",
            "https://github.com/sebastttt/NoVignette",
            "https://github.com/Alexr03/x3Vice",
            "https://github.com/ghstace/ghst-trainer",
            "https://github.com/embrayage/VI-Stance",
            "https://github.com/atef1995/gta6-driving-overhaul",
            "https://github.com/Villain-GH/Villain-FPV",
            "https://github.com/affifuddin-hazam/persistent-cars",
            "https://github.com/dazacode/phone-kit",
            "https://github.com/korpsicle/real-garages-vi",
            "https://github.com/kipavy/gta6-wheel",
            "https://github.com/maruyamajin/wheel-bridge",
            "https://github.com/hamzahadu/SafeExit",
            "https://github.com/dimouch-design/Leonida-Map-Tracker",
            "https://github.com/Raxu14/palmline",
            "https://github.com/paulohenriquekavasouza/vicenativeels",
            "https://github.com/TheImZguy/IMZMapEditor",
            "https://github.com/affifuddin-hazam/persistent-bodyguard",
            "https://github.com/Kindeeer/Local-Interactive",
            "https://github.com/frenchievi/french-touch",
            "https://github.com/KRTBRT/NoMoreForcedWalk",
            "https://github.com/IkBrian/VI-CopBlips",
            "https://github.com/realdegrees/VolumeTiers",
            "https://github.com/Alexr03/x3Inferno",
            "https://github.com/IkBrian/VI-Presence",
            "https://github.com/Senescento/VI-DamageReceivedModifier",
            "https://github.com/IkBrian/VI-SeaLevel",
            "https://github.com/CarbonatedSnot/Leonida-Shiftworks",
            "https://github.com/crxhvrd/simplecameraVI",
            "https://github.com/SixEyedVixen/gVIro-Aim",
            "https://github.com/qub3d2/gta6-radio-wheel",
            "https://github.com/alborlin/gta6-companion-pets",
        ];
        let mut targets: Vec<(String, Target)> = sources
            .iter()
            .skip(from)
            .map(|s| (s.to_string(), target_for(s, None, None).unwrap()))
            .collect();
        targets.push((
            "viceGarage".into(),
            Target::Recipe(book::recipe("viceGarage").unwrap()),
        ));
        for (source, target) in targets {
            match prepare(&target, &vodka) {
                Ok(mut p) => {
                    if p.remote.is_none() && is_zip(&p.main.name) {
                        p.remote = p
                            .main
                            .size
                            .and_then(|size| route::list_remote(&p.main.urls, size));
                    }
                    let shown = preview(&p).map(|v| {
                        format!(
                            "{:?} files={:?} more={} deps={:?} run={:?}",
                            v.kind,
                            v.files.iter().take(4).collect::<Vec<_>>(),
                            v.more,
                            v.deps,
                            v.run
                        )
                    });
                    println!(
                        "LIVE {source}: {} {} sha={} listed={} {shown:?}",
                        p.tag,
                        p.main.name,
                        p.main.sha.is_some(),
                        p.remote.as_ref().map_or(0, Vec::len)
                    );
                    if !shown.as_ref().is_ok_and(|s| !s.contains("missing")) {
                        println!("LIVE {source}: holds {:?}", p.remote);
                    }
                }
                Err(e) => println!("LIVE {source}: error {e}"),
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
