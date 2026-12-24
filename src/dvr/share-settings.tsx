import { useEffect, useMemo, useRef, useState, type ReactNode } from "react"
import { create } from "zustand"
import { AnimatePresence, motion } from "motion/react"
import { ArrowLeft, ArrowRight, Car, Check, ClipboardPaste, Copy, FolderOpen, Gamepad2, History, Layers, Loader2, Monitor, Palette, Pencil, Plus, Puzzle, RotateCcw, Save, Share2, ShieldCheck, SlidersHorizontal, Sparkles, Trash2, TriangleAlert, Undo2 } from "lucide-react"
import { toast } from "sonner"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Select } from "@/components/ui/select"
import { useLocale, useT } from "@/i18n"
import dvrMessages from "@/i18n/messages/en/dvr"
import { urlKey } from "@/i18n/mod-texts"
import { act, copyText, inTauri, pickFile, saveFile } from "@/lib/api"
import { memoryLabel, outputLabel } from "@/lib/format"
import { run, useStore } from "@/lib/store"
import type { DvrLibView, MemorySaver, OutputResolution, Project, ShareExportView, ShareGroup, ShareImportView, ShareLine, ShareModNote, ShareRefused } from "@/lib/types"
import { cn } from "@/lib/utils"
import { isExtra, isPicture, isUntested, PRODUCTS, WORDS } from "@/features/library/larp-game-settings"
import { refreshPortSettings, useValueLabel } from "@/features/library/port-settings"
import type { CatalogMod } from "./catalog-types"
import { libraryId, setModsTab } from "./mods"
import { linkHost } from "./car-names"
import { FAMILY_NAMES, type Family } from "./port-family"
import { HostCars } from "./host-cars"

type Tab = "mine" | "friend" | "setups"
type PartId = "game" | "dvr" | "look" | "mods"
type Parts = Record<PartId, boolean>
type PresetId = "settings" | "mods" | "both" | "all"
type ModState = "same" | "other" | "missing" | "unknown" | "gone" | "blocked" | "page" | "windows" | "port" | "loading"
type Outcome = "done" | "failed" | "waiting"
type Refusal = { refused: ShareRefused }
type Answer<T> = T | Refusal | null | undefined

interface Setup {
  id: string
  kind: "import" | "mine" | "switch"
  from: string
  name: string
  on: boolean
  at: number
  settings: number
  mods: number
  look: boolean
}

interface Restored {
  applied: number
  removed: string[]
  failed: { id: string; error: string }[]
  offers: { id: string; version: string; source: string; have: string | null; previous: boolean }[]
}

const PRESETS: { id: PresetId; icon: typeof Puzzle; parts: Parts }[] = [
  { id: "settings", icon: SlidersHorizontal, parts: { game: true, dvr: true, look: false, mods: false } },
  { id: "mods", icon: Puzzle, parts: { game: false, dvr: false, look: false, mods: true } },
  { id: "both", icon: Layers, parts: { game: true, dvr: true, look: false, mods: true } },
  { id: "all", icon: Sparkles, parts: { game: true, dvr: true, look: true, mods: true } },
]

const PART_ICONS: Record<PartId, typeof Puzzle> = { game: Gamepad2, dvr: Monitor, look: Palette, mods: Puzzle }
const GROUPS: ShareGroup[] = ["dvr", "own", "game", "switches", "look"]
const VENDORS: Record<string, string> = { nvidia: "NVIDIA", amd: "AMD", intel: "Intel", apple: "Apple" }
const SHARED_OWN = { ultrawide: "ultrawide", allow_tearing: "tearing", vsync: "vsync", async_compute: "async", weather_fix: "weather", skip_intro: "skip" } as const
const SWITCH_IDS = ["rt", "ultrawide", "weather", "vsync", "tearing", "async", "roads"] as const

const isRefusal = (v: unknown): v is Refusal => !!v && typeof v === "object" && "refused" in v
const isPortField = (key: string): key is keyof typeof dvrMessages.portSettings.fields => key in dvrMessages.portSettings.fields
const isSharedOwn = (key: string): key is keyof typeof SHARED_OWN => key in SHARED_OWN
const isSwitch = (key: string): key is (typeof SWITCH_IDS)[number] => (SWITCH_IDS as readonly string[]).includes(key)
const isTune = (key: string): key is keyof typeof dvrMessages.reshadeTune.items => key in dvrMessages.reshadeTune.items
const isLook = (key: string): key is keyof typeof dvrMessages.modsHub.reshade.looks => key in dvrMessages.modsHub.reshade.looks
const isFamily = (key: string): key is Family => key in FAMILY_NAMES

const useCatalog = create<{ list: CatalogMod[] | null; failed: boolean }>(() => ({ list: null, failed: false }))

async function loadCatalog() {
  if (useCatalog.getState().list) return
  try {
    if (!inTauri) {
      useCatalog.setState({ list: (await import("@/dev/mock")).mockCatalog, failed: false })
      return
    }
    const { invoke } = await import("@tauri-apps/api/core")
    useCatalog.setState({ list: await invoke<CatalogMod[]>("dvr_mods_catalog"), failed: false })
  } catch {
    useCatalog.setState({ failed: true })
  }
}

function useCatalogList() {
  const state = useCatalog()
  useEffect(() => void loadCatalog(), [])
  return state
}

function catalogFor(list: CatalogMod[] | null, note: Pick<ShareModNote, "id" | "source">): CatalogMod | undefined {
  if (!list) return undefined
  return list.find((m) => (m.install?.id ?? libraryId(m.repo)) === note.id) ?? (note.source ? list.find((m) => urlKey(m.repo) === note.source || (m.keys ?? []).includes(note.source)) : undefined)
}

function canInstall(mod: CatalogMod | undefined, windows: boolean, modsHere: boolean) {
  const hint = mod?.install
  return !!mod && windows && modsHere && !hint?.gone && !hint?.blocked && (!hint || hint.host)
}

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms))

async function installMod(repo: string, mod: CatalogMod, onProgress: (pct: number | null) => void): Promise<Outcome> {
  const id = mod.install?.id ?? libraryId(mod.repo)
  const base = { type: "dvr_lib_run" as const, repo, source: mod.repo, direct: mod.direct ?? null, needs: mod.needs ?? null, deps: mod.deps ?? [] }
  try {
    await act({ ...base, step: "install" })
  } catch {
    return "failed"
  }
  let confirmed = false
  for (let i = 0; i < 1800; i++) {
    await wait(1000)
    let view: DvrLibView
    try {
      view = await act<DvrLibView>({ type: "dvr_library", repo })
    } catch {
      continue
    }
    const state = view.mods.find((m) => m.id === id)
    const p = state?.progress
    onProgress(p && p.total > 0 ? Math.min(100, Math.round((p.done / p.total) * 100)) : null)
    const job = state?.job
    if (!job) {
      if (state?.installed) return "done"
      if (i >= 20) return "failed"
      continue
    }
    if (job.state === "running") continue
    if (job.state === "done") return "done"
    if (job.state === "failed") return "failed"
    if (job.preview.kind === "files" && !confirmed) {
      confirmed = true
      try {
        await act({ ...base, step: "confirm" })
      } catch {
        return "failed"
      }
      continue
    }
    return "waiting"
  }
  return "waiting"
}

function ModPicture({ mod, className }: { mod?: CatalogMod; className?: string }) {
  const [broken, setBroken] = useState(false)
  const owner = mod && !mod.adult ? /^https?:\/\/(www\.)?github\.com\/([\w.-]+)\//i.exec(mod.repo)?.[2] : undefined
  const src = mod && !mod.adult ? (mod.vm6?.thumb ?? (owner ? `https://avatars.githubusercontent.com/${owner}?s=96` : null)) : null
  return (
    <span className={cn("relative grid size-11 shrink-0 place-items-center overflow-hidden rounded-xl bg-[linear-gradient(160deg,rgb(var(--dvr-accent-2-rgb,140_90_255)/0.35),#120a19)] ring-1 ring-white/10", className)}>
      {src && !broken ? <img src={src} alt="" draggable={false} loading="lazy" decoding="async" referrerPolicy="no-referrer" onError={() => setBroken(true)} className="size-full object-cover" /> : <Puzzle className="size-5 text-white/40" />}
    </span>
  )
}

