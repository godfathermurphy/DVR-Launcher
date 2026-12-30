import { renderToStaticMarkup } from "react-dom/server"
import { expect, it } from "vitest"
import { shareOf, Slider } from "./slider"

const vars = (html: string) => Object.fromEntries([...html.matchAll(/(--[a-z]+):([\d.]+)/g)].map((m) => [m[1], Number(m[2])]))
const draw = (value: number, min: number, max: number, more: { origin?: number; mark?: number } = {}) => vars(renderToStaticMarkup(<Slider value={value} min={min} max={max} onChange={() => {}} {...more} />))

it("puts the blade where the value is and ends the fill there", () => {
  expect(draw(20, 20, 60)).toMatchObject({ "--at": 0, "--from": 0, "--long": 0 })
  expect(draw(40, 20, 60)).toMatchObject({ "--at": 0.5, "--from": 0, "--long": 0.5 })
  expect(draw(60, 20, 60)).toMatchObject({ "--at": 1, "--from": 0, "--long": 1 })
  expect(draw(25, 20, 60, { mark: 25 })["--mark"]).toBe(0.125)
})

it("fills from zero when the range has a minus side", () => {
  expect(draw(-0.5, -1, 1, { origin: 0 })).toMatchObject({ "--at": 0.25, "--from": 0.25, "--long": 0.25 })
  expect(draw(0.5, -1, 1, { origin: 0 })).toMatchObject({ "--at": 0.75, "--from": 0.5, "--long": 0.25 })
  expect(draw(0, -1, 1, { origin: 0 })["--long"]).toBe(0)
})

it("never leaves the rail", () => {
  expect(shareOf(500, 0, 100)).toBe(1)
  expect(shareOf(-5, 0, 100)).toBe(0)
  expect(shareOf(3, 3, 3)).toBe(0)
})
