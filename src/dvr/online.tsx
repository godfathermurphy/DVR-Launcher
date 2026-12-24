import { useCallback, useEffect, useMemo, useState } from "react"
import { AnimatePresence, motion } from "motion/react"
import { BookOpen, Check, ClipboardPaste, Copy, Globe, Loader2, LogIn, Play, Power, Radio, Server, ShieldAlert, TriangleAlert, Users, Zap } from "lucide-react"
import { toast } from "sonner"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { act, copyText } from "@/lib/api"
import { useStore } from "@/lib/store"
import type { DvrHostCar, OnlineAdapter, OnlineInvite, OnlineItem, OnlineReady, OnlineSession, OnlineView, OnlineWant, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { startPlay } from "@/features/library/primary-action"
import { canPlay, defaultPicked, errorKey, fixable, pickFor, WANTS } from "./online-logic"
import { HostCars } from "./host-cars"
import { ServerList } from "./server-list"

const WANT_ICONS: Record<OnlineWant, typeof Users> = { story: BookOpen, servers: Globe, lobby: Zap }
const NAME_KEY = "dvr.online.name"
type Tab = "play" | "join" | "servers"

function useOnline(repo: string) {
  const [view, setView] = useState<OnlineView | null>(null)
  const refresh = useCallback(async () => {
    const next = await act<OnlineView>({ type: "online_view", repo }).catch(() => null)
    if (next) setView(next)
    return next
  }, [repo])
  useEffect(() => {
    void refresh()
    const timer = setInterval(() => void refresh(), 2000)
    return () => clearInterval(timer)
  }, [refresh])
  return { view, refresh }
}

function Chip({ children, tone = "plain" }: { children: React.ReactNode; tone?: "plain" | "good" | "warn" }) {
  return (
    <span className={cn("inline-flex h-6 items-center gap-1 rounded-md px-2 text-[11.5px] font-medium ring-1", tone === "good" ? "bg-emerald-400/10 text-emerald-200 ring-emerald-300/20" : tone === "warn" ? "bg-amber-400/10 text-amber-200 ring-amber-300/20" : "bg-white/[0.05] text-fg-2 ring-white/10")}>
      {children}
    </span>
  )
}

function AdapterChips({ a, family }: { a: OnlineAdapter; family?: string | null }) {
  const t = useT()
  return (
    <span className="flex flex-wrap gap-1.5">
      <Chip tone={a.automatic ? "good" : "plain"}>{a.automatic ? t("dvr.online.chips.auto") : t("dvr.online.chips.oneStep")}</Chip>
      <Chip tone={a.reach === "no_router_change" ? "good" : "warn"}>{a.reach === "no_router_change" ? t("dvr.online.chips.noRouter") : t("dvr.online.chips.forward")}</Chip>
      {a.story && <Chip>{t("dvr.online.chips.story")}</Chip>}
      {family && !a.verified.includes(family) && <Chip tone="warn">{t("dvr.online.chips.unverified")}</Chip>}
    </span>
  )
}

function CopyLine({ text, label }: { text: string; label?: string }) {
  const t = useT()
  const [done, setDone] = useState(false)
  return (
    <div className="flex items-center gap-2 rounded-xl bg-black/25 p-1.5 ps-3 ring-1 ring-white/10">
      <code dir="ltr" className="min-w-0 flex-1 truncate font-mono text-[12.5px] text-fg">{text}</code>
      <button
        type="button"
        onClick={() => void copyText(text).then(() => { setDone(true); setTimeout(() => setDone(false), 1500) })}
        className="flex h-8 shrink-0 items-center gap-1.5 rounded-lg bg-white/[0.08] px-3 text-[12.5px] font-semibold text-fg transition hover:bg-white/[0.14]"
      >
        {done ? <Check className="size-3.5" /> : <Copy className="size-3.5" />}
        {done ? t("dvr.online.copied") : (label ?? t("dvr.online.copy"))}
      </button>
    </div>
  )
}

export function PlayWithFriendsButton({ p, className }: { p: Project; className?: string }) {
  const t = useT()
  const badge = useStore((s) => s.snap?.online)
  const [open, setOpen] = useState(false)
  const live = badge?.session?.repo === p.repo
  const waiting = !!badge?.discord_join || (badge?.requests ?? 0) > 0
  useEffect(() => {
    if (badge?.discord_join) setOpen(true)
  }, [badge?.discord_join])
  return (
    <>
      <button type="button" onClick={() => setOpen(true)} className={cn("relative flex h-11 items-center justify-center gap-2.5 rounded-xl bg-white/[0.06] px-5 text-[14px] font-semibold text-fg ring-1 ring-white/10 backdrop-blur transition hover:bg-white/[0.12]", className)}>
        <Users className="size-[17px]" />
        {t("dvr.online.button")}
        {(live || waiting) && <span className="absolute top-2 end-2 size-2 rounded-full bg-emerald-300" />}
      </button>
      {open && <OnlineDialog p={p} onClose={() => setOpen(false)} />}
    </>
  )
}

function OnlineDialog({ p, onClose }: { p: Project; onClose(): void }) {
  const t = useT()
  const { view, refresh } = useOnline(p.repo)
  const [tab, setTab] = useState<Tab>("play")
  const [pasted, setPasted] = useState("")
  const session = view?.session && view.session.repo === p.repo ? view.session : null
  useEffect(() => {
    if (!view?.discord_join) return
    void act<{ secret: string | null }>({ type: "online_discord_take" }).then((r) => {
      if (r?.secret) {
        setPasted(r.secret)
        setTab("join")
      }
    })
  }, [view?.discord_join])
  useEffect(() => {
    if (view?.newest?.repo === p.repo) void act({ type: "online_newest", repo: p.repo }).then(() => toast(t("dvr.online.newest"))).catch(() => {})
  }, [view?.newest?.repo, p.repo, t])
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("dvr.online.title")} eyebrow={<bdi>{p.name}</bdi>} className="max-w-[760px] w-[min(760px,calc(100vw-48px))]">
      {view?.requests.map((r) => (
        <div key={r.id} className="mb-3 flex items-center gap-3 rounded-xl bg-white/[0.05] p-3 ring-1 ring-white/10">
          <Radio className="size-4 text-fg-2" />
          <span className="min-w-0 flex-1 truncate text-[13px] text-fg">{t("dvr.online.discord.ask", { name: r.name || r.id })}</span>
          <button type="button" onClick={() => void act({ type: "online_discord_answer", user: r.id, accept: true }).then(refresh)} className="dvr-primary h-8 rounded-lg px-3 text-[12.5px] font-semibold">{t("dvr.online.discord.accept")}</button>
          <button type="button" onClick={() => void act({ type: "online_discord_answer", user: r.id, accept: false }).then(refresh)} className="h-8 rounded-lg bg-white/[0.06] px-3 text-[12.5px] text-fg-2 hover:bg-white/[0.12]">{t("dvr.online.discord.decline")}</button>
        </div>
      ))}
      {view?.last && view.last.repo === p.repo && <LastCard p={p} view={view} onDone={refresh} onStart={onClose} />}
      {!view ? (
        <div className="grid h-40 place-items-center text-fg-3"><Loader2 className="size-5 animate-spin" /></div>
      ) : session ? (
        <SessionPanel p={p} view={view} s={session} onChange={refresh} onStart={onClose} />
      ) : (
        <>
          <div role="tablist" aria-label={t("dvr.online.title")} className="mb-5 grid grid-cols-3 gap-1 rounded-2xl bg-white/[0.05] p-1">
            {(["play", "join", "servers"] as Tab[]).map((id) => (
              <button key={id} type="button" role="tab" aria-selected={tab === id} onClick={() => setTab(id)} className={cn("relative flex h-10 items-center justify-center gap-2 rounded-xl text-[13px] transition", tab === id ? "font-semibold text-fg" : "text-fg-3 hover:text-fg")}>
                {tab === id && <motion.span layoutId="online-tab" transition={{ type: "spring", stiffness: 520, damping: 40 }} className="absolute inset-0 rounded-xl bg-white/[0.09]" />}
                {id === "play" ? <Server className="relative size-4" /> : id === "join" ? <LogIn className="relative size-4" /> : <Globe className="relative size-4" />}
                <span className="relative">{t(`dvr.online.tabs.${id}`)}</span>
              </button>
            ))}
          </div>
          <AnimatePresence mode="wait">
            <motion.div key={tab} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.16 }}>
              {tab === "play" ? <PlayPanel p={p} view={view} onChange={refresh} /> : tab === "join" ? <JoinPanel p={p} adapters={view.adapters} initial={pasted} onChange={refresh} /> : <ServerList view={view} onPick={(text) => { setPasted(text); setTab("join") }} />}
            </motion.div>
          </AnimatePresence>
          {view.listed_only.length > 0 && (
            <details className="mt-5 text-[12px] text-fg-3">
              <summary className="cursor-pointer select-none">{t("dvr.online.listed.title")}</summary>
              <ul className="mt-2 grid gap-1 ps-4">
                {view.listed_only.map((l) => <li key={l.name}><bdi>{l.name}</bdi>: {t(`dvr.online.listed.${l.why}` as "dvr.online.listed.closed")}</li>)}
              </ul>
            </details>
          )}
        </>
      )}
    </Dialog>
  )
}

