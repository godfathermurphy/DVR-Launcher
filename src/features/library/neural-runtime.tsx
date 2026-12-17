import { Download, Square, Trash2 } from "lucide-react"
import { useCallback, useEffect, useState } from "react"
import { Button } from "@/components/ui/button"
import { Row } from "@/components/ui/group"
import { Spinner } from "@/components/ui/spinner"
import { blockedFailure, megabytes, neuralShow } from "@/dvr/neural-runtime"
import { useT } from "@/i18n"
import { act } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { NeuralBlocked, NeuralFailureCode, NeuralRuntimeView, NeuralUnavailable, Project } from "@/lib/types"

type T = ReturnType<typeof useT>

function unavailableText(t: T, why: NeuralUnavailable, min: string): string {
  switch (why.reason) {
    case "not_windows":
      return t("dvr.neural.unavailable.not_windows")
    case "wine":
      return t("dvr.neural.unavailable.wine")
    case "no_nvidia":
      return why.card ? t("dvr.neural.unavailable.no_nvidia", { card: why.card }) : t("dvr.neural.unavailable.no_card")
    case "not_rtx":
      return t("dvr.neural.unavailable.not_rtx", { card: why.card })
    case "old_driver":
      return t("dvr.neural.unavailable.old_driver", { min, found: why.found })
    case "no_driver":
      return t("dvr.neural.unavailable.no_driver", { card: why.card, min })
  }
}

function blockedText(t: T, why: NeuralBlocked["why"], path: string): string {
  return t(`dvr.neural.blocked.${why}`, { path })
}

function failureText(t: T, code: NeuralFailureCode, detail: string | null): string {
  switch (code) {
    case "linked":
    case "not_local":
    case "same_folder":
      return blockedText(t, code, detail ?? "")
    case "stopped":
      return t("dvr.neural.stopped")
    default:
      return t(`dvr.neural.failed.${code}`)
  }
}

function packageText(t: T, view: NeuralRuntimeView): string {
  return view.package === "dlss-nr-compat" ? t("dvr.neural.forCompat") : t("dvr.neural.forSigned")
}

export function NeuralRuntimeRow({ project: p }: { project: Project }) {
  const t = useT()
  const fetch = useStore((s) => s.snap?.neural ?? null)
  const [view, setView] = useState<NeuralRuntimeView | null>(null)
  const [busy, setBusy] = useState(false)
  const step = fetch && fetch.repo === p.repo ? fetch.step : null
  const load = useCallback(() => {
    act<NeuralRuntimeView>({ type: "neural_runtime", repo: p.repo })
      .then(setView)
      .catch(() => setView(null))
  }, [p.repo])

  useEffect(load, [load, step])

  const show = neuralShow(view, fetch, p.repo)
  if (show.kind === "hidden") return null

  const get = () => void run({ type: "get_neural_runtime", repo: p.repo })
  const remove = async () => {
    setBusy(true)
    const next = await run<NeuralRuntimeView>({ type: "remove_neural_runtime", repo: p.repo })
    setBusy(false)
    if (next) setView(next)
    else load()
  }
  const removeButton = (
    <Button size="sm" variant="ghost" disabled={busy || !!view?.running} onClick={() => void remove()}>
      <Trash2 /> {t("dvr.neural.remove")}
    </Button>
  )

  if (show.kind === "getting") {
    const got = megabytes(show.got)
    const total = megabytes(show.total)
    const share = show.total > 0 ? Math.min(100, (show.got / show.total) * 100) : 0
    return (
      <Row
        label={t("dvr.neural.label")}
        hint={
          <span className="block">
            <span className="block">{show.connecting ? t("dvr.neural.connecting") : show.whole ? t("dvr.neural.gettingWhole", { got, total }) : t("dvr.neural.getting", { got, total })}</span>
            <span className="mt-2 block h-1 w-full overflow-hidden rounded-full bg-fill-3">
              <span className="block h-full rounded-full bg-accent transition-[width] duration-300" style={{ width: `${share}%` }} />
            </span>
          </span>
        }
      >
        <Spinner />
        <Button size="sm" variant="ghost" onClick={() => void run({ type: "stop_neural_runtime" })}>
          <Square /> {t("dvr.neural.stop")}
        </Button>
      </Row>
    )
  }

  if (show.kind === "unavailable" && show.view.unavailable) {
    return (
      <Row label={t("dvr.neural.label")} hint={unavailableText(t, show.view.unavailable, show.view.min_driver)}>
        {show.removable && removeButton}
      </Row>
    )
  }

  if (show.kind === "blocked" && show.view.blocked) {
    return (
      <Row label={t("dvr.neural.label")} hint={blockedText(t, show.view.blocked.why, show.view.blocked.path)}>
        {show.removable && removeButton}
      </Row>
    )
  }

  if (show.kind === "installed") {
    return (
      <Row
        label={t("dvr.neural.label")}
        hint={
          <span className="block space-y-0.5">
            <span className="block text-fg-2">{t("dvr.neural.installed", { version: show.view.version })}</span>
            <span className="block">{packageText(t, show.view)}</span>
            {show.view.shared && <span className="block">{t("dvr.neural.shared")}</span>}
            {show.view.folder && (
              <span className="block truncate text-fg-4" dir="ltr" title={show.view.folder}>
                {show.view.folder}
              </span>
            )}
            {show.view.running && <span className="block">{t("dvr.neural.running")}</span>}
          </span>
        }
      >
        {removeButton}
      </Row>
    )
  }

  if (show.kind !== "get") return null
  const failed = show.failed
  const blockedCode = failed ? blockedFailure(failed.code) : null
  const failure = failed ? failureText(t, failed.code, failed.detail) : null
  return (
    <Row
      label={t("dvr.neural.label")}
      hint={
        <span className="block space-y-0.5">
          <span className="block">{show.again ? t("dvr.neural.changed") : t("dvr.neural.missing", { size: show.size })}</span>
          <span className="block">{packageText(t, show.view)}</span>
          {failure && <span className="block text-bad">{failure}</span>}
          {failed?.detail && !blockedCode && (
            <span className="block text-fg-4" dir="ltr">
              {failed.detail}
            </span>
          )}
          {show.stopped && <span className="block">{t("dvr.neural.stopped")}</span>}
          {show.elsewhere && <span className="block">{t("dvr.neural.elsewhere")}</span>}
          {show.view.running && <span className="block">{t("dvr.neural.running")}</span>}
        </span>
      }
    >
      {show.view.present.length > 0 && removeButton}
      <Button size="sm" variant="primary" disabled={show.elsewhere || show.view.running} onClick={get}>
        <Download /> {show.again ? t("dvr.neural.again", { size: show.size }) : t("dvr.neural.get", { size: show.size })}
      </Button>
    </Row>
  )
}
