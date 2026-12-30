import { AlertTriangle, BookCopy, Check, CheckCircle2, Download, FileArchive, FolderOpen, Link2, ListOrdered, MoreHorizontal, Plus, Search, Star, Trash2 } from "lucide-react"
import { type ReactNode, useEffect, useState } from "react"
import { toast } from "sonner"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@/components/ui/menu"
import { Segmented } from "@/components/ui/segmented"
import { Spinner } from "@/components/ui/spinner"
import { Tooltip } from "@/components/ui/tooltip"
import { startPlay } from "@/features/library/primary-action"
import { UpdateWarningDialog } from "@/features/library/update-button"
import { SignInDialog } from "@/features/library/vicemods"
import { ResponsibilityDialog } from "@/features/shared/responsibility"
import { NvCacheDialog } from "@/dvr/nv-dialog"
import { AddMark, Picks } from "@/dvr/pictos"
import { PlaceDialog } from "@/dvr/place-dialog"
import { ActButton, ActProgress } from "@/dvr/play-button"
import { openPort } from "@/dvr/ports"
import { StoryPickDialog } from "@/dvr/stories"
import { formatList, useT } from "@/i18n"
import { pickFile, pickFolder, probeLink, saveFile } from "@/lib/api"
import { hideHome } from "@/lib/format"
import { allProjects, run, useAlias, useStore } from "@/lib/store"
import type { DownloadFile, LinkProbe, PlayChoice, PlayNext, SaveOption, SavesList } from "@/lib/types"
import { cn } from "@/lib/utils"
import { BulkDialog } from "./bulk-dialog"
import { adoptPicked, besideInstall, emptyFound, FoundBuilds, type FoundState, scanFolder, useScanOnOpen } from "./found-builds"
import { NoticeDialog } from "./notice-dialog"
import { chooseXboxFolder, SaveBackupsDialog, SaveImportDialog } from "./save-import"
import { SaveSlotsDialog, SaveTransferDialog } from "./save-transfer"
import { requestInstall, TrustDialog } from "./trust-dialog"

export function Dialogs() {
  const dialog = useStore((s) => s.dialog)
  const open = useStore((s) => s.open)
  const ready = useStore((s) => s.snap !== null)
  const close = () => open(null)
  if (!ready) return null
  return (
    <>
      <ImportDialog open={dialog?.kind === "import"} folder={dialog?.kind === "import" ? dialog.folder : undefined} onClose={close} />
      {dialog?.kind === "uninstall" && <UninstallDialog repo={dialog.repo} onClose={close} />}
      {dialog?.kind === "update" && <UpdateWarningDialog repo={dialog.repo} onClose={close} />}
      {dialog?.kind === "bulk" && <BulkDialog action={dialog.action} repos={dialog.repos} onClose={close} />}
      {dialog?.kind === "setup" && <SetupDialog repo={dialog.repo} onClose={close} />}
      {dialog?.kind === "trust" && <TrustDialog repo={dialog.repo} onClose={close} />}
      {dialog?.kind === "place" && <PlaceDialog key={dialog.repo} repo={dialog.repo} moving={dialog.moving} onClose={close} />}
      {dialog?.kind === "nv_cache" && <NvCacheDialog key={dialog.repo} repo={dialog.repo} onClose={close} />}
      {dialog?.kind === "saves" && <SavesDialog repo={dialog.repo} onClose={close} />}
      {dialog?.kind === "story" && <StoryPickDialog repo={dialog.repo} coop={dialog.coop} onClose={close} />}
      {dialog?.kind === "presets" && <PresetsDialog repo={dialog.repo} choice={dialog.choice} onClose={close} />}
      {dialog?.kind === "vicemods_signin" && <SignInDialog repo={dialog.repo} onClose={close} />}
      <MoveDialog />
      <ImportErrorDialog />
      <NoticeDialog />
    </>
  )
}

const WIDE = "h-12 flex-1"
const SIDE = "h-12 shrink-0"

