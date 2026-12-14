import { describe, expect, it } from "vitest"
import { PORT_SWITCHES, skipsIntro, switchOn, withSkipIntro, withSwitch } from "./port-options"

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

  it("adds and removes the skip intro argument once", () => {
    expect(withSkipIntro("--foo", true)).toBe("--foo -skipToIIS")
    expect(withSkipIntro("--foo -skipToIIS", true)).toBe("--foo -skipToIIS")
    expect(withSkipIntro("-skipToIIS", false)).toBeNull()
    expect(skipsIntro("a -skipToIIS")).toBe(true)
  })
})
