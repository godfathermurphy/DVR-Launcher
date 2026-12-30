import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { LOCALES, setLocale, t } from "@/i18n"
import type { GoalId, GoalsView } from "@/lib/types"

vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} })
vi.mock("@/lib/store", () => ({ useStore: vi.fn(), run: vi.fn() }))

const { mockApplyGoal, mockGoals, mockUndoGoal } = await import("@/dev/mock-goals")
const { GoalCards, GoalCheckPanel, GoalLines, GoalResultPanel, resultMark } = await import("./goal-parts")
const { defaultPick, GOAL_IDS, ordered, signed } = await import("./goal-words")

vi.stubGlobal("document", { documentElement: { dir: "ltr", lang: "en" } })

const params = (text = "") => new URLSearchParams(text)
const markup = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#x27;")
const plan = (view: GoalsView, goal: GoalId) => view.goals!.find((p) => p.goal === goal)!
const nothing = () => {}

afterEach(() => {
  setLocale("en")
  mockUndoGoal("a/b")
})

it.each(LOCALES)("shows three goals, what each changes and a plain verdict, in %s", (locale) => {
  setLocale(locale)
  const view = mockGoals("a/b", params())
  const cards = renderToStaticMarkup(<GoalCards goal="balanced" plans={view.goals!} applied={null} onPick={nothing} />)
  expect(cards.match(/role="radio"/g)).toHaveLength(3)
  for (const goal of GOAL_IDS) {
    expect(cards).toContain(markup(t(`dvr.tune.goal.${goal}`)))
    const found = plan(view, goal)
    const html = renderToStaticMarkup(
      <>
        <GoalLines lines={found.lines} taken={defaultPick(found)} onTake={nothing} />
        <GoalCheckPanel check={found.check} busy={false} />
      </>,
    )
    expect(html).toContain(markup(t(`dvr.tune.check.word.${found.check.word}`)))
    expect(html).toContain(markup(t("dvr.tune.mine")))
    expect(html).not.toMatch(/undefined|NaN|\{\w+\}/)
  }
})

it.each(["yes", "even", "no", "changed", "first", "short", "waiting"] as const)("tells a %s result in every language", (kind) => {
  for (const locale of LOCALES) {
    setLocale(locale)
    const result = mockGoals("a/b", params(`goal=${kind}`)).result!
    const html = renderToStaticMarkup(<GoalResultPanel result={result} busy={false} onUndo={nothing} onTry={nothing} />)
    expect(html).toContain(markup(t(`dvr.tune.result.title.${kind}`)))
    expect(html).not.toMatch(/undefined|NaN|\{\w+\}/)
    expect(html.includes(markup(t("dvr.tune.result.undo")))).toBe(result.next.includes("undo"))
    expect(html.includes(markup(t("dvr.tune.result.tryBalanced")))).toBe(result.next.includes("balanced"))
  }
})

it("leaves the player's own picks unticked and last", () => {
  const found = plan(mockGoals("a/b", params()), "performance")
  expect(defaultPick(found)).not.toContain("texture_detail")
  expect(ordered(found.lines).at(-1)?.key).toBe("texture_detail")
  const html = renderToStaticMarkup(<GoalLines lines={ordered(found.lines).slice(-1)} taken={defaultPick(found)} onTake={nothing} />)
  expect(html).toContain('aria-checked="false"')
  expect(html).toContain(markup(t("dvr.tune.takeMine")))
})

it("never invents a frame count without a session", () => {
  const { check } = plan(mockGoals("a/b", params("goals=new")), "performance")
  const html = renderToStaticMarkup(<GoalCheckPanel check={check} busy={false} />)
  expect(html).toContain(markup(t("dvr.tune.check.frames.none")))
  expect(check.frames.from).toBeNull()
})

it("no goal turns frame generation off", () => {
  for (const { lines } of mockGoals("a/b", params()).goals!) expect(lines.some((l) => l.key.startsWith("frame_gen") && l.to === "off")).toBe(false)
})

it("a fresh apply waits for a session, and a new verdict is told once more", () => {
  const view = mockApplyGoal("a/b", params(), "performance")
  expect(view.applied).toBe("performance")
  expect(view.result?.kind).toBe("waiting")
  expect(plan(view, "performance").lines).toHaveLength(0)
  const no = mockGoals("a/b", params("goal=no")).result!
  expect(resultMark(no)).not.toBe(resultMark({ ...no, kind: "yes" }))
  expect(signed(27)).toContain("+27%")
  expect(signed(-1.7)).toContain("-2%")
})
