import { useEffect, useMemo, useRef, useState, type ReactNode } from "react"
import { create } from "zustand"
import { ArrowLeft, Code2, Download, ExternalLink, Puzzle, Star, Users } from "lucide-react"
import { formatBytes, useLocale, useT } from "@/i18n"
import { inTauri, openLink } from "@/lib/api"
import { imagesIn, markdownHtml, SafeHtml, safeImage, sanitize, type SafeBase } from "@/lib/safe-html"
import { cn } from "@/lib/utils"
import type { CatalogMod, ModDetails, Picture } from "./catalog-types"

const useDetails = create<{ found: Record<string, ModDetails | "failed"> }>(() => ({ found: {} }))

async function loadDetails(mod: CatalogMod) {
  if (useDetails.getState().found[mod.id]) return
  if (!inTauri) {
    const mock = mod.vm6 ? (await import("@/dev/mock")).mockModDetails : { vm6: null, repo: null }
    useDetails.setState((s) => ({ found: { ...s.found, [mod.id]: mock } }))
    return
  }
  try {
    const { invoke } = await import("@tauri-apps/api/core")
    const details = await invoke<ModDetails>("dvr_mod_details", { source: mod.repo, owner: mod.vm6?.owner ?? null, slug: mod.vm6?.slug ?? null })
    useDetails.setState((s) => ({ found: { ...s.found, [mod.id]: details } }))
  } catch {
    useDetails.setState((s) => ({ found: { ...s.found, [mod.id]: "failed" } }))
  }
}

const PROSE =
  "space-y-3 break-words text-[13px] leading-relaxed text-fg-2 [&_a]:text-[var(--dvr-accent-text)] [&_a]:underline [&_a]:underline-offset-2 [&_blockquote]:border-s-2 [&_blockquote]:border-white/15 [&_blockquote]:ps-3 [&_code]:rounded [&_code]:bg-white/[0.07] [&_code]:px-1 [&_code]:text-[12px] [&_h1]:text-[17px] [&_h1]:font-semibold [&_h1]:text-fg [&_h2]:text-[15.5px] [&_h2]:font-semibold [&_h2]:text-fg [&_h3]:text-[14px] [&_h3]:font-semibold [&_h3]:text-fg [&_h4]:font-semibold [&_h4]:text-fg [&_hr]:border-white/10 [&_img]:inline-block [&_img]:h-auto [&_img]:max-w-full [&_img]:rounded-lg [&_li]:my-0.5 [&_ol]:list-decimal [&_ol]:ps-5 [&_pre]:overflow-auto [&_pre]:rounded-lg [&_pre]:bg-black/30 [&_pre]:p-3 [&_pre_code]:bg-transparent [&_summary]:cursor-pointer [&_table]:w-full [&_table]:border-collapse [&_td]:border [&_td]:border-white/10 [&_td]:px-2 [&_td]:py-1 [&_th]:border [&_th]:border-white/10 [&_th]:px-2 [&_th]:py-1 [&_th]:text-start [&_ul]:list-disc [&_ul]:ps-5"

function dayOf(date: string | null | undefined, locale: string) {
  const at = date ? Date.parse(date) : NaN
  return Number.isNaN(at) ? null : new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", year: "numeric" }).format(at)
}

function compact(n: number, locale: string) {
  return new Intl.NumberFormat(locale, { notation: "compact", maximumFractionDigits: 1 }).format(n)
}

function Gallery({ pictures, hidden, name }: { pictures: Picture[]; hidden: boolean; name: string }) {
  const t = useT()
  const [shown, setShown] = useState(0)
  const [broken, setBroken] = useState<Record<string, boolean>>({})
  const list = pictures.filter((p) => !broken[p.url])
  const big = list[Math.min(shown, list.length - 1)]
  if (hidden) return <div className="grid aspect-video place-items-center rounded-2xl border border-[#ff5d8f]/25 bg-[#ff5d8f]/[0.06] p-6 text-center text-[13px] text-fg-3">{t("dvr.modsHub.page.adultImages")}</div>
  if (!big)
    return (
      <div className="grid aspect-video place-items-center rounded-2xl bg-[linear-gradient(160deg,rgb(var(--dvr-accent-2-rgb)/0.35),#120a19)]">
        <Puzzle className="size-10 text-white/30" />
      </div>
    )
  return (
    <div className="space-y-2">
      <div className="aspect-video overflow-hidden rounded-2xl border border-white/[0.07] bg-black/40">
        <img key={big.url} src={big.url} alt={name} referrerPolicy="no-referrer" draggable={false} onError={() => setBroken((b) => ({ ...b, [big.url]: true }))} className="size-full object-contain" />
      </div>
      {list.length > 1 && (
        <div className="flex gap-2 overflow-x-auto pb-1">
          {list.map((p, i) => (
            <button
              key={p.url}
              type="button"
              aria-label={t("dvr.modsHub.page.picture", { n: i + 1 })}
              aria-pressed={p === big}
              onClick={() => setShown(i)}
              className={cn("h-14 w-24 shrink-0 overflow-hidden rounded-lg border transition", p === big ? "border-[var(--dvr-accent)]" : "border-white/10 opacity-70 hover:opacity-100")}
            >
              <img src={p.thumb ?? p.url} alt="" loading="lazy" referrerPolicy="no-referrer" draggable={false} onError={() => setBroken((b) => ({ ...b, [p.url]: true }))} className="size-full object-cover" />
            </button>
          ))}
        </div>
      )}
    </div>
  )
}

