export type OutputResolution = "Default" | "P720" | "P936" | "P1080" | "P1440" | "P2160" | "Screen"

export type MemorySaver = "Normal" | "Light" | "VeryLight"

export interface Graphics {
  series_s: boolean
  render_scale: number
  fix_8gb: boolean
  bright_shadows: boolean
  fullscreen: boolean
  output: OutputResolution
  memory: MemorySaver
  runtime: RuntimeOptions
}

export interface RuntimeOptions {
  dlss_model: DlssModel | null
  fsr_auto_exposure: boolean
  smooth_shaders: boolean
  frame_rate: number | null
  stream_budget: boolean
  skip_intro: boolean
  controls: RuntimeControls
}

export type DlssModel = "J" | "K" | "L" | "M"

export interface LarpSettingsView {
  exists: boolean
  running: boolean
  options: LarpOption[]
  from_source: boolean
}

export type ControlsFamily = "larp" | "vodka" | "tequila" | "mandy" | "darner" | "victory" | "victory_native" | "revictory" | "unknown"

export type ControlsKind = "file" | "switches" | "built_in" | "unknown"

export interface ControlsView {
  family: ControlsFamily
  kind: ControlsKind
  installed: boolean
  preset: boolean
  file: string | null
  exists: boolean
  restorable: boolean
  sensitivity: number | null
  own: string[]
  taken: string | null
  running: boolean
  live: boolean
}

export interface LarpOption {
  key: string
  section: "picture" | "untested"
  choices: string[]
  value: string
  label?: string
  about?: string
  launch: boolean
}

export interface PcCheck {
  id: "driver" | "amdDriver" | "intelDriver" | "hags" | "remappers" | "overlays" | "pagefile" | "space"
  status: "ok" | "warn" | "info"
  value: string | null
  port?: string | null
  fix?: "pagefile" | "hags"
}

export interface AutoTuneAdvice {
  key: string
  value: string | null
}

export interface AutoTuneView {
  applies: boolean
  gpu: string
  vram_gb: number
  ram_gb: number
  threads: number
  display: [number, number] | null
  changes: number
  undo: boolean
  hdr: boolean | null
  fits: GraphicsFit[]
}

export type GoalId = "picture" | "balanced" | "performance"
export type GoalWord = "fits" | "edge" | "no" | "unknown"
export type GoalReasonId = "cardFits" | "cardRoom" | "cardLighter" | "cardFull" | "cardUnknown" | "consoleX" | "radeonX" | "output4k" | "output1440" | "textures" | "ramFits" | "ramTight" | "ramLow" | "portFits" | "portMissing"

export interface GoalLine {
  key: string
  from: string
  to: string
  why: string
  mine: boolean
  port: boolean
  back: boolean
}

export interface GoalReason {
  id: GoalReasonId
  word: GoalWord
  gb: number | null
  percent: number | null
  keys: string[]
}

export interface GoalBench {
  before: number
  after: number
  pct: number
  track: string
}

export interface GoalFrames {
  word: GoalWord
  source: "same" | "other" | "none"
  from: number | null
  to: number | null
  sessions: number
  weight: "alike" | "lighter" | "heavier" | "mixed"
  bench: GoalBench | null
  cards: { card: string; from: number; to: number; reports: number } | null
  players: { fps: number; count: number } | null
}

export interface GoalCheck {
  word: GoalWord
  reasons: GoalReason[]
  frames: GoalFrames
}

export interface GoalPlan {
  goal: GoalId
  lines: GoalLine[]
  check: GoalCheck
}

export interface GoalResult {
  kind: "waiting" | "short" | "changed" | "first" | "yes" | "even" | "no"
  goal: GoalId
  at: number
  session: number | null
  sessions: number
  fps: number | null
  base: number | null
  pct: number | null
  low: [number, number] | null
  memory: [number, number] | null
  expected: [number, number] | null
  updated: boolean
  moved: boolean
  bench: GoalBench | null
  next: ("undo" | "balanced" | "performance")[]
}

export interface GoalsView {
  applies: boolean
  own_settings: string | null
  gpu: string
  vram_gb: number
  ram_gb: number
  threads: number
  display: [number, number] | null
  playing: boolean
  goals?: GoalPlan[]
  applied?: GoalId | null
  undo?: boolean
  undo_old?: boolean
  result?: GoalResult | null
  advice?: AutoTuneAdvice[]
  hags_off?: boolean
  files?: CardFile[]
  nvidia_cache?: boolean
}
export type ShareGroup = "dvr" | "own" | "game" | "switches" | "look"
export type ShareWhy = "unknown" | "value" | "blocked" | "not_here" | "newer"
export type ShareGoal = "picture" | "balanced" | "performance"
export type ShareFitWhy = "rtx" | "frame_generation" | "many_frames" | "textures" | "mode" | "resolution" | "screen" | "hdr" | "console" | "budget"
export interface ShareFit {
  id: string
  level: "no" | "heavy"
  why: ShareFitWhy
}
export interface ShareShown {
  group: ShareGroup
  key: string
  value: string
}
export type ShareRefused = "too_big" | "not_code" | "damaged" | "version"
export interface ShareMade {
  app: string
  family: string
  port: string
  launcher: string
  vendor: string
  vram: string
  goal: ShareGoal | ""
}
export interface ShareModNote {
  id: string
  version: string
  source: string
  off: boolean
}
export type OnlineWant = "story" | "servers" | "lobby"
export type OnlineHostMethod = "sixm_server" | "in_game_log" | "in_game_status" | "own_server"
export type OnlinePaste = "console" | "join_by_link" | "addon_page" | "mod_launcher"
export type OnlineWhat = "game_build" | "no_mods" | "no_port_support" | "not_in_catalog" | "missing" | "off" | "older" | "host_older" | "protocol" | "host_protocol" | "other_online" | "unverified" | "removes_others" | "family_differs" | "builds_follow" | "unknown"
export type OnlineFix = "install" | "update" | "turn_on"
export type OnlineOutcome = "worked" | "no_connection" | "not_loaded" | "unknown"

export interface OnlineAdapter {
  id: string
  name: string
  story: boolean
  wants: OnlineWant[]
  host: OnlineHostMethod
  auto_join: string
  automatic: boolean
  reach: "no_router_change" | "port_forward"
  host_port: number
  verified: string[]
  warning: string
  link: boolean
  paste: OnlinePaste
  max_players: number
  in_catalog: boolean
}

export interface OnlineServer {
  phase: "off" | "fetching" | "starting" | "running" | "stopped" | "failed"
  fingerprint: string
  code: string
  port: number
  players: string[]
  build: string
  error: string
  done: number
  total: number
}

export interface OnlineSession {
  id: string
  repo: string
  hosting: boolean
  adapter: OnlineAdapter
  invite: string | null
  line: string | null
  password: string | null
  auto: boolean
  host_line: string | null
  server: OnlineServer | null
  players: string[]
  count: number
  connected: boolean
  armed: boolean
  playing: boolean
  game_over: boolean
  note: string | null
  switched: string[]
  base: { version: string; protocol: string; game: string; family: string; host: string; mods: number; cars: number }
  discord: { listening: boolean; fits: boolean }
}

export interface OnlineOffer {
  mod_id: string
  good: { port: string; version: string; at: number }
  port_now: string
  mod_now: string
  port_back: boolean
  mod_back: boolean
}

export interface OnlineView {
  session: OnlineSession | null
  last: { repo: string; mod_id: string; outcome: OnlineOutcome; offer: OnlineOffer | null; restored: string[]; at: number } | null
  discord_join: boolean
  requests: { id: string; name: string }[]
  newest: { repo: string; port: boolean; mod_id: string | null } | null
  adapters: OnlineAdapter[]
  listed_only: { name: string; why: string }[]
  port?: {
    repo: string
    moddable: boolean
    family: string | null
    game: string | null
    installed: { id: string; version: string; off: boolean }[]
    wants: { want: OnlineWant; adapters: { id: string; installed: boolean; in_catalog: boolean }[] }[]
  }
}

export interface PublicServer {
  adapter: string
  name: string
  players: number
  max: number
  kind: "free" | "story" | "any"
  locked: boolean
  official: boolean
  version: string
  text: string
}

export interface PublicServers {
  servers: PublicServer[]
  failed: string[]
}

export interface OnlineItem {
  id: string
  what: OnlineWhat
  mine: string
  theirs: string
  required: boolean
  blocks: boolean
  fix: OnlineFix | null
  job?: { state: "none" | "running" | "confirm" | "done" | "failed"; error: string | null; done: number | null; total: number | null }
}

