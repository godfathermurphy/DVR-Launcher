import { useEffect, useState } from "react"
import { ArchiveRestore, BookCopy, Check, Copy, Download, FilePlus2, Gamepad2, Loader2, MoreHorizontal, Pencil, Play, Share2, ShieldCheck, Trash2, Users } from "lucide-react"
import { toast } from "sonner"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/components/ui/menu"
import { formatBytes, formatList, intlLocale, t as translate, useT } from "@/i18n"
import { inTauri, pickFile, saveFile } from "@/lib/api"
import { allProjects, run, useStore } from "@/lib/store"
import type { CoopMod, StoriesView, StoryInfo, StoryPreview } from "@/lib/types"
import { cn } from "@/lib/utils"
import { Card } from "./parts"

const EXTENSION = "dvrstory"

function when(at: number) {
  return new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(at * 1000))
}

export function freeName(base: string, stories: Pick<StoryInfo, "name">[]): string {
  const taken = new Set(stories.map((s) => s.name.toLowerCase()))
  if (!taken.has(base.toLowerCase())) return base
  for (let n = 2; n < 1000; n++) {
    const name = `${base} ${n}`
    if (!taken.has(name.toLowerCase())) return name
  }
  return base
}

export function newestSlot(story: Pick<StoryInfo, "slots">): string | null {
  const slot = story.slots.slice().sort((a, b) => (b.modified ?? 0) - (a.modified ?? 0))[0]
  return slot?.display ?? null
}

export function pickFirst(view: Pick<StoriesView, "stories">): string {
  return view.stories[0]?.id ?? "new"
}

