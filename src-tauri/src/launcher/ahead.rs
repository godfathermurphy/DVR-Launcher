use super::*;
use crate::start_warm::{self, Pace, Port, Stop};
use std::time::Duration;
use tauri::Manager;

const EVERY: Duration = Duration::from_secs(3);
const AGAIN: Duration = Duration::from_secs(15 * 60);
const LONGEST: Duration = Duration::from_secs(5 * 60);
const LOOKS_FOR_AN_ANSWER: u8 = 20;

static UPDATED: Mutex<Vec<(String, u8)>> = Mutex::new(Vec::new());

fn updated_now() -> std::sync::MutexGuard<'static, Vec<(String, u8)>> {
    UPDATED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn port_of(exe: &Path, cache: PathBuf, game_dir: &Path) -> Port {
    let program = crate::arabic::core_name(exe)
        .filter(|core| crate::arabic::game_translated(game_dir) && core.is_file())
        .unwrap_or_else(|| exe.to_path_buf());
    let beside = exe.parent().map(|dir| dir.join("shader-replace"));
    Port {
        program,
        replaced: [Some(cache.join("dvr-shader-replace")), beside]
            .into_iter()
            .flatten()
            .filter(|folder| folder.is_dir())
            .collect(),
        cache,
    }
}

fn shown(program: &Path) -> String {
    program
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn give_room(say: &dyn Fn(String)) {
    if cfg!(test) {
        return;
    }
    let Some((total, free)) = crate::platform::physical_memory() else {
        return;
    };
    let logical = std::thread::available_parallelism().map_or(4, |n| n.get());
    if free >= start_warm::room_for_workers(total, logical) {
        return;
    }
    let programs = crate::platform::trim_quiet_programs();
    let after = crate::platform::physical_memory().map_or(free, |(_, free)| free);
    say(format!(
        "Memory for preparing shaders: {} MB were free, and the port makes one more shader at once for every 1.5 GB. {programs} programs handed back {} MB; programs with sound, voice chat, streaming, music or controllers were left alone.",
        free >> 20,
        after.saturating_sub(free) >> 20
    ));
}

pub(super) fn at_play(job: &Arc<Mutex<Job>>, p: &Project, l: &Launch, exe: &Path) {
    let stop = start_warm::play_turn();
    if l.read_ahead && !native_play::is_wanted(exe, l) {
        let port = port_of(exe, run_cache(&p.repo, &l.game_dir), &l.game_dir);
        get_ready(job, port, stop);
    }
}

fn get_ready(job: &Arc<Mutex<Job>>, port: Port, stop: Stop) {
    let (job, generation) = (job.clone(), job.lock().unwrap().generation);
    std::thread::spawn(move || {
        let program = shown(&port.program);
        let ahead = start_warm::open(port, &stop);
        let same = |j: &Job| j.running && j.generation == generation;
        let say = |line: String| {
            let mut j = job.lock().unwrap();
            if same(&j) {
                say_own(&mut j, line);
            }
        };
        let on = || {
            let j = job.lock().unwrap();
            same(&j) && !j.stopped && !j.hold.reading().ready
        };
        if let Some(line) = start_warm::said(&ahead.read(Pace::Play, &on), &program) {
            say(line);
        }
    });
}

pub(super) fn at_warm(job: &Arc<Mutex<Job>>, l: &Launch) {
    if l.fast_shaders {
        give_room(&|line| say_own(&mut job.lock().unwrap(), line));
    }
}

pub(super) fn updated(p: &Project, updating: bool) {
    if updating {
        let mut waiting = updated_now();
        waiting.retain(|(repo, _)| *repo != p.repo);
        waiting.push((p.repo.clone(), LOOKS_FOR_AN_ANSWER));
    }
}

fn prepares_without_a_window(exe: &Path) -> bool {
    crate::launch_profile::for_program(exe).is_some_and(|profile| {
        profile.makes_shaders_first(exe).is_some()
            || !(profile.id == "larp" && preloads_pipelines(exe))
    })
}

fn to_prepare(
    native_ready: Option<bool>,
    stable_ready: impl FnOnce() -> Option<bool>,
    without_a_window: impl FnOnce() -> bool,
) -> Option<bool> {
    match native_ready {
        Some(ready) => Some(!ready),
        None => stable_ready().map(|ready| !ready && without_a_window()),
    }
}

#[derive(Default)]
struct Turns {
    last: Option<(Port, Instant)>,
    seen: Option<Port>,
    selected: Option<String>,
}

impl Turns {
    fn again(&self, focused: bool, now: Instant) -> bool {
        focused
            && self
                .last
                .as_ref()
                .is_some_and(|(_, at)| now.saturating_duration_since(*at) >= AGAIN)
    }

    fn worth_a_look(&mut self, selected: Option<&str>, focused: bool, now: Instant) -> bool {
        let same = self.selected.as_deref() == selected;
        self.selected = selected.map(str::to_owned);
        let settled = self
            .last
            .as_ref()
            .is_some_and(|(port, _)| self.seen.as_ref() == Some(port));
        !same || !settled || self.again(focused, now)
    }

    fn due(&mut self, port: &Port, focused: bool, now: Instant) -> bool {
        let steady = self.seen.as_ref() == Some(port);
        self.seen = Some(port.clone());
        let due = match &self.last {
            None => true,
            Some((last, _)) if last == port => self.again(focused, now),
            Some(_) => steady,
        };
        if due {
            self.last = Some((port.clone(), now));
        }
        due
    }
}

impl App {
    fn at_work(&self) -> bool {
        self.job_running().0 || self.bulk.as_ref().is_some_and(bulk::Bulk::running)
    }

    fn likely_next(&self) -> Option<Project> {
        let installed = |p: &Project| self.installed_on_disk(p);
        if let Some(p) = self
            .saved
            .selected
            .as_deref()
            .and_then(|repo| self.project(repo).ok())
            .filter(installed)
        {
            return Some(p);
        }
        let mut ports: Vec<Project> = self.all_projects().into_iter().filter(installed).collect();
        let ran: Vec<(String, Option<u64>)> = ports
            .iter()
            .map(|p| (p.repo.clone(), autoplay::last_run(&p.repo)))
            .collect();
        let repo = autoplay::choose(&ran)?;
        ports.retain(|p| p.repo == repo);
        ports.pop()
    }

    fn quiet_ahead(&self, turns: &mut Turns, focused: bool) -> Option<(Port, Stop)> {
        if self.saved.read_ahead_off || self.at_work() || !self.files_ok() {
            return None;
        }
        let now = Instant::now();
        if !turns.worth_a_look(self.saved.selected.as_deref(), focused, now) {
            return None;
        }
        let p = self.likely_next()?;
        if self.offline_port(&p.repo).is_some() {
            return None;
        }
        let game_dir = PathBuf::from(self.saved.game_dir.trim());
        let (exe, _) = crate::platform::program_for(&runnable(project_exe(&p).ok()?).ok()?);
        let port = port_of(&exe, run_cache(&p.repo, &game_dir), &game_dir);
        turns
            .due(&port, focused, now)
            .then(|| (port, start_warm::quiet_turn()))
    }

    fn prepare_updated(&mut self) {
        let mut waiting = updated_now();
        if !self.saved.prepare_after_update {
            waiting.clear();
            return;
        }
        if waiting.is_empty() || self.at_work() || !self.files_ok() {
            return;
        }
        let (repo, looks) = waiting.remove(0);
        let Ok(p) = self.project(&repo) else {
            return;
        };
        let game_dir = PathBuf::from(self.saved.game_dir.trim());
        let ctx = self.ctx.clone();
        let native_ready = self.engine_of(&p).and_then(|engine| engine.ready_to_play());
        let prepare = to_prepare(
            native_ready,
            || shaders_ready(&p, &game_dir, &ctx),
            || project_exe(&p).is_ok_and(|exe| prepares_without_a_window(&exe)),
        );
        match prepare {
            Some(true) => {
                drop(waiting);
                self.start(&ctx, p, Kind::Warm);
            }
            None if looks > 0 => waiting.push((repo, looks - 1)),
            _ => {}
        }
    }
}

pub(crate) fn watch(handle: tauri::AppHandle) {
    std::thread::spawn(move || {
        let mut turns = Turns::default();
        loop {
            std::thread::sleep(EVERY);
            let state = handle.state::<crate::Shared>();
            state.app().prepare_updated();
            let window = handle.get_webview_window("main");
            let seen = |look: fn(&tauri::WebviewWindow) -> tauri::Result<bool>| {
                window
                    .as_ref()
                    .is_some_and(|window| look(window).unwrap_or(false))
            };
            if !seen(tauri::WebviewWindow::is_visible) {
                continue;
            }
            let focused = seen(tauri::WebviewWindow::is_focused);
            let next = state.app().quiet_ahead(&mut turns, focused);
            if let Some((port, stop)) = next {
                let began = Instant::now();
                start_warm::open(port, &stop).read(Pace::Quiet, &|| began.elapsed() < LONGEST);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(name: &str) -> Port {
        Port {
            program: PathBuf::from(name),
            cache: PathBuf::from("cache"),
            replaced: Vec::new(),
        }
    }

    #[test]
    fn a_port_is_read_once_and_again_only_after_a_while() {
        let mut turns = Turns::default();
        let start = Instant::now();
        let (vodka, mandy) = (port("vodka.exe"), port("leonida.exe"));
        assert!(turns.due(&vodka, false, start), "the launcher just opened");
        assert!(!turns.due(&vodka, true, start + EVERY));
        assert!(
            !turns.due(&mandy, true, start + EVERY * 2),
            "only looked at"
        );
        assert!(turns.due(&mandy, true, start + EVERY * 3), "stayed on it");
        assert!(!turns.due(&mandy, true, start + EVERY * 4));
        let later = start + EVERY * 3 + AGAIN;
        assert!(!turns.due(&mandy, false, later), "nobody is at the window");
        assert!(turns.due(&mandy, true, later));
    }

    #[test]
    fn the_ports_are_looked_up_only_when_something_changed() {
        let mut turns = Turns::default();
        let start = Instant::now();
        let vodka = port("vodka.exe");
        assert!(turns.worth_a_look(Some("a/vodka"), true, start));
        assert!(turns.due(&vodka, true, start));
        assert!(!turns.worth_a_look(Some("a/vodka"), true, start + EVERY));
        assert!(turns.worth_a_look(Some("a/mandy"), true, start + EVERY));
        assert!(!turns.due(&port("leonida.exe"), true, start + EVERY));
        assert!(
            turns.worth_a_look(Some("a/mandy"), true, start + EVERY * 2),
            "until it is settled"
        );
        assert!(turns.due(&port("leonida.exe"), true, start + EVERY * 2));
        assert!(!turns.worth_a_look(Some("a/mandy"), false, start + AGAIN * 2));
        assert!(turns.worth_a_look(Some("a/mandy"), true, start + AGAIN * 2));
    }

    #[test]
    fn after_an_update_the_engine_that_plays_is_the_one_that_is_prepared() {
        let never = || -> Option<bool> { panic!("the stable engine does not play") };
        assert_eq!(to_prepare(Some(false), never, || false), Some(true));
        assert_eq!(to_prepare(Some(true), never, || true), Some(false));
        assert_eq!(to_prepare(None, || Some(false), || true), Some(true));
        assert_eq!(to_prepare(None, || Some(false), || false), Some(false));
        assert_eq!(to_prepare(None, || Some(true), || true), Some(false));
        assert_eq!(to_prepare(None, || None, || true), None);
    }

    #[test]
    fn the_window_opening_ports_are_not_prepared_by_themselves() {
        assert!(prepares_without_a_window(Path::new("leonida.exe")));
        assert!(!prepares_without_a_window(Path::new("victory.exe")));
    }

    #[test]
    fn play_reads_the_ports_files_and_says_so() {
        let root = std::env::temp_dir().join(format!("dvr-at-play-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for file in [
            "cache/pipelines/blobs/1c/one",
            "cache/shaders/1c/two",
            "cache/dvr-shader-replace/three.dxil",
            "app/shader-replace/four.dxil",
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, [1u8; 3000]).unwrap();
        }
        let exe = root.join("app").join("dvr-ahead-test.exe");
        let port = port_of(&exe, root.join("cache"), &root.join("game"));
        assert_eq!((&port.program, port.replaced.len()), (&exe, 2));
        let job = Arc::new(Mutex::new(Job {
            running: true,
            ..Default::default()
        }));
        let lines = || job.lock().unwrap().log.join("\n");
        let l = test_launch(root.join("game"));
        at_play(&job, &listed_project("someone/ahead"), &l, &exe);
        get_ready(&job, port.clone(), Stop::default());
        let began = Instant::now();
        while lines().is_empty() && began.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(50));
        }
        let said = lines();
        assert!(
            said.starts_with("Read ahead into the PC's memory"),
            "{said}"
        );
        assert!(
            said.contains(": 4 of its shader files (0 MB) in "),
            "{said}"
        );
        assert_eq!(said.lines().count(), 1, "nothing with the switch off");
        job.lock().unwrap().running = false;
        get_ready(&job, port, Stop::default());
        std::thread::sleep(Duration::from_millis(400));
        assert_eq!(lines(), said, "a job that ended gets no line");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_update_waits_for_its_turn_only_when_the_player_asked() {
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        let p = listed_project("someone/speed-port");
        let waiting = || {
            let waits = updated_now();
            waits.iter().filter(|(repo, _)| *repo == p.repo).count()
        };
        updated(&p, false);
        assert_eq!(waiting(), 0, "a first install is not an update");
        updated(&p, true);
        updated(&p, true);
        assert_eq!(waiting(), 1);
        app.prepare_updated();
        assert_eq!(waiting(), 0, "off by default");
    }
}
