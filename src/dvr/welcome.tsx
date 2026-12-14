import { useEffect, useMemo, useState } from "react"
import { create } from "zustand"
import { useShallow } from "zustand/react/shallow"
import { AnimatePresence, motion } from "motion/react"
import { ArrowLeft, ArrowRight, Check, CheckCircle2, Cpu, Download, FolderOpen, Gpu, Loader2, MemoryStick, Search, AlertTriangle, Trophy, Zap } from "lucide-react"
import { BorderBeam } from "@/components/dvr/border-beam"
import { isRtl, useLocale, useT } from "@/i18n"
import { pickFolder } from "@/lib/api"
import { allProjects, run, useStore } from "@/lib/store"
import { BrandMark, brandOf, shortChip, type Brand } from "./brands"
import { cn } from "@/lib/utils"
import { PortArt } from "./art"
import { useLeaderboard } from "./leaderboard"
import { welcomePicks } from "./welcome-picks"
import { allParts, PartState, useRuntimes } from "./runtimes"
import { ViceCityNeon } from "@/components/fx/dvr-neon"

const KEY = "dvrlauncher.welcomed"

function seen() {
  try {
    return localStorage.getItem(KEY) === "1"
  } catch {
    return true
  }
}

const useWelcome = create<{ open: boolean }>(() => ({ open: !seen() && !new URLSearchParams(window.location.search).has("screen") }))
export const openWelcome = () => useWelcome.setState({ open: true })

function finish() {
  try {
    localStorage.setItem(KEY, "1")
  } catch {
  }
  useWelcome.setState({ open: false })
}

const STEPS = ["hello", "pc", "runtime", "game", "port"] as const
type Step = (typeof STEPS)[number]

function Hello() {
  const t = useT()
  const locale = useLocale()
  const langs: [string, string][] = [["ar", "العربية"], ["en", "English"]]
  return (
    <div className="flex flex-col items-center text-center">
      <motion.div initial={{ scale: 0.85, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={{ type: "spring", stiffness: 200, damping: 18 }}>
        <ViceCityNeon width={300} />
      </motion.div>
      <h1 className="mt-6 font-display text-[34px] font-extrabold leading-tight">{t("dvr.welcome.hello.title")}</h1>
      <p className="mt-3 max-w-[460px] text-[14.5px] leading-relaxed text-fg-2">{t("dvr.welcome.hello.lead")}</p>
      <div className="mt-7 text-[12px] text-fg-3">{t("dvr.welcome.hello.language")}</div>
      <div className="mt-2 flex gap-2">
        {langs.map(([tag, name]) => (
          <button key={tag} type="button" lang={tag} onClick={() => void run({ type: "set_language", language: tag })} className={cn("h-11 min-w-[130px] rounded-xl border px-4 text-[15px] transition", locale === tag ? "border-[rgb(var(--dvr-accent-rgb)/0.70)] bg-[rgb(var(--dvr-accent-rgb)/0.25)] text-fg" : "border-white/10 text-fg-2 hover:bg-white/[0.06]")}>
            {name}
          </button>
        ))}
      </div>
    </div>
  )
}

function Pc() {
  const t = useT()
  const sys = useStore((s) => s.snap?.system ?? null)
  const gpu = sys?.gpus[0]
  const strong = sys ? (sys.ram_gb ?? 0) >= 15 && (gpu?.vram_gb ?? 0) >= 5.5 : null
  const rows: [typeof Cpu, string, string | null, Brand | null][] = [
    [Cpu, t("dvr.pc.cpu"), shortChip(sys?.cpu), brandOf(sys?.cpu, true)],
    [Gpu, t("dvr.pc.gpu"), gpu ? `${shortChip(gpu.name)}${gpu.vram_gb ? ` · ${Math.round(gpu.vram_gb)} GB` : ""}` : null, brandOf(gpu?.name ?? gpu?.vendor)],
    [MemoryStick, t("dvr.pc.ram"), sys?.ram_gb ? `${Math.round(sys.ram_gb)} GB` : null, null],
  ]
  return (
    <div>
      <Heading step="pc" />
      <div className="mt-5 grid grid-cols-3 gap-3">
        {rows.map(([Icon, label, value, maker], i) => (
          <motion.div key={label} initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: 0.08 * i }} className="rounded-2xl border border-white/[0.08] bg-white/[0.03] p-4">
            <div className="flex items-center justify-between gap-2"><Icon className="size-5 text-[var(--dvr-accent-text)]" />{maker && <BrandMark brand={maker} className="text-[17px]" />}</div>
            <div className="mt-3 text-[12px] text-fg-3">{label}</div>
            <div className="mt-0.5 text-[13.5px] font-semibold rtl:text-right" dir="ltr">{value ?? t("dvr.pc.unknown")}</div>
          </motion.div>
        ))}
      </div>
      <div className={cn("mt-4 flex items-center gap-2 rounded-xl border p-3 text-[13.5px]", strong === null ? "border-white/10 text-fg-3" : strong ? "border-[#35d49a]/30 bg-[#35d49a]/10 text-[#9ff0d2]" : "border-[#f2b33d]/30 bg-[#f2b33d]/10 text-[#f6cf7f]")}>
        {strong === null ? <Loader2 className="size-4 animate-spin" /> : strong ? <CheckCircle2 className="size-4" /> : <AlertTriangle className="size-4" />}
        {strong === null ? t("dvr.welcome.pc.unknown") : strong ? t("dvr.welcome.pc.good") : t("dvr.welcome.pc.weak")}
      </div>
    </div>
  )
}

