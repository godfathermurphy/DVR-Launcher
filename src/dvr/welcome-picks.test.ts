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
  const names = (picks: ReturnType<typeof welcomePicks>) => picks.map((p) => p.project.repo)

  it("names only ports with solid numbers from cards like this one, in the board's order", () => {
    const projects = [project("a/famous", { listing: { id: null, url: null, activity: null, nuked: null, mirror: null, tier: null, stars: 9000, commits7d: null } }), project("b/first"), project("c/second")]
    const rows = [row("a/famous"), row("b/first", { proven: true, pcs: 465, fps: 30 }), row("c/second", { proven: true, pcs: 33 })]
    const picks = welcomePicks(projects, board(rows), pc)
    expect(names(picks)).toEqual(["b/first", "c/second"])
    expect(picks[0].row.pcs).toBe(465)
  })

  it("leaves out taken down ports and ones that need more memory than the PC has", () => {
    const projects = [
      project("gone/port", { listing: { id: null, url: null, activity: null, nuked: "gone", mirror: null, tier: null, stars: null, commits7d: null } }),
      project("big/port", { reported: { ram_gb: null, vram_gb: 16, commit_gb: null } }),
      project("ok/one"),
    ]
    const rows = ["gone/port", "big/port", "ok/one", "not/listed"].map((repo) => row(repo, { proven: true }))
    expect(names(welcomePicks(projects, board(rows), pc))).toEqual(["ok/one"])
  })

  it("names nothing while the numbers have not loaded", () => {
    expect(welcomePicks([project("x/one")], null, pc)).toEqual([])
  })
})
