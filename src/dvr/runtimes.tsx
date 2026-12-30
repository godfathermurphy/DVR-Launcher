import { type CSSProperties, useEffect, useState } from "react"
import { create } from "zustand"
import { useShallow } from "zustand/react/shallow"
import { motion } from "motion/react"
import { AlertTriangle, Boxes, Check, CheckCircle2, Cpu, Download, Gamepad2, Hammer, Layers, Loader2, MonitorCog, RefreshCw, ShieldCheck, Sparkles, Wrench, XCircle } from "lucide-react"
import { Dialog } from "@/components/ui/dialog"
import { requestInstall } from "@/features/dialogs/trust-dialog"
import { useT } from "@/i18n"
import { act } from "@/lib/api"
import { allProjects, run, useStore } from "@/lib/store"
import type { DvrRuntimes, Project, Snapshot } from "@/lib/types"
import { BrandMark, brandOf } from "./brands"
import { cn } from "@/lib/utils"
import { PortArt } from "./art"
import { Card } from "./parts"
import { ActButton, Inside, marks } from "./play-button"

const useRt = create<{ data: DvrRuntimes | null; loading: boolean }>(() => ({ data: null, loading: false }))
let timer: ReturnType<typeof setTimeout> | undefined

export async function refreshRuntimes() {
  useRt.setState({ loading: true })
  try {
    const data = await act<DvrRuntimes>({ type: "dvr_runtimes" })
    useRt.setState({ data })
  } catch {
  } finally {
    useRt.setState({ loading: false })
  }
  clearTimeout(timer)
  const busy = useRt.getState().data?.runtimes.some((r) => r.install?.state === "running")
  const snap = useStore.getState().snap
  const toolsBusy = snap?.job.running && snap.job.stage_kind === "installing_tools"
  if (busy || toolsBusy || snap?.settings.nvidia.busy) timer = setTimeout(() => void refreshRuntimes(), 1500)
}

export function useRuntimes() {
  const state = useRt()
  useEffect(() => {
    if (!useRt.getState().data && !useRt.getState().loading) void refreshRuntimes()
  }, [])
  return state
}

export type NeedLevel = "required" | "recommended" | "optional"

export interface Part {
  id: string
  name: string
  vendor?: string | null
  found: boolean
  need: NeedLevel
  manual: boolean
  busy: boolean
  failed: string | null
  size: number
  detail: string | null
  install: () => void
}

export function buildsFromSource(p: Project) {
  return p.kind === "git" && (!p.release || p.release.kind === "source")
}

function nvidiaCard(snap: Snapshot) {
  return snap.system?.gpus.some((g) => g.vendor === "NVIDIA") ?? false
}

function hasCard(snap: Snapshot, vendor: string) {
  return snap.system?.gpus.some((g) => g.vendor === vendor) ?? false
}

export function allParts(rt: DvrRuntimes | null, snap: Snapshot, t: ReturnType<typeof useT>): Part[] {
  const parts: Part[] = (snap.brand.platform === "windows" ? (rt?.runtimes ?? []) : []).map((r) => ({
    id: r.id,
    name: r.name,
    found: r.found || r.install?.state === "done",
    need: r.vendor && hasCard(snap, r.vendor) ? "recommended" : r.id === "sdl3" ? "recommended" : r.need,
    vendor: r.vendor,
    manual: !r.installable,
    busy: r.install?.state === "running",
    failed: r.install?.state === "failed" ? r.install.error : null,
    size: r.size_mb,
    detail: r.detail,
    install: () => void run({ type: "install_runtime", id: r.id }).then(() => refreshRuntimes()),
  }))
  if (snap.tools) {
    const toolsBusy = snap.job.running && snap.job.stage_kind === "installing_tools"
    parts.push({
      id: "build",
      name: t("dvr.runtime.buildName"),
      found: snap.tools.ready,
      need: "required",
      manual: false,
      busy: !!toolsBusy,
      failed: null,
      size: 2500,
      detail: snap.tools.ready ? null : snap.tools.missing.join(" · "),
      install: () => void run({ type: "install_tools" }).then(() => refreshRuntimes()),
    })
  }
  if (snap.brand.platform === "windows") {
    const nv = snap.settings.nvidia
    parts.push({
      id: "nvidia",
      name: t("dvr.runtime.nvidiaName"),
      vendor: "NVIDIA",
      found: nv.ready,
      need: nvidiaCard(snap) ? "recommended" : "optional",
      manual: false,
      busy: nv.busy,
      failed: !nv.busy && !nv.ready && nv.status ? nv.status : null,
      size: 270,
      detail: nv.busy && nv.total_mb ? `${nv.got_mb} / ${nv.total_mb} MB` : null,
      install: () => void run({ type: "get_nvidia_files" }).then(() => refreshRuntimes()),
    })
  }
  return parts
}

