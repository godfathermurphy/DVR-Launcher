use super::*;
use crate::i18n::{localize, localize_opt};
use crate::updater::State as UpdaterState;
use serde::Serialize;

#[derive(Serialize)]
pub(crate) struct PendingMoveView {
    old: String,
    new: String,
    what: super::move_files::What,
}

#[derive(Serialize)]
pub(crate) struct Snapshot {
    version: &'static str,
    locale: &'static str,
    notice_accepted: bool,
    found_elsewhere: Vec<crate::elsewhere::Spot>,
    kits_elsewhere: Vec<crate::elsewhere::KitFrom>,
    imported_from: Vec<crate::elsewhere::Imported>,
    game_offer: Option<crate::elsewhere::GameOffer>,
    brand: BrandView,
    list: ListView,
    custom: Vec<ProjectView>,
    selected: Option<String>,
    settings: SettingsView,
    files: FilesView,
    offline: Vec<OfflineFolder>,
    tools: Option<ToolsView>,
    job: JobView,
    active_builds: usize,
    bulk: Option<BulkView>,
    updater: UpdaterView,
    pending_move: Option<PendingMoveView>,
    presets: Vec<LaunchPreset>,
    backgrounds: Vec<String>,
    system: Option<crate::system::SystemInfo>,
    autoplay: Option<String>,
    online: serde_json::Value,
    settings_set_aside: Option<String>,
    brought_over: Option<BroughtOver>,
    story_notices: Vec<StoryNotice>,
    neural: Option<crate::dlss_nr::Fetch>,
    mod_updates: Vec<super::mod_updates::ModUpdate>,
}

#[derive(Serialize)]
struct StoryNotice {
    id: u64,
    text: String,
}

#[derive(Serialize)]
struct BrandView {
    name: &'static str,
    team: String,
    site: &'static str,
    site_label: &'static str,
    support: &'static str,
    support_label: &'static str,
    source: &'static str,
    platform: &'static str,
    discord: bool,
}

#[derive(Serialize)]
struct ListView {
    status: &'static str,
    error: Option<String>,
    items: Vec<ProjectView>,
}

#[derive(Serialize)]
pub(crate) struct ControllerKeysView {
    on: bool,
    controls: Vec<ControlView>,
}

#[derive(Serialize)]
pub(crate) struct DeveloperView {
    on: bool,
    keep_log_history: bool,
    verbose_builds: bool,
    diagnostics_builds: bool,
    logs_dir: String,
    kit_dir: Option<String>,
    tools: Vec<crate::dev_tools::DevToolView>,
    harness_on: bool,
    harness_last: Option<crate::harness::Summary>,
    agent_runner: Option<crate::agent_runner::RunnerView>,
}

#[derive(Serialize)]
pub(crate) struct PsPadsView {
    on: bool,
    available: bool,
}

#[derive(Serialize)]
pub(crate) struct ControlView {
    id: &'static str,
    label: &'static str,
    default_key: u16,
    key: u16,
}

fn controller_keys_view(saved: &super::Saved) -> ControllerKeysView {
    ControllerKeysView {
        on: saved.controller_keys_on,
        controls: crate::controller_keys::CONTROLS
            .iter()
            .map(|control| ControlView {
                id: control.id,
                label: control.label,
                default_key: control.default_key,
                key: crate::controller_keys::key_of(&saved.controller_key_bindings, control),
            })
            .collect(),
    }
}

#[derive(Serialize)]
pub(crate) struct ModsView {
    folder: String,
    items: Vec<crate::mods::Mod>,
    bindings: bool,
}

fn mods_view() -> Option<ModsView> {
    let home = crate::mods::victory_home()?;
    let folder = home.join("mods");
    Some(ModsView {
        items: crate::mods::list(&folder),
        folder: folder.display().to_string(),
        bindings: home.join("bindings.ini").is_file(),
    })
}

impl super::App {
    fn advice_for(&self, repo: &str, switches: &str) -> Vec<AdviceView> {
        let Ok(manifest) = crate::known_problems::shipped() else {
            return Vec::new();
        };
        let hardware = self.hardware();
        crate::known_problems::advice_for(&manifest, repo, &hardware, switches)
            .into_iter()
            .filter_map(|entry| {
                let advice = entry.advice.as_ref()?;
                Some(AdviceView {
                    id: entry.id.clone(),
                    switch: advice.switch.clone(),
                    summary: crate::i18n::localize(&entry.summary),
                    source: advice.source.clone(),
                    recommended: crate::known_problems::presentation(advice.evidence)
                        == crate::known_problems::Presentation::Recommended,
                })
            })
            .collect()
    }
}

#[derive(Serialize)]
pub(crate) struct AdviceView {
    id: String,
    switch: String,
    summary: String,
    source: String,
    recommended: bool,
}

