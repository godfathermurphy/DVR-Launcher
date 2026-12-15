import type { BarInfo } from "@/features/overlay/bar"
import type { HoldInfo } from "@/features/overlay/hold"

const params = new URLSearchParams(typeof location === "undefined" ? "" : location.search)
const startedAt = Date.now() - 47 * 60_000
let stopping = false

export function mockBarInfo(): BarInfo | null {
  const collapse = params.get("collapse") === "1"
  return { name: "AvatarManz", build: "4f9c2e1", started_at: startedAt, stopping, hotkey: params.get("hotkey") !== "0", collapse, steps: collapse && params.get("steps") !== "0" }
}

export function mockBarDo(what: "launcher" | "stop"): void {
  if (what === "stop") stopping = true
}

const holdStarted = Date.now()
let holdSkipped = false

export function mockHoldInfo(): HoldInfo | null {
  if (holdSkipped) return null
  const total = 93849
  const seconds = (Date.now() - holdStarted) / 1000
  const made = Math.min(total, Math.round(4200 + seconds * 560))
  const left = (total - made) / 560
  return { name: "Vodka", made, total, left_secs: seconds < 12 ? null : Math.ceil(left), keys: params.get("keys") !== "0", ending: made >= total }
}

export function mockHoldSkip(): void {
  holdSkipped = true
}
