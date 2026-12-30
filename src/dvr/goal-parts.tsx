import { useEffect, useState } from "react"
import { ArrowLeft, ArrowRight, Check, CircleCheck, CircleDashed, CircleMinus, CircleX, Gauge, Loader2, Scale, Sparkles, Undo2, type LucideIcon } from "lucide-react"
import { formatNumber, useT } from "@/i18n"
import { act } from "@/lib/api"
import { useStore } from "@/lib/store"
import type { GoalCheck, GoalId, GoalLine, GoalPlan, GoalResult, GoalWord, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { GOAL_IDS, ordered, useGoalWords, WORD_TONE } from "./goal-words"

const GOAL_ICON: Record<GoalId, LucideIcon> = { picture: Sparkles, balanced: Scale, performance: Gauge }
const WORD_ICON: Record<GoalWord, LucideIcon> = { fits: CircleCheck, edge: CircleMinus, no: CircleX, unknown: CircleDashed }
const FIRST_LINES = 6
const FIRST_MINE = 4

export function GoalCards({ goal, plans, applied, onPick }: { goal: GoalId; plans: GoalPlan[]; applied: GoalId | null; onPick(goal: GoalId): void }) {
  const t = useT()
  return (
    <div role="radiogroup" aria-label={t("dvr.tune.choose")} className="grid gap-2.5 sm:grid-cols-3">
      {GOAL_IDS.map((id) => {
        const plan = plans.find((found) => found.goal === id)
        const on = goal === id
        const Icon = GOAL_ICON[id]
        const word = plan?.check.word
        const WordIcon = word ? WORD_ICON[word] : null
        return (
          <button
            key={id}
            type="button"
            role="radio"
            aria-checked={on}
            onClick={() => onPick(id)}
            className={cn(
              "flex min-w-0 flex-col rounded-[14px] border p-3.5 text-start outline-none transition focus-visible:shadow-[0_0_0_2px_var(--color-focus)]",
              on ? "border-[var(--dvr-accent)] bg-white/[0.07]" : "border-white/[0.08] bg-white/[0.025] hover:bg-white/[0.055]",
            )}
          >
            <span className="flex w-full items-center gap-2">
              <Icon className={cn("size-4 shrink-0", on ? "text-[var(--dvr-accent-text)]" : "text-fg-3")} />
              <span className="min-w-0 flex-1 truncate text-[14.5px] font-semibold text-fg">{t(`dvr.tune.goal.${id}`)}</span>
            </span>
            <span className="mt-1.5 flex-1 text-[12px] leading-snug text-fg-3">{t(`dvr.tune.goalHint.${id}`)}</span>
            {word && WordIcon && (
              <span className={cn("mt-3 flex w-full items-center gap-1.5 text-[12px] font-semibold", WORD_TONE[word])}>
                <WordIcon className="size-3.5 shrink-0" />
                <span className="min-w-0 flex-1">{t(`dvr.tune.check.word.${word}`)}</span>
                {applied === id && <span className="shrink-0 rounded-md bg-white/[0.1] px-1.5 py-0.5 text-[10.5px] text-fg-2">{t("dvr.tune.active")}</span>}
              </span>
            )}
          </button>
        )
      })}
    </div>
  )
}

function Tick({ on, label, onChange }: { on: boolean; label: string; onChange(): void }) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={on}
      aria-label={label}
      onClick={onChange}
      className={cn(
        "mt-px grid size-5 shrink-0 cursor-pointer place-items-center rounded-md border outline-none transition focus-visible:shadow-[0_0_0_2px_var(--color-focus)]",
        on ? "border-[var(--dvr-accent)] bg-[var(--dvr-accent)] text-[var(--dvr-on-accent)]" : "border-white/25 hover:border-white/45",
      )}
    >
      {on && <Check className="size-3.5" strokeWidth={3} />}
    </button>
  )
}

