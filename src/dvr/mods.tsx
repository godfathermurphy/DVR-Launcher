import { useEffect, useMemo, useState } from "react"
import { create } from "zustand"
import { AnimatePresence, motion } from "motion/react"
import { BookOpen, Check, Download, ExternalLink, Gamepad2, Globe, Languages, LayoutGrid, Loader2, Palette, Play, Puzzle, RefreshCw, ShieldCheck, Sparkles, Star, Trash2, Wrench } from "lucide-react"
import { ModsView } from "@/features/library/mods-view"
import { useT } from "@/i18n"
import { act, inTauri, openUrl } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { DvrFamily, DvrModState, DvrModsView, ReshadeLook } from "@/lib/types"
import { BrandMark, GitHubMark, isGitHub } from "./brands"
import { cn } from "@/lib/utils"
import { usePlayed } from "./parts"

type Tab = "arabic" | "menus" | "graphics" | "story" | "tools" | "online" | "manager" | "library"
type DescKey = "tetn5" | "muarrab" | "kerosene" | "menyoo" | "worldsmith" | "achievements" | "larpTrainer" | "hdrLarp" | "controllerIcons" | "protagonistSwap" | "modmee" | "openInteriors" | "vise" | "mfgUnlocker" | "sixm" | "coop4" | "gotTwoApples"

interface Mod {
  id: DescKey
  tab: Exclude<Tab, "manager">
  repo?: string
  url: string
  by: string
  licence: string | null
  stars: number | null
  features?: number
}

const gh = (repo: string) => `https://github.com/${repo}`

const MODS: Mod[] = [
  { id: "tetn5", tab: "arabic", repo: "Tetn5/GTA6-Arabic", url: gh("Tetn5/GTA6-Arabic"), by: "Tetn5", licence: null, stars: 3, features: 3 },
  { id: "muarrab", tab: "arabic", url: "https://muarrab.com/patches/grand-theft-auto-vi/", by: "Muarrab", licence: null, stars: null, features: 2 },
  { id: "kerosene", tab: "menus", repo: "ACDevkit/Kerosene", url: gh("ACDevkit/Kerosene"), by: "ACDevkit", licence: "MIT", stars: 387, features: 4 },
  { id: "worldsmith", tab: "menus", repo: "git.gtahub.st/WorldSmith/WorldSmithTrainerVI", url: "https://git.gtahub.st/WorldSmith/WorldSmithTrainerVI", by: "WorldSmith", licence: "GPL-3.0", stars: 9, features: 3 },
  { id: "menyoo", tab: "menus", repo: "joeplenty/menyoo-dx12", url: gh("joeplenty/menyoo-dx12"), by: "joeplenty", licence: "Custom", stars: 309, features: 3 },
  { id: "larpTrainer", tab: "menus", repo: "Yoshi-233/larp-trainer", url: gh("Yoshi-233/larp-trainer"), by: "Yoshi-233", licence: "GPL-3.0", stars: 7, features: 3 },
  { id: "mfgUnlocker", tab: "graphics", repo: "dashdogy/MFG-Unlocker", url: gh("dashdogy/MFG-Unlocker"), by: "dashdogy", licence: "MIT", stars: 3452, features: 3 },
  { id: "hdrLarp", tab: "graphics", repo: "sov87/hdr-larp", url: gh("sov87/hdr-larp"), by: "sov87", licence: "GPL-3.0", stars: 21, features: 3 },
  { id: "controllerIcons", tab: "graphics", repo: "thyaguster/gta-vi-controller-icons-mod", url: gh("thyaguster/gta-vi-controller-icons-mod"), by: "thyaguster", licence: "MIT", stars: 10, features: 3 },
  { id: "achievements", tab: "story", repo: "Sumo1433/SumoNoir-Achievements", url: gh("Sumo1433/SumoNoir-Achievements"), by: "Sumo1433", licence: null, stars: 13, features: 3 },
  { id: "protagonistSwap", tab: "story", repo: "Sweet-Victory/protagonist-swap-mod", url: gh("Sweet-Victory/protagonist-swap-mod"), by: "Sweet-Victory", licence: "GPL-3.0", stars: 104, features: 3 },
  { id: "modmee", tab: "story", repo: "Modmee/modmee-character-editor", url: gh("Modmee/modmee-character-editor"), by: "Modmee", licence: "GPL-3.0", stars: 47, features: 3 },
  { id: "openInteriors", tab: "story", repo: "AvixWinner/open-all-interiors", url: gh("AvixWinner/open-all-interiors"), by: "AvixWinner", licence: "GPL-3.0", stars: 16, features: 2 },
  { id: "vise", tab: "tools", repo: "letilav0/VISE", url: gh("letilav0/VISE"), by: "letilav0", licence: "MIT", stars: 164, features: 3 },
  { id: "coop4", tab: "online", repo: "vyksav/4PlayersCoop", url: gh("vyksav/4PlayersCoop"), by: "vyksav", licence: "GPL-3.0", stars: 69 },
  { id: "sixm", tab: "online", repo: "DerpyLeader/SixM", url: gh("DerpyLeader/SixM"), by: "DerpyLeader", licence: "MIT", stars: 35 },
  { id: "gotTwoApples", tab: "online", repo: "TideOPL/GotTwoApples", url: gh("TideOPL/GotTwoApples"), by: "TideOPL", licence: "GPL-3.0", stars: 18 },
]