function ImportDialog({ open, folder, onClose }: { open: boolean; folder?: string; onClose(): void }) {
  const t = useT()
  const busy = useStore((s) => s.snap!.job.running)
  const [mode, setMode] = useState<"link" | "zip" | "found">("link")

  const [found, setFound] = useState<FoundState>(emptyFound)
  const [adopting, setAdopting] = useState(false)
  const [askAdopt, setAskAdopt] = useState(false)
  useEffect(() => {
    if (open && folder) setMode("found")
    if (!open) setFound(emptyFound())
  }, [open, folder])
  useScanOnOpen(open, folder, setFound)

  const home = useStore((s) => besideInstall(s.snap?.settings.workspace, s.snap?.settings.install_dir_custom))
  useEffect(() => {
    if (open && mode === "found" && home && !found.folder && !found.scanning) void scanFolder(home, setFound)
  }, [open, mode, home, found.folder, found.scanning])
  const chooseFolder = async () => {
    const path = await pickFolder(t("dialogs.found.pick"))
    if (path) void scanFolder(path, setFound)
  }
  const adopt = async () => {
    setAdopting(true)
    try {
      if (await adoptPicked(found, setFound, t)) onClose()
    } catch (e) {
      setFound((s) => ({ ...s, error: String(e) }))
    } finally {
      setAdopting(false)
    }
  }

  const confirmAdopt = () => (acknowledged.includes("import-repo") ? void adopt() : (setAskAdopt(true), setAskImport(true)))
  const [link, setLink] = useState("")
  const [error, setError] = useState<string | null>(null)

  const [offer, setOffer] = useState<Extract<LinkProbe, { kind: "download" }> | null>(null)
  const [picked, setPicked] = useState<number | null>(null)
  const [address, setAddress] = useState<string | null>(null)
  const [checking, setChecking] = useState(false)
  useEffect(() => {
    if (open) {
      setLink("")
      setError(null)
      setOffer(null)
      setPicked(null)
      setAddress(null)
    }
  }, [open])
  const acknowledged = useStore((s) => s.snap!.settings.acknowledged)
  const [askImport, setAskImport] = useState(false)
  const add = async (address: string | null) => {
    try {
      const { act } = await import("@/lib/api")
      if (offer) {
        const file = picked === null ? null : offer.files[picked]
        if (!file) return
        await act({ type: "add_download", link: offer.link, file: file.key ?? file.name, name: offer.name })
        toast.success(t("dialogs.import.downloading", { name: file.name }))
      } else {
        const repo = await act<string>({ type: "add_repo_link", link: address ?? link })
        toast.success(t("dialogs.import.added"))
        openPort(repo)
      }
      onClose()
    } catch (e) {
      setError(String(e))
    }
  }

  const confirm = () => (acknowledged.includes("import-repo") ? void add(address) : setAskImport(true))

  const submit = async () => {
    if (offer) return confirm()
    setChecking(true)
    setError(null)
    try {
      const found = await probeLink(link.trim())
      if (found.kind === "download") {
        setOffer(found)
        setPicked(found.chosen)
      } else if (found.listed) {
        toast.success(t("dvr.ports.already"))
        openPort(found.listed)
        onClose()
      } else {
        setAddress(found.link)
        if (acknowledged.includes("import-repo")) await add(found.link)
        else setAskImport(true)
      }
    } catch (e) {
      setError(String(e))
    } finally {
      setChecking(false)
    }
  }
  const [zipPath, setZipPath] = useState<string | null>(null)
  const importZip = (path: string) => {
    void run({ type: "import_build_zip", path })
    onClose()
  }
  return (
    <>
    <Dialog
      open={open}
      onOpenChange={(o) => !o && onClose()}
      title={<span className="flex items-center gap-3"><AddMark />{t("dvr.ports.add")}</span>}
      description={t("dialogs.import.description")}
      className="max-w-[620px]"
      footer={
        mode === "found" ? (
          <>
            {found.found && found.found.length > 0 && !found.scanning ? (
              adopting ? <ActProgress text={t("dialogs.found.add", { count: found.picked.size })} share={null} /> : <ActButton strong icon={Plus} text={t("dialogs.found.add", { count: found.picked.size })} disabled={found.picked.size === 0} onClick={confirmAdopt} className={WIDE} />
            ) : (
              <ActButton strong icon={FolderOpen} text={t("dialogs.found.choose")} disabled={found.scanning} onClick={() => void chooseFolder()} className={WIDE} />
            )}
            {found.found && found.found.length > 0 && !found.scanning && <ActButton text={t("dialogs.found.another")} onClick={() => void chooseFolder()} className={SIDE} />}
            <ActButton text={t("common.cancel")} onClick={onClose} className={SIDE} />
          </>
        ) : mode === "link" ? (
          <>
            {offer ? (
              <ActButton strong icon={Download} text={t("dialogs.import.download")} disabled={picked === null || busy} onClick={() => void submit()} className={WIDE} />
            ) : checking ? (
              <ActProgress text={t("dialogs.import.checking")} share={null} />
            ) : (
              <ActButton strong icon={Plus} text={t("dvr.ports.add")} disabled={!link.trim()} onClick={() => void submit()} className={WIDE} />
            )}
            <ActButton text={t("common.cancel")} onClick={onClose} className={SIDE} />
          </>
        ) : (
          <>
            <ActButton
              strong
              icon={FileArchive}
              text={t("dialogs.import.chooseZip")}
              className={WIDE}
              disabled={busy}
              onClick={async () => {
                const path = await pickFile(t("dialogs.import.pickZip"), [{ name: t("dialogs.import.zip"), extensions: ["zip"] }])
                if (!path) return

                if (acknowledged.includes("import-repo")) importZip(path)
                else {
                  setZipPath(path)
                  setAskImport(true)
                }
              }}
            />
            <ActButton text={t("common.cancel")} onClick={onClose} className={SIDE} />
          </>
        )
      }
    >
      <Picks
        label={t("dialogs.import.what")}
        className="!w-full"
        value={mode}
        items={[
          { id: "link", text: t("dialogs.import.link"), icon: <Link2 aria-hidden className="size-[18px]" /> },
          { id: "zip", text: t("dialogs.import.zip"), icon: <FileArchive aria-hidden className="size-[18px]" /> },
          { id: "found", text: t("dialogs.found.tab"), icon: <FolderOpen aria-hidden className="size-[18px]" /> },
        ]}
        onPick={setMode}
      />
      {mode === "link" ? (
        <div className="mt-5 space-y-2">
          <label data-compact data-quiet dir="ltr" className="dvr-cut flex h-[52px] cursor-text items-center gap-3 px-5">
            <span aria-hidden className="dvr-cut-core" />
            <Link2 aria-hidden className="size-[18px] shrink-0 text-[var(--dvr-accent-text)]" />
            <input
              autoFocus
              dir="ltr"
              value={link}
              onChange={(e) => {
                setLink(e.target.value)
                setError(null)
                setOffer(null)
                setPicked(null)
                setAddress(null)
              }}
              onKeyDown={(e) => e.key === "Enter" && link.trim() && !checking && void submit()}
              placeholder="https://github.com/owner/project"
              aria-label={t("dialogs.import.link")}
              className="h-full min-w-0 flex-1 bg-transparent text-[14.5px] text-white !outline-none placeholder:text-fg-4"
            />
            <span aria-hidden className="dvr-cut-frame" />
          </label>
          {error && <p role="alert" className="dvr-snip flex items-start gap-2.5 bg-[#b4263b]/25 px-4 py-3 text-[13px] leading-snug font-semibold text-[#ffb3bb]"><AlertTriangle aria-hidden className="mt-px size-4 shrink-0" />{error}</p>}
          {offer ? <DownloadOffer offer={offer} picked={picked} onPick={setPicked} /> : <p className="text-caption text-fg-3">{t("dialogs.import.hosts")}</p>}
        </div>
      ) : mode === "zip" ? (
        <p className="mt-5 text-body text-fg-2">{t("dialogs.import.zipHint")}</p>
      ) : (
        <FoundBuilds state={found} set={setFound} />
      )}
      <div className="dvr-snip mt-5 flex items-start gap-3 bg-[#f2b33d]/12 px-4 py-3">
        <AlertTriangle aria-hidden className="mt-0.5 size-4 shrink-0 text-[#f6cf7f]" />
        <p className="text-[12.5px] leading-relaxed text-fg-2">{t("dialogs.import.trust")}</p>
      </div>
    </Dialog>
    <ResponsibilityDialog
      open={askImport}
      onOpenChange={(open) => {
        setAskImport(open)
        if (!open) {
          setZipPath(null)
          setAskAdopt(false)
        }
      }}
      id="import-repo"
      onAccept={() => {
        const pending = zipPath
        setZipPath(null)
        if (askAdopt) {
          setAskAdopt(false)
          void adopt()
        } else if (pending) importZip(pending)
        else void add(address)
      }}
    />
    </>
  )
}

