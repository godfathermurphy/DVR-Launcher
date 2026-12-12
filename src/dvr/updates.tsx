import { useEffect, useRef, useState } from "react"
import { toast } from "sonner"
import { create } from "zustand"
import { useShallow } from "zustand/react/shallow"
import { AnimatePresence, motion } from "motion/react"
import { ArrowRight, Bell, ExternalLink, GitCommitHorizontal, Loader2, RefreshCw, Sparkles, Tag, Wrench, X } from "lucide-react"
import { Dialog } from "@/components/ui/dialog"
import { askUpdate } from "@/features/library/update-button"
import { useT } from "@/i18n"
import { inTauri, openUrl } from "@/lib/api"
import { shortCommit } from "@/lib/format"
import { allProjects, useStore } from "@/lib/store"
import type { Project, ProjectVersions, UpdateNotes } from "@/lib/types"
import { cn } from "@/lib/utils"
import { PortArt } from "./art"
import { usePlayed } from "./parts"

const useSheet = create<{ repo: string | null }>(() => ({ repo: null }))
export const openWhatsNew = (repo: string) => useSheet.setState({ repo })

const isRelease = (p: Project) => !!p.release && p.release.kind !== "repo"

export type Verdict = "maintenance" | "fixes" | "features" | "code" | "release"

const FIX = /\b(fix(e[sd])?|crash|hang|freeze|stutter|perf(ormance)?|fps|speed|faster|optimi[sz]|leak|regression|broken|bug)\b/i
const FEATURE = /\b(feat(ure)?|add(s|ed)?|new|support|implement|enable|introduc)/i

export function verdictOf(notes: UpdateNotes): Verdict {
  if (notes.category === "maintenance") return "maintenance"
  const titles = notes.commits.map((c) => c.title)
  const fixes = titles.filter((x) => FIX.test(x)).length
  const features = titles.filter((x) => FEATURE.test(x)).length
  if (fixes === 0 && features === 0) return "code"
  return fixes >= features ? "fixes" : "features"
}

async function loadNotes(repo: string): Promise<UpdateNotes> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.projectUpdateNotes(repo)
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<UpdateNotes>("project_update_notes", { repo })
}

async function loadVersions(repo: string): Promise<ProjectVersions> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.projectVersions(repo)
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<ProjectVersions>("project_versions", { repo })
}

const VERDICT_TONE: Record<Verdict, string> = {
  maintenance: "border-[#35d49a]/30 bg-[#35d49a]/10 text-[#9ff0d2]",
  fixes: "border-[rgb(var(--dvr-accent-rgb)/0.45)] bg-[rgb(var(--dvr-accent-rgb)/0.15)] text-[var(--dvr-accent-text)]",
  features: "border-[rgb(var(--dvr-accent-rgb)/0.45)] bg-[rgb(var(--dvr-accent-rgb)/0.15)] text-[var(--dvr-accent-text)]",
  code: "border-[#f2b33d]/30 bg-[#f2b33d]/10 text-[#f6cf7f]",
  release: "border-[rgb(var(--dvr-accent-rgb)/0.45)] bg-[rgb(var(--dvr-accent-rgb)/0.15)] text-[var(--dvr-accent-text)]",
}

