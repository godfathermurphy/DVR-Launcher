import { ALPHANUMERIC, FORMAT_SPOTS, LEVELS, alignmentAt, dataPath, fixedParts, formatBits, formatSpotsFar, layoutOf, lengthBits, masked, over, power, times, type QrLevel } from "./qr"

export interface Pixels {
  width: number
  height: number
  data: Uint8Array | Uint8ClampedArray
}

interface Grey {
  w: number
  h: number
  px: Uint8Array
}

interface Shades extends Grey {
  middle: Uint8Array
  dark: Uint8Array
}

interface Spot {
  x: number
  y: number
  unit: number
  hits: number
}

type Point = [number, number]

const MOST_PIXELS = 40_000_000
const TRIPLES = 24

function greyOf(image: Pixels): Grey {
  const { width: w, height: h, data } = image
  const px = new Uint8Array(w * h)
  if (data.length === w * h) return { w, h, px: Uint8Array.from(data) }
  for (let i = 0, j = 0; i < px.length; i++, j += 4) {
    const a = data[j + 3]
    const v = (data[j] * 77 + data[j + 1] * 150 + data[j + 2] * 29) >> 8
    px[i] = a === 255 ? v : Math.round((v * a) / 255 + 255 - a)
  }
  return { w, h, px }
}

function smaller(g: Grey, by: number): Grey {
  const w = Math.floor(g.w / by)
  const h = Math.floor(g.h / by)
  const px = new Uint8Array(w * h)
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      let sum = 0
      for (let dy = 0; dy < by; dy++) for (let dx = 0; dx < by; dx++) sum += g.px[(y * by + dy) * g.w + x * by + dx]
      px[y * w + x] = Math.round(sum / (by * by))
    }
  }
  return { w, h, px }
}

function shadeAt(g: Grey, x: number, y: number): number {
  const fx = Math.min(Math.max(x - 0.5, 0), g.w - 1.001)
  const fy = Math.min(Math.max(y - 0.5, 0), g.h - 1.001)
  const x0 = Math.floor(fx)
  const y0 = Math.floor(fy)
  const ax = fx - x0
  const ay = fy - y0
  const at = y0 * g.w + x0
  return (g.px[at] * (1 - ax) + g.px[at + 1] * ax) * (1 - ay) + (g.px[at + g.w] * (1 - ax) + g.px[at + g.w + 1] * ax) * ay
}

function larger(g: Grey, by: number): Grey {
  const w = g.w * by
  const h = g.h * by
  const px = new Uint8Array(w * h)
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) px[y * w + x] = Math.round(shadeAt(g, (x + 0.5) / by, (y + 0.5) / by))
  return { w, h, px }
}

function shadesOf(g: Grey, reach: number): Shades {
  const { w, h, px } = g
  const sums = new Float64Array((w + 1) * (h + 1))
  for (let y = 0; y < h; y++) {
    let row = 0
    for (let x = 0; x < w; x++) {
      row += px[y * w + x]
      sums[(y + 1) * (w + 1) + x + 1] = sums[y * (w + 1) + x + 1] + row
    }
  }
  const middle = new Uint8Array(w * h)
  const dark = new Uint8Array(w * h)
  for (let y = 0; y < h; y++) {
    const top = Math.max(0, y - reach)
    const end = Math.min(h, y + reach + 1)
    for (let x = 0; x < w; x++) {
      const left = Math.max(0, x - reach)
      const right = Math.min(w, x + reach + 1)
      const mean = (sums[end * (w + 1) + right] - sums[top * (w + 1) + right] - sums[end * (w + 1) + left] + sums[top * (w + 1) + left]) / ((end - top) * (right - left))
      const at = y * w + x
      middle[at] = mean
      dark[at] = px[at] < mean * 0.94 - 2 ? 1 : 0
    }
  }
  return { ...g, middle, dark }
}

function finderLike(runs: number[]): boolean {
  const unit = (runs[0] + runs[1] + runs[2] + runs[3] + runs[4]) / 7
  if (unit < 1) return false
  const slack = unit * 0.5 + 0.35
  return Math.abs(runs[0] - unit) <= slack && Math.abs(runs[1] - unit) <= slack && Math.abs(runs[2] - 3 * unit) <= slack * 2 && Math.abs(runs[3] - unit) <= slack && Math.abs(runs[4] - unit) <= slack
}

