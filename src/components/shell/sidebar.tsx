import { AlertTriangle, BadgeCheck, CheckCircle2, PanelLeftClose, PanelLeftOpen, Plus, Search, SlidersHorizontal } from "lucide-react"
import { memo, useCallback, useEffect, useId, useMemo, useRef, useState } from "react"
import { Popover } from "radix-ui"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { Button } from "@/components/ui/button"
import { ContextMenuOn, MenuItem, MenuSeparator } from "@/components/ui/menu"
import { Segmented } from "@/components/ui/segmented"
import { Select } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { Tooltip } from "@/components/ui/tooltip"
import { LauncherUpdate } from "@/features/shared/launcher-update"
import { useT } from "@/i18n"
import { assess, mainGpu, SORTS, sortLabel, withSpec } from "@/lib/compat"
import { openLink, platformName } from "@/lib/api"
import { fps, gpuText, shortStage } from "@/lib/format"
import { type JobState, run, useAlias, useJob, useStore } from "@/lib/store"
import { useShallow } from "zustand/react/shallow"
import type { Project, Snapshot, SystemInfo } from "@/lib/types"
import { cn } from "@/lib/utils"
import { ProjectMenuItems } from "@/features/library/project-menu"
import { SettingsNav } from "@/features/settings/sections"
import { Brand } from "./brand"
import { BulkCard, PickBar, SelectionMenuItems, UpdateAll } from "./bulk"
import { pickable } from "./bulk-targets"
import { JobCard } from "./job-card"
import { sidebarGroups } from "./sidebar-groups"
import { Bone, SidebarSkeleton } from "./skeleton"
import { problemLine } from "@/features/library/vicemods"

const ROW = "[data-row]"

