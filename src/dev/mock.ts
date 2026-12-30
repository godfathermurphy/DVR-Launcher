import { isLocale, systemLocale } from "@/i18n/locales"
import type { ControlsFamily, ControlsKind, ControlsView } from "@/lib/types"
import { BUILD_NOW, mockCommunity, mockSessions, mockShare } from "./mock-bench"
import { MOCK_NO_LOADER, mockChoosePreset, mockFreeVault, mockViceMods, mockViceModsBuild } from "./mock-vicemods"
import { mockOnline, mockOnlineBadge } from "./mock-online"
import { HOST_CARS, mockCarName, mockCarNotes, mockCarRestore, mockCars } from "./mock-cars"
import { mockBackUp, mockSaveBackups, mockSavePicture, mockSaveRename, mockSaveRestore, mockSaveSlots, mockTransferImport, mockTransferScan, mockWgsImport, mockWgsScan } from "./mock-saves"
import { mockBenchmark, mockBenchmarkRemove, mockBenchmarkStart, mockBenchmarkStop } from "./mock-benchmark"
import { mockFrameFix, mockPerfStep, mockPerfView } from "./mock-perf"
import { mockNeuralFetch, mockNeuralGet, mockNeuralRemove, mockNeuralStop, mockNeuralView } from "./mock-neural"
import { mockArabicStep, mockEnmaApplied, mockTranslationInstall, mockTranslationRemove, mockTranslationSet, mockTranslationSource, mockTranslationView } from "./mock-translation"
import { mockOwnCancel, mockOwnCheck, mockOwnInstall, mockOwnLib, mockOwnRun, mockOwnView } from "./mock-own"
import { mockCoop, mockStories, mockStoryCreate, mockStoryDelete, mockStoryExport, mockStoryImport, mockStoryPlayed, mockStoryPreview, mockStoryRename } from "./mock-stories"
import type { FoundBuild, LarpSettingsView, GameOffer } from "@/lib/types"
import type { Action, ActivityFeed, AutoTuneView, CacheSource, CacheWay, LarpOption, AddonView, ReshadeLook, ReshadePackage, ReshadeView, AgentEvent, AgentEventsView, DevToolView, DownloadFile, DvrFamily, ProblemGroup, DvrModState, DvrModUpdate, DvrModsView, DvrRuntime, DvrRuntimes, Graphics, HarnessScenarios, HarnessSummary, JobProgress, LinkProbe, LogView, MacRunner, NvCacheView, NvPort, PlacesView, MacRunnerChoice, Project, ProjectVersions, ResponsibilityId, Snapshot, StageKind, StorageView, SwitchGuide, UpdateNotes } from "@/lib/types"

const CONTROLLER_CONTROLS: { id: string; label: string; default_key: number }[] = [
  { id: "menu", label: "Menu", default_key: 0x1b }, { id: "view", label: "View", default_key: 0x09 },
  { id: "a", label: "A", default_key: 0x0d }, { id: "b", label: "B", default_key: 0x08 },
  { id: "x", label: "X", default_key: 0x58 }, { id: "y", label: "Y", default_key: 0x59 },
  { id: "up", label: "D-pad up", default_key: 0x26 }, { id: "down", label: "D-pad down", default_key: 0x28 },
  { id: "left", label: "D-pad left", default_key: 0x25 }, { id: "right", label: "D-pad right", default_key: 0x27 },
  { id: "left_shoulder", label: "Left shoulder", default_key: 0x51 }, { id: "right_shoulder", label: "Right shoulder", default_key: 0x45 },
  { id: "left_stick_click", label: "Left stick click", default_key: 0x46 }, { id: "right_stick_click", label: "Right stick click", default_key: 0x48 },
  { id: "left_stick_up", label: "Left stick up", default_key: 0x57 }, { id: "left_stick_left", label: "Left stick left", default_key: 0x41 },
  { id: "left_stick_down", label: "Left stick down", default_key: 0x53 }, { id: "left_stick_right", label: "Left stick right", default_key: 0x44 },
  { id: "right_stick_up", label: "Right stick up", default_key: 0x49 }, { id: "right_stick_left", label: "Right stick left", default_key: 0x4a },
  { id: "right_stick_down", label: "Right stick down", default_key: 0x4b }, { id: "right_stick_right", label: "Right stick right", default_key: 0x4c },
  { id: "left_trigger", label: "Left trigger", default_key: 0x5a }, { id: "right_trigger", label: "Right trigger", default_key: 0x43 },
]

const SAMPLE: { name: string; repo: string; gpu: string[]; fps: number | null; render: number | null; verified: boolean; summary: string }[] = [{"name":"Kelvaroq","repo":"stellarr-studio/kelvaroq","gpu":["NVIDIA"],"fps":10,"render":0.25,"verified":false,"summary":"Kelvaroq is a public Rust runtime built on VIctory and victory-fork. It adds rendering patches and measured submission improvements, and runs the game through the prologue and first mission."},{"name":"Belobug","repo":"Belobug/VIctory-Belobug-AMD","gpu":["AMD"],"fps":22,"render":0.8,"verified":true,"summary":"Belobug's VIctory fork runs on AMD Radeon and is now very playable: about 22 fps on average with no crashes, using about 30 GB of RAM and 12 GB of video memory. Its lit open world plays through missions, with story progress rated 80%, level with CGBJ, and its picture is rated just below DexNom's. Its README hasn't caught up yet: it still reports 5-7 fps."},{"name":"DexNom","repo":"DexNom/VIctory","gpu":["AMD"],"fps":3,"render":0.85,"verified":true,"summary":"DexNom Runtime, a fork of VIctory for AMD Radeon, tested on a Radeon RX 7900 XTX. It builds on ZSlayerHQ's victory-world-runtime with its own fixes for shaders, texture streaming and GPU memory. PortWatch has seen it running with ray-traced lighting working, the first AMD build on our board to get it. Its picture is the best-rated on our board, though lighting and materials still have problems, and it plays through missions at about 3-4 fps (about 1 fps with ray tracing on), rarely crashing."},{"name":"Uilian","repo":"uiliannn/VItoriaBr","gpu":["NVIDIA"],"fps":4,"render":0.2,"verified":false,"summary":"Uilian's VItoriaBr, built on hyphennn's victory-fork with his own NVIDIA work and streamed live on YouTube. On stream it reaches Jason's first mission, \"Gone Fishing\", with poor rendering, up to 4 fps and few crashes."},{"name":"AvatarManz","repo":"avatarmanz/VIctory-7900XTX","gpu":["AMD"],"fps":16,"render":0.7,"verified":true,"summary":"AvatarManz's fork of VIctory, tuned for speed on an AMD Radeon RX 7900 XTX. It brings victory-fork's, DexNom's and Belobug's work together on VIctory and adds its own speed-ups: the game's draw calls translated on eight threads of its own, frames prepared on a separate thread, and textures uploaded on their own queue. PortWatch has verified it: the game runs at about 16 fps on average in game, with sound, as far into the story as the leading builds. Its README measures 13-22 fps indoors and on the first boat mission, and a 41-minute session without a crash."},{"name":"hyphennn","repo":"fxceless/victory-fork","gpu":["NVIDIA"],"fps":3,"render":0.7,"verified":false,"summary":"hyphennn's fork of VIctory (formerly victory-gta6), with his own rendering and speed fixes. On his Rumble streams the prologue plays with ray-traced lighting, detailed textures and hair at about 3 fps; the README still lists shadows as black. Self-reported."},{"name":"VIctory","repo":"Marvisak/VIctory","gpu":["AMD"],"fps":1,"render":0,"verified":false,"summary":"Marvis's Rust layer runs the game natively. The owner reports controlled gameplay is now reachable, though the build remains unstable; the README still says it is not playable and reports about 1 fps in the world."},{"name":"xbox-emulator","repo":"omonkeyz/xbox-emulator","gpu":[],"fps":0,"render":0,"verified":false,"summary":"Rust runtime that runs dumped Xbox Series builds as normal Windows processes, continuing the TomBox project. It reports Trackmania races driving at about 60 fps and Terraria reaching its world, plus Fortnite's lobby. Self-reported."},{"name":"XCL","repo":"xcl-dev/xcl","gpu":["AMD","NVIDIA"],"fps":0,"render":0,"verified":false,"summary":"Wine-style layer running game code natively. On its main branch the game gets past its menus into the world for several testers, but the screen stays on a loading spinner and a GPU watchdog ends the run. Unverified."},{"name":"ScarlettX","repo":"Freminet/ScarlettX","gpu":[],"fps":0,"render":0,"verified":false,"summary":"Clean-room high-level emulator of the Scarlett OS and GDK runtime. It reports two retail Xbox Series games, Concept Destruction and Unicorn Overlord, playable on Windows."},{"name":"TuxBox","repo":"brcly/TuxBox","gpu":["NVIDIA"],"fps":0,"render":0,"verified":false,"summary":"Native-first layer for unpacked Xbox Series games, tested mostly on Linux through Proton. the game reported its own state as \"Game Running\" in the story intro before crashing after about ten minutes, but no picture past the player-selection prompt is shown. Self-reported."},{"name":"OpenScarlett","repo":"californiaAlmonds/OpenScarlett","gpu":["NVIDIA","Intel"],"fps":0,"render":0,"verified":false,"summary":"MIT-licensed C++20 translation layer targeting D3D12 and Vulkan. It now claims 17 boot stops cleared on a retail title it doesn't name, with no run record or frame shown, so no the game milestone yet."},{"name":"scarlett-layer","repo":"jadeowaowa/scarlett-layer","gpu":["NVIDIA"],"fps":0,"render":0,"verified":false,"summary":"Loader plus injected hook DLL that redirects console-only calls to Windows shims, with its own d3d12_xs wrapper and shader lifter. It reports Terraria's GDK build rendering its menus with audio; no gameplay yet."},{"name":"Xbox2Windows","repo":"R0Y00/Xbox2Windows","gpu":["NVIDIA","AMD","Intel"],"fps":0,"render":0,"verified":false,"summary":"Static recompilation research turning Xbox Series code and shaders into Windows C++ and DXIL, with over 50 contributors. Footage the project shared shows the game's menus, unstable. Its README now reports a modified diagnostic exe playing the intro and setup text; the original exe and the menus remain unverified."},{"name":"SandBar","repo":"SandBar-developer/VIctory-SandBar","gpu":["NVIDIA"],"fps":0,"render":0,"verified":false,"summary":"SandBar puts the game's memory in the card's own memory through Resizable BAR, using Direct3D 12 GPU upload heaps: Windows 11 24H2 or newer, with Resizable BAR on. Self-reported."}]

const params = new URLSearchParams(location.search)

const UPDATE_BYTES = 18_400_000
const update = {
  state: (params.get("update") === "limited" ? "failed" : params.get("update") ? "available" : "current") as Snapshot["updater"]["state"],
  got: 0,
  limited: params.get("update") === "limited",
}
function mockDownload() {
  update.state = "downloading"
  update.got = 0
  let wait = 8
  const tick = setInterval(() => {
    if (wait-- > 0) return changed()
    update.got = Math.min(UPDATE_BYTES, update.got + 160_000 + Math.random() * 360_000)
    if (params.get("update") === "fail" && update.got > UPDATE_BYTES / 2) {
      update.state = "failed"
      clearInterval(tick)
    } else if (update.got >= UPDATE_BYTES) {
      update.state = "downloaded"
      clearInterval(tick)
    }
    changed()
  }, 140)
}
const mode = params.get("state") ?? "ready"
const listeners = new Set<() => void>()
const changed = () => listeners.forEach((l) => l())

const platform = (params.get("platform") ?? (navigator.userAgent.includes("Mac") ? "macos" : "windows")) as "macos" | "windows" | "linux"
const graphics: Graphics = {
  series_s: true,
  render_scale: 0.5,
  fix_8gb: true,
  bright_shadows: true,
  fullscreen: false,
  output: "Default",
  memory: "Normal",
  runtime: { dlss_model: null, fsr_auto_exposure: true, smooth_shaders: false, frame_rate: null, stream_budget: false, skip_intro: true, controls: "auto" },
}

const MOCK_HARNESS_VERDICTS: HarnessSummary[] = [
  { file: "Belobug_VIctory-Belobug-AMD-20261130T201500Z.json", repo: "Belobug/VIctory-Belobug-AMD", scenario: "smoke", result: "fail", finished_at: 1796156100, duration_s: 41.2, reasons: ["Fail marker /0x887A0006/ at 41 s: host GPU device removed (0x887A0006)"] },
  { file: "Belobug_VIctory-Belobug-AMD-20261130T193000Z.json", repo: "Belobug/VIctory-Belobug-AMD", scenario: "boot", result: "pass", finished_at: 1796153400, duration_s: 60, reasons: [] },
]

const MOCK_DEV_TOOLS: Omit<DevToolView, "install">[] = [
  { id: "node", name: "Node.js", tier: "recommended", found: true, installable: true, page: "https://nodejs.org/en/download" },
  { id: "python", name: "Python", tier: "recommended", found: true, installable: true, page: "https://www.python.org/downloads/" },
  { id: "cmake", name: "CMake", tier: "recommended", found: false, installable: true, page: "https://cmake.org/download/" },
  { id: "ninja", name: "Ninja", tier: "recommended", found: false, installable: true, page: "https://ninja-build.org" },
  { id: "llvm", name: "LLVM (clang, lld)", tier: "recommended", found: false, installable: true, page: "https://releases.llvm.org" },
  { id: "sccache", name: "sccache", tier: "recommended", found: false, installable: true, page: "https://github.com/mozilla/sccache" },
  { id: "gh", name: "GitHub CLI", tier: "recommended", found: true, installable: true, page: "https://cli.github.com" },
  { id: "vscode", name: "Visual Studio Code", tier: "recommended", found: true, installable: true, page: "https://code.visualstudio.com" },
  { id: "claude", name: "Claude Code", tier: "optional", found: false, installable: true, page: "https://docs.claude.com/en/docs/claude-code/overview" },
  { id: "codex", name: "Codex CLI", tier: "optional", found: false, installable: true, page: "https://github.com/openai/codex" },
  { id: "gemini", name: "Gemini CLI", tier: "optional", found: false, installable: true, page: "https://github.com/google-gemini/gemini-cli" },
  { id: "rea", name: "REA", tier: "optional", found: false, installable: true, page: "https://github.com/morluto/rea" },
  { id: "ghidra", name: "Ghidra", tier: "optional", found: false, installable: false, page: "https://ghidra-sre.org" },
  { id: "renderdoc", name: "RenderDoc", tier: "optional", found: false, installable: true, page: "https://renderdoc.org" },
  { id: "windbg", name: "WinDbg", tier: "optional", found: false, installable: true, page: "https://aka.ms/windbg/download" },
  { id: "procdump", name: "ProcDump", tier: "optional", found: false, installable: true, page: "https://learn.microsoft.com/sysinternals/downloads/procdump" },
]

