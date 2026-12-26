import { useEffect, useState } from "react"
import { Loader2, Square, X } from "lucide-react"
import { clockText, progressText } from "@/components/shell/job-progress"
import { formatNumber, useT } from "@/i18n"
import { shortStage } from "@/lib/format"
import { run, useStore } from "@/lib/store"
import type { JobProgress, StageKind } from "@/lib/types"
import { cn } from "@/lib/utils"

const ASK_FOR = 6000
const SENT_FOR = 3000
const END_NOW_AFTER = 4000

const box = (compact: boolean) =>
  cn(
    "relative flex min-w-0 flex-1 items-center overflow-hidden border border-white/[0.12] bg-[var(--dvr-card-2)] text-start",
    compact ? "h-[50px] gap-2.5 rounded-[14px] ps-3.5 pe-1.5" : "h-16 gap-3.5 rounded-[18px] ps-5 pe-2",
  )

const small = (compact: boolean) => cn("grid h-full place-items-center rounded-[10px] text-[13px] font-semibold transition-colors", compact ? "max-h-[38px]" : "max-h-[46px] rounded-[12px]")

function Lines({ title, detail, compact, ltr = false }: { title: string; detail?: string | null; compact: boolean; ltr?: boolean }) {
  return (
    <span className="relative min-w-0 flex-1 leading-tight">
      <span className={cn("font-semibold text-fg", detail ? "block truncate" : "line-clamp-2", compact ? "text-[13.5px]" : "text-[15px]")}>{title}</span>
      {detail && (
        <span className={cn("mt-0.5 block truncate tabular-nums text-fg-3", compact ? "text-[11.5px]" : "text-[12.5px]")}>
          <bdi dir={ltr ? "ltr" : undefined}>{detail}</bdi>
        </span>
      )}
    </span>
  )
}

export function BusyButton({ progress, kind, stage, left, compact }: { progress: JobProgress | null | undefined; kind: StageKind; stage: string; left: number | null; compact: boolean }) {
  const t = useT()
  const { title, detail, share } = progressText(progress)
  const name = title ?? shortStage(kind, stage)
  const more = [detail, left !== null ? t("dvr.ready.left", { n: left }) : null].filter(Boolean).join(" · ")
  return (
    <div
      role="progressbar"
      aria-label={name}
      aria-valuemin={0}
      aria-valuemax={share === null ? undefined : 100}
      aria-valuenow={share === null ? undefined : Math.round(share * 100)}
      title={[name, more].filter(Boolean).join(" · ")}
      className={cn(box(compact), "pe-4")}
    >
      {share !== null && <span aria-hidden className="absolute inset-y-0 start-0 bg-[var(--dvr-accent)]/30 transition-[width] duration-300 ease-out motion-reduce:transition-none" style={{ width: `${share * 100}%` }} />}
      {share === null && <Loader2 aria-hidden className={cn("relative shrink-0 animate-spin text-[var(--dvr-accent-text)]", compact ? "size-[18px]" : "size-5")} />}
      <Lines title={name} detail={more} compact={compact} />
      {share !== null && <span className={cn("relative shrink-0 font-display font-bold tabular-nums text-fg", compact ? "text-[16px]" : "text-[20px]")}>{formatNumber(Math.floor(share * 100) / 100, { style: "percent" })}</span>}
    </div>
  )
}

function useClock(since: number | null) {
  const [opened] = useState(() => Date.now())
  const [now, setNow] = useState(opened)
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(id)
  }, [])
  return clockText((now - (since ?? opened)) / 1000)
}

export function PlayingButton({ compact }: { compact: boolean }) {
  const t = useT()
  const since = useStore((s) => s.snap?.job.since ?? null)
  const clock = useClock(since === null ? null : since * 1000)
  const [asked, setAsked] = useState(false)
  const [sent, setSent] = useState(false)
  useEffect(() => {
    if (!asked) return
    const id = setTimeout(() => setAsked(false), ASK_FOR)
    return () => clearTimeout(id)
  }, [asked])
  const stop = () => {
    setSent(true)
    setAsked(false)
    void run({ type: "stop" }).finally(() => setTimeout(() => setSent(false), SENT_FOR))
  }
  if (sent) return <ClosingButton compact={compact} />
  if (asked)
    return (
      <div role="alertdialog" aria-label={t("dvr.ready.stopAsk")} className={cn(box(compact), "gap-1.5")}>
        <Lines title={t("dvr.ready.stopAsk")} compact={compact} />
        <button type="button" autoFocus onClick={stop} className={cn(small(compact), "shrink-0 bg-[#d8394c] px-4 text-white hover:bg-[#e54a5d]")}>
          {t("dvr.ready.stopYes")}
        </button>
        <button type="button" onClick={() => setAsked(false)} aria-label={t("dvr.ready.stopNo")} title={t("dvr.ready.stopNo")} className={cn(small(compact), "w-9 shrink-0 text-fg-2 hover:bg-white/[0.08] hover:text-fg")}>
          <X className="size-4" />
        </button>
      </div>
    )
  return (
    <div className={box(compact)}>
      <span aria-hidden className="size-2.5 shrink-0 rounded-full bg-[#35d49a]" />
      <Lines title={t("dvr.ready.running")} detail={clock} compact={compact} ltr />
      <button
        type="button"
        onClick={() => setAsked(true)}
        aria-label={t("dvr.ready.stop")}
        title={t("dvr.ready.stop")}
        className={cn(small(compact), "grid-flow-col gap-2 border border-white/10 px-3.5 text-fg-2 hover:border-[#ff6b7a]/45 hover:text-[#ffb3bb]")}
      >
        <Square aria-hidden className="size-3 fill-current" />
        {t("dvr.ready.stopShort")}
      </button>
    </div>
  )
}

export function ClosingButton({ compact }: { compact: boolean }) {
  const t = useT()
  const [slow, setSlow] = useState(false)
  useEffect(() => {
    const id = setTimeout(() => setSlow(true), END_NOW_AFTER)
    return () => clearTimeout(id)
  }, [])
  return (
    <div role="status" aria-live="polite" className={box(compact)}>
      <Loader2 aria-hidden className={cn("shrink-0 animate-spin text-[var(--dvr-accent-text)]", compact ? "size-[18px]" : "size-5")} />
      <Lines title={t("dvr.ready.closing")} detail={slow && compact ? null : t("dvr.ready.closingSaves")} compact={compact} />
      {slow && (
        <button type="button" onClick={() => void run({ type: "stop" })} className={cn(small(compact), "shrink-0 border border-[#ff6b7a]/45 px-3.5 text-[#ffb3bb] hover:bg-[#ff6b7a]/15")}>
          {t("dvr.ready.endNow")}
        </button>
      )}
    </div>
  )
}
