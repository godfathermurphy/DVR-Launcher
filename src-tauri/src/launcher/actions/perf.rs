use super::*;
use crate::perf_check as check;
use crate::perf_test as test;

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PerfStep {
    Start,
    Stop,
    KeepOff,
    PutBack,
    Dismiss,
}

#[derive(Serialize)]
struct PerfView {
    sessions: Vec<check::Session>,
    test: Option<test::View>,
    playing: bool,
}

fn value_of(view: &crate::larp_settings::View, text: &str, key: &str) -> String {
    view.options.iter().find(|o| o.key == key).map_or_else(
        || crate::larp_settings::current(text, key),
        |o| o.value.clone(),
    )
}

fn latest_played(sessions: &[check::Session]) -> Option<&check::Session> {
    sessions.iter().rev().find(|s| s.counts && s.test.is_none())
}

impl App {
    pub(super) fn perf_check(&self, repo: &str) -> Result<Value, String> {
        let p = self.project(repo)?;
        let state = project_state(&p.repo);
        let mut sessions = check::load(&state);
        sessions.reverse();
        serde_json::to_value(PerfView {
            sessions,
            test: test::view(&state),
            playing: perf_hooks::game_on_for(self, &p.repo),
        })
        .map_err(|e| e.to_string())
    }

    pub(super) fn perf_test(&self, repo: &str, step: PerfStep) -> Result<Value, String> {
        let p = self.project(repo)?;
        let state = project_state(&p.repo);
        let port = self.dvr_port(&p.repo)?;
        let playing = perf_hooks::game_on_for(self, &p.repo);
        let refused = |reason: &str| Ok(json!({ "ok": false, "reason": reason }));
        match step {
            PerfStep::Start => {
                let Some(port) = port else {
                    return refused("no_mods");
                };
                let sessions = check::load(&state);
                let Some(last) = latest_played(&sessions) else {
                    return refused("no_drop");
                };
                match test::start(&state, &port, last) {
                    Ok(_) => {}
                    Err(test::Refused::Running) => return refused("running"),
                    Err(test::Refused::NoChanges) => return refused("no_changes"),
                    Err(test::Refused::NoDrop) => return refused("no_drop"),
                }
            }
            PerfStep::Stop => {
                test::cancel(&state, port.as_ref(), playing);
            }
            PerfStep::KeepOff | PerfStep::PutBack => {
                if playing {
                    return refused("playing");
                }
                let Some(port) = port else {
                    return refused("no_mods");
                };
                let done = if step == PerfStep::KeepOff {
                    test::keep_off(&state, &port)
                } else {
                    test::put_back(&state, &port)
                };
                if let Err(error) = done {
                    return Ok(json!({ "ok": false, "reason": "files", "detail": error }));
                }
            }
            PerfStep::Dismiss => test::dismiss(&state),
        }
        Ok(json!({ "ok": true }))
    }

