use super::{
    project_data, project_key, save_import, shared_saves, workspace, App, Ctx, Job, Project,
};
use crate::save_store::{self, Meta, Source, Store, Taken, DURING};
use crate::stories::{self, Settled};
use crate::{save_fs, save_ops, saves};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

const PLAY_RETRY: Duration = Duration::from_secs(5);
const CHANGE_RETRY: Duration = Duration::from_secs(2);
const GAME_CLOSING: Duration = Duration::from_secs(30);
const STORY_WATCH: Duration = Duration::from_secs(5);
const PLAY_WATCH: Duration = Duration::from_secs(3);
const BEFORE_CLOSING: Duration = Duration::from_secs(2);

static WATCHING: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

pub(super) fn store(repo: &str) -> Store {
    Store::at(save_import::backup_root(repo))
}

static WITHOUT_COPY: Mutex<BTreeSet<(String, String)>> = Mutex::new(BTreeSet::new());

static FIRST_COPY: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

pub(super) fn allow_once(repo: &str, change: &str) {
    WITHOUT_COPY
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert((project_key(repo), change.to_owned()));
}

pub(super) fn take_once(repo: &str, change: &str) -> bool {
    WITHOUT_COPY
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .remove(&(project_key(repo), change.to_owned()))
}

static NOTICES: Mutex<Vec<(u64, String)>> = Mutex::new(Vec::new());
static NOTICE_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) fn tell(text: String) {
    let mut list = NOTICES.lock().unwrap_or_else(PoisonError::into_inner);
    if !list.iter().any(|(_, known)| *known == text) {
        list.push((NOTICE_ID.fetch_add(1, Ordering::Relaxed), text));
    }
}

