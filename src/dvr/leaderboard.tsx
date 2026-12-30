import { relativeTime } from "@/features/library/activity-feed"
import { type CSSProperties, useEffect, useMemo, useState } from "react"
import { create } from "zustand"
import { motion } from "motion/react"
import { Activity, BadgeCheck, Download, Gamepad2, Gpu, Info, type LucideIcon, ShieldAlert, ShieldCheck, Star, Timer, Trophy, Zap } from "lucide-react"
import { useLocale, useT } from "@/i18n"
import { act } from "@/lib/api"
import { allProjects, run, useStore } from "@/lib/store"
import type { BoardRow, Leaderboard as Board } from "@/lib/types"
import { cn } from "@/lib/utils"
import { BrandBadge, BrandChip, BrandMark, brandOf, shortChip, type Brand } from "./brands"
import { METAL, type Pick, Picks, Plate, PodiumMark, PortFace } from "./pictos"

const useBoard = create<{ data: Board | null; loading: boolean }>(() => ({ data: null, loading: false }))
let timer: ReturnType<typeof setTimeout> | undefined

export async function refreshBoard(attempt = 0) {
  useBoard.setState({ loading: true })
  clearTimeout(timer)
  const late = new Promise<null>((resolve) => setTimeout(() => resolve(null), attempt === 0 ? 5000 : 12000))
  try {
    const data = await Promise.race([act<Board>({ type: "leaderboard" }), late])
    if (!data) {
      useBoard.setState({ loading: false })
      if (attempt < 5) timer = setTimeout(() => void refreshBoard(attempt + 1), 1500)
      return
    }
    useBoard.setState({ data, loading: false })
    if (data.fetching) timer = setTimeout(() => void refreshBoard(), 8000)
  } catch {
    useBoard.setState({ loading: false })
    if (attempt < 5) timer = setTimeout(() => void refreshBoard(attempt + 1), 3000)
  }
}

let ticking = false

export function useLeaderboard() {
  const state = useBoard()
  useEffect(() => {
    if (ticking) return
    ticking = true
    setInterval(() => {
      if (!useBoard.getState().loading) void refreshBoard()
    }, 5 * 60 * 1000)
  }, [])
  const listed = useStore((s) => s.snap?.list.items.length ?? 0)
  useEffect(() => {
    if (listed > 0 && !useBoard.getState().loading) void refreshBoard()
  }, [listed])
  return state
}

export type BoardSource = "mix" | "lab" | "bench" | "downloads" | "stars" | "tracker"

const SOURCES: BoardSource[] = ["mix", "lab", "bench", "downloads", "stars", "tracker"]
const SOURCE_KEY = "dvrlauncher.board.source"
const SOURCE_NAME = { mix: "srcMix", lab: "srcLab", bench: "srcBench", downloads: "srcDownloads", stars: "srcStars", tracker: "srcTracker" } as const

function savedSource(): BoardSource {
  const v = localStorage.getItem(SOURCE_KEY)
  return SOURCES.find((x) => x === v) ?? "mix"
}

function metric(r: BoardRow, source: BoardSource): number | null {
  switch (source) {
    case "lab": return r.lab
    case "bench": return (r.bench_pcs ?? 0) > 0 ? r.bench_fps ?? 0 : null
    case "downloads": return r.downloads || null
    case "stars": return r.stars || null
    case "tracker": return r.listed_fps ?? null
    default: return r.percent
  }
}

function bySource(list: BoardRow[], source: BoardSource): { r: BoardRow; percent: number; value: number }[] {
  if (source === "mix") return list.map((r) => ({ r, percent: r.percent, value: r.percent }))
  const picked = list.flatMap((r) => {
    const v = metric(r, source)
    return v === null ? [] : [{ r, value: v }]
  })
  picked.sort((a, b) => b.value - a.value || (b.r.bench_pcs ?? 0) - (a.r.bench_pcs ?? 0) || a.r.name.localeCompare(b.r.name))
  const best = picked[0]?.value || 1
  return picked.map((x) => ({ ...x, percent: Math.round(Math.max(0, Math.min(100, (x.value / best) * 100))) }))
}

function compact(n: number, locale: string) {
  return new Intl.NumberFormat(locale, { notation: "compact", maximumFractionDigits: 1 }).format(n)
}

type Tone = "good" | "warn" | "bad"

interface Fact {
  icon: LucideIcon
  text: string
  tone?: Tone
}

const TONE: Record<Tone, string> = { good: "text-[#8fe9c5]", warn: "text-[#f6cf7f]", bad: "text-[#ff9aa4]" }

