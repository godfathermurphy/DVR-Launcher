import { relativeTime } from "@/features/library/activity-feed"
import { useEffect, useMemo, useState } from "react"
import { create } from "zustand"
import { motion } from "motion/react"
import { Activity, Download, Gamepad2, Gpu, Info, ShieldAlert, ShieldCheck, Star, Timer, Trophy, Zap } from "lucide-react"
import { useLocale, useT } from "@/i18n"
import { act } from "@/lib/api"
import { allProjects, run, useStore } from "@/lib/store"
import type { BoardRow, Leaderboard as Board } from "@/lib/types"
import { cn } from "@/lib/utils"
import { PortArt } from "./art"
import { BrandChip, BrandMark, brandOf, shortChip, type Brand } from "./brands"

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

type Tab = "yours" | "NVIDIA" | "AMD" | "Intel"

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

const MEDAL = ["text-[#f4cf6b]", "text-[#cfd6e3]", "text-[#d99a62]"]

function compact(n: number, locale: string) {
  return new Intl.NumberFormat(locale, { notation: "compact", maximumFractionDigits: 1 }).format(n)
}

function Stat({ icon: Icon, text, tone }: { icon: typeof Zap; text: string; tone?: "good" | "warn" | "bad" }) {
  return (
    <span className={cn("inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[11.5px]", tone === "good" ? "bg-[#35d49a]/10 text-[#8fe9c5]" : tone === "warn" ? "bg-[#f2b33d]/12 text-[#f6cf7f]" : tone === "bad" ? "bg-[#ff5f6d]/12 text-[#ff9aa4]" : "bg-white/[0.05] text-fg-2")}>
      <Icon className="size-3 shrink-0" aria-hidden />
      <bdi>{text}</bdi>
    </span>
  )
}

function Row({ r, i, onOpen, source = "mix", percent, value }: { r: BoardRow; i: number; onOpen?: (repo: string) => void; source?: BoardSource; percent: number; value: number }) {
  const t = useT()
  const locale = useLocale()
  const p = useStore((s) => (s.snap ? allProjects(s.snap).find((x) => x.repo === r.repo) ?? null : null))
  const crashTone = r.crashes_per_hour === null ? undefined : r.crashes_per_hour < 0.5 ? "good" : r.crashes_per_hour < 1 ? "warn" : "bad"
  return (
    <motion.button
      type="button"
      initial={{ opacity: 0, y: 6 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ delay: Math.min(i, 10) * 0.03 }}
      onClick={() => (onOpen ? onOpen(r.repo) : void run({ type: "select", repo: r.repo }))}
      className={cn("group grid w-full grid-cols-[44px_64px_1fr_150px] items-center gap-3 rounded-2xl border px-3 py-2.5 text-start transition", i === 0 ? "border-[rgb(var(--dvr-accent-rgb)/0.45)] bg-[rgb(var(--dvr-accent-rgb)/0.08)]" : "border-white/[0.06] bg-white/[0.02] hover:border-white/[0.14]", !r.fits && "opacity-70")}
    >
      <span className={cn("text-center font-display text-[22px] font-extrabold tabular-nums", MEDAL[i] ?? "text-fg-3")}>{i + 1}</span>
      <div className="relative h-11 w-16 overflow-hidden rounded-lg bg-white/[0.04]">{p && <PortArt p={p} className="absolute inset-0" avatar={false} fill />}</div>
      <div className="min-w-0">
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate text-[14.5px] font-semibold"><bdi>{r.name}</bdi></span>
          {r.made_for.map((g) => <BrandChip key={g} text={g} className="h-5 shrink-0 rounded px-1.5 text-[11px] font-semibold text-fg-2 [&_svg]:h-3" />)}
          {r.installed && <span className="shrink-0 rounded bg-[#35d49a]/12 px-1.5 py-0.5 text-[10.5px] text-[#8fe9c5]">{t("dvr.board.installed")}</span>}
        </div>
        <div className="mt-1.5 flex flex-wrap gap-1.5">
          {r.lab !== null && <Stat icon={Trophy} tone="good" text={t("dvr.board.labScore", { n: `\u2066${r.lab}/100\u2069` })} />}
          {r.works !== null && <Stat icon={ShieldCheck} text={t("dvr.board.works", { n: r.works })} />}
          {r.downloads ? <Stat icon={Download} text={t("dvr.board.downloads", { n: compact(r.downloads, locale) })} /> : null}
          {r.stars && source === "stars" ? <Stat icon={Star} text={t("dvr.board.starsN", { n: compact(r.stars, locale) })} /> : null}
          {r.pcs > 0 && <Stat icon={Gamepad2} text={t("dvr.board.pcs", { n: r.pcs })} />}
          {r.hours > 0 && <Stat icon={Timer} text={t("dvr.board.hours", { n: r.hours })} />}
          {r.fps_yours !== null ? <Stat icon={Zap} tone="good" text={t("dvr.board.fpsYours", { n: Math.round(r.fps_yours) })} /> : r.fps !== null ? <Stat icon={Zap} text={t("dvr.board.fps", { n: Math.round(r.fps) })} /> : null}
          {r.story !== null && <Stat icon={Activity} text={t("dvr.board.story", { n: r.story })} />}
          {r.crashes_per_hour !== null && (r.crashes_per_hour < 0.5 ? <Stat icon={ShieldCheck} tone="good" text={t("dvr.board.stable")} /> : <Stat icon={ShieldAlert} tone={crashTone} text={t("dvr.board.crash", { n: r.crashes_per_hour })} />)}
          {r.verified && <Stat icon={ShieldCheck} tone="good" text={t("dvr.board.verified")} />}
          {!r.fits && <Stat icon={Gpu} tone="warn" text={t("dvr.board.otherCard")} />}
          {r.taken_down && <Stat icon={ShieldAlert} tone="bad" text={t("dvr.board.takenDown")} />}
          {r.notes.includes("retired") && <Stat icon={Info} tone="warn" text={t("dvr.board.retired")} />}
          {r.notes.includes("no_reports") && r.downloads === null && <Stat icon={Info} text={t("dvr.board.noReports")} />}
        </div>
      </div>
      <div className="flex flex-col items-end gap-1.5">
        <span className="font-display text-[20px] font-extrabold tabular-nums" dir="ltr">{source === "mix" ? `${percent}%` : source === "lab" ? `${value}/100` : source === "bench" || source === "tracker" ? `${Math.round(value)} fps` : compact(value, locale)}</span>
        <span className="h-1.5 w-full overflow-hidden rounded-full bg-white/[0.07]">
          <motion.span initial={{ width: 0 }} animate={{ width: `${percent}%` }} transition={{ duration: 0.6, delay: Math.min(i, 10) * 0.03 }} className={cn("block h-full rounded-full", i === 0 ? "bg-[var(--dvr-accent)]" : "bg-white/40")} />
        </span>
      </div>
    </motion.button>
  )
}

