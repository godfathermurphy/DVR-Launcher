import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Segmented } from "@/components/ui/segmented"
import { Select } from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { ChevronRight } from "lucide-react"
import { useMemo, useState } from "react"
import { ReshadeGroup, ReshadePackages } from "@/features/library/reshade-group"
import { useT } from "@/i18n"
import type { DlssModel } from "@/lib/types"
import { LarpGameSettings } from "./larp-game-settings"
import { PortSettingsGroups, usePortSettings } from "./port-settings"
import { withSpec } from "@/lib/compat"
import {
  graphicsMode,
  MEMORY_SAVERS,
  memoryLabel,
  MODES,
  modeDetail,
  modeLabel,
  OUTPUTS,
  outputLabel,
  recommendedMode,
  withMode,
} from "@/lib/format"
import { run, useStore } from "@/lib/store"
import type { Graphics, Project, RuntimeControls } from "@/lib/types"

const CONSOLES = [
  { value: "x", label: "Series X" },
  { value: "s", label: "Series S" },
] as const

export function GraphicsTab({ project: p }: { project: Project }) {
  const t = useT()
  if (p.standalone && !p.launch_profile) {
    return <p className="text-body text-fg-3">{t("library.graphics.standalone")}</p>
  }
  const g = p.launch.graphics
  const set = (graphics: Graphics) => void run({ type: "set_project_graphics", repo: p.repo, graphics })

  if (p.launch_profile) return <ProfileGraphics project={p} />
  return (
    <div className="max-w-[760px] space-y-8">
      <Group>
        <Row label={t("library.graphics.useDefaults")} hint={p.launch.graphics_override ? t("library.graphics.ownSettings") : t("library.graphics.defaultsHint")}>
          <Switch
            checked={!p.launch.graphics_override}
            onCheckedChange={(on) => void run({ type: "set_project_graphics", repo: p.repo, graphics: on ? null : g })}
            aria-label={t("library.graphics.useDefaults")}
          />
        </Row>
        <Row label={t("library.graphics.keepGame")} hint={t("library.graphics.keepGameHint")}>
          <Switch
            checked={p.launch.keep_game_settings}
            onCheckedChange={(value) => void run({ type: "set_project_keep_game_settings", repo: p.repo, value })}
            aria-label={t("library.graphics.keepGame")}
          />
        </Row>
      </Group>
      <GraphicsGroups graphics={g} onChange={set} />
    </div>
  )
}

const DLSS_MODELS: readonly DlssModel[] = ["J", "K", "L", "M"]

function ProfileGraphics({ project: p }: { project: Project }) {
  const t = useT()
  const [packages, setPackages] = useState(false)
  const [gameSettings, setGameSettings] = useState(false)
  const g = p.launch.graphics
  const own = usePortSettings(p).view
  const set = (graphics: Graphics) => void run({ type: "set_project_graphics", repo: p.repo, graphics })
  if (gameSettings) return <LarpGameSettings project={p} back={() => setGameSettings(false)} />
  if (packages && p.reshade) return <ReshadePackages project={p} back={() => setPackages(false)} />
  return (
    <div className="max-w-[760px] space-y-8">
      <PortSettingsGroups project={p} />
      <Group>
        <button type="button" onClick={() => setGameSettings(true)} className="group block w-full cursor-pointer text-start">
          <Row label={t("larp.row")} hint={t("larp.rowHint", { name: p.name })}>
            <ChevronRight className="size-4 text-fg-4 group-hover:text-fg rtl:rotate-180" aria-hidden />
          </Row>
        </button>
      </Group>
      {!own && (
        <Group>
          <Row label={t("library.graphics.useDefaults")} hint={p.launch.graphics_override ? t("library.graphics.ownSettings") : t("library.graphics.defaultsHint")}>
            <Switch
              checked={!p.launch.graphics_override}
              onCheckedChange={(on) => void run({ type: "set_project_graphics", repo: p.repo, graphics: on ? null : g })}
              aria-label={t("library.graphics.useDefaults")}
            />
          </Row>
        </Group>
      )}
      <RuntimeGroup graphics={g} onChange={set} console owned={new Set(own?.fields.map((f) => f.key) ?? [])} repo={p.installed ? p.repo : undefined} />
      {p.reshade && <ReshadeGroup project={p} openPackages={() => setPackages(true)} />}
    </div>
  )
}

