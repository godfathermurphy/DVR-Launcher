import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  phase: {
    receiving: "正在下载",
    resolving: "正在解包",
    checking_out: "正在写入文件",
    compiling: "正在构建",
    translating: "正在准备着色器",
    pipelines: "正在准备管线",
    storing: "正在存储管线",
    copying: "正在复制着色器",
    moving: "正在移动",
    downloading: "正在下载",
  },
  amount: "{done} / {total}",
  speed: "{speed}/秒",
  left: "剩余 {time}",
  mb: "{n} MB",
  gb: "{n} GB",
  count: "{phase} · {done} / {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { other: "{count} 个无法生成" },
} satisfies Translation<typeof en>
