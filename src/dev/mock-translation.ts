import type { DvrTranslationAnswer, DvrTranslationKey, DvrTranslationLevel, DvrTranslationRefusal, DvrTranslationSettings, DvrTranslationView } from "@/lib/types"

const params = new URLSearchParams(location.search)
const mode = params.get("translation")

const LEVELS: DvrTranslationLevel[] = ["18plus", "medium", "clean"]
const FOLDER = "D:\\Games\\VODKA\\mods"
const SOURCE = "D:\\dvr-arabic\\dist"
const SIZE = 17_035_878
const AT = 1_766_181_300
const running = mode === "running"

const fresh = (): DvrTranslationSettings => ({ enabled: true, level: "18plus", subtitles: true, align: false, labels: true, font: true, font_probe: true, subtitle_line_em: 25, log_movies: false })

const state = {
  installed: mode !== "missing" && mode !== "none",
  source: mode === "none" ? null : SOURCE,
  newer: mode === "newer",
  settings: fresh(),
  enma: mode === "enma" ? true : mode === "unknown" ? null : (false as boolean | null),
}

function view(): DvrTranslationView {
  const lines = state.installed ? [197_051, 0, 0] : [0, 0, 0]
  const file = (name: string, size: number) => ({ name, present: state.installed, size: state.installed ? size : 0, modified: state.installed ? AT : null })
  return {
    state: mode === "broken" ? "broken" : state.installed ? "ready" : "missing",
    problem: mode === "broken" ? "pack_bad" : null,
    folder: FOLDER,
    files: [file("dvr_arabic.dll", 852_992), file("dvr_arabic.pack", SIZE), file("dvr_arabic.ini", 114)],
    lines,
    settings: state.settings,
    own_settings: state.installed,
    source: state.source ? { kind: "folder", place: state.source, problem: null, lines: [197_051, 0, 0], size: SIZE, modified: AT + 600, differs: state.newer, newer: state.newer } : null,
    running,
    enma: state.enma,
    levels: LEVELS,
    line_min: 20,
    line_max: 60,
    line_default: 25,
  }
}

function answer(refused?: DvrTranslationRefusal): DvrTranslationAnswer {
  return refused ? { ok: false, reason: refused, view: view() } : { ok: true, view: view() }
}

export function mockTranslationView(): DvrTranslationView {
  return view()
}

export function mockEnmaApplied(): boolean {
  return state.enma === true
}

export function mockArabicStep(step: "install" | "menus_arabic" | "menus_english" | "remove") {
  if (step === "remove") state.enma = false
  if (step !== "install") return
  state.enma = true
  if (state.installed) state.settings = { ...state.settings, enabled: false }
}

export function mockTranslationSource(folder: string): DvrTranslationAnswer {
  state.source = folder
  return answer()
}

export function mockTranslationInstall(): DvrTranslationAnswer {
  if (running) return answer("running")
  if (!state.source) return answer("no_source")
  state.installed = true
  state.newer = false
  state.settings = { ...state.settings, level: "18plus" }
  return answer()
}

export function mockTranslationRemove(): DvrTranslationAnswer {
  if (running) return answer("running")
  state.installed = false
  state.settings = fresh()
  return answer()
}

export function mockTranslationSet(key: DvrTranslationKey, value: string): DvrTranslationAnswer {
  if (running) return answer("running")
  if (!state.installed) return answer("missing")
  if (key === "subtitle_line_em") {
    state.settings = { ...state.settings, subtitle_line_em: Number(value), level: "18plus" }
  } else {
    state.settings = { ...state.settings, [key]: value === "1", level: "18plus" }
  }
  return answer()
}
