import { useEffect, useRef } from "react"
import { toast } from "sonner"
import { useLocale, useT } from "@/i18n"
import { run, useStore } from "@/lib/store"
import { offerKey } from "./found"

const TOAST_ID = "dvr-game-offer"

export function useGameOffer() {
  const t = useT()
  const locale = useLocale()
  const offer = useStore((s) => s.snap?.game_offer ?? null)
  const asked = useRef<string | null>(null)
  const key = offerKey(offer, locale)
  useEffect(() => {
    if (!offer || !key) {
      if (asked.current) toast.dismiss(TOAST_ID)
      asked.current = null
      return
    }
    if (asked.current === key) return
    asked.current = key
    const path = offer.dir
    toast(t("dvr.gameOffer.ask", { launcher: offer.launcher, path }), {
      id: TOAST_ID,
      duration: Infinity,
      action: { label: t("dvr.gameOffer.use"), onClick: () => void run({ type: "set_game_dir", path }) },
      cancel: { label: t("dvr.gameOffer.keep"), onClick: () => void run({ type: "decline_found_game", path }) },
    })
  }, [key, offer, t])
}
