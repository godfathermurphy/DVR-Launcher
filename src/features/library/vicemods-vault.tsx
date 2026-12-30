import { useRef, useState } from "react"
import { Button } from "@/components/ui/button"
import { Dialog } from "@/components/ui/dialog"
import { Spinner } from "@/components/ui/spinner"
import { formatBytes, useT } from "@/i18n"
import { run } from "@/lib/store"
import type { ViceModsVault, ViceModsVaultFreed, ViceModsView } from "@/lib/types"
import { cn } from "@/lib/utils"
import type { ViceMods } from "./vicemods"

export type VaultState =
  | { kind: "refused"; code: number }
  | { kind: "old"; code: number; count: number; bytes: number }
  | { kind: "still"; code: number; removed: number; kept: number }
  | { kind: "freed"; removed: number }
  | { kind: "saves" }

export function vaultState(logged: number, vault: ViceModsVault | null, freed: ViceModsVaultFreed | null): VaultState {
  if (!vault) return { kind: "refused", code: logged }
  if (vault.refused === null) return freed?.removed ? { kind: "freed", removed: freed.removed } : { kind: "saves" }
  if (freed && freed.removed + freed.kept > 0) return { kind: "still", code: vault.refused, removed: freed.removed, kept: freed.kept }
  if (vault.old > 0) return { kind: "old", code: vault.refused, count: vault.old, bytes: vault.bytes }
  return { kind: "refused", code: vault.refused }
}

export function SignInStore({ view, vice }: { view: ViceModsView; vice: ViceMods }) {
  const t = useT()
  const [asking, setAsking] = useState(false)
  const [busy, setBusy] = useState(false)
  const [freed, setFreed] = useState<{ result: ViceModsVaultFreed; before: ViceModsView } | null>(null)
  const latest = useRef(view)
  latest.current = view
  if (view.sign_in_store_error === null) return null
  const state = vaultState(view.sign_in_store_error, freed?.before === view ? freed.result.vault : view.vault, freed?.result ?? null)
  const good = state.kind === "saves" || state.kind === "freed"
  const free = async () => {
    setAsking(false)
    setBusy(true)
    const result = await run<ViceModsVaultFreed>({ type: "vice_mods_vault_free" })
    if (result) setFreed({ result, before: latest.current })
    setBusy(false)
    vice.ask(false)
  }
  return (
    <div className="mt-1 space-y-2">
      <p role={good ? "status" : "alert"} className={cn("text-secondary", good ? "text-fg-2" : "text-bad")}>
        <VaultLine state={state} />
      </p>
      {state.kind === "old" && (
        <Button size="sm" disabled={busy} onClick={() => setAsking(true)}>
          {busy && <Spinner className="size-3.5" />} {t("library.mods.vault.free")}
        </Button>
      )}
      {(state.kind === "refused" || state.kind === "still") && (
        <Button size="sm" onClick={() => void run({ type: "vice_mods_vault_open" })}>
          {t("library.mods.vault.open")}
        </Button>
      )}
      {asking && state.kind === "old" && <FreeDialog count={state.count} bytes={state.bytes} onClose={() => setAsking(false)} onFree={() => void free()} />}
    </div>
  )
}

const sizeOf = (bytes: number) => formatBytes(bytes).replace(/ /g, "\u00a0")

export function VaultLine({ state }: { state: VaultState }) {
  const t = useT()
  switch (state.kind) {
    case "refused":
      return t("library.mods.signInStore", { code: String(state.code) })
    case "old":
      return t("library.mods.vault.old", { code: String(state.code), count: state.count, size: sizeOf(state.bytes) })
    case "still":
      return [t("library.mods.vault.still", { code: String(state.code), count: state.removed }), state.kept > 0 && t("library.mods.vault.kept", { count: state.kept })].filter(Boolean).join(" ")
    case "freed":
      return t("library.mods.vault.freed", { count: state.removed })
    case "saves":
      return t("library.mods.vault.saves")
  }
}

function FreeDialog({ count, bytes, onClose, onFree }: { count: number; bytes: number; onClose(): void; onFree(): void }) {
  const t = useT()
  return (
    <Dialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t("library.mods.vault.title", { count })}
      description={t("library.mods.vault.body", { size: sizeOf(bytes) })}
      footer={
        <>
          <Button variant="danger" onClick={onFree}>
            {t("library.mods.vault.confirm")}
          </Button>
          <Button variant="ghost" onClick={onClose}>
            {t("common.cancel")}
          </Button>
        </>
      }
    >
      <p className="text-secondary text-fg-2">{t("library.mods.vault.note")}</p>
    </Dialog>
  )
}
