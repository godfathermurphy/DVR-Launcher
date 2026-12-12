export default {
  phase: {
    receiving: "يحمّل",
    resolving: "يفك الضغط",
    checking_out: "يكتب الملفات",
    compiling: "يبني",
    translating: "يجهّز الشيدرات",
    pipelines: "يجهّز الـ pipelines",
    storing: "يحفظ الـ pipelines",
  },
  count: "{phase} · {done} من {total}",
  counted: "{phase} · {done}",
  percent: "{phase} · {percent}",
  failed: { one: "{count} ما انسوّى", other: "{count} ما انسوّت" },
} as const