function Runtime() {
  const t = useT()
  const { data } = useRuntimes()
  const snap = useStore((s) => s.snap)!
  const parts = allParts(data, snap, t).filter((x) => x.need !== "optional")
  const missing = parts.filter((x) => !x.found && !x.manual && !x.busy)
  return (
    <div>
      <Heading step="runtime" />
      <ul className="mt-5 space-y-2">
        {data === null ? (
          <li className="flex items-center gap-2 text-fg-3"><Loader2 className="size-4 animate-spin" />{t("dvr.runtime.checking")}</li>
        ) : parts.map((x) => (
          <li key={x.id} className="flex items-center justify-between gap-3 rounded-xl border border-white/[0.08] bg-white/[0.03] px-4 py-3">
            <span className="min-w-0">
              <span className="block truncate text-[13.5px] font-semibold" dir="ltr">{x.name}</span>
              <span className="block text-[12px] text-fg-3">{t(`dvr.runtime.what.${x.id}` as "dvr.runtime.what.vcredist")}</span>
            </span>
            <PartState x={x} />
          </li>
        ))}
      </ul>
      {missing.length > 0 && (
        <button type="button" onClick={() => missing.forEach((x) => x.install())} className="mt-4 flex h-11 w-full items-center justify-center gap-2 rounded-xl bg-[rgb(var(--dvr-accent-rgb)/0.30)] text-[14px] font-semibold hover:bg-[rgb(var(--dvr-accent-rgb)/0.45)]">
          <Download className="size-4" />{t("dvr.runtime.installMissing")}
        </button>
      )}
    </div>
  )
}

function Game() {
  const t = useT()
  const files = useStore((s) => s.snap?.files)
  const dir = useStore((s) => s.snap?.settings.game_dir ?? "")
  return (
    <div>
      <Heading step="game" />
      <div className={cn("mt-5 flex items-center gap-3 rounded-2xl border p-4", files?.ok ? "border-[#35d49a]/30 bg-[#35d49a]/10" : "border-white/[0.08] bg-white/[0.03]")}>
        {files?.searching ? <Loader2 className="size-6 animate-spin text-[var(--dvr-accent-text)]" /> : files?.ok ? <CheckCircle2 className="size-6 text-[#7ee6bf]" /> : <FolderOpen className="size-6 text-fg-3" />}
        <div className="min-w-0">
          <div className="text-[14px] font-semibold">{files?.searching ? t("dvr.welcome.game.searching") : files?.ok ? t("dvr.welcome.game.found") : t("dvr.welcome.game.missing")}</div>
          {dir && <div className="truncate text-[12px] text-fg-3 rtl:text-right" dir="ltr">{dir}</div>}
        </div>
      </div>
      {!files?.ok && (
        <div className="mt-3 flex gap-2">
          <button type="button" disabled={files?.searching} onClick={() => void run({ type: "find_game_files" })} className="flex h-11 flex-1 items-center justify-center gap-2 rounded-xl bg-[rgb(var(--dvr-accent-rgb)/0.30)] text-[14px] font-semibold hover:bg-[rgb(var(--dvr-accent-rgb)/0.45)] disabled:opacity-50">
            <Search className="size-4" />{t("dvr.welcome.game.search")}
          </button>
          <button type="button" onClick={async () => { const d = await pickFolder(t("dvr.welcome.game.pick")); if (d) void run({ type: "set_game_dir", path: d }) }} className="flex h-11 items-center gap-2 rounded-xl border border-white/10 px-4 text-[14px] hover:bg-white/[0.06]">
            <FolderOpen className="size-4" />{t("dvr.welcome.game.pick")}
          </button>
        </div>
      )}
      {files?.find_error && <p className="mt-2 text-[12px] text-[#ff9aa4]" dir="auto">{files.find_error}</p>}
    </div>
  )
}

