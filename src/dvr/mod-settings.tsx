import { useEffect, useMemo, useState } from "react"
import { create } from "zustand"
import { ChevronDown, Loader2, RotateCcw, Save, SlidersHorizontal } from "lucide-react"
import { Input } from "@/components/ui/input"
import { useT } from "@/i18n"
import { act } from "@/lib/api"
import { run, useStore } from "@/lib/store"
import type { ModConfigEntry, ModConfigFile } from "@/lib/types"
import { cn } from "@/lib/utils"
import { flipped, isOn, words } from "./mod-settings-text"

const NONE: ModConfigFile[] = []
const SECRET = /pass|token|secret/i

const useConfigs = create<{ repo: string | null; files: ModConfigFile[] }>(() => ({ repo: null, files: [] }))

export const refreshModConfigs = async (repo: string) => {
  try {
    const files = await act<ModConfigFile[]>({ type: "dvr_mod_configs", repo })
    if (Array.isArray(files)) useConfigs.setState({ repo, files })
  } catch {
    useConfigs.setState({ repo, files: [] })
  }
}

function Field({ entry, value, onChange }: { entry: ModConfigEntry; value: string; onChange(value: string): void }) {
  const t = useT()
  if (entry.kind === "flag") {
    const on = isOn(value)
    return (
      <button type="button" role="switch" aria-checked={on} aria-label={entry.key} onClick={() => onChange(flipped(value))} className={cn("relative h-6 w-11 shrink-0 rounded-full transition", on ? "bg-[var(--dvr-accent)]" : "bg-white/15")}>
        <span className={cn("absolute top-1 size-4 rounded-full bg-white transition-all", on ? "start-6" : "start-1")} />
      </button>
    )
  }
  return (
    <Input
      dir="ltr"
      type={SECRET.test(entry.key) ? "password" : "text"}
      inputMode={entry.kind === "number" ? "decimal" : undefined}
      aria-label={entry.key}
      placeholder={t("dvr.modSettings.empty")}
      value={value}
      onChange={(e) => onChange(e.target.value)}
      className={cn("h-9 shrink-0 rounded-lg", entry.kind === "number" ? "w-28" : "w-52")}
    />
  )
}

function FileEditor({ file, repo }: { file: ModConfigFile; repo: string }) {
  const t = useT()
  const [draft, setDraft] = useState<Record<string, string>>({})
  const [busy, setBusy] = useState(false)
  useEffect(() => setDraft({}), [file])
  const sections = useMemo(() => {
    const out = new Map<string, ModConfigEntry[]>()
    for (const e of file.entries) out.set(e.section, [...(out.get(e.section) ?? []), e])
    return [...out]
  }, [file])
  const changes = file.entries.flatMap((e) => (draft[e.id] !== undefined && draft[e.id] !== e.value ? [{ id: e.id, from: e.value, to: draft[e.id] }] : []))
  const wrong = file.entries.some((e) => e.kind === "number" && draft[e.id] !== undefined && (draft[e.id].trim() === "" || !Number.isFinite(Number(draft[e.id]))))
  const send = async (action: Parameters<typeof run>[0], said: string) => {
    setBusy(true)
    const files = await run<ModConfigFile[]>(action, said)
    if (Array.isArray(files)) useConfigs.setState({ repo, files })
    else void refreshModConfigs(repo)
    setBusy(false)
  }
  return (
    <div className="border-t border-white/[0.07] px-4 pb-4 pt-3">
      <div className="max-h-[420px] space-y-4 overflow-y-auto pe-2">
        {sections.map(([section, entries]) => (
          <div key={section}>
            {section && <h4 className="mb-1 text-[12px] font-semibold text-fg-3 rtl:text-right" dir="auto">{section}</h4>}
            <ul className="divide-y divide-white/[0.05]">
              {entries.map((e) => (
                <li key={e.id} className="flex min-h-[48px] items-center justify-between gap-4 py-2">
                  <div className="min-w-0">
                    <p className="text-[13.5px] text-fg first-letter:uppercase rtl:text-right" dir="ltr">{words(e.key)}</p>
                    {e.about && <p className="mt-0.5 whitespace-pre-line text-[12px] leading-relaxed text-fg-3 rtl:text-right" dir="auto">{e.about}</p>}
                  </div>
                  <Field entry={e} value={draft[e.id] ?? e.value} onChange={(value) => setDraft((d) => ({ ...d, [e.id]: value }))} />
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>
      <div className="mt-3 flex flex-wrap items-center gap-2">
        <button type="button" disabled={busy || wrong || changes.length === 0} onClick={() => void send({ type: "dvr_mod_config_save", repo, path: file.path, changes }, t("dvr.modSettings.saved"))} className="dvr-primary flex h-9 items-center gap-2 rounded-lg px-4 text-[13px] font-semibold disabled:opacity-50">
          {busy ? <Loader2 className="size-4 animate-spin" /> : <Save className="size-4" />}
          {t("dvr.modSettings.save")}
        </button>
        {file.changed && (
          <button type="button" disabled={busy} onClick={() => void send({ type: "dvr_mod_config_restore", repo, path: file.path }, t("dvr.modSettings.restored"))} className="flex h-9 items-center gap-2 rounded-lg border border-white/10 px-3 text-[13px] text-fg-2 hover:bg-white/[0.06] disabled:opacity-50">
            <RotateCcw className="size-4" />
            {t("dvr.modSettings.restore")}
          </button>
        )}
        <span className="text-[12px] text-fg-3" dir="ltr">{file.file}</span>
      </div>
    </div>
  )
}

export function ModSettings({ repo, nameOf }: { repo: string | null; nameOf(id: string): string }) {
  const t = useT()
  const files = useConfigs((s) => (s.repo === repo ? s.files : NONE))
  const running = useStore((s) => !!s.snap?.job.running)
  const [open, setOpen] = useState<string | null>(null)
  useEffect(() => {
    if (repo) void refreshModConfigs(repo)
  }, [repo, running])
  if (!repo || files.length === 0) return null
  return (
    <section className="mb-5 rounded-2xl border border-white/10 bg-white/[0.03]">
      <div className="px-4 py-3.5">
        <h3 className="flex items-center gap-2 text-[15px] font-semibold"><SlidersHorizontal className="size-4 text-fg-3" />{t("dvr.modSettings.title")}</h3>
        <p className="mt-1 text-[12.5px] leading-relaxed text-fg-3">{t(running ? "dvr.modSettings.running" : "dvr.modSettings.hint")}</p>
      </div>
      {files.map((file) => {
        const shown = open === file.path
        const owner = file.mod ? nameOf(file.mod) : null
        const name = owner && owner !== file.mod ? owner : words(file.name)
        return (
          <div key={file.path} className="border-t border-white/[0.07]">
            <button type="button" aria-expanded={shown} onClick={() => setOpen(shown ? null : file.path)} className="flex w-full items-center justify-between gap-3 px-4 py-3 text-start transition hover:bg-white/[0.04]">
              <span className="min-w-0 truncate text-[13.5px] font-semibold"><bdi>{name}</bdi></span>
              <span className="flex shrink-0 items-center gap-3 text-[12px] text-fg-3">
                {file.changed && <span>{t("dvr.modSettings.edited")}</span>}
                <span>{t("dvr.modSettings.count", { count: file.entries.length })}</span>
                <ChevronDown className={cn("size-4 transition", shown && "rotate-180")} />
              </span>
            </button>
            {shown && <FileEditor file={file} repo={repo} />}
          </div>
        )
      })}
    </section>
  )
}