export function Sidebar() {
  const t = useT()
  
  const snap = useStore(
    useShallow((s) =>
      s.snap
        ? { list: s.snap.list, custom: s.snap.custom, settings: s.snap.settings, system: s.snap.system, selected: s.snap.selected, site: s.snap.brand.site }
        : null,
    ),
  )
  const job = useJob()
  const search = useStore((s) => s.search)
  const setSearch = useStore((s) => s.setSearch)
  const open = useStore((s) => s.open)
  const screenshot = useStore((s) => s.screenshot)
  const collapsed = useStore((s) => s.collapsed)
  
  
  const settingsPage = useStore((s) => s.view === "settings")
  const folded = collapsed && !settingsPage
  
  
  const mac = (useStore((s) => s.snap?.brand.platform) ?? platformName()) === "macos"
  const setCollapsed = useStore((s) => s.setCollapsed)
  const listRef = useRef<HTMLDivElement>(null)
  
  
  const updateFade = useCallback(() => {
    const el = listRef.current
    if (!el) return
    const below = el.scrollHeight - el.clientHeight - el.scrollTop
    el.style.setProperty("--fade-top", `${Math.min(Math.max(el.scrollTop, 0), 24)}px`)
    el.style.setProperty("--fade-bottom", `${Math.min(Math.max(below, 0), 32)}px`)
  }, [])
  useEffect(updateFade)
  useEffect(() => {
    const el = listRef.current
    if (!el) return
    const ro = new ResizeObserver(updateFade)
    ro.observe(el)
    
    el.addEventListener("transitionend", updateFade)
    return () => {
      ro.disconnect()
      el.removeEventListener("transitionend", updateFade)
    }
  }, [updateFade])
  const searchRef = useRef<HTMLInputElement>(null)
  
  const [cursor, setCursor] = useState<string | null>(null)

  const query = screenshot || collapsed ? "" : search.trim().toLowerCase()
  const filter = snap?.settings.gpu_filter ?? 0
  const loading = !snap || snap.list.status === "loading"
  const sections = useMemo(() => (snap ? sidebarGroups(snap, query, filter) : []), [snap?.list, snap?.custom, snap?.settings, query, filter])
  const order = sections.flatMap((s) => s.rows.map((p) => p.repo))
  const active = cursor && order.includes(cursor) ? cursor : snap?.selected && order.includes(snap.selected) ? snap.selected : order[0]
  
  const system = useMemo(() => (snap ? withSpec(snap.system, snap.settings) : null), [snap?.system, snap?.settings])
  const onRowFocus = useCallback((repo: string) => setCursor(repo), [])

  const rows = () => [...(listRef.current?.querySelectorAll<HTMLElement>(ROW) ?? [])]
  const onListKey = (e: React.KeyboardEvent) => {
    const all = rows()
    const i = all.indexOf(document.activeElement as HTMLElement)
    if (i < 0) return
    let next: number
    if (e.key === "ArrowDown") next = Math.min(i + 1, all.length - 1)
    else if (e.key === "ArrowUp") {
      if (i === 0 && searchRef.current) {
        e.preventDefault()
        searchRef.current.focus()
        return
      }
      next = Math.max(i - 1, 0)
    } else if (e.key === "Home") next = 0
    else if (e.key === "End") next = all.length - 1
    else return
    e.preventDefault()
    all[next]?.focus()
  }
  const onSearchKey = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowDown") {
      const target = listRef.current?.querySelector<HTMLElement>(`${ROW}[tabindex="0"]`) ?? rows()[0]
      if (target) {
        e.preventDefault()
        target.focus()
      }
    } else if (e.key === "Escape" && search) {
      e.preventDefault()
      e.stopPropagation()
      setSearch("")
    }
  }

  return (
    
    
    
    <aside
      className={cn(
        "relative h-full shrink-0 overflow-hidden bg-sidebar transition-[width] duration-[250ms] ease-out motion-reduce:transition-none [--edge:calc(var(--rail)/2-16px)]",
        mac ? "[--rail:92px]" : "[--rail:64px]",
        folded ? "w-(--rail)" : "w-[clamp(232px,22vw,272px)]",
      )}
    >
      <div
        dir={folded ? "ltr" : undefined}
        className="absolute inset-y-0 left-0 flex w-[clamp(232px,22vw,272px)] flex-col"
      >
      <div data-tauri-drag-region="deep" dir="ltr" className="drag flex h-[76px] shrink-0 items-end pl-(--edge)">
        {folded ? (
          <img src="/logo.svg" alt="DVR Launcher" className="ml-[2px] size-[28px] animate-[fade-in_200ms_ease-out] rounded-[7px]" draggable={false} />
        ) : (
          <span className="animate-[fade-in_250ms_ease-out]">
            <Brand size="lg" />
          </span>
        )}
      </div>

      
      <div
        inert={settingsPage}
        className={cn(
          "flex min-h-0 flex-1 flex-col transition-opacity duration-200 ease-out motion-reduce:transition-none",
          settingsPage && "pointer-events-none opacity-0",
        )}
      >
      {!collapsed && (
        
        
        <div className="shrink-0 animate-[fade-in_250ms_ease-out] pt-[24px] pe-[20px] ps-(--edge)">
          <div className="flex h-9 items-center rounded-md bg-fill-2 pe-1 transition-colors focus-within:bg-fill-3 focus-within:ring-2 focus-within:ring-accent/30 hover:bg-fill-3">
          <label className="relative block h-full min-w-0 flex-1">
            <Search className="pointer-events-none absolute top-1/2 start-2.5 size-4 -translate-y-1/2 text-fg-4" />
            <input
              ref={searchRef}
              value={screenshot ? "" : search}
              onChange={(e) => setSearch(e.target.value)}
              onKeyDown={onSearchKey}
              placeholder={t("shell.search")}
              aria-label={t("shell.search")}
              aria-controls="sidebar-projects"
              spellCheck={false}
              className="h-full w-full bg-transparent pe-2 ps-9 text-secondary text-fg placeholder:text-fg-4 focus-visible:outline-none"
            />
          </label>
          {snap ? <FilterMenu settings={snap.settings} system={snap.system} /> : <Bone className="size-7 shrink-0 rounded-[5px]" />}
          </div>
        </div>
      )}
      {collapsed && (
        
        
        <div dir="ltr" className="flex h-[60px] shrink-0 animate-[fade-in_200ms_ease-out] items-start pt-[16px] pl-[calc(var(--edge)-6px)]">
          <Tooltip label={t("shell.search")} side="right">
            <button
              type="button"
              aria-label={t("shell.search")}
              onClick={() => {
                setCollapsed(false)
                setTimeout(() => searchRef.current?.focus(), 0)
              }}
              className="grid size-[44px] cursor-pointer place-items-center rounded-[14px] text-fg-3 transition-colors hover:bg-fill-1 hover:text-fg focus-visible:bg-fill-2 focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)] focus-visible:outline-none"
            >
              <Search className="size-[20px]" strokeWidth={1.75} />
            </button>
          </Tooltip>
        </div>
      )}

      <div
        ref={listRef}
        id="sidebar-projects"
        aria-label={t("shell.list.label")}
        aria-busy={loading || undefined}
        onKeyDown={onListKey}
        onScroll={updateFade}
        className={cn(
          "min-h-0 flex-1 overflow-x-hidden overflow-y-auto pb-[24px] transition-[padding] duration-[250ms] ease-out motion-reduce:transition-none [scrollbar-width:none] [&::-webkit-scrollbar]:hidden",
          "[mask-image:linear-gradient(to_bottom,transparent,#000_var(--fade-top,0px),#000_calc(100%-var(--fade-bottom,0px)),transparent)]",
          collapsed ? "pt-[4px]" : "pt-[8px]",
        )}
      >
        {loading && !collapsed && <div className="px-[20px]"><SidebarSkeleton /></div>}
        {snap?.list.status === "error" && !collapsed && (
          <div className="mx-[20px] mt-4 rounded-lg border border-line bg-fill-1 p-3">
            <p className="text-secondary text-fg-2">{screenshot ? t("shell.list.loadFailed") : snap.list.error}</p>
            <Button size="sm" className="mt-2" onClick={() => void run({ type: "refresh_projects" })}>{t("common.retry")}</Button>
          </div>
        )}
        {snap && !query && !collapsed && <UpdateAll />}
        {snap &&
          sections.map((s, i) => (
            <Section key={s.id} title={t(`shell.list.sections.${s.id}`)} collapsed={collapsed} first={i === 0}>
              {s.rows.map((p) => (
                <li key={p.repo}>
                  <Row
                    project={p}
                    selected={snap.selected === p.repo}
                    job={p.build_job ?? (job?.repo === p.repo ? job : null)}
                    system={system}
                    site={snap.site}
                    collapsed={collapsed}
                    tabbable={p.repo === active}
                    onFocus={onRowFocus}
                  />
                </li>
              ))}
            </Section>
          ))}
        {snap?.list.status === "ready" && order.length === 0 && !collapsed && (
          <div className="px-[20px] pt-6">
            <p className="text-secondary text-fg-2">{query ? t("shell.list.noMatch", { query: search.trim() }) : t("shell.list.noneForCard")}</p>
            {query ? (
              <Button variant="ghost" size="sm" className="mt-2 -ms-3" onClick={() => setSearch("")}>{t("shell.list.clearSearch")}</Button>
            ) : filter !== 0 ? (
              <Button variant="ghost" size="sm" className="mt-2 -ms-3" onClick={() => void run({ type: "set_gpu_filter", value: 0 })}>{t("shell.list.showAllCards")}</Button>
            ) : null}
          </div>
        )}
      </div>

      <div className="shrink-0 pt-[22px] pe-[14px] pb-[22px] ps-(--edge)">
        {!collapsed && (
          <div className="mb-[14px] space-y-2 empty:hidden">
            <LauncherUpdate />
            <PickBar />
            <BulkCard />
            <JobCard />
          </div>
        )}
        <div dir={collapsed ? "ltr" : undefined} className="flex items-center gap-3">
          <Tooltip label={collapsed ? t("shell.list.unfold") : t("shell.list.fold")} side="right">
            <button
              type="button"
              aria-label={collapsed ? t("shell.list.unfold") : t("shell.list.fold")}
              aria-expanded={!collapsed}
              onClick={() => setCollapsed(!collapsed)}
              
              className="-m-[6px] grid size-[44px] shrink-0 cursor-pointer place-items-center rounded-[14px] text-fg-2 transition-colors hover:bg-fill-1 hover:text-fg focus-visible:bg-fill-2 focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)] focus-visible:outline-none"
            >
              {collapsed ? <PanelLeftOpen className="size-[24px]" strokeWidth={1.5} /> : <PanelLeftClose className="size-[24px]" strokeWidth={1.5} />}
            </button>
          </Tooltip>
          {!collapsed && !screenshot && (
            <Button variant="ghost" size="sm" className="min-w-0 flex-1 animate-[fade-in_250ms_ease-out] justify-start gap-2 px-2 text-fg-2 hover:text-fg" onClick={() => open({ kind: "import" })}>
              <Plus className="size-4!" /> <span className="truncate">{t("shell.list.import")}</span>
            </Button>
          )}
        </div>
      </div>
      </div>

      <div
        inert={!settingsPage}
        className={cn(
          "absolute inset-x-0 top-[76px] bottom-0 transition-opacity duration-200 ease-out motion-reduce:transition-none",
          settingsPage ? "opacity-100 delay-75" : "pointer-events-none opacity-0",
        )}
      >
        <SettingsNav />
      </div>
      </div>
    </aside>
  )
}

