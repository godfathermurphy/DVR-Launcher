export interface PortSwitch {
  id: "rt" | "ultrawide" | "weather" | "vsync" | "tearing" | "async"
  key: string
  on: string
  off: string
  fallback: boolean
}

export const PORT_SWITCHES: PortSwitch[] = [
  { id: "rt", key: "LARP_RT", on: "hardware", off: "off", fallback: true },
  { id: "ultrawide", key: "LARP_ULTRAWIDE", on: "1", off: "0", fallback: false },
  { id: "weather", key: "LARP_WEATHER_FIX", on: "1", off: "", fallback: false },
  { id: "vsync", key: "LARP_VSYNC", on: "1", off: "", fallback: false },
  { id: "tearing", key: "LARP_NO_TEARING", on: "", off: "1", fallback: true },
  { id: "async", key: "LARP_ASYNC_COMPUTE", on: "", off: "0", fallback: true },
]

export const SKIP_INTRO = "-skipToIIS"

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

export function skipsIntro(args: string | null) {
  return (args ?? "").split(/\s+/).includes(SKIP_INTRO)
}

export function withSkipIntro(args: string | null, on: boolean): string | null {
  const parts = (args ?? "").split(/\s+/).filter((a) => a && a !== SKIP_INTRO)
  if (on) parts.push(SKIP_INTRO)
  return parts.length ? parts.join(" ") : null
}
