import type { AutoTuneView, GoalCheck, GoalFrames, GoalId, GoalLine, GoalPlan, GoalReason, GoalResult, GoalsView } from "@/lib/types"

const pc = { gpu: "NVIDIA GeForce RTX 5050", vram_gb: 8, ram_gb: 32, threads: 20, display: [2560, 1440] as [number, number] }
const applied = new Map<string, { goal: GoalId; at: number }>()

const line = (key: string, from: string, to: string, why: string, more: Partial<GoalLine> = {}): GoalLine => ({ key, from, to, why, mine: false, port: false, back: false, ...more })

const LINES: Record<GoalId, GoalLine[]> = {
  picture: [
    line("upscaler_mode", "balanced", "quality", "modeQuality8"),
    line("upscaler_sharpening", "default", "0.3", "sharpen"),
    line("texture_upgrades_a_frame", "default", "10", "sharpSooner"),
    line("gamma", "default", "30", "gammaNight"),
    line("texture_detail", "full", "1 level down", "tex1", { mine: true }),
  ],
  balanced: [
    line("crowd_density", "default", "85%", "streets"),
    line("traffic_density", "default", "85%", "streets"),
    line("gamma", "default", "30", "gammaNight"),
    line("texture_detail", "full", "1 level down", "tex1", { mine: true }),
  ],
  performance: [
    line("upscaler_mode", "balanced", "performance", "modePerf"),
    line("crowd_density", "default", "65%", "streets"),
    line("traffic_density", "default", "65%", "streets"),
    line("draw_scale", "default", "80%", "drawNear"),
    line("upscaler_sharpening", "default", "0.3", "sharpen"),
    line("dlss_preset", "default", "K", "presetK", { port: true }),
    line("gamma", "default", "30", "gammaNight"),
    line("texture_detail", "full", "2 levels down", "texPerf", { mine: true }),
  ],
}

const reason = (id: GoalReason["id"], word: GoalReason["word"], more: Partial<GoalReason> = {}): GoalReason => ({ id, word, gb: null, percent: null, keys: [], ...more })

function check(goal: GoalId, taken: string[], empty: boolean): GoalCheck {
  const full = !taken.includes("texture_detail")
  const cards = { card: "RTX 5050", from: 15, to: 28, reports: 3 }
  const frames: GoalFrames = empty
    ? { word: "fits", source: "none", from: null, to: null, sessions: 0, weight: "alike", bench: null, cards, players: null }
    : goal === "balanced"
      ? { word: "edge", source: "same", from: 22, to: 23.6, sessions: 2, weight: "alike", bench: null, cards, players: null }
      : { word: goal === "picture" ? "edge" : "fits", source: "other", from: 21.3, to: 28.7, sessions: 5, weight: goal === "picture" ? "heavier" : "lighter", bench: null, cards, players: null }
  const reasons = [
    full ? reason("textures", "edge", { gb: 8 }) : reason("cardFits", "fits", { gb: 8 }),
    ...(empty ? [] : [goal === "performance" && !full ? reason("cardLighter", "fits", { percent: 1.06 }) : reason("cardFull", "edge", { percent: 1.06 })]),
    reason("ramFits", "fits", { gb: 32 }),
    goal === "performance" ? reason("portMissing", "fits", { keys: ["draw_scale"] }) : reason("portFits", "fits"),
  ].sort((a, b) => Number(b.word === "edge") - Number(a.word === "edge"))
  return { word: [...reasons.map((r) => r.word), frames.word].includes("edge") ? "edge" : "fits", reasons, frames }
}

function result(goal: GoalId, at: number, kind: string): GoalResult {
  const none: GoalResult = { kind: "waiting", goal, at, session: null, sessions: 0, fps: null, base: null, pct: null, low: null, memory: null, expected: null, updated: false, moved: false, bench: null, next: [] }
  const seen = { ...none, session: at + 60, sessions: 1 }
  switch (kind) {
    case "yes":
      return { ...seen, kind, fps: 28.7, base: 22.6, pct: 27, low: [14.6, 18.4], memory: [0.97, 0.86], moved: true }
    case "even":
      return { ...seen, kind, fps: 22.8, base: 23.2, pct: -1.7, low: [16.7, 14], memory: [0.98, 1.05], next: ["undo", "balanced"] }
    case "no":
      return { ...seen, kind, fps: 17.1, base: 23.2, pct: -26.3, low: [16.7, 9.8], memory: [0.96, 1.06], updated: true, next: ["undo", "balanced"] }
    case "changed":
      return { ...seen, kind, next: ["undo"] }
    case "first":
      return { ...seen, kind, fps: 22.8 }
    case "short":
      return { ...seen, kind }
    default:
      return none
  }
}

export function mockGoals(repo: string, params: URLSearchParams, goal?: GoalId, take?: string[]): GoalsView {
  const asked = params.get("goal")
  const asking: GoalId = asked === "no" ? "picture" : "performance"
  const now = applied.get(repo) ?? (asked ? { goal: asking, at: 1_798_061_000 } : null)
  const base = { ...pc, own_settings: "Vodka", playing: params.get("larp") === "running" }
  if (params.get("goals") === "none") return { ...base, own_settings: null, applies: false }
  const plans = (Object.keys(LINES) as GoalId[]).map((id): GoalPlan => {
    const lines = now?.goal === id ? [] : LINES[id]
    const taken = id === goal && take ? take : lines.filter((l) => !l.mine).map((l) => l.key)
    return { goal: id, lines, check: check(id, taken, params.get("goals") === "new") }
  })
  return {
    ...base,
    applies: true,
    goals: plans,
    applied: now?.goal ?? null,
    undo: !!now,
    undo_old: params.get("undo") === "old",
    result: now ? result(now.goal, now.at, asked ?? "waiting") : null,
    advice: [{ key: "firstBuild", value: null }],
    hags_off: params.get("hags") === "off",
    files: [],
    nvidia_cache: false,
  }
}

export function mockApplyGoal(repo: string, params: URLSearchParams, goal: GoalId): GoalsView {
  applied.set(repo, { goal, at: Math.floor(Date.now() / 1000) })
  return { ...mockGoals(repo, params), result: result(goal, 0, "waiting") }
}

export function mockUndoGoal(repo: string): { kept: string[] } {
  applied.delete(repo)
  return { kept: [] }
}

export function mockGoalResult(repo: string, params: URLSearchParams): GoalResult | null {
  return mockGoals(repo, params).result ?? null
}

export function mockAutoTune(): AutoTuneView {
  return { ...pc, applies: true, changes: LINES.picture.filter((l) => !l.mine).length, undo: false, hdr: false, fits: [] }
}