function Section({ title, children, aside }: { title: string; children: ReactNode; aside?: ReactNode }) {
  return (
    <section className="rounded-2xl border border-white/[0.07] bg-white/[0.025] p-5">
      <div className="mb-3 flex items-center justify-between gap-3">
        <h3 className="font-display text-[15px] font-bold text-fg">{title}</h3>
        {aside}
      </div>
      {children}
    </section>
  )
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-start justify-between gap-4 py-1.5 text-[12.5px]">
      <dt className="shrink-0 text-fg-4">{label}</dt>
      <dd className="min-w-0 text-end text-fg-2">{children}</dd>
    </div>
  )
}

export function ModPage({ mod, grown, blurb, category, action, onBack }: { mod: CatalogMod; grown: boolean; blurb: ReactNode; category: string; action: ReactNode; onBack: () => void }) {
  const t = useT()
  const locale = useLocale()
  const found = useDetails((s) => s.found[mod.id])
  const top = useRef<HTMLDivElement>(null)
  useEffect(() => {
    void loadDetails(mod)
  }, [mod])
  useEffect(() => {
    top.current?.scrollIntoView?.({ block: "start" })
  }, [mod.id])
  const details = found && found !== "failed" ? found : null
  const vm = details?.vm6 ?? null
  const repo = details?.repo ?? null
  const card = mod.vm6 ?? null
  const base: SafeBase | undefined = useMemo(() => (repo ? { raw: repo.raw_base, page: repo.page_base } : undefined), [repo])
  const readme = useMemo(() => (repo?.readme ? markdownHtml(repo.readme) : ""), [repo?.readme])
  const notes = useMemo(() => (repo?.latest?.notes ? markdownHtml(repo.latest.notes) : ""), [repo?.latest?.notes])
  const hidden = !!mod.adult && !grown
  const pictures = useMemo(() => {
    const out: Picture[] = []
    const add = (p: Picture) => {
      if (!out.some((o) => o.url === p.url)) out.push(p)
    }
    for (const p of vm?.media ?? []) add(p)
    if (!vm?.media.length && card?.thumb) add({ url: card.thumb, thumb: card.thumb })
    for (const url of [...imagesIn(sanitize(readme, base)), ...imagesIn(sanitize(notes, base))]) add({ url, thumb: null })
    return out.slice(0, 16)
  }, [vm, card, readme, notes, base])
  const author = vm?.creator?.name ?? card?.author ?? repo?.owner ?? null
  const avatar = repo?.avatar ? safeImage(repo.avatar) : null
  const page = !/^https:\/\/vicemods6\.com\//.test(mod.repo) ? mod.repo : null
  const version = mod.version ?? repo?.latest?.tag ?? null
  const size = card?.size ?? repo?.latest?.size ?? null
  const license = vm?.license ?? mod.license ?? repo?.license ?? null
  const builds = vm?.builds.length ? vm.builds : (card?.builds ?? [])
  const tags = card?.tags.length ? card.tags : (repo?.topics ?? [])
  const changelog = vm?.changelog ? { html: vm.changelog, base: undefined } : notes ? { html: notes, base } : null
  const full = repo?.latest?.all ?? card?.page ?? null
  const description = vm?.description ? { html: vm.description, base: undefined } : readme ? { html: readme, base } : null
  return (
    <div ref={top} className="scroll-mt-4 space-y-4">
      <button type="button" onClick={onBack} className="flex h-8 items-center gap-1.5 rounded-lg px-2 text-[13px] text-fg-3 transition hover:bg-white/[0.06] hover:text-fg">
        <ArrowLeft className="size-4 rtl:rotate-180" />
        {t("dvr.modsHub.page.back")}
      </button>
      <div className="grid gap-5 lg:grid-cols-[minmax(0,1.45fr)_minmax(0,1fr)]">
        <Gallery pictures={pictures} hidden={hidden} name={mod.name} />
        <div className="flex min-w-0 flex-col gap-3">
          <div className="flex flex-wrap gap-1.5 text-[11.5px]">
            <span className="rounded-md bg-[rgb(var(--dvr-accent-rgb)/0.14)] px-2 py-0.5 text-fg-2">{category}</span>
            {card?.code && (
              <span className="inline-flex items-center gap-1 rounded-md bg-white/[0.06] px-2 py-0.5 text-fg-3">
                <Code2 className="size-3" />
                {t("dvr.modsHub.library.code")}
              </span>
            )}
            {mod.adult && <span className="rounded-md bg-[#ff5d8f]/15 px-2 py-0.5 font-semibold text-[#ffb3c9]">18+</span>}
          </div>
          <h2 className="font-display text-[26px] font-extrabold leading-tight" dir="auto">
            {mod.name}
          </h2>
          {blurb}
          {author && (
            <p className="text-[12.5px] text-fg-3" dir="auto">
              {t("dvr.modsHub.library.by", { name: author })}
            </p>
          )}
          <div className="flex flex-wrap items-center gap-2 text-[12px] text-fg-2">
            {version && (
              <span className="rounded-md bg-white/[0.07] px-2 py-0.5" dir="ltr">
                {version}
              </span>
            )}
            {card && card.downloads > 0 && (
              <span className="inline-flex items-center gap-1" title={t("dvr.modsHub.page.downloads")}>
                <Download className="size-3.5 text-fg-4" />
                {compact(card.downloads, locale)}
              </span>
            )}
            {repo?.stars != null && (
              <span className="inline-flex items-center gap-1" title={t("dvr.modsHub.page.stars")}>
                <Star className="size-3.5 text-fg-4" />
                {compact(repo.stars, locale)}
              </span>
            )}
            {card?.rating != null && card.ratings > 0 && (
              <span className="inline-flex items-center gap-1" title={t("dvr.modsHub.page.rating")}>
                <Star className="size-3.5 fill-current text-[#f6cf7f]" />
                {card.rating.toLocaleString(locale, { maximumFractionDigits: 1 })}
              </span>
            )}
          </div>
          {action}
          <div className="flex flex-wrap gap-2">
            {page && (
              <button type="button" onClick={() => openLink(page)} className="flex h-8 items-center gap-1.5 rounded-lg border border-white/10 px-3 text-[12.5px] text-fg-2 hover:bg-white/[0.06]">
                <ExternalLink className="size-3.5" />
                {t("dvr.modsHub.page.source")}
              </button>
            )}
            {card && (
              <button type="button" onClick={() => openLink(card.page)} className="flex h-8 items-center gap-1.5 rounded-lg border border-white/10 px-3 text-[12.5px] text-fg-2 hover:bg-white/[0.06]">
                <ExternalLink className="size-3.5" />
                {t("dvr.modsHub.page.vm6Page")}
              </button>
            )}
          </div>
        </div>
      </div>
      <div className="grid gap-4 lg:grid-cols-[minmax(0,1.45fr)_minmax(0,1fr)]">
        <div className="min-w-0 space-y-4">
          <Section title={t("dvr.modsHub.page.description")}>
            {!found ? (
              <p className="text-[13px] text-fg-3">{t("dvr.modsHub.page.loading")}</p>
            ) : description ? (
              <SafeHtml html={description.html} base={description.base} images={!hidden} onLink={openLink} className={PROSE} />
            ) : (
              <p className="text-[13px] text-fg-3" dir="auto">
                {mod.summary || t("dvr.modsHub.page.noDescription")}
              </p>
            )}
          </Section>
          {(changelog || version) && (
            <Section
              title={t("dvr.modsHub.page.latest")}
              aside={
                full && (
                  <button type="button" onClick={() => openLink(full)} className="flex items-center gap-1 text-[12px] text-[var(--dvr-accent-text)] hover:underline">
                    {t("dvr.modsHub.page.fullChangelog")}
                    <ExternalLink className="size-3" />
                  </button>
                )
              }
            >
              <p className="mb-2 flex flex-wrap items-center gap-2 text-[12.5px] text-fg-3">
                {version && (
                  <span className="rounded-md bg-white/[0.07] px-2 py-0.5 text-fg-2" dir="ltr">
                    {version}
                  </span>
                )}
                {dayOf(repo?.latest?.date ?? mod.updated, locale)}
              </p>
              {changelog && <SafeHtml html={changelog.html} base={changelog.base} images={!hidden} onLink={openLink} className={PROSE} />}
            </Section>
          )}
        </div>
        <div className="min-w-0 space-y-4">
          <Section title={t("dvr.modsHub.page.details")}>
            <dl className="divide-y divide-white/[0.05]">
              {version && (
                <Row label={t("dvr.modsHub.page.version")}>
                  <bdi dir="ltr">{version}</bdi>
                </Row>
              )}
              {size != null && size > 0 && <Row label={t("dvr.modsHub.page.size")}>{formatBytes(size)}</Row>}
              {dayOf(mod.updated ?? repo?.pushed, locale) && <Row label={t("dvr.modsHub.page.updated")}>{dayOf(mod.updated ?? repo?.pushed, locale)}</Row>}
              {dayOf(card?.published ?? repo?.created, locale) && <Row label={t("dvr.modsHub.page.published")}>{dayOf(card?.published ?? repo?.created, locale)}</Row>}
              {builds.length > 0 && (
                <Row label={t("dvr.modsHub.page.builds")}>
                  <bdi dir="ltr">{builds.join(", ")}</bdi>
                </Row>
              )}
              <Row label={t("dvr.modsHub.page.kind")}>
                <bdi dir="ltr">{card?.kind || mod.kind}</bdi>
              </Row>
              {license && (
                <Row label={t("dvr.modsHub.page.license")}>
                  <bdi dir="ltr">{license}</bdi>
                </Row>
              )}
              {card && <Row label={t("dvr.modsHub.page.downloads")}>{card.downloads.toLocaleString(locale)}</Row>}
              {card && <Row label={t("dvr.modsHub.page.followers")}>{card.followers.toLocaleString(locale)}</Row>}
              {repo?.stars != null && <Row label={t("dvr.modsHub.page.stars")}>{repo.stars.toLocaleString(locale)}</Row>}
              {(vm?.needs.length ?? 0) > 0 && (
                <Row label={t("dvr.modsHub.page.needs")}>
                  <bdi dir="ltr">{vm?.needs.join(", ")}</bdi>
                </Row>
              )}
            </dl>
            {tags.length > 0 && (
              <div className="mt-3 flex flex-wrap gap-1.5">
                {tags.map((tag) => (
                  <span key={tag} className="rounded-md bg-white/[0.06] px-1.5 py-0.5 text-[11px] text-fg-3" dir="ltr">
                    {tag}
                  </span>
                ))}
              </div>
            )}
          </Section>
          {author && (
            <Section title={t("dvr.modsHub.page.author")}>
              <div className="flex items-start gap-3">
                {avatar && !hidden ? (
                  <img src={avatar} alt="" referrerPolicy="no-referrer" className="size-11 rounded-xl border border-white/10" />
                ) : (
                  <div className="grid size-11 shrink-0 place-items-center rounded-xl bg-[var(--dvr-accent-soft)] font-display text-[18px] font-bold text-[var(--dvr-accent-text)]">{author.slice(0, 1).toUpperCase()}</div>
                )}
                <div className="min-w-0 flex-1">
                  <div className="truncate text-[14px] font-semibold text-fg" dir="auto">
                    {author}
                  </div>
                  {vm?.creator?.handle && (
                    <div className="truncate text-[12px] text-fg-4" dir="ltr">
                      @{vm.creator.handle}
                    </div>
                  )}
                  {vm?.creator?.bio && (
                    <p className="mt-1.5 text-[12.5px] text-fg-3" dir="auto">
                      {vm.creator.bio}
                    </p>
                  )}
                  <dl className="mt-2">
                    {vm?.creator?.projects != null && <Row label={t("dvr.modsHub.page.projects")}>{vm.creator.projects.toLocaleString(locale)}</Row>}
                    {vm?.creator?.followers != null && (
                      <Row label={t("dvr.modsHub.page.followers")}>
                        <span className="inline-flex items-center gap-1">
                          <Users className="size-3" />
                          {vm.creator.followers.toLocaleString(locale)}
                        </span>
                      </Row>
                    )}
                    {dayOf(vm?.creator?.joined, locale) && <Row label={t("dvr.modsHub.page.joined")}>{dayOf(vm?.creator?.joined, locale)}</Row>}
                  </dl>
                  {repo?.owner_page && (
                    <button type="button" onClick={() => repo.owner_page && openLink(repo.owner_page)} className="mt-2 flex items-center gap-1 text-[12px] text-[var(--dvr-accent-text)] hover:underline">
                      {t("dvr.modsHub.page.authorPage")}
                      <ExternalLink className="size-3" />
                    </button>
                  )}
                </div>
              </div>
            </Section>
          )}
        </div>
      </div>
    </div>
  )
}
