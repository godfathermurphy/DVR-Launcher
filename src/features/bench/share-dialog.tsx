import { Check, Copy, ExternalLink, Globe, Send } from "lucide-react"
import { useEffect, useState } from "react"
import { toast } from "sonner"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { copyText, openUrl } from "@/lib/api"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import type { BenchShare } from "@/lib/types"
import { sessionWhen } from "./format"
import { useShare } from "./share-store"

const ITEMS = ["build", "pc", "cfg", "fps", "run"] as const

export function ShareDialog() {
  const t = useT()
  const target = useShare((s) => s.target)
  const close = useShare((s) => s.close)
  const screenshot = useStore((s) => s.screenshot)
  const project = useStore((s) => (target && s.snap ? allProjects(s.snap).find((p) => p.repo === target.repo) ?? null : null))
  const alias = useAlias()
  const [withLog, setWithLog] = useState(false)
  const [share, setShare] = useState<BenchShare | null>(null)
  const [logPath, setLogPath] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const [copied, setCopied] = useState(false)

  const [logReady, setLogReady] = useState<boolean | null>(null)
  const team = useStore((s) => !!s.snap?.settings.team_reports)
  const [sent, setSent] = useState(false)

  const send = async () => {
    if (!target) return
    setBusy(true)
    const done = await run<boolean>({ type: "bench_send", repo: target.repo, at: target.at })
    setBusy(false)
    if (done) {
      setSent(true)
      toast.success(t("bench.share.sent"))
    }
  }

  useEffect(() => {
    setWithLog(false)
    setLogPath(null)
    setCopied(false)
    setLogReady(null)
    setSent(false)
  }, [target?.repo, target?.at])

  useEffect(() => {
    if (!target) return
    let live = true
    setShare(null)
    void run<BenchShare>({ type: "bench_share", repo: target.repo, at: target.at, log: withLog }).then((s) => {
      if (!live) return
      if (!s) return close()
      setShare(s)
      setLogReady(s.log_ready)
    })
    return () => {
      live = false
    }
  }, [target, withLog, close])

  if (!target || !project) return null

  const copy = async () => {
    if (!share) return
    await copyText(share.payload).then(
      () => setCopied(true),
      (error) => toast.error(String(error)),
    )
  }

  const open = async () => {
    if (!share) return
    setBusy(true)
    try {
      if (withLog && logReady && !logPath) {
        const path = await run<string>({ type: "bench_save_log", repo: target.repo, at: target.at })
        if (!path) return
        setLogPath(path)
      }

      const onClipboard = await copyText(share.payload).then(() => true, () => false)
      await openUrl(share.url)
      if (onClipboard) toast.success(t("bench.share.opened"))
    } catch (error) {
      toast.error(String(error))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog
      open
      onOpenChange={(o) => !o && close()}
      className="w-[min(640px,calc(100vw-48px))]"
      title={t("bench.share.title")}
      description={`${alias(project).name} · ${sessionWhen(target.at)}`}
      footer={
        <>
          {team && (
            <Button variant="primary" disabled={!share || busy || sent} onClick={() => void send()}>
              {sent ? <Check /> : <Send />} {sent ? t("bench.share.sentShort") : t("bench.share.send")}
            </Button>
          )}
          <Button variant={team ? "ghost" : "primary"} disabled={!share || busy} onClick={() => void open()}>
            <ExternalLink /> {t("bench.share.open")}
          </Button>
          <Button variant="ghost" onClick={close}>
            {logPath ? t("common.close") : t("common.cancel")}
          </Button>
        </>
      }
    >
      <p className="text-body text-fg-2">{t("bench.share.intro")}</p>
      <div className="mt-4 flex gap-3 rounded-lg border border-warn/20 bg-warn/8 px-3.5 py-3">
        <Globe className="mt-0.5 size-4 shrink-0 text-warn" aria-hidden />
        <div>
          <p className="text-secondary font-medium text-fg">{t("bench.share.publicTitle")}</p>
          <p className="mt-1 text-secondary text-fg-2">{t("bench.share.publicBody")}</p>
        </div>
      </div>

      <h3 className="mt-5 text-secondary font-semibold text-fg">{t("bench.share.contains")}</h3>
      <ul className="mt-2 list-disc space-y-1 ps-5 text-secondary text-fg-2">
        {ITEMS.map((item) => (
          <li key={item}>{t(`bench.share.items.${item}`)}</li>
        ))}
      </ul>
      <p className="mt-2 text-caption text-fg-3">{t("bench.share.notIn")}</p>

      <div className="mt-5 flex items-center justify-between gap-4">
        <h3 className="text-secondary font-semibold text-fg">{t("bench.share.payload")}</h3>
        <Button size="sm" variant="ghost" className="-me-2" disabled={!share || screenshot} onClick={() => void copy()}>
          {copied ? <Check /> : <Copy />} {copied ? t("bench.share.copied") : t("bench.share.copy")}
        </Button>
      </div>
      <pre
        data-selectable
        aria-busy={!share}
        className="mt-2 max-h-64 overflow-auto rounded-lg border border-line bg-black/35 p-3 font-mono text-caption leading-5 whitespace-pre text-fg-2"
      >
        {screenshot ? t("bench.share.hidden") : share?.pretty ?? " "}
      </pre>
      {share && !share.in_link && <p className="mt-2 text-caption text-warn">{t("bench.share.clipboardNote")}</p>}

      <label className={`mt-5 flex items-start gap-2.5 text-body text-fg-2 ${logReady ? "cursor-pointer" : ""} ${logReady === false ? "opacity-70" : ""}`}>
        <input
          type="checkbox"
          checked={withLog && !!logReady}
          disabled={!!logPath || !logReady}
          onChange={(e) => setWithLog(e.target.checked)}
          className="mt-1 size-4"
        />
        <span>
          {t("bench.share.log")}
          <span className="mt-0.5 block text-caption text-fg-3">
            {logReady === false ? t("bench.share.logOlder") : t("bench.share.logHint")}
          </span>
        </span>
      </label>
      {logPath && (
        <p className="mt-3 rounded-lg border border-line bg-fill-1 px-3 py-2 text-caption text-fg-2">
          {t("bench.share.logSaved")} <span className="font-mono break-all text-fg">{screenshot ? t("bench.share.hidden") : logPath}</span>
        </p>
      )}
    </Dialog>
  )
}
