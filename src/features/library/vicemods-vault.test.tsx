import { renderToStaticMarkup } from "react-dom/server"
import { afterEach, expect, it, vi } from "vitest"
import { formatBytes, LOCALES, setLocale, t } from "@/i18n"
import type { ViceModsVault, ViceModsView } from "@/lib/types"
import type { ViceMods } from "./vicemods"
import { SignInStore, VaultLine, vaultState } from "./vicemods-vault"

vi.mock("@/lib/store", () => ({ run: vi.fn(), useStore: vi.fn(), allProjects: vi.fn(() => []), useAlias: vi.fn() }))

const full: ViceModsVault = { refused: 8, old: 240, bytes: 389_346 }
const saves: ViceModsVault = { refused: null, old: 0, bytes: 0 }
const empty: ViceModsVault = { refused: 8, old: 0, bytes: 0 }

const markup = (text: string) => text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#x27;")
const shown = (error: number | null, vault: ViceModsVault | null) =>
  renderToStaticMarkup(<SignInStore view={{ sign_in_store_error: error, vault } as ViceModsView} vice={{ ask: vi.fn() } as unknown as ViceMods} />)

afterEach(() => setLocale("en"))

it("offers to free the vault only while it refuses and holds old tokens", () => {
  const free = markup(t("library.mods.vault.free"))
  const open = markup(t("library.mods.vault.open"))
  expect(shown(8, full)).toContain(free)
  expect(shown(8, full)).not.toContain(open)
  expect(shown(8, { ...full, refused: null })).not.toContain(free)
  expect(shown(8, empty)).not.toContain(free)
  expect(shown(8, empty)).toContain(open)
  expect(shown(8, null)).not.toContain(free)
  expect(shown(null, null)).toBe("")
})

it("says the vault saves again instead of the old error in the log", () => {
  const text = shown(8, saves)
  expect(text).toContain(markup(t("library.mods.vault.saves")))
  expect(text).toContain('role="status"')
  expect(text).not.toContain("<button")
})

it("tells what freeing the vault really did", () => {
  expect(vaultState(8, saves, { removed: 240, kept: 0, vault: saves })).toEqual({ kind: "freed", removed: 240 })
  expect(vaultState(8, saves, { removed: 0, kept: 0, vault: saves })).toEqual({ kind: "saves" })
  expect(vaultState(8, empty, { removed: 240, kept: 0, vault: empty })).toEqual({ kind: "still", code: 8, removed: 240, kept: 0 })
  expect(vaultState(8, { ...full, old: 3 }, { removed: 237, kept: 3, vault: full })).toEqual({ kind: "still", code: 8, removed: 237, kept: 3 })
  expect(vaultState(8, empty, { removed: 0, kept: 0, vault: empty })).toEqual({ kind: "refused", code: 8 })
  expect(vaultState(5, null, null)).toEqual({ kind: "refused", code: 5 })
  const still = renderToStaticMarkup(<VaultLine state={{ kind: "still", code: 8, removed: 237, kept: 3 }} />)
  expect(still).toContain("237")
  expect(still).toContain(markup(t("library.mods.vault.kept", { count: 3 })))
})

it.each(LOCALES)("names the count and size before anything is deleted, in %s", (locale) => {
  setLocale(locale)
  const count = t("library.mods.vault.title", { count: 240 }).match(/\d+|[\u06F0-\u06F9\u0660-\u0669]+/)?.[0]
  expect(count).toBeTruthy()
  const size = markup(formatBytes(389_346)).replace(/ /g, "\u00a0")
  const text = shown(8, full)
  expect(text).toContain(count)
  expect(text).toContain(size)
  for (const one of [1, 2, 5, 11, 240]) expect(t("library.mods.vault.freed", { count: one })).not.toMatch(/[{}]/)
})
