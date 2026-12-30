import { type CSSProperties, useEffect, useState } from "react"
import { AnimatePresence, motion } from "motion/react"
import { toast } from "sonner"
import { Check, ShieldCheck } from "lucide-react"
import { useShallow } from "zustand/react/shallow"
import { intlLocale, isRtl, useLocale, useT } from "@/i18n"
import { act } from "@/lib/api"
import { allProjects, useStore } from "@/lib/store"
import type { Project, SaveSlot, SaveSource } from "@/lib/types"
import { cn } from "@/lib/utils"
import { artFor, PortArt } from "./art"
import { ActProgress, GoButton } from "./play-button"

const KEY = "dvrlauncher.story.asked"

function asked(): string[] {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? "[]") as string[]
  } catch {
    return []
  }
}

function remember(repo: string) {
  try {
    localStorage.setItem(KEY, JSON.stringify([...asked().filter((r) => r !== repo), repo]))
  } catch {
  }
}

function when(at: number) {
  return new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(at * 1000))
}

export function StoryGuard() {
  const t = useT()
  const locale = useLocale()
  const ports = useStore(useShallow((s) => (s.snap ? allProjects(s.snap) : [])))
  const repo = useStore((s) => s.snap?.selected ?? null)
  const accepted = useStore((s) => s.snap?.notice_accepted === true)
  const port = useStore((s) => (s.snap && repo ? allProjects(s.snap).find((p) => p.repo === repo) ?? null : null))
  const installed = port?.installed === true
  const [offer, setOffer] = useState<{ repo: string; sources: SaveSource[] } | null>(null)
  const [picked, setPicked] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)

  useEffect(() => {
    setOffer(null)
    if (!repo || !installed || !accepted || asked().includes(repo)) return
    let gone = false
    void (async () => {
      try {
        const slots = await act<SaveSlot[]>({ type: "save_slots", repo })
        if (gone || (Array.isArray(slots) && slots.length > 0)) return
        const found = await act<{ sources: SaveSource[] }>({ type: "save_transfer_scan", repo })
        const sources = (found?.sources ?? []).filter((s) => s.saves > 0).sort((a, b) => (b.newest ?? 0) - (a.newest ?? 0))
        if (gone || sources.length === 0) return
        setPicked(sources[0].path)
        setOffer({ repo, sources })
      } catch {
      }
    })()
    return () => {
      gone = true
    }
  }, [repo, installed, accepted])

  const close = (forever: boolean) => {
    if (offer && forever) remember(offer.repo)
    setOffer(null)
  }

  const move = async () => {
    if (!offer || !picked) return
    setBusy(true)
    try {
      const done = await act<{ backup: string | null; imported: number }>({ type: "save_transfer_import", repo: offer.repo, path: picked, at: Math.floor(Date.now() / 1000) })
      toast.success(t("dvr.storyFound.done", { n: done.imported }), { description: t("dvr.storyFound.kept"), duration: 9000 })
      remember(offer.repo)
      setOffer(null)
    } catch (error) {
      toast.error(t("dvr.storyFound.fail"), { description: String(error) })
    } finally {
      setBusy(false)
    }
  }

  const from = offer?.sources.find((s) => s.path === picked) ?? offer?.sources[0]
  return (
    <AnimatePresence>
      {offer && from && port && (
        <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.2 }} className="fixed inset-0 z-[55] grid place-items-center bg-black/65 p-6 backdrop-blur-sm">
          <motion.div
            role="dialog"
            aria-modal
            aria-labelledby="story-found"
            initial={{ y: 22, opacity: 0, scale: 0.98 }}
            animate={{ y: 0, opacity: 1, scale: 1 }}
            exit={{ y: 10, opacity: 0 }}
            transition={{ duration: 0.34, ease: [0.23, 1, 0.32, 1] }}
            style={{ "--dvr-corner": "30px" } as CSSProperties}
            className="dvr-cut max-h-[92vh] w-[min(640px,92vw)]"
          >
            <span aria-hidden className="dvr-cut-shape bg-[var(--dvr-ground,#0b0710)]" style={{ zIndex: -1 }}>
              <img src="/gta6/art/jason-lucia-01.webp" alt="" draggable={false} className="absolute inset-x-0 top-0 h-[310px] w-full object-cover object-[50%_22%]" />
              <span className="absolute inset-x-0 top-0 h-[311px] bg-linear-to-b from-[#0b0710]/25 via-[#0b0710]/60 to-[var(--dvr-ground,#0b0710)]" />
            </span>
            <div className="max-h-[92vh] overflow-y-auto px-9 pt-9 pb-7">
              <div className="flex items-center justify-center gap-5" aria-hidden>
                <PortTile p={ports.find((x) => x.name.toLowerCase() === from.name.toLowerCase())} name={from.name || from.kind} />
                <span className="relative h-[3px] w-28 overflow-hidden bg-white/20"><motion.span className="absolute inset-y-0 start-0 w-1/2 bg-[var(--dvr-accent)]" initial={{ x: isRtl(locale) ? "100%" : "-100%" }} animate={{ x: isRtl(locale) ? "-200%" : "200%" }} transition={{ duration: busy ? 0.8 : 1.9, repeat: Infinity, ease: "easeInOut" }} /></span>
                <PortTile p={port} name={port.name} strong />
              </div>
              <h2 id="story-found" className="mt-7 text-center font-display text-[34px] font-extrabold leading-tight text-white">{t("dvr.storyFound.title")}</h2>
              <p className="mx-auto mt-2 max-w-[460px] text-center text-[14px] leading-relaxed text-white/80">{t("dvr.storyFound.lead", { port: port.name })}</p>
              <div className="mt-6 divide-y divide-white/[0.07] bg-white/[0.045]" role="radiogroup">
                {offer.sources.map((s) => {
                  const on = picked === s.path
                  return (
                    <button key={s.path} type="button" role="radio" aria-checked={on} disabled={busy} onClick={() => setPicked(s.path)} className={cn("flex w-full items-center gap-4 px-5 py-3.5 text-start transition-colors", on ? "bg-[var(--dvr-accent-soft)]" : "hover:bg-white/[0.05]")}>
                      <span aria-hidden className={cn("grid size-5 shrink-0 place-items-center rounded-full ring-1", on ? "bg-[var(--dvr-accent)] text-[var(--dvr-on-accent)] ring-transparent" : "ring-white/25")}>{on && <Check className="size-3" strokeWidth={3.4} />}</span>
                      <span className="min-w-0 flex-1 truncate text-[15px] font-bold text-fg"><bdi>{s.name || s.kind}</bdi></span>
                      <span className="shrink-0 text-end text-[12.5px] leading-snug text-fg-3"><span className="block font-semibold text-fg-2">{t("dvr.storyFound.saves", { n: s.saves })}</span>{s.newest ? <span className="block">{t("dvr.storyFound.newest", { time: when(s.newest) })}</span> : null}</span>
                    </button>
                  )
                })}
              </div>
              <p className="mt-4 flex items-start gap-2.5 text-[12.5px] leading-relaxed text-fg-3"><ShieldCheck aria-hidden className="mt-0.5 size-4 shrink-0 text-[#7ee6bf]" />{t("dvr.storyFound.safe")}</p>
              <div className="mt-6 flex">
                {busy ? <ActProgress className="h-16 w-full" text={t("dvr.storyFound.move")} share={null} /> : <GoButton compact={false} text={t("dvr.storyFound.move")} onClick={() => void move()} />}
              </div>
              <div className="mt-3 flex items-center justify-between text-[13px]">
                <button type="button" disabled={busy} onClick={() => close(true)} className="h-9 px-2 text-fg-4 transition-colors hover:text-fg disabled:opacity-40">{t("dvr.storyFound.never")}</button>
                <button type="button" disabled={busy} onClick={() => close(false)} className="h-9 px-2 font-semibold text-fg-2 transition-colors hover:text-fg disabled:opacity-40">{t("dvr.storyFound.later")}</button>
              </div>
            </div>
            <span aria-hidden className="dvr-cut-frame" />
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  )
}

function PortTile({ p, name, strong = false }: { p: Project | undefined; name: string; strong?: boolean }) {
  return (
    <span className="flex w-[116px] flex-col items-center gap-2.5">
      <span data-quiet={!strong || undefined} style={{ "--dvr-corner": "17px" } as CSSProperties} className="dvr-cut size-[88px]">
        <span className="dvr-cut-shape bg-[#170d22]" style={{ zIndex: 0 }}>{p ? <PortArt p={p} fill avatar={false} className="absolute inset-0" /> : <img src={artFor(name)} alt="" draggable={false} className="size-full object-cover" />}</span>
        <span className="dvr-cut-frame" />
      </span>
      <span className="max-w-full truncate text-[13px] font-bold text-white"><bdi>{name}</bdi></span>
    </span>
  )
}