function Tick({ on, onChange, label, disabled }: { on: boolean; onChange(on: boolean): void; label: string; disabled?: boolean }) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={on}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!on)}
      className={cn("grid size-5 shrink-0 place-items-center rounded-md border transition disabled:opacity-35", on ? "border-[var(--dvr-accent)] bg-[var(--dvr-accent)] text-white" : "border-white/25 bg-white/[0.04] hover:border-white/45")}
    >
      {on && <Check className="size-3.5" strokeWidth={3} />}
    </button>
  )
}

function Switchy({ on, onChange, label, disabled }: { on: boolean; onChange(on: boolean): void; label: string; disabled?: boolean }) {
  return (
    <button type="button" role="switch" aria-checked={on} aria-label={label} disabled={disabled} onClick={() => onChange(!on)} className={cn("relative h-6 w-11 shrink-0 rounded-full border transition-colors disabled:opacity-40", on ? "border-[var(--dvr-accent)] bg-[var(--dvr-accent)]" : "border-white/15 bg-white/[0.08]")}>
      <motion.span layout transition={{ type: "spring", stiffness: 600, damping: 36 }} className={cn("absolute top-[3px] size-4 rounded-full bg-white shadow", on ? "end-[3px]" : "start-[3px]")} />
    </button>
  )
}

function Badge({ children, tone = "plain" }: { children: ReactNode; tone?: "plain" | "good" | "warn" | "bad" | "accent" }) {
  const tones = {
    plain: "bg-white/[0.07] text-fg-2",
    good: "bg-[#35d49a]/15 text-[#8fe9c5]",
    warn: "bg-[#f2b33d]/15 text-[#f6cf7f]",
    bad: "bg-[#ff6b7a]/12 text-[#ffb3bb]",
    accent: "bg-[var(--dvr-accent)]/20 text-fg",
  }
  return <span className={cn("inline-flex h-6 shrink-0 items-center gap-1 rounded-md px-2 text-[11.5px] font-semibold", tones[tone])}>{children}</span>
}

function SectionTitle({ icon: Icon, children, aside }: { icon: typeof Puzzle; children: ReactNode; aside?: ReactNode }) {
  return (
    <div className="mb-2 flex items-center gap-2">
      <Icon className="size-3.5 text-fg-3" />
      <h5 className="min-w-0 flex-1 truncate text-[12px] font-semibold uppercase tracking-wide text-fg-3">{children}</h5>
      {aside}
    </div>
  )
}

function useCardText() {
  const t = useT()
  return (vendor: string, vram: string) => {
    const maker = vendor ? (VENDORS[vendor] ?? t("dvr.share.otherVendor")) : ""
    const size = vram ? (vram === "4" ? t("dvr.share.gbSmall") : t("dvr.share.gb", { n: vram })) : ""
    return [maker, size].filter(Boolean).join(" · ")
  }
}

function useLineText() {
  const t = useT()
  const ownValue = useValueLabel()
  const onOff = (v: string) => (v === "on" ? t("larp.values.on") : v === "off" ? t("larp.values.off") : v)
  const gameValue = (v: string) => {
    if (v.toLowerCase() === "default") return t("larp.default")
    const word = WORDS[v.toLowerCase()]
    if (word) return t(`larp.values.${word}`)
    return PRODUCTS[v.toLowerCase()] ?? v.replace(/^(\d+)x(\d+)$/, "$1 × $2")
  }
  const dvrName = (key: string) => {
    switch (key) {
      case "console":
        return t("library.graphics.console")
      case "frame_rate":
        return t("library.graphics.frameRate")
      case "dlss_model":
        return t("larp.dlssModel")
      case "fsr_auto_exposure":
        return t("larp.fsrExposure")
      case "smooth_shaders":
        return t("larp.smoothShaders")
      case "stream_budget":
        return t("library.graphics.streamBudget")
      case "skip_intro":
        return t("library.graphics.skipIntro")
      case "render_scale":
        return t("library.graphics.preset")
      case "output":
        return t("library.graphics.output")
      case "memory":
        return t("library.graphics.memory")
      case "fix_8gb":
        return t("library.graphics.fix8gb")
      case "bright_shadows":
        return t("library.graphics.brightShadows")
      case "fullscreen":
        return t("library.graphics.fullscreen")
      default:
        return key
    }
  }
  const dvrValue = (key: string, v: string) => {
    if (key === "console") return v === "series-s" ? "Series S" : v === "series-x" ? "Series X" : v
    if (key === "frame_rate" && v === "default") return t("library.graphics.frameRateDefault")
    if (key === "dlss_model" && v === "default") return t("larp.dlssModelDefault")
    if (key === "render_scale") return Number.isFinite(Number(v)) ? `${Math.round(Number(v) * 100)}%` : v
    if (key === "output") return outputLabel(v as OutputResolution)
    if (key === "memory") return memoryLabel(v as MemorySaver)
    return onOff(v)
  }
  const name = (line: Pick<ShareLine, "group" | "key">) => {
    const key = line.key
    switch (line.group) {
      case "game":
        return isPicture(key) ? t(`larp.picture.${key}.label`) : isExtra(key) ? t(`dvr.larpx.${key}.label`) : isUntested(key) ? t(`larp.untestedOptions.${key}`) : key
      case "own":
        return isSharedOwn(key) ? t(`dvr.portOptions.${SHARED_OWN[key]}`) : isPortField(key) ? t(`dvr.portSettings.fields.${key}`) : key
      case "dvr":
        return dvrName(key)
      case "switches":
        return isSwitch(key) ? t(`dvr.portOptions.${key}`) : key
      case "look":
        return key === "look" ? t("dvr.tune.look") : key === "performance" ? t("dvr.reshadeTune.performance") : isTune(key) ? t(`dvr.reshadeTune.items.${key}`) : key
    }
  }
  const value = (line: Pick<ShareLine, "group" | "key">, v: string) => {
    switch (line.group) {
      case "game":
        return gameValue(v)
      case "own":
        return ownValue(line.key, v)
      case "dvr":
        return dvrValue(line.key, v)
      case "switches":
        return onOff(v)
      case "look":
        return line.key === "look" ? (isLook(v) ? t(`dvr.modsHub.reshade.looks.${v}`) : v) : onOff(v)
    }
  }
  return { name, value }
}

function useSetupName() {
  const t = useT()
  const locale = useLocale()
  const moment = (at: number) => (at > 0 ? new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(at * 1000) : "")
  return (s: Setup) => {
    if (s.name) return { title: s.name, when: moment(s.at) }
    if (s.kind === "switch") return { title: s.from ? t("dvr.sets.beforeSwitch", { name: s.from }) : t("dvr.sets.beforeAnySwitch"), when: moment(s.at) }
    const title = s.kind === "mine" ? t("dvr.share.setups.mine") : s.from ? t("dvr.share.setups.before", { port: s.from }) : t("dvr.share.setups.beforeAny")
    return { title, when: moment(s.at) }
  }
}

const NO_SETUPS: Setup[] = []
const useSetups = create<{ repo: string | null; list: Setup[] }>(() => ({ repo: null, list: NO_SETUPS }))

async function refreshSetups(repo: string) {
  try {
    const list = await act<Setup[]>({ type: "share_setups", repo })
    useSetups.setState({ repo, list: Array.isArray(list) ? list : [] })
  } catch {
    useSetups.setState({ repo, list: [] })
  }
}

function useSetupList(repo: string) {
  const list = useSetups((s) => (s.repo === repo ? s.list : NO_SETUPS))
  useEffect(() => void refreshSetups(repo), [repo])
  return list
}

