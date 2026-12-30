import { sizeText, transferParts } from "@/components/shell/job-progress"
import { useCallback, useEffect, useMemo, useState } from "react"
import { create } from "zustand"
import { AnimatePresence, motion } from "motion/react"
import { Ban, BookOpen, Car, Check, ChevronDown, CircleAlert, CirclePause, Clock, Download, ExternalLink, FileCode, FileQuestionMark, Files, FolderInput, FolderOpen, Gamepad2, Keyboard, Languages, LayoutGrid, LayoutList, LibraryBig, Loader2, Map as MapIcon, Music, PackageCheck, Palette, Pencil, Play, Puzzle, RefreshCw, Search, ShieldCheck, Sparkles, Star, Store, Trash2, Undo2, Upload, Users, Wrench, X } from "lucide-react"
import { ModsView } from "@/features/library/mods-view"
import { ReshadeTuning } from "@/features/library/reshade-tuning"
import { useShallow } from "zustand/react/shallow"
import { Switch } from "@/components/ui/switch"
import { useLocale, useT } from "@/i18n"
import { act, inTauri, openLink, pickFile, pickFiles, pickFolder } from "@/lib/api"
import { allProjects, run, useStore } from "@/lib/store"
import type { AutoTuneView, DvrCarsView, DvrSwappedCar, DvrDest, DvrFamily, DvrJob, DvrLibMod, DvrLibStep, DvrLibView, DvrManaged, DvrMenuKey, DvrModState, DvrModUpdate, DvrModsView, DvrOwnCar, DvrOwnMod, DvrOwnRefused, DvrOwnReview, DvrOwnUnknown, DvrOwnView, DvrPreview, DvrProgress, DvrUpdate, GraphicsFit, ReshadeLook } from "@/lib/types"
import { BeautyButton } from "./best-settings"
import { GitHubMark, isGitHub } from "./brands"
import { cn } from "@/lib/utils"
import { usePlayed } from "./parts"
import { isIdenticon } from "./art"
import { ModTile } from "./emblem"
import { ActButton, ActProgress } from "./play-button"
import { matchesTerms, modBlurb, modHaystack, type ModTexts, searchTerms, urlKey, useModTexts } from "@/i18n/mod-texts"
import type { CatalogMod } from "./catalog-types"
import { ModPage } from "./mod-page"
import { cleanName, drawsInMenu, latinFits, linkHost, MAX_NAME, nameFits, webLink } from "./car-names"
import { TranslationCard } from "./translation-card"
import { ModSettings } from "./mod-settings"

type Tab = "installed" | "arabic" | "menus" | "graphics" | "story" | "cars" | "tools" | "online" | "manager" | "library"
type DescKey = "enmaArabic" | "tetn5" | "muarrab" | "kerosene" | "menyoo" | "worldsmith" | "achievements" | "larpTrainer" | "hdrLarp" | "controllerIcons" | "protagonistSwap" | "modmee" | "viceEmotes" | "openInteriors" | "vise" | "mfgUnlocker" | "sixm" | "coop4" | "viceLink" | "keroseneMulti" | "viceGarage" | "persistentCars" | "vehicleCare" | "vehicleUnlock" | "realGarages" | "viStance" | "drivingOverhaul" | "villainFps" | "gta6Wheel" | "wheelBridge" | "safeExit" | "leonidaMap" | "czft" | "vehiclePack"

interface Mod {
  id: DescKey
  tab: Exclude<Tab, "manager" | "installed">
  repo?: string
  url: string
  by: string
  licence: string | null
  stars: number | null
  features?: number
  status?: "works" | "alpha" | "beta" | "onePc"
  recipe?: string
  generic?: boolean
  closed?: boolean
  vm6?: { owner: string; slug: string }
}

const gh = (repo: string) => `https://github.com/${repo}`

const MODS: Mod[] = [
  { id: "enmaArabic", tab: "arabic", repo: "git.gtahub.st/enma/gta6-arabic", url: "https://git.gtahub.st/enma/gta6-arabic", by: "enma", licence: null, stars: null, features: 3 },
  { id: "tetn5", tab: "arabic", repo: "Tetn5/GTA6-Arabic", url: gh("Tetn5/GTA6-Arabic"), by: "Tetn5", licence: null, stars: 3, features: 3, recipe: "tetn5Arabic" },
  { id: "muarrab", tab: "arabic", url: "https://muarrab.com/patches/grand-theft-auto-vi/", by: "Muarrab", licence: null, stars: null, features: 2 },
  { id: "kerosene", tab: "menus", repo: "ACDevkit/Kerosene", url: gh("ACDevkit/Kerosene"), by: "ACDevkit", licence: "MIT", stars: 387, features: 4 },
  { id: "worldsmith", tab: "menus", repo: "git.gtahub.st/WorldSmith/WorldSmithTrainerVI", url: "https://git.gtahub.st/WorldSmith/WorldSmithTrainerVI", by: "WorldSmith", licence: "GPL-3.0", stars: 9, features: 3 },
  { id: "menyoo", tab: "menus", repo: "joeplenty/menyoo-dx12", url: gh("joeplenty/menyoo-dx12"), by: "joeplenty", licence: "MIT", stars: 309, features: 3 },
  { id: "larpTrainer", tab: "menus", repo: "Yoshi-233/larp-trainer", url: gh("Yoshi-233/larp-trainer"), by: "Yoshi-233", licence: "GPL-3.0", stars: 7, features: 3 },
  { id: "mfgUnlocker", tab: "graphics", repo: "dashdogy/MFG-Unlocker", url: gh("dashdogy/MFG-Unlocker"), by: "dashdogy", licence: "MIT", stars: 3452, features: 3 },
  { id: "hdrLarp", tab: "graphics", repo: "sov87/hdr-larp", url: gh("sov87/hdr-larp"), by: "sov87", licence: "GPL-3.0", stars: 21, features: 3 },
  { id: "controllerIcons", tab: "graphics", repo: "thyaguster/gta-vi-controller-icons-mod", url: gh("thyaguster/gta-vi-controller-icons-mod"), by: "thyaguster", licence: "MIT", stars: 10, features: 3 },
  { id: "viceEmotes", tab: "story", repo: "skicarver522/VI-Emotes", url: gh("skicarver522/VI-Emotes"), by: "skicarver522", licence: "MIT", stars: null, features: 3 },
  { id: "achievements", tab: "story", repo: "Sumo1433/SumoNoir-Achievements", url: gh("Sumo1433/SumoNoir-Achievements"), by: "Sumo1433", licence: null, stars: 13, features: 3 },
  { id: "protagonistSwap", tab: "story", repo: "Sweet-Victory/protagonist-swap-mod", url: gh("Sweet-Victory/protagonist-swap-mod"), by: "Sweet-Victory", licence: "GPL-3.0", stars: 104, features: 3 },
  { id: "modmee", tab: "story", repo: "Modmee/modmee-character-editor", url: gh("Modmee/modmee-character-editor"), by: "Modmee", licence: "GPL-3.0", stars: 47, features: 3 },
  { id: "openInteriors", tab: "story", repo: "AvixWinner/open-all-interiors", url: gh("AvixWinner/open-all-interiors"), by: "AvixWinner", licence: "GPL-3.0", stars: 16, features: 2, generic: true },
  { id: "leonidaMap", tab: "story", repo: "dimouch-design/Leonida-Map-Tracker", url: gh("dimouch-design/Leonida-Map-Tracker"), by: "dimouch-design", licence: "MIT", stars: 25 },
  { id: "czft", tab: "cars", repo: "Lqpv/Czft", url: gh("Lqpv/Czft"), by: "Lqpv", licence: "Custom", stars: 1 },
  { id: "vehiclePack", tab: "cars", url: "https://vicemods6.com/mods/opensource/ultimate-vehicle-pack", by: "OpenSource", licence: "Custom", stars: null, status: "alpha", vm6: { owner: "vicemods", slug: "ultimate-vehicle-pack" } },
  { id: "viceGarage", tab: "cars", url: "https://github.com/0x000NULL/vicehook/tree/main/examples/garage", by: "0x000NULL", licence: "MIT", stars: null },
  { id: "persistentCars", tab: "cars", repo: "affifuddin-hazam/persistent-cars", url: gh("affifuddin-hazam/persistent-cars"), by: "affifuddin-hazam", licence: "GPL-3.0", stars: 6 },
  { id: "vehicleCare", tab: "cars", repo: "StuartVoid/vehicle-care", url: gh("StuartVoid/vehicle-care"), by: "StuartVoid", licence: "GPL-3.0", stars: 1, closed: true },
  { id: "vehicleUnlock", tab: "cars", repo: "Picerus/all-vehicle-unlock-register", url: gh("Picerus/all-vehicle-unlock-register"), by: "Picerus", licence: "MIT", stars: 2, closed: true },
  { id: "realGarages", tab: "cars", repo: "korpsicle/real-garages-vi", url: gh("korpsicle/real-garages-vi"), by: "korpsicle", licence: "MIT", stars: 3 },
  { id: "viStance", tab: "cars", repo: "embrayage/VI-Stance", url: gh("embrayage/VI-Stance"), by: "embrayage", licence: "MIT", stars: 7, status: "alpha" },
  { id: "drivingOverhaul", tab: "cars", repo: "atef1995/gta6-driving-overhaul", url: gh("atef1995/gta6-driving-overhaul"), by: "atef1995", licence: "GPL-3.0", stars: 1 },
  { id: "villainFps", tab: "cars", repo: "Villain-GH/Villain-FPV", url: gh("Villain-GH/Villain-FPV"), by: "Villain-GH", licence: "GPL-3.0", stars: 5 },
  { id: "gta6Wheel", tab: "cars", repo: "kipavy/gta6-wheel", url: gh("kipavy/gta6-wheel"), by: "kipavy", licence: "GPL-3.0", stars: 7 },
  { id: "wheelBridge", tab: "cars", repo: "maruyamajin/wheel-bridge", url: gh("maruyamajin/wheel-bridge"), by: "maruyamajin", licence: "GPL-3.0", stars: 6, status: "beta" },
  { id: "vise", tab: "tools", repo: "letilav0/VISE", url: gh("letilav0/VISE"), by: "letilav0", licence: "MIT", stars: 164, features: 3 },
  { id: "safeExit", tab: "tools", repo: "hamzahadu/SafeExit", url: gh("hamzahadu/SafeExit"), by: "hamzahadu", licence: "MIT", stars: 9 },
  { id: "sixm", tab: "online", repo: "git.gtahub.st/FasterMP/FasterMP", url: "https://git.gtahub.st/FasterMP/FasterMP", by: "FasterMP", licence: "GPL-3.0", stars: null, status: "works" },
  { id: "keroseneMulti", tab: "online", repo: "Satanas1275/Kerosene-multiplayer", url: gh("Satanas1275/Kerosene-multiplayer"), by: "Satanas1275", licence: "CC BY-NC-SA 4.0", stars: null, status: "alpha" },
  { id: "viceLink", tab: "online", repo: "git.gtahub.st/NextMP/ViceLink", url: "https://git.gtahub.st/NextMP/ViceLink", by: "NextMP", licence: "GPL-3.0", stars: null, status: "beta" },
  { id: "coop4", tab: "online", repo: "vyksav/4PlayersCoop", url: gh("vyksav/4PlayersCoop"), by: "vyksav", licence: "GPL-3.0", stars: 129, status: "onePc" },
]

const PICKS: Tab[] = ["arabic", "menus", "graphics", "story", "cars", "tools", "online"]
const PLACES = ["picks", "installed", "library", "manager"] as const
const PLACE_ICONS = { picks: Sparkles, installed: PackageCheck, library: LibraryBig, manager: Store } as const
const PICK_ICONS: Partial<Record<Tab, typeof Car>> = { arabic: Languages, menus: LayoutList, graphics: Palette, story: BookOpen, cars: Car, tools: Wrench, online: Users }
const CAT_ICONS: Record<string, typeof Car> = { all: LayoutGrid, menus: LayoutList, tools: Wrench, scripts: FileCode, fun: Gamepad2, graphics: Palette, audio: Music, vehicles: Car, maps: MapIcon, online: Users }
let lastPick: Tab = "menus"


export function libraryId(repo: string) {
  const id = ("lib-" + urlKey(repo).replace(/[^a-z0-9]+/g, "-")).slice(0, 120)
  return id.replace(/-+$/, "")
}

const NEED_NAMES: Record<string, string> = { vise: "VISE", vicehook: "ViceHook", viper: "VIper", reshade: "ReShade", kerosene: "Kerosene", scripthookvi: "ScriptHook VI", phoneKit: "phone-kit" }
const VM6_DOWNLOAD = "https://vicemods6.com/download"
const NO_FILES = ["norelease", "noasset", "nothing", "family", "archive", "nohost", "gone"]
const BLOCKED = ["patch_exe", "build", "platform", "app"] as const
const PLAIN_ERRORS = ["norelease", "family", "nothing", "unsafe", "signature", "archive", "limited", "nvidia", "game", "switch", "rollback", "windows"] as const

const useLib = create<{ view: DvrLibView | null; repo: string | null }>(() => ({ view: null, repo: null }))
let libTimer: ReturnType<typeof setTimeout> | undefined
const askedUpdates = new Map<string, number>()
const UPDATE_EVERY = 30 * 60 * 1000

function updatesDue(repo: string | null): repo is string {
  if (!repo) return false
  const at = askedUpdates.get(repo)
  if (at !== undefined && Date.now() - at < UPDATE_EVERY) return false
  askedUpdates.set(repo, Date.now())
  return true
}

async function refreshLib(repo: string | null) {
  try {
    const view = await act<DvrLibView>({ type: "dvr_library", repo })
    useLib.setState({ view, repo })
    clearTimeout(libTimer)
    if (view.mods.some((m) => m.job?.state === "running")) libTimer = setTimeout(() => void refreshLib(repo), 800)
  } catch {
    useLib.setState({ view: null, repo })
  }
}

function useLibrary() {
  const p = usePlayed()
  const repo = p?.installed ? p.repo : null
  const view = useLib((s) => (s.repo === repo ? s.view : null))
  useEffect(() => {
    void refreshLib(repo)
    if (updatesDue(repo)) void act({ type: "dvr_mod_updates", repo, force: true }).then(() => refreshLib(repo)).catch(() => {})
  }, [repo])
  return { view, repo, refresh: () => refreshLib(repo) }
}

function needName(t: ReturnType<typeof useT>, id: string) {
  return MODS.some((m) => m.id === id) ? t(`dvr.modsHub.names.${id as DescKey}`) : (NEED_NAMES[id] ?? id)
}

export function modName(t: ReturnType<typeof useT>, id: string, key: string) {
  if (id === "dvrArabic") return t("dvr.translation.title")
  const name = needName(t, id)
  return name === id && id.startsWith("lib-") ? (key.split("/").at(-1) ?? id) : name
}

export function updateMod(u: DvrModUpdate) {
  if (u.id === "dvrArabic") return void act({ type: "dvr_translation_install", repo: u.repo }).catch(() => {})
  if (u.id.startsWith("lib-")) return void run({ type: "dvr_lib_run", repo: u.repo, source: `https://${u.key}`, step: "install" })
  void run({ type: "dvr_mod_run", id: u.id, repo: u.repo })
}

function ProgressLine({ p }: { p: DvrProgress | null | undefined }) {
  const t = useT()
  const pct = p && p.total > 0 ? Math.min(100, (p.done / p.total) * 100) : null
  const downloading = p?.phase === "download"
  const phase = !p ? t("dvr.modsHub.working") : p.phase === "download" ? [p.total > 0 ? t("dvr.modsHub.lib.phase.download", { done: sizeText(p.done), total: sizeText(p.total) }) : t("dvr.modsHub.lib.phase.downloadSome", { done: sizeText(p.done) }), ...transferParts(p.done, p.total > 0 ? p.total : null, p.speed, p.left).slice(1)].join(" · ") : p.phase === "dep" ? t("dvr.modsHub.lib.phase.dep", { name: needName(t, p.dep ?? "") }) : t(`dvr.modsHub.lib.phase.${p.phase}`)
  return (
    <div className="space-y-1.5" role="status">
      <div className="h-1.5 overflow-hidden rounded-full bg-white/[0.08]">
        <div className={cn("h-full rounded-full bg-[var(--dvr-accent)] transition-[width] duration-300 ease-out", pct === null && "w-1/3 animate-pulse")} style={pct === null ? undefined : { width: `${pct}%` }} />
      </div>
      {downloading && p?.file && <p className="truncate text-[12px] font-medium text-fg-2" dir="ltr" title={p.file}>{p.file}</p>}
      <p className="flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[12px] tabular-nums text-fg-3"><Loader2 className="size-3.5 shrink-0 animate-spin" />{p?.dep && p.phase !== "dep" && <span>{t("dvr.modsHub.lib.phase.dep", { name: needName(t, p.dep) })}</span>}<span>{phase}</span>{!downloading && pct !== null && <span className="text-fg-4">{Math.round(pct)}%</span>}</p>
    </div>
  )
}

