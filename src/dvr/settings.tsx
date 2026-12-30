import { type ReactNode, useEffect, useState } from "react"
import { AnimatePresence, motion } from "motion/react"
import { Check, ExternalLink, FolderOpen, Globe, Heart, Info, Languages, Loader2, Palette, Play, RefreshCw, ScrollText, Search, Settings2, SlidersHorizontal, Sparkles } from "lucide-react"
import { SettingsView } from "@/features/settings/settings-view"
import { type SectionId, useSettingsSection, useSettingsSections } from "@/features/settings/sections"
import { LOCALE_NAMES, LOCALES } from "@/i18n/locales"
import { useT } from "@/i18n"
import { openLink, pickFolder } from "@/lib/api"
import { validProxy } from "@/lib/proxy"
import { PRESETS, presetId, setTheme, useLook } from "@/lib/theme"
import { run, useStore } from "@/lib/store"
import { Select } from "./parts"
import { DISCORD_INVITE, DiscordMark } from "./brands"
import { cn } from "@/lib/utils"
import type { DvrScreen } from "./shell"
import { DvrReleases } from "./releases"
import { openWelcome } from "./welcome"
import { PortSpace } from "./port-space"
import { DvrNeon } from "@/components/fx/dvr-neon"
import { BranchedMenu } from "@/components/ui/branched-menu"
import { DiscordPreview } from "./discord-preview"

type Tab = "general" | "look" | "play" | "folders" | "network" | "releases" | "advanced" | "about"

let pendingTab: Tab | null = null

export function openFoldersLater() {
  pendingTab = "folders"
}

const ICONS: Record<Tab, typeof Info> = {
  general: Settings2,
  look: Palette,
  play: Play,
  folders: FolderOpen,
  network: Globe,
  releases: ScrollText,
  advanced: SlidersHorizontal,
  about: Info,
}

const GROUPS: { id: "basics" | "storage" | "more"; tabs: Tab[] }[] = [
  { id: "basics", tabs: ["general", "look", "play"] },
  { id: "storage", tabs: ["folders", "network"] },
  { id: "more", tabs: ["releases", "advanced", "about"] },
]

export function Toggle({ on, onChange, label }: { on: boolean; onChange: (v: boolean) => void; label: string }) {
  return (
    <button type="button" role="switch" aria-checked={on} aria-label={label} onClick={() => onChange(!on)} className={cn("relative h-7 w-12 shrink-0 rounded-full border transition-colors", on ? "border-[var(--dvr-accent)] bg-[var(--dvr-accent)]" : "border-white/15 bg-white/[0.08]")}>
      <motion.span layout transition={{ type: "spring", stiffness: 600, damping: 36 }} className={cn("absolute top-[3px] size-5 rounded-full bg-white shadow", on ? "end-[3px]" : "start-[3px]")} />
    </button>
  )
}

function Row({ label, hint, children }: { label: ReactNode; hint?: ReactNode; children?: ReactNode }) {
  return (
    <div className="flex items-center gap-4 border-b border-white/[0.06] py-3.5 last:border-0">
      <div className="min-w-0 flex-1">
        <div className="text-[14px] font-medium">{label}</div>
        {hint && <div className="mt-0.5 text-[12.5px] leading-relaxed text-fg-3">{hint}</div>}
      </div>
      {children && <div className="flex shrink-0 items-center gap-2">{children}</div>}
    </div>
  )
}

function Block({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="dvr-card px-6 py-2">
      {title && <h3 className="pt-3 text-[12px] font-semibold text-[var(--dvr-accent-text)]">{title}</h3>}
      {children}
    </section>
  )
}

const btn = "inline-flex h-9 items-center gap-1.5 rounded-xl border border-white/10 px-3 text-[13px] transition hover:bg-white/[0.07] disabled:opacity-50"
const primary = "inline-flex h-9 items-center gap-1.5 rounded-xl dvr-primary px-3.5 text-[13px] font-semibold text-[var(--dvr-on-accent)] hover:brightness-110 disabled:opacity-50"

