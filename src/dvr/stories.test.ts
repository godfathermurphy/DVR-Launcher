import { expect, it, vi } from "vitest"
import { LOCALES, setLocale, t } from "@/i18n"

vi.mock("@/lib/store", () => ({
  useStore: vi.fn(),
  run: vi.fn(),
  allProjects: vi.fn(() => []),
  useAlias: vi.fn(),
  useJob: vi.fn(),
  useSelected: vi.fn(),
}))

const { freeName, newestSlot, pickFirst } = await import("./stories")

const story = (name: string, slots: { display: string; modified: number | null }[] = []) => ({ name, slots: slots.map((s) => ({ ...s, name: s.display, bytes: 1, healthy: true })) })

it("gives a new story a name no other story has, whatever the case", () => {
  expect(freeName("Co-op story", [])).toBe("Co-op story")
  expect(freeName("Co-op story", [story("co-op STORY")])).toBe("Co-op story 2")
  expect(freeName("Co-op story", [story("Co-op story"), story("Co-op story 2")])).toBe("Co-op story 3")
})

it("shows the newest save of a story and picks the last played story first", () => {
  expect(newestSlot(story("A"))).toBeNull()
  expect(newestSlot(story("A", [{ display: "Chapter 1", modified: 10 }, { display: "Chapter 3", modified: 30 }, { display: "Autosave", modified: null }]))).toBe("Chapter 3")
  expect(pickFirst({ stories: [] })).toBe("new")
  expect(pickFirst({ stories: [{ id: "200" } as never, { id: "100" } as never] })).toBe("200")
})

it.each(LOCALES)("tells the truth about co-op and where to pick Jason or Lucia in %s", (locale) => {
  setLocale(locale)
  expect(t("dvr.stories.honest").length).toBeGreaterThan(20)
  expect(t("dvr.stories.launchers")).toContain("Play")
  expect(t("dvr.stories.pick.jasonLucia")).toContain("F11")
  expect(t("dvr.stories.pick.lead", { mods: "Vice Link" })).toContain("Vice Link")
  expect(t("dvr.modsHub.desc.coop4")).toContain("0.7.3")
  expect(t("dvr.modsHub.desc.coop4")).toContain("1.1.0")
  expect(t("dvr.modsHub.together.coop4.s1")).toContain("0.7.3")
  setLocale("en")
})
