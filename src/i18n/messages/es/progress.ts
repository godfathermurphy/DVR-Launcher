import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  phase: {
    receiving: "Descargando",
    resolving: "Desempaquetando",
    checking_out: "Escribiendo archivos",
    compiling: "Compilando",
    translating: "Preparando shaders",
    pipelines: "Preparando pipelines",
    storing: "Guardando pipelines",
    copying: "Copiando shaders",
    moving: "Moviendo",
    downloading: "Descargando",
  },
  amount: "{done} de {total}",
  speed: "{speed}/s",
  left: "faltan {time}",
  mb: "{n} MB",
  gb: "{n} GB",
  count: "{phase} · {done} de {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} no se pudo crear", other: "{count} no se pudieron crear" },
} satisfies Translation<typeof en>
