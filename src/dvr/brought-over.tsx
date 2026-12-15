import { useEffect } from "react"
import { toast } from "sonner"
import { formatList, t, useLocale } from "@/i18n"
import { act } from "@/lib/api"
import { scheduleRefresh, useStore } from "@/lib/store"
import type { BroughtOver } from "@/lib/types"

const ID = "brought-over"

export function broughtOverText(news: BroughtOver): { title: string; lines: string[] } {
  const lines = [
    news.settings ? t("shell.broughtOver.settings") : null,
    news.pictures > 0 ? t("shell.broughtOver.pictures", { count: news.pictures }) : null,
    news.builds.length > 0 ? t("shell.broughtOver.builds", { count: news.builds.length, names: formatList(news.builds) }) : null,
    news.saves > 0 ? t("shell.broughtOver.saves", { count: news.saves }) : null,
  ].filter((line): line is string => line !== null)
  return { title: t("shell.broughtOver.title", { from: formatList(news.from) }), lines }
}

export function BroughtOverNotice() {
  const locale = useLocale()
  const accepted = useStore((s) => s.snap?.notice_accepted === true)
  const news = useStore((s) => (s.snap?.brought_over ? JSON.stringify(s.snap.brought_over) : null))
  useEffect(() => {
    if (!news || !accepted) return
    const { title, lines } = broughtOverText(JSON.parse(news) as BroughtOver)
    const seen = () => {
      toast.dismiss(ID)
      void act({ type: "dismiss_brought_over" }).then(scheduleRefresh, () => undefined)
    }
    toast.success(title, {
      id: ID,
      duration: Infinity,
      description: (
        <ul className="mt-1 space-y-1 text-fg-2">
          {lines.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      ),
      cancel: { label: t("common.ok"), onClick: seen },
      onDismiss: seen,
    })
  }, [news, accepted, locale])
  return null
}