pub(crate) fn notices() -> Vec<(u64, String)> {
    NOTICES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

pub(crate) fn dismiss(id: u64) {
    NOTICES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .retain(|(known, _)| *known != id);
}

fn port_meta(p: &Project, reason: &'static str, pin: bool) -> Meta {
    Meta {
        reason,
        pin,
        repo: Some(p.repo.clone()),
        port: Some(p.name.clone()),
        build: super::installed_version(&p.repo),
        ..Meta::default()
    }
}

fn heal(project: &Path, job: &Arc<Mutex<Job>>) {
    if let Some(note) = saves::heal(project) {
        job.lock().unwrap().log.push(note.clone());
        tell(note);
    }
}

fn worth_retrying(error: &std::io::Error) -> bool {
    !matches!(save_fs::code(error), "space" | "redirected")
}

fn take_twice(
    keeper: &Store,
    source: &Source,
    meta: &Meta,
    wait: Duration,
) -> std::io::Result<Taken> {
    keeper.take(source, meta).or_else(|error| {
        if !worth_retrying(&error) {
            return Err(error);
        }
        std::thread::sleep(wait);
        keeper.take(source, meta)
    })
}

fn blocked(job: &Arc<Mutex<Job>>, change: &'static str, reason: &str) -> String {
    let message = msg!("Your story could not be copied first: {reason}");
    job.lock().unwrap().story_blocked = Some((change.to_owned(), message.clone()));
    message
}

pub(super) fn before_build_change(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    program_args: &[String],
    change: &'static str,
) -> Result<(), String> {
    let say = |line: String| {
        job.lock().unwrap().log.push(line);
        ctx.request_repaint();
    };
    if take_once(&p.repo, change) {
        say("Changing the build without a copy of the story first, as chosen.".into());
        return Ok(());
    }
    if !super::controls_saves(p, program_args) {
        say("This program keeps its own saves, so DVR has no story of it to copy.".into());
        return Ok(());
    }
    if let Err(reason) = save_import::no_story_open(&p.repo) {
        return Err(blocked(job, change, &reason));
    }
    let project = project_data(&p.repo);
    if shared_saves().is_some() && !project.is_dir() {
        return Err(blocked(
            job,
            change,
            msg_str!("the shared saves folder is not available"),
        ));
    }
    heal(&project, job);
    say("Copying the story before changing the build.".into());
    let keeper = store(&p.repo);
    let source = Source::of(&saves::resolve_story(&project, false).data);
    let taken = take_twice(&keeper, &source, &port_meta(p, change, true), CHANGE_RETRY);
    ctx.request_repaint();
    match taken {
        Ok(Taken {
            id: Some(id), made, ..
        }) => {
            let copy = keeper.root.join(id);
            say(if made {
                format!("Story copied: {}", copy.display())
            } else {
                format!("The story is already in the copy {}", copy.display())
            });
            Ok(())
        }
        Ok(_) => {
            say("There is no story to copy yet.".into());
            Ok(())
        }
        Err(error) => Err(blocked(job, change, &save_fs::plain(&error))),
    }
}

fn around_play(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    data: &Path,
    moment: &'static str,
    outcome: Option<&'static str>,
    story: Option<&str>,
) -> Option<String> {
    let keeper = store(&p.repo);
    let meta = Meta {
        moment: Some(moment),
        outcome,
        ..port_meta(p, "play", false)
    };
    let mut source = Source::of(data);
    if let Some(id) = story {
        source.story = stories::story_key(id);
    }
    let taken = if moment == DURING {
        keeper.take(&source, &meta)
    } else {
        take_twice(&keeper, &source, &meta, PLAY_RETRY)
    };
    let say = |line: String| job.lock().unwrap().log.push(line);
    match taken {
        Ok(Taken {
            id: Some(id),
            made: true,
            ..
        }) => {
            say(format!(
                "Story copied {moment} playing: {}",
                keeper.root.join(id).display()
            ));
            None
        }
        Ok(Taken { id: Some(id), .. }) if outcome.is_some() => {
            say(format!(
                "The story as it is now is already copied: {}",
                keeper.root.join(id).display()
            ));
            None
        }
        Ok(_) => None,
        Err(error) => {
            let reason = save_fs::plain(&error);
            say(format!(
                "The story could not be copied {moment} playing: {reason}"
            ));
            Some(reason)
        }
    }
}

type Reading = Vec<(PathBuf, u64, Option<std::time::SystemTime>)>;

fn reading(source: &Source) -> Reading {
    let listing = save_fs::walk(&source.saves, &save_fs::every).ok().flatten();
    let mut files: Reading = listing
        .map(|listing| {
            listing
                .files
                .into_iter()
                .map(|(path, bytes)| {
                    let at = std::fs::metadata(listing.root.join(&path))
                        .and_then(|meta| meta.modified())
                        .ok();
                    (path, bytes, at)
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

pub(crate) struct PlayCopies {
    job: Arc<Mutex<Job>>,
    p: Project,
    data: PathBuf,
    story: Option<String>,
    copied: Mutex<Reading>,
    done: AtomicBool,
}

impl PlayCopies {
    pub(super) fn start(
        job: &Arc<Mutex<Job>>,
        p: &Project,
        data: &Path,
        story: Option<&str>,
    ) -> Arc<PlayCopies> {
        let copies = Arc::new(PlayCopies {
            job: job.clone(),
            p: p.clone(),
            data: data.to_path_buf(),
            story: story.map(str::to_owned),
            copied: Mutex::new(reading(&Source::of(data))),
            done: AtomicBool::new(false),
        });
        let watch = copies.clone();
        std::thread::spawn(move || watch.follow());
        copies
    }

    fn follow(&self) {
        let source = Source::of(&self.data);
        let mut last: Option<Reading> = None;
        let mut waited = Instant::now();
        while !self.done.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(250));
            if waited.elapsed() < PLAY_WATCH {
                continue;
            }
            waited = Instant::now();
            let now = reading(&source);
            if last.as_ref() == Some(&now) {
                self.copy(now);
            } else {
                last = Some(now);
            }
        }
    }

    fn copy(&self, now: Reading) {
        let mut copied = self.copied.lock().unwrap_or_else(PoisonError::into_inner);
        if *copied == now || self.done.load(Ordering::Relaxed) {
            return;
        }
        around_play(
            &self.job,
            &self.p,
            &self.data,
            DURING,
            None,
            self.story.as_deref(),
        );
        *copied = now;
    }

    pub(super) fn before_closing(self: &Arc<Self>) {
        let (send, copied) = std::sync::mpsc::channel();
        let copies = self.clone();
        std::thread::spawn(move || {
            copies.copy(reading(&Source::of(&copies.data)));
            let _ = send.send(());
        });
        let _ = copied.recv_timeout(BEFORE_CLOSING);
    }

    pub(super) fn end(&self) {
        self.done.store(true, Ordering::Relaxed);
    }
}

pub(super) fn before_play(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    project: &Path,
    choice: &saves::LaunchSave,
) -> Result<PathBuf, String> {
    settle_stories(job, &p.repo)?;
    heal(project, job);
    let current = saves::resolve_story(project, false).data;
    around_play(job, p, &current, "before", None, None);
    saves::prepare(project, choice).map_err(|error| format!("Could not prepare saves: {error}"))
}

pub(super) fn after_play(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    data: &Path,
    outcome: &'static str,
    story: Option<&str>,
) {
    if let Some(reason) = around_play(job, p, data, "after", Some(outcome), story) {
        tell(msg!("This session was not copied: {reason}"));
    }
}

fn not_back(error: &std::io::Error) -> String {
    let reason = save_fs::plain(error);
    msg!("DVR could not put your own story back yet: {reason}. It tries again at the next Play and when DVR starts.")
}

fn story_back() -> String {
    msg_str!("DVR put your own story back after the last session with another story.").into()
}

fn story_waits() -> String {
    msg_str!(
        "Another story is still in the game. When the game closes, DVR puts your own story back."
    )
    .into()
}

fn settle_stories(job: &Arc<Mutex<Job>>, repo: &str) -> Result<(), String> {
    match stories::settle(&save_import::stories_root(repo), &workspace()) {
        Ok(Settled::Clear) => Ok(()),
        Ok(Settled::Finished) => {
            let note = story_back();
            job.lock().unwrap().log.push(note.clone());
            tell(note);
            Ok(())
        }
        Ok(Settled::Waiting) => Err(stories::in_game().to_string()),
        Err(error) => Err(not_back(&error)),
    }
}

pub(super) fn story_in(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    data: &Path,
    id: &str,
) -> Result<PathBuf, String> {
    let root = save_import::stories_root(&p.repo);
    job.lock().unwrap().log.push(format!(
        "Putting the story {id} in {} for this session; your own story waits in {}.",
        data.display(),
        root.display()
    ));
    stories::begin(
        &root,
        &workspace(),
        &store(&p.repo),
        data,
        id,
        &port_meta(p, "play", false),
    )
    .map_err(|error| {
        let reason = save_fs::plain(&error);
        msg!("The story could not be put in place: {reason}")
    })?;
    Ok(root)
}

pub(super) fn story_out(job: &Arc<Mutex<Job>>, root: &Path) {
    let say = |line: String| job.lock().unwrap().log.push(line);
    let started = Instant::now();
    loop {
        match stories::settle(root, &workspace()) {
            Ok(Settled::Waiting) if started.elapsed() < GAME_CLOSING => {
                std::thread::sleep(Duration::from_secs(1));
            }
            Ok(Settled::Waiting) => {
                say("The game is still open, so your own story goes back when it closes.".into());
                tell(story_waits());
                watch_story(root.to_path_buf());
                return;
            }
            Ok(_) => {
                say("The story's progress is kept and your own story is back in place.".into());
                return;
            }
            Err(error) => {
                let note = not_back(&error);
                say(note.clone());
                tell(note);
                return;
            }
        }
    }
}

fn watch_story(root: PathBuf) {
    if !WATCHING
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(root.clone())
    {
        return;
    }
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(STORY_WATCH);
            match stories::settle(&root, &workspace()) {
                Ok(Settled::Waiting) => continue,
                Ok(Settled::Finished) => tell(story_back()),
                Ok(Settled::Clear) => {}
                Err(error) => tell(not_back(&error)),
            }
            break;
        }
        WATCHING
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&root);
    });
}

