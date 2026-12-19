import { t } from "@/i18n"
import type { Action, AgentEventsView, LinkProbe, LogView, Snapshot } from "./types"

export function platformName(): "windows" | "macos" | "other" {
  const ua = typeof navigator === "undefined" ? "" : navigator.userAgent
  if (/Macintosh|Mac OS X/i.test(ua)) return "macos"
  if (/Windows/i.test(ua)) return "windows"
  return "other"
}

export const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window

export async function setWindowLook(dark: boolean, glass: boolean, tint: [number, number, number]) {
  if (!inTauri) return
  const { invoke } = await import("@tauri-apps/api/core")
  await invoke("window_look", { dark, glass, tint }).catch(() => undefined)
}

interface Backend {
  snapshot(): Promise<Snapshot>
  act(action: Action): Promise<unknown>
  log(from: number, repo?: string): Promise<LogView>
  onChange(listener: () => void): Promise<() => void>
}

const tauriBackend: Backend = {
  async snapshot() {
    const { invoke } = await import("@tauri-apps/api/core")
    return invoke<Snapshot>("snapshot")
  },
  async act(action) {
    const { invoke } = await import("@tauri-apps/api/core")
    return invoke("act", { action })
  },
  async log(from, repo) {
    const { invoke } = await import("@tauri-apps/api/core")
    return invoke<LogView>("log", { from, repo })
  },
  async onChange(listener) {
    const { listen } = await import("@tauri-apps/api/event")
    return listen("launcher://changed", () => listener())
  },
}

let backend: Promise<Backend> | null = null

export function getBackend(): Promise<Backend> {
  if (!backend) {
    backend = inTauri ? Promise.resolve(tauriBackend) : import("@/dev/mock").then((m) => m.mockBackend)
  }
  return backend
}

export async function probeLink(link: string): Promise<LinkProbe> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.probeLink(link)
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<LinkProbe>("probe_link", { link })
}

export async function agentEvents(from: number): Promise<AgentEventsView> {
  if (!inTauri) return (await import("@/dev/mock")).mockBackend.agentEvents(from)
  const { invoke } = await import("@tauri-apps/api/core")
  return invoke<AgentEventsView>("agent_events", { from })
}

export async function act<T = unknown>(action: Action): Promise<T> {
  return (await getBackend()).act(action) as Promise<T>
}

export async function askOrTell<T>(ask: () => Promise<T>): Promise<T | null> {
  try {
    return await ask()
  } catch (error) {
    void import("sonner").then(({ toast }) => toast.error(String(error)))
    return null
  }
}

export async function pickFolder(title: string): Promise<string | null> {
  if (!inTauri) return null
  const picked = await askOrTell(async () => {
    const { open } = await import("@tauri-apps/plugin-dialog")
    return open({ directory: true, title })
  })
  return typeof picked === "string" ? picked : null
}

export async function pickFile(title: string, filters: { name: string; extensions: string[] }[]): Promise<string | null> {
  if (!inTauri) return null
  const picked = await askOrTell(async () => {
    const { open } = await import("@tauri-apps/plugin-dialog")
    return open({ title, filters, multiple: false })
  })
  return typeof picked === "string" ? picked : null
}

export async function pickFiles(title: string): Promise<string[]> {
  if (!inTauri) return []
  const picked = await askOrTell(async () => {
    const { open } = await import("@tauri-apps/plugin-dialog")
    return open({ title, multiple: true })
  })
  return Array.isArray(picked) ? picked : typeof picked === "string" ? [picked] : []
}

export async function saveFile(title: string, defaultPath: string, filters: { name: string; extensions: string[] }[]) {
  if (!inTauri) return null
  return askOrTell(async () => {
    const { save } = await import("@tauri-apps/plugin-dialog")
    return save({ title, defaultPath, filters })
  })
}

export async function copyText(text: string) {
  if (inTauri) {
    try {
      const { writeText } = await import("@tauri-apps/plugin-clipboard-manager")
      await writeText(text)
      return
    } catch {
    }
  }
  try {
    await navigator.clipboard.writeText(text)
    return
  } catch {
  }
  const field = document.createElement("textarea")
  field.value = text
  field.setAttribute("readonly", "")
  field.style.position = "fixed"
  field.style.opacity = "0"
  document.body.appendChild(field)
  field.select()
  const copied = document.execCommand("copy")
  field.remove()
  if (!copied) throw new Error(t("common.errors.copyFailed"))
}

export async function openUrl(url: string) {
  if (inTauri) {
    const { invoke } = await import("@tauri-apps/api/core")
    await invoke("act", { action: { type: "open_link", url } })
    return
  }
  window.open(url, "_blank", "noopener")
}

export function openLink(url: string) {
  openUrl(url).catch((error) => {
    void import("sonner").then(({ toast }) => toast.error(String(error)))
  })
}

export async function fileSrc(path: string) {
  if (!inTauri) return path
  const { convertFileSrc } = await import("@tauri-apps/api/core")
  return convertFileSrc(path)
}
