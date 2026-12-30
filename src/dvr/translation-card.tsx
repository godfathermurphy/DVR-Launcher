import { useCallback, useEffect, useRef, useState, type CSSProperties } from "react"
import { AnimatePresence, motion } from "motion/react"
import { Check, ChevronDown, CircleAlert, Download, FolderOpen, FolderSearch, Loader2, Lock, RefreshCw, Trash2 } from "lucide-react"
import { toast } from "sonner"
import { Slider } from "@/components/ui/slider"
import { Switch } from "@/components/ui/switch"
import { sizeText } from "@/components/shell/job-progress"
import { intlLocale, useT } from "@/i18n"
import { act, pickFolder } from "@/lib/api"
import { hideHome } from "@/lib/format"
import { scheduleRefresh, useStore } from "@/lib/store"
import type { Action, DvrTranslationAnswer, DvrTranslationFlag, DvrTranslationKey, DvrTranslationRefusal, DvrTranslationView, Project } from "@/lib/types"
import { cn } from "@/lib/utils"

type T = ReturnType<typeof useT>
export type TranslationBusy = "install" | "remove" | "source" | DvrTranslationKey | null

export const MAIN_OPTIONS = ["subtitles", "align", "labels", "font"] as const satisfies readonly DvrTranslationFlag[]
export const ADVANCED_OPTIONS = ["font_probe", "log_movies"] as const satisfies readonly DvrTranslationFlag[]
const OPTION_WORD = { subtitles: "subtitles", align: "align", labels: "labels", font: "font", font_probe: "fontProbe", log_movies: "logMovies" } as const

export function fullLines(lines: number[], levels: DvrTranslationView["levels"]): number {
  const at = levels.indexOf("18plus")
  return at < 0 ? 0 : (lines[at] ?? 0)
}

export function primaryStep(view: DvrTranslationView): "pick" | "install" | "reinstall" | "update" | "replace" | null {
  const source = view.source
  if (!source) return view.state === "ready" ? null : "pick"
  if (source.problem) return "pick"
  if (view.state === "missing") return "install"
  if (view.state === "broken") return "reinstall"
  if (source.newer) return "update"
  if (source.differs) return "replace"
  return null
}

export function enmaNote(view: Pick<DvrTranslationView, "enma" | "state">): "installed" | "before" | "unknown" | null {
  if (view.enma === null) return "unknown"
  if (!view.enma) return null
  return view.state === "missing" ? "before" : "installed"
}

export function refusalText(t: T, reason: DvrTranslationRefusal, detail?: string | null): string {
  if (reason === "files") return t("dvr.translation.refused.files", { detail: detail ?? "" })
  return t(`dvr.translation.refused.${reason}`)
}

function day(secs: number | null): string | null {
  if (secs == null) return null
  return new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium" }).format(new Date(secs * 1000))
}

const FOCUS_EVERY = 5000
const label = "text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-4"
const quiet = "flex h-10 items-center justify-center gap-1.5 rounded-xl border border-white/10 px-3 text-[12.5px] text-fg-2 transition hover:bg-white/[0.06] disabled:cursor-not-allowed disabled:opacity-45 disabled:hover:bg-transparent"
const strong = "dvr-primary flex h-10 flex-1 items-center justify-center gap-2 rounded-xl px-3 text-[13.5px] font-semibold disabled:cursor-not-allowed disabled:opacity-40"

function Spin({ on, children }: { on: boolean; children: React.ReactNode }) {
  return on ? <Loader2 className="size-4 animate-spin" aria-hidden /> : <>{children}</>
}