const FRAME_RATES = [30, 40, 60] as const

const DEFAULT_FRAME_RATE = 60

const CONTROLS: RuntimeControls[] = ["auto", "keyboard", "xbox", "playstation"]

function shaderHeapMb(vram: number | null): number {
  return vram !== null && vram >= 11 ? 2048 : 1024
}

export function RuntimeGroup({ graphics: g, onChange, console = false, owned = new Set<string>(), repo }: { graphics: Graphics; onChange(g: Graphics): void; console?: boolean; owned?: ReadonlySet<string>; repo?: string }) {
  const t = useT()
  const r = g.runtime
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  const nvidia = useStore((s) => s.snap?.system?.gpus.find((gpu) => gpu.vendor === "NVIDIA") ?? null)
  const specVram = useStore((s) => s.snap?.settings.spec_vram_gb ?? null)
  const busy = useStore((s) => !!s.snap && (s.snap.job.running || s.snap.active_builds > 0))
  const heapMb = shaderHeapMb(specVram ?? nvidia?.vram_gb ?? null)
  const controlsLabel: Record<RuntimeControls, string> = {
    auto: t("library.graphics.controlsAuto"),
    keyboard: t("library.graphics.controlsKeyboard"),
    xbox: t("library.graphics.controlsXbox"),
    playstation: t("library.graphics.controlsPlayStation"),
  }
  const rates = [
    { value: "default", label: t("library.graphics.frameRateDefault", { fps: DEFAULT_FRAME_RATE }) },
    ...FRAME_RATES.map((fps) => ({ value: String(fps), label: String(fps) })),
  ]
  return (
    <Group title={t("library.graphics.runtime")} description={t("library.graphics.runtimeHint")}>
      {console && !owned.has("console") && (
        <Row label={t("library.graphics.console")} hint={t("library.graphics.consoleHint")}>
          <Select label={t("library.graphics.console")} value={g.series_s ? "s" : "x"} options={CONSOLES} onChange={(v) => onChange({ ...g, series_s: v === "s" })} />
        </Row>
      )}
      {!owned.has("fps_cap") && (
        <Row label={t("library.graphics.frameRate")} hint={t("library.graphics.frameRateHint")}>
          <Select
            label={t("library.graphics.frameRate")}
            value={r.frame_rate === null ? "default" : String(r.frame_rate)}
            options={rates}
            onChange={(v) => onChange({ ...g, runtime: { ...r, frame_rate: v === "default" ? null : Number(v) } })}
          />
        </Row>
      )}
      {!owned.has("dlss_preset") && (
        <Row label={t("larp.dlssModel")} hint={t("larp.dlssModelHint")}>
          <Select
            label={t("larp.dlssModel")}
            value={r.dlss_model ?? "default"}
            options={[{ value: "default", label: t("larp.dlssModelDefault") }, ...DLSS_MODELS.map((m) => ({ value: m, label: m }))]}
            onChange={(v) => onChange({ ...g, runtime: { ...r, dlss_model: v === "default" ? null : (v as DlssModel) } })}
          />
        </Row>
      )}
      <Row label={t("larp.fsrExposure")} hint={t("larp.fsrExposureHint")}>
        <Switch checked={r.fsr_auto_exposure} onCheckedChange={(fsr_auto_exposure) => onChange({ ...g, runtime: { ...r, fsr_auto_exposure } })} aria-label={t("larp.fsrExposure")} />
      </Row>
      {!owned.has("anti_freeze_wait") && (
        <Row label={t("larp.smoothShaders")} hint={t("larp.smoothShadersHint")}>
          <Switch checked={r.smooth_shaders} onCheckedChange={(smooth_shaders) => onChange({ ...g, runtime: { ...r, smooth_shaders } })} aria-label={t("larp.smoothShaders")} />
        </Row>
      )}
      {!owned.has("stream_budget") && (
        <Row label={t("library.graphics.streamBudget")} hint={t("library.graphics.streamBudgetHint")}>
          <Switch checked={r.stream_budget} onCheckedChange={(stream_budget) => onChange({ ...g, runtime: { ...r, stream_budget } })} aria-label={t("library.graphics.streamBudget")} />
        </Row>
      )}
      {!owned.has("skip_intro") && (
        <Row label={t("library.graphics.skipIntro")} hint={t("library.graphics.skipIntroHint")}>
          <Switch checked={r.skip_intro} onCheckedChange={(skip_intro) => onChange({ ...g, runtime: { ...r, skip_intro } })} aria-label={t("library.graphics.skipIntro")} />
        </Row>
      )}
      {!owned.has("controls_mode") && (
        <Row label={t("library.graphics.controls")} hint={t("library.graphics.controlsHint")}>
          <Select
            label={t("library.graphics.controls")}
            value={r.controls ?? "auto"}
            options={CONTROLS.map((value) => ({ value, label: controlsLabel[value] }))}
            onChange={(v) => onChange({ ...g, runtime: { ...r, controls: v as RuntimeControls } })}
          />
        </Row>
      )}
      {repo && windows && nvidia && (
        <Row label={t("library.graphics.shaderHeap")} hint={t("library.graphics.shaderHeapHint", { mb: heapMb })}>
          <Button size="sm" variant="secondary" disabled={busy} onClick={() => void run({ type: "set_shader_heap", repo })}>
            {t("library.graphics.shaderHeapSet")}
          </Button>
        </Row>
      )}
    </Group>
  )
}