function across(s: Shades, x: number, y: number, dx: number, dy: number, most: number): { shift: number; total: number } | null {
  const isDark = (i: number) => {
    const px = x + dx * i
    const py = y + dy * i
    return px >= 0 && py >= 0 && px < s.w && py < s.h ? s.dark[py * s.w + px] : -1
  }
  if (isDark(0) !== 1) return null
  const runs = [0, 0, 1, 0, 0]
  let back = -1
  for (const [slot, want] of [[2, 1], [1, 0], [0, 1]]) while (isDark(back) === want && runs[slot] <= most) (runs[slot]++, back--)
  let front = 1
  let ahead = 0
  while (isDark(front) === 1 && runs[2] <= most * 2) (runs[2]++, front++, ahead++)
  const centre = (ahead - (runs[2] - 1 - ahead)) / 2
  for (const [slot, want] of [[3, 0], [4, 1]]) while (isDark(front) === want && runs[slot] <= most) (runs[slot]++, front++)
  return finderLike(runs) ? { shift: centre, total: runs.reduce((a, b) => a + b, 0) } : null
}

function finders(s: Shades): Spot[] {
  const spots: Spot[] = []
  const { w, h, dark } = s
  const ends = new Int32Array(w + 1)
  for (let y = 0; y < h; y++) {
    let count = 0
    const row = y * w
    let last = 0
    for (let x = 0; x <= w; x++) {
      const v = x < w ? dark[row + x] : 2
      if (v !== last) {
        ends[count++] = x
        last = v
      }
    }
    for (let i = 0; i + 5 < count; i += 2) {
      const runs = [ends[i + 1] - ends[i], ends[i + 2] - ends[i + 1], ends[i + 3] - ends[i + 2], ends[i + 4] - ends[i + 3], ends[i + 5] - ends[i + 4]]
      if (!finderLike(runs)) continue
      const wide = ends[i + 5] - ends[i]
      let x = Math.floor((ends[i + 2] + ends[i + 3]) / 2)
      const down = across(s, x, y, 0, 1, wide)
      if (!down || Math.abs(down.total - wide) > Math.max(wide, down.total) * 0.45) continue
      const cy = y + down.shift
      const level = across(s, x, Math.round(cy), 1, 0, wide)
      if (!level) continue
      x += level.shift
      const unit = (level.total + down.total) / 14
      const near = spots.find((p) => Math.abs(p.x - x - 0.5) < unit * 2 && Math.abs(p.y - cy - 0.5) < unit * 2 && p.unit < unit * 1.7 && unit < p.unit * 1.7)
      if (near) {
        const n = near.hits
        near.x = (near.x * n + x + 0.5) / (n + 1)
        near.y = (near.y * n + cy + 0.5) / (n + 1)
        near.unit = (near.unit * n + unit) / (n + 1)
        near.hits++
      } else if (spots.length < 400) spots.push({ x: x + 0.5, y: cy + 0.5, unit, hits: 1 })
    }
  }
  return spots.sort((a, b) => b.hits / b.unit - a.hits / a.unit).slice(0, 18)
}

const far = (a: Spot, b: Spot) => Math.hypot(a.x - b.x, a.y - b.y)

function triples(spots: Spot[]): [Spot, Spot, Spot][] {
  const found: { corner: Spot; one: Spot; two: Spot; off: number }[] = []
  for (let i = 0; i < spots.length; i++) {
    for (let j = i + 1; j < spots.length; j++) {
      for (let k = j + 1; k < spots.length; k++) {
        const set = [spots[i], spots[j], spots[k]]
        const units = set.map((p) => p.unit)
        if (Math.max(...units) > Math.min(...units) * 1.6) continue
        const sides: [Spot, Spot, Spot, number][] = [
          [set[0], set[1], set[2], far(set[1], set[2])],
          [set[1], set[0], set[2], far(set[0], set[2])],
          [set[2], set[0], set[1], far(set[0], set[1])],
        ]
        const [corner, one, two, long] = sides.sort((a, b) => b[3] - a[3])[0]
        const a = far(corner, one)
        const b = far(corner, two)
        const unit = (units[0] + units[1] + units[2]) / 3
        if (Math.min(a, b) < unit * 11 || Math.max(a, b) > unit * 200) continue
        const off = Math.abs(a - b) / Math.max(a, b) + Math.abs(long - Math.hypot(a, b)) / long
        if (off < 0.35) found.push({ corner, one, two, off: off + (Math.max(...units) / Math.min(...units) - 1) * 0.3 })
      }
    }
  }
  return found
    .sort((a, b) => a.off - b.off)
    .slice(0, TRIPLES)
    .map(({ corner, one, two }) => ((one.x - corner.x) * (two.y - corner.y) - (one.y - corner.y) * (two.x - corner.x) > 0 ? [corner, one, two] : [corner, two, one]))
}

