import { beforeAll, describe, expect, it } from "vitest"
import { setLocale } from "@/i18n"
import type { BoardRow, Leaderboard, Project, SystemInfo } from "@/lib/types"
import { welcomePicks } from "./welcome-picks"

beforeAll(() => setLocale("en"))

const pc: SystemInfo = { gpus: [{ name: "NVIDIA GeForce RTX 5050", vendor: "NVIDIA", vram_gb: 8 }], ram_gb: 32, cpu: "CPU", cpu_cores: 20 }

function project(repo: string, over: Partial<Project> = {}): Project {
  return {
    name: repo.split("/")[1],
    repo,
    owner: null,
    gpu: ["NVIDIA"],
    fps: null,
    personal_fps: null,
    playtime: null,
    build_job: null,
    render: null,
    verified: false,
    summary: "",
    highlights: [],
    blockers: [],
    branch: null,
    branch_chosen: false,
    advice: [],
    listing: { id: null, url: null, activity: null, nuked: null, mirror: null, tier: null, stars: null, commits7d: null },
    reported: { ram_gb: null, vram_gb: null, commit_gb: null },
    commit_short: null,
    custom: false,
    kind: "git",
    binary: null,
    web_url: null,
    installed: false,
    checking: false,
    ...over,
  } as Project
}

function row(repo: string, over: Partial<BoardRow> = {}): BoardRow {
  return {
    repo,
    name: repo,
    percent: 50,
    score: 10,
    pcs: 0,
    hours: 0,
    fps: null,
    fps_yours: null,
    crashes_per_hour: null,
    lab: null,
    works: null,
    verified: false,
    stars: null,
    downloads: null,
    story: null,
    taken_down: false,
    made_for: ["NVIDIA"],
    fits: true,
    installed: false,
    notes: [],
    ...over,
  }
}

const board = (rows: BoardRow[]): Leaderboard => ({ yours: { vendor: "NVIDIA", rows }, boards: [], tier: null, card: null, generated: null, fetching: false })

describe("welcomePicks", () => {
  it("follows the leaderboard for this PC, not the stars", () => {
    const projects = [
      project("a/famous", { listing: { id: null, url: null, activity: null, nuked: null, mirror: null, tier: null, stars: 9000, commits7d: null } }),
      project("b/first"),
      project("c/second"),
    ]
    const picks = welcomePicks(projects, board([row("b/first", { fps_yours: 61 }), row("c/second", { fps: 40 }), row("a/famous")]), pc)
    expect(picks.map((p) => p.project.repo)).toEqual(["b/first", "c/second", "a/famous"])
    expect(picks[0].rank).toBe(0)
    expect(picks[0].fps).toBe(61)
    expect(picks[0].fpsYours).toBe(true)
    expect(picks[1].fpsYours).toBe(false)
  })

  it("leaves out ports for another card, taken down ones and ones that need more memory than the PC has", () => {
    const projects = [
      project("amd/only", { gpu: ["AMD"] }),
      project("gone/port"),
      project("big/port", { reported: { ram_gb: null, vram_gb: 16, commit_gb: null } }),
      project("ok/one"),
      project("ok/two"),
      project("ok/three"),
    ]
    const rows = [row("amd/only", { fits: false }), row("gone/port", { taken_down: true }), row("big/port"), row("ok/one"), row("ok/two"), row("ok/three")]
    const picks = welcomePicks(projects, board(rows), pc).map((p) => p.project.repo)
    expect(picks).toEqual(["ok/one", "ok/two", "ok/three"])
  })

  it("still offers a port when the leaderboard has not loaded", () => {
    const picks = welcomePicks([project("x/one"), project("amd/only", { gpu: ["AMD"] })], null, pc)
    expect(picks.map((p) => p.project.repo)).toEqual(["x/one"])
    expect(picks[0].rank).toBeNull()
  })
})