function factsOf(r: BoardRow, t: ReturnType<typeof useT>, locale: string, source: BoardSource): Fact[] {
  const facts: (Fact | false | null)[] = [
    r.fps_yours !== null ? { icon: Zap, tone: "good", text: t("dvr.board.fpsYours", { n: Math.round(r.fps_yours) }) } : r.fps !== null && { icon: Zap, text: t("dvr.board.fps", { n: Math.round(r.fps) }) },
    r.works !== null && { icon: ShieldCheck, text: t("dvr.board.works", { n: r.works }) },
    r.story !== null && { icon: Activity, text: t("dvr.board.story", { n: r.story }) },
    r.crashes_per_hour !== null && (r.crashes_per_hour < 0.5 ? { icon: ShieldCheck, tone: "good", text: t("dvr.board.stable") } : { icon: ShieldAlert, tone: r.crashes_per_hour < 1 ? "warn" : "bad", text: t("dvr.board.crash", { n: r.crashes_per_hour }) }),
    r.lab !== null && { icon: Trophy, text: t("dvr.board.labScore", { n: `\u2066${r.lab}/100\u2069` }) },
    r.pcs > 0 && { icon: Gamepad2, text: t("dvr.board.pcs", { n: r.pcs }) },
    r.hours > 0 && { icon: Timer, text: t("dvr.board.hours", { n: r.hours }) },
    !!r.downloads && { icon: Download, text: t("dvr.board.downloads", { n: compact(r.downloads, locale) }) },
    !!r.stars && source === "stars" && { icon: Star, text: t("dvr.board.starsN", { n: compact(r.stars, locale) }) },
    r.verified && { icon: BadgeCheck, tone: "good", text: t("dvr.board.verified") },
    !r.fits && { icon: Gpu, tone: "warn", text: t("dvr.board.otherCard") },
    r.taken_down && { icon: ShieldAlert, tone: "bad", text: t("dvr.board.takenDown") },
    r.notes.includes("retired") && { icon: Info, tone: "warn", text: t("dvr.board.retired") },
    r.notes.includes("no_reports") && r.downloads === null && { icon: Info, text: t("dvr.board.noReports") },
  ]
  return facts.filter((x): x is Fact => !!x)
}

function Facts({ list, className }: { list: Fact[]; className?: string }) {
  return (
    <span className={className}>
      {list.map(({ icon: Icon, text, tone }) => (
        <span key={text} className={cn("flex min-w-0 items-center gap-1.5 text-[12.5px]", tone ? TONE[tone] : "text-fg-2")}>
          <Icon className={cn("size-3.5 shrink-0", !tone && "text-fg-4")} aria-hidden />
          <bdi className="truncate">{text}</bdi>
        </span>
      ))}
    </span>
  )
}

interface Place {
  r: BoardRow
  i: number
  percent: number
  value: number
  source: BoardSource
  onOpen?: (repo: string) => void
}

function usePlace({ r, source, value, percent, onOpen }: Place) {
  const t = useT()
  const locale = useLocale()
  const p = useStore((s) => (s.snap ? allProjects(s.snap).find((x) => x.repo === r.repo) ?? null : null))
  return {
    t,
    p,
    facts: factsOf(r, t, locale, source),
    score: source === "mix" ? `${percent}%` : source === "lab" ? `${value}/100` : source === "bench" || source === "tracker" ? `${Math.round(value)} fps` : compact(value, locale),
    open: () => (onOpen ? onOpen(r.repo) : void run({ type: "select", repo: r.repo })),
  }
}

function Bar({ percent, i, metal, className }: { percent: number; i: number; metal?: string; className?: string }) {
  return (
    <span aria-hidden className={cn("block h-[7px] w-full bg-white/[0.08]", className)}>
      <motion.span initial={{ width: 0 }} animate={{ width: `${percent}%` }} transition={{ duration: 0.7, delay: Math.min(i, 8) * 0.05, ease: [0.23, 1, 0.32, 1] }} style={metal ? { background: metal } : undefined} className="dvr-tally block h-full" />
    </span>
  )
}

