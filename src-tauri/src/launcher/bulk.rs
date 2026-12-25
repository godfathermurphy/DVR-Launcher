use super::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BulkKind {
    Install,
    Update,
    Warm,
    Uninstall,
}

impl BulkKind {
    fn shares_job(self) -> bool {
        matches!(self, BulkKind::Warm | BulkKind::Uninstall)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Done,
    Failed,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Queued {
    pub(crate) repo: String,
    pub(crate) kind: BulkKind,
    pub(crate) pressed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Failure {
    pub(crate) repo: String,
    pub(crate) reason: Option<String>,
}

pub(crate) struct Bulk {
    pub(crate) kind: BulkKind,
    pub(crate) total: usize,
    pub(crate) done: usize,
    pub(crate) waiting: VecDeque<Queued>,
    pub(crate) current: Option<(Queued, u64)>,
    pub(crate) failed: Vec<Failure>,
}

impl Bulk {
    fn new(kind: BulkKind, repos: Vec<String>) -> Option<Bulk> {
        let mut waiting: VecDeque<Queued> = VecDeque::new();
        for repo in repos {
            if !waiting
                .iter()
                .any(|other| project_key(&other.repo) == project_key(&repo))
            {
                waiting.push_back(Queued {
                    repo,
                    kind,
                    pressed: false,
                });
            }
        }
        (!waiting.is_empty()).then(|| Bulk {
            kind,
            total: waiting.len(),
            done: 0,
            waiting,
            current: None,
            failed: Vec::new(),
        })
    }

    pub(crate) fn running(&self) -> bool {
        self.current.is_some() || !self.waiting.is_empty()
    }

    pub(crate) fn kind_now(&self) -> BulkKind {
        self.current
            .as_ref()
            .map_or(self.kind, |(item, _)| item.kind)
    }

    pub(crate) fn holds(&self, repo: &str) -> bool {
        let key = project_key(repo);
        self.current
            .iter()
            .map(|(item, _)| item)
            .chain(&self.waiting)
            .any(|item| project_key(&item.repo) == key)
    }

    fn waiting_index(&self, repo: &str) -> Option<usize> {
        let key = project_key(repo);
        self.waiting
            .iter()
            .position(|item| project_key(&item.repo) == key)
    }

    pub(crate) fn move_waiting(&mut self, repo: &str, up: bool) -> bool {
        let Some(at) = self.waiting_index(repo) else {
            return false;
        };
        let to = if up { at.checked_sub(1) } else { Some(at + 1) };
        if let Some(to) = to.filter(|to| *to < self.waiting.len()) {
            self.waiting.swap(at, to);
        }
        true
    }

    pub(crate) fn remove_waiting(&mut self, repo: &str) -> bool {
        let Some(at) = self.waiting_index(repo) else {
            return false;
        };
        self.waiting.remove(at);
        self.total -= 1;
        true
    }

    fn record(&mut self, outcome: Outcome) {
        let Some((Queued { repo, .. }, _)) = self.current.take() else {
            return;
        };
        match outcome {
            Outcome::Done => self.done += 1,
            Outcome::Failed => self.failed.push(Failure { repo, reason: None }),
            Outcome::Stopped => self.waiting.clear(),
        }
    }
}

impl App {
    pub(crate) fn start_bulk(&mut self, kind: BulkKind, repos: Vec<String>) -> Result<(), String> {
        for repo in &repos {
            self.project(repo)?;
        }
        if let Some(bulk) = self.bulk.as_mut().filter(|bulk| bulk.running()) {
            if kind.shares_job() || bulk.kind_now().shares_job() || bulk.kind.shares_job() {
                return Err(msg_str!("Wait for the current job to finish.").into());
            }
            let Some(more) = Bulk::new(kind, repos) else {
                return Err(msg_str!("No project was chosen.").into());
            };
            for item in more.waiting {
                if !bulk.holds(&item.repo) {
                    bulk.waiting.push_back(item);
                    bulk.total += 1;
                }
            }
            self.advance_bulk();
            return Ok(());
        }
        self.bulk = Some(Bulk::new(kind, repos).ok_or(msg_str!("No project was chosen."))?);
        self.advance_bulk();
        Ok(())
    }

    pub(crate) fn stop_bulk(&mut self) {
        match &mut self.bulk {
            Some(bulk) if bulk.running() => bulk.waiting.clear(),
            _ => self.bulk = None,
        }
    }

    pub(crate) fn enqueue_build(&mut self, repo: String, kind: BulkKind) {
        let item = Queued {
            repo,
            kind,
            pressed: true,
        };
        match &mut self.bulk {
            Some(bulk) if bulk.running() => {
                if !bulk.holds(&item.repo) {
                    bulk.waiting.push_back(item);
                    bulk.total += 1;
                }
            }
            _ => {
                self.bulk = Some(Bulk {
                    kind,
                    total: 1,
                    done: 0,
                    waiting: VecDeque::from([item]),
                    current: None,
                    failed: Vec::new(),
                });
            }
        }
        self.advance_bulk();
    }

    pub(crate) fn advance_bulk(&mut self) {
        if self.bulk.is_none() {
            return;
        }
        self.apply_all_job_results();
        if let Some((item, generation)) = self.bulk.as_ref().and_then(|bulk| bulk.current.clone()) {
            let Some(outcome) = self.bulk_outcome(item.kind, &item.repo, generation) else {
                return;
            };
            if let Some(bulk) = &mut self.bulk {
                bulk.record(outcome);
            }
        }
        while !self.job_running().0 {
            let Some(item) = self.bulk.as_mut().and_then(|bulk| bulk.waiting.pop_front()) else {
                return;
            };
            if item.kind.shares_job() {
                self.keep_failed_shared_job();
            }
            let before = self.next_generation;
            let started = self.start_bulk_item(&item);
            let generation = self.next_generation;
            let Some(bulk) = &mut self.bulk else {
                return;
            };
            match started {
                Ok(()) if generation != before => {
                    bulk.current = Some((item, generation));
                    self.ctx.request_repaint();
                    return;
                }
                started => bulk.failed.push(Failure {
                    repo: item.repo,
                    reason: started.err(),
                }),
            }
        }
    }

    fn keep_failed_shared_job(&mut self) {
        let kept = {
            let job = self.job.lock().unwrap();
            let Some(repo) = job.repo.clone().filter(|_| job.failed && !job.running) else {
                return;
            };
            if self
                .builds
                .get(&repo)
                .is_some_and(|build| build.lock().unwrap().running)
            {
                return;
            }
            (
                repo.clone(),
                Job {
                    generation: job.generation,
                    repo: Some(repo),
                    stage: job.stage.clone(),
                    log: job.log.clone(),
                    log_head: job.log_head.clone(),
                    omitted_log_lines: job.omitted_log_lines,
                    failed: true,
                    stopped: job.stopped,
                    ..Job::default()
                },
            )
        };
        let (repo, job) = kept;
        self.builds
            .0
            .insert(ProjectBuilds::key(&repo), Arc::new(Mutex::new(job)));
    }

    fn bulk_outcome(&self, kind: BulkKind, repo: &str, generation: u64) -> Option<Outcome> {
        let job = if kind.shares_job() {
            &self.job
        } else {
            self.builds.get(repo)?
        };
        let job = job.lock().unwrap();
        if job.generation != generation {
            return Some(Outcome::Failed);
        }
        if job.running {
            return None;
        }
        Some(match (job.stopped, job.failed) {
            (true, _) => Outcome::Stopped,
            (_, true) => Outcome::Failed,
            _ => Outcome::Done,
        })
    }

    fn start_bulk_item(&mut self, item: &Queued) -> Result<(), String> {
        let (kind, repo) = (item.kind, item.repo.as_str());
        let p = self.project(repo)?;
        if item.pressed {
            return self.start_install(p);
        }
        let installed = self.installed_on_disk(&p) && p.local_exe.is_none();
        let action = match kind {
            BulkKind::Install if self.installed_on_disk(&p) => {
                return Err(msg_str!("It is already installed.").into());
            }
            BulkKind::Install if !p.is_git() => {
                return Err(msg_str!("It is not installed by DVR Launcher.").into());
            }
            BulkKind::Install if !p.custom && !self.saved.trusted.contains(&p.repo) => {
                return Err(msg_str!("It was not marked as trusted.").into());
            }
            BulkKind::Install => return self.start_install(p),
            _ if !installed => {
                return Err(msg_str!("It is not installed by DVR Launcher.").into());
            }
            BulkKind::Update if self.update_for(&p).is_none() => {
                return Err(msg_str!("There is no update for it.").into());
            }
            BulkKind::Update => return self.start_install(p),
            BulkKind::Warm if p.runs_standalone() => {
                return Err(msg_str!("It has no shaders to warm up.").into());
            }
            BulkKind::Warm if !self.files_ok() => {
                return Err(msg_str!("Choose the folder with your game files first.").into());
            }
            BulkKind::Warm => Action::Warm { repo: p.repo },
            BulkKind::Uninstall => Action::Uninstall { repo: p.repo },
        };
        self.act(action).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bulk(repos: &[&str]) -> Bulk {
        Bulk::new(
            BulkKind::Update,
            repos.iter().map(|r| r.to_string()).collect(),
        )
        .unwrap()
    }

    fn take(bulk: &mut Bulk, outcome: Outcome) {
        let item = bulk.waiting.pop_front().unwrap();
        bulk.current = Some((item, 1));
        assert!(bulk.running());
        bulk.record(outcome);
    }

    #[test]
    fn repeated_projects_are_queued_once() {
        let b = bulk(&["a/One", "b/two", "A/one"]);
        assert_eq!((b.total, b.waiting.len()), (2, 2));
        assert!(Bulk::new(BulkKind::Warm, Vec::new()).is_none());
    }

    #[test]
    fn a_failure_does_not_stop_the_others() {
        let mut b = bulk(&["a/a", "b/b", "c/c"]);
        take(&mut b, Outcome::Done);
        take(&mut b, Outcome::Failed);
        take(&mut b, Outcome::Done);
        assert!(!b.running());
        assert_eq!(b.done, 2);
        assert_eq!(b.failed.len(), 1);
        assert_eq!(b.failed[0].repo, "b/b");
    }

    #[test]
    fn stopping_one_drops_the_rest() {
        let mut b = bulk(&["a/a", "b/b", "c/c"]);
        take(&mut b, Outcome::Done);
        take(&mut b, Outcome::Stopped);
        assert!(!b.running());
        assert_eq!((b.done, b.failed.len(), b.total), (1, 0, 3));
    }

    fn app() -> App {
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        app.saved.custom = ["x/one", "x/two"]
            .into_iter()
            .map(|repo| Project {
                repo: format!("vilauncher-bulk-test-{}/{repo}", std::process::id()),
                ..test_project()
            })
            .collect();
        app
    }

    #[test]
    fn projects_that_cannot_be_done_are_noted_and_nothing_starts() {
        let mut app = app();
        let repos: Vec<String> = app.saved.custom.iter().map(|p| p.repo.clone()).collect();
        assert!(app
            .start_bulk(BulkKind::Uninstall, vec!["no/such".into()])
            .is_err());
        assert!(app.start_bulk(BulkKind::Uninstall, Vec::new()).is_err());
        for kind in [BulkKind::Uninstall, BulkKind::Update, BulkKind::Warm] {
            app.start_bulk(kind, repos.clone()).unwrap();
            let bulk = app.bulk.as_ref().unwrap();
            assert!(!bulk.running());
            assert_eq!((bulk.done, bulk.failed.len()), (0, 2));
            assert!(bulk.failed.iter().all(|f| f.reason.is_some()));
        }
        assert_eq!(app.next_generation, 0);
        app.stop_bulk();
        assert!(app.bulk.is_none());
    }

    #[test]
    fn an_untrusted_listed_project_is_not_installed() {
        let mut app = app();
        let listed = Project {
            custom: false,
            ..app.saved.custom.remove(0)
        };
        *app.projects.lock().unwrap() = Some(Ok(vec![listed.clone()]));
        app.start_bulk(BulkKind::Install, vec![listed.repo.clone()])
            .unwrap();
        let bulk = app.bulk.as_ref().unwrap();
        assert_eq!(bulk.failed.len(), 1);
        assert_eq!(
            bulk.failed[0].reason.as_deref(),
            Some(msg_str!("It was not marked as trusted."))
        );
        assert_eq!(app.next_generation, 0);
    }

    #[test]
    fn the_queue_waits_for_the_running_job() {
        let mut app = app();
        let repos: Vec<String> = app.saved.custom.iter().map(|p| p.repo.clone()).collect();
        app.job.lock().unwrap().running = true;
        app.start_bulk(BulkKind::Uninstall, repos.clone()).unwrap();
        assert_eq!(app.bulk.as_ref().unwrap().waiting.len(), 2);
        assert!(app.start_bulk(BulkKind::Uninstall, repos).is_err());
        app.stop_bulk();
        app.job.lock().unwrap().running = false;
        app.advance_bulk();
        let bulk = app.bulk.as_ref().unwrap();
        assert!(!bulk.running());
        assert!(bulk.failed.is_empty());
    }

    #[test]
    fn waiting_projects_move_and_leave_the_queue() {
        let mut b = bulk(&["a/a", "b/b", "c/c"]);
        assert!(b.move_waiting("C/c", true));
        assert!(b.move_waiting("a/a", true), "the first stays first");
        let order = |b: &Bulk| b.waiting.iter().map(|i| i.repo.clone()).collect::<Vec<_>>();
        assert_eq!(order(&b), ["a/a", "c/c", "b/b"]);
        assert!(b.move_waiting("a/a", false));
        assert_eq!(order(&b), ["c/c", "a/a", "b/b"]);
        assert!(b.remove_waiting("a/a"));
        assert_eq!(
            (order(&b), b.total),
            (vec!["c/c".to_owned(), "b/b".to_owned()], 2)
        );
        assert!(!b.remove_waiting("a/a"));
        assert!(!b.move_waiting("x/x", true));
        take(&mut b, Outcome::Done);
        b.current = Some((b.waiting.pop_front().unwrap(), 2));
        assert!(b.holds("b/b"));
        assert!(!b.remove_waiting("b/b"));
    }

    #[test]
    fn installs_pressed_while_one_builds_join_one_queue() {
        let mut app = app();
        let repos: Vec<String> = app.saved.custom.iter().map(|p| p.repo.clone()).collect();
        let other = app.builds.start("x/building", 1).unwrap();
        assert!(app.should_queue(&app.project(&repos[0]).unwrap()));
        app.act(Action::Install {
            repo: repos[0].clone(),
            place: None,
        })
        .unwrap();
        app.act(Action::Install {
            repo: repos[1].clone(),
            place: None,
        })
        .unwrap();
        app.act(Action::Install {
            repo: repos[0].clone(),
            place: None,
        })
        .unwrap();
        let bulk = app.bulk.as_ref().unwrap();
        assert_eq!(bulk.total, 2);
        assert!(bulk
            .waiting
            .iter()
            .all(|item| item.pressed && item.kind == BulkKind::Install));
        assert_eq!(bulk.waiting[0].repo, repos[0]);
        assert_eq!(app.next_generation, 0, "nothing starts beside the build");
        app.start_bulk(BulkKind::Update, vec![repos[1].clone()])
            .unwrap();
        assert_eq!(app.bulk.as_ref().unwrap().total, 2);
        app.act(Action::MoveQueued {
            repo: repos[1].clone(),
            up: true,
        })
        .unwrap();
        assert_eq!(app.bulk.as_ref().unwrap().waiting[0].repo, repos[1]);
        app.act(Action::Unqueue {
            repo: repos[1].clone(),
        })
        .unwrap();
        assert!(app
            .act(Action::Unqueue {
                repo: repos[1].clone()
            })
            .is_err());
        assert_eq!(app.bulk.as_ref().unwrap().total, 1);
        assert!(app
            .start_bulk(BulkKind::Warm, vec![repos[0].clone()])
            .is_err());
        app.advance_bulk();
        assert_eq!(app.next_generation, 0);
        other.lock().unwrap().running = false;
    }

    #[test]
    fn a_failed_shared_job_keeps_its_log_for_its_project() {
        let mut app = app();
        let repo = app.saved.custom[0].repo.clone();
        {
            let mut job = app.job.lock().unwrap();
            job.repo = Some(repo.clone());
            job.failed = true;
            job.log = vec!["ERROR: the warm-up failed".into()];
        }
        app.keep_failed_shared_job();
        *app.job.lock().unwrap() = Job::default();
        assert_eq!(
            app.project_log_from(Some(&repo), 0).lines,
            ["ERROR: the warm-up failed"]
        );
        let other = app.saved.custom[1].repo.clone();
        app.job.lock().unwrap().repo = Some(other.clone());
        app.keep_failed_shared_job();
        assert!(app.builds.get(&other).is_none());
    }

    #[test]
    fn results_of_an_ended_job_are_taken_before_the_next_start() {
        let mut app = app();
        let gone = app.saved.custom[1].repo.clone();
        app.bulk = Bulk::new(BulkKind::Uninstall, vec![app.saved.custom[0].repo.clone()]);
        app.job.lock().unwrap().removed_archive = Some(gone.clone());
        app.advance_bulk();
        assert!(app.saved.custom.iter().all(|p| p.repo != gone));
    }
}
