export interface PortSwitch {
  id: "rt" | "ultrawide" | "weather" | "vsync" | "tearing" | "async" | "roads" | "fastStart"
  key: string
  on: string
  off: string
  fallback: boolean
  beside?: boolean
}

export const PORT_SWITCHES: PortSwitch[] = [
  { id: "rt", key: "LARP_RT", on: "hardware", off: "off", fallback: true },
  { id: "ultrawide", key: "LARP_ULTRAWIDE", on: "1", off: "0", fallback: false },
  { id: "weather", key: "LARP_WEATHER_FIX", on: "1", off: "", fallback: false },
  { id: "vsync", key: "LARP_VSYNC", on: "1", off: "", fallback: false },
  { id: "tearing", key: "LARP_NO_TEARING", on: "", off: "1", fallback: true },
  { id: "async", key: "LARP_ASYNC_COMPUTE", on: "", off: "0", fallback: true },
  { id: "roads", key: "LARP_DSTORAGE_WORKERS", on: "6", off: "", fallback: false, beside: true },
  { id: "roads", key: "LEONIDA_DSTORAGE_WORKERS", on: "6", off: "", fallback: false, beside: true },
  { id: "fastStart", key: "LARP_LAZY_PIPELINES", on: "1", off: "0", fallback: false, beside: true },
]

export const switchesOf = (profile: string | null) => PORT_SWITCHES.filter((s) => s.key.startsWith(profile === "mandy" ? "LEONIDA_" : "LARP_"))

function lines(text: string | null) {
  return (text ?? "").split(/\r?\n/).filter((line) => line.trim() !== "")
}

function valueOf(text: string | null, key: string): string | null {
  for (const line of lines(text)) {
    const at = line.indexOf("=")
    if (at > 0 && line.slice(0, at).trim() === key) return line.slice(at + 1).trim()
  }
  return null
}

export function switchOn(text: string | null, s: PortSwitch): boolean {
  const value = valueOf(text, s.key)
  if (value === null || value === "") return s.fallback
  if (value.toLowerCase() === s.on.toLowerCase()) return true
  if (value.toLowerCase() === s.off.toLowerCase()) return false
  return s.fallback
}

export function withSwitch(text: string | null, s: PortSwitch, on: boolean): string | null {
  const kept = lines(text).filter((line) => {
    const at = line.indexOf("=")
    return !(at > 0 && line.slice(0, at).trim() === s.key)
  })
  const value = on ? s.on : s.off
  if (on !== s.fallback && value !== "") kept.push(`${s.key}=${value}`)
  return kept.length ? kept.join("\n") : null
}

function inEffect(text: string | null): string[] {
  const last = new Map<string, string>()
  for (const line of lines(text)) {
    const at = line.indexOf("=")
    const key = at > 0 ? line.slice(0, at).trim() : line.trim()
    last.set(key, at > 0 ? `${key}=${line.slice(at + 1).trim()}` : key)
  }
  return [...last.values()].sort()
}

export function sameSwitches(a: string | null, b: string | null): boolean {
  const x = inEffect(a)
  const y = inEffect(b)
  return x.length === y.length && x.every((line, i) => line === y[i])
}

export function portSwitchesValue(current: string | null, global: string, s: PortSwitch, on: boolean): string | null {
  const next = withSwitch(current ?? global, s, on) ?? ""
  return sameSwitches(next, global) ? null : next
}

export function offered(s: PortSwitch, found: string[] | null): boolean {
  return found === null || found.includes(s.key)
}
