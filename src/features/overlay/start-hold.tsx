import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { formatNumber, useT } from "@/i18n"
import { cn } from "@/lib/utils"
import { holdButton, holdInfo, holdSkip, share as shareOf, timeLeft, type HoldInfo } from "./hold"

const POLL_MS = 400

function Ring({ share }: { share: number | null }) {
  const r = 96
  const c = 2 * Math.PI * r
  return (
    <svg viewBox="0 0 216 216" className={cn("size-[216px]", share === null && "dvr-ring-turn")} aria-hidden>
      <circle cx="108" cy="108" r={r} fill="none" stroke="rgb(255 255 255 / 0.09)" strokeWidth="9" />
      {share === null ? (
        <circle cx="108" cy="108" r={r} fill="none" stroke="var(--dvr-accent)" strokeWidth="9" strokeLinecap="round" className="dvr-ring-dash" />
      ) : (
        <circle cx="108" cy="108" r={r} fill="none" stroke="var(--dvr-accent)" strokeWidth="9" strokeLinecap="round" strokeDasharray={c} strokeDashoffset={c * (1 - share)} transform="rotate(-90 108 108)" className="transition-[stroke-dashoffset] duration-500 ease-out" />
      )}
    </svg>
  )
}

export function StartHold() {
  const t = useT()
  const [info, setInfo] = useState<HoldInfo | null>(null)
  const [shown, setShown] = useState(false)
  const button = useRef<HTMLButtonElement>(null)
  const present = info !== null

  useEffect(() => {
    let live = true
    const tick = () => {
      holdInfo()
        .then((next) => {
          if (live) setInfo(next)
        })
        .catch(() => undefined)
    }
    tick()
    const timer = setInterval(tick, POLL_MS)
    return () => {
      live = false
      clearInterval(timer)
    }
  }, [])

  useEffect(() => {
    if (!present) return
    const id = requestAnimationFrame(() => setShown(true))
    return () => cancelAnimationFrame(id)
  }, [present])

  useLayoutEffect(() => {
    const el = button.current
    if (!present || !el) return
    const report = () => {
      void holdButton(el.getBoundingClientRect(), window.devicePixelRatio || 1).catch(() => undefined)
    }
    report()
    const observer = new ResizeObserver(report)
    observer.observe(el)
    window.addEventListener("resize", report)
    return () => {
      observer.disconnect()
      window.removeEventListener("resize", report)
    }
  }, [present])

  if (!info) return null
  const part = shareOf(info)
  const left = timeLeft(info.left_secs)
  const time =
    left.kind === "measuring"
      ? t("overlay.hold.measuring")
      : left.kind === "underMinute"
        ? t("overlay.hold.underMinute")
        : t("overlay.hold.left", { count: left.minutes })
  return (
    <main
      aria-live="polite"
      className={cn(
        "fixed inset-0 flex select-none flex-col bg-[rgb(9_8_13/0.94)] text-white transition-opacity duration-500 ease-out",
        shown && !info.ending ? "opacity-100" : "opacity-0",
      )}
    >
      <header className="px-12 pt-10">
        <span className="font-display text-[14px] font-semibold text-white/70">{info.name}</span>
      </header>
      <section className="flex flex-1 flex-col items-center justify-center gap-8">
        <div className="relative grid place-items-center">
          <Ring share={part} />
          <div className="absolute font-display text-[40px] font-extrabold leading-none tabular-nums" dir="ltr">
            {part === null ? null : formatNumber(Math.floor(part * 100) / 100, { style: "percent" })}
          </div>
        </div>
        <div className="text-center">
          <h1 className="font-display text-[34px] font-extrabold">{t("overlay.hold.title")}</h1>
          {info.total > 0 && (
            <p className="mt-3 text-[16px] text-white/65 tabular-nums">{t("overlay.hold.count", { made: formatNumber(info.made), total: formatNumber(info.total) })}</p>
          )}
          <p className="mt-1.5 text-[19px] font-semibold tabular-nums">{time}</p>
        </div>
      </section>
      <footer className="flex items-center justify-between gap-6 px-12 pb-10">
        <span className="text-[13px] text-white/55">{info.keys ? t("overlay.hold.keys") : null}</span>
        <button
          ref={button}
          type="button"
          onClick={() => void holdSkip().catch(() => undefined)}
          className="inline-flex h-11 shrink-0 items-center gap-3 rounded-xl border border-white/15 bg-white/[0.06] ps-5 pe-2 text-[14px] font-semibold transition hover:bg-white/[0.12]"
        >
          {t("overlay.hold.playNow")}
          <kbd dir="ltr" className="rounded-md border border-white/20 bg-black/30 px-2 py-0.5 font-mono text-[11.5px] font-medium text-white/75">
            Esc
          </kbd>
        </button>
      </footer>
    </main>
  )
}