function LastCard({ p, view, onDone, onStart }: { p: Project; view: OnlineView; onDone(): void; onStart(): void }) {
  const t = useT()
  const last = view.last!
  const name = view.adapters.find((a) => a.id === last.mod_id)?.name ?? last.mod_id
  const offer = last.offer
  const use = async () => {
    try {
      const r = await act<{ port_job: boolean }>({ type: "online_known_good", repo: p.repo })
      onDone()
      if (!r?.port_job && (await play(p.repo))) onStart()
    } catch (error) {
      toast.error(t(errorKey(error) as "dvr.online.errors.generic"))
    }
  }
  return (
    <div className={cn("mb-4 rounded-2xl p-4 ring-1", last.outcome === "worked" ? "bg-emerald-400/[0.06] ring-emerald-300/15" : "bg-amber-400/[0.06] ring-amber-300/15")}>
      <p className="text-[13px] text-fg">{t(`dvr.online.outcome.${last.outcome}`, { mod: name })}</p>
      {last.restored.length > 0 && <p className="mt-1 text-[12.5px] text-fg-2">{t("dvr.online.restored", { mods: last.restored.join(", ") })}</p>}
      {offer && <p className="mt-2 text-[12.5px] text-fg-2">{t("dvr.online.goodPair", { port: offer.good.port || "-", mod: name, version: offer.good.version || "-" })}</p>}
      <div className="mt-3 flex gap-2">
        {offer && <button type="button" onClick={() => void use()} className="dvr-primary h-9 rounded-lg px-3 text-[12.5px] font-semibold">{t("dvr.online.useGood")}</button>}
        <button type="button" onClick={() => void act({ type: "online_dismiss" }).then(onDone)} className="h-9 rounded-lg bg-white/[0.06] px-3 text-[12.5px] text-fg-2 hover:bg-white/[0.12]">{t("dvr.online.dismiss")}</button>
      </div>
    </div>
  )
}

