import { useShallow } from "zustand/react/shallow"
import { useBoardPercent, useLeaderboard, useTopForYou } from "./leaderboard"
import { FAMILY_NAMES, familyOf } from "./port-family"
import { welcomePicks } from "./welcome-picks"
import { lastJob, repoOwner } from "./port-job"
import { motion } from "motion/react"
import { useCallback, useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from "react"
import { flushSync } from "react-dom"
import { Check, Flame, History, Layers, PanelRightOpen, Puzzle, RefreshCw, SlidersHorizontal, Sparkles, Star, TriangleAlert, Trophy, X } from "lucide-react"
import { Drawer } from "@/components/ui/drawer"
import { Dialog } from "@/components/ui/dialog"
import { VersionsList, foundPort, hasVersions } from "@/features/library/versions-list"
import { useT } from "@/i18n"
import { matchesCard } from "@/lib/compat"
import { shortCommit } from "@/lib/format"
import { allProjects, run, useStore } from "@/lib/store"
import { act } from "@/lib/api"
import { BrandChip } from "./brands"
import { cn } from "@/lib/utils"
import type { DvrScreen } from "./shell"
import type { Project } from "@/lib/types"
import { Dlss5Card } from "./dlss5-card"
import { LivePanel, MainButton, usePlayed } from "./parts"
import { ShaderPrep } from "./prep"
import { CacheCard } from "./cache-offer"
import { PortArt } from "./art"
import { openWhatsNew } from "./updates"
import { openPortLater } from "./ports"
import { Kebab } from "@/features/library/library-view"
import { playWithoutMods } from "@/features/library/primary-action"
import { ProjectTabs, SHORTCUT_TABS, jumpToTab, tabLabelKey } from "@/features/library/project-tabs"
import { PortSettingsGroups, usePortSettings } from "@/features/library/port-settings"
import { BestSettingsButton } from "./best-settings"
import { PerfCard } from "./perf-check"
import { QuickSets, ShareSettingsButton } from "./share-settings"
import { PlayWithFriendsButton } from "./online"
import { PORT_SWITCHES, offered, portSwitchesValue, switchOn as portSwitchOn } from "./port-options"
import { Toggle } from "./settings"

function Stat({ value, label }: { value: string; label: string }) {
  return (
    <div className="min-w-[72px]">
      <div className="font-display text-[26px] font-bold leading-none tabular-nums"><bdi>{value}</bdi></div>
      <div className="mt-1.5 text-[11px] uppercase tracking-[0.14em] text-fg-3">{label}</div>
    </div>
  )
}

const iconBtn = "grid size-14 place-items-center rounded-[14px] bg-white/[0.08] text-fg backdrop-blur transition hover:bg-white/[0.14] disabled:opacity-40"

function UpdateTools({ p }: { p: Project }) {
  const t = useT()
  const busy = useStore((s) => !!s.snap?.job.running || (s.snap?.active_builds ?? 0) > 0)
  const [versions, setVersions] = useState(false)
  const canCheck = (p.kind === "git" || foundPort(p)) && p.installed && !p.listing.nuked
  return (
    <>
      {canCheck && (
        <button type="button" disabled={p.checking || busy} onClick={() => void run({ type: "check_repo", repo: p.repo })} aria-label={t("library.menu.checkUpdates")} title={t("library.menu.checkUpdates")} className={iconBtn}>
          <RefreshCw className={cn("size-5", p.checking && "animate-spin")} />
        </button>
      )}
      {hasVersions(p) && (
        <button type="button" onClick={() => setVersions(true)} aria-label={t("versions.title")} title={t("versions.title")} className={iconBtn}><History className="size-5" /></button>
      )}
      <Dialog open={versions} onOpenChange={setVersions} title={t("versions.title")} className="max-w-[640px]">
        <VersionsList project={p} />
      </Dialog>
    </>
  )
}

interface BoardCell {
  id: string
  className?: string
  node: React.ReactNode
}

interface BoardPlan {
  count: number
  order: string[]
  breaks: string[]
}

const CELL_GAP = 16

function cellHeight(grid: HTMLElement, id: string) {
  return grid.querySelector<HTMLElement>(`[data-cell="${id}"]`)?.offsetHeight ?? 0
}

function planBoard(grid: HTMLElement, ids: string[], count: number): BoardPlan {
  const fill = new Array<number>(count).fill(0)
  const columns: string[][] = Array.from({ length: count }, () => [])
  const hidden: string[] = []
  for (const id of ids) {
    const height = cellHeight(grid, id)
    if (height === 0) {
      hidden.push(id)
      continue
    }
    let k = 0
    for (let j = 1; j < count; j++) if (fill[j] < fill[k]) k = j
    fill[k] += height + CELL_GAP
    columns[k].push(id)
  }
  return { count, order: [...columns.flat(), ...hidden], breaks: columns.slice(1).flatMap((column) => column.slice(0, 1)) }
}

function Board({ cells }: { cells: BoardCell[] }) {
  const probe = useRef<HTMLDivElement>(null)
  const box = useRef<HTMLDivElement>(null)
  const ids = cells.map((cell) => cell.id).join(" ")
  const [plan, setPlan] = useState<BoardPlan>(() => ({ count: 1, order: cells.map((cell) => cell.id), breaks: [] }))
  useLayoutEffect(() => {
    const frame = probe.current
    const grid = box.current
    if (!frame || !grid) return
    const list = ids.split(" ")
    let seen = ""
    const settle = (inEffect: boolean) => {
      const width = frame.clientWidth
      const count = width >= 1360 ? 3 : width >= 900 ? 2 : 1
      const key = `${count}:${grid.dataset.count}:${list.map((id) => (cellHeight(grid, id) > 0 ? 1 : 0)).join("")}`
      if (key === seen) return
      seen = key
      const next = planBoard(grid, list, count)
      const apply = () => setPlan((old) => (JSON.stringify(old) === JSON.stringify(next) ? old : next))
      if (inEffect) apply()
      else flushSync(apply)
    }
    settle(true)
    const watch = new ResizeObserver(() => settle(false))
    watch.observe(frame)
    for (const cell of grid.children) watch.observe(cell)
    return () => watch.disconnect()
  }, [ids])
  const byId = new Map(cells.map((cell) => [cell.id, cell]))
  return (
    <div className="mt-8">
      <div ref={probe} />
      <div ref={box} data-count={plan.count} style={plan.count > 1 ? { columnCount: plan.count, columnGap: 20 } : undefined} className={cn(plan.count === 1 && "max-w-[720px]")}>
        {plan.order.map((id) => {
          const cell = byId.get(id)
          if (!cell) return null
          return (
            <div key={id} data-cell={id} style={plan.breaks.includes(id) ? { breakBefore: "column" } : undefined} className={cn("mb-4 break-inside-avoid empty:hidden", cell.className)}>
              {cell.node}
            </div>
          )
        })}
      </div>
    </div>
  )
}

export function Hero({ onScreen, port, top, onOpen }: { onScreen: (s: DvrScreen) => void; port?: Project; top?: React.ReactNode; onOpen?: (repo: string) => void }) {
  const t = useT()
  const played = usePlayed()
  const p = port ?? played
  const system = useStore((s) => s.snap?.system ?? null)
  const spot = useStore((s) => s.snap?.found_elsewhere?.find((f) => f.repo === p?.repo) ?? null)
  const listing = useStore((s) => s.snap?.list.status === "loading")
  if (!p && listing) {
    return <section aria-busy className="relative flex min-h-[560px] flex-1 items-end overflow-hidden bg-[radial-gradient(120%_80%_at_80%_0%,rgb(var(--dvr-accent-rgb)/0.10),transparent_60%)]" />
  }
  if (!p) {
    return (
      <section className="relative flex min-h-[560px] flex-1 items-end overflow-hidden">
        <img src="/gta6/art/vice-city.webp" alt="" className="absolute inset-0 size-full object-cover" draggable={false} />
        <div className="absolute inset-0 bg-[linear-gradient(0deg,var(--dvr-ground)_0%,transparent_60%)]" />
        <div className="relative p-10">
          <h1 className="font-display text-[56px] font-extrabold leading-none">{t("dvr.ready.none")}</h1>
          <button type="button" onClick={() => onScreen("ports")} className="dvr-primary mt-6 flex h-14 items-center gap-2.5 rounded-xl px-7 text-[16px] font-bold"><Layers className="size-5" />{t("dvr.nav.ports")}</button>
        </div>
      </section>
    )
  }
  const fits = matchesCard(p, system)
  const version = p.release || p.kind === "local" ? p.built : shortCommit(p.built)
  return (
    <section className="relative flex min-h-[580px] items-end overflow-hidden">
      {top && <div className="absolute inset-x-0 top-0 z-20 flex items-center gap-2 px-8 pt-14">{top}</div>}
      <div className="absolute inset-x-0 top-0 h-full max-h-[640px]">
        <PortArt key={`art-${p.repo}`} p={p} big className="absolute inset-0" avatar={false} />
        <div className="absolute inset-0 bg-[linear-gradient(90deg,rgb(var(--dvr-ground-rgb)/0.92)_0%,rgb(var(--dvr-ground-rgb)/0.55)_45%,transparent_75%)] rtl:bg-[linear-gradient(270deg,rgb(var(--dvr-ground-rgb)/0.92)_0%,rgb(var(--dvr-ground-rgb)/0.55)_45%,transparent_75%)]" />
        <div className="absolute inset-0 bg-[linear-gradient(0deg,var(--dvr-ground)_0%,var(--dvr-ground)_16%,transparent_48%)]" />
        <div className="absolute inset-y-0 left-0 hidden w-1/3 bg-[linear-gradient(90deg,rgb(var(--dvr-ground-rgb)/0.9)_0%,rgb(var(--dvr-ground-rgb)/0.45)_45%,transparent_100%)] rtl:block" />
      </div>
      <motion.div key={`text-${p.repo}`} initial={{ opacity: 0, y: 14 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.4, ease: "easeOut" }} className={cn("relative w-full p-10 pb-12", top && "pt-28")}>
        <div className="max-w-[680px]">
          <div className="flex flex-wrap items-center gap-2 text-[12px]">
            {p.gpu.map((g) => <BrandChip key={g} text={g} className={cn("h-7 rounded-md px-2.5 text-[13px] font-semibold", fits === false ? "bg-[#f2b33d]/15 text-[#f6cf7f] ring-1 ring-[#f2b33d]/35" : "bg-white/10 text-fg")} />)}
            {spot && foundPort(p) && <span className="inline-flex h-7 items-center rounded-md bg-white/10 px-2.5 text-[12.5px] font-semibold text-fg" dir="auto">{spot.launcher ? t("dvr.home.from", { launcher: spot.launcher }) : t("dvr.home.fromPc")}</span>}
            {p.update && (
              <button type="button" onClick={() => openWhatsNew(p.repo)} className="inline-flex items-center gap-1.5 rounded-md bg-[var(--dvr-accent)] px-2 py-1 font-semibold text-white">
                <Sparkles className="size-3.5" />{t("dvr.update.available")}
              </button>
            )}
          </div>
          <div className="mt-4 flex items-center gap-4">
            <span className="relative size-[68px] shrink-0 overflow-hidden rounded-[18px]">
              <PortArt p={p} className="absolute inset-0" avatar={false} fill />
            </span>
            <h1 className="min-w-0 font-display text-[64px] font-extrabold leading-[0.95] tracking-tight"><bdi>{p.name}</bdi></h1>
          </div>
          <p className="mt-3 text-[14px] text-fg-2"><bdi>{p.owner ?? repoOwner(p.repo)}</bdi>{p.activity?.updated_ago ? <> · <bdi>{p.activity.updated_ago}</bdi></> : null}</p>
          <div className="mt-7 flex gap-8">
            {p.personal_fps != null && <Stat value={p.personal_fps.toFixed(1)} label={t("library.hero.personalFps")} />}
            <Stat value={p.fps != null ? String(Math.round(p.fps)) : "—"} label={t("dvr.home.fps")} />
            <Stat value={p.listing.stars != null ? String(p.listing.stars) : "—"} label={t("dvr.home.stars")} />
            <Stat value={version ?? "—"} label={t("dvr.home.version")} />
          </div>
          <TabShortcuts />
          <div className="mt-8 flex items-center gap-2.5">
            <div className="flex w-[320px]"><MainButton p={p} /></div>
            {!port && <button type="button" onClick={() => onScreen("ports")} aria-label={t("dvr.ready.change")} title={t("dvr.ready.change")} className="grid size-14 place-items-center rounded-[14px] bg-white/[0.08] text-fg backdrop-blur transition hover:bg-white/[0.14]"><Layers className="size-5" /></button>}
            <button type="button" onClick={() => onScreen("mods")} aria-label={t("dvr.nav.mods")} title={t("dvr.nav.mods")} className="grid size-14 place-items-center rounded-[14px] bg-white/[0.08] text-fg backdrop-blur transition hover:bg-white/[0.14]"><Puzzle className="size-5" /></button>
            <UpdateTools p={p} />
            <Kebab project={p} />
          </div>
          <ProblemCard p={p} />
        </div>
        <Board
          cells={[
            { id: "perf", className: "space-y-3", node: p.installed && <PerfCard p={p} /> },
            { id: "console", node: p.installed && p.launch_profile === "larp" && <ConsolePicker p={p} /> },
            { id: "dlss5", node: p.installed && <Dlss5Card p={p} /> },
            {
              id: "actions",
              className: "grid grid-cols-2 gap-2.5",
              node: p.installed && (
                <>
                  {p.launch_profile === "larp" && <BestSettingsButton p={p} quiet className="col-span-2 w-full" />}
                  {(!!p.launch_profile || !p.standalone) && <ShareSettingsButton p={p} onOpenMods={() => onScreen("mods")} className="min-w-0 px-3 text-center leading-tight" />}
                  {(!!p.launch_profile || !p.standalone) && <PlayWithFriendsButton p={p} className="min-w-0 px-3 text-center leading-tight" />}
                  {p.cache_from?.length ? <CacheCard p={p} className="col-span-2 w-full" /> : p.shaders_ready === false && <WarmButton p={p} />}
                  {(!!p.launch_profile || !p.standalone) && <QuickSets key={`sets-${p.repo}`} p={p} onOpenMods={() => onScreen("mods")} className="col-span-2" />}
                  {p.launch_profile === "larp" && <PortOptions p={p} />}
                </>
              ),
            },
            { id: "live", node: <LivePanel p={p} /> },
            {
              id: "family",
              node: (
                <FamilyCard
                  p={p}
                  onOpen={(repo) => {
                    if (onOpen) return onOpen(repo)
                    openPortLater(repo)
                    onScreen("ports")
                  }}
                />
              ),
            },
          ]}
        />
      </motion.div>
    </section>
  )
}

function FamilyCard({ p, onOpen }: { p: Project; onOpen: (repo: string) => void }) {
  const t = useT()
  const family = familyOf(p)
  const projects = useStore(useShallow((s) => (s.snap ? allProjects(s.snap) : [])))
  const system = useStore((s) => s.snap?.system ?? null)
  const { data: board } = useLeaderboard()
  const ranked = useMemo(() => (family ? welcomePicks(projects.filter((x) => familyOf(x) === family), board, system, 5) : []), [family, projects, board, system])
  const others = useMemo(() => (family ? projects.filter((x) => familyOf(x) === family && !x.listing.nuked && !ranked.some((r) => r.project.repo === x.repo)).sort((a, b) => a.name.localeCompare(b.name)) : []), [family, projects, ranked])
  if (!family) return null
  return (
    <div className="w-full rounded-[16px] border border-white/10 bg-black/30 p-4 backdrop-blur">
      <div className="mb-2.5 flex items-center gap-2 text-[13px] font-semibold"><Trophy className="size-4 text-[#ffd479]" />{t("dvr.family.title", { family: FAMILY_NAMES[family] })}</div>
      {ranked.length === 0 ? (
        <p className="text-[12.5px] text-fg-3">{t("dvr.family.none")}</p>
      ) : (
        <ol className="space-y-1.5">
          {ranked.map(({ project: x, rank, fps, fpsYours }, i) => (
            <li key={x.repo}>
              <button type="button" onClick={() => onOpen(x.repo)} className={cn("flex w-full items-center gap-3 rounded-xl px-3 py-2 text-start transition hover:bg-white/[0.06]", x.repo === p.repo && "bg-white/[0.06]")}>
                <span className="w-5 text-center font-display text-[15px] font-extrabold text-fg-3 tabular-nums">{i + 1}</span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[13.5px] font-semibold" dir="ltr">{x.name}</span>
                  <span className="block truncate text-[11.5px] text-fg-3">
                    {[x.repo === p.repo ? t("dvr.family.current") : null, rank !== null ? t("dvr.welcome.port.rank", { n: rank + 1 }) : null, fps !== null ? (fpsYours ? t("dvr.board.fpsYours", { n: Math.round(fps) }) : t("dvr.board.fps", { n: Math.round(fps) })) : null].filter(Boolean).join(" · ")}
                  </span>
                </span>
                {x.installed && <Check className="size-4 shrink-0 text-[#7ee6bf]" />}
              </button>
            </li>
          ))}
        </ol>
      )}
      {others.length > 0 && (
        <div className="mt-3 border-t border-white/[0.06] pt-3">
          <div className="mb-2 text-[11.5px] text-fg-3">{t("dvr.family.more")}</div>
          <div className="flex flex-wrap gap-1.5">
            {others.map((x) => (
              <button key={x.repo} type="button" onClick={() => onOpen(x.repo)} className="inline-flex h-7 items-center gap-1.5 rounded-lg bg-white/[0.06] px-2.5 text-[12.5px] font-semibold transition hover:bg-white/[0.1]" dir="ltr">
                {x.name}
                {x.installed && <Check className="size-3.5 text-[#7ee6bf]" />}
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  )
}

function SeriesSGlyph({ className }: { className?: string }) {
  const id = "s" + useId().replace(/[^a-zA-Z0-9]/g, "")
  return (
    <svg viewBox="0 0 48 48" className={className} aria-hidden>
      <defs>
        <radialGradient id={`${id}v`} cx="0.45" cy="0.4" r="0.65">
          <stop offset="0" stopColor="#26262b" />
          <stop offset="1" stopColor="#0b0b0d" />
        </radialGradient>
      </defs>
      <ellipse cx="24" cy="46.6" rx="11" ry="1.3" fill="#000" opacity="0.45" />
      <polygon points="25.30,46.50 15.93,42.57 15.93,8.46 25.30,12.39" fill="#f1f1ed" />
      <polygon points="25.30,46.50 32.07,45.35 32.07,11.24 25.30,12.39" fill="#cfcfca" />
      <polygon points="25.30,12.39 32.07,11.24 22.70,7.31 15.93,8.46" fill="#ffffff" />
      <g transform="matrix(-0.0620 -0.0260 0 -0.1240 25.30 46.50)">
        <circle cx="75.5" cy="188" r="55" fill={`url(#${id}v)`} />
        <circle cx="75.5" cy="188" r="41" fill="none" stroke="#34343a" strokeWidth="3" />
      </g>
      <g transform="matrix(0.1067 -0.0181 0 -0.1240 25.30 46.50)">
        <circle cx="31.75" cy="257" r="6.5" fill="#e9e9e5" stroke="#9c9c97" strokeWidth="2" />
        <rect x="24.5" y="19" width="14.5" height="5" rx="1" fill="#2c2c30" />
        <circle cx="31.75" cy="34" r="2.6" fill="#a9a9a4" />
      </g>
    </svg>
  )
}

function SeriesXGlyph({ className }: { className?: string }) {
  const id = "x" + useId().replace(/[^a-zA-Z0-9]/g, "")
  return (
    <svg viewBox="0 0 48 48" className={className} aria-hidden>
      <defs>
        <radialGradient id={`${id}g`} cx="0.5" cy="0.5" r="0.6">
          <stop offset="0" stopColor="#3fae57" />
          <stop offset="1" stopColor="#123b1b" />
        </radialGradient>
      </defs>
      <ellipse cx="24" cy="46.6" rx="15" ry="1.5" fill="#000" opacity="0.5" />
      <polygon points="20.63,46.50 11.27,42.57 11.27,5.24 20.63,9.17" fill="#17171c" />
      <polygon points="20.63,46.50 36.73,43.76 36.73,6.43 20.63,9.17" fill="#24242a" />
      <polygon points="20.63,9.17 36.73,6.43 27.37,2.50 11.27,5.24" fill="#33333a" />
      <g transform="matrix(0.1067 -0.0181 -0.0620 -0.0260 20.63 9.17)">
        <circle cx="75.5" cy="75.5" r="62" fill="#09090b" />
        <circle cx="75.5" cy="75.5" r="51" fill={`url(#${id}g)`} opacity="0.9" />
      </g>
      <g transform="matrix(0.1067 -0.0181 0 -0.1240 20.63 46.50)">
        <circle cx="21" cy="283" r="7.5" fill="#ececf1" />
        <rect x="13" y="40" width="2.4" height="170" rx="1.2" fill="#323238" />
        <rect x="128" y="19" width="12" height="4.5" rx="1" fill="#34343a" />
        <circle cx="116" cy="21" r="2.4" fill="#4a4a52" />
      </g>
      <polyline points="11.27,5.24 20.63,9.17 36.73,6.43" fill="none" stroke="#6a6a75" strokeWidth="0.4" />
      <line x1="20.63" y1="9.17" x2="20.63" y2="46.5" stroke="#4a4a53" strokeWidth="0.45" />
    </svg>
  )
}

function TabShortcuts() {
  const t = useT()
  return (
    <div className="mt-5 flex flex-wrap gap-1.5">
      {SHORTCUT_TABS.map((id) => (
        <button key={id} type="button" onClick={() => jumpToTab(id)} className="h-8 rounded-lg bg-white/[0.07] px-3 text-[12.5px] font-medium text-fg-2 backdrop-blur transition hover:bg-white/[0.13] hover:text-fg">
          {t(tabLabelKey(id))}
        </button>
      ))}
    </div>
  )
}

const CONSOLES = [
  { id: "series-s", name: "Series S", hintKey: "dvr.console.sHint", Glyph: SeriesSGlyph },
  { id: "series-x", name: "Series X", hintKey: "dvr.console.xHint", Glyph: SeriesXGlyph },
  { id: "ps5-pro", name: "PS5 Pro", hintKey: "dvr.console.proHint", Glyph: ProGlyph },
] as const
type ConsoleId = (typeof CONSOLES)[number]["id"]

function ProGlyph({ className }: { className?: string }) {
  return <img src="/consoles/ps5-pro.png" alt="" aria-hidden draggable={false} className={cn("object-contain", className)} />
}

function ConsolePicker({ p }: { p: Project }) {
  const t = useT()
  const g = p.launch.graphics
  const own = usePortSettings(p)
  const ownConsole = own.view?.fields.find((f) => f.key === "console") ?? null
  const seriesS = ownConsole ? ownConsole.value === "series-s" : g.series_s
  const [pro, setPro] = useState(false)
  useEffect(() => {
    if (!p.installed) return
    void act<{ pro: boolean }>({ type: "console_pro", repo: p.repo }).then((state) => setPro(!!state?.pro)).catch(() => setPro(false))
  }, [p.repo, p.installed, seriesS])
  const current: ConsoleId = seriesS ? "series-s" : pro ? "ps5-pro" : "series-x"
  const vram = useStore((s) => s.snap?.settings.spec_vram_gb ?? Math.max(0, ...(s.snap?.system?.gpus ?? []).map((gpu) => gpu.vram_gb ?? 0)))
  const small = vram > 0 ? vram * 1024 < 13500 : null
  const suggest: ConsoleId | null = small === null ? null : small ? "series-s" : "series-x"
  const setConsole = async (s: boolean) => {
    if (s === seriesS) return
    if (ownConsole) await own.set("console", s ? "series-s" : "series-x")
    else await run({ type: "set_project_graphics", repo: p.repo, graphics: { ...g, series_s: s } })
  }
  const pick = async (id: ConsoleId) => {
    if (id === current) return
    if (current === "ps5-pro") {
      const state = await run<{ pro: boolean }>({ type: "set_console_pro", repo: p.repo, on: false })
      if (!state || state.pro) return
      setPro(false)
    }
    if (id === "ps5-pro") {
      const state = await run<{ pro: boolean }>({ type: "set_console_pro", repo: p.repo, on: true })
      if (!state?.pro) return
      await setConsole(false)
      setPro(true)
      return
    }
    await setConsole(id === "series-s")
  }
  return (
    <div className="w-full">
      <div role="radiogroup" aria-label={t("dvr.console.title")} className="grid grid-cols-3 gap-1 rounded-2xl border border-white/[0.09] bg-[rgb(10_8_14/0.62)] p-1.5 backdrop-blur-md">
        {CONSOLES.map(({ id, name, hintKey, Glyph }) => {
          const on = current === id
          return (
            <button
              key={id}
              type="button"
              role="radio"
              aria-checked={on}
              onClick={() => void pick(id)}
              className="group relative flex min-w-0 items-center gap-2.5 rounded-xl px-2.5 py-2.5 text-start outline-none focus-visible:shadow-[0_0_0_2px_var(--color-focus)]"
            >
              {suggest === id && <span className="absolute -top-2.5 end-3 z-10 rounded-full bg-[var(--dvr-accent)] px-2 py-px text-[10px] leading-4 font-bold whitespace-nowrap text-white shadow-[0_2px_8px_rgb(0_0_0/0.45)]">{t("dvr.console.yours")}</span>}
              {on && <motion.span layoutId={`console-${p.repo}`} transition={{ type: "spring", stiffness: 520, damping: 40 }} className="absolute inset-0 rounded-xl bg-white/[0.085] shadow-[inset_0_0_0_1px_rgb(var(--dvr-accent-rgb)/0.6)]" />}
              <span className={cn("relative grid size-12 shrink-0 place-items-center rounded-[13px] bg-[linear-gradient(180deg,rgb(255_255_255/0.09),rgb(255_255_255/0.02))] ring-1 transition", on ? "ring-[rgb(var(--dvr-accent-rgb)/0.45)]" : "opacity-90 ring-white/[0.08] group-hover:opacity-100")}>
                <Glyph className="size-10" />
              </span>
              <span className="relative min-w-0 flex-1">
                <span className={cn("block font-display text-[15px] leading-5 font-extrabold whitespace-nowrap transition-colors", on ? "text-fg" : "text-fg-2")} dir="ltr">{name}</span>
                <span className="mt-0.5 line-clamp-2 block text-[11px] leading-[14px] text-fg-3">{t(hintKey)}</span>
              </span>
            </button>
          )
        })}
      </div>
      {current === "ps5-pro" && small && <p className="mt-2 text-[12px] text-[#f6cf7f]">{t("dvr.console.proVram")}</p>}
    </div>
  )
}

function OptionRow({ label, hint, on, onChange }: { label: string; hint: string; on: boolean; onChange(on: boolean): void }) {
  return (
    <div className="flex items-start justify-between gap-4 px-4 py-3.5">
      <span className="min-w-0">
        <span className="block text-[13.5px] font-semibold text-fg">{label}</span>
        <span className="mt-1 block text-[12px] leading-relaxed text-fg-3">{hint}</span>
      </span>
      <span className="mt-0.5 shrink-0"><Toggle on={on} onChange={onChange} label={label} /></span>
    </div>
  )
}

function PortOptions({ p }: { p: Project }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const own = usePortSettings(p).view
  const global = useStore((s) => s.snap?.settings.extra_env ?? "")
  const switches = p.launch.switches ?? global
  const g = p.launch.graphics
  const portSwitches = PORT_SWITCHES.map((s) => (s.id === "fastStart" ? { ...s, fallback: !!p.fast_start_auto } : s))
  const beside = portSwitches.filter((s) => s.beside && offered(s, p.port_switches))
  const close = useCallback(() => setOpen(false), [])
  return (
    <>
      <button type="button" onClick={() => setOpen(true)} className="col-span-2 flex w-full items-center justify-between gap-3 rounded-[14px] border border-white/10 bg-white/[0.04] px-4 py-3 text-[14px] font-semibold transition hover:bg-white/[0.08]">
        <span className="flex min-w-0 items-center gap-2.5"><SlidersHorizontal className="size-4 shrink-0 text-fg-3" /><span className="truncate">{t("dvr.portOptions.title")}</span></span>
        <PanelRightOpen className="size-4 shrink-0 text-fg-3" />
      </button>
      <Drawer open={open} onClose={close} title={own ? t("dvr.portSettings.title", { launcher: own.launcher }) : t("dvr.portOptions.title")}>
        {own ? (
          <>
            <PortSettingsGroups project={p} heading={false} />
            {beside.length > 0 && (
              <div className="mt-6 divide-y divide-white/[0.06] overflow-hidden rounded-xl bg-white/[0.035]">
                {beside.map((s) => (
                  <OptionRow key={s.id} label={t(`dvr.portOptions.${s.id}`)} hint={t(`dvr.portOptions.${s.id}Hint`)} on={portSwitchOn(switches, s)} onChange={(on) => void run({ type: "set_project_switches", repo: p.repo, value: portSwitchesValue(p.launch.switches, global, s, on) })} />
                ))}
              </div>
            )}
          </>
        ) : (
          <div className="space-y-4">
            <p className="text-[13px] leading-relaxed text-fg-3">{t("dvr.portOptions.lead")}</p>
            <div className="divide-y divide-white/[0.06] overflow-hidden rounded-xl bg-white/[0.035]">
              {portSwitches.filter((s) => offered(s, p.port_switches)).map((s) => (
                <OptionRow key={s.id} label={t(`dvr.portOptions.${s.id}`)} hint={t(`dvr.portOptions.${s.id}Hint`)} on={portSwitchOn(switches, s)} onChange={(on) => void run({ type: "set_project_switches", repo: p.repo, value: portSwitchesValue(p.launch.switches, global, s, on) })} />
              ))}
              <OptionRow label={t("dvr.portOptions.skip")} hint={t("dvr.portOptions.skipHint")} on={g.runtime.skip_intro} onChange={(skip_intro) => void run({ type: "set_project_graphics", repo: p.repo, graphics: { ...g, runtime: { ...g.runtime, skip_intro } } })} />
            </div>
            <p className="text-[11.5px] text-fg-4">{t("dvr.portOptions.hint")}</p>
          </div>
        )}
      </Drawer>
    </>
  )
}

function ProblemCard({ p }: { p: Project }) {
  const t = useT()
  const job = useStore((s) => lastJob(p, s.snap?.job ?? null))
  const [hidden, setHidden] = useState<number | null>(null)
  const [mods, setMods] = useState(0)
  const problem = job && !job.running ? job.problem : null
  const played = problem?.during === "play" && job ? job.generation : null
  useEffect(() => {
    setMods(0)
    if (played === null) return
    void act<{ count: number }>({ type: "running_mods", repo: p.repo }).then((state) => setMods(state?.count ?? 0)).catch(() => setMods(0))
  }, [played, p.repo])
  if (!job || !problem || hidden === job.generation) return null
  const reinstall = problem.group === "port_files"
  const plain = problem.group === "antivirus" ? "unknown" : problem.group
  const said = problem.detail && plain === "unknown" ? problem.detail : t(`dvr.problem.groups.${plain}`)
  const action = reinstall || problem.group === "agility" || problem.group === "game_files" ? "install" : problem.group === "driver" ? "driver" : "fix"
  return (
    <div role="alert" className="mt-3 w-[320px] rounded-[14px] border border-[#ff7a7a]/30 bg-[#ff7a7a]/[0.07] p-4">
      <div className="flex items-start gap-3">
        <TriangleAlert className="mt-0.5 size-5 shrink-0 text-[#ff9b9b]" />
        <div className="min-w-0 flex-1">
          <p className="text-[14px] font-semibold text-fg">{t(`dvr.problem.during.${problem.during}`, { name: p.name })}</p>
          <p className="mt-1 text-[12.5px] leading-relaxed text-fg-2 [overflow-wrap:anywhere]" dir="auto">{said}</p>
          {problem.detail && plain !== "unknown" && <p className="mt-1.5 text-[11.5px] leading-relaxed text-fg-3 [overflow-wrap:anywhere]" dir="auto">{problem.detail}</p>}
          {problem.group !== "antivirus" && (
            <button type="button" onClick={() => void run({ type: reinstall ? "install" : "fix", repo: p.repo })} className="mt-3 rounded-[10px] bg-white/[0.12] px-3.5 py-2 text-[13px] font-semibold text-fg transition hover:bg-white/[0.18]">
              {t(`dvr.problem.actions.${action}`)}
            </button>
          )}
          {mods > 0 && (
            <div className="mt-3 border-t border-white/[0.08] pt-3">
              <p className="text-[12px] leading-relaxed text-fg-3">{t("dvr.withoutMods.maybe")}</p>
              <button type="button" onClick={() => void playWithoutMods(p.repo)} className="mt-2 rounded-[10px] bg-white/[0.12] px-3.5 py-2 text-[13px] font-semibold text-fg transition hover:bg-white/[0.18]">
                {t("dvr.withoutMods.play")}
              </button>
            </div>
          )}
        </div>
        <button type="button" onClick={() => setHidden(job.generation)} aria-label={t("dvr.problem.dismiss")} title={t("dvr.problem.dismiss")} className="grid size-7 shrink-0 place-items-center rounded-md text-fg-3 transition hover:bg-white/[0.08] hover:text-fg">
          <X className="size-4" />
        </button>
      </div>
    </div>
  )
}

function WarmButton({ p }: { p: Project }) {
  const t = useT()
  const busy = useStore((s) => !!s.snap?.job.running)
  const filesOk = useStore((s) => !!s.snap?.files.ok)
  return (
    <button type="button" disabled={busy || !filesOk} onClick={() => void run({ type: "warm", repo: p.repo })} className="col-span-2 flex w-full items-center gap-3 rounded-[14px] border border-[#f6cf7f]/30 bg-[#f6cf7f]/[0.07] px-4 py-3 text-start transition hover:bg-[#f6cf7f]/[0.12] disabled:opacity-50">
      <Flame className="size-5 shrink-0 text-[#f6cf7f]" />
      <span className="min-w-0">
        <span className="block text-[14px] font-semibold">{t("library.menu.warm")}</span>
        <span className="block text-[12px] leading-snug text-fg-3">{t("dvr.home.warmHint")}</span>
      </span>
    </button>
  )
}

const KEYS = ["F5", "F6", "F7", "F8", "[ ]", "F9", "F10", "Alt+Enter"] as const
const KEY_TEXT = ["onFoot", "cursor", "firstPerson", "carCamera", "aim", "hud", "menu", "fullscreen"] as const

function switchOn(text: string, name: string) {
  return text.split("\n").some((line) => line.trim().replace(/\s+/g, "") === `${name}=1`)
}

function withSwitch(text: string, name: string, on: boolean) {
  const lines = text.split("\n").filter((line) => line.trim() && line.split("=")[0].trim() !== name)
  if (on) lines.push(`${name}=1`)
  return lines.join("\n")
}

function LarpTips({ p }: { p: Project }) {
  const t = useT()
  const global = useStore((s) => s.snap?.settings.extra_env ?? "")
  if (p.launch_profile !== "larp" || !p.repo.toLowerCase().includes("vodka")) return null
  const switches = p.launch.switches ?? global
  const wide = typeof window !== "undefined" && window.screen.width / Math.max(1, window.screen.height) >= 2.2
  const ultrawide = switchOn(switches, "LARP_ULTRAWIDE")
  return (
    <div className="rounded-2xl bg-white/[0.035] p-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h3 className="text-[15px] font-semibold">{t("dvr.tips.title")}</h3>
        {(wide || ultrawide) && (
          <button type="button" role="switch" aria-checked={ultrawide} onClick={() => void run({ type: "set_project_switches", repo: p.repo, value: withSwitch(switches, "LARP_ULTRAWIDE", !ultrawide) })} className={cn("h-8 rounded-full px-3.5 text-[12.5px] font-semibold transition", ultrawide ? "bg-[var(--dvr-accent)] text-white" : "bg-white/[0.08] text-fg-2 hover:bg-white/[0.14]")}>
            {t("dvr.tips.ultrawide")}
          </button>
        )}
      </div>
      <p className="mt-1 text-[12.5px] text-fg-3">{t("dvr.tips.first")}</p>
      <ul className="mt-4 grid grid-cols-2 gap-x-6 gap-y-2 xl:grid-cols-4">
        {KEYS.map((k, i) => (
          <li key={k} className="flex items-center gap-2.5 text-[12.5px] text-fg-2">
            <kbd className="min-w-[44px] rounded-md border border-white/15 bg-black/30 px-1.5 py-0.5 text-center font-mono text-[11.5px] text-fg" dir="ltr">{k}</kbd>
            {t(`dvr.tips.keys.${KEY_TEXT[i]}`)}
          </li>
        ))}
      </ul>
    </div>
  )
}

export function Details({ port, before }: { port?: Project; before?: React.ReactNode }) {
  const played = usePlayed()
  const p = port ?? played
  if (!p) return null
  return (
    <section className="space-y-4 px-10 pb-10">
      {before}
      <ShaderPrep p={p} />
      <LarpTips p={p} />
      <div className="rounded-2xl bg-white/[0.035] p-5">
        <ProjectTabs project={p} />
      </div>
    </section>
  )
}

function TopPorts({ onScreen }: { onScreen: (s: DvrScreen) => void }) {
  const t = useT()
  const best = useTopForYou(5)
  const percent = useBoardPercent()
  const all = useStore(useShallow((s) => (s.snap ? allProjects(s.snap) : []).filter((p) => !p.listing.nuked)))
  const items = best.length > 0 ? best.map((repo) => all.find((p) => p.repo === repo)).filter((p): p is NonNullable<typeof p> => !!p) : all.slice().sort((a, b) => (b.listing.stars ?? 0) - (a.listing.stars ?? 0)).slice(0, 5)
  const selected = useStore((s) => s.snap?.selected ?? null)
  if (items.length === 0) return null
  return (
    <section className="px-10 pb-10">
      <div className="mb-3 flex items-baseline justify-between">
        <h2 className="text-[13px] font-semibold uppercase tracking-[0.14em] text-fg-3">{best.length > 0 ? t("dvr.board.sortBest") : t("dvr.race.title")}</h2>
        <button type="button" onClick={() => onScreen("ports")} className="text-[13px] text-fg-3 hover:text-fg">{t("dvr.home.all")}</button>
      </div>
      <div className="grid grid-cols-5 gap-3">
        {items.map((p, i) => (
          <button key={p.repo} type="button" onClick={() => { openPortLater(p.repo); onScreen("ports") }} className={cn("group relative aspect-[4/3] overflow-hidden rounded-xl text-start ring-2 transition", p.repo === selected ? "ring-[var(--dvr-accent)]" : "ring-transparent hover:ring-white/20")}>
            <PortArt p={p} className="absolute inset-0 transition duration-500 group-hover:scale-105" avatar={false} />
            <span className="absolute start-2.5 top-2 font-display text-[13px] font-bold text-white/70">{String(i + 1).padStart(2, "0")}</span>
            <div className="absolute inset-x-3 bottom-2.5 flex items-end justify-between gap-2">
              <span className="truncate text-[14px] font-semibold"><bdi>{p.name}</bdi></span>
              {percent.has(p.repo) ? (
                <span className="shrink-0 rounded-md bg-black/50 px-1.5 py-0.5 font-display text-[12.5px] font-bold text-white" dir="ltr">{percent.get(p.repo)}%</span>
              ) : (
                <span className="inline-flex shrink-0 items-center gap-1 text-[12px] text-fg-2" dir="ltr"><Star className="size-3" />{p.listing.stars ?? 0}</span>
              )}
            </div>
          </button>
        ))}
      </div>
    </section>
  )
}

export function DvrHome({ onScreen }: { onScreen: (s: DvrScreen) => void }) {
  return (
    <div className="flex min-h-full flex-col">
      <Hero onScreen={onScreen} />
      <Details />
      <TopPorts onScreen={onScreen} />
    </div>
  )
}
