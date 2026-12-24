const PAIRS: [string, string][] = [["true", "false"], ["on", "off"], ["yes", "no"], ["1", "0"]]

export function flipped(value: string) {
  const low = value.toLowerCase()
  const pair = PAIRS.find((p) => p.includes(low))
  if (!pair) return value
  const next = pair[0] === low ? pair[1] : pair[0]
  if (value === low) return next
  return value === value.toUpperCase() ? next.toUpperCase() : next[0].toUpperCase() + next.slice(1)
}

export const isOn = (value: string) => PAIRS.some((p) => p[0] === value.toLowerCase())

export function words(key: string) {
  return key.replace(/([a-z\d])([A-Z])/g, "$1 $2").replace(/[_.-]+/g, " ").trim()
}
