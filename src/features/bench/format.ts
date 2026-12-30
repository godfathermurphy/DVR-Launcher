import { formatNumber, getLocale, intlLocale, t } from "@/i18n"
import type { SessionRecord } from "@/lib/types"

export const num1 = (value: number) => formatNumber(value, { maximumFractionDigits: 1 })

export const fps = (value: number) => t("bench.unit.fps", { value: num1(value) })
export const gb = (value: number) => t("bench.unit.gb", { value: num1(value) })
export const percent = (share: number) => {
  const value = formatNumber(Math.round(share * 100))
  return getLocale() === "ar" ? `${value}%` : t("bench.unit.percent", { value })
}

export function duration(seconds: number): string {
  if (seconds < 60) return t("bench.unit.seconds", { value: formatNumber(Math.round(seconds)) })
  const minutes = Math.round(seconds / 60)
  if (minutes < 60) return t("bench.unit.minutes", { value: formatNumber(minutes) })
  return t("bench.unit.hoursMinutes", { hours: formatNumber(Math.floor(minutes / 60)), minutes: formatNumber(minutes % 60) })
}

export function buildShort(build: string): string | null {
  const [kind, hash] = build.split(":")
  if (!hash) return null
  return kind === "zip" ? `ZIP ${hash.slice(0, 7)}` : hash.slice(0, 7)
}

export function sessionWhen(at: number): string {
  return new Intl.DateTimeFormat(intlLocale(), { dateStyle: "medium", timeStyle: "short" }).format(new Date(at * 1000))
}

export function cacheHitRate(s: SessionRecord): number | null {
  if (!s.tel) return null
  const { pmade, ploaded } = s.tel
  if (pmade == null || ploaded == null || pmade + ploaded === 0) return null
  return ploaded / (pmade + ploaded)
}

export const BANDS = ["b60", "b30", "b20", "b10", "b5", "b0"] as const
