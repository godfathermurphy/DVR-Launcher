import { useCallback, useEffect, useRef, useState } from "react"
import { Button } from "@/components/ui/button"
import { Group, Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import { run, useStore } from "@/lib/store"
import type { Action, ControlsView, Project } from "@/lib/types"
import { fromSlider, sensitivityText, SLIDER_STEPS, toSlider } from "./controls"

function SensitivityRow({ value, disabled, hint, onCommit }: { value: number; disabled: boolean; hint: string; onCommit(value: number): void }) {
  const t = useT()
  const [shown, setShown] = useState(value)
  const latest = useRef(value)
  const sent = useRef(value)
  useEffect(() => {
    setShown(value)
    latest.current = value
    sent.current = value
  }, [value])
  const commit = () => {
    if (latest.current === sent.current) return
    sent.current = latest.current
    onCommit(latest.current)
  }
  const label = t("library.controls.sensitivity")
  return (
    <Row label={label} hint={hint}>
      <input
        type="range"
        min={0}
        max={SLIDER_STEPS}
        step={1}
        value={toSlider(shown)}
        disabled={disabled}
        aria-label={label}
        aria-valuetext={sensitivityText(shown)}
        onChange={(e) => {
          const next = fromSlider(Number(e.target.value))
          latest.current = next
          setShown(next)
        }}
        onPointerUp={commit}
        onKeyUp={commit}
        onBlur={commit}
        className="w-44 cursor-pointer accent-accent disabled:cursor-default disabled:opacity-45"
      />
      <span className="w-11 text-end text-secondary text-fg-2 tabular-nums" dir="ltr">
        {sensitivityText(shown)}
      </span>
    </Row>
  )
}

export function ControlsTab({ project: p }: { project: Project }) {
  const t = useT()
  const [view, setView] = useState<ControlsView | null>(null)
  const playing = useStore((s) => !!s.snap && s.snap.job.running && s.snap.job.repo === p.repo && s.snap.job.stage_kind === "playing")
  const load = useCallback(() => {
    void run<ControlsView>({ type: "controls", repo: p.repo }).then((found) => found && setView(found))
  }, [p.repo])

  useEffect(load, [load, playing, p.installed])

  const act = async (action: Action, done?: string) => {
    const next = await run<ControlsView>(action, done)
    if (next) setView(next)
    else load()
  }

  if (!view) return null
  const offered = view.kind === "file" || view.kind === "switches"
  const locked = view.running && !view.live
  const description = !view.installed
    ? t("library.controls.install")
    : view.kind === "built_in"
      ? t("library.controls.builtIn")
      : view.kind === "unknown"
        ? t("library.controls.unknown")
        : t("library.controls.lead")
  const hint = [t("library.controls.sensitivityHint"), view.family === "victory" ? t("library.controls.pointer") : null, view.live ? t("library.controls.live") : null].filter(Boolean).join(" ")
  const notes = [
    view.preset && view.taken ? t("library.controls.taken", { name: view.taken }) : null,
    view.preset && !view.taken && view.own.length > 0 ? t("library.controls.own", { path: view.own[0] }) : null,
    view.family === "darner" && offered ? t("library.controls.darner") : null,
    view.preset && locked ? t("library.controls.running") : null,
  ].filter((note): note is string => note !== null)
  const showPreset = view.installed && offered
  const showSensitivity = view.sensitivity !== null && (view.kind === "built_in" || (view.kind === "file" && view.preset && !view.taken))
  const showFile = view.kind === "file" && view.preset && !!view.file

  if (!showPreset && !showSensitivity && !showFile) {
    return (
      <div className="max-w-[760px] px-1">
        <h3 className="text-body font-semibold text-fg">{t("library.controls.title")}</h3>
        <p className="mt-0.5 text-secondary text-fg-3">{description}</p>
      </div>
    )
  }

  return (
    <div className="max-w-[760px] space-y-8">
      <Group title={t("library.controls.title")} description={description}>
        {showPreset && (
          <Row label={t("library.controls.preset")} hint={view.kind === "file" ? t("library.controls.presetFile") : t("library.controls.presetSwitches")}>
            <Switch checked={view.preset} onCheckedChange={(on) => void act({ type: "set_controls_preset", repo: p.repo, on })} aria-label={t("library.controls.preset")} />
          </Row>
        )}
        {showSensitivity && view.sensitivity !== null && (
          <SensitivityRow value={view.sensitivity} disabled={view.kind === "file" && locked} hint={hint} onCommit={(value) => void act({ type: "set_controls_sensitivity", repo: p.repo, value })} />
        )}
        {showFile && view.file && (
          <Row label={t("library.controls.file")} hint={<bdi className="break-all">{view.file}</bdi>}>
            <Button size="sm" variant="secondary" disabled={!view.exists} onClick={() => void run({ type: "reveal_controls", repo: p.repo })}>
              {t("library.controls.open")}
            </Button>
            {view.restorable && (
              <Button size="sm" variant="ghost" disabled={locked} onClick={() => void act({ type: "restore_controls", repo: p.repo }, t("library.controls.restored"))}>
                {t("library.controls.restore")}
              </Button>
            )}
            <Button size="sm" variant="ghost" disabled={locked} onClick={() => void act({ type: "reset_controls", repo: p.repo }, t("library.controls.resetDone"))}>
              {t("library.controls.reset")}
            </Button>
          </Row>
        )}
      </Group>
      {notes.length > 0 && (
        <ul className="space-y-1.5 text-secondary text-fg-3">
          {notes.map((note) => (
            <li key={note} className="break-words">
              {note}
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
