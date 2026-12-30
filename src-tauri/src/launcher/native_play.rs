use super::*;
use crate::native_engine::{self, Files, Kind as Engine, Room, Said, Wanted, MANDYS_GAME};

const LOOK: std::time::Duration = std::time::Duration::from_millis(500);
const LOG_END: usize = 40;
const CRASH_END: usize = 24;
const GIB: u64 = 1 << 30;
const LATER_BEGINS: std::time::Duration = std::time::Duration::from_secs(4);

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Run {
    engine: Engine,
    asked: bool,
    name: Option<String>,
    waits: bool,
    plays: bool,
    left: bool,
    unused: Option<String>,
    because: Option<String>,
    bare_code: Option<u32>,
    ended: Option<String>,
    no_room: bool,
}

impl Run {
    fn of(engine: Engine) -> Run {
        Run {
            engine,
            asked: false,
            name: None,
            waits: false,
            plays: false,
            left: false,
            unused: None,
            because: None,
            bare_code: None,
            ended: None,
            no_room: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct RunView {
    plays: bool,
    unused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Choice {
    pub(super) native: bool,
    pub(super) there: bool,
    missing: Vec<&'static str>,
    pub(super) ready: bool,
    made: bool,
    needs_gb: u64,
    free_gb: Option<u64>,
    drive: String,
}

pub(super) fn run_view(j: &Job) -> Option<RunView> {
    let run = j.native.as_ref()?;
    Some(RunView {
        plays: run.plays,
        unused: run.unused.as_deref().map(crate::i18n::localize),
    })
}

fn drive_of(dir: &Path) -> String {
    match dir.components().next() {
        Some(Component::Prefix(prefix)) => prefix
            .as_os_str()
            .to_string_lossy()
            .trim_start_matches(r"\\?\")
            .to_owned(),
        _ => dir.display().to_string(),
    }
}

fn free_near(dir: &Path) -> Option<u64> {
    dir.ancestors()
        .find(|dir| dir.is_dir())
        .and_then(crate::platform::free_bytes)
}

impl Choice {
    pub(super) fn ready_to_play(&self) -> Option<bool> {
        (self.native && self.there).then_some(self.ready)
    }
}

impl App {
    pub(super) fn engine_of(&self, p: &Project) -> Option<Choice> {
        let launch = self.saved.project_launch.get(&project_key(&p.repo));
        let switches = launch
            .and_then(|launch| launch.switches.as_deref())
            .unwrap_or(&self.saved.extra_env);
        choice(
            p,
            Path::new(self.saved.game_dir.trim()),
            launch.is_some_and(|launch| launch.native_engine),
            switches,
            self.card_driver().as_deref(),
        )
    }
}

fn choice(
    p: &Project,
    game_dir: &Path,
    chosen: bool,
    switches: &str,
    driver: Option<&str>,
) -> Option<Choice> {
    let exe = project_exe(p).ok()?;
    let files = native_engine::files(&exe);
    let native = native_engine::typed(&exe, switches).unwrap_or(chosen);
    let missing = match &files {
        Files::Whole(_) => Vec::new(),
        Files::Short(missing) => missing.clone(),
        Files::None if native && native_engine::of(&exe).is_some() => Vec::new(),
        Files::None => return None,
    };
    let cache = run_cache(&p.repo, game_dir);
    let rooms = native_engine::rooms(&exe, &cache);
    let room = short_of(&rooms, &free_near)
        .map(|(room, _)| room)
        .or_else(|| rooms.iter().max_by_key(|room| room.needed));
    let dir = room.map_or(cache.as_path(), |room| room.dir.as_path());
    Some(Choice {
        native,
        there: matches!(files, Files::Whole(_)),
        missing,
        ready: is_made(&exe, &cache, stamp(&exe, game_dir, driver).as_deref()),
        made: native_engine::has_been_made(&exe, &cache),
        needs_gb: room.map_or(0, |room| room.needed.div_ceil(GIB)),
        free_gb: free_near(dir).map(|free| free / GIB),
        drive: drive_of(dir),
    })
}

fn short_of<'a>(rooms: &'a [Room], free: &dyn Fn(&Path) -> Option<u64>) -> Option<(&'a Room, u64)> {
    rooms.iter().find_map(|room| {
        free(&room.dir)
            .filter(|free| *free < room.needed)
            .map(|free| (room, free))
    })
}

pub(super) fn is_wanted(exe: &Path, l: &Launch) -> bool {
    matches!(
        native_engine::wanted(exe, l.native, &l.extra),
        Wanted::Yes(_)
    )
}

pub(super) fn has_a_game_of_its_own(exe: &Path) -> bool {
    native_engine::of(exe).is_some_and(|engine| engine.kind == Engine::Mandy)
        && matches!(native_engine::files(exe), Files::Whole(_))
}

pub(super) fn settle(command: &mut Command, l: &Launch, exe: &Path, cache: &Path, data: &Path) {
    native_engine::settle(command, exe, l.native, &l.extra, cache);
    let tequila = native_engine::of(exe).is_some_and(|engine| engine.kind == Engine::Tequila);
    if tequila && native_engine::asked(command) {
        let config = crate::port_settings::own(exe).map(|own| own.path);
        let settings =
            std::fs::read_to_string(data.join(crate::larp_settings::FILE)).unwrap_or_default();
        crate::tequila_native::tell(
            command,
            config.as_deref(),
            &settings,
            &l.extra,
            l.gpu_vendor == Some("amd"),
        );
    }
}

pub(super) fn stamp(exe: &Path, game_dir: &Path, driver: Option<&str>) -> Option<String> {
    Some(format!("{} {}", prepared_stamp(exe, game_dir)?, driver?))
}

pub(super) fn is_made(exe: &Path, cache: &Path, stamp: Option<&str>) -> bool {
    native_engine::is_ready(exe, cache)
        && stamp.is_some_and(|stamp| {
            std::fs::read_to_string(cache.join(native_engine::PREPARED_MARK))
                .is_ok_and(|have| have.trim() == stamp)
        })
}

pub(super) fn check(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
    exe: &Path,
    cache: &Path,
) -> Result<(), String> {
    check_with(job, p, l, exe, cache, &free_near)
}

fn check_with(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
    exe: &Path,
    cache: &Path,
    free: &dyn Fn(&Path) -> Option<u64>,
) -> Result<(), String> {
    let Some(engine) = native_engine::of(exe) else {
        return Ok(());
    };
    let mut run = Run {
        name: (!p.custom).then(|| p.name.clone()),
        ..Run::of(engine.kind)
    };
    let folder = match native_engine::wanted(exe, l.native, &l.extra) {
        Wanted::No => return Ok(()),
        Wanted::Yes(folder) => folder,
        Wanted::Missing(files) => {
            let why = msg!(
                "Files of the native engine are missing from this port: {files}",
                files = files.join(", ")
            );
            let mut j = job.lock().unwrap();
            say_own(&mut j, unused_line(&why));
            run.unused = Some(why);
            j.native = Some(run);
            return Ok(());
        }
    };
    let placed = native_engine::place_recipes(exe, &folder);
    let mut j = job.lock().unwrap();
    if let Err(error) = placed {
        say_own(
            &mut j,
            format!("The port's list of known pipelines could not be put beside its native engine ({error}), so more of them are made while playing."),
        );
    }
    run.asked = true;
    let rooms = native_engine::rooms(exe, cache);
    if let Some((room, free)) = short_of(&rooms, free) {
        run.no_room = true;
        j.native = Some(run);
        return Err(msg!(
            "The native engine first makes its files on drive {drive}: that takes {needed} GB of free space, and {free} GB are free. Free some space there, or go back to the stable engine.",
            drive = drive_of(&room.dir),
            needed = room.needed.div_ceil(GIB),
            free = free / GIB
        ));
    }
    say_own(
        &mut j,
        format!(
            "The native engine of this port was chosen: {}. If it cannot run, the port starts its stable engine by itself and says why.",
            folder.display()
        ),
    );
    j.native = Some(run);
    Ok(())
}

fn unused_line(why: &str) -> String {
    format!("The native engine is not used this time: {why}. The stable engine plays instead.")
}

pub(super) fn why_unused(job: &Arc<Mutex<Job>>) -> Option<String> {
    let j = job.lock().unwrap();
    j.native.as_ref().filter(|run| run.asked)?.unused.clone()
}

fn heap(job: &Arc<Mutex<Job>>, ctx: &Ctx, l: &Launch, exe: &Path) {
    let game = has_a_game_of_its_own(exe);
    if !cfg!(windows) || !game || !has_nvidia(l) || !crate::nv_heap::driver_present() {
        return;
    }
    say_own(
        &mut job.lock().unwrap(),
        format!("The native engine's game is a program of its own, {MANDYS_GAME}, and NVIDIA's driver may have no shader heap entry for it yet. Without it the game can lose the graphics device (0x887A0005), so DVR checks the setting before the first native start; Windows asks for administrator rights only if the driver does not have it yet."),
    );
    stage(job, ctx, msg_str!("Setting the NVIDIA shader heap"));
    let want =
        crate::nv_heap::Want::Size(crate::launch_profile::Profile::shader_heap_mb(l.vram_gb));
    let set = heap_through_dvr(job, ctx, &[MANDYS_GAME.to_owned()], want, HeapAsk::Play);
    if let Err(error) = set {
        job.lock().unwrap().log.push(format!(
            "The NVIDIA shader heap was not set for {MANDYS_GAME} ({error}). The game starts anyway; if it closes with 0x887A0005, press Set beside NVIDIA shader heap in the port's Graphics tab."
        ));
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Made {
    Whole,
    Partly(String),
    Not(String),
}

fn make(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    l: &Launch,
    exe: &Path,
    cache: &Path,
    mut command: Command,
) -> Result<Made, String> {
    let mark = cache.join(native_engine::PREPARED_MARK);
    let _ = std::fs::create_dir_all(cache);
    heap(job, ctx, l, exe);
    stage(
        job,
        ctx,
        msg_str!("Preparing the game's shaders for the native engine (the first time takes 20 minutes or more)"),
    );
    job.lock().unwrap().log.push(
        "The native engine makes its own shaders and pipelines before the game, once for each version of it and each graphics driver. Its progress is here; Stop keeps what is made and the next start goes on from there."
            .to_owned(),
    );
    let _awake = crate::platform::keep_awake();
    let began = Instant::now();
    job.lock().unwrap().stoppable = true;
    let result = run_with(job, ctx, &mut command, |pid| {
        crate::platform::boost_program(pid);
        job.lock().unwrap().pid = Some(pid);
    });
    shader_prep_took(job, began);
    let stopped = {
        let mut j = job.lock().unwrap();
        j.stoppable = false;
        j.pid = None;
        j.progress.reset();
        j.stopped
    };
    if stopped {
        return Err("stopped".into());
    }
    let made = match (result, why_unused(job)) {
        (_, Some(why)) => Made::Not(why),
        (Ok(()), None) => Made::Whole,
        (Err(error), None) => Made::Partly(error),
    };
    match (&made, stamp(exe, &l.game_dir, l.driver.as_deref())) {
        (Made::Whole, Some(stamp)) => {
            let _ = std::fs::write(&mark, stamp);
        }
        _ => {
            let _ = std::fs::remove_file(&mark);
        }
    }
    if made == Made::Whole {
        job.lock().unwrap().log.push(format!(
            "The native engine's shaders and pipelines are ready, after {} min.",
            began.elapsed().as_secs().div_ceil(60)
        ));
    }
    Ok(made)
}

pub(super) fn warm(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    l: &Launch,
    exe: &Path,
    cache: &Path,
    play: &Command,
) -> Result<(), String> {
    let Some(command) = native_engine::preparation(play, exe, &l.game_dir.join(EXE_NAME)) else {
        return Err(msg!(
            "This version of the port prepares its native engine only when the game starts: press Play."
        ));
    };
    match make(job, ctx, l, exe, cache, command)? {
        Made::Whole => Ok(()),
        Made::Partly(why) | Made::Not(why) => Err(why),
    }
}

pub(super) fn prepare(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    l: &Launch,
    exe: &Path,
    cache: &Path,
    play: &mut Command,
) -> Result<bool, String> {
    if !native_engine::asked(play) {
        return Ok(false);
    }
    let _ = std::fs::remove_dir_all(native_engine::embed_dir(cache));
    let stamp = stamp(exe, &l.game_dir, l.driver.as_deref());
    if is_made(exe, cache, stamp.as_deref()) {
        return Ok(true);
    }
    let Some(command) = native_engine::preparation(play, exe, &l.game_dir.join(EXE_NAME)) else {
        return Ok(true);
    };
    match make(job, ctx, l, exe, cache, command)? {
        Made::Whole => {}
        Made::Partly(why) => job.lock().unwrap().log.push(format!(
            "The native engine's shaders are not all made ({why}); it goes on with them when the game starts."
        )),
        Made::Not(_) => {
            native_engine::leave(play);
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn holds_the_clock(j: &mut Job) -> bool {
    let waits = j
        .native
        .as_mut()
        .filter(|run| run.unused.is_none())
        .map(|run| run.waits = true)
        .is_some();
    if waits {
        if let Some(session) = &j.session {
            session.hold();
        }
    }
    waits
}

fn starts_the_clock(j: &mut Job) {
    let Some(run) = j.native.as_mut().filter(|run| run.waits) else {
        return;
    };
    run.waits = false;
    let name = run.name.clone();
    j.in_game_prep = false;
    j.progress.reset();
    if let Some(session) = &j.session {
        session.begins();
    }
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    j.playing_since = Some(since);
    crate::discord::playing(name.as_deref(), since);
}

fn begins(j: &mut Job) {
    if let Some(run) = j.native.as_mut().filter(|run| !has_gone_back(run)) {
        run.plays = true;
        starts_the_clock(j);
    }
}

pub(super) fn heard(j: &mut Job, line: &str) {
    let playing = j.session.is_some();
    let Some(engine) = j.native.as_ref().map(|run| run.engine) else {
        return;
    };
    let Some(said) = native_engine::said(engine, line) else {
        return;
    };
    match said {
        Said::Prepares if playing => j.in_game_prep = true,
        Said::Begins if playing => begins(j),
        Said::Unused(why) => unused(j, why),
        Said::NotPrepared(why) if !playing => unused(j, why),
        Said::LeftForStable => {
            if let Some(run) = j.native.as_mut() {
                (run.plays, run.left) = (false, true);
            }
            starts_the_clock(j);
        }
        Said::Because(why) => {
            if let Some(run) = j.native.as_mut() {
                if let Some(code) = run.bare_code.take() {
                    run.ended = Some(native_engine::crash_words(Some(code), Some(&why)));
                }
                run.because = Some(why);
            }
        }
        Said::Ended { code, why } => {
            if let Some(run) = j.native.as_mut().filter(|run| !run.left) {
                let why = why.or_else(|| run.because.clone());
                run.bare_code = code.filter(|_| why.is_none());
                run.ended = Some(native_engine::crash_words(code, why.as_deref()));
            }
        }
        _ => {}
    }
}

fn unused(j: &mut Job, why: String) {
    say_own(j, unused_line(&why));
    if let Some(run) = j.native.as_mut() {
        run.plays = false;
        run.unused = Some(why);
    }
    starts_the_clock(j);
}

fn has_gone_back(run: &Run) -> bool {
    run.left || run.unused.is_some()
}

pub(super) fn follow(job: &Arc<Mutex<Job>>, root: u32, cache: &Path) {
    if job
        .lock()
        .unwrap()
        .native
        .as_ref()
        .is_none_or(has_gone_back)
    {
        return;
    }
    let (job, embed) = (job.clone(), native_engine::embed_dir(cache));
    let to = |job: &Arc<Mutex<Job>>, from: u32, pid: u32, line: String| -> bool {
        let again = {
            let mut j = job.lock().unwrap();
            if j.stopped || j.pid != Some(from) {
                return false;
            }
            j.pid = Some(pid);
            j.log.push(line);
            j.again.clone()
        };
        if let Some(again) = again {
            again(pid);
        }
        true
    };
    std::thread::spawn(move || {
        let mut now = root;
        loop {
            std::thread::sleep(LOOK);
            let back = {
                let mut j = job.lock().unwrap();
                if j.stopped || j.pid != Some(now) {
                    return;
                }
                let Some(run) = j.native.as_ref() else {
                    return;
                };
                let (back, waits) = (has_gone_back(run), run.waits);
                if let Some(percent) = native_engine::waiting(&embed).filter(|_| waits) {
                    j.progress
                        .observe(&format!("@progress pipelines {percent} 100 0"));
                }
                back
            };
            if back {
                if now != root {
                    let line =
                        format!("The stable engine plays as process {root}. DVR follows it.");
                    to(&job, now, root, line);
                }
                return;
            }
            let shown = |pid: u32| pid != now && fullscreen::game_window(pid).is_some();
            let Some(game) = crate::platform::native_game_of(root, &shown) else {
                continue;
            };
            let line = format!("The native engine's game runs as process {game}. DVR follows it.");
            if !to(&job, now, game, line) {
                return;
            }
            begins(&mut job.lock().unwrap());
            now = game;
        }
    });
}

pub(super) fn ends(job: &Arc<Mutex<Job>>, exe: &Path, cache: &Path) {
    if job.lock().unwrap().native.is_none() {
        return;
    }
    let _ = std::fs::remove_dir_all(native_engine::embed_dir(cache));
    let exe = exe.to_path_buf();
    std::thread::spawn(move || native_engine::stop_what_goes_on_behind(&exe, LATER_BEGINS));
}

pub(super) fn plays(job: &Arc<Mutex<Job>>) -> bool {
    job.lock()
        .unwrap()
        .native
        .as_ref()
        .is_some_and(|run| run.plays)
}

pub(super) fn tell_the_end(job: &Arc<Mutex<Job>>, cache: &Path, data: &Path) {
    let mut j = job.lock().unwrap();
    let ended = j
        .native
        .as_ref()
        .and_then(|run| run.ended.clone())
        .unwrap_or_else(|| "without a reason".to_owned());
    say_own(
        &mut j,
        format!("The native engine's game ended badly: {ended}. DVR's repairs are made for the stable engine, so none of them is applied for this. The stable engine is one click away in the port's settings."),
    );
    let mandy = j
        .native
        .as_ref()
        .is_some_and(|run| run.engine == Engine::Mandy);
    let (crash, log) = if mandy {
        let since = j.playing_since.unwrap_or(0);
        (
            native_engine::last_crash(data, since, CRASH_END),
            native_engine::last_words(cache, LOG_END),
        )
    } else {
        (Vec::new(), Vec::new())
    };
    for (title, lines) in [
        ("From the native engine's crash log:", crash),
        ("The end of the native engine's log:", log),
    ] {
        if !lines.is_empty() {
            say_own(&mut j, title.to_owned());
            for line in lines {
                say_own(&mut j, format!("  {line}"));
            }
        }
    }
}

pub(super) fn problem(j: &Job, error: &str, during: &'static str) -> Option<Problem> {
    let run = j.native.as_ref()?;
    let (group, detail) = if run.no_room {
        ("native_room", error.to_owned())
    } else if run.plays || run.ended.is_some() {
        let ended = run.ended.clone().filter(|ended| !ended.is_empty());
        ("native_engine", ended.unwrap_or_else(|| error.to_owned()))
    } else {
        let why = run
            .unused
            .clone()
            .filter(|_| run.asked && during == "warm")?;
        ("native_engine", why)
    };
    Some(Problem {
        group,
        fix: None,
        during,
        detail: Some(detail),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> Job {
        playing_with(Engine::Mandy)
    }

    fn playing_with(engine: Engine) -> Job {
        let mut j = Job {
            running: true,
            stage: "Playing".into(),
            native: Some(Run {
                asked: true,
                name: Some("A port".into()),
                ..Run::of(engine)
            }),
            session: Some(crate::play_stats::History::default().start("a/b".into())),
            ..Job::default()
        };
        assert!(holds_the_clock(&mut j));
        j
    }

    #[test]
    fn play_counts_from_the_native_engines_own_begin() {
        let mut j = playing();
        for line in [
            "native engine  asked for (LEONIDA_NATIVE=1)",
            "native: NVIDIA GeForce RTX 5050, programs for nvidia-32+half+blackwell",
            "native: the game's shaders are made ready for this card, once: this takes minutes",
        ] {
            heard(&mut j, line);
        }
        assert_eq!(view::prep_of(&j), Some("game"));
        j.progress.observe("@progress pipelines 100 9000 1000");
        assert_eq!(j.progress.view().unwrap().done, 100);
        assert_eq!(j.playing_since, None);
        heard(&mut j, "native: the game begins");
        assert!(j.playing_since.is_some());
        assert_eq!((j.progress.view(), view::prep_of(&j)), (None, None));
        assert_eq!(
            run_view(&j),
            Some(RunView {
                plays: true,
                unused: None
            })
        );
        assert_eq!(
            problem(&j, "it ended with 1", "play").unwrap().group,
            "native_engine"
        );
        heard(
            &mut j,
            "native: the game ended with exit code: 0xc0000005: a crash at nvwgf2umx.dll+0x12ab",
        );
        assert_eq!(
            problem(&j, "it ended with 1", "play"),
            Some(Problem {
                group: "native_engine",
                fix: None,
                during: "play",
                detail: Some("0xC0000005: a crash at nvwgf2umx.dll+0x12ab".into()),
            })
        );
    }

    #[test]
    fn the_player_hears_why_the_stable_engine_plays() {
        let mut j = playing();
        heard(&mut j, "native engine  asked for (LEONIDA_NATIVE=1)");
        heard(&mut j, "native engine  not used: Card 1 lacks mesh shaders. The usual engine starts (LEONIDA_NATIVE)");
        assert!(j.playing_since.is_some(), "the stable engine plays now");
        assert_eq!(
            run_view(&j),
            Some(RunView {
                plays: false,
                unused: Some("Card 1 lacks mesh shaders".into())
            })
        );
        assert!(j
            .log
            .iter()
            .any(|line| line.contains("Card 1 lacks mesh shaders")));
        assert!(
            problem(&j, "it ended with 1", "play").is_none(),
            "a crash of the stable engine is the stable engine's"
        );
        heard(&mut j, "native: the game begins");
        assert!(!j.native.as_ref().unwrap().plays);
    }

    #[test]
    fn the_engine_is_chosen_for_one_port_and_stays_until_it_is_taken_back() {
        let (repo, other) = ("dvr-test-engine/one", "dvr-test-engine/two");
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        *app.projects.lock().unwrap() = Some(Ok([repo, other]
            .iter()
            .map(|repo| listed_project(repo))
            .collect()));
        let set = |app: &mut App, native: bool| {
            app.act(Action::SetProjectEngine {
                repo: repo.to_owned(),
                native,
            })
            .unwrap();
        };
        let chosen = |app: &App, repo: &str| {
            app.saved
                .project_launch
                .get(&project_key(repo))
                .is_some_and(|launch| launch.native_engine)
        };
        assert!(!chosen(&app, repo), "off until the player chooses it");
        set(&mut app, true);
        assert!(chosen(&app, repo) && !chosen(&app, other));
        let kept: Saved =
            serde_json::from_str(&serde_json::to_string(&app.saved).unwrap()).unwrap();
        assert!(kept.project_launch[&project_key(repo)].native_engine);
        app.act(Action::SetProjectSwitches {
            repo: repo.to_owned(),
            value: Some("LEONIDA_NATIVE=1\nLEONIDA_NATIVE_CORES=free".into()),
        })
        .unwrap();
        set(&mut app, false);
        assert!(!chosen(&app, repo));
        assert_eq!(app.effective_switches(repo), "LEONIDA_NATIVE_CORES=free");
        app.act(Action::SetProjectSwitches {
            repo: repo.to_owned(),
            value: None,
        })
        .unwrap();
        assert!(!app.saved.project_launch.contains_key(&project_key(repo)));
    }

    #[test]
    #[ignore]
    #[cfg(windows)]
    fn a_real_mandy_takes_its_folder_and_says_its_real_reason() {
        let app = PathBuf::from(std::env::var_os("DVR_MANDY_APP").unwrap());
        let exe = app.join("leonida.exe");
        let root = std::env::temp_dir().join(format!("dvr-native-real-{}", std::process::id()));
        let (game, cache, data) = (root.join("game"), root.join("cache"), root.join("data"));
        for dir in [&game, &cache, &data] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(game.join(EXE_NAME), b"MZ not the game").unwrap();
        let folder = match native_engine::wanted(&exe, true, "") {
            Wanted::Yes(folder) => folder,
            other => panic!("{other:?}"),
        };
        native_engine::place_recipes(&exe, &folder).unwrap();
        assert!(folder.join("pipeline-recipes.bin").is_file());
        let profile = crate::launch_profile::for_program(&exe).unwrap();
        let folders = crate::launch_profile::Folders {
            cache: &cache,
            data: &data,
            replacements: &[],
            kits: None,
            streamline: None,
            bindings: None,
            controls: None,
            mods: None,
        };
        let mut play = profile.command(
            &exe,
            &game.join(EXE_NAME),
            true,
            None,
            crate::launch_profile::Options::default(),
            &folders,
            "LEONIDA_ANY_BUILD=1",
            &[],
        );
        native_engine::settle(&mut play, &exe, true, "", &cache);
        let job = Arc::new(Mutex::new(Job {
            running: true,
            native: Some(Run {
                asked: true,
                ..Run::of(Engine::Mandy)
            }),
            ..Job::default()
        }));
        let mut l = test_launch(game);
        l.native = true;
        let ctx = Ctx::new(|| {});
        let native = prepare(&job, &ctx, &l, &exe, &cache, &mut play).unwrap();
        for line in &job.lock().unwrap().log {
            println!("{line}");
        }
        let why = why_unused(&job).unwrap();
        assert!(why.contains("another version of the game"), "{why}");
        assert!(!native && !native_engine::asked(&play));
        assert!(!cache.join(native_engine::PREPARED_MARK).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_tequila_that_plays_natively_is_read_from_its_own_words() {
        let mut j = playing_with(Engine::Tequila);
        for line in [
            "engine         native",
            "native         NVIDIA GeForce RTX 5050, driver 32.0.16.1656, LUID 0000000000012345, GPU_UPLOAD",
            "native         C:\\t\\native\\tequila.exe (its log: C:\\d\\logs\\tequila-native.log)",
        ] {
            heard(&mut j, line);
        }
        assert_eq!(j.playing_since, None);
        heard(&mut j, "2026-12-30T05:22:18.3Z  INFO tequila_pc::start: everything is in place; the game begins");
        assert!(j.playing_since.is_some() && j.native.as_ref().unwrap().plays);
        heard(&mut j, "2026-12-30T06:22:18.3Z ERROR tequila_pc::system::ending: the game ends here: a crash at nvwgf2umx.dll+0x12ab");
        heard(&mut j, "title exited with -1073741819");
        assert_eq!(
            problem(&j, "tequila.exe ended", "play")
                .unwrap()
                .detail
                .as_deref(),
            Some("0xC0000005: a crash at nvwgf2umx.dll+0x12ab")
        );
    }

    #[test]
    fn a_crash_reason_that_arrives_after_the_exit_code_is_still_told() {
        let mut j = playing_with(Engine::Tequila);
        for line in [
            "engine         native",
            "x INFO tequila_pc::start: everything is in place; the game begins",
            "title exited with -1073741819",
            "x ERROR tequila_pc::system::ending: the game ends here: a crash at x.dll+0x1",
        ] {
            heard(&mut j, line);
        }
        assert_eq!(
            problem(&j, "tequila.exe ended", "play")
                .unwrap()
                .detail
                .as_deref(),
            Some("0xC0000005: a crash at x.dll+0x1")
        );
    }

    #[test]
    fn a_tequila_that_ends_while_it_starts_plays_with_the_stable_engine() {
        let mut j = playing_with(Engine::Tequila);
        heard(
            &mut j,
            "x INFO tequila_pc::start: everything is in place; the game begins",
        );
        heard(&mut j, "engine         native: not used: the game ended while starting: exit code: 0xc0000005 (its log: C:\\l)");
        heard(&mut j, "engine         classic");
        let run = j.native.clone().unwrap();
        assert!(!run.plays && run.unused.unwrap().contains("0xc0000005"));
        heard(
            &mut j,
            "x INFO tequila_pc::start: everything is in place; the game begins",
        );
        assert!(!j.native.as_ref().unwrap().plays);
        assert!(problem(&j, "tequila.exe ended", "play").is_none());
    }

    #[test]
    fn the_player_can_leave_the_native_game_for_the_stable_one() {
        let mut j = playing_with(Engine::Tequila);
        heard(
            &mut j,
            "x INFO tequila_pc::start: everything is in place; the game begins",
        );
        heard(&mut j, "native: classic chosen by the player");
        heard(&mut j, "title exited with 1");
        assert_eq!(
            run_view(&j),
            Some(RunView {
                plays: false,
                unused: None
            })
        );
        assert!(problem(&j, "tequila.exe ended", "play").is_none());
    }

    #[test]
    #[cfg(windows)]
    fn a_tequila_start_is_told_everything_its_native_game_needs() {
        let root = std::env::temp_dir().join(format!("dvr-tequila-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let exe = root.join("app").join("tequila.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"MZ LARP_DATA_DIR LARP_ENGINE tequila_native.dll").unwrap();
        std::fs::write(
            exe.with_file_name("launcher-config.json"),
            r#"{"launch":{"rtFarObjects":true}}"#,
        )
        .unwrap();
        let (cache, data) = (root.join("cache"), root.join("data"));
        let started = |native: bool| {
            let mut l = test_launch(root.clone());
            l.native = native;
            let mut c = Command::new(&exe);
            c.args(["run", "x.exe", "--execute", "--console", "series-x"]);
            c.args(["--", "-skipToIIS"]);
            settle(&mut c, &l, &exe, &cache, &data);
            c.get_envs()
                .filter_map(|(k, v)| {
                    Some((
                        k.to_string_lossy().into_owned(),
                        v?.to_string_lossy().into_owned(),
                    ))
                })
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let stable = started(false);
        assert_eq!(stable.len(), 1);
        assert_eq!(stable["LARP_ENGINE"], "classic");
        let native = started(true);
        for (name, value) in [
            ("LARP_ENGINE", "native"),
            ("LARP_CONSOLE", "series-x"),
            ("LARP_SKIP_INTRO", "on"),
            ("LARP_RT_FAR_OBJECTS", "1"),
            ("LARP_STEADY_INDIRECT_LIGHT", "0"),
        ] {
            assert_eq!(native[name], value, "{name}");
        }
        assert!(native.contains_key("TEQUILA_NATIVE_EMBED_DIR"));
        assert!(!has_a_game_of_its_own(&exe));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[cfg(windows)]
    fn a_stand_in_for_tequila_is_prepared_once_played_and_left_when_it_cannot() {
        const STAND_IN: &str = r#"@echo off
rem LARP_DATA_DIR LARP_ENGINE tequila_native.dll Prepare the native PC version's shaders
if "%1"=="prepare-shaders" goto prepare
echo engine         native
echo x INFO tequila_pc::start: everything is in place; the game begins 1>&2
echo x ERROR tequila_pc::system::ending: the game ends here: a crash at x.dll+0x1 1>&2
echo title exited with -1073741819
exit /b 5
:prepare
if not "%LARP_ENGINE%"=="native" exit /b 9
if not "%3"=="--native" exit /b 8
echo engine         native
if exist "%~dp0refuses" goto refuses
echo PROGRESS 50/100 Converting the game's shaders (step 1 of 2), 50 %%
mkdir "%~dp0native" 2>nul
echo x>"%~dp0native\render.pack"
echo x>"%~dp0native\render.pack.from"
echo x>"%~dp0native\prepared.txt"
mkdir "%LARP_CACHE_DIR%\pipelines\pc" 2>nul
echo x>"%LARP_CACHE_DIR%\pipelines\pc\pipelines.list"
echo native         shader preparation finished
exit /b 0
:refuses
echo Error: Card 1 lacks mesh shaders 1>&2
exit /b 1
"#;
        let root = std::env::temp_dir().join(format!("dvr-stand-in-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (app, cache) = (root.join("app"), root.join("cache"));
        std::fs::create_dir_all(&app).unwrap();
        let exe = app.join("tequila.cmd");
        std::fs::write(&exe, STAND_IN.replace('\n', "\r\n")).unwrap();
        let mut l = test_launch(root.clone());
        (l.native, l.driver) = (true, Some("616.56".into()));
        let ctx = Ctx::new(|| {});
        let start = || {
            let job = Arc::new(Mutex::new(Job {
                running: true,
                native: Some(Run {
                    asked: true,
                    ..Run::of(Engine::Tequila)
                }),
                ..Job::default()
            }));
            let mut c = Command::new(&exe);
            c.env("LARP_CACHE_DIR", &cache).args(["run", "title.exe"]);
            settle(&mut c, &l, &exe, &cache, &root.join("data"));
            let native = prepare(&job, &ctx, &l, &exe, &cache, &mut c);
            (job, c, native)
        };
        std::fs::write(app.join("refuses"), b"").unwrap();
        let (job, c, native) = start();
        assert_eq!(native, Ok(false));
        assert_eq!(
            why_unused(&job).as_deref(),
            Some("Card 1 lacks mesh shaders")
        );
        assert!(
            !native_engine::asked(&c),
            "the stable engine is asked for now"
        );

        std::fs::remove_file(app.join("refuses")).unwrap();
        let prepared = |job: &Arc<Mutex<Job>>| {
            let j = job.lock().unwrap();
            j.log
                .iter()
                .any(|line| line.contains("shader preparation finished"))
        };
        let (job, _, native) = start();
        assert_eq!(native, Ok(true));
        assert!(prepared(&job));
        let (job, mut c, native) = start();
        assert_eq!(native, Ok(true));
        assert!(!prepared(&job), "made once for this build and driver");

        job.lock().unwrap().session =
            Some(crate::play_stats::History::default().start("a/b".into()));
        assert!(holds_the_clock(&mut job.lock().unwrap()));
        let error = run_with(&job, &ctx, &mut c, |_| {}).unwrap_err();
        let j = job.lock().unwrap();
        assert!(j.playing_since.is_some());
        assert_eq!(
            problem(&j, &error, "play").unwrap().detail.as_deref(),
            Some("0xC0000005: a crash at x.dll+0x1")
        );
        drop(j);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_start_with_the_stable_engine_is_left_alone() {
        let mut j = Job {
            session: Some(crate::play_stats::History::default().start("a/b".into())),
            ..Job::default()
        };
        assert!(!holds_the_clock(&mut j));
        heard(&mut j, "native: the game begins");
        assert_eq!((j.playing_since, run_view(&j)), (None, None));
        assert!(problem(&j, "it ended with 1", "play").is_none());
    }

    #[test]
    fn what_could_not_be_prepared_is_the_warm_ups_problem() {
        let mut j = Job {
            native: Some(Run {
                asked: true,
                ..Run::of(Engine::Mandy)
            }),
            ..Job::default()
        };
        heard(&mut j, "native: the game begins");
        assert!(
            !j.native.as_ref().unwrap().plays,
            "nothing is played while it is only prepared"
        );
        heard(&mut j, "Error: nothing was prepared for Native: C:\\app\\native\\leonida-native.exe is not there");
        assert_eq!(
            problem(&j, "leonida.exe ended with exit code: 1", "warm")
                .unwrap()
                .detail
                .as_deref(),
            Some("C:\\app\\native\\leonida-native.exe is not there")
        );
        assert!(problem(&j, "it ended with 1", "play").is_none());
    }

    #[test]
    #[cfg(windows)]
    fn what_is_made_is_known_by_build_folder_and_driver() {
        let root = std::env::temp_dir().join(format!("dvr-native-made-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (exe, cache) = (root.join("app").join("leonida.exe"), root.join("cache"));
        let made = cache.join("native");
        for (file, text) in [
            (exe.clone(), "MZ LEONIDA_DATA_DIR LEONIDA_NATIVE_FOLDER"),
            (made.join("program/render.pack"), "x"),
            (made.join("program/render.pack.from"), "x"),
            (made.join("pipelines/pc/ready-0123456789abcdef.bin"), "x"),
        ] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        let is = |stamp: Option<&str>| is_made(&exe, &cache, stamp);
        assert!(!is(Some("1 2 G:/game 616.56")));
        let mark = cache.join(native_engine::PREPARED_MARK);
        std::fs::write(mark, "1 2 G:/game 616.56").unwrap();
        assert!(is(Some("1 2 G:/game 616.56")));
        assert!(!is(Some("1 2 G:/game 621.47")), "another driver");
        assert!(!is(None), "a driver nobody knows is asked about");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[cfg(windows)]
    fn a_full_drive_is_told_before_anything_starts() {
        let root = std::env::temp_dir().join(format!("dvr-native-room-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let app = root.join("app");
        let exe = app.join("leonida.exe");
        for file in [
            "scripts/native/leonida-native.exe",
            "scripts/native/leonida_native.dll",
            "scripts/native/make-pack.exe",
            "scripts/native/D3D12/D3D12Core.dll",
        ] {
            let path = app.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"MZ").unwrap();
        }
        std::fs::write(&exe, b"MZ LEONIDA_DATA_DIR LEONIDA_NATIVE_FOLDER").unwrap();
        let p = test_project();
        let cache = root.join("cache");
        let with = |native: bool, extra: &str, free: u64| {
            let job = Arc::new(Mutex::new(Job::default()));
            let mut l = test_launch(root.clone());
            l.native = native;
            l.extra = extra.to_owned();
            let said = check_with(&job, &p, &l, &exe, &cache, &|_| Some(free * GIB));
            let run = job.lock().unwrap().native.clone();
            (said, run)
        };
        assert_eq!(with(false, "", 1), (Ok(()), None));
        let (said, run) = with(true, "", 4);
        let said = said.unwrap_err();
        assert!(said.contains("11 GB") && said.contains("4 GB"), "{said}");
        assert!(run.unwrap().no_room);
        let (said, run) = with(true, "", 50);
        assert!(said.is_ok() && run.unwrap().unused.is_none());
        assert_eq!(with(true, "LEONIDA_NATIVE=0", 4), (Ok(()), None));
        std::fs::remove_file(app.join("scripts/native/make-pack.exe")).unwrap();
        let (said, run) = with(true, "", 50);
        assert!(said.is_ok(), "the stable engine plays");
        let run = run.unwrap();
        assert!(run
            .unused
            .as_deref()
            .is_some_and(|why| why.contains("make-pack.exe")));
        let j = Job {
            native: Some(run),
            ..Job::default()
        };
        assert!(
            problem(&j, "the pipeline list failed", "warm").is_none(),
            "the stable engine was warmed up, so its own trouble is told"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
