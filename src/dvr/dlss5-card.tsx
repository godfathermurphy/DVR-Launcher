import { useEffect, useState } from "react"
import { Check, X } from "lucide-react"
import { Switch } from "@/components/ui/switch"
import { NeuralRuntimeRow } from "@/features/library/neural-runtime"
import { useT } from "@/i18n"
import { act } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { LarpSettingsView, NeuralRuntimeView, NeuralWhy, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { BrandMark } from "./brands"
import { SCALE_CHOICES, lastShow, neuralNeeds, scalePicked, type LastShow, type NeedState, type ScaleChoice } from "./neural-runtime"

type T = ReturnType<typeof useT>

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

function Need({ state, text, yours }: { state: NeedState; text: string; yours?: string | null }) {
  return (
    <li className="flex items-start gap-2 text-[12px] leading-[17px]">
      {state === "ok" ? <Check className="mt-px size-3.5 shrink-0 text-ok" /> : state === "bad" ? <X className="mt-px size-3.5 shrink-0 text-bad" /> : <span className="mx-[5px] mt-[6px] size-1 shrink-0 rounded-full bg-white/35" />}
      <span className="min-w-0 text-fg-2">
        {text}
        {yours && <span className="text-fg-4"> · <bdi>{yours}</bdi></span>}
      </span>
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
  return (
    <section className="mt-3 w-full max-w-[560px] overflow-hidden rounded-2xl border border-white/[0.09] bg-[rgb(10_8_14/0.62)] backdrop-blur-md">
      <div className="flex items-center gap-4 bg-[linear-gradient(180deg,#26272b,#151518)] px-4 py-3">
        <div className="relative grid h-[74px] w-[118px] shrink-0 place-items-center rounded-[10px] bg-[#1c1d21] shadow-[inset_0_0_0_1px_rgb(255_255_255/0.06)]">
          <div className="absolute inset-x-3 top-1.5 flex justify-between">{Array.from({ length: 9 }, (_, i) => <span key={i} className="h-[3px] w-[6px] rounded-[1px] bg-[#9a9ca4]" />)}</div>
          <div className="absolute inset-x-3 bottom-1.5 flex justify-between">{Array.from({ length: 9 }, (_, i) => <span key={i} className="h-[3px] w-[6px] rounded-[1px] bg-[#9a9ca4]" />)}</div>
          <div className="absolute inset-y-3 start-1 flex flex-col justify-between">{Array.from({ length: 5 }, (_, i) => <span key={i} className="h-[4px] w-[3px] rounded-[1px] bg-[#9a9ca4]" />)}</div>
          <div className="absolute inset-y-3 end-1 flex flex-col justify-between">{Array.from({ length: 5 }, (_, i) => <span key={i} className="h-[4px] w-[3px] rounded-[1px] bg-[#9a9ca4]" />)}</div>
          <div className="flex h-[44px] w-[78px] flex-col items-center justify-center gap-0.5 rounded-[6px] bg-[linear-gradient(160deg,#eceef2,#b9bcc4_55%,#dadde3)] shadow-[0_0_0_2px_#101114,inset_0_1px_0_rgb(255_255_255/0.6)]">
            <BrandMark brand="nvidia" className="text-[15px] text-[#15161a]" />
            <span className="font-display text-[11px] font-extrabold tracking-wide text-[#15161a]" dir="ltr">DLSS 5</span>
          </div>
        </div>
        <div className="min-w-0">
          <h3 className="font-display text-[16px] font-extrabold" dir="ltr">{t("dvr.dlss5.title")}</h3>
          <p className="mt-0.5 text-[12px] leading-[17px] text-fg-3">{t("dvr.dlss5.lead")}</p>
        </div>
      </div>
      <div className="px-4 pb-3">
        <p className="mt-3 text-[11px] font-semibold uppercase tracking-[0.12em] text-fg-4">{t("dvr.dlss5.needs")}</p>
        <ul className="mt-1.5 space-y-1">
          <Need state={needs.card} text={t("dvr.dlss5.needCard")} yours={view.card ? t("dvr.dlss5.yours", { value: view.card }) : null} />
          <Need state={needs.driver} text={t("dvr.dlss5.needDriver", { min: view.min_driver })} yours={view.driver ? t("dvr.dlss5.yours", { value: view.driver }) : null} />
          <Need state={needs.upscaler} text={t("dvr.dlss5.needUpscaler")} yours={needs.upscaler === "bad" ? t("dvr.dlss5.upscalerOff") : null} />
        </ul>
        <p className="mt-2 text-[11.5px] leading-[16px] text-fg-3">{t("dvr.dlss5.cost")}</p>
        <p className="mt-3 text-[12.5px] font-semibold text-fg-2">{t("dvr.dlss5.step1")}</p>
        <div className="-mx-1">
          <NeuralRuntimeRow project={p} />
        </div>
        {option && (
          <>
            <div className="mt-2 flex items-center justify-between gap-3">
              <p className="text-[12.5px] font-semibold text-fg-2">{t("dvr.dlss5.step2")}</p>
              <Switch checked={on} onCheckedChange={() => change("neural_rendering", on ? "default" : "on")} disabled={(!ready && !on) || running || saving} aria-label={t("dvr.dlss5.step2")} />
            </div>
            {!ready && !on && <p className="mt-1 text-[11.5px] text-fg-4">{t("dvr.dlss5.first")}</p>}
          </>
        )}
        {scale && (
          <>
            <p className="mt-3 text-[12.5px] font-semibold text-fg-2">{t("dvr.dlss5.step3")}</p>
            <div role="radiogroup" aria-label={t("dvr.dlss5.step3")} className="mt-1.5 grid grid-cols-4 gap-1.5">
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
                    className={cn(
                      "rounded-lg px-2 py-1.5 text-start transition disabled:cursor-not-allowed disabled:opacity-45",
                      chosen ? "bg-white/[0.12] ring-1 ring-[var(--dvr-accent)]" : "bg-white/[0.05] hover:bg-white/[0.09]",
                    )}
                  >
                    <span className="block font-display text-[14px] font-bold tabular-nums" dir="ltr">{choice}</span>
                    <span className="block text-[10.5px] leading-[13px] text-fg-3">{t(`dvr.dlss5.scale.${SCALE_HINT[choice]}`)}</span>
                  </button>
                )
              })}
            </div>
            <p className="mt-1.5 text-[11.5px] leading-[16px] text-fg-4">{t("dvr.dlss5.scaleNote")}</p>
          </>
        )}
        {(option || scale) && running && <p className="mt-1.5 text-[11.5px] text-warn">{t("dvr.dlss5.closed")}</p>}
        <p className="mt-3 text-[12.5px] font-semibold text-fg-2">{t("dvr.dlss5.step4")}</p>
        <p className="mt-0.5 text-[11.5px] leading-[16px] text-fg-3">{t("dvr.dlss5.inGame")}</p>
        <LastGame show={lastShow(view, { on, upscaler: upscaler?.value ?? null })} min={view.min_driver} />
      </div>
    </section>
  )
}
