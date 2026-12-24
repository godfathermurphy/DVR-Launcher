import { describe, expect, it } from "vitest"
import { flipped, isOn, words } from "./mod-settings-text"

describe("mod settings", () => {
  it("turns a switch over in the mod's own words", () => {
    expect(["true", "FALSE", "On", "no", "1", "0", "NEXT"].map(flipped)).toEqual(["false", "TRUE", "Off", "yes", "0", "1", "NEXT"])
    expect(["TRUE", "0", "off", "1"].map(isOn)).toEqual([true, false, false, true])
  })
  it("reads a key as words", () => {
    expect(["neverWanted", "font_probe", "hud.scale-x", "GOD"].map(words)).toEqual(["never Wanted", "font probe", "hud scale x", "GOD"])
  })
})
