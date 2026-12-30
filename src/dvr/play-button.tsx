import { type ButtonHTMLAttributes, type CSSProperties, type HTMLAttributes, type ReactNode, useEffect, useState } from "react"
import { ArrowRight, type LucideIcon, Power } from "lucide-react"
import { progressText } from "@/components/shell/job-progress"
import { formatNumber, useT } from "@/i18n"
import { shortStage } from "@/lib/format"
import { run } from "@/lib/store"
import type { JobProgress, StageKind } from "@/lib/types"
import { cn } from "@/lib/utils"

const ASK_FOR = 6000
const SENT_FOR = 3000
const END_NOW_AFTER = 4000
const TWO_CLICKS_APART = 350

interface Cut {
  compact: boolean
  fill: "none" | "hover" | "full" | "share" | "wait" | "drain"
  share?: number
  danger?: boolean
  quiet?: boolean
  light?: "always" | "sometimes"
  children: ReactNode
  end?: ReactNode
}

const shell = (compact: boolean) => cn("dvr-cut flex min-w-0 flex-1 text-start", compact ? "h-[50px]" : "h-16")

export function marks({ compact, fill, share = 0, danger = false, quiet = false }: Cut) {
  return {
    "data-compact": compact,
    "data-fill": fill,
    "data-tone": danger ? "danger" : undefined,
    "data-quiet": quiet || undefined,
    style: { "--dvr-share": share, "--dvr-drain": `${ASK_FOR}ms` } as CSSProperties,
  }
}

export function Inside({ fill, light, children, end }: Cut) {
  return (
    <>
      <span aria-hidden className="dvr-cut-core" />
      <span className="flex h-full w-full min-w-0 items-center">
        <span className="dvr-cut-face min-w-0 flex-1">{children}</span>
      </span>
      <span aria-hidden className="dvr-cut-shape">
        {fill !== "none" && <span className="dvr-cut-fill">{fill !== "wait" && <span className="dvr-cut-face">{children}</span>}</span>}
      </span>
      <span aria-hidden className="dvr-cut-frame">{light && <span className="dvr-cut-light" data-now-and-then={light === "sometimes" || undefined} />}</span>
      {end}
    </>
  )
}

function CutButton({ cut, ...rest }: { cut: Cut } & ButtonHTMLAttributes<HTMLButtonElement>) {
  return <button type="button" {...rest} {...marks(cut)} className={shell(cut.compact)}><Inside {...cut} /></button>
}

function CutPanel({ cut, ...rest }: { cut: Cut } & HTMLAttributes<HTMLDivElement>) {
  return <div {...rest} {...marks(cut)} className={shell(cut.compact)}><Inside {...cut} /></div>
}

export function ActButton({ text, icon: Icon, onClick, disabled = false, strong = false, tone, label, title, className, wrap = false }: { title?: string; text: string; icon?: LucideIcon; wrap?: boolean; onClick(): void; disabled?: boolean; strong?: boolean; tone?: "good" | "danger"; label?: string; className?: string }) {
  const face = (
    <span className="flex min-w-0 flex-1 items-center justify-center gap-2 px-4 text-[13.5px] font-bold">
      {Icon && <Icon strokeWidth={2.2} className="size-4 shrink-0" />}
      <span className={wrap ? "line-clamp-2 text-center leading-tight" : "truncate"}>{text}</span>
    </span>
  )
  const cut: Cut = { compact: true, fill: strong ? "full" : "hover", children: face }
  return (
    <button type="button" aria-label={label ?? text} title={title} disabled={disabled} onClick={onClick} {...marks(cut)} data-size="small" data-tone={tone} className={cn("dvr-cut flex h-10 min-w-0", className ?? "flex-1")}>
      <Inside {...cut} />
    </button>
  )
}

export function ActProgress({ text, detail, share, className }: { text: string; detail?: string | null; share: number | null; className?: string }) {
  const known = share !== null
  const part = known ? Math.min(1, Math.max(0, share)) : 0
  const face = (
    <span className="flex min-w-0 flex-1 items-center gap-3 px-3.5">
      <span className="min-w-0 flex-1 leading-tight">
        <span className="block truncate text-[12.5px] font-bold">{text}</span>
        {detail && <span className="mt-0.5 block truncate text-[11px] tabular-nums opacity-80"><bdi>{detail}</bdi></span>}
      </span>
      {known && <span className="shrink-0 font-display text-[14px] font-extrabold tabular-nums">{formatNumber(Math.floor(part * 100) / 100, { style: "percent" })}</span>}
    </span>
  )
  const cut: Cut = { compact: true, fill: known ? "share" : "wait", share: part, light: known ? undefined : "always", children: face }
  return (
    <div role="progressbar" aria-label={text} aria-valuemin={0} aria-valuemax={known ? 100 : undefined} aria-valuenow={known ? Math.round(part * 100) : undefined} title={[text, detail].filter(Boolean).join(" · ")} {...marks(cut)} data-size="small" className={cn("dvr-cut flex h-11 min-w-0", className ?? "flex-1")}>
      <Inside {...cut} />
    </div>
  )
}

function Word({ text, icon: Icon, goes = false, compact }: { text: string; icon?: LucideIcon; goes?: boolean; compact: boolean }) {
  return (
    <span className={cn("flex min-w-0 flex-1 items-center justify-between gap-3", compact ? "ps-6 pe-5" : "ps-8 pe-7")}>
      <span className={cn("dvr-cut-word line-clamp-2 min-w-0 leading-tight", compact ? "text-[15px]" : "text-[19px]")}>{text}</span>
      {Icon && <Icon data-goes={goes || undefined} strokeWidth={2.2} className={cn("dvr-cut-sign shrink-0", compact ? "size-5" : "size-6")} />}
    </span>
  )
}

