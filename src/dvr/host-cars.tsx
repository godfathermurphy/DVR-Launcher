import { useState } from "react"
import { Car, Check, ExternalLink, Loader2, Wrench } from "lucide-react"
import { useT } from "@/i18n"
import { act, openLink } from "@/lib/api"
import type { DvrHostCar } from "@/lib/types"
import { cn } from "@/lib/utils"
import { linkHost, webLink } from "./car-names"
import { carError } from "./mods"

export function HostCars({ repo, cars, className }: { repo: string; cars: DvrHostCar[] | undefined; className?: string }) {
  const t = useT()
  const [skipped, setSkipped] = useState<string[]>([])
  const [busy, setBusy] = useState<string | null>(null)
  const [said, setSaid] = useState<{ car: string; ok: boolean; text: string } | null>(null)
  const list = cars ?? []
  if (list.length === 0) return null
  const missing = list.filter((c) => c.state !== "here" && !skipped.includes(c.car)).length
  const prepare = (c: DvrHostCar) => {
    setBusy(c.car)
    setSaid(null)
    void act<{ car: string }>({ type: "dvr_car_prepare", repo, car: c.car, name: c.name, latin: c.latin, link: c.link })
      .then(() => setSaid({ car: c.car, ok: true, text: t("dvr.modsHub.cars.host.pick", { car: c.car }) }))
      .catch((error) => setSaid({ car: c.car, ok: false, text: carError(t, String(error)) }))
      .finally(() => setBusy(null))
  }
  return (
    <section className={cn("space-y-2", className)}>
      <div className="flex items-center gap-2">
        <Car className="size-4 text-[var(--dvr-accent-text)]" />
        <h4 className="text-[13px] font-semibold text-fg">{t("dvr.modsHub.cars.host.title")}</h4>
        <span className="ms-auto text-[11.5px] tabular-nums text-fg-4">{missing > 0 ? t("dvr.modsHub.cars.host.missingCount", { count: missing, total: list.length }) : t("dvr.modsHub.cars.host.allHere")}</span>
      </div>
      <p className="text-[12px] leading-relaxed text-fg-3">{t("dvr.modsHub.cars.host.lead")}</p>
      <ul className="divide-y divide-white/[0.05] overflow-hidden rounded-2xl bg-black/20">
        {list.map((c) => {
          const page = webLink(c.link)
          const skip = skipped.includes(c.car)
          const note = said?.car === c.car ? said : null
          return (
            <li key={c.car} className={cn("flex flex-wrap items-center gap-x-3 gap-y-2 px-3.5 py-2.5", skip && "opacity-60")}>
              <span className={cn("grid size-9 shrink-0 place-items-center rounded-xl", c.state === "here" ? "bg-[#35d49a]/12 text-[#7ee6bf]" : "bg-white/[0.05] text-fg-3")}>
                {c.state === "here" ? <Check className="size-4" /> : <Car className="size-4" />}
              </span>
              <span className="min-w-0 flex-1">
                <span className="block truncate text-[13.5px] font-semibold text-fg"><bdi dir="auto">{c.name || c.car}</bdi></span>
                <span className="mt-0.5 flex flex-wrap items-center gap-x-1.5 text-[11.5px] text-fg-3">
                  <span>{t("dvr.modsHub.cars.replaces", { car: c.car })}</span>
                  <span aria-hidden>·</span>
                  <span className={cn(c.state === "here" ? "text-[#7ee6bf]" : c.state === "other" ? "text-[#f6cf7f]" : "text-fg-2")} dir="auto">
                    {skip ? t("dvr.modsHub.cars.host.skipped") : c.state === "other" ? t("dvr.modsHub.cars.host.differs", { mine: c.mine }) : c.state === "here" ? t("dvr.modsHub.cars.host.here") : t("dvr.modsHub.cars.host.missing")}
                  </span>
                </span>
              </span>
              {page && (
                <button type="button" onClick={() => openLink(page)} title={t("dvr.modsHub.cars.openPage", { site: linkHost(page) })} aria-label={t("dvr.modsHub.cars.openPage", { site: linkHost(page) })} className="grid size-8 shrink-0 place-items-center rounded-lg text-fg-3 hover:bg-white/[0.07] hover:text-fg">
                  <ExternalLink className="size-3.5" />
                </button>
              )}
              {c.state !== "here" && !skip && (
                <span className="flex shrink-0 gap-1.5">
                  <button type="button" disabled={busy !== null} onClick={() => prepare(c)} className="dvr-primary flex h-8 items-center gap-1.5 rounded-lg px-3 text-[12px] font-semibold disabled:opacity-50">
                    {busy === c.car ? <Loader2 className="size-3.5 animate-spin" /> : <Wrench className="size-3.5" />}
                    {t("dvr.modsHub.cars.host.prepare")}
                  </button>
                  <button type="button" onClick={() => setSkipped((x) => [...x, c.car])} className="h-8 rounded-lg border border-white/10 px-3 text-[12px] text-fg-2 hover:bg-white/[0.06]">
                    {t("dvr.modsHub.cars.host.skip")}
                  </button>
                </span>
              )}
              {!page && c.state !== "here" && !skip && !note && <p className="basis-full text-[11.5px] text-fg-4">{t("dvr.modsHub.cars.host.noLink")}</p>}
              {note && <p role="status" className={cn("basis-full text-[12px] leading-relaxed", note.ok ? "text-[#7ee6bf]" : "text-[#ff9aa4]")}>{note.text}</p>}
            </li>
          )
        })}
      </ul>
    </section>
  )
}
