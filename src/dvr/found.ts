import type { FoundSpot, GameOffer, ImportedSettings } from "@/lib/types"

function inside(file: string, folder: string): boolean {
  const norm = (p: string) => p.replace(/[\\/]+$/, "").toLowerCase()
  const root = norm(folder)
  const path = norm(file)
  return root !== "" && (path === root || path.startsWith(`${root}\\`) || path.startsWith(`${root}/`))
}

export function carriedSettings(imported: readonly ImportedSettings[], spot: Pick<FoundSpot, "repo" | "launcher" | "folder">): string {
  return imported
    .filter((i) => i.repo === spot.repo && ((i.launcher !== "" && i.launcher === spot.launcher) || (i.from ?? []).some((file) => inside(file, spot.folder))))
    .flatMap((i) => [...(i.switches ?? []), ...(i.args ? [i.args] : []), ...(i.console ? [i.console === "series-s" ? "Series S" : "Series X"] : [])])
    .join(" · ")
}

export function offerKey(offer: GameOffer | null | undefined, locale: string): string | null {
  return offer ? `${locale}\n${offer.launcher}\n${offer.dir}` : null
}
