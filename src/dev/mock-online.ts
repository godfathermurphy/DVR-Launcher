import type { Action, OnlineAdapter, OnlineBadge, OnlineReady, OnlineSession, OnlineView, PublicServers } from "@/lib/types"
import { HOST_CARS } from "./mock-cars"

const ADAPTERS: OnlineAdapter[] = [
  { id: "sixm", name: "FasterMP", story: false, wants: ["servers"], host: "sixm_server", auto_join: "launch_file", automatic: true, reach: "no_router_change", host_port: 30120, verified: ["larp", "vodka"], warning: "", link: false, paste: "console", max_players: 64, in_catalog: true },
  { id: "viceLink", name: "Vice Link", story: true, wants: ["story", "servers"], host: "in_game_log", auto_join: "none", automatic: false, reach: "no_router_change", host_port: 27460, verified: ["larp", "vodka"], warning: "", link: false, paste: "join_by_link", max_players: 6, in_catalog: true },
  { id: "keroseneMulti", name: "Kerosene Multi", story: false, wants: ["lobby"], host: "in_game_status", auto_join: "settings_file", automatic: true, reach: "no_router_change", host_port: 0, verified: ["victory"], warning: "", link: false, paste: "addon_page", max_players: 8, in_catalog: true },
  { id: "americasM", name: "AmericasM", story: false, wants: ["servers"], host: "own_server", auto_join: "env", automatic: true, reach: "port_forward", host_port: 30120, verified: ["larp", "vodka"], warning: "", link: true, paste: "mod_launcher", max_players: 64, in_catalog: false },
  { id: "viMp", name: "VI:MP", story: false, wants: ["servers"], host: "own_server", auto_join: "mod_link", automatic: false, reach: "port_forward", host_port: 7788, verified: ["larp"], warning: "removes_others", link: true, paste: "mod_launcher", max_players: 32, in_catalog: false },
  { id: "revivedMp", name: "ReVIvedMP", story: false, wants: ["servers"], host: "own_server", auto_join: "mod_link", automatic: false, reach: "port_forward", host_port: 7777, verified: ["larp", "vodka"], warning: "", link: true, paste: "mod_launcher", max_players: 48, in_catalog: false },
]

const LISTED = [
  { name: "Sawgrass", why: "closed" },
  { name: "Brokestar", why: "own_runner" },
  { name: "PlaySixM", why: "closed" },
  { name: "Scarlett Server", why: "server_mods" },
  { name: "GotTwoApples", why: "replaced" },
  { name: "4 Players Co-op", why: "local" },
  { name: "Couch Co-op", why: "local" },
]

const INVITE = "DVRJ1.AQEBA3AxMQdwMTEuMTk5AhRzaXhtMGExYjJjM2Q0ZTVm.mockck"

const online: { session: OnlineSession | null; installed: string[]; fixed: boolean } = { session: null, installed: ["sixm", "vise"], fixed: false }

export function mockServers(): PublicServers {
  const name = ["Night City RP | 24/7 | Jobs", "Freeroam Stable #1", "Vice Story Nights", "Coffee & Cars", "Beach Racers EU"]
  return {
    failed: [],
    servers: Array.from({ length: 60 }, (_, i) => ({ adapter: i % 3 ? "sixm" : "viMp", name: `${name[i % 5]}${i > 4 ? ` ${i}` : ""}`, players: Math.max(0, 48 - i), max: 64, kind: i % 5 === 2 ? "story" as const : i % 5 === 1 ? "free" as const : "any" as const, locked: i % 9 === 3, official: i === 0, version: i % 3 ? "p11" : "0.3.8", text: `${INVITE}${i}` })),
  }
}

function adapter(id: string) {
  return ADAPTERS.find((a) => a.id === id) ?? ADAPTERS[0]
}

function session(repo: string, id: string, hosting: boolean): OnlineSession {
  const a = adapter(id)
  return {
    id: "a1b2c3d4",
    repo,
    hosting,
    adapter: a,
    invite: hosting ? null : INVITE,
    line: hosting ? null : id === "keroseneMulti" ? "ABC234" : id === "viceLink" ? "https://ready-apple.trycloudflare.com" : "connect sixm-0a1b-2c3d-4e5f",
    password: null,
    auto: !hosting && a.automatic,
    host_line: null,
    server: hosting && a.host === "sixm_server" ? { phase: "fetching", fingerprint: "", code: "", port: 0, players: [], build: "", error: "", done: 0, total: 0 } : null,
    players: [],
    count: 0,
    connected: false,
    armed: false,
    playing: false,
    game_over: false,
    note: null,
    switched: [],
    base: { version: "p11.199", protocol: "p11", game: "1.0.2.1", family: "larp", host: "Pilot", mods: 2, cars: hosting ? 1 : HOST_CARS.length },
    discord: { listening: true, fits: true },
  }
}

