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

const { ADVANCED_OPTIONS, MAIN_OPTIONS, TranslationView, activeLines, primaryStep, refusalText } = await import("./translation-card")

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
  settings: { enabled: true, level: "18plus", subtitles: true, align: true, labels: true, font: true, font_probe: true, subtitle_line_em: 34, log_movies: false },
  own_settings: true,
  source: { kind: "folder", place: "D:\\dvr-arabic\\dist", problem: null, lines: [197_051, 0, 0], size: 17_035_878, modified: 1_766_181_300, differs: false, newer: false },
  running: false,
  enma: false,
  levels: ["18plus", "medium", "clean"],
  line_min: 20,
  line_max: 60,
  line_default: 34,
  ...change,
})

const actions = { set: vi.fn(), install: vi.fn(), remove: vi.fn(), pick: vi.fn(), open: vi.fn(), openMods: vi.fn() }
const show = (v: DvrTranslationView, advancedOpen = false) => renderToStaticMarkup(<TranslationView view={v} busy={null} actions={actions} advancedOpen={advancedOpen} />)
const radios = (html: string) => [...html.matchAll(/<button[^>]*role="radio"[^>]*>/g)].map((m) => m[0])
const switches = (html: string) => [...html.matchAll(/<button[^>]*role="switch"[^>]*>/g)].map((m) => m[0])

const OPTION_WORD = { subtitles: "subtitles", align: "align", labels: "labels", font: "font", font_probe: "fontProbe", log_movies: "logMovies" } as const

afterEach(() => setLocale("en"))

it.each(LOCALES)("shows the state, the three levels and every option with its explanation, in %s", (locale) => {
  setLocale(locale)
  const html = show(view())
  has(html, t("dvr.translation.title"))
  has(html, t("dvr.translation.state.on"))
  has(html, t("dvr.translation.level.title"))
  for (const word of ["clean", "medium", "full"] as const) {
    has(html, t(`dvr.translation.level.${word}`))
    has(html, t(`dvr.translation.level.${word}Hint`))
  }
  has(html, t("dvr.translation.lines", { count: 197_051 }))
  has(html, t("dvr.translation.level.none"))
  has(html, t("dvr.translation.level.locked"))
  for (const key of MAIN_OPTIONS) {
    has(html, t(`dvr.translation.options.${OPTION_WORD[key]}`))
    has(html, t(`dvr.translation.options.${OPTION_WORD[key]}Hint`))
  }
  has(html, t("dvr.translation.options.line"))
  has(html, t("dvr.translation.options.lineHint", { value: 34 }))
  has(html, t("dvr.translation.options.advanced"))
  for (const key of ADVANCED_OPTIONS) lacks(html, t(`dvr.translation.options.${OPTION_WORD[key]}`))
  has(html, t("dvr.translation.files.title"))
  has(html, t("dvr.translation.files.current"))
  has(html, t("dvr.translation.files.keep"))
  has(html, t("dvr.translation.files.remove"))
  lacks(html, t("dvr.translation.running"))
  lacks(html, t("dvr.translation.enma"))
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

it("marks the chosen level and locks the levels with no lines, saying why", () => {
  const html = show(view())
  const [clean, medium, full] = radios(html)
  expect(full).toContain('aria-checked="true"')
  expect(full).not.toContain('disabled=""')
  for (const locked of [clean, medium]) {
    expect(locked).toContain('aria-checked="false"')
    expect(locked).toContain('disabled=""')
    expect(locked).toContain(`title="${markup(t("dvr.translation.level.locked"))}"`)
  }
  const all = show(view({ lines: [10, 6, 3] }))
  expect(radios(all).every((r) => !r.includes('disabled=""'))).toBe(true)
  lacks(all, t("dvr.translation.level.locked"))
})

it("locks every control while the game runs and says to close it", () => {
  const html = show(view({ running: true }), true)
  has(html, t("dvr.translation.running"))
  expect(switches(html).every((s) => s.includes('disabled=""'))).toBe(true)
  expect(radios(html).every((r) => r.includes('disabled=""'))).toBe(true)
  expect(html).toMatch(/<input[^>]*type="range"[^>]*disabled=""/)
  const remove = [...html.matchAll(/<button[^>]*>(?:(?!<\/button>).)*<\/button>/g)].map((m) => m[0]).find((b) => b.includes(markup(t("dvr.translation.files.remove"))))
  expect(remove).toContain('disabled=""')
  const update = show(view({ running: true, source: { ...view().source!, differs: true, newer: true } }))
  const button = [...update.matchAll(/<button[^>]*>(?:(?!<\/button>).)*<\/button>/g)].map((m) => m[0]).find((b) => b.includes(markup(t("dvr.translation.files.update"))))
  expect(button).toContain('disabled=""')
  const calm = show(view())
  expect(switches(calm).some((s) => s.includes('disabled=""'))).toBe(false)
})

it("warns when Enma World's translation is also in the game and offers to remove it", () => {
  const html = show(view({ enma: true }))
  has(html, t("dvr.translation.enma"))
  has(html, t("dvr.translation.enmaRemove"))
  expect(html).toContain('role="alert"')
  const notOurs = show(view({ enma: true, state: "missing", lines: [0, 0, 0] }))
  lacks(notOurs, t("dvr.translation.enma"))
})

it("starts with a folder pick, installs from it, and offers the newer copy as an update", () => {
  const none = show(view({ state: "missing", lines: [0, 0, 0], source: null, own_settings: false }))
  has(none, t("dvr.translation.state.missing"))
  has(none, t("dvr.translation.lead"))
  has(none, t("dvr.translation.files.noSource"))
  has(none, t("dvr.translation.files.pick"))
  expect(none).not.toContain('role="radiogroup"')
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

it("works out the next step, the shown line count and every refusal text", () => {
  expect(primaryStep(view({ state: "missing", source: null }))).toBe("pick")
  expect(primaryStep(view({ state: "missing" }))).toBe("install")
  expect(primaryStep(view({ state: "broken" }))).toBe("reinstall")
  expect(primaryStep(view())).toBe(null)
  expect(primaryStep(view({ source: null }))).toBe(null)
  expect(primaryStep(view({ source: { ...view().source!, differs: true, newer: true } }))).toBe("update")
  expect(primaryStep(view({ source: { ...view().source!, differs: true } }))).toBe("replace")
  expect(primaryStep(view({ source: { ...view().source!, problem: "pack_bad" } }))).toBe("pick")
  expect(activeLines(view())).toEqual({ lines: 197_051, fallback: false })
  expect(activeLines(view({ settings: { ...view().settings, level: "medium" } }))).toEqual({ lines: 197_051, fallback: true })
  expect(activeLines(view({ lines: [9, 4, 0], settings: { ...view().settings, level: "medium" } }))).toEqual({ lines: 4, fallback: false })
  has(show(view({ settings: { ...view().settings, level: "clean" } })), t("dvr.translation.level.fallback"))
  const reasons: DvrTranslationRefusal[] = ["running", "missing", "no_source", "source_missing", "source_bad", "empty_level", "bad_value", "files"]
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

it("names the levels in Arabic the way the plan says, with no childish word", () => {
  setLocale("ar")
  const html = show(view({ lines: [5, 5, 5] })).replace(/[\u2068\u2069]/g, "")
  for (const name of ["عام", "متوسط", "+18", "ترجمة DVR"]) expect(html).toContain(name)
  expect(html).not.toContain("كيوت")
})
