import type { DvrLibMod, DvrLibStep, DvrOwnMod, DvrOwnReview, DvrOwnState, DvrOwnView } from "@/lib/types"

const params = new URLSearchParams(typeof location === "undefined" ? "" : location.search)
const mode = params.get("own")

const hash = (seed: string) => seed.repeat(64).slice(0, 64)

const FILES: DvrOwnReview = {
  id: "own-local-police",
  name: "Police",
  link: null,
  tag: "1.2",
  version: "1.2",
  kind: "vise",
  check: null,
  files: [
    { to: "vise", rel: "plugins/Police.asi", size: 482_304, sha256: hash("4f1c"), replaces: false, owner: null },
    { to: "vise", rel: "scripts/police.luau", size: 18_220, sha256: hash("9ab3"), replaces: false, owner: null },
    { to: "vise", rel: "scripts/police/cars.json", size: 2_048, sha256: hash("07e2"), replaces: true, owner: null },
  ],
  more: 0,
  refused: [{ name: "Police-1.2/install.bat", why: "script" }],
  left_out: 2,
  deps: [],
  updating: null,
  size: 502_572,
  notes: "",
  scan: true,
  scan_error: null,
}

const GITHUB: DvrOwnReview = {
  ...FILES,
  id: "own-gh-someone-street-races",
  name: "street-races",
  link: "https://github.com/someone/street-races",
  tag: "v0.4.1",
  version: "v0.4.1",
  kind: "native",
  check: "sums",
  files: [
    { to: "mods", rel: "StreetRaces.asi", size: 1_204_224, sha256: hash("c0d1"), replaces: false, owner: null },
    { to: "mods", rel: "StreetRaces/races.ini", size: 6_144, sha256: hash("5e7a"), replaces: false, owner: null },
    { to: "exe", rel: "winmm.dll", size: 98_304, sha256: hash("d00d"), replaces: true, owner: "mfgUnlocker" },
  ],
  refused: [{ name: "StreetRaces/Configurator.exe", why: "program" }],
  left_out: 1,
  size: 1_308_672,
  notes: "Faster lap timing and two new routes.",
}

function first(): DvrOwnState | null {
  if (mode === "files") return { state: "review", review: FILES }
  if (mode === "github") return { state: "review", review: GITHUB }
  if (mode === "failed") return { state: "failed", error: "programs", names: ["Trainer.exe", "Setup.msi"] }
  if (mode === "car")
    return {
      state: "car",
      car: {
        name: "Adder",
        models: [
          { name: "Adder/adder_hi.yft", kind: "yft", pictures: true },
          { name: "Adder/extra/adder_tuned.glb", kind: "glb", pictures: null },
        ],
        export: ["Adder/source/adder.blend"],
      },
    }
  if (mode === "unknown")
    return {
      state: "unknown",
      unknown: {
        name: "notes",
        files: [{ name: "notes.ini", size: 214 }],
        more: 0,
        refused: [],
        text_of: "notes.ini",
        text: "[Mystery]\r\nvalue=1\r\ncolour=warm\r\n",
      },
    }
  return null
}

const state = {
  own: first(),
  mods: (mode === "mine"
    ? [
        { id: "own-gh-someone-street-races", name: "street-races", link: "https://github.com/someone/street-races", kind: "native", version: "v0.4.1", added: 1_766_000_000 },
        { id: "own-local-police", name: "Police", link: null, kind: "vise", version: "1.2", added: 1_766_100_000 },
      ]
    : []) as DvrOwnMod[],
  off: new Set<string>(),
}

export function mockOwnView(): DvrOwnView {
  return {
    state: state.own,
    progress: state.own?.state === "running" ? { phase: "read", done: 2, total: 5, dep: null } : null,
    mods: state.mods,
    scan: true,
  }
}

export function mockOwnCheck(ask: { paths?: string[]; link?: string | null }, changed: () => void) {
  state.own = { state: "running" }
  setTimeout(() => {
    const link = ask.link?.trim() ?? ""
    const programs = (ask.paths ?? []).filter((p) => /\.(exe|msi|bat|cmd|ps1|vbs|scr)$/i.test(p))
    if (link && !/github\.com\/[\w.-]+\/[\w.-]+/i.test(link)) state.own = { state: "failed", error: "notlink", names: [] }
    else if (programs.length > 0) state.own = { state: "failed", error: "programs", names: programs }
    else state.own = { state: "review", review: link ? GITHUB : FILES }
    changed()
  }, 900)
}

export function mockOwnInstall(changed: () => void) {
  const review = state.own?.state === "review" ? state.own.review : null
  if (!review) throw new Error("waiting")
  state.own = { state: "running" }
  setTimeout(() => {
    state.own = { state: "done", id: review.id, name: review.name }
    state.mods = [...state.mods.filter((m) => m.id !== review.id), { id: review.id, name: review.name, link: review.link, kind: review.kind, version: review.version, added: Math.floor(Date.now() / 1000) }]
    changed()
  }, 1200)
}

export function mockOwnCancel() {
  if (state.own?.state !== "running") state.own = null
}

export function mockOwnRun(id: string, step: DvrLibStep) {
  if (step === "remove") state.mods = state.mods.filter((m) => m.id !== id)
  else if (step === "off") state.off.add(id)
  else if (step === "on") state.off.delete(id)
}

export function mockOwnLib(): DvrLibMod[] {
  return state.mods.map((m) => ({
    id: m.id,
    key: m.link?.replace(/^https:\/\//, "") ?? "",
    installed: { id: m.id, tag: m.version ?? "1", sha256: hash("ab"), verified: !!m.link, family: "larp", files: [], tool: null, off: state.off.has(m.id), by: null, version: null, kind: "files" },
    job: null,
    progress: null,
    note: null,
    previous: m.link ? "v0.4.0" : null,
    update: null,
    switchable: true,
  }))
}