function tick() {
  const s = online.session
  if (!s?.hosting) return
  if (s.server && s.server.phase === "fetching") {
    s.server = { ...s.server, phase: "running", fingerprint: "ab".repeat(32), code: "sixm-0a1b-2c3d-4e5f", port: 30120, build: "p11.199", players: ["Pilot"] }
    s.host_line = `join 127.0.0.1:30120 ${"ab".repeat(32)}`
    s.line = "connect sixm-0a1b-2c3d-4e5f"
    s.players = ["Pilot"]
    s.count = 1
  }
  if (!s.invite) s.invite = INVITE
}

function view(repo?: string | null): OnlineView {
  tick()
  return {
    session: online.session,
    last: null,
    discord_join: false,
    requests: [],
    newest: null,
    adapters: ADAPTERS,
    listed_only: LISTED,
    port: repo
      ? {
          repo,
          moddable: true,
          family: "larp",
          game: "1.0.2.1",
          installed: online.installed.map((id) => ({ id, version: id === "sixm" ? "p11.199" : "1.0.0", off: false })),
          wants: [
            { want: "story", adapters: [{ id: "viceLink", installed: online.installed.includes("viceLink"), in_catalog: true }] },
            { want: "servers", adapters: ["sixm", "viceLink", "americasM", "viMp", "revivedMp"].map((id) => ({ id, installed: online.installed.includes(id), in_catalog: adapter(id).in_catalog })) },
            { want: "lobby", adapters: [{ id: "keroseneMulti", installed: online.installed.includes("keroseneMulti"), in_catalog: true }] },
          ],
        }
      : undefined,
  }
}

function ready(): OnlineReady {
  if (online.fixed) return { items: [{ id: "keroseneMulti", what: "unverified", mine: "", theirs: "", required: false, blocks: false, fix: null }], blocked: false, ready: true, cars: HOST_CARS }
  return {
    items: [
      { id: "sixm", what: "other_online", mine: "", theirs: "", required: false, blocks: false, fix: null },
      { id: "keroseneMulti", what: "unverified", mine: "", theirs: "", required: false, blocks: false, fix: null },
      { id: "keroseneMulti", what: "missing", mine: "", theirs: "1.2.0", required: true, blocks: false, fix: "install", job: { state: "none", error: null, done: null, total: null } },
      { id: "vise", what: "older", mine: "0.6.1", theirs: "0.6.2", required: false, blocks: false, fix: "update", job: { state: "none", error: null, done: null, total: null } },
    ],
    blocked: false,
    ready: false,
    cars: HOST_CARS,
  }
}

export function mockOnlineBadge(): OnlineBadge {
  const s = online.session
  return { session: s ? { repo: s.repo, mod: s.adapter.id, hosting: s.hosting, count: s.count, ready: !!s.invite } : null, discord_join: false, requests: 0, last: null, newest: null }
}

export function mockOnline(a: Action): unknown {
  switch (a.type) {
    case "online_view":
      return view(a.repo)
    case "online_host":
      online.session = session(a.repo, a.adapter, true)
      return view(a.repo)
    case "online_check":
      if (!a.text.includes("DVRJ1.") && !/sixm-|trycloudflare|^\s*[A-Za-z0-9]{6}\s*$/.test(a.text)) throw new Error("online.invite.not_invite")
      return {
        invite: { adapter: "keroseneMulti", name: "Kerosene Multi", protocol: "", version: "1.2.0", line: "ABC234", password: null, auto: true, game: "1.0.2.1", family: "victory", host: "Pilot", mods: [{ id: "vise", version: "0.6.2" }], skipped: [] },
        ready: ready(),
        cars: HOST_CARS,
      }
    case "online_join":
      online.session = session(a.repo, "keroseneMulti", false)
      return view(a.repo)
    case "online_get":
      if (!online.installed.includes(a.id)) online.installed.push(a.id)
      return { installed: true }
    case "online_ready":
      return ready()
    case "online_fix":
      online.fixed = true
      return { failed: [] }
    case "online_arm":
      if (online.session) online.session.armed = true
      return view(online.session?.repo)
    case "online_end":
      online.session = null
      online.fixed = false
      return view()
    case "online_password":
    case "online_link":
      return view(online.session?.repo)
    case "online_discord_take":
      return { secret: null }
    case "online_known_good":
    case "online_newest":
      return { port_job: false }
    default:
      return null
  }
}