function Podium(place: Place) {
  const { r, i, percent } = place
  const { t, p, facts, score, open } = usePlace(place)
  const metal = METAL[i]
  const first = i === 0
  const style = { "--dvr-corner": "20px", "--dvr-deep": metal, "--dvr-mid": metal, "--dvr-lit": `color-mix(in oklab, ${metal}, #fff 30%)` } as CSSProperties
  return (
    <motion.button type="button" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.4, delay: i * 0.08 }} onClick={open} data-compact data-quiet style={style} className={cn("dvr-cut group flex min-w-0 flex-col p-5 text-start", first && "max-[1239px]:col-span-2")}>
      <span aria-hidden className="dvr-cut-core" style={{ background: `linear-gradient(180deg, color-mix(in oklab, #120b1a, ${metal} 17%), #120b1a 78%)` }} />
      <span className="flex w-full items-start gap-4">
        <span className={cn("shrink-0", first ? "size-[84px]" : "size-16")}>{p && <PortFace p={p} on className="size-full" />}</span>
        <span className="min-w-0 flex-1 pt-0.5">
          <span className={cn("block truncate font-display font-extrabold leading-tight text-white", first ? "text-[24px]" : "text-[18px]")}><bdi>{r.name}</bdi></span>
          <span className="mt-2 flex flex-wrap items-center gap-1.5">
            {r.made_for.map((g) => <BrandBadge key={g} text={g} small />)}
            {r.installed && <Plate tone="good">{t("dvr.board.installed")}</Plate>}
          </span>
        </span>
        <span aria-label={String(i + 1)} style={{ color: metal }} className={cn("shrink-0 font-display leading-[0.8] font-black italic tabular-nums", first ? "text-[76px]" : "text-[54px]")}>{i + 1}</span>
      </span>
      <span className="mt-5 flex w-full items-center gap-4">
        <span dir="ltr" className={cn("shrink-0 font-display font-extrabold tabular-nums text-white", first ? "text-[30px]" : "text-[22px]")}>{score}</span>
        <Bar percent={percent} i={i} metal={metal} />
      </span>
      <Facts list={facts} className={cn("mt-4 grid w-full gap-x-5 gap-y-2", first ? "grid-cols-2" : "grid-cols-1")} />
      <span aria-hidden className="dvr-cut-frame" />
    </motion.button>
  )
}

function Row(place: Place) {
  const { r, i, percent } = place
  const { t, p, facts, score, open } = usePlace(place)
  return (
    <motion.button type="button" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.3, delay: Math.min(i, 8) * 0.05 }} onClick={open} data-compact data-quiet style={{ "--dvr-corner": "14px" } as CSSProperties} className="dvr-cut group grid w-full grid-cols-[34px_52px_minmax(0,1fr)_150px] items-center gap-4 px-5 py-3 text-start">
      <span aria-hidden className="dvr-cut-core transition-colors duration-300 group-hover:!bg-[color-mix(in_oklab,var(--dvr-ground,#0b0710),var(--dvr-accent,#9d06fb)_14%)]" />
      <span className="text-center font-display text-[24px] font-black italic tabular-nums text-white/45">{i + 1}</span>
      <span className="size-[52px]">{p && <PortFace p={p} className="size-full" />}</span>
      <span className="min-w-0">
        <span className="flex min-w-0 items-center gap-2.5">
          <span className="truncate font-display text-[16px] font-extrabold text-white"><bdi>{r.name}</bdi></span>
          {r.made_for.map((g) => <BrandChip key={g} text={g} className="shrink-0 text-[12px] font-bold text-fg-2" />)}
          {r.installed && <Plate tone="good" className="h-6 px-2.5 text-[11px]">{t("dvr.board.installed")}</Plate>}
        </span>
        <Facts list={facts} className="mt-1.5 flex flex-wrap gap-x-4 gap-y-1" />
      </span>
      <span className="flex flex-col items-end gap-2">
        <span dir="ltr" className="font-display text-[18px] font-extrabold tabular-nums text-white">{score}</span>
        <Bar percent={percent} i={i} />
      </span>
      <span aria-hidden className="dvr-cut-frame !bg-none !bg-white/20 group-hover:!bg-[var(--dvr-accent)]" />
    </motion.button>
  )
}

export function topForYou(board: Board | null, n: number) {
  return board ? board.yours.rows.filter((r) => r.fits && !r.taken_down).slice(0, n) : []
}

export type BoardTab = "yours" | "NVIDIA" | "AMD" | "Intel"

