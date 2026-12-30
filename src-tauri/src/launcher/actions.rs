use super::presets::{self, PlayPresetPicker};
use super::*;
use crate::addons;
use crate::i18n::localize;
use crate::save_zip;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

mod online;
mod perf;
mod share;
mod translation;

const PRO_MARK: &str = "console-pro";

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Action {
    Select {
        repo: Option<String>,
    },
    RefreshProjects,
    ResetPersonalFps {
        repo: String,
    },
    SetIncludeExact60Fps {
        include: bool,
    },
    SetGpuFilter {
        value: usize,
    },
    SetListOptions {
        show_nuked: bool,
        sort: usize,
        tier: usize,
    },
    SetSpec {
        ram_gb: Option<f64>,
        vram_gb: Option<f64>,
    },
    Report {
        repo: String,
    },
    DiagnosticSummary {
        repo: String,
    },
    OpenLink {
        url: String,
    },
    CheckRepo {
        repo: String,
    },
    Install {
        repo: String,
        #[serde(default)]
        place: Option<String>,
    },
    Places {
        repo: Option<String>,
    },
    MovePort {
        repo: String,
        place: String,
    },
    NvCache,
    MoveNvCache {
        repos: Vec<String>,
        place: String,
    },
    Later {
        repo: String,
        remote: String,
    },
    StartBulk {
        kind: super::bulk::BulkKind,
        repos: Vec<String>,
        #[serde(default)]
        place: Option<String>,
    },
    StopBulk,
    MoveQueued {
        repo: String,
        up: bool,
    },
    Unqueue {
        repo: String,
    },
    CancelAutoplay,
    SetFavorite {
        repo: String,
        on: bool,
    },
    SetWatched {
        repo: String,
        on: bool,
    },
    Play {
        repo: String,
        #[serde(default)]
        without_mods: bool,
    },
    RunningMods {
        repo: String,
    },
    ConfirmPreset {
        repo: String,
        index: Option<usize>,
    },
    StartWithSave {
        repo: String,
        choice: SaveChoice,
    },
    Warm {
        repo: String,
    },
    CacheOffer {
        repo: String,
    },
    TakeCache {
        repo: String,
        from: String,
        how: super::start_fixes::How,
    },
    SkipCacheOffer {
        repo: String,
    },
    OpenOwnLauncher {
        repo: String,
    },
    Fix {
        repo: String,
    },
    ClearShaderCache {
        repo: String,
    },
    SetShaderHeap {
        repo: String,
    },
    Rollback {
        repo: String,
    },
    InstallVersion {
        repo: String,
        version: String,
    },
    ForgetVersion {
        repo: String,
        version: String,
    },
    SetUpdateWarning {
        show: bool,
    },
    SetControllerKeys {
        on: bool,
    },
    SetPsPads {
        on: bool,
    },
    SetControllerKey {
        control: String,
        key: Option<u16>,
    },
    SetAgentAccess {
        enabled: bool,
    },
    DevRun {
        repo: String,
    },
    HarnessRun {
        repo: String,
        scenario: String,
        #[serde(default)]
        minutes: Option<u32>,
    },
    HarnessScenarios {
        repo: String,
    },
    HarnessResults {
        #[serde(default)]
        repo: Option<String>,
        #[serde(default)]
        last: Option<usize>,
    },
    HarnessOpen {
        file: String,
    },
    SetHarness {
        on: bool,
    },
    RuntimeDeps {
        #[serde(default)]
        repo: Option<String>,
    },
    DvrRuntimes,
    DvrMods {
        repo: Option<String>,
        #[serde(default)]
        nvidia: bool,
    },
    DvrModRun {
        id: String,
        repo: String,
        #[serde(default)]
        remove: bool,
    },
    DvrManagedRemove {
        #[serde(default)]
        repo: Option<String>,
        path: String,
    },
    DvrModOpen {
        id: String,
        repo: String,
    },
    DvrCzftOpen {
        repo: String,
        #[serde(default)]
        at: Option<usize>,
        #[serde(default)]
        path: Option<String>,
    },
    DvrCars {
        repo: String,
    },
    DvrCarRestore {
        repo: String,
        car: String,
    },
    DvrCarName {
        repo: String,
        car: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        latin: String,
        #[serde(default)]
        link: String,
    },
    DvrCarPrepare {
        repo: String,
        car: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        latin: String,
        #[serde(default)]
        link: String,
    },
    DvrLibrary {
        repo: Option<String>,
    },
    DvrLibRun {
        repo: String,
        source: String,
        step: crate::dvr_mod_engine::Step,
        #[serde(default)]
        direct: Option<crate::dvr_mod_engine::Direct>,
        #[serde(default)]
        needs: Option<String>,
        #[serde(default)]
        deps: Vec<String>,
    },
    DvrModUpdates {
        repo: String,
        #[serde(default)]
        force: bool,
    },
    DvrOwnView {
        repo: Option<String>,
    },
    DvrOwnCheck {
        repo: String,
        #[serde(default)]
        paths: Vec<String>,
        #[serde(default)]
        link: Option<String>,
    },
    DvrOwnInstall {
        repo: String,
        #[serde(default)]
        scan: bool,
    },
    DvrOwnCancel {
        repo: String,
    },
    DvrModConfigs {
        repo: String,
    },
    DvrModConfigSave {
        repo: String,
        path: String,
        changes: Vec<crate::mod_config::Change>,
    },
    DvrModConfigRestore {
        repo: String,
        path: String,
    },
    DvrOwnRun {
        repo: String,
        id: String,
        step: crate::dvr_mod_engine::Step,
    },
    DvrArabic {
        step: crate::dvr_mod_install::ArabicStep,
        repo: String,
    },
    DvrTranslation {
        repo: String,
    },
    DvrTranslationSource {
        repo: String,
        folder: String,
    },
    DvrTranslationInstall {
        repo: String,
    },
    DvrTranslationRemove {
        repo: String,
    },
    DvrTranslationSet {
        repo: String,
        key: String,
        value: String,
    },
    DvrTranslationOpen {
        repo: String,
    },
    PortSettings {
        repo: String,
    },
    FrameTools {
        repo: String,
    },
    SetPortSetting {
        repo: String,
        key: String,
        value: String,
    },
    InstallRuntime {
        id: String,
    },
    InstallDevTool {
        id: String,
    },
    OpenDevToolPage {
        id: String,
    },
    InstallAgentSkill,
    SetAgentRunner {
        #[serde(default)]
        on: Option<bool>,
        #[serde(default)]
        agent: Option<String>,
        #[serde(default)]
        auto_approve: Option<bool>,
    },
    AgentStart {
        repo: String,
        prompt: String,
    },
    AgentStop,
    AgentApprove {
        id: String,
        approved: bool,
    },
    SetDeveloper {
        #[serde(default)]
        developer_mode: Option<bool>,
        #[serde(default)]
        keep_log_history: Option<bool>,
        #[serde(default)]
        verbose_builds: Option<bool>,
        #[serde(default)]
        diagnostics_builds: Option<bool>,
    },
    BenchShare {
        repo: String,
        at: u64,
        log: bool,
    },
    BenchSend {
        repo: String,
        at: u64,
        #[serde(default)]
        note: String,
    },
    BenchSaveLog {
        repo: String,
        at: u64,
    },
    BenchCommunity {
        repo: String,
    },
    Leaderboard,
    StorySaves,
    StorySaveGet {
        file: String,
    },
    SetDiscordPresence {
        value: bool,
    },
    SetDiscordShow {
        show: String,
    },
    SetNeverAskShare {
        value: bool,
    },
    Acknowledge {
        id: String,
    },
    TrustProject {
        repo: String,
    },
    Uninstall {
        repo: String,
    },
    FindBuilds {
        folder: String,
    },
    AdoptBuilds {
        builds: Vec<super::find_actions::Pick>,
    },
    StorageScan,
    GetNvidiaFiles,
    SetFsrDll {
        path: Option<String>,
    },
    SetMacRunner {
        runner: crate::runner::Choice,
    },
    ClearCache {
        repo: String,
    },
    ClearPrevious {
        repo: String,
    },
    Stop,
    RemoveCustom {
        repo: String,
    },
    AddRepoLink {
        link: String,
    },
    AddDownload {
        link: String,
        #[serde(default)]
        file: Option<String>,
        #[serde(default)]
        name: Option<String>,
    },
    ImportBuildZip {
        path: String,
    },
    DismissImportError,
    InstallTools,
    SetGameDir {
        path: String,
    },
    FindGameFiles,
    SetSettings {
        patch: SettingsPatch,
    },
    SetDefaultGraphics {
        graphics: GraphicsSettings,
    },
    SetProjectGraphics {
        repo: String,
        graphics: Option<GraphicsSettings>,
    },
    SetProjectKeepGameSettings {
        repo: String,
        value: bool,
    },
    SetProjectArgs {
        repo: String,
        value: Option<String>,
    },
    SetProjectBranch {
        repo: String,
        value: Option<String>,
    },
    SetProjectSwitches {
        repo: String,
        value: Option<String>,
    },
    SetProjectEngine {
        repo: String,
        native: bool,
    },
    ApplyAdvice {
        repo: String,
        id: String,
    },
    LarpSettings {
        repo: String,
    },
    NeuralRuntime {
        repo: String,
    },
    GetNeuralRuntime {
        repo: String,
    },
    StopNeuralRuntime,
    RemoveNeuralRuntime {
        repo: String,
    },
    Controls {
        repo: String,
    },
    SetControlsPreset {
        repo: String,
        on: bool,
    },
    SetControlsSensitivity {
        repo: String,
        value: f64,
    },
    ResetControls {
        repo: String,
    },
    RestoreControls {
        repo: String,
    },
    RevealControls {
        repo: String,
    },
    AutoTune {
        repo: String,
        #[serde(default)]
        beauty: bool,
    },
    ApplyAutoTune {
        repo: String,
        #[serde(default)]
        beauty: bool,
    },
    UndoAutoTune {
        repo: String,
    },
    ShareExport {
        repo: String,
        #[serde(default)]
        game: bool,
        #[serde(default)]
        dvr: bool,
        #[serde(default)]
        look: bool,
        #[serde(default)]
        mods: Vec<String>,
        #[serde(default)]
        cars: Vec<String>,
        #[serde(default)]
        setup: Option<String>,
        #[serde(default)]
        goal: String,
    },
    ShareSave {
        repo: String,
        path: String,
        #[serde(default)]
        game: bool,
        #[serde(default)]
        dvr: bool,
        #[serde(default)]
        look: bool,
        #[serde(default)]
        mods: Vec<String>,
        #[serde(default)]
        cars: Vec<String>,
        #[serde(default)]
        setup: Option<String>,
        #[serde(default)]
        goal: String,
    },
    ShareRead {
        path: String,
    },
    SharePreview {
        repo: String,
        code: String,
    },
    ShareApply {
        repo: String,
        code: String,
        picked: Vec<String>,
        #[serde(default)]
        mods: Vec<String>,
    },
    ShareUndo {
        repo: String,
    },
    ShareSetups {
        repo: String,
    },
    ShareSetupSave {
        repo: String,
        #[serde(default)]
        name: String,
    },
    ShareSetupName {
        repo: String,
        id: String,
        name: String,
    },
    ShareSetupDelete {
        repo: String,
        id: String,
    },
    PerfCheck {
        repo: String,
    },
    PerfTest {
        repo: String,
        step: perf::PerfStep,
    },
    FrameFix {
        repo: String,
        at: u64,
        kind: crate::frame_causes::Kind,
        undo: bool,
    },
    ShareSetupAdded {
        repo: String,
        id: String,
        added: String,
    },
    ShareRestore {
        repo: String,
        id: String,
    },
    ShareModBack {
        repo: String,
        id: String,
    },
    OnlineView {
        #[serde(default)]
        repo: Option<String>,
    },
    OnlineHost {
        repo: String,
        adapter: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        password: String,
    },
    OnlineCheck {
        repo: String,
        text: String,
    },
    OnlineJoin {
        repo: String,
        text: String,
    },
    OnlineReady {
        repo: String,
    },
    OnlineFix {
        repo: String,
        ids: Vec<String>,
    },
    OnlineConfirm {
        repo: String,
        id: String,
    },
    OnlineArm {
        repo: String,
    },
    OnlineEnd,
    OnlinePassword {
        password: String,
    },
    OnlineLink {
        text: String,
    },
    OnlineDiscordTake,
    OnlineOpenLink,
    OnlineDiscordAnswer {
        user: String,
        accept: bool,
    },
    OnlineKnownGood {
        repo: String,
    },
    OnlineNewest {
        repo: String,
    },
    OnlineDismiss,
    PcChecks,
    PcFix {
        id: String,
    },
    SetAutoTune {
        on: bool,
    },
    SetLarpSetting {
        repo: String,
        key: String,
        value: String,
    },
    SetLarpSettings {
        repo: String,
        values: Vec<(String, String)>,
    },
    ConsolePro {
        repo: String,
    },
    SetConsolePro {
        repo: String,
        on: bool,
    },
    BenchmarkView {
        repo: String,
    },
    BenchmarkStart {
        repo: String,
        request: crate::virage::Request,
    },
    BenchmarkRemove {
        id: String,
    },
    BenchmarkPicture {
        path: PathBuf,
        bytes: Vec<u8>,
    },
    Addons {
        repo: String,
    },
    AddonSet {
        repo: String,
        id: String,
        on: bool,
        #[serde(default)]
        confirmed: bool,
    },
    SetScriptOption {
        repo: String,
        option: String,
        enabled: bool,
    },
    SetProjectNotes {
        repo: String,
        notes: String,
    },
    SavePreset {
        repo: String,
        name: String,
        include_switches: bool,
    },
    ApplyPreset {
        repo: String,
        name: Option<String>,
    },
    DeletePreset {
        repo: String,
        name: String,
    },
    ImportPresetFile {
        repo: String,
        path: String,
    },
    ImportPresetText {
        repo: String,
        text: String,
    },
    ExportPreset {
        name: String,
        path: String,
    },
    PresetText {
        name: String,
    },
    DetectedPreset {
        repo: String,
    },
    ChooseInstallDir {
        path: String,
    },
    UseDefaultInstallDir,
    ChooseCacheDir {
        path: String,
    },
    UseDefaultCacheDir,
    ChooseSavesDir {
        path: String,
    },
    UseDefaultSavesDir,
    ConfirmMove {
        answer: String,
    },
    Open {
        what: String,
        repo: Option<String>,
    },
    ExportLog {
        path: String,
        repo: Option<String>,
    },
    CheckUpdate,
    DownloadUpdate,
    RestartToUpdate,
    DismissSettingsNotice,
    DeclineFoundGame {
        path: String,
    },
    DismissBroughtOver,
    UpdateNow,
    LeaveUpdate,
    SavesList {
        repo: String,
    },
    Checkpoint {
        name: String,
        source: String,
    },
    ImportSaveZip {
        path: String,
    },
    SaveWgsScan {
        repo: String,
        folder: String,
    },
    SaveWgsImport {
        repo: String,
        folder: String,
        names: Vec<String>,
        at: Option<u64>,
    },
    SaveTransferScan {
        repo: String,
        folder: Option<String>,
    },
    SaveTransferImport {
        repo: String,
        path: String,
        at: Option<u64>,
    },
    Achievements,
    SaveSlots {
        repo: String,
    },
    SaveRename {
        repo: String,
        slot: String,
        name: String,
        at: Option<u64>,
    },
    SavePicture {
        repo: String,
        slot: String,
    },
    SaveBackups {
        repo: String,
    },
    CopyStory {
        repo: String,
    },
    BackUpStory {
        repo: String,
    },
    Stories {
        repo: String,
    },
    StoryCreate {
        repo: String,
        name: String,
        from: String,
        source: Option<String>,
    },
    StoryRename {
        repo: String,
        id: String,
        name: String,
    },
    StoryDelete {
        repo: String,
        id: String,
    },
    StoryExport {
        repo: String,
        id: Option<String>,
        name: String,
        path: String,
    },
    StoryPreview {
        repo: String,
        path: String,
    },
    StoryImport {
        repo: String,
        path: String,
        name: String,
    },
    ChangeWithoutCopy {
        repo: String,
        change: String,
    },
    DismissStoryNotice {
        id: u64,
    },
    SwitchGuide {
        repo: String,
    },
    SaveRestore {
        repo: String,
        id: String,
        at: Option<u64>,
    },
    ModAdd {
        path: String,
    },
    ModSetOn {
        entry: String,
        on: bool,
    },
    ModRemove {
        entry: String,
    },
    ReshadeCheck {
        #[serde(default)]
        again: bool,
    },
    ReshadeInstall {
        repo: String,
    },
    ReshadeSetOn {
        repo: String,
        on: bool,
    },
    ReshadeRemove {
        repo: String,
    },
    ReshadeAdopt {
        repo: String,
    },
    ReshadePackage {
        repo: String,
        name: String,
        on: bool,
    },
    ReshadeLook {
        repo: String,
        look: String,
    },
    ReshadeTune {
        repo: String,
        id: String,
        value: f64,
    },
    ReshadePerformance {
        repo: String,
        on: bool,
    },
    ReshadeRepair {
        repo: String,
    },
    ViceMods {
        #[serde(default)]
        refresh: bool,
    },
    ViceModsInstall,
    ViceModsOpen,
    ViceModsVaultFree,
    ViceModsVaultOpen,
    ViceModsInstallMod {
        owner: String,
        slug: String,
    },
    ViceModsSend {
        link: crate::vicemods_bridge::Link,
    },
    ViceModsPreset {
        repo: String,
        #[serde(default)]
        preset: Option<String>,
    },
    ViceModsFolder {
        repo: String,
    },
    ExportSave {
        source: String,
        path: String,
    },
    DeleteSave {
        path: String,
    },
    AcceptNotice,
    SetLanguage {
        language: Option<String>,
    },
    SetSystemLanguages {
        languages: Vec<String>,
    },
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum SaveChoice {
    Continue,
    Fresh,
    Copy { path: String },
    Story { id: String },
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct SettingsPatch {
    proxy_url: Option<String>,
    warm_before_play: Option<bool>,
    fast_shaders: Option<bool>,
    read_ahead: Option<bool>,
    prepare_after_update: Option<bool>,
    share_reports: Option<bool>,
    build_from_source: Option<bool>,
    play_on_open: Option<bool>,
    warm_pipelines: Option<bool>,
    ingame_bar: Option<bool>,
    start_hold: Option<bool>,
    play_mode: Option<bool>,
    quit_on_close: Option<bool>,
    manual_updates: Option<bool>,
    quit_hotkey: Option<String>,
    launch_args: Option<String>,
    extra_env: Option<String>,
}

pub(crate) enum Outcome {
    Value(Value),
    Exit,
    OpenUpdateScreen,
    CloseUpdateScreen,
}

const TEQUILA: &str = "Tequila";

impl Action {
    fn touches_files(&self) -> bool {
        matches!(
            self,
            Action::DvrModRun { .. }
                | Action::DvrManagedRemove { .. }
                | Action::DvrLibRun { .. }
                | Action::DvrModOpen { .. }
                | Action::DvrCzftOpen { .. }
                | Action::DvrCarRestore { .. }
                | Action::DvrCarName { .. }
                | Action::DvrCarPrepare { .. }
                | Action::DvrOwnInstall { .. }
                | Action::DvrOwnRun { .. }
                | Action::DvrModConfigSave { .. }
                | Action::DvrModConfigRestore { .. }
                | Action::DvrArabic { .. }
                | Action::DvrTranslationInstall { .. }
                | Action::DvrTranslationRemove { .. }
                | Action::DvrTranslationSet { .. }
                | Action::SetPortSetting { .. }
                | Action::SetLarpSetting { .. }
                | Action::SetLarpSettings { .. }
                | Action::SetConsolePro { .. }
                | Action::InstallRuntime { .. }
                | Action::ApplyAutoTune { .. }
                | Action::UndoAutoTune { .. }
                | Action::ShareApply { .. }
                | Action::ShareUndo { .. }
                | Action::ShareRestore { .. }
                | Action::ShareModBack { .. }
                | Action::FrameFix { .. }
                | Action::OnlineHost { .. }
                | Action::OnlineJoin { .. }
                | Action::OnlineFix { .. }
                | Action::OnlineConfirm { .. }
                | Action::BenchmarkStart { .. }
                | Action::BenchmarkRemove { .. }
                | Action::Checkpoint { .. }
                | Action::ImportSaveZip { .. }
                | Action::SaveWgsImport { .. }
                | Action::SaveTransferImport { .. }
                | Action::SaveRename { .. }
                | Action::SavePicture { .. }
                | Action::SaveRestore { .. }
                | Action::DeleteSave { .. }
                | Action::CopyStory { .. }
                | Action::BackUpStory { .. }
                | Action::StoryCreate { .. }
                | Action::StoryRename { .. }
                | Action::StoryDelete { .. }
                | Action::StoryImport { .. }
                | Action::ReshadeInstall { .. }
                | Action::ReshadeSetOn { .. }
                | Action::ReshadeRemove { .. }
                | Action::ReshadeAdopt { .. }
                | Action::ReshadeLook { .. }
                | Action::ReshadeTune { .. }
                | Action::ReshadePerformance { .. }
                | Action::ReshadeRepair { .. }
                | Action::AddonSet { .. }
                | Action::ImportBuildZip { .. }
                | Action::AdoptBuilds { .. }
                | Action::RemoveCustom { .. }
                | Action::ChooseInstallDir { .. }
                | Action::UseDefaultInstallDir
                | Action::ChooseCacheDir { .. }
                | Action::UseDefaultCacheDir
                | Action::ChooseSavesDir { .. }
                | Action::UseDefaultSavesDir
                | Action::RestartToUpdate
                | Action::UpdateNow
        )
    }
}

struct TuneInputs {
    facts: crate::auto_tune::Facts,
    defs: Vec<crate::larp_schema::Def>,
    path: Option<std::path::PathBuf>,
    larp: bool,
    version: Option<(u32, u32, u32)>,
    own: Option<crate::port_settings::Own>,
}

impl App {
    pub(crate) fn act(&mut self, action: Action) -> Result<Outcome, String> {
        let ctx = self.ctx.clone();
        let starts_job = matches!(
            action,
            Action::Install { .. }
                | Action::StartBulk { .. }
                | Action::Play { .. }
                | Action::ConfirmPreset { .. }
                | Action::StartWithSave { .. }
                | Action::Warm { .. }
                | Action::TakeCache { .. }
                | Action::Fix { .. }
                | Action::ClearShaderCache { .. }
                | Action::Rollback { .. }
                | Action::InstallVersion { .. }
                | Action::DevRun { .. }
                | Action::HarnessRun { .. }
        );
        if self.moving() && action.touches_files() {
            return Err(msg_str!("The files are being moved. Wait until the move is done.").into());
        }
        let here = matches!(&action, Action::InstallVersion { repo, version } if self.version_is_here(repo, version));
        if starts_job && !here {
            if let Some(why) = self.saved.offline_block() {
                return Err(why);
            }
        }
        let value = match action {
            Action::Select { repo } => {
                self.saved.selected = repo;
                Value::Null
            }
            Action::RefreshProjects => {
                self.refresh_projects(&ctx);
                Value::Null
            }
            Action::ResetPersonalFps { repo } => {
                self.project(&repo)?;
                self.saved.play_stats.reset_fps(&project_key(&repo));
                Value::Null
            }
            Action::SetIncludeExact60Fps { include } => {
                self.saved.include_exact_60_fps = include;
                Value::Null
            }
            Action::SetGpuFilter { value } => {
                self.saved.gpu_filter = value.min(2);
                Value::Null
            }
            Action::OpenLink { url } => {
                open_link(&url)?;
                Value::Null
            }
            Action::Report { repo } => {
                let p = self.project(&repo)?;
                let (stage, log) = {
                    self.project_job(&repo)
                        .map(|job| {
                            let job = job.lock().unwrap();
                            (job.stage.clone(), job.log.clone())
                        })
                        .unwrap_or_default()
                };
                let system = self.system.lock().unwrap().clone().unwrap_or_default();
                let report = crate::report::make(&crate::report::Facts {
                    project: &p.name,
                    repo: &p.repo,
                    stage: &stage,
                    log: &log,
                    gpus: system.gpus.iter().map(|g| g.name.clone()).collect(),
                    cpu: system.cpu.clone(),
                    ram_gb: system.ram_gb,
                    private: self.private_text(),
                });
                serde_json::to_value(report).map_err(|error| error.to_string())?
            }
            Action::DiagnosticSummary { repo } => {
                let p = self.project(&repo)?;
                let system = self.system.lock().unwrap().clone().unwrap_or_default();
                let (_, switches) = self.saved.launch_overrides(&p.repo);
                let text = crate::report::diagnostic_summary(&crate::report::SummaryFacts {
                    launcher_version: env!("CARGO_PKG_VERSION"),
                    project: &p.name,
                    slug: &slug(&p.repo),
                    commit: std::fs::read_to_string(built_file(&p.repo))
                        .ok()
                        .map(|commit| commit.trim().to_string())
                        .filter(|commit| !commit.is_empty()),
                    switches: &switches,
                    gpus: system.gpus.clone(),
                    ram_gb: system.ram_gb,
                    log_tail: crate::job_log::read_tail(&workspace(), &slug(&p.repo), 200),
                    private: self.private_text(),
                });
                serde_json::to_value(text).map_err(|error| error.to_string())?
            }
            Action::SetListOptions {
                show_nuked,
                sort,
                tier,
            } => {
                self.saved.show_nuked = show_nuked;
                self.saved.list_sort = sort.min(5);
                self.saved.list_tier = tier.min(2);
                Value::Null
            }
            Action::SetSpec { ram_gb, vram_gb } => {
                let keep = |v: Option<f64>| v.filter(|g| g.is_finite() && *g > 0.0 && *g <= 1024.0);
                self.saved.spec_ram_gb = keep(ram_gb);
                self.saved.spec_vram_gb = keep(vram_gb);
                Value::Null
            }
            Action::CheckRepo { repo } => {
                let p = self.project(&repo)?;
                self.check_repo(&ctx, &p);
                Value::Null
            }
            Action::Places { .. } | Action::NvCache => Value::Null,
            Action::MoveNvCache { repos, place } => {
                self.move_nv_cache(&repos, &place)?;
                Value::Null
            }
            Action::MovePort { repo, place } => {
                let p = self.project(&repo)?;
                if !self.installed_on_disk(&p) || p.local_exe.is_some() {
                    return Err(msg_str!("It is not installed by DVR Launcher.").into());
                }
                self.move_port(&p, &place, false)?;
                Value::Null
            }
            Action::Install { repo, place } => {
                let p = self.project(&repo)?;
                if self.bulk.as_ref().is_some_and(|bulk| bulk.holds(&p.repo)) {
                    return Ok(Outcome::Value(Value::Null));
                }
                if let Some(place) = place {
                    install_allowed(&self.saved, &p)?;
                    if self.choose_place(&p, &place, true)? {
                        return Ok(Outcome::Value(Value::Null));
                    }
                }
                if self.should_queue(&p) {
                    install_allowed(&self.saved, &p)?;
                    let kind = if self.installed_on_disk(&p) {
                        super::bulk::BulkKind::Update
                    } else {
                        super::bulk::BulkKind::Install
                    };
                    self.enqueue_build(p.repo, kind);
                } else {
                    self.start_install(p)?;
                }
                Value::Null
            }
            Action::Later { repo, remote } => {
                self.saved.later.retain(|(r, _)| r != &repo);
                self.saved.later.push((repo, remote));
                Value::Null
            }
            Action::StartBulk { kind, repos, place } => {
                if let Some(place) = place.filter(|_| kind == super::bulk::BulkKind::Install) {
                    for repo in &repos {
                        let p = self.project(repo)?;
                        self.choose_place(&p, &place, false)?;
                    }
                }
                self.start_bulk(kind, repos)?;
                Value::Null
            }
            Action::StopBulk => {
                self.stop_bulk();
                Value::Null
            }
            Action::MoveQueued { repo, up } => {
                if !self
                    .bulk
                    .as_mut()
                    .is_some_and(|bulk| bulk.move_waiting(&repo, up))
                {
                    return Err(msg_str!("It is not waiting in the queue.").into());
                }
                Value::Null
            }
            Action::Unqueue { repo } => {
                if !self
                    .bulk
                    .as_mut()
                    .is_some_and(|bulk| bulk.remove_waiting(&repo))
                {
                    return Err(msg_str!("It is not waiting in the queue.").into());
                }
                Value::Null
            }
            Action::CancelAutoplay => {
                self.autoplay = super::autoplay::Autoplay::Off;
                Value::Null
            }
            Action::SetFavorite { repo, on } => {
                self.project(&repo)?;
                mark(&mut self.saved.favorites, &repo, on);
                Value::Null
            }
            Action::SetWatched { repo, on } => {
                self.project(&repo)?;
                mark(&mut self.saved.watched, &repo, on);
                Value::Null
            }
            Action::RunningMods { repo } => {
                let count = self
                    .dvr_port(&repo)?
                    .map_or(0, |port| crate::safe_play::running_code(&port).len());
                json!({ "count": count })
            }
            Action::Play { repo, without_mods } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.play_without_mods = without_mods.then(|| project_key(&p.repo));
                if self.vicemods_needs_sign_in(&p) {
                    return Ok(Outcome::Value(json!({ "next": "vicemods_signin" })));
                }
                let launch = self.saved.project_launch.get(&project_key(&p.repo));
                match PlayPresetPicker::for_project(&p, &self.saved.launch_presets, launch) {
                    Some(picker) => json!({ "next": "presets", "choice": picker.describe() }),
                    None => self.continue_play(&p),
                }
            }
            Action::ConfirmPreset { repo, index } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                let launch = self.saved.project_launch.get(&project_key(&p.repo));
                let preset = PlayPresetPicker::for_project(&p, &self.saved.launch_presets, launch)
                    .and_then(|picker| index.and_then(|i| picker.options.into_iter().nth(i)));
                let key = project_key(&p.repo);
                let launch = self.saved.project_launch.entry(key.clone()).or_default();
                if let Some(preset) = preset {
                    presets::apply_to_profile(&mut self.saved.launch_presets, launch, &key, preset)
                        .map_err(|error| msg!("Could not apply the launch preset: {error}"))?;
                }
                launch.preset_choice_confirmed = true;
                self.continue_play(&p)
            }
            Action::StartWithSave { repo, choice } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.files_checked = None;
                self.check_files();
                if !self.files_ok() {
                    if self.unplugged {
                        return Err(msg_str!("The drive with your game files is not connected. Plug it in and press Play again.").into());
                    }
                    return Err(msg_str!("Choose the folder with your game files first.").into());
                }
                let choice = match choice {
                    SaveChoice::Continue => saves::LaunchSave::Continue,
                    SaveChoice::Fresh => saves::LaunchSave::Fresh,
                    SaveChoice::Copy { path } => saves::LaunchSave::Copy(PathBuf::from(path)),
                    SaveChoice::Story { id } => {
                        if !crate::stories::list(&save_import::stories_root(&p.repo))
                            .iter()
                            .any(|story| story.id == id)
                        {
                            return Err(msg_str!("This story is no longer here.").into());
                        }
                        if !asks_for_save(&p, &self.program_args(&p.repo)) {
                            return Err(msg_str!(
                                "This port keeps its own saves, so it cannot play another story."
                            )
                            .into());
                        }
                        saves::LaunchSave::Story(id)
                    }
                };
                self.start(&ctx, p, Kind::Play(choice));
                Value::Null
            }
            Action::Warm { repo } => {
                let p = self.project(&repo)?;
                self.start(&ctx, p, Kind::Warm);
                Value::Null
            }
            Action::CacheOffer { repo } => serde_json::to_value(self.cache_plan(&repo)?.measure()?)
                .map_err(|error| error.to_string())?,
            Action::TakeCache { repo, from, how } => {
                json!({ "generation": self.take_cache(&repo, &from, how)? })
            }
            Action::SkipCacheOffer { repo } => {
                self.decline_cache_offer(&repo)?;
                Value::Null
            }
            Action::OpenOwnLauncher { repo } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, p, Kind::OwnLauncher);
                Value::Null
            }
            Action::Rollback { repo } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                if previous::previous_commit(&previous_dir(&p.repo)).is_none() {
                    return Err(msg_str!(
                        "There is no previous build to restore for this project."
                    )
                    .into());
                }
                self.start(&ctx, p, Kind::Rollback);
                Value::Null
            }
            Action::InstallVersion { repo, version } => {
                self.install_version(&repo, &version)?;
                Value::Null
            }
            Action::ForgetVersion { repo, version } => {
                if self.job_running().0 {
                    return Err(msg_str!("Wait until the current job finishes.").into());
                }
                if let Some(tag) = version.strip_prefix("release:") {
                    crate::kept_versions::remove(&kept_dir(&self.project(&repo)?.repo), tag);
                }
                Value::Null
            }
            Action::SetUpdateWarning { show } => {
                self.saved.skip_update_warning = !show;
                Value::Null
            }
            Action::SetControllerKeys { on } => {
                self.saved.controller_keys_on = on;
                crate::controller_keys::configure(on, &self.saved.controller_key_bindings);
                Value::Null
            }
            Action::SetPsPads { on } => {
                self.saved.ps_pads_on = on;
                crate::pad_bridge::configure(on);
                if !on {
                    crate::pad_bridge::remove_placed(&super::workspace(), &[]);
                }
                Value::Null
            }
            Action::SetControllerKey { control, key } => {
                if crate::controller_keys::control(&control).is_none() {
                    return Err(format!("There is no controller control {control}."));
                }
                match key {
                    Some(key) => {
                        crate::controller_keys::check_key(
                            &self.saved.controller_key_bindings,
                            &control,
                            key,
                        )?;
                        self.saved.controller_key_bindings.insert(control, key);
                    }
                    None => {
                        self.saved.controller_key_bindings.remove(&control);
                    }
                }
                crate::controller_keys::configure(
                    self.saved.controller_keys_on,
                    &self.saved.controller_key_bindings,
                );
                Value::Null
            }
            Action::SetAgentAccess { enabled } => {
                if enabled {
                    self.saved.developer_mode = true;
                }
                self.saved.agent_access = enabled;
                self.saved.agent_gates_changed();
                if !enabled {
                    crate::agent_runner::stop()?;
                }
                Value::Null
            }
            Action::SetAgentRunner {
                on,
                agent,
                auto_approve,
            } => {
                if !self.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                if let Some(agent) = agent {
                    if !crate::agent_runner::AGENTS.iter().any(|a| a.id == agent) {
                        return Err(format!("There is no agent {agent}."));
                    }
                    self.saved.agent_runner_agent = Some(agent);
                }
                if let Some(auto) = auto_approve {
                    if auto && !self.saved.agent_access {
                        return Err(msg_str!(
                            "The agent runner needs Developer mode, agent access and its own switch on."
                        )
                        .into());
                    }
                    self.saved.agent_runner_auto_approve = auto;
                    self.saved.agent_gates_changed();
                }
                if let Some(on) = on {
                    self.saved.agent_runner_on = on;
                    if !on {
                        crate::agent_runner::stop()?;
                    }
                }
                Value::Null
            }
            Action::AgentStart { repo, prompt } => {
                self.agent_runner_allowed()?;
                self.saved.agent_gates_changed();
                let p = self.project(&repo)?;
                crate::agent_runner::start(crate::agent_runner::Start {
                    agent: self.saved.agent_runner_agent.as_deref(),
                    repo: &p.repo,
                    prompt: &prompt,
                    workspace: &workspace(),
                    clone: repo_dir(&p.repo),
                    slug: slug(&p.repo),
                    private: self.private_text(),
                    ctx: ctx.clone(),
                })?;
                Value::Null
            }
            Action::AgentStop => {
                crate::agent_runner::stop()?;
                Value::Null
            }
            Action::AgentApprove { id, approved } => {
                if approved {
                    self.agent_runner_allowed()?;
                }
                crate::agent_runner::answer(&id, approved)?;
                Value::Null
            }
            Action::DevRun { repo } => {
                if !self.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, p, Kind::DevRun);
                Value::Null
            }
            Action::HarnessRun {
                repo,
                scenario,
                minutes,
            } => {
                if !self.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                if !self.saved.harness_on {
                    return Err(msg_str!(
                        "Turn on the test harness first (Settings › Developer › Test harness)."
                    )
                    .into());
                }
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                let found = crate::harness::scenarios(&repo_dir(&p.repo), &workspace());
                let chosen = found
                    .get(&scenario)
                    .cloned()
                    .ok_or_else(|| msg!("No test harness scenario is named {scenario}."))?;
                let chosen = match minutes {
                    Some(minutes) => crate::harness::with_minutes(chosen, minutes),
                    None => chosen,
                };
                self.start(&ctx, p, Kind::Harness(Box::new(chosen)));
                Value::Null
            }
            Action::HarnessScenarios { repo } => {
                let p = self.project(&repo)?;
                let found = crate::harness::scenarios(&repo_dir(&p.repo), &workspace());
                serde_json::to_value(found).map_err(|e| e.to_string())?
            }
            Action::HarnessResults { repo, last } => {
                let slug = match repo {
                    Some(repo) => Some(slug(&self.project(&repo)?.repo)),
                    None => None,
                };
                let last = last.unwrap_or(10).clamp(1, crate::harness::KEEP);
                let list = crate::harness::results(&workspace(), slug.as_deref(), last)
                    .into_iter()
                    .map(|(file, verdict)| {
                        let mut value = serde_json::to_value(verdict).unwrap_or(Value::Null);
                        if let Value::Object(map) = &mut value {
                            map.insert("file".into(), Value::String(file));
                        }
                        value
                    })
                    .collect();
                Value::Array(list)
            }
            Action::HarnessOpen { file } => {
                if !crate::harness::is_file_name(&file) {
                    return Err(msg_str!("No such verdict.").into());
                }
                let path = crate::harness::dir(&workspace()).join(&file);
                if !path.is_file() {
                    return Err(msg_str!("No such verdict.").into());
                }
                open_folder(&path)?;
                Value::Null
            }
            Action::SetHarness { on } => {
                self.saved.harness_on = on;
                Value::Null
            }
            Action::RuntimeDeps { repo } => {
                let program = match repo {
                    Some(repo) => dev_program(&self.project(&repo)?),
                    None => None,
                };
                let report = crate::runtime_deps::report(program.as_deref());
                let private = crate::report::private_text(&workspace(), self.saved.chosen_dirs());
                let text = serde_json::to_string(&report).map_err(|e| e.to_string())?;
                serde_json::from_str(&crate::report::scrub(&text, &private))
                    .map_err(|e: serde_json::Error| e.to_string())?
            }
            Action::DvrRuntimes => {
                serde_json::to_value(crate::dvr_runtimes::report()).map_err(|e| e.to_string())?
            }
            Action::DvrMods { repo, nvidia } => {
                let port = match repo {
                    Some(repo) => self.dvr_port(&repo)?,
                    None => None,
                };
                if let Some(port) = port.as_ref().filter(|_| !self.job_running().0) {
                    let _ = crate::safe_play::resume(port);
                }
                let nvidia = nvidia || self.has_nvidia_card();
                let mut value =
                    serde_json::to_value(crate::dvr_mod_install::view(port.as_ref(), nvidia))
                        .map_err(|e| e.to_string())?;
                let game = PathBuf::from(self.saved.game_dir.trim());
                value["managed"] = json!(crate::dvr_mod_install::managed(
                    port.as_ref(),
                    Some(game.as_path())
                ));
                if port.is_some() {
                    value["arabic"] = json!(crate::arabic::translation(&game));
                }
                value
            }
            Action::DvrModRun { id, repo, remove } => {
                let port = self.dvr_port(&repo)?.ok_or_else(|| {
                    "This port does not load mods the launcher knows how to install.".to_string()
                })?;
                crate::dvr_mod_install::start(&id, port, remove, &ctx)?;
                Value::Null
            }
            Action::DvrManagedRemove { repo, path } => {
                let port = match repo {
                    Some(repo) => self.dvr_port(&repo)?,
                    None => None,
                };
                let game = PathBuf::from(self.saved.game_dir.trim());
                crate::dvr_mod_install::remove_managed(
                    port.as_ref(),
                    Some(game.as_path()),
                    Path::new(&path),
                )?;
                ctx.request_repaint();
                Value::Null
            }
            Action::DvrLibrary { repo } => {
                let port = match repo {
                    Some(repo) => self.dvr_port(&repo)?,
                    None => None,
                };
                serde_json::to_value(crate::dvr_mod_engine::library(port.as_ref()))
                    .map_err(|e| e.to_string())?
            }
            Action::DvrLibRun {
                repo,
                source,
                step,
                direct,
                needs,
                deps,
            } => {
                let port = self.dvr_port(&repo)?.ok_or_else(|| {
                    "This port does not load mods the launcher knows how to install.".to_string()
                })?;
                let target =
                    crate::dvr_mod_engine::target_with(&source, direct, needs.as_deref(), &deps)?;
                crate::dvr_mod_engine::run(target, port, step, &ctx)?;
                Value::Null
            }
            Action::DvrModUpdates { repo, force } => {
                let port = self
                    .dvr_port(&repo)?
                    .ok_or_else(|| "This port does not load mods.".to_string())?;
                json!(crate::dvr_mod_engine::check_updates(&port, force))
            }
            Action::DvrOwnView { repo } => {
                let port = match repo {
                    Some(repo) => self.dvr_port(&repo)?,
                    None => None,
                };
                serde_json::to_value(crate::dvr_mod_own::view(port.as_ref()))
                    .map_err(|e| e.to_string())?
            }
            Action::DvrOwnCheck { repo, paths, link } => {
                let port = self.dvr_port(&repo)?.ok_or_else(|| {
                    "This port does not load mods the launcher knows how to install.".to_string()
                })?;
                let ask = match link.filter(|l| !l.trim().is_empty()) {
                    Some(link) => crate::dvr_mod_own::Ask::Link(link),
                    None => crate::dvr_mod_own::Ask::Files(
                        paths.into_iter().map(PathBuf::from).collect(),
                    ),
                };
                crate::dvr_mod_own::check(port, ask, &ctx)?;
                Value::Null
            }
            Action::DvrOwnInstall { repo, scan } => {
                let port = self.dvr_port(&repo)?.ok_or_else(|| {
                    "This port does not load mods the launcher knows how to install.".to_string()
                })?;
                crate::dvr_mod_own::install(port, scan, &ctx)?;
                Value::Null
            }
            Action::DvrOwnCancel { repo } => {
                if let Some(port) = self.dvr_port(&repo)? {
                    crate::dvr_mod_own::cancel(&port);
                }
                ctx.request_repaint();
                Value::Null
            }
            Action::DvrModConfigs { repo } => json!(self
                .dvr_port(&repo)?
                .map(|port| crate::mod_config::list(&port))
                .unwrap_or_default()),
            Action::DvrModConfigSave {
                repo,
                path,
                changes,
            } => {
                let port = self
                    .dvr_port(&repo)?
                    .ok_or_else(|| "This port does not load mods.".to_string())?;
                crate::mod_config::save(&port, Path::new(&path), &changes)?;
                json!(crate::mod_config::list(&port))
            }
            Action::DvrModConfigRestore { repo, path } => {
                let port = self
                    .dvr_port(&repo)?
                    .ok_or_else(|| "This port does not load mods.".to_string())?;
                crate::mod_config::restore(&port, Path::new(&path))?;
                json!(crate::mod_config::list(&port))
            }
            Action::DvrOwnRun { repo, id, step } => {
                let port = self.dvr_port(&repo)?.ok_or_else(|| {
                    "This port does not load mods the launcher knows how to install.".to_string()
                })?;
                crate::dvr_mod_own::run(port, &id, step, &ctx)?;
                Value::Null
            }
            Action::DvrModOpen { id, repo } => {
                let port = self
                    .dvr_port(&repo)?
                    .ok_or_else(|| "This port does not load mods.".to_string())?;
                if id == "enmaArabic" {
                    crate::dvr_mod_install::point_translation(
                        &port,
                        Path::new(self.saved.game_dir.trim()),
                    );
                }
                crate::dvr_mod_install::open_tool(&id, &port)?;
                Value::Null
            }
            Action::DvrCzftOpen { repo, at, path } => {
                let port = self
                    .dvr_port(&repo)?
                    .ok_or_else(|| "This port does not load mods.".to_string())?;
                let file = match (at, path.filter(|p| !p.trim().is_empty())) {
                    (Some(at), _) => {
                        Some(crate::dvr_mod_own::car_model(&port, at).ok_or("waiting")?)
                    }
                    (None, Some(path)) => Some(PathBuf::from(path.trim())),
                    (None, None) => None,
                };
                crate::dvr_cars::open(&port, file.as_deref())?;
                Value::Null
            }
            Action::DvrCars { repo } => {
                let port = self
                    .dvr_port(&repo)?
                    .ok_or_else(|| "This port does not load mods.".to_string())?;
                let running = self.cars_in_use(&repo, &port);
                json!(crate::dvr_cars::view(&port, running))
            }
            Action::DvrCarRestore { repo, car } => {
                let port = self
                    .dvr_port(&repo)?
                    .ok_or_else(|| "This port does not load mods.".to_string())?;
                let running = self.cars_in_use(&repo, &port);
                json!(crate::dvr_cars::restore(&port, &car, running)?)
            }
            Action::DvrCarName {
                repo,
                car,
                name,
                latin,
                link,
            } => {
                let port = self
                    .dvr_port(&repo)?
                    .ok_or_else(|| "This port does not load mods.".to_string())?;
                let running = self.cars_in_use(&repo, &port);
                json!(crate::dvr_cars::set_name(
                    &port, &car, &name, &latin, &link, running
                )?)
            }
            Action::DvrCarPrepare {
                repo,
                car,
                name,
                latin,
                link,
            } => {
                let port = self
                    .dvr_port(&repo)?
                    .ok_or_else(|| "This port does not load mods.".to_string())?;
                let running = self.cars_in_use(&repo, &port);
                json!({ "car": crate::dvr_cars::prepare(&port, &car, &name, &latin, &link, running)? })
            }
            Action::PortSettings { repo } => match self.port_own(&repo)? {
                Some(own) => {
                    let g = self.saved.graphics_for(&repo);
                    own.seed(g.series_s, g.runtime.skip_intro);
                    json!(self.with_native_options(&repo, &own))
                }
                None => Value::Null,
            },
            Action::SetPortSetting { repo, key, value } => {
                let own = self.port_own(&repo)?.ok_or_else(|| {
                    "This port has no launcher settings for DVR to change.".to_string()
                })?;
                let g = self.saved.graphics_for(&repo);
                own.seed(g.series_s, g.runtime.skip_intro);
                if crate::tequila_native::owns(&key) && own.launcher() == TEQUILA {
                    crate::tequila_native::save(&own.path, &key, &value)?;
                    if crate::tequila_native::changes_what_is_made(&key) {
                        let game = Path::new(self.saved.game_dir.trim());
                        let mark = crate::native_engine::PREPARED_MARK;
                        let _ = std::fs::remove_file(run_cache(&repo, game).join(mark));
                    }
                } else {
                    own.save(&key, &value)?;
                }
                json!(self.with_native_options(&repo, &own))
            }
            Action::DvrArabic { step, repo } => {
                let port = self
                    .dvr_port(&repo)?
                    .ok_or_else(|| "This port does not load mods.".to_string())?;
                let ours = if step == crate::dvr_mod_install::ArabicStep::Install {
                    self.translation_dirs()
                } else {
                    Vec::new()
                };
                crate::dvr_mod_install::start_arabic(
                    step,
                    port,
                    PathBuf::from(self.saved.game_dir.trim()),
                    ours,
                    &ctx,
                )?;
                Value::Null
            }
            Action::DvrTranslation { repo } => self.translation_view(&repo)?,
            Action::DvrTranslationSource { repo, folder } => {
                self.translation_source(&repo, &folder)?
            }
            Action::DvrTranslationInstall { repo } => self.translation_install(&repo)?,
            Action::DvrTranslationRemove { repo } => self.translation_remove(&repo)?,
            Action::DvrTranslationSet { repo, key, value } => {
                self.translation_set(&repo, &key, &value)?
            }
            Action::DvrTranslationOpen { repo } => {
                self.translation_open(&repo)?;
                Value::Null
            }
            Action::InstallRuntime { id } => {
                crate::dvr_runtimes::start_install(
                    &id,
                    self.runtime_ports(),
                    &ctx,
                    self.runtime_log(),
                )?;
                Value::Null
            }
            Action::InstallDevTool { id } => {
                if !self.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                crate::dev_tools::start_install(&id, &ctx)?;
                Value::Null
            }
            Action::OpenDevToolPage { id } => {
                let page = crate::dev_tools::page(&id).ok_or_else(|| msg!("Unknown tool: {id}"))?;
                open_link(page)?;
                Value::Null
            }
            Action::InstallAgentSkill => {
                if !self.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                let to = crate::dev_kit::install_skill(&workspace())?;
                Value::String(to.display().to_string())
            }
            Action::SetDeveloper {
                developer_mode,
                keep_log_history,
                verbose_builds,
                diagnostics_builds,
            } => {
                if let Some(on) = developer_mode {
                    self.saved.developer_mode = on;
                    if !on {
                        self.saved.agent_access = false;
                        self.saved.agent_gates_changed();
                        crate::agent_runner::stop()?;
                    }
                }
                if let Some(v) = keep_log_history {
                    self.saved.keep_log_history = v;
                }
                if let Some(v) = verbose_builds {
                    self.saved.verbose_builds = v;
                }
                if let Some(v) = diagnostics_builds {
                    self.saved.diagnostics_builds = v;
                }
                Value::Null
            }
            Action::BenchShare { repo, at, log } => {
                let p = self.project(&repo)?;
                let sessions = self.saved.play_stats.sessions(&project_key(&p.repo));
                let newest_at = sessions.last().map(|r| r.at);
                let record = sessions
                    .into_iter()
                    .find(|r| r.at == at)
                    .ok_or(msg_str!("That session is no longer recorded."))?;
                let log_ready =
                    crate::bench::log_ready(&workspace(), &slug(&p.repo), at, newest_at);
                let log = log && log_ready;
                let (session, pc) = crate::bench::from_record(&record).ok_or(msg_str!(
                    "This session's build was not recorded, so it cannot be shared."
                ))?;
                let key = crate::bench::project_key(&p.repo, !p.custom);
                let payload = crate::bench::payload(&session, &pc, &key, log, &self.private_text());
                let text = serde_json::to_string(&payload).map_err(|error| error.to_string())?;
                if let Err(refusal) = crate::bench::validate_text(&text) {
                    let reason = refusal.detail;
                    return Err(msg!("This session can't be shared: {reason}."));
                }
                let mut share = crate::bench::share(&payload);
                share.log_ready = log_ready;
                serde_json::to_value(share).map_err(|error| error.to_string())?
            }
            Action::BenchSend { repo, at, note } => {
                let payload = self.bench_payload(&repo, at)?;
                crate::bench::send_to_team(&payload, &note)?;
                Value::Bool(true)
            }
            Action::BenchSaveLog { repo, at } => {
                let p = self.project(&repo)?;
                let newest_at = self
                    .saved
                    .play_stats
                    .sessions(&project_key(&p.repo))
                    .last()
                    .map(|r| r.at);
                let path = crate::bench::save_log(
                    &workspace(),
                    &slug(&p.repo),
                    at,
                    newest_at,
                    &self.private_text(),
                )?;
                let _ = reveal(&path);
                Value::String(path.display().to_string())
            }
            Action::BenchCommunity { repo } => {
                let p = self.project(&repo)?;
                let sessions = self.saved.play_stats.sessions(&project_key(&p.repo));
                let last = sessions.last();
                let wanted = crate::bench::Wanted {
                    rt: last.and_then(|r| r.cfg.rt),
                    up: last.and_then(|r| r.cfg.up.clone()),
                    fg: last.and_then(|r| r.cfg.fg),
                    run: last.and_then(|r| r.run.clone()),
                };
                let build = build_identity(&p).or_else(|| last.and_then(|r| r.b.clone()));
                let gpu = self
                    .system
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|s| crate::system::main_gpu(&s.gpus).map(|g| g.name.clone()));
                let ctx = self.ctx.clone();
                let (aggregate, fetching) =
                    crate::bench::aggregate(&workspace().join("bench"), move || {
                        ctx.request_repaint()
                    });
                let mut view = crate::bench::community(
                    aggregate.as_deref(),
                    &crate::bench::project_key(&p.repo, !p.custom),
                    build.as_deref(),
                    gpu.as_deref(),
                    &wanted,
                    std::env::consts::OS,
                );
                view.fetching = fetching;
                serde_json::to_value(view).map_err(|error| error.to_string())?
            }
            Action::StorySaves => {
                let list = crate::story_saves::list()
                    .map_err(|error| msg!("Could not read the save list: {error}"))?;
                json!({
                    "source": crate::story_saves::SOURCE,
                    "page": crate::story_saves::PAGE,
                    "saves": list.iter().map(|(file, name)| json!({ "file": file, "name": name })).collect::<Vec<_>>(),
                })
            }
            Action::StorySaveGet { file } => {
                let name = crate::story_saves::fetch(&file, &workspace())
                    .map_err(|error| msg!("Could not add the save: {error}"))?;
                json!(name)
            }
            Action::Leaderboard => {
                let gpu = self
                    .system
                    .lock()
                    .unwrap()
                    .as_ref()
                    .and_then(|s| crate::system::main_gpu(&s.gpus).cloned());
                let ctx = self.ctx.clone();
                let (aggregate, fetching) =
                    crate::bench::aggregate(&workspace().join("bench"), move || {
                        ctx.request_repaint()
                    });
                let projects: Vec<Project> = self
                    .all_projects()
                    .into_iter()
                    .filter(|p| p.listing.nuked.is_none() && !p.custom)
                    .collect();
                let installed: Vec<bool> =
                    projects.iter().map(|p| self.installed_on_disk(p)).collect();
                let counts_dir = workspace().join("bench");
                let counts = crate::downloads::load(&counts_dir);
                let assessed = crate::portwatch::load(&counts_dir);
                let ctx2 = self.ctx.clone();
                crate::portwatch::refresh(counts_dir.clone(), move || ctx2.request_repaint());
                let ctx = self.ctx.clone();
                crate::downloads::refresh(
                    counts_dir,
                    projects.iter().map(|p| p.repo.clone()).collect(),
                    move || ctx.request_repaint(),
                );
                let entries: Vec<crate::leaderboard::Entry> = projects
                    .iter()
                    .zip(installed.iter())
                    .map(|(p, installed)| crate::leaderboard::Entry {
                        repo: &p.repo,
                        name: &p.name,
                        key: crate::bench::project_key(&p.repo, true),
                        made_for: &p.gpu,
                        listed_fps: p.fps,
                        verified: p.verified,
                        stars: p.listing.stars,
                        commits7d: p.listing.commits7d,
                        downloads: crate::downloads::github_repo(&p.repo)
                            .and_then(|r| counts.get(&r).map(|c| c.total)),
                        assessed: assessed.get(&crate::portwatch::key(&p.repo)).cloned(),
                        installed: *installed,
                    })
                    .collect();
                let model = gpu.as_ref().map(|g| crate::bench::gpu_model(&g.name));
                let tier = model
                    .as_deref()
                    .and_then(|m| aggregate.as_deref().and_then(|a| a.tiers.get(m).cloned()));
                let mut yours: Vec<String> = Vec::new();
                if let Some(t) = &tier {
                    yours.push(t.clone());
                }
                if let Some(m) = &model {
                    yours.push(crate::bench::gpu_class(m));
                }
                let vendor = gpu
                    .as_ref()
                    .map(|g| g.vendor)
                    .unwrap_or(crate::system::Vendor::Nvidia);
                let agg = aggregate.as_deref();
                let mine = crate::leaderboard::board(&entries, agg, vendor, &yours);
                let boards: Vec<crate::leaderboard::Board> = [
                    crate::system::Vendor::Nvidia,
                    crate::system::Vendor::Amd,
                    crate::system::Vendor::Intel,
                ]
                .into_iter()
                .map(|v| crate::leaderboard::board(&entries, agg, v, &[]))
                .collect();
                serde_json::json!({
                    "yours": mine,
                    "boards": boards,
                    "tier": tier,
                    "card": gpu.map(|g| g.name),
                    "generated": agg.and_then(|a| a.generated.clone()),
                    "refreshed": board_refreshed(&workspace().join("bench")),
                    "fetching": fetching,
                })
            }
            Action::SetDiscordPresence { value } => {
                self.saved.discord_presence_off = !value;
                crate::discord::configure(value, &self.saved.discord_show);
                Value::Null
            }
            Action::SetDiscordShow { show } => {
                self.saved.discord_show = crate::discord::Show::from_name(&show).name().to_owned();
                crate::discord::configure(
                    !self.saved.discord_presence_off,
                    &self.saved.discord_show,
                );
                Value::Null
            }
            Action::SetNeverAskShare { value } => {
                self.saved.never_ask_share = value;
                Value::Null
            }
            Action::Acknowledge { id } => {
                let id = known_responsibility(&id).ok_or_else(|| msg!("Unknown warning: {id}"))?;
                if !self.saved.acknowledged.iter().any(|a| a == id) {
                    self.saved.acknowledged.push(id.to_string());
                }
                Value::Null
            }
            Action::TrustProject { repo } => {
                let p = self.project(&repo)?;
                if !self.saved.trusted.contains(&p.repo) {
                    self.saved.trusted.push(p.repo);
                }
                Value::Null
            }
            Action::Fix { repo } => {
                let p = self.project(&repo)?;
                self.start(&ctx, p, Kind::Fix);
                Value::Null
            }
            Action::ClearShaderCache { repo } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, p, Kind::ClearCache);
                Value::Null
            }
            Action::SetShaderHeap { repo } => {
                let p = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, p, Kind::ShaderHeap);
                Value::Null
            }
            Action::FindBuilds { folder } => serde_json::to_value(self.find_builds(&folder)?)
                .map_err(|error| error.to_string())?,
            Action::AdoptBuilds { builds } => {
                let adopted = self.adopt_builds(builds);
                serde_json::to_value(adopted).map_err(|error| error.to_string())?
            }
            Action::Uninstall { repo } => {
                if self.forget_found_program(&repo) {
                    return Ok(Outcome::Value(Value::Null));
                }
                let p = self.project(&repo)?;
                self.keep_brought_build_out(&p.repo);
                self.start(&ctx, p, Kind::Uninstall);
                Value::Null
            }
            Action::StorageScan => Value::Null,
            Action::ClearCache { repo } => {
                let p = self.project(&repo)?;
                self.clear_folder(&p, "cache")?;
                Value::Null
            }
            Action::GetNvidiaFiles => {
                crate::streamline::start(&self.streamline, &ctx, crate::streamline::default_dir());
                Value::Null
            }
            Action::SetFsrDll { path } => {
                let path = path.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
                if let Some(path) = &path {
                    let file = std::path::Path::new(path);
                    if !file.is_file() {
                        return Err(msg!("The upscaler DLL {path} is not a file."));
                    }
                    if !file
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
                    {
                        return Err(msg_str!("The upscaler must be a .dll file.").into());
                    }
                }
                self.saved.fsr_dll = path;
                Value::Null
            }
            Action::SetMacRunner { runner } => {
                self.saved.mac_runner = runner;
                crate::runner::apply(&self.saved.mac_runner);
                Value::Null
            }
            Action::ClearPrevious { repo } => {
                let p = self.project(&repo)?;
                self.clear_folder(&p, "previous")?;
                self.clear_folder(&p, "kept")?;
                Value::Null
            }
            Action::Stop => {
                self.stop_job();
                Value::Null
            }
            Action::RemoveCustom { repo } => {
                if self
                    .builds
                    .get(&repo)
                    .is_some_and(|job| job.lock().unwrap().running)
                {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.builds.0.remove(&ProjectBuilds::key(&repo));
                crate::pad_bridge::remove_placed(
                    &super::workspace(),
                    &super::pad_bridge_roots(&repo),
                );
                self.saved.custom.retain(|q| q.repo != repo);
                mark(&mut self.saved.favorites, &repo, false);
                mark(&mut self.saved.watched, &repo, false);
                if self.saved.selected.as_deref() == Some(repo.as_str()) {
                    self.saved.selected = None;
                }
                Value::Null
            }
            Action::AddRepoLink { link } => {
                let parsed = parse_git_link(&link).ok_or(msg_str!(
                    "Enter an HTTPS or SSH clone link without a password in it."
                ))?;
                let known = crate::homes::first_name(&parsed.repo)
                    .filter(|_| parsed.branch.is_none() && !project_installed(&parsed.repo))
                    .filter(|first| self.project(first).is_ok());
                match known {
                    Some(first) => json!(first),
                    None => {
                        let repo = parsed.repo.clone();
                        self.add_custom(repo.clone(), parsed.branch);
                        json!(repo)
                    }
                }
            }
            Action::AddDownload { link, file, name } => {
                let repo = crate::download::checked(&link)?.to_string();
                if self.job.lock().unwrap().running {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.add_custom(repo.clone(), None);
                if let Some(added) = self.saved.custom.first_mut() {
                    added.download = Some(file.unwrap_or_default());
                    let name: String = name
                        .unwrap_or_default()
                        .chars()
                        .filter(|c| !c.is_control())
                        .take(80)
                        .collect();
                    if !name.trim().is_empty() {
                        added.name = name.trim().to_owned();
                    }
                }
                let p = self.project(&repo)?;
                self.start(&ctx, p, Kind::Install);
                json!(repo)
            }
            Action::ImportBuildZip { path } => {
                self.import_build_zip(&ctx, PathBuf::from(path));
                Value::Null
            }
            Action::DismissImportError => {
                self.job.lock().unwrap().import_error = None;
                Value::Null
            }
            Action::InstallTools => {
                self.start_tools(&ctx);
                Value::Null
            }
            Action::SetGameDir { path } => {
                self.game_dir_chosen(&path);
                self.saved.game_dir = path;
                self.files.clear();
                Value::Null
            }
            Action::DeclineFoundGame { path } => {
                self.decline_found_game(&path);
                Value::Null
            }
            Action::FindGameFiles => {
                self.find_error = None;
                *self.finding.lock().unwrap() = Some(None);
                let (slot, notify) = (self.finding.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let r = search_drives();
                    *slot.lock().unwrap() = Some(Some(r));
                    notify.request_repaint();
                });
                Value::Null
            }
            Action::SetSettings { patch } => {
                if let Some(value) = patch.proxy_url {
                    let value = value.trim();
                    if !value.is_empty() && !crate::proxy::valid(value) {
                        return Err(msg_str!("Enter an HTTP proxy URL with a host and port, such as http://127.0.0.1:7890, without credentials.").into());
                    }
                    self.saved.proxy_url = value.to_string();
                }
                if let Some(v) = patch.warm_before_play {
                    self.saved.warm_before_play = v;
                }
                if let Some(v) = patch.fast_shaders {
                    self.saved.fast_shaders_off = !v;
                }
                if let Some(v) = patch.read_ahead {
                    self.saved.read_ahead_off = !v;
                }
                if let Some(v) = patch.prepare_after_update {
                    self.saved.prepare_after_update = v;
                }
                if let Some(v) = patch.share_reports {
                    self.saved.share_reports = v;
                }
                if let Some(v) = patch.build_from_source {
                    self.saved.build_from_source = v;
                }
                if let Some(v) = patch.play_on_open {
                    self.saved.play_on_open = v;
                }
                if let Some(v) = patch.warm_pipelines {
                    self.saved.warm_pipelines = v;
                }
                if let Some(v) = patch.ingame_bar {
                    self.saved.ingame_bar = v;
                }
                if let Some(v) = patch.start_hold {
                    self.saved.start_hold_off = !v;
                }
                if let Some(v) = patch.play_mode {
                    self.saved.play_mode_off = !v;
                }
                if let Some(v) = patch.quit_on_close {
                    self.saved.quit_on_close = v;
                }
                if let Some(v) = patch.manual_updates {
                    self.saved.manual_updates = v;
                }
                if let Some(v) = patch.quit_hotkey {
                    let Some(keys) = crate::quit_hotkey::Setting::from_text(&v) else {
                        return Err(msg_str!("Those keys can't close the game. Use a function key, or a key with Ctrl or Alt.").into());
                    };
                    self.saved.quit_hotkey = keys;
                    crate::quit_hotkey::set_current(keys);
                }
                if let Some(v) = patch.launch_args {
                    self.saved.launch_args = v;
                }
                if let Some(v) = patch.extra_env {
                    self.saved.extra_env = v;
                }
                Value::Null
            }
            Action::SetDefaultGraphics { graphics } => {
                self.saved.console_chosen = true;
                self.saved.set_default_graphics(graphics);
                Value::Null
            }
            Action::SetProjectGraphics { repo, graphics } => {
                self.project(&repo)?;
                self.launch_mut(&repo).graphics = graphics;
                self.tidy_launch(&repo);
                Value::Null
            }
            Action::SetProjectBranch { repo, value } => {
                self.project(&repo)?;
                let value = value.map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
                if let Some(branch) = &value {
                    if !crate::launcher::valid_branch(branch) {
                        return Err(msg_str!("That is not a branch name.").into());
                    }
                }
                self.saved.branches.retain(|(saved, _)| {
                    crate::launcher::project_key(saved) != crate::launcher::project_key(&repo)
                });
                if let Some(branch) = value {
                    self.saved.branches.push((repo, branch));
                }
                Value::Null
            }
            Action::SetProjectKeepGameSettings { repo, value } => {
                self.project(&repo)?;
                self.launch_mut(&repo).keep_game_settings = value;
                self.tidy_launch(&repo);
                Value::Null
            }
            Action::SetProjectArgs { repo, value } => {
                self.project(&repo)?;
                self.launch_mut(&repo).args = value;
                self.tidy_launch(&repo);
                Value::Null
            }
            Action::ApplyAdvice { repo, id } => {
                self.apply_advice(&repo, &id)?;
                Value::Null
            }
            Action::SetProjectSwitches { repo, value } => {
                self.project(&repo)?;
                let launch = self.launch_mut(&repo);
                if value.is_none() {
                    launch.script_options = None;
                }
                launch.switches = value;
                self.tidy_launch(&repo);
                Value::Null
            }
            Action::SetProjectEngine { repo, native } => {
                self.project(&repo)?;
                self.choose_engine(&repo, native);
                Value::Null
            }
            Action::LarpSettings { repo } => json!(self.larp_settings(&repo)?),
            Action::NeuralRuntime { repo } => json!(self.neural_view(&repo)?),
            Action::GetNeuralRuntime { repo } => {
                self.get_neural(&repo, &ctx)?;
                Value::Null
            }
            Action::StopNeuralRuntime => {
                crate::dlss_nr::stop();
                Value::Null
            }
            Action::RemoveNeuralRuntime { repo } => json!(self.remove_neural(&repo)?),
            Action::Controls { repo } => json!(self.controls_view(&repo)?),
            Action::SetControlsPreset { repo, on } => json!(self.set_controls_preset(&repo, on)?),
            Action::SetControlsSensitivity { repo, value } => {
                json!(self.set_controls_sensitivity(&repo, value)?)
            }
            Action::ResetControls { repo } => json!(self.reset_controls(&repo)?),
            Action::RestoreControls { repo } => json!(self.restore_controls(&repo)?),
            Action::RevealControls { repo } => {
                self.reveal_controls(&repo)?;
                Value::Null
            }
            Action::AutoTune { repo, beauty } => self.auto_tune_view(&repo, beauty)?,
            Action::ApplyAutoTune { repo, beauty } => {
                self.apply_auto_tune(&repo, beauty)?;
                self.get_card_files(&ctx);
                if self.nv_cache_offered(&repo) {
                    let p = self.project(&repo)?;
                    self.start(&ctx, p, Kind::NvCache);
                }
                self.auto_tune_view(&repo, beauty)?
            }
            Action::UndoAutoTune { repo } => self.undo_auto_tune(&repo)?,
            Action::ShareExport {
                repo,
                game,
                dvr,
                look,
                mods,
                cars,
                setup,
                goal,
            } => self.share_export(
                &repo,
                share::Parts { game, dvr, look },
                &mods,
                &cars,
                setup.as_deref(),
                &goal,
            )?,
            Action::ShareSave {
                repo,
                path,
                game,
                dvr,
                look,
                mods,
                cars,
                setup,
                goal,
            } => share::save_code_file(
                &path,
                self.share_export(
                    &repo,
                    share::Parts { game, dvr, look },
                    &mods,
                    &cars,
                    setup.as_deref(),
                    &goal,
                )?,
            )?,
            Action::ShareRead { path } => share::read_code_file(&path)?,
            Action::SharePreview { repo, code } => self.share_preview(&repo, &code)?,
            Action::ShareApply {
                repo,
                code,
                picked,
                mods,
            } => self.share_apply(&repo, &code, &picked, &mods)?,
            Action::ShareSetups { repo } => self.share_setups(&repo),
            Action::ShareSetupSave { repo, name } => self.share_setup_save(&repo, &name)?,
            Action::ShareSetupName { repo, id, name } => {
                self.share_setup_name(&repo, &id, &name)?
            }
            Action::ShareSetupDelete { repo, id } => self.share_setup_delete(&repo, &id)?,
            Action::PerfCheck { repo } => self.perf_check(&repo)?,
            Action::PerfTest { repo, step } => self.perf_test(&repo, step)?,
            Action::FrameFix {
                repo,
                at,
                kind,
                undo,
            } => self.frame_fix(&repo, at, kind, undo)?,
            Action::ShareSetupAdded { repo, id, added } => {
                self.share_setup_added(&repo, &id, &added)?;
                Value::Null
            }
            Action::ShareRestore { repo, id } => self.share_restore(&repo, &id)?,
            Action::ShareModBack { repo, id } => self.share_mod_back(&repo, &id)?,
            Action::OnlineView { repo } => self.online_view(repo.as_deref()),
            Action::OnlineHost {
                repo,
                adapter,
                name,
                password,
            } => self.online_host(&repo, &adapter, &name, &password)?,
            Action::OnlineCheck { repo, text } => self.online_check(&repo, &text)?,
            Action::OnlineJoin { repo, text } => self.online_join(&repo, &text)?,
            Action::OnlineReady { repo } => self.online_ready(&repo)?,
            Action::OnlineFix { repo, ids } => self.online_fix(&repo, &ids, &ctx)?,
            Action::OnlineConfirm { repo, id } => self.online_confirm(&repo, &id, &ctx)?,
            Action::OnlineArm { repo } => self.online_arm(&repo)?,
            Action::OnlineEnd => {
                crate::online::session::end();
                crate::online::session::view()
            }
            Action::OnlinePassword { password } => online::set_password(&password)?,
            Action::OnlineLink { text } => online::set_link(&text)?,
            Action::OnlineDiscordTake => json!({ "secret": crate::online::session::take_join() }),
            Action::OnlineOpenLink => online::open_link()?,
            Action::OnlineDiscordAnswer { user, accept } => {
                crate::online::session::answer(&user, accept);
                Value::Null
            }
            Action::OnlineKnownGood { repo } => self.online_known_good(&repo, &ctx)?,
            Action::OnlineNewest { repo } => self.online_newest(&repo, &ctx)?,
            Action::OnlineDismiss => {
                crate::online::session::clear_last();
                Value::Null
            }
            Action::ShareUndo { repo } => {
                self.undo_settings(&repo)?;
                Value::Null
            }
            Action::PcChecks | Action::PcFix { .. } | Action::FrameTools { .. } => Value::Null,
            Action::SetAutoTune { on } => {
                self.saved.auto_tune_off = !on;
                Value::Null
            }
            Action::SetLarpSetting { repo, key, value } => {
                let launch = self
                    .larp_schema(&repo)
                    .and_then(|defs| defs.into_iter().find(|d| d.key == key && d.launch_only));
                match launch {
                    Some(def) => {
                        let value = value.trim();
                        if value != crate::larp_settings::DEFAULT
                            && !def.choices.iter().any(|c| c == value)
                        {
                            return Err(msg_str!(
                                "That is not a value larp offers for this setting."
                            )
                            .into());
                        }
                        let env = def.env.unwrap_or_default();
                        let text = crate::larp_settings::with_switch(
                            &self.effective_switches(&repo),
                            &env,
                            value,
                        );
                        self.launch_mut(&repo).switches = Some(text);
                        self.tidy_launch(&repo);
                        json!(self.larp_settings(&repo)?)
                    }
                    None => json!(self.set_larp_settings(&repo, &[(key, value)])?),
                }
            }
            Action::SetLarpSettings { repo, values } => {
                json!(self.set_larp_settings(&repo, &values)?)
            }
            Action::ConsolePro { repo } => json!(self.console_pro(&repo)),
            Action::BenchmarkView { .. } => Value::Null,
            Action::BenchmarkStart { repo, request } => {
                let p = self.project(&repo)?;
                if self.job_running().0 || self.larp_game_running(&repo) {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                let ask = self.benchmark_ask(&repo)?;
                crate::virage::check(&request, &ask.choices)?;
                self.start(&ctx, p, Kind::Benchmark(Box::new(request)));
                Value::Null
            }
            Action::BenchmarkPicture { path, bytes } => {
                crate::virage::save_picture(&path, &bytes)?;
                Value::Null
            }
            Action::BenchmarkRemove { id } => {
                crate::virage::remove(&crate::virage::root(), &id)?;
                Value::Null
            }
            Action::SetConsolePro { repo, on } => {
                self.set_console_pro(&repo, on)?;
                json!(self.console_pro(&repo))
            }
            Action::Addons { repo } => json!(self.addons_for(&repo)?),
            Action::AddonSet {
                repo,
                id,
                on,
                confirmed,
            } => {
                self.set_addon(&repo, &id, on, confirmed)?;
                Value::Null
            }
            Action::SetScriptOption {
                repo,
                option,
                enabled,
            } => {
                use script_preset::{set_enabled, HOOKS, PROBE_RAYS, RAY_TRACING};
                self.project(&repo)?;
                let global = self.saved.extra_env.clone();
                let launch = self.launch_mut(&repo);
                let options = launch.script_options.unwrap_or_default();
                let mut switches = launch.switches.clone().unwrap_or(global);
                match option.as_str() {
                    "ray_tracing" => {
                        set_enabled(&mut switches, RAY_TRACING, enabled);
                        if enabled && options.probe_rays {
                            set_enabled(&mut switches, PROBE_RAYS, false);
                        }
                    }
                    "probe_rays" => set_enabled(&mut switches, PROBE_RAYS, enabled),
                    "hooks" => set_enabled(&mut switches, HOOKS, enabled),
                    _ => return Err(msg!("Unknown switch {option}.")),
                }
                launch.switches = Some(switches);
                Value::Null
            }
            Action::SetProjectNotes { repo, notes } => {
                self.project(&repo)?;
                self.launch_mut(&repo).notes = notes;
                self.tidy_launch(&repo);
                Value::Null
            }
            Action::SavePreset {
                repo,
                name,
                include_switches,
            } => {
                let p = self.project(&repo)?;
                let standalone = p.runs_standalone();
                let key = project_key(&repo);
                let (global_args, global_switches) =
                    (self.saved.launch_args.clone(), self.saved.extra_env.clone());
                let launch = self.saved.project_launch.get(&key);
                let inherited_args = if standalone {
                    String::new()
                } else {
                    global_args
                };
                let include_switches = include_switches && !standalone;
                let preset = LaunchPreset {
                    name: name.trim().to_owned(),
                    args: launch
                        .and_then(|l| l.args.clone())
                        .unwrap_or(inherited_args),
                    switches: include_switches.then(|| {
                        launch
                            .and_then(|l| l.switches.clone())
                            .unwrap_or(global_switches)
                    }),
                    script_options: if include_switches {
                        launch.and_then(|l| l.script_options)
                    } else {
                        None
                    },
                    projects: vec![key],
                    repo_script: None,
                };
                let index = presets::store(&mut self.saved.launch_presets, preset)?;
                json!(self.saved.launch_presets[index].name)
            }
            Action::ApplyPreset { repo, name } => {
                let p = self.project(&repo)?;
                let preset = match name {
                    Some(name) => self
                        .saved
                        .launch_presets
                        .iter()
                        .find(|x| x.name == name)
                        .cloned(),
                    None => presets::detected_preset(&p),
                }
                .ok_or(msg_str!("That preset is gone."))?;
                let key = project_key(&repo);
                let launch = self.saved.project_launch.entry(key.clone()).or_default();
                let applied = presets::apply_to_profile(
                    &mut self.saved.launch_presets,
                    launch,
                    &key,
                    preset,
                )?;
                json!(applied)
            }
            Action::DeletePreset { repo, name } => {
                self.saved
                    .launch_presets
                    .retain(|preset| preset.name != name);
                if let Some(launch) = self.saved.project_launch.get_mut(&project_key(&repo)) {
                    if launch.selected_preset.as_deref() == Some(&name) {
                        launch.selected_preset = None;
                    }
                }
                Value::Null
            }
            Action::ImportPresetFile { repo, path } => {
                let imported = presets::import_file(Path::new(&path));
                json!(self.accept_import(&repo, imported)?)
            }
            Action::ImportPresetText { repo, text } => {
                let imported = presets::decode(&text);
                json!(self.accept_import(&repo, imported)?)
            }
            Action::ExportPreset { name, path } => {
                let preset = self
                    .saved
                    .launch_presets
                    .iter()
                    .find(|p| p.name == name)
                    .ok_or(msg_str!("That preset is gone."))?;
                let json = presets::encode(preset)?;
                std::fs::write(&path, json)
                    .map_err(|error| msg!("Could not export the preset: {error}"))?;
                Value::Null
            }
            Action::PresetText { name } => {
                let preset = self
                    .saved
                    .launch_presets
                    .iter()
                    .find(|p| p.name == name)
                    .ok_or(msg_str!("That preset is gone."))?;
                json!(presets::encode(preset)?)
            }
            Action::DetectedPreset { repo } => {
                let p = self.project(&repo)?;
                let key = project_key(&repo);
                let detected = (!p.runs_standalone())
                    .then(|| presets::detected_preset(&p))
                    .flatten()
                    .filter(|candidate| {
                        !self.saved.launch_presets.iter().any(|saved| {
                            saved.repo_script == candidate.repo_script
                                && saved.projects.contains(&key)
                        })
                    });
                json!(detected.map(|d| d.name))
            }
            Action::ChooseInstallDir { path } => {
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.choose_install_dir(crate::places::folder_for(Path::new(path.trim())))?;
                Value::Null
            }
            Action::UseDefaultInstallDir => {
                refuse_while_job(self.job_running().0)?;
                self.choose_install_dir(default_workspace())?;
                Value::Null
            }
            Action::ChooseCacheDir { path } => {
                refuse_while_job(self.job_running().0)?;
                self.choose_cache_dir(PathBuf::from(path.trim()))?;
                Value::Null
            }
            Action::UseDefaultCacheDir => {
                refuse_while_job(self.job_running().0)?;
                self.choose_cache_dir(workspace().join("cache"))?;
                Value::Null
            }
            Action::ChooseSavesDir { path } => {
                refuse_while_job(self.job_running().0)?;
                self.saved.saves_dir = path.trim().to_string();
                set_saves_dir(&self.saved.saves_dir);
                Value::Null
            }
            Action::UseDefaultSavesDir => {
                refuse_while_job(self.job_running().0)?;
                self.saved.saves_dir.clear();
                set_saves_dir("");
                Value::Null
            }
            Action::ConfirmMove { answer } => {
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                if let Some(wait) = self.pending_move.take() {
                    match answer.as_str() {
                        "move" => self.move_all(&wait)?,
                        "keep" => self.switch_homes(&wait),
                        _ => {}
                    }
                }
                Value::Null
            }
            Action::Open { what, repo } => {
                let path = match (what.as_str(), repo.as_deref()) {
                    ("project_folder", Some(repo)) => {
                        let p = self.project(repo)?;
                        if let Some(exe) = dev_program(&p) {
                            reveal(&exe)?;
                            return Ok(Outcome::Value(Value::Null));
                        }
                        p.local_exe
                            .as_deref()
                            .and_then(|exe| Path::new(exe).parent())
                            .map_or_else(|| repo_dir(&p.repo), Path::to_path_buf)
                    }
                    ("build_saves", Some(repo)) => {
                        let p = self.project(repo)?;
                        let data = project_data(&p.repo);
                        saves::active_save_folder(&data)
                            .filter(|folder| folder.is_dir())
                            .unwrap_or(data)
                    }
                    ("backgrounds", _) => crate::backgrounds::folder(),
                    ("workspace", _) => workspace(),
                    ("logs", _) => workspace().join("logs"),
                    ("agent_kit", _) => crate::dev_kit::folder(&workspace()),
                    ("dev_runs", _) => workspace().join("logs").join("devrun"),
                    ("harness", _) => crate::harness::dir(&workspace()),
                    ("cache", _) => cache_root(),
                    ("saves", _) => shared_saves().unwrap_or_else(|| workspace().join("data")),
                    ("mods", _) => crate::mods::folder().ok_or(NO_MODS)?,
                    ("bindings", _) => {
                        let home = crate::mods::victory_home().ok_or(NO_MODS)?;
                        let file = home.join("bindings.ini");
                        if file.is_file() {
                            reveal(&file)?;
                            return Ok(Outcome::Value(Value::Null));
                        }
                        home
                    }
                    ("update", _) => match &self.updater.state {
                        updater::State::Downloaded(update) => update
                            .path
                            .parent()
                            .map(Path::to_path_buf)
                            .ok_or(msg_str!("No update folder."))?,
                        _ => return Err(msg_str!("No update has been downloaded.").into()),
                    },
                    _ => return Err(msg!("Nothing to open for {what}.")),
                };
                let _ = std::fs::create_dir_all(&path);
                match repo.as_deref().and_then(|repo| self.project(repo).ok()) {
                    Some(p) if what == "project_folder" => match p.local_exe.as_deref() {
                        Some(exe) if Path::new(exe).is_file() => reveal(Path::new(exe))?,
                        _ => open_folder(&path)?,
                    },
                    _ => open_folder(&path)?,
                }
                Value::Null
            }
            Action::ExportLog { path, repo } => {
                std::fs::write(&path, self.whole_log(repo.as_deref()))
                    .map_err(|error| msg!("Could not export the log: {error}"))?;
                Value::Null
            }
            Action::CheckUpdate => {
                self.updater.check(&ctx);
                Value::Null
            }
            Action::DownloadUpdate => {
                self.updater.download(&ctx);
                Value::Null
            }
            Action::UpdateNow if !updater::SELF_UPDATE => {
                let page = match &self.updater.release {
                    Some(release) => format!("{}/tag/{}", updater::RELEASES, release.tag_name),
                    None => format!("{}/latest", updater::RELEASES),
                };
                open_link(&page)?;
                Value::Null
            }
            Action::UpdateNow => {
                match &self.updater.state {
                    updater::State::Available(_)
                    | updater::State::Failed(_)
                    | updater::State::Limited(_)
                        if self.updater.release.is_some() =>
                    {
                        self.updater.download(&ctx)
                    }
                    updater::State::Downloading | updater::State::Downloaded(_) => {}
                    _ => return Err(msg_str!("No update is ready.").into()),
                }
                return Ok(Outcome::OpenUpdateScreen);
            }
            Action::LeaveUpdate => return Ok(Outcome::CloseUpdateScreen),
            Action::DismissSettingsNotice => {
                crate::settings_store::forget_set_aside();
                Value::Null
            }
            Action::DismissBroughtOver => {
                self.saved.brought_over = None;
                Value::Null
            }
            Action::RestartToUpdate => {
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish first.").into());
                }
                let updater::State::Downloaded(update) = &self.updater.state else {
                    return Err(msg_str!("No update is ready.").into());
                };
                match self.updater.verdict_for(update) {
                    updater::Verdict::Install => {}
                    updater::Verdict::Newer => {
                        self.updater.check_and_download(&ctx);
                        return Err(msg_str!("A newer update came out: DVR is downloading it now. Press Update again when it is ready.").into());
                    }
                    updater::Verdict::Pulled => {
                        self.updater.check(&ctx);
                        return Err(msg_str!("This update was taken off the releases page, so it was not installed. DVR is checking which release is current now.").into());
                    }
                    updater::Verdict::Unknown => {
                        self.updater.ask_latest(&ctx, std::time::Duration::ZERO);
                        return Err(msg_str!("DVR is checking that this update is still the newest release. Press Update again in a few seconds.").into());
                    }
                    updater::Verdict::NoAnswer => {
                        self.updater.ask_latest(&ctx, std::time::Duration::ZERO);
                        return Err(msg_str!("DVR could not check that this update is still the newest release, so it was not installed. Check the internet connection, then press Update again.").into());
                    }
                }
                match updater::restart_with(update, false) {
                    Ok(()) => return Ok(Outcome::Exit),
                    Err(error) => {
                        self.updater.restart_error = Some(error.clone());
                        return Err(error);
                    }
                }
            }
            Action::SavesList { repo } => {
                let p = self.project(&repo)?;
                saves_list(&p)
            }
            Action::Checkpoint { name, source } => {
                let root = workspace().join("checkpoints");
                saves::checkpoint(&root, &name, Path::new(&source))
                    .map_err(|error| msg!("Could not save the checkpoint: {error}"))?;
                Value::Null
            }
            Action::ImportSaveZip { path } => {
                let root = workspace().join("checkpoints");
                let (name, _) = save_zip::import(&root, Path::new(&path))
                    .map_err(|error| msg!("Could not import the save: {error}"))?;
                json!(name)
            }
            Action::SaveWgsScan { repo, folder } => {
                let p = self.project(&repo)?;
                save_import::scan(&p.repo, Path::new(&folder))?
            }
            Action::SaveWgsImport {
                repo,
                folder,
                names,
                at,
            } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                save_import::import(&p.repo, Path::new(&folder), &names, at)?
            }
            Action::SaveTransferScan { repo, folder } => {
                let p = self.project(&repo)?;
                let extra = self.story_places(&p.repo);
                save_import::transfer_scan(&p.repo, folder.as_deref().map(Path::new), extra)?
            }
            Action::SaveTransferImport { repo, path, at } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                save_import::transfer_import(&p.repo, Path::new(&path), at)?
            }
            Action::Achievements => {
                let mut files: Vec<PathBuf> = self
                    .all_projects()
                    .iter()
                    .filter(|p| project_installed(&p.repo) || self.found_program_of(p).is_some())
                    .map(|p| crate::achievements::file_in(&project_data(&p.repo)))
                    .collect();
                if let Some(local) = std::env::var_os("LOCALAPPDATA") {
                    let own = PathBuf::from(local).join("larp");
                    files.push(crate::achievements::file_in(&own));
                    files.push(crate::achievements::file_in(&own.join("data")));
                }
                files.sort();
                files.dedup();
                let (sources, reached) = crate::achievements::read(&files);
                json!({ "sources": sources, "reached": reached })
            }
            Action::SaveSlots { repo } => {
                let p = self.project(&repo)?;
                save_import::slots(&p.repo)?
            }
            Action::SaveRename {
                repo,
                slot,
                name,
                at,
            } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                save_import::rename(&p.repo, &slot, &name, at)?
            }
            Action::SavePicture { repo, slot } => {
                let p = self.project(&repo)?;
                save_import::picture(&p.repo, &slot)?
            }
            Action::SaveBackups { repo } => {
                let p = self.project(&repo)?;
                save_import::backups(&p.repo)
            }
            Action::CopyStory { repo } => {
                let p = self.project(&repo)?;
                save_guard::copy_now(&p)?
            }
            Action::BackUpStory { repo } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                save_guard::back_up_now(&p)?
            }
            Action::Stories { repo } => {
                let p = self.project(&repo)?;
                let root = save_import::stories_root(&p.repo);
                json!({
                    "stories": crate::stories::list(&root),
                    "open": crate::stories::open_story(&root),
                    "coop": self.coop_mods(&p.repo),
                })
            }
            Action::StoryCreate {
                repo,
                name,
                from,
                source,
            } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                let root = save_import::stories_root(&p.repo);
                let here = self.story_here(&p);
                let mine = saves::resolve_story(&project_data(&p.repo), false).data;
                let start = match (from.as_str(), source.as_deref()) {
                    ("mine", _) => {
                        save_import::no_story_open(&p.repo)?;
                        crate::stories::Start::Mine(&mine)
                    }
                    ("fresh", _) => crate::stories::Start::Fresh,
                    ("story", Some(id)) => crate::stories::Start::Copy(id),
                    _ => return Err(format!("There is no story start called {from}.")),
                };
                json!(crate::stories::create(&root, &name, start, &here).map_err(story_error)?)
            }
            Action::StoryRename { repo, id, name } => {
                let p = self.project(&repo)?;
                let root = save_import::stories_root(&p.repo);
                json!(crate::stories::rename(&root, &id, &name).map_err(story_error)?)
            }
            Action::StoryDelete { repo, id } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                let root = save_import::stories_root(&p.repo);
                crate::stories::remove(&root, &id, &workspace().join("deleted-saves"))
                    .map_err(story_error)?;
                Value::Null
            }
            Action::StoryExport {
                repo,
                id,
                name,
                path,
            } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                let root = save_import::stories_root(&p.repo);
                let here = self.story_here(&p);
                let mine = saves::resolve_story(&project_data(&p.repo), false).data;
                let pick = match id.as_deref() {
                    Some(id) => crate::stories::Pick::Story(id),
                    None => {
                        save_import::no_story_open(&p.repo)?;
                        crate::stories::Pick::Mine(&mine)
                    }
                };
                let mut path = PathBuf::from(path);
                if path
                    .extension()
                    .is_none_or(|ext| ext != crate::stories::EXTENSION)
                {
                    path.set_extension(crate::stories::EXTENSION);
                }
                crate::stories::export(&root, pick, &name, &here, &path).map_err(story_error)?;
                json!(path.display().to_string())
            }
            Action::StoryPreview { repo, path } => {
                let p = self.project(&repo)?;
                json!(crate::stories::preview(
                    Path::new(&path),
                    &self.story_here(&p)
                ))
            }
            Action::StoryImport { repo, path, name } => {
                let p = self.project(&repo)?;
                let root = save_import::stories_root(&p.repo);
                let here = self.story_here(&p);
                json!(
                    crate::stories::import(&root, Path::new(&path), &name, &here)
                        .map_err(story_error)?
                )
            }
            Action::ChangeWithoutCopy { repo, change } => {
                let p = self.project(&repo)?;
                let (next, change) = match change.as_str() {
                    "update" => (Action::Install { repo, place: None }, "update"),
                    "rollback" => (Action::Rollback { repo }, "rollback"),
                    "uninstall" => (Action::Uninstall { repo }, "uninstall"),
                    _ => return Err(format!("There is no build change called {change}.")),
                };
                save_guard::allow_once(&p.repo, change);
                let started = self.act(next);
                if started.is_err() {
                    save_guard::take_once(&p.repo, change);
                }
                return started;
            }
            Action::DismissStoryNotice { id } => {
                save_guard::dismiss(id);
                Value::Null
            }
            Action::SwitchGuide { repo } => {
                let p = self.project(&repo)?;
                let vram_gb = self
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
                    .or_else(crate::system::card_vram_now);
                let roots = [repo_dir(&p.repo), target_dir(&p.repo)];
                json!(crate::switch_guide::for_build(&roots, vram_gb))
            }
            Action::SaveRestore { repo, id, at } => {
                let p = self.project(&repo)?;
                refuse_while_job(self.job_running().0)?;
                save_import::restore(&p.repo, &id, at)?
            }
            Action::ModAdd { path } => {
                let folder = crate::mods::folder().ok_or(NO_MODS)?;
                json!(crate::mods::add(&folder, Path::new(&path))?)
            }
            Action::ModSetOn { entry, on } => {
                let folder = crate::mods::folder().ok_or(NO_MODS)?;
                crate::mods::set_on(&folder, &entry, on)?;
                Value::Null
            }
            Action::ModRemove { entry } => {
                let folder = crate::mods::folder().ok_or(NO_MODS)?;
                crate::mods::remove(&folder, &entry)?;
                Value::Null
            }
            Action::ReshadeCheck { again } => {
                self.reshade_check(again);
                Value::Null
            }
            Action::ReshadeInstall { repo } => {
                self.reshade_install(&repo)?;
                Value::Null
            }
            Action::ReshadeSetOn { repo, on } => {
                self.reshade_set_on(&repo, on)?;
                Value::Null
            }
            Action::ReshadeRemove { repo } => {
                self.reshade_remove(&repo)?;
                Value::Null
            }
            Action::ReshadeAdopt { repo } => {
                self.reshade_adopt(&repo)?;
                Value::Null
            }
            Action::ReshadePackage { repo, name, on } => {
                self.reshade_set_package(&repo, &name, on)?;
                Value::Null
            }
            Action::ReshadeLook { repo, look } => {
                self.reshade_set_look(&repo, &look)?;
                Value::Null
            }
            Action::ReshadeTune { repo, id, value } => {
                self.reshade_tune(&repo, &id, value)?;
                Value::Null
            }
            Action::ReshadePerformance { repo, on } => {
                self.reshade_performance(&repo, on)?;
                Value::Null
            }
            Action::ReshadeRepair { repo } => {
                self.reshade_repair(&repo)?;
                Value::Null
            }
            Action::ViceMods { refresh } => {
                let ctx = self.ctx.clone();
                let status = crate::vicemods_status::cached();
                let builds = self.vicemods_build_views(status.as_deref());
                let view = crate::vice_mods::view(refresh, builds, status.as_deref(), move || {
                    ctx.request_repaint()
                });
                serde_json::to_value(view).map_err(|error| error.to_string())?
            }
            Action::ViceModsInstall => {
                let ctx = self.ctx.clone();
                crate::vice_mods::install(
                    &workspace().join("downloads").join("vice-mods"),
                    move || ctx.request_repaint(),
                )?;
                Value::Null
            }
            Action::ViceModsOpen => {
                crate::vice_mods::open_app()?;
                Value::Null
            }
            Action::ViceModsVaultFree => Value::Null,
            Action::ViceModsVaultOpen => {
                crate::win_vault::open_manager()?;
                Value::Null
            }
            Action::ViceModsInstallMod { owner, slug } => {
                let ctx = self.ctx.clone();
                json!(crate::vice_mods::install_mod(
                    &owner,
                    &slug,
                    &workspace().join("downloads").join("vice-mods"),
                    move || ctx.request_repaint(),
                )?)
            }
            Action::ViceModsSend { link } => {
                self.send_vicemods_link(&link)?;
                Value::Null
            }
            Action::ViceModsPreset { repo, preset } => {
                self.set_vicemods_preset(&repo, preset)?;
                Value::Null
            }
            Action::ViceModsFolder { repo } => {
                let path = self.vicemods_folder(&repo)?;
                open_folder(&path)?;
                Value::Null
            }
            Action::ExportSave { source, path } => {
                let destination = PathBuf::from(path);
                let destination = if destination.extension().is_none() {
                    destination.with_extension("zip")
                } else {
                    destination
                };
                save_zip::export(Path::new(&source), &destination)
                    .map_err(|error| msg!("Could not export the save: {error}"))?;
                json!(destination.display().to_string())
            }
            Action::AcceptNotice => {
                self.saved.notice_accepted = NOTICE_VERSION;
                Value::Null
            }
            Action::SetLanguage { language } => {
                if let Some(tag) = &language {
                    let locale = crate::i18n::Locale::from_tag(tag)
                        .ok_or_else(|| msg!("Unknown language: {tag}"))?;
                    self.saved.language = Some(locale.tag().to_owned());
                } else {
                    self.saved.language = None;
                }
                self.apply_language();
                Value::Null
            }
            Action::SetSystemLanguages { languages } => {
                self.system_languages = languages.into_iter().take(16).collect();
                self.apply_language();
                Value::Null
            }
            Action::DeleteSave { path } => {
                saves::delete_save(&workspace(), shared_saves().as_deref(), Path::new(&path))
                    .map_err(|error| msg!("Could not delete the save: {error}"))?;
                Value::Null
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    pub(crate) fn apply_language(&self) {
        crate::i18n::set_current(crate::i18n::resolve(
            self.saved.language.as_deref(),
            &self.system_languages,
        ));
    }

    fn clear_folder(&self, p: &Project, part: &str) -> Result<(), String> {
        if self.job_running().0 {
            return Err(msg_str!("Wait until the current job finishes.").into());
        }
        let base = super::move_files::port_base(&p.repo);
        let root = if part == "cache" {
            super::move_files::cache_home(&p.repo)
        } else {
            base.join(part)
        };
        let dir = root.join(slug(&p.repo));
        let inside = if part == "cache" {
            crate::shader_cache::is_inside(&root, &dir)
        } else {
            crate::storage::may_clear(&base, &dir)
        };
        if !inside {
            return Err(msg_str!("That folder is outside the install folder.").into());
        }
        if !dir.exists() {
            return Ok(());
        }
        remove_tree_forcibly(&dir, &|_: String| {})
            .map_err(|error| msg!("Could not clear it: {error}"))
    }

    fn agent_runner_allowed(&self) -> Result<(), String> {
        if self.saved.developer() && self.saved.agent_access && self.saved.agent_runner_on {
            Ok(())
        } else {
            Err(msg_str!(
                "The agent runner needs Developer mode, agent access and its own switch on."
            )
            .into())
        }
    }

    pub(crate) fn private_text(&self) -> Vec<String> {
        crate::report::private_text(&workspace(), self.saved.chosen_dirs())
    }

    pub(super) fn project(&self, repo: &str) -> Result<Project, String> {
        self.all_projects()
            .into_iter()
            .find(|p| p.repo == repo)
            .ok_or_else(|| msg_str!("That project is no longer in the list.").to_owned())
    }

    fn larp_settings_file(&self, repo: &str) -> Result<PathBuf, String> {
        let p = self.project(repo)?;
        saves::active_data(&project_data(&p.repo))
            .map(|data| data.join(crate::larp_settings::FILE))
            .map_err(|error| msg!("Could not find the game's settings: {error}"))
    }

    fn cars_in_use(&self, repo: &str, port: &crate::dvr_mod_install::Port) -> bool {
        self.larp_game_running(repo)
            || std::iter::once(port.exe_dir())
                .chain(port.dir(crate::dvr_mod_recipes::Dest::Root))
                .any(|dir| crate::platform::programs_running_under(&dir))
    }

    pub(super) fn larp_game_running(&self, repo: &str) -> bool {
        self.project_job(repo).is_some_and(|job| {
            let job = job.lock().unwrap();
            job.running && job.stage == "Playing"
        }) || game_running_from(&slug(repo))
    }

    fn larp_schema(&self, repo: &str) -> Option<Vec<crate::larp_schema::Def>> {
        let exe = self.project(repo).ok().as_ref().and_then(dev_program);
        let source = crate::larp_schema::for_repo(&repo_dir(repo));
        if let Some(exe) = exe.as_deref().filter(|exe| {
            crate::launch_profile::for_program(exe).is_some_and(|profile| profile.id == "mandy")
        }) {
            let defs = source.unwrap_or_else(|| crate::larp_schema::mandy_for(exe));
            return Some(crate::larp_settings::read_by(exe, defs));
        }
        let defs = source?;
        Some(match exe {
            Some(exe) => crate::larp_settings::with_read_by(&exe, defs),
            None => defs,
        })
    }

    fn larp_settings(&self, repo: &str) -> Result<crate::larp_settings::View, String> {
        let path = self.larp_settings_file(repo)?;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(msg!("Could not read the game's settings: {error}")),
        };
        let running = self.larp_game_running(repo);
        Ok(match self.larp_schema(repo) {
            Some(defs) => crate::larp_settings::view_from(
                text.as_deref(),
                running,
                &defs,
                &self.effective_switches(repo),
            ),
            None => crate::larp_settings::view_for(
                text.as_deref(),
                running,
                dev_program(&self.project(repo)?).as_deref(),
            ),
        })
    }

    fn console_pro(&self, repo: &str) -> Value {
        let pro = super::project_state(repo).join(PRO_MARK).is_file()
            && self
                .larp_settings_file(repo)
                .ok()
                .and_then(|path| std::fs::read_to_string(path).ok())
                .is_some_and(|text| crate::console_pro::is_pro(&text));
        json!({ "pro": pro })
    }

    fn set_console_pro(&self, repo: &str, on: bool) -> Result<(), String> {
        if self.larp_game_running(repo) {
            return Err(msg_str!(
                "Close the game first: its own menu saves the settings it started with, which would undo this change."
            )
            .into());
        }
        let mark = super::project_state(repo).join(PRO_MARK);
        if !on && !mark.is_file() {
            return Ok(());
        }
        let marked = |on: bool| -> Result<(), String> {
            if on {
                if let Some(dir) = mark.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
                }
                std::fs::write(&mark, "1").map_err(|e| e.to_string())
            } else {
                let _ = std::fs::remove_file(&mark);
                Ok(())
            }
        };
        let path = self.larp_settings_file(repo)?;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && !on => return marked(false),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(msg_str!(
                    "The game's settings appear after its first start. Play once, then change them here."
                )
                .into())
            }
            Err(error) => return Err(msg!("Could not read the game's settings: {error}")),
        };
        let defs = self.larp_schema(repo);
        let changed = crate::console_pro::apply(&text, on, self.has_nvidia_card(), defs.as_deref());
        if changed == text {
            return marked(on);
        }
        let changed = match self.project(repo).ok().and_then(|p| project_exe(&p).ok()) {
            Some(exe) if crate::larp_settings::reads_old_names(&exe) => {
                crate::larp_settings::old_spelling(&changed)
            }
            _ => changed,
        };
        crate::larp_settings::write(&path, &changed)
            .map_err(|error| msg!("Could not save the game's settings: {error}"))?;
        if on {
            for (key, _) in crate::console_pro::PRO {
                crate::auto_tune::mark_mine(&path, key);
            }
            crate::auto_tune::mark_mine(&path, "ray_reconstruction");
            crate::auto_tune::mark_mine(&path, "reflex");
        }
        marked(on)
    }

    fn set_larp_settings(
        &self,
        repo: &str,
        values: &[(String, String)],
    ) -> Result<crate::larp_settings::View, String> {
        if self.larp_game_running(repo) {
            return Err(msg_str!(
                "Close the game first: its own menu saves the settings it started with, which would undo this change."
            )
            .into());
        }
        let path = self.larp_settings_file(repo)?;
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(msg_str!(
                    "The game's settings appear after its first start. Play once, then change them here."
                )
                .into())
            }
            Err(error) => return Err(msg!("Could not read the game's settings: {error}")),
        };
        let defs = self.larp_schema(repo);
        let changed = values
            .iter()
            .try_fold(text, |text, (key, value)| match &defs {
                Some(defs) => crate::larp_settings::change_from(&text, key, value, defs),
                None => crate::larp_settings::change(&text, key, value),
            })
            .map_err(|_| {
                msg_str!("That is not a value larp offers for this setting.").to_owned()
            })?;
        let changed = match self.project(repo).ok().and_then(|p| project_exe(&p).ok()) {
            Some(exe) if crate::larp_settings::reads_old_names(&exe) => {
                crate::larp_settings::old_spelling(&changed)
            }
            _ => changed,
        };
        crate::larp_settings::write(&path, &changed)
            .map_err(|error| msg!("Could not save the game's settings: {error}"))?;
        for (key, _) in values {
            crate::auto_tune::mark_mine(&path, key);
        }
        Ok(match &defs {
            Some(defs) => crate::larp_settings::view_from(
                Some(&changed),
                false,
                defs,
                &self.effective_switches(repo),
            ),
            None => crate::larp_settings::view(Some(&changed), false),
        })
    }

    fn addons_for(&self, repo: &str) -> Result<Vec<AddonView>, String> {
        let p = self.project(repo)?;
        let dir = repo_dir(&p.repo);
        let launch = self.saved.project_launch.get(&project_key(repo));
        let (catalog, _) = addons::catalog(&workspace().join("add-ons"));
        Ok(catalog
            .into_iter()
            .map(|addon| AddonView {
                on: launch.is_some_and(|launch| launch.addons.contains_key(&addon.id)),
                fits: addons::fits(&dir, &addon),
                name: localize(&addon.name),
                summary: localize(&addon.summary),
                warning: localize(&addon.warning),
                source: addon.source.repo.clone(),
                source_url: addons::source_page(&addon, None),
                guide_url: addon
                    .guide
                    .as_deref()
                    .and_then(|guide| addons::source_page(&addon, Some(guide))),
                base: addon.patches.as_ref().and_then(|p| p.base.clone()),
                switches: addon
                    .switches
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect(),
                id: addon.id,
            })
            .collect())
    }

    fn set_addon(&mut self, repo: &str, id: &str, on: bool, confirmed: bool) -> Result<(), String> {
        if self.job_running().0 {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        let p = self.project(repo)?;
        let dir = repo_dir(&p.repo);
        let key = project_key(repo);
        let turned_on = self
            .saved
            .project_launch
            .get(&key)
            .is_some_and(|launch| launch.addons.contains_key(id));
        if on {
            if turned_on {
                return Ok(());
            }
            let (catalog, _) = addons::catalog(&workspace().join("add-ons"));
            let addon = catalog
                .into_iter()
                .find(|a| a.id == id)
                .ok_or_else(|| msg!("There is no add-on {id}."))?;
            if !confirmed {
                let warning = &addon.warning;
                return Err(msg!("{warning} Confirm to turn it on."));
            }
            if !dir.join(".git").is_dir() {
                return Err(msg_str!("Install the project first.").into());
            }
            let source =
                addons::fetch_source(&addon, &workspace().join("add-on-sources").join(id))?;
            let mut applied = addons::apply(&dir, &addon, &source)?;
            let switches = self.effective_switches(repo);
            let args = self.effective_args(repo);
            let words: Vec<&str> = args.split_whitespace().collect();
            applied.added_args = addon
                .args
                .iter()
                .filter(|arg| !words.contains(&arg.as_str()))
                .cloned()
                .collect();
            applied.prior = addon
                .switches
                .keys()
                .map(|key| (key.clone(), addons::switch_value(&switches, key)))
                .collect();
            let new_switches = addons::with_switches(&switches, &addon.switches, true);
            let new_args = addons::with_args(&args, &applied.added_args, true);
            let launch = self.launch_mut(repo);
            launch.switches = Some(new_switches);
            if !applied.added_args.is_empty() {
                launch.args = Some(new_args);
            }
            launch.addons.insert(id.to_string(), applied);
        } else {
            if !turned_on {
                return Ok(());
            }
            let applied = self
                .launch_mut(repo)
                .addons
                .get(id)
                .cloned()
                .unwrap_or_default();
            addons::remove(&dir, &applied)?;
            let switches = self.effective_switches(repo);
            let args = self.effective_args(repo);
            let new_switches = addons::restore_switches(&switches, &applied.prior);
            let new_args = addons::with_args(&args, &applied.added_args, false);
            let launch = self.launch_mut(repo);
            launch.switches = Some(new_switches);
            if !applied.added_args.is_empty() {
                launch.args = Some(new_args);
            }
            launch.addons.remove(id);
            self.tidy_launch(repo);
        }
        Ok(())
    }

    pub(crate) fn nvidia_compiler_runs_out(&self) -> bool {
        let system = self.system.lock().unwrap();
        system.as_ref().is_some_and(|system| {
            crate::system::main_gpu(&system.gpus).is_some_and(|gpu| {
                let driver = system
                    .driver_of(&gpu.name)
                    .and_then(|version| crate::pc_checks::nvidia_version(&version));
                gpu.vendor == crate::system::Vendor::Nvidia
                    && crate::shadow_files::compiler_runs_out(&gpu.name, driver)
            })
        })
    }

    pub(crate) fn nvidia_driver(&self) -> Option<String> {
        let system = self.system.lock().unwrap();
        let system = system.as_ref()?;
        let gpu = system
            .gpus
            .iter()
            .find(|g| g.vendor == crate::system::Vendor::Nvidia)?;
        system.driver_of(&gpu.name).filter(|v| !v.is_empty())
    }

    pub(crate) fn ram_gb(&self) -> Option<f64> {
        self.system.lock().unwrap().as_ref()?.ram_gb
    }

    pub(crate) fn main_card_driver(&self) -> Option<(crate::system::Vendor, String)> {
        let system = self.system.lock().unwrap();
        let system = system.as_ref()?;
        let gpu = system.gpus.first()?;
        if !matches!(
            gpu.vendor,
            crate::system::Vendor::Amd | crate::system::Vendor::Intel
        ) {
            return None;
        }
        system
            .driver_of(&gpu.name)
            .filter(|v| !v.trim().is_empty())
            .map(|v| (gpu.vendor, v))
    }

    pub(crate) fn old_driver_port(&self) -> Option<String> {
        self.all_projects()
            .into_iter()
            .filter(|p| super::project_installed(&p.repo))
            .filter_map(|p| {
                let path = super::project_state(&p.repo).join("last-run.txt");
                let when = std::fs::metadata(&path).and_then(|m| m.modified()).ok()?;
                let log = std::fs::read_to_string(&path).ok()?;
                log.lines()
                    .any(crate::pc_checks::names_old_driver)
                    .then(|| (when, p.name.clone()))
            })
            .max_by_key(|(when, _)| *when)
            .map(|(_, name)| name)
    }

    pub(crate) fn bench_payload(
        &self,
        repo: &str,
        at: u64,
    ) -> Result<crate::bench::Payload, String> {
        let p = self.project(repo)?;
        let sessions = self.saved.play_stats.sessions(&project_key(&p.repo));
        let record = sessions
            .into_iter()
            .find(|r| r.at == at)
            .ok_or(msg_str!("That session is no longer recorded."))?;
        let (session, pc) = crate::bench::from_record(&record).ok_or(msg_str!(
            "This session's build was not recorded, so it cannot be shared."
        ))?;
        let key = crate::bench::project_key(&p.repo, !p.custom);
        let payload = crate::bench::payload(&session, &pc, &key, false, &self.private_text());
        let text = serde_json::to_string(&payload).map_err(|error| error.to_string())?;
        if let Err(refusal) = crate::bench::validate_text(&text) {
            let reason = refusal.detail;
            return Err(msg!("This session can't be shared: {reason}."));
        }
        Ok(payload)
    }

    pub(crate) fn has_nvidia_card(&self) -> bool {
        let scanned = self.system.lock().unwrap().as_ref().is_some_and(|system| {
            system
                .gpus
                .iter()
                .any(|g| g.vendor == crate::system::Vendor::Nvidia)
        });
        scanned
            || crate::platform::cards()
                .iter()
                .any(|card| card.vendor_id == 0x10de)
    }

    pub(crate) fn tune_facts(&self) -> crate::auto_tune::Facts {
        let guard = self.system.lock().unwrap();
        let mut system = guard.clone().unwrap_or_default();
        drop(guard);
        if crate::system::main_gpu(&system.gpus).is_none_or(|g| g.vram_gb.is_none()) {
            let found: Vec<(String, u32, u64)> = crate::platform::cards()
                .into_iter()
                .map(|card| (card.name, card.vendor_id, card.memory))
                .collect();
            crate::system::merge_cards(&mut system.gpus, &found);
            crate::system::sort_main_first(&mut system.gpus);
        }
        if system.cpu_cores.is_none() {
            system.cpu_cores = std::thread::available_parallelism()
                .ok()
                .and_then(|n| u32::try_from(n.get()).ok());
        }
        let system = &system;
        let gpu = crate::system::main_gpu(&system.gpus);
        crate::auto_tune::Facts {
            vendor: gpu.map(|g| g.vendor),
            gpu: gpu.map(|g| g.name.clone()).unwrap_or_default(),
            vram_gb: self
                .saved
                .spec_vram_gb
                .or_else(|| gpu.and_then(|g| g.vram_gb))
                .unwrap_or(0.0),
            threads: system.cpu_cores.unwrap_or(0),
            ram_gb: system
                .ram_gb
                .or_else(|| {
                    crate::platform::physical_memory()
                        .and_then(|(total, _)| crate::system::ram_gb(total as f64))
                })
                .unwrap_or(0.0),
            mfg_unlocker: false,
            int8_frame_generation: false,
            hags_on: None,
            display: system
                .hardware
                .screen
                .as_ref()
                .map(|screen| (screen.width, screen.height)),
            hz: system.hardware.screen.as_ref().and_then(|screen| screen.hz),
            nvidia_driver: gpu
                .filter(|g| g.vendor == crate::system::Vendor::Nvidia)
                .and_then(|g| system.driver_of(&g.name))
                .and_then(|v| crate::pc_checks::nvidia_version(&v)),
            collapse_fix: None,
            driver_bug_seen: false,
        }
    }

    pub(crate) fn frame_tools_ask(
        &self,
        repo: &str,
    ) -> Option<(std::path::PathBuf, Vec<(String, String)>)> {
        let exe = dev_program(&self.project(repo).ok()?)?;
        let profile = crate::launch_profile::for_program(&exe)?;
        if profile.id != "mandy" || !cfg!(windows) {
            return None;
        }
        let own = crate::port_settings::own(&exe)?;
        let game = PathBuf::from(self.saved.game_dir.trim());
        Some((exe, own.launch(&game, None).env))
    }

    pub(crate) fn benchmark_ask(&self, repo: &str) -> Result<BenchmarkAsk, String> {
        let p = self.project(repo)?;
        let exe = dev_program(&p);
        let profile = exe.as_deref().and_then(crate::launch_profile::for_program);
        let (Some(exe), Some(profile), true) = (exe, profile, cfg!(windows)) else {
            return Err(msg_str!(
                "The benchmark runs on Windows, on an installed port of the LARP family."
            )
            .into());
        };
        let defs = self
            .larp_schema(repo)
            .unwrap_or_else(crate::larp_settings::static_defs);
        let ini = self
            .larp_settings_file(repo)
            .ok()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        let game = PathBuf::from(self.saved.game_dir.trim());
        let vram_gb = Some(self.tune_facts().vram_gb).filter(|gb| *gb > 0.0);
        let own = crate::port_settings::own(&exe).map(|own| own.launch(&game, vram_gb));
        let series_s = own.as_ref().map_or_else(
            || self.saved.graphics_for(&p.repo).series_s,
            |own| own.series_s,
        );
        let env = own.map(|own| own.env).unwrap_or_default();
        Ok(BenchmarkAsk {
            repo: p.repo.clone(),
            active: self.project_job(&p.repo).is_some_and(|job| {
                let job = job.lock().unwrap();
                job.running && job.benchmark
            }),
            choices: crate::virage::choices(&defs),
            now: crate::virage::now_values(profile.prefix, &env, series_s, &ini),
        })
    }

    fn port_own(&self, repo: &str) -> Result<Option<crate::port_settings::Own>, String> {
        let p = self.project(repo)?;
        Ok(dev_program(&p)
            .as_deref()
            .and_then(crate::port_settings::own))
    }

    fn tune_inputs(&self, repo: &str) -> Result<TuneInputs, String> {
        let p = self.project(repo)?;
        let mut facts = self.tune_facts();
        let exe = dev_program(&p);
        facts.mfg_unlocker = exe
            .as_deref()
            .and_then(std::path::Path::parent)
            .is_some_and(|dir| dir.join("mfg").join("MFGUnlocker.dll").is_file());
        facts.int8_frame_generation = crate::auto_tune::int8_frame_generation(
            &self.effective_switches(repo),
            crate::dvr_kits::by_id("dlssInt8").is_some_and(crate::dvr_kits::found),
        );
        facts.hags_on = crate::dvr_runtimes::hags_on();
        facts.driver_bug_seen =
            std::fs::read_to_string(super::project_state(&p.repo).join("last-run.txt"))
                .is_ok_and(|log| crate::auto_tune::shows_driver_bug(&log));
        let profile = exe.as_deref().and_then(crate::launch_profile::for_program);
        let larp = profile.is_some();
        facts.collapse_fix = exe
            .as_deref()
            .filter(|_| profile.is_some_and(|profile| profile.collapse_fix.is_some()))
            .map(crate::launch_profile::knows_collapse_fix);
        let version = exe
            .as_deref()
            .and_then(std::path::Path::parent)
            .into_iter()
            .flat_map(|bin| {
                [
                    bin.to_path_buf(),
                    bin.parent()
                        .map(std::path::Path::to_path_buf)
                        .unwrap_or_default(),
                ]
            })
            .find_map(|dir| std::fs::read_to_string(dir.join("BUILD.txt")).ok())
            .and_then(|text| crate::auto_tune::larpcity_version(&text));
        let defs = self
            .larp_schema(repo)
            .unwrap_or_else(crate::larp_settings::static_defs);
        let defs = match exe.as_deref().filter(|_| larp) {
            Some(exe) => crate::larp_settings::read_by(exe, defs),
            None => defs,
        };
        let own = exe.as_deref().and_then(crate::port_settings::own);
        Ok(TuneInputs {
            facts,
            defs,
            path: self.larp_settings_file(repo).ok(),
            larp,
            version,
            own,
        })
    }

    fn auto_tune_view(&self, repo: &str, beauty: bool) -> Result<Value, String> {
        let TuneInputs {
            facts,
            defs,
            path,
            larp,
            version,
            own,
        } = self.tune_inputs(repo)?;
        let text = path
            .as_deref()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .unwrap_or_default();
        let now = |key: &str| {
            own.as_ref()
                .and_then(|own| own.tune_value(key))
                .unwrap_or_else(|| crate::larp_settings::current(&text, key))
        };
        let measured = crate::auto_tune::read_measured(&crate::auto_tune::measured_path(
            &workspace(),
            &slug(repo),
        ));
        let hdr = crate::platform::hdr_on();
        let own_table = !beauty
            && own
                .as_ref()
                .is_some_and(crate::port_settings::Own::follows_own_table);
        let mut picks = if beauty {
            crate::auto_tune::beauty_tuned(&facts, &defs, hdr, measured.as_ref(), &now)
        } else {
            crate::auto_tune::tuned(&facts, &defs, measured.as_ref(), &now)
        };
        if let Some(own) = own.as_ref().filter(|_| own_table) {
            picks.retain(|pick| !own.owns(&pick.key));
        }
        let look = if beauty {
            crate::auto_tune::look_hint(hdr, &picks, &now)
        } else {
            None
        };
        let mut changes: Vec<Value> = crate::auto_tune::changes(&picks, &now)
            .into_iter()
            .map(|(pick, from)| json!({ "key": pick.key, "from": from, "to": pick.value, "why": pick.why }))
            .collect();
        if let Some(own) = own.as_ref() {
            let port = if own_table {
                own.recommended(&machine(&facts, measured.as_ref()))
            } else {
                own.tuning(&machine(&facts, measured.as_ref()))
            };
            changes.extend(port.into_iter().map(
                |(key, from, to)| json!({ "key": key, "from": from, "to": to, "why": "portRule" }),
            ));
        }
        let console_auto = !self.saved.console_chosen
            && self
                .saved
                .project_launch
                .get(&project_key(repo))
                .is_none_or(|launch| launch.graphics.is_none());
        let undo = path.as_deref().is_some_and(|path| {
            crate::auto_tune::has_backup(path)
                || Self::budget_mark(Some(path)).is_some_and(|mark| mark.is_file())
        }) || own
            .as_ref()
            .is_some_and(crate::port_settings::Own::has_backup)
            || share::kept(repo);
        let series_s = match &own {
            Some(_) if own_table => None,
            Some(own) => crate::auto_tune::series_s_measured(&facts, measured.as_ref())
                .filter(|s| own.series_s() != Some(*s)),
            None if console_auto => crate::auto_tune::series_s_measured(&facts, measured.as_ref()),
            None => None,
        };
        Ok(json!({
            "on": !self.saved.auto_tune_off,
            "applies": larp,
            "gpu": facts.gpu,
            "vram_gb": facts.vram_gb,
            "ram_gb": facts.ram_gb,
            "threads": facts.threads,
            "display": facts.display,
            "series_s": series_s,
            "series_s_why": series_s.and(crate::auto_tune::console_why_measured(&facts, measured.as_ref())),
            "own_settings": own.as_ref().map(crate::port_settings::Own::launcher),
            "changes": changes,
            "advice": crate::auto_tune::advice(&facts, version, measured.as_ref(), &now),
            "measured": measured,
            "undo": undo,
            "hags_off": facts.hags_on == Some(false),
            "budget_forced": self.saved.graphics_for(repo).runtime.stream_budget,
            "beauty": beauty,
            "hdr": hdr,
            "fits": crate::auto_tune::fits(&facts, hdr),
            "look": look,
            "files": self.card_files_view(),
            "nvidia_cache": self.nv_cache_offered(repo),
        }))
    }

    fn nv_cache_offered(&self, repo: &str) -> bool {
        let hardware = self.hardware();
        hardware.windows
            && hardware
                .gpus
                .iter()
                .any(|(vendor, _)| *vendor == Some("nvidia"))
            && crate::nv_heap::driver_present()
            && self.tune_inputs(repo).is_ok_and(|inputs| inputs.larp)
    }

    fn runtime_ports(&self) -> Vec<std::path::PathBuf> {
        self.all_projects()
            .iter()
            .filter(|p| project_installed(&p.repo))
            .filter_map(dev_program)
            .filter_map(|exe| exe.parent().map(std::path::Path::to_path_buf))
            .collect()
    }

    pub(super) fn runtime_log(&self) -> crate::dvr_runtimes::Log {
        let job = self.job.clone();
        std::sync::Arc::new(move |line: String| {
            job.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .log
                .push(line)
        })
    }

    fn streamline_missing() -> bool {
        crate::streamline::missing(
            &crate::streamline::default_dir(),
            &crate::streamline::needed(true, true),
        )
        .is_some()
    }

    fn get_card_files(&self, ctx: &Ctx) {
        let hardware = self.hardware();
        if !hardware.windows {
            return;
        }
        let kits: Vec<&'static crate::dvr_kits::Kit> = crate::dvr_kits::for_card(&hardware.gpus)
            .into_iter()
            .filter(|kit| !crate::dvr_kits::found(kit))
            .collect();
        if !kits.is_empty() {
            let ports = self.runtime_ports();
            let log = self.runtime_log();
            for kit in kits {
                let _ = crate::dvr_runtimes::start_install(kit.id, ports.clone(), ctx, log.clone());
            }
        }
        if crate::dvr_kits::rtx(&hardware.gpus) && Self::streamline_missing() {
            crate::streamline::start(&self.streamline, ctx, crate::streamline::default_dir());
        }
    }

    fn card_files_view(&self) -> Vec<Value> {
        let hardware = self.hardware();
        if !hardware.windows {
            return Vec::new();
        }
        let state = |ready: bool, getting: bool, failed: bool| {
            if ready {
                "ready"
            } else if getting {
                "getting"
            } else if failed {
                "failed"
            } else {
                "missing"
            }
        };
        let mut files: Vec<Value> = Vec::new();
        if crate::dvr_kits::rtx(&hardware.gpus) {
            let busy = self.streamline.lock().unwrap().busy;
            files.push(json!({
                "id": "streamline",
                "name": "NVIDIA Streamline",
                "state": state(!Self::streamline_missing(), busy, false),
            }));
        }
        for kit in crate::dvr_kits::for_card(&hardware.gpus) {
            let install = crate::dvr_runtimes::install_state(kit.id);
            files.push(json!({
                "id": kit.id,
                "name": kit.name,
                "state": state(
                    crate::dvr_kits::found(kit),
                    matches!(install, Some(crate::dvr_runtimes::Install::Running)),
                    matches!(install, Some(crate::dvr_runtimes::Install::Failed { .. })),
                ),
            }));
        }
        files
    }

    pub(crate) fn dlss_guard_for(&self, repo: &str) -> Option<crate::auto_tune::Guard> {
        if self.saved.auto_tune_off || self.larp_game_running(repo) {
            return None;
        }
        let TuneInputs {
            facts,
            defs,
            path,
            larp,
            ..
        } = self.tune_inputs(repo).ok()?;
        Some(crate::auto_tune::Guard {
            facts,
            defs,
            path: path.filter(|_| larp)?,
        })
    }

    pub(crate) fn frame_rate_once(&self, repo: &str) -> Option<String> {
        if self.saved.graphics_for(repo).runtime.frame_rate.is_some()
            || self.larp_game_running(repo)
        {
            return None;
        }
        let TuneInputs {
            defs,
            path,
            larp,
            own,
            ..
        } = self.tune_inputs(repo).ok()?;
        if own.is_some_and(|own| own.follows_own_table()) {
            return None;
        }
        let path = path.filter(|_| larp)?;
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let changed = crate::larp_settings::sixty_when_unset(&text, &defs)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).ok()?;
        }
        crate::larp_settings::write(&path, &changed).ok()?;
        Some("Frame rate: the game's own settings had no frame-rate cap, so DVR set 60 there once. The game's F10 menu changes it, and DVR keeps what you choose.".to_owned())
    }

    fn budget_mark(path: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
        Some(path?.with_file_name("dvr-budget-was-on.txt"))
    }

    fn apply_auto_tune(&mut self, repo: &str, beauty: bool) -> Result<Value, String> {
        refuse_while_job(self.job_running().0)?;
        if self.larp_game_running(repo) {
            return Err(msg!(
                "Close the game first: it rewrites its settings while it runs."
            ));
        }
        let TuneInputs {
            facts,
            defs,
            path,
            larp,
            own,
            ..
        } = self.tune_inputs(repo)?;
        let path = path
            .filter(|_| larp)
            .ok_or_else(|| msg!("This port has no game settings file for DVR to change."))?;
        let existing = match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("Could not read {}: {error}", path.display())),
        };
        let text = existing.clone().unwrap_or_default();
        let now = |key: &str| {
            own.as_ref()
                .and_then(|own| own.tune_value(key))
                .unwrap_or_else(|| crate::larp_settings::current(&text, key))
        };
        let measured_path = crate::auto_tune::measured_path(&workspace(), &slug(repo));
        let measured = crate::auto_tune::read_measured(&measured_path);
        let wanted = if beauty {
            crate::auto_tune::beauty_tuned(
                &facts,
                &defs,
                crate::platform::hdr_on(),
                measured.as_ref(),
                &now,
            )
        } else {
            crate::auto_tune::tuned(&facts, &defs, measured.as_ref(), &now)
        };
        let mut picks: Vec<crate::auto_tune::Pick> = crate::auto_tune::changes(&wanted, &now)
            .into_iter()
            .map(|(pick, _)| pick)
            .collect();
        if let Some(own) = own.as_ref() {
            let own_table = !beauty && own.follows_own_table();
            let mut changes: Vec<(&str, String)> = Vec::new();
            if own_table {
                picks.retain(|pick| !own.owns(&pick.key));
                changes.extend(
                    own.recommended(&machine(&facts, measured.as_ref()))
                        .into_iter()
                        .map(|(key, _, to)| (key, to)),
                );
            } else {
                picks.retain(|pick| match own.tuned_to(&pick.key, &pick.value) {
                    Some(change) => {
                        changes.push(change);
                        false
                    }
                    None => !own.owns(&pick.key),
                });
                if let Some(change) = crate::auto_tune::series_s_measured(&facts, measured.as_ref())
                    .and_then(|series_s| own.console_change(series_s))
                {
                    changes.push(change);
                }
                changes.extend(
                    own.tuning(&machine(&facts, measured.as_ref()))
                        .into_iter()
                        .map(|(key, _, to)| (key, to)),
                );
            }
            if !changes.is_empty() {
                own.keep_backup().map_err(|e| e.to_string())?;
                for (key, value) in changes {
                    own.save(key, &value)?;
                }
            }
        }
        let mut graphics = self.saved.graphics_for(repo);
        if graphics.runtime.stream_budget {
            graphics.runtime.stream_budget = false;
            self.launch_mut(repo).graphics = Some(graphics);
            if let Some(mark) = Self::budget_mark(Some(&path)) {
                if let Some(dir) = mark.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::write(mark, "on\n");
            }
        }
        if !picks.is_empty() {
            let mut record = crate::auto_tune::read_record(&path);
            let (changed, _) = crate::auto_tune::apply_all(&text, &picks, &mut record, &defs);
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            crate::auto_tune::keep_backup(&path, existing.as_deref()).map_err(|e| e.to_string())?;
            crate::larp_settings::write(&path, &changed).map_err(|e| e.to_string())?;
            crate::auto_tune::write_record(&path, &record).map_err(|e| e.to_string())?;
        }
        if let Some(mut measured) = measured.filter(crate::auto_tune::takes_a_step) {
            measured.stepped = true;
            crate::auto_tune::write_measured(&measured_path, &measured);
        }
        self.saved.auto_tune_off = false;
        self.auto_tune_view(repo, beauty)
    }

    fn undo_auto_tune(&mut self, repo: &str) -> Result<Value, String> {
        self.undo_settings(repo)?;
        self.auto_tune_view(repo, false)
    }

    pub(super) fn undo_settings(&mut self, repo: &str) -> Result<(), String> {
        refuse_while_job(self.job_running().0)?;
        if self.larp_game_running(repo) {
            return Err(msg!(
                "Close the game first: it rewrites its settings while it runs."
            ));
        }
        let inputs = self.tune_inputs(repo)?;
        let shared = self.restore_shared(repo)?;
        let mark = Self::budget_mark(inputs.path.as_deref()).filter(|mark| mark.is_file());
        if let Some(mark) = mark.as_ref() {
            let mut graphics = self.saved.graphics_for(repo);
            graphics.runtime.stream_budget = true;
            self.launch_mut(repo).graphics = Some(graphics);
            let _ = std::fs::remove_file(mark);
        }
        let restored = match inputs.path.as_deref() {
            Some(path) => crate::auto_tune::restore_backup(path).map_err(|e| e.to_string())?,
            None => false,
        };
        let own = match inputs.own {
            Some(own) => own.restore_backup().map_err(|e| e.to_string())?,
            None => false,
        };
        if !(restored || own || shared) && mark.is_none() {
            return Err(msg!(
                "There is nothing to undo: DVR has not changed these settings."
            ));
        }
        Ok(())
    }

    pub(crate) fn hardware(&self) -> crate::known_problems::Hardware {
        self.system
            .lock()
            .unwrap()
            .as_ref()
            .map(|system| crate::known_problems::Hardware::from_system(system, cfg!(windows)))
            .unwrap_or_default()
    }

    fn apply_advice(&mut self, repo: &str, id: &str) -> Result<(), String> {
        refuse_while_job(self.job_running().0)?;
        self.project(repo)?;
        let manifest = crate::known_problems::shipped()?;
        let effective = self.effective_switches(repo);
        let entry =
            crate::known_problems::advice_for(&manifest, repo, &self.hardware(), &effective)
                .into_iter()
                .find(|entry| entry.id == id)
                .ok_or_else(|| msg!("That setting does not apply to this PC any more."))?;
        let Some(advice) = &entry.advice else {
            return Err(msg!("That setting does not apply to this PC any more."));
        };
        let text = with_advice_switch(&effective, &advice.switch)?;
        self.launch_mut(repo).switches = Some(text);
        Ok(())
    }

    pub(super) fn effective_switches(&self, repo: &str) -> String {
        self.saved
            .project_launch
            .get(&project_key(repo))
            .and_then(|launch| launch.switches.clone())
            .unwrap_or_else(|| self.saved.extra_env.clone())
    }

    fn effective_args(&self, repo: &str) -> String {
        self.saved
            .project_launch
            .get(&project_key(repo))
            .and_then(|launch| launch.args.clone())
            .unwrap_or_else(|| self.saved.launch_args.clone())
    }

    pub(super) fn launch_mut(&mut self, repo: &str) -> &mut ProjectLaunch {
        self.saved
            .project_launch
            .entry(project_key(repo))
            .or_default()
    }

    fn with_native_options(
        &self,
        repo: &str,
        own: &crate::port_settings::Own,
    ) -> crate::port_settings::View {
        let mut view = own.view();
        let native = self
            .saved
            .project_launch
            .get(&project_key(repo))
            .is_some_and(|launch| launch.native_engine);
        if native && view.launcher == TEQUILA {
            let amd = self.gpu_vendor() == Some("amd");
            view.fields
                .extend(crate::tequila_native::view(&own.path, amd));
        }
        view
    }

    fn choose_engine(&mut self, repo: &str, native: bool) {
        let typed = crate::native_engine::without_typed(&self.effective_switches(repo));
        let launch = self.launch_mut(repo);
        launch.native_engine = native;
        if let Some(rest) = typed {
            launch.switches = Some(rest);
        }
        self.tidy_launch(repo);
    }

    pub(super) fn tidy_launch(&mut self, repo: &str) {
        let key = project_key(repo);
        if self.saved.project_launch.get(&key).is_some_and(|launch| {
            launch.args.is_none()
                && launch.switches.is_none()
                && launch.graphics.is_none()
                && launch.notes.is_empty()
                && launch.addons.is_empty()
                && !launch.keep_game_settings
                && !launch.controls_preset
                && !launch.native_engine
                && !launch.has_confirmed_preset()
        }) {
            self.saved.project_launch.remove(&key);
        }
    }

    fn program_args(&self, repo: &str) -> Vec<String> {
        self.saved
            .project_launch
            .get(&project_key(repo))
            .and_then(|launch| launch.args.as_deref())
            .map(split_args)
            .unwrap_or_default()
    }

    fn continue_play(&mut self, p: &Project) -> Value {
        let program_args = self.program_args(&p.repo);
        if !asks_for_save(p, &program_args) {
            let ctx = self.ctx.clone();
            self.start(&ctx, p.clone(), Kind::Play(saves::LaunchSave::Continue));
            json!({ "next": "started" })
        } else {
            save_step(self.coop_mods(&p.repo))
        }
    }

    fn coop_mods(&self, repo: &str) -> Vec<Value> {
        self.dvr_port(repo)
            .ok()
            .flatten()
            .map(|port| crate::dvr_mod_engine::coop_mods(&port))
            .unwrap_or_default()
            .into_iter()
            .map(|(id, name)| json!({ "id": id, "name": name }))
            .collect()
    }

    fn story_here(&self, p: &Project) -> crate::stories::Here {
        use crate::dvr_mod_install::Family;
        let family = dev_program(p)
            .and_then(|exe| Family::of(&exe))
            .map_or("", |family| match family {
                Family::Larp => "larp",
                Family::Vodka => "vodka",
                Family::Mandy => "mandy",
                Family::Victory => "victory",
                Family::Darner => "darner",
            });
        crate::stories::Here {
            family: family.to_owned(),
            port: p.name.clone(),
            build: installed_version(&p.repo).unwrap_or_default(),
            game: crate::stories::game_build(Path::new(self.saved.game_dir.trim())),
        }
    }

    fn accept_import(
        &mut self,
        repo: &str,
        imported: Result<LaunchPreset, String>,
    ) -> Result<String, String> {
        let mut preset = imported?;
        preset.projects = vec![project_key(repo)];
        preset.repo_script = None;
        let index = presets::store(&mut self.saved.launch_presets, preset)?;
        Ok(self.saved.launch_presets[index].name.clone())
    }

    pub(crate) fn should_queue(&self, p: &Project) -> bool {
        if !self.job.lock().unwrap().running && !may_compile(p) {
            return false;
        }
        if self.bulk.as_ref().is_some_and(super::bulk::Bulk::running) {
            return true;
        }
        let key = ProjectBuilds::key(&p.repo);
        self.builds.0.iter().any(|(other, job)| {
            other != &key && {
                let job = job.lock().unwrap();
                job.running
                    && job
                        .repo
                        .as_deref()
                        .and_then(|repo| self.project(repo).ok())
                        .is_none_or(|other| may_compile(&other))
            }
        })
    }

    pub(crate) fn start_install(&mut self, p: Project) -> Result<(), String> {
        install_allowed(&self.saved, &p)?;
        if let Some(why) = self.offline_port(&p.repo) {
            return Err(why);
        }
        if self.job.lock().unwrap().running
            || self
                .builds
                .get(&p.repo)
                .is_some_and(|job| job.lock().unwrap().running)
        {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        self.drop_missing_program(&p.repo);
        let ctx = self.ctx.clone();
        self.start(&ctx, p, Kind::Install);
        Ok(())
    }

    fn stop_job(&self) {
        stop_play(&self.job);
    }

    fn add_custom(&mut self, repo: String, branch: Option<String>) {
        let name = repo
            .rsplit_once('#')
            .map_or(repo.as_str(), |(_, folder)| folder)
            .split('/')
            .next_back()
            .unwrap_or(&repo)
            .trim_end_matches(".git")
            .to_string();
        self.saved.custom.retain(|p| p.repo != repo);
        self.saved.custom.insert(
            0,
            Project {
                name,
                repo: repo.clone(),
                branch,
                gpu: Vec::new(),
                fps: None,
                render: None,
                verified: false,
                summary: String::new(),
                custom: true,
                local_exe: None,
                archive_exe: None,
                download: None,
                highlights: Vec::new(),
                blockers: Vec::new(),
                listing: Default::default(),
            },
        );
        self.saved.selected = Some(repo);
    }
}

