import { useEffect, useState } from "react"
import { Activity, Check, FlaskConical, Gauge, ListOrdered, X } from "lucide-react"
import { toast } from "sonner"
import { Dialog } from "@/components/ui/dialog"
import { Button } from "@/components/ui/button"
import { formatList, formatNumber, t, useT } from "@/i18n"
import { act } from "@/lib/api"
import { scheduleRefresh, useStore } from "@/lib/store"
import type { FrameCause, FrameCauseKind, FrameChange, FrameFacts, FrameFixAnswer, PerfAnswer, PerfChange, PerfSession, PerfStep, PerfTestView, PerfVerdict, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { duration, fps, num1, percent, sessionWhen } from "@/features/bench/format"
import { startPlay } from "@/features/library/primary-action"
import { loadPerf, usePerfStore } from "./perf-store"

const HIDDEN = "dvr.perf.hidden."
const FRAMES_HIDDEN = "dvr.frames.hidden."
const MEMORY_FULL = 0.9
const OVER_MANY = 10

function usePerf(repo: string) {
  const view = usePerfStore((s) => s.views[repo] ?? null)
  const generation = useStore((s) => s.snap?.job.generation ?? 0)
  const running = useStore((s) => !!s.snap?.job.running)
  const sessions = useStore((s) => s.snap?.list.items.find((p) => p.repo === repo)?.sessions.length ?? 0)
  useEffect(() => {
    void loadPerf(repo)
  }, [repo, generation, running, sessions])
  return view
}

async function perfStep(repo: string, step: PerfStep) {
  try {
    const answer = await act<PerfAnswer>({ type: "perf_test", repo, step })
    if (!answer.ok) toast.error(refusal(answer.reason, answer.detail))
  } catch (error) {
    toast.error(String(error))
  }
  await loadPerf(repo)
  scheduleRefresh()
}

function refusal(reason: Exclude<PerfAnswer, { ok: true }>["reason"], detail?: string): string {
  switch (reason) {
    case "no_mods":
      return t("dvr.perf.test.refused.noMods")
    case "no_drop":
      return t("dvr.perf.test.refused.noDrop")
    case "running":
      return t("dvr.perf.test.refused.running")
    case "no_changes":
      return t("dvr.perf.test.refused.noChanges")
    case "playing":
      return t("dvr.perf.test.refused.playing")
    case "files":
      return t("dvr.perf.test.refused.files", { detail: detail ?? "" })
  }
}

function changeText(t: ReturnType<typeof useT>, c: PerfChange): string {
  if (c.how === "updated") return t("dvr.perf.how.updated", { name: c.name })
  if (c.how === "switched_on") return t("dvr.perf.how.switchedOn", { name: c.name })
  return t("dvr.perf.how.added", { name: c.name })
}

function pct(value: number) {
  return percent(Math.abs(value) / 100)
}

function lastLine(t: ReturnType<typeof useT>, s: PerfSession): string | null {
  const v = s.verdict
  const now = s.stats ? fps(s.stats.median) : ""
  switch (v.kind) {
    case "unmeasured":
      return null
    case "short":
      return t("dvr.perf.last.short", { time: duration(v.secs) })
    case "first":
      return t("dvr.perf.last.first", { fps: now })
    case "test":
      return t("dvr.perf.last.test", { step: formatNumber(v.step), fps: now })
    case "steady":
      return v.pct >= 5 ? t("dvr.perf.last.faster", { fps: now, pct: pct(v.pct), base: fps(v.base) }) : t("dvr.perf.last.same", { fps: now, base: fps(v.base) })
    case "drop":
      return t("dvr.perf.drop.body", { fps: now, pct: pct(v.pct), base: fps(v.base), date: sessionWhen(v.base_at) })
  }
}

function FallNote({ s }: { s: PerfSession }) {
  const t = useT()
  if (!s.fall) return null
  return <p className="mt-1.5 text-[12.5px] leading-relaxed text-fg-2">{t("dvr.perf.fall", { time: duration(s.fall.into), before: fps(s.fall.before), after: fps(s.fall.after) })}</p>
}

const card = "w-full rounded-[14px] border p-4"

async function frameFix(repo: string, at: number, kind: FrameCauseKind, undo: boolean) {
  try {
    const answer = await act<FrameFixAnswer>({ type: "frame_fix", repo, at, kind, undo })
    if (!answer.ok) {
      if (answer.reason === "refused") toast.error(t("dvr.frames.refused.refused", { detail: answer.detail ?? "" }))
      else if (answer.reason === "playing") toast.error(t("dvr.frames.refused.playing"))
      else toast.error(t("dvr.frames.refused.gone"))
    }
  } catch (error) {
    toast.error(String(error))
  }
  await loadPerf(repo)
  scheduleRefresh()
}

function realFrames(f: FrameFacts): number | null {
  if (f.generation < 2) return null
  if (f.cap == null) return f.fps
  const most = f.cap / f.generation
  return f.fps == null ? most : Math.min(f.fps, most)
}

function settingName(t: ReturnType<typeof useT>, key: string): string {
  switch (key) {
    case "frame_generation":
      return t("dvr.frames.setting.frame_generation")
    case "frame_rate":
      return t("dvr.frames.setting.frame_rate")
    case "frame_warp":
      return t("dvr.frames.setting.frame_warp")
    case "neural_rendering":
      return t("dvr.frames.setting.neural_rendering")
    case "ray_reconstruction":
      return t("dvr.frames.setting.ray_reconstruction")
    case "texture_detail":
      return t("dvr.frames.setting.texture_detail")
    case "upscaler_mode":
      return t("dvr.frames.setting.upscaler_mode")
    default:
      return key
  }
}

function valueName(t: ReturnType<typeof useT>, value: string): string {
  switch (value) {
    case "off":
      return t("dvr.frames.value.off")
    case "on":
      return t("dvr.frames.value.on")
    case "1 level down":
      return t("dvr.frames.value.oneDown")
    case "2 levels down":
      return t("dvr.frames.value.twoDown")
    case "default":
      return t("dvr.frames.value.default")
    default:
      return value
  }
}

function fixText(t: ReturnType<typeof useT>, c: FrameChange): string {
  return t("dvr.frames.set", { setting: settingName(t, c.key), value: valueName(t, c.to) })
}

function causeWords(t: ReturnType<typeof useT>, c: FrameCause, f: FrameFacts): { what: string; fix: string } {
  const real = formatNumber(Math.round(realFrames(f) ?? 0))
  const times = `${f.generation}x`
  switch (c.kind) {
    case "frame_generation":
      return {
        what: f.cap != null ? t("dvr.frames.cause.frame_generation.what", { times, cap: formatNumber(f.cap), real }) : t("dvr.frames.cause.frame_generation.whatNoCap", { times, real }),
        fix: t("dvr.frames.cause.frame_generation.fix"),
      }
    case "card_memory": {
      const peak = f.memory != null && f.memory >= MEMORY_FULL ? percent(f.memory) : null
      const over = formatNumber(f.over_budget)
      const what =
        peak && f.over_budget >= OVER_MANY
          ? t("dvr.frames.cause.card_memory.whatBoth", { peak, over })
          : peak
            ? t("dvr.frames.cause.card_memory.whatPeak", { peak })
            : t("dvr.frames.cause.card_memory.whatOver", { over })
      return { what, fix: t("dvr.frames.cause.card_memory.fix") }
    }
    case "frame_warp":
      return { what: t("dvr.frames.cause.frame_warp.what", { real }), fix: t("dvr.frames.cause.frame_warp.fix") }
    case "neural_rendering":
      return { what: t("dvr.frames.cause.neural_rendering.what", { gb: formatNumber(Math.round(f.card_gb ?? 0)) }), fix: t("dvr.frames.cause.neural_rendering.fix") }
    case "shaders":
      return { what: t("dvr.frames.cause.shaders.what", { count: formatNumber(f.waits) }), fix: t("dvr.frames.cause.shaders.fix") }
    case "settings_moved":
      return { what: t("dvr.frames.cause.settings_moved.what"), fix: t("dvr.frames.cause.settings_moved.fix") }
    case "unclear":
      return {
        what:
          f.fps != null && f.low != null
            ? t("dvr.frames.cause.unclear.what", { fps: fps(f.fps), low: fps(f.low) })
            : f.fps != null
              ? t("dvr.frames.cause.unclear.whatFps", { fps: fps(f.fps) })
              : t("dvr.frames.cause.unclear.whatNone"),
        fix: t("dvr.frames.cause.unclear.fix"),
      }
  }
}

function FramesCard({ repo, s, playing }: { repo: string; s: PerfSession; playing: boolean }) {
  const t = useT()
  const [hidden, setHidden] = useState(() => Number(localStorage.getItem(FRAMES_HIDDEN + repo) ?? 0))
  const [busy, setBusy] = useState(false)
  const frames = s.frames
  if (!s.stats || !frames || frames.causes.length === 0 || hidden === s.at) return null
  const fix = async (kind: FrameCauseKind, undo: boolean) => {
    setBusy(true)
    await frameFix(repo, s.at, kind, undo)
    setBusy(false)
  }
  const button = "rounded-[9px] bg-white/[0.1] px-3 py-1.5 text-[12.5px] font-semibold text-fg transition hover:bg-white/[0.16] disabled:opacity-50 disabled:hover:bg-white/[0.1]"
  const quiet = "rounded-[9px] px-2.5 py-1.5 text-[12.5px] font-semibold text-fg-2 transition hover:bg-white/[0.08] hover:text-fg disabled:opacity-50"
  return (
    <div role="status" className={cn(card, "border-white/[0.09] bg-white/[0.035]")}>
      <div className="flex items-start gap-3">
        <Gauge className="mt-0.5 size-5 shrink-0 text-fg-3" />
        <div className="min-w-0 flex-1">
          <p className="text-[14px] font-semibold text-fg">{t("dvr.frames.title")}</p>
          <p className="mt-1 text-[12px] leading-snug text-fg-3">{t("dvr.frames.lead")}</p>
          <ol className="mt-3 space-y-2.5">
            {frames.causes.map((c, i) => {
              const words = causeWords(t, c, frames.facts)
              const list = formatList(c.fix.map((change) => fixText(t, change)))
              return (
                <li key={c.kind} className={cn("flex gap-2.5", i > 0 && "border-t border-white/[0.06] pt-2.5")}>
                  <span className="w-3.5 shrink-0 pt-px text-[12px] font-semibold tabular-nums text-fg-3">{formatNumber(i + 1)}</span>
                  <div className="min-w-0 flex-1">
                    <p className="text-[12.5px] leading-relaxed text-fg" dir="auto">{words.what}</p>
                    <p className="mt-0.5 text-[12px] leading-relaxed text-fg-2" dir="auto">{words.fix}</p>
                    {c.fix.length > 0 &&
                      (c.applied ? (
                        <div className="mt-2 flex flex-wrap items-center gap-x-2 gap-y-1">
                          <span className="inline-flex items-center gap-1.5 text-[12px] text-[#7ee6bf]" dir="auto">
                            <Check className="size-3.5 shrink-0" />
                            {t("dvr.frames.applied", { list })}
                          </span>
                          <button type="button" disabled={playing || busy} title={playing ? t("dvr.frames.closeGame") : undefined} onClick={() => void fix(c.kind, true)} className={quiet}>
                            {t("dvr.frames.undo")}
                          </button>
                        </div>
                      ) : (
                        <div className="mt-2 flex flex-wrap items-center gap-x-2.5 gap-y-1">
                          <button type="button" disabled={playing || busy} title={playing ? t("dvr.frames.closeGame") : undefined} onClick={() => void fix(c.kind, false)} className={button}>
                            {t("dvr.frames.apply")}
                          </button>
                          <span className="text-[11.5px] leading-snug text-fg-3" dir="auto">
                            {t("dvr.frames.changes", { list })}
                          </span>
                        </div>
                      ))}
                  </div>
                </li>
              )
            })}
          </ol>
        </div>
        <button
          type="button"
          onClick={() => {
            localStorage.setItem(FRAMES_HIDDEN + repo, String(s.at))
            setHidden(s.at)
          }}
          aria-label={t("dvr.frames.hide")}
          title={t("dvr.frames.hide")}
          className="grid size-7 shrink-0 place-items-center rounded-md text-fg-3 transition hover:bg-white/[0.08] hover:text-fg"
        >
          <X className="size-4" />
        </button>
      </div>
    </div>
  )
}

export function PerfCard({ p }: { p: Project }) {
  const t = useT()
  const view = usePerf(p.repo)
  const [history, setHistory] = useState(false)
  const [hidden, setHidden] = useState(() => Number(localStorage.getItem(HIDDEN + p.repo) ?? 0))
  if (!view) return null
  const newest = view.sessions[0]
  const frames = newest ? <FramesCard repo={p.repo} s={newest} playing={view.playing} /> : null
  const last = view.sessions.find((s) => s.verdict.kind !== "unmeasured") ?? null
  const historyButton = view.sessions.length > 0 && (
    <button type="button" onClick={() => setHistory(true)} className="inline-flex items-center gap-1.5 text-[12.5px] font-semibold text-fg-2 underline-offset-2 hover:text-fg hover:underline">
      <ListOrdered className="size-3.5" />
      {t("dvr.perf.sessions")}
    </button>
  )
  const dialog = <PerfHistory open={history} onOpenChange={setHistory} sessions={view.sessions} />
  if (view.test) {
    return (
      <>
        <TestCard repo={p.repo} test={view.test} playing={view.playing} extra={historyButton} />
        {frames}
        {dialog}
      </>
    )
  }
  if (!last) return dialog
  const v = last.verdict
  if (v.kind === "drop" && hidden !== last.at) {
    return (
      <>
        <div role="status" className={cn(card, "border-[#f6cf7f]/30 bg-[#f6cf7f]/[0.07]")}>
          <div className="flex items-start gap-3">
            <Gauge className="mt-0.5 size-5 shrink-0 text-[#f6cf7f]" />
            <div className="min-w-0 flex-1">
              <p className="text-[14px] font-semibold text-fg">{t("dvr.perf.drop.title")}</p>
              <p className="mt-1 text-[12.5px] leading-relaxed text-fg-2">{lastLine(t, last)}</p>
              <p className="mt-1.5 text-[12.5px] leading-relaxed text-fg-2" dir="auto">
                {v.changes.length ? t("dvr.perf.drop.since", { mods: formatList(v.changes.map((c) => changeText(t, c))) }) : t("dvr.perf.drop.none")}
              </p>
              <FallNote s={last} />
              {last.settings_moved && <p className="mt-1.5 text-[12px] text-fg-3">{t("dvr.perf.last.moved")}</p>}
              {v.changes.length > 0 && <p className="mt-1.5 text-[12px] leading-snug text-fg-3">{t("dvr.perf.drop.testHint")}</p>}
              <div className="mt-3 flex flex-wrap items-center gap-2">
                {v.changes.length > 0 && (
                  <button type="button" onClick={() => void perfStep(p.repo, "start")} className="inline-flex items-center gap-1.5 rounded-[10px] bg-white/[0.12] px-3.5 py-2 text-[13px] font-semibold text-fg transition hover:bg-white/[0.18]">
                    <FlaskConical className="size-4" />
                    {t("dvr.perf.drop.test")}
                  </button>
                )}
                {historyButton}
              </div>
            </div>
            <button
              type="button"
              onClick={() => {
                localStorage.setItem(HIDDEN + p.repo, String(last.at))
                setHidden(last.at)
              }}
              aria-label={t("dvr.perf.drop.hide")}
              title={t("dvr.perf.drop.hide")}
              className="grid size-7 shrink-0 place-items-center rounded-md text-fg-3 transition hover:bg-white/[0.08] hover:text-fg"
            >
              <X className="size-4" />
            </button>
          </div>
        </div>
        {frames}
        {dialog}
      </>
    )
  }
  const line = lastLine(t, last)
  return (
    <>
      <div className="flex w-full items-start gap-2.5 text-[12.5px] leading-relaxed text-fg-2">
        <Activity className="mt-0.5 size-4 shrink-0 text-fg-3" />
        <div className="min-w-0">
          <span>{line}</span> {historyButton}
          <FallNote s={last} />
          {last.settings_moved && <p className="text-[12px] text-fg-3">{t("dvr.perf.last.moved")}</p>}
        </div>
      </div>
      {frames}
      {dialog}
    </>
  )
}

function TestCard({ repo, test, playing, extra }: { repo: string; test: PerfTestView; playing: boolean; extra?: React.ReactNode }) {
  const t = useT()
  const button = "inline-flex items-center gap-1.5 rounded-[10px] bg-white/[0.12] px-3.5 py-2 text-[13px] font-semibold text-fg transition hover:bg-white/[0.18] disabled:opacity-50"
  const quiet = "rounded-[10px] px-3 py-2 text-[13px] font-semibold text-fg-2 transition hover:bg-white/[0.08] hover:text-fg disabled:opacity-50"
  let title: string
  let body: React.ReactNode
  let actions: React.ReactNode
  const last = test.results[test.results.length - 1]
  switch (test.phase) {
    case "running":
      title = t("dvr.perf.test.title", { step: formatNumber(test.step) })
      body = (
        <>
          {test.note === "interrupted" && <p>{t("dvr.perf.test.interrupted")}</p>}
          {test.note === "short" && <p>{t("dvr.perf.test.short")}</p>}
          {test.cancel ? <p>{t("dvr.perf.test.stopping")}</p> : <TestStep test={test} />}
        </>
      )
      actions = !test.cancel && (
        <button type="button" onClick={() => void perfStep(repo, "stop")} className={button}>
          {t("dvr.perf.test.stop")}
        </button>
      )
      break
    case "found": {
      const name = test.culprit?.name ?? ""
      title = test.kept_off ? t("dvr.perf.test.ended") : t("dvr.perf.test.found", { name })
      body = test.kept_off ? <p>{t("dvr.perf.test.keptOff", { name })}</p> : <p>{t("dvr.perf.test.foundBody", { with: fps(test.bad), without: fps(last?.fps ?? test.base) })}</p>
      actions = test.kept_off ? (
        <>
          <button type="button" disabled={playing} onClick={() => void perfStep(repo, "put_back")} className={button}>
            {t("dvr.perf.test.putBack")}
          </button>
          <button type="button" onClick={() => void perfStep(repo, "dismiss")} className={quiet}>
            {t("dvr.perf.test.done")}
          </button>
        </>
      ) : (
        <>
          <button type="button" disabled={playing} onClick={() => void perfStep(repo, "keep_off")} className={button}>
            {t("dvr.perf.test.keepOff")}
          </button>
          <button type="button" onClick={() => void perfStep(repo, "dismiss")} className={quiet}>
            {t("dvr.perf.test.keepOn")}
          </button>
        </>
      )
      break
    }
    case "not_mods":
      title = t("dvr.perf.test.notMods")
      body = <p>{t("dvr.perf.test.notModsBody")}</p>
      break
    case "several":
      title = t("dvr.perf.test.several")
      body = <p dir="auto">{t("dvr.perf.test.severalBody", { mods: formatList(test.suspects.map((s) => s.name)) })}</p>
      break
    case "changed":
      title = t("dvr.perf.test.ended")
      body = <p>{t("dvr.perf.test.changedBody")}</p>
      break
    case "stopped":
      title = t("dvr.perf.test.ended")
      body = <p>{t("dvr.perf.test.stoppedBody")}</p>
      break
  }
  if (test.phase !== "running" && test.phase !== "found") {
    actions = (
      <button type="button" onClick={() => void perfStep(repo, "dismiss")} className={button}>
        {t("dvr.perf.test.done")}
      </button>
    )
  }
  return (
    <div role="status" className={cn(card, "border-[#7ee6bf]/25 bg-[#7ee6bf]/[0.06]")}>
      <div className="flex items-start gap-3">
        <FlaskConical className="mt-0.5 size-5 shrink-0 text-[#7ee6bf]" />
        <div className="min-w-0 flex-1 space-y-1.5 text-[12.5px] leading-relaxed text-fg-2">
          <p className="text-[14px] font-semibold text-fg" dir="auto">{title}</p>
          {body}
          {test.skipped.length > 0 && <p dir="auto">{t("dvr.perf.test.skipped", { mods: formatList(test.skipped) })}</p>}
          {test.stuck.length > 0 && <p className="break-all" dir="auto">{t("dvr.perf.test.stuck", { files: test.stuck.join(", ") })}</p>}
          {test.results.length > 0 && (
            <ul className="space-y-0.5 text-[12px] text-fg-3">
              {test.results.map((r) => (
                <li key={r.step} dir="auto">
                  {t("dvr.perf.test.step", { step: formatNumber(r.step), mods: formatList(r.off), fps: fps(r.fps), result: r.back ? t("dvr.perf.test.back") : t("dvr.perf.test.still") })}
                </li>
              ))}
            </ul>
          )}
          <div className="flex flex-wrap items-center gap-2 pt-1.5">
            {actions}
            {extra}
          </div>
        </div>
      </div>
    </div>
  )
}

function TestStep({ test }: { test: PerfTestView }) {
  const t = useT()
  return (
    <>
      <p dir="auto">{t("dvr.perf.test.next", { mods: formatList(test.off) })}</p>
      <p>{t("dvr.perf.test.how")}</p>
    </>
  )
}

function verdictWord(t: ReturnType<typeof useT>, v: PerfVerdict): string {
  switch (v.kind) {
    case "unmeasured":
      return t("dvr.perf.row.verdict.unmeasured")
    case "short":
      return t("dvr.perf.row.verdict.short")
    case "first":
      return t("dvr.perf.row.verdict.first")
    case "test":
      return t("dvr.perf.row.verdict.test", { step: formatNumber(v.step) })
    case "steady":
      return v.pct >= 5 ? t("dvr.perf.row.verdict.faster", { pct: pct(v.pct) }) : t("dvr.perf.row.verdict.same")
    case "drop":
      return t("dvr.perf.row.verdict.drop", { pct: pct(v.pct) })
  }
}

function PerfHistory({ open, onOpenChange, sessions }: { open: boolean; onOpenChange: (open: boolean) => void; sessions: PerfSession[] }) {
  const t = useT()
  return (
    <Dialog open={open} onOpenChange={onOpenChange} title={t("dvr.perf.historyTitle")} description={t("dvr.perf.historyLead")} className="w-[min(640px,calc(100vw-48px))]">
      {sessions.length === 0 ? (
        <p className="pb-4 text-body text-fg-3">{t("dvr.perf.historyEmpty")}</p>
      ) : (
        <ul className="space-y-2 pb-4">
          {sessions.map((s) => {
            const on = s.mods.filter((m) => m.on)
            return (
              <li key={s.at} className="rounded-lg border border-line bg-fill-1 px-4 py-3">
                <div className="flex flex-wrap items-baseline gap-x-3 gap-y-0.5">
                  <span className="text-body font-medium text-fg">{sessionWhen(s.at)}</span>
                  {s.version && <span className="font-mono text-caption text-fg-3" dir="ltr">{t("dvr.perf.row.version", { version: s.version })}</span>}
                  <span className={cn("ms-auto text-caption font-semibold", s.verdict.kind === "drop" ? "text-[#f6cf7f]" : "text-fg-3")}>{verdictWord(t, s.verdict)}</span>
                </div>
                {s.stats && (
                  <div className="mt-1.5 space-y-0.5 text-secondary text-fg-2">
                    <p className="tabular-nums">
                      <span className="font-semibold text-fg">{t("dvr.perf.row.fps", { median: fps(s.stats.median), mean: num1(s.stats.mean) })}</span> · {t("dvr.perf.row.time", { time: duration(s.stats.secs) })}
                    </p>
                    <p className="text-caption text-fg-3 tabular-nums">{t("dvr.perf.row.numbers", { prep: num1(s.stats.prep), gpu: num1(s.stats.gpu), draws: formatNumber(s.stats.draws) })}</p>
                  </div>
                )}
                {s.fall && <p className="mt-1 text-caption text-fg-3">{t("dvr.perf.row.fall", { time: duration(s.fall.into), before: fps(s.fall.before), after: fps(s.fall.after) })}</p>}
                <p className="mt-1 text-caption text-fg-3" dir="auto">{on.length ? t("dvr.perf.row.mods", { mods: formatList(on.map((m) => m.name)) }) : t("dvr.perf.row.noMods")}</p>
              </li>
            )
          })}
        </ul>
      )}
    </Dialog>
  )
}

export function PerfPlayDialog() {
  const t = useT()
  const repo = useStore((s) => (s.dialog?.kind === "perf" ? s.dialog.repo : null))
  const view = usePerfStore((s) => (repo ? (s.views[repo] ?? null) : null))
  const close = () => useStore.getState().open(null)
  const test = view?.test
  return (
    <Dialog
      open={!!repo && !!test}
      onOpenChange={(open) => !open && close()}
      title={test ? t("dvr.perf.test.title", { step: formatNumber(test.step) }) : ""}
      description={t("dvr.perf.test.lead")}
      footer={
        repo && (
          <>
            <Button
              variant="primary"
              onClick={() => {
                close()
                void startPlay(repo, { cacheAsked: true, perfAsked: true })
              }}
            >
              {t("dvr.perf.test.play")}
            </Button>
            <Button
              variant="ghost"
              onClick={() => {
                close()
                void perfStep(repo, "stop")
              }}
            >
              {t("dvr.perf.test.stop")}
            </Button>
          </>
        )
      }
    >
      {test && (
        <div className="space-y-1.5 pb-2 text-body text-fg-2">
          {test.note === "interrupted" && <p>{t("dvr.perf.test.interrupted")}</p>}
          {test.note === "short" && <p>{t("dvr.perf.test.short")}</p>}
          <TestStep test={test} />
        </div>
      )}
    </Dialog>
  )
}
