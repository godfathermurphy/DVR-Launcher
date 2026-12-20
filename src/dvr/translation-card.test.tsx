import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { LOCALES, setLocale, t } from "@/i18n"
import type { DvrTranslationRefusal, DvrTranslationView } from "@/lib/types"

vi.mock("@/lib/store", () => ({
  useStore: vi.fn(),
  run: vi.fn(),
  scheduleRefresh: vi.fn(),
  allProjects: vi.fn(() => []),
  useAlias: vi.fn(),
  useJob: vi.fn(),
  useSelected: vi.fn(),
}))
vi.mock("@/lib/api", () => ({ act: vi.fn(() => new Promise(() => {})), pickFolder: vi.fn() }))

const { ADVANCED_OPTIONS, MAIN_OPTIONS, TranslationView, enmaNote, fullLines, primaryStep, refusalText } = await import("./translation-card")

const markup = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#x27;")
const has = (html: string, text: string) => expect(html).toContain(markup(text))
const lacks = (html: string, text: string) => expect(html).not.toContain(markup(text))

const view = (change: Partial<DvrTranslationView> = {}): DvrTranslationView => ({
  state: "ready",
  problem: null,
  folder: "D:\\Games\\VODKA\\mods",
  files: [
    { name: "dvr_arabic.dll", present: true, size: 852_992, modified: 1_766_181_300 },
    { name: "dvr_arabic.pack", present: true, size: 17_035_878, modified: 1_766_181_300 },
    { name: "dvr_arabic.ini", present: true, size: 114, modified: 1_766_181_300 },
  ],
  lines: [197_051, 0, 0],
  settings: { enabled: true, level: "18plus", subtitles: true, align: false, labels: true, font: true, font_probe: true, subtitle_line_em: 25, log_movies: false },
  own_settings: true,
  source: { kind: "folder", place: "D:\\dvr-arabic\\dist", problem: null, lines: [197_051, 0, 0], size: 17_035_878, modified: 1_766_181_300, differs: false, newer: false },
  running: false,
  enma: false,
  levels: ["18plus", "medium", "clean"],
  line_min: 20,
  line_max: 60,
  line_default: 25,
  ...change,
})

const actions = { set: vi.fn(), install: vi.fn(), remove: vi.fn(), pick: vi.fn(), open: vi.fn(), removeEnma: vi.fn() }
const show = (v: DvrTranslationView, advancedOpen = false, enmaBusy = false) => renderToStaticMarkup(<TranslationView view={v} busy={null} actions={actions} advancedOpen={advancedOpen} enmaBusy={enmaBusy} />)
const switches = (html: string) => [...html.matchAll(/<button[^>]*role="switch"[^>]*>/g)].map((m) => m[0])
const buttons = (html: string) => [...html.matchAll(/<button[^>]*>(?:(?!<\/button>).)*<\/button>/g)].map((m) => m[0])
const button = (html: string, text: string) => buttons(html).find((b) => b.includes(markup(text)))

const OPTION_WORD = { subtitles: "subtitles", align: "align", labels: "labels", font: "font", font_probe: "fontProbe", log_movies: "logMovies" } as const

afterEach(() => setLocale("en"))

it.each(LOCALES)("shows the 18+ name, its warning text, the state and every option with its explanation, with no level to pick, in %s", (locale) => {
  setLocale(locale)
  const html = show(view())
  has(html, t("dvr.translation.title"))
  has(html, t("dvr.translation.adult"))
  has(html, t("dvr.translation.desc"))
  has(html, t("dvr.translation.state.on"))
  has(html, t("dvr.translation.lines", { count: 197_051 }))
  expect(html).not.toContain('role="radiogroup"')
  expect(html).not.toContain('role="radio"')
  for (const key of MAIN_OPTIONS) {
    has(html, t(`dvr.translation.options.${OPTION_WORD[key]}`))
    has(html, t(`dvr.translation.options.${OPTION_WORD[key]}Hint`))
  }
  has(html, t("dvr.translation.options.line"))
  has(html, t("dvr.translation.options.lineHint", { value: 25 }))
  has(html, t("dvr.translation.options.advanced"))
  for (const key of ADVANCED_OPTIONS) lacks(html, t(`dvr.translation.options.${OPTION_WORD[key]}`))
  has(html, t("dvr.translation.files.title"))
  has(html, t("dvr.translation.files.current"))
  has(html, t("dvr.translation.files.keep"))
  has(html, t("dvr.translation.files.remove"))
  lacks(html, t("dvr.translation.running"))
  lacks(html, t("dvr.translation.enma"))
  lacks(html, t("dvr.translation.enmaUnknown"))
})

