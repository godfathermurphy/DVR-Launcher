import type * as React from "react"
import { AlertTriangle, Check, ChevronRight, Download } from "lucide-react"
import { ProjectAvatar } from "@/components/art/project-avatar"
import { Button } from "@/components/ui/button"
import { Spinner } from "@/components/ui/spinner"
import { FlatGroups, Group } from "@/components/ui/group"
import { Tooltip } from "@/components/ui/tooltip"
import { useT } from "@/i18n"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import type { ViceModsBuild, ViceModsView } from "@/lib/types"
import { cn } from "@/lib/utils"
import { PresetsPage } from "./mods-presets"
import { choosable, openApp, ownSaves, PresetSelect, ProblemButton, problemLine, StepButton, stepLine, useViceMods, type ViceMods } from "./vicemods"

const COLUMN = "mx-auto w-full max-w-[860px] px-12"

const WIDE = "mx-auto w-full max-w-[1120px] px-12"

export function ModsView() {
  const t = useT()

  const vice = useViceMods(true)
  const v = vice.view
  const steps = useSetupSteps(v)

  const list = !!v && v.builds.length > 0 && (!steps || (v.installed && v.state !== "signed_out" && v.state !== "missing"))
  const wide = list && !steps && !!v?.available
  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <div data-tauri-drag-region="deep" className="drag h-6 shrink-0" />
      <header className={cn(wide ? WIDE : COLUMN, "flex items-start justify-between gap-6")}>
        <div className="min-w-0">
          <h2 className="font-display text-section font-semibold text-fg">{t("library.mods.title")}</h2>
          <p className="mt-1 text-secondary text-fg-3">{t("library.mods.description")}</p>
        </div>
        {v?.available && v.installed && (
          <Button size="sm" className="mt-0.5" onClick={() => void openApp()}>
            {t("library.mods.open")}
          </Button>
        )}
      </header>
      {!v ? null : !v.available ? (
        <Elsewhere />
      ) : (
        <div className={cn(wide ? WIDE : COLUMN, "space-y-10 pt-8 pb-12")}>
          {steps && <Setup steps={steps} view={v} vice={vice} />}
          {list && steps && (
            <FlatGroups>
              <Builds view={v} vice={vice} locked onOpen={() => {}} />
            </FlatGroups>
          )}
          {list && !steps && <PresetsPage view={v} vice={vice} />}
        </div>
      )}
    </div>
  )
}

function Elsewhere() {
  const t = useT()
  return (
    <div className={cn(COLUMN, "flex flex-1 flex-col items-center justify-center pb-24 text-center")}>
      <p className="max-w-[420px] text-body text-fg-2">{t("library.mods.windowsOnly")}</p>
    </div>
  )
}

function presetsKnown(v: ViceModsView): boolean {
  return v.state !== "unknown" && v.builds.some((b) => b.supports.includes("profile"))
}

function older(v: ViceModsView): boolean {
  return v.installed && (v.state === "unknown" || (v.builds.length > 0 && !presetsKnown(v)))
}

type StepId = "app" | "signin" | "update" | "build" | "setup" | "pick"
interface Step {
  id: StepId
  done: boolean
}

function useSetupSteps(v: ViceModsView | null): Step[] | null {
  if (!v || !v.available) return null
  const known = v.state === "signed_out" || v.state === "ready"
  const old = older(v)
  const built = v.builds.some((b) => b.loader)
  const linked = v.builds.some((b) => b.loader && (b.step === "ready" || !!b.install))
  const steps: (Step | false)[] = [
    { id: "app", done: v.installed },
    known && { id: "signin", done: v.state === "ready" },
    old && { id: "update", done: false },
    { id: "build", done: built },
    { id: "setup", done: linked && !old },
    { id: "pick", done: false },
  ]
  const ready = v.installed && v.state === "ready" && !old && built && linked
  return ready ? null : steps.filter((s): s is Step => !!s)
}

function Setup({ steps, view: v, vice }: { steps: Step[]; view: ViceModsView; vice: ViceMods }) {
  const t = useT()
  const next = steps.find((s) => !s.done)?.id
  const tile = next === "build" ? "build" : next === "pick" ? "play" : "preset"
  return (
    <section className="rounded-lg border border-line bg-fill-1 px-10 pt-9 pb-6">
      <SetupArt current={tile} />
      <h3 className="mt-6 font-semibold text-fg text-lead">{t("library.mods.setup.title")}</h3>
      <p className="mt-1 max-w-[520px] text-body text-fg-3">{t("library.mods.setup.body")}</p>
      <ol className="mt-7 divide-y divide-line border-line border-t">
        {steps.map((s, i) => (
          <StepRow key={s.id} n={i + 1} step={s} next={s.id === next} view={v} vice={vice} />
        ))}
      </ol>
    </section>
  )
}

