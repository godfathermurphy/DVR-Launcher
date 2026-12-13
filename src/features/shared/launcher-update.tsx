import { useEffect, useState } from "react"
import { toast } from "sonner"
import { cn } from "@/lib/utils"
import { Spinner } from "@/components/ui/spinner"
import { intlLocale, useT } from "@/i18n"
import { openLink } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { Snapshot } from "@/lib/types"

const LATER = "vilauncher.launcher-update-later"

const ANNOUNCED = "vilauncher.launcher-update-announced"

export function LauncherUpdate() {
  const t = useT()
  const u = useStore((s) => s.snap?.updater)
  const [, rerender] = useState(0)

  useEffect(() => {
    if (!u || u.state !== "available" || !u.tag) return
    if (localStorage.getItem(ANNOUNCED) === u.tag) return
    localStorage.setItem(ANNOUNCED, u.tag)
    toast(t("shell.update.out", { tag: u.tag }), {
      description: t("shell.update.outHint"),
      duration: 12000,
      action: { label: t("common.update"), onClick: () => void run({ type: "update_now" }) },
    })
  }, [u?.state, u?.tag])

  if (!u || !u.tag) return null
  const tag = u.tag
  if (u.state === "available") {
    if (localStorage.getItem(LATER) === tag) return null
    return (
      <Card>
        <p className="text-caption text-fg-2">{t("shell.update.out", { tag })}</p>
        <div className="mt-2 flex flex-wrap gap-1.5">
          <Btn primary onClick={() => void run({ type: "update_now" })}>{t("common.update")}</Btn>
          <Btn
            onClick={() => {
              localStorage.setItem(LATER, tag)
              rerender((n) => n + 1)
            }}
          >
            {t("common.later")}
          </Btn>
          <Btn onClick={() => openLink(u.releases)}>{t("shell.update.notes")}</Btn>
        </div>
      </Card>
    )
  }
  if (u.state === "downloading") {
    return (
      <Card>
        <p className="flex items-center gap-2 text-caption text-fg-2"><Spinner className="size-3" /> {t("shell.update.downloading", { tag })}</p>
      </Card>
    )
  }
  if (u.state === "downloaded") {
    return (
      <Card>
        <p className="text-caption text-fg-2">{t("shell.update.ready", { tag })}</p>
        {u.restart_error && <p className="mt-1 text-caption text-fg-3">{u.restart_error}</p>}
        <div className="mt-2">
          <Btn primary onClick={() => void run({ type: "update_now" })}>{t("shell.update.restart")}</Btn>
        </div>
      </Card>
    )
  }

  if (u.state === "failed") {
    return (
      <Card>
        <p className="text-caption text-fg-2">{t("shell.update.failed", { tag })}</p>
        {updateError(u, t) && <p className="mt-1 text-caption text-fg-3">{updateError(u, t)}</p>}
        <div className="mt-2 flex flex-wrap gap-1.5">
          <Btn primary onClick={() => void run({ type: "update_now" })}>{t("common.retry")}</Btn>
          <Btn onClick={() => openLink(u.releases)}>{t("shell.update.page")}</Btn>
        </div>
      </Card>
    )
  }
  return null
}

export function updateError(u: Snapshot["updater"], t: ReturnType<typeof useT>): string | null {
  if (u.state === "failed" && u.limited_until && u.limited_until > Date.now()) {
    const time = new Intl.DateTimeFormat(intlLocale(), { hour: "2-digit", minute: "2-digit" }).format(new Date(u.limited_until))
    return t("shell.update.limited", { time })
  }
  return u.error
}

function Card({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex gap-3 rounded-2xl border border-white/10 bg-[#140d1c]/95 p-3.5 shadow-[0_18px_48px_-12px_rgb(0_0_0/0.75)] backdrop-blur-xl [&_.text-caption]:text-[12.5px]">
      <img src="/logo.png" alt="" width={34} height={34} draggable={false} className="size-[34px] shrink-0 rounded-[10px]" />
      <div className="min-w-0 flex-1">{children}</div>
    </div>
  )
}

function Btn({ primary, className, ...rest }: React.ButtonHTMLAttributes<HTMLButtonElement> & { primary?: boolean }) {
  return <button type="button" {...rest} className={cn("h-8 rounded-lg px-3 text-[12.5px] font-semibold transition", primary ? "dvr-primary" : "text-fg-2 hover:bg-white/[0.07] hover:text-fg", className)} />
}
