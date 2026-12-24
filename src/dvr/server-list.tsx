import { useCallback, useDeferredValue, useEffect, useMemo, useState } from "react"
import { invoke } from "@tauri-apps/api/core"
import { Loader2, Lock, LogIn, RefreshCw, Search, Users } from "lucide-react"
import { useT } from "@/i18n"
import { inTauri } from "@/lib/api"
import type { OnlineView, PublicServer, PublicServers } from "@/lib/types"
import { cn } from "@/lib/utils"
import { reachable, shownServers } from "./server-rows"

const PAGE = 40

async function fetchServers(): Promise<PublicServers> {
  if (!inTauri) return (await import("@/dev/mock-online")).mockServers()
  return invoke<PublicServers>("public_servers")
}

export function ServerList({ view, onPick }: { view: OnlineView; onPick(text: string): void }) {
  const t = useT()
  const [list, setList] = useState<PublicServers | null>(null)
  const [busy, setBusy] = useState(false)
  const [query, setQuery] = useState("")
  const [mod, setMod] = useState<string>("all")
  const [most, setMost] = useState(PAGE)
  const find = useDeferredValue(query)
  const nameOf = (id: string) => view.adapters.find((a) => a.id === id)?.name ?? id
  const refresh = useCallback(async () => {
    setBusy(true)
    const next = await fetchServers().catch(() => null)
    setList((old) => next ?? old ?? { servers: [], failed: ["all"] })
    setBusy(false)
  }, [])
  useEffect(() => void refresh(), [refresh])
  useEffect(() => setMost(PAGE), [find, mod])
  const split = useMemo(() => reachable(list?.servers ?? [], view), [list, view.adapters, view.port?.installed])
  const shown = useMemo(() => shownServers(split.open, find, mod), [split, find, mod])
  const mods = useMemo(() => [...new Set(split.open.map((s) => s.adapter))], [split])
  if (!list) return <div className="grid h-40 place-items-center text-fg-3"><Loader2 className="size-5 animate-spin" /></div>
  return (
    <div className="grid gap-3">
      <div className="flex flex-wrap items-center gap-2">
        <label className="flex h-10 min-w-[200px] flex-1 items-center gap-2 rounded-xl bg-black/25 px-3 ring-1 ring-white/10 focus-within:ring-white/30">
          <Search className="size-4 shrink-0 text-fg-4" />
          <input value={query} onChange={(e) => setQuery(e.target.value.slice(0, 80))} placeholder={t("dvr.online.servers.search")} aria-label={t("dvr.online.servers.search")} className="min-w-0 flex-1 bg-transparent text-[13px] text-fg outline-none" />
        </label>
        {mods.length > 1 && ["all", ...mods].map((id) => (
          <button key={id} type="button" aria-pressed={mod === id} onClick={() => setMod(id)} className={cn("h-9 rounded-full border px-3.5 text-[12.5px] transition", mod === id ? "border-[rgb(var(--dvr-accent-rgb)/0.60)] bg-[var(--dvr-accent-soft)] text-fg" : "border-white/10 text-fg-3 hover:text-fg")}>
            {id === "all" ? t("dvr.online.servers.all") : <bdi>{nameOf(id)}</bdi>}
          </button>
        ))}
        <button type="button" disabled={busy} onClick={() => void refresh()} aria-label={t("dvr.online.servers.refresh")} title={t("dvr.online.servers.refresh")} className="grid size-10 place-items-center rounded-xl bg-white/[0.06] text-fg-2 hover:bg-white/[0.12] disabled:opacity-50"><RefreshCw className={cn("size-4", busy && "animate-spin")} /></button>
      </div>
      {split.missing.map((m) => <p key={m.id} className="text-[12px] leading-relaxed text-fg-3">{t("dvr.online.servers.needsMod", { mod: nameOf(m.id), count: m.count })}</p>)}
      {list.failed.length > 0 && <p className="text-[12px] leading-relaxed text-amber-200/80">{list.failed.includes("all") ? t("dvr.online.servers.noneAnswered") : t("dvr.online.servers.notAnswered", { mod: list.failed.map(nameOf).join(", ") })}</p>}
      {shown.length === 0 ? <p className="py-8 text-center text-[13px] text-fg-3">{t("dvr.online.servers.empty")}</p> : (
        <ul className="grid max-h-[min(430px,42vh)] gap-1.5 overflow-y-auto pe-1">
          {shown.slice(0, most).map((s) => <ServerRow key={s.text} s={s} mod={nameOf(s.adapter)} onPick={onPick} />)}
          {shown.length > most && <li><button type="button" onClick={() => setMost((n) => n + PAGE)} className="h-9 w-full rounded-xl bg-white/[0.05] text-[12.5px] text-fg-2 hover:bg-white/[0.10]">{t("dvr.online.servers.more", { count: shown.length - most })}</button></li>}
        </ul>
      )}
      <p className="text-[11.5px] leading-relaxed text-fg-4">{t("dvr.online.servers.note")}</p>
    </div>
  )
}

function ServerRow({ s, mod, onPick }: { s: PublicServer; mod: string; onPick(text: string): void }) {
  const t = useT()
  return (
    <li className="flex items-center gap-3 rounded-xl bg-white/[0.03] px-3.5 py-2.5 ring-1 ring-white/[0.06]">
      <div className="min-w-0 flex-1">
        <p className="flex items-center gap-1.5 text-[13px] font-medium text-fg">{s.locked && <Lock className="size-3.5 shrink-0 text-fg-3" aria-label={t("dvr.online.servers.locked")} />}<bdi className="truncate" title={s.name}>{s.name}</bdi></p>
        <p className="mt-0.5 flex flex-wrap gap-x-2 text-[11.5px] text-fg-3"><bdi>{mod}</bdi><bdi>{s.version}</bdi>{s.kind !== "any" && <span>{t(`dvr.online.servers.kind.${s.kind}`)}</span>}{s.official && <span>{t("dvr.online.servers.official")}</span>}</p>
      </div>
      <span className="flex shrink-0 items-center gap-1.5 text-[12.5px] tabular-nums text-fg-2" dir="ltr"><Users className="size-3.5 text-fg-4" />{s.players} / {s.max}</span>
      <button type="button" onClick={() => onPick(s.text)} className="flex h-8 shrink-0 items-center gap-1.5 rounded-lg bg-white/[0.08] px-3 text-[12.5px] font-medium text-fg hover:bg-white/[0.14]"><LogIn className="size-3.5 rtl:-scale-x-100" />{t("dvr.online.servers.pick")}</button>
    </li>
  )
}
