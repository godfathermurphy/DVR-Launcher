import { describe, expect, it } from "vitest"
import type { NeuralFetch, NeuralOutcome, NeuralRuntimeView } from "@/lib/types"
import { blockedFailure, lastShow, megabytes, neuralNeeds, neuralShow, scalePicked } from "./neural-runtime"

const view = (change: Partial<NeuralRuntimeView> = {}): NeuralRuntimeView => ({
  supported: true,
  version: "310.9.16",
  package: "dlss-nr",
  card: "NVIDIA GeForce RTX 5070",
  driver: "612.03",
  min_driver: "610.88",
  unavailable: null,
  download: 182_609_524,
  state: "missing",
  folder: "D:\\Games\\Vodka\\dlss",
  shared: false,
  blocked: null,
  running: false,
  present: [],
  last: null,
  last_stale: false,
  ...change,
})

const outcome = (change: Partial<NeuralOutcome> = {}): NeuralOutcome => ({
  ran: "failed",
  why: "driver_offer",
  detail: "NGX did not offer DLSS 5. Check driver and runtime",
  memory: false,
  scale: null,
  version: "v0.8.1",
  at: 1_766_170_624,
  ...change,
})

const fetch = (change: Partial<NeuralFetch> = {}): NeuralFetch => ({
  repo: "skuza-oss/vodka",
  package: "dlss-nr",
  step: "downloading",
  got: 50_000_000,
  total: 182_700_000,
  whole: false,
  error: null,
  ...change,
})

const repo = "skuza-oss/vodka"

