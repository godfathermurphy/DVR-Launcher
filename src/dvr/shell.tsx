import { type CSSProperties, useEffect, useLayoutEffect, useRef, useState } from "react"
import { Direction } from "radix-ui"
import { Toaster, toast } from "sonner"
import { motion } from "motion/react"
import { useShallow } from "zustand/react/shallow"
import { Boxes, Gauge, Home, Layers, PanelLeftClose, PanelLeftOpen, Puzzle, Save, Settings } from "lucide-react"
import { WindowControls } from "@/components/shell/window-controls"
import { DvrNeon } from "@/components/fx/dvr-neon"
import { Tooltip, TooltipProvider } from "@/components/ui/tooltip"
import { Dialogs } from "@/features/dialogs/dialogs"
import { ShareDialog } from "@/features/bench/share-dialog"
import { useSharePrompt } from "@/features/bench/share-prompt"
import { useAutoplay } from "@/features/library/autoplay"
import { LauncherUpdate } from "@/features/shared/launcher-update"
import { JobCard } from "@/components/shell/job-card"
import { OfflineStrip } from "@/components/shell/offline-strip"
import { isRtl, useLocale, useT } from "@/i18n"
import { act, getBackend, inTauri, openLink, platformName } from "@/lib/api"
import { startPlay } from "@/features/library/primary-action"
import { allProjects, run, scheduleRefresh, useStore } from "@/lib/store"
import { cn } from "@/lib/utils"
import type { FoundSpot } from "@/lib/types"
import { imageKey, loadPortImages } from "./art"
import { PortFace } from "./pictos"
import { DISCORD_INVITE, DiscordMark } from "./brands"
import { DvrHome } from "./home"
import { DvrPorts, openPortLater } from "./ports"
import { jumpToTab } from "@/features/library/project-tabs"
import { DvrPc } from "./pc"
import { DvrMods } from "./mods"
import { DvrProgress } from "./progress"
import { DvrRuntime, RuntimeGate } from "./runtimes"
import { DvrSettings, openFoldersLater } from "./settings"
import { UpdateBell, UpdateWatch, WhatsNewSheet } from "./updates"
import { usePlayed } from "./parts"
import { useGameOffer } from "./game-offer"
import { StoryGuard } from "./story"
import { CacheOfferDialog } from "./cache-offer"
import { PerfPlayDialog } from "./perf-check"
import { BroughtOverNotice } from "./brought-over"
import { PlayDock, useDocked } from "./play-dock"
import { StoryBlockedDialog } from "./story-blocked"
import { Welcome } from "./welcome"
import { ViceCityNeon } from "@/components/fx/dvr-neon"

export type DvrScreen = "home" | "ports" | "pc" | "runtime" | "mods" | "progress" | "settings"

const NAV: { id: DvrScreen; icon: typeof Home }[] = [
  { id: "home", icon: Home },
  { id: "ports", icon: Layers },
  { id: "pc", icon: Gauge },
  { id: "runtime", icon: Boxes },
  { id: "mods", icon: Puzzle },
  { id: "progress", icon: Save },
  { id: "settings", icon: Settings },
]

const RAIL_KEY = "dvrlauncher.rail.small"
const NO_SPOTS: FoundSpot[] = []

