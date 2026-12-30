import { useCallback, useEffect, useMemo, useRef, useState } from "react"
import { AnimatePresence, motion } from "motion/react"
import { ArrowLeft, BookOpen, Check, ChevronDown, ClipboardPaste, Copy, Download, Globe, Loader2, Play, Power, Radio, Ticket, TriangleAlert, Users, Zap } from "lucide-react"
import { toast } from "sonner"
import { Dialog } from "@/components/ui/dialog"
import { useT } from "@/i18n"
import { act, copyText } from "@/lib/api"
import { useStore } from "@/lib/store"
import type { DvrModState, DvrModsView, OnlineAdapter, OnlineInvite, OnlineItem, OnlineReady, OnlineSession, OnlineView, OnlineWant, Project } from "@/lib/types"
import { cn } from "@/lib/utils"
import { startPlay } from "@/features/library/primary-action"
import { canPlay, defaultPicked, errorKey, hostStage, otherWays, waysFor, worthSaying } from "./online-logic"
import { HostCars } from "./host-cars"
import { errorText } from "./mods"
import { ActButton, ActProgress, GoButton } from "./play-button"
import { ServerList } from "./server-list"

const WANT_ICONS: Record<OnlineWant, typeof Users> = { story: BookOpen, servers: Globe, lobby: Zap }
const NAME_KEY = "dvr.online.name"
type Room = "doors" | "invite" | "join" | "servers"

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

const DOORS = { invite: "/gta6/art/jason-lucia-02.webp", join: "/gta6/art/leonida-keys.webp" } as const

function Door({ to, icon: Icon, onClick }: { to: keyof typeof DOORS; icon: typeof Users; onClick(): void }) {
  const t = useT()
  return (
    <button type="button" onClick={onClick} data-quiet style={{ "--dvr-corner": "22px" } as React.CSSProperties} className="dvr-cut group h-[216px] text-start">
      <span aria-hidden className="dvr-cut-shape" style={{ zIndex: -1 }}>
        <img src={DOORS[to]} alt="" draggable={false} className="size-full object-cover transition-transform duration-500 ease-out group-hover:scale-[1.04]" />
        <span className="absolute inset-0 bg-[#0b0710]/60 transition-colors duration-300 group-hover:bg-[#0b0710]/45" />
      </span>
      <span className="flex size-full flex-col justify-end gap-1.5 p-6">
        <Icon className="mb-auto size-7 text-white" />
        <span className="font-display text-[24px] font-extrabold leading-tight text-white">{t(`dvr.online.doors.${to}.title`)}</span>
        <span className="text-[13px] leading-snug text-white/80">{t(`dvr.online.doors.${to}.text`)}</span>
      </span>
      <span aria-hidden className="dvr-cut-frame" />
    </button>
  )
}

function Track({ steps, at }: { steps: string[]; at: number }) {
  return (
    <ol className="flex items-center gap-3">
      {steps.map((text, i) => {
        const done = i < at
        const now = i === at
        return (
          <li key={text} aria-current={now ? "step" : undefined} className={cn("flex min-w-0 items-center gap-3", i > 0 && "flex-1")}>
            {i > 0 && <span className={cn("h-px min-w-4 flex-1 transition-colors duration-300", i <= at ? "bg-[var(--dvr-accent)]" : "bg-white/12")} />}
            <span className={cn("grid size-7 shrink-0 place-items-center rounded-full text-[12.5px] font-bold tabular-nums ring-1 transition-colors duration-300", done ? "bg-[var(--dvr-accent)] text-[var(--dvr-on-accent)] ring-transparent" : now ? "bg-[var(--dvr-accent-soft)] text-fg ring-[var(--dvr-accent)]" : "text-fg-4 ring-white/15")}>{done ? <Check className="size-3.5" strokeWidth={3} /> : i + 1}</span>
            <span className={cn("truncate text-[13px]", now ? "font-semibold text-fg" : done ? "text-fg-2" : "text-fg-4")}>{text}</span>
          </li>
        )
      })}
    </ol>
  )
}

function Keys({ text }: { text: string }) {
  return (
    <>
      {text.split(/\b(F\d{1,2})\b/).map((part, i) => (i % 2 ? <kbd key={i} dir="ltr" className="mx-0.5 inline-grid h-6 min-w-8 place-items-center rounded-md border-b-2 border-white/25 bg-white/[0.12] px-1.5 font-display text-[12px] font-bold text-fg">{part}</kbd> : part))}
    </>
  )
}