const RESPONSIBILITY_IDS: [&str; 5] = [
    "import-repo",
    "agent-access",
    "agent-patch",
    "dev-mode",
    "agent-auto-approve",
];

fn known_responsibility(id: &str) -> Option<&'static str> {
    RESPONSIBILITY_IDS
        .iter()
        .copied()
        .find(|known| *known == id)
}

fn open_link(url: &str) -> Result<(), String> {
    if !plain_link(url) {
        return Err(msg_str!("Only https links can be opened from the launcher.").into());
    }
    crate::platform::open_url(url)
}

fn plain_link(url: &str) -> bool {
    url.len() <= 2048
        && url.starts_with("https://")
        && url.len() > "https://".len()
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

#[cfg(test)]
mod open_link_tests {
    use super::plain_link;

    #[test]
    fn only_plain_https_links_open() {
        assert!(plain_link("https://vicemods6.com/mods/maksim-mods/menyoo"));
        assert!(plain_link("https://github.com/boykopovar/AnyPS5"));
        assert!(!plain_link("http://example.com"));
        assert!(!plain_link("https://"));
        assert!(!plain_link("https://a b"));
        assert!(!plain_link("https://a\tb"));
        assert!(!plain_link("file:///C:/Windows"));
        assert!(!plain_link("vicemods://play"));
        assert!(!plain_link(&format!("https://{}", "a".repeat(2048))));
    }
}

const NO_MODS: &str = msg_str!("Mods are loaded on Windows only: this PC has no mods folder.");

fn open_folder(path: &Path) -> Result<(), String> {
    crate::platform::open_folder(path)
}

fn reveal(path: &Path) -> Result<(), String> {
    crate::platform::reveal(path)
}

fn saves_list(project: &Project) -> Value {
    let ws = workspace();
    let data = ws.join("data");
    let project_data = project_data(&project.repo);
    let checkpoint_root = ws.join("checkpoints");
    let current = saves::save_folder(&project_data);
    let continue_folder = saves::active_save_folder(&project_data);
    let fresh_folder = project_data.join("profiles");
    let option =
        |title: String, detail: &str, kind: &str, path: Option<&Path>, source: Option<&Path>| {
            let folder = match kind {
                "continue" => continue_folder.clone(),
                "fresh" => Some(fresh_folder.clone()),
                _ => path.or(source).map(Path::to_path_buf),
            };
            json!({
                "title": title,
                "detail": localize(detail),
                "kind": kind,
                "path": path.map(|p| p.display().to_string()),
                "source": source.map(|p| p.display().to_string()),
                "folder": folder.map(|p| p.display().to_string()),
            })
        };
    let mut this_build = vec![
        option(
            localize(msg_str!("Continue")),
            msg_str!("Use this build's active save."),
            "continue",
            None,
            current.as_deref(),
        ),
        option(
            localize(msg_str!("Start fresh")),
            msg_str!("Begin a new game in a separate save profile."),
            "fresh",
            None,
            None,
        ),
    ];
    for (name, path) in saves::previous_saves(&project_data) {
        this_build.push(option(
            localize(&name),
            msg_str!("Starts from a copy of an earlier save."),
            "copy",
            Some(&path),
            Some(&path),
        ));
    }
    let mut other_builds = Vec::new();
    for entry in std::fs::read_dir(&data).into_iter().flatten().flatten() {
        if entry.path() != project_data {
            if let Some(path) = saves::save_folder(&entry.path()) {
                let name = entry.file_name().to_string_lossy().replacen('_', "/", 1);
                other_builds.push((name, path));
            }
        }
    }
    other_builds.sort();
    let mut favorites = Vec::new();
    for entry in std::fs::read_dir(&checkpoint_root)
        .into_iter()
        .flatten()
        .flatten()
    {
        let filename = entry.file_name();
        if let Some(name) = filename
            .to_str()
            .and_then(|name| name.strip_prefix("Checkpoint - "))
        {
            if entry.path().is_dir() {
                favorites.push((name.to_owned(), entry.path()));
            }
        }
    }
    favorites.sort();
    json!({
        "has_current": current.is_some(),
        "this_build": this_build,
        "other_builds": other_builds.iter().map(|(n, p)| option(n.clone(), msg_str!("Copies this build's active save."), "copy", Some(p), Some(p))).collect::<Vec<_>>(),
        "favorites": favorites.iter().map(|(n, p)| option(n.clone(), msg_str!("Starts from a copy of this checkpoint."), "copy", Some(p), None)).collect::<Vec<_>>(),
    })
}

fn save_step(coop: Vec<Value>) -> Value {
    if coop.is_empty() {
        json!({ "next": "saves" })
    } else {
        json!({ "next": "story", "coop": coop })
    }
}

fn story_error(error: std::io::Error) -> String {
    let reason = crate::save_fs::plain(&error);
    msg!("The story could not be changed: {reason}")
}

fn refuse_while_job(running: bool) -> Result<(), String> {
    if running {
        Err(msg!("Wait for the current job to finish."))
    } else {
        Ok(())
    }
}

fn with_advice_switch(current: &str, switch: &str) -> Result<String, String> {
    let (name, value) = switch
        .split_once('=')
        .ok_or_else(|| msg!("The advice switch is not NAME=value."))?;
    let mut pairs = std::collections::BTreeMap::new();
    pairs.insert(name.to_string(), value.to_string());
    Ok(addons::with_switches(current, &pairs, true))
}

#[derive(Serialize)]
struct AddonView {
    id: String,
    name: String,
    summary: String,
    warning: String,
    source: String,
    source_url: Option<String>,
    guide_url: Option<String>,
    base: Option<String>,
    switches: Vec<String>,
    on: bool,
    fits: Option<bool>,
}

pub(crate) struct BenchmarkAsk {
    repo: String,
    active: bool,
    pub(super) choices: crate::virage::Choices,
    now: std::collections::BTreeMap<String, String>,
}

impl BenchmarkAsk {
    pub(crate) fn view(self) -> crate::virage::Overview {
        crate::virage::overview(&self.repo, self.active, self.choices, self.now)
    }
}

const SECOND_PRESS: std::time::Duration = std::time::Duration::from_millis(1500);

pub(super) fn stop_play(job: &Arc<Mutex<Job>>) {
    let (pid, repo, copies, asked) = {
        let mut j = job.lock().unwrap();
        j.stopped = true;
        let asked = j.pid.and(j.closing_since);
        if asked.is_some_and(|at| at.elapsed() < SECOND_PRESS) {
            return;
        }
        if j.pid.is_some() && asked.is_none() {
            j.closing_since = Some(std::time::Instant::now());
        }
        (j.pid, j.repo.clone(), j.copies.clone(), asked.is_some())
    };
    if let Some(repo) = &repo {
        crate::git_locks::stop_for(repo);
    }
    let Some(pid) = pid else { return };
    if asked {
        crate::platform::end_program(pid);
        return;
    }
    crate::ingame_bar::mark_stopping();
    let through_runner = job.lock().unwrap().through_runner;
    let job = job.clone();
    std::thread::spawn(move || {
        if let Some(copies) = copies {
            copies.before_closing();
        }
        crate::platform::stop_program(pid);
        if let (true, Some(runner)) = (through_runner, crate::runner::current()) {
            std::thread::sleep(std::time::Duration::from_secs(10));
            if job.lock().unwrap().pid == Some(pid) {
                runner.end_all();
            }
        }
    });
}

#[cfg(test)]
mod story_step_tests {
    use super::save_step;
    use serde_json::json;

    #[test]
    fn play_asks_which_story_only_when_an_online_or_co_op_mod_is_on() {
        assert_eq!(save_step(Vec::new()), json!({ "next": "saves" }));
        let coop = vec![
            json!({ "id": "sixm", "name": "SixM" }),
            json!({ "id": "lib-github-com-tadikwa-twinport", "name": "TwinPort" }),
        ];
        assert_eq!(
            save_step(coop.clone()),
            json!({ "next": "story", "coop": coop })
        );
    }
}

#[cfg(test)]
mod advice_tests {
    use super::{refuse_while_job, with_advice_switch};

    #[test]
    fn apply_writes_only_the_one_switch() {
        let current = "VICTORY_A=0\nVICTORY_B=1";
        assert_eq!(
            with_advice_switch(current, "VICTORY_INPLACE=1").unwrap(),
            "VICTORY_A=0\nVICTORY_B=1\nVICTORY_INPLACE=1"
        );
        assert_eq!(
            with_advice_switch(current, "VICTORY_A=1").unwrap(),
            "VICTORY_B=1\nVICTORY_A=1"
        );
        assert_eq!(
            with_advice_switch("", "VICTORY_X=2").unwrap(),
            "VICTORY_X=2"
        );
        assert!(with_advice_switch(current, "VICTORY_A").is_err());
    }

    #[test]
    fn apply_is_refused_while_a_job_runs() {
        assert!(refuse_while_job(true).is_err());
        assert!(refuse_while_job(false).is_ok());
    }
}

#[cfg(test)]
mod responsibility_tests {
    use super::known_responsibility;

    #[test]
    fn only_the_fixed_warning_ids_are_accepted() {
        assert_eq!(known_responsibility("import-repo"), Some("import-repo"));
        assert_eq!(known_responsibility("agent-access"), Some("agent-access"));
        assert_eq!(known_responsibility("agent-patch"), Some("agent-patch"));
        assert_eq!(known_responsibility(""), None);
        assert_eq!(known_responsibility("Import-Repo"), None);
        assert_eq!(known_responsibility("import-repo "), None);
        assert_eq!(known_responsibility("../settings"), None);
    }
}

fn install_allowed(saved: &Saved, p: &Project) -> Result<(), String> {
    if p.listing.nuked.is_some() {
        return Err(msg!(
            "This project was taken down, so it cannot be installed or updated. An installed copy can still be played."
        ));
    }
    let on = saved
        .project_launch
        .get(&project_key(&p.repo))
        .map(|launch| launch.addons.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    if !on.is_empty() {
        let addons = on.join(", ");
        return Err(msg!(
            "Turn off {addons} before updating this project: an update resets its code, and the add-on's patches would be lost."
        ));
    }
    Ok(())
}

fn board_refreshed(dir: &std::path::Path) -> Option<u64> {
    [
        "downloads.json",
        "portwatch.json",
        "portwatch-community.json",
        "aggregate.meta.json",
    ]
    .iter()
    .filter_map(|f| {
        std::fs::metadata(dir.join(f))
            .and_then(|m| m.modified())
            .ok()
    })
    .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
    .map(|d| d.as_millis() as u64)
    .max()
}

fn machine(
    facts: &crate::auto_tune::Facts,
    measured: Option<&crate::auto_tune::Measured>,
) -> crate::whiskey::Machine {
    crate::whiskey::Machine {
        busy: measured.and_then(|m| m.busy),
        vram_gb: facts.vram_gb,
        ram_gb: facts.ram_gb,
        amd: facts.vendor == Some(crate::system::Vendor::Amd) || crate::release::amd_card(),
        nvidia: facts.vendor == Some(crate::system::Vendor::Nvidia),
    }
}
