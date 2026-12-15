import { expect, it } from "vitest"
import { fromSlider, MAX_SENSITIVITY, MIN_SENSITIVITY, sensitivityText, SLIDER_STEPS, toSlider } from "./controls"

it("keeps every slider position inside what the ports accept", () => {
  let last = 0
  for (let step = 0; step <= SLIDER_STEPS; step++) {
    const value = fromSlider(step)
    expect(value).toBeGreaterThanOrEqual(MIN_SENSITIVITY)
    expect(value).toBeLessThanOrEqual(MAX_SENSITIVITY)
    expect(value).toBeGreaterThanOrEqual(last)
    last = value
  }
  expect(fromSlider(-5)).toBe(MIN_SENSITIVITY)
  expect(fromSlider(SLIDER_STEPS + 5)).toBe(MAX_SENSITIVITY)
})

it("lands on the port's own speed and comes back near any value", () => {
  expect(fromSlider(toSlider(1))).toBe(1)
  for (const value of [0.1, 0.25, 0.44, 0.5, 1.5, 2, 5]) {
    const back = fromSlider(toSlider(value))
    expect(Math.abs(back - value) / value).toBeLessThan(0.03)
  }
  expect(toSlider(0)).toBe(0)
  expect(toSlider(50)).toBe(SLIDER_STEPS)
  expect(toSlider(Number.NaN)).toBe(toSlider(1))
})

it("shows two decimals", () => {
  expect(sensitivityText(1)).toBe("1.00")
  expect(sensitivityText(0.445)).toBe("0.45")
})
