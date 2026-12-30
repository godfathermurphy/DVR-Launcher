import { useEffect, useState, type ReactNode } from "react"
import { useShallow } from "zustand/react/shallow"
import { motion } from "motion/react"
import { ArchiveRestore, ArrowDownToLine, BookCopy, BookMarked, FolderOpen, Gamepad2, Link2, Loader2, Save, ShieldCheck, Trophy, Unlink, X } from "lucide-react"
import { toast } from "sonner"
import { restoreBackup } from "@/features/dialogs/save-import"
import { intlLocale, useT } from "@/i18n"
import { inTauri, pickFolder } from "@/lib/api"
import { allProjects, run, useStore } from "@/lib/store"
import type { SaveBackup, SaveSlot, SaveSource } from "@/lib/types"
import { cn } from "@/lib/utils"
import { AchievementsCard } from "./achievements"
import { Card } from "./parts"
import { ActButton } from "./play-button"
import { backUpStory, StoriesCard } from "./stories"

const seconds = () => Math.floor(Date.now() / 1000)
const when = (unix: number | null) => (unix ? new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(unix * 1000)) : "—")
const size = (bytes: number) => (bytes >= 1 << 30 ? `${(bytes / (1 << 30)).toFixed(1)} GB` : `${Math.max(1, Math.round(bytes / (1 << 20)))} MB`)

type Room = "mine" | "bring" | "stories" | "achievements"
const ROOMS: Room[] = ["mine", "bring", "stories", "achievements"]
const ROOM_ICONS = { mine: Save, bring: ArrowDownToLine, stories: BookCopy, achievements: Trophy } as const

function StoryHero({ repo, onBring }: { repo: string; onBring(): void }) {
  const t = useT()
  const [slots, setSlots] = useState<SaveSlot[] | null>(null)
  const [copies, setCopies] = useState<number | null>(null)
  const story = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === repo)?.story ?? null : null))
  const running = useStore((s) => s.snap?.job.running ?? false)
  useEffect(() => {
    setSlots(null)
    void run<SaveSlot[]>({ type: "save_slots", repo }).then((l) => setSlots(l ?? []))
    void run<SaveBackup[]>({ type: "save_backups", repo }).then((l) => setCopies(l?.length ?? 0))
  }, [repo, story?.last_copy])
  const latest = slots?.slice().sort((a, b) => (b.modified ?? 0) - (a.modified ?? 0))[0] ?? null
  return (
    <motion.section initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.25 }} className="relative flex min-h-[232px] flex-col justify-end overflow-hidden rounded-[20px] p-6">
      <img src="/gta6/art/jason-lucia-02.webp" alt="" draggable={false} className="absolute inset-0 size-full object-cover object-[50%_28%]" />
      <div className="absolute inset-0 bg-[#0b0b10]/60" />
      <div className="relative flex flex-wrap items-end justify-between gap-4">
        <div className="min-w-0">
          <h2 className="font-display text-[32px] font-extrabold leading-tight text-white">{latest ? <bdi>{latest.display}</bdi> : t("dvr.progress.hero.title")}</h2>
          <p className="mt-1 min-h-5 text-[13.5px] text-white/80">
            {latest ? t("dvr.progress.hero.savedAt", { when: when(latest.modified) }) : slots ? t("dvr.progress.hero.noSave") : null}
          </p>
          <p className="mt-2 flex flex-wrap items-center gap-x-2 text-[12.5px] text-white/75">
            {story?.failed ? (
              <button type="button" onClick={() => void run({ type: "copy_story", repo })} className="font-semibold text-[#f5c46b] hover:underline">{t("dvr.progress.copyFailed")} · {t("dvr.progress.copyNow")}</button>
            ) : (
              <span className="inline-flex items-center gap-1.5 font-semibold text-[#9ef0cf]"><ShieldCheck className="size-3.5" />{story?.copying ? t("dvr.progress.copying") : t("dvr.progress.protectedAuto")}</span>
            )}
            {(story?.last_copy || copies) ? <span>{[story?.last_copy ? t("dvr.progress.lastCopy", { when: when(story.last_copy) }) : null, copies ? t("dvr.progress.hero.copies", { n: copies }) : null].filter(Boolean).join(" · ")}</span> : null}
          </p>
        </div>
        {latest ? (
          <ActButton className="shrink-0" disabled={running} icon={ShieldCheck} text={t("dvr.stories.backUp")} onClick={() => void backUpStory(repo)} />
        ) : slots ? (
          <ActButton strong className="shrink-0" icon={ArrowDownToLine} text={t("dvr.progress.bring")} onClick={onBring} />
        ) : null}
      </div>
    </motion.section>
  )
}

function Tile({ icon: Icon }: { icon: typeof Save }) {
  return <span aria-hidden className="grid size-9 shrink-0 place-items-center rounded-xl bg-[var(--dvr-accent-soft)]"><Icon className="size-[17px] text-[var(--dvr-accent-text)]" /></span>
}

