import { useEffect, useState } from "react"
import { Check, ChevronDown, Cpu, HardDriveDownload, type LucideIcon, Scaling, X } from "lucide-react"
import { Switch } from "@/components/ui/switch"
import { NeuralRuntimeRow } from "@/features/library/neural-runtime"
import { useT } from "@/i18n"
import { act } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { LarpSettingsView, NeuralRuntimeView, NeuralWhy, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { SCALE_CHOICES, lastShow, neuralNeeds, scalePicked, type LastShow, type NeedState, type ScaleChoice } from "./neural-runtime"
import { Grain, Track } from "./pictos"

type T = ReturnType<typeof useT>

const GRAIN = { "100%": 9, "75%": 7, "50%": 5, "25%": 3 } as const satisfies Record<ScaleChoice, number>

const SCALE_HINT = { "100%": "full", "75%": "most", "50%": "half", "25%": "quarter" } as const satisfies Record<ScaleChoice, string>

function whyText(t: T, why: NeuralWhy, rtx50: boolean, min: string): string {
  switch (why) {
    case "driver_offer":
      return rtx50 ? t("dvr.dlss5.why.driver_offer_rtx50") : t("dvr.dlss5.why.driver_offer")
    case "old_driver":
      return t("dvr.dlss5.why.old_driver", { min })
    case "other":
      return t("dvr.dlss5.why.given")
    default:
      return t(`dvr.dlss5.why.${why}`)
  }
}

function headline(t: T, show: Extract<LastShow, { kind: "last" }>): string {
  const o = show.outcome
  switch (o.ran) {
    case "worked":
      return o.scale ? t("dvr.dlss5.last.worked", { scale: String(o.scale) }) : t("dvr.dlss5.last.workedPlain")
    case "no_upscaler":
      return t("dvr.dlss5.last.noUpscaler")
    default:
      return t(`dvr.dlss5.last.${o.ran}`)
  }
}

function Need({ state, text, yours, icon: Icon }: { state: NeedState; text: string; yours?: string | null; icon: LucideIcon }) {
  return (
    <li className={cn("relative flex min-w-0 flex-col gap-1.5 p-3 [clip-path:polygon(0_0,calc(100%_-_10px)_0,100%_10px,100%_100%,0_100%)]", state === "ok" ? "bg-[#76b900]/12" : state === "bad" ? "bg-[#ff6b7a]/12" : "bg-white/[0.05]")}>
      <span className="flex items-center gap-2">
        <Icon aria-hidden className={cn("size-[18px]", state === "ok" ? "text-[#9ee63a]" : state === "bad" ? "text-[#ff9aa4]" : "text-fg-3")} strokeWidth={1.9} />
        {state === "ok" ? <Check aria-hidden className="size-3.5 text-[#9ee63a]" strokeWidth={3} /> : state === "bad" ? <X aria-hidden className="size-3.5 text-[#ff9aa4]" strokeWidth={3} /> : null}
      </span>
      <span className="text-[11.5px] leading-[16px] text-fg-2">{text}</span>
      {yours && <span className="mt-auto text-[11px] leading-[14px] text-fg-4"><bdi>{yours}</bdi></span>}
    </li>
  )
}

function LastGame({ show, min }: { show: LastShow; min: string }) {
  const t = useT()
  if (show.kind === "none") return <p className="mt-3 text-[11.5px] leading-[16px] text-fg-4">{t("dvr.dlss5.last.none")}</p>
  const o = show.outcome
  const tone = o.ran === "worked" ? (o.why ? "warn" : "ok") : o.ran === "failed" || o.ran === "no_upscaler" ? "bad" : "plain"
  const why = o.why ? whyText(t, o.why, show.rtx50, min) : null
  return (
    <div className="mt-3 rounded-xl bg-white/[0.045] px-3 py-2.5 ring-1 ring-white/[0.06]">
      <p className="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-4">
        <span className={cn("size-1.5 rounded-full", tone === "ok" ? "bg-ok" : tone === "bad" ? "bg-bad" : tone === "warn" ? "bg-warn" : "bg-white/35")} />
        {t("dvr.dlss5.last.title")}
      </p>
      <p className={cn("mt-1 text-[12.5px] font-semibold", tone === "ok" ? "text-ok" : tone === "bad" ? "text-bad" : tone === "warn" ? "text-warn" : "text-fg-2")}>{headline(t, show)}</p>
      <div className="mt-0.5 space-y-0.5 text-[11.5px] leading-[16px] text-fg-3">
        {o.ran === "worked" && o.memory && <p>{t("dvr.dlss5.last.memory")}</p>}
        {o.ran === "worked" && why && <p>{t("dvr.dlss5.last.later")}</p>}
        {why && <p>{why}</p>}
        {o.why === "other" && o.detail && <p className="text-fg-4" dir="ltr">{o.detail}</p>}
        {show.stale && <p className="text-fg-4">{t("dvr.dlss5.last.stale")}</p>}
        {show.changed && <p className="text-fg-4">{t("dvr.dlss5.last.changed")}</p>}
      </div>
    </div>
  )
}

export function stepText(text: string): string {
  return text.replace(/^[\s\u200e\u200f\u2066-\u2069]*\d+[\u200e\u200f\u2066-\u2069]*[.)-]\s*/, "")
}

