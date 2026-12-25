import { useEffect, useMemo, useState } from "react"
import { Download, Loader2, Lock, Trophy } from "lucide-react"
import { useLocale, useT } from "@/i18n"
import { act } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { Achievements, DvrModsView, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import titlesText from "./achievement-texts/titles.txt?raw"
import { rowsOf, type AchievementRow } from "./achievement-rows"
import { Card } from "./parts"

const TEXTS = import.meta.glob<string>("./achievement-texts/*.txt", { query: "?raw", import: "default" })
const TITLES = titlesText.trim().split(/\r?\n/)
const FILTERS = ["all", "done", "started", "left"] as const
type Filter = (typeof FILTERS)[number]

async function descriptions(locale: string) {
  const load = TEXTS[`./achievement-texts/${locale}.txt`] ?? TEXTS["./achievement-texts/en.txt"]
  return (await load()).trim().split(/\r?\n/)
}

function MissingMod({ p, onDone }: { p: Project; onDone(): void }) {
  const t = useT()
  const nvidia = useStore((s) => s.snap?.system?.gpus.some((g) => g.vendor === "NVIDIA") ?? false)
  const [state, setState] = useState<DvrModsView["mods"][number] | null | undefined>(undefined)
  const busy = state?.job?.state === "running"
  const look = async () => {
    try {
      const view = await act<DvrModsView>({ type: "dvr_mods", repo: p.repo, nvidia })
      setState(view.mods.find((m) => m.id === "achievements") ?? null)
    } catch {
      setState(null)
    }
  }
  useEffect(() => void look(), [p.repo, nvidia])
  useEffect(() => {
    if (!busy) return
    const timer = setInterval(() => void look(), 900)
    return () => clearInterval(timer)
  }, [busy])
  if (state === undefined) return null
  if (state?.installed) return <p className="mb-4 text-[12.5px] leading-relaxed text-fg-3">{t("dvr.achievements.ready")}</p>
  if (!state || !state.fits) return <p className="mb-4 text-[12.5px] leading-relaxed text-fg-3">{t("dvr.achievements.notHere", { port: p.name })}</p>
  return (
    <div className="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-xl bg-white/[0.04] px-4 py-3">
      <p className="min-w-0 flex-1 text-[13px] leading-relaxed text-fg-2">{t("dvr.achievements.needs", { port: p.name })}</p>
      <button type="button" disabled={busy} onClick={() => void run({ type: "dvr_mod_run", id: "achievements", repo: p.repo }).then(() => look()).then(onDone)} className="dvr-primary flex h-9 items-center gap-2 rounded-lg px-4 text-[13px] font-semibold disabled:opacity-60">
        {busy ? <Loader2 className="size-4 animate-spin" /> : <Download className="size-4" />}
        {t("dvr.achievements.install")}
      </button>
    </div>
  )
}

function Tile({ row, day }: { row: AchievementRow; day: Intl.DateTimeFormat }) {
  const t = useT()
  const done = row.percent >= 100
  return (
    <li className={cn("flex items-start gap-3 rounded-xl border px-3.5 py-3", done ? "border-[rgb(var(--dvr-accent-rgb)/0.45)] bg-[var(--dvr-accent-soft)]" : "border-white/[0.07] bg-white/[0.02]")}>
      <span className={cn("grid size-9 shrink-0 place-items-center rounded-lg", done ? "bg-[var(--dvr-accent)] text-[var(--dvr-on-accent)]" : "bg-white/[0.06] text-fg-4")}>
        {done ? <Trophy className="size-[18px]" /> : <Lock className="size-4" />}
      </span>
      <div className="min-w-0 flex-1">
        <p className="truncate text-[13.5px] font-semibold text-fg rtl:text-right" dir="ltr" title={row.title}>{row.title}</p>
        <p className="mt-0.5 text-[12px] leading-relaxed text-fg-3">{row.text}</p>
        {done
          ? <p className="mt-1 text-[11.5px] text-fg-2">{row.at ? t("dvr.achievements.unlockedOn", { date: day.format(row.at * 1000) }) : t("dvr.achievements.unlocked")}</p>
          : row.percent > 0 && (
            <div className="mt-2 flex items-center gap-2">
              <div className="h-1.5 flex-1 overflow-hidden rounded-full bg-white/10"><div className="h-full rounded-full bg-[var(--dvr-accent)]" style={{ width: `${row.percent}%` }} /></div>
              <span className="text-[11.5px] tabular-nums text-fg-3">{row.percent}%</span>
            </div>
          )}
      </div>
    </li>
  )
}

export function AchievementsCard({ p }: { p: Project }) {
  const t = useT()
  const locale = useLocale()
  const playing = useStore((s) => !!s.snap?.job.running)
  const [view, setView] = useState<Achievements | null>(null)
  const [texts, setTexts] = useState<string[]>([])
  const [filter, setFilter] = useState<Filter>("all")
  const refresh = () => act<Achievements>({ type: "achievements" }).then(setView).catch(() => setView({ sources: 0, reached: [] }))
  useEffect(() => void refresh(), [playing])
  useEffect(() => {
    let live = true
    void descriptions(locale).then((list) => live && setTexts(list))
    return () => { live = false }
  }, [locale])
  const rows = useMemo(() => rowsOf(TITLES, texts, view?.reached ?? []), [texts, view])
  const day = useMemo(() => new Intl.DateTimeFormat(locale, { dateStyle: "medium" }), [locale])
  if (!view) return null
  const done = rows.filter((r) => r.percent >= 100).length
  const shown = rows.filter((r) => filter === "all" || (filter === "done" ? r.percent >= 100 : filter === "started" ? r.percent > 0 && r.percent < 100 : r.percent < 100))
  return (
    <Card title={t("dvr.achievements.title")} icon={Trophy} className="col-span-2" aside={<span className="tabular-nums tracking-normal text-fg-2" dir="ltr">{done} / {rows.length}</span>}>
      <MissingMod p={p} onDone={() => void refresh()} />
      <div className="mb-4 h-2 overflow-hidden rounded-full bg-white/10" role="progressbar" aria-valuemin={0} aria-valuemax={rows.length} aria-valuenow={done} aria-label={t("dvr.achievements.title")}>
        <div className="h-full rounded-full bg-[var(--dvr-accent)] transition-all" style={{ width: `${(done / rows.length) * 100}%` }} />
      </div>
      <div className="mb-3 flex flex-wrap gap-2">
        {FILTERS.map((f) => (
          <button key={f} type="button" aria-pressed={filter === f} onClick={() => setFilter(f)} className={cn("h-8 rounded-full border px-3.5 text-[12.5px] transition", filter === f ? "border-[rgb(var(--dvr-accent-rgb)/0.60)] bg-[var(--dvr-accent-soft)] text-fg" : "border-white/10 text-fg-3 hover:text-fg")}>
            {t(`dvr.achievements.filter.${f}`)}
          </button>
        ))}
      </div>
      {shown.length === 0 ? <p className="py-6 text-center text-[13px] text-fg-3">{t("dvr.achievements.none")}</p> : (
        <ul className="grid max-h-[560px] grid-cols-[repeat(auto-fill,minmax(280px,1fr))] gap-2.5 overflow-y-auto pe-1">
          {shown.map((row) => <Tile key={row.id} row={row} day={day} />)}
        </ul>
      )}
    </Card>
  )
}
