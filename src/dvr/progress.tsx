import { useEffect, useState } from "react"
import { useShallow } from "zustand/react/shallow"
import { motion } from "motion/react"
import { ArchiveRestore, ArrowDownToLine, BookMarked, FolderOpen, Link2, Loader2, Save, ShieldCheck, Unlink, X } from "lucide-react"
import { toast } from "sonner"
import { restoreBackup } from "@/features/dialogs/save-import"
import { useT } from "@/i18n"
import { inTauri, pickFolder } from "@/lib/api"
import { allProjects, run, useStore } from "@/lib/store"
import type { SaveBackup, SaveSlot, SaveSource } from "@/lib/types"
import { cn } from "@/lib/utils"
import { AchievementsCard } from "./achievements"
import { Card } from "./parts"
import { backUpStory, StoriesCard } from "./stories"

const seconds = () => Math.floor(Date.now() / 1000)
const when = (unix: number | null) => (unix ? new Date(unix * 1000).toLocaleString() : "—")
const size = (bytes: number) => (bytes >= 1 << 30 ? `${(bytes / (1 << 30)).toFixed(1)} GB` : `${Math.max(1, Math.round(bytes / (1 << 20)))} MB`)

function StoryHero({ repo, name }: { repo: string; name: string }) {
  const t = useT()
  const [slots, setSlots] = useState<SaveSlot[] | null>(null)
  const [copies, setCopies] = useState<number | null>(null)
  const story = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === repo)?.story ?? null : null))
  useEffect(() => {
    setSlots(null)
    void run<SaveSlot[]>({ type: "save_slots", repo }).then((l) => setSlots(l ?? []))
    void run<SaveBackup[]>({ type: "save_backups", repo }).then((l) => setCopies(l?.length ?? 0))
  }, [repo, story?.last_copy])
  const latest = slots?.slice().sort((a, b) => (b.modified ?? 0) - (a.modified ?? 0))[0] ?? null
  return (
    <motion.section initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.25 }} className="relative overflow-hidden rounded-2xl">
      <img src="/gta6/art/jason-lucia-02.webp" alt="" draggable={false} className="absolute inset-0 size-full object-cover" />
      <div className="absolute inset-0 bg-[#0b0b10]/65" />
      <div className="relative flex flex-wrap items-end justify-between gap-4 p-6">
        <div className="min-w-0">
          <div className="text-[12px] uppercase tracking-[0.14em] text-white/60 rtl:text-right" dir="ltr">{name}</div>
          <h2 className="mt-1 font-display text-[28px] font-extrabold leading-tight text-white">{t("dvr.progress.hero.title")}</h2>
          {latest ? (
            <p className="mt-1 text-[14px] text-white/85"><bdi>{t("dvr.progress.hero.lastSave", { name: latest.display })}</bdi> · {t("dvr.progress.hero.savedAt", { when: when(latest.modified) })}</p>
          ) : slots ? (
            <p className="mt-1 text-[14px] text-white/75">{t("dvr.progress.hero.noSave")}</p>
          ) : null}
        </div>
        <div className="flex flex-col items-start gap-1.5 text-[12.5px] rtl:items-end">
          {story?.failed ? (
            <button type="button" onClick={() => void run({ type: "copy_story", repo })} className="rounded-full bg-[#f5b544]/20 px-3 py-1 font-semibold text-[#f5c46b] hover:bg-[#f5b544]/30">{t("dvr.progress.copyFailed")} · {t("dvr.progress.copyNow")}</button>
          ) : (
            <span className="inline-flex items-center gap-1.5 rounded-full bg-[#35d49a]/20 px-3 py-1 font-semibold text-[#9ef0cf]"><ShieldCheck className="size-3.5" />{story?.copying ? t("dvr.progress.copying") : t("dvr.progress.protectedAuto")}</span>
          )}
          {(story?.last_copy || copies) ? (
            <span className="text-white/70">{[story?.last_copy ? t("dvr.progress.lastCopy", { when: when(story.last_copy) }) : null, copies ? t("dvr.progress.hero.copies", { n: copies }) : null].filter(Boolean).join(" · ")}</span>
          ) : null}
        </div>
      </div>
    </motion.section>
  )
}