export interface OnlineReady {
  items: OnlineItem[]
  blocked: boolean
  ready: boolean
  cars?: DvrHostCar[]
}

export interface OnlineInvite {
  adapter: string
  name: string | null
  protocol: string
  version: string
  line: string
  password: string | null
  auto: boolean
  game: string
  family: string
  host: string
  mods: { id: string; version: string }[]
  skipped: string[]
}

export interface OnlineBadge {
  session: { repo: string; mod: string; hosting: boolean; count: number; ready: boolean } | null
  discord_join: boolean
  requests: number
  last: boolean | null
  newest: string | null
}

export interface ShareExportView {
  code: string
  made: ShareMade
  shown: ShareShown[]
  gpu: string
  fps: number | null
  parts: { game: number; dvr: number; look: number }
  settings: number
  look: boolean
  mods: number
  installed: ShareModNote[]
  cars: DvrCarNote[]
  cars_shared: number
  mods_here: boolean
}
export interface ShareLine {
  id: string
  group: ShareGroup
  key: string
  from: string
  to: string
}
export interface ShareImportView {
  made: ShareMade
  here: ShareMade
  other_family: boolean
  other_card: boolean
  lines: ShareLine[]
  fits: ShareFit[]
  card: { gpu: string; vram_gb: number }
  same: number
  skipped: { key: string; why: ShareWhy }[]
  mods: { id: string; version: string; source: string; installed: string | null }[]
  cars: DvrHostCar[]
  mods_here: boolean
  running: boolean
  undo: boolean
  applied: number
}
export type ProblemGroup = "agility" | "driver" | "device" | "memory" | "game_files" | "port_files" | "cache" | "permissions" | "heap" | "own_launcher" | "macos" | "crash" | "antivirus" | "unknown" | "native_engine" | "native_room"
export interface JobProblem {
  group: ProblemGroup
  fix: string | null
  during: "warm" | "play" | "install"
  detail?: string | null
}
export interface EngineView {
  native: boolean
  there: boolean
  missing: string[]
  ready: boolean
  made: boolean
  needs_gb: number
  free_gb: number | null
  drive: string
}
export interface CardFile {
  id: string
  name: string
  state: "ready" | "getting" | "failed" | "missing"
}
export interface PortSettingField {
  key: string
  group: string
  kind: "switch" | "choice"
  choices: string[]
  value: string
}
export interface FrameToolsView {
  found: { name: string; version: string | null; used: boolean }[]
  way: string
  why: string
  held: boolean
  warning: string | null
}
export interface BenchmarkVariant {
  resolution: string
  profile: string
  upscaler: string
  upscaler_mode: string
  texture_detail: string
}
export interface BenchmarkNumbers {
  fps: number
  p95_ms: number
  p99_ms: number
}
export interface BenchmarkRun {
  id: string
  batch: string
  track: string
  variant: number
  repeat: number
  warmup: boolean
  started: number
  secs: number | null
  status: string
  code: string | null
  reason: string | null
  settings: Record<string, string>
  port: string | null
  virage: string
  card: string | null
  track_hash: string | null
  numbers: BenchmarkNumbers | null
  passes: { name: string; status: string; numbers: BenchmarkNumbers | null }[]
}
export interface BenchmarkView {
  ready: boolean
  version: string
  mb: number
  active: boolean
  tracks: { id: string; minutes: number }[]
  choices: Record<keyof BenchmarkVariant, string[]>
  now: Record<string, string>
  runs: BenchmarkRun[]
}
export interface PortSettingsView {
  launcher: string
  fields: PortSettingField[]
}
export interface GraphicsFit {
  id: "reshade" | "mfgUnlocker" | "hdrLarp"
  fit: "best" | "good" | "heavy" | "no"
  why: "reshadeLight" | "reshadeHdr" | "mfgOld" | "mfgMore" | "mfg8gb" | "mfgRtx" | "hdrOn" | "hdrOff" | "hdrUnknown"
}
export type RuntimeControls = "auto" | "keyboard" | "xbox" | "playstation"

export interface ControllerControl {
  id: string
  label: string
  default_key: number
  key: number
}

export interface ControllerKeys {
  on: boolean
  controls: ControllerControl[]
}

export interface ModEntry {
  file: string
  entry: string
  on: boolean
  bytes: number
}

export interface ModsView {
  folder: string
  items: ModEntry[]
  bindings: boolean
}

export interface ViceModsView {
  available: boolean
  installed: boolean
  version: string | null
  offer: { version: string; size: number } | null
  install: { state: "idle" } | { state: "downloading"; got: number; total: number } | { state: "started" } | { state: "failed"; error: string }
  download_page: string
  state: ViceModsStep
  builds: ViceModsBuild[]
  sign_in_store_error: number | null
  vault: ViceModsVault | null
}

export interface ViceModsVault {
  refused: number | null
  old: number
  bytes: number
}

export interface ViceModsVaultFreed {
  removed: number
  kept: number
  vault: ViceModsVault
}

export type ViceModsStep = "missing" | "signed_out" | "not_linked" | "ready" | "unknown"

export interface ViceModsPresetMod {
  ref: string
  name: string
  version: string
  on: boolean
  works: boolean
}

export interface ViceModsBuild {
  repo: string
  name: string
  id: string
  runtime: string
  loader: boolean
  step: ViceModsStep
  presets_known: boolean
  supports: string[]
  own_saves: "one_drive" | "link" | null
  install: string | null
  preset: string | null
  preset_name: string | null
  count: number
  presets: { id: string; name: string; count: number; mods: ViceModsPresetMod[] }[]
  mods: ViceModsPresetMod[]
  problem: ViceModsProblem | null
  folder: { path: string; kind: "loader" | "mods" | "game" } | null
  unlinked_install: string | null
}

export type ViceModsProblem =
  | { kind: "folder_missing"; folder: string }
  | { kind: "no_loader" }
  | { kind: "moved" }
  | { kind: "preset_gone" }

export type ViceModsLink =
  | { kind: "detect" }
  | { kind: "profile"; profile: string }
  | { kind: "profile_new"; install: string; name: string }

export interface ScriptOptions {
  ray_tracing: boolean
  probe_rays: boolean
  hooks: boolean
}

export interface LaunchPreset {
  name: string
  args: string
  switches: string | null
  script_options: ScriptOptions | null
  projects?: string[]
  repo_script?: string | null
}

export interface SystemInfo {
  gpus: { name: string; vendor: "NVIDIA" | "AMD" | "Intel" | "Apple" | "Other"; vram_gb: number | null }[]
  ram_gb: number | null
  cpu: string | null
  cpu_cores: number | null
  translated?: boolean
  commit_limit_gb?: number | null
  commit_used_gb?: number | null
  os_version?: string | null
  graphics?: { mesh_shaders: boolean | null; upload_heaps: boolean | null; shader_model: string | null; windows_build: number | null } | null
  hardware?: Hardware
}

export interface Hardware {
  memory: {
    kind: string | null
    speed_mhz: number | null
    configured_mhz: number | null
    rated_mhz: number | null
    sticks: number
    channels: number | null
    mixed: boolean
    makers: string[]
    parts: string[]
  } | null
  cpu_physical: number | null
  cpu_mhz: number | null
  disks: { name: string; kind: string; size_gb: number | null }[]
  screen: { width: number; height: number; hz: number | null } | null
  board: string | null
}

export interface FoundSpot {
  launcher: string
  repo: string
  label: string
  folder: string
  program: string
  version: string | null
  data?: string | null
  cache?: string | null
  bindings?: string | null
  controls?: string | null
  mods?: string | null
}

export interface ImportedSettings {
  repo: string
  launcher: string
  from?: string[]
  switches?: string[]
  args?: string | null
  console?: "series-s" | "series-x" | null
  frame_rate?: number | null
  not_carried?: string[]
}

export interface GameOffer {
  dir: string
  launcher: string
}