function warp(from: Point[], to: Point[]): ((x: number, y: number) => Point) | null {
  const m: number[][] = []
  from.forEach(([x, y], i) => {
    const [u, v] = to[i]
    m.push([x, y, 1, 0, 0, 0, -u * x, -u * y, u], [0, 0, 0, x, y, 1, -v * x, -v * y, v])
  })
  for (let c = 0; c < 8; c++) {
    let best = c
    for (let r = c + 1; r < 8; r++) if (Math.abs(m[r][c]) > Math.abs(m[best][c])) best = r
    if (Math.abs(m[best][c]) < 1e-9) return null
    ;[m[c], m[best]] = [m[best], m[c]]
    for (let r = 0; r < 8; r++) {
      if (r === c) continue
      const f = m[r][c] / m[c][c]
      for (let k = c; k < 9; k++) m[r][k] -= f * m[c][k]
    }
  }
  const [a, b, c, d, e, f, g, h] = m.map((row, i) => row[8] / row[i])
  return (x, y) => {
    const z = g * x + h * y + 1
    return [(a * x + b * y + c) / z, (d * x + e * y + f) / z]
  }
}

function alignment(s: Shades, at: Point, ux: Point, uy: Point): Point | null {
  let best: Point | null = null
  let top = 24
  for (let j = -8; j <= 8; j++) {
    for (let i = -8; i <= 8; i++) {
      const x = at[0] + (ux[0] * i + uy[0] * j) / 2
      const y = at[1] + (ux[1] * i + uy[1] * j) / 2
      if (x < 0 || y < 0 || x >= s.w || y >= s.h) continue
      let light = 0
      let dim = 0
      for (let b = -2; b <= 2; b++) {
        for (let a = -2; a <= 2; a++) {
          const v = shadeAt(s, x + ux[0] * a + uy[0] * b, y + ux[1] * a + uy[1] * b)
          if (Math.max(Math.abs(a), Math.abs(b)) === 1) light += v / 8
          else dim += v / 17
        }
      }
      const score = light - dim - Math.hypot(i, j) * 3
      if (score > top) {
        top = score
        best = [x, y]
      }
    }
  }
  return best
}

function sample(s: Shades, size: number, place: (x: number, y: number) => Point): Uint8Array | null {
  const out = new Uint8Array(size * size)
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const [cx, cy] = place(x + 0.5, y + 0.5)
      if (!(cx >= -1 && cy >= -1 && cx <= s.w + 1 && cy <= s.h + 1)) return null
      let v = shadeAt(s, cx, cy) * 2
      for (const [dx, dy] of [[-0.2, 0], [0.2, 0], [0, -0.2], [0, 0.2]]) {
        const [px, py] = place(x + 0.5 + dx, y + 0.5 + dy)
        v += shadeAt(s, px, py)
      }
      const at = Math.min(s.h - 1, Math.max(0, Math.floor(cy))) * s.w + Math.min(s.w - 1, Math.max(0, Math.floor(cx)))
      out[y * size + x] = v / 6 < s.middle[at] ? 1 : 0
    }
  }
  return out
}

function repair(words: Uint8Array, check: number): Uint8Array | null {
  const n = words.length
  const signs = new Uint8Array(check)
  let clean = true
  for (let i = 0; i < check; i++) {
    let v = 0
    for (const word of words) v = times(v, power(i)) ^ word
    signs[i] = v
    if (v) clean = false
  }
  if (clean) return words
  let locator = [1]
  let before = [1]
  let errors = 0
  let gap = 1
  let lastOff = 1
  for (let i = 0; i < check; i++) {
    let off = signs[i]
    for (let j = 1; j <= errors; j++) off ^= times(locator[j] ?? 0, signs[i - j])
    if (off === 0) {
      gap++
      continue
    }
    const factor = over(off, lastOff)
    const next = locator.slice()
    while (next.length < before.length + gap) next.push(0)
    before.forEach((v, j) => (next[j + gap] ^= times(v, factor)))
    if (errors * 2 <= i) {
      before = locator
      errors = i + 1 - errors
      lastOff = off
      gap = 1
    } else gap++
    locator = next
  }
  while (locator.length > 1 && locator[locator.length - 1] === 0) locator.pop()
  if (locator.length - 1 !== errors || errors * 2 > check) return null
  const worth = new Uint8Array(errors)
  for (let i = 0; i < errors; i++) for (let j = 0; j <= i; j++) worth[i] ^= times(signs[i - j], locator[j] ?? 0)
  const fixed = words.slice()
  let found = 0
  for (let at = 0; at < n; at++) {
    const inverse = power(-(n - 1 - at))
    const value = (poly: ArrayLike<number>) => {
      let v = 0
      for (let i = poly.length - 1; i >= 0; i--) v = times(v, inverse) ^ poly[i]
      return v
    }
    if (value(locator) !== 0) continue
    let slope = 0
    for (let i = 1; i < locator.length; i += 2) slope ^= times(locator[i], power(-(n - 1 - at) * (i - 1)))
    if (slope === 0) return null
    fixed[at] ^= times(over(value(worth), slope), power(n - 1 - at))
    found++
  }
  if (found !== errors) return null
  for (let i = 0; i < check; i++) {
    let v = 0
    for (const word of fixed) v = times(v, power(i)) ^ word
    if (v) return null
  }
  return fixed
}

