import type { GuideSwitch } from "@/lib/types"

export function switchNames(text: string): string[] {
  return text
    .split("\n")
    .map((line) => line.split("=")[0]?.trim() ?? "")
    .filter((name) => name.length > 0)
}

export function lineFor(s: Pick<GuideSwitch, "name" | "values" | "default">): string {
  if (s.values.trim() === "0|1") return `${s.name}=${s.default.trim() === "1" ? "0" : "1"}`
  const plain = /^[A-Za-z0-9._-]{1,20}$/.test(s.default.trim()) && s.default.trim() !== "unset"
  return `${s.name}=${plain ? s.default.trim() : ""}`
}

export function withLine(text: string, line: string): string {
  const trimmed = text.replace(/\s+$/, "")
  return trimmed ? `${trimmed}\n${line}` : line
}