function Section({ title, collapsed, first, children }: { title: string; collapsed: boolean; first: boolean; children: React.ReactNode }) {
  const id = useId()
  
  
  
  return (
    <section aria-labelledby={id}>
      <div
        className={cn(
          "relative overflow-hidden transition-[height] duration-[250ms] ease-out motion-reduce:transition-none",
          collapsed ? (first ? "h-0" : "h-[25px]") : first ? "h-[34px]" : "h-[40px]",
        )}
      >
        <h2
          id={id}
          className={cn(
            "absolute bottom-[6px] start-0 ps-(--edge) text-[11px] leading-[16px] font-semibold tracking-[0.12em] whitespace-nowrap text-fg-4 uppercase transition-opacity duration-200",
            collapsed && "opacity-0",
          )}
        >
          {title}
        </h2>
        {!first && (
          <div
            aria-hidden
            className={cn(
              "absolute top-[12px] left-[calc(var(--rail)/2-12px)] h-px w-6 bg-fill-3 transition-opacity duration-200",
              collapsed ? "opacity-100" : "opacity-0",
            )}
          />
        )}
      </div>
      <ul role="list">{children}</ul>
    </section>
  )
}

type RowProps = {
  project: Project
  selected: boolean
  job: Pick<JobState, "running" | "stage" | "stage_kind"> | null
  
  system: SystemInfo | null
  site: string
  collapsed: boolean
  tabbable: boolean
  onFocus(repo: string): void
}

