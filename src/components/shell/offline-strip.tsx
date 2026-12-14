import { HardDrive } from "lucide-react"
import { Button } from "@/components/ui/button"
import { formatList, useT } from "@/i18n"
import { useStore } from "@/lib/store"
import type { OfflineFolder } from "@/lib/types"

export function OfflineStrip({ onOpen }: { onOpen: () => void }) {
  const t = useT()
  const offline = useStore((s) => s.snap?.offline) ?? []
  if (!offline.length) return null
  const drives = [...new Set(offline.map((f) => f.drive))]
  const what = (f: OfflineFolder) => t(`shell.offline.folders.${f.what}`)
  return (
    <div role="status" className="absolute inset-x-0 bottom-0 z-30 flex items-center gap-3 border-t border-line bg-page/95 px-6 py-3">
      <HardDrive className="size-4 shrink-0 text-warn" aria-hidden />
      <p className="min-w-0 flex-1 text-secondary text-fg-2">
        <span className="font-medium text-fg">{t("shell.offline.title", { drives: formatList(drives) })}</span>{" "}
        {t("shell.offline.body", { folders: formatList(offline.map(what)) })}
      </p>
      <Button size="sm" variant="ghost" onClick={onOpen}>
        {t("shell.offline.change")}
      </Button>
    </div>
  )
}