it.each(LOCALES)("never names the translation after the launcher, in %s", (locale) => {
  setLocale(locale)
  for (const key of ["title", "desc", "lead", "enma", "enmaBefore", "enmaUnknown", "files.pickTitle", "done.installed", "done.updated", "done.removed"] as const) {
    expect(t(`dvr.translation.${key}`)).not.toMatch(/DVR/i)
  }
  expect(t("dvr.translation.title")).toContain("18")
  expect(t("dvr.translation.desc")).toContain("Enma World")
})

it("names it in Arabic the way the owner asked and points clean players to Enma World", () => {
  setLocale("ar")
  const html = show(view()).replace(/[\u2068\u2069]/g, "")
  expect(html).toContain("تعريب كامل +18")
  expect(html).toContain("للكبار فقط")
  expect(html).toContain("تعريب Enma World اللي تحت")
  for (const word of ["عام", "متوسط", "كيوت", "ترجمة DVR"]) expect(html).not.toContain(word)
})

it("keeps the right-to-left text option off and the subtitle line at 25 by default", () => {
  const html = show(view())
  const align = switches(html).find((s) => s.includes(markup(t("dvr.translation.options.align"))))
  expect(align).toContain('aria-checked="false"')
  expect(html).toMatch(/<input[^>]*type="range"[^>]*value="25"/)
})

it("keeps the developer options under Advanced until it is opened", () => {
  const closed = show(view())
  expect(closed).toContain('aria-expanded="false"')
  const open = show(view(), true)
  expect(open).toContain('aria-expanded="true"')
  for (const key of ADVANCED_OPTIONS) {
    has(open, t(`dvr.translation.options.${OPTION_WORD[key]}`))
    has(open, t(`dvr.translation.options.${OPTION_WORD[key]}Hint`))
  }
  expect(switches(open)).toHaveLength(1 + MAIN_OPTIONS.length + ADVANCED_OPTIONS.length)
  expect(switches(closed)).toHaveLength(1 + MAIN_OPTIONS.length)
})

it("locks every control while the game runs and says to close it", () => {
  const html = show(view({ running: true, enma: true }), true)
  has(html, t("dvr.translation.running"))
  expect(switches(html).every((s) => s.includes('disabled=""'))).toBe(true)
  expect(html).toMatch(/<input[^>]*type="range"[^>]*disabled=""/)
  expect(button(html, t("dvr.translation.files.remove"))).toContain('disabled=""')
  expect(button(html, t("dvr.translation.enmaRemove"))).toContain('disabled=""')
  const update = show(view({ running: true, source: { ...view().source!, differs: true, newer: true } }))
  expect(button(update, t("dvr.translation.files.update"))).toContain('disabled=""')
  const calm = show(view())
  expect(switches(calm).some((s) => s.includes('disabled=""'))).toBe(false)
})

it("warns when Enma World's translation is in the game files and offers its remove step, before and after installing", () => {
  const html = show(view({ enma: true }))
  has(html, t("dvr.translation.enma"))
  lacks(html, t("dvr.translation.enmaBefore"))
  expect(html).toContain('role="alert"')
  expect(button(html, t("dvr.translation.enmaRemove"))).not.toContain('disabled=""')
  const before = show(view({ enma: true, state: "missing", lines: [0, 0, 0] }))
  has(before, t("dvr.translation.enmaBefore"))
  lacks(before, t("dvr.translation.enma"))
  expect(button(before, t("dvr.translation.enmaRemove"))).toBeDefined()
  const working = show(view({ enma: true }), false, true)
  expect(button(working, t("dvr.translation.enmaRemove"))).toContain('disabled=""')
  const off = show(view({ enma: true, settings: { ...view().settings, enabled: false } }))
  has(off, t("dvr.translation.state.off"))
  has(off, t("dvr.translation.enma"))
})

