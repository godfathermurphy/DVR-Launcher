import { useCallback, useEffect, useRef, useState } from "react"
import { Check, Cpu, Gauge, Loader2, MemoryStick, Monitor, Sparkles, Undo2, Wand2 } from "lucide-react"
import { toast } from "sonner"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import dvrMessages from "@/i18n/messages/en/dvr"
import { run } from "@/lib/store"
import type { AutoTuneView, CardFile, GoalId, GoalsView, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { refreshPortSettings } from "@/features/library/port-settings"
import { GoalCards, GoalCheckPanel, GoalLines, GoalResultPanel, useGoalResult } from "./goal-parts"
import { defaultPick } from "./goal-words"
import { ActionTile, Dial } from "./pictos"

type AlsoKey = keyof typeof dvrMessages.tune.also
const isAlso = (key: string): key is AlsoKey => key in dvrMessages.tune.also

export async function undoGoal(p: Project, t: ReturnType<typeof useT>): Promise<boolean> {
  const done = await run<{ kept: string[] }>({ type: "undo_goal", repo: p.repo })
  if (!done) return false
  toast.success(t(done.kept.length > 0 ? "dvr.tune.undoneKept" : "dvr.tune.undone"))
  void refreshPortSettings(p.repo)
  return true
}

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

export function BestSettingsTile({ p }: { p: Project }) {
  const t = useT()
  const [open, setOpen] = useState(false)
  return (
    <>
      <ActionTile wide className="col-span-2" icon={Wand2} title={t("dvr.tune.button")} text={[t("dvr.share.goals.picture"), t("dvr.share.goals.balanced"), t("dvr.share.goals.performance")].join(" · ")} picture={<Dial />} onClick={() => setOpen(true)} />
      {open && <BestSettingsDialog p={p} onClose={() => setOpen(false)} />}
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
      {open && <BestSettingsDialog p={p} start="picture" onClose={() => setOpen(false)} />}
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

export function GoalResultCard({ p }: { p: Project }) {
  const t = useT()
  const { result, hide, refresh } = useGoalResult(p)
  const [busy, setBusy] = useState(false)
  const [open, setOpen] = useState<GoalId | null>(null)
  const undo = async () => {
    setBusy(true)
    if (await undoGoal(p, t)) refresh()
    setBusy(false)
  }
  return (
    <>
      {result && <GoalResultPanel result={result} busy={busy} onUndo={() => void undo()} onTry={setOpen} onKeep={hide} className="w-full" />}
      {open && (
        <BestSettingsDialog
          p={p}
          start={open}
          onClose={() => {
            setOpen(null)
            refresh()
          }}
        />
      )}
    </>
  )
}

function BestSettingsDialog({ p, start, onClose, onChanged }: { p: Project; start?: GoalId; onClose(): void; onChanged?(): void }) {
  const t = useT()
  const [view, setView] = useState<GoalsView | null>(null)
  const [picked, setPicked] = useState<GoalId | null>(start ?? null)
  const [taken, setTaken] = useState<Partial<Record<GoalId, string[]>>>({})
  const [done, setDone] = useState(false)
  const [busy, setBusy] = useState(false)
  const [loading, setLoading] = useState(true)
  const turn = useRef(0)

  const load = useCallback(
    async (goal?: GoalId, take?: string[]) => {
      const mine = ++turn.current
      setLoading(true)
      const found = await run<GoalsView>({ type: "goals", repo: p.repo, goal, take })
      if (mine !== turn.current) return
      setLoading(false)
      if (found) setView(found)
    },
    [p.repo],
  )
  useEffect(() => {
    void load()
    return () => {
      turn.current += 1
    }
  }, [load])

  const getting = done && !!view?.files?.some((f) => f.state === "getting")
  useEffect(() => {
    if (!getting) return
    const id = setInterval(() => void load(), 2000)
    return () => clearInterval(id)
  }, [getting, load])

  const goal = picked ?? view?.applied ?? "balanced"
  const plan = view?.goals?.find((found) => found.goal === goal) ?? null
  const chosen = plan ? (taken[goal] ?? defaultPick(plan)).filter((key) => plan.lines.some((line) => line.key === key)) : []

  const pick = (next: GoalId) => {
    setPicked(next)
    setDone(false)
    if (taken[next]) void load(next, taken[next])
  }
  const take = (keys: string[]) => {
    setTaken((now) => ({ ...now, [goal]: keys }))
    void load(goal, keys)
  }
  const after = () => {
    void refreshPortSettings(p.repo)
    onChanged?.()
  }
  const apply = async () => {
    if (!plan) return
    setBusy(true)
    turn.current += 1
    const next = await run<GoalsView>({ type: "apply_goal", repo: p.repo, goal, take: plan.lines.filter((line) => chosen.includes(line.key)).map(({ key, to }) => ({ key, to })) })
    setBusy(false)
    setLoading(false)
    if (!next) return
    setTaken({})
    setPicked(goal)
    setView(next)
    setDone(true)
    after()
  }
  const undo = async () => {
    setBusy(true)
    const gone = view?.undo ? await undoGoal(p, t) : !!(await run<AutoTuneView>({ type: "undo_auto_tune", repo: p.repo }, t("dvr.tune.undone")))
    setBusy(false)
    if (!gone) return
    after()
    onClose()
  }

  const canUndo = !!view?.undo || !!view?.undo_old
  const footer = (
    <div className="flex w-full items-center justify-between gap-3">
      {canUndo ? (
        <button type="button" disabled={busy || view?.playing} onClick={() => void undo()} className="flex h-10 min-w-0 items-center gap-2 rounded-lg px-3 text-[13.5px] text-fg-2 transition hover:bg-white/[0.07] hover:text-fg disabled:opacity-50">
          <Undo2 className="size-4 shrink-0" />
          <span className="truncate">{view?.undo ? t("dvr.tune.undo") : t("dvr.tune.undoOld")}</span>
        </button>
      ) : (
        <span />
      )}
      <div className="flex shrink-0 items-center gap-2">
        {!done && plan && plan.lines.length > 0 ? (
          <>
            <button type="button" onClick={onClose} className="h-10 rounded-lg px-4 text-[14px] text-fg-2 transition hover:bg-white/[0.07] hover:text-fg">{t("common.cancel")}</button>
            <button type="button" disabled={busy || view?.playing || chosen.length === 0} onClick={() => void apply()} className="dvr-primary flex h-10 items-center gap-2 rounded-lg px-5 text-[14px] font-semibold disabled:opacity-50">
              {busy ? <Loader2 className="size-4 animate-spin" /> : <Check className="size-4" />}
              {t("dvr.tune.apply")}
            </button>
          </>
        ) : (
          <button type="button" onClick={onClose} className="dvr-primary h-10 rounded-lg px-5 text-[14px] font-semibold">{t("common.close")}</button>
        )}
      </div>
    </div>
  )

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("dvr.tune.title")} eyebrow={<bdi>{p.name}</bdi>} footer={footer} className="w-[min(760px,calc(100vw-48px))]">
      {!view ? (
        <div className="flex items-center gap-2 py-8 text-[13px] text-fg-3">
          {loading && <Loader2 className="size-4 animate-spin" />}
        </div>
      ) : (
        <div className="space-y-4">
          <PcChips view={view} />
          {!view.applies || !view.goals ? (
            <p className="text-[13px] leading-relaxed text-fg-2">{t("dvr.tune.notHere")}</p>
          ) : (
            <>
              {view.playing && <p className="rounded-lg bg-[#f6cf7f]/[0.09] px-3 py-2.5 text-[12.5px] text-[#f6cf7f]">{t("dvr.tune.gameOpen")}</p>}
              {done && <p role="status" className="rounded-lg bg-[#7ee6bf]/[0.1] px-3 py-2.5 text-[13px] font-semibold text-[#7ee6bf]">{t("dvr.tune.applied")}</p>}
              {!done && view.result && view.result.kind !== "waiting" && <GoalResultPanel result={view.result} busy={busy} onUndo={() => void undo()} onTry={pick} />}
              <GoalCards goal={goal} plans={view.goals} applied={view.applied ?? null} onPick={pick} />
              {plan && !done && <GoalLines key={goal} lines={plan.lines} taken={chosen} onTake={take} />}
              <CardFiles files={view.files ?? []} done={done} />
              {view.nvidia_cache && !done && plan && plan.lines.length > 0 && <Line label={t("dvr.tune.nvCache")} to={t("dvr.tune.nvCacheTo")} why={t("dvr.tune.nvCacheWhy")} />}
              {plan && <GoalCheckPanel check={plan.check} busy={loading} />}
              {((view.advice?.length ?? 0) > 0 || view.hags_off) && (
                <section>
                  <h5 className="mb-2 text-[12.5px] font-semibold text-fg-2">{t("dvr.tune.alsoTitle")}</h5>
                  <ul className="space-y-1.5 text-[12.5px] leading-relaxed text-fg-2">
                    {view.hags_off && <li className="text-[#f6cf7f]">{t("dvr.tune.hags")}</li>}
                    {view.advice?.filter((a) => isAlso(a.key)).map((a) => (
                      <li key={a.key} className="flex gap-2">
                        <span className="mt-[7px] size-1 shrink-0 rounded-full bg-fg-4" />
                        <span>{t(`dvr.tune.also.${a.key as AlsoKey}`, { value: a.value ?? "" })}</span>
                      </li>
                    ))}
                  </ul>
                </section>
              )}
              <p className="text-[11px] text-fg-4">{t("dvr.tune.source")}</p>
            </>
          )}
        </div>
      )}
    </Dialog>
  )
}

function PcChips({ view }: { view: GoalsView }) {
  const t = useT()
  const chips = [
    { icon: Gauge, label: t("dvr.tune.scan.gpu"), value: view.gpu },
    { icon: MemoryStick, label: t("dvr.tune.scan.vram"), value: view.vram_gb > 0 ? `${Math.round(view.vram_gb)} GB` : "" },
    { icon: MemoryStick, label: t("dvr.tune.scan.ram"), value: view.ram_gb > 0 ? `${Math.round(view.ram_gb)} GB` : "" },
    { icon: Cpu, label: t("dvr.tune.scan.threads"), value: view.threads > 0 ? String(view.threads) : "" },
    { icon: Monitor, label: t("dvr.tune.scan.display"), value: view.display ? `${view.display[0]} × ${view.display[1]}` : "" },
  ].filter((chip) => chip.value)
  return (
    <div className="flex flex-wrap gap-1.5">
      {chips.map((chip) => (
        <span key={chip.label} title={chip.label} className="inline-flex items-center gap-1.5 rounded-md bg-white/[0.06] px-2 py-1 text-[12px] text-fg-2">
          <chip.icon className="size-3.5 text-fg-4" />
          <bdi dir="ltr">{chip.value}</bdi>
        </span>
      ))}
    </div>
  )
}

function Line({ label, to, why }: { label: string; to: string; why: string }) {
  return (
    <div className="rounded-xl bg-black/20 px-3.5 py-2.5">
      <div className="flex items-center gap-2 text-[13px]">
        <span className="min-w-0 flex-1 truncate text-fg-2">{label}</span>
        <bdi className="shrink-0 rounded-md bg-white/[0.08] px-2 py-0.5 font-semibold text-fg">{to}</bdi>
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
