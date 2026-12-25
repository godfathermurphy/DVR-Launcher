import type { ReactNode } from "react"
import { useEffect, useMemo, useState } from "react"
import { useShallow } from "zustand/react/shallow"
import { motion } from "motion/react"
import { CheckCircle2, CircleHelp, CircuitBoard, Cpu, FolderSearch, Gpu, HardDrive, Lightbulb, MemoryStick, Monitor, MonitorCog, ShieldAlert, TriangleAlert } from "lucide-react"
import { useT } from "@/i18n"
import { assess, type Level } from "@/lib/compat"
import { UPLOAD_HEAPS_BUILD } from "@/lib/hardware"
import { act } from "@/lib/api"
import { allProjects, run, useStore } from "@/lib/store"
import type { FoundSpot, Hardware, ImportedSettings, PcCheck, SystemInfo } from "@/lib/types"
import { BrandMark, brandOf, shortChip, type Brand } from "./brands"
import { cn } from "@/lib/utils"
import { Card } from "./parts"
import { carriedSettings } from "./found"
import { useRuntimes } from "./runtimes"

const LEVEL_ORDER: Record<Level, number> = { good: 0, close: 1, concern: 2, unknown: 3 }

const NO_SPOTS: FoundSpot[] = []
const NO_KITS: { id: string; from: string }[] = []
const NO_IMPORTS: ImportedSettings[] = []

function LevelIcon({ level }: { level: Level }) {
  if (level === "good") return <CheckCircle2 className="size-4 shrink-0 text-[#35d49a]" />
  if (level === "close") return <TriangleAlert className="size-4 shrink-0 text-[#f2b33d]" />
  if (level === "concern") return <ShieldAlert className="size-4 shrink-0 text-[#ff5f6d]" />
  return <CircleHelp className="size-4 shrink-0 text-fg-3" />
}

function Spec({ icon: Icon, label, value, sub, maker }: { icon: typeof Cpu; label: string; value: ReactNode; sub?: ReactNode; maker?: Brand | null }) {
  return (
    <div className="dvr-card p-5">
      <div className="flex items-center gap-2 text-[12px] text-fg-3"><Icon className="size-4 text-[var(--dvr-accent-text)]" />{label}{maker && <BrandMark brand={maker} className="ms-auto text-[15px]" />}</div>
      <div className="mt-2 truncate text-[15px] font-semibold">{value}</div>
      {sub && <div className="mt-1 text-[12px] text-fg-3">{sub}</div>}
    </div>
  )
}

function Feature({ ok, label }: { ok: boolean | null; label: string }) {
  const t = useT()
  return (
    <div className="flex items-center justify-between gap-3 border-b border-dashed border-white/[0.07] py-2 text-[13px] last:border-0">
      <span className="text-fg-2">{label}</span>
      <span className={cn("rounded-md px-2 py-0.5 text-[11px]", ok === true ? "bg-[#35d49a]/12 text-[#7ee6bf]" : ok === false ? "bg-[#ff5f6d]/12 text-[#ff9aa4]" : "bg-white/[0.06] text-fg-3")}>
        {ok === true ? t("dvr.myPc.yes") : ok === false ? t("dvr.myPc.no") : t("dvr.myPc.unknown")}
      </span>
    </div>
  )
}