pub(super) fn back_up_now(p: &Project) -> Result<Value, String> {
    save_import::no_story_open(&p.repo)?;
    let project = project_data(&p.repo);
    let source = Source::of(&saves::resolve_story(&project, false).data);
    let taken = store(&p.repo)
        .take(&source, &port_meta(p, "manual", true))
        .map_err(|error| {
            let reason = save_fs::plain(&error);
            msg!("Your story could not be copied: {reason}")
        })?;
    Ok(json!({ "id": taken.id, "made": taken.made }))
}

pub(super) fn copy_modded(p: &Project, data: &Path) -> std::io::Result<Option<String>> {
    let source = Source {
        story: "modded".into(),
        ..Source::of(data)
    };
    let taken = store(&p.repo).take(&source, &port_meta(p, "modded", true))?;
    Ok(taken.id.filter(|_| taken.made))
}

pub(super) fn copy_now(p: &Project) -> Result<Value, String> {
    save_import::no_story_open(&p.repo)?;
    let project = project_data(&p.repo);
    let source = Source::of(&saves::resolve_story(&project, false).data);
    let taken = store(&p.repo)
        .take(&source, &port_meta(p, "play", false))
        .map_err(|error| {
            let reason = save_fs::plain(&error);
            msg!("Your story could not be copied: {reason}")
        })?;
    Ok(json!({ "id": taken.id, "made": taken.made }))
}

