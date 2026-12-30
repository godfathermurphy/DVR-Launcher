import { useEffect, useRef } from "react"
import { AnimatePresence, motion } from "motion/react"
import { create } from "zustand"
import { ScrollText, Square } from "lucide-react"
import { useT } from "@/i18n"
import { shortCommit } from "@/lib/format"
import { allProjects, run, useStore } from "@/lib/store"
import type { Project } from "@/lib/types"
import { usePortSettings } from "@/features/library/port-settings"
import { PortArt } from "./art"
import { MainButton, usePlayed } from "./parts"

const useHero = create<{ repo: string | null; seen: boolean }>(() => ({ repo: null, seen: false }))

export function usePlayRow(repo: string | undefined) {
  const row = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const node = row.current
    if (!repo || !node) return
    useHero.setState({ repo, seen: true })
    const watch = new IntersectionObserver(([entry]) => useHero.setState({ seen: entry.isIntersecting }))
    watch.observe(node)
    return () => {
      watch.disconnect()
      useHero.setState({ repo: null, seen: false })
    }
  }, [repo])
  return row
}

const CONSOLES: Record<string, string> = { "series-s": "Series S", "series-x": "Series X" }

const action = "grid size-[50px] shrink-0 place-items-center rounded-[14px] text-fg-2 transition-colors hover:bg-white/[0.08] hover:text-fg"

function Dock({ p, onOpen, onLog }: { p: Project; onOpen: () => void; onLog: (repo: string) => void }) {
  const t = useT()
  const main = useStore((s) => (s.snap?.job.running && s.snap.job.repo === p.repo && s.snap.job.stage_kind !== "playing" ? s.snap.job : null))
  const job = p.build_job?.running ? p.build_job : main
  const fields = usePortSettings(p).view?.fields ?? []
  const field = (key: string) => fields.find((f) => f.key === key)?.value ?? null
  const console = CONSOLES[field("console") ?? (p.launch_profile ? (p.launch.graphics.series_s ? "series-s" : "series-x") : "")]
  const size = field("resolution")
  const version = p.release || p.kind === "local" ? p.built : shortCommit(p.built)
  const engine = p.engine?.native && p.engine.there ? t("dvr.engine.native") : null
  const line = [console, engine, size && /^\d+x\d+$/.test(size) ? size.replace("x", " × ") : null, version].filter(Boolean)
  return (
    <motion.section
      aria-label={t("dvr.ready.play")}
      initial={{ y: 28, opacity: 0 }}
      animate={{ y: 0, opacity: 1 }}
      exit={{ y: 28, opacity: 0 }}
      transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }}
      className="relative z-20 flex h-[80px] shrink-0 items-center gap-4 border-t border-[var(--dvr-hair)] bg-[var(--dvr-rail)] px-8"
    >
      <button type="button" onClick={onOpen} className="group flex min-w-0 flex-1 items-center gap-4 text-start">
        <span className="relative size-[50px] shrink-0 overflow-hidden rounded-[13px] ring-1 ring-white/10">
          <PortArt p={p} className="absolute inset-0" avatar={false} fill />
        </span>
        <span className="min-w-0">
          <span className="block truncate font-display text-[17px] font-bold leading-6"><bdi>{p.name}</bdi></span>
          {line.length > 0 && (
            <span className="flex min-w-0 items-center gap-2 text-[12.5px] text-fg-3">
              {line.map((x, i) => (
                <span key={i} className="flex min-w-0 items-center gap-2">
                  {i > 0 && <span className="size-[3px] shrink-0 rounded-full bg-white/30" />}
                  <span className="truncate" dir="ltr">{x}</span>
                </span>
              ))}
            </span>
          )}
        </span>
      </button>
      <div className="flex shrink-0 items-center gap-1.5">
        {job && <button type="button" onClick={() => onLog(p.repo)} aria-label={t("shell.job.log")} title={t("shell.job.log")} className={action}><ScrollText className="size-[19px]" /></button>}
        {job?.stoppable && <button type="button" onClick={() => void run({ type: "stop" })} aria-label={t("common.stop")} title={t("common.stop")} className={action}><Square className="size-4" /></button>}
        <div className="flex w-[260px]"><MainButton p={p} compact /></div>
      </div>
    </motion.section>
  )
}

export function useDocked(): Project | null {
  const played = usePlayed()
  const hero = useHero()
  const shown = useStore((s) => (hero.repo && s.snap ? (allProjects(s.snap).find((p) => p.repo === hero.repo) ?? null) : null))
  return hero.seen ? null : (shown ?? played)
}

export function PlayDock({ p, onOpen, onLog }: { p: Project | null; onOpen: () => void; onLog: (repo: string) => void }) {
  return <AnimatePresence initial={false}>{p && <Dock key="dock" p={p} onOpen={onOpen} onLog={onLog} />}</AnimatePresence>
}