const TABS: { id: Tab; icon: typeof Puzzle }[] = [
  { id: "arabic", icon: Languages },
  { id: "menus", icon: LayoutGrid },
  { id: "graphics", icon: Palette },
  { id: "story", icon: Sparkles },
  { id: "tools", icon: Wrench },
  { id: "online", icon: Globe },
  { id: "manager", icon: Gamepad2 },
  { id: "library", icon: BookOpen },
]

interface CatalogMod { id: string; name: string; summary: string; category: string; kind: string; version: string | null; license: string | null; repo: string; trust: string; checked: boolean }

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

const TRUST_TONE: Record<string, string> = { A: "bg-[#35d49a]/15 text-[#8fe9c5]", B: "bg-[#5fb4ff]/15 text-[#a9d6ff]", C: "bg-[#f2b33d]/15 text-[#f6cf7f]", D: "bg-[#ff6b7a]/15 text-[#ffb3bb]" }

function Library() {
  const t = useT()
  const { list, failed } = useCatalog()
  useEffect(() => void loadCatalog(), [])
  if (failed && !list) return <p className="py-10 text-center text-[13px] text-fg-3">{t("dvr.modsHub.library.failed")}</p>
  if (!list) return <p className="py-10 text-center text-[13px] text-fg-3">{t("dvr.modsHub.library.loading")}</p>
  return (
    <>
      <p className="mb-4 max-w-[760px] text-[13px] leading-relaxed text-fg-3">{t("dvr.modsHub.library.lead", { count: list.length })}</p>
      <div className="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3">
        {list.map((m) => (
          <div key={m.id} className="flex flex-col rounded-2xl border border-white/[0.07] bg-white/[0.025] p-4">
            <div className="flex items-start gap-3">
              <div className="min-w-0 flex-1">
                <div className="truncate text-[15px] font-semibold" dir="ltr">{m.name}</div>
                <div className="mt-0.5 truncate text-[11.5px] text-fg-4" dir="ltr">{m.repo.replace(/^https:\/\/(www\.)?github\.com\//, "")}</div>
              </div>
              <span className={cn("shrink-0 rounded-md px-1.5 py-0.5 text-[11px] font-bold", TRUST_TONE[m.trust] ?? TRUST_TONE.D)} title={t("dvr.modsHub.library.trustHint")}>{t("dvr.modsHub.library.trust", { grade: m.trust })}</span>
            </div>
            <p className="mt-2.5 line-clamp-3 flex-1 text-[12.5px] leading-relaxed text-fg-2" dir="auto">{m.summary}</p>
            <div className="mt-3 flex flex-wrap items-center gap-1.5 text-[11px] text-fg-3">
              {m.version && <span className="rounded bg-white/[0.06] px-1.5 py-0.5" dir="ltr">{m.version}</span>}
              {m.license && <span className="rounded bg-white/[0.06] px-1.5 py-0.5" dir="ltr">{m.license}</span>}
              {m.checked && <span className="inline-flex items-center gap-1 rounded bg-[#35d49a]/10 px-1.5 py-0.5 text-[#8fe9c5]"><ShieldCheck className="size-3" />{t("dvr.modsHub.library.checked")}</span>}
            </div>
            <button type="button" onClick={() => void openUrl(m.repo)} className="mt-3 flex h-9 items-center justify-center gap-2 rounded-xl border border-white/10 text-[13px] font-semibold text-fg transition hover:bg-white/[0.07]">
              {isGitHub(m.repo) ? <GitHubMark className="size-4" /> : <ExternalLink className="size-4" />}
              {isGitHub(m.repo) ? "GitHub" : t("dvr.modsHub.open")}
            </button>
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
  const repos = MODS.flatMap((m) => (m.repo ? [m.repo] : []))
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
    if (view.mods.some((m) => m.job?.state === "running")) timer = setTimeout(() => void refreshInstall(repo, nvidia), 1500)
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
  victory: "VIctory · FoxHound",
  darner: "Darner",
}

function Avatar({ owner }: { owner: string }) {
  const [ok, setOk] = useState(false)
  const [gone, setGone] = useState(false)
  if (gone || !/^[\w.-]+$/.test(owner)) return <div className="grid size-11 place-items-center rounded-xl bg-[var(--dvr-accent-soft)]"><Puzzle className="size-5 text-[var(--dvr-accent-text)]" /></div>
  return <img src={`https://github.com/${owner}.png?size=88`} alt="" onLoad={() => setOk(true)} onError={() => setGone(true)} className={cn("size-11 rounded-xl border border-white/10 transition-opacity", ok ? "opacity-100" : "opacity-0")} />
}

function errorText(t: ReturnType<typeof useT>, error: string) {
  if (error.startsWith("conflict:")) return t("dvr.modsHub.err.conflict", { file: error.split(":")[1] ?? "" })
  if (error.startsWith("needs:")) return t("dvr.modsHub.err.needs", { name: MODS.some((m) => m.id === error.slice(6)) ? t(`dvr.modsHub.names.${error.slice(6) as DescKey}`) : error.slice(6) })
  if (error.startsWith("needed-by:")) return t("dvr.modsHub.err.neededBy", { name: MODS.some((m) => m.id === error.slice(10)) ? t(`dvr.modsHub.names.${error.slice(10) as DescKey}`) : error.slice(10) })
  return error
}

function InstallBar({ m, state, repo, latest, refresh }: { m: Mod; state: DvrModState; repo: string | null; latest: string | null; refresh: () => Promise<void> }) {
  const t = useT()
  const portName = usePlayed()?.name ?? ""
  const busy = state.job?.state === "running"
  const failed = state.job?.state === "failed" ? state.job.error : null
  const installed = state.installed
  const found = installed?.tag === "found"
  const outdated = !!installed && !!latest && installed.tag !== latest
  const go = (remove = false) => {
    if (!repo) return
    void run({ type: "dvr_mod_run", id: m.id, repo, remove }).then(() => refresh())
  }
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const reason = !windows ? t("dvr.modsHub.reason.windows") : !repo ? t("dvr.modsHub.reason.noPort") : state.nvidia_only ? t("dvr.modsHub.reason.nvidia") : t("dvr.modsHub.reason.family", { port: portName })
  return (
    <div className="space-y-2">
      <div className="flex flex-wrap gap-1">
        {state.families.map((f) => (
          <span key={f} className="rounded-md bg-white/[0.06] px-1.5 py-0.5 text-[10.5px] text-fg-2" dir="ltr">{FAMILY_NAMES[f]}</span>
        ))}
        {state.nvidia_only && <span className="inline-flex h-5 items-center rounded-md bg-[#76b900]/12 px-1.5 text-[12px]"><BrandMark brand="nvidia" /></span>}
      </div>
      {installed && (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[12px]">
          <span className="inline-flex items-center gap-1 text-[#7ee6bf]"><Check className="size-3.5" />{found ? t("dvr.modsHub.foundOn", { port: portName }) : t("dvr.modsHub.installedOn", { tag: installed.tag, port: portName })}</span>
          {installed.verified && <span className="inline-flex items-center gap-1 text-[#7ee6bf]"><ShieldCheck className="size-3.5" />{t("dvr.modsHub.checked")}</span>}
          {outdated && !found && <span className="text-[var(--dvr-accent-text)]">{t("dvr.modsHub.newer", { tag: latest! })}</span>}
        </div>
      )}
      {failed && <p className="text-[12px] text-[#ff9aa4]" dir="auto">{errorText(t, failed)}</p>}
      {!state.fits && !installed && <p className="text-[12px] text-[#f6cf7f]">{reason}</p>}
      <div className="flex gap-2">
        {busy ? (
          <span className="flex h-10 flex-1 items-center justify-center gap-2 rounded-xl bg-white/[0.06] text-[13px] text-fg-2"><Loader2 className="size-4 animate-spin" />{t("dvr.modsHub.working")}</span>
        ) : installed ? (
          <>
            {state.tool ? (
              <button type="button" onClick={() => repo && void run({ type: "dvr_mod_open", id: m.id, repo })} className="dvr-primary flex h-10 flex-1 items-center justify-center gap-2 rounded-xl text-[13.5px] font-semibold"><Play className="size-4" />{t("dvr.modsHub.openTool")}</button>
            ) : outdated ? (
              <button type="button" onClick={() => go()} className="dvr-primary flex h-10 flex-1 items-center justify-center gap-2 rounded-xl text-[13.5px] font-semibold"><RefreshCw className="size-4" />{t("dvr.modsHub.update")}</button>
            ) : (
              <span className="flex h-10 flex-1 items-center justify-center gap-2 rounded-xl border border-[#35d49a]/30 text-[13px] text-[#7ee6bf]"><Check className="size-4" />{t("dvr.modsHub.upToDate")}</span>
            )}
            <button type="button" onClick={() => go(true)} aria-label={t("dvr.modsHub.remove")} className="grid size-10 place-items-center rounded-xl border border-white/10 text-fg-2 hover:bg-white/[0.06] hover:text-[#ff9aa4]"><Trash2 className="size-4" /></button>
          </>
        ) : (
          <button type="button" disabled={!state.fits} onClick={() => go()} className="dvr-primary flex h-10 flex-1 items-center justify-center gap-2 rounded-xl text-[13.5px] font-semibold disabled:opacity-40">
            <Download className="size-4" />{state.tool ? t("dvr.modsHub.getTool") : t("dvr.modsHub.install")}
          </button>
        )}
        <button type="button" onClick={() => void openUrl(m.url)} aria-label={t("dvr.modsHub.open")} className="grid size-10 place-items-center rounded-xl border border-white/10 text-fg-2 hover:bg-white/[0.06]"><ExternalLink className="size-4" /></button>
      </div>
    </div>
  )
}

function ModCard({ m, i, state, repo, refresh }: { m: Mod; i: number; state: DvrModState | undefined; repo: string | null; refresh: () => Promise<void> }) {
  const t = useT()
  const list = useReleases((s) => s.list)
  const release = m.repo ? list?.find((r) => r.repo.toLowerCase() === m.repo!.toLowerCase()) : undefined
  const soon = m.tab === "online"
  const owner = m.repo ? (m.repo.split("/").at(-2) ?? m.by) : m.by
  return (
    <motion.article
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ delay: i * 0.04 }}
      className="group relative flex flex-col rounded-2xl bg-white/[0.035] p-4 transition hover:bg-white/[0.055]"
    >
      <div className="relative flex items-start gap-3">
        <Avatar owner={owner} />
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <h3 className="truncate font-display text-[16px] font-bold rtl:text-right" dir="ltr">{t(`dvr.modsHub.names.${m.id}`)}</h3>
            {soon && <span className="shrink-0 rounded-md bg-[#f2b33d]/15 px-1.5 py-0.5 text-[10.5px] text-[#f6cf7f]">{t("dvr.modsHub.soon")}</span>}
          </div>
          <div className="truncate text-[12px] text-fg-3 rtl:text-right" dir="ltr">{m.by}</div>
        </div>
        {m.stars != null && <span className="inline-flex shrink-0 items-center gap-1 text-[12px] text-fg-2" dir="ltr"><Star className="size-3.5 text-[var(--dvr-accent-text)]" />{m.stars}</span>}
      </div>
      <p className="relative mt-3 text-[13px] text-fg-2">{t(`dvr.modsHub.desc.${m.id}`)}</p>
      <div className="relative mt-2 flex flex-1 flex-wrap items-start gap-x-2 gap-y-1 text-[11.5px] text-fg-3 rtl:justify-end" dir="ltr">
        {m.repo && list === null && <Loader2 className="size-3 animate-spin" />}
        {release && <span>{release.tag}</span>}
        {release && <span>·</span>}
        <span className={m.licence ? "" : "text-[#f6cf7f]"}>{m.licence ?? t("dvr.modsHub.noLicence")}</span>
        {release?.digest && <ShieldCheck className="size-3.5 text-[#7ee6bf]" aria-label={t("dvr.modsHub.verified")} />}
      </div>
      <div className="relative mt-4">
        {state ? (
          <InstallBar m={m} state={state} repo={repo} latest={release?.tag ?? null} refresh={refresh} />
        ) : (
          <button type="button" onClick={() => void openUrl(release?.url ?? m.url)} className={cn("flex h-10 w-full items-center justify-center gap-2 rounded-xl text-[13.5px] font-semibold transition", soon ? "border border-white/10 text-fg-2 hover:bg-white/[0.06]" : "dvr-primary")}>
            <ExternalLink className="size-4" />{soon ? t("dvr.modsHub.open") : t("dvr.modsHub.external")}
          </button>
        )}
      </div>
    </motion.article>
  )
}

const LOOKS: ReshadeLook[] = ["none", "sharp", "vivid", "cinematic", "own"]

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
          {r?.error && <p className="mt-1 text-[12px] text-[#ff9aa4]" dir="auto">{r.error}</p>}
        </div>
        {p && r && (r.busy || r.waiting ? (
          <span className="inline-flex items-center gap-2 text-[13px] text-[var(--dvr-accent-text)]"><Loader2 className="size-4 animate-spin" />{r.busy ?? t("dvr.modsHub.reshade.working")}</span>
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
    </section>
  )
}

const useTab = create<{ tab: Tab }>(() => ({ tab: "arabic" }))
export const setModsTab = (tab: Tab) => useTab.setState({ tab })

export function DvrMods() {
  const t = useT()
  const tab = useTab((s) => s.tab)
  const { view, repo, port, refresh } = useInstallView()
  useEffect(() => void loadReleases(), [])
  const shown = useMemo(() => MODS.filter((m) => m.tab === tab), [tab])
  return (
    <div className="p-5">
      <div className="mb-5 flex flex-wrap items-end justify-between gap-3">
        <h1 className="font-display text-[34px] font-extrabold leading-none">{t("dvr.nav.mods")}</h1>
        <span className="text-[13px] text-fg-3" dir="auto">{port?.installed ? port.name : t("dvr.modsHub.reason.noPort")}{view?.family && <span className="ms-2" dir="ltr">· {FAMILY_NAMES[view.family]}</span>}</span>
      </div>
      <div className="mb-5 flex flex-wrap gap-1 border-b border-white/[0.07]">
        {TABS.map(({ id, icon: Icon }) => (
          <button key={id} type="button" onClick={() => setModsTab(id)} aria-pressed={tab === id} className={cn("relative flex h-11 items-center gap-2 px-3.5 text-[13.5px] transition-colors", tab === id ? "text-fg" : "text-fg-3 hover:text-fg-2")}>
            {tab === id && <motion.span layoutId="dvr-mods-tab" transition={{ type: "spring", stiffness: 420, damping: 34 }} className="absolute inset-x-2 -bottom-px h-[2px] rounded-full bg-[var(--dvr-accent)]" />}
            <Icon className="relative size-4" />
            <span className="relative">{t(`dvr.modsHub.tabs.${id}`)}</span>
          </button>
        ))}
      </div>
      <AnimatePresence mode="wait">
        <motion.div key={tab} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.15 }}>
          {tab === "manager" ? (
            <div className="overflow-hidden rounded-[20px] border border-white/[0.08]"><ModsView /></div>
          ) : tab === "library" ? (
            <Library />
          ) : (
            <>
              {tab === "online" && <p className="mb-4 text-[13px] text-fg-3">{t("dvr.modsHub.soonLead")}</p>}
              <div className="grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3">
                {tab === "graphics" && <Reshade />}
                {shown.map((m, i) => <ModCard key={m.id} m={m} i={i} state={view?.mods.find((s) => s.id === m.id)} repo={repo} refresh={refresh} />)}
              </div>
            </>
          )}
        </motion.div>
      </AnimatePresence>
    </div>
  )
}
