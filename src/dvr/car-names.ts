export const MAX_NAME = 40
const MAX_LINK = 240

const DRAWN: [number, number][] = [
  [0x20, 0x7e],
  [0xa0, 0x17f],
  [0x400, 0x4ff],
  [0x600, 0x6ff],
  [0x750, 0x77f],
  [0x1100, 0x11ff],
  [0x200c, 0x200d],
  [0x2013, 0x2014],
  [0x2018, 0x201f],
  [0x2026, 0x2026],
  [0x3000, 0x30ff],
  [0x3130, 0x318f],
  [0x3400, 0x4dbf],
  [0x4e00, 0x9fff],
  [0xac00, 0xd7af],
  [0xfb50, 0xfdff],
  [0xfe70, 0xfeff],
  [0xff00, 0xffef],
]

export function drawsInMenu(text: string): boolean {
  for (const ch of text) {
    const n = ch.codePointAt(0) ?? 0
    if (!DRAWN.some(([from, to]) => n >= from && n <= to)) return false
  }
  return true
}

const words = (text: string) => text.split(/\s+/).filter(Boolean).join(" ")

export function cleanName(text: string): string {
  return words(text.replace(/\p{Cc}/gu, " "))
}

export function nameFits(text: string): boolean {
  const name = cleanName(text)
  return name !== "" && [...name].length <= MAX_NAME
}

export function latinFits(text: string): boolean {
  const latin = words(text)
  return latin.length <= MAX_NAME && /^[A-Za-z0-9 ._-]*$/.test(latin)
}

export function webLink(text: string): string | null {
  const link = text.trim()
  if (!link || link.length > MAX_LINK || /\s/.test(link)) return null
  try {
    const url = new URL(link)
    const fine = (url.protocol === "http:" || url.protocol === "https:") && url.hostname !== "" && !url.username && !url.password
    return fine && url.href.length <= MAX_LINK ? url.href : null
  } catch {
    return null
  }
}

export function linkHost(text: string): string {
  const link = webLink(text)
  return link ? new URL(link).hostname.replace(/^www\./, "") : ""
}