function ModProgress({ p }: { p: DvrProgress | null | undefined }) {
  const t = useT()
  const downloading = p?.phase === "download"
  const text = !p ? t("dvr.modsHub.working") : p.phase === "download" ? (p.total > 0 ? t("dvr.modsHub.lib.phase.download", { done: sizeText(p.done), total: sizeText(p.total) }) : t("dvr.modsHub.lib.phase.downloadSome", { done: sizeText(p.done) })) : p.phase === "dep" ? t("dvr.modsHub.lib.phase.dep", { name: needName(t, p.dep ?? "") }) : t(`dvr.modsHub.lib.phase.${p.phase}`)
  const detail = p ? [p.dep && p.phase !== "dep" ? needName(t, p.dep) : null, ...(downloading ? transferParts(p.done, p.total > 0 ? p.total : null, p.speed, p.left).slice(1) : [])].filter(Boolean).join(" · ") : null
  return <ActProgress className="w-full" text={text} detail={detail} share={p && p.total > 0 ? p.done / p.total : null} />
}

const SIDE = "grid size-10 shrink-0 place-items-center rounded-xl text-fg-3 transition-colors hover:bg-white/[0.07] hover:text-fg"

function RemoveButton({ sure, onClick }: { sure: boolean; onClick(): void }) {
  const t = useT()
  if (sure) return <ActButton strong tone="danger" className="shrink-0" icon={Trash2} text={t("dvr.modsHub.lib.removeSure")} onClick={onClick} />
  return <button type="button" onClick={onClick} title={t("dvr.modsHub.remove")} aria-label={t("dvr.modsHub.remove")} className={cn(SIDE, "hover:text-[#ff9aa4]")}><Trash2 className="size-4" /></button>
}

function PreviewPanel({ preview, busy, onConfirm, onCancel }: { preview: DvrPreview; busy?: boolean; onConfirm: () => void; onCancel: () => void }) {
  const t = useT()
  return (
    <div className="space-y-2 rounded-xl border border-[var(--dvr-accent-line)] bg-black/25 p-3 text-[12px] text-fg-2">
      <p className="font-semibold text-fg">{t("dvr.modsHub.lib.preview.title", { tag: preview.tag })}</p>
      {preview.kind === "files" ? (
        <ul className="space-y-0.5">
          {preview.files.map(([dest, rel], i) => (
            <li key={`${i}:${rel}`} className="flex min-w-0 gap-1.5"><span className="shrink-0 text-fg-4">{t(`dvr.modsHub.lib.dest.${dest as DvrDest}`)}</span><bdi className="truncate" dir="ltr">{rel}</bdi></li>
          ))}
          {preview.more > 0 && <li className="text-fg-4">{t("dvr.modsHub.lib.preview.more", { count: preview.more })}</li>}
        </ul>
      ) : (
        <p>{t(preview.kind === "installer" ? "dvr.modsHub.lib.preview.installer" : "dvr.modsHub.lib.preview.tool", { name: preview.run ?? "" })}</p>
      )}
      {preview.deps.length > 0 && <p className="text-[#f6cf7f]">{t("dvr.modsHub.lib.preview.deps", { names: preview.deps.map((d) => needName(t, d)).join(", ") })}</p>}
      {preview.left_out > 0 && <p className="text-fg-4">{t("dvr.modsHub.lib.preview.leftOut", { count: preview.left_out })}</p>}
      {preview.size != null && preview.size > 0 && <p className="text-fg-4">{t("dvr.modsHub.lib.preview.size", { size: sizeText(preview.size) })}</p>}
      <div className="flex gap-2 pt-1">
        <ActButton strong disabled={busy} icon={Download} text={t(preview.kind === "installer" ? "dvr.modsHub.lib.run" : "dvr.modsHub.lib.confirm")} onClick={onConfirm} />
        <button type="button" onClick={onCancel} className="h-10 px-3 text-[13px] text-fg-3 hover:text-fg">{t("dvr.modsHub.lib.cancel")}</button>
      </div>
    </div>
  )
}

function UpdateNotes({ update }: { update: DvrUpdate }) {
  const t = useT()
  if (!update.notes) return null
  return (
    <details className="rounded-lg bg-black/20 px-2.5 py-1.5 text-[12px] text-fg-3">
      <summary className="cursor-pointer select-none text-fg-2">{t("dvr.modsHub.lib.notes", { tag: update.latest })}</summary>
      <p className="mt-1.5 max-h-48 overflow-auto whitespace-pre-wrap" dir="auto">{update.notes}</p>
    </details>
  )
}

function OnOff({ on, onChange }: { on: boolean; onChange: (on: boolean) => void }) {
  const t = useT()
  const text = on ? t("dvr.modsHub.lib.on") : t("dvr.modsHub.lib.off")
  return <span className="grid h-10 place-items-center px-1" title={text}><Switch checked={on} onCheckedChange={onChange} aria-label={text} /></span>
}

function ModControls({ state, go, sure, setSure }: { state: { installed: DvrModState["installed"]; update?: DvrUpdate | null; previous?: string | null; switchable?: boolean }; go: (step: DvrLibStep) => void; sure: boolean; setSure: (sure: boolean) => void }) {
  const t = useT()
  const installed = state.installed
  if (!installed) return null
  const found = installed.tag === "found"
  const program = installed.kind === "tool" || installed.kind === "installer"
  return (
    <div className="flex flex-wrap items-center gap-2">
      {found ? null : state.update ? (
        <ActButton strong icon={RefreshCw} text={t("dvr.modsHub.lib.update", { tag: state.update.latest })} onClick={() => go("install")} />
      ) : program ? (
        <ActButton icon={Play} text={t("dvr.modsHub.lib.open")} onClick={() => go("open")} />
      ) : null}
      {state.switchable && <OnOff on={!installed.off} onChange={(on) => go(on ? "on" : "off")} />}
      {state.previous && (
        <button type="button" onClick={() => go("rollback")} title={t("dvr.modsHub.lib.rollback", { tag: state.previous })} aria-label={t("dvr.modsHub.lib.rollback", { tag: state.previous })} className={SIDE}><Undo2 className="size-4" /></button>
      )}
      <RemoveButton sure={sure} onClick={() => (sure ? go("remove") : setSure(true))} />
    </div>
  )
}

function blockedText(t: ReturnType<typeof useT>, why: string) {
  return (BLOCKED as readonly string[]).includes(why) ? t(`dvr.modsHub.lib.blocked.${why as (typeof BLOCKED)[number]}`) : t("dvr.modsHub.lib.blocked.app")
}

function Vm6Button({ m, primary }: { m: CatalogMod; primary: boolean }) {
  const t = useT()
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const [said, setSaid] = useState<string | null>(null)
  const vm6 = m.vm6
  if (!vm6) return null
  const go = () => {
    setSaid(null)
    void act<"sent" | "installing" | "missing">({ type: "vice_mods_install_mod", owner: vm6.owner, slug: vm6.slug })
      .then((answer) => {
        if (answer === "missing") {
          openLink(VM6_DOWNLOAD)
          openLink(vm6.page)
        }
        setSaid(answer === "sent" ? t("dvr.modsHub.lib.vm6Sent") : answer === "installing" ? t("dvr.modsHub.lib.vm6Installing") : t("dvr.modsHub.lib.vm6Missing"))
      })
      .catch((error) => setSaid(String(error)))
  }
  return (
    <div className="space-y-1.5">
      <ActButton strong={primary} wrap disabled={!windows} className={cn("w-full", primary && "h-12")} icon={Download} text={primary ? t("dvr.modsHub.lib.viaVm6") : t("dvr.modsHub.lib.viaVm6Alt")} onClick={go} />
      {primary && <p className="text-[11.5px] leading-relaxed text-fg-4">{t("dvr.modsHub.lib.viaVm6Hint")}</p>}
      {!windows && <p className="text-[11.5px] text-fg-4">{t("dvr.modsHub.reason.windows")}</p>}
      {said && (
        <p role="status" className="text-[11.5px] text-fg-3" dir="auto">
          {said}
        </p>
      )}
    </div>
  )
}

function LibraryAction({ m, state, repo, refresh }: { m: CatalogMod; state: DvrLibMod | undefined; repo: string | null; refresh: () => Promise<void> }) {
  const t = useT()
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const [sure, setSure] = useState(false)
  const hint = m.install
  const go = (step: DvrLibStep) => {
    if (!repo) return
    setSure(false)
    void run({ type: "dvr_lib_run", repo, source: m.repo, step, direct: m.direct ?? null, needs: m.needs ?? null, deps: m.deps ?? [] }).then(() => refresh())
  }
  const job: DvrJob | null = state?.job ?? null
  const installed = state?.installed ?? null
  const found = installed?.tag === "found"
  const vm6 = !!m.vm6
  const direct = !hint || (hint.host && !hint.gone && !hint.blocked)
  const failed = job?.state === "failed" ? job.error : null
  const code = failed?.split(":")[0] ?? ""
  if (vm6 && !direct && !installed)
    return (
      <div className="mt-3 space-y-2">
        {hint?.gone && <p className="text-[11.5px] text-fg-4">{t("dvr.modsHub.lib.gone")}</p>}
        {hint?.blocked && <p className="text-[11.5px] text-fg-4">{blockedText(t, hint.blocked)}</p>}
        <Vm6Button m={m} primary />
      </div>
    )
  if (hint?.gone) return <p className="mt-3 rounded-lg bg-[#ff6b7a]/10 px-3 py-2 text-[12px] text-[#ffb3bb]">{t("dvr.modsHub.lib.gone")}</p>
  if (hint?.blocked) return <p className="mt-3 rounded-lg bg-white/[0.05] px-3 py-2 text-[12px] text-fg-3">{blockedText(t, hint.blocked)}</p>
  if (hint && !hint.host) return <p className="mt-3 rounded-lg bg-white/[0.05] px-3 py-2 text-[12px] text-fg-3">{t("dvr.modsHub.lib.nohost")}</p>
  if (job?.state === "running") return <div className="mt-3"><ModProgress p={state?.progress} /></div>
  if (job?.state === "ready") return <div className="mt-3"><PreviewPanel preview={job.preview} onConfirm={() => go("confirm")} onCancel={() => go("cancel")} /></div>
  return (
    <div className="mt-3 space-y-2">
      {failed && <p className="text-[12px] text-[#ff9aa4]" dir="auto">{errorText(t, failed)}</p>}
      {code === "conflict" && repo && (
        <div className="space-y-1">
          <button type="button" onClick={() => go("replace")} className="flex h-8 w-full items-center justify-center gap-2 rounded-xl border border-[#f2b33d]/40 text-[12.5px] text-[#f6cf7f] hover:bg-[#f2b33d]/10">
            <RefreshCw className="size-3.5" />
            {t("dvr.modsHub.lib.replace")}
          </button>
          <p className="text-[11.5px] text-fg-4">{t("dvr.modsHub.lib.replaceHint")}</p>
        </div>
      )}
      {installed && (found ? (
        <p className="text-[12px] text-fg-3">{installed.by ? t("dvr.modsHub.managedBy", { tool: installed.by }) : t("dvr.modsHub.managedElsewhere")}</p>
      ) : (
        <p className={cn("flex items-center gap-1.5 text-[12px]", installed.off ? "text-[#f6cf7f]" : "text-[#7ee6bf]")}>{installed.off ? <CirclePause className="size-3.5" /> : <Check className="size-3.5" />}<bdi>{installed.off ? t("dvr.modsHub.lib.offNow", { tag: installed.tag }) : t("dvr.modsHub.lib.installed", { tag: installed.tag })}</bdi></p>
      ))}
      {state?.update && !found && <UpdateNotes update={state.update} />}
      {installed ? (
        <ModControls state={state ?? { installed }} go={go} sure={sure} setSure={setSure} />
      ) : (
        <ActButton className="w-full" disabled={!repo || !windows} icon={Download} text={job?.state === "failed" ? t("dvr.modsHub.lib.retry") : t("dvr.modsHub.lib.install")} onClick={() => go("install")} />
      )}
      {!installed && vm6 && <p className="text-[11.5px] text-[#8fe9c5]">{t("dvr.modsHub.lib.fromAuthor")}</p>}
      {!installed && !windows && <p className="text-[11.5px] text-fg-4">{t("dvr.modsHub.reason.windows")}</p>}
      {!installed && windows && !repo && <p className="text-[11.5px] text-fg-4">{t("dvr.modsHub.reason.noPort")}</p>}
      {!installed && vm6 && <Vm6Button m={m} primary={NO_FILES.includes(code)} />}
    </div>
  )
}

function keyLabel(t: ReturnType<typeof useT>, key: string) {
  if (key === "NEXT") return t("dvr.modsHub.menuKeys.pageDown")
  if (key === "PRIOR") return t("dvr.modsHub.menuKeys.pageUp")
  if (key === "SCROLL") return t("dvr.modsHub.menuKeys.scrollLock")
  if (key === "INSERT") return "Insert"
  if (key === "PAUSE") return "Pause"
  if (key === "NONE") return t("dvr.modsHub.menuKeys.noKey")
  return key
}

function MenuKeys() {
  const t = useT()
  const lib = useLibrary()
  const menus: DvrMenuKey[] = lib.view?.menus ?? []
  if (menus.length === 0) return null
  return (
    <section className="mb-4 flex flex-wrap items-center gap-x-5 gap-y-2.5 dvr-card px-5 py-3.5 text-[13px] text-fg-2">
      <h3 className="flex items-center gap-2 font-semibold text-fg"><Keyboard className="size-[17px] text-[var(--dvr-accent-text)]" />{t("dvr.modsHub.menuKeys.title")}</h3>
      {menus.map((menu) => {
        const reload = menu.role === "reload"
        const moved = menu.moved_from ? (reload ? t("dvr.modsHub.menuKeys.movedReload", { old: keyLabel(t, menu.moved_from) }) : t("dvr.modsHub.menuKeys.moved", { old: keyLabel(t, menu.moved_from) })) : undefined
        return (
          <span key={`${menu.name}-${menu.role ?? "open"}`} title={moved} className="flex items-center gap-2">
            <bdi>{menu.name}</bdi>
            {reload && <RefreshCw className="size-3.5 text-fg-4" aria-hidden />}
            <kbd dir="ltr" className={cn("inline-grid h-6 min-w-8 place-items-center rounded-md border-b-2 bg-white/[0.1] px-2 font-display text-[12px] font-bold text-fg", menu.clash ? "border-[#f2b33d]" : "border-white/25")}>{keyLabel(t, menu.key)}</kbd>
            {menu.clash && <span className="text-[12px] text-[#f6cf7f]">{t("dvr.modsHub.menuKeys.clash", { other: menu.clash })}</span>}
          </span>
        )
      })}
    </section>
  )
}

const CATS = ["all", "menus", "tools", "scripts", "fun", "graphics", "audio", "vehicles", "maps", "online"] as const
type Cat = (typeof CATS)[number]
const CAT_NAME = { all: "catAll", menus: "catMenus", tools: "catTools", scripts: "catScripts", fun: "catFun", graphics: "catGraphics", audio: "catAudio", vehicles: "catVehicles", maps: "catMaps", online: "catOnline" } as const
const ADULT_KEY = "dvr.mods.adult"

