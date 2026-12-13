import { ChevronDown, ChevronLeft } from "lucide-react"
import { useCallback, useEffect, useState } from "react"
import { Group, Row } from "@/components/ui/group"
import { Select } from "@/components/ui/select"
import { useT } from "@/i18n"
import dvrMessages from "@/i18n/messages/en/dvr"
import larpMessages from "@/i18n/messages/en/larp"
import { run, useStore } from "@/lib/store"
import type { LarpOption, LarpSettingsView, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { BestSettingsCard } from "@/dvr/best-settings"

type PictureKey = keyof typeof larpMessages.picture
type UntestedKey = keyof typeof larpMessages.untestedOptions
type ValueWord = keyof typeof larpMessages.values

type ExtraKey = keyof typeof dvrMessages.larpx

export const isPicture = (key: string): key is PictureKey => key in larpMessages.picture
export const isUntested = (key: string): key is UntestedKey => key in larpMessages.untestedOptions
export const isExtra = (key: string): key is ExtraKey => key in dvrMessages.larpx

const GROUPS: { id: string; keys: string[] }[] = [
  { id: "upscaling", keys: ["resolution", "upscaler", "upscaler_mode", "upscaler_sharpening", "upscaler_sharpener", "frame_generation", "frame_generator", "ray_reconstruction", "reflex", "antilag2", "frame_rate", "sync_interval"] },
  { id: "picture", keys: ["hdr", "hdr_paper_white", "hdr_peak_nits", "exposure", "gamma", "taa", "scaling_mode", "motion_blur", "motion_blur_limit", "motion_blur_scale", "depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze", "film_grain", "lens_flares"] },
  { id: "world", keys: ["draw_scale", "crowd_density", "traffic_density", "weather_fix"] },
  { id: "display", keys: ["display_mode", "texture_detail", "nvapi_cvv", "hud_placement", "hud_scale", "first_person", "language"] },
]

const DEFAULTS: Partial<Record<PictureKey, string>> = {
  upscaler_mode: "performance",
  upscaler_sharpening: "off",
  frame_generation: "off",
  reflex: "on",
  exposure: "0.0",
  gamma: "15",
  motion_blur_limit: "16",
  motion_blur_scale: "1",
  texture_detail: "full",
  nvapi_cvv: "off",
  hud_placement: "centered",
  hud_scale: "100%",
  first_person: "off",
}

export const WORDS: Record<string, ValueWord> = {
  off: "off",
  on: "on",
  boost: "boost",
  low: "low",
  medium: "medium",
  high: "high",
  ultra: "ultra",
  native: "native",
  "ultra quality": "ultraQuality",
  quality: "quality",
  balanced: "balanced",
  performance: "performance",
  "ultra performance": "ultraPerformance",
  full: "full",
  "1 level down": "oneLevelDown",
  "2 levels down": "twoLevelsDown",
  centered: "centered",
  "screen edges": "screenEdges",
}

export const PRODUCTS: Record<string, string> = {
  dlss: "DLSS",
  fsr: "FSR",
  dittosr: "DittoSR",
  xess: "XeSS",
  ditto: "DittoSR",
  mvfg: "MVFG",
}

export function LarpGameSettings({ project: p, back }: { project: Project; back(): void }) {
  const t = useT()
  const [view, setView] = useState<LarpSettingsView | null>(null)
  const [more, setMore] = useState(false)
  const playing = useStore((s) => !!s.snap && s.snap.job.running && s.snap.job.repo === p.repo && s.snap.job.stage_kind === "playing")
  const load = useCallback(() => {
    void run<LarpSettingsView>({ type: "larp_settings", repo: p.repo }).then((found) => found && setView(found))
  }, [p.repo])

  useEffect(load, [load, playing])

  const running = playing || !!view?.running
  const locked = !view || !view.exists || running
  const set = async (key: string, value: string) => {
    const next = await run<LarpSettingsView>({ type: "set_larp_setting", repo: p.repo, key, value })
    if (next) setView(next)
    else load()
  }

  const label = (o: LarpOption) => (isPicture(o.key) ? t(`larp.picture.${o.key}.label`) : isExtra(o.key) ? t(`dvr.larpx.${o.key}.label`) : isUntested(o.key) ? t(`larp.untestedOptions.${o.key}`) : (o.label ?? o.key))
  const hint = (o: LarpOption) => {
    const base = isPicture(o.key) ? t(`larp.picture.${o.key}.hint`) : isExtra(o.key) ? t(`dvr.larpx.${o.key}.hint`) : (o.about ?? "")
    return o.launch ? `${base} ${t("dvr.larpLaunch")}`.trim() : base
  }
  const valueLabel = (key: string, value: string): string => {
    const word = WORDS[value.toLowerCase()]
    if (word) return t(`larp.values.${word}`)
    const extra = value.toLowerCase()
    if (extra === "borderless" || extra === "windowed" || extra === "rcas" || extra === "cas") return t(`dvr.larpWords.${extra}`)
    const product = PRODUCTS[value.toLowerCase()]
    if (product) return product
    if (key === "resolution") return value.replace("x", " × ")
    if (key === "exposure") return `${value} EV`
    return value
  }
  const select = (o: LarpOption, label: string) => {
    const current = o.value.toLowerCase() === "default" ? "default" : (o.choices.find((c) => c.toLowerCase() === o.value.toLowerCase()) ?? o.value)
    const fallback = isPicture(o.key) ? DEFAULTS[o.key] : undefined
    const options = [
      { value: "default", label: fallback ? t("larp.defaultIs", { value: valueLabel(o.key, fallback) }) : t("larp.default") },
      ...o.choices.map((c) => ({ value: c, label: valueLabel(o.key, c) })),
    ]
    return <Select label={label} value={current} options={options} disabled={o.launch ? !view : locked} onChange={(value) => void set(o.key, value)} />
  }

  const byKey = new Map((view?.options ?? []).map((o) => [o.key, o]))
  const grouped = new Set(GROUPS.flatMap((g) => g.keys))
  const leftover = (view?.options ?? []).filter((o) => o.section === "picture" && !grouped.has(o.key))
  const groups = [...GROUPS, { id: "more", keys: leftover.map((o) => o.key) }]
  const untested = (view?.options ?? []).filter((o) => o.section === "untested" && (isUntested(o.key) || view?.from_source))
  const note = !view ? null : running ? t("larp.running") : !view.exists ? t("larp.missing", { name: p.name }) : null

  return (
    <div className="max-w-[760px] space-y-8">
      <div>
        <button type="button" onClick={back} className="flex cursor-pointer items-center gap-1 text-secondary text-fg-3 hover:text-fg">
          <ChevronLeft className="size-4" /> {t("common.back")}
        </button>
        <h3 className="mt-4 text-lead font-semibold text-fg">{t("larp.title")}</h3>
        <p className="mt-1 text-secondary text-fg-3">{t("larp.description", { name: p.name })}</p>
        {note && <p className="mt-3 text-body text-fg-2">{note}</p>}
      </div>
      <BestSettingsCard project={p} onChanged={load} />
      {view && (
        <>
          {groups.map((group) => {
            const rows = group.keys.map((key) => byKey.get(key)).filter((o): o is LarpOption => !!o)
            if (rows.length === 0) return null
            const title = group.id === "world" ? t("dvr.larpGroups.world") : group.id === "more" ? t("dvr.larpGroups.more") : t(`larp.groups.${group.id as "upscaling" | "picture" | "display"}`)
            return (
              <Group key={group.id} title={title}>
                {rows.map((o) => (
                  <Row key={o.key} label={label(o)} hint={hint(o)}>
                    {select(o, label(o))}
                  </Row>
                ))}
              </Group>
            )
          })}
          {untested.length > 0 && (
            <Group title={more ? t("larp.untested", { name: p.name }) : undefined}>
              <button type="button" onClick={() => setMore((v) => !v)} aria-expanded={more} className="group block w-full cursor-pointer text-start">
                <Row label={more ? t("larp.showLess") : t("larp.showMore", { count: untested.length })} hint={t("larp.untestedHint", { name: p.name })}>
                  <ChevronDown className={cn("size-4 text-fg-4 transition-transform duration-150 group-hover:text-fg motion-reduce:transition-none", more && "rotate-180")} aria-hidden />
                </Row>
              </button>
              {more &&
                untested.map((o) => (
                  <Row key={o.key} label={label(o)} hint={isUntested(o.key) ? undefined : o.about}>
                    {select(o, label(o))}
                  </Row>
                ))}
            </Group>
          )}
        </>
      )}
    </div>
  )
}
