import { describe, expect, it } from "vitest"
import { familyOf } from "./port-family"

const p = (repo: string, name = repo.split("/")[1], summary = "") => ({ repo, name, summary })

describe("familyOf", () => {
  it("puts LarpCity and the ports built on it together", () => {
    expect(familyOf(p("larpcity/larp"))).toBe("larp")
    expect(familyOf(p("ProjectLeonida/mandy", "Mandy"))).toBe("mandy")
    expect(familyOf(p("https://git.getmandy.ch/Mandy/Mandy"))).toBe("mandy")
    expect(familyOf(p("skuza-oss/vodka"))).toBe("larp")
    expect(familyOf(p("recompdev/tequila", "Tequila"))).toBe("larp")
    expect(familyOf(p("thelucyyferr/whiskey", "Whiskey"))).toBe("larp")
    expect(familyOf(p("https://git.gtahub.st/recklessfish/CNF-Larp", "CNF"))).toBe("larp")
  })

  it("puts VIctory and its forks together", () => {
    expect(familyOf(p("Marvisak/VIctory"))).toBe("victory")
    expect(familyOf(p("fxceless/victory-fork", "hyphennn"))).toBe("victory")
    expect(familyOf(p("uiliannn/VItoriaBr", "Uilian"))).toBe("victory")
    expect(familyOf(p("a/b", "Other", "A fork of VIctory with fixes."))).toBe("victory")
  })

  it("leaves unrelated ports alone", () => {
    expect(familyOf(p("xcl-dev/xcl", "XCL"))).toBeNull()
    expect(familyOf(p("https://git.gtahub.st/TrustNo1/Darner", "Darner"))).toBe("darner")
  })
})
