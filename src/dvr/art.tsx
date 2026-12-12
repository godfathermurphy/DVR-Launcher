import { useState } from "react"
import { useT } from "@/i18n"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"

const ART = [
  "vice-city", "jason-lucia-01", "jason-lucia-02", "beach", "rooftop", "lock-and-load", "robbery", "motel",
  "leonida-keys", "port-gellhorn", "mount-kalaga", "grassrivers", "ambrosia", "cover-art", "album-cover",
  "cal-hampton", "boobie-ike", "real-dimez", "raul-bautista", "drequan-priest", "brian-heder",
] as const

function hash(text: string) {
  let h = 0x811c9dc5
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193)
  return h >>> 0
}

export function artFor(repo: string, big = false) {
  const name = ART[hash(repo) % ART.length]
  return big ? `/gta6/art/${name}.webp` : `/gta6/art/thumbs/${name}.webp`
}

export function avatarFor(p: Project) {
  const owner = p.owner ?? p.repo.split("/")[0]
  const onGithub = !p.custom && (!p.web_url || p.web_url.startsWith("https://github.com/"))
  return onGithub && owner && /^[\w.-]+$/.test(owner) ? `https://github.com/${owner}.png?size=96` : null
}

export function PortArt({ p, big = false, className, avatar = true }: { p: Project; big?: boolean; className?: string; avatar?: boolean }) {
  const t = useT()
  const [broken, setBroken] = useState(false)
  const [noFace, setNoFace] = useState(false)
  const [faceIn, setFaceIn] = useState(false)
  const face = avatar ? avatarFor(p) : null
  return (
    <div className={cn("relative overflow-hidden bg-[linear-gradient(160deg,rgb(var(--dvr-accent-2-rgb)/0.35),#120a19)]", className)}>
      {!broken && (
        <img
          src={artFor(p.repo, big)}
          alt={t("dvr.art.alt", { name: p.name })}
          draggable={false}
          loading="lazy"
          onError={() => setBroken(true)}
          className="absolute inset-0 size-full object-cover"
        />
      )}
      <div className="absolute inset-0 bg-[linear-gradient(180deg,rgb(18_10_25/0.05)_0%,rgb(18_10_25/0.55)_60%,rgb(18_10_25/0.95)_100%)]" />
      <div className="absolute inset-0 bg-[radial-gradient(120%_80%_at_100%_0%,rgb(var(--dvr-accent-rgb)/0.28),transparent_60%)] mix-blend-screen" />
      {face && !noFace && (
        <img
          src={face}
          alt=""
          draggable={false}
          loading="lazy"
          onError={() => setNoFace(true)}
          onLoad={() => setFaceIn(true)}
          className={cn("absolute end-2.5 top-2.5 rounded-full transition-opacity duration-300", faceIn ? "opacity-100" : "opacity-0", "border-2 border-[#140d1c] shadow-[0_0_0_1px_rgb(var(--dvr-accent-rgb)/0.6)]", big ? "size-11" : "size-8")}
        />
      )}
    </div>
  )
}
