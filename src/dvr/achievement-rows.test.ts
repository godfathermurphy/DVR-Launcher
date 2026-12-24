import { describe, expect, it } from "vitest"
import { rowsOf } from "./achievement-rows"

const FILES = import.meta.glob<string>("./achievement-texts/*.txt", { query: "?raw", import: "default", eager: true })
const LANGUAGES = import.meta.glob("../i18n/messages/*/dvr.ts")

describe("achievements", () => {
  it("puts the newest unlocked first, then the ones under way", () => {
    const rows = rowsOf(["a", "b", "c", "d"], ["1", "2", "3", "4"], [{ id: 2, percent: 40, at: null }, { id: 3, percent: 100, at: 5 }, { id: 4, percent: 100, at: 9 }, { id: 900, percent: 100, at: 1 }])
    expect(rows.map((r) => r.id)).toEqual([4, 3, 2, 1])
    expect(rows[2]).toEqual({ id: 2, title: "b", text: "2", percent: 40, at: null })
  })
  it("has a line for every achievement in every language", () => {
    expect(Object.keys(FILES).length).toBe(Object.keys(LANGUAGES).length + 1)
    for (const [file, text] of Object.entries(FILES)) {
      const lines = text.trim().split(/\r?\n/)
      expect([file, lines.length, lines.every((l) => l.trim() !== "")]).toEqual([file, 54, true])
    }
  })
})
