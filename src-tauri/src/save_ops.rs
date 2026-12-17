use crate::save_fs::{self, Trouble};
use crate::save_store::{self, FileSum, Meta, Source, Store, TITLE};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

const PARTS: [&str; 2] = ["saves", "storage"];
const MAX_DEPTH: usize = 6;
const MAX_FOLDERS: usize = 4000;

type Sums = BTreeMap<String, FileSum>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Intent {
    pub(crate) op: String,
    pub(crate) pid: u32,
    pub(crate) at: u64,
    pub(crate) title: PathBuf,
    pub(crate) store: PathBuf,
    pub(crate) copy: Option<String>,
    pub(crate) parts: Vec<String>,
    pub(crate) had: Vec<String>,
    pub(crate) expect: BTreeMap<String, Sums>,
}

#[derive(Debug, Default)]
pub(crate) struct Report {
    pub(crate) finished: usize,
    pub(crate) kept: usize,
    pub(crate) published: usize,
    pub(crate) removed: usize,
    pub(crate) healed: Vec<String>,
}

impl Report {
    pub(crate) fn repaired(&self) -> bool {
        self.finished > 0
    }
}

pub(crate) struct Places {
    pub(crate) workspace: PathBuf,
    pub(crate) homes: Vec<PathBuf>,
}

pub(crate) struct Swap<'a> {
    pub(crate) workspace: &'a Path,
    pub(crate) store: &'a Store,
    pub(crate) data: &'a Path,
    pub(crate) meta: Meta,
    pub(crate) op: &'static str,
    pub(crate) story: Option<String>,
}

fn intents(workspace: &Path) -> PathBuf {
    workspace.join("save-ops")
}

fn exists(path: &Path) -> bool {
    save_fs::exists(path)
}

fn sums_of(dir: &Path) -> io::Result<Sums> {
    Ok(save_store::keyed(&save_fs::fingerprint(
        dir,
        &save_fs::every,
    )?))
}

fn stage_of(intent: &Intent) -> PathBuf {
    intent.title.join(format!(".dvr-stage-{}", intent.op))
}

fn old_of(intent: &Intent, part: &str) -> PathBuf {
    intent.title.join(format!(".dvr-old-{}-{part}", intent.op))
}

fn op_owner(op: &str) -> Option<u32> {
    save_fs::owner(op.split_once('-')?.1)
}

fn changed_error() -> io::Error {
    io::Error::other(msg_str!(
        "The game wrote to the save. Close it and try again."
    ))
}

