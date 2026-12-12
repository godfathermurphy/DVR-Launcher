import type { Snapshot } from "@/lib/types"

type Updater = Snapshot["updater"]

export type Trouble = { text: string } | { key: "unfinished" | "current" } | null

export function troubleOf(u: Updater | undefined, problem: string | null): Trouble {
  if (problem) return { text: problem }
  if (!u) return null
  if (u.state === "failed") return u.error ? { text: u.error } : { key: "unfinished" }
  
  if (u.state === "current" || u.state === "idle") return { key: "current" }
  return null
}

export type Phase = "error" | "preparing" | "downloading" | "installing" | "restarting"

export function phaseOf(u: Updater | undefined, restarting: boolean, trouble: Trouble): Phase {
  if (trouble) return "error"
  if (restarting) return "restarting"
  if (u?.state === "downloaded") return "installing"
  if (u?.state === "downloading" && u.total > 0) return "downloading"
  return "preparing"
}

export function shareOf(u: Updater | undefined): number | null {
  if (u?.state === "downloaded") return 1
  if (u?.state === "downloading" && u.total > 0) return Math.min(1, u.got / u.total)
  return null
}

export function shouldDownload(u: Updater | undefined, asked: boolean, trouble: Trouble): boolean {
  return u?.state === "available" && !asked && !trouble
}

export function shouldRestart(u: Updater | undefined, restarting: boolean, trouble: Trouble): boolean {
  return u?.state === "downloaded" && !restarting && !trouble
}