const state = {
  proxyUrl: "",
  selected: (params.get("select") ?? SAMPLE[1]?.repo ?? null) as string | null,
  gpu: 0,
  showNuked: false,
  listSort: 0,
  includeExact60Fps: false,
  resetPersonalFps: new Set<string>(),
  listTier: 0,
  specRam: null as number | null,
  specVram: null as number | null,
  installed: new Set(mode === "fresh" || params.get("builds") === "none" ? [] : [SAMPLE[1]?.repo, SAMPLE[4]?.repo, ...(params.get("vicemods") ? [MOCK_NO_LOADER] : [])]),
  gameDir: mode === "fresh" ? "" : "D:\\Games\\Scarlett",
  gameOffer: (params.get("offer") ? { dir: "E:\\Games\\GTA6 Arabic", launcher: "Americas Launcher" } : null) as GameOffer | null,
  toolsReady: mode !== "fresh",
  runtimesFound: new Set<string>(mode === "fresh" ? ["d3d12", "directx9"] : ["d3d12", "vcredist", "dotnet8", "directx9"]),
  runtimeInstalls: {} as Record<string, DvrRuntime["install"]>,
  autoTuneOff: false,
  nvidiaBusy: false,
  modJobs: {} as Record<string, DvrModState["job"]>,
  modsInstalled: { worldsmith: { id: "worldsmith", tag: "v2026.12.09", sha256: "", verified: false, family: "larp", files: [], tool: null, off: false, by: null, version: null } } as Record<string, DvrModState["installed"]>,
  nvidiaReady: false,
  job: (mode === "job" || params.get("queue")
    ? { repo: params.get("jobrepo") ?? SAMPLE[0]?.repo ?? "", stage: params.get("stage") ?? "Building (the first time takes several minutes)", progress: mode === "job" ? { phase: (params.get("phase") ?? "compiling") as JobProgress["phase"], done: 812, total: 2410, failed: 0 } : null }
    : null) as null | { repo: string; stage: string; failed?: boolean; done?: boolean; progress?: JobProgress | null },
  log: mode === "job" ? Array.from({ length: 40 }, (_, i) => `   Compiling crate-${i} v0.${i}.0`) : [] as string[],
  graphics,
  overrides: new Map<string, Graphics>(),
  keepGame: new Set<string>(),
  reshade: new Map<string, { on: boolean; look: ReshadeLook; packages: string[]; adopted?: boolean }>(
    params.get("reshade") && params.get("reshade") !== "other" && SAMPLE[1] ? [[SAMPLE[1].repo, { on: true, look: "sharp", packages: ["Standard effects", "SweetFX by CeeJay.dk"] }]] : [],
  ),
  addons: new Map<string, Set<string>>(),
  larpSettings: new Map<string, Map<string, string>>(),
  controlsPreset: new Set<string>(params.get("gta5") === "on" && SAMPLE[1] ? [SAMPLE[1].repo] : []),
  controlsSensitivity: new Map<string, number>(),
  controlsBackups: new Set<string>(),
  branches: new Map<string, string>(),
  notes: new Map<string, string>(),
  favorites: new Set<string>(params.get("favorites")?.split(",")),
  watched: new Set<string>(params.get("watched")?.split(",")),
  bulk: (params.get("queue")
    ? { kind: "install", running: true, total: 4, done: 0, waiting: [SAMPLE[2]?.repo, SAMPLE[3]?.repo, SAMPLE[5]?.repo].filter((r): r is string => !!r), current: SAMPLE[0]?.repo ?? null, failed: [] }
    : null) as Snapshot["bulk"],
  warm: false,
  fastShaders: true,
  readAhead: true,
  prepareAfterUpdate: false,
  shareReports: false,
  playOnOpen: !!params.get("autoplay"),
  autoplay: (params.get("autoplay") ? SAMPLE[1]?.repo ?? null : null) as string | null,
  notice: params.get("notice") !== "0",
  skipUpdateWarning: false,
  agentAccess: false,
  developer: { on: false, keep_log_history: false, verbose_builds: false, diagnostics_builds: false },
  agentRunner: { on: false, agent: "claude", auto: false, repo: "", running: false, events: [] as AgentEvent[], pending: [] as string[] },
  devInstalls: {} as Record<string, "running" | "done">,
  harnessOn: false,
  harnessVerdicts: MOCK_HARNESS_VERDICTS,
  neverAskShare: false,
  discordPresence: false,
  discordShow: "full" as "full" | "port" | "game" | "launcher",
  ingameBar: false,
  startHold: true,
  playMode: true,
  quitHotkey: "Alt+F4",
  controllerKeysOn: false,
  psPadsOn: false,
  controllerBindings: {} as Record<string, number>,
  mods: (params.get("mods") === "0"
    ? []
    : [
        { entry: "fps-overlay.dll", bytes: 412_160 },
        { entry: "photo-mode.dll.off", bytes: 1_284_096 },
      ]) as { entry: string; bytes: number }[],
  acknowledged: [] as ResponsibilityId[],
  trusted: [] as string[],
  macRunner: { kind: "none", bottle: "", wine: "", prefix: "", metalfx: false, streamline_dir: "", proton: "" } as MacRunnerChoice,
  language: (isLocale(params.get("lang")) ? params.get("lang") : null) as string | null,
  systemLanguages: [] as string[],
  picked: new Map<string, { built: string; previous: string }>(),
  generation: 0,
  stopped: false,
  cacheAnswered: new Set<string>(),
  broughtOver: (params.get("brought")
    ? { from: ["VILauncher"], settings: true, pictures: 3, builds: ["ReVIctory", "Darner"], saves: 2, ready: true }
    : null) as Snapshot["brought_over"],
}

const MOCK_CACHE = {
  path: "C:\\Users\\you\\AppData\\Local\\CNF-Larp-Community\\cache",
  launcher: "Americas Launcher",
  label: "LarpCity v1.3.0 - Windows NVIDIA (UPDATE)",
  files: 41231,
  bytes: 9_985_798_963,
}

let cacheTimer: ReturnType<typeof setInterval> | null = null

function mockCacheFrom(repo: string, installed: boolean, index: number): CacheSource[] {
  const mode = params.get("cache")
  if (!mode || !installed || index !== 1 || state.cacheAnswered.has(repo)) return []
  return [{ path: MOCK_CACHE.path, launcher: mode === "pc" ? "" : MOCK_CACHE.launcher, label: MOCK_CACHE.label, same_drive: mode !== "other" }]
}

function mockTakeCache(repo: string, how: CacheWay) {
  state.generation++
  state.stopped = false
  if (cacheTimer) clearInterval(cacheTimer)
  const finish = (stage: string, failed = false) => {
    if (cacheTimer) clearInterval(cacheTimer)
    cacheTimer = null
    if (!failed) state.cacheAnswered.add(repo)
    state.job = { repo, stage, failed, done: true }
    changed()
    setTimeout(() => {
      state.job = null
      changed()
    }, 600)
  }
  if (how === "move") {
    state.job = { repo, stage: "Moving the shader cache" }
    setTimeout(() => finish("Shader cache moved: ready to play"), 400)
    return
  }
  let done = 0
  cacheTimer = setInterval(() => {
    done = Math.min(MOCK_CACHE.bytes, done + MOCK_CACHE.bytes / 60)
    state.job = { repo, stage: "Copying the shader cache", progress: { phase: "copying", done: Math.round(done), total: MOCK_CACHE.bytes, failed: 0 } }
    changed()
    if (done >= MOCK_CACHE.bytes) finish(params.get("cachefail") ? "The shader cache changed while it was being copied, so the copy was removed and nothing was changed. Close the other launcher and its game, then try again." : "Shader cache copied: ready to play", !!params.get("cachefail"))
  }, 100)
}

let engineChosen = ["native", "missing", "unused"].includes(params.get("engine") ?? "")

const mockEngine = (kind: string | null) => ({ native: engineChosen, there: kind !== "missing", missing: kind === "missing" ? ["make-pack.exe"] : [], ready: kind === "ready", made: kind === "ready", needs_gb: kind === "ready" ? 0 : 11, free_gb: kind === "full" ? 5 : 220, drive: "F:" })

const opened = Math.floor(Date.now() / 1000)

if (params.get("playing")) state.job = { repo: params.get("playing")!, stage: "Playing" }

function mockProgress(repo: string, steps: { stage: string; phase: JobProgress["phase"]; total: number | null; ticks: number; line?: (n: number) => string }[], done: () => void) {
  let step = 0
  let tick = 0
  const timer = setInterval(() => {
    const s = steps[step]
    if (!s) {
      clearInterval(timer)
      return done()
    }
    tick++
    const count = s.total === null ? tick * 1000 : Math.round((s.total * tick) / s.ticks)
    state.job = { repo, stage: s.stage, progress: { phase: s.phase, done: count, total: s.total, failed: 0 } }
    if (s.line) state.log.push(s.line(tick))
    if (tick >= s.ticks) {
      step++
      tick = 0
    }
    changed()
  }, 100)
}

function stageKind(stage: string, failed = false): StageKind {
  if (failed && !stage.startsWith("Update failed:")) return "failed"
  if (!stage) return "none"
  if (stage === "Playing") return "playing"
  if (stage.startsWith("Update failed:")) return "update_failed"
  if (stage === "Waiting for the other build to finish") return "queued"
  if (stage.startsWith("Preparing the game's shaders") || stage.startsWith("Preparing the pipelines of earlier runs")) return "warming"
  for (const [prefix, kind] of [["Downloading", "downloading"], ["Building", "building"], ["Warming", "warming"], ["Installing tools", "installing_tools"], ["Uninstalling", "uninstalling"], ["Moving", "moving"], ["Extracting", "importing"], ["Checking", "checking"]] as const) {
    if (stage.startsWith(prefix)) return kind
  }
  return "other"
}

const RESHADE_PACKAGES: Omit<ReshadePackage, "installed">[] = [
  { name: "Standard effects", description: "A small set of utility effects (DisplayDepth, UIMask, ...)", repository: "https://github.com/crosire/reshade-shaders/tree/slim", required: true, recommended: true },
  { name: "SweetFX by CeeJay.dk", description: "The original SweetFX shader collection (LumaSharpen, SMAA, ...)", repository: "https://github.com/CeeJayDK/SweetFX", required: false, recommended: true },
  { name: "Legacy effects", description: "Effects known from previous ReShade versions (AmbientLight, ...)", repository: "https://github.com/crosire/reshade-shaders/tree/legacy", required: false, recommended: false },
  { name: "OtisFX by Otis_Inf", description: "A set of effects for virtual photographers (Cinematic DOF, ...)", repository: "https://github.com/FransBouma/OtisFX", required: false, recommended: false },
  { name: "FXShaders by luluco250", description: "Various bloom effects, Flashlight, ...", repository: "https://github.com/luluco250/FXShaders", required: false, recommended: false },
]

function reshadeView(repo: string): ReshadeView | null {
  if (platform !== "windows") return null
  const r = state.reshade.get(repo)
  const other = !r && params.get("reshade") === "other"
  return {
    installed: !!r,
    on: r?.on ?? false,
    version: r || other ? "6.7.3" : null,
    foreign: false,
    other,
    adopted: !!r?.adopted,
    missing: false,
    look: r?.look ?? "none",
    packages: r?.packages ?? [],
    latest: "6.8.0",
    update: !!r,
    checked: true,
    busy: null,
    waiting: false,
    error: null,
    package_list: RESHADE_PACKAGES.map((p) => ({ ...p, installed: !!r?.packages.includes(p.name) })),
  }
}

function project(s: (typeof SAMPLE)[number], index: number): Project {
  const installed = state.installed.has(s.repo)
  const fromRelease = installed && index === 1 && !!params.get("release")
  return {
    ...s,
    favorite: state.favorites.has(s.repo),
    watched: state.watched.has(s.repo),
    personal_fps: installed && !state.resetPersonalFps.has(s.repo) ? (state.includeExact60Fps ? 38.7 : 37.2) : null,
    playtime: installed ? "1h 18m" : null,
    build_job: null,
    highlights: index === 1 ? ["Open world renders lit, with textures, people and vehicles", "Plays through story missions without crashing"] : [],
    blockers: index === 1 ? ["About 3 fps in busy streets", "Needs 30 GB of system memory"] : [],
    advice: [],
    listing: {
      id: `mock-${index}`,
      url: `https://activity.wtf/builds/mock-${index}`,
      activity: index === 4 ? null : {
        id: `mock-${index}`,
        author: ["skuza-oss", "marvisak", "figa-0", "ellion369"][index % 4],
        rank: index + 1,
        score: index === 3 ? null : Math.max(20, 86 - index * 9),
        score_delta: index === 0 ? 3 : index === 1 ? -2 : null,
        confidence: (["high", "medium", "low"] as const)[index % 3],
        coverage: index === 3 ? 0.2 : 0.9 - index * 0.1,
        status: index < 2 ? "Playable" : index === 2 ? "Boots" : "In progress",
        os: index === 5 ? "linux" : "windows",
        bench_gpu: index === 3 ? null : index % 2 ? "AMD Radeon RX 7800 XT 16 GB" : "NVIDIA RTX 5050 Laptop 8 GB",
        reference_rig: index === 0,
        events_7d: index * 3 + 1,
        last_event_at: new Date(Date.now() - (index + 1) * 3_600_000 * 7).toISOString(),
        updated_at: new Date(Date.now() - 600_000).toISOString(),
      },
      nuked: index === 2 ? "Taken down (mock)." : null,
      mirror: null,
      tier: index % 2 ? "tracked" : "watchlist",
      stars: 100 - index,
      commits7d: index * 3,
    },
    reported: index === 1 ? { ram_gb: 30, vram_gb: 12, commit_gb: 40 } : { ram_gb: null, vram_gb: null, commit_gb: null },
    commit_short: index === 1 ? true : null,
    owner: s.repo.split("/")[0],
    custom: false,
    kind: index === 3 ? "zip" : "git",
    binary: index === 3 ? (platform === "macos" ? "windows" : "native") : "native",
    branch: state.branches.get(s.repo) ?? (index === 4 ? "main" : null),
    branch_chosen: state.branches.has(s.repo),
    web_url: `https://github.com/${s.repo}`,
    installed,
    checking: false,
    built: fromRelease ? "v1.0.14" : installed ? (state.picked.get(s.repo)?.built ?? "a1b2c3d4e5f6") : null,
    build_identity: installed && !state.picked.has(s.repo) ? BUILD_NOW : null,
    update: installed && index === 4 ? "f00dbabe1234" : null,
    test: fromRelease && params.has("mod-updates") ? "v1.1.0-rc.2" : null,
    previous_build: installed && state.picked.has(s.repo) ? state.picked.get(s.repo)!.previous : installed && index === 4 ? "9a8b7c6d5e4f" : null,
    release: fromRelease ? { tag: "v1.0.14", asset: "Belobug_1.0.14_x64-setup.exe", kind: "setup" } : null,
    own_launcher: installed && index === 0 ? { name: "VesperLauncher", ready: false } : null,
    standalone: fromRelease,
    runnable: true,
    launch_profile: installed && index === 1 ? params.get("profile") : null,
    port_switches: null,
    engine: installed && index === 1 && params.get("engine") ? mockEngine(params.get("engine")) : null,
    reshade: installed && index === 1 && params.get("profile") ? reshadeView(s.repo) : null,
    vicemods: installed ? mockViceModsBuild(s.repo, s.name, params.get("vicemods"), platform) : null,
    activity: installed ? { updated_ago: "Updated 2 days ago", updated_when: "2 days ago", pending: null, new_install: false, last_run: "Yesterday, 21:14", warm_up: index === 0 } : null,
    launch: {
      args: null,
      switches: null,
      script_options: null,
      script_state: { ray_tracing: false, probe_rays: false, hooks: false },
      selected_preset: null,
      graphics: state.overrides.get(s.repo) ?? state.graphics,
      graphics_override: state.overrides.has(s.repo),
      keep_game_settings: state.keepGame.has(s.repo),
      notes: state.notes.get(s.repo) ?? "",
    },
    sessions: installed ? mockSessions(index, platform) : [],
    cache_from: mockCacheFrom(s.repo, installed, index),
  }
}

const system: Snapshot["system"] =
  platform === "macos"
    ? { gpus: [{ name: "Apple M3 (Unified Memory)", vendor: "Apple", vram_gb: 12 }], ram_gb: 16, cpu: "Apple M3", cpu_cores: 8, translated: false }
    : { gpus: [{ name: "NVIDIA GeForce RTX 4060", vendor: "NVIDIA", vram_gb: 8 }], ram_gb: 16, cpu: "AMD Ryzen 7 5800X 8-Core Processor", cpu_cores: 16, translated: false, commit_limit_gb: 34, commit_used_gb: 14, graphics: { mesh_shaders: true, upload_heaps: false, shader_model: "6.8", windows_build: 22631 }, hardware: { memory: { kind: "DDR4", speed_mhz: 2400, configured_mhz: 2400, rated_mhz: 3200, sticks: 4, channels: 2, mixed: true, makers: ["TeamGroup"], parts: ["TEAMGROUP-UD4-3600", "TEAMGROUP-UD4-3200"] }, cpu_physical: 8, cpu_mhz: 3800, disks: [{ name: "KINGSTON SNVS1000G", kind: "NVMe SSD", size_gb: 1000 }, { name: "KINGSTON SA400S37960G", kind: "SSD", size_gb: 960 }], screen: { width: 2560, height: 1440, hz: 165 }, board: "MSI MPG Z690 EDGE WIFI DDR4" } }