export function Leaderboard({ limit = 10, tab, onOpen, onTab }: { limit?: number; tab: BoardTab; onOpen?: (repo: string) => void; onTab: (tab: BoardTab) => void }) {
  const t = useT()
  const { data, loading } = useLeaderboard()
  const [how, setHow] = useState(false)
  const [source, setSourceState] = useState<BoardSource>(savedSource)
  const setSource = (v: BoardSource) => {
    setSourceState(v)
    localStorage.setItem(SOURCE_KEY, v)
  }
  const yourMaker = useStore((s) => brandOf(s.snap?.system?.gpus[0]?.name ?? s.snap?.system?.gpus[0]?.vendor))
  const rows = useMemo(() => {
    if (!data) return []
    const b = tab === "yours" ? data.yours : data.boards.find((x) => x.vendor === tab)
    return bySource((b?.rows ?? []).filter((r) => r.fits), source).slice(0, limit)
  }, [data, tab, limit, source])
  const tabs: Pick<BoardTab>[] = (["yours", "NVIDIA", "AMD", "Intel"] as const).map((id) => {
    const brand = id === "yours" ? yourMaker : (id.toLowerCase() as Brand)
    return {
      id,
      label: id === "yours" ? undefined : id,
      icon: brand ? <BrandMark brand={brand} className={brand === "amd" ? "h-[12px]" : "h-[15px]"} /> : <Gpu className="size-4" />,
      text: id === "yours" ? (data?.card ? t("dvr.board.yoursCard", { card: shortChip(data.card) ?? data.card }) : t("dvr.board.yours")) : id === "NVIDIA" ? "NVIDIA" : null,
    }
  })
  const places = rows.map((x, i): Place => ({ ...x, i, source, onOpen }))
  const top = places.slice(0, 3)
  const updated = data?.refreshed || data?.generated ? t("dvr.board.updated", { date: (data.refreshed ? relativeTime(new Date(data.refreshed).toISOString()) : null) ?? data.generated ?? "" }) : null
  return (
    <section>
      <div className="flex flex-wrap items-center gap-x-4 gap-y-3">
        <PodiumMark />
        <div className="min-w-0 flex-1">
          <h2 className="font-display text-[24px] leading-tight font-extrabold">{t("dvr.board.title")}</h2>
          {updated && <p className="mt-0.5 text-[12px] text-fg-4">{updated}</p>}
        </div>
        <Picks label={t("dvr.board.title")} items={tabs} value={tab} onPick={onTab} />
      </div>
      <div className="mt-4 flex flex-wrap items-center gap-x-3 gap-y-2">
        <Picks small label={t("dvr.board.source")} items={SOURCES.map((id) => ({ id, text: <bdi>{t(`dvr.board.${SOURCE_NAME[id]}`)}</bdi> }))} value={source} onPick={setSource} />
        <button type="button" aria-expanded={how} onClick={() => setHow((h) => !h)} className={cn("dvr-snip ms-auto flex h-9 items-center gap-1.5 px-3.5 text-[12.5px] transition-colors", how ? "bg-white/[0.1] text-fg" : "text-fg-3 hover:bg-white/[0.07] hover:text-fg")}><Info aria-hidden className="size-4" />{t("dvr.board.how")}</button>
      </div>
      {how && <p className="dvr-snip mt-3 bg-white/[0.05] px-5 py-4 text-[13px] leading-relaxed text-fg-2">{t("dvr.board.lead")} {t("dvr.board.howText")} {t("dvr.board.sources")}</p>}
      {places.length === 0 ? (
        <p className={cn("grid place-items-center text-center text-[13.5px] text-fg-3", !data && loading ? "min-h-[420px]" : "py-14")}>{t(!data && loading ? "dvr.board.loading" : "dvr.board.empty")}</p>
      ) : (
        <>
          <div className={cn("mt-4 grid gap-3.5", top.length === 1 ? "grid-cols-1" : top.length === 2 ? "grid-cols-2" : "grid-cols-2 min-[1240px]:grid-cols-[1.35fr_1fr_1fr]")}>
            {top.map((x) => <Podium key={`${tab}-${source}-${x.r.repo}`} {...x} />)}
          </div>
          {places.length > 3 && <div className="mt-3.5 space-y-2.5">{places.slice(3).map((x) => <Row key={`${tab}-${source}-${x.r.repo}`} {...x} />)}</div>}
        </>
      )}
    </section>
  )
}

export function useTopForYou(n: number) {
  const { data } = useLeaderboard()
  return useMemo(() => topForYou(data, n).map((r) => r.repo), [data, n])
}

export function useBoardPercent() {
  const { data } = useLeaderboard()
  return useMemo(() => new Map((data?.yours.rows ?? []).map((r) => [r.repo, r.percent] as const)), [data])
}

export function useBoardFps(repo: string) {
  const { data } = useLeaderboard()
  return useMemo(() => {
    const row = data?.yours.rows.find((r) => r.repo === repo)
    return row?.fps_yours ?? row?.fps ?? null
  }, [data, repo])
}
