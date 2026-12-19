import { useCallback, useEffect, useRef, useState } from "react"
import { AnimatePresence, motion } from "motion/react"
import { Check, ChevronDown, CircleAlert, Download, FolderOpen, FolderSearch, Loader2, Lock, RefreshCw, Trash2 } from "lucide-react"
import { toast } from "sonner"
import { Switch } from "@/components/ui/switch"
import { sizeText } from "@/components/shell/job-progress"
import { intlLocale, useT } from "@/i18n"
import { act, pickFolder } from "@/lib/api"
import { hideHome } from "@/lib/format"
import { scheduleRefresh, useStore } from "@/lib/store"
import type { Action, DvrTranslationAnswer, DvrTranslationFlag, DvrTranslationKey, DvrTranslationLevel, DvrTranslationRefusal, DvrTranslationView, Project } from "@/lib/types"
import { cn } from "@/lib/utils"

type T = ReturnType<typeof useT>
export type TranslationBusy = "install" | "remove" | "source" | DvrTranslationKey | null

export const LEVEL_ORDER: readonly DvrTranslationLevel[] = ["clean", "medium", "18plus"]
const LEVEL_WORD = { clean: "clean", medium: "medium", "18plus": "full" } as const
export const MAIN_OPTIONS = ["subtitles", "align", "labels", "font"] as const satisfies readonly DvrTranslationFlag[]
export const ADVANCED_OPTIONS = ["font_probe", "log_movies"] as const satisfies readonly DvrTranslationFlag[]
const OPTION_WORD = { subtitles: "subtitles", align: "align", labels: "labels", font: "font", font_probe: "fontProbe", log_movies: "logMovies" } as const

export function levelLines(view: Pick<DvrTranslationView, "lines" | "levels">, level: DvrTranslationLevel): number {
  const at = view.levels.indexOf(level)
  return at < 0 ? 0 : (view.lines[at] ?? 0)
}

