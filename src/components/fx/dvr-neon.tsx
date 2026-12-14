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

export function ViceCityNeon({ width, className }: { width: number; idle?: NeonLogoIdle; className?: string }) {
  const mask = "url(/vice-city-mark.webp) center / contain no-repeat"
  return (
    <div
      aria-hidden
      className={cn("shrink-0", className)}
      style={{ width, height: Math.round(width * 0.52), background: "linear-gradient(100deg, #ff4fb4 0%, #c86bff 45%, #4f9dff 100%)", WebkitMask: mask, mask }}
    />
  )
}
