import { create } from "zustand"
import { act } from "@/lib/api"
import type { PerfView } from "@/lib/types"

export const usePerfStore = create<{ views: Record<string, PerfView> }>(() => ({ views: {} }))

export async function loadPerf(repo: string): Promise<PerfView | null> {
  try {
    const view = await act<PerfView>({ type: "perf_check", repo })
    usePerfStore.setState((s) => ({ views: { ...s.views, [repo]: view } }))
    return view
  } catch {
    return null
  }
}

export function testRunning(view: PerfView | null | undefined): boolean {
  return view?.test?.phase === "running" && !view.test.cancel
}