export interface SessionRecord {
  at: number
  b: string | null
  os: string
  osb: string | null
  run: string | null
  gpu: string | null
  gvend: "nvidia" | "amd" | "intel" | "apple" | "other"
  drv: string | null
  vram: number | null
  ram: number | null
  cpu: string | null
  cfg: {
    rt: boolean | null
    up: string | null
    fg: boolean | null
    preset: string | null
    scale: number | null
    ss: boolean | null
    msav: string | null
  }
  fps: {
    n: number
    t0: number
    t1: number
    avg: number
    med: number
    p5: number
    p1: number
    bands: number[]
    iv: number | null
  } | null
  len: number
  exit: "ok" | "crash" | "stopped" | "killed" | "unknown"
  code: number | null
  signal: number | null
  starts: number
  mem: { ram: number | null; vram: number | null; vlim: boolean | null }
  tel: {
    rv: string | null
    ttff: number | null
    shp: number | null
    pmade: number | null
    ploaded: number | null
    prej: number | null
    prefused: number | null
    mguard: number | null
    devrm: number | null
    dips: number | null
  } | null
  diag: { kp: string[] | null; fix: string[] | null; agi: string | null; sw: number | null } | null
}

export interface AdviceItem {
  id: string
  switch: string
  summary: string
  source: string
  recommended: boolean
}

export interface Project {
  name: string
  repo: string
  owner: string | null
  gpu: string[]
  fps: number | null
  personal_fps: number | null
  playtime: string | null
  sessions: SessionRecord[]
  build_job: Snapshot["job"] | null
  render: number | null
  verified: boolean
  favorite: boolean
  watched: boolean
  summary: string
  highlights: string[]
  blockers: string[]
  branch: string | null
  branch_chosen: boolean
  advice: AdviceItem[]
  listing: {
    id: string | null
    url: string | null
    activity: ActivityInfo | null
    nuked: string | null
    mirror: string | null
    tier: string | null
    stars: number | null
    commits7d: number | null
  }
  reported: { ram_gb: number | null; vram_gb: number | null; commit_gb: number | null }
  commit_short: boolean | null
  custom: boolean
  kind: "git" | "zip" | "local"
  place?: string
  binary: "windows" | "native" | "script" | "unknown" | null
  web_url: string | null
  installed: boolean
  checking: boolean
  built: string | null
  build_identity?: string | null
  update: string | null
  test?: string | null
  previous_build: string | null
  release: {
    tag: string
    asset: string
    kind: "zip" | "program" | "setup" | "msi" | "repo" | "source"
    source?: DownloadSource | null
  } | null
  own_launcher: { name: string; ready: boolean } | null
  standalone: boolean
  runnable: boolean
  launch_profile: string | null
  port_switches: string[] | null
  fast_start_auto?: boolean | null
  engine?: EngineView | null
  shaders_ready?: boolean | null
  reshade: ReshadeView | null
  vicemods: ViceModsBuild | null
  activity: {
    updated_ago: string
    updated_when: string
    pending: string | null
    new_install: boolean
    last_run: string | null
    warm_up: boolean
  } | null
  launch: {
    args: string | null
    switches: string | null
    script_options: ScriptOptions | null
    script_state: ScriptOptions
    selected_preset: string | null
    graphics: Graphics
    graphics_override: boolean
    keep_game_settings: boolean
    notes: string
  }
  cache_from?: CacheSource[]
  story?: StoryStatus | null
}

export type CacheWay = "move" | "copy"

export interface CacheSource {
  path: string
  launcher: string
  label: string
  same_drive: boolean
}

export interface CacheOffer {
  target: string
  drive: string
  free: number | null
  sources: (CacheSource & { files: number; bytes: number; room: boolean })[]
}

export type RunnerKind = "none" | "crossover" | "wine" | "proton"

export interface MacRunnerChoice {
  kind: RunnerKind
  bottle: string
  wine: string
  prefix: string
  metalfx: boolean
  streamline_dir: string
  proton: string
}

export interface MacRunner extends MacRunnerChoice {
  problem: string | null
  crossover: boolean
  bottles: string[]
  found_wine: string | null
  streamline_ok: boolean
  protons: { path: string; name: string }[]
}

export interface Snapshot {
  version: string
  locale: string
  notice_accepted: boolean
  found_elsewhere?: FoundSpot[]
  kits_elsewhere?: { id: string; from: string }[]
  imported_from?: ImportedSettings[]
  game_offer?: GameOffer | null
  online?: OnlineBadge
  brand: { name: string; team: string; site: string; site_label: string;  support: string; support_label: string; source: string; platform: "windows" | "macos" | string;  discord: boolean }
  list: { status: "loading" | "error" | "ready"; error: string | null; items: Project[] }
  custom: Project[]
  selected: string | null
  settings: {
    proxy_url: string
    game_dir: string
    workspace: string
    install_dir_custom: boolean
    cache_dir: string
    cache_dir_custom: boolean
    saves_dir: string
    saves_shared: boolean
    warm_before_play: boolean
    fast_shaders: boolean
    read_ahead?: boolean
    prepare_after_update?: boolean
    share_reports?: boolean
    team_reports?: boolean
    build_from_source?: boolean
    play_on_open: boolean
    ingame_bar: boolean
    start_hold: boolean
    play_mode?: boolean
    quit_on_close?: boolean
    manual_updates?: boolean
    quit_hotkey: string
    warm_pipelines: boolean
    launch_args: string
    extra_env: string
    graphics: Graphics
    nvidia: { busy: boolean; status: string | null; ready: boolean; got_mb: number; total_mb: number; dir: string }
    fsr_dll: string | null
    fsr_ok: boolean
    mac_runner: MacRunner
    gpu_filter: number
    show_nuked: boolean
    list_sort: number
    include_exact_60_fps: boolean
    list_tier: number
    spec_ram_gb: number | null
    spec_vram_gb: number | null
    backgrounds_dir: string
    skip_update_warning: boolean
    agent_access: boolean
    developer: DeveloperView
    acknowledged: ResponsibilityId[]
    trusted: string[]
    language: string | null
    controller_keys: ControllerKeys
    mods: ModsView | null
    ps_pads: { on: boolean; available: boolean }
    never_ask_share?: boolean
    discord_presence?: boolean
    discord_show?: "full" | "port" | "game" | "launcher"
  }
  offline: OfflineFolder[]
  files: {
    chosen: boolean
    ok: boolean
    empty: boolean
    unplugged: boolean
    missing: string[]
    searching: boolean
    find_error: string | null
  }
  tools: { ready: boolean; missing: string[] } | null
  job: {
    running: boolean
    generation: number
    repo: string | null
    stage: string
    stage_kind: StageKind
    failed: boolean
    stopped?: boolean
    stoppable: boolean
    since?: number | null
    progress: JobProgress | null
    left_secs?: number | null
    prep: "launcher" | "game" | null
    memory_low?: boolean
    live?: LiveStats | null
    log_lines: number
    import_error: string | null
    story_blocked?: { change: string; reason: string } | null
    problem?: JobProblem | null
    native?: { plays: boolean; unused: string | null } | null
  }
  active_builds: number
  bulk: {
    kind: BulkKind
    running: boolean
    total: number
    done: number
    waiting: string[]
    current: string | null
    failed: { repo: string; reason: string | null }[]
  } | null
  updater: {
    state: "idle" | "checking" | "current" | "available" | "downloading" | "downloaded" | "failed"
    tag: string | null
    error: string | null
    restart_error: string | null
    releases: string
    self_update: boolean
    got: number
    total: number
    limited_until: number | null
  }
  pending_move: { old: string; new: string; what: "main" | "cache" } | null
  presets: LaunchPreset[]
  backgrounds: string[]
  system: SystemInfo | null
  autoplay: string | null
  settings_set_aside: string | null
  brought_over: BroughtOver | null
  story_notices?: { id: number; text: string }[]
  neural?: NeuralFetch | null
  mod_updates?: DvrModUpdate[]
}

export type NeuralPackage = "dlss-nr" | "dlss-nr-compat"

export type NeuralUnavailable =
  | { reason: "not_windows" }
  | { reason: "wine" }
  | { reason: "no_nvidia"; card: string | null }
  | { reason: "not_rtx"; card: string }
  | { reason: "old_driver"; card: string; found: string }
  | { reason: "no_driver"; card: string }

export type NeuralBlocked = { why: "linked"; path: string } | { why: "not_local"; path: string } | { why: "same_folder"; path: string }

export interface NeuralRuntimeView {
  supported: boolean
  version: string
  package: NeuralPackage | null
  card: string | null
  driver: string | null
  min_driver: string
  unavailable: NeuralUnavailable | null
  download: number
  state: "missing" | "installed" | "changed"
  folder: string | null
  shared: boolean
  blocked: NeuralBlocked | null
  running: boolean
  present: NeuralPackage[]
  last: NeuralOutcome | null
  last_stale: boolean
}

