import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  phase: {
    receiving: "Загрузка",
    resolving: "Распаковка",
    checking_out: "Запись файлов",
    compiling: "Сборка",
    translating: "Подготовка шейдеров",
    pipelines: "Подготовка конвейеров",
    storing: "Сохранение конвейеров",
    copying: "Копирование шейдеров",
    moving: "Перенос",
    downloading: "Загрузка",
  },
  amount: "{done} из {total}",
  speed: "{speed}/с",
  left: "осталось {time}",
  mb: "{n} МБ",
  gb: "{n} ГБ",
  count: "{phase} · {done} из {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} не удалось создать", few: "{count} не удалось создать", many: "{count} не удалось создать", other: "{count} не удалось создать" },
} satisfies Translation<typeof en>
