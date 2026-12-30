import type { ShareRefused } from "@/lib/types"

export type Found = { code: string } | { refused: ShareRefused | "no_qr" }

export const PICTURE_TYPES = ["png", "jpg", "jpeg", "webp", "bmp", "gif"]
export const FILE_TYPES = ["dvrsettings", "txt"]
const MOST_BYTES = 16 * 1024 * 1024
const MOST_TEXT = 64 * 1024
const CODE = /DVR[12]\.[0-9a-z._-]{6,}/i
const NOTE = "DVR settings"

export const holdsCode = (text: string) => CODE.test(text)

const TABLE = Uint32Array.from({ length: 256 }, (_, n) => {
  let c = n
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1
  return c >>> 0
})

function crc(bytes: Uint8Array): number {
  let c = 0xffffffff
  for (const b of bytes) c = TABLE[(c ^ b) & 255] ^ (c >>> 8)
  return (c ^ 0xffffffff) >>> 0
}

const PNG = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]

export function withNote(png: Uint8Array<ArrayBuffer>, code: string): Uint8Array<ArrayBuffer> {
  if (!PNG.every((b, i) => png[i] === b) || png.length < 33) return png
  const body = new TextEncoder().encode(`tEXt${NOTE}\0${code}`)
  const chunk = new Uint8Array(body.length + 8)
  const view = new DataView(chunk.buffer)
  view.setUint32(0, body.length - 4)
  chunk.set(body, 4)
  view.setUint32(body.length + 4, crc(body))
  const out = new Uint8Array(png.length + chunk.length)
  out.set(png.subarray(0, 33))
  out.set(chunk, 33)
  out.set(png.subarray(33), 33 + chunk.length)
  return out
}

export function noteIn(bytes: Uint8Array): string | null {
  if (!PNG.every((b, i) => bytes[i] === b)) return null
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  for (let at = 8; at + 12 <= bytes.length; ) {
    const length = view.getUint32(at)
    const end = at + 8 + length
    if (end + 4 > bytes.length) return null
    const name = String.fromCharCode(...bytes.subarray(at + 4, at + 8))
    if (name === "tEXt" && length <= MOST_TEXT) {
      const text = new TextDecoder("latin1").decode(bytes.subarray(at + 8, end))
      if (text.startsWith(`${NOTE}\0`) && holdsCode(text)) return text.slice(NOTE.length + 1)
    }
    if (name === "IEND") return null
    at = end + 4
  }
  return null
}

const kindOf = (file: Blob & { name?: string }) => file.name?.split(".").pop()?.toLowerCase() ?? ""
export const isPictureFile = (file: Blob & { name?: string }) => file.type.startsWith("image/") || PICTURE_TYPES.includes(kindOf(file))

async function pixelsOf(file: Blob) {
  const bitmap = await createImageBitmap(file)
  try {
    const canvas = document.createElement("canvas")
    canvas.width = bitmap.width
    canvas.height = bitmap.height
    const c = canvas.getContext("2d", { willReadFrequently: true })
    if (!c || bitmap.width * bitmap.height > 40_000_000) return null
    c.drawImage(bitmap, 0, 0)
    return c.getImageData(0, 0, bitmap.width, bitmap.height)
  } finally {
    bitmap.close()
  }
}

export async function codeInFile(file: Blob & { name?: string }): Promise<Found> {
  if (!isPictureFile(file)) {
    if (file.size > MOST_TEXT) return { refused: "too_big" }
    const text = (await file.text()).replace(/^\ufeff/, "").trim()
    return holdsCode(text) ? { code: text } : { refused: "not_code" }
  }
  if (file.size > MOST_BYTES) return { refused: "too_big" }
  const note = noteIn(new Uint8Array(await file.arrayBuffer()))
  if (note) return { code: note }
  try {
    const pixels = await pixelsOf(file)
    if (!pixels) return { refused: "no_qr" }
    const { readQr } = await import("@/lib/qr-read")
    const code = readQr(pixels, holdsCode)
    return code ? { code } : { refused: "no_qr" }
  } catch {
    return { refused: "no_qr" }
  }
}

export async function codeInTransfer(data: DataTransfer | null): Promise<Found | null> {
  if (!data) return null
  const text = data.getData("text/plain")
  const files = [...data.files]
  if (holdsCode(text) || (text.trim() && files.length === 0)) return { code: text }
  const file = files.find(isPictureFile) ?? files[0]
  return file ? codeInFile(file) : null
}

export function pictureFrom(base64url: string): Blob {
  const text = atob(base64url.replace(/-/g, "+").replace(/_/g, "/"))
  return new Blob([Uint8Array.from(text, (c) => c.charCodeAt(0))], { type: "image/*" })
}
