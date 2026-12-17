import { AlertCircle, CheckCircle2, Copy, Download, Square, Trash2, Wrench } from "lucide-react"
import { memo, useEffect, useMemo, useRef, useState } from "react"
import { toast } from "sonner"
import { Button } from "@/components/ui/button"
import { SessionReports } from "@/features/bench/session-report"
import { Spinner } from "@/components/ui/spinner"
import { useT } from "@/i18n"
import { copyText, getBackend, openUrl, saveFile } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { Project, ReportView } from "@/lib/types"

function ReportBar({ project }: { project: Project }) {
  const t = useT()
  const [busy, setBusy] = useState(false)
  const fetchReport = async () => {
    setBusy(true)
    try {
      return await run<ReportView>({ type: "report", repo: project.repo })
    } finally {
      setBusy(false)
    }
  }

  const report = async (url: (r: ReportView) => string | null) => {
    const r = await fetchReport()
    const link = r && url(r)
    if (!r || !link) return
    const copied = await copyText(r.text).then(() => true, () => false)
    try {
      await openUrl(link)
      if (copied) toast.success(t("library.report.opened"))
    } catch (error) {
      toast.error(String(error))
    }
  }
  return (
    <div className="space-y-2 rounded-lg border border-line bg-fill-1 p-3">
      <p className="text-caption text-fg-2">{t("library.report.text")}</p>
      <div className="flex flex-wrap gap-2">
        <Button
          size="sm"
          variant="ghost"
          disabled={busy}
          onClick={() => void report((r) => r.launcher_url)}
        >
          {t("library.report.to", { name: "DVR Launcher" })}
        </Button>
        {project.repo.split("/").length === 2 && !project.repo.includes("://") && (
          <Button
            size="sm"
            variant="ghost"
            disabled={busy}
            onClick={() => void report((r) => r.build_url)}
          >
            {t("library.report.to", { name: project.name })}
          </Button>
        )}
        <Button
          size="sm"
          variant="ghost"
          disabled={busy}
          onClick={async () => {
            const r = await fetchReport()
            if (r) void copyText(r.text).then(() => toast.success(t("library.report.copied")))
          }}
        >
          <Copy /> {t("library.report.copy")}
        </Button>
      </div>
    </div>
  )
}

const BLOCK = 200
const KEEP = 4000
const HEAD = 400

function blocks(start: number, lines: string[]) {
  const out: { key: number; text: string }[] = []
  for (let i = 0; i < lines.length; ) {
    const key = Math.floor((start + i) / BLOCK)
    const end = Math.min(lines.length, (key + 1) * BLOCK - start)
    const text = lines.slice(i, end).join("\n")

    out.push({ key, text: lines[end - 1] === "" ? text + "\u200b" : text })
    i = end
  }
  return out
}

const LogBlock = memo(function LogBlock({ text }: { text: string }) {
  return <div>{text}</div>
})

