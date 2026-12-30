import type * as React from "react"
import { cn } from "@/lib/utils"

interface Props extends Omit<React.ComponentProps<"input">, "type" | "value" | "min" | "max"> {
  value: number
  min: number
  max: number
  origin?: number
  mark?: number
}

export function shareOf(value: number, min: number, max: number): number {
  if (!(max > min)) return 0
  return Math.min(1, Math.max(0, (value - min) / (max - min)))
}

export function Slider({ className, value, min, max, origin = min, mark, disabled, ...props }: Props) {
  const at = shareOf(value, min, max)
  const from = shareOf(origin, min, max)
  const vars = { "--at": at, "--from": Math.min(at, from), "--long": Math.abs(at - from) } as React.CSSProperties
  return (
    <span className={cn("dvr-slider", className)} data-disabled={disabled || undefined} style={vars}>
      <span aria-hidden className="dvr-slider-rail" />
      <span aria-hidden className="dvr-slider-fill" />
      {mark !== undefined && <span aria-hidden className="dvr-slider-mark" style={{ "--mark": shareOf(mark, min, max) } as React.CSSProperties} />}
      <span aria-hidden className="dvr-slider-blade" />
      <input type="range" min={min} max={max} value={value} disabled={disabled} {...props} />
    </span>
  )
}
