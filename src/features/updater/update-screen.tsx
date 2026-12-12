import { X } from "lucide-react"
import { useEffect, useRef, useState } from "react"
import { Button } from "@/components/ui/button"
import { formatBytes, formatNumber, useT } from "@/i18n"
import { act, getBackend } from "@/lib/api"
import { scheduleRefresh, useStore } from "@/lib/store"
import { cn } from "@/lib/utils"
import { phaseOf, shareOf, shouldDownload, shouldRestart, troubleOf, type Phase } from "./screen"

const FULL_BEAT_MS = 900

export function UpdateScreen() {
  const t = useT()
  const u = useStore((s) => s.snap?.updater)
  const [restarting, setRestarting] = useState(false)
  
  const [problem, setProblem] = useState<string | null>(null)
  const asked = useRef(false)
  const trouble = troubleOf(u, problem)
  const phase = phaseOf(u, restarting, trouble)
  const download = shouldDownload(u, asked.current, trouble)
  const restart = shouldRestart(u, restarting, trouble)

  useEffect(() => {
    let off: (() => void) | undefined
    void getBackend().then(async (b) => {
      off = await b.onChange(scheduleRefresh)
      scheduleRefresh()
    })
    return () => off?.()
  }, [])

  
  useEffect(() => {
    if (!download || asked.current) return
    asked.current = true
    act({ type: "update_now" }).catch((error) => setProblem(String(error)))
  }, [download])

  
  useEffect(() => {
    if (!restart) return
    const timer = setTimeout(() => {
      setRestarting(true)
      act({ type: "restart_to_update" }).catch((error) => {
        setProblem(String(error))
        setRestarting(false)
      })
    }, FULL_BEAT_MS)
    return () => clearTimeout(timer)
  }, [restart])

  const leave = () => void act({ type: "leave_update" }).catch(() => undefined)
  const retry = () => {
    asked.current = false
    setProblem(null)
    
    
    if (u?.state === "available" || u?.state === "downloaded" || u?.state === "downloading") return
    act({ type: "check_update" }).catch((error) => setProblem(String(error)))
  }

  const detail = !trouble ? null : "text" in trouble ? trouble.text : trouble.key === "current" ? t("settings.updates.current") : null
  const share = shareOf(u)
  const line = LINE[phase]

  const error = phase === "error"

  return (
    <div
      data-tauri-drag-region
      className="drag relative grid h-full place-items-center overflow-hidden bg-ground px-6 text-white select-none"
    >
      <Pattern />

      
      {(phase === "preparing" || phase === "downloading") && (
        <button
          type="button"
          onClick={leave}
          aria-label={t("shell.update.notNow")}
          className="no-drag absolute top-2 right-2 z-10 grid size-7 place-items-center rounded-md text-white/35 transition-colors hover:bg-white/8 hover:text-white/80 focus-visible:outline-2 focus-visible:outline-white/50"
        >
          <X className="size-4" strokeWidth={2} />
        </button>
      )}

      
      <div className="pointer-events-none relative flex w-full max-w-[340px] flex-col items-center animate-[fade-in_400ms_ease-out]">
        <img
          src="/logo.svg"
          alt=""
          draggable={false}
          className="size-16 rounded-[16px] shadow-[0_0_0_1px_rgb(255_255_255/0.06),0_10px_32px_-8px_rgb(147_5_233/0.45)]"
        />
        <span dir="ltr" className="mt-3 flex h-7 items-baseline leading-none" aria-label="DVR Launcher">
          <span className="font-display text-[21px] font-extrabold tracking-[-0.02em] text-[#fff3f6]">DVR</span>
          {/* i18n-ignore: the name "DVR Launcher", in two styles */}
          <span className="ml-1 font-script text-[26px] text-[#c58bff]">Launcher</span>
        </span>

        <p
          role="status"
          aria-live="polite"
          className={cn("text-[13px] leading-[18px] font-medium tracking-[0.01em] text-white/78", error ? "mt-5" : "mt-7")}
        >
          {error ? t("shell.update.unfinished") : t(line)}
        </p>
        {error ? (
          <div className="pointer-events-auto no-drag mt-1.5 flex flex-col items-center text-center">
            {detail && <p className="line-clamp-2 max-w-[340px] text-[12px] leading-4 text-white/45">{detail}</p>}
            <div className="mt-3.5 flex gap-2">
              <Button size="sm" variant="primary" onClick={retry}>{t("common.retry")}</Button>
              <Button size="sm" variant="ghost" onClick={leave}>{t("shell.update.notNow")}</Button>
            </div>
          </div>
        ) : (
          <Bar share={share} got={u?.got ?? 0} total={u?.total ?? 0} phase={phase} />
        )}
      </div>
    </div>
  )
}

function Pattern() {
  return (
    <div
      aria-hidden
      className="pointer-events-none absolute inset-0 overflow-hidden opacity-[0.075] [mask-image:radial-gradient(ellipse_at_center,transparent_22%,rgb(0_0_0/0.55)_55%,black_85%)]"
    >
      <div className="absolute -inset-[240px] bg-[url(/patterns/vice.svg)] bg-[length:240px_240px] animate-[vice-drift_120s_linear_infinite] motion-reduce:animate-none" />
    </div>
  )
}

const LINE = {
  error: "shell.update.unfinished",
  preparing: "shell.update.preparing",
  downloading: "shell.update.fetching",
  installing: "shell.update.installing",
  restarting: "shell.update.restarting",
} as const satisfies Record<Phase, string>

function Bar({ share, got, total, phase }: { share: number | null; got: number; total: number; phase: Phase }) {
  const t = useT()
  const busy = share === null || phase === "installing" || phase === "restarting"
  const percent = share === null ? null : Math.floor(share * 100)
  return (
    <div className="pointer-events-none mt-2.5 w-full max-w-[280px]">
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent ?? undefined}
        className="relative h-[3px] w-full overflow-hidden rounded-full bg-white/10"
      >
        {share !== null && (
          <div
            className="absolute inset-y-0 start-0 rounded-full bg-[#9305e9] transition-[width] duration-300 ease-out"
            style={{ width: `${share * 100}%` }}
          />
        )}
        {busy && (
          <div
            className={cn(
              "absolute inset-0 bg-[length:45%_100%] bg-no-repeat animate-[busy_1.6s_linear_infinite] motion-reduce:animate-none motion-reduce:bg-[length:100%_100%]",
              share === null
                ? "bg-[linear-gradient(90deg,transparent,#9305e9,transparent)] motion-reduce:opacity-50"
                : "bg-[linear-gradient(90deg,transparent,rgb(255_255_255/0.55),transparent)] motion-reduce:opacity-0",
            )}
          />
        )}
      </div>
      
      <div className="mt-2 flex h-4 justify-between text-[11px] tabular-nums text-white/42">
        {phase === "downloading" && percent !== null && (
          <>
            <span>{formatNumber(percent / 100, { style: "percent", maximumFractionDigits: 0 })}</span>
            <span>{t("shell.update.progress", { got: formatBytes(got), total: formatBytes(total) })}</span>
          </>
        )}
      </div>
    </div>
  )
}