function OptionRow({ name, on, disabled, busy, onChange }: { name: DvrTranslationFlag; on: boolean; disabled: boolean; busy: boolean; onChange: (on: boolean) => void }) {
  const t = useT()
  const word = OPTION_WORD[name as keyof typeof OPTION_WORD]
  const title = t(`dvr.translation.options.${word}`)
  return (
    <div className="flex items-start justify-between gap-3 px-3 py-2.5">
      <span className="min-w-0">
        <span className="block text-[13px] font-semibold text-fg">{title}</span>
        <span className="mt-0.5 block text-[11.5px] leading-[16px] text-fg-3">{t(`dvr.translation.options.${word}Hint`)}</span>
      </span>
      <span className="mt-0.5 flex shrink-0 items-center gap-2">
        {busy && <Loader2 className="size-3.5 animate-spin text-fg-3" aria-hidden />}
        <Switch checked={on} disabled={disabled} onCheckedChange={onChange} aria-label={title} />
      </span>
    </div>
  )
}

function LineRow({ view, disabled, busy, onChange }: { view: DvrTranslationView; disabled: boolean; busy: boolean; onChange: (size: number) => void }) {
  const t = useT()
  const now = Math.round(view.settings.subtitle_line_em)
  const [value, setValue] = useState(now)
  const sent = useRef(now)
  useEffect(() => {
    setValue(now)
    sent.current = now
  }, [now])
  const commit = (next = value) => {
    const size = Math.min(view.line_max, Math.max(view.line_min, Math.round(next)))
    if (size === sent.current) return
    sent.current = size
    onChange(size)
  }
  const title = t("dvr.translation.options.line")
  return (
    <div className="px-3 py-2.5">
      <div className="flex items-start justify-between gap-3">
        <span className="min-w-0">
          <span className="block text-[13px] font-semibold text-fg">{title}</span>
          <span className="mt-0.5 block text-[11.5px] leading-[16px] text-fg-3">{t("dvr.translation.options.lineHint", { value: view.line_default })}</span>
        </span>
        <span className="flex shrink-0 items-center gap-2">
          {busy && <Loader2 className="size-3.5 animate-spin text-fg-3" aria-hidden />}
          <span className="min-w-[2.5ch] text-end font-display text-[16px] font-bold tabular-nums text-fg" dir="ltr">{value}</span>
        </span>
      </div>
      <div className="mt-2 flex items-center gap-2.5">
        <span className="text-[11px] tabular-nums text-fg-4" dir="ltr">{view.line_min}</span>
        <Slider
          min={view.line_min}
          max={view.line_max}
          step={1}
          value={value}
          disabled={disabled}
          aria-label={title}
          aria-valuetext={String(value)}
          onChange={(e) => setValue(Number(e.target.value))}
          onPointerUp={() => commit()}
          onKeyUp={() => commit()}
          onBlur={() => commit()}
          className="min-w-0 flex-1" mark={view.line_default}
        />
        <span className="text-[11px] tabular-nums text-fg-4" dir="ltr">{view.line_max}</span>
        <button type="button" disabled={disabled || value === view.line_default} onClick={() => { setValue(view.line_default); commit(view.line_default) }} className="text-[11.5px] font-semibold text-[var(--dvr-accent-text)] transition hover:underline disabled:cursor-default disabled:text-fg-4 disabled:no-underline">
          {t("dvr.translation.options.lineReset")}
        </button>
      </div>
    </div>
  )
}

function Emblem() {
  return (
    <span aria-hidden data-quiet="false" style={{ "--dvr-corner": "11px" } as CSSProperties} className="dvr-cut size-[52px] shrink-0">
      <span className="dvr-cut-shape" style={{ zIndex: 0 }}>
        <img src="/gta6/art/thumbs/jason-lucia-02.webp" alt="" draggable={false} className="size-full scale-[1.25] object-cover object-[62%_20%]" />
        <span className="absolute inset-0 bg-linear-to-b from-[#120a1c]/10 from-25% to-[#120a1c]/95 to-85%" />
      </span>
      <span lang="ar" dir="rtl" className="absolute inset-x-0 bottom-[5px] z-[1] text-center text-[14px] font-extrabold leading-[17px] text-white [font-family:var(--font-arabic-dvr)]">عربي</span>
      <span className="dvr-cut-frame" />
    </span>
  )
}

