import { useEffect, useState } from "react"
import { create } from "zustand"
import { Group, Row } from "@/components/ui/group"
import { Select } from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import { act } from "@/lib/api"
import { run } from "@/lib/store"
import type { FrameToolsView, PortSettingField, PortSettingsView, Project } from "@/lib/types"
import dvrMessages from "@/i18n/messages/en/dvr"
import { EngineChoice } from "@/dvr/engine-choice"
import { PRODUCTS, WORDS } from "./larp-game-settings"

type FieldKey = keyof typeof dvrMessages.portSettings.fields
type HintKey = keyof typeof dvrMessages.portSettings.hints
type ValueKey = Exclude<keyof typeof dvrMessages.portSettings.values, "screen">
const isField = (key: string): key is FieldKey => key in dvrMessages.portSettings.fields
const isHint = (key: string): key is HintKey => key in dvrMessages.portSettings.hints
const SHARED = { ultrawide: "ultrawide", allow_tearing: "tearing", vsync: "vsync", async_compute: "async", weather_fix: "weather", skip_intro: "skip" } as const
const isShared = (key: string): key is keyof typeof SHARED => key in SHARED

const usePortSettingsStore = create<{ views: Record<string, PortSettingsView | null> }>(() => ({ views: {} }))

export async function refreshPortSettings(repo: string) {
  try {
    const view = await act<PortSettingsView | null>({ type: "port_settings", repo })
    usePortSettingsStore.setState((s) => ({ views: { ...s.views, [repo]: view ?? null } }))
  } catch {
    usePortSettingsStore.setState((s) => ({ views: { ...s.views, [repo]: null } }))
  }
}

export function usePortSettings(p: Project) {
  const view = usePortSettingsStore((s) => s.views[p.repo] ?? null)
  useEffect(() => {
    if (p.installed) void refreshPortSettings(p.repo)
  }, [p.repo, p.installed])
  const set = async (key: string, value: string) => {
    const next = await run<PortSettingsView>({ type: "set_port_setting", repo: p.repo, key, value })
    if (next) usePortSettingsStore.setState((s) => ({ views: { ...s.views, [p.repo]: next } }))
  }
  return { view: p.installed ? view : null, set }
}

const GROUPS = ["play", "native", "picture", "upscaling", "overlay", "tuning", "controls"] as const
type GroupId = (typeof GROUPS)[number]

const VALUE_WORDS: Record<string, ValueKey> = {
  auto: "auto",
  borderless: "borderless",
  windowed: "windowed",
  mini: "mini",
  stock: "stock",
  extreme: "extreme",
  uncap: "uncap",
  mnk: "keyboardMouse",
  pad: "controller",
  keys: "keyboard",
  weak: "weak",
  strong: "strong",
  dynamic: "dynamic",
  "top-left": "topLeft",
  "top-right": "topRight",
  "bottom-left": "bottomLeft",
  "bottom-right": "bottomRight",
  black: "black",
  brown: "brown",
  graphite: "graphite",
  midnight: "midnight",
  navy: "navy",
  petrol: "petrol",
  forest: "forest",
  wine: "wine",
  plum: "plum",
  violet: "violet",
  amber: "amber",
  blue: "blue",
  red: "red",
  magenta: "magenta",
  white: "white",
  small: "small",
  last: "last",
  primary: "primary",
  stronger: "stronger",
  max: "strongest",
  map: "mapOnly",
  swipes: "swipesOnly",
  split: "split",
  hybrid: "twoKinds",
  safe: "safe",
  custom: "custom",
}

const NAMES: Record<string, string> = {
  x3d: "AMD X3D",
  "series-s": "Series S",
  "series-x": "Series X",
  xbox: "Xbox",
  playstation: "PlayStation",
  ngx: "NGX",
  streamline: "Streamline",
  sdl: "SDL",
}

const NOT_IN_TEQUILAS_NATIVE_ENGINE = new Set(["lazy_pipelines", "kept_mips_mb", "quad_prewarm"])

const OFF_AT_ZERO = new Set(["perf_overlay", "vehicle_auto_center", "force_af", "inflate_cache_mb", "haptics_gain", "panel_opacity"])
const AUTO_AT_ZERO = new Set(["subrender_workers"])

