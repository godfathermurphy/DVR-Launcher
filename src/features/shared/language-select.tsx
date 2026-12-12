import { Select } from "@/components/ui/select"
import { LOCALE_NAMES, LOCALES, systemLocale, useT } from "@/i18n"
import { run, useStore } from "@/lib/store"

export function LanguageSelect({ className }: { className?: string }) {
  const t = useT()
  const choice = useStore((s) => s.snap?.settings.language) ?? "system"
  const options = [
    { value: "system", label: t("settings.language.system", { name: LOCALE_NAMES[systemLocale()] }) },
    ...LOCALES.map((locale) => ({ value: locale as string, label: LOCALE_NAMES[locale] })),
  ]
  return (
    <Select
      label={t("settings.language.label")}
      value={choice}
      options={options}
      className={className}
      onChange={(value) => void run({ type: "set_language", language: value === "system" ? null : value })}
    />
  )
}