async function play(repo: string): Promise<boolean> {
  await act({ type: "online_arm", repo })
  return startPlay(repo)
}

function PlayPanel({ p, view, onChange }: { p: Project; view: OnlineView; onChange(): void }) {
  const t = useT()
  const [want, setWant] = useState<OnlineWant>("servers")
  const options = pickFor(view, want)
  const [chosen, setChosen] = useState<string | null>(null)
  const [name, setName] = useState(() => localStorage.getItem(NAME_KEY) ?? "")
  const [password, setPassword] = useState("")
  const [busy, setBusy] = useState(false)
  const pick = options.find((o) => o.id === chosen) ?? options[0]
  const adapter = view.adapters.find((a) => a.id === pick?.id)
  useEffect(() => setChosen(null), [want])
  if (!view.port?.moddable) return <p className="rounded-xl bg-white/[0.04] p-4 text-[13px] text-fg-2">{t("dvr.online.errors.no_mods")}</p>
  const host = async () => {
    if (!adapter) return
    setBusy(true)
    localStorage.setItem(NAME_KEY, name)
    try {
      await act({ type: "online_host", repo: p.repo, adapter: adapter.id, name, password })
      onChange()
    } catch (error) {
      toast.error(t(errorKey(error) as "dvr.online.errors.generic"))
    } finally {
      setBusy(false)
    }
  }
  const install = async () => {
    if (!adapter) return
    setBusy(true)
    try {
      await act({ type: "dvr_mod_run", id: adapter.id, repo: p.repo })
      toast(t("dvr.online.installing", { mod: adapter.name }))
    } catch (error) {
      toast.error(String(error))
    } finally {
      setBusy(false)
    }
  }
  return (
    <div className="grid gap-4">
      <div className="grid grid-cols-3 gap-2">
        {WANTS.map((w) => {
          const Icon = WANT_ICONS[w]
          const has = pickFor(view, w).length > 0
          return (
            <button key={w} type="button" onClick={() => setWant(w)} aria-pressed={want === w} className={cn("flex flex-col items-start gap-1.5 rounded-2xl p-3.5 text-start ring-1 transition", want === w ? "bg-white/[0.09] ring-white/25" : "bg-white/[0.03] ring-white/10 hover:bg-white/[0.06]", !has && "opacity-50")}>
              <Icon className="size-5 text-fg-2" />
              <span className="text-[13.5px] font-semibold text-fg">{t(`dvr.online.wants.${w}.title`)}</span>
              <span className="text-[12px] leading-snug text-fg-3">{t(`dvr.online.wants.${w}.text`)}</span>
            </button>
          )
        })}
      </div>
      {!adapter ? (
        <p className="rounded-xl bg-white/[0.04] p-4 text-[13px] text-fg-2">{t("dvr.online.none")}</p>
      ) : (
        <div className="grid gap-3 rounded-2xl bg-white/[0.04] p-4 ring-1 ring-white/10">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-[15px] font-semibold text-fg"><bdi>{adapter.name}</bdi></span>
            <AdapterChips a={adapter} family={view.port?.family} />
          </div>
          {options.length > 1 && (
            <div className="flex flex-wrap items-center gap-1.5 text-[12px] text-fg-3">
              <span>{t("dvr.online.alsoWorks")}</span>
              {options.filter((o) => o.id !== adapter.id).map((o) => (
                <button key={o.id} type="button" onClick={() => setChosen(o.id)} className="rounded-md bg-white/[0.05] px-2 py-1 text-fg-2 ring-1 ring-white/10 hover:bg-white/[0.1]"><bdi>{view.adapters.find((a) => a.id === o.id)?.name ?? o.id}</bdi></button>
              ))}
            </div>
          )}
          {adapter.warning === "removes_others" && <p className="flex items-start gap-2 text-[12.5px] text-amber-200/90"><ShieldAlert className="mt-0.5 size-4 shrink-0" />{t("dvr.online.what.removes_others", { mod: adapter.name })}</p>}
          <label className="grid gap-1 text-[12px] text-fg-3">
            {t("dvr.online.name")}
            <input value={name} onChange={(e) => setName(e.target.value.slice(0, 24))} placeholder={t("dvr.online.namePlaceholder")} className="h-9 rounded-lg bg-black/25 px-3 text-[13px] text-fg ring-1 ring-white/10 outline-none focus:ring-white/30" />
          </label>
          {adapter.id === "viceLink" && (
            <label className="grid gap-1 text-[12px] text-fg-3">
              {t("dvr.online.password")}
              <input value={password} onChange={(e) => setPassword(e.target.value.slice(0, 64))} placeholder={t("dvr.online.passwordHint")} className="h-9 rounded-lg bg-black/25 px-3 text-[13px] text-fg ring-1 ring-white/10 outline-none focus:ring-white/30" />
            </label>
          )}
          <div className="flex gap-2">
            {pick?.installed ? (
              <button type="button" disabled={busy} onClick={() => void host()} className="dvr-primary flex h-10 items-center gap-2 rounded-xl px-4 text-[13.5px] font-semibold disabled:opacity-60"><Server className="size-4" />{t("dvr.online.host")}</button>
            ) : pick?.in_catalog ? (
              <button type="button" disabled={busy} onClick={() => void install()} className="dvr-primary flex h-10 items-center gap-2 rounded-xl px-4 text-[13.5px] font-semibold disabled:opacity-60">{t("dvr.online.install", { mod: adapter.name })}</button>
            ) : (
              <p className="text-[12.5px] text-fg-2">{t("dvr.online.what.not_in_catalog", { mod: adapter.name })}</p>
            )}
          </div>
        </div>
      )}
    </div>
  )
}

