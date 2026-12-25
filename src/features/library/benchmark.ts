import type { BenchmarkNumbers, BenchmarkRun, BenchmarkVariant, BenchmarkView } from "@/lib/types"

export const MAX_SETUPS = 3
export const MAX_COMPARED = 3
export const FIELDS = ["resolution", "profile", "upscaler", "upscaler_mode", "texture_detail"] as const satisfies readonly (keyof BenchmarkVariant)[]
export const SHOWN = ["profile", "resolution", "upscaler", "upscaler_mode", "texture_detail", "frame_rate", "reflex", "hdr"] as const
export const SAME: BenchmarkVariant = { resolution: "current", profile: "current", upscaler: "current", upscaler_mode: "current", texture_detail: "current" }
export const SERIES = ["var(--color-series-1)", "var(--color-series-2)", "var(--color-series-3)"] as const

export type Field = (typeof FIELDS)[number]
export type Shown = (typeof SHOWN)[number]
export type Metric = "average" | "low5" | "low1"
export type Measured = BenchmarkRun & { numbers: BenchmarkNumbers }

export const NAMED = ["virage-reference", "atlantic-day-night", "jason-house", "fast-drive"] as const
export type Named = (typeof NAMED)[number]

export const isNamed = (id: string): id is Named => (NAMED as readonly string[]).includes(id)
export const placeName = (id: string) =>
  id
    .replace(/-\d+$/, "")
    .split("-")
    .map((word) => word.charAt(0).toUpperCase() + word.slice(1))
    .join(" ")

export const runsOf = (setups: number, repeats: number, warmup: boolean) => (setups + 1) * (repeats + (warmup ? 1 : 0))

export function minutesOf(view: BenchmarkView, track: string, setups: number, repeats: number, warmup: boolean) {
  return (view.tracks.find((x) => x.id === track)?.minutes ?? 0) * runsOf(setups, repeats, warmup)
}

export const valueOf = (now: Record<string, string>, setup: BenchmarkVariant, key: Field) => (setup[key] === "current" ? (now[key] ?? "default") : setup[key])

export function shownFor(settings: Record<string, string>): Shown[] {
  return SHOWN.filter((key) => {
    const value = settings[key] ?? "default"
    if (key === "upscaler_mode") return settings.upscaler !== "off"
    if (key === "profile" || key === "resolution" || key === "upscaler") return true
    return value !== "default" && !(key === "hdr" && value === "off")
  })
}

export const isMeasured = (run: BenchmarkRun): run is Measured => !run.warmup && (run.status === "complete" || run.status === "contaminated") && run.numbers !== null && !!run.track_hash

export function canPick(run: BenchmarkRun, picked: BenchmarkRun[]): "yes" | "unmeasured" | "full" | "other_route" {
  if (!isMeasured(run)) return "unmeasured"
  if (picked.some((x) => x.id === run.id)) return "yes"
  if (picked.length >= MAX_COMPARED) return "full"
  return picked.length === 0 || picked[0].track_hash === run.track_hash ? "yes" : "other_route"
}

export function metricOf(n: BenchmarkNumbers, metric: Metric): number {
  if (metric === "average") return n.fps
  return 1000 / (metric === "low5" ? n.p95_ms : n.p99_ms)
}

export const METRICS: readonly Metric[] = ["average", "low5", "low1"]

export function progressOf(run: BenchmarkRun): { at: number; of: number } | null {
  if (run.passes.length < 2) return null
  const done = run.passes.filter((p) => p.status === "complete").length
  return { at: Math.min(done + 1, run.passes.length), of: run.passes.length }
}