describe("DLSS 5 files", () => {
  it("stays hidden for ports whose program has no DLSS 5 setting", () => {
    expect(neuralShow(null, null, repo).kind).toBe("hidden")
    expect(neuralShow(view({ supported: false }), fetch(), repo).kind).toBe("hidden")
  })

  it("offers the download with its size while the file is missing", () => {
    const shown = neuralShow(view(), null, repo)
    expect(shown).toMatchObject({ kind: "get", size: 183, again: false, elsewhere: false, stopped: false, failed: null })
    expect(neuralShow(view({ package: "dlss-nr-compat", download: 192_378_673 }), null, repo)).toMatchObject({ kind: "get", size: 192 })
    expect(neuralShow(view({ state: "changed" }), null, repo)).toMatchObject({ kind: "get", again: true })
  })

  it("shows the download of this port and only this port", () => {
    expect(neuralShow(view(), fetch(), repo)).toEqual({ kind: "getting", got: 50_000_000, total: 182_700_000, whole: false, connecting: false })
    expect(neuralShow(view(), fetch({ step: "connecting", got: 0 }), repo)).toMatchObject({ kind: "getting", connecting: true })
    expect(neuralShow(view(), fetch({ whole: true, total: 745_405_590 }), repo)).toMatchObject({ kind: "getting", whole: true })
    expect(neuralShow(view(), fetch({ repo: "larpcity/larp" }), repo)).toMatchObject({ kind: "get", elsewhere: true })
    expect(neuralShow(view(), fetch({ repo: "larpcity/larp", step: "done" }), repo)).toMatchObject({ kind: "get", elsewhere: false })
  })

  it("says why a download ended without a file", () => {
    const error = { code: "hash" as const, detail: "SHA-256 00" }
    expect(neuralShow(view(), fetch({ step: "failed", error }), repo)).toMatchObject({ kind: "get", failed: error })
    expect(neuralShow(view(), fetch({ step: "stopped" }), repo)).toMatchObject({ kind: "get", stopped: true, failed: null })
    expect(neuralShow(view({ state: "installed" }), fetch({ step: "done" }), repo).kind).toBe("installed")
  })

  it("names the reason when this PC or folder cannot take DLSS 5, and still lets old files go", () => {
    const amd = view({ package: null, download: 0, unavailable: { reason: "no_nvidia", card: "AMD Radeon RX 7800 XT" } })
    expect(neuralShow(amd, null, repo)).toMatchObject({ kind: "unavailable", removable: false })
    expect(neuralShow({ ...amd, present: ["dlss-nr-compat"] }, null, repo)).toMatchObject({ kind: "unavailable", removable: true })
    const old = view({ unavailable: { reason: "old_driver", card: "NVIDIA GeForce RTX 4070", found: "566.36" } })
    expect(neuralShow(old, null, repo).kind).toBe("unavailable")
    const linked = view({ blocked: { why: "linked", path: "D:\\Ports" } })
    expect(neuralShow(linked, null, repo)).toMatchObject({ kind: "blocked", removable: false })
  })

  it("rounds sizes to whole megabytes and maps folder failures to their reasons", () => {
    expect(megabytes(0)).toBe(0)
    expect(megabytes(1)).toBe(1)
    expect(megabytes(182_609_524)).toBe(183)
    expect(megabytes(745_405_590)).toBe(745)
    expect(blockedFailure("linked")).toBe("linked")
    expect(blockedFailure("same_folder")).toBe("same_folder")
    expect(blockedFailure("network")).toBeNull()
  })

  it("reads the resolution the game was given, with default as the full picture", () => {
    expect(scalePicked("default")).toBe("100%")
    expect(scalePicked("")).toBe("100%")
    expect(scalePicked("75%")).toBe("75%")
    expect(scalePicked("0.5")).toBe("50%")
    expect(scalePicked("25")).toBe("25%")
    expect(scalePicked("0.3")).toBe("25%")
    expect(scalePicked("abc")).toBeNull()
    expect(scalePicked(undefined)).toBeNull()
  })

  it("checks each need against this PC", () => {
    expect(neuralNeeds(view(), "dlss")).toEqual({ card: "ok", driver: "ok", upscaler: "ok" })
    expect(neuralNeeds(view(), "off").upscaler).toBe("bad")
    expect(neuralNeeds(view(), null).upscaler).toBe("unknown")
    expect(neuralNeeds(view({ unavailable: { reason: "old_driver", card: "NVIDIA GeForce RTX 4070", found: "566.36" } }), "fsr")).toMatchObject({ card: "ok", driver: "bad" })
    expect(neuralNeeds(view({ card: "AMD Radeon RX 7800 XT", driver: null, unavailable: { reason: "no_nvidia", card: "AMD Radeon RX 7800 XT" } }), "fsr")).toMatchObject({ card: "bad", driver: "unknown" })
    expect(neuralNeeds(view({ driver: null, unavailable: { reason: "no_driver", card: "NVIDIA GeForce RTX 3080" } }), "dlss").driver).toBe("unknown")
  })

  it("shows the last game, with RTX 50 named when the driver did not offer it", () => {
    expect(lastShow(view(), { on: true, upscaler: "dlss" })).toEqual({ kind: "none" })
    const rtx50 = lastShow(view({ last: outcome() }), { on: true, upscaler: "dlss" })
    expect(rtx50).toMatchObject({ kind: "last", rtx50: true, stale: false, changed: false })
    expect(lastShow(view({ package: "dlss-nr-compat", last: outcome() }), { on: true, upscaler: "dlss" })).toMatchObject({ rtx50: false })
    expect(lastShow(view({ last: outcome({ ran: "worked", why: null, scale: 75 }), last_stale: true }), { on: true, upscaler: "dlss" })).toMatchObject({ stale: true, changed: false })
  })

  it("says the cause changed since when the file, the upscaler or the switch is now right", () => {
    const now = { on: true, upscaler: "dlss" }
    expect(lastShow(view({ state: "installed", last: outcome({ why: "missing" }) }), now)).toMatchObject({ changed: true })
    expect(lastShow(view({ state: "missing", last: outcome({ why: "missing" }) }), now)).toMatchObject({ changed: false })
    expect(lastShow(view({ last: outcome({ ran: "no_upscaler", why: null }) }), now)).toMatchObject({ changed: true })
    expect(lastShow(view({ last: outcome({ ran: "no_upscaler", why: null }) }), { on: true, upscaler: "off" })).toMatchObject({ changed: false })
    expect(lastShow(view({ last: outcome({ ran: "off", why: null }) }), now)).toMatchObject({ changed: true })
    expect(lastShow(view({ last: outcome({ ran: "off", why: null }) }), { on: false, upscaler: "dlss" })).toMatchObject({ changed: false })
  })
})