function JoinPanel({ p, adapters, initial, onChange }: { p: Project; adapters: OnlineAdapter[]; initial: string; onChange(): void }) {
  const t = useT()
  const [text, setText] = useState(initial)
  const [checked, setChecked] = useState<{ invite: OnlineInvite; ready: OnlineReady; cars?: DvrHostCar[] } | null>(null)
  const [busy, setBusy] = useState(false)
  useEffect(() => setText(initial), [initial])
  const check = useCallback(async (value: string) => {
    if (!value.trim()) return
    setBusy(true)
    try {
      setChecked(await act<{ invite: OnlineInvite; ready: OnlineReady; cars?: DvrHostCar[] }>({ type: "online_check", repo: p.repo, text: value }))
    } catch (error) {
      setChecked(null)
      toast.error(t(errorKey(error) as "dvr.online.errors.generic"))
    } finally {
      setBusy(false)
    }
  }, [p.repo, t])
  useEffect(() => {
    if (initial) void check(initial)
  }, [initial, check])
  const join = async () => {
    try {
      await act({ type: "online_join", repo: p.repo, text })
      onChange()
    } catch (error) {
      toast.error(t(errorKey(error) as "dvr.online.errors.generic"))
    }
  }
  return (
    <div className="grid gap-3">
      <label className="grid gap-1.5 text-[12.5px] text-fg-3">
        {t("dvr.online.paste")}
        <textarea dir="ltr" value={text} onChange={(e) => { setText(e.target.value.slice(0, 4096)); setChecked(null) }} rows={3} placeholder={t("dvr.online.pastePlaceholder")} className="resize-none rounded-xl bg-black/25 p-3 font-mono text-[12.5px] text-fg ring-1 ring-white/10 outline-none focus:ring-white/30" />
      </label>
      <div className="flex gap-2">
        <button type="button" disabled={busy || !text.trim()} onClick={() => void check(text)} className="flex h-10 items-center gap-2 rounded-xl bg-white/[0.08] px-4 text-[13px] font-semibold text-fg hover:bg-white/[0.14] disabled:opacity-50"><ClipboardPaste className="size-4" />{t("dvr.online.check")}</button>
        {checked && <button type="button" onClick={() => void join()} className="dvr-primary flex h-10 items-center gap-2 rounded-xl px-4 text-[13px] font-semibold"><LogIn className="size-4" />{t("dvr.online.join")}</button>}
      </div>
      {checked && (
        <div className="grid gap-2 rounded-2xl bg-white/[0.04] p-4 ring-1 ring-white/10">
          <div className="flex flex-wrap items-center gap-2 text-[13px] text-fg">
            <span className="font-semibold"><bdi>{checked.invite.name ?? checked.invite.adapter}</bdi></span>
            {checked.invite.version && <Chip><bdi>{checked.invite.version}</bdi></Chip>}
            {checked.invite.host && <span className="text-fg-2">{t("dvr.online.from", { host: checked.invite.host })}</span>}
            {checked.invite.game && <span className="text-fg-3">{t("dvr.online.gameBuild", { build: checked.invite.game })}</span>}
          </div>
          <ReadyList items={checked.ready.items} adapters={adapters} readOnly />
          <HostCars repo={p.repo} cars={checked.cars} className="mt-2 border-t border-white/[0.07] pt-3" />
        </div>
      )}
    </div>
  )
}

