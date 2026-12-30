import { assess } from "@/lib/compat"
import type { BoardRow, Leaderboard, Project, SystemInfo } from "@/lib/types"

export interface WelcomePick {
  project: Project
  row: BoardRow
}

export function welcomePicks(projects: Project[], board: Leaderboard | null, system: SystemInfo | null, n = 6): WelcomePick[] {
  const byRepo = new Map(projects.filter((p) => !p.listing.nuked && p.kind === "git").map((p) => [p.repo, p]))
  return (board?.yours.rows ?? [])
    .flatMap((row) => {
      const project = byRepo.get(row.repo)
      return row.proven && project && assess(project, system).level !== "concern" ? [{ project, row }] : []
    })
    .slice(0, n)
}
