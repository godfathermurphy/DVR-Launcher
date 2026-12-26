import { useEffect, useState } from "react"
import { Check, FolderInput, Loader2, ShieldCheck, TriangleAlert } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { formatBytes, useT } from "@/i18n"
import { run, useStore } from "@/lib/store"
import type { NvCacheView, NvPort, PlacesView, Snapshot } from "@/lib/types"
import { cn } from "@/lib/utils"
import { driveOf, firstChoice, PlacePicker } from "./place-picker"

const drive = (path: string) => (/^[a-z]:/i.test(path) ? path.slice(0, 2).toUpperCase() : path)

export function nvidiaPc(snap: Snapshot): boolean {
  return snap.brand.platform === "windows" && !!snap.system?.gpus.some((g) => g.vendor === "NVIDIA")
}

export function useNvCache(until?: unknown): NvCacheView | null | undefined {
  const [view, setView] = useState<NvCacheView | null>()
  useEffect(() => {
    let live = true
    const look = () => void run<NvCacheView | null>({ type: "nv_cache" }).then((next) => live && setView(next ?? null))
    look()
    window.addEventListener("focus", look)
    return () => {
      live = false
      window.removeEventListener("focus", look)
    }
  }, [until])
  return view
}

export function nvPlaces(view: NvCacheView, ports: NvPort[]): PlacesView {
  const here = ports.map((p) => p.place).filter((place): place is string => !!place)
  const together = here.length > 0 && here.every((place) => drive(place) === drive(here[0]!))
  return {
    drives: view.drives,
    current: together ? here[0]! : view.home,
    main: view.home,
    suggested: view.suggested,
    installed: true,
  }
}

export function withPartners(ports: NvPort[], repos: string[]): string[] {
  const labels = new Set(ports.filter((p) => repos.includes(p.repo)).flatMap((p) => p.shares))
  return ports.filter((p) => p.place && (repos.includes(p.repo) || labels.has(p.label))).map((p) => p.repo)
}

export function settled(ports: NvPort[], home: string, place: string): boolean {
  const back = drive(place) === drive(home)
  return ports.every((p) => !p.place || (drive(p.place) === drive(place) && (back || p.home_bytes === 0)))
}

function PortRow({ port, home, on, onPick }: { port: NvPort; home: string; on: boolean; onPick: () => void }) {
  const t = useT()
  const none = !port.place
  const split = !none && port.home_bytes > 0 && drive(port.place!) !== drive(home)
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={on}
      disabled={none}
      onClick={onPick}
      className={cn("flex w-full items-center gap-3 rounded-xl border px-3.5 py-2.5 text-start transition-colors disabled:opacity-60", on ? "border-[var(--dvr-accent)] bg-[rgb(var(--dvr-accent-rgb)/0.12)]" : "border-white/[0.08] bg-white/[0.03] enabled:hover:border-white/20")}
    >
      <span className={cn("grid size-5 shrink-0 place-items-center rounded-md border", on ? "border-[var(--dvr-accent)] bg-[var(--dvr-accent)] text-[var(--dvr-on-accent)]" : "border-white/20")}>{on && <Check className="size-3.5" />}</span>
      <span className="min-w-0 flex-1">
        <span className="flex items-center gap-2">
          <span className="min-w-0 truncate text-[14px] font-medium">{port.label}</span>
          {port.place && <span className="shrink-0 rounded-md bg-white/[0.07] px-1.5 py-0.5 text-[11px] text-fg-3">{t("dvr.place.on", { drive: `\u2066${drive(port.place)}\u2069` })}</span>}
        </span>
        {port.running && <span className="mt-0.5 block text-[12px] text-[#ffb38f]">{t("dvr.nvCache.running")}</span>}
        {none && !port.running && <span className="mt-0.5 block text-[12px] text-fg-3">{t("dvr.nvCache.none")}</span>}
        {port.unplugged && <span className="mt-0.5 block text-[12px] text-[#ffb38f]">{t("dvr.nvCache.unplugged")}</span>}
        {split && <span className="mt-0.5 block text-[12px] text-fg-3">{t("dvr.nvCache.split", { size: formatBytes(port.home_bytes), drive: `\u2066${drive(home)}\u2069` })}</span>}
        {port.shares.length > 0 && !none && <span className="mt-0.5 block text-[12px] text-fg-3">{t("dvr.nvCache.shares", { names: port.shares.join(", ") })}</span>}
      </span>
      {!none && <span className="shrink-0 text-[13px] tabular-nums text-fg-2">{formatBytes(port.bytes)}</span>}
    </button>
  )
}

