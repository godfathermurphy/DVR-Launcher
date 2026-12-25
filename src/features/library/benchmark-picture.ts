import type { Measured, Metric } from "./benchmark"
import { METRICS, metricOf } from "./benchmark"

export interface PictureWords {
  rtl: boolean
  title: string
  route: string
  port: string
  font: string
  metrics: Record<Metric, string>
  name(run: Measured): string
  settings(run: Measured): string[]
  number(value: number): string
}

const W = 1440
const H = 810
const PAD = 64
const INK = "#f4f3f6"
const SOFT = "rgb(244 243 246 / 0.7)"
const FAINT = "rgb(244 243 246 / 0.5)"
const COLORS = ["#338ced", "#e76624", "#00a888"]

function load(src: string) {
  const img = new Image()
  img.src = src
  return img.decode().then(() => img, () => null)
}

export async function drawBenchmark(runs: Measured[], words: PictureWords): Promise<HTMLCanvasElement> {
  const [logo] = await Promise.all([load("/logo-mark.png"), document.fonts.load(`700 32px ${words.font}`, words.title), document.fonts.load(`400 20px ${words.font}`, words.title)])
  const canvas = document.createElement("canvas")
  canvas.width = W * 2
  canvas.height = H * 2
  const c = canvas.getContext("2d")
  if (!c) throw new TypeError()
  c.scale(2, 2)
  c.direction = words.rtl ? "rtl" : "ltr"
  c.fillStyle = "#0c0812"
  c.fillRect(0, 0, W, H)

  const from = (x: number, width = 0) => (words.rtl ? W - x - width : x)
  const text = (value: string, x: number, y: number, size: number, color: string, weight = 400, align: CanvasTextAlign = "start") => {
    c.font = `${weight} ${size}px ${words.font}`
    c.fillStyle = color
    c.textAlign = align
    c.fillText(value, from(x), y)
  }
  const fit = (items: string[], size: number, width: number) => {
    c.font = `400 ${size}px ${words.font}`
    const lines: string[] = []
    for (const item of items) {
      const last = lines.at(-1)
      const next = last ? `${last}  ·  ${item}` : item
      if (last && c.measureText(next).width <= width) lines[lines.length - 1] = next
      else lines.push(item)
    }
    return lines
  }

  if (logo) c.drawImage(logo, from(PAD, 56), 48, 56, 56)
  text(words.title, PAD + 76, 74, 28, INK, 700)
  text(`${words.port}  ·  ${words.route}`, PAD + 76, 102, 18, SOFT)

  const column = (W - PAD * 2 - 32 * (runs.length - 1)) / runs.length
  runs.forEach((run, i) => {
    const x = PAD + i * (column + 32)
    c.fillStyle = COLORS[i]
    c.beginPath()
    c.roundRect(from(x, 14), 152, 14, 14, 3)
    c.fill()
    text(words.name(run), x + 26, 165, 20, INK, 700)
    fit(words.settings(run), 16, column).slice(0, 4).forEach((line, at) => text(line, x, 196 + at * 24, 16, SOFT))
    if (run.card) text(run.card, x, 300, 15, FAINT)
  })
  c.fillStyle = "rgb(255 255 255 / 0.1)"
  c.fillRect(PAD, 330, W - PAD * 2, 1)

  const peak = Math.max(1, ...runs.flatMap((run) => METRICS.map((m) => metricOf(run.numbers, m))))
  const barH = runs.length === 2 ? 30 : 24
  const block = 34 + runs.length * (barH + 6)
  const full = W - PAD * 2 - 200
  METRICS.forEach((metric, m) => {
    const top = 366 + m * (block + 14)
    text(words.metrics[metric], PAD, top, 18, SOFT, 700)
    runs.forEach((run, i) => {
      const value = metricOf(run.numbers, metric)
      const width = Math.max(4, (full * value) / peak)
      const y = top + 14 + i * (barH + 6)
      c.fillStyle = COLORS[i]
      c.beginPath()
      c.roundRect(from(PAD, width), y, width, barH, words.rtl ? [4, 0, 0, 4] : [0, 4, 4, 0])
      c.fill()
      text(words.number(value), PAD + width + 12, y + barH / 2 + 7, 20, INK, 700)
    })
  })
  c.direction = "ltr"
  text(`DVR Launcher  ·  VIrage ${runs[0].virage}  ·  github.com/VIrage-bench/VIrage`, PAD, H - 32, 15, FAINT, 400, words.rtl ? "right" : "left")
  return canvas
}

export function pngOf(canvas: HTMLCanvasElement): Promise<Blob> {
  return new Promise((done, fail) => canvas.toBlob((blob) => (blob ? done(blob) : fail(new TypeError())), "image/png"))
}
