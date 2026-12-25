import type { BenchmarkRun, BenchmarkView } from "@/lib/types"

const params = new URLSearchParams(location.search)
const gone = new Set<string>()
let running = false

export function mockBenchmarkStart() {
  running = true
}

export function mockBenchmarkStop() {
  running = false
}

export function mockBenchmarkRemove(id: string) {
  gone.add(id)
}

export function mockBenchmark(repo: string): BenchmarkView {
  const now = { profile: "series-s", resolution: "2560x1440", upscaler: "dlss", upscaler_mode: "quality", texture_detail: "default", frame_rate: "unlimited", reflex: "on", hdr: "off" }
  const at = Math.floor(Date.now() / 1000)
  const make = (id: string, more: Partial<BenchmarkRun>): BenchmarkRun => ({ id, batch: "a", track: "virage-reference", variant: 0, repeat: 1, warmup: false, started: at - 3600, secs: 640, status: "complete", code: null, reason: null, settings: now, port: "v2.2.0", virage: "0.7.3", card: "NVIDIA GeForce RTX 3070", track_hash: "r", numbers: { fps: 61.4, p95_ms: 21.3, p99_ms: 27.8 }, passes: [], ...more })
  const runs = repo && params.get("bench") === "none" ? [] : [
    ...(running ? [make("9-run", { status: "running", numbers: null, track_hash: null, started: at, passes: ["abismo-key-road", "vice-city-downtown-1", "atlantic-coast", "port-gellhorn-road", "jason-house", "fast-drive"].map((name, i) => ({ name, status: i === 0 ? "complete" : i === 1 ? "running" : "not_run", numbers: null })) })] : []),
    make("5-e", { variant: 2, settings: { ...now, profile: "ps5-pro", upscaler: "fsr" }, numbers: { fps: 44.2, p95_ms: 30.1, p99_ms: 39.4 } }),
    make("4-d", { variant: 1, settings: { ...now, upscaler_mode: "performance", texture_detail: "1 level down" }, numbers: { fps: 78.9, p95_ms: 16.2, p99_ms: 20.5 } }),
    make("3-c", {}),
    make("2-b", { repeat: 0, warmup: true }),
    make("1-a", { status: "contaminated", track: "jason-house", track_hash: "j", started: at - 90000 }),
    make("0-z", { status: "failed", code: "game_exited", reason: "The game process ended", numbers: null, track_hash: null, started: at - 95000 }),
  ]
  return {
    ready: params.get("bench") !== "none",
    version: "0.7.3",
    mb: 7,
    active: running,
    tracks: [["virage-reference", 11], ["atlantic", 6], ["atlantic-day-night", 12], ["abismo-key-road", 2], ["vice-city-downtown-1", 2], ["atlantic-coast", 2], ["port-gellhorn-road", 2], ["jason-house", 2], ["fast-drive", 4], ["emerald-spring", 2]].map(([id, minutes]) => ({ id: id as string, minutes: minutes as number })),
    choices: { resolution: ["3840x2160", "2560x1440", "1920x1080", "1280x720"], profile: ["series-s", "series-x", "ps5-pro"], upscaler: ["off", "dlss", "fsr"], upscaler_mode: ["native", "ultra quality", "quality", "balanced", "performance", "ultra performance"], texture_detail: ["full", "1 level down", "2 levels down"] },
    now,
    runs: runs.filter((run) => !gone.has(run.id)),
  }
}