function itemName(id: string, adapters: OnlineAdapter[]) {
  return adapters.find((a) => a.id === id)?.name ?? id
}

function ReadyList({ items, adapters, picked, onPick, readOnly }: { items: OnlineItem[]; adapters: OnlineAdapter[]; picked?: string[]; onPick?(id: string, on: boolean): void; readOnly?: boolean }) {
  const t = useT()
  if (items.length === 0) return <p className="flex items-center gap-2 text-[13px] text-emerald-200"><Check className="size-4" />{t("dvr.online.ready.all")}</p>
  return (
    <ul className="grid gap-1.5">
      {items.map((item, i) => {
        const job = item.job
        const tick = !readOnly && !!item.fix && !!onPick
        return (
          <li key={`${item.id}-${item.what}-${i}`} className="flex items-start gap-2.5 rounded-lg px-2 py-1.5 text-[12.5px]">
            {tick ? (
              <input type="checkbox" checked={picked?.includes(item.id) ?? false} onChange={(e) => onPick?.(item.id, e.target.checked)} className="mt-0.5 size-4 accent-white" aria-label={t(`dvr.online.fix.${item.fix!}`)} />
            ) : item.blocks ? <TriangleAlert className="mt-0.5 size-4 shrink-0 text-amber-300" /> : <span className="mt-1.5 size-1.5 shrink-0 rounded-full bg-white/30" />}
            <span className={cn("min-w-0 flex-1", item.blocks ? "text-amber-100" : item.required ? "text-fg" : "text-fg-2")}>
              {!item.required && item.what === "missing" && <span className="text-fg-3">{t("dvr.online.optional")} </span>}
              {t(`dvr.online.what.${item.what}`, { mod: itemName(item.id, adapters), mine: item.mine || "-", theirs: item.theirs || "-" })}
            </span>
            {job && job.state !== "none" && (
              <span className="shrink-0 text-[11.5px] text-fg-3">
                {job.state === "running" ? (job.total ? `${Math.round(((job.done ?? 0) / job.total) * 100)}%` : <Loader2 className="size-3.5 animate-spin" />) : job.state === "failed" ? t("dvr.online.ready.failed", { error: job.error ?? "" }) : job.state === "confirm" ? t("dvr.online.ready.confirm") : t("dvr.online.ready.done")}
              </span>
            )}
          </li>
        )
      })}
    </ul>
  )
}

