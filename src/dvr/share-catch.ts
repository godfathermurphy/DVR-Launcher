import { useEffect, useRef } from "react"
import { act, inTauri } from "@/lib/api"
import type { ShareRefused } from "@/lib/types"
import { codeInFile, codeInTransfer, holdsCode, pictureFrom, PICTURE_TYPES, FILE_TYPES, type Found } from "./share-picture"

const typing = (el: EventTarget | null) => el instanceof HTMLElement && (el.isContentEditable || (el instanceof HTMLTextAreaElement && !el.readOnly) || (el instanceof HTMLInputElement && !el.readOnly))
const typeOf = (path: string) => path.split(".").pop()?.toLowerCase() ?? ""

async function codeAt(path: string): Promise<Found> {
  const answer = await act<{ code?: string; picture?: string; refused?: ShareRefused } | null>({ type: "share_read", path })
  if (answer?.picture) return codeInFile(pictureFrom(answer.picture))
  if (answer?.code && holdsCode(answer.code)) return { code: answer.code }
  return { refused: answer?.refused ?? "not_code" }
}

export function useShareCatch(where: "home" | "dialog" | null, found: (found: Found) => void) {
  const told = useRef(found)
  told.current = found
  useEffect(() => {
    if (!where) return
    const open = where === "dialog"
    let live = true
    const busy = () => !open && !!document.querySelector("[role=dialog]")
    const tell = (got: Found | null) => {
      if (live && got && (open || "code" in got || got.refused === "no_qr")) told.current(got)
    }
    const paste = (e: ClipboardEvent) => {
      if (busy() || e.defaultPrevented) return
      const files = e.clipboardData?.files.length ?? 0
      const text = e.clipboardData?.getData("text/plain") ?? ""
      if (text.trim() ? typing(e.target) || !holdsCode(text) : files === 0) return
      e.preventDefault()
      void codeInTransfer(e.clipboardData).then((got) => tell(open || (got && "code" in got) ? got : null))
    }
    const carries = (e: DragEvent) => {
      const types = e.dataTransfer?.types ?? []
      return types.includes("Files") || (types.includes("text/plain") && !typing(e.target))
    }
    const drag = (e: DragEvent) => {
      if (busy() || !carries(e)) return
      e.preventDefault()
    }
    const drop = (e: DragEvent) => {
      if (busy() || !carries(e)) return
      e.preventDefault()
      void codeInTransfer(e.dataTransfer).then(tell)
    }
    window.addEventListener("paste", paste)
    window.addEventListener("dragover", drag)
    window.addEventListener("drop", drop)
    let stop: (() => void) | undefined
    if (inTauri) {
      void import("@tauri-apps/api/webview")
        .then(({ getCurrentWebview }) =>
          getCurrentWebview().onDragDropEvent(({ payload }) => {
            if (payload.type !== "drop" || busy()) return
            const path = payload.paths.find((p) => [...PICTURE_TYPES, ...FILE_TYPES].includes(typeOf(p)))
            if (path) void codeAt(path).then(tell).catch(() => {})
          }),
        )
        .then((unlisten) => {
          if (live) stop = unlisten
          else unlisten()
        })
        .catch(() => {})
    }
    return () => {
      live = false
      stop?.()
      window.removeEventListener("paste", paste)
      window.removeEventListener("dragover", drag)
      window.removeEventListener("drop", drop)
    }
  }, [where])
}
