import type { NeuralFailureCode, NeuralFetch, NeuralOutcome, NeuralRuntimeView } from "@/lib/types"

export type NeuralShow =
  | { kind: "hidden" }
  | { kind: "unavailable"; view: NeuralRuntimeView; removable: boolean }
  | { kind: "blocked"; view: NeuralRuntimeView; removable: boolean }
  | { kind: "getting"; got: number; total: number; whole: boolean; connecting: boolean }
  | { kind: "installed"; view: NeuralRuntimeView }
  | { kind: "get"; view: NeuralRuntimeView; size: number; again: boolean; elsewhere: boolean; stopped: boolean; failed: { code: NeuralFailureCode; detail: string | null } | null }

export const megabytes = (bytes: number): number => (bytes > 0 ? Math.max(1, Math.round(bytes / 1_000_000)) : 0)

const active = (fetch: NeuralFetch) => fetch.step === "connecting" || fetch.step === "downloading"

export function neuralShow(view: NeuralRuntimeView | null, fetch: NeuralFetch | null | undefined, repo: string): NeuralShow {
  if (!view || !view.supported) return { kind: "hidden" }
  const mine = fetch && fetch.repo === repo ? fetch : null
  if (mine && active(mine)) return { kind: "getting", got: mine.got, total: mine.total, whole: mine.whole, connecting: mine.step === "connecting" }
  const removable = view.present.length > 0
  if (view.unavailable) return { kind: "unavailable", view, removable }
  if (view.blocked) return { kind: "blocked", view, removable }
  if (view.state === "installed") return { kind: "installed", view }
  return {
    kind: "get",
    view,
    size: megabytes(view.download),
    again: view.state === "changed",
    elsewhere: !!fetch && fetch.repo !== repo && active(fetch),
    stopped: mine?.step === "stopped",
    failed: mine?.step === "failed" ? mine.error : null,
  }
}

export function blockedFailure(code: NeuralFailureCode): "linked" | "not_local" | "same_folder" | null {
  return code === "linked" || code === "not_local" || code === "same_folder" ? code : null
}

export const SCALE_CHOICES = ["100%", "75%", "50%", "25%"] as const
export type ScaleChoice = (typeof SCALE_CHOICES)[number]

export function scalePicked(value: string | null | undefined): ScaleChoice | null {
  if (value == null) return null
  const text = value.trim().toLowerCase()
  if (text === "" || text === "default") return "100%"
  const named = SCALE_CHOICES.find((choice) => choice === text)
  if (named) return named
  const number = Number(text.replace(/%$/, ""))
  const share = text.endsWith("%") || number > 1 ? number / 100 : number
  if (!Number.isFinite(share) || share <= 0) return null
  const sizes = [1, 0.75, 0.5, 0.25]
  let best = 0
  sizes.forEach((size, i) => {
    if (Math.abs(size - share) < Math.abs(sizes[best] - share)) best = i
  })
  return SCALE_CHOICES[best]
}

export type NeedState = "ok" | "bad" | "unknown"

const CARD_BLOCKERS = new Set(["not_windows", "wine", "no_nvidia", "not_rtx"])

export function neuralNeeds(view: NeuralRuntimeView, upscaler: string | null): { card: NeedState; driver: NeedState; upscaler: NeedState } {
  const why = view.unavailable?.reason ?? null
  const card: NeedState = why && CARD_BLOCKERS.has(why) ? "bad" : view.card ? "ok" : "unknown"
  const driver: NeedState = why === "old_driver" ? "bad" : card !== "ok" || why === "no_driver" || !view.driver ? "unknown" : "ok"
  const up: NeedState = upscaler == null ? "unknown" : upscaler.trim().toLowerCase() === "off" ? "bad" : "ok"
  return { card, driver, upscaler: up }
}

export type LastShow = { kind: "none" } | { kind: "last"; outcome: NeuralOutcome; stale: boolean; changed: boolean; rtx50: boolean }

export function lastShow(view: NeuralRuntimeView, now: { on: boolean; upscaler: string | null }): LastShow {
  const outcome = view.last
  if (!outcome) return { kind: "none" }
  const upscalerOn = now.upscaler != null && now.upscaler.trim().toLowerCase() !== "off"
  const fileBack = outcome.ran === "failed" && (outcome.why === "missing" || outcome.why === "bad_file") && view.state === "installed"
  const changed = fileBack || (outcome.ran === "no_upscaler" && upscalerOn) || (outcome.ran === "off" && now.on)
  return { kind: "last", outcome, stale: view.last_stale, changed, rtx50: view.package === "dlss-nr" }
}