export type NeuralRan = "worked" | "failed" | "started" | "unseen" | "no_upscaler" | "off"

export type NeuralWhy =
  | "driver_offer"
  | "old_driver"
  | "driver_unknown"
  | "missing"
  | "bad_file"
  | "folder"
  | "no_dlss"
  | "card"
  | "refused"
  | "interrupted"
  | "memory"
  | "frame_generation"
  | "picture"
  | "other"

export interface NeuralOutcome {
  ran: NeuralRan
  why: NeuralWhy | null
  detail: string | null
  memory: boolean
  scale: number | null
  version: string | null
  at: number
}

export type NeuralFailureCode = "network" | "server" | "changed" | "hash" | "write" | "in_use" | "linked" | "not_local" | "same_folder" | "archive" | "stopped"

export interface NeuralFetch {
  repo: string
  package: NeuralPackage
  step: "connecting" | "downloading" | "done" | "failed" | "stopped"
  got: number
  total: number
  whole: boolean
  error: { code: NeuralFailureCode; detail: string | null } | null
}

export interface BroughtOver {
  from: string[]
  settings: boolean
  pictures: number
  builds: string[]
  saves: number
  ready: boolean
}

export type BulkKind = "install" | "update" | "warm" | "uninstall"

export interface JobProgress {
  phase: ProgressPhase
  done: number
  total: number | null
  failed: number
  name?: string | null
  rate?: number | null
}

export type ProgressPhase = "receiving" | "resolving" | "checking_out" | "compiling" | "translating" | "pipelines" | "storing" | "copying" | "moving" | "downloading"

export type StageKind =
  | "update_failed"
  | "failed"
  | "none"
  | "playing"
  | "downloading"
  | "building"
  | "warming"
  | "installing_tools"
  | "uninstalling"
  | "moving"
  | "importing"
  | "checking"
  | "queued"
  | "other"

export interface LogView {
  from: number
  lines: string[]
  omitted: number
  head?: string[]
}

export interface SaveOption {
  title: string
  detail: string
  kind: "continue" | "fresh" | "copy"
  path: string | null
  source: string | null
  folder?: string | null
}

export interface SavesList {
  has_current: boolean
  this_build: SaveOption[]
  other_builds: SaveOption[]
  favorites: SaveOption[]
}

export interface WgsSlot {
  name: string
  display: string
  modified: number | null
  bytes: number
  replaces: boolean
}

export interface WgsScan {
  folder: string
  slots: WgsSlot[]
  skipped: { name: string; reason: "missing" | "damaged" | "unsupported" }[]
}

export interface SaveBackup {
  id: string
  at: number
  reason: "import" | "restore" | "rename" | "modded" | "play" | "first" | "update" | "rollback" | "uninstall" | "manual"
  moment?: "before" | "during" | "after" | null
  outcome?: string | null
  bytes: number
}

export interface StorySlot {
  name: string
  display: string
  modified: number | null
  bytes: number
  healthy: boolean
}

export interface StoryInfo {
  id: string
  name: string
  kind: "copy" | "fresh" | "import"
  made: number
  played: number | null
  from: string | null
  family: string
  port: string
  build: string
  game: string
  slots: StorySlot[]
  bytes: number
}

export interface CoopMod {
  id: string
  name: string
}

export interface StoriesView {
  stories: StoryInfo[]
  open: string | null
  coop: CoopMod[]
}

export interface StoryPreview {
  refused: "not_story" | "newer" | "damaged" | "empty" | "game" | null
  reason: string | null
  name: string
  family: string
  port: string
  build: string
  game: string
  made: number
  slots: StorySlot[]
  files: number
  bytes: number
  here: { family: string; port: string; build: string; game: string }
}

export interface SaveSource {
  path: string
  kind: "larp" | "larp_env" | "darner" | "ignition" | "fork" | "folder"
  name: string
  saves: number
  newest: number | null
  bytes: number
  replaces: number
  storage: boolean
}

export interface SaveSlot {
  id: string
  display: string
  modified: number | null
  bytes: number
}

export interface GuideSwitch {
  name: string
  values: string
  default: string
  category: string
  summary: string
  expect: string
  risk: string
}

export interface SwitchGuide {
  switches: GuideSwitch[]
  suggested: { name: string; value: string }[]
}

export interface PlayChoice {
  options: { title: string; detail: string }[]
  recommended: number | null
}

export type PlayNext = { next: "presets"; choice: PlayChoice } | { next: "saves" } | { next: "story"; coop: CoopMod[] } | { next: "started" } | { next: "vicemods_signin" }

export type SaveChoice = { kind: "continue" } | { kind: "fresh" } | { kind: "copy"; path: string } | { kind: "story"; id: string }

export interface ReportView {
  title: string
  text: string
  launcher_url: string
  build_url: string | null
}

export interface StorageView {
  total_bytes: number
  other_bytes: number
  free_bytes: number | null
  projects: {
    slug: string
    repo: string
    label: string
    sources: number
    builds: number
    previous: number
    cache: number
    saves: number
    place: string
  }[]
}

export interface DriveView {
  root: string
  name: string | null
  free: number
  total: number
  media: "SSD" | "HDD" | null
  system: boolean
  folder: string
}

export interface PlacesView {
  drives: DriveView[]
  current: string
  main: string
  suggested: string
  installed: boolean
}

export interface NvPort {
  repo: string
  label: string
  bytes: number
  home_bytes: number
  place: string | null
  unplugged: boolean
  running: boolean
  shares: string[]
}

export interface NvCacheView {
  home: string
  suggested: string
  drives: DriveView[]
  ports: NvPort[]
}

export interface AddonView {
  id: string
  name: string
  summary: string
  warning: string
  source: string
  source_url: string | null
  guide_url: string | null
  base: string | null
  switches: string[]
  on: boolean
  fits: boolean | null
}

export interface DownloadSource {
  link: string
  host: string
  file: string
  key: string | null
  sha256: string | null
}

export type GpuMaker = "nvidia" | "amd" | "intel"

export interface DownloadClue {
  vendor: GpuMaker
  kind: "dll" | "program" | "cargo" | "name" | "key" | "text"
  detail: string
}

export interface DownloadFile {
  key: string | null
  name: string
  url: string
  size: number | null
  sha256: string | null
  format: "zip" | "program" | "setup" | "msi"
  version: string | null
  extra: boolean
  clues: DownloadClue[]
  leans: GpuMaker | null
}

export type LinkProbe =
  | { kind: "git"; link: string; listed: string | null }
  | {
      kind: "download"
      name: string
      version: string | null
      host: string
      link: string
      files: DownloadFile[]
      chosen: number | null
      decision: "only" | "matched" | "neutral" | "unsure" | "system"
      vendor: GpuMaker | null
    }

export type ResponsibilityId = "import-repo" | "agent-access" | "agent-patch" | "dev-mode" | "agent-auto-approve"

export type DevToolInstall = { state: "running" } | { state: "done" } | { state: "failed"; error: string }

export interface DevToolView {
  id: string
  name: string
  tier: "recommended" | "optional"
  found: boolean
  installable: boolean
  page: string
  install: DevToolInstall | null
}

export interface OfflineFolder {
  what: "install" | "cache" | "saves" | "game"
  path: string
  drive: string
}

export interface DvrRuntime {
  id: "d3d12" | "vcredist" | "agility" | "dotnet8" | "directx9" | string
  name: string
  found: boolean
  detail: string | null
  need: "required" | "optional"
  vendor: "NVIDIA" | "AMD" | "Intel" | null
  kit: boolean
  installable: boolean
  size_mb: number
  install: { state: "running" } | { state: "done" } | { state: "failed"; error: string } | null
}

export type DvrFamily = "larp" | "vodka" | "mandy" | "victory" | "darner"

export interface DvrModInstalled {
  id: string
  tag: string
  sha256: string
  verified: boolean
  family: DvrFamily
  files: string[]
  tool: string | null
  off: boolean
  by: string | null
  version: string | null
  kind?: "files" | "tool" | "installer" | null
  date?: string | null
}

export type DvrDest = "exe" | "mods" | "root" | "mfg" | "vise" | "reshade" | "viper" | "game"

export interface DvrPreview {
  tag: string
  kind: "files" | "tool" | "installer"
  files: [DvrDest, string][]
  more: number
  left_out: number
  deps: string[]
  run: string | null
  size: number | null
  notes: string
}

