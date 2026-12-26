import { FolderInput, HardDriveDownload } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import { NvHint } from "./nv-dialog"
import { PlacePicker, usePlaces } from "./place-picker"

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase()

export function PlaceDialog({ repo, moving, onClose }: { repo: string; moving: boolean; onClose(): void }) {
  const t = useT()
  const alias = useAlias()
  const snap = useStore((s) => s.snap)!
  const { view, place, setPlace } = usePlaces(repo, moving)
  const p = allProjects(snap).find((q) => q.repo === repo)
  if (!p) return null
  const name = alias(p).name
  const busy = snap.job.running || (moving && snap.active_builds > 0)
  const stays = moving && !!view && !!place && same(place, view.current)
  const go = () => {
    if (!place) return
    onClose()
    void run(moving ? { type: "move_port", repo, place } : { type: "install", repo, place })
  }
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t(moving ? "dvr.place.moveTitle" : "dvr.place.installTitle", { name })}
      description={t(moving ? "dvr.place.moveLead" : "dvr.place.installLead")}
      footer={
        <>
          <Button variant="primary" disabled={!place || busy || stays} onClick={go}>
            {moving ? <FolderInput /> : <HardDriveDownload />} {moving ? t("dvr.place.move") : t("common.install")}
          </Button>
          <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
        </>
      }
    >
      <PlacePicker view={view} place={place} onPlace={setPlace} moving={moving} />
      {moving && <NvHint repo={repo} />}
    </Dialog>
  )
}