function snapshot(): Snapshot {
  const locale = state.language ?? systemLocale(state.systemLanguages)
  return {
    version: "0.1.0",
    locale,
    notice_accepted: state.notice,
    found_elsewhere: [{ launcher: "Americas Launcher", repo: "larpcity/larp", label: "LarpCity v1.3.0 - Windows NVIDIA (UPDATE)", folder: "C:\\Users\\you\\AppData\\Local\\CNF-Larp-Community", program: "C:\\Users\\you\\AppData\\Local\\CNF-Larp-Community\\bin\\larp.exe", version: "v1.3.0", controls: "C:\\Users\\you\\AppData\\Local\\CNF-Larp-Community\\controls.ini" }, { launcher: "VODKA", repo: "skuza-oss/vodka", label: "VODKA", folder: "C:\\Users\\you\\AppData\\Local\\VODKA", program: "C:\\Users\\you\\AppData\\Local\\VODKA\\vodka.exe", version: "v0.6.1", data: "C:\\Users\\you\\AppData\\Roaming\\app.skuza.vodka\\data", bindings: "D:\\Games\\Scarlett\\bindings.ini", mods: "C:\\Users\\you\\AppData\\Local\\larp\\mods" }],
    kits_elsewhere: [{ id: "dlss", from: "C:\\Users\\you\\AppData\\Local\\CNF-Larp-Community\\bin\\dlss\\nvngx_dlss.dll" }],
    imported_from: [{ repo: "larpcity/larp", launcher: "Americas Launcher", from: ["C:\\Users\\you\\AppData\\Local\\CNF-Larp-Community\\options.ini"], switches: ["LARP_TRAINER=1"], args: "--stream-budget 2600", console: "series-s" }],
    game_offer: state.gameOffer,
    online: mockOnlineBadge(),
    brand: { name: "DVR Launcher", team: "DVR (Drunk Vibes)", site: "https://github.com/godfathermurphy/DVR-Launcher", site_label: "github.com/drunkvibes", support: "https://github.com/godfathermurphy/DVR-Launcher", support_label: "github.com", source: "https://github.com/godfathermurphy/DVR-Launcher", platform, discord: params.get("discord") === "1" },
    list: { status: "ready", error: null, items: SAMPLE.map(project) },
    custom: [],
    selected: state.selected,
    settings: {
      proxy_url: state.proxyUrl,
      game_dir: state.gameDir,
      workspace: "C:\\Users\\you\\AppData\\Local\\DVR Launcher",
      install_dir_custom: false,
      cache_dir: "C:\\Users\\you\\AppData\\Local\\DVR Launcher\\cache",
      cache_dir_custom: false,
      saves_dir: "C:\\Users\\you\\AppData\\Local\\DVR Launcher\\data",
      saves_shared: false,
      warm_before_play: state.warm,
      fast_shaders: state.fastShaders,
      read_ahead: state.readAhead,
      prepare_after_update: state.prepareAfterUpdate,
      share_reports: state.shareReports,
      team_reports: true,
      play_on_open: state.playOnOpen,
      ingame_bar: state.ingameBar,
      start_hold: state.startHold,
      play_mode: state.playMode,
      quit_hotkey: state.quitHotkey,
      warm_pipelines: false,
      launch_args: "",
      extra_env: "",
      graphics: state.graphics,
      nvidia: { busy: state.nvidiaBusy, status: null, ready: state.nvidiaReady, got_mb: state.nvidiaBusy ? 120 : 0, total_mb: state.nvidiaBusy ? 263 : 0, dir: "C:\\Users\\you\\AppData\\Local\\Neptune\\streamline" },
      fsr_dll: null,
      fsr_ok: true,
      mac_runner: macRunnerView(),
      gpu_filter: state.gpu,
      show_nuked: state.showNuked ?? false,
      list_sort: state.listSort ?? 0,
      include_exact_60_fps: state.includeExact60Fps,
      list_tier: state.listTier ?? 0,
      spec_ram_gb: state.specRam ?? null,
      spec_vram_gb: state.specVram ?? null,
      backgrounds_dir:
        platform === "macos"
          ? "/Users/you/Library/Application Support/DVR Launcher/backgrounds"
          : "C:\\Users\\you\\AppData\\Local\\DVR Launcher\\backgrounds",
      skip_update_warning: state.skipUpdateWarning,
      agent_access: state.agentAccess,
      developer: {
        ...state.developer,
        on: state.developer.on || state.agentAccess,
        logs_dir: "C:\\Users\\you\\AppData\\Local\\DVR Launcher\\logs",
        kit_dir: state.developer.on || state.agentAccess ? "C:\\Users\\you\\AppData\\Local\\DVR Launcher\\agent" : null,
        tools: MOCK_DEV_TOOLS.map((tool) => ({
          ...tool,
          found: tool.found || state.devInstalls[tool.id] === "done",
          install: state.devInstalls[tool.id] ? { state: state.devInstalls[tool.id] } : null,
        })),
        harness_on: state.harnessOn,
        harness_last: (state.developer.on || state.agentAccess) && state.harnessOn ? (state.harnessVerdicts[0] ?? null) : null,
        agent_runner:
          state.developer.on || state.agentAccess
            ? {
                on: state.agentRunner.on,
                agent: params.get("agents") === "0" ? null : state.agentRunner.agent,
                agents: params.get("agents") === "0" ? [] : [{ id: "claude", name: "Claude Code" }, { id: "codex", name: "Codex CLI" }],
                auto_approve: state.agentRunner.auto && state.agentAccess,
                run: state.agentRunner.repo
                  ? {
                      repo: state.agentRunner.repo,
                      agent: state.agentRunner.agent,
                      running: state.agentRunner.running,
                      events: state.agentRunner.events.length,
                      pending: state.agentRunner.pending,
                    }
                  : null,
              }
            : null,
      },
      never_ask_share: state.neverAskShare,
      discord_presence: state.discordPresence,
      discord_show: state.discordShow,
      controller_keys: {
        on: state.controllerKeysOn,
        controls: CONTROLLER_CONTROLS.map((c) => ({ ...c, key: state.controllerBindings[c.id] ?? c.default_key })),
      },
      mods:
        platform !== "windows"
          ? null
          : {
              folder: "C:\\Users\\you\\AppData\\Local\\victory\\mods",
              items: state.mods
                .map((m) => ({ file: m.entry.replace(/\.off$/i, ""), entry: m.entry, on: !/\.off$/i.test(m.entry), bytes: m.bytes }))
                .sort((a, b) => a.file.localeCompare(b.file) || Number(b.on) - Number(a.on)),
              bindings: true,
            },
      ps_pads: { on: state.psPadsOn, available: platform === "windows" },
      acknowledged: state.acknowledged,
      trusted: state.trusted,
      language: state.language,
    },
    offline: new URLSearchParams(location.search).has("offline")
      ? [
          { what: "install", path: "D:\\DVR Launcher", drive: "D:" },
          { what: "game", path: "D:\\Games\\VI", drive: "D:" },
        ]
      : [],
    files: { chosen: !!state.gameDir, ok: !!state.gameDir, empty: false, unplugged: false, missing: state.gameDir ? [] : [], searching: false, find_error: null },
    tools: {
      ready: state.toolsReady,
      missing: state.toolsReady ? [] : [platform === "macos" ? "Xcode Command Line Tools" : "C++ build tools"],
    },
    active_builds: 0,
    bulk: state.bulk,
    job: {
      running: !!state.job && !state.job.done,
      generation: state.generation,
      repo: state.job?.repo ?? (params.get("problem") ? state.selected : null),
      problem: !state.job && params.get("problem") ? { group: params.get("problem") as ProblemGroup, fix: null, during: "play", detail: params.get("detail") } : null,
      stage: state.job?.stage ?? "",
      stage_kind: stageKind(state.job?.stage ?? "", state.job?.failed),
      failed: state.job?.failed ?? false,
      stopped: state.stopped,
      since: state.job?.stage === "Playing" && !params.get("opening") ? opened - 754 : null,
      stoppable: (state.job?.stage === "Playing" && !params.get("opening")) || state.job?.progress?.phase === "copying",
      live: state.job?.stage === "Playing" ? { fps: 58.4, frame_ms: 17.1, low_fps: 41.2, vram_used_mb: 6420, vram_budget_mb: 7142, gpu_busy: 92, making: 1240, history: [52, 55, 57, 60, 58, 54, 59, 61, 58, 56, 60, 58], collapse: new URLSearchParams(location.search).get("collapse") === "1" ? { minute: 18, wait_ms: 96.4, best_wait_ms: 3.1, fps: 6.2, best_fps: 41.5, by_port: false, steps: new URLSearchParams(location.search).get("steps") !== "0" } : null } : null,
      progress: state.job?.progress ?? null,
      prep: !state.job ? null : stageKind(state.job.stage, state.job.failed) === "warming" ? "launcher" : params.get("prep") === "game" ? "game" : null,
      log_lines: state.log.length,
      import_error: null,
      native: params.get("engine") === "unused" ? { plays: false, unused: "this card lacks mesh shaders" } : null,
    },
    updater: {
      state: update.state,
      tag: update.state === "current" ? null : "v1.3.0",
      error:
        update.state !== "failed"
          ? null
          : update.limited
            ? "GitHub is limiting requests from your network right now. Try again in 37 min, or download the update from the releases page."
            : "The download did not match GitHub’s size and SHA-256 checksum.",
      restart_error: null,
      releases: "https://github.com/dazacode/vilauncher/releases",
      self_update: true,
      got: update.got,
      total: update.state === "downloading" && update.got === 0 ? 0 : update.state === "available" ? 0 : UPDATE_BYTES,
      limited_until: update.limited ? Date.now() + 37 * 60_000 : null,
    },
    pending_move: null,
    presets: [],
    backgrounds: [],
    system,
    autoplay: state.autoplay,
    settings_set_aside: null,
    brought_over: state.broughtOver,
    neural: mockNeuralFetch(),
    mod_updates: params.has("mod-updates") ? MOCK_MOD_UPDATES : [],
  }
}

function queueNext() {
  const bulk = state.bulk
  if (!bulk) return
  if (bulk.current) {
    if (bulk.done + bulk.failed.length === 1) bulk.failed = [...bulk.failed, { repo: bulk.current, reason: null }]
    else {
      bulk.done += 1
      if (bulk.kind === "install" || bulk.kind === "update") state.installed.add(bulk.current)
      if (bulk.kind === "uninstall") state.installed.delete(bulk.current)
    }
  }
  const [repo = null, ...rest] = bulk.waiting
  state.bulk = { ...bulk, current: repo, waiting: rest, running: repo !== null }
  changed()
  if (repo) setTimeout(queueNext, 1500)
}

