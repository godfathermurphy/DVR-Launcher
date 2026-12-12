import type { ReactNode } from "react"
import { useEffect, useMemo, useState } from "react"
import { useShallow } from "zustand/react/shallow"
import { motion } from "motion/react"
import { CheckCircle2, CircleHelp, Cpu, HardDrive, MemoryStick, Monitor, ShieldAlert, TriangleAlert } from "lucide-react"
import { useT } from "@/i18n"
import { assess, type Level } from "@/lib/compat"
import { UPLOAD_HEAPS_BUILD } from "@/lib/hardware"
import { act } from "@/lib/api"
import { allProjects, useStore } from "@/lib/store"
import type { PcCheck } from "@/lib/types"
import { BrandMark, brandOf, shortChip, type Brand } from "./brands"
import { cn } from "@/lib/utils"
import { Card } from "./parts"

const LEVEL_ORDER: Record<Level, number> = { good: 0, close: 1, concern: 2, unknown: 3 }

function LevelIcon({ level }: { level: Level }) {
  if (level === "good") return <CheckCircle2 className="size-4 shrink-0 text-[#35d49a]" />
  if (level === "close") return <TriangleAlert className="size-4 shrink-0 text-[#f2b33d]" />
  if (level === "concern") return <ShieldAlert className="size-4 shrink-0 text-[#ff5f6d]" />
  return <CircleHelp className="size-4 shrink-0 text-fg-3" />
}

function Spec({ icon: Icon, label, value, sub, maker }: { icon: typeof Cpu; label: string; value: ReactNode; sub?: ReactNode; maker?: Brand | null }) {
  return (
    <div className="rounded-[18px] border border-white/[0.08] bg-white/[0.025] p-4">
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
            <div className="min-w-0">
              <div className="text-fg-2">{t(`dvr.checks.${c.id}.title`)}</div>
              <div className="text-[12px] text-fg-3">{t(`dvr.checks.${c.id}.${c.status}`, { value: c.value ?? "" })}</div>
            </div>
          </div>
        ))}
      </div>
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
  const gb = (n: number | null | undefined) => (n ? t("dvr.pc.gb", { n: Math.round(n) }) : t("dvr.pc.unknown"))
  const g = sys?.graphics ?? null
  const build = g?.windows_build ?? null
  const counts = judged.reduce<Record<Level, number>>((c, j) => ({ ...c, [j.a.level]: c[j.a.level] + 1 }), { good: 0, close: 0, concern: 0, unknown: 0 })
  return (
    <div className="space-y-5 p-8 pt-4">
      <h1 className="font-display text-[34px] font-extrabold leading-none">{t("dvr.nav.pc")}</h1>
      <div className="grid grid-cols-4 gap-3">
        <Spec icon={Cpu} label={t("dvr.pc.cpu")} value={<bdi dir="ltr" title={sys?.cpu ?? undefined}>{shortChip(sys?.cpu) ?? t("dvr.pc.unknown")}</bdi>} sub={sys?.cpu_cores ? t("dvr.myPc.cores", { n: sys.cpu_cores }) : null} maker={brandOf(sys?.cpu, true)} />
        <Spec icon={Monitor} label={t("dvr.pc.gpu")} value={<bdi dir="ltr" title={gpu?.name ?? undefined}>{shortChip(gpu?.name) ?? t("dvr.pc.unknown")}</bdi>} sub={gpu?.vram_gb ? t("dvr.myPc.vram", { size: gb(gpu.vram_gb) }) : null} maker={brandOf(gpu?.name ?? gpu?.vendor)} />
        <Spec icon={MemoryStick} label={t("dvr.pc.ram")} value={gb(sys?.ram_gb)} sub={sys?.commit_limit_gb ? t("dvr.myPc.commit", { size: gb(sys.commit_limit_gb) }) : null} />
        <Spec icon={HardDrive} label={t("dvr.myPc.system")} value={<bdi dir="ltr">{sys?.os_version ?? t("dvr.pc.unknown")}</bdi>} sub={build ? t("dvr.myPc.build", { n: build }) : null} />
      </div>
      <div className="grid grid-cols-[1fr_2fr] gap-4">
        <div className="space-y-4">
          <Card title={t("dvr.myPc.features")} icon={Monitor}>
            <Feature ok={g?.mesh_shaders ?? null} label={t("dvr.myPc.mesh")} />
            <Feature ok={g?.upload_heaps ?? null} label={t("dvr.myPc.rebar")} />
            <Feature ok={build === null ? null : build >= UPLOAD_HEAPS_BUILD} label={t("dvr.myPc.windows24h2")} />
            <div className="mt-3 text-[12px] text-fg-3">{g?.shader_model ? t("dvr.myPc.shaderModel", { sm: g.shader_model }) : null}</div>
          </Card>
          <SetupChecks />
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
