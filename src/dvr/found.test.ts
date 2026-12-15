import { describe, expect, it } from "vitest"
import { carriedSettings, notCarried, offerKey } from "./found"

const city = { repo: "larpcity/larp", launcher: "Americas Launcher", folder: "C:\\Users\\you\\AppData\\Local\\CNF-Larp-Community" }
const fps = (rate: number) => `Frame rate ${rate}`

describe("what DVR brought over from other launchers", () => {
  it("lists a port's imported switches, frame rate, arguments and console in order", () => {
    const imported = [
      { repo: "larpcity/larp", launcher: "Americas Launcher", switches: ["LARP_TRAINER=1", "LARP_HDR=1"], frame_rate: 40, args: "--stream-budget 2600", console: "series-s" as const },
      { repo: "skuza-oss/vodka", launcher: "VODKA", switches: ["LARP_RT_FAST_TRACE=1"] },
    ]
    expect(carriedSettings(imported, city, fps)).toBe("LARP_TRAINER=1 · LARP_HDR=1 · Frame rate 40 · --stream-budget 2600 · Series S")
    expect(carriedSettings(imported, { repo: "skuza-oss/vodka", launcher: "VODKA", folder: "C:\\VODKA" }, fps)).toBe("LARP_RT_FAST_TRACE=1")
    expect(carriedSettings(imported, { ...city, repo: "Androtim/MiniXS" }, fps)).toBe("")
  })

  it("shows the settings under the folder they came from", () => {
    const imported = [{ repo: "larpcity/larp", launcher: "", from: ["D:\\Games\\Larp\\options.ini"], switches: ["LARP_TRAINER=1"] }]
    expect(carriedSettings(imported, { repo: "larpcity/larp", launcher: "", folder: "D:\\Games\\Larp" }, fps)).toBe("LARP_TRAINER=1")
    expect(carriedSettings(imported, { repo: "larpcity/larp", launcher: "", folder: "D:\\Games\\Larp2" }, fps)).toBe("")
    expect(carriedSettings(imported, { repo: "larpcity/larp", launcher: "Whiskey", folder: "D:\\Games\\Larp2" }, fps)).toBe("")
    expect(carriedSettings(imported, { repo: "larpcity/larp", launcher: "Whiskey", folder: "d:\\games\\larp\\" }, fps)).toBe("LARP_TRAINER=1")
  })

  it("shows nothing when the player's own settings were kept", () => {
    expect(carriedSettings([{ repo: "larpcity/larp", launcher: "Americas Launcher", from: ["C:\\Larp\\options.ini"] }], city, fps)).toBe("")
    expect(notCarried([{ repo: "larpcity/larp", launcher: "Americas Launcher", from: ["C:\\Larp\\options.ini"] }], city)).toBe("")
  })

  it("names the settings DVR could not bring over, once each", () => {
    const imported = [
      { repo: "larpcity/larp", launcher: "Americas Launcher", switches: ["LARP_TRAINER=1"], not_carried: ["LARP_MFG_UNLOCKER"] },
      { repo: "larpcity/larp", launcher: "Americas Launcher", not_carried: ["LARP_MFG_UNLOCKER", "LARP_FRAME_RATE"] },
    ]
    expect(notCarried(imported, city)).toBe("LARP_MFG_UNLOCKER · LARP_FRAME_RATE")
    expect(notCarried(imported, { ...city, launcher: "VODKA" })).toBe("")
  })

  it("asks about a translated game folder once per folder and language", () => {
    const offer = { dir: "E:\\Games\\GTA6 Arabic", launcher: "Americas Launcher" }
    expect(offerKey(null, "ar")).toBeNull()
    expect(offerKey(offer, "ar")).toBe(offerKey({ ...offer }, "ar"))
    expect(offerKey(offer, "ar")).not.toBe(offerKey(offer, "en"))
    expect(offerKey(offer, "ar")).not.toBe(offerKey({ ...offer, dir: "F:\\GTA6" }, "ar"))
  })
})