export function partsFor(p: Project, parts: Part[], snap: Snapshot): Part[] {
  const want = new Map<string, NeedLevel>([["d3d12", "required"], ["vcredist", "required"]])
  const agility = parts.find((x) => x.id === "agility")
  if (agility?.need === "required") want.set("agility", "required")
  if (buildsFromSource(p)) want.set("build", "required")
  if (nvidiaCard(snap) && p.gpu.some((g) => /nvidia/i.test(g))) want.set("nvidia", "recommended")
  if (buildsFromSource(p)) want.set("sdl3", "recommended")
  for (const x of parts) if (x.vendor && x.id !== "nvidia" && x.need === "recommended") want.set(x.id, "recommended")
  return parts.filter((x) => want.has(x.id)).map((x) => ({ ...x, need: want.get(x.id)! }))
}

export function missingFor(p: Project, parts: Part[], snap: Snapshot) {
  return partsFor(p, parts, snap).filter((x) => x.need === "required" && !x.found && !x.manual)
}

const useGate = create<{ repo: string | null; after: string | null }>(() => ({ repo: null, after: null }))

export function installWithRuntimes(p: Project) {
  const snap = useStore.getState().snap
  const rt = useRt.getState().data
  if (!snap || !rt || snap.brand.platform !== "windows") return requestInstall(p)
  const parts = allParts(rt, snap, ((k: string) => k) as ReturnType<typeof useT>)
  if (missingFor(p, parts, snap).length === 0) return requestInstall(p)
  useGate.setState({ repo: p.repo, after: null })
}

function useAfterGate() {
  const after = useGate((s) => s.after)
  const { data } = useRuntimes()
  const snap = useStore((s) => s.snap)
  const t = useT()
  useEffect(() => {
    if (!after || !snap) return
    const p = allProjects(snap).find((q) => q.repo === after)
    if (!p) return useGate.setState({ after: null })
    const missing = missingFor(p, allParts(data, snap, t), snap)
    if (missing.some((x) => x.failed)) return useGate.setState({ after: null })
    if (missing.length === 0) {
      useGate.setState({ after: null })
      requestInstall(p)
    }
  }, [after, data, snap, t])
}

export function RuntimeGate() {
  const t = useT()
  useAfterGate()
  const repo = useGate((s) => s.repo)
  const { data } = useRuntimes()
  const snap = useStore((s) => s.snap)
  const p = snap && repo ? allProjects(snap).find((q) => q.repo === repo) : undefined
  if (!p || !snap) return null
  const missing = missingFor(p, allParts(data, snap, t), snap)
  const close = () => useGate.setState({ repo: null })
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && close()}
      title={t("dvr.runtime.gateTitle", { name: p.name })}
      description={t("dvr.runtime.gateLead")}
      footer={
        <div className="flex w-full flex-wrap gap-2">
          <button
            type="button"
            className="flex h-10 flex-1 items-center justify-center gap-2 rounded-xl dvr-primary px-4 text-[14px] font-semibold text-[var(--dvr-on-accent)] hover:brightness-110"
            onClick={() => {
              missing.forEach((x) => x.install())
              useGate.setState({ repo: null, after: p.repo })
            }}
          >
            <Download className="size-4" />{t("dvr.runtime.gateInstall")}
          </button>
          <button type="button" className="h-10 rounded-xl border border-white/10 px-3 text-[13px] hover:bg-white/[0.06]" onClick={() => { close(); requestInstall(p) }}>{t("dvr.runtime.gateAnyway")}</button>
          <button type="button" className="h-10 rounded-xl px-3 text-[13px] text-fg-3 hover:text-fg" onClick={close}>{t("dvr.runtime.gateCancel")}</button>
        </div>
      }
    >
      <ul className="space-y-2">
        {missing.map((x) => (
          <li key={x.id} className="flex items-start gap-3 rounded-xl border border-white/[0.08] bg-white/[0.03] p-3">
            <PartIcon id={x.id} className="mt-0.5 size-4 text-[var(--dvr-accent-text)]" />
            <div className="min-w-0 flex-1">
              <div className="text-[13px] font-semibold rtl:text-right" dir="ltr">{x.name}</div>
              <div className="text-[12px] text-fg-3">{t(`dvr.runtime.what.${x.id}` as "dvr.runtime.what.vcredist")}</div>
            </div>
            {x.size > 0 && <span className="text-[11px] text-fg-3">{t("dvr.runtime.size", { n: x.size })}</span>}
          </li>
        ))}
      </ul>
      <p className="mt-3 text-[12px] text-fg-3">{t("dvr.runtime.waitThenPort")}</p>
    </Dialog>
  )
}

