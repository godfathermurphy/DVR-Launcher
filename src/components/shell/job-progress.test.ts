import { beforeAll, describe, expect, it } from "vitest"
import { setLocale } from "@/i18n"
import { clockText, progressLabel, progressShare } from "./job-progress"
import type { JobProgress } from "@/lib/types"

beforeAll(() => setLocale("en"))

const at = (over: Partial<JobProgress>): JobProgress => ({ phase: "compiling", done: 0, total: null, failed: 0, ...over })

describe("job progress", () => {
  it("says nothing when the job's tools said nothing", () => {
    expect(progressLabel(null)).toBeNull()
    expect(progressShare(undefined)).toBeNull()
  })

  it("counts a build against its total", () => {
    const p = at({ done: 120, total: 340 })
    expect(progressLabel(p)).toBe("Building · 120 of 340")
    expect(progressShare(p)).toBeCloseTo(120 / 340)
  })

  it("shows git's object counts as a share, rounded down", () => {
    expect(progressLabel(at({ phase: "receiving", done: 429, total: 1000 }))).toBe("Downloading · 42%")
  })

  it("keeps the bar unsure without a total: the count alone, or the phase", () => {
    const p = at({ phase: "translating", done: 4000 })
    expect(progressShare(p)).toBeNull()
    expect(progressLabel(p)).toBe("Preparing shaders · 4,000")
    expect(progressLabel(at({ phase: "receiving" }))).toBe("Downloading")
  })

  it("names a downloaded file with its real size, share, speed and time left", () => {
    const p = at({ phase: "downloading", name: "vodka-win64.zip", done: 300 * 1048576, total: 1200 * 1048576, rate: 12.5 * 1048576 })
    expect(progressShare(p)).toBeCloseTo(0.25)
    expect(progressLabel(p, 72)).toBe("Downloading vodka-win64.zip · 300 MB of 1.17 GB · 25% · 12.5 MB/s · 1:12 left")
    expect(progressLabel(at({ phase: "downloading", done: 5 * 1048576 }))).toBe("Downloading · 5 MB")
  })

  it("writes time left as minutes and seconds, with hours when long", () => {
    expect(clockText(5)).toBe("0:05")
    expect(clockText(3725)).toBe("1:02:05")
  })

  it("never fills past the end", () => {
    expect(progressShare(at({ done: 12, total: 10 }))).toBe(1)
  })
})
