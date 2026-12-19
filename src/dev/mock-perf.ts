import type { FrameCauseKind, FrameFixAnswer, PerfAnswer, PerfFrames, PerfMod, PerfSession, PerfStep, PerfTestView, PerfView } from "@/lib/types"

const day = 1_766_000_000
const vise: PerfMod = { id: "vise", name: "vise", version: "v0.6.2", kind: "dvr", on: true }
const hook: PerfMod = { id: "vicehook", name: "vicehook", version: "v0.11.0", kind: "dvr", on: true }
const menu: PerfMod = { id: "file:vicemenu.asi", name: "ViceMenu.asi", version: "6c1f0e2a9b3d", kind: "file", on: true }
const kerosene: PerfMod = { id: "file:kerosene.asi", name: "Kerosene.asi", version: "a41b77c0d9e5", kind: "file", on: true }

const frames: PerfFrames = {
  facts: {
    fps: 20.9,
    low: 8.8,
    minutes: 9,
    generation: 3,
    cap: 60,
    cap_in_file: true,
    caps: [20, 30, 40, 60, 120],
    frame_warp: true,
    neural: true,
    ray_reconstruction: true,
    textures: "default",
    card_gb: 8,
    memory: 0.94,
    over_budget: 88,
    pressure: 1,
    moved: false,
    waits: 1,
    settable: true,
  },
  causes: [
    {
      kind: "frame_generation",
      weight: 120,
      fix: [
        { key: "frame_generation", to: "2x" },
        { key: "frame_rate", to: "120" },
      ],
      applied: false,
    },
    {
      kind: "card_memory",
      weight: 92,
      fix: [
        { key: "texture_detail", to: "1 level down" },
        { key: "neural_rendering", to: "off" },
        { key: "ray_reconstruction", to: "off" },
      ],
      applied: false,
    },
    { kind: "frame_warp", weight: 60, fix: [{ key: "frame_warp", to: "off" }], applied: false },
    { kind: "neural_rendering", weight: 55, fix: [{ key: "neural_rendering", to: "off" }], applied: false },
  ],
}

const sessions: PerfSession[] = [
  {
    at: day + 7920,
    port: "skuza-oss/vodka",
    version: "v0.7.6",
    build: "926b76cb0a93-20261215054955",
    settings: "5d0c2be81f6a9e47",
    settings_moved: false,
    mods: [vise, hook, menu, kerosene],
    stats: { rows: 107, secs: 549, median: 20.9, mean: 21.5, low: 11.9, prep: 23.5, gpu: 0.3, draws: 3831 },
    counts: true,
    fall: { at: day + 8237, into: 317, before: 24.6, after: 17.7, lasted: 230 },
    waits: 1,
    test: null,
    verdict: {
      kind: "drop",
      base: 24.8,
      base_at: day + 6000,
      pct: -15.7,
      changes: [{ id: "file:kerosene.asi", name: "Kerosene.asi", kind: "file", how: "added", from: null, to: "a41b77c0d9e5" }],
      start_like_before: true,
    },
    frames,
  },
  {
    at: day + 6000,
    port: "skuza-oss/vodka",
    version: "v0.7.6",
    build: "926b76cb0a93-20261215054955",
    settings: "5d0c2be81f6a9e47",
    settings_moved: false,
    mods: [vise, hook, menu],
    stats: { rows: 53, secs: 272, median: 24.8, mean: 24.7, low: 17.2, prep: 23.2, gpu: 0, draws: 4095 },
    counts: true,
    fall: null,
    waits: 0,
    test: null,
    verdict: { kind: "steady", base: 25.1, base_at: day + 4300, pct: -1.2 },
  },
  {
    at: day + 4300,
    port: "skuza-oss/vodka",
    version: "v0.7.6",
    build: "926b76cb0a93-20261215054955",
    settings: "5d0c2be81f6a9e47",
    settings_moved: false,
    mods: [vise],
    stats: { rows: 81, secs: 415, median: 25.1, mean: 24.9, low: 18.9, prep: 23, gpu: 0, draws: 5023 },
    counts: true,
    fall: null,
    waits: 0,
    test: null,
    verdict: { kind: "steady", base: 23.6, base_at: day + 2700, pct: 6.4 },
  },
  {
    at: day + 2700,
    port: "skuza-oss/vodka",
    version: "v0.7.6",
    build: "926b76cb0a93-20261215054955",
    settings: "5d0c2be81f6a9e47",
    settings_moved: false,
    mods: [],
    stats: { rows: 154, secs: 790, median: 23.6, mean: 23.4, low: 11.3, prep: 20, gpu: 0.1, draws: 5837 },
    counts: true,
    fall: null,
    waits: 1,
    test: null,
    verdict: { kind: "first" },
  },
]

let test: PerfTestView | null = null

function running(step: number, off: string[]): PerfTestView {
  return {
    phase: "running",
    step,
    off,
    left: off,
    suspects: [{ id: "file:kerosene.asi", name: "Kerosene.asi", kind: "file" }],
    base: 24.8,
    bad: 20.9,
    results: [],
    culprit: null,
    cancel: false,
    kept_off: false,
    stuck: [],
    skipped: [],
    note: null,
    active: false,
  }
}

export function mockPerfView(repo: string): PerfView {
  return { sessions: repo.includes("vodka") ? sessions : [], test: repo.includes("vodka") ? test : null, playing: false }
}

export function mockPerfStep(_repo: string, step: PerfStep): PerfAnswer {
  if (step === "start") test = running(1, ["Kerosene.asi"])
  else if (step === "stop" || step === "dismiss") test = null
  else if (step === "keep_off" && test) test = { ...test, kept_off: true }
  else if (step === "put_back") test = null
  return { ok: true }
}

export function mockFrameFix(_repo: string, at: number, kind: FrameCauseKind, undo: boolean): FrameFixAnswer {
  const cause = sessions.find((s) => s.at === at)?.frames?.causes.find((c) => c.kind === kind)
  if (!cause || cause.fix.length === 0) return { ok: false, reason: "gone" }
  cause.applied = !undo
  return { ok: true }
}
