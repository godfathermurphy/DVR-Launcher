import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { LOCALES, setLocale, t } from "@/i18n"
import type { EngineView, Project } from "@/lib/types"

const state = vi.hoisted(() => ({ snap: { job: { running: true, repo: "ProjectLeonida/mandy", generation: 3, native: null as unknown, problem: null as unknown } } }))
vi.mock("@/lib/store", () => ({
  useStore: (select: (s: typeof state) => unknown) => select(state),
  run: vi.fn(),
}))

const { EngineChoice, EngineNote, ltr, shortOfRoom } = await import("./engine-choice")

const engine = (change: Partial<EngineView> = {}): EngineView => ({ native: false, there: true, missing: [], ready: false, made: false, needs_gb: 11, free_gb: 220, drive: "F:", ...change })
const port = (view: EngineView | null) => ({ repo: "ProjectLeonida/mandy", engine: view }) as Project
const markup = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#x27;")
const choice = (change: Partial<EngineView> = {}) => renderToStaticMarkup(<EngineChoice project={port(engine(change))} />)

afterEach(() => {
  setLocale("en")
  state.snap.job.native = null
  state.snap.job.problem = null
})

it("is not there for a port without a native engine", () => {
  expect(renderToStaticMarkup(<EngineChoice project={port(null)} />)).toBe("")
})

it.each(LOCALES)("says what the native engine is for, what it costs and that it is a trial, in %s", (locale) => {
  setLocale(locale)
  const html = choice()
  for (const text of [t("dvr.engine.trial"), t("dvr.engine.about"), t("dvr.engine.first", { needs: 11, drive: ltr("F:") }), t("dvr.engine.safe")]) expect(html).toContain(markup(text))
  expect(html.match(/aria-checked="true"/g)).toHaveLength(1)
  expect(html.indexOf('aria-checked="true"')).toBeLessThan(html.indexOf(markup(t("dvr.engine.trial"))))
  expect(html).not.toContain(markup(t("dvr.engine.free", { drive: ltr("F:"), free: 220 })))
})

it("tells a full drive, a new driver and an engine that is ready apart", () => {
  expect(shortOfRoom(engine({ free_gb: 5 }))).toBe(true)
  expect(shortOfRoom(engine({ free_gb: null }))).toBe(false)
  expect(shortOfRoom(engine({ free_gb: 5, ready: true }))).toBe(false)
  expect(choice({ free_gb: 5 })).toContain(t("dvr.engine.free", { drive: ltr("F:"), free: 5 }))
  expect(choice({ made: true, needs_gb: 5 })).toContain(t("dvr.engine.again"))
  const ready = choice({ needs_gb: 0, ready: true, native: true })
  expect(ready).toContain(t("dvr.engine.ready"))
  expect(ready.lastIndexOf('aria-checked="true"')).toBeGreaterThan(ready.indexOf('aria-checked="false"'))
})

it("names the files an antivirus took", () => {
  const html = choice({ native: true, there: false, missing: ["make-pack.exe"] })
  expect(html).toContain(t("dvr.engine.missing", { files: ltr("make-pack.exe") }))
  expect(html).not.toContain(t("dvr.engine.first", { needs: 11, drive: ltr("F:") }))
})

it("shows why the stable engine plays instead", () => {
  const note = () => renderToStaticMarkup(<EngineNote p={port(engine({ native: true }))} />)
  expect(note()).toBe("")
  state.snap.job.native = { plays: true, unused: null }
  expect(note()).toBe("")
  state.snap.job.native = { plays: false, unused: "the game is running already" }
  expect(note()).toContain("the game is running already")
  expect(note()).toContain(t("dvr.engine.back"))
  state.snap.job.problem = { group: "native_engine", fix: null, during: "warm" }
  expect(note()).toBe("")
})
