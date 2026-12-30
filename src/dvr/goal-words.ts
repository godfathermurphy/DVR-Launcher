import { formatList, formatNumber, useT } from "@/i18n"
import dvrMessages from "@/i18n/messages/en/dvr"
import type { GoalFrames, GoalId, GoalLine, GoalPlan, GoalReason, GoalResult, GoalWord } from "@/lib/types"
import { num1, percent } from "@/features/bench/format"
import { currentKey, isExtra, isPicture, isUntested, PRODUCTS, WORDS } from "@/features/library/larp-game-settings"
import { useValueLabel } from "@/features/library/port-settings"

type T = ReturnType<typeof useT>
type WhyKey = keyof typeof dvrMessages.tune.why
type PortKey = keyof typeof dvrMessages.portSettings.fields
type LookKey = keyof typeof dvrMessages.modsHub.reshade.looks
const isWhy = (key: string): key is WhyKey => key in dvrMessages.tune.why
const isPortField = (key: string): key is PortKey => key in dvrMessages.portSettings.fields
const isLook = (value: string): value is LookKey => value in dvrMessages.modsHub.reshade.looks

export const GOAL_IDS: GoalId[] = ["picture", "balanced", "performance"]
const CONSOLES: Record<string, string> = { "series-s": "Series S", "series-x": "Series X" }
const HELD = 8
const MEMORY_STEP = 0.02

export const WORD_TONE: Record<GoalWord, string> = {
  fits: "text-[#7ee6bf]",
  edge: "text-[#f6cf7f]",
  no: "text-[#ff9aa4]",
  unknown: "text-fg-3",
}

export const defaultPick = (plan: GoalPlan) => plan.lines.filter((line) => !line.mine).map((line) => line.key)

export const ordered = (lines: GoalLine[]) => [...lines.filter((line) => !line.mine), ...lines.filter((line) => line.mine)]

const together = (text: string) => `\u2066${text}\u2069`

export const signed = (pct: number) => together(`${formatNumber(Math.round(pct), { signDisplay: "exceptZero" })}%`)

export function range(t: T, from: number, to: number): string {
  const [a, b] = [num1(from), num1(to)]
  return a === b ? a : t("dvr.tune.range", { from: a, to: b })
}

export function useGoalWords() {
  const t = useT()
  const portValue = useValueLabel()
  const name = (key: string): string => {
    if (key === "look") return t("dvr.tune.look")
    if (key === "console") return t("dvr.tune.console")
    if (key === "budget") return t("dvr.tune.budget")
    if (key === "hdr") return "HDR"
    const now = currentKey(key)
    if (isPicture(now)) return t(`larp.picture.${now}.label`)
    if (isExtra(now)) return t(`dvr.larpx.${now}.label`)
    if (isUntested(now)) return t(`larp.untestedOptions.${now}`)
    if (isPortField(key)) return t(`dvr.portSettings.fields.${key}`)
    return key
  }
  const value = (line: GoalLine, raw: string): string => {
    if (line.key === "look") return isLook(raw) ? t(`dvr.modsHub.reshade.looks.${raw}`) : raw
    if (line.key === "console") return CONSOLES[raw] ?? raw
    if (line.key === "budget") return raw === "auto" ? t("dvr.tune.budgetAuto") : ""
    if (line.port) return portValue(line.key, raw)
    const lower = raw.toLowerCase()
    if (lower === "default") return t("larp.default")
    const word = WORDS[lower]
    if (word) return t(`larp.values.${word}`)
    return PRODUCTS[lower] ?? raw.replace(/^(\d+)x(\d+)$/, "$1 × $2")
  }
  const why = (line: GoalLine) => (isWhy(line.why) ? t(`dvr.tune.why.${line.why}`) : "")
  const reason = (r: GoalReason): string => {
    const gb = formatNumber(r.gb ?? 0)
    const share = percent(r.percent ?? 0)
    switch (r.id) {
      case "cardFits":
      case "consoleX":
      case "output4k":
      case "output1440":
      case "textures":
      case "ramFits":
      case "ramTight":
      case "ramLow":
        return t(`dvr.tune.check.reason.${r.id}`, { gb })
      case "cardRoom":
      case "cardLighter":
      case "cardFull":
        return t(`dvr.tune.check.reason.${r.id}`, { percent: share })
      case "portMissing":
        return t("dvr.tune.check.reason.portMissing", { names: formatList(r.keys.map(name)) })
      case "portFits":
      case "cardUnknown":
      case "radeonX":
        return t(`dvr.tune.check.reason.${r.id}`)
    }
  }
  const bench = (b: NonNullable<GoalFrames["bench"]>) => t("dvr.tune.check.frames.bench", { before: num1(b.before), after: num1(b.after), pct: signed(b.pct) })
  const frames = (f: GoalFrames): string[] => {
    const out: string[] = []
    if (f.source === "none" || f.from == null || f.to == null) out.push(t("dvr.tune.check.frames.none"))
    else if (f.source === "same") out.push(t("dvr.tune.check.frames.same", { range: range(t, f.from, f.to), n: formatNumber(f.sessions) }))
    else out.push(`${t("dvr.tune.check.frames.otherwise", { range: range(t, f.from, f.to) })} ${t(`dvr.tune.check.frames.${f.weight}`)}`)
    if (f.bench) out.push(bench(f.bench))
    if (f.players) out.push(t("dvr.tune.check.frames.players", { fps: num1(f.players.fps), n: formatNumber(f.players.count) }))
    else if (f.cards && f.source !== "same") out.push(t("dvr.tune.check.frames.cards", { card: together(f.cards.card), range: range(t, f.cards.from, f.cards.to), n: formatNumber(f.cards.reports) }))
    return out
  }
  const result = (r: GoalResult): string[] => {
    if (r.kind === "waiting") return [t("dvr.tune.result.waitingBody")]
    if (r.kind === "short") return [t("dvr.tune.result.shortBody")]
    if (r.kind === "changed") return [t("dvr.tune.result.changedBody")]
    if (r.fps == null && r.bench) return [bench(r.bench)]
    const now = num1(r.fps ?? 0)
    if (r.kind === "first" || r.base == null || r.pct == null) return [t("dvr.tune.result.firstBody", { now })]
    const out = [t("dvr.tune.result.body", { now, base: num1(r.base), pct: signed(r.pct) })]
    if (r.kind === "yes" && r.goal === "picture" && r.pct < HELD) out.push(t("dvr.tune.result.held"))
    if (r.expected) out.push(t("dvr.tune.result.expected", { range: range(t, r.expected[0], r.expected[1]) }))
    if (r.low) out.push(t("dvr.tune.result.low", { now: num1(r.low[1]), base: num1(r.low[0]) }))
    if (r.memory && Math.abs(r.memory[1] - r.memory[0]) >= MEMORY_STEP) out.push(t("dvr.tune.result.memory", { now: percent(r.memory[1]), base: percent(r.memory[0]) }))
    if (r.bench) out.push(bench(r.bench))
    if (r.updated) out.push(t("dvr.tune.result.updated"))
    if (r.moved) out.push(t("dvr.tune.result.moved"))
    return out
  }
  return { name, value, why, reason, frames, result }
}
