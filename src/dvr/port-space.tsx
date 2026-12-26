import { FolderInput, Loader2, RefreshCw } from "lucide-react"
import { formatBytes, useT } from "@/i18n"
import { useDiskSpace, useSizeParts } from "@/features/settings/use-disk-space"
import { allProjects, useStore } from "@/lib/store"
import { useNvCache } from "./nv-dialog"

const btn = "inline-flex h-8 items-center gap-1.5 rounded-lg border border-white/10 px-2.5 text-[12.5px] transition hover:bg-white/[0.07] disabled:opacity-50"

export function driveName(place: string): string {
  return /^[a-z]:/i.test(place) ? `\u2066${place.slice(0, 2).toUpperCase()}\u2069` : place
}

export function PortSpace() {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const open = useStore((s) => s.open)
  const busy = snap.job.running || snap.active_builds > 0
  const { view, rows, scanning, armed, scan, clear } = useDiskSpace(`${busy}:${snap.settings.workspace}`)
  const parts = useSizeParts()
  const nv = useNvCache(busy)
  const saved = (nv?.ports ?? []).filter((p) => p.place && p.bytes > 0)
  const all = saved.filter((p, i) => !saved.slice(0, i).some((q) => q.shares.includes(p.label))).reduce((sum, p) => sum + p.bytes, 0)
  const movable = new Set(allProjects(snap).filter((p) => p.installed && p.kind !== "local").map((p) => p.repo))
  const biggest = Math.max(1, ...rows.map((row) => row.total))
  return (
    <section className="dvr-card px-6 py-2">
      <div className="flex items-center gap-3 border-b border-white/[0.06] py-3.5">
        <div className="min-w-0 flex-1">
          <h3 className="text-[14px] font-medium">{t("dvr.place.spaceTitle")}</h3>
          <p className="mt-0.5 text-[12.5px] leading-relaxed text-fg-3">{t("dvr.place.spaceHint")}</p>
        </div>
        {view && <span className="shrink-0 text-[13px] tabular-nums text-fg-2">{t("settings.disk.total", { size: formatBytes(view.total_bytes) })}</span>}
        <button type="button" className={btn} disabled={scanning} aria-label={t("common.refresh")} onClick={() => void scan()}>{scanning ? <Loader2 className="size-3.5 animate-spin" /> : <RefreshCw className="size-3.5" />}</button>
      </div>
      {!view && <p className="py-4 text-[13px] text-fg-3">{t("settings.disk.measuring")}</p>}
      {view && rows.length === 0 && <p className="py-4 text-[13px] text-fg-3">{t("settings.disk.empty")}</p>}
      {rows.map((row) => {
        const kept = saved.find((p) => p.repo === row.repo)
        return (
        <div key={row.slug} className="border-b border-white/[0.06] py-3.5 last:border-0">
          <div className="flex items-baseline gap-2">
            <span className="min-w-0 truncate text-[14px] font-medium">{row.label}</span>
            <span className="rounded-md bg-white/[0.07] px-1.5 py-0.5 text-[11px] text-fg-3">{t("dvr.place.on", { drive: driveName(row.place) })}</span>
            <span className="ms-auto shrink-0 text-[14px] font-semibold tabular-nums">{formatBytes(row.total)}</span>
          </div>
          <div className="mt-2 h-1.5 overflow-hidden rounded-full bg-white/[0.08]"><div className="h-full rounded-full bg-[var(--dvr-accent)]" style={{ width: `${Math.max(1, (row.total / biggest) * 100)}%` }} /></div>
          <p className="mt-1.5 text-[12.5px] text-fg-3">{parts(row, formatBytes).join(" · ")}</p>
          {kept && <p className="mt-0.5 text-[12.5px] text-fg-3">{t("dvr.nvCache.row", { size: formatBytes(kept.bytes), drive: driveName(kept.place!) })}</p>}
          <div className="mt-2 flex flex-wrap gap-2">
            {movable.has(row.repo) && <button type="button" className={btn} disabled={busy || scanning} onClick={() => open({ kind: "place", repo: row.repo, moving: true })}><FolderInput className="size-3.5" />{t("dvr.place.menu")}</button>}
            {kept && <button type="button" className={btn} disabled={busy} onClick={() => open({ kind: "nv_cache", repo: row.repo })}><FolderInput className="size-3.5" />{t("dvr.nvCache.menu")}</button>}
            {row.cache > 0 && <button type="button" className={btn} disabled={busy || scanning} onClick={() => void clear("cache", row.repo, `cache:${row.slug}`)}>{armed === `cache:${row.slug}` ? t("common.confirm") : t("settings.disk.clearCache", { size: formatBytes(row.cache) })}</button>}
            {row.previous > 0 && <button type="button" className={btn} disabled={busy || scanning} onClick={() => void clear("previous", row.repo, `previous:${row.slug}`)}>{armed === `previous:${row.slug}` ? t("common.confirm") : t("settings.disk.clearPrevious", { size: formatBytes(row.previous) })}</button>}
          </div>
        </div>
        )
      })}
      {saved.length > 0 && (
        <div className="flex flex-wrap items-center gap-3 border-t border-white/[0.06] py-3.5">
          <div className="min-w-0 flex-1">
            <h4 className="text-[14px] font-medium">{t("dvr.nvCache.title")}</h4>
            <p className="mt-0.5 text-[12.5px] leading-relaxed text-fg-3">{t("dvr.nvCache.sum", { size: formatBytes(all) })}</p>
          </div>
          <button type="button" className={btn} disabled={busy} onClick={() => open({ kind: "nv_cache", repo: null })}><FolderInput className="size-3.5" />{t("dvr.nvCache.pickPorts")}</button>
        </div>
      )}
    </section>
  )
}