export type DvrJob = { state: "running" } | { state: "ready"; preview: DvrPreview } | { state: "done" } | { state: "failed"; error: string }

export interface DvrProgress {
  phase: "check" | "download" | "write" | "run" | "dep" | "read" | "scan"
  done: number
  total: number
  dep: string | null
  file?: string | null
  speed?: number | null
  left?: number | null
}

export interface DvrUpdate {
  id: string
  key: string
  tag: string
  latest: string
  notes: string
  date: string | null
}

export interface DvrModUpdate extends DvrUpdate {
  repo: string
  port: string
}

export interface DvrLibMod {
  id: string
  key: string
  installed: DvrModInstalled | null
  job: DvrJob | null
  progress: DvrProgress | null
  note: string | null
  previous: string | null
  update: DvrUpdate | null
  switchable: boolean
}

export interface DvrLibView {
  family: DvrFamily | null
  reshade: boolean
  game: boolean
  mods: DvrLibMod[]
  menus: DvrMenuKey[]
}

export interface DvrMenuKey {
  name: string
  key: string
  moved_from: string | null
  clash: string | null
  role?: "open" | "reload"
}

export interface DvrDirect {
  url: string
  sha256: string
  file: string
}

export type DvrLibStep = "install" | "replace" | "confirm" | "cancel" | "remove" | "rollback" | "on" | "off" | "open"

export type DvrOwnKind = "native" | "vise" | "vise_scripts" | "kerosene" | "reshade" | "reshade_addon"

export interface DvrOwnItem {
  to: DvrDest
  rel: string
  size: number
  sha256: string
  replaces: boolean
  owner: string | null
}

export interface DvrOwnRefused {
  name: string
  why: "program" | "script"
}

export interface DvrOwnReview {
  id: string
  name: string
  link: string | null
  tag: string
  version: string | null
  kind: DvrOwnKind
  check: "sums" | "github" | "unlisted" | "none" | null
  files: DvrOwnItem[]
  more: number
  refused: DvrOwnRefused[]
  left_out: number
  deps: string[]
  updating: string | null
  size: number
  notes: string
  scan: boolean
  scan_error: string | null
}

export interface DvrOwnUnknown {
  name: string
  files: { name: string; size: number }[]
  more: number
  refused: DvrOwnRefused[]
  text_of: string | null
  text: string | null
}

export interface DvrOwnCarModel {
  name: string
  kind: "yft" | "rpf" | "glb" | "gltf" | "obj"
  pictures: boolean | null
}

export interface DvrOwnCar {
  name: string
  models: DvrOwnCarModel[]
  export: string[]
}

export interface DvrCarName {
  name: string
  latin: string
  link: string
  size: number
}

export interface DvrSwappedCar {
  car: string
  files: number
  size: number
  pictures: boolean
  inside: boolean
  name: string
  latin: string
  link: string
  fresh: boolean
  draws: boolean
  shown: string
  suggest: DvrCarName | null
}

export interface DvrCarsView {
  cars: DvrSwappedCar[]
  inside: string[]
  running: boolean
  menu: { hook: boolean; menu: boolean; installed: boolean }
  opens: string
}

export interface DvrCarNote {
  car: string
  name: string
  latin: string
  link: string
}

export interface DvrHostCar extends DvrCarNote {
  state: "here" | "other" | "missing"
  mine: string
}

export type DvrOwnState =
  | { state: "running" }
  | { state: "review"; review: DvrOwnReview }
  | { state: "unknown"; unknown: DvrOwnUnknown }
  | { state: "car"; car: DvrOwnCar }
  | { state: "failed"; error: string; names: string[] }
  | { state: "done"; id: string; name: string }

export interface DvrOwnMod {
  id: string
  name: string
  link: string | null
  kind: DvrOwnKind
  version: string | null
  added: number
}

export interface DvrOwnView {
  state: DvrOwnState | null
  progress: DvrProgress | null
  mods: DvrOwnMod[]
  scan: boolean
}

export interface DvrManaged {
  tool: string
  folder: string
  mods: { name: string; on: boolean; version: string | null; path: string }[]
}

export interface DvrModState {
  id: string
  families: DvrFamily[]
  nvidia_only: boolean
  needs: string | null
  tool: boolean
  kind?: "files" | "tool" | "installer"
  fits: boolean
  installed: DvrModInstalled | null
  job: DvrJob | null
  note?: string | null
  progress?: DvrProgress | null
  previous?: string | null
  update?: DvrUpdate | null
  switchable?: boolean
}

export interface DvrModsView {
  family: DvrFamily | null
  mods: DvrModState[]
  managed?: DvrManaged[]
  arabic?: { translated: boolean; ready: boolean; broken?: boolean; menus?: "ar" | "en" }
}

export type DvrTranslationLevel = "18plus" | "medium" | "clean"
export type DvrTranslationProblem = "dll_missing" | "dll_bad" | "pack_missing" | "pack_bad" | "folder_missing"
export type DvrTranslationFlag = "enabled" | "subtitles" | "align" | "labels" | "font" | "font_probe" | "log_movies"
export type DvrTranslationKey = DvrTranslationFlag | "subtitle_line_em"
export type DvrTranslationRefusal = "running" | "missing" | "no_source" | "source_missing" | "source_bad" | "bad_value" | "files"

export interface DvrTranslationSettings {
  enabled: boolean
  level: DvrTranslationLevel
  subtitles: boolean
  align: boolean
  labels: boolean
  font: boolean
  font_probe: boolean
  subtitle_line_em: number
  log_movies: boolean
}

export interface DvrTranslationFile {
  name: string
  present: boolean
  size: number
  modified: number | null
}

export interface DvrTranslationSource {
  kind: "folder" | "release"
  place: string
  problem: DvrTranslationProblem | null
  lines: number[]
  size: number
  modified: number | null
  differs: boolean
  newer: boolean
}

export interface DvrTranslationView {
  state: "missing" | "ready" | "broken"
  problem: DvrTranslationProblem | null
  folder: string
  files: DvrTranslationFile[]
  lines: number[]
  settings: DvrTranslationSettings
  own_settings: boolean
  source: DvrTranslationSource | null
  running: boolean
  enma: boolean | null
  levels: DvrTranslationLevel[]
  line_min: number
  line_max: number
  line_default: number
}

export type DvrTranslationAnswer = { ok: true; view: DvrTranslationView } | { ok: false; reason: DvrTranslationRefusal; detail?: string | null; view: DvrTranslationView }

export interface DvrRuntimes {
  windows_build: number
  runtimes: DvrRuntime[]
}

export interface RuntimeReport {
  system: "windows" | "macos" | "linux"
  deps: { id: string; name: string; found: boolean; detail: string | null; required: boolean }[]
  program: string | null
  program_kind: "windows" | "native" | null
  libraries: { name: string; path: string | null }[]
  notes: string[]
}

export type AgentEvent =
  | { kind: "text"; text: string }
  | { kind: "tool"; name: string; args: string }
  | { kind: "result"; text: string; error: boolean }
  | { kind: "approval"; id: string; tool: string; args: string; summary: string; detail: string | null }
  | { kind: "answer"; id: string; approved: boolean; note: string | null }
  | { kind: "error"; text: string }
  | { kind: "done"; code: number | null; stopped: boolean }

export interface AgentRunnerView {
  on: boolean
  agent: string | null
  agents: { id: string; name: string }[]
  auto_approve: boolean
  run: {
    repo: string
    agent: string
    running: boolean
    events: number
    pending: string[]
  } | null
}

export interface AgentEventsView {
  from: number
  events: AgentEvent[]
  omitted: number
}

export interface DeveloperView {
  on: boolean
  keep_log_history: boolean
  verbose_builds: boolean
  diagnostics_builds: boolean
  logs_dir: string
  kit_dir: string | null
  tools: DevToolView[]
  agent_runner?: AgentRunnerView | null
  harness_on: boolean
  harness_last: HarnessSummary | null
}

export type HarnessResult = "pass" | "fail" | "error"

export interface HarnessSummary {
  file: string
  repo: string
  scenario: string
  result: HarnessResult
  finished_at: number
  duration_s: number
  reasons: string[]
}

export interface HarnessScenario {
  name: string
  description: string
  timeout_s: number
  min_alive_s: number
  pass_markers: string[]
  fail_markers: string[]
  env: Record<string, string>
  args: string[]
  source: "builtin" | "repo" | "workspace"
}

export interface HarnessScenarios {
  scenarios: HarnessScenario[]
  problems: string[]
}

