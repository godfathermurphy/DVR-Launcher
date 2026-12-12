import { useEffect, useRef, useState, type ReactNode, type SelectHTMLAttributes } from "react"
import { useShallow } from "zustand/react/shallow"
import { ChevronDown, Cpu, Download, Loader2, Play, Settings2 } from "lucide-react"
import { actionState, startPlay } from "@/features/library/primary-action"
import { useT } from "@/i18n"
import type { JobProgress, Project } from "@/lib/types"
import { useAlias, useSelected, useStore } from "@/lib/store"
import { cn } from "@/lib/utils"
import { installWithRuntimes } from "./runtimes"

export function Select({ className, children, dir, ...rest }: SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <span dir={dir} className={cn("relative inline-flex", className)}>
      <select {...rest} dir={dir} className="h-9 w-full cursor-pointer appearance-none rounded-xl border border-white/10 bg-[#140d1c] ps-3.5 pe-9 text-[13px] text-fg-2 outline-none transition hover:border-white/20 hover:text-fg focus-visible:border-[var(--dvr-accent)] [&>option]:bg-[#140d1c] [&>option]:text-fg">
        {children}
      </select>
      <ChevronDown aria-hidden className="pointer-events-none absolute end-3 top-1/2 size-4 -translate-y-1/2 text-fg-3" />
    </span>
  )
}

export function Card({ title, icon: Icon, className, children, aside }: { title: string; icon: typeof Cpu; className?: string; children: ReactNode; aside?: ReactNode }) {
  return (
    <section className={cn("relative rounded-2xl bg-white/[0.035] p-5", className)}>
      <div className="relative mb-4 flex items-center gap-2 text-[11.5px] font-semibold uppercase tracking-[0.14em] text-fg-3">
        <Icon className="size-3.5" aria-hidden />
        <span>{title}</span>
        {aside && <span className="ms-auto">{aside}</span>}
      </div>
      <div className="relative">{children}</div>
    </section>
  )
}

export function usePlayed(): Project | null {
  const selected = useSelected()
  const firstInstalled = useStore((s) => s.snap?.list.items.find((p) => p.installed) ?? null)
  return selected?.installed ? selected : (firstInstalled ?? selected)
}

const TIMED = new Set(["compiling", "translating", "pipelines", "storing", "receiving"])

export function useTimeLeft(progress: JobProgress | null | undefined): number | null {
  const first = useRef<{ phase: string; at: number; done: number } | null>(null)
  const [left, setLeft] = useState<number | null>(null)
  useEffect(() => {
    if (!progress?.total || !TIMED.has(progress.phase)) {
      first.current = null
      setLeft(null)
      return
    }
    const now = Date.now()
    if (!first.current || first.current.phase !== progress.phase || progress.done < first.current.done) {
      first.current = { phase: progress.phase, at: now, done: progress.done }
      setLeft(null)
      return
    }
    const seconds = (now - first.current.at) / 1000
    const made = progress.done - first.current.done
    if (seconds < 8 || made <= 0) return
    setLeft(Math.max(1, Math.round(((progress.total - progress.done) / made) * seconds / 60)))
  }, [progress?.phase, progress?.done, progress?.total])
  return left
}

export function MainButton({ p, compact = false }: { p: Project; compact?: boolean }) {
  const t = useT()
  const alias = useAlias()
  const open = useStore((s) => s.open)
  const state = useStore(useShallow((s) => actionState(p.update ? { ...p, update: null } : p, s.snap!, (q) => alias(q).name)))
  const base = (compact ? "relative flex h-10 flex-1 text-[14px]" : "relative flex h-14 flex-1 text-[17px]") + " items-center justify-center gap-2.5 overflow-hidden rounded-[14px] font-bold text-white transition active:scale-[0.99]"
  const fill = "dvr-primary hover:brightness-110"
  switch (state.kind) {
    case "play":
      return <button type="button" className={cn(base, fill)} onClick={() => void startPlay(p.repo)}><Play className="size-5 fill-current" />{t("dvr.ready.play")}</button>
    case "install":
      return <button type="button" className={cn(base, fill)} onClick={() => installWithRuntimes(p)}><Download className="size-5" />{t("dvr.ready.install")}</button>
    case "setup":
      return <button type="button" className={cn(base, fill)} onClick={() => open({ kind: "setup", repo: p.repo })}><Settings2 className="size-5" />{t("dvr.ready.settings")}</button>
    case "busy":
      return <BusyButton className={base} label={state.label} share={state.share} compact={compact} />
    case "waiting":
      return <div className={cn(base, "bg-white/[0.06] text-fg-2")}><Loader2 className="size-5 animate-spin" />{t("library.action.waiting")}</div>
    case "queued":
      return <div className={cn(base, "bg-white/[0.06] text-fg-2")}>{t("library.action.queued")}</div>
    default:
      return <div className={cn(base, "bg-white/[0.06] text-fg-2")}><Loader2 className="size-5 animate-spin" />{t("dvr.ready.busy")}</div>
  }
}

const PREPARING = new Set(["translating", "pipelines", "storing"])

export function ShaderNote({ p }: { p: Project }) {
  const t = useT()
  const preparing = useStore((s) => !!s.snap && s.snap.job.running && s.snap.job.repo === p.repo && PREPARING.has(s.snap.job.progress?.phase ?? ""))
  if (!preparing) return null
  return (
    <div role="note" className="mt-3 flex max-w-[520px] items-start gap-2.5 rounded-xl border border-[#f2b33d]/30 bg-[#f2b33d]/10 px-3.5 py-2.5 text-[12.5px] leading-relaxed text-[#f6cf7f]">
      <Cpu className="mt-0.5 size-4 shrink-0" />
      <span>{t("dvr.ready.shaders")}</span>
    </div>
  )
}

function BusyButton({ className, label, share, compact }: { className: string; label: string; share: number | null; compact: boolean }) {
  const t = useT()
  const progress = useStore((s) => s.snap?.job.progress ?? null)
  const left = useTimeLeft(progress)
  return (
    <div role="status" aria-live="polite" className={cn(className, "bg-white/[0.07] px-4 text-fg", compact ? "text-[12.5px]" : "text-[14px]")}>
      <span className="absolute inset-x-0 bottom-0 h-1 bg-white/10">
        {share === null ? (
          <span className="block h-full w-1/3 animate-[busy_1.6s_linear_infinite] bg-[var(--dvr-accent)]" />
        ) : (
          <span className="block h-full bg-[var(--dvr-accent)] transition-[width] duration-300 ease-out" style={{ width: `${share * 100}%` }} />
        )}
      </span>
      <Loader2 className="size-4 shrink-0 animate-spin" />
      <span className="min-w-0 truncate tabular-nums">{label}</span>
      {left !== null && <span className="shrink-0 text-[12px] font-medium text-fg-3">{t("dvr.ready.left", { n: left })}</span>}
    </div>
  )
}
