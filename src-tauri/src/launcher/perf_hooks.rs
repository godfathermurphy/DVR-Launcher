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

pub(super) fn after(job: &Arc<Mutex<Job>>, p: &Project, port: Option<&Port>) {
    let (recorder, env) = {
        let mut j = job.lock().unwrap();
        (j.perf.take(), j.launch_env.clone())
    };
    let Some(recorder) = recorder else {
        return;
    };
    let state = project_state(&p.repo);
    let mut lines = Vec::new();
    let session = (recorder.spawned && !recorder.rows().is_empty()).then(|| {
        let start = check::settings_print(recorder.settings.as_deref(), &env);
        let end = check::settings_print(settings_text(p).as_deref(), &env);
        let session = check::session(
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
        let session = check::record(&state, session);
        lines.extend(check::said(&session));
        session
    });
    match port {
        Some(port) => lines.extend(test::after_play(&state, port, session.as_ref())),
        None => lines.extend(test::recover(&state, |_| false)),
    }
    job.lock().unwrap().log.extend(lines);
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