function General() {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const screenshot = useStore((s) => s.screenshot)
  const setScreenshot = useStore((s) => s.setScreenshot)
  const s = snap.settings
  const u = snap.updater
  const busy = snap.job.running || snap.active_builds > 0
  const state = { available: t("dvr.set.available", { tag: u.tag ?? "" }), downloaded: t("dvr.set.downloaded"), checking: t("dvr.set.checking"), downloading: t("dvr.set.downloading"), failed: t("dvr.set.failed") } as Record<string, string>
  return (
    <div className="space-y-3">
      <Block>
        <Row label={<span className="inline-flex items-center gap-2"><Languages className="size-4 text-[var(--dvr-accent-text)]" />{t("dvr.set.language")}</span>}>
          <Select value={s.language ?? ""} onChange={(e) => void run({ type: "set_language", language: e.target.value || null })} aria-label={t("dvr.set.language")} className="min-w-[180px]">
            <option value="">{t("dvr.set.system")}</option>
            {LOCALES.map((l) => <option key={l} value={l} lang={l}>{LOCALE_NAMES[l]}</option>)}
          </Select>
        </Row>
      </Block>
      <Block title={t("dvr.set.launcher")}>
        <Row label={state[u.state] ?? t("dvr.set.current")} hint={t("dvr.set.version", { version: snap.version })}>
          {(u.state === "checking" || u.state === "downloading") && <Loader2 className="size-4 animate-spin text-[var(--dvr-accent-text)]" />}
          {u.state === "available" && <button type="button" className={primary} disabled={busy} onClick={() => void run({ type: "update_now" })}>{t("dvr.set.install")}</button>}
          {u.state === "downloaded" && <button type="button" className={primary} disabled={busy} onClick={() => void run({ type: "update_now" })}>{t("dvr.set.restart")}</button>}
          {!["available", "downloaded", "checking", "downloading"].includes(u.state) && <button type="button" className={btn} onClick={() => void run({ type: "check_update" })}><RefreshCw className="size-3.5" />{t("dvr.set.check")}</button>}
          <button type="button" className={btn} onClick={() => openLink(u.releases)}><ExternalLink className="size-3.5" />{t("dvr.set.notes")}</button>
        </Row>
        <Row label={t("dvr.set.warnUpdate")}>
          <Toggle on={!s.skip_update_warning} onChange={(show) => void run({ type: "set_update_warning", show })} label={t("dvr.set.warnUpdate")} />
        </Row>
        <Row label={t("dvr.set.welcome")}>
          <button type="button" className={btn} onClick={openWelcome}><Sparkles className="size-3.5" />{t("dvr.set.welcomeOpen")}</button>
        </Row>
      </Block>
      <Block title={t("dvr.set.privacy")}>
        <Row label={t("dvr.set.screenshot")} hint={t("dvr.set.screenshotHint")}>
          <Toggle on={screenshot} onChange={setScreenshot} label={t("dvr.set.screenshot")} />
        </Row>
        {snap.brand.discord && (
          <Row label={t("dvr.set.discord")}>
            <Toggle on={s.discord_presence ?? false} onChange={(value) => void run({ type: "set_discord_presence", value })} label={t("dvr.set.discord")} />
          </Row>
        )}
        {snap.brand.discord && (s.discord_presence ?? false) && (
          <>
            <Row label={t("dvr.set.discordShow")}>
              <Select value={s.discord_show ?? "full"} onChange={(e) => void run({ type: "set_discord_show", show: e.target.value })} aria-label={t("dvr.set.discordShow")} className="min-w-[200px]">
                <option value="full">{t("dvr.set.discordFull")}</option>
                <option value="port">{t("dvr.set.discordPort")}</option>
                <option value="game">{t("dvr.set.discordGame")}</option>
                <option value="launcher">{t("dvr.set.discordLauncher")}</option>
              </Select>
            </Row>
            <DiscordPreview show={s.discord_show ?? "full"} />
          </>
        )}
      </Block>
    </div>
  )
}