#[derive(Serialize)]
pub(crate) struct ProjectView {
    name: String,
    repo: String,
    place: String,
    owner: Option<String>,
    gpu: Vec<String>,
    fps: Option<f64>,
    personal_fps: Option<f64>,
    playtime: Option<String>,
    sessions: Vec<crate::session_record::SessionRecord>,
    build_job: Option<JobView>,
    render: Option<f64>,
    verified: bool,
    favorite: bool,
    watched: bool,
    summary: String,
    highlights: Vec<String>,
    blockers: Vec<String>,
    branch: Option<String>,
    branch_chosen: bool,
    advice: Vec<AdviceView>,
    reported: reported::Reported,
    commit_short: Option<bool>,
    custom: bool,
    kind: &'static str,
    binary: Option<&'static str>,
    web_url: Option<String>,
    listing: super::Listing,
    installed: bool,
    checking: bool,
    built: Option<String>,
    build_identity: Option<String>,
    update: Option<String>,
    test: Option<String>,
    previous_build: Option<String>,
    release: Option<crate::release::Record>,
    own_launcher: Option<OwnLauncher>,
    standalone: bool,
    runnable: bool,
    launch_profile: Option<&'static str>,
    port_switches: Option<Vec<&'static str>>,
    fast_start_auto: Option<bool>,
    engine: Option<super::native_play::Choice>,
    shaders_ready: Option<bool>,
    reshade: Option<ReshadeView>,
    vicemods: Option<crate::vicemods_bridge::BuildView>,
    activity: Option<ActivityView>,
    launch: LaunchView,
    cache_from: Vec<super::start_fixes::CacheSource>,
    story: Option<super::save_guard::StoryStatus>,
}

#[derive(Serialize)]
struct ReshadeView {
    #[serde(flatten)]
    state: crate::reshade::State,
    latest: Option<String>,
    update: bool,
    checked: bool,
    busy: Option<String>,
    waiting: bool,
    error: Option<String>,
    package_list: Vec<ReshadePackageView>,
}

#[derive(Serialize)]
struct ReshadePackageView {
    name: String,
    description: String,
    repository: Option<String>,
    required: bool,
    recommended: bool,
    installed: bool,
}

impl super::App {
    fn reshade_view(&self, p: &Project, installed: bool) -> Option<ReshadeView> {
        if !installed {
            return None;
        }
        let dir = reshade_dir(p)?;
        let state = crate::reshade::state(&dir, &reshade_store(&p.repo));
        let work = crate::reshade::lock(&self.reshade).clone();
        let busy = work
            .busy
            .as_ref()
            .filter(|(repo, _)| repo == &p.repo)
            .map(|(_, said)| localize(said));
        let package_list = work
            .packages
            .iter()
            .map(|package| ReshadePackageView {
                installed: state.packages.contains(&package.name),
                name: package.name.clone(),
                description: package.description.clone(),
                repository: package.repository.clone(),
                required: package.required,
                recommended: package.recommended,
            })
            .collect();
        let latest = work.latest.map(|(version, _)| version);
        Some(ReshadeView {
            update: match (&latest, &state.version) {
                (Some(latest), Some(installed)) => crate::reshade::is_newer(latest, installed),
                _ => false,
            },
            latest,
            checked: work.checked,
            waiting: work.busy.is_some() && busy.is_none(),
            busy,
            error: work
                .said
                .filter(|(repo, _)| repo == &p.repo)
                .map(|(_, error)| localize(&error)),
            package_list,
            state,
        })
    }
}

#[derive(Serialize)]
struct ActivityView {
    updated_ago: String,
    updated_when: String,
    pending: Option<String>,
    new_install: bool,
    last_run: Option<String>,
    warm_up: bool,
}

#[derive(Serialize)]
struct LaunchView {
    args: Option<String>,
    switches: Option<String>,
    script_options: Option<script_preset::Options>,
    script_state: ScriptState,
    selected_preset: Option<String>,
    graphics: GraphicsSettings,
    graphics_override: bool,
    keep_game_settings: bool,
    notes: String,
}

#[derive(Serialize, Default)]
struct ScriptState {
    ray_tracing: bool,
    probe_rays: bool,
    hooks: bool,
}

#[derive(Serialize)]
struct SettingsView {
    proxy_url: String,
    game_dir: String,
    workspace: String,
    install_dir_custom: bool,
    cache_dir: String,
    cache_dir_custom: bool,
    saves_dir: String,
    saves_shared: bool,
    warm_before_play: bool,
    fast_shaders: bool,
    read_ahead: bool,
    prepare_after_update: bool,
    share_reports: bool,
    team_reports: bool,
    build_from_source: bool,
    play_on_open: bool,
    warm_pipelines: bool,
    ingame_bar: bool,
    start_hold: bool,
    play_mode: bool,
    quit_on_close: bool,
    manual_updates: bool,
    quit_hotkey: String,
    launch_args: String,
    extra_env: String,
    graphics: GraphicsSettings,
    nvidia: NvidiaView,
    fsr_dll: Option<String>,
    fsr_ok: bool,
    mac_runner: MacRunnerView,
    gpu_filter: usize,
    show_nuked: bool,
    list_sort: usize,
    include_exact_60_fps: bool,
    list_tier: usize,
    spec_ram_gb: Option<f64>,
    spec_vram_gb: Option<f64>,
    backgrounds_dir: String,
    skip_update_warning: bool,
    agent_access: bool,
    developer: DeveloperView,
    never_ask_share: bool,
    discord_presence: bool,
    discord_show: &'static str,
    controller_keys: ControllerKeysView,
    mods: Option<ModsView>,
    ps_pads: PsPadsView,
    acknowledged: Vec<String>,
    trusted: Vec<String>,
    language: Option<String>,
}

#[derive(Serialize, Default)]
struct MacRunnerView {
    #[serde(flatten)]
    choice: crate::runner::Choice,
    problem: Option<String>,
    crossover: bool,
    bottles: Vec<String>,
    found_wine: Option<String>,
    streamline_ok: bool,
    protons: Vec<ProtonView>,
}

#[derive(Serialize)]
struct ProtonView {
    path: String,
    name: String,
}

