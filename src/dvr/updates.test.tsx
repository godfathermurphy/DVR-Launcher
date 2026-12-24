import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { LOCALES, setLocale, t } from "@/i18n"
import type { DvrModUpdate, Project, ProjectVersions } from "@/lib/types"

const state = vi.hoisted(() => ({ snap: null as unknown }))
const run = vi.hoisted(() => vi.fn())
const act = vi.hoisted(() => vi.fn(() => Promise.resolve(null)))
vi.mock("@/lib/store", () => ({
  useStore: Object.assign((select: (s: typeof state) => unknown) => select(state), { getState: () => state }),
  run,
  scheduleRefresh: vi.fn(),
  allProjects: (snap: { items: unknown[] }) => snap.items,
  useAlias: vi.fn(),
  useJob: vi.fn(),
  useSelected: vi.fn(),
}))
vi.mock("@/lib/api", () => ({ act, pickFolder: vi.fn(), inTauri: false, openLink: vi.fn() }))
const kept = vi.hoisted(() => new Map<string, string>())
vi.stubGlobal("localStorage", { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v) })

const { BellList, newerThan, untold } = await import("./updates")
const { modName, updateMod } = await import("./mods")

const markup = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#x27;")
const port = (change: Partial<Project>) => ({ repo: "skuza-oss/vodka", name: "Vodka", installed: true, update: null, test: null, release: { tag: "v0.8.1", asset: "vodka-win64.zip", kind: "zip" }, ...change }) as Project
const mod = (change: Partial<DvrModUpdate>): DvrModUpdate => ({ repo: "skuza-oss/vodka", port: "Vodka", id: "worldsmith", key: "", tag: "v1.4.0", latest: "v1.5.0", notes: "", date: null, ...change }) as DvrModUpdate
const list = (ports: Project[], tests: Project[], mods: DvrModUpdate[]) => renderToStaticMarkup(<BellList ports={ports} tests={tests} mods={mods} onPort={vi.fn()} onMod={vi.fn()} />)

beforeEach(() => {
  kept.clear()
  run.mockClear()
  act.mockClear()
})
afterEach(() => setLocale("en"))

it.each(LOCALES)("lists port updates, test versions and mod updates apart, in %s", (locale) => {
  setLocale(locale)
  const html = list([port({ update: "v0.9.0" })], [port({ repo: "a/b", name: "Other", test: "v1.1.0-rc.2" })], [mod({}), mod({ id: "dvrArabic", tag: "arabic-2", latest: "arabic-3" })])
  expect(html).toContain(markup(t("dvr.update.ports")))
  expect(html).toContain(markup(t("dvr.update.mods")))
  expect(html).toContain("v0.9.0")
  expect(html).toContain(markup(t("dvr.update.test")))
  expect(html).toContain("v1.1.0-rc.2")
  expect(html).toContain("v1.4.0 → v1.5.0")
  expect(html).toContain("arabic-2 → arabic-3")
  expect(html).toContain(markup(t("dvr.translation.title")))
  expect(list([], [], [])).toContain(markup(t("dvr.update.none")))
})

it("names a mod by its own name, and a library mod by its project", () => {
  expect(modName(t as never, "worldsmith", "x/y")).toBe(t("dvr.modsHub.names.worldsmith"))
  expect(modName(t as never, "lib-github-com-alexr03-x3vice", "github.com/alexr03/x3vice")).toBe("x3vice")
})

it("updates each kind of mod through its own install", () => {
  updateMod(mod({}))
  expect(run).toHaveBeenLastCalledWith({ type: "dvr_mod_run", id: "worldsmith", repo: "skuza-oss/vodka" })
  updateMod(mod({ id: "lib-github-com-a-b", key: "github.com/a/b" }))
  expect(run).toHaveBeenLastCalledWith({ type: "dvr_lib_run", repo: "skuza-oss/vodka", source: "https://github.com/a/b", step: "install" })
  updateMod(mod({ id: "dvrArabic" }))
  expect(act).toHaveBeenLastCalledWith({ type: "dvr_translation_install", repo: "skuza-oss/vodka" })
})

it("tells each version once", () => {
  expect(untold(["worldsmith@v1.5.0", "x@v2"])).toEqual(["worldsmith@v1.5.0", "x@v2"])
  expect(untold(["worldsmith@v1.5.0", "x@v3"])).toEqual(["x@v3"])
  kept.set("dvrlauncher.updateTold", "broken")
  expect(untold(["x@v3"])).toEqual(["x@v3"])
})

it("shows only finished versions to someone on a finished one, and the test ones when they opened a test version", () => {
  const versions = [
    { id: "release:v0.9.0-rc.4", tag: "v0.9.0-rc.4", prerelease: true },
    { id: "release:v0.8.2", tag: "v0.8.2", prerelease: false },
    { id: "release:v0.8.2-rc.1", tag: "v0.8.2-rc.1", prerelease: true },
    { id: "release:v0.8.1", tag: "v0.8.1", prerelease: false },
  ] as ProjectVersions["versions"]
  const tags = (built: string, target: string) => newerThan(versions, built, target).map((v) => v.tag)
  expect(tags("v0.8.1", "v0.8.2")).toEqual(["v0.8.2"])
  expect(tags("v0.8.2", "v0.9.0-rc.4")).toEqual(["v0.9.0-rc.4"])
  expect(tags("0.8.1", "v0.8.2")).toEqual(["v0.8.2"])
})