function Back({ onClick }: { onClick(): void }) {
  const t = useT()
  return <button type="button" onClick={onClick} className="flex h-8 w-fit items-center gap-1.5 rounded-lg pe-3 text-[13px] text-fg-3 transition-colors hover:text-fg"><ArrowLeft className="size-4 rtl:-scale-x-100" />{t("dvr.online.back")}</button>
}

function More({ children, open = false }: { children: React.ReactNode; open?: boolean }) {
  const t = useT()
  return (
    <details open={open} className="group/more border-t border-white/[0.07] pt-3">
      <summary className="flex cursor-pointer list-none items-center gap-1.5 text-[12.5px] text-fg-3 transition-colors select-none hover:text-fg"><ChevronDown className="size-4 transition-transform group-open/more:rotate-180" />{t("dvr.online.more")}</summary>
      <div className="mt-3 grid gap-3">{children}</div>
    </details>
  )
}

const FIELD = "h-10 min-w-0 flex-1 rounded-xl bg-black/25 px-3.5 text-[13px] text-fg ring-1 ring-white/10 outline-none focus:ring-[var(--dvr-accent)]"

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return <label className="grid gap-1.5 text-[12px] text-fg-3">{label}<span className="flex gap-2">{children}</span></label>
}

function OnlineDialog({ p, onClose }: { p: Project; onClose(): void }) {
  const t = useT()
  const { view, refresh } = useOnline(p.repo)
  const [room, setRoom] = useState<Room>("doors")
  const [pasted, setPasted] = useState("")
  const session = view?.session && view.session.repo === p.repo ? view.session : null
  useEffect(() => {
    if (!view?.discord_join) return
    void act<{ secret: string | null }>({ type: "online_discord_take" }).then((r) => {
      if (r?.secret) {
        setPasted(r.secret)
        setRoom("join")
      }
    })
  }, [view?.discord_join])
  useEffect(() => {
    if (view?.newest?.repo === p.repo) void act({ type: "online_newest", repo: p.repo }).then(() => toast(t("dvr.online.newest"))).catch(() => {})
  }, [view?.newest?.repo, p.repo, t])
  const back = () => {
    setPasted("")
    setRoom("doors")
  }
  const stopped = view && !view.port?.moddable
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()} title={t("dvr.online.title")} eyebrow={<bdi>{p.name}</bdi>} className="w-[min(720px,calc(100vw-48px))] max-w-[720px]">
      <div className="pb-6">
        {view?.requests.map((r) => (
          <div key={r.id} className="mb-3 flex items-center gap-3 rounded-xl bg-white/[0.05] p-3 ring-1 ring-white/10">
            <Radio className="size-4 text-fg-2" />
            <span className="min-w-0 flex-1 truncate text-[13px] text-fg">{t("dvr.online.discord.ask", { name: r.name || r.id })}</span>
            <ActButton strong className="shrink-0" text={t("dvr.online.discord.accept")} onClick={() => void act({ type: "online_discord_answer", user: r.id, accept: true }).then(refresh)} />
            <button type="button" onClick={() => void act({ type: "online_discord_answer", user: r.id, accept: false }).then(refresh)} className="h-10 px-3 text-[12.5px] text-fg-3 hover:text-fg">{t("dvr.online.discord.decline")}</button>
          </div>
        ))}
        {view?.last && view.last.repo === p.repo && <LastCard p={p} view={view} onDone={refresh} onStart={onClose} />}
        {!view ? (
          <div className="grid h-[216px] place-items-center text-fg-3"><Loader2 className="size-5 animate-spin" /></div>
        ) : stopped ? (
          <p className="rounded-xl bg-white/[0.04] p-4 text-[13px] text-fg-2">{t("dvr.online.errors.no_mods")}</p>
        ) : session ? (
          session.hosting ? <HostRoom p={p} view={view} s={session} onChange={refresh} onStart={onClose} /> : <GuestRoom p={p} view={view} s={session} onChange={refresh} onStart={onClose} />
        ) : (
          <AnimatePresence mode="wait" initial={false}>
            <motion.div key={room} initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0 }} transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }}>
              {room === "doors" ? (
                <div className="grid gap-4">
                  <div className="grid grid-cols-2 gap-3">
                    <Door to="invite" icon={Users} onClick={() => setRoom("invite")} />
                    <Door to="join" icon={Ticket} onClick={() => setRoom("join")} />
                  </div>
                  <More>
                    <button type="button" onClick={() => setRoom("servers")} className="flex h-11 items-center gap-2.5 rounded-xl bg-white/[0.04] px-4 text-start text-[13px] text-fg-2 ring-1 ring-white/10 transition hover:bg-white/[0.08] hover:text-fg"><Globe className="size-4" />{t("dvr.online.tabs.servers")}</button>
                    {view.listed_only.length > 0 && (
                      <div className="text-[12px] text-fg-3">
                        <p>{t("dvr.online.listed.title")}</p>
                        <ul className="mt-1.5 grid gap-1 ps-4">
                          {view.listed_only.map((l) => <li key={l.name}><bdi>{l.name}</bdi>: {t(`dvr.online.listed.${l.why}` as "dvr.online.listed.closed")}</li>)}
                        </ul>
                      </div>
                    )}
                  </More>
                </div>
              ) : (
                <div className="grid gap-4">
                  <Back onClick={back} />
                  {room === "invite" ? <InviteRoom p={p} view={view} onChange={refresh} /> : room === "join" ? <JoinRoom p={p} adapters={view.adapters} initial={pasted} onChange={refresh} /> : <ServerList view={view} onPick={(text) => { setPasted(text); setRoom("join") }} />}
                </div>
              )}
            </motion.div>
          </AnimatePresence>
        )}
      </div>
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