#[derive(Serialize)]
struct NvidiaView {
    busy: bool,
    status: Option<String>,
    ready: bool,
    got_mb: u64,
    total_mb: u64,
    dir: String,
}

#[derive(Serialize)]
struct FilesView {
    chosen: bool,
    ok: bool,
    empty: bool,
    unplugged: bool,
    missing: Vec<&'static str>,
    searching: bool,
    find_error: Option<String>,
}

#[derive(Serialize)]
struct ToolsView {
    ready: bool,
    missing: Vec<String>,
}

#[derive(Serialize)]
struct BulkView {
    kind: super::bulk::BulkKind,
    running: bool,
    total: usize,
    done: usize,
    waiting: Vec<String>,
    current: Option<String>,
    failed: Vec<BulkFailureView>,
}

#[derive(Serialize)]
struct BulkFailureView {
    repo: String,
    reason: Option<String>,
}

impl From<&super::bulk::Bulk> for BulkView {
    fn from(bulk: &super::bulk::Bulk) -> Self {
        Self {
            kind: bulk.kind_now(),
            running: bulk.running(),
            total: bulk.total,
            done: bulk.done,
            waiting: bulk.waiting.iter().map(|item| item.repo.clone()).collect(),
            current: bulk.current.as_ref().map(|(item, _)| item.repo.clone()),
            failed: bulk
                .failed
                .iter()
                .map(|failure| BulkFailureView {
                    repo: failure.repo.clone(),
                    reason: localize_opt(failure.reason.as_deref()),
                })
                .collect(),
        }
    }
}

#[derive(Serialize)]
struct JobView {
    running: bool,
    generation: u64,
    repo: Option<String>,
    stage: String,
    stage_kind: &'static str,
    failed: bool,
    stopped: bool,
    stoppable: bool,
    since: Option<u64>,
    progress: Option<crate::progress::Progress>,
    left_secs: Option<u64>,
    prep: Option<&'static str>,
    memory_low: bool,
    live: Option<crate::live_stats::Live>,
    log_lines: usize,
    import_error: Option<String>,
    story_blocked: Option<StoryBlocked>,
    problem: Option<super::Problem>,
    native: Option<super::native_play::RunView>,
}

#[derive(Serialize)]
struct StoryBlocked {
    change: String,
    reason: String,
}

pub(crate) fn prep_of(job: &Job) -> Option<&'static str> {
    if !job.running || job.failed {
        return None;
    }
    let now = job.progress.view();
    let finished = now.as_ref().is_some_and(|p| {
        p.phase == crate::progress::Phase::Pipelines
            && p.total.is_some_and(|t| t > 0 && p.done >= t)
    });
    let preparing = !finished
        && now.as_ref().is_some_and(|p| {
            matches!(
                p.phase,
                crate::progress::Phase::Translating
                    | crate::progress::Phase::Pipelines
                    | crate::progress::Phase::Storing
            )
        });
    match stage_kind(&job.stage) {
        "warming" => Some("launcher"),
        "playing" if (job.in_game_prep && !finished) || preparing => Some("game"),
        _ => None,
    }
}

impl From<&Job> for JobView {
    fn from(job: &Job) -> Self {
        Self {
            running: job.running,
            generation: job.generation,
            repo: job.repo.clone(),
            stage: localize(&job.stage),
            stage_kind: if job.failed && !job.stage.starts_with("Update failed:") {
                "failed"
            } else {
                stage_kind(&job.stage)
            },
            failed: job.failed,
            stopped: job.stopped,
            stoppable: job.running && job.stoppable,
            since: job.playing_since.filter(|_| job.running),
            progress: job.running.then(|| job.progress.view()).flatten(),
            left_secs: job.running.then(|| job.progress.left_secs()).flatten(),
            prep: prep_of(job),
            memory_low: job.running && job.progress.memory_low(),
            live: (stage_kind(&job.stage) == "playing")
                .then(|| job.live.shown())
                .flatten(),
            log_lines: job.omitted_log_lines + job.log.len(),
            import_error: localize_opt(job.import_error.as_deref()),
            story_blocked: job.story_blocked.as_ref().filter(|_| !job.running).map(
                |(change, reason)| StoryBlocked {
                    change: change.clone(),
                    reason: localize(reason),
                },
            ),
            problem: job
                .problem
                .clone()
                .filter(|_| job.failed && !job.running && !job.stopped)
                .map(|problem| super::Problem {
                    detail: problem.detail.as_deref().map(localize),
                    ..problem
                }),
            native: super::native_play::run_view(job),
        }
    }
}

#[derive(Serialize)]
struct UpdaterView {
    state: &'static str,
    tag: Option<String>,
    error: Option<String>,
    restart_error: Option<String>,
    releases: &'static str,
    self_update: bool,
    got: u64,
    total: u64,
    limited_until: Option<u64>,
}

#[derive(Serialize)]
pub(crate) struct LogView {
    pub(crate) from: usize,
    pub(crate) lines: Vec<String>,
    pub(crate) omitted: usize,
    pub(crate) head: Vec<String>,
}

