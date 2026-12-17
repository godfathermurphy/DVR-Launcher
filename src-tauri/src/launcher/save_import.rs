use super::{project_data, save_guard, shared_saves, slug, workspace};
use crate::save_store::Meta;
use crate::save_transfer::{self, Source};
use crate::{save_fs, save_ops, save_store, save_wgs, saves};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn saves_key(repo: &str) -> String {
    if shared_saves().is_some() {
        "shared".to_owned()
    } else {
        slug(repo)
    }
}

pub(super) fn backup_root(repo: &str) -> PathBuf {
    workspace().join("save-backups").join(saves_key(repo))
}

pub(super) fn stories_root(repo: &str) -> PathBuf {
    workspace().join("stories").join(saves_key(repo))
}

pub(super) fn no_story_open(repo: &str) -> Result<(), String> {
    match crate::stories::open_story(&stories_root(repo)) {
        Some(_) => Err(crate::stories::in_game().to_string()),
        None => Ok(()),
    }
}

fn story_of(repo: &str) -> PathBuf {
    saves::resolve_story(&project_data(repo), false).data
}

fn pinned(repo: &str, reason: &'static str, at: Option<u64>) -> std::io::Result<Option<String>> {
    let meta = Meta {
        at,
        repo: Some(repo.to_owned()),
        ..Meta::pinned(reason)
    };
    let source = save_store::Source::of(&story_of(repo));
    Ok(save_guard::store(repo).take(&source, &meta)?.id)
}

pub(super) fn scan(repo: &str, folder: &Path) -> Result<Value, String> {
    let found =
        save_wgs::scan(folder).map_err(|error| msg!("Could not read the Xbox saves: {error}"))?;
    let save = saves::active_save_path(&project_data(repo)).ok();
    let slots: Vec<Value> = found
        .slots
        .iter()
        .map(|slot| {
            json!({
                "name": slot.name,
                "display": slot.display,
                "modified": slot.modified,
                "bytes": slot.bytes,
                "replaces": save.as_deref().is_some_and(|save| save_wgs::has_slot(save, &slot.name)),
            })
        })
        .collect();
    let skipped: Vec<Value> = found
        .skipped
        .iter()
        .map(|(name, why)| json!({ "name": name, "reason": why.code() }))
        .collect();
    Ok(json!({
        "folder": found.folder.display().to_string(),
        "slots": slots,
        "skipped": skipped,
    }))
}

pub(super) fn import(
    repo: &str,
    folder: &Path,
    names: &[String],
    at: Option<u64>,
) -> Result<Value, String> {
    let fail = |error: std::io::Error| msg!("Could not import the Xbox saves: {error}");
    let found = save_wgs::scan(folder).map_err(fail)?;
    let chosen: Vec<_> = found
        .slots
        .iter()
        .filter(|slot| names.contains(&slot.name))
        .collect();
    if chosen.is_empty() || chosen.len() != names.len() {
        return Err(msg_str!("The chosen slots are no longer in that folder.").into());
    }
    no_story_open(repo)?;
    let project = project_data(repo);
    let backup = pinned(repo, "import", at).map_err(fail)?;
    let save = saves::active_save_path(&project).map_err(fail)?;
    for slot in &chosen {
        save_wgs::write_slot(&save, slot).map_err(fail)?;
    }
    Ok(json!({ "backup": backup, "imported": chosen.len() }))
}

pub(super) fn backups(repo: &str) -> Value {
    let list: Vec<Value> = save_guard::store(repo)
        .list()
        .into_iter()
        .filter(|copy| !copy.story.starts_with("story-"))
        .map(|copy| {
            let snapshot = copy.snapshot.as_ref();
            json!({
                "id": copy.id,
                "at": copy.at,
                "reason": copy.reason,
                "bytes": copy.bytes,
                "pins": copy.pins,
                "damaged": copy.damaged,
                "healthy": copy.healthy(),
                "legacy": copy.legacy,
                "storage": copy.has_storage(),
                "story": copy.story,
                "clock": copy.clock,
                "moment": snapshot.and_then(|s| s.moment.clone()),
                "outcome": snapshot.and_then(|s| s.outcome.clone()),
                "port": snapshot.and_then(|s| s.port.clone()),
                "build": snapshot.and_then(|s| s.build.clone()),
                "newest": snapshot.and_then(|s| s.newest),
                "slots": snapshot.map(|s| s.slots.len()),
            })
        })
        .collect();
    json!(list)
}

pub(super) fn restore(repo: &str, id: &str, at: Option<u64>) -> Result<Value, String> {
    no_story_open(repo)?;
    let meta = Meta {
        at,
        repo: Some(repo.to_owned()),
        ..Meta::default()
    };
    let kept = save_ops::restore(
        &workspace(),
        &save_guard::store(repo),
        &story_of(repo),
        id,
        meta,
    )
    .map_err(|error| {
        let error = save_fs::plain(&error);
        msg!("Could not restore the save backup: {error}")
    })?;
    Ok(json!({ "backup": kept }))
}

fn title_folder(repo: &str) -> Result<PathBuf, String> {
    saves::active_save_path(&project_data(repo))
        .ok()
        .and_then(|save| save.parent().map(Path::to_path_buf))
        .ok_or_else(|| msg!("The active save profile is missing"))
}

fn own_folders(repo: &str) -> Vec<PathBuf> {
    let mut own = vec![project_data(repo), workspace().join("save-backups")];
    own.extend(shared_saves());
    own
}

fn is_own(repo: &str, path: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let path = real(path);
    own_folders(repo)
        .iter()
        .any(|dir| path.starts_with(real(dir)))
}

pub(crate) fn kept_root() -> PathBuf {
    workspace().join("kept-stories")
}

