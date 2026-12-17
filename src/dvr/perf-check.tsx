import { useEffect, useState } from "react"
import { Activity, FlaskConical, Gauge, ListOrdered, X } from "lucide-react"
import { toast } from "sonner"
import { Dialog } from "@/components/ui/dialog"
import { Button } from "@/components/ui/button"
import { formatList, formatNumber, t, useT } from "@/i18n"
import { act } from "@/lib/api"
import { scheduleRefresh, useStore } from "@/lib/store"
import type { PerfAnswer, PerfChange, PerfSession, PerfStep, PerfTestView, PerfVerdict, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { duration, fps, num1, percent, sessionWhen } from "@/features/bench/format"
import { startPlay } from "@/features/library/primary-action"
import { loadPerf, usePerfStore } from "./perf-store"

const HIDDEN = "dvr.perf.hidden."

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

const card = "mt-3 w-[min(420px,100%)] rounded-[14px] border p-4"

export function PerfCard({ p }: { p: Project }) {
  const t = useT()
  const view = usePerf(p.repo)
  const [history, setHistory] = useState(false)
  const [hidden, setHidden] = useState(() => Number(localStorage.getItem(HIDDEN + p.repo) ?? 0))
  if (!view) return null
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
        {dialog}
      </>
    )
  }
  const line = lastLine(t, last)
  return (
    <>
      <div className="mt-3 flex w-[min(420px,100%)] items-start gap-2.5 text-[12.5px] leading-relaxed text-fg-2">
        <Activity className="mt-0.5 size-4 shrink-0 text-fg-3" />
        <div className="min-w-0">
          <span>{line}</span> {historyButton}
          <FallNote s={last} />
          {last.settings_moved && <p className="text-[12px] text-fg-3">{t("dvr.perf.last.moved")}</p>}
        </div>
      </div>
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
