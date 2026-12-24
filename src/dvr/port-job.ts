import type { Project, Snapshot } from "@/lib/types"

type Job = Snapshot["job"]

export function repoOwner(repo: string) {
  return repo.replace(/\/+$/, "").split("/").at(-2) ?? repo
}

export function lastJob(p: Pick<Project, "repo" | "build_job">, job: Job | null): Job | null {
  const own = job?.repo === p.repo ? job : null
  if (!own || !p.build_job) return own ?? p.build_job
  return p.build_job.generation > own.generation ? p.build_job : own
}
