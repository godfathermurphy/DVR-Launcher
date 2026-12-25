import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  phase: {
    receiving: "Téléchargement",
    resolving: "Décompression",
    checking_out: "Écriture des fichiers",
    compiling: "Compilation",
    translating: "Préparation des shaders",
    pipelines: "Préparation des pipelines",
    storing: "Enregistrement des pipelines",
    copying: "Copie des shaders",
    moving: "Déplacement",
    downloading: "Téléchargement",
  },
  amount: "{done} sur {total}",
  speed: "{speed}/s",
  left: "encore {time}",
  mb: "{n} Mo",
  gb: "{n} Go",
  count: "{phase} · {done} sur {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} n’a pas pu être créé", other: "{count} n’ont pas pu être créés" },
} satisfies Translation<typeof en>