function fileName(name: string) {
  const plain = name.replace(/[<>:"/\\|?*\u0000-\u001f]/g, "").trim()
  return `${plain || "story"}.${EXTENSION}`
}

async function loadStories(repo: string): Promise<StoriesView | null> {
  return (await run<StoriesView>({ type: "stories", repo })) ?? null
}

export async function shareStory(repo: string, id: string | null, name: string): Promise<boolean> {
  const path = inTauri ? await saveFile(translate("dvr.stories.shareTitle"), fileName(name), [{ name: translate("dvr.stories.fileType"), extensions: [EXTENSION] }]) : `C:\\Users\\player\\Desktop\\${fileName(name)}`
  if (!path) return false
  const saved = await run<string>({ type: "story_export", repo, id, name, path })
  if (!saved) return false
  toast.success(translate("dvr.stories.shared"), { description: saved, duration: 9000 })
  return true
}

export async function backUpStory(repo: string): Promise<void> {
  const done = await run<{ id: string | null; made: boolean }>({ type: "back_up_story", repo })
  if (!done) return
  toast.success(done.id === null ? translate("dvr.stories.backUpNone") : done.made ? translate("dvr.stories.backedUp") : translate("dvr.stories.backUpSame"))
}

function SlotLine({ story }: { story: StoryInfo }) {
  const t = useT()
  const newest = newestSlot(story)
  return (
    <span className="block truncate text-[12px] text-fg-3">
      {story.slots.length === 0 ? t("dvr.stories.noSave") : <><bdi>{newest}</bdi> · {t("dvr.stories.slots", { count: story.slots.length })}</>}
      {" · "}
      {story.played ? t("dvr.stories.played", { when: when(story.played) }) : t("dvr.stories.madeAt", { when: when(story.made) })}
      {story.from ? <> · {t("dvr.stories.from", { name: story.from })}</> : null}
    </span>
  )
}

function Naming({ value, onChange, onDone, onCancel, busy, action }: { value: string; onChange(v: string): void; onDone(): void; onCancel(): void; busy: boolean; action: string }) {
  const t = useT()
  return (
    <div className="mt-2 flex items-center gap-2">
      <Input autoFocus value={value} maxLength={40} onChange={(e) => onChange(e.target.value)} onKeyDown={(e) => e.key === "Enter" && value.trim() && onDone()} aria-label={t("dvr.stories.name")} className="flex-1" />
      <Button size="sm" variant="primary" disabled={busy || !value.trim()} onClick={onDone}>{busy && <Loader2 className="animate-spin" />}{action}</Button>
      <Button size="sm" variant="ghost" disabled={busy} onClick={onCancel}>{t("dvr.stories.cancel")}</Button>
    </div>
  )
}

export function ImportStoryDialog({ repo, path, taken, onDone, onClose }: { repo: string; path: string; taken: Pick<StoryInfo, "name">[]; onDone(story: StoryInfo): void; onClose(): void }) {
  const t = useT()
  const [preview, setPreview] = useState<StoryPreview | null>(null)
  const [name, setName] = useState("")
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    void run<StoryPreview>({ type: "story_preview", repo, path }).then((p) => {
      if (!p) return onClose()
      setPreview(p)
      setName(freeName(translate("dvr.stories.friendName", { name: p.name || translate("dvr.stories.nameCoop") }).slice(0, 40), taken))
    })
  }, [repo, path])
  const add = async () => {
    setBusy(true)
    const story = await run<StoryInfo>({ type: "story_import", repo, path, name })
    setBusy(false)
    if (!story) return
    toast.success(t("dvr.stories.added", { name: story.name }))
    onDone(story)
  }
  const unknown = t("dvr.stories.unknown")
  const rows: [string, string][] = preview && !preview.refused ? [
    [t("dvr.stories.port"), preview.port || unknown],
    [t("dvr.stories.build"), preview.build || unknown],
    [t("dvr.stories.game"), `${preview.game || unknown} · ${t("dvr.stories.yours", { game: preview.here.game || unknown })}`],
    [t("dvr.stories.saves"), preview.slots.map((s) => s.display).join(", ") || "—"],
    [t("dvr.stories.size"), formatBytes(preview.bytes)],
    [t("dvr.stories.madeOn"), preview.made ? when(preview.made) : unknown],
  ] : []
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("dvr.stories.importTitle")}
      description={t("dvr.stories.importLead")}
      className="w-[min(560px,calc(100vw-48px))]"
      footer={
        <>
          <Button variant="primary" disabled={busy || !preview || !!preview.refused || !name.trim()} onClick={() => void add()}>{busy && <Loader2 className="animate-spin" />}{t("dvr.stories.add")}</Button>
          <Button variant="ghost" onClick={onClose}>{t("dvr.stories.cancel")}</Button>
        </>
      }
    >
      {!preview ? (
        <p className="flex items-center gap-2 py-3 text-[13px] text-fg-3"><Loader2 className="size-4 animate-spin" />{t("dvr.stories.importReading")}</p>
      ) : preview.refused ? (
        <div className="rounded-xl border border-[#f5b544]/25 bg-[#f5b544]/[0.06] px-3.5 py-3 text-[13px] text-[#f5c46b]" role="alert">
          <p dir="auto">{preview.reason}</p>
          {preview.refused === "game" && <p className="mt-1.5 text-[12px] text-fg-3" dir="ltr">{preview.game} → {preview.here.game}</p>}
        </div>
      ) : (
        <>
          <div className="text-[17px] font-bold" dir="auto">{preview.name}</div>
          <dl className="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 text-[13px]">
            {rows.map(([k, v]) => (
              <div key={k} className="contents">
                <dt className="text-fg-3">{k}</dt>
                <dd className="min-w-0 truncate" dir="auto">{v}</dd>
              </div>
            ))}
          </dl>
          <label className="mt-4 block text-[12px] text-fg-3">{t("dvr.stories.name")}</label>
          <Input value={name} maxLength={40} onChange={(e) => setName(e.target.value)} className="mt-1 w-full" />
          <p className="mt-3 text-[12px] leading-relaxed text-fg-3">{t("dvr.stories.honest")}</p>
        </>
      )}
    </Dialog>
  )
}

export async function chooseStoryFile(): Promise<string | null> {
  if (!inTauri) return "C:\\Users\\player\\Downloads\\Co-op.dvrstory"
  return pickFile(translate("dvr.stories.importPick"), [{ name: translate("dvr.stories.fileType"), extensions: [EXTENSION] }])
}

type Editing = { kind: "new"; from: "mine" | "fresh" | "story"; source?: string; name: string } | { kind: "rename"; id: string; name: string } | { kind: "delete"; id: string } | null