function PartIcon({ id, className, vendor, small = false }: { id: string; className?: string; vendor?: string | null; small?: boolean }) {
  const brand = brandOf(vendor ?? (id.startsWith("dlss") ? "NVIDIA" : null))
  if (brand) return <BrandMark brand={brand} className={cn("h-auto shrink-0", small ? "w-4" : "w-[22px]")} />
  const Icon = id === "d3d12" ? MonitorCog : id === "vcredist" ? Boxes : id === "agility" ? Layers : id === "dotnet8" ? Cpu : id === "directx9" ? Sparkles : id === "build" ? Hammer : id === "sdl3" ? Gamepad2 : Wrench
  return <Icon className={className} aria-hidden />
}

export function PartState({ x, compact = false }: { x: Part; compact?: boolean }) {
  const t = useT()
  if (x.busy) return <span className="inline-flex items-center gap-1.5 text-[12px] text-[var(--dvr-accent-text)]"><Loader2 className="size-3.5 animate-spin" />{t("dvr.runtime.installing")}</span>
  if (x.found) return <span className="inline-flex items-center gap-1.5 text-[12px] text-[#7ee6bf]"><CheckCircle2 className="size-3.5" />{t("dvr.runtime.found")}</span>
  if (x.manual) return <span className="inline-flex items-center gap-1.5 text-[12px] text-[#f6cf7f]"><AlertTriangle className="size-3.5" />{t("dvr.runtime.manual")}</span>
  if (compact) return <span className="inline-flex items-center gap-1.5 text-[12px] text-[#ff9aa4]"><XCircle className="size-3.5" />{t("dvr.runtime.notFound")}</span>
  return (
    <ActButton className="shrink-0" icon={Download} text={t("dvr.runtime.install")} onClick={x.install} />
  )
}

function PartRow({ x, i }: { x: Part; i: number }) {
  const t = useT()
  return (
    <motion.div
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ delay: i * 0.04 }}
      className="flex items-center gap-4 dvr-card rounded-[16px] px-5 py-4"
    >
      <div className="grid size-10 shrink-0 place-items-center rounded-lg bg-white/[0.05]">
        <PartIcon id={x.id} vendor={x.vendor} className="size-[18px] text-fg-2" />
      </div>
      <div className="min-w-0 flex-1">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-[14px] font-semibold" dir="ltr">{x.name}</span>
          <span className={cn("rounded-md px-1.5 py-0.5 text-[10.5px]", x.need === "required" ? "bg-[rgb(var(--dvr-accent-rgb)/0.20)] text-[var(--dvr-accent-text)]" : x.need === "recommended" ? "bg-[#f2b33d]/12 text-[#f6cf7f]" : "bg-white/[0.06] text-fg-3")}>{t(`dvr.runtime.need.${x.need}`)}</span>
          {x.detail && <span className="text-[11px] text-fg-3" dir="ltr">{x.detail}</span>}
        </div>
        <div className="mt-0.5 text-[12.5px] text-fg-3">{t(`dvr.runtime.what.${x.id}` as "dvr.runtime.what.vcredist")}</div>
        {x.failed && <div className="mt-1 text-[11.5px] text-[#ff9aa4]" dir="auto">{t("dvr.runtime.failed")}: {x.failed}</div>}
      </div>
      <div className="flex shrink-0 flex-col items-end gap-1">
        <PartState x={x} />
        {!x.found && !x.manual && x.size > 0 && <span className="text-[11px] text-fg-4">{t("dvr.runtime.size", { n: x.size })}</span>}
      </div>
    </motion.div>
  )
}

