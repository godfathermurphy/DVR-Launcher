import type { Achievements } from "@/lib/types"

export interface AchievementRow {
  id: number
  title: string
  text: string
  percent: number
  at: number | null
}

export function rowsOf(titles: string[], texts: string[], reached: Achievements["reached"]): AchievementRow[] {
  const known = new Map(reached.map((r) => [r.id, r]))
  const rows = titles.map((title, i) => {
    const got = known.get(i + 1)
    return { id: i + 1, title, text: texts[i] ?? "", percent: got?.percent ?? 0, at: got?.at ?? null }
  })
  const rank = (r: AchievementRow) => (r.percent >= 100 ? 0 : r.percent > 0 ? 1 : 2)
  return rows.sort((a, b) => rank(a) - rank(b) || (b.at ?? 0) - (a.at ?? 0) || b.percent - a.percent || a.id - b.id)
}