pub(crate) fn swap_story(
    swap: &Swap,
    build: impl FnOnce(&Path) -> io::Result<Vec<String>>,
) -> io::Result<Option<String>> {
    finish_intents(swap.workspace, &mut Report::default());
    let title = swap.data.join(TITLE);
    for part in PARTS {
        let live = title.join(part);
        if exists(&live) && save_fs::is_link(&live) {
            return Err(save_fs::trouble(Trouble::Redirected));
        }
    }
    let mut source = Source::of(swap.data);
    if let Some(story) = &swap.story {
        source.story.clone_from(story);
    }
    let safety = swap.store.take(&source, &swap.meta)?;
    let op = format!("{}-{}-{}", swap.op, std::process::id(), save_fs::nanos());
    let stage = title.join(format!(".dvr-stage-{op}"));
    let staged = (|| -> io::Result<(Vec<String>, BTreeMap<String, Sums>)> {
        fs::create_dir_all(&stage)?;
        let expected = build(&stage)?;
        let health = crate::save_transfer::health(&stage.join("saves"));
        if expected
            .iter()
            .any(|name| !health.iter().any(|slot| &slot.name == name && slot.healthy))
        {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                msg_str!("The copy of your story is not whole, so nothing was changed."),
            ));
        }
        let mut parts = Vec::new();
        let mut expect = BTreeMap::new();
        for part in PARTS {
            if exists(&stage.join(part)) {
                parts.push(part.to_owned());
                expect.insert(part.to_owned(), sums_of(&stage.join(part))?);
            }
        }
        Ok((parts, expect))
    })();
    let (parts, expect) = match staged {
        Ok(found) => found,
        Err(error) => {
            let _ = save_fs::remove_retry(&stage);
            return Err(error);
        }
    };
    let intent = Intent {
        had: parts
            .iter()
            .filter(|part| exists(&title.join(part)))
            .cloned()
            .collect(),
        op,
        pid: std::process::id(),
        at: save_fs::now_secs(),
        title: title.clone(),
        store: swap.store.root.clone(),
        copy: safety.id.clone(),
        parts,
        expect,
    };
    let file = intents(swap.workspace).join(format!("{}.json", intent.op));
    let written = serde_json::to_vec_pretty(&intent)
        .map_err(io::Error::other)
        .and_then(|text| save_fs::write_small(&file, &text));
    if let Err(error) = written {
        let _ = save_fs::remove_retry(&stage);
        return Err(error);
    }
    save_fs::crash_point("intent-written");
    if save_store::story_fingerprint(&source).ok().as_ref() != Some(&safety.live) {
        let _ = save_fs::remove_retry(&file);
        let _ = save_fs::remove_retry(&stage);
        return Err(changed_error());
    }
    match place(&intent) {
        Ok(()) => {
            save_fs::crash_point("swapped");
            let _ = save_fs::remove_retry(&file);
            clean(&intent);
            Ok(safety.id)
        }
        Err(error) => {
            if undo(&intent).is_ok() {
                let _ = save_fs::remove_retry(&file);
                let _ = save_fs::remove_retry(&stage);
                return Err(error);
            }
            let when = safety
                .at
                .and_then(crate::platform::local_time)
                .unwrap_or_default();
            Err(io::Error::other(msg!(
                "Your story is safe in the copy from {when}. DVR finishes putting it back when it starts."
            )))
        }
    }
}

fn place(intent: &Intent) -> io::Result<()> {
    let stage = stage_of(intent);
    for part in &intent.parts {
        let live = intent.title.join(part);
        if intent.had.contains(part) {
            save_fs::rename_durable(&live, &old_of(intent, part))?;
            save_fs::crash_point(&format!("{part}-aside"));
        }
        save_fs::rename_durable(&stage.join(part), &live)?;
        save_fs::crash_point(&format!("{part}-placed"));
    }
    for part in &intent.parts {
        if Some(&sums_of(&intent.title.join(part))?) != intent.expect.get(part) {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                msg_str!("Your story did not come out as expected, so it was put back."),
            ));
        }
    }
    Ok(())
}

fn undo(intent: &Intent) -> io::Result<()> {
    let stage = stage_of(intent);
    let mut result = Ok(());
    for part in intent.parts.iter().rev() {
        let live = intent.title.join(part);
        let old = old_of(intent, part);
        let placed = exists(&live) && !exists(&stage.join(part));
        if intent.had.contains(part) {
            if !exists(&old) {
                continue;
            }
            if placed {
                if let Err(error) = save_fs::rename_durable(&live, &stage.join(part)) {
                    result = Err(error);
                    continue;
                }
            }
            if exists(&live) {
                result = Err(io::Error::from(ErrorKind::AlreadyExists));
                continue;
            }
            if let Err(error) = save_fs::rename_durable(&old, &live) {
                result = Err(error);
            }
        } else if placed {
            if let Err(error) = save_fs::rename_durable(&live, &stage.join(part)) {
                result = Err(error);
            }
        }
    }
    result
}

fn clean(intent: &Intent) {
    for part in &intent.parts {
        let old = old_of(intent, part);
        if exists(&old) {
            let _ = save_fs::remove_retry(&old);
        }
    }
    let _ = save_fs::remove_retry(&stage_of(intent));
}