function systemName(os: string): string {
  return ({ windows: "Windows", macos: "macOS", linux: "Linux" } as Record<string, string>)[os] ?? os
}

const Row = memo(function Row({ project: p, selected, job, system, site, collapsed, tabbable, onFocus }: RowProps) {
  const t = useT()
  const alias = useAlias()(p)
  const setView = useStore((s) => s.setView)
  const picked = useStore((s) => s.picked.includes(p.repo))
  
  const ofSelection = useStore((s) => picked && s.picked.length > 1)
  const togglePick = useStore((s) => s.togglePick)
  const platform = useStore((s) => s.snap?.brand.platform)
  const working = !!job?.running
  let line: React.ReactNode
  let tone = "text-fg-3"
  let warning: string | null = null
  let badge: { label: string; tone: "warn" | "bad" } | null = null
  
  if (working) {
    line = <><Spinner className="size-3 text-accent-fg" /> {shortStage(job.stage_kind, job.stage)}</>
    tone = "text-accent-fg"
  } else if (job?.stage_kind === "update_failed" || job?.stage_kind === "failed") {
    line = <><AlertTriangle className="size-3 shrink-0" /> {shortStage(job.stage_kind, job.stage)}</>
    tone = "text-bad"
  } else if (p.listing.nuked) {
    line = t(p.installed ? "shell.row.keptCopy" : "shell.row.takenDown")
    tone = "text-warn"
  } else if (p.kind === "zip") {
    line = t("shell.row.imported")
  } else if (p.custom) {
    line = p.installed ? t("shell.row.installedByLink") : t("shell.row.byLink")
  } else {
    const f = fps(p)
    
    const verdict = assess(p, system)
    if (verdict.level === "concern") warning = verdict.warning ?? t("shell.row.mayNotRun")
    const parts = [f != null ? `${f} fps` : null, p.gpu.length ? gpuText(p.gpu) : null].filter(Boolean)
    line = parts.join(" · ") || t("shell.row.notMeasured")
    
    if (p.listing.mirror) line = [line, t("shell.row.mirror")].join(" · ")
    
    const os = p.listing.activity?.os
    if (os && os !== platform) line = [line, t("shell.row.otherSystem", { system: systemName(os) })].join(" · ")
  }
  
  const failedJob = job?.stage_kind === "update_failed" || job?.stage_kind === "failed"
  if (!working && !failedJob && !p.listing.nuked && p.vicemods?.preset_name)
    line = t("library.mods.subtitle", { preset: p.vicemods.preset_name, count: p.vicemods.count })
  
  if (!warning && p.vicemods?.problem) warning = problemLine(t, p.vicemods.problem)
  
  if (!working && p.listing.nuked) badge = { label: t("shell.row.badgeDown"), tone: "bad" }
  else if (!working && p.update) badge = { label: t("shell.row.badgeUpdate"), tone: "warn" }
  const button = (
    <button
      type="button"
      data-row
      dir={collapsed ? "ltr" : undefined}
      tabIndex={tabbable ? 0 : -1}
      onFocus={() => onFocus(p.repo)}
      aria-current={selected ? "true" : undefined}
      aria-label={collapsed ? alias.name : undefined}
      aria-description={picked ? t("shell.bulk.picked", { count: 1 }) : undefined}
      onClick={(e) => {
        
        if ((e.ctrlKey || e.metaKey) && pickable(p)) {
          togglePick(p.repo)
          return
        }
        
        if (p.listing.nuked && !p.installed) {
          openLink(p.listing.id ? `${site}/projects/${p.listing.id}` : site)
          return
        }
        setView("library")
        void run({ type: "select", repo: p.repo })
      }}
      className={cn(
        "group relative flex h-[52px] cursor-pointer items-center gap-[12px] pe-[20px] ps-(--edge) text-start outline-none",
        
        collapsed ? "w-(--rail)" : "w-full",
      )}
    >
      <span
        className={cn(
          
          
          "absolute inset-y-[4px] transition-[width,background-color] duration-[250ms] ease-out motion-reduce:transition-none",
          "group-focus-visible:bg-fill-2 group-focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)]",
          collapsed ? "left-[calc(var(--edge)-6px)] w-[44px] rounded-[14px]" : "start-[calc(var(--edge)-6px)] w-[calc(100%-var(--edge)-4px)] rounded-lg",
          selected ? "bg-fill-2" : "group-hover:bg-fill-1",
        )}
      />
      <span className="relative flex">
        <ProjectAvatar project={p} owner={alias.owner} size={32} />
        {collapsed && working && <span className="absolute -top-[3px] -right-[3px] size-2.5 rounded-full bg-accent ring-2 ring-sidebar" />}
        {picked && <CheckCircle2 aria-hidden className="absolute -right-1 -bottom-1 size-4 rounded-full bg-accent text-white" />}
      </span>
      {!collapsed && (
        <>
          <span className="relative min-w-0 flex-1 animate-[fade-in_250ms_ease-out]">
            <span className="flex items-center gap-1">
              <Name text={alias.name} className={selected ? "font-semibold text-fg" : "text-fg/85 group-hover:text-fg"} />
              {p.verified && <BadgeCheck aria-label={t("shell.row.verified")} className="size-3.5 shrink-0 text-accent-fg" />}
              {warning && (
                <Tooltip label={warning} side="right">
                  <AlertTriangle aria-label={warning} className="size-3.5 shrink-0 text-warn" />
                </Tooltip>
              )}
              {p.activity?.pending && !working && <span className="ms-1 size-1.5 shrink-0 rounded-full bg-fg-3" aria-label={p.activity.pending} />}
            </span>
            <span className={cn("mt-[3px] flex items-center gap-1 truncate text-[12px] leading-[16px] [unicode-bidi:plaintext]", tone)}>{line}</span>
          </span>
          {p.personal_fps != null && (
            <span className="relative shrink-0 rounded-md bg-fill-2 px-1.5 py-0.5 text-[11px] tabular-nums text-fg-2" title={t("library.hero.personalFps")}>
              {p.personal_fps.toFixed(1)} fps
            </span>
          )}
          {badge && (
            <span
              className={cn(
                "relative grid h-[18px] shrink-0 place-items-center rounded-[4px] border px-[6px] ps-[calc(6px+0.1em)] text-[9px] leading-none font-bold tracking-[0.1em]",
                badge.tone === "warn" && "border-warn/70 text-warn",
                badge.tone === "bad" && "border-bad/70 text-bad",
              )}
            >
              {badge.label}
            </span>
          )}
        </>
      )}
    </button>
  )
  
  const items = ofSelection ? (
    <SelectionMenuItems />
  ) : (
    <>
      <ProjectMenuItems project={p} withUpdate />
      {pickable(p) && (
        <>
          <MenuSeparator />
          <MenuItem onSelect={() => togglePick(p.repo)}>
            <CheckCircle2 /> {t(picked ? "shell.bulk.unpick" : "shell.bulk.pick")}
          </MenuItem>
        </>
      )}
    </>
  )
  
  
  return (
    <ContextMenuOn items={items}>
      <div>
        <Tooltip label={alias.name} side="right" disabled={!collapsed}>
          {button}
        </Tooltip>
      </div>
    </ContextMenuOn>
  )
})