function SetupChecks() {
  const t = useT()
  const [checks, setChecks] = useState<PcCheck[] | null>(null)
  const [fixes, setFixes] = useState<Partial<Record<PcCheck["id"], "busy" | "done">>>({})
  const fix = async (id: PcCheck["id"], what: NonNullable<PcCheck["fix"]>) => {
    setFixes((s) => ({ ...s, [id]: "busy" }))
    const done = await run<boolean>({ type: "pc_fix", id: what })
    setFixes((s) => ({ ...s, [id]: done ? "done" : undefined }))
  }
  useEffect(() => {
    void act<PcCheck[]>({ type: "pc_checks" }).then(setChecks).catch(() => setChecks([]))
  }, [])
  if (!checks || checks.length === 0) return null
  return (
    <Card title={t("dvr.checks.title")} icon={ShieldAlert}>
      <div className="space-y-2.5">
        {checks.map((c) => (
          <div key={c.id} className="flex items-start gap-2.5 text-[13px]">
            {c.status === "ok" ? <CheckCircle2 className="mt-0.5 size-4 shrink-0 text-[#7ee6bf]" /> : c.status === "warn" ? <TriangleAlert className="mt-0.5 size-4 shrink-0 text-[#f6cf7f]" /> : <CircleHelp className="mt-0.5 size-4 shrink-0 text-fg-3" />}
            <div className="min-w-0 flex-1">
              <div className="text-fg-2">{t(`dvr.checks.${c.id}.title`)}</div>
              <div className="text-[12px] text-fg-3">{fixes[c.id] === "done" ? t("dvr.checks.fixed") : t(`dvr.checks.${c.id}.${c.status}`, { value: c.value ?? "", port: c.port ?? "" })}</div>
            </div>
            {c.fix && fixes[c.id] !== "done" && (
              <button type="button" disabled={fixes[c.id] === "busy"} onClick={() => c.fix && void fix(c.id, c.fix)} className="h-8 shrink-0 rounded-lg bg-white/[0.08] px-3 text-[12px] font-semibold text-fg transition hover:bg-white/[0.14] disabled:opacity-60">
                {fixes[c.id] === "busy" ? t("dvr.checks.fixing") : t("dvr.checks.fix")}
              </button>
            )}
          </div>
        ))}
      </div>
    </Card>
  )
}

type Tip = { key: string; text: string }

export function pcTips(sys: SystemInfo | null, t: ReturnType<typeof useT>): Tip[] {
  const hw = sys?.hardware
  const m = hw?.memory
  const out: Tip[] = []
  const now = m?.configured_mhz ?? m?.speed_mhz ?? null
  if (m && now && m.rated_mhz && m.rated_mhz >= now + 200) out.push({ key: "xmp", text: t("dvr.myPc.tipXmp", { now, rated: m.rated_mhz }) })
  if (m && m.channels === 1) out.push({ key: "single", text: t("dvr.myPc.tipSingle") })
  if (m && m.mixed) out.push({ key: "mixed", text: t("dvr.myPc.tipMixed", { parts: m.parts.join(" + ") }) })
  const fixed = (hw?.disks ?? []).filter((d) => d.kind !== "USB")
  if (fixed.length > 0 && !fixed.some((d) => d.kind.includes("SSD"))) out.push({ key: "ssd", text: t("dvr.myPc.tipNoSsd") })
  return out
}

function memoryLine(hw: Hardware | undefined, t: ReturnType<typeof useT>) {
  const m = hw?.memory
  if (!m) return null
  const channels = m.channels === 1 ? t("dvr.myPc.channelsOne") : m.channels === 2 ? t("dvr.myPc.channelsTwo") : m.channels ? t("dvr.myPc.channelsMany", { n: m.channels }) : null
  return [t("dvr.myPc.memorySub", { sticks: m.sticks, channels: channels ?? "" }).replace(/ · $/, ""), m.makers.join(", ")].filter(Boolean).join(" · ")
}

function FoundElsewhere() {
  const t = useT()
  const spots = useStore((s) => s.snap?.found_elsewhere ?? NO_SPOTS)
  const kits = useStore((s) => s.snap?.kits_elsewhere ?? NO_KITS)
  const imported = useStore((s) => s.snap?.imported_from ?? NO_IMPORTS)
  const runtimes = useRuntimes().data?.runtimes ?? []
  if (spots.length === 0 && kits.length === 0) return null
  const kitName = (id: string) => runtimes.find((r) => r.id === id)?.name ?? id
  return (
    <Card title={t("dvr.myPc.found")} icon={FolderSearch}>
      <p className="mb-3 text-[12px] text-fg-3">{t("dvr.myPc.foundHint")}</p>
      <div className="space-y-2">
        {spots.map((s) => {
          const carried = carriedSettings(imported, s, (fps) => t("dvr.myPc.carriedFps", { fps }))
          const keys = s.controls ?? s.bindings
          return (
            <div key={s.folder} className="rounded-xl border border-white/[0.06] bg-white/[0.02] px-3 py-2.5">
              <div className="flex items-center gap-2 text-[13px] font-semibold"><CheckCircle2 className="size-4 shrink-0 text-[#7ee6bf]" /><bdi dir="ltr">{s.label}</bdi>{s.version && <span className="rounded-md bg-white/[0.06] px-1.5 py-0.5 text-[11px] text-fg-2" dir="ltr">{s.version}</span>}</div>
              <div className="mt-1 truncate text-[11.5px] text-fg-3" dir="ltr" title={s.folder}>{s.launcher || t("dvr.home.fromPc")} · {s.folder}</div>
              {carried && <div className="mt-1 truncate text-[11.5px] text-fg-2" title={carried}>{t("dvr.myPc.foundCarried", { list: carried })}</div>}
              {keys && <div className="mt-0.5 truncate text-[11.5px] text-fg-3" title={keys}>{t("dvr.myPc.foundKeys", { path: keys })}</div>}
              {s.mods && <div className="mt-0.5 truncate text-[11.5px] text-fg-3" title={s.mods}>{t("dvr.myPc.foundMods", { path: s.mods })}</div>}
            </div>
          )
        })}
        {kits.map((k) => (
          <div key={k.id} className="flex items-center gap-2 text-[12.5px] text-fg-2"><CheckCircle2 className="size-4 shrink-0 text-[#7ee6bf]" />{t("dvr.myPc.foundKit", { name: kitName(k.id), from: k.from })}</div>
        ))}
      </div>
    </Card>
  )
}