const isGap = (x: Part) => !x.found && !x.manual && x.need !== "optional"
const SLOT = "M1 1H34L43 10V43H10L1 34Z"

export function slotState(x: Pick<Part, "found" | "busy" | "failed">): "empty" | "busy" | "done" | "failed" {
  if (x.found) return "done"
  if (x.busy) return "busy"
  return x.failed ? "failed" : "empty"
}

function Slot({ x }: { x: Part }) {
  const state = slotState(x)
  return (
    <span className="relative grid size-11 shrink-0 place-items-center" title={x.name}>
      <svg viewBox="0 0 44 44" aria-hidden className="absolute inset-0 size-full rtl:-scale-x-100">
        <path d={SLOT} strokeWidth="1.5" strokeDasharray={state === "empty" || state === "busy" ? "4.5 3.5" : undefined} className={cn("transition-[fill] duration-300", state === "done" ? "fill-white stroke-white" : state === "failed" ? "fill-[#ff5f6d]/20 stroke-[#ff9aa4]" : "fill-white/[0.05] stroke-white/45 group-hover/gaps:stroke-white/80")} />
      </svg>
      <span className="relative grid place-items-center">
        {state === "done" ? <Check strokeWidth={3} className="size-5 text-[var(--dvr-accent)]" /> : state === "busy" ? <Loader2 className="size-5 animate-spin text-white" /> : <PartIcon id={x.id} vendor={x.vendor} className="size-5 text-white" />}
      </span>
    </span>
  )
}

function FillGaps({ parts }: { parts: Part[] }) {
  const t = useT()
  const [batch, setBatch] = useState<string[] | null>(null)
  const slots = parts.filter((x) => (batch ? batch.includes(x.id) : isGap(x))).sort((a, b) => Number(b.found) - Number(a.found))
  const busy = slots.some((x) => x.busy)
  const done = slots.filter((x) => x.found).length
  const open = slots.filter((x) => isGap(x) && !x.busy)
  const size = open.reduce((sum, x) => sum + x.size, 0)
  const working = !!batch && (busy || done < slots.length) && !slots.some((x) => x.failed && !x.busy)
  useEffect(() => {
    if (!batch || busy) return
    const timer = setTimeout(() => setBatch(null), 3000)
    return () => clearTimeout(timer)
  }, [batch, busy, done])
  if (slots.length === 0) return null
  const now = slots.find((x) => x.busy)
  const detail = working ? [now?.name, `${done} / ${slots.length}`].filter(Boolean).join(" · ") : [slots.map((x) => x.name).join(", "), size > 0 ? t("dvr.runtime.size", { n: size }) : null].filter(Boolean).join(" · ")
  const face = (
    <span className="flex min-w-0 flex-1 items-center gap-4 px-6 text-start">
      <span className="flex shrink-0 gap-1.5">{slots.slice(0, 5).map((x) => <Slot key={x.id} x={x} />)}</span>
      <span className="min-w-0 flex-1 leading-tight">
        <span className="block truncate font-display text-[19px] font-extrabold">{working ? t("dvr.runtime.installing") : t("dvr.runtime.installMissing")}</span>
        <span className="mt-1 block truncate text-[12.5px] opacity-80"><bdi>{detail}</bdi></span>
      </span>
      <span className="grid size-11 shrink-0 place-items-center">{working ? <Loader2 className="size-6 animate-spin" /> : <Download strokeWidth={2.2} className="size-6 transition-transform duration-300 group-hover/gaps:translate-y-0.5" />}</span>
    </span>
  )
  const cut = { compact: true, fill: working ? ("share" as const) : ("hover" as const), share: slots.length ? done / slots.length : 0, light: working ? ("always" as const) : ("sometimes" as const), children: face }
  const look = marks(cut)
  return (
    <button
      type="button"
      aria-label={t("dvr.runtime.installMissing")}
      aria-busy={working}
      disabled={working}
      onClick={() => {
        setBatch(slots.map((x) => x.id))
        open.forEach((x) => x.install())
      }}
      {...look}
      style={{ ...look.style, "--dvr-corner": "18px", opacity: 1 } as CSSProperties}
      className="dvr-cut group/gaps mt-5 flex h-[84px] w-full"
    >
      <Inside {...cut} />
    </button>
  )
}

