import NeonLogo, { type NeonLogoIdle } from "./neon-logo"
import { useStore } from "@/lib/store"
import { cn } from "@/lib/utils"

const useGameOn = () => useStore((s) => !!s.snap?.job?.running && s.snap.job.stage_kind === "playing")

let webgl2: boolean | null = null

function hasWebgl2() {
  if (webgl2 === null) {
    try {
      webgl2 = !!document.createElement("canvas").getContext("webgl2")
    } catch {
      webgl2 = false
    }
  }
  return webgl2
}

export function DvrNeon({ size, idle = "lit", className }: { size: number; idle?: NeonLogoIdle; className?: string }) {
  const gameOn = useGameOn()
  if (gameOn || !hasWebgl2()) {
    return <img src="/logo.png" alt="" width={size} height={size} draggable={false} className={cn("rounded-[22%]", className)} />
  }
  return (
    <div style={{ width: size, height: size }} className={cn("shrink-0", className)} aria-hidden>
      <NeonLogo src="/logo-mark.png" scale={0.82} baseColor="#b77dff" idle={idle} heat={0.55} radius={1.4} softness={0.25} swell={0.12} speed={1.6} />
    </div>
  )
}

export function ViceCityNeon({ width, idle = "lit", className }: { width: number; idle?: NeonLogoIdle; className?: string }) {
  const gameOn = useGameOn()
  if (gameOn || !hasWebgl2()) {
    return <img src="/vice-city-mark.webp" alt="" width={width} height={Math.round(width * 0.52)} draggable={false} aria-hidden className={cn("shrink-0 object-contain", className)} />
  }
  return (
    <div style={{ width, height: Math.round(width * 0.52) }} className={cn("shrink-0", className)} aria-hidden>
      <NeonLogo src="/vice-city-mark.webp" scale={0.86} idle={idle} heat={0.85} radius={1.5} softness={0.2} swell={0.1} speed={2} />
    </div>
  )
}
