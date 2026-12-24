import { beforeEach, expect, it, vi } from "vitest"

const state = vi.hoisted(() => ({
  snap: null as null | { job: { running: boolean }; list: { items: unknown[] }; custom: unknown[] },
  open: vi.fn(),
  run: vi.fn(async () => ({ next: "saves" })),
}))

vi.mock("@/lib/store", () => ({
  useStore: Object.assign(() => null, { getState: () => ({ snap: state.snap, open: state.open }) }),
  run: state.run,
  allProjects: (snap: { custom: unknown[]; list: { items: unknown[] } }) => [...snap.custom, ...snap.list.items],
  useAlias: () => (p: unknown) => p,
  useJob: () => null,
}))
vi.mock("@/features/dialogs/trust-dialog", () => ({ requestInstall: vi.fn() }))
const perf = vi.hoisted(() => ({ view: null as null | { test: { phase: string; cancel: boolean } | null } }))
vi.mock("@/dvr/perf-store", () => ({
  loadPerf: async () => perf.view,
  testRunning: (view: typeof perf.view) => view?.test?.phase === "running" && !view.test.cancel,
}))
vi.mock("./update-button", () => ({ UpdateButton: () => null }))
vi.mock("sonner", () => ({ toast: Object.assign(vi.fn(), { success: vi.fn(), error: vi.fn() }) }))
vi.stubGlobal("localStorage", { getItem: () => null, setItem: () => {} })

const { startPlay, actionState } = await import("./primary-action")

const port = (cache_from: unknown[]) => ({ repo: "larpcity/larp", name: "LarpCity", cache_from })

beforeEach(() => {
  state.open.mockClear()
  state.run.mockClear()
  perf.view = null
})

it("offers Install on every listed port that is not installed", () => {
  const snap = { job: { running: false }, bulk: null, active_builds: 0, tools: { ready: true, missing: [] }, files: { ok: false } }
  const listed = { repo: "skuza-oss/vodka", kind: "git", installed: false, standalone: false, runnable: false, update: null, build_job: null }
  const state = (more: object) => actionState({ ...listed, ...more } as never, snap as never, () => "").kind
  expect(state({})).toBe("install")
  expect(state({ update: "v0.9.2" })).toBe("install")
  expect(state({ runnable: true, standalone: true })).toBe("install")
  expect(state({ kind: "local" })).toBe("nothing")
})

it("shows the frame test step before Play and plays once it was seen", async () => {
  state.snap = { job: { running: false }, list: { items: [port([])] }, custom: [] }
  perf.view = { test: { phase: "running", cancel: false } }
  expect(await startPlay("larpcity/larp")).toBe(true)
  expect(state.open).toHaveBeenCalledWith({ kind: "perf", repo: "larpcity/larp" })
  expect(state.run).not.toHaveBeenCalled()
  await startPlay("larpcity/larp", { cacheAsked: true, perfAsked: true })
  expect(state.run).toHaveBeenCalledWith({ type: "play", repo: "larpcity/larp" })
  state.run.mockClear()
  perf.view = { test: { phase: "found", cancel: false } }
  await startPlay("larpcity/larp")
  expect(state.run).toHaveBeenCalledTimes(1)
  perf.view = { test: { phase: "running", cancel: true } }
  await startPlay("larpcity/larp")
  expect(state.run).toHaveBeenCalledTimes(2)
})

it("asks about a found shader cache before the first play", async () => {
  state.snap = { job: { running: false }, list: { items: [port([{ path: "D:\\Larp\\cache" }])] }, custom: [] }
  expect(await startPlay("larpcity/larp")).toBe(true)
  expect(state.open).toHaveBeenCalledWith({ kind: "cache", repo: "larpcity/larp" })
  expect(state.run).not.toHaveBeenCalled()
})

it("plays on once the cache question was answered", async () => {
  state.snap = { job: { running: false }, list: { items: [port([{ path: "D:\\Larp\\cache" }])] }, custom: [] }
  await startPlay("larpcity/larp", { cacheAsked: true })
  expect(state.run).toHaveBeenCalledWith({ type: "play", repo: "larpcity/larp" })
  expect(state.open).toHaveBeenCalledWith({ kind: "saves", repo: "larpcity/larp" })
})

it("plays straight away without a found cache or while a job runs", async () => {
  state.snap = { job: { running: false }, list: { items: [port([])] }, custom: [] }
  await startPlay("larpcity/larp")
  expect(state.run).toHaveBeenCalledTimes(1)
  state.snap = { job: { running: true }, list: { items: [port([{ path: "D:\\Larp\\cache" }])] }, custom: [] }
  await startPlay("larpcity/larp")
  expect(state.run).toHaveBeenCalledTimes(2)
  expect(state.open).not.toHaveBeenCalledWith({ kind: "cache", repo: "larpcity/larp" })
})

it("asks which story to play when an online or co-op mod is on", async () => {
  state.snap = { job: { running: false }, list: { items: [port([])] }, custom: [] }
  const coop = [{ id: "sixm", name: "SixM" }, { id: "lib-github-com-tadikwa-twinport", name: "TwinPort" }]
  state.run.mockResolvedValueOnce({ next: "story", coop } as never)
  await startPlay("larpcity/larp")
  expect(state.open).toHaveBeenCalledWith({ kind: "story", repo: "larpcity/larp", coop })
  expect(state.open).not.toHaveBeenCalledWith({ kind: "saves", repo: "larpcity/larp" })
})
