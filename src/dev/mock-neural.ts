import type { NeuralFetch, NeuralOutcome, NeuralPackage, NeuralRan, NeuralRuntimeView, NeuralUnavailable, NeuralWhy } from "@/lib/types"

const params = new URLSearchParams(location.search)
const mode = params.get("neural")

const RTX50: NeuralPackage = "dlss-nr"
const SIZES: Record<NeuralPackage, number> = { "dlss-nr": 182_609_524, "dlss-nr-compat": 192_378_673 }

const state = {
  installed: new Set<string>(mode === "installed" ? ["skuza-oss/vodka"] : []),
  fetch: null as NeuralFetch | null,
  timer: undefined as ReturnType<typeof setInterval> | undefined,
}

function unavailable(): NeuralUnavailable | null {
  if (mode === "amd") return { reason: "no_nvidia", card: "AMD Radeon RX 7800 XT" }
  if (mode === "gtx") return { reason: "not_rtx", card: "NVIDIA GeForce GTX 1660 SUPER" }
  if (mode === "old") return { reason: "old_driver", card: "NVIDIA GeForce RTX 4070", found: "566.36" }
  if (mode === "linux") return { reason: "not_windows" }
  return null
}

const RAN: NeuralRan[] = ["worked", "failed", "started", "unseen", "no_upscaler", "off"]

function lastGame(): NeuralOutcome | null {
  const pick = params.get("nrlast")
  if (!pick) return null
  const base: NeuralOutcome = { ran: "failed", why: null, detail: null, memory: false, scale: null, version: "v0.8.1", at: 1_766_170_624 }
  if (pick === "memory") return { ...base, ran: "worked", scale: 100, memory: true }
  if (pick === "worked") return { ...base, ran: "worked", scale: 75 }
  if ((RAN as string[]).includes(pick)) return { ...base, ran: pick as NeuralRan }
  return { ...base, why: pick as NeuralWhy, detail: pick === "other" ? "Cannot own the NR session lock" : null }
}

function packageFor(): NeuralPackage {
  return mode === "rtx40" ? "dlss-nr-compat" : RTX50
}

export function mockNeuralFetch(): NeuralFetch | null {
  return state.fetch
}

export function mockNeuralView(repo: string, supported: boolean): NeuralRuntimeView {
  const why = unavailable()
  const pkg = why ? null : packageFor()
  const installed = state.installed.has(repo)
  const folder = pkg === "dlss-nr-compat" ? "D:\\Games\\VODKA\\dlss-nr-compat" : "C:\\Users\\player\\AppData\\Local\\DVR Launcher\\runtimes\\kits\\dlss"
  return {
    supported,
    version: "310.9.16",
    package: pkg,
    card: why && "card" in why ? why.card : pkg === "dlss-nr-compat" ? "NVIDIA GeForce RTX 4070" : "NVIDIA GeForce RTX 5050",
    driver: mode === "old" ? "566.36" : "612.03",
    min_driver: "610.88",
    unavailable: why,
    download: pkg ? SIZES[pkg] : 0,
    state: installed ? "installed" : mode === "changed" ? "changed" : "missing",
    folder: pkg ? folder : null,
    shared: pkg === RTX50,
    blocked: mode === "linked" ? { why: "linked", path: "D:\\Games\\VODKA" } : null,
    running: params.get("larp") === "running",
    present: installed && pkg ? [pkg] : [],
    last: lastGame(),
    last_stale: params.get("nrstale") === "1",
  }
}

export function mockNeuralGet(repo: string, changed: () => void) {
  if (state.fetch && (state.fetch.step === "connecting" || state.fetch.step === "downloading")) return
  const pkg = packageFor()
  const total = SIZES[pkg] + 98_304
  state.fetch = { repo, package: pkg, step: "connecting", got: 0, total, whole: mode === "whole", error: null }
  clearInterval(state.timer)
  state.timer = setInterval(() => {
    const fetch = state.fetch
    if (!fetch) return
    if (mode === "fail" && fetch.got > total / 3) {
      state.fetch = { ...fetch, step: "failed", error: { code: "hash", detail: "SHA-256 0f3a9c" } }
      clearInterval(state.timer)
    } else if (fetch.got >= fetch.total) {
      state.fetch = { ...fetch, step: "done" }
      state.installed.add(repo)
      clearInterval(state.timer)
    } else {
      state.fetch = { ...fetch, step: "downloading", got: Math.min(fetch.total, fetch.got + Math.round(fetch.total / 12)) }
    }
    changed()
  }, 400)
}

export function mockNeuralStop(changed: () => void) {
  if (!state.fetch) return
  clearInterval(state.timer)
  state.fetch = { ...state.fetch, step: "stopped" }
  changed()
}

export function mockNeuralRemove(repo: string) {
  state.installed.delete(repo)
}