fn settle(intent: &Intent, report: &mut Report) -> bool {
    let stage = stage_of(intent);
    let placed = intent.parts.iter().all(|part| {
        let live = exists(&intent.title.join(part));
        if intent.had.contains(part) {
            live && exists(&old_of(intent, part))
        } else {
            live && !exists(&stage.join(part))
        }
    });
    if !placed {
        if undo(intent).is_err() {
            return false;
        }
        let _ = save_fs::remove_retry(&stage);
        report.finished += 1;
        return true;
    }
    let changed = intent.parts.iter().any(|part| {
        exists(&old_of(intent, part))
            && sums_of(&intent.title.join(part)).ok().as_ref() != intent.expect.get(part)
    });
    if changed {
        let pick = |part: &str| {
            let old = old_of(intent, part);
            if exists(&old) {
                old
            } else {
                intent.title.join(part)
            }
        };
        let data = intent
            .title
            .parent()
            .map_or_else(PathBuf::new, Path::to_path_buf);
        let source = Source {
            saves: pick("saves"),
            storage: pick("storage"),
            story: save_store::profile_of(&data),
            data,
        };
        if Store::at(intent.store.clone())
            .take(&source, &Meta::pinned("recovered"))
            .is_err()
        {
            return false;
        }
    }
    clean(intent);
    report.finished += 1;
    true
}

fn finish_intents(workspace: &Path, report: &mut Report) -> BTreeSet<String> {
    let dir = intents(workspace);
    let mut active = BTreeSet::new();
    for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') || path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let Some(intent) = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Intent>(&bytes).ok())
            .filter(|intent| !intent.op.is_empty())
        else {
            continue;
        };
        if !save_fs::stale(Some(intent.pid)) {
            active.insert(intent.op);
            continue;
        }
        if settle(&intent, report) {
            let _ = save_fs::remove_retry(&path);
        } else {
            report.kept += 1;
            active.insert(intent.op);
        }
    }
    report.removed += save_fs::sweep_temps(&dir);
    active
}

fn newest_slot_name(container: &Path) -> Option<String> {
    let mut versions: Vec<(u64, PathBuf)> = fs::read_dir(container)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let digits = name.strip_prefix(['v', 'V'])?;
            Some((digits.parse().ok()?, entry.path()))
        })
        .collect();
    versions.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    versions.into_iter().find_map(|(_, version)| {
        let bytes = fs::read(version.join("manifest")).ok()?;
        crate::save_transfer::parse_manifest(&bytes)?
            .into_iter()
            .next()
    })
}

