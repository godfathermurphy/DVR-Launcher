import type { OnlineView, PublicServer } from "@/lib/types"

export function reachable(servers: PublicServer[], view: Pick<OnlineView, "adapters" | "port">) {
  const have = new Set((view.port?.installed ?? []).map((m) => m.id))
  const usable = (id: string) => have.has(id) || view.adapters.some((a) => a.id === id && !a.in_catalog)
  const missing = new Map<string, number>()
  const open = servers.filter((s) => {
    if (usable(s.adapter)) return true
    missing.set(s.adapter, (missing.get(s.adapter) ?? 0) + 1)
    return false
  })
  return { open, missing: [...missing].map(([id, count]) => ({ id, count })) }
}

export function shownServers(servers: PublicServer[], query: string, mod: string) {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  return servers.filter((s) => (mod === "all" || s.adapter === mod) && words.every((w) => s.name.toLowerCase().includes(w)))
}