const SCENES: Record<OnlineWant, [string, string]> = {
  story: ["/gta6/art/jason-lucia-01.webp", "object-[52%_30%]"],
  servers: ["/gta6/art/beach.webp", "object-[50%_40%]"],
  lobby: ["/gta6/art/lock-and-load.webp", "object-[60%_30%]"],
}

function WayCard({ want, on, disabled, onPick }: { want: OnlineWant; on: boolean; disabled: boolean; onPick(): void }) {
  const t = useT()
  const Icon = WANT_ICONS[want]
  const [src, place] = SCENES[want]
  return (
    <button type="button" role="radio" aria-checked={on} disabled={disabled} onClick={onPick} data-quiet={!on || undefined} style={{ "--dvr-corner": "17px" } as React.CSSProperties} className="dvr-cut group h-[164px] text-start">
      <span aria-hidden className="dvr-cut-shape" style={{ zIndex: -1 }}>
        <img src={src} alt="" draggable={false} className={cn("size-full object-cover transition-[transform,filter] duration-500 ease-out group-hover:scale-[1.05]", place, on ? "scale-[1.03]" : "brightness-[0.55] saturate-[0.45] group-hover:brightness-75 group-hover:saturate-100")} />
        <span className={cn("absolute inset-0 bg-linear-to-t from-15% transition-colors duration-300", on ? "from-[#1d0a30] via-[#1d0a30]/60 to-[#1d0a30]/5" : "from-[#0b0710] via-[#0b0710]/60 to-transparent")} />
        <span className={cn("absolute inset-x-0 bottom-0 h-[3px] origin-center bg-[var(--dvr-accent)] transition-transform duration-300 ease-out", on ? "scale-x-100" : "scale-x-0")} />
      </span>
      <span className="flex size-full flex-col justify-end gap-1 p-4">
        <span className="mb-auto flex items-start justify-between">
          <Icon className={cn("size-6 transition-colors", on ? "text-white" : "text-white/70")} />
          <span aria-hidden className={cn("me-3 grid size-6 place-items-center rounded-full transition-[transform,opacity] duration-200 ease-out", on ? "scale-100 bg-white text-[var(--dvr-accent)]" : "scale-50 opacity-0")}><Check className="size-3.5" strokeWidth={3.6} /></span>
        </span>
        <span className="font-display text-[16.5px] font-extrabold leading-tight text-white">{t(`dvr.online.wants.${want}.title`)}</span>
        <span className="line-clamp-2 min-h-[34px] text-[12px] leading-snug text-white/75">{t(`dvr.online.wants.${want}.text`)}</span>
      </span>
      <span aria-hidden className="dvr-cut-frame" />
    </button>
  )
}