export function NvHint({ repo }: { repo: string }) {
  const t = useT()
  const open = useStore((s) => s.open)
  const view = useNvCache()
  const port = view?.ports.find((p) => p.repo === repo)
  if (!view || !port?.place || port.bytes === 0) return null
  return (
    <div className="mt-4 flex items-center gap-3 rounded-xl border border-white/[0.08] bg-white/[0.03] px-3.5 py-2.5">
      <p className="min-w-0 flex-1 text-[12.5px] text-fg-2">{t("dvr.nvCache.hint", { size: formatBytes(port.bytes), drive: `\u2066${drive(port.place)}\u2069` })}</p>
      <Button size="sm" onClick={() => open({ kind: "nv_cache", repo })}>{t("dvr.nvCache.menu")}</Button>
    </div>
  )
}

export function NvCacheDialog({ repo, onClose }: { repo: string | null; onClose(): void }) {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const view = useNvCache()
  const [picked, setPicked] = useState<string[] | null>(null)
  const [place, setPlace] = useState<string | null>(null)
  const ports = view?.ports ?? []
  const start = view ? withPartners(ports, repo ? [repo] : ports.map((p) => p.repo)) : []
  const chosen = picked ?? start
  const rows = ports.filter((p) => chosen.includes(p.repo))
  const places = view ? nvPlaces(view, rows) : null
  const goes = place ?? (places && firstChoice(places, true))
  const busy = snap.job.running || snap.active_builds > 0
  const ready = !!view && !!goes && rows.length > 0 && !busy && !settled(rows, view.home, goes)
  const back = !!view && !!goes && !!places && driveOf(places.drives, goes) === driveOf(places.drives, view.home)
  const toggle = (port: NvPort) => {
    const group = withPartners(ports, [port.repo])
    setPicked(chosen.includes(port.repo) ? chosen.filter((r) => !group.includes(r)) : [...new Set([...chosen, ...group])])
  }
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("dvr.nvCache.title")}
      description={t("dvr.nvCache.lead")}
      footer={
        <>
          <Button
            variant="primary"
            disabled={!ready}
            onClick={() => {
              onClose()
              void run({ type: "move_nv_cache", repos: rows.map((p) => p.repo), place: goes! })
            }}
          >
            <FolderInput /> {t("dvr.place.move")}
          </Button>
          <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
        </>
      }
    >
      {view === undefined && <p className="flex items-center gap-2 py-6 text-[13px] text-fg-3"><Loader2 className="size-4 animate-spin" />{t("dvr.nvCache.looking")}</p>}
      {view !== undefined && !ports.some((p) => p.place) && <p className="flex items-start gap-2 py-4 text-[13px] text-fg-2"><TriangleAlert className="mt-0.5 size-4 shrink-0 text-fg-3" />{t(ports.some((p) => p.running) ? "dvr.nvCache.running" : "dvr.nvCache.empty")}</p>}
      {view && places && ports.some((p) => p.place) && (
        <div className="space-y-5">
          <div role="group" aria-label={t("dvr.nvCache.ports")} className="space-y-2">
            <h3 className="text-[13px] font-medium">{t("dvr.nvCache.ports")}</h3>
            {ports.map((p) => <PortRow key={p.repo} port={p} home={view.home} on={chosen.includes(p.repo)} onPick={() => toggle(p)} />)}
          </div>
          <div className="space-y-2">
            <h3 className="text-[13px] font-medium">{t("dvr.place.pick")}</h3>
            <PlacePicker view={places} place={goes ?? null} onPlace={setPlace} moving />
          </div>
          <p className="flex items-start gap-2 text-[12.5px] text-fg-3"><ShieldCheck className="mt-0.5 size-3.5 shrink-0" />{t(back ? "dvr.nvCache.back" : "dvr.nvCache.ask")}</p>
        </div>
      )}
    </Dialog>
  )
}
