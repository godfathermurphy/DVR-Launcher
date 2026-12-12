import { t } from "@/i18n"
import type { Graphics, MemorySaver, OutputResolution, Project, StageKind, SystemInfo } from "./types"

export const MODES = [
  { id: "fast", seriesS: true, scale: 0.5, output: "Default", memory: "Light" },
  { id: "balanced", seriesS: true, scale: 0.75, output: "Default", memory: "Normal" },
  { id: "best", seriesS: false, scale: 1, output: "Screen", memory: "Normal" },
] as const satisfies readonly { id: string; seriesS: boolean; scale: number; output: OutputResolution; memory: MemorySaver }[]

export type ModeId = (typeof MODES)[number]["id"]

export const modeLabel = (id: ModeId) => t(`format.mode.${id}.label`)

export const modeDetail = (id: ModeId) => t(`format.mode.${id}.detail`)

export function graphicsMode(g: Graphics): ModeId | null {
  const m = MODES.find(
    (m) =>
      g.series_s === m.seriesS &&
      (!m.seriesS || Math.abs(g.render_scale - m.scale) < 0.01) &&
      
      (m.seriesS || g.output === m.output) &&
      g.memory === m.memory,
  )
  return m?.id ?? null
}

export function withMode(g: Graphics, id: ModeId): Graphics {
  const m = MODES.find((m) => m.id === id)!
  return { ...g, series_s: m.seriesS, render_scale: m.scale, output: m.output, memory: m.memory }
}

export function recommendedMode(system: SystemInfo | null): ModeId {
  const vram = Math.max(0, ...(system?.gpus ?? []).map((g) => g.vram_gb ?? 0))
  const ram = system?.ram_gb ?? 0
  const small = (vram > 0 && vram <= 8) || (ram > 0 && ram <= 16)
  return small ? "fast" : "balanced"
}

export const OUTPUTS: readonly OutputResolution[] = ["Default", "Screen", "P720", "P936", "P1080", "P1440", "P2160"]

export function outputLabel(id: OutputResolution): string {
  if (id === "Default") return t("format.output.default")
  if (id === "Screen") return t("format.output.screen")
  return id === "P2160" ? "2160p (4K)" : `${id.slice(1)}p`
}

export const MEMORY_SAVERS: readonly MemorySaver[] = ["Normal", "Light", "VeryLight"]

export const memoryLabel = (id: MemorySaver) => t(`format.memory.${id}`)

export const gpuText = (gpu: string[]) => gpu.join(" · ")

export function fps(p: Project) {
  return p.fps != null && p.fps >= 0.5 ? Math.round(p.fps) : null
}

export function shortCommit(c: string | null | undefined) {
  return c ? c.slice(0, 7) : null
}

export function shortStage(kind: StageKind, stage: string) {
  switch (kind) {
    case "downloading":
    case "building":
    case "warming":
    case "installing_tools":
    case "uninstalling":
    case "moving":
    case "importing":
    case "checking":
    case "queued":
    case "playing":
    case "update_failed":
    case "failed":
      return t(`format.stage.${kind}`)
    default:
      return stage
  }
}

export function hideHome(path: string): string {
  return path.replace(/^\/(?:Users|home)\/[^/]+/, "/user/...").replace(/^([A-Za-z]:\\Users\\)[^\\]+/i, "$1...")
}