function useModState(repo: string, id: string | null) {
  const [state, setState] = useState<DvrModState | null>(null)
  useEffect(() => {
    setState(null)
    if (!id) return
    let live = true
    const load = () => void act<DvrModsView>({ type: "dvr_mods", repo, nvidia: true }).then((v) => live && setState(v?.mods.find((m) => m.id === id) ?? null)).catch(() => {})
    load()
    const timer = setInterval(load, 900)
    return () => {
      live = false
      clearInterval(timer)
    }
  }, [repo, id])
  return state
}

function InviteRoom({ p, view, onChange }: { p: Project; view: OnlineView; onChange(): void }) {
  const t = useT()
  const ways = useMemo(() => waysFor(view), [view])
  const [chosen, setChosen] = useState<string | null>(null)
  const [name, setName] = useState(() => localStorage.getItem(NAME_KEY) ?? "")
  const [password, setPassword] = useState("")
  const [getting, setGetting] = useState<string | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const way = ways.find((w) => w.id === chosen) ?? ways[0]
  const adapter = view.adapters.find((a) => a.id === way?.id)
  const others = useMemo(() => otherWays(view), [view])
  const state = useModState(p.repo, getting)
  const host = useCallback(async (id: string) => {
    localStorage.setItem(NAME_KEY, name)
    try {
      await act({ type: "online_host", repo: p.repo, adapter: id, name, password })
      onChange()
    } catch (error) {
      setProblem(t(errorKey(error) as "dvr.online.errors.generic"))
    }
  }, [name, password, onChange, p.repo, t])
  const failed = state?.job?.state === "failed" ? state.job.error : null
  const here = !!getting && ways.some((w) => w.id === getting && w.installed)
  useEffect(() => {
    if (!getting) return
    if (failed) {
      setProblem(errorText(t, failed))
      setGetting(null)
      void act({ type: "online_put_back", repo: p.repo }).catch(() => {})
    } else if (here) {
      setGetting(null)
      void host(getting)
    }
  }, [getting, failed, here, host, p.repo, t])
  if (!way || !adapter) return <p className="rounded-xl bg-white/[0.04] p-4 text-[13px] text-fg-2">{t("dvr.online.none")}</p>
  const start = () => {
    setProblem(null)
    void act<{ installed: boolean }>({ type: "online_get", repo: p.repo, id: way.id }).then((r) => (r?.installed ? host(way.id) : setGetting(way.id))).catch((error) => setProblem(errorText(t, String(error).replace(/^Error:\s*/, ""))))
  }
  const progress = state?.progress
  return (
    <div className="grid gap-5">
      <Track steps={[t("dvr.online.track.ready"), t("dvr.online.track.open"), t("dvr.online.track.send")]} at={0} />
      {ways.length > 1 && (
        <div role="radiogroup" aria-label={t("dvr.online.title")} className="grid grid-cols-[repeat(auto-fit,minmax(170px,1fr))] gap-2.5">
          {ways.map((w) => <WayCard key={w.id} want={w.want} on={w.id === way.id} disabled={!!getting} onPick={() => setChosen(w.id)} />)}
        </div>
      )}
      {getting ? (
        state?.job?.state === "ready" ? (
          <ActButton strong className="h-12 w-full" icon={Check} text={t("dvr.online.ready.confirm")} onClick={() => void act({ type: "online_confirm", repo: p.repo, id: getting }).catch((error) => setProblem(String(error)))} />
        ) : (
          <ActProgress className="h-14 w-full" text={t("dvr.online.gettingReady", { mod: adapter.name })} share={progress && progress.total > 0 ? progress.done / progress.total : null} />
        )
      ) : (
        <div className="flex"><GoButton compact={false} icon={Users} text={t("dvr.online.makeInvite")} onClick={start} /></div>
      )}
      {problem && <p role="alert" className="text-[12.5px] text-[#ff9aa4]" dir="auto">{problem}</p>}
      <p className="-mt-2 text-center text-[12.5px] text-fg-3">{[adapter.name, t("dvr.online.upTo", { n: adapter.max_players }), ...(adapter.reach === "no_router_change" ? [t("dvr.online.chips.noRouter")] : []), ...(view.port?.family && !adapter.verified.includes(view.port.family) ? [t("dvr.online.chips.unverified")] : [])].map((x, i) => <span key={x}>{i > 0 && " · "}<bdi>{x}</bdi></span>)}</p>
      <More>
        <Field label={t("dvr.online.name")}><input value={name} onChange={(e) => setName(e.target.value.slice(0, 24))} placeholder={t("dvr.online.namePlaceholder")} className={FIELD} /></Field>
        {adapter.id === "viceLink" && <Field label={t("dvr.online.password")}><input value={password} onChange={(e) => setPassword(e.target.value.slice(0, 64))} placeholder={t("dvr.online.passwordHint")} className={FIELD} /></Field>}
        {others.length > 0 && (
          <div className="grid gap-1.5 text-[12px] text-fg-3">
            {t("dvr.online.alsoWorks")}
            {others.map((a) => (
              <div key={a.id} className="flex items-center gap-3 rounded-xl bg-white/[0.03] py-2 ps-3.5 pe-2 text-[13px] text-fg-2 ring-1 ring-white/10">
                <bdi className="min-w-0 flex-1 truncate">{a.name}</bdi>
                <button type="button" onClick={() => void host(a.id)} className="h-8 rounded-lg bg-white/[0.07] px-3 text-[12.5px] text-fg hover:bg-white/[0.13]">{t("dvr.online.host")}</button>
              </div>
            ))}
          </div>
        )}
      </More>
    </div>
  )
}