it("only warns, with no button, when it cannot tell whether Enma World's translation is in the game files", () => {
  for (const state of ["ready", "missing"] as const) {
    const html = show(view({ enma: null, state }))
    has(html, t("dvr.translation.enmaUnknown"))
    lacks(html, t("dvr.translation.enma"))
    expect(button(html, t("dvr.translation.enmaRemove"))).toBeUndefined()
  }
  const clear = show(view({ enma: false }))
  lacks(clear, t("dvr.translation.enmaUnknown"))
  expect(button(clear, t("dvr.translation.enmaRemove"))).toBeUndefined()
  expect(enmaNote({ enma: true, state: "ready" })).toBe("installed")
  expect(enmaNote({ enma: true, state: "broken" })).toBe("installed")
  expect(enmaNote({ enma: true, state: "missing" })).toBe("before")
  expect(enmaNote({ enma: null, state: "ready" })).toBe("unknown")
  expect(enmaNote({ enma: false, state: "ready" })).toBe(null)
})

it("starts with a folder pick, installs from it, and offers the newer copy as an update", () => {
  const none = show(view({ state: "missing", lines: [0, 0, 0], source: null, own_settings: false }))
  has(none, t("dvr.translation.state.missing"))
  has(none, t("dvr.translation.lead"))
  has(none, t("dvr.translation.files.noSource"))
  has(none, t("dvr.translation.files.pick"))
  expect(none).not.toContain('role="switch"')
  lacks(none, t("dvr.translation.files.remove"))
  const picked = show(view({ state: "missing", lines: [0, 0, 0] }))
  has(picked, t("dvr.translation.files.install"))
  has(picked, t("dvr.translation.lines", { count: 197_051 }))
  const newer = show(view({ source: { ...view().source!, differs: true, newer: true } }))
  has(newer, t("dvr.translation.files.newer"))
  has(newer, t("dvr.translation.files.update"))
  const other = show(view({ source: { ...view().source!, differs: true } }))
  has(other, t("dvr.translation.files.different"))
  has(other, t("dvr.translation.files.replace"))
  const gone = show(view({ source: { ...view().source!, problem: "folder_missing" } }))
  has(gone, t("dvr.translation.files.problem.folder_missing"))
  has(gone, t("dvr.translation.files.pick"))
})

it("names the missing or damaged file of a half-installed translation", () => {
  const html = show(view({ state: "broken", problem: "pack_bad", lines: [0, 0, 0] }))
  has(html, t("dvr.translation.state.broken"))
  has(html, t("dvr.translation.broken", { problem: t("dvr.translation.files.problem.pack_bad") }))
  has(html, t("dvr.translation.files.reinstall"))
  has(html, t("dvr.translation.files.remove"))
})

it("works out the next step, the 18+ line count and every refusal text", () => {
  expect(primaryStep(view({ state: "missing", source: null }))).toBe("pick")
  expect(primaryStep(view({ state: "missing" }))).toBe("install")
  expect(primaryStep(view({ state: "broken" }))).toBe("reinstall")
  expect(primaryStep(view())).toBe(null)
  expect(primaryStep(view({ source: null }))).toBe(null)
  expect(primaryStep(view({ source: { ...view().source!, differs: true, newer: true } }))).toBe("update")
  expect(primaryStep(view({ source: { ...view().source!, differs: true } }))).toBe("replace")
  expect(primaryStep(view({ source: { ...view().source!, problem: "pack_bad" } }))).toBe("pick")
  expect(fullLines([197_051, 0, 0], ["18plus", "medium", "clean"])).toBe(197_051)
  expect(fullLines([4, 9, 0], ["medium", "18plus", "clean"])).toBe(9)
  expect(fullLines([4], ["medium", "clean"])).toBe(0)
  has(show(view({ settings: { ...view().settings, level: "clean" } })), t("dvr.translation.lines", { count: 197_051 }))
  const reasons: DvrTranslationRefusal[] = ["running", "missing", "no_source", "source_missing", "source_bad", "bad_value", "files"]
  for (const locale of LOCALES) {
    setLocale(locale)
    for (const reason of reasons) {
      const text = refusalText(t, reason, "access denied")
      expect(text.length).toBeGreaterThan(8)
      expect(text).not.toContain("dvr.translation")
    }
    expect(refusalText(t, "files", "access denied")).toContain("access denied")
  }
})
