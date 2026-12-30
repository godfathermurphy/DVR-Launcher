import { makeQr, type QrCode } from "@/lib/qr"

export interface CardWords {
  rtl: boolean
  code: string
  port: string
  goal: string | null
  gpu: string
  memory: string
  fps: { value: string; label: string } | null
  rows: { name: string; value: string }[]
  more: string | null
  hint: string
}

interface Ink {
  accent: string
  onAccent: string
  lit: string
  ground: string
  body: string
  display: string
  mono: string
}

export const CARD = { width: 1200, height: 675 }
const SCALE = 4 / 3
const CUT = 44
const PLATE = 330
const PLATE_CUT = 22
const WHITE = "#f6f4fa"
const SOFT = "rgb(246 244 250 / 0.72)"
const FAINT = "rgb(246 244 250 / 0.5)"
const LINE = "rgb(246 244 250 / 0.14)"
const LEAST_UNIT = 6

export function cardQr(code: string): { qr: QrCode; unit: number } | null {
  const text = code.startsWith("DVR2.") ? code.toUpperCase() : code
  const qr = makeQr(text, text.length <= 90 ? "Q" : text.length <= 250 ? "M" : "L")
  const unit = qr ? Math.floor((PLATE * SCALE) / (qr.size + 8)) : 0
  return qr && unit >= LEAST_UNIT ? { qr, unit } : null
}

function inkNow(): Ink {
  const root = getComputedStyle(document.documentElement)
  const read = (name: string, spare: string) => root.getPropertyValue(name).trim() || spare
  const probe = document.createElement("span")
  probe.className = "font-display"
  document.body.appendChild(probe)
  const display = getComputedStyle(probe).fontFamily
  probe.remove()
  return {
    accent: read("--dvr-accent", "#9d06fb"),
    onAccent: read("--dvr-on-accent", "#ffffff"),
    lit: read("--dvr-accent-text", "#c98bfd"),
    ground: read("--dvr-ground", "#0b0710"),
    body: getComputedStyle(document.body).fontFamily,
    display,
    mono: read("--font-mono", "monospace"),
  }
}

const load = (src: string) => {
  const img = new Image()
  img.src = src
  return img.decode().then(() => img, () => null)
}

const ARABIC = /[\u0590-\u08ff\ufb1d-\ufefc]/

export function codeLines(code: string, most = 18, lines = 3): string[] {
  const count = Math.ceil(code.length / most)
  if (count <= lines) {
    const each = Math.ceil(code.length / count)
    return Array.from({ length: count }, (_, i) => code.slice(i * each, (i + 1) * each))
  }
  return [code.slice(0, most), code.slice(most, most * 2 - 1) + "\u2026"]
}

