use super::adapter;
use crate::dvr_mod_install::Port;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Intent {
    pub session: String,
    pub repo: String,
    pub port_key: String,
    pub chosen: String,
    pub before: Vec<(String, Option<bool>)>,
    #[serde(default)]
    pub kept: Vec<(String, PathBuf, PathBuf)>,
    pub at: u64,
}

fn intent_path() -> PathBuf {
    super::store().join("session-intent.json")
}

fn kept_dir(port_key: &str) -> PathBuf {
    super::store().join("kept").join(port_key)
}

pub(crate) fn read() -> Option<Intent> {
    super::read_capped(&intent_path(), 1 << 20).and_then(|t| serde_json::from_str(&t).ok())
}

fn write(intent: &Intent) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(intent).map_err(|e| e.to_string())?;
    super::write_atomic(&intent_path(), &text).map_err(|e| e.to_string())
}

fn clear() {
    let _ = std::fs::remove_file(intent_path());
}

pub(crate) fn online_states(port: &Port) -> Vec<(String, Option<bool>)> {
    let key = port.key();
    adapter::ADAPTERS
        .iter()
        .filter(|a| a.in_catalog())
        .map(|a| {
            let state = crate::dvr_mod_install::read_manifest(&key, a.id).map(|m| !m.off);
            (a.id.to_owned(), state)
        })
        .collect()
}

fn same(a: &Path, b: &Path) -> bool {
    crate::dvr_mod_install::same_path(a, b)
}

fn keep_copies(port: &Port, intent: &mut Intent) {
    let key = port.key();
    let dir = kept_dir(&key);
    let _ = std::fs::remove_dir_all(&dir);
    let mut n = 0usize;
    for (id, state) in &intent.before {
        if state.is_none() && *id != intent.chosen {
            continue;
        }
        let Some(m) = crate::dvr_mod_install::read_manifest(&key, id) else {
            continue;
        };
        for file in &m.files {
            let at = if m.off {
                crate::dvr_mod_engine::parked_path(port, file).filter(|p| p.is_file())
            } else {
                Some(file.clone()).filter(|p| p.is_file())
            };
            let Some(at) = at else { continue };
            let small = std::fs::metadata(&at).is_ok_and(|md| md.len() <= 256 << 20);
            if !small {
                continue;
            }
            let name = file
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let copy = dir.join(id).join(format!("{n}-{name}"));
            n += 1;
            if copy
                .parent()
                .is_some_and(|p| std::fs::create_dir_all(p).is_ok())
                && std::fs::copy(&at, &copy).is_ok()
            {
                intent.kept.push((id.clone(), file.clone(), copy));
            }
        }
    }
}

pub(crate) fn begin(
    port: &Port,
    session: &str,
    repo: &str,
    chosen: &str,
    before: &[(String, Option<bool>)],
) -> Result<Intent, String> {
    let mut intent = match read().filter(|i| i.session == session) {
        Some(i) => i,
        None => {
            let mut i = Intent {
                session: session.to_owned(),
                repo: repo.to_owned(),
                port_key: port.key(),
                chosen: chosen.to_owned(),
                before: before.to_vec(),
                kept: Vec::new(),
                at: super::now(),
            };
            keep_copies(port, &mut i);
            i
        }
    };
    if intent.kept.is_empty() {
        keep_copies(port, &mut intent);
    }
    write(&intent)?;
    Ok(intent)
}

pub(crate) fn others_off(port: &Port, chosen: &str) -> Vec<String> {
    let key = port.key();
    let mut off = Vec::new();
    for a in adapter::ADAPTERS
        .iter()
        .filter(|a| a.id != chosen && a.in_catalog())
    {
        let on = crate::dvr_mod_install::read_manifest(&key, a.id).is_some_and(|m| !m.off);
        if on && crate::dvr_mod_engine::set_on(a.id, port, false).is_ok() {
            off.push(a.id.to_owned());
        }
    }
    off
}

pub(crate) fn chosen_on(port: &Port, chosen: &str) -> bool {
    let key = port.key();
    match crate::dvr_mod_install::read_manifest(&key, chosen) {
        Some(m) if m.off => crate::dvr_mod_engine::set_on(chosen, port, true).is_ok(),
        _ => true,
    }
}

pub(crate) fn restore_vanished(port: &Port, intent: &Intent) -> Vec<String> {
    let key = port.key();
    let mut back: Vec<String> = Vec::new();
    for (id, file, copy) in &intent.kept {
        let Some(m) = crate::dvr_mod_install::read_manifest(&key, id) else {
            continue;
        };
        if !m.files.iter().any(|f| same(f, file)) {
            continue;
        }
        let parked = crate::dvr_mod_engine::parked_path(port, file);
        let there = file.is_file() || parked.as_ref().is_some_and(|p| p.is_file());
        if there || !copy.is_file() {
            continue;
        }
        let to = if m.off {
            parked.unwrap_or_else(|| file.clone())
        } else {
            file.clone()
        };
        let restored = to
            .parent()
            .is_some_and(|p| std::fs::create_dir_all(p).is_ok())
            && std::fs::copy(copy, &to).is_ok();
        if restored && !back.contains(id) {
            back.push(id.clone());
        }
    }
    back
}

pub(crate) fn finish(port: &Port, intent: &Intent) -> (Vec<String>, bool) {
    let back = restore_vanished(port, intent);
    let key = port.key();
    let mut all = true;
    let other_was_on = intent
        .before
        .iter()
        .any(|(id, state)| *id != intent.chosen && *state == Some(true));
    for (id, state) in &intent.before {
        let installed = crate::dvr_mod_install::read_manifest(&key, id);
        let Some(m) = installed else { continue };
        let want = match (id == &intent.chosen, state) {
            (_, Some(on)) => *on,
            (true, None) => !other_was_on,
            (false, None) => continue,
        };
        if m.off == want && crate::dvr_mod_engine::set_on(id, port, want).is_err() {
            all = false;
        }
    }
    if all {
        clear();
        let _ = std::fs::remove_dir_all(kept_dir(&key));
    }
    (back, all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_intent_survives_a_restart_and_is_cleared_once_finished() {
        let _ = std::fs::remove_file(intent_path());
        assert!(read().is_none());
        let intent = Intent {
            session: "s1".into(),
            repo: "owner/port".into(),
            port_key: "larp-1".into(),
            chosen: "keroseneMulti".into(),
            before: vec![("sixm".into(), Some(true)), ("keroseneMulti".into(), None)],
            kept: Vec::new(),
            at: 1,
        };
        write(&intent).unwrap();
        assert_eq!(read().unwrap(), intent);
        clear();
        assert!(read().is_none());
    }
}
