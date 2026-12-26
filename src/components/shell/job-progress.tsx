import { motion, useReducedMotion } from "motion/react"
import { formatNumber, t } from "@/i18n"
import type { JobProgress, ProgressPhase } from "@/lib/types"
import { cn } from "@/lib/utils"

const AS_SHARE: readonly ProgressPhase[] = ["receiving", "resolving", "checking_out", "copying"]

export function progressShare(p: JobProgress | null | undefined): number | null {
  if (!p?.total) return null
  return Math.min(1, Math.max(0, p.done / p.total))
}

export function sizeText(bytes: number): string {
  const mb = bytes / 1048576
  if (mb >= 1024) return t("progress.gb", { n: formatNumber(mb / 1024, { maximumFractionDigits: 2 }) })
  return t("progress.mb", { n: formatNumber(mb, { maximumFractionDigits: mb >= 100 ? 0 : 1 }) })
}

export function clockText(secs: number): string {
  const s = Math.max(0, Math.round(secs))
  const two = (n: number) => String(n).padStart(2, "0")
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  return h > 0 ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`
}

export function transferParts(done: number, total: number | null | undefined, speed?: number | null, left?: number | null): string[] {
  const parts = [total ? t("progress.amount", { done: sizeText(done), total: sizeText(total) }) : sizeText(done)]
  if (total) parts.push(formatNumber(Math.floor(Math.min(1, done / total) * 100) / 100, { style: "percent" }))
  if (speed) parts.push(t("progress.speed", { speed: sizeText(speed) }))
  if (typeof left === "number" && Number.isFinite(left) && total && done < total) parts.push(t("progress.left", { time: clockText(left) }))
  return parts
}

export function progressLabel(p: JobProgress | null | undefined, left?: number | null): string | null {
  if (!p) return null
  const phase = t(`progress.phase.${p.phase}`)
  if (p.phase === "downloading" || p.phase === "moving") return [p.name ? `${phase} ${p.name}` : phase, ...transferParts(p.done, p.total, p.rate, left)].join(" · ")
  const share = progressShare(p)
  if (share !== null && p.total) {
    if (AS_SHARE.includes(p.phase)) return t("progress.percent", { phase, percent: formatNumber(Math.floor(share * 100) / 100, { style: "percent" }) })
    return t("progress.count", { phase, done: p.done, total: p.total })
  }
  return p.done > 0 ? t("progress.counted", { phase, done: p.done }) : phase
}

export function progressText(p: JobProgress | null | undefined): { title: string | null; detail: string | null; share: number | null } {
  const share = progressShare(p)
  if (!p) return { title: null, detail: null, share }
  const phase = t(`progress.phase.${p.phase}`)
  if (p.phase === "downloading" || p.phase === "moving") {
    const amount = p.total ? t("progress.amount", { done: sizeText(p.done), total: sizeText(p.total) }) : sizeText(p.done)
    return { title: p.name ? `${phase} ${p.name}` : phase, detail: [amount, p.rate ? t("progress.speed", { speed: sizeText(p.rate) }) : null].filter(Boolean).join(" · "), share }
  }
  if (AS_SHARE.includes(p.phase)) return { title: phase, detail: null, share }
  if (p.total) return { title: phase, detail: t("progress.amount", { done: formatNumber(p.done), total: formatNumber(p.total) }), share }
  return { title: phase, detail: p.done > 0 ? formatNumber(p.done) : null, share }
}

export function JobBar({ progress, tone = "accent", className }: { progress: JobProgress | null | undefined; tone?: "accent" | "light"; className?: string }) {
  const still = useReducedMotion()
  const share = progressShare(progress)
  const fill = tone === "light" ? "bg-white/70" : "bg-accent"
  return (
    <div
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={share === null ? undefined : 100}
      aria-valuenow={share === null ? undefined : Math.round(share * 100)}
      className={cn("h-1 overflow-hidden rounded-full", tone === "light" ? "bg-white/15" : "bg-fill-3", className)}
    >
      {share !== null ? (
        <div className={cn("h-full rounded-full transition-[width] duration-300 ease-out motion-reduce:transition-none", fill)} style={{ width: `${share * 100}%` }} />
      ) : still ? (
        <div className={cn("h-full w-full rounded-full opacity-50", fill)} />
      ) : (
        <motion.div className={cn("h-full w-1/3 rounded-full", fill)} animate={{ x: ["-100%", "300%"] }} transition={{ duration: 1.6, repeat: Infinity, ease: "easeInOut" }} />
      )}
    </div>
  )
}
