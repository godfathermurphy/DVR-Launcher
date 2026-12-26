import { renderToStaticMarkup } from "react-dom/server"
import { expect, it, vi } from "vitest"
import { LOCALES, setLocale, t } from "@/i18n"
import type { NvCacheView, NvPort } from "@/lib/types"
import { nvidiaPc, nvPlaces, settled, withPartners } from "./nv-dialog"
import { firstChoice } from "./place-picker"

vi.mock("@/lib/store", () => ({ run: vi.fn(), useStore: vi.fn() }))

const home = "C:\\Users\\player\\AppData\\Local\\NVIDIA\\DXCache"
const away = "F:\\DVR Launcher\\nvidia-cache\\0a1b2c3d"

const port = (repo: string, extra: Partial<NvPort> = {}): NvPort => ({ repo, label: repo.toUpperCase(), bytes: 100, home_bytes: 100, place: home, unplugged: false, running: false, shares: [], ...extra })

const view = (ports: NvPort[]): NvCacheView => ({
  home,
  suggested: "F:\\DVR Launcher",
  drives: [
    { root: "C:\\", name: null, free: 40e9, total: 900e9, media: "SSD", system: true, folder: "C:\\DVR Launcher" },
    { root: "F:\\", name: null, free: 300e9, total: 900e9, media: "SSD", system: false, folder: "F:\\DVR Launcher" },
  ],
  ports,
})

it("offers another drive first and NVIDIA's own folder on the way back", () => {
  const there = port("a")
  expect(firstChoice(nvPlaces(view([there]), [there]), true)).toBe("F:\\DVR Launcher")
  const moved = port("a", { place: away, home_bytes: 0 })
  expect(firstChoice(nvPlaces(view([moved]), [moved]), true)).toBe(home)
})

it("picks ports that share the same files together and skips empty ones", () => {
  const ports = [port("a", { shares: ["B"] }), port("b", { shares: ["A"] }), port("c"), port("d", { place: null, bytes: 0, home_bytes: 0 })]
  expect(withPartners(ports, ["a"])).toEqual(["a", "b"])
  expect(withPartners(ports, ["c", "d"])).toEqual(["c"])
})

it("has nothing to do only when every file is on the chosen drive", () => {
  expect(settled([port("a")], home, home)).toBe(true)
  expect(settled([port("a")], home, "F:\\DVR Launcher")).toBe(false)
  expect(settled([port("a", { place: away, home_bytes: 0 })], home, "F:\\DVR Launcher")).toBe(true)
  expect(settled([port("a", { place: away, home_bytes: 5 })], home, "F:\\DVR Launcher")).toBe(false)
})

it("is only for NVIDIA cards on Windows", () => {
  const pc = (platform: string, vendor: string) => nvidiaPc({ brand: { platform }, system: { gpus: [{ vendor }] } } as never)
  expect(pc("windows", "NVIDIA")).toBe(true)
  expect(pc("windows", "AMD")).toBe(false)
  expect(pc("linux", "NVIDIA")).toBe(false)
})

it("has its texts in every language", () => {
  for (const locale of LOCALES) {
    setLocale(locale)
    expect(renderToStaticMarkup(<p>{t("dvr.nvCache.row", { size: "6 GB", drive: "C:" })}</p>)).toContain("6 GB")
  }
})
