import { Row } from "@/components/ui/group"
import { Switch } from "@/components/ui/switch"
import { useT } from "@/i18n"
import { run, useStore } from "@/lib/store"

export function IngameBarRow() {
  const t = useT()
  const on = useStore((s) => s.snap?.settings.ingame_bar ?? false)
  const windows = useStore((s) => s.snap?.brand.platform === "windows")
  if (!windows) return null
  return (
    <Row label={t("overlay.settings.label")} hint={t("overlay.settings.hint")}>
      <Switch checked={on} onCheckedChange={(v) => void run({ type: "set_settings", patch: { ingame_bar: v } })} aria-label={t("overlay.settings.label")} />
    </Row>
  )
}
