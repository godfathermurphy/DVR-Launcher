import { AlertTriangle, Copy, Download, Play, Plus, Square, Trash2, X } from "lucide-react"
import { useCallback, useEffect, useState } from "react"
import { toast } from "sonner"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Segmented } from "@/components/ui/segmented"
import { Select } from "@/components/ui/select"
import { Spinner } from "@/components/ui/spinner"
import { Switch } from "@/components/ui/switch"
import { duration, num1, sessionWhen } from "@/features/bench/format"
import { formatNumber, isRtl, useLocale, useT } from "@/i18n"
import { act, openUrl, saveFile } from "@/lib/api"
import { run as ask, useStore } from "@/lib/store"
import type { BenchmarkRun, BenchmarkVariant, BenchmarkView, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { canPick, FIELDS, isMeasured, isNamed, MAX_SETUPS, METRICS, metricOf, minutesOf, placeName, progressOf, SAME, SERIES, shownFor, valueOf, type Measured, type Shown } from "./benchmark"
import { drawBenchmark, pngOf } from "./benchmark-picture"
import { PRODUCTS, WORDS } from "./larp-game-settings"

const SITE = "https://github.com/VIrage-bench/VIrage"
const CONSOLES: Record<string, string> = { "series-s": "Series S", "series-x": "Series X", "ps5-pro": "PS5 Pro" }
const PICTURE = ["dvr-benchmark", "png"].join(".")
const REPEATS = ["1", "3", "5"] as const
const WHY = ["startup_timeout", "scenario_timeout", "game_exited", "frames_stalled", "host_busy", "hook_not_loaded"] as const
const STATUS = ["running", "complete", "contaminated", "failed", "cancelled", "interrupted"] as const
type Status = (typeof STATUS)[number]

function useWords() {
  const t = useT()
  const value = (key: Shown, raw: string) => {
    const low = raw.toLowerCase()
    if (key === "profile") return CONSOLES[low] ?? raw
    if (low === "default") return t("larp.default")
    if (low === "unlimited") return t("dvr.larpWords.unlimited")
    const word = WORDS[low]
    if (word) return t(`larp.values.${word}`)
    if (key === "resolution") return raw.replace("x", " × ")
    return PRODUCTS[low] ?? raw
  }
  const field = (key: Shown) => (key === "profile" ? t("dvr.benchmark.profile") : key === "hdr" ? "HDR" : key === "frame_rate" ? t("dvr.larpx.frame_rate.label") : t(`larp.picture.${key}.label`))
  const route = (id: string) => (isNamed(id) ? t(`dvr.benchmark.routes.${id}`) : placeName(id))
  const setup = (n: number) => (n === 0 ? t("dvr.benchmark.now") : t("dvr.benchmark.setup", { n: formatNumber(n) }))
  const settings = (s: Record<string, string>) => shownFor(s).map((key) => `${field(key)}: ${value(key, s[key] ?? "default")}`)
  return { t, value, field, route, setup, settings }
}

function Setup({ n, view, setup, disabled, onChange, onRemove }: { n: number; view: BenchmarkView; setup: BenchmarkVariant; disabled: boolean; onChange(next: BenchmarkVariant): void; onRemove(): void }) {
  const w = useWords()
  const upscales = valueOf(view.now, setup, "upscaler") !== "off"
  return (
    <div className="space-y-3 px-4 py-3.5">
      <div className="flex items-center justify-between gap-3">
        <h4 className="text-body font-semibold text-fg">{w.setup(n)}</h4>
        <Button size="icon-sm" variant="ghost" disabled={disabled} aria-label={w.t("dvr.benchmark.removeSetup", { n: formatNumber(n) })} onClick={onRemove}><X /></Button>
      </div>
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
        {FIELDS.filter((key) => view.choices[key].length > 0 && (key !== "upscaler_mode" || upscales)).map((key) => (
          <div key={key} className="min-w-0 space-y-1.5">
            <div className="text-caption text-fg-3">{w.field(key)}</div>
            <Select
              label={`${w.setup(n)}: ${w.field(key)}`}
              className="w-full"
              value={setup[key]}
              disabled={disabled}
              options={[
                { value: "current", label: w.t("dvr.benchmark.same", { value: w.value(key, view.now[key] ?? "default") }) },
                ...view.choices[key].map((choice) => ({ value: choice, label: w.value(key, choice) })),
              ]}
              onChange={(value) => onChange({ ...setup, [key]: value })}
            />
          </div>
        ))}
      </div>
    </div>
  )
}

function Compare({ project, runs, onClear }: { project: Project; runs: Measured[]; onClear(): void }) {
  const w = useWords()
  const rtl = isRtl(useLocale())
  const [busy, setBusy] = useState(false)
  const t = w.t
  const plain = (run: BenchmarkRun) => `${w.setup(run.variant)} · ${formatNumber(run.repeat)}`
  const name = (run: BenchmarkRun) =>
    runs.some((other) => other.id !== run.id && plain(other) === plain(run)) ? `${plain(run)} · ${sessionWhen(run.started)}` : plain(run)
  const metrics = { average: t("dvr.benchmark.average"), low5: t("dvr.benchmark.low5"), low1: t("dvr.benchmark.low1") }
  const peak = Math.max(1, ...runs.flatMap((run) => METRICS.map((m) => metricOf(run.numbers, m))))
  const draw = () =>
    drawBenchmark(runs, {
      rtl,
      title: t("dvr.benchmark.tab"),
      route: w.route(runs[0].track),
      port: project.name,
      font: getComputedStyle(document.body).fontFamily,
      metrics,
      name,
      settings: (run) => w.settings(run.settings),
      number: num1,
    }).then(pngOf)
  const make = async (use: (png: Blob) => Promise<void>) => {
    setBusy(true)
    try {
      await use(await draw())
    } catch (error) {
      toast.error(t("dvr.benchmark.pictureFailed", { error: String(error) }))
    } finally {
      setBusy(false)
    }
  }
  const save = () =>
    make(async (png) => {
      const path = await saveFile(t("dvr.benchmark.save"), PICTURE, [{ name: "PNG", extensions: ["png"] }])
      if (!path) return
      await act({ type: "benchmark_picture", path, bytes: Array.from(new Uint8Array(await png.arrayBuffer())) })
      toast.success(t("dvr.benchmark.saved"))
    })
  const copy = () =>
    make(async (png) => {
      await navigator.clipboard.write([new ClipboardItem({ "image/png": png })])
      toast.success(t("dvr.benchmark.copied"))
    })
  return (
    <Group
      title={t("dvr.benchmark.compare")}
      description={w.route(runs[0].track)}
      action={
        <div className="flex gap-2">
          <Button size="sm" variant="ghost" disabled={busy} onClick={() => void copy()}><Copy /> {t("dvr.benchmark.copy")}</Button>
          <Button size="sm" variant="ghost" disabled={busy} onClick={() => void save()}><Download /> {t("dvr.benchmark.save")}</Button>
          <Button size="icon-sm" variant="ghost" aria-label={t("dvr.benchmark.clear")} onClick={onClear}><X /></Button>
        </div>
      }
    >
      <ul className="grid gap-x-6 gap-y-4 px-4 py-4" style={{ gridTemplateColumns: `repeat(${runs.length}, minmax(0, 1fr))` }}>
        {runs.map((run, i) => (
          <li key={run.id} className="min-w-0">
            <div className="flex items-center gap-2 text-body font-semibold text-fg">
              <span className="size-3 shrink-0 rounded-[3px]" style={{ background: SERIES[i] }} aria-hidden />
              <span className="truncate">{name(run)}</span>
            </div>
            <p className="mt-1 text-caption leading-relaxed text-fg-3">{w.settings(run.settings).join(" · ")}</p>
          </li>
        ))}
      </ul>
      <div className="space-y-5 px-4 py-4">
        {METRICS.map((metric) => (
          <div key={metric}>
            <div className="mb-1.5 text-secondary font-medium text-fg-2">{metrics[metric]}</div>
            <div className="space-y-0.5">
              {runs.map((run, i) => {
                const value = metricOf(run.numbers, metric)
                const label = `${name(run)}: ${t("bench.unit.fps", { value: num1(value) })} · ${num1(1000 / value)} ms`
                return (
                  <div key={run.id} className="group/bar flex h-6 items-center gap-2.5" title={label} aria-label={label} role="img">
                    <div className="flex h-full min-w-0 flex-1 items-center gap-2.5">
                      <div className="h-[18px] shrink-0 rounded-e-[4px] transition-opacity group-hover/bar:opacity-80" style={{ width: `calc((100% - 5rem) * ${value / peak})`, background: SERIES[i] }} />
                      <span className="text-secondary font-semibold tabular-nums text-fg">{num1(value)}</span>
                    </div>
                  </div>
                )
              })}
            </div>
          </div>
        ))}
      </div>
    </Group>
  )
}

function RunRow({ run, picked, onPick, onRemove }: { run: BenchmarkRun; picked: BenchmarkRun[]; onPick(): void; onRemove(): void }) {
  const w = useWords()
  const t = w.t
  const on = picked.some((x) => x.id === run.id)
  const can = canPick(run, picked)
  const status = (STATUS as readonly string[]).includes(run.status) ? (run.status as Status) : "failed"
  const place = status === "running" ? progressOf(run) : null
  const why = WHY.find((code) => code === run.code)
  const reason = status === "failed" ? (why ? t(`dvr.benchmark.why.${why}`) : t("dvr.benchmark.why.tool", { reason: run.reason ?? "" })) : status === "contaminated" ? t("dvr.benchmark.busyHint") : null
  const blocked = can === "full" ? t("dvr.benchmark.full") : can === "other_route" ? t("dvr.benchmark.otherRoute") : undefined
  return (
    <li className="flex items-center gap-4 px-4 py-3">
      <input
        type="checkbox"
        className="size-4 shrink-0 cursor-pointer accent-accent disabled:cursor-default disabled:opacity-35"
        checked={on}
        disabled={can !== "yes"}
        title={blocked}
        aria-label={t("dvr.benchmark.pick", { name: `${w.setup(run.variant)} ${formatNumber(run.repeat)}` })}
        onChange={onPick}
      />
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-baseline gap-x-2 text-body text-fg">
          <span className="font-medium">{w.setup(run.variant)}</span>
          <span className="text-secondary text-fg-3">{run.warmup ? t("dvr.benchmark.warmupRun") : t("dvr.benchmark.repeat", { n: formatNumber(run.repeat) })}</span>
          {status !== "complete" && (
            <span className={cn("inline-flex items-center gap-1.5 text-secondary", status === "failed" ? "text-bad" : status === "contaminated" ? "text-warn" : "text-fg-3")}>
              {status === "running" ? <Spinner className="size-3.5" /> : status === "failed" || status === "contaminated" ? <AlertTriangle className="size-3.5" aria-hidden /> : null}
              {place ? t("dvr.benchmark.place", { at: formatNumber(place.at), of: formatNumber(place.of) }) : t(`dvr.benchmark.status.${status}`)}
            </span>
          )}
        </div>
        <p className="mt-0.5 text-caption leading-relaxed text-fg-3">{[w.route(run.track), sessionWhen(run.started), ...w.settings(run.settings)].join(" · ")}</p>
        {reason && <p className="mt-1 text-caption leading-relaxed text-fg-2">{reason}</p>}
      </div>
      {run.numbers && (
        <dl className="flex shrink-0 gap-5 text-end tabular-nums">
          {METRICS.map((metric) => (
            <div key={metric}>
              <dt className="text-caption text-fg-3">{t(`dvr.benchmark.${metric}`)}</dt>
              <dd className={cn("text-body text-fg", metric === "average" && "font-semibold")}>{num1(metricOf(run.numbers!, metric))}</dd>
            </div>
          ))}
        </dl>
      )}
      <Button size="icon-sm" variant="ghost" disabled={status === "running"} aria-label={t("dvr.benchmark.delete")} title={t("dvr.benchmark.delete")} onClick={onRemove}><Trash2 /></Button>
    </li>
  )
}

export function BenchmarkTab({ project }: { project: Project }) {
  const w = useWords()
  const t = w.t
  const repo = project.repo
  const [view, setView] = useState<BenchmarkView | null>(null)
  const [failed, setFailed] = useState<string | null>(null)
  const [track, setTrack] = useState("virage-reference")
  const [repeats, setRepeats] = useState<(typeof REPEATS)[number]>("1")
  const [warmup, setWarmup] = useState(true)
  const [uncapped, setUncapped] = useState(true)
  const [setups, setSetups] = useState<BenchmarkVariant[]>([])
  const [picked, setPicked] = useState<string[]>([])
  const [stopping, setStopping] = useState(false)
  const generation = useStore((s) => s.snap?.job.generation ?? 0)
  const running = useStore((s) => !!s.snap?.job.running)
  const builds = useStore((s) => (s.snap?.active_builds ?? 0) > 0)
  const stage = useStore((s) => (s.snap?.job.repo === repo ? s.snap.job.stage : ""))

  const load = useCallback(
    () =>
      act<BenchmarkView>({ type: "benchmark_view", repo }).then(
        (found) => {
          setView(found)
          setFailed(null)
        },
        (error) => setFailed(String(error)),
      ),
    [repo],
  )
  useEffect(() => void load(), [load, generation, running])
  const active = !!view?.active && running
  useEffect(() => {
    if (!active) {
      setStopping(false)
      return
    }
    const timer = setInterval(() => void load(), 2500)
    return () => clearInterval(timer)
  }, [active, load])

  if (failed) return <p className="text-body text-fg-3">{failed}</p>
  if (!view) return <Spinner className="size-5" />

  const busy = running || builds
  const chosen = picked.flatMap((id) => view.runs.filter((run) => run.id === id)).filter(isMeasured)
  const time = duration(minutesOf(view, track, setups.length, Number(repeats), warmup) * 60)
  const start = async () => {
    await ask({ type: "benchmark_start", repo, request: { track, repeats: Number(repeats), warmup, uncapped, variants: setups } })
    await load()
  }
  const remove = async (id: string) => {
    setPicked((now) => now.filter((x) => x !== id))
    await ask({ type: "benchmark_remove", id })
    await load()
  }
  const pick = (id: string) => setPicked((now) => (now.includes(id) ? now.filter((x) => x !== id) : [...now, id]))
  return (
    <div className="max-w-4xl space-y-8">
      <div className="flex flex-wrap items-start justify-between gap-x-8 gap-y-4">
        <div className="min-w-0 max-w-2xl flex-1 space-y-1.5">
          <p className="text-body leading-relaxed text-fg-2">{t("dvr.benchmark.lead")}</p>
          <p className="text-caption text-fg-3">
            <button type="button" className="cursor-pointer underline-offset-2 hover:underline" onClick={() => void openUrl(SITE)}>
              {["VIrage", view.version, "· GPL-3.0"].join(" ")}
            </button>
            {!view.ready && <> · {t("dvr.benchmark.download", { size: formatNumber(view.mb) })}</>}
          </p>
        </div>
        {active ? (
          <Button
            disabled={stopping}
            onClick={() => {
              setStopping(true)
              void ask({ type: "stop" })
            }}
          >
            <Square /> {t("dvr.benchmark.stop")}
          </Button>
        ) : (
          <Button variant="primary" disabled={busy} title={busy ? t("dvr.benchmark.busy") : undefined} onClick={() => void start()}>
            <Play /> {t("dvr.benchmark.start", { time })}
          </Button>
        )}
      </div>
      {active && (
        <div role="status" className="flex items-center gap-3 rounded-lg border border-line bg-fill-1 px-4 py-3">
          <Spinner className="size-4 shrink-0" />
          <div>
            <div className="text-body text-fg">{stage}</div>
            <p className="mt-0.5 text-secondary text-fg-3">{t("dvr.benchmark.keep")}</p>
          </div>
        </div>
      )}
      <Group title={t("dvr.benchmark.options")}>
        <Row label={t("dvr.benchmark.route")}>
          <Select label={t("dvr.benchmark.route")} value={track} disabled={active} options={view.tracks.map((x) => ({ value: x.id, label: `${w.route(x.id)} · ${duration(x.minutes * 60)}` }))} onChange={setTrack} />
        </Row>
        <Row label={t("dvr.benchmark.repeats")} hint={t("dvr.benchmark.repeatsHint")}>
          <Segmented label={t("dvr.benchmark.repeats")} size="sm" value={repeats} options={REPEATS.map((n) => ({ value: n, label: formatNumber(Number(n)) }))} onChange={(n) => !active && setRepeats(n)} />
        </Row>
        <Row label={t("dvr.benchmark.warmup")} hint={t("dvr.benchmark.warmupHint")}>
          <Switch aria-label={t("dvr.benchmark.warmup")} checked={warmup} disabled={active} onCheckedChange={setWarmup} />
        </Row>
        <Row label={t("dvr.benchmark.uncapped")} hint={t("dvr.benchmark.uncappedHint")}>
          <Switch aria-label={t("dvr.benchmark.uncapped")} checked={uncapped} disabled={active} onCheckedChange={setUncapped} />
        </Row>
      </Group>
      <Group
        title={t("dvr.benchmark.setups")}
        description={t("dvr.benchmark.setupsHint")}
        action={
          <Button size="sm" disabled={active || setups.length >= MAX_SETUPS} onClick={() => setSetups((now) => [...now, SAME])}>
            <Plus /> {t("dvr.benchmark.add")}
          </Button>
        }
      >
        <Row label={t("dvr.benchmark.now")} hint={w.settings(view.now).join(" · ")} />
        {setups.map((setup, i) => (
          <Setup key={i} n={i + 1} view={view} setup={setup} disabled={active} onChange={(next) => setSetups((now) => now.map((x, at) => (at === i ? next : x)))} onRemove={() => setSetups((now) => now.filter((_, at) => at !== i))} />
        ))}
      </Group>
      {chosen.length >= 2 && <Compare project={project} runs={chosen} onClear={() => setPicked([])} />}
      <Group title={t("dvr.benchmark.results")} description={view.runs.length > 1 ? t("dvr.benchmark.pickHint") : undefined}>
        {view.runs.length === 0 ? (
          <p className="px-4 py-5 text-body text-fg-3">{t("dvr.benchmark.empty")}</p>
        ) : (
          <ul className="divide-y divide-line">
            {view.runs.map((run) => (
              <RunRow key={run.id} run={run} picked={chosen} onPick={() => pick(run.id)} onRemove={() => void remove(run.id)} />
            ))}
          </ul>
        )}
      </Group>
    </div>
  )
}