function Look() {
  const t = useT()
  const look = useLook()
  return (
    <div className="space-y-3">
      <div className="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-2.5">
        {PRESETS.map((p) => {
          const on = look.id === presetId(p.id) || (p.id === "dvr" && look.id === "dark")
          return (
            <button key={p.id} type="button" onClick={() => setTheme(presetId(p.id))} aria-pressed={on} className={cn("group relative overflow-hidden rounded-2xl border p-3 text-start transition", on ? "border-white/40" : "border-white/[0.08] hover:border-white/25")} style={{ background: `radial-gradient(120% 120% at 100% 0%, ${p.accent}55, transparent 60%), ${p.ground}` }}>
              <div className="flex gap-1.5">
                <span className="size-6 rounded-full" style={{ background: p.accent }} />
                <span className="size-6 rounded-full" style={{ background: p.accent2 }} />
              </div>
              <div className="mt-3 text-[13px] font-semibold text-white">{t(`dvr.theme.names.${p.id}` as "dvr.theme.names.dvr")}</div>
              {on && <span className="absolute end-2.5 top-2.5 grid size-6 place-items-center rounded-full bg-white text-black"><Check className="size-3.5" /></span>}
              <div className="mt-2 h-1.5 rounded-full" style={{ background: `linear-gradient(90deg, ${p.accent}, ${p.accent2})` }} />
            </button>
          )
        })}
      </div>
    </div>
  )
}

