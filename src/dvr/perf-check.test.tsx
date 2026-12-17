import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { LOCALES, setLocale, t } from "@/i18n"
import type { PerfView, Project } from "@/lib/types"
import { mockPerfStep, mockPerfView } from "@/dev/mock-perf"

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