pub(crate) fn stage_kind(stage: &str) -> &'static str {
    match stage {
        "" => "none",
        "Playing" => "playing",
        s if s.starts_with("Update failed:") => "update_failed",
        s if s.starts_with("Downloading") => "downloading",
        s if s.starts_with("Building") => "building",
        s if s.starts_with("Warming")
            || s.starts_with("Preparing the game's shaders")
            || s.starts_with("Preparing the pipelines of earlier runs") =>
        {
            "warming"
        }
        s if s.starts_with("Installing tools") => "installing_tools",
        s if s.starts_with("Uninstalling") => "uninstalling",
        s if s.starts_with("Moving") || s.starts_with("Removing the old copy") => "moving",
        s if s.starts_with("Extracting") => "importing",
        s if s.starts_with("Checking") => "checking",
        "Waiting for the other build to finish" => "queued",
        _ => "other",
    }
}

#[test]
fn preparation_is_told_apart_by_where_it_runs() {
    let mut job = Job {
        running: true,
        stage: "Warming up shaders and pipelines (this can take hours)".into(),
        ..Job::default()
    };
    assert_eq!(prep_of(&job), Some("launcher"));
    job.stage = "Playing".into();
    assert_eq!(prep_of(&job), None);
    job.in_game_prep = true;
    assert_eq!(prep_of(&job), Some("game"));
    job.running = false;
    assert_eq!(prep_of(&job), None);
}

#[test]
fn shader_preparation_uses_the_compact_stage_without_changing_the_detail() {
    for detail in [
        "Preparing the game's shaders for this build (once per build)",
        "Preparing the pipelines of earlier runs (only new ones)",
        "Warming up shaders and pipelines (this can take hours)",
        "Warming up shaders (the first time takes minutes)",
    ] {
        let job = Job {
            stage: detail.into(),
            ..Job::default()
        };
        let view = JobView::from(&job);
        assert_eq!(view.stage_kind, "warming");
        assert_eq!(view.stage, crate::i18n::localize(detail));
        assert_eq!(job.stage, detail);
    }
    assert_eq!(stage_kind("Playing"), "playing");
    assert_eq!(stage_kind("Unexpected diagnostic"), "other");
}

#[test]
fn failed_jobs_have_compact_kinds_but_keep_their_detail_and_running_state() {
    for (detail, kind) in [
        (
            "Update failed: the old version is still installed (see the log)",
            "update_failed",
        ),
        ("Install failed (see the log)", "failed"),
        ("Warm-up failed (see the log)", "failed"),
        ("An unexpected failure with diagnostic details", "failed"),
    ] {
        for running in [false, true] {
            let job = Job {
                stage: detail.into(),
                failed: true,
                running,
                ..Job::default()
            };
            let view = JobView::from(&job);
            assert_eq!(view.stage_kind, kind);
            assert_eq!(view.stage, crate::i18n::localize(detail));
            assert!(view.failed);
            assert_eq!(view.running, running);
            assert_eq!(job.stage, detail);
        }
    }
}

fn local_time(seconds: u64) -> Option<String> {
    crate::platform::local_time(seconds)
}

impl App {
    fn developer_view(&self) -> DeveloperView {
        let on = self.saved.developer();
        let workspace = workspace();
        DeveloperView {
            on,
            keep_log_history: self.saved.keep_log_history,
            verbose_builds: self.saved.verbose_builds,
            diagnostics_builds: self.saved.diagnostics_builds,
            logs_dir: workspace.join("logs").display().to_string(),
            kit_dir: on
                .then(|| crate::dev_kit::ensure(&workspace))
                .flatten()
                .map(|dir| dir.display().to_string()),
            tools: if on {
                crate::dev_tools::view()
            } else {
                Vec::new()
            },
            harness_on: self.saved.harness_on,
            harness_last: (on && self.saved.harness_on)
                .then(|| {
                    crate::harness::results(&workspace, None, 1)
                        .into_iter()
                        .next()
                })
                .flatten()
                .map(|(file, verdict)| crate::harness::Summary::of(file, &verdict)),
            agent_runner: on.then(|| {
                crate::agent_runner::view(
                    self.saved.agent_runner_on,
                    self.saved.agent_runner_agent.as_deref(),
                    crate::agent_runner::auto_approves(
                        self.saved.agent_runner_auto_approve,
                        on,
                        self.saved.agent_access,
                    ),
                )
            }),
        }
    }

    fn keep_what_is_installed(&mut self, items: &[ProjectView]) {
        let installed: Vec<String> = items
            .iter()
            .filter(|p| p.installed)
            .map(|p| p.repo.clone())
            .collect();
        if installed != self.kept_for {
            self.kept_for = installed;
            self.kept_synced = false;
        }
    }

