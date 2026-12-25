import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  phase: {
    receiving: "正在下載",
    resolving: "正在解包",
    checking_out: "正在寫入檔案",
    compiling: "正在建置",
    translating: "正在準備著色器",
    pipelines: "正在準備管線",
    storing: "正在儲存管線",
    copying: "正在複製著色器",
    moving: "正在移動",
    downloading: "正在下載",
  },
  amount: "{done} / {total}",
  speed: "{speed}/秒",
  left: "剩餘 {time}",
  mb: "{n} MB",
  gb: "{n} GB",
  count: "{phase} · {done} / {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { other: "{count} 個無法產生" },
} satisfies Translation<typeof en>