export function useValueLabel() {
  const t = useT()
  return (key: string, value: string) => {
    const lower = value.toLowerCase()
    if (lower === "default") return t("larp.default")
    const screen = /^\\\\\.\\display(\d+)$/.exec(lower)
    if (screen) return t("dvr.portSettings.values.screen", { n: screen[1] ?? "" })
    if (value === "0" && OFF_AT_ZERO.has(key)) return t("larp.values.off")
    if (value === "0" && AUTO_AT_ZERO.has(key)) return t("dvr.portSettings.values.auto")
    if (value === "1" && (key === "perf_overlay" || key === "vehicle_auto_center")) return t("larp.values.on")
    const name = NAMES[lower]
    if (name) return name
    const product = PRODUCTS[lower]
    if (product) return product
    const word = WORDS[lower]
    if (word) return t(`larp.values.${word}`)
    const own = VALUE_WORDS[lower]
    if (own) return t(`dvr.portSettings.values.${own}`)
    return value
  }
}

function FieldRow({ field, idle, onChange }: { field: PortSettingField; idle: boolean; onChange(value: string): void }) {
  const t = useT()
  const shared = isShared(field.key) ? SHARED[field.key] : null
  const label = shared ? t(`dvr.portOptions.${shared}`) : isField(field.key) ? t(`dvr.portSettings.fields.${field.key}`) : field.key
  const hint = shared ? t(`dvr.portOptions.${shared}Hint`) : isHint(field.key) ? t(`dvr.portSettings.hints.${field.key}`) : undefined
  const valueLabel = useValueLabel()
  return (
    <Row label={label} hint={idle ? `${t("dvr.engine.noEffect")} ${hint ?? ""}`.trim() : hint}>
      {field.kind === "switch" ? (
        <Switch checked={field.value === "on"} onCheckedChange={(on) => onChange(on ? "on" : "off")} aria-label={label} />
      ) : (
        <Select label={label} value={field.value} options={field.choices.map((value) => ({ value, label: valueLabel(field.key, value) }))} onChange={onChange} />
      )}
    </Row>
  )
}

const WAYS: Record<string, string> = { streamline: "NVIDIA Streamline", ngx: "NVIDIA NGX" }
const REASONS = ["optiscaler", "mfg_unlocker", "rtx_40_50", "named"] as const
const isReason = (why: string): why is (typeof REASONS)[number] => (REASONS as readonly string[]).includes(why)

function FrameToolsRow({ project: p, fields }: { project: Project; fields: PortSettingField[] }) {
  const t = useT()
  const [tools, setTools] = useState<FrameToolsView | null>(null)
  const chosen = fields.find((f) => f.key === "mfg_unlocker")?.value
  useEffect(() => {
    let live = true
    void act<FrameToolsView | null>({ type: "frame_tools", repo: p.repo })
      .then((found) => live && setTools(found))
      .catch(() => live && setTools(null))
    return () => {
      live = false
    }
  }, [p.repo, chosen])
  if (!tools) return null
  const found = tools.found.map((tool) => [tool.name, tool.version].filter(Boolean).join(" ") + (tool.used ? "" : ` (${t("dvr.frameTools.unused")})`)).join(", ")
  const why = isReason(tools.why) ? t(`dvr.frameTools.why.${tools.why}`) : t("dvr.frameTools.why.usual")
  return (
    <Row label={t("dvr.frameTools.label")} hint={`${found ? t("dvr.frameTools.found", { list: found }) : t("dvr.frameTools.none")} ${tools.held ? t("dvr.frameTools.held") : why}`}>
      <span className="text-[13px] text-fg-2" dir="ltr">{WAYS[tools.way] ?? tools.way}</span>
    </Row>
  )
}

export function PortSettingsGroups({ project: p, heading = true }: { project: Project; heading?: boolean }) {
  const t = useT()
  const { view, set } = usePortSettings(p)
  if (!view) return null
  return (
    <div className="space-y-8">
      <div>
        {heading && <h3 className="text-[16px] font-semibold text-fg">{t("dvr.portSettings.title", { launcher: view.launcher })}</h3>}
        <p className={heading ? "mt-1 text-[13px] leading-relaxed text-fg-3" : "text-[13px] leading-relaxed text-fg-3"}>{t(p.launch_profile === "mandy" ? "dvr.portSettings.leadOwn" : "dvr.portSettings.lead", { launcher: view.launcher })}</p>
      </div>
      <EngineChoice project={p} onChange={() => void refreshPortSettings(p.repo)} />
      {GROUPS.map((group: GroupId) => {
        const fields = view.fields.filter((f) => f.group === group)
        if (fields.length === 0) return null
        return (
          <Group key={group} title={t(`dvr.portSettings.groups.${group}`)}>
            {fields.map((field) => (
              <FieldRow key={field.key} field={field} idle={!!p.engine?.native && view.launcher === "Tequila" && NOT_IN_TEQUILAS_NATIVE_ENGINE.has(field.key)} onChange={(value) => void set(field.key, value)} />
            ))}
            {group === "upscaling" && p.launch_profile === "mandy" && <FrameToolsRow project={p} fields={fields} />}
          </Group>
        )
      })}
    </div>
  )
}
