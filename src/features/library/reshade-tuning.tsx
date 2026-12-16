import { useEffect, useRef, useState } from "react"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import { run } from "@/lib/store"
import type { Project, ReshadeTune, ReshadeView } from "@/lib/types"

const TUNE_IDS = ["sharpness", "vibrance", "contrast", "brightness", "saturation", "vignette", "grain"] as const
type TuneId = (typeof TUNE_IDS)[number]
const isTuneId = (id: string): id is TuneId => (TUNE_IDS as readonly string[]).includes(id)

function shown(value: number, signed: boolean) {
  const percent = Math.round(value * 100)
  return signed && percent > 0 ? `+${percent}` : String(percent)
}

function TuneSlider({ repo, item, label, disabled }: { repo: string; item: ReshadeTune; label: string; disabled: boolean }) {
  const [value, setValue] = useState(item.value)
  const latest = useRef(item.value)
  const sent = useRef(item.value)
  useEffect(() => {
    setValue(item.value)
    latest.current = item.value
    sent.current = item.value
  }, [item.value])
  const commit = () => {
    if (latest.current === sent.current) return
    sent.current = latest.current
    void run({ type: "reshade_tune", repo, id: item.id, value: latest.current })
  }
  const signed = item.min < 0
  return (
    <label className="flex items-center gap-3 py-1.5">
      <span className="w-28 shrink-0 text-[12.5px] text-fg-2">{label}</span>
      <input
        type="range"
        min={item.min}
        max={item.max}
        step={item.step}
        value={value}
        disabled={disabled}
        aria-label={label}
        aria-valuetext={shown(value, signed)}
        onChange={(e) => {
          const next = Number(e.target.value)
          latest.current = next
          setValue(next)
        }}
        onPointerUp={commit}
        onKeyUp={commit}
        onBlur={commit}
        className="min-w-0 flex-1 cursor-pointer accent-[var(--dvr-accent,#9d06fb)] disabled:cursor-default disabled:opacity-45"
      />
      <span className="w-10 shrink-0 text-end text-[12px] tabular-nums text-fg-3" dir="ltr">
        {shown(value, signed)}
      </span>
    </label>
  )
}

export function ReshadeTuning({ p, r }: { p: Project; r: ReshadeView }) {
  const t = useT()
  if (!r.installed) return null
  const working = !!r.busy || r.waiting
  const failed = r.failed_effects ?? []
  return (
    <div className="space-y-4">
      {(r.repair || failed.length > 0) && (
        <div role="alert" className="flex flex-wrap items-center gap-3 rounded-xl border border-[#ff7a7a]/30 bg-[#ff7a7a]/[0.07] px-4 py-3">
          <p className="min-w-0 flex-1 text-[12.5px] leading-relaxed text-fg-2">
            {failed.length > 0 ? t("dvr.reshadeTune.repairFailed", { names: failed.join(", ") }) : t("dvr.reshadeTune.repairNeeded")}
          </p>
          <button type="button" disabled={working} onClick={() => void run({ type: "reshade_repair", repo: p.repo })} className="rounded-[10px] bg-white/[0.12] px-3.5 py-2 text-[13px] font-semibold text-fg transition hover:bg-white/[0.18] disabled:opacity-50">
            {t("dvr.reshadeTune.repair")}
          </button>
        </div>
      )}
      {r.tune && (
        <div>
          <p className="text-[12px] font-semibold uppercase tracking-wide text-fg-3">{t("dvr.reshadeTune.title")}</p>
          <p className="mt-1 text-[12px] text-fg-3">{t("dvr.reshadeTune.lead")}</p>
          <div className="mt-2">
            {r.tune.filter((item) => isTuneId(item.id)).map((item) => (
              <TuneSlider key={item.id} repo={p.repo} item={item} label={t(`dvr.reshadeTune.items.${item.id as TuneId}`)} disabled={working || !r.on} />
            ))}
          </div>
        </div>
      )}
      <div className="flex items-start gap-3">
        <div className="min-w-0 flex-1">
          <p className="text-[13px] font-semibold text-fg">{t("dvr.reshadeTune.performance")}</p>
          <p className="mt-0.5 text-[12px] leading-relaxed text-fg-3">{t("dvr.reshadeTune.performanceHint")}</p>
        </div>
        <Switch checked={r.performance ?? true} disabled={working} onCheckedChange={(on) => void run({ type: "reshade_performance", repo: p.repo, on })} aria-label={t("dvr.reshadeTune.performance")} />
      </div>
      <p className="text-[12px] text-fg-4">{t("dvr.reshadeTune.keys")}</p>
    </div>
  )
}
