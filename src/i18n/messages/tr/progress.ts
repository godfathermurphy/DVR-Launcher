import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  phase: {
    receiving: "İndiriliyor",
    resolving: "Açılıyor",
    checking_out: "Dosyalar yazılıyor",
    compiling: "Derleniyor",
    translating: "Gölgelendiriciler hazırlanıyor",
    pipelines: "Pipeline'lar hazırlanıyor",
    storing: "Pipeline'lar saklanıyor",
    copying: "Gölgelendiriciler kopyalanıyor",
    moving: "Taşınıyor",
    downloading: "İndiriliyor",
  },
  amount: "{done} / {total}",
  speed: "{speed}/sn",
  left: "{time} kaldı",
  mb: "{n} MB",
  gb: "{n} GB",
  count: "{phase} · {done} / {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} tanesi oluşturulamadı", other: "{count} tanesi oluşturulamadı" },
} satisfies Translation<typeof en>