const FilterMenu = memo(function FilterMenu({ settings, system }: { settings: Snapshot["settings"]; system: Snapshot["system"] }) {
  const t = useT()
  const s = settings
  const [open, setOpen] = useState(false)
  const [advanced, setAdvanced] = useState(false)
  const changed = [s.gpu_filter !== 0, s.show_nuked, s.list_sort !== 0, s.list_tier !== 0, s.spec_ram_gb != null || s.spec_vram_gb != null].filter(Boolean).length
  const setList = (next: { show_nuked?: boolean; sort?: number; tier?: number }) =>
    void run({
      type: "set_list_options",
      show_nuked: next.show_nuked ?? s.show_nuked,
      sort: next.sort ?? s.list_sort,
      tier: next.tier ?? s.list_tier,
    })
  const tiers = [
    { value: "0", label: t("shell.filter.tiers.all") },
    { value: "1", label: t("shell.filter.tiers.tracked") },
    { value: "2", label: t("shell.filter.tiers.watchlist") },
  ] as const
  const cards = [
    { value: "0", label: t("shell.filter.allCards") },
    { value: "1", label: "NVIDIA" },
    { value: "2", label: "AMD" },
  ] as const
  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <button
          type="button"
          aria-label={changed ? t("shell.filter.buttonOn", { count: changed }) : t("shell.filter.button")}
          title={t("shell.filter.button")}
          className={cn(
            "relative grid size-7 shrink-0 cursor-pointer place-items-center rounded-[5px] text-fg-3 transition-colors hover:bg-fill-2 hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/40",
            (open || changed > 0) && "text-fg",
            open && "bg-fill-3",
          )}
        >
          <SlidersHorizontal className="size-4" />
          
          {changed > 0 && <span aria-hidden className="absolute top-[5px] right-[5px] size-[6px] rounded-full bg-accent" />}
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          align="start"
          sideOffset={6}
          collisionPadding={12}
          className="z-50 max-h-[min(640px,80vh)] w-[248px] space-y-4 overflow-y-auto rounded-xl border border-line-2 bg-raised p-3.5 text-body text-fg shadow-[0_12px_36px_rgb(0_0_0/0.5)] outline-none"
        >
          <label className="flex items-center justify-between gap-3">
            <span>{t("shell.filter.showTakenDown")}</span>
            <Switch checked={s.show_nuked} onCheckedChange={(v) => setList({ show_nuked: v })} aria-label={t("shell.filter.showTakenDown")} />
          </label>
          <div className="space-y-1.5">
            <span className="text-caption font-semibold text-fg-2">{t("shell.filter.sort")}</span>
            <Select
              label={t("shell.filter.sort")}
              value={String(s.list_sort)}
              options={SORTS.map((id, i) => ({ value: String(i), label: sortLabel(id) }))}
              onChange={(v) => setList({ sort: Number(v) })}
              className="w-full"
            />
          </div>
          <div className="space-y-1.5">
            <span className="text-caption font-semibold text-fg-2">{t("shell.filter.tier")}</span>
            <Segmented
              label={t("shell.filter.tier")}
              size="sm"
              className="flex w-full"
              value={String(s.list_tier) as "0" | "1" | "2"}
              options={tiers}
              onChange={(v) => setList({ tier: Number(v) })}
            />
          </div>
          <div className="space-y-1.5">
            <span className="text-caption font-semibold text-fg-2">{t("shell.filter.cards")}</span>
            <Segmented
              label={t("shell.filter.cards")}
              size="sm"
              className="flex w-full"
              value={String(s.gpu_filter) as "0" | "1" | "2"}
              options={cards}
              onChange={(v) => void run({ type: "set_gpu_filter", value: Number(v) })}
            />
          </div>
          <div className="space-y-2 border-t border-line pt-3">
            <button
              type="button"
              aria-expanded={advanced}
              onClick={() => setAdvanced(!advanced)}
              className="flex w-full items-center justify-between text-caption font-semibold text-fg-2 hover:text-fg"
            >
              {t("shell.filter.advanced")}
              <span aria-hidden>{advanced ? "−" : "+"}</span>
            </button>
            {advanced && <SpecFields settings={settings} system={system} />}
          </div>
          {changed > 0 && (
            <Button
              variant="ghost"
              size="sm"
              className="w-full"
              onClick={() => {
                void run({ type: "set_list_options", show_nuked: false, sort: 0, tier: 0 })
                void run({ type: "set_gpu_filter", value: 0 })
                void run({ type: "set_spec", ram_gb: null, vram_gb: null })
              }}
            >
              {t("shell.filter.reset")}
            </Button>
          )}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  )
})