export function ShareSettingsButton({ p, onOpenMods, className }: { p: Project; onOpenMods?(): void; className?: string }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  return (
    <>
      <button type="button" onClick={() => setOpen(true)} className={cn("flex h-11 items-center justify-center gap-2.5 rounded-xl bg-white/[0.06] px-5 text-[14px] font-semibold text-fg ring-1 ring-white/10 backdrop-blur transition hover:bg-white/[0.12]", className)}>
        <Share2 className="size-[17px]" />
        {t("dvr.share.button")}
      </button>
      {open && <ShareDialog p={p} onClose={() => setOpen(false)} onOpenMods={onOpenMods} />}
    </>
  )
}

function NameForm({ initial = "", busy, onSave, onCancel }: { initial?: string; busy?: boolean; onSave(name: string): void; onCancel?(): void }) {
  const t = useT()
  const [name, setName] = useState(initial)
  const ready = name.trim() !== "" && !busy
  return (
    <form
      className="flex min-w-0 flex-1 items-center gap-2"
      onSubmit={(e) => {
        e.preventDefault()
        if (ready) onSave(name.trim())
      }}
    >
      <Input autoFocus dir="auto" maxLength={40} value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === "Escape" && onCancel && (e.stopPropagation(), onCancel())} placeholder={t("dvr.sets.name")} aria-label={t("dvr.sets.name")} className="h-9 min-w-0 flex-1 rounded-xl" />
      <button type="submit" disabled={!ready} aria-label={t("dvr.sets.save")} title={t("dvr.sets.save")} className="dvr-primary grid size-9 shrink-0 place-items-center rounded-xl disabled:opacity-50">
        {busy ? <Loader2 className="size-4 animate-spin" /> : <Check className="size-4" />}
      </button>
    </form>
  )
}

export function QuickSets({ p, onOpenMods, className }: { p: Project; onOpenMods?(): void; className?: string }) {
  const t = useT()
  const setups = useSetupList(p.repo)
  const named = setups.filter((s) => s.name)
  const [naming, setNaming] = useState(false)
  const [busy, setBusy] = useState<string | null>(null)
  const [manage, setManage] = useState(false)
  const playing = useStore((s) => !!s.snap?.job.running)
  const wasPlaying = useRef(playing)
  useEffect(() => {
    if (wasPlaying.current && !playing) void refreshSetups(p.repo)
    wasPlaying.current = playing
  }, [playing, p.repo])
  const save = async (name: string) => {
    setBusy("save")
    const list = await run<Setup[]>({ type: "share_setup_save", repo: p.repo, name }, t("dvr.sets.saved", { name }))
    if (Array.isArray(list)) {
      useSetups.setState({ repo: p.repo, list })
      setNaming(false)
    }
    setBusy(null)
  }
  const pick = async (s: Setup) => {
    setBusy(s.id)
    const answer = await run<Answer<Restored>>({ type: "share_restore", repo: p.repo, id: s.id })
    setBusy(null)
    if (isRefusal(answer)) {
      toast.error(t("dvr.share.setups.gone"))
      return
    }
    if (!answer) return
    if (answer.failed.length > 0 || answer.offers.length > 0) toast.warning(t("dvr.sets.partly", { name: s.name }))
    else toast.success(t("dvr.sets.on", { name: s.name }))
    void refreshPortSettings(p.repo)
    void refreshSetups(p.repo)
  }
  return (
    <div className={cn("rounded-[14px] border border-white/10 bg-white/[0.04] px-4 py-3", className)}>
      <div className="flex items-center justify-between gap-3">
        <span className="flex min-w-0 items-center gap-2.5 text-[14px] font-semibold"><Layers className="size-4 shrink-0 text-fg-3" /><span className="truncate">{t("dvr.sets.title")}</span></span>
        {setups.length > 0 && <button type="button" onClick={() => setManage(true)} className="shrink-0 text-[12.5px] text-fg-3 transition hover:text-fg">{t("dvr.sets.manage")}</button>}
      </div>
      <div className="mt-2.5 flex flex-wrap items-center gap-2">
        {named.map((s) => (
          <button key={s.id} type="button" aria-pressed={s.on} disabled={busy !== null || playing || s.on} onClick={() => void pick(s)} className={cn("flex h-9 max-w-full items-center gap-2 rounded-xl px-3.5 text-[13px] font-semibold ring-1 transition", s.on ? "bg-white/[0.09] text-fg ring-[rgb(var(--dvr-accent-rgb)/0.6)]" : "bg-white/[0.05] text-fg-2 ring-white/10 hover:bg-white/[0.11] hover:text-fg disabled:opacity-50")}>
            {busy === s.id ? <Loader2 className="size-4 shrink-0 animate-spin" /> : s.on ? <Check className="size-4 shrink-0 text-[var(--dvr-accent-text)]" /> : null}
            <bdi className="truncate">{s.name}</bdi>
          </button>
        ))}
        {naming ? (
          <NameForm busy={busy === "save"} onSave={(name) => void save(name)} onCancel={() => setNaming(false)} />
        ) : (
          <button type="button" disabled={busy !== null} onClick={() => setNaming(true)} className="flex h-9 items-center gap-2 rounded-xl border border-dashed border-white/15 px-3.5 text-[13px] text-fg-3 transition hover:border-white/30 hover:text-fg disabled:opacity-50">
            <Plus className="size-4" />
            {t("dvr.sets.saveCurrent")}
          </button>
        )}
      </div>
      {manage && <ShareDialog p={p} first="setups" onClose={() => { setManage(false); void refreshSetups(p.repo) }} onOpenMods={onOpenMods} />}
    </div>
  )
}

function ShareDialog({ p, first = "mine", onClose, onOpenMods }: { p: Project; first?: Tab; onClose(): void; onOpenMods?(): void }) {
  const t = useT()
  const [tab, setTab] = useState<Tab>(first)
  const tabs: { id: Tab; icon: typeof Puzzle }[] = [
    { id: "mine", icon: Share2 },
    { id: "friend", icon: ClipboardPaste },
    { id: "setups", icon: History },
  ]
  const openMods = () => {
    setModsTab("library")
    onClose()
    onOpenMods?.()
  }
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("dvr.share.title")} eyebrow={<bdi>{p.name}</bdi>} className="max-w-[720px] w-[min(720px,calc(100vw-48px))]">
      <div role="tablist" aria-label={t("dvr.share.title")} className="mb-5 grid grid-cols-3 gap-1 rounded-2xl bg-white/[0.05] p-1">
        {tabs.map(({ id, icon: Icon }) => (
          <button key={id} type="button" role="tab" aria-selected={tab === id} onClick={() => setTab(id)} className={cn("relative flex h-10 items-center justify-center gap-2 rounded-xl text-[13px] transition", tab === id ? "font-semibold text-fg" : "text-fg-3 hover:text-fg")}>
            {tab === id && <motion.span layoutId="share-tab" transition={{ type: "spring", stiffness: 520, damping: 40 }} className="absolute inset-0 rounded-xl bg-white/[0.09] shadow-[inset_0_0_0_1px_rgb(var(--dvr-accent-rgb,140_90_255)/0.5)]" />}
            <Icon className="relative size-4" />
            <span className="relative truncate">{t(`dvr.share.tabs.${id}`)}</span>
          </button>
        ))}
      </div>
      <AnimatePresence mode="wait">
        <motion.div key={tab} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.16 }}>
          {tab === "mine" ? <MinePanel p={p} /> : tab === "friend" ? <FriendPanel p={p} onOpenMods={openMods} onSetups={() => setTab("setups")} /> : <SetupsPanel p={p} onOpenMods={openMods} />}
        </motion.div>
      </AnimatePresence>
    </Dialog>
  )
}

