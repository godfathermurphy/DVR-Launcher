import { renderToStaticMarkup } from "react-dom/server"
import { beforeEach, expect, it, vi } from "vitest"
import { LOCALES, setLocale, t } from "@/i18n"
import { actionState } from "@/features/library/primary-action"
import { progressText } from "@/components/shell/job-progress"
import type { Project, Snapshot } from "@/lib/types"
import { BusyButton, ClosingButton, PlayingButton } from "./play-button"

const now = { snap: { job: { since: null as number | null } } }

vi.mock("@/lib/store", () => ({
  run: vi.fn(),
  allProjects: () => [],
  useStore: (pick: (s: typeof now) => unknown) => pick(now),
}))

beforeEach(async () => {
  now.snap.job.since = null
  await setLocale("en")
})

const p = { repo: "a/b", installed: true, runnable: true, kind: "release" } as unknown as Project
const playing = (extra: object) => ({ job: { running: true, repo: "a/b", stage: "Playing", stage_kind: "playing", stoppable: true, progress: null, ...extra } }) as unknown as Snapshot

it("shows the game as closing from the moment Stop is asked until it has closed", () => {
  const name = () => "A"
  expect(actionState(p, playing({}), name).kind).toBe("stop")
  expect(actionState(p, playing({ stopped: true }), name).kind).toBe("closing")
  expect(actionState(p, playing({ stopped: true, stoppable: false, stage: "Keeping a copy of your progress", stage_kind: "other" }), name)).toMatchObject({ kind: "busy", label: "Keeping a copy of your progress" })
})

it("counts the playing time from the real start of the game", () => {
  now.snap.job.since = Math.floor(Date.now() / 1000) - 3725
  expect(renderToStaticMarkup(<PlayingButton compact />)).toMatch(/1:02:0[4-7]/)
})

it("fills the button to the share that is done and says the rest in words", () => {
  const known = renderToStaticMarkup(<BusyButton progress={{ phase: "translating", done: 500, total: 2000, failed: 0 }} kind="warming" stage="Warming" left={3} compact />)
  expect(known).toContain("width:25%")
  expect(known).toContain("500 of 2,000 · 3 min left")
  expect(known).toContain('aria-valuenow="25"')
  const unknown = renderToStaticMarkup(<BusyButton progress={null} kind="checking" stage="Checking" left={null} compact />)
  expect(unknown).toContain("animate-spin")
  expect(unknown).not.toContain("aria-valuenow")
})

it("splits a download into its name, amount and share", () => {
  expect(progressText({ phase: "downloading", done: 1048576 * 50, total: 1048576 * 200, failed: 0, name: "VODKA", rate: 1048576 * 5 })).toEqual({ title: "Downloading VODKA", detail: "50 MB of 200 MB · 5 MB/s", share: 0.25 })
})

it("has its words in every language", async () => {
  for (const locale of LOCALES) {
    await setLocale(locale)
    expect(renderToStaticMarkup(<ClosingButton compact={false} />)).toContain(t("dvr.ready.closing"))
    expect(renderToStaticMarkup(<PlayingButton compact />)).toContain(t("dvr.ready.stopShort"))
  }
})
