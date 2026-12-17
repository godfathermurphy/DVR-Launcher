use crate::dvr_mod_engine;
use crate::dvr_mod_install::{self as inst, Port};
use crate::perf_check::{self as check, ModKind, Session, Verdict};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const FILE: &str = "perf-test.json";
pub(crate) const PARK: &str = "mods-dvr-test";

static LOCK: Mutex<()> = Mutex::new(());

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Suspect {
    pub id: String,
    pub name: String,
    pub kind: ModKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Moved {
    Off,
    Moving { from: PathBuf, to: PathBuf },
    Parked { from: PathBuf, to: PathBuf },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Applied {
    pub id: String,
    pub moved: Moved,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct StepResult {
    pub step: u32,
    pub off: Vec<String>,
    pub fps: f64,
    pub back: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    #[default]
    Running,
    Found,
    NotMods,
    Several,
    Changed,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Note {
    Short,
    Interrupted,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Test {
    pub started: u64,
    pub exe: PathBuf,
    pub mods_dir: Option<PathBuf>,
    pub version: Option<String>,
    pub build: Option<String>,
    pub settings: String,
    pub base: f64,
    pub bad: f64,
    pub suspects: Vec<Suspect>,
    pub candidates: Vec<String>,
    pub off: Vec<String>,
    pub all_off: bool,
    pub step: u32,
    pub applied: Vec<Applied>,
    pub results: Vec<StepResult>,
    pub phase: Phase,
    pub culprit: Option<String>,
    pub cancel: bool,
    pub kept_off: Option<Applied>,
    pub stuck: Vec<PathBuf>,
    pub skipped: Vec<String>,
    pub note: Option<Note>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refused {
    NoDrop,
    NoChanges,
    Running,
}

impl Test {
    fn name(&self, id: &str) -> String {
        self.suspects
            .iter()
            .find(|s| s.id == id)
            .map_or_else(|| id.to_owned(), |s| s.name.clone())
    }

    fn names(&self, ids: &[String]) -> String {
        ids.iter()
            .map(|id| self.name(id))
            .collect::<Vec<_>>()
            .join(", ")
    }

    pub(crate) fn port(&self) -> Option<Port> {
        Port::from_program(self.exe.clone()).map(|p| Port {
            mods: self.mods_dir.clone(),
            ..p
        })
    }
}

pub(crate) fn path(state: &Path) -> PathBuf {
    state.join(FILE)
}

pub(crate) fn load(state: &Path) -> Option<Test> {
    std::fs::read_to_string(path(state))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
}

fn save(state: &Path, t: &Test) -> Result<(), String> {
    let text = serde_json::to_string_pretty(t).map_err(|e| e.to_string())?;
    check::write_atomic(&path(state), &text).map_err(|e| e.to_string())
}

fn clear(state: &Path) {
    let _ = std::fs::remove_file(path(state));
}

fn half(ids: &[String]) -> Vec<String> {
    ids[..ids.len().div_ceil(2)].to_vec()
}

pub(crate) fn start(state: &Path, port: &Port, s: &Session) -> Result<Test, Refused> {
    let _guard = LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if load(state).is_some_and(|t| t.phase == Phase::Running || !t.applied.is_empty()) {
        return Err(Refused::Running);
    }
    let Verdict::Drop { base, changes, .. } = &s.verdict else {
        return Err(Refused::NoDrop);
    };
    if changes.is_empty() {
        return Err(Refused::NoChanges);
    }
    let suspects: Vec<Suspect> = changes
        .iter()
        .map(|c| Suspect {
            id: c.id.clone(),
            name: c.name.clone(),
            kind: c.kind,
        })
        .collect();
    let candidates: Vec<String> = suspects.iter().map(|s| s.id.clone()).collect();
    let t = Test {
        started: check::now() as u64,
        exe: port.exe.clone(),
        mods_dir: port.mods.clone(),
        version: s.version.clone(),
        build: s.build.clone(),
        settings: s.settings.clone(),
        base: *base,
        bad: s.stats.as_ref().map_or(0.0, |st| st.median),
        off: half(&candidates),
        candidates,
        suspects,
        step: 1,
        ..Default::default()
    };
    save(state, &t).map_err(|_| Refused::Running)?;
    Ok(t)
}

fn park_dir(from: &Path) -> Option<PathBuf> {
    Some(from.parent()?.parent()?.join(PARK))
}

fn unique(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    (1..1000)
        .map(|n| path.with_file_name(format!("{n}-{name}")))
        .find(|p| !p.exists())
        .unwrap_or(path)
}

fn live_file(port: &Port, id: &str) -> Option<PathBuf> {
    let owned = inst::manifests(&port.key());
    check::plain_files(port, &owned)
        .into_iter()
        .find(|(name, _)| check::file_id(name) == id)
        .map(|(_, path)| path)
}

fn switch_off(state: &Path, port: &Port, t: &mut Test, s: &Suspect) -> Result<bool, String> {
    match s.kind {
        ModKind::Dvr => {
            let Some(m) = inst::read_manifest(&port.key(), &s.id) else {
                return Ok(false);
            };
            if m.off || m.tag == "found" {
                return Ok(false);
            }
            t.applied.push(Applied {
                id: s.id.clone(),
                moved: Moved::Off,
            });
            save(state, t)?;
            if let Err(error) = dvr_mod_engine::set_on(&s.id, port, false) {
                t.applied.pop();
                save(state, t)?;
                return Err(error);
            }
            Ok(true)
        }
        ModKind::File => {
            let Some(from) = live_file(port, &s.id) else {
                return Ok(false);
            };
            let dir = park_dir(&from).ok_or("no folder")?;
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let to = unique(dir.join(from.file_name().unwrap_or_default()));
            t.applied.push(Applied {
                id: s.id.clone(),
                moved: Moved::Moving {
                    from: from.clone(),
                    to: to.clone(),
                },
            });
            save(state, t)?;
            if let Err(error) = std::fs::rename(&from, &to) {
                t.applied.pop();
                save(state, t)?;
                return Err(error.to_string());
            }
            if let Some(last) = t.applied.last_mut() {
                last.moved = Moved::Parked { from, to };
            }
            save(state, t)?;
            Ok(true)
        }
    }
}

pub(crate) fn before_play(state: &Path, port: &Port) -> (Vec<String>, Option<u32>) {
    let _guard = LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(mut t) = load(state) else {
        return (Vec::new(), None);
    };
    let mut lines = Vec::new();
    if !t.applied.is_empty() {
        lines.extend(restore(state, port, &mut t));
        t.note = Some(Note::Interrupted);
        let _ = save(state, &t);
    }
    if t.cancel && t.applied.is_empty() {
        clear(state);
        lines.push("The frame test was stopped and everything is back as it was.".to_owned());
        return (lines, None);
    }
    if t.phase != Phase::Running || !t.applied.is_empty() {
        return (lines, None);
    }
    let mut off_now: Vec<String> = Vec::new();
    for _ in 0..=t.suspects.len() {
        for id in t.off.clone() {
            let Some(s) = t.suspects.iter().find(|s| s.id == id).cloned() else {
                continue;
            };
            match switch_off(state, port, &mut t, &s) {
                Ok(_) => off_now.push(id),
                Err(error) => {
                    lines.push(format!(
                        "Frame test: {} could not be switched off ({error}), so it is left out of the test.",
                        s.name
                    ));
                    t.skipped.push(id.clone());
                    t.candidates.retain(|c| c != &id);
                    t.off.retain(|c| c != &id);
                }
            }
        }
        if !t.off.is_empty() || t.candidates.is_empty() {
            break;
        }
        t.off = if t.all_off {
            t.candidates.clone()
        } else {
            half(&t.candidates)
        };
    }
    if t.off.is_empty() {
        lines.extend(restore(state, port, &mut t));
        t.phase = Phase::Stopped;
        let _ = save(state, &t);
        lines.push("Frame test: none of the mods could be switched off, so the test stopped and everything is back as it was.".to_owned());
        return (lines, None);
    }
    let _ = save(state, &t);
    lines.push(format!(
        "Frame test, step {}: {} off for this session. Play about 3 minutes in the open world without opening mod menus. DVR puts everything back when the game closes.",
        t.step,
        t.names(&off_now)
    ));
    (lines, Some(t.step))
}

fn restore(state: &Path, port: &Port, t: &mut Test) -> Vec<String> {
    let mut lines = Vec::new();
    let mut left: Vec<Applied> = Vec::new();
    let applied = std::mem::take(&mut t.applied);
    let mut dirs: Vec<PathBuf> = Vec::new();
    for a in applied.into_iter().rev() {
        match &a.moved {
            Moved::Off => {
                let off = inst::read_manifest(&port.key(), &a.id).is_some_and(|m| m.off);
                if off {
                    if let Err(error) = dvr_mod_engine::set_on(&a.id, port, true) {
                        lines.push(format!(
                            "Frame test: {} could not be switched back on yet ({error}). DVR tries again at the next Play and when it starts.",
                            t.name(&a.id)
                        ));
                        left.push(a);
                    }
                }
            }
            Moved::Moving { from, to } | Moved::Parked { from, to } => {
                if let Some(dir) = to.parent() {
                    if !dirs.iter().any(|d| d == dir) {
                        dirs.push(dir.to_path_buf());
                    }
                }
                if to.exists() && !from.exists() {
                    if let Err(error) = std::fs::rename(to, from) {
                        lines.push(format!(
                            "Frame test: {} could not be put back yet ({error}). DVR tries again at the next Play and when it starts.",
                            t.name(&a.id)
                        ));
                        left.push(a);
                    }
                } else if to.exists() && from.exists() {
                    lines.push(format!(
                        "Frame test: {} is back in the mods folder already, so DVR left its parked copy in {}.",
                        t.name(&a.id),
                        to.parent().map(|d| d.display().to_string()).unwrap_or_default()
                    ));
                    t.stuck.push(to.clone());
                }
            }
        }
    }
    left.reverse();
    t.applied = left;
    for dir in dirs {
        let _ = std::fs::remove_dir(dir);
    }
    let _ = save(state, t);
    lines
}

fn advance(t: &mut Test, back: bool) {
    if t.all_off {
        t.phase = if back { Phase::Several } else { Phase::NotMods };
        return;
    }
    if back {
        t.candidates = t.off.clone();
        if t.candidates.len() == 1 {
            t.phase = Phase::Found;
            t.culprit = t.candidates.first().cloned();
            return;
        }
    } else {
        let off = t.off.clone();
        t.candidates.retain(|c| !off.contains(c));
        if t.candidates.is_empty() {
            let testable: Vec<String> = t
                .suspects
                .iter()
                .map(|s| s.id.clone())
                .filter(|id| !t.skipped.contains(id))
                .collect();
            if testable.len() > 1 {
                t.all_off = true;
                t.step += 1;
                t.off = testable.clone();
                t.candidates = testable;
            } else {
                t.phase = Phase::NotMods;
            }
            return;
        }
    }
    t.step += 1;
    t.off = if t.candidates.len() == 1 {
        t.candidates.clone()
    } else {
        half(&t.candidates)
    };
}

pub(crate) fn after_play(state: &Path, port: &Port, s: Option<&Session>) -> Vec<String> {
    let _guard = LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(mut t) = load(state) else {
        return Vec::new();
    };
    let tested = !t.applied.is_empty();
    let mut lines = restore(state, port, &mut t);
    if t.cancel {
        if t.applied.is_empty() {
            clear(state);
            lines.push("The frame test was stopped and everything is back as it was.".to_owned());
        } else {
            t.phase = Phase::Stopped;
            let _ = save(state, &t);
        }
        return lines;
    }
    if t.phase != Phase::Running || !tested {
        return lines;
    }
    let Some((s, stats)) = s
        .filter(|s| s.counts)
        .and_then(|s| s.stats.as_ref().map(|st| (s, st)))
    else {
        t.note = Some(Note::Short);
        let _ = save(state, &t);
        lines.push("Frame test: this session was too short to count (it needs about 2 minutes in the open world), so the same step runs at the next Play. Everything is back as it was.".to_owned());
        return lines;
    };
    if !check::same_port((&s.version, &s.build), (&t.version, &t.build)) || s.settings != t.settings
    {
        t.phase = Phase::Changed;
        let _ = save(state, &t);
        lines.push("Frame test: the port version or the game settings changed since the test began, so it cannot compare and has stopped. Everything is back as it was.".to_owned());
        return lines;
    }
    let back = stats.median >= (t.base + t.bad) / 2.0;
    t.results.push(StepResult {
        step: t.step,
        off: t.off.clone(),
        fps: stats.median,
        back,
    });
    t.note = None;
    let off = t.names(&t.off.clone());
    advance(&mut t, back);
    let _ = save(state, &t);
    lines.push(format!(
        "Frame test: {:.1} fps with {off} off ({:.1} before the drop, {:.1} with it). {} Everything is back as it was.",
        stats.median,
        t.base,
        t.bad,
        match t.phase {
            Phase::Found => format!(
                "{} is what lowers your frames. DVR's home screen asks whether to keep it off.",
                t.name(t.culprit.as_deref().unwrap_or_default())
            ),
            Phase::NotMods => "Switching the new mods off did not bring the frames back, so the drop does not come from them.".to_owned(),
            Phase::Several => "The frames come back only with all of them off, so more than one of them together lowers your frames.".to_owned(),
            _ => format!(
                "The next Play is step {} with {} off.",
                t.step,
                t.names(&t.off.clone())
            ),
        }
    ));
    lines
}

pub(crate) fn recover(state: &Path, running: impl Fn(&Path) -> bool) -> Vec<String> {
    let _guard = LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(mut t) = load(state) else {
        return Vec::new();
    };
    if t.applied.is_empty() {
        return Vec::new();
    }
    let Some(port) = t.port() else {
        return Vec::new();
    };
    if port.exe.parent().is_some_and(&running) {
        return Vec::new();
    }
    let lines = restore(state, &port, &mut t);
    if t.cancel && t.applied.is_empty() {
        clear(state);
    } else if t.phase == Phase::Running {
        t.note = Some(Note::Interrupted);
        let _ = save(state, &t);
    }
    lines
}

pub(crate) fn cancel(state: &Path, port: Option<&Port>, playing: bool) -> Vec<String> {
    let _guard = LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(mut t) = load(state) else {
        return Vec::new();
    };
    if playing && (!t.applied.is_empty() || t.phase == Phase::Running) {
        t.cancel = true;
        let _ = save(state, &t);
        return vec![
            "The frame test stops when the game closes, and DVR puts everything back then."
                .to_owned(),
        ];
    }
    let own = t.port();
    let Some(port) = port.or(own.as_ref()) else {
        clear(state);
        return Vec::new();
    };
    let lines = restore(state, port, &mut t);
    if t.applied.is_empty() {
        clear(state);
    } else {
        t.phase = Phase::Stopped;
        t.cancel = true;
        let _ = save(state, &t);
    }
    lines
}

pub(crate) fn dismiss(state: &Path) {
    let _guard = LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if load(state).is_some_and(|t| t.applied.is_empty() && t.phase != Phase::Running) {
        clear(state);
    }
}

pub(crate) fn keep_off(state: &Path, port: &Port) -> Result<(), String> {
    let _guard = LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(mut t) = load(state) else {
        return Ok(());
    };
    if t.phase != Phase::Found || t.kept_off.is_some() {
        return Ok(());
    }
    let Some(id) = t.culprit.clone() else {
        return Ok(());
    };
    let Some(s) = t.suspects.iter().find(|s| s.id == id).cloned() else {
        return Ok(());
    };
    let moved = match s.kind {
        ModKind::Dvr => {
            dvr_mod_engine::set_on(&id, port, false)?;
            Moved::Off
        }
        ModKind::File => {
            let from = live_file(port, &id).ok_or("gone")?;
            let to = unique(
                dvr_mod_engine::parked_path(port, &from)
                    .or_else(|| {
                        park_dir(&from).map(|d| d.join(from.file_name().unwrap_or_default()))
                    })
                    .ok_or("no folder")?,
            );
            if let Some(dir) = to.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            std::fs::rename(&from, &to).map_err(|e| e.to_string())?;
            Moved::Parked { from, to }
        }
    };
    t.kept_off = Some(Applied { id, moved });
    save(state, &t)
}

pub(crate) fn put_back(state: &Path, port: &Port) -> Result<(), String> {
    let _guard = LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(mut t) = load(state) else {
        return Ok(());
    };
    let Some(kept) = t.kept_off.take() else {
        return Ok(());
    };
    match &kept.moved {
        Moved::Off => dvr_mod_engine::set_on(&kept.id, port, true)?,
        Moved::Moving { from, to } | Moved::Parked { from, to } => {
            if to.exists() && !from.exists() {
                std::fs::rename(to, from).map_err(|e| e.to_string())?;
            }
        }
    }
    if t.applied.is_empty() {
        clear(state);
    } else {
        save(state, &t)?;
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StepView {
    pub step: u32,
    pub off: Vec<String>,
    pub fps: f64,
    pub back: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct View {
    pub phase: Phase,
    pub step: u32,
    pub off: Vec<String>,
    pub left: Vec<String>,
    pub suspects: Vec<Suspect>,
    pub base: f64,
    pub bad: f64,
    pub results: Vec<StepView>,
    pub culprit: Option<Suspect>,
    pub cancel: bool,
    pub kept_off: bool,
    pub stuck: Vec<String>,
    pub skipped: Vec<String>,
    pub note: Option<Note>,
    pub active: bool,
}

pub(crate) fn view(state: &Path) -> Option<View> {
    let t = load(state)?;
    Some(View {
        phase: t.phase,
        step: t.step,
        off: t.off.iter().map(|id| t.name(id)).collect(),
        left: t.candidates.iter().map(|id| t.name(id)).collect(),
        suspects: t.suspects.clone(),
        base: t.base,
        bad: t.bad,
        results: t
            .results
            .iter()
            .map(|r| StepView {
                step: r.step,
                off: r.off.iter().map(|id| t.name(id)).collect(),
                fps: r.fps,
                back: r.back,
            })
            .collect(),
        culprit: t
            .culprit
            .as_ref()
            .and_then(|id| t.suspects.iter().find(|s| &s.id == id).cloned()),
        cancel: t.cancel,
        kept_off: t.kept_off.is_some(),
        stuck: t.stuck.iter().map(|p| p.display().to_string()).collect(),
        skipped: t.skipped.iter().map(|id| t.name(id)).collect(),
        note: t.note,
        active: !t.applied.is_empty(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perf_check::{Change, How, Stats};

    struct Place {
        root: PathBuf,
        state: PathBuf,
        mods: PathBuf,
        port: Port,
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn place(name: &str) -> Place {
        let root =
            std::env::temp_dir().join(format!("dvr-perf-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mods = root.join("Vodka").join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(root.join("Vodka").join("vodka.exe"), b"MZ").unwrap();
        for file in ["Kerosene.asi", "HeavyWeight.asi", "Tracer.asi", "Other.dll"] {
            std::fs::write(mods.join(file), format!("MZ {file}")).unwrap();
        }
        let port = Port {
            mods: Some(mods.clone()),
            ..Port::from_program(root.join("Vodka").join("vodka.exe")).unwrap()
        };
        Place {
            state: root.join("state"),
            root,
            mods,
            port,
        }
    }

    fn change(file: &str) -> Change {
        Change {
            id: check::file_id(file),
            name: file.into(),
            kind: ModKind::File,
            how: How::Added,
            from: None,
            to: "x".into(),
        }
    }

    fn dropped(files: &[&str]) -> Session {
        Session {
            at: 10,
            version: Some("v1".into()),
            settings: "s".into(),
            stats: Some(Stats {
                rows: 60,
                median: 20.9,
                ..Default::default()
            }),
            counts: true,
            verdict: Verdict::Drop {
                base: 24.8,
                base_at: 5,
                pct: -15.7,
                changes: files.iter().map(|f| change(f)).collect(),
                start_like_before: false,
            },
            ..Default::default()
        }
    }

    fn played(fps: f64) -> Session {
        Session {
            version: Some("v1".into()),
            settings: "s".into(),
            stats: Some(Stats {
                rows: 40,
                median: fps,
                ..Default::default()
            }),
            counts: true,
            ..Default::default()
        }
    }

    fn present(p: &Place, file: &str) -> bool {
        p.mods.join(file).is_file()
    }

    #[test]
    fn the_test_halves_the_suspects_until_one_is_left_and_puts_everything_back() {
        let p = place("halves");
        let s = dropped(&["Kerosene.asi", "HeavyWeight.asi", "Tracer.asi"]);
        assert_eq!(
            start(&p.state, &p.port, &played(10.0)),
            Err(Refused::NoDrop)
        );
        start(&p.state, &p.port, &s).unwrap();
        assert_eq!(start(&p.state, &p.port, &s), Err(Refused::Running));

        let (lines, step) = before_play(&p.state, &p.port);
        assert_eq!(step, Some(1));
        assert!(
            lines[0].contains("Kerosene.asi, HeavyWeight.asi off"),
            "{lines:?}"
        );
        assert!(!present(&p, "Kerosene.asi") && !present(&p, "HeavyWeight.asi"));
        assert!(present(&p, "Tracer.asi") && present(&p, "Other.dll"));
        let parked = p.root.join("Vodka").join(PARK);
        assert!(parked.join("Kerosene.asi").is_file());
        let t = load(&p.state).unwrap();
        assert!(t
            .applied
            .iter()
            .all(|a| matches!(a.moved, Moved::Parked { .. })));

        let lines = after_play(&p.state, &p.port, Some(&played(24.5)));
        assert!(present(&p, "Kerosene.asi") && present(&p, "HeavyWeight.asi"));
        assert!(!parked.exists(), "the empty parking folder goes away");
        assert!(
            lines
                .iter()
                .any(|l| l.contains("step 2 with Kerosene.asi off")),
            "{lines:?}"
        );

        let (_, step) = before_play(&p.state, &p.port);
        assert_eq!(step, Some(2));
        assert!(!present(&p, "Kerosene.asi") && present(&p, "HeavyWeight.asi"));
        let short = Session {
            counts: false,
            ..played(25.0)
        };
        let lines = after_play(&p.state, &p.port, Some(&short));
        assert!(lines.iter().any(|l| l.contains("too short")), "{lines:?}");
        assert!(present(&p, "Kerosene.asi"));
        assert_eq!(load(&p.state).unwrap().step, 2);

        let (_, step) = before_play(&p.state, &p.port);
        assert_eq!(step, Some(2));
        let lines = after_play(&p.state, &p.port, Some(&played(20.0)));
        assert!(present(&p, "Kerosene.asi"));
        let t = load(&p.state).unwrap();
        assert_eq!(t.phase, Phase::Running);
        assert_eq!(t.off, [check::file_id("HeavyWeight.asi")]);
        assert!(lines
            .iter()
            .any(|l| l.contains("step 3 with HeavyWeight.asi off")));

        before_play(&p.state, &p.port);
        assert!(!present(&p, "HeavyWeight.asi"));
        after_play(&p.state, &p.port, Some(&played(24.9)));
        let t = load(&p.state).unwrap();
        assert_eq!(t.phase, Phase::Found);
        assert_eq!(t.culprit.as_deref(), Some("file:heavyweight.asi"));
        assert!(
            ["Kerosene.asi", "HeavyWeight.asi", "Tracer.asi", "Other.dll"]
                .iter()
                .all(|f| present(&p, f))
        );
        let v = view(&p.state).unwrap();
        assert_eq!(v.culprit.unwrap().name, "HeavyWeight.asi");
        assert_eq!(v.results.len(), 3);
        let (_, step) = before_play(&p.state, &p.port);
        assert_eq!(step, None, "a finished test switches nothing off");

        keep_off(&p.state, &p.port).unwrap();
        assert!(!present(&p, "HeavyWeight.asi"));
        assert!(p.mods.join("HeavyWeight.asi.disabled").is_file());
        assert!(view(&p.state).unwrap().kept_off);
        put_back(&p.state, &p.port).unwrap();
        assert!(present(&p, "HeavyWeight.asi"));
        assert!(load(&p.state).is_none());
    }

    #[test]
    fn a_crash_mid_session_loses_nothing_and_the_same_step_runs_again() {
        let p = place("crash");
        start(&p.state, &p.port, &dropped(&["Kerosene.asi"])).unwrap();
        let (_, step) = before_play(&p.state, &p.port);
        assert_eq!(step, Some(1));
        assert!(!present(&p, "Kerosene.asi"));
        assert!(
            recover(&p.state, |_| true).is_empty(),
            "nothing moves while the game runs"
        );
        assert!(!present(&p, "Kerosene.asi"));
        recover(&p.state, |_| false);
        assert!(present(&p, "Kerosene.asi"));
        let t = load(&p.state).unwrap();
        assert_eq!(
            (t.step, t.phase, t.note),
            (1, Phase::Running, Some(Note::Interrupted))
        );

        let mut t = load(&p.state).unwrap();
        let to = p.root.join("Vodka").join(PARK).join("Kerosene.asi");
        t.applied.push(Applied {
            id: check::file_id("Kerosene.asi"),
            moved: Moved::Moving {
                from: p.mods.join("Kerosene.asi"),
                to: to.clone(),
            },
        });
        save(&p.state, &t).unwrap();
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::rename(p.mods.join("Kerosene.asi"), &to).unwrap();
        let (_, step) = before_play(&p.state, &p.port);
        assert_eq!(
            step,
            Some(1),
            "an intent written before a move is finished first"
        );
        assert!(!present(&p, "Kerosene.asi"));
        assert_eq!(load(&p.state).unwrap().applied.len(), 1);
        let lines = after_play(&p.state, &p.port, Some(&played(24.0)));
        assert!(present(&p, "Kerosene.asi"));
        assert_eq!(load(&p.state).unwrap().phase, Phase::Found, "{lines:?}");
    }

    #[test]
    fn cancel_waits_for_the_game_and_then_puts_everything_back() {
        let p = place("cancel");
        start(&p.state, &p.port, &dropped(&["Kerosene.asi", "Tracer.asi"])).unwrap();
        before_play(&p.state, &p.port);
        assert!(!present(&p, "Kerosene.asi"));
        let said = cancel(&p.state, Some(&p.port), true);
        assert!(said[0].contains("when the game closes"));
        assert!(
            !present(&p, "Kerosene.asi"),
            "files stay while the game runs"
        );
        let lines = after_play(&p.state, &p.port, Some(&played(24.0)));
        assert!(present(&p, "Kerosene.asi"));
        assert!(load(&p.state).is_none(), "{lines:?}");

        start(&p.state, &p.port, &dropped(&["Kerosene.asi"])).unwrap();
        cancel(&p.state, Some(&p.port), false);
        assert!(load(&p.state).is_none());
        start(&p.state, &p.port, &dropped(&["Kerosene.asi"])).unwrap();
        before_play(&p.state, &p.port);
        std::fs::write(p.mods.join("Kerosene.asi"), b"MZ new copy").unwrap();
        let lines = cancel(&p.state, None, false);
        assert!(lines[0].contains("left its parked copy"), "{lines:?}");
        assert_eq!(
            std::fs::read(p.mods.join("Kerosene.asi")).unwrap(),
            b"MZ new copy"
        );
        assert!(load(&p.state).is_none());
    }

    #[test]
    fn when_no_single_mod_brings_the_frames_back_the_test_tries_all_of_them_off() {
        let p = place("several");
        start(&p.state, &p.port, &dropped(&["Kerosene.asi", "Tracer.asi"])).unwrap();
        before_play(&p.state, &p.port);
        after_play(&p.state, &p.port, Some(&played(20.0)));
        let t = load(&p.state).unwrap();
        assert_eq!(t.off, [check::file_id("Tracer.asi")]);
        before_play(&p.state, &p.port);
        after_play(&p.state, &p.port, Some(&played(20.5)));
        let t = load(&p.state).unwrap();
        assert!(t.all_off);
        assert_eq!(t.off.len(), 2);
        before_play(&p.state, &p.port);
        assert!(!present(&p, "Kerosene.asi") && !present(&p, "Tracer.asi"));
        after_play(&p.state, &p.port, Some(&played(24.6)));
        assert_eq!(load(&p.state).unwrap().phase, Phase::Several);
        assert!(present(&p, "Kerosene.asi") && present(&p, "Tracer.asi"));

        let q = place("notmods");
        start(&q.state, &q.port, &dropped(&["Kerosene.asi"])).unwrap();
        before_play(&q.state, &q.port);
        after_play(&q.state, &q.port, Some(&played(20.0)));
        assert_eq!(load(&q.state).unwrap().phase, Phase::NotMods);
        let mut changed = played(24.0);
        changed.settings = "other".into();
        start(&q.state, &q.port, &dropped(&["Kerosene.asi"])).unwrap();
        before_play(&q.state, &q.port);
        after_play(&q.state, &q.port, Some(&changed));
        assert_eq!(load(&q.state).unwrap().phase, Phase::Changed);
        assert!(present(&q, "Kerosene.asi"));
    }

    #[test]
    fn a_suspect_that_is_gone_counts_as_off_and_a_missing_one_never_blocks() {
        let p = place("gone");
        start(&p.state, &p.port, &dropped(&["Kerosene.asi", "Gone.asi"])).unwrap();
        let (lines, step) = before_play(&p.state, &p.port);
        assert_eq!(step, Some(1));
        assert!(lines[0].contains("Kerosene.asi off"), "{lines:?}");
        after_play(&p.state, &p.port, Some(&played(24.0)));
        assert_eq!(load(&p.state).unwrap().phase, Phase::Found);
    }
}
