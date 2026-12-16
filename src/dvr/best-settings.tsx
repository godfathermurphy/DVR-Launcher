import { useEffect, useState } from "react"
import { AnimatePresence, motion } from "motion/react"
import { ArrowLeft, ArrowRight, Check, Cpu, Gauge, Loader2, MemoryStick, Monitor, Sparkles, Undo2, Wand2 } from "lucide-react"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import dvrMessages from "@/i18n/messages/en/dvr"
import { run } from "@/lib/store"
import type { AutoTuneView, CardFile, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { isExtra, isPicture, isUntested, PRODUCTS, WORDS } from "@/features/library/larp-game-settings"
import { refreshPortSettings, useValueLabel } from "@/features/library/port-settings"

type WhyKey = keyof typeof dvrMessages.tune.why
type AlsoKey = keyof typeof dvrMessages.tune.also
const isWhy = (key: string): key is WhyKey => key in dvrMessages.tune.why
const isPortField = (key: string): key is keyof typeof dvrMessages.portSettings.fields => key in dvrMessages.portSettings.fields
const isAlso = (key: string): key is AlsoKey => key in dvrMessages.tune.also

const STEP_MS = 260

export function BestSettingsButton({ p, onChanged, quiet = false, className }: { p: Project; onChanged?(): void; quiet?: boolean; className?: string }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  return (
    <>
      <button type="button" onClick={() => setOpen(true)} className={cn("flex h-12 items-center justify-center gap-2.5 rounded-xl px-6 text-[15px] font-bold", quiet ? "bg-white/[0.08] text-fg backdrop-blur transition hover:bg-white/[0.14]" : "dvr-primary", className)}>
        <Wand2 className="size-[18px]" />
        {t("dvr.tune.button")}
      </button>
      {open && <BestSettingsDialog p={p} onClose={() => setOpen(false)} onChanged={onChanged} />}
    </>
  )
}

export function BeautyButton({ p, small = false, className }: { p: Project; small?: boolean; className?: string }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className={cn(
          small
            ? "flex h-9 items-center gap-2 rounded-lg border border-[var(--dvr-accent-line)] px-3 text-[12.5px] font-semibold text-[var(--dvr-accent-text)] transition hover:bg-[var(--dvr-accent-soft)]"
            : "dvr-primary flex h-11 items-center justify-center gap-2.5 rounded-xl px-5 text-[14.5px] font-bold",
          className,
        )}
      >
        <Sparkles className={small ? "size-3.5" : "size-[18px]"} />
        {small ? t("dvr.beauty.tuneFor") : t("dvr.beauty.button")}
      </button>
      {open && <BestSettingsDialog p={p} beauty onClose={() => setOpen(false)} />}
    </>
  )
}

export function BestSettingsCard({ project: p, onChanged }: { project: Project; onChanged?(): void }) {
  const t = useT()
  return (
    <section className="rounded-2xl border border-[var(--dvr-accent-line,rgb(255_255_255/0.1))] bg-[rgb(var(--dvr-accent-rgb,140_90_255)/0.06)] p-5">
      <h4 className="text-[16px] font-semibold text-fg">{t("dvr.tune.title")}</h4>
      <p className="mt-1.5 text-[13px] leading-relaxed text-fg-2">{t("dvr.tune.lead")}</p>
      <BestSettingsButton p={p} onChanged={onChanged} className="mt-4 w-full sm:w-auto" />
      <p className="mt-3 text-[11.5px] text-fg-4">{t("dvr.tune.source")}</p>
    </section>
  )
}

