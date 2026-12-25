import type { LarpOption } from "@/lib/types"

export const LOOKS = {
  clean: { color_saturation: "1.1", color_clarity: "0.4", color_sharpness: "0.3" },
  golden: { color_cine: "0.25", color_warmth: "+0.8", color_contrast: "1.1", color_light_tint: "gold", color_split: "0.3", color_grain: "0.3" },
  eighties: { color_saturation: "0.9", color_contrast: "0.8", color_warmth: "+0.6", color_shadow_tint: "rose", color_light_tint: "gold", color_split: "0.4", color_grain: "0.3" },
  neon: { color_cine: "0.5", color_saturation: "1.3", color_contrast: "1.1", color_shadow_tint: "blue", color_light_tint: "rose", color_split: "0.3", color_neutral_greys: "0.5", color_clarity: "0.3" },
  cold: { color_saturation: "0.7", color_contrast: "1.2", color_warmth: "-0.8", color_shadow_tint: "blue", color_light_tint: "teal", color_split: "0.4", color_vignette: "0.2" },
  vintage: { color_two_strip: "0.8", color_cine: "0.25", color_saturation: "1.3", color_contrast: "1.1", color_tint: "gold", color_tint_strength: "0.1" },
  mono: { color_saturation: "0", color_contrast: "1.2", color_clarity: "0.3", color_grain: "0.4" },
} satisfies Record<string, Record<string, string>>

export type LookId = keyof typeof LOOKS
export type LookChoice = LookId | "none" | "custom"
export type LookValues = [string, string][]

const colours = (options: LarpOption[]) => options.filter((o) => o.key.startsWith("color_"))
const now = (o: LarpOption) => o.value.trim().toLowerCase()

export function looksFor(options: LarpOption[]): LookId[] {
  const offered = new Map(colours(options).map((o) => [o.key, o.choices]))
  return (Object.keys(LOOKS) as LookId[]).filter((id) => Object.entries(LOOKS[id]).every(([key, value]) => offered.get(key)?.includes(value)))
}

export function lookValues(id: LookId | "none", options: LarpOption[]): LookValues {
  const wanted: Record<string, string> = id === "none" ? {} : LOOKS[id]
  return colours(options).map((o) => [o.key, wanted[o.key] ?? "default"])
}

export const colourValues = (options: LarpOption[]): LookValues => colours(options).map((o) => [o.key, o.value])

export function lookNow(options: LarpOption[]): LookChoice {
  const own = colours(options)
  if (own.every((o) => now(o) === "default")) return "none"
  const same = (id: LookId) => lookValues(id, options).every(([key, value]) => own.some((o) => o.key === key && now(o) === value))
  return looksFor(options).find(same) ?? "custom"
}
