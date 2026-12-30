import { useState } from "react"
import { TriangleAlert, X } from "lucide-react"
import { useT } from "@/i18n"
import { run, useStore } from "@/lib/store"
import type { EngineView, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { lastJob } from "./port-job"

export const backToStable = (repo: string) => run({ type: "set_project_engine", repo, native: false })

export const ltr = (text: string) => `\u2066${text}\u2069`

export function shortOfRoom(engine: EngineView) {
  return !engine.ready && engine.free_gb !== null && engine.free_gb < engine.needs_gb
}

function Pick({ on, name, note, badge, onPick }: { on: boolean; name: string; note?: string; badge?: string; onPick: () => void }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={on}
      onClick={onPick}
      className={cn("flex min-w-0 flex-1 flex-col rounded-[12px] border px-4 py-3 text-start transition-colors outline-none focus-visible:shadow-[0_0_0_2px_var(--color-focus)]", on ? "border-[var(--dvr-accent)] bg-white/[0.07]" : "border-white/10 hover:border-white/25")}
    >
      <span className="flex flex-wrap items-baseline gap-x-2.5">
        <span className={cn("text-[15px] font-bold", on ? "text-fg" : "text-fg-2")}>{name}</span>
        {badge && <span className="text-[12px] font-semibold text-[#f6cf7f]">{badge}</span>}
      </span>
      {note && <span className="mt-0.5 text-[12.5px] leading-[17px] text-fg-3">{note}</span>}
    </button>
  )
}

export function EngineChoice({ project: p, onChange }: { project: Project; onChange?: () => void }) {
  const t = useT()
  const engine = p.engine
  if (!engine) return null
  const pick = (native: boolean) => {
    if (native !== engine.native) void run({ type: "set_project_engine", repo: p.repo, native }).then(onChange)
  }
  const prepared = engine.ready ? t("dvr.engine.ready") : !engine.made ? t("dvr.engine.first", { needs: engine.needs_gb, drive: ltr(engine.drive) }) : t("dvr.engine.again")
  return (
    <section className="space-y-3">
      <h3 id={`engine-${p.repo}`} className="px-1 text-body font-semibold text-fg">{t("dvr.engine.title")}</h3>
      <div role="radiogroup" aria-labelledby={`engine-${p.repo}`} className="flex gap-2.5">
        <Pick on={!engine.native} name={t("dvr.engine.stable")} note={t("dvr.engine.stableHint")} onPick={() => pick(false)} />
        <Pick on={engine.native} name={t("dvr.engine.native")} badge={t("dvr.engine.trial")} onPick={() => pick(true)} />
      </div>
      <div className="space-y-1.5 px-1 text-[12.5px] leading-relaxed text-fg-3">
        <p>{t("dvr.engine.about")}</p>
        {engine.there && <p>{prepared}</p>}
        {engine.there && shortOfRoom(engine) && <p className="font-semibold text-[#f6cf7f]">{t("dvr.engine.free", { drive: ltr(engine.drive), free: engine.free_gb ?? 0 })}</p>}
        <p>{t("dvr.engine.safe")}</p>
        {!engine.there && <p role="alert" className="font-semibold text-[#f6cf7f]">{t("dvr.engine.missing", { files: ltr(engine.missing.length > 0 ? engine.missing.join(", ") : "native") })}</p>}
      </div>
    </section>
  )
}

export function EngineNote({ p }: { p: Project }) {
  const t = useT()
  const job = useStore((s) => lastJob(p, s.snap?.job ?? null))
  const [hidden, setHidden] = useState<number | null>(null)
  const why = job?.native?.unused
  if (!job || !why || hidden === job.generation || job.problem?.group === "native_engine") return null
  return (
    <div role="status" className="mt-5 max-w-[520px] rounded-[18px] border border-[#f6cf7f]/30 bg-[color-mix(in_oklab,var(--dvr-ground),#f6cf7f_8%)] p-5">
      <div className="flex items-start gap-3">
        <TriangleAlert className="mt-0.5 size-5 shrink-0 text-[#f6cf7f]" />
        <div className="min-w-0 flex-1">
          <p className="text-[14px] font-semibold text-fg">{t("dvr.engine.unused")}</p>
          <p className="mt-1 text-[12.5px] leading-relaxed text-fg-2 [overflow-wrap:anywhere]" dir="auto">{why}</p>
          {p.engine?.native && (
            <button type="button" onClick={() => void backToStable(p.repo)} className="mt-3 rounded-[10px] bg-white/[0.12] px-3.5 py-2 text-[13px] font-semibold text-fg transition hover:bg-white/[0.18]">
              {t("dvr.engine.back")}
            </button>
          )}
        </div>
        <button type="button" onClick={() => setHidden(job.generation)} aria-label={t("dvr.problem.dismiss")} title={t("dvr.problem.dismiss")} className="grid size-7 shrink-0 place-items-center rounded-md text-fg-3 transition hover:bg-white/[0.08] hover:text-fg">
          <X className="size-4" />
        </button>
      </div>
    </div>
  )
}
