export type QrLevel = "L" | "M" | "Q" | "H"

export interface QrCode {
  size: number
  version: number
  level: QrLevel
  mask: number
  dark: Uint8Array
}

export const LEVELS: QrLevel[] = ["L", "M", "Q", "H"]
export const LEVEL_BITS: Record<QrLevel, number> = { L: 1, M: 0, Q: 3, H: 2 }
export const ALPHANUMERIC = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:"

const CHECK_WORDS: Record<QrLevel, number[]> = {
  L: [7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30, 30, 26, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
  M: [10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28],
  Q: [13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30, 30, 30, 28, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
  H: [17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30],
}

const BLOCKS: Record<QrLevel, number[]> = {
  L: [1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17, 18, 19, 19, 20, 21, 22, 24, 25],
  M: [1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43, 45, 47, 49],
  Q: [1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29, 34, 34, 35, 38, 40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68],
  H: [1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35, 37, 40, 42, 45, 48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81],
}

const EXP = new Uint8Array(512)
const LOG = new Uint8Array(256)
for (let i = 0, x = 1; i < 255; i++) {
  EXP[i] = x
  EXP[i + 255] = x
  LOG[x] = i
  x <<= 1
  if (x & 0x100) x ^= 0x11d
}

export const times = (a: number, b: number) => (a && b ? EXP[LOG[a] + LOG[b]] : 0)
export const over = (a: number, b: number) => (a ? EXP[LOG[a] + 255 - LOG[b]] : 0)
export const power = (n: number) => EXP[((n % 255) + 255) % 255]

export function alignmentAt(version: number): number[] {
  if (version === 1) return []
  const count = Math.floor(version / 7) + 2
  const last = version * 4 + 10
  const step = version === 32 ? 26 : Math.ceil((version * 4 + 4) / (count * 2 - 2)) * 2
  const rest = Array.from({ length: count - 1 }, (_, i) => last - i * step).reverse()
  return [6, ...rest]
}

export function wordsIn(version: number): number {
  let bits = (16 * version + 128) * version + 64
  if (version >= 2) {
    const count = Math.floor(version / 7) + 2
    bits -= (25 * count - 10) * count - 55
    if (version >= 7) bits -= 36
  }
  return bits >> 3
}

export function layoutOf(version: number, level: QrLevel) {
  const blocks = BLOCKS[level][version - 1]
  const check = CHECK_WORDS[level][version - 1]
  const all = wordsIn(version)
  const data = all - blocks * check
  const short = Math.floor(data / blocks)
  return { blocks, check, all, data, sizes: Array.from({ length: blocks }, (_, i) => short + (i >= blocks - (data % blocks) ? 1 : 0)) }
}

export function formatBits(level: QrLevel, mask: number): number {
  const data = (LEVEL_BITS[level] << 3) | mask
  let rest = data
  for (let i = 0; i < 10; i++) rest = (rest << 1) ^ ((rest >> 9) * 0x537)
  return ((data << 10) | rest) ^ 0x5412
}

function versionBits(version: number): number {
  let rest = version
  for (let i = 0; i < 12; i++) rest = (rest << 1) ^ ((rest >> 11) * 0x1f25)
  return (version << 12) | rest
}

export function masked(mask: number, x: number, y: number): boolean {
  switch (mask) {
    case 0:
      return (x + y) % 2 === 0
    case 1:
      return y % 2 === 0
    case 2:
      return x % 3 === 0
    case 3:
      return (x + y) % 3 === 0
    case 4:
      return (Math.floor(x / 3) + Math.floor(y / 2)) % 2 === 0
    case 5:
      return ((x * y) % 2) + ((x * y) % 3) === 0
    case 6:
      return (((x * y) % 2) + ((x * y) % 3)) % 2 === 0
    default:
      return (((x + y) % 2) + ((x * y) % 3)) % 2 === 0
  }
}

export const FORMAT_SPOTS: [number, number][] = [
  [8, 0], [8, 1], [8, 2], [8, 3], [8, 4], [8, 5], [8, 7], [8, 8], [7, 8], [5, 8], [4, 8], [3, 8], [2, 8], [1, 8], [0, 8],
]

export const formatSpotsFar = (size: number): [number, number][] =>
  Array.from({ length: 15 }, (_, i) => (i < 8 ? [size - 1 - i, 8] : [8, size - 15 + i]))

export function fixedParts(version: number): { fixed: Uint8Array; dark: Uint8Array } {
  const size = version * 4 + 17
  const fixed = new Uint8Array(size * size)
  const dark = new Uint8Array(size * size)
  const put = (x: number, y: number, on: boolean) => {
    if (x < 0 || y < 0 || x >= size || y >= size) return
    fixed[y * size + x] = 1
    dark[y * size + x] = on ? 1 : 0
  }
  for (let i = 0; i < size; i++) {
    put(6, i, i % 2 === 0)
    put(i, 6, i % 2 === 0)
  }
  for (const [cx, cy] of [[3, 3], [size - 4, 3], [3, size - 4]]) {
    for (let dy = -4; dy <= 4; dy++) {
      for (let dx = -4; dx <= 4; dx++) {
        const ring = Math.max(Math.abs(dx), Math.abs(dy))
        put(cx + dx, cy + dy, ring !== 2 && ring !== 4)
      }
    }
  }
  const at = alignmentAt(version)
  at.forEach((cx, i) =>
    at.forEach((cy, j) => {
      if ((i === 0 && j === 0) || (i === 0 && j === at.length - 1) || (i === at.length - 1 && j === 0)) return
      for (let dy = -2; dy <= 2; dy++) {
        for (let dx = -2; dx <= 2; dx++) put(cx + dx, cy + dy, Math.max(Math.abs(dx), Math.abs(dy)) !== 1)
      }
    }),
  )
  for (const [x, y] of [...FORMAT_SPOTS, ...formatSpotsFar(size)]) put(x, y, false)
  put(8, size - 8, true)
  if (version >= 7) {
    const bits = versionBits(version)
    for (let i = 0; i < 18; i++) {
      const on = ((bits >> i) & 1) === 1
      const a = size - 11 + (i % 3)
      const b = Math.floor(i / 3)
      put(a, b, on)
      put(b, a, on)
    }
  }
  return { fixed, dark }
}

export function* dataPath(size: number, fixed: Uint8Array): Generator<number> {
  for (let right = size - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5
    for (let step = 0; step < size; step++) {
      const up = ((right + 1) & 2) === 0
      const y = up ? size - 1 - step : step
      for (let j = 0; j < 2; j++) {
        const at = y * size + right - j
        if (!fixed[at]) yield at
      }
    }
  }
}

function checkWords(data: Uint8Array, count: number): Uint8Array {
  const divisor = new Uint8Array(count)
  divisor[count - 1] = 1
  let root = 1
  for (let i = 0; i < count; i++) {
    for (let j = 0; j < count; j++) {
      divisor[j] = times(divisor[j], root)
      if (j + 1 < count) divisor[j] ^= divisor[j + 1]
    }
    root = times(root, 2)
  }
  const rest = new Uint8Array(count)
  for (const byte of data) {
    const factor = byte ^ rest[0]
    rest.copyWithin(0, 1)
    rest[count - 1] = 0
    for (let j = 0; j < count; j++) rest[j] ^= times(divisor[j], factor)
  }
  return rest
}

export const lengthBits = (alphanumeric: boolean, version: number) =>
  alphanumeric ? (version < 10 ? 9 : version < 27 ? 11 : 13) : version < 10 ? 8 : 16

function smallest(bits: number, alphanumeric: boolean, level: QrLevel): number | null {
  for (let version = 1; version <= 40; version++) {
    if (4 + lengthBits(alphanumeric, version) + bits <= layoutOf(version, level).data * 8) return version
  }
  return null
}

function penalty(dark: Uint8Array, size: number): number {
  let score = 0
  let count = 0
  const line = (at: (i: number) => number) => {
    let run = 0
    let last = -1
    let history = 0
    for (let i = 0; i < size; i++) {
      const v = dark[at(i)]
      if (v === last) run++
      else {
        run = 1
        last = v
      }
      if (run === 5) score += 3
      else if (run > 5) score += 1
      history = ((history << 1) | v) & 0x7ff
      if (i >= 10 && (history === 0x5d0 || history === 0x05d)) score += 40
    }
  }
  for (let i = 0; i < size; i++) {
    line((j) => i * size + j)
    line((j) => j * size + i)
  }
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const v = dark[y * size + x]
      count += v
      if (x + 1 < size && y + 1 < size && v === dark[y * size + x + 1] && v === dark[(y + 1) * size + x] && v === dark[(y + 1) * size + x + 1]) score += 3
    }
  }
  return score + Math.floor(Math.abs(count * 20 - size * size * 10) / (size * size)) * 10
}

