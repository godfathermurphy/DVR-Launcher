import { X } from "lucide-react"
import { useEffect, useState } from "react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { PlacePicker, usePlaces } from "@/dvr/place-picker"
import { useT } from "@/i18n"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import type { BulkKind } from "@/lib/types"
import { source, TrustPoints } from "./trust-dialog"

function InstallPlace({ onPlace }: { onPlace: (place: string | null) => void }) {
  const t = useT()
  const { view, place, setPlace } = usePlaces(null)
  useEffect(() => onPlace(place), [onPlace, place])
  return (
    <>
      <h3 className="mt-5 text-body font-medium text-fg">{t("dvr.place.pick")}</h3>
      <p className="mt-1 mb-3 text-secondary text-fg-3">{t("dvr.place.installLead")}</p>
      <PlacePicker view={view} place={place} onPlace={setPlace} />
    </>
  )
}

export function BulkDialog({ action, repos, onClose }: { action: BulkKind; repos: string[]; onClose(): void }) {
  const t = useT()
  const alias = useAlias()
  const snap = useStore((s) => s.snap)!
  const screenshot = useStore((s) => s.screenshot)
  const clearPicks = useStore((s) => s.clearPicks)
  const [chosen, setChosen] = useState(repos)
  const [agreed, setAgreed] = useState(false)
  const [busy, setBusy] = useState(false)
  const [place, setPlace] = useState<string | null>(null)
  const rows = allProjects(snap).filter((p) => chosen.includes(p.repo))
  const untrusted = action === "install" ? rows.filter((p) => !p.custom && !snap.settings.trusted.includes(p.repo)) : []

  const go = async () => {
    setBusy(true)

    for (const p of untrusted) {
      if ((await run({ type: "trust_project", repo: p.repo })) === undefined) {
        setBusy(false)
        return
      }
    }
    onClose()
    clearPicks()
    await run({ type: "start_bulk", kind: action, repos: rows.map((p) => p.repo), place: place ?? undefined })
  }

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t(`dialogs.bulk.title.${action}`)}
      description={t(`dialogs.bulk.description.${action}`)}
      footer={
        <>
          <Button
            variant={action === "uninstall" ? "danger" : "primary"}
            disabled={rows.length === 0 || busy || (untrusted.length > 0 && !agreed)}
            onClick={() => void go()}
          >
            {t("common.confirm")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("dialogs.bulk.back")}
          </Button>
        </>
      }
    >
      <ul className="max-h-64 space-y-1 overflow-y-auto">
        {rows.map((p) => (
          <li key={p.repo} className="flex min-h-9 items-center gap-2 rounded-md bg-fill-1 py-1 pe-1 ps-3">
            <span className="min-w-0 flex-1">
              <span className="block truncate text-body text-fg">{alias(p).name}</span>
              {untrusted.includes(p) && !screenshot && <span className="block truncate text-caption text-fg-3">{source(p)}</span>}
            </span>
            <Button
              variant="ghost"
              size="icon"
              aria-label={t("dialogs.bulk.remove", { name: alias(p).name })}
              onClick={() => setChosen((list) => list.filter((repo) => repo !== p.repo))}
            >
              <X />
            </Button>
          </li>
        ))}
      </ul>
      {action === "install" && <InstallPlace onPlace={setPlace} />}
      {untrusted.length > 0 && (
        <>
          <p className="mt-4 text-body text-fg-2">{t("dialogs.bulk.trust.body")}</p>
          <TrustPoints />
          <label className="mt-5 flex cursor-pointer items-start gap-2.5 text-body text-fg-2">
            <input type="checkbox" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} className="mt-1 size-4" />
            {t("dialogs.bulk.trust.accept")}
          </label>
        </>
      )}
    </Dialog>
  )
}