function Rail({ screen, onScreen }: { screen: DvrScreen; onScreen: (s: DvrScreen) => void }) {
  const t = useT()
  const ports = useStore(useShallow((s) => (s.snap ? allProjects(s.snap).filter((p) => p.installed) : [])))
  const selected = useStore((s) => s.snap?.selected ?? null)
  const playing = useStore((s) => (s.snap?.job.running && s.snap.job.stage_kind === "playing" ? s.snap.job.repo : null))
  const closing = useStore((s) => !!s.snap?.job.stopped)
  const spots = useStore((s) => s.snap?.found_elsewhere ?? NO_SPOTS)
  const [small, setSmall] = useState(() => localStorage.getItem(RAIL_KEY) === "1")
  const chosen = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    chosen.current?.scrollIntoView({ block: "nearest" })
  }, [selected, ports.length, small])
  const toggle = () => {
    setSmall(!small)
    localStorage.setItem(RAIL_KEY, small ? "0" : "1")
  }
  const label = (text: string, node: React.ReactNode) => (small ? <Tooltip label={text} side="right">{node}</Tooltip> : node)
  const sub = (repo: string, update: string | null, playtime: string | null) => {
    if (playing === repo) return closing ? <span className="text-fg-2">{t("dvr.ready.closing")}</span> : <span className="text-[#7ee6bf]">{t("dvr.ready.running")}</span>
    if (update) return <span className="text-[var(--dvr-accent-text)]">{t("dvr.update.available")}</span>
    if (playtime) return t("dvr.nav.played", { time: playtime })
    const spot = spots.find((f) => f.repo === repo)
    if (spot) return spot.launcher ? t("dvr.home.from", { launcher: spot.launcher }) : t("dvr.home.fromPc")
    return null
  }
  return (
    <nav aria-label={t("dvr.nav.label")} className={cn("relative z-40 flex shrink-0 flex-col gap-1 border-e border-[var(--dvr-hair)] bg-[var(--dvr-rail)] py-3 transition-[width] duration-200 rtl:pt-12", small ? "w-[68px] items-center" : "w-[236px] px-3")}>
      <div data-tauri-drag-region className="drag absolute inset-x-0 top-0 hidden h-11 rtl:block" />
      <div className={cn("mb-3 flex items-center", small ? "flex-col gap-2" : "gap-2.5 px-1")}>
        <button type="button" onClick={() => onScreen("home")} aria-label={t("dvr.nav.home")} className="shrink-0">
          <DvrNeon size={44} className="-m-[3px]" />
        </button>
        {!small && (
          <div className="min-w-0 flex-1 leading-tight">
            <div className="truncate font-display text-[15px] font-extrabold tracking-tight" dir="ltr">DVR Launcher</div>
            <div className="truncate text-[11px] text-fg-3">{t("dvr.tagline")}</div>
          </div>
        )}
        <button type="button" onClick={toggle} aria-label={small ? t("dvr.nav.expand") : t("dvr.nav.collapse")} title={small ? t("dvr.nav.expand") : t("dvr.nav.collapse")} className="grid size-8 shrink-0 place-items-center rounded-lg text-fg-3 transition hover:bg-white/[0.06] hover:text-fg">
          {small ? <PanelLeftOpen className="size-4 rtl:-scale-x-100" /> : <PanelLeftClose className="size-4 rtl:-scale-x-100" />}
        </button>
      </div>
      {NAV.map(({ id, icon: Icon }) => {
        const on = id === screen
        const text = t(`dvr.nav.${id}`)
        return (
          <div key={id} className={small ? "" : "w-full"}>
            {label(
              text,
              <button type="button" onClick={() => onScreen(id)} aria-label={text} aria-current={on ? "page" : undefined} className={cn("group relative flex items-center transition-colors", small ? "size-11 justify-center" : "h-10 w-full gap-3 px-3.5", on ? "text-white" : "text-fg-3 hover:text-fg")}>
                {on ? <motion.span layoutId="dvr-rail-on" transition={{ type: "spring", stiffness: 460, damping: 36 }} className="dvr-rail-on absolute inset-0" /> : <span aria-hidden className="dvr-rail-on absolute inset-0 opacity-0 transition-opacity duration-150 group-hover:opacity-100" data-hover />}
                <Icon className={cn("relative size-[19px] shrink-0 transition-transform duration-200", !on && "group-hover:scale-110")} strokeWidth={on ? 2.2 : 1.8} aria-hidden />
                {!small && <span className={cn("relative truncate text-[14px]", on ? "font-bold" : "font-medium")}>{text}</span>}
              </button>,
            )}
          </div>
        )
      })}
      {ports.length > 0 && (small ? <span className="my-2 h-px w-7 bg-white/10" /> : <div className="mt-4 mb-2 flex items-center gap-2.5 px-3 text-[12.5px] font-semibold text-fg-3">{t("dvr.nav.myPorts")}<span className="h-px flex-1 bg-white/10" /><span className="tabular-nums text-fg-4">{ports.length}</span></div>)}
      <div className={cn("flex min-h-0 flex-col overflow-y-auto pb-4 [mask-image:linear-gradient(#000_calc(100%_-_20px),transparent)] [scrollbar-width:none]", small ? "items-center gap-2" : "gap-1")}>
        {ports.map((p) => {
          const on = p.repo === selected
          const open = () => { void run({ type: "select", repo: p.repo }); onScreen("home") }
          if (small) {
            return (
              <Tooltip key={p.repo} label={p.name} side="right">
                <button ref={on ? chosen : undefined} type="button" onClick={open} aria-label={p.name} className={cn("relative size-11 shrink-0 transition-opacity", !on && "opacity-65 hover:opacity-100")}>
                  <PortFace p={p} on={on} />
                  {(p.update || playing === p.repo) && <span className={cn("absolute end-1 top-1 size-2 rounded-full ring-2 ring-black", playing === p.repo ? "bg-[#35d49a]" : "bg-[var(--dvr-accent)]")} />}
                </button>
              </Tooltip>
            )
          }
          const line = sub(p.repo, p.update, p.playtime)
          return (
            <button key={p.repo} ref={on ? chosen : undefined} type="button" onClick={open} className="group relative flex w-full items-center gap-3 p-1.5 text-start">
              <span aria-hidden data-hover={!on || undefined} className={cn("dvr-rail-on absolute inset-0 transition-opacity duration-150", !on && "opacity-0 group-hover:opacity-100")} />
              <span className={cn("relative size-11 shrink-0 transition-opacity", !on && "opacity-80 group-hover:opacity-100")}>
                <PortFace p={p} on={on} />
                {(p.update || playing === p.repo) && <span className={cn("absolute -end-0.5 -top-0.5 size-2.5 rounded-full ring-2 ring-[var(--dvr-rail)]", playing === p.repo ? "bg-[#35d49a]" : "bg-[var(--dvr-accent)]")} />}
              </span>
              <span className="relative min-w-0 flex-1 leading-tight">
                <span className={cn("block truncate text-[13.5px]", on ? "font-bold text-white" : "font-semibold text-fg-2 group-hover:text-fg")}><bdi>{p.name}</bdi></span>
                {line && <span className="mt-0.5 block truncate text-[11.5px] text-fg-3" dir="auto">{line}</span>}
              </span>
            </button>
          )
        })}
      </div>
      <div className={cn("mt-auto pt-2", small ? "" : "w-full")}>
        {!small && <ViceCityNeon width={160} className="mx-auto mb-1" />}
        {label(
          t("dvr.set.discordServer"),
          <button type="button" onClick={() => openLink(DISCORD_INVITE)} aria-label={t("dvr.set.discordServer")} className={cn("flex shrink-0 items-center rounded-xl text-[#8f98ff] transition hover:bg-[#5865f2] hover:text-white", small ? "size-11 justify-center" : "h-10 w-full gap-3 px-3")}>
            <DiscordMark className="size-[20px] shrink-0" />
            {!small && <span className="truncate text-[13.5px] font-medium">{t("dvr.set.discordServer")}</span>}
          </button>,
        )}
      </div>
    </nav>
  )
}

