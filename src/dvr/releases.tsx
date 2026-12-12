import { type ReactNode, useEffect, useState } from "react"
import { Download, ExternalLink, Loader2, Tag } from "lucide-react"
import { useT } from "@/i18n"
import { inTauri, openUrl } from "@/lib/api"
import { useStore } from "@/lib/store"
import { cn } from "@/lib/utils"

interface Asset { name: string; size: number; url: string }
interface Release { tag: string; name: string; date: string | null; body: string; url: string; prerelease: boolean; assets: Asset[] }

async function load(): Promise<Release[]> {
  if (!inTauri) {
    await new Promise((r) => setTimeout(r, 300))
    return [
      { tag: "v0.1.0", name: "DVR Launcher 0.1.0", date: "2026-12-13T12:00:00Z", body: "## New\n- Ports, mods and runtimes in one place\n- **Arabic** and English\n- Story progress moves between ports\n\n## Fixed\n- Faster start", url: "https://github.com", prerelease: false, assets: [{ name: "DVR-Launcher.exe", size: 18_400_000, url: "https://github.com" }] },
    ]
  }
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<Release[]>("dvr_launcher_releases")
}

function inline(text: string): ReactNode[] {
  return text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g).filter(Boolean).map((part, i) =>
    part.startsWith("**") ? <strong key={i} className="font-semibold text-fg">{part.slice(2, -2)}</strong> : part.startsWith("`") ? <code key={i} className="rounded bg-white/[0.08] px-1 font-mono text-[12px]">{part.slice(1, -1)}</code> : part,
  )
}

function Notes({ body }: { body: string }) {
  const lines = body.replace(/\r/g, "").split("\n")
  return (
    <div className="space-y-1.5 text-[13px] leading-relaxed text-fg-2" dir="auto">
      {lines.map((line, i) => {
        const l = line.trim()
        if (!l) return null
        if (/^#{1,4}\s/.test(l)) return <h4 key={i} className="pt-2 text-[13.5px] font-semibold text-fg">{inline(l.replace(/^#+\s*/, ""))}</h4>
        if (/^[-*]\s/.test(l)) return <div key={i} className="flex gap-2"><span className="mt-2 size-1.5 shrink-0 rounded-full bg-[var(--dvr-accent)]" /><span>{inline(l.slice(2))}</span></div>
        return <p key={i}>{inline(l)}</p>
      })}
    </div>
  )
}

function assetFor(assets: Asset[], platform: string) {
  const pick = (test: (n: string) => boolean) => assets.find((a) => test(a.name.toLowerCase()))
  if (platform === "windows") return pick((n) => n.endsWith(".exe"))
  if (platform === "macos") return pick((n) => n.endsWith(".dmg") || n.endsWith(".app.tar.gz"))
  return pick((n) => n.endsWith(".appimage") || n.endsWith(".deb"))
}

export function DvrReleases() {
  const t = useT()
  const platform = useStore((s) => s.snap?.brand.platform ?? "windows")
  const version = useStore((s) => s.snap?.version ?? "")
  const [list, setList] = useState<Release[] | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    load().then((r) => live && setList(r)).catch((e: unknown) => live && setError(String(e)))
    return () => { live = false }
  }, [])
  return (
    <div className="space-y-3">
      {error ? (
        <p className="rounded-xl border border-white/10 p-4 text-[13px] text-fg-3">{error.includes("limited") ? t("dvr.rel.limited") : t("dvr.rel.failed")}</p>
      ) : list === null ? (
        <div className="flex items-center gap-2 p-4 text-[13px] text-fg-3"><Loader2 className="size-4 animate-spin" />{t("dvr.rel.loading")}</div>
      ) : list.length === 0 ? (
        <p className="rounded-xl border border-white/10 p-4 text-[13px] text-fg-3">{t("dvr.rel.empty")}</p>
      ) : (
        list.map((r) => {
          const asset = assetFor(r.assets, platform)
          const mine = r.tag.replace(/^v/, "") === version.replace(/^v/, "")
          return (
            <article key={r.tag} className={cn("rounded-[18px] border bg-white/[0.025] p-4", mine ? "border-[var(--dvr-accent-line)]" : "border-white/[0.07]")}>
              <div className="flex flex-wrap items-center gap-2">
                <Tag className="size-4 text-[var(--dvr-accent-text)]" />
                <h3 className="font-display text-[16px] font-bold rtl:text-right" dir="ltr">{r.name}</h3>
                {mine && <span className="rounded-md bg-[var(--dvr-accent-soft)] px-1.5 py-0.5 text-[11px] text-fg">{t("dvr.rel.yours")}</span>}
                {r.prerelease && <span className="rounded-md bg-[#f2b33d]/15 px-1.5 py-0.5 text-[11px] text-[#f6cf7f]">{t("dvr.rel.pre")}</span>}
                {r.date && <span className="ms-auto text-[12px] text-fg-3">{new Date(r.date).toLocaleDateString()}</span>}
              </div>
              {r.body && <div className="mt-3"><Notes body={r.body} /></div>}
              <div className="mt-3 flex flex-wrap gap-2">
                {asset && <button type="button" onClick={() => void openUrl(asset.url)} className="dvr-primary inline-flex h-9 items-center gap-1.5 rounded-xl px-3.5 text-[13px] font-semibold"><Download className="size-3.5" />{t("dvr.rel.download")} <span className="font-normal opacity-80" dir="ltr">{asset.name}</span></button>}
                <button type="button" onClick={() => void openUrl(r.url)} className="inline-flex h-9 items-center gap-1.5 rounded-xl border border-white/10 px-3 text-[13px] hover:bg-white/[0.07]"><ExternalLink className="size-3.5" />{t("dvr.rel.page")}</button>
              </div>
            </article>
          )
        })
      )}
    </div>
  )
}
