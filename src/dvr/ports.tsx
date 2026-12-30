import { matchesPort } from "./port-search"
import { type CSSProperties, useEffect, useMemo, useRef, useState } from "react"
import { Leaderboard, useBoardPercent } from "./leaderboard"
import { create } from "zustand"
import { useShallow } from "zustand/react/shallow"
import { motion } from "motion/react"
import { ArrowBigUpDash, ArrowLeft, Check, ExternalLink, Gauge, HardDriveDownload, Plus, Search, Star, Trophy } from "lucide-react"
import { useT } from "@/i18n"
import { openLink } from "@/lib/api"
import { matchesCard } from "@/lib/compat"
import { allProjects, run, useStore } from "@/lib/store"
import type { Project } from "@/lib/types"
import { BrandBadge, BrandMark, brandOf, GitHubMark, isGitHub } from "./brands"
import { cn } from "@/lib/utils"
import { Select } from "./parts"
import { PortArt } from "./art"
import { AddMark, Picks, Plate } from "./pictos"
import { ActButton } from "./play-button"
import { allParts, PartState, partsFor, useRuntimes } from "./runtimes"
import { Details, Hero } from "./home"
import type { DvrScreen } from "./shell"

type Filter = "all" | "fits" | "installed" | "updates"
type Card = "all" | "NVIDIA" | "AMD" | "Intel"
const CARD_LIST: Card[] = ["NVIDIA", "AMD", "Intel"]

function madeFor(p: Project, card: Card) {
  return card === "all" || p.gpu.some((g) => g.toLowerCase().includes(card.toLowerCase()))
}
type Sort = "best" | "stars" | "fps" | "name"


export function MadeFor({ text, makers }: { text: string; makers: string[] }) {
  const [before, after = ""] = text.split("\u0000")
  return (
    <>
      {before}
      <span className="inline-flex items-center gap-1.5">
        {makers.map((m) => {
          const brand = brandOf(m)
          return brand ? <BrandMark key={m} brand={brand} /> : <bdi key={m}>{m}</bdi>
        })}
      </span>
      {after}
    </>
  )
}

function PortCard({ p, current, percent, onOpen }: { p: Project; current: boolean; percent?: number; onOpen: () => void }) {
  const t = useT()
  const system = useStore((s) => s.snap?.system ?? null)
  const fit = matchesCard(p, system)
  return (
    <button type="button" onClick={onOpen} aria-current={current || undefined} data-quiet={!current || undefined} style={{ "--dvr-corner": "20px" } as CSSProperties} className="dvr-cut group aspect-[16/10.5] min-w-0 text-start">
      <span className="dvr-cut-shape" style={{ zIndex: 0 }}>
        <PortArt p={p} className="absolute inset-0 transition-transform duration-500 group-hover:scale-[1.05]" avatar={false} />
      </span>
      <span className="absolute inset-x-0 top-0 z-[1] flex flex-wrap justify-end gap-1.5 p-3.5">{p.gpu.map((g) => <BrandBadge key={g} text={g} fits={fit} small />)}</span>
      <span className="absolute inset-x-0 bottom-0 z-[1] block px-5 pb-4">
        {(p.installed || p.update || p.listing.nuked) && (
          <span className="mb-2 flex flex-wrap gap-1.5">
            {p.installed && <Plate tone="good" icon={HardDriveDownload}>{t("dvr.ports.installed")}</Plate>}
            {p.update && <Plate tone="accent" icon={ArrowBigUpDash}>{t("dvr.ports.updateReady")}</Plate>}
            {p.listing.nuked && <Plate tone="danger">{t("dvr.ports.removed")}</Plate>}
          </span>
        )}
        <span className="block truncate font-display text-[20px] leading-tight font-extrabold text-white"><bdi>{p.name}</bdi></span>
        <span className="mt-1.5 flex items-center gap-3.5 text-[12.5px] text-fg-2">
          <span className="min-w-0 flex-1 truncate"><bdi>{p.owner ?? p.repo}</bdi></span>
          {percent !== undefined && <span className="inline-flex shrink-0 items-center gap-1 font-bold text-[#f4cf6b]" title={t("dvr.board.sortBest")} dir="ltr"><Trophy aria-hidden className="size-3.5" />{percent}%</span>}
          {!!p.fps && <span className="inline-flex shrink-0 items-center gap-1" title={t("dvr.home.fps")} dir="ltr"><Gauge aria-hidden className="size-3.5" />{Math.round(p.fps)}</span>}
          {p.listing.stars != null && <span className="inline-flex shrink-0 items-center gap-1" title={t("dvr.home.stars")} dir="ltr"><Star aria-hidden className="size-3.5" />{p.listing.stars}</span>}
        </span>
      </span>
      <span aria-hidden className={cn("dvr-cut-frame", !current && "!bg-none !bg-white/30 group-hover:!bg-[var(--dvr-accent)]")} />
    </button>
  )
}