function TopBar() {
  return <div data-tauri-drag-region="deep" className="drag absolute inset-x-0 top-0 z-30 h-11" />
}

function TopControls({ onMods }: { onMods: () => void }) {
  const mac = (useStore((s) => s.snap?.brand.platform) ?? platformName()) === "macos"
  return (
    <div dir="ltr" className="absolute top-0 right-0 z-50 flex h-11 items-center gap-1.5 pe-3 ps-2 [-webkit-app-region:no-drag]">
      <UpdateBell onMods={onMods} />
      {!mac && <WindowControls />}
    </div>
  )
}

const SEEN_VERSION = "dvrlauncher.version.seen"

const SCREENS: DvrScreen[] = ["home", "ports", "pc", "runtime", "mods", "progress", "settings"]

function startScreen(): DvrScreen {
  const asked = new URLSearchParams(window.location.search).get("screen")
  return SCREENS.find((s) => s === asked) ?? "home"
}

export function DvrApp() {
  const t = useT()
  const rtl = isRtl(useLocale())
  const ready = useStore((s) => s.snap !== null)
  const [screen, setScreen] = useState<DvrScreen>(startScreen)
  const [visit, setVisit] = useState(0)
  const page = useRef<HTMLDivElement>(null)
  useLayoutEffect(() => {
    page.current?.scrollTo({ top: 0 })
  }, [screen, visit])
  const goTo = (next: DvrScreen) => {
    setVisit((n) => n + 1)
    setScreen(next)
  }
  const openFolders = () => {
    openFoldersLater()
    goTo("settings")
  }
  const openLog = (repo: string | null) => {
    if (repo) {
      openPortLater(repo)
      void run({ type: "select", repo })
      jumpToTab("activity")
    } else {
      useStore.getState().setTab("activity")
    }
    goTo("ports")
  }
  const docked = useDocked()
  const setAside = useStore((s) => s.snap?.settings_set_aside ?? null)
  const played = usePlayed()
  const playedRef = useRef(played)
  playedRef.current = played
  useSharePrompt()
  useAutoplay()
  useGameOffer()
  const repos = useStore(useShallow((s) => (s.snap?.list.status === "ready" ? allProjects(s.snap).map(imageKey) : [])))
  useEffect(() => void loadPortImages(repos), [repos])
  const version = useStore((s) => s.snap?.version ?? null)
  const gameOn = useStore((s) => !!s.snap?.job.running && s.snap.job.stage_kind === "playing")
  useEffect(() => {
    const root = document.documentElement
    root.classList.toggle("dvr-playing", gameOn)
    if (!gameOn) return
    let frame = 0
    const repaint = () => {
      if (document.visibilityState !== "visible") return
      cancelAnimationFrame(frame)
      root.classList.add("dvr-repaint")
      frame = requestAnimationFrame(() => requestAnimationFrame(() => root.classList.remove("dvr-repaint")))
    }
    window.addEventListener("focus", repaint)
    document.addEventListener("visibilitychange", repaint)
    return () => {
      cancelAnimationFrame(frame)
      window.removeEventListener("focus", repaint)
      document.removeEventListener("visibilitychange", repaint)
      root.classList.remove("dvr-playing", "dvr-repaint")
    }
  }, [gameOn])
  useEffect(() => {
    if (!version) return
    const seen = localStorage.getItem(SEEN_VERSION)
    localStorage.setItem(SEEN_VERSION, version)
    if (!seen || seen === version) return
    const tell = () => toast.success(t("dvr.tray.updated", { version }), { duration: 8000 })
    if (document.visibilityState === "visible") {
      tell()
      return
    }
    const once = () => {
      if (document.visibilityState !== "visible") return
      document.removeEventListener("visibilitychange", once)
      tell()
    }
    document.addEventListener("visibilitychange", once)
    return () => document.removeEventListener("visibilitychange", once)
  }, [version, t])
  useEffect(() => {
    if (!setAside) return
    const id = "settings-set-aside"
    const seen = () => {
      toast.dismiss(id)
      void act({ type: "dismiss_settings_notice" }).then(scheduleRefresh, () => undefined)
    }
    toast.warning(t("shell.settingsReset", { file: setAside }), { id, duration: Infinity, cancel: { label: t("common.ok"), onClick: seen }, onDismiss: seen })
  }, [setAside, t])
  useEffect(() => {
    if (!ready || !inTauri) return
    requestAnimationFrame(() => requestAnimationFrame(() => {
      void import("@tauri-apps/api/core").then(({ invoke }) => invoke("main_ready").catch(() => undefined))
    }))
  }, [ready])
  useEffect(() => {
    if (!inTauri) return
    let off: (() => void) | undefined
    let live = true
    const tray = (what: string) => void import("@tauri-apps/api/core").then(({ invoke }) => invoke("tray_do", { what })).catch(() => undefined)
    void import("@tauri-apps/api/event").then(async ({ listen }) => {
      const stop = await listen<string>("dvr://tray", (e) => {
        const what = e.payload
        if (what === "play") {
          const p = playedRef.current
          if (!p?.installed) {
            tray("ports")
            return
          }
          void startPlay(p.repo)
            .then((started) => {
              if (!started || useStore.getState().dialog) tray("open")
            })
            .catch(() => tray("open"))
          return
        }
        const asked = SCREENS.find((s) => s === what)
        if (asked) setScreen(asked)
      })
      if (live) off = stop
      else stop()
    })
    return () => {
      live = false
      off?.()
    }
  }, [])
  useEffect(() => {
    let off: (() => void) | undefined
    void getBackend().then(async (b) => {
      off = await b.onChange(scheduleRefresh)
      await act({ type: "set_system_languages", languages: [...navigator.languages] }).catch(() => undefined)
      scheduleRefresh()
    })
    return () => off?.()
  }, [])
  return (
    <Direction.Provider dir={rtl ? "rtl" : "ltr"}>
      <TooltipProvider>
        <div className="dvr-ground relative flex h-full overflow-hidden text-fg">
          <Rail screen={screen} onScreen={setScreen} />
          <div className="relative flex min-w-0 flex-1 flex-col">
          <TopBar />
          <div ref={page} data-dvr-scroll className={cn("relative min-h-0 flex-1 overflow-y-auto", screen === "home" ? "" : "pt-11")}>
            {!ready ? null : screen === "home" ? (
              <DvrHome onScreen={setScreen} />
            ) : screen === "ports" ? (
              <DvrPorts key={visit} onScreen={setScreen} />
            ) : screen === "pc" ? (
              <DvrPc />
            ) : screen === "runtime" ? (
              <DvrRuntime />
            ) : screen === "progress" ? (
              <DvrProgress />
            ) : screen === "mods" ? (
              <DvrMods />
            ) : (
              <DvrSettings key={visit} onScreen={setScreen} />
            )}
          </div>
          <PlayDock p={ready ? docked : null} onOpen={() => { setScreen("home"); document.querySelector("[data-dvr-scroll]")?.scrollTo({ top: 0 }) }} onLog={openLog} />
          <div className={cn("pointer-events-none absolute end-4 z-30 flex w-[300px] flex-col gap-2 [&>*]:pointer-events-auto", ready && docked ? "bottom-[96px]" : "bottom-4")}>
            {ready && <LauncherUpdate />}
            {ready && <JobCard onLog={openLog} docked={docked?.repo} />}
          </div>
          {ready && <OfflineStrip onOpen={openFolders} />}
          </div>
          <TopControls onMods={() => setScreen("mods")} />
        </div>
        <Dialogs />
        <ShareDialog />
        <RuntimeGate />
        <WhatsNewSheet />
        <UpdateWatch onMods={() => setScreen("mods")} />
        <Welcome />
        <StoryGuard />
        <CacheOfferDialog />
        <PerfPlayDialog />
        <BroughtOverNotice />
        <StoryBlockedDialog />
        <Toaster position={rtl ? "bottom-left" : "bottom-right"} theme="dark" expand gap={12} style={{ "--width": "400px" } as CSSProperties} containerAriaLabel={t("shell.notifications")} />
      </TooltipProvider>
    </Direction.Provider>
  )
}
