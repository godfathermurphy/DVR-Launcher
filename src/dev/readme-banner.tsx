import { useLayoutEffect } from "react"
import { DvrNeon, ViceCityNeon } from "@/components/fx/dvr-neon"

const TEXT = {
  en: { title: "DVR Launcher", line: "Every GTA VI PC port in one launcher" },
  ar: { title: "DVR Launcher", line: "كل بورتات GTA VI في لانشر واحد" },
}

export default function ReadmeBanner() {
  const lang = new URLSearchParams(location.search).get("lang") === "ar" ? "ar" : "en"
  const text = TEXT[lang]
  useLayoutEffect(() => {
    document.documentElement.lang = lang
    document.documentElement.dir = lang === "ar" ? "rtl" : "ltr"
    document.body.style.background = "#0b0710"
  }, [lang])
  return (
    <div
      className="relative flex h-screen w-screen items-center justify-center gap-14 overflow-hidden px-20"
      style={{
        background:
          "radial-gradient(900px 420px at 18% 50%, rgb(157 6 251 / 0.16), transparent 70%), radial-gradient(800px 380px at 82% 50%, rgb(234 111 224 / 0.12), transparent 70%), #0b0710",
      }}
    >
      <DvrNeon size={230} />
      <div className="flex min-w-0 flex-col gap-3">
        <div className="font-display text-[86px] leading-none font-extrabold tracking-tight text-white" dir="ltr">{text.title}</div>
        <div className="text-[30px] leading-tight text-white/70">{text.line}</div>
      </div>
      <ViceCityNeon width={430} />
    </div>
  )
}