export function GoalLines({ lines, taken, onTake }: { lines: GoalLine[]; taken: string[]; onTake(keys: string[]): void }) {
  const t = useT()
  const words = useGoalWords()
  const [all, setAll] = useState(false)
  const sorted = ordered(lines)
  const mine = lines.filter((line) => line.mine)
  const shown = all ? sorted : [...sorted.filter((line) => !line.mine).slice(0, FIRST_LINES), ...mine.slice(0, FIRST_MINE)]
  const Arrow = document.documentElement.dir === "rtl" ? ArrowLeft : ArrowRight
  const toggle = (key: string) => onTake(taken.includes(key) ? taken.filter((k) => k !== key) : [...taken, key])
  if (lines.length === 0) return <p className="rounded-xl bg-black/20 px-3.5 py-3 text-[13px] text-fg-2">{t("dvr.tune.nothing")}</p>
  return (
    <section>
      <div className="mb-2 flex items-baseline justify-between gap-3">
        <h5 className="text-[12.5px] font-semibold text-fg-2">{t("dvr.tune.changes")}</h5>
        <span className="text-[12px] tabular-nums text-fg-4" dir="ltr">{`${formatNumber(taken.length)} / ${formatNumber(lines.length)}`}</span>
      </div>
      <ul className="divide-y divide-white/[0.06] overflow-hidden rounded-xl bg-black/20">
        {shown.map((line, i) => {
          const on = taken.includes(line.key)
          const from = words.value(line, line.from)
          const why = shown[i - 1]?.why === line.why ? "" : words.why(line)
          return (
            <li key={line.key} className="flex gap-3 px-3.5 py-2.5">
              <Tick on={on} label={words.name(line.key)} onChange={() => toggle(line.key)} />
              <div className={cn("min-w-0 flex-1 transition-opacity", !on && "opacity-60")}>
                <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-[13px]">
                  <span className="min-w-0 flex-1 truncate text-fg">{words.name(line.key)}</span>
                  {line.mine && <span className="shrink-0 rounded-md border border-white/20 px-1.5 py-px text-[10.5px] font-semibold text-fg-2">{t("dvr.tune.mine")}</span>}
                  {from && (
                    <>
                      <bdi className="shrink-0 text-fg-4">{from}</bdi>
                      <Arrow className="size-3.5 shrink-0 text-fg-4" />
                    </>
                  )}
                  <bdi className="shrink-0 rounded-md bg-white/[0.09] px-2 py-0.5 font-semibold text-fg">{words.value(line, line.to)}</bdi>
                </div>
                {why && <p className="mt-1 text-[11.5px] leading-snug text-fg-3">{why}</p>}
              </div>
            </li>
          )
        })}
      </ul>
      {shown.length < sorted.length && (
        <button type="button" onClick={() => setAll(true)} className="mt-2 text-[12.5px] font-semibold text-fg-2 underline-offset-2 hover:text-fg hover:underline">
          {t("dvr.tune.showAll", { n: formatNumber(sorted.length) })}
        </button>
      )}
      {mine.length > 0 && (
        <div className="mt-2.5 flex flex-wrap items-center gap-x-3 gap-y-1 text-[12px] text-fg-3">
          <span>{t("dvr.tune.mineNote")}</span>
          {mine.some((line) => !taken.includes(line.key)) && (
            <button type="button" onClick={() => onTake(lines.map((line) => line.key))} className="font-semibold text-fg-2 underline-offset-2 hover:text-fg hover:underline">
              {t("dvr.tune.takeMine")}
            </button>
          )}
        </div>
      )}
    </section>
  )
}

export function GoalCheckPanel({ check, busy }: { check: GoalCheck; busy: boolean }) {
  const t = useT()
  const words = useGoalWords()
  const Icon = WORD_ICON[check.word]
  return (
    <section aria-live="polite" className="rounded-xl border border-white/[0.08] bg-white/[0.03] px-4 py-3.5">
      <div className="flex items-center gap-2.5">
        <h5 className="flex-1 text-[12.5px] font-semibold text-fg-2">{t("dvr.tune.check.title")}</h5>
        {busy && <Loader2 className="size-3.5 animate-spin text-fg-4" />}
        <span className={cn("flex items-center gap-1.5 text-[14px] font-bold", WORD_TONE[check.word])}>
          <Icon className="size-4 shrink-0" />
          {t(`dvr.tune.check.word.${check.word}`)}
        </span>
      </div>
      <ul className="mt-2.5 space-y-1.5 text-[12.5px] leading-relaxed text-fg-2">
        {check.reasons.map((r) => {
          const Dot = WORD_ICON[r.word]
          return (
            <li key={r.id} className="flex gap-2">
              <Dot className={cn("mt-[3px] size-3.5 shrink-0", WORD_TONE[r.word])} />
              <span>{words.reason(r)}</span>
            </li>
          )
        })}
        {words.frames(check.frames).map((line, i) => (
          <li key={line} className="flex gap-2">
            <Gauge className={cn("mt-[3px] size-3.5 shrink-0", i === 0 ? WORD_TONE[check.frames.source === "none" ? "unknown" : check.frames.word] : "text-fg-4")} />
            <span>{line}</span>
          </li>
        ))}
      </ul>
      <p className="mt-2 text-[11.5px] text-fg-4">{t("dvr.tune.check.frames.real")}</p>
    </section>
  )
}