export function ActivityTab({ project }: { project: Project }) {
  const t = useT()

  const job = useStore((s) => project.build_job ?? (s.snap!.job.repo === project.repo ? s.snap!.job : null))
  const anyBusy = useStore((s) => s.snap!.job.running || s.snap!.active_builds > 0)

  const logLines = useStore((s) => (job ? (s.logs[project.build_job ? project.repo : ""] ?? 0) : 0))
  const logKey = `${project.repo}:${job?.generation ?? 0}`

  const [log, setLog] = useState<{ start: number; lines: string[]; head: string[] }>({ start: 0, lines: [], head: [] })
  const lines = log.lines
  const shown = useMemo(() => blocks(log.start, log.lines), [log])
  const headShown = log.head.length > 0 && log.start > log.head.length
  const head = useMemo(() => (headShown ? log.head.join("\n") : ""), [headShown, log.head])
  const [omitted, setOmitted] = useState(0)
  const box = useRef<HTMLPreElement>(null)
  const stick = useRef(true)
  const have = useRef({ key: "", count: 0 })
  useEffect(() => {
    if (have.current.key !== logKey || logLines < have.current.count) {
      have.current = { key: logKey, count: 0 }
      setLog({ start: 0, lines: [], head: [] })
      setOmitted(0)
    }
    if (logLines === have.current.count) return
    let cancelled = false
    void getBackend().then(async (b) => {
      const view = await b.log(have.current.count, project.repo)
      if (cancelled) return
      have.current.count = view.from + view.lines.length
      setOmitted(view.omitted)
      const end = view.from + view.lines.length
      setLog((old) => {
        const joined = [...(view.from === 0 ? [] : old.lines), ...view.lines]
        const head = view.head?.length ? view.head : old.head.length ? old.head : old.start === 0 && joined.length > KEEP ? joined.slice(0, HEAD) : []
        const kept = joined.slice(-KEEP)
        return { start: end - kept.length, lines: kept, head }
      })
    })
    return () => { cancelled = true }
  }, [logLines, logKey, project.repo])
  useEffect(() => {
    if (stick.current && box.current) box.current.scrollTop = box.current.scrollHeight
  }, [lines])
  const status = job?.stage || t("library.activity.nothing")
  return (
    <div className="space-y-4">
      {project.activity?.warm_up && <p className="text-caption text-fg-3">{t("library.activity.warmUp")}</p>}
      <div className="flex items-center gap-3">
        {job?.running ? <Spinner className="text-accent-fg" /> : job?.failed ? <AlertCircle className="size-4 text-bad" /> : job?.stage ? <CheckCircle2 className="size-4 text-ok" /> : null}
        <p className={job?.failed ? "text-body text-bad" : "text-body text-fg-2"}>{status}</p>
        <div className="ms-auto flex gap-1">
          {!anyBusy && project.installed && (
            <Button size="sm" variant="ghost" title={t("library.activity.fixTitle")} onClick={() => void run({ type: "fix", repo: project.repo })}>
              <Wrench /> {t("library.fix")}
            </Button>
          )}
          {!anyBusy && project.installed && (
            <Button size="sm" variant="ghost" title={t("library.activity.clearCacheTitle")} onClick={() => void run({ type: "clear_shader_cache", repo: project.repo })}>
              <Trash2 /> {t("library.activity.clearCache")}
            </Button>
          )}
          {job?.stoppable && (
            <Button size="sm" variant="danger" onClick={() => void run({ type: "stop" })}><Square /> {t("library.action.stop")}</Button>
          )}
          <Button size="sm" variant="ghost" disabled={!lines.length} onClick={() => void copyText((headShown ? [...log.head, t("dvr.perf.logLeftOut", { count: log.start - log.head.length }), ...lines] : lines).join("\n")).then(() => toast.success(t("library.activity.logCopied")))}><Copy /> {t("common.copy")}</Button>
          <Button
            size="sm"
            variant="ghost"
            title={t("library.activity.summaryTitle")}
            onClick={async () => {
              const text = await run<string>({ type: "diagnostic_summary", repo: project.repo })
              if (text) void copyText(text).then(() => toast.success(t("library.activity.summaryCopied")))
            }}
          >
            <Copy /> {t("library.activity.summary")}
          </Button>
          <Button
            size="sm"
            variant="ghost"
            disabled={!lines.length}
            onClick={async () => {
              const path = await saveFile(t("library.activity.exportTitle"), "dvr-launcher.log", [{ name: t("library.activity.exportFilter"), extensions: ["log", "txt"] }])
              if (path) void run({ type: "export_log", path, repo: project.repo }, t("library.activity.exported"))
            }}
          >
            <Download /> {t("library.activity.export")}
          </Button>
        </div>
      </div>
      {job?.failed && !job.running && <ReportBar project={project} />}
      {omitted > 0 && !headShown && <p className="text-caption text-fg-3">{t("library.activity.omitted", { count: omitted })}</p>}
      <p className="text-caption text-fg-3">{t("library.activity.fixExplain")}</p>
      <pre
        ref={box}
        data-selectable
        onScroll={(e) => {
          const el = e.currentTarget
          stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 24
        }}
        className="h-[420px] overflow-auto rounded-lg border border-line bg-black/35 p-4 font-mono text-caption leading-5 whitespace-pre-wrap text-fg-2"
      >
        {headShown && <LogBlock text={head} />}
        {headShown && (
          <div className="my-2 border-y border-dashed border-line py-1 text-fg-4" dir="auto">
            {t("dvr.perf.logLeftOut", { count: log.start - log.head.length })}
          </div>
        )}
        {lines.length ? shown.map((b) => <LogBlock key={b.key} text={b.text} />) : <span className="text-fg-4" dir="auto">{t("library.activity.empty")}</span>}
      </pre>
      <SessionReports project={project} />
    </div>
  )
}
