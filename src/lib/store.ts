import { toast } from "sonner"
import { create } from "zustand"
import { useShallow } from "zustand/react/shallow"
import { setLocale, useT } from "@/i18n"
import { act as send, getBackend } from "./api"
import type { Action, BulkKind, CoopMod, PlayChoice, Project, Snapshot } from "./types"

export type View = "library" | "mods" | "settings"
export type ProjectTab = "overview" | "graphics" | "controls" | "launch" | "notes" | "activity" | "changes" | "benchmark"

export type Dialog =
  | { kind: "import"; folder?: string }
  | { kind: "uninstall"; repo: string }
  | { kind: "update"; repo: string }
  | { kind: "bulk"; action: BulkKind; repos: string[] }
  | { kind: "setup"; repo: string }
  | { kind: "trust"; repo: string }
  | { kind: "place"; repo: string; moving: boolean }
  | { kind: "nv_cache"; repo: string | null }
  | { kind: "saves"; repo: string }
  | { kind: "story"; repo: string; coop: CoopMod[] }
  | { kind: "presets"; repo: string; choice: PlayChoice }
  | { kind: "vicemods_signin"; repo: string }
  | { kind: "cache"; repo: string }
  | { kind: "perf"; repo: string }
  | { kind: "notice" }
  | null

const COLLAPSED = "vilauncher.sidebar-collapsed"

export type LogLengths = Record<string, number>

interface State {
  snap: Snapshot | null
  logs: LogLengths
  view: View
  collapsed: boolean
  search: string
  tab: ProjectTab
  screenshot: boolean
  dialog: Dialog

  picked: string[]
  togglePick(repo: string): void
  clearPicks(): void
  setView(view: View): void
  setCollapsed(collapsed: boolean): void
  setSearch(search: string): void
  setTab(tab: ProjectTab): void
  setScreenshot(on: boolean): void
  open(dialog: Dialog): void
  refresh(): Promise<void>
}

export const useStore = create<State>((set, get) => ({
  snap: null,
  logs: {},
  view: "library",
  collapsed: localStorage.getItem(COLLAPSED) === "1",
  search: "",
  tab: "overview",
  screenshot: false,
  dialog: null,
  picked: [],
  togglePick: (repo) => set(({ picked }) => ({ picked: picked.includes(repo) ? picked.filter((r) => r !== repo) : [...picked, repo] })),
  clearPicks: () => set({ picked: [] }),
  setView: (view) => set({ view }),
  setCollapsed: (collapsed) => {
    localStorage.setItem(COLLAPSED, collapsed ? "1" : "0")
    set({ collapsed })
  },
  setSearch: (search) => set({ search }),
  setTab: (tab) => set({ tab }),
  setScreenshot: (screenshot) => set({ screenshot }),
  open: (dialog) => set({ dialog }),
  refresh: async () => {
    const fresh = await (await getBackend()).snapshot()

    setLocale(fresh.locale)

    const logs = keepUnchanged(get().logs, takeLogLengths(fresh))
    const snap = keepUnchanged(get().snap, fresh)
    if (snap !== get().snap || logs !== get().logs) set({ snap, logs })

    const picked = get().picked.filter((repo) => allProjects(fresh).some((p) => p.repo === repo))
    if (picked.length !== get().picked.length) set({ picked })
  },
}))

function takeLogLengths(snap: Snapshot): LogLengths {
  const logs: LogLengths = { "": snap.job.log_lines }
  snap.job.log_lines = 0
  for (const p of allProjects(snap)) {
    if (!p.build_job) continue
    logs[p.repo] = p.build_job.log_lines
    p.build_job.log_lines = 0
  }
  return logs
}

export function keepUnchanged<T>(prev: T, next: T): T {
  if (Object.is(prev, next)) return prev
  if (typeof prev !== "object" || typeof next !== "object" || prev === null || next === null) return next
  if (Array.isArray(prev) !== Array.isArray(next)) return next
  if (Array.isArray(prev)) {
    const a = next as unknown[]
    let same = a.length === prev.length
    const out = a.map((item, i) => {
      const kept = i < prev.length ? keepUnchanged(prev[i], item) : item
      if (kept !== prev[i]) same = false
      return kept
    })
    return (same ? prev : out) as T
  }
  const p = prev as Record<string, unknown>
  const n = next as Record<string, unknown>
  const keys = Object.keys(n)
  let same = keys.length === Object.keys(p).length
  const out: Record<string, unknown> = {}
  for (const k of keys) {
    out[k] = k in p ? keepUnchanged(p[k], n[k]) : n[k]
    if (out[k] !== p[k]) same = false
  }
  return (same ? prev : out) as T
}

let queued = false
let inFlight = false
let again = false
let lastStart = 0

const MIN_GAP_MS = 200

export function scheduleRefresh() {
  if (inFlight) {
    again = true
    return
  }
  if (queued) return
  queued = true
  const snap = useStore.getState().snap
  const gameOn = !!snap?.job.running && snap.job.stage_kind === "playing"
  const gap = gameOn ? (document.visibilityState === "visible" && document.hasFocus() ? 500 : 2000) : MIN_GAP_MS
  const wait = Math.max(0, lastStart + gap - performance.now())
  const start = () => requestAnimationFrame(() => {
    queued = false
    inFlight = true
    lastStart = performance.now()
    void useStore
      .getState()
      .refresh()
      .catch(() => {})
      .finally(() => {
        inFlight = false
        if (again) {
          again = false
          scheduleRefresh()
        }
      })
  })
  if (wait > 0) setTimeout(start, wait)
  else start()
}

export async function run<T = unknown>(action: Action, success?: string): Promise<T | undefined> {
  try {
    const value = await send<T>(action)
    if (success) toast.success(success)
    scheduleRefresh()
    return value
  } catch (error) {
    toast.error(String(error))
    scheduleRefresh()
    return undefined
  }
}

export type JobState = Omit<Snapshot["job"], "log_lines">

export function useJob(): JobState | null {
  return useStore(
    useShallow((s) => {
      if (!s.snap) return null
      const { log_lines: _, ...job } = s.snap.job
      return job
    }),
  )
}

export function allProjects(snap: Snapshot): Project[] {
  return [...snap.custom, ...snap.list.items]
}

export function useSelected(): Project | null {
  return useStore((s) => {
    if (!s.snap) return null
    const all = allProjects(s.snap)
    return all.find((p) => p.repo === s.snap!.selected) ?? null
  })
}

export function useAlias() {
  const t = useT()

  const order = useStore((s) => (s.screenshot && s.snap ? allProjects(s.snap).map((p) => p.repo).join("\n") : null))
  return (p: Project) => {
    if (order === null) return { name: p.name, repo: p.repo, owner: p.owner }
    const index = order.split("\n").indexOf(p.repo) + 1
    const n = String(index).padStart(2, "0")
    return { name: t("common.exampleProject", { n }), repo: `example/project-${n}`, owner: null }
  }
}