function textIn(words: Uint8Array, version: number): string | null {
  let at = 0
  const all = words.length * 8
  const take = (width: number) => {
    let v = 0
    for (let i = 0; i < width; i++, at++) v = (v << 1) | (at < all ? (words[at >> 3] >> (7 - (at & 7))) & 1 : 0)
    return v
  }
  let out = ""
  const bytes: number[] = []
  const flush = () => {
    if (bytes.length) out += new TextDecoder().decode(Uint8Array.from(bytes.splice(0)))
  }
  while (at + 4 <= all) {
    const mode = take(4)
    if (mode === 0) break
    if (mode === 7) {
      const first = take(8)
      if (first & 0x80) take(first & 0x40 ? 16 : 8)
      continue
    }
    if (mode === 4) {
      const n = take(lengthBits(false, version))
      if (at + n * 8 > all) return null
      for (let i = 0; i < n; i++) bytes.push(take(8))
      continue
    }
    flush()
    if (mode === 2) {
      const n = take(lengthBits(true, version))
      if (at + Math.floor(n / 2) * 11 + (n % 2) * 6 > all) return null
      for (let i = 0; i + 1 < n; i += 2) {
        const pair = take(11)
        if (pair >= 45 * 45) return null
        out += ALPHANUMERIC[Math.floor(pair / 45)] + ALPHANUMERIC[pair % 45]
      }
      if (n % 2) {
        const one = take(6)
        if (one >= 45) return null
        out += ALPHANUMERIC[one]
      }
    } else if (mode === 1) {
      const n = take(version < 10 ? 10 : version < 27 ? 12 : 14)
      if (at + Math.floor(n / 3) * 10 > all) return null
      for (let left = n; left > 0; left -= 3) {
        const width = Math.min(3, left)
        out += String(take(width * 3 + 1)).padStart(width, "0")
      }
    } else return null
  }
  flush()
  return out
}

const FORMATS = LEVELS.flatMap((level) => Array.from({ length: 8 }, (_, mask) => ({ level, mask, bits: formatBits(level, mask) })))
const ones = (v: number) => v.toString(2).replace(/0/g, "").length

export function readModules(dark: Uint8Array, size: number): string | null {
  const version = (size - 17) / 4
  if (!Number.isInteger(version) || version < 1 || version > 40) return null
  const seen = [FORMAT_SPOTS, formatSpotsFar(size)].map((spots) => spots.reduce((v, [x, y], i) => v | (dark[y * size + x] << i), 0))
  const formats = FORMATS.map((f) => ({ ...f, off: Math.min(...seen.map((v) => ones(v ^ f.bits))) }))
    .filter((f) => f.off <= 4)
    .sort((a, b) => a.off - b.off)
    .slice(0, 3)
  const { fixed } = fixedParts(version)
  for (const { level, mask } of formats) {
    const text = readWith(dark, size, version, level, mask, fixed)
    if (text !== null) return text
  }
  return null
}