export function topForYou(board: Board | null, n: number) {
  return board ? board.yours.rows.filter((r) => r.fits && !r.taken_down).slice(0, n) : []
}

export type BoardTab = "yours" | "NVIDIA" | "AMD" | "Intel"

export function Leaderboard({ limit = 10, onOpen, onTab }: { limit?: number; onOpen?: (repo: string) => void; onTab?: (tab: BoardTab) => void }) {
  const t = useT()
  const { data, loading } = useLeaderboard()
  const [tab, setTab] = useState<Tab>("yours")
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
  const tabs: Tab[] = ["yours", "NVIDIA", "AMD", "Intel"]
  return (
    <section className="rounded-[22px] border border-white/[0.07] bg-white/[0.025] p-5">
      <div className="flex flex-wrap items-start gap-3">
        <div className="grid size-10 place-items-center rounded-xl bg-[rgb(var(--dvr-accent-rgb)/0.16)] text-[var(--dvr-accent-text)]"><Trophy className="size-5" /></div>
        <div className="min-w-0 flex-1">
          <h2 className="font-display text-[20px] font-extrabold leading-tight">{t("dvr.board.title")}</h2>
          <p className="mt-1 max-w-[720px] text-[12.5px] leading-relaxed text-fg-3">{t("dvr.board.lead")}</p>
        </div>
        <button type="button" onClick={() => setHow((h) => !h)} className="flex h-8 items-center gap-1.5 rounded-lg px-2.5 text-[12px] text-fg-3 hover:bg-white/[0.06] hover:text-fg"><Info className="size-3.5" />{t("dvr.board.how")}</button>
      </div>
      {how && <p className="mt-3 rounded-xl bg-white/[0.03] p-3 text-[12.5px] leading-relaxed text-fg-2">{t("dvr.board.howText")} {t("dvr.board.sources")}</p>}
      <div className="mt-4 flex flex-wrap items-center gap-1.5">
        {tabs.map((x) => {
          const brand: Brand | null = x === "yours" ? null : (x.toLowerCase() as Brand)
          return (
            <button key={x} type="button" onClick={() => { setTab(x); onTab?.(x) }} className={cn("flex h-9 items-center gap-2 rounded-lg px-3 text-[13px] transition", tab === x ? "bg-white/[0.12] text-fg" : "text-fg-3 hover:text-fg")}>
              {brand ? <BrandMark brand={brand} className="text-[15px]" /> : yourMaker ? <BrandMark brand={yourMaker} className="text-[15px]" /> : <Gpu className="size-4" />}
              {x === "yours" ? (data?.card ? t("dvr.board.yoursCard", { card: shortChip(data.card) ?? data.card }) : t("dvr.board.yours")) : <span dir="ltr">{x}</span>}
            </button>
          )
        })}
        {(data?.refreshed || data?.generated) && <span className="ms-auto text-[11.5px] text-fg-4">{t("dvr.board.updated", { date: (data.refreshed ? relativeTime(new Date(data.refreshed).toISOString()) : null) ?? data.generated ?? "" })}</span>}
      </div>
      <div className="mt-3 flex flex-wrap items-center gap-1.5" role="group" aria-label={t("dvr.board.source")}>
        <span className="me-1 text-[12px] text-fg-4">{t("dvr.board.source")}</span>
        {SOURCES.map((x) => (
          <button key={x} type="button" aria-pressed={source === x} onClick={() => setSource(x)} className={cn("h-8 rounded-lg border px-3 text-[12.5px] transition", source === x ? "border-[rgb(var(--dvr-accent-rgb)/0.55)] bg-[rgb(var(--dvr-accent-rgb)/0.14)] text-fg" : "border-white/[0.08] text-fg-3 hover:border-white/[0.16] hover:text-fg")}>
            <bdi>{t(`dvr.board.${SOURCE_NAME[x]}`)}</bdi>
          </button>
        ))}
      </div>
      <div className="mt-3 space-y-2">
        {!data && loading ? (
          <p className="py-8 text-center text-[13px] text-fg-3">{t("dvr.board.loading")}</p>
        ) : rows.length === 0 ? (
          <p className="py-8 text-center text-[13px] text-fg-3">{t("dvr.board.empty")}</p>
        ) : (
          rows.map((x, i) => <Row key={`${tab}-${source}-${x.r.repo}`} r={x.r} i={i} onOpen={onOpen} source={source} percent={x.percent} value={x.value} />)
        )}
      </div>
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
