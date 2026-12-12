import { formatNumber, useT } from "@/i18n"
import { assess, gpuFocus, hardwareFitScore, withSpec } from "@/lib/compat"
import { fpsEvidence } from "@/lib/fps-evidence"
import { gpuText } from "@/lib/format"
import { useStore } from "@/lib/store"
import type { Project } from "@/lib/types"

export function usePcFit(project: Project): { value: string; label: string; tip: string[] } | null {
  const t = useT()
  const system = useStore((s) => s.snap?.system ?? null)
  const settings = useStore((s) => s.snap?.settings)
  const fit = assess(project, withSpec(system, settings))
  const score = hardwareFitScore(fit)
  if (score == null) return null
  const match = fit.gpu.level === "concern" ? "mismatch" : fit.level === "close" || fit.level === "concern" ? "limits" : fit.gpu.level === "good" ? "match" : null
  const focus = gpuFocus(project)
  return {
    value: formatNumber(score),
    label: match ? `${t("library.badges.fit")} · ${t(`library.badges.${match}`)}` : t("library.badges.fit"),
    tip: [
      fit.warning ?? (match ? fit.headline : fit.gpu.note),
      focus.length ? `${t("library.badges.focus")}: ${gpuText(focus)}` : null,
      t("library.badges.scoreGuide"),
    ].filter((l): l is string => !!l),
  }
}

export function useFpsConfidence(project: Project): string {
  const t = useT()
  const evidence = fpsEvidence(project)
  return `${t("library.badges.confidence")} ${evidence.score}/3: ${t(evidence.note)}`
}
