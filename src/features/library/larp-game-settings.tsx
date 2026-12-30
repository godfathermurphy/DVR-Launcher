import { ChevronDown, ChevronLeft, Moon } from "lucide-react"
import { Fragment, useCallback, useEffect, useState } from "react"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Select } from "@/components/ui/select"
import { useT } from "@/i18n"
import dvrMessages from "@/i18n/messages/en/dvr"
import larpMessages from "@/i18n/messages/en/larp"
import { run, useStore } from "@/lib/store"
import type { LarpOption, LarpSettingsView, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { BestSettingsCard } from "@/dvr/best-settings"
import { NeuralRuntimeRow } from "./neural-runtime"
import { colourValues, lookNow, lookValues, looksFor, type LookChoice, type LookValues } from "./picture-looks"

type PictureKey = keyof typeof larpMessages.picture
type UntestedKey = keyof typeof larpMessages.untestedOptions
type ValueWord = keyof typeof larpMessages.values

type ExtraKey = keyof typeof dvrMessages.larpx

export const isPicture = (key: string): key is PictureKey => key in larpMessages.picture
export const isUntested = (key: string): key is UntestedKey => key in larpMessages.untestedOptions
export const isExtra = (key: string): key is ExtraKey => key in dvrMessages.larpx
const isWord = (value: string): value is Exclude<keyof typeof dvrMessages.larpWords, "style"> => value !== "style" && value in dvrMessages.larpWords

const RENAMED: Record<string, string> = {
  lod_scale: "object_detail_distance",
  tex_lod_scale_global: "texture_distance_all",
  tex_lod_scale_mat_high: "texture_distance_high_mat",
  tex_lod_scale_mat_med: "texture_distance_medium_mat",
  tex_lod_scale_mat_low: "texture_distance_low_mat",
  tex_lod_scale_buildings: "texture_distance_buildings",
  tex_lod_scale_objects: "texture_distance_objects",
  tex_lod_scale_hd: "texture_distance_hd_models",
  tex_lod_scale_orphan_hd: "texture_distance_lone_hd",
  tex_lod_scale_lod: "texture_distance_distant",
  tex_lod_scale_slod1: "texture_distance_far_1",
  tex_lod_scale_slod2: "texture_distance_far_2",
  tex_lod_scale_slod3: "texture_distance_far_3",
  tex_lod_scale_slod4: "texture_distance_far_4",
  max_tex_upgrades_per_frame: "texture_upgrades_a_frame",
  decoration_resolution_shift: "decoration_texture_shift",
  manual_mip_bias: "texture_level_bias",
  ped_max_texture_quality: "people_texture_limit",
  ped_prop_max_texture_quality: "people_props_texture_limit",
  vehicle_max_texture_quality: "vehicle_texture_limit",
  weapon_max_texture_quality: "weapon_texture_limit",
}

export const currentKey = (key: string): string => RENAMED[key] ?? key

const GROUPS: { id: string; keys: string[] }[] = [
  { id: "upscaling", keys: ["resolution", "upscaler", "upscaler_mode", "upscaler_sharpening", "upscaler_sharpener", "frame_generation", "frame_generator", "ray_reconstruction", "dlss_rr", "raw_reflections", "fsr_rr", "neural_rendering", "neural_rendering_scale", "reflex", "frame_warp", "frame_warp_reach", "antilag2", "frame_rate", "frame_pacer", "sync_interval"] },
  { id: "neural", keys: ["neural_intensity", "neural_tone", "neural_structure", "neural_skin", "neural_style", "neural_level", "neural_scale", "neural_local_tone", "neural_auto_mask", "neural_keep_lights", "neural_force"] },
  { id: "picture", keys: ["picture_preset", "hdr", "hdr_paper_white", "hdr_peak_nits", "hdr_peak_brightness", "hdr_brightness", "hdr_black_level", "exposure", "gamma", "taa", "scaling_mode", "motion_blur", "motion_blur_limit", "motion_blur_scale", "depth_of_field", "vignette", "aim_vignette", "no_vignette", "effect_vignettes", "dark_edges", "no_letterbox", "heat_haze", "film_grain", "lens_flares"] },
  { id: "colour", keys: ["color_cine", "color_saturation", "color_contrast", "color_warmth", "color_tint_strength", "color_tint", "color_split", "color_shadow_tint", "color_light_tint", "color_two_strip", "color_neutral_greys", "color_clarity", "color_sharpness", "color_grain", "color_vignette"] },
  { id: "world", keys: ["draw_scale", "crowd_density", "traffic_density", "full_reflections", "reflection_sparkles", "texture_sharpness", "sharp_at_speed", "anisotropic_16", "weather_fix", "rain_fix"] },
  { id: "display", keys: ["display_mode", "texture_detail", "nvapi_cvv", "hud_placement", "hud_scale", "first_person", "first_person_fov", "trainer", "panel_scale", "perf_alerts", "memory_warning", "quiet_behind", "language"] },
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
  xefg: "XeSS FG",
  "ps5-pro": "PS5 Pro",
}

const NIGHT_GAMMA = "30"

const darkNights = (o: LarpOption) => o.key === "gamma" && o.choices.includes(NIGHT_GAMMA) && (o.value.toLowerCase() === "default" || Number.parseFloat(o.value) < 20)

function NightTip({ locked, onSet }: { locked: boolean; onSet(): void }) {
  const t = useT()
  return (
    <span className="mt-2 flex items-center gap-3 rounded-md bg-fill-2 px-3 py-2">
      <Moon className="size-4 shrink-0 text-fg-3" aria-hidden />
      <span className="min-w-0 flex-1 text-fg-2">{t("dvr.larpNight.tip")}</span>
      <Button size="sm" variant="secondary" disabled={locked} onClick={onSet}>
        {t("dvr.larpNight.set")}
      </Button>
    </span>
  )
}

const keptLook = (repo: string) => `dvr.look.${repo}`

function readLook(repo: string): LookValues | null {
  try {
    const found: unknown = JSON.parse(localStorage.getItem(keptLook(repo)) ?? "null")
    return Array.isArray(found) ? (found as LookValues) : null
  } catch {
    return null
  }
}

function keepLook(repo: string, values: LookValues) {
  try {
    localStorage.setItem(keptLook(repo), JSON.stringify(values))
  } catch {
    return
  }
}

function LookRow({ repo, options, locked, onSet }: { repo: string; options: LarpOption[]; locked: boolean; onSet(values: LookValues): void }) {
  const t = useT()
  const looks = looksFor(options)
  if (looks.length === 0) return null
  const current = lookNow(options)
  const own = current === "custom" ? colourValues(options) : readLook(repo)
  const choices: LookChoice[] = ["none", ...looks, ...(own ? (["custom"] as const) : [])]
  const pick = (id: LookChoice) => {
    if (id === current) return
    if (current === "custom") keepLook(repo, colourValues(options))
    if (id === "custom") return own && onSet(own)
    onSet(lookValues(id, options))
  }
  return (
    <Row label={t("dvr.looks.label")} hint={t(`dvr.looks.${current}.hint`)}>
      <Select label={t("dvr.looks.label")} value={current} disabled={locked} options={choices.map((id) => ({ value: id, label: t(`dvr.looks.${id}.label`) }))} onChange={pick} />
    </Row>
  )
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

  const setMany = async (values: LookValues) => {
    const next = await run<LarpSettingsView>({ type: "set_larp_settings", repo: p.repo, values })
    if (next) setView(next)
    else load()
  }

  const named = (o: LarpOption) => (o.key === "language" && p.launch_profile === "mandy" ? "menu_language" : currentKey(o.key))
  const label = (o: LarpOption) => {
    const key = named(o)
    return isPicture(key) ? t(`larp.picture.${key}.label`) : isExtra(key) ? t(`dvr.larpx.${key}.label`) : isUntested(key) ? t(`larp.untestedOptions.${key}`) : (o.label ?? o.key)
  }
  const hint = (o: LarpOption) => {
    const key = named(o)
    const base = isPicture(key) ? t(`larp.picture.${key}.hint`) : isExtra(key) ? t(`dvr.larpx.${key}.hint`) : (o.about ?? "")
    return o.launch ? `${base} ${t("dvr.larpLaunch")}`.trim() : base
  }
  const valueLabel = (key: string, value: string): string => {
    const word = WORDS[value.toLowerCase()]
    if (word) return t(`larp.values.${word}`)
    const extra = value.toLowerCase()
    const style = /^style (\d+)$/.exec(extra)
    if (style) return t("dvr.larpWords.style", { n: style[1] })
    if (isWord(extra)) return t(`dvr.larpWords.${extra}`)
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
  const untested = (view?.options ?? []).filter((o) => o.section === "untested" && (isUntested(currentKey(o.key)) || view?.from_source))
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
            const title = group.id === "world" || group.id === "more" || group.id === "neural" || group.id === "colour" ? t(`dvr.larpGroups.${group.id}`) : t(`larp.groups.${group.id as "upscaling" | "picture" | "display"}`)
            return (
              <Group key={group.id} title={title}>
                {group.id === "colour" && <LookRow repo={p.repo} options={view.options} locked={locked} onSet={(values) => void setMany(values)} />}
                {rows.map((o) => (
                  <Fragment key={o.key}>
                    <Row label={label(o)} hint={darkNights(o) ? <>{hint(o)}<NightTip locked={locked} onSet={() => void set(o.key, NIGHT_GAMMA)} /></> : hint(o)}>
                      {select(o, label(o))}
                    </Row>
                    {o.key === "neural_rendering" && <NeuralRuntimeRow project={p} />}
                  </Fragment>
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
                  <Row key={o.key} label={label(o)} hint={isUntested(currentKey(o.key)) ? undefined : o.about}>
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