export function DvrRuntime() {
  const t = useT()
  const { data, loading } = useRuntimes()
  const snap = useStore((s) => s.snap)!
  const parts = allParts(data, snap, t)
  const ports = useStore(useShallow((s) => (s.snap ? allProjects(s.snap).filter((p) => p.installed || p.repo === s.snap!.selected) : [])))
  const missing = parts.filter(isGap)
  return (
    <div className="grid grid-cols-[1.35fr_1fr] gap-6 p-8 pt-4">
      <div className="space-y-4">
        <section>
          <div className="flex items-center gap-3">
            {missing.length ? <AlertTriangle className="size-6 text-[#f6cf7f]" /> : <ShieldCheck className="size-6 text-[#7ee6bf]" />}
            <div className="min-w-0 flex-1">
              <h1 className="font-display text-[40px] tracking-[-0.02em] font-extrabold leading-none">{data || snap.brand.platform !== "windows" ? (missing.length ? t("dvr.runtime.missing", { n: missing.length }) : t("dvr.runtime.allGood")) : t("dvr.runtime.checking")}</h1>
            </div>
            <button type="button" onClick={() => void refreshRuntimes()} aria-label={t("dvr.runtime.recheck")} className="grid size-10 place-items-center rounded-xl border border-white/10 text-fg-2 hover:bg-white/[0.06]">
              <RefreshCw className={cn("size-4", loading && "animate-spin")} />
            </button>
          </div>
          <FillGaps parts={parts} />
        </section>
        <div className="space-y-2.5">
          {data === null && loading ? (
            <div className="flex items-center gap-2 p-6 text-fg-3"><Loader2 className="size-4 animate-spin" />{t("dvr.runtime.checking")}</div>
          ) : (
            parts
              .slice()
              .sort((a, b) => Number(a.found) - Number(b.found) || ["required", "recommended", "optional"].indexOf(a.need) - ["required", "recommended", "optional"].indexOf(b.need))
              .map((x, i) => <PartRow key={x.id} x={x} i={i} />)
          )}
        </div>
      </div>
      <Card title={t("dvr.runtime.perPort")} icon={Layers} className="self-start">
        {ports.length === 0 ? (
          <p className="py-6 text-center text-[13px] text-fg-3">{t("dvr.runtime.noPorts")}</p>
        ) : (
          <div className="space-y-3">
            {ports.map((p) => {
              const need = partsFor(p, parts, snap)
              const short = need.filter((x) => !x.found && x.need === "required")
              return (
                <div key={p.repo} className="overflow-hidden rounded-[16px] border border-white/[0.08]">
                  <div className="relative h-[74px]">
                    <PortArt p={p} className="absolute inset-0" avatar={false} />
                    <div className="absolute inset-x-3 bottom-2 flex items-end justify-between gap-2">
                      <span className="truncate font-display text-[16px] font-bold" dir="ltr">{p.name}</span>
                      <span className={cn("shrink-0 rounded-md px-2 py-0.5 text-[11px]", short.length ? "bg-[#ff5f6d]/20 text-[#ffb3ba]" : "bg-[#35d49a]/18 text-[#9ff0d2]")}>
                        {short.length ? t("dvr.runtime.notReady", { n: short.length }) : t("dvr.runtime.ready")}
                      </span>
                    </div>
                  </div>
                  <ul className="divide-y divide-white/[0.05] bg-white/[0.02]">
                    {need.map((x) => (
                      <li key={x.id} className="flex items-center justify-between gap-2 px-3 py-2 text-[12.5px]">
                        <span className="flex min-w-0 items-center gap-2 text-fg-2"><PartIcon id={x.id} vendor={x.vendor} small className="size-3.5 shrink-0 text-[var(--dvr-accent-text)]" /><span className="truncate" dir="ltr">{x.name}</span></span>
                        <PartState x={x} compact />
                      </li>
                    ))}
                  </ul>
                </div>
              )
            })}
          </div>
        )}
      </Card>
    </div>
  )
}
