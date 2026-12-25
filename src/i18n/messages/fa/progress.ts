import type { Translation } from "../../types"
import type en from "../en/progress"

export default {
  phase: {
    receiving: "در حال دانلود",
    resolving: "در حال باز کردن",
    checking_out: "در حال نوشتن فایل‌ها",
    compiling: "در حال ساخت",
    translating: "آماده‌سازی شیدرها",
    pipelines: "آماده‌سازی پایپ‌لاین‌ها",
    storing: "ذخیرهٔ پایپ‌لاین‌ها",
    copying: "در حال کپی شیدرها",
    moving: "در حال انتقال",
    downloading: "در حال دانلود",
  },
  amount: "{done} از {total}",
  speed: "{speed}/ث",
  left: "{time} مانده",
  mb: "{n} مگابایت",
  gb: "{n} گیگابایت",
  count: "{phase} · {done} از {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} مورد ساخته نشد", other: "{count} مورد ساخته نشد" },
} satisfies Translation<typeof en>