export async function drawCard(canvas: HTMLCanvasElement, words: CardWords): Promise<boolean> {
  const ink = inkNow()
  const code = cardQr(words.code)
  const said = [words.port, words.goal, words.hint, words.more, words.memory, ...words.rows.flatMap((r) => [r.name, r.value])].join(" ")
  const [logo] = await Promise.all([load("/logo-mark.png"), ...[`800 60px ${ink.display}`, `600 20px ${ink.body}`, `400 20px ${ink.body}`].map((font) => document.fonts.load(font, said).catch(() => []))])
  const { width: W, height: H } = CARD
  canvas.width = Math.round(W * SCALE)
  canvas.height = Math.round(H * SCALE)
  const c = canvas.getContext("2d")
  if (!c || !code) return false
  const { rtl } = words
  c.setTransform(SCALE, 0, 0, SCALE, 0, 0)
  c.clearRect(0, 0, W, H)
  const flip = (x: number, wide = 0) => (rtl ? W - x - wide : x)
  const shape = (points: [number, number][]) => {
    c.beginPath()
    points.forEach(([x, y], i) => (i ? c.lineTo(flip(x), y) : c.moveTo(flip(x), y)))
    c.closePath()
  }
  const fits = (value: string, weight: number, size: number, family: string, wide: number) => {
    let now = size
    for (;;) {
      c.font = `${weight} ${now}px ${family}`
      if (c.measureText(value).width <= wide || now <= size * 0.5) return now
      now -= 1
    }
  }
  const write = (value: string, x: number, y: number, size: number, color: string, { weight = 400, family = ink.body, wide = 700, end = false } = {}) => {
    c.direction = ARABIC.test(value) ? "rtl" : "ltr"
    c.fillStyle = color
    c.font = `${weight} ${fits(value, weight, size, family, wide)}px ${family}`
    c.textAlign = end !== rtl ? "right" : "left"
    c.fillText(value, flip(x), y, wide)
    return c.measureText(value).width
  }

  c.save()
  shape([[CUT, 0], [W, 0], [W, H - CUT], [W - CUT, H], [0, H], [0, CUT]])
  c.clip()
  c.fillStyle = ink.ground
  c.fillRect(0, 0, W, H)
  shape([[838, 0], [W, 0], [W, H], [782, H]])
  c.fillStyle = ink.accent
  c.fill()
  shape([[CUT, 0], [W, 0], [W, H - CUT], [W - CUT, H], [0, H], [0, CUT]])
  c.strokeStyle = ink.accent
  c.lineWidth = 6
  c.stroke()
  c.restore()

  const left = 60
  const full = 700
  if (logo) c.drawImage(logo, flip(left, 38), 44, 38, 38)
  write("DVR Launcher", left + 52, 71, 20, SOFT, { weight: 600 })
  let y = 178
  write(words.port, left - 4, y, 100, WHITE, { weight: 800, family: ink.display, wide: full })
  if (words.goal) {
    y += 48
    write(words.goal, left, y, 31, ink.lit, { weight: 600, wide: full })
  }
  y += 78
  let x = left
  if (words.fps) {
    const wide = write(words.fps.value, x - 2, y, 72, WHITE, { weight: 800, family: ink.display, wide: 180 })
    write("fps", x + wide + 8, y, 27, SOFT, { weight: 600 })
    write(words.fps.label, x, y + 30, 18, FAINT, { wide: 290 })
    x += 316
  }
  if (words.gpu) {
    write(words.gpu, x, y - 14, 31, WHITE, { weight: 600, wide: left + full - x })
    write(words.memory, x, y + 18, 20, SOFT, { wide: left + full - x })
  }

  const lines = Math.max(1, Math.ceil(words.rows.length / 2))
  const each = 338
  const bottom = H - (words.more ? 62 : 40)
  const tall = Math.min(60, (bottom - y - 54) / lines)
  words.rows.forEach((row, i) => {
    const at = left + (i % 2) * (full - each)
    const line = bottom - (lines - Math.floor(i / 2)) * tall
    c.fillStyle = LINE
    c.fillRect(flip(at, each), line, each, 1)
    const base = line + tall / 2 + 8
    const wide = write(row.value, at + each, base, 23, WHITE, { weight: 600, wide: 186, end: true })
    write(row.name, at, base, 19, SOFT, { wide: each - Math.min(wide, 186) - 14 })
  })
  if (words.more) write(words.more, left, H - 28, 18, FAINT)

  const plateX = 838
  const plateY = 92
  c.fillStyle = "#ffffff"
  shape([[plateX + PLATE_CUT, plateY], [plateX + PLATE, plateY], [plateX + PLATE, plateY + PLATE - PLATE_CUT], [plateX + PLATE - PLATE_CUT, plateY + PLATE], [plateX, plateY + PLATE], [plateX, plateY + PLATE_CUT]])
  c.fill()
  const { qr, unit } = code
  const side = qr.size * unit
  c.setTransform(1, 0, 0, 1, 0, 0)
  const from = [flip(plateX, PLATE), plateY].map((v) => Math.round(v * SCALE + (PLATE * SCALE - side) / 2))
  c.fillStyle = "#0a090c"
  for (let my = 0; my < qr.size; my++) {
    for (let mx = 0; mx < qr.size; mx++) if (qr.dark[my * qr.size + mx]) c.fillRect(from[0] + mx * unit, from[1] + my * unit, unit, unit)
  }
  c.setTransform(SCALE, 0, 0, SCALE, 0, 0)
  c.textAlign = "center"
  c.direction = "ltr"
  c.fillStyle = ink.onAccent
  const middle = flip(plateX + PLATE / 2)
  const parts = codeLines(words.code)
  parts.forEach((line, i) => {
    c.font = `600 25px ${ink.mono}`
    c.fillText(line, middle, plateY + PLATE + 54 + i * 34, PLATE)
  })
  c.globalAlpha = 0.82
  c.direction = rtl ? "rtl" : "ltr"
  c.font = `400 ${fits(words.hint, 400, 17, ink.body, PLATE)}px ${ink.body}`
  c.fillText(words.hint, middle, plateY + PLATE + 54 + parts.length * 34 + 14, PLATE)
  c.globalAlpha = 1
  return true
}

export function pngOf(canvas: HTMLCanvasElement): Promise<Blob> {
  return new Promise((done, fail) => canvas.toBlob((blob) => (blob ? done(blob) : fail(new TypeError())), "image/png"))
}