    pub(crate) fn snapshot(&mut self) -> Snapshot {
        self.tick();
        let projects = self.projects.lock().unwrap().clone();
        if let Some(Ok(list)) = &projects {
            if !self.kept_synced {
                self.kept_synced = self.sync_kept(list);
            }
        }
        let (status, error, mut listed) = match projects {
            None => ("loading", None, Vec::new()),
            Some(Err(e)) => ("error", Some(e), Vec::new()),
            Some(Ok(list)) => ("ready", None, list),
        };
        let kept = self.kept_missing(&listed);
        listed.extend(kept);
        self.use_found_programs(&mut listed);
        let items: Vec<ProjectView> = listed.iter().map(|p| self.project_view(p)).collect();
        if status == "ready" {
            self.keep_what_is_installed(&items);
        }
        self.sync_vicemods_list_now_and_then();
        let custom: Vec<ProjectView> = self
            .saved
            .custom
            .clone()
            .iter()
            .map(|p| self.project_view(p))
            .collect();
        let job = JobView::from(&*self.job.lock().unwrap());
        if self.autoplay == super::autoplay::Autoplay::Armed && status != "loading" {
            self.settle_autoplay(&custom, &items, self.job_running().0);
        }
        let searching = matches!(&*self.finding.lock().unwrap(), Some(None));
        Snapshot {
            version: env!("CARGO_PKG_VERSION"),
            locale: crate::i18n::current().tag(),
            notice_accepted: self.saved.notice_accepted >= NOTICE_VERSION,
            found_elsewhere: self.saved.found_elsewhere.clone(),
            kits_elsewhere: self.saved.kits_elsewhere.clone(),
            imported_from: self.saved.imported_from.clone(),
            game_offer: self.game_offer.clone(),
            brand: BrandView {
                name: brand::NAME,
                team: localize(brand::TEAM),
                site: brand::SITE,
                site_label: brand::SITE_LABEL,
                support: brand::SUPPORT,
                support_label: brand::SUPPORT_LABEL,
                source: brand::SOURCE_URL,
                platform: std::env::consts::OS,
                discord: crate::discord::available(),
            },
            list: ListView {
                status,
                error: localize_opt(error.as_deref()),
                items,
            },
            custom,
            selected: self.saved.selected.clone(),
            settings: SettingsView {
                proxy_url: self.saved.proxy_url.clone(),
                game_dir: self.saved.game_dir.clone(),
                nvidia: self.nvidia_view(),
                fsr_dll: self.saved.fsr_dll.clone(),
                fsr_ok: self
                    .saved
                    .fsr_dll
                    .as_ref()
                    .is_none_or(|path| std::path::Path::new(path).is_file()),
                mac_runner: self.mac_runner_view(),
                workspace: workspace().display().to_string(),
                install_dir_custom: !self.saved.install_dir.is_empty(),
                cache_dir: cache_root().display().to_string(),
                cache_dir_custom: !self.saved.cache_dir.is_empty(),
                saves_dir: shared_saves()
                    .unwrap_or_else(|| workspace().join("data"))
                    .display()
                    .to_string(),
                saves_shared: !self.saved.saves_dir.is_empty(),
                warm_before_play: self.saved.warm_before_play,
                fast_shaders: !self.saved.fast_shaders_off,
                read_ahead: !self.saved.read_ahead_off,
                prepare_after_update: self.saved.prepare_after_update,
                share_reports: self.saved.share_reports,
                build_from_source: self.saved.build_from_source,
                team_reports: crate::bench::team_reports_url().is_some(),
                play_on_open: self.saved.play_on_open,
                ingame_bar: self.saved.ingame_bar,
                start_hold: !self.saved.start_hold_off,
                play_mode: !self.saved.play_mode_off,
                quit_on_close: self.saved.quit_on_close,
                manual_updates: self.saved.manual_updates,
                quit_hotkey: self.saved.quit_hotkey.to_string(),
                warm_pipelines: self.saved.warm_pipelines,
                launch_args: self.saved.launch_args.clone(),
                extra_env: self.saved.extra_env.clone(),
                graphics: self.saved.default_graphics(),
                gpu_filter: self.saved.gpu_filter.min(2),
                show_nuked: self.saved.show_nuked,
                list_sort: self.saved.list_sort.min(5),
                include_exact_60_fps: self.saved.include_exact_60_fps,
                list_tier: self.saved.list_tier.min(2),
                spec_ram_gb: self.saved.spec_ram_gb,
                spec_vram_gb: self.saved.spec_vram_gb,
                backgrounds_dir: crate::backgrounds::folder().display().to_string(),
                skip_update_warning: self.saved.skip_update_warning,
                agent_access: self.saved.agent_access,
                developer: self.developer_view(),
                never_ask_share: self.saved.never_ask_share,
                discord_presence: !self.saved.discord_presence_off,
                discord_show: crate::discord::Show::from_name(&self.saved.discord_show).name(),
                controller_keys: controller_keys_view(&self.saved),
                mods: mods_view(),
                ps_pads: PsPadsView {
                    on: self.saved.ps_pads_on,
                    available: crate::pad_bridge::available(),
                },
                acknowledged: self.saved.acknowledged.clone(),
                trusted: self.saved.trusted.clone(),
                language: self.saved.language.clone(),
            },
            offline: self.saved.offline_folders(),
            files: FilesView {
                chosen: !self.saved.game_dir.trim().is_empty(),
                ok: self.files_ok(),
                empty: self.empty,
                unplugged: self.unplugged,
                missing: self.files.iter().filter(|f| !f.1).map(|f| f.0).collect(),
                searching,
                find_error: localize_opt(self.find_error.as_deref()),
            },
            tools: tools::current().map(|t| ToolsView {
                ready: t.ready(),
                missing: t.missing().into_iter().map(localize).collect(),
            }),
            job,
            active_builds: self.builds.running(),
            bulk: self.bulk.as_ref().map(BulkView::from),
            updater: self.updater_view(),
            pending_move: self.pending_move.as_ref().map(|wait| PendingMoveView {
                old: wait.old.display().to_string(),
                new: wait.new.display().to_string(),
                what: wait.what,
            }),
            presets: self.saved.launch_presets.clone(),
            backgrounds: crate::backgrounds::pictures()
                .iter()
                .map(|p| p.display().to_string())
                .collect(),
            system: self.system.lock().unwrap().clone(),
            autoplay: match &self.autoplay {
                super::autoplay::Autoplay::Chosen(repo) => Some(repo.clone()),
                _ => None,
            },
            online: crate::online::session::badge(),
            settings_set_aside: crate::settings_store::set_aside()
                .map(|kept| kept.display().to_string()),
            brought_over: self.saved.brought_over.clone().filter(BroughtOver::ready),
            story_notices: super::save_guard::notices()
                .into_iter()
                .map(|(id, text)| StoryNotice {
                    id,
                    text: localize(&text),
                })
                .collect(),
            neural: crate::dlss_nr::current(),
            mod_updates: self.mod_updates_due(),
        }
    }

