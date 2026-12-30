import type { ViceModsBuild, ViceModsProblem, ViceModsStep, ViceModsVault, ViceModsVaultFreed, ViceModsView } from "@/lib/types"

let downloadStarted = 0

function mockStep(param: string | null): ViceModsStep {
  switch (param) {
    case "signedout":
      return "signed_out"
    case "notlinked":
    case "found":
      return "not_linked"
    case "ready":
    case "problems":
      return "ready"
    case "unknown":
      return "unknown"
    default:
      return "missing"
  }
}

const LARP = new Set(["Belobug/VIctory-Belobug-AMD", "avatarmanz/VIctory-7900XTX"])

const PRESET_MODS: Record<string, ViceModsBuild["mods"]> = {
  p1: [
    { ref: "vicemods/speedometer", name: "Speedometer", version: "0.1.0", on: true, works: true },
    { ref: "maksim-mods/menyoo", name: "Menyoo", version: "1.2.0", on: true, works: true },
    { ref: "garage-vi/expanded-vehicle-pack", name: "Expanded Vehicle Pack", version: "1.8.0", on: true, works: true },
    { ref: "vicemods/better-traffic", name: "Better Traffic", version: "0.4.1", on: true, works: true },
    { ref: "vicemods/handling-tweaks", name: "Handling Tweaks", version: "2.0.0", on: true, works: true },
    { ref: "darner-mods/radio-plus", name: "Radio Plus", version: "0.3.0", on: false, works: false },
  ],
  p2: [
    { ref: "vicemods/speedometer", name: "Speedometer", version: "0.1.0", on: true, works: true },
    { ref: "vicemods/cinematic-camera", name: "Cinematic Camera", version: "1.0.2", on: true, works: true },
  ],
}
const PRESETS = [
  { id: "p1", name: "Driving", count: PRESET_MODS.p1.filter((m) => m.on).length, mods: PRESET_MODS.p1 },
  { id: "p2", name: "Story", count: PRESET_MODS.p2.filter((m) => m.on).length, mods: PRESET_MODS.p2 },
]
const SUPPORTS = ["games/detect", "play", "play?profile", "profile", "profile/new"]

const chosen = new Map<string, string | null>([["Belobug/VIctory-Belobug-AMD", "p1"]])

export function mockChoosePreset(repo: string, preset: string | null) {
  chosen.set(repo, preset)
}

let vaultFreed = false

function mockVault(): ViceModsVault {
  const which = typeof location === "undefined" ? null : new URLSearchParams(location.search).get("vault")
  if (which === "saves") return { refused: null, old: 0, bytes: 0 }
  if (which === "refused") return { refused: 8, old: 0, bytes: 0 }
  if (vaultFreed) return { refused: which === "still" ? 8 : null, old: 0, bytes: 0 }
  return { refused: 8, old: 240, bytes: 389_346 }
}

export function mockFreeVault(): ViceModsVaultFreed {
  const removed = mockVault().old
  vaultFreed = true
  return { removed, kept: 0, vault: mockVault() }
}

export const MOCK_NO_LOADER = "DexNom/VIctory"

function mockProblem(repo: string, param: string | null): ViceModsProblem | null {
  if (param !== "problems") return null
  if (repo === "avatarmanz/VIctory-7900XTX") return { kind: "preset_gone" }
  if (repo !== "Belobug/VIctory-Belobug-AMD") return null
  const which = typeof location === "undefined" ? null : new URLSearchParams(location.search).get("problem")
  if (which === "no_loader") return { kind: "no_loader" }
  if (which === "moved") return { kind: "moved" }
  return { kind: "folder_missing", folder: "D:\\Games\\GTA VI" }
}

export function mockViceModsBuild(repo: string, name: string, param: string | null, platform: string): ViceModsBuild | null {
  if (platform !== "windows") return null
  const loader = LARP.has(repo)
  const step = mockStep(param)
  const app: ViceModsStep = step === "ready" && !loader ? "not_linked" : step
  const linked = loader && (step === "ready" || step === "signed_out")
  const known = linked
  const problem = loader && step === "ready" ? mockProblem(repo, param) : null

  const preset = known && problem?.kind !== "preset_gone" ? (chosen.get(repo) ?? null) : null
  const found = PRESETS.find((p) => p.id === preset)
  return {
    repo,
    name,
    id: repo.replace("/", "_").toLowerCase(),
    runtime: loader ? "larp" : "VIctory",
    loader,
    step: app,
    presets_known: known,
    own_saves: null,
    supports: step === "unknown" || step === "missing" ? [] : SUPPORTS,
    install: linked ? "01MOCKINSTALL" : null,
    preset: found ? found.id : null,
    preset_name: found?.name ?? null,
    count: found?.count ?? 0,
    presets: known ? PRESETS : [],
    mods: found ? PRESET_MODS[found.id] : [],
    problem,
    folder: linked && step === "ready" ? { path: "D:\\Games\\larp\\plugins", kind: "loader" } : null,
    unlinked_install: param === "found" && loader && app === "not_linked" ? "01MOCKFOUND" : null,
  }
}

export function mockViceMods(param: string | null, platform: string, install: boolean, builds: { repo: string; name: string }[] = []): ViceModsView {
  const which = install ? "downloading" : (param ?? "missing")
  if (install && !downloadStarted) downloadStarted = Date.now()
  const step = mockStep(param)
  const installed = step !== "missing"
  const view: ViceModsView = {
    available: platform === "windows",
    installed,
    version: !installed ? null : step === "unknown" ? "0.2.13" : "0.2.14",
    offer: { version: "0.2.14", size: 14_059_896 },
    install: { state: "idle" },
    download_page: "https://vicemods6.com/download",
    state: step === "not_linked" ? "ready" : step,
    builds: builds.map((b) => mockViceModsBuild(b.repo, b.name, param, platform)).filter((b): b is ViceModsBuild => !!b),
    sign_in_store_error: step === "signed_out" ? 8 : null,
    vault: step === "signed_out" ? mockVault() : null,
  }
  if (!view.available) return { ...view, installed: false, version: null, offer: null, state: "missing", builds: [] }
  if (which === "failed") return { ...view, install: { state: "failed", error: "The downloaded Vice Mods VI setup does not match its published SHA-256 checksum, so it was not started." } }
  if (which === "downloading" || downloadStarted) {
    const got = Math.min(14_059_896, ((Date.now() - (downloadStarted || Date.now() - 3000)) / 6000) * 14_059_896)
    return { ...view, install: got >= 14_059_896 ? { state: "started" } : { state: "downloading", got, total: 14_059_896 } }
  }
  return view
}
