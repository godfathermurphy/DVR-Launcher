import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  phase: {
    receiving: "Baixando",
    resolving: "Descompactando",
    checking_out: "Gravando arquivos",
    compiling: "Compilando",
    translating: "Preparando shaders",
    pipelines: "Preparando pipelines",
    storing: "Guardando pipelines",
    copying: "Copiando shaders",
    moving: "Movendo",
    downloading: "Baixando",
  },
  amount: "{done} de {total}",
  speed: "{speed}/s",
  left: "faltam {time}",
  mb: "{n} MB",
  gb: "{n} GB",
  count: "{phase} · {done} de {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} não pôde ser criado", other: "{count} não puderam ser criados" },
} satisfies Translation<typeof en>
