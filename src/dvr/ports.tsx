import { useMemo, useState } from "react"
import { Leaderboard, useBoardPercent } from "./leaderboard"
import { useShallow } from "zustand/react/shallow"
import { AnimatePresence, motion } from "motion/react"
import { Plus, AlertTriangle, CheckCircle2, ExternalLink, Gauge, Search, Sparkles, Star, X } from "lucide-react"
import { useT } from "@/i18n"
import { openUrl } from "@/lib/api"
import { matchesCard } from "@/lib/compat"
import { allProjects, run, useStore } from "@/lib/store"
import type { Project } from "@/lib/types"
import { BrandChip, BrandMark, brandOf } from "./brands"
import { cn } from "@/lib/utils"
import { MainButton, Select } from "./parts"
import { PortArt } from "./art"
import { allParts, PartState, partsFor, useRuntimes } from "./runtimes"
import { openWhatsNew } from "./updates"

type Filter = "all" | "fits" | "installed" | "updates"
type Sort = "best" | "stars" | "fps" | "name"

function Fit({ p }: { p: Project }) {
  const t = useT()
  const system = useStore((s) => s.snap?.system ?? null)
  const fit = matchesCard(p, system)
  if (fit === null) return null
  return fit ? (
    <span className="inline-flex items-center gap-1 rounded-md bg-[#35d49a]/12 px-2 py-0.5 text-[11px] text-[#7ee6bf]"><CheckCircle2 className="size-3" />{t("dvr.ports.fits")}</span>
  ) : (
    <span className="inline-flex items-center gap-1 rounded-md bg-[#f2b33d]/12 px-2 py-0.5 text-[11px] text-[#f6cf7f]"><AlertTriangle className="size-3" />{p.gpu.length ? <MadeFor text={t("dvr.ports.madeFor", { makers: "\u0000" })} makers={p.gpu} /> : t("dvr.ports.otherCard")}</span>
  )
}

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
        {p.installed && <span className="size-2 rounded-full bg-[#35d49a]" title={t("dvr.ports.installed")} />}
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

function Detail({ p, onClose }: { p: Project; onClose: () => void }) {
  const t = useT()
  const selected = useStore((s) => s.snap?.selected === p.repo)
  return (
    <motion.aside
      initial={{ opacity: 0, x: 24 }}
      animate={{ opacity: 1, x: 0 }}
      exit={{ opacity: 0, x: 24 }}
      transition={{ duration: 0.22 }}
      className="sticky top-4 flex max-h-[calc(100vh-200px)] flex-col overflow-hidden rounded-[20px] border border-white/[0.09] bg-[#140d1c]/95"
    >
      <div className="relative h-[150px] shrink-0 border-b border-white/[0.07]">
        <PortArt p={p} big className="absolute inset-0" />
        <button type="button" onClick={onClose} aria-label={t("dvr.ports.close")} className="absolute start-2.5 top-2.5 grid size-8 place-items-center rounded-lg bg-black/40 text-fg-2 backdrop-blur hover:bg-black/60 hover:text-fg"><X className="size-4" /></button>
        <div className="absolute inset-x-4 bottom-3 min-w-0">
          <div className="truncate font-display text-[22px] font-extrabold rtl:text-right" dir="ltr">{p.name}</div>
          <div className="truncate text-[12px] text-fg-2 rtl:text-right" dir="ltr">{p.repo}</div>
          <div className="mt-1.5 flex flex-wrap gap-1.5"><Fit p={p} /></div>
        </div>
      </div>
      <div className="min-h-0 flex-1 space-y-4 overflow-y-auto p-4 text-[13px]">
        {p.update && p.installed && (
          <button type="button" onClick={() => openWhatsNew(p.repo)} className="flex w-full items-center gap-2 rounded-xl border border-[rgb(var(--dvr-accent-rgb)/0.40)] bg-[rgb(var(--dvr-accent-rgb)/0.10)] p-2.5 text-start hover:bg-[rgb(var(--dvr-accent-rgb)/0.20)]">
            <span className="size-2 rounded-full bg-[var(--dvr-accent-text)]" />
            <span className="flex-1 text-[12.5px]">{t("dvr.update.available")}</span>
            <span className="text-[12px] font-semibold text-[var(--dvr-accent-text)]">{t("dvr.update.whatsNew")}</span>
          </button>
        )}
        <Needs p={p} />
        {p.summary && <p className="leading-relaxed text-fg-2" dir="auto">{p.summary}</p>}
        {p.highlights.length > 0 && (
          <div>
            <div className="mb-1.5 flex items-center gap-1.5 text-[12px] text-fg-3"><Sparkles className="size-3.5 text-[var(--dvr-accent-text)]" />{t("dvr.ports.good")}</div>
            <ul className="space-y-1 text-fg-2">{p.highlights.slice(0, 5).map((h) => <li key={h} dir="auto">• {h}</li>)}</ul>
          </div>
        )}
        {p.blockers.length > 0 && (
          <div>
            <div className="mb-1.5 flex items-center gap-1.5 text-[12px] text-fg-3"><AlertTriangle className="size-3.5 text-[#f2b33d]" />{t("dvr.ports.issues")}</div>
            <ul className="space-y-1 text-fg-2">{p.blockers.slice(0, 5).map((h) => <li key={h} dir="auto">• {h}</li>)}</ul>
          </div>
        )}
      </div>
      <div className="flex gap-2 border-t border-white/[0.07] p-3">
        {!p.listing.nuked && <MainButton p={p} compact />}
        {!selected && (
          <button type="button" onClick={() => void run({ type: "select", repo: p.repo })} className="h-10 rounded-[14px] border border-white/10 px-3 text-[13px] hover:bg-white/[0.07]">{t("dvr.ports.makeCurrent")}</button>
        )}
        {p.web_url && (
          <button type="button" onClick={() => void openUrl(p.web_url!)} aria-label={t("dvr.ports.source")} className="grid size-10 place-items-center rounded-[14px] border border-white/10 hover:bg-white/[0.07]"><ExternalLink className="size-4" /></button>
        )}
      </div>
    </motion.aside>
  )
}

