import { describe, expect, it } from "vitest"
import ar from "./mods/ar.json"
import snapshot from "./mod-texts.snapshot.json"
import { fold, loadModTexts, localText, matchesTerms, modBlurb, modHaystack, modKeys, modText, modTextLocales, searchTerms, urlKey, plainMarks } from "./mod-texts"

const ARABIC = /[؀-ۿ]/
const withSummary = (mod: (typeof snapshot)[number], summary = "") => ({ ...mod, summary })

describe("mod texts", () => {
  it("has an Arabic text for every mod in the saved library snapshot", () => {
    expect(snapshot.length).toBeGreaterThanOrEqual(255)
    const missing = snapshot.filter((mod) => !ARABIC.test(localText(withSummary(mod), ar) ?? ""))
    expect(missing.map((mod) => mod.id)).toEqual([])
  })

  it("keeps no Arabic text that no mod of the snapshot uses", () => {
    const used = new Set(snapshot.flatMap((mod) => modKeys(withSummary(mod))))
    expect(Object.keys(ar).filter((key) => !used.has(key))).toEqual([])
  })

  it("falls back to the English summary when the language has no entry", () => {
    const mod = { id: "pw-not-listed", name: "Not Listed", summary: "English summary", repo: "https://github.com/someone/not-listed" }
    expect(modText(mod, ar)).toBe("English summary")
    expect(modText(mod, null)).toBe("English summary")
    expect(modText({ ...mod, id: "toString" }, ar)).toBe("English summary")
    expect(modBlurb(mod, ar, "ar")).toEqual({ text: "English summary", dir: "auto" })
  })

  it("finds the text by the repository when the id is new", () => {
    const mod = { id: "pw-renamed", name: "VI-Ultrawide", summary: "English", repo: "https://www.GitHub.com/Outcome/VI-Ultrawide.git/" }
    expect(modText(mod, ar)).toBe(ar["github.com/outcome/vi-ultrawide"])
  })

  it("builds the repository key the way the catalog does", () => {
    expect(urlKey("https://www.GitHub.com/Larbob1/Lards-Speedometer-.git/")).toBe("github.com/larbob1/lards-speedometer-")
    expect(urlKey(" http://gitlab.com/G/h// ")).toBe("gitlab.com/g/h")
    expect(urlKey("https://viper-mods.com/mods/fps-balance")).toBe("viper-mods.com/mods/fps-balance")
  })

  it("shows Arabic right to left with Latin names kept whole", () => {
    const mod = withSummary(snapshot.find((m) => m.keys[0] === "github.com/outcome/vi-ultrawide")!, "English")
    const blurb = modBlurb(mod, ar, "ar")
    expect(blurb.dir).toBe("rtl")
    expect(blurb.text).toContain("⁨dxgi.dll⁩")
    expect(modBlurb(mod, { [mod.id]: "Texte" }, "fr")).toEqual({ text: "Texte", dir: "ltr" })
  })

  it("loads a language by its file name, so a new language is one more file", async () => {
    expect(modTextLocales()).toContain("ar")
    expect(await loadModTexts("ar")).toEqual(ar)
    expect(await loadModTexts("en")).toBeNull()
  })

  it("searches the Arabic text and the English one, ignoring marks and letter forms", () => {
    expect(fold("أداةُ")).toBe(fold("اداه"))
    expect(fold("موسيقى")).toBe(fold("مُوسيقي"))
    expect(fold("٢٠٢٦")).toBe("2026")
    const taxi = withSummary(snapshot.find((m) => m.id === "pw-taxi-leonida")!, "Story-mode taxi missions")
    const hay = modHaystack(taxi, ar)
    expect(matchesTerms(hay, searchTerms("تكسي"))).toBe(true)
    expect(matchesTerms(hay, searchTerms("leonida  مهنه"))).toBe(true)
    expect(matchesTerms(hay, searchTerms("TAXI missions"))).toBe(true)
    expect(matchesTerms(hay, searchTerms("طيارة"))).toBe(false)
    expect(matchesTerms(hay, searchTerms("  "))).toBe(true)
  })
})

it("shows an author's summary without raw entities", () => {
  expect(plainMarks("drivetrain &amp; transmission, it&#39;s &quot;new&quot; &lt;3")).toBe("drivetrain & transmission, it's \"new\" <3")
  expect(plainMarks("R&D stays")).toBe("R&D stays")
})
