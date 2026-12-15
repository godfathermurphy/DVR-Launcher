import { useEffect, useState } from "react"
import { useShallow } from "zustand/react/shallow"
import { CheckCircle2, Copy, FolderInput, HardDrive, Loader2, MoveRight, Square } from "lucide-react"
import { Dialog } from "@/components/ui/dialog"
import { JobBar } from "@/components/shell/job-progress"
import { formatBytes, formatNumber, useT } from "@/i18n"
import { act } from "@/lib/api"
import { allProjects, scheduleRefresh, useStore } from "@/lib/store"
import type { CacheOffer, CacheWay, JobProgress, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { startPlay } from "@/features/library/primary-action"
import { useTimeLeft } from "./parts"

type Step = { kind: "choose" } | { kind: "working"; generation: number; how: CacheWay } | { kind: "stopped" } | { kind: "failed"; reason: string }

const SPARE = 1 << 30

export function openCacheOffer(repo: string) {
  useStore.getState().open({ kind: "cache", repo })
}

export function CacheCard({ p, className }: { p: Project; className?: string }) {
  const t = useT()
  const busy = useStore((s) => !!s.snap?.job.running)
  const source = p.cache_from?.[0]
  if (!source) return null
  return (
    <button
      type="button"
      disabled={busy}
      onClick={() => openCacheOffer(p.repo)}
      className={cn("flex w-[320px] items-center gap-3 rounded-[14px] border border-[#f6cf7f]/30 bg-[#f6cf7f]/[0.07] px-4 py-3 text-start transition hover:bg-[#f6cf7f]/[0.12] disabled:opacity-50", className)}
    >
      <FolderInput className="size-5 shrink-0 text-[#f6cf7f] rtl:-scale-x-100" />
      <span className="min-w-0">
        <span className="block text-[14px] font-semibold">{t("dvr.cacheOffer.card")}</span>
        <span className="block text-[12px] leading-snug text-fg-3">{source.launcher ? t("dvr.cacheOffer.cardHint", { launcher: source.launcher }) : t("dvr.cacheOffer.cardHintPc")}</span>
      </span>
    </button>
  )
}

export function CacheOfferDialog() {
  const repo = useStore((s) => (s.dialog?.kind === "cache" ? s.dialog.repo : null))
  return repo ? <Offer key={repo} repo={repo} /> : null
}

function Offer({ repo }: { repo: string }) {
  const t = useT()
  const name = useStore((s) => (s.snap ? (allProjects(s.snap).find((p) => p.repo === repo)?.name ?? repo) : repo))
  const listed = useStore((s) => (s.snap ? (allProjects(s.snap).find((p) => p.repo === repo)?.cache_from?.[0] ?? null) : null))
  const job = useStore(
    useShallow((s) => {
      const j = s.snap?.job
      return j ? { running: j.running, generation: j.generation, failed: j.failed, stopped: !!j.stopped, stage: j.stage, progress: j.progress } : null
    }),
  )
  const left = useTimeLeft()
  const [offer, setOffer] = useState<CacheOffer | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const [pick, setPick] = useState(0)
  const [way, setWay] = useState<CacheWay | null>(null)
  const [step, setStep] = useState<Step>({ kind: "choose" })
  const [busy, setBusy] = useState(false)
  const [round, setRound] = useState(0)
  const close = () => useStore.getState().open(null)

  useEffect(() => {
    let gone = false
    setOffer(null)
    setProblem(null)
    act<CacheOffer>({ type: "cache_offer", repo }).then(
      (found) => {
        if (!gone) setOffer(found)
      },
      (error: unknown) => {
        if (!gone) setProblem(String(error))
      },
    )
    return () => {
      gone = true
    }
  }, [repo, round])

  useEffect(() => {
    if (step.kind !== "working" || !job || job.generation !== step.generation || job.running) return
    if (job.stopped) setStep({ kind: "stopped" })
    else if (job.failed) setStep({ kind: "failed", reason: job.stage })
    else {
      useStore.getState().open(null)
      void startPlay(repo, { cacheAsked: true })
    }
  }, [job, step, repo])

  const sources = offer?.sources ?? []
  const source = sources[Math.min(pick, sources.length - 1)] ?? null
  const shown = source ?? listed
  const how: CacheWay = shown?.same_drive && way !== "copy" ? "move" : "copy"
  const blocked = !source || (how === "copy" && !source.room)
  const drive = offer?.drive ?? ""

  const take = async () => {
    if (!source || blocked) return
    setBusy(true)
    try {
      const started = await act<{ generation: number }>({ type: "take_cache", repo, from: source.path, how })
      setStep({ kind: "working", generation: started.generation, how })
    } catch (error) {
      setStep({ kind: "failed", reason: String(error) })
    } finally {
      setBusy(false)
      scheduleRefresh()
    }
  }

  const fresh = async () => {
    setBusy(true)
    try {
      await act({ type: "skip_cache_offer", repo })
    } catch (error) {
      setBusy(false)
      setProblem(String(error))
      return
    }
    close()
    scheduleRefresh()
    void startPlay(repo, { cacheAsked: true })
  }

  const again = () => {
    setStep({ kind: "choose" })
    setWay(null)
    setRound((n) => n + 1)
  }

  const stop = () => {
    void act({ type: "stop" }).then(scheduleRefresh, scheduleRefresh)
  }

  const working = step.kind === "working"
  const lead = shown?.launcher ? t("dvr.cacheOffer.lead", { launcher: shown.launcher }) : t("dvr.cacheOffer.leadPc")
  const ghost = "h-10 rounded-lg px-4 text-[14px] text-fg-2 transition hover:bg-white/[0.07] hover:text-fg disabled:opacity-50"
  const primary = "dvr-primary flex h-10 items-center gap-2 rounded-lg px-5 text-[14px] font-semibold disabled:opacity-60"

  const footer = working ? (
    <div className="flex w-full items-center justify-end gap-2">
      <button type="button" onClick={close} className={ghost}>{t("dvr.cacheOffer.hide")}</button>
      <button type="button" disabled={!job?.running} onClick={stop} className="flex h-10 items-center gap-2 rounded-lg border border-white/10 px-4 text-[14px] font-semibold text-fg-2 transition hover:border-[#ff6b7a]/40 hover:text-[#ffb3bb] disabled:opacity-50">
        <Square className="size-3.5 fill-current" />
        {t("common.stop")}
      </button>
    </div>
  ) : (
    <div className="flex w-full flex-wrap items-center justify-between gap-2">
      <button type="button" disabled={busy} onClick={() => void fresh()} className={ghost}>{t("dvr.cacheOffer.fresh")}</button>
      <div className="flex items-center gap-2">
        <button type="button" onClick={close} className={ghost}>{t("dvr.cacheOffer.later")}</button>
        {step.kind === "choose" ? (
          <button type="button" disabled={busy || blocked || !offer} onClick={() => void take()} className={primary}>
            {busy ? <Loader2 className="size-4 animate-spin" /> : how === "move" ? <MoveRight className="size-4 rtl:-scale-x-100" /> : <Copy className="size-4" />}
            {how === "move" ? t("dvr.cacheOffer.moveAndPlay") : t("dvr.cacheOffer.copyAndPlay")}
          </button>
        ) : (
          <button type="button" onClick={again} className={primary}>{t("dvr.cacheOffer.again")}</button>
        )}
      </div>
    </div>
  )

  return (
    <Dialog open onOpenChange={(open) => !open && close()} eyebrow={<bdi>{name}</bdi>} title={t("dvr.cacheOffer.title")} description={lead} footer={footer} className="max-w-[560px]">
      {working ? (
        <Working how={step.how} progress={job?.generation === step.generation ? job.progress : null} left={left} />
      ) : step.kind === "stopped" ? (
        <p className="rounded-xl bg-white/[0.04] px-4 py-3 text-[13.5px] text-fg-2">{t("dvr.cacheOffer.stopped")}</p>
      ) : step.kind === "failed" ? (
        <p className="rounded-xl border border-[#ff6b7a]/25 bg-[#ff6b7a]/[0.07] px-4 py-3 text-[13.5px] leading-relaxed text-[#ffb3bb]" role="alert">{step.reason}</p>
      ) : problem ? (
        <p className="rounded-xl border border-[#ff6b7a]/25 bg-[#ff6b7a]/[0.07] px-4 py-3 text-[13.5px] leading-relaxed text-[#ffb3bb]" role="alert">{problem}</p>
      ) : !offer ? (
        <p className="flex items-center gap-2 py-2 text-[13px] text-fg-3"><Loader2 className="size-4 animate-spin" />{t("dvr.cacheOffer.measuring")}</p>
      ) : (
        <div className="space-y-4">
          <div role="radiogroup" className="space-y-2">
            {sources.map((s, i) => {
              const on = s === source
              return (
                <button key={s.path} type="button" role="radio" aria-checked={on} onClick={() => setPick(i)} className={cn("flex w-full items-center gap-3 rounded-2xl border px-4 py-3 text-start transition", on ? "border-[rgb(var(--dvr-accent-rgb)/0.6)] bg-[rgb(var(--dvr-accent-rgb)/0.10)]" : "border-white/[0.08] bg-white/[0.02] hover:border-white/20")}>
                  <HardDrive className="size-4 shrink-0 text-fg-3" />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[14px] font-semibold"><bdi>{s.label}</bdi></span>
                    <span className="mt-0.5 block truncate text-[12px] text-fg-3">{s.launcher ? t("dvr.home.from", { launcher: s.launcher }) : t("dvr.home.fromPc")}</span>
                    <span className="mt-0.5 block truncate text-[11.5px] text-fg-4" title={s.path}><bdi>{s.path}</bdi></span>
                  </span>
                  <span className="shrink-0 text-end">
                    <span className="block font-display text-[15px] font-bold tabular-nums"><bdi>{formatBytes(s.bytes)}</bdi></span>
                    <span className="block text-[11.5px] text-fg-3">{t("dvr.cacheOffer.files", { count: s.files })}</span>
                  </span>
                  {sources.length > 1 && on && <CheckCircle2 className="size-5 shrink-0 text-[var(--dvr-accent-text)]" />}
                </button>
              )
            })}
          </div>
          {source && (
            <div role="radiogroup" className={cn("grid gap-2", source.same_drive ? "grid-cols-2" : "grid-cols-1")}>
              {source.same_drive && (
                <Way on={how === "move"} icon={MoveRight} flip title={t("dvr.cacheOffer.move")} hint={t("dvr.cacheOffer.moveHint")} onPick={() => setWay("move")} />
              )}
              <Way
                on={how === "copy"}
                icon={Copy}
                title={t("dvr.cacheOffer.copy")}
                hint={source.room ? t("dvr.cacheOffer.copyHint", { size: formatBytes(source.bytes), drive }) : t("dvr.cacheOffer.noRoom", { need: formatBytes(source.bytes + SPARE), free: formatBytes(offer.free ?? 0), drive })}
                warn={!source.room}
                onPick={() => setWay("copy")}
              />
            </div>
          )}
          {source && !source.same_drive && <p className="text-[12px] text-fg-3">{t("dvr.cacheOffer.otherDrive")}</p>}
        </div>
      )}
    </Dialog>
  )
}

function Way({ on, icon: Icon, flip = false, title, hint, warn = false, onPick }: { on: boolean; icon: typeof Copy; flip?: boolean; title: string; hint: string; warn?: boolean; onPick(): void }) {
  return (
    <button type="button" role="radio" aria-checked={on} onClick={onPick} className={cn("flex min-w-0 flex-col items-start gap-1.5 rounded-2xl border px-4 py-3 text-start transition", on ? "border-[rgb(var(--dvr-accent-rgb)/0.6)] bg-[rgb(var(--dvr-accent-rgb)/0.10)]" : "border-white/[0.08] bg-white/[0.02] hover:border-white/20")}>
      <span className="flex items-center gap-2 text-[14px] font-semibold">
        <Icon className={cn("size-4", flip && "rtl:-scale-x-100", on ? "text-[var(--dvr-accent-text)]" : "text-fg-3")} />
        {title}
      </span>
      <span className={cn("text-[12px] leading-snug", warn ? "text-[#f6cf7f]" : "text-fg-3")}>{hint}</span>
    </button>
  )
}

function Working({ how, progress, left }: { how: CacheWay; progress: JobProgress | null | undefined; left: number | null }) {
  const t = useT()
  const share = progress?.total ? Math.min(1, progress.done / progress.total) : null
  return (
    <div className="space-y-3" role="status" aria-live="polite">
      <p className="flex items-center gap-2 text-[14px] font-semibold">
        <Loader2 className="size-4 animate-spin text-[var(--dvr-accent-text)]" />
        {how === "move" ? t("dvr.cacheOffer.moving") : t("dvr.cacheOffer.copying")}
        {share !== null && <bdi className="ms-auto font-display tabular-nums">{formatNumber(Math.floor(share * 100) / 100, { style: "percent" })}</bdi>}
      </p>
      <JobBar progress={progress} />
      <div className="flex flex-wrap items-center justify-between gap-2 text-[12.5px] text-fg-3">
        {progress?.total ? <span className="tabular-nums">{t("dvr.prep.count", { done: formatBytes(progress.done), total: formatBytes(progress.total) })}</span> : <span />}
        {left !== null && <span>{t("dvr.prep.left", { count: left })}</span>}
      </div>
    </div>
  )
}
