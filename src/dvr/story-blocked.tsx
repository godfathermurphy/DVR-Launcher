import { useState } from "react"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { run, useStore } from "@/lib/store"

export function StoryBlockedDialog() {
  const t = useT()
  const blocked = useStore((s) => s.snap?.job.story_blocked ?? null)
  const repo = useStore((s) => s.snap?.job.repo ?? null)
  const generation = useStore((s) => s.snap?.job.generation ?? 0)
  const [closed, setClosed] = useState<number | null>(null)
  if (!blocked || !repo || closed === generation) return null
  const close = () => setClosed(generation)
  const go = () => {
    close()
    void run({ type: "change_without_copy", repo, change: blocked.change })
  }
  const footer = (
    <div className="flex w-full items-center justify-end gap-2">
      <button type="button" onClick={close} className="h-10 rounded-lg px-4 text-[14px] text-fg-2 transition hover:bg-white/[0.07] hover:text-fg">{t("common.close")}</button>
      <button type="button" onClick={go} className="flex h-10 items-center gap-2 rounded-lg border border-white/10 px-4 text-[14px] font-semibold text-fg-2 transition hover:border-[#ff6b7a]/40 hover:text-[#ffb3bb]">{t("dvr.progress.blockedGo")}</button>
    </div>
  )
  return (
    <Dialog open onOpenChange={(open) => !open && close()} title={t("dvr.progress.blockedTitle")} description={t("dvr.progress.blockedBody")} footer={footer} className="max-w-[520px]">
      <p className="text-[13px] text-[#f5c46b]" dir="auto">{blocked.reason}</p>
    </Dialog>
  )
}
