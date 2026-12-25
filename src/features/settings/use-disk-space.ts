import { useCallback, useEffect, useState } from "react"
import { useT } from "@/i18n"
import { run } from "@/lib/store"
import type { StorageView } from "@/lib/types"

export function useDiskSpace(until?: unknown) {
  const t = useT()
  const [view, setView] = useState<StorageView | null>(null)
  const [scanning, setScanning] = useState(false)
  const [armed, setArmed] = useState<string | null>(null)

  const scan = useCallback(async () => {
    setScanning(true)
    const next = await run<StorageView>({ type: "storage_scan" })
    if (next) setView(next)
    setScanning(false)
  }, [])

  useEffect(() => {
    void scan()
  }, [scan, until])

  const clear = async (kind: "cache" | "previous", repo: string, key: string) => {
    if (armed !== key) {
      setArmed(key)
      return
    }
    setArmed(null)
    await run(
      kind === "cache" ? { type: "clear_cache", repo } : { type: "clear_previous", repo },
      kind === "cache" ? t("settings.disk.cacheCleared") : t("settings.disk.previousCleared"),
    )
    await scan()
  }

  const rows = (view?.projects ?? [])
    .map((p) => ({ ...p, total: p.sources + p.builds + p.previous + p.cache + p.saves }))
    .filter((p) => p.total > 0)
    .sort((a, b) => b.total - a.total)
  const freeable = rows.reduce((sum, p) => sum + p.previous + p.cache, 0)
  return { view, rows, freeable, scanning, armed, scan, clear }
}

export function useSizeParts() {
  const t = useT()
  return (row: StorageView["projects"][number], size: (bytes: number) => string) =>
    [
      row.builds > 0 && t("settings.disk.build", { size: size(row.builds) }),
      row.sources > 0 && t("settings.disk.sources", { size: size(row.sources) }),
      row.previous > 0 && t("settings.disk.previous", { size: size(row.previous) }),
      row.cache > 0 && t("settings.disk.cache", { size: size(row.cache) }),
      row.saves > 0 && t("settings.disk.saves", { size: size(row.saves) }),
    ].filter(Boolean)
}
