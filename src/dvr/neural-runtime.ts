import type { NeuralFailureCode, NeuralFetch, NeuralRuntimeView } from "@/lib/types"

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
