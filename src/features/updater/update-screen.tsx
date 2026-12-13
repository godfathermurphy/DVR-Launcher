import { X } from "lucide-react"
import { useEffect, useRef, useState } from "react"
import { formatBytes, formatNumber, useT } from "@/i18n"
import { act, getBackend } from "@/lib/api"
import { scheduleRefresh, useStore } from "@/lib/store"
import { cn } from "@/lib/utils"
import { phaseOf, shareOf, shouldDownload, shouldRestart, troubleOf, type Phase } from "./screen"
import { DvrNeon, ViceCityNeon } from "@/components/fx/dvr-neon"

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
    <div data-tauri-drag-region className="drag dvr-ground relative flex h-full flex-col overflow-hidden px-7 pt-6 pb-7 text-fg select-none">
      <div className="pointer-events-none flex items-center gap-3">
        <DvrNeon size={56} className="-my-2" />
        <div className="min-w-0 flex-1 leading-tight">
          <div className="truncate font-display text-[15px] font-extrabold tracking-tight" dir="ltr">DVR Launcher</div>
          <div className="truncate text-[11.5px] text-fg-3">{t("dvr.tagline")}</div>
        </div>
        {u?.tag && <span dir="ltr" className="rounded-md bg-[rgb(var(--dvr-accent-rgb)/0.16)] px-2 py-1 text-[12px] font-semibold text-[var(--dvr-accent-text)]">{u.tag}</span>}
      </div>

      {(phase === "preparing" || phase === "downloading" || error) && (
        <button
          type="button"
          onClick={leave}
          aria-label={t("shell.update.notNow")}
          className="no-drag absolute top-3 end-3 z-10 grid size-8 place-items-center rounded-lg text-fg-3 transition-colors hover:bg-white/[0.07] hover:text-fg"
        >
          <X className="size-4" strokeWidth={2} />
        </button>
      )}

      <div className="pointer-events-none flex flex-1 items-center justify-center py-2">
        <ViceCityNeon width={260} />
      </div>

      <div className="pointer-events-none animate-[fade-in_300ms_ease-out]">
        <div className="flex items-end justify-between gap-4">
          <p role="status" aria-live="polite" className="font-display text-[21px] font-extrabold leading-tight">
            {error ? t("shell.update.unfinished") : t(line)}
          </p>
          {!error && phase === "downloading" && share !== null && (
            <span className="font-display text-[26px] font-extrabold leading-none tabular-nums text-[var(--dvr-accent-text)]">
              {formatNumber(share, { style: "percent", maximumFractionDigits: 0 })}
            </span>
          )}
        </div>
        {error ? (
          <div className="pointer-events-auto no-drag mt-2">
            {detail && <p className="line-clamp-2 text-[12.5px] leading-snug text-fg-3" dir="auto">{detail}</p>}
            <div className="mt-4 flex gap-2">
              <button type="button" onClick={retry} className="dvr-primary h-10 rounded-xl px-5 text-[13.5px] font-bold">{t("common.retry")}</button>
              <button type="button" onClick={leave} className="h-10 rounded-xl border border-white/10 px-5 text-[13.5px] font-semibold text-fg-2 transition hover:bg-white/[0.06] hover:text-fg">{t("shell.update.notNow")}</button>
            </div>
          </div>
        ) : (
          <Bar share={share} got={u?.got ?? 0} total={u?.total ?? 0} phase={phase} />
        )}
      </div>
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
    <div className="mt-4 w-full">
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent ?? undefined}
        className="relative h-1.5 w-full overflow-hidden rounded-full bg-white/[0.08]"
      >
        {share !== null && (
          <div className="absolute inset-y-0 start-0 rounded-full bg-[var(--dvr-accent)] transition-[width] duration-300 ease-out" style={{ width: `${share * 100}%` }} />
        )}
        {busy && (
          <div
            className={cn(
              "absolute inset-0 bg-[length:40%_100%] bg-no-repeat animate-[busy_1.6s_linear_infinite] motion-reduce:animate-none motion-reduce:bg-[length:100%_100%]",
              share === null ? "bg-[linear-gradient(90deg,transparent,var(--dvr-accent),transparent)] motion-reduce:opacity-50" : "bg-[linear-gradient(90deg,transparent,rgb(255_255_255/0.45),transparent)] motion-reduce:opacity-0",
            )}
          />
        )}
      </div>
      <div className="mt-2.5 flex h-4 justify-between text-[12px] tabular-nums text-fg-3">
        {phase === "downloading" && percent !== null && <span>{t("shell.update.progress", { got: formatBytes(got), total: formatBytes(total) })}</span>}
      </div>
    </div>
  )
}