function Rows({ children }: { children: ReactNode }) {
  return <div className="divide-y divide-white/[0.06] overflow-hidden rounded-2xl bg-black/20">{children}</div>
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
            <ActButton className="shrink-0" text={t("dvr.progress.turnOn")} onClick={() => void turnOn()} />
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
        <Rows>
          {slots.map((s) => (
            <div key={s.id} className="flex items-center gap-3 px-4 py-3">
              <Tile icon={Gamepad2} />
              <div className="min-w-0 flex-1">
                <p className="truncate text-[13.5px] font-semibold"><bdi>{s.display}</bdi></p>
                <p className="mt-0.5 text-[12px] text-fg-3"><bdi>{when(s.modified)}</bdi></p>
              </div>
              <span className="shrink-0 text-[12px] tabular-nums text-fg-4" dir="ltr">{size(s.bytes)}</span>
            </div>
          ))}
        </Rows>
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
        <Rows>
          {sources.map((s) => (
            <div key={s.path} className="px-4 py-3 text-[13.5px]">
              <div className="flex items-center gap-3">
                <Tile icon={s.kind === "folder" ? FolderOpen : Gamepad2} />
                <div className="min-w-0 flex-1">
                  <div className="truncate font-semibold"><bdi>{name(s)}</bdi></div>
                  <div className="mt-0.5 text-[12px] text-fg-3">{t("dvr.progress.sourceLine", { n: s.saves, size: size(s.bytes) })} · <bdi>{when(s.newest)}</bdi></div>
                </div>
                {confirm?.path === s.path ? null : (
                  <ActButton className="shrink-0" icon={ArrowDownToLine} text={t("dvr.progress.bringThis")} onClick={() => setConfirm(s)} />
                )}
              </div>
              {confirm?.path === s.path && (
                <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: "auto" }} className="mt-2.5 rounded-lg bg-[#f2b33d]/[0.08] p-2.5 text-[12px] text-[#f6cf7f]">
                  <p>{s.replaces > 0 ? t("dvr.progress.replaces", { n: s.replaces }) : t("dvr.progress.adds")} {t("dvr.progress.backupFirst")}</p>
                  <div className="mt-2 flex gap-2">
                    <ActButton strong disabled={busy} className="shrink-0" text={t("dvr.progress.confirm")} onClick={() => void bring(s)} />
                    <button type="button" disabled={busy} onClick={() => setConfirm(null)} className="h-10 px-3 text-[13px] text-fg-2 hover:text-fg">{t("dvr.progress.cancel")}</button>
                  </div>
                </motion.div>
              )}
            </div>
          ))}
        </Rows>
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
  const [most, setMost] = useState(5)
  const story = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === repo)?.story ?? null : null))
  const notices = useStore(useShallow((s) => s.snap?.story_notices ?? []))
  const load = () => void run<SaveBackup[]>({ type: "save_backups", repo }).then((l) => setList(l ?? []))
  useEffect(load, [repo, story?.last_copy])
  return (
    <Card
      title={t("dvr.progress.backups")}
      icon={ShieldCheck}
      aside={story?.failed ? <ActButton className="shrink-0" text={t("dvr.progress.copyNow")} onClick={() => void run({ type: "copy_story", repo })} /> : undefined}
    >
      {story?.failed && <p className="mb-2 text-[12.5px] text-[#f5c46b]" dir="auto">{t("dvr.progress.copyFailed")}: {story.failed.text}</p>}
      {notices.map((n) => (
        <div key={n.id} className="mb-2 flex items-start gap-2 rounded-xl border border-[#f5b544]/25 bg-[#f5b544]/[0.06] px-3 py-2 text-[12.5px] text-[#f5c46b]">
          <span className="min-w-0 flex-1" dir="auto">{n.text}</span>
          <button type="button" onClick={() => void run({ type: "dismiss_story_notice", id: n.id })} aria-label={t("common.close")} className="text-fg-3 hover:text-fg"><X className="size-3.5" /></button>
        </div>
      ))}
      {list === null ? <Loader2 className="size-4 animate-spin text-fg-3" /> : list.length === 0 ? <p className="text-[13px] text-fg-3">{t("dvr.progress.noBackups")}</p> : (
        <Rows>
          {list.slice(0, most).map((b) => (
            <div key={b.id} className="group flex items-center gap-3 px-4 py-3">
              <Tile icon={ShieldCheck} />
              <div className="min-w-0 flex-1">
                <p className="truncate text-[13.5px] font-semibold"><bdi>{when(b.at)}</bdi></p>
                <p className="mt-0.5 truncate text-[12px] text-fg-3">{copyLabel(b, t)}</p>
              </div>
              <button type="button" onClick={() => void restoreBackup(repo, b.id).then((ok) => ok && load())} className="flex h-8 shrink-0 items-center gap-1.5 rounded-lg px-2.5 text-[12.5px] text-fg-3 transition-colors hover:bg-white/[0.08] hover:text-fg"><ArchiveRestore className="size-4" />{t("dvr.progress.restore")}</button>
            </div>
          ))}
          {list.length > most && <button type="button" onClick={() => setMost((n) => n + 12)} className="h-10 w-full text-[12.5px] text-fg-3 transition-colors hover:bg-white/[0.04] hover:text-fg">{t("dvr.online.servers.more", { count: list.length - most })}</button>}
        </Rows>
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
    <Card title={t("dvr.library.title")} icon={BookMarked}>
      <p className="mb-3 text-[12.5px] leading-relaxed text-fg-3">{t("dvr.library.lead", { source: list?.source || "Americas Launcher" })}</p>
      {list === null ? <Loader2 className="size-4 animate-spin text-fg-3" /> : list.saves.length === 0 ? <p className="text-[13px] text-fg-3">{t("dvr.library.empty")}</p> : (
        <div className="grid grid-cols-2 gap-x-6">
          {list.saves.map((sv) => (
            <div key={sv.file} className="flex items-center gap-3 border-b border-white/[0.06] py-2">
              <BookMarked aria-hidden className="size-4 shrink-0 text-[var(--dvr-accent-text)]" />
              <span className="min-w-0 flex-1 truncate text-[13px] rtl:text-right" dir="ltr">{sv.name}</span>
              <button type="button" disabled={busy !== null} onClick={() => void add(sv.file)} className="flex h-8 shrink-0 items-center gap-1.5 rounded-lg px-2.5 text-[12.5px] text-[var(--dvr-accent-text)] transition-colors hover:bg-white/[0.08] disabled:opacity-50">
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
  const [room, setRoom] = useState<Room>("mine")
  const target = installed.find((p) => p.repo === repo) ?? installed.find((p) => p.repo === selected) ?? installed[0] ?? null
  return (
    <div className="p-8">
      <div className="mb-6 flex flex-wrap items-end justify-between gap-x-6 gap-y-3">
        <h1 className="font-display text-[40px] tracking-[-0.02em] font-extrabold leading-none">{t("dvr.nav.progress")}</h1>
        {installed.length > 1 && (
          <div role="group" aria-label={t("dvr.progress.port")} className="flex flex-wrap gap-1.5">
            {installed.map((p) => (
              <button key={p.repo} type="button" aria-pressed={p.repo === target?.repo} onClick={() => setRepo(p.repo)} dir="ltr" className={cn("h-9 rounded-full px-4 text-[13px] transition-colors", p.repo === target?.repo ? "bg-[var(--dvr-accent)] font-semibold text-[var(--dvr-on-accent)]" : "bg-white/[0.05] text-fg-2 hover:bg-white/[0.1] hover:text-fg")}>{p.name}</button>
            ))}
          </div>
        )}
      </div>
      {!target ? (
        <p className="py-12 text-center text-fg-3">{t("dvr.progress.noPorts")}</p>
      ) : (
        <>
          <StoryHero repo={target.repo} onBring={() => setRoom("bring")} />
          <div role="tablist" className="mt-4 mb-5 flex flex-wrap gap-1 border-b border-white/[0.07]">
            {ROOMS.map((id) => {
              const Icon = ROOM_ICONS[id]
              return (
              <button key={id} type="button" role="tab" aria-selected={room === id} onClick={() => setRoom(id)} className={cn("relative flex h-11 items-center gap-2 px-3 text-[14px] font-medium transition-colors", room === id ? "text-fg" : "text-fg-3 hover:text-fg-2")}>
                {room === id && <motion.span layoutId="dvr-story-room" transition={{ type: "spring", stiffness: 420, damping: 34 }} className="absolute inset-x-2 -bottom-px h-[2px] rounded-full bg-[var(--dvr-accent)]" />}
                <Icon className={cn("size-[17px] transition-colors", room === id && "text-[var(--dvr-accent-text)]")} />
                {t(`dvr.progress.rooms.${id}`)}
              </button>
              )
            })}
          </div>
          <motion.div key={`${room}:${target.repo}`} initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ duration: 0.16 }}>
            {room === "mine" ? (
              <div className="grid grid-cols-2 items-start gap-4">
                <Slots repo={target.repo} />
                <Backups repo={target.repo} />
              </div>
            ) : room === "bring" ? (
              <div className="grid gap-4">
                <Bring repo={target.repo} />
                <Shared />
                <Library repo={target.repo} />
              </div>
            ) : room === "stories" ? <StoriesCard repo={target.repo} /> : <AchievementsCard p={target} />}
          </motion.div>
        </>
      )}
    </div>
  )
}
