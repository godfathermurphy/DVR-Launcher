import { useEffect, useState } from "react"
import { AnimatePresence, motion } from "motion/react"
import { toast } from "sonner"
import { BookOpenCheck, CheckCircle2, History, Loader2 } from "lucide-react"
import { intlLocale, useT } from "@/i18n"
import { act } from "@/lib/api"
import { allProjects, useStore } from "@/lib/store"
import type { SaveSlot, SaveSource } from "@/lib/types"
import { cn } from "@/lib/utils"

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

  return (
    <AnimatePresence>
      {offer && (
        <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} className="fixed inset-0 z-[55] grid place-items-center bg-black/55 p-6 backdrop-blur-sm">
          <motion.div initial={{ y: 16, scale: 0.98 }} animate={{ y: 0, scale: 1 }} exit={{ y: 10, opacity: 0 }} className="w-[min(560px,92vw)] rounded-[26px] border border-white/10 bg-[#140d1c] p-7 shadow-[0_40px_120px_-30px_rgb(0_0_0/0.9)]">
            <div className="flex items-start gap-3">
              <div className="grid size-11 shrink-0 place-items-center rounded-2xl bg-[rgb(var(--dvr-accent-rgb)/0.18)] text-[var(--dvr-accent-text)]"><BookOpenCheck className="size-5" /></div>
              <div className="min-w-0">
                <h2 className="font-display text-[22px] font-extrabold leading-tight">{t("dvr.storyFound.title")}</h2>
                <p className="mt-1.5 text-[13.5px] leading-relaxed text-fg-2">{t("dvr.storyFound.lead", { port: port?.name ?? "" })}</p>
              </div>
            </div>
            <div className="mt-5 space-y-2">
              {offer.sources.map((s) => (
                <button key={s.path} type="button" onClick={() => setPicked(s.path)} className={cn("flex w-full items-center gap-3 rounded-2xl border px-4 py-3 text-start transition", picked === s.path ? "border-[rgb(var(--dvr-accent-rgb)/0.6)] bg-[rgb(var(--dvr-accent-rgb)/0.10)]" : "border-white/[0.08] bg-white/[0.02] hover:border-white/20")}>
                  <History className="size-4 shrink-0 text-fg-3" />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[14px] font-semibold"><bdi>{s.name || s.kind}</bdi></div>
                    <div className="mt-0.5 text-[12px] text-fg-3">{t("dvr.storyFound.saves", { n: s.saves })}{s.newest ? ` · ${t("dvr.storyFound.newest", { time: when(s.newest) })}` : ""}</div>
                  </div>
                  {picked === s.path && <CheckCircle2 className="size-5 shrink-0 text-[var(--dvr-accent-text)]" />}
                </button>
              ))}
            </div>
            <p className="mt-4 text-[12px] leading-relaxed text-fg-3">{t("dvr.storyFound.safe")}</p>
            <div className="mt-6 flex flex-wrap items-center gap-2">
              <button type="button" onClick={() => close(true)} className="h-11 rounded-xl px-3 text-[13px] text-fg-3 hover:text-fg">{t("dvr.storyFound.never")}</button>
              <div className="ms-auto flex gap-2">
                <button type="button" onClick={() => close(false)} className="h-11 rounded-xl border border-white/10 px-4 text-[14px] hover:bg-white/[0.06]">{t("dvr.storyFound.later")}</button>
                <button type="button" disabled={busy || !picked} onClick={() => void move()} className="flex h-11 min-w-[170px] items-center justify-center gap-2 rounded-xl dvr-primary px-5 text-[14.5px] font-bold text-[var(--dvr-on-accent)] hover:brightness-110 disabled:opacity-60">
                  {busy && <Loader2 className="size-4 animate-spin" />}{t("dvr.storyFound.move")}
                </button>
              </div>
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  )
}