const CLUE_WEIGHT = { dll: 6, program: 5, cargo: 4, name: 3, key: 3, text: 2 } as const

function FileReason({ file }: { file: DownloadFile }) {
  const t = useT()
  if (file.extra) return <>{t("dialogs.import.helper")}</>
  const score = { nvidia: 0, amd: 0, intel: 0 }
  for (const clue of file.clues) score[clue.vendor] += CLUE_WEIGHT[clue.kind]
  const ranked = (Object.keys(score) as (keyof typeof score)[]).sort((a, b) => score[b] - score[a])
  const top = ranked[0]
  if (score[top] === 0) return <>{t("dialogs.import.noMaker")}</>
  if (score[top] === score[ranked[1]]) return <>{t("dialogs.import.severalMakers")}</>
  const clue = file.clues.filter((c) => c.vendor === top).sort((a, b) => CLUE_WEIGHT[b.kind] - CLUE_WEIGHT[a.kind])[0]
  return <>{t(`dialogs.import.why.${clue.kind}`, { maker: t(`dialogs.import.makers.${top}`), detail: clue.detail })}</>
}

function DownloadOffer({ offer, picked, onPick }: { offer: Extract<LinkProbe, { kind: "download" }>; picked: number | null; onPick(index: number): void }) {
  const t = useT()
  const note =
    offer.decision === "matched" && offer.vendor
      ? t("dialogs.import.matched", { maker: t(`dialogs.import.makers.${offer.vendor}`) })
      : offer.decision === "neutral"
        ? t("dialogs.import.neutral")
        : offer.decision === "unsure"
          ? t("dialogs.import.unsure")
          : offer.decision === "system"
            ? t("dialogs.import.system")
            : null

  const file = picked === null ? null : offer.files[picked]
  const offVendor = file?.leans && offer.vendor && file.leans !== offer.vendor ? { file: file.leans, pc: offer.vendor } : null
  return (
    <div className="pt-1">
      <p className="text-body font-medium text-fg">{offer.name}</p>
      <p className="text-caption text-fg-3">
        {offer.version ? t("dialogs.import.from", { host: offer.host, version: offer.version }) : offer.host}
      </p>
      <div role="radiogroup" aria-label={t("dialogs.import.files")} className="mt-3 divide-y divide-line rounded-lg border border-line bg-fill-1">
        {offer.files.map((file, index) => (
          <button
            key={file.url}
            type="button"
            role="radio"
            aria-checked={picked === index}
            onClick={() => onPick(index)}
            className={cn(
              "flex w-full items-start gap-3 px-3 py-2.5 text-start transition-colors duration-150 first:rounded-t-lg last:rounded-b-lg hover:bg-fill-2 focus-visible:outline-none focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)]",
              picked === index && "bg-fill-2",
            )}
          >
            <span className={cn("mt-0.5 flex size-4 shrink-0 items-center justify-center rounded-full border", picked === index ? "border-accent bg-accent" : "border-line-2")}>
              {picked === index && <Check className="size-3 text-white" strokeWidth={3} />}
            </span>
            <span className="min-w-0 flex-1">
              <span className="block truncate font-mono text-secondary text-fg">{file.name}</span>
              <span className="block text-caption text-fg-3">
                <FileReason file={file} />
              </span>
            </span>
            <span className="shrink-0 text-caption text-fg-3 tabular-nums">
              {t(`dialogs.import.format.${file.format}`)}
              {file.size !== null && <> · {t("dialogs.import.size", { mb: Math.max(1, Math.round(file.size / 1048576)) })}</>}
            </span>
          </button>
        ))}
      </div>
      {note && <p className="mt-2 text-caption text-fg-3">{note}</p>}
      {offVendor && (
        <p className="mt-2 flex items-center gap-1.5 text-caption text-warn">
          <AlertTriangle className="size-3.5 shrink-0" />
          {t("dialogs.import.offVendor", { maker: t(`dialogs.import.makers.${offVendor.file}`), pc: t(`dialogs.import.makers.${offVendor.pc}`) })}
        </p>
      )}
    </div>
  )
}

function UninstallDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const alias = useAlias()
  const p = allProjects(snap).find((q) => q.repo === repo)
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={p ? t("dialogs.uninstall.title", { name: alias(p).name }) : t("dialogs.uninstall.titleUnknown")}
      description={t("dialogs.uninstall.description")}
      footer={
        <>
          <Button variant="danger-solid" onClick={() => { void run({ type: "uninstall", repo }); onClose() }}><Trash2 /> {t("common.uninstall")}</Button>
          <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
        </>
      }
    />
  )
}

function MoveDialog() {
  const t = useT()
  const pending = useStore((s) => s.snap!.pending_move)
  if (!pending) return null
  const answer = (a: "move" | "keep" | "cancel") => void run({ type: "confirm_move", answer: a })
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && answer("cancel")}
      title={t(pending.what === "cache" ? "dvr.place.cacheTitle" : "dialogs.move.title")}
      description={t(pending.what === "cache" ? "dvr.place.cacheLead" : "dialogs.move.description")}
      footer={
        <>
          <Button variant="primary" onClick={() => answer("move")}>{t("dialogs.move.move")}</Button>
          <Button onClick={() => answer("keep")}>{t("dialogs.move.keep")}</Button>
          <Button variant="ghost" onClick={() => answer("cancel")}>{t("common.cancel")}</Button>
        </>
      }
    >
      <dl className="space-y-2 rounded-lg border border-line bg-fill-1 p-3 font-mono text-caption">
        <div className="flex gap-3"><dt className="w-10 text-fg-3">{t("dialogs.move.from")}</dt><dd className="break-all text-fg-2">{pending.old}</dd></div>
        <div className="flex gap-3"><dt className="w-10 text-fg-3">{t("dialogs.move.to")}</dt><dd className="break-all text-fg">{pending.new}</dd></div>
      </dl>
    </Dialog>
  )
}

function ImportErrorDialog() {
  const t = useT()
  const error = useStore((s) => s.snap!.job.import_error)
  if (!error) return null
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && void run({ type: "dismiss_import_error" })}
      title={t("dialogs.importError")}
      description={error}
      footer={<Button variant="primary" onClick={() => void run({ type: "dismiss_import_error" })}>{t("common.ok")}</Button>}
    />
  )
}

function SetupDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const alias = useAlias()
  const p = allProjects(snap).find((q) => q.repo === repo)
  if (!p) return null
  const tools = snap.tools
  const toolsBusy = snap.job.running && !snap.job.repo
  const needTools = !p.installed && p.kind === "git"
  const needFiles = !p.standalone
  const toolsOk = !needTools || !!tools?.ready
  const filesOk = !needFiles || snap.files.ok
  const ready = toolsOk && filesOk
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={alias(p).name}
      title={p.installed ? t("dialogs.setup.titlePlay") : t("dialogs.setup.titleInstall")}
      description={ready ? t("dialogs.setup.ready") : t("dialogs.setup.needed")}
      footer={
        <>
          <Button
            variant="primary"
            disabled={!ready || snap.job.running}
            onClick={() => {
              onClose()
              if (p.installed) void startPlay(p.repo)
              else requestInstall(p)
            }}
          >
            {p.installed ? t("common.play") : t("common.install")}
          </Button>
          <Button variant="ghost" onClick={onClose}>{ready ? t("dialogs.setup.notNow") : t("common.later")}</Button>
        </>
      }
    >
      <ol className="space-y-2">
        {needTools && (
          <Step
            n={1}
            done={toolsOk}
            title={t("dialogs.setup.tools.title")}
            detail={!tools ? t("dialogs.setup.tools.checking") : tools.ready ? t("dialogs.setup.tools.ready") : toolsBusy ? snap.job.stage : t(snap.brand.platform === "macos" ? "dialogs.setup.tools.missingMac" : snap.brand.platform === "linux" ? "dialogs.setup.tools.missingLinux" : "dialogs.setup.tools.missing", { tools: formatList(tools.missing) })}
          >
            {tools && !tools.ready && (
              <Button size="sm" disabled={snap.job.running} onClick={() => void run({ type: "install_tools" })}>
                {toolsBusy ? <Spinner className="text-white" /> : <Download />} {toolsBusy ? t("dialogs.setup.tools.installing") : t("common.install")}
              </Button>
            )}
          </Step>
        )}
        {needFiles && (
          <Step
            n={needTools ? 2 : 1}
            done={filesOk}
            title={t("dialogs.setup.files.title")}
            detail={snap.files.ok ? t("dialogs.setup.files.found") : snap.files.unplugged ? t("dialogs.setup.files.unplugged") : snap.files.find_error ?? (snap.files.chosen ? t("dialogs.setup.files.missing", { files: formatList(snap.files.missing) }) : t("dialogs.setup.files.hint"))}
          >
            {!filesOk && (
              <>
                <Button size="sm" variant="ghost" disabled={snap.files.searching} onClick={() => void run({ type: "find_game_files" })}>
                  {snap.files.searching ? <Spinner /> : <Search />} {t("common.find")}
                </Button>
                <Button size="sm" onClick={async () => { const d = await pickFolder(t("dialogs.setup.files.pick")); if (d) void run({ type: "set_game_dir", path: d }) }}>
                  <FolderOpen /> {t("common.choose")}
                </Button>
              </>
            )}
          </Step>
        )}
      </ol>
    </Dialog>
  )
}

function Step({ n, done, title, detail, children }: { n: number; done: boolean; title: string; detail: string; children?: React.ReactNode }) {
  return (
    <li className="flex items-center gap-3.5 rounded-lg border border-line bg-fill-1 p-3.5">
      <span className={cn("grid size-7 shrink-0 place-items-center rounded-full text-secondary font-semibold", done ? "bg-ok/15 text-ok" : "bg-fill-3 text-fg-2")}>
        {done ? <Check className="size-4" /> : n}
      </span>
      <div className="min-w-0 flex-1">
        <p className="text-body font-medium text-fg">{title}</p>
        <p className="text-secondary text-fg-3">{detail}</p>
      </div>
      <div className="flex shrink-0 gap-1.5">{children}</div>
    </li>
  )
}

function PresetsDialog({ repo, choice, onClose }: { repo: string; choice: PlayChoice; onClose(): void }) {
  const open = useStore((s) => s.open)
  const t = useT()
  const [picked, setPicked] = useState<number | null>(choice.recommended)
  const rows = [{ title: t("dialogs.presets.current"), detail: t("dialogs.presets.currentDetail") }, ...choice.options]
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      title={t("dialogs.presets.title")}
      description={t("dialogs.presets.description")}
      footer={
        <>
          <Button
            variant="primary"
            onClick={async () => {
              const next = await run<PlayNext>({ type: "confirm_preset", repo, index: picked })
              if (!next) return
              if (next.next === "saves") open({ kind: "saves", repo })
              else if (next.next === "story") open({ kind: "story", repo, coop: next.coop })
              else onClose()
            }}
          >
            {t("common.continue")}
          </Button>
          <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
        </>
      }
    >
      <div role="radiogroup" className="space-y-1.5">
        {rows.map((r, i) => {
          const index = i === 0 ? null : i - 1
          return <Choice key={i} selected={picked === index} onSelect={() => setPicked(index)} title={r.title} detail={r.detail} />
        })}
      </div>
    </Dialog>
  )
}

function Choice({ selected, onSelect, title, detail, icon }: { selected: boolean; onSelect(): void; title: string; detail?: string; icon?: React.ReactNode }) {
  return (
    <button
      type="button"
      role="radio"
      aria-checked={selected}
      onClick={onSelect}
      className={cn(
        "flex w-full cursor-pointer items-center gap-3 rounded-lg border px-3.5 py-3 text-start transition-colors duration-150",
        selected ? "border-accent/50 bg-accent-soft" : "border-line bg-fill-1 hover:bg-fill-2",
      )}
    >
      <span className={cn("grid size-4 shrink-0 place-items-center rounded-full border", selected ? "border-accent bg-accent" : "border-fg-4")}>
        {selected && <span className="size-1.5 rounded-full bg-white" />}
      </span>
      {icon}
      <span className="min-w-0 flex-1">
        <span className="block truncate text-body font-medium text-fg">{title}</span>
        {detail && <span className="block break-words whitespace-normal text-secondary text-fg-3">{detail}</span>}
      </span>
    </button>
  )
}