let pendingOpen: string | null = null

export function openPortLater(repo: string) {
  pendingOpen = repo
}

export function DvrPorts() {
  const t = useT()
  const [query, setQuery] = useState("")
  const [filter, setFilter] = useState<Filter>("all")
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
    const q = query.trim().toLowerCase()
    return items
      .filter((p) => !q || p.name.toLowerCase().includes(q) || p.repo.toLowerCase().includes(q))
      .filter((p) => (filter === "fits" ? matchesCard(p, system) === true : filter === "installed" ? p.installed : filter === "updates" ? !!p.update : true))
      .slice()
      .sort((a, b) => (Number(!!a.listing.nuked) - Number(!!b.listing.nuked)) || (sort === "name" ? a.name.localeCompare(b.name) : sort === "fps" ? (b.fps ?? -1) - (a.fps ?? -1) : sort === "best" && percent.size > 0 ? (percent.get(b.repo) ?? -1) - (percent.get(a.repo) ?? -1) : (b.listing.stars ?? -1) - (a.listing.stars ?? -1)))
  }, [items, query, filter, sort, system, percent])
  const detail = items.find((p) => p.repo === open) ?? null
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
        <button type="button" onClick={() => useStore.getState().open({ kind: "import" })} className="flex h-9 items-center gap-1.5 rounded-lg bg-white/[0.08] px-3 text-[13px] text-fg transition hover:bg-white/[0.14]"><Plus className="size-4" />{t("dvr.ports.add")}</button>
        <Select value={sort} onChange={(e) => setSort(e.target.value as Sort)} aria-label={t("dvr.ports.sortLabel")} className="min-w-[150px]">
          {(["best", "stars", "fps", "name"] as Sort[]).map((s) => <option key={s} value={s}>{s === "best" ? t("dvr.board.sortBest") : t(`dvr.ports.sort.${s}`)}</option>)}
        </Select>
      </div>
      {!query && filter === "all" && !detail && (
        <div className="mb-5">
          <Leaderboard limit={8} onOpen={(repo) => setOpen(repo)} />
        </div>
      )}
      <div className={cn("grid gap-4", detail ? "grid-cols-[1fr_360px]" : "grid-cols-1")}>
        <div className={cn("grid content-start gap-3", detail ? "grid-cols-[repeat(auto-fill,minmax(240px,1fr))]" : "grid-cols-[repeat(auto-fill,minmax(280px,1fr))]")}>
          {shown.length === 0 ? (
            <p className="col-span-full py-16 text-center text-fg-3">{t("dvr.ports.empty")}</p>
          ) : (
            shown.map((p) => <PortCard key={p.repo} p={p} current={p.repo === selected} onOpen={() => setOpen(p.repo)} />)
          )}
        </div>
        <AnimatePresence>{detail && <Detail key={detail.repo} p={detail} onClose={() => setOpen(null)} />}</AnimatePresence>
      </div>
    </div>
  )
}
