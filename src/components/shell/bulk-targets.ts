import type { BulkKind, Project } from "@/lib/types"

export const pickable = (p: Project) => p.kind !== "local" && !(p.listing.nuked && !p.installed)

export function bulkTargets(kind: BulkKind, projects: Project[]) {
  const ours = projects.filter(pickable)
  if (kind === "install") return ours.filter((p) => !p.installed && p.kind === "git" && !p.listing.nuked)
  if (kind === "update") return ours.filter((p) => p.installed && p.update && !p.listing.nuked)
  if (kind === "warm") return ours.filter((p) => p.installed && !p.standalone)
  return ours.filter((p) => p.installed)
}
