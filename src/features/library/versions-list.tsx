import { Fragment, useEffect, useState } from "react"
import { HardDrive, Trash2 } from "lucide-react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { formatBytes, intlLocale, useT } from "@/i18n"
import { inTauri } from "@/lib/api"
import { shortCommit } from "@/lib/format"
import { run, useStore } from "@/lib/store"
import type { Project, ProjectVersions } from "@/lib/types"

type Version = ProjectVersions["versions"][number]

const PREVIEW = 8

export function sameCommit(a: string | null | undefined, b: string | null | undefined) {
  if (!a || !b || a.length < 7 || b.length < 7) return false
  const [x, y] = [a.toLowerCase(), b.toLowerCase()]
  return x.startsWith(y) || y.startsWith(x)
}

export const bare = (tag: string | null | undefined) => tag?.trim().replace(/^v/i, "") ?? ""

export function foundPort(p: Project) {
  return p.kind === "local" && /^(https:\/\/[\w.-]+\/)?[\w.-]+\/[\w.-]+$/.test(p.repo)
}

export function isInstalled(p: Project, kind: ProjectVersions["kind"], v: Version) {
  if (kind === "releases" && foundPort(p)) return !!v.tag && bare(v.tag) === bare(p.built)
  return kind === "releases" ? !!v.tag && v.tag === p.release?.tag : sameCommit(v.commit, p.built)
}

export function hasVersions(p: Project) {
  if (foundPort(p)) return p.installed && !p.listing.nuked
  return p.kind === "git" && p.installed && !p.listing.nuked && !p.repo.startsWith("archive://") && !p.release?.source && p.release?.kind !== "source"
}

async function load(repo: string): Promise<ProjectVersions> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.projectVersions(repo)
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<ProjectVersions>("project_versions", { repo })
}

export function VersionsList({ project: p }: { project: Project }) {
  const t = useT()
  const screenshot = useStore((s) => s.screenshot)
  const busy = useStore((s) => !!s.snap?.job.running || (s.snap?.active_builds ?? 0) > 0)
  const [asked, setAsked] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const [list, setList] = useState<ProjectVersions | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [all, setAll] = useState(false)
  const [picked, setPicked] = useState<Version | null>(null)
  useEffect(() => {
    if (!asked || screenshot) return
    let active = true
    setList(null)
    setError(null)
    load(p.repo).then((l) => { if (active) setList(l) }).catch((e: unknown) => { if (active) setError(String(e)) })
    return () => { active = false }
  }, [asked, attempt, screenshot, p.repo, p.branch, p.release?.tag])
  if (!hasVersions(p) || screenshot) return null

  const date = (iso: string | null) => {
    const when = iso ? new Date(iso) : null
    return when && !Number.isNaN(when.getTime()) ? new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium" }).format(when) : null
  }
  const name = (v: Version) => v.tag ?? shortCommit(v.commit) ?? v.id
  const here = list ? list.versions.filter((v) => v.here !== undefined) : []
  const others = list ? list.versions.filter((v) => v.here === undefined) : []
  const ordered = [...here, ...others]
  const rows = all ? ordered : ordered.slice(0, Math.max(PREVIEW, here.length))
  const install = (v: Version) => run({ type: "install_version", repo: p.repo, version: v.id })
  const forget = async (v: Version) => {
    await run({ type: "forget_version", repo: p.repo, version: v.id })
    setAttempt((n) => n + 1)
  }

  return (
    <section className="space-y-3 pt-4">
      <div>
        <h3 className="font-semibold">{t("versions.title")}</h3>
        <p className="mt-1 text-secondary text-fg-3">{list?.kind === "releases" ? `${t("versions.introRelease")} ${t("versions.keeps")}` : t("versions.intro")}</p>
      </div>
      {!asked ? (
        <Button onClick={() => setAsked(true)}>{t("versions.show")}</Button>
      ) : error ? (
        <div className="flex flex-wrap items-center gap-3 text-secondary text-fg-3">
          <span>{error === "rateLimit" ? t("versions.error.rateLimit") : error === "unavailable" ? t("versions.error.unavailable") : t("versions.error.error")}</span>
          <Button variant="ghost" size="sm" onClick={() => setAttempt((n) => n + 1)}>{t("versions.retry")}</Button>
        </div>
      ) : !list ? (
        <p className="text-secondary text-fg-3">{t("versions.loading")}</p>
      ) : list.versions.length === 0 ? (
        <p className="text-secondary text-fg-3">{t("versions.empty")}</p>
      ) : (
        <>
          <ul className="divide-y divide-line border-y border-line">
            {rows.map((v) => {
              const installed = isInstalled(p, list.kind, v)
              const title = v.title || v.tag || t("versions.commit", { commit: shortCommit(v.commit) ?? "" })
              const details = [v.title && v.tag, v.commit && shortCommit(v.commit), date(v.date), v.prerelease && t("versions.prerelease")].filter((text): text is string => !!text)
              return (
                <li key={v.id} className="flex min-h-[56px] items-center gap-4 py-2.5">
                  <div className="min-w-0 flex-1">
                    <p className="truncate text-body text-fg rtl:text-right" dir="auto" title={v.title || undefined}>{title}</p>
                    {details.length > 0 && <p className="mt-0.5 truncate text-caption text-fg-3">{details.map((text, i) => <Fragment key={text}>{i > 0 && " · "}<bdi className="tabular-nums">{text}</bdi></Fragment>)}</p>}
                  </div>
                  {v.here !== undefined && (
                    <span className="flex shrink-0 items-center gap-1.5 text-caption text-fg-3"><HardDrive className="size-3.5" />{t("versions.here", { size: formatBytes(v.here) })}</span>
                  )}
                  {v.here !== undefined && !installed && (
                    <button type="button" disabled={busy} aria-label={t("versions.forget")} title={t("versions.forget")} onClick={() => void forget(v)} className="grid size-8 shrink-0 place-items-center rounded-md text-fg-3 transition hover:bg-fill-2 hover:text-fg disabled:opacity-50"><Trash2 className="size-4" /></button>
                  )}
                  {installed ? (
                    <span className="shrink-0 px-3 text-secondary text-fg-3">{t("versions.installed")}</span>
                  ) : (
                    <Button
                      variant={v.here !== undefined ? "secondary" : "ghost"}
                      size="sm"
                      disabled={busy || p.checking}
                      className="shrink-0"
                      onClick={() => (v.here !== undefined ? void install(v) : setPicked(v))}
                    >
                      {t(v.here !== undefined ? "versions.switch" : "versions.install")}
                    </Button>
                  )}
                </li>
              )
            })}
          </ul>
          {!all && list.versions.length > PREVIEW && (
            <Button variant="ghost" size="sm" onClick={() => setAll(true)}>{t("versions.showAll", { count: list.versions.length })}</Button>
          )}
        </>
      )}
      <Dialog
        open={!!picked}
        onOpenChange={(open) => { if (!open) setPicked(null) }}
        title={picked ? t("versions.confirm.title", { version: name(picked) }) : ""}
        description={list?.kind === "releases" ? t("versions.confirm.replaced") : t("versions.confirm.kept")}
        footer={
          <>
            <Button variant="primary" disabled={busy} onClick={() => { const v = picked; setPicked(null); if (v) void install(v) }}>{t("versions.confirm.action")}</Button>
            <Button variant="ghost" onClick={() => setPicked(null)}>{t("common.cancel")}</Button>
          </>
        }
      />
    </section>
  )
}