function JoinRoom({ p, adapters, initial, onChange }: { p: Project; adapters: OnlineAdapter[]; initial: string; onChange(): void }) {
  const t = useT()
  const [text, setText] = useState(initial)
  const [checked, setChecked] = useState<{ invite: OnlineInvite; ready: OnlineReady } | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const box = useRef<HTMLInputElement>(null)
  const check = useCallback(async (value: string) => {
    const said = value.trim()
    setProblem(null)
    setChecked(null)
    if (!said) return
    setBusy(true)
    try {
      setChecked(await act<{ invite: OnlineInvite; ready: OnlineReady }>({ type: "online_check", repo: p.repo, text: said }))
    } catch (error) {
      setProblem(t(errorKey(error) as "dvr.online.errors.generic"))
    } finally {
      setBusy(false)
    }
  }, [p.repo, t])
  useEffect(() => {
    setText(initial)
    if (initial) void check(initial)
  }, [initial, check])
  const give = (value: string) => {
    const short = value.slice(0, 4096)
    setText(short)
    void check(short)
  }
  const paste = async () => {
    const got = await navigator.clipboard.readText().catch(() => "")
    if (got.trim()) give(got)
    else box.current?.focus()
  }
  const join = async () => {
    try {
      await act({ type: "online_join", repo: p.repo, text })
      onChange()
    } catch (error) {
      setProblem(t(errorKey(error) as "dvr.online.errors.generic"))
    }
  }
  const invite = checked?.invite
  return (
    <div className="grid gap-5">
      <Track steps={[t("dvr.online.pasteInvite"), t("dvr.online.track.ready"), t("dvr.online.join")]} at={checked ? 1 : 0} />
      <div className="flex gap-2">
        <input ref={box} dir={text ? "ltr" : undefined} value={text} aria-label={t("dvr.online.paste")} onPaste={(e) => { e.preventDefault(); give(e.clipboardData.getData("text")) }} onChange={(e) => { setText(e.target.value.slice(0, 4096)); setChecked(null); setProblem(null) }} onKeyDown={(e) => e.key === "Enter" && void check(text)} placeholder={t("dvr.online.pastePlaceholder")} className={cn(FIELD, "h-12", text && "font-mono")} />
        {!checked && <ActButton strong={!text} disabled={busy} className="h-12 shrink-0" icon={text ? Check : ClipboardPaste} text={text ? t("dvr.online.check") : t("dvr.online.pasteInvite")} onClick={() => void (text ? check(text) : paste())} />}
      </div>
      {problem && <p role="alert" className="text-[12.5px] text-[#ff9aa4]" dir="auto">{problem}</p>}
      {checked && invite && (
        <motion.div initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.2 }} className="grid gap-4">
          <div className="rounded-2xl bg-white/[0.04] p-5 ring-1 ring-white/10">
            <p className="font-display text-[19px] font-extrabold text-fg">{invite.host ? t("dvr.online.friendWaits", { host: invite.host }) : t("dvr.online.friendPlain")}</p>
            <p className="mt-1 text-[12.5px] text-fg-3"><bdi>{invite.name ?? invite.adapter}</bdi>{invite.version && <> · <bdi>{invite.version}</bdi></>}{invite.game && <> · {t("dvr.online.gameBuild", { build: invite.game })}</>}</p>
            <div className="mt-3"><ReadyList items={checked.ready.items} adapters={adapters} /></div>
          </div>
          <div className="flex"><GoButton compact={false} text={t("dvr.online.join")} onClick={() => void join()} /></div>
        </motion.div>
      )}
    </div>
  )
}

