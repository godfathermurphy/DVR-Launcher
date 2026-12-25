import type { Project } from "@/lib/types"

export type Family = "larp" | "mandy" | "victory" | "darner"

export const FAMILY_NAMES: Record<Family, string> = { larp: "LarpCity", mandy: "Mandy", victory: "VIctory", darner: "Darner" }

const RULES: [Family, RegExp][] = [
  ["darner", /\bdarner\b/i],
  ["mandy", /\bmandy\b/i],
  ["larp", /\b(larp(city)?|vodka|tequila|whiskey|cnf|minixs|larp-amd)\b/i],
  ["victory", /\b(n?victory|vitoria(br)?|victoryx|revictory|victibard|vividia|foxhound)\b/i],
]

export function familyOf(p: Pick<Project, "repo" | "name" | "summary">): Family | null {
  const repo = p.repo.replace(/[_/.-]/g, " ")
  for (const [family, rule] of RULES) {
    if (rule.test(repo) || rule.test(p.name)) return family
  }
  const summary = p.summary.toLowerCase()
  if (/\b(fork of|built on|based on)\b[^.]{0,40}\b(vodka|larp(city)?)\b/.test(summary) || /\bvodka fork\b/.test(summary)) return "larp"
  if (/\b(fork of|built on|based on)\b[^.]{0,40}\bvictory\b/.test(summary)) return "victory"
  return null
}
