use crate::notify::Ctx;
use crate::{
    brand, build_activity, build_zip, diagnose, fullscreen, job_log, own_launcher, patches,
    previous, release, rust_project, saves, script_preset, tools, updater,
};
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

mod actions;
pub(crate) mod ahead;
mod autoplay;
pub(crate) use autoplay::plain_start;
mod bulk;
#[cfg(all(test, windows))]
mod bulk_tests;
mod controls_actions;
mod elsewhere_actions;
mod find_actions;
pub(crate) mod move_files;
#[cfg(all(test, windows))]
pub(crate) mod parallel_install_tests;
mod perf_hooks;
pub(crate) use perf_hooks::recover_all as recover_perf_tests;
mod predecessors;
pub(crate) use predecessors::{
    predecessor_game_dirs, predecessor_settings, predecessor_workspaces, BroughtOver,
};
mod native_play;
mod neural_actions;
pub(crate) mod nv_move;
mod presets;
mod reported;
mod reshade_actions;
mod save_guard;
mod save_import;
pub(crate) use save_import::keep_stories;
pub(crate) mod mod_updates;
mod start_fixes;
mod version_pick;
mod vicemods_actions;
mod view;

pub(crate) use actions::{Action, Outcome, SaveChoice};
pub(crate) use view::{LogView, Snapshot};

pub(crate) const EXE_NAME: &str = "game_scarlett_master.exe";
const REQUIRED: &[&str] = &[
    EXE_NAME,
    "MicrosoftGame.Config",
    "common.rpf",
    "data.rpf",
    "levels.rpf",
    "script.rpf",
    "shaders.rpf",
    "textures.rpf",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Listing {
    pub id: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub activity: Option<crate::activity_api::BuildInfo>,
    pub nuked: Option<String>,
    #[serde(default)]
    pub mirror: Option<String>,
    pub tier: Option<String>,
    pub stars: Option<u64>,
    pub commits7d: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Project {
    #[serde(default)]
    pub listing: Listing,
    name: String,
    repo: String,
    branch: Option<String>,
    gpu: Vec<String>,
    fps: Option<f64>,
    render: Option<f64>,
    verified: bool,
    summary: String,
    custom: bool,
    #[serde(default)]
    local_exe: Option<String>,
    #[serde(default)]
    archive_exe: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    download: Option<String>,
    #[serde(default)]
    highlights: Vec<String>,
    #[serde(default)]
    blockers: Vec<String>,
}

impl Project {
    fn is_git(&self) -> bool {
        self.local_exe.is_none() && self.archive_exe.is_none()
    }

    fn is_source_archive(&self) -> bool {
        self.repo.starts_with("archive://") && self.is_git()
    }

    fn archive_program(&self) -> Option<PathBuf> {
        self.archive_exe
            .as_ref()
            .map(|exe| repo_dir(&self.repo).join(exe))
    }

    fn runs_standalone(&self) -> bool {
        self.archive_exe
            .as_deref()
            .is_some_and(|exe| !build_zip::is_victory(exe))
            || rust_install(&self.repo).is_some_and(|install| !install.victory)
    }

    fn off_github(&self) -> bool {
        release::home(&self.repo).is_none()
            && (self.listing.nuked.is_some() || self.listing.mirror.is_some())
    }

    fn other_home(&self) -> Option<String> {
        release::home(&self.repo).or_else(|| self.listing.mirror.clone())
    }

    fn web_url(&self) -> String {
        if let Some(home) = self.other_home() {
            return home;
        }
        if self.repo.contains("://") {
            repo_link_parts(&self.repo).0.to_owned()
        } else {
            format!("https://github.com/{}", self.repo)
        }
    }

    fn clone_url(&self) -> String {
        if let Some(home) = self.other_home() {
            return home;
        }
        if self.repo.contains("://") {
            repo_link_parts(&self.repo).0.to_owned()
        } else {
            format!("https://github.com/{}.git", self.repo)
        }
    }

    fn subdir(&self) -> Option<&str> {
        repo_link_parts(&self.repo).1
    }
}

fn repo_link_parts(repo: &str) -> (&str, Option<&str>) {
    match repo.split_once('#') {
        Some((url, folder)) if repo.contains("://") && !folder.is_empty() => (url, Some(folder)),
        _ => (repo, None),
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Saved {
    game_dir: String,
    proxy_url: String,
    fix_8gb: bool,
    bright_shadows: bool,
    defaults_set: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) auto_tune_off: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) fast_shaders_off: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) read_ahead_off: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) prepare_after_update: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) start_hold_off: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) play_mode_off: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) share_reports: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) build_from_source: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) console_chosen: bool,
    fsr_dll: Option<String>,
    mac_runner: crate::runner::Choice,
    fullscreen: bool,
    output: OutputResolution,
    memory: MemorySaver,
    runtime: crate::launch_profile::Options,
    install_dir: String,
    cache_dir: String,
    saves_dir: String,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    port_places: std::collections::BTreeMap<String, String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    last_place: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    open_move: Option<move_files::OpenMove>,
    later: Vec<(String, String)>,
    branches: Vec<(String, String)>,
    selected: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    favorites: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    watched: Vec<String>,
    custom: Vec<Project>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    kept: Vec<Project>,
    series_s: bool,
    render_scale: f32,
    extra_env: String,
    gpu_filter: usize,
    show_nuked: bool,
    list_sort: usize,
    list_tier: usize,
    spec_ram_gb: Option<f64>,
    spec_vram_gb: Option<f64>,
    warm_before_play: bool,
    play_on_open: bool,
    ingame_bar: bool,
    pub(crate) quit_on_close: bool,
    manual_updates: bool,
    quit_hotkey: crate::quit_hotkey::Setting,
    warm_pipelines: bool,
    launch_args: String,
    project_launch: std::collections::BTreeMap<String, ProjectLaunch>,
    launch_presets: Vec<LaunchPreset>,
    play_stats: crate::play_stats::History,
    include_exact_60_fps: bool,
    notice_accepted: u32,
    skip_update_warning: bool,
    agent_access: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    developer_mode: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    keep_log_history: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    verbose_builds: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    diagnostics_builds: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    agent_runner_on: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    agent_runner_agent: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    agent_runner_auto_approve: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    harness_on: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) discord_presence_off: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(crate) discord_show: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    never_ask_share: bool,
    controller_keys_on: bool,
    controller_key_bindings: std::collections::BTreeMap<String, u16>,
    ps_pads_on: bool,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    vicemods_presets: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    found_programs: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) found_elsewhere: Vec<crate::elsewhere::Spot>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    elsewhere_ignored: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cache_offers_declined: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) kits_elsewhere: Vec<crate::elsewhere::KitFrom>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) imported_from: Vec<crate::elsewhere::Imported>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    declined_games: Vec<String>,
    acknowledged: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    trusted: Vec<String>,
    pub(crate) language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    brought_over: Option<BroughtOver>,
}

impl Saved {
    pub(crate) fn developer(&self) -> bool {
        self.developer_mode || self.agent_access
    }

    pub(crate) fn agent_gates_changed(&mut self) {
        if !(self.developer() && self.agent_access) {
            self.agent_runner_auto_approve = false;
        }
        crate::agent_runner::set_auto_approve(crate::agent_runner::auto_approves(
            self.agent_runner_auto_approve,
            self.developer(),
            self.agent_access,
        ));
    }

    pub(crate) fn proxy_url(&self) -> &str {
        &self.proxy_url
    }

    pub(crate) fn chosen_dirs(&self) -> Vec<String> {
        [
            &self.install_dir,
            &self.cache_dir,
            &self.saves_dir,
            &self.game_dir,
            &self.last_place,
        ]
        .into_iter()
        .chain(self.port_places.values())
        .cloned()
        .collect()
    }
}

pub(crate) const NOTICE_VERSION: u32 = 2;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct LaunchPreset {
    name: String,
    args: String,
    switches: Option<String>,
    #[serde(default)]
    script_options: Option<script_preset::Options>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    projects: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    repo_script: Option<String>,
}

impl LaunchPreset {
    fn apply(&self, launch: &mut ProjectLaunch) {
        launch.args = Some(self.args.clone());
        if let Some(switches) = &self.switches {
            launch.switches = Some(switches.clone());
            launch.script_options = self.script_options;
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ProjectLaunch {
    args: Option<String>,
    switches: Option<String>,
    script_options: Option<script_preset::Options>,
    selected_preset: Option<String>,
    preset_choice_confirmed: bool,
    confirmed_repo_script: Option<String>,
    graphics: Option<GraphicsSettings>,
    notes: String,
    #[serde(default)]
    keep_game_settings: bool,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    addons: std::collections::BTreeMap<String, crate::addons::Applied>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    controls_preset: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    native_engine: bool,
}

impl ProjectLaunch {
    fn has_confirmed_preset(&self) -> bool {
        self.preset_choice_confirmed
            || self.selected_preset.is_some()
            || self.confirmed_repo_script.is_some()
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct GraphicsSettings {
    series_s: bool,
    render_scale: f32,
    fix_8gb: bool,
    bright_shadows: bool,
    fullscreen: bool,
    #[serde(default)]
    output: OutputResolution,
    #[serde(default)]
    memory: MemorySaver,
    #[serde(default)]
    runtime: crate::launch_profile::Options,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum MemorySaver {
    #[default]
    Normal,
    Light,
    VeryLight,
}

impl MemorySaver {
    fn switches(self) -> &'static [(&'static str, &'static str)] {
        const LIGHT: &[(&str, &str)] = &[
            ("LIBRARY_IDLE_MS", "15000"),
            ("SNAPSHOT_POOL_MB", "128"),
            ("EXACT_TRIM", "1"),
            ("DSTORAGE_RAM_ACCOUNTING", "1"),
            ("SCRATCH_SPARE_MB", "32"),
            ("POOL_IDLE_BLOCKS", "2"),
            ("STAGING_SPARES", "2"),
            ("STAGING_PACK", "1"),
            ("TILE_IDLE_RELEASE", "1"),
            ("WINDOW_IDLE_MS", "2500"),
            ("SEND_SPARE_MB", "32"),
        ];
        const VERY_LIGHT: &[(&str, &str)] = &[
            ("LIBRARY_IDLE_MS", "15000"),
            ("SNAPSHOT_POOL_MB", "128"),
            ("EXACT_TRIM", "1"),
            ("DSTORAGE_RAM_ACCOUNTING", "1"),
            ("SCRATCH_SPARE_MB", "32"),
            ("POOL_IDLE_BLOCKS", "2"),
            ("STAGING_SPARES", "2"),
            ("STAGING_PACK", "1"),
            ("TILE_IDLE_RELEASE", "1"),
            ("WINDOW_IDLE_MS", "1500"),
            ("SEND_SPARE_MB", "16"),
            ("DYNAMIC_SLOTS", "262144"),
            ("TEXTURE_STAGE_MB", "64"),
            ("CARD_BUFFERS_MB", "128"),
            ("TEXTURE_MAX_DIM", "512"),
            ("TEXTURE_MAX_DIM_AUX", "256"),
            ("TEXTURE_PRESSURE_CAP", "1"),
            ("CARD_WINDOWS_MB", "0"),
        ];
        match self {
            Self::Normal => &[],
            Self::Light => LIGHT,
            Self::VeryLight => VERY_LIGHT,
        }
    }

    fn lines(self) -> String {
        self.switches()
            .iter()
            .flat_map(|(name, value)| {
                crate::script_preset::SWITCH_PREFIXES
                    .iter()
                    .map(move |prefix| format!("\n{prefix}{name}={value}"))
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) enum OutputResolution {
    #[default]
    Default,
    P720,
    P936,
    P1080,
    P1440,
    P2160,
    Screen,
}

impl OutputResolution {
    fn dimensions(self) -> Option<String> {
        match self {
            Self::Default => None,
            Self::P720 => Some("1280x720".into()),
            Self::P936 => Some("1664x936".into()),
            Self::P1080 => Some("1920x1080".into()),
            Self::P1440 => Some("2560x1440".into()),
            Self::P2160 => Some("3840x2160".into()),
            Self::Screen => {
                let (width, height) = screen_16_9(crate::platform::primary_screen());
                Some(format!("{width}x{height}"))
            }
        }
    }

    fn height(self) -> Option<u32> {
        let size = self.dimensions()?;
        size.split_once('x')?.1.parse().ok()
    }
}

fn screen_16_9(screen: Option<(u32, u32)>) -> (u32, u32) {
    let Some((width, height)) = screen.filter(|(w, h)| *w > 0 && *h > 0) else {
        return (1920, 1080);
    };
    let mut out = ((height as f64 * 16.0 / 9.0).round() as u32, height);
    if out.0 > width {
        out = (width, (width as f64 * 9.0 / 16.0).round() as u32);
    }
    (out.0 & !1, out.1 & !1)
}

#[cfg(test)]
#[test]
fn screen_output_fits_the_screen_height_at_16_9() {
    assert_eq!(screen_16_9(Some((1920, 1080))), (1920, 1080));
    assert_eq!(screen_16_9(Some((5120, 1440))), (2560, 1440));
    assert_eq!(screen_16_9(Some((3440, 1440))), (2560, 1440));
    assert_eq!(screen_16_9(Some((1920, 1200))), (1920, 1080));
    assert_eq!(screen_16_9(Some((1366, 768))), (1364, 768));
    assert_eq!(screen_16_9(None), (1920, 1080));
}

#[cfg(test)]
#[test]
fn the_memory_saver_sets_each_switch_under_both_names() {
    assert!(MemorySaver::Normal.lines().is_empty());
    let light = MemorySaver::Light.lines();
    assert!(light.contains("\nVICTORY_EXACT_TRIM=1") && light.contains("\nKLBF_EXACT_TRIM=1"));
    assert!(!light.contains("POOL_BLOCK_MB"));
    assert!(!light.contains("TEXTURE_MAX_DIM"));
    let very = MemorySaver::VeryLight.lines();
    assert!(
        very.contains("\nVICTORY_TEXTURE_MAX_DIM=512")
            && very.contains("\nKLBF_WINDOW_IDLE_MS=1500")
    );
    assert!(MemorySaver::Light < MemorySaver::VeryLight);
}

impl Saved {
    fn default_graphics(&self) -> GraphicsSettings {
        GraphicsSettings {
            series_s: self.series_s,
            render_scale: self.render_scale,
            fix_8gb: self.fix_8gb,
            bright_shadows: self.bright_shadows,
            fullscreen: self.fullscreen,
            output: self.output,
            memory: self.memory,
            runtime: self.runtime,
        }
    }

    fn set_default_graphics(&mut self, graphics: GraphicsSettings) {
        self.series_s = graphics.series_s;
        self.render_scale = graphics.render_scale;
        self.fix_8gb = graphics.fix_8gb;
        self.bright_shadows = graphics.bright_shadows;
        self.fullscreen = graphics.fullscreen;
        self.output = graphics.output;
        self.memory = graphics.memory;
        self.runtime = graphics.runtime;
    }

    fn graphics_for(&self, repo: &str) -> GraphicsSettings {
        self.project_launch
            .get(&project_key(repo))
            .and_then(|project| project.graphics)
            .unwrap_or_else(|| self.default_graphics())
    }

    fn move_stray_title_args(&mut self) {
        let defaults = self.default_graphics();
        for launch in self.project_launch.values_mut() {
            let Some(args) = launch.args.as_deref() else {
                continue;
            };
            let words = split_args(args);
            let end = words.iter().position(|w| w == "--").unwrap_or(words.len());
            let stray = |word: &str| crate::launch_profile::title_arg(word);
            if !words[..end].iter().any(|word| stray(word)) {
                continue;
            }
            let kept: Vec<String> = words
                .iter()
                .enumerate()
                .filter(|(at, word)| *at >= end || !stray(word))
                .map(|(_, word)| {
                    if word.is_empty() || word.contains(char::is_whitespace) {
                        format!("\"{word}\"")
                    } else {
                        word.clone()
                    }
                })
                .collect();
            launch.args = (!kept.is_empty()).then(|| kept.join(" "));
            let graphics = launch.graphics.unwrap_or(defaults);
            if !graphics.runtime.skip_intro {
                let mut graphics = graphics;
                graphics.runtime.skip_intro = true;
                launch.graphics = Some(graphics);
            }
        }
    }

    fn launch_overrides(&self, repo: &str) -> (Vec<String>, String) {
        let graphics = self.graphics_for(repo);
        let project = self.project_launch.get(&project_key(repo));
        let args = project
            .and_then(|p| p.args.as_deref())
            .unwrap_or(&self.launch_args);
        let switches = project.and_then(|p| p.switches.as_deref());
        let mut extra = switches.map_or_else(|| self.extra_env.clone(), |_| String::new());
        if graphics.fix_8gb {
            extra.push_str("\nVICTORY_TEXTURE_DROP_MIPS=2\nVICTORY_NULL_COLOR=grey");
        }
        if graphics.bright_shadows {
            extra.push_str("\nVICTORY_AMBIENT=0.6");
        }
        extra.push_str(&graphics.memory.lines());
        if let Some(switches) = switches {
            extra.push('\n');
            extra.push_str(switches);
        }
        (split_args(args), extra)
    }

    fn script_switches(&self, repo: &str) -> bool {
        let key = project_key(repo);
        let Some(launch) = self.project_launch.get(&key) else {
            return false;
        };
        let Some(name) = launch.selected_preset.as_deref() else {
            return false;
        };
        launch.switches.is_some()
            && self.launch_presets.iter().any(|preset| {
                preset.name == name
                    && preset.repo_script.is_some()
                    && preset.projects.contains(&key)
                    && preset.switches == launch.switches
            })
    }
}

#[cfg(test)]
#[test]
fn switches_from_the_projects_own_script_are_told_from_the_players() {
    let mut saved = Saved::default();
    let preset = LaunchPreset {
        name: "play".into(),
        args: String::new(),
        switches: Some("VICTORY_ASYNC_SUBMIT=1".into()),
        script_options: Some(script_preset::Options::default()),
        projects: Vec::new(),
        repo_script: Some("play".into()),
    };
    let mut launch = ProjectLaunch::default();
    presets::apply_to_profile(
        &mut saved.launch_presets,
        &mut launch,
        "owner/revictory",
        preset,
    )
    .unwrap();
    saved
        .project_launch
        .insert("owner/revictory".into(), launch);
    assert!(saved.script_switches("owner/revictory"));
    assert!(!saved.script_switches("owner/other"));
    saved
        .project_launch
        .get_mut("owner/revictory")
        .unwrap()
        .switches = Some("VICTORY_ASYNC_SUBMIT=1\nVICTORY_EXPERIMENT=1".into());
    assert!(!saved.script_switches("owner/revictory"));
}

#[cfg(test)]
#[test]
fn default_graphics_round_trip_and_respect_project_overrides() {
    let mut saved: Saved = serde_json::from_str(r#"{"fullscreen":true}"#).unwrap();
    assert_eq!(saved.default_graphics().output, OutputResolution::Default);
    assert!(saved.default_graphics().fullscreen);
    let mut graphics = saved.default_graphics();
    graphics.series_s = true;
    graphics.render_scale = 0.75;
    graphics.fix_8gb = true;
    graphics.bright_shadows = true;
    graphics.fullscreen = false;

    let mut local = graphics;
    local.output = OutputResolution::P720;
    saved.project_launch.insert(
        "owner/custom".into(),
        ProjectLaunch {
            graphics: Some(local),
            ..ProjectLaunch::default()
        },
    );

    for output in [
        OutputResolution::P720,
        OutputResolution::P936,
        OutputResolution::P1080,
        OutputResolution::P1440,
        OutputResolution::P2160,
        OutputResolution::Default,
    ] {
        graphics.output = output;
        saved.set_default_graphics(graphics);
        assert!(saved.default_graphics() == graphics);
        let json = serde_json::to_string(&saved).unwrap();
        saved = serde_json::from_str(&json).unwrap();
        assert!(saved.default_graphics() == graphics);
        assert!(saved.graphics_for("owner/inherited") == graphics);
        assert!(saved.graphics_for("Owner/Custom") == local);
    }

    saved
        .project_launch
        .get_mut("owner/custom")
        .unwrap()
        .graphics = None;
    assert!(saved.graphics_for("owner/custom") == graphics);
}

#[cfg(test)]
#[test]
fn a_skip_intro_argument_written_before_the_separator_becomes_the_skip_intro_setting() {
    let mut saved = Saved::default();
    saved.runtime.skip_intro = false;
    let with = |args: &str| ProjectLaunch {
        args: Some(args.into()),
        ..ProjectLaunch::default()
    };
    saved
        .project_launch
        .insert("a/only".into(), with("-skipToIIS"));
    saved
        .project_launch
        .insert("a/more".into(), with("--fast \"C:/My Games/x\" -skipToIIS"));
    saved
        .project_launch
        .insert("a/after".into(), with("--fast -- -skipToIIS"));
    saved.project_launch.insert("a/none".into(), with("--fast"));
    saved.move_stray_title_args();
    let launch = |repo: &str| &saved.project_launch[repo];
    assert_eq!(launch("a/only").args, None);
    assert!(launch("a/only").graphics.unwrap().runtime.skip_intro);
    assert_eq!(
        launch("a/more").args.as_deref(),
        Some("--fast \"C:/My Games/x\"")
    );
    assert_eq!(
        split_args(launch("a/more").args.as_deref().unwrap()),
        ["--fast", "C:/My Games/x"]
    );
    assert_eq!(
        launch("a/after").args.as_deref(),
        Some("--fast -- -skipToIIS")
    );
    assert!(launch("a/after").graphics.is_none());
    assert_eq!(launch("a/none").args.as_deref(), Some("--fast"));
    let mut kept = Saved::default();
    kept.runtime.skip_intro = true;
    kept.project_launch
        .insert("a/only".into(), with("-skipToIIS"));
    kept.move_stray_title_args();
    assert_eq!(kept.project_launch["a/only"].args, None);
    assert!(kept.project_launch["a/only"].graphics.is_none());
}

#[cfg(test)]
#[test]
fn the_game_program_must_start_like_a_windows_program() {
    let root = std::env::temp_dir().join(format!("vl-game-magic-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    assert!(
        game_program_problem(&root).is_none(),
        "a missing file is not this check's"
    );
    std::fs::write(root.join(EXE_NAME), b"PKzip archive").unwrap();
    let problem = game_program_problem(&root).expect("a zip under the game's name");
    assert!(problem.contains("not a Windows program"));
    std::fs::write(root.join(EXE_NAME), b"MZ\x90\x00").unwrap();
    assert!(game_program_problem(&root).is_none());
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(test)]
#[test]
fn keeping_the_game_settings_leaves_the_render_variables_unset() {
    let root = std::env::temp_dir().join(format!("vl-keep-f1-{}", std::process::id()));
    let mut launch = test_launch(root.clone());
    launch.series_s = true;
    launch.output = OutputResolution::P1080;
    let project = test_project();
    let names = |launch: &Launch| {
        let mut c = Command::new("victory");
        victory_env(&mut c, &project, launch);
        c.get_envs()
            .map(|(key, _)| key.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
    };
    assert!(names(&launch)
        .iter()
        .any(|key| key == "VICTORY_RENDER_SCALE"));
    launch.keep_game_settings = true;
    let kept = names(&launch);
    assert!(!kept.iter().any(|key| key == "VICTORY_RENDER_SCALE"
        || key == "VICTORY_OUTPUT"
        || key == "VICTORY_OWN_UPSCALER"));
}

#[cfg(test)]
#[test]
fn a_repo_with_no_rust_source_says_so() {
    let root = std::env::temp_dir().join(format!("vl-no-cargo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("program.exe"), b"MZ").unwrap();
    let error = cargo_workspace(&root).unwrap_err();
    assert!(error.contains("no Rust source"), "{error}");
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(test)]
#[test]
fn a_chosen_branch_must_be_a_plain_git_branch_name() {
    for good in [
        "dev",
        "main",
        "feat/auto-vram",
        "release-1.2",
        "v2026.11.27",
    ] {
        assert!(valid_branch(good), "{good}");
    }
    for bad in [
        "", "-x", "a..b", "a//b", "/a", "a/", "a.lock", "a b", "a;rm", "a$b", "x.", "é",
    ] {
        assert!(!valid_branch(bad), "{bad}");
    }
}

#[cfg(test)]
#[test]
fn a_program_without_victory_symbols_is_not_a_victory_fork() {
    let root = std::env::temp_dir().join(format!("vl-fork-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let plain = root.join("game.exe");
    std::fs::write(&plain, b"MZ\x90\x00 no symbols").unwrap();
    assert!(!is_victory_fork(&plain));
    let symbols = root.join("fork.exe");
    std::fs::write(&symbols, b"MZ\x90\x00D3D12SDKVersion\0D3D12SDKPath\0").unwrap();
    assert!(!is_victory_fork(&symbols));
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(test)]
#[test]
fn project_launch_overrides_are_independent_and_can_be_empty() {
    let mut saved = Saved {
        launch_args: "--strict".into(),
        extra_env: "VICTORY_GLOBAL=1".into(),
        ..Saved::default()
    };
    saved.project_launch.insert(
        "owner/test".into(),
        ProjectLaunch {
            args: Some(String::new()),
            switches: None,
            ..ProjectLaunch::default()
        },
    );
    assert_eq!(
        saved.launch_overrides("Owner/Test"),
        (Vec::new(), "VICTORY_GLOBAL=1".into())
    );
    saved.project_launch.get_mut("owner/test").unwrap().switches = Some("VICTORY_LOCAL=1".into());
    assert_eq!(
        saved.launch_overrides("owner/test"),
        (Vec::new(), "\nVICTORY_LOCAL=1".into())
    );
    assert_eq!(
        saved.launch_overrides("owner/other"),
        (vec!["--strict".into()], "VICTORY_GLOBAL=1".into())
    );
    let mut graphics = saved.default_graphics();
    graphics.series_s = true;
    graphics.render_scale = 0.5;
    graphics.fix_8gb = true;
    graphics.fullscreen = true;
    saved.project_launch.get_mut("owner/test").unwrap().graphics = Some(graphics);
    assert!(saved.graphics_for("Owner/Test").fullscreen);
    assert!(!saved.graphics_for("owner/other").fullscreen);
    assert!(saved
        .launch_overrides("owner/test")
        .1
        .contains("VICTORY_TEXTURE_DROP_MIPS=2"));
    assert!(!saved
        .launch_overrides("owner/other")
        .1
        .contains("VICTORY_TEXTURE_DROP_MIPS"));
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Problem {
    pub group: &'static str,
    pub fix: Option<&'static str>,
    pub during: &'static str,
    pub detail: Option<String>,
}

#[derive(Default)]
pub(crate) struct Job {
    running: bool,
    moving: bool,
    benchmark: bool,
    dev_run: bool,
    dev_live: Option<crate::dev_run::LiveLog>,
    harness: Option<Arc<crate::harness::Live>>,
    harness_verdict: Option<(crate::harness::Verdict, Option<PathBuf>)>,
    play_stats: Option<crate::play_stats::History>,
    session: Option<crate::play_stats::Session>,
    telemetry: Option<crate::telemetry::Observer>,
    generation: u64,
    repo: Option<String>,
    stage: String,
    progress: crate::progress::Tracker,
    in_game_prep: bool,
    live: crate::live_stats::Live,
    collapse_steps: bool,
    settings_before: Option<(crate::auto_tune::Guard, String)>,
    hold: crate::start_hold::Signals,
    log: Vec<String>,
    log_head: Vec<String>,
    omitted_log_lines: usize,
    own_lines: std::collections::HashSet<String>,
    perf: Option<crate::perf_check::Recorder>,
    imported_project: Option<Project>,
    removed_archive: Option<String>,
    taken_down: Option<String>,
    import_error: Option<String>,
    failed: bool,
    pid: Option<u32>,
    stoppable: bool,
    stopped: bool,
    ended_by_launcher: bool,
    launch_env: Vec<(String, String)>,
    launch_args: Vec<String>,
    native_menu: Option<String>,
    through_runner: bool,
    last_log: Vec<String>,
    problem: Option<Problem>,
    fixed_game_dir: Option<String>,
    adjusted_graphics: Option<(String, GraphicsSettings)>,
    adjusted_switches: Option<(String, Vec<(String, String)>)>,
    story_blocked: Option<(String, String)>,
    again: Option<Arc<dyn Fn(u32) + Send + Sync>>,
    playing_since: Option<u64>,
    closing_since: Option<Instant>,
    copies: Option<Arc<save_guard::PlayCopies>>,
    native: Option<native_play::Run>,
}

#[derive(Clone)]
struct Launch {
    game_dir: PathBuf,
    fsr_dll: Option<PathBuf>,
    metalfx: Option<PathBuf>,
    series_s: bool,
    scale: f32,
    output: OutputResolution,
    extra: String,
    use_script_defaults: bool,
    foxhound_preset: bool,
    script_switches: bool,
    keep_game_settings: bool,
    fullscreen: bool,
    warm_first: bool,
    pipelines: bool,
    ingame_bar: bool,
    start_hold: bool,
    play_mode: bool,
    quit_hotkey: crate::quit_hotkey::Setting,
    vicemods_preset: Option<String>,
    args: Vec<String>,
    program_args: Vec<String>,
    graphics: GraphicsSettings,
    gpu_vendor: Option<&'static str>,
    hardware: crate::known_problems::Hardware,
    vram_gb: Option<f64>,
    log_history: bool,
    verbose: bool,
    diagnostics: bool,
    found_exe: Option<PathBuf>,
    found_keys: crate::elsewhere::Keys,
    keys_elsewhere: crate::elsewhere::Keys,
    auto: Option<crate::auto_tune::Facts>,
    console_auto: bool,
    fast_shaders: bool,
    read_ahead: bool,
    ready_builds: bool,
    share_reports: Option<Vec<String>>,
    dlss_guard: Option<crate::auto_tune::Guard>,
    nvidia_files: bool,
    compiler_runs_out: bool,
    controls_preset: bool,
    native: bool,
    driver: Option<String>,
}

const FILES_RECHECK: std::time::Duration = std::time::Duration::from_secs(3);

const WARM_FILES: &[&str] = &[
    "shaders.rpf",
    EXE_NAME,
    "XboxBvhBuilder.dll",
    "amd_fidelityfx_upscaler_xbox.dll",
];

fn split_args(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    for ch in s.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn two_lists_join_and_fill_each_other() {
        let mut a = super::listed_project("skuza-oss/vodka");
        a.listing.stars = None;
        let mut b = super::listed_project("skuza-oss/vodka");
        b.listing.stars = Some(900);
        b.fps = Some(33.9);
        let c = super::listed_project("Androtim/MiniXS");
        let merged = super::merge_lists(vec![a], vec![b, c]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].listing.stars, Some(900));
        assert_eq!(merged[0].fps, Some(33.9));
        assert_eq!(merged[1].repo, "Androtim/MiniXS");
    }

    use super::split_args;

    #[test]
    fn f1_menu_lines_are_the_switches_that_apply_at_the_next_play() {
        let text = "VICTORY_DLSS=1\nVICTORY_DLSS_MODE=quality\nnot a switch\nvictory_lower=1\nVICTORY_FRAMEGEN_X=2\n";
        assert_eq!(
            super::f1_menu_switches(text),
            vec![
                ("VICTORY_DLSS".to_string(), "1".to_string()),
                ("VICTORY_DLSS_MODE".to_string(), "quality".to_string()),
                ("VICTORY_FRAMEGEN_X".to_string(), "2".to_string()),
            ]
        );
    }

    #[test]
    fn rtx_generation_reads_the_card_name_as_neptune_does() {
        use super::rtx_generation;
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 4060"), 40);
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 5090"), 50);
        assert_eq!(rtx_generation("NVIDIA GeForce RTX 3050 Ti"), 30);
        assert_eq!(rtx_generation("NVIDIA GeForce GTX 1080"), 0);
        assert_eq!(rtx_generation("RTX 4060x"), 0);
        assert_eq!(rtx_generation("AMD Radeon RX 7900 XT"), 0);
    }

    #[test]
    fn streamline_switches_are_set_only_where_neptune_would_set_them() {
        use super::streamline_switches;
        let rtx40 = [(Some("nvidia"), "NVIDIA GeForce RTX 4060".to_string())];
        let menu = |text: &str| super::f1_menu_switches(text);
        let dir = std::env::temp_dir().join(format!("vl-streamline-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        let dlss = menu("VICTORY_DLSS=1\nVICTORY_DLSS_MODE=quality\n");
        let (env, notes) = streamline_switches(&dlss, "", &rtx40, true, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes
                .iter()
                .any(|n| n.contains("sl.interposer.dll is not in")),
            "{notes:?}"
        );

        let files = crate::streamline::needed(true, true);
        for file in &files {
            std::fs::write(dir.join(file), b"").unwrap();
        }
        crate::streamline::record_for_tests(&dir, &files);
        let (env, _) = streamline_switches(&dlss, "", &rtx40, true, true, false, &dir);
        assert!(env.contains(&("VICTORY_DLSS".to_string(), "1".to_string())));
        assert!(env.contains(&("VICTORY_DLSS_MODE".to_string(), "quality".to_string())));
        assert!(env.iter().any(|(name, _)| name == "VICTORY_STREAMLINE_DIR"));
        assert!(!env.iter().any(|(name, _)| name == "VICTORY_FRAMEGEN"));

        let frames = menu("VICTORY_FRAMEGEN=1\nVICTORY_FRAMEGEN_X=3\n");
        let (env, notes) = streamline_switches(&frames, "", &rtx40, true, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes.iter().any(|n| n.contains("Extra draw threads")),
            "{notes:?}"
        );

        let (env, notes) =
            streamline_switches(&frames, "VICTORY_THIN=1", &rtx40, true, true, false, &dir);
        assert!(env.contains(&("VICTORY_FRAMEGEN".to_string(), "1".to_string())));
        assert!(env.contains(&("VICTORY_FRAMEGEN_X".to_string(), "2".to_string())));
        assert!(
            notes
                .iter()
                .any(|n| n.contains("more than 2x needs an RTX 50")),
            "{notes:?}"
        );

        let amd = [(Some("amd"), "AMD Radeon RX 7900 XT".to_string())];
        let (env, notes) = streamline_switches(&dlss, "", &amd, true, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes.iter().any(|n| n.contains("no NVIDIA RTX card")),
            "{notes:?}"
        );
        let (env, _) =
            streamline_switches(&dlss, "VICTORY_DLSS=0", &rtx40, true, true, false, &dir);
        assert!(env.is_empty());
        for refused in [
            "VICTORY_STREAMLINE_DIR=/\\203.0.113.5\\s",
            "VICTORY_STREAMLINE_DIR=\\\\203.0.113.5\\s",
        ] {
            let (env, _) = streamline_switches(&dlss, refused, &rtx40, true, true, false, &dir);
            assert!(
                env.contains(&(
                    "VICTORY_STREAMLINE_DIR".to_string(),
                    dir.display().to_string()
                )),
                "{refused}: {env:?}"
            );
        }

        let off = menu("VICTORY_DLSS=0\nVICTORY_FRAMEGEN=0\n");
        let (env, notes) = streamline_switches(&off, "", &rtx40, true, true, false, &dir);
        assert!(env.is_empty() && notes.is_empty());

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn dlss_runs_through_metalfx_on_a_mac_with_the_players_own_files() {
        use super::streamline_switches;
        let apple = [(Some("apple"), "Apple M5 (Unified Memory)".to_string())];
        let menu = |text: &str| super::f1_menu_switches(text);
        let dir = std::env::temp_dir().join(format!("vl-metalfx-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let dlss = menu("VICTORY_DLSS=1\nVICTORY_DLSS_MODE=balanced\nVICTORY_FRAMEGEN=1\n");

        let (env, notes) = streamline_switches(&dlss, "", &apple, false, true, false, &dir);
        assert!(env.is_empty());
        assert!(
            notes.iter().any(|n| n.contains("checked on Windows only")),
            "{notes:?}"
        );

        let (env, notes) = streamline_switches(&dlss, "", &apple, false, true, true, &dir);
        assert!(env.is_empty());
        assert!(notes.iter().any(|n| n.contains("is not in")), "{notes:?}");

        for file in crate::streamline::needed(false, true) {
            std::fs::write(dir.join(file), b"").unwrap();
        }
        let (env, notes) = streamline_switches(&dlss, "", &apple, false, true, true, &dir);
        assert!(env.contains(&("VICTORY_DLSS".to_string(), "1".to_string())));
        assert!(env.contains(&("VICTORY_DLSS_MODE".to_string(), "balanced".to_string())));
        assert!(!env.iter().any(|(name, _)| name == "VICTORY_FRAMEGEN"));
        assert!(
            notes
                .iter()
                .any(|n| n.contains("frame generation does not run through MetalFX")),
            "{notes:?}"
        );
        assert!(
            notes
                .iter()
                .any(|n| n.contains("through MetalFX, with the Streamline files")),
            "{notes:?}"
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn launch_arguments_split_at_spaces_and_keep_quotes_together() {
        assert_eq!(split_args(""), Vec::<String>::new());
        assert_eq!(split_args("  --strict   "), ["--strict"]);
        assert_eq!(
            split_args("--strict -- -windowed"),
            ["--strict", "--", "-windowed"]
        );
        assert_eq!(
            split_args(r#"-- -name "two words" """#),
            ["--", "-name", "two words", ""]
        );
    }
}

type ProjectsSlot = Arc<Mutex<Option<Result<Vec<Project>, String>>>>;
type FindingSlot = Arc<Mutex<Option<Option<Result<String, String>>>>>;

pub(crate) struct App {
    pub(crate) saved: Saved,
    pub(crate) updater: updater::Updater,
    pub(crate) streamline: crate::streamline::Shared,
    pub(crate) reshade: crate::reshade::Shared,
    projects: ProjectsSlot,
    pub(crate) job: Arc<Mutex<Job>>,
    builds: ProjectBuilds,
    next_generation: u64,
    play_without_mods: Option<String>,
    pub(crate) bulk: Option<bulk::Bulk>,
    files: Vec<(&'static str, bool)>,
    files_for: String,
    pub(crate) pending_move: Option<move_files::PendingMove>,
    turns: move_files::Turns,
    healing: Arc<std::sync::atomic::AtomicBool>,
    empty: bool,
    unplugged: bool,
    files_checked: Option<Instant>,
    kept_synced: bool,
    kept_for: Vec<String>,
    finding: FindingSlot,
    repos: Arc<Mutex<std::collections::HashMap<String, RepoState>>>,
    last_auto_check: Option<Instant>,
    mod_updates: Arc<Mutex<Vec<mod_updates::ModUpdate>>>,
    started: Instant,
    pub(crate) find_error: Option<String>,
    pub(crate) ctx: Ctx,
    installed_cache: Arc<Mutex<std::collections::HashMap<String, (Instant, bool)>>>,
    reported_cache: Mutex<std::collections::HashMap<String, (u64, reported::Reported)>>,
    pub(crate) system: Arc<Mutex<Option<crate::system::SystemInfo>>>,
    pub(crate) system_languages: Vec<String>,
    taken_down: std::collections::BTreeSet<String>,
    pub(crate) autoplay: autoplay::Autoplay,
    first_start: bool,
    game_offer: Option<crate::elsewhere::GameOffer>,
}

#[derive(Default)]
struct ProjectBuilds(std::collections::BTreeMap<String, Arc<Mutex<Job>>>);

impl ProjectBuilds {
    fn key(repo: &str) -> String {
        slug(repo).to_ascii_lowercase()
    }

    fn get(&self, repo: &str) -> Option<&Arc<Mutex<Job>>> {
        self.0.get(&Self::key(repo))
    }

    fn start(&mut self, repo: &str, generation: u64) -> Option<Arc<Mutex<Job>>> {
        if self
            .get(repo)
            .is_some_and(|job| job.lock().unwrap().running)
        {
            return None;
        }
        let job = Arc::new(Mutex::new(Job {
            running: true,
            generation,
            repo: Some(repo.to_owned()),
            ..Job::default()
        }));
        self.0.insert(Self::key(repo), job.clone());
        Some(job)
    }

    fn running(&self) -> usize {
        self.0
            .values()
            .filter(|job| job.lock().unwrap().running)
            .count()
    }
}

#[test]
fn parallel_builds_reserve_each_install_folder_and_keep_separate_logs() {
    let mut builds = ProjectBuilds::default();
    let first = builds.start("owner/example", 1).unwrap();
    let second = builds.start("owner/other", 2).unwrap();
    assert!(builds.start("Owner/EXAMPLE", 3).is_none());
    first.lock().unwrap().log.push("first".into());
    second.lock().unwrap().log.push("second".into());
    assert_eq!(builds.running(), 2);
    assert_eq!(
        builds.get("owner/example").unwrap().lock().unwrap().log,
        ["first"]
    );
    assert_eq!(
        builds.get("owner/other").unwrap().lock().unwrap().log,
        ["second"]
    );
    first.lock().unwrap().running = false;
    assert_eq!(builds.running(), 1);
    assert!(builds.start("owner/example", 3).is_some());
}

const AUTO_CHECK_SECS: f64 = 15.0 * 60.0;

#[derive(Clone, Default)]
pub(crate) struct RepoState {
    checking: bool,
    installed: bool,
    built: Option<String>,
    remote: Option<String>,
    test: Option<String>,
    wrong_file: bool,
    unreachable: bool,
    activity: Option<build_activity::BuildActivity>,
    own_launcher: Option<OwnLauncher>,
}

impl RepoState {
    fn offered(mut self, repo: Option<String>) -> RepoState {
        let Some(repo) = repo else {
            return self;
        };
        match release::offered(&repo, self.built.as_deref()) {
            Ok(offer) => {
                self.remote = offer
                    .tag
                    .map(|tag| same_version_as(self.built.as_deref(), tag));
                self.test = offer.test;
            }
            Err(error) => self.unreachable = error != release::TAKEN_DOWN,
        }
        self
    }

    fn keeping(mut self, before: Option<&RepoState>) -> RepoState {
        if let Some(before) = before.filter(|b| self.unreachable && b.built == self.built) {
            self.remote = self.remote.or_else(|| before.remote.clone());
            self.test = self.test.or_else(|| before.test.clone());
            self.own_launcher = self.own_launcher.or_else(|| before.own_launcher.clone());
        }
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct OwnLauncher {
    pub name: String,
    pub ready: bool,
}

#[derive(Clone, PartialEq)]
pub(crate) enum Kind {
    Install,
    Play(saves::LaunchSave),
    Uninstall,
    Warm,
    Fix,
    ClearCache,
    Rollback,
    DevRun,
    Harness(Box<crate::harness::Scenario>),
    Benchmark(Box<crate::virage::Request>),
    OwnLauncher,
    ShaderHeap,
    NvCache,
    TakeCache {
        from: PathBuf,
        program: PathBuf,
        how: start_fixes::How,
    },
}

pub(crate) fn valid_branch(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 200
        && !name.starts_with(['-', '/'])
        && !name.ends_with(['/', '.'])
        && !name.ends_with(".lock")
        && !name.contains("..")
        && !name.contains("//")
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._/-".contains(&byte))
}

fn mark(list: &mut Vec<String>, repo: &str, on: bool) {
    let key = project_key(repo);
    list.retain(|marked| *marked != key);
    if on {
        list.push(key);
    }
}

#[test]
fn a_mark_is_kept_once_whatever_the_case_of_its_repo() {
    let mut favorites = Vec::new();
    mark(&mut favorites, "Owner/Build", true);
    mark(&mut favorites, "owner/build", true);
    mark(&mut favorites, "https://example.com/A.git", true);
    assert_eq!(favorites, ["owner/build", "https://example.com/A.git"]);
    mark(&mut favorites, "OWNER/build", false);
    mark(&mut favorites, "owner/unknown", false);
    assert_eq!(favorites, ["https://example.com/A.git"]);
    let saved: Saved = serde_json::from_str("{}").unwrap();
    assert!(saved.favorites.is_empty() && saved.watched.is_empty());
    assert_eq!(saved.quit_hotkey.to_string(), "Alt+F4");
    let json = serde_json::to_string(&saved).unwrap();
    assert!(
        !json.contains("favorites") && !json.contains("watched"),
        "{json}"
    );
}

fn project_key(repo: &str) -> String {
    if repo.contains("://") {
        repo.to_owned()
    } else {
        repo.to_ascii_lowercase()
    }
}

pub(crate) fn slug(repo: &str) -> String {
    if repo.contains("://") {
        let hash = ring::digest::digest(&ring::digest::SHA256, repo.as_bytes());
        let hex: String = hash.as_ref()[..16]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        return format!("git-{hex}");
    }
    let plain = !repo.contains("..")
        && repo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./".contains(c));
    if !plain {
        let hash = ring::digest::digest(&ring::digest::SHA256, repo.as_bytes());
        let hex: String = hash.as_ref()[..16]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        return format!("repo-{hex}");
    }
    repo.replace('/', "_")
}

#[cfg(test)]
#[test]
fn list_names_never_reach_outside_the_workspace() {
    assert_eq!(
        feed_repo(r"x/y/..\..\..\..\..\Documents").as_deref(),
        Some("x/y")
    );
    assert_eq!(feed_repo("x/.."), None);
    assert_eq!(slug("Owner/Project.js"), "Owner_Project.js");
    for odd in [r"x/..\..\Documents", "x/../../Documents", "x/y:z", r"x\y"] {
        let s = slug(odd);
        assert!(s.starts_with("repo-"), "{odd} -> {s}");
        assert!(!s.contains(".."));
    }
}

pub(crate) fn vicemods_build_id(repo: &str) -> String {
    let id = slug(repo).to_ascii_lowercase();
    let plain = (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b));
    if plain {
        return id;
    }
    let hash = ring::digest::digest(&ring::digest::SHA256, project_key(repo).as_bytes());
    let hex: String = hash.as_ref()[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("b-{hex}")
}

#[derive(Serialize, Deserialize)]
struct RustInstall {
    executable: Option<PathBuf>,
    #[serde(default)]
    victory: bool,
}

fn rust_install_file(repo: &str) -> PathBuf {
    target_dir(repo).join("mandyhub-rust.json")
}

fn record_rust_install(repo: &str, install: &RustInstall) -> Result<(), String> {
    let marker = rust_install_file(repo);
    let temporary = marker.with_extension("tmp");
    let record = serde_json::to_vec(install).map_err(|error| error.to_string())?;
    std::fs::write(&temporary, record)
        .and_then(|_| std::fs::rename(&temporary, &marker))
        .map_err(|error| format!("Could not record the installed Rust project: {error}"))
}

fn rust_install(repo: &str) -> Option<RustInstall> {
    serde_json::from_slice(&std::fs::read(rust_install_file(repo)).ok()?).ok()
}

fn project_installed(repo: &str) -> bool {
    match rust_install(repo) {
        Some(install) => install
            .executable
            .is_none_or(|exe| target_dir(repo).join(exe).is_file()),
        None => built_exe(repo).is_file(),
    }
}
fn repo_dir(repo: &str) -> PathBuf {
    move_files::port_base(repo).join("repos").join(slug(repo))
}
fn target_dir(repo: &str) -> PathBuf {
    move_files::port_base(repo).join("target").join(slug(repo))
}

fn place_build_outputs(job: &Arc<Mutex<Job>>, p: &Project) {
    if !p.is_git()
        || release::read(&target_dir(&p.repo)).is_some_and(|r| r.kind != release::Kind::Repo)
    {
        return;
    }
    let root = repo_dir(&p.repo);
    let Ok(workspace) = cargo_workspace(&root) else {
        return;
    };
    let line =
        match rust_project::place_build_outputs(&workspace.join("target"), &target_dir(&p.repo)) {
            Ok(names) if names.is_empty() => return,
            Ok(names) => format!(
                "Put the build's {} folder beside its program's target folder.",
                names.join(", ")
            ),
            Err(error) => {
                format!("Could not put the build's own files beside its program: {error}")
            }
        };
    job.lock().unwrap().log.push(line);
}
pub(crate) fn reshade_dir(p: &Project) -> Option<PathBuf> {
    if !cfg!(windows) {
        return None;
    }
    let exe = project_exe(p).ok()?;
    crate::launch_profile::for_program(&exe)?;
    exe.parent().map(Path::to_path_buf)
}

pub(crate) fn reshade_store(repo: &str) -> PathBuf {
    target_dir(repo).join("reshade")
}

fn follow_reshade(job: &Arc<Mutex<Job>>, p: &Project) {
    let Some(dir) = reshade_dir(p) else {
        return;
    };
    if let Some(line) = crate::reshade::follow(&dir, &reshade_store(&p.repo)) {
        job.lock().unwrap().log.push(line);
    }
}

fn built_exe(repo: &str) -> PathBuf {
    let dir = repo_dir(repo);
    let workspace = cargo_workspace(&dir).unwrap_or_else(|_| dir.clone());
    let target = target_dir(repo);
    let executable = victory_program(&target.join(detect_build_profile(&workspace)));
    let previous = victory_program(&target.join("release"));
    if workspace != dir && !executable.is_file() && previous.is_file() {
        return previous;
    }
    executable
}

fn victory_program(dir: &Path) -> PathBuf {
    let native = dir.join(crate::platform::exe_name("victory"));
    if native.is_file() {
        return native;
    }
    #[cfg(not(windows))]
    {
        let windows = dir.join("victory.exe");
        if windows.is_file() {
            return windows;
        }
    }
    native
}

fn cargo_workspace(repo: &Path) -> Result<PathBuf, String> {
    if repo.join("Cargo.toml").is_file() {
        return Ok(repo.to_owned());
    }
    let candidates = nested_workspaces(repo)?;
    match candidates.as_slice() {
        [workspace] => Ok(workspace.clone()),
        [] => Err(format!(
            "No Cargo.toml found at {} or one folder down. The launcher builds Rust source only. This repo has no Rust source, so it cannot be built here: it may ship ready-made programs instead. Ask its maker for the source.",
            repo.display()
        )),
        _ => Err(format!("Multiple nested Cargo projects found in {}. Put a workspace manifest at the repository root.", repo.display())),
    }
}

fn nested_workspaces(repo: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(repo)
        .map_err(|error| format!("Could not inspect {}: {error}", repo.display()))?;
    let mut nested = Vec::new();
    let mut victory = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|error| format!("Could not inspect {}: {error}", repo.display()))?;
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) && path.join("Cargo.toml").is_file() {
            if path.join("apps/victory/Cargo.toml").is_file() {
                victory.push(path.clone());
            }
            nested.push(path);
        }
    }
    let mut out = if victory.is_empty() { nested } else { victory };
    out.sort();
    Ok(out)
}

fn pick_flavour(repo: &Path, gpu_vendor: Option<&str>) -> Result<Option<String>, String> {
    if repo.join("Cargo.toml").is_file() {
        return Ok(None);
    }
    let candidates = nested_workspaces(repo)?;
    if candidates.len() < 2 {
        return Ok(None);
    }
    let names: Vec<String> = candidates
        .iter()
        .filter_map(|path| path.file_name()?.to_str().map(str::to_owned))
        .collect();
    let words: &[&str] = match gpu_vendor {
        Some("nvidia") => &["nvidia", "geforce", "rtx"],
        Some("amd") => &["amd", "radeon"],
        Some("intel") => &["intel", "arc"],
        _ => &[],
    };
    let fits = |name: &str| {
        name.to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|part| words.contains(&part))
    };
    let matching: Vec<&String> = names.iter().filter(|name| fits(name)).collect();
    match matching.as_slice() {
        [one] => Ok(Some((*one).clone())),
        _ => Err(format!(
            "This repo has one folder per version ({}), and none is clearly for this PC's graphics card. Add the link to the folder you want instead, for example the repo's link followed by /src/branch/main/{} on Codeberg or /tree/main/{} on GitHub.",
            names.join(", "),
            names[0],
            names[0]
        )),
    }
}

#[cfg(test)]
#[test]
fn picks_the_flavour_for_the_graphics_card() {
    let root = std::env::temp_dir().join(format!("vilauncher-flavours-{}", std::process::id()));
    for folder in ["Whiplash-NVIDIA", "Whiplash-AMD"] {
        std::fs::create_dir_all(root.join(folder).join("apps/victory")).unwrap();
        std::fs::write(root.join(folder).join("Cargo.toml"), "").unwrap();
        std::fs::write(root.join(folder).join("apps/victory/Cargo.toml"), "").unwrap();
    }
    std::fs::create_dir_all(root.join("Whiplash-Launcher")).unwrap();
    assert_eq!(
        pick_flavour(&root, Some("nvidia")).unwrap().as_deref(),
        Some("Whiplash-NVIDIA")
    );
    assert_eq!(
        pick_flavour(&root, Some("amd")).unwrap().as_deref(),
        Some("Whiplash-AMD")
    );
    assert!(pick_flavour(&root, Some("intel")).is_err());
    assert!(pick_flavour(&root, None).is_err());
    std::fs::remove_dir_all(root.join("Whiplash-AMD")).unwrap();
    assert_eq!(pick_flavour(&root, Some("amd")).unwrap(), None);
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(test)]
#[test]
fn finds_a_unique_nested_victory_workspace_and_prefers_the_root() {
    let root = std::env::temp_dir().join(format!("vilauncher-workspace-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let nested = root.join("cool_fox");
    std::fs::create_dir_all(nested.join("apps/victory")).unwrap();
    std::fs::write(nested.join("Cargo.toml"), "[profile.diag]").unwrap();
    std::fs::write(nested.join("apps/victory/Cargo.toml"), "").unwrap();
    assert_eq!(cargo_workspace(&root).unwrap(), nested);
    assert_eq!(detect_build_profile(&nested), "release");
    let other = root.join("other");
    std::fs::create_dir_all(other.join("apps/victory")).unwrap();
    std::fs::write(other.join("Cargo.toml"), "").unwrap();
    std::fs::write(other.join("apps/victory/Cargo.toml"), "").unwrap();
    assert!(cargo_workspace(&root).is_err());
    std::fs::write(root.join("Cargo.toml"), "").unwrap();
    assert_eq!(cargo_workspace(&root).unwrap(), root);
    std::fs::remove_dir_all(root).unwrap();
}

fn documented_scarlet_script(root: &Path) -> Option<&'static str> {
    let readme = std::fs::read_to_string(root.join("README.md"))
        .ok()?
        .to_ascii_lowercase()
        .replace('/', "\\");
    if !readme
        .lines()
        .any(|line| line.trim() == "cargo build --release --bin victory")
    {
        return None;
    }
    ["scarlet-fps", "play-3070"].into_iter().find(|stem| {
        let argument = format!(".\\scripts\\{stem}.ps1");
        root.join("scripts").join(format!("{stem}.ps1")).is_file()
            && readme.lines().any(|line| {
                let mut words = line.split_whitespace();
                matches!(words.next(), Some("powershell" | "powershell.exe" | "pwsh"))
                    && words.any(|word| word.trim_matches(['"', '\'']) == argument)
            })
    })
}

const DIAGNOSTICS_PROFILE: &str = "diag";

fn has_diagnostics_build(workspace: &Path, metadata: &serde_json::Value) -> bool {
    let profile = std::fs::read_to_string(workspace.join("Cargo.toml"))
        .is_ok_and(|text| text.lines().any(|line| line.trim() == "[profile.diag]"));
    profile && diagnostics_feature(metadata)
}

fn diagnostics_feature(metadata: &serde_json::Value) -> bool {
    metadata["packages"].as_array().is_some_and(|packages| {
        packages.iter().any(|package| {
            package["name"] == "victory" && package["features"].get("diagnostics").is_some()
        })
    })
}

#[test]
fn a_diagnostics_build_needs_the_victory_feature() {
    let with =
        serde_json::json!({"packages": [{"name": "victory", "features": {"diagnostics": []}}]});
    let other =
        serde_json::json!({"packages": [{"name": "tool", "features": {"diagnostics": []}}]});
    assert!(diagnostics_feature(&with));
    assert!(!diagnostics_feature(&other));
    assert!(!diagnostics_feature(&serde_json::json!({})));
}

fn detect_build_profile(repo_dir: &Path) -> &'static str {
    let _ = repo_dir;
    "release"
}

fn detect_launch_env(repo_dir: &Path) -> Vec<(String, String)> {
    let script = repo_dir.join("scripts").join("play.ps1");
    let Ok(text) = std::fs::read_to_string(&script) else {
        return Vec::new();
    };
    script_preset::default_settings(&text)
}
fn built_file(repo: &str) -> PathBuf {
    target_dir(repo).join("built-from.txt")
}

fn previous_dir(repo: &str) -> PathBuf {
    move_files::port_base(repo)
        .join("previous")
        .join(slug(repo))
}

fn kept_dir(repo: &str) -> PathBuf {
    move_files::port_base(repo).join("kept").join(slug(repo))
}

impl App {
    pub(crate) fn dvr_port(
        &self,
        repo: &str,
    ) -> Result<Option<crate::dvr_mod_install::Port>, String> {
        let p = self.project(repo)?;
        Ok(self.dvr_port_of(&p))
    }

    pub(crate) fn dvr_port_of(&self, p: &Project) -> Option<crate::dvr_mod_install::Port> {
        dev_program(p)
            .and_then(crate::dvr_mod_install::Port::from_program)
            .map(|mut port| {
                port.mods = self.found_keys_of(&p.repo, Some(&port.exe)).mods;
                let game = PathBuf::from(self.saved.game_dir.trim());
                port.game = game.is_absolute().then_some(game);
                port.reshade = reshade_dir(p);
                port.reshade_ready = port.reshade.as_ref().is_some_and(|dir| {
                    crate::reshade::state(dir, &reshade_store(&p.repo)).installed
                });
                port.version = installed_version(&p.repo);
                port.nvidia = self.has_nvidia_card();
                let mods =
                    crate::dvr_mod_install::spot_mods(&self.saved.found_elsewhere, &port.exe);
                port.with_found_mods(mods)
            })
    }
}

pub(crate) fn dev_program(p: &Project) -> Option<PathBuf> {
    p.local_exe
        .as_ref()
        .map(PathBuf::from)
        .filter(|exe| exe.is_file())
        .map(runtime_not_front_end)
        .or_else(|| standalone_program(p).ok())
        .or_else(|| Some(installed_exe(&p.repo)))
        .filter(|exe| exe.is_file())
        .map(|exe| crate::platform::program_for(&exe).0)
}

fn installed_exe(repo: &str) -> PathBuf {
    match rust_install(repo).and_then(|install| install.executable) {
        Some(exe) => target_dir(repo).join(exe),
        None => built_exe(repo),
    }
}

fn remote_head(p: &Project) -> Option<String> {
    let url = p.clone_url();
    let mut c = tools::git();
    c.args(["ls-remote", "--"]).arg(&url);
    match &p.branch {
        Some(b) => c.arg(format!("refs/heads/{b}")),
        None => c.arg("HEAD"),
    };
    hide_window(&mut c);
    let out = c.output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_whitespace()
        .next()
        .filter(|hash| {
            matches!(hash.len(), 40 | 64) && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .map(str::to_string)
}

fn repo_state(p: &Project) -> RepoState {
    let mut state = repo_state_of_build(p);
    let covered = || {
        project_exe(p).is_ok_and(|exe| {
            crate::launch_profile::for_program(&exe).is_some_and(|profile| profile.id == "mandy")
        })
    };
    if state.installed && !covered() {
        state.own_launcher = own_launcher_of(p);
    }
    state
}

fn launcher_name(file: &str) -> String {
    let stem = Path::new(file)
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let cut = stem
        .find(['-', '_', ' '])
        .filter(|at| stem[..*at].to_ascii_lowercase().contains("launcher"));
    cut.map_or(stem.clone(), |at| stem[..at].to_owned())
}

fn own_launcher_of(p: &Project) -> Option<OwnLauncher> {
    let target = target_dir(&p.repo);
    let play = project_exe(p).ok();
    if let Some(program) = own_launcher::installed(&target, play.as_deref()) {
        let name = program.file_name()?.to_string_lossy().into_owned();
        return Some(OwnLauncher {
            name: launcher_name(&name),
            ready: true,
        });
    }
    if p.off_github() || p.local_exe.is_some() {
        return None;
    }
    let repo = release::published_at(&p.repo)?;
    let installed_from = release::read(&target).map(|record| record.asset);
    let latest = release::latest_with(&repo, |assets| {
        own_launcher::in_release(assets, installed_from.as_deref()).is_some()
    })
    .ok()
    .flatten()?;
    let asset = own_launcher::in_release(&latest.assets, installed_from.as_deref())?;
    Some(OwnLauncher {
        name: launcher_name(&asset.name),
        ready: false,
    })
}

fn open_own_launcher(job: &Arc<Mutex<Job>>, ctx: &Ctx, p: &Project) -> Result<(), String> {
    let target = target_dir(&p.repo);
    let play = project_exe(p).ok();
    let say = |line: String| job.lock().unwrap().log.push(line);
    let mut program = own_launcher::installed(&target, play.as_deref());
    let online = (!p.off_github() && p.local_exe.is_none())
        .then(|| release::published_at(&p.repo))
        .flatten();
    if let Some(repo) = online {
        let installed_from = release::read(&target).map(|record| record.asset);
        match release::latest_with(&repo, |assets| {
            own_launcher::in_release(assets, installed_from.as_deref()).is_some()
        }) {
            Ok(Some(latest)) => {
                let asset = own_launcher::in_release(&latest.assets, installed_from.as_deref());
                let stale = own_launcher::fetched_tag(&target).is_some_and(|tag| tag != latest.tag);
                if let Some(asset) = asset.filter(|_| program.is_none() || stale) {
                    stage(job, ctx, msg_str!("Downloading the project's own launcher"));
                    say(format!(
                        "Getting {} from release {}.",
                        asset.name, latest.tag
                    ));
                    let beside = play
                        .as_deref()
                        .and_then(Path::parent)
                        .map_or_else(|| target.clone(), Path::to_path_buf);
                    program = Some(own_launcher::fetch(
                        &with_known_sum(job, &latest, asset),
                        &latest.tag,
                        &target,
                        &beside,
                        &say,
                    )?);
                }
            }
            Ok(None) => {}
            Err(error) if program.is_some() => {
                say(format!("Could not look at its release: {error}"))
            }
            Err(error) => return Err(error),
        }
    }
    let program = program
        .ok_or_else(|| String::from(msg_str!("This project has no launcher of its own.")))?;
    stage(job, ctx, msg_str!("Opening the project's own launcher"));
    let (exe, dir) = crate::platform::program_for(&program);
    let mut command = Command::new(&exe);
    command.current_dir(dir.unwrap_or_else(|| {
        program
            .parent()
            .map_or_else(|| target.clone(), Path::to_path_buf)
    }));
    crate::runner::adapt(&mut command);
    say(format!("Opening {}.", program.display()));
    match command.spawn() {
        Ok(_) => Ok(()),
        Err(error) if crate::platform::needs_elevation(&error) => {
            say(format!(
                "{} asks for administrator rights: opening it through Windows' administrator prompt.",
                program.display()
            ));
            start_elevated_detached(command, launcher_name(&program.to_string_lossy()))
        }
        Err(error) => Err(crate::elevation::blocked_start(&error, &shown_name(&exe))
            .unwrap_or_else(|| format!("Could not open {}: {error}", program.display()))),
    }
}

fn shown_name(program: &Path) -> String {
    program
        .file_name()
        .unwrap_or(program.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn start_elevated_detached(command: Command, name: String) -> Result<(), String> {
    crate::elevation::start_detached(command, move |not| elevated_not_started(not, &name))
}

fn elevated_not_started(not: crate::elevation::NotRun, name: &str) -> String {
    match not {
        crate::elevation::NotRun::Refused => msg!("{name} needs administrator rights, and Windows' prompt was answered No, so it was not started. Open it again and choose Yes to start it."),
        crate::elevation::NotRun::Failed(error) => {
            format!("could not start {name} as administrator: {error}")
        }
        blocked => blocked.say(name),
    }
}

fn repo_state_of_build(p: &Project) -> RepoState {
    if let Some(exe) = p.archive_program() {
        return RepoState {
            installed: crate::platform::is_program(&exe),
            activity: build_activity::BuildActivity::read(&target_dir(&p.repo)),
            ..RepoState::default()
        };
    }
    if let Some(exe) = &p.local_exe {
        let installed = Path::new(exe).is_file();
        let version = installed
            .then(|| crate::found_update::version_of(Path::new(exe)))
            .flatten();
        let repo = version
            .as_ref()
            .filter(|_| !p.off_github() && p.listing.nuked.is_none())
            .and_then(|_| release::published_at(&p.repo));
        return RepoState {
            installed,
            built: Some(version.unwrap_or_else(|| "local".into())),
            ..RepoState::default()
        }
        .offered(repo);
    }
    if let Some(record) =
        release::read(&target_dir(&p.repo)).filter(|r| r.kind != release::Kind::Repo)
    {
        let built = std::fs::read_to_string(built_file(&p.repo))
            .ok()
            .map(|s| s.trim().to_string());
        let state = RepoState {
            installed: project_installed(&p.repo),
            built,
            activity: build_activity::BuildActivity::read(&target_dir(&p.repo)),
            ..RepoState::default()
        };
        return match &record.source {
            _ if p.off_github() => state,
            Some(source) => {
                let remote = crate::download::current_tag(source);
                RepoState {
                    unreachable: remote.is_none(),
                    remote,
                    ..state
                }
            }
            None => {
                let repo = release::published_at(&p.repo);
                let wrong_file = repo.as_deref().is_some_and(|repo| {
                    release::took_another_file(repo, &record.tag, &record.asset)
                });
                RepoState {
                    wrong_file,
                    ..state.offered(repo)
                }
            }
        };
    }
    let looked = !(p.is_source_archive() || p.listing.nuked.is_some() || is_download(p));
    let remote = looked.then(|| remote_head(p)).flatten();
    RepoState {
        installed: project_installed(&p.repo),
        built: std::fs::read_to_string(built_file(&p.repo))
            .ok()
            .map(|s| s.trim().to_string()),
        unreachable: looked && remote.is_none(),
        remote,
        activity: build_activity::BuildActivity::read(&target_dir(&p.repo)),
        ..RepoState::default()
    }
}

const TAKEN_DOWN_NOTE: &str = "Its repository was taken down after a DMCA notice.";

fn mark_taken_down(projects: &mut [Project], gone: &std::collections::BTreeSet<String>) {
    for p in projects {
        if p.listing.nuked.is_none()
            && p.other_home().is_none()
            && gone.contains(&project_key(&p.repo))
        {
            p.listing.nuked = Some(TAKEN_DOWN_NOTE.into());
        }
    }
}

const REMOVED_NOTE: &str = "Removed from the project list. The installed copy is kept.";

fn keep_installed(
    previous: &[Project],
    list: &[Project],
    installed: impl Fn(&str) -> bool,
) -> Vec<Project> {
    let mut kept: Vec<Project> = list
        .iter()
        .filter(|p| installed(&p.repo))
        .cloned()
        .collect();
    for old in previous {
        let key = project_key(&old.repo);
        let listed = list.iter().any(|p| project_key(&p.repo) == key);
        let already = kept.iter().any(|k| project_key(&k.repo) == key);
        if listed || already || !installed(&old.repo) {
            continue;
        }
        let mut gone = old.clone();
        if gone.listing.nuked.is_none() {
            gone.listing.nuked = Some(REMOVED_NOTE.into());
        }
        kept.push(gone);
    }
    kept
}

fn normalize_dir(s: &str) -> PathBuf {
    let t = s.trim().trim_matches('"').trim();
    let p = PathBuf::from(t);
    if p.is_file() {
        p.parent().map(Path::to_path_buf).unwrap_or(p)
    } else {
        p
    }
}

fn find_game_in(dir: &Path, depth: u32) -> Option<PathBuf> {
    find_game_where(dir, depth, &|_| true)
}

fn find_game_where(dir: &Path, depth: u32, accept: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    walk_for_game(dir, depth, accept, &[])
}

fn walk_for_game(
    dir: &Path,
    depth: u32,
    accept: &dyn Fn(&Path) -> bool,
    skip_folders: &[PathBuf],
) -> Option<PathBuf> {
    if dir.join(EXE_NAME).is_file() && accept(dir) {
        return Some(dir.to_path_buf());
    }
    if depth == 0 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().to_lowercase();
        let skip = [
            "windows",
            "program files",
            "program files (x86)",
            "programdata",
            "appdata",
            "library",
            "system",
            "private",
            "applications",
            "volumes",
        ];
        if name.starts_with('$') || name.starts_with('.') || skip.contains(&name.as_str()) {
            continue;
        }
        if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            let path = e.path();
            if skip_folders.iter().any(|done| same_folder(done, &path)) {
                continue;
            }
            if let Some(found) = walk_for_game(&path, depth - 1, accept, skip_folders) {
                return Some(found);
            }
        }
    }
    None
}

const GAME_SEARCH_DEPTH: u32 = 4;

fn game_search_places(chosen: &Path, home: Option<PathBuf>, roots: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut places: Vec<PathBuf> = Vec::new();
    for place in home.into_iter().chain(roots) {
        if place.as_os_str().is_empty()
            || same_folder(&place, chosen)
            || places.iter().any(|known| same_folder(known, &place))
        {
            continue;
        }
        places.push(place);
    }
    places
}

fn same_folder(a: &Path, b: &Path) -> bool {
    fn text(path: &Path) -> Option<String> {
        let text = path.to_string_lossy();
        if text.is_empty() {
            return None;
        }
        let trimmed = text.trim_end_matches(['\\', '/']);
        let trimmed = if trimmed.is_empty() {
            &text[..1]
        } else {
            trimmed
        };
        Some(if cfg!(windows) {
            trimmed.to_lowercase()
        } else {
            trimmed.to_string()
        })
    }
    matches!((text(a), text(b)), (Some(a), Some(b)) if a == b)
}

struct GameSearch {
    complete: Option<PathBuf>,
    partial: Option<(PathBuf, Vec<&'static str>)>,
}

fn search_for_game(chosen: &Path, places: &[PathBuf]) -> GameSearch {
    let partial = std::cell::RefCell::new(None);
    let complete = |dir: &Path| {
        let missing = missing_game_files(dir);
        if missing.is_empty() {
            return true;
        }
        partial
            .borrow_mut()
            .get_or_insert_with(|| (dir.to_path_buf(), missing));
        false
    };
    let mut found = None;
    let mut walked: Vec<PathBuf> = Vec::new();
    if chosen.is_dir() {
        found = find_game_where(chosen, 3, &complete);
        walked.push(chosen.to_path_buf());
    }
    if found.is_none() {
        found = find_moved_game(chosen).filter(|dir| complete(dir));
    }
    for place in places {
        if found.is_some() {
            break;
        }
        found = walk_for_game(place, GAME_SEARCH_DEPTH, &complete, &walked);
        walked.push(place.clone());
    }
    GameSearch {
        complete: found,
        partial: partial.into_inner(),
    }
}

fn listed_places(places: &[PathBuf]) -> String {
    places
        .iter()
        .map(|place| place.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

fn folder_tail(saved: &Path) -> Option<PathBuf> {
    let tail: PathBuf = saved
        .components()
        .skip_while(|c| matches!(c, Component::Prefix(_) | Component::RootDir))
        .collect();
    (!tail.as_os_str().is_empty()).then_some(tail)
}

fn find_moved_game(saved: &Path) -> Option<PathBuf> {
    let tail = folder_tail(saved)?;
    crate::platform::moved_folder_candidates(saved, &tail)
        .into_iter()
        .find(|candidate| candidate.join(EXE_NAME).is_file())
}

fn drive_connected(dir: &Path) -> bool {
    crate::platform::drive_connected(dir)
}

fn search_drives() -> Result<String, String> {
    let places = game_search_places(
        Path::new(""),
        crate::platform::home_folder(),
        crate::platform::game_search_roots(),
    );
    let search = search_for_game(Path::new(""), &places);
    match search.complete.or(search.partial.map(|(dir, _)| dir)) {
        Some(found) => Ok(found.display().to_string()),
        None => Err(msg_str!(
            "The game was not found on any drive. Choose its folder with Browse."
        )
        .into()),
    }
}

pub(crate) fn workspace() -> PathBuf {
    INSTALL_DIR
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(default_workspace)
}

pub(crate) fn default_workspace() -> PathBuf {
    brand::local_base().join(brand::FOLDER)
}

static INSTALL_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

fn set_install_dir(dir: &str) {
    let d = dir.trim();
    *INSTALL_DIR.lock().unwrap() = (!d.is_empty()).then(|| PathBuf::from(d));
}

static CACHE_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static SAVES_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static FOUND_DATA: Mutex<std::collections::BTreeMap<String, PathBuf>> =
    Mutex::new(std::collections::BTreeMap::new());
static FOUND_CACHE: Mutex<std::collections::BTreeMap<String, PathBuf>> =
    Mutex::new(std::collections::BTreeMap::new());

fn set_cache_dir(dir: &str) {
    let d = dir.trim();
    *CACHE_DIR.lock().unwrap() = (!d.is_empty()).then(|| PathBuf::from(d));
}

fn set_saves_dir(dir: &str) {
    let d = dir.trim();
    *SAVES_DIR.lock().unwrap() = (!d.is_empty()).then(|| PathBuf::from(d));
}

#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub(crate) struct OfflineFolder {
    pub what: &'static str,
    pub path: String,
    pub drive: String,
}

pub(crate) fn drive_label(dir: &Path) -> String {
    let mut parts = dir.components();
    match parts.next() {
        Some(std::path::Component::Prefix(prefix)) => {
            prefix.as_os_str().to_string_lossy().into_owned()
        }
        Some(std::path::Component::RootDir) => match (parts.next(), parts.next()) {
            (Some(volumes), Some(volume)) if volumes.as_os_str() == "Volumes" => {
                volume.as_os_str().to_string_lossy().into_owned()
            }
            _ => dir.display().to_string(),
        },
        _ => dir.display().to_string(),
    }
}

impl Saved {
    pub(crate) fn offline_folders(&self) -> Vec<OfflineFolder> {
        [
            ("install", &self.install_dir),
            ("cache", &self.cache_dir),
            ("saves", &self.saves_dir),
            ("game", &self.game_dir),
        ]
        .into_iter()
        .filter(|(_, dir)| !dir.trim().is_empty())
        .map(|(what, dir)| (what, PathBuf::from(dir.trim())))
        .filter(|(_, dir)| !drive_connected(dir))
        .map(|(what, dir)| OfflineFolder {
            what,
            drive: drive_label(&dir),
            path: dir.display().to_string(),
        })
        .collect()
    }

    pub(crate) fn offline_block(&self) -> Option<String> {
        let offline = self.offline_folders();
        let first = offline.iter().find(|f| f.what != "game")?;
        Some(match first.what {
            "install" => msg!("The drive with your install folder ({drive}) is not connected. Plug it in, or choose another install folder in Settings › Storage.", drive = first.drive),
            "cache" => msg!("The drive with your shader cache folder ({drive}) is not connected. Plug it in, or choose another cache folder in Settings › Storage.", drive = first.drive),
            _ => msg!("The drive with your saves folder ({drive}) is not connected. Plug it in, or choose another saves folder in Settings › Storage.", drive = first.drive),
        })
    }
}

#[test]
fn drive_labels_name_the_drive() {
    if cfg!(windows) {
        assert_eq!(drive_label(Path::new(r"D:\DVR Launcher")), "D:");
    }
    assert_eq!(drive_label(Path::new("/Volumes/SSD/VIL")), "SSD");
    assert_eq!(drive_label(Path::new("/home/me/VIL")), "/home/me/VIL");
}

fn fast_start_for(
    p: &Project,
    game_dir: &str,
    switches: &str,
    job: &Arc<Mutex<Job>>,
) -> Option<String> {
    let exe = project_exe(p).ok()?;
    if crate::launch_profile::for_program(&exe).is_none_or(|profile| profile.id != "larp") {
        return None;
    }
    if !crate::launch_profile::switches_in(&exe)?.contains(&crate::fast_start::VAR) {
        return None;
    }
    let cache = run_cache(&p.repo, Path::new(game_dir));
    let history = crate::fast_start::record(
        &project_state(&p.repo),
        crate::fast_start::drawn_count(&cache),
    );
    let decision = crate::fast_start::decide(switches, &history);
    job.lock()
        .unwrap()
        .log
        .push(crate::fast_start::note(&decision));
    matches!(decision, crate::fast_start::Decision::Auto { on: true, .. })
        .then(|| format!("{}=1", crate::fast_start::VAR))
}

fn cache_root() -> PathBuf {
    CACHE_DIR
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(|| workspace().join("cache"))
}

fn project_cache(repo: &str) -> PathBuf {
    FOUND_CACHE
        .lock()
        .unwrap()
        .get(&project_key(repo))
        .cloned()
        .unwrap_or_else(|| move_files::cache_home(repo).join(slug(repo)))
}

fn run_cache(repo: &str, game_dir: &Path) -> PathBuf {
    start_fixes::cache_outside_game(
        project_cache(repo),
        game_dir,
        &[
            default_workspace().join("cache").join(slug(repo)),
            crate::brand::private_temp()
                .join("DVR Launcher-cache")
                .join(slug(repo)),
        ],
    )
}

fn shared_saves() -> Option<PathBuf> {
    SAVES_DIR.lock().unwrap().clone()
}

fn project_data(repo: &str) -> PathBuf {
    shared_saves()
        .or_else(|| FOUND_DATA.lock().unwrap().get(&project_key(repo)).cloned())
        .unwrap_or_else(|| project_state(repo))
}

fn fill_cards(list: &mut [Project]) {
    let bench = workspace().join("bench");
    let known = crate::portwatch::cards(&bench);
    let counts = crate::downloads::load(&bench);
    for p in list.iter_mut().filter(|p| p.gpu.is_empty()) {
        if let Some(cards) = known.get(&crate::portwatch::key(&p.repo)) {
            p.gpu = cards.clone();
            continue;
        }
        let named = crate::portwatch::cards_from_name(&format!("{} {}", p.repo, p.name));
        if !named.is_empty() {
            p.gpu = named.into_iter().map(str::to_owned).collect();
            continue;
        }
        if let Some(c) = crate::downloads::github_repo(&p.repo).and_then(|r| counts.get(&r)) {
            p.gpu = c.cards.clone();
        }
    }
}

pub(crate) fn found_data_dir(program_dir: &Path) -> PathBuf {
    let beside = found_beside(program_dir, "data");
    if in_port_source_tree(&beside) {
        return port_default_dir(own_folder(&beside), "data", |key| std::env::var_os(key))
            .unwrap_or(beside);
    }
    beside
}

pub(crate) fn found_cache_dir(program_dir: &Path) -> Option<PathBuf> {
    let dir = found_beside(program_dir, "cache");
    (dir.is_dir() && !in_port_source_tree(&dir)).then_some(dir)
}

const PORT_ROOT_MARKERS: [&str; 3] = [".larp-root", ".victory-root", ".leonida-root"];

fn in_port_source_tree(path: &Path) -> bool {
    path.ancestors()
        .any(|dir| PORT_ROOT_MARKERS.iter().any(|m| dir.join(m).is_file()))
}

fn own_folder(path: &Path) -> &'static str {
    if path
        .ancestors()
        .any(|dir| dir.join(".leonida-root").is_file())
    {
        "leonida"
    } else {
        "larp"
    }
}

fn port_default_dir(
    folder: &str,
    name: &str,
    var: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    let var = |key: &str| var(key).filter(|v| !v.is_empty());
    let base = var("LOCALAPPDATA")
        .or_else(|| var("XDG_CACHE_HOME"))
        .map(PathBuf::from)
        .or_else(|| var("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
    Some(base.join(folder).join(name))
}

pub(crate) fn found_cache_dirs(program: &Path, game_dir: &Path) -> Vec<PathBuf> {
    let beside = found_beside(program.parent().unwrap_or(Path::new("")), "cache");
    start_fixes::family_caches(program, beside, game_dir, &start_fixes::CachePlaces::now())
}

type FpsCache = std::collections::BTreeMap<PathBuf, (std::time::SystemTime, Option<f64>)>;
static FOUND_FPS: Mutex<FpsCache> = Mutex::new(std::collections::BTreeMap::new());

pub(crate) fn found_log_fps(exe: &Path) -> Option<f64> {
    let log = found_beside(exe.parent()?, "logs").join("play.log");
    let meta = std::fs::metadata(&log).ok()?;
    if meta.len() > 32 * 1024 * 1024 {
        return None;
    }
    let when = meta.modified().ok()?;
    if let Some((at, fps)) = FOUND_FPS.lock().unwrap().get(&log) {
        if *at == when {
            return *fps;
        }
    }
    let text = std::fs::read(&log).ok()?;
    let fps = log_fps(&String::from_utf8_lossy(&text));
    FOUND_FPS.lock().unwrap().insert(log, (when, fps));
    fps
}

pub(crate) fn log_fps(text: &str) -> Option<f64> {
    let mut readings: Vec<f64> = text
        .lines()
        .filter_map(|line| crate::play_stats::renderer_fps(&crate::telemetry::strip_ansi(line)))
        .filter(|fps| *fps >= 1.0)
        .skip(3)
        .collect();
    if readings.len() < 3 {
        return None;
    }
    readings.sort_by(f64::total_cmp);
    Some(readings[readings.len() / 2])
}

fn found_beside(program_dir: &Path, name: &str) -> PathBuf {
    let beside = program_dir.join(name);
    if beside.is_dir() {
        return beside;
    }
    match program_dir.parent().map(|up| up.join(name)) {
        Some(above)
            if above.is_dir()
                && program_dir
                    .file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case("bin")) =>
        {
            above
        }
        _ => beside,
    }
}

fn project_state(repo: &str) -> PathBuf {
    workspace().join("data").join(slug(repo))
}

fn controls_dir(repo: &str) -> PathBuf {
    default_workspace().join("controls").join(slug(repo))
}

const NAMES: &[&[u8]] = &[
    &[
        29, 40, 59, 52, 62, 122, 14, 50, 63, 60, 46, 122, 27, 47, 46, 53, 122, 12, 19,
    ],
    &[
        29, 40, 59, 52, 62, 122, 14, 50, 63, 60, 46, 122, 27, 47, 46, 53, 122, 108,
    ],
    &[29, 14, 27, 122, 12, 19],
    &[29, 14, 27, 122, 108],
    &[29, 14, 27, 108],
    &[29, 14, 27, 12, 19],
    &[61, 46, 59, 108],
    &[61, 46, 59, 122, 108],
];
const KEYS: &[&[u8]] = &[
    &[61, 46, 59, 108],
    &[61, 46, 59, 44, 51],
    &[61, 40, 59, 52, 62, 46, 50, 63, 60, 46, 59, 47, 46, 53],
];
const FIELD: &[u8] = &[61, 46, 59];

fn hidden(words: &[&[u8]]) -> Vec<String> {
    words
        .iter()
        .map(|w| w.iter().map(|b| (b ^ 0x5A) as char).collect())
        .collect()
}

pub(crate) fn clean_text(s: &str) -> String {
    let mut out = s.to_string();
    for pat in hidden(NAMES) {
        let pat = pat.as_str();
        for (from, to) in [
            (format!("{pat}'s"), "the game's".to_string()),
            (pat.to_string(), "the game".to_string()),
        ] {
            out = out.replace(&from, &to);
        }
    }
    out.replace(" PC port of the game", " PC port")
        .replace("the game PC", "the game on PC")
}

fn names_the_game(s: &str) -> bool {
    let l = s.to_lowercase().replace(['-', '_', ' ', '.'], "");
    hidden(KEYS).iter().any(|k| l.contains(k.as_str()))
}

#[derive(Debug, PartialEq)]
pub(crate) struct GitLink {
    pub repo: String,
    pub branch: Option<String>,
}

pub(crate) fn parse_git_link(link: &str) -> Option<GitLink> {
    let repo = parse_git_repo(link)?;
    let plain = GitLink { repo, branch: None };
    let link = link.trim();
    let full = if link.contains("://") {
        link.to_owned()
    } else {
        format!("https://{link}")
    };
    let Ok(mut url) = url::Url::parse(&full) else {
        return Some(plain);
    };
    if !matches!(url.scheme(), "https" | "http") {
        return Some(plain);
    }
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    let Some(segments) = url.path_segments() else {
        return Some(plain);
    };
    let segments: Vec<String> = segments
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    let Some((base, branch, folder)) = split_browse_path(&host, &segments) else {
        return Some(plain);
    };
    if branch.as_deref().is_some_and(|b| !valid_branch(b)) {
        return None;
    }
    let folder_ok = |folder: &str| {
        folder.split('/').all(|part| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        })
    };
    if folder.as_deref().is_some_and(|f| !folder_ok(f)) {
        return None;
    }
    url.set_path(&segments[..base].join("/"));
    let repo = match folder {
        None => parse_git_repo(url.as_str())?,
        Some(folder) => format!("{}#{folder}", url.as_str().trim_end_matches('/')),
    };
    Some(GitLink { repo, branch })
}

fn split_browse_path(
    host: &str,
    segments: &[String],
) -> Option<(usize, Option<String>, Option<String>)> {
    let rest = |from: usize| (segments.len() > from).then(|| segments[from..].join("/"));
    if let Some(dash) = segments.iter().position(|s| s == "-") {
        if dash >= 2
            && matches!(
                segments.get(dash + 1).map(String::as_str),
                Some("tree" | "blob")
            )
        {
            return Some((dash, segments.get(dash + 2).cloned(), rest(dash + 3)));
        }
        return None;
    }
    if segments.len() < 3 {
        return None;
    }
    match segments[2].as_str() {
        "tree" if host == "git.sr.ht" => {
            let folder = (segments.get(4).map(String::as_str) == Some("item"))
                .then(|| rest(5))
                .flatten();
            Some((2, segments.get(3).cloned(), folder))
        }
        "tree" | "blob" => Some((2, segments.get(3).cloned(), rest(4))),
        "src" if matches!(segments.get(3).map(String::as_str), Some("branch" | "tag")) => {
            Some((2, segments.get(4).cloned(), rest(5)))
        }
        "src" if segments.get(3).map(String::as_str) == Some("commit") => Some((2, None, rest(5))),
        "src" if host == "bitbucket.org" => Some((2, segments.get(3).cloned(), rest(4))),
        _ => None,
    }
}

#[cfg(test)]
#[test]
fn repo_website_links_become_clone_links_with_branch_and_folder() {
    let link = |s: &str| parse_git_link(s).map(|l| (l.repo, l.branch));
    assert_eq!(
        link("https://codeberg.org/fheiofhoehio/whipcream/src/branch/main/Whiplash-NVIDIA/"),
        Some((
            "https://codeberg.org/fheiofhoehio/whipcream#Whiplash-NVIDIA".into(),
            Some("main".into())
        ))
    );
    assert_eq!(
        link("https://codeberg.org/owner/project"),
        Some(("https://codeberg.org/owner/project".into(), None))
    );
    assert_eq!(
        link("https://codeberg.org/owner/project/src/branch/dev"),
        Some((
            "https://codeberg.org/owner/project".into(),
            Some("dev".into())
        ))
    );
    assert_eq!(
        link("https://github.com/Owner/Project/tree/dev"),
        Some(("Owner/Project".into(), Some("dev".into())))
    );
    assert_eq!(
        link("https://github.com/Owner/Project/tree/main/sub/dir"),
        Some((
            "https://github.com/Owner/Project#sub/dir".into(),
            Some("main".into())
        ))
    );
    assert_eq!(
        link("https://gitlab.com/group/sub/project/-/tree/main/game"),
        Some((
            "https://gitlab.com/group/sub/project#game".into(),
            Some("main".into())
        ))
    );
    assert_eq!(
        link("https://bitbucket.org/owner/project/src/main/"),
        Some((
            "https://bitbucket.org/owner/project".into(),
            Some("main".into())
        ))
    );
    assert_eq!(
        link("https://github.com/Owner/Project.git"),
        Some(("Owner/Project".into(), None))
    );
    assert!(link("https://codeberg.org/o/p/src/branch/main/a%20b").is_none());
    assert_eq!(
        link("https://git.sr.ht/~someone/project/tree/main/item/game"),
        Some((
            "https://git.sr.ht/~someone/project#game".into(),
            Some("main".into())
        ))
    );
    assert_eq!(
        link("https://gitee.com/owner/project/tree/master"),
        Some((
            "https://gitee.com/owner/project".into(),
            Some("master".into())
        ))
    );
    assert_eq!(
        link("https://git.example.org/owner/project.git"),
        Some(("https://git.example.org/owner/project.git".into(), None))
    );
    let p = |repo: &str| Project {
        repo: repo.into(),
        ..test_project()
    };
    let nested = p("https://codeberg.org/o/p#Whiplash-NVIDIA");
    assert_eq!(nested.clone_url(), "https://codeberg.org/o/p");
    assert_eq!(nested.subdir(), Some("Whiplash-NVIDIA"));
    assert_eq!(p("Owner/Project").subdir(), None);
}

fn parse_git_repo(link: &str) -> Option<String> {
    let link = link.trim();
    let normalized;
    let link = if !link.contains("://")
        && link.split('/').next()?.contains('.')
        && !link.starts_with("github.com/")
    {
        normalized = format!("https://{link}");
        &normalized
    } else {
        link
    };
    if !link.contains("://") {
        return parse_repo(link);
    }
    let mut url = url::Url::parse(link).ok()?;
    if url.scheme() == "http" {
        url.set_scheme("https").ok()?;
    }
    if !matches!(url.scheme(), "https" | "ssh")
        || url.host_str().is_none()
        || (url.scheme() != "ssh" && !url.username().is_empty())
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let path = url.path().trim_end_matches('/').to_owned();
    if path.is_empty() {
        return None;
    }
    if url.host_str() == Some("github.com")
        && matches!(url.scheme(), "https" | "http")
        && url.port().is_none()
    {
        return parse_repo(url.as_str());
    }
    url.set_path(&path);
    Some(url.into())
}

#[cfg(test)]
#[test]
fn custom_git_links_preserve_non_github_paths_and_old_github_ids() {
    assert_eq!(
        parse_git_repo("https://github.com/Owner/Project.git").as_deref(),
        Some("Owner/Project")
    );
    assert_eq!(
        parse_git_repo("Owner/Project").as_deref(),
        Some("Owner/Project")
    );
    assert_eq!(
        parse_git_repo("gitlab.example.org/group/SubGroup/Project.git").as_deref(),
        Some("https://gitlab.example.org/group/SubGroup/Project.git")
    );
    assert_eq!(
        parse_git_repo("ssh://git@192.0.2.1:2222/group/project.git").as_deref(),
        Some("ssh://git@192.0.2.1:2222/group/project.git")
    );
    for invalid in [
        "file:///C:/",
        "ext::cmd/path",
        "https://user:password@git.example/repo",
        "https://git.example/",
    ] {
        assert!(parse_git_repo(invalid).is_none(), "{invalid}");
    }
}

fn parse_repo(link: &str) -> Option<String> {
    let s = link.trim().trim_end_matches('/').trim_end_matches(".git");
    let s = s
        .strip_prefix("https://github.com/")
        .or_else(|| s.strip_prefix("http://github.com/"))
        .or_else(|| s.strip_prefix("github.com/"))
        .unwrap_or(s);
    let mut parts = s.split('/');
    let (owner, name) = (parts.next()?, parts.next()?);
    let ok = |p: &str| {
        p.chars().any(|c| c.is_ascii_alphanumeric())
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    (ok(owner) && ok(name)).then(|| format!("{owner}/{name}"))
}

fn feed_repo(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.contains("://") || raw.split('/').next()?.contains('.') {
        return parse_git_link(raw).map(|link| link.repo);
    }
    parse_repo(raw)
}

#[cfg(test)]
#[test]
fn list_projects_on_other_sites_get_a_clone_link() {
    assert_eq!(
        feed_repo("codeberg.org/fheiofhoehio/whipcream").as_deref(),
        Some("https://codeberg.org/fheiofhoehio/whipcream")
    );
    assert_eq!(
        feed_repo("https://gitlab.com/group/project").as_deref(),
        Some("https://gitlab.com/group/project")
    );
    assert_eq!(
        feed_repo("github.com/Owner/Project").as_deref(),
        Some("Owner/Project")
    );
    assert_eq!(feed_repo("Owner/Project").as_deref(), Some("Owner/Project"));
    let p = Project {
        repo: feed_repo("codeberg.org/o/p").unwrap(),
        ..test_project()
    };
    assert_eq!(p.clone_url(), "https://codeberg.org/o/p");
    assert!(feed_repo("not a repo").is_none());
}

fn fetch_projects() -> Result<Vec<Project>, String> {
    let key = brand::activity_key();
    let (activity, overlay) = std::thread::scope(|scope| {
        scope.spawn(crate::homes::refresh);
        let activity = key
            .as_deref()
            .map(|key| scope.spawn(move || fetch_activity(key)));
        let mut errors = Vec::new();
        let mut overlay: Option<Vec<Project>> = None;
        let fetched: Vec<_> = brand::PROJECT_SOURCES
            .iter()
            .map(|(name, url)| scope.spawn(move || fetch_list(name, url)))
            .collect();
        for handle in fetched {
            match handle
                .join()
                .unwrap_or_else(|_| Err("the request stopped".into()))
            {
                Ok(list) => {
                    overlay = Some(match overlay.take() {
                        Some(base) => merge_lists(base, list),
                        None => list,
                    });
                }
                Err(e) => errors.push(e),
            }
        }
        let activity = activity.map(|handle| {
            handle.join().unwrap_or_else(|_| {
                let (name, error) = (brand::ACTIVITY_NAME, "the request stopped");
                Err(msg!("{name} could not be reached: {error}."))
            })
        });
        (activity, overlay.ok_or(errors))
    });
    match (activity, overlay) {
        (Some(Ok(builds)), overlay) => Ok(with_added_ports(merge_activity(
            builds,
            overlay.unwrap_or_default(),
        ))),
        (_, Ok(list)) => Ok(with_added_ports(list)),
        (activity, Err(mut errors)) => {
            if let Some(Err(e)) = activity {
                errors.insert(0, e);
            }
            Err(errors.join("\n"))
        }
    }
}

const KEPT: &[(&str, &str, &[&str], &str)] = &[(
    "ProjectLeonida/mandy",
    "Mandy",
    &["NVIDIA", "AMD", "Intel"],
    "Fast, clean GTA VI port for every card, with its own F1 menu, DLSS, FSR, frame generation, colour looks, controller support and a mods folder beside the game.",
)];

struct NewPort {
    repo: &'static str,
    name: &'static str,
    gpu: &'static [&'static str],
    summary: &'static str,
}

const NEW_PORTS: &[NewPort] = &[
    NewPort {
        repo: "ClemEsBot1/vodka-continued",
        name: "Vodka Continued",
        gpu: &["NVIDIA", "AMD", "Intel"],
        summary: "VODKA carried on from its last version by the community, with lower graphics memory use, fewer freezes and its own launcher. Aimed at 12 GB cards; its maker tested it on one RTX 4070 SUPER PC only.",
    },
    NewPort {
        repo: "recompdev/tequila",
        name: "Tequila",
        gpu: &["NVIDIA"],
        summary: "Vodka fork for NVIDIA RTX cards, made for picture quality and fewer freezes: ray tracing, DLSS with Ray Reconstruction and frame generation. Its makers suggest 12 GB of graphics memory or more and 32 GB of RAM.",
    },
    NewPort {
        repo: "thelucyyferr/whiskey",
        name: "Whiskey",
        gpu: &["NVIDIA"],
        summary: "LarpCity runtime tuned for 6 GB graphics cards and 12 GB of RAM, with its own launcher and an F9 performance overlay.",
    },
];

fn with_added_ports(list: Vec<Project>) -> Vec<Project> {
    let played = crate::portwatch::played(&workspace().join("bench"));
    with_played_ports(with_new_ports(moved(list)), played)
}

fn with_played_ports(
    mut list: Vec<Project>,
    played: Vec<crate::portwatch::Played>,
) -> Vec<Project> {
    for port in played {
        let key = project_key(&port.repo);
        if list.iter().any(|p| project_key(&p.repo) == key) || crate::homes::is_gone(&port.repo) {
            continue;
        }
        let fps = port
            .fps
            .map(|fps| format!(", about {fps} fps"))
            .unwrap_or_default();
        list.push(Project {
            listing: Listing::default(),
            name: port.repo.rsplit('/').next().unwrap_or_default().to_owned(),
            branch: None,
            gpu: port.cards,
            fps: None,
            render: None,
            verified: false,
            summary: format!(
                "Community port tried by {} players: it works for {}% of them{fps}.",
                port.testers, port.works
            ),
            custom: false,
            local_exe: None,
            archive_exe: None,
            download: None,
            highlights: Vec::new(),
            blockers: Vec::new(),
            repo: port.repo,
        });
    }
    list
}

#[cfg(test)]
#[test]
fn ports_many_players_tried_join_the_list_by_themselves() {
    let played = |repo: &str| crate::portwatch::Played {
        repo: repo.into(),
        cards: vec!["NVIDIA".into()],
        testers: 121,
        works: 96,
        fps: Some(30),
    };
    let listed = Project {
        repo: "skuza-oss/vodka".into(),
        name: "VODKA".into(),
        ..test_project()
    };
    let list = with_played_ports(
        vec![listed],
        vec![played("Skuza-oss/Vodka"), played("DKSus17/Suspect")],
    );
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].name, "VODKA");
    assert_eq!(list[1].name, "Suspect");
    assert!(list[1].summary.contains("121 players"));
}

fn with_new_ports(mut list: Vec<Project>) -> Vec<Project> {
    for port in NEW_PORTS {
        let key = project_key(port.repo);
        if list.iter().any(|p| project_key(&p.repo) == key) {
            continue;
        }
        list.push(Project {
            listing: Listing::default(),
            name: port.name.to_owned(),
            repo: port.repo.to_owned(),
            branch: None,
            gpu: port.gpu.iter().map(|g| (*g).to_owned()).collect(),
            fps: None,
            render: None,
            verified: false,
            summary: port.summary.to_owned(),
            custom: false,
            local_exe: None,
            archive_exe: None,
            download: None,
            highlights: Vec::new(),
            blockers: Vec::new(),
        });
    }
    list
}

#[cfg(test)]
#[test]
fn new_ports_join_the_list_once_and_a_listed_entry_wins() {
    let list = with_new_ports(Vec::new());
    assert!(list
        .iter()
        .any(|p| p.repo == "recompdev/tequila" && p.name == "Tequila"));
    assert!(list.iter().any(|p| p.repo == "thelucyyferr/whiskey"));
    let listed = Project {
        repo: "recompdev/tequila".into(),
        name: "Tequila (listed)".into(),
        ..test_project()
    };
    let list = with_new_ports(vec![listed]);
    let tequila: Vec<_> = list
        .iter()
        .filter(|p| project_key(&p.repo) == project_key("recompdev/tequila"))
        .collect();
    assert_eq!(tequila.len(), 1);
    assert_eq!(tequila[0].name, "Tequila (listed)");
}

fn under_first_names(
    list: Vec<Project>,
    first_name: impl Fn(&str) -> Option<String>,
    installed: impl Fn(&str) -> bool,
) -> Vec<Project> {
    let mut out: Vec<Project> = Vec::with_capacity(list.len());
    let mut renamed = Vec::new();
    for mut p in list {
        match first_name(&p.repo).filter(|_| !installed(&p.repo)) {
            Some(first) => {
                p.repo = first;
                renamed.push(p);
            }
            None => out.push(p),
        }
    }
    for p in renamed {
        out = merge_lists(out, vec![p]);
    }
    out
}

fn moved(list: Vec<Project>) -> Vec<Project> {
    crate::homes::learn_mirrors(
        list.iter()
            .filter_map(|p| Some((p.repo.as_str(), p.listing.mirror.as_deref()?))),
    );
    let mut list = under_first_names(list, crate::homes::first_name, project_installed);
    for p in &mut list {
        if crate::homes::has_moved(&p.repo) {
            p.listing.mirror = None;
            p.listing.nuked = None;
        } else if crate::homes::is_gone(&p.repo) {
            p.listing.mirror = None;
            p.listing.nuked = Some(MISSING_NOTE.to_owned());
        } else if p.listing.nuked.is_some() && p.listing.mirror.is_none() {
            if let Some(copy) = crate::homes::saved_copy(&p.repo) {
                p.listing.mirror = Some(copy.link());
                p.listing.nuked = None;
            }
        }
    }
    crate::homes::learn_mirrors(
        list.iter()
            .filter_map(|p| Some((p.repo.as_str(), p.listing.mirror.as_deref()?))),
    );
    for (repo, name, gpu, summary) in KEPT {
        let key = project_key(repo);
        match list.iter_mut().find(|p| project_key(&p.repo) == key) {
            Some(p) => {
                p.name = (*name).to_owned();
                if p.summary.trim().is_empty() {
                    p.summary = (*summary).to_owned();
                }
            }
            None => list.push(Project {
                listing: Listing::default(),
                name: (*name).to_owned(),
                repo: (*repo).to_owned(),
                branch: None,
                gpu: gpu.iter().map(|vendor| (*vendor).to_owned()).collect(),
                fps: None,
                render: None,
                verified: false,
                summary: String::new(),
                custom: false,
                local_exe: None,
                archive_exe: None,
                download: None,
                highlights: Vec::new(),
                blockers: Vec::new(),
            }),
        }
    }
    list
}

#[cfg(test)]
#[test]
fn a_port_that_left_github_is_cloned_from_its_new_home() {
    let gone = Project {
        repo: "ProjectLeonida/mandy".into(),
        listing: Listing {
            nuked: Some("Taken down".into()),
            ..Listing::default()
        },
        ..test_project()
    };
    let vodka = Project {
        repo: "skuza-oss/vodka".into(),
        listing: gone.listing.clone(),
        ..test_project()
    };
    let mut kept = moved(vec![vodka]);
    assert!(kept[0].listing.nuked.is_none() && !kept[0].off_github());
    let home = "https://git.gtahub.st/github/git.vodka.build--skuza--vodka";
    assert_eq!(kept[0].web_url(), home);
    assert_eq!(kept[0].clone_url(), home);
    assert_eq!(slug(&kept[0].repo), "skuza-oss_vodka");
    mark_taken_down(&mut kept, &["skuza-oss/vodka".to_owned()].into());
    assert!(kept[0].listing.nuked.is_none());
    let list = moved(vec![gone]);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].clone_url(), "https://git.getmandy.ch/Mandy/Mandy");
    assert!(!list[0].off_github());
    assert!(list[0].listing.nuked.is_none());
    assert_eq!(list[0].name, "Mandy");
    let list = moved(Vec::new());
    assert_eq!(list[0].web_url(), "https://git.getmandy.ch/Mandy/Mandy");
    let added = Project {
        repo: "https://git.getmandy.ch/Mandy/Mandy".into(),
        ..test_project()
    };
    let list = moved(vec![added]);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].repo, "ProjectLeonida/mandy");
}

#[cfg(test)]
#[test]
fn a_port_listed_by_its_new_home_joins_its_first_entry_unless_it_is_installed() {
    let entry = |repo: &str, fps: Option<f64>| Project {
        repo: repo.into(),
        fps,
        ..test_project()
    };
    let link = "https://git.larpcity.xyz/larpcity/larp";
    let list = || {
        vec![
            entry(link, Some(29.0)),
            entry("owner/other", None),
            entry("larpcity/larp", None),
        ]
    };
    let joined = under_first_names(list(), crate::homes::first_name, |_| false);
    let repos: Vec<&str> = joined.iter().map(|p| p.repo.as_str()).collect();
    assert_eq!(repos, ["owner/other", "larpcity/larp"]);
    assert_eq!(joined[1].fps, Some(29.0));
    let alone = under_first_names(vec![entry(link, None)], crate::homes::first_name, |_| false);
    assert_eq!(alone[0].repo, "larpcity/larp");
    assert_eq!(alone[0].clone_url(), link);
    let kept = under_first_names(list(), crate::homes::first_name, |repo| repo == link);
    assert_eq!(kept.len(), 3);
}

#[cfg(test)]
#[test]
fn a_mirrored_port_is_not_marked_down_by_the_other_list() {
    let entry = |mirror: Option<&str>, nuked: Option<&str>| Project {
        repo: "dvr-test-mirrored/port".into(),
        listing: Listing {
            mirror: mirror.map(str::to_owned),
            nuked: nuked.map(str::to_owned),
            ..Listing::default()
        },
        ..test_project()
    };
    let mirror = Some("https://git.gtahub.st/github/dvr-test-mirrored--port");
    for (one, other) in [
        (entry(mirror, None), entry(None, Some("Taken down"))),
        (entry(None, Some("Taken down")), entry(mirror, None)),
    ] {
        let list = merge_lists(vec![one], vec![other]);
        assert_eq!(list[0].listing.nuked, None);
        assert_eq!(list[0].listing.mirror.as_deref(), mirror);
    }
    let down = merge_lists(
        vec![entry(None, None)],
        vec![entry(None, Some("Taken down"))],
    );
    assert_eq!(down[0].listing.nuked.as_deref(), Some("Taken down"));
}

#[cfg(test)]
#[test]
fn a_port_whose_new_home_has_releases_takes_its_updates_from_there() {
    let p = Project {
        repo: "dvr-test-moved/port".into(),
        listing: Listing {
            mirror: Some("https://git.gtahub.st/github/dvr-test-moved--port".into()),
            ..Listing::default()
        },
        ..test_project()
    };
    assert!(p.off_github());
    let list = moved(vec![p]);
    assert!(!list[0].off_github());
    assert_eq!(
        release::published_at(&list[0].repo).as_deref(),
        Some("dvr-test-moved/port")
    );
    assert_eq!(
        release::releases_url("dvr-test-moved/port", 20),
        "https://git.gtahub.st/api/v1/repos/github/dvr-test-moved--port/releases?limit=20"
    );
    assert_eq!(
        list[0].clone_url(),
        "https://git.gtahub.st/github/dvr-test-moved--port"
    );
    assert_eq!(
        release::published_at("https://git.gtahub.st/owner/port").as_deref(),
        Some("https://git.gtahub.st/owner/port")
    );
    assert_eq!(release::published_at("https://gitlab.com/group/port"), None);
}

fn fetch_activity(key: &str) -> Result<Vec<Project>, String> {
    let name = brand::ACTIVITY_NAME;
    let body: serde_json::Value = crate::net::agent()
        .get(brand::ACTIVITY_BUILDS)
        .set("User-Agent", brand::USER_AGENT)
        .set("X-API-Key", key)
        .timeout(std::time::Duration::from_secs(20))
        .call()
        .map_err(|error| {
            let error = match error {
                ureq::Error::Status(code, _) => format!("HTTP {code}"),
                other => other.kind().to_string(),
            };
            msg!("{name} could not be reached: {error}.")
        })
        .and_then(|response| {
            crate::net::json(response)
                .map_err(|error| msg!("{name} sent something unreadable: {error}."))
        })?;
    parse_activity(&body)
}

fn parse_activity(body: &serde_json::Value) -> Result<Vec<Project>, String> {
    let name = brand::ACTIVITY_NAME;
    let builds = body
        .as_array()
        .or_else(|| body["builds"].as_array())
        .or_else(|| body["items"].as_array())
        .or_else(|| body["data"].as_array())
        .ok_or_else(|| msg!("{name}'s list has no projects."))?;
    let mut ranked: Vec<(u64, usize, Project)> = builds
        .iter()
        .enumerate()
        .filter_map(|(at, b)| {
            if !b["retiredAt"].is_null() {
                return None;
            }
            let repo = feed_repo(b["repo"]["url"].as_str()?)?;
            if names_the_game(&repo) || names_the_game(b["name"].as_str().unwrap_or("")) {
                return None;
            }
            let project = Project {
                name: clean_text(b["name"].as_str().unwrap_or(&repo)),
                branch: None,
                gpu: texts(&b["vendors"]),
                fps: b["benchmark"]["avgFps"].as_f64(),
                render: None,
                verified: b["verified"].as_bool() == Some(true),
                summary: clean_text(b["summary"].as_str().unwrap_or("")),
                highlights: Vec::new(),
                blockers: Vec::new(),
                listing: Listing {
                    url: b["url"]
                        .as_str()
                        .filter(|url| url.starts_with("https://"))
                        .map(str::to_owned),
                    stars: b["repo"]["stars"].as_u64(),
                    activity: Some(crate::activity_api::BuildInfo::read(b)),
                    ..Listing::default()
                },
                custom: false,
                local_exe: None,
                archive_exe: None,
                download: None,
                repo,
            };
            Some((b["rank"].as_u64().unwrap_or(u64::MAX), at, project))
        })
        .collect();
    ranked.sort_by_key(|(rank, at, _)| (*rank, *at));
    Ok(ranked.into_iter().map(|(_, _, p)| p).collect())
}

fn merge_activity(builds: Vec<Project>, overlay: Vec<Project>) -> Vec<Project> {
    let mut overlay: std::collections::BTreeMap<String, Project> = overlay
        .into_iter()
        .map(|p| (project_key(&p.repo), p))
        .collect();
    let mut out: Vec<Project> = builds
        .into_iter()
        .map(|mut p| {
            let Some(o) = overlay.remove(&project_key(&p.repo)) else {
                return p;
            };
            p.listing.id = o.listing.id;
            p.listing.nuked = o.listing.nuked;
            p.listing.mirror = o.listing.mirror;
            p.listing.tier = o.listing.tier;
            p.listing.stars = p.listing.stars.or(o.listing.stars);
            p.listing.commits7d = o.listing.commits7d;
            p.branch = o.branch;
            p.render = o.render;
            p.fps = p.fps.or(o.fps);
            if p.gpu.is_empty() {
                p.gpu = o.gpu;
            }
            if p.summary.is_empty() {
                p.summary = o.summary;
            }
            p.highlights = o.highlights;
            p.blockers = o.blockers;
            p
        })
        .collect();
    out.extend(overlay.into_values().filter(|p| p.listing.nuked.is_some()));
    out
}

fn texts(v: &serde_json::Value) -> Vec<String> {
    v.as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|x| x.as_str())
                .map(|s| clean_text(s.trim()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn fetch_list(name: &str, url: &str) -> Result<Vec<Project>, String> {
    let body: serde_json::Value = crate::net::agent()
        .get(url)
        .set("User-Agent", brand::USER_AGENT)
        .timeout(std::time::Duration::from_secs(20))
        .call()
        .map_err(|error| msg!("{name} could not be reached: {error}."))
        .and_then(|response| {
            crate::net::json(response)
                .map_err(|error| msg!("{name} sent something unreadable: {error}."))
        })?;
    parse_list(name, &body)
}

pub(crate) fn merge_lists(mut base: Vec<Project>, other: Vec<Project>) -> Vec<Project> {
    for p in other {
        let key = project_key(&p.repo);
        match base.iter_mut().find(|b| project_key(&b.repo) == key) {
            Some(b) => {
                if b.listing.stars.is_none() {
                    b.listing.stars = p.listing.stars;
                }
                if b.listing.commits7d.is_none() {
                    b.listing.commits7d = p.listing.commits7d;
                }
                if b.fps.is_none() {
                    b.fps = p.fps;
                }
                if b.render.is_none() {
                    b.render = p.render;
                }
                b.verified |= p.verified;
                if b.gpu.is_empty() {
                    b.gpu = p.gpu;
                }
                if b.summary.is_empty() {
                    b.summary = p.summary;
                }
                if b.listing.mirror.is_none() {
                    b.listing.mirror = p.listing.mirror;
                }
                b.listing.nuked = match b.listing.mirror {
                    Some(_) => None,
                    None => b.listing.nuked.take().or(p.listing.nuked),
                };
            }
            None => base.push(p),
        }
    }
    base
}

const MISSING_NOTE: &str = "Its repository is no longer on GitHub.";

fn parse_list(name: &str, body: &serde_json::Value) -> Result<Vec<Project>, String> {
    let efforts = body["efforts"]
        .as_array()
        .ok_or_else(|| msg!("{name}'s list has no projects."))?;
    let field = hidden(&[FIELD]).remove(0);
    let mut out: Vec<Project> = efforts
        .iter()
        .filter_map(|e| {
            let repo = feed_repo(e["repo"].as_str()?)?;
            if names_the_game(&repo) || names_the_game(e["name"].as_str().unwrap_or("")) {
                return None;
            }
            let missing = e["stats"]["missing"].as_bool() == Some(true);
            let mirror = e["mirror"]
                .as_str()
                .and_then(feed_repo)
                .filter(|link| link.contains("://"));
            let nuked = e["nuked"]
                .as_object()
                .map(|_| clean_text(e["nuked"]["note"].as_str().unwrap_or("Taken down")))
                .or_else(|| missing.then(|| MISSING_NOTE.to_owned()))
                .filter(|_| mirror.is_none());
            if nuked.is_none() && e["stats"]["archived"].as_bool() == Some(true) {
                return None;
            }
            Some(Project {
                name: clean_text(e["name"].as_str().unwrap_or(&repo)),
                branch: e["branch"]
                    .as_str()
                    .filter(|branch| valid_branch(branch))
                    .map(str::to_string),
                gpu: e["gpu"]
                    .as_array()
                    .map(|g| {
                        g.iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                fps: e[field.as_str()]["fps"].as_f64(),
                render: e[field.as_str()]["render"].as_f64(),
                verified: e["verification"].as_str() == Some("portwatch"),
                summary: clean_text(e["summary"].as_str().unwrap_or("")),
                highlights: texts(&e["highlights"]),
                blockers: texts(&e["blockers"]),
                listing: Listing {
                    id: e["id"].as_str().map(str::to_string),
                    url: None,
                    activity: None,
                    nuked,
                    mirror,
                    tier: e["tier"].as_str().map(str::to_string),
                    stars: e["stats"]["stars"].as_u64(),
                    commits7d: e["stats"]["commits7d"].as_u64(),
                },
                custom: false,
                local_exe: None,
                archive_exe: None,
                download: None,
                repo,
            })
        })
        .collect();
    let score = |p: &Project| {
        p.render.unwrap_or(0.0) * 10.0 + p.fps.unwrap_or(0.0) + if p.verified { 5.0 } else { 0.0 }
    };
    out.sort_by(|a, b| score(b).total_cmp(&score(a)));
    Ok(out)
}

pub(crate) fn hide_window(c: &mut Command) {
    crate::platform::configure_background_command(c);
}

impl App {
    fn import_build_zip(&mut self, ctx: &Ctx, input: PathBuf) {
        if self.builds.running() > 0 {
            return;
        }
        let name = input
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("Imported build")
            .to_owned();
        let job = self.job.clone();
        let ctx = ctx.clone();
        {
            let mut state = job.lock().unwrap();
            if state.running {
                return;
            }
            *state = Job {
                running: true,
                stage: msg_str!("Extracting build ZIP").into(),
                ..Job::default()
            };
        }
        std::thread::spawn(move || {
            let result = (|| -> Result<Project, String> {
                use ring::rand::{SecureRandom, SystemRandom};
                let mut id = [0; 16];
                SystemRandom::new()
                    .fill(&mut id)
                    .map_err(|_| msg_str!("Could not create a build ID."))?;
                let hex: String = id.iter().map(|byte| format!("{byte:02x}")).collect();
                let repo = format!("archive://{hex}");
                std::fs::create_dir_all(workspace().join("repos"))
                    .map_err(|error| error.to_string())?;
                let folder = repo_dir(&repo);
                let archive_hash = crate::session_record::sha256_file(&input);
                let executable = match build_zip::extract(&input, &folder, &[name.as_str()])? {
                    build_zip::Extracted::Program(exe) => Some(exe),
                    build_zip::Extracted::Source => {
                        let is_victory = cargo_workspace(&folder).is_ok_and(|workspace| {
                            workspace.join("apps/victory/Cargo.toml").is_file()
                        });
                        if !is_victory {
                            let _ = std::fs::remove_dir_all(&folder);
                            return Err(msg_str!("The ZIP contains no program.").into());
                        }
                        job.lock().unwrap().log.push(
                            "Source imported. Press Install to build it (the first build takes several minutes)."
                                .into(),
                        );
                        None
                    }
                };
                if let Ok(hash) = &archive_hash {
                    let kept = std::fs::create_dir_all(target_dir(&repo))
                        .and_then(|_| std::fs::write(archive_hash_file(&repo), hash));
                    if let Err(error) = kept {
                        job.lock()
                            .unwrap()
                            .log
                            .push(format!("Could not record the archive's hash: {error}"));
                    }
                }
                if executable.is_some() {
                    let target = target_dir(&repo);
                    if let Err(error) = std::fs::create_dir_all(&target)
                        .and_then(|_| std::fs::write(built_file(&repo), "zip"))
                        .and_then(|_| build_activity::BuildActivity::record_build(&target, false))
                    {
                        job.lock()
                            .unwrap()
                            .log
                            .push(format!("Could not record the import date: {error}"));
                    }
                }
                Ok(Project {
                    name,
                    repo,
                    archive_exe: executable,
                    download: None,
                    custom: true,
                    branch: None,
                    gpu: Vec::new(),
                    fps: None,
                    render: None,
                    verified: false,
                    summary: String::new(),
                    local_exe: None,
                    highlights: Vec::new(),
                    blockers: Vec::new(),
                    listing: Default::default(),
                })
            })();
            let mut state = job.lock().unwrap();
            state.running = false;
            match result {
                Ok(project) => {
                    state.stage = msg_str!("Build imported").into();
                    state.imported_project = Some(project);
                }
                Err(error) => {
                    state.stage = msg_str!("Build import failed").into();
                    state.failed = true;
                    state.log.push(format!("ERROR: {error}"));
                    state.import_error = Some(error);
                }
            }
            ctx.request_repaint();
        });
    }

    fn without_background(ctx: Ctx, saved: Saved) -> App {
        App {
            saved,
            updater: updater::Updater::default(),
            streamline: Arc::new(Mutex::new(crate::streamline::Fetch::default())),
            reshade: Arc::new(Mutex::new(crate::reshade::Work::default())),
            projects: Arc::new(Mutex::new(None)),
            job: Arc::new(Mutex::new(Job::default())),
            builds: ProjectBuilds::default(),
            next_generation: 0,
            play_without_mods: None,
            bulk: None,
            files: Vec::new(),
            files_for: String::new(),
            pending_move: None,
            turns: Default::default(),
            healing: Default::default(),
            empty: false,
            unplugged: false,
            files_checked: None,
            kept_synced: false,
            kept_for: Vec::new(),
            finding: Arc::new(Mutex::new(None)),
            repos: Arc::new(Mutex::new(std::collections::HashMap::new())),
            last_auto_check: None,
            mod_updates: Default::default(),
            started: Instant::now(),
            find_error: None,
            ctx,
            installed_cache: Arc::new(Mutex::new(std::collections::HashMap::new())),
            reported_cache: Mutex::new(std::collections::HashMap::new()),
            system: Arc::new(Mutex::new(None)),
            system_languages: Vec::new(),
            taken_down: Default::default(),
            autoplay: Default::default(),
            first_start: false,
            game_offer: None,
        }
    }

    pub(crate) fn gpu_vendor(&self) -> Option<&'static str> {
        self.system
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|system| system.gpus.first())
            .map(|gpu| match gpu.vendor {
                crate::system::Vendor::Nvidia => "nvidia",
                crate::system::Vendor::Amd => "amd",
                crate::system::Vendor::Intel => "intel",
                _ => "other",
            })
    }

    fn card_driver(&self) -> Option<String> {
        let system = self.system.lock().unwrap();
        let system = system.as_ref()?;
        system.driver_of(&crate::system::main_gpu(&system.gpus)?.name)
    }

    pub(crate) fn new(ctx: Ctx, mut saved: Saved) -> App {
        crate::controller_keys::configure(saved.controller_keys_on, &saved.controller_key_bindings);
        crate::pad_bridge::configure(saved.ps_pads_on);
        if saved.render_scale <= 0.0 {
            saved.render_scale = 0.5;
        }
        let mut app = App::without_background(ctx.clone(), saved);
        app.saved.move_stray_title_args();
        app.apply_language();
        if !app.saved.defaults_set {
            app.first_start = true;
            app.saved.defaults_set = true;
            app.saved.fix_8gb = true;
            app.saved.bright_shadows = true;
            app.saved.series_s = true;
            app.saved.render_scale = 0.5;
        }
        app.bring_over_pictures();
        set_install_dir(&app.saved.install_dir);
        set_cache_dir(&app.saved.cache_dir);
        move_files::set_places(&app.saved.port_places);
        app.heal_move();
        App::heal_nv_cache();
        crate::github::set_store(workspace().join("cache").join("github"));
        empty_trash_in_background();
        set_saves_dir(&app.saved.saves_dir);
        app.updater.check(&ctx);
        app.refresh_projects(&ctx);
        let (system, system_ctx) = (app.system.clone(), ctx.clone());
        std::thread::spawn(move || {
            let info = crate::system::detect();
            if let Some(gpu) = crate::system::main_gpu(&info.gpus) {
                release::set_card(gpu.vendor);
            }
            *system.lock().unwrap() = Some(info);
            system_ctx.request_repaint();
        });
        let job = app.job.clone();
        std::thread::spawn(move || {
            let _ = tools::detect();
            job.lock().unwrap().stage = String::new();
            ctx.request_repaint();
        });
        app
    }

    pub(crate) fn quiet_refresh(&self) {
        let (slot, ctx) = (self.projects.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            if let Ok(list) = fetch_projects() {
                if !list.is_empty() {
                    *slot.lock().unwrap() = Some(Ok(list));
                    ctx.request_repaint();
                }
            }
        });
    }

    fn refresh_projects(&mut self, ctx: &Ctx) {
        *self.projects.lock().unwrap() = None;
        self.kept_synced = false;
        let (slot, ctx) = (self.projects.clone(), ctx.clone());
        std::thread::spawn(move || {
            let r = fetch_projects();
            *slot.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }

    fn check_files(&mut self) {
        let fresh = self
            .files_checked
            .is_some_and(|at| at.elapsed() < FILES_RECHECK);
        let same = self.files_for == self.saved.game_dir && !self.files.is_empty();
        if same && fresh {
            return;
        }
        let walk = !same || self.files_checked.is_none();
        self.files_checked = Some(Instant::now());
        let chosen = !self.saved.game_dir.trim().is_empty();
        let mut dir = normalize_dir(&self.saved.game_dir);
        if chosen && !dir.join(EXE_NAME).is_file() {
            let below = if walk { find_game_in(&dir, 2) } else { None };
            if let Some(found) = below.or_else(|| find_moved_game(&dir)) {
                dir = found;
            }
        }
        let text = dir.display().to_string();
        if chosen && text != self.saved.game_dir {
            self.saved.game_dir = text;
        }
        self.unplugged = chosen && !drive_connected(&dir);
        self.empty = chosen
            && !self.unplugged
            && std::fs::read_dir(&dir)
                .map(|mut d| d.next().is_none())
                .unwrap_or(true);
        self.files = REQUIRED
            .iter()
            .map(|f| (*f, chosen && !self.unplugged && dir.join(f).is_file()))
            .collect();
        self.files_for = self.saved.game_dir.clone();
    }

    fn files_ok(&self) -> bool {
        !self.files.is_empty() && self.files.iter().all(|f| f.1)
    }

    fn all_projects(&self) -> Vec<Project> {
        let guard = self.projects.lock().unwrap();
        let list: &[Project] = match &*guard {
            Some(Ok(list)) => list,
            _ => &[],
        };
        let mut v: Vec<Project> = self.saved.custom.clone();
        v.extend(list.iter().cloned());
        v.extend(self.kept_missing(list));
        mark_taken_down(&mut v, &self.taken_down);
        self.use_found_programs(&mut v);
        fill_cards(&mut v);
        for p in v.iter_mut().filter(|p| p.is_git()) {
            if let Some(chosen) = self.chosen_branch(&p.repo) {
                p.branch = Some(chosen.to_owned());
            }
        }
        v
    }

    fn sync_kept(&mut self, list: &[Project]) -> bool {
        if self.bringing_over() {
            return false;
        }
        self.saved.kept = keep_installed(&self.saved.kept, list, project_installed);
        true
    }

    pub(crate) fn has_found_program(&self, key: &str) -> bool {
        self.saved
            .found_programs
            .get(key)
            .is_some_and(|exe| Path::new(exe).is_file())
    }

    pub(crate) fn drop_missing_program(&mut self, repo: &str) {
        let key = project_key(repo);
        if !self.has_found_program(&key) && self.saved.found_programs.remove(&key).is_some() {
            self.installed_cache.lock().unwrap().remove(repo);
        }
    }

    fn use_found_programs(&self, projects: &mut [Project]) {
        let mut data = std::collections::BTreeMap::new();
        let mut cache = std::collections::BTreeMap::new();
        for p in projects.iter_mut().filter(|p| p.is_git()) {
            let key = project_key(&p.repo);
            if let Some(exe) = self.saved.found_programs.get(&key) {
                if !repo_dir(&p.repo).exists() && Path::new(exe).is_file() {
                    p.local_exe = Some(exe.clone());
                    let spot = self
                        .saved
                        .found_elsewhere
                        .iter()
                        .find(|s| &s.program == exe && project_key(&s.repo) == key);
                    let spot_dir =
                        |dir: Option<&String>| dir.map(PathBuf::from).filter(|d| d.is_dir());
                    if let Some(dir) = Path::new(exe).parent() {
                        let own_data = spot_dir(spot.and_then(|s| s.data.as_ref()));
                        data.insert(key.clone(), own_data.unwrap_or_else(|| found_data_dir(dir)));
                        let own_cache = spot_dir(spot.and_then(|s| s.cache.as_ref()));
                        if let Some(found) = own_cache.or_else(|| found_cache_dir(dir)) {
                            cache.insert(key, found);
                        }
                    }
                }
            }
        }
        *FOUND_DATA.lock().unwrap() = data;
        *FOUND_CACHE.lock().unwrap() = cache;
    }

    fn kept_missing(&self, list: &[Project]) -> Vec<Project> {
        self.saved
            .kept
            .iter()
            .filter(|k| {
                !list
                    .iter()
                    .any(|p| project_key(&p.repo) == project_key(&k.repo))
            })
            .cloned()
            .collect()
    }

    fn chosen_branch(&self, repo: &str) -> Option<&str> {
        self.saved
            .branches
            .iter()
            .find(|(saved, _)| project_key(saved) == project_key(repo))
            .map(|(_, branch)| branch.as_str())
    }

    fn check_repo(&self, ctx: &Ctx, p: &Project) {
        {
            let mut m = self.repos.lock().unwrap();
            let e = m.entry(p.repo.clone()).or_default();
            if e.checking {
                return;
            }
            e.checking = true;
        }
        let (repos, ctx, p) = (self.repos.clone(), ctx.clone(), p.clone());
        std::thread::spawn(move || {
            let st = repo_state(&p);
            let mut repos = repos.lock().unwrap();
            let st = st.keeping(repos.get(&p.repo));
            repos.insert(p.repo.clone(), st);
            drop(repos);
            ctx.request_repaint();
        });
    }

    fn state_of(&self, repo: &str) -> Option<RepoState> {
        self.repos.lock().unwrap().get(repo).cloned()
    }

    pub(crate) fn update_notes_key(&self, repo: &str) -> Option<crate::update_notes::Key> {
        let p = self.all_projects().into_iter().find(|p| p.repo == repo)?;
        if p.local_exe.is_some()
            || release::read(&target_dir(repo)).is_some_and(|r| r.kind != release::Kind::Repo)
        {
            return None;
        }
        let head = self.update_for(&p)?;
        let base = std::fs::read_to_string(built_file(repo))
            .ok()?
            .trim()
            .to_owned();
        Some((p.repo, p.branch, base, head))
    }

    fn update_for(&self, p: &Project) -> Option<String> {
        if let Some(exe) = self.found_program_of(p) {
            return self.found_update_for(p, exe);
        }
        if !p.is_git() {
            return None;
        }
        if self
            .builds
            .get(&p.repo)
            .is_some_and(|job| job.lock().unwrap().running)
        {
            return None;
        }
        {
            let j = self.job.lock().unwrap();
            if j.running && j.repo.as_deref() == Some(p.repo.as_str()) {
                return None;
            }
        }
        let remote = self.state_of(&p.repo)?.remote?;
        if !project_installed(&p.repo) {
            return None;
        }
        let built = std::fs::read_to_string(built_file(&p.repo))
            .ok()
            .map(|s| s.trim().to_string());
        let newer = built.as_deref() != Some(remote.as_str())
            || self.state_of(&p.repo).is_some_and(|s| s.wrong_file);
        let later = self
            .saved
            .later
            .iter()
            .any(|(r, c)| r == &p.repo && c == &remote);
        (newer && !later).then_some(remote)
    }

    fn test_for(&self, p: &Project) -> Option<String> {
        let state = self.state_of(&p.repo)?;
        let test = state.test.filter(|_| state.installed)?;
        let later = self
            .saved
            .later
            .iter()
            .any(|(r, c)| r == &p.repo && c == &test);
        (!later && self.versions_source(&p.repo).is_some()).then_some(test)
    }

    fn found_keys_of(&self, repo: &str, exe: Option<&Path>) -> crate::elsewhere::Keys {
        let Some(exe) = exe else {
            return Default::default();
        };
        let key = project_key(repo);
        self.saved
            .found_elsewhere
            .iter()
            .find(|s| Path::new(&s.program) == exe && project_key(&s.repo) == key)
            .map(crate::elsewhere::Spot::keys)
            .unwrap_or_default()
    }

    fn keys_elsewhere(&self, repo: &str) -> crate::elsewhere::Keys {
        let key = project_key(repo);
        let mut out = crate::elsewhere::Keys::default();
        for spot in self
            .saved
            .found_elsewhere
            .iter()
            .filter(|s| project_key(&s.repo) == key)
        {
            let keys = spot.keys();
            let local = |path: &PathBuf| crate::elsewhere::on_this_pc(path) && path.is_file();
            if out.bindings.is_none() {
                out.bindings = keys.bindings.filter(local);
            }
            if out.controls.is_none() {
                out.controls = keys.controls.filter(local);
            }
        }
        out
    }

    pub(crate) fn found_program_of<'a>(&self, p: &'a Project) -> Option<&'a str> {
        let exe = p.local_exe.as_deref()?;
        (self
            .saved
            .found_programs
            .get(&project_key(&p.repo))
            .map(String::as_str)
            == Some(exe))
        .then_some(exe)
    }

    fn found_update_for(&self, p: &Project, exe: &str) -> Option<String> {
        if self.job.lock().unwrap().running
            && self.job.lock().unwrap().repo.as_deref() == Some(p.repo.as_str())
        {
            return None;
        }
        if !Path::new(exe).is_file() {
            return None;
        }
        let state = self.state_of(&p.repo)?;
        let (built, remote) = (state.built?, state.remote?);
        let later = self
            .saved
            .later
            .iter()
            .any(|(r, c)| r == &p.repo && c == &remote);
        (crate::found_update::is_newer(&remote, &built) && !later).then_some(remote)
    }

    pub(crate) fn update_quietly(&mut self, ctx: &Ctx, unseen: bool) -> bool {
        if !updater::SELF_UPDATE {
            return false;
        }
        self.updater.poll();
        self.updater.keep_latest_fresh(ctx);
        if self.saved.manual_updates {
            return false;
        }
        match &self.updater.state {
            updater::State::Available(_) => {
                self.updater.download(ctx);
                false
            }
            updater::State::Downloaded(update) if unseen && !self.job_running().0 => {
                match self.updater.verdict_for(update) {
                    updater::Verdict::Install => {}
                    updater::Verdict::Newer | updater::Verdict::Pulled => {
                        self.updater.check(ctx);
                        return false;
                    }
                    updater::Verdict::Unknown | updater::Verdict::NoAnswer => return false,
                }
                match updater::restart_with(update, true) {
                    Ok(()) => true,
                    Err(error) => {
                        self.updater.restart_error = Some(error);
                        false
                    }
                }
            }
            _ => false,
        }
    }

    pub(crate) fn job_running(&self) -> (bool, String) {
        let job = self.job.lock().unwrap();
        (job.running || self.builds.running() > 0, job.stage.clone())
    }

    pub(crate) fn install_update_on_exit(&mut self) {
        if !cfg!(windows) || updater::placed() {
            return;
        }
        self.updater.poll();
        if let updater::State::Downloaded(update) = &self.updater.state {
            if self.updater.verdict_for(update) != updater::Verdict::Install {
                return;
            }
            if let Err(error) = updater::install_on_exit(update) {
                eprintln!("update on exit: {error}");
            }
        }
    }

    pub(crate) fn game_on(&self) -> bool {
        let job = self
            .job
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        job.running && view::stage_kind(&job.stage) == "playing"
    }

    pub(crate) fn note(&self, line: String) {
        self.job
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .log
            .push(line);
    }

    pub(crate) fn project_job_state(&self, repo: &str) -> Option<(bool, String, bool)> {
        let job = self.project_job(repo)?.lock().unwrap();
        Some((job.running, job.stage.clone(), job.failed))
    }

    pub(crate) fn harness_verdict(&self) -> Option<(crate::harness::Verdict, Option<PathBuf>)> {
        self.job.lock().unwrap().harness_verdict.clone()
    }

    fn project_job(&self, repo: &str) -> Option<&Arc<Mutex<Job>>> {
        if let Some(build) = self.builds.get(repo) {
            return Some(build);
        }
        (self.job.lock().unwrap().repo.as_deref() == Some(repo)).then_some(&self.job)
    }

    pub(crate) fn list_ready(&self) -> bool {
        self.projects
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|list| list.is_ok())
    }

    fn start(&mut self, ctx: &Ctx, p: Project, kind: Kind) {
        if self.job.lock().unwrap().running {
            return;
        }
        crate::start_warm::stop_quiet();
        self.next_generation += 1;
        let job = if kind == Kind::Install {
            let Some(job) = self.builds.start(&p.repo, self.next_generation) else {
                return;
            };
            job
        } else {
            if self.builds.running() > 0 {
                return;
            }
            self.builds.0.remove(&ProjectBuilds::key(&p.repo));
            self.job.clone()
        };
        let found_exe = self.found_program_of(&p).map(PathBuf::from);
        let updating = kind == Kind::Install && (project_installed(&p.repo) || found_exe.is_some());
        {
            let mut j = job.lock().unwrap();
            let last: Vec<String> =
                if j.log.is_empty() || j.repo.as_deref() != Some(p.repo.as_str()) {
                    std::fs::read_to_string(project_state(&p.repo).join("last-run.txt"))
                        .map(|text| text.lines().map(str::to_owned).collect())
                        .unwrap_or_default()
                } else {
                    j.log.iter().rev().take(800).rev().cloned().collect()
                };
            *j = Job {
                running: true,
                generation: self.next_generation,
                stage: msg_str!("Starting").into(),
                repo: Some(p.repo.clone()),
                play_stats: matches!(kind, Kind::Play(_)).then(|| self.saved.play_stats.clone()),
                dev_run: matches!(kind, Kind::DevRun | Kind::Harness(_)),
                benchmark: matches!(kind, Kind::Benchmark(_)),
                last_log: last,
                ..Default::default()
            };
        }
        let dlss_guard = matches!(kind, Kind::Play(_))
            .then(|| self.dlss_guard_for(&p.repo))
            .flatten();
        if let Some(note) = matches!(kind, Kind::Play(_))
            .then(|| self.frame_rate_once(&p.repo))
            .flatten()
        {
            job.lock().unwrap().log.push(note);
        }
        let settings = self.saved.project_launch.get(&project_key(&p.repo));
        let (args, mut extra) = self.saved.launch_overrides(&p.repo);
        if matches!(kind, Kind::Play(_)) {
            if let Some(line) = fast_start_for(&p, &self.saved.game_dir, &extra, &job) {
                extra.push('\n');
                extra.push_str(&line);
            }
        }
        let graphics = self.saved.graphics_for(&p.repo);
        let gpu_vendor = self.gpu_vendor();
        let mut launch = Launch {
            game_dir: PathBuf::from(&self.saved.game_dir),
            series_s: graphics.series_s,
            scale: graphics.render_scale,
            output: graphics.output,
            extra,
            use_script_defaults: settings.is_some_and(|settings| {
                settings.switches.is_some() && settings.script_options.is_some()
            }),
            foxhound_preset: settings.is_some_and(|settings| {
                settings.confirmed_repo_script.as_deref() == Some("play-foxhound")
            }),
            script_switches: self.saved.script_switches(&p.repo),
            keep_game_settings: self
                .saved
                .project_launch
                .get(&project_key(&p.repo))
                .is_some_and(|launch| launch.keep_game_settings),
            fullscreen: graphics.fullscreen,
            warm_first: self.saved.warm_before_play,
            fast_shaders: !self.saved.fast_shaders_off,
            read_ahead: !self.saved.read_ahead_off,
            ready_builds: !self.saved.build_from_source,
            share_reports: (self.saved.share_reports && crate::bench::team_reports_url().is_some())
                .then(|| self.private_text()),
            pipelines: self.saved.warm_pipelines,
            ingame_bar: self.saved.ingame_bar,
            start_hold: !self.saved.start_hold_off,
            play_mode: !self.saved.play_mode_off,
            quit_hotkey: self.saved.quit_hotkey,
            vicemods_preset: matches!(kind, Kind::Play(_))
                .then(|| self.vicemods_play_preset(&p))
                .flatten(),
            args,
            program_args: settings
                .and_then(|settings| settings.args.as_deref())
                .map(split_args)
                .unwrap_or_default(),
            graphics,
            gpu_vendor,
            hardware: self.hardware(),
            vram_gb: self
                .saved
                .spec_vram_gb
                .or_else(|| {
                    self.system
                        .lock()
                        .unwrap()
                        .as_ref()
                        .and_then(|system| crate::system::main_gpu(&system.gpus))
                        .and_then(|gpu| gpu.vram_gb)
                })
                .or_else(crate::system::card_vram_now),
            fsr_dll: self.saved.fsr_dll.as_ref().map(PathBuf::from),
            metalfx: {
                crate::runner::apply(&self.saved.mac_runner);
                crate::runner::metalfx_dir()
            },
            log_history: self.saved.developer() && self.saved.keep_log_history,
            verbose: self.saved.developer() && self.saved.verbose_builds,
            diagnostics: self.saved.developer() && self.saved.diagnostics_builds,
            auto: (!self.saved.auto_tune_off).then(|| self.tune_facts()),
            console_auto: !self.saved.console_chosen
                && settings.is_none_or(|settings| settings.graphics.is_none()),
            found_keys: self.found_keys_of(&p.repo, found_exe.as_deref()),
            keys_elsewhere: self.keys_elsewhere(&p.repo),
            found_exe,
            dlss_guard,
            nvidia_files: false,
            compiler_runs_out: self.nvidia_compiler_runs_out(),
            controls_preset: settings.is_some_and(|settings| settings.controls_preset),
            native: settings.is_some_and(|settings| settings.native_engine),
            driver: self.card_driver(),
        };
        let (ctx, repos) = (ctx.clone(), self.repos.clone());
        let installed_cache = self.installed_cache.clone();
        let mod_port = matches!(kind, Kind::Play(_))
            .then(|| self.dvr_port(&p.repo).ok().flatten())
            .flatten();
        let without_mods = matches!(kind, Kind::Play(_))
            && self.play_without_mods.take() == Some(project_key(&p.repo));
        let system = self.system.lock().unwrap().clone();
        let preset = settings
            .and_then(|settings| settings.selected_preset.as_deref())
            .map(|name| recorded_preset(&self.saved.launch_presets, name));
        let mut chosen = self.saved.chosen_dirs();
        chosen.extend(
            p.local_exe
                .as_deref()
                .and_then(|exe| Path::new(exe).parent())
                .map(|dir| dir.to_string_lossy().into_owned()),
        );
        std::thread::spawn(move || {
            if (kind == Kind::Install && updating)
                || matches!(kind, Kind::Uninstall | Kind::Rollback)
            {
                keep_modded_saves(&job, &p);
            }
            if matches!(
                kind,
                Kind::Play(_)
                    | Kind::Warm
                    | Kind::DevRun
                    | Kind::Harness(_)
                    | Kind::Benchmark(_)
                    | Kind::OwnLauncher
            ) {
                nv_move::links_ready();
            }
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match &kind {
                Kind::Install => install(&job, &ctx, &p, updating, &mut launch)
                    .inspect(|()| follow_reshade(&job, &p))
                    .inspect(|()| restore_launcher_profile(&p))
                    .inspect(|()| carry_key_files(&job, &p, &launch))
                    .inspect(|()| ahead::updated(&p, updating)),
                Kind::Play(choice) => {
                    mods_before_play(&job, mod_port.as_ref(), without_mods)?;
                    perf_hooks::before(&job, &p, mod_port.as_ref());
                    let r = play(&job, &ctx, &p, &mut launch, choice);
                    mods_after_play(&job, mod_port.as_ref());
                    finish_session(&job, &p, &launch, system.as_ref(), preset.as_deref());
                    perf_hooks::after(&job, &p, mod_port.as_ref(), system.as_ref());
                    r
                }
                Kind::Uninstall => uninstall(&job, &ctx, &p, &launch),
                Kind::Warm => warm(&job, &ctx, &p, &launch),
                Kind::Fix => fix_known_problems(&job, &ctx, &p, &mut launch),
                Kind::ClearCache => clear_shader_cache_job(&job, &ctx, &p, &mut launch),
                Kind::Rollback => rollback(&job, &ctx, &p, &launch)
                    .inspect(|()| follow_reshade(&job, &p))
                    .inspect(|()| restore_launcher_profile(&p)),
                Kind::DevRun => play(&job, &ctx, &p, &mut launch, &saves::LaunchSave::Continue),
                Kind::Harness(scenario) => harness_run(&job, &ctx, &p, &mut launch, scenario),
                Kind::Benchmark(request) => benchmark_job(&job, &ctx, &p, &launch, request),
                Kind::OwnLauncher => open_own_launcher(&job, &ctx, &p),
                Kind::ShaderHeap => shader_heap_job(&job, &ctx, &p, &launch),
                Kind::NvCache => nv_cache_job(&job, &ctx, &p, &launch),
                Kind::TakeCache { from, program, how } => {
                    start_fixes::take_cache_job(&job, &ctx, &p, &launch, from, program, *how)
                }
            }))
            .unwrap_or_else(|panic| {
                job.clear_poison();
                let what = panic
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_owned())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_default();
                Err(format!(
                    "DVR Launcher hit an internal error and stopped this job: {what}"
                ))
            });
            if matches!(kind, Kind::Play(_) | Kind::DevRun | Kind::Harness(_)) {
                crate::discord::stopped_playing();
            }
            if matches!(kind, Kind::Play(_)) {
                let lines = job
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .log
                    .clone();
                crate::online::session::on_game_closed(&p.repo, &lines);
            }
            let agility_in_place = r.is_err()
                && project_exe(&p)
                    .is_ok_and(|exe| diagnose::agility_ready(&exe, &repo_dir(&p.repo)));
            {
                let mut j = job
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                j.pid = None;
                j.stoppable = false;
                match r {
                    _ if j.stopped => j.stage = msg_str!("Stopped").into(),
                    Ok(()) => {
                        if kind == Kind::Uninstall && p.archive_exe.is_some() {
                            j.removed_archive = Some(p.repo.clone());
                        }
                        j.stage = match kind {
                            Kind::Install if updating => msg_str!("Updated: ready to play").into(),
                            Kind::Install => msg_str!("Installed: ready to play").into(),
                            Kind::Play(_) => {
                                if p.runs_standalone() {
                                    msg_str!("Program closed").into()
                                } else {
                                    msg_str!("Game closed").into()
                                }
                            }
                            Kind::Uninstall => msg_str!("Uninstalled").into(),
                            Kind::Warm => msg_str!("Shaders warmed up: ready to play").into(),
                            Kind::Fix => {
                                msg_str!("Checked: everything a known fix covers is in place")
                                    .into()
                            }
                            Kind::Rollback => {
                                msg_str!("Restored the previous build: ready to play").into()
                            }
                            Kind::ClearCache => msg_str!("Shader cache cleared").into(),
                            Kind::DevRun => msg_str!("Developer run ended").into(),
                            Kind::Harness(_) => msg_str!("Test harness: passed").into(),
                            Kind::Benchmark(_) => msg_str!("Benchmark finished").into(),
                            Kind::OwnLauncher => {
                                msg_str!("The project's own launcher is open").into()
                            }
                            Kind::ShaderHeap => msg_str!("NVIDIA shader heap set").into(),
                            Kind::NvCache => msg_str!("NVIDIA shader cache size: Unlimited").into(),
                            Kind::TakeCache {
                                how: start_fixes::How::Move,
                                ..
                            } => msg_str!("Shader cache moved: ready to play").into(),
                            Kind::TakeCache { .. } => {
                                msg_str!("Shader cache copied: ready to play").into()
                            }
                        }
                    }
                    Err(e) => {
                        j.failed = true;
                        j.stage = match kind {
                            Kind::Install if updating => msg_str!(
                                "Update failed: the old version is still installed (see the log)"
                            )
                            .into(),
                            Kind::Install => msg_str!("Install failed (see the log)").into(),
                            Kind::Warm => msg_str!("Warm-up failed (see the log)").into(),
                            Kind::Fix => msg_str!("Fix and verify failed (see the log)").into(),
                            Kind::Rollback => msg_str!("Restore failed (see the log)").into(),
                            Kind::DevRun => msg_str!("Developer run failed (see the log)").into(),
                            Kind::Harness(_) => {
                                msg_str!("Test harness: did not pass (see the verdict)").into()
                            }
                            Kind::Benchmark(_) => {
                                msg_str!("The benchmark did not finish (see its result)").into()
                            }
                            Kind::ClearCache => {
                                msg_str!("Clearing the shader cache failed (see the log)").into()
                            }
                            Kind::OwnLauncher => msg_str!(
                                "The project's own launcher could not be opened (see the log)"
                            )
                            .into(),
                            Kind::ShaderHeap => {
                                msg_str!("Setting the NVIDIA shader heap failed (see the log)")
                                    .into()
                            }
                            Kind::NvCache => msg_str!(
                                "Setting the NVIDIA shader cache size failed (see the log)"
                            )
                            .into(),
                            Kind::TakeCache { .. } => e.clone(),
                            _ => msg_str!("Failed").into(),
                        };
                        j.log.push(format!("ERROR: {e}"));
                        let during = match kind {
                            Kind::Warm => Some("warm"),
                            Kind::Play(_) => Some("play"),
                            Kind::Install => Some("install"),
                            _ => None,
                        };
                        j.problem = during.map(|during| {
                            let app = target_dir(&p.repo).join(release::FOLDER).join("app");
                            let ours =
                                p.local_exe.is_none() && installed_exe(&p.repo).starts_with(&app);
                            let gone = if ours {
                                crate::ready_update::missing_files(&app)
                            } else {
                                Vec::new()
                            };
                            let mixed = j.log.iter().any(|line| line.contains(MIXED_BUILD));
                            let no_program = e.starts_with(FILES_GONE);
                            if during != "install" && (mixed || no_program || !gone.is_empty()) {
                                let detail = if gone.is_empty() {
                                    no_program.then(|| e.clone())
                                } else {
                                    Some(files_gone(&gone))
                                };
                                return Problem {
                                    group: "port_files",
                                    fix: None,
                                    during,
                                    detail,
                                };
                            }
                            if let Some(said) = crate::elevation::antivirus_took(&e, &p.name) {
                                return Problem {
                                    group: "antivirus",
                                    fix: None,
                                    during,
                                    detail: Some(said),
                                };
                            }
                            if let Some(problem) = native_play::problem(&j, &e, during) {
                                return problem;
                            }
                            let (group, fix) = diagnose::problem_of(&j.log, agility_in_place);
                            Problem {
                                group,
                                fix,
                                during,
                                detail: Some(e.clone()),
                            }
                        });
                    }
                }
            }
            let final_stage = job
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .stage
                .clone();
            chosen.push(launch.game_dir.to_string_lossy().into_owned());
            let private = crate::report::private_text(&workspace(), chosen);
            if matches!(kind, Kind::Harness(_)) {
                write_harness_verdict(&job, &p, &private);
            }
            let output = {
                let j = job
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                crate::log_keep::for_file(
                    &j.log_head,
                    j.omitted_log_lines,
                    &j.log,
                    job_log::MAX_LINES,
                )
            };
            job_log::write(
                &workspace(),
                &slug(&p.repo),
                &final_stage,
                &output,
                &private,
                matches!(kind, Kind::Play(_)),
                launch.log_history,
            );
            if matches!(
                kind,
                Kind::Install | Kind::Uninstall | Kind::Rollback | Kind::OwnLauncher
            ) {
                let st = repo_state(&p);
                repos.lock().unwrap().insert(p.repo.clone(), st);
                installed_cache.lock().unwrap().remove(&p.repo);
            } else if matches!(kind, Kind::Play(_)) && p.local_exe.is_none() {
                if let Some(state) = repos.lock().unwrap().get_mut(&p.repo) {
                    state.activity = build_activity::BuildActivity::read(&target_dir(&p.repo));
                }
            }
            job.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .running = false;
            ctx.request_repaint();
        });
    }
}

fn stage(job: &Arc<Mutex<Job>>, ctx: &Ctx, s: &str) {
    let mut j = job.lock().unwrap();
    j.stage = s.to_string();
    j.progress.reset();
    j.in_game_prep = false;
    j.live = crate::live_stats::Live::default();
    j.hold = crate::start_hold::Signals::default();
    j.log.push(format!("== {s}"));
    ctx.request_repaint();
}

fn clear_stale_git_locks(job: &Arc<Mutex<Job>>, dir: &Path) {
    let removed = crate::git_locks::clear_stale(dir);
    if !removed.is_empty() {
        job.lock().unwrap().log.push(format!(
            "Removed lock files a stopped git run left in the project folder: {}.",
            removed.join(", ")
        ));
    }
}

fn sparse_checkout(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    dir: &std::path::Path,
    folder: &str,
) -> Result<(), String> {
    run(
        job,
        ctx,
        tools::git()
            .args(["sparse-checkout", "set", "--"])
            .arg(folder)
            .current_dir(dir),
    )
}

fn init_submodules(job: &Arc<Mutex<Job>>, ctx: &Ctx, dir: &std::path::Path) -> Result<(), String> {
    if !dir.join(".gitmodules").is_file() {
        return Ok(());
    }
    stage(job, ctx, "Downloading the project's submodules");
    run_download(
        job,
        ctx,
        || {
            let mut c = tools::git();
            c.args([
                "submodule",
                "update",
                "--init",
                "--recursive",
                "--progress",
                "--depth",
                "1",
            ])
            .current_dir(dir);
            c
        },
        || {},
    )
}

fn install(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
    l: &mut Launch,
) -> Result<(), String> {
    let _picked = crate::versions::hold(&p.repo);
    if let Some(exe) = l.found_exe.clone() {
        save_guard::before_build_change(job, ctx, p, &l.program_args, "update")?;
        return update_found(job, ctx, p, &exe, l);
    }
    if updating {
        save_guard::before_build_change(job, ctx, p, &l.program_args, "update")?;
    }
    let ws = move_files::port_base(&p.repo);
    std::fs::create_dir_all(ws.join("repos")).map_err(|e| {
        if !drive_connected(&ws) || drive_dropped(&[e.to_string()]) {
            msg_str!("The drive with the install folder is not connected or not responding. Plug it back in (an external drive works best plugged straight into the PC), or choose an install folder on another drive in Settings › Storage. Then press Install again.").to_owned()
        } else {
            format!("cannot make {}: {e}", ws.display())
        }
    })?;
    let downloaded = if is_download(p) {
        match install_from_download(job, ctx, p, updating, l)? {
            None => return Ok(()),
            Some(tag) => Some(tag),
        }
    } else {
        None
    };
    let mut from_source = false;
    if let Some(record) = release::read(&target_dir(&p.repo))
        .filter(|r| r.kind != release::Kind::Repo && downloaded.is_none())
    {
        if install_kept(job, ctx, p, updating)? {
            return Ok(());
        }
        let found = release_for(job, p, l)?;
        if found.is_none() && p.other_home().is_some() {
            job.lock().unwrap().log.push(format!(
                "{} was installed from its release {}, and its new home has no ready download for this PC, so it is built from source from there.",
                p.name, record.tag
            ));
            from_source = true;
        } else {
            let found = found.ok_or_else(|| {
                if p.off_github() {
                    format!(
                        "This project was installed from its release {}, and it is no longer on GitHub, so there is no release to update from.",
                        record.tag
                    )
                } else {
                    format!(
                        "This project was installed from its release {}, and its latest release has no download for this PC now.",
                        record.tag
                    )
                }
            })?;
            return install_from_release(job, ctx, p, updating, found);
        }
    }
    if downloaded.is_none()
        && !from_source
        && l.ready_builds
        && !p.custom
        && !p.off_github()
        && !p.is_source_archive()
        && !crate::versions::commit_or_tag_pinned(&p.repo)
    {
        match release_for(job, p, l) {
            Ok(Some(found)) if ready_kind(found.2) => {
                job.lock().unwrap().log.push(format!(
                    "{} publishes a ready build ({}), so it is downloaded instead of built from source.",
                    p.name, found.0.tag
                ));
                return install_from_release(job, ctx, p, updating, found);
            }
            Ok(_) => job.lock().unwrap().log.push(format!(
                "{} has no ready build for this PC, so it is built from source.",
                p.name
            )),
            Err(error) => job.lock().unwrap().log.push(format!(
                "Could not look for a ready build ({error}), so it is built from source."
            )),
        }
    }
    let adopted = kept_in_place(rust_install(&p.repo).and_then(|i| i.executable).as_deref());
    let installed = updating.then(|| installed_exe(&p.repo));
    let left_in_place = adopted && installed.as_deref().is_some_and(Path::is_file);
    let replaced = installed.filter(|_| !adopted);
    let dir = repo_dir(&p.repo);
    let url = p.clone_url();
    if downloaded.is_some() {
    } else if p.is_source_archive() {
        if !dir.is_dir() {
            return Err("the imported source folder is missing; import the ZIP again".into());
        }
    } else if dir.join(".git").is_dir() {
        stage(job, ctx, msg_str!("Downloading the new version"));
        clear_stale_git_locks(job, &dir);
        let refspec = crate::versions::refspec(&p.repo)
            .unwrap_or_else(|| p.branch.clone().unwrap_or_else(|| "HEAD".into()));
        let from = p.other_home().unwrap_or_else(|| "origin".into());
        run_download(
            job,
            ctx,
            || {
                let mut c = tools::git();
                c.args(["fetch", "--progress", "--depth", "1", "--", &from, &refspec])
                    .current_dir(&dir);
                c
            },
            || {},
        )?;
        if let Some(folder) = p.subdir() {
            sparse_checkout(job, ctx, &dir, folder)?;
        }
        let patches_dir = ws.join("patches");
        match patches::save(&dir, &patches_dir, &slug(&p.repo)) {
            Ok(None) => {}
            Ok(Some(saved)) => {
                let mut j = job.lock().unwrap();
                j.log.push(format!(
                    "Your uncommitted changes were saved to {} before the update.",
                    saved.path.display()
                ));
                for (path, why) in &saved.skipped {
                    j.log.push(format!(
                        "Could not read {path}, so its changes are not in the patch ({why}). Antivirus or another program may be holding it."
                    ));
                }
                drop(j);
                if let Err(error) = patches::rotate(&patches_dir, &slug(&p.repo), patches::KEEP) {
                    job.lock()
                        .unwrap()
                        .log
                        .push(format!("Could not remove old patch files: {error}"));
                }
            }
            Err(error) => {
                return Err(format!(
                    "The update stopped before the project folder was changed, because your uncommitted changes could not be saved to {}: {error}",
                    patches_dir.display()
                ));
            }
        }
        run(
            job,
            ctx,
            tools::git()
                .args(["reset", "--hard", "FETCH_HEAD"])
                .current_dir(&dir),
        )?;
        init_submodules(job, ctx, &dir)?;
    } else {
        stage(job, ctx, msg_str!("Downloading the project"));
        let existed = dir.exists();
        run_download(
            job,
            ctx,
            || {
                let mut c = tools::git();
                c.args(["clone", "--progress", "--depth", "1"]);
                if p.subdir().is_some() {
                    c.arg("--sparse");
                }
                if let Some(b) = &p.branch {
                    c.args(["--branch", b]);
                }
                c.arg("--").arg(&url).arg(&dir);
                c
            },
            || {
                if !existed {
                    let _ = std::fs::remove_dir_all(&dir);
                }
            },
        )?;
        if let Some(folder) = p.subdir() {
            sparse_checkout(job, ctx, &dir, folder)?;
        }
        init_submodules(job, ctx, &dir)?;
    }
    if p.subdir().is_none() && dir.join(".git").is_dir() {
        if let Some(folder) = pick_flavour(&dir, l.gpu_vendor)? {
            job.lock().unwrap().log.push(format!(
                "This repo has a version for each graphics card maker; building {folder} for this PC's card."
            ));
            sparse_checkout(job, ctx, &dir, &folder)?;
        }
    }
    let unbuildable = if p.is_source_archive() || downloaded.is_some() {
        None
    } else {
        release::unbuildable(&dir)
    };
    if let Some(why) = &unbuildable {
        job.lock()
            .unwrap()
            .log
            .push(format!("The launcher cannot build this project: {why}."));
        let lookup_failed = match release_for(job, p, l) {
            Ok(Some(found)) => return install_from_release(job, ctx, p, updating, found),
            Ok(None) => None,
            Err(error) => {
                job.lock()
                    .unwrap()
                    .log
                    .push(format!("Could not look at its release: {error}"));
                Some(error)
            }
        };
        let taken_down = lookup_failed
            .as_deref()
            .is_some_and(|error| error == release::TAKEN_DOWN);
        let taken_down_error = || {
            String::from(if updating {
                release::TAKEN_DOWN
            } else {
                release::TAKEN_DOWN_INSTALL
            })
        };
        match cargo_workspace(&dir) {
            Err(error) => {
                if let Some(program) = repo_program(p, &dir) {
                    return install_repo_program(job, ctx, p, updating, &dir, &program);
                }
                if taken_down {
                    return Err(taken_down_error());
                }
                return Err(format!(
                    "{error} Its GitHub release has no download for this PC either, and its files have no program for this PC."
                ));
            }
            Ok(_) if why.contains("Tauri app") => {
                if taken_down {
                    return Err(taken_down_error());
                }
                return Err(match lookup_failed {
                    Some(error) => format!(
                        "The launcher cannot build this project ({why}), and its GitHub release could not be read: {error}. Press Install again in a few minutes."
                    ),
                    None => format!(
                        "The launcher cannot build this project ({why}), and its GitHub release has no download for this PC."
                    ),
                });
            }
            Ok(_) => {}
        }
    }
    stage(
        job,
        ctx,
        msg_str!("Building (the first time takes several minutes)"),
    );
    let target = target_dir(&p.repo);
    let previous = previous_dir(&p.repo);
    let kept = match &replaced {
        Some(old) => previous::keep_for_update(old, &built_file(&p.repo), &previous)?,
        None => false,
    };
    let mut built = build_project(job, ctx, p, &dir, &target, l.verbose, l.diagnostics);
    if built.is_err()
        && tools::cargo_home_override().is_none()
        && cargo_folder_refused(&job.lock().unwrap().log)
    {
        use_own_cargo_home(job);
        stage(
            job,
            ctx,
            msg_str!("Building again with the launcher's own Cargo folder"),
        );
        built = build_project(job, ctx, p, &dir, &target, l.verbose, l.diagnostics);
    }
    if let Err(error) = built {
        let mut old_back = left_in_place;
        if replaced.is_some() {
            match previous::restore_failed(&previous) {
                Ok(()) => old_back = kept,
                Err(restore) => job
                    .lock()
                    .unwrap()
                    .log
                    .push(format!("Could not put the old version back: {restore}")),
            }
        }
        let next = failed_build(
            &error,
            old_back,
            unbuildable.is_some(),
            &job.lock().unwrap().log,
        );
        match next {
            FailedBuild::KeepOld => return Err(UPDATE_CODE_BROKEN.to_owned()),
            FailedBuild::Stop => return Err(error),
            FailedBuild::TryRelease(why) => {
                let mut job = job.lock().unwrap();
                job.log.push(format!("The build failed: {error}"));
                job.log.push(why.to_owned());
            }
        }
        match release_for(job, p, l) {
            Ok(Some(found)) => return install_from_release(job, ctx, p, updating, found),
            Ok(None) => {}
            Err(lookup) => job
                .lock()
                .unwrap()
                .log
                .push(format!("Could not look at its release: {lookup}")),
        }
        return Err(error);
    }
    place_build_outputs(job, p);
    if let Some((profile, exe)) = project_exe(p)
        .ok()
        .and_then(|exe| crate::launch_profile::for_program(&exe).map(|profile| (profile, exe)))
    {
        if let Err(error) = ensure_replacements(job, ctx, p, profile, &exe) {
            job.lock().unwrap().log.push(error.reason().to_owned());
        }
    }
    let runtime = project_exe(p)
        .ok()
        .filter(|exe| !p.runs_standalone() || diagnose::exe_names_agility(exe));
    if let Some(exe) = runtime {
        let data = project_data(&p.repo);
        let cache = run_cache(&p.repo, &l.game_dir);
        let check = diagnose::Check {
            exe: &exe,
            game_dir: &l.game_dir,
            repo_dir: &repo_dir(&p.repo),
            data: &data,
            cache: &cache,
            last_log: &[],
            switches: &check_switches(l, starts_native(&exe, l)),
            installed: true,
            game_ok: game_files_ok(&l.game_dir),
            unplugged: !drive_connected(&l.game_dir),
            slow: false,
            free_bytes: None,
            gpu: l.gpu_vendor,
            hardware: Some(&l.hardware),
            commit_fix: diagnose::CommitFix::default(),
        };
        for finding in diagnose::preflight_with_permissions(&check, !updating) {
            if finding.heavy {
                continue;
            }
            match apply_finding(job, ctx, p, l, &exe, &finding) {
                Ok(Some(done)) => job
                    .lock()
                    .unwrap()
                    .log
                    .push(format!("Fixed after building: {done}")),
                Ok(None) => {}
                Err(error) => job.lock().unwrap().log.push(format!(
                    "Could not fix it after building: {error}. Play tries again before starting."
                )),
            }
            ctx.request_repaint();
        }
    }
    let stamp = if p.is_source_archive() {
        Some("source".to_owned())
    } else if let Some(tag) = &downloaded {
        Some(tag.clone())
    } else {
        let mut c = tools::git();
        c.args(["rev-parse", "HEAD"]).current_dir(&dir);
        hide_window(&mut c);
        c.output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    if let Some(stamp) = stamp {
        let record = std::fs::write(built_file(&p.repo), stamp)
            .and_then(|_| build_activity::BuildActivity::record_build(&target, updating));
        if let Err(error) = record {
            job.lock()
                .unwrap()
                .log
                .push(format!("Could not record the update: {error}"));
        }
    }
    Ok(())
}

fn kept_in_place(recorded: Option<&Path>) -> bool {
    recorded.is_some_and(Path::is_absolute)
}

#[cfg(test)]
#[test]
fn an_update_sets_aside_only_programs_dvr_put_in_its_own_folders() {
    assert!(!kept_in_place(None));
    for own in [
        Path::new("release").join("victory.exe"),
        Path::new("from-release").join("app").join("port.exe"),
        Path::new("..")
            .join("..")
            .join("repos")
            .join("owner_port")
            .join("port.exe"),
    ] {
        assert!(!kept_in_place(Some(&own)), "{}", own.display());
    }
    let elsewhere = std::env::temp_dir()
        .join("VILauncher")
        .join("target")
        .join("owner_port")
        .join("release")
        .join("victory.exe");
    assert!(kept_in_place(Some(&elsewhere)));
}

fn release_rustflags(workspace: &Path) -> Option<String> {
    let script =
        std::fs::read_to_string(workspace.join("scripts").join("build-release.ps1")).ok()?;
    let at = script.find("RUSTFLAGS")?;
    let rest = &script[at + "RUSTFLAGS".len()..];
    let rest = rest.trim_start().strip_prefix('=')?.trim_start();
    let quote = rest.chars().next().filter(|c| *c == '\'' || *c == '"')?;
    let flags = rest[1..].split(quote).next()?.trim();
    let allowed = ["-C target-cpu=x86-64-v2", "-C target-cpu=x86-64-v3"];
    allowed.contains(&flags).then(|| flags.to_owned())
}

#[cfg(test)]
#[test]
fn a_port_is_built_with_its_own_release_cpu_level_only() {
    let dir = std::env::temp_dir().join(format!("dvr-rustflags-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    assert_eq!(release_rustflags(&dir), None);
    let script = dir.join("scripts").join("build-release.ps1");
    std::fs::write(
        &script,
        "    $vars = @{\n        RUSTFLAGS = '-C target-cpu=x86-64-v3'\n    }",
    )
    .unwrap();
    assert_eq!(
        release_rustflags(&dir).as_deref(),
        Some("-C target-cpu=x86-64-v3")
    );
    std::fs::write(&script, "RUSTFLAGS = '-C link-arg=/evil'").unwrap();
    assert_eq!(release_rustflags(&dir), None);
    let _ = std::fs::remove_dir_all(&dir);
}

fn build_project(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    dir: &Path,
    target: &Path,
    verbose: bool,
    diagnostics: bool,
) -> Result<(), String> {
    let workspace = cargo_workspace(dir)?;
    let _slot = build_slot(job, ctx);
    let toolchain = prepare_rust(job, ctx, &workspace)?;
    let metadata = rust_project::metadata(&workspace)?;
    let victory = rust_project::victory_program(&metadata)
        .filter(|_| !p.custom || rust_project::is_victory(&workspace, &metadata));
    let windows_only = victory.is_some() || rust_project::windows_only(&metadata);
    let cross = rust_project::cross_target(std::env::consts::OS, windows_only);
    if windows_only && !cfg!(windows) && cross.is_none() {
        job.lock()
            .unwrap()
            .log
            .push(WINDOWS_ONLY_PROJECT.to_owned());
        return Err(WINDOWS_ONLY_PROJECT.to_owned());
    }
    if let Some(triple) = cross {
        prepare_cross_build(job, ctx, &workspace, toolchain.as_deref(), triple)?;
    }
    let diagnostics =
        diagnostics && victory.is_some() && has_diagnostics_build(&workspace, &metadata);
    let profile = if diagnostics {
        DIAGNOSTICS_PROFILE
    } else if victory.is_some() {
        detect_build_profile(&workspace)
    } else {
        "release"
    };
    let has_lockfile = workspace.join("Cargo.lock").is_file();
    let release_flags = (!diagnostics)
        .then(|| release_rustflags(&workspace))
        .flatten();
    if let Some(flags) = &release_flags {
        job.lock().unwrap().log.push(format!(
            "Built with the project's own release flags ({flags}), like its official downloads."
        ));
    }
    let crates = crate::progress::crates_in_lock(&workspace);
    job.lock().unwrap().progress.expect_crates(crates);
    let cargo_build = |locked: bool| {
        let mut cargo = tools::cargo_for(&workspace);
        if let Some(toolchain) = &toolchain {
            cargo.env("RUSTUP_TOOLCHAIN", toolchain);
        }
        cargo.args(["build", "--profile", profile, "--target-dir"]);
        cargo.arg(target);
        if let Some(flags) = &release_flags {
            cargo.env("RUSTFLAGS", flags);
            cargo.env_remove("CARGO_ENCODED_RUSTFLAGS");
        }
        if let Some(triple) = cross {
            cargo.args(["--target", triple]);
        }
        if locked {
            cargo.arg("--locked");
        }
        cargo.current_dir(&workspace);
        crate::progress::cargo_bar(&mut cargo);
        if verbose {
            cargo.arg("-v");
            cargo.env("RUST_BACKTRACE", "full");
        }
        if diagnostics {
            cargo.args(["--features", "diagnostics"]);
        }
        cargo
    };
    if diagnostics {
        job.lock().unwrap().log.push(format!(
            "Developer mode: diagnostics build (--profile {DIAGNOSTICS_PROFILE} --features diagnostics)."
        ));
    }
    if let Some(program) = victory {
        let renamed = program != "victory";
        let by_name = renamed || documented_scarlet_script(&workspace).is_some();
        build_locked(job, has_lockfile, |locked| {
            let mut cargo = cargo_build(locked);
            cargo.args(["-p", "victory"]);
            if by_name {
                cargo.args(["--bin", program]);
            }
            run(job, ctx, &mut cargo)
        })
        .map_err(|error| explain_build_failure(job, error))?;
        let dir = target.join(profile);
        let executable = if let Some(triple) = cross {
            rust_project::cross_program(target, triple, profile, program)
        } else if renamed {
            dir.join(crate::platform::exe_name(program))
        } else {
            victory_program(&dir)
        };
        if !executable.is_file() {
            return Err(format!("the build made no {}", executable.display()));
        }
        let marker = rust_install_file(&p.repo);
        if renamed || profile != "release" || cross.is_some() {
            let executable = executable
                .strip_prefix(target)
                .map(Path::to_path_buf)
                .map_err(|error| error.to_string())?;
            record_rust_install(
                &p.repo,
                &RustInstall {
                    executable: Some(executable),
                    victory: true,
                },
            )?;
        } else if marker.exists() {
            std::fs::remove_file(marker).map_err(|error| error.to_string())?;
        }
    } else {
        let artifacts = Arc::new(Mutex::new(Vec::new()));
        build_locked(job, has_lockfile, |locked| {
            artifacts.lock().unwrap().clear();
            let captured = artifacts.clone();
            let mut cargo = cargo_build(locked);
            cargo.args(["--workspace", "--message-format=json-render-diagnostics"]);
            run_with_output(
                job,
                ctx,
                &mut cargo,
                |_| {},
                move |line| {
                    let Ok(message) = serde_json::from_str::<serde_json::Value>(&line) else {
                        return Some(line);
                    };
                    if message["reason"] == "compiler-artifact" && message["executable"].is_string()
                    {
                        captured.lock().unwrap().push(message);
                        return None;
                    }
                    message["message"]["rendered"].as_str().map(str::to_owned)
                },
            )
        })
        .map_err(|error| explain_build_failure(job, error))?;
        let artifacts = artifacts.lock().unwrap();
        let executable = rust_project::select_executable(&metadata, &artifacts)
            .map(|exe| Path::new(exe).strip_prefix(target).map(Path::to_owned))
            .transpose()
            .map_err(|_| "Cargo reported an executable outside the install folder")?;
        record_rust_install(
            &p.repo,
            &RustInstall {
                executable,
                victory: false,
            },
        )?;
    }
    Ok(())
}

fn prepare_cross_build(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    workspace: &Path,
    toolchain: Option<&str>,
    triple: &str,
) -> Result<(), String> {
    let say = |line: String| job.lock().unwrap().log.push(line);
    let path = crate::platform::with_tool_dirs(std::env::var_os("PATH"));
    if let Some(problem) = rust_project::cross_linker_problem(path.as_deref()) {
        say(problem.to_owned());
        return Err(problem.to_owned());
    }
    say(format!(
        "This project is Windows-only: building it for Windows ({triple}) with MinGW, to play through Proton."
    ));
    let rustup = tools::rustup().ok_or_else(|| {
        String::from(msg_str!(
            "Building this project for Windows needs rustup, which was not found. Press Fix and verify to set up Rust, then press Install again."
        ))
    })?;
    stage(job, ctx, msg_str!("Setting up the Rust toolchain"));
    let mut add = Command::new(&rustup);
    add.args(["target", "add", triple]).current_dir(workspace);
    if let Some(toolchain) = toolchain {
        add.env("RUSTUP_TOOLCHAIN", toolchain);
    }
    hide_window(&mut add);
    run(job, ctx, &mut add)
        .map_err(|error| format!("Could not add Rust's {triple} target: {error}"))
}

fn release_for(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
) -> Result<Option<(release::Release, release::Asset, release::Kind)>, String> {
    let say = |line: String| job.lock().unwrap().log.push(line);
    if p.off_github() {
        say(format!(
            "{} is no longer on GitHub, so no download is taken from its GitHub releases.",
            p.name
        ));
        return Ok(None);
    }
    let Some(repo) = release::published_at(&p.repo) else {
        return Ok(None);
    };
    let pc = release::Pc::this(l.hardware.os_build);
    let built = match &p.local_exe {
        Some(exe) => crate::found_update::version_of(Path::new(exe)),
        None => installed_version(&p.repo),
    };
    let latest = crate::versions::release_wanted(&p.repo, &repo, &pc, built.as_deref());
    if latest
        .as_ref()
        .is_err_and(|error| error == release::TAKEN_DOWN)
    {
        let mut j = job.lock().unwrap();
        j.taken_down = j.repo.clone();
    }
    let Some(found) = latest? else {
        say(format!("{repo} has no published release."));
        return Ok(None);
    };
    let found = match release::choose(&found.assets, &pc) {
        Some(_) => found,
        None => match release::companion(&repo, &found.tag, &pc) {
            Some(companion) => {
                say(format!(
                    "Its release {} has no download for this PC; taking {}, made for it.",
                    found.tag, companion.tag
                ));
                companion
            }
            None => found,
        },
    };
    let Some((asset, kind)) = release::choose(&found.assets, &pc) else {
        let windows = release::Pc {
            os: release::Os::Windows,
            arm: false,
            windows10: false,
        };
        if pc.os != release::Os::Windows && release::choose(&found.assets, &windows).is_some() {
            say(format!(
                "Its release {} has Windows downloads only: install it on a Windows PC.",
                found.tag
            ));
        } else {
            say(format!(
                "Its release {} has no download for this PC.",
                found.tag
            ));
        }
        return Ok(None);
    };
    let asset = asset.clone();
    Ok(Some((found, asset, kind)))
}

fn repo_name(p: &Project) -> String {
    repo_link_parts(&p.repo)
        .0
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_owned()
}

fn repo_program(p: &Project, dir: &Path) -> Option<PathBuf> {
    let repo_name = repo_name(p);
    let pc = release::Pc::this(None);
    release::prebuilt_program(dir, &[repo_name.as_str(), p.name.as_str()], pc.os)
}

fn install_repo_program(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
    dir: &Path,
    program: &Path,
) -> Result<(), String> {
    stage(
        job,
        ctx,
        msg_str!("Installing the program in the project's files"),
    );
    let full = dir.join(program);
    job.lock().unwrap().log.push(format!(
        "Installing {} from the program in its repository: {}.",
        p.name,
        program.display()
    ));
    crate::platform::make_executable(&full);
    let target = target_dir(&p.repo);
    std::fs::create_dir_all(&target).map_err(|error| error.to_string())?;
    let executable = Path::new("..")
        .join("..")
        .join("repos")
        .join(slug(&p.repo))
        .join(program);
    let victory = build_zip::is_victory(program) || is_victory_fork(&full);
    record_rust_install(
        &p.repo,
        &RustInstall {
            executable: Some(executable),
            victory,
        },
    )?;
    let commit = {
        let mut c = tools::git();
        c.args(["rev-parse", "HEAD"]).current_dir(dir);
        hide_window(&mut c);
        c.output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
            .unwrap_or_default()
    };
    release::write(
        &target,
        &release::Record {
            tag: commit.clone(),
            asset: program
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            kind: release::Kind::Repo,
            source: None,
        },
    )?;
    let record = std::fs::write(built_file(&p.repo), &commit)
        .and_then(|_| build_activity::BuildActivity::record_build(&target, updating));
    if let Err(error) = record {
        job.lock()
            .unwrap()
            .log
            .push(format!("Could not record the install: {error}"));
    }
    Ok(())
}

fn may_compile(p: &Project) -> bool {
    if p.local_exe.is_some() {
        return false;
    }
    match release::read(&target_dir(&p.repo)) {
        Some(record) => matches!(record.kind, release::Kind::Repo | release::Kind::Source),
        None => !is_download(p),
    }
}

static BUILD_SLOT: Mutex<()> = Mutex::new(());

fn build_slot(job: &Arc<Mutex<Job>>, ctx: &Ctx) -> std::sync::MutexGuard<'static, ()> {
    match BUILD_SLOT.try_lock() {
        Ok(slot) => return slot,
        Err(std::sync::TryLockError::Poisoned(slot)) => return slot.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => {}
    }
    let stage_before = job.lock().unwrap().stage.clone();
    stage(job, ctx, msg_str!("Waiting for the other build to finish"));
    let slot = BUILD_SLOT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    stage(job, ctx, &stage_before);
    slot
}

fn is_download(p: &Project) -> bool {
    p.download.is_some()
        || release::read(&target_dir(&p.repo)).is_some_and(|r| r.source.is_some())
        || (p.repo.contains("://") && crate::download::looks_like_download(&p.repo))
}

fn install_from_download(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
    l: &Launch,
) -> Result<Option<String>, String> {
    use crate::download;
    stage(job, ctx, msg_str!("Looking at the download link"));
    let saved = p.download.as_deref().filter(|file| !file.is_empty());
    let vendor = download::Vendor::from_word(l.gpu_vendor);
    let offer = match download::probe(&p.repo, vendor, l.hardware.os_build, saved.is_none())? {
        download::Probed::Download(offer) => offer,
        download::Probed::Git { .. } => {
            return Err(
                "This link is a Git repository, not a download. Remove it and add it again.".into(),
            )
        }
    };
    let file = match download::pick(&offer, saved) {
        Some(file) if file.leans.is_some() && file.leans != vendor => {
            job.lock().unwrap().log.push(format!(
                "{} looks made for {:?} cards, not this PC's card.",
                file.name,
                file.leans.expect("checked")
            ));
            file.clone()
        }
        Some(file) => file.clone(),
        None if saved.is_some() => {
            return Err(msg_str!("That file is not offered at the link any more.").into())
        }
        None => {
            let names: Vec<&str> = offer.files.iter().map(|f| f.name.as_str()).collect();
            job.lock()
                .unwrap()
                .log
                .push(format!("The link offers: {}", names.join(", ")));
            return Err(msg_str!(
                "The link offers several files, and none clearly fits this PC's graphics card. Add it again from Add a build and choose one."
            )
            .into());
        }
    };
    job.lock().unwrap().log.push(format!(
        "Installing {} from {}: {}{}.",
        p.name,
        offer.host,
        file.name,
        file.version
            .as_deref()
            .map(|v| format!(" ({v})"))
            .unwrap_or_default()
    ));
    let target = target_dir(&p.repo);
    let downloads = target.join(release::FOLDER).join("download");
    std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
    if let (Some(size), Some(free)) = (file.size, crate::platform::free_bytes(&downloads)) {
        let need = if file.format == download::Format::Zip {
            size * 3
        } else {
            size * 2
        };
        if free < need {
            let (need, free) = (
                format!("{:.1}", need as f64 / 1e9),
                format!("{:.1}", free as f64 / 1e9),
            );
            return Err(msg!(
                "There is not enough free disk space for the download: it needs {need} GB and {free} GB is free."
            ));
        }
    }
    let path = downloads.join(&file.name);
    stage(job, ctx, msg_str!("Downloading the file"));
    let hex = download::fetch(
        &file,
        &path,
        &|line| {
            job.lock().unwrap().log.push(line);
            ctx.request_repaint();
        },
        &|done, total| {
            if job
                .lock()
                .unwrap()
                .progress
                .downloading(&file.name, done, total)
            {
                ctx.request_repaint();
            }
        },
    )?;
    job.lock().unwrap().log.push(format!(
        "Downloaded {} (SHA-256 {hex}{}).",
        file.name,
        if file.sha256.is_some() {
            ", as the link gives"
        } else {
            ""
        }
    ));
    if let Err(error) = std::fs::write(archive_hash_file(&p.repo), &hex) {
        job.lock()
            .unwrap()
            .log
            .push(format!("Could not record the download's hash: {error}"));
    }
    let mut kind = file.format.kind();
    if kind == release::Kind::Program && release::setup_maker_of(&path).is_some() {
        kind = release::Kind::Setup;
    }
    let tag = download::tag_of(&file).unwrap_or_else(|| hex[..12].to_owned());
    let source = download::Source {
        link: p.repo.clone(),
        host: offer.host.clone(),
        file: file.name.clone(),
        key: file.key.clone(),
        sha256: Some(hex),
    };
    if kind == release::Kind::Zip {
        stage(job, ctx, msg_str!("Unpacking the download"));
    }
    let installed = install_file(
        job,
        ctx,
        p,
        updating,
        &path,
        (&file.name, &file.url),
        kind,
        &tag,
        Some(source.clone()),
    )?;
    if kind == release::Kind::Zip {
        let _ = std::fs::remove_file(&path);
    }
    if installed {
        return Ok(None);
    }
    let app = target.join(release::FOLDER).join("app");
    if cargo_workspace(&app).is_err() {
        let _ = std::fs::remove_dir_all(&app);
        return Err(msg_str!(
            "The download holds no program, and no source the launcher can build."
        )
        .into());
    }
    let dir = repo_dir(&p.repo);
    if dir.exists() {
        remove_tree_forcibly(&dir, &|line| job.lock().unwrap().log.push(line))?;
    }
    std::fs::rename(&app, &dir).map_err(|error| error.to_string())?;
    let _ = std::fs::remove_file(rust_install_file(&p.repo));
    release::write(
        &target,
        &release::Record {
            tag: tag.clone(),
            asset: file.name.clone(),
            kind: release::Kind::Source,
            source: Some(source),
        },
    )?;
    job.lock()
        .unwrap()
        .log
        .push("The download is source: building it.".to_owned());
    Ok(Some(tag))
}

fn ready_kind(kind: release::Kind) -> bool {
    matches!(kind, release::Kind::Zip | release::Kind::Program)
}

#[cfg(test)]
#[test]
fn only_archives_and_programs_count_as_ready_builds() {
    assert!(ready_kind(release::Kind::Zip));
    assert!(ready_kind(release::Kind::Program));
    for other in [
        release::Kind::Setup,
        release::Kind::Msi,
        release::Kind::Repo,
        release::Kind::Source,
    ] {
        assert!(!ready_kind(other));
    }
}

fn install_kept(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
) -> Result<bool, String> {
    let Some(tag) = crate::versions::release_pinned(&p.repo) else {
        return Ok(false);
    };
    let Some((kept, file)) = crate::kept_versions::take(&kept_dir(&p.repo), &tag) else {
        return Ok(false);
    };
    stage(job, ctx, msg_str!("Installing from the project's release"));
    job.lock().unwrap().log.push(format!(
        "{} {tag} is kept on this PC, so nothing is downloaded.",
        p.name
    ));
    install_file(
        job,
        ctx,
        p,
        updating,
        &file,
        (&kept.asset, &kept.url),
        kept.kind,
        &tag,
        None,
    )
}

fn with_known_sum(
    job: &Arc<Mutex<Job>>,
    found: &release::Release,
    asset: &release::Asset,
) -> release::Asset {
    release::with_digest(found, asset.clone()).unwrap_or_else(|error| {
        job.lock().unwrap().log.push(format!(
            "{error}. {} is not compared with that list.",
            asset.name
        ));
        asset.clone()
    })
}

fn install_from_release(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
    (found, asset, kind): (release::Release, release::Asset, release::Kind),
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Installing from the project's release"));
    job.lock().unwrap().log.push(format!(
        "Installing {} from its release {}: {}.",
        p.name, found.tag, asset.name
    ));
    let target = target_dir(&p.repo);
    let root = target.join(release::FOLDER);
    let downloads = root.join("download");
    std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
    crate::ready_update::clear_downloads(&downloads, None);
    let file = downloads.join(&asset.name);
    stage(job, ctx, msg_str!("Downloading the project's release"));
    let asset = with_known_sum(job, &found, &asset);
    release::download_from_any(
        &p.repo,
        &found.tag,
        &asset,
        &file,
        &|line| {
            job.lock().unwrap().log.push(line);
            ctx.request_repaint();
        },
        &|done, total| {
            if job
                .lock()
                .unwrap()
                .progress
                .downloading(&asset.name, done, total)
            {
                ctx.request_repaint();
            }
        },
    )?;
    install_file(
        job,
        ctx,
        p,
        updating,
        &file,
        (&asset.name, &asset.url),
        kind,
        &found.tag,
        None,
    )?;
    if let Err(error) = crate::kept_versions::keep(
        &kept_dir(&p.repo),
        &file,
        &found.tag,
        (&asset.name, &asset.url),
        kind,
    ) {
        job.lock().unwrap().log.push(format!(
            "Could not keep a copy of {} on this PC: {error}",
            found.tag
        ));
    }
    if kind != release::Kind::Msi {
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir(&downloads);
    }
    crate::housekeeping::drop_cargo_outputs(&target, &|line| job.lock().unwrap().log.push(line));
    Ok(())
}

fn update_found(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    exe: &Path,
    l: &Launch,
) -> Result<(), String> {
    let say = |line: String| job.lock().unwrap().log.push(line);
    let folder = exe
        .parent()
        .ok_or_else(|| format!("{} is not in a folder", exe.display()))?
        .to_path_buf();
    if crate::platform::programs_running_under(&folder) {
        return Err(msg_str!("Close the game first: the build found on this PC is running, and its files cannot be replaced while it runs.").into());
    }
    stage(job, ctx, msg_str!("Updating the build found on this PC"));
    let installed = crate::found_update::version_of(exe);
    let (found, asset, kind) = release_for(job, p, l)?.ok_or_else(|| {
        String::from(msg_str!("Its latest release has no download for this PC, so the build found on this PC was not updated."))
    })?;
    let in_bin = folder
        .file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("bin"));
    let folder = match folder.parent() {
        Some(root) if in_bin => root.to_path_buf(),
        _ => folder,
    };
    let (asset, kind) =
        release::choose_update(&found.assets, &release::Pc::this(l.hardware.os_build))
            .map_or((asset, kind), |(patch, kind)| (patch.clone(), kind));
    if kind != release::Kind::Zip {
        return Err(msg_str!("Its latest release is not a ZIP, so it cannot be unpacked over the build found on this PC. Download it from the release page instead.").into());
    }
    say(format!(
        "Updating the build in its own folder from {} to release {}: {}.",
        installed.as_deref().unwrap_or("an unknown version"),
        found.tag,
        asset.name
    ));
    let downloads = target_dir(&p.repo).join(release::FOLDER).join("download");
    std::fs::create_dir_all(&downloads).map_err(|error| error.to_string())?;
    let file = downloads.join(&asset.name);
    stage(job, ctx, msg_str!("Downloading the project's release"));
    release::download_from_any(
        &p.repo,
        &found.tag,
        &asset,
        &file,
        &|line| {
            job.lock().unwrap().log.push(line);
            ctx.request_repaint();
        },
        &|done, total| {
            if job
                .lock()
                .unwrap()
                .progress
                .downloading(&asset.name, done, total)
            {
                ctx.request_repaint();
            }
        },
    )?;
    let sums = found.assets.iter().find(|a| {
        let name = a.name.to_ascii_lowercase();
        name.starts_with("sha256sums") || name == "checksums.txt"
    });
    if let Some(sums) = sums {
        let list = downloads.join(&sums.name);
        release::download(sums, &list, &|_| {})?;
        let text = std::fs::read_to_string(&list).unwrap_or_default();
        let hex = crate::found_update::sha256_of(&file)?;
        match crate::found_update::sums_agree(&text, &asset.name, &hex) {
            Some(true) => say(format!(
                "{} matches the release's {}.",
                asset.name, sums.name
            )),
            Some(false) => {
                let _ = std::fs::remove_file(&file);
                return Err(format!(
                    "The download does not match the release's {}: nothing was changed.",
                    sums.name
                ));
            }
            None => say(format!("{} does not list {}.", sums.name, asset.name)),
        }
        let _ = std::fs::remove_file(&list);
    }
    if crate::platform::programs_running_under(&folder) {
        return Err(msg_str!("Close the game first: the build found on this PC is running, and its files cannot be replaced while it runs.").into());
    }
    stage(job, ctx, msg_str!("Updating the build found on this PC"));
    let program = exe
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let backup = crate::found_update::backup_dir(&folder, &crate::found_update::stamp_now());
    let placed = crate::found_update::extract_over_in(
        &file,
        &folder,
        &program,
        in_bin.then_some("bin"),
        &backup,
    );
    let _ = std::fs::remove_file(&file);
    let placed = placed?;
    say(format!(
        "Wrote {} files of release {}; kept {} of the player's files as they were.",
        placed.written,
        found.tag,
        placed.kept.len()
    ));
    if !placed.backed_up.is_empty() {
        say(format!(
            "Copied {} before replacing them to {}.",
            placed.backed_up.join(", "),
            backup.display()
        ));
    }
    if let Some(now) = crate::found_update::version_of(exe) {
        say(format!("The build now says it is version {now}."));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn install_file(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    updating: bool,
    file: &Path,
    (asset_name, asset_url): (&str, &str),
    kind: release::Kind,
    tag: &str,
    source: Option<crate::download::Source>,
) -> Result<bool, String> {
    let target = target_dir(&p.repo);
    let app = target.join(release::FOLDER).join("app");
    let say = |line: String| job.lock().unwrap().log.push(line);
    if app.exists() && crate::platform::programs_running_under(&app) {
        return Err(msg_str!("Close the game first: this port is running, and its files cannot be replaced while it runs.").into());
    }
    let mods = crate::ready_update::mod_files(&workspace().join("dvr-mods"));
    crate::ready_update::tidy(&app, &mods, &say);
    let program = match kind {
        release::Kind::Zip => {
            let fresh = crate::ready_update::fresh_dir(&app);
            let repo_name = repo_name(p);
            let names = [repo_name.as_str(), p.name.as_str(), asset_name];
            let was = installed_exe(&p.repo);
            let played = was.strip_prefix(&app).ok();
            let exe = match build_zip::extract_update(file, &fresh, &names, played)? {
                build_zip::Extracted::Program(exe) => exe,
                build_zip::Extracted::Source if source.is_some() => {
                    let _ = std::fs::remove_dir_all(&fresh);
                    return Ok(false);
                }
                build_zip::Extracted::Source => {
                    let _ = std::fs::remove_dir_all(&fresh);
                    return Err(format!(
                        "{asset_name} holds source, not a program, so there is nothing ready to install."
                    ));
                }
            };
            let port = |path: &Path| crate::dvr_mod_install::Family::of(path).is_some();
            if was.starts_with(&app) && port(&was) && !port(&exe) {
                let _ = std::fs::remove_dir_all(&fresh);
                return Err(msg!(
                    "{asset_name} holds {program}, not the port, so the version already installed was kept.",
                    program = exe.display()
                ));
            }
            if let Err(error) = crate::ready_update::swap_patiently(&app) {
                let _ = std::fs::remove_dir_all(&fresh);
                return Err(match error {
                    crate::ready_update::SwapError::Busy(error) => {
                        say(format!(
                            "Could not put the new build in place of the old one: {error}"
                        ));
                        msg_str!("Another program is using this port's files, so they could not be replaced. Close any window open on its folder, wait for the antivirus to finish, then update again.").into()
                    }
                    crate::ready_update::SwapError::Failed(text) => text,
                });
            }
            crate::ready_update::remember_files(&app);
            let old = crate::ready_update::old_dir(&app);
            if old.exists() {
                if crate::ready_update::carry(&old, &app, &mods, &say) == 0 {
                    if let Err(error) = std::fs::remove_dir_all(&old) {
                        say(format!(
                            "Could not remove the old build at {}: {error}",
                            old.display()
                        ));
                    }
                } else {
                    say(format!(
                        "Some of the player's files stayed in {}; the next update moves them.",
                        old.display()
                    ));
                }
            }
            exe
        }
        release::Kind::Program => {
            std::fs::create_dir_all(&app).map_err(|error| error.to_string())?;
            let program = app.join(asset_name);
            let fresh = app.join(format!("{asset_name}.new"));
            std::fs::copy(file, &fresh).map_err(|error| error.to_string())?;
            crate::platform::make_executable(&fresh);
            if let Err(error) = crate::ready_update::rename_patiently(&fresh, &program) {
                let _ = std::fs::remove_file(&fresh);
                say(format!("Could not replace {}: {error}", program.display()));
                return Err(msg_str!("Another program is using this port's files, so they could not be replaced. Close any window open on its folder, wait for the antivirus to finish, then update again.").into());
            }
            PathBuf::from(asset_name)
        }
        release::Kind::Repo | release::Kind::Source => {
            return Err("a release download is never the repo's own files".into())
        }
        release::Kind::Setup | release::Kind::Msi => {
            if !cfg!(windows) {
                return Err(format!(
                    "{asset_name} is a Windows setup: install this project on a Windows PC."
                ));
            }
            stage(job, ctx, msg_str!("Running the project's setup"));
            std::fs::create_dir_all(&app).map_err(|error| error.to_string())?;
            let (program, arguments) = if kind == release::Kind::Msi {
                (
                    crate::platform::system_tool("msiexec.exe"),
                    format!(
                        "/i \"{}\" /passive /norestart INSTALLDIR=\"{}\"",
                        file.display(),
                        app.display()
                    ),
                )
            } else {
                let maker = release::setup_maker_of(file).ok_or_else(|| {
                    format!(
                        "{asset_name} is not a setup the launcher can run quietly (NSIS or Inno Setup). Download and run it yourself from {asset_url}."
                    )
                })?;
                (file.to_path_buf(), release::setup_arguments(maker, &app))
            };
            job.lock().unwrap().log.push(format!(
                "Running {asset_name} quietly into {}",
                app.display()
            ));
            ctx.request_repaint();
            let code = crate::platform::run_setup(&program, &arguments)
                .map_err(|not| not.say(asset_name))?;
            if code != 0 {
                return Err(format!(
                    "{asset_name} ended with exit code {code}: nothing was installed."
                ));
            }
            release::installed_program(&app, asset_name).ok_or_else(|| {
                format!(
                    "{asset_name} finished, but no program is in {}.",
                    app.display()
                )
            })?
        }
    };
    let program = Path::new(release::FOLDER).join("app").join(program);
    job.lock()
        .unwrap()
        .log
        .push(format!("Installed {}", target.join(&program).display()));
    record_rust_install(
        &p.repo,
        &RustInstall {
            victory: build_zip::is_victory(&program),
            executable: Some(program),
        },
    )?;
    release::write(
        &target,
        &release::Record {
            tag: tag.to_owned(),
            asset: asset_name.to_owned(),
            kind,
            source,
        },
    )?;
    let record = std::fs::write(built_file(&p.repo), tag)
        .and_then(|_| build_activity::BuildActivity::record_build(&target, updating));
    if let Err(error) = record {
        job.lock()
            .unwrap()
            .log
            .push(format!("Could not record the install: {error}"));
    }
    Ok(true)
}

fn explain_build_failure(job: &Arc<Mutex<Job>>, error: String) -> String {
    let log = &job.lock().unwrap().log;
    build_failure_hint(log).map_or(error, str::to_owned)
}

fn build_failure_hint(log: &[String]) -> Option<&'static str> {
    let has = |needle: &str| log.iter().any(|line| line.contains(needle));
    if drive_dropped(log) {
        return Some(msg_str!("The drive with the install folder stopped responding or was disconnected during the build, so the build could not write its files. This is the drive, not the project: check its cable and power (an external drive works best plugged straight into the PC), let Windows scan and repair it, or move the install folder to an internal drive in Settings › Storage. Then press Install again."));
    }
    if log.iter().any(|line| tools::disk_full(line)) {
        return Some(msg_str!("The drive is full, so the build could not write its files. Free space on the drive with the install folder (Settings › Storage) and on the one with your user folder, where Rust keeps its downloads: a build needs several GB. Then press Install again."));
    }
    if windows_sdk_missing(log) {
        return Some(msg_str!("The Windows SDK is missing or incomplete, so Rust cannot link the program (LNK1181: a Windows library such as kernel32.lib or dbghelp.lib was not found). Press Fix and verify to install the C++ build tools with it, or add the Windows 11 SDK in the Visual Studio Installer (Modify, Individual components), then press Install again."));
    }
    if has("os error 4551") || has("Application Control policy has blocked") {
        return Some(msg_str!("Windows blocked the programs the build makes (os error 4551: an Application Control policy). Smart App Control, or a policy set by your school or workplace, refuses new unsigned programs, and building a project from source makes many. Check Windows Security, App & browser control, Smart App Control: while it is On, projects cannot be built on this PC. Turning it off is your choice; on some Windows versions it cannot be turned back on without resetting Windows. On a managed PC, ask its administrator. Antivirus exclusions do not change this policy."));
    }
    if has("Access is denied. (os error 5)") && (has(".cargo") || has("cargo-home")) {
        return Some(msg_str!("Windows refused access to Rust's download folder (.cargo), so Cargo could not keep the project's libraries. The launcher tried its own Cargo folder too. Antivirus may be holding the files: allow the launcher's install folder and the .cargo folder in your user folder, or delete the .cargo\\registry folder there, then press Install again."));
    }
    if has("unable to find library -lgcc") || has("cannot find -lgcc") {
        return Some(msg_str!("Rust is set up for MinGW (the -gnu toolchain), and its linker cannot find MinGW's libgcc. The launcher builds with Visual C++ instead when the C++ build tools are installed: press Fix and verify to install them, then press Install again. Or run `rustup default stable-msvc` in a terminal."));
    }
    if mingw_tools_missing(log) {
        return Some(msg_str!("Rust is set up for MinGW (the -gnu toolchain), and MinGW's tools (gcc, dlltool) are not on this PC. The launcher builds with Visual C++ instead when the C++ build tools are installed: press Fix and verify to install them, then press Install again. Or run `rustup default stable-msvc` in a terminal."));
    }
    if cpp_libraries_missing(log) {
        return Some(msg_str!("The C++ build tools are missing their libraries, so Rust cannot link the program (LNK1104: msvcrt.lib). Press Fix and verify to add them, or add the MSVC C++ x64/x86 build tools and a Windows SDK in the Visual Studio Installer (Modify, Individual components), then press Install again."));
    }
    if shader_source_refused(log) {
        return Some(msg_str!("The project's own shader code (its .hlsl files) did not compile. The shader compiler on this PC (dxc, from the Windows SDK) refused it: this is a problem in the project's code, which the launcher cannot change. Tell the project's makers, and press Update once they have fixed it."));
    }
    if shader_compiler_missing(log) {
        return Some(msg_str!("This project compiles its shaders with Microsoft's shader compiler (dxc), and this PC has none. On Windows it comes with the Windows SDK. Elsewhere, download it from github.com/microsoft/DirectXShaderCompiler/releases (the linux_dxc archive on Linux) and put its bin folder on the PATH, or set DXC to the dxc program, then press Install again."));
    }
    if cfg!(target_os = "macos") && c_headers_missing(log) {
        return Some(msg_str!("The C compiler could not find macOS's C headers (such as assert.h), so a library the project uses could not be built. The Xcode Command Line Tools are missing or incomplete, which can happen after a macOS update. In Terminal run xcode-select --install; if it says they are already installed, install the Command Line Tools update that System Settings › General › Software Update offers. Then press Install again."));
    }
    if project_code_broken(log) {
        return Some(PROJECT_CODE_BROKEN);
    }
    None
}

fn same_version_as(built: Option<&str>, latest: String) -> String {
    match built {
        Some(built) if built.starts_with(&format!("{latest}-")) => built.to_owned(),
        _ => latest,
    }
}

#[derive(Debug, PartialEq)]
enum FailedBuild {
    KeepOld,
    TryRelease(&'static str),
    Stop,
}

fn failed_build(error: &str, old_back: bool, looked_before: bool, log: &[String]) -> FailedBuild {
    let broken = error == PROJECT_CODE_BROKEN;
    if broken && old_back {
        return FailedBuild::KeepOld;
    }
    if looked_before {
        return FailedBuild::Stop;
    }
    if broken {
        return FailedBuild::TryRelease("The project's own code does not build right now; its GitHub release is installed instead when it has a download for this PC.");
    }
    if release::build_needs_release(log) {
        return FailedBuild::TryRelease(
            "The build needs files that come only with the maker's release.",
        );
    }
    FailedBuild::TryRelease("The build failed on this PC; its GitHub release is installed instead when it has a download for this PC.")
}

const PROJECT_CODE_BROKEN: &str = msg_str!("This project's own code does not build right now. The build stopped on a mistake in the project itself, not on something missing from this PC, so only the project's maker can fix it. Try again after the project's next update, or pick another project.");

const UPDATE_CODE_BROKEN: &str = msg_str!("This update of the project does not build. The build stopped on a mistake in the project's own code, not on something missing from this PC, so only the project's maker can fix it. Your earlier version is still installed and plays as before.");

const TOOLCHAIN_ERRORS: [&str; 5] = ["E0460", "E0463", "E0514", "E0658", "E0786"];

fn c_headers_missing(log: &[String]) -> bool {
    const HEADERS: [&str; 10] = [
        "assert.h", "stdio.h", "stdlib.h", "string.h", "stddef.h", "stdint.h", "stdarg.h",
        "limits.h", "errno.h", "unistd.h",
    ];
    log.iter().any(|line| {
        line.contains("file not found")
            && HEADERS
                .iter()
                .any(|header| line.contains(&format!("fatal error: '{header}' file not found")))
    })
}

#[test]
fn a_missing_c_standard_header_is_found() {
    let log = |text: &str| text.lines().map(str::to_owned).collect::<Vec<_>>();
    assert!(c_headers_missing(&log(
        "  cargo:warning=c/blake3_impl.h:4:10: fatal error: 'assert.h' file not found
  cargo:warning=1 error generated."
    )));
    assert!(!c_headers_missing(&log(
        "src/x.c:1:10: fatal error: 'blake3.h' file not found"
    )));
    assert!(!c_headers_missing(&log(
        "error[E0425]: cannot find value `x`"
    )));
}

fn shader_compiler_missing(log: &[String]) -> bool {
    log.iter()
        .any(|line| line.contains("did not start") && line.contains("name the compiler in DXC"))
}

fn project_code_broken(log: &[String]) -> bool {
    if log
        .iter()
        .any(|line| line == WINDOWS_ONLY_PROJECT || line == WINDOWS_ONLY_ON_LINUX)
    {
        return false;
    }
    let compile_error = |line: &str| {
        line.match_indices("error[E").any(|(at, _)| {
            let code = &line[at + "error[".len()..];
            !TOOLCHAIN_ERRORS.iter().any(|known| code.starts_with(known))
        })
    };
    let link_error = |line: &str| {
        line.contains("unresolved external symbol")
            || line.contains("LNK2019")
            || line.contains("LNK1120")
    };
    let script_failed = log
        .iter()
        .any(|line| line.contains("failed to run custom build command for"));
    let own_script_panicked = |line: &str| {
        script_failed
            && line.contains("panicked at")
            && ![".cargo", "cargo-home", "registry", "checkouts"]
                .iter()
                .any(|folder| line.contains(folder))
    };
    log.iter()
        .any(|line| compile_error(line) || link_error(line) || own_script_panicked(line))
}

fn shader_source_refused(log: &[String]) -> bool {
    log.iter().any(|line| {
        let line = line.to_ascii_lowercase();
        [".hlsl:", ".hlsli:"].iter().any(|ext| {
            line.split(ext)
                .nth(1)
                .is_some_and(|rest| rest.contains(": error:"))
        })
    })
}

fn drive_dropped(log: &[String]) -> bool {
    log.iter().any(|line| {
        [
            "(os error 433)",
            "(os error 1167)",
            "(os error 21)",
            "(os error 1117)",
            "(os error 483)",
        ]
        .iter()
        .any(|code| line.contains(code))
    })
}

fn mingw_tools_missing(log: &[String]) -> bool {
    log.iter().any(|line| {
        let line = line.to_ascii_lowercase();
        (line.contains("failed to find tool") && line.contains("gcc"))
            || line.contains("error calling dlltool")
            || (line.contains("dlltool") && line.contains("program not found"))
    })
}

fn cpp_libraries_missing(log: &[String]) -> bool {
    log.iter().any(|line| {
        let line = line.to_ascii_lowercase();
        line.contains("lnk1104")
            && ["msvcrt.lib", "vcruntime.lib", "libcmt.lib", "msvcprt.lib"]
                .iter()
                .any(|lib| line.contains(lib))
    })
}

fn cargo_folder_refused(log: &[String]) -> bool {
    log.iter().any(|line| {
        (line.contains("Access is denied. (os error 5)")
            || line.contains("Permission denied (os error 13)"))
            && (line.contains(".cargo") || line.contains("registry"))
    })
}

fn prepare_rust(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    workspace: &Path,
) -> Result<Option<String>, String> {
    if tools::cargo_home_override().is_none() {
        if let Some(home) = tools::player_cargo_home() {
            if !tools::cargo_home_writable(&home) {
                use_own_cargo_home(job);
            }
        }
    }
    let version = repair_rust_toolchain(job, ctx, Some(workspace))?;
    if !cfg!(windows) {
        return Ok(None);
    }
    let Some(host) = version.as_deref().and_then(tools::rustc_host) else {
        return Ok(None);
    };
    if !tools::is_windows_gnu(host) || !crate::platform::build_tools_installed() {
        return Ok(None);
    }
    let Some(rustup) = tools::rustup() else {
        return Ok(None);
    };
    let mut show = Command::new(&rustup);
    show.args(["show", "active-toolchain"])
        .current_dir(workspace);
    hide_window(&mut show);
    let active = show
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| {
            String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .next()
                .map(str::to_owned)
        })
        .unwrap_or_else(|| "stable".into());
    let msvc = tools::msvc_toolchain(&active);
    job.lock().unwrap().log.push(format!(
        "Rust's active toolchain is {active} (MinGW). The launcher links with Visual C++, so this build uses {msvc}."
    ));
    stage(job, ctx, msg_str!("Setting up the Rust toolchain"));
    let mut install = Command::new(&rustup);
    install.args(["toolchain", "install", &msvc, "--profile", "minimal"]);
    match run(job, ctx, &mut install) {
        Ok(()) => Ok(Some(msvc)),
        Err(error) => {
            job.lock().unwrap().log.push(format!(
                "Could not install {msvc} ({error}); building with {active}."
            ));
            Ok(None)
        }
    }
}

fn use_own_cargo_home(job: &Arc<Mutex<Job>>) {
    let own = workspace().join("cargo-home");
    job.lock().unwrap().log.push(format!(
        "The .cargo folder in your user folder refuses writing, so Cargo keeps this build's downloads in {}.",
        own.display()
    ));
    tools::use_cargo_home(own);
}

fn repair_rust_toolchain(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    dir: Option<&Path>,
) -> Result<Option<String>, String> {
    let check = || -> Result<String, String> {
        let mut c = tools::rustc();
        c.arg("-vV");
        if let Some(dir) = dir {
            c.current_dir(dir);
        }
        hide_window(&mut c);
        let out = c
            .output()
            .map_err(|error| format!("could not start rustc: {error}"))?;
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        if !out.status.success() {
            return Err(text.trim().to_owned());
        }
        let mut cargo = match dir {
            Some(dir) => tools::cargo_for(dir),
            None => tools::cargo(),
        };
        cargo.arg("-V");
        if let Some(dir) = dir {
            cargo.current_dir(dir);
        }
        hide_window(&mut cargo);
        if let Ok(out) = cargo.output() {
            let answer = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            if !out.status.success() && tools::toolchain_problem(&answer).is_some() {
                return Err(answer);
            }
        }
        Ok(text)
    };
    let failure = match check() {
        Ok(version) => return Ok(Some(version)),
        Err(failure) => failure,
    };
    if tools::disk_full(&failure) {
        job.lock()
            .unwrap()
            .log
            .push(format!("rustc did not answer: {failure}"));
        return Err(rust_drive_full());
    }
    if tools::download_failed(&failure) {
        job.lock()
            .unwrap()
            .log
            .push(format!("rustc did not answer: {failure}"));
        return Err(RUST_DOWNLOAD_FAILED.to_owned());
    }
    let Some(rustup) = tools::rustup() else {
        return Ok(None);
    };
    let problem = tools::toolchain_problem(&failure).unwrap_or(tools::ToolchainProblem::NoDefault);
    stage(job, ctx, msg_str!("Repairing the Rust toolchain"));
    job.lock()
        .unwrap()
        .log
        .push(format!("rustc did not answer: {failure}"));
    for args in tools::toolchain_repair(&problem) {
        let mut c = Command::new(&rustup);
        c.args(&args);
        if let Some(dir) = dir {
            c.current_dir(dir);
        }
        let result = run(job, ctx, &mut c);
        if args.get(1).map(String::as_str) == Some("uninstall") {
            if let (Err(_), Some(name), Some(toolchains)) =
                (&result, args.get(2), tools::rustup_toolchains())
            {
                let folder = toolchains.join(name);
                if folder.is_dir() {
                    job.lock().unwrap().log.push(format!(
                        "Removing the damaged toolchain folder {}",
                        folder.display()
                    ));
                    let _ = std::fs::remove_dir_all(&folder);
                }
            }
            continue;
        }
        if result.is_err() && job_log_shows_full_drive(job) {
            return Err(rust_drive_full());
        }
        result.map_err(|error| format!("Rust: {error}"))?;
    }
    match check() {
        Ok(version) => {
            job.lock()
                .unwrap()
                .log
                .push("The Rust toolchain answers again.".into());
            Ok(Some(version))
        }
        Err(still) if tools::disk_full(&still) => {
            job.lock().unwrap().log.push(still);
            Err(rust_drive_full())
        }
        Err(still) if tools::download_failed(&still) => {
            job.lock().unwrap().log.push(still);
            Err(RUST_DOWNLOAD_FAILED.to_owned())
        }
        Err(still) => Err(match problem {
            tools::ToolchainProblem::Broken(toolchain)
            | tools::ToolchainProblem::NotInstalled(toolchain) => msg!(
                "Rust's toolchain {toolchain} is damaged and the repair did not work: {still}. Run `rustup toolchain uninstall {toolchain}` and then `rustup toolchain install {toolchain}` in a terminal, or reinstall Rust from rustup.rs, then press Install again."
            ),
            tools::ToolchainProblem::NoDefault => msg!(
                "Rust's toolchain is damaged and the repair did not work: {still}. Run `rustup toolchain uninstall stable` and then `rustup default stable` in a terminal, or reinstall Rust from rustup.rs, then press Install again."
            ),
        }),
    }
}

const RUST_DOWNLOAD_FAILED: &str = msg_str!("Rust could not download the toolchain this project needs: the connection to static.rust-lang.org broke off. Nothing on this PC is damaged. Check the internet connection (a VPN, proxy, firewall or antivirus can block the download), then press Install again.");

fn job_log_shows_full_drive(job: &Arc<Mutex<Job>>) -> bool {
    let job = job.lock().unwrap();
    job.log
        .iter()
        .rev()
        .take(40)
        .any(|line| tools::disk_full(line))
}

fn rust_drive_full() -> String {
    let home = tools::rustup_home();
    let free = home
        .as_deref()
        .and_then(|home| home.ancestors().find(|dir| dir.is_dir()))
        .and_then(free_bytes);
    rust_drive_full_text(home.as_deref(), free)
}

fn rust_drive_full_text(home: Option<&Path>, free: Option<u64>) -> String {
    let folder = home.map_or_else(|| ".rustup".to_owned(), |home| home.display().to_string());
    match free {
        Some(bytes) => {
            let free = format!("{:.1} GB", bytes as f64 / 1_073_741_824.0);
            msg!(
                "The drive with Rust's folder ({folder}) is full: rustup could not unpack the Rust toolchain this project needs, and only {free} is free there. A toolchain takes about 1.5 GB, and the build needs several more. Free at least 5 GB on that drive, then press Install again."
            )
        }
        None => msg!(
            "The drive with Rust's folder ({folder}) is full: rustup could not unpack the Rust toolchain this project needs. A toolchain takes about 1.5 GB, and the build needs several more. Free at least 5 GB on that drive, then press Install again."
        ),
    }
}

#[cfg(test)]
#[test]
fn a_full_drive_names_rusts_folder_and_its_free_space() {
    let home = Path::new("D:/rust/.rustup");
    let text = rust_drive_full_text(Some(home), Some(300 * 1024 * 1024));
    assert!(text.contains("D:/rust/.rustup"), "{text}");
    assert!(text.contains("0.3 GB"), "{text}");
    assert!(!text.contains("damaged"), "{text}");
    let unknown = rust_drive_full_text(None, None);
    assert!(
        unknown.contains(".rustup") && unknown.contains("is full"),
        "{unknown}"
    );
}

const WINDOWS_SDK_LIBS: &[&str] = &[
    "kernel32.lib",
    "dbghelp.lib",
    "advapi32.lib",
    "ntdll.lib",
    "ws2_32.lib",
    "bcrypt.lib",
    "userenv.lib",
    "user32.lib",
    "gdi32.lib",
    "ole32.lib",
    "oleaut32.lib",
    "shell32.lib",
    "uuid.lib",
    "synchronization.lib",
    "crypt32.lib",
    "secur32.lib",
    "winmm.lib",
    "d3d12.lib",
    "dxgi.lib",
    "dxguid.lib",
];

fn windows_sdk_missing(log: &[String]) -> bool {
    log.iter().any(|line| {
        let line = line.to_ascii_lowercase();
        line.contains("lnk1181") && WINDOWS_SDK_LIBS.iter().any(|lib| line.contains(lib))
    })
}

#[cfg(test)]
#[test]
fn a_missing_windows_sdk_is_told_from_the_linker_error() {
    let log = vec![
        "error: linking with `link.exe` failed: exit code: 1181".to_string(),
        "  = note: LINK : fatal error LNK1181: cannot open input file 'kernel32.lib'".to_string(),
    ];
    assert!(windows_sdk_missing(&log));
    let other =
        vec!["  = note: LINK : fatal error LNK1181: cannot open input file 'foo.lib'".to_string()];
    assert!(!windows_sdk_missing(&other));
    let dbghelp = vec![
        "  = note: LINK : fatal error LNK1181: cannot open input file 'dbghelp.lib'".to_string(),
        "error: could not compile `serde` (build script) due to 1 previous error".to_string(),
    ];
    assert!(windows_sdk_missing(&dbghelp));
    assert!(build_failure_hint(&dbghelp)
        .unwrap()
        .contains("Windows SDK"));
}

#[cfg(test)]
#[test]
fn build_failures_with_a_known_cause_are_explained() {
    let lines = |text: &str| text.lines().map(str::to_owned).collect::<Vec<_>>();
    let blocked = lines("error: failed to run custom build command for `quote v1.0.47`\nCaused by:\n  An Application Control policy has blocked this file. (os error 4551)");
    assert!(build_failure_hint(&blocked)
        .unwrap()
        .contains("Smart App Control"));
    let denied = lines("error: failed to open `C:\\Users\\x\\.cargo\\registry\\cache\\index.crates.io-1949cf8c6b5b557f\\mimalloc-0.1.52.crate`\nCaused by:\n  Access is denied. (os error 5)");
    assert!(build_failure_hint(&denied).unwrap().contains(".cargo"));
    assert!(cargo_folder_refused(&lines(
        "warning: failed to write cache, path: C:\\Users\\x\\.cargo\\registry\\index\\i/mi, error: Access is denied. (os error 5)"
    )));
    assert!(!cargo_folder_refused(&lines(
        "Access is denied. (os error 5)"
    )));
    let gnu = lines("  = note: lld: error: unable to find library -lgcc_eh\n          lld: error: unable to find library -lgcc");
    assert!(build_failure_hint(&gnu).unwrap().contains("MinGW"));
    let no_mingw = lines("  error occurred in cc-rs: failed to find tool \"gcc.exe\": program not found (see https://docs.rs/cc/latest/cc/#compile-time-requirements for help)\nwarning: build failed, waiting for other jobs to finish...\nerror: error calling dlltool 'dlltool.exe': program not found\nerror: could not compile `windows-sys` (lib) due to 1 previous error");
    assert!(build_failure_hint(&no_mingw).unwrap().contains("dlltool"));
    assert!(mingw_tools_missing(&lines(
        "error: error calling dlltool 'dlltool.exe': program not found"
    )));
    assert!(!mingw_tools_missing(&lines(
        "warning: unused variable: `gcc`"
    )));
    let no_crt = lines("  = note: some arguments are omitted. use `--verbose` to show all linker arguments\n  = note: LINK : fatal error LNK1104: cannot open file 'msvcrt.lib'");
    assert!(build_failure_hint(&no_crt).unwrap().contains("LNK1104"));
    let hlsl = lines("  C:\\ws\\repos\\git-c5\\apps\\larp\\..\\..\\shaders\\replace\\ecbdc68c0c21db6f.compute.hlsl:199:25: error: cannot refer to class template 'matrix' without a template argument list\n      float3 r2 = asfloat(matrix.Load3(min(mb + 32u, MAX_BYTE)));");
    assert!(build_failure_hint(&hlsl).unwrap().contains(".hlsl"));
    assert!(!shader_source_refused(&lines(
        "warning: shaders/replace/a.compute.hlsl: 2 warnings"
    )));
    assert_eq!(
        same_version_as(Some("v1.2.4-linux"), "v1.2.4".into()),
        "v1.2.4-linux"
    );
    assert_eq!(
        same_version_as(Some("v1.2.4-linux"), "v1.2.5".into()),
        "v1.2.5"
    );
    assert_eq!(same_version_as(None, "v1.2.5".into()), "v1.2.5");
    let no_dxc = lines("error: failed to run custom build command for `larp v0.1.0 (/ws/repos/larpcity_larp/apps/larp)`\n  thread 'main' (89128) panicked at apps/larp/build.rs:155:5:\n  replacement shaders:\n  dxc (dxc) did not start: No such file or directory (os error 2); name the compiler in DXC");
    assert!(build_failure_hint(&no_dxc).unwrap().contains("(dxc)"));
    assert!(!cpp_libraries_missing(&lines(
        "LINK : fatal error LNK1104: cannot open file 'target\\release\\victory.exe'"
    )));
    let sdk = lines(
        "  = note: LINK : fatal error LNK1181: не удается открыть входной файл \"kernel32.lib\"",
    );
    assert!(build_failure_hint(&sdk).unwrap().contains("Windows SDK"));
    let full = lines("error: failed to write `C:\\x\\target\\release\\deps\\libserde.rlib`\nCaused by:\n  There is not enough space on the disk. (os error 112)");
    assert!(build_failure_hint(&full).unwrap().contains("drive is full"));
    let enospc = lines("error: could not write output to /x/target/release/deps/a.o: No space left on device (os error 28)");
    assert!(build_failure_hint(&enospc)
        .unwrap()
        .contains("drive is full"));
    assert_eq!(
        build_failure_hint(&lines("error[E0308]: mismatched types")),
        Some(PROJECT_CODE_BROKEN)
    );
    assert_eq!(
        build_failure_hint(&lines("warning: unused variable: `off`")),
        None
    );
}

#[cfg(test)]
#[test]
fn a_build_that_stops_on_the_projects_own_code_says_its_maker_must_fix_it() {
    let lines = |text: &str| text.lines().map(str::to_owned).collect::<Vec<_>>();
    let rustc = lines("error[E0425]: cannot find function `memo_line` in this scope\nFor more information about this error, try `rustc --explain E0425`.\nerror: could not compile `victory-gpu` (lib) due to 1 previous error; 2 warnings emitted");
    assert_eq!(build_failure_hint(&rustc), Some(PROJECT_CODE_BROKEN));
    let linker = lines("          d3d12_xs.rcgu.o : error LNK2019: unresolved external symbol IsWindowVisible referenced in function cb\n          d3d12_xs.dll : fatal error LNK1120: 7 unresolved externals\nerror: could not compile `d3d12_xs` (lib) due to 1 previous error; 129 warnings emitted");
    assert_eq!(build_failure_hint(&linker), Some(PROJECT_CODE_BROKEN));
    let script = lines("error: failed to run custom build command for `connectedstorageservice_proxystub v0.1.0`\n  thread 'main' (2388) panicked at crates\\compat\\connectedstorageservice_proxystub\\build.rs:5:9:\n  missing input file data/proxy_19041.bin");
    assert_eq!(build_failure_hint(&script), Some(PROJECT_CODE_BROKEN));
    let dependency = lines("error: failed to run custom build command for `openssl-sys v0.9.100`\n  thread 'main' panicked at C:\\Users\\<private>\\.cargo\\registry\\src\\index.crates.io-1\\openssl-sys-0.9.100\\build\\find_normal.rs:190:5:\n  Could not find directory of OpenSSL installation");
    assert_eq!(build_failure_hint(&dependency), None);
    assert_eq!(
        build_failure_hint(&lines("thread 'main' panicked at src/main.rs:1:1")),
        None
    );
    for line in [
        "error[E0463]: can't find crate for `std`",
        "error[E0514]: found crate `serde` compiled by an incompatible version of rustc",
        "error[E0658]: use of unstable library feature `let_chains`",
    ] {
        assert_eq!(build_failure_hint(&lines(line)), None, "{line}");
    }
    let sdk = lines("  = note: LINK : fatal error LNK1181: cannot open input file 'kernel32.lib'\nerror[E0425]: x");
    assert!(build_failure_hint(&sdk).unwrap().contains("Windows SDK"));
    let windows_only = vec![
        "error[E0433]: cannot find module or crate `windows_sys` in this scope".to_owned(),
        WINDOWS_ONLY_PROJECT.to_owned(),
    ];
    assert_eq!(build_failure_hint(&windows_only), None);
}

#[cfg(test)]
#[test]
fn a_build_broken_upstream_falls_back_to_the_release_or_keeps_the_earlier_build() {
    let none: Vec<String> = Vec::new();
    assert!(matches!(
        failed_build(PROJECT_CODE_BROKEN, false, false, &none),
        FailedBuild::TryRelease(_)
    ));
    assert_eq!(
        failed_build(PROJECT_CODE_BROKEN, true, false, &none),
        FailedBuild::KeepOld
    );
    assert_eq!(
        failed_build(PROJECT_CODE_BROKEN, false, true, &none),
        FailedBuild::Stop
    );
    assert!(matches!(
        failed_build("The drive is full", false, false, &none),
        FailedBuild::TryRelease(_)
    ));
    assert!(matches!(
        failed_build("The drive is full", true, false, &none),
        FailedBuild::TryRelease(_)
    ));
    assert_eq!(
        failed_build("The drive is full", false, true, &none),
        FailedBuild::Stop
    );
    let tauri = vec!["resource path `x` doesn't exist".to_owned()];
    assert!(matches!(
        failed_build("cargo ended with exit code: 101", true, false, &tauri),
        FailedBuild::TryRelease(_)
    ));
}

#[cfg(test)]
#[test]
fn a_cargo_lock_left_behind_its_cargo_toml_is_told_from_cargos_refusal() {
    let log = vec![
        "error: cannot update the lock file C:\\x\\Cargo.lock because --locked was passed to prevent this".to_string(),
        "help: to generate the lock file without accessing the network, remove the --locked flag and use --offline instead.".to_string(),
    ];
    assert!(stale_lockfile(&log));
    assert!(!stale_lockfile(&[
        "error[E0308]: mismatched types".to_string()
    ]));
}

#[cfg(test)]
#[test]
fn a_download_after_a_network_error_is_tried_again_then_explained() {
    let job = Arc::new(Mutex::new(Job::default()));
    let ctx = Ctx::new(|| {});
    let tries = std::sync::atomic::AtomicUsize::new(0);
    let failing = || {
        tries.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut c = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args([
                "/C",
                "echo fatal: The requested URL returned error: 504 1>&2 && exit 128",
            ]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args([
                "-c",
                "echo 'fatal: The requested URL returned error: 504' >&2; exit 128",
            ]);
            c
        };
        c.stdin(Stdio::null());
        c
    };
    let started = Instant::now();
    let error = run_download_with(&job, &ctx, failing, || {}, &[0, 0]).unwrap_err();
    assert_eq!(tries.load(std::sync::atomic::Ordering::SeqCst), 3);
    assert!(error.contains("3 times"), "{error}");
    assert!(started.elapsed().as_secs() < 30);
    let lasting = || {
        let mut c = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args(["/C", "echo fatal: repository not found 1>&2 && exit 128"]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", "echo 'fatal: repository not found' >&2; exit 128"]);
            c
        };
        c.stdin(Stdio::null());
        c
    };
    let error = run_download_with(&job, &ctx, lasting, || {}, &[0, 0]).unwrap_err();
    assert!(!error.contains("times"), "{error}");
    assert!(error.contains("no longer available"), "{error}");
    assert!(job.lock().unwrap().taken_down.is_none());
    job.lock().unwrap().repo = Some("owner/gone".into());
    let tries = std::sync::atomic::AtomicUsize::new(0);
    let dmca = || {
        tries.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut c = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args([
                "/C",
                "echo remote: Repository unavailable due to DMCA takedown. 1>&2 && echo fatal: The requested URL returned error: 403 1>&2 && exit 128",
            ]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args([
                "-c",
                "echo 'remote: Repository unavailable due to DMCA takedown.' >&2; echo 'fatal: The requested URL returned error: 403' >&2; exit 128",
            ]);
            c
        };
        c.stdin(Stdio::null());
        c
    };
    let error = run_download_with(&job, &ctx, dmca, || {}, &[0, 0]).unwrap_err();
    assert_eq!(tries.load(std::sync::atomic::Ordering::SeqCst), 1);
    assert_eq!(error, release::TAKEN_DOWN);
    assert!(!error.contains("exit code"), "{error}");
    assert_eq!(
        job.lock().unwrap().taken_down.as_deref(),
        Some("owner/gone")
    );
}

#[cfg(test)]
#[test]
fn a_certificate_git_cannot_check_is_tried_with_the_systems_store_then_explained() {
    let job = Arc::new(Mutex::new(Job::default()));
    let ctx = Ctx::new(|| {});
    let tries = std::sync::atomic::AtomicUsize::new(0);
    let failing = || {
        tries.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let mut c = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args([
                "/C",
                "echo fatal: unable to access 'https://github.com/a/b.git/': SSL certificate problem: unable to get local issuer certificate 1>&2 && exit 128",
            ]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args([
                "-c",
                "echo \"fatal: unable to access 'https://github.com/a/b.git/': SSL certificate problem: unable to get local issuer certificate\" >&2; exit 128",
            ]);
            c
        };
        c.stdin(Stdio::null());
        c
    };
    let error = run_download_with(&job, &ctx, failing, || {}, &[0, 0]).unwrap_err();
    let expected = if cfg!(windows) { 2 } else { 1 };
    assert_eq!(tries.load(std::sync::atomic::Ordering::SeqCst), expected);
    assert!(error.contains("security certificate"), "{error}");
    assert!(!error.contains("exit code"), "{error}");
    if cfg!(windows) {
        let args: Vec<_> = tools::git()
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert!(args
            .windows(2)
            .any(|w| w == ["-c", "http.sslBackend=schannel"]));
    }
}

#[test]
fn a_taken_down_download_marks_its_project_down() {
    let mut projects = vec![listed_project("Owner/Gone"), listed_project("owner/fine")];
    let gone = std::iter::once(project_key("owner/gone")).collect();
    mark_taken_down(&mut projects, &gone);
    assert_eq!(projects[0].listing.nuked.as_deref(), Some(TAKEN_DOWN_NOTE));
    assert!(projects[1].listing.nuked.is_none());
}

fn rollback(job: &Arc<Mutex<Job>>, ctx: &Ctx, p: &Project, l: &Launch) -> Result<(), String> {
    save_guard::before_build_change(job, ctx, p, &l.program_args, "rollback")?;
    stage(job, ctx, msg_str!("Restoring the previous build"));
    previous::swap(&previous_dir(&p.repo), &built_file(&p.repo))
}

pub(crate) fn pad_bridge_roots(repo: &str) -> Vec<PathBuf> {
    vec![repo_dir(repo), target_dir(repo)]
}

fn uninstall(job: &Arc<Mutex<Job>>, ctx: &Ctx, p: &Project, l: &Launch) -> Result<(), String> {
    if p.local_exe.is_some() {
        return Err("this build was not installed by DVR Launcher".into());
    }
    save_guard::before_build_change(job, ctx, p, &l.program_args, "uninstall")?;
    stage(job, ctx, msg_str!("Uninstalling"));
    crate::pad_bridge::remove_placed(&workspace(), &pad_bridge_roots(&p.repo));
    uninstall_release(job, p);
    let mut moved = false;
    for dir in [
        repo_dir(&p.repo),
        target_dir(&p.repo),
        project_cache(&p.repo),
        previous_dir(&p.repo),
        kept_dir(&p.repo),
    ] {
        if dir.exists() {
            job.lock()
                .unwrap()
                .log
                .push(format!("removing {}", dir.display()));
            ctx.request_repaint();
            if crate::platform::is_dir_link(&dir) {
                remove_tree_forcibly(&dir, &|line| job.lock().unwrap().log.push(line))?;
            } else if move_to_trash_in(&move_files::trash_of(&dir), &dir).is_some() {
                moved = true;
            } else {
                remove_tree_forcibly(&dir, &|line| job.lock().unwrap().log.push(line))?;
            }
        }
    }
    if moved {
        empty_trash_in_background();
    }
    Ok(())
}

fn move_to_trash_in(trash: &Path, dir: &Path) -> Option<PathBuf> {
    std::fs::create_dir_all(trash).ok()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let name = dir.file_name()?.to_string_lossy();
    let kind = dir
        .parent()
        .and_then(Path::file_name)
        .map(|kind| kind.to_string_lossy().into_owned())
        .unwrap_or_default();
    let to = trash.join(format!("{kind}-{name}-{stamp}"));
    if std::fs::rename(dir, &to).is_ok() {
        return Some(to);
    }
    stop_programs_under(dir);
    std::fs::rename(dir, &to).ok().map(|()| to)
}

pub(crate) fn empty_trash_in_background() {
    static RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if RUNNING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let trash: Vec<PathBuf> = move_files::bases()
            .iter()
            .map(|base| base.join("trash"))
            .collect();
        loop {
            let entries: Vec<PathBuf> = trash
                .iter()
                .filter_map(|dir| std::fs::read_dir(dir).ok())
                .flatten()
                .flatten()
                .map(|entry| entry.path())
                .collect();
            if entries.is_empty() {
                break;
            }
            let mut removed = false;
            for path in entries {
                removed |= remove_tree_forcibly(&path, &|_| {}).is_ok();
            }
            if !removed {
                break;
            }
        }
        for dir in &trash {
            let _ = std::fs::remove_dir(dir);
        }
        RUNNING.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

#[test]
fn an_uninstalled_folder_is_moved_aside_and_then_deleted() {
    let root = std::env::temp_dir().join(format!("vilauncher-trash-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let dir = root.join("target").join("owner_repo");
    std::fs::create_dir_all(dir.join("release")).unwrap();
    std::fs::write(dir.join("release").join("victory.exe"), b"MZ").unwrap();
    let to = move_to_trash_in(&root.join("trash"), &dir).unwrap();
    assert!(!dir.exists());
    assert!(to.starts_with(root.join("trash")));
    assert!(to
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("target-owner_repo-"));
    remove_tree_forcibly(&to, &|_| {}).unwrap();
    assert!(!to.exists());
    std::fs::remove_dir_all(root).unwrap();
}

fn uninstall_release(job: &Arc<Mutex<Job>>, p: &Project) {
    let target = target_dir(&p.repo);
    let Some(record) = release::read(&target) else {
        return;
    };
    let app = target.join(release::FOLDER).join("app");
    crate::platform::stop_programs_under(&app);
    let command = match record.kind {
        release::Kind::Setup => release::uninstaller(&app),
        release::Kind::Msi => {
            let package = target
                .join(release::FOLDER)
                .join("download")
                .join(&record.asset);
            package.is_file().then(|| {
                (
                    crate::platform::system_tool("msiexec.exe"),
                    format!("/x \"{}\" /passive /norestart", package.display()),
                )
            })
        }
        release::Kind::Zip
        | release::Kind::Program
        | release::Kind::Repo
        | release::Kind::Source => None,
    };
    if let Some((program, arguments)) = command {
        let line = match crate::platform::run_setup(&program, &arguments) {
            Ok(0) => format!("Ran the uninstaller of {}", record.asset),
            Ok(code) => format!(
                "The uninstaller of {} ended with exit code {code}",
                record.asset
            ),
            Err(not) => format!(
                "Could not run the uninstaller of {}: {}",
                record.asset,
                not.say(&shown_name(&program))
            ),
        };
        job.lock().unwrap().log.push(line);
    }
}

fn remove_tree_forcibly(dir: &Path, log: &dyn Fn(String)) -> Result<(), String> {
    if crate::platform::is_dir_link(dir) {
        log(format!(
            "removing the link {} (the folder it points to stays)",
            dir.display()
        ));
        return crate::platform::remove_dir_link(dir).map_err(|error| {
            msg!(
                "could not remove {path}: {error}",
                path = dir.display(),
                error = error
            )
        });
    }
    if std::fs::remove_dir_all(dir).is_ok() || !dir.exists() {
        return Ok(());
    }
    let mut last = None;
    for attempt in 1..=10u64 {
        stop_programs_under(dir);
        clear_read_only(dir);
        match std::fs::remove_dir_all(dir) {
            Ok(()) => return Ok(()),
            Err(_) if !dir.exists() => return Ok(()),
            Err(error) => {
                log(format!("still busy ({attempt}/10): {error}"));
                last = Some(error);
                std::thread::sleep(std::time::Duration::from_millis(400 * attempt));
            }
        }
    }
    Err(msg!(
        "could not remove {path}: {error}",
        path = dir.display(),
        error = last.map(|e| e.to_string()).unwrap_or_default()
    ))
}

#[test]
fn removing_a_found_build_removes_only_its_link() {
    let root = std::env::temp_dir().join(format!("vilauncher-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let theirs = root.join("Downloads").join("CNF-Larp");
    std::fs::create_dir_all(theirs.join(".git").join("objects")).unwrap();
    std::fs::write(theirs.join("Cargo.toml"), b"[workspace]").unwrap();
    let object = theirs.join(".git").join("objects").join("pack.idx");
    std::fs::write(&object, b"object").unwrap();
    let mut perm = std::fs::metadata(&object).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&object, perm).unwrap();
    let link = root.join("workspace").join("repos").join("cnf");
    crate::platform::create_dir_link(&theirs, &link).unwrap();
    assert!(crate::platform::is_dir_link(&link) && link.join("Cargo.toml").is_file());
    assert!(!crate::platform::is_dir_link(&theirs));

    remove_tree_forcibly(&link, &|_| {}).unwrap();
    assert!(!link.exists() && !crate::platform::is_dir_link(&link));
    assert!(
        theirs.join("Cargo.toml").is_file(),
        "the player's folder must stay"
    );
    assert!(object.is_file(), "its git objects too");

    crate::platform::create_dir_link(&theirs, &link).unwrap();
    let trashed = move_to_trash_in(&root.join("trash"), &link).unwrap();
    remove_tree_forcibly(&trashed, &|_| {}).unwrap();
    assert!(theirs.join("Cargo.toml").is_file() && object.is_file());

    clear_read_only(&root);
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn uninstall_removes_read_only_files_too() {
    let root = std::env::temp_dir().join(format!("vilauncher-uninstall-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let objects = root.join("repo").join(".git").join("objects");
    std::fs::create_dir_all(&objects).unwrap();
    let file = objects.join("pack.idx");
    std::fs::write(&file, b"object").unwrap();
    let mut perm = std::fs::metadata(&file).unwrap().permissions();
    perm.set_readonly(true);
    std::fs::set_permissions(&file, perm).unwrap();

    remove_tree_forcibly(&root.join("repo"), &|_| {}).unwrap();
    assert!(!root.join("repo").exists());
    std::fs::remove_dir_all(root).ok();
}

#[cfg(test)]
fn listed_project(repo: &str) -> Project {
    Project {
        custom: false,
        repo: repo.into(),
        ..test_project()
    }
}

#[test]
fn a_taken_down_or_missing_project_stays_in_the_list_marked_down() {
    let body = serde_json::json!({ "efforts": [
        { "repo": "owner/live", "name": "Live", "stats": { "missing": false } },
        { "repo": "owner/nuked", "name": "Nuked",
          "nuked": { "at": "2026-12-01", "note": "Disabled by a DMCA notice.", "show": true },
          "stats": { "missing": true, "archived": false } },
        { "repo": "owner/missing", "name": "Missing", "stats": { "missing": true } },
        { "repo": "owner/archived", "name": "Archived", "stats": { "archived": true } },
        { "repo": "owner/mirrored", "name": "Mirrored",
          "stats": { "missing": true, "missingStatus": 451 },
          "mirror": "git.example.org/github/owner--mirrored", "nuked": null },
    ]});
    let list = parse_list("VIPortLive", &body).unwrap();
    let note = |repo: &str| {
        list.iter()
            .find(|p| p.repo == repo)
            .map(|p| p.listing.nuked.clone())
    };
    assert_eq!(note("owner/live"), Some(None));
    assert_eq!(
        note("owner/nuked"),
        Some(Some("Disabled by a DMCA notice.".into()))
    );
    assert_eq!(note("owner/missing"), Some(Some(MISSING_NOTE.into())));
    assert_eq!(note("owner/archived"), None);
    assert_eq!(note("owner/mirrored"), Some(None));
    let mirrored = list.iter().find(|p| p.repo == "owner/mirrored").unwrap();
    let link = "https://git.example.org/github/owner--mirrored";
    assert_eq!(mirrored.listing.mirror.as_deref(), Some(link));
    assert_eq!(mirrored.clone_url(), link);
    assert_eq!(mirrored.web_url(), link);
    assert!(mirrored.off_github());
    let mut projects = vec![mirrored.clone()];
    let gone = [project_key("owner/mirrored")].into_iter().collect();
    mark_taken_down(&mut projects, &gone);
    assert!(projects[0].listing.nuked.is_none());
}

#[test]
fn an_installed_project_stays_when_the_list_drops_or_takes_it_down() {
    let installed = |repo: &str| repo != "owner/uninstalled";
    let list = [
        listed_project("owner/kept"),
        listed_project("owner/uninstalled"),
    ];
    let first = keep_installed(&[], &list, installed);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].repo, "owner/kept");
    assert!(first[0].listing.nuked.is_none());
    let dropped = keep_installed(&first, &[], installed);
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].repo, "owner/kept");
    assert_eq!(dropped[0].listing.nuked.as_deref(), Some(REMOVED_NOTE));
    let back = keep_installed(&dropped, &[listed_project("owner/kept")], installed);
    assert_eq!(back.len(), 1);
    assert!(back[0].listing.nuked.is_none());
    let gone = keep_installed(&dropped, &[], |_| false);
    assert!(gone.is_empty());
}

#[cfg(test)]
#[test]
fn activity_builds_are_read_in_rank_order() {
    let body = serde_json::json!({ "builds": [
        { "id": "b", "name": "Second", "rank": 2, "verified": false, "vendors": ["amd"],
          "summary": "Runs.", "benchmark": { "avgFps": 20.5 },
          "repo": { "url": "https://github.com/owner/second", "stars": 3, "eventsLast7d": 1 },
          "retiredAt": null, "url": "https://activity.wtf/builds/b" },
        { "id": "a", "name": "First", "rank": 1, "verified": true, "vendors": ["nvidia"],
          "summary": "", "benchmark": null,
          "repo": { "url": "https://github.com/owner/first", "stars": 42, "eventsLast7d": 3 },
          "retiredAt": null, "url": "https://activity.wtf/builds/a" },
        { "id": "old", "name": "Old", "rank": 3,
          "repo": { "url": "https://github.com/owner/old" },
          "retiredAt": "2026-12-01T00:00:00Z", "url": "https://activity.wtf/builds/old" },
        { "id": "norepo", "name": "No repo", "rank": 4, "repo": null, "retiredAt": null }
    ], "url": "https://activity.wtf/" });
    let list = parse_activity(&body).unwrap();
    let repos: Vec<&str> = list.iter().map(|p| p.repo.as_str()).collect();
    assert_eq!(repos, ["owner/first", "owner/second"]);
    assert!(list[0].verified);
    assert_eq!(list[0].gpu, ["nvidia"]);
    assert_eq!(list[0].fps, None);
    assert_eq!(list[1].fps, Some(20.5));
    assert_eq!(list[0].listing.stars, Some(42));
    let info = list[0].listing.activity.as_ref().unwrap();
    assert_eq!(info.id, "a");
    assert_eq!(info.events_7d, Some(3));
    assert_eq!(
        list[1]
            .listing
            .activity
            .as_ref()
            .unwrap()
            .bench_gpu
            .as_deref(),
        None
    );
    assert_eq!(
        list[0].listing.url.as_deref(),
        Some("https://activity.wtf/builds/a")
    );
    let bare = serde_json::Value::Array(body["builds"].as_array().unwrap().clone());
    assert_eq!(parse_activity(&bare).unwrap().len(), 2);
    assert!(parse_activity(&serde_json::json!({ "error": "Missing key." })).is_err());
}

#[cfg(test)]
#[test]
fn takedowns_from_viportlive_are_laid_over_activity() {
    let activity = vec![
        Project {
            repo: "Owner/Ranked".into(),
            verified: true,
            fps: Some(30.0),
            ..test_project()
        },
        Project {
            repo: "owner/plain".into(),
            ..test_project()
        },
    ];
    let mut ranked = Project {
        repo: "owner/ranked".into(),
        branch: Some("dev".into()),
        render: Some(7.0),
        ..test_project()
    };
    ranked.listing.id = Some("ranked".into());
    ranked.listing.mirror = Some("https://codeberg.org/owner/ranked".into());
    let mut gone = Project {
        repo: "owner/gone".into(),
        ..test_project()
    };
    gone.listing.nuked = Some("Disabled by a DMCA notice.".into());
    let unlisted = Project {
        repo: "owner/unlisted".into(),
        ..test_project()
    };
    let list = merge_activity(activity, vec![unlisted, gone, ranked]);
    let repos: Vec<&str> = list.iter().map(|p| p.repo.as_str()).collect();
    assert_eq!(repos, ["Owner/Ranked", "owner/plain", "owner/gone"]);
    assert_eq!(list[0].branch.as_deref(), Some("dev"));
    assert_eq!(list[0].render, Some(7.0));
    assert_eq!(list[0].fps, Some(30.0));
    assert_eq!(list[0].listing.id.as_deref(), Some("ranked"));
    assert!(list[0].listing.mirror.is_some());
    assert!(list[1].listing.nuked.is_none());
    assert_eq!(
        list[2].listing.nuked.as_deref(),
        Some("Disabled by a DMCA notice.")
    );
}

#[cfg(test)]
fn test_project() -> Project {
    Project {
        listing: Listing::default(),
        name: "Test".into(),
        repo: "owner/test".into(),
        branch: None,
        gpu: Vec::new(),
        fps: None,
        render: None,
        verified: false,
        summary: String::new(),
        local_exe: None,
        archive_exe: None,
        download: None,
        custom: true,
        highlights: Vec::new(),
        blockers: Vec::new(),
    }
}

#[test]
fn a_project_that_left_github_takes_nothing_from_its_github_releases() {
    let job = Arc::new(Mutex::new(Job::default()));
    let launch = test_launch(std::env::temp_dir().join("vilauncher-no-game"));
    for listing in [
        Listing {
            mirror: Some("https://git.example.org/owner/test".into()),
            ..Listing::default()
        },
        Listing {
            nuked: Some(TAKEN_DOWN_NOTE.into()),
            ..Listing::default()
        },
    ] {
        let p = Project {
            listing,
            repo: "owner/test".into(),
            custom: false,
            ..test_project()
        };
        assert!(p.off_github());
        assert!(matches!(release_for(&job, &p, &launch), Ok(None)));
    }
    assert!(job
        .lock()
        .unwrap()
        .log
        .iter()
        .all(|line| line.contains("no longer on GitHub")));
}

#[test]
fn auto_approve_goes_off_with_agent_access_or_developer_mode() {
    let mut s: Saved = serde_json::from_str(
        r#"{"developer_mode":true,"agent_access":true,"agent_runner_auto_approve":true}"#,
    )
    .unwrap();
    s.agent_gates_changed();
    assert!(s.agent_runner_auto_approve);
    s.agent_access = false;
    s.agent_gates_changed();
    assert!(!s.agent_runner_auto_approve);
    s.agent_access = true;
    s.agent_runner_auto_approve = true;
    s.developer_mode = false;
    s.agent_gates_changed();
    assert!(s.agent_runner_auto_approve);
    s.agent_access = false;
    s.agent_gates_changed();
    assert!(!s.agent_runner_auto_approve);
    assert!(!Saved::default().agent_runner_auto_approve);
    crate::agent_runner::set_auto_approve(false);
}

#[test]
fn protection_has_no_switch_and_old_settings_still_load() {
    for old in [
        r#"{"save_protection":true,"agent_access":true}"#,
        r#"{"save_protection":false}"#,
    ] {
        let settings: Saved = serde_json::from_str(old).unwrap();
        let json = serde_json::to_string(&settings).unwrap();
        assert!(!json.contains("save_protection"), "{json}");
    }
    let fresh = serde_json::to_string(&Saved::default()).unwrap();
    assert!(!fresh.contains("save_protection"), "{fresh}");
    assert!(
        serde_json::from_str::<Action>(r#"{"type":"set_save_protection","enabled":true}"#).is_err()
    );
}

#[cfg(test)]
fn in_child(test: &str, var: &str) -> Option<PathBuf> {
    if let Some(root) = std::env::var_os(var) {
        return Some(PathBuf::from(root));
    }
    let root = std::env::temp_dir().join(format!(
        "dvr-{}-{}-{}",
        var.to_ascii_lowercase(),
        std::process::id(),
        crate::save_fs::nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let result = Command::new(std::env::current_exe().unwrap())
        .env(var, &root)
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert!(
        result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    None
}

#[cfg(test)]
fn pinned_copies(repo: &str, reason: &str) -> Vec<PathBuf> {
    let store = save_guard::store(repo);
    store
        .list()
        .into_iter()
        .filter(|copy| copy.reason == reason && copy.pins.iter().any(|pin| pin == reason))
        .map(|copy| store.root.join(copy.id))
        .collect()
}

#[cfg(test)]
fn story_now(data: &Path) -> crate::save_fs::Fingerprint {
    crate::save_store::story_fingerprint(&crate::save_store::Source::of(data)).unwrap()
}

#[cfg(test)]
fn copy_content(dir: &Path) -> crate::save_fs::Fingerprint {
    crate::save_store::story_fingerprint(&crate::save_store::Source {
        data: dir.to_path_buf(),
        saves: dir.join("saves"),
        storage: dir.join("storage"),
        story: String::new(),
    })
    .unwrap()
}

#[test]
fn every_build_change_takes_a_pinned_copy_first() {
    let Some(root) = in_child(
        "launcher::every_build_change_takes_a_pinned_copy_first",
        "DVR_TEST_BUILD_CHANGE_COPIES",
    ) else {
        return;
    };
    set_install_dir(root.to_str().unwrap());
    let ctx = Ctx::new(|| {});
    let job = Arc::new(Mutex::new(Job::default()));
    let mut launch = test_launch(root.join("no-game"));
    let project = Project {
        repo: "archive://fixture".into(),
        ..test_project()
    };
    let data = project_data(&project.repo);
    crate::save_store::tests::put_story(&data, "Slot01", "Chapter 4", b"boat mission");
    let before = story_now(&data);
    let update = install(&job, &ctx, &project, true, &mut launch).unwrap_err();
    assert!(
        update.contains("imported source folder is missing"),
        "{update}"
    );
    let copies = pinned_copies(&project.repo, "update");
    assert_eq!(copies.len(), 1);
    assert_eq!(copy_content(&copies[0]), before);

    crate::save_store::tests::put_story(&data, "Slot02", "Chapter 5", b"jason's house");
    let before = story_now(&data);
    let revert = rollback(&job, &ctx, &project, &launch).unwrap_err();
    assert_eq!(revert, "No previous build is kept for this project.");
    let copies = pinned_copies(&project.repo, "rollback");
    assert_eq!(copies.len(), 1);
    assert_eq!(copy_content(&copies[0]), before);

    crate::save_store::tests::put_story(&data, "Slot03", "Chapter 6", b"keys");
    let before = story_now(&data);
    uninstall(&job, &ctx, &project, &launch).unwrap();
    let copies = pinned_copies(&project.repo, "uninstall");
    assert_eq!(copies.len(), 1);
    assert_eq!(copy_content(&copies[0]), before);
    assert_eq!(story_now(&data), before);

    let found = root.join("Other Launcher").join("build");
    std::fs::create_dir_all(&found).unwrap();
    let exe = found.join("victory.exe");
    std::fs::write(&exe, b"MZ").unwrap();
    let theirs = Project {
        repo: "archive://found".into(),
        local_exe: Some(exe.display().to_string()),
        ..test_project()
    };
    FOUND_DATA
        .lock()
        .unwrap()
        .insert(project_key(&theirs.repo), found.join("data"));
    crate::save_store::tests::put_story(&found.join("data"), "Slot09", "Chapter 9", b"theirs");
    let before = story_now(&found.join("data"));
    launch.found_exe = Some(exe);
    let update = install(&job, &ctx, &theirs, true, &mut launch).unwrap_err();
    assert!(update.contains("no download for this PC"), "{update}");
    let copies = pinned_copies(&theirs.repo, "update");
    assert_eq!(copies.len(), 1);
    assert_eq!(copy_content(&copies[0]), before);
    assert_eq!(story_now(&found.join("data")), before);
    assert!(job.lock().unwrap().story_blocked.is_none());
}

#[test]
fn a_failed_copy_stops_an_update_with_try_again_and_a_damaged_pointer_does_not() {
    let Some(root) = in_child(
        "launcher::a_failed_copy_stops_an_update_with_try_again_and_a_damaged_pointer_does_not",
        "DVR_TEST_FAILED_COPY",
    ) else {
        return;
    };
    set_install_dir(root.to_str().unwrap());
    let ctx = Ctx::new(|| {});
    let job = Arc::new(Mutex::new(Job::default()));
    let mut launch = test_launch(root.join("no-game"));
    let project = Project {
        repo: "archive://fixture".into(),
        ..test_project()
    };
    let data = project_data(&project.repo);
    crate::save_store::tests::put_story(&data, "Slot01", "Chapter 4", b"boat mission");
    let store = save_import::backup_root(&project.repo);
    std::fs::create_dir_all(store.parent().unwrap()).unwrap();
    std::fs::write(&store, b"not a folder").unwrap();

    let stopped = install(&job, &ctx, &project, true, &mut launch).unwrap_err();
    assert!(
        stopped.starts_with("Your story could not be copied first: "),
        "{stopped}"
    );
    assert_eq!(
        job.lock()
            .unwrap()
            .story_blocked
            .as_ref()
            .map(|(change, _)| change.as_str()),
        Some("update")
    );
    let revert = rollback(&job, &ctx, &project, &launch).unwrap_err();
    assert!(
        revert.starts_with("Your story could not be copied first: "),
        "{revert}"
    );

    save_guard::allow_once(&project.repo, "update");
    let update = install(&job, &ctx, &project, true, &mut launch).unwrap_err();
    assert!(
        update.contains("imported source folder is missing"),
        "{update}"
    );
    let again = install(&job, &ctx, &project, true, &mut launch).unwrap_err();
    assert!(
        again.starts_with("Your story could not be copied first: "),
        "{again}"
    );

    std::fs::remove_file(&store).unwrap();
    std::fs::write(data.join("active-save"), b"invalid").unwrap();
    let update = install(&job, &ctx, &project, true, &mut launch).unwrap_err();
    assert!(
        update.contains("imported source folder is missing"),
        "{update}"
    );
    assert!(!data.join("active-save").exists());
    let copies = pinned_copies(&project.repo, "update");
    assert_eq!(copies.len(), 1);
    assert_eq!(copy_content(&copies[0]), story_now(&data));
}

#[cfg(test)]
fn test_launch(dir: PathBuf) -> Launch {
    Launch {
        game_dir: dir,
        keep_game_settings: false,
        series_s: true,
        scale: 0.5,
        output: OutputResolution::Default,
        extra: String::new(),
        use_script_defaults: false,
        foxhound_preset: false,
        script_switches: false,
        fullscreen: false,
        warm_first: false,
        pipelines: false,
        ingame_bar: false,
        start_hold: false,
        play_mode: false,
        quit_hotkey: crate::quit_hotkey::Setting::default(),
        vicemods_preset: None,
        args: Vec::new(),
        program_args: Vec::new(),
        graphics: GraphicsSettings {
            series_s: true,
            render_scale: 0.5,
            fix_8gb: true,
            bright_shadows: true,
            fullscreen: false,
            output: OutputResolution::Default,
            memory: MemorySaver::Normal,
            runtime: Default::default(),
        },
        gpu_vendor: Some("nvidia"),
        hardware: Default::default(),
        vram_gb: None,
        fsr_dll: None,
        metalfx: None,
        log_history: false,
        verbose: false,
        diagnostics: false,
        found_exe: None,
        found_keys: Default::default(),
        keys_elsewhere: Default::default(),
        auto: None,
        console_auto: false,
        fast_shaders: false,
        read_ahead: false,
        ready_builds: false,
        share_reports: None,
        dlss_guard: None,
        nvidia_files: false,
        compiler_runs_out: false,
        controls_preset: false,
        native: false,
        driver: None,
    }
}

#[test]
fn the_game_folder_is_found_again_with_every_file() {
    let root = std::env::temp_dir().join(format!("vilauncher-find-game-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let real = root.join("real");
    std::fs::create_dir_all(&real).unwrap();
    for name in REQUIRED {
        std::fs::write(real.join(name), b"file").unwrap();
    }
    let mut launch = test_launch(root.clone());
    assert!(!game_files_ok(&launch.game_dir));
    fix_game_files(&mut launch, &|_| {}).unwrap();
    assert_eq!(launch.game_dir, real);
    assert!(game_files_ok(&launch.game_dir));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_partial_copy_does_not_hide_the_whole_game_folder() {
    let root = std::env::temp_dir().join(format!("vilauncher-partial-game-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let partial = root.join("a-partial");
    let real = root.join("b-real");
    std::fs::create_dir_all(&partial).unwrap();
    std::fs::create_dir_all(&real).unwrap();
    std::fs::write(partial.join(EXE_NAME), b"file").unwrap();
    for name in REQUIRED {
        std::fs::write(real.join(name), b"file").unwrap();
    }
    assert_eq!(missing_game_files(&real), Vec::<&str>::new());
    assert_eq!(missing_game_files(&partial).len(), REQUIRED.len() - 1);
    let mut launch = test_launch(partial.clone());
    let lines = Mutex::new(Vec::new());
    let error =
        fix_game_files_in(&mut launch, &[], &|line| lines.lock().unwrap().push(line)).unwrap_err();
    assert!(lines.lock().unwrap()[0].contains("shaders.rpf"));
    assert!(error.contains(&partial.display().to_string()));
    assert!(error.contains("shaders.rpf"));
    let mut launch = test_launch(root.clone());
    fix_game_files(&mut launch, &|_| {}).unwrap();
    assert_eq!(launch.game_dir, real);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn with_no_game_folder_chosen_the_search_starts_at_home_and_the_drives() {
    let home = PathBuf::from(if cfg!(windows) {
        r"C:\Users\me"
    } else {
        "/home/me"
    });
    let roots: Vec<PathBuf> = if cfg!(windows) {
        vec![r"C:\".into(), r"D:\".into(), r"c:\".into()]
    } else {
        vec![
            "/media/me/SSD".into(),
            "/mnt/games".into(),
            "/media/me/SSD/".into(),
        ]
    };
    let places = game_search_places(Path::new(""), Some(home.clone()), roots.clone());
    assert_eq!(
        places,
        vec![home.clone(), roots[0].clone(), roots[1].clone()]
    );
    let line = game_search_start(Path::new(""), &places);
    assert!(line.starts_with("No game folder is chosen. Searching for the game files in "));
    assert!(line.contains(&home.display().to_string()));
    assert!(!line.contains(" onwards"));
    let places = game_search_places(&home, Some(home.clone()), roots.clone());
    assert_eq!(places, vec![roots[0].clone(), roots[1].clone()]);
    let line = game_search_start(&home, &places);
    assert!(line.contains(&format!("from {} onwards, then in ", home.display())));
    assert!(game_search_places(Path::new(""), None, Vec::new()).is_empty());
    assert_eq!(
        game_search_start(Path::new(""), &[]),
        "No game folder is chosen and there is no drive to search."
    );
}

#[test]
fn same_folder_ignores_a_trailing_separator() {
    assert!(same_folder(Path::new("/home/me/"), Path::new("/home/me")));
    assert!(same_folder(Path::new("/"), Path::new("/")));
    assert!(!same_folder(Path::new(""), Path::new("")));
    assert!(!same_folder(Path::new("/home/me"), Path::new("/home/meg")));
    if cfg!(windows) {
        assert!(same_folder(
            Path::new(r"C:\Users\Me"),
            Path::new(r"c:\users\me\")
        ));
    }
}

#[test]
fn the_game_is_found_four_folders_down_in_a_searched_place() {
    let root =
        std::env::temp_dir().join(format!("vilauncher-search-places-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let home = root.join("home");
    let game = home.join("Downloads").join("copy").join("title");
    std::fs::create_dir_all(&game).unwrap();
    for name in REQUIRED {
        std::fs::write(game.join(name), b"file").unwrap();
    }
    let drive = root.join("drive");
    let partial = drive.join("a").join("b").join("c");
    std::fs::create_dir_all(&partial).unwrap();
    std::fs::write(partial.join(EXE_NAME), b"file").unwrap();
    let mut launch = test_launch(PathBuf::new());
    let lines = Mutex::new(Vec::new());
    fix_game_files_in(&mut launch, &[home.clone(), drive.clone()], &|line| {
        lines.lock().unwrap().push(line)
    })
    .unwrap();
    assert_eq!(launch.game_dir, game);
    assert!(lines.lock().unwrap()[0].starts_with("No game folder is chosen. Searching"));
    let mut launch = test_launch(PathBuf::new());
    let error = fix_game_files_in(&mut launch, std::slice::from_ref(&drive), &|_| {}).unwrap_err();
    assert!(error.contains(&partial.display().to_string()), "{error}");
    assert!(error.contains("MicrosoftGame.Config"), "{error}");
    let empty = root.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let error = fix_game_files_in(&mut launch, std::slice::from_ref(&empty), &|_| {}).unwrap_err();
    assert!(
        error.contains(&format!("was found in {}, 4 folders down", empty.display())),
        "{error}"
    );
    assert_eq!(
        fix_game_files_in(&mut launch, &[], &|_| {}).unwrap_err(),
        "There was no drive to search. Choose your game folder with Browse."
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn an_out_of_memory_fix_lowers_and_records_the_settings() {
    let job = Arc::new(Mutex::new(Job::default()));
    let p = test_project();
    let mut launch = test_launch(PathBuf::from("x"));
    launch.graphics.series_s = false;
    launch.graphics.fix_8gb = false;
    launch.graphics.render_scale = 0.75;
    launch.graphics.output = OutputResolution::P2160;
    launch.series_s = false;
    launch.scale = 0.75;
    launch.output = OutputResolution::P2160;

    fix_graphics(&job, &p, &mut launch, true).unwrap();
    assert_eq!(launch.graphics.render_scale, 0.25);
    assert!(launch.graphics.fix_8gb && launch.graphics.series_s);
    assert_eq!(launch.graphics.output, OutputResolution::P1080);
    assert!(launch.extra.contains("VICTORY_TEXTURE_DROP_MIPS"));
    let saved = job.lock().unwrap().adjusted_graphics.take();
    assert_eq!(saved.map(|(_, g)| g.render_scale), Some(0.25));
}

#[test]
fn a_repo_switch_replaces_a_players_value_and_keeps_other_lines() {
    let merged = merge_switches(
        "VICTORY_OTHER=1\nVICTORY_BVH_BUILDER=1\nVICTORY_LAST=2",
        &[("VICTORY_BVH_BUILDER".into(), "0".into())],
    );
    assert_eq!(
        merged,
        "VICTORY_OTHER=1\nVICTORY_BVH_BUILDER=0\nVICTORY_LAST=2"
    );
    assert!(merged.contains("VICTORY_OTHER=1"));
}

#[test]
fn a_broken_cache_is_deleted_and_checked() {
    let p = Project {
        repo: format!("test/broken-cache-{}", std::process::id()),
        ..test_project()
    };
    let dir = workspace().join("cache").join(slug(&p.repo));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("pipelines")).unwrap();
    std::fs::write(dir.join("pipelines").join("host-pipelines.bin"), b"bad").unwrap();
    let job = Arc::new(Mutex::new(Job::default()));

    let done = fix_cache(&p, &job, Path::new("")).unwrap();
    assert!(done.contains("Deleted"));
    assert!(!dir.exists());
}

#[allow(clippy::permissions_set_readonly_false)]
fn clear_read_only(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if let Ok(meta) = std::fs::symlink_metadata(&path) {
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                clear_read_only(&path);
            }
            let mut perm = meta.permissions();
            if perm.readonly() {
                perm.set_readonly(false);
                let _ = std::fs::set_permissions(&path, perm);
            }
        }
    }
    if let Ok(meta) = std::fs::metadata(dir) {
        let mut perm = meta.permissions();
        if perm.readonly() {
            perm.set_readonly(false);
            let _ = std::fs::set_permissions(dir, perm);
        }
    }
}

fn stop_programs_under(dir: &Path) {
    crate::platform::stop_programs_under(dir);
}

const MIXED_BUILD: &str = "Incompatible lighting-tile shaders";
const FILES_GONE: &str = "Files of this port are missing: ";

fn files_gone(files: &[String]) -> String {
    let mut shown = files.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
    if files.len() > 4 {
        shown.push_str(" ...");
    }
    msg!("Files of this port are missing: {shown}. An antivirus often removes them after the install: look in Windows Security, Protection history. Then install the port again.")
}

fn runnable(path: PathBuf) -> Result<PathBuf, String> {
    let bundle = path.extension().is_some_and(|ext| ext == "app") && path.is_dir();
    if !bundle && !path.is_file() {
        return Err(files_gone(&[shown_name(&path)]));
    }
    if !bundle {
        if crate::platform::binary_kind(&path) == crate::platform::Binary::Windows
            && cfg!(target_os = "macos")
            && crate::runner::current().is_none()
        {
            let program = path.display();
            return Err(msg!(
                "{program} is a Windows program. Choose a runner (CrossOver or Wine) in Settings under Windows builds on this Mac, or build the project from source on macOS."
            ));
        }
        if crate::platform::binary_kind(&path) == crate::platform::Binary::Windows
            && cfg!(target_os = "linux")
            && crate::runner::current().is_none()
        {
            return Err(crate::runner::NO_PROTON.to_owned());
        }
        crate::platform::make_executable(&path);
        if crate::platform::is_quarantined(&path) {
            crate::platform::clear_quarantine(&path);
            if crate::platform::is_quarantined(&path) {
                return Err(format!(
                    "macOS still holds {} in quarantine. Allow it in System Settings > Privacy & Security, or run: xattr -dr com.apple.quarantine \"{}\"",
                    path.display(),
                    path.display()
                ));
            }
        }
    }
    Ok(path)
}

fn runtimes_in(dir: &Path, except: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.as_path() != except && path.is_file())
        .filter(|path| crate::dvr_mod_install::Family::of(path).is_some())
        .collect();
    found.sort();
    found
}

pub(crate) fn runtime_beside(exe: &Path) -> Option<PathBuf> {
    if crate::dvr_mod_install::Family::of(exe).is_some() {
        return None;
    }
    let dir = exe.parent()?;
    let name = exe.file_stem()?.to_string_lossy().to_ascii_lowercase();
    if crate::own_launcher::is_launcher_name(&name) {
        if let Some(found) = runtimes_in(dir, exe).into_iter().next() {
            return Some(found);
        }
    }
    match runtimes_in(&dir.join("bin"), exe).as_slice() {
        [only] => Some(only.clone()),
        _ => None,
    }
}

fn runtime_not_front_end(exe: PathBuf) -> PathBuf {
    runtime_beside(&exe).unwrap_or(exe)
}

#[cfg(test)]
#[test]
fn play_starts_the_runtime_beside_a_ports_own_launcher() {
    let dir = std::env::temp_dir().join(format!("dvr-beside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let front = dir.join("vodka-launcher.exe");
    std::fs::write(&front, b"MZ").unwrap();
    assert_eq!(runtime_not_front_end(front.clone()), front);
    std::fs::write(dir.join("vodka.exe"), b"MZ").unwrap();
    assert_eq!(runtime_not_front_end(front.clone()), dir.join("vodka.exe"));
    assert_eq!(
        runtime_not_front_end(dir.join("vodka.exe")),
        dir.join("vodka.exe")
    );
    let whiskey = dir.join("whiskey");
    std::fs::create_dir_all(whiskey.join("bin")).unwrap();
    std::fs::write(whiskey.join("Whiskey.exe"), b"MZ").unwrap();
    assert_eq!(
        runtime_not_front_end(whiskey.join("Whiskey.exe")),
        whiskey.join("Whiskey.exe")
    );
    std::fs::write(whiskey.join("bin").join("larp.exe"), b"MZ").unwrap();
    assert_eq!(
        runtime_not_front_end(whiskey.join("Whiskey.exe")),
        whiskey.join("bin").join("larp.exe")
    );
    std::fs::write(whiskey.join("bin").join("vodka.exe"), b"MZ").unwrap();
    assert_eq!(
        runtime_not_front_end(whiskey.join("Whiskey.exe")),
        whiskey.join("Whiskey.exe"),
        "two runtimes: no guess"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

fn project_exe(p: &Project) -> Result<PathBuf, String> {
    let exe = p
        .archive_program()
        .or_else(|| p.local_exe.as_ref().map(PathBuf::from))
        .map(runtime_not_front_end)
        .unwrap_or_else(|| runtime_not_front_end(installed_exe(&p.repo)));
    if crate::platform::is_program(&exe) {
        Ok(exe)
    } else {
        Err("this project is not installed yet: press Install".into())
    }
}

fn output_switch(l: &Launch) -> Option<String> {
    if l.series_s {
        return None;
    }
    l.output.dimensions()
}

#[cfg(test)]
#[test]
fn series_s_starts_keep_the_titles_output_size() {
    let mut l = test_launch(std::env::temp_dir());
    l.output = OutputResolution::P1440;
    l.series_s = true;
    assert_eq!(
        output_switch(&l),
        None,
        "#237: Series S with 2560x1440 stopped at start"
    );
    l.series_s = false;
    assert_eq!(output_switch(&l).as_deref(), Some("2560x1440"));
    l.output = OutputResolution::Default;
    assert_eq!(output_switch(&l), None);
}

fn victory_env(c: &mut Command, p: &Project, l: &Launch) {
    let shipped = p.archive_program().or_else(|| {
        release::read(&target_dir(&p.repo))
            .filter(|r| r.kind == release::Kind::Repo)
            .map(|_| installed_exe(&p.repo))
    });
    if let Some(program) = shipped {
        if let Some(directory) = program.parent() {
            c.current_dir(directory);
            if !l.use_script_defaults {
                for (key, value) in build_zip::launch_defaults(directory) {
                    c.env(key, value);
                }
                for (key, value) in build_zip::batch_defaults(directory) {
                    c.env(key, value);
                }
            }
        }
    }
    c.env("VICTORY_GAME_DIR", &l.game_dir);
    if l.verbose {
        c.env("RUST_BACKTRACE", "full");
    }
    if !l.use_script_defaults {
        for (k, v) in detect_launch_env(&repo_dir(&p.repo)) {
            c.env(&k, &v);
        }
    }
    if !l.keep_game_settings {
        if l.series_s {
            c.env("VICTORY_OWN_UPSCALER", "1");
            c.env("VICTORY_RENDER_SCALE", format!("{:.2}", l.scale));
        }
        if let Some(size) = output_switch(l) {
            c.env("VICTORY_OUTPUT", size);
        }
    }
    let data = project_data(&p.repo);
    let _ = std::fs::create_dir_all(&data);
    c.env("VICTORY_DATA_DIR", &data);
    c.env("VICTORY_CACHE_DIR", run_cache(&p.repo, &l.game_dir));
    for line in l.extra.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            if script_preset::is_switch_name(k) && crate::launch_profile::safe_switch(k, v) {
                c.env(k, v.trim());
            }
        }
    }
    let preset = c
        .get_envs()
        .find(|(key, _)| *key == "VICTORY_DLSS_PRESET")
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned());
    if let Some(fixed) = preset.as_deref().and_then(start_fixes::dlss_preset) {
        c.env("VICTORY_DLSS_PRESET", fixed);
    }
}

fn f1_menu_file() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| crate::runner::current().and_then(|runner| runner.local_app_data()))
        .map(|dir| dir.join("ProjectNeptune").join("menu.txt"))
}

fn f1_menu_text() -> Option<String> {
    std::fs::read_to_string(f1_menu_file()?).ok()
}

fn f1_menu_switches(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let (name, value) = line.trim().split_once('=')?;
            let valid = name.starts_with("VICTORY_")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
            valid.then(|| (name.to_string(), value.trim().to_string()))
        })
        .collect()
}

fn rtx_generation(name: &str) -> u32 {
    let lower = name.to_ascii_lowercase();
    let Some(at) = lower.find("rtx") else {
        return 0;
    };
    if lower[..at]
        .chars()
        .last()
        .is_some_and(|c| c.is_ascii_alphanumeric())
    {
        return 0;
    }
    let rest = lower[at + 3..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if rest[digits.len()..]
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric())
    {
        return 0;
    }
    let b = digits.as_bytes();
    match b {
        [g @ b'2'..=b'9', b'0', b'5'..=b'9', b'0'] => u32::from(g - b'0') * 10,
        _ => 0,
    }
}

fn extra_sets(extra: &str, name: &str, value: &str) -> bool {
    extra.lines().any(|line| {
        line.split_once('=')
            .is_some_and(|(k, v)| k.trim() == name && v.trim() == value)
    })
}

fn extra_names(extra: &str, name: &str) -> bool {
    extra
        .lines()
        .any(|line| line.split_once('=').is_some_and(|(k, _)| k.trim() == name))
}

fn streamline_switches(
    menu: &[(String, String)],
    extra: &str,
    gpus: &[(Option<&str>, String)],
    windows: bool,
    series_s: bool,
    metalfx: bool,
    dir: &Path,
) -> (Vec<(String, String)>, Vec<String>) {
    let mut notes = Vec::new();
    let names_own = ["VICTORY_STREAMLINE_DIR", "VICTORY_DLSS", "VICTORY_FRAMEGEN"]
        .iter()
        .any(|name| {
            extra.lines().any(|line| {
                line.split_once('=').is_some_and(|(k, v)| {
                    k.trim() == *name && crate::launch_profile::safe_switch(k.trim(), v)
                })
            })
        });
    if names_own {
        return (Vec::new(), notes);
    }
    let value = |name: &str| {
        menu.iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    };
    let dlss = value("VICTORY_DLSS") == Some("1");
    let mut frames: u32 = if value("VICTORY_FRAMEGEN") == Some("1") {
        value("VICTORY_FRAMEGEN_X")
            .and_then(|x| x.trim().parse::<u32>().ok())
            .filter(|x| *x >= 2)
            .map_or(1, |x| (x - 1).min(5))
    } else {
        0
    };
    if !dlss && frames == 0 {
        return (Vec::new(), notes);
    }
    let gen = gpus
        .iter()
        .filter(|(vendor, _)| *vendor == Some("nvidia"))
        .map(|(_, name)| rtx_generation(name))
        .max()
        .unwrap_or(0);
    let mut why: Option<String> = None;
    if metalfx {
        if frames > 0 {
            notes.push("frame generation does not run through MetalFX: off".into());
            frames = 0;
        }
        if !dlss {
            why = Some("nothing left to turn on".into());
        }
    } else if !windows {
        why = Some("NVIDIA's files are checked on Windows only".into());
    } else if gen < 20 {
        why = Some("no NVIDIA RTX card found".into());
    } else {
        if frames > 0 && gen < 40 {
            notes.push("frame generation needs an RTX 40 or 50 card: off".into());
            frames = 0;
        }
        if frames > 1 && gen < 50 {
            notes.push("more than 2x needs an RTX 50 card: 2x".into());
            frames = 1;
        }
        let draw_threads = extra_sets(extra, "VICTORY_THIN", "1")
            || extra_sets(extra, "VICTORY_ASYNC_SUBMIT", "1");
        if frames > 0 && !draw_threads {
            notes.push(
                "frame generation needs Extra draw threads (VICTORY_THIN=1 in Launch options): off"
                    .into(),
            );
            frames = 0;
        }
        if frames > 0 && !dlss && !series_s {
            notes.push("frame generation on Series X needs DLSS upscaling as well: off".into());
            frames = 0;
        }
        if frames == 0 && !dlss {
            why = Some("nothing left to turn on".into());
        }
    }
    if why.is_none() {
        let files = crate::streamline::needed(frames > 0, dlss);
        why = if metalfx {
            crate::streamline::present(dir, &files)
        } else {
            crate::streamline::missing(dir, &files)
        };
    }
    if let Some(why) = why {
        notes.push(format!("DLSS and frame generation off: {why}"));
        return (Vec::new(), notes);
    }
    let mut env = vec![(
        "VICTORY_STREAMLINE_DIR".to_string(),
        dir.display().to_string(),
    )];
    if frames > 0 {
        env.push(("VICTORY_FRAMEGEN".into(), "1".into()));
        env.push(("VICTORY_FRAMEGEN_FRAMES".into(), frames.to_string()));
        env.push(("VICTORY_FRAMEGEN_X".into(), (frames + 1).to_string()));
    }
    if dlss {
        env.push(("VICTORY_DLSS".into(), "1".into()));
        if let Some(mode) = value("VICTORY_DLSS_MODE") {
            env.push(("VICTORY_DLSS_MODE".into(), mode.to_string()));
        }
    }
    if metalfx {
        notes.push(format!(
            "DLSS upscaling through MetalFX, with the Streamline files in {}; the runner's DLSS setting must be on (in CrossOver: the bottle's DLSS)",
            dir.display()
        ));
        return (env, notes);
    }
    let frame_gen = if frames > 0 {
        format!("{}x", frames + 1)
    } else {
        "off".into()
    };
    notes.push(format!(
        "using NVIDIA's Streamline: DLSS upscaling {}, frame generation {frame_gen}, NVIDIA's files in {}",
        if dlss { "on" } else { "off" },
        dir.display()
    ));
    (env, notes)
}

fn set_streamline_switches(
    c: &mut Command,
    job: &Arc<Mutex<Job>>,
    l: &Launch,
    menu: &str,
) -> Vec<String> {
    let dir = l
        .metalfx
        .clone()
        .unwrap_or_else(crate::streamline::default_dir);
    let (mut env, notes) = streamline_switches(
        &f1_menu_switches(menu),
        &l.extra,
        &l.hardware.gpus,
        l.hardware.windows,
        l.series_s,
        l.metalfx.is_some(),
        &dir,
    );
    let dlss_on = env
        .iter()
        .any(|(name, value)| name == "VICTORY_DLSS" && value == "1")
        || extra_sets(&l.extra, "VICTORY_DLSS", "1");
    let names_fsr = l
        .extra
        .lines()
        .filter_map(|line| line.split_once('='))
        .any(|(k, v)| {
            k.trim() == "VICTORY_FSR_DLL" && crate::launch_profile::safe_switch(k.trim(), v)
        });
    let mut notes = notes;
    if let Some(path) = l.fsr_dll.as_ref() {
        if names_fsr {
        } else if dlss_on {
            notes.push("the FSR upscaler DLL is not used while DLSS upscaling is on".into());
        } else if path.is_file() {
            env.push(("VICTORY_FSR_DLL".into(), path.display().to_string()));
        } else {
            notes.push(format!(
                "the upscaler DLL {} is not there: the title's FidelityFX upscaler has no file this run",
                path.display()
            ));
        }
    }
    let mut j = job.lock().unwrap();
    for note in notes {
        j.log.push(note);
    }
    drop(j);
    env.into_iter()
        .map(|(name, value)| {
            c.env(&name, value);
            name
        })
        .collect()
}

fn run_until_f1_restart(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    c: &mut Command,
    l: &Launch,
    spawned: impl Fn(u32),
) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    const RESTARTS_AT_MOST: u32 = 3;
    let mut restarts = 0;
    let mut set_here: Vec<String> = Vec::new();
    loop {
        let menu = f1_menu_text();
        let before = menu.clone();
        for name in set_here.drain(..) {
            c.env_remove(name);
        }
        set_here = set_streamline_switches(c, job, l, menu.as_deref().unwrap_or(""));
        let finished = Arc::new(AtomicBool::new(false));
        let changed = Arc::new(AtomicBool::new(false));
        let watcher = {
            let (job, finished, changed) = (job.clone(), finished.clone(), changed.clone());
            std::thread::spawn(move || {
                while !finished.load(Ordering::Relaxed) {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    let pid = job.lock().unwrap().pid;
                    if let Some(pid) = pid {
                        if f1_menu_text() != before {
                            std::thread::sleep(std::time::Duration::from_millis(1500));
                            if finished.load(Ordering::Relaxed) || f1_menu_text() == before {
                                continue;
                            }
                            changed.store(true, Ordering::Relaxed);
                            job.lock().unwrap().ended_by_launcher = true;
                            crate::platform::stop_program(pid);
                            break;
                        }
                    }
                }
            })
        };
        let result = run_with(job, ctx, c, &spawned);
        job.lock().unwrap().pid = None;
        finished.store(true, Ordering::Relaxed);
        let _ = watcher.join();
        job.lock().unwrap().ended_by_launcher = false;
        let stopped = job.lock().unwrap().stopped;
        if !changed.load(Ordering::Relaxed) {
            return result;
        }
        if stopped || restarts >= RESTARTS_AT_MOST {
            return Ok(());
        }
        restarts += 1;
        stage(
            job,
            ctx,
            msg_str!("Restarting the game to apply the F1 menu's choice"),
        );
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Help {
    Text(String),
    NoCommand,
}

type HelpKey = (PathBuf, String, Option<std::time::SystemTime>, u64);

fn help_answers() -> &'static Mutex<std::collections::HashMap<HelpKey, Help>> {
    static ANSWERS: std::sync::OnceLock<Mutex<std::collections::HashMap<HelpKey, Help>>> =
        std::sync::OnceLock::new();
    ANSWERS.get_or_init(Default::default)
}

fn help_key(exe: &Path, subcommand: &str) -> Result<HelpKey, String> {
    let meta = std::fs::metadata(exe)
        .map_err(|error| format!("{} could not be read: {error}", exe.display()))?;
    Ok((
        exe.to_path_buf(),
        subcommand.to_owned(),
        meta.modified().ok(),
        meta.len(),
    ))
}

fn cached_help(key: &HelpKey) -> Option<Help> {
    help_answers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(key)
        .cloned()
}

fn victory_probe(exe: &Path, subcommand: &str) -> Result<Help, String> {
    let key = help_key(exe, subcommand)?;
    if let Some(answer) = cached_help(&key) {
        return Ok(answer);
    }
    let answer = victory_help_uncached(exe, subcommand)?;
    help_answers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(key, answer.clone());
    Ok(answer)
}

fn victory_help(exe: &Path, subcommand: &str) -> Option<String> {
    match victory_probe(exe, subcommand) {
        Ok(Help::Text(text)) => Some(text),
        Ok(Help::NoCommand) | Err(_) => None,
    }
}

fn help_known(exe: &Path, subcommand: &'static str, ctx: &Ctx) -> Option<Help> {
    type Asked = std::collections::HashMap<HelpKey, std::time::Instant>;
    static ASKED: Mutex<Option<Asked>> = Mutex::new(None);
    let key = help_key(exe, subcommand).ok()?;
    if let Some(answer) = cached_help(&key) {
        return Some(answer);
    }
    {
        let mut asked = ASKED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let asked = asked.get_or_insert_with(Default::default);
        if asked
            .get(&key)
            .is_some_and(|at| at.elapsed() < std::time::Duration::from_secs(300))
        {
            return None;
        }
        asked.insert(key, std::time::Instant::now());
    }
    let (exe, ctx) = (exe.to_path_buf(), ctx.clone());
    std::thread::spawn(move || {
        if victory_probe(&exe, subcommand).is_ok() {
            ctx.request_repaint();
        }
    });
    None
}

fn victory_help_uncached(exe: &Path, subcommand: &str) -> Result<Help, String> {
    if crate::platform::is_gui_program(exe) {
        return Err(format!(
            "{} opens a window, so DVR does not ask it for `{subcommand} --help`.",
            exe.display()
        ));
    }
    let mut command = Command::new(exe);
    command.args([subcommand, "--help"]);
    crate::runner::adapt(&mut command);
    hide_window(&mut command);
    let output = command.output().map_err(|error| {
        format!(
            "`{} {subcommand} --help` could not start: {error}",
            exe.display()
        )
    })?;
    help_answer(
        subcommand,
        output.status.code(),
        &output.stdout,
        &output.stderr,
    )
}

fn help_answer(
    subcommand: &str,
    code: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
) -> Result<Help, String> {
    if code == Some(0) {
        return Ok(Help::Text(String::from_utf8_lossy(stdout).into_owned()));
    }
    let said = String::from_utf8_lossy(stderr);
    let lower = said.to_ascii_lowercase();
    let unknown = [
        "unrecognized subcommand",
        "unexpected argument",
        "wasn't recognized",
        "which wasn't expected",
    ];
    if code == Some(2) && unknown.iter().any(|text| lower.contains(text)) {
        return Ok(Help::NoCommand);
    }
    let last = said
        .lines()
        .map(str::trim)
        .rfind(|line| !line.is_empty())
        .unwrap_or_default();
    let ended = match code {
        Some(code) => format!("`{subcommand} --help` ended with code {code}"),
        None => format!("`{subcommand} --help` was stopped before it answered"),
    };
    Err(if last.is_empty() {
        ended
    } else {
        format!("{ended}: {last}")
    })
}

#[cfg(test)]
#[test]
fn a_build_without_a_command_is_told_apart_from_a_probe_that_failed() {
    assert_eq!(
        help_answer("nv-profile", Some(0), b"Usage: vodka.exe nv-profile", b""),
        Ok(Help::Text("Usage: vodka.exe nv-profile".into()))
    );
    assert_eq!(
        help_answer(
            "nv-profile",
            Some(2),
            b"",
            b"error: unrecognized subcommand 'nv-profile'\n\nUsage: larp.exe <COMMAND>\n"
        ),
        Ok(Help::NoCommand)
    );
    assert_eq!(
        help_answer(
            "nv-profile",
            Some(2),
            b"",
            b"error: unexpected argument 'nv-profile' found\n"
        ),
        Ok(Help::NoCommand)
    );
    let crashed = help_answer("nv-profile", Some(-1073741515), b"", b"").unwrap_err();
    assert!(crashed.contains("-1073741515"), "{crashed}");
    let other = help_answer("nv-profile", Some(2), b"", b"error: the GPU is busy\n").unwrap_err();
    assert!(other.ends_with("error: the GPU is busy"), "{other}");
    assert!(help_answer("nv-profile", None, b"", b"").is_err());
    let dir = std::env::temp_dir().join(format!("dvr-help-probe-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let broken = dir.join("broken.exe");
    std::fs::write(&broken, b"not a program").unwrap();
    assert!(victory_probe(&broken, "nv-profile").is_err());
    let key = help_key(&broken, "nv-profile").unwrap();
    assert_eq!(cached_help(&key), None);
    assert!(victory_probe(&dir.join("missing.exe"), "nv-profile").is_err());
    std::fs::remove_dir_all(&dir).ok();
}

fn is_victory_fork(exe: &Path) -> bool {
    crate::diagnose::exe_names_agility(exe) && victory_help(exe, "run").is_some()
}

fn prepare_pipeline_cache(command: &Command) -> Result<(), String> {
    let Some(cache) = command.get_envs().find_map(|(key, value)| {
        (key == "VICTORY_CACHE_DIR")
            .then_some(value)
            .flatten()
            .filter(|path| !path.is_empty())
    }) else {
        return Ok(());
    };
    let cache = Path::new(cache);
    let folder = command
        .get_current_dir()
        .unwrap_or(Path::new("."))
        .join(cache)
        .join("pipelines");
    std::fs::create_dir_all(&folder).map_err(|error| {
        format!(
            "Could not create the pipeline cache folder {}: {error}",
            folder.display()
        )
    })
}

#[cfg(test)]
#[test]
fn pipeline_warm_up_creates_the_configured_cache_on_first_use() {
    let root =
        std::env::temp_dir().join(format!("vilauncher-pipeline-cache-{}", std::process::id()));
    let mut command = Command::new("victory.exe");
    command
        .current_dir(&root)
        .env("VICTORY_CACHE_DIR", "custom cache");
    prepare_pipeline_cache(&command).unwrap();
    prepare_pipeline_cache(&command).unwrap();
    assert!(root.join("custom cache").join("pipelines").is_dir());
    std::fs::remove_dir(root.join("custom cache").join("pipelines")).unwrap();
    std::fs::remove_dir(root.join("custom cache")).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[cfg(all(test, windows))]
#[test]
fn a_moved_game_folder_keeps_its_path_under_the_drive() {
    assert_eq!(
        folder_tail(Path::new(r"E:\Games\Scarlett")),
        Some(PathBuf::from(r"Games\Scarlett"))
    );
    assert_eq!(folder_tail(Path::new(r"E:\")), None);
    assert!(drive_connected(Path::new(r"C:\")));
    assert!(drive_connected(Path::new("relative")));
    assert_eq!(
        drive_connected(Path::new(r"Z:\Games\Scarlett")),
        Path::new(r"Z:\").exists()
    );
}

fn ensure_replacements(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    profile: &crate::launch_profile::Profile,
    exe: &Path,
) -> Result<PathBuf, NoReplacements> {
    let others = replacement_places(&p.repo, profile);
    let found = profile.replacements_for(exe, &others);
    if let Some(found) = found
        .as_ref()
        .filter(|dir| crate::launch_profile::has_compiled_replacements(dir))
    {
        return Ok(found.clone());
    }
    let (Some(prebuilt), Some(dest)) = (profile.offered_prebuilt(), others.last()) else {
        return Err(NoReplacements::Missing(format!(
            "{} has no compiled replacement shaders, and no package to take them from",
            profile.id
        )));
    };
    if !cfg!(windows) {
        return Err(NoReplacements::Missing(format!(
            "{} is for Windows",
            prebuilt.asset
        )));
    }
    stage(
        job,
        ctx,
        msg_str!("Downloading the author's ready-made package"),
    );
    let url = prebuilt.url();
    job.lock().unwrap().log.push(format!(
        "This build has no compiled replacement shaders: downloading them in {} {} from {url}, its author's package hosted by a third party (not by DVR Launcher), checked against its SHA-256.",
        prebuilt.asset, prebuilt.tag
    ));
    let downloads = target_dir(&p.repo).join("download");
    std::fs::create_dir_all(&downloads)
        .map_err(|error| NoReplacements::Download(error.to_string()))?;
    let file = downloads.join(prebuilt.asset);
    let result = (|| {
        let say = |line| {
            job.lock().unwrap().log.push(line);
            ctx.request_repaint();
        };
        let body = crate::steady::open(crate::net::download_agent(), &url, prebuilt.asset, &say)
            .map_err(|error| {
                NoReplacements::Download(format!("Could not download {}: {error}", prebuilt.asset))
            })?;
        let digest = release::save_watched(
            body,
            prebuilt.asset,
            None,
            4 * 1024 * 1024 * 1024,
            &file,
            &say,
            &|done, total| {
                if job
                    .lock()
                    .unwrap()
                    .progress
                    .downloading(prebuilt.asset, done, total)
                {
                    ctx.request_repaint();
                }
            },
        )
        .map_err(NoReplacements::Download)?;
        if !crate::launch_profile::checksum_matches(prebuilt, &digest) {
            return Err(NoReplacements::Checksum(format!(
                "{} does not match its SHA-256 checksum (expected {}, got {digest}), so it was not used",
                prebuilt.asset, prebuilt.sha256
            )));
        }
        crate::launch_profile::install_replacements(prebuilt, &file, &digest, dest)
            .map_err(NoReplacements::Missing)
    })();
    let _ = std::fs::remove_file(&file);
    let count = result?;
    job.lock().unwrap().log.push(format!(
        "Put {count} files of the package's compiled replacement shaders in {}.",
        dest.display()
    ));
    Ok(dest.clone())
}

#[derive(Debug)]
enum NoReplacements {
    Missing(String),
    Download(String),
    Checksum(String),
}

impl NoReplacements {
    fn reason(&self) -> &str {
        match self {
            Self::Missing(reason) | Self::Download(reason) | Self::Checksum(reason) => reason,
        }
    }

    fn explain(&self) -> String {
        match self {
            Self::Missing(_) => msg!("This build has no compiled replacement shaders (its shader-replace folder), so the game cannot start. The build makes them from the project's shaders folder with the shader compiler from the Windows SDK. Press Fix and verify, then Update to build it again. If its source has no shaders folder, only the project's makers can provide them."),
            Self::Download(_) => msg!("This build has no compiled replacement shaders, so the launcher tried to download them in their author's ready-made package, and the download failed. The game cannot start without them. Check the internet connection, then press Play again."),
            Self::Checksum(_) => msg!("This build has no compiled replacement shaders, so the launcher downloaded them in their author's ready-made package, but the file was not the expected one (its checksum differs), so it was not used. The game cannot start without them. Try again later; if it keeps happening, the launcher needs an update."),
        }
    }
}

fn installed_version(repo: &str) -> Option<String> {
    release::read(&target_dir(repo))
        .filter(|r| r.kind != release::Kind::Repo)
        .map(|r| r.tag)
        .or_else(|| std::fs::read_to_string(built_file(repo)).ok())
        .map(|v| v.trim().to_owned())
        .filter(|v| !v.is_empty())
}

fn replacement_places(repo: &str, profile: &crate::launch_profile::Profile) -> Vec<PathBuf> {
    let Some((_, folder)) = profile.replacements else {
        return Vec::new();
    };
    let source = repo_dir(repo);
    let source = cargo_workspace(&source).unwrap_or(source);
    vec![
        target_dir(repo).join(folder),
        source.join("target").join(folder),
        target_dir(repo).join("package").join(folder),
    ]
}

fn auto_tune_larp(
    job: &Arc<Mutex<Job>>,
    l: &mut Launch,
    facts: crate::auto_tune::Facts,
    measured: Option<&crate::auto_tune::Measured>,
) {
    if !l.console_auto {
        return;
    }
    if let Some(series_s) = crate::auto_tune::series_s_measured(&facts, measured) {
        l.series_s = series_s;
        let why = match crate::auto_tune::console_why_measured(&facts, measured) {
            Some("seriesSRadeon") => {
                "Radeon: the ports' own default; Series X hung RX 9000 cards that ran on Series S"
            }
            Some("seriesSBusy") => "the card was fully busy in the last measured session",
            _ => "LarpCity's table: Series S up to 12 GB",
        };
        job.lock().unwrap().log.push(format!(
            "Console for this PC's card: {} ({why}).",
            if series_s { "Series S" } else { "Series X" }
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn profile_command(
    job: &Arc<Mutex<Job>>,
    profile: &crate::launch_profile::Profile,
    l: &Launch,
    exe: &Path,
    replacements: &[PathBuf],
    cache: &Path,
    data: &Path,
    version: Option<&str>,
) -> Command {
    let say = |line: String| job.lock().unwrap().log.push(line);
    if let Some(version) = version {
        match profile.clear_for_version(cache, version) {
            Ok(cleared) if !cleared.is_empty() => say(format!(
                "A new version of {}: emptied its old translated shaders and pipelines in {}.",
                profile.id,
                cache.display()
            )),
            Ok(_) => {}
            Err(error) => say(format!("Could not empty the old version's caches: {error}")),
        }
    }
    let native = native_play::is_wanted(exe, l);
    if !native && profile.shaders_first.is_none() && profile.first_run(cache) {
        job.lock().unwrap().in_game_prep = true;
        say("First run of this build: it holds the game at its menu, with a count across the top, while it makes about 58,000 pipelines (minutes to an hour, depending on the processor). Later runs reuse them, so keep the cache.".to_owned());
    }
    say(format!(
        "Starting {} as its own launch script does (launch profile {}).",
        exe.display(),
        profile.id
    ));
    for at in crate::launch_profile::stray_paths(&l.args) {
        say(format!(
            "Left {} out of the launch options: DVR already gives the port the game, and a second path stops it from starting.",
            l.args[at]
        ));
    }
    profile_play_command(profile, l, exe, replacements, cache, data)
}

const NVIDIA_FILES_RETRY: std::time::Duration = std::time::Duration::from_secs(30 * 60);

static NVIDIA_FILES_FAILED: Mutex<Option<std::time::Instant>> = Mutex::new(None);

const DLSS_FAILED_MARK: &str = "dlss-failed.txt";

fn nvidia_files(job: &Arc<Mutex<Job>>, ctx: &Ctx, l: &Launch, exe: &Path) -> Result<bool, String> {
    let rtx = l.hardware.gpus.iter().any(|(vendor, name)| {
        *vendor == Some("nvidia") && name.to_ascii_uppercase().contains("RTX")
    });
    if !cfg!(windows) || !rtx {
        return Ok(false);
    }
    let say = |line: String| job.lock().unwrap().log.push(line);
    let own_dlss = exe
        .parent()
        .is_some_and(|dir| dir.join("dlss").join("nvngx_dlss.dll").is_file());
    let kit =
        crate::dvr_kits::by_id("dlss").filter(|kit| !own_dlss && !crate::dvr_kits::found(kit));
    let dir = crate::streamline::default_dir();
    let streamline =
        crate::streamline::missing(&dir, &crate::streamline::needed(true, true)).is_some();
    if kit.is_none() && !streamline {
        return Ok(true);
    }
    let failed_at = *NVIDIA_FILES_FAILED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if failed_at.is_some_and(|at| at.elapsed() < NVIDIA_FILES_RETRY) {
        say("NVIDIA's DLSS files could not be downloaded a little earlier, so this Play starts without them: the game uses FSR until they are installed from Runtimes.".to_owned());
        return Ok(false);
    }
    stage(job, ctx, msg_str!("Downloading NVIDIA's files for DLSS"));
    job.lock().unwrap().stoppable = true;
    let stopped = || job.lock().unwrap().stopped;
    let show = |done: u64, total: u64| {
        if job.lock().unwrap().progress.downloaded(done, total) {
            ctx.request_repaint();
        }
    };
    let mut failed = false;
    if let Some(kit) = kit {
        say("NVIDIA's DLSS files are not on this PC yet: getting them from NVIDIA before the game starts. Stop ends the download.".to_owned());
        let total = u64::from(kit.size_mb) << 20;
        match crate::dvr_kits::install_watched(kit, &|done| {
            show(done, total);
            !stopped()
        }) {
            Ok(()) => say("NVIDIA's DLSS files are ready.".to_owned()),
            Err(_) if stopped() => return Err("stopped".into()),
            Err(error) => {
                failed = true;
                say(format!(
                    "Could not get NVIDIA's DLSS files ({error}): the game uses FSR until they are installed from Runtimes."
                ));
            }
        }
    }
    if streamline {
        say("NVIDIA's Streamline files, which DLSS frame generation needs, are not on this PC yet: getting them before the game starts. Stop ends the download.".to_owned());
        let total = crate::streamline::SIZE;
        match crate::streamline::fetch_watched(&dir, &|done| show(done, total), &|| !stopped()) {
            Ok(_) => say("NVIDIA's Streamline files are ready.".to_owned()),
            Err(_) if stopped() => return Err("stopped".into()),
            Err(error) => {
                failed = true;
                say(format!("Could not get NVIDIA's Streamline files: {error}"));
            }
        }
    }
    {
        let mut j = job.lock().unwrap();
        j.progress.reset();
        j.stoppable = false;
    }
    *NVIDIA_FILES_FAILED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = failed.then(std::time::Instant::now);
    Ok(!failed)
}

static CARD_FILES_FAILED: Mutex<Option<std::time::Instant>> = Mutex::new(None);

fn play_kits(gpus: &[(Option<&str>, String)], dir: &Path) -> Vec<&'static str> {
    let beside = |folder: &str, file: &str| {
        dir.join(file).is_file() || dir.join(folder).join(file).is_file()
    };
    if crate::dvr_kits::rtx(gpus) {
        if beside("dlss", "nvngx_latewarp.dll") {
            Vec::new()
        } else {
            vec!["frameWarp"]
        }
    } else if gpus.iter().any(|(vendor, _)| vendor.is_some())
        && !beside("fsr", "amd_fidelityfx_loader_dx12.dll")
    {
        vec!["fsr"]
    } else {
        Vec::new()
    }
}

fn card_files_at_play(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    l: &Launch,
    exe: &Path,
) -> Result<(), String> {
    if !cfg!(windows) {
        return Ok(());
    }
    let dir = exe.parent().unwrap_or(Path::new("."));
    let kits: Vec<&'static crate::dvr_kits::Kit> = play_kits(&l.hardware.gpus, dir)
        .into_iter()
        .filter_map(crate::dvr_kits::by_id)
        .filter(|kit| !crate::dvr_kits::found(kit))
        .collect();
    if kits.is_empty() {
        return Ok(());
    }
    let failed_at = *CARD_FILES_FAILED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if failed_at.is_some_and(|at| at.elapsed() < NVIDIA_FILES_RETRY) {
        return Ok(());
    }
    let say = |line: String| job.lock().unwrap().log.push(line);
    stage(job, ctx, msg_str!("Downloading your graphics card's files"));
    job.lock().unwrap().stoppable = true;
    let stopped = || job.lock().unwrap().stopped;
    let show = |done: u64, total: u64| {
        if job.lock().unwrap().progress.downloaded(done, total) {
            ctx.request_repaint();
        }
    };
    let mut failed = false;
    for kit in kits {
        say(format!(
            "{} is not on this PC yet: getting it before the game starts. Stop ends the download.",
            kit.name
        ));
        let total = u64::from(kit.size_mb.max(1)) << 20;
        match crate::dvr_kits::install_watched(kit, &|done| {
            show(done, total);
            !stopped()
        }) {
            Ok(()) => say(format!("{} is ready.", kit.name)),
            Err(_) if stopped() => return Err("stopped".into()),
            Err(error) => {
                failed = true;
                say(format!(
                    "Could not get {} ({error}): the game starts without it.",
                    kit.name
                ));
            }
        }
    }
    {
        let mut j = job.lock().unwrap();
        j.progress.reset();
        j.stoppable = false;
    }
    *CARD_FILES_FAILED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = failed.then(std::time::Instant::now);
    Ok(())
}

#[test]
fn play_gets_only_the_small_card_files_the_port_does_not_bring() {
    let dir = std::env::temp_dir().join(format!("vil-play-kits-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let rtx = [(Some("nvidia"), "NVIDIA GeForce RTX 5050".to_owned())];
    let gtx = [(Some("nvidia"), "NVIDIA GeForce GTX 1650".to_owned())];
    let amd = [(Some("amd"), "AMD Radeon RX 6600".to_owned())];
    assert_eq!(play_kits(&rtx, &dir), ["frameWarp"]);
    assert_eq!(play_kits(&gtx, &dir), ["fsr"]);
    assert_eq!(play_kits(&amd, &dir), ["fsr"]);
    assert!(play_kits(&[(None, "Basic".to_owned())], &dir).is_empty());
    std::fs::create_dir_all(dir.join("dlss")).unwrap();
    std::fs::write(dir.join("dlss").join("nvngx_latewarp.dll"), b"x").unwrap();
    assert!(play_kits(&rtx, &dir).is_empty());
    std::fs::write(dir.join("amd_fidelityfx_loader_dx12.dll"), b"x").unwrap();
    assert!(play_kits(&amd, &dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_what_changes_after_the_game_starts_is_the_players_own_choice() {
    let dir = std::env::temp_dir().join(format!("dvr-own-choice-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.ini");
    let write = |texture: &str, mode: &str| {
        std::fs::write(
            &path,
            format!("[picture]\r\ntexture_detail = {texture}\r\nupscaler_mode = {mode}\r\n"),
        )
        .unwrap();
    };
    write("full", "quality");
    let guard = crate::auto_tune::Guard {
        facts: Default::default(),
        defs: crate::larp_settings::static_defs(),
        path: path.clone(),
    };
    let job = Arc::new(Mutex::new(Job::default()));
    job.lock().unwrap().settings_before = Some((guard, std::fs::read_to_string(&path).unwrap()));
    write("full", "balanced");
    note_settings_before(&job);
    write("1 level down", "balanced");
    keep_players_changes(&job);
    let mine = crate::auto_tune::read_record(&path).mine;
    assert!(mine.contains("texture_detail"), "{mine:?}");
    assert!(!mine.contains("upscaler_mode"), "{mine:?}");
    assert!(job.lock().unwrap().settings_before.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

fn guard_settings_before_play(job: &Arc<Mutex<Job>>, p: &Project, l: &mut Launch) {
    let Some(guard) = l.dlss_guard.take() else {
        return;
    };
    let failed = project_state(&p.repo).join(DLSS_FAILED_MARK).is_file();
    match crate::auto_tune::guard_dlss(&guard, failed) {
        Ok(Some(note)) => job.lock().unwrap().log.push(note),
        Ok(None) => {}
        Err(error) => job
            .lock()
            .unwrap()
            .log
            .push(format!("Could not check the game's DLSS settings: {error}")),
    }
    let measured_at = crate::auto_tune::measured_path(&workspace(), &slug(&p.repo));
    step_down_after_collapse(job, &measured_at, &guard);
    let steps = crate::auto_tune::lowers_after_collapse(&guard);
    let mut j = job.lock().unwrap();
    j.collapse_steps = steps;
    j.settings_before = std::fs::read_to_string(&guard.path)
        .ok()
        .map(|text| (guard, text));
}

fn note_settings_before(job: &Arc<Mutex<Job>>) {
    if let Some((guard, text)) = job.lock().unwrap().settings_before.as_mut() {
        if let Ok(now) = std::fs::read_to_string(&guard.path) {
            *text = now;
        }
    }
}

fn keep_players_changes(job: &Arc<Mutex<Job>>) {
    let before = job.lock().unwrap().settings_before.take();
    let Some((guard, text)) = before else {
        return;
    };
    let changed = crate::auto_tune::note_players_changes(&guard, &text);
    if !changed.is_empty() {
        job.lock().unwrap().log.push(format!(
            "Changed inside the game this session, and kept as the player's own choice: {}.",
            changed.join(", ")
        ));
    }
}

fn step_down_after_collapse(
    job: &Arc<Mutex<Job>>,
    measured_at: &Path,
    guard: &crate::auto_tune::Guard,
) {
    if !guard.path.is_file() {
        return;
    }
    let Some(mut measured) =
        crate::auto_tune::read_measured(measured_at).filter(crate::auto_tune::wants_a_step)
    else {
        return;
    };
    match crate::auto_tune::guard_collapse(guard, &measured) {
        Ok(note) => {
            if let Some(note) = note {
                job.lock().unwrap().log.push(note);
            }
            measured.stepped = true;
            crate::auto_tune::write_measured(measured_at, &measured);
        }
        Err(error) => job.lock().unwrap().log.push(format!(
            "Could not lower the game's settings after the frame-rate collapse: {error}"
        )),
    }
}

fn keep_measured(measured_at: &Path, mut measured: crate::auto_tune::Measured) -> String {
    let fell = measured.collapsed;
    crate::auto_tune::carry_collapse(
        &mut measured,
        crate::auto_tune::read_measured(measured_at).as_ref(),
    );
    crate::auto_tune::write_measured(measured_at, &measured);
    let collapse = match (fell, measured.collapsed) {
        (Some(minute), _) => format!(", the frame rate collapsed at minute {minute:.0}"),
        (None, Some(minute)) => format!(
            ", the collapse at minute {minute:.0} of an earlier session is kept until a session plays clean for {:.0} min",
            crate::auto_tune::clean_minutes(minute)
        ),
        (None, None) => String::new(),
    };
    format!(
        "Measured for the next start: {:.1} fps (1% low {}), card memory peak {}, card load {}, over {:.0} min{collapse}.",
        measured.fps,
        measured.low.map_or("-".into(), |l| format!("{l:.1}")),
        measured.vram.map_or("-".into(), |v| format!("{:.0}%", v * 100.0)),
        measured.busy.map_or("-".into(), |b| format!("{b:.0}%")),
        measured.minutes,
    )
}

#[test]
fn a_collapse_lowers_the_next_start_once_and_is_kept_until_a_clean_hour() {
    let dir = std::env::temp_dir().join(format!("dvr-collapse-play-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let settings = dir.join("settings.ini");
    let ini =
        "[picture]\r\nframe_generation = 2x\r\nframe_generator = fsr\r\ntexture_detail = full\r\n";
    std::fs::write(&settings, ini).unwrap();
    let guard = crate::auto_tune::Guard {
        facts: crate::auto_tune::Facts {
            vendor: Some(crate::system::Vendor::Nvidia),
            gpu: "NVIDIA GeForce RTX 3070".into(),
            vram_gb: 8.0,
            threads: 20,
            hags_on: Some(true),
            ..Default::default()
        },
        defs: crate::larp_settings::static_defs(),
        path: settings.clone(),
    };
    let measured_at = dir.join("bench").join("measured.json");
    let job = Arc::new(Mutex::new(Job::default()));
    let session = |minutes: f64, collapsed: Option<f64>| crate::auto_tune::Measured {
        fps: 30.0,
        low: Some(22.0),
        vram: Some(0.99),
        busy: Some(90.0),
        minutes,
        collapsed,
        stepped: false,
    };
    let said = keep_measured(&measured_at, session(25.0, Some(18.0)));
    assert!(
        said.ends_with("over 25 min, the frame rate collapsed at minute 18."),
        "{said}"
    );
    assert!(crate::auto_tune::lowers_after_collapse(&guard));
    step_down_after_collapse(&job, &measured_at, &guard);
    let now = std::fs::read_to_string(&settings).unwrap();
    assert_eq!(
        crate::larp_settings::current(&now, "frame_generation"),
        "2x"
    );
    assert_eq!(
        crate::larp_settings::current(&now, "texture_detail"),
        "2 levels down"
    );
    let log = job.lock().unwrap().log.clone();
    assert!(
        log.iter()
            .any(|line| line.contains("collapsed at minute 18")
                && line.contains("texture_detail")
                && !line.contains("frame_generation")),
        "{log:?}"
    );
    assert!(
        crate::auto_tune::read_measured(&measured_at)
            .unwrap()
            .stepped
    );
    assert!(!crate::auto_tune::lowers_after_collapse(&guard));
    std::fs::write(&settings, ini).unwrap();
    step_down_after_collapse(&job, &measured_at, &guard);
    assert_eq!(
        std::fs::read_to_string(&settings).unwrap(),
        ini,
        "one step for one collapse"
    );
    let said = keep_measured(&measured_at, session(12.0, None));
    assert!(
        said.ends_with("the collapse at minute 18 of an earlier session is kept until a session plays clean for 60 min."),
        "{said}"
    );
    let kept = crate::auto_tune::read_measured(&measured_at).unwrap();
    assert_eq!(
        (kept.collapsed, kept.stepped, kept.minutes),
        (Some(18.0), true, 12.0)
    );
    let said = keep_measured(&measured_at, session(64.0, None));
    assert!(said.ends_with("over 64 min."), "{said}");
    assert_eq!(
        crate::auto_tune::read_measured(&measured_at)
            .unwrap()
            .collapsed,
        None
    );
    std::fs::remove_dir_all(&dir).ok();
}

fn note_dlss_outcome(job: &Arc<Mutex<Job>>, p: &Project, ran: bool) {
    let failed = crate::auto_tune::dlss_failed(&known_problem_lines(&job.lock().unwrap()));
    let data = project_state(&p.repo);
    let mark = data.join(DLSS_FAILED_MARK);
    if failed {
        let _ = std::fs::create_dir_all(&data)
            .and_then(|_| std::fs::write(&mark, "DLSS failed with NVIDIA's files in place.\n"));
    } else if ran {
        let _ = std::fs::remove_file(&mark);
    }
}

fn shadow_source(play: &Command, var: &str, exe: &Path) -> Option<PathBuf> {
    play.get_envs()
        .find(|(name, _)| *name == var)
        .and_then(|(_, value)| value.map(PathBuf::from))
        .or_else(|| Some(exe.parent()?.join(crate::shadow_files::BESIDE)))
}

fn say_shadow_files(
    job: &Arc<Mutex<Job>>,
    l: &Launch,
    prefix: &str,
    exe: &Path,
    cache: &Path,
    play: &Command,
) {
    let var = crate::shadow_files::variable(prefix);
    let Some(source) = shadow_source(play, &var, exe).filter(|_| l.compiler_runs_out) else {
        return;
    };
    let line = if crate::shadow_files::is_ours(&source) {
        "NVIDIA's drivers 616 to 620 run out of memory on RTX 50 cards while they compile two of this build's sun shadow files. DVR leaves those two out, and the port draws the same shadows with its own translated programs. With driver 621.47 or newer the files are used again.".to_owned()
    } else if let Some(Err(error)) = crate::shadow_files::without_them(&source, cache) {
        format!("DVR could not leave out the two shadow files NVIDIA's drivers 616 to 620 run out of memory on: {error}")
    } else {
        return;
    };
    job.lock().unwrap().log.push(line);
}

fn profile_play_command(
    profile: &crate::launch_profile::Profile,
    l: &Launch,
    exe: &Path,
    replacements: &[PathBuf],
    cache: &Path,
    data: &Path,
) -> Command {
    let kits = crate::dvr_kits::root();
    let fetched = crate::streamline::default_dir();
    let streamline = crate::streamline::missing(&fetched, &crate::streamline::needed(false, false))
        .is_none()
        .then_some(fetched);
    let folders = crate::launch_profile::Folders {
        cache,
        data,
        replacements,
        kits: cfg!(windows).then_some(kits.as_path()),
        streamline: streamline.as_deref(),
        bindings: l.found_keys.bindings.as_deref(),
        controls: l.found_keys.controls.as_deref(),
        mods: l.found_keys.mods.as_deref(),
    };
    let _ = std::fs::create_dir_all(cache);
    let _ = std::fs::create_dir_all(data);
    let whiskey = crate::port_settings::own(exe).map(|own| {
        own.seed(l.series_s, l.graphics.runtime.skip_intro);
        own.launch(&l.game_dir, l.vram_gb)
    });
    let mut options = l.graphics.runtime;
    let mut series_s = l.series_s;
    let mut args = l.args.clone();
    if let Some(w) = &whiskey {
        series_s = w.series_s;
        options.skip_intro = w.skip_intro;
        options.stream_budget = false;
        let mut own_args = w.args.clone();
        if let Some(mb) = w.stream_budget {
            own_args.splice(0..0, [profile.stream_budget.to_owned(), mb.to_string()]);
        }
        args.splice(0..0, own_args);
    }
    let mut command = profile.command(
        exe,
        &l.game_dir.join(EXE_NAME),
        series_s,
        l.vram_gb,
        options,
        &folders,
        &l.extra,
        &args,
    );
    if let Some(w) = whiskey {
        for name in w.managed {
            command.env_remove(name);
        }
        for (name, value) in w.env {
            command.env(name, value);
        }
    }
    native_play::settle(&mut command, l, exe, cache, data);
    if l.compiler_runs_out {
        let var = crate::shadow_files::variable(profile.prefix);
        let source = shadow_source(&command, &var, exe).filter(|_| !l.extra.contains(&var));
        if let Some(Ok(ours)) =
            source.and_then(|source| crate::shadow_files::without_them(&source, cache))
        {
            command.env(var, ours);
        }
    }
    command
}

fn apply_controls_preset(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
    exe: &Path,
    c: &mut Command,
) {
    if !l.controls_preset {
        return;
    }
    let line = if l.vicemods_preset.is_some() {
        "GTA V style keys do not reach a game started through Vice Mods VI, so the port keeps its own keys this time.".to_owned()
    } else {
        match crate::controls_preset::apply(&controls_dir(&p.repo), exe, c) {
            Ok(applied) => applied.line(),
            Err(error) => format!(
                "Could not write the GTA V style key file, so the port keeps its own keys: {error}"
            ),
        }
    };
    job.lock().unwrap().log.push(line);
}

#[cfg(test)]
#[test]
fn a_port_built_from_its_source_keeps_its_data_outside_the_source_tree() {
    let root = std::env::temp_dir().join(format!("dvr-port-tree-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let release = root.join("vodka").join("target").join("release");
    std::fs::create_dir_all(release.join("cache")).unwrap();
    std::fs::write(root.join("vodka").join(".larp-root"), b"").unwrap();
    let data = found_data_dir(&release);
    assert!(!data.starts_with(root.join("vodka")));
    assert!(data.ends_with(Path::new("larp").join("data")));
    assert_eq!(found_cache_dir(&release), None);
    let plain = root.join("plain");
    std::fs::create_dir_all(plain.join("cache")).unwrap();
    assert_eq!(found_data_dir(&plain), plain.join("data"));
    assert_eq!(found_cache_dir(&plain), Some(plain.join("cache")));
    let fake = |key: &str| {
        (key == "LOCALAPPDATA").then(|| std::ffi::OsString::from("C:\\Users\\p\\AppData\\Local"))
    };
    assert_eq!(
        port_default_dir("larp", "data", fake),
        Some(
            PathBuf::from("C:\\Users\\p\\AppData\\Local")
                .join("larp")
                .join("data")
        )
    );
    assert_eq!(port_default_dir("larp", "data", |_| None), None);
    let mandy = root.join("mandy");
    std::fs::create_dir_all(mandy.join("target").join("release")).unwrap();
    std::fs::write(mandy.join(".leonida-root"), b"").unwrap();
    assert!(found_data_dir(&mandy.join("target").join("release"))
        .ends_with(Path::new("leonida").join("data")));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_shadow_files_that_fill_the_memory_are_left_out_only_where_they_do() {
    let root = std::env::temp_dir().join(format!("dvr-shadow-play-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (cache, data) = (root.join("cache"), root.join("data"));
    let app = root.join("app");
    let exe = app.join("leonida.exe");
    let files = app.join("shader-replace");
    std::fs::create_dir_all(&files).unwrap();
    std::fs::write(&exe, "MZ LEONIDA_DATA_DIR").unwrap();
    for name in ["922e1d0ee1e19a85", "191ecaed66eea3b1"] {
        std::fs::write(files.join(format!("{name}.compute.dxil")), "x").unwrap();
    }
    let profile = crate::launch_profile::for_program(&exe).unwrap();
    let mut l = test_launch(root.clone());
    let folder = |l: &Launch| {
        profile_play_command(profile, l, &exe, &[], &cache, &data)
            .get_envs()
            .find(|(name, _)| *name == "LEONIDA_SHADER_REPLACE")
            .and_then(|(_, value)| value.map(PathBuf::from))
    };
    assert_eq!(folder(&l), None);
    l.compiler_runs_out = true;
    let ours = folder(&l).unwrap();
    assert!(crate::shadow_files::is_ours(&ours));
    assert!(ours.join("191ecaed66eea3b1.compute.dxil").is_file());
    assert!(!ours.join("922e1d0ee1e19a85.compute.dxil").exists());
    l.extra = "LEONIDA_SHADER_REPLACE=C:\\mine".to_owned();
    assert_eq!(folder(&l), Some(PathBuf::from("C:\\mine")));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn gta_v_keys_reach_the_port_unless_the_player_set_a_key_file() {
    use crate::controls_preset::Applied;
    let root = std::env::temp_dir().join(format!("dvr-gta5-keys-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (cache, data, dvr) = (root.join("cache"), root.join("data"), root.join("controls"));
    let vodka = root.join("vodka").join("vodka.exe");
    let city = root.join("city").join("larp.exe");
    for (exe, names) in [
        (
            &vodka,
            "LARP_DATA_DIR LARP_CONTROLS LARP_PROMPTS LARP_MNK_BINDINGS AutoPadLayout",
        ),
        (
            &city,
            "LARP_DATA_DIR LARP_CONTROLS_INI LARP_PROMPTS LARP_MOUSE_CAMERA LARP_KEYBOARD_DRIVING LARP_VEHICLE_AUTO_CENTER",
        ),
    ] {
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(exe, format!("MZ {names}")).unwrap();
    }
    let profile = crate::launch_profile::for_program(&vodka).unwrap();
    let mut l = test_launch(root.clone());
    l.graphics.runtime.controls = crate::launch_profile::Controls::Keyboard;
    let start = |l: &Launch, exe: &Path| {
        let mut c = profile_play_command(profile, l, exe, &[], &cache, &data);
        let applied = crate::controls_preset::apply(&dvr, exe, &mut c).unwrap();
        (c, applied)
    };
    let env = |c: &Command, name: &str| {
        c.get_envs()
            .find(|(key, _)| *key == name)
            .and_then(|(_, value)| value)
            .map(|value| value.to_string_lossy().into_owned())
    };
    let ours = |name: &str| Some(dvr.join(name).to_string_lossy().into_owned());
    let (c, _) = start(&l, &vodka);
    assert_eq!(env(&c, "LARP_CONTROLS").as_deref(), Some("mnk"));
    assert_eq!(env(&c, "LARP_PROMPTS").as_deref(), Some("keys"));
    for name in [
        "LARP_MOUSE_CAMERA",
        "LARP_KEYBOARD_DRIVING",
        "LARP_VEHICLE_AUTO_CENTER",
    ] {
        assert_eq!(env(&c, name), None, "{name} is unknown to Vodka");
    }
    assert_eq!(env(&c, "LARP_MNK_BINDINGS"), ours("bindings.ini"));
    assert_eq!(env(&c, "LARP_CONTROLS_INI"), None);
    let (c, _) = start(&l, &city);
    assert_eq!(env(&c, "LARP_MOUSE_CAMERA").as_deref(), Some("direct"));
    assert_eq!(env(&c, "LARP_KEYBOARD_DRIVING").as_deref(), Some("1"));
    assert_eq!(env(&c, "LARP_VEHICLE_AUTO_CENTER").as_deref(), Some("auto"));
    assert_eq!(env(&c, "LARP_CONTROLS_INI"), ours("controls.ini"));
    let mine = "D:\\Games\\Vodka\\bindings.ini";
    l.extra = format!("LARP_MNK_BINDINGS={mine}");
    let (c, applied) = start(&l, &vodka);
    assert_eq!(applied, Applied::Kept("LARP_MNK_BINDINGS"));
    assert_eq!(env(&c, "LARP_MNK_BINDINGS").as_deref(), Some(mine));
    let _ = std::fs::remove_dir_all(&root);
}

fn prefer_main_gpu(job: &Arc<Mutex<Job>>, p: &Project, l: &Launch, exe: &Path) {
    if l.hardware.gpus.len() < 2 || !exe.starts_with(target_dir(&p.repo)) {
        return;
    }
    let line = match crate::platform::prefer_high_performance_gpu(exe) {
        Ok(false) => return,
        Ok(true) => "This PC has more than one graphics chip: set Windows' graphics choice for this program to High performance (Settings, System, Display, Graphics changes it).".to_owned(),
        Err(error) => format!("Could not set the program's graphics choice: {error}"),
    };
    job.lock().unwrap().log.push(line);
}

fn warm_up_failed_line(reason: &str) -> String {
    let reason = reason.trim().trim_end_matches('.');
    format!("Warm-up failed: {reason}. Starting the game anyway.")
}

#[cfg(test)]
#[test]
fn a_failed_warm_up_is_logged_with_one_full_stop() {
    for reason in [
        "this build offers neither translate --cache nor shaders for shader warm-up",
        "This build offers neither translate --cache nor shaders for shader warm-up.",
    ] {
        let line = warm_up_failed_line(reason);
        assert!(!line.contains(".."), "{line}");
        assert!(
            line.ends_with("warm-up. Starting the game anyway."),
            "{line}"
        );
    }
}

fn agility_before_warm(job: &Arc<Mutex<Job>>, ctx: &Ctx, p: &Project, exe: &Path) {
    if !cfg!(windows)
        || !diagnose::exe_names_agility(exe)
        || diagnose::agility_ready(exe, &repo_dir(&p.repo))
    {
        return;
    }
    stage(job, ctx, msg_str!("Checking known problems"));
    let logger = |line: String| {
        job.lock().unwrap().log.push(line);
        ctx.request_repaint();
    };
    match diagnose::fix_logging(
        diagnose::FIX_AGILITY,
        exe,
        &repo_dir(&p.repo),
        &workspace().join("cache").join("agility"),
        &logger,
    ) {
        Ok(done) => logger(format!("Fixed and checked before the warm-up: {done}")),
        Err(error) => logger(format!(
            "Could not place the D3D12 files before the warm-up: {error}"
        )),
    }
}

fn warm(job: &Arc<Mutex<Job>>, ctx: &Ctx, p: &Project, l: &Launch) -> Result<(), String> {
    place_build_outputs(job, p);
    if let Some((exe, profile)) = project_exe(p).ok().and_then(|exe| {
        let profile = crate::launch_profile::for_program(&exe)?;
        Some((exe, profile))
    }) {
        let (exe, _) = crate::platform::program_for(&runnable(exe)?);
        agility_before_warm(job, ctx, p, &exe);
        ahead::at_warm(job, l);
        let first = profile.makes_shaders_first(&exe);
        let translates = first.is_none() && victory_help(&exe, "prepare-shaders").is_some();
        let preloads = profile.id == "larp" && preloads_pipelines(&exe);
        if first.is_none() && !translates && !preloads {
            return Err(format!(
                "{} makes its shaders and pipelines itself on its first run, so the launcher's warm-up is not used for it",
                profile.id
            ));
        }
        let cache = run_cache(&p.repo, &l.game_dir);
        native_play::check(job, p, l, &exe, &cache)?;
        let data = saves::active_data(&project_data(&p.repo))
            .map_err(|error| format!("Could not prepare saves: {error}"))?;
        let play = profile_play_command(
            profile,
            l,
            &exe,
            &replacement_places(&p.repo, profile),
            &cache,
            &data,
        );
        let play = through_arabic(job, ctx, l, &exe, play)?;
        if crate::native_engine::asked(&play) {
            return native_play::warm(job, ctx, l, &exe, &cache, &play);
        }
        if let Some(first) = first {
            return match shaders_first(job, ctx, l, &exe, first, &cache, &play)? {
                ShadersFirstEnd::Made | ShadersFirstEnd::Already => Ok(()),
                ShadersFirstEnd::Failed(why) => Err(why),
            };
        }
        let stamp = prepared_stamp(&exe, &l.game_dir);
        let translated = stamp.as_deref().is_some_and(|stamp| {
            std::fs::read_to_string(cache.join(PREPARED_MARK))
                .unwrap_or_default()
                .trim()
                == stamp
        });
        if translates && !(preloads && translated) {
            fast_shader_prep(job, ctx, l, &exe, &cache, &play, true)?;
        }
        if preloads {
            return preload_pipelines(job, ctx, &cache, stamp, play);
        }
        return Ok(());
    }
    let (exe, _) = crate::platform::program_for(&runnable(project_exe(p)?)?);
    let files: Vec<PathBuf> = WARM_FILES
        .iter()
        .map(|f| l.game_dir.join(f))
        .filter(|f| f.is_file())
        .collect();
    if files.is_empty() {
        return Err("the game files were not found: choose their folder in Settings".into());
    }
    let translate = victory_help(&exe, "translate");
    let supports_flag = |help: &str, flag: &str| help.split_whitespace().any(|word| word == flag);
    let translate_cache = translate
        .as_deref()
        .filter(|help| supports_flag(help, "--cache"));
    let mut commands = Vec::new();
    let mut shaders = Command::new(&exe);
    if let Some(help) = translate_cache {
        shaders.args(["translate", "--cache"]);
        if l.pipelines && supports_flag(help, "--pipelines") {
            shaders.arg("--pipelines");
        }
    } else if victory_help(&exe, "shaders").is_some() {
        shaders.arg("shaders");
    } else {
        return Err(
            "this build offers neither translate --cache nor shaders for shader warm-up".into(),
        );
    }
    shaders.args(&files);
    commands.push(shaders);
    if l.pipelines && !translate_cache.is_some_and(|help| supports_flag(help, "--pipelines")) {
        if victory_help(&exe, "warm").is_some_and(|help| supports_flag(&help, "--used")) {
            let mut pipelines = Command::new(&exe);
            pipelines.args(["warm", "--used"]);
            commands.push(pipelines);
        } else {
            job.lock().unwrap().log.push(
                "This build does not expose a supported pipeline warm-up. Warming shaders only."
                    .into(),
            );
        }
    }
    stage(
        job,
        ctx,
        if l.pipelines {
            msg_str!("Warming up shaders and pipelines (this can take hours)")
        } else {
            msg_str!("Warming up shaders (the first time takes minutes)")
        },
    );
    for mut command in commands {
        victory_env(&mut command, p, l);
        if command.get_args().next().is_some_and(|arg| arg == "warm") {
            prepare_pipeline_cache(&command)?;
        }
        job.lock().unwrap().stoppable = true;
        let began = std::time::Instant::now();
        let result = run_with(job, ctx, &mut command, |pid| {
            job.lock().unwrap().pid = Some(pid)
        });
        shader_prep_took(job, began);
        let stopped = {
            let mut j = job.lock().unwrap();
            j.stoppable = false;
            j.pid = None;
            j.stopped
        };
        if stopped {
            return Err("stopped".into());
        }
        result?;
    }
    Ok(())
}

const SHADERS_AHEAD_MARK: &str = "shaders-ahead.txt";
const PREPARED_MARK: &str = "dvr-prepared.txt";
const PIPELINES_MARK: &str = "dvr-pipelines-made.txt";

fn pipelines_pending(cache: &Path, stamp: Option<&str>) -> bool {
    stamp.is_some_and(|stamp| {
        std::fs::read_to_string(cache.join(PIPELINES_MARK))
            .unwrap_or_default()
            .trim()
            != stamp
    })
}

fn builds_on_every_core(exe: &Path) -> bool {
    matches!(
        crate::controls_preset::family_of(exe),
        crate::controls_preset::Family::Vodka | crate::controls_preset::Family::Tequila
    )
}

fn cores_while_building(c: &mut Command, building: bool) -> bool {
    let chosen = c.get_envs().any(|(key, _)| key == "LARP_CORES");
    if building && !chosen {
        c.env("LARP_CORES", "free");
        return true;
    }
    false
}

pub(crate) fn shaders_ready(p: &Project, game_dir: &Path, ctx: &Ctx) -> Option<bool> {
    let exe = project_exe(p).ok()?;
    let profile = crate::launch_profile::for_program(&exe)?;
    let (exe, _) = crate::platform::program_for(&runnable(exe).ok()?);
    let stamp = prepared_stamp(&exe, game_dir)?;
    if profile.id == "larp" && preloads_pipelines(&exe) {
        return Some(!pipelines_pending(
            &run_cache(&p.repo, game_dir),
            Some(&stamp),
        ));
    }
    let mark = run_cache(&p.repo, game_dir).join(PREPARED_MARK);
    let have = std::fs::read_to_string(mark).unwrap_or_default();
    if have.trim() == stamp {
        return Some(true);
    }
    if profile.makes_shaders_first(&exe).is_some() {
        return Some(false);
    }
    match help_known(&exe, "prepare-shaders", ctx)? {
        Help::Text(_) => Some(false),
        Help::NoCommand => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum ShadersFirstEnd {
    Made,
    Already,
    Failed(String),
}

fn shaders_first_end(line: &str) -> Option<ShadersFirstEnd> {
    let line = line.trim();
    if line.starts_with("The pipeline list is made") {
        return Some(ShadersFirstEnd::Made);
    }
    if line.starts_with("pipelines: the list was made before") {
        return Some(ShadersFirstEnd::Already);
    }
    let rest = line.strip_prefix("The pipeline list's precompile ")?;
    [
        "failed",
        "was stopped",
        "could not be set up",
        "could not be started",
    ]
    .iter()
    .any(|word| rest.starts_with(word))
    .then(|| ShadersFirstEnd::Failed(line.to_owned()))
}

fn shaders_first_command(
    play: &Command,
    first: &crate::launch_profile::ShadersFirst,
    game_dir: &Path,
) -> Command {
    let mut c = Command::new(play.get_program());
    for (key, value) in play.get_envs() {
        match value {
            Some(value) => c.env(key, value),
            None => c.env_remove(key),
        };
    }
    if let Some(dir) = play.get_current_dir() {
        c.current_dir(dir);
    }
    c.arg(first.command).arg(game_dir.join(EXE_NAME));
    c
}

fn with_run_flag(play: Command, flag: &str) -> Command {
    let mut c = Command::new(play.get_program());
    for (key, value) in play.get_envs() {
        match value {
            Some(value) => c.env(key, value),
            None => c.env_remove(key),
        };
    }
    if let Some(dir) = play.get_current_dir() {
        c.current_dir(dir);
    }
    let mut added = false;
    for arg in play.get_args() {
        c.arg(arg);
        if !added && arg == "--execute" {
            c.arg(flag);
            added = true;
        }
    }
    c
}

const WORKERS_LOOK: std::time::Duration = std::time::Duration::from_millis(500);

fn lift_workers(parent: u32, made: Arc<std::sync::atomic::AtomicBool>) {
    std::thread::spawn(move || {
        while !made.load(std::sync::atomic::Ordering::Relaxed) {
            crate::platform::lift_idle_workers(parent);
            std::thread::sleep(WORKERS_LOOK);
        }
    });
}

fn stable_shaders_made(exe: &Path, l: &Launch, cache: &Path) -> bool {
    prepared_stamp(exe, &l.game_dir).is_some_and(|stamp| {
        std::fs::read_to_string(cache.join(PREPARED_MARK)).is_ok_and(|have| have.trim() == stamp)
    })
}

fn shaders_first(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    l: &Launch,
    exe: &Path,
    first: &crate::launch_profile::ShadersFirst,
    cache: &Path,
    play: &Command,
) -> Result<ShadersFirstEnd, String> {
    let mark = cache.join(PREPARED_MARK);
    let stamp = prepared_stamp(exe, &l.game_dir);
    let have = std::fs::read_to_string(&mark).unwrap_or_default();
    let known = stamp.as_deref().is_some_and(|stamp| stamp == have.trim());
    stage(
        job,
        ctx,
        if known {
            msg_str!("Checking that this build's shaders are made")
        } else {
            msg_str!("Preparing the game's shaders with the whole PC before it opens (fast build)")
        },
    );
    if !known {
        job.lock().unwrap().log.push(
            "This build makes every shader and pipeline before the game, once for each build and graphics driver (about 13 to 90 minutes, about 5 GB). DVR runs that step itself, so its progress is here; Stop keeps what is made and the next start goes on from there."
                .to_owned(),
        );
    }
    if let Some(profile) = crate::launch_profile::for_program(exe) {
        say_shadow_files(job, l, profile.prefix, exe, cache, play);
    }
    let mut command = shaders_first_command(play, first, &l.game_dir);
    let _awake = crate::platform::keep_awake();
    let began = std::time::Instant::now();
    let end = Arc::new(Mutex::new(None::<ShadersFirstEnd>));
    let heard = end.clone();
    job.lock().unwrap().stoppable = true;
    let made = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let result = run_with_output(
        job,
        ctx,
        &mut command,
        |pid| {
            crate::platform::boost_program(pid);
            if l.fast_shaders {
                lift_workers(pid, made.clone());
            }
            job.lock().unwrap().pid = Some(pid)
        },
        move |line| {
            if let Some(found) = shaders_first_end(&line) {
                *heard
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(found);
            }
            Some(line)
        },
    );
    made.store(true, std::sync::atomic::Ordering::Relaxed);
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
    let heard = end
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    let end = match (result, heard) {
        (_, Some(ShadersFirstEnd::Failed(why))) => ShadersFirstEnd::Failed(why),
        (Err(error), _) => ShadersFirstEnd::Failed(error),
        (Ok(()), Some(end)) => end,
        (Ok(()), None) => ShadersFirstEnd::Already,
    };
    match &end {
        ShadersFirstEnd::Made | ShadersFirstEnd::Already => {
            if let Some(stamp) = stamp {
                let _ = std::fs::create_dir_all(cache);
                let _ = std::fs::write(&mark, stamp);
            }
            if end == ShadersFirstEnd::Made {
                job.lock().unwrap().log.push(format!(
                    "Every shader and pipeline of this build is made, in {} min.",
                    began.elapsed().as_secs().div_ceil(60)
                ));
            }
        }
        ShadersFirstEnd::Failed(_) => {
            let _ = std::fs::remove_file(&mark);
        }
    }
    Ok(end)
}

#[cfg(test)]
#[test]
fn a_port_that_makes_its_shaders_first_is_asked_for_them_and_told_not_to_do_it_again() {
    let first = crate::launch_profile::for_program(Path::new("leonida.exe"))
        .and_then(|profile| profile.shaders_first.as_ref())
        .unwrap();
    let game = Path::new("G:/game");
    let mut play = Command::new("C:/m/leonida.exe");
    play.env("LEONIDA_CACHE_DIR", "C:/c")
        .env_remove("LEONIDA_OLD")
        .current_dir("C:/m")
        .args(["run", "G:/game/game_scarlett_master.exe", "--execute"])
        .args(["--console", "series-s", "--", "-skipToIIS"]);
    let step = shaders_first_command(&play, first, game);
    let args = |c: &Command| -> Vec<String> {
        c.get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    };
    assert_eq!(
        args(&step),
        [
            "first-start".to_owned(),
            game.join(EXE_NAME).to_string_lossy().into_owned()
        ]
    );
    assert!(step
        .get_envs()
        .any(|(k, v)| k == "LEONIDA_CACHE_DIR" && v.is_some()));
    assert!(step
        .get_envs()
        .any(|(k, v)| k == "LEONIDA_OLD" && v.is_none()));
    let run = with_run_flag(play, first.done_flag);
    assert_eq!(
        args(&run),
        [
            "run",
            "G:/game/game_scarlett_master.exe",
            "--execute",
            "--first-start-tried",
            "--console",
            "series-s",
            "--",
            "-skipToIIS"
        ]
    );
    assert_eq!(run.get_current_dir(), Some(Path::new("C:/m")));
}

#[cfg(test)]
#[test]
fn the_shader_steps_last_words_say_how_it_ended() {
    assert_eq!(
        shaders_first_end("The pipeline list is made: later starts make only what is missing."),
        Some(ShadersFirstEnd::Made)
    );
    assert_eq!(
        shaders_first_end("pipelines: the list was made before (41 ms)"),
        Some(ShadersFirstEnd::Already)
    );
    for line in [
        "The pipeline list's precompile failed (no room): what is made is kept. Free 4 GB on drive C, then start the game again: it goes on from there.",
        "The pipeline list's precompile was stopped: the next start goes on.",
        "The pipeline list's precompile failed twice on this PC: the game starts without it (some pipelines are made while playing).",
        "The pipeline list's precompile could not be set up (no file can be written in C:\\x: denied); the game starts without it.",
    ] {
        assert_eq!(
            shaders_first_end(line),
            Some(ShadersFirstEnd::Failed(line.to_owned()))
        );
    }
    for line in [
        "The pipeline list's precompile may need up to 6 GB more on drive C: it looks once the shaders are translated.",
        "The pipeline list's precompile runs again: this PC's shaders changed",
        "94156 pipelines known, 0 made; 94156 to make, 14 processes",
    ] {
        assert_eq!(shaders_first_end(line), None, "{line}");
    }
}

fn prepared_stamp(exe: &Path, game_dir: &Path) -> Option<String> {
    let meta = std::fs::metadata(exe).ok()?;
    let at = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(format!("{} {} {}", meta.len(), at, game_dir.display()))
}

fn prepare_command(
    play: &Command,
    exe: &Path,
    game_dir: &Path,
    help: &str,
    jobs: Option<usize>,
) -> Command {
    let core = crate::arabic::core_name(exe)
        .filter(|core| Path::new(play.get_program()) == core.as_path());
    let mut c = Command::new(core.as_deref().unwrap_or(exe));
    for (key, value) in play.get_envs() {
        match value {
            Some(value) => c.env(key, value),
            None => c.env_remove(key),
        };
    }
    if let Some(dir) = play.get_current_dir() {
        c.current_dir(dir);
    }
    c.arg("prepare-shaders").arg(game_dir);
    if help.contains("balanced") {
        c.args(["--prepare-mode", "balanced"]);
    }
    if let Some(jobs) = jobs.filter(|_| help.contains("--jobs")) {
        c.arg("--jobs").arg(jobs.to_string());
    }
    if let Some(console) = console_of(play).filter(|_| help.contains("--console")) {
        c.arg("--console").arg(console);
    }
    c
}

fn console_of(play: &Command) -> Option<String> {
    let args: Vec<String> = play
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    args.iter().enumerate().find_map(|(i, arg)| {
        if arg == "--console" {
            args.get(i + 1).cloned()
        } else {
            arg.strip_prefix("--console=").map(str::to_owned)
        }
    })
}

#[cfg(test)]
#[test]
fn every_larp_build_that_preloads_gets_the_warm_up() {
    let dir = std::env::temp_dir().join(format!("dvr-preloads-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let whiskey = dir.join("larp.exe");
    std::fs::write(
        &whiskey,
        b"MZ LARP_PRELOAD (held until every pipeline is made)",
    )
    .unwrap();
    let vodka = dir.join("vodka.exe");
    std::fs::write(
        &vodka,
        b"MZ LARP_PRELOAD it was held until every queued pipeline was made",
    )
    .unwrap();
    let older = dir.join("cnf.exe");
    std::fs::write(&older, b"MZ prepare-shaders only").unwrap();
    assert!(preloads_pipelines(&whiskey));
    assert!(preloads_pipelines(&vodka));
    assert!(!preloads_pipelines(&older));
    assert!(!preloads_pipelines(&dir.join("missing.exe")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(test)]
#[test]
fn every_processor_builds_the_pipelines_until_they_are_made() {
    let cache = std::env::temp_dir().join(format!("dvr-pipelines-mark-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cache);
    std::fs::create_dir_all(&cache).unwrap();
    assert!(pipelines_pending(&cache, Some("1 2 E:/Game")));
    assert!(!pipelines_pending(&cache, None));
    std::fs::write(cache.join(PIPELINES_MARK), "1 2 E:/Game").unwrap();
    assert!(!pipelines_pending(&cache, Some("1 2 E:/Game")));
    assert!(pipelines_pending(&cache, Some("3 4 E:/Game")));
    let mut c = Command::new("larp.exe");
    assert!(cores_while_building(&mut c, true));
    assert!(c
        .get_envs()
        .any(|(k, v)| k == "LARP_CORES" && v == Some(std::ffi::OsStr::new("free"))));
    let mut fresh = Command::new("larp.exe");
    assert!(!cores_while_building(&mut fresh, false));
    assert!(fresh.get_envs().next().is_none());
    let mut chosen = Command::new("larp.exe");
    chosen.env("LARP_CORES", "fast");
    assert!(!cores_while_building(&mut chosen, true));
    assert!(chosen
        .get_envs()
        .any(|(k, v)| k == "LARP_CORES" && v == Some(std::ffi::OsStr::new("fast"))));
    let _ = std::fs::remove_dir_all(&cache);
}

#[cfg(test)]
#[test]
fn the_fast_build_runs_the_ports_own_preparation_with_the_games_folders() {
    let mut play = Command::new("vodka.exe");
    play.env("LARP_CACHE_DIR", "C:/c").arg("run");
    let help = "Usage: prepare-shaders [OPTIONS]\n      --prepare-mode <PREPARE_MODE>\n          - balanced: Also warm compute\n      --jobs <JOBS>";
    let c = prepare_command(
        &play,
        Path::new("vodka.exe"),
        Path::new("G:/game"),
        help,
        Some(20),
    );
    let args: Vec<String> = c
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        args,
        [
            "prepare-shaders",
            "G:/game",
            "--prepare-mode",
            "balanced",
            "--jobs",
            "20"
        ]
    );
    assert!(c
        .get_envs()
        .any(|(k, v)| k == "LARP_CACHE_DIR" && v.is_some()));
    let old = prepare_command(
        &play,
        Path::new("vodka.exe"),
        Path::new("G:/game"),
        "--pipelines",
        None,
    );
    let args: Vec<String> = old
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(args, ["prepare-shaders", "G:/game"]);

    let mut play = Command::new("vodka.exe");
    play.args(["run", "--console", "series-x"]);
    let keyed = prepare_command(
        &play,
        Path::new("vodka.exe"),
        Path::new("G:/game"),
        "Usage: prepare-shaders [OPTIONS]\n      --console <CONSOLE>  Offline pipelines are keyed by console",
        None,
    );
    let args: Vec<String> = keyed
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        args,
        ["prepare-shaders", "G:/game", "--console", "series-x"]
    );
    let mut play = Command::new("vodka.exe");
    play.arg("--console=series-s");
    let older = prepare_command(
        &play,
        Path::new("vodka.exe"),
        Path::new("G:/game"),
        "--jobs",
        None,
    );
    assert!(
        older.get_args().all(|a| a != "--console"),
        "a build without --console in its help is not given it"
    );
}

#[cfg(test)]
#[test]
fn the_warm_up_runs_the_arabic_copy_when_play_does() {
    let port = Path::new("P:/port");
    let exe = port.join("vodka.exe");
    let core = port.join("vodka-ar-core.exe");
    let translated = prepare_command(&Command::new(&core), &exe, Path::new("G:/game"), "", None);
    assert_eq!(Path::new(translated.get_program()), core.as_path());
    let plain = prepare_command(&Command::new(&exe), &exe, Path::new("G:/game"), "", None);
    assert_eq!(Path::new(plain.get_program()), exe.as_path());
    let other = prepare_command(
        &Command::new(port.join("launch.cmd")),
        &exe,
        Path::new("G:/game"),
        "",
        None,
    );
    assert_eq!(Path::new(other.get_program()), exe.as_path());
}

fn fast_shader_prep(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    l: &Launch,
    exe: &Path,
    cache: &Path,
    play: &Command,
    asked: bool,
) -> Result<(), String> {
    if !asked && !l.fast_shaders {
        return Ok(());
    }
    let Some(help) = victory_help(exe, "prepare-shaders") else {
        return Ok(());
    };
    let mark = cache.join(PREPARED_MARK);
    let stamp = prepared_stamp(exe, &l.game_dir);
    let have = std::fs::read_to_string(&mark).unwrap_or_default();
    if !asked && stamp.as_deref().is_some_and(|stamp| stamp == have.trim()) {
        return Ok(());
    }
    let logical = std::thread::available_parallelism().map_or(4, |n| n.get());
    let jobs = (l.gpu_vendor != Some("amd")).then_some(logical.clamp(2, 24));
    let mut command = prepare_command(play, exe, &l.game_dir, &help, jobs);
    let before = crate::platform::physical_memory().map(|(_, free)| free);
    let trimmed = crate::platform::trim_other_programs();
    let after = crate::platform::physical_memory().map(|(_, free)| free);
    let freed = before
        .zip(after)
        .map_or(0, |(before, after)| after.saturating_sub(before) >> 20);
    stage(
        job,
        ctx,
        msg_str!("Preparing the game's shaders with the whole PC before it opens (fast build)"),
    );
    job.lock().unwrap().log.push(format!(
        "Fast shader build: the game opens when this is done, so its first screen waits less. Workers: {}, other programs' memory handed back: {freed} MB from {trimmed} programs.",
        jobs.map_or_else(|| "the port's own choice".to_owned(), |n| n.to_string())
    ));
    let _awake = crate::platform::keep_awake();
    let began = std::time::Instant::now();
    job.lock().unwrap().stoppable = true;
    let result = run_with(job, ctx, &mut command, |pid| {
        crate::platform::boost_program(pid);
        job.lock().unwrap().pid = Some(pid)
    });
    shader_prep_took(job, began);
    let stopped = {
        let mut j = job.lock().unwrap();
        j.stoppable = false;
        j.pid = None;
        j.stopped
    };
    if stopped {
        return Err("stopped".into());
    }
    match result {
        Ok(()) => {
            if let Some(stamp) = stamp {
                let _ = std::fs::create_dir_all(cache);
                let _ = std::fs::write(&mark, stamp);
            }
            job.lock().unwrap().log.push(format!(
                "Fast shader build finished in {} s.",
                began.elapsed().as_secs()
            ));
        }
        Err(error) => job.lock().unwrap().log.push(format!(
            "The fast shader build stopped ({error}); the game builds the rest at its first screen."
        )),
    }
    stage(job, ctx, msg_str!("Playing"));
    Ok(())
}
fn preloads_pipelines(exe: &Path) -> bool {
    crate::launch_profile::program_says(
        exe,
        &[
            "LARP_PRELOAD",
            "held until every pipeline is made",
            "held until every queued pipeline was made",
        ],
    )
    .is_some_and(|found| found[0] && (found[1] || found[2]))
}

fn preload_pipelines(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    cache: &Path,
    stamp: Option<String>,
    mut c: Command,
) -> Result<(), String> {
    if !pipelines_pending(cache, stamp.as_deref()) {
        job.lock()
            .unwrap()
            .log
            .push("This build's pipelines are already made.".to_owned());
        return Ok(());
    }
    if !c.get_envs().any(|(key, _)| key == "LARP_PRELOAD") {
        c.env("LARP_PRELOAD", "1");
    }
    cores_while_building(&mut c, true);
    stage(
        job,
        ctx,
        msg_str!("Preparing the game's shaders with the whole PC before it opens (fast build)"),
    );
    {
        let mut j = job.lock().unwrap();
        j.hold = crate::start_hold::Signals::default();
        j.in_game_prep = true;
        j.stoppable = true;
        j.log.push(format!(
            "Making every pipeline of this build before play: {} opens the game held at its first screen, makes them on every processor and closes it when they are made.",
            Path::new(c.get_program()).display()
        ));
    }
    let made = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let _awake = crate::platform::keep_awake();
    let began = std::time::Instant::now();
    let watch = made.clone();
    let result = run_with(job, ctx, &mut c, |pid| {
        crate::platform::boost_program(pid);
        job.lock().unwrap().pid = Some(pid);
        let job = job.clone();
        std::thread::spawn(move || {
            let mut queued = false;
            loop {
                std::thread::sleep(std::time::Duration::from_millis(500));
                let reading = {
                    let j = job.lock().unwrap();
                    if j.pid != Some(pid) || j.stopped {
                        return;
                    }
                    j.hold.reading()
                };
                queued |= reading.queued.is_some_and(|q| q > 0);
                if reading.ready || (queued && reading.making == Some(0)) {
                    watch.store(true, std::sync::atomic::Ordering::Relaxed);
                    std::thread::sleep(std::time::Duration::from_secs(10));
                    if job.lock().unwrap().pid == Some(pid) {
                        crate::platform::stop_program(pid);
                    }
                    return;
                }
            }
        });
    });
    let stopped = {
        let mut j = job.lock().unwrap();
        j.stoppable = false;
        j.pid = None;
        j.in_game_prep = false;
        j.stopped
    };
    if stopped {
        return Err("stopped".into());
    }
    let done = made.load(std::sync::atomic::Ordering::Relaxed) || result.is_ok();
    if done {
        if let Some(stamp) = stamp {
            let _ = std::fs::create_dir_all(cache);
            let _ = std::fs::write(cache.join(PIPELINES_MARK), &stamp);
            let _ = std::fs::write(cache.join(PREPARED_MARK), &stamp);
        }
        job.lock().unwrap().log.push(format!(
            "Every pipeline of this build is made, in {} s.",
            began.elapsed().as_secs()
        ));
        return Ok(());
    }
    result
}

const PIPELINE_BOOK: &str = "known-pipelines.bin";
const PIPELINES_WARMED_MARK: &str = "warmed.txt";
const PRELOADED_MARK: &str = "preloaded.txt";

fn pipelines_empty(dir: &Path) -> bool {
    std::fs::read_dir(dir).map_or(true, |mut entries| entries.next().is_none())
}

fn preload_switches(
    first_run: bool,
    darner: bool,
    already: impl Fn(&str) -> bool,
) -> Vec<(&'static str, &'static str)> {
    if !first_run {
        return Vec::new();
    }
    [("VICTORY_PRELOAD", true), ("DARNER_PRELOAD", darner)]
        .into_iter()
        .filter(|(key, wanted)| *wanted && !already(key))
        .map(|(key, _)| (key, "1"))
        .collect()
}

#[cfg(test)]
#[test]
fn the_first_run_preloads_like_americas_launcher() {
    let none = |_: &str| false;
    assert_eq!(
        preload_switches(true, false, none),
        vec![("VICTORY_PRELOAD", "1")]
    );
    assert_eq!(
        preload_switches(true, true, none),
        vec![("VICTORY_PRELOAD", "1"), ("DARNER_PRELOAD", "1")]
    );
    assert!(preload_switches(false, true, none).is_empty());
    let own = |key: &str| key == "VICTORY_PRELOAD";
    assert!(preload_switches(true, false, own).is_empty());
    let dir = std::env::temp_dir().join(format!("dvr-preload-{}", std::process::id()));
    assert!(pipelines_empty(&dir));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(pipelines_empty(&dir));
    std::fs::write(dir.join(PRELOADED_MARK), "preloaded\n").unwrap();
    assert!(!pipelines_empty(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

fn prepare_ahead(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &Launch,
    exe: &Path,
) -> Result<(), String> {
    if crate::launch_profile::for_program(exe)
        .is_some_and(|profile| profile.makes_shaders_first(exe).is_some())
    {
        return Ok(());
    }
    let cache = run_cache(&p.repo, &l.game_dir);
    let rpf = l.game_dir.join("shaders.rpf");
    if !l.warm_first && rpf.is_file() && victory_help(exe, "shaders").is_some() {
        let mut command = Command::new(exe);
        command.arg("shaders").arg(&rpf);
        victory_env(&mut command, p, l);
        let stamp = shader_stamp(exe, &command);
        let mark = cache.join(SHADERS_AHEAD_MARK);
        let have = std::fs::read_to_string(&mark).unwrap_or_default();
        if stamp.as_deref() != Some(have.trim()) {
            stage(
                job,
                ctx,
                msg_str!("Preparing the game's shaders for this build (once per build)"),
            );
            let began = std::time::Instant::now();
            let ran = run_stoppable(job, ctx, &mut command);
            shader_prep_took(job, began);
            match ran? {
                Ok(()) => {
                    if let Some(stamp) = stamp {
                        let _ = std::fs::create_dir_all(&cache);
                        let _ = std::fs::write(&mark, stamp);
                    }
                }
                Err(error) => job.lock().unwrap().log.push(format!(
                    "Translating the shaders ahead failed ({error}); they are translated while playing instead."
                )),
            }
        }
    }
    let pipelines = cache.join("pipelines");
    if warm_needed(
        &pipelines.join(PIPELINE_BOOK),
        &pipelines.join(PIPELINES_WARMED_MARK),
    ) && victory_help(exe, "warm").is_some()
    {
        stage(
            job,
            ctx,
            msg_str!("Preparing the pipelines of earlier runs (only new ones)"),
        );
        let mut command = Command::new(exe);
        command.arg("warm");
        victory_env(&mut command, p, l);
        prepare_pipeline_cache(&command)?;
        let began = std::time::Instant::now();
        let ran = run_stoppable(job, ctx, &mut command);
        shader_prep_took(job, began);
        match ran? {
            Ok(()) => {
                let _ = std::fs::write(pipelines.join(PIPELINES_WARMED_MARK), "warmed\n");
            }
            Err(error) => job.lock().unwrap().log.push(format!(
                "Making the pipelines ahead stopped early ({error}); the rest are made while playing."
            )),
        }
    }
    Ok(())
}

fn shader_prep_took(job: &Arc<Mutex<Job>>, began: std::time::Instant) {
    if let Some(telemetry) = job.lock().unwrap().telemetry.as_mut() {
        telemetry.add_shader_prep(began.elapsed().as_secs_f64());
    }
}

fn run_stoppable(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    command: &mut Command,
) -> Result<Result<(), String>, String> {
    job.lock().unwrap().stoppable = true;
    let result = run_with(job, ctx, command, |pid| job.lock().unwrap().pid = Some(pid));
    let stopped = {
        let mut j = job.lock().unwrap();
        j.stoppable = false;
        j.pid = None;
        j.stopped
    };
    if stopped {
        return Err("stopped".into());
    }
    Ok(result)
}

fn shader_stamp(exe: &Path, command: &Command) -> Option<String> {
    let translator = victory_output(exe, &["shader-fingerprint"])
        .map(|out| out.trim().to_owned())
        .filter(|id| {
            (1..=64).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .map(|id| format!("translator|{id}"))
        .or_else(|| {
            let meta = std::fs::metadata(exe).ok()?;
            let modified = meta
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?;
            Some(format!("{}|{}", meta.len(), modified.as_nanos()))
        })?;
    let switch = |name: &str| {
        command
            .get_envs()
            .find(|(key, _)| *key == name)
            .and_then(|(_, value)| value)
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_default()
    };
    Some(format!(
        "{translator}|probe={}|rays={}",
        switch("VICTORY_PROBE_RAYS"),
        switch("VICTORY_BVH_BUILDER")
    ))
}

fn warm_needed(book: &Path, mark: &Path) -> bool {
    let modified = |path: &Path| std::fs::metadata(path).and_then(|meta| meta.modified());
    match (modified(book), modified(mark)) {
        (Err(_), _) => false,
        (Ok(_), Err(_)) => true,
        (Ok(book), Ok(mark)) => book > mark,
    }
}

fn victory_output(exe: &Path, args: &[&str]) -> Option<String> {
    let mut command = Command::new(exe);
    command.args(args).stdin(Stdio::null());
    crate::runner::adapt(&mut command);
    hide_window(&mut command);
    let output = command.output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
#[test]
fn pipelines_are_made_ahead_only_after_runs_wrote_new_ones() {
    let dir = std::env::temp_dir().join(format!("vilauncher-warm-needed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (book, mark) = (dir.join(PIPELINE_BOOK), dir.join(PIPELINES_WARMED_MARK));
    assert!(!warm_needed(&book, &mark), "no book: nothing to make");
    std::fs::write(&book, b"1").unwrap();
    assert!(warm_needed(&book, &mark), "a book never warmed");
    std::fs::write(&mark, b"1").unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    std::fs::File::options()
        .write(true)
        .open(&mark)
        .unwrap()
        .set_modified(later)
        .unwrap();
    assert!(!warm_needed(&book, &mark), "warmed after the book");
    std::fs::File::options()
        .write(true)
        .open(&book)
        .unwrap()
        .set_modified(later + std::time::Duration::from_secs(60))
        .unwrap();
    assert!(warm_needed(&book, &mark), "runs wrote new pipelines since");
    std::fs::remove_dir_all(dir).unwrap();
}

fn game_program_problem(dir: &Path) -> Option<String> {
    let path = dir.join(EXE_NAME);
    let mut magic = [0u8; 2];
    let read = std::fs::File::open(&path)
        .and_then(|mut file| std::io::Read::read_exact(&mut file, &mut magic));
    match read {
        Ok(()) if &magic == b"MZ" => None,
        Ok(()) => Some(format!(
            "The game's program {} is not a Windows program, so the game cannot load it. Copy the game files again from your own copy, then press Play.",
            path.display()
        )),
        Err(error) if path.is_file() => Some(game_program_unreadable(&path, &error)),
        Err(_) => None,
    }
}

const TTDB_GRAPHICS_SIZE: u64 = 34_411_776;

fn larp_game_folder_problem(dir: &Path) -> (Option<String>, Vec<String>) {
    let mut notes = Vec::new();
    if !dir.join(EXE_NAME).is_file() {
        return (None, notes);
    }
    if !dir.join("appdata0.rpf").is_file() {
        let renamed = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .find(|name| {
                let lower = name.to_ascii_lowercase();
                lower.starts_with("appdata0") && lower.ends_with(".rpf")
            });
        let folder = dir.display();
        return (
            Some(match renamed {
                Some(name) => msg!(
                    "The game folder {folder} has {name} but no appdata0.rpf, so the game would stop within a second. Rename {name} to appdata0.rpf, then press Play."
                ),
                None => msg!(
                    "The game folder {folder} has no appdata0.rpf beside game_scarlett_master.exe, so the game would stop within a second. Choose the folder that holds the game's program together with its .rpf files, or copy appdata0.rpf from your own copy of the game, then press Play."
                ),
            }),
            notes,
        );
    }
    let ttdb = dir.join("data").join("ttdb");
    let graphics = ttdb.join("graphics").join("ttdb_graphics.ttpf");
    match std::fs::metadata(&graphics) {
        Ok(meta) if meta.len() != TTDB_GRAPHICS_SIZE => notes.push(format!(
            "{} is {} bytes, not the {TTDB_GRAPHICS_SIZE} of the retail game: if the game stops a few seconds after the title screen, copy it again from your own copy.",
            graphics.display(),
            meta.len()
        )),
        Ok(_) => {}
        Err(_) if ttdb.is_dir() => {
            let folder = dir.display();
            return (
                Some(msg!(
                    "The game folder {folder} has data\\ttdb but not data\\ttdb\\graphics\\ttdb_graphics.ttpf, so the game would stop as it enters the world. Copy that file from your own complete copy of the game into the same place, then press Play."
                )),
                notes,
            );
        }
        Err(_) => notes.push(format!(
            "{} was not found: if the game stops a few seconds after the title screen, the game copy is incomplete.",
            graphics.display()
        )),
    }
    (None, notes)
}

#[cfg(test)]
#[test]
fn an_incomplete_game_copy_is_named_before_larp_starts() {
    let dir = std::env::temp_dir().join(format!("vil-larp-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(larp_game_folder_problem(&dir), (None, vec![]));
    std::fs::write(dir.join(EXE_NAME), b"MZ").unwrap();
    std::fs::write(dir.join("appdata0 (1).rpf"), b"x").unwrap();
    let (stop, _) = larp_game_folder_problem(&dir);
    assert!(stop.is_some_and(|stop| stop.contains("Rename appdata0 (1).rpf")));
    std::fs::remove_file(dir.join("appdata0 (1).rpf")).unwrap();
    let (stop, _) = larp_game_folder_problem(&dir);
    assert!(stop.is_some_and(|stop| stop.contains("no appdata0.rpf")));
    std::fs::write(dir.join("appdata0.rpf"), b"x").unwrap();
    let (stop, notes) = larp_game_folder_problem(&dir);
    assert_eq!(stop, None);
    assert_eq!(notes.len(), 1);
    std::fs::create_dir_all(dir.join("data/ttdb/graphics")).unwrap();
    let (stop, _) = larp_game_folder_problem(&dir);
    assert!(stop.is_some_and(|stop| stop.contains("ttdb_graphics.ttpf")));
    std::fs::write(dir.join("data/ttdb/graphics/ttdb_graphics.ttpf"), b"short").unwrap();
    let (stop, notes) = larp_game_folder_problem(&dir);
    assert_eq!(stop, None);
    assert!(notes[0].contains("not the 34411776"));
    std::fs::remove_dir_all(&dir).unwrap();
}

fn game_program_unreadable(path: &Path, error: &std::io::Error) -> String {
    let path = path.display();
    msg!(
        "The game's program {path} is in the game folder but cannot be opened ({error}), so the build cannot start the game. Copy the game files from your own copy into a folder of your own (a game installed by the Xbox app or the Microsoft Store keeps its files closed to other programs), choose that folder in Settings, then press Play."
    )
}

fn game_files_ok(dir: &Path) -> bool {
    missing_game_files(dir).is_empty()
}

pub(crate) fn missing_game_files(dir: &Path) -> Vec<&'static str> {
    REQUIRED
        .iter()
        .copied()
        .filter(|name| !dir.join(name).is_file())
        .collect()
}

fn fix_game_files(l: &mut Launch, log: &dyn Fn(String)) -> Result<String, String> {
    let places = game_search_places(
        &l.game_dir,
        crate::platform::home_folder(),
        crate::platform::game_search_roots(),
    );
    fix_game_files_in(l, &places, log)
}

fn fix_game_files_in(
    l: &mut Launch,
    places: &[PathBuf],
    log: &dyn Fn(String),
) -> Result<String, String> {
    let chosen = l.game_dir.clone();
    if chosen.is_dir() {
        let missing = missing_game_files(&chosen);
        if !missing.is_empty() {
            log(format!("Not in the chosen folder: {}.", missing.join(", ")));
        }
    }
    log(game_search_start(&chosen, places));
    let search = search_for_game(&chosen, places);
    if let Some(found) = search.complete {
        l.game_dir = found.clone();
        log(format!("Every required file is in {}.", found.display()));
        return Ok(format!(
            "Found the game in {} and checked every required file.",
            found.display()
        ));
    }
    Err(game_not_found(&search, places))
}

fn game_search_start(chosen: &Path, places: &[PathBuf]) -> String {
    let chosen_text = chosen.display().to_string();
    match (chosen_text.is_empty(), places.is_empty()) {
        (true, true) => "No game folder is chosen and there is no drive to search.".to_string(),
        (true, false) => format!(
            "No game folder is chosen. Searching for the game files in {}, {GAME_SEARCH_DEPTH} folders down.",
            listed_places(places)
        ),
        (false, true) => format!("Searching for the game files from {chosen_text} onwards."),
        (false, false) => format!(
            "Searching for the game files from {chosen_text} onwards, then in {}, {GAME_SEARCH_DEPTH} folders down.",
            listed_places(places)
        ),
    }
}

fn game_not_found(search: &GameSearch, places: &[PathBuf]) -> String {
    if let Some((dir, missing)) = &search.partial {
        return format!(
            "The game's program is in {}, but that folder lacks {}. Copy every game file from your own copy into one folder, then choose it with Browse.",
            dir.display(),
            missing.join(", ")
        );
    }
    if places.is_empty() {
        return "There was no drive to search. Choose your game folder with Browse.".to_string();
    }
    format!(
        "No folder with every required game file ({EXE_NAME}, MicrosoftGame.Config and the .rpf archives) was found in {}, {GAME_SEARCH_DEPTH} folders down. Choose your game folder with Browse.",
        listed_places(places)
    )
}

fn install_missing_tools(job: &Arc<Mutex<Job>>, ctx: &Ctx) -> Result<(), String> {
    let mut have = tools::detect();
    if have.ready() {
        return Ok(());
    }
    if have.cargo.is_none() && tools::rustup().is_some() {
        repair_rust_toolchain(job, ctx, None)?;
        have = tools::detect();
        if have.ready() {
            return Ok(());
        }
    }
    if !have.clt {
        let missing = crate::platform::build_tools_missing();
        if !missing.is_empty() {
            job.lock().unwrap().log.push(format!(
                "The C++ build tools are missing: {}.",
                missing.join(", ")
            ));
        }
        if let Some((installer, arguments)) = crate::platform::build_tools_modify() {
            let failure = add_build_tools_parts(job, ctx, &installer, &arguments);
            have = tools::detect();
            if have.ready() {
                return Ok(());
            }
            if let Some(failure) = failure {
                if have.git.is_some() && have.cargo.is_some() {
                    return Err(failure);
                }
            }
        }
    }
    let steps = tools::install_steps(&have);
    if steps.is_empty() && cfg!(all(unix, not(target_os = "macos"))) {
        return Err(tools::LINUX_PACKAGES_HINT.to_string());
    }
    if !tools::has_manager() {
        return Err(install_by_hand());
    }
    for step in steps {
        let what = step.what;
        stage(job, ctx, &msg!("Installing {what} (this can take a while)"));
        if step.program == "winget" {
            install_with_winget(job, ctx, what, &step.args)?;
            if what == tools::BUILD_TOOLS {
                add_cpp_tools_to_visual_studio(job, ctx);
            }
            continue;
        }
        let mut c = Command::new(step.program);
        c.args(&step.args);
        if let Err(error) = run(job, ctx, &mut c) {
            if !step.opens_installer {
                return Err(format!("{what}: {error}"));
            }
            if !tools::wait_until_installed(what, 5) {
                return Err(format!(
                    "{what}: the installer did not start ({error}). In Terminal run `sudo xcode-select --reset`, then `xcode-select --install`, finish Apple's installer and press Install again."
                ));
            }
            continue;
        }
        if step.opens_installer {
            stage(
                job,
                ctx,
                msg_str!("Waiting for the Command Line Tools installer"),
            );
            if !tools::wait_until_installed(what, 900) {
                return Err(msg!(
                    "the {what} installer was not finished (its window may still be open). Run Install missing tools again when it is."
                ));
            }
        }
    }
    if tools::detect().cargo.is_none() && tools::rustup().is_some() {
        repair_rust_toolchain(job, ctx, None)?;
    }
    let missing = crate::platform::build_tools_missing();
    if !missing.is_empty() && !tools::detect().clt {
        let parts = missing.join(", ");
        return Err(msg!(
            "The C++ build tools are still missing {parts}. Open the Visual Studio Installer, press Modify on your Visual Studio, add them under Individual components, then press Install missing tools again."
        ));
    }
    if cfg!(all(unix, not(target_os = "macos"))) {
        let now = tools::detect();
        if !now.ready() {
            return Err(tools::LINUX_PACKAGES_HINT.to_string());
        }
    }
    Ok(())
}

fn add_build_tools_parts(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    installer: &Path,
    arguments: &str,
) -> Option<String> {
    let what = tools::BUILD_TOOLS;
    stage(job, ctx, &msg!("Installing {what} (this can take a while)"));
    job.lock().unwrap().log.push(format!(
        "Visual Studio is installed without the C++ libraries or the Windows SDK; adding them: {} {arguments}",
        installer.display()
    ));
    match crate::platform::run_setup(installer, arguments) {
        Ok(0 | 3010) => {
            if !tools::wait_until_installed(what, 600) {
                job.lock().unwrap().log.push(
                    "The Visual Studio Installer finished, but the C++ libraries or the Windows SDK are still missing.".into(),
                );
            }
            None
        }
        Ok(code) => {
            job.lock().unwrap().log.push(format!(
                "The Visual Studio Installer ended with code {code}."
            ));
            Some(vs_installer_failure(code))
        }
        Err(crate::elevation::NotRun::Refused) => {
            job.lock().unwrap().log.push(
                "Windows' prompt for the Visual Studio Installer was answered No or closed.".into(),
            );
            Some(vs_installer_failure(crate::elevation::CANCELLED))
        }
        Err(not) => {
            job.lock().unwrap().log.push(format!(
                "Could not start the Visual Studio Installer: {}",
                not.say(&shown_name(installer))
            ));
            None
        }
    }
}

fn vs_installer_failure(code: i32) -> String {
    let reason = match code {
        5007 => msg_str!(
            "it refused the change because this PC does not meet one of its requirements (a restart Windows is still waiting for can cause this). Restart Windows, then press Fix and verify again. If it refuses again, open the Visual Studio Installer and press Modify on your Visual Studio: it shows what is missing."
        ),
        1001 => msg_str!(
            "the Visual Studio Installer is already open. Close it, then press Fix and verify again."
        ),
        1003 | 8006 => msg_str!(
            "Visual Studio is open. Close it, then press Fix and verify again."
        ),
        1618 => msg_str!(
            "another installation is running. Let it finish (or restart Windows), then press Fix and verify again."
        ),
        740 | 1223 | 1602 | 5004 | -1073741510 => msg_str!(
            "the change was cancelled, or Windows' permission prompt was declined. Press Fix and verify again and choose Yes when Windows asks."
        ),
        8010 => msg_str!(
            "this version of Windows is not supported by that Visual Studio. Update Windows, then press Fix and verify again."
        ),
        -1073720687 => msg_str!(
            "it could not reach Microsoft's servers. Check the internet connection, then press Fix and verify again."
        ),
        _ => msg_str!(
            "open the Visual Studio Installer, press Modify on your Visual Studio, add Desktop development with C++, then press Fix and verify again. Its logs (dd_setup files in %TEMP%) say what failed."
        ),
    };
    msg!("The Visual Studio Installer could not add the C++ build tools (code {code}): {reason}")
}

#[test]
fn the_visual_studio_installers_codes_say_what_to_do() {
    let blocked = vs_installer_failure(5007);
    assert!(blocked.contains("code 5007"));
    assert!(blocked.contains("Restart Windows"));
    assert!(!blocked.contains("winget"));
    assert!(vs_installer_failure(8006).contains("Visual Studio is open"));
    assert!(vs_installer_failure(1618).contains("another installation"));
    assert!(vs_installer_failure(1).contains("dd_setup"));
}

fn install_with_winget(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    what: &str,
    args: &[String],
) -> Result<(), String> {
    let log = |line: String| job.lock().unwrap().log.push(line);
    let settled = |error: &str| -> Option<Result<(), String>> {
        use tools::WingetOutcome::*;
        match tools::winget_outcome(error) {
            AlreadyInstalled => {
                log(format!("{what} is already installed; checking it."));
                Some(Ok(()))
            }
            RestartToFinish => {
                log(format!(
                    "{what} is installed; Windows asks for a restart to finish ({error})."
                ));
                Some(Ok(()))
            }
            Cancelled => Some(Err(format!(
                "{what}: the install was cancelled, or Windows' permission prompt was declined ({error}). Press Install again and choose Yes when Windows asks."
            ))),
            Blocked => Some(Err(format!(
                "{what}: another installation is running, or Windows needs a restart first ({error}). Let it finish (or restart Windows), then press Install again."
            ))),
            Failed => None,
        }
    };
    let mut c = crate::platform::on_path("winget");
    c.args(args);
    let error = match run(job, ctx, &mut c) {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };
    if let Some(result) = settled(&error) {
        return result;
    }
    log(format!("{what}: winget failed ({error}); retrying once."));
    stage(
        job,
        ctx,
        "Resetting winget's package list, then trying again",
    );
    let mut update = crate::platform::on_path("winget");
    update.args(["source", "update"]);
    if run(job, ctx, &mut update).is_err() {
        let mut reset = crate::platform::on_path("winget");
        reset.args(["source", "reset", "--force"]);
        let _ = run(job, ctx, &mut reset);
    }
    let mut again = crate::platform::on_path("winget");
    again.args(args);
    let error = match run(job, ctx, &mut again) {
        Ok(()) => return Ok(()),
        Err(error) => error,
    };
    settled(&error).unwrap_or_else(|| {
        Err(format!(
            "{what}: {error}. Install {what} by hand from {} and press Fix again.",
            tools::manual_install_page(what)
        ))
    })
}

fn add_cpp_tools_to_visual_studio(job: &Arc<Mutex<Job>>, ctx: &Ctx) {
    if crate::platform::build_tools_installed() {
        return;
    }
    if let Some((installer, arguments)) = crate::platform::build_tools_modify() {
        let _ = add_build_tools_parts(job, ctx, &installer, &arguments);
    }
}

fn install_by_hand() -> String {
    #[cfg(windows)]
    {
        "winget (the Windows package manager) is not on this PC. Install them by hand: git-scm.com, rustup.rs and the Visual Studio Build Tools (Desktop development with C++).".into()
    }
    #[cfg(target_os = "macos")]
    {
        "Install them by hand: `xcode-select --install` in Terminal, then GitHub Desktop or Homebrew's git, then rustup from rustup.rs.".into()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        tools::LINUX_PACKAGES_HINT.into()
    }
}

fn fix_tools(job: &Arc<Mutex<Job>>, ctx: &Ctx) -> Result<String, String> {
    install_missing_tools(job, ctx)?;
    let have = tools::detect();
    if have.ready() {
        Ok(format!(
            "Git, Rust and the {} are installed and answer{}. The installed git is {}.",
            tools::BUILD_TOOLS,
            if cfg!(windows) { "" } else { " on this Mac" },
            tools::git_version().unwrap_or_else(|| "git".into())
        ))
    } else {
        let missing = have.missing();
        Err(format!(
            "these tools still do not answer: {}. {}",
            missing.join(", "),
            tools::by_hand_hint(&missing)
        ))
    }
}

fn fix_build(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
) -> Result<String, String> {
    if project_exe(p).is_ok() {
        return Ok("The build and its program are still there.".into());
    }
    stage(job, ctx, msg_str!("Rebuilding the missing program"));
    install(job, ctx, p, project_installed(&p.repo), l)?;
    let expected = installed_exe(&p.repo);
    let found = project_exe(p).map_err(|_| {
        format!(
            "The build finished, but its program is not at {}. Check whether antivirus removed it, then press Fix and verify again.",
            expected.display()
        )
    })?;
    if release::read(&target_dir(&p.repo)).is_some() {
        return Ok(format!(
            "Installed again from its release: {}.",
            found.display()
        ));
    }
    let (exe, _) = crate::platform::program_for(&found);
    let mut c = Command::new(&exe);
    c.arg("--version");
    hide_window(&mut c);
    let answers =
        !crate::platform::is_gui_program(&exe) && c.output().is_ok_and(|out| out.status.success());
    if !answers {
        return Err(format!(
            "{} was rebuilt but did not answer --version.",
            exe.display()
        ));
    }
    Ok(format!(
        "Rebuilt and checked that {} answers.",
        exe.display()
    ))
}

fn shader_heap_job(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &Launch,
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Setting the NVIDIA shader heap"));
    if !cfg!(windows) {
        return Err(msg!("The NVIDIA shader heap is set on Windows only."));
    }
    if !has_nvidia(l) {
        return Err(msg!(
            "This PC has no NVIDIA graphics card, so there is no NVIDIA shader heap to set."
        ));
    }
    let exe = project_exe(p)?;
    let core = match crate::arabic::prepare(&exe, &l.game_dir)? {
        crate::arabic::Arabic::Plain => None,
        crate::arabic::Arabic::Core(core) | crate::arabic::Arabic::Made { core, .. } => Some(core),
    };
    set_shader_heap(job, ctx, l, &exe, core.as_deref(), HeapAsk::Player)
}

fn through_arabic(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    l: &Launch,
    exe: &Path,
    c: Command,
) -> Result<Command, String> {
    let (core, made) = match crate::arabic::prepare(exe, &l.game_dir)? {
        crate::arabic::Arabic::Plain => return Ok(c),
        crate::arabic::Arabic::Core(core) => (core, None),
        crate::arabic::Arabic::Made { core, again } => (core, Some(again)),
    };
    if made == Some(true) {
        job.lock().unwrap().log.push(format!(
            "{} was missing (an antivirus or a cleanup may have removed it), so DVR made it again.",
            core.display()
        ));
    }
    job.lock().unwrap().log.push(format!(
        "The Arabic translation is on the game: starting {}, a copy of this port that DVR made for the translated game.",
        core.display()
    ));
    if made.is_some() {
        heap_for_new_core(job, ctx, l, exe, &core);
    }
    Ok(crate::arabic::through(&core, &c))
}

fn heap_for_new_core(job: &Arc<Mutex<Job>>, ctx: &Ctx, l: &Launch, exe: &Path, core: &Path) {
    let heap = crate::launch_profile::for_program(exe)
        .is_some_and(|profile| profile.shader_heap_command.is_some());
    if !cfg!(windows) || !has_nvidia(l) || !heap {
        return;
    }
    say_own(&mut job.lock().unwrap(), format!(
        "DVR just made {}, and NVIDIA's driver may have no shader heap entry for it yet. Without it the game can lose the graphics device right after the loading screen (0x887A0005), so DVR checks the setting before the first start; Windows asks for administrator rights only if the driver does not have it yet.",
        core.display()
    ));
    stage(job, ctx, msg_str!("Setting the NVIDIA shader heap"));
    if let Err(error) = set_shader_heap(job, ctx, l, exe, Some(core), HeapAsk::Play) {
        job.lock().unwrap().log.push(format!(
            "The NVIDIA shader heap was not set for {} ({error}). The game starts anyway; if it closes right after the loading screen, press Set beside NVIDIA shader heap in the port's Graphics tab.",
            core.display()
        ));
    }
    stage(job, ctx, msg_str!("Playing"));
}

fn has_nvidia(l: &Launch) -> bool {
    l.hardware
        .gpus
        .iter()
        .any(|(vendor, _)| *vendor == Some("nvidia"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeapAsk {
    Player,
    Play,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeapRetry {
    AsAdministrator,
    NotAtPlay,
    No,
}

#[derive(Debug, PartialEq, Eq)]
enum HeapNext {
    Done { changed: bool },
    Elevate,
    Skip,
    Fail(HeapFail),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeapFail {
    NotNvidia,
    Nvapi(i32),
    Helper,
}

fn heap_retry(ask: HeapAsk, declined: bool) -> HeapRetry {
    if ask == HeapAsk::Play && declined {
        HeapRetry::NotAtPlay
    } else {
        HeapRetry::AsAdministrator
    }
}

fn heap_next(outcome: &crate::nv_heap::Outcome, retry: HeapRetry) -> HeapNext {
    use crate::nv_heap::Outcome;
    match outcome {
        Outcome::Set => HeapNext::Done { changed: true },
        Outcome::AlreadyOn => HeapNext::Done { changed: false },
        needs if crate::nv_heap::needs_administrator(needs) => match retry {
            HeapRetry::AsAdministrator => HeapNext::Elevate,
            HeapRetry::NotAtPlay => HeapNext::Skip,
            HeapRetry::No => {
                HeapNext::Fail(HeapFail::Nvapi(crate::nv_heap::INVALID_USER_PRIVILEGE))
            }
        },
        Outcome::NotNvidia => HeapNext::Fail(HeapFail::NotNvidia),
        Outcome::Nvapi(code) => HeapNext::Fail(HeapFail::Nvapi(*code)),
        Outcome::Refused | Outcome::Failed => HeapNext::Fail(HeapFail::Helper),
    }
}

fn heap_failure(fail: HeapFail) -> String {
    match fail {
        HeapFail::NotNvidia => msg!("NVIDIA's driver is not installed on this PC, so there is no NVIDIA shader heap to set. Install the NVIDIA driver, then try again."),
        HeapFail::Nvapi(code) => msg!("NVIDIA's driver did not take the shader heap setting (NVAPI error {code}), so nothing was changed. Update the NVIDIA driver, then try again."),
        HeapFail::Helper => msg!("DVR could not change NVIDIA's driver settings, so the NVIDIA shader heap was not set. The log has the reason."),
    }
}

fn heap_want(help: Option<&str>, vram_gb: Option<f64>) -> crate::nv_heap::Want {
    match help {
        Some(help) if takes_heap_size(help) => {
            crate::nv_heap::Want::Size(crate::launch_profile::Profile::shader_heap_mb(vram_gb))
        }
        _ => crate::nv_heap::Want::Bit,
    }
}

fn heap_wanted(want: crate::nv_heap::Want) -> String {
    match want {
        crate::nv_heap::Want::Bit => format!(
            "bit {:#010X}; a program without a profile goes into \"{}\"",
            crate::nv_heap::HEAP_BIT,
            crate::nv_heap::PROFILE
        ),
        crate::nv_heap::Want::Size(mb) => format!(
            "at least {mb} MB; a program without a profile goes into \"{}\"",
            crate::nv_heap::SIZED_PROFILE
        ),
        crate::nv_heap::Want::Cache => format!(
            "unlimited, {:#010X}; a program without a profile goes into \"{}\"",
            crate::nv_heap::CACHE_UNLIMITED,
            crate::nv_heap::PROFILE
        ),
    }
}

fn nv_cache_job(job: &Arc<Mutex<Job>>, ctx: &Ctx, p: &Project, l: &Launch) -> Result<(), String> {
    stage(job, ctx, msg_str!("Setting NVIDIA's shader cache size"));
    if !cfg!(windows) || !has_nvidia(l) || !crate::nv_heap::driver_present() {
        return Err(msg!(
            "This PC has no NVIDIA graphics card, so there is no NVIDIA shader cache to set."
        ));
    }
    let exe = project_exe(p)?;
    let core = match crate::arabic::prepare(&exe, &l.game_dir)? {
        crate::arabic::Arabic::Plain => None,
        crate::arabic::Arabic::Core(core) | crate::arabic::Arabic::Made { core, .. } => Some(core),
    };
    let say = |line: String| job.lock().unwrap().log.push(line);
    let names =
        crate::nv_heap::checked_names(&heap_programs(&exe, core.as_deref(), HeapAsk::Player))
            .map_err(|error| {
                say(format!(
                    "DVR does not pass this program name to NVIDIA's driver: {error}"
                ));
                msg!("The port's program name has characters DVR does not pass to NVIDIA's driver, so the NVIDIA shader cache size was not set.")
            })?;
    let shown = names.join(" and ");
    let want = crate::nv_heap::Want::Cache;
    let args = crate::nv_heap::command_args(want, &names);
    say(format!(
        "Setting NVIDIA's shader cache size for {shown} in its own driver profile, not for other games (setting {:#010X}, {}).",
        want.setting(),
        heap_wanted(want)
    ));
    let (first, ended) = heap_helper(&args).map_err(|error| {
        say(format!("DVR's driver settings helper did not run: {error}"));
        msg!("DVR's driver settings helper did not run, so the NVIDIA shader cache size was not set. The log has the reason.")
    })?;
    let outcome = if crate::nv_heap::needs_administrator(&first) {
        say(format!(
            "NVIDIA's driver needs administrator rights to change {shown}'s profile, so DVR asks Windows once."
        ));
        let programs = names.join(", ");
        stage(
            job,
            ctx,
            &msg!("Windows asks for administrator rights once, to set NVIDIA's shader cache size to Unlimited for {programs}"),
        );
        let me = std::env::current_exe().map_err(|error| error.to_string())?;
        let mut c = Command::new(&me);
        c.args(&args);
        match crate::platform::run_elevated(&c, |_| {}) {
            Ok(status) => crate::nv_heap::outcome(status.code()),
            Err(crate::elevation::NotRun::Refused) => {
                return Err(msg!("Setting NVIDIA's shader cache size needs administrator rights, and Windows' prompt was answered No, so nothing was changed."));
            }
            Err(not) => {
                say(format!(
                    "Windows did not start {} as administrator: {not:?}",
                    me.display()
                ));
                return Err(not.say(&shown_name(&me)));
            }
        }
    } else {
        first
    };
    match outcome {
        crate::nv_heap::Outcome::Set => {
            say(format!(
                "NVIDIA's shader cache size for {shown} is now Unlimited."
            ));
            Ok(())
        }
        crate::nv_heap::Outcome::AlreadyOn => {
            say(format!(
                "NVIDIA's shader cache size for {shown} was already Unlimited."
            ));
            Ok(())
        }
        crate::nv_heap::Outcome::NotNvidia => Err(msg!(
            "This PC has no NVIDIA graphics card, so there is no NVIDIA shader cache to set."
        )),
        other => {
            say(format!(
                "DVR's driver settings helper ended with {ended} ({other:?})."
            ));
            Err(msg!(
                "NVIDIA's driver did not take the shader cache size. The log has the reason."
            ))
        }
    }
}

fn heap_done(changed: bool, asked: bool, shown: &str) -> String {
    match (changed, asked) {
        (true, _) => format!("The NVIDIA shader heap is on for {shown}."),
        (false, true) => {
            format!("The NVIDIA shader heap was already on for {shown}, so nothing was changed.")
        }
        (false, false) => format!("The NVIDIA shader heap was already on for {shown}, so nothing was changed and Windows was not asked for administrator rights."),
    }
}

fn set_shader_heap(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    l: &Launch,
    exe: &Path,
    core: Option<&Path>,
    ask: HeapAsk,
) -> Result<(), String> {
    let Some(subcommand) =
        crate::launch_profile::for_program(exe).and_then(|profile| profile.shader_heap_command)
    else {
        return Err(msg!(
            "This build has no command that sets the NVIDIA shader heap."
        ));
    };
    let help = match victory_probe(exe, subcommand) {
        Ok(Help::Text(help)) => Some(help),
        Ok(Help::NoCommand) => None,
        Err(error) => {
            job.lock().unwrap().log.push(format!(
                "Could not ask {} whether it has the {subcommand} command: {error}",
                exe.display()
            ));
            return Err(msg!("DVR could not ask this build whether it sets the NVIDIA shader heap, so nothing was changed. The log has the reason; try again, and update the build if it keeps happening."));
        }
    };
    let want = heap_want(help.as_deref(), l.vram_gb);
    job.lock().unwrap().log.push(match (help.is_some(), want) {
        (false, _) => format!(
            "{} has no {subcommand} command, so DVR sets the NVIDIA shader heap in the driver's settings itself.",
            exe.display()
        ),
        (true, crate::nv_heap::Want::Size(mb)) => format!(
            "{} sets the NVIDIA shader heap with `{subcommand} --mb`. DVR writes the same driver setting, {mb} MB, with its own code, so the build never runs as administrator.",
            exe.display()
        ),
        (true, crate::nv_heap::Want::Bit | crate::nv_heap::Want::Cache) => format!(
            "{} turns on the NVIDIA driver's larger shader heap with `{subcommand}`. DVR writes the same driver setting with its own code, so the build never runs as administrator.",
            exe.display()
        ),
    });
    heap_through_dvr(job, ctx, &heap_programs(exe, core, ask), want, ask)?;
    if help.is_some() {
        read_heap_back(job, core.unwrap_or(exe), subcommand);
    }
    Ok(())
}

fn heap_programs(exe: &Path, core: Option<&Path>, ask: HeapAsk) -> Vec<String> {
    let programs: Vec<&Path> = match (ask, core) {
        (HeapAsk::Play, Some(core)) => vec![core],
        (_, core) => [Some(exe), core].into_iter().flatten().collect(),
    };
    let native = ask == HeapAsk::Player && native_play::has_a_game_of_its_own(exe);
    programs
        .into_iter()
        .filter_map(|program| Some(program.file_name()?.to_str()?.to_owned()))
        .chain(native.then(|| crate::native_engine::MANDYS_GAME.to_owned()))
        .collect()
}

fn heap_through_dvr(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    programs: &[String],
    want: crate::nv_heap::Want,
    ask: HeapAsk,
) -> Result<(), String> {
    if !crate::nv_heap::driver_present() {
        return Err(heap_failure(HeapFail::NotNvidia));
    }
    let names = crate::nv_heap::checked_names(programs).map_err(|error| {
        job.lock()
            .unwrap()
            .log
            .push(format!("DVR does not pass this program name to NVIDIA's driver: {error}"));
        msg!("The port's program name has characters DVR does not pass to NVIDIA's driver, so the NVIDIA shader heap was not set. Use a program name made of letters, digits, spaces, dots, dashes, underscores and brackets.")
    })?;
    let shown = names.join(" and ");
    let args = crate::nv_heap::command_args(want, &names);
    let say = |line: String| job.lock().unwrap().log.push(line);
    say(format!(
        "Reading NVIDIA's driver settings for {shown} first, without administrator rights (setting {:#010X}, {}).",
        want.setting(),
        heap_wanted(want)
    ));
    let (first, ended) = heap_helper(&args).map_err(|error| {
        say(format!("DVR's driver settings helper did not run: {error}"));
        heap_failure(HeapFail::Helper)
    })?;
    let declined = ask == HeapAsk::Play && heap_declined(&names);
    match heap_next(&first, heap_retry(ask, declined)) {
        HeapNext::Done { changed } => {
            say(heap_done(changed, false, &shown));
            Ok(())
        }
        HeapNext::Elevate => heap_as_administrator(job, ctx, &args, &names),
        HeapNext::Skip => Err(format!(
            "Windows' administrator prompt for {shown} was answered No before, so DVR does not ask again when you press Play"
        )),
        HeapNext::Fail(fail) => {
            say(format!(
                "DVR's driver settings helper ended with {ended} ({first:?})."
            ));
            Err(heap_failure(fail))
        }
    }
}

fn heap_helper(
    args: &[String],
) -> Result<(crate::nv_heap::Outcome, std::process::ExitStatus), String> {
    let me = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut c = Command::new(me);
    c.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_window(&mut c);
    let status = c.status().map_err(|error| error.to_string())?;
    Ok((crate::nv_heap::outcome(status.code()), status))
}

fn heap_as_administrator(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    args: &[String],
    names: &[String],
) -> Result<(), String> {
    let say = |line: String| job.lock().unwrap().log.push(line);
    let shown = names.join(" and ");
    say(format!(
        "NVIDIA's driver needs administrator rights to add the shader heap for {shown}, so DVR asks Windows once."
    ));
    let programs = names.join(", ");
    let me = std::env::current_exe().map_err(|error| {
        say(format!(
            "DVR could not find its own program for Windows' administrator prompt: {error}"
        ));
        msg!("DVR could not prepare its own program for Windows' administrator prompt, so the NVIDIA shader heap was not set. The log has the reason.")
    })?;
    let marked = crate::elevation::has_mark_of_the_web(&me);
    if marked {
        say(format!(
            "DVR runs from a downloaded file that carries the Mark of the Web, so Windows may check {} with SmartScreen before its administrator prompt.",
            me.display()
        ));
        stage(
            job,
            ctx,
            &msg!("DVR was started from a downloaded file, so Windows may first show its blue SmartScreen box. Run it only if you trust this copy of DVR. Windows asks for administrator rights once, to set the NVIDIA shader heap for {programs}"),
        );
    } else {
        stage(
            job,
            ctx,
            &msg!("Windows asks for administrator rights once, to set the NVIDIA shader heap for {programs}"),
        );
    }
    say(format!(
        "Starting {} as administrator, only for DVR's own driver settings step.",
        me.display()
    ));
    let program = shown_name(&me);
    let mut c = Command::new(&me);
    c.args(args);
    let ran = crate::platform::run_elevated(&c, |_| {});
    let status = match ran {
        Ok(status) => status,
        Err(crate::elevation::NotRun::Refused) => {
            remember_heap_declined(names, true);
            return Err(msg!("Setting the NVIDIA shader heap needs administrator rights, and Windows' prompt was answered No, so nothing was changed."));
        }
        Err(not) => {
            say(format!(
                "Windows did not start {program} as administrator: {not:?}"
            ));
            return Err(not.say(&program));
        }
    };
    remember_heap_declined(names, false);
    match heap_next(&crate::nv_heap::outcome(status.code()), HeapRetry::No) {
        HeapNext::Done { changed } => {
            say(heap_done(changed, true, &shown));
            Ok(())
        }
        next => {
            say(format!(
                "DVR's driver settings helper ended with {status} as administrator."
            ));
            Err(heap_failure(match next {
                HeapNext::Fail(fail) => fail,
                HeapNext::Done { .. } | HeapNext::Elevate | HeapNext::Skip => HeapFail::Helper,
            }))
        }
    }
}

fn read_heap_back(job: &Arc<Mutex<Job>>, program: &Path, subcommand: &str) {
    let mut check = Command::new(program);
    check.arg(subcommand).stdin(Stdio::null());
    if let Some(dir) = program.parent() {
        check.current_dir(dir);
    }
    hide_window(&mut check);
    match check.output() {
        Ok(out) => {
            let mut j = job.lock().unwrap();
            j.log.extend(
                String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .chain(String::from_utf8_lossy(&out.stderr).lines())
                    .map(str::trim_end)
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned),
            );
        }
        Err(error) => job.lock().unwrap().log.push(format!(
            "Could not read the setting back with {subcommand}: {error}"
        )),
    }
}

fn heap_declined_file() -> PathBuf {
    workspace().join("nv-heap-declined.txt")
}

fn heap_declined(names: &[String]) -> bool {
    declined_among(
        &std::fs::read_to_string(heap_declined_file()).unwrap_or_default(),
        names,
    )
}

fn remember_heap_declined(names: &[String], declined: bool) {
    let file = heap_declined_file();
    let before = std::fs::read_to_string(&file).unwrap_or_default();
    let after = declined_list(&before, names, declined);
    if after == before {
        return;
    }
    let _ = if after.is_empty() {
        std::fs::remove_file(&file)
    } else {
        std::fs::write(&file, after)
    };
}

fn declined_among(list: &str, names: &[String]) -> bool {
    list.lines().any(|line| {
        names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(line.trim()))
    })
}

fn declined_list(list: &str, names: &[String], declined: bool) -> String {
    let mut kept: Vec<&str> = list
        .lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty() && !names.iter().any(|name| name.eq_ignore_ascii_case(line))
        })
        .collect();
    if declined {
        kept.extend(names.iter().map(String::as_str));
    }
    kept.iter().map(|line| format!("{line}\n")).collect()
}

fn takes_heap_size(help: &str) -> bool {
    help.split(|c: char| c.is_whitespace() || c == ',' || c == '=')
        .any(|word| word == "--mb")
}

#[cfg(test)]
#[test]
fn the_shader_heap_follows_each_builds_help_with_dvrs_own_command() {
    use crate::nv_heap::Want;
    let larpcity = "Usage: larp.exe nv-profile [OPTIONS]\n\nOptions:\n      --mb <MB>  Shader heap size\n      --dxcache-mb <MB|unlimited>\n  -h, --help";
    let vodka = "Put NVIDIA's shader heap setting into this program's driver profile\n\nUsage: vodka.exe nvprofile\n\nOptions:\n  -h, --help  Print help";
    assert!(takes_heap_size(larpcity));
    assert!(!takes_heap_size(vodka));
    assert!(!takes_heap_size("--mbps is not it"));
    assert_eq!(heap_want(Some(larpcity), Some(8.0)), Want::Size(1024));
    assert_eq!(heap_want(Some(larpcity), Some(12.0)), Want::Size(2048));
    assert_eq!(heap_want(Some(larpcity), None), Want::Size(1024));
    assert_eq!(heap_want(Some(vodka), Some(12.0)), Want::Bit);
    assert_eq!(heap_want(None, Some(12.0)), Want::Bit);
    let names = ["larp.exe".to_owned(), "larp-ar-core.exe".to_owned()];
    for want in [
        heap_want(Some(larpcity), Some(8.0)),
        heap_want(Some(larpcity), Some(16.0)),
        heap_want(Some(vodka), None),
        heap_want(None, None),
    ] {
        let args = crate::nv_heap::command_args(want, &names);
        assert_eq!(args[0], crate::nv_heap::FLAG);
        assert_eq!(
            crate::nv_heap::asked(&args[1..]),
            Ok((want, names.to_vec()))
        );
    }
}

#[cfg(test)]
#[test]
fn windows_is_asked_only_when_the_driver_needs_administrator_rights() {
    use crate::nv_heap::Outcome;
    let needs = Outcome::Nvapi(crate::nv_heap::INVALID_USER_PRIVILEGE);
    for retry in [
        HeapRetry::AsAdministrator,
        HeapRetry::NotAtPlay,
        HeapRetry::No,
    ] {
        assert_eq!(
            heap_next(&Outcome::AlreadyOn, retry),
            HeapNext::Done { changed: false }
        );
        assert_eq!(
            heap_next(&Outcome::Set, retry),
            HeapNext::Done { changed: true }
        );
        assert_eq!(
            heap_next(&Outcome::NotNvidia, retry),
            HeapNext::Fail(HeapFail::NotNvidia)
        );
        assert_eq!(
            heap_next(&Outcome::Nvapi(-182), retry),
            HeapNext::Fail(HeapFail::Nvapi(-182))
        );
        assert_eq!(
            heap_next(&Outcome::Refused, retry),
            HeapNext::Fail(HeapFail::Helper)
        );
        assert_eq!(
            heap_next(&Outcome::Failed, retry),
            HeapNext::Fail(HeapFail::Helper)
        );
    }
    assert_eq!(
        heap_next(&needs, HeapRetry::AsAdministrator),
        HeapNext::Elevate
    );
    assert_eq!(heap_next(&needs, HeapRetry::NotAtPlay), HeapNext::Skip);
    assert_eq!(
        heap_next(&needs, HeapRetry::No),
        HeapNext::Fail(HeapFail::Nvapi(-137))
    );
    assert_eq!(
        heap_retry(HeapAsk::Player, false),
        HeapRetry::AsAdministrator
    );
    assert_eq!(
        heap_retry(HeapAsk::Player, true),
        HeapRetry::AsAdministrator
    );
    assert_eq!(heap_retry(HeapAsk::Play, false), HeapRetry::AsAdministrator);
    assert_eq!(heap_retry(HeapAsk::Play, true), HeapRetry::NotAtPlay);
}

#[cfg(test)]
#[test]
fn a_no_at_windows_prompt_is_remembered_until_the_heap_is_set() {
    let both = ["vodka.exe".to_owned(), "vodka-ar-core.exe".to_owned()];
    let list = declined_list("", &both, true);
    assert_eq!(list, "vodka.exe\nvodka-ar-core.exe\n");
    assert!(declined_among(&list, &both));
    assert!(declined_among(&list, &["VODKA-AR-CORE.EXE".to_owned()]));
    assert!(!declined_among(&list, &["larp.exe".to_owned()]));
    assert!(!declined_among("", &both));
    let more = declined_list(&list, &["larp.exe".to_owned()], true);
    assert_eq!(
        declined_list(&more, &both, true),
        "larp.exe\nvodka.exe\nvodka-ar-core.exe\n"
    );
    assert_eq!(declined_list(&more, &both, false), "larp.exe\n");
    assert_eq!(declined_list(" \n\n", &both, false), "");
}

#[cfg(test)]
#[test]
fn the_heap_is_checked_for_the_programs_that_run_so_a_set_program_is_not_asked_again() {
    use crate::nv_heap::Outcome;
    let names =
        |list: &[&str]| -> Vec<String> { list.iter().map(|name| (*name).to_owned()).collect() };
    let unelevated = |driver_has: &[&str], asked: &[String]| {
        if asked
            .iter()
            .all(|name| driver_has.iter().any(|has| has.eq_ignore_ascii_case(name)))
        {
            Outcome::AlreadyOn
        } else {
            Outcome::Nvapi(crate::nv_heap::INVALID_USER_PRIVILEGE)
        }
    };
    for (port, own, core_name) in [
        ("vodka", "vodka.exe", "vodka-ar-core.exe"),
        ("larp", "larp.exe", "larp-ar-core.exe"),
    ] {
        let exe = Path::new("ports").join(port).join(own);
        let core = crate::arabic::core_name(&exe).unwrap();
        assert_eq!(
            heap_programs(&exe, Some(&core), HeapAsk::Play),
            names(&[core_name])
        );
        assert_eq!(heap_programs(&exe, None, HeapAsk::Play), names(&[own]));
        assert_eq!(heap_programs(&exe, None, HeapAsk::Player), names(&[own]));
        assert_eq!(
            heap_programs(&exe, Some(&core), HeapAsk::Player),
            names(&[own, core_name])
        );
        for declined in [false, true] {
            assert_eq!(
                heap_next(
                    &unelevated(
                        &[core_name],
                        &heap_programs(&exe, Some(&core), HeapAsk::Play)
                    ),
                    heap_retry(HeapAsk::Play, declined)
                ),
                HeapNext::Done { changed: false }
            );
        }
        let upper = own.to_ascii_uppercase();
        for driver_has in [&[own][..], &[upper.as_str(), "other.exe"]] {
            assert_eq!(
                heap_next(
                    &unelevated(driver_has, &heap_programs(&exe, None, HeapAsk::Player)),
                    heap_retry(HeapAsk::Player, false)
                ),
                HeapNext::Done { changed: false }
            );
        }
        assert_eq!(
            heap_next(
                &unelevated(&[own], &heap_programs(&exe, Some(&core), HeapAsk::Play)),
                heap_retry(HeapAsk::Play, false)
            ),
            HeapNext::Elevate
        );
        assert_eq!(
            heap_next(
                &unelevated(
                    &[core_name],
                    &heap_programs(&exe, Some(&core), HeapAsk::Player)
                ),
                heap_retry(HeapAsk::Player, false)
            ),
            HeapNext::Elevate
        );
    }
}

fn clear_shader_cache_job(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Clearing the shader cache"));
    let exe = project_exe(p).unwrap_or_default();
    let finding = diagnose::Finding {
        title: "The player asked to clear the shader cache.".to_string(),
        detail: "Deletes what is inside the project's cache folder and checks that it is empty; the next Play fills it again.".to_string(),
        fix: Some(diagnose::FIX_CLEAR_SHADER_CACHE),
        heavy: false,
        data: None,
        advice: None,
    };
    apply_finding(job, ctx, p, l, &exe, &finding).map(|_| ())
}

fn clear_shader_cache(p: &Project) -> Result<String, String> {
    let root = move_files::cache_home(&p.repo);
    let dir = project_cache(&p.repo);
    let bytes = crate::shader_cache::clear(&root, &dir)?;
    Ok(format!(
        "Cleared {:.1} MB from {} and checked it is empty; the next Play fills it again.",
        bytes as f64 / 1_000_000.0,
        dir.display()
    ))
}

fn fix_cache(p: &Project, job: &Arc<Mutex<Job>>, game_dir: &Path) -> Result<String, String> {
    let dir = run_cache(&p.repo, game_dir);
    if !dir.exists() {
        return Ok("The cache folder was already gone.".into());
    }
    remove_tree_forcibly(&dir, &|line| job.lock().unwrap().log.push(line))?;
    if dir.exists() && std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!("{} is still not empty.", dir.display()));
    }
    Ok(format!(
        "Deleted {}; it is rebuilt on the next Play.",
        dir.display()
    ))
}

fn fix_image_cache(cache: &Path, job: &Arc<Mutex<Job>>) -> Result<String, String> {
    let dir = cache.join("images");
    if !dir.exists() {
        return Ok("The cached program image was already gone.".into());
    }
    remove_tree_forcibly(&dir, &|line| job.lock().unwrap().log.push(line))?;
    if dir.exists() && std::fs::read_dir(&dir).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!("{} is still not empty.", dir.display()));
    }
    Ok(format!(
        "Deleted {}; the shader cache stays, and the next Play makes the image again.",
        dir.display()
    ))
}

#[cfg(test)]
#[test]
fn the_image_cache_fix_keeps_the_shaders() {
    let cache = std::env::temp_dir().join(format!("vil-image-cache-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cache);
    std::fs::create_dir_all(cache.join("images")).unwrap();
    std::fs::write(cache.join("images").join("victory-image-1.dll"), b"MZ").unwrap();
    std::fs::write(cache.join("pipelines.bin"), b"x").unwrap();
    let job = Arc::new(Mutex::new(Job::default()));
    let done = fix_image_cache(&cache, &job).unwrap();
    assert!(done.contains("Deleted"), "{done}");
    assert!(!cache.join("images").exists());
    assert!(cache.join("pipelines.bin").exists());
    assert!(fix_image_cache(&cache, &job)
        .unwrap()
        .contains("already gone"));
    std::fs::remove_dir_all(&cache).unwrap();
}

fn fix_quarantine(exe: &Path) -> Result<String, String> {
    if !crate::platform::is_quarantined(exe) {
        return Ok(format!("{} is no longer in quarantine.", exe.display()));
    }
    crate::platform::clear_quarantine(exe);
    if crate::platform::is_quarantined(exe) {
        return Err(format!(
            "{} is still in quarantine. Allow it in System Settings > Privacy & Security, or run: xattr -dr com.apple.quarantine \"{}\"",
            exe.display(),
            exe.display()
        ));
    }
    Ok(format!(
        "Cleared the quarantine flag from {} and checked it.",
        exe.display()
    ))
}

fn fix_exec_bit(exe: &Path) -> Result<String, String> {
    #[cfg(unix)]
    {
        crate::platform::make_executable(exe);
        use std::os::unix::fs::PermissionsExt;
        let mode = exe
            .metadata()
            .map_err(|error| error.to_string())?
            .permissions()
            .mode();
        if mode & 0o111 == 0 {
            return Err(format!(
                "{} still is not executable (mode {mode:o}).",
                exe.display()
            ));
        }
        Ok(format!(
            "Set the execute bit on {} and checked it.",
            exe.display()
        ))
    }
    #[cfg(not(unix))]
    {
        let _ = exe;
        Ok("The system has no execute bit.".into())
    }
}

fn fix_permissions(p: &Project, game_dir: &Path) -> Result<String, String> {
    let data = project_data(&p.repo);
    let cache = run_cache(&p.repo, game_dir);
    clear_read_only(&data);
    clear_read_only(&cache);
    if !diagnose::writable(&data) {
        return Err(format!("{} is still not writable.", data.display()));
    }
    if !diagnose::writable(&cache) {
        return Err(format!("{} is still not writable.", cache.display()));
    }
    Ok(format!(
        "Cleared read-only flags and wrote a probe in {} and {}.",
        data.display(),
        cache.display()
    ))
}

fn free_bytes(dir: &Path) -> Option<u64> {
    crate::platform::free_bytes(dir)
}

type Freed = (Vec<String>, Vec<(String, String)>);

const NEVER_FREED: &[&str] = &["vicemods", "mods", "scripts", "plugins", "update", "data"];

fn free_other_caches(
    root: &Path,
    game: Option<&Path>,
    keep: &str,
    running: &dyn Fn(&str) -> bool,
    remove: &dyn Fn(&Path) -> std::io::Result<()>,
    log: &dyn Fn(String),
) -> Freed {
    let (mut removed, mut skipped) = (Vec::new(), Vec::new());
    let canonical = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    if let Some(game) = game.filter(|g| !g.as_os_str().is_empty()) {
        if canonical(game).starts_with(canonical(root)) {
            log(format!(
                "Left the shader cache folder {} alone: it is or holds the game folder.",
                root.display()
            ));
            return (removed, skipped);
        }
    }
    let Ok(entries) = std::fs::read_dir(root) else {
        return (removed, skipped);
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|t| t.is_dir()))
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| !name.eq_ignore_ascii_case(keep) && name != "agility")
        .filter(|name| !NEVER_FREED.iter().any(|n| name.eq_ignore_ascii_case(n)))
        .collect();
    names.sort();
    for name in names {
        if running(&name) {
            log(format!("Kept the cache of {name}: its game is running."));
            skipped.push((name, "its game is running".to_string()));
            continue;
        }
        let dir = root.join(&name);
        clear_read_only(&dir);
        match remove(&dir) {
            Ok(()) => removed.push(name),
            Err(_) if !dir.exists() => removed.push(name),
            Err(error) => {
                log(format!("Skipped the cache of {name}: {error}"));
                skipped.push((name, error.to_string()));
            }
        }
    }
    (removed, skipped)
}

fn game_running_from(name: &str) -> bool {
    move_files::bases()
        .iter()
        .flat_map(|base| {
            [
                base.join("repos").join(name),
                base.join("target").join(name),
            ]
        })
        .any(|dir| dir.is_dir() && crate::platform::programs_running_under(&dir))
}

fn fix_disk(p: &Project, job: &Arc<Mutex<Job>>, game: &Path) -> Result<String, String> {
    let root = move_files::cache_home(&p.repo);
    let (removed, skipped) = free_other_caches(
        &root,
        Some(game),
        &slug(&p.repo),
        &game_running_from,
        &|dir| std::fs::remove_dir_all(dir),
        &|line| job.lock().unwrap().log.push(line),
    );
    disk_fix_outcome(removed.len(), skipped.len(), free_bytes(&root))
}

fn disk_fix_outcome(removed: usize, skipped: usize, after: Option<u64>) -> Result<String, String> {
    let kept = if skipped == 0 {
        String::new()
    } else {
        format!(" {skipped} in use were left alone.")
    };
    let did = if removed == 0 {
        "There was no other project's shader cache to remove".to_string()
    } else {
        format!("Removed {removed} old shader cache(s)")
    };
    let Some(after) = after else {
        return Ok(format!("{did}.{kept}"));
    };
    let gb = after as f64 / 1024.0 / 1024.0 / 1024.0;
    if after < 6 * 1024 * 1024 * 1024u64 {
        return Err(format!(
            "{did}, and the install drive still has only {gb:.1} GB free.{kept} The launcher needs 6 GB there: free space on it, then run Fix and verify again."
        ));
    }
    Ok(format!(
        "{did}; the install drive now has {gb:.1} GB free.{kept}"
    ))
}

#[test]
fn the_disk_fix_answer_reads_as_its_own_sentence() {
    const GB: u64 = 1024 * 1024 * 1024;
    let error = disk_fix_outcome(0, 0, Some(3 * GB)).unwrap_err();
    assert!(
        error.starts_with("There was no other project's shader cache to remove, and"),
        "{error}"
    );
    assert!(error.contains("only 3.0 GB free."), "{error}");
    let error = disk_fix_outcome(2, 1, Some(GB)).unwrap_err();
    assert!(
        error.starts_with("Removed 2 old shader cache(s), and"),
        "{error}"
    );
    assert!(error.contains(" 1 in use were left alone."), "{error}");
    let done = disk_fix_outcome(3, 0, Some(20 * GB)).unwrap();
    assert_eq!(
        done,
        "Removed 3 old shader cache(s); the install drive now has 20.0 GB free."
    );
    assert_eq!(
        disk_fix_outcome(1, 0, None).unwrap(),
        "Removed 1 old shader cache(s)."
    );
}

#[test]
fn freeing_space_skips_busy_and_running_caches_and_keeps_going() {
    let root = std::env::temp_dir().join(format!("vilauncher-free-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for name in ["mine", "agility", "busy", "playing", "old"] {
        std::fs::create_dir_all(root.join(name)).unwrap();
        std::fs::write(root.join(name).join("shaders.bin"), b"x").unwrap();
    }
    let lines = Mutex::new(Vec::new());
    let (removed, skipped) = free_other_caches(
        &root,
        None,
        "MINE",
        &|name| name == "playing",
        &|dir| {
            if dir.ends_with("busy") {
                Err(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "Access is denied. (os error 5)",
                ))
            } else {
                std::fs::remove_dir_all(dir)
            }
        },
        &|line| lines.lock().unwrap().push(line),
    );
    assert_eq!(removed, ["old"]);
    assert_eq!(
        skipped
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["busy", "playing"]
    );
    for name in ["mine", "agility", "busy", "playing"] {
        assert!(root.join(name).is_dir(), "{name} must stay");
    }
    assert!(!root.join("old").exists());
    assert_eq!(lines.lock().unwrap().len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn freeing_space_never_touches_the_game_folder_or_mod_folders() {
    let root = std::env::temp_dir().join(format!("vilauncher-free-game-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for name in ["vicemods", "mods", "scripts", "old"] {
        std::fs::create_dir_all(root.join(name)).unwrap();
        std::fs::write(root.join(name).join("journal.json"), b"x").unwrap();
    }
    std::fs::write(root.join("menyoo.asi"), b"x").unwrap();
    let remove = |dir: &Path| std::fs::remove_dir_all(dir);
    let log = |_line: String| {};
    for game in [root.clone(), root.join("old")] {
        let (removed, _) = free_other_caches(&root, Some(&game), "x", &|_| false, &remove, &log);
        assert!(removed.is_empty());
    }
    for name in ["vicemods", "mods", "scripts", "old"] {
        assert!(
            root.join(name).join("journal.json").is_file(),
            "{name} must stay"
        );
    }
    let elsewhere = std::env::temp_dir().join("vilauncher-free-game-elsewhere");
    let (removed, _) = free_other_caches(&root, Some(&elsewhere), "x", &|_| false, &remove, &log);
    assert_eq!(removed, ["old"]);
    assert!(root.join("vicemods").is_dir() && root.join("mods").is_dir());
    assert!(root.join("scripts").is_dir() && root.join("menyoo.asi").is_file());
    let _ = std::fs::remove_dir_all(&root);
}

fn merge_switches(existing: &str, pairs: &[(String, String)]) -> String {
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect();
    for (name, value) in pairs {
        let wanted = format!("{name}={value}");
        let prefix = format!("{name}=");
        if let Some(line) = lines
            .iter_mut()
            .find(|line| line.trim_start().starts_with(&prefix))
        {
            *line = wanted;
        } else {
            lines.push(wanted);
        }
    }
    lines.join("\n")
}

fn fix_repo_switch(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &mut Launch,
    data: Option<&str>,
) -> Result<String, String> {
    let pairs: Vec<(String, String)> = data
        .unwrap_or("")
        .lines()
        .filter_map(|line| line.split_once('='))
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    if pairs.is_empty() {
        return Err("the repo's switch line could not be read.".into());
    }
    l.extra = merge_switches(&l.extra, &pairs);
    let mut added = Vec::new();
    for (name, value) in &pairs {
        let wanted = format!("{name}={value}");
        if !l.extra.lines().any(|line| line.trim() == wanted) {
            return Err(format!("{wanted} did not stay in the launch switches."));
        }
        added.push(wanted);
    }
    {
        let mut job = job.lock().unwrap();
        match &mut job.adjusted_switches {
            Some((repo, pending)) if repo == &p.repo => {
                for (name, value) in &pairs {
                    if let Some(slot) = pending.iter_mut().find(|(have, _)| have == name) {
                        slot.1 = value.clone();
                    } else {
                        pending.push((name.clone(), value.clone()));
                    }
                }
            }
            slot => *slot = Some((p.repo.clone(), pairs.clone())),
        }
    }
    Ok(format!(
        "Set {} from the project's own notes and read it back; saved for the next Play.",
        added.join(", ")
    ))
}

fn fix_graphics(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &mut Launch,
    memory: bool,
) -> Result<String, String> {
    let before = l.graphics;
    let mut g = before;
    if memory {
        g.render_scale = g.render_scale.min(0.25);
        if g.output.height().is_some_and(|height| height > 1080) {
            g.output = OutputResolution::P1080;
        }
        g.memory = g.memory.max(MemorySaver::Light);
    } else {
        g.render_scale = (g.render_scale - 0.15).max(0.25);
    }
    g.fix_8gb = true;
    g.series_s = true;
    if g == before {
        return Ok(format!(
            "The settings were already safe (render scale {:.2}).",
            g.render_scale
        ));
    }
    if g.render_scale > before.render_scale || !g.fix_8gb || !g.series_s {
        return Err("The lowered settings did not pass the check.".into());
    }
    l.graphics = g;
    l.series_s = g.series_s;
    l.scale = g.render_scale;
    l.output = g.output;
    if !l.extra.contains("VICTORY_TEXTURE_DROP_MIPS") {
        l.extra
            .push_str("\nVICTORY_TEXTURE_DROP_MIPS=2\nVICTORY_NULL_COLOR=grey");
    }
    if g.memory != before.memory {
        l.extra.push_str(&g.memory.lines());
    }
    job.lock().unwrap().adjusted_graphics = Some((p.repo.clone(), g));
    Ok(format!(
        "Render scale {:.2} -> {:.2}, Series S, texture fix on, output {:?}, memory saver {:?}; saved for the next Play.",
        before.render_scale, g.render_scale, g.output, g.memory
    ))
}

fn fix_graphics_device(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &mut Launch,
    larp: Option<&crate::launch_profile::Profile>,
) -> Result<String, String> {
    let done = fix_graphics(job, p, l, false)?;
    if !larp_stream_budget_helps(larp, l.vram_gb) || l.graphics.runtime.stream_budget {
        return Ok(done);
    }
    let mut g = l.graphics;
    g.runtime.stream_budget = true;
    l.graphics = g;
    job.lock().unwrap().adjusted_graphics = Some((p.repo.clone(), g));
    Ok(format!(
        "{done} larp's Lower stream budget on; saved for the next Play."
    ))
}

fn larp_stream_budget_helps(
    larp: Option<&crate::launch_profile::Profile>,
    vram_gb: Option<f64>,
) -> bool {
    larp.and_then(|profile| profile.stream_budget_mb(vram_gb))
        .is_some()
}

#[test]
fn the_device_fix_lowers_larps_stream_budget_only_where_it_stays_above_the_ports_floor() {
    let larp = crate::launch_profile::PROFILES
        .iter()
        .find(|profile| profile.id == "larp");
    assert!(larp_stream_budget_helps(larp, Some(9.5)));
    assert!(!larp_stream_budget_helps(larp, Some(8.0)));
    assert!(!larp_stream_budget_helps(larp, Some(6.0)));
    assert!(!larp_stream_budget_helps(larp, Some(12.0)));
    assert!(!larp_stream_budget_helps(larp, None));
    assert!(!larp_stream_budget_helps(None, Some(9.5)));
    let job = Arc::new(Mutex::new(Job::default()));
    let mut launch = test_launch(std::env::temp_dir());
    launch.vram_gb = Some(9.5);
    launch.graphics.runtime.stream_budget = false;
    let done = fix_graphics_device(&job, &test_project(), &mut launch, larp).unwrap();
    assert!(done.contains("stream budget"), "{done}");
    assert!(launch.graphics.runtime.stream_budget && launch.graphics.series_s);
    let (_, saved) = job.lock().unwrap().adjusted_graphics.clone().unwrap();
    assert!(saved.runtime.stream_budget);
    let mut eight = test_launch(std::env::temp_dir());
    eight.vram_gb = Some(8.0);
    eight.graphics.runtime.stream_budget = false;
    let done = fix_graphics_device(&job, &test_project(), &mut eight, larp).unwrap();
    assert!(!done.contains("stream budget"), "{done}");
    assert!(!eight.graphics.runtime.stream_budget);
    let mut other = test_launch(std::env::temp_dir());
    other.vram_gb = Some(9.5);
    other.graphics.runtime.stream_budget = false;
    fix_graphics_device(&job, &test_project(), &mut other, None).unwrap();
    assert!(!other.graphics.runtime.stream_budget);
}

fn fix_commit(job: &Arc<Mutex<Job>>, p: &Project, l: &mut Launch) -> Result<String, String> {
    let before = l.graphics;
    let mut g = before;
    g.series_s = true;
    g.memory = g.memory.max(MemorySaver::Light);
    if g == before {
        return Ok(format!(
            "The settings were already light (Series S, memory saver {:?}).",
            g.memory
        ));
    }
    l.graphics = g;
    l.series_s = g.series_s;
    if g.memory != before.memory {
        l.extra.push_str(&g.memory.lines());
    }
    job.lock().unwrap().adjusted_graphics = Some((p.repo.clone(), g));
    Ok(format!(
        "Series S, memory saver {:?}; render scale {:.2} and output {:?} kept; saved for the next Play.",
        g.memory, g.render_scale, g.output
    ))
}

#[test]
fn the_commit_fix_keeps_the_picture_and_lightens_memory() {
    let job = Arc::new(Mutex::new(Job::default()));
    let mut launch = test_launch(std::env::temp_dir());
    launch.series_s = false;
    launch.graphics.series_s = false;
    launch.graphics.render_scale = 0.75;
    launch.graphics.output = OutputResolution::P1440;
    launch.graphics.memory = MemorySaver::Normal;
    let done = fix_commit(&job, &test_project(), &mut launch).unwrap();
    assert!(done.contains("Series S"), "{done}");
    let g = launch.graphics;
    assert!(g.series_s && launch.series_s);
    assert_eq!(g.memory, MemorySaver::Light);
    assert_eq!(g.render_scale, 0.75);
    assert_eq!(g.output, OutputResolution::P1440);
    assert!(job.lock().unwrap().adjusted_graphics.is_some());
    assert!(fix_commit(&job, &test_project(), &mut launch)
        .unwrap()
        .contains("already"));
}

fn open_driver_page(vendor: Option<&str>) -> Result<String, String> {
    let url = match vendor {
        Some("nvidia") => "https://www.nvidia.com/Download/index.aspx",
        Some("amd") => "https://www.amd.com/en/support",
        Some("intel") => "https://www.intel.com/content/www/us/en/download-center/home.html",
        _ => "https://www.microsoft.com/en-us/windows/windows-update",
    };
    open_url(url)?;
    Ok(format!("Opened {url}; install what the maker offers."))
}

fn open_url(url: &str) -> Result<(), String> {
    crate::platform::open_url(url)
}

fn apply_finding(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
    exe: &Path,
    finding: &diagnose::Finding,
) -> Result<Option<String>, String> {
    let Some(id) = finding.fix else {
        say_own(
            &mut job.lock().unwrap(),
            format!("Warning: {} {}", finding.title, finding.detail),
        );
        return Ok(None);
    };
    say_own(
        &mut job.lock().unwrap(),
        format!("Fix and verify: {} {}", finding.title, finding.detail),
    );
    ctx.request_repaint();
    let logger = |line: String| {
        say_own(&mut job.lock().unwrap(), line);
        ctx.request_repaint();
    };
    let done = match id {
        diagnose::FIX_AGILITY => diagnose::fix_logging(
            id,
            exe,
            &repo_dir(&p.repo),
            &workspace().join("cache").join("agility"),
            &logger,
        ),
        diagnose::FIX_GAME_FILES => fix_game_files(l, &logger).inspect(|_| {
            job.lock().unwrap().fixed_game_dir = Some(l.game_dir.display().to_string());
        }),
        diagnose::FIX_TOOLS => fix_tools(job, ctx),
        diagnose::FIX_BUILD => fix_build(job, ctx, p, l),
        diagnose::FIX_CACHE => fix_cache(p, job, &l.game_dir),
        diagnose::FIX_CLEAR_SHADER_CACHE => clear_shader_cache(p),
        diagnose::FIX_IMAGE_CACHE => fix_image_cache(&run_cache(&p.repo, &l.game_dir), job),
        diagnose::FIX_PERMISSIONS => fix_permissions(p, &l.game_dir),
        diagnose::FIX_DISK => fix_disk(p, job, &l.game_dir),
        diagnose::FIX_GRAPHICS_MEMORY => fix_graphics(job, p, l, true),
        diagnose::FIX_COMMIT_MEMORY => fix_commit(job, p, l),
        diagnose::FIX_GRAPHICS_DEVICE => {
            let larp = crate::launch_profile::for_program(exe);
            fix_graphics_device(job, p, l, larp)
        }
        diagnose::FIX_DRIVER_PAGE => open_driver_page(l.gpu_vendor),
        diagnose::FIX_REPO_SWITCH => fix_repo_switch(job, p, l, finding.data.as_deref()),
        diagnose::FIX_QUARANTINE => fix_quarantine(exe),
        diagnose::FIX_EXEC_BIT => fix_exec_bit(exe),
        diagnose::FIX_SHADER_HEAP => {
            shader_heap_job(job, ctx, p, l).map(|()| msg!("NVIDIA shader heap set").to_string())
        }
        _ => Err(format!("There is no fix called {id}.")),
    }
    .map(Some)
    .map_err(|error| format!("{} {error}", finding.title));
    if let Err(error) = &done {
        job.lock()
            .unwrap()
            .log
            .push(format!("Could not fix: {error}"));
    }
    done
}

fn run_fixes(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
    all: bool,
) -> Result<(), String> {
    let exe = project_exe(p)?;
    let data = project_data(&p.repo);
    let cache = run_cache(&p.repo, &l.game_dir);
    let last_log = job.lock().unwrap().last_log.clone();
    let check = diagnose::Check {
        exe: &exe,
        game_dir: &l.game_dir,
        repo_dir: &repo_dir(&p.repo),
        data: &data,
        cache: &cache,
        last_log: &last_log,
        switches: &check_switches(l, starts_native(&exe, l)),
        installed: true,
        game_ok: game_files_ok(&l.game_dir),
        unplugged: !drive_connected(&l.game_dir),
        slow: all,
        free_bytes: all.then(|| free_bytes(&cache)).flatten(),
        gpu: l.gpu_vendor,
        hardware: Some(&l.hardware),
        commit_fix: if last_log.is_empty() {
            diagnose::CommitFix::default()
        } else {
            commit_fix_reach(p, l)
        },
    };
    let findings = diagnose::preflight(&check);
    if findings.is_empty() {
        job.lock()
            .unwrap()
            .log
            .push("No known problem was found.".to_string());
        return Ok(());
    }
    let mut tried = 0;
    let mut failures = Vec::new();
    let without_game = runs_without_game(p, l);
    for finding in &findings {
        if finding.heavy && !all {
            say_own(
                &mut job.lock().unwrap(),
                format!("Left for Fix and verify (heavy): {}", finding.title),
            );
            continue;
        }
        if (without_game && finding.fix == Some(diagnose::FIX_GAME_FILES))
            || (p.runs_standalone()
                && finding.fix == Some(diagnose::FIX_AGILITY)
                && !diagnose::exe_names_agility(&exe))
        {
            continue;
        }
        tried += 1;
        match apply_finding(job, ctx, p, l, &exe, finding) {
            Ok(Some(done)) => {
                let mut j = job.lock().unwrap();
                j.log.push(format!("Fixed and checked: {done}"));
                if let (Some(telemetry), Some(id)) = (j.telemetry.as_mut(), finding.fix) {
                    telemetry.fixes(&[id]);
                }
            }
            Ok(None) => {}
            Err(error) => failures.push(error),
        }
        ctx.request_repaint();
    }
    if failures.is_empty() {
        job.lock().unwrap().log.push(format!(
            "Verified: {tried} problem(s) fixed or checked; every check passed."
        ));
        Ok(())
    } else {
        Err(failures.join(" | "))
    }
}

fn fix_known_problems(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
) -> Result<(), String> {
    stage(job, ctx, msg_str!("Checking every known problem"));
    if project_exe(p).is_err() {
        let done = fix_build(job, ctx, p, l)?;
        job.lock()
            .unwrap()
            .log
            .push(format!("Fixed and checked: {done}"));
    }
    run_fixes(job, ctx, p, l, true)
}

fn has_native_play(help: &str) -> bool {
    [
        "--series-s",
        "--res",
        "--dlss",
        "--set",
        "--no-framegen-ready",
    ]
    .into_iter()
    .all(|flag| help.split_whitespace().any(|word| word == flag))
}

fn native_nvidia_args(l: &Launch, help: &str) -> Result<(Vec<String>, Vec<String>), String> {
    let supports = |flag: &str| help.split_whitespace().any(|word| word == flag);
    let mut notes = Vec::new();
    let mut given: Vec<String> = Vec::new();
    let mut args = l.args.iter();
    while let Some(arg) = args.next() {
        let (flag, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(flag, value)| (flag, Some(value)));
        if flag == "--console" {
            let value = inline.map(str::to_owned).or_else(|| args.next().cloned());
            match value.as_deref() {
                Some("series-s") => given.push("--series-s".into()),
                Some("series-x") => {}
                _ => return Err(format!("{arg} names no console")),
            }
            continue;
        }
        if !supports(flag) {
            return Err(format!(
                "the launch argument {flag} is one `play` does not take"
            ));
        }
        given.push(arg.clone());
        match flag {
            "--series-s" | "--no-framegen-ready" | "--framegen-ready" | "--preload"
                if inline.is_none() => {}
            "--res" | "--dlss" | "--framegen" | "--fg-type" | "--fps" | "--set" => {
                let value = match inline {
                    Some(value) => value.to_string(),
                    None => match args.next() {
                        Some(value) if !value.starts_with("--") => {
                            given.push(value.clone());
                            value.clone()
                        }
                        _ => return Err(format!("the launch argument {flag} has no value")),
                    },
                };
                if flag == "--set" && !native_set_allowed(&value) {
                    return Err(format!(
                        "the launch argument --set {value} names a switch DVR does not pass on"
                    ));
                }
            }
            _ => {
                return Err(format!(
                    "the launch argument {arg} is one `play` does not take"
                ))
            }
        }
    }
    let has = |flag: &str| given.iter().any(|arg| arg.split('=').next() == Some(flag));
    let mut native = Vec::new();
    if l.series_s && !has("--series-s") {
        native.push("--series-s".into());
    }
    if !has("--res") {
        match l.output {
            OutputResolution::Default | OutputResolution::P1440 => {}
            OutputResolution::P1080 => native.extend(["--res".into(), "1080to1440".into()]),
            OutputResolution::P2160 => native.extend(["--res".into(), "4k".into()]),
            other => notes.push(format!(
                "this build's play has no {other:?} output: it uses its own picture size (F1 menu, else 1440p)"
            )),
        }
    }
    native.extend(given);
    if !extra_names(&l.extra, "VICTORY_NATIVE_SIZE") {
        if let Some(size) = native_size_for_screen(screen_for_native_size()) {
            notes.push(format!(
                "this screen is not 16:9: the picture is {size} (VICTORY_NATIVE_SIZE), against this build stopping at the start on such screens; set VICTORY_NATIVE_SIZE in Launch options for another size"
            ));
        }
    }
    Ok((native, notes))
}

fn native_set_allowed(pair: &str) -> bool {
    pair.split_once('=').is_some_and(|(name, value)| {
        let name = name.trim();
        script_preset::is_switch_name(name)
            && !matches!(
                name,
                "VICTORY_GAME_DIR" | "VICTORY_CACHE_DIR" | "VICTORY_DATA_DIR"
            )
            && !name.starts_with("VICTORY_MENU_")
            && crate::launch_profile::safe_switch(name, value)
    })
}

fn victory_menu_file() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    let home = std::env::var_os("VICTORY_HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("victory"))
        })?;
    Some(home.join("victory-settings.txt"))
}

fn without_f1_saved(switches: &mut std::collections::BTreeMap<&str, &str>, menu: &str) {
    for (name, _) in f1_menu_switches(menu) {
        switches.remove(name.as_str());
    }
}

#[test]
fn switches_saved_in_f1_are_left_to_the_menu() {
    let mut switches: std::collections::BTreeMap<&str, &str> = [
        ("VICTORY_RELAY", "2"),
        ("VICTORY_AMBIENT_SPECULAR", "1"),
        ("VICTORY_CARD_CPU_HEAP", "1"),
        ("VICTORY_FULLSCREEN", "1"),
    ]
    .into_iter()
    .collect();
    let menu = "# Saved by the F1 menu
VICTORY_RELAY=0
VICTORY_AMBIENT_SPECULAR=
VICTORY_FULLSCREEN=1
not a switch
";
    without_f1_saved(&mut switches, menu);
    assert_eq!(
        switches.into_iter().collect::<Vec<_>>(),
        vec![("VICTORY_CARD_CPU_HEAP", "1")]
    );
}

fn screen_for_native_size() -> Option<(u32, u32)> {
    if cfg!(test) {
        None
    } else {
        crate::platform::primary_screen()
    }
}

fn native_size_for_screen(screen: Option<(u32, u32)>) -> Option<&'static str> {
    let (w, h) = screen?;
    if w == 0 || h == 0 {
        return None;
    }
    let off = (u64::from(w) * 9).abs_diff(u64::from(h) * 16) * 100 > u64::from(h) * 16;
    off.then_some("2560x1440")
}

#[test]
fn a_screen_that_is_not_16_9_gets_the_old_picture_size() {
    for screen in [(2560, 1440), (1920, 1080), (3840, 2160), (1366, 768)] {
        assert_eq!(native_size_for_screen(Some(screen)), None, "{screen:?}");
    }
    for screen in [
        (3440, 1440),
        (5120, 1440),
        (2560, 1600),
        (1920, 1200),
        (1280, 800),
    ] {
        assert_eq!(
            native_size_for_screen(Some(screen)),
            Some("2560x1440"),
            "{screen:?}"
        );
    }
    assert_eq!(native_size_for_screen(None), None);
}

fn native_memory_switches(memory: MemorySaver) -> &'static [(&'static str, &'static str)] {
    match memory {
        MemorySaver::Normal => &[],
        MemorySaver::Light => &[("VICTORY_PIPELINE_WORKERS", "2")],
        MemorySaver::VeryLight => &[
            ("VICTORY_PIPELINE_WORKERS", "2"),
            ("VICTORY_CARD_ROOM_FOR_TARGETS_MB", "768"),
            ("VICTORY_CARD_ROOM_FOR_TARGETS_SETTLE_MS", "8000"),
            ("VICTORY_CARD_WINDOWS_MB", "0"),
        ],
    }
}

#[test]
fn memory_saver_on_native_play_sends_switches_the_build_reads() {
    let root =
        std::env::temp_dir().join(format!("vilauncher-nvidia-memory-{}", std::process::id()));
    let mut launch = test_launch(root.clone());
    let set = |launch: &Launch| -> Vec<String> {
        let command = native_nvidia_command(
            &root.join("victory.exe"),
            &root,
            &test_project(),
            launch,
            &[],
        );
        command
            .get_args()
            .map(|arg| arg.to_string_lossy().into_owned())
            .filter(|arg| arg.starts_with("VICTORY_"))
            .collect()
    };
    launch.graphics.memory = MemorySaver::Normal;
    assert!(!set(&launch)
        .iter()
        .any(|a| a.starts_with("VICTORY_PIPELINE_WORKERS")));
    launch.graphics.memory = MemorySaver::Light;
    let light = set(&launch);
    assert!(light.contains(&"VICTORY_PIPELINE_WORKERS=2".to_string()));
    assert!(!light
        .iter()
        .any(|a| a.starts_with("VICTORY_CARD_ROOM_FOR_TARGETS")));
    launch.graphics.memory = MemorySaver::VeryLight;
    let very = set(&launch);
    assert!(very.contains(&"VICTORY_CARD_ROOM_FOR_TARGETS_MB=768".to_string()));
    assert!(very.contains(&"VICTORY_CARD_WINDOWS_MB=0".to_string()));
    launch.extra = "VICTORY_PIPELINE_WORKERS=4".into();
    let own = set(&launch);
    assert!(own.contains(&"VICTORY_PIPELINE_WORKERS=4".to_string()));
    assert!(!own.contains(&"VICTORY_PIPELINE_WORKERS=2".to_string()));
}

fn starts_native(exe: &Path, l: &Launch) -> bool {
    victory_help(exe, "play")
        .filter(|help| has_native_play(help))
        .is_some_and(|help| native_nvidia_args(l, &help).is_ok())
}

fn commit_fix_reach(p: &Project, l: &Launch) -> diagnose::CommitFix {
    if p.runs_standalone() {
        match standalone_start(p, l) {
            (false, None) => return diagnose::CommitFix::Nothing,
            (false, Some(start_fixes::RunCli::GameDir { console, .. })) => {
                return if console {
                    diagnose::CommitFix::SeriesS
                } else {
                    diagnose::CommitFix::Nothing
                };
            }
            _ => {}
        }
    }
    let Ok(exe) = project_exe(p) else {
        return diagnose::CommitFix::default();
    };
    commit_fix_for(
        &p.repo,
        &exe,
        crate::launch_profile::for_program(&exe).is_some(),
        || starts_native(&exe, l),
    )
}

fn commit_fix_for(
    repo: &str,
    exe: &Path,
    profile: bool,
    native: impl FnOnce() -> bool,
) -> diagnose::CommitFix {
    let stem = exe
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if profile {
        return diagnose::CommitFix::SeriesS;
    }
    match crate::vicemods_bridge::runtime_of(repo, exe) {
        "cnf-larp" => diagnose::CommitFix::SeriesS,
        "darner" => diagnose::CommitFix::Darner,
        "revictory" => diagnose::CommitFix::SeriesS,
        _ if stem == "vesper" => diagnose::CommitFix::SeriesS,
        _ if native() => diagnose::CommitFix::VictoryNvidia,
        _ => diagnose::CommitFix::Run,
    }
}

#[test]
fn the_commit_fix_is_told_per_runtime() {
    use diagnose::CommitFix;
    let reach = |repo: &str, exe: &str, profile: bool, native: bool| {
        commit_fix_for(repo, Path::new(exe), profile, || native)
    };
    assert_eq!(
        reach("JustNowaa/JustCity", "C:/t/darner.exe", false, true),
        CommitFix::Darner
    );
    assert_eq!(
        reach("JustNowaa/JustCity", "C:/t/darner.exe", false, false),
        CommitFix::Darner
    );
    assert_eq!(
        reach("x/VIctory-NVIDIA", "C:/t/victory.exe", false, true),
        CommitFix::VictoryNvidia
    );
    assert_eq!(
        reach("x/VIctory-LITE", "C:/t/victory.exe", false, false),
        CommitFix::Run
    );
    assert_eq!(
        reach("larpcity/larp", "C:/t/larp.exe", true, false),
        CommitFix::SeriesS
    );
    assert_eq!(
        reach("ReTerryDavis/ReVIctory", "C:/t/victory.exe", false, false),
        CommitFix::SeriesS
    );
    assert_eq!(
        reach("monte-alt/vesper", "C:/t/vesper.exe", false, false),
        CommitFix::SeriesS
    );
}

fn run_memory_switches(
    repo: &str,
    exe: &Path,
    memory: MemorySaver,
) -> &'static [(&'static str, &'static str)] {
    if crate::vicemods_bridge::runtime_of(repo, exe) == "darner" {
        native_memory_switches(memory)
    } else {
        &[]
    }
}

#[test]
fn darner_started_with_run_gets_the_pipeline_workers() {
    let darner = Path::new("C:/t/darner.exe");
    assert_eq!(
        run_memory_switches("JustNowaa/JustCity", darner, MemorySaver::Light),
        [("VICTORY_PIPELINE_WORKERS", "2")]
    );
    assert!(run_memory_switches("JustNowaa/JustCity", darner, MemorySaver::Normal).is_empty());
    assert!(run_memory_switches(
        "x/VIctory-LITE",
        Path::new("C:/t/victory.exe"),
        MemorySaver::Light
    )
    .is_empty());
    let root = std::env::temp_dir();
    let mut launch = test_launch(root.clone());
    launch.graphics.memory = MemorySaver::Light;
    launch.extra = "VICTORY_PIPELINE_WORKERS=4".into();
    let mut command = Command::new(darner);
    for (key, value) in run_memory_switches("JustNowaa/JustCity", darner, launch.graphics.memory) {
        command.env(key, value);
    }
    victory_env(&mut command, &test_project(), &launch);
    let workers = command
        .get_envs()
        .find(|(key, _)| *key == "VICTORY_PIPELINE_WORKERS")
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned());
    assert_eq!(workers.as_deref(), Some("4"));
}

fn check_switches(l: &Launch, native: bool) -> String {
    let mut text = l.extra.clone();
    if native {
        for (key, value) in native_memory_switches(l.graphics.memory) {
            text.push_str(&format!("\n{key}={value}"));
        }
    }
    text
}

#[test]
fn advice_the_memory_saver_already_sends_is_not_offered() {
    let mut launch = test_launch(std::env::temp_dir());
    launch.graphics.memory = MemorySaver::Light;
    let manifest = crate::known_problems::shipped().unwrap();
    let hardware = crate::known_problems::Hardware {
        gpus: vec![(Some("nvidia"), "NVIDIA GeForce RTX 4060".into())],
        ram_gb: Some(16.0),
        os_build: None,
        windows: true,
    };
    let offered = |switches: &str| {
        crate::known_problems::advice_for(&manifest, "owner_VIctory-NVIDIA", &hardware, switches)
            .iter()
            .any(|entry| entry.id == "victory-nvidia-commit-pipeline-workers")
    };
    assert!(!offered(&check_switches(&launch, true)));
    assert!(offered(&check_switches(&launch, false)));
    launch.graphics.memory = MemorySaver::Normal;
    assert!(offered(&check_switches(&launch, true)));
    assert!(!starts_native(
        &std::env::temp_dir().join("no-such-victory.exe"),
        &launch
    ));
}

#[test]
fn the_players_value_wins_over_the_memory_saver_also_when_it_is_the_presets() {
    let root =
        std::env::temp_dir().join(format!("vilauncher-nvidia-preset-{}", std::process::id()));
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    std::fs::write(
        root.join("scripts/play-foxhound.ps1"),
        "$settings = @{
VICTORY_PIPELINE_WORKERS = '4'
}",
    )
    .unwrap();
    let mut launch = test_launch(root.clone());
    launch.foxhound_preset = true;
    launch.graphics.memory = MemorySaver::Light;
    launch.extra = "VICTORY_PIPELINE_WORKERS=4".into();
    let command = native_nvidia_command(
        &root.join("victory.exe"),
        &root,
        &test_project(),
        &launch,
        &[],
    );
    let args: Vec<_> = command
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert!(
        !args.iter().any(|a| a == "VICTORY_PIPELINE_WORKERS=2"),
        "{args:?}"
    );
    let _ = std::fs::remove_dir_all(root);
}

fn native_streamline_dir(root: &Path, fetched: &Path) -> Option<PathBuf> {
    let own = root.join("nvidia-sdk/Streamline/bin/x64");
    if own.join("sl.interposer.dll").is_file() {
        return Some(own);
    }
    let base = crate::streamline::needed(false, false);
    crate::streamline::missing(fetched, &base)
        .is_none()
        .then(|| fetched.to_path_buf())
}

#[test]
fn an_auto_dlss_preset_is_sent_as_the_default_model() {
    let root = std::env::temp_dir().join(format!("vilauncher-dlss-preset-{}", std::process::id()));
    let mut launch = test_launch(root.clone());
    launch.extra = "VICTORY_DLSS_PRESET=auto\nVICTORY_AMBIENT=0.6".into();
    let p = test_project();
    let help = "--series-s --res --dlss --set --no-framegen-ready";
    let (args, _) = native_nvidia_args(&launch, help).unwrap();
    let command = native_nvidia_command(&root.join("victory.exe"), &root, &p, &launch, &args);
    let command_args: Vec<_> = command
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    assert!(command_args
        .iter()
        .any(|a| a == "VICTORY_DLSS_PRESET=default"));
    assert!(!command_args.iter().any(|a| a == "VICTORY_DLSS_PRESET=auto"));
    let mut run = Command::new("victory");
    victory_env(&mut run, &p, &launch);
    let preset = run
        .get_envs()
        .find(|(key, _)| *key == "VICTORY_DLSS_PRESET")
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned());
    assert_eq!(preset.as_deref(), Some("default"));
    launch.extra = "VICTORY_DLSS_PRESET=k".into();
    let mut run = Command::new("victory");
    victory_env(&mut run, &p, &launch);
    assert!(run
        .get_envs()
        .any(|(key, value)| key == "VICTORY_DLSS_PRESET" && value.is_some_and(|v| v == "k")));
}

#[test]
fn a_cache_inside_the_game_folder_is_not_given_to_the_build() {
    let inside = project_cache("owner/test");
    let game = inside.parent().unwrap().parent().unwrap().to_path_buf();
    let cache = run_cache("owner/test", &game);
    assert!(!cache.starts_with(&game), "{}", cache.display());
    let elsewhere = PathBuf::from("Z:/nowhere/game");
    assert_eq!(
        run_cache("owner/test", &elsewhere),
        project_cache("owner/test")
    );
}

#[test]
fn native_play_is_given_the_players_nvidia_files_when_the_build_has_none() {
    let root = std::env::temp_dir().join(format!("vilauncher-native-sl-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let build = root.join("build");
    let fetched = root.join("streamline");
    std::fs::create_dir_all(&build).unwrap();
    assert_eq!(native_streamline_dir(&build, &fetched), None);
    std::fs::create_dir_all(&fetched).unwrap();
    for file in crate::streamline::needed(false, false) {
        std::fs::write(fetched.join(file), file).unwrap();
    }
    assert_eq!(
        native_streamline_dir(&build, &fetched),
        None,
        "not checked yet"
    );
    crate::streamline::record_for_tests(&fetched, &crate::streamline::needed(false, false));
    assert_eq!(
        native_streamline_dir(&build, &fetched),
        Some(fetched.clone())
    );
    let own = build.join("nvidia-sdk/Streamline/bin/x64");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("sl.interposer.dll"), b"x").unwrap();
    assert_eq!(native_streamline_dir(&build, &fetched), Some(own));
    let _ = std::fs::remove_dir_all(&root);
}

fn native_nvidia_command(
    exe: &Path,
    root: &Path,
    p: &Project,
    l: &Launch,
    args: &[String],
) -> Command {
    let baseline = if l.foxhound_preset {
        std::fs::read_to_string(root.join("scripts/play-foxhound.ps1"))
            .ok()
            .and_then(|script| script_preset::parse(&script).ok())
            .map(|(switches, _)| switches)
            .unwrap_or_default()
    } else {
        String::new()
    };
    let defaults: std::collections::BTreeMap<_, _> = baseline
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect();
    let mut command = Command::new(exe);
    command
        .current_dir(root)
        .stdin(Stdio::null())
        .arg("play")
        .arg(l.game_dir.join(EXE_NAME));
    let mut switches = std::collections::BTreeMap::new();
    let mut named = std::collections::BTreeSet::new();
    switches.insert("VICTORY_FULLSCREEN", if l.fullscreen { "1" } else { "0" });
    for (key, value) in l.extra.lines().filter_map(|line| line.split_once('=')) {
        let (key, value) = (key.trim(), value.trim());
        if key.starts_with("VICTORY_")
            && crate::launch_profile::safe_switch(key, value)
            && !matches!(
                key,
                "VICTORY_GAME_DIR" | "VICTORY_CACHE_DIR" | "VICTORY_DATA_DIR"
            )
            && !key.starts_with("VICTORY_MENU_")
        {
            named.insert(key);
            let value = if key == "VICTORY_DLSS_PRESET" {
                start_fixes::dlss_preset(value).unwrap_or(value)
            } else {
                value
            };
            if defaults.get(key).copied() == Some(value) {
                switches.remove(key);
            } else {
                switches.insert(key, value);
            }
        }
    }
    for (key, value) in native_memory_switches(l.graphics.memory) {
        if !named.contains(key) {
            switches.insert(key, value);
        }
    }
    if !named.contains("VICTORY_NATIVE_SIZE") {
        if let Some(size) = native_size_for_screen(screen_for_native_size()) {
            switches.insert("VICTORY_NATIVE_SIZE", size);
        }
    }
    let saved = victory_menu_file()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .unwrap_or_default();
    without_f1_saved(&mut switches, &saved);
    let saved_auto = f1_menu_switches(&saved)
        .iter()
        .rev()
        .find(|(name, _)| name == "VICTORY_DLSS_PRESET")
        .is_some_and(|(_, value)| start_fixes::dlss_preset(value).is_some());
    if saved_auto && !named.contains("VICTORY_DLSS_PRESET") {
        switches.insert("VICTORY_DLSS_PRESET", "default");
    }
    command
        .env("VICTORY_GAME_DIR", &l.game_dir)
        .env("VICTORY_DATA_DIR", project_data(&p.repo))
        .env("VICTORY_CACHE_DIR", run_cache(&p.repo, &l.game_dir));
    if std::env::var_os("VICTORY_STREAMLINE_DIR").is_none() {
        if let Some(dir) = native_streamline_dir(root, &crate::streamline::default_dir()) {
            command.env("VICTORY_STREAMLINE_DIR", dir);
        }
    }
    for (key, value) in switches {
        command.arg("--set").arg(format!("{key}={value}"));
    }
    command.args(args);
    command
}

#[test]
fn native_nvidia_play_keeps_f1_defaults_and_passes_profile_overrides() {
    let root = std::env::temp_dir().join(format!("vilauncher-nvidia-play-{}", std::process::id()));
    std::fs::create_dir_all(root.join("scripts")).unwrap();
    let script = root.join("scripts/play-foxhound.ps1");
    std::fs::write(&script, "$settings = @{\nVICTORY_DLSS = 'quality'\n}").unwrap();
    let mut launch = test_launch(root.clone());
    launch.foxhound_preset = true;
    launch.extra = "VICTORY_DLSS=quality\nVICTORY_AMBIENT=0.6".into();
    let help = "--series-s --res --dlss --set --no-framegen-ready";
    assert!(has_native_play(help) && !has_native_play("--series-s --res"));
    let (args, _) = native_nvidia_args(&launch, help).unwrap();
    let command = native_nvidia_command(
        &root.join("victory.exe"),
        &root,
        &test_project(),
        &launch,
        &args,
    );
    let command_args: Vec<_> = command
        .get_args()
        .map(|arg| arg.to_string_lossy())
        .collect();
    assert_eq!(command_args[0], "play");
    assert!(command_args.iter().any(|arg| arg == "--series-s"));
    assert!(command_args.iter().any(|arg| arg == "VICTORY_AMBIENT=0.6"));
    assert!(!command_args
        .iter()
        .any(|arg| arg.starts_with("VICTORY_DLSS=")));
    launch.args = vec!["--strict".into()];
    assert!(native_nvidia_args(&launch, help)
        .unwrap_err()
        .contains("--strict"));
    let refused: [Vec<String>; 8] = [
        vec![
            "--set".into(),
            "VICTORY_STREAMLINE_DIR=\\\\203.0.113.5\\s".into(),
        ],
        vec!["--set=VICTORY_STREAMLINE_DIR=/\\203.0.113.5\\s".into()],
        vec!["--set".into(), "VICTORY_HOME=\\/203.0.113.5/home".into()],
        vec![
            "--set".into(),
            "VICTORY_CONFIG=\\??\\UNC\\203.0.113.5\\s\\v.ini".into(),
        ],
        vec!["--set".into(), "VICTORY_GAME_DIR=D:\\Games".into()],
        vec!["--set".into(), "VICTORY_MENU_OPEN=1".into()],
        vec!["--set".into(), "PATH=C:\\x".into()],
        vec!["--set".into(), "VICTORY_AMBIENT".into()],
    ];
    for args in refused {
        launch.args = args;
        assert!(
            native_nvidia_args(&launch, help).is_err(),
            "{:?}",
            launch.args
        );
    }
    launch.args = vec!["--set".into(), "VICTORY_AMBIENT=0.4".into()];
    assert!(native_nvidia_args(&launch, help).is_ok());
    launch.series_s = false;
    launch.args = vec!["--console".into(), "series-s".into()];
    for output in [
        OutputResolution::P720,
        OutputResolution::P936,
        OutputResolution::Screen,
    ] {
        launch.output = output;
        let (args, notes) = native_nvidia_args(&launch, help).unwrap();
        assert_eq!(args, ["--series-s"]);
        assert_eq!(notes.len(), 1, "{output:?}");
    }
    launch.args = vec!["--console=series-x".into(), "--dlss".into(), "dlaa".into()];
    launch.output = OutputResolution::P1080;
    let (args, notes) = native_nvidia_args(&launch, help).unwrap();
    assert_eq!(args, ["--res", "1080to1440", "--dlss", "dlaa"]);
    assert!(notes.is_empty());
    std::fs::remove_file(script).unwrap();
    std::fs::remove_dir(root.join("scripts")).unwrap();
    std::fs::remove_dir(root).unwrap();
}

fn standalone_program(p: &Project) -> Result<PathBuf, String> {
    if let Some(exe) = p.archive_program() {
        return Ok(runtime_not_front_end(exe));
    }
    let exe = rust_install(&p.repo)
        .and_then(|install| install.executable)
        .ok_or("This Rust workspace has no runnable binary.")?;
    Ok(runtime_not_front_end(target_dir(&p.repo).join(exe)))
}

fn harness_of(j: &Job) -> Option<Arc<crate::harness::Live>> {
    j.harness.clone().filter(|_| j.stage == msg_str!("Playing"))
}

fn benchmark_job(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &Launch,
    request: &crate::virage::Request,
) -> Result<(), String> {
    use crate::virage;
    let say = |line: String| {
        job.lock().unwrap().log.push(line);
        ctx.request_repaint();
    };
    let stopped = || job.lock().unwrap().stopped;
    place_build_outputs(job, p);
    let (exe, _) = crate::platform::program_for(&runnable(project_exe(p)?)?);
    let profile = crate::launch_profile::for_program(&exe).ok_or_else(|| {
        msg_str!("The benchmark runs on Windows, on an installed port of the LARP family.")
            .to_owned()
    })?;
    if !l.game_dir.join(EXE_NAME).is_file() {
        return Err("the game files were not found: choose their folder in Settings".into());
    }
    let root = virage::root();
    stage(job, ctx, msg_str!("Getting the benchmark tool"));
    job.lock().unwrap().stoppable = true;
    let package = virage::install(&root, &|_| !stopped())?;
    agility_before_warm(job, ctx, p, &exe);
    let cache = run_cache(&p.repo, &l.game_dir);
    let data = saves::active_data(&project_data(&p.repo))
        .map_err(|error| format!("Could not prepare saves: {error}"))?;
    let play = profile_play_command(
        profile,
        l,
        &exe,
        &replacement_places(&p.repo, profile),
        &cache,
        &data,
    );
    let mut play = through_arabic(job, ctx, l, &exe, play)?;
    if crate::native_engine::asked(&play) {
        say("The benchmark always measures the port's stable engine.".into());
    }
    crate::native_engine::leave(&mut play);
    let play = match profile.makes_shaders_first(&exe) {
        Some(first) => {
            if let ShadersFirstEnd::Failed(why) =
                shaders_first(job, ctx, l, &exe, first, &cache, &play)?
            {
                return Err(why);
            }
            with_run_flag(play, first.done_flag)
        }
        None => play,
    };
    let settings =
        std::fs::read_to_string(data.join(crate::larp_settings::FILE)).unwrap_or_default();
    let port = virage::Port {
        play: &play,
        prefix: profile.prefix,
        native: profile.id == "mandy",
        game: &l.game_dir.join(EXE_NAME),
        cache: &cache,
        settings: &settings,
        version: build_identity(p),
        repo: &p.repo,
    };
    job.lock().unwrap().stoppable = true;
    let on_step = |at: usize, of: usize, step: virage::Step| {
        let shown = if step.repeat == 0 {
            msg!("Benchmark: run {at} of {of} (warm-up)")
        } else {
            msg!("Benchmark: run {at} of {of}")
        };
        stage(job, ctx, &shown);
    };
    virage::Runner {
        root: &root,
        package: &package,
        port: &port,
        request,
        stopped: &stopped,
        on_step: &on_step,
        say: &say,
    }
    .run()
}

fn harness_run(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
    scenario: &crate::harness::Scenario,
) -> Result<(), String> {
    use crate::harness;
    let fork = p.archive_program().is_some_and(|exe| is_victory_fork(&exe));
    let defaults: &[&str] = if !p.runs_standalone() || fork {
        harness::VICTORY_FAIL_MARKERS
    } else {
        &[]
    };
    let live = Arc::new(harness::Live::new(scenario.clone(), defaults)?);
    for (name, value) in &scenario.env {
        l.extra.push_str(&format!(
            "
{name}={value}"
        ));
    }
    l.args.extend(scenario.args.iter().cloned());
    let data = project_data(&p.repo);
    let crashes = harness::crash_sizes(&data);
    {
        let mut j = job.lock().unwrap();
        j.log.push(format!(
            "Test harness: scenario {} ({} s at most, up for {} s).",
            scenario.name, scenario.timeout_s, scenario.min_alive_s
        ));
        j.harness = Some(live.clone());
    }
    let result = play(job, ctx, p, l, &saves::LaunchSave::Continue);
    let stopped = job.lock().unwrap().stopped;
    let commit = std::fs::read_to_string(built_file(&p.repo))
        .ok()
        .map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty());
    let verdict = live.verdict(
        &p.repo,
        result.err(),
        stopped,
        harness::crash_growth(&data, &crashes),
        commit,
    );
    let outcome = verdict.result;
    let first = verdict.reasons.first().cloned();
    let mut j = job.lock().unwrap();
    j.log.push(format!(
        "Test harness: {} ({} s).",
        outcome.word().to_uppercase(),
        verdict.duration_s
    ));
    for reason in &verdict.reasons {
        j.log.push(format!("  {reason}"));
    }
    j.harness = None;
    j.harness_verdict = Some((verdict, None));
    match outcome {
        harness::Outcome::Pass => Ok(()),
        _ => Err(first.unwrap_or_else(|| "the test harness run did not pass".into())),
    }
}

fn write_harness_verdict(job: &Arc<Mutex<Job>>, p: &Project, private: &[String]) {
    let mut j = job.lock().unwrap();
    let Some((verdict, file)) = j.harness_verdict.as_mut() else {
        return;
    };
    let line = match crate::harness::write(&workspace(), &slug(&p.repo), verdict, private) {
        Ok(path) => {
            let line = format!("Test harness verdict: {}", path.display());
            *file = Some(path);
            line
        }
        Err(error) => format!("Test harness: the verdict could not be written: {error}"),
    };
    j.log.push(line);
}

fn standalone_start(p: &Project, l: &Launch) -> (bool, Option<start_fixes::RunCli>) {
    standalone_start_with(p, &l.program_args)
}

fn controls_saves(p: &Project, program_args: &[String]) -> bool {
    if !p.runs_standalone() {
        return true;
    }
    let (fork, cli) = standalone_start_with(p, program_args);
    fork || matches!(
        cli,
        Some(start_fixes::RunCli::Victory | start_fixes::RunCli::GameDir { .. })
    )
}

fn asks_for_save(p: &Project, program_args: &[String]) -> bool {
    if !p.runs_standalone() {
        return true;
    }
    let (fork, cli) = standalone_start_with(p, program_args);
    fork || cli == Some(start_fixes::RunCli::Victory)
}

fn standalone_start_with(
    p: &Project,
    program_args: &[String],
) -> (bool, Option<start_fixes::RunCli>) {
    let fork = p.archive_program().is_some_and(|exe| is_victory_fork(&exe));
    let cli = if p.runs_standalone() && !fork && program_args.is_empty() {
        standalone_program(p)
            .ok()
            .map(|exe| crate::platform::program_for(&exe).0)
            .filter(|exe| {
                std::fs::read(exe).is_ok_and(|bytes| start_fixes::names_console_titles(&bytes))
            })
            .and_then(|exe| victory_help(&exe, "run"))
            .and_then(|help| start_fixes::run_cli(&help))
    } else {
        None
    };
    (fork, cli)
}

fn runs_without_game(p: &Project, l: &Launch) -> bool {
    p.runs_standalone() && standalone_start(p, l) == (false, None)
}

fn play(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    p: &Project,
    l: &mut Launch,
    choice: &saves::LaunchSave,
) -> Result<(), String> {
    job.lock().unwrap().telemetry =
        Some(crate::telemetry::Observer::new(crate::telemetry::Context {
            slug: slug(&p.repo),
            gpu: l.gpu_vendor,
            switches: l.extra.clone(),
            agility: None,
        }));
    place_build_outputs(job, p);
    let (fork, standalone_cli) = standalone_start(p, l);
    let fork_run = standalone_cli == Some(start_fixes::RunCli::Victory);
    if fork_run {
        job.lock().unwrap().log.push(
            "This build has VIctory's run command: starting it with run and the game.".into(),
        );
    }
    if p.runs_standalone() && !fork && !fork_run {
        let raw = standalone_program(p)?;
        let (exe, dir) = crate::platform::program_for(&runnable(raw)?);
        prefer_main_gpu(job, p, l, &exe);
        let mut command = Command::new(&exe);
        if let Some(dir) = dir {
            command.current_dir(dir);
        }
        command.args(&l.program_args);
        if let Some(start_fixes::RunCli::GameDir { console, repo }) = standalone_cli {
            let root = repo_dir(&p.repo);
            let source = root
                .is_dir()
                .then(|| cargo_workspace(&root).unwrap_or(root));
            command.args(start_fixes::game_dir_args(
                console,
                repo,
                &l.game_dir,
                l.series_s,
                source.as_deref(),
            ));
            let tools = tools::cargo();
            for (key, value) in tools.get_envs() {
                if let Some(value) = value {
                    command.env(key, value);
                }
            }
            let data = project_data(&p.repo);
            let _ = std::fs::create_dir_all(&data);
            command
                .env("VICTORY_DATA_DIR", data)
                .env("VICTORY_CACHE_DIR", run_cache(&p.repo, &l.game_dir));
            job.lock().unwrap().log.push(
                "This build starts the game with run --game-dir: giving it the game folder.".into(),
            );
        }
        apply_controls_preset(job, p, l, &exe, &mut command);
        stage(job, ctx, msg_str!("Checking known problems"));
        run_fixes(job, ctx, p, l, false)?;
        prepare_pad_bridge(job, &exe);
        stage(job, ctx, msg_str!("Playing"));
        job.lock().unwrap().stoppable = true;
        job.lock().unwrap().last_log.clear();
        let _ = std::fs::remove_file(project_state(&p.repo).join("last-run.txt"));
        let (bar, started) = (l.ingame_bar, crate::ingame_bar::now_ms());
        let (quit, hold, ease) = (l.quit_hotkey, l.start_hold, l.play_mode);
        if let Some(line) = crate::online::session::on_launch(&p.repo, &mut command, false) {
            job.lock().unwrap().log.push(line);
        }
        let data = matches!(standalone_cli, Some(start_fixes::RunCli::GameDir { .. }))
            .then(|| project_data(&p.repo));
        let copies = data
            .as_deref()
            .map(|data| save_guard::PlayCopies::start(job, p, data, None));
        follow_the_next(job, p, l, started, copies.as_ref());
        let result = run_with(job, ctx, &mut command, |pid| {
            record_play_spawn(job, p, pid);
            follow_with_bar(job, p, bar, pid, started);
            follow_quit_hotkey(job, quit, pid);
            follow_start_hold(job, p, hold, quit, pid);
            follow_play_mode(job, ease, pid);
            if let Err(error) = build_activity::BuildActivity::record_run(&target_dir(&p.repo)) {
                job.lock()
                    .unwrap()
                    .log
                    .push(format!("Could not record the launch: {error}"));
            }
        });
        let stopped = {
            let mut j = job.lock().unwrap();
            j.stoppable = false;
            j.pid = None;
            j.again = None;
            j.copies = None;
            j.stopped
        };
        if let (Some(data), Some(copies)) = (&data, &copies) {
            copies.end();
            stage(job, ctx, msg_str!("Keeping a copy of your progress"));
            save_guard::after_play(job, p, data, how_it_ended(stopped, &result), None);
        }
        if let (Err(error), false) = (&result, stopped) {
            report_known_problems(job, p, l, error);
        }
        return result;
    }
    let (exe, _) = crate::platform::program_for(&runnable(project_exe(p)?)?);
    ahead::at_play(job, p, l, &exe);
    prefer_main_gpu(job, p, l, &exe);
    let profile = crate::launch_profile::for_program(&exe);
    let version = installed_version(&p.repo);
    if profile.is_some() {
        follow_reshade(job, p);
    }
    if let Some(profile) = profile {
        if version.as_deref().is_some_and(|v| profile.is_broken(v)) {
            return Err(msg!(
                "This version of the build is known to be broken, so Play is stopped. Press Update to install a fixed one."
            ));
        }
        if profile.replacements.is_some() {
            if let Err(error) = ensure_replacements(job, ctx, p, profile, &exe) {
                let others = replacement_places(&p.repo, profile);
                let looked: Vec<String> = others.iter().map(|d| d.display().to_string()).collect();
                job.lock().unwrap().log.push(format!(
                    "{}. Looked beside {}, two folders up, and at {}.",
                    error.reason(),
                    exe.display(),
                    looked.join(", ")
                ));
                return Err(error.explain());
            }
        }
    }
    stage(job, ctx, msg_str!("Checking known problems"));
    run_fixes(job, ctx, p, l, false)?;
    if let Some(problem) = game_program_problem(&l.game_dir) {
        return Err(problem);
    }
    if profile.is_some() {
        let (stop, notes) = larp_game_folder_problem(&l.game_dir);
        job.lock().unwrap().log.extend(notes);
        if let Some(stop) = stop {
            return Err(stop);
        }
    }
    let cache = run_cache(&p.repo, &l.game_dir);
    if cache != project_cache(&p.repo) {
        job.lock().unwrap().log.push(format!(
            "The launcher's folder is inside the game folder, where builds refuse a cache: this run's cache is {}. Choose an install folder outside the game folder (Settings) to keep everything in one place.",
            cache.display()
        ));
    }
    native_play::check(job, p, l, &exe, &cache)?;
    let agility = diagnose::agility_in_use(&exe, &repo_dir(&p.repo));
    if let Some(telemetry) = job.lock().unwrap().telemetry.as_mut() {
        telemetry.agility(agility);
        telemetry.add_shader_prep(0.0);
    }
    if l.warm_first && profile.is_none() {
        if let Err(e) = warm(job, ctx, p, l) {
            if job.lock().unwrap().stopped {
                return Err("stopped".into());
            }
            job.lock().unwrap().log.push(warm_up_failed_line(&e));
        }
    }
    if !native_play::is_wanted(&exe, l) {
        prepare_ahead(job, ctx, p, l, &exe)?;
    }
    prepare_pad_bridge(job, &exe);
    if profile.is_some() {
        l.nvidia_files = nvidia_files(job, ctx, l, &exe)?;
        if job.lock().unwrap().stopped {
            return Err("stopped".into());
        }
        card_files_at_play(job, ctx, l, &exe)?;
        if job.lock().unwrap().stopped {
            return Err("stopped".into());
        }
        guard_settings_before_play(job, p, l);
    }
    stage(job, ctx, msg_str!("Playing"));
    let root = repo_dir(&p.repo);
    let root = if root.is_dir() {
        cargo_workspace(&root).unwrap_or(root)
    } else {
        exe.parent().map_or(root, Path::to_path_buf)
    };
    let native = match victory_help(&exe, "play")
        .filter(|help| profile.is_none() && has_native_play(help))
    {
        None => None,
        Some(help) => match native_nvidia_args(l, &help) {
            Ok((args, notes)) => {
                job.lock().unwrap().log.extend(notes);
                Some(native_nvidia_command(&exe, &root, p, l, &args))
            }
            Err(reason) => {
                job.lock().unwrap().log.push(format!(
                    "Not starting through this build's own play, so the F1 menu's saved choices do not apply this time: {reason}. Remove it from Launch options to use them."
                ));
                None
            }
        },
    };
    let native_start = native.is_some();
    let project_data = project_data(&p.repo);
    let data = save_guard::before_play(job, p, &project_data, choice)?;
    let crash_sizes = crate::harness::crash_sizes(&data);
    if let (Some(_), Some(facts)) = (profile, l.auto.clone()) {
        let measured = crate::auto_tune::read_measured(&crate::auto_tune::measured_path(
            &workspace(),
            &slug(&p.repo),
        ));
        auto_tune_larp(job, l, facts, measured.as_ref());
    }
    let mut c = if let Some(profile) = profile {
        profile_command(
            job,
            profile,
            l,
            &exe,
            &replacement_places(&p.repo, profile),
            &cache,
            &data,
            version.as_deref(),
        )
    } else if let Some(command) = native {
        job.lock()
            .unwrap()
            .log
            .push("Using native NVIDIA Play for saved F1 settings.".into());
        command
    } else {
        let mut command = Command::new(&exe);
        command
            .arg("run")
            .arg(l.game_dir.join(EXE_NAME))
            .arg("--execute");
        let explicit_console = l
            .args
            .iter()
            .take_while(|arg| arg.as_str() != "--")
            .any(|arg| arg == "--console" || arg.starts_with("--console="));
        let fork_series_s = fork && l.output == OutputResolution::Default;
        let series_s = l.series_s || fork_series_s;
        if !explicit_console && (series_s || l.output != OutputResolution::Default) {
            command.args(["--console", if series_s { "series-s" } else { "series-x" }]);
        }
        command.args(&l.args);
        for (key, value) in run_memory_switches(&p.repo, &exe, l.graphics.memory) {
            command.env(key, value);
        }
        victory_env(&mut command, p, l);
        command
    };
    if data != project_data && profile.is_none() {
        c.env("VICTORY_DATA_DIR", &data);
    }
    apply_controls_preset(job, p, l, &exe, &mut c);
    let preload_mark = run_cache(&p.repo, &l.game_dir)
        .join("pipelines")
        .join(PRELOADED_MARK);
    let preloading = profile.is_none() && {
        let set: Vec<String> = c
            .get_envs()
            .map(|(key, _)| key.to_string_lossy().into_owned())
            .collect();
        let darner = crate::vicemods_bridge::runtime_of(&p.repo, &exe) == "darner";
        let switches = preload_switches(
            pipelines_empty(preload_mark.parent().unwrap_or(Path::new("."))),
            darner,
            |key| set.iter().any(|s| s == key),
        );
        for (key, value) in &switches {
            c.env(key, value);
        }
        !switches.is_empty()
    };
    if preloading {
        let mut j = job.lock().unwrap();
        j.in_game_prep = true;
        j.log.push("First run of this build: it makes every shader before the game takes your controls (VICTORY_PRELOAD=1, as Americas Launcher's Preload shaders). This can take a while once; later starts are quick.".to_owned());
    }
    if profile.is_some() {
        c = through_arabic(job, ctx, l, &exe, c)?;
    }
    let native = native_play::prepare(job, ctx, l, &exe, &cache, &mut c)?;
    if let Some((profile, first)) = profile.and_then(|profile| {
        let first = profile.makes_shaders_first(&exe)?;
        Some((profile, first))
    }) {
        if !native {
            if let ShadersFirstEnd::Failed(why) =
                shaders_first(job, ctx, l, &exe, first, &cache, &c)?
            {
                job.lock().unwrap().log.push(format!(
                    "The shaders are not all made ({why}); the game starts and makes the rest while playing."
                ));
            }
        }
        let made = !native || stable_shaders_made(&exe, l, &cache);
        if let Some(flag) = profile.shaders_done_flag(&exe).filter(|_| made) {
            c = with_run_flag(c, flag);
        }
        stage(job, ctx, msg_str!("Playing"));
    } else if native {
        stage(job, ctx, msg_str!("Playing"));
    } else if profile.is_some_and(|profile| profile.first_run(&cache)) {
        fast_shader_prep(job, ctx, l, &exe, &cache, &c, false)?;
        if l.fast_shaders {
            let trimmed = crate::platform::trim_other_programs();
            job.lock().unwrap().log.push(format!(
                "First build: memory handed back from {trimmed} other programs so the port can make more pipelines at once."
            ));
        }
    }
    let larp_build = !native && profile.is_some_and(|profile| profile.id == "larp");
    let build_stamp = larp_build
        .then(|| prepared_stamp(&exe, &l.game_dir))
        .flatten();
    let pending = pipelines_pending(&cache, build_stamp.as_deref());
    if cores_while_building(&mut c, pending && !builds_on_every_core(&exe)) {
        job.lock().unwrap().log.push("This build's pipelines are not made yet: the port may make them on every processor (LARP_CORES=free) instead of the efficiency cores only. Once they are made, later starts keep the faster cores for the game.".to_owned());
    }
    prepare_linux_runner(job, p, l, &exe, &root, &mut c)?;
    let story = match choice {
        saves::LaunchSave::Story(id) => {
            Some((id.as_str(), save_guard::story_in(job, p, &data, id)?))
        }
        _ => None,
    };
    if let Some(line) =
        crate::online::session::on_launch(&p.repo, &mut c, l.vicemods_preset.is_some())
    {
        job.lock().unwrap().log.push(line);
    }
    let fullscreen = l.fullscreen;
    let game_dir = l.game_dir.clone();
    let (bar, started) = (l.ingame_bar, crate::ingame_bar::now_ms());
    let (quit, hold, ease) = (l.quit_hotkey, l.start_hold, l.play_mode);
    job.lock().unwrap().stoppable = true;
    job.lock().unwrap().last_log.clear();
    let _ = std::fs::remove_file(project_state(&p.repo).join("last-run.txt"));
    let spawned = |pid| {
        record_play_spawn(job, p, pid);
        if let Some((_, stories)) = &story {
            crate::stories::note_game(stories, pid);
        }
        if p.local_exe.is_none() {
            if let Err(error) = build_activity::BuildActivity::record_run(&target_dir(&p.repo)) {
                job.lock()
                    .unwrap()
                    .log
                    .push(format!("Could not record the launch: {error}"));
            }
        }
        if fullscreen {
            fullscreen::keep_borderless(pid);
        }
        follow_with_bar(job, p, bar, pid, started);
        follow_quit_hotkey(job, quit, pid);
        follow_start_hold(job, p, hold, quit, pid);
        follow_play_mode(job, ease, pid);
        let job = job.clone();
        native_play::follow(&job, pid, &cache);
        crate::splash::cover_start(&game_dir, pid, fullscreen, move || {
            job.lock().unwrap().pid == Some(pid)
        });
    };
    note_settings_before(job);
    let copies = save_guard::PlayCopies::start(job, p, &data, story.as_ref().map(|(id, _)| *id));
    follow_the_next(job, p, l, started, Some(&copies));
    let result = if let Some(preset) = l.vicemods_preset.as_deref() {
        play_through_vice_mods(job, p, &exe, &c, preset, spawned)
    } else if profile.is_some() {
        run_with(job, ctx, &mut c, spawned)
    } else if native_start {
        let result = run_with(job, ctx, &mut c, spawned);
        let menu = victory_menu_file()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .or_else(f1_menu_text);
        job.lock().unwrap().native_menu = Some(menu.unwrap_or_default());
        result
    } else {
        run_until_f1_restart(job, ctx, &mut c, l, spawned)
    };
    keep_players_changes(job);
    let stopped = {
        let mut j = job.lock().unwrap();
        j.stoppable = false;
        j.pid = None;
        j.again = None;
        j.copies = None;
        j.stopped
    };
    copies.end();
    stage(job, ctx, msg_str!("Keeping a copy of your progress"));
    let native = native_play::plays(job);
    native_play::ends(job, &exe, &cache);
    if profile.is_some() && l.nvidia_files && !stopped && !native {
        note_dlss_outcome(job, p, result.is_ok());
    }
    let outcome = how_it_ended(stopped, &result);
    save_guard::after_play(job, p, &data, outcome, story.as_ref().map(|(id, _)| *id));
    if let Some((_, stories)) = &story {
        save_guard::story_out(job, stories);
    }
    if let Some(stamp) = build_stamp.as_deref() {
        let reading = job.lock().unwrap().hold.reading();
        if reading.ready || reading.making == Some(0) {
            let _ = std::fs::write(cache.join(PIPELINES_MARK), stamp);
        }
    }
    if preloading && result.is_ok() {
        if let Some(dir) = preload_mark.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&preload_mark, "preloaded\n");
    }
    if let (Err(error), false) = (&result, stopped) {
        let crashes = crate::harness::crash_growth(&data, &crash_sizes);
        if !crashes.is_empty() {
            let mut j = job.lock().unwrap();
            j.log.push("The game's crash log gained:".to_owned());
            j.log.extend(crashes);
        }
        if native {
            native_play::tell_the_end(job, &cache, &data);
        } else {
            report_known_problems(job, p, l, error);
        }
    }
    result
}

const CLOSING_AT_MOST: std::time::Duration = std::time::Duration::from_secs(40);

fn play_through_vice_mods(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    exe: &Path,
    c: &Command,
    preset: &str,
    spawned: impl FnOnce(u32),
) -> Result<(), String> {
    use crate::vicemods_bridge as bridge;
    let say = |line: String| job.lock().unwrap().log.push(line);
    if let Some(profile) = bridge::profile_from(c) {
        match bridge::write_profile(exe, &profile) {
            Ok(bridge::Written::At(path)) => {
                let _ = std::fs::create_dir_all(project_state(&p.repo));
                let _ = std::fs::copy(&path, project_state(&p.repo).join(bridge::PROFILE_FILE));
                say(format!("Wrote the launcher profile {}.", path.display()));
            }
            Ok(bridge::Written::Refused(why)) => {
                let _ = std::fs::remove_file(project_state(&p.repo).join(bridge::PROFILE_FILE));
                say(format!(
                    "No launcher profile: the launcher's save or cache folder is {}, which vm6's loader does not accept. Modded play keeps its own saves.",
                    match why {
                        bridge::OwnSaves::OneDrive => "in OneDrive",
                        bridge::OwnSaves::Link => "behind a junction or link",
                    }
                ));
            }
            Err(error) => say(format!("Could not write the launcher profile: {error}")),
        }
    }
    let link = bridge::play_link(&vicemods_build_id(&p.repo), Some(preset))?;
    say(format!(
        "Asking Vice Mods VI to start the build with preset {preset}: {link}"
    ));
    bridge::send(&link).map_err(|error| msg!("Could not reach Vice Mods VI: {error}"))?;
    let started = Instant::now();
    let pid = loop {
        if job.lock().unwrap().stopped {
            return Err("stopped".into());
        }
        if let Some(pid) = crate::platform::pid_of_program(exe) {
            break pid;
        }
        let waited = started.elapsed();
        if waited > std::time::Duration::from_secs(8) && waited.as_millis() % 4000 < 500 {
            let id = vicemods_build_id(&p.repo);
            let known = crate::vicemods_status::read().is_none_or(|s| s.linked(&id).is_some());
            if !known {
                return Err(msg!(
                    "Vice Mods VI hasn't set up {build} yet. Set it up there, then press Play again.",
                    build = p.name.clone()
                ));
            }
        }
        if started.elapsed() > std::time::Duration::from_secs(300) {
            return Err(msg!(
                "Vice Mods VI did not start the game. Open Vice Mods VI to see why, then press Play again."
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    };
    say(format!("Vice Mods VI started the game (process {pid})."));
    spawned(pid);
    let mut now = pid;
    loop {
        wait_to_close(job, now);
        let next = crate::platform::pid_of_program(exe).filter(|next| *next != now);
        let follow = {
            let mut j = job.lock().unwrap();
            let Some(next) = next.filter(|_| !j.stopped) else {
                return Ok(());
            };
            now = next;
            j.pid = Some(next);
            j.log.push(format!(
                "The game started itself again as process {next}. DVR follows the new one."
            ));
            j.again.clone()
        };
        if let Some(follow) = follow {
            follow(now);
        }
    }
}

fn wait_to_close(job: &Arc<Mutex<Job>>, pid: u32) {
    let mut asked: Option<Instant> = None;
    while crate::platform::process_alive(pid) {
        if job.lock().unwrap().stopped
            && asked.get_or_insert_with(Instant::now).elapsed() > CLOSING_AT_MOST
        {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
}

fn keep_modded_saves(job: &Arc<Mutex<Job>>, p: &Project) {
    let Ok(exe) = project_exe(p) else {
        return;
    };
    if p.local_exe.is_some() || crate::vicemods_bridge::runtime_of(&p.repo, &exe) != "cnf-larp" {
        return;
    }
    let Some(data) = exe.parent().map(|dir| dir.join("data")) else {
        return;
    };
    let line = match save_guard::copy_modded(p, &data) {
        Ok(Some(id)) => format!(
            "Copied the modded saves in {} to the save backups ({id}).",
            data.display()
        ),
        Ok(None) => return,
        Err(error) => format!(
            "Could not copy the modded saves in {}: {error}",
            data.display()
        ),
    };
    job.lock().unwrap().log.push(line);
}

fn carry_key_files(job: &Arc<Mutex<Job>>, p: &Project, l: &Launch) {
    if l.found_exe.is_some() {
        return;
    }
    let Ok(exe) = project_exe(p) else {
        return;
    };
    for line in key_files_beside(&exe, &l.keys_elsewhere) {
        job.lock().unwrap().log.push(line);
    }
}

fn key_files_beside(exe: &Path, keys: &crate::elsewhere::Keys) -> Vec<String> {
    use crate::dvr_mod_install::Family;
    let Some(dir) = exe.parent() else {
        return Vec::new();
    };
    let family = Family::of(exe);
    let wanted = [
        (keys.bindings.as_deref(), "bindings.ini", Family::Vodka),
        (keys.controls.as_deref(), "controls.ini", Family::Larp),
    ];
    let mut lines = Vec::new();
    for (from, name, fits) in wanted {
        let Some(from) = from.filter(|from| from.is_file()) else {
            continue;
        };
        let to = dir.join(name);
        if family != Some(fits) || to.exists() || from == to {
            continue;
        }
        lines.push(match std::fs::copy(from, &to) {
            Ok(_) => format!(
                "Your key bindings from {} are now beside this build too: {}.",
                from.display(),
                to.display()
            ),
            Err(error) => format!(
                "Could not copy your key bindings from {}: {error}",
                from.display()
            ),
        });
    }
    lines
}

#[cfg(test)]
#[test]
fn a_new_build_gets_the_players_keys_from_the_other_launcher_once() {
    let root = std::env::temp_dir().join(format!("dvr-key-files-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let vodka = root.join("vodka").join("vodka.exe");
    let larp = root.join("larp").join("bin").join("larp.exe");
    for exe in [&vodka, &larp] {
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(exe, b"MZ").unwrap();
    }
    let bindings = root.join("Game").join("bindings.ini");
    let controls = root.join("Larp").join("controls.ini");
    for (file, text) in [(&bindings, "jump = SPACE\n"), (&controls, "jump = B\n")] {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let keys = crate::elsewhere::Keys {
        bindings: Some(bindings.clone()),
        controls: Some(controls.clone()),
        mods: None,
    };
    assert_eq!(key_files_beside(&vodka, &keys).len(), 1);
    assert_eq!(
        std::fs::read_to_string(vodka.with_file_name("bindings.ini")).unwrap(),
        "jump = SPACE\n"
    );
    assert!(!vodka.with_file_name("controls.ini").exists());
    std::fs::write(vodka.with_file_name("bindings.ini"), "jump = E\n").unwrap();
    assert!(key_files_beside(&vodka, &keys).is_empty());
    assert_eq!(
        std::fs::read_to_string(vodka.with_file_name("bindings.ini")).unwrap(),
        "jump = E\n",
        "keys changed since then are kept"
    );
    assert_eq!(key_files_beside(&larp, &keys).len(), 1);
    assert!(larp.with_file_name("controls.ini").is_file());
    assert!(!larp.with_file_name("bindings.ini").exists());
    let _ = std::fs::remove_dir_all(&root);
}

fn restore_launcher_profile(p: &Project) {
    let kept = project_state(&p.repo).join(crate::vicemods_bridge::PROFILE_FILE);
    if let (true, Ok(exe)) = (kept.is_file(), project_exe(p)) {
        if let Some(dir) = crate::vicemods_bridge::profile_root(&exe) {
            let _ = std::fs::copy(&kept, dir.join(crate::vicemods_bridge::PROFILE_FILE));
        }
    }
}

fn prepare_linux_runner(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
    exe: &Path,
    root: &Path,
    c: &mut Command,
) -> Result<(), String> {
    let Some(runner) = crate::runner::for_program(exe).filter(|runner| runner.is_linux()) else {
        return Ok(());
    };
    let repo = repo_dir(&p.repo);
    let roots: Vec<&Path> = if repo == root {
        vec![root]
    } else {
        vec![root, &repo]
    };
    let (mut vars, preset) = crate::env_preset::for_build(&roots, l.vram_gb);
    let vendors: Vec<Option<&str>> = l.hardware.gpus.iter().map(|(vendor, _)| *vendor).collect();
    vars.extend(
        crate::env_preset::offload(&vendors)
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string())),
    );
    let mut lines = vec![match &preset {
        Some(preset) => format!("Wine settings from the project's {}.", preset.display()),
        None => "The project has no Linux env preset: using the launcher's Wine defaults.".into(),
    }];
    crate::env_preset::fill(c, &vars, |key| std::env::var_os(key).is_some());
    let ours = c
        .get_envs()
        .find(|(key, _)| *key == "WINEDLLOVERRIDES")
        .and_then(|(_, value)| value)
        .map(|value| value.to_string_lossy().into_owned());
    let overrides = ours
        .clone()
        .or_else(|| std::env::var("WINEDLLOVERRIDES").ok())
        .unwrap_or_default();
    if crate::proton::needs_own_d3dcompiler(&overrides) {
        let others = std::env::var_os("HOME")
            .map(|home| crate::proton::other_system32s(Path::new(&home)))
            .unwrap_or_default();
        match crate::proton::place_d3dcompiler(
            exe,
            runner.prefix().as_deref(),
            &l.game_dir,
            &others,
        ) {
            Ok(Some(line)) => lines.push(line),
            Ok(None) => {}
            Err(folder) if ours.is_some() => {
                c.env(
                    "WINEDLLOVERRIDES",
                    crate::proton::allow_wines_d3dcompiler(&overrides),
                );
                lines.push(format!(
                    "Microsoft's d3dcompiler_47.dll was not found on this PC, so Wine's own is used. With it the world can draw black while menus show. To get Microsoft's, run `winetricks -q d3dcompiler_47` (it goes into ~/.wine, where the launcher finds it), or put your own copy in {}, then press Play again.",
                    folder.display()
                ));
            }
            Err(folder) => {
                job.lock().unwrap().log.extend(lines);
                let folder = folder.display();
                return Err(msg!(
                    "This build needs Microsoft's d3dcompiler_47.dll to run through Proton, and it was not found. Put your own copy of d3dcompiler_47.dll in {folder}, then press Play again."
                ));
            }
        }
    }
    let started = project_state(&p.repo).join("runner-started");
    if !started.exists() {
        lines.push(FIRST_RUNNER_START.to_owned());
        let _ = std::fs::create_dir_all(project_state(&p.repo))
            .and_then(|_| std::fs::write(&started, b""));
    }
    job.lock().unwrap().log.extend(lines);
    Ok(())
}

const FIRST_RUNNER_START: &str = msg_str!("First start through Proton: the shaders are translated while the game loads, so this launch can take several minutes. Later launches reuse them.");

fn follow_with_bar(job: &Arc<Mutex<Job>>, p: &Project, on: bool, pid: u32, started: u64) {
    if !on {
        return;
    }
    let built = std::fs::read_to_string(built_file(&p.repo)).ok();
    let build = crate::ingame_bar::build_label(built.as_deref());
    let job = job.clone();
    crate::ingame_bar::follow(pid, p.name.clone(), build, started, move || {
        job.lock().unwrap().pid == Some(pid)
    });
}

fn follow_play_mode(job: &Arc<Mutex<Job>>, on: bool, pid: u32) {
    if !on {
        return;
    }
    let (alive, log) = (job.clone(), job.clone());
    crate::platform::play_mode(
        pid,
        move || {
            let j = alive.lock().unwrap();
            j.pid == Some(pid) && !j.stopped
        },
        move |line| log.lock().unwrap().log.push(line),
    );
}

fn follow_start_hold(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    on: bool,
    quit: crate::quit_hotkey::Setting,
    pid: u32,
) {
    if !on {
        return;
    }
    let (read, log) = (job.clone(), job.clone());
    crate::start_hold::follow(
        pid,
        p.name.clone(),
        quit,
        move || {
            let j = read.lock().unwrap();
            (j.pid == Some(pid) && !j.stopped).then(|| j.hold.reading())
        },
        move |line| log.lock().unwrap().log.push(line),
    );
}

fn how_it_ended(stopped: bool, result: &Result<(), String>) -> &'static str {
    match (stopped, result) {
        (true, _) => "stopped",
        (_, Ok(())) => "closed",
        (_, Err(_)) => "crashed",
    }
}

fn follow_the_next(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
    started: u64,
    copies: Option<&Arc<save_guard::PlayCopies>>,
) {
    let (fullscreen, bar, quit, ease) = (l.fullscreen, l.ingame_bar, l.quit_hotkey, l.play_mode);
    let mut j = job.lock().unwrap();
    j.copies = copies.cloned();
    let (job, p) = (job.clone(), p.clone());
    j.again = Some(Arc::new(move |pid| {
        if fullscreen {
            fullscreen::keep_borderless(pid);
        }
        follow_with_bar(&job, &p, bar, pid, started);
        follow_quit_hotkey(&job, quit, pid);
        follow_play_mode(&job, ease, pid);
    }));
}

fn follow_quit_hotkey(job: &Arc<Mutex<Job>>, keys: crate::quit_hotkey::Setting, pid: u32) {
    crate::quit_hotkey::set_current(keys);
    let (running, log, stop) = (job.clone(), job.clone(), job.clone());
    crate::quit_hotkey::follow(
        pid,
        move || {
            let j = running.lock().unwrap();
            j.pid == Some(pid) && !j.stopped
        },
        move |line| log.lock().unwrap().log.push(line),
        move |combo| {
            stop.lock()
                .unwrap()
                .log
                .push(format!("Closed with the quit hotkey ({combo})."));
            crate::ingame_bar::mark_stopping();
            actions::stop_play(&stop);
        },
    );
}

fn prepare_pad_bridge(job: &Arc<Mutex<Job>>, exe: &Path) {
    if let Some(line) = crate::pad_bridge::prepare(exe, &workspace(), &move_files::bases()) {
        job.lock().unwrap().log.push(line);
    }
}

fn report_known_problems(job: &Arc<Mutex<Job>>, p: &Project, l: &Launch, ended: &str) {
    let mut j = job.lock().unwrap();
    let mut lines = known_problem_lines(&j);
    lines.push(ended.to_string());
    let data = project_state(&p.repo);
    let kept = std::fs::create_dir_all(&data)
        .and_then(|_| std::fs::write(data.join("last-run.txt"), lines.join("\n")));
    if let Err(error) = kept {
        j.log
            .push(format!("Could not keep the last output: {error}"));
    }
    let context = diagnose::LogContext {
        script_switches: l.script_switches,
        agility_in_place: project_exe(p)
            .is_ok_and(|exe| diagnose::agility_ready(&exe, &repo_dir(&p.repo))),
        commit_fix: commit_fix_reach(p, l),
        larp: project_exe(p).is_ok_and(|exe| crate::launch_profile::for_program(&exe).is_some()),
        nvidia: l
            .hardware
            .gpus
            .iter()
            .any(|(vendor, _)| *vendor == Some("nvidia")),
    };
    for finding in diagnose::from_log_in(&lines, context) {
        say_own(&mut j, found_in_output_line(&finding));
    }
}

fn say_own(j: &mut Job, line: String) {
    j.own_lines.insert(line.clone());
    j.log.push(line);
}

fn found_in_output_line(finding: &diagnose::Finding) -> String {
    let action = match (finding.fix, finding.heavy) {
        (Some(_), false) => " It is repaired automatically before the next Play.",
        (Some(_), true) => " Fix and verify does this; Play does not.",
        (None, _) => "",
    };
    format!(
        "Found in the game's output: {} {}{action}",
        finding.title, finding.detail
    )
}

#[test]
fn only_a_quick_fix_is_repaired_before_the_next_play() {
    let lines = [
        r#"ERROR: "<private>\target\larpcity_larp\release\larp.exe" ended with exit code: 0x887a0005"#,
        "failed to read the cache: the file is corrupt",
    ];
    let context = diagnose::LogContext {
        commit_fix: diagnose::CommitFix::SeriesS,
        larp: true,
        ..diagnose::LogContext::default()
    };
    let said: Vec<String> = diagnose::from_log_in(&lines, context)
        .iter()
        .map(found_in_output_line)
        .collect();
    let cache = said
        .iter()
        .find(|line| line.contains("cache could not be read"))
        .expect("the cache finding");
    assert!(!cache.contains("repaired automatically"), "{cache}");
    assert!(cache.contains("Fix and verify"), "{cache}");
    let device = said
        .iter()
        .find(|line| line.contains("stopped responding"))
        .expect("the device");
    assert!(device.contains("repaired automatically"), "{device}");
    assert!(!device.contains("lowers the render scale"), "{device}");
    let bare = diagnose::LogContext {
        commit_fix: diagnose::CommitFix::Nothing,
        ..diagnose::LogContext::default()
    };
    let device = diagnose::from_log_in(&lines, bare)
        .iter()
        .map(found_in_output_line)
        .find(|line| line.contains("stopped responding"))
        .unwrap();
    assert!(!device.contains("repaired automatically"), "{device}");
}

fn known_problem_lines(j: &Job) -> Vec<String> {
    let game: Vec<&String> = j
        .log
        .iter()
        .filter(|line| !j.own_lines.contains(*line))
        .collect();
    let tail: Vec<String> = game[game.len().saturating_sub(400)..]
        .iter()
        .map(|line| (*line).clone())
        .collect();
    let mut lines: Vec<String> = j
        .telemetry
        .as_ref()
        .map(|telemetry| {
            telemetry
                .kept()
                .iter()
                .filter(|line| !tail.contains(line))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    lines.extend(tail);
    lines
}

#[cfg(test)]
#[test]
fn dvr_own_words_are_not_read_as_the_games_output() {
    let mut job = Job::default();
    say_own(
        &mut job,
        "DVR just made x.exe. Without it the game can lose the graphics device right after the loading screen (0x887A0005).".into(),
    );
    say_own(
        &mut job,
        "Warning: The game's program could not be loaded (malformed image).".into(),
    );
    job.log
        .push("Error: preparing D:\\game\\xboxbvhbuilder.dll".into());
    let lines = known_problem_lines(&job);
    assert_eq!(lines, ["Error: preparing D:\\game\\xboxbvhbuilder.dll"]);
    assert!(diagnose::from_log(&lines)
        .iter()
        .all(|f| !f.title.contains("graphics driver stopped responding")));
}

#[cfg(test)]
#[test]
fn the_whole_sessions_known_problems_decide_the_advice() {
    let early = "WARN victory_gpu::memguard: allocation found 112 MB left to commit (RAM and page file) size=268435456".to_string();
    let mut job = Job {
        telemetry: Some(crate::telemetry::Observer::new(
            crate::telemetry::Context::default(),
        )),
        ..Default::default()
    };
    let mut log = vec![early.clone()];
    log.extend((0..500).map(|n| format!("INFO title: streaming {n}")));
    log.push(r#"WARN victory_gpu::pipeline::refused: host pipeline failed (logged once per key) key="37e19ccb4f889f63" stage="compute" hr=0x8007000e lacks="" reason="compute 0x8007000e""#.into());
    log.push("ERROR victory_gpu::device: DXGI_ERROR_DEVICE_REMOVED 0x887A0005".into());
    for line in &log {
        job.telemetry.as_mut().unwrap().observe(line);
    }
    job.log = log;
    let lines = known_problem_lines(&job);
    assert_eq!(lines.len(), 401, "the kept early line, then the last 400");
    assert_eq!(lines[0], early);
    let found = diagnose::from_log(&lines);
    assert!(found
        .iter()
        .any(|f| f.fix == Some(diagnose::FIX_COMMIT_MEMORY)));
    assert!(!found
        .iter()
        .any(|f| f.fix == Some(diagnose::FIX_GRAPHICS_MEMORY)));
    assert!(diagnose::from_log(&lines[1..])
        .iter()
        .any(|f| f.fix == Some(diagnose::FIX_GRAPHICS_MEMORY)));
}

fn run(job: &Arc<Mutex<Job>>, ctx: &Ctx, c: &mut Command) -> Result<(), String> {
    run_with(job, ctx, c, |_| {})
}

fn build_locked(
    job: &Arc<Mutex<Job>>,
    has_lockfile: bool,
    mut build: impl FnMut(bool) -> Result<(), String>,
) -> Result<(), String> {
    let total = |j: &Job| j.omitted_log_lines + j.log.len();
    let before = total(&job.lock().unwrap());
    let result = build(has_lockfile);
    if result.is_err() && has_lockfile {
        let stale = {
            let j = job.lock().unwrap();
            let added = total(&j).saturating_sub(before).min(j.log.len());
            stale_lockfile(&j.log[j.log.len() - added..])
        };
        if stale {
            job.lock().unwrap().log.push(
                "The project's Cargo.lock is out of date with its Cargo.toml (its maker did not update it), so the build runs again without --locked.".to_owned(),
            );
            return build(false);
        }
    }
    result
}

fn stale_lockfile(lines: &[String]) -> bool {
    lines
        .iter()
        .any(|line| line.contains("because --locked was passed to prevent this"))
}

fn run_logged(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    c: &mut Command,
) -> (Result<(), String>, Vec<String>) {
    let total = |j: &Job| j.omitted_log_lines + j.log.len();
    let before = total(&job.lock().unwrap());
    let result = run(job, ctx, c);
    let j = job.lock().unwrap();
    let added = total(&j).saturating_sub(before).min(j.log.len());
    let lines = j.log[j.log.len() - added..].to_vec();
    (result, lines)
}

const DOWNLOAD_RETRY_WAITS: [u64; 2] = [3, 10];

fn run_download(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    make: impl Fn() -> Command,
    before_retry: impl Fn(),
) -> Result<(), String> {
    run_download_with(job, ctx, make, before_retry, &DOWNLOAD_RETRY_WAITS)
}

fn run_download_with(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    make: impl Fn() -> Command,
    before_retry: impl Fn(),
    waits: &[u64],
) -> Result<(), String> {
    let mut tries = 0;
    loop {
        tries += 1;
        let (result, lines) = run_logged(job, ctx, &mut make());
        let error = match result {
            Ok(()) => return Ok(()),
            Err(_) if tools::repository_gone(&lines).is_some() => {
                return Err(repository_gone_error(job, &lines))
            }
            Err(_) if tools::certificate_problem(&lines) => {
                if tools::use_system_certificates() {
                    job.lock().unwrap().log.push(
                        "Git could not check the server's certificate with its own certificate list; trying again with the system's certificate store.".to_owned(),
                    );
                    ctx.request_repaint();
                    before_retry();
                    tries -= 1;
                    continue;
                }
                return Err(msg_str!("The download failed because the connection's security certificate could not be checked. This usually means an antivirus, a firewall or a proxy (at work or school) checks secure connections. Turn off its HTTPS or SSL scanning for a moment, or use another network, then try again.").to_owned());
            }
            Err(error) if tools::transient_network_error(&lines) => error,
            Err(error) => return Err(error),
        };
        let Some(wait) = waits.get(tries - 1).copied() else {
            return Err(msg!(
                "The download failed {tries} times because the server or the network did not answer ({error}). Check the internet connection, or try again in a few minutes: the site may be busy."
            ));
        };
        job.lock().unwrap().log.push(format!(
            "The download failed on a network error; trying again in {wait} s (try {} of {}).",
            tries + 1,
            waits.len() + 1
        ));
        ctx.request_repaint();
        before_retry();
        std::thread::sleep(std::time::Duration::from_secs(wait));
    }
}

fn repository_gone_error(job: &Arc<Mutex<Job>>, lines: &[String]) -> String {
    match tools::repository_gone(lines) {
        Some(tools::RepoGone::TakenDown) => {
            let mut j = job.lock().unwrap();
            j.taken_down = j.repo.clone();
            release::TAKEN_DOWN.into()
        }
        _ => msg!(
            "This project's repository is no longer available: the host says it was removed, made private or blocked, so it cannot be downloaded."
        ),
    }
}

fn run_with(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    c: &mut Command,
    spawned: impl FnOnce(u32),
) -> Result<(), String> {
    run_with_output(job, ctx, c, spawned, Some)
}

fn archive_hash_file(repo: &str) -> PathBuf {
    target_dir(repo).join("archive-sha256.txt")
}

fn build_identity(p: &Project) -> Option<String> {
    let built = std::fs::read_to_string(built_file(&p.repo)).ok();
    let archive = std::fs::read_to_string(archive_hash_file(&p.repo)).ok();
    crate::session_record::build_id(built.as_deref(), archive.as_deref())
}

pub(crate) fn recorded_preset(presets: &[LaunchPreset], name: &str) -> String {
    let from_repo = presets
        .iter()
        .any(|saved| saved.name == name && saved.repo_script.is_some());
    if from_repo {
        name.to_owned()
    } else {
        "custom".to_owned()
    }
}

fn memory_saver_name(memory: MemorySaver) -> &'static str {
    match memory {
        MemorySaver::Normal => "normal",
        MemorySaver::Light => "light",
        MemorySaver::VeryLight => "very-light",
    }
}

fn record_pc(system: Option<&crate::system::SystemInfo>) -> crate::session_record::SessionRecord {
    use crate::system::Vendor;
    let gpu = system.and_then(|s| crate::system::main_gpu(&s.gpus));
    crate::session_record::SessionRecord {
        os: std::env::consts::OS.to_owned(),
        osb: system.and_then(|s| s.os_version.clone()),
        gpu: gpu.map(|g| g.name.clone()),
        gvend: crate::bench::vendor_word(gpu.map_or(Vendor::Other, |g| g.vendor)).to_owned(),
        drv: system.zip(gpu).and_then(|(s, g)| s.driver_of(&g.name)),
        vram: gpu.and_then(|g| g.vram_gb).map(|gb| gb.round() as u32),
        ram: system.and_then(|s| s.ram_gb).map(|gb| gb.round() as u32),
        cpu: system.and_then(|s| s.cpu.clone()),
        ..Default::default()
    }
}

fn finish_session(
    job: &Arc<Mutex<Job>>,
    p: &Project,
    l: &Launch,
    system: Option<&crate::system::SystemInfo>,
    preset: Option<&str>,
) {
    let mut j = job.lock().unwrap();
    let Some(session) = j.session.take() else {
        return;
    };
    let cfg = crate::session_record::launch_cfg(&crate::session_record::LaunchFacts {
        envs: &j.launch_env,
        args: &j.launch_args,
        native_menu: j.native_menu.as_deref(),
        metalfx: l.metalfx.is_some(),
        preset,
        memory_saver: Some(memory_saver_name(l.graphics.memory)),
    });
    let run = j
        .through_runner
        .then(crate::runner::current)
        .flatten()
        .map(|runner| runner.kind_word().to_owned());
    let (tel, diag) = j
        .telemetry
        .take()
        .map(|telemetry| telemetry.finish())
        .unzip();
    let finish = crate::play_stats::Finish {
        stopped_by_player: j.stopped,
        through_runner: j.through_runner,
        record: crate::session_record::SessionRecord {
            b: build_identity(p),
            run,
            cfg,
            tel,
            diag,
            ..record_pc(system)
        },
    };
    drop(j);
    let record = session.finish(finish);
    if let Some(private) = l.share_reports.clone() {
        if let Some((session, pc)) = crate::bench::from_record(&record) {
            let key = crate::bench::project_key(&p.repo, !p.custom);
            let payload = crate::bench::payload(&session, &pc, &key, false, &private);
            let valid = serde_json::to_string(&payload)
                .ok()
                .is_some_and(|text| crate::bench::validate_text(&text).is_ok());
            if valid && record.len >= 60 {
                let job = job.clone();
                std::thread::spawn(move || {
                    let line = match crate::bench::send_to_team(&payload, "") {
                        Ok(()) => "This session's performance was sent to the DVR team.".to_owned(),
                        Err(error) => format!("Could not send this session's performance: {error}"),
                    };
                    job.lock().unwrap().log.push(line);
                });
            }
        }
    }
    if let (Some(tel), Some(diag)) = (&record.tel, &record.diag) {
        job.lock()
            .unwrap()
            .log
            .push(crate::telemetry::Observer::summary(tel, diag));
    }
}

fn mods_before_play(
    job: &Arc<Mutex<Job>>,
    port: Option<&crate::dvr_mod_install::Port>,
    without: bool,
) -> Result<(), String> {
    let Some(port) = port else {
        return Ok(());
    };
    if !without {
        if let Err(error) = crate::safe_play::resume(port) {
            job.lock()
                .unwrap()
                .log
                .push(format!("Could not turn the mods back on: {error}"));
        }
        return Ok(());
    }
    let stopped = crate::safe_play::pause(port).map_err(|error| {
        msg!("The mods could not be turned off for this session, so the game was not started: {error}")
    })?;
    job.lock().unwrap().log.push(format!(
        "Playing without mods this once: {stopped} mod files are set aside until the game closes."
    ));
    Ok(())
}

fn mods_after_play(job: &Arc<Mutex<Job>>, port: Option<&crate::dvr_mod_install::Port>) {
    let line = match port.map(crate::safe_play::resume) {
        None | Some(Ok(0)) => return,
        Some(Ok(back)) => format!("The mods are back: {back} files."),
        Some(Err(error)) => format!(
            "Could not turn the mods back on: {error}. They come back before the next start."
        ),
    };
    job.lock().unwrap().log.push(line);
}

fn record_play_spawn(job: &Arc<Mutex<Job>>, p: &Project, pid: u32) {
    let mut job = job.lock().unwrap();
    job.pid = Some(pid);
    if job.stopped {
        job.closing_since = Some(Instant::now());
        crate::platform::stop_program(pid);
    }
    perf_hooks::spawned(&mut job, p);
    if let Some(session) = job.session.as_mut() {
        session.restarted();
    } else {
        job.session = job
            .play_stats
            .take()
            .map(|history| history.start(project_key(&p.repo)));
        if native_play::holds_the_clock(&mut job) {
            return;
        }
        let since = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        job.playing_since = Some(since);
        crate::discord::playing((!p.custom).then_some(p.name.as_str()), since);
    }
}

const LAST_LINES: std::time::Duration = std::time::Duration::from_secs(3);

fn run_with_output(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    c: &mut Command,
    spawned: impl FnOnce(u32),
    filter: impl Fn(String) -> Option<String> + Send + Sync + 'static,
) -> Result<(), String> {
    if let Some(runner) = crate::runner::adapt(c) {
        let mut j = job.lock().unwrap();
        j.through_runner = true;
        j.log.push(format!(
            "Starting the Windows program through {}.",
            runner.describe()
        ));
    }
    let dev_run = {
        let j = job.lock().unwrap();
        j.dev_run.then(|| (j.repo.clone(), j.through_runner))
    };
    if let Some((Some(repo), through_runner)) = dev_run {
        let private = crate::report::private_text(&workspace(), Vec::new());
        let files = crate::dev_run::begin(&workspace(), &slug(&repo), c, through_runner, &private);
        let mut j = job.lock().unwrap();
        match files {
            Ok(files) => {
                j.log.push(format!(
                    "Developer run: the output goes to {} as it comes; the command is saved as {} (and {}).",
                    files.log.display(),
                    files.script.display(),
                    files.record.display()
                ));
                if let Some(harness) = harness_of(&j) {
                    harness.files(&files.log, &files.script);
                }
                j.dev_live = Some(files.live);
            }
            Err(error) => j.log.push(format!(
                "Developer run: its files could not be written: {error}"
            )),
        }
    }
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    hide_window(c);
    let is_git = Path::new(c.get_program())
        .file_stem()
        .is_some_and(|stem| stem.eq_ignore_ascii_case("git"));
    if is_git {
        crate::platform::own_process_group(c);
    } else {
        crate::start_warm::shut();
    }
    let mut started = c.spawn();
    let (playing, game) = {
        let j = job.lock().unwrap();
        (j.session.is_some(), j.stoppable && !j.through_runner)
    };
    if playing
        && started
            .as_ref()
            .is_err_and(crate::platform::needs_elevation)
    {
        c.env("__COMPAT_LAYER", "RunAsInvoker");
        started = c.spawn();
        if started.is_ok() {
            job.lock().unwrap().log.push("The program is set to run as administrator. DVR started it without that, because Windows drops the save folder and every setting DVR gives it on an administrator start.".into());
        } else {
            c.env_remove("__COMPAT_LAYER");
        }
    }
    let mut child = match started {
        Ok(child) => child,
        Err(error) if crate::platform::needs_elevation(&error) => {
            return run_elevated(job, c, spawned);
        }
        Err(e) => {
            return Err(crate::elevation::blocked_start(
                &e,
                &shown_name(Path::new(c.get_program())),
            )
            .unwrap_or_else(|| format!("could not start {:?}: {e}", c.get_program())))
        }
    };
    let family = game.then(|| crate::platform::Playing::of(&child));
    let _git_run = is_git.then(|| {
        let repo = job.lock().unwrap().repo.clone();
        crate::git_locks::started(c.get_current_dir(), repo.as_deref(), child.id())
    });
    spawned(child.id());
    let harness = harness_of(&job.lock().unwrap());
    let harness_watch = harness.clone().map(|live| {
        use std::sync::atomic::{AtomicBool, Ordering};
        live.spawned();
        let done = Arc::new(AtomicBool::new(false));
        let (pid, job) = (child.id(), job.clone());
        let thread = {
            let done = done.clone();
            std::thread::spawn(move || {
                while !done.load(Ordering::Relaxed) {
                    if let Some(stop) = live.should_stop() {
                        job.lock().unwrap().log.push(format!(
                            "Test harness: stopping the program ({}).",
                            match stop {
                                crate::harness::Stop::Timeout => "its time is up",
                                crate::harness::Stop::PassMarker => "a pass marker was seen",
                                crate::harness::Stop::FailMarker => "a fail marker was seen",
                            }
                        ));
                        crate::platform::stop_program(pid);
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
            })
        };
        (done, thread)
    });
    {
        let mut guard = job.lock().unwrap();
        let j = &mut *guard;
        if j.session.is_some() {
            if let Some(telemetry) = j.telemetry.as_mut() {
                let set = c.get_envs().filter(|(_, value)| value.is_some());
                telemetry.spawned(crate::telemetry::switch_count(set.map(|(name, _)| name)));
            }
            j.launch_env = c
                .get_envs()
                .filter_map(|(k, v)| {
                    Some((
                        k.to_string_lossy().into_owned(),
                        v?.to_string_lossy().into_owned(),
                    ))
                })
                .collect();
            j.launch_args = c
                .get_args()
                .map(|a| a.to_string_lossy().into_owned())
                .collect();
        }
    }
    let (out, err) = (child.stdout.take(), child.stderr.take());
    let filter = Arc::new(filter);
    let live = job.lock().unwrap().dev_live.clone();
    let pipe = |r: Box<dyn std::io::Read + Send>, filter_stdout: bool| {
        let (job, ctx) = (job.clone(), ctx.clone());
        let filter = filter.clone();
        let live = live.clone();
        let harness = harness.clone();
        std::thread::spawn(move || {
            for segment in crate::progress::Segments::new(r) {
                if segment.redraw {
                    if job.lock().unwrap().progress.observe(&segment.text) {
                        ctx.request_repaint();
                    }
                    continue;
                }
                let line = segment.text;
                if crate::progress::for_the_bar_only(&line) {
                    if job.lock().unwrap().progress.observe(&line) {
                        ctx.request_repaint();
                    }
                    continue;
                }
                if let Some(live) = &live {
                    crate::dev_run::append(live, &line);
                }
                if let Some(harness) = &harness {
                    harness.line(&line);
                }
                let Some(line) = (if filter_stdout {
                    filter(line)
                } else {
                    Some(line)
                }) else {
                    continue;
                };
                let mut guard = job.lock().unwrap();
                let j = &mut *guard;
                if let Some(session) = &j.session {
                    session.observe(&line);
                    if let Some(telemetry) = j.telemetry.as_mut() {
                        telemetry.observe(&line);
                    }
                    if let Some(perf) = j.perf.as_mut() {
                        perf.observe(&line);
                    }
                }
                let mut collapse = None;
                if !segment.again {
                    j.progress.observe(&line);
                    let was = j.live.collapse.is_some();
                    j.live.observe(&line);
                    if j.live.collapse.is_some() != was {
                        let steps = j.collapse_steps;
                        if let Some(fell) = j.live.collapse.as_mut() {
                            fell.steps = steps;
                        }
                        collapse = Some(j.live.collapse);
                    }
                    j.hold.observe(&line);
                }
                native_play::heard(j, &line);
                j.log.push(line);
                if collapse.is_some() {
                    j.log.push(j.live.note());
                }
                crate::log_keep::trim(&mut j.log, &mut j.log_head, &mut j.omitted_log_lines);
                drop(guard);
                if let Some(change) = collapse {
                    crate::ingame_bar::set_collapse(
                        change.is_some(),
                        change.is_some_and(|fell| fell.steps),
                    );
                }
                ctx.request_repaint();
            }
        })
    };
    let a = out.map(|o| pipe(Box::new(o), true));
    let b = err.map(|e| pipe(Box::new(e), false));
    let sampler = {
        let j = job.lock().unwrap();
        ((j.session.is_some() || harness.is_some()) && !j.through_runner).then(|| {
            use std::sync::atomic::{AtomicBool, Ordering};
            let done = Arc::new(AtomicBool::new(false));
            let pid = child.id();
            let thread = {
                let done = done.clone();
                std::thread::spawn(move || {
                    let mut probe = crate::platform::ProcessProbe::new(pid);
                    while !done.load(Ordering::Relaxed) {
                        probe.sample();
                        for _ in 0..20 {
                            if done.load(Ordering::Relaxed) {
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(100));
                        }
                    }
                    probe.sample();
                    probe.peak()
                })
            };
            (done, thread)
        })
    };
    let status = match &family {
        Some(family) => wait_for_game(job, ctx, family, &mut child),
        None => child.wait(),
    }
    .map_err(|e| e.to_string());
    let peak = sampler
        .and_then(|(done, thread)| {
            done.store(true, std::sync::atomic::Ordering::Relaxed);
            thread.join().ok()
        })
        .unwrap_or_default();
    {
        let mut j = job.lock().unwrap();
        let by_launcher = std::mem::take(&mut j.ended_by_launcher);
        if let Some(session) = j.session.as_mut() {
            session.process_ended(status.as_ref().ok().copied(), by_launcher, peak);
        }
    }
    if let Some((done, thread)) = harness_watch {
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = thread.join();
    }
    if let (Some(harness), Ok(status)) = (&harness, &status) {
        harness.ended(crate::harness::Exit::of(status), peak);
    }
    let readers: Vec<_> = [a, b].into_iter().flatten().collect();
    match &family {
        Some(family) if cfg!(windows) => last_lines(job, family, readers),
        _ => readers.into_iter().for_each(|reader| {
            let _ = reader.join();
        }),
    }
    let mut j = job.lock().unwrap();
    if let Some(session) = &j.session {
        let summary = session.summary();
        j.log.push(summary);
    }
    let waits = perf_hooks::shader_waits(&j);
    if waits > 0 {
        j.log.push(format!(
            "Shaders made while playing: {waits} frames waited 20 ms or more for a shader the game needed for the first time."
        ));
    }
    if let (Some(repo), Some(measured)) = (j.repo.clone(), j.live.measured()) {
        let said = keep_measured(
            &crate::auto_tune::measured_path(&workspace(), &slug(&repo)),
            measured,
        );
        j.log.push(said);
    }
    drop(j);
    let status = status?;
    if status.success() {
        return Ok(());
    }
    let mut j = job.lock().unwrap();
    let recent: Vec<String> = j.log.iter().rev().take(400).cloned().collect();
    if let Some(hint) = windows_only_hint(&recent, cfg!(windows)) {
        j.log.push(hint.to_string());
    }
    drop(j);
    Err(format!("{:?} ended with {status}", c.get_program()))
}

fn wait_for_game(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    family: &crate::platform::Playing,
    child: &mut std::process::Child,
) -> std::io::Result<std::process::ExitStatus> {
    let mut status = family.wait(child)?;
    while let Some(next) = family.heir().filter(|_| !native_play::plays(job)) {
        let follow = {
            let mut j = job.lock().unwrap();
            j.pid = Some(next);
            j.log.push(format!(
                "The game started itself again as process {next}. DVR follows the new one."
            ));
            j.again.clone().filter(|_| !j.stopped)
        };
        if let Some(follow) = follow {
            follow(next);
        }
        ctx.request_repaint();
        status = family.wait_for(next)?;
    }
    Ok(status)
}

fn last_lines(
    job: &Arc<Mutex<Job>>,
    family: &crate::platform::Playing,
    readers: Vec<std::thread::JoinHandle<()>>,
) {
    let ended = Instant::now();
    let open = || readers.iter().any(|reader| !reader.is_finished());
    while open() && ended.elapsed() < LAST_LINES {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    if !open() {
        return;
    }
    if job.lock().unwrap().stopped {
        family.end_rest();
        return;
    }
    job.lock().unwrap().log.push(
        "The game is closed. A helper program it started is still open, and DVR does not wait for it."
            .to_owned(),
    );
}

fn run_elevated(
    job: &Arc<Mutex<Job>>,
    c: &Command,
    spawned: impl FnOnce(u32),
) -> Result<(), String> {
    let name = Path::new(c.get_program())
        .file_name()
        .unwrap_or(c.get_program())
        .to_string_lossy()
        .into_owned();
    job.lock().unwrap().log.push(format!(
        "{name} asks for administrator rights: starting it through Windows' administrator prompt. Its output is not shown here."
    ));
    let status = match crate::platform::run_elevated(c, spawned) {
        Ok(status) => status,
        Err(crate::elevation::NotRun::Refused) => return Err(msg!("{name} needs administrator rights, and Windows' prompt was answered No, so it was not started. Press Play again and choose Yes to start it.")),
        Err(crate::elevation::NotRun::Failed(error)) => {
            return Err(format!("could not start {name} as administrator: {error}"))
        }
        Err(blocked) => return Err(blocked.say(&name)),
    };
    {
        let mut j = job.lock().unwrap();
        let by_launcher = std::mem::take(&mut j.ended_by_launcher);
        if let Some(session) = j.session.as_mut() {
            session.process_ended(Some(status), by_launcher, Default::default());
        }
        if let Some(session) = &j.session {
            let summary = session.summary();
            j.log.push(summary);
        }
    }
    if status.success() {
        Ok(())
    } else {
        Err(format!("{name} ended with {status}"))
    }
}
const WINDOWS_ONLY_PROJECT: &str = msg_str!("This project's code uses Windows-only libraries (windows_sys), so it cannot be built on this system. VIctory games are Windows-only: build and play them on Windows.");

const WINDOWS_ONLY_ON_LINUX: &str = msg_str!("This project's code uses Windows-only libraries (windows_sys), so it cannot be built on Linux. The launcher builds VIctory projects for Windows and plays them through Proton, but this one is not a VIctory build.");

fn windows_only_hint(lines: &[String], windows: bool) -> Option<&'static str> {
    if windows {
        return None;
    }
    let text = if cfg!(target_os = "linux") {
        WINDOWS_ONLY_ON_LINUX
    } else {
        WINDOWS_ONLY_PROJECT
    };
    lines
        .iter()
        .any(|line| names_missing_windows_crate(line) || configured_out_off_windows(line))
        .then_some(text)
}

fn configured_out_off_windows(message: &str) -> bool {
    message.contains("configured out")
        && (message.contains("cfg(windows)") || message.contains("target_os = \"windows\""))
}

fn names_missing_windows_crate(line: &str) -> bool {
    const CRATES: [&str; 4] = ["windows_sys", "windows", "winapi", "windows_core"];
    const STD_WINDOWS: [&str; 2] = ["std::os::windows", "core::os::windows"];
    const MISSING: [&str; 6] = [
        "cannot find",
        "could not find",
        "unresolved",
        "undeclared",
        "failed to resolve",
        "unlinked crate",
    ];
    if !MISSING.iter().any(|needle| line.contains(needle)) {
        return false;
    }
    line.split('`').skip(1).step_by(2).any(|name| {
        CRATES.contains(&name.split("::").next().unwrap_or_default())
            || STD_WINDOWS.iter().any(|path| {
                name.strip_prefix(path)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with("::"))
            })
    })
}

impl App {
    fn start_tools(&mut self, ctx: &Ctx) {
        if self.builds.running() > 0 {
            return;
        }
        let job = self.job.clone();
        {
            let mut j = job.lock().unwrap();
            if j.running {
                return;
            }
            *j = Job {
                running: true,
                stage: if cfg!(windows) {
                    msg_str!("Installing tools (Windows will ask for permission)")
                } else {
                    msg_str!("Setting up the missing tools")
                }
                .into(),
                ..Default::default()
            };
        }
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = install_missing_tools(&job, &ctx);
            let now = tools::detect();
            let mut j = job.lock().unwrap();
            j.running = false;
            match result {
                Ok(()) if now.ready() => {
                    j.stage = msg_str!("Tools installed: ready to install projects").into()
                }
                Ok(()) => {
                    j.failed = true;
                    j.stage = msg!(
                        "Still missing: {tools}. A restart of Windows can help.",
                        tools = now.missing().join(", ")
                    );
                }
                Err(e) => {
                    j.failed = true;
                    j.stage = msg_str!("Tools not installed (see the log)").into();
                    j.log.push(format!("ERROR: {e}"));
                }
            }
            ctx.request_repaint();
        });
    }

    pub(crate) fn auto_check(&mut self, ctx: &Ctx) {
        let listed = self.projects.lock().unwrap().is_some();
        let due = match self.last_auto_check {
            None => listed || self.started.elapsed().as_secs_f64() > 10.0,
            Some(at) => at.elapsed().as_secs_f64() > AUTO_CHECK_SECS,
        };
        if !due {
            return;
        }
        self.last_auto_check = Some(Instant::now());
        for p in self.all_projects() {
            if p.is_git() && project_installed(&p.repo) {
                self.check_repo(ctx, &p);
            }
        }
    }
}

#[cfg(test)]
mod windows_only_hint_tests {
    use super::windows_only_hint;

    #[test]
    fn a_windows_only_crate_error_explains_the_failed_build_off_windows() {
        let lines = vec![
            "error[E0433]: cannot find module or crate `windows_sys` in this scope".to_string(),
            "error: could not compile `victory-loader` (lib) due to 8 previous errors".to_string(),
        ];
        assert!(windows_only_hint(&lines, false).is_some());
        assert!(windows_only_hint(&lines, true).is_none());
        let other = vec!["error[E0425]: cannot find function `host_resource`".to_string()];
        assert!(windows_only_hint(&other, false).is_none());
        for line in [
            "error[E0432]: unresolved import `windows_sys`",
            "error[E0432]: unresolved import `windows::Win32::Graphics::Direct3D12`",
            "error[E0433]: failed to resolve: use of undeclared crate or module `windows_sys`",
            "error[E0433]: failed to resolve: use of unresolved module or unlinked crate `windows`",
            "error[E0433]: failed to resolve: could not find `Win32` in `windows_sys`",
        ] {
            assert!(
                windows_only_hint(&[line.to_string()], false).is_some(),
                "{line}"
            );
        }
        let similar = vec!["error[E0432]: unresolved import `windows_shim`".to_string()];
        assert!(windows_only_hint(&similar, false).is_none());
        let fine = vec!["   Compiling windows-sys v0.59.0 (`windows_sys`)".to_string()];
        assert!(windows_only_hint(&fine, false).is_none());
    }

    #[test]
    fn current_rustc_wordings_of_windows_only_code_get_the_hint() {
        for line in [
            "error[E0433]: failed to resolve: use of unresolved module or unlinked crate `windows_sys`",
            "error[E0433]: failed to resolve: use of unresolved module or unlinked crate `winapi`\n  = help: if you wanted to use a crate named `winapi`, use `cargo add winapi` to add it to your `Cargo.toml`",
            "error[E0432]: unresolved import `windows_core`",
            "error[E0432]: unresolved import `std::os::windows`",
            "error[E0432]: unresolved import `std::os::windows::io::AsRawHandle`",
            "error[E0433]: failed to resolve: could not find `windows` in `os`",
            "error[E0425]: cannot find function `map_view` in module `pe`\n  --> crates/victory-pe/src/lib.rs:40:9\nnote: found an item that was configured out\n  --> crates/victory-pe/src/pe.rs:12:8\n   |\n11 | #[cfg(windows)]\n   |       ------- the item is gated here",
            "error[E0412]: cannot find type `Device` in module `d3d`\nnote: found an item that was configured out\n   |\n 3 | #[cfg(target_os = \"windows\")]",
        ] {
            assert!(
                windows_only_hint(&[line.to_string()], false).is_some(),
                "{line}"
            );
            assert!(windows_only_hint(&[line.to_string()], true).is_none(), "{line}");
        }
        for line in [
            "error[E0432]: unresolved import `std::os::windowsx`",
            "error[E0432]: unresolved import `std::os::unix::fs::PermissionsExt`",
            "error[E0425]: cannot find function `trace` in module `log`\nnote: found an item that was configured out\n   |\n 3 | #[cfg(feature = \"trace\")]",
        ] {
            assert!(
                windows_only_hint(&[line.to_string()], false).is_none(),
                "{line}"
            );
        }
    }

    #[test]
    fn vesper_s_failed_build_off_windows_gets_the_hint_and_on_windows_does_not() {
        let lines: Vec<String> = [
            "error[E0433]: failed to resolve: use of unresolved module or unlinked crate `windows_sys`",
            "  --> crates/vesper-loader/src/crash.rs:14:5",
            "error[E0408]: variable `PAGE_EXECUTE_READ` is not bound in all patterns",
            "    |         variable not in all patterns",
            "help: if you meant to match on a unit struct, unit variant or a `const` item, consider making the path in the pattern qualified: `path::to::ModOrType::PAGE_EXECUTE_READ`",
            "Some errors have detailed explanations: E0408, E0433.",
            "error: could not compile `vesper-loader` (lib) due to 16 previous errors",
        ]
        .map(str::to_string)
        .to_vec();
        assert!(windows_only_hint(&lines, false).is_some());
        assert!(windows_only_hint(&lines, true).is_none());
        assert!(windows_only_hint(&lines[2..], false).is_none());
    }
}

#[test]
fn a_launcher_goes_by_its_own_name_without_what_the_release_adds() {
    assert_eq!(launcher_name("VesperLauncher.exe"), "VesperLauncher");
    assert_eq!(launcher_name("XSEmuLauncher-windows.zip"), "XSEmuLauncher");
    assert_eq!(launcher_name("XSEmuLauncher.exe"), "XSEmuLauncher");
    assert_eq!(
        launcher_name("Open-Scarlett_Launcher.exe"),
        "Open-Scarlett_Launcher"
    );
}

#[test]
fn a_drive_dropping_out_mid_build_is_named() {
    let log: Vec<String> = [
        r"error: failed to load metadata for path `D:\x\target\p\release\.fingerprint\strsim-1\invoked.timestamp`",
        "Caused by:",
        "  A device which does not exist was specified. (os error 433)",
        "error: could not compile `syn` (lib) due to 1 previous error",
    ]
    .map(String::from)
    .to_vec();
    assert!(drive_dropped(&log));
    assert!(build_failure_hint(&log).unwrap().contains("disconnected"));
    let other = vec!["The system cannot find the path specified. (os error 3)".to_owned()];
    assert!(!drive_dropped(&other));
    assert!(!drive_dropped(&["  (os error 4331)".to_owned()]));
}

#[test]
fn a_found_build_log_gives_its_median_frame_rate() {
    let mut log =
        String::from("\u{1b}[2m2026\u{1b}[0m INFO larp_gpu::host: 2.0 fps, 500 ms/frame\n");
    for fps in [30.0, 30.0, 30.0, 24.0, 25.0, 26.0, 60.0] {
        log.push_str(&format!(
            "INFO larp_gpu::host: {fps} fps, 33.3 ms/frame (0.3 ms preparing)\n"
        ));
    }
    assert_eq!(log_fps(&log), Some(26.0));
    assert_eq!(log_fps("nothing here"), None);
}