pub(crate) fn keep_stories(places: Vec<(String, PathBuf)>) -> Vec<String> {
    let mut kept = Vec::new();
    let mut found = save_transfer::Places::from_env();
    found.extra = places;
    for source in save_transfer::find(&found, &[workspace()]) {
        let label = if source.name.is_empty() {
            source.kind.code().to_owned()
        } else {
            source.name.clone()
        };
        let dest = kept_root()
            .join(slug(&label))
            .join("data")
            .join(save_transfer::TITLE);
        let saves = dest.join("saves");
        let have = save_transfer::newest(&save_transfer::slots(&saves));
        let theirs = save_transfer::newest(&source.slots);
        if have.is_some() && have >= theirs {
            continue;
        }
        let staged = dest.with_extension("new");
        let _ = save_fs::remove_retry(&staged);
        if save_transfer::copy_tree(&source.title.join("saves"), &staged.join("saves")).is_ok()
            && std::fs::create_dir_all(&dest).is_ok()
        {
            let old = dest.join(".saves-old");
            let _ = save_fs::remove_retry(&old);
            let had = save_fs::exists(&saves);
            if !had || save_fs::rename_durable(&saves, &old).is_ok() {
                if save_fs::rename_durable(&staged.join("saves"), &saves).is_ok() {
                    let _ = save_fs::write_small(
                        &dest.join("from.txt"),
                        source.title.display().to_string().as_bytes(),
                    );
                    if had {
                        let _ = save_fs::remove_retry(&old);
                    }
                    kept.push(label);
                } else if had {
                    let _ = save_fs::rename_durable(&old, &saves);
                }
            }
        }
        let _ = save_fs::remove_retry(&staged);
    }
    kept
}

pub(crate) fn kept_places() -> Vec<(String, PathBuf)> {
    std::fs::read_dir(kept_root())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().join("data").join(save_transfer::TITLE).is_dir())
        .map(|e| {
            (
                format!("{} (DVR copy)", e.file_name().to_string_lossy()),
                e.path().join("data"),
            )
        })
        .collect()
}

fn source_json(source: &Source, saves: &Path) -> Value {
    let replaces = save_transfer::plan(&source.slots, saves)
        .iter()
        .filter(|(_, target)| target.is_dir())
        .count();
    json!({
        "path": source.title.display().to_string(),
        "kind": source.kind.code(),
        "name": source.name,
        "saves": source.slots.len(),
        "newest": source.slots.iter().filter_map(|s| s.modified).max(),
        "bytes": source.slots.iter().map(|s| s.bytes).sum::<u64>(),
        "replaces": replaces,
        "storage": source.has_storage(),
    })
}

pub(super) fn transfer_scan(
    repo: &str,
    folder: Option<&Path>,
    extra: Vec<(String, PathBuf)>,
) -> Result<Value, String> {
    let saves = title_folder(repo)?.join("saves");
    let sources = match folder {
        None => {
            let mut places = save_transfer::Places::from_env();
            places.extra = extra;
            places.extra.extend(kept_places());
            save_transfer::find(&places, &own_folders(repo))
        }
        Some(folder) => {
            let source = save_transfer::in_folder(folder)
                .ok_or_else(|| msg!("No saves were found in that folder."))?;
            if is_own(repo, &source.title) {
                return Err(msg!("Those are this build's own saves."));
            }
            vec![source]
        }
    };
    let list: Vec<Value> = sources.iter().map(|s| source_json(s, &saves)).collect();
    Ok(json!({ "sources": list }))
}

pub(super) fn transfer_import(repo: &str, path: &Path, at: Option<u64>) -> Result<Value, String> {
    let fail = |error: std::io::Error| msg!("Could not copy the saves: {error}");
    let source = save_transfer::in_folder(path)
        .filter(|source| source.title == path)
        .ok_or_else(|| msg!("No saves were found in that folder."))?;
    if is_own(repo, &source.title) {
        return Err(msg!("Those are this build's own saves."));
    }
    no_story_open(repo)?;
    let title = title_folder(repo)?;
    let backup = pinned(repo, "import", at).map_err(fail)?;
    let done = save_transfer::import(&source, &title).map_err(fail)?;
    Ok(json!({ "backup": backup, "imported": done.slots }))
}

pub(super) fn slots(repo: &str) -> Result<Value, String> {
    let saves = title_folder(repo)?.join("saves");
    let list: Vec<Value> = save_transfer::slots(&saves)
        .iter()
        .map(|slot| {
            json!({
                "id": slot.relative.to_string_lossy(),
                "display": slot.display,
                "modified": slot.modified,
                "bytes": slot.bytes,
            })
        })
        .collect();
    Ok(json!(list))
}

pub(super) fn rename(repo: &str, id: &str, name: &str, at: Option<u64>) -> Result<Value, String> {
    let fail = |error: std::io::Error| msg!("Could not rename the slot: {error}");
    let saves = title_folder(repo)?.join("saves");
    let slot = save_transfer::slot_at(&saves, id).map_err(fail)?;
    if slot.display == name.trim() {
        return Ok(json!({ "backup": null }));
    }
    no_story_open(repo)?;
    let backup = pinned(repo, "rename", at).map_err(fail)?;
    save_transfer::rename(&saves, id, name).map_err(fail)?;
    Ok(json!({ "backup": backup }))
}

pub(super) fn picture(repo: &str, id: &str) -> Result<Value, String> {
    let saves = title_folder(repo)?.join("saves");
    let Ok(slot) = save_transfer::slot_at(&saves, id) else {
        return Ok(Value::Null);
    };
    Ok(
        save_transfer::picture(&slot).map_or(Value::Null, |(kind, bytes)| {
            json!(save_transfer::data_url(kind, &bytes))
        }),
    )
}