function PlayTab() {
  const t = useT()
  const s = useStore((x) => x.snap!.settings)
  const windows = useStore((x) => x.snap!.brand.platform === "windows")
  const selfUpdate = useStore((x) => x.snap?.updater.self_update ?? false)
  const [args, setArgs] = useState(s.launch_args)
  useEffect(() => setArgs(s.launch_args), [s.launch_args])
  const set = (patch: Parameters<typeof patchOf>[0]) => void run({ type: "set_settings", patch })
  return (
    <div className="space-y-3">
      <Block>
        <Row label={t("dvr.set.playOnOpen")}><Toggle on={s.play_on_open} onChange={(v) => set({ play_on_open: v })} label={t("dvr.set.playOnOpen")} /></Row>
        {windows && <Row label={t("dvr.set.ingameBar")} hint={t("dvr.set.ingameBarHint")}><Toggle on={s.ingame_bar} onChange={(v) => set({ ingame_bar: v })} label={t("dvr.set.ingameBar")} /></Row>}
        {windows && <Row label={t("dvr.set.startHold")} hint={t("dvr.set.startHoldHint")}><Toggle on={s.start_hold} onChange={(v) => set({ start_hold: v })} label={t("dvr.set.startHold")} /></Row>}
        {windows && <Row label={t("dvr.set.playMode")} hint={t("dvr.set.playModeHint")}><Toggle on={s.play_mode ?? true} onChange={(v) => set({ play_mode: v })} label={t("dvr.set.playMode")} /></Row>}
        <Row label={t("dvr.set.keepInTray")} hint={t("dvr.set.keepInTrayHint")}><Toggle on={!s.quit_on_close} onChange={(v) => set({ quit_on_close: !v })} label={t("dvr.set.keepInTray")} /></Row>
        {selfUpdate && <Row label={t("dvr.set.autoUpdate")} hint={t("dvr.set.autoUpdateHint")}><Toggle on={!s.manual_updates} onChange={(v) => set({ manual_updates: !v })} label={t("dvr.set.autoUpdate")} /></Row>}
        {windows && (
          <Row label={t("dvr.set.quit")} hint={t("dvr.set.quitHint")}>
            <Select value={s.quit_hotkey} onChange={(e) => set({ quit_hotkey: e.target.value })} aria-label={t("dvr.set.quit")} className="min-w-[150px]" dir="ltr">
              <option value="Alt+F4">{"Alt+F4"}</option>
              <option value="Ctrl+Shift+Q">{"Ctrl+Shift+Q"}</option>
              <option value="off">{t("dvr.set.quitOff")}</option>
            </Select>
          </Row>
        )}
      </Block>
      <Block>
        <Row label={t("dvr.set.readyBuilds")} hint={t("dvr.set.readyBuildsHint")}><Toggle on={!s.build_from_source} onChange={(v) => set({ build_from_source: !v })} label={t("dvr.set.readyBuilds")} /></Row>
        <Row label={t("dvr.set.fastShaders")} hint={t("dvr.set.fastShadersHint")}><Toggle on={s.fast_shaders} onChange={(v) => set({ fast_shaders: v })} label={t("dvr.set.fastShaders")} /></Row>
        <Row label={t("dvr.set.readAhead")} hint={t("dvr.set.readAheadHint")}><Toggle on={s.read_ahead ?? true} onChange={(v) => set({ read_ahead: v })} label={t("dvr.set.readAhead")} /></Row>
        <Row label={t("dvr.set.prepareAfterUpdate")} hint={t("dvr.set.prepareAfterUpdateHint")}><Toggle on={!!s.prepare_after_update} onChange={(v) => set({ prepare_after_update: v })} label={t("dvr.set.prepareAfterUpdate")} /></Row>
        {s.team_reports && <Row label={t("dvr.set.shareReports")} hint={t("dvr.set.shareReportsHint")}><Toggle on={!!s.share_reports} onChange={(v) => set({ share_reports: v })} label={t("dvr.set.shareReports")} /></Row>}
        <Row label={t("dvr.set.warm")} hint={t("dvr.set.warmHint")}><Toggle on={s.warm_before_play} onChange={(v) => set({ warm_before_play: v })} label={t("dvr.set.warm")} /></Row>
        <Row label={t("dvr.set.pipelines")} hint={t("dvr.set.pipelinesHint")}><Toggle on={s.warm_pipelines} onChange={(v) => set({ warm_pipelines: v })} label={t("dvr.set.pipelines")} /></Row>
        <div className="py-3.5">
          <div className="text-[14px] font-medium">{t("dvr.set.args")}</div>
          <input dir="ltr" value={args} onChange={(e) => setArgs(e.target.value)} onBlur={() => args !== s.launch_args && set({ launch_args: args })} aria-label={t("dvr.set.args")} className="mt-2 h-10 w-full rounded-xl border border-white/10 bg-black/20 px-3 font-mono text-[13px] outline-none focus:border-[rgb(var(--dvr-accent-rgb)/0.60)]" />
        </div>
      </Block>
    </div>
  )
}

function patchOf(patch: Partial<{ warm_before_play: boolean; fast_shaders: boolean; read_ahead: boolean; prepare_after_update: boolean; share_reports: boolean; build_from_source: boolean; play_on_open: boolean; ingame_bar: boolean; start_hold: boolean; play_mode: boolean; quit_on_close: boolean; manual_updates: boolean; quit_hotkey: string; warm_pipelines: boolean; launch_args: string }>) {
  return patch
}

function Path({ value }: { value: string }) {
  const screenshot = useStore((s) => s.screenshot)
  if (screenshot || !value) return null
  return <span className="mt-1 block truncate font-mono text-[11.5px] text-fg-4" dir="ltr">{value}</span>
}