#[derive(Serialize)]
pub(crate) struct StoryProblem {
    at: Option<u64>,
    reason: Option<String>,
    code: String,
    text: String,
}

#[derive(Serialize)]
pub(crate) struct StoryStatus {
    copying: bool,
    has_story: bool,
    last_copy: Option<u64>,
    failed: Option<StoryProblem>,
    over_budget: Option<u64>,
}

fn copy_first(p: &Project) {
    if save_import::no_story_open(&p.repo).is_err() {
        return;
    }
    let fresh = FIRST_COPY
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(p.repo.clone());
    if !fresh {
        return;
    }
    let p = p.clone();
    std::thread::spawn(move || {
        let keeper = store(&p.repo);
        if keeper.status().last_copy.is_some() {
            return;
        }
        let data = saves::resolve_story(&project_data(&p.repo), false).data;
        let meta = port_meta(&p, "first", false);
        if let Err(error) = take_twice(&keeper, &Source::of(&data), &meta, CHANGE_RETRY) {
            let reason = save_fs::plain(&error);
            tell(msg!("Your story could not be copied: {reason}"));
        }
    });
}

fn copy_left_behind(p: &Project) {
    let project = project_data(&p.repo);
    if !project.is_dir() || save_import::no_story_open(&p.repo).is_err() {
        return;
    }
    let keeper = store(&p.repo);
    let Some(last) = keeper.status().last_copy else {
        return;
    };
    let source = Source::of(&saves::resolve_story(&project, false).data);
    let newest = reading(&source)
        .into_iter()
        .filter_map(|(_, _, at)| at?.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|at| at.as_secs())
        .max();
    if newest.is_none_or(|newest| newest <= last) {
        return;
    }
    let meta = Meta {
        moment: Some("after"),
        ..port_meta(p, "play", false)
    };
    if let Err(error) = take_twice(&keeper, &source, &meta, CHANGE_RETRY) {
        let reason = save_fs::plain(&error);
        tell(msg!("Your story could not be copied: {reason}"));
    }
}

pub(super) fn story_status(p: &Project) -> StoryStatus {
    let keeper = store(&p.repo);
    let status = keeper.status();
    let has_story = saves::save_folder(&project_data(&p.repo)).is_some();
    if has_story && status.ok && status.last_copy.is_none() {
        copy_first(p);
    }
    StoryStatus {
        copying: save_store::copying(&keeper.root),
        has_story,
        last_copy: status.last_copy,
        failed: (!status.ok).then(|| StoryProblem {
            at: status.at,
            reason: status.reason.clone(),
            code: status.code.clone().unwrap_or_default(),
            text: crate::i18n::localize(status.problem.as_deref().unwrap_or_default()),
        }),
        over_budget: status.over_budget,
    }
}

impl App {
    pub(crate) fn recover_saves(&self) {
        let report = save_ops::recover(&save_ops::Places {
            workspace: workspace(),
            homes: self.story_homes(),
        });
        if report.repaired() {
            tell(msg_str!("DVR finished a change to your story that was interrupted.").into());
        }
        for note in report.healed {
            tell(note);
        }
        for root in stories::roots(&workspace().join("stories")) {
            match stories::settle(&root, &workspace()) {
                Ok(Settled::Finished) => tell(story_back()),
                Ok(Settled::Waiting) => {
                    tell(story_waits());
                    watch_story(root);
                }
                Ok(Settled::Clear) => {}
                Err(error) => tell(not_back(&error)),
            }
        }
    }

    pub(crate) fn copy_left_behind(&self) {
        let projects = self.all_projects();
        std::thread::spawn(move || projects.iter().for_each(copy_left_behind));
    }

    fn story_homes(&self) -> Vec<PathBuf> {
        let mut homes: Vec<PathBuf> = std::fs::read_dir(workspace().join("data"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.path())
            .collect();
        homes.extend(shared_saves().filter(|dir| dir.is_dir()));
        for (key, exe) in &self.saved.found_programs {
            let Some(dir) = Path::new(exe).parent() else {
                continue;
            };
            let own = self
                .saved
                .found_elsewhere
                .iter()
                .find(|spot| &spot.program == exe && project_key(&spot.repo) == *key)
                .and_then(|spot| spot.data.as_ref())
                .map(PathBuf::from)
                .filter(|data| data.is_dir());
            homes.push(own.unwrap_or_else(|| super::found_data_dir(dir)));
        }
        homes.extend(super::FOUND_DATA.lock().unwrap().values().cloned());
        homes.retain(|home| home.is_dir());
        homes.sort();
        homes.dedup();
        homes
    }
}