function MinePanel({ p }: { p: Project }) {
  const t = useT()
  const setups = useSetupList(p.repo)
  const setupName = useSetupName()
  const { list: catalog } = useCatalogList()
  const [parts, setParts] = useState<Parts>(PRESETS[0].parts)
  const [leftOut, setLeftOut] = useState<string[]>([])
  const [from, setFrom] = useState("now")
  const [view, setView] = useState<ShareExportView | null>(null)
  const [gone, setGone] = useState(false)
  const installed = view?.installed ?? []
  const installedKey = installed.map((m) => m.id).join("|")
  const chosenMods = parts.mods ? installed.filter((m) => !leftOut.includes(m.id)).map((m) => m.id) : []
  const chosenKey = chosenMods.join("|")
  const cars = view?.cars ?? []
  const carsKey = cars.map((c) => c.car).join("|")
  const chosenCars = parts.mods ? cars.filter((c) => !leftOut.includes(`car:${c.car}`)).map((c) => c.car) : []
  const chosenCarsKey = chosenCars.join("|")

  useEffect(() => {
    let live = true
    void act<Answer<ShareExportView>>({ type: "share_export", repo: p.repo, game: parts.game, dvr: parts.dvr, look: parts.look, mods: chosenKey ? chosenKey.split("|") : [], cars: chosenCarsKey ? chosenCarsKey.split("|") : [], setup: from === "now" ? null : from })
      .then((answer) => {
        if (!live) return
        if (isRefusal(answer)) {
          setGone(true)
          setFrom("now")
          return
        }
        setGone(false)
        if (answer) setView(answer)
      })
      .catch(() => {})
    return () => {
      live = false
    }
  }, [p.repo, parts.game, parts.dvr, parts.look, chosenKey, chosenCarsKey, from, installedKey, carsKey])

  const preset = PRESETS.find((x) => (Object.keys(x.parts) as PartId[]).every((k) => x.parts[k] === parts[k]))?.id ?? null
  const counts: Record<PartId, number> = { game: view?.parts.game ?? 0, dvr: view?.parts.dvr ?? 0, look: view?.parts.look ?? 0, mods: installed.length + cars.length }
  const usable = (id: PartId) => counts[id] > 0
  const nothing = !(["game", "dvr", "look", "mods"] as PartId[]).some((id) => parts[id] && usable(id))
  const code = view && !nothing ? view.code : ""
  const name = `${p.name.replace(/[^\p{L}\p{N}]+/gu, "-").replace(/^-+|-+$/g, "") || "dvr"}.dvrsettings`
  const save = async () => {
    const path = await saveFile(t("dvr.share.saveTitle"), name, [{ name: t("dvr.share.fileKind"), extensions: ["dvrsettings"] }])
    if (typeof path !== "string") return
    await run({ type: "share_save", repo: p.repo, path, game: parts.game, dvr: parts.dvr, look: parts.look, mods: chosenMods, cars: chosenCars, setup: from === "now" ? null : from }, t("dvr.share.saved"))
  }
  const copy = async () => {
    try {
      await copyText(code)
      toast.success(t("dvr.share.copied"))
    } catch (error) {
      toast.error(String(error))
    }
  }
  const parts4: { id: PartId; hint: string; none: string | null }[] = [
    { id: "game", hint: t("dvr.share.parts.gameHint"), none: null },
    { id: "dvr", hint: t("dvr.share.parts.dvrHint"), none: null },
    { id: "look", hint: t("dvr.share.parts.lookHint"), none: t("dvr.share.parts.lookNone") },
    { id: "mods", hint: t("dvr.share.parts.modsHint"), none: t("dvr.share.parts.modsNone") },
  ]

  return (
    <div className="space-y-5 pb-5">
      {setups.length > 0 && (
        <div className="flex flex-wrap items-center gap-3">
          <span className="text-[12.5px] text-fg-3">{t("dvr.share.from")}</span>
          <Select label={t("dvr.share.from")} value={from} onChange={setFrom} options={[{ value: "now", label: t("dvr.share.fromNow") }, ...setups.map((s) => ({ value: s.id, label: `${setupName(s).title} · ${setupName(s).when}` }))]} className="min-w-64" />
          {gone && <span className="text-[12px] text-[#ffb3bb]">{t("dvr.share.setups.gone")}</span>}
        </div>
      )}
      <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
        {PRESETS.map(({ id, icon: Icon, parts: next }) => (
          <button key={id} type="button" aria-pressed={preset === id} onClick={() => setParts(next)} className={cn("flex h-[68px] flex-col items-center justify-center gap-1.5 rounded-2xl border text-[12.5px] transition", preset === id ? "border-[rgb(var(--dvr-accent-rgb,140_90_255)/0.7)] bg-[rgb(var(--dvr-accent-rgb,140_90_255)/0.14)] font-semibold text-fg" : "border-white/[0.08] bg-white/[0.03] text-fg-2 hover:border-white/[0.18] hover:text-fg")}>
            <Icon className={cn("size-5", preset === id ? "text-[var(--dvr-accent-text)]" : "text-fg-3")} />
            {t(`dvr.share.presets.${id}`)}
          </button>
        ))}
      </div>
      <div className="grid gap-2 sm:grid-cols-2">
        {parts4.map(({ id, hint, none }) => {
          const Icon = PART_ICONS[id]
          const empty = view !== null && !usable(id)
          return (
            <div key={id} className={cn("flex items-start gap-3 rounded-2xl border p-3.5 transition", parts[id] && !empty ? "border-[rgb(var(--dvr-accent-rgb,140_90_255)/0.45)] bg-[rgb(var(--dvr-accent-rgb,140_90_255)/0.07)]" : "border-white/[0.07] bg-white/[0.025]")}>
              <span className={cn("grid size-10 shrink-0 place-items-center rounded-xl ring-1", parts[id] && !empty ? "bg-[var(--dvr-accent)]/20 text-[var(--dvr-accent-text)] ring-[rgb(var(--dvr-accent-rgb,140_90_255)/0.4)]" : "bg-white/[0.05] text-fg-3 ring-white/10")}>
                <Icon className="size-5" />
              </span>
              <span className="min-w-0 flex-1">
                <span className="flex items-center gap-2">
                  <span className="truncate text-[13.5px] font-semibold text-fg">{t(`dvr.share.parts.${id}`)}</span>
                  {!empty && view && <span className="text-[11.5px] tabular-nums text-fg-4">{counts[id]}</span>}
                </span>
                <span className="mt-0.5 block text-[11.5px] leading-snug text-fg-3">{empty && none ? none : hint}</span>
              </span>
              <Switchy on={parts[id] && !empty} disabled={empty} onChange={(on) => setParts((x) => ({ ...x, [id]: on }))} label={t(`dvr.share.parts.${id}`)} />
            </div>
          )
        })}
      </div>
      {parts.mods && (installed.length > 0 || cars.length > 0) && (
        <div>
          <SectionTitle
            icon={Puzzle}
            aside={
              <span className="flex gap-1">
                <button type="button" onClick={() => setLeftOut([])} className="rounded-md px-2 py-0.5 text-[11.5px] text-fg-3 hover:bg-white/[0.06] hover:text-fg">{t("dvr.share.all")}</button>
                <button type="button" onClick={() => setLeftOut([...installed.map((m) => m.id), ...cars.map((c) => `car:${c.car}`)])} className="rounded-md px-2 py-0.5 text-[11.5px] text-fg-3 hover:bg-white/[0.06] hover:text-fg">{t("dvr.share.none")}</button>
              </span>
            }
          >
            {t("dvr.share.pickMods")}
          </SectionTitle>
          <ul className="divide-y divide-white/[0.05] overflow-hidden rounded-2xl bg-black/20">
            {installed.map((m) => {
              const mod = catalogFor(catalog, m)
              const on = !leftOut.includes(m.id)
              return (
                <li key={m.id} className="flex items-center gap-3 px-3.5 py-2.5">
                  <Tick on={on} label={mod?.name ?? m.id} onChange={(next) => setLeftOut((x) => (next ? x.filter((id) => id !== m.id) : [...x, m.id]))} />
                  <ModPicture mod={mod} />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[13.5px] font-semibold text-fg" dir="auto">{mod?.name ?? m.id}</span>
                    <span className="block truncate text-[11.5px] text-fg-4" dir="ltr">{m.source || m.id}</span>
                  </span>
                  {m.off && <Badge>{t("dvr.share.off")}</Badge>}
                  {m.version && <Badge tone="accent"><bdi dir="ltr">{m.version}</bdi></Badge>}
                </li>
              )
            })}
            {cars.map((c) => {
              const id = `car:${c.car}`
              const on = !leftOut.includes(id)
              return (
                <li key={id} className="flex items-center gap-3 px-3.5 py-2.5">
                  <Tick on={on} label={c.name || c.car} onChange={(next) => setLeftOut((x) => (next ? x.filter((k) => k !== id) : [...x, id]))} />
                  <span className="grid size-10 shrink-0 place-items-center rounded-xl bg-white/[0.05] text-fg-3"><Car className="size-4" /></span>
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[13.5px] font-semibold text-fg"><bdi dir="auto">{c.name || c.car}</bdi></span>
                    <span className="block truncate text-[11.5px] text-fg-4">{t("dvr.modsHub.cars.replaces", { car: c.car })}{c.link && ` · ${linkHost(c.link)}`}</span>
                  </span>
                </li>
              )
            })}
          </ul>
          {cars.length > 0 && <p className="mt-2 text-[11.5px] text-fg-4">{t("dvr.modsHub.cars.host.inCode")}</p>}
        </div>
      )}
      <div className="rounded-2xl border border-white/[0.08] bg-black/25 p-4">
        <div className="mb-3 flex flex-wrap items-center gap-1.5">
          <Badge tone="accent"><SlidersHorizontal className="size-3" />{t("dvr.share.settingsCount", { count: nothing ? 0 : (view?.settings ?? 0) })}</Badge>
          <Badge tone="accent"><Puzzle className="size-3" />{t("dvr.share.modsCount", { count: nothing ? 0 : (view?.mods ?? 0) })}</Badge>
          {!nothing && (view?.cars_shared ?? 0) > 0 && <Badge tone="accent"><Car className="size-3" /><span className="tabular-nums">{view?.cars_shared}</span></Badge>}
          <Badge tone={view?.look && !nothing ? "accent" : "plain"}><Palette className="size-3" />{view?.look && !nothing ? t("dvr.share.lookYes") : t("dvr.share.lookNo")}</Badge>
        </div>
        {nothing ? (
          <p className="text-[12.5px] text-fg-3">{t("dvr.share.empty")}</p>
        ) : (
          <textarea readOnly value={code} aria-label={t("dvr.share.copy")} onFocus={(e) => e.currentTarget.select()} className="h-[72px] w-full resize-none rounded-xl border border-white/10 bg-black/30 px-3 py-2 font-mono text-[11px] leading-relaxed text-fg-2 outline-none focus-visible:border-[var(--dvr-accent)]" dir="ltr" />
        )}
        <div className="mt-3 flex flex-wrap items-center gap-2">
          <button type="button" disabled={!code} onClick={() => void copy()} className="dvr-primary flex h-10 items-center gap-2 rounded-xl px-5 text-[13.5px] font-semibold disabled:opacity-50">
            <Copy className="size-4" />
            {t("dvr.share.copy")}
          </button>
          <button type="button" disabled={!code || !inTauri} onClick={() => void save()} className="flex h-10 items-center gap-2 rounded-xl border border-white/12 bg-white/[0.05] px-4 text-[13.5px] font-semibold text-fg transition hover:bg-white/[0.1] disabled:opacity-50">
            <Save className="size-4" />
            {t("dvr.share.save")}
          </button>
        </div>
      </div>
      <p className="flex items-start gap-2 text-[11.5px] leading-relaxed text-fg-4">
        <ShieldCheck className="mt-px size-3.5 shrink-0" />
        {t("dvr.share.private")}
      </p>
    </div>
  )
}