function Shared() {
  const t = useT()
  const shared = useStore((s) => s.snap?.settings.saves_shared ?? false)
  const dir = useStore((s) => s.snap?.settings.saves_dir ?? "")
  const turnOn = async () => {
    const folder = inTauri ? await pickFolder(t("dvr.progress.pickShared")) : "C:\\DVR\\Saves"
    if (folder) void run({ type: "choose_saves_dir", path: folder })
  }
  return (
    <section className="relative overflow-hidden dvr-card p-6">
      <div className="flex items-start gap-4">
        <div className={cn("grid size-12 shrink-0 place-items-center rounded-2xl", shared ? "bg-[#35d49a]/15 text-[#7ee6bf]" : "bg-[rgb(var(--dvr-accent-rgb)/0.20)] text-[var(--dvr-accent-text)]")}>
          {shared ? <Link2 className="size-6" /> : <Unlink className="size-6" />}
        </div>
        <div className="min-w-0 flex-1">
          <div className="text-[17px] font-bold">{shared ? t("dvr.progress.sharedOn") : t("dvr.progress.sharedOff")}</div>
          <p className="mt-1 text-[13px] text-fg-2">{shared ? t("dvr.progress.sharedOnHint") : t("dvr.progress.sharedOffHint")}</p>
          {shared && <p className="mt-2 truncate font-mono text-[12px] text-fg-3 rtl:text-right" dir="ltr" data-selectable>{dir}</p>}
        </div>
        <div className="flex shrink-0 gap-2">
          {shared ? (
            <>
              <button type="button" onClick={() => void run({ type: "open", what: "saves" })} aria-label={t("dvr.progress.openFolder")} className="grid size-10 place-items-center rounded-xl border border-white/10 hover:bg-white/[0.07]"><FolderOpen className="size-4" /></button>
              <button type="button" onClick={() => void run({ type: "use_default_saves_dir" })} className="h-10 rounded-xl border border-white/10 px-3 text-[13px] hover:bg-white/[0.07]">{t("dvr.progress.turnOff")}</button>
            </>
          ) : (
            <button type="button" onClick={() => void turnOn()} className="h-10 rounded-xl dvr-primary px-4 text-[13px] font-bold text-[var(--dvr-on-accent)] hover:brightness-110">{t("dvr.progress.turnOn")}</button>
          )}
        </div>
      </div>
    </section>
  )
}

function Slots({ repo }: { repo: string }) {
  const t = useT()
  const [slots, setSlots] = useState<SaveSlot[] | null>(null)
  useEffect(() => {
    setSlots(null)
    void run<SaveSlot[]>({ type: "save_slots", repo }).then((l) => setSlots(l ?? []))
  }, [repo])
  return (
    <Card title={t("dvr.progress.slots")} icon={Save}>
      {slots === null ? <Loader2 className="size-4 animate-spin text-fg-3" /> : slots.length === 0 ? <p className="text-[13px] text-fg-3">{t("dvr.progress.noSlots")}</p> : (
        <div className="space-y-1.5">
          {slots.map((s) => (
            <div key={s.id} className="flex items-center gap-3 rounded-xl border border-white/[0.06] bg-white/[0.02] px-3 py-2 text-[13px]">
              <Save className="size-4 text-[var(--dvr-accent-text)]" />
              <span className="min-w-0 flex-1 truncate" dir="auto">{s.display}</span>
              <span className="text-[12px] text-fg-3" dir="ltr">{when(s.modified)}</span>
              <span className="text-[12px] text-fg-3" dir="ltr">{size(s.bytes)}</span>
            </div>
          ))}
        </div>
      )}
    </Card>
  )
}

