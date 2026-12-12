import { useState } from "react"
import { Button, type ButtonProps } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { run, useStore } from "@/lib/store"

export function askUpdate(repo: string) {
  const { snap, open } = useStore.getState()
  if (snap?.settings.skip_update_warning) void run({ type: "install", repo })
  else open({ kind: "update", repo })
}

export function UpdateWarningDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const [dontShow, setDontShow] = useState(false)

  const update = async () => {
    onClose()
    if (dontShow) await run({ type: "set_update_warning", show: false })
    void run({ type: "install", repo })
  }

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t("library.updateDialog.title")}
      description={t("library.updateDialog.description")}
      footer={
        <>
          <Button variant="primary" onClick={() => void update()}>
            {t("library.action.update")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <label className="flex cursor-pointer items-center gap-2.5 text-body text-fg-2">
        <input type="checkbox" checked={dontShow} onChange={(e) => setDontShow(e.target.checked)} className="size-4" />
        {t("library.updateDialog.dontShow")}
      </label>
    </Dialog>
  )
}

export function UpdateButton({ repo, children, ...props }: ButtonProps & { repo: string }) {
  return (
    <Button {...props} onClick={() => askUpdate(repo)}>
      {children}
    </Button>
  )
}
