import { describe, expect, it } from "vitest"
import en from "@/i18n/messages/en/dvr"
import type { OnlineItem, OnlineView, OnlineWhat } from "@/lib/types"
import { canPlay, defaultPicked, errorKey, fixable, pickFor, WANTS } from "./online-logic"
import { mockOnline } from "@/dev/mock-online"

const item = (id: string, what: OnlineWhat, fix: OnlineItem["fix"], required = true): OnlineItem => ({ id, what, mine: "", theirs: "", required, blocks: false, fix })

describe("online", () => {
  it("maps backend codes to messages and never shows raw codes", () => {
    expect(errorKey("online.no_mods")).toBe("dvr.online.errors.no_mods")
    expect(errorKey(new Error("online.invite.damaged"))).toBe("dvr.online.errors.invite.damaged")
    expect(errorKey("online.invite.made_up")).toBe("dvr.online.errors.generic")
    expect(errorKey("C:\\Users\\x failed")).toBe("dvr.online.errors.generic")
    for (const key of ["no_mods", "unknown_mod", "host_needs_mod", "host_mod_off", "bad_password", "no_session", "no_token", "no_offer", "no_link", "link_not_installed"]) {
      expect(en.online.errors).toHaveProperty(key)
    }
  })

  it("has a sentence for every readiness finding and every wish", () => {
    const whats: OnlineWhat[] = ["game_build", "no_mods", "no_port_support", "not_in_catalog", "missing", "off", "older", "host_older", "protocol", "host_protocol", "other_online", "unverified", "removes_others", "family_differs", "builds_follow", "unknown"]
    for (const w of whats) expect(en.online.what[w]).toBeTruthy()
    for (const w of WANTS) expect(en.online.wants[w].title).toBeTruthy()
  })

  it("ticks only the required fixes, once per mod, and plays only when ready", () => {
    const items = [item("keroseneMulti", "off", "turn_on"), item("keroseneMulti", "older", "update"), item("vise", "missing", "install", false), item("sixm", "other_online", null, false)]
    expect(fixable(items).map((i) => i.id)).toEqual(["keroseneMulti", "vise"])
    expect(defaultPicked(items)).toEqual(["keroseneMulti"])
    expect(canPlay(null)).toBe(false)
    expect(canPlay({ items, blocked: false, ready: false })).toBe(false)
    expect(canPlay({ items: [], blocked: true, ready: true })).toBe(false)
    expect(canPlay({ items: [], blocked: false, ready: true })).toBe(true)
  })

  it("offers the port's mods per wish, the no-router-change and automatic ones first", () => {
    const view = mockOnline({ type: "online_view", repo: "larpcity/larp" }) as OnlineView
    const servers = pickFor(view, "servers").map((a) => a.id)
    expect(servers[0]).toBe("sixm")
    expect(servers).toContain("viMp")
    const reach = servers.map((id) => view.adapters.find((a) => a.id === id)!.reach)
    expect(reach.indexOf("port_forward")).toBeGreaterThan(reach.lastIndexOf("no_router_change"))
    expect(pickFor(view, "story").map((a) => a.id)).toEqual(["viceLink"])
    expect(pickFor(null, "lobby")).toEqual([])
  })

  it("walks the mock through host, join and end", () => {
    const hosted = mockOnline({ type: "online_host", repo: "larpcity/larp", adapter: "sixm" }) as OnlineView
    expect(hosted.session?.hosting).toBe(true)
    const again = mockOnline({ type: "online_view", repo: "larpcity/larp" }) as OnlineView
    expect(again.session?.invite).toMatch(/^DVRJ1\./)
    expect(again.session?.host_line).toMatch(/^join 127\.0\.0\.1:30120 [0-9a-f]{64}$/)
    expect(() => mockOnline({ type: "online_check", repo: "larpcity/larp", text: "hello" })).toThrow("online.invite.not_invite")
    const ended = mockOnline({ type: "online_end" }) as OnlineView
    expect(ended.session).toBeNull()
  })
})
