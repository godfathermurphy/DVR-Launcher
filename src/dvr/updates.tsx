import { useEffect, useRef, useState } from "react"
import { toast } from "sonner"
import { create } from "zustand"
import { useShallow } from "zustand/react/shallow"
import { AnimatePresence, motion } from "motion/react"
import { ArrowRight, Bell, ExternalLink, GitCommitHorizontal, Loader2, Puzzle, RefreshCw, Sparkles, Tag, Wrench, X } from "lucide-react"
import { Dialog } from "@/components/ui/dialog"
import { askUpdate } from "@/features/library/update-button"
import { useT } from "@/i18n"
import { inTauri, openLink } from "@/lib/api"
import { shortCommit } from "@/lib/format"
import { allProjects, run, useStore } from "@/lib/store"
import { bare, foundPort } from "@/features/library/versions-list"
import type { DvrModUpdate, Project, ProjectVersions, UpdateNotes } from "@/lib/types"
import { cn } from "@/lib/utils"
import { PortArt } from "./art"
import { modName, setModsTab, updateMod } from "./mods"
import { usePlayed } from "./parts"

const useSheet = create<{ repo: string | null; test: boolean }>(() => ({ repo: null, test: false }))
export const openWhatsNew = (repo: string, test = false) => useSheet.setState({ repo, test })

function openMods(u: DvrModUpdate, onMods: () => void) {
  if (useStore.getState().snap?.selected !== u.repo) void run({ type: "select", repo: u.repo })
  setModsTab(u.id === "dvrArabic" ? "arabic" : "installed")
  onMods()
}

const isRelease = (p: Project) => foundPort(p) || (!!p.release && p.release.kind !== "repo")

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

export function newerThan(versions: ProjectVersions["versions"], built: string | null, target: string | null) {
  const from = versions.findIndex((v) => v.tag === target)
  const list = from > 0 ? versions.slice(from) : versions
  const at = list.findIndex((v) => !!built && (bare(v.tag) === bare(built) || v.id === `release:${built}`))
  const newer = at >= 0 ? list.slice(0, at) : list.slice(0, 5)
  return versions[from]?.prerelease ? newer : newer.filter((v) => !v.prerelease)
}

function WhatsNew({ p, test, onVersions }: { p: Project; test: boolean; onVersions: (tags: string[]) => void }) {
  const t = useT()
  const [notes, setNotes] = useState<UpdateNotes | null>(null)
  const [versions, setVersions] = useState<ProjectVersions["versions"] | null>(null)
  const [error, setError] = useState(false)
  const release = test || isRelease(p)
  const target = test ? (p.test ?? null) : p.update
  useEffect(() => {
    let live = true
    setNotes(null)
    setVersions(null)
    setError(false)
    if (release) {
      void loadVersions(p.repo).then((v) => {
        if (!live) return
        onVersions(v.versions.flatMap((x) => (x.tag ? [x.tag] : [])))
        setVersions(newerThan(v.versions, p.built, target))
      }).catch(() => live && setError(true))
    } else {
      void loadNotes(p.repo).then((n) => live && setNotes(n)).catch(() => live && setError(true))
    }
    return () => { live = false }
  }, [p.repo, p.built, target, release, onVersions])
  const verdict: Verdict | null = release ? "release" : notes ? verdictOf(notes) : null
  const page = release ? (p.web_url ? `${p.web_url}/releases` : null) : notes?.url ?? null
  return (
    <div className="space-y-3">
      <div className="flex items-center gap-3 rounded-xl border border-white/[0.08] bg-white/[0.03] p-3 text-[13px]" dir="ltr">
        <div className="min-w-0 flex-1"><div className="text-[11px] text-fg-3"><bdi>{t("dvr.update.from")}</bdi></div><div className="truncate font-mono">{release ? p.built : shortCommit(p.built) ?? "—"}</div></div>
        <ArrowRight className="size-4 text-[var(--dvr-accent-text)]" />
        <div className="min-w-0 flex-1 text-end"><div className="text-[11px] text-fg-3"><bdi>{t("dvr.update.to")}</bdi></div><div className="truncate font-mono text-[var(--dvr-accent-text)]">{release ? target : shortCommit(target)}</div></div>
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
                <span className="min-w-0 flex-1 truncate text-fg-2" dir="auto">{v.title}</span>
                {v.date && <span className="text-[11px] text-fg-4">{v.date.slice(0, 10)}</span>}
              </li>
            ))}
          </ul>
        </div>
      )}
      {page && (
        <button type="button" onClick={() => openLink(page)} className="inline-flex items-center gap-1.5 text-[12.5px] text-[var(--dvr-accent-text)] hover:underline">
          <ExternalLink className="size-3.5" />{t("dvr.update.openPage")}
        </button>
      )}
    </div>
  )
}

