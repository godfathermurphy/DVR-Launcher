import { useEffect, useState } from "react"
import { Gauge, Layers, Loader2, Play, Power, Puzzle, Settings, Square, SquareArrowOutUpRight } from "lucide-react"
import { useT } from "@/i18n"
import { getBackend, inTauri } from "@/lib/api"
import { scheduleRefresh, useStore } from "@/lib/store"
import { cn } from "@/lib/utils"
import { PortArt } from "./art"
import { usePlayed } from "./parts"

async function trayDo(what: string) {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("tray_do", { what }).catch(() => undefined)
}

const LINKS = [
  { id: "ports", icon: Layers },
  { id: "mods", icon: Puzzle },
  { id: "pc", icon: Gauge },
  { id: "settings", icon: Settings },
] as const

export function TrayMenu() {
  const t = useT()
  const played = usePlayed()
  const p = played?.installed ? played : null
  const running = useStore((s) => s.snap?.job.running ?? false)
  const playing = useStore((s) => (s.snap?.job.running && s.snap.job.stage_kind === "playing" ? s.snap.job.repo : null))
  const closing = useStore((s) => !!s.snap?.job.stopped)
  const [asked, setAsked] = useState(false)
  useEffect(() => {
    document.documentElement.style.background = "transparent"
    document.body.style.background = "transparent"
    let off: (() => void) | undefined
    let offOpen: (() => void) | undefined
    void getBackend().then(async (b) => {
      off = await b.onChange(() => {
        if (document.hasFocus()) scheduleRefresh()
      })
      scheduleRefresh()
    })
    if (inTauri) {
      void import("@tauri-apps/api/event").then(async ({ listen }) => {
        offOpen = await listen("dvr://tray-open", () => {
          setAsked(false)
          scheduleRefresh()
        })
      })
    }
    return () => {
      off?.()
      offOpen?.()
    }
  }, [])
  const busy = running && !playing
  const row = "flex h-10 w-full items-center gap-3 rounded-xl px-3 text-start text-[13.5px] text-fg-2 transition hover:bg-white/[0.07] hover:text-fg"
  return (
    <div className="flex h-screen w-screen p-1.5">
      <div className="flex w-full flex-col overflow-hidden rounded-2xl border border-white/10 bg-[#140d1c]/[0.97] text-fg shadow-[0_24px_60px_-12px_rgb(0_0_0/0.8)]">
        <div className="flex items-center gap-2.5 px-4 pt-4 pb-3">
          <img src="/logo.png" alt="" width={30} height={30} draggable={false} className="rounded-[9px]" />
          <div className="min-w-0 flex-1 leading-tight">
            <div className="truncate font-display text-[14px] font-extrabold tracking-tight" dir="ltr">DVR Launcher</div>
            <div className="truncate text-[11px] text-fg-3">{playing ? t(closing ? "dvr.ready.closing" : "dvr.ready.running") : t("dvr.tray.background")}</div>
          </div>
        </div>
        {p && (
          <div className="mx-3 shrink-0 overflow-hidden rounded-xl border border-white/[0.07]">
            <div className="relative h-[92px]">
              <PortArt p={p} className="absolute inset-0" avatar={false} />
              <div className="absolute inset-x-0 bottom-0 p-3">
                <div className="truncate text-[15px] font-bold"><bdi>{p.name}</bdi></div>
              </div>
            </div>
            <div className="p-2">
              {playing === p.repo ? (
                <div className={cn("flex h-10 items-center justify-center gap-2 rounded-lg text-[13px] font-semibold", closing ? "bg-white/[0.07] text-fg-2" : "bg-[#35d49a]/12 text-[#8fe9c5]")}>
                  {closing ? <Loader2 className="size-4 animate-spin" /> : <span className="size-2 rounded-full bg-[#35d49a]" />}
                  {t(closing ? "dvr.ready.closing" : "dvr.ready.running")}
                </div>
              ) : (
                <button type="button" disabled={busy || asked} onClick={() => { setAsked(true); void trayDo("play") }} className="dvr-primary flex h-10 w-full items-center justify-center gap-2 rounded-lg text-[14px] font-bold disabled:opacity-60">
                  {busy || asked ? <Loader2 className="size-4 animate-spin" /> : <Play className="size-4 fill-current" />}
                  {t("dvr.tray.play")}
                </button>
              )}
            </div>
          </div>
        )}
        <div className="flex shrink-0 flex-col gap-0.5 p-2 pt-3">
          <button type="button" onClick={() => void trayDo("open")} className={row}>
            <SquareArrowOutUpRight className="size-[17px] shrink-0" strokeWidth={1.8} />{t("dvr.tray.open")}
          </button>
          {LINKS.map(({ id, icon: Icon }) => (
            <button key={id} type="button" onClick={() => void trayDo(id)} className={row}>
              <Icon className="size-[17px] shrink-0" strokeWidth={1.8} />{t(`dvr.nav.${id}`)}
            </button>
          ))}
        </div>
        <div className="mt-auto border-t border-white/[0.06] p-2">
          <button type="button" onClick={() => void trayDo("quit")} className={cn(row, "text-[#ff9aa4] hover:bg-[#ff5f6d]/12 hover:text-[#ffb3bb]")}>
            {playing ? <Square className="size-[17px] shrink-0" strokeWidth={1.8} /> : <Power className="size-[17px] shrink-0" strokeWidth={1.8} />}
            {t("dvr.tray.quit")}
          </button>
        </div>
      </div>
    </div>
  )
}
