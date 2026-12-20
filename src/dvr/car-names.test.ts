import { describe, expect, it } from "vitest"
import { cleanName, drawsInMenu, latinFits, linkHost, nameFits, webLink } from "./car-names"

describe("car names", () => {
  it("knows which names ViceMenu draws, as DVR's own check does", () => {
    for (const name of ["Lamborghini Huracán", "لمبرقيني هوراكان", "گاری پژو", "Жигули", "兰博基尼", "ランボ 람보", "Ślązak Göçmen"]) expect(drawsInMenu(name), name).toBe(true)
    for (const name of ["Lambo 🔥", "למבורגיני", "Λάμπο"]) expect(drawsInMenu(name), name).toBe(false)
  })

  it("keeps a name as typed but tidies its spaces and checks its length", () => {
    expect(cleanName("  لمبرقيني\t هوراكان \n")).toBe("لمبرقيني هوراكان")
    expect(nameFits("ب".repeat(40))).toBe(true)
    expect(nameFits("ب".repeat(41))).toBe(false)
    expect(nameFits("   ")).toBe(false)
    expect(latinFits(" Lambo  STO ")).toBe(true)
    expect(latinFits("")).toBe(true)
    expect(latinFits("Lambo!")).toBe(false)
    expect(latinFits("لمبو")).toBe(false)
  })

  it("opens only http and https pages", () => {
    expect(webLink(" https://www.gta5-mods.com/vehicles/sian ")).toBe("https://www.gta5-mods.com/vehicles/sian")
    expect(webLink("http://example.com")).toBe("http://example.com/")
    for (const bad of ["", "javascript:alert(1)", "file:///C:/x", "ftp://example.com/x", "https://user:pw@example.com/", "https://exa mple.com", "C:\\Users\\x", "www.example.com", `https://e.com/${"a".repeat(240)}`]) expect(webLink(bad), bad).toBeNull()
    expect(linkHost("https://www.gta5-mods.com/vehicles/sian")).toBe("gta5-mods.com")
    expect(linkHost("javascript:x")).toBe("")
  })
})
