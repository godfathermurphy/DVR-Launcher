import { inTauri } from "@/lib/api"

export interface HoldInfo {
  name: string
  made: number
  total: number
  left_secs: number | null
  keys: boolean
  ending: boolean
}

export type TimeLeft = { kind: "measuring" } | { kind: "underMinute" } | { kind: "minutes"; minutes: number }

export function timeLeft(secs: number | null | undefined): TimeLeft {
  if (secs === null || secs === undefined || !Number.isFinite(secs) || secs < 0) return { kind: "measuring" }
  if (secs < 60) return { kind: "underMinute" }
  return { kind: "minutes", minutes: Math.max(1, Math.round(secs / 60)) }
}

export function share(info: Pick<HoldInfo, "made" | "total">): number | null {
  if (!(info.total > 0)) return null
  return Math.min(1, Math.max(0, info.made / info.total))
}

export async function holdInfo(): Promise<HoldInfo | null> {
  if (!inTauri) return (await import("@/dev/mock-overlay")).mockHoldInfo()
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<HoldInfo | null>("start_hold_info")
}

export async function holdSkip(): Promise<void> {
  if (!inTauri) return (await import("@/dev/mock-overlay")).mockHoldSkip()
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("start_hold_do", { what: "skip" })
}

export async function holdButton(rect: { left: number; top: number; width: number; height: number }, scale: number): Promise<void> {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("start_hold_do", { what: "button", rect: [rect.left, rect.top, rect.width, rect.height], scale })
}