function repoKey(repo: string) {
  return repo.trim().replace(/^https?:\/\/(www\.)?github\.com\//i, "").replace(/\.git$/i, "").replace(/\/+$/, "").toLowerCase()
}

const useModImages = create<{ asked: boolean; banners: Record<string, string>; faces: Record<string, string> }>(() => ({ asked: false, banners: {}, faces: {} }))

function imageRepo(repo: string) {
  return /^https?:\/\/(www\.)?github\.com\//i.test(repo) ? repoKey(repo) : repo.trim().replace(/\/+$/, "")
}

async function loadModImages(repos: string[]) {
  if (useModImages.getState().asked || repos.length === 0 || !inTauri) return
  useModImages.setState({ asked: true })
  try {
    const { invoke } = await import("@tauri-apps/api/core")
    const list = await invoke<{ repo: string; banner: string | null; avatar: string | null }[]>("dvr_mod_images", { repos })
    const banners: Record<string, string> = {}
    const faces: Record<string, string> = {}
    for (const i of list) {
      if (i.banner) banners[i.repo.toLowerCase()] = i.banner
      if (i.avatar?.startsWith("data:image/")) faces[i.repo.toLowerCase()] = i.avatar
    }
    useModImages.setState({ banners, faces })
  } catch {
    useModImages.setState({ asked: false })
  }
}

function ModArt({ repo, name, thumb, hidden }: { repo: string; name: string; thumb?: string | null; hidden?: boolean }) {
  const key = imageRepo(repo).toLowerCase()
  const banner = useModImages((s) => s.banners[key] ?? null)
  const forged = useModImages((s) => s.faces[key] ?? null)
  const [broken, setBroken] = useState(false)
  const [faceIn, setFaceIn] = useState(false)
  const owner = /^https?:\/\/(www\.)?github\.com\/([\w.-]+)\//i.exec(repo)?.[2]
  const face = owner ? `https://avatars.githubusercontent.com/${owner}?s=160` : forged
  const [thumbBroken, setThumbBroken] = useState(false)
  return (
    <div className="relative h-[112px] shrink-0 overflow-hidden bg-[linear-gradient(160deg,rgb(var(--dvr-accent-2-rgb)/0.35),#120a19)]">
      {hidden ? (
        <div className="absolute inset-0 grid place-items-center"><Puzzle className="size-8 text-white/30" /></div>
      ) : thumb && !thumbBroken ? (
        <img src={thumb} alt="" draggable={false} decoding="async" loading="lazy" referrerPolicy="no-referrer" onError={() => setThumbBroken(true)} className="absolute inset-0 size-full object-cover" />
      ) : banner && !broken ? (
        <img src={banner} alt="" draggable={false} decoding="async" onError={() => setBroken(true)} className="absolute inset-0 size-full object-cover" />
      ) : face ? (
        <>
          <img src={face} alt="" aria-hidden draggable={false} onLoad={() => setFaceIn(true)} className={cn("absolute inset-0 size-full scale-150 object-cover blur-2xl saturate-150 transition-opacity duration-500", faceIn ? "opacity-50" : "opacity-0")} />
          <span role="img" aria-label={name} className="absolute start-4 top-1/2 -translate-y-1/2"><ModTile src={face} icon={<Puzzle strokeWidth={1.8} />} className="size-[72px]" /></span>
        </>
      ) : (
        <div className="absolute inset-0 grid place-items-center"><Puzzle className="size-8 text-white/30" /></div>
      )}
      <div className="absolute inset-x-0 bottom-0 h-10 bg-[linear-gradient(0deg,rgb(20_13_28/0.9),transparent)]" />
    </div>
  )
}

function dayOf(date: string | null | undefined, locale: string) {
  const at = date ? Date.parse(date) : NaN
  return Number.isNaN(at) ? null : new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", year: "numeric" }).format(at)
}

const useCatalog = create<{ list: CatalogMod[] | null; failed: boolean }>(() => ({ list: null, failed: false }))

async function loadCatalog() {
  if (useCatalog.getState().list) return
  if (!inTauri) {
    useCatalog.setState({ list: (await import("@/dev/mock")).mockCatalog })
    return
  }
  try {
    const { invoke } = await import("@tauri-apps/api/core")
    useCatalog.setState({ list: await invoke<CatalogMod[]>("dvr_mods_catalog"), failed: false })
  } catch {
    useCatalog.setState({ failed: true })
  }
}

function Blurb({ mod, texts }: { mod: CatalogMod; texts: ModTexts | null }) {
  const locale = useLocale()
  const { text, dir } = modBlurb(mod, texts, locale)
  return <p className="mt-2.5 line-clamp-3 flex-1 text-[12.5px] leading-relaxed text-fg-2" dir={dir}>{text}</p>
}

const TRUST_TONE: Record<string, string> = { A: "bg-[#35d49a]/15 text-[#8fe9c5]", B: "bg-[#5fb4ff]/15 text-[#a9d6ff]", C: "bg-[#f2b33d]/15 text-[#f6cf7f]", D: "bg-[#ff6b7a]/15 text-[#ffb3bb]" }

function Library({ installedOnly = false, skip = [], hasHub = false }: { installedOnly?: boolean; skip?: string[]; hasHub?: boolean }) {
  const t = useT()
  const locale = useLocale()
  const { list: all, failed } = useCatalog()
  const texts = useModTexts()
  const ports = useStore(useShallow((s) => (s.snap ? allProjects(s.snap).map((p) => repoKey(p.repo)) : [])))
  const lib = useLibrary()
  const [cat, setCat] = useState<Cat | "adult">("all")
  const [query, setQuery] = useState("")
  const [open, setOpen] = useState<string | null>(null)
  const [grown, setGrown] = useState(() => localStorage.getItem(ADULT_KEY) === "1")
  const confirmAge = () => {
    localStorage.setItem(ADULT_KEY, "1")
    setGrown(true)
  }
  useEffect(() => void loadCatalog(), [])
  const everything = useMemo(() => {
    const own = new Set(ports)
    return (all ?? [])
      .filter((m) => !own.has(repoKey(m.repo)))
      .sort((a, b) => (b.updated ?? "").localeCompare(a.updated ?? "") || a.trust.localeCompare(b.trust) || a.name.localeCompare(b.name))
  }, [all, ports])
  const stateOf = (m: CatalogMod) => lib.view?.mods.find((s) => s.id === (m.install?.id ?? libraryId(m.repo)))
  const installed = useMemo(
    () => (installedOnly ? everything.filter((m) => !!lib.view?.mods.find((s) => s.id === (m.install?.id ?? libraryId(m.repo)))?.installed && !skip.includes(repoKey(m.repo))) : []),
    [installedOnly, everything, lib.view, skip],
  )
  const list = useMemo(() => everything.filter((m) => !m.adult), [everything])
  const adults = useMemo(() => everything.filter((m) => m.adult), [everything])
  const inAdult = cat === "adult"
  const gated = inAdult && !grown
  const counts = useMemo(() => {
    const c: Record<string, number> = { all: list.length }
    for (const m of list) c[m.category] = (c[m.category] ?? 0) + 1
    return c
  }, [list])
  const pool = installedOnly ? installed : inAdult ? (grown ? adults : []) : list
  useEffect(() => {
    if (pool.length) void loadModImages(pool.map((m) => imageRepo(m.repo)))
  }, [pool])
  const haystacks = useMemo(() => new Map(pool.map((m) => [m.id, modHaystack(m, texts)])), [pool, texts])
  const shown = useMemo(() => {
    const terms = searchTerms(query)
    return pool.filter((m) => (installedOnly || cat === "all" || inAdult || m.category === cat) && matchesTerms(haystacks.get(m.id) ?? "", terms))
  }, [pool, cat, inAdult, query, haystacks, installedOnly])
  const opened = open ? everything.find((m) => m.id === open) : undefined
  const catName = (c: string) => ((CATS as readonly string[]).includes(c) ? t(`dvr.modsHub.library.${CAT_NAME[c as Cat]}`) : c)
  if (failed && !all) return <p className="py-10 text-center text-[13px] text-fg-3">{t("dvr.modsHub.library.failed")}</p>
  if (!all) return <p className="py-10 text-center text-[13px] text-fg-3">{t("dvr.modsHub.library.loading")}</p>
  if (opened)
    return (
      <ModPage
        mod={opened}
        grown={grown}
        blurb={<Blurb mod={opened} texts={texts} />}
        category={catName(opened.category)}
        action={<LibraryAction m={opened} state={stateOf(opened)} repo={lib.repo} refresh={lib.refresh} />}
        onBack={() => setOpen(null)}
      />
    )
  if (installedOnly)
    return (
      <>
        {!hasHub && shown.length === 0 && !query && <p className="py-10 text-center text-[13px] text-fg-3">{t("dvr.modsHub.installed.empty")}</p>}
        {pool.length > 6 && (
          <div className="mb-4 flex justify-end">
            <input type="search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("dvr.modsHub.library.search")} aria-label={t("dvr.modsHub.library.search")} className="h-8 w-[220px] rounded-lg border border-white/10 bg-[#140d1c] px-3 text-[12.5px] text-fg outline-none placeholder:text-fg-4 focus-visible:border-[var(--dvr-accent)]" />
          </div>
        )}
        <div className="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3">
          {shown.map((m) => (
            <div
              key={m.id}
              role="button"
              tabIndex={0}
              aria-label={t("dvr.modsHub.page.open", { name: m.name })}
              onClick={(e) => {
                if (!(e.target as HTMLElement).closest("button, a, input, summary")) setOpen(m.id)
              }}
              onKeyDown={(e) => {
                if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
                  e.preventDefault()
                  setOpen(m.id)
                }
              }}
              className="flex cursor-pointer flex-col overflow-hidden dvr-card transition hover:border-white/[0.18] focus-visible:border-[var(--dvr-accent)] focus-visible:outline-none"
            >
              <ModArt repo={m.repo} name={m.name} thumb={m.vm6?.thumb} hidden={!!m.adult && !grown} />
              <div className="flex flex-1 flex-col p-4 pt-3">
                <div className="truncate text-[15px] font-bold"><bdi>{m.name}</bdi></div>
                <div className="mt-0.5 truncate text-[11.5px] text-fg-4"><bdi>{m.vm6 && !/^https:\/\/(www\.)?(github\.com|gitlab\.com)\//.test(m.repo) ? m.vm6.author : m.repo.replace(/^https:\/\/(www\.)?github\.com\//, "")}</bdi></div>
                <LibraryAction m={m} state={stateOf(m)} repo={lib.repo} refresh={lib.refresh} />
              </div>
            </div>
          ))}
        </div>
      </>
    )
  return (
    <>
      <div className="mb-4 flex items-center gap-3">
        <span className="relative min-w-0 flex-1">
          <Search className="pointer-events-none absolute start-4 top-1/2 size-4 -translate-y-1/2 text-fg-4" />
          <input type="search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder={t("dvr.modsHub.library.search")} aria-label={t("dvr.modsHub.library.search")} className="h-11 w-full rounded-xl border border-white/10 bg-[#140d1c] ps-11 pe-4 text-[13.5px] text-fg outline-none placeholder:text-fg-4 focus-visible:border-[var(--dvr-accent)]" />
        </span>
        <span className="flex shrink-0 items-center gap-1.5 text-[12px] text-fg-4"><Clock className="size-3.5" />{t("dvr.modsHub.library.newest")}</span>
      </div>
      <div className="mb-4 flex flex-wrap items-center gap-1.5">
        {CATS.filter((c) => c === "all" || counts[c]).map((c) => {
          const Icon = CAT_ICONS[c] ?? Puzzle
          return (
          <button key={c} type="button" aria-pressed={cat === c} onClick={() => setCat(c)} className={cn("flex h-9 items-center gap-2 rounded-full px-4 text-[13px] transition-colors", cat === c ? "bg-[var(--dvr-accent)] font-semibold text-[var(--dvr-on-accent)]" : "bg-white/[0.05] text-fg-2 hover:bg-white/[0.1] hover:text-fg")}>
            <Icon className="size-4" />
            {t(`dvr.modsHub.library.${CAT_NAME[c]}`)}
            <span className="text-[11.5px] tabular-nums opacity-60">{counts[c] ?? 0}</span>
          </button>
          )
        })}
        {adults.length > 0 && (
          <>
            <span aria-hidden className="mx-1 h-5 w-px bg-white/10" />
            <button type="button" aria-pressed={inAdult} onClick={() => setCat("adult")} className={cn("flex h-9 items-center gap-2 rounded-full px-4 text-[13px] font-semibold transition-colors", inAdult ? "bg-[#c2305f] text-white" : "bg-[#ff5d8f]/12 text-[#ffb3c9] hover:bg-[#ff5d8f]/22")}>
              {t("dvr.modsHub.library.catAdult")}
              <span className="text-[11px] tabular-nums opacity-70">{adults.length}</span>
            </button>
          </>
        )}
      </div>
      <OwnPanel />
      {gated && (
        <div className="mx-auto my-8 max-w-[460px] rounded-2xl border border-[#ff5d8f]/25 bg-[#ff5d8f]/[0.06] p-6 text-center">
          <div className="text-[16px] font-semibold text-fg">{t("dvr.modsHub.library.adultTitle")}</div>
          <p className="mt-2 text-[13px] leading-relaxed text-fg-3">{t("dvr.modsHub.library.adultGate")}</p>
          <div className="mt-5 flex justify-center gap-2">
            <button type="button" onClick={confirmAge} className="h-9 rounded-xl bg-[#ff5d8f]/20 px-4 text-[13px] font-semibold text-[#ffd0de] transition hover:bg-[#ff5d8f]/30">{t("dvr.modsHub.library.adultConfirm")}</button>
            <button type="button" onClick={() => setCat("all")} className="h-9 rounded-xl border border-white/10 px-4 text-[13px] text-fg-3 transition hover:text-fg">{t("dvr.modsHub.library.adultBack")}</button>
          </div>
        </div>
      )}
      {!gated && shown.length === 0 && <p className="py-10 text-center text-[13px] text-fg-3">{t("dvr.modsHub.library.none")}</p>}
      <div className="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3">
        {shown.map((m) => (
          <div
            key={m.id}
            role="button"
            tabIndex={0}
            aria-label={t("dvr.modsHub.page.open", { name: m.name })}
            onClick={(e) => {
              if (!(e.target as HTMLElement).closest("button, a, input, summary")) setOpen(m.id)
            }}
            onKeyDown={(e) => {
              if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
                e.preventDefault()
                setOpen(m.id)
              }
            }}
            className="flex cursor-pointer flex-col overflow-hidden dvr-card transition hover:border-white/[0.18] focus-visible:border-[var(--dvr-accent)] focus-visible:outline-none"
          >
            <ModArt repo={m.repo} name={m.name} thumb={m.vm6?.thumb} hidden={!!m.adult && !grown} />
            <div className="flex flex-1 flex-col p-4 pt-3">
            <div className="flex items-start gap-3">
              <div className="min-w-0 flex-1">
                <div className="truncate text-[15px] font-bold"><bdi>{m.name}</bdi></div>
                <div className="mt-0.5 truncate text-[11.5px] text-fg-4"><bdi>{m.vm6 && !/^https:\/\/(www\.)?(github\.com|gitlab\.com)\//.test(m.repo) ? m.vm6.author : m.repo.replace(/^https:\/\/(www\.)?github\.com\//, "")}</bdi></div>
              </div>
              {m.checked && <span title={t("dvr.modsHub.library.checked")} className="grid size-6 shrink-0 place-items-center"><ShieldCheck className="size-4 text-[#7ee6bf]" aria-label={t("dvr.modsHub.library.checked")} /></span>}
              <span className={cn("shrink-0 rounded-md px-1.5 py-0.5 text-[11px] font-bold", TRUST_TONE[m.trust] ?? TRUST_TONE.D)} title={t("dvr.modsHub.library.trustHint")}>{t("dvr.modsHub.library.trust", { grade: m.trust })}</span>
              <button type="button" onClick={() => openLink(m.repo)} title={t("dvr.modsHub.lib.source")} aria-label={t("dvr.modsHub.lib.source")} className="grid size-6 shrink-0 place-items-center rounded-md text-fg-4 hover:bg-white/[0.07] hover:text-fg">
                {isGitHub(m.repo) ? <GitHubMark className="size-3.5" /> : <ExternalLink className="size-3.5" />}
              </button>
            </div>
            <Blurb mod={m} texts={texts} />
            <p className="mt-2.5 text-[11.5px] leading-relaxed text-fg-4">
              {[m.version, m.license, dayOf(m.updated, locale), m.vm6 && m.vm6.downloads > 0 ? `${t("dvr.modsHub.page.downloads")} ${new Intl.NumberFormat(locale, { notation: "compact" }).format(m.vm6.downloads)}` : null, m.vm6 ? t("dvr.modsHub.library.fromVm6") : null].filter(Boolean).map((x, i) => <span key={i}>{i > 0 && " · "}<bdi>{x}</bdi></span>)}
              {m.vm6?.rating != null && m.vm6.ratings > 0 && <span title={t("dvr.modsHub.page.rating")}> · <Star className="inline size-3 -translate-y-px fill-current text-[#f6cf7f]" /> {m.vm6.rating.toLocaleString(locale, { maximumFractionDigits: 1 })}</span>}
            </p>
            {(m.needs || m.adult || (m.deps ?? []).length > 0) && (
              <div className="mt-2 flex flex-wrap gap-1.5 text-[11.5px]">
                {m.adult && <span className="rounded-md bg-[#ff5d8f]/15 px-2 py-0.5 font-semibold text-[#ffb3c9]">18+</span>}
                {[...(m.needs ? [m.needs] : []), ...(m.deps ?? []).filter((d) => d.toLowerCase() !== (m.needs ?? "").toLowerCase()).map((d) => needName(t, d))].map((name) => <span key={name} className="rounded-md bg-white/[0.06] px-2 py-0.5 text-fg-2">{t("dvr.modsHub.library.needs", { name })}</span>)}
              </div>
            )}
            {m.works && m.works.length > 0 && (
              <p className="mt-2 text-[11.5px] text-[#8fe9c5]" dir="auto">{t("dvr.modsHub.library.worksOn", { ports: m.works.join(" · ") })}</p>
            )}
            <LibraryAction m={m} state={stateOf(m)} repo={lib.repo} refresh={lib.refresh} />
            </div>
          </div>
        ))}
      </div>
      <p className="mt-4 text-[11.5px] text-fg-4">{t("dvr.modsHub.library.source")}</p>
    </>
  )
}

interface Release { repo: string; tag: string; date: string | null; url: string; asset: string | null; size: number | null; digest: string | null }

const useReleases = create<{ list: Release[] | null }>(() => ({ list: null }))

const SAMPLE: Release[] = [
  { repo: "Tetn5/GTA6-Arabic", tag: "v0.5", date: "2026-12-10T14:52:45Z", url: "https://github.com/Tetn5/GTA6-Arabic/releases/tag/v0.5", asset: "GTA6-Arabic-v0.5.zip", size: 19902596, digest: "sha256:1491d104bc1290fea4c280624f9538e12f6c0a4cf8690980299c96216f86b401" },
  { repo: "ACDevkit/Kerosene", tag: "v0.11.0-alpha", date: "2026-12-09T10:00:00Z", url: "https://github.com/ACDevkit/Kerosene/releases", asset: "Kerosene-0.11.0-alpha-larp.zip", size: 5883760, digest: null },
  { repo: "git.gtahub.st/WorldSmith/WorldSmithTrainerVI", tag: "v2026.12.11", date: "2026-12-11T11:36:01Z", url: "https://git.gtahub.st/WorldSmith/WorldSmithTrainerVI/releases", asset: "worldsmith.dll", size: 14844416, digest: null },
]

async function loadReleases() {
  if (useReleases.getState().list) return
  const repos = MODS.flatMap((m) => (m.repo && !m.closed ? [m.repo] : []))
  try {
    if (!inTauri) {
      await new Promise((r) => setTimeout(r, 400))
      useReleases.setState({ list: SAMPLE })
      return
    }
    const { invoke } = await import("@tauri-apps/api/core")
    useReleases.setState({ list: await invoke<Release[]>("dvr_mod_releases", { repos }) })
  } catch {
    useReleases.setState({ list: [] })
  }
}

const useInstall = create<{ view: DvrModsView | null; repo: string | null }>(() => ({ view: null, repo: null }))
let timer: ReturnType<typeof setTimeout> | undefined

async function refreshInstall(repo: string | null, nvidia: boolean) {
  try {
    const view = await act<DvrModsView>({ type: "dvr_mods", repo, nvidia })
    useInstall.setState({ view, repo })
    clearTimeout(timer)
    if (view.mods.some((m) => m.job?.state === "running")) timer = setTimeout(() => void refreshInstall(repo, nvidia), 800)
  } catch {
    useInstall.setState({ view: null, repo })
  }
}

function useInstallView() {
  const p = usePlayed()
  const repo = p?.installed ? p.repo : null
  const nvidia = useStore((s) => s.snap?.system?.gpus.some((g) => g.vendor === "NVIDIA") ?? false)
  const view = useInstall((s) => (s.repo === repo ? s.view : null))
  useEffect(() => void refreshInstall(repo, nvidia), [repo, nvidia])
  return { view, repo, port: p, refresh: () => refreshInstall(repo, nvidia) }
}

const FAMILY_NAMES: Record<DvrFamily, string> = {
  larp: "LarpCity · CNF · AMD",
  vodka: "Vodka",
  mandy: "Mandy",
  victory: "VIctory · FoxHound",
  darner: "Darner",
}

const FACES = new Map<string, Promise<string | null>>()

function realFace(owner: string): Promise<string | null> {
  const known = FACES.get(owner)
  if (known) return known
  const url = `https://avatars.githubusercontent.com/${owner}?s=160`
  const asked = new Promise<string | null>((done) => {
    const img = new Image()
    img.crossOrigin = "anonymous"
    img.onload = () => done(isIdenticon(img) ? null : url)
    img.onerror = () => done(null)
    img.src = url
  })
  FACES.set(owner, asked)
  return asked
}

function Avatar({ owner }: { owner: string }) {
  const [face, setFace] = useState<string | null>(null)
  useEffect(() => {
    if (!/^[\w.-]+$/.test(owner)) return
    let live = true
    void realFace(owner).then((url) => live && setFace(url))
    return () => {
      live = false
    }
  }, [owner])
  return <ModTile src={face} icon={<Puzzle strokeWidth={1.8} />} />
}

export function errorText(t: ReturnType<typeof useT>, error: string) {
  const [code, first = "", second = ""] = error.split(":")
  switch (code) {
    case "conflict":
      return second ? t("dvr.modsHub.err.conflictOwned", { file: first, owner: needName(t, second) }) : t("dvr.modsHub.err.conflict", { file: first })
    case "needs":
      if (first === "reshade") return t("dvr.modsHub.err.needsReshade")
      return second ? t("dvr.modsHub.err.needsMin", { name: needName(t, first), version: second }) : t("dvr.modsHub.err.needs", { name: needName(t, first) })
    case "needed-by":
      return t("dvr.modsHub.err.neededBy", { name: needName(t, first) })
    case "found":
      return t("dvr.modsHub.err.found")
    case "online":
      return t("dvr.modsHub.err.online", { name: needName(t, first) })
    case "gone":
      return t("dvr.modsHub.lib.gone")
    case "blocked":
      return blockedText(t, first)
    case "nohost":
      return t("dvr.modsHub.lib.nohost")
    case "noasset":
      return t("dvr.modsHub.err.noasset", { tag: first })
    case "port-min":
      return t("dvr.modsHub.err.portMin", { version: first })
    case "installer":
      return t("dvr.modsHub.err.installer", { code: first })
  }
  if ((PLAIN_ERRORS as readonly string[]).includes(code) && !first) return t(`dvr.modsHub.err.${code as (typeof PLAIN_ERRORS)[number]}`)
  return error
}

const openWhenReady = new Set<string>()

type ArabicStep = "install" | "menus_arabic" | "menus_english" | "remove"

function ArabicPanel({ state, repo, refresh }: { state: DvrModState; repo: string | null; refresh: () => Promise<void> }) {
  const t = useT()
  const ar = useInstall((s) => (s.repo === repo ? s.view?.arabic : undefined))
  const [sure, setSure] = useState(false)
  useEffect(() => {
    const again = () => void refresh()
    window.addEventListener("focus", again)
    return () => window.removeEventListener("focus", again)
  }, [refresh])
  if (!ar || !repo) return null
  const busy = state.job?.state === "running"
  const step = (s: ArabicStep) => {
    setSure(false)
    void run({ type: "dvr_arabic", step: s, repo }).then(() => refresh())
  }
  const status = !ar.translated ? "notYet" : ar.broken ? "broken" : "ready"
  const menus = ar.menus ?? "ar"
  return (
    <div className="mt-3 space-y-2.5 rounded-xl bg-black/25 p-3 text-[12.5px] text-fg-2">
      <p className={cn("flex items-center gap-1.5 font-semibold", status === "ready" ? "text-[#7ee6bf]" : "text-[#f6cf7f]")}>
        {status === "ready" ? <Check className="size-4 shrink-0" /> : <CircleAlert className="size-4 shrink-0" />}
        {t(`dvr.modsHub.arabic.${status}`)}
      </p>
      {status === "ready" && <p className="rounded-lg bg-[#f2b33d]/12 px-2.5 py-2 text-[12.5px] font-semibold leading-relaxed text-[#f6cf7f]">{t("dvr.modsHub.arabic.languageNow")}</p>}
      {busy && state.note && <p className="truncate text-[12px] text-fg-3" dir="auto">{state.note}</p>}
      {!ar.translated ? (
        <>
          <button type="button" disabled={busy} onClick={() => step("install")} className="dvr-primary flex h-10 w-full items-center justify-center gap-2 rounded-xl text-[13.5px] font-semibold disabled:opacity-50">
            {busy ? <Loader2 className="size-4 animate-spin" /> : <Languages className="size-4" />}
            {t("dvr.modsHub.arabic.installNow")}
          </button>
          <p className="text-[12px] text-fg-3">{t("dvr.modsHub.arabic.installHint")}</p>
        </>
      ) : (
        <>
          <div className="flex items-center gap-2">
            <span className="text-fg-3">{t("dvr.modsHub.arabic.menusLabel")}</span>
            <div className="inline-flex rounded-lg bg-white/[0.06] p-0.5">
              {(["ar", "en"] as const).map((lang) => (
                <button
                  key={lang}
                  type="button"
                  disabled={busy || ar.broken || menus === lang}
                  onClick={() => step(lang === "ar" ? "menus_arabic" : "menus_english")}
                  className={cn("rounded-md px-2.5 py-1 text-[12px] transition-colors", menus === lang ? "bg-[var(--dvr-accent-soft)] font-semibold text-[var(--dvr-accent-text)]" : "text-fg-2 hover:text-fg disabled:opacity-50")}
                >
                  {t(`dvr.modsHub.arabic.menus_${lang}`)}
                </button>
              ))}
            </div>
            {busy && <Loader2 className="size-4 animate-spin text-fg-3" />}
          </div>
          {!ar.broken && (
            <ol className="list-decimal space-y-1.5 ps-5">
              <li>{t("dvr.modsHub.arabic.play1")}</li>
              <li>{t("dvr.modsHub.arabic.play2")}</li>
              <li>{t("dvr.modsHub.arabic.play3")}</li>
            </ol>
          )}
          <p className="text-[12px] text-fg-3">{t("dvr.modsHub.arabic.videos")}</p>
          <div className="flex flex-wrap gap-2">
            <button type="button" disabled={busy} onClick={() => void run({ type: "dvr_mod_open", id: "enmaArabic", repo })} className="flex h-9 items-center gap-2 rounded-lg border border-white/10 px-3 text-[12.5px] text-fg-2 hover:bg-white/[0.06] disabled:opacity-50">
              <Play className="size-3.5" />{t("dvr.modsHub.arabic.openWindow")}
            </button>
            <button type="button" disabled={busy} onClick={() => (sure ? step("remove") : setSure(true))} className={cn("flex h-9 items-center gap-2 rounded-lg border px-3 text-[12.5px] disabled:opacity-50", sure ? "border-[#ff9aa4]/50 text-[#ff9aa4]" : "border-white/10 text-fg-2 hover:text-[#ff9aa4]")}>
              <Trash2 className="size-3.5" />{sure ? t("dvr.modsHub.arabic.removeSure") : t("dvr.modsHub.arabic.remove")}
            </button>
          </div>
        </>
      )}
    </div>
  )
}

function InstallBar({ m, state, repo, refresh }: { m: Mod; state: DvrModState; repo: string | null; refresh: () => Promise<void> }) {
  const t = useT()
  const portName = usePlayed()?.name ?? ""
  const busy = state.job?.state === "running"
  const failed = state.job?.state === "failed" ? state.job.error : null
  const installed = state.installed
  const found = installed?.tag === "found"
  const outdated = !!installed && !found && !!state.update
  const arabic = m.id === "enmaArabic"
  const translated = useInstall((s) => (arabic && s.repo === repo ? !!s.view?.arabic?.translated : false))
  const [sure, setSure] = useState(false)
  const installer = state.kind === "installer"
  const go = (remove = false) => {
    if (!repo) return
    if (!remove && state.tool && !installer) openWhenReady.add(m.id)
    void run({ type: "dvr_mod_run", id: m.id, repo, remove }).then(() => refresh())
  }
  const goLib = (step: DvrLibStep) => {
    if (!repo) return
    setSure(false)
    void run({ type: "dvr_lib_run", repo, source: m.url, step }).then(() => refresh())
  }
  const ready = state.job?.state === "ready" ? state.job.preview : null
  useEffect(() => {
    if (!repo || !state.tool || !installed || found || busy || !openWhenReady.has(m.id)) return
    openWhenReady.delete(m.id)
    void run(arabic ? { type: "dvr_arabic", step: "install", repo } : { type: "dvr_mod_open", id: m.id, repo }).then(() => refresh())
  }, [repo, state.tool, installed, found, busy, m.id, arabic, refresh])
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const reason = !windows ? t("dvr.modsHub.reason.windows") : !repo ? t("dvr.modsHub.reason.noPort") : state.nvidia_only ? t("dvr.modsHub.reason.nvidia") : t("dvr.modsHub.reason.family", { port: portName })
  return (
    <div className="space-y-2">
      {installed && (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[12px]">
          {found && installed.off ? (
            <span className="inline-flex items-center gap-1 text-[#f6cf7f]"><CirclePause className="size-3.5" />{t("dvr.modsHub.foundOff", { port: portName })}</span>
          ) : (
            <span className="inline-flex items-center gap-1 text-[#7ee6bf]"><Check className="size-3.5" />{found ? t("dvr.modsHub.foundOn", { port: portName }) : t("dvr.modsHub.installedOn", { tag: installed.tag, port: portName })}</span>
          )}
          {found && installed.version && <bdi className="text-fg-3">{installed.version}</bdi>}
          {installed.verified && <span className="inline-flex items-center gap-1 text-[#7ee6bf]"><ShieldCheck className="size-3.5" />{t("dvr.modsHub.checked")}</span>}
          {outdated && <span className="text-[var(--dvr-accent-text)]">{t("dvr.modsHub.newer", { tag: state.update!.latest })}</span>}
        </div>
      )}
      {failed && <p className="text-[12px] text-[#ff9aa4]" dir="auto">{errorText(t, failed)}</p>}
      {failed?.startsWith("conflict:") && repo && (
        <div className="space-y-1">
          <button type="button" onClick={() => goLib("replace")} className="flex h-8 w-full items-center justify-center gap-2 rounded-xl border border-[#f2b33d]/40 text-[12.5px] text-[#f6cf7f] hover:bg-[#f2b33d]/10">
            <RefreshCw className="size-3.5" />
            {t("dvr.modsHub.lib.replace")}
          </button>
          <p className="text-[11.5px] text-fg-4">{t("dvr.modsHub.lib.replaceHint")}</p>
        </div>
      )}
      {!state.fits && !installed && (
        <p className="text-[12px] leading-relaxed text-fg-3">{reason} {windows && repo && !state.nvidia_only && <bdi className="text-fg-2" dir="ltr">{state.families.map((f) => FAMILY_NAMES[f]).join(", ")}</bdi>}</p>
      )}
      {state.update && installed && !found && <UpdateNotes update={state.update} />}
      {ready && <PreviewPanel preview={ready} onConfirm={() => goLib("confirm")} onCancel={() => goLib("cancel")} />}
      <div className="flex flex-wrap gap-2">
        {busy ? (
          <ModProgress p={state.progress} />
        ) : ready ? (
          <span className="flex-1" />
        ) : found ? (
          <>
            <span className="flex h-10 min-w-0 flex-1 items-center justify-center rounded-xl bg-white/[0.04] px-3 text-[13px] text-fg-3">
              <span className="truncate">{installed?.by ? t("dvr.modsHub.managedBy", { tool: installed.by }) : t("dvr.modsHub.managedElsewhere")}</span>
            </span>
            <RemoveButton sure={sure} onClick={() => (sure ? (setSure(false), go(true)) : setSure(true))} />
          </>
        ) : installed && arabic ? (
          <>
            {outdated && (
              <ActButton strong icon={RefreshCw} text={t("dvr.modsHub.update")} onClick={() => go()} />
            )}
            {!translated && (
              <RemoveButton sure={sure} onClick={() => (sure ? (setSure(false), go(true)) : setSure(true))} />
            )}
          </>
        ) : installed ? (
          <>
            {outdated && !state.tool ? (
              <ActButton strong icon={RefreshCw} text={t("dvr.modsHub.update")} onClick={() => go()} />
            ) : state.tool ? (
              <ActButton icon={Play} text={t("dvr.modsHub.openTool")} onClick={() => repo && void run({ type: "dvr_mod_open", id: m.id, repo })} />
            ) : (
              <span className="flex h-10 flex-1 items-center gap-2 text-[13px] font-semibold text-[#7ee6bf]"><Check className="size-4" />{t("dvr.modsHub.upToDate")}</span>
            )}
            {state.switchable && <OnOff on={!installed.off} onChange={(on) => goLib(on ? "on" : "off")} />}
            {state.previous && (
              <button type="button" onClick={() => goLib("rollback")} title={t("dvr.modsHub.lib.rollback", { tag: state.previous })} aria-label={t("dvr.modsHub.lib.rollback", { tag: state.previous })} className={SIDE}><Undo2 className="size-4" /></button>
            )}
            <RemoveButton sure={sure} onClick={() => (sure ? go(true) : setSure(true))} />
          </>
        ) : (
          <ActButton disabled={!state.fits} icon={Download} text={arabic ? t("dvr.modsHub.arabic.install") : installer ? t("dvr.modsHub.lib.install") : state.tool ? t("dvr.modsHub.getTool") : t("dvr.modsHub.install")} onClick={() => go()} />
        )}
        {!busy && <button type="button" onClick={() => openLink(m.url)} title={t("dvr.modsHub.open")} aria-label={t("dvr.modsHub.open")} className={SIDE}><ExternalLink className="size-4" /></button>}
      </div>
    </div>
  )
}

const TOGETHER = ["viceLink", "sixm", "keroseneMulti", "coop4"] as const

function PlayTogether() {
  const t = useT()
  return (
    <details className="group/together mb-4 dvr-card px-5 py-4">
      <summary className="flex cursor-pointer list-none items-center gap-3 select-none">
        <span className="grid size-10 shrink-0 place-items-center rounded-xl bg-[var(--dvr-accent-soft)]"><Users className="size-5 text-[var(--dvr-accent-text)]" /></span>
        <span className="min-w-0 flex-1">
          <span className="block font-display text-[15.5px] font-bold">{t("dvr.modsHub.together.title")}</span>
          <span className="mt-0.5 block text-[12.5px] leading-relaxed text-fg-3">{t("dvr.modsHub.together.lead")}</span>
        </span>
        <ChevronDown aria-hidden className="size-5 shrink-0 text-fg-3 transition-transform duration-200 group-open/together:rotate-180" />
      </summary>
      <div className="mt-3">
      <p className="mt-1 text-[12.5px] text-fg-3">{t("dvr.stories.launchers")}</p>
      <div className="mt-3 grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3">
        {TOGETHER.map((id) => (
          <div key={id} className="rounded-xl bg-white/[0.03] p-3">
            <div className="text-[13.5px] font-semibold rtl:text-right" dir="ltr">{t(`dvr.modsHub.names.${id}`)}</div>
            <p className="mt-0.5 text-[12px] text-fg-3">{t(`dvr.modsHub.together.${id}.for`)}</p>
            <ol className="mt-2 list-decimal space-y-1 ps-4 text-[12.5px] text-fg-2">
              {(["s1", "s2", "s3"] as const).map((step) => <li key={step}>{t(`dvr.modsHub.together.${id}.${step}`)}</li>)}
            </ol>
          </div>
        ))}
      </div>
      </div>
    </details>
  )
}

function ModCard({ m, i, state, repo, refresh }: { m: Mod; i: number; state: DvrModState | undefined; repo: string | null; refresh: () => Promise<void> }) {
  const t = useT()
  const list = useReleases((s) => s.list)
  const release = m.repo ? list?.find((r) => r.repo.toLowerCase() === m.repo!.toLowerCase()) : undefined
  const linkOnly = m.tab === "online"
  const owner = m.repo ? (m.repo.split("/").at(-2) ?? m.by) : m.by
  const fit = useFits((s) => s.fits.find((f) => f.id === m.id))
  const played = usePlayed()
  return (
    <motion.article
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ delay: i * 0.04 }}
      className={cn("group relative flex flex-col dvr-card p-5 transition hover:border-white/[0.18]", state?.installed && "border-[var(--dvr-accent-line)]")}
    >
      <div className="relative flex items-center gap-3.5">
        {m.vm6 ? <ModTile icon={<Car strokeWidth={1.8} />} /> : <Avatar owner={owner} />}
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <h3 className="truncate font-display text-[16px] font-bold rtl:text-right" dir="ltr">{t(`dvr.modsHub.names.${m.id}`)}</h3>
            {m.status && <span className={cn("shrink-0 rounded-md px-1.5 py-0.5 text-[10.5px]", m.status === "works" ? "bg-[#35d49a]/15 text-[#7ee6bf]" : "bg-[#f2b33d]/15 text-[#f6cf7f]")}>{t(`dvr.modsHub.status.${m.status}`)}</span>}
          </div>
          <div className="mt-0.5 truncate text-[12px] text-fg-3 rtl:text-right"><bdi>{m.by}</bdi>{release && <> · <bdi>{release.tag}</bdi></>} · {m.licence ? <bdi>{m.licence}</bdi> : t("dvr.modsHub.noLicence")}</div>
        </div>
        {release?.digest && <span title={t("dvr.modsHub.verified")} className="shrink-0"><ShieldCheck className="size-4 text-[#7ee6bf]" aria-label={t("dvr.modsHub.verified")} /></span>}
        {m.stars != null && <span className="inline-flex shrink-0 items-center gap-1 text-[12px] text-fg-2" dir="ltr"><Star className="size-3.5 text-[var(--dvr-accent-text)]" />{m.stars}</span>}
      </div>
      <p className="relative mt-3.5 text-[13px] leading-relaxed text-fg-2">{t(`dvr.modsHub.desc.${m.id}`)}</p>
      {m.id === "enmaArabic" && <p className="relative mt-2 rounded-lg bg-[#f2b33d]/10 px-2.5 py-1.5 text-[12px] leading-relaxed text-[#f6cf7f]">{t("dvr.modsHub.arabic.language")}</p>}
      {fit && (
        <div className="relative mt-2 flex items-start gap-2 text-[11.5px]">
          <FitBadge fit={fit.fit} />
          <span className="text-fg-3">{t(`dvr.beauty.why.${fit.why}`)}</span>
        </div>
      )}
      <div className="relative mt-auto pt-5">
        {state ? (
          <>
            <InstallBar m={m} state={state} repo={repo} refresh={refresh} />
            {m.id === "enmaArabic" && state.installed && <ArabicPanel state={state} repo={repo} refresh={refresh} />}
            {m.id === "czft" && <CzftPanel state={state} repo={repo} />}
            {fit && fit.fit !== "no" && state.installed && played && <BeautyButton p={played} small className="mt-2 w-full justify-center" />}
          </>
        ) : m.vm6 ? (
          <PackPanel m={m} />
        ) : m.generic ? (
          <GenericCard m={m} />
        ) : (
          <ActButton className="w-full" icon={ExternalLink} text={linkOnly ? t("dvr.modsHub.open") : t("dvr.modsHub.external")} onClick={() => openLink(release?.url ?? m.url)} />
        )}
      </div>
    </motion.article>
  )
}

function GenericCard({ m }: { m: Mod }) {
  const lib = useLibrary()
  const card: CatalogMod = { id: m.id, name: m.id, summary: "", category: "", kind: "mod", version: null, license: m.licence, repo: m.url, trust: "C", checked: false }
  return <LibraryAction m={card} state={lib.view?.mods.find((s) => s.id === libraryId(m.url))} repo={lib.repo} refresh={lib.refresh} />
}

const CAR_ERRORS = ["running", "nocar", "locked", "nomodel", "notinstalled", "waiting", "badname", "badlatin", "badlink", "nolist", "nosave"] as const

export function carError(t: ReturnType<typeof useT>, error: string) {
  const code = error.replace(/^Error:\s*/, "")
  return (CAR_ERRORS as readonly string[]).includes(code) ? t(`dvr.modsHub.cars.err.${code as (typeof CAR_ERRORS)[number]}`) : errorText(t, code)
}

function Said({ said }: { said: { ok: boolean; text: string } | null }) {
  if (!said) return null
  return (
    <p role="status" className={cn("text-[12px]", said.ok ? "text-[#7ee6bf]" : "text-[#ff9aa4]")} dir="auto">
      {said.text}
    </p>
  )
}

const useCars = create<{ repo: string | null; view: DvrCarsView | null }>(() => ({ repo: null, view: null }))

function loadCars(repo: string | null) {
  if (!repo) return
  void act<DvrCarsView>({ type: "dvr_cars", repo })
    .then((view) => useCars.setState({ repo, view }))
    .catch(() => useCars.setState({ repo, view: null }))
}

function useCarsView(repo: string | null) {
  const view = useCars((s) => (s.repo === repo ? s.view : null))
  useEffect(() => {
    const load = () => loadCars(repo)
    load()
    window.addEventListener("focus", load)
    return () => window.removeEventListener("focus", load)
  }, [repo])
  return view
}

const STEPS = ["download", "file", "convert", "name", "play"] as const

function CarSteps({ open, opens }: { open: boolean; opens: string }) {
  const t = useT()
  const key = keyLabel(t, opens)
  return (
    <details open={open} className="rounded-lg bg-white/[0.03] px-3 py-2">
      <summary className="flex cursor-pointer select-none items-center gap-1.5 text-[12.5px] font-semibold text-fg">
        <BookOpen className="size-3.5 shrink-0 text-[var(--dvr-accent-text)]" />
        {t("dvr.modsHub.cars.stepsTitle")}
      </summary>
      <ol className="mt-2 space-y-1.5">
        {STEPS.map((step, i) => (
          <li key={step} className="flex gap-2 leading-relaxed">
            <span className="mt-px grid size-5 shrink-0 place-items-center rounded-full bg-white/[0.07] text-[11px] font-semibold tabular-nums text-fg-2">{i + 1}</span>
            <span className="min-w-0 flex-1">{t(`dvr.modsHub.cars.steps.${step}`, { key })}</span>
          </li>
        ))}
      </ol>
      <p className="mt-2 flex items-start gap-1.5 leading-relaxed text-[#f6cf7f]">
        <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
        <span>{t("dvr.modsHub.cars.rare")}</span>
      </p>
    </details>
  )
}

function CarMenuNeeded({ repo }: { repo: string | null }) {
  const t = useT()
  const { view, refresh } = useInstallView()
  const hook = view?.mods.find((s) => s.id === "vicehook")
  const busy = hook?.job?.state === "running"
  const failed = hook?.job?.state === "failed" ? hook.job.error : null
  const installed = hook?.installed?.tag ?? ""
  useEffect(() => {
    if (installed) loadCars(repo)
  }, [installed, repo])
  const install = () => {
    if (repo) void run({ type: "dvr_mod_run", id: "vicehook", repo }).then(() => refresh())
  }
  return (
    <div className="space-y-2 rounded-lg bg-[#f2b33d]/10 px-2.5 py-2 text-[12px] text-[#f6cf7f]">
      <p className="flex items-start gap-1.5 leading-relaxed">
        <CircleAlert className="mt-0.5 size-3.5 shrink-0" />
        <span>{t("dvr.modsHub.cars.menuMissing")}</span>
      </p>
      {busy ? (
        <ProgressLine p={hook?.progress} />
      ) : (
        <button type="button" disabled={!repo || !hook?.fits} onClick={install} className="flex h-8 items-center gap-1.5 rounded-lg border border-[#f2b33d]/30 px-3 text-[12px] font-semibold hover:bg-[#f2b33d]/10 disabled:opacity-40">
          <Download className="size-3.5" />
          {t("dvr.modsHub.cars.menuInstall")}
        </button>
      )}
      {failed && !busy && <p className="text-[#ff9aa4]" dir="auto">{errorText(t, failed)}</p>}
    </div>
  )
}

const FIELD = "h-9 w-full rounded-lg border border-white/10 bg-black/30 px-3 text-[12.5px] text-fg outline-none placeholder:text-fg-4 focus-visible:border-[var(--dvr-accent)] disabled:opacity-50"

function CarNameForm({ c, repo, running, onSaved, onCancel }: { c: DvrSwappedCar; repo: string; running: boolean; onSaved: (view: DvrCarsView) => void; onCancel?: () => void }) {
  const t = useT()
  const start = c.suggest ?? c
  const [name, setName] = useState(start.name)
  const [latin, setLatin] = useState(start.latin)
  const [link, setLink] = useState(start.link)
  const [error, setError] = useState<string | null>(null)
  const [saving, setSaving] = useState(false)
  const clean = cleanName(name)
  const needsLatin = clean !== "" && !drawsInMenu(clean)
  const tooLong = [...clean].length > MAX_NAME
  const linkBad = link.trim() !== "" && !webLink(link)
  const latinBad = needsLatin && !latinFits(latin)
  const save = () => {
    setSaving(true)
    setError(null)
    void act<DvrCarsView>({ type: "dvr_car_name", repo, car: c.car, name: clean, latin: needsLatin ? latin : "", link: link.trim() })
      .then(onSaved)
      .catch((e) => setError(carError(t, String(e))))
      .finally(() => setSaving(false))
  }
  return (
    <form
      className="space-y-2"
      onSubmit={(e) => {
        e.preventDefault()
        if (nameFits(name) && !latinBad && !linkBad && !running) save()
      }}
    >
      <p className="flex items-center gap-1.5 text-[12.5px] font-semibold text-fg">
        <Car className="size-3.5 shrink-0 text-[var(--dvr-accent-text)]" />
        <span className="min-w-0 truncate">{c.fresh ? t("dvr.modsHub.cars.fresh", { car: c.car }) : t("dvr.modsHub.cars.replaces", { car: c.car })}</span>
      </p>
      {c.fresh && c.suggest && <p className="text-[11.5px] text-fg-3">{t("dvr.modsHub.cars.suggested")}</p>}
      <label className="block space-y-1">
        <span className="text-[11.5px] text-fg-3">{t("dvr.modsHub.cars.name")}</span>
        <input value={name} onChange={(e) => setName(e.target.value.slice(0, 120))} placeholder={t("dvr.modsHub.cars.namePlaceholder")} disabled={running} dir="auto" spellCheck={false} className={FIELD} />
      </label>
      {tooLong && <p className="text-[11.5px] text-[#ff9aa4]">{t("dvr.modsHub.cars.err.badname")}</p>}
      {needsLatin && (
        <label className="block space-y-1">
          <span className="text-[11.5px] text-fg-3">{t("dvr.modsHub.cars.latin")}</span>
          <input value={latin} onChange={(e) => setLatin(e.target.value.slice(0, 60))} placeholder={c.car} disabled={running} dir="ltr" spellCheck={false} className={FIELD} />
          <span className={cn("block text-[11.5px] leading-relaxed", latinBad ? "text-[#ff9aa4]" : "text-fg-4")}>{latinBad ? t("dvr.modsHub.cars.err.badlatin") : t("dvr.modsHub.cars.latinHint", { car: c.car })}</span>
        </label>
      )}
      <label className="block space-y-1">
        <span className="text-[11.5px] text-fg-3">{t("dvr.modsHub.cars.link")}</span>
        <input type="url" value={link} onChange={(e) => setLink(e.target.value.slice(0, 300))} placeholder={t("dvr.modsHub.cars.linkPlaceholder")} disabled={running} dir="ltr" spellCheck={false} className={FIELD} />
        {linkBad && <span className="block text-[11.5px] text-[#ff9aa4]">{t("dvr.modsHub.cars.err.badlink")}</span>}
      </label>
      {error && <p className="text-[12px] text-[#ff9aa4]" dir="auto">{error}</p>}
      <div className="flex gap-2">
        <button type="submit" disabled={running || saving || !nameFits(name) || latinBad || linkBad} className="dvr-primary flex h-9 flex-1 items-center justify-center gap-1.5 rounded-lg text-[12.5px] font-semibold disabled:opacity-40">
          {saving ? <Loader2 className="size-3.5 animate-spin" /> : <Check className="size-3.5" />}
          {t("dvr.modsHub.cars.save")}
        </button>
        {onCancel && (
          <button type="button" onClick={onCancel} className="h-9 rounded-lg border border-white/10 px-3 text-[12.5px] text-fg-3 hover:text-fg">
            {t("dvr.modsHub.lib.cancel")}
          </button>
        )}
      </div>
    </form>
  )
}

function CarItem({ c, repo, running, busy, onRestore, onSaved }: { c: DvrSwappedCar; repo: string; running: boolean; busy: string | null; onRestore: (car: string) => void; onSaved: (view: DvrCarsView) => void }) {
  const t = useT()
  const [editing, setEditing] = useState(false)
  const page = webLink(c.link)
  if (c.fresh || editing) {
    return (
      <li className={cn("rounded-lg px-2.5 py-2.5", c.fresh ? "bg-[rgb(var(--dvr-accent-rgb,140_90_255)/0.08)] ring-1 ring-[rgb(var(--dvr-accent-rgb,140_90_255)/0.35)]" : "bg-white/[0.03]")}>
        <CarNameForm
          c={c}
          repo={repo}
          running={running}
          onSaved={(view) => {
            setEditing(false)
            onSaved(view)
          }}
          onCancel={c.fresh ? undefined : () => setEditing(false)}
        />
      </li>
    )
  }
  return (
    <li className="rounded-lg bg-white/[0.03] px-2.5 py-2">
      <div className="flex items-start gap-1">
        <span className="min-w-0 flex-1 pt-0.5">
          <span className="block truncate font-semibold text-fg"><bdi dir="auto">{c.name || c.car}</bdi></span>
          <span className="block truncate text-[11.5px] text-fg-4">
            {t("dvr.modsHub.cars.replaces", { car: c.car })} · <span className="tabular-nums">{sizeText(c.size)}</span>
            {c.pictures && ` · ${t("dvr.modsHub.cars.pictures")}`}
          </span>
          {!c.draws && <span className="block truncate text-[11.5px] text-fg-4">{t("dvr.modsHub.cars.inMenuAs", { name: c.shown })}</span>}
        </span>
        {page && (
          <button type="button" onClick={() => openLink(page)} title={t("dvr.modsHub.cars.openPage", { site: linkHost(page) })} aria-label={t("dvr.modsHub.cars.openPage", { site: linkHost(page) })} className="grid size-8 shrink-0 place-items-center rounded-lg text-fg-3 hover:bg-white/[0.07] hover:text-fg">
            <ExternalLink className="size-3.5" />
          </button>
        )}
        <button type="button" disabled={running} onClick={() => setEditing(true)} title={t("dvr.modsHub.cars.edit")} aria-label={t("dvr.modsHub.cars.edit")} className="grid size-8 shrink-0 place-items-center rounded-lg text-fg-3 hover:bg-white/[0.07] hover:text-fg disabled:opacity-40">
          <Pencil className="size-3.5" />
        </button>
      </div>
      <div className="mt-1.5 flex justify-end">
        <button type="button" disabled={running || c.inside || busy !== null} onClick={() => onRestore(c.car)} title={t("dvr.modsHub.cars.restoreHint")} className="flex h-7 items-center gap-1.5 rounded-md px-2 text-[11.5px] text-fg-3 hover:bg-white/[0.06] hover:text-fg disabled:opacity-40">
          {busy === c.car ? <Loader2 className="size-3.5 animate-spin" /> : <Undo2 className="size-3.5" />}
          {t("dvr.modsHub.cars.restore")}
        </button>
      </div>
    </li>
  )
}

function savedText(t: ReturnType<typeof useT>, view: DvrCarsView) {
  return view.menu.installed ? t("dvr.modsHub.cars.ready", { key: keyLabel(t, view.opens) }) : t("dvr.modsHub.cars.savedNoMenu")
}

function FreshCars({ repo }: { repo: string }) {
  const t = useT()
  const cars = useCarsView(repo)
  const [said, setSaid] = useState<{ ok: boolean; text: string } | null>(null)
  const fresh = cars?.cars.filter((c) => c.fresh) ?? []
  if (!cars || (fresh.length === 0 && !said)) return null
  return (
    <div className="space-y-2 border-t border-white/[0.07] pt-2.5">
      <ul className="space-y-1.5">
        {fresh.map((c) => (
          <CarItem
            key={c.car}
            c={c}
            repo={repo}
            running={cars.running}
            busy={null}
            onRestore={() => {}}
            onSaved={(view) => {
              useCars.setState({ repo, view })
              setSaid({ ok: true, text: savedText(t, view) })
            }}
          />
        ))}
      </ul>
      {cars.running && fresh.length > 0 && <p className="text-[11.5px] text-fg-4">{t("dvr.modsHub.cars.err.running")}</p>}
      <Said said={said} />
    </div>
  )
}

function CzftPanel({ state, repo }: { state: DvrModState; repo: string | null }) {
  const t = useT()
  const cars = useCarsView(repo)
  const [said, setSaid] = useState<{ ok: boolean; text: string } | null>(null)
  const [busy, setBusy] = useState<string | null>(null)
  const ready = !!state.installed && state.installed.tag !== "found"
  const pick = async () => {
    if (!repo) return
    const path = await pickFile(t("dvr.modsHub.cars.pickTitle"), [{ name: t("dvr.modsHub.cars.pickKinds"), extensions: ["glb", "gltf", "obj", "yft", "rpf"] }])
    if (!path) return
    setSaid(null)
    void act({ type: "dvr_czft_open", repo, path })
      .then(() => setSaid({ ok: true, text: t("dvr.modsHub.cars.opened") }))
      .catch((error) => setSaid({ ok: false, text: carError(t, String(error)) }))
  }
  const restore = (car: string) => {
    if (!repo) return
    setBusy(car)
    setSaid(null)
    void act<DvrCarsView>({ type: "dvr_car_restore", repo, car })
      .then((view) => {
        useCars.setState({ repo, view })
        setSaid({ ok: true, text: t("dvr.modsHub.cars.restored", { car }) })
      })
      .catch((error) => setSaid({ ok: false, text: carError(t, String(error)) }))
      .finally(() => setBusy(null))
  }
  const saved = (view: DvrCarsView) => {
    useCars.setState({ repo, view })
    setSaid({ ok: true, text: savedText(t, view) })
  }
  const list = cars?.cars ?? []
  const shown = (ready || list.length > 0) && !!cars
  return (
    <div className="mt-3 space-y-2.5 rounded-xl bg-black/25 p-3 text-[12.5px] text-fg-2">
      <CarSteps open={!!cars && list.length === 0} opens={cars?.opens ?? "F4"} />
      <p className="flex items-start gap-1.5 rounded-lg bg-[#ff6b7a]/10 px-2.5 py-2 leading-relaxed text-[#ffb3bb]"><CircleAlert className="mt-0.5 size-3.5 shrink-0" /><span>{t("dvr.modsHub.cars.archive")}</span></p>
      <p className="text-[12px] text-fg-3">{t("dvr.modsHub.cars.smartscreen")}</p>
      {ready && (
        <button type="button" disabled={!repo} onClick={() => void pick()} className="flex h-9 w-full items-center justify-center gap-2 rounded-lg border border-white/10 text-[12.5px] text-fg-2 hover:bg-white/[0.06] disabled:opacity-40">
          <FolderOpen className="size-4" />
          {t("dvr.modsHub.cars.pick")}
        </button>
      )}
      {shown && !cars.menu.menu && <CarMenuNeeded repo={repo} />}
      <Said said={said} />
      {shown && repo && (
        <div className="space-y-1.5 border-t border-white/[0.07] pt-2.5">
          <p className="font-semibold text-fg">{t("dvr.modsHub.cars.swapped")}</p>
          {list.length === 0 ? (
            <p className="text-fg-4">{t("dvr.modsHub.cars.none")}</p>
          ) : (
            <ul className="space-y-1.5">
              {list.map((c) => (
                <CarItem key={c.car} c={c} repo={repo} running={cars.running} busy={busy} onRestore={restore} onSaved={saved} />
              ))}
            </ul>
          )}
          {list.length > 0 && <p className="text-[11.5px] text-fg-4">{cars.running ? t("dvr.modsHub.cars.running") : cars.menu.installed ? t("dvr.modsHub.cars.menuWhere", { key: keyLabel(t, cars.opens) }) : t("dvr.modsHub.cars.restoreHint")}</p>}
          {cars.inside.length > 0 && <p className="text-[12px] text-[#f6cf7f]" dir="auto">{t("dvr.modsHub.cars.inside", { cars: cars.inside.join(", ") })}</p>}
        </div>
      )}
    </div>
  )
}

function PackPanel({ m }: { m: Mod }) {
  const t = useT()
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const [said, setSaid] = useState<string | null>(null)
  const vm6 = m.vm6
  if (!vm6) return null
  const go = () => {
    setSaid(null)
    void act<"sent" | "installing" | "missing">({ type: "vice_mods_install_mod", owner: vm6.owner, slug: vm6.slug })
      .then((answer) => {
        if (answer === "missing") {
          openLink(VM6_DOWNLOAD)
          openLink(m.url)
        }
        setSaid(answer === "sent" ? t("dvr.modsHub.lib.vm6Sent") : answer === "installing" ? t("dvr.modsHub.lib.vm6Installing") : t("dvr.modsHub.lib.vm6Missing"))
      })
      .catch((error) => setSaid(String(error)))
  }
  return (
    <div className="space-y-2">
      <p className="rounded-lg bg-[#f2b33d]/10 px-2.5 py-1.5 text-[12px] leading-relaxed text-[#f6cf7f]">{t("dvr.modsHub.cars.packWarn")}</p>
      <div className="flex gap-2">
        <button type="button" disabled={!windows} onClick={go} className="dvr-primary flex h-10 flex-1 items-center justify-center gap-2 rounded-xl text-[13.5px] font-semibold disabled:opacity-40">
          <Download className="size-4" />
          {t("dvr.modsHub.cars.packOpen")}
        </button>
        <button type="button" onClick={() => openLink(m.url)} title={t("dvr.modsHub.cars.packPage")} aria-label={t("dvr.modsHub.cars.packPage")} className="grid size-10 place-items-center rounded-xl border border-white/10 text-fg-2 hover:bg-white/[0.06]">
          <ExternalLink className="size-4" />
        </button>
      </div>
      <p className="text-[11.5px] leading-relaxed text-fg-4">{t("dvr.modsHub.cars.packHint")}</p>
      {!windows && <p className="text-[11.5px] text-fg-4">{t("dvr.modsHub.reason.windows")}</p>}
      {said && (
        <p role="status" className="text-[11.5px] text-fg-3" dir="auto">
          {said}
        </p>
      )}
    </div>
  )
}

function ManagedChip({ mod, repo, refresh }: { mod: DvrManaged["mods"][number]; repo: string | null; refresh: () => Promise<void> }) {
  const t = useT()
  const [sure, setSure] = useState(false)
  const remove = () => {
    if (!sure) {
      setSure(true)
      return
    }
    setSure(false)
    void run({ type: "dvr_managed_remove", repo, path: mod.path }).then(() => refresh())
  }
  return (
    <li className={cn("inline-flex items-center gap-1 rounded-md bg-white/[0.06] py-0.5 ps-1.5 pe-0.5 text-[11.5px]", mod.on ? "text-fg-2" : "text-fg-4")}>
      <bdi>{mod.name}</bdi>
      {mod.version && <bdi className="text-fg-4">{mod.version}</bdi>}
      {!mod.on && <span>· {t("dvr.modsHub.managedOff")}</span>}
      <button type="button" onClick={remove} onBlur={() => setSure(false)} aria-label={t("dvr.modsHub.remove")} title={sure ? t("dvr.modsHub.lib.removeSure") : t("dvr.modsHub.remove")} className={cn("ms-0.5 flex h-5 items-center gap-1 rounded px-1 transition", sure ? "text-[#ff9aa4]" : "text-fg-4 hover:text-[#ff9aa4]")}>
        <Trash2 className="size-3" />{sure && <span className="text-[11px]">{t("dvr.modsHub.lib.removeSure")}</span>}
      </button>
    </li>
  )
}

function ManagedElsewhere({ groups, repo, refresh }: { groups: DvrManaged[]; repo: string | null; refresh: () => Promise<void> }) {
  const t = useT()
  if (groups.length === 0) return null
  return (
    <div className="mb-4 flex flex-wrap gap-2">
      {groups.map((g) => (
        <section key={`${g.tool}:${g.folder}`} className="flex max-w-full flex-wrap items-center gap-x-3 gap-y-1.5 rounded-xl bg-white/[0.035] px-3.5 py-2.5">
          <h3 className="text-[13.5px] font-semibold" title={g.folder}>{t("dvr.modsHub.managedBy", { tool: g.tool })}</h3>
          <span className="text-[12px] text-fg-3">{t("library.mods.count", { count: g.mods.length })}</span>
          {g.mods.length > 0 && (
            <ul className="flex flex-wrap gap-1.5">
              {g.mods.map((mod) => <ManagedChip key={mod.path} mod={mod} repo={repo} refresh={refresh} />)}
            </ul>
          )}
        </section>
      ))}
    </div>
  )
}

const LOOKS: ReshadeLook[] = ["none", "sharp", "vivid", "cinematic", "custom", "own"]

const useFits = create<{ fits: GraphicsFit[] }>(() => ({ fits: [] }))
const RESHADE_NAME = "ReShade"

function FitBadge({ fit }: { fit: GraphicsFit["fit"] }) {
  const t = useT()
  const tone = fit === "best" ? "bg-[#35d49a]/15 text-[#7ee6bf]" : fit === "good" ? "bg-white/[0.08] text-fg-2" : fit === "heavy" ? "bg-[#f2b33d]/15 text-[#f6cf7f]" : "bg-[#ff6b7a]/12 text-[#ff9aa4]"
  return <span className={cn("shrink-0 rounded-md px-1.5 py-0.5 text-[10.5px] font-semibold", tone)}>{t(`dvr.beauty.fit.${fit}`)}</span>
}

function LookForYourPc() {
  const t = useT()
  const p = usePlayed()
  const [view, setView] = useState<AutoTuneView | null>(null)
  const repo = p?.repo ?? null
  useEffect(() => {
    if (!repo) return
    let live = true
    const load = () =>
      act<AutoTuneView>({ type: "auto_tune", repo, beauty: true })
        .then((found) => {
          if (!live || !found) return
          setView(found)
          useFits.setState({ fits: found.fits ?? [] })
        })
        .catch(() => {})
    void load()
    window.addEventListener("focus", load)
    return () => {
      live = false
      window.removeEventListener("focus", load)
    }
  }, [repo])
  if (!p) return null
  const fits = view?.fits ?? []
  const pending = view?.applies ? view.changes : 0
  const chips = view
    ? [
        { label: t("dvr.tune.scan.gpu"), value: view.gpu },
        { label: t("dvr.tune.scan.vram"), value: view.vram_gb > 0 ? `${Math.round(view.vram_gb)} GB` : "" },
        { label: t("dvr.tune.scan.threads"), value: view.threads > 0 ? String(view.threads) : "" },
        { label: t("dvr.tune.scan.ram"), value: view.ram_gb > 0 ? `${Math.round(view.ram_gb)} GB` : "" },
        { label: t("dvr.tune.scan.display"), value: view.display ? `${view.display[0]} × ${view.display[1]}` : "" },
      ].filter((chip) => chip.value)
    : []
  return (
    <section className="relative col-span-full overflow-hidden dvr-card p-6">
      <div className="flex flex-wrap items-start gap-4">
        <div className="grid size-12 place-items-center rounded-2xl bg-[var(--dvr-accent-soft)]"><Sparkles className="size-6 text-[var(--dvr-accent-text)]" /></div>
        <div className="min-w-0 flex-1">
          <h3 className="font-display text-[19px] font-extrabold">{t("dvr.beauty.title")}</h3>
          <p className="mt-1 text-[13px] text-fg-2">{t("dvr.beauty.lead")}</p>
          {chips.length > 0 && (
            <div className="mt-2.5 flex flex-wrap gap-1.5">
              {chips.map((chip) => (
                <span key={chip.label} title={chip.label} className="rounded-md bg-white/[0.06] px-2 py-0.5 text-[11.5px] text-fg-2">
                  <span className="text-fg-4">{chip.label}</span> <bdi dir="ltr">{chip.value}</bdi>
                </span>
              ))}
              {view?.hdr != null && <span className={cn("rounded-md px-2 py-0.5 text-[11.5px]", view.hdr ? "bg-[#35d49a]/15 text-[#7ee6bf]" : "bg-white/[0.06] text-fg-3")}>{view.hdr ? t("dvr.beauty.hdrOn") : t("dvr.beauty.hdrOff")}</span>}
            </div>
          )}
        </div>
        <BeautyButton p={p} />
      </div>
      {fits.length > 0 && (
        <ul className="mt-4 grid gap-2 sm:grid-cols-3">
          {fits.map((f) => (
            <li key={f.id} className="rounded-xl bg-black/20 p-3">
              <div className="flex items-center justify-between gap-2">
                <span className="truncate text-[13px] font-semibold text-fg" dir="ltr">{f.id === "reshade" ? RESHADE_NAME : t(`dvr.modsHub.names.${f.id}`)}</span>
                <FitBadge fit={f.fit} />
              </div>
              <p className="mt-1.5 text-[12px] leading-relaxed text-fg-3">{t(`dvr.beauty.why.${f.why}`)}</p>
            </li>
          ))}
        </ul>
      )}
      {pending > 0 && <p className="mt-3 text-[12px] text-[var(--dvr-accent-text)]">{t("dvr.beauty.pending", { count: pending })}</p>}
    </section>
  )
}

function Reshade() {
  const t = useT()
  const p = usePlayed()
  const r = p?.reshade ?? null
  useEffect(() => {
    if (r && !r.checked) void run({ type: "reshade_check" })
  }, [r])
  return (
    <section className="dvr-hero relative col-span-full overflow-hidden rounded-[20px] border border-[var(--dvr-accent-line)] p-5">
      <div className="flex flex-wrap items-start gap-4">
        <div className="grid size-12 place-items-center rounded-2xl bg-[var(--dvr-accent-soft)]"><Palette className="size-6 text-[var(--dvr-accent-text)]" /></div>
        <div className="min-w-0 flex-1">
          <h3 className="font-display text-[19px] font-extrabold">{t("dvr.modsHub.reshade.title")}{r?.version && <span className="ms-2 text-[12px] font-normal text-fg-3" dir="ltr">{r.version}</span>}</h3>
          <p className="mt-1 text-[13px] text-fg-2">{p && r ? t("dvr.modsHub.reshade.lead") : t("dvr.modsHub.reshade.none")}</p>
          {r?.foreign && <p className="mt-1 text-[12px] text-[#f6cf7f]">{t("dvr.modsHub.reshade.foreign")}</p>}
          {r?.other && !r.installed && <p className="mt-1 text-[12px] text-fg-3">{t("dvr.modsHub.reshade.byOther")}</p>}
          {r?.error && <p className="mt-1 text-[12px] text-[#ff9aa4]" dir="auto">{r.error}</p>}
        </div>
        {p && r && (r.busy || r.waiting ? (
          <span className="inline-flex items-center gap-2 text-[13px] text-[var(--dvr-accent-text)]"><Loader2 className="size-4 animate-spin" />{r.busy ?? t("dvr.modsHub.reshade.working")}</span>
        ) : !r.installed && r.other ? (
          <button type="button" onClick={() => void run({ type: "reshade_adopt", repo: p.repo })} className="dvr-primary h-10 rounded-xl px-4 text-[13.5px] font-semibold">{t("dvr.modsHub.reshade.adopt")}</button>
        ) : !r.installed ? (
          <button type="button" disabled={r.foreign} onClick={() => void run({ type: "reshade_install", repo: p.repo })} className="dvr-primary h-10 rounded-xl px-4 text-[13.5px] font-semibold disabled:opacity-50">{t("dvr.modsHub.reshade.install")}</button>
        ) : (
          <div className="flex items-center gap-1 rounded-xl border border-white/10 p-1">
            {[true, false].map((on) => (
              <button key={String(on)} type="button" onClick={() => void run({ type: "reshade_set_on", repo: p.repo, on })} className={cn("h-8 rounded-lg px-3 text-[12.5px] transition", r.on === on ? "bg-[var(--dvr-accent-soft)] text-fg" : "text-fg-3 hover:text-fg")}>
                {on ? t("dvr.modsHub.reshade.on") : t("dvr.modsHub.reshade.off")}
              </button>
            ))}
          </div>
        ))}
      </div>
      {p && r?.installed && (
        <div className="mt-4 flex flex-wrap items-center gap-2">
          <span className="text-[12px] text-fg-3">{t("dvr.modsHub.reshade.look")}</span>
          {LOOKS.map((look) => (
            <button key={look} type="button" disabled={!r.on} onClick={() => void run({ type: "reshade_look", repo: p.repo, look })} className={cn("h-9 rounded-full border px-3.5 text-[12.5px] transition disabled:opacity-40", r.look === look ? "border-[var(--dvr-accent-line)] bg-[var(--dvr-accent-soft)] text-fg" : "border-white/10 text-fg-2 hover:bg-white/[0.06]")}>
              {t(`dvr.modsHub.reshade.looks.${look}`)}
            </button>
          ))}
        </div>
      )}
      {p && r?.installed && (
        <div className="mt-4 border-t border-white/[0.07] pt-4">
          <ReshadeTuning p={p} r={r} />
        </div>
      )}
    </section>
  )
}

const useOwn = create<{ view: DvrOwnView | null; repo: string | null }>(() => ({ view: null, repo: null }))
let ownTimer: ReturnType<typeof setTimeout> | undefined

async function refreshOwn(repo: string | null) {
  const before = useOwn.getState().view?.state?.state
  try {
    const view = await act<DvrOwnView>({ type: "dvr_own_view", repo })
    useOwn.setState({ view, repo })
    clearTimeout(ownTimer)
    if (view.state?.state === "running") ownTimer = setTimeout(() => void refreshOwn(repo), 700)
    else if (before === "running") void refreshLib(repo)
  } catch {
    useOwn.setState({ view: null, repo })
  }
}

function useOwnView() {
  const p = usePlayed()
  const repo = p?.installed ? p.repo : null
  const view = useOwn((s) => (s.repo === repo ? s.view : null))
  useEffect(() => void refreshOwn(repo), [repo])
  return { view, repo }
}

const OWN_PLAIN = ["notlink", "one_zip", "many", "big", "deep", "empty", "badzip", "sha", "threat", "waiting", "nolink", "notinstalled", "port", "norelease"] as const

function ownError(t: ReturnType<typeof useT>, error: string, names: string[]) {
  const name = names[0] ?? ""
  switch (error) {
    case "programs":
      return t("dvr.modsHub.own.err.programs", { names: names.join(", ") })
    case "link":
      return t("dvr.modsHub.own.err.link", { name })
    case "unsafe":
      return name ? t("dvr.modsHub.own.err.unsafe", { name }) : errorText(t, error)
    case "missing":
      return t("dvr.modsHub.own.err.missing", { name })
    case "twice":
      return t("dvr.modsHub.own.err.twice", { name })
  }
  if ((OWN_PLAIN as readonly string[]).includes(error)) return t(`dvr.modsHub.own.err.${error as (typeof OWN_PLAIN)[number]}`)
  return errorText(t, error)
}

const OWN_PANEL = "dvr-own-panel"

function fileSize(bytes: number, locale: string) {
  if (bytes >= 1048576) return sizeText(bytes)
  const kb = bytes / 1024
  return new Intl.NumberFormat(locale, { style: "unit", unit: "kilobyte", maximumFractionDigits: kb < 10 ? 1 : 0 }).format(bytes > 0 ? Math.max(kb, 0.1) : 0)
}
const CHIP = "rounded bg-white/[0.06] px-1.5 py-0.5 text-[11px] text-fg-2"

function RefusedList({ refused }: { refused: DvrOwnRefused[] }) {
  const t = useT()
  if (refused.length === 0) return null
  return (
    <div className="rounded-lg bg-[#ff6b7a]/10 px-2.5 py-2">
      <p className="flex items-center gap-1.5 font-semibold text-[#ffb3bb]"><Ban className="size-3.5 shrink-0" />{t("dvr.modsHub.own.review.refused")}</p>
      <ul className="mt-1 space-y-0.5 text-[12px] text-fg-2">
        {refused.map((r) => (
          <li key={r.name} className="flex min-w-0 flex-wrap gap-x-1.5">
            <bdi className="truncate" dir="ltr">{r.name}</bdi>
            <span className="text-fg-3">{t(`dvr.modsHub.own.why.${r.why}`)}</span>
          </li>
        ))}
      </ul>
    </div>
  )
}

function OwnReviewPanel({ review, repo, onClose }: { review: DvrOwnReview; repo: string; onClose: () => void }) {
  const t = useT()
  const locale = useLocale()
  const [scan, setScan] = useState(review.scan)
  const [said, setSaid] = useState<string | null>(null)
  const reshade = review.deps.includes("reshade")
  const first = review.deps.filter((d) => d !== "reshade")
  const trusted = review.check === "sums" || review.check === "github"
  const install = () => {
    setSaid(null)
    void act({ type: "dvr_own_install", repo, scan: review.scan && scan })
      .then(() => refreshOwn(repo))
      .catch((error) => setSaid(String(error)))
  }
  return (
    <div className="mt-3 space-y-3 rounded-xl border border-[var(--dvr-accent-line)] bg-black/25 p-3.5 text-[12.5px] text-fg-2">
      <div className="flex flex-wrap items-center gap-2">
        <p className="min-w-0 text-[14px] font-semibold text-fg">{t("dvr.modsHub.own.review.title", { name: review.name })}</p>
        <span className={CHIP}>{t(`dvr.modsHub.own.kind.${review.kind}`)}</span>
        {review.version && <span className={CHIP} dir="ltr">{review.version}</span>}
      </div>
      {review.link && <p className="truncate text-[12px] text-fg-4"><bdi dir="ltr">{review.link}</bdi></p>}
      {review.check && (
        <p className={cn("flex items-start gap-1.5", trusted ? "text-[#7ee6bf]" : "text-[#f6cf7f]")}>
          {trusted ? <ShieldCheck className="mt-0.5 size-3.5 shrink-0" /> : <CircleAlert className="mt-0.5 size-3.5 shrink-0" />}
          <span>{t(`dvr.modsHub.own.check.${review.check}`)}</span>
        </p>
      )}
      {review.updating && <p className="text-fg-2">{review.updating === review.tag ? t("dvr.modsHub.own.review.same") : review.link ? t("dvr.modsHub.own.review.update", { old: review.updating, tag: review.tag }) : t("dvr.modsHub.own.review.again")}</p>}
      <div>
        <p className="mb-1.5 text-fg-3">{t("dvr.modsHub.own.review.count", { count: review.files.length + review.more, size: fileSize(review.size, locale) })}</p>
        <ul className="max-h-[340px] space-y-1 overflow-auto pe-1">
          {review.files.map((f) => (
            <li key={`${f.to}:${f.rel}`} className="rounded-lg bg-white/[0.03] px-2.5 py-1.5">
              <div className="flex min-w-0 items-center gap-2">
                <span className="shrink-0 rounded bg-white/[0.06] px-1.5 py-0.5 text-[11px] text-fg-3">{t(`dvr.modsHub.lib.dest.${f.to}`)}</span>
                <bdi className="min-w-0 flex-1 truncate text-fg" dir="ltr" title={f.rel}>{f.rel}</bdi>
                <span className="shrink-0 tabular-nums text-[11.5px] text-fg-4">{fileSize(f.size, locale)}</span>
              </div>
              <p className="mt-0.5 select-all break-all font-mono text-[10.5px] leading-snug text-fg-4" dir="ltr">SHA-256 {f.sha256}</p>
              {f.replaces && <p className="mt-0.5 text-[11.5px] text-[#f6cf7f]">{f.owner ? t("dvr.modsHub.own.review.replacesOwned", { name: needName(t, f.owner) }) : t("dvr.modsHub.own.review.replaces")}</p>}
            </li>
          ))}
        </ul>
        {review.more > 0 && <p className="mt-1 text-fg-4">{t("dvr.modsHub.lib.preview.more", { count: review.more })}</p>}
      </div>
      <RefusedList refused={review.refused} />
      {review.left_out > 0 && <p className="text-fg-4">{t("dvr.modsHub.own.review.leftOut", { count: review.left_out })}</p>}
      {first.length > 0 && <p className="text-[#f6cf7f]">{t("dvr.modsHub.lib.preview.deps", { names: first.map((d) => needName(t, d)).join(", ") })}</p>}
      {reshade && <p className="text-[#f6cf7f]">{t("dvr.modsHub.own.review.reshade")}</p>}
      {review.notes && (
        <details className="rounded-lg bg-black/20 px-2.5 py-1.5 text-[12px] text-fg-3">
          <summary className="cursor-pointer select-none text-fg-2">{t("dvr.modsHub.lib.notes", { tag: review.tag })}</summary>
          <p className="mt-1.5 max-h-48 overflow-auto whitespace-pre-wrap" dir="auto">{review.notes}</p>
        </details>
      )}
      {review.scan && (
        <label className="flex cursor-pointer items-start gap-2 text-fg-2">
          <input type="checkbox" checked={scan} onChange={(e) => setScan(e.target.checked)} className="mt-0.5 size-4 shrink-0 accent-[var(--dvr-accent)]" />
          <span>{t("dvr.modsHub.own.review.scan")}</span>
        </label>
      )}
      {review.scan_error && <p className="text-[#f6cf7f]">{t("dvr.modsHub.own.review.scanFailed", { code: review.scan_error })}</p>}
      {said && <p className="text-[#ff9aa4]" dir="auto">{ownError(t, said, [])}</p>}
      <div className="flex gap-2 pt-1">
        <button type="button" disabled={reshade} onClick={install} className="dvr-primary flex h-9 flex-1 items-center justify-center gap-2 rounded-lg text-[13px] font-semibold disabled:opacity-50"><Download className="size-4" />{t("dvr.modsHub.own.review.install")}</button>
        <button type="button" onClick={onClose} className="h-9 rounded-lg border border-white/10 px-3 text-[13px] text-fg-3 hover:text-fg">{t("dvr.modsHub.lib.cancel")}</button>
      </div>
    </div>
  )
}

function OwnUnknownPanel({ unknown, onClose }: { unknown: DvrOwnUnknown; onClose: () => void }) {
  const t = useT()
  const locale = useLocale()
  return (
    <div className="mt-3 space-y-2.5 rounded-xl border border-[#f2b33d]/30 bg-[#f2b33d]/[0.05] p-3.5 text-[12.5px] text-fg-2">
      <p className="flex items-center gap-1.5 text-[14px] font-semibold text-[#f6cf7f]"><FileQuestionMark className="size-4 shrink-0" /><span>{t("dvr.modsHub.own.unknown.title", { name: unknown.name })}</span></p>
      <p>{t("dvr.modsHub.own.unknown.lead")}</p>
      <ul className="max-h-48 space-y-0.5 overflow-auto rounded-lg bg-black/20 px-2.5 py-2 text-[12px]">
        {unknown.files.map((f) => (
          <li key={f.name} className="flex min-w-0 gap-2">
            <bdi className="min-w-0 flex-1 truncate" dir="ltr">{f.name}</bdi>
            <span className="shrink-0 tabular-nums text-fg-4">{fileSize(f.size, locale)}</span>
          </li>
        ))}
        {unknown.more > 0 && <li className="text-fg-4">{t("dvr.modsHub.lib.preview.more", { count: unknown.more })}</li>}
      </ul>
      <RefusedList refused={unknown.refused} />
      {unknown.text && unknown.text_of && (
        <div>
          <p className="mb-1 text-fg-3">{t("dvr.modsHub.own.unknown.inside", { file: unknown.text_of })}</p>
          <pre className="max-h-64 overflow-auto whitespace-pre-wrap break-words rounded-lg bg-black/30 p-2.5 font-mono text-[11.5px] leading-relaxed text-fg-2" dir="ltr">{unknown.text}</pre>
        </div>
      )}
      <button type="button" onClick={onClose} className="h-9 rounded-lg border border-white/10 px-3 text-[13px] text-fg-2 hover:text-fg">{t("dvr.modsHub.own.close")}</button>
    </div>
  )
}

const openCarWhenReady = new Set<string>()

function OwnCarPanel({ car, repo, onClose }: { car: DvrOwnCar; repo: string; onClose: () => void }) {
  const t = useT()
  const { view, refresh } = useInstallView()
  const czft = view?.mods.find((s) => s.id === "czft")
  const ready = !!czft?.installed && czft.installed.tag !== "found"
  const busy = czft?.job?.state === "running"
  const failed = czft?.job?.state === "failed" ? czft.job.error : null
  const [said, setSaid] = useState<{ ok: boolean; text: string } | null>(null)
  const open = useCallback(
    (at: number) => {
      setSaid(null)
      void act({ type: "dvr_czft_open", repo, at })
        .then(() => setSaid({ ok: true, text: t("dvr.modsHub.cars.opened") }))
        .catch((error) => setSaid({ ok: false, text: carError(t, String(error)) }))
    },
    [repo, t],
  )
  useEffect(() => {
    if (!ready || busy || !openCarWhenReady.has(repo)) return
    openCarWhenReady.delete(repo)
    if (car.models.length === 1) open(0)
  }, [ready, busy, repo, car.models.length, open])
  const install = () => {
    openCarWhenReady.add(repo)
    void run({ type: "dvr_mod_run", id: "czft", repo }).then(() => refresh())
  }
  return (
    <div className="mt-3 space-y-2.5 rounded-xl border border-[var(--dvr-accent-line)] bg-black/25 p-3.5 text-[12.5px] text-fg-2">
      <p className="flex items-center gap-1.5 text-[14px] font-semibold text-fg"><Car className="size-4 shrink-0 text-[var(--dvr-accent-text)]" /><span>{t("dvr.modsHub.cars.dropTitle", { name: car.name })}</span></p>
      <p className="leading-relaxed">{t("dvr.modsHub.cars.dropLead")}</p>
      {car.models.length > 0 && (
        <ul className="max-h-72 space-y-1 overflow-auto pe-1">
          {car.models.map((model, i) => (
            <li key={`${i}:${model.name}`} className="flex flex-wrap items-center gap-2 rounded-lg bg-white/[0.03] px-2.5 py-1.5">
              <span className={cn(CHIP, "shrink-0")}>{t(`dvr.modsHub.cars.kind.${model.kind}`)}</span>
              <bdi className="min-w-0 flex-1 truncate text-fg" dir="ltr" title={model.name}>{model.name}</bdi>
              {model.pictures !== null && <span className={cn("text-[11.5px]", model.pictures ? "text-[#7ee6bf]" : "text-[#f6cf7f]")}>{model.pictures ? t("dvr.modsHub.cars.dropPictures") : t("dvr.modsHub.cars.dropNoPictures")}</span>}
              {ready && (
                <button type="button" onClick={() => open(i)} className="dvr-primary flex h-8 shrink-0 items-center gap-1.5 rounded-lg px-3 text-[12px] font-semibold">
                  <Play className="size-3.5" />
                  {t("dvr.modsHub.cars.dropOpen")}
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      {car.export.length > 0 && <p className="leading-relaxed text-[#f6cf7f]">{t("dvr.modsHub.cars.dropExport", { names: car.export.join(", ") })}</p>}
      {car.models.length > 0 && !ready && (czft && !czft.fits ? (
        <p className="text-[#f6cf7f]">{t("dvr.modsHub.cars.dropFamily")}</p>
      ) : busy ? (
        <ProgressLine p={czft?.progress} />
      ) : (
        <button type="button" disabled={!czft} onClick={install} className="dvr-primary flex h-9 w-full items-center justify-center gap-2 rounded-lg text-[13px] font-semibold disabled:opacity-40">
          <Download className="size-4" />
          {t("dvr.modsHub.cars.dropInstall")}
        </button>
      ))}
      {failed && !busy && <p className="text-[#ff9aa4]" dir="auto">{errorText(t, failed)}</p>}
      <Said said={said} />
      {said?.ok && <FreshCars repo={repo} />}
      {car.models.length > 0 && <p className="text-[12px] leading-relaxed text-[#ffb3bb]">{t("dvr.modsHub.cars.archive")}</p>}
      {car.models.length > 0 && <p className="text-[11.5px] text-fg-4">{t("dvr.modsHub.cars.smartscreen")}</p>}
      <button type="button" onClick={onClose} className="h-9 rounded-lg border border-white/10 px-3 text-[13px] text-fg-2 hover:text-fg">{t("dvr.modsHub.own.close")}</button>
    </div>
  )
}

function OwnPanel() {
  const t = useT()
  const { view, repo } = useOwnView()
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const [over, setOver] = useState(false)
  const [link, setLink] = useState("")
  const [said, setSaid] = useState<string | null>(null)
  const [wide, setWide] = useState(false)
  const state = view?.state ?? null
  const ready = !!repo && windows
  const open = wide || over || !!state || !!said
  const send = useCallback(
    (ask: { paths?: string[]; link?: string }) => {
      if (!repo) return
      setSaid(null)
      void act({ type: "dvr_own_check", repo, ...ask })
        .then(() => refreshOwn(repo))
        .catch((error) => setSaid(String(error)))
    },
    [repo],
  )
  useEffect(() => {
    if (!inTauri || !ready) return
    let live = true
    let stop: (() => void) | undefined
    void import("@tauri-apps/api/webview")
      .then(({ getCurrentWebview }) =>
        getCurrentWebview().onDragDropEvent((event) => {
          const drag = event.payload
          if (drag.type === "enter" || drag.type === "over") setOver(true)
          else if (drag.type === "leave") setOver(false)
          else if (drag.type === "drop") {
            setOver(false)
            if (drag.paths.length > 0) send({ paths: drag.paths })
          }
        }),
      )
      .then((unlisten) => {
        if (live) stop = unlisten
        else unlisten()
      })
      .catch(() => {})
    return () => {
      live = false
      stop?.()
    }
  }, [ready, send])
  const close = () => {
    if (repo) void act({ type: "dvr_own_cancel", repo }).then(() => refreshOwn(repo))
  }
  const chooseFiles = async () => {
    const paths = await pickFiles(t("dvr.modsHub.own.pickFiles"))
    if (paths.length > 0) send({ paths })
  }
  const chooseFolder = async () => {
    const path = await pickFolder(t("dvr.modsHub.own.pickFolder"))
    if (path) send({ paths: [path] })
  }
  return (
    <section id={OWN_PANEL} className="mb-4 scroll-mt-4 dvr-card px-5 py-4">
      <button type="button" aria-expanded={open} onClick={() => setWide(!wide)} className="flex w-full items-center gap-3 text-start">
        <span className="grid size-10 shrink-0 place-items-center rounded-xl bg-[var(--dvr-accent-soft)]"><FolderInput className="size-5 text-[var(--dvr-accent-text)]" /></span>
        <span className="min-w-0 flex-1">
          <span className="block font-display text-[15.5px] font-bold">{t("dvr.modsHub.own.title")}</span>
          <span className="mt-0.5 block text-[12.5px] leading-relaxed text-fg-3">{open ? t("dvr.modsHub.own.lead") : t("dvr.modsHub.own.drop")}</span>
        </span>
        <ChevronDown aria-hidden className={cn("size-5 shrink-0 text-fg-3 transition-transform duration-200", open && "rotate-180")} />
      </button>
      {!open ? null : !ready ? (
        <p className="mt-3 text-[12px] text-fg-4">{windows ? t("dvr.modsHub.reason.noPort") : t("dvr.modsHub.reason.windows")}</p>
      ) : state?.state === "running" ? (
        <div className="mt-3"><ModProgress p={view?.progress} /></div>
      ) : state?.state === "review" ? (
        <OwnReviewPanel key={`${state.review.id}:${state.review.tag}:${state.review.scan_error ?? ""}`} review={state.review} repo={repo} onClose={close} />
      ) : state?.state === "unknown" ? (
        <OwnUnknownPanel unknown={state.unknown} onClose={close} />
      ) : state?.state === "car" ? (
        <OwnCarPanel key={state.car.name} car={state.car} repo={repo} onClose={close} />
      ) : (
        <>
          {state?.state === "failed" && (
            <div className="mt-3 flex items-start gap-2 rounded-lg bg-[#ff6b7a]/10 px-3 py-2 text-[12.5px] text-[#ffb3bb]">
              <CircleAlert className="mt-0.5 size-4 shrink-0" />
              <p className="min-w-0 flex-1">{ownError(t, state.error, state.names)}</p>
              <button type="button" onClick={close} aria-label={t("dvr.modsHub.own.close")} className="grid size-6 shrink-0 place-items-center rounded text-fg-3 hover:text-fg"><X className="size-3.5" /></button>
            </div>
          )}
          {state?.state === "done" && (
            <div className="mt-3 flex items-start gap-2 rounded-lg bg-[#35d49a]/10 px-3 py-2 text-[12.5px] text-[#8fe9c5]">
              <Check className="mt-0.5 size-4 shrink-0" />
              <p className="min-w-0 flex-1">{t("dvr.modsHub.own.done", { name: state.name })}</p>
              <button type="button" onClick={close} aria-label={t("dvr.modsHub.own.close")} className="grid size-6 shrink-0 place-items-center rounded text-fg-3 hover:text-fg"><X className="size-3.5" /></button>
            </div>
          )}
          {said && <p className="mt-3 text-[12px] text-[#ff9aa4]" dir="auto">{ownError(t, said, [])}</p>}
          <div className={cn("mt-3 rounded-xl border border-dashed px-4 py-4 transition-colors", over ? "border-[var(--dvr-accent)] bg-[rgb(var(--dvr-accent-rgb)/0.08)]" : "border-white/15 bg-black/15")}>
            <div className="flex flex-wrap items-center gap-3">
              <Upload className={cn("size-6 shrink-0", over ? "text-[var(--dvr-accent-text)]" : "text-fg-3")} />
              <div className="min-w-[200px] flex-1">
                <p className="text-[13.5px] font-semibold text-fg">{over ? t("dvr.modsHub.own.dropNow") : t("dvr.modsHub.own.drop")}</p>
                <p className="mt-0.5 text-[12px] text-fg-4">{t("dvr.modsHub.own.kinds")}</p>
                <p className="mt-0.5 text-[12px] text-fg-4">{t("dvr.modsHub.own.cars")}</p>
              </div>
              <div className="flex flex-wrap gap-2">
                <button type="button" onClick={() => void chooseFiles()} className="flex h-9 items-center gap-1.5 rounded-lg border border-white/10 px-3 text-[12.5px] text-fg-2 hover:bg-white/[0.06]"><Files className="size-4" />{t("dvr.modsHub.own.files")}</button>
                <button type="button" onClick={() => void chooseFolder()} className="flex h-9 items-center gap-1.5 rounded-lg border border-white/10 px-3 text-[12.5px] text-fg-2 hover:bg-white/[0.06]"><FolderOpen className="size-4" />{t("dvr.modsHub.own.folder")}</button>
              </div>
            </div>
          </div>
          <form
            className="mt-2.5 flex items-center gap-2"
            onSubmit={(e) => {
              e.preventDefault()
              if (link.trim()) send({ link: link.trim() })
            }}
          >
            <div className="relative min-w-0 flex-1" dir="ltr">
              <GitHubMark className="pointer-events-none absolute start-3 top-1/2 size-4 -translate-y-1/2 text-fg-4" />
              <input type="url" value={link} onChange={(e) => setLink(e.target.value)} placeholder={t("dvr.modsHub.own.linkHint")} aria-label={t("dvr.modsHub.own.link")} spellCheck={false} className="h-9 w-full rounded-lg border border-white/10 bg-[#140d1c] ps-9 pe-3 text-[12.5px] text-fg outline-none placeholder:text-fg-4 focus-visible:border-[var(--dvr-accent)]" />
            </div>
            <button type="submit" disabled={!link.trim()} className="dvr-primary h-9 shrink-0 rounded-lg px-4 text-[12.5px] font-semibold disabled:opacity-40">{t("dvr.modsHub.own.fetch")}</button>
          </form>
          <p className="mt-2 text-[11.5px] text-fg-4">{t("dvr.modsHub.own.safety")}</p>
        </>
      )}
    </section>
  )
}

function OwnCard({ m, state, repo, refresh }: { m: DvrOwnMod; state: DvrLibMod | undefined; repo: string; refresh: () => Promise<void> }) {
  const t = useT()
  const locale = useLocale()
  const [sure, setSure] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const installed = state?.installed ?? null
  const go = (step: DvrLibStep) => {
    setSure(false)
    setError(null)
    if (step === "install") document.getElementById(OWN_PANEL)?.scrollIntoView({ behavior: "smooth", block: "start" })
    void act({ type: "dvr_own_run", repo, id: m.id, step })
      .catch((e) => setError(String(e)))
      .finally(() => {
        void refresh()
        void refreshOwn(repo)
      })
  }
  const added = m.added > 0 ? dayOf(new Date(m.added * 1000).toISOString(), locale) : null
  return (
    <div className="flex flex-col dvr-card p-5">
      <div className="flex items-start gap-3">
        <div className="grid size-10 shrink-0 place-items-center rounded-xl bg-white/[0.05] text-fg-3">{m.link ? <GitHubMark className="size-4" /> : <Puzzle className="size-4" />}</div>
        <div className="min-w-0 flex-1">
          <div className="truncate text-[15px] font-semibold" dir="auto">{m.name}</div>
          <div className="mt-0.5 truncate text-[11.5px] text-fg-4">{m.link ? <bdi dir="ltr">{m.link.replace(/^https:\/\/(www\.)?/, "")}</bdi> : t("dvr.modsHub.own.fromFiles")}</div>
        </div>
        {m.link && (
          <button type="button" onClick={() => openLink(m.link!)} title={t("dvr.modsHub.lib.source")} aria-label={t("dvr.modsHub.lib.source")} className="grid size-6 shrink-0 place-items-center rounded-md text-fg-4 hover:bg-white/[0.07] hover:text-fg"><ExternalLink className="size-3.5" /></button>
        )}
      </div>
      <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
        <span className={CHIP}>{t(`dvr.modsHub.own.kind.${m.kind}`)}</span>
        {m.version && <span className={CHIP} dir="ltr">{m.version}</span>}
        {added && <span className={CHIP}>{t("dvr.modsHub.own.added", { date: added })}</span>}
        {installed?.verified && <span className="inline-flex items-center gap-1 rounded bg-[#35d49a]/10 px-1.5 py-0.5 text-[11px] text-[#8fe9c5]"><ShieldCheck className="size-3" />{t("dvr.modsHub.checked")}</span>}
      </div>
      <div className="mt-3 space-y-2">
        {installed && <p className={cn("flex items-center gap-1.5 text-[12px]", installed.off ? "text-[#f6cf7f]" : "text-[#7ee6bf]")}>{installed.off ? <CirclePause className="size-3.5" /> : <Check className="size-3.5" />}{installed.off ? t("dvr.modsHub.own.offNow") : t("dvr.modsHub.own.onNow")}</p>}
        {error && <p className="text-[12px] text-[#ff9aa4]" dir="auto">{ownError(t, error, [])}</p>}
        {state?.update && <UpdateNotes update={state.update} />}
        <ModControls state={state ?? { installed }} go={go} sure={sure} setSure={setSure} />
      </div>
    </div>
  )
}

function OwnList() {
  const t = useT()
  const { view, repo } = useOwnView()
  const lib = useLibrary()
  const mods = view?.mods ?? []
  if (!repo || mods.length === 0) return null
  return (
    <section className="mb-4">
      <h3 className="mb-2 text-[13px] font-semibold text-fg-2">{t("dvr.modsHub.own.mine")}</h3>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3">
        {mods.map((m) => <OwnCard key={m.id} m={m} state={lib.view?.mods.find((s) => s.id === m.id)} repo={repo} refresh={lib.refresh} />)}
      </div>
    </section>
  )
}

const useTab = create<{ tab: Tab }>(() => ({ tab: "arabic" }))
export const setModsTab = (tab: Tab) => useTab.setState({ tab })

function Installed() {
  const t = useT()
  const { view, repo, refresh } = useInstallView()
  const own = useOwn((s) => (s.repo === repo ? (s.view?.mods.length ?? 0) : 0))
  const hub = useMemo(() => MODS.filter((m) => view?.mods.some((s) => s.id === (m.recipe ?? m.id) && s.installed)), [view])
  const skip = useMemo(() => hub.flatMap((m) => (m.repo ? [repoKey(m.repo)] : [])), [hub])
  return (
    <>
      <MenuKeys />
      <OwnList />
      {hub.length > 0 && (
        <div className="mb-3 grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3">
          {hub.map((m, i) => <ModCard key={m.id} m={m} i={i} state={view?.mods.find((s) => s.id === (m.recipe ?? m.id))} repo={repo} refresh={refresh} />)}
        </div>
      )}
      <Library installedOnly skip={skip} hasHub={hub.length > 0 || own > 0} />
      <ManagedElsewhere groups={view?.managed ?? []} repo={repo} refresh={refresh} />
      <div className="mt-4">
        <ModSettings repo={repo} nameOf={(id) => modName(t, id, id)} />
        <OwnPanel />
      </div>
    </>
  )
}

export function DvrMods() {
  const t = useT()
  const tab = useTab((s) => s.tab)
  const { view, repo, port, refresh } = useInstallView()
  useEffect(() => void loadReleases(), [])
  useEffect(() => {
    if (updatesDue(repo)) void act({ type: "dvr_mod_updates", repo, force: true }).then(() => Promise.all([refresh(), refreshLib(repo)])).catch(() => {})
  }, [repo, refresh])
  const shown = useMemo(() => MODS.filter((m) => m.tab === tab && (!m.closed || view?.mods.some((s) => s.id === (m.recipe ?? m.id) && s.installed))), [tab, view])
  const enmaJob = view?.mods.find((s) => s.id === "enmaArabic")?.job?.state
  const place = PICKS.includes(tab) ? "picks" : (tab as Exclude<(typeof PLACES)[number], "picks">)
  const installedCount = view?.mods.filter((s) => s.installed).length ?? 0
  useEffect(() => {
    if (PICKS.includes(tab)) lastPick = tab
  }, [tab])
  return (
    <div className="p-8">
      <div className="mb-6 flex flex-wrap items-end justify-between gap-3">
        <h1 className="font-display text-[40px] tracking-[-0.02em] font-extrabold leading-none">{t("dvr.nav.mods")}</h1>
        <span className="text-[13px] text-fg-3" dir="auto">{port?.installed ? port.name : t("dvr.modsHub.reason.noPort")}{view?.family && <span className="ms-2" dir="ltr">· {FAMILY_NAMES[view.family]}</span>}</span>
      </div>
      <div className="mb-5 flex flex-wrap gap-1 border-b border-white/[0.07]">
        {PLACES.map((id) => {
          const on = place === id
          const count = id === "installed" ? installedCount : 0
          const Icon = PLACE_ICONS[id]
          return (
            <button key={id} type="button" onClick={() => setModsTab(id === "picks" ? lastPick : id)} aria-pressed={on} className={cn("relative flex h-11 items-center gap-2 px-3 text-[14.5px] font-semibold transition-colors", on ? "text-fg" : "text-fg-3 hover:text-fg-2")}>
              {on && <motion.span layoutId="dvr-mods-tab" transition={{ type: "spring", stiffness: 420, damping: 34 }} className="absolute inset-x-2 -bottom-px h-[2px] rounded-full bg-[var(--dvr-accent)]" />}
              <Icon className={cn("size-[17px] transition-colors", on && "text-[var(--dvr-accent-text)]")} />
              <span className="relative">{t(`dvr.modsHub.tabs.${id}`)}</span>
              {count > 0 && <span className="rounded-full bg-white/[0.09] px-2 py-0.5 text-[11.5px] tabular-nums text-fg-2">{count}</span>}
            </button>
          )
        })}
      </div>
      {place === "picks" && (
        <div className="mb-5 flex flex-wrap gap-1.5">
          {PICKS.map((id) => {
            const Icon = PICK_ICONS[id] ?? Puzzle
            return <button key={id} type="button" aria-pressed={tab === id} onClick={() => setModsTab(id)} className={cn("flex h-9 items-center gap-2 rounded-full px-4 text-[13px] transition-colors", tab === id ? "bg-[var(--dvr-accent)] font-semibold text-[var(--dvr-on-accent)]" : "bg-white/[0.05] text-fg-2 hover:bg-white/[0.1] hover:text-fg")}><Icon className="size-4" />{t(`dvr.modsHub.tabs.${id}`)}</button>
          })}
        </div>
      )}
      <AnimatePresence mode="wait">
        <motion.div key={tab} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.15 }}>
          {tab === "installed" ? (
            <Installed />
          ) : tab === "manager" ? (
            <div className="overflow-hidden rounded-[20px] border border-white/[0.08]"><ModsView /></div>
          ) : tab === "library" ? (
            <Library />
          ) : (
            <>
              {tab === "online" && <PlayTogether />}
              {tab === "menus" && <MenuKeys />}
              <ManagedElsewhere groups={view?.managed ?? []} repo={repo} refresh={refresh} />
              <div className={cn("grid grid-cols-[repeat(auto-fill,minmax(310px,1fr))] gap-4", tab === "cars" && "items-start")}>
                {tab === "graphics" && <LookForYourPc />}
                {tab === "graphics" && <Reshade />}
                {tab === "arabic" && port?.installed && repo && (
                  <TranslationCard
                    key={repo}
                    p={port}
                    className="row-span-2"
                    enmaBusy={enmaJob === "running"}
                    watch={`${!!view?.arabic?.translated}:${enmaJob ?? ""}`}
                    onRemoveEnma={() => void run({ type: "dvr_arabic", step: "remove", repo }).then(() => refresh())}
                  />
                )}
                {shown.map((m, i) => <ModCard key={m.id} m={m} i={i} state={view?.mods.find((s) => s.id === (m.recipe ?? m.id))} repo={repo} refresh={refresh} />)}
              </div>
            </>
          )}
        </motion.div>
      </AnimatePresence>
    </div>
  )
}
