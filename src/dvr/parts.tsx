import { Children, isValidElement, type OptionHTMLAttributes, type ReactNode } from "react"
import { Select as RSelect } from "radix-ui"
import { useShallow } from "zustand/react/shallow"
import { Check, ChevronDown, Cpu, Download, Settings2 } from "lucide-react"
import { actionState, startPlay } from "@/features/library/primary-action"
import { useT } from "@/i18n"
import type { Project } from "@/lib/types"
import { useAlias, useJob, useSelected, useStore } from "@/lib/store"
import { cn } from "@/lib/utils"
import { BusyButton, GoButton, PlayingButton, StillButton } from "./play-button"
import { installWithRuntimes } from "./runtimes"

const EMPTY = "__dvr_empty__"

interface SelectProps {
  value: string
  onChange: (e: { target: { value: string } }) => void
  children: ReactNode
  className?: string
  dir?: "ltr" | "rtl"
  "aria-label"?: string
}

export function Select({ value, onChange, children, className, dir, "aria-label": label }: SelectProps) {
  const options = Children.toArray(children).flatMap((c) => (isValidElement<OptionHTMLAttributes<HTMLOptionElement>>(c) ? [{ value: String(c.props.value ?? ""), label: c.props.children as ReactNode, lang: c.props.lang }] : []))
  return (
    <RSelect.Root value={value === "" ? EMPTY : value} onValueChange={(v) => onChange({ target: { value: v === EMPTY ? "" : v } })} dir={dir}>
      <RSelect.Trigger aria-label={label} dir={dir} className={cn("group inline-flex h-9 items-center justify-between gap-2 rounded-xl border border-white/10 bg-[#140d1c] ps-3.5 pe-3 text-[13px] text-fg-2 outline-none transition hover:border-white/20 hover:text-fg focus-visible:border-[var(--dvr-accent)] data-[state=open]:border-[var(--dvr-accent)] data-[state=open]:text-fg", className)}>
        <span className="truncate"><RSelect.Value /></span>
        <RSelect.Icon><ChevronDown aria-hidden className="size-4 text-fg-3 transition-transform duration-200 group-data-[state=open]:rotate-180" /></RSelect.Icon>
      </RSelect.Trigger>
      <RSelect.Portal>
        <RSelect.Content position="popper" sideOffset={6} dir={dir} className="z-[100] max-h-[min(360px,var(--radix-select-content-available-height))] min-w-[var(--radix-select-trigger-width)] overflow-hidden rounded-xl border border-white/10 bg-[#1a1124]/95 p-1 shadow-[0_18px_48px_-12px_rgb(0_0_0/0.75)] backdrop-blur-xl">
          <RSelect.Viewport>
            {options.map((o) => (
              <RSelect.Item key={o.value} value={o.value === "" ? EMPTY : o.value} lang={o.lang} className="relative flex h-9 cursor-pointer select-none items-center rounded-lg ps-3 pe-8 text-[13px] text-fg-2 outline-none transition-colors data-[highlighted]:bg-white/[0.08] data-[highlighted]:text-fg data-[state=checked]:text-fg">
                <RSelect.ItemText>{o.label}</RSelect.ItemText>
                <RSelect.ItemIndicator className="absolute end-2.5 inline-flex items-center"><Check className="size-3.5 text-[var(--dvr-accent-text)]" /></RSelect.ItemIndicator>
              </RSelect.Item>
            ))}
          </RSelect.Viewport>
        </RSelect.Content>
      </RSelect.Portal>
    </RSelect.Root>
  )
}

export function Card({ title, icon: Icon, className, children, aside }: { title: string; icon: typeof Cpu; className?: string; children: ReactNode; aside?: ReactNode }) {
  return (
    <section className={cn("dvr-card relative p-6", className)}>
      <div className="relative mb-5 flex items-center gap-2.5 text-[15px] font-semibold text-fg">
        <Icon className="size-[17px] text-fg-3" aria-hidden />
        <span>{title}</span>
        {aside && <span className="ms-auto">{aside}</span>}
      </div>
      <div className="relative">{children}</div>
    </section>
  )
}

export function usePlayed(): Project | null {
  const selected = useSelected()
  const lastPlayed = useStore((s) => {
    const installed = s.snap?.list.items.filter((p) => p.installed) ?? []
    const loose = new Set((s.snap?.found_elsewhere ?? []).filter((f) => !f.launcher).map((f) => f.repo))
    const rank = (p: Project) => [p.sessions.reduce((most, r) => Math.max(most, r.at), 0), loose.has(p.repo) ? 0 : 1] as const
    const better = (a: Project, b: Project) => {
      const [x, y] = [rank(a), rank(b)]
      return x[0] !== y[0] ? x[0] > y[0] : x[1] > y[1]
    }
    return installed.reduce<Project | null>((best, p) => (!best || better(p, best) ? p : best), null)
  })
  return selected?.installed ? selected : (lastPlayed ?? selected)
}

export function useTimeLeft(): number | null {
  return useStore((s) => {
    const secs = s.snap?.job.running ? s.snap.job.left_secs : null
    return typeof secs === "number" && Number.isFinite(secs) ? Math.max(1, Math.round(secs / 60)) : null
  })
}

