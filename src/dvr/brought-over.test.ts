import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { setLocale } from "@/i18n"
import type { BroughtOver } from "@/lib/types"

vi.mock("@/lib/store", () => ({ useStore: () => null, scheduleRefresh: () => {} }))
vi.mock("@/lib/api", () => ({ act: async () => null }))
vi.mock("sonner", () => ({ toast: { success: () => {}, dismiss: () => {} } }))
const { broughtOverText } = await import("./brought-over")

beforeEach(() => setLocale("en"))
afterEach(() => setLocale("en"))

const news: BroughtOver = { from: ["VILauncher"], settings: true, pictures: 1, builds: ["ReVIctory", "Darner"], saves: 3, ready: true }

it("says in plain words what came over from the earlier launcher", () => {
  expect(broughtOverText(news)).toEqual({
    title: "Brought over from VILauncher",
    lines: [
      "Your settings, favourites, launch options and folders.",
      "1 background picture.",
      "2 built ports, ready to play without building them again: ReVIctory and Darner.",
      "Saves from 3 ports. DVR offers them when you open a port that has none.",
    ],
  })
})

it("leaves out what did not come over", () => {
  const only = broughtOverText({ ...news, from: ["VILauncher", "Mandyhub"], settings: false, pictures: 0, builds: ["Darner"], saves: 0 })
  expect(only.title).toBe("Brought over from VILauncher and Mandyhub")
  expect(only.lines).toEqual(["1 built port, ready to play without building it again: Darner."])
})

const plain = (text: string) => text.replace(/[\u2066-\u2069]/g, "")

it("speaks the player's language", () => {
  setLocale("ar")
  const { title, lines } = broughtOverText({ ...news, builds: ["Darner"], saves: 1 })
  expect(plain(title)).toBe("نقلنا لك أغراضك من VILauncher")
  expect(lines.map(plain)).toEqual([
    "إعداداتك والمفضلة وخيارات التشغيل والمجلدات.",
    "صورة وحدة للخلفية.",
    "بورت جاهز تلعبه على طول بدون ما ينبني من جديد: Darner.",
    "حفظاتك من بورت واحد. DVR يعرضها عليك لما تفتح بورت ما فيه حفظ.",
  ])
  const more = broughtOverText({ ...news, pictures: 3, builds: ["ReVIctory", "Darner"], saves: 11 }).lines.map(plain)
  expect(more[1]).toBe("3 صور للخلفية.")
  expect(more[2]).toContain("بورتين جاهزين تلعبهم على طول")
  expect(more[3]).toContain("حفظاتك من 11 بورت.")
  setLocale("zh-CN")
  expect(broughtOverText(news).lines[2]).toContain("移植版")
})
