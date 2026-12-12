import { useEffect } from "react"
import { toast } from "sonner"
import { t } from "@/i18n"
import { openLink } from "@/lib/api"
import { useStore } from "@/lib/store"

const OPENS = "vil.support.opens"
const LAST = "vil.support.last"
const NEVER = "vil.support.never"

const FROM_OPEN = 3
const EVERY_DAYS = 30

const DELAY_MS = 45_000

export function useSupportPrompt() {
  const ready = useStore((s) => !!s.snap?.notice_accepted)
  useEffect(() => {
    if (!ready || localStorage.getItem(NEVER)) return
    const opens = Number(localStorage.getItem(OPENS) ?? 0) + 1
    localStorage.setItem(OPENS, String(opens))
    const last = Number(localStorage.getItem(LAST) ?? 0)
    if (opens < FROM_OPEN || Date.now() - last < EVERY_DAYS * 86_400_000) return
    const timer = window.setTimeout(() => {
      const s = useStore.getState()
      if (!s.snap || s.screenshot || (s.snap.job.running && s.snap.job.stage_kind === "playing")) return
      localStorage.setItem(LAST, String(Date.now()))
      const link = s.snap.brand.support
      toast(t("shell.support.title"), {
        description: t("settings.about.supportHint"),
        duration: 15_000,
        action: { label: t("shell.support.open"), onClick: () => openLink(link) },
        cancel: { label: t("shell.support.never"), onClick: () => localStorage.setItem(NEVER, "1") },
      })
    }, DELAY_MS)
    return () => window.clearTimeout(timer)
  }, [ready])
}
