use crate::launcher::Saved;
use std::path::{Path, PathBuf};

static SET_ASIDE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

pub(crate) fn folder() -> PathBuf {
    crate::brand::roaming_base().join(crate::brand::FOLDER)
}

pub(crate) fn file() -> PathBuf {
    folder().join("settings.json")
}

pub fn load() -> Saved {
    if let Ok(text) = std::fs::read_to_string(file()) {
        if let Ok(saved) = serde_json::from_str(&text) {
            return saved;
        }
        if let Some(kept) = keep_unreadable(&file()) {
            *SET_ASIDE
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(kept);
        }
    }
    legacy(&folder())
        .or_else(|| {
            (!file().exists())
                .then(crate::launcher::predecessor_settings)
                .flatten()
        })
        .unwrap_or_default()
}

pub(crate) fn on_disk() -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(file()).ok()?;
    serde_json::from_str(&text).ok()
}

pub(crate) fn read_folder(dir: &Path) -> Option<Saved> {
    std::fs::read_to_string(dir.join("settings.json"))
        .ok()
        .and_then(|text| salvage(&text))
        .or_else(|| legacy(dir))
}

fn salvage(text: &str) -> Option<Saved> {
    use serde_json::{json, Map, Value};
    let value: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    if let Ok(saved) = serde_json::from_value(value.clone()) {
        return Some(saved);
    }
    let Value::Object(map) = value else {
        return None;
    };
    let fits =
        |key: &str, value: &Value| serde_json::from_value::<Saved>(json!({ key: value })).is_ok();
    let mut kept = Map::new();
    for (key, value) in map {
        if fits(&key, &value) {
            kept.insert(key, value);
            continue;
        }
        let part = match value {
            Value::Object(entries) => Value::Object(
                entries
                    .into_iter()
                    .filter(|(name, entry)| fits(&key, &json!({ name: entry })))
                    .collect(),
            ),
            Value::Array(items) => Value::Array(
                items
                    .into_iter()
                    .filter(|item| fits(&key, &json!([item])))
                    .collect(),
            ),
            _ => continue,
        };
        if fits(&key, &part) {
            kept.insert(key, part);
        }
    }
    serde_json::from_value(Value::Object(kept)).ok()
}

pub(crate) fn set_aside() -> Option<PathBuf> {
    SET_ASIDE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

pub(crate) fn forget_set_aside() {
    *SET_ASIDE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

fn keep_unreadable(path: &std::path::Path) -> Option<PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let kept = path.with_extension(format!("json.unreadable-{stamp}"));
    std::fs::copy(path, &kept).ok().map(|_| kept)
}

#[cfg(test)]
#[test]
fn an_unreadable_settings_file_is_kept_aside() {
    let dir = std::env::temp_dir().join(format!("dvr-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.json");
    std::fs::write(&path, "{ not json").unwrap();
    let kept = keep_unreadable(&path).unwrap();
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "{ not json");
    let kept = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(Result::ok)
        .any(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("settings.json.unreadable-")
        });
    assert!(kept);
    let _ = std::fs::remove_dir_all(&dir);
}

fn legacy(dir: &Path) -> Option<Saved> {
    [dir.join("data").join("app.ron"), dir.join("app.ron")]
        .iter()
        .find_map(|path| {
            let text = std::fs::read_to_string(path).ok()?;
            let map: std::collections::HashMap<String, String> = ron::from_str(&text).ok()?;
            ron::from_str(map.get("app")?).ok()
        })
}

pub fn save(saved: &Saved, last: &mut String) {
    let Ok(json) = serde_json::to_string_pretty(saved) else {
        return;
    };
    if json == *last {
        return;
    }
    let _ = std::fs::create_dir_all(folder());
    let temporary = file().with_extension("json.tmp");
    let written = std::fs::File::create(&temporary).and_then(|mut out| {
        use std::io::Write;
        out.write_all(json.as_bytes())?;
        out.sync_all()
    });
    if written
        .and_then(|_| std::fs::rename(&temporary, file()))
        .is_ok()
    {
        *last = json;
    }
}
