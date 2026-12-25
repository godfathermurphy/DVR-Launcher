import { describe, expect, it } from "vitest"
import { PORT_SWITCHES, offered, portSwitchesValue, sameSwitches, switchOn, switchesOf, withSwitch } from "./port-options"

const by = (id: string) => PORT_SWITCHES.find((s) => s.id === id)!

describe("port options", () => {
  it("reads each switch's default when it is not set", () => {
    expect(switchOn(null, by("rt"))).toBe(true)
    expect(switchOn(null, by("ultrawide"))).toBe(false)
    expect(switchOn(null, by("tearing"))).toBe(true)
    expect(switchOn("LARP_RT=off", by("rt"))).toBe(false)
    expect(switchOn("LARP_NO_TEARING=1", by("tearing"))).toBe(false)
  })

  it("writes only what differs from the default and keeps other lines", () => {
    const rt = by("rt")
    expect(withSwitch("OTHER=1", rt, false)).toBe("OTHER=1\nLARP_RT=off")
    expect(withSwitch("OTHER=1\nLARP_RT=off", rt, true)).toBe("OTHER=1")
    expect(withSwitch(null, by("vsync"), true)).toBe("LARP_VSYNC=1")
    expect(withSwitch("LARP_VSYNC=1", by("vsync"), false)).toBeNull()
    expect(withSwitch(null, by("async"), false)).toBe("LARP_ASYNC_COMPUTE=0")
  })

  it("starts from the switches in effect and keeps the global ones", () => {
    const global = "LARP_VSYNC=1\nLARP_DLSS_INT8=1"
    expect(switchOn(global, by("vsync"))).toBe(true)
    expect(portSwitchesValue(null, global, by("rt"), false)).toBe("LARP_VSYNC=1\nLARP_DLSS_INT8=1\nLARP_RT=off")
    expect(portSwitchesValue(null, global, by("vsync"), false)).toBe("LARP_DLSS_INT8=1")
    expect(portSwitchesValue("LARP_DLSS_INT8=1", global, by("vsync"), true)).toBeNull()
    expect(portSwitchesValue(null, "", by("vsync"), false)).toBeNull()
    expect(portSwitchesValue(null, "LARP_VSYNC=1", by("vsync"), false)).toBe("")
    expect(sameSwitches("A=1\n\nB=2 ", "A=1\nB=2")).toBe(true)
    expect(sameSwitches("B=2\nA = 1", "A=1\nB=2")).toBe(true)
    expect(sameSwitches("A=1\nA=2", "A=2")).toBe(true)
    expect(sameSwitches("A=1", "A=2")).toBe(false)
  })

  it("offers a switch only when the program reads it", () => {
    expect(offered(by("ultrawide"), null)).toBe(true)
    expect(offered(by("ultrawide"), ["LARP_RT"])).toBe(false)
    expect(offered(by("rt"), ["LARP_RT"])).toBe(true)
  })

  it("sets six road loaders only when the road fix is on", () => {
    const roads = by("roads")
    expect(roads.beside).toBe(true)
    expect(switchOn(null, roads)).toBe(false)
    expect(withSwitch(null, roads, true)).toBe("LARP_DSTORAGE_WORKERS=6")
    expect(switchOn("LARP_DSTORAGE_WORKERS=6", roads)).toBe(true)
    expect(withSwitch("OTHER=1\nLARP_DSTORAGE_WORKERS=6", roads, false)).toBe("OTHER=1")
    expect(offered(roads, ["LARP_RT"])).toBe(false)
    expect(offered(roads, ["LARP_DSTORAGE_WORKERS"])).toBe(true)
    expect(PORT_SWITCHES.filter((s) => s.beside).map((s) => s.id)).toEqual(["roads", "roads", "fastStart"])
    expect(switchesOf("mandy").map((s) => s.key)).toEqual(["LEONIDA_DSTORAGE_WORKERS"])
    expect(switchesOf("larp").filter((s) => s.id === "roads")).toHaveLength(1)
  })

  it("leaves fast start to DVR unless the player switches it", () => {
    const fast = by("fastStart")
    expect(switchOn(null, fast)).toBe(false)
    expect(withSwitch(null, fast, true)).toBe("LARP_LAZY_PIPELINES=1")
    const auto = { ...fast, fallback: true }
    expect(switchOn(null, auto)).toBe(true)
    expect(withSwitch(null, auto, false)).toBe("LARP_LAZY_PIPELINES=0")
    expect(withSwitch("LARP_LAZY_PIPELINES=0", auto, true)).toBe(null)
    expect(offered(fast, ["LARP_LAZY_PIPELINES"])).toBe(true)
    expect(offered(fast, ["LARP_RT"])).toBe(false)
  })
})