export function WhatsNewSheet() {
  const t = useT()
  const { repo, test } = useSheet()
  const [known, setKnown] = useState<string[]>([])
  const p = useStore((s) => (s.snap && repo ? allProjects(s.snap).find((q) => q.repo === repo) : undefined))
  const target = test ? p?.test : p?.update
  if (!p || !target) return null
  const close = () => useSheet.setState({ repo: null })
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && close()}
      eyebrow={t(test ? "dvr.update.test" : "dvr.update.available")}
      title={<span dir="ltr">{p.name}</span>}
      description={t(test ? "dvr.update.testNotice" : "dvr.update.notice")}
      footer={
        <div className="flex w-full gap-2">
          <button type="button" disabled={test && !known.includes(target)} onClick={() => { close(); if (test) void run({ type: "install_version", repo: p.repo, version: `release:${target}` }); else askUpdate(p.repo) }} className="flex h-10 flex-1 items-center justify-center gap-2 rounded-xl dvr-primary text-[14px] font-semibold text-[var(--dvr-on-accent)] hover:brightness-110 disabled:opacity-50">
            <RefreshCw className="size-4" />{t(test ? "dvr.update.testNow" : "dvr.update.now")}
          </button>
          <button type="button" onClick={() => { close(); if (test) void run({ type: "later", repo: p.repo, remote: target }) }} className="h-10 rounded-xl border border-white/10 px-4 text-[13px] hover:bg-white/[0.06]">{t(test ? "dvr.update.later" : "dvr.update.keep")}</button>
        </div>
      }
    >
      <WhatsNew p={p} test={test} onVersions={setKnown} />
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

const NO_MODS: DvrModUpdate[] = []
const heading = "px-2 pb-1 pt-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-4"

function PortRow({ p, test, onOpen }: { p: Project; test: boolean; onOpen: () => void }) {
  const t = useT()
  return (
    <li>
      <button type="button" onClick={onOpen} className="flex w-full items-center gap-3 rounded-xl p-2 text-start hover:bg-white/[0.05]">
        <PortArt p={p} className="size-11 shrink-0 rounded-lg" avatar={false} fill />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-[13.5px] font-semibold"><bdi>{p.name}</bdi></span>
          <span className={cn("block truncate text-[12px]", test ? "text-[#f6cf7f]" : "text-[var(--dvr-accent-text)]")}>
            {t(test ? "dvr.update.test" : "dvr.update.available")}
            {(test || isRelease(p)) && <>{" "}<bdi className="font-mono text-[11px]">{test ? p.test : p.update}</bdi></>}
          </span>
        </span>
        <span className="shrink-0 text-[12px] text-fg-3">{t("dvr.update.whatsNew")}</span>
      </button>
    </li>
  )
}

function ModRow({ u, onOpen }: { u: DvrModUpdate; onOpen: () => void }) {
  const t = useT()
  return (
    <li className="flex items-center gap-2 rounded-xl pe-2 hover:bg-white/[0.05]">
      <button type="button" onClick={onOpen} className="flex min-w-0 flex-1 items-center gap-3 p-2 text-start">
        <span className="grid size-11 shrink-0 place-items-center rounded-lg bg-[var(--dvr-accent-soft)]"><Puzzle className="size-5 text-[var(--dvr-accent-text)]" /></span>
        <span className="min-w-0 flex-1">
          <span className="block truncate text-[13.5px] font-semibold"><bdi>{modName(t, u.id, u.key)}</bdi></span>
          <span className="block truncate font-mono text-[11px] text-[var(--dvr-accent-text)] rtl:text-right" dir="ltr">{u.tag} → {u.latest}</span>
          <span className="block truncate text-[11.5px] text-fg-3"><bdi>{u.port}</bdi></span>
        </span>
      </button>
      <button type="button" onClick={() => { updateMod(u); onOpen() }} className="h-8 shrink-0 rounded-lg bg-white/[0.08] px-2.5 text-[12px] font-semibold text-fg hover:bg-white/[0.14]">{t("dvr.modsHub.update")}</button>
    </li>
  )
}

export function BellList({ ports, tests, mods, onPort, onMod }: { ports: Project[]; tests: Project[]; mods: DvrModUpdate[]; onPort: (p: Project, test: boolean) => void; onMod: (u: DvrModUpdate) => void }) {
  const t = useT()
  if (ports.length + tests.length + mods.length === 0) return <p className="px-4 py-6 text-center text-[13px] text-fg-3">{t("dvr.update.none")}</p>
  return (
    <div className="max-h-[440px] overflow-y-auto p-2">
      {ports.length + tests.length > 0 && (
        <section>
          <h3 className={heading}>{t("dvr.update.ports")}</h3>
          <ul>
            {ports.map((p) => <PortRow key={p.repo} p={p} test={false} onOpen={() => onPort(p, false)} />)}
            {tests.map((p) => <PortRow key={p.repo} p={p} test onOpen={() => onPort(p, true)} />)}
          </ul>
        </section>
      )}
      {mods.length > 0 && (
        <section>
          <h3 className={heading}>{t("dvr.update.mods")}</h3>
          <ul>
            {mods.map((u) => <ModRow key={`${u.repo} ${u.id}`} u={u} onOpen={() => onMod(u)} />)}
          </ul>
        </section>
      )}
    </div>
  )
}