    pub(crate) fn log_from(&self, from: usize) -> LogView {
        self.project_log_from(None, from)
    }

    pub(crate) fn project_log_from(&self, repo: Option<&str>, from: usize) -> LogView {
        let job = match repo {
            Some(repo) => self.project_job(repo),
            None => Some(&self.job),
        };
        let Some(job) = job else {
            return LogView {
                from: 0,
                lines: Vec::new(),
                omitted: 0,
                head: Vec::new(),
            };
        };
        let j = job.lock().unwrap();
        let page = crate::log_keep::page(&j.log_head, j.omitted_log_lines, &j.log, from);
        LogView {
            from: page.from,
            lines: page.lines,
            omitted: page.omitted,
            head: page.head,
        }
    }

    pub(crate) fn whole_log(&self, repo: Option<&str>) -> String {
        match repo {
            Some(repo) => self.project_job(repo),
            None => Some(&self.job),
        }
        .map(|job| {
            let j = job.lock().unwrap();
            crate::log_keep::joined(&j.log_head, j.omitted_log_lines, &j.log).join("\n")
        })
        .unwrap_or_default()
    }

    fn mac_runner_view(&self) -> MacRunnerView {
        if cfg!(target_os = "linux") {
            let choice = self.saved.mac_runner.clone();
            let places = crate::runner::Places::here();
            return MacRunnerView {
                problem: localize_opt(
                    crate::runner::resolve_linux(&choice, &places)
                        .err()
                        .as_deref(),
                ),
                found_wine: places.wine().map(|wine| wine.display().to_string()),
                protons: places
                    .protons
                    .iter()
                    .map(|install| ProtonView {
                        path: install.path.display().to_string(),
                        name: install.name.clone(),
                    })
                    .collect(),
                choice,
                ..Default::default()
            };
        }
        if !cfg!(target_os = "macos") {
            return MacRunnerView::default();
        }
        let choice = self.saved.mac_runner.clone();
        let streamline = std::path::Path::new(choice.streamline_dir.trim());
        MacRunnerView {
            problem: localize_opt(crate::runner::resolve(&choice).err().as_deref()),
            crossover: crate::runner::crossover_wine().is_some(),
            bottles: crate::runner::bottles(),
            found_wine: crate::runner::found_wine().map(|wine| wine.display().to_string()),
            streamline_ok: !choice.streamline_dir.trim().is_empty()
                && crate::streamline::present(streamline, &crate::streamline::needed(false, true))
                    .is_none(),
            choice,
            protons: Vec::new(),
        }
    }

    fn nvidia_view(&self) -> NvidiaView {
        let fetch = self.streamline.lock().unwrap().clone();
        let dir = crate::streamline::default_dir();
        NvidiaView {
            busy: fetch.busy,
            status: localize_opt(fetch.status.as_deref()),
            ready: crate::streamline::missing(&dir, &crate::streamline::needed(true, true))
                .is_none(),
            got_mb: fetch.got >> 20,
            total_mb: fetch.total >> 20,
            dir: dir.display().to_string(),
        }
    }

    fn updater_view(&self) -> UpdaterView {
        let found = || self.updater.release.as_ref().map(|r| r.tag_name.clone());
        let (state, tag, error) = match &self.updater.state {
            UpdaterState::Idle => ("idle", None, None),
            UpdaterState::Checking => ("checking", None, None),
            UpdaterState::Current => ("current", None, None),
            UpdaterState::Available(release) => ("available", Some(release.tag_name.clone()), None),
            UpdaterState::Downloading => ("downloading", found(), None),
            UpdaterState::Downloaded(_) => ("downloaded", found(), None),
            UpdaterState::Failed(error) => ("failed", found(), Some(localize(error))),
            UpdaterState::Limited(until) => (
                "failed",
                found(),
                Some(localize(&updater::limit_message(
                    *until,
                    crate::github::now(),
                ))),
            ),
        };
        let limited_until = match &self.updater.state {
            UpdaterState::Limited(until) => Some(until.saturating_mul(1000)),
            _ => None,
        };
        let (got, total) = self.updater.progress.read();
        UpdaterView {
            state,
            tag,
            error,
            restart_error: localize_opt(self.updater.restart_error.as_deref()),
            releases: updater::RELEASES,
            self_update: updater::SELF_UPDATE,
            got,
            total,
            limited_until,
        }
    }