function Working({ p, compact }: { p: Project; compact: boolean }) {
  const t = useT()
  const left = useTimeLeft()
  const main = useJob()
  const own = p.build_job?.running ? p.build_job : null
  const job = own ?? main
  if (!job) return null
  const opening = !own && job.stage_kind === "playing" && !job.since
  return <BusyButton progress={job.progress} kind={opening ? "other" : job.stage_kind} stage={opening ? t("dvr.ready.opening") : job.stage} left={own ? null : left} compact={compact} />
}

export function MainButton({ p, compact = false }: { p: Project; compact?: boolean }) {
  const t = useT()
  const alias = useAlias()
  const open = useStore((s) => s.open)
  const state = useStore(useShallow((s) => actionState(p.update ? { ...p, update: null } : p, s.snap!, (q) => alias(q).name)))
  switch (state.kind) {
    case "play":
      return <GoButton compact={compact} text={t("dvr.ready.play")} onClick={() => void startPlay(p.repo)} />
    case "install":
      return <GoButton compact={compact} text={t("dvr.ready.install")} icon={Download} onClick={() => installWithRuntimes(p)} />
    case "setup":
      return <GoButton compact={compact} text={t("dvr.ready.settings")} icon={Settings2} onClick={() => open({ kind: "setup", repo: p.repo })} />
    case "stop":
    case "closing":
      return <PlayingButton compact={compact} closing={state.kind === "closing"} />
    case "busy":
      return <Working p={p} compact={compact} />
    case "waiting":
      return <StillButton compact={compact} text={t("library.action.waiting")} working />
    case "queued":
      return <StillButton compact={compact} text={t("library.action.queued")} />
    case "nothing":
      return <StillButton compact={compact} text={t(p.installed ? "library.action.built" : "library.status.nothing")} />
    default:
      return <StillButton compact={compact} text={t("dvr.ready.busy")} working />
  }
}

function Spark({ values }: { values: number[] }) {
  if (values.length < 2) return null
  const top = Math.max(...values, 1)
  const step = 100 / (values.length - 1)
  const points = values.map((v, i) => `${(i * step).toFixed(2)},${(30 - (v / top) * 28).toFixed(2)}`).join(" ")
  return (
    <svg viewBox="0 0 100 30" preserveAspectRatio="none" className="h-10 w-full" aria-hidden>
      <polyline points={points} fill="none" stroke="var(--dvr-accent)" strokeWidth="1.6" vectorEffect="non-scaling-stroke" strokeLinejoin="round" />
    </svg>
  )
}

export function LivePanel({ p }: { p: Project }) {
  const t = useT()
  const live = useStore((s) => (s.snap?.job.running && s.snap.job.repo === p.repo && s.snap.job.stage_kind === "playing" ? (s.snap.job.live ?? null) : null))
  if (!live || live.fps == null) return null
  const vram = live.vram_used_mb != null && live.vram_budget_mb ? live.vram_used_mb / live.vram_budget_mb : null
  const cell = (label: string, value: string, tone?: "warn") => (
    <div className="min-w-0">
      <div className={cn("font-display text-[20px] font-bold tabular-nums leading-none", tone === "warn" ? "text-[#f6cf7f]" : "text-fg")} dir="ltr">{value}</div>
      <div className="mt-1 truncate text-[11px] text-fg-3">{label}</div>
    </div>
  )
  return (
    <div className="dvr-card w-full p-6" role="status" aria-live="off">
      <div className="mb-3 flex items-center justify-between gap-3">
        <span className="inline-flex items-center gap-2 text-[12.5px] font-semibold text-fg"><span className="size-2 animate-pulse rounded-full bg-[#35d49a]" />{t("dvr.live.title")}</span>
        {live.making ? <span className="text-[11.5px] text-fg-3">{t("dvr.live.making", { count: live.making })}</span> : null}
      </div>
      <div className="grid grid-cols-5 gap-3">
        {cell(t("dvr.live.fps"), live.fps.toFixed(1))}
        {cell(t("dvr.live.frame"), live.frame_ms != null ? `${live.frame_ms.toFixed(1)} ms` : "—")}
        {cell(t("dvr.live.low"), live.low_fps != null ? live.low_fps.toFixed(1) : "—", live.low_fps != null && live.low_fps < 20 ? "warn" : undefined)}
        {cell(t("dvr.live.vram"), live.vram_used_mb != null ? `${(live.vram_used_mb / 1024).toFixed(1)} GB` : "—", vram != null && vram > 0.9 ? "warn" : undefined)}
        {cell(t("dvr.live.busy"), live.gpu_busy != null ? `${live.gpu_busy}%` : "—")}
      </div>
      <div className="mt-3"><Spark values={live.history} /></div>
      {live.collapse && (
        <p className="mt-3 rounded-xl border border-[#f6cf7f]/25 bg-[#f6cf7f]/[0.07] px-3 py-2 text-[12px] leading-[17px] text-[#f6cf7f]" role="alert">
          {t("dvr.live.collapse", { minute: live.collapse.minute, wait: Math.round(live.collapse.wait_ms), best: Math.round(live.collapse.best_wait_ms) })}
          {live.collapse.steps && <span className="mt-1 block">{t("dvr.live.collapseStep")}</span>}
        </p>
      )}
    </div>
  )
}