export function UpdateBell({ onMods }: { onMods: () => void }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  const ports = useStore(useShallow((s) => (s.snap ? allProjects(s.snap).filter((p) => p.installed && !!p.update) : [])))
  const tests = useStore(useShallow((s) => (s.snap ? allProjects(s.snap).filter((p) => p.installed && !p.update && !!p.test) : [])))
  const mods = useStore((s) => s.snap?.mod_updates ?? NO_MODS)
  const count = ports.length + tests.length + mods.length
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
        {count > 0 && <span className="absolute -end-1 -top-1 grid min-w-[18px] place-items-center rounded-full bg-[var(--dvr-accent)] px-1 text-[10.5px] font-bold text-[var(--dvr-on-accent)]">{count}</span>}
      </button>
      <AnimatePresence>
        {open && (
          <motion.div
            initial={{ opacity: 0, y: -6, scale: 0.98 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -6, scale: 0.98 }}
            transition={{ duration: 0.15 }}
            dir="auto"
            className="absolute right-0 top-11 z-50 w-[360px] overflow-hidden rounded-[18px] border border-white/10 bg-[#170f21]/95 shadow-[0_24px_60px_-20px_rgb(0_0_0/0.9)] backdrop-blur-xl"
          >
            <div className="flex items-center justify-between border-b border-white/[0.07] px-4 py-3">
              <span className="text-[13px] font-semibold">{t("dvr.update.bell")}</span>
              <button type="button" onClick={() => setOpen(false)} aria-label={t("dvr.ports.close")} className="text-fg-3 hover:text-fg"><X className="size-4" /></button>
            </div>
            <BellList
              ports={ports}
              tests={tests}
              mods={mods}
              onPort={(p, test) => { setOpen(false); openWhatsNew(p.repo, test) }}
              onMod={(u) => { setOpen(false); openMods(u, onMods) }}
            />
          </motion.div>
        )}
      </AnimatePresence>
    </div>
  )
}

const TOLD = "dvrlauncher.updateTold"

export function untold(keys: string[]): string[] {
  let told: string[] = []
  try {
    told = JSON.parse(localStorage.getItem(TOLD) ?? "[]") as string[]
  } catch {
    told = []
  }
  const fresh = keys.filter((key) => !told.includes(key))
  if (fresh.length > 0) localStorage.setItem(TOLD, JSON.stringify([...told, ...fresh].slice(-200)))
  return fresh
}

export function UpdateWatch({ onMods }: { onMods: () => void }) {
  const t = useT()
  const p = usePlayed()
  const repo = p?.installed ? p.repo : null
  const test = !!p?.installed && !p.update && !!p.test
  const update = p?.installed ? (p.update ?? p.test ?? null) : null
  const name = p?.name ?? ""
  const mods = useStore((s) => s.snap?.mod_updates ?? NO_MODS)
  const goMods = useRef(onMods)
  useEffect(() => { goMods.current = onMods })
  useEffect(() => {
    if (!repo || !update || untold([`${repo}@${update}`]).length === 0) return
    toast(t(test ? "dvr.notify.testTitle" : "dvr.notify.title", { name }), {
      description: t(test ? "dvr.update.testNotice" : "dvr.notify.body"),
      duration: 20_000,
      action: { label: t("dvr.notify.open"), onClick: () => openWhatsNew(repo, test) },
    })
  }, [repo, update, test, name, t])
  useEffect(() => {
    const keyOf = (u: DvrModUpdate) => `${u.id}@${u.latest}`
    const fresh = untold([...new Set(mods.map(keyOf))])
    const first = mods.find((u) => keyOf(u) === fresh[0])
    if (!first) return
    const only = fresh.length === 1
    toast(only ? t("dvr.notify.title", { name: modName(t, first.id, first.key) }) : t("dvr.notify.modsTitle", { n: fresh.length }), {
      description: only ? t("dvr.notify.modBody", { port: first.port, from: first.tag, to: first.latest }) : undefined,
      duration: 20_000,
      action: { label: t("dvr.notify.openMods"), onClick: () => openMods(first, goMods.current) },
    })
  }, [mods, t])
  return null
}