function modStateOf(m: ShareImportView["mods"][number], mod: CatalogMod | undefined, catalogReady: boolean, catalogFailed: boolean, windows: boolean, modsHere: boolean): ModState {
  if (m.installed !== null) return !m.version || m.installed === m.version ? "same" : "other"
  if (!modsHere) return "port"
  if (!catalogReady) return catalogFailed ? "unknown" : "loading"
  if (!mod) return "unknown"
  if (mod.install?.gone) return "gone"
  if (mod.install?.blocked) return "blocked"
  if (mod.install && !mod.install.host) return "page"
  if (!windows) return "windows"
  return "missing"
}

function FriendPanel({ p, onOpenMods, onSetups }: { p: Project; onOpenMods(): void; onSetups(): void }) {
  const t = useT()
  const cardText = useCardText()
  const { name, value } = useLineText()
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const { list: catalog, failed: catalogFailed } = useCatalogList()
  const [text, setText] = useState("")
  const [reading, setReading] = useState(false)
  const [view, setView] = useState<ShareImportView | null>(null)
  const [refused, setRefused] = useState<ShareRefused | null>(null)
  const [picked, setPicked] = useState<string[]>([])
  const [modPicked, setModPicked] = useState<string[]>([])
  const [phase, setPhase] = useState<"pick" | "applying" | "done">("pick")
  const [now, setNow] = useState<{ name: string; n: number; total: number; pct: number | null } | null>(null)
  const [results, setResults] = useState<Record<string, Outcome>>({})
  const [applied, setApplied] = useState(0)
  const [busy, setBusy] = useState(false)
  const box = useRef<HTMLTextAreaElement>(null)
  const Arrow = document.documentElement.dir === "rtl" ? ArrowLeft : ArrowRight

  const mods = useMemo(
    () =>
      (view?.mods ?? []).map((m) => {
        const mod = catalogFor(catalog, m)
        const state = modStateOf(m, mod, !!catalog, catalogFailed, windows, view?.mods_here ?? false)
        const able = (state === "missing" || state === "other") && canInstall(mod, windows, view?.mods_here ?? false)
        return { note: m, mod, state, able }
      }),
    [view, catalog, catalogFailed, windows],
  )

  useEffect(() => {
    const code = text.trim()
    if (!code) {
      setView(null)
      setRefused(null)
      return
    }
    let live = true
    setReading(true)
    const id = setTimeout(() => {
      void act<Answer<ShareImportView>>({ type: "share_preview", repo: p.repo, code })
        .then((answer) => {
          if (!live) return
          setReading(false)
          if (isRefusal(answer)) {
            setView(null)
            setRefused(answer.refused)
            return
          }
          if (!answer) return
          setRefused(null)
          setView(answer)
          setPicked(answer.lines.map((l) => l.id))
          setPhase("pick")
          setResults({})
        })
        .catch((error) => {
          if (!live) return
          setReading(false)
          toast.error(String(error))
        })
    }, 250)
    return () => {
      live = false
      clearTimeout(id)
    }
  }, [text, p.repo])

  const modsKey = mods.map((m) => `${m.note.id}:${m.state}`).join("|")
  useEffect(() => {
    setModPicked(mods.filter((m) => m.able && m.state === "missing").map((m) => m.note.id))
  }, [modsKey])

  const paste = async () => {
    try {
      const got = await navigator.clipboard.readText()
      if (got) {
        setText(got.slice(0, 70000))
        return
      }
    } catch {
    }
    box.current?.focus()
  }
  const open = async () => {
    const path = await pickFile(t("dvr.share.openTitle"), [{ name: t("dvr.share.fileKind"), extensions: ["dvrsettings", "txt"] }])
    if (!path) return
    const answer = await run<Answer<{ code: string }>>({ type: "share_read", path })
    if (isRefusal(answer)) {
      setView(null)
      setRefused(answer.refused)
      return
    }
    if (answer) setText(answer.code)
  }

  const lines = view?.lines ?? []
  const total = picked.length + modPicked.length
  const toggle = (list: string[], id: string, on: boolean) => (on ? [...new Set([...list, id])] : list.filter((x) => x !== id))

  const apply = async () => {
    if (!view) return
    setBusy(true)
    setPhase("applying")
    const chosenMods = mods.filter((m) => m.able && m.mod && modPicked.includes(m.note.id))
    const answer = await run<Answer<ShareImportView & { setup?: string }>>({ type: "share_apply", repo: p.repo, code: text.trim(), picked, mods: chosenMods.map((m) => m.note.id) })
    if (!answer || isRefusal(answer)) {
      setBusy(false)
      setPhase("pick")
      if (isRefusal(answer)) setRefused(answer.refused)
      return
    }
    setApplied(answer.applied)
    void refreshPortSettings(p.repo)
    void refreshSetups(p.repo)
    const done: Record<string, Outcome> = {}
    for (const [i, m] of chosenMods.entries()) {
      const mod = m.mod!
      setNow({ name: mod.name, n: i + 1, total: chosenMods.length, pct: null })
      const outcome = await installMod(p.repo, mod, (pct) => setNow({ name: mod.name, n: i + 1, total: chosenMods.length, pct }))
      done[m.note.id] = outcome
      setResults({ ...done })
      if (outcome === "done" && answer.setup) await act({ type: "share_setup_added", repo: p.repo, id: answer.setup, added: mod.install?.id ?? libraryId(mod.repo) }).catch(() => {})
    }
    setNow(null)
    const fresh = await act<Answer<ShareImportView>>({ type: "share_preview", repo: p.repo, code: text.trim() }).catch(() => null)
    if (fresh && !isRefusal(fresh)) setView(fresh)
    setBusy(false)
    setPhase("done")
  }

  const undo = async () => {
    setBusy(true)
    await run({ type: "share_undo", repo: p.repo }, t("dvr.share.undone"))
    void refreshPortSettings(p.repo)
    const fresh = await act<Answer<ShareImportView>>({ type: "share_preview", repo: p.repo, code: text.trim() }).catch(() => null)
    if (fresh && !isRefusal(fresh)) {
      setView(fresh)
      setPicked(fresh.lines.map((l) => l.id))
    }
    setPhase("pick")
    setBusy(false)
  }

  const grouped = GROUPS.map((g) => ({ group: g, lines: lines.filter((l) => l.group === g) })).filter((g) => g.lines.length > 0)
  const madeOn = view ? view.made.port || (isFamily(view.made.family) ? FAMILY_NAMES[view.made.family] : "") : ""
  const hereOn = view ? view.here.port || (isFamily(view.here.family) ? FAMILY_NAMES[view.here.family] : "") : ""
  const card = view ? cardText(view.made.vendor, view.made.vram) : ""

  return (
    <div className="space-y-5 pb-5">
      {phase !== "done" && (
        <div>
          <p className="mb-3 text-[12.5px] leading-relaxed text-fg-3">{t("dvr.share.friendLead")}</p>
          <textarea
            ref={box}
            value={text}
            onChange={(e) => setText(e.target.value.slice(0, 70000))}
            placeholder={t("dvr.share.placeholder")}
            aria-label={t("dvr.share.placeholder")}
            spellCheck={false}
            className="h-[76px] w-full resize-none rounded-2xl border border-white/10 bg-black/30 px-3.5 py-2.5 font-mono text-[11.5px] leading-relaxed text-fg outline-none placeholder:font-sans placeholder:text-fg-4 focus-visible:border-[var(--dvr-accent)]"
            dir="ltr"
          />
          <div className="mt-2 flex flex-wrap items-center gap-2">
            <button type="button" onClick={() => void paste()} className="flex h-9 items-center gap-2 rounded-xl border border-white/12 bg-white/[0.05] px-3.5 text-[13px] font-semibold text-fg transition hover:bg-white/[0.1]">
              <ClipboardPaste className="size-4" />
              {t("dvr.share.paste")}
            </button>
            <button type="button" disabled={!inTauri} onClick={() => void open()} className="flex h-9 items-center gap-2 rounded-xl border border-white/12 bg-white/[0.05] px-3.5 text-[13px] font-semibold text-fg transition hover:bg-white/[0.1] disabled:opacity-50">
              <FolderOpen className="size-4" />
              {t("dvr.share.open")}
            </button>
            {reading && (
              <span className="flex items-center gap-2 text-[12px] text-fg-3">
                <Loader2 className="size-3.5 animate-spin" />
                {t("dvr.share.reading")}
              </span>
            )}
          </div>
          {refused && <p role="alert" className="mt-3 rounded-xl bg-[#ff6b7a]/10 px-3.5 py-2.5 text-[12.5px] text-[#ffb3bb]">{t(`dvr.share.refused.${refused}`)}</p>}
        </div>
      )}

      {view && (
        <>
          <div className="flex flex-wrap items-center gap-2 rounded-2xl border border-white/[0.08] bg-white/[0.03] px-4 py-3">
            <Share2 className="size-4 text-[var(--dvr-accent-text)]" />
            <span className="min-w-0 flex-1 truncate text-[13.5px] font-semibold text-fg"><bdi>{madeOn ? t("dvr.share.made", { port: madeOn }) : t("dvr.share.title")}</bdi></span>
            {card && <Badge><bdi>{card}</bdi></Badge>}
            {view.made.app && <Badge><bdi dir="ltr">DVR {view.made.app}</bdi></Badge>}
          </div>
          {(view.other_family || view.other_card) && (
            <div className="space-y-1.5 rounded-2xl border border-[#f2b33d]/30 bg-[#f2b33d]/[0.07] px-4 py-3 text-[12.5px] leading-relaxed text-[#f6cf7f]">
              {view.other_family && <p className="flex gap-2"><TriangleAlert className="mt-0.5 size-4 shrink-0" />{t("dvr.share.otherFamily", { family: madeOn, here: hereOn })}</p>}
              {view.other_card && <p className="flex gap-2"><TriangleAlert className="mt-0.5 size-4 shrink-0" />{t("dvr.share.otherCard", { card })}</p>}
            </div>
          )}

          {phase === "applying" && (
            <div className="rounded-2xl border border-[var(--dvr-accent-line,rgb(255_255_255/0.1))] bg-black/25 p-4">
              <p className="flex items-center gap-2 text-[13px] font-semibold text-fg">
                <Loader2 className="size-4 animate-spin" />
                {now ? t("dvr.share.installing", { name: now.name, n: now.n, total: now.total }) : t("dvr.share.reading")}
              </p>
              {now && (
                <div className="mt-3 h-1.5 overflow-hidden rounded-full bg-white/[0.08]">
                  <motion.div className="h-full rounded-full bg-[var(--dvr-accent)]" animate={{ width: `${now.pct ?? 8}%` }} transition={{ duration: 0.4 }} />
                </div>
              )}
            </div>
          )}

          {phase === "done" && (
            <div className="space-y-3 rounded-2xl bg-[var(--dvr-accent)]/12 px-4 py-3.5">
              <p className="flex items-start gap-2 text-[13px] font-semibold text-fg"><Check className="mt-0.5 size-4 shrink-0 text-[#8fe9c5]" />{t("dvr.share.applied")}</p>
              {applied > 0 && <p className="text-[12px] text-fg-2">{t("dvr.share.settingsCount", { count: applied })}</p>}
              <div className="flex flex-wrap gap-2">
                <button type="button" onClick={onSetups} className="flex h-9 items-center gap-2 rounded-xl bg-white/[0.08] px-3.5 text-[12.5px] font-semibold text-fg hover:bg-white/[0.14]"><History className="size-4" />{t("dvr.share.tabs.setups")}</button>
                {view.undo && <button type="button" disabled={busy} onClick={() => void undo()} className="flex h-9 items-center gap-2 rounded-xl px-3 text-[12.5px] text-fg-2 hover:bg-white/[0.07] hover:text-fg disabled:opacity-50"><Undo2 className="size-4" />{t("dvr.share.undo")}</button>}
                {Object.values(results).includes("waiting") && <button type="button" onClick={onOpenMods} className="flex h-9 items-center gap-2 rounded-xl px-3 text-[12.5px] text-fg-2 hover:bg-white/[0.07] hover:text-fg"><Puzzle className="size-4" />{t("dvr.share.openMods")}</button>}
              </div>
            </div>
          )}

          {mods.length > 0 && (
            <div>
              <SectionTitle
                icon={Puzzle}
                aside={
                  phase === "pick" && (
                    <span className="flex gap-1">
                      <button type="button" onClick={() => setModPicked(mods.filter((m) => m.able).map((m) => m.note.id))} className="rounded-md px-2 py-0.5 text-[11.5px] text-fg-3 hover:bg-white/[0.06] hover:text-fg">{t("dvr.share.all")}</button>
                      <button type="button" onClick={() => setModPicked([])} className="rounded-md px-2 py-0.5 text-[11.5px] text-fg-3 hover:bg-white/[0.06] hover:text-fg">{t("dvr.share.none")}</button>
                    </span>
                  )
                }
              >
                {t("dvr.share.modsTitle")}
              </SectionTitle>
              <ul className="divide-y divide-white/[0.05] overflow-hidden rounded-2xl bg-black/20">
                {mods.map(({ note, mod, state, able }) => {
                  const outcome = results[note.id]
                  const tone = state === "same" ? "good" : state === "missing" || state === "other" ? "plain" : state === "loading" ? "plain" : "warn"
                  return (
                    <li key={note.id} className="flex items-center gap-3 px-3.5 py-2.5">
                      <Tick on={able && modPicked.includes(note.id)} disabled={!able || phase !== "pick"} label={mod?.name ?? note.id} onChange={(on) => setModPicked((x) => toggle(x, note.id, on))} />
                      <ModPicture mod={mod} />
                      <span className="min-w-0 flex-1">
                        <span className="block truncate text-[13.5px] font-semibold text-fg" dir="auto">{mod?.name ?? note.id}</span>
                        <span className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[11.5px] text-fg-3">
                          {note.version && <bdi dir="ltr" className="text-fg-2">{note.version}</bdi>}
                          <span>{state === "other" ? t("dvr.share.modState.differs", { have: note.installed ?? "" }) : t(`dvr.share.modState.${state}`)}</span>
                        </span>
                      </span>
                      {outcome === "done" && <Badge tone="good"><Check className="size-3" />{t("dvr.share.modDone")}</Badge>}
                      {outcome === "failed" && <Badge tone="bad">{t("dvr.share.modFailed")}</Badge>}
                      {outcome === "waiting" && <Badge tone="warn">{t("dvr.share.modWaiting")}</Badge>}
                      {!outcome && state === "same" && <Badge tone={tone}><Check className="size-3" /></Badge>}
                    </li>
                  )
                })}
              </ul>
            </div>
          )}

          {grouped.map(({ group, lines: list }) => {
            const all = list.every((l) => picked.includes(l.id))
            return (
              <div key={group}>
                <SectionTitle icon={group === "look" ? Palette : group === "game" ? Gamepad2 : group === "own" ? SlidersHorizontal : Monitor} aside={phase === "pick" && <Tick on={all} label={group} onChange={(on) => setPicked((x) => (on ? [...new Set([...x, ...list.map((l) => l.id)])] : x.filter((id) => !list.some((l) => l.id === id))))} />}>
                  {group === "own" ? t("dvr.share.groups.own", { launcher: view.here.launcher || view.made.launcher }) : t(`dvr.share.groups.${group}`)}
                </SectionTitle>
                <ul className="divide-y divide-white/[0.05] overflow-hidden rounded-2xl bg-black/20">
                  {list.map((line) => (
                    <li key={line.id} className="flex items-center gap-3 px-3.5 py-2.5 text-[13px]">
                      <Tick on={picked.includes(line.id)} disabled={phase !== "pick"} label={name(line)} onChange={(on) => setPicked((x) => toggle(x, line.id, on))} />
                      <span className="min-w-0 flex-1 truncate text-fg-2">{name(line)}</span>
                      <span className="shrink-0 text-fg-4" dir="ltr">{value(line, line.from)}</span>
                      <Arrow className="size-3.5 shrink-0 text-fg-4" />
                      <span className="shrink-0 rounded-md bg-[var(--dvr-accent)]/20 px-2 py-0.5 font-semibold text-fg" dir="ltr">{value(line, line.to)}</span>
                    </li>
                  ))}
                </ul>
              </div>
            )
          })}

          <HostCars repo={p.repo} cars={view.cars} />

          {lines.length === 0 && mods.length === 0 && (view.cars?.length ?? 0) === 0 && <p className="text-[13px] text-fg-2">{t("dvr.share.nothing")}</p>}
          {view.same > 0 && <p className="text-[12px] text-fg-3">{t("dvr.share.same", { count: view.same })}</p>}
          {view.skipped.length > 0 && (
            <details className="rounded-xl bg-white/[0.03] px-3.5 py-2.5 text-[12px] text-fg-3">
              <summary className="cursor-pointer select-none">{t("dvr.share.skipped", { count: view.skipped.length })}</summary>
              <ul className="mt-2 space-y-1">
                {view.skipped.map((s, i) => (
                  <li key={`${s.key}-${i}`} className="flex gap-2">
                    <bdi dir="ltr" className="min-w-0 flex-1 truncate font-mono text-[11px] text-fg-2">{s.key}</bdi>
                    <span className="shrink-0">{t(`dvr.share.why.${s.why}`)}</span>
                  </li>
                ))}
              </ul>
            </details>
          )}

          {phase === "pick" && (
            <div className="space-y-3 border-t border-white/[0.06] pt-4">
              {view.running ? (
                <p className="flex items-center gap-2 text-[12.5px] text-[#f6cf7f]"><TriangleAlert className="size-4" />{t("dvr.share.running")}</p>
              ) : (
                <p className="flex items-center gap-2 text-[11.5px] text-fg-4"><ShieldCheck className="size-3.5" />{t("dvr.share.savedFirst")}</p>
              )}
              <div className="flex flex-wrap items-center justify-between gap-2">
                {view.undo ? (
                  <button type="button" disabled={busy} onClick={() => void undo()} className="flex h-10 items-center gap-2 rounded-xl px-3 text-[13px] text-fg-2 transition hover:bg-white/[0.07] hover:text-fg disabled:opacity-50">
                    <Undo2 className="size-4" />
                    {t("dvr.share.undo")}
                  </button>
                ) : (
                  <span />
                )}
                <button type="button" disabled={busy || total === 0 || view.running} onClick={() => void apply()} className="dvr-primary flex h-10 items-center gap-2 rounded-xl px-5 text-[13.5px] font-semibold disabled:opacity-50">
                  {busy ? <Loader2 className="size-4 animate-spin" /> : <Check className="size-4" />}
                  {t("dvr.share.apply", { count: total })}
                </button>
              </div>
            </div>
          )}
        </>
      )}
    </div>
  )
}