function itemName(id: string, adapters: OnlineAdapter[]) {
  return adapters.find((a) => a.id === id)?.name ?? id
}

function ReadyList({ items, adapters }: { items: OnlineItem[]; adapters: OnlineAdapter[] }) {
  const t = useT()
  const shown = worthSaying(items)
  if (shown.length === 0) return <p className="flex items-center gap-2 text-[13px] text-[#7ee6bf]"><Check className="size-4" />{t("dvr.online.ready.all")}</p>
  return (
    <ul className="grid gap-2">
      {shown.map((item, i) => {
        const job = item.job
        return (
          <li key={`${item.id}-${item.what}-${i}`} className="flex items-start gap-2.5 text-[13px]">
            {job?.state === "running" ? <Loader2 className="mt-0.5 size-4 shrink-0 animate-spin text-[var(--dvr-accent-text)]" /> : item.blocks ? <TriangleAlert className="mt-0.5 size-4 shrink-0 text-[#f6cf7f]" /> : item.fix ? <Download className="mt-0.5 size-4 shrink-0 text-[var(--dvr-accent-text)]" /> : <span className="mx-1 mt-2 size-1.5 shrink-0 rounded-full bg-white/30" />}
            <span className={cn("min-w-0 flex-1 leading-relaxed", item.blocks ? "text-[#f6cf7f]" : item.required ? "text-fg" : "text-fg-3")}>
              {!item.required && item.what === "missing" && <span>{t("dvr.online.optional")} </span>}
              {t(`dvr.online.what.${item.what}`, { mod: itemName(item.id, adapters), mine: item.mine || "-", theirs: item.theirs || "-" })}
              {job?.state === "failed" && <span className="block text-[12px] text-[#ff9aa4]" dir="auto">{t("dvr.online.ready.failed", { error: job.error ?? "" })}</span>}
            </span>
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

function useRunning(repo: string) {
  return useStore((st) => !!st.snap?.job?.running && st.snap.job.repo === repo)
}

function useFail() {
  const t = useT()
  return useCallback((error: unknown) => void toast.error(t(errorKey(error) as "dvr.online.errors.generic")), [t])
}

function Foot({ view, s, onChange }: { view: OnlineView; s: OnlineSession; onChange(): void }) {
  const t = useT()
  const fail = useFail()
  const count = s.players.length || s.count
  return (
    <>
      {s.switched.length > 0 && <p className="text-[12px] text-fg-3">{t("dvr.online.switched", { mods: s.switched.map((id) => itemName(id, view.adapters)).join(", ") })}</p>}
      <div className="flex items-center gap-3 border-t border-white/[0.07] pt-3 text-[12.5px] text-fg-3">
        <span className={cn("size-2 shrink-0 rounded-full", s.connected ? "bg-[#35d49a]" : "bg-white/25")} />
        <span className="min-w-0 flex-1 truncate"><bdi>{s.adapter.name}</bdi> · {s.connected ? t("dvr.online.connected") : t("dvr.online.notConnected")}{count > 0 && <> · {t("dvr.online.players", { count })}{s.players.length > 0 && <>: <bdi>{s.players.join(", ")}</bdi></>}</>}</span>
        <button type="button" onClick={() => void act({ type: "online_end" }).then(onChange).catch(fail)} className="flex h-8 shrink-0 items-center gap-1.5 rounded-lg px-2.5 text-fg-3 transition-colors hover:bg-white/[0.06] hover:text-[#ff9aa4]"><Power className="size-3.5" />{t("dvr.online.end")}</button>
      </div>
    </>
  )
}

function InGame({ text }: { text: string }) {
  const t = useT()
  return (
    <div className="rounded-2xl bg-[var(--dvr-accent-soft)] p-5 ring-1 ring-[var(--dvr-accent-line)]">
      <p className="text-[12px] font-semibold text-[var(--dvr-accent-text)]">{t("dvr.online.inGame")}</p>
      <p className="mt-1.5 text-[15px] leading-[1.9] text-fg"><Keys text={text} /></p>
    </div>
  )
}

function InviteTicket({ s }: { s: OnlineSession }) {
  const t = useT()
  const [done, setDone] = useState(false)
  const copy = () => void copyText(s.invite!).then(() => { setDone(true); setTimeout(() => setDone(false), 2200) })
  return (
    <div className="grid gap-3">
      <div data-compact data-quiet style={{ "--dvr-corner": "18px" } as React.CSSProperties} className="dvr-cut">
        <span aria-hidden className="dvr-cut-core" />
        <div className="px-6 py-5">
          <p className="font-display text-[19px] font-extrabold text-fg">{t("dvr.online.sendNow")}</p>
          <p className="mt-1 text-[12.5px] leading-relaxed text-fg-3">{t("dvr.online.inviteHint")}{s.discord.listening && s.discord.fits && <> {t("dvr.online.discordOn")}</>}{s.base.cars > 0 && <> {t("dvr.modsHub.cars.host.inInvite")}</>}</p>
          <code dir="ltr" className="mt-3 block truncate font-mono text-[12.5px] text-fg-2" data-selectable>{s.invite}</code>
        </div>
        <span aria-hidden className="dvr-cut-frame" />
      </div>
      <ActButton strong tone={done ? "good" : undefined} className="h-14 w-full" icon={done ? Check : Copy} text={done ? t("dvr.online.copied") : t("dvr.online.copyInvite")} onClick={copy} />
    </div>
  )
}

function HostRoom({ p, view, s, onChange, onStart }: { p: Project; view: OnlineView; s: OnlineSession; onChange(): void; onStart(): void }) {
  const t = useT()
  const fail = useFail()
  const running = useRunning(p.repo)
  const [address, setAddress] = useState("")
  const [password, setPassword] = useState(s.password ?? "")
  const server = s.server
  const manual = s.adapter.host === "own_server"
  const step = stepKey(s)
  const serving = s.adapter.host === "sixm_server"
  const at = hostStage(s, running)
  const serverText = server ? t(`dvr.online.server.${server.phase}`, { build: server.build, error: server.error }) : ""
  const open = () => void play(p.repo).then((started) => started && !s.invite && onStart()).catch(fail)
  return (
    <div className="grid gap-5">
      <Track steps={[t("dvr.online.track.ready"), t("dvr.online.track.open"), t("dvr.online.track.send")]} at={at} />
      {server && server.phase !== "running" && (
        server.phase === "failed" || server.phase === "stopped"
          ? <p role="alert" className="text-[13px] text-[#ff9aa4]" dir="auto">{serverText}</p>
          : <ActProgress className="h-14 w-full" text={serverText} share={server.phase === "fetching" && server.total > 0 ? server.done / server.total : null} />
      )}
      {s.invite ? <InviteTicket s={s} /> : (running || manual) && step ? <InGame text={t(step, { mod: s.adapter.name, port: s.adapter.host_port })} /> : null}
      {!running && (!serving || server?.phase === "running") && (s.invite
        ? <ActButton className="h-12 w-full" icon={Play} text={t("dvr.online.track.open")} onClick={open} />
        : <div className="flex"><GoButton compact={false} text={t("dvr.online.track.open")} onClick={open} /></div>)}
      {!running && !s.invite && !manual && step && <p className="-mt-2 text-center text-[12.5px] leading-relaxed text-fg-3"><Keys text={t(step, { mod: s.adapter.name, port: s.adapter.host_port })} /></p>}
      {s.host_line && <div className="grid gap-1.5 text-[12px] text-fg-3">{t("dvr.online.ownGame")}<CopyLine text={s.host_line} /></div>}
      {(manual || s.adapter.host === "in_game_log") && (
        <More open={manual && !s.invite}>
          {(manual || !s.invite) && (
            <Field label={manual ? t("dvr.online.address") : t("dvr.online.link")}>
              <input dir="ltr" value={address} onChange={(e) => setAddress(e.target.value.slice(0, 260))} placeholder={t("dvr.online.addressPlaceholder")} className={cn(FIELD, "font-mono")} />
              <ActButton className="shrink-0" disabled={!address.trim()} text={t("dvr.online.setAddress")} onClick={() => void act({ type: "online_link", text: address }).then(onChange).catch(fail)} />
            </Field>
          )}
          {!manual && (
            <Field label={t("dvr.online.password")}>
              <input value={password} onChange={(e) => setPassword(e.target.value.slice(0, 64))} placeholder={t("dvr.online.passwordHint")} className={FIELD} />
              <ActButton className="shrink-0" text={t("dvr.online.setAddress")} onClick={() => void act({ type: "online_password", password }).then(onChange).catch(fail)} />
            </Field>
          )}
        </More>
      )}
      <Foot view={view} s={s} onChange={onChange} />
    </div>
  )
}

function GuestRoom({ p, view, s, onChange, onStart }: { p: Project; view: OnlineView; s: OnlineSession; onChange(): void; onStart(): void }) {
  const t = useT()
  const fail = useFail()
  const running = useRunning(p.repo)
  const [ready, setReady] = useState<OnlineReady | null>(null)
  const asked = useRef(false)
  useEffect(() => {
    let live = true
    const load = () => void act<OnlineReady>({ type: "online_ready", repo: p.repo }).then((r) => live && setReady(r)).catch(() => {})
    load()
    const timer = setInterval(load, 1500)
    return () => {
      live = false
      clearInterval(timer)
    }
  }, [p.repo])
  const wanted = useMemo(() => (ready ? defaultPicked(ready.items) : []), [ready])
  const fix = useCallback(() => void act({ type: "online_fix", repo: p.repo, ids: wanted }).catch(fail), [p.repo, wanted, fail])
  useEffect(() => {
    if (asked.current || !ready || ready.blocked || wanted.length === 0) return
    asked.current = true
    fix()
  }, [ready, wanted, fix])
  const job = ready?.items.find((i) => i.job?.state === "running")?.job
  const failed = ready?.items.some((i) => i.job?.state === "failed") ?? false
  const confirm = ready?.items.find((i) => i.job?.state === "confirm")
  const able = canPlay(ready)
  const step = stepKey(s)
  const go = async () => {
    if (!s.auto && s.line) await copyText(s.line).then(() => toast(t("dvr.online.lineCopied"))).catch(() => {})
    if (await play(p.repo)) onStart()
  }
  return (
    <div className="grid gap-5">
      <Track steps={[t("dvr.online.pasteInvite"), t("dvr.online.track.ready"), t("dvr.online.join")]} at={able ? 2 : 1} />
      {ready && !able && <div className="rounded-2xl bg-white/[0.04] p-5 ring-1 ring-white/10"><ReadyList items={ready.items} adapters={view.adapters} /></div>}
      {!ready || job ? (
        <ActProgress className="h-14 w-full" text={t("dvr.online.ready.working")} share={job?.total ? (job.done ?? 0) / job.total : null} />
      ) : confirm ? (
        <ActButton strong className="h-12 w-full" icon={Check} text={t("dvr.online.ready.confirm")} onClick={() => void act({ type: "online_confirm", repo: p.repo, id: confirm.id }).catch(fail)} />
      ) : able ? (
        <>
          {step && !s.auto && <InGame text={t(step, { mod: s.adapter.name, port: s.adapter.host_port })} />}
          {s.adapter.auto_join !== "mod_link" && !running && <div className="flex"><GoButton compact={false} text={t("dvr.online.playJoin")} onClick={() => void go().catch(fail)} /></div>}
          {step && s.auto && <p className="-mt-2 text-center text-[12.5px] text-fg-3">{t(step, { mod: s.adapter.name, port: s.adapter.host_port })}</p>}
          {!s.auto && s.line && <CopyLine text={s.line} />}
          {!s.auto && s.password && <div className="grid gap-1.5 text-[12px] text-fg-3">{t("dvr.online.password")}<CopyLine text={s.password} /></div>}
          {s.adapter.paste === "mod_launcher" && s.adapter.link && !s.auto && <ActButton strong className="h-12 w-full" text={t("dvr.online.openLink", { mod: s.adapter.name })} onClick={() => void act({ type: "online_open_link" }).catch(fail)} />}
        </>
      ) : wanted.length > 0 ? (
        <ActButton strong={failed} className="h-12 w-full" icon={Download} text={t("dvr.online.ready.getReady")} onClick={fix} />
      ) : null}
      <HostCars repo={p.repo} cars={ready?.cars} className="rounded-2xl bg-white/[0.04] p-5 ring-1 ring-white/10" />
      <Foot view={view} s={s} onChange={onChange} />
    </div>
  )
}
