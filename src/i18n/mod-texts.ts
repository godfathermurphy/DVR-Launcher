import { useEffect, useState } from "react"
import { isolateLtrRuns, isRtl, type Locale, useLocale } from "./index"

export type ModTexts = Readonly<Record<string, string>>

export interface ModLike {
  id: string
  name: string
  summary: string
  repo: string
  keys?: readonly string[]
}

const FILES = import.meta.glob<ModTexts>("./mods/*.json", { import: "default" })
const PREFIX = "./mods/"
const SUFFIX = ".json"
const loaded = new Map<string, ModTexts>()

export function modTextLocales(): string[] {
  return Object.keys(FILES)
    .map((path) => path.slice(PREFIX.length, -SUFFIX.length))
    .sort()
}

export async function loadModTexts(locale: string): Promise<ModTexts | null> {
  const known = loaded.get(locale)
  if (known) return known
  const load = FILES[`${PREFIX}${locale}${SUFFIX}`]
  if (!load) return null
  const texts = await load()
  loaded.set(locale, texts)
  return texts
}

export function useModTexts(): ModTexts | null {
  const locale = useLocale()
  const [state, setState] = useState<{ locale: string; texts: ModTexts | null }>(() => ({ locale, texts: loaded.get(locale) ?? null }))
  useEffect(() => {
    let live = true
    loadModTexts(locale).then(
      (texts) => {
        if (live) setState({ locale, texts })
      },
      () => {
        if (live) setState({ locale, texts: null })
      },
    )
    return () => {
      live = false
    }
  }, [locale])
  return state.locale === locale ? state.texts : (loaded.get(locale) ?? null)
}

export function urlKey(repo: string): string {
  const lower = repo.trim().replace(/[A-Z]+/g, (part) => part.toLowerCase())
  const rest = lower.startsWith("https://") ? lower.slice(8) : lower.startsWith("http://") ? lower.slice(7) : lower
  const bare = (rest.startsWith("www.") ? rest.slice(4) : rest).replace(/\/+$/, "")
  return (bare.endsWith(".git") ? bare.slice(0, -4) : bare).replace(/\/+$/, "")
}

export function modKeys(mod: ModLike): string[] {
  const keys = mod.keys?.length ? [...mod.keys] : [mod.id]
  const url = urlKey(mod.repo)
  if (url && !keys.includes(url)) keys.push(url)
  return keys
}

export function localText(mod: ModLike, texts: ModTexts | null | undefined): string | null {
  if (!texts) return null
  for (const key of modKeys(mod)) {
    const text = Object.hasOwn(texts, key) ? texts[key] : undefined
    if (typeof text === "string" && text.trim()) return text
  }
  return null
}

export function modText(mod: ModLike, texts: ModTexts | null | undefined): string {
  return localText(mod, texts) ?? mod.summary
}

const ENTITIES: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " " }

export function plainMarks(text: string): string {
  return text.replace(/&(amp|lt|gt|quot|apos|nbsp|#39|#x27);/gi, (_, name: string) => ENTITIES[name.toLowerCase()] ?? "'")
}

export function modBlurb(mod: ModLike, texts: ModTexts | null | undefined, locale: Locale): { text: string; dir: "rtl" | "ltr" | "auto" } {
  const local = localText(mod, texts)
  if (!local) return { text: plainMarks(mod.summary), dir: "auto" }
  return isRtl(locale) ? { text: isolateLtrRuns(local), dir: "rtl" } : { text: local, dir: "ltr" }
}

const MARKS = /[̀-ͯؐ-ًؚ-ٰٟـۖ-ۭ‌-‏⁦-⁩]/g

export function fold(text: string): string {
  return text
    .normalize("NFKD")
    .replace(MARKS, "")
    .replace(/[آأإٱ]/g, "ا")
    .replace(/ة/g, "ه")
    .replace(/[ىی]/g, "ي")
    .replace(/ک/g, "ك")
    .replace(/[٠-٩]/g, (digit) => String(digit.charCodeAt(0) - 0x0660))
    .replace(/[۰-۹]/g, (digit) => String(digit.charCodeAt(0) - 0x06f0))
    .toLowerCase()
}

export function searchTerms(query: string): string[] {
  return fold(query).split(/\s+/).filter(Boolean)
}

export function modHaystack(mod: ModLike, texts: ModTexts | null | undefined): string {
  return fold([mod.name, mod.summary, localText(mod, texts) ?? "", mod.repo].join(" "))
}

export function matchesTerms(haystack: string, terms: readonly string[]): boolean {
  return terms.every((term) => haystack.includes(term))
}
