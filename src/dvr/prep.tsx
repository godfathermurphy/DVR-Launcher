import { useEffect, useRef, useState } from "react"
import { AnimatePresence, motion } from "motion/react"
import { Check, Clock, Cpu, Layers, Play, X } from "lucide-react"
import { formatNumber, useT } from "@/i18n"
import { useStore } from "@/lib/store"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { PortArt } from "./art"
import { useTimeLeft } from "./parts"

function Ring({ share }: { share: number | null }) {
  const r = 46
  const c = 2 * Math.PI * r
  const track = <circle cx="54" cy="54" r={r} fill="none" stroke="rgb(255 255 255 / 0.08)" strokeWidth="7" />
  if (share === null) {
    return (
      <svg viewBox="0 0 108 108" className="dvr-ring-turn size-[108px]" aria-hidden>
        {track}
        <circle cx="54" cy="54" r={r} fill="none" stroke="var(--dvr-accent)" strokeWidth="7" strokeLinecap="round" className="dvr-ring-dash" />
      </svg>
    )
  }
  return (
    <svg viewBox="0 0 108 108" className="size-[108px]" aria-hidden>
      {track}
      <circle cx="54" cy="54" r={r} fill="none" stroke="var(--dvr-accent)" strokeWidth="7" strokeLinecap="round" strokeDasharray={c} strokeDashoffset={c * (1 - share)} transform="rotate(-90 54 54)" className="transition-[stroke-dashoffset] duration-500 ease-out" />
    </svg>
  )
}

function useElapsed(on: boolean) {
  const start = useRef<number | null>(null)
  const [minutes, setMinutes] = useState(0)
  useEffect(() => {
    if (!on) {
      start.current = null
      setMinutes(0)
      return
    }
    start.current ??= Date.now()
    const tick = () => setMinutes(Math.floor((Date.now() - start.current!) / 60000))
    tick()
    const id = setInterval(tick, 15000)
    return () => clearInterval(id)
  }, [on])
  return minutes
}

export function ShaderPrep({ p }: { p: Project }) {
  const t = useT()
  const job = useStore((s) => (s.snap && s.snap.job.running && s.snap.job.repo === p.repo && s.snap.job.prep ? s.snap.job : null))
  const nvidia = useStore((s) => s.snap?.system?.gpus.some((g) => g.vendor === "NVIDIA") ?? false)
  const [hidden, setHidden] = useState<number | null>(null)
  const raw = job?.progress ?? null
  const progress = raw && ["translating", "pipelines", "storing"].includes(raw.phase) ? raw : null
  const left = useTimeLeft()
  const elapsed = useElapsed(!!job)
  const share = progress?.total ? Math.min(1, progress.done / progress.total) : null
  const phase = progress?.phase
  const inGame = job?.prep === "game"
  const step = phase === "pipelines" || phase === "storing" ? 1 : phase === "translating" ? 0 : inGame ? 1 : 0
  const steps = [
    { icon: Cpu, label: inGame && !phase ? t("dvr.prep.stepMenu") : t("dvr.prep.stepTranslate") },
    { icon: Layers, label: t("dvr.prep.stepPipelines") },
    { icon: Play, label: t("dvr.prep.stepPlay") },
  ]
  const CenterIcon = steps[Math.min(step, steps.length - 1)].icon
  const show = !!job && hidden !== job.generation
  return (
    <AnimatePresence>
      {show && job && (
        <motion.section
          initial={{ opacity: 0, y: 16 }}
          animate={{ opacity: 1, y: 0 }}
          exit={{ opacity: 0, y: 10 }}
          transition={{ duration: 0.35, ease: [0.22, 1, 0.36, 1] }}
          aria-live="polite"
          className="relative overflow-hidden rounded-[22px] border border-white/[0.09] bg-[#120d19]"
        >
          <PortArt p={p} big className="absolute inset-0 opacity-[0.16] blur-[2px]" avatar={false} />
          <div className="absolute inset-0 bg-[linear-gradient(90deg,#120d19_35%,rgb(18_13_25/0.75))] rtl:bg-[linear-gradient(270deg,#120d19_35%,rgb(18_13_25/0.75))]" />
          <div className="relative grid grid-cols-[auto_1fr] items-center gap-7 p-7">
            <div className="relative grid place-items-center">
              <Ring share={share} />
              <div className="absolute text-center">
                {share === null ? (
                  <CenterIcon className="size-7 text-[var(--dvr-accent-text)]" strokeWidth={1.8} />
                ) : (
                  <div className="font-display text-[22px] font-extrabold tabular-nums leading-none" dir="ltr">{formatNumber(Math.floor(share * 100) / 100, { style: "percent" })}</div>
                )}
              </div>
            </div>
            <div className="min-w-0">
              <div className="flex items-start justify-between gap-4">
                <div className="min-w-0">
                  <h3 className="font-display text-[22px] font-extrabold">{t("dvr.prep.title")}</h3>
                  <p className="mt-1 text-[13px] text-fg-2">{inGame ? t("dvr.prep.game") : t("dvr.prep.launcher")}</p>
                </div>
                <button type="button" onClick={() => setHidden(job.generation)} aria-label={t("dvr.prep.hide")} className="grid size-8 shrink-0 place-items-center rounded-lg text-fg-3 transition hover:bg-white/[0.08] hover:text-fg">
                  <X className="size-4" />
                </button>
              </div>
              <ol className="mt-5 flex items-center gap-2">
                {steps.map((s, i) => {
                  const done = i < step
                  const now = i === step
                  return (
                    <li key={i} className="flex min-w-0 flex-1 items-center gap-2">
                      <span className={cn("grid size-7 shrink-0 place-items-center rounded-full border text-[12px] transition", done ? "border-[var(--dvr-accent)] bg-[var(--dvr-accent)] text-[var(--dvr-on-accent)]" : now ? "border-[var(--dvr-accent)] text-[var(--dvr-accent-text)]" : "border-white/15 text-fg-4")}>
                        {done ? <Check className="size-3.5" /> : <s.icon className="size-3.5" />}
                      </span>
                      <span className={cn("truncate text-[12.5px]", now ? "font-semibold text-fg" : done ? "text-fg-2" : "text-fg-4")}>{s.label}</span>
                      {i < steps.length - 1 && <span className={cn("h-px min-w-4 flex-1", done ? "bg-[var(--dvr-accent)]" : "bg-white/10")} />}
                    </li>
                  )
                })}
              </ol>
              <div className="mt-5 flex flex-wrap items-center gap-x-5 gap-y-2 text-[12.5px] text-fg-2">
                {progress?.total ? <span className="tabular-nums">{t("dvr.prep.count", { done: formatNumber(progress.done), total: formatNumber(progress.total) })}</span> : null}
                {left !== null ? <span className="inline-flex items-center gap-1.5 text-fg"><Clock className="size-3.5" />{t("dvr.prep.left", { count: left })}</span> : elapsed > 0 ? <span className="inline-flex items-center gap-1.5"><Clock className="size-3.5" />{t("dvr.prep.elapsed", { count: elapsed })}</span> : null}
              </div>
              <ul className="mt-4 space-y-1 border-t border-white/[0.07] pt-3 text-[12px] text-fg-3">
                {job?.memory_low && <li className="font-semibold text-[#ffcf6b]">{t("dvr.prep.memoryLow")}</li>}
                <li>{t("dvr.prep.keepOpen")}</li>
                <li>{t("dvr.prep.later")}</li>
                {nvidia && <li>{t("dvr.prep.nvidiaCache")}</li>}
              </ul>
            </div>
          </div>
        </motion.section>
      )}
    </AnimatePresence>
  )
}
