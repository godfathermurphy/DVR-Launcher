import { useEffect, useState } from "react"
import { Direction } from "radix-ui"
import { Toaster } from "sonner"
import { motion } from "motion/react"
import { useShallow } from "zustand/react/shallow"
import { Boxes, Gauge, Home, Layers, Puzzle, Save, Settings } from "lucide-react"
import { WindowControls } from "@/components/shell/window-controls"
import { Tooltip, TooltipProvider } from "@/components/ui/tooltip"
import { Dialogs } from "@/features/dialogs/dialogs"
import { ShareDialog } from "@/features/bench/share-dialog"
import { useSharePrompt } from "@/features/bench/share-prompt"
import { useAutoplay } from "@/features/library/autoplay"
import { LauncherUpdate } from "@/features/shared/launcher-update"
import { JobCard } from "@/components/shell/job-card"
import { OfflineStrip } from "@/components/shell/offline-strip"
import { isRtl, useLocale, useT } from "@/i18n"
import { act, getBackend, openLink, platformName } from "@/lib/api"
import { allProjects, run, scheduleRefresh, useStore } from "@/lib/store"
import { cn } from "@/lib/utils"
import { imageKey, loadPortImages, PortArt } from "./art"
import { DISCORD_INVITE, DiscordMark } from "./brands"
import { DvrHome } from "./home"
import { DvrPorts } from "./ports"
import { DvrPc } from "./pc"
import { DvrMods } from "./mods"
import { DvrProgress } from "./progress"
import { DvrRuntime, RuntimeGate } from "./runtimes"
import { DvrSettings } from "./settings"
import { UpdateBell, UpdateWatch, WhatsNewSheet } from "./updates"
import { StoryGuard } from "./story"
import { Welcome } from "./welcome"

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

function Rail({ screen, onScreen }: { screen: DvrScreen; onScreen: (s: DvrScreen) => void }) {
  const t = useT()
  const ports = useStore(useShallow((s) => (s.snap ? allProjects(s.snap).filter((p) => p.installed) : [])))
  const selected = useStore((s) => s.snap?.selected ?? null)
  return (
    <nav aria-label={t("dvr.nav.label")} className="relative z-40 flex w-[68px] shrink-0 flex-col items-center gap-1 border-e border-white/[0.06] bg-black/30 py-3 backdrop-blur-xl">
      <button type="button" onClick={() => onScreen("home")} aria-label={t("dvr.nav.home")} className="mb-3">
        <img src="/logo.png" alt="" width={38} height={38} draggable={false} className="rounded-[11px]" />
      </button>
      {NAV.map(({ id, icon: Icon }) => {
        const on = id === screen
        return (
          <Tooltip key={id} label={t(`dvr.nav.${id}`)} side="right">
            <button type="button" onClick={() => onScreen(id)} aria-label={t(`dvr.nav.${id}`)} aria-current={on ? "page" : undefined} className={cn("relative grid size-11 place-items-center rounded-xl transition-colors", on ? "text-fg" : "text-fg-3 hover:bg-white/[0.05] hover:text-fg")}>
              {on && <motion.span layoutId="dvr-rail-on" transition={{ type: "spring", stiffness: 460, damping: 36 }} className="absolute inset-0 rounded-xl bg-white/[0.08]" />}
              {on && <motion.span layoutId="dvr-rail-bar" transition={{ type: "spring", stiffness: 460, damping: 36 }} className="absolute -start-3 top-2.5 h-6 w-[3px] rounded-full bg-[var(--dvr-accent)]" />}
              <Icon className="relative size-[19px]" strokeWidth={1.8} aria-hidden />
            </button>
          </Tooltip>
        )
      })}
      {ports.length > 0 && <span className="my-2 h-px w-7 bg-white/10" />}
      <div className="flex min-h-0 flex-col items-center gap-2 overflow-y-auto [scrollbar-width:none]">
        {ports.map((p) => (
          <Tooltip key={p.repo} label={p.name} side="right">
            <button type="button" onClick={() => { void run({ type: "select", repo: p.repo }); onScreen("home") }} aria-label={p.name} className={cn("relative size-10 shrink-0 overflow-hidden rounded-xl ring-2 transition", p.repo === selected ? "ring-[var(--dvr-accent)]" : "ring-transparent opacity-70 hover:opacity-100")}>
              <PortArt p={p} className="absolute inset-0" avatar={false} />
              {p.update && <span className="absolute end-1 top-1 size-2 rounded-full bg-[var(--dvr-accent)] ring-2 ring-black" />}
            </button>
          </Tooltip>
        ))}
      </div>
      <Tooltip label={t("dvr.set.discordServer")} side="right">
        <button type="button" onClick={() => openLink(DISCORD_INVITE)} aria-label={t("dvr.set.discordServer")} className="mt-auto grid size-11 shrink-0 place-items-center rounded-xl text-[#8f98ff] transition hover:bg-[#5865f2] hover:text-white">
          <DiscordMark className="size-[22px]" />
        </button>
      </Tooltip>
    </nav>
  )
}

function TopBar() {
  const mac = (useStore((s) => s.snap?.brand.platform) ?? platformName()) === "macos"
  return (
    <div dir="ltr" data-tauri-drag-region="deep" className="drag absolute inset-x-0 top-0 z-30 flex h-11 items-center justify-end gap-2 px-3">
      <div className="flex items-center gap-1.5 [-webkit-app-region:no-drag]">
        <UpdateBell />
        {!mac && <WindowControls />}
      </div>
    </div>
  )
}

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
  useSharePrompt()
  useAutoplay()
  const repos = useStore(useShallow((s) => (s.snap?.list.status === "ready" ? allProjects(s.snap).map(imageKey) : [])))
  useEffect(() => void loadPortImages(repos), [repos])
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
          <div className={cn("relative min-h-0 flex-1 overflow-y-auto", screen === "home" ? "" : "pt-11")}>
            {!ready ? null : screen === "home" ? (
              <DvrHome onScreen={setScreen} />
            ) : screen === "ports" ? (
              <DvrPorts />
            ) : screen === "pc" ? (
              <DvrPc />
            ) : screen === "runtime" ? (
              <DvrRuntime />
            ) : screen === "progress" ? (
              <DvrProgress />
            ) : screen === "mods" ? (
              <DvrMods />
            ) : (
              <DvrSettings onScreen={setScreen} />
            )}
          </div>
          <div className="pointer-events-none absolute bottom-4 end-4 z-30 flex w-[300px] flex-col gap-2 [&>*]:pointer-events-auto">
            {ready && <LauncherUpdate />}
            {ready && <JobCard />}
          </div>
          {ready && <OfflineStrip />}
          </div>
        </div>
        <Dialogs />
        <ShareDialog />
        <RuntimeGate />
        <WhatsNewSheet />
        <UpdateWatch />
        <Welcome />
        <StoryGuard />
        <Toaster position="bottom-right" theme="dark" containerAriaLabel={t("shell.notifications")} toastOptions={{ className: "!rounded-xl !border-white/10 !bg-[#1b1226] !text-fg !text-[13px]" }} />
      </TooltipProvider>
    </Direction.Provider>
  )
}
