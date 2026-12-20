import { drawsInMenu } from "@/dvr/car-names"
import type { DvrCarNote, DvrCarsView, DvrHostCar } from "@/lib/types"

const params = new URLSearchParams(typeof location === "undefined" ? "" : location.search)
const HURACAN = "https://www.gta5-mods.com/vehicles/lamborghini-huracan-sto-add-on"

const names = new Map<string, { name: string; latin: string; link: string }>(params.get("cars") === "new" ? [] : [["meritlx", { name: "لمبرقيني هوراكان STO", latin: "", link: HURACAN }]])
const back = new Set<string>()

export const HOST_CARS: DvrHostCar[] = [
  { car: "meritlx", name: "Lamborghini Huracán STO", latin: "", link: HURACAN, state: "here", mine: "" },
  { car: "comet", name: "Porsche 911 GT3 RS", latin: "", link: "https://www.gta5-mods.com/vehicles/porsche-911-gt3-rs-2023", state: "missing", mine: "" },
  { car: "dominator", name: "Ford Mustang Dark Horse", latin: "", link: "https://www.gta5-mods.com/vehicles/ford-mustang-dark-horse", state: "other", mine: "Dodge Challenger" },
  { car: "banshee", name: "Nissan GT-R", latin: "", link: "", state: "missing", mine: "" },
]

export function mockCars(): DvrCarsView {
  const list = [
    { car: "meritlx", files: 3, size: 41_943_040, pictures: true, inside: false },
    { car: "comet", files: 3, size: 28_311_552, pictures: false, inside: false },
  ].filter((c) => !back.has(c.car))
  const menu = params.get("vicemenu") === "0" ? { hook: false, menu: false, installed: false } : { hook: true, menu: true, installed: names.size > 0 }
  return {
    cars: list.map((c) => {
      const named = names.get(c.car)
      const name = named?.name ?? ""
      const latin = named?.latin ?? ""
      const draws = drawsInMenu(name)
      const friend = !named && c.car === "comet" && params.get("cars") === "friend"
      return { ...c, name, latin, link: named?.link ?? "", fresh: !named, draws, shown: name && draws ? name : latin || c.car, suggest: friend ? { name: "Porsche 911 GT3 RS", latin: "", link: HOST_CARS[1].link, size: 0 } : null }
    }),
    inside: [],
    running: params.get("larp") === "running",
    menu,
    opens: "NEXT",
  }
}

export function mockCarName(car: string, name: string, latin: string, link: string): DvrCarsView {
  if (!name.trim()) throw new Error("badname")
  names.set(car, { name, latin, link })
  return mockCars()
}

export function mockCarRestore(car: string): DvrCarsView {
  back.add(car)
  names.delete(car)
  return mockCars()
}

export function mockCarNotes(): DvrCarNote[] {
  return [...names.entries()].filter(([car]) => !back.has(car)).map(([car, n]) => ({ car, ...n }))
}
