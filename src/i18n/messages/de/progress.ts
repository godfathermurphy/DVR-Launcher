import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  phase: {
    receiving: "Herunterladen",
    resolving: "Entpacken",
    checking_out: "Dateien schreiben",
    compiling: "Erstellen",
    translating: "Shader vorbereiten",
    pipelines: "Pipelines vorbereiten",
    storing: "Pipelines speichern",
    copying: "Shader kopieren",
  },
  count: "{phase} · {done} von {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} ließ sich nicht erstellen", other: "{count} ließen sich nicht erstellen" },
} satisfies Translation<typeof en>