export function activeLines(view: DvrTranslationView): { lines: number; fallback: boolean } {
  const chosen = levelLines(view, view.settings.level)
  if (chosen > 0 || view.settings.level === "18plus") return { lines: chosen, fallback: false }
  return { lines: levelLines(view, "18plus"), fallback: true }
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
const quiet = "inline-flex h-9 items-center gap-1.5 rounded-[10px] px-3 text-[12.5px] font-semibold text-fg-2 ring-1 ring-white/[0.08] transition hover:bg-white/[0.06] hover:text-fg disabled:cursor-not-allowed disabled:opacity-45 disabled:hover:bg-transparent"
const strong = "inline-flex h-9 items-center gap-2 rounded-[10px] bg-[var(--dvr-accent)] px-4 text-[13px] font-semibold text-white shadow-[inset_0_1px_0_rgb(255_255_255/0.18)] transition hover:brightness-110 disabled:cursor-not-allowed disabled:opacity-45 disabled:hover:brightness-100"

function Spin({ on, children }: { on: boolean; children: React.ReactNode }) {
  return on ? <Loader2 className="size-4 animate-spin" aria-hidden /> : <>{children}</>
}

function OptionRow({ name, on, disabled, busy, onChange }: { name: DvrTranslationFlag; on: boolean; disabled: boolean; busy: boolean; onChange: (on: boolean) => void }) {
  const t = useT()
  const word = OPTION_WORD[name as keyof typeof OPTION_WORD]
  const title = t(`dvr.translation.options.${word}`)
  return (
    <div className="flex items-start justify-between gap-4 px-4 py-3">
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
    <div className="px-4 py-3">
      <div className="flex items-start justify-between gap-4">
        <span className="min-w-0">
          <span className="block text-[13px] font-semibold text-fg">{title}</span>
          <span className="mt-0.5 block text-[11.5px] leading-[16px] text-fg-3">{t("dvr.translation.options.lineHint", { value: view.line_default })}</span>
        </span>
        <span className="flex shrink-0 items-center gap-2">
          {busy && <Loader2 className="size-3.5 animate-spin text-fg-3" aria-hidden />}
          <span className="min-w-[2.5ch] text-end font-display text-[16px] font-bold tabular-nums text-fg" dir="ltr">{value}</span>
        </span>
      </div>
      <div className="mt-2 flex items-center gap-3">
        <span className="text-[11px] tabular-nums text-fg-4" dir="ltr">{view.line_min}</span>
        <input
          type="range"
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
          className="min-w-0 flex-1 cursor-pointer accent-[var(--dvr-accent,#9d06fb)] disabled:cursor-not-allowed disabled:opacity-45"
        />
        <span className="text-[11px] tabular-nums text-fg-4" dir="ltr">{view.line_max}</span>
        <button type="button" disabled={disabled || value === view.line_default} onClick={() => { setValue(view.line_default); commit(view.line_default) }} className="text-[11.5px] font-semibold text-[var(--dvr-accent-text)] transition hover:underline disabled:cursor-default disabled:text-fg-4 disabled:no-underline">
          {t("dvr.translation.options.lineReset")}
        </button>
      </div>
    </div>
  )
}

export interface TranslationActions {
  set: (key: DvrTranslationKey, value: string) => void
  install: () => void
  remove: () => void
  pick: () => void
  open: () => void
  openMods: () => void
}

export function TranslationView({ view, busy, actions, advancedOpen = false }: { view: DvrTranslationView; busy: TranslationBusy; actions: TranslationActions; advancedOpen?: boolean }) {
  const t = useT()
  const [advanced, setAdvanced] = useState(advancedOpen)
  const [sure, setSure] = useState(false)
  const s = view.settings
  const ready = view.state === "ready"
  const locked = view.running || busy !== null
  const pack = view.files.find((f) => f.name.endsWith(".pack"))
  const { lines, fallback } = activeLines(view)
  const step = primaryStep(view)
  const source = view.source
  const stateWord = ready ? (s.enabled ? t("dvr.translation.state.on") : t("dvr.translation.state.off")) : view.state === "broken" ? t("dvr.translation.state.broken") : t("dvr.translation.state.missing")
  const tone = ready ? (s.enabled ? "bg-ok" : "bg-white/35") : view.state === "broken" ? "bg-bad" : "bg-white/25"
  const facts = ready ? [t("dvr.translation.lines", { count: lines }), pack?.present ? sizeText(pack.size) : null, day(pack?.modified ?? null)].filter(Boolean) : []
  const empty = LEVEL_ORDER.filter((level) => levelLines(view, level) === 0)
  const runningTip = view.running ? t("dvr.translation.running") : undefined
  const flip = (key: DvrTranslationFlag, on: boolean) => actions.set(key, on ? "1" : "0")
  const sourceFacts = source
    ? source.problem
      ? t(`dvr.translation.files.problem.${source.problem}`)
      : source.kind === "release"
        ? t("dvr.translation.files.release")
        : [t("dvr.translation.lines", { count: source.lines[0] ?? 0 }), sizeText(source.size), day(source.modified)].filter(Boolean).join(" · ")
    : null
  return (
    <section aria-labelledby="dvr-translation-title" className="mt-3 w-full max-w-[560px] overflow-hidden rounded-2xl border border-white/[0.09] bg-[#0d0b11]/95 shadow-[0_18px_40px_-24px_rgb(0_0_0/0.9)] backdrop-blur-md">
      <div className="h-[3px] bg-[var(--dvr-accent)]" />
      <header className="flex items-start gap-3.5 border-b border-white/[0.06] px-5 pb-4 pt-4">
        <span aria-hidden className="grid size-11 shrink-0 place-items-center rounded-xl bg-white/[0.05] font-display text-[22px] font-extrabold leading-none text-[var(--dvr-accent-text)] ring-1 ring-white/[0.08]">ع</span>
        <div className="min-w-0 flex-1">
          <h2 id="dvr-translation-title" className="font-display text-[17px] font-extrabold leading-6 tracking-tight">{t("dvr.translation.title")}</h2>
          <p className="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[12.5px] leading-[18px] text-fg-3">
            <span className={cn("size-[7px] shrink-0 rounded-full", tone)} aria-hidden />
            <span role="status" className="font-semibold text-fg-2">{stateWord}</span>
            {facts.map((fact) => (
              <span key={fact} className="contents">
                <span aria-hidden className="text-fg-4">·</span>
                <span className="tabular-nums">{fact}</span>
              </span>
            ))}
          </p>
          {!ready && <p className="mt-1.5 text-[12px] leading-[17px] text-fg-3">{t("dvr.translation.lead")}</p>}
        </div>
        {ready && (
          <span className="mt-1 flex shrink-0 items-center gap-2" title={runningTip}>
            {busy === "enabled" && <Loader2 className="size-3.5 animate-spin text-fg-3" aria-hidden />}
            <Switch checked={s.enabled} disabled={locked} onCheckedChange={(on) => flip("enabled", on)} aria-label={t("dvr.translation.enabled")} />
          </span>
        )}
      </header>

      <div className="space-y-2.5 px-5 pt-4 empty:hidden">
        {view.running && (
          <p role="status" className="flex items-start gap-2 rounded-xl bg-warn/[0.09] px-3 py-2.5 text-[12px] leading-[17px] text-warn ring-1 ring-warn/25">
            <Lock className="mt-px size-3.5 shrink-0" aria-hidden />
            <span>{t("dvr.translation.running")}</span>
          </p>
        )}
        {ready && view.enma && (
          <div role="alert" className="flex flex-wrap items-center gap-x-3 gap-y-2 rounded-xl bg-bad/[0.08] px-3 py-2.5 ring-1 ring-bad/30">
            <CircleAlert className="size-4 shrink-0 text-bad" aria-hidden />
            <p className="min-w-0 flex-1 text-[12px] leading-[17px] text-fg-2">{t("dvr.translation.enma")}</p>
            <button type="button" onClick={actions.openMods} className="rounded-[9px] bg-white/[0.1] px-3 py-1.5 text-[12px] font-semibold text-fg transition hover:bg-white/[0.16]">
              {t("dvr.translation.enmaRemove")}
            </button>
          </div>
        )}
        {view.state === "broken" && view.problem && (
          <p role="alert" className="flex items-start gap-2 rounded-xl bg-bad/[0.08] px-3 py-2.5 text-[12px] leading-[17px] text-fg-2 ring-1 ring-bad/30">
            <CircleAlert className="mt-px size-3.5 shrink-0 text-bad" aria-hidden />
            <span>{t("dvr.translation.broken", { problem: t(`dvr.translation.files.problem.${view.problem}`) })}</span>
          </p>
        )}
      </div>

      {ready && (
        <div className="px-5 pb-1 pt-4">
          <p className={label}>{t("dvr.translation.level.title")}</p>
          <div role="radiogroup" aria-label={t("dvr.translation.level.title")} className="mt-2 grid grid-cols-3 gap-1.5">
            {LEVEL_ORDER.map((level) => {
              const n = levelLines(view, level)
              const none = n === 0
              const chosen = s.level === level
              const word = LEVEL_WORD[level]
              return (
                <button
                  key={level}
                  type="button"
                  role="radio"
                  aria-checked={chosen}
                  disabled={none || locked}
                  title={none ? t("dvr.translation.level.locked") : runningTip}
                  onClick={() => !chosen && actions.set("level", level)}
                  className={cn(
                    "relative rounded-xl px-3 py-2.5 text-start ring-1 transition disabled:cursor-not-allowed",
                    chosen ? "bg-[rgb(var(--dvr-accent-rgb)/0.13)] ring-[var(--dvr-accent)]" : "bg-white/[0.04] ring-white/[0.06] hover:bg-white/[0.07] disabled:hover:bg-white/[0.04]",
                    none && "opacity-55",
                  )}
                >
                  <span className="flex items-center justify-between gap-2">
                    <span className="font-display text-[15px] font-extrabold leading-5">{t(`dvr.translation.level.${word}`)}</span>
                    {none ? <Lock className="size-3.5 shrink-0 text-fg-4" aria-hidden /> : busy === "level" && chosen ? <Loader2 className="size-3.5 animate-spin text-fg-3" aria-hidden /> : chosen ? <Check className="size-3.5 shrink-0 text-[var(--dvr-accent-text)]" aria-hidden /> : null}
                  </span>
                  <span className="mt-0.5 block text-[11px] leading-[14px] text-fg-3">{t(`dvr.translation.level.${word}Hint`)}</span>
                  <span className="mt-1.5 block text-[11px] font-semibold tabular-nums text-fg-2">{none ? t("dvr.translation.level.none") : t("dvr.translation.lines", { count: n })}</span>
                </button>
              )
            })}
          </div>
          {empty.length > 0 && <p className="mt-1.5 text-[11.5px] leading-[16px] text-fg-4">{t("dvr.translation.level.locked")}</p>}
          {fallback && <p className="mt-1.5 text-[11.5px] leading-[16px] text-warn">{t("dvr.translation.level.fallback")}</p>}

          <p className={cn(label, "mt-5")}>{t("dvr.translation.options.title")}</p>
          <div className="mt-2 divide-y divide-white/[0.06] overflow-hidden rounded-xl bg-white/[0.035] ring-1 ring-white/[0.05]">
            {MAIN_OPTIONS.map((key) => (
              <OptionRow key={key} name={key} on={s[key]} disabled={locked} busy={busy === key} onChange={(on) => flip(key, on)} />
            ))}
            <LineRow view={view} disabled={locked} busy={busy === "subtitle_line_em"} onChange={(size) => actions.set("subtitle_line_em", String(size))} />
          </div>

          <button type="button" aria-expanded={advanced} onClick={() => setAdvanced(!advanced)} className="mt-3 flex items-center gap-1.5 text-[12px] font-semibold text-fg-3 transition hover:text-fg">
            <ChevronDown className={cn("size-3.5 transition-transform", advanced && "rotate-180")} aria-hidden />
            {t("dvr.translation.options.advanced")}
          </button>
          <AnimatePresence initial={false}>
            {advanced && (
              <motion.div key="advanced" initial={{ height: 0, opacity: 0 }} animate={{ height: "auto", opacity: 1 }} exit={{ height: 0, opacity: 0 }} transition={{ duration: 0.18 }} className="overflow-hidden">
                <div className="mt-2 divide-y divide-white/[0.06] overflow-hidden rounded-xl bg-white/[0.025] ring-1 ring-white/[0.05]">
                  {ADVANCED_OPTIONS.map((key) => (
                    <OptionRow key={key} name={key} on={s[key]} disabled={locked} busy={busy === key} onChange={(on) => flip(key, on)} />
                  ))}
                </div>
              </motion.div>
            )}
          </AnimatePresence>
        </div>
      )}

      <div className="mt-4 border-t border-white/[0.06] bg-black/20 px-5 py-4">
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
          <div className="mt-2 flex items-center gap-2.5 rounded-xl bg-white/[0.04] px-3 py-2 ring-1 ring-white/[0.05]">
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
            <button type="button" disabled={locked} title={runningTip} onClick={actions.install} className={quiet}>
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
              className={cn(quiet, sure ? "text-bad ring-bad/50" : "hover:text-bad")}
            >
              <Spin on={busy === "remove"}><Trash2 className="size-4" aria-hidden /></Spin>
              {sure ? t("dvr.translation.files.removeSure") : t("dvr.translation.files.remove")}
            </button>
          )}
          <button type="button" onClick={actions.open} aria-label={t("dvr.translation.files.open")} title={t("dvr.translation.files.open")} className={cn(quiet, "ms-auto w-9 justify-center px-0")}>
            <FolderOpen className="size-4" aria-hidden />
          </button>
        </div>
        {sure && <p className="mt-2 text-[11.5px] leading-[16px] text-fg-3">{t("dvr.translation.files.removeHint")}</p>}
        {ready && !sure && <p className="mt-2 text-[11.5px] leading-[16px] text-fg-4">{t("dvr.translation.files.keep")}</p>}
        <p className="mt-1.5 truncate text-[11px] text-fg-4">
          {t("dvr.translation.files.folder")} <bdi className="font-mono" dir="ltr">{hideHome(view.folder)}</bdi>
        </p>
      </div>
    </section>
  )
}

export function TranslationCard({ p, onOpenMods }: { p: Project; onOpenMods: () => void }) {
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
  useEffect(() => load(), [load, playing])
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
      else if (done) toast.success(done)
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
    openMods: onOpenMods,
  }
  return <TranslationView view={view} busy={busy} actions={actions} />
}
