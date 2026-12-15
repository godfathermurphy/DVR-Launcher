import { describe, expect, it } from "vitest"
import { matchesPort, portQuery } from "./port-search"

const whiskey = { name: "Whiskey", repo: "thelucyyferr/whiskey" }
const vodka = { name: "vodka", repo: "skuza-oss/vodka" }

describe("port search", () => {
  it("finds ports typed in Arabic", () => {
    expect(portQuery("ويسكي")).toBe("whiskey")
    expect(matchesPort(whiskey, "ويسكي")).toBe(true)
    expect(matchesPort(whiskey, "وسكي")).toBe(true)
    expect(matchesPort(vodka, "فودكا")).toBe(true)
    expect(matchesPort(vodka, "ويسكي")).toBe(false)
    expect(portQuery("لارب سيتي")).toBe("larpcity")
    expect(portQuery("فكتوري")).toBe("victory")
  })

  it("keeps English search as it was", () => {
    expect(matchesPort(whiskey, "Whis")).toBe(true)
    expect(matchesPort(whiskey, "thelucyyferr")).toBe(true)
    expect(matchesPort(whiskey, "")).toBe(true)
    expect(matchesPort(vodka, "tequila")).toBe(false)
  })
})