function WhatsNew({ p }: { p: Project }) {
  const t = useT()
  const [notes, setNotes] = useState<UpdateNotes | null>(null)
  const [versions, setVersions] = useState<ProjectVersions["versions"] | null>(null)
  const [error, setError] = useState(false)
  const release = isRelease(p)
  useEffect(() => {
    let live = true
    setNotes(null)
    setVersions(null)
    setError(false)
    if (release) {
      void loadVersions(p.repo).then((v) => {
        if (!live) return
        const at = v.versions.findIndex((x) => x.tag === p.built || x.id === `release:${p.built}`)
        setVersions(at >= 0 ? v.versions.slice(0, at) : v.versions.slice(0, 5))
      }).catch(() => live && setError(true))
    } else {
      void loadNotes(p.repo).then((n) => live && setNotes(n)).catch(() => live && setError(true))
    }
    return () => { live = false }
  }, [p.repo, p.built, p.update, release])
  const verdict: Verdict | null = release ? "release" : notes ? verdictOf(notes) : null
  const page = release ? (p.web_url ? `${p.web_url}/releases` : null) : notes?.url ?? null
  return (
    <div className="space-y-3">
      <div className="flex items-center gap-3 rounded-xl border border-white/[0.08] bg-white/[0.03] p-3 text-[13px]" dir="ltr">
        <div className="min-w-0 flex-1"><div className="text-[11px] text-fg-3"><bdi>{t("dvr.update.from")}</bdi></div><div className="truncate font-mono">{release ? p.built : shortCommit(p.built) ?? "—"}</div></div>
        <ArrowRight className="size-4 text-[var(--dvr-accent-text)]" />
        <div className="min-w-0 flex-1 text-end"><div className="text-[11px] text-fg-3"><bdi>{t("dvr.update.to")}</bdi></div><div className="truncate font-mono text-[var(--dvr-accent-text)]">{release ? p.update : shortCommit(p.update)}</div></div>
      </div>
      {verdict && (
        <div className={cn("flex items-start gap-2 rounded-xl border p-3 text-[13px] leading-relaxed", VERDICT_TONE[verdict])}>
          {verdict === "maintenance" ? <Wrench className="mt-0.5 size-4 shrink-0" /> : <Sparkles className="mt-0.5 size-4 shrink-0" />}
          <span>{t(`dvr.update.verdict.${verdict}`)}</span>
        </div>
      )}
      {error ? (
        <p className="text-[13px] text-fg-3">{t("dvr.update.failed")}</p>
      ) : !notes && !versions ? (
        <div className="flex items-center gap-2 py-4 text-[13px] text-fg-3"><Loader2 className="size-4 animate-spin" />{t("dvr.update.loading")}</div>
      ) : notes ? (
        <div>
          <div className="mb-1.5 text-[12px] text-fg-3">{t("dvr.update.commits", { n: notes.total })}</div>
          <ul className="max-h-[260px] space-y-1 overflow-y-auto pe-1">
            {notes.commits.filter((c) => c.parent_count < 2).slice(0, 40).map((c) => (
              <li key={c.sha} className="flex items-start gap-2 rounded-lg px-2 py-1.5 text-[13px] hover:bg-white/[0.04]">
                <GitCommitHorizontal className={cn("mt-0.5 size-3.5 shrink-0", FIX.test(c.title) ? "text-[#7ee6bf]" : FEATURE.test(c.title) ? "text-[var(--dvr-accent-text)]" : "text-fg-4")} />
                <span className="min-w-0 flex-1 text-fg-2" dir="ltr">{c.title}</span>
                <span className="font-mono text-[11px] text-fg-4">{c.sha.slice(0, 7)}</span>
              </li>
            ))}
          </ul>
        </div>
      ) : (
        <div>
          <div className="mb-1.5 text-[12px] text-fg-3">{t("dvr.update.releases")}</div>
          <ul className="space-y-1">
            {versions!.map((v) => (
              <li key={v.id} className="flex items-center gap-2 rounded-lg px-2 py-1.5 text-[13px] hover:bg-white/[0.04]" dir="ltr">
                <Tag className="size-3.5 text-[var(--dvr-accent-text)]" />
                <span className="font-mono text-[var(--dvr-accent-text)]">{v.tag}</span>
                <span className="min-w-0 flex-1 truncate text-fg-2">{v.title}</span>
                {v.date && <span className="text-[11px] text-fg-4">{v.date.slice(0, 10)}</span>}
              </li>
            ))}
          </ul>
        </div>
      )}
      {page && (
        <button type="button" onClick={() => void openUrl(page)} className="inline-flex items-center gap-1.5 text-[12.5px] text-[var(--dvr-accent-text)] hover:underline">
          <ExternalLink className="size-3.5" />{t("dvr.update.openPage")}
        </button>
      )}
    </div>
  )
}

export function WhatsNewSheet() {
  const t = useT()
  const repo = useSheet((s) => s.repo)
  const p = useStore((s) => (s.snap && repo ? allProjects(s.snap).find((q) => q.repo === repo) : undefined))
  if (!p || !p.update) return null
  const close = () => useSheet.setState({ repo: null })
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && close()}
      eyebrow={t("dvr.update.available")}
      title={<span dir="ltr">{p.name}</span>}
      description={t("dvr.update.notice")}
      footer={
        <div className="flex w-full gap-2">
          <button type="button" onClick={() => { close(); askUpdate(p.repo) }} className="flex h-10 flex-1 items-center justify-center gap-2 rounded-xl dvr-primary text-[14px] font-semibold text-white hover:brightness-110">
            <RefreshCw className="size-4" />{t("dvr.update.now")}
          </button>
          <button type="button" onClick={close} className="h-10 rounded-xl border border-white/10 px-4 text-[13px] hover:bg-white/[0.06]">{t("dvr.update.keep")}</button>
        </div>
      }
    >
      <WhatsNew p={p} />
    </Dialog>
  )
}

