use super::*;
use crate::dvr_mod_install::Port;
use crate::perf_check as check;
use crate::perf_test as test;

fn settings_text(p: &Project) -> Option<String> {
    let data = saves::active_data(&project_data(&p.repo)).ok()?;
    std::fs::read_to_string(data.join(crate::larp_settings::FILE)).ok()
}

pub(super) fn before(job: &Arc<Mutex<Job>>, p: &Project, port: Option<&Port>) {
    let state = project_state(&p.repo);
    let mut lines = Vec::new();
    let mut step = None;
    if let Some(port) = port {
        if let Some(line) = crate::menu_keys::settle_reload(port) {
            lines.push(line);
        }
        let (said, applied) = test::before_play(&state, port);
        lines.extend(said);
        step = applied;
    } else if test::load(&state).is_some() {
        lines.extend(test::recover(&state, |_| false));
    }
    let mods = port.map(check::mods_now).unwrap_or_default();
    let mut j = job.lock().unwrap();
    j.log.extend(lines);
    j.perf = Some(check::Recorder::new(mods, step));
}

pub(super) fn spawned(j: &mut Job, p: &Project) {
    if let Some(perf) = j.perf.as_mut().filter(|perf| !perf.spawned) {
        perf.spawned(settings_text(p));
    }
}

fn written_since(path: &Path, started: u64) -> bool {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok())
        .is_some_and(|at| at.as_secs() + 5 >= started)
}

fn card_gb(system: Option<&crate::system::SystemInfo>) -> Option<f64> {
    system
        .and_then(|s| crate::system::main_gpu(&s.gpus))
        .and_then(|g| g.vram_gb)
        .filter(|gb| *gb > 0.0)
        .or_else(|| {
            crate::platform::cards()
                .into_iter()
                .map(|card| card.memory)
                .max()
                .and_then(|bytes| crate::system::vram_gb(bytes as f64))
        })
}

struct Ended<'a> {
    recorder: &'a check::Recorder,
    session: &'a check::Session,
    settings: Option<&'a str>,
    env: &'a [(String, String)],
    measured: Option<&'a crate::auto_tune::Measured>,
    system: Option<&'a crate::system::SystemInfo>,
}

fn frames_of(p: &Project, e: Ended<'_>) -> crate::frame_causes::Frames {
    let observed = saves::active_data(&project_data(&p.repo))
        .ok()
        .map(|data| data.join(crate::frame_causes::OBSERVED))
        .filter(|path| written_since(path, e.recorder.started))
        .and_then(|path| std::fs::read_to_string(path).ok());
    let caps = crate::larp_schema::for_repo(&repo_dir(&p.repo))
        .map(|defs| crate::frame_causes::caps(&defs))
        .unwrap_or_default();
    let stats = e.session.stats.as_ref();
    crate::frame_causes::frames(crate::frame_causes::Sources {
        settings: e.settings,
        observed: observed.as_deref(),
        env: e.env,
        caps,
        fps: stats
            .map(|s| s.median)
            .or(e.measured.map(|m| m.fps))
            .filter(|fps| *fps > 0.0),
        low: e.measured.and_then(|m| m.low),
        minutes: e
            .measured
            .map(|m| m.minutes)
            .or(stats.map(|s| f64::from(s.secs) / 60.0)),
        memory: e.measured.and_then(|m| m.vram),
        card_gb: card_gb(e.system),
        waits: e.session.waits,
        moved: e.session.settings_moved,
    })
}

pub(super) fn after(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    port: Option<&Port>,
    system: Option<&crate::system::SystemInfo>,
) {
    let (recorder, env, measured) = {
        let mut j = job.lock().unwrap();
        (j.perf.take(), j.launch_env.clone(), j.live.measured())
    };
    let Some(recorder) = recorder else {
        return;
    };
    let state = project_state(&p.repo);
    if recorder.spawned {
        neural_after(&state, p, &recorder, &env);
    }
    let mut lines = Vec::new();
    let session = (recorder.spawned && !recorder.rows().is_empty()).then(|| {
        let start = check::settings_print(recorder.settings.as_deref(), &env);
        let now = settings_text(p);
        let end = check::settings_print(now.as_deref(), &env);
        let mut session = check::session(
            check::Facts {
                port: &p.repo,
                version: installed_version(&p.repo).or_else(|| build_identity(p)),
                build: recorder.build.clone(),
                settings: start.clone(),
                settings_moved: start != end,
                mods: recorder.mods.clone(),
                test: recorder.test,
                at: recorder.started,
            },
            recorder.rows(),
            recorder.waits(),
        );
        let frames = frames_of(
            p,
            Ended {
                recorder: &recorder,
                session: &session,
                settings: now.as_deref().or(recorder.settings.as_deref()),
                env: &env,
                measured: measured.as_ref(),
                system,
            },
        );
        session.frames = Some(frames);
        let session = check::record(&state, session);
        lines.extend(check::said(&session));
        lines.extend(session.frames.iter().flat_map(crate::frame_causes::said));
        session
    });
    match port {
        Some(port) => lines.extend(test::after_play(&state, port, session.as_ref())),
        None => lines.extend(test::recover(&state, |_| false)),
    }
    job.lock().unwrap().log.extend(lines);
}

fn neural_after(state: &Path, p: &Project, recorder: &check::Recorder, env: &[(String, String)]) {
    use crate::dlss_nr::session;
    let settings = recorder.settings.as_deref();
    let asked = session::asked(settings, env);
    let upscaler_off = session::upscaler_off(settings, env);
    if let Some(mut outcome) = session::keep(state, &recorder.neural, asked, upscaler_off) {
        outcome.version = installed_version(&p.repo).or_else(|| build_identity(p));
        outcome.at = recorder.started;
        session::save(state, &outcome);
    }
}

pub(super) fn shader_waits(j: &Job) -> usize {
    j.perf.as_ref().filter(|perf| perf.spawned).map_or_else(
        || crate::fast_start::shader_waits(&j.log),
        |perf| perf.waits(),
    )
}

pub(super) fn game_on_for(app: &App, repo: &str) -> bool {
    let playing = app.project_job(repo).is_some_and(|job| {
        let job = job.lock().unwrap();
        job.running && job.perf.is_some()
    });
    playing || game_running_from(&slug(repo))
}

pub(crate) fn recover_all(running: impl Fn(&Path) -> bool) {
    let Ok(entries) = std::fs::read_dir(workspace().join("data")) else {
        return;
    };
    for entry in entries.flatten() {
        let state = entry.path();
        if test::path(&state).is_file() {
            for line in test::recover(&state, &running) {
                eprintln!("{line}");
            }
        }
    }
}
