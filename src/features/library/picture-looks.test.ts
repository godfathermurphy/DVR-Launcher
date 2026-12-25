import { describe, expect, it } from "vitest"
import settings from "../../../src-tauri/catalog/mandy-settings.json"
import type { LarpOption } from "@/lib/types"
import { LOOKS, lookNow, lookValues, looksFor } from "./picture-looks"

const options = (settings as unknown as { key: string; choices: string[] }[]).map((d) => ({ key: d.key, choices: d.choices, value: "default" }) as LarpOption)
const after = (values: [string, string][]) => options.map((o) => ({ ...o, value: values.find(([key]) => key === o.key)?.[1] ?? o.value }))

describe("picture looks", () => {
  it("offers every look where the port has its colours, and none elsewhere", () => {
    expect(looksFor(options)).toEqual(Object.keys(LOOKS))
    expect(looksFor(options.filter((o) => !o.key.startsWith("color_")))).toEqual([])
    expect(looksFor(options.filter((o) => o.key !== "color_grain"))).not.toContain("golden")
  })

  it("names the look the settings are at and clears what the last one set", () => {
    expect(lookNow(options)).toBe("none")
    const neon = after(lookValues("neon", options))
    expect(lookNow(neon)).toBe("neon")
    const mono = lookValues("mono", neon)
    expect(mono).toContainEqual(["color_shadow_tint", "default"])
    expect(lookNow(after(mono))).toBe("mono")
    expect(lookNow(after([["color_grain", "0.9"]]))).toBe("custom")
    expect(lookNow(after(lookValues("none", neon)))).toBe("none")
  })
})
