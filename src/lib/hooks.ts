import { useEffect, useRef, useState } from "react"

export function draftQueue(commit: () => (v: string) => void) {
  let timer: ReturnType<typeof setTimeout> | undefined
  let pending: { value: string } | null = null
  const flush = () => {
    clearTimeout(timer)
    if (!pending) return
    const { value } = pending
    pending = null
    commit()(value)
  }
  return {
    typing: () => pending !== null,
    change(value: string, delay: number) {
      pending = { value }
      clearTimeout(timer)
      timer = setTimeout(flush, delay)
    },
    flush,
  }
}

export function useDraft(value: string, commit: (v: string) => void, delay = 400) {
  const [draft, setDraft] = useState(value)
  const latest = useRef(commit)
  latest.current = commit
  const [queue] = useState(() => draftQueue(() => latest.current))
  useEffect(() => {
    if (!queue.typing()) setDraft(value)
  }, [value, queue])
  useEffect(() => () => queue.flush(), [queue])
  const change = (v: string) => {
    setDraft(v)
    queue.change(v, delay)
  }
  return [draft, change] as const
}
