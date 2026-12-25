import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { LOCALES, setLocale, t } from "@/i18n"
import type { DriveView, PlacesView } from "@/lib/types"

const state = vi.hoisted(() => ({ screenshot: false }))
vi.mock("@/lib/store", () => ({ useStore: (select: (s: typeof state) => unknown) => select(state), run: vi.fn() }))
vi.mock("@/lib/api", () => ({ pickFolder: vi.fn() }))

const { PlacePicker, driveOf, firstChoice, folderIn, folderOn } = await import("./place-picker")

const main = "C:\\Users\\player\\AppData\\Local\\DVR Launcher"
const drive = (letter: string, free: number, change: Partial<DriveView> = {}): DriveView => ({
  root: `${letter}:\\`,
  name: null,
  free: free * 1e9,
  total: 1000e9,
  media: "SSD",
  system: false,
  folder: `${letter}:\\DVR Launcher`,
  ...change,
})
const view = (change: Partial<PlacesView> = {}): PlacesView => ({
  drives: [drive("C", 45, { system: true, name: "Windows" }), drive("D", 900, { media: "HDD" }), drive("F", 456)],
  current: main,
  main,
  suggested: "F:\\DVR Launcher",
  installed: false,
  ...change,
})

afterEach(() => {
  setLocale("en")
  state.screenshot = false
})

it("starts from the drive the launcher suggests on a first install", () => {
  expect(firstChoice(view(), false)).toBe("F:\\DVR Launcher")
})

it("offers the emptiest fast drive that is not the current one when moving", () => {
  expect(firstChoice(view({ installed: true, suggested: main }), true)).toBe("F:\\DVR Launcher")
  expect(firstChoice(view({ current: "F:\\DVR Launcher" }), true)).toBe(main)
  expect(firstChoice(view({ drives: [drive("C", 45, { system: true })] }), true)).toBeNull()
})

it("falls back to a hard disk when no fast drive has room", () => {
  const drives = [drive("C", 12, { system: true }), drive("D", 900, { media: "HDD" }), drive("F", 8)]
  expect(firstChoice(view({ drives }), true)).toBe("D:\\DVR Launcher")
})

it("adds the launcher's folder only once", () => {
  expect(folderIn("G:\\")).toBe("G:\\DVR Launcher")
  expect(folderIn("G:\\Games\\")).toBe("G:\\Games\\DVR Launcher")
  expect(folderIn("G:\\Games\\dvr launcher")).toBe("G:\\Games\\dvr launcher")
  expect(folderIn("/home/player/games")).toBe("/home/player/games/DVR Launcher")
})

it("keeps the main folder for the drive it is on", () => {
  const v = view()
  expect(folderOn(v, v.drives[0]!)).toBe(main)
  expect(folderOn(v, v.drives[2]!)).toBe("F:\\DVR Launcher")
  expect(driveOf(v.drives, "f:\\games\\DVR Launcher")).toBe(v.drives[2])
})

it("shows room, the drive's kind and a warning in every language", () => {
  for (const locale of LOCALES) {
    setLocale(locale)
    const html = renderToStaticMarkup(<PlacePicker view={view({ drives: [drive("C", 9, { system: true }), drive("F", 456)] })} place={main} onPlace={() => {}} />)
    expect(html).toContain(t("dvr.place.windows").replace(/'/g, "&#x27;"))
    expect(html).toContain(t("dvr.place.best").replace(/'/g, "&#x27;"))
    expect(html.match(/role="radio"/g)).toHaveLength(2)
    expect(html.match(/aria-checked="true"/g)).toHaveLength(1)
    expect(html).toContain(main)
  }
})

it("hides the folder while screenshot mode is on", () => {
  state.screenshot = true
  expect(renderToStaticMarkup(<PlacePicker view={view()} place={main} onPlace={() => {}} />)).not.toContain("player")
})
