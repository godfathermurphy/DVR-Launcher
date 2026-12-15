import type { FoundSpot, GameOffer, ImportedSettings } from "@/lib/types"

function inside(file: string, folder: string): boolean {
  const norm = (p: string) => p.replace(/[\\/]+$/, "").toLowerCase()
  const root = norm(folder)
  const path = norm(file)
  return root !== "" && (path === root || path.startsWith(`${root}\\`) || path.startsWith(`${root}/`))
}

type Spot = Pick<FoundSpot, "repo" | "launcher" | "folder">

function forSpot(imported: readonly ImportedSettings[], spot: Spot): ImportedSettings[] {
  return imported.filter((i) => i.repo === spot.repo && ((i.launcher !== "" && i.launcher === spot.launcher) || (i.from ?? []).some((file) => inside(file, spot.folder))))
}

export function carriedSettings(imported: readonly ImportedSettings[], spot: Spot, frameRate: (fps: number) => string): string {
  return forSpot(imported, spot)
    .flatMap((i) => [...(i.switches ?? []), ...(i.frame_rate ? [frameRate(i.frame_rate)] : []), ...(i.args ? [i.args] : []), ...(i.console ? [i.console === "series-s" ? "Series S" : "Series X"] : [])])
    .join(" · ")
}

export function notCarried(imported: readonly ImportedSettings[], spot: Spot): string {
  return [...new Set(forSpot(imported, spot).flatMap((i) => i.not_carried ?? []))].join(" · ")
}

export function offerKey(offer: GameOffer | null | undefined, locale: string): string | null {
  return offer ? `${locale}\n${offer.launcher}\n${offer.dir}` : null
}