function Needs({ p }: { p: Project }) {
  const t = useT()
  const { data } = useRuntimes()
  const snap = useStore((s) => s.snap)!
  const need = partsFor(p, allParts(data, snap, t), snap)
  if (!data || need.length === 0) return null
  return (
    <div>
      <div className="mb-1.5 text-[12px] text-fg-3">{t("dvr.runtime.title")}</div>
      <ul className="divide-y divide-white/[0.05] overflow-hidden rounded-xl border border-white/[0.07]">
        {need.map((x) => (
          <li key={x.id} className="flex items-center justify-between gap-2 px-3 py-2">
            <span className="truncate text-[12.5px] text-fg-2" dir="ltr">{x.name}</span>
            <PartState x={x} />
          </li>
        ))}
      </ul>
    </div>
  )
}


function scroller() {
  return document.querySelector<HTMLElement>("[data-dvr-scroll]")
}

function PortPage({ p, onBack, onScreen, onOpen }: { p: Project; onBack: () => void; onScreen: (s: DvrScreen) => void; onOpen: (repo: string) => void }) {
  const t = useT()
  const selected = useStore((s) => s.snap?.selected === p.repo)
  useEffect(() => {
    scroller()?.scrollTo({ top: 0 })
  }, [p.repo])
  const pill = "dvr-snip flex h-10 items-center gap-2 bg-black/55 px-4 text-[13.5px] font-bold text-white backdrop-blur transition-colors hover:bg-[var(--dvr-accent)]"
  const top = (
    <>
      <button type="button" onClick={onBack} className={pill}><ArrowLeft className="size-4 rtl:-scale-x-100" />{t("dvr.ports.back")}</button>
      <span className="flex-1" />
      {p.installed && !selected && <button type="button" onClick={() => void run({ type: "select", repo: p.repo })} className={pill}><Check className="size-4" />{t("dvr.ports.makeCurrent")}</button>}
      {p.web_url && <button type="button" onClick={() => openLink(p.web_url!)} className={pill}>{isGitHub(p.web_url) ? <GitHubMark className="size-4" /> : <ExternalLink className="size-4" />}{isGitHub(p.web_url) ? "GitHub" : t("dvr.ports.source")}</button>}
    </>
  )
  return (
    <motion.div key={p.repo} initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.25 }} className="-mt-11 flex min-h-full flex-col">
      <Hero onScreen={onScreen} port={p} top={top} onOpen={onOpen} />
      <Details port={p} before={p.installed ? null : <div className="dvr-card p-6"><Needs p={p} /></div>} />
    </motion.div>
  )
}

let pendingOpen: string | null = null

export function openPortLater(repo: string) {
  pendingOpen = repo
}

const useAsked = create<{ repo: string | null }>(() => ({ repo: null }))
export const openPort = (repo: string) => useAsked.setState({ repo })

const addPort = () => useStore.getState().open({ kind: "import" })

function AddCard() {
  const t = useT()
  return (
    <button type="button" onClick={addPort} data-compact data-quiet style={{ "--dvr-corner": "20px" } as CSSProperties} className="dvr-cut group grid min-h-[190px] place-items-center text-center">
      <span aria-hidden className="dvr-cut-core transition-colors duration-300 group-hover:!bg-[color-mix(in_oklab,var(--dvr-ground,#0b0710),var(--dvr-accent,#9d06fb)_22%)]" />
      <span className="grid justify-items-center gap-3.5 px-6">
        <AddMark className="h-14 w-[70px] transition-transform duration-300 group-hover:scale-110" />
        <span className="font-display text-[19px] font-extrabold text-white">{t("dvr.ports.add")}</span>
      </span>
      <span aria-hidden className="dvr-cut-frame" />
    </button>
  )
}