function Bring({ repo }: { repo: string }) {
  const t = useT()
  const [sources, setSources] = useState<SaveSource[] | null>(null)
  const [confirm, setConfirm] = useState<SaveSource | null>(null)
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    setSources(null)
    void run<{ sources: SaveSource[] }>({ type: "save_transfer_scan", repo }).then((f) => setSources(f?.sources ?? []))
  }, [repo])
  const name = (s: SaveSource) => (s.kind === "fork" || s.kind === "folder" ? s.name : t(`saveImport.transfer.kinds.${s.kind}`))
  const pick = async () => {
    const folder = inTauri ? await pickFolder(t("dvr.progress.pickSource")) : "C:\\Games\\Ignition"
    if (!folder) return
    const found = await run<{ sources: SaveSource[] }>({ type: "save_transfer_scan", repo, folder })
    const one = found?.sources[0]
    if (one) setSources((l) => [...(l ?? []).filter((x) => x.path !== one.path), one])
    else toast(t("dvr.progress.noneThere"))
  }
  const bring = async (s: SaveSource) => {
    setBusy(true)
    const done = await run<{ backup: string | null; imported: number }>({ type: "save_transfer_import", repo, path: s.path, at: seconds() })
    setBusy(false)
    setConfirm(null)
    if (done) toast.success(t("dvr.progress.brought", { n: done.imported }))
  }
  return (
    <Card title={t("dvr.progress.bring")} icon={ArrowDownToLine} aside={<button type="button" onClick={() => void pick()} className="text-[12px] text-[var(--dvr-accent-text)] hover:underline">{t("dvr.progress.otherFolder")}</button>}>
      <p className="mb-3 text-[12px] text-fg-3">{t("dvr.progress.bringHint")}</p>
      {sources === null ? <Loader2 className="size-4 animate-spin text-fg-3" /> : sources.length === 0 ? <p className="text-[13px] text-fg-3">{t("dvr.progress.noSources")}</p> : (
        <div className="space-y-1.5">
          {sources.map((s) => (
            <div key={s.path} className="rounded-xl border border-white/[0.06] bg-white/[0.02] px-3 py-2.5 text-[13px]">
              <div className="flex items-center gap-3">
                <div className="min-w-0 flex-1">
                  <div className="truncate font-semibold" dir="auto">{name(s)}</div>
                  <div className="text-[12px] text-fg-3">{t("dvr.progress.sourceLine", { n: s.saves, size: size(s.bytes) })} · <span dir="ltr">{when(s.newest)}</span></div>
                </div>
                {confirm?.path === s.path ? null : (
                  <button type="button" onClick={() => setConfirm(s)} className="h-9 rounded-xl border border-[rgb(var(--dvr-accent-rgb)/0.50)] bg-[rgb(var(--dvr-accent-rgb)/0.15)] px-3 text-[13px] hover:bg-[rgb(var(--dvr-accent-rgb)/0.25)]">{t("dvr.progress.bringThis")}</button>
                )}
              </div>
              {confirm?.path === s.path && (
                <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} className="mt-2.5 rounded-lg bg-[#f2b33d]/[0.08] p-2.5 text-[12px] text-[#f6cf7f]">
                  <p>{s.replaces > 0 ? t("dvr.progress.replaces", { n: s.replaces }) : t("dvr.progress.adds")} {t("dvr.progress.backupFirst")}</p>
                  <div className="mt-2 flex gap-2">
                    <button type="button" disabled={busy} onClick={() => void bring(s)} className="flex h-8 items-center gap-1.5 rounded-lg bg-[var(--dvr-accent)] px-3 font-bold text-[var(--dvr-on-accent)] disabled:opacity-60">{busy && <Loader2 className="size-3.5 animate-spin" />}{t("dvr.progress.confirm")}</button>
                    <button type="button" disabled={busy} onClick={() => setConfirm(null)} className="h-8 rounded-lg border border-white/10 px-3 text-fg-2">{t("dvr.progress.cancel")}</button>
                  </div>
                </motion.div>
              )}
            </div>
          ))}
        </div>
      )}
    </Card>
  )
}

