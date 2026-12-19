import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { LOCALES, formatList, formatNumber, setLocale, t } from "@/i18n"
import type { PerfView, Project } from "@/lib/types"
import { mockFrameFix, mockPerfStep, mockPerfView } from "@/dev/mock-perf"
import { percent } from "@/features/bench/format"

const state = vi.hoisted(() => ({ snap: { job: { running: false, generation: 1 }, list: { items: [] } }, dialog: null }))
vi.mock("@/lib/store", () => ({
  useStore: Object.assign((select: (s: typeof state) => unknown) => select(state), { getState: () => ({ ...state, open: vi.fn() }) }),
  run: vi.fn(),
  scheduleRefresh: vi.fn(),
  allProjects: vi.fn(() => []),
  useAlias: vi.fn(),
  useJob: vi.fn(),
}))
vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} })
const perf = vi.hoisted(() => ({ views: {} as Record<string, unknown> }))
vi.mock("./perf-store", () => ({
  usePerfStore: (select: (s: typeof perf) => unknown) => select(perf),
  loadPerf: vi.fn(async () => null),
  testRunning: () => false,
}))

const { PerfCard } = await import("./perf-check")

const port = { repo: "skuza-oss/vodka" } as Project
const markup = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#x27;")
const show = (view: PerfView) => {
  perf.views = { [port.repo]: view }
  return renderToStaticMarkup(<PerfCard p={port} />)
}

afterEach(() => {
  setLocale("en")
  mockPerfStep(port.repo, "stop")
})

it.each(LOCALES)("names the mod added since the last good session and offers the test, in %s", (locale) => {
  setLocale(locale)
  const html = show(mockPerfView(port.repo))
  expect(html).toContain(markup(t("dvr.perf.drop.title")))
  expect(html).toContain("Kerosene.asi")
  expect(html).toContain(markup(t("dvr.perf.drop.test")))
  expect(html).toContain(markup(t("dvr.perf.sessions")))
  expect(html).toContain("WorldSmith")
})

it("shows the running step with a way to stop it, and only a result line without a drop", () => {
  mockPerfStep(port.repo, "start")
  const html = show(mockPerfView(port.repo))
  expect(html).toContain(markup(t("dvr.perf.test.title", { step: "1" })))
  expect(html).toContain(markup(t("dvr.perf.test.stop")))
  expect(html).toContain("Kerosene.asi")
  mockPerfStep(port.repo, "stop")
  const steady = mockPerfView(port.repo)
  const calm = show({ ...steady, sessions: steady.sessions.slice(1) })
  expect(calm).not.toContain(markup(t("dvr.perf.drop.title")))
  expect(calm).toContain(markup(t("dvr.perf.sessions")))
  expect(show({ sessions: [], test: null, playing: false })).toBe("")
})

it.each(LOCALES)("says 3x with a 60 cap lowered the frames before the full card, with a fix to apply, in %s", (locale) => {
  setLocale(locale)
  const view = mockPerfView(port.repo)
  const html = show(view)
  const capped = markup(t("dvr.frames.cause.frame_generation.what", { times: "3x", cap: formatNumber(60), real: formatNumber(20) }))
  const memory = markup(t("dvr.frames.cause.card_memory.whatBoth", { peak: percent(0.94), over: formatNumber(88) }))
  expect(html).toContain(markup(t("dvr.frames.title")))
  expect(html).toContain(capped)
  expect(html).toContain(memory)
  expect(html.indexOf(capped)).toBeLessThan(html.indexOf(memory))
  expect(html).toContain(markup(t("dvr.frames.cause.frame_warp.what", { real: formatNumber(20) })))
  expect(html).toContain(markup(t("dvr.frames.cause.neural_rendering.what", { gb: formatNumber(8) })))
  expect(html).toContain(markup(t("dvr.frames.apply")))
  const list = formatList([t("dvr.frames.set", { setting: t("dvr.frames.setting.frame_generation"), value: "2x" }), t("dvr.frames.set", { setting: t("dvr.frames.setting.frame_rate"), value: "120" })])
  expect(html).toContain(markup(t("dvr.frames.changes", { list })))
})

it("shows an applied fix with Undo, keeps the buttons off while the game runs, and leaves older sessions alone", () => {
  const view = mockPerfView(port.repo)
  const at = view.sessions[0].at
  expect(show(view)).toContain("Sets frame generation to 2x and frame-rate cap to 120.")
  mockFrameFix(port.repo, at, "frame_generation", false)
  const applied = show(mockPerfView(port.repo))
  expect(applied).toContain("Set for your next start: frame generation to 2x and frame-rate cap to 120.")
  expect(applied).toContain(markup(t("dvr.frames.undo")))
  mockFrameFix(port.repo, at, "frame_generation", true)
  expect(show(mockPerfView(port.repo))).not.toContain("Set for your next start")
  expect(show({ ...view, playing: true })).toContain(`title="${markup(t("dvr.frames.closeGame"))}"`)
  expect(show({ ...view, sessions: view.sessions.slice(1) })).not.toContain(markup(t("dvr.frames.title")))
  expect(mockFrameFix(port.repo, at, "unclear", false)).toEqual({ ok: false, reason: "gone" })
})