export function GraphicsGroups({ graphics: g, onChange }: { graphics: Graphics; onChange(g: Graphics): void }) {
  const t = useT()
  const mode = graphicsMode(g)
  const detected = useStore((s) => s.snap?.system ?? null)
  const spec = useStore((s) => s.snap?.settings)
  const recommended = useMemo(() => recommendedMode(withSpec(detected, spec)), [detected, spec])
  const presetHint = [
    mode ? modeDetail(mode) : t("library.graphics.renderScale", { percent: Math.round(g.render_scale * 100) }),
    mode === recommended ? t("library.graphics.recommendedHere") : t("library.graphics.recommended", { preset: modeLabel(recommended) }),
  ].join(" ")
  return (
    <>
      <Group title={t("library.graphics.quality")} description={t("library.graphics.qualityHint")}>
        <Row label={t("library.graphics.preset")} hint={presetHint}>
          <Segmented
            label={t("library.graphics.presetLabel")}
            value={mode}
            options={MODES.map((m) => ({ value: m.id, label: modeLabel(m.id) }))}
            onChange={(id) => onChange(withMode(g, id))}
          />
        </Row>
        <Row label={t("library.graphics.console")} hint={t("library.graphics.consoleHint")}>
          <Select label={t("library.graphics.console")} value={g.series_s ? "s" : "x"} options={CONSOLES} onChange={(v) => onChange({ ...g, series_s: v === "s" })} />
        </Row>
        <Row label={t("library.graphics.output")} hint={g.series_s ? t("library.graphics.outputSeriesS") : t("library.graphics.outputHint")}>
          <Select
            label={t("library.graphics.output")}
            value={g.output}
            options={OUTPUTS.map((id) => ({ value: id, label: outputLabel(id) }))}
            onChange={(output) => onChange({ ...g, output })}
          />
        </Row>
        <Row label={t("library.graphics.memory")} hint={t("library.graphics.memoryHint")}>
          <Select
            label={t("library.graphics.memory")}
            value={g.memory}
            options={MEMORY_SAVERS.map((id) => ({ value: id, label: memoryLabel(id) }))}
            onChange={(memory) => onChange({ ...g, memory })}
          />
        </Row>
      </Group>
      <Group title={t("library.graphics.fixes")}>
        <Row label={t("library.graphics.fix8gb")} hint={t("library.graphics.fix8gbHint")}>
          <Switch checked={g.fix_8gb} onCheckedChange={(fix_8gb) => onChange({ ...g, fix_8gb })} aria-label={t("library.graphics.fix8gb")} />
        </Row>
        <Row label={t("library.graphics.brightShadows")} hint={t("library.graphics.brightShadowsHint")}>
          <Switch checked={g.bright_shadows} onCheckedChange={(bright_shadows) => onChange({ ...g, bright_shadows })} aria-label={t("library.graphics.brightShadows")} />
        </Row>
        <Row label={t("library.graphics.fullscreen")} hint={t("library.graphics.fullscreenHint")}>
          <Switch checked={g.fullscreen} onCheckedChange={(fullscreen) => onChange({ ...g, fullscreen })} aria-label={t("library.graphics.fullscreen")} />
        </Row>
      </Group>
    </>
  )
}
