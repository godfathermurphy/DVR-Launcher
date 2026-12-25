import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  phase: {
    receiving: "Pobieranie",
    resolving: "Rozpakowywanie",
    checking_out: "Zapisywanie plików",
    compiling: "Budowanie",
    translating: "Przygotowanie shaderów",
    pipelines: "Przygotowanie potoków",
    storing: "Zapisywanie potoków",
    copying: "Kopiowanie shaderów",
    moving: "Przenoszenie",
    downloading: "Pobieranie",
  },
  amount: "{done} z {total}",
  speed: "{speed}/s",
  left: "zostało {time}",
  mb: "{n} MB",
  gb: "{n} GB",
  count: "{phase} · {done} z {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} nie udało się utworzyć", few: "{count} nie udało się utworzyć", many: "{count} nie udało się utworzyć", other: "{count} nie udało się utworzyć" },
} satisfies Translation<typeof en>
