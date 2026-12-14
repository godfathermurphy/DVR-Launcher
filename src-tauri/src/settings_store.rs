use crate::launcher::Saved;
use std::path::PathBuf;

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
    legacy().unwrap_or_default()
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

fn legacy() -> Option<Saved> {
    for path in [
        folder().join("data").join("app.ron"),
        folder().join("app.ron"),
    ] {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let map: std::collections::HashMap<String, String> = ron::from_str(&text).ok()?;
        return ron::from_str(map.get("app")?).ok();
    }
    None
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
