import { t } from "@/i18n"
import type { Check, Level } from "./compat"
import type { Project, SystemInfo } from "./types"

export interface Needs {
  meshShaders?: boolean
  uploadHeaps?: boolean
}

const KNOWN_NEEDS: Record<string, Needs> = {
  "sandbar-developer/victory-sandbar": { meshShaders: true, uploadHeaps: true },
  "vix0e0e/victory-lite": { meshShaders: true },
  "readmet3xt-lab/foxhound": { meshShaders: true },
}

export const UPLOAD_HEAPS_BUILD = 26100

export function needsOf(p: Pick<Project, "repo">): Needs | null {
  return KNOWN_NEEDS[p.repo.toLowerCase()] ?? null
}

export type Missing = "mesh" | "driver" | "rebarCard" | "windows" | "rebar"

type Gpu = SystemInfo["gpus"][number]

export function nameRunsMeshShaders(gpu: Gpu | null): boolean | null {
  if (!gpu?.name) return null
  const name = gpu.name
  if (gpu.vendor === "NVIDIA") return /\bRTX\b/i.test(name) || /\bGTX\s*16/i.test(name)
  if (gpu.vendor === "AMD") {
    if (!/\bRX\s/i.test(name)) return false
    const model = name.split(/\s+/).find((w) => /^\d+$/.test(w))
    return model != null && Number(model) >= 6000
  }
  if (gpu.vendor === "Intel") return /\bArc\b/i.test(name)
  return null
}

const TURING = /\bRTX\s*20\d\d\b|\bGTX\s*16\d\d\b|\bTITAN RTX\b|\bQuadro RTX\b/i

function olderModel(model: string, than: string): boolean {
  const [a, b] = [model, than].map((m) => m.split(".").map(Number))
  if (a.some(Number.isNaN)) return false
  return a[0] < b[0] || (a[0] === b[0] && (a[1] ?? 0) < (b[1] ?? 0))
}

export function missing(needs: Needs, system: SystemInfo | null): { key: Missing; sure: boolean }[] {
  const g = system?.graphics ?? null
  const gpu = system?.gpus[0] ?? null
  const out: { key: Missing; sure: boolean }[] = []
  if (needs.meshShaders) {
    if (g?.mesh_shaders === false) out.push({ key: "mesh", sure: true })
    else if (g?.mesh_shaders == null && nameRunsMeshShaders(gpu) === false) out.push({ key: "mesh", sure: false })
    else if (g?.shader_model && olderModel(g.shader_model, "6.6")) out.push({ key: "driver", sure: true })
  }
  if (needs.uploadHeaps && g?.upload_heaps !== true) {
    const said = g?.upload_heaps === false
    if (gpu && TURING.test(gpu.name)) out.push({ key: "rebarCard", sure: said })
    else if (g?.windows_build != null && g.windows_build < UPLOAD_HEAPS_BUILD) out.push({ key: "windows", sure: true })
    else if (said) out.push({ key: "rebar", sure: true })
  }
  return out
}

export function featuresCheck(p: Project, system: SystemInfo | null): Check | null {
  const needs = needsOf(p)
  if (!needs) return null
  const label = t("hardware.label")
  const gone = missing(needs, system)
  if (gone.length > 0) {
    
    
    const level: Level = gone.some((m) => m.sure && (m.key === "mesh" || m.key === "driver")) ? "concern" : "close"
    return { label, level, value: t("hardware.value.missing"), note: t(`hardware.need.${gone[0].key}`) }
  }
  const g = system?.graphics
  const known = !!g && (!needs.meshShaders || g.mesh_shaders === true) && (!needs.uploadHeaps || g.upload_heaps === true)
  return known
    ? { label, level: "good", value: t("hardware.value.ready"), note: t("hardware.ready") }
    : { label, level: "unknown", value: null, note: t("hardware.unknown") }
}
