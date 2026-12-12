import { sortProjects } from "@/lib/compat"
import type { Project, Snapshot } from "@/lib/types"

export function sidebarGroups(snap: Pick<Snapshot, "list" | "custom" | "settings">, query: string, filter: number) {
  const s = snap.settings
  const keep = (p: Project) => {
    const text = !query || p.name.toLowerCase().includes(query) || p.repo.toLowerCase().includes(query)
    const card = (name: string) => p.custom || p.gpu.some((g) => g.toLowerCase() === name)
    const tier = p.custom || s.list_tier === 0 || p.listing.tier === (s.list_tier === 1 ? "tracked" : "watchlist")
    
    const taken = s.show_nuked || !p.listing.nuked || p.installed
    return text && tier && taken && (filter === 1 ? card("nvidia") : filter === 2 ? card("amd") : true)
  }
  const every = [...snap.custom, ...snap.list.items].filter(keep)
  const marked = (p: Project) => p.favorite || p.watched
  const listed = sortProjects(snap.list.items.filter((p) => !marked(p) && keep(p)), s.list_sort)
  return [
    { id: "favorites" as const, rows: sortProjects(every.filter((p) => p.favorite), s.list_sort) },
    { id: "watched" as const, rows: sortProjects(every.filter((p) => p.watched && !p.favorite), s.list_sort) },
    { id: "custom" as const, rows: sortProjects(snap.custom.filter((p) => !marked(p) && keep(p)), s.list_sort) },
    { id: "installed" as const, rows: listed.filter((p) => p.installed) },
    { id: "all" as const, rows: listed.filter((p) => !p.installed) },
  ].filter((group) => group.rows.length > 0)
}