export function makeQr(text: string, least: QrLevel = "M", onlyMask?: number, onlyVersion?: number): QrCode | null {
  const alphanumeric = text.length > 0 && [...text].every((c) => ALPHANUMERIC.includes(c))
  const bytes = new TextEncoder().encode(text)
  const length = alphanumeric ? text.length : bytes.length
  const body = alphanumeric ? Math.floor(length / 2) * 11 + (length % 2) * 6 : length * 8
  const version = onlyVersion ?? smallest(body, alphanumeric, least)
  if (version === null || 4 + lengthBits(alphanumeric, version) + body > layoutOf(version, least).data * 8) return null
  const level = onlyVersion ? least : (LEVELS.filter((l) => LEVELS.indexOf(l) >= LEVELS.indexOf(least) && 4 + lengthBits(alphanumeric, version) + body <= layoutOf(version, l).data * 8).pop() ?? least)
  const layout = layoutOf(version, level)
  const bits: number[] = []
  const push = (value: number, width: number) => {
    for (let i = width - 1; i >= 0; i--) bits.push((value >>> i) & 1)
  }
  push(alphanumeric ? 2 : 4, 4)
  push(length, lengthBits(alphanumeric, version))
  if (alphanumeric) {
    for (let i = 0; i < length; i += 2) {
      const first = ALPHANUMERIC.indexOf(text[i])
      if (i + 1 < length) push(first * 45 + ALPHANUMERIC.indexOf(text[i + 1]), 11)
      else push(first, 6)
    }
  } else {
    for (const byte of bytes) push(byte, 8)
  }
  push(0, Math.min(4, layout.data * 8 - bits.length))
  while (bits.length % 8) bits.push(0)
  const words = new Uint8Array(layout.data)
  bits.forEach((bit, i) => (words[i >> 3] |= bit << (7 - (i & 7))))
  for (let i = bits.length >> 3, pad = 0xec; i < words.length; i++, pad ^= 0xec ^ 0x11) words[i] = pad
  const parts: { data: Uint8Array; check: Uint8Array }[] = []
  let from = 0
  for (const take of layout.sizes) {
    const data = words.subarray(from, from + take)
    from += take
    parts.push({ data, check: checkWords(data, layout.check) })
  }
  const all: number[] = []
  for (let i = 0; i < layout.sizes[layout.blocks - 1]; i++) for (const part of parts) if (i < part.data.length) all.push(part.data[i])
  for (let i = 0; i < layout.check; i++) for (const part of parts) all.push(part.check[i])
  const size = version * 4 + 17
  const { fixed, dark: base } = fixedParts(version)
  let at = 0
  for (const spot of dataPath(size, fixed)) {
    if (at < all.length * 8) base[spot] = (all[at >> 3] >> (7 - (at & 7))) & 1
    at++
  }
  let best: { dark: Uint8Array; mask: number; score: number } | null = null
  for (let mask = 0; mask < 8; mask++) {
    if (onlyMask !== undefined && mask !== onlyMask) continue
    const dark = base.slice()
    for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) if (!fixed[y * size + x] && masked(mask, x, y)) dark[y * size + x] ^= 1
    const format = formatBits(level, mask)
    const far = formatSpotsFar(size)
    for (let i = 0; i < 15; i++) {
      const on = (format >> i) & 1
      const [ax, ay] = FORMAT_SPOTS[i]
      const [bx, by] = far[i]
      dark[ay * size + ax] = on
      dark[by * size + bx] = on
    }
    const score = penalty(dark, size)
    if (!best || score < best.score) best = { dark, mask, score }
  }
  return best && { size, version, level, mask: best.mask, dark: best.dark }
}
