import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { LOCALES, setLocale, t } from "@/i18n"
import type { LarpSettingsView, NeuralOutcome, NeuralRuntimeView, Project } from "@/lib/types"

const state = vi.hoisted(() => ({ snap: { neural: null } }))
vi.mock("@/lib/store", () => ({
  useStore: (select: (s: typeof state) => unknown) => select(state),
  run: vi.fn(),
  allProjects: vi.fn(() => []),
  useAlias: vi.fn(),
  useJob: vi.fn(),
  useSelected: vi.fn(),
}))
vi.mock("@/lib/api", () => ({ act: vi.fn(() => new Promise(() => {})) }))

const { Dlss5View, stepText } = await import("./dlss5-card")

const port = { repo: "skuza-oss/vodka" } as Project
const markup = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#x27;")

const view = (change: Partial<NeuralRuntimeView> = {}): NeuralRuntimeView => ({
  supported: true,
  version: "310.9.16",
  package: "dlss-nr",
  card: "NVIDIA GeForce RTX 5050",
  driver: "616.56",
  min_driver: "610.88",
  unavailable: null,
  download: 182_609_524,
  state: "installed",
  folder: "C:\\Users\\player\\AppData\\Local\\DVR Launcher\\runtimes\\kits\\dlss",
  shared: true,
  blocked: null,
  running: false,
  present: ["dlss-nr"],
  last: null,
  last_stale: false,
  ...change,
})

const refused: NeuralOutcome = { ran: "failed", why: "driver_offer", detail: "NGX did not offer DLSS 5. Check driver and runtime", memory: false, scale: null, version: "v0.8.1", at: 1_766_170_624 }

const game = (values: Record<string, string> = {}, running = false): LarpSettingsView => ({
  exists: true,
  running,
  from_source: true,
  options: [
    { key: "upscaler", section: "picture", choices: ["off", "dlss", "fsr", "xess"], value: values.upscaler ?? "dlss", launch: false },
    { key: "neural_rendering", section: "picture", choices: ["off", "on"], value: values.neural_rendering ?? "on", launch: false },
    { key: "neural_rendering_scale", section: "picture", choices: ["100%", "75%", "50%", "25%"], value: values.neural_rendering_scale ?? "default", launch: false },
  ],
})

const show = (v: NeuralRuntimeView, g: LarpSettingsView | null = game()) => renderToStaticMarkup(<Dlss5View p={port} view={v} game={g} saving={false} change={() => {}} />)

afterEach(() => setLocale("en"))

it.each(LOCALES)("explains what it needs, what it costs, the four steps and why the RTX 50 driver refused it, in %s", (locale) => {
  setLocale(locale)
  const html = show(view({ last: refused }))
  for (const key of ["dvr.dlss5.lead", "dvr.dlss5.needs", "dvr.dlss5.needCard", "dvr.dlss5.needUpscaler", "dvr.dlss5.cost", "dvr.dlss5.step1", "dvr.dlss5.step2", "dvr.dlss5.step3", "dvr.dlss5.step4", "dvr.dlss5.inGame", "dvr.dlss5.scaleNote", "dvr.dlss5.last.title", "dvr.dlss5.last.failed", "dvr.dlss5.why.driver_offer_rtx50"] as const) {
    expect(html).toContain(markup(key.startsWith("dvr.dlss5.step") ? stepText(t(key)) : t(key)))
  }
  expect(html).toContain(markup(t("dvr.dlss5.needDriver", { min: "610.88" })))
  expect(stepText("\u20681\u2069. Get its file")).toBe("Get its file")
  expect(stepText("2. Turn it on")).toBe("Turn it on")
  for (const hint of ["full", "most", "half", "quarter"] as const) expect(html).toContain(markup(t(`dvr.dlss5.scale.${hint}`)))
  expect(html).toContain(markup(t("dvr.dlss5.yours", { value: "NVIDIA GeForce RTX 5050" })))
})

it("marks the picked resolution, with default as 100%, and keeps every choice usable", () => {
  const html = show(view())
  const checked = [...html.matchAll(/role="radio" aria-checked="true"[^>]*>.*?<span[^>]*>([^<]+)<\/span>/g)].map((m) => m[1])
  expect(checked).toEqual(["100%"])
  expect(show(view(), game({ neural_rendering_scale: "50%" }))).toMatch(/aria-checked="true"[^>]*>.*?50%/)
  expect(html).not.toMatch(/\sdisabled=""/)
  expect(html).toContain(markup(t("dvr.dlss5.last.none")))
})

it("locks the switch and the resolution while the game runs, and says to close it", () => {
  const html = show(view(), game({}, true))
  expect(html).toContain(markup(t("dvr.dlss5.closed")))
  expect((html.match(/<button[^>]*\sdisabled=""/g) ?? []).length).toBe(5)
})

it("says it worked at the resolution the game used, and that memory paused it at times", () => {
  const worked = show(view({ last: { ...refused, ran: "worked", why: null, detail: null, scale: 75, memory: true } }))
  expect(worked).toContain(markup(t("dvr.dlss5.last.worked", { scale: "75" })))
  expect(worked).toContain(markup(t("dvr.dlss5.last.memory")))
  expect(worked).not.toContain(markup(t("dvr.dlss5.last.later")))
  const stopped = show(view({ last: { ...refused, ran: "worked", why: "refused", scale: 100 } }))
  expect(stopped).toContain(markup(t("dvr.dlss5.last.later")))
  expect(stopped).toContain(markup(t("dvr.dlss5.why.refused")))
})

it("names a plain cause for each other reason, an older port version and a fix made since", () => {
  const other = show(view({ last: { ...refused, why: "other", detail: "Cannot own the NR session lock" }, last_stale: true }))
  expect(other).toContain(markup(t("dvr.dlss5.why.given")))
  expect(other).toContain("Cannot own the NR session lock")
  expect(other).toContain(markup(t("dvr.dlss5.last.stale")))
  const old = show(view({ package: "dlss-nr-compat", last: { ...refused, why: "old_driver" } }))
  expect(old).toContain(markup(t("dvr.dlss5.why.old_driver", { min: "610.88" })))
  const upscaler = show(view({ last: { ...refused, ran: "no_upscaler", why: null } }), game({ upscaler: "off" }))
  expect(upscaler).toContain(markup(t("dvr.dlss5.last.noUpscaler")))
  expect(upscaler).toContain(markup(t("dvr.dlss5.upscalerOff")))
  expect(upscaler).not.toContain(markup(t("dvr.dlss5.last.changed")))
  const fixed = show(view({ last: { ...refused, ran: "no_upscaler", why: null } }))
  expect(fixed).toContain(markup(t("dvr.dlss5.last.changed")))
})