export function StoriesCard({ repo }: { repo: string }) {
  const t = useT()
  const running = useStore((s) => s.snap?.job.running ?? false)
  const filesOk = useStore((s) => s.snap?.files.ok ?? false)
  const [view, setView] = useState<StoriesView | null>(null)
  const [editing, setEditing] = useState<Editing>(null)
  const [busy, setBusy] = useState(false)
  const [importing, setImporting] = useState<string | null>(null)
  const load = () => void loadStories(repo).then(setView)
  useEffect(() => {
    setView(null)
    setEditing(null)
    load()
  }, [repo, running])
  const stories = view?.stories ?? []
  const startNew = (from: "mine" | "fresh" | "story", source?: string, base?: string) => setEditing({ kind: "new", from, source, name: freeName(base ?? (from === "fresh" ? t("dvr.stories.nameFresh") : t("dvr.stories.nameCoop")), stories) })
  const save = async () => {
    if (!editing || editing.kind === "delete") return
    setBusy(true)
    const done = editing.kind === "new"
      ? await run<StoryInfo>({ type: "story_create", repo, name: editing.name, from: editing.from, source: editing.source })
      : await run<StoryInfo>({ type: "story_rename", repo, id: editing.id, name: editing.name })
    setBusy(false)
    if (!done) return
    toast.success(editing.kind === "new" ? t("dvr.stories.createdToast", { name: done.name }) : t("dvr.stories.renamed"))
    setEditing(null)
    load()
  }
  const remove = async (id: string) => {
    setBusy(true)
    const done = await run({ type: "story_delete", repo, id }, t("dvr.stories.deleted"))
    setBusy(false)
    if (done !== undefined) setEditing(null)
    load()
  }
  const importFile = async () => {
    const path = await chooseStoryFile()
    if (path) setImporting(path)
  }
  const play = (id: string) => void run({ type: "start_with_save", repo, choice: { kind: "story", id } })
  return (
    <Card
      title={t("dvr.stories.title")}
      icon={BookCopy}
      className="col-span-2"
      aside={
        <Menu>
          <MenuTrigger asChild>
            <button type="button" disabled={running} className="flex items-center gap-1.5 rounded-full bg-white/[0.07] px-3 py-1 text-[12px] font-semibold normal-case tracking-normal text-fg hover:bg-white/[0.12] disabled:opacity-50"><FilePlus2 className="size-3.5" />{t("dvr.stories.new")}</button>
          </MenuTrigger>
          <MenuContent align="end">
            <MenuItem onSelect={() => startNew("mine")}>{t("dvr.stories.newCopy")}</MenuItem>
            <MenuItem onSelect={() => startNew("fresh")}>{t("dvr.stories.newFresh")}</MenuItem>
            <MenuSeparator />
            <MenuItem onSelect={() => void importFile()}>{t("dvr.stories.newImport")}</MenuItem>
          </MenuContent>
        </Menu>
      }
    >
      <p className="mb-1 text-[12.5px] leading-relaxed text-fg-3">{t("dvr.stories.lead")}</p>
      <p className="mb-1 flex items-start gap-1.5 text-[12px] leading-relaxed text-fg-3"><Users className="mt-0.5 size-3.5 shrink-0" />{t("dvr.stories.honest")}</p>
      <p className="mb-3 flex items-start gap-1.5 text-[12px] leading-relaxed text-fg-3"><ShieldCheck className="mt-0.5 size-3.5 shrink-0" />{t("dvr.stories.launchers")}</p>
      {editing?.kind === "new" && (
        <div className="mb-3 rounded-xl border border-[rgb(var(--dvr-accent-rgb)/0.35)] bg-[rgb(var(--dvr-accent-rgb)/0.06)] px-3 py-2.5">
          <div className="text-[12.5px] text-fg-2">{editing.from === "mine" ? t("dvr.stories.newCopy") : editing.from === "fresh" ? t("dvr.stories.newFresh") : t("dvr.stories.copyOf")}</div>
          <Naming value={editing.name} busy={busy} action={t("dvr.stories.create")} onChange={(name) => setEditing({ ...editing, name })} onDone={() => void save()} onCancel={() => setEditing(null)} />
        </div>
      )}
      {view === null ? <Loader2 className="size-4 animate-spin text-fg-3" /> : (
        <div className="space-y-1.5">
          <div className="flex items-center gap-3 rounded-xl border border-white/[0.06] bg-white/[0.02] px-3 py-2.5">
            <Gamepad2 className="size-4 shrink-0 text-[var(--dvr-accent-text)]" />
            <div className="min-w-0 flex-1">
              <div className="text-[13.5px] font-semibold">{t("dvr.stories.mine")}</div>
              <span className="block text-[12px] text-fg-3">{view.open ? t("dvr.stories.mineAside") : t("dvr.stories.mineLine")}</span>
            </div>
            <button type="button" disabled={running || !!view.open} onClick={() => void backUpStory(repo)} className="flex h-8 items-center gap-1.5 rounded-lg border border-white/10 px-2.5 text-[12.5px] hover:bg-white/[0.07] disabled:opacity-50"><ArchiveRestore className="size-3.5" />{t("dvr.stories.backUp")}</button>
            <button type="button" disabled={running || !!view.open} onClick={() => void shareStory(repo, null, t("dvr.stories.mine"))} aria-label={t("dvr.stories.share")} className="grid size-8 place-items-center rounded-lg border border-white/10 hover:bg-white/[0.07] disabled:opacity-50"><Share2 className="size-3.5" /></button>
          </div>
          {stories.length === 0 && <p className="px-1 py-2 text-[13px] text-fg-3">{t("dvr.stories.empty")}</p>}
          {stories.map((s) => (
            <div key={s.id} className="rounded-xl border border-white/[0.06] bg-white/[0.02] px-3 py-2.5">
              <div className="flex items-center gap-3">
                <BookCopy className="size-4 shrink-0 text-fg-3" />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="truncate text-[13.5px] font-semibold" dir="auto">{s.name}</span>
                    {view.open === s.id && <span className="shrink-0 rounded-md bg-[#f2b33d]/15 px-1.5 py-0.5 text-[10.5px] text-[#f6cf7f]">{t("dvr.stories.inGame")}</span>}
                  </div>
                  <SlotLine story={s} />
                </div>
                <button type="button" disabled={running || !filesOk || !!view.open} onClick={() => play(s.id)} className="flex h-8 items-center gap-1.5 rounded-lg bg-[var(--dvr-accent)] px-3 text-[12.5px] font-semibold text-[var(--dvr-on-accent)] hover:brightness-110 disabled:opacity-50"><Play className="size-3.5 fill-current" />{t("dvr.stories.play")}</button>
                <Menu>
                  <MenuTrigger asChild>
                    <button type="button" aria-label={t("dvr.stories.more")} className="grid size-8 place-items-center rounded-lg border border-white/10 hover:bg-white/[0.07]"><MoreHorizontal className="size-4" /></button>
                  </MenuTrigger>
                  <MenuContent align="end">
                    <MenuItem onSelect={() => setEditing({ kind: "rename", id: s.id, name: s.name })}><Pencil className="size-3.5" />{t("dvr.stories.rename")}</MenuItem>
                    <MenuItem disabled={running} onSelect={() => void shareStory(repo, s.id, s.name)}><Share2 className="size-3.5" />{t("dvr.stories.share")}</MenuItem>
                    <MenuItem disabled={running} onSelect={() => startNew("story", s.id, s.name)}><Copy className="size-3.5" />{t("dvr.stories.copyOf")}</MenuItem>
                    <MenuSeparator />
                    <MenuItem tone="danger" disabled={running || view.open === s.id} onSelect={() => setEditing({ kind: "delete", id: s.id })}><Trash2 className="size-3.5" />{t("dvr.stories.delete")}</MenuItem>
                  </MenuContent>
                </Menu>
              </div>
              {editing?.kind === "rename" && editing.id === s.id && (
                <Naming value={editing.name} busy={busy} action={t("dvr.stories.rename")} onChange={(name) => setEditing({ ...editing, name })} onDone={() => void save()} onCancel={() => setEditing(null)} />
              )}
              {editing?.kind === "delete" && editing.id === s.id && (
                <div className="mt-2 flex flex-wrap items-center gap-2 rounded-lg bg-[#e5484d]/[0.08] p-2.5 text-[12.5px]">
                  <span className="min-w-0 flex-1 text-fg-2" dir="auto">{t("dvr.stories.deleteSure", { name: s.name })}</span>
                  <Button size="sm" variant="danger-solid" disabled={busy} onClick={() => void remove(s.id)}><Trash2 />{t("dvr.stories.delete")}</Button>
                  <Button size="sm" variant="ghost" disabled={busy} onClick={() => setEditing(null)}>{t("dvr.stories.cancel")}</Button>
                </div>
              )}
            </div>
          ))}
        </div>
      )}
      {importing && (
        <ImportStoryDialog
          repo={repo}
          path={importing}
          taken={stories}
          onClose={() => setImporting(null)}
          onDone={() => {
            setImporting(null)
            load()
          }}
        />
      )}
    </Card>
  )
}