function copyLabel(b: SaveBackup, t: ReturnType<typeof useT>): string {
  if (b.reason !== "play" || !b.moment) return t(`dvr.progress.reason.${b.reason}`)
  return t(`dvr.progress.moment.${b.moment === "after" && b.outcome === "crashed" ? "crashed" : b.moment}`)
}

function Backups({ repo }: { repo: string }) {
  const t = useT()
  const [list, setList] = useState<SaveBackup[] | null>(null)
  const story = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === repo)?.story ?? null : null))
  const notices = useStore(useShallow((s) => s.snap?.story_notices ?? []))
  const running = useStore((s) => s.snap?.job.running ?? false)
  const load = () => void run<SaveBackup[]>({ type: "save_backups", repo }).then((l) => setList(l ?? []))
  useEffect(load, [repo, story?.last_copy])
  return (
    <Card
      title={t("dvr.progress.backups")}
      icon={ShieldCheck}
      aside={story?.failed ? (
        <button type="button" onClick={() => void run({ type: "copy_story", repo })} className="rounded-full bg-[#f5b544]/15 px-2.5 py-0.5 text-[11px] text-[#f5c46b] hover:bg-[#f5b544]/25">{t("dvr.progress.copyNow")}</button>
      ) : (
        <span className="flex items-center gap-1.5">
          <span className="rounded-full bg-[#35d49a]/15 px-2.5 py-0.5 text-[11px] text-[#7ee6bf]">{story?.copying ? t("dvr.progress.copying") : t("dvr.progress.protectedAuto")}</span>
          <button type="button" disabled={running} onClick={() => void backUpStory(repo).then(load)} className="rounded-full bg-white/[0.07] px-2.5 py-0.5 text-[11px] normal-case tracking-normal text-fg hover:bg-white/[0.12] disabled:opacity-50">{t("dvr.stories.backUp")}</button>
        </span>
      )}
    >
      {story?.failed && <p className="mb-2 text-[12.5px] text-[#f5c46b]" dir="auto">{t("dvr.progress.copyFailed")}: {story.failed.text}</p>}
      {notices.map((n) => (
        <div key={n.id} className="mb-2 flex items-start gap-2 rounded-xl border border-[#f5b544]/25 bg-[#f5b544]/[0.06] px-3 py-2 text-[12.5px] text-[#f5c46b]">
          <span className="min-w-0 flex-1" dir="auto">{n.text}</span>
          <button type="button" onClick={() => void run({ type: "dismiss_story_notice", id: n.id })} aria-label={t("common.close")} className="text-fg-3 hover:text-fg"><X className="size-3.5" /></button>
        </div>
      ))}
      {story?.last_copy ? <p className="mb-2 text-[12px] text-fg-3">{t("dvr.progress.lastCopy", { when: when(story.last_copy) })}</p> : null}
      {list === null ? <Loader2 className="size-4 animate-spin text-fg-3" /> : list.length === 0 ? <p className="text-[13px] text-fg-3">{t("dvr.progress.noBackups")}</p> : (
        <div className="space-y-1.5">
          {list.slice(0, 6).map((b) => (
            <div key={b.id} className="flex items-center gap-3 rounded-xl border border-white/[0.06] bg-white/[0.02] px-3 py-2 text-[13px]">
              <span className="min-w-0 flex-1 truncate" dir="ltr">{when(b.at)}</span>
              <span className="text-[12px] text-fg-3">{copyLabel(b, t)}</span>
              <button type="button" onClick={() => void restoreBackup(repo, b.id).then((ok) => ok && load())} aria-label={t("dvr.progress.restore")} className="grid size-8 place-items-center rounded-lg border border-white/10 hover:bg-white/[0.07]"><ArchiveRestore className="size-4" /></button>
            </div>
          ))}
        </div>
      )}
    </Card>
  )
}