fn tidy_tree(saves: &Path, report: &mut Report) {
    let mut budget = MAX_FOLDERS;
    let mut pending = vec![(saves.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = pending.pop() {
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if budget == 0 {
                return;
            }
            budget -= 1;
            let path = entry.path();
            if save_fs::is_link(&path) || !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(rest) = name.strip_prefix(".vil-gone-") {
                if !save_fs::stale(save_fs::owner(rest)) {
                    continue;
                }
                let home = newest_slot_name(&path)
                    .map(|slot| dir.join(crate::save_wgs::container_folder(&slot)));
                match home {
                    Some(home) if !exists(&home) => {
                        if save_fs::rename_durable(&path, &home).is_ok() {
                            report.finished += 1;
                        }
                    }
                    _ => {
                        if save_fs::remove_retry(&path).is_ok() {
                            report.removed += 1;
                        }
                    }
                }
            } else if let Some(rest) = name
                .strip_prefix(".vil-new-")
                .or_else(|| name.strip_prefix("~vil-import-"))
            {
                if save_fs::stale(save_fs::owner(rest)) && save_fs::remove_retry(&path).is_ok() {
                    report.removed += 1;
                }
            } else if name.starts_with(save_fs::TRASH) {
                if save_fs::remove_retry(&path).is_ok() {
                    report.removed += 1;
                }
            } else if depth < MAX_DEPTH {
                pending.push((path, depth + 1));
            }
        }
    }
}

fn tidy_title(title: &Path, active: &BTreeSet<String>, report: &mut Report) {
    let saves = title.join("saves");
    let entries: Vec<(String, PathBuf)> = fs::read_dir(title)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| {
            (
                entry.file_name().to_string_lossy().into_owned(),
                entry.path(),
            )
        })
        .collect();
    if !exists(&saves) {
        let newest = entries
            .iter()
            .filter_map(|(name, path)| {
                let rest = name.strip_prefix(".replaced-")?;
                if !save_fs::stale(save_fs::owner(rest)) {
                    return None;
                }
                let stamp: u128 = rest.split('-').nth(1)?.parse().ok()?;
                Some((stamp, path))
            })
            .max_by_key(|(stamp, _)| *stamp);
        if let Some((_, path)) = newest {
            if save_fs::rename_durable(path, &saves).is_ok() {
                report.finished += 1;
            }
        }
    }
    for (name, path) in &entries {
        if !exists(path) {
            continue;
        }
        let gone = if let Some(rest) = name
            .strip_prefix(".restore-")
            .or_else(|| name.strip_prefix(".replaced-"))
        {
            save_fs::stale(save_fs::owner(rest))
        } else if name.starts_with(save_fs::TRASH) {
            true
        } else if let Some(op) = name.strip_prefix(".dvr-stage-") {
            !active.contains(op) && save_fs::stale(op_owner(op))
        } else if let Some(rest) = name.strip_prefix(".dvr-old-") {
            let Some((op, part)) = rest
                .rsplit_once('-')
                .filter(|(_, part)| PARTS.contains(part))
            else {
                continue;
            };
            if active.contains(op) || !save_fs::stale(op_owner(op)) {
                continue;
            }
            let live = title.join(part);
            if !exists(&live) {
                if save_fs::rename_durable(path, &live).is_ok() {
                    report.finished += 1;
                }
                continue;
            }
            true
        } else {
            false
        };
        if gone && save_fs::remove_retry(path).is_ok() {
            report.removed += 1;
        }
    }
    tidy_tree(&saves, report);
}

fn tidy_stores(root: &Path, report: &mut Report) {
    for store in fs::read_dir(root).into_iter().flatten().flatten() {
        let dir = store.path();
        if store.file_name().to_string_lossy().starts_with('.')
            || !store.file_type().is_ok_and(|kind| kind.is_dir())
        {
            continue;
        }
        let keeper = Store::at(dir.clone());
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if let Some(rest) = name.strip_prefix(".pending-") {
                if !save_fs::stale(save_fs::owner(rest)) {
                    continue;
                }
                if keeper.publish_pending(&path) {
                    report.published += 1;
                } else if save_fs::remove_retry(&path).is_ok() {
                    report.removed += 1;
                }
            } else if name.starts_with(save_fs::TRASH) && save_fs::remove_retry(&path).is_ok() {
                report.removed += 1;
            }
        }
        report.removed += save_fs::sweep_temps(&dir);
    }
}

fn tidy_checkpoints(root: &Path, report: &mut Report) {
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let stale = match name
            .strip_prefix(".pending-")
            .or_else(|| name.strip_prefix(".import-"))
        {
            Some(rest) => save_fs::stale(save_fs::owner(rest)),
            None => name.starts_with(save_fs::TRASH),
        };
        if stale && save_fs::remove_retry(&entry.path()).is_ok() {
            report.removed += 1;
        }
    }
}

