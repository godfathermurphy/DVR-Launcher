import { useId, useState, type CSSProperties, type ReactNode } from "react"
import { cn } from "@/lib/utils"

const OUT = "M0 0H41L52 11V52H11L0 41Z"
const IN = "M1.5 1.5H40.4L50.5 11.6V50.5H11.6L1.5 40.4Z"
const LINE = "M5 5H38.6L47 13.4V47H13.4L5 38.6Z"

const FOLDS: [string, number][] = [
  ["M20.89 23.39L12.7 31.58L18.1 33.82L24.71 27.21Z", 58],
  ["M12.7 31.58L12.7 36.32L18.1 34.08L18.1 33.82Z", 18],
  ["M12.7 36.32L18.78 42.4L21.02 37L18.1 34.08Z", 38],
  ["M18.78 42.4L38.6 42.4L38.6 37L21.02 37Z", 100],
  ["M23.92 22.6L21.68 28L24.71 27.21L20.4 23.9Z", 24],
  ["M23.08 10.7L15.7 18.08L21.1 20.32L25.32 16.1Z", 70],
  ["M15.7 18.08L15.7 22.02L21.1 19.78L21.1 20.32Z", 26],
  ["M15.7 22.02L21.68 28L23.92 22.6L21.1 19.78Z", 48],
  ["M21.68 28L31.2 28L31.2 22.6L23.92 22.6Z", 100],
  ["M36.5 10.7L23.08 10.7L25.32 16.1L36.5 16.1Z", 100],
]

const shade = (white: number): CSSProperties => ({ fill: `color-mix(in oklab, var(--dvr-accent, #9d06fb), #fff ${white}%)` })

function Plate({ id, children }: { id: string; children: ReactNode }) {
  return (
    <svg viewBox="0 0 52 52" aria-hidden className="absolute inset-0 size-full">
      <defs>
        <linearGradient id={`${id}e`} x1="1" y1="0" x2="0" y2="1">
          <stop offset="0" style={{ stopColor: "var(--dvr-accent, #9d06fb)" }} />
          <stop offset="0.55" style={{ stopColor: "color-mix(in oklab, var(--dvr-accent, #9d06fb), #fff 40%)" }} />
          <stop offset="1" style={{ stopColor: "color-mix(in oklab, var(--dvr-accent, #9d06fb), #fff 84%)" }} />
        </linearGradient>
        <linearGradient id={`${id}g`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" style={{ stopColor: "color-mix(in oklab, var(--dvr-ground, #0b0710), var(--dvr-accent, #9d06fb) 26%)" }} />
          <stop offset="1" style={{ stopColor: "color-mix(in oklab, var(--dvr-ground, #0b0710), var(--dvr-accent, #9d06fb) 6%)" }} />
        </linearGradient>
        <clipPath id={`${id}c`}><path d={IN} /></clipPath>
      </defs>
      <path d={OUT} fill={`url(#${id}e)`} />
      <path d={IN} fill={`url(#${id}g)`} />
      {children}
    </svg>
  )
}

function Light({ strong = false }: { strong?: boolean }) {
  return (
    <>
      <path fill="#fff" fillOpacity={strong ? 0.13 : 0.055} d="M1.5 1.5H30L1.5 30Z" />
      <path fill="#fff" fillOpacity={strong ? 0.07 : 0.035} d="M37 1.5H40.4L50.5 11.6V14L14 50.5H11.6L6 44.9V32.5Z" />
    </>
  )
}

export function ArabicEmblem({ className }: { className?: string }) {
  const id = useId()
  return (
    <span aria-hidden className={cn("relative block size-[52px] shrink-0", className)}>
      <Plate id={id}>
        <Light />
        <path d={LINE} fill="none" strokeWidth="0.7" style={{ stroke: "color-mix(in oklab, var(--dvr-accent, #9d06fb), #fff 50%)" }} strokeOpacity="0.4" />
        {FOLDS.map(([d, white]) => <path key={d} d={d} style={shade(white)} />)}
      </Plate>
    </span>
  )
}

export function ModTile({ src, icon, className }: { src?: string | null; icon: ReactNode; className?: string }) {
  const id = useId()
  const [bad, setBad] = useState<string | null>(null)
  const picture = src && bad !== src ? src : null
  return (
    <span aria-hidden className={cn("relative block size-[52px] shrink-0", className)}>
      <Plate id={id}>
        {picture && <image href={picture} x="1.5" y="1.5" width="49" height="49" preserveAspectRatio="xMidYMid slice" clipPath={`url(#${id}c)`} onError={() => setBad(picture)} />}
        {picture && <path d={IN} fill="none" stroke="#0b0710" strokeOpacity="0.55" strokeWidth="1.6" />}
        <Light strong={!!picture} />
        <path d={LINE} fill="none" strokeWidth="0.7" stroke="#fff" strokeOpacity={picture ? 0.34 : 0.16} />
      </Plate>
      {!picture && <span className="absolute inset-0 grid place-items-center text-white [&>svg]:size-[22px]">{icon}</span>}
    </span>
  )
}
