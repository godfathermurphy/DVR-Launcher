import type { CSSProperties, ReactNode } from "react"
import { ArrowRight, Check, Plus, type LucideIcon, User } from "lucide-react"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { PortArt } from "./art"

const CELL = "M1 1H25L31 7V31H7L1 25Z"

function Seat({ filled, step = 0, children, wide = false }: { filled: boolean; step?: number; children?: ReactNode; wide?: boolean }) {
  return (
    <span className={cn("relative grid shrink-0 place-items-center", wide ? "size-11" : "size-9")}>
      <svg viewBox="0 0 32 32" aria-hidden className="absolute inset-0 size-full rtl:-scale-x-100">
        <path d={CELL} strokeWidth="1.4" strokeDasharray={filled ? undefined : "3.4 2.8"} style={{ transitionDelay: `${step * 70}ms` }} className={cn("transition-colors duration-300", filled ? "fill-[var(--dvr-accent)] stroke-white/70" : "fill-white/[0.04] stroke-white/40 group-hover:fill-[var(--dvr-accent-soft)] group-hover:stroke-[var(--dvr-accent-text)]")} />
      </svg>
      <span className={cn("relative transition-colors duration-300", filled ? "text-[var(--dvr-on-accent)]" : "text-white/45 group-hover:text-white")} style={{ transitionDelay: `${step * 70}ms` }}>{children}</span>
    </span>
  )
}

export function Seats({ count = 4 }: { count?: number }) {
  return (
    <span aria-hidden className="flex items-center gap-2">
      <Seat filled wide><User className="size-5" strokeWidth={2.2} /></Seat>
      {Array.from({ length: count - 1 }, (_, i) => <Seat key={i} filled={false} step={i + 1}><Plus className="size-4" /></Seat>)}
    </span>
  )
}

export function Pair() {
  return (
    <span aria-hidden className="flex items-center">
      <Seat filled wide><User className="size-5" strokeWidth={2.2} /></Seat>
      <span className="relative h-[3px] w-9 overflow-hidden bg-white/20"><span className="absolute inset-y-0 start-0 w-full origin-[left] scale-x-[0.45] bg-[var(--dvr-accent)] transition-transform duration-500 ease-out group-hover:scale-x-100 group-aria-checked:scale-x-100 rtl:origin-[right]" /></span>
      <Seat filled wide><User className="size-5" strokeWidth={2.2} /></Seat>
    </span>
  )
}

const CROWD = [1, 0, 1, 1, 0, 0, 1, 1, 0, 1, 1, 1, 0, 1, 0, 1, 0, 0, 1, 0, 1]

export function Crowd() {
  return (
    <span aria-hidden className="grid w-fit grid-cols-7 gap-1">
      {CROWD.map((on, i) => <span key={i} style={{ transitionDelay: `${(i % 7) * 35}ms` }} className={cn("size-3 transition-colors duration-300 [clip-path:polygon(0_0,72%_0,100%_28%,100%_100%,28%_100%,0_72%)] rtl:-scale-x-100", on ? "bg-[var(--dvr-accent)]" : "bg-white/15 group-hover:bg-[rgb(var(--dvr-accent-rgb)/0.55)]")} />)}
    </span>
  )
}

export function CodeCells() {
  return (
    <span aria-hidden dir="ltr" className="flex gap-1">
      {[..."7K2M9Q"].map((c, i) => <span key={i} style={{ transitionDelay: `${i * 45}ms` }} className="grid h-10 w-[25px] place-items-center bg-white/[0.08] font-mono text-[15px] font-bold text-white/70 transition-colors duration-300 [clip-path:polygon(6px_0,100%_0,100%_calc(100%_-_6px),calc(100%_-_6px)_100%,0_100%,0_6px)] group-hover:bg-[var(--dvr-accent)] group-hover:text-white group-aria-checked:bg-[var(--dvr-accent)] group-aria-checked:text-white">{c}</span>)}
    </span>
  )
}

const DOTS = "1111111010110111000001001101100000110111010010101011001001011000011110111111100110101001110000011010010111110101001110010110001101010111110110010011100010110101101110010110"