pub(crate) fn titles(home: &Path) -> Vec<PathBuf> {
    let mut out = vec![home.join(TITLE)];
    for entry in fs::read_dir(home.join("profiles"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.is_empty() && name.bytes().all(|b| b.is_ascii_digit()) {
            out.push(entry.path().join(TITLE));
        }
    }
    out.into_iter()
        .filter(|title| title.is_dir() && !save_fs::is_link(title))
        .collect()
}

pub(crate) fn recover(places: &Places) -> Report {
    let mut report = Report::default();
    let active = finish_intents(&places.workspace, &mut report);
    for home in &places.homes {
        for title in titles(home) {
            tidy_title(&title, &active, &mut report);
        }
        report.removed += save_fs::sweep_temps(home);
    }
    tidy_stores(&places.workspace.join("save-backups"), &mut report);
    tidy_checkpoints(&places.workspace.join("checkpoints"), &mut report);
    for home in &places.homes {
        if let Some(note) = crate::saves::heal(home) {
            report.healed.push(note);
        }
    }
    report
}

pub(crate) fn restore(
    workspace: &Path,
    store: &Store,
    data: &Path,
    id: &str,
    meta: Meta,
) -> io::Result<Option<String>> {
    let copy = store.find(id)?;
    store.verify(&copy)?;
    let live_storage = data.join(TITLE).join("storage");
    let swap = Swap {
        workspace,
        store,
        data,
        meta: Meta {
            reason: "restore",
            pin: true,
            ..meta
        },
        op: "restore",
        story: None,
    };
    swap_story(&swap, |stage| store.stage_copy(&copy, stage, &live_storage))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_fs::tests::{child, child_dir, Temp};
    use crate::save_fs::{Fingerprint, CRASHED};
    use crate::save_store::tests::{container_of, put_story};
    use std::time::Duration;

    const DEAD: u32 = 4_000_000_002;

    fn layout(dir: &Path) -> (PathBuf, PathBuf, Store) {
        let workspace = dir.join("workspace");
        let data = workspace.join("data").join("port");
        let mut store = Store::at(workspace.join("save-backups").join("port"));
        store.settle = Duration::ZERO;
        (workspace, data, store)
    }

    fn story(data: &Path) -> Fingerprint {
        save_store::story_fingerprint(&Source::of(data)).unwrap()
    }

    fn dotted(dir: &Path) -> Vec<String> {
        fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with('.'))
            .collect()
    }

    #[test]
    fn restore_child() {
        let Some(dir) = child_dir() else {
            return;
        };
        let (workspace, data, store) = layout(&dir);
        let id = fs::read_to_string(dir.join("id")).unwrap();
        let _ = restore(&workspace, &store, &data, &id, Meta::default());
    }

    fn crashed_restore(step: &str) -> (Temp, Fingerprint, Fingerprint) {
        let t = Temp::new("swap");
        let (_, data, store) = layout(&t.0);
        put_story(&data, "Slot01", "Chapter 1", b"story A");
        let id = store
            .take(&Source::of(&data), &Meta::named("play"))
            .unwrap()
            .id
            .unwrap();
        let first = story(&data);
        put_story(&data, "Slot02", "Chapter 2", b"story B");
        let second = story(&data);
        fs::write(t.0.join("id"), &id).unwrap();
        assert_eq!(
            child("save_ops::tests::restore_child", step, &t.0),
            Some(CRASHED),
            "{step}"
        );
        (t, first, second)
    }

    fn intents_left(workspace: &Path) -> usize {
        fs::read_dir(intents(workspace))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|e| e == "json"))
            .count()
    }

    #[test]
    fn a_crash_between_the_two_renames_is_undone_at_start() {
        let (t, _, before) = crashed_restore("saves-aside");
        let (workspace, data, store) = layout(&t.0);
        let title = data.join(TITLE);
        assert!(!title.join("saves").exists());
        assert_eq!(intents_left(&workspace), 1);
        assert!(dotted(&title)
            .iter()
            .any(|name| name.starts_with(".dvr-old-")));
        let report = recover(&Places {
            workspace: workspace.clone(),
            homes: vec![data.clone()],
        });
        assert_eq!(report.finished, 1);
        assert!(report.repaired());
        assert_eq!(story(&data), before);
        assert!(dotted(&title).is_empty(), "{:?}", dotted(&title));
        assert_eq!(intents_left(&workspace), 0);
        assert!(store
            .list()
            .iter()
            .any(|copy| copy.reason == "restore" && copy.pins == ["restore"]));
    }

    #[test]
    fn a_crash_after_the_swap_is_finished_at_start() {
        let (t, after, before) = crashed_restore("swapped");
        let (workspace, data, store) = layout(&t.0);
        let title = data.join(TITLE);
        assert_eq!(story(&data), after);
        assert_eq!(intents_left(&workspace), 1);
        assert!(dotted(&title)
            .iter()
            .any(|name| name.starts_with(".dvr-old-")));
        let report = recover(&Places {
            workspace: workspace.clone(),
            homes: vec![data.clone()],
        });
        assert_eq!(report.finished, 1);
        assert_eq!(story(&data), after);
        assert!(dotted(&title).is_empty(), "{:?}", dotted(&title));
        assert_eq!(intents_left(&workspace), 0);
        let kept = store
            .list()
            .into_iter()
            .find(|copy| copy.reason == "restore")
            .expect("the story from before the restore is kept");
        assert_eq!(
            save_store::story_fingerprint(&Source {
                data: data.clone(),
                saves: store.root.join(&kept.id).join("saves"),
                storage: store.root.join(&kept.id).join("storage"),
                story: String::new(),
            })
            .unwrap(),
            before
        );
    }

    fn left_aside(dir: &Path, name: &str, blob: &[u8]) {
        let version = dir.join("v1");
        fs::create_dir_all(&version).unwrap();
        fs::write(version.join("0"), blob).unwrap();
        fs::write(
            version.join("manifest"),
            crate::save_transfer::manifest([name, name, "blob0"]),
        )
        .unwrap();
    }

    #[test]
    fn todays_replaced_folder_comes_back_when_saves_is_missing() {
        let t = Temp::new("replaced");
        let data = t.0.join("data");
        put_story(&data, "Slot01", "Chapter 1", b"story");
        let before = story(&data);
        let title = data.join(TITLE);
        let saves = title.join("saves");
        fs::rename(&saves, title.join(format!(".replaced-{DEAD}-17"))).unwrap();
        fs::create_dir_all(title.join(format!(".replaced-{DEAD}-5")).join("stale")).unwrap();
        fs::create_dir_all(title.join(format!(".restore-{DEAD}-17"))).unwrap();
        let places = Places {
            workspace: t.0.join("workspace"),
            homes: vec![data.clone()],
        };
        let report = recover(&places);
        assert_eq!(report.finished, 1);
        assert!(report.repaired());
        assert_eq!(story(&data), before);
        assert!(dotted(&title).is_empty(), "{:?}", dotted(&title));

        let config = container_of(&saves, "Slot01")
            .parent()
            .unwrap()
            .to_path_buf();
        left_aside(
            &config.join(format!(".vil-gone-{DEAD}-9")),
            "Slot05",
            b"five",
        );
        left_aside(
            &config.join(format!(".vil-gone-{DEAD}-10")),
            "Slot01",
            b"older",
        );
        fs::create_dir_all(config.join(format!(".vil-new-{DEAD}-9"))).unwrap();
        fs::create_dir_all(config.join(format!("~vil-import-{DEAD}-9"))).unwrap();
        let report = recover(&places);
        assert_eq!(report.finished, 1);
        let names: Vec<String> = fs::read_dir(&config)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(
            names
                .iter()
                .all(|name| !name.starts_with('.') && !name.starts_with('~')),
            "{names:?}"
        );
        assert_eq!(
            fs::read(container_of(&saves, "Slot05").join("v1/0")).unwrap(),
            b"five"
        );
        assert_eq!(
            fs::read(container_of(&saves, "Slot01").join("v1/0")).unwrap(),
            b"story"
        );
        assert_eq!(crate::save_transfer::slots(&saves).len(), 2);
    }
}
