import { useEffect } from "react"
import { toast } from "sonner"
import { t } from "@/i18n"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import { startPlay } from "./primary-action"

const COUNTDOWN = 5

export function useAutoplay() {
  const repo = useStore((s) => s.snap?.autoplay ?? null)
  const alias = useAlias()
  useEffect(() => {
    if (!repo) return
    const snap = useStore.getState().snap
    const project = snap ? allProjects(snap).find((p) => p.repo === repo) : undefined
    const name = project ? alias(project).name : repo
    const id = `autoplay:${repo}`
    let left = COUNTDOWN
    let done = false
    const finish = () => {
      if (done) return
      done = true
      clearInterval(timer)
      toast.dismiss(id)
      void run({ type: "cancel_autoplay" })
    }
    const show = () =>
      toast(t("library.action.autoplay", { name, seconds: left }), {
        id,
        duration: Infinity,
        cancel: { label: t("common.cancel"), onClick: finish },
        onDismiss: finish,
      })
    const timer = setInterval(() => {
      left -= 1
      if (left > 0) return show()
      finish()
      void startPlay(repo)
    }, 1000)
    show()
    return () => {
      
      done = true
      clearInterval(timer)
      toast.dismiss(id)
    }
    // The name is read once: the countdown does not start again when it changes.
  }, [repo])
}