function Lines({ title, detail, compact, end, icon: Icon }: { title: string; detail?: string | null; compact: boolean; end?: string; icon?: LucideIcon }) {
  return (
    <span className={cn("flex min-w-0 flex-1 items-center gap-2", compact ? "ps-4 pe-3.5" : "ps-6 pe-4")}>
      <span className="min-w-0 flex-1 leading-tight">
        <span className={cn("font-bold", detail ? "block truncate" : "line-clamp-2", compact ? "text-[13px]" : "text-[14.5px]")}>{title}</span>
        {detail && <span className={cn("mt-0.5 block truncate opacity-80", compact ? "text-[11.5px]" : "text-[12px]")}><bdi className="tabular-nums">{detail}</bdi></span>}
      </span>
      {end && <span className={cn("shrink-0 font-display font-extrabold tabular-nums", compact ? "text-[16px]" : "text-[20px]")}>{end}</span>}
      {Icon && <Icon strokeWidth={2.2} className={cn("shrink-0", compact ? "size-5" : "size-6")} />}
    </span>
  )
}

export function GoButton({ text, icon = ArrowRight, compact, onClick }: { text: string; icon?: LucideIcon; compact: boolean; onClick: () => void }) {
  return (
    <CutButton aria-label={text} onClick={onClick} cut={{ compact, fill: "hover", light: "sometimes", children: <Word text={text} icon={icon} goes={icon === ArrowRight} compact={compact} /> }} />
  )
}

export function StillButton({ text, compact, working = false }: { text: string; compact: boolean; working?: boolean }) {
  return <CutPanel cut={{ compact, fill: working ? "wait" : "none", quiet: true, light: working ? "always" : undefined, children: <Lines title={text} compact={compact} /> }} />
}

export function BusyButton({ progress, kind, stage, left, compact }: { progress: JobProgress | null | undefined; kind: StageKind; stage: string; left: number | null; compact: boolean }) {
  const t = useT()
  const { title, detail, share } = progressText(progress)
  const name = title ?? shortStage(kind, stage)
  const more = [detail, left !== null ? t("dvr.ready.left", { n: left }) : null].filter(Boolean).join(" · ")
  const known = share !== null
  return (
    <CutPanel
      role="progressbar"
      aria-label={name}
      aria-valuemin={0}
      aria-valuemax={known ? 100 : undefined}
      aria-valuenow={known ? Math.round(share * 100) : undefined}
      title={[name, more].filter(Boolean).join(" · ")}
      cut={{
        compact,
        fill: known ? "share" : "wait",
        share: known ? Math.min(1, Math.max(0, share)) : 0,
        light: known ? undefined : "always",
        children: <Lines title={name} detail={more} compact={compact} end={known ? formatNumber(Math.floor(share * 100) / 100, { style: "percent" }) : undefined} />,
      }}
    />
  )
}

export function pressed(askedAt: number | null, now: number): "ask" | "ignore" | "stop" {
  if (askedAt === null) return "ask"
  return now - askedAt < TWO_CLICKS_APART ? "ignore" : "stop"
}

export function PlayingButton({ compact, closing = false }: { compact: boolean; closing?: boolean }) {
  const t = useT()
  const [askedAt, setAskedAt] = useState<number | null>(null)
  const asked = askedAt !== null
  const [sent, setSent] = useState(false)
  useEffect(() => {
    if (!asked) return
    const id = setTimeout(() => setAskedAt(null), ASK_FOR)
    return () => clearTimeout(id)
  }, [asked])
  const press = () => {
    const now = Date.now()
    const next = pressed(askedAt, now)
    if (next === "ask") setAskedAt(now)
    if (next !== "stop") return
    setSent(true)
    setAskedAt(null)
    void run({ type: "stop" }).finally(() => setTimeout(() => setSent(false), SENT_FOR))
  }
  if (sent || closing) return <ClosingButton compact={compact} />
  return (
    <CutButton
      onClick={press}
      onBlur={() => setAskedAt(null)}
      onKeyDown={(e) => {
        if (e.key === "Escape") setAskedAt(null)
        else if (e.repeat) e.preventDefault()
      }}
      aria-label={t(asked ? "dvr.ready.stopAgain" : "dvr.ready.stop")}
      cut={{
        compact,
        danger: true,
        quiet: !asked,
        fill: asked ? "drain" : "hover",
        children: asked ? <Lines title={t("dvr.ready.stopAgain")} icon={Power} compact={compact} /> : <Word text={t("dvr.ready.stop")} icon={Power} compact={compact} />,
      }}
    />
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
    <CutPanel
      role="status"
      aria-live="polite"
      cut={{
        compact,
        danger: true,
        fill: "wait",
        light: "always",
        children: <Lines title={t("dvr.ready.closing")} detail={slow ? null : t("dvr.ready.closingSaves")} compact={compact} />,
        end: slow && (
          <button type="button" onClick={() => void run({ type: "stop" })} className={cn("dvr-cut-end", compact ? "px-4 text-[12.5px]" : "px-5 text-[13.5px]")}>
            <span>{t("dvr.ready.endNow")}</span>
          </button>
        ),
      }}
    />
  )
}