const RESULT_TONE: Record<GoalResult["kind"], GoalWord> = { yes: "fits", even: "unknown", no: "no", changed: "unknown", short: "unknown", first: "unknown", waiting: "unknown" }

export function GoalResultPanel({ result, busy, onUndo, onTry, onKeep, className }: { result: GoalResult; busy: boolean; onUndo(): void; onTry(goal: GoalId): void; onKeep?(): void; className?: string }) {
  const t = useT()
  const words = useGoalWords()
  const tone = RESULT_TONE[result.kind]
  const Icon = result.kind === "waiting" ? Gauge : WORD_ICON[result.kind === "even" ? "edge" : tone]
  const [first, ...rest] = words.result(result)
  const button = "rounded-[9px] bg-white/[0.1] px-3 py-1.5 text-[12.5px] font-semibold text-fg transition hover:bg-white/[0.16] disabled:opacity-50"
  const quiet = "rounded-[9px] px-2.5 py-1.5 text-[12.5px] font-semibold text-fg-2 transition hover:bg-white/[0.08] hover:text-fg disabled:opacity-50"
  return (
    <section role="status" className={cn("rounded-[14px] border border-white/[0.09] bg-white/[0.035] p-4", className)}>
      <div className="flex items-start gap-3">
        <Icon className={cn("mt-0.5 size-5 shrink-0", WORD_TONE[tone])} />
        <div className="min-w-0 flex-1">
          <p className="text-[14px] font-semibold text-fg">{t(`dvr.tune.result.title.${result.kind}`)}</p>
          <p className="mt-0.5 text-[11.5px] text-fg-3">{t(`dvr.tune.goal.${result.goal}`)}</p>
          <p className="mt-1.5 text-[13px] leading-relaxed text-fg">{first}</p>
          {rest.length > 0 && (
            <ul className="mt-1 space-y-0.5 text-[12px] leading-relaxed text-fg-3">
              {rest.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          )}
          {(result.next.length > 0 || onKeep) && (
            <div className="mt-3 flex flex-wrap items-center gap-2">
              {result.next.map((next) =>
                next === "undo" ? (
                  <button key={next} type="button" disabled={busy} onClick={onUndo} className={cn(button, "inline-flex items-center gap-1.5")}>
                    <Undo2 className="size-3.5" />
                    {t("dvr.tune.result.undo")}
                  </button>
                ) : (
                  <button key={next} type="button" disabled={busy} onClick={() => onTry(next)} className={button}>
                    {t(next === "balanced" ? "dvr.tune.result.tryBalanced" : "dvr.tune.result.tryPerformance")}
                  </button>
                ),
              )}
              {onKeep && (
                <button type="button" disabled={busy} onClick={onKeep} className={quiet}>
                  {t("dvr.tune.result.keep")}
                </button>
              )}
            </div>
          )}
        </div>
      </div>
    </section>
  )
}

const SEEN = "dvr.goal.seen."
const TOLD: GoalResult["kind"][] = ["yes", "even", "no", "changed"]

export const resultMark = (r: GoalResult) => `${r.at}.${r.kind}`

export function useGoalResult(p: Project) {
  const [result, setResult] = useState<GoalResult | null>(null)
  const [seen, setSeen] = useState(() => localStorage.getItem(SEEN + p.repo))
  const [turn, setTurn] = useState(0)
  const generation = useStore((s) => s.snap?.job.generation ?? 0)
  const running = useStore((s) => !!s.snap?.job.running)
  const wanted = p.installed && !!p.launch_profile
  useEffect(() => {
    if (!wanted || running) return
    let live = true
    act<GoalResult | null>({ type: "goal_result", repo: p.repo })
      .then((found) => live && setResult(found ?? null))
      .catch(() => live && setResult(null))
    return () => {
      live = false
    }
  }, [p.repo, wanted, generation, running, turn])
  const hide = () => {
    if (!result) return
    localStorage.setItem(SEEN + p.repo, resultMark(result))
    setSeen(resultMark(result))
  }
  const told = result && TOLD.includes(result.kind) && seen !== resultMark(result) ? result : null
  return { result: wanted ? told : null, hide, refresh: () => setTurn((n) => n + 1) }
}