function SetupsPanel({ p, onOpenMods }: { p: Project; onOpenMods(): void }) {
  const t = useT()
  const setups = useSetupList(p.repo)
  const setupName = useSetupName()
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const { list: catalog } = useCatalogList()
  const [busy, setBusy] = useState<string | null>(null)
  const [sure, setSure] = useState<string | null>(null)
  const [renaming, setRenaming] = useState<string | null>(null)
  const [restored, setRestored] = useState<Restored | null>(null)
  const [backs, setBacks] = useState<Record<string, Outcome>>({})

  const saveNow = async () => {
    setBusy("save")
    const list = await run<Setup[]>({ type: "share_setup_save", repo: p.repo }, t("dvr.share.setups.savedNow"))
    if (Array.isArray(list)) useSetups.setState({ repo: p.repo, list })
    setBusy(null)
  }
  const rename = async (id: string, name: string) => {
    setBusy(`name-${id}`)
    const list = await run<Setup[]>({ type: "share_setup_name", repo: p.repo, id, name })
    if (Array.isArray(list)) useSetups.setState({ repo: p.repo, list })
    setBusy(null)
    setRenaming(null)
  }
  const remove = async (id: string) => {
    setSure(null)
    const list = await run<Setup[]>({ type: "share_setup_delete", repo: p.repo, id })
    if (Array.isArray(list)) useSetups.setState({ repo: p.repo, list })
  }
  const restore = async (id: string) => {
    setBusy(id)
    setBacks({})
    const answer = await run<Answer<Restored>>({ type: "share_restore", repo: p.repo, id })
    setBusy(null)
    if (isRefusal(answer)) {
      toast.error(t("dvr.share.setups.gone"))
      return
    }
    if (!answer) return
    setRestored(answer)
    toast.success(t("dvr.share.setups.restored"))
    void refreshSetups(p.repo)
    void refreshPortSettings(p.repo)
  }
  const back = async (offer: Restored["offers"][number]) => {
    setBacks((x) => ({ ...x, [offer.id]: "waiting" }))
    if (offer.previous) {
      const answer = await run<{ done?: boolean; failed?: string }>({ type: "share_mod_back", repo: p.repo, id: offer.id })
      setBacks((x) => ({ ...x, [offer.id]: answer?.done ? "done" : "failed" }))
      return
    }
    const mod = catalogFor(catalog, offer)
    if (!mod || !canInstall(mod, windows, true)) {
      setBacks((x) => ({ ...x, [offer.id]: "failed" }))
      return
    }
    const outcome = await installMod(p.repo, mod, () => {})
    setBacks((x) => ({ ...x, [offer.id]: outcome }))
  }
  const names = (ids: string[]) => ids.map((id) => catalogFor(catalog, { id, source: "" })?.name ?? id).join(", ")

  return (
    <div className="space-y-5 pb-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <p className="min-w-0 flex-1 text-[12.5px] leading-relaxed text-fg-3">{t("dvr.share.setups.lead")}</p>
        <button type="button" disabled={busy !== null} onClick={() => void saveNow()} className="dvr-primary flex h-10 shrink-0 items-center gap-2 rounded-xl px-4 text-[13px] font-semibold disabled:opacity-50">
          {busy === "save" ? <Loader2 className="size-4 animate-spin" /> : <Save className="size-4" />}
          {t("dvr.share.setups.saveNow")}
        </button>
      </div>

      {restored && (
        <div className="space-y-2.5 rounded-2xl bg-[var(--dvr-accent)]/12 px-4 py-3.5 text-[12.5px] text-fg-2">
          <p className="flex items-center gap-2 text-[13px] font-semibold text-fg"><Check className="size-4 text-[#8fe9c5]" />{t("dvr.share.setups.restored")}</p>
          {restored.removed.length > 0 && <p>{t("dvr.share.setups.removed", { count: restored.removed.length })}</p>}
          {restored.failed.length > 0 && <p className="text-[#ffb3bb]">{t("dvr.share.setups.failed", { names: names(restored.failed.map((f) => f.id)) })}</p>}
          {restored.offers.length > 0 && (
            <div>
              <p className="mb-2">{t("dvr.share.setups.offers")}</p>
              <ul className="divide-y divide-white/[0.05] overflow-hidden rounded-xl bg-black/20">
                {restored.offers.map((offer) => {
                  const mod = catalogFor(catalog, offer)
                  const state = backs[offer.id]
                  return (
                    <li key={offer.id} className="flex items-center gap-3 px-3 py-2">
                      <ModPicture mod={mod} className="size-9" />
                      <span className="min-w-0 flex-1 truncate text-[13px] font-semibold text-fg" dir="auto">{mod?.name ?? offer.id}</span>
                      {offer.version && <Badge tone="accent"><bdi dir="ltr">{offer.version}</bdi></Badge>}
                      {state === "done" ? (
                        <Badge tone="good"><Check className="size-3" />{t("dvr.share.modDone")}</Badge>
                      ) : state === "failed" ? (
                        <Badge tone="bad">{t("dvr.share.modFailed")}</Badge>
                      ) : state === "waiting" && !offer.previous ? (
                        <button type="button" onClick={onOpenMods} className="text-[12px] text-[var(--dvr-accent-text)] underline-offset-2 hover:underline">{t("dvr.share.openMods")}</button>
                      ) : (
                        <button type="button" disabled={state === "waiting"} onClick={() => void back(offer)} className="flex h-8 items-center gap-1.5 rounded-lg border border-white/12 px-3 text-[12px] font-semibold text-fg hover:bg-white/[0.08] disabled:opacity-50">
                          {state === "waiting" ? <Loader2 className="size-3.5 animate-spin" /> : <RotateCcw className="size-3.5" />}
                          {offer.previous ? t("dvr.share.setups.rollBack", { version: offer.version }) : t("dvr.share.setups.reinstall")}
                        </button>
                      )}
                    </li>
                  )
                })}
              </ul>
            </div>
          )}
        </div>
      )}

      {setups.length === 0 ? (
        <p className="rounded-2xl border border-dashed border-white/10 px-4 py-6 text-center text-[13px] text-fg-3">{t("dvr.share.setups.none")}</p>
      ) : (
        <ul className="space-y-2">
          {setups.map((s) => {
            const label = setupName(s)
            const Icon = s.kind === "mine" ? Save : History
            return (
              <li key={s.id} className="flex flex-wrap items-center gap-3 rounded-2xl border border-white/[0.07] bg-white/[0.03] px-4 py-3">
                <span className="grid size-10 shrink-0 place-items-center rounded-xl bg-white/[0.06] text-[var(--dvr-accent-text)] ring-1 ring-white/10"><Icon className="size-5" /></span>
                <span className="min-w-0 flex-1">
                  {renaming === s.id ? (
                    <NameForm initial={s.name} busy={busy === `name-${s.id}`} onSave={(name) => void rename(s.id, name)} onCancel={() => setRenaming(null)} />
                  ) : (
                    <span className="flex min-w-0 items-center gap-1.5 text-[13.5px] font-semibold text-fg">
                      <bdi className="truncate">{label.title}</bdi>
                      <button type="button" aria-label={t("dvr.sets.rename")} title={t("dvr.sets.rename")} onClick={() => setRenaming(s.id)} className="grid size-6 shrink-0 place-items-center rounded-md text-fg-4 transition hover:bg-white/[0.07] hover:text-fg"><Pencil className="size-3.5" /></button>
                      {s.on && <Badge tone="good"><Check className="size-3" />{t("dvr.sets.now")}</Badge>}
                    </span>
                  )}
                  <span className="mt-1 flex flex-wrap items-center gap-1.5 text-[11.5px] text-fg-3">
                    <span>{label.when}</span>
                    <Badge><SlidersHorizontal className="size-3" />{t("dvr.share.settingsCount", { count: s.settings })}</Badge>
                    <Badge><Puzzle className="size-3" />{t("dvr.share.modsCount", { count: s.mods })}</Badge>
                    {s.look && <Badge><Palette className="size-3" />{t("dvr.share.lookYes")}</Badge>}
                  </span>
                </span>
                <span className="flex items-center gap-1.5">
                  <button type="button" disabled={busy !== null} onClick={() => void restore(s.id)} className="flex h-9 items-center gap-2 rounded-xl bg-white/[0.08] px-3.5 text-[12.5px] font-semibold text-fg transition hover:bg-white/[0.14] disabled:opacity-50">
                    {busy === s.id ? <Loader2 className="size-4 animate-spin" /> : <RotateCcw className="size-4" />}
                    {t("dvr.share.setups.restore")}
                  </button>
                  {sure === s.id ? (
                    <button type="button" onClick={() => void remove(s.id)} className="flex h-9 items-center gap-2 rounded-xl bg-[#ff6b7a]/15 px-3 text-[12.5px] font-semibold text-[#ffb3bb] hover:bg-[#ff6b7a]/25">
                      <Trash2 className="size-4" />
                      {t("dvr.share.setups.deleteSure")}
                    </button>
                  ) : (
                    <button type="button" aria-label={t("dvr.share.setups.delete")} title={t("dvr.share.setups.delete")} onClick={() => setSure(s.id)} className="grid size-9 place-items-center rounded-xl text-fg-3 transition hover:bg-white/[0.07] hover:text-fg">
                      <Trash2 className="size-4" />
                    </button>
                  )}
                </span>
              </li>
            )
          })}
        </ul>
      )}
    </div>
  )
}