    pub(super) fn frame_fix(
        &mut self,
        repo: &str,
        at: u64,
        kind: crate::frame_causes::Kind,
        undo: bool,
    ) -> Result<Value, String> {
        let p = self.project(repo)?;
        let refused = |reason: &str| Ok(json!({ "ok": false, "reason": reason }));
        if self.larp_game_running(&p.repo) {
            return refused("playing");
        }
        let state = project_state(&p.repo);
        let mut sessions = check::load(&state);
        let Some(cause) = sessions
            .iter_mut()
            .find(|s| s.at == at)
            .and_then(|s| s.frames.as_mut())
            .and_then(|f| f.causes.iter_mut().find(|c| c.kind == kind))
            .filter(|c| !c.fix.is_empty())
        else {
            return refused("gone");
        };
        if cause.applied != undo {
            return Ok(json!({ "ok": true }));
        }
        let now = self.larp_settings(&p.repo)?;
        let text = std::fs::read_to_string(self.larp_settings_file(&p.repo)?).unwrap_or_default();
        let plan: Vec<(String, String)> = if undo {
            cause
                .fix
                .iter()
                .filter(|c| value_of(&now, &text, &c.key) == c.to)
                .filter_map(|c| Some((c.key.clone(), c.from.clone()?)))
                .collect()
        } else {
            for c in &mut cause.fix {
                c.from = Some(value_of(&now, &text, &c.key));
            }
            cause
                .fix
                .iter()
                .map(|c| (c.key.clone(), c.to.clone()))
                .collect()
        };
        let mut done: Vec<(String, String)> = Vec::new();
        for (key, value) in plan {
            let before = value_of(&now, &text, &key);
            let set = self.act(Action::SetLarpSetting {
                repo: p.repo.clone(),
                key: key.clone(),
                value,
            });
            if let Err(error) = set {
                for (key, value) in done.into_iter().rev() {
                    let _ = self.act(Action::SetLarpSetting {
                        repo: p.repo.clone(),
                        key,
                        value,
                    });
                }
                return Ok(json!({ "ok": false, "reason": "refused", "detail": error }));
            }
            done.push((key, before));
        }
        cause.applied = !undo;
        if undo {
            for c in &mut cause.fix {
                c.from = None;
            }
        }
        check::save(&state, &sessions)?;
        Ok(json!({ "ok": true }))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::frame_causes::{self as frames, Kind};

    const REPO: &str = "larpcity/larp";
    const MINE: &str = "[picture]\r\nframe_generation = 3x\r\nframe_warp = on\r\nneural_rendering = on\r\nray_reconstruction = on\r\ntexture_detail = full\r\n";

    fn value(settings: &Path, key: &str) -> String {
        crate::larp_settings::current(&std::fs::read_to_string(settings).unwrap(), key)
    }

    fn applied(state: &Path, kind: Kind) -> bool {
        check::load(state)[0]
            .frames
            .as_ref()
            .unwrap()
            .causes
            .iter()
            .find(|c| c.kind == kind)
            .unwrap()
            .applied
    }

    #[test]
    fn a_frame_fix_changes_the_settings_for_the_next_start_and_undo_puts_them_back() {
        let Some(root) = crate::launcher::parallel_install_tests::in_own_process(
            "DVR_TEST_FRAME_FIX_ROOT",
            "launcher::actions::perf::tests::a_frame_fix_changes_the_settings_for_the_next_start_and_undo_puts_them_back",
        ) else {
            return;
        };
        std::env::set_var("LOCALAPPDATA", root.join("Local"));
        std::env::set_var("APPDATA", root.join("Roaming"));
        crate::launcher::set_install_dir(root.join("workspace").to_str().unwrap());
        let installed = target_dir(REPO);
        std::fs::create_dir_all(&installed).unwrap();
        std::fs::write(
            installed.join("larp.exe"),
            b"MZ frame_generation frame_warp neural_rendering ray_reconstruction texture_detail",
        )
        .unwrap();
        record_rust_install(
            REPO,
            &RustInstall {
                executable: Some(PathBuf::from("larp.exe")),
                victory: true,
            },
        )
        .unwrap();
        let project = Project {
            name: "LarpCity".into(),
            repo: REPO.into(),
            ..test_project()
        };
        let mut app = App::without_background(
            crate::notify::Ctx::new(|| {}),
            Saved {
                custom: vec![project],
                ..Saved::default()
            },
        );
        let settings = app.larp_settings_file(REPO).unwrap();
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, MINE).unwrap();
        let found = frames::frames(frames::Sources {
            settings: Some(MINE),
            observed: None,
            env: &[],
            caps: Vec::new(),
            fps: Some(24.8),
            low: Some(8.8),
            minutes: Some(18.0),
            memory: Some(0.94),
            card_gb: Some(8.0),
            waits: 0,
            moved: false,
        });
        assert_eq!(found.causes[0].kind, Kind::FrameGeneration);
        let state = project_state(REPO);
        check::save(
            &state,
            &[check::Session {
                at: 7,
                port: REPO.into(),
                frames: Some(found),
                ..Default::default()
            }],
        )
        .unwrap();
        let ok = json!({ "ok": true });

        assert_eq!(
            app.frame_fix(REPO, 7, Kind::FrameGeneration, false)
                .unwrap(),
            ok
        );
        assert_eq!(value(&settings, "frame_generation"), "off");
        assert!(applied(&state, Kind::FrameGeneration));
        assert_eq!(app.frame_fix(REPO, 7, Kind::CardMemory, false).unwrap(), ok);
        assert_eq!(value(&settings, "texture_detail"), "1 level down");
        assert_eq!(value(&settings, "neural_rendering"), "off");
        assert_eq!(value(&settings, "ray_reconstruction"), "off");
        assert_eq!(value(&settings, "frame_warp"), "on");

        let by_hand = std::fs::read_to_string(&settings)
            .unwrap()
            .replace("neural_rendering = off", "neural_rendering = on");
        std::fs::write(&settings, by_hand).unwrap();
        assert_eq!(app.frame_fix(REPO, 7, Kind::CardMemory, true).unwrap(), ok);
        assert_eq!(value(&settings, "texture_detail"), "full");
        assert_eq!(value(&settings, "ray_reconstruction"), "on");
        assert_eq!(value(&settings, "neural_rendering"), "on");
        assert!(!applied(&state, Kind::CardMemory));
        assert_eq!(
            app.frame_fix(REPO, 7, Kind::FrameGeneration, true).unwrap(),
            ok
        );
        assert_eq!(value(&settings, "frame_generation"), "3x");
        assert!(!applied(&state, Kind::FrameGeneration));
        assert_eq!(
            app.frame_fix(REPO, 8, Kind::FrameGeneration, false)
                .unwrap(),
            json!({ "ok": false, "reason": "gone" })
        );
    }
}
