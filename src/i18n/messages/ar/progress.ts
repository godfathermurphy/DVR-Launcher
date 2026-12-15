export default {
  phase: {
    receiving: "يحمّل",
    resolving: "يفك الضغط",
    checking_out: "يكتب الملفات",
    compiling: "يبني",
    translating: "يجهّز الشيدرات",
    pipelines: "يجهّز خطوط الرسم",
    storing: "يحفظ خطوط الرسم",
    copying: "ينسخ الشيدرات",
  },
  count: "{phase} · {done} من {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} ما تسوّى", other: "{count} ما تسوّت" },
} as const
