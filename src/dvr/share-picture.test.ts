import { describe, expect, it } from "vitest"
import { readModules } from "@/lib/qr-read"
import { cardQr, codeLines } from "./share-card"
import { codeInFile, codeInTransfer, holdsCode, noteIn, pictureFrom, withNote } from "./share-picture"

const CODE = "DVR2.WE1TV61V8VRBKB4GVEN0RSP2QCB"
const TINY = Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGNgAAAAAgABSK+kcQAAAABJRU5ErkJggg=="), (c) => c.charCodeAt(0))

describe("a settings picture", () => {
  it("keeps the code in its own data too", () => {
    const noted = withNote(TINY, CODE)
    expect(noted.length).toBe(TINY.length + 12 + "DVR settings".length + 1 + CODE.length)
    expect(noteIn(noted)).toBe(CODE)
    expect(noteIn(TINY)).toBeNull()
    expect(withNote(Uint8Array.of(1, 2, 3), CODE)).toEqual(Uint8Array.of(1, 2, 3))
  })

  it("is read even when its data is cut off or made up", () => {
    const noted = withNote(TINY, CODE)
    for (let end = 0; end < noted.length; end++) {
      const got = noteIn(noted.slice(0, end))
      expect(got === null || got === CODE).toBe(true)
    }
    const wild = noted.slice()
    wild.set([255, 255, 255, 255], 33)
    expect(noteIn(wild)).toBeNull()
    expect(noteIn(withNote(TINY, "C:\\x\\a.exe"))).toBeNull()
  })

  it("shows a square code up to the size a chat still shows clearly", () => {
    const short = cardQr(CODE)!
    expect(readModules(short.qr.dark, short.qr.size)).toBe(CODE)
    expect(short.unit).toBeGreaterThanOrEqual(10)
    const long = cardQr(`DVR2.${"7KQ4M".repeat(80)}`)!
    expect(long.unit).toBeGreaterThanOrEqual(6)
    expect(cardQr(`DVR2.${"7KQ4M".repeat(400)}`)).toBeNull()
  })

  it("prints the code in even lines", () => {
    expect(codeLines(CODE)).toEqual(["DVR2.WE1TV61V8VR", "BKB4GVEN0RSP2QCB"])
    expect(codeLines(CODE).join("")).toBe(CODE)
    expect(codeLines("A".repeat(300))).toHaveLength(2)
  })
})

describe("what a friend sends", () => {
  it("is known by its code", () => {
    for (const text of [CODE, `Vodka \u00b7 Balanced \u00b7 ${CODE}`, CODE.toLowerCase(), "DVR1.UEsDBBQAAAAIAAAA.Ab-_"]) expect(holdsCode(text)).toBe(true)
    for (const text of ["", "hello", "DVR2", "DVRJ1.abcdefgh", "DVR9.ABCDEFGH"]) expect(holdsCode(text)).toBe(false)
  })

  it("can be a text or settings file", async () => {
    expect(await codeInFile(new File([`\ufeff${CODE}\r\n`], "a.dvrsettings"))).toEqual({ code: CODE })
    expect(await codeInFile(new File(["hello"], "a.txt"))).toEqual({ refused: "not_code" })
    expect(await codeInFile(new File(["A".repeat(70000)], "a.txt"))).toEqual({ refused: "too_big" })
  })

  it("can be a picture whose data holds the code", async () => {
    expect(await codeInFile(new File([withNote(TINY, CODE)], "a.png", { type: "image/png" }))).toEqual({ code: CODE })
    expect(await codeInFile(new File([TINY], "a.png"))).toEqual({ refused: "no_qr" })
    const text = btoa(String.fromCharCode(...withNote(TINY, CODE))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "")
    expect(await codeInFile(pictureFrom(text))).toEqual({ code: CODE })
  })

  it("comes from a paste or a drop", async () => {
    const data = (text: string, files: File[]) => ({ getData: () => text, files }) as unknown as DataTransfer
    expect(await codeInTransfer(null)).toBeNull()
    expect(await codeInTransfer(data("", []))).toBeNull()
    expect(await codeInTransfer(data(CODE, []))).toEqual({ code: CODE })
    expect(await codeInTransfer(data("https://cdn.example/a.png", [new File([withNote(TINY, CODE)], "a.png")]))).toEqual({ code: CODE })
  })
})