    pub(crate) fn project_view(&self, p: &Project) -> ProjectView {
        let on_disk = self.installed_on_disk(p);
        let state = match self.state_of(&p.repo) {
            Some(state) => state,
            None if on_disk || self.saved.selected.as_deref() == Some(p.repo.as_str()) => {
                self.check_repo(&self.ctx, p);
                RepoState {
                    checking: true,
                    ..Default::default()
                }
            }
            None => RepoState::default(),
        };
        let installed = state.installed || (state.checking && on_disk);
        let standalone = p.runs_standalone();
        let runnable = !standalone
            || p.archive_exe.is_some()
            || rust_install(&p.repo).is_some_and(|i| i.executable.is_some());
        let key = project_key(&p.repo);
        let sessions = self.saved.play_stats.sessions(&key);
        let build_identity = (installed && sessions.iter().any(|run| run.fps.is_some()))
            .then(|| super::build_identity(p))
            .flatten();
        let stats = self
            .saved
            .play_stats
            .profile(&key, self.saved.include_exact_60_fps);
        let launch = self.saved.project_launch.get(&key);
        let switches = launch.and_then(|l| l.switches.clone());
        let effective = switches
            .clone()
            .unwrap_or_else(|| self.saved.extra_env.clone());
        let script_state = ScriptState {
            ray_tracing: script_preset::enabled(&effective, script_preset::RAY_TRACING),
            probe_rays: script_preset::enabled(&effective, script_preset::PROBE_RAYS),
            hooks: script_preset::enabled(&effective, script_preset::HOOKS),
        };
        let game_dir = std::path::Path::new(self.saved.game_dir.trim());
        let engine = installed
            .then(|| {
                super::native_play::choice(
                    p,
                    game_dir,
                    launch.is_some_and(|l| l.native_engine),
                    &effective,
                    self.card_driver().as_deref(),
                )
            })
            .flatten();
        let native = engine.as_ref().filter(|e| e.native && e.there);
        let shaders_ready = match native {
            Some(engine) => Some(engine.ready),
            None => installed
                .then(|| shaders_ready(p, game_dir, &self.ctx))
                .flatten(),
        };
        let binary = p
            .archive_program()
            .or_else(|| p.local_exe.as_deref().map(PathBuf::from))
            .map(|path| match crate::platform::binary_kind(&path) {
                crate::platform::Binary::Windows => "windows",
                crate::platform::Binary::Native => "native",
                crate::platform::Binary::Script => "script",
                crate::platform::Binary::Unknown => "unknown",
            });
        let kind = if p.archive_exe.is_some() {
            "zip"
        } else if p.local_exe.is_some() {
            "local"
        } else {
            "git"
        };
        let owner = (kind == "git" && !p.repo.contains("://"))
            .then(|| p.repo.split('/').next().unwrap_or_default().to_owned());
        let web = p.web_url();
        let reported = self.reported(p);
        let commit_short = self
            .system
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|system| system.commit_limit_gb)
            .zip(reported.commit_gb)
            .map(|(limit, peak)| crate::system::commit_short(limit, peak));
        ProjectView {
            name: p.name.clone(),
            repo: p.repo.clone(),
            place: super::move_files::port_base(&p.repo).display().to_string(),
            owner,
            gpu: p.gpu.clone(),
            fps: p.fps,
            personal_fps: stats
                .as_ref()
                .and_then(|stats| stats.average_fps)
                .or_else(|| {
                    self.found_program_of(p)
                        .and_then(|exe| found_log_fps(Path::new(exe)))
                }),
            playtime: stats.map(|stats| stats.playtime),
            sessions,
            build_job: self
                .builds
                .get(&p.repo)
                .map(|job| JobView::from(&*job.lock().unwrap())),
            render: p.render,
            verified: p.verified,
            favorite: self.saved.favorites.contains(&key),
            watched: self.saved.watched.contains(&key),
            summary: p.summary.clone(),
            highlights: p.highlights.clone(),
            blockers: p.blockers.clone(),
            branch: p.branch.clone(),
            branch_chosen: self.chosen_branch(&p.repo).is_some(),
            advice: self.advice_for(&p.repo, &effective),
            reported,
            commit_short,
            custom: p.custom,
            kind,
            binary,
            web_url: (kind == "git" && (web.starts_with("https://") || web.starts_with("http://")))
                .then_some(web),
            listing: p.listing.clone(),
            installed,
            checking: state.checking,
            built: state.built.clone(),
            build_identity,
            update: self.update_for(p),
            test: self.test_for(p),
            previous_build: previous::previous_commit(&previous_dir(&p.repo)),
            release: crate::release::read(&target_dir(&p.repo)),
            own_launcher: state.own_launcher.clone(),
            standalone,
            runnable,
            launch_profile: installed
                .then(|| project_exe(p).ok())
                .flatten()
                .and_then(|exe| crate::launch_profile::for_program(&exe))
                .map(|profile| profile.id),
            port_switches: installed
                .then(|| project_exe(p).ok())
                .flatten()
                .filter(|exe| crate::launch_profile::for_program(exe).is_some())
                .and_then(|exe| crate::launch_profile::switches_in(&exe)),
            fast_start_auto: installed.then(|| {
                crate::fast_start::stable(&crate::fast_start::history(&super::project_state(
                    &p.repo,
                )))
            }),
            engine,
            shaders_ready,
            reshade: self.reshade_view(p, installed),
            vicemods: installed
                .then(|| self.vicemods_build_view(p, crate::vicemods_status::cached().as_deref()))
                .flatten(),
            activity: state.activity.as_ref().map(|a| ActivityView {
                updated_ago: localize(&a.updated_ago()),
                updated_when: localize(&a.ago()),
                pending: localize_opt(a.pending_label()),
                new_install: a.new_install,
                last_run: a.last_run.and_then(local_time),
                warm_up: a.warm_up_pending(),
            }),
            launch: LaunchView {
                args: launch.and_then(|l| l.args.clone()),
                switches,
                script_options: launch.and_then(|l| l.script_options),
                script_state,
                selected_preset: launch.and_then(|l| l.selected_preset.clone()),
                graphics: self.saved.graphics_for(&p.repo),
                graphics_override: launch.is_some_and(|l| l.graphics.is_some()),
                keep_game_settings: launch.is_some_and(|l| l.keep_game_settings),
                notes: launch.map(|l| l.notes.clone()).unwrap_or_default(),
            },
            cache_from: if installed {
                self.cache_from(p)
            } else {
                Vec::new()
            },
            story: installed.then(|| super::save_guard::story_status(p)),
        }
    }

    fn reported(&self, p: &Project) -> reported::Reported {
        use std::hash::{Hash, Hasher};
        let texts = || {
            std::iter::once(p.summary.as_str())
                .chain(p.highlights.iter().chain(&p.blockers).map(String::as_str))
        };
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        texts().for_each(|t| t.hash(&mut hasher));
        let key = hasher.finish();
        let mut cache = self.reported_cache.lock().unwrap();
        if let Some((hash, found)) = cache.get(&p.repo) {
            if *hash == key {
                return *found;
            }
        }
        let found = reported::parse(texts());
        cache.insert(p.repo.clone(), (key, found));
        found
    }

    pub(super) fn installed_on_disk(&self, p: &Project) -> bool {
        let mut cache = self.installed_cache.lock().unwrap();
        if let Some((at, installed)) = cache.get(&p.repo) {
            if at.elapsed().as_secs_f32() < 2.0 {
                return *installed;
            }
        }
        let installed = p
            .archive_program()
            .is_some_and(|exe| crate::platform::is_program(&exe))
            || p.local_exe
                .as_deref()
                .is_some_and(|exe| Path::new(exe).is_file())
            || (p.is_git() && project_installed(&p.repo));
        cache.insert(p.repo.clone(), (Instant::now(), installed));
        installed
    }

    fn tick(&mut self) {
        self.updater.poll();
        crate::runner::apply(&self.saved.mac_runner);
        self.apply_all_job_results();
        self.settle_move();
        self.advance_bulk();
        let found = {
            let mut finding = self.finding.lock().unwrap();
            if matches!(*finding, Some(Some(_))) {
                finding.take().flatten()
            } else {
                None
            }
        };
        match found {
            Some(Ok(dir)) => {
                self.saved.game_dir = dir;
                self.files.clear();
                self.find_error = None;
            }
            Some(Err(e)) => self.find_error = Some(e),
            None => {}
        }
        self.check_files();
        let ctx = self.ctx.clone();
        self.auto_check(&ctx);
    }

    pub(super) fn apply_all_job_results(&mut self) {
        let builds: Vec<_> = self.builds.0.values().cloned().collect();
        for job in builds {
            self.apply_job_results(&job);
        }
        self.apply_job_results(&self.job.clone());
    }

    fn apply_job_results(&mut self, job: &Arc<Mutex<Job>>) {
        let (imported, removed, fixed_dir, adjusted, switches, taken_down) = {
            let mut job = job.lock().unwrap();
            (
                job.imported_project.take(),
                job.removed_archive.take(),
                job.fixed_game_dir.take(),
                job.adjusted_graphics.take(),
                job.adjusted_switches.take(),
                job.taken_down.take(),
            )
        };
        if let Some(repo) = taken_down {
            self.taken_down.insert(project_key(&repo));
        }
        if let Some(dir) = fixed_dir {
            self.saved.game_dir = dir;
            self.files.clear();
            self.files_checked = None;
        }
        if let Some((repo, graphics)) = adjusted {
            let launch = self
                .saved
                .project_launch
                .entry(project_key(&repo))
                .or_default();
            launch.graphics = Some(graphics);
        }
        if let Some((repo, pairs)) = switches {
            let launch = self
                .saved
                .project_launch
                .entry(project_key(&repo))
                .or_default();
            launch.switches = Some(merge_switches(
                launch.switches.as_deref().unwrap_or(""),
                &pairs,
            ));
        }
        if let Some(project) = imported {
            self.saved.selected = Some(project.repo.clone());
            self.saved.custom.insert(0, project);
        }
        if let Some(repo) = removed {
            self.saved.custom.retain(|project| project.repo != repo);
            if self.saved.selected.as_deref() == Some(&repo) {
                self.saved.selected = None;
            }
        }
    }
}

