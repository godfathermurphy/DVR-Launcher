import { useEffect, useState } from "react"
import { useT } from "@/i18n"
import { allProjects, useStore } from "@/lib/store"

export type DiscordShow = "full" | "port" | "game" | "launcher"

const GAME = "Grand Theft Auto VI"

function clock(seconds: number) {
  const h = Math.floor(seconds / 3600)
  const m = Math.floor((seconds % 3600) / 60)
  const s = seconds % 60
  const two = (n: number) => String(n).padStart(2, "0")
  return h > 0 ? `${h}:${two(m)}:${two(s)}` : `${two(m)}:${two(s)}`
}

export function DiscordPreview({ show }: { show: DiscordShow }) {
  const t = useT()
  const brand = useStore((s) => s.snap?.brand.name ?? "")
  const port = useStore((s) => {
    const snap = s.snap
    if (!snap) return null
    const all = allProjects(snap)
    return (all.find((p) => p.repo === snap.selected && p.installed) ?? all.find((p) => p.installed))?.name ?? null
  })
  const [seconds, setSeconds] = useState(24 * 60 + 17)
  useEffect(() => {
    const timer = window.setInterval(() => setSeconds((n) => n + 1), 1000)
    return () => window.clearInterval(timer)
  }, [])
  const launcher = show === "launcher"
  const lines = [
    launcher ? brand : show === "full" || show === "port" ? port : null,
    show === "full" ? brand : null,
  ].filter((line): line is string => !!line)
  return (
    <div className="pb-4">
      <div className="mb-2 text-[12.5px] text-fg-3">{t("dvr.set.discordPreview")}</div>
      <div dir="ltr" className="rounded-2xl border border-white/[0.07] bg-[#111214] p-4 shadow-[0_10px_30px_-18px_rgb(0_0_0/0.9)]">
        <div className="mb-3 text-[11px] font-bold tracking-[0.06em] text-white/55 uppercase" dir="auto">{t("dvr.set.discordPlaying")}</div>
        <div className="flex items-center gap-3.5">
          <div className="relative size-[72px] shrink-0">
            <div className="grid size-full place-items-center overflow-hidden rounded-xl bg-[#0b0710]">
              {launcher ? (
                <img key="dvr" src="/logo.png" alt="" className="size-[58px] object-contain" />
              ) : (
                <img key="game" src="/gta6/logo.svg" alt="" className="size-[60px] object-contain" />
              )}
            </div>
            {show === "full" && (
              <img src="/logo.png" alt="" className="absolute -right-1.5 -bottom-1.5 size-7 rounded-full border-[3px] border-[#111214] bg-[#0b0710] object-contain p-[2px]" />
            )}
          </div>
          <div className="min-w-0 text-[13.5px] leading-[19px]">
            <div className="truncate font-semibold text-white">{launcher ? brand : GAME}</div>
            {lines.map((line, i) => (
              <div key={i} className="truncate text-white/80" dir="auto">{line}</div>
            ))}
            <div className="text-white/60" dir="auto">{t("dvr.set.discordElapsed", { time: clock(seconds) })}</div>
          </div>
        </div>
      </div>
    </div>
  )
}
