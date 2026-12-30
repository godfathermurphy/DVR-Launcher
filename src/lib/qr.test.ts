import { describe, expect, it } from "vitest"
import { LEVELS, layoutOf, makeQr, type QrCode } from "./qr"
import { readModules, readQr, type Pixels } from "./qr-read"

const CODE = "DVR2.7KQ4M9X2PL0AB3CD5EFGHJKMNPQR"

function noise(seed: number) {
  let s = seed >>> 0
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0
    return s / 4294967296
  }
}

function picture(qr: QrCode, unit: number, room = 4, width = 0, height = 0, left = 0, top = 0): Pixels {
  const side = (qr.size + room * 2) * unit
  const w = Math.max(width, side)
  const h = Math.max(height, side)
  const data = new Uint8Array(w * h).fill(width ? 18 : 255)
  for (let y = 0; y < side; y++) {
    for (let x = 0; x < side; x++) {
      const mx = Math.floor(x / unit) - room
      const my = Math.floor(y / unit) - room
      const on = mx >= 0 && my >= 0 && mx < qr.size && my < qr.size && qr.dark[my * qr.size + mx]
      data[(y + top) * w + x + left] = on ? 14 : 246
    }
  }
  return { width: w, height: h, data }
}

function resized(p: Pixels, width: number, height = Math.round((p.height * width) / p.width)): Pixels {
  const data = new Uint8Array(width * height)
  const sx = p.width / width
  const sy = p.height / height
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      let sum = 0
      let weight = 0
      for (let py = Math.floor(y * sy); py < Math.min(p.height, (y + 1) * sy); py++) {
        const wy = Math.min(py + 1, (y + 1) * sy) - Math.max(py, y * sy)
        for (let px = Math.floor(x * sx); px < Math.min(p.width, (x + 1) * sx); px++) {
          const wx = Math.min(px + 1, (x + 1) * sx) - Math.max(px, x * sx)
          sum += p.data[py * p.width + px] * wx * wy
          weight += wx * wy
        }
      }
      data[y * width + x] = Math.round(sum / weight)
    }
  }
  return { width, height, data }
}

const LUMA = [
  16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29, 51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120, 101, 72, 92, 95, 98, 112, 100, 103, 99,
]

function squeezed(p: Pixels, quality: number): Pixels {
  const scale = quality < 50 ? 5000 / quality : 200 - quality * 2
  const steps = LUMA.map((v) => Math.min(255, Math.max(1, Math.floor((v * scale + 50) / 100))))
  const wave = Array.from({ length: 8 }, (_, u) => Array.from({ length: 8 }, (_, x) => Math.cos(((2 * x + 1) * u * Math.PI) / 16) * (u ? 0.5 : Math.SQRT1_2 / 2)))
  const data = new Uint8Array(p.width * p.height)
  for (let by = 0; by < p.height; by += 8) {
    for (let bx = 0; bx < p.width; bx += 8) {
      const at = (x: number, y: number) => p.data[Math.min(p.height - 1, by + y) * p.width + Math.min(p.width - 1, bx + x)] - 128
      const kept = new Float64Array(64)
      for (let v = 0; v < 8; v++) {
        for (let u = 0; u < 8; u++) {
          let sum = 0
          for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) sum += at(x, y) * wave[u][x] * wave[v][y]
          kept[v * 8 + u] = Math.round(sum / steps[v * 8 + u]) * steps[v * 8 + u]
        }
      }
      for (let y = 0; y < 8 && by + y < p.height; y++) {
        for (let x = 0; x < 8 && bx + x < p.width; x++) {
          let sum = 0
          for (let v = 0; v < 8; v++) for (let u = 0; u < 8; u++) sum += kept[v * 8 + u] * wave[u][x] * wave[v][y]
          data[(by + y) * p.width + bx + x] = Math.min(255, Math.max(0, Math.round(sum + 128)))
        }
      }
    }
  }
  return { ...p, data }
}