function Port() {
  const t = useT()
  const system = useStore((s) => s.snap?.system ?? null)
  const selected = useStore((s) => s.snap?.selected ?? null)
  const projects = useStore(useShallow((s) => (s.snap ? allProjects(s.snap) : [])))
  const { data: board, loading } = useLeaderboard()
  const picks = useMemo(() => welcomePicks(projects, board, system), [projects, board, system])
  const waiting = !board && loading
  const best = picks[0]?.project.repo
  useEffect(() => {
    if (board && best && selected === null) void run({ type: "select", repo: best })
  }, [board, best, selected])
  return (
    <div>
      <Heading step="port" />
      {waiting ? (
        <p className="mt-6 flex items-center gap-2 text-[13.5px] text-fg-3"><Loader2 className="size-4 animate-spin" />{t("dvr.welcome.port.ranking")}</p>
      ) : picks.length === 0 ? (
        <p className="mt-6 text-[13.5px] text-fg-3">{t("dvr.welcome.port.none")}</p>
      ) : (
        <div className="mt-5 grid grid-cols-3 gap-3">
          {picks.map(({ project: p, rank, fps, fpsYours }, i) => {
            const on = p.repo === selected
            return (
              <motion.button key={p.repo} type="button" initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} transition={{ delay: 0.08 * i }} onClick={() => void run({ type: "select", repo: p.repo })} className={cn("group overflow-hidden rounded-2xl border text-start transition", on ? "border-[var(--dvr-accent)] shadow-[0_0_0_3px_rgb(var(--dvr-accent-rgb)/0.25)]" : "border-white/10 hover:border-[rgb(var(--dvr-accent-rgb)/0.50)]")}>
                <div className="relative h-[120px]">
                  <PortArt p={p} className="absolute inset-0 transition duration-500 group-hover:scale-[1.04]" />
                  {on && <span className="absolute start-2.5 top-2.5 inline-flex items-center gap-1 rounded-md bg-[var(--dvr-accent)] px-2 py-0.5 text-[11px] font-semibold text-white"><Check className="size-3" />{t("dvr.welcome.port.picked")}</span>}
                  {i === 0 && rank !== null && <span className="absolute end-2.5 top-2.5 inline-flex items-center gap-1 rounded-md bg-black/60 px-2 py-0.5 text-[11px] font-semibold text-[#ffd479] backdrop-blur"><Trophy className="size-3" />{t("dvr.welcome.port.best")}</span>}
                </div>
                <div className="p-3">
                  <div className="truncate font-display text-[15px] font-bold rtl:text-right" dir="ltr">{p.name}</div>
                  <div className="truncate text-[12px] text-fg-3 rtl:text-right" dir="ltr">{p.owner ?? p.repo}</div>
                  {rank !== null && <div className="mt-2 flex items-center gap-1 truncate text-[11.5px] text-fg-2"><Trophy className="size-3 shrink-0 text-[#ffd479]" />{t("dvr.welcome.port.rank", { n: rank + 1 })}</div>}
                  {fps !== null && <div className="mt-1 flex items-center gap-1 truncate text-[11.5px] text-fg-3"><Zap className="size-3 shrink-0" />{fpsYours ? t("dvr.board.fpsYours", { n: Math.round(fps) }) : t("dvr.board.fps", { n: Math.round(fps) })}</div>}
                </div>
              </motion.button>
            )
          })}
        </div>
      )}
    </div>
  )
}