export function DvrPorts({ onScreen }: { onScreen: (s: DvrScreen) => void }) {
  const t = useT()
  const back = useRef(0)
  const [query, setQuery] = useState("")
  const [filter, setFilter] = useState<Filter>("all")
  const [card, setCard] = useState<Card>("all")
  const [sort, setSort] = useState<Sort>("best")
  const percent = useBoardPercent()
  const [open, setOpen] = useState<string | null>(() => {
    const repo = pendingOpen
    pendingOpen = null
    return repo
  })
  const asked = useAsked((s) => s.repo)
  useEffect(() => {
    if (!asked) return
    setOpen(asked)
    useAsked.setState({ repo: null })
  }, [asked])
  const items = useStore(useShallow((s) => (s.snap ? allProjects(s.snap) : [])))
  const system = useStore((s) => s.snap?.system ?? null)
  const selected = useStore((s) => s.snap?.selected ?? null)
  const shown = useMemo(() => {
    return items
      .filter((p) => matchesPort(p, query))
      .filter((p) => (filter === "fits" ? matchesCard(p, system) === true : filter === "installed" ? p.installed : filter === "updates" ? !!p.update : true))
      .filter((p) => madeFor(p, card))
      .slice()
      .sort((a, b) => (Number(!!a.listing.nuked) - Number(!!b.listing.nuked)) || (sort === "name" ? a.name.localeCompare(b.name) : sort === "fps" ? (b.fps ?? -1) - (a.fps ?? -1) : sort === "best" && percent.size > 0 ? (percent.get(b.repo) ?? -1) - (percent.get(a.repo) ?? -1) : (b.listing.stars ?? -1) - (a.listing.stars ?? -1)))
  }, [items, query, filter, sort, system, percent, card])
  const detail = items.find((p) => p.repo === open) ?? null
  const show = (repo: string) => {
    back.current = scroller()?.scrollTop ?? 0
    setOpen(repo)
  }
  const leave = () => {
    setOpen(null)
    requestAnimationFrame(() => scroller()?.scrollTo({ top: back.current }))
  }
  if (detail) return <PortPage p={detail} onBack={leave} onScreen={onScreen} onOpen={setOpen} />
  const board = !query && filter === "all"
  const count = (f: Filter) => items.filter((p) => madeFor(p, card) && (f === "fits" ? matchesCard(p, system) === true : f === "installed" ? p.installed : f === "updates" ? !!p.update : true)).length
  return (
    <div className="p-8 pt-4">
      <div className="flex flex-wrap items-center gap-3">
        <label data-compact data-quiet className="dvr-cut flex h-12 min-w-[220px] flex-1 cursor-text items-center gap-3 px-5">
          <span aria-hidden className="dvr-cut-core" />
          <Search aria-hidden className="size-[18px] shrink-0 text-[var(--dvr-accent-text)]" />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("dvr.ports.search")} className="h-full min-w-0 flex-1 bg-transparent text-[14.5px] !outline-none placeholder:text-fg-4" />
          <span aria-hidden className="dvr-cut-frame" />
        </label>
        <Select value={sort} onChange={(e) => setSort(e.target.value as Sort)} aria-label={t("dvr.ports.sortLabel")} className="h-12 min-w-[180px]">
          {(["best", "stars", "fps", "name"] as Sort[]).map((s) => <option key={s} value={s}>{s === "best" ? t("dvr.board.sortBest") : t(`dvr.ports.sort.${s}`)}</option>)}
        </Select>
        <ActButton strong icon={Plus} text={t("dvr.ports.add")} onClick={addPort} className="h-12 min-w-[170px] shrink-0" />
      </div>
      <div className="mt-3.5 mb-8 flex flex-wrap items-center justify-between gap-3">
        <Picks label={t("dvr.ports.search")} items={(["all", "fits", "installed", "updates"] as const).map((id) => ({ id, text: t(`dvr.ports.filter.${id}`), count: count(id) }))} value={filter} onPick={setFilter} />
        {board ? null : <div className="flex gap-2">
          {CARD_LIST.map((c) => (
            <button key={c} type="button" onClick={() => setCard(card === c ? "all" : c)} aria-pressed={card === c} aria-label={c} className={cn("transition-opacity", card !== "all" && card !== c && "opacity-40 hover:opacity-80")}><BrandBadge text={c} /></button>
          ))}
        </div>}
      </div>
      {board && (
        <div className="mb-10">
          <Leaderboard limit={8} onOpen={show} tab={card === "all" ? "yours" : card} onTab={(tab) => setCard(tab === "yours" ? "all" : tab)} />
        </div>
      )}
      <div className="grid content-start gap-3.5 grid-cols-[repeat(auto-fill,minmax(290px,1fr))]">
        {shown.length === 0 ? (
          <p className="col-span-full pt-10 pb-4 text-center text-fg-3">{t("dvr.ports.empty")}</p>
        ) : (
          shown.map((p) => <PortCard key={p.repo} p={p} current={p.repo === selected} percent={percent.get(p.repo)} onOpen={() => show(p.repo)} />)
        )}
        {(filter === "all" || shown.length === 0) && <AddCard />}
      </div>
    </div>
  )
}