export interface TranslationActions {
  set: (key: DvrTranslationKey, value: string) => void
  install: () => void
  remove: () => void
  pick: () => void
  open: () => void
  removeEnma: () => void
}

export function TranslationView({ view, busy, actions, enmaBusy = false, advancedOpen = false, className }: { view: DvrTranslationView; busy: TranslationBusy; actions: TranslationActions; enmaBusy?: boolean; advancedOpen?: boolean; className?: string }) {
  const t = useT()
  const [advanced, setAdvanced] = useState(advancedOpen)
  const [sure, setSure] = useState(false)
  const [sureEnma, setSureEnma] = useState(false)
  const s = view.settings
  const ready = view.state === "ready"
  const locked = view.running || busy !== null
  const pack = view.files.find((f) => f.name.endsWith(".pack"))
  const lines = fullLines(view.lines, view.levels)
  const step = primaryStep(view)
  const source = view.source
  const enma = enmaNote(view)
  const clash = enma === "installed" || enma === "before"
  const stateWord = ready ? (s.enabled ? t("dvr.translation.state.on") : t("dvr.translation.state.off")) : view.state === "broken" ? t("dvr.translation.state.broken") : t("dvr.translation.state.missing")
  const tone = ready ? (s.enabled ? "bg-ok" : "bg-white/35") : view.state === "broken" ? "bg-bad" : "bg-white/25"
  const facts = ready ? [t("dvr.translation.lines", { count: lines }), pack?.present ? sizeText(pack.size) : null, day(pack?.modified ?? null)].filter(Boolean) : []
  const runningTip = view.running ? t("dvr.translation.running") : undefined
  const flip = (key: DvrTranslationFlag, on: boolean) => actions.set(key, on ? "1" : "0")
  const sourceFacts = source
    ? source.problem
      ? t(`dvr.translation.files.problem.${source.problem}`)
      : source.kind === "release"
        ? t("dvr.translation.files.release")
        : [t("dvr.translation.lines", { count: fullLines(source.lines, view.levels) }), sizeText(source.size), day(source.modified)].filter(Boolean).join(" · ")
    : null
  const notes = view.running || clash || enma === "unknown" || (view.state === "broken" && !!view.problem)
  return (
    <motion.article
      aria-labelledby="dvr-translation-title"
      initial={{ opacity: 0, y: 10 }}
      animate={{ opacity: 1, y: 0 }}
      className={cn("group relative flex flex-col dvr-card p-5 transition hover:border-white/[0.18]", className)}
    >
      <div className="relative flex items-start gap-3">
        <Emblem />
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
            <h3 id="dvr-translation-title" className="font-display text-[16px] font-bold leading-5">{t("dvr.translation.title")}</h3>
            <span className="shrink-0 rounded-md bg-[#ff9aa4]/15 px-1.5 py-0.5 text-[11px] font-bold leading-none text-[#ff9aa4] ring-1 ring-[#ff9aa4]/40">{t("dvr.translation.adult")}</span>
          </div>
          <p className="mt-1 flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[12px] text-fg-3">
            <span className={cn("size-[7px] shrink-0 rounded-full", tone)} aria-hidden />
            <span role="status" className="font-semibold text-fg-2">{stateWord}</span>
            {facts.map((fact) => (
              <span key={fact} className="contents">
                <span aria-hidden className="text-fg-4">·</span>
                <span className="tabular-nums">{fact}</span>
              </span>
            ))}
          </p>
        </div>
        {ready && (
          <span className="mt-0.5 flex shrink-0 items-center gap-2" title={runningTip}>
            {busy === "enabled" && <Loader2 className="size-3.5 animate-spin text-fg-3" aria-hidden />}
            <Switch checked={s.enabled} disabled={locked} onCheckedChange={(on) => flip("enabled", on)} aria-label={t("dvr.translation.enabled")} />
          </span>
        )}
      </div>
      <p className="relative mt-3 text-[13px] text-fg-2">{t("dvr.translation.desc")}</p>
      {!ready && <p className="relative mt-2 text-[12px] text-fg-3">{t("dvr.translation.lead")}</p>}

      {notes && (
        <div className="relative mt-3 space-y-2">
          {view.running && (
            <p role="status" className="flex items-start gap-2 rounded-xl bg-warn/[0.09] px-3 py-2.5 text-[12px] leading-[17px] text-warn ring-1 ring-warn/25">
              <Lock className="mt-px size-3.5 shrink-0" aria-hidden />
              <span>{t("dvr.translation.running")}</span>
            </p>
          )}
          {clash && (
            <div role="alert" className={cn("space-y-2 rounded-xl px-3 py-2.5 ring-1", enma === "installed" ? "bg-bad/[0.08] ring-bad/30" : "bg-warn/[0.09] ring-warn/25")}>
              <p className="flex items-start gap-2 text-[12px] leading-[17px] text-fg-2">
                <CircleAlert className={cn("mt-px size-4 shrink-0", enma === "installed" ? "text-bad" : "text-warn")} aria-hidden />
                <span>{enma === "installed" ? t("dvr.translation.enma") : t("dvr.translation.enmaBefore")}</span>
              </p>
              <button
                type="button"
                disabled={enmaBusy || view.running}
                title={runningTip}
                onClick={() => {
                  if (!sureEnma) return setSureEnma(true)
                  setSureEnma(false)
                  actions.removeEnma()
                }}
                onBlur={() => setSureEnma(false)}
                className={cn(quiet, "w-full bg-white/[0.06]", sureEnma ? "border-bad/50 text-bad" : "hover:text-bad")}
              >
                <Spin on={enmaBusy}><Trash2 className="size-4" aria-hidden /></Spin>
                {sureEnma ? t("dvr.translation.files.removeSure") : t("dvr.translation.enmaRemove")}
              </button>
            </div>
          )}
          {enma === "unknown" && (
            <p role="status" className="flex items-start gap-2 rounded-xl bg-white/[0.04] px-3 py-2.5 text-[12px] leading-[17px] text-fg-3 ring-1 ring-white/[0.06]">
              <CircleAlert className="mt-px size-3.5 shrink-0 text-warn" aria-hidden />
              <span>{t("dvr.translation.enmaUnknown")}</span>
            </p>
          )}
          {view.state === "broken" && view.problem && (
            <p role="alert" className="flex items-start gap-2 rounded-xl bg-bad/[0.08] px-3 py-2.5 text-[12px] leading-[17px] text-fg-2 ring-1 ring-bad/30">
              <CircleAlert className="mt-px size-3.5 shrink-0 text-bad" aria-hidden />
              <span>{t("dvr.translation.broken", { problem: t(`dvr.translation.files.problem.${view.problem}`) })}</span>
            </p>
          )}
        </div>
      )}

      {ready && (
        <div className="relative mt-4">
          <p className={label}>{t("dvr.translation.options.title")}</p>
          <div className="mt-2 divide-y divide-white/[0.06] overflow-hidden rounded-xl bg-black/25 ring-1 ring-white/[0.05]">
            {MAIN_OPTIONS.map((key) => (
              <OptionRow key={key} name={key} on={s[key]} disabled={locked} busy={busy === key} onChange={(on) => flip(key, on)} />
            ))}
            <LineRow view={view} disabled={locked} busy={busy === "subtitle_line_em"} onChange={(size) => actions.set("subtitle_line_em", String(size))} />
          </div>

          <button type="button" aria-expanded={advanced} onClick={() => setAdvanced(!advanced)} className="mt-2.5 flex items-center gap-1.5 text-[12px] font-semibold text-fg-3 transition hover:text-fg">
            <ChevronDown className={cn("size-3.5 transition-transform", advanced && "rotate-180")} aria-hidden />
            {t("dvr.translation.options.advanced")}
          </button>
          <AnimatePresence initial={false}>
            {advanced && (
              <motion.div key="advanced" initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={{ duration: 0.18 }} className="overflow-hidden">
                <div className="mt-2 divide-y divide-white/[0.06] overflow-hidden rounded-xl bg-black/20 ring-1 ring-white/[0.05]">
                  {ADVANCED_OPTIONS.map((key) => (
                    <OptionRow key={key} name={key} on={s[key]} disabled={locked} busy={busy === key} onChange={(on) => flip(key, on)} />
                  ))}
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </div>
      )}

      <div className="flex-1" />
      <div className="relative mt-4 rounded-xl bg-black/25 p-3">
        <div className="flex items-center justify-between gap-3">
          <p className={label}>{t("dvr.translation.files.title")}</p>
          {ready && source && !source.problem && (source.newer ? (
            <span className="rounded-md bg-[rgb(var(--dvr-accent-rgb)/0.16)] px-2 py-0.5 text-[11px] font-semibold text-[var(--dvr-accent-text)]">{t("dvr.translation.files.newer")}</span>
          ) : source.differs ? (
            <span className="rounded-md bg-white/[0.07] px-2 py-0.5 text-[11px] font-semibold text-fg-2">{t("dvr.translation.files.different")}</span>
          ) : (
            <span className="inline-flex items-center gap-1 text-[11px] font-semibold text-ok"><Check className="size-3" aria-hidden />{t("dvr.translation.files.current")}</span>
          ))}
        </div>
        {source ? (
          <div className="mt-2 flex items-center gap-2.5 rounded-lg bg-white/[0.04] px-2.5 py-2 ring-1 ring-white/[0.05]">
            <FolderSearch className="size-4 shrink-0 text-fg-3" aria-hidden />
            <div className="min-w-0 flex-1">
              <p className="truncate font-mono text-[11.5px] text-fg-2" dir="ltr" title={hideHome(source.place)}>{hideHome(source.place)}</p>
              <p className={cn("truncate text-[11px] tabular-nums", source.problem ? "text-bad" : "text-fg-4")}>{sourceFacts}</p>
            </div>
            {source.kind === "folder" && (
              <button type="button" disabled={busy !== null} onClick={actions.pick} className="shrink-0 text-[12px] font-semibold text-[var(--dvr-accent-text)] transition hover:underline disabled:opacity-45">
                {t("dvr.translation.files.change")}
              </button>
            )}
          </div>
        ) : (
          <p className="mt-1.5 text-[12px] leading-[17px] text-fg-3">{t("dvr.translation.files.noSource")}</p>
        )}
        <div className="mt-3 flex flex-wrap items-center gap-2">
          {step === "pick" && (
            <button type="button" disabled={busy !== null} onClick={actions.pick} className={strong}>
              <Spin on={busy === "source"}><FolderSearch className="size-4" aria-hidden /></Spin>
              {t("dvr.translation.files.pick")}
            </button>
          )}
          {(step === "install" || step === "reinstall" || step === "update") && (
            <button type="button" disabled={locked} title={runningTip} onClick={actions.install} className={strong}>
              <Spin on={busy === "install"}>{step === "update" ? <RefreshCw className="size-4" aria-hidden /> : <Download className="size-4" aria-hidden />}</Spin>
              {t(`dvr.translation.files.${step}`)}
            </button>
          )}
          {step === "replace" && (
            <button type="button" disabled={locked} title={runningTip} onClick={actions.install} className={cn(quiet, "flex-1")}>
              <Spin on={busy === "install"}><Download className="size-4" aria-hidden /></Spin>
              {t("dvr.translation.files.replace")}
            </button>
          )}
          {view.state !== "missing" && (
            <button
              type="button"
              disabled={locked}
              title={runningTip}
              onClick={() => {
                if (!sure) return setSure(true)
                setSure(false)
                actions.remove()
              }}
              onBlur={() => setSure(false)}
              className={cn(quiet, sure ? "border-bad/50 text-bad" : "hover:text-bad")}
            >
              <Spin on={busy === "remove"}><Trash2 className="size-4" aria-hidden /></Spin>
              {sure ? t("dvr.translation.files.removeSure") : t("dvr.translation.files.remove")}
            </button>
          )}
          <button type="button" onClick={actions.open} aria-label={t("dvr.translation.files.open")} title={t("dvr.translation.files.open")} className={cn(quiet, "ms-auto w-10 px-0")}>
            <FolderOpen className="size-4" aria-hidden />
          </button>
        </div>
        {sure && <p className="mt-2 text-[11.5px] leading-[16px] text-fg-3">{t("dvr.translation.files.removeHint")}</p>}
        {ready && !sure && <p className="mt-2 text-[11.5px] leading-[16px] text-fg-4">{t("dvr.translation.files.keep")}</p>}
        <p className="mt-1.5 truncate text-[11px] text-fg-4">
          {t("dvr.translation.files.folder")} <bdi className="font-mono" dir="ltr">{hideHome(view.folder)}</bdi>
        </p>
      </div>
    </motion.article>
  )
}

export function TranslationCard({ p, enmaBusy = false, watch, onRemoveEnma, className }: { p: Project; enmaBusy?: boolean; watch?: string; onRemoveEnma: () => void; className?: string }) {
  const t = useT()
  const playing = useStore((s) => !!s.snap?.job?.running && s.snap.job.repo === p.repo)
  const [view, setView] = useState<DvrTranslationView | null>(null)
  const [busy, setBusy] = useState<TranslationBusy>(null)
  const loaded = useRef(0)
  const load = useCallback(() => {
    loaded.current = Date.now()
    act<DvrTranslationView | null>({ type: "dvr_translation", repo: p.repo })
      .then((next) => setView(next ?? null))
      .catch(() => setView(null))
  }, [p.repo])
  useEffect(() => load(), [load, playing, watch])
  useEffect(() => {
    const again = () => {
      if (Date.now() - loaded.current > FOCUS_EVERY) load()
    }
    window.addEventListener("focus", again)
    return () => window.removeEventListener("focus", again)
  }, [load])
  if (!view) return null
  const send = async (what: TranslationBusy, action: Action, done?: string) => {
    setBusy(what)
    try {
      const answer = await act<DvrTranslationAnswer>(action)
      setView(answer.view)
      if (!answer.ok) toast.error(refusalText(t, answer.reason, answer.detail))
      else {
        if (done) toast.success(done)
        const on = what === "install" || (what === "enabled" && answer.view.settings.enabled)
        if (on && answer.view.enma === true) toast.warning(t("dvr.translation.enma"))
      }
      scheduleRefresh()
    } catch (error) {
      toast.error(String(error))
    } finally {
      setBusy(null)
    }
  }
  const actions: TranslationActions = {
    set: (key, value) => void send(key, { type: "dvr_translation_set", repo: p.repo, key, value }),
    install: () => void send("install", { type: "dvr_translation_install", repo: p.repo }, view.state === "ready" ? t("dvr.translation.done.updated") : t("dvr.translation.done.installed")),
    remove: () => void send("remove", { type: "dvr_translation_remove", repo: p.repo }, t("dvr.translation.done.removed")),
    pick: () =>
      void pickFolder(t("dvr.translation.files.pickTitle")).then((folder) => {
        if (folder) void send("source", { type: "dvr_translation_source", repo: p.repo, folder })
      }),
    open: () => void act({ type: "dvr_translation_open", repo: p.repo }).catch((error) => toast.error(String(error))),
    removeEnma: onRemoveEnma,
  }
  return <TranslationView view={view} busy={busy} actions={actions} enmaBusy={enmaBusy} className={className} />
}