function readWith(dark: Uint8Array, size: number, version: number, level: QrLevel, mask: number, fixed: Uint8Array): string | null {
  const layout = layoutOf(version, level)
  const words = new Uint8Array(layout.all)
  let at = 0
  for (const spot of dataPath(size, fixed)) {
    if (at >= words.length * 8) break
    const y = Math.floor(spot / size)
    const x = spot - y * size
    const bit = dark[spot] ^ (masked(mask, x, y) ? 1 : 0)
    words[at >> 3] |= bit << (7 - (at & 7))
    at++
  }
  const blocks = layout.sizes.map((n) => new Uint8Array(n + layout.check))
  let from = 0
  for (let i = 0; i < layout.sizes[layout.blocks - 1]; i++) blocks.forEach((block, b) => i < layout.sizes[b] && (block[i] = words[from++]))
  for (let i = 0; i < layout.check; i++) blocks.forEach((block, b) => (block[layout.sizes[b] + i] = words[from++]))
  const data = new Uint8Array(layout.data)
  let to = 0
  for (const [b, block] of blocks.entries()) {
    const fine = repair(block, layout.check)
    if (!fine) return null
    data.set(fine.subarray(0, layout.sizes[b]), to)
    to += layout.sizes[b]
  }
  return textIn(data, version)
}

function readCorners(s: Shades, [corner, right, under]: [Spot, Spot, Spot]): string | null {
  const unitTo = (a: Spot, b: Spot) => {
    const long = far(a, b)
    const step: Point = [(b.x - a.x) / long, (b.y - a.y) / long]
    const wide = (p: Spot) => {
      const reach = (dir: number) => {
        let last = 1
        let turns = 0
        for (let i = 0; i < p.unit * 9; i += 0.25) {
          const x = Math.floor(p.x + step[0] * i * dir)
          const y = Math.floor(p.y + step[1] * i * dir)
          if (x < 0 || y < 0 || x >= s.w || y >= s.h) return i
          const v = s.dark[y * s.w + x]
          if (v !== last) {
            last = v
            if (++turns === 3) return i
          }
        }
        return p.unit * 3.5
      }
      return (reach(1) + reach(-1)) / 7
    }
    return { long, unit: (wide(a) + wide(b)) / 2 }
  }
  const h = unitTo(corner, right)
  const v = unitTo(corner, under)
  const guess = (h.long / h.unit + v.long / v.unit) / 2 + 7
  const nearest = Math.round((guess - 17) / 4)
  for (const version of [nearest, nearest - 1, nearest + 1, nearest - 2, nearest + 2]) {
    if (version < 1 || version > 40) continue
    const size = version * 4 + 17
    const span = size - 7
    const ux: Point = [(right.x - corner.x) / span, (right.y - corner.y) / span]
    const uy: Point = [(under.x - corner.x) / span, (under.y - corner.y) / span]
    const flat = (x: number, y: number): Point => [corner.x + ux[0] * (x - 3.5) + uy[0] * (y - 3.5), corner.y + ux[1] * (x - 3.5) + uy[1] * (y - 3.5)]
    const places = [flat]
    if (alignmentAt(version).length) {
      const mark = alignment(s, flat(size - 6.5, size - 6.5), ux, uy)
      const bent =
        mark &&
        warp(
          [[3.5, 3.5], [size - 3.5, 3.5], [3.5, size - 3.5], [size - 6.5, size - 6.5]],
          [[corner.x, corner.y], [right.x, right.y], [under.x, under.y], mark],
        )
      if (bent) places.unshift(bent)
    }
    for (const place of places) {
      const dark = sample(s, size, place)
      const text = dark && readModules(dark, size)
      if (text) return text
    }
  }
  return null
}

function readGrey(g: Grey, good: (text: string) => boolean, until: number): string | null {
  const least = Math.min(g.w, g.h)
  if (least < 21) return null
  for (const reach of new Set([Math.round(least / 10), 20, Math.round(least / 4), 9])) {
    if (performance.now() > until) return null
    const s = shadesOf(g, Math.max(4, reach))
    for (const three of triples(finders(s))) {
      if (performance.now() > until) return null
      const text = readCorners(s, three)
      if (text !== null && good(text)) return text
    }
  }
  return null
}

export function readQr(image: Pixels, good: (text: string) => boolean = () => true, patience = 2500): string | null {
  if (image.width * image.height > MOST_PIXELS || image.width < 21 || image.height < 21) return null
  const until = performance.now() + patience
  const g = greyOf(image)
  const plain = readGrey(g, good, until)
  if (plain !== null) return plain
  if (g.w * g.h <= 2_200_000 && performance.now() < until) {
    const text = readGrey(larger(g, 2), good, until)
    if (text !== null) return text
  }
  for (const by of [2, 3]) {
    if (Math.min(g.w, g.h) / by < 200) break
    const text = readGrey(smaller(g, by), good, until)
    if (text !== null) return text
  }
  return null
}