function Tips({ sys }: { sys: SystemInfo | null }) {
  const t = useT()
  if (!sys?.hardware) return null
  const tips = pcTips(sys, t)
  return (
    <Card title={t("dvr.myPc.tips")} icon={Lightbulb}>
      {tips.length === 0 ? (
        <div className="flex items-center gap-2 text-[13px] text-[#7ee6bf]"><CheckCircle2 className="size-4" />{t("dvr.myPc.tipNone")}</div>
      ) : (
        <div className="space-y-2.5">
          {tips.map((tip) => (
            <div key={tip.key} className="flex items-start gap-2.5 text-[13px] leading-relaxed text-fg-2"><TriangleAlert className="mt-0.5 size-4 shrink-0 text-[#f6cf7f]" /><span>{tip.text}</span></div>
          ))}
        </div>
      )}
    </Card>
  )
}

export function DvrPc() {
  const t = useT()
  const sys = useStore((s) => s.snap?.system ?? null)
  const items = useStore(useShallow((s) => (s.snap ? allProjects(s.snap).filter((p) => !p.listing.nuked) : [])))
  const judged = useMemo(
    () => items.map((p) => ({ p, a: assess(p, sys) })).sort((x, y) => LEVEL_ORDER[x.a.level] - LEVEL_ORDER[y.a.level] || (y.p.listing.stars ?? 0) - (x.p.listing.stars ?? 0)),
    [items, sys],
  )
  const gpu = sys?.gpus[0] ?? null
  const hw = sys?.hardware
  const mem = hw?.memory ?? null
  const gb = (n: number | null | undefined) => (n ? t("dvr.pc.gb", { n: Math.round(n) }) : t("dvr.pc.unknown"))
  const g = sys?.graphics ?? null
  const build = g?.windows_build ?? null
  const counts = judged.reduce<Record<Level, number>>((c, j) => ({ ...c, [j.a.level]: c[j.a.level] + 1 }), { good: 0, close: 0, concern: 0, unknown: 0 })
  return (
    <div className="space-y-5 p-8 pt-4">
      <h1 className="font-display text-[40px] tracking-[-0.02em] font-extrabold leading-none">{t("dvr.nav.pc")}</h1>
      <div className="grid grid-cols-[repeat(4,minmax(0,1fr))] gap-3">
        <Spec icon={Cpu} label={t("dvr.pc.cpu")} value={<bdi dir="ltr" title={sys?.cpu ?? undefined}>{shortChip(sys?.cpu) ?? t("dvr.pc.unknown")}</bdi>} sub={hw?.cpu_physical && sys?.cpu_cores ? [t("dvr.myPc.coresThreads", { n: hw.cpu_physical, threads: sys.cpu_cores }), hw.cpu_mhz ? t("dvr.myPc.upTo", { n: (hw.cpu_mhz / 1000).toFixed(1) }) : null].filter(Boolean).join(" · ") : sys?.cpu_cores ? t("dvr.myPc.cores", { n: sys.cpu_cores }) : null} maker={brandOf(sys?.cpu, true)} />
        <Spec icon={Gpu} label={t("dvr.pc.gpu")} value={<bdi dir="ltr" title={gpu?.name ?? undefined}>{shortChip(gpu?.name) ?? t("dvr.pc.unknown")}</bdi>} sub={gpu?.vram_gb ? t("dvr.myPc.vram", { size: gb(gpu.vram_gb) }) : null} maker={brandOf(gpu?.name ?? gpu?.vendor)} />
        <Spec icon={MemoryStick} label={t("dvr.pc.ram")} value={<bdi dir="ltr">{[gb(sys?.ram_gb), mem?.kind, (mem?.configured_mhz ?? mem?.speed_mhz) ? `${mem?.configured_mhz ?? mem?.speed_mhz} MHz` : null].filter(Boolean).join(" · ")}</bdi>} sub={memoryLine(hw, t) ?? (sys?.commit_limit_gb ? t("dvr.myPc.commit", { size: gb(sys.commit_limit_gb) }) : null)} />
        <Spec icon={MonitorCog} label={t("dvr.myPc.system")} value={<bdi dir="ltr">{sys?.os_version ?? t("dvr.pc.unknown")}</bdi>} sub={build ? t("dvr.myPc.build", { n: build }) : null} />
      </div>
      {hw && (
        <div className="grid grid-cols-3 gap-3">
          <Spec icon={HardDrive} label={t("dvr.myPc.storage")} value={<bdi dir="ltr">{hw.disks.filter((d) => d.kind !== "USB").map((d) => d.kind).filter((k, i, a) => a.indexOf(k) === i).join(" + ") || t("dvr.pc.unknown")}</bdi>} sub={<bdi dir="ltr">{hw.disks.filter((d) => d.kind !== "USB").map((d) => d.name).join(" · ")}</bdi>} />
          <Spec icon={Monitor} label={t("dvr.myPc.screen")} value={<bdi dir="ltr">{hw.screen ? `${hw.screen.width} × ${hw.screen.height}${hw.screen.hz ? ` · ${hw.screen.hz} Hz` : ""}` : t("dvr.pc.unknown")}</bdi>} />
          <Spec icon={CircuitBoard} label={t("dvr.myPc.board")} value={<bdi dir="ltr" title={hw.board ?? undefined}>{hw.board ?? t("dvr.pc.unknown")}</bdi>} />
        </div>
      )}
      <div className="grid grid-cols-[minmax(0,5fr)_minmax(0,6fr)] gap-4">
        <div className="space-y-4">
          <Card title={t("dvr.myPc.features")} icon={Monitor}>
            <Feature ok={g?.mesh_shaders ?? null} label={t("dvr.myPc.mesh")} />
            <Feature ok={g?.upload_heaps ?? null} label={t("dvr.myPc.rebar")} />
            <Feature ok={build === null ? null : build >= UPLOAD_HEAPS_BUILD} label={t("dvr.myPc.windows24h2")} />
            <div className="mt-3 text-[12px] text-fg-3">{g?.shader_model ? t("dvr.myPc.shaderModel", { sm: g.shader_model }) : null}</div>
          </Card>
          <Tips sys={sys} />
          <SetupChecks />
          <FoundElsewhere />
        </div>
        <Card
          title={t("dvr.myPc.verdicts")}
          icon={CheckCircle2}
          aside={<span className="text-[11px] text-fg-3">{t("dvr.myPc.summary", { good: counts.good, close: counts.close, concern: counts.concern })}</span>}
        >
          <div className="max-h-[420px] space-y-1.5 overflow-y-auto pe-1">
            {judged.map(({ p, a }, i) => (
              <motion.div
                key={p.repo}
                initial={{ opacity: 0, y: 4 }}
                animate={{ opacity: 1, y: 0 }}
                transition={{ delay: Math.min(i, 12) * 0.025 }}
                className="flex items-start gap-3 rounded-xl border border-white/[0.06] bg-white/[0.02] px-3 py-2.5"
              >
                <LevelIcon level={a.level} />
                <div className="min-w-0 flex-1">
                  <div className="flex items-baseline gap-2">
                    <span className="truncate font-semibold" dir="ltr">{p.name}</span>
                    <span className="truncate text-[12px] text-fg-3" dir="auto">{a.headline}</span>
                  </div>
                  {a.warning && <div className="mt-0.5 text-[12px] text-[#f6cf7f]" dir="auto">{a.warning}</div>}
                </div>
              </motion.div>
            ))}
          </div>
        </Card>
      </div>
    </div>
  )
}