export function Scan() {
  return (
    <span aria-hidden dir="ltr" className="relative grid size-[52px] grid-cols-[repeat(13,1fr)] overflow-hidden">
      {[...DOTS.slice(0, 169)].map((on, i) => <span key={i} className={cn(on === "1" ? "bg-white/75 transition-colors duration-300 group-hover:bg-white" : "")} />)}
      <span className="absolute inset-x-0 top-0 h-[3px] bg-[var(--dvr-accent)] transition-transform duration-700 ease-in-out group-hover:translate-y-[49px]" />
    </span>
  )
}

const ARC = "M14 84A66 66 0 0 1 146 84"

export function Dial() {
  return (
    <svg viewBox="0 0 160 96" aria-hidden className="h-[96px] w-[160px] overflow-visible rtl:-scale-x-100">
      <path d={ARC} fill="none" strokeWidth="9" stroke="rgb(255 255 255 / 0.1)" />
      <path d={ARC} fill="none" strokeWidth="9" pathLength={100} strokeDasharray="31 69" strokeDashoffset="0" className="stroke-white/30" />
      <path d={ARC} fill="none" strokeWidth="9" pathLength={100} strokeDasharray="31 69" strokeDashoffset="-34.5" className="stroke-[var(--dvr-accent)]" />
      <path d={ARC} fill="none" strokeWidth="9" pathLength={100} strokeDasharray="31 69" strokeDashoffset="-69" className="stroke-white/30" />
      {Array.from({ length: 13 }, (_, i) => {
        const a = Math.PI - (Math.PI * i) / 12
        const [r1, r2] = [54, i % 6 === 0 ? 46 : 50]
        return <line key={i} x1={80 + r1 * Math.cos(a)} y1={84 - r1 * Math.sin(a)} x2={80 + r2 * Math.cos(a)} y2={84 - r2 * Math.sin(a)} strokeWidth="1.4" className="stroke-white/35" />
      })}
      <g className="dvr-needle">
        <path d="M76.6 84L78.6 27H83.4L81.4 84Z" className="fill-white" />
      </g>
      <path d="M72 84L76 76H88L84 84Z" className="fill-[var(--dvr-accent)]" />
    </svg>
  )
}

export function ActionTile({ icon: Icon, title, text, picture, wide = false, dot = false, onClick, className }: { icon: LucideIcon; title: string; text: string; picture: ReactNode; wide?: boolean; dot?: boolean; onClick(): void; className?: string }) {
  const words = (
    <span className={cn("min-w-0", wide && "flex-1")}>
      <span className="flex items-center gap-2 font-display text-[16.5px] font-extrabold leading-tight text-fg"><Icon className="size-[18px] shrink-0 text-[var(--dvr-accent-text)]" /><span className="truncate">{title}</span>{dot && <span className="size-2 shrink-0 rounded-full bg-[#35d49a]" />}</span>
      <span className="mt-1.5 line-clamp-2 block text-[12.5px] leading-snug text-fg-3 transition-colors group-hover:text-fg-2">{text}</span>
    </span>
  )
  return (
    <button type="button" onClick={onClick} data-compact data-quiet style={{ "--dvr-corner": "18px" } as CSSProperties} className={cn("dvr-cut group text-start", wide ? "h-[120px] w-full" : "h-[168px]", className)}>
      <span aria-hidden className="dvr-cut-core transition-colors duration-300 group-hover:!bg-[color-mix(in_oklab,var(--dvr-ground,#0b0710),var(--dvr-accent,#9d06fb)_20%)]" />
      {wide ? (
        <span className="flex size-full items-center gap-5 px-6">{words}<span className="shrink-0">{picture}</span></span>
      ) : (
        <span className="flex size-full flex-col justify-between p-5"><span className="flex h-[56px] items-center">{picture}</span>{words}</span>
      )}
      <ArrowRight aria-hidden strokeWidth={2.4} className={cn("absolute size-4 text-white opacity-0 transition-[opacity,transform] duration-300 group-hover:opacity-100 rtl:-scale-x-100", wide ? "end-3 bottom-3" : "end-4 bottom-4")} />
      <span aria-hidden className="dvr-cut-frame" />
    </button>
  )
}

