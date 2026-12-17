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
}
