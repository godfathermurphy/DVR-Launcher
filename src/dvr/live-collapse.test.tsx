import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { LOCALES, setLocale, t } from "@/i18n"
import type { LiveStats, Project } from "@/lib/types"
import { LivePanel } from "./parts"

const state = vi.hoisted(() => ({ snap: { job: { running: true, repo: "owner/larp", stage_kind: "playing", live: null as unknown } } }))
vi.mock("@/lib/store", () => ({
  useStore: (select: (s: typeof state) => unknown) => select(state),
  run: vi.fn(),
  allProjects: vi.fn(() => []),
  useAlias: vi.fn(),
  useJob: vi.fn(),
  useSelected: vi.fn(),
}))

const playing = (steps: boolean): LiveStats => ({
  fps: 6.2,
  frame_ms: 161.3,
  low_fps: 4.1,
  vram_used_mb: 6905,
  vram_budget_mb: 6950,
  gpu_busy: 99,
  making: 0,
  history: [41.5, 40.8, 7.1, 6.2],
  collapse: { minute: 18, wait_ms: 96.4, best_wait_ms: 3.1, fps: 6.2, best_fps: 41.5, by_port: false, steps },
})
const project = { repo: "owner/larp" } as Project
const markup = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#x27;")

afterEach(() => setLocale("en"))

it.each(LOCALES)("says DVR lowers the settings only when it will, in %s", (locale) => {
  setLocale(locale)
  const step = markup(t("dvr.live.collapseStep"))
  state.snap.job.live = playing(true)
  const stepping = renderToStaticMarkup(<LivePanel p={project} />)
  expect(stepping).toContain(markup(t("dvr.live.collapse", { minute: 18, wait: 96, best: 3 })))
  expect(stepping).toContain(step)
  state.snap.job.live = playing(false)
  const quiet = renderToStaticMarkup(<LivePanel p={project} />)
  expect(quiet).toContain(markup(t("dvr.live.collapse", { minute: 18, wait: 96, best: 3 })))
  expect(quiet).not.toContain(step)
  for (const text of [t("dvr.live.collapse", { minute: 18, wait: 96, best: 3 }), t("overlay.bar.collapseHint"), t("dvr.tune.also.collapse", { value: "18" })]) expect(text).not.toContain("DVR")
  expect(t("overlay.bar.collapseStep")).toContain("DVR")
})

it("keeps the bar's warning short where it was cut and names the game port as a port in Chinese", () => {
  setLocale("ru")
  expect(t("overlay.bar.collapse")).toBe("VRAM заполнена: перезапустите игру")
  setLocale("hu")
  expect(t("overlay.bar.collapse")).toBe("Megtelt a VRAM: indítsd újra a játékot")
  for (const locale of ["zh-CN", "zh-TW"] as const) {
    setLocale(locale)
    for (const text of [t("dvr.tune.also.updateFix"), t("library.graphics.streamBudgetHint"), t("dvr.tune.why.budgetAuto")]) {
      expect(text).toContain("移植版")
      expect(text).not.toMatch(/端口|連接埠/)
    }
  }
})