export type Action =
  | { type: "select"; repo: string | null }
  | { type: "refresh_projects" }
  | { type: "reset_personal_fps"; repo: string }
  | { type: "set_include_exact60_fps"; include: boolean }
  | { type: "set_gpu_filter"; value: number }
  | { type: "set_list_options"; show_nuked: boolean; sort: number; tier: number }
  | { type: "report"; repo: string }
  | { type: "diagnostic_summary"; repo: string }
  | { type: "open_link"; url: string }
  | { type: "set_spec"; ram_gb: number | null; vram_gb: number | null }
  | { type: "check_repo"; repo: string }
  | { type: "install"; repo: string; place?: string }
  | { type: "places"; repo: string | null }
  | { type: "move_port"; repo: string; place: string }
  | { type: "nv_cache" }
  | { type: "move_nv_cache"; repos: string[]; place: string }
  | { type: "later"; repo: string; remote: string }
  | { type: "set_favorite"; repo: string; on: boolean }
  | { type: "set_watched"; repo: string; on: boolean }
  | { type: "start_bulk"; kind: BulkKind; repos: string[]; place?: string }
  | { type: "stop_bulk" }
  | { type: "move_queued"; repo: string; up: boolean }
  | { type: "unqueue"; repo: string }
  | { type: "cancel_autoplay" }
  | { type: "play"; repo: string; without_mods?: boolean }
  | { type: "running_mods"; repo: string }
  | { type: "confirm_preset"; repo: string; index: number | null }
  | { type: "start_with_save"; repo: string; choice: SaveChoice }
  | { type: "warm"; repo: string }
  | { type: "cache_offer"; repo: string }
  | { type: "take_cache"; repo: string; from: string; how: CacheWay }
  | { type: "skip_cache_offer"; repo: string }
  | { type: "bench_send"; repo: string; at: number; note?: string }
  | { type: "open_own_launcher"; repo: string }
  | { type: "fix"; repo: string }
  | { type: "clear_shader_cache"; repo: string }
  | { type: "set_shader_heap"; repo: string }
  | { type: "rollback"; repo: string }
  | { type: "install_version"; repo: string; version: string }
  | { type: "forget_version"; repo: string; version: string }
  | { type: "set_update_warning"; show: boolean }
  | { type: "copy_story"; repo: string }
  | { type: "change_without_copy"; repo: string; change: string }
  | { type: "dismiss_story_notice"; id: number }
  | { type: "set_agent_access"; enabled: boolean }
  | { type: "set_developer"; developer_mode?: boolean; keep_log_history?: boolean; verbose_builds?: boolean; diagnostics_builds?: boolean }
  | { type: "install_dev_tool"; id: string }
  | { type: "dev_run"; repo: string }
  | { type: "harness_run"; repo: string; scenario: string; minutes?: number }
  | { type: "harness_scenarios"; repo: string }
  | { type: "harness_results"; repo?: string; last?: number }
  | { type: "harness_open"; file: string }
  | { type: "set_harness"; on: boolean }
  | { type: "runtime_deps"; repo?: string }
  | { type: "dvr_runtimes" }
  | { type: "dvr_mods"; repo: string | null; nvidia: boolean }
  | { type: "dvr_mod_run"; id: string; repo: string; remove?: boolean }
  | { type: "dvr_managed_remove"; repo: string | null; path: string }
  | { type: "dvr_mod_open"; id: string; repo: string }
  | { type: "dvr_czft_open"; repo: string; at?: number | null; path?: string | null }
  | { type: "dvr_cars"; repo: string }
  | { type: "dvr_car_restore"; repo: string; car: string }
  | { type: "dvr_car_name"; repo: string; car: string; name: string; latin: string; link: string }
  | { type: "dvr_car_prepare"; repo: string; car: string; name: string; latin: string; link: string }
  | { type: "dvr_library"; repo: string | null }
  | { type: "dvr_lib_run"; repo: string; source: string; step: DvrLibStep; direct?: DvrDirect | null; needs?: string | null; deps?: string[] }
  | { type: "dvr_mod_updates"; repo: string; force?: boolean }
  | { type: "dvr_own_view"; repo: string | null }
  | { type: "dvr_own_check"; repo: string; paths?: string[]; link?: string | null }
  | { type: "dvr_own_install"; repo: string; scan: boolean }
  | { type: "dvr_own_cancel"; repo: string }
  | { type: "dvr_own_run"; repo: string; id: string; step: DvrLibStep }
  | { type: "dvr_arabic"; step: "install" | "menus_arabic" | "menus_english" | "remove"; repo: string }
  | { type: "dvr_translation"; repo: string }
  | { type: "dvr_translation_source"; repo: string; folder: string }
  | { type: "dvr_translation_install"; repo: string }
  | { type: "dvr_translation_remove"; repo: string }
  | { type: "dvr_translation_set"; repo: string; key: DvrTranslationKey; value: string }
  | { type: "dvr_translation_open"; repo: string }
  | { type: "port_settings"; repo: string }
  | { type: "frame_tools"; repo: string }
  | { type: "benchmark_view"; repo: string }
  | { type: "benchmark_start"; repo: string; request: { track: string; repeats: number; warmup: boolean; uncapped: boolean; variants: BenchmarkVariant[] } }
  | { type: "benchmark_remove"; id: string }
  | { type: "benchmark_picture"; path: string; bytes: number[] }
  | { type: "set_port_setting"; repo: string; key: string; value: string }
  | { type: "install_runtime"; id: string }
  | { type: "open_dev_tool_page"; id: string }
  | { type: "install_agent_skill" }
  | { type: "set_agent_runner"; on?: boolean; agent?: string; auto_approve?: boolean }
  | { type: "agent_start"; repo: string; prompt: string }
  | { type: "agent_stop" }
  | { type: "agent_approve"; id: string; approved: boolean }
  | { type: "set_controller_keys"; on: boolean }
  | { type: "set_ps_pads"; on: boolean }
  | { type: "set_controller_key"; control: string; key: number | null }
  | { type: "acknowledge"; id: ResponsibilityId }
  | { type: "trust_project"; repo: string }
  | { type: "uninstall"; repo: string }
  | { type: "find_builds"; folder: string }
  | { type: "adopt_builds"; builds: { folder: string; repo: string }[] }
  | { type: "stop" }
  | { type: "remove_custom"; repo: string }
  | { type: "add_repo_link"; link: string }
  | { type: "add_download"; link: string; file?: string | null; name?: string | null }
  | { type: "import_build_zip"; path: string }
  | { type: "dismiss_import_error" }
  | { type: "install_tools" }
  | { type: "set_game_dir"; path: string }
  | { type: "find_game_files" }
  | {
      type: "set_settings"
      patch: Partial<{ warm_before_play: boolean; fast_shaders: boolean; read_ahead: boolean; prepare_after_update: boolean; share_reports: boolean; build_from_source: boolean; play_on_open: boolean; ingame_bar: boolean; start_hold: boolean; play_mode: boolean; quit_on_close: boolean; manual_updates: boolean; quit_hotkey: string; warm_pipelines: boolean; launch_args: string; extra_env: string; proxy_url: string }>
    }
  | { type: "set_default_graphics"; graphics: Graphics }
  | { type: "set_project_graphics"; repo: string; graphics: Graphics | null }
  | { type: "set_project_keep_game_settings"; repo: string; value: boolean }
  | { type: "set_project_args"; repo: string; value: string | null }
  | { type: "set_project_branch"; repo: string; value: string | null }
  | { type: "set_project_switches"; repo: string; value: string | null }
  | { type: "set_project_engine"; repo: string; native: boolean }
  | { type: "apply_advice"; repo: string; id: string }
  | { type: "set_script_option"; repo: string; option: keyof ScriptOptions; enabled: boolean }
  | { type: "larp_settings"; repo: string }
  | { type: "neural_runtime"; repo: string }
  | { type: "get_neural_runtime"; repo: string }
  | { type: "stop_neural_runtime" }
  | { type: "remove_neural_runtime"; repo: string }
  | { type: "controls"; repo: string }
  | { type: "set_controls_preset"; repo: string; on: boolean }
  | { type: "set_controls_sensitivity"; repo: string; value: number }
  | { type: "reset_controls"; repo: string }
  | { type: "restore_controls"; repo: string }
  | { type: "reveal_controls"; repo: string }
  | { type: "auto_tune"; repo: string; beauty?: boolean }
  | { type: "goals"; repo: string; goal?: GoalId; take?: string[] }
  | { type: "apply_goal"; repo: string; goal: GoalId; take: { key: string; to: string }[] }
  | { type: "undo_goal"; repo: string }
  | { type: "goal_result"; repo: string }
  | { type: "undo_auto_tune"; repo: string }
  | { type: "share_export"; repo: string; game: boolean; dvr: boolean; look: boolean; mods: string[]; cars: string[]; setup?: string | null; goal?: ShareGoal | "" }
  | { type: "share_save"; repo: string; path: string; game: boolean; dvr: boolean; look: boolean; mods: string[]; cars: string[]; setup?: string | null; goal?: ShareGoal | "" }
  | { type: "share_read"; path: string }
  | { type: "share_preview"; repo: string; code: string }
  | { type: "share_apply"; repo: string; code: string; picked: string[]; mods?: string[] }
  | { type: "share_undo"; repo: string }
  | { type: "achievements" }
  | { type: "share_setups"; repo: string }
  | { type: "dvr_mod_configs"; repo: string }
  | { type: "dvr_mod_config_save"; repo: string; path: string; changes: { id: string; from: string; to: string }[] }
  | { type: "dvr_mod_config_restore"; repo: string; path: string }
  | { type: "share_setup_save"; repo: string; name?: string }
  | { type: "share_setup_name"; repo: string; id: string; name: string }
  | { type: "share_setup_delete"; repo: string; id: string }
  | { type: "perf_check"; repo: string }
  | { type: "perf_test"; repo: string; step: PerfStep }
  | { type: "frame_fix"; repo: string; at: number; kind: FrameCauseKind; undo: boolean }
  | { type: "share_setup_added"; repo: string; id: string; added: string }
  | { type: "share_restore"; repo: string; id: string }
  | { type: "share_mod_back"; repo: string; id: string }
  | { type: "online_view"; repo?: string | null }
  | { type: "online_host"; repo: string; adapter: string; name?: string; password?: string }
  | { type: "online_check"; repo: string; text: string }
  | { type: "online_join"; repo: string; text: string }
  | { type: "online_ready"; repo: string }
  | { type: "online_fix"; repo: string; ids: string[] }
  | { type: "online_confirm"; repo: string; id: string }
  | { type: "online_get"; repo: string; id: string }
  | { type: "online_put_back"; repo: string }
  | { type: "online_arm"; repo: string }
  | { type: "online_end" }
  | { type: "online_password"; password: string }
  | { type: "online_link"; text: string }
  | { type: "online_discord_take" }
  | { type: "online_open_link" }
  | { type: "online_discord_answer"; user: string; accept: boolean }
  | { type: "online_known_good"; repo: string }
  | { type: "online_newest"; repo: string }
  | { type: "online_dismiss" }
  | { type: "set_auto_tune"; on: boolean }
  | { type: "pc_checks" }
  | { type: "pc_fix"; id: "pagefile" | "hags" }
  | { type: "set_larp_setting"; repo: string; key: string; value: string }
  | { type: "set_larp_settings"; repo: string; values: [string, string][] }
  | { type: "console_pro"; repo: string }
  | { type: "set_console_pro"; repo: string; on: boolean }
  | { type: "addons"; repo: string }
  | { type: "addon_set"; repo: string; id: string; on: boolean; confirmed?: boolean }
  | { type: "set_project_notes"; repo: string; notes: string }
  | { type: "save_preset"; repo: string; name: string; include_switches: boolean }
  | { type: "apply_preset"; repo: string; name: string | null }
  | { type: "delete_preset"; repo: string; name: string }
  | { type: "import_preset_file"; repo: string; path: string }
  | { type: "import_preset_text"; repo: string; text: string }
  | { type: "export_preset"; name: string; path: string }
  | { type: "preset_text"; name: string }
  | { type: "detected_preset"; repo: string }
  | { type: "choose_install_dir"; path: string }
  | { type: "use_default_install_dir" }
  | { type: "choose_cache_dir"; path: string }
  | { type: "use_default_cache_dir" }
  | { type: "choose_saves_dir"; path: string }
  | { type: "use_default_saves_dir" }
  | { type: "confirm_move"; answer: "move" | "keep" | "cancel" }
  | { type: "open"; what: "project_folder" | "backgrounds" | "workspace" | "update" | "cache" | "saves" | "mods" | "bindings" | "logs" | "agent_kit" | "dev_runs" | "harness" | "build_saves"; repo?: string }
  | { type: "export_log"; path: string; repo?: string }
  | { type: "check_update" }
  | { type: "download_update" }
  | { type: "restart_to_update" }
  | { type: "update_now" }
  | { type: "leave_update" }
  | { type: "dismiss_settings_notice" }
  | { type: "decline_found_game"; path: string }
  | { type: "dismiss_brought_over" }
  | { type: "saves_list"; repo: string }
  | { type: "checkpoint"; name: string; source: string }
  | { type: "import_save_zip"; path: string }
  | { type: "save_wgs_scan"; repo: string; folder: string }
  | { type: "save_wgs_import"; repo: string; folder: string; names: string[]; at?: number }
  | { type: "save_transfer_scan"; repo: string; folder?: string }
  | { type: "save_transfer_import"; repo: string; path: string; at?: number }
  | { type: "save_slots"; repo: string }
  | { type: "save_rename"; repo: string; slot: string; name: string; at?: number }
  | { type: "save_picture"; repo: string; slot: string }
  | { type: "save_backups"; repo: string }
  | { type: "back_up_story"; repo: string }
  | { type: "stories"; repo: string }
  | { type: "story_create"; repo: string; name: string; from: "mine" | "fresh" | "story"; source?: string }
  | { type: "story_rename"; repo: string; id: string; name: string }
  | { type: "story_delete"; repo: string; id: string }
  | { type: "story_export"; repo: string; id: string | null; name: string; path: string }
  | { type: "story_preview"; repo: string; path: string }
  | { type: "story_import"; repo: string; path: string; name: string }
  | { type: "switch_guide"; repo: string }
  | { type: "save_restore"; repo: string; id: string; at?: number }
  | { type: "export_save"; source: string; path: string }
  | { type: "delete_save"; path: string }
  | { type: "accept_notice" }
  | { type: "storage_scan" }
  | { type: "clear_cache"; repo: string }
  | { type: "mod_add"; path: string }
  | { type: "mod_set_on"; entry: string; on: boolean }
  | { type: "mod_remove"; entry: string }
  | { type: "vice_mods"; refresh?: boolean }
  | { type: "vice_mods_install" }
  | { type: "vice_mods_open" }
  | { type: "vice_mods_vault_free" }
  | { type: "vice_mods_vault_open" }
  | { type: "vice_mods_install_mod"; owner: string; slug: string }
  | { type: "vice_mods_send"; link: ViceModsLink }
  | { type: "vice_mods_preset"; repo: string; preset: string | null }
  | { type: "vice_mods_folder"; repo: string }
  | { type: "reshade_check"; again?: boolean }
  | { type: "reshade_install"; repo: string }
  | { type: "reshade_set_on"; repo: string; on: boolean }
  | { type: "reshade_remove"; repo: string }
  | { type: "reshade_adopt"; repo: string }
  | { type: "reshade_package"; repo: string; name: string; on: boolean }
  | { type: "reshade_look"; repo: string; look: ReshadeLook }
  | { type: "reshade_tune"; repo: string; id: string; value: number }
  | { type: "reshade_performance"; repo: string; on: boolean }
  | { type: "reshade_repair"; repo: string }
  | { type: "get_nvidia_files" }
  | { type: "set_fsr_dll"; path: string | null }
  | { type: "set_mac_runner"; runner: MacRunnerChoice }
  | { type: "clear_previous"; repo: string }
  | { type: "set_language"; language: string | null }
  | { type: "set_system_languages"; languages: string[] }
  | { type: "bench_share"; repo: string; at: number; log: boolean }
  | { type: "bench_save_log"; repo: string; at: number }
  | { type: "bench_community"; repo: string }
  | { type: "leaderboard" }
  | { type: "story_saves" }
  | { type: "story_save_get"; file: string }
  | { type: "set_never_ask_share"; value: boolean }
  | { type: "set_discord_presence"; value: boolean }
  | { type: "set_discord_show"; show: string }