function turned(p: Pixels, degrees: number): Pixels {
  const side = Math.ceil(Math.hypot(p.width, p.height))
  const data = new Uint8Array(side * side).fill(200)
  const c = Math.cos((degrees * Math.PI) / 180)
  const s = Math.sin((degrees * Math.PI) / 180)
  for (let y = 0; y < side; y++) {
    for (let x = 0; x < side; x++) {
      const dx = x - side / 2
      const dy = y - side / 2
      const px = Math.floor(dx * c + dy * s + p.width / 2)
      const py = Math.floor(-dx * s + dy * c + p.height / 2)
      if (px >= 0 && py >= 0 && px < p.width && py < p.height) data[y * side + x] = p.data[py * p.width + px]
    }
  }
  return { width: side, height: side, data }
}

describe("QR codes DVR draws", () => {
  it("come back from the bare modules in every version and level", () => {
    for (const level of LEVELS) {
      for (let version = 1; version <= 40; version++) {
        const room = Math.floor((layoutOf(version, level).data * 8 - 4 - 16) / 5.5)
        const text = "DVR2.7KQ4M9X2PL0AB3CD5EFG".repeat(180).slice(0, room)
        const qr = makeQr(text, level, version % 8, version)
        expect(qr, `${version}${level}`).not.toBeNull()
        expect(readModules(qr!.dark, qr!.size), `${version}${level}`).toBe(text)
      }
    }
  })

  it("carry any text, not only capital letters", () => {
    for (const text of ["dvr2.lower", "إعدادات فودكا", "x", "DVR1.UEsDBBQAAAAIAA-_.abc"]) {
      const qr = makeQr(text, "M")!
      expect(readModules(qr.dark, qr.size)).toBe(text)
      expect(readQr(picture(qr, 4))).toBe(text)
    }
    expect(makeQr("A".repeat(5000), "L")).toBeNull()
  })

  it("survive wrong modules up to what the level promises", () => {
    const next = noise(5)
    const qr = makeQr(CODE, "Q")!
    for (let round = 0; round < 40; round++) {
      const dark = qr.dark.slice()
      for (let i = 0; i < 12; i++) dark[Math.floor(next() * dark.length)] ^= 1
      expect(readModules(dark, qr.size)).toBe(CODE)
    }
  })
})

describe("QR codes DVR reads from pictures", () => {
  const qr = makeQr(CODE, "Q")!

  it("at any size a chat shows them", () => {
    const card = picture(qr, 8, 4, 1200, 675, 850, 120)
    expect(readQr(card)).toBe(CODE)
    for (const width of [1920, 1024, 800, 640, 550, 480, 400]) {
      expect(readQr(resized(card, width)), `${width}`).toBe(CODE)
    }
  })

  it("after JPEG squeezed them", () => {
    const card = picture(qr, 8, 4, 1200, 675, 850, 120)
    for (const quality of [85, 60, 40, 25]) expect(readQr(squeezed(card, quality)), `${quality}`).toBe(CODE)
    for (const [width, quality] of [[800, 60], [640, 60], [550, 75], [550, 50]]) {
      expect(readQr(squeezed(resized(card, width), quality)), `${width} at ${quality}`).toBe(CODE)
    }
  }, 60_000)

  it("turned or in a noisy picture", () => {
    const next = noise(11)
    const card = picture(qr, 7)
    for (const degrees of [0, 4, -9, 45, 90, 180, 263]) expect(readQr(turned(card, degrees)), `${degrees}`).toBe(CODE)
    const rough = { ...card, data: card.data.map((v) => Math.min(255, Math.max(0, v + (next() - 0.5) * 90))) }
    expect(readQr(rough)).toBe(CODE)
  }, 60_000)

  it("only when the text is one it was asked for", () => {
    const card = picture(qr, 6)
    expect(readQr(card, (text) => text.startsWith("DVR2."))).toBe(CODE)
    expect(readQr(card, () => false)).toBeNull()
  })

  it("and says nothing for pictures without one", () => {
    const next = noise(3)
    for (const [width, height] of [[1, 1], [20, 400], [300, 200], [257, 129]]) {
      const random = { width, height, data: Uint8Array.from({ length: width * height }, () => next() * 256) }
      expect(readQr(random)).toBeNull()
      expect(readQr({ width, height, data: new Uint8Array(width * height).fill(255) })).toBeNull()
      expect(readQr({ width, height, data: new Uint8Array(width * height * 4) })).toBeNull()
    }
  }, 60_000)
})