function BestSettingsDialog({ p, onClose, onChanged, beauty = false }: { p: Project; onClose(): void; onChanged?(): void; beauty?: boolean }) {
  const t = useT()
  const [view, setView] = useState<AutoTuneView | null>(null)
  const [shown, setShown] = useState(0)
  const [phase, setPhase] = useState<"scan" | "review" | "done">("scan")
  const [busy, setBusy] = useState(false)
  const [goal, setGoal] = useState<"steady" | "beauty">(beauty ? "beauty" : "steady")
  const [loading, setLoading] = useState(false)

  useEffect(() => {
    let live = true
    setLoading(true)
    void run<AutoTuneView>({ type: "auto_tune", repo: p.repo, beauty: goal === "beauty" }).then((found) => {
      if (!live) return
      setLoading(false)
      if (found) setView(found)
    })
    return () => {
      live = false
    }
  }, [p.repo, goal])

  const getting = phase === "done" && !!view?.files?.some((f) => f.state === "getting")
  useEffect(() => {
    if (!getting) return
    const id = setInterval(() => {
      void run<AutoTuneView>({ type: "auto_tune", repo: p.repo, beauty: goal === "beauty" }).then((found) => {
        if (found) setView(found)
      })
    }, 2000)
    return () => clearInterval(id)
  }, [getting, p.repo, goal])

  useEffect(() => {
    if (phase !== "scan" || !view) return
    const id = setInterval(() => setShown((n) => n + 1), STEP_MS)
    return () => clearInterval(id)
  }, [phase, view])

  const scan = view
    ? [
        { icon: Gauge, label: t("dvr.tune.scan.gpu"), value: view.gpu || "—" },
        { icon: MemoryStick, label: t("dvr.tune.scan.vram"), value: view.vram_gb > 0 ? `${Math.round(view.vram_gb)} GB` : "—" },
        { icon: MemoryStick, label: t("dvr.tune.scan.ram"), value: view.ram_gb > 0 ? `${Math.round(view.ram_gb)} GB` : "—" },
        { icon: Cpu, label: t("dvr.tune.scan.threads"), value: view.threads > 0 ? String(view.threads) : "—" },
        { icon: Monitor, label: t("dvr.tune.scan.display"), value: view.display ? `${view.display[0]} × ${view.display[1]}` : "—" },
      ]
    : []

  useEffect(() => {
    if (phase === "scan" && view && shown > scan.length) setPhase("review")
  }, [phase, view, shown, scan.length])

  const portValue = useValueLabel()
  const name = (key: string) => (isPicture(key) ? t(`larp.picture.${key}.label`) : isExtra(key) ? t(`dvr.larpx.${key}.label`) : isUntested(key) ? t(`larp.untestedOptions.${key}`) : key === "hdr" ? "HDR" : isPortField(key) ? t(`dvr.portSettings.fields.${key}`) : key)
  const value = (v: string) => {
    if (v.toLowerCase() === "default") return t("larp.default")
    const word = WORDS[v.toLowerCase()]
    if (word) return t(`larp.values.${word}`)
    return PRODUCTS[v.toLowerCase()] ?? v.replace(/^(\d+)x(\d+)$/, "$1 × $2")
  }
  const why = (key: string) => (isWhy(key) ? t(`dvr.tune.why.${key}`) : "")

  const r = p.reshade
  const lookTo = goal === "beauty" && view?.beauty && view.look && r?.installed && r.on && r.look === "none" ? view.look : null
  const apply = async () => {
    setBusy(true)
    const next = await run<AutoTuneView>({ type: "apply_auto_tune", repo: p.repo, beauty: goal === "beauty" })
    if (next && lookTo) await run({ type: "reshade_look", repo: p.repo, look: lookTo })
    setBusy(false)
    if (!next) return
    setView(next)
    setPhase("done")
    void refreshPortSettings(p.repo)
    onChanged?.()
  }
  const undo = async () => {
    setBusy(true)
    const next = await run<AutoTuneView>({ type: "undo_auto_tune", repo: p.repo }, t("dvr.tune.undone"))
    setBusy(false)
    if (!next) return
    void refreshPortSettings(p.repo)
    onChanged?.()
    onClose()
  }

  const changes = view?.changes ?? []
  const footer =
    phase === "scan" ? null : phase === "done" ? (
      <div className="flex w-full items-center justify-between gap-3">
        <button type="button" disabled={busy} onClick={() => void undo()} className="flex h-10 items-center gap-2 rounded-lg px-3 text-[13.5px] text-fg-2 transition hover:bg-white/[0.07] hover:text-fg disabled:opacity-50">
          <Undo2 className="size-4" />
          {t("dvr.tune.undo")}
        </button>
        <button type="button" onClick={onClose} className="dvr-primary h-10 rounded-lg px-5 text-[14px] font-semibold">{t("common.close")}</button>
      </div>
    ) : (
      <div className="flex w-full items-center justify-between gap-3">
        {view?.undo ? (
          <button type="button" disabled={busy} onClick={() => void undo()} className="flex h-10 items-center gap-2 rounded-lg px-3 text-[13.5px] text-fg-2 transition hover:bg-white/[0.07] hover:text-fg disabled:opacity-50">
            <Undo2 className="size-4" />
            {t("dvr.tune.undo")}
          </button>
        ) : (
          <span />
        )}
        <div className="flex items-center gap-2">
          <button type="button" onClick={onClose} className="h-10 rounded-lg px-4 text-[14px] text-fg-2 transition hover:bg-white/[0.07] hover:text-fg">{(changes.length || view?.budget_forced || lookTo) && view?.applies ? t("common.cancel") : t("common.close")}</button>
          {view?.applies && (changes.length > 0 || view.budget_forced || lookTo) && (
            <button type="button" disabled={busy || loading} onClick={() => void apply()} className="dvr-primary flex h-10 items-center gap-2 rounded-lg px-5 text-[14px] font-semibold disabled:opacity-60">
              {busy ? <Loader2 className="size-4 animate-spin" /> : <Check className="size-4" />}
              {t("dvr.tune.apply")}
            </button>
          )}
        </div>
      </div>
    )

  const Arrow = document.documentElement.dir === "rtl" ? ArrowLeft : ArrowRight

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("dvr.tune.title")} eyebrow={<bdi>{p.name}</bdi>} footer={footer} className="max-w-[640px]">
      {phase !== "scan" ? (
        <div className="flex flex-wrap gap-1.5">
          {scan.map((row) => (
            <span key={row.label} title={row.label} className="inline-flex items-center gap-1.5 rounded-md bg-white/[0.06] px-2 py-1 text-[12px] text-fg-2">
              <row.icon className="size-3.5 text-fg-4" />
              <bdi>{row.value}</bdi>
            </span>
          ))}
        </div>
      ) : (
      <ul className="space-y-1.5">
        {scan.map((row, i) => {
          const visible = i < shown
          const checked = i < shown - 1 || phase !== "scan"
          return (
            <motion.li key={row.label} initial={false} animate={{ opacity: visible ? 1 : 0.25 }} className="flex items-center gap-3 rounded-lg bg-white/[0.04] px-3 py-2 text-[13px]">
              <row.icon className="size-4 shrink-0 text-fg-3" />
              <span className="min-w-0 flex-1 truncate text-fg-2">{row.label}</span>
              <span className="truncate font-semibold text-fg" dir="ltr">{visible ? row.value : ""}</span>
              <span className="grid size-5 shrink-0 place-items-center">
                {checked ? <Check className="size-4 text-[var(--dvr-accent-text)]" /> : visible ? <Loader2 className="size-4 animate-spin text-fg-3" /> : null}
              </span>
            </motion.li>
          )
        })}
        {!view && (
          <li className="flex items-center gap-2 px-1 py-2 text-[13px] text-fg-3">
            <Loader2 className="size-4 animate-spin" />
            {t("dvr.tune.scanning")}
          </li>
        )}
      </ul>
      )}

      <AnimatePresence>
        {phase !== "scan" && view && (
          <motion.div initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.25, ease: "easeOut" }} className="mt-5 space-y-4">
            {!view.applies ? (
              <p className="text-[13px] text-fg-2">{t("dvr.tune.notHere")}</p>
            ) : (
              <>
                {phase === "review" && (
                  <div>
                    <div className="flex items-center gap-2">
                      <div className="inline-flex rounded-xl bg-white/[0.06] p-1">
                        {(["steady", "beauty"] as const).map((g) => (
                          <button key={g} type="button" onClick={() => setGoal(g)} className={cn("flex h-8 items-center gap-1.5 rounded-lg px-3 text-[12.5px] transition", goal === g ? "bg-[var(--dvr-accent-soft)] font-semibold text-fg" : "text-fg-3 hover:text-fg")}>
                            {g === "beauty" ? <Sparkles className="size-3.5" /> : <Gauge className="size-3.5" />}
                            {t(`dvr.tune.goal.${g}`)}
                          </button>
                        ))}
                      </div>
                      {loading && <Loader2 className="size-4 animate-spin text-fg-3" />}
                    </div>
                    <p className="mt-2 text-[12px] leading-relaxed text-fg-3">{t(`dvr.tune.goalHint.${goal}`)}</p>
                  </div>
                )}
                {phase === "done" && <p className="rounded-lg bg-[var(--dvr-accent)]/15 px-3 py-2.5 text-[13px] font-semibold text-fg">{t("dvr.tune.applied")}</p>}
                <CardFiles files={view.files ?? []} done={phase === "done"} />
                {view.series_s !== null && (
                  <Line label={t("dvr.tune.console")} to={view.series_s ? "Series S" : "Series X"} why={why(view.series_s_why ?? (view.series_s ? "seriesS" : "seriesX"))} />
                )}
                {view.budget_forced && phase === "review" && <Line label={t("dvr.tune.budget")} to={t("dvr.tune.budgetAuto")} why={t("dvr.tune.why.budgetAuto")} />}
                {view.nvidia_cache && phase === "review" && <Line label={t("dvr.tune.nvCache")} to={t("dvr.tune.nvCacheTo")} why={t("dvr.tune.nvCacheWhy")} />}
                {phase === "review" && changes.length === 0 && !view.budget_forced && !lookTo && <p className="text-[13px] text-fg-2">{t("dvr.tune.nothing")}</p>}
                {phase === "review" && lookTo && <Line label={t("dvr.tune.look")} to={t(`dvr.modsHub.reshade.looks.${lookTo}`)} why={t(`dvr.tune.lookWhy.${lookTo}`)} />}
                {phase === "review" && changes.length > 0 && (
                  <div>
                    <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-wide text-fg-3">{t("dvr.tune.changes")}</h5>
                    <ul className="divide-y divide-white/[0.06] overflow-hidden rounded-xl bg-black/20">
                      {changes.map((c) => (
                        <li key={c.key} className="px-3.5 py-2.5">
                          <div className="flex items-center gap-2 text-[13px]">
                            <span className="min-w-0 flex-1 truncate text-fg-2">{name(c.key)}</span>
                            <span className="shrink-0 text-fg-4" dir="ltr">{c.why === "portRule" ? portValue(c.key, c.from) : value(c.from)}</span>
                            <Arrow className="size-3.5 shrink-0 text-fg-4" />
                            <span className="shrink-0 rounded-md bg-[var(--dvr-accent)]/20 px-2 py-0.5 font-semibold text-fg" dir="ltr">{c.why === "portRule" ? portValue(c.key, c.to) : value(c.to)}</span>
                          </div>
                          {why(c.why) && <p className="mt-1 text-[11.5px] text-fg-3">{why(c.why)}</p>}
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                {view.measured && (
                  <p className="text-[12px] text-fg-3" dir="auto">
                    {t("dvr.tune.measured", {
                      fps: view.measured.fps.toFixed(1),
                      low: view.measured.low != null ? view.measured.low.toFixed(1) : "—",
                      vram: view.measured.vram != null ? `${Math.round(view.measured.vram * 100)}%` : "—",
                      busy: view.measured.busy != null ? `${Math.round(view.measured.busy)}%` : "—",
                      minutes: Math.round(view.measured.minutes),
                    })}
                  </p>
                )}
                {(view.advice.length > 0 || view.hags_off) && (
                  <div>
                    <h5 className="mb-2 text-[12px] font-semibold uppercase tracking-wide text-fg-3">{t("dvr.tune.alsoTitle")}</h5>
                    <ul className="space-y-1.5 text-[12.5px] leading-relaxed text-fg-2">
                      {view.hags_off && <li className="text-[#f6cf7f]">{t("dvr.tune.hags")}</li>}
                      {view.advice.filter((a) => isAlso(a.key)).map((a) => (
                        <li key={a.key} className="flex gap-2">
                          <span className="mt-[7px] size-1 shrink-0 rounded-full bg-fg-4" />
                          <span>{t(`dvr.tune.also.${a.key as AlsoKey}`, { value: a.value ?? "" })}</span>
                        </li>
                      ))}
                    </ul>
                  </div>
                )}
                <p className="text-[11px] text-fg-4">{t("dvr.tune.source")}</p>
              </>
            )}
          </motion.div>
        )}
      </AnimatePresence>
    </Dialog>
  )
}

function Line({ label, to, why }: { label: string; to: string; why: string }) {
  return (
    <div className="rounded-xl bg-black/20 px-3.5 py-2.5">
      <div className="flex items-center gap-2 text-[13px]">
        <span className="min-w-0 flex-1 truncate text-fg-2">{label}</span>
        <span className="shrink-0 rounded-md bg-white/[0.08] px-2 py-0.5 font-semibold text-fg" dir="ltr">{to}</span>
      </div>
      {why && <p className="mt-1 text-[11.5px] text-fg-3">{why}</p>}
    </div>
  )
}

function CardFiles({ files, done }: { files: CardFile[]; done: boolean }) {
  const t = useT()
  const names = (state: CardFile["state"] | "notReady") => files.filter((f) => (state === "notReady" ? f.state !== "ready" : f.state === state)).map((f) => f.name)
  if (files.length === 0) return null
  const lines: { key: string; text: string; spin?: boolean }[] = []
  if (!done) {
    const will = names("notReady")
    if (will.length > 0) lines.push({ key: "will", text: t("dvr.tune.filesWill", { names: will.join(", ") }) })
  } else {
    const getting = names("getting")
    const failed = names("failed")
    if (getting.length > 0) lines.push({ key: "getting", text: t("dvr.tune.filesGetting", { names: getting.join(", ") }), spin: true })
    if (failed.length > 0) lines.push({ key: "failed", text: t("dvr.tune.filesFailed", { names: failed.join(", ") }) })
    if (getting.length === 0 && failed.length === 0 && names("notReady").length === 0) lines.push({ key: "ready", text: t("dvr.tune.filesReady") })
  }
  if (lines.length === 0) return null
  return (
    <div className="space-y-1.5 rounded-xl bg-black/20 px-3.5 py-2.5">
      {lines.map((line) => (
        <p key={line.key} className="flex items-start gap-2 text-[12.5px] leading-relaxed text-fg-2">
          {line.spin && <Loader2 className="mt-0.5 size-3.5 shrink-0 animate-spin text-fg-3" />}
          <span>{line.text}</span>
        </p>
      ))}
    </div>
  )
}
