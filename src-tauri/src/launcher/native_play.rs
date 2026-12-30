use super::*;
use crate::native_engine::{self, Files, Said, Wanted, GAME};

const LOOK: std::time::Duration = std::time::Duration::from_millis(500);
const LOG_END: usize = 40;
const CRASH_END: usize = 24;
const GIB: u64 = 1 << 30;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Run {
    asked: bool,
    name: Option<String>,
    waits: bool,
    plays: bool,
    unused: Option<String>,
    ended: Option<String>,
    no_room: bool,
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

pub(super) fn choice(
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
    Some(Choice {
        native,
        there: matches!(files, Files::Whole(_)),
        missing,
        ready: is_made(&cache, stamp(&exe, game_dir, driver).as_deref()),
        needs_gb: native_engine::room_needed(&cache) / GIB,
        free_gb: free_near(&cache).map(|free| free / GIB),
        drive: drive_of(&cache),
    })
}

pub(super) fn stamp(exe: &Path, game_dir: &Path, driver: Option<&str>) -> Option<String> {
    Some(format!("{} {}", prepared_stamp(exe, game_dir)?, driver?))
}

pub(super) fn is_made(cache: &Path, stamp: Option<&str>) -> bool {
    native_engine::is_ready(cache)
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
    check_with(job, p, l, exe, cache, free_near(cache))
}

fn check_with(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
    exe: &Path,
    cache: &Path,
    free: Option<u64>,
) -> Result<(), String> {
    let mut run = Run {
        name: (!p.custom).then(|| p.name.clone()),
        ..Run::default()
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
    if let Some((needed, free)) = native_engine::short_of_room(cache, free) {
        run.no_room = true;
        j.native = Some(run);
        return Err(msg!(
            "The native engine first makes its files on drive {drive}: that takes {needed} GB of free space, and {free} GB are free. Free some space there, or go back to the stable engine.",
            drive = drive_of(cache),
            needed = needed.div_ceil(GIB),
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

pub(super) fn heap(job: &Arc<Mutex<Job>>, ctx: &Ctx, l: &Launch, exe: &Path) {
    let sized = crate::launch_profile::for_program(exe)
        .is_some_and(|profile| profile.shader_heap_command.is_some());
    if !cfg!(windows) || !sized || !has_nvidia(l) || !crate::nv_heap::driver_present() {
        return;
    }
    say_own(
        &mut job.lock().unwrap(),
        format!("The native engine's game is a program of its own, {GAME}, and NVIDIA's driver may have no shader heap entry for it yet. Without it the game can lose the graphics device (0x887A0005), so DVR checks the setting before the first native start; Windows asks for administrator rights only if the driver does not have it yet."),
    );
    stage(job, ctx, msg_str!("Setting the NVIDIA shader heap"));
    let want =
        crate::nv_heap::Want::Size(crate::launch_profile::Profile::shader_heap_mb(l.vram_gb));
    let set = heap_through_dvr(job, ctx, &[GAME.to_owned()], want, HeapAsk::Play);
    if let Err(error) = set {
        job.lock().unwrap().log.push(format!(
            "The NVIDIA shader heap was not set for {GAME} ({error}). The game starts anyway; if it closes with 0x887A0005, press Set beside NVIDIA shader heap in the port's Graphics tab."
        ));
    }
}

pub(super) fn prepare(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    l: &Launch,
    exe: &Path,
    first: &crate::launch_profile::ShadersFirst,
    cache: &Path,
    play: &mut Command,
) -> Result<bool, String> {
    if !native_engine::asked(play) {
        return Ok(false);
    }
    if is_made(
        cache,
        stamp(exe, &l.game_dir, l.driver.as_deref()).as_deref(),
    ) {
        return Ok(true);
    }
    let end = shaders_first(job, ctx, l, exe, first, cache, play)?;
    if why_unused(job).is_some() {
        native_engine::leave(play);
        return Ok(false);
    }
    if let ShadersFirstEnd::Failed(why) = end {
        job.lock().unwrap().log.push(format!(
            "The native engine's shaders are not all made ({why}); it goes on with them when the game starts."
        ));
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
    if let Some(run) = j.native.as_mut().filter(|run| run.unused.is_none()) {
        run.plays = true;
        starts_the_clock(j);
    }
}

pub(super) fn heard(j: &mut Job, line: &str) {
    if j.native.is_none() {
        return;
    }
    match native_engine::said(line) {
        Some(Said::Prepares) if j.session.is_some() => j.in_game_prep = true,
        Some(Said::Begins) if j.session.is_some() => begins(j),
        Some(Said::Unused(why) | Said::NotPrepared(why)) => {
            say_own(j, unused_line(&why));
            if let Some(run) = j.native.as_mut() {
                run.unused = Some(why);
            }
            starts_the_clock(j);
        }
        Some(Said::Ended { code, why }) => {
            if let Some(run) = j.native.as_mut() {
                run.ended = Some(native_engine::crash_words(code, why.as_deref()));
            }
        }
        _ => {}
    }
}

pub(super) fn follow(job: &Arc<Mutex<Job>>, root: u32) {
    if job
        .lock()
        .unwrap()
        .native
        .as_ref()
        .is_none_or(|run| run.unused.is_some())
    {
        return;
    }
    let job = job.clone();
    std::thread::spawn(move || {
        let mut now = root;
        loop {
            std::thread::sleep(LOOK);
            {
                let j = job.lock().unwrap();
                let over = j.stopped
                    || j.pid != Some(now)
                    || j.native.as_ref().is_none_or(|run| run.unused.is_some());
                if over {
                    return;
                }
            }
            let Some(game) = crate::platform::member_called(root, GAME)
                .filter(|game| *game != now && fullscreen::game_window(*game).is_some())
            else {
                continue;
            };
            let again = {
                let mut j = job.lock().unwrap();
                if j.stopped || j.pid != Some(now) {
                    return;
                }
                j.pid = Some(game);
                j.log.push(format!(
                    "The native engine's game runs as process {game}. DVR follows it."
                ));
                begins(&mut j);
                j.again.clone()
            };
            now = game;
            if let Some(again) = again {
                again(game);
            }
        }
    });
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
    let crash = native_engine::last_crash(data, j.playing_since.unwrap_or(0), CRASH_END);
    let log = native_engine::last_words(cache, LOG_END);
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
    } else if let Some(why) = run.unused.clone().filter(|_| run.asked && during == "warm") {
        ("native_engine", why)
    } else {
        return None;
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
        let mut j = Job {
            running: true,
            stage: "Playing".into(),
            native: Some(Run {
                asked: true,
                name: Some("MANDY".into()),
                ..Run::default()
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
        native_engine::ask(&mut play, &exe, &folder);
        let job = Arc::new(Mutex::new(Job {
            running: true,
            native: Some(Run {
                asked: true,
                ..Run::default()
            }),
            ..Job::default()
        }));
        let mut l = test_launch(game);
        l.native = true;
        let first = profile.makes_shaders_first(&exe).unwrap();
        let ctx = Ctx::new(|| {});
        let native = prepare(&job, &ctx, &l, &exe, first, &cache, &mut play).unwrap();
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
                ..Run::default()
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
    fn what_is_made_is_known_by_build_folder_and_driver() {
        let cache = std::env::temp_dir().join(format!("dvr-native-made-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        let program = cache.join("native").join("program");
        let pipelines = cache.join("native").join("pipelines").join("pc");
        std::fs::create_dir_all(&program).unwrap();
        std::fs::create_dir_all(&pipelines).unwrap();
        for file in [
            program.join("render.pack"),
            program.join("render.pack.from"),
            pipelines.join("ready-0123456789abcdef.bin"),
        ] {
            std::fs::write(file, b"x").unwrap();
        }
        assert!(!is_made(&cache, Some("1 2 G:/game 616.56")));
        std::fs::write(
            cache.join(native_engine::PREPARED_MARK),
            "1 2 G:/game 616.56",
        )
        .unwrap();
        assert!(is_made(&cache, Some("1 2 G:/game 616.56")));
        assert!(
            !is_made(&cache, Some("1 2 G:/game 621.47")),
            "another driver"
        );
        assert!(
            !is_made(&cache, None),
            "a driver nobody knows is asked about"
        );
        let _ = std::fs::remove_dir_all(&cache);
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
            let said = check_with(&job, &p, &l, &exe, &cache, Some(free * GIB));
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
