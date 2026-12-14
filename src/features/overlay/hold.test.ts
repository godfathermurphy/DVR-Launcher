import { describe, expect, it } from "vitest"
import { share, timeLeft } from "./hold"

describe("start hold", () => {
  it("tells the time left in whole minutes", () => {
    expect(timeLeft(null)).toEqual({ kind: "measuring" })
    expect(timeLeft(undefined)).toEqual({ kind: "measuring" })
    expect(timeLeft(Number.NaN)).toEqual({ kind: "measuring" })
    expect(timeLeft(0)).toEqual({ kind: "underMinute" })
    expect(timeLeft(59)).toEqual({ kind: "underMinute" })
    expect(timeLeft(60)).toEqual({ kind: "minutes", minutes: 1 })
    expect(timeLeft(89)).toEqual({ kind: "minutes", minutes: 1 })
    expect(timeLeft(90)).toEqual({ kind: "minutes", minutes: 2 })
    expect(timeLeft(3600)).toEqual({ kind: "minutes", minutes: 60 })
  })

  it("shows how much is made", () => {
    expect(share({ made: 0, total: 0 })).toBeNull()
    expect(share({ made: 50, total: 200 })).toBe(0.25)
    expect(share({ made: 300, total: 200 })).toBe(1)
  })
})
