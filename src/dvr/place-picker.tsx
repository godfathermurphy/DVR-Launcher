import { useEffect, useState } from "react"
import { Check, FolderOpen, HardDrive, Loader2, TriangleAlert } from "lucide-react"
import { formatBytes, useT } from "@/i18n"
import { pickFolder } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { DriveView, PlacesView } from "@/lib/types"
import { cn } from "@/lib/utils"

const FOLDER = "DVR Launcher"
const ROOMY = 30e9

const under = (path: string, root: string) => path.toLowerCase().startsWith(root.toLowerCase())

export function driveOf(drives: DriveView[], path: string): DriveView | undefined {
  return drives.filter((d) => under(path, d.root)).sort((a, b) => b.root.length - a.root.length)[0]
}

export function folderIn(chosen: string): string {
  const plain = chosen.trim().replace(/[\\/]+$/, "")
  if (plain.split(/[\\/]/).pop()?.toLowerCase() === FOLDER.toLowerCase()) return plain
  const slash = chosen.includes("/") && !chosen.includes("\\") ? "/" : "\\"
  return `${plain}${slash}${FOLDER}`
}

export function folderOn(view: PlacesView, drive: DriveView): string {
  return under(view.main, drive.root) ? view.main : drive.folder
}

export function firstChoice(view: PlacesView, moving: boolean): string | null {
  if (!moving) return view.suggested
  const now = driveOf(view.drives, view.current)
  const others = view.drives.filter((d) => d !== now)
  const fast = others.filter((d) => d.media !== "HDD" && d.free >= ROOMY)
  const best = (fast.length ? fast : others).sort((a, b) => b.free - a.free)[0]
  return best ? folderOn(view, best) : null
}

export function usePlaces(repo: string | null, moving = false) {
  const [view, setView] = useState<PlacesView | null>(null)
  const [place, setPlace] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    setView(null)
    setPlace(null)
    void run<PlacesView>({ type: "places", repo }).then((next) => {
      if (!live || !next) return
      setView(next)
      setPlace(firstChoice(next, moving))
    })
    return () => {
      live = false
    }
  }, [repo, moving])
  return { view, place, setPlace }
}

function DriveRow({ drive, on, now, best, onPick }: { drive: DriveView; on: boolean; now: boolean; best: boolean; onPick: () => void }) {
  const t = useT()
  const used = drive.total > 0 ? Math.min(1, 1 - drive.free / drive.total) : 0
  const tags = [now && t("dvr.place.current"), drive.system && t("dvr.place.windows"), drive.media].filter(Boolean)
  return (
    <button
      type="button"
      role="radio"
      aria-checked={on}
      onClick={onPick}
      className={cn("flex w-full items-center gap-3 rounded-xl border px-3.5 py-3 text-start transition-colors", on ? "border-[var(--dvr-accent)] bg-[rgb(var(--dvr-accent-rgb)/0.12)]" : "border-white/[0.08] bg-white/[0.03] hover:border-white/20")}
    >
      <HardDrive className={cn("size-5 shrink-0", on ? "text-[var(--dvr-accent-text)]" : "text-fg-3")} />
      <span className="min-w-0 flex-1">
        <span className="flex flex-wrap items-center gap-x-2 gap-y-1">
          <bdi className="text-[14px] font-semibold" dir="ltr">{drive.name ? `${drive.root.replace(/\\$/, "")} ${drive.name}` : drive.root.replace(/\\$/, "")}</bdi>
          {tags.map((tag) => <span key={String(tag)} className="rounded-md bg-white/[0.07] px-1.5 py-0.5 text-[11px] text-fg-3">{tag}</span>)}
          {best && <span className="rounded-md bg-[#35d49a]/15 px-1.5 py-0.5 text-[11px] font-medium text-[#7ee6bf]">{t("dvr.place.best")}</span>}
        </span>
        <span className="mt-2 block h-1.5 overflow-hidden rounded-full bg-white/[0.08]">
          <span className={cn("block h-full rounded-full", drive.free < ROOMY ? "bg-[#ff8a5c]" : "bg-[var(--dvr-accent)]")} style={{ width: `${used * 100}%` }} />
        </span>
        <span className="mt-1.5 block text-[12px] text-fg-3">{t("dvr.place.free", { free: formatBytes(drive.free), total: formatBytes(drive.total) })}</span>
      </span>
      <span className={cn("grid size-5 shrink-0 place-items-center rounded-full border", on ? "border-[var(--dvr-accent)] bg-[var(--dvr-accent)] text-[var(--dvr-on-accent)]" : "border-white/20")}>{on && <Check className="size-3.5" />}</span>
    </button>
  )
}

export function PlacePicker({ view, place, onPlace, moving = false }: { view: PlacesView | null; place: string | null; onPlace: (place: string) => void; moving?: boolean }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  if (!view) {
    return <p className="flex items-center gap-2 py-6 text-[13px] text-fg-3"><Loader2 className="size-4 animate-spin" />{t("dvr.place.looking")}</p>
  }
  const chosen = place ? driveOf(view.drives, place) : undefined
  const now = driveOf(view.drives, view.current)
  const best = firstChoice(view, moving)
  const bestDrive = best ? driveOf(view.drives, best) : undefined
  return (
    <div className="space-y-2">
      <div role="radiogroup" aria-label={t("dvr.place.pick")} className="space-y-2">
        {view.drives.map((d) => (
          <DriveRow key={d.root} drive={d} on={d === chosen} now={moving && d === now} best={d === bestDrive} onPick={() => d !== chosen && onPlace(folderOn(view, d))} />
        ))}
      </div>
      <div className="flex items-center gap-3 pt-1">
        <div className="min-w-0 flex-1">
          {place && !screenshot && (
            <>
              <div className="text-[12px] text-fg-3">{t("dvr.place.goes")}</div>
              <bdi dir="ltr" className="block truncate font-mono text-[12px] text-fg-2 rtl:text-right" title={place}>{place}</bdi>
            </>
          )}
        </div>
        <button
          type="button"
          className="inline-flex h-9 shrink-0 items-center gap-1.5 rounded-xl border border-white/10 px-3 text-[13px] transition hover:bg-white/[0.07]"
          onClick={async () => {
            const dir = await pickFolder(t("dvr.place.pick"))
            if (dir) onPlace(folderIn(dir))
          }}
        >
          <FolderOpen className="size-3.5" />{t("dvr.place.elsewhere")}
        </button>
      </div>
      {chosen && chosen.free < ROOMY && (
        <p className="flex items-start gap-2 text-[12.5px] text-[#ffb38f]"><TriangleAlert className="mt-0.5 size-3.5 shrink-0" />{t("dvr.place.low", { free: formatBytes(chosen.free) })}</p>
      )}
      {chosen?.media === "HDD" && <p className="text-[12.5px] text-fg-3">{t("dvr.place.slow")}</p>}
    </div>
  )
}
