import { matchesPort } from "./port-search"
import { useEffect, useMemo, useRef, useState } from "react"
import { Leaderboard, useBoardPercent } from "./leaderboard"
import { useShallow } from "zustand/react/shallow"
import { motion } from "motion/react"
import { Plus, ArrowLeft, Check, ExternalLink, Gauge, HardDriveDownload, Search, Star } from "lucide-react"
import { useT } from "@/i18n"
import { openLink } from "@/lib/api"
import { matchesCard } from "@/lib/compat"
import { allProjects, run, useStore } from "@/lib/store"
import type { Project } from "@/lib/types"
import { BrandChip, BrandMark, brandOf, GitHubMark, isGitHub } from "./brands"
import { cn } from "@/lib/utils"
import { Select } from "./parts"
import { PortArt } from "./art"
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

function PortCard({ p, current, onOpen }: { p: Project; current: boolean; onOpen: () => void }) {
  const t = useT()
  const system = useStore((s) => s.snap?.system ?? null)
  const fit = matchesCard(p, system)
  return (
    <motion.button layout type="button" onClick={onOpen} className={cn("group relative aspect-[16/10] overflow-hidden rounded-2xl text-start ring-2 transition", current ? "ring-[var(--dvr-accent)]" : "ring-transparent hover:ring-white/20")}>
      <PortArt p={p} className="absolute inset-0 transition duration-500 group-hover:scale-[1.04]" avatar={false} />
      <div className="absolute inset-x-0 top-0 flex items-center gap-1.5 p-3">
        {p.installed && <span className="inline-flex h-7 items-center gap-1.5 rounded-lg bg-black/55 px-2.5 text-[12px] font-semibold text-[#8fe9c5] ring-1 ring-[#35d49a]/35 backdrop-blur"><HardDriveDownload className="size-3.5" aria-hidden />{t("dvr.ports.installed")}</span>}
        {p.update && <span className="rounded-md bg-[var(--dvr-accent)] px-1.5 py-0.5 text-[10.5px] font-semibold text-white">{t("dvr.ports.updateReady")}</span>}
        {p.listing.nuked && <span className="rounded-md bg-[#ff5f6d]/80 px-1.5 py-0.5 text-[10.5px] font-semibold text-white">{t("dvr.ports.removed")}</span>}
        <span className="ms-auto flex gap-1">
          {p.gpu.map((g) => <BrandChip key={g} text={g} className={cn("h-7 rounded-lg px-2.5 text-[13px] font-semibold backdrop-blur", fit === false ? "bg-[#f2b33d]/25 text-[#ffe2a8] ring-1 ring-[#f2b33d]/40" : "bg-black/45 text-white/90")} />)}
        </span>
      </div>
      <div className="absolute inset-x-0 bottom-0 p-3.5">
        <div className="truncate font-display text-[19px] font-bold"><bdi>{p.name}</bdi></div>
        <div className="mt-1 flex items-center gap-3 text-[12px] text-fg-2">
          <span className="truncate"><bdi>{p.owner ?? p.repo}</bdi></span>
          <span className="ms-auto inline-flex shrink-0 items-center gap-1" dir="ltr"><Star className="size-3" />{p.listing.stars ?? "—"}</span>
          <span className="inline-flex shrink-0 items-center gap-1" dir="ltr"><Gauge className="size-3" />{p.fps != null ? Math.round(p.fps) : "—"}</span>
        </div>
      </div>
    </motion.button>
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
  const pill = "flex h-10 items-center gap-2 rounded-xl bg-black/45 px-3.5 text-[13.5px] font-semibold text-fg backdrop-blur transition hover:bg-black/65"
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
      <Details port={p} before={p.installed ? null : <div className="rounded-2xl bg-white/[0.035] p-5"><Needs p={p} /></div>} />
    </motion.div>
  )
}

let pendingOpen: string | null = null

export function openPortLater(repo: string) {
  pendingOpen = repo
}

export function DvrPorts({ onScreen }: { onScreen: (s: DvrScreen) => void }) {
  const t = useT()
  const back = useRef(0)
  const [query, setQuery] = useState("")
  const [filter, setFilter] = useState<Filter>("all")
  const [card, setCard] = useState<Card>("all")
  const yourCard = useStore((s) => {
    const vendor = s.snap?.system?.gpus[0]?.vendor
    return vendor === "NVIDIA" || vendor === "AMD" || vendor === "Intel" ? vendor : null
  })
  const [sort, setSort] = useState<Sort>("best")
  const percent = useBoardPercent()
  const [open, setOpen] = useState<string | null>(() => {
    const repo = pendingOpen
    pendingOpen = null
    return repo
  })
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
  const chip = (on: boolean) => cn("h-9 rounded-lg px-3 text-[13px] transition", on ? "bg-white/[0.12] text-fg" : "text-fg-3 hover:text-fg")
  return (
    <div className="p-8 pt-4">
      <div className="mb-4 flex flex-wrap items-center gap-2">
        <label className="flex h-10 min-w-[260px] flex-1 items-center gap-2 rounded-[14px] border border-white/10 bg-white/[0.03] px-3 focus-within:border-[rgb(var(--dvr-accent-rgb)/0.60)]">
          <Search className="size-4 text-fg-3" />
          <input value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("dvr.ports.search")} className="h-full flex-1 bg-transparent text-[14px] outline-none placeholder:text-fg-4" />
        </label>
        {(["all", "fits", "installed", "updates"] as Filter[]).map((f) => (
          <button key={f} type="button" className={chip(filter === f)} onClick={() => setFilter(f)}>{t(`dvr.ports.filter.${f}`)}</button>
        ))}
        <span className="mx-1 h-6 w-px bg-white/10" />
        {CARD_LIST.map((c) => (
          <button key={c} type="button" onClick={() => setCard(card === c ? "all" : c)} aria-pressed={card === c} className={cn(chip(card === c), "flex items-center gap-1.5")}>
            <BrandMark brand={c.toLowerCase() as "nvidia" | "amd" | "intel"} className="text-[14px]" />
            {c === "NVIDIA" && <span dir="ltr" className="text-[12px] font-semibold">NVIDIA</span>}
          </button>
        ))}
        <button type="button" onClick={() => useStore.getState().open({ kind: "import" })} className="flex h-9 items-center gap-1.5 rounded-lg bg-white/[0.08] px-3 text-[13px] text-fg transition hover:bg-white/[0.14]"><Plus className="size-4" />{t("dvr.ports.add")}</button>
        <Select value={sort} onChange={(e) => setSort(e.target.value as Sort)} aria-label={t("dvr.ports.sortLabel")} className="min-w-[150px]">
          {(["best", "stars", "fps", "name"] as Sort[]).map((s) => <option key={s} value={s}>{s === "best" ? t("dvr.board.sortBest") : t(`dvr.ports.sort.${s}`)}</option>)}
        </Select>
      </div>
      {!query && filter === "all" && (
        <div className="mb-5">
          <Leaderboard limit={8} onOpen={show} onTab={(tab) => setCard(tab === "yours" ? (yourCard ?? "all") : tab)} />
        </div>
      )}
      <div className="grid content-start gap-3 grid-cols-[repeat(auto-fill,minmax(280px,1fr))]">
        {shown.length === 0 ? (
          <p className="col-span-full py-16 text-center text-fg-3">{t("dvr.ports.empty")}</p>
        ) : (
          shown.map((p) => <PortCard key={p.repo} p={p} current={p.repo === selected} onOpen={() => show(p.repo)} />)
        )}
      </div>
    </div>
  )
}
