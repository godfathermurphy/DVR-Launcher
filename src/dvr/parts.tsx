import { Children, isValidElement, useEffect, useRef, useState, type OptionHTMLAttributes, type ReactNode } from "react"
import { Select as RSelect } from "radix-ui"
import { useShallow } from "zustand/react/shallow"
import { Check, ChevronDown, Cpu, Download, Loader2, Play, Settings2, Square } from "lucide-react"
import { actionState, startPlay } from "@/features/library/primary-action"
import { useT } from "@/i18n"
import type { JobProgress, Project } from "@/lib/types"
import { run, useAlias, useSelected, useStore } from "@/lib/store"
import { cn } from "@/lib/utils"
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

const TIMED = new Set(["compiling", "translating", "pipelines", "storing", "receiving"])

const WINDOW_MS = 90_000

export function useTimeLeft(progress: JobProgress | null | undefined): number | null {
  const latest = useRef(progress)
  latest.current = progress
  const samples = useRef<{ phase: string; points: [number, number][] } | null>(null)
  const smooth = useRef<number | null>(null)
  const [left, setLeft] = useState<number | null>(null)
  const timed = !!progress?.total && TIMED.has(progress.phase)
  useEffect(() => {
    if (!timed) {
      samples.current = null
      smooth.current = null
      setLeft(null)
      return
    }
    const sample = () => {
      const p = latest.current
      if (!p?.total || !TIMED.has(p.phase)) return
      const now = Date.now()
      const s = samples.current
      const last = s?.points[s.points.length - 1]
      if (!s || s.phase !== p.phase || (last && p.done < last[1])) {
        samples.current = { phase: p.phase, points: [[now, p.done]] }
        smooth.current = null
        setLeft(null)
        return
      }
      s.points.push([now, p.done])
      while (s.points.length > 2 && now - s.points[0][0] > WINDOW_MS) s.points.shift()
      const [t0, d0] = s.points[0]
      const seconds = (now - t0) / 1000
      const made = p.done - d0
      if (seconds < 15) return
      if (made <= 0) {
        smooth.current = null
        setLeft(null)
        return
      }
      const raw = (((p.total - p.done) / made) * seconds) / 60
      smooth.current = smooth.current === null ? raw : smooth.current * 0.6 + raw * 0.4
      setLeft(Math.max(1, Math.round(smooth.current)))
    }
    sample()
    const id = setInterval(sample, 3000)
    return () => clearInterval(id)
  }, [timed])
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
    case "stop":
      return <PlayingButton compact={compact} />
    case "busy":
      return <BusyButton className={base} label={state.label} share={state.share} compact={compact} />
    case "waiting":
      return <div className={cn(base, "bg-white/[0.06] text-fg-2")}><Loader2 className="size-5 animate-spin" />{t("library.action.waiting")}</div>
    case "queued":
      return <div className={cn(base, "bg-white/[0.06] text-fg-2")}>{t("library.action.queued")}</div>
    case "nothing":
      return p.installed ? <div className={cn(base, "bg-white/[0.06] text-fg-2")}><Check className="size-5" />{t("library.action.built")}</div> : null
    default:
      return <div className={cn(base, "bg-white/[0.06] text-fg-2")}><Loader2 className="size-5 animate-spin" />{t("dvr.ready.busy")}</div>
  }
}

function useSessionClock() {
  const start = useRef(Date.now())
  const [now, setNow] = useState(Date.now())
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(id)
  }, [])
  const total = Math.max(0, Math.floor((now - start.current) / 1000))
  const h = Math.floor(total / 3600)
  const m = Math.floor((total % 3600) / 60)
  const sec = total % 60
  const two = (n: number) => String(n).padStart(2, "0")
  return h > 0 ? `${h}:${two(m)}:${two(sec)}` : `${two(m)}:${two(sec)}`
}

function PlayingButton({ compact }: { compact: boolean }) {
  const t = useT()
  const clock = useSessionClock()
  const [asked, setAsked] = useState(false)
  const stop = () => {
    if (!asked) {
      setAsked(true)
      setTimeout(() => setAsked(false), 3000)
      return
    }
    setAsked(false)
    void run({ type: "stop" })
  }
  return (
    <div className={cn("relative flex flex-1 items-center gap-1.5 rounded-[14px] border border-white/[0.12] bg-white/[0.06] p-1.5 backdrop-blur", compact ? "h-10" : "h-14")}>
      <div className="flex min-w-0 flex-1 items-center gap-3 ps-3">
        <span className="relative grid size-2.5 shrink-0 place-items-center">
          <span className="absolute inset-0 animate-ping rounded-full bg-[#35d49a]/60" />
          <span className="relative size-2.5 rounded-full bg-[#35d49a]" />
        </span>
        <div className="min-w-0 leading-tight">
          <div className={cn("truncate font-semibold text-fg", compact ? "text-[13px]" : "text-[15px]")}>{t("dvr.ready.running")}</div>
          {!compact && <div className="text-[12px] tabular-nums text-fg-3" dir="ltr">{clock}</div>}
        </div>
      </div>
      <button
        type="button"
        onClick={stop}
        aria-label={t("dvr.ready.stop")}
        title={t("dvr.ready.stop")}
        className={cn(
          "group flex h-full shrink-0 items-center gap-2 rounded-[10px] border px-3.5 text-[13px] font-semibold transition",
          asked ? "border-[#ff6b7a]/50 bg-[#ff6b7a]/15 text-[#ffb3bb]" : "border-white/10 bg-black/25 text-fg-2 hover:border-[#ff6b7a]/40 hover:text-[#ffb3bb]",
        )}
      >
        <Square className="size-3.5 fill-current" />
        <span className={cn(compact && !asked && "sr-only")}>{asked ? t("dvr.ready.stopSure") : t("dvr.ready.stop")}</span>
      </button>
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
    <div className="mt-5 w-full max-w-[560px] rounded-2xl border border-white/[0.09] bg-black/40 p-4 backdrop-blur" role="status" aria-live="off">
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
    </div>
  )
}