const SWITCH = ["off", "on"]
const QUALITY = ["low", "medium", "high", "ultra"]
const DISTANCE = ["0.25", "0.5", "0.75", "1", "1.5", "2", "4"]
const LARP_SETTINGS: [string, "p" | "u", string[]][] = [
  ["resolution", "p", ["3840x2160", "5120x1440", "3440x1440", "2560x1440", "1920x1080", "1664x936", "1280x720"]],
  ["upscaler", "p", ["off", "dlss", "fsr", "dittosr"]],
  ["upscaler_mode", "p", ["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"]],
  ["upscaler_sharpening", "p", ["off", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6", "0.7", "0.8", "0.9", "1"]],
  ["hud_placement", "p", ["centered", "screen edges"]],
  ["hud_scale", "p", ["50%", "75%", "100%", "125%", "150%"]],
  ["exposure", "p", ["-2.0", "-1.5", "-1.0", "-0.75", "-0.5", "-0.25", "0.0", "+0.25", "+0.5", "+0.75", "+1.0", "+1.5", "+2.0"]],
  ["frame_generation", "p", ["off", "2x", "3x", "4x", "5x", "6x"]],
  ["frame_generator", "p", ["dlss", "fsr", "mvfg", "ditto"]],
  ["neural_rendering", "p", SWITCH],
  ["neural_rendering_scale", "p", ["100%", "75%", "50%", "25%"]],
  ["reflex", "p", ["off", "on", "boost"]],
  ["texture_detail", "p", ["full", "1 level down", "2 levels down"]],
  ["nvapi_cvv", "p", SWITCH],
  ["first_person", "p", SWITCH],
  ["scaling_mode", "p", ["1/1", "1/2", "2/3", "3/4", "4/5", "5/6", "7/8", "9/10", "11/12", "14/15", "29/30"]],
  ["taa", "p", ["0", "1", "2"]],
  ["motion_blur", "p", SWITCH],
  ["motion_blur_limit", "p", ["4", "8", "12", "16", "24", "32"]],
  ["motion_blur_scale", "p", ["0.25", "0.5", "0.75", "1", "1.5", "2"]],
  ["gamma", "p", ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30"]],
  ["desired_fps", "u", ["30", "40", "60"]],
  ["directional_shadow_quality", "u", QUALITY],
  ["global_illumination_quality", "u", QUALITY],
  ["graphics_quality_preset", "u", ["0", "1", "2", "3"]],
  ["lighting_quality", "u", QUALITY],
  ["local_shadow_quality", "u", QUALITY],
  ["mirror_quality", "u", QUALITY],
  ["particle_quality", "u", QUALITY],
  ["reflection_quality", "u", QUALITY],
  ["subsurface_scatter_quality", "u", QUALITY],
  ["tessellation", "u", QUALITY],
  ["texture_quality", "u", QUALITY],
  ["volumetrics_quality", "u", QUALITY],
  ["water_quality", "u", QUALITY],
  ["async_compute_enabled", "u", SWITCH],
  ["alpha_transmission", "u", QUALITY],
  ["bvh_quality", "u", QUALITY],
  ["damage_models_enabled", "u", SWITCH],
  ["decal_quality", "u", QUALITY],
  ["decoration_texture_shift", "u", ["0", "1", "2", "3"]],
  ["deepsurface_quality", "u", QUALITY],
  ["directional_screen_space_shadow_quality", "u", ["0", "1", "2", "3"]],
  ["fur_display_quality", "u", QUALITY],
  ["grass_lod", "u", DISTANCE],
  ["hair_gpu_memory_budget", "u", QUALITY],
  ["hair_simulation_quality", "u", QUALITY],
  ["object_detail_distance", "u", DISTANCE],
  ["texture_distance_all", "u", DISTANCE],
  ["texture_distance_high_mat", "u", ["0.0625", "0.125", "0.1875", "0.25", "0.375", "0.5", "1"]],
  ["texture_distance_medium_mat", "u", ["0.125", "0.25", "0.375", "0.5", "0.75", "1", "2"]],
  ["texture_distance_low_mat", "u", DISTANCE],
  ["texture_distance_buildings", "u", DISTANCE],
  ["texture_distance_objects", "u", DISTANCE],
  ["texture_distance_hd_models", "u", DISTANCE],
  ["texture_distance_lone_hd", "u", DISTANCE],
  ["texture_distance_distant", "u", ["0.5", "1", "1.5", "2", "3", "4", "8"]],
  ["texture_distance_far_1", "u", ["1", "2", "3", "4", "6", "8", "16"]],
  ["texture_distance_far_2", "u", ["2", "4", "6", "8", "12", "16", "32"]],
  ["texture_distance_far_3", "u", ["4", "8", "12", "16", "24", "32", "64"]],
  ["texture_distance_far_4", "u", ["8", "16", "24", "32", "48", "64", "128"]],
  ["small_cull_threshold", "u", ["0", "0.5", "1", "2", "4"]],
  ["texture_upgrades_a_frame", "u", ["1", "2", "5", "10", "20", "40"]],
  ["texture_streaming_quality", "u", QUALITY],
  ["lens_flares_screen_res_div_exponent", "u", ["0", "1", "2", "3", "4"]],
  ["people_texture_limit", "u", QUALITY],
  ["people_props_texture_limit", "u", QUALITY],
  ["pom_quality", "u", QUALITY],
  ["rt_directional_shadows", "u", QUALITY],
  ["rt_local_shadows", "u", QUALITY],
  ["rt_lod_light_shadows", "u", SWITCH],
  ["rt_dynamic_shadows", "u", SWITCH],
  ["shadow_alpha_shadow_quality", "u", QUALITY],
  ["shadow_alpha_tinted_shadows", "u", SWITCH],
  ["shadow_grass_shadows", "u", QUALITY],
  ["shadow_long_shadows", "u", SWITCH],
  ["shadow_particle_shadows", "u", SWITCH],
  ["shadow_soft_shadows", "u", QUALITY],
  ["sharpen_intensity", "u", ["0", "0.25", "0.5", "0.75", "1", "1.25", "1.5", "2"]],
  ["ssro_sample_count", "u", ["1", "2", "4", "8"]],
  ["transfer_queues_enabled", "u", SWITCH],
  ["tree_quality", "u", QUALITY],
  ["tree_tessellation_enabled", "u", SWITCH],
  ["imposter_quality", "u", QUALITY],
  ["vehicle_lod_bias", "u", ["-1", "-0.5", "0", "0.5", "1"]],
  ["vehicle_texture_limit", "u", QUALITY],
  ["vehicle_hd_count", "u", ["0", "1", "2", "3", "4", "6", "8"]],
  ["volumetrics_lighting_quality", "u", QUALITY],
  ["volumetrics_raymarch_resolution_unclamped", "u", SWITCH],
  ["water_lighting_quality", "u", QUALITY],
  ["water_reflection_res_x", "u", ["256", "512", "1024", "2048"]],
  ["water_reflection_res_y", "u", ["128", "256", "512", "1024"]],
  ["water_reflection_ssr", "u", SWITCH],
  ["water_simulation_quality", "u", QUALITY],
  ["water_surface_wave_sim_quality", "u", QUALITY],
  ["water_tessellation_quality", "u", QUALITY],
  ["weapon_texture_limit", "u", QUALITY],
  ["world_height_shadow_quality", "u", ["0", "1", "2", "3"]],
  ["map_msaa", "u", SWITCH],
  ["vrs_enabled", "u", SWITCH],
  ["timecycle_quality", "u", QUALITY],
  ["texture_level_bias", "u", ["-2", "-1", "-0.5", "0", "0.5", "1"]],
]

const MOCK_MOD_UPDATES: DvrModUpdate[] = [
  { repo: "larpcity/larp", port: "LarpCity", id: "worldsmith", key: "git.gtahub.st/worldsmith/worldsmithtrainervi", tag: "v1.4.0", latest: "v1.5.0", notes: "", date: null },
  { repo: "larpcity/larp", port: "LarpCity", id: "lib-github-com-alexr03-x3vice", key: "github.com/alexr03/x3vice", tag: "v0.2.0-beta-2", latest: "v0.2.0-beta-3", notes: "", date: null },
  { repo: "larpcity/larp", port: "LarpCity", id: "dvrArabic", key: "", tag: "arabic-2", latest: "arabic-3", notes: "", date: null },
]

const CONTROLS_FAMILIES: ControlsFamily[] = ["larp", "vodka", "tequila", "mandy", "darner", "victory", "victory_native", "revictory", "unknown"]

function controlsView(repo: string): ControlsView {
  const installed = state.installed.has(repo)
  const asked = params.get("controls") as ControlsFamily | null
  const family: ControlsFamily = !installed ? "unknown" : asked && CONTROLS_FAMILIES.includes(asked) ? asked : "vodka"
  const kind: ControlsKind = ["larp", "vodka", "tequila", "mandy", "darner", "victory"].includes(family) ? "file" : family === "revictory" ? "switches" : family === "victory_native" ? "built_in" : "unknown"
  const preset = state.controlsPreset.has(repo)
  const name = family === "larp" || family === "mandy" || family === "darner" ? "controls.ini" : "bindings.ini"
  return {
    family,
    kind,
    installed,
    preset,
    file: kind === "file" ? `C:\\Users\\player\\AppData\\Local\\DVR Launcher\\controls\\${repo.replace(/[^A-Za-z0-9._-]/g, "-")}\\${name}` : null,
    exists: kind === "file" && preset,
    restorable: state.controlsBackups.has(repo),
    sensitivity: kind === "file" || kind === "built_in" ? (state.controlsSensitivity.get(repo) ?? 1) : null,
    own: kind === "file" && params.get("own") === "1" ? [`D:\\Games\\Vodka\\${name}`] : [],
    taken: kind === "file" && params.get("taken") === "1" ? "LARP_MNK_BINDINGS" : null,
    running: params.get("larp") === "running",
    live: family === "vodka" || family === "tequila",
  }
}

function larpSettingsView(repo: string): LarpSettingsView {
  const mode = params.get("larp")
  const values = state.larpSettings.get(repo)
  const file: Record<string, string> = { upscaler: "dlss", upscaler_mode: "quality", reflex: "boost", resolution: "1440p" }
  return {
    exists: mode !== "missing",
    running: mode === "running",
    options: LARP_SETTINGS.map(([key, section, choices]): LarpOption => {
      const value = values?.get(key) ?? (mode === "missing" ? "default" : (file[key] ?? "default"))
      const known = value === "default" || choices.includes(value)
      return { key, section: section === "p" ? "picture" : "untested", choices: known ? choices : [...choices, value], value, launch: false }
    }).concat(
      ([
        { key: "crowd_density", section: "picture", choices: ["50%", "75%", "85%", "100%", "125%"], value: values?.get("crowd_density") ?? "default", label: "Crowd density", about: "Scales ambient pedestrians.", launch: false },
        { key: "heat_haze", section: "picture", choices: ["off", "on"], value: values?.get("heat_haze") ?? "default", label: "Heat haze", about: "Heat shimmer.", launch: false },
      ] satisfies LarpOption[]),
    ),
    from_source: true,
  }
}

function autoTuneView(repo: string): AutoTuneView {
  const applied = state.larpSettings.get(repo)?.has("upscaler_mode") ?? false
  return {
    on: !state.autoTuneOff,
    applies: true,
    gpu: "NVIDIA GeForce RTX 5050",
    vram_gb: 7.7,
    ram_gb: 32,
    threads: 20,
    display: [2560, 1440],
    series_s: true,
    series_s_why: "seriesS",
    changes: applied
      ? []
      : [
          { key: "upscaler_mode", from: "performance", to: "balanced", why: "modeBalanced" },
          { key: "texture_detail", from: "default", to: "1 level down", why: "tex1" },
          { key: "ssro_sample_count", from: "1", to: "default", why: "ssro" },
          { key: "gamma", from: "default", to: "30", why: "gammaNight" },
        ],
    advice: [
      { key: "update", value: "v1.3.1" },
      { key: "firstBuild", value: null },
    ],
    undo: applied,
    hags_off: params.get("hags") === "off",
    budget_forced: params.get("budget") === "on",
  }
}

function mockFoundBuilds(folder: string): FoundBuild[] {
  const sep = folder.includes("/") ? "/" : "\\"
  const at = (name: string) => `${folder}${sep}${name}`
  const exe = (path: string) => (platform === "windows" ? `${path}.exe` : path).replaceAll("/", sep)
  const pick = (i: number) => SAMPLE[i % SAMPLE.length]
  const row = (i: number, folderName: string, how: FoundBuild["how"], checkout: boolean, program: string | null): FoundBuild => {
    const p = pick(i)
    const skip = state.installed.has(p.repo) ? "installed" : null
    return { folder: at(folderName), repo: p.repo, name: p.name, how, checkout, program: program && at(exe(`${folderName}/${program}`)), skip }
  }
  const base = (i: number) => pick(i).repo.split("/").pop() ?? "build"
  return [
    row(0, base(0), "remote", true, "target/release/victory"),
    row(2, `${base(2)}-main`, "remote", true, null),
    row(3, `${base(3)}-v1.2.3`, "name", false, "bin/larp"),
    row(1, base(1), "remote", true, "target/release/victory"),
  ]
}

async function act(a: Action): Promise<unknown> {
  await new Promise((r) => setTimeout(r, 120))
  switch (a.type) {
    case "select":
      state.selected = a.repo
      break
    case "reset_personal_fps":
      state.resetPersonalFps.add(a.repo)
      break
    case "set_include_exact60_fps":
      state.includeExact60Fps = a.include
      break
    case "set_gpu_filter":
      state.gpu = a.value
      break
    case "set_list_options":
      state.showNuked = a.show_nuked
      state.listSort = a.sort
      state.listTier = a.tier
      break
    case "set_spec":
      state.specRam = a.ram_gb
      state.specVram = a.vram_gb
      break
    case "open_link":
      window.open(a.url, "_blank", "noopener")
      break
    case "report":
      return {
        title: `${a.repo}: mock report`,
        text: "## What happened\n\n## Log (mock)\n",
        launcher_url: "https://github.com/dazacode/vilauncher/issues/new",
        build_url: a.repo.split("/").length === 2 ? `https://github.com/${a.repo}/issues/new` : null,
      }
    case "diagnostic_summary":
      return "DVR Launcher diagnostic summary\nLauncher: DVR Launcher (mock)\nProject: "
        + `${a.repo}\nProject folder: ${a.repo.replace("/", "_")}\nCommit: not recorded\n`
        + "Switches:\n  none set\nGraphics:\n  not found\nMemory: not found\n"
        + "OS build: not recorded\nLog: no log yet\n"
    case "bench_send":
      return true
    case "bench_share": {
      const index = SAMPLE.findIndex((s) => s.repo === a.repo)
      const sessions = mockSessions(index, platform)
      const session = sessions.find((s) => s.at === a.at)
      if (!session) throw new Error("That session is no longer recorded.")
      const logReady = sessions.every((s) => s.at <= a.at)
      return mockShare(a.repo, session, a.log && logReady, logReady)
    }
    case "bench_save_log":
      return platform === "macos" ? "/Users/you/Library/Application Support/DVR Launcher/logs/share/session.log" : "C:\Users\you\AppData\Local\DVR Launcher\logs\share\session.log"
    case "story_saves":
      return { source: "Americas Launcher", page: "https://github.com/isaac-btw/AmericasLauncher/tree/main/saves", saves: ["Story 20", "Story 50", "Story 70", "Story 100", "Chapter 1 - Jason House", "Chapter 1 - Missions 1-19", "Chapter 2 - Missions 1-10", "Chapter 3 - Start"].map((name) => ({ file: `${name}.zip`, name })) }
    case "story_save_get":
      return a.file.replace(/\.zip$/, "")
    case "leaderboard": {
      const list = snapshot().list.items.filter((p) => !p.listing.nuked)
      const rows = (vendor: string) => list.map((p, i) => {
        const fits = p.gpu.length === 0 || p.gpu.some((g) => g.toLowerCase().includes(vendor.toLowerCase()))
        const base = Math.max(5, 100 - i * 9) * (fits ? 1 : 0.3)
        return { repo: p.repo, name: p.name, percent: 0, score: base, proven: i < 6, pcs: Math.max(0, 180 - i * 23), hours: Math.max(0, 44 - i * 6), fps: i < 4 ? 72 - i * 9 : null, fps_yours: i < 2 ? 70 - i * 8 : null, crashes_per_hour: i < 5 ? [0.3, 0.8, 1.1, 2.4, 0.5][i] : null, lab: i < 5 ? [93.6, 90.5, 88.7, 88.1, 61.7][i] : null, works: i < 5 ? [96, 87, 84, 87, 80][i] : null, verified: i % 3 === 0, stars: p.listing.stars, downloads: i < 6 ? 1400000 - i * 210000 : null, story: i < 3 ? 80 - i * 20 : null, taken_down: i === 4, made_for: p.gpu, fits, installed: p.installed, notes: [!fits ? "other_card" : null, i >= 6 ? "no_reports" : null, i === 3 ? "crashes" : null, i < 2 ? "tested_on_yours" : null, i % 3 === 0 ? "verified" : null, i === 4 ? "taken_down" : null, i === 4 ? "retired" : null].filter(Boolean) }
      }).sort((a, b) => b.score - a.score).map((r, _, all) => ({ ...r, percent: Math.round((r.score / all[0].score) * 100) }))
      return { yours: { vendor: "NVIDIA", rows: rows("NVIDIA") }, boards: ["NVIDIA", "AMD", "Intel"].map((v) => ({ vendor: v, rows: rows(v) })), tier: "RTX 4060 / 2080 tier", card: "NVIDIA GeForce RTX 4060", generated: "2026-12-12", fetching: false }
    }
    case "bench_community": {
      const index = SAMPLE.findIndex((s) => s.repo === a.repo)
      return mockCommunity(index, system?.gpus[0]?.name ?? null, state.installed.has(a.repo) ? BUILD_NOW : null)
    }
    case "set_never_ask_share":
      state.neverAskShare = a.value
      break
    case "set_discord_presence":
      state.discordPresence = a.value
      break
    case "set_discord_show":
      state.discordShow = a.show as "full" | "port" | "game" | "launcher"
      break
    case "install_tools":
      state.toolsReady = true
      break
    case "find_game_files":
    case "set_game_dir":
      state.gameDir = "D:\\Games\\Scarlett"
      state.gameOffer = null
      break
    case "install":
      if (state.job || state.bulk?.running) {
        const bulk = state.bulk?.running ? state.bulk : { kind: state.installed.has(a.repo) ? "update" : "install", running: true, total: 0, done: 0, waiting: [], current: null, failed: [] } satisfies NonNullable<Snapshot["bulk"]>
        if (bulk.current !== a.repo && !bulk.waiting.includes(a.repo)) state.bulk = { ...bulk, total: bulk.total + 1, waiting: [...bulk.waiting, a.repo] }
        break
      }
      state.log = ["== Downloading the project", "Cloning into 'repo'..."]
      mockProgress(a.repo, [
        { stage: "Downloading the project", phase: "receiving", total: 1000, ticks: 14 },
        { stage: "Downloading the project", phase: "resolving", total: 640, ticks: 5 },
        { stage: "Building (the first time takes several minutes)", phase: "compiling", total: 340, ticks: 40, line: (n) => `   Compiling crate-${n} v0.1.0` },
      ], () => {
        state.job = null
        state.installed.add(a.repo)
        state.log.push("Finished release profile")
        changed()
        if (state.bulk?.running && !state.bulk.current) queueNext()
      })
      break
    case "start_bulk": {
      const repos = [...new Set(a.repos)]
      if (state.bulk?.running) {
        const bulk = state.bulk
        const more = repos.filter((r) => r !== bulk.current && !bulk.waiting.includes(r))
        state.bulk = { ...bulk, total: bulk.total + more.length, waiting: [...bulk.waiting, ...more] }
        break
      }
      state.bulk = { kind: a.kind, running: true, total: repos.length, done: 0, waiting: repos, current: null, failed: [] }
      if (!state.job) queueNext()
      break
    }
    case "stop_bulk":
      if (state.bulk?.running) state.bulk = { ...state.bulk, waiting: [] }
      else state.bulk = null
      break
    case "move_queued": {
      const bulk = state.bulk
      const at = bulk?.waiting.indexOf(a.repo) ?? -1
      if (!bulk || at < 0) throw new Error("It is not waiting in the queue.")
      const to = a.up ? at - 1 : at + 1
      if (to >= 0 && to < bulk.waiting.length) {
        const waiting = [...bulk.waiting]
        ;[waiting[at], waiting[to]] = [waiting[to]!, waiting[at]!]
        state.bulk = { ...bulk, waiting }
      }
      break
    }
    case "unqueue": {
      const bulk = state.bulk
      if (!bulk?.waiting.includes(a.repo)) throw new Error("It is not waiting in the queue.")
      state.bulk = { ...bulk, total: bulk.total - 1, waiting: bulk.waiting.filter((r) => r !== a.repo) }
      break
    }
    case "set_favorite":
      if (a.on) state.favorites.add(a.repo)
      else state.favorites.delete(a.repo)
      break
    case "set_watched":
      if (a.on) state.watched.add(a.repo)
      else state.watched.delete(a.repo)
      break
    case "cache_offer": {
      const sources = mockCacheFrom(a.repo, state.installed.has(a.repo), SAMPLE.findIndex((x) => x.repo === a.repo))
      if (sources.length === 0) throw "That shader cache is not offered for this port any more."
      const free = params.get("cache") === "full" ? 6_000_000_000 : 412_000_000_000
      return { target: "C:\\Users\\you\\AppData\\Local\\DVR Launcher\\cache\\larpcity_larp", drive: "C:", free, sources: sources.map((x) => ({ ...x, files: MOCK_CACHE.files, bytes: MOCK_CACHE.bytes, room: free >= MOCK_CACHE.bytes + (1 << 30) })) }
    }
    case "take_cache":
      mockTakeCache(a.repo, a.how)
      changed()
      return { generation: state.generation }
    case "skip_cache_offer":
      state.cacheAnswered.add(a.repo)
      break
    case "stop":
      mockBenchmarkStop()
      if (state.job?.stage === "Measuring performance") state.job = null
      if (state.job?.stage === "Playing" && !state.stopped) {
        state.stopped = true
        const wait = Number(params.get("closing") ?? 7000)
        setTimeout(() => {
          state.job = state.job && { repo: state.job.repo, stage: "Keeping a copy of your progress" }
          changed()
          setTimeout(() => {
            state.job = null
            state.stopped = false
            changed()
          }, 2500)
        }, wait)
      }
      if (cacheTimer) {
        clearInterval(cacheTimer)
        cacheTimer = null
        state.stopped = true
        state.job = null
      }
      break
    case "play":
      if (params.get("vicemods") === "signedout" && mockViceModsBuild(a.repo, "", "signedout", platform)?.preset) return { next: "vicemods_signin" }
      if (mockCoop().length > 0) return { next: "story", coop: mockCoop() }
      return { next: "saves" }
    case "start_with_save":
      if (a.choice.kind === "story") mockStoryPlayed(a.choice.id)
      break
    case "stories":
      return mockStories()
    case "story_create":
      return mockStoryCreate(a.name, a.from, a.source)
    case "story_rename":
      return mockStoryRename(a.id, a.name)
    case "story_delete":
      mockStoryDelete(a.id)
      break
    case "story_export":
      return mockStoryExport(a.id, a.path)
    case "story_preview":
      return mockStoryPreview(a.path)
    case "story_import":
      return mockStoryImport(a.path, a.name)
    case "back_up_story":
      return mockBackUp()
    case "open_own_launcher":
      state.log = ["== Downloading the project's own launcher", "Getting VesperLauncher.exe from release v0.9.1.", "== Opening the project's own launcher"]
      break
    case "fix":
      state.job = { repo: a.repo, stage: "Fix and verify" }
      state.log = [
        "== Checking every known problem",
        "Fix and verify: **Known problem: about 30-40 s after the builder starts...**",
        "repo README.md:61 documents this problem and recommends VICTORY_BVH_BUILDER=0.",
        "Set VICTORY_BVH_BUILDER=0 from the project's own notes and read it back; saved for the next Play.",
        "Fix and verify: Some required game files are missing from the chosen folder.",
        "Searching for the game files from D:\\Games\\Scarlett onwards.",
        "Every required file is in D:\\Games\\Scarlett.",
        "Fix and verify: The D3D12 Agility SDK files are missing or not the expected version.",
        "Trying Microsoft's 1.620.2 package.",
        "checked D3D12\\D3D12Core.dll (70a6d47d…)",
        "Verified: 3 problem(s) fixed or checked; every check passed.",
      ]
      setTimeout(() => {
        state.job = null
        changed()
      }, 1600)
      break
    case "warm":
      state.log = ["== Warming up shaders and pipelines (this can take hours)"]
      mockProgress(a.repo, [
        { stage: "Warming up shaders and pipelines (this can take hours)", phase: "translating", total: null, ticks: 20, line: (n) => `${n * 1000} shaders in the cache, ${n} s` },
        { stage: "Warming up shaders and pipelines (this can take hours)", phase: "pipelines", total: 1996, ticks: 30, line: (n) => `${n * 66} of 1996, ${n * 2} s` },
      ], () => {
        state.job = null
        changed()
      })
      break
    case "set_shader_heap":
      state.job = { repo: a.repo, stage: "Setting the NVIDIA shader heap" }
      state.log = [
        "== Setting the NVIDIA shader heap",
        "C:\\Users\\player\\AppData\\Local\\DVR Launcher\\target\\larp\\release\\larp.exe sets the NVIDIA shader heap with `nv-profile --mb`. DVR writes the same driver setting, 2048 MB, with its own code, so the build never runs as administrator.",
        "Reading NVIDIA's driver settings for larp.exe and larp-ar-core.exe first, without administrator rights (setting 0x001ABC0F, at least 2048 MB; a program without a profile goes into \"Larp (shader heap)\").",
        "The NVIDIA shader heap was already on for larp.exe and larp-ar-core.exe, so nothing was changed and Windows was not asked for administrator rights.",
        "larp.exe: profile \"Larp (shader heap)\", shader heap 2048 MiB (0x80000000)",
      ]
      setTimeout(() => {
        state.job = { repo: a.repo, stage: "NVIDIA shader heap set" }
        changed()
      }, 1200)
      break
    case "clear_shader_cache":
      state.job = { repo: a.repo, stage: "Clearing the shader cache" }
      state.log = [
        "== Clearing the shader cache",
        "Fix and verify: The player asked to clear the shader cache. Deletes what is inside the project's cache folder and checks that it is empty; the next Play fills it again.",
        "Cleared 182.4 MB from C:\\Users\\player\\AppData\\Local\\DVR Launcher\\cache\\victory and checked it is empty; the next Play fills it again.",
        "Fixed and checked: Cleared 182.4 MB from the cache folder and checked it is empty.",
      ]
      setTimeout(() => {
        state.job = null
        changed()
      }, 1200)
      break
    case "saves_list":
      return {
        has_current: true,
        this_build: [
          { title: "Continue", detail: "Use this build's active save.", kind: "continue", path: null, source: "x", folder: "D:\\Downloads\\vodka\\data\\7952987A\\saves" },
          { title: "Start fresh", detail: "Begin a new game in a separate save profile.", kind: "fresh", path: null, source: null, folder: "D:\\Downloads\\vodka\\data\\profiles" },
          { title: "Previous save 1", detail: "Starts from a copy of an earlier save.", kind: "copy", path: "p1", source: "p1", folder: "D:\\Downloads\\vodka\\data\\profiles\\1765400000\\7952987A\\saves" },
        ],
        other_builds: [],
        favorites: [{ title: "Intro complete", detail: "Starts from a copy of this checkpoint.", kind: "copy", path: "c1", source: null }],
      }
    case "save_wgs_scan":
      return mockWgsScan(a.folder)
    case "save_wgs_import":
      return mockWgsImport(a.names, a.at)
    case "save_transfer_scan":
      return mockTransferScan(a.folder)
    case "save_transfer_import":
      return mockTransferImport(a.path, a.at)
    case "save_slots":
      return mockSaveSlots()
    case "save_rename":
      return mockSaveRename(a.slot, a.name, a.at)
    case "save_picture":
      return mockSavePicture(a.slot)
    case "save_backups":
      return mockSaveBackups()
    case "switch_guide":
      return mockSwitchGuide()
    case "save_restore":
      return mockSaveRestore(a.id, a.at)
    case "set_default_graphics":
      state.graphics = a.graphics
      break
    case "set_project_branch":
      if (a.value && /^[A-Za-z0-9._/-]+$/.test(a.value) && !a.value.startsWith("-") && !a.value.includes("..")) state.branches.set(a.repo, a.value.trim())
      else if (!a.value) state.branches.delete(a.repo)
      else throw new Error("That is not a branch name.")
      break
    case "set_project_keep_game_settings":
      if (a.value) state.keepGame.add(a.repo)
      else state.keepGame.delete(a.repo)
      break
    case "set_project_engine":
      engineChosen = a.native
      break
    case "port_settings":
      return params.get("engine")
        ? { launcher: params.get("profile") === "larp" ? "Tequila" : "Mandy", fields: [{ key: "console", group: "play", kind: "choice", choices: ["series-s", "series-x"], value: "series-s" }, { key: "skip_intro", group: "play", kind: "switch", choices: [], value: "on" }, { key: "vsync", group: "picture", kind: "switch", choices: [], value: "off" }, { key: "lazy_pipelines", group: "tuning", kind: "switch", choices: [], value: "off" }, ...(engineChosen && params.get("profile") === "larp" ? [{ key: "fast_startup", group: "native", kind: "switch", choices: [], value: "on" }, { key: "steady_light", group: "native", kind: "switch", choices: [], value: "off" }, { key: "fog_filter", group: "native", kind: "choice", choices: ["default", "off", "on"], value: "default" }, { key: "pad_menu", group: "native", kind: "choice", choices: ["off", "LB+RB", "LS+RS"], value: "off" }] : [])] }
        : null
    case "larp_settings":
      return larpSettingsView(a.repo)
    case "neural_runtime":
      return mockNeuralView(a.repo, state.installed.has(a.repo))
    case "get_neural_runtime":
      mockNeuralGet(a.repo, changed)
      break
    case "stop_neural_runtime":
      mockNeuralStop(changed)
      break
    case "remove_neural_runtime":
      mockNeuralRemove(a.repo)
      return mockNeuralView(a.repo, state.installed.has(a.repo))
    case "dvr_translation":
      return mockTranslationView()
    case "dvr_translation_source":
      return mockTranslationSource(a.folder)
    case "dvr_translation_install":
      return mockTranslationInstall()
    case "dvr_translation_remove":
      return mockTranslationRemove()
    case "dvr_translation_set":
      return mockTranslationSet(a.key, a.value)
    case "dvr_translation_open":
      break
    case "controls":
      return controlsView(a.repo)
    case "set_controls_preset":
      if (a.on) state.controlsPreset.add(a.repo)
      else state.controlsPreset.delete(a.repo)
      return controlsView(a.repo)
    case "set_controls_sensitivity":
      state.controlsSensitivity.set(a.repo, a.value)
      return controlsView(a.repo)
    case "reset_controls":
      state.controlsBackups.add(a.repo)
      return controlsView(a.repo)
    case "restore_controls":
      return controlsView(a.repo)
    case "reveal_controls":
      break
    case "auto_tune":
      return autoTuneView(a.repo)
    case "apply_auto_tune": {
      const set = state.larpSettings.get(a.repo) ?? new Map()
      set.set("upscaler_mode", "balanced")
      set.set("gamma", "30")
      state.larpSettings.set(a.repo, set)
      return autoTuneView(a.repo)
    }
    case "undo_auto_tune":
      state.larpSettings.get(a.repo)?.delete("upscaler_mode")
      state.larpSettings.get(a.repo)?.delete("gamma")
      return autoTuneView(a.repo)
    case "share_export":
      return {
        code: `DVR2.${params.get("lang") === "ar" ? "X30DF63BM3ZPNGAF80W08Q3H8Y0S" : "WE1TV61V8VRBKB4GVEN0RSP2QC"}${a.goal ? a.goal[0].toUpperCase() : ""}${a.mods.map((id) => id.replace(/[^a-z0-9]/g, "").toUpperCase().slice(-9)).join("")}`,
        made: { app: "", family: "larp", port: "Vodka", launcher: "Vodka", vendor: "nvidia", vram: "8", goal: a.goal ?? "" },
        shown: [
          ...(a.game
            ? [
                { group: "game", key: "upscaler", value: "dlss" },
                { group: "game", key: "upscaler_mode", value: "balanced" },
                { group: "game", key: "frame_generation", value: "2x" },
                { group: "game", key: "texture_detail", value: "1 level down" },
                { group: "game", key: "gamma", value: "30" },
                { group: "game", key: "frame_rate", value: "120" },
                { group: "own", key: "resolution", value: "1920x1080" },
                { group: "game", key: "frame_generator", value: "dlss" },
                { group: "game", key: "reflex", value: "boost" },
                { group: "game", key: "exposure", value: "+0.75" },
                { group: "game", key: "crowd_density", value: "40%" },
              ]
            : []),
          ...(a.look ? [{ group: "look", key: "look", value: "vivid" }] : []),
        ],
        gpu: "NVIDIA GeForce RTX 4060",
        fps: params.get("fps") === "0" || a.setup ? null : 87.4,
        parts: { game: 6, dvr: 7, look: 9 },
        settings: (a.game ? 6 : 0) + (a.dvr ? 7 : 0),
        look: a.look,
        mods: a.mods.length,
        installed: [
          { id: "lib-github-com-sweetbellly-heavy-weight-kerosene", version: "1.0.1", source: "github.com/sweetbellly/heavy-weight-kerosene", off: false },
          { id: "viper-weather-fix", version: "0.2.1", source: "github.com/viper-mods/mod-weather-fix", off: true },
        ],
        cars: mockCarNotes(),
        cars_shared: a.cars.length,
        mods_here: true,
      }
    case "share_save":
    case "share_setup_added":
    case "share_undo":
      break
    case "share_read":
      return { refused: "not_code" }
    case "share_preview":
    case "share_apply": {
      if (!/DVR[12]\./.test(a.code)) return { refused: a.code.includes("DVR") ? "version" : "not_code" }
      if (a.code.includes("BAD")) return { refused: "damaged" }
      const made = { app: "", family: "larp", port: params.get("made") ?? "Whiskey", launcher: "Whiskey", vendor: "nvidia", vram: "12", goal: "picture" }
      const applied = a.type === "share_apply" ? a.picked.length : 0
      const lines = [
        { id: "dvr.frame_rate", group: "dvr", key: "frame_rate", from: "default", to: "60" },
        { id: "dvr.console", group: "dvr", key: "console", from: "series-s", to: "series-x" },
        { id: "game.upscaler_mode", group: "game", key: "upscaler_mode", from: "balanced", to: "quality" },
        { id: "game.frame_generation", group: "game", key: "frame_generation", from: "off", to: "2x" },
        { id: "switches.vsync", group: "switches", key: "vsync", from: "off", to: "on" },
        { id: "look.look", group: "look", key: "look", from: "none", to: "vivid" },
      ].filter((l) => a.type !== "share_apply" || !a.picked.includes(l.id))
      return {
        made,
        here: { ...made, port: "Vodka", launcher: "Vodka", vram: "8" },
        other_family: false,
        other_card: true,
        lines,
        fits: lines.flatMap((l) => (l.id === "game.upscaler_mode" ? [{ id: l.id, level: "heavy", why: "mode" }] : l.id === "dvr.console" ? [{ id: l.id, level: "heavy", why: "console" }] : [])),
        card: { gpu: "NVIDIA GeForce RTX 4060", vram_gb: 8 },
        same: 14,
        skipped: [{ key: "own.unlock_dlc", why: "blocked" }, { key: "game.texture_detail", why: "value" }],
        mods: [
          { id: "lib-github-com-sweetbellly-heavy-weight-kerosene", version: "1.0.1", source: "github.com/sweetbellly/heavy-weight-kerosene", installed: null },
          { id: "viper-weather-fix", version: "0.2.1", source: "github.com/viper-mods/mod-weather-fix", installed: "0.2.0" },
          { id: "mod-nothgm-save-garage", version: "v1.4.0", source: "github.com/nothgm/save-garage", installed: "v1.4.0" },
          { id: "lib-example-gone", version: "2.0", source: "github.com/someone/gone", installed: null },
        ],
        cars: HOST_CARS,
        mods_here: true,
        running: params.get("larp") === "running",
        undo: applied > 0,
        applied,
        ...(a.type === "share_apply" ? { setup: "1765900000000" } : {}),
      }
    }
    case "perf_check":
      return mockPerfView(a.repo)
    case "perf_test":
      return mockPerfStep(a.repo, a.step)
    case "frame_fix":
      return mockFrameFix(a.repo, a.at, a.kind, a.undo)
    case "achievements":
      return { sources: 1, reached: [{ id: 1, percent: 100, at: 1765000000 }, { id: 2, percent: 100, at: 1765400000 }, { id: 13, percent: 38, at: null }, { id: 14, percent: 72, at: null }, { id: 45, percent: 100, at: null }] }
    case "dvr_mod_configs":
    case "dvr_mod_config_save":
    case "dvr_mod_config_restore":
      return [
        {
          path: "C:/port/mods/ViceMenu.ini",
          name: "ViceMenu",
          file: "ViceMenu.ini",
          mod: null,
          changed: true,
          entries: [
            { id: "a", section: "menu", key: "neverWanted", value: "0", kind: "flag", about: "0 = off, 1 = on" },
            { id: "b", section: "menu", key: "traffic", value: "4", kind: "number", about: "How busy the streets are" },
            { id: "c", section: "keys", key: "open", value: "NEXT", kind: "text", about: "" },
          ],
        },
        { path: "C:/port/mods/dvr_arabic.ini", name: "dvr_arabic", file: "dvr_arabic.ini", mod: "dvrArabic", changed: false, entries: [{ id: "a", section: "", key: "subtitles", value: "true", kind: "flag", about: "" }] },
      ]
    case "share_setups":
    case "share_setup_save":
    case "share_setup_name":
    case "share_setup_delete":
      return [
        { id: "1766000000000", kind: "mine", from: "", name: "Quality 60", on: true, at: 1766000000, settings: 21, mods: 2, look: true },
        { id: "1765950000000", kind: "mine", from: "", name: "Max FPS", on: false, at: 1765950000, settings: 21, mods: 0, look: false },
        { id: "1765900000000", kind: "import", from: "Whiskey", name: "", on: false, at: 1765900000, settings: 21, mods: 2, look: true },
        { id: "1765800000000", kind: "mine", from: "", name: "", on: false, at: 1765800000, settings: 19, mods: 1, look: false },
      ]
    case "share_restore":
      return { applied: 5, removed: ["lib-github-com-sweetbellly-heavy-weight-kerosene"], failed: [], offers: [{ id: "viper-weather-fix", version: "0.2.0", source: "github.com/viper-mods/mod-weather-fix", have: "0.2.1", previous: true }] }
    case "share_mod_back":
      return { done: true }
    case "online_view":
    case "online_host":
    case "online_check":
    case "online_join":
    case "online_ready":
    case "online_fix":
    case "online_confirm":
    case "online_arm":
    case "online_end":
    case "online_password":
    case "online_link":
    case "online_discord_take":
    case "online_open_link":
    case "online_discord_answer":
    case "online_known_good":
    case "online_newest":
    case "online_dismiss":
      return mockOnline(a)
    case "frame_tools":
      return { found: [{ name: "MFG Unlocker", version: "1.4", used: true }], way: "streamline", why: "mfg_unlocker", held: false, warning: null }
    case "benchmark_view":
      return mockBenchmark(a.repo)
    case "benchmark_start":
      mockBenchmarkStart()
      state.job = { repo: a.repo, stage: "Measuring performance" }
      state.generation += 1
      break
    case "benchmark_remove":
      mockBenchmarkRemove(a.id)
      break
    case "benchmark_picture":
      return null
    case "pc_fix":
      return true
    case "pc_checks":
      return [
        { id: "driver", status: "ok", value: "591.44" },
        { id: "hags", status: params.get("hags") === "off" ? "warn" : "ok", value: null, fix: params.get("hags") === "off" ? "hags" : undefined },
        { id: "pagefile", status: "warn", value: "8", fix: "pagefile" },
        { id: "space", status: "ok", value: "412" },
        { id: "remappers", status: "warn", value: "DS4Windows" },
      ]
    case "set_auto_tune":
      state.autoTuneOff = !a.on
      break
    case "set_larp_settings": {
      const values = state.larpSettings.get(a.repo) ?? new Map<string, string>()
      for (const [key, value] of a.values) values.set(key, value)
      state.larpSettings.set(a.repo, values)
      return larpSettingsView(a.repo)
    }
    case "set_larp_setting": {
      if (params.get("larp") === "running") throw new Error("Close the game first: its own menu saves the settings it started with, which would undo this change.")
      if (params.get("larp") === "missing") throw new Error("The game's settings appear after its first start. Play once, then change them here.")
      const values = state.larpSettings.get(a.repo) ?? new Map<string, string>()
      values.set(a.key, a.value)
      state.larpSettings.set(a.repo, values)
      return larpSettingsView(a.repo)
    }
    case "addons": {
      const installed = state.installed.has(a.repo)
      const view: AddonView[] = [
        {
          id: "memory-stack",
          name: "Memory stack",
          summary: "Cuts VRAM and private memory with no change to what is drawn. On the author's RTX 5080 16 GB: VRAM about 12.6 GB down to 8.55 GB, private commit about 26 GB down to about 20.5 GB.",
          warning: "Turning this on commits the memory stack's patches to a vilauncher/memory-stack branch of this project, then switches the project to that branch. The first run after turning it on makes the shaders again (minutes of missing draws). Turning it off goes back to the project's own branch.",
          source: "https://github.com/skornuta/victory-memory-stack",
          source_url: "https://github.com/skornuta/victory-memory-stack/tree/85c86c17f7dd129350a815be92432293e9c6b409",
          guide_url: "https://github.com/skornuta/victory-memory-stack/blob/85c86c17f7dd129350a815be92432293e9c6b409/AGENTS.md",
          base: "e94251a",
          switches: ["VICTORY_GPU_DETILE=1", "VICTORY_SLOT_EVICT=1", "VICTORY_BINDLESS_FEEDBACK=1"],
          on: state.addons.get(a.repo)?.has("memory-stack") ?? false,
          fits: installed ? a.repo === SAMPLE[1]?.repo : null,
        },
      ]
      return view
    }
    case "addon_set": {
      if (a.on && !a.confirmed) throw new Error("Confirm to turn it on.")
      const on = state.addons.get(a.repo) ?? new Set<string>()
      if (a.on) on.add(a.id)
      else on.delete(a.id)
      state.addons.set(a.repo, on)
      break
    }
    case "set_project_graphics":
      if (a.graphics) state.overrides.set(a.repo, a.graphics)
      else state.overrides.delete(a.repo)
      break
    case "set_project_notes":
      state.notes.set(a.repo, a.notes)
      break
    case "set_settings":
      if (a.patch.warm_before_play != null) state.warm = a.patch.warm_before_play
      if (a.patch.fast_shaders != null) state.fastShaders = a.patch.fast_shaders
      if (a.patch.read_ahead != null) state.readAhead = a.patch.read_ahead
      if (a.patch.prepare_after_update != null) state.prepareAfterUpdate = a.patch.prepare_after_update
      if (a.patch.share_reports != null) state.shareReports = a.patch.share_reports
      if (a.patch.play_on_open != null) state.playOnOpen = a.patch.play_on_open
      if (a.patch.ingame_bar != null) state.ingameBar = a.patch.ingame_bar
      if (a.patch.start_hold != null) state.startHold = a.patch.start_hold
      if (a.patch.play_mode != null) state.playMode = a.patch.play_mode
      if (a.patch.quit_hotkey != null) state.quitHotkey = a.patch.quit_hotkey
      if (a.patch.proxy_url != null) state.proxyUrl = a.patch.proxy_url
      break
    case "cancel_autoplay":
      state.autoplay = null
      break
    case "accept_notice":
      state.notice = true
      break
    case "set_language":
      state.language = a.language
      break
    case "set_system_languages":
      state.systemLanguages = a.languages
      break
    case "uninstall":
      state.installed.delete(a.repo)
      break
    case "find_builds":
      return mockFoundBuilds(a.folder)
    case "adopt_builds":
      for (const b of a.builds) state.installed.add(b.repo)
      return a.builds.map((b) => ({ repo: b.repo, error: null }))
    case "rollback":
      break
    case "install_version": {
      const v = mockVersions(a.repo).versions.find((v) => v.id === a.version)
      const now = state.picked.get(a.repo)?.built ?? "a1b2c3d4e5f6"
      if (v?.commit) state.picked.set(a.repo, { built: v.commit, previous: now })
      break
    }
    case "set_update_warning":
      state.skipUpdateWarning = !a.show
      break
    case "copy_story":
    case "change_without_copy":
    case "dismiss_story_notice":
      break
    case "set_agent_access":
      state.agentAccess = a.enabled
      if (a.enabled) state.developer.on = true
      break
    case "set_developer":
      if (a.developer_mode !== undefined) {
        state.developer.on = a.developer_mode
        if (!a.developer_mode) state.agentAccess = false
      }
      if (a.keep_log_history !== undefined) state.developer.keep_log_history = a.keep_log_history
      if (a.verbose_builds !== undefined) state.developer.verbose_builds = a.verbose_builds
      if (a.diagnostics_builds !== undefined) state.developer.diagnostics_builds = a.diagnostics_builds
      break
    case "install_dev_tool": {
      const id = a.id
      state.devInstalls[id] = "running"
      setTimeout(() => {
        state.devInstalls[id] = "done"
        changed()
      }, 1500)
      break
    }
    case "set_agent_runner":
      if (a.on !== undefined) state.agentRunner.on = a.on
      if (a.agent !== undefined) state.agentRunner.agent = a.agent
      if (a.auto_approve !== undefined) state.agentRunner.auto = a.auto_approve
      break
    case "agent_start":
      mockAgentRun(a.repo)
      break
    case "agent_stop":
      if (state.agentRunner.running) agentDone(true)
      break
    case "agent_approve":
      mockAgentAnswer(a.id, a.approved, null)
      break
    case "install_agent_skill":
      return "~/.claude/skills/vilauncher"
    case "open_dev_tool_page":
    case "dev_run":
      break
    case "set_harness":
      state.harnessOn = a.on
      break
    case "harness_scenarios":
      return {
        scenarios: [
          { name: "boot", description: "Still running after 60 s, with no crash.", timeout_s: 60, min_alive_s: 60, pass_markers: [], fail_markers: [], env: {}, args: [], source: "builtin" },
          { name: "smoke", description: "The first frame (or a pass marker) within 5 minutes, with no crash.", timeout_s: 300, min_alive_s: 0, pass_markers: ["first frame presented"], fail_markers: [], env: {}, args: [], source: "builtin" },
          { name: "soak", description: "Runs for 10 minutes (--minutes to change): peak memory and frame rate.", timeout_s: 600, min_alive_s: 600, pass_markers: [], fail_markers: [], env: {}, args: [], source: "builtin" },
          { name: "rt-off", description: "Boot with ray tracing off.", timeout_s: 90, min_alive_s: 60, pass_markers: [], fail_markers: [], env: { VICTORY_RT: "0" }, args: [], source: "repo" },
        ],
        problems: [],
      } satisfies HarnessScenarios
    case "harness_results":
      return state.harnessVerdicts.filter((v) => !a.repo || v.repo === a.repo).slice(0, a.last ?? 10)
    case "harness_run": {
      const finished_at = Math.floor(Date.now() / 1000)
      const stamp = new Date(finished_at * 1000).toISOString().replace(/[-:]/g, "").slice(0, 15) + "Z"
      state.harnessVerdicts = [
        { file: `${a.repo.replace(/[^A-Za-z0-9_.-]/g, "_")}-${stamp}.json`, repo: a.repo, scenario: a.scenario, result: "pass", finished_at, duration_s: 60, reasons: [] },
        ...state.harnessVerdicts,
      ]
      break
    }
    case "harness_open":
      break
    case "dvr_runtimes":
      return mockRuntimes()
    case "dvr_mods":
      return { ...mockMods(a.nvidia), runner_dir: "C:\\Users\\player\\AppData\\Local\\DVR Launcher\\target\\skuza-oss_vodka\\release", arabic: { translated: mockEnmaApplied(), ready: mockEnmaApplied() } }
    case "dvr_arabic":
      mockArabicStep(a.step)
      changed()
      break
    case "dvr_mod_run": {
      const id = a.id
      const remove = !!a.remove
      state.modJobs[id] = { state: "running" }
      setTimeout(() => {
        state.modJobs[id] = { state: "done" }
        if (remove) delete state.modsInstalled[id]
        else state.modsInstalled[id] = { id, tag: id === "worldsmith" ? "v2026.12.10" : "v0.11.0-alpha", sha256: "62445e2197a55662655d963144290cd380a122e01d7e3689a072107523ceb257", verified: id !== "worldsmith", family: "larp", files: [], tool: null, off: false, by: null, version: null }
        changed()
      }, 1800)
      break
    }
    case "dvr_mod_open":
    case "dvr_czft_open":
      break
    case "dvr_cars":
      return mockCars()
    case "dvr_car_restore":
      return mockCarRestore(a.car)
    case "dvr_car_name":
      return mockCarName(a.car, a.name, a.latin, a.link)
    case "dvr_car_prepare":
      return { car: a.car }
    case "dvr_library":
      return { family: "larp", reshade: false, game: true, mods: mockOwnLib(), menus: [{ name: "ViceMenu", key: "F3", moved_from: "F4", clash: null }, { name: "Kerosene", key: "F4", moved_from: null, clash: null }, { name: "VISE Menu", key: "Insert", moved_from: null, clash: null }, { name: "ViceHook", key: "PAUSE", moved_from: "INSERT", clash: null, role: "reload" }] }
    case "dvr_lib_run":
      break
    case "dvr_mod_updates":
      return []
    case "dvr_own_view":
      return mockOwnView()
    case "dvr_own_check":
      mockOwnCheck(a, changed)
      break
    case "dvr_own_install":
      mockOwnInstall(changed)
      break
    case "dvr_own_cancel":
      mockOwnCancel()
      break
    case "dvr_own_run":
      mockOwnRun(a.id, a.step)
      break
    case "install_runtime": {
      const id = a.id
      state.runtimeInstalls[id] = { state: "running" }
      setTimeout(() => {
        state.runtimeInstalls[id] = { state: "done" }
        state.runtimesFound.add(id)
        changed()
      }, 2200)
      break
    }
    case "runtime_deps":
      return {
        system: "windows",
        deps: [
          { id: "d3d12", name: "Direct3D 12 (d3d12.dll)", found: true, detail: null, required: true },
          { id: "dxgi", name: "DXGI (dxgi.dll)", found: true, detail: null, required: true },
          { id: "vcruntime", name: "Visual C++ runtime (vcruntime140.dll)", found: true, detail: null, required: true },
          { id: "vulkan", name: "Vulkan loader (vulkan-1.dll)", found: false, detail: null, required: false },
        ],
        program: null,
        program_kind: null,
        libraries: [],
        notes: [],
      }
    case "set_controller_keys":
      state.controllerKeysOn = a.on
      break
    case "set_ps_pads":
      state.psPadsOn = a.on
      break
    case "set_controller_key": {
      const control = CONTROLLER_CONTROLS.find((c) => c.id === a.control)
      if (!control) throw new Error(`There is no controller control ${a.control}.`)
      if (a.key === null) {
        delete state.controllerBindings[a.control]
        break
      }
      if (a.key === 0 || a.key === 0xff) throw new Error("That key cannot be used for a controller control.")
      const other = CONTROLLER_CONTROLS.find((c) => c.id !== a.control && (state.controllerBindings[c.id] ?? c.default_key) === a.key)
      if (other) throw new Error(`${other.label} already uses that key.`)
      state.controllerBindings[a.control] = a.key
      break
    }
    case "mod_add": {
      const file = a.path.split(/[\\/]/).pop() ?? ""
      if (!/\.dll$/i.test(file) || file.length <= 4) throw new Error(`${file} is not the name of a mod DLL.`)
      const taken = (name: string) => state.mods.some((m) => m.entry.toLowerCase() === name.toLowerCase())
      if (taken(file) || taken(`${file}.off`)) throw new Error(`A mod named ${file} is already in the mods folder.`)
      state.mods = [...state.mods, { entry: file, bytes: 256_000 }]
      return file
    }
    case "mod_set_on": {
      const mod = state.mods.find((m) => m.entry === a.entry)
      if (!mod) throw new Error(`The mod ${a.entry} is not in the mods folder.`)
      const file = mod.entry.replace(/\.off$/i, "")
      const to = a.on ? file : `${file}.off`
      if (to === mod.entry) break
      if (state.mods.some((m) => m.entry.toLowerCase() === to.toLowerCase())) throw new Error(`${file} is in the mods folder twice (on and off): remove one.`)
      mod.entry = to
      break
    }
    case "mod_remove":
      if (!state.mods.some((m) => m.entry === a.entry)) throw new Error(`The mod ${a.entry} is not in the mods folder.`)
      state.mods = state.mods.filter((m) => m.entry !== a.entry)
      break
    case "vice_mods":
      return mockViceMods(params.get("vicemods"), platform, false, SAMPLE.filter((p) => state.installed.has(p.repo)).map((p) => ({ repo: p.repo, name: p.name })))
    case "vice_mods_install":
      mockViceMods(params.get("vicemods"), platform, true)
      break
    case "vice_mods_preset":
      mockChoosePreset(a.repo, a.preset)
      break
    case "vice_mods_vault_free":
      return mockFreeVault()
    case "vice_mods_open":
    case "vice_mods_vault_open":
    case "vice_mods_send":
      break
    case "vice_mods_install_mod":
      return "sent"
    case "reshade_check":
      break
    case "reshade_install": {
      const r = state.reshade.get(a.repo)
      state.reshade.set(a.repo, r ?? { on: true, look: "none", packages: [] })
      break
    }
    case "reshade_set_on": {
      const r = state.reshade.get(a.repo)
      if (!r) throw new Error("Install ReShade first.")
      r.on = a.on
      break
    }
    case "reshade_remove":
      state.reshade.delete(a.repo)
      break
    case "reshade_adopt":
      if (!state.reshade.has(a.repo)) state.reshade.set(a.repo, { on: true, look: "own", packages: [], adopted: true })
      break
    case "reshade_package": {
      const r = state.reshade.get(a.repo)
      if (!r) throw new Error("Install ReShade first.")
      r.packages = a.on ? [...new Set([...r.packages, a.name])] : r.packages.filter((n) => n !== a.name)
      if (!a.on && a.name === "SweetFX by CeeJay.dk" && ["sharp", "vivid", "cinematic"].includes(r.look)) r.look = "none"
      break
    }
    case "reshade_look": {
      const r = state.reshade.get(a.repo)
      if (!r) throw new Error("Install ReShade first.")
      if (["sharp", "vivid", "cinematic"].includes(a.look) && !r.packages.includes("SweetFX by CeeJay.dk")) r.packages = [...r.packages, "SweetFX by CeeJay.dk"]
      r.look = a.look
      break
    }
    case "acknowledge":
      if (!state.acknowledged.includes(a.id)) state.acknowledged = [...state.acknowledged, a.id]
      break
    case "trust_project":
      if (!state.trusted.includes(a.repo)) state.trusted = [...state.trusted, a.repo]
      break
    case "places": {
      const GB = 1e9
      const main = "C:\\Users\\you\\AppData\\Local\\DVR Launcher"
      const view: PlacesView = {
        drives: [
          { root: "C:\\", name: "Windows", free: 45 * GB, total: 959 * GB, media: "SSD", system: true, folder: "C:\\DVR Launcher" },
          { root: "D:\\", name: "Archive", free: 1400 * GB, total: 2000 * GB, media: "HDD", system: false, folder: "D:\\DVR Launcher" },
          { root: "F:\\", name: "Games", free: 456 * GB, total: 1000 * GB, media: "SSD", system: false, folder: "F:\\DVR Launcher" },
        ],
        current: main,
        main,
        suggested: a.repo && state.installed.has(a.repo) ? main : "F:\\DVR Launcher",
        installed: !!a.repo && state.installed.has(a.repo),
      }
      return view
    }
    case "nv_cache": {
      const GB = 1e9
      const port = (repo: string, label: string, bytes: number, extra: Partial<NvPort> = {}): NvPort => ({ repo, label, bytes, home_bytes: bytes, place: bytes ? "C:\\Users\\you\\AppData\\Local\\NVIDIA\\DXCache" : null, unplugged: false, running: false, shares: [], ...extra })
      const view: NvCacheView = {
        home: "C:\\Users\\you\\AppData\\Local\\NVIDIA\\DXCache",
        suggested: "F:\\DVR Launcher",
        drives: [
          { root: "C:\\", name: "Windows", free: 45 * GB, total: 959 * GB, media: "SSD", system: true, folder: "C:\\DVR Launcher" },
          { root: "D:\\", name: "Archive", free: 1400 * GB, total: 2000 * GB, media: "HDD", system: false, folder: "D:\\DVR Launcher" },
          { root: "F:\\", name: "Games", free: 456 * GB, total: 1000 * GB, media: "SSD", system: false, folder: "F:\\DVR Launcher" },
        ],
        ports: [
          port("stellarr-studio/kelvaroq", "Kelvaroq", 12 * GB, { shares: ["Belobug"] }),
          port("Belobug/VIctory-Belobug-AMD", "Belobug", 12 * GB, { shares: ["Kelvaroq"] }),
          port("vodka/vodka", "VODKA", 14 * GB, { place: "F:\\DVR Launcher\\nvidia-cache\\0a1b2c3d", home_bytes: 2 * GB }),
          port("mandy/mandy", "Mandy", 0),
        ],
      }
      return view
    }
    case "move_nv_cache":
      state.log = ["Moving NVIDIA's shader cache"]
      mockProgress(a.repos[0] ?? "", [{ stage: "Moving NVIDIA's shader cache", phase: "moving", total: 12e9, ticks: 40 }], () => {
        state.job = null
        changed()
      })
      break
    case "move_port":
      state.log = ["Moving the port's files"]
      mockProgress(a.repo, [{ stage: "Moving the port's files", phase: "moving", total: 21e9, ticks: 40 }], () => {
        state.job = null
        changed()
      })
      break
    case "storage_scan": {
      const MB = 1024 * 1024
      const view: StorageView = {
        total_bytes: 9.4 * 1024 * MB,
        other_bytes: 0.2 * 1024 * MB,
        free_bytes: 212 * 1024 * MB,
        projects: [
          { slug: "Kelvaroq", repo: "stellarr-studio/kelvaroq", label: "Kelvaroq", sources: 0.6 * 1024 * MB, builds: 2.1 * 1024 * MB, previous: 1.9 * 1024 * MB, cache: 20 * 1024 * MB, saves: 14 * MB, place: "C:\\DVR Launcher" },
          { slug: "Belobug", repo: "Belobug/VIctory-Belobug-AMD", label: "Belobug", sources: 0.4 * 1024 * MB, builds: 0.9 * 1024 * MB, previous: 0, cache: 0, saves: 3 * MB, place: "F:\\DVR Launcher" },
        ],
      }
      return view
    }
    case "set_mac_runner":
      state.macRunner = a.runner
      break
    case "update_now":
      if (update.state === "available" || update.state === "failed") mockDownload()
      break
    case "check_update":
      update.state = "available"
      break
    case "download_update":
      mockDownload()
      break
    case "leave_update":
    case "restart_to_update":
    case "dismiss_settings_notice":
      break
    case "decline_found_game":
      state.gameOffer = null
      break
    case "dismiss_brought_over":
      state.broughtOver = null
      break
    case "clear_cache":
    case "clear_previous":
    case "get_nvidia_files":
      state.nvidiaBusy = true
      setTimeout(() => {
        state.nvidiaBusy = false
        state.nvidiaReady = true
        changed()
      }, 2500)
      break
    case "set_fsr_dll":
      break
  }
  changed()
  return null
}

export const mockBackend = {
  projectUpdateNotes: async (_repo: string): Promise<UpdateNotes> => mockUpdateNotes(),
  projectVersions: async (repo: string): Promise<ProjectVersions> => mockVersions(repo),
  buildActivityFeed: async (id: string): Promise<ActivityFeed> => mockActivityFeed(id),
  probeLink: async (link: string): Promise<LinkProbe> => mockProbe(link),
  snapshot: async () => snapshot(),
  act,
  agentEvents: async (from: number): Promise<AgentEventsView> => ({ from, events: state.agentRunner.events.slice(from), omitted: 0 }),
  log: async (from: number): Promise<LogView> => ({ from, lines: state.log.slice(from), omitted: 0 }),
  onChange: async (listener: () => void) => {
    listeners.add(listener)
    return () => listeners.delete(listener)
  },
}

function macRunnerView(): MacRunner {
  const c = state.macRunner
  if (platform === "linux") {
    const protons = [
      { path: "/home/you/.steam/root/compatibilitytools.d/GE-Proton11-14", name: "GE-Proton11-14" },
      { path: "/home/you/.local/share/Steam/steamapps/common/Proton 10.0", name: "Proton 10.0" },
    ]
    return { ...c, problem: null, crossover: false, bottles: [], found_wine: "/usr/bin/wine", streamline_ok: false, protons }
  }
  if (platform !== "macos") return { ...c, kind: "none", problem: null, crossover: false, bottles: [], found_wine: null, streamline_ok: false, protons: [] }
  const problem =
    c.kind === "crossover" && !c.bottle
      ? "Choose a CrossOver bottle in Settings."
      : c.kind === "wine" && !c.wine
        ? "Choose the Wine program in Settings."
        : c.kind === "wine" && !c.prefix
          ? "Choose a Wine prefix folder in Settings."
          : null
  return { ...c, problem, crossover: true, bottles: ["Games", "Steam"], found_wine: "/usr/local/opt/game-porting-toolkit/bin/wine64", streamline_ok: !!c.streamline_dir, protons: [] }
}

async function mockProbe(link: string): Promise<LinkProbe> {
  await new Promise((r) => setTimeout(r, 400))
  const mode = params.get("probe")
  if (mode === "error" || /localhost|127\.0\.0\.1|192\.168\./.test(link))
    throw mode === "error"
      ? "The file needs a login or is not shared publicly (the server answered 403)."
      : "That link points to this PC or a private network, which the launcher does not download from."
  if (mode === "git") return { kind: "git" }
  const leans = (clues: DownloadFile["clues"]): DownloadFile["leans"] => clues[0]?.vendor ?? null
  const file = (key: string | null, name: string, size: number, clues: DownloadFile["clues"], extra = false): DownloadFile => ({
    leans: leans(clues),
    key,
    name,
    url: `https://files.example.com/${name}`,
    size,
    sha256: null,
    format: "zip",
    version: "2026.11.30",
    extra,
    clues,
  })
  if (mode === "single-off-vendor") {
    const amd = file(null, "whiplash-amd-source.zip", 2362731, [{ vendor: "amd", kind: "name", detail: "whiplash-amd-source.zip" }])
    return { kind: "download", name: "whiplash-amd-source", version: "2026-11-30 08:54", host: "files.example.com", link, files: [amd], chosen: 0, decision: "only", vendor: "nvidia" }
  }
  if (mode === "unsure") {
    return {
      kind: "download",
      name: "Builds",
      version: null,
      host: "files.example.com",
      link,
      files: [file(null, "build-a.zip", 104857600, []), file(null, "build-b.zip", 98566144, [])],
      chosen: null,
      decision: "unsure",
      vendor: "nvidia",
    }
  }
  if (mode === "manifest" || link.endsWith(".json")) {
    return {
      kind: "download",
      name: "Whiplash source mirror",
      version: "2026.11.30",
      host: "files.example.com",
      link,
      files: [
        file("nvidia", "whiplash-nvidia-source.zip", 3470847, [
          { vendor: "nvidia", kind: "name", detail: "whiplash-nvidia-source.zip" },
          { vendor: "nvidia", kind: "key", detail: "nvidia" },
        ]),
        file("amd", "whiplash-amd-source.zip", 2362731, [{ vendor: "amd", kind: "dll", detail: "amd_fidelityfx_dx12.dll" }]),
        file("launcher", "whiplash-launcher-source.zip", 611704, [], true),
      ],
      chosen: 0,
      decision: "matched",
      vendor: "nvidia",
    }
  }
  if (link.endsWith(".zip")) {
    return { kind: "download", name: "build", version: null, host: "files.example.com", link, files: [file(null, "build.zip", 52428800, [])], chosen: 0, decision: "only", vendor: "nvidia" }
  }
  return { kind: "git" }
}

function mockVersions(repo: string): ProjectVersions {
  if (SAMPLE.findIndex((s) => s.repo === repo) === 1 && params.get("release")) {
    const releases = [["v1.0.15", "", false, "2026-11-28"], ["v1.0.14", "", false, "2026-11-12"], ["v1.0.14-rc1", "Release candidate", true, "2026-11-05"], ["v1.0.13", "", false, "2026-10-21"]] as const
    return { kind: "releases", versions: releases.map(([tag, title, prerelease, date]) => ({ id: `release:${tag}`, commit: null, tag, title, date: `${date}T12:00:00Z`, prerelease })) }
  }
  const titles = ["Add NVIDIA Reflex low-latency toggle to the F1 settings menu", "Fix crash on alt-tab while a cutscene is loading", "Clamp FOV slider to 60–110", "Reduce texture streaming stalls on 8 GB cards", "Port audio occlusion from the console branch", "Fix shader cache invalidation after a driver update", "Bump dependencies", "Refactor input mapping so controller and keyboard share one table", "Update README build steps"]
  const heads = ["f00dbabe1234", "0b1e2c3d4f50", "a1b2c3d4e5f6", "9a8b7c6d5e4f", "1c2d3e4f5a6b", "2d3e4f5a6b7c", "3e4f5a6b7c8d", "4f5a6b7c8d9e", "5a6b7c8d9e0f"]
  const tags: Record<number, string> = { 2: "v0.9.2", 6: "v0.9.1" }
  const versions: ProjectVersions["versions"] = heads.map((head, i) => {
    const commit = head + "0".repeat(28)
    return { id: `commit:${commit}`, commit, tag: tags[i] ?? null, title: titles[i], date: new Date(Date.UTC(2026, 11, 3 - i * 2)).toISOString(), prerelease: false }
  })
  versions.push({ id: "tag:v0.9.0", commit: "6b7c8d9e0f1a" + "0".repeat(28), tag: "v0.9.0", title: "", date: null, prerelease: false })
  return { kind: "commits", versions }
}

function mockMods(nvidia: boolean): DvrModsView {
  const fam: Record<string, DvrFamily[]> = { vicehook: ["larp", "vodka", "victory", "darner"], viceLink: ["larp", "vodka"], enmaArabic: ["larp", "vodka"], kerosene: ["larp", "vodka", "victory", "darner"], worldsmith: ["larp", "vodka", "victory", "darner"], protagonistSwap: ["larp", "vodka", "darner"], achievements: ["larp", "vodka"], mfgUnlocker: ["larp", "vodka", "victory", "darner"], vise: ["larp"], modmee: ["larp"], viceEmotes: ["larp", "vodka"], larpTrainer: ["larp"], controllerIcons: ["larp", "darner"], viceGarage: ["larp", "vodka", "victory", "darner"], persistentCars: ["larp", "vodka", "victory", "darner"], vehicleCare: ["larp", "vodka", "victory", "darner"], vehicleUnlock: ["larp", "vodka", "victory", "darner"], drivingOverhaul: ["larp", "vodka", "victory", "darner"], realGarages: ["larp", "vodka"], viStance: ["larp", "vodka"], villainFps: ["larp", "vodka"], gta6Wheel: ["vodka"], wheelBridge: ["vodka"], safeExit: ["vodka"], leonidaMap: ["vodka"], czft: ["larp", "vodka"] }
  const shown = params.get("mods") === "found"
  const foundAs = (id: string, off: boolean, by: string | null, version: string | null): DvrModState["installed"] => ({ id, tag: "found", sha256: "", verified: false, family: "larp", files: [], tool: null, off, by, version })
  const found: Record<string, DvrModState["installed"]> = shown
    ? { kerosene: foundAs("kerosene", false, "Kerosene", null), mfgUnlocker: foundAs("mfgUnlocker", true, "Whiskey", "v1.4.0"), vise: foundAs("vise", false, null, null), achievements: foundAs("achievements", true, null, null) }
    : {}
  return {
    family: "larp",
    managed: shown
      ? [
          { tool: "VIper", folder: "D:\\Games\\Scarlett\\mods", mods: [{ name: "FreeCam", on: false, version: null, path: "D:\\Games\\Scarlett\\mods\\FreeCam.dll.off" }, { name: "NativeTrainer", on: true, version: null, path: "D:\\Games\\Scarlett\\mods\\NativeTrainer.dll" }] },
          { tool: "Whiskey", folder: "D:\\WHISKEY LAUNCHER\\bin\\addons", mods: [{ name: "Photo Mode", on: true, version: "2.1", path: "D:\\WHISKEY LAUNCHER\\bin\\addons\\photo-mode" }] },
        ]
      : [],
    mods: Object.entries(fam).map(([id, families]) => ({
      id,
      families,
      nvidia_only: id === "mfgUnlocker",
      needs: id === "modmee" ? "vise" : null,
      tool: id === "larpTrainer" || id === "controllerIcons" || id === "enmaArabic" || id === "czft",
      fits: families.includes("larp") && (id !== "mfgUnlocker" || nvidia),
      installed: state.modsInstalled[id] ?? found[id] ?? null,
      job: state.modJobs[id] ?? null,
    })),
  }
}

function mockRuntimes(): DvrRuntimes {
  const r = (id: string, name: string, need: DvrRuntime["need"], size_mb: number, detail: string | null, installable = true, vendor: DvrRuntime["vendor"] = null, kit = false): DvrRuntime =>
    ({ id, name, vendor, kit, found: state.runtimesFound.has(id), detail: kit || state.runtimesFound.has(id) ? detail : null, need, installable, size_mb, install: state.runtimeInstalls[id] ?? null })
  return {
    windows_build: 26100,
    runtimes: [
      r("d3d12", "Direct3D 12", "required", 0, "Windows build 26100", false),
      r("vcredist", "Microsoft Visual C++ 2015-2022 (x64)", "required", 25, "v14.44.35211.00"),
      r("agility", "Direct3D 12 Agility SDK", "optional", 20, "1.620.2"),
      r("dotnet8", ".NET 8 Desktop Runtime", "optional", 55, "8.0.11"),
      r("directx9", "DirectX End-User Runtime (June 2010)", "optional", 95, null),
      r("sdl3", "SDL3", "optional", 3, "3.4.20", true, null, true),
      r("dlss", "NVIDIA DLSS", "optional", 60, "310.9.16", true, "NVIDIA", true),
      r("dlssRr", "NVIDIA DLSS Ray Reconstruction", "optional", 90, "310.9.16", true, null, true),
      r("dlssInt8", "DLSS INT8 Accelerator", "optional", 140, "0.4.3-bugfix2", true, null, true),
      r("fsr", "AMD FidelityFX SDK", "optional", 15, "2.4.0", true, "AMD", true),
      r("xess", "Intel XeSS SDK", "optional", 75, "3.0.2", true, "Intel", true),
    ],
  }
}

function mockUpdateNotes(): UpdateNotes {
  const titles = [
    "Fix shader cache invalidation when the driver version changes between sessions",
    "Add NVIDIA Reflex low-latency toggle to the F1 settings menu",
    "Merge pull request #212 from contributor/streaming-fixes",
    "Reduce texture streaming stalls on 8 GB cards by capping the residency budget at 85% of reported video memory",
    "Update README build steps",
    "Clamp FOV slider to 60–110",
    "Port audio occlusion from the console branch",
    "Refactor input mapping so controller and keyboard bindings share one table",
    "Fix crash on alt-tab while a cutscene is loading",
    "Bump dependencies",
  ]
  const commits = titles.map((title, i) => ({ sha: (i + 1).toString(16).padStart(2, "0") + "c0ffee" + "9".repeat(32), title, parent_count: title.startsWith("Merge") ? 2 : 1 }))
  return { base: "a1b2c3d4e5f6", head: "f00dbabe1234", url: "https://github.com/", total: commits.length, files: 29, partial: false, category: "other", commits }
}

let agentTimers: ReturnType<typeof setTimeout>[] = []
function agentPush(...events: AgentEvent[]) {
  state.agentRunner.events.push(...events)
  changed()
}
function agentDone(stopped: boolean) {
  agentTimers.forEach(clearTimeout)
  agentTimers = []
  for (const id of state.agentRunner.pending) agentPush({ kind: "answer", id, approved: false, note: "ended" })
  state.agentRunner.pending = []
  state.agentRunner.running = false
  agentPush({ kind: "done", code: stopped ? null : 0, stopped })
}
function mockAgentRun(repo: string) {
  const r = state.agentRunner
  Object.assign(r, { repo, running: true, events: [], pending: [] })
  const steps: (() => void)[] = [
    () => agentPush({ kind: "text", text: "I'll start with the launcher's status and the last job's log." }),
    () => agentPush({ kind: "tool", name: "vilauncher.status", args: "{}" }, { kind: "result", text: "Developer mode: on\nAgent access: on\n2 projects installed", error: false }),
    () => agentPush({ kind: "tool", name: "vilauncher.log", args: JSON.stringify({ repo }) }, { kind: "result", text: "error[E0425]: cannot find value `fps_cap` in this scope\n  --> src/render.rs:212:9", error: false }),
    () => agentPush({ kind: "text", text: "The build fails on a renamed field. A one-line change in src/render.rs fixes it." }),
    () => agentPush({ kind: "tool", name: "Edit", args: JSON.stringify({ file_path: "src/render.rs" }) }, { kind: "tool", name: "vilauncher.patch_export", args: JSON.stringify({ repo, out: "fix-fps-cap.patch" }) }),
    () => {
      const id = "mock-1"
      agentPush({
        kind: "approval",
        id,
        tool: "patch_apply",
        args: JSON.stringify({ repo, file: "fix-fps-cap.patch" }),
        summary: `Apply the patch fix-fps-cap.patch to ${repo}'s clone (working tree only, not committed).`,
        detail: "diff --git a/src/render.rs b/src/render.rs\n--- a/src/render.rs\n+++ b/src/render.rs\n@@ -209,7 +209,7 @@\n     let frame = clock.next();\n-    fps_cap.wait(frame);\n+    frame_cap.wait(frame);\n     present(frame);",
      })
      if (r.auto && state.agentAccess) mockAgentAnswer(id, true, "auto")
      else r.pending.push(id)
    },
  ]
  agentTimers = steps.map((step, i) => setTimeout(step, 600 * (i + 1)))
}
function mockAgentAnswer(id: string, approved: boolean, note: string | null) {
  const r = state.agentRunner
  r.pending = r.pending.filter((p) => p !== id)
  agentPush({ kind: "answer", id, approved, note: approved ? note : "the player denied it" })
  agentTimers.push(
    setTimeout(() => {
      if (approved) {
        agentPush({ kind: "result", text: "Applied to the working tree.", error: false })
        agentPush({ kind: "text", text: "Applied the patch. Run Fix and verify, then Play to check the frame cap." })
      } else {
        agentPush({ kind: "result", text: "The player did not approve patch_apply in the launcher.", error: true })
        agentPush({ kind: "text", text: "Stopped without changing anything. The patch is in fix-fps-cap.patch if you want to apply it later." })
      }
      agentDone(false)
    }, 700),
  )
}

function mockActivityFeed(id: string): ActivityFeed {
  if (id === "mock-2") return { events: [], url: `https://activity.wtf/activity?build=${id}` }
  const hour = 3_600_000
  const at = (hours: number) => new Date(Date.now() - hours * hour).toISOString()
  return {
    url: `https://activity.wtf/activity?build=${id}`,
    events: [
      { kind: "release", title: "v0.4.1", actor: "skuza-oss", created_at: at(2), time_is_estimate: false, source_url: "https://github.com/example/build/releases/tag/v0.4.1", url: `https://activity.wtf/activity?build=${id}` },
      { kind: "commit", title: "Fix the stutter when the map streams in", actor: "skuza-oss", created_at: at(5), time_is_estimate: false, source_url: "https://github.com/example/build/commit/abc1234", url: `https://activity.wtf/activity?build=${id}` },
      { kind: "tag", title: "nightly-1208", actor: null, created_at: at(26), time_is_estimate: true, source_url: null, url: `https://activity.wtf/activity?build=${id}` },
      { kind: "fork", title: "someone/build", actor: "someone", created_at: at(70), time_is_estimate: false, source_url: "https://github.com/someone/build", url: `https://activity.wtf/activity?build=${id}` },
      { kind: "commit", title: "Read the controller layout from the settings file", actor: "marvisak", created_at: at(140), time_is_estimate: false, source_url: "https://github.com/example/build/commit/def5678", url: `https://activity.wtf/activity?build=${id}` },
    ],
  }
}

function mockSwitchGuide(): SwitchGuide {
  const s = (name: string, category: string, risk: string, values: string, def: string, summary: string, expect = "") => ({ name, category, risk, values, default: def, summary, expect })
  return {
    switches: [
      s("KLBF_8GB_SAFE", "Memory", "experimental", "0|1", "0", "Stops texture uploads earlier so an 8 GB graphics card does not run out of memory.", "Texture uploads stop at 65% of the card's memory budget instead of 90%."),
      s("KLBF_FPS_CAP", "Performance", "safe", "fps (1..1000)", "unset", "Caps the frame rate at that many frames per second.", "Smoother frame pacing and less heat."),
      s("KLBF_DSTORAGE_CACHE_MB", "Performance", "experimental", "MB (0 = off)", "1536", "Keeps decoded game data in memory and reuses it."),
      s("VICTORY_TEXTURE_MIP_DROP", "Memory", "experimental", "0..3", "0", "Leaves the top 1-3 detail levels out of big texture copies."),
      s("VICTORY_D3D12_DRED", "Debug", "debug only", "0|light|full", "0", "Records what the card was doing when it stopped answering."),
    ],
    suggested: (state.specVram ?? 8) <= 8.5 ? [{ name: "KLBF_8GB_SAFE", value: "1" }, { name: "VICTORY_TEXTURE_MIP_DROP", value: "1" }] : [],
  }
}

export const mockCatalog = [
  { id: "vm6-vicemods-heavy-weight", keys: ["vm6-vicemods-heavy-weight", "github.com/sweetbellly/heavy-weight-kerosene"], name: "Heavy Weight", summary: "Body-shape and physique addon for Kerosene, with presets you can save.", category: "fun", kind: "mod", version: "1.0.1", license: "GPL-3.0-or-later", repo: "https://github.com/sweetbellly/heavy-weight-kerosene", trust: "B", checked: false, updated: "2026-12-11T04:17:34.343Z", needs: null, deps: ["kerosene"], install: { id: "lib-github-com-sweetbellly-heavy-weight-kerosene", recipe: false, blocked: null, gone: false, host: true }, vm6: { owner: "vicemods", slug: "heavy-weight", page: "https://vicemods6.com/mods/opensource/heavy-weight", author: "OpenSource", handle: "opensource", verified: false, thumb: "https://api.vicemods6.com/media/media/01M94BH22AJE1SKXHVDNT4ACKX/01M94DQD8PC1D472ZGJWGQN1ZP.png?w=640", size: 1375181, downloads: 1806, followers: 3, rating: 4.5, ratings: 2, categories: ["gameplay", "characters"], tags: ["kerosene", "physique"], code: true, builds: ["1.0.2.1"], published: "2026-12-11T00:19:47.025Z", kind: "plugin" } },
  { id: "vm6-sineqz-nacht-ohne-gesetz", keys: ["vm6-sineqz-nacht-ohne-gesetz"], name: "The Purge Heist", summary: "The Purge over Vice City: sirens at 0:00 and 7:00, everyone against everyone.", category: "maps", kind: "mod", version: "2.0", license: "Custom", repo: "https://vicemods6.com/mods/sineqz/nacht-ohne-gesetz", trust: "C", checked: false, updated: "2026-12-12T00:00:00.000Z", needs: null, deps: ["vise"], install: { id: "lib-vicemods6-com-mods-sineqz-nacht-ohne-gesetz", recipe: false, blocked: null, gone: false, host: false }, vm6: { owner: "sineqz", slug: "nacht-ohne-gesetz", page: "https://vicemods6.com/mods/sineqz/nacht-ohne-gesetz", author: "Sineqz", handle: "sineqz", verified: false, thumb: null, size: 210000, downloads: 52, followers: 1, rating: null, ratings: 0, categories: ["world"], tags: ["purge"], code: true, builds: ["1.0.2.1"], published: "2026-12-12T00:00:00.000Z", kind: "plugin" } },
  { id: "mod-nothgm-save-garage", keys: ["mod-nothgm-save-garage", "github.com/nothgm/save-garage"], name: "save-garage", summary: "Free, open-source save editor for GTA VI story mode.", category: "tools", kind: "tool", version: "v1.4.0", license: "MIT", repo: "https://github.com/NotHGM/save-garage", trust: "A", checked: true, needs: null },
  { id: "mod-noamb15-gta6-ps5-to-victory", keys: ["mod-noamb15-gta6-ps5-to-victory", "github.com/noamb15/gta6-ps5-to-victory"], name: "gta6-ps5-to-victory", summary: "Transfer your PS5 save to PC.", category: "scripts", kind: "utility", version: "v0.3.1", license: "MIT", repo: "https://github.com/Noamb15/gta6-ps5-to-victory", trust: "A", checked: false, needs: null },
  { id: "mod-0x000null-vicehook", keys: ["mod-0x000null-vicehook", "github.com/0x000null/vicehook"], name: "vicehook", summary: "Script hook, .asi plugin loader and trainer.", category: "tools", kind: "framework", version: null, license: "GPL-3.0", repo: "https://github.com/0x000NULL/vicehook", trust: "B", checked: true, needs: null },
  { id: "viper-weather-fix", keys: ["viper-weather-fix", "github.com/viper-mods/mod-weather-fix"], name: "Weather Fix (Story Seasons)", summary: "Lets GTA VI's own weather system run on 1.0.2.1.", category: "scripts", kind: "mod", version: "0.2.1", license: "GPL-3.0-or-later", repo: "https://github.com/viper-mods/mod-weather-fix", trust: "B", checked: true, needs: "VIper" },
]

export const mockModDetails = {
  vm6: {
    description: "<p><strong>GitHub:</strong> <a href=\"https://github.com/sweetbellly/heavy-weight-kerosene\">github.com/sweetbellly/heavy-weight-kerosene</a></p><h3>Heavy Weight</h3><p>Body-shape and physique customization addon for <strong>Kerosene</strong> with presets.</p><ul><li>Save your own presets</li><li>Works on Jason and Lucia</li></ul><script>alert(1)</script>",
    media: [{ url: "https://api.vicemods6.com/media/media/01M94BH22AJE1SKXHVDNT4ACKX/01M94DQD8PC1D472ZGJWGQN1ZP.png", thumb: "https://api.vicemods6.com/media/media/01M94BH22AJE1SKXHVDNT4ACKX/01M94DQD8PC1D472ZGJWGQN1ZP.png?w=640" }],
    changelog: "<ul><li>Presets load faster.</li></ul>",
    license: "GPL-3.0-or-later",
    builds: ["1.0.2.1"],
    versions: 2,
    creator: { name: "OpenSource", handle: "opensource", bio: null, projects: 96, followers: 40, joined: "2026-12-01T00:00:00.000Z", verified: false },
    needs: ["Kerosene"],
    warned: false,
  },
  repo: null,
}