export function PickTile({ icon: Icon, title, text, picture, on, disabled, onPick }: { icon: LucideIcon; title: string; text: string; picture: ReactNode; on: boolean; disabled: boolean; onPick(): void }) {
  return (
    <button type="button" role="radio" aria-checked={on} disabled={disabled} onClick={onPick} data-compact data-quiet={!on || undefined} style={{ "--dvr-corner": "17px" } as CSSProperties} className="dvr-cut group h-[176px] text-start">
      <span aria-hidden className={cn("dvr-cut-core transition-colors duration-300", on ? "!bg-[color-mix(in_oklab,var(--dvr-ground,#0b0710),var(--dvr-accent,#9d06fb)_30%)]" : "group-hover:!bg-[color-mix(in_oklab,var(--dvr-ground,#0b0710),var(--dvr-accent,#9d06fb)_14%)]")} />
      <span className="flex size-full flex-col justify-between p-4">
        <span className={cn("flex h-[54px] items-center transition-opacity duration-300", on ? "opacity-100" : "opacity-60 group-hover:opacity-100")}>{picture}</span>
        <span>
          <span className="flex items-center gap-2 font-display text-[15.5px] font-extrabold leading-tight text-fg"><Icon className={cn("size-4 shrink-0", on ? "text-white" : "text-fg-3")} /><span className="min-w-0 flex-1 truncate">{title}</span>{on && <Check aria-hidden className="size-4 shrink-0 text-white" strokeWidth={3.4} />}</span>
          <span className="mt-1 line-clamp-2 block min-h-[33px] text-[12px] leading-snug text-fg-3">{text}</span>
        </span>
      </span>
      <span aria-hidden className="dvr-cut-frame" />
    </button>
  )
}

export function Track({ steps, at }: { steps: string[]; at: number }) {
  const many = steps.length > 3
  return (
    <ol className="dvr-steps">
      {steps.map((text, i) => {
        const state = i < at ? "done" : i === at ? "now" : "next"
        return (
          <li key={text} data-state={state} aria-current={state === "now" ? "step" : undefined} title={text} className={cn("dvr-step", many ? "h-10 gap-1.5 px-4" : "h-12 gap-2.5 px-6")}>
            <span aria-hidden className="dvr-step-fill" />
            <span className={cn("relative grid shrink-0 place-items-center font-display font-extrabold tabular-nums", many ? "text-[14px]" : "text-[17px]", state === "next" ? "text-white/35" : "text-white")}>{state === "done" ? <Check className={many ? "size-4" : "size-[18px]"} strokeWidth={3.4} /> : i + 1}</span>
            <span className={cn("relative truncate", many ? "text-[12px]" : "text-[13.5px]", state === "now" ? "font-bold text-white" : state === "done" ? "font-semibold text-white/90" : "text-white/45")}>{text}</span>
          </li>
        )
      })}
    </ol>
  )
}

export function PortFace({ p, on = false, className }: { p: Project; on?: boolean; className?: string }) {
  return (
    <span data-quiet={!on || undefined} style={{ "--dvr-corner": "10px" } as CSSProperties} className={cn("dvr-cut block", className ?? "size-full")}>
      <span className="dvr-cut-shape bg-[#170d22]" style={{ zIndex: 0 }}><PortArt p={p} className="absolute inset-0" avatar={false} fill /></span>
      <span aria-hidden className={cn("dvr-cut-frame", !on && "!bg-none !bg-white/25")} />
    </span>
  )
}

export function Grain({ cells, on }: { cells: number; on: boolean }) {
  return (
    <span aria-hidden className="grid size-9 gap-px" style={{ gridTemplateColumns: `repeat(${cells}, 1fr)` }}>
      {Array.from({ length: cells * cells }, (_, i) => {
        const [x, y] = [(i % cells) + 0.5 - cells / 2, Math.floor(i / cells) + 0.5 - cells / 2]
        return <span key={i} className={cn("transition-colors duration-300", Math.hypot(x, y) <= cells / 2 ? (on ? "bg-[#8fdc00]" : "bg-white/40 group-hover:bg-white/60") : "bg-white/[0.06]")} />
      })}
    </span>
  )
}

