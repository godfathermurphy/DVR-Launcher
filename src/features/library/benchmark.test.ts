import { describe, expect, it } from "vitest"
import type { BenchmarkRun, BenchmarkView } from "@/lib/types"
import { canPick, isMeasured, metricOf, minutesOf, progressOf, SAME, shownFor, valueOf } from "./benchmark"

const run = (id: string, more: Partial<BenchmarkRun> = {}): BenchmarkRun => ({
  id, batch: "b", track: "jason-house", variant: 0, repeat: 1, warmup: false, started: 1, secs: 90, status: "complete", code: null, reason: null, settings: {}, port: null, virage: "0.7.3", card: null, track_hash: "h", numbers: { fps: 60, p95_ms: 20, p99_ms: 25 }, passes: [], ...more,
})

describe("benchmark", () => {
  it("counts every run of the series in the time it gives", () => {
    const view = { tracks: [{ id: "jason-house", minutes: 2 }] } as BenchmarkView
    expect(minutesOf(view, "jason-house", 0, 1, false)).toBe(2)
    expect(minutesOf(view, "jason-house", 2, 3, true)).toBe(24)
  })

  it("compares only measured runs of one route, three at most", () => {
    expect(canPick(run("a", { warmup: true }), [])).toBe("unmeasured")
    expect(canPick(run("a", { status: "failed", numbers: null }), [])).toBe("unmeasured")
    expect(isMeasured(run("a", { status: "contaminated" }))).toBe(true)
    expect(canPick(run("b"), [run("a")])).toBe("yes")
    expect(canPick(run("b", { track_hash: "x" }), [run("a")])).toBe("other_route")
    expect(canPick(run("d"), [run("a"), run("b"), run("c")])).toBe("full")
    expect(canPick(run("a"), [run("a"), run("b"), run("c")])).toBe("yes")
  })

  it("turns frame times into frames a second", () => {
    const n = { fps: 60, p95_ms: 20, p99_ms: 25 }
    expect([metricOf(n, "average"), metricOf(n, "low5"), metricOf(n, "low1")]).toEqual([60, 50, 40])
  })

  it("shows the settings that matter and leaves out the mode of an upscaler that is off", () => {
    expect(shownFor({ upscaler: "off", upscaler_mode: "quality", hdr: "off", frame_rate: "default" })).toEqual(["profile", "resolution", "upscaler"])
    expect(shownFor({ upscaler: "dlss", frame_rate: "unlimited" })).toContain("frame_rate")
    expect(valueOf({ upscaler: "fsr" }, SAME, "upscaler")).toBe("fsr")
    expect(valueOf({ upscaler: "fsr" }, { ...SAME, upscaler: "dlss" }, "upscaler")).toBe("dlss")
  })

  it("says which place of a long route is being flown", () => {
    const pass = (status: string) => ({ name: "x", status, numbers: null })
    expect(progressOf(run("a", { passes: [pass("complete"), pass("running"), pass("not_run")] }))).toEqual({ at: 2, of: 3 })
    expect(progressOf(run("a", { passes: [pass("running")] }))).toBeNull()
  })
})