function Folders({ onScreen }: { onScreen: (s: DvrScreen) => void }) {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const s = snap.settings
  const busy = snap.job.running || snap.active_builds > 0
  return (
    <div className="space-y-3">
      <Block>
        <Row label={t("dvr.set.game")} hint={<>{t("dvr.set.gameHint")}<Path value={s.game_dir} /></>}>
          <button type="button" className={btn} disabled={snap.files.searching} onClick={() => void run({ type: "find_game_files" })}>{snap.files.searching ? <Loader2 className="size-3.5 animate-spin" /> : <Search className="size-3.5" />}{t("dvr.set.find")}</button>
          <button type="button" className={btn} onClick={async () => { const d = await pickFolder(t("dvr.set.game")); if (d) void run({ type: "set_game_dir", path: d }) }}><FolderOpen className="size-3.5" />{t("dvr.set.browse")}</button>
        </Row>
        <Row label={t("dvr.set.portsDir")} hint={<Path value={s.workspace} />}>
          <button type="button" className={btn} onClick={() => void run({ type: "open", what: "workspace" })}>{t("dvr.set.open")}</button>
          <button type="button" className={btn} disabled={busy} onClick={async () => { const d = await pickFolder(t("dvr.set.portsDir")); if (d) void run({ type: "choose_install_dir", path: d }) }}>{t("dvr.set.change")}</button>
          {s.install_dir_custom && <button type="button" className={btn} disabled={busy} onClick={() => void run({ type: "use_default_install_dir" })}>{t("dvr.set.reset")}</button>}
        </Row>
        <Row label={t("dvr.set.cache")} hint={<Path value={s.cache_dir} />}>
          <button type="button" className={btn} onClick={() => void run({ type: "open", what: "cache" })}>{t("dvr.set.open")}</button>
          <button type="button" className={btn} disabled={busy} onClick={async () => { const d = await pickFolder(t("dvr.set.cache")); if (d) void run({ type: "choose_cache_dir", path: d }) }}>{t("dvr.set.change")}</button>
          {s.cache_dir_custom && <button type="button" className={btn} disabled={busy} onClick={() => void run({ type: "use_default_cache_dir" })}>{t("dvr.set.reset")}</button>}
        </Row>
        <Row label={t("dvr.set.saves")} hint={t("dvr.set.savesHint")}>
          <button type="button" className={primary} onClick={() => onScreen("progress")}>{t("dvr.set.openProgress")}</button>
        </Row>
      </Block>
      <PortSpace />
    </div>
  )
}

function Network() {
  const t = useT()
  const current = useStore((s) => s.snap!.settings.proxy_url)
  const [proxy, setProxy] = useState(current)
  useEffect(() => setProxy(current), [current])
  const ok = !proxy.trim() || validProxy(proxy)
  return (
    <Block>
      <div className="py-3.5">
        <div className="text-[14px] font-medium">{t("dvr.set.proxy")}</div>
        <div className="mt-0.5 text-[12.5px] text-fg-3">{t("dvr.set.proxyHint")}</div>
        <div className="mt-2 flex gap-2">
          <input dir="ltr" value={proxy} onChange={(e) => setProxy(e.target.value)} aria-label={t("dvr.set.proxy")} className="h-10 flex-1 rounded-xl border border-white/10 bg-black/20 px-3 font-mono text-[13px] outline-none focus:border-[rgb(var(--dvr-accent-rgb)/0.60)]" />
          <button type="button" className={primary} disabled={!ok || proxy.trim() === current} onClick={() => void run({ type: "set_settings", patch: { proxy_url: proxy.trim() } })}>{t("dvr.set.save")}</button>
        </div>
        {!ok && <p className="mt-1 text-[12px] text-[#ff9aa4]">{t("dvr.set.invalid")}</p>}
      </div>
    </Block>
  )
}

function Advanced() {
  const sections = useSettingsSections()
  const active = useSettingsSection((s) => s.active)
  const setActive = useSettingsSection((s) => s.setActive)
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap gap-1.5">
        {sections.map((x) => (
          <button key={x.id} type="button" onClick={() => setActive(x.id as SectionId)} className={cn("h-8 rounded-full border px-3 text-[12.5px] transition", active === x.id ? "border-[rgb(var(--dvr-accent-rgb)/0.60)] bg-[rgb(var(--dvr-accent-rgb)/0.20)] text-fg" : "border-white/10 text-fg-2 hover:bg-white/[0.06]")}>{x.label}</button>
        ))}
      </div>
      <div className="overflow-hidden dvr-card"><SettingsView /></div>
    </div>
  )
}