export function StoryPickDialog({ repo, coop, onClose }: { repo: string; coop: CoopMod[]; onClose(): void }) {
  const t = useT()
  const port = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === repo) ?? null : null))
  const filesOk = useStore((s) => s.snap?.files.ok ?? false)
  const running = useStore((s) => s.snap?.job.running ?? false)
  const [view, setView] = useState<StoriesView | null>(null)
  const [picked, setPicked] = useState<string>("new")
  const [name, setName] = useState("")
  const [busy, setBusy] = useState(false)
  const [importing, setImporting] = useState<string | null>(null)
  const mods = coop.length > 0 ? coop : view?.coop ?? []
  const vice = mods.some((m) => m.id === "viceLink")
  const load = (select?: string) =>
    void loadStories(repo).then((v) => {
      setView(v)
      if (!v) return
      setPicked(select ?? (coop.length > 0 || v.coop.length > 0 ? pickFirst(v) : "mine"))
      setName(freeName(translate("dvr.stories.nameCoop"), v.stories))
    })
  useEffect(() => load(), [repo])
  const start = async () => {
    setBusy(true)
    let id = picked
    if (picked === "new") {
      const made = await run<StoryInfo>({ type: "story_create", repo, name, from: "mine" })
      if (!made) return setBusy(false)
      id = made.id
    }
    const choice = id === "mine" ? { kind: "continue" as const } : { kind: "story" as const, id }
    const started = await run({ type: "start_with_save", repo, choice })
    setBusy(false)
    if (started !== undefined) onClose()
  }
  const option = (key: string, title: string, line: string, icon: typeof Play) => {
    const Icon = icon
    const on = picked === key
    return (
      <button key={key} type="button" role="radio" aria-checked={on} onClick={() => setPicked(key)} className={cn("flex w-full items-center gap-3 rounded-2xl border px-4 py-3 text-start transition", on ? "border-[rgb(var(--dvr-accent-rgb)/0.6)] bg-[rgb(var(--dvr-accent-rgb)/0.10)]" : "border-white/[0.08] bg-white/[0.02] hover:border-white/20")}>
        <Icon className="size-4 shrink-0 text-fg-3" />
        <span className="min-w-0 flex-1">
          <span className="block truncate text-[14px] font-semibold" dir="auto">{title}</span>
          <span className="mt-0.5 block truncate text-[12px] text-fg-3">{line}</span>
        </span>
        {on && <Check className="size-4 shrink-0 text-[var(--dvr-accent-text)]" strokeWidth={3} />}
      </button>
    )
  }
  if (importing) {
    return (
      <ImportStoryDialog
        repo={repo}
        path={importing}
        taken={view?.stories ?? []}
        onClose={() => setImporting(null)}
        onDone={(story) => {
          setImporting(null)
          load(story.id)
        }}
      />
    )
  }
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={port?.name}
      title={t("dvr.stories.pick.title")}
      description={mods.length > 0 ? t("dvr.stories.pick.lead", { mods: formatList(mods.map((m) => m.name)) }) : t("dvr.stories.pick.separate")}
      className="w-[min(600px,calc(100vw-48px))]"
      footer={
        <>
          <Button variant="primary" disabled={busy || !view || !filesOk || running || !!view?.open || (picked === "new" && !name.trim())} onClick={() => void start()}>
            {busy ? <Loader2 className="animate-spin" /> : <Play className="fill-current" />}{t("dvr.stories.pick.start")}
          </Button>
          <Button variant="ghost" onClick={onClose}>{t("dvr.stories.cancel")}</Button>
          <div className="me-auto flex gap-1">
            <Button size="sm" variant="ghost" onClick={() => useStore.getState().open({ kind: "saves", repo })}>{t("dvr.stories.pick.more")}</Button>
            <Button size="sm" variant="ghost" onClick={async () => { const path = await chooseStoryFile(); if (path) setImporting(path) }}><Download />{t("dvr.stories.newImport")}</Button>
          </div>
        </>
      }
    >
      {!view ? (
        <p className="flex items-center gap-2 py-3 text-[13px] text-fg-3"><Loader2 className="size-4 animate-spin" /></p>
      ) : (
        <div role="radiogroup" aria-label={t("dvr.stories.pick.title")} className="space-y-2">
          {view.stories.map((s) => option(s.id, s.name, s.slots.length === 0 ? t("dvr.stories.noSave") : `${newestSlot(s)} · ${s.played ? t("dvr.stories.played", { when: when(s.played) }) : t("dvr.stories.madeAt", { when: when(s.made) })}`, BookCopy))}
          {option("new", t("dvr.stories.pick.newCopy"), t("dvr.stories.pick.newCopyLine"), FilePlus2)}
          {picked === "new" && <Input value={name} maxLength={40} onChange={(e) => setName(e.target.value)} aria-label={t("dvr.stories.name")} className="w-full" />}
          {option("mine", t("dvr.stories.mine"), t("dvr.stories.pick.mineLine"), Gamepad2)}
        </div>
      )}
      {view?.open && <p className="mt-3 text-[12.5px] text-[#f5c46b]" role="alert">{t("dvr.stories.stillIn")}</p>}
      <p className="mt-3 text-[12px] leading-relaxed text-fg-3">{t("dvr.stories.honest")}</p>
      {vice && <p className="mt-2 rounded-xl bg-white/[0.04] px-3 py-2 text-[12px] leading-relaxed text-fg-2">{t("dvr.stories.pick.jasonLucia")}</p>}
    </Dialog>
  )
}