export function Weight({ level, on }: { level: number; on: boolean }) {
  return (
    <span aria-hidden className="flex shrink-0 items-end gap-[3px]">
      {[14, 22, 30].map((height, i) => <span key={height} style={{ height }} className={cn("dvr-heat w-[8px] transition-colors duration-300", i < level ? (on ? "bg-white" : "bg-white/45 group-hover:bg-white/75") : "bg-white/12")} />)}
    </span>
  )
}

const HEAT = 16

export function HeatBar({ share }: { share: number | null }) {
  const lit = share === null ? 3 : Math.max(1, Math.round(share * HEAT))
  return (
    <span aria-hidden className="flex h-9 items-stretch gap-[3px]">
      {Array.from({ length: HEAT }, (_, i) => {
        const hot = `color-mix(in oklab, #ffcf70, #ff4d3d ${Math.round((i / (HEAT - 1)) * 100)}%)`
        return (
          <span key={i} className="dvr-heat relative w-[9px] bg-white/[0.09]">
            <span style={{ background: hot, transitionDelay: share === null ? `${i * 26}ms` : undefined }} className={cn("absolute inset-0 transition-opacity duration-300", i < lit ? "opacity-100" : "opacity-0", share === null && "group-hover:opacity-100")} />
          </span>
        )
      })}
    </span>
  )
}

export interface Pick<T extends string> {
  id: T
  text: ReactNode
  label?: string
  icon?: ReactNode
  count?: number
}

export function Picks<T extends string>({ items, value, onPick, label, small = false, className }: { items: Pick<T>[]; value: T; onPick: (id: T) => void; label: string; small?: boolean; className?: string }) {
  return (
    <div role="group" aria-label={label} data-picks className={cn("dvr-steps", className)}>
      {items.map((x) => {
        const on = x.id === value
        return (
          <button key={x.id} type="button" aria-pressed={on} aria-label={x.label} data-state={on ? "now" : "next"} onClick={() => onPick(x.id)} className={cn("dvr-step", small ? "h-9 px-5 text-[12.5px]" : "h-11 px-6 text-[13.5px]", on ? "font-bold text-white" : "font-semibold text-white/60 hover:text-white")}>
            <span aria-hidden className="dvr-step-fill" />
            <span className="relative flex min-w-0 items-center gap-2">
              {x.icon}
              {x.text && <span className="truncate">{x.text}</span>}
              {x.count !== undefined && <span className={cn("font-display text-[12px] font-extrabold tabular-nums", on ? "text-white/80" : "text-white/35")}>{x.count}</span>}
            </span>
          </button>
        )
      })}
    </div>
  )
}

export const METAL = ["#f4cf6b", "#cfd6e3", "#d99a62"]

export function PodiumMark({ className }: { className?: string }) {
  return (
    <span aria-hidden className={cn("flex h-9 shrink-0 items-end gap-[3px]", className)}>
      {[[1, 24], [0, 36], [2, 17]].map(([metal, height]) => <span key={metal} style={{ height, background: `linear-gradient(180deg, ${METAL[metal]}, color-mix(in oklab, ${METAL[metal]}, #000 45%))` }} className="dvr-heat w-[13px]" />)}
    </span>
  )
}

const PLATE = { good: "bg-[#1d7a58] text-white", accent: "bg-[var(--dvr-accent)] text-[var(--dvr-on-accent)]", danger: "bg-[#b4263b] text-white" }

export function Plate({ tone, icon: Icon, children, className }: { tone: keyof typeof PLATE; icon?: LucideIcon; children: ReactNode; className?: string }) {
  return (
    <span className={cn("dvr-snip inline-flex h-7 shrink-0 items-center gap-1.5 px-3 text-[12px] font-bold", PLATE[tone], className)}>
      {Icon && <Icon aria-hidden className="size-3.5" />}
      {children}
    </span>
  )
}

export function AddMark({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 40 32" aria-hidden className={cn("h-9 w-[45px] shrink-0 rtl:-scale-x-100", className)}>
      <path d="M12 1.5H33L38.5 7V24" fill="none" stroke="currentColor" strokeOpacity="0.35" strokeWidth="1.6" />
      <path d="M8 7H26L32 13V31H8L2 25V13Z" className="fill-[var(--dvr-accent)]" />
      <path d="M17 13V25M11 19H23" stroke="#fff" strokeWidth="3.2" />
    </svg>
  )
}