impl App {
    fn settle_autoplay(&mut self, custom: &[ProjectView], items: &[ProjectView], busy: bool) {
        let files_ok = self.files_ok();
        let candidates: Vec<(String, Option<u64>)> = custom
            .iter()
            .chain(items)
            .filter(|v| v.installed && v.runnable && (v.standalone || files_ok))
            .map(|v| (v.repo.clone(), super::autoplay::last_run(&v.repo)))
            .collect();
        self.autoplay = match super::autoplay::choose(&candidates) {
            Some(repo) if !busy => super::autoplay::Autoplay::Chosen(repo),
            _ => super::autoplay::Autoplay::Off,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_installed_after_the_list_came_is_remembered_for_a_start_without_the_net() {
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        let p = super::super::test_project();
        let mut item = app.project_view(&p);
        item.installed = false;
        app.keep_what_is_installed(std::slice::from_ref(&item));
        app.kept_synced = true;
        app.keep_what_is_installed(std::slice::from_ref(&item));
        assert!(app.kept_synced);
        item.installed = true;
        app.keep_what_is_installed(std::slice::from_ref(&item));
        assert!(!app.kept_synced);
        app.kept_synced = true;
        app.keep_what_is_installed(&[item]);
        assert!(app.kept_synced);
        app.keep_what_is_installed(&[]);
        assert!(!app.kept_synced);
    }
}