type StepKey = `dvr.online.steps.${"viceHost" | "keroseneHost" | "ownServer" | "console" | "joinByLink" | "addonPage" | "modLauncher" | "auto"}`

function stepKey(s: OnlineSession): StepKey | "" {
  if (s.hosting) {
    if (s.adapter.host === "in_game_log") return "dvr.online.steps.viceHost"
    if (s.adapter.host === "in_game_status") return "dvr.online.steps.keroseneHost"
    if (s.adapter.host === "own_server") return "dvr.online.steps.ownServer"
    return ""
  }
  if (s.auto) return "dvr.online.steps.auto"
  const keys: Record<OnlineSession["adapter"]["paste"], StepKey> = {
    console: "dvr.online.steps.console",
    join_by_link: "dvr.online.steps.joinByLink",
    addon_page: "dvr.online.steps.addonPage",
    mod_launcher: "dvr.online.steps.modLauncher",
  }
  return keys[s.adapter.paste]
}

function SessionPanel({ p, view, s, onChange, onStart }: { p: Project; view: OnlineView; s: OnlineSession; onChange(): void; onStart(): void }) {
  const t = useT()
  const [ready, setReady] = useState<OnlineReady | null>(null)
  const [picked, setPicked] = useState<string[] | null>(null)
  const [address, setAddress] = useState("")
  const [password, setPassword] = useState(s.password ?? "")
  const job = useStore((st) => st.snap?.job)
  const gameRunning = !!job?.running && job.repo === p.repo
  useEffect(() => {
    if (s.hosting) return
    let live = true
    const load = () => void act<OnlineReady>({ type: "online_ready", repo: p.repo }).then((r) => live && setReady(r)).catch(() => {})
    load()
    const timer = setInterval(load, 2000)
    return () => {
      live = false
      clearInterval(timer)
    }
  }, [s.hosting, p.repo])
  const chosen = useMemo(() => picked ?? (ready ? defaultPicked(ready.items) : []), [picked, ready])
  const working = !!ready?.items.some((i) => i.job?.state === "running")
  const confirmIds = ready?.items.filter((i) => i.job?.state === "confirm").map((i) => i.id) ?? []
  const server = s.server
  const step = stepKey(s)
  const fail = (error: unknown) => toast.error(t(errorKey(error) as "dvr.online.errors.generic"))
  return (
    <div className="grid gap-4">
      <div className="flex flex-wrap items-center gap-2">
        <Chip tone="good">{s.hosting ? t("dvr.online.hosting") : t("dvr.online.joining")}</Chip>
        <span className="text-[15px] font-semibold text-fg"><bdi>{s.adapter.name}</bdi></span>
        <AdapterChips a={s.adapter} family={view.port?.family} />
        <span className="ms-auto flex items-center gap-1.5 text-[12px] text-fg-3">
          <span className={cn("size-2 rounded-full", s.connected ? "bg-emerald-300" : "bg-white/25")} />
          {s.connected ? t("dvr.online.connected") : t("dvr.online.notConnected")}
        </span>
      </div>
      {server && (
        <div className="flex items-center gap-2 text-[12.5px] text-fg-2">
          {(server.phase === "fetching" || server.phase === "starting") && <Loader2 className="size-3.5 animate-spin" />}
          {t(`dvr.online.server.${server.phase}`, { build: server.build, error: server.error })}
          {server.phase === "fetching" && server.total > 0 && <span className="tabular-nums text-fg-3">{Math.round((server.done / server.total) * 100)}%</span>}
        </div>
      )}
      {step && <p className="rounded-xl bg-white/[0.04] p-3 text-[13px] leading-relaxed text-fg-2">{t(step, { mod: s.adapter.name, port: s.adapter.host_port })}</p>}
      {s.hosting && s.adapter.host === "in_game_log" && (
        <label className="grid gap-1 text-[12px] text-fg-3">
          {t("dvr.online.password")}
          <span className="flex gap-2">
            <input value={password} onChange={(e) => setPassword(e.target.value.slice(0, 64))} placeholder={t("dvr.online.passwordHint")} className="h-9 min-w-0 flex-1 rounded-lg bg-black/25 px-3 text-[13px] text-fg ring-1 ring-white/10 outline-none focus:ring-white/30" />
            <button type="button" onClick={() => void act({ type: "online_password", password }).then(onChange).catch(fail)} className="h-9 rounded-lg bg-white/[0.08] px-3 text-[12.5px] text-fg hover:bg-white/[0.14]">{t("dvr.online.setAddress")}</button>
          </span>
        </label>
      )}
      {s.hosting && (s.adapter.host === "own_server" || (s.adapter.host === "in_game_log" && !s.invite)) && (
        <label className="grid gap-1 text-[12px] text-fg-3">
          {s.adapter.host === "own_server" ? t("dvr.online.address") : t("dvr.online.link")}
          <span className="flex gap-2">
            <input dir="ltr" value={address} onChange={(e) => setAddress(e.target.value.slice(0, 260))} placeholder={t("dvr.online.addressPlaceholder")} className="h-9 min-w-0 flex-1 rounded-lg bg-black/25 px-3 font-mono text-[12.5px] text-fg ring-1 ring-white/10 outline-none focus:ring-white/30" />
            <button type="button" disabled={!address.trim()} onClick={() => void act({ type: "online_link", text: address }).then(onChange).catch(fail)} className="h-9 rounded-lg bg-white/[0.08] px-3 text-[12.5px] text-fg hover:bg-white/[0.14] disabled:opacity-50">{t("dvr.online.setAddress")}</button>
          </span>
        </label>
      )}
      {s.hosting && (
        <div className="grid gap-2">
          <span className="text-[12px] font-medium text-fg-3">{t("dvr.online.invite")}</span>
          {s.invite ? <CopyLine text={s.invite} label={t("dvr.online.copyInvite")} /> : <p className="flex items-center gap-2 text-[12.5px] text-fg-3"><Loader2 className="size-3.5 animate-spin" />{t("dvr.online.inviteWaiting")}</p>}
          {s.invite && <p className="text-[12px] text-fg-3">{t("dvr.online.inviteHint")}</p>}
          {s.invite && s.base.cars > 0 && <p className="text-[12px] text-fg-3">{t("dvr.modsHub.cars.host.inInvite")}</p>}
          {s.invite && <p className="text-[12px] text-fg-3">{s.discord.listening && s.discord.fits ? t("dvr.online.discordOn") : !s.discord.fits ? t("dvr.online.discordLong") : null}</p>}
          {s.host_line && (
            <div className="grid gap-1.5">
              <span className="text-[12px] text-fg-3">{t("dvr.online.ownGame")}</span>
              <CopyLine text={s.host_line} />
            </div>
          )}
        </div>
      )}
      {!s.hosting && s.line && !s.auto && (
        <div className="grid gap-2">
          <CopyLine text={s.line} />
          {s.password && <CopyLine text={s.password} label={t("dvr.online.password")} />}
          {s.adapter.paste === "mod_launcher" && s.adapter.link && <button type="button" onClick={() => void act({ type: "online_open_link" }).catch(fail)} className="flex h-9 w-fit items-center gap-2 rounded-lg bg-white/[0.08] px-3 text-[12.5px] font-semibold text-fg hover:bg-white/[0.14]">{t("dvr.online.openLink", { mod: s.adapter.name })}</button>}
        </div>
      )}
      {!s.hosting && ready && (
        <div className="grid gap-2 rounded-2xl bg-white/[0.04] p-4 ring-1 ring-white/10">
          <span className="text-[12px] font-medium text-fg-3">{t("dvr.online.ready.title")}</span>
          <ReadyList items={ready.items} adapters={view.adapters} picked={chosen} onPick={(id, on) => setPicked(on ? [...chosen, id] : chosen.filter((x) => x !== id))} />
          {fixable(ready.items).length > 0 && (
            <div className="flex gap-2">
              <button type="button" disabled={working || chosen.length === 0} onClick={() => void act({ type: "online_fix", repo: p.repo, ids: chosen }).catch(fail)} className="flex h-9 items-center gap-2 rounded-lg bg-white/[0.08] px-3 text-[12.5px] font-semibold text-fg hover:bg-white/[0.14] disabled:opacity-50">
                {working && <Loader2 className="size-3.5 animate-spin" />}
                {working ? t("dvr.online.ready.working") : t("dvr.online.ready.getReady")}
              </button>
              {confirmIds.map((id) => <button key={id} type="button" onClick={() => void act({ type: "online_confirm", repo: p.repo, id }).catch(fail)} className="h-9 rounded-lg bg-white/[0.08] px-3 text-[12.5px] text-fg hover:bg-white/[0.14]">{t("dvr.online.ready.confirm")} <bdi>{itemName(id, view.adapters)}</bdi></button>)}
            </div>
          )}
        </div>
      )}
      {!s.hosting && <HostCars repo={p.repo} cars={ready?.cars} className="rounded-2xl bg-white/[0.04] p-4 ring-1 ring-white/10" />}
      {s.switched.length > 0 && <p className="text-[12px] text-fg-3">{t("dvr.online.switched", { mods: s.switched.map((id) => itemName(id, view.adapters)).join(", ") })}</p>}
      {s.players.length > 0 && <p className="text-[12.5px] text-fg-2">{t("dvr.online.players", { count: s.players.length })}: <bdi>{s.players.join(", ")}</bdi></p>}
      {s.players.length === 0 && s.count > 0 && <p className="text-[12.5px] text-fg-2">{t("dvr.online.players", { count: s.count })}</p>}
      <div className="flex flex-wrap gap-2">
        {s.adapter.auto_join !== "mod_link" && <button
          type="button"
          disabled={gameRunning || (!s.hosting && !canPlay(ready)) || (s.hosting && s.adapter.host === "sixm_server" && server?.phase !== "running")}
          onClick={() => void play(p.repo).then((started) => started && onStart()).catch(fail)}
          className="dvr-primary flex h-10 items-center gap-2 rounded-xl px-4 text-[13.5px] font-semibold disabled:opacity-50"
        >
          <Play className="size-4" />
          {s.hosting ? t("dvr.online.play") : t("dvr.online.playJoin")}
        </button>}
        <button type="button" onClick={() => void act({ type: "online_end" }).then(onChange).catch(fail)} className="flex h-10 items-center gap-2 rounded-xl bg-white/[0.06] px-4 text-[13px] text-fg-2 hover:bg-white/[0.12]"><Power className="size-4" />{t("dvr.online.end")}</button>
      </div>
    </div>
  )
}