function Library({ repo }: { repo: string }) {
  const t = useT()
  const [list, setList] = useState<{ source: string; page: string; saves: { file: string; name: string }[] } | null>(null)
  const [busy, setBusy] = useState<string | null>(null)
  useEffect(() => {
    void run<{ source: string; page: string; saves: { file: string; name: string }[] }>({ type: "story_saves" }).then((r) => setList(r ?? { source: "", page: "", saves: [] }))
  }, [])
  const add = async (file: string) => {
    setBusy(file)
    const name = await run<string>({ type: "story_save_get", file })
    setBusy(null)
    if (!name) return
    toast.success(t("dvr.library.added", { name }), { description: t("dvr.library.addedHint"), duration: 9000 })
    useStore.getState().open({ kind: "saves", repo })
  }
  return (
    <Card title={t("dvr.library.title")} icon={BookMarked} className="col-span-2">
      <p className="mb-3 text-[12.5px] leading-relaxed text-fg-3">{t("dvr.library.lead", { source: list?.source || "Americas Launcher" })}</p>
      {list === null ? <Loader2 className="size-4 animate-spin text-fg-3" /> : list.saves.length === 0 ? <p className="text-[13px] text-fg-3">{t("dvr.library.empty")}</p> : (
        <div className="grid grid-cols-2 gap-2">
          {list.saves.map((sv) => (
            <div key={sv.file} className="flex items-center gap-3 rounded-xl border border-white/[0.06] bg-white/[0.02] px-3 py-2">
              <span className="min-w-0 flex-1 truncate text-[13px]" dir="ltr">{sv.name}</span>
              <button type="button" disabled={busy !== null} onClick={() => void add(sv.file)} className="flex h-8 shrink-0 items-center gap-1.5 rounded-lg bg-white/[0.08] px-3 text-[12.5px] hover:bg-white/[0.14] disabled:opacity-50">
                {busy === sv.file ? <Loader2 className="size-3.5 animate-spin" /> : <ArrowDownToLine className="size-3.5" />}{t("dvr.library.add")}
              </button>
            </div>
          ))}
        </div>
      )}
    </Card>
  )
}

export function DvrProgress() {
  const t = useT()
  const installed = useStore(useShallow((s) => (s.snap ? allProjects(s.snap).filter((p) => p.installed) : [])))
  const selected = useStore((s) => s.snap?.selected ?? null)
  const [repo, setRepo] = useState<string | null>(null)
  const target = installed.find((p) => p.repo === repo) ?? installed.find((p) => p.repo === selected) ?? installed[0] ?? null
  return (
    <div className="space-y-5 p-8 pt-4">
      <h1 className="font-display text-[40px] tracking-[-0.02em] font-extrabold leading-none">{t("dvr.nav.progress")}</h1>
      {target && <StoryHero repo={target.repo} name={target.name} />}
      <Shared />
      {!target ? (
        <p className="py-12 text-center text-fg-3">{t("dvr.progress.noPorts")}</p>
      ) : (
        <>
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-[13px] text-fg-3">{t("dvr.progress.port")}</span>
            {installed.map((p) => (
              <button key={p.repo} type="button" onClick={() => setRepo(p.repo)} dir="ltr" className={cn("h-9 rounded-full border px-3.5 text-[13px]", p.repo === target.repo ? "border-[rgb(var(--dvr-accent-rgb)/0.60)] bg-[rgb(var(--dvr-accent-rgb)/0.20)]" : "border-white/10 text-fg-2 hover:bg-white/[0.06]")}>{p.name}</button>
            ))}
          </div>
          <div className="grid grid-cols-2 gap-4">
            <Slots repo={target.repo} />
            <Bring repo={target.repo} />
            <Backups repo={target.repo} />
            <Library repo={target.repo} />
            <StoriesCard repo={target.repo} />
            <AchievementsCard p={target} />
          </div>
        </>
      )}
    </div>
  )
}
