import type { ReactNode } from "react"
import { useShallow } from "zustand/react/shallow"
import { Cpu, Download, Loader2, Play, Settings2 } from "lucide-react"
import { actionState, startPlay } from "@/features/library/primary-action"
import { useT } from "@/i18n"
import type { Project } from "@/lib/types"
import { useAlias, useSelected, useStore } from "@/lib/store"
import { cn } from "@/lib/utils"
import { installWithRuntimes } from "./runtimes"

export function Card({ title, icon: Icon, className, children, aside }: { title: string; icon: typeof Cpu; className?: string; children: ReactNode; aside?: ReactNode }) {
  return (
    <section className={cn("relative rounded-2xl bg-white/[0.035] p-5", className)}>
      <div className="relative mb-4 flex items-center gap-2 text-[11.5px] font-semibold uppercase tracking-[0.14em] text-fg-3">
        <Icon className="size-3.5" aria-hidden />
        <span>{title}</span>
        {aside && <span className="ms-auto">{aside}</span>}
      </div>
      <div className="relative">{children}</div>
    </section>
  )
}

export function usePlayed(): Project | null {
  const selected = useSelected()
  const firstInstalled = useStore((s) => s.snap?.list.items.find((p) => p.installed) ?? null)
  return selected?.installed ? selected : (firstInstalled ?? selected)
}

export function MainButton({ p, compact = false }: { p: Project; compact?: boolean }) {
  const t = useT()
  const alias = useAlias()
  const open = useStore((s) => s.open)
  const state = useStore(useShallow((s) => actionState(p.update ? { ...p, update: null } : p, s.snap!, (q) => alias(q).name)))
  const base = (compact ? "relative flex h-10 flex-1 text-[14px]" : "relative flex h-14 flex-1 text-[17px]") + " items-center justify-center gap-2.5 overflow-hidden rounded-[14px] font-bold text-white transition active:scale-[0.99]"
  const fill = "dvr-primary hover:brightness-110"
  switch (state.kind) {
    case "play":
      return <button type="button" className={cn(base, fill)} onClick={() => void startPlay(p.repo)}><Play className="size-5 fill-current" />{t("dvr.ready.play")}</button>
    case "install":
      return <button type="button" className={cn(base, fill)} onClick={() => installWithRuntimes(p)}><Download className="size-5" />{t("dvr.ready.install")}</button>
    case "setup":
      return <button type="button" className={cn(base, fill)} onClick={() => open({ kind: "setup", repo: p.repo })}><Settings2 className="size-5" />{t("dvr.ready.settings")}</button>
    default:
      return <div className={cn(base, "bg-white/[0.06] text-fg-2")}><Loader2 className="size-5 animate-spin" />{t("dvr.ready.busy")}</div>
  }
}

