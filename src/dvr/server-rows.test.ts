import { describe, expect, it } from "vitest"
import type { OnlineAdapter, PublicServer } from "@/lib/types"
import { reachable, shownServers } from "./server-rows"

const row = (adapter: string, name: string): PublicServer => ({ adapter, name, players: 1, max: 2, kind: "any", locked: false, official: false, version: "", text: name })
const servers = [row("sixm", "Night City RP"), row("viMp", "Night Drive"), row("viMp", "Beach")]
const adapters = [{ id: "sixm", in_catalog: true }, { id: "viMp", in_catalog: false }] as OnlineAdapter[]
const port = (ids: string[]) => ({ installed: ids.map((id) => ({ id, version: "1", off: false })) }) as never

describe("public servers", () => {
  it("counts the servers of a mod that is not on the port instead of offering them", () => {
    const without = reachable(servers, { adapters, port: port([]) })
    expect(without.open.map((s) => s.name)).toEqual(["Night Drive", "Beach"])
    expect(without.missing).toEqual([{ id: "sixm", count: 1 }])
    expect(reachable(servers, { adapters, port: port(["sixm"]) }).open).toHaveLength(3)
  })
  it("finds by every word and by mod", () => {
    expect(shownServers(servers, "night  rp", "all").map((s) => s.name)).toEqual(["Night City RP"])
    expect(shownServers(servers, "", "viMp")).toHaveLength(2)
  })
})
