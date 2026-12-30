import { Switch as SwitchPrimitive } from "radix-ui"
import { Check } from "lucide-react"
import type * as React from "react"
import { cn } from "@/lib/utils"

export function Switch({ className, ...props }: React.ComponentProps<typeof SwitchPrimitive.Root>) {
  return (
    <SwitchPrimitive.Root className={cn("dvr-switch peer", className)} {...props}>
      <span aria-hidden className="dvr-switch-edge" />
      <span aria-hidden className="dvr-switch-core"><span className="dvr-switch-fill" /></span>
      <SwitchPrimitive.Thumb className="dvr-switch-knob"><Check aria-hidden strokeWidth={3.6} className="dvr-switch-check" /></SwitchPrimitive.Thumb>
    </SwitchPrimitive.Root>
  )
}