export function Dlss5Card({ p }: { p: Project }) {
  const fetch = useStore((s) => s.snap?.neural ?? null)
  const step = fetch && fetch.repo === p.repo ? fetch.step : null
  const playing = useStore((s) => !!s.snap?.job?.running && s.snap.job.repo === p.repo)
  const [view, setView] = useState<NeuralRuntimeView | null>(null)
  const [game, setGame] = useState<LarpSettingsView | null>(null)
  const [saving, setSaving] = useState(false)
  useEffect(() => {
    act<NeuralRuntimeView>({ type: "neural_runtime", repo: p.repo }).then(setView).catch(() => setView(null))
    act<LarpSettingsView>({ type: "larp_settings", repo: p.repo }).then(setGame).catch(() => setGame(null))
  }, [p.repo, step, playing])
  if (!view?.supported) return null
  const change = async (key: string, value: string) => {
    setSaving(true)
    const next = await run<LarpSettingsView>({ type: "set_larp_setting", repo: p.repo, key, value })
    setSaving(false)
    if (next) setGame(next)
  }
  return <Dlss5View p={p} view={view} game={game} saving={saving} change={(key, value) => void change(key, value)} />
}

export function Dlss5View({ p, view, game, saving, change }: { p: Project; view: NeuralRuntimeView; game: LarpSettingsView | null; saving: boolean; change: (key: string, value: string) => void }) {
  const t = useT()
  const find = (key: string) => game?.options.find((o) => o.key === key) ?? null
  const option = find("neural_rendering")
  const scale = find("neural_rendering_scale")
  const upscaler = find("upscaler")
  const on = option?.value === "on"
  const ready = view.state === "installed"
  const running = !!game?.running || view.running
  const picked = scalePicked(scale?.value)
  const offered = SCALE_CHOICES.filter((choice) => !scale || scale.choices.includes(choice))
  const needs = neuralNeeds(view, upscaler ? upscaler.value : null)
  const last = lastShow(view, { on, upscaler: upscaler?.value ?? null })
  const at = !ready ? 0 : !on ? 1 : last.kind === "last" && last.outcome.ran === "worked" ? 4 : 3
  return (
    <section className="dvr-card w-full overflow-hidden">
      <div className="flex items-center gap-4 px-6 pt-6">
        <img src="/brands/dlss5.png" alt={t("dvr.dlss5.title")} draggable={false} className="h-[42px] w-auto object-contain" />
        {option && <span className="ms-auto"><Switch checked={on} onCheckedChange={() => change("neural_rendering", on ? "default" : "on")} disabled={(!ready && !on) || running || saving} aria-label={t("dvr.dlss5.step2")} /></span>}
      </div>
      <p className="px-6 pt-3 text-[13px] leading-relaxed text-fg-2">{t("dvr.dlss5.lead")}</p>
      <div className="px-6 pt-5 pb-6">
        <Track steps={[t("dvr.dlss5.step1"), t("dvr.dlss5.step2"), t("dvr.dlss5.step3"), t("dvr.dlss5.step4")].map(stepText)} at={at} />
        <div className="mt-4"><NeuralRuntimeRow project={p} card /></div>
        {!ready && !on && option && <p className="mt-2 text-[11.5px] text-fg-4">{t("dvr.dlss5.first")}</p>}
        {scale && (
          <div role="radiogroup" aria-label={t("dvr.dlss5.step3")} className="mt-4 grid grid-cols-4 gap-2">
            {offered.map((choice) => {
              const chosen = picked === choice
              return (
                <button
                  key={choice}
                  type="button"
                  role="radio"
                  aria-checked={chosen}
                  disabled={running || saving}
                  onClick={() => !chosen && change("neural_rendering_scale", choice)}
                  className={cn("group flex flex-col gap-2 p-3 text-start transition-colors [clip-path:polygon(0_0,calc(100%_-_10px)_0,100%_10px,100%_100%,10px_100%,0_calc(100%_-_10px))] disabled:cursor-not-allowed disabled:opacity-45", chosen ? "bg-[#76b900]/22" : "bg-white/[0.05] hover:bg-white/[0.1]")}
                >
                  <Grain cells={GRAIN[choice]} on={chosen} />
                  <span className="block font-display text-[15px] font-extrabold tabular-nums" dir="ltr">{choice}</span>
                  <span className="block text-[11px] leading-[14px] text-fg-3">{t(`dvr.dlss5.scale.${SCALE_HINT[choice]}`)}</span>
                </button>
              )
            })}
          </div>
        )}
        {(option || scale) && running && <p className="mt-2 text-[11.5px] text-warn">{t("dvr.dlss5.closed")}</p>}
        <LastGame show={last} min={view.min_driver} />
        <details className="group/needs mt-4 border-t border-white/[0.07] pt-3" open={needs.card === "bad" || needs.driver === "bad" || needs.upscaler === "bad" || undefined}>
          <summary className="flex cursor-pointer list-none items-center gap-1.5 text-[12.5px] font-semibold text-fg-3 transition-colors select-none hover:text-fg"><ChevronDown aria-hidden className="size-4 transition-transform group-open/needs:rotate-180" />{t("dvr.dlss5.needs")}</summary>
          <ul className="mt-3 grid grid-cols-3 gap-2">
            <Need icon={Cpu} state={needs.card} text={t("dvr.dlss5.needCard")} yours={view.card ? t("dvr.dlss5.yours", { value: view.card }) : null} />
            <Need icon={HardDriveDownload} state={needs.driver} text={t("dvr.dlss5.needDriver", { min: view.min_driver })} yours={view.driver ? t("dvr.dlss5.yours", { value: view.driver }) : null} />
            <Need icon={Scaling} state={needs.upscaler} text={t("dvr.dlss5.needUpscaler")} yours={needs.upscaler === "bad" ? t("dvr.dlss5.upscalerOff") : null} />
          </ul>
          <div className="mt-3 space-y-1.5 text-[11.5px] leading-[17px] text-fg-3">
            <p>{t("dvr.dlss5.cost")}</p>
            {scale && <p>{t("dvr.dlss5.scaleNote")}</p>}
            <p>{t("dvr.dlss5.inGame")}</p>
          </div>
        </details>
      </div>
    </section>
  )
}
