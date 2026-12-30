import type { OnlineAdapter, OnlineItem, OnlineReady, OnlineSession, OnlineView, OnlineWant } from "@/lib/types"

export const WANTS: OnlineWant[] = ["story", "servers", "lobby"]
const ERROR_CODES = ["no_mods", "unknown_mod", "host_needs_mod", "host_mod_off", "bad_password", "no_session", "no_token", "no_offer", "no_link", "link_not_installed"] as const
const INVITE_CODES = ["too_big", "not_invite", "damaged", "version", "unknown_mod", "bad_token", "bad_field"] as const

export function errorKey(error: unknown): string {
  const text = String(error).replace(/^Error:\s*/, "")
  const invite = /^online\.invite\.([a-z_]+)$/.exec(text)?.[1]
  if (invite && (INVITE_CODES as readonly string[]).includes(invite)) return `dvr.online.errors.invite.${invite}`
  const code = /^online\.([a-z_]+)$/.exec(text)?.[1]
  if (code && (ERROR_CODES as readonly string[]).includes(code)) return `dvr.online.errors.${code}`
  return "dvr.online.errors.generic"
}

export function pickFor(view: OnlineView | null, want: OnlineWant): { id: string; installed: boolean; in_catalog: boolean }[] {
  return view?.port?.wants.find((w) => w.want === want)?.adapters ?? []
}

export function canPlay(ready: OnlineReady | null): boolean {
  return !!ready && !ready.blocked && ready.ready
}

export function fixable(items: OnlineItem[]): OnlineItem[] {
  const seen = new Set<string>()
  return items.filter((i) => {
    if (!i.fix || seen.has(i.id)) return false
    seen.add(i.id)
    return true
  })
}

export function defaultPicked(items: OnlineItem[]): string[] {
  return fixable(items).filter((i) => i.required).map((i) => i.id)
}

export interface Way {
  want: OnlineWant
  id: string
  installed: boolean
}

export function waysFor(view: OnlineView | null): Way[] {
  const out: Way[] = []
  for (const want of WANTS) {
    const list = pickFor(view, want)
    const best = list.find((a) => a.installed) ?? list.find((a) => a.in_catalog)
    if (best && !out.some((w) => w.id === best.id)) out.push({ want, id: best.id, installed: best.installed })
  }
  return out
}

export function otherWays(view: OnlineView): OnlineAdapter[] {
  const used = new Set(waysFor(view).map((w) => w.id))
  const here = new Set(WANTS.flatMap((want) => pickFor(view, want)).filter((a) => a.installed).map((a) => a.id))
  return view.adapters.filter((a) => here.has(a.id) && !used.has(a.id))
}

export function hostStage(s: Pick<OnlineSession, "invite" | "server">, running: boolean): number {
  if (s.invite) return running ? 3 : 2
  if (s.server && s.server.phase !== "running") return 0
  return 1
}

export function worthSaying(items: OnlineItem[]): OnlineItem[] {
  return items.filter((i) => i.blocks || i.required || i.fix || i.what === "unverified")
}