function StepRow({ n, step: s, next, view: v, vice }: { n: number; step: Step; next: boolean; view: ViceModsView; vice: ViceMods }) {
  const t = useT()
  const setView = useStore((st) => st.setView)
  const unplugged = useStore((st) => st.snap?.offline.find((f) => f.what === "install")?.drive)
  let label = ""
  let aside: string | null = null
  let note: string | null = null
  let button: React.ReactNode = null
  switch (s.id) {
    case "app":
      label = s.done ? t("library.mods.setup.installed") : v.install.state === "idle" || v.install.state === "failed" ? t("library.mods.setup.install") : stepLine(t, "missing", v)
      if (s.done) aside = v.version
      button = <StepButton step="missing" vice={vice} variant="primary" />
      break
    case "signin":
      label = t(s.done ? "library.mods.setup.signedIn" : "library.mods.setup.signIn")
      if (!s.done) note = t("library.mods.signInHelp")
      button = <StepButton step="signed_out" vice={vice} variant="primary" />
      break
    case "update": {
      label = t("library.mods.newer")
      note = t("library.mods.newerNote")
      const busy = v.install.state === "downloading"

      aside = busy || v.install.state === "started" ? stepLine(t, "missing", v) : v.version && t("library.mods.setup.have", { version: v.version })

      if (v.offer && v.offer.version !== v.version) {
        const update = () => void run({ type: "vice_mods_install" }).then(() => vice.ask(false))
        button = (
          <Button size="sm" variant="primary" disabled={busy} onClick={update}>
            {busy ? <Spinner className="size-3.5" /> : <Download />} {t("library.mods.setup.update")}
          </Button>
        )
      } else button = <StepButton step="unknown" vice={vice} variant="primary" />
      break
    }
    case "build":
      if (!s.done && unplugged) label = t("library.mods.setup.connect", { drive: unplugged })
      else {
        label = t(s.done ? "library.mods.setup.built" : "library.mods.setup.build")
        button = (
          <Button size="sm" variant="primary" onClick={() => setView("library")}>
            {t("library.mods.setup.goBuilds")}
          </Button>
        )
      }
      break
    case "setup": {
      const found = !s.done && v.builds.some((b) => b.loader && b.step === "not_linked" && !!b.unlinked_install)
      label = t(s.done ? "library.mods.setup.linked" : found ? "library.mods.setup.linkFound" : "library.mods.setup.link")
      button = <StepButton step="not_linked" vice={vice} variant="primary" label={found ? t("library.mods.link") : undefined} />
      break
    }
    case "pick":
      label = t("library.mods.setup.pick")
      break
  }
  const failed =
    (s.id === "app" || s.id === "update") && next && v.install.state === "failed"
      ? v.install.error
      : s.id === "signin" && !s.done && v.sign_in_store_error != null
        ? t("library.mods.signInStore", { code: String(v.sign_in_store_error) })
        : null
  return (
    <li className="flex min-h-14 items-center gap-4 py-3">
      <span
        className={cn(
          "grid size-6 shrink-0 place-items-center rounded-full border text-caption tabular-nums",
          s.done ? "border-transparent text-fg-3" : next ? "border-fg-3 text-fg" : "border-line text-fg-4",
        )}
        aria-hidden
      >
        {s.done ? <Check className="size-4" strokeWidth={2.25} /> : n}
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex min-w-0 items-baseline gap-3">
          <span className={cn("text-body", !note && "truncate", s.done ? "text-fg-3" : next ? "text-fg" : "text-fg-4")}>
            <span className="sr-only">{s.done ? t("library.mods.setup.done") : ""}</span>
            {label}
          </span>
          {aside && <span className={cn("shrink-0 text-secondary tabular-nums", next ? "text-fg-3" : "text-fg-4")}>{aside}</span>}
        </div>
        {note && <p className={cn("mt-0.5 text-secondary", next ? "text-fg-3" : "text-fg-4")}>{note}</p>}
        {failed && (
          <p role="alert" className="mt-1 text-secondary text-bad">
            {failed}
          </p>
        )}
      </div>
      {next && button && <div className="shrink-0">{button}</div>}
    </li>
  )
}

