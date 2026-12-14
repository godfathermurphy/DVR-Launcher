import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { draftQueue } from "./hooks"

describe("draftQueue", () => {
  beforeEach(() => {
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it("saves the last typed text after the pause", () => {
    const saved: string[] = []
    const queue = draftQueue(() => (v) => saved.push(v))
    queue.change("a", 400)
    queue.change("ab", 400)
    expect(queue.typing()).toBe(true)
    vi.advanceTimersByTime(399)
    expect(saved).toEqual([])
    vi.advanceTimersByTime(1)
    expect(saved).toEqual(["ab"])
    expect(queue.typing()).toBe(false)
  })

  it("saves text still waiting when the field goes away", () => {
    const saved: string[] = []
    const queue = draftQueue(() => (v) => saved.push(v))
    queue.change("LARP_RT=off", 400)
    queue.flush()
    expect(saved).toEqual(["LARP_RT=off"])
    vi.advanceTimersByTime(1000)
    queue.flush()
    expect(saved).toEqual(["LARP_RT=off"])
  })

  it("saves nothing when nothing was typed", () => {
    const saved: string[] = []
    const queue = draftQueue(() => (v) => saved.push(v))
    queue.flush()
    expect(saved).toEqual([])
  })
})
