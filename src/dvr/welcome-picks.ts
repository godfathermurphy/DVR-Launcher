import { assess, hardwareFitScore } from "@/lib/compat"
import type { BoardRow, Leaderboard, Project, SystemInfo } from "@/lib/types"

export interface WelcomePick {
  project: Project
  rank: number | null
  fps: number | null
  fpsYours: boolean
  fit: number | null
}

interface Candidate extends WelcomePick {
  row: BoardRow | undefined
  cardOk: boolean
  memoryOk: boolean
}

export function welcomePicks(projects: Project[], board: Leaderboard | null, system: SystemInfo | null, n = 3): WelcomePick[] {
  const rows = board?.yours.rows ?? []
  const candidates: Candidate[] = projects
    .filter((p) => !p.listing.nuked && p.kind === "git")
    .map((p) => {
      const check = assess(p, system)
      const index = rows.findIndex((r) => r.repo === p.repo)
      const row = index >= 0 ? rows[index] : undefined
      return {
        project: p,
        row,
        rank: row && row.fits && !row.taken_down ? index : null,
        fps: row ? (row.fps_yours ?? row.fps) : null,
        fpsYours: row?.fps_yours != null,
        fit: hardwareFitScore(check),
        cardOk: check.gpu.level !== "concern" && (!row || row.fits),
        memoryOk: check.level !== "concern",
      }
    })
    .filter((c) => c.cardOk && !c.row?.taken_down)
  const fitting = candidates.filter((c) => c.memoryOk)
  const pool = fitting.length >= n ? fitting : [...fitting, ...candidates.filter((c) => !c.memoryOk)]
  pool.sort(
    (a, b) =>
      Number(a.rank === null) - Number(b.rank === null) ||
      (a.rank ?? 0) - (b.rank ?? 0) ||
      (b.fit ?? 50) - (a.fit ?? 50) ||
      (b.project.listing.stars ?? 0) - (a.project.listing.stars ?? 0),
  )
  return pool.slice(0, n).map(({ project, rank, fps, fpsYours, fit }) => ({ project, rank, fps, fpsYours, fit }))
}
