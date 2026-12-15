import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  phase: {
    receiving: "Letöltés",
    resolving: "Kicsomagolás",
    checking_out: "Fájlok írása",
    compiling: "Fordítás",
    translating: "Árnyalók előkészítése",
    pipelines: "Pipeline-ok előkészítése",
    storing: "Pipeline-ok tárolása",
    copying: "Árnyalók másolása",
  },
  count: "{phase} · {done} / {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} nem készült el", other: "{count} nem készült el" },
} satisfies Translation<typeof en>