function SaveRowActions({ option, folder, slots, onFolder, onFavorite, onSlots, onDelete }: {
  option: SaveOption
  folder: boolean
  slots: boolean
  onFolder(): void
  onFavorite(): void
  onSlots(): void
  onDelete(): void
}) {
  const t = useT()
  const exportable = option.path ?? option.source ?? null
  const menu = !!option.source || slots || !!exportable
  return (
    <>
      {folder && (
        <Tooltip label={t("common.openFolder")}>
          <Button size="icon-sm" variant="ghost" aria-label={t("common.openFolder")} onClick={onFolder}><FolderOpen /></Button>
        </Tooltip>
      )}
      {menu && (
        <Menu>
          <Tooltip label={t("library.hero.more")}>
            <MenuTrigger asChild>
              <Button size="icon-sm" variant="ghost" aria-label={t("library.hero.more")}><MoreHorizontal /></Button>
            </MenuTrigger>
          </Tooltip>
          <MenuContent align="end">
            {option.source && <MenuItem onSelect={onFavorite}><Star /> {t("dialogs.saves.favorite")}</MenuItem>}
            {slots && <MenuItem onSelect={onSlots}><ListOrdered /> {t("saveImport.slotList.open")}</MenuItem>}
            {exportable && (
              <MenuItem
                onSelect={async () => {
                  const path = await saveFile(t("dialogs.saves.exportTitle"), "DVR Launcher Save.zip", [{ name: t("dialogs.saves.exportType"), extensions: ["zip"] }])
                  if (path) void run({ type: "export_save", source: exportable, path }, t("dialogs.saves.exported"))
                }}
              >
                <Download /> {t("common.export")}
              </MenuItem>
            )}
            {exportable && (
              <>
                <MenuSeparator />
                <MenuItem className="text-bad" onSelect={onDelete}><Trash2 /> {t("common.delete")}</MenuItem>
              </>
            )}
          </MenuContent>
        </Menu>
      )}
    </>
  )
}

type SaveTab = "this_build" | "other_builds" | "favorites"

const SAVE_ART = ["/gta6/art/jason-lucia-02.webp", "/gta6/art/vice-city.webp"]
const ROW_ART = ["rooftop", "leonida-keys", "motel", "beach", "port-gellhorn", "mount-kalaga", "grassrivers", "ambrosia", "lock-and-load", "robbery"]

function SaveRows({ options, from, index, tab, screenshot, onPick, actions }: {
  options: SaveOption[]
  from: number
  index: number
  tab: SaveTab
  screenshot: boolean
  onPick(i: number): void
  actions(o: SaveOption): ReactNode
}) {
  const t = useT()
  return (
    <div role="radiogroup" aria-label={t("dialogs.saves.title")} className="max-h-[248px] space-y-1.5 overflow-y-auto pe-0.5">
      {options.slice(from).map((o, k) => {
        const i = from + k
        const selected = i === index
        const title = screenshot ? t("dialogs.saves.example", { n: String(i + 1).padStart(2, "0") }) : o.title
        const where = o.folder && !screenshot ? hideHome(o.folder) : o.detail
        return (
          <div
            key={`${tab}-${i}`}
            className={cn(
              "group flex items-center gap-1 rounded-xl pe-2 transition-colors duration-150",
              selected ? "bg-[rgb(var(--dvr-accent-rgb)/0.14)] ring-1 ring-[rgb(var(--dvr-accent-rgb)/0.45)]" : "hover:bg-white/[0.04]",
            )}
          >
            <button
              type="button"
              role="radio"
              aria-checked={selected}
              onClick={() => onPick(i)}
              className="flex min-w-0 flex-1 cursor-pointer items-center gap-3 rounded-xl p-2 text-start outline-none focus-visible:shadow-[inset_0_0_0_2px_var(--color-focus)]"
            >
              <span className="relative h-11 w-[72px] shrink-0 overflow-hidden rounded-lg">
                <img src={`/gta6/art/thumbs/${ROW_ART[i % ROW_ART.length]}.webp`} alt="" draggable={false} className="size-full object-cover" />
                {tab === "favorites" && (
                  <span aria-hidden className="absolute end-1 top-1 grid size-4 place-items-center rounded-full bg-black/60">
                    <Star className="size-2.5 fill-[#f6cf7f] text-[#f6cf7f]" />
                  </span>
                )}
              </span>
              <span className="min-w-0 flex-1">
                <span className="block truncate text-[13.5px] font-semibold text-fg" dir="auto">{title}</span>
                <span className="block truncate text-[12px] text-fg-3" title={o.folder ?? undefined} dir={o.folder ? "ltr" : "auto"}>{where}</span>
              </span>
            </button>
            {selected && !screenshot && actions(o)}
          </div>
        )
      })}
    </div>
  )
}

