import { describe, expect, it } from "vitest"
import type { Snapshot } from "@/lib/types"
import { lastJob, repoOwner } from "./port-job"

const job = (generation: number, repo: string | null) => ({ generation, repo }) as Snapshot["job"]

describe("a port's last job", () => {
  it("is its own install when nothing else ran, so a failed install says why", () => {
    expect(lastJob({ repo: "a/b", build_job: job(3, "a/b") }, job(1, null))?.generation).toBe(3)
    expect(lastJob({ repo: "a/b", build_job: job(3, "a/b") }, job(5, "c/d"))?.generation).toBe(3)
  })
  it("is the newer of its install and its play", () => {
    expect(lastJob({ repo: "a/b", build_job: job(3, "a/b") }, job(5, "a/b"))?.generation).toBe(5)
    expect(lastJob({ repo: "a/b", build_job: job(7, "a/b") }, job(5, "a/b"))?.generation).toBe(7)
  })
  it("is nothing when another port ran", () => {
    expect(lastJob({ repo: "a/b", build_job: null }, job(5, "c/d"))).toBeNull()
  })
})

describe("a port's owner", () => {
  it("is the name before the project, also for a port listed by its link", () => {
    expect(repoOwner("skuza-oss/vodka")).toBe("skuza-oss")
    expect(repoOwner("https://git.gtahub.st/recklessfish/CNF-Larp")).toBe("recklessfish")
  })
})