export function UpdateNotice({ p }: { p: Project }) {
  const t = useT()
  if (!p.update || !p.installed) return null
  return (
    <motion.div initial={{ opacity: 0, y: -6 }} animate={{ opacity: 1, y: 0 }} className="mt-3 flex items-center gap-3 rounded-[14px] border border-[rgb(var(--dvr-accent-rgb)/0.40)] bg-[var(--dvr-accent)]/[0.10] px-3 py-2.5">
      <span className="relative flex size-2.5"><span className="absolute inline-flex size-full animate-ping rounded-full bg-[var(--dvr-accent-text)] opacity-60" /><span className="relative inline-flex size-2.5 rounded-full bg-[var(--dvr-accent-text)]" /></span>
      <span className="min-w-0 flex-1 text-[12.5px] text-fg-2">{t("dvr.update.notice")}</span>
      <button type="button" onClick={() => openWhatsNew(p.repo)} className="h-8 shrink-0 rounded-lg bg-[rgb(var(--dvr-accent-rgb)/0.30)] px-3 text-[12.5px] font-semibold text-fg hover:bg-[rgb(var(--dvr-accent-rgb)/0.45)]">{t("dvr.update.whatsNew")}</button>
    </motion.div>
  )
}

export function UpdateBell() {
  const t = useT()
  const [open, setOpen] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  const items = useStore(useShallow((s) => (s.snap ? allProjects(s.snap).filter((p) => p.installed && !!p.update) : [])))
  useEffect(() => {
    if (!open) return
    const off = (e: MouseEvent) => { if (!box.current?.contains(e.target as Node)) setOpen(false) }
    window.addEventListener("mousedown", off)
    return () => window.removeEventListener("mousedown", off)
  }, [open])
  return (
    <div ref={box} className="relative">
      <button type="button" onClick={() => setOpen((o) => !o)} aria-label={t("dvr.update.bell")} aria-expanded={open} className="relative grid size-9 place-items-center rounded-xl border border-white/10 text-fg-2 transition hover:bg-white/[0.06] hover:text-fg">
        <Bell className="size-4" />
        {items.length > 0 && <span className="absolute -end-1 -top-1 grid min-w-[18px] place-items-center rounded-full bg-[var(--dvr-accent)] px-1 text-[10.5px] font-bold text-white shadow-[0_0_12px_rgb(var(--dvr-accent-rgb)/0.8)]">{items.length}</span>}
      </button>
      <AnimatePresence>
        {open && (
          <motion.div
            initial={{ opacity: 0, y: -6, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -6, scale: 0.98 }}
            transition={{ duration: 0.15 }}
            dir="auto"
            className="absolute right-0 top-11 z-50 w-[340px] overflow-hidden rounded-[18px] border border-white/10 bg-[#170f21]/95 shadow-[0_24px_60px_-20px_rgb(0_0_0/0.9)] backdrop-blur-xl"
          >
            <div className="flex items-center justify-between border-b border-white/[0.07] px-4 py-3">
              <span className="text-[13px] font-semibold">{t("dvr.update.bell")}</span>
              <button type="button" onClick={() => setOpen(false)} aria-label={t("dvr.ports.close")} className="text-fg-3 hover:text-fg"><X className="size-4" /></button>
            </div>
            {items.length === 0 ? (
              <p className="px-4 py-6 text-center text-[13px] text-fg-3">{t("dvr.update.none")}</p>
            ) : (
              <ul className="max-h-[320px] overflow-y-auto p-2">
                {items.map((p) => (
                  <li key={p.repo}>
                    <button type="button" onClick={() => { setOpen(false); openWhatsNew(p.repo) }} className="flex w-full items-center gap-3 rounded-xl p-2 text-start hover:bg-white/[0.05]">
                      <PortArt p={p} className="size-11 shrink-0 rounded-lg" avatar={false} />
                      <span className="min-w-0 flex-1">
                        <span className="block truncate text-[13.5px] font-semibold" dir="ltr">{p.name}</span>
                        <span className="block text-[12px] text-[var(--dvr-accent-text)]">{t("dvr.update.available")}</span>
                      </span>
                      <span className="text-[12px] text-fg-3">{t("dvr.update.whatsNew")}</span>
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}

const TOLD = "dvrlauncher.updateTold"

export function UpdateWatch() {
  const t = useT()
  const p = usePlayed()
  const repo = p?.installed ? p.repo : null
  const update = p?.installed ? p.update : null
  const name = p?.name ?? ""
  useEffect(() => {
    if (!repo || !update) return
    const key = `${repo}@${update}`
    let told: string[] = []
    try {
      told = JSON.parse(localStorage.getItem(TOLD) ?? "[]") as string[]
    } catch {
      told = []
    }
    if (told.includes(key)) return
    localStorage.setItem(TOLD, JSON.stringify([...told.slice(-50), key]))
    toast(t("dvr.notify.title", { name }), {
      description: t("dvr.notify.body"),
      duration: 20_000,
      action: { label: t("dvr.notify.open"), onClick: () => openWhatsNew(repo) },
    })
  }, [repo, update, name, t])
  return null
}