function SavesDialog({ repo, onClose }: { repo: string; onClose(): void }) {
  const t = useT()
  const snap = useStore((s) => s.snap)!
  const screenshot = useStore((s) => s.screenshot)
  const alias = useAlias()
  const p = allProjects(snap).find((q) => q.repo === repo)
  const [list, setList] = useState<SavesList | null>(null)
  const [tab, setTab] = useState<SaveTab>("this_build")
  const [index, setIndex] = useState(0)
  const [naming, setNaming] = useState<string | null>(null)
  const [deleting, setDeleting] = useState(false)

  const [sub, setSub] = useState<{ folder: string } | "backups" | "transfer" | "slots" | null>(null)
  const load = async (keep?: { tab: SaveTab; title?: string }) => {
    const l = await run<SavesList>({ type: "saves_list", repo })
    if (!l) return
    setList(l)
    if (keep) {
      setTab(keep.tab)
      setIndex(Math.max(0, keep.title ? l[keep.tab].findIndex((o) => o.title === keep.title) : 0))
    } else {
      setIndex(l.has_current ? 0 : 1)
    }
  }
  useEffect(() => {
    void load()
  }, [repo])
  const options: SaveOption[] = list?.[tab] ?? []
  const option = options[index]
  const pickOption = (i: number) => {
    setIndex(i)
    setNaming(null)
    setDeleting(false)
  }
  const exportable = option?.path ?? option?.source ?? null
  const label = option?.kind === "continue" ? t("common.continue") : option?.kind === "fresh" ? t("dialogs.saves.fresh") : t("dialogs.saves.copy")
  const empty = tab === "other_builds" ? t("dialogs.saves.emptyOther") : t("dialogs.saves.emptyFavorites")
  const back = () => {
    setSub(null)
    void load({ tab: "this_build" })
  }
  if (sub === "backups") return <SaveBackupsDialog repo={repo} eyebrow={p ? alias(p).name : undefined} onBack={back} onClose={onClose} />
  if (sub === "transfer") return <SaveTransferDialog repo={repo} hasSave={list?.has_current ?? false} eyebrow={p ? alias(p).name : undefined} onBack={back} onClose={onClose} />
  if (sub === "slots") return <SaveSlotsDialog repo={repo} eyebrow={p ? alias(p).name : undefined} onBack={back} onClose={onClose} />
  if (sub) return <SaveImportDialog repo={repo} folder={sub.folder} hasSave={list?.has_current ?? false} eyebrow={p ? alias(p).name : undefined} onBack={back} onClose={onClose} />
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      eyebrow={p ? alias(p).name : undefined}
      title={t("dialogs.saves.title")}
      className="w-[min(680px,calc(100vw-48px))]"
      footer={
        deleting ? (
          <>
            <Button
              variant="danger-solid"
              onClick={async () => {
                if (exportable) await run({ type: "delete_save", path: exportable }, t("dialogs.saves.deleted"))
                setDeleting(false)
                void load({ tab })
              }}
            >
              <Trash2 /> {t("dialogs.saves.deleteSave")}
            </Button>
            <Button variant="ghost" onClick={() => setDeleting(false)}>{t("dialogs.saves.keep")}</Button>
          </>
        ) : naming != null ? (
          <>
            <Button
              variant="primary"
              disabled={!naming.trim() || !option?.source}
              onClick={async () => {
                const ok = await run({ type: "checkpoint", name: naming, source: option!.source! })
                if (ok !== undefined) {
                  toast.success(t("dialogs.saves.favorited"))
                  setNaming(null)
                  void load({ tab: "favorites", title: naming.trim() })
                }
              }}
            >
              <Star /> {t("dialogs.saves.saveCheckpoint")}
            </Button>
            <Button variant="ghost" onClick={() => setNaming(null)}>{t("common.back")}</Button>
          </>
        ) : (
          <>
            <Button
              variant="primary"
              disabled={!option || !snap.files.ok || snap.job.running}
              onClick={() => {
                if (!option) return
                const choice = option.kind === "copy" ? { kind: "copy" as const, path: option.path! } : { kind: option.kind }
                void run({ type: "start_with_save", repo, choice })
                onClose()
              }}
            >
              {label}
            </Button>
            <Button variant="ghost" onClick={onClose}>{t("common.cancel")}</Button>
            <div className="me-auto flex gap-1">
              {!screenshot && (
                <Menu>
                  <MenuTrigger asChild>
                    <Button size="sm" variant="ghost">
                      <Download /> {t("common.import")}
                    </Button>
                  </MenuTrigger>
                  <MenuContent side="top">
                    <MenuItem
                      onSelect={async () => {
                        const path = await pickFile(t("dialogs.saves.importZip"), [{ name: t("dialogs.saves.importType"), extensions: ["zip"] }])
                        if (path) {
                          const name = await run<string>({ type: "import_save_zip", path })
                          if (name) {
                            toast.success(t("dialogs.saves.imported", { name }))
                            void load({ tab: "favorites", title: name })
                          }
                        }
                      }}
                    >
                      {t("saveImport.menu.zip")}
                    </MenuItem>
                    <MenuItem
                      onSelect={async () => {
                        const folder = await chooseXboxFolder()
                        if (folder) setSub({ folder })
                      }}
                    >
                      {t("saveImport.menu.folder")}
                    </MenuItem>
                    <MenuItem onSelect={() => setSub("transfer")}>{t("saveImport.menu.transfer")}</MenuItem>
                    <MenuSeparator />
                    <MenuItem onSelect={() => setSub("backups")}>{t("saveImport.menu.backups")}</MenuItem>
                  </MenuContent>
                </Menu>
              )}
              <Button size="sm" variant="ghost" onClick={() => useStore.getState().open({ kind: "story", repo, coop: [] })}>
                <BookCopy /> {t("dvr.stories.title")}
              </Button>
            </div>
          </>
        )
      }
    >
      <Segmented
        label={t("dialogs.saves.tabs.label")}
        className="flex w-full"
        value={tab}
        options={[{ value: "this_build", label: t("dialogs.saves.tabs.thisBuild") }, { value: "other_builds", label: t("dialogs.saves.tabs.otherBuilds") }, { value: "favorites", label: t("dialogs.saves.tabs.favorites") }] as const}
        onChange={(next) => {
          setTab(next)
          setIndex(0)
          setNaming(null)
          setDeleting(false)
        }}
      />
      {!list && <p className="mt-4 flex items-center gap-2 px-1 py-3 text-secondary text-fg-3"><Spinner /> {t("dialogs.saves.looking")}</p>}
      {list && tab === "this_build" && (
        <>
          <div role="radiogroup" aria-label={t("dialogs.saves.title")} className="mt-4 grid grid-cols-2 gap-3">
            {options.slice(0, 2).map((o, i) => {
              const selected = i === index
              const missing = o.kind === "continue" && !list.has_current
              return (
                <button
                  key={o.kind}
                  type="button"
                  role="radio"
                  aria-checked={selected}
                  disabled={missing}
                  onClick={() => pickOption(i)}
                  className={cn(
                    "group relative h-[158px] overflow-hidden rounded-2xl text-start outline-none ring-2 transition-[box-shadow,opacity] duration-200 focus-visible:ring-[var(--color-focus)]",
                    selected ? "ring-[var(--dvr-accent)]" : "ring-white/[0.07] hover:ring-white/25",
                    missing && "cursor-not-allowed opacity-45",
                  )}
                >
                  <img src={SAVE_ART[o.kind === "continue" ? 0 : 1]} alt="" draggable={false} className="absolute inset-0 size-full object-cover transition-transform duration-700 ease-out group-hover:scale-[1.035]" />
                  <span aria-hidden className="absolute inset-0 bg-[linear-gradient(0deg,rgb(8_6_12/0.94)_0%,rgb(8_6_12/0.5)_52%,rgb(8_6_12/0.08)_100%)]" />
                  <span className="absolute inset-x-0 bottom-0 p-4">
                    <span className="block font-display text-[19px] leading-[24px] font-bold text-white">{o.kind === "continue" ? t("dialogs.saves.continueTitle") : t("dialogs.saves.freshTitle")}</span>
                    <span className="mt-1 block text-[12.5px] leading-[17px] text-white/75">{missing ? t("dialogs.saves.noCurrent") : o.kind === "continue" ? t("dialogs.saves.continueLine") : t("dialogs.saves.freshLine")}</span>
                  </span>
                  {selected && (
                    <span aria-hidden className="absolute end-3 top-3 grid size-6 place-items-center rounded-full bg-[var(--dvr-accent)] shadow-[0_2px_10px_rgb(0_0_0/0.45)]">
                      <Check className="size-3.5 text-white" strokeWidth={3} />
                    </span>
                  )}
                </button>
              )
            })}
          </div>
          {index < 2 && option && option.kind === "continue" && list.has_current && !screenshot && (
            <div className="mt-2 flex items-center justify-start gap-1">
              <SaveRowActions
                option={option}
                folder
                slots={!!option.source}
                onFolder={() => void run({ type: "open", what: "build_saves", repo })}
                onFavorite={() => setNaming("")}
                onSlots={() => setSub("slots")}
                onDelete={() => setDeleting(true)}
              />
            </div>
          )}
          {options.length > 2 && (
            <>
              <h3 className="mt-5 mb-2 px-1 text-[12px] font-semibold text-fg-3">{t("dialogs.saves.earlier")}</h3>
              <SaveRows options={options} from={2} index={index} tab={tab} screenshot={screenshot} onPick={pickOption} actions={(o) => (
                <SaveRowActions option={o} folder={false} slots={false} onFolder={() => undefined} onFavorite={() => setNaming("")} onSlots={() => undefined} onDelete={() => setDeleting(true)} />
              )} />
            </>
          )}
        </>
      )}
      {list && tab !== "this_build" && (
        options.length === 0 ? (
          <p className="mt-4 rounded-2xl bg-white/[0.03] px-4 py-8 text-center text-secondary text-fg-3">{empty}</p>
        ) : (
          <div className="mt-4">
            <SaveRows options={options} from={0} index={index} tab={tab} screenshot={screenshot} onPick={pickOption} actions={(o) => (
              <SaveRowActions option={o} folder={false} slots={false} onFolder={() => undefined} onFavorite={() => setNaming("")} onSlots={() => undefined} onDelete={() => setDeleting(true)} />
            )} />
          </div>
        )
      )}
      {naming != null && (
        <div className="mt-4 space-y-1.5">
          <Input autoFocus value={naming} onChange={(e) => setNaming(e.target.value)} placeholder={t("dialogs.saves.checkpointExample")} aria-label={t("dialogs.saves.checkpointName")} />
          <p className="text-caption text-fg-3">{t("dialogs.saves.checkpointRule")}</p>
        </div>
      )}
      {deleting && <p className="mt-4 text-secondary text-fg-2">{t("dialogs.saves.confirmDelete", { name: option?.title ?? "" })}</p>}
      {!snap.files.ok && (
        <p className="mt-3 flex items-center gap-2 text-secondary text-warn"><CheckCircle2 className="size-3.5" /> {t("dialogs.saves.needFiles")}</p>
      )}
    </Dialog>
  )
}