function SetupArt({ current }: { current: "build" | "preset" | "play" }) {
  const edge = (on: boolean) => ({ stroke: on ? "var(--color-fg-2)" : "var(--color-fg-4)" })
  const mark = (on: boolean) => ({ stroke: on ? "var(--color-fg-2)" : "var(--color-fg-3)" })
  return (
    <svg viewBox="0 0 196 44" width="196" height="44" fill="none" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <rect x="0.75" y="0.75" width="42.5" height="42.5" rx="10" style={edge(current === "build")} />
      <rect x="11" y="11" width="22" height="14" rx="3" style={mark(current === "build")} />
      <path d="M11 31h14M11 35h8" style={mark(current === "build")} />
      <path d="M50 22h26" strokeDasharray="2 4" style={{ stroke: "var(--color-fg-4)" }} />
      <rect x="76.75" y="0.75" width="42.5" height="42.5" rx="10" style={edge(current === "preset")} />
      <path d="M98 11l11 5.5-11 5.5-11-5.5z" style={mark(current === "preset")} />
      <path d="M87 22l11 5.5 11-5.5M87 27.5l11 5.5 11-5.5" style={mark(current === "preset")} />
      <path d="M126 22h26" strokeDasharray="2 4" style={{ stroke: "var(--color-fg-4)" }} />
      <rect x="152.75" y="0.75" width="42.5" height="42.5" rx="10" style={edge(current === "play")} />
      <path d="M169 13.5v17l13-8.5z" style={mark(current === "play")} />
    </svg>
  )
}

function Builds({ view: v, vice, locked, onOpen }: { view: ViceModsView; vice: ViceMods; locked: boolean; onOpen(repo: string): void }) {
  const t = useT()
  const old = !presetsKnown(v)
  return (
    <Group title={t("library.mods.builds")}>
      {v.builds.map((b) => (
        <BuildRow key={b.repo} build={b} old={old} locked={locked} vice={vice} onOpen={() => onOpen(b.repo)} />
      ))}
    </Group>
  )
}

function BuildRow({ build: b, old, locked, vice, onOpen }: { build: ViceModsBuild; old: boolean; locked: boolean; vice: ViceMods; onOpen(): void }) {
  const t = useT()
  const name = useBuildName(b)
  const project = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === b.repo) : undefined))
  const alias = useAlias()

  const problem = b.loader && !old ? b.problem : null
  const found = b.step === "not_linked" && !!b.unlinked_install
  const hint = !b.loader
    ? t("library.mods.noLoader")
    : old
      ? undefined
      : problem
        ? problemLine(t, problem)
        : b.step === "not_linked"
          ? t(found ? "library.mods.stateFound" : "library.mods.stateNotLinked")
          : ownSaves(t, b)
  let control: React.ReactNode = null
  if (locked) control = null
  else if (b.loader && !old && b.step === "not_linked") control = <StepButton step="not_linked" vice={vice} label={found ? t("library.mods.link") : undefined} />
  else if (problem && problem.kind !== "preset_gone") control = <ProblemButton problem={problem} vice={vice} />
  else if (b.loader && !old && choosable(b))
    control = (
      <>
        <PresetSelect build={b} onChanged={() => vice.ask(false)} className="w-48" />
        <span className="w-16 text-secondary text-fg-3 tabular-nums">{b.preset ? t("library.mods.count", { count: b.count }) : ""}</span>
        {b.preset ? (
          <Tooltip label={t("library.mods.showMods", { preset: b.preset_name ?? "" })}>
            <Button size="icon-sm" variant="ghost" aria-label={t("library.mods.showMods", { preset: b.preset_name ?? "" })} onClick={onOpen}>
              <ChevronRight className="rtl:rotate-180" />
            </Button>
          </Tooltip>
        ) : (
          <span className="size-8" aria-hidden />
        )}
      </>
    )
  return (
    <div className={cn("flex min-h-16 items-center gap-4 py-3", !b.loader && "opacity-50")}>
      {project ? <ProjectAvatar project={project} owner={alias(project).owner} size={32} /> : <span className="size-8 shrink-0 rounded-lg bg-fill-2" aria-hidden />}
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <span className="truncate text-lead text-fg">{name}</span>
          {problem && <AlertTriangle aria-hidden className="size-3.5 shrink-0 text-warn" />}
        </div>
        {hint && <div className={cn("mt-0.5 text-secondary", problem ? "text-fg-2" : "text-fg-3")}>{hint}</div>}
      </div>
      {control && <div className="flex shrink-0 items-center gap-3">{control}</div>}
    </div>
  )
}

function useBuildName(b: ViceModsBuild): string {
  const project = useStore((s) => (s.snap ? allProjects(s.snap).find((p) => p.repo === b.repo) : undefined))
  const alias = useAlias()
  return project ? alias(project).name : b.name
}