function About() {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const credits = [t("dvr.set.creditVi"), t("dvr.set.creditAmericas"), t("dvr.set.creditPortwatch"), t("dvr.set.creditIgnition"), t("dvr.set.creditMandy"), t("dvr.set.creditVirage")]
  return (
    <div className="space-y-3">
      <section className="relative overflow-hidden rounded-[20px] border border-white/[0.08] p-6">
        <img src="/gta6/art/vice-city.webp" alt="" className="absolute inset-0 size-full object-cover opacity-25" draggable={false} />
        <div className="absolute inset-0 bg-[linear-gradient(180deg,rgb(20_13_28/0.5),rgb(20_13_28/0.95))]" />
        <div className="relative flex items-center gap-4">
          <DvrNeon size={84} className="-my-2" />
          <div>
            <div className="font-display text-[24px] font-extrabold rtl:text-right" dir="ltr">DVR Launcher <span className="text-[14px] font-normal text-fg-3">{snap.version}</span></div>
            <div className="text-[13px] text-fg-2">{t("dvr.set.aboutLead")}</div>
          </div>
        </div>
      </section>
      <Block title={t("dvr.set.credits")}>
        <ul className="space-y-2 py-3 text-[13px] text-fg-2">
          {credits.map((c) => <li key={c} className="flex gap-2"><Heart className="mt-0.5 size-3.5 shrink-0 text-[var(--dvr-accent-text)]" />{c}</li>)}
        </ul>
        <p className="border-t border-white/[0.06] py-3 text-[12.5px] text-fg-3">{t("dvr.set.licence")}</p>
      </Block>
      <div className="flex gap-2">
        <button type="button" className={cn(btn, "bg-[#5865f2] text-white hover:bg-[#4752c4]")} onClick={() => openLink(DISCORD_INVITE)}><DiscordMark className="size-4" />{t("dvr.set.discordServer")}</button>
        <button type="button" className={btn} onClick={() => openLink(snap.brand.source)}><ExternalLink className="size-3.5" />{t("dvr.set.source")}</button>
      </div>
    </div>
  )
}

export function DvrSettings({ onScreen }: { onScreen: (s: DvrScreen) => void }) {
  const t = useT()
  const [tab, setTab] = useState<Tab>(() => {
    const asked = pendingTab ?? "general"
    pendingTab = null
    return asked
  })
  return (
    <div className="grid grid-cols-[230px_1fr] gap-8 p-8 pt-4">
      <aside className="self-start">
        <h1 className="mb-6 px-1 font-display text-[40px] tracking-[-0.02em] font-extrabold leading-none">{t("dvr.set.title")}</h1>
        <BranchedMenu<Tab>
          label={t("dvr.set.title")}
          value={tab}
          onSelect={setTab}
          sections={GROUPS.map((group) => ({
            id: group.id,
            label: t(`dvr.set.groups.${group.id}`),
            items: group.tabs.map((id) => {
              const Icon = ICONS[id]
              return { value: id, label: t(`dvr.set.tabs.${id}.name`), icon: <Icon className="size-4" /> }
            }),
          }))}
        />
      </aside>
      <AnimatePresence mode="wait">
        <motion.div key={tab} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -6 }} transition={{ duration: 0.15 }} className="min-w-0">
          {tab === "general" ? <General /> : tab === "look" ? <Look /> : tab === "play" ? <PlayTab /> : tab === "folders" ? <Folders onScreen={onScreen} /> : tab === "network" ? <Network /> : tab === "releases" ? <DvrReleases /> : tab === "advanced" ? <Advanced /> : <About />}
        </motion.div>
      </AnimatePresence>
    </div>
  )
}