export interface UpdateNotes {
  base: string
  head: string
  url: string
  total: number
  files: number
  partial: boolean
  category: "maintenance" | "other"
  commits: { sha: string; title: string; parent_count: number }[]
}

export interface Achievements {
  sources: number
  reached: { id: number; percent: number; at: number | null }[]
}

export interface ModConfigEntry {
  id: string
  section: string
  key: string
  value: string
  kind: "flag" | "number" | "text"
  about: string
}

export interface ModConfigFile {
  path: string
  name: string
  file: string
  mod: string | null
  entries: ModConfigEntry[]
  changed: boolean
}

export interface ProjectVersions {
  kind: "commits" | "releases"
  versions: {
    id: string
    commit: string | null
    tag: string | null
    title: string
    date: string | null
    prerelease: boolean
    here?: number
  }[]
}

export interface BenchShare {
  title: string
  payload: string
  pretty: string
  url: string
  in_link: boolean
  log_ready: boolean
}

export interface BenchBucket {
  build: string
  yours: boolean
  cfg: { rt: boolean | null; up: string | null; fg: boolean | null; run: string | null; os: string | null }
  gpu: string
  n: number
  pcs: number
  level: "none" | "early" | "full"
  fps: { med: number; iqr: [number, number]; p1: number; n: number } | null
  hours: number | null
  crashes_per_hour: number | null
  mem: { ram_med: number | null; ram_p90: number | null; vram_med: number | null; vram_p90: number | null; vram_limit_share: number | null } | null
  tel: { ttff_med: number | null; pcache_hit_med: number | null; prefused_share: number | null; devrm_per_hour: number | null; dips_per_hour_med: number | null } | null
  kp: Record<string, number> | null
}

