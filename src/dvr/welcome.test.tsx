import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { t } from "@/i18n"

const state = vi.hoisted(() => ({
  snap: { notice_accepted: false, system: null, settings: { language: "en" } } as Record<string, unknown>,
}))
vi.mock("@/lib/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state), run: vi.fn(), allProjects: () => [] }))
vi.mock("./runtimes", () => ({ allParts: () => [], PartState: () => null, useRuntimes: () => ({ parts: [] }) }))

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} })
vi.stubGlobal("window", { location: { search: "" }, addEventListener: () => {}, removeEventListener: () => {}, matchMedia: () => ({ matches: false, addEventListener: () => {}, removeEventListener: () => {} }) })
const { Welcome } = await import("./welcome")

afterEach(() => {
  state.snap.notice_accepted = false
})

it("waits for the legal notice so the two never stack and block every click", () => {
  expect(renderToStaticMarkup(<Welcome />)).toBe("")
})

it("opens once the notice is accepted", () => {
  state.snap.notice_accepted = true
  expect(renderToStaticMarkup(<Welcome />)).toContain(t("dvr.welcome.hello.title"))
})