function SpecFields({ settings, system }: { settings: Snapshot["settings"]; system: Snapshot["system"] }) {
  const t = useT()
  const s = settings
  const ram = system?.ram_gb ?? null
  const vram = mainGpu(system)?.vram_gb ?? null
  const save = (ram_gb: number | null, vram_gb: number | null) => void run({ type: "set_spec", ram_gb, vram_gb })
  return (
    <div className="space-y-2">
      <p className="text-caption text-fg-3">{t("shell.filter.specHint")}</p>
      <SpecInput label={t("shell.filter.ram")} value={s.spec_ram_gb} detected={ram} onCommit={(v) => save(v, s.spec_vram_gb)} />
      <SpecInput label={t("shell.filter.vram")} value={s.spec_vram_gb} detected={vram} onCommit={(v) => save(s.spec_ram_gb, v)} />
    </div>
  )
}

function SpecInput({
  label,
  value,
  detected,
  onCommit,
}: {
  label: string
  value: number | null
  detected: number | null
  onCommit(value: number | null): void
}) {
  const t = useT()
  const [text, setText] = useState(value == null ? "" : String(value))
  useEffect(() => setText(value == null ? "" : String(value)), [value])
  const commit = () => {
    const n = Number(text.replace(",", "."))
    onCommit(text.trim() !== "" && n > 0 ? n : null)
  }
  return (
    <label className="flex items-center justify-between gap-3">
      <span>{label}</span>
      <input
        inputMode="decimal"
        value={text}
        placeholder={detected != null ? String(detected) : t("common.unknown")}
        onChange={(e) => setText(e.target.value)}
        onBlur={commit}
        onKeyDown={(e) => {
          if (e.key === "Enter") commit()
        }}
        aria-label={label}
        className="h-8 w-24 rounded-md border border-line bg-fill-1 px-2 text-right text-secondary text-fg placeholder:text-fg-3 focus-visible:border-accent/60 focus-visible:outline-none"
      />
    </label>
  )
}

function Name({ text, className }: { text: string; className?: string }) {
  const [el, setEl] = useState<HTMLSpanElement | null>(null)
  const [cut, setCut] = useState(false)
  useEffect(() => {
    if (!el) return
    const check = () => setCut(el.scrollWidth > el.clientWidth + 1)
    check()
    const ro = new ResizeObserver(check)
    ro.observe(el)
    return () => ro.disconnect()
  }, [el, text])
  const name = (
    <span ref={setEl} className={cn("truncate text-body font-medium", className)}>
      {text}
    </span>
  )
  return cut ? <Tooltip label={text} side="right">{name}</Tooltip> : name
}
