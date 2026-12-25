import { ExternalLink, ShieldAlert } from "lucide-react"
import { useEffect, useState } from "react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { PlacePicker, usePlaces } from "@/dvr/place-picker"
import { openLink } from "@/lib/api"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import type { Project } from "@/lib/types"

export function requestInstall(p: Project) {
  const snap = useStore.getState().snap
  const trusted = snap?.settings.trusted.includes(p.repo) ?? false
  if (p.installed || p.kind === "local") void run({ type: "install", repo: p.repo })
  else if (p.custom || p.kind !== "git" || trusted) useStore.getState().open({ kind: "place", repo: p.repo, moving: false })
  else useStore.getState().open({ kind: "trust", repo: p.repo })
}

export function source(p: Project): string {
  return p.web_url ? p.web_url.replace(/^https?:\/\//, "").replace(/\/+$/, "") : p.repo
}

const POINTS = ["check", "changes", "fixes", "unsure"] as const

export function TrustPoints() {
  const t = useT()
  return (
    <div className="mt-4 rounded-lg border border-warn/20 bg-warn/8 px-3.5 py-3">
      <p className="flex items-center gap-2 text-secondary font-medium text-fg">
        <ShieldAlert className="size-4 shrink-0 text-warn" /> {t("dialogs.trust.before")}
      </p>
      <ul className="mt-2 list-disc space-y-1 ps-5 text-secondary text-fg-2">
        {POINTS.map((point) => (
          <li key={point}>{t(`dialogs.trust.points.${point}`)}</li>
        ))}
      </ul>
    </div>
  )
}

export function TrustDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const alias = useAlias()
  const screenshot = useStore((s) => s.screenshot)
  const [agreed, setAgreed] = useState(false)
  const [busy, setBusy] = useState(false)
  const { view, place, setPlace } = usePlaces(repo)
  const p = allProjects(snap).find((q) => q.repo === repo)
  useEffect(() => setAgreed(false), [repo])
  if (!p) return null

  const install = async () => {
    setBusy(true)

    const saved = await run({ type: "trust_project", repo: p.repo })
    setBusy(false)
    if (saved === undefined) return
    onClose()
    void run({ type: "install", repo: p.repo, place: place ?? undefined })
  }

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={alias(p).name}
      title={t("dialogs.trust.title")}
      footer={
        <>
          <Button variant="primary" disabled={!agreed || busy || !view || snap.job.running} onClick={() => void install()}>
            {t("common.install")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <p className="text-body text-fg-2">{t("dialogs.trust.body", { source: source(p) })}</p>
      {p.web_url && !screenshot && (
        <Button
          variant="secondary"
          size="sm"
          className="mt-3"
          onClick={() => openLink(p.web_url!)}
        >
          <ExternalLink /> {t("dialogs.trust.openSource")}
        </Button>
      )}
      <TrustPoints />
      <h3 className="mt-5 text-body font-medium text-fg">{t("dvr.place.pick")}</h3>
      <p className="mt-1 mb-3 text-secondary text-fg-3">{t("dvr.place.installLead")}</p>
      <PlacePicker view={view} place={place} onPlace={setPlace} />
      <label className="mt-5 flex cursor-pointer items-start gap-2.5 text-body text-fg-2">
        <input type="checkbox" checked={agreed} onChange={(e) => setAgreed(e.target.checked)} className="mt-1 size-4" />
        {t("dialogs.trust.accept")}
      </label>
    </Dialog>
  )
}
