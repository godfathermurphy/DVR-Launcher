import { inTauri } from "@/lib/api"

export interface BarInfo {
  name: string
  build: string | null

  started_at: number
  stopping: boolean

  hotkey: boolean
  collapse: boolean
  steps: boolean
}

export type Played = { kind: "justStarted" } | { kind: "minutes"; minutes: number } | { kind: "hours"; hours: number; minutes: number }

export function playedFor(startedAt: number, now: number): Played {
  const minutes = Math.floor(Math.max(0, now - startedAt) / 60_000)
  if (minutes < 1) return { kind: "justStarted" }
  if (minutes < 60) return { kind: "minutes", minutes }
  return { kind: "hours", hours: Math.floor(minutes / 60), minutes: minutes % 60 }
}

export async function barInfo(): Promise<BarInfo | null> {
  if (!inTauri) return (await import("@/dev/mock-overlay")).mockBarInfo()
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<BarInfo | null>("ingame_bar_info")
}

export async function barDo(what: "launcher" | "stop"): Promise<void> {
  if (!inTauri) return (await import("@/dev/mock-overlay")).mockBarDo(what)
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("ingame_bar_do", { what })
}