function Heading({ step }: { step: Exclude<Step, "hello"> }) {
  const t = useT()
  return (
    <>
      <h2 className="font-display text-[28px] font-extrabold">{t(`dvr.welcome.${step}.title`)}</h2>
      <p className="mt-1.5 text-[14px] text-fg-2">{t(`dvr.welcome.${step}.lead`)}</p>
    </>
  )
}

export function Welcome() {
  const t = useT()
  const rtl = isRtl(useLocale())
  const open = useWelcome((s) => s.open)
  const ready = useStore((s) => s.snap !== null)
  const accepted = useStore((s) => s.snap?.notice_accepted === true)
  const [at, setAt] = useState(0)
  const [dir, setDir] = useState(1)
  if (!open || !ready || !accepted) return null
  const step = STEPS[at]
  const last = at === STEPS.length - 1
  const go = (d: number) => { setDir(d); setAt((a) => Math.min(STEPS.length - 1, Math.max(0, a + d))) }
  const Back = rtl ? ArrowRight : ArrowLeft
  const Next = rtl ? ArrowLeft : ArrowRight
  return (
    <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} className="fixed inset-0 z-[60] flex items-center justify-center overflow-hidden bg-[#0d0812]">
      <div className="pointer-events-none absolute inset-0 overflow-hidden">
        <img src="/gta6/art/vice-city.webp" alt="" className="size-full scale-110 object-cover opacity-35 blur-[6px]" draggable={false} />
      </div>
      <div className="absolute inset-0 bg-[radial-gradient(80%_70%_at_50%_40%,rgb(var(--dvr-accent-2-rgb)/0.35),rgb(13_8_18/0.92)_70%)]" />
      <div data-tauri-drag-region className="absolute inset-x-0 top-0 h-12" />
      <div className="relative w-[min(760px,92vw)]">
        <div className="relative overflow-hidden rounded-[28px] border border-white/10 bg-[#140d1c]/85 p-8 shadow-[0_40px_120px_-30px_rgb(0_0_0/0.9)] backdrop-blur-2xl">
          <BorderBeam size={220} duration={10} colorFrom="var(--dvr-accent)" colorTo="var(--dvr-accent-text)" />
          <div className="mb-6 flex items-center gap-2">
            {STEPS.map((s, i) => (
              <motion.span key={s} animate={{ width: i === at ? 28 : 8, opacity: i <= at ? 1 : 0.35 }} className="h-2 rounded-full bg-[var(--dvr-accent-text)]" />
            ))}
            <span className="ms-auto text-[12px] text-fg-3">{t("dvr.welcome.step", { n: at + 1, total: STEPS.length })}</span>
          </div>
          <div className="relative min-h-[330px]">
            <AnimatePresence mode="wait" custom={dir}>
              <motion.div
                key={step}
                custom={dir}
                initial={{ opacity: 0, x: (rtl ? -1 : 1) * dir * 40 }}
                animate={{ opacity: 1, x: 0 }}
                exit={{ opacity: 0, x: (rtl ? 1 : -1) * dir * 40 }}
                transition={{ duration: 0.25, ease: "easeOut" }}
              >
                {step === "hello" ? <Hello /> : step === "pc" ? <Pc /> : step === "runtime" ? <Runtime /> : step === "game" ? <Game /> : <Port />}
              </motion.div>
            </AnimatePresence>
          </div>
          <div className="mt-6 flex items-center gap-2">
            <button type="button" onClick={finish} className="h-11 rounded-xl px-3 text-[13px] text-fg-3 hover:text-fg">{t("dvr.welcome.skip")}</button>
            <div className="ms-auto flex gap-2">
              {at > 0 && (
                <button type="button" onClick={() => go(-1)} className="flex h-11 items-center gap-2 rounded-xl border border-white/10 px-4 text-[14px] hover:bg-white/[0.06]">
                  <Back className="size-4" />{t("dvr.welcome.back")}
                </button>
              )}
              <button type="button" onClick={() => (last ? finish() : go(1))} className="flex h-11 min-w-[150px] items-center justify-center gap-2 rounded-xl dvr-primary px-5 text-[14.5px] font-bold text-white hover:brightness-110">
                {last ? t("dvr.welcome.finish") : t("dvr.welcome.next")}
                {!last && <Next className="size-4" />}
              </button>
            </div>
          </div>
        </div>
      </div>
    </motion.div>
  )
}