export interface CommunityView {
  status: "missing" | "ready"
  fetching: boolean
  generated: string | null
  threshold: { early: number; accounts: number; pcs: number }
  your_class: string | null
  matched: "model" | "tier" | null
  yours: number | null
  classes: { gpu: string; rows: BenchBucket[] }[]
}

export type ReshadeLook = "none" | "sharp" | "vivid" | "cinematic" | "custom" | "own"
export interface ReshadeTune {
  id: string
  value: number
  min: number
  max: number
  step: number
}

export interface ReshadePackage {
  name: string
  description: string
  repository: string | null
  required: boolean
  recommended: boolean
  installed: boolean
}

export interface ReshadeView {
  installed: boolean
  on: boolean
  version: string | null
  foreign: boolean
  other: boolean
  adopted: boolean
  missing: boolean
  look: ReshadeLook
  packages: string[]
  performance?: boolean
  repair?: boolean
  failed_effects?: string[]
  tune?: ReshadeTune[] | null
  latest: string | null
  update: boolean
  checked: boolean
  busy: string | null
  waiting: boolean
  error: string | null
  package_list: ReshadePackage[]
}

export interface ActivityInfo {
  id: string
  author: string | null
  rank: number | null
  score: number | null
  score_delta: number | null
  confidence: "high" | "medium" | "low" | string | null
  coverage: number | null
  status: string | null
  os: string | null
  bench_gpu: string | null
  reference_rig: boolean
  events_7d: number | null
  last_event_at: string | null
  updated_at: string | null
}

export interface ActivityEvent {
  kind: "commit" | "release" | "tag" | "fork" | string
  title: string
  actor: string | null
  created_at: string
  time_is_estimate: boolean
  source_url: string | null
  url: string | null
}

export interface ActivityFeed {
  events: ActivityEvent[]
  url: string | null
}

export interface FoundBuild {
  folder: string
  repo: string
  name: string
  how: "remote" | "name"
  checkout: boolean
  program: string | null
  skip: "installed" | "duplicate" | null
}

export interface AdoptedBuild {
  repo: string
  error: string | null
}

export type BoardNote = "other_card" | "no_reports" | "crashes" | "tested_on_yours" | "verified" | "taken_down" | "retired"

export interface BoardRow {
  repo: string
  name: string
  percent: number
  score: number
  pcs: number
  hours: number
  fps: number | null
  fps_yours: number | null
  crashes_per_hour: number | null
  lab: number | null
  works: number | null
  verified: boolean
  stars: number | null
  downloads: number | null
  story: number | null
  taken_down: boolean
  made_for: string[]
  fits: boolean
  installed: boolean
  notes: BoardNote[]
  bench_fps?: number | null
  bench_pcs?: number
  listed_fps?: number | null
  commits7d?: number | null
  proven?: boolean
}

export interface Leaderboard {
  yours: { vendor: string; rows: BoardRow[] }
  boards: { vendor: string; rows: BoardRow[] }[]
  tier: string | null
  card: string | null
  generated: string | null
  refreshed?: number | null
  fetching: boolean
}

export interface LiveCollapse {
  minute: number
  wait_ms: number
  best_wait_ms: number
  fps: number
  best_fps: number
  by_port: boolean
  steps: boolean
}

export interface LiveStats {
  fps: number | null
  frame_ms: number | null
  low_fps: number | null
  vram_used_mb: number | null
  vram_budget_mb: number | null
  gpu_busy: number | null
  making: number | null
  history: number[]
  collapse: LiveCollapse | null
}

export type StoryStatus = {
  copying: boolean
  has_story: boolean
  last_copy: number | null
  failed: { at: number | null; reason: string | null; code: string; text: string } | null
  over_budget: number | null
}

export type PerfStep = "start" | "stop" | "keep_off" | "put_back" | "dismiss"

export type PerfModKind = "dvr" | "file"

export interface PerfMod {
  id: string
  name: string
  version: string
  kind: PerfModKind
  on: boolean
}

export interface PerfChange {
  id: string
  name: string
  kind: PerfModKind
  how: "added" | "updated" | "switched_on"
  from: string | null
  to: string
}

export interface PerfStats {
  rows: number
  secs: number
  median: number
  mean: number
  low: number
  prep: number
  gpu: number
  draws: number
}

export interface PerfFall {
  at: number
  into: number
  before: number
  after: number
  lasted: number
}

export type PerfVerdict =
  | { kind: "unmeasured" }
  | { kind: "short"; secs: number }
  | { kind: "first" }
  | { kind: "test"; step: number }
  | { kind: "steady"; base: number; base_at: number; pct: number }
  | { kind: "drop"; base: number; base_at: number; pct: number; changes: PerfChange[]; start_like_before: boolean }

export interface PerfSession {
  at: number
  port: string
  version: string | null
  build: string | null
  settings: string
  settings_moved: boolean
  mods: PerfMod[]
  stats: PerfStats | null
  counts: boolean
  fall: PerfFall | null
  waits: number
  test: number | null
  verdict: PerfVerdict
  frames?: PerfFrames | null
}

export type FrameCauseKind = "frame_generation" | "card_memory" | "frame_warp" | "neural_rendering" | "shaders" | "settings_moved" | "unclear"

export interface FrameChange {
  key: string
  to: string
  from?: string | null
}

export interface FrameCause {
  kind: FrameCauseKind
  weight: number
  fix: FrameChange[]
  applied: boolean
}

export interface FrameFacts {
  fps: number | null
  low: number | null
  minutes: number | null
  generation: number
  cap: number | null
  cap_in_file: boolean
  caps: number[]
  frame_warp: boolean
  neural: boolean
  ray_reconstruction: boolean
  textures: string
  mode?: string
  card_gb: number | null
  memory: number | null
  over_budget: number
  pressure: number
  moved: boolean
  waits: number
  settable: boolean
}

export interface PerfFrames {
  facts: FrameFacts
  causes: FrameCause[]
}

export type FrameFixAnswer = { ok: true } | { ok: false; reason: "playing" | "gone" | "refused"; detail?: string }

export interface PerfSuspect {
  id: string
  name: string
  kind: PerfModKind
}

export type PerfPhase = "running" | "found" | "not_mods" | "several" | "changed" | "stopped"

export interface PerfTestView {
  phase: PerfPhase
  step: number
  off: string[]
  left: string[]
  suspects: PerfSuspect[]
  base: number
  bad: number
  results: { step: number; off: string[]; fps: number; back: boolean }[]
  culprit: PerfSuspect | null
  cancel: boolean
  kept_off: boolean
  stuck: string[]
  skipped: string[]
  note: "short" | "interrupted" | null
  active: boolean
}

export interface PerfView {
  sessions: PerfSession[]
  test: PerfTestView | null
  playing: boolean
}

export type PerfAnswer = { ok: true } | { ok: false; reason: "no_mods" | "no_drop" | "running" | "no_changes" | "playing" | "files"; detail?: string }
