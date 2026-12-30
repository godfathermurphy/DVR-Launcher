import { useState } from "react"
import { create } from "zustand"
import { isRtl, useLocale, useT } from "@/i18n"
import { inTauri } from "@/lib/api"
import { repoOwner } from "./port-job"
import type { Project } from "@/lib/types"
import { cn } from "@/lib/utils"

const ART = [
  "cover-art", "jason-lucia-01-logos", "jason-lucia-02-logos", "beach-logos", "rooftop-logos", "lock-and-load-logos", "robbery-logos",
] as const

function hash(text: string) {
  let h = 0x811c9dc5
  for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193)
  return h >>> 0
}

const MIRRORED = ["beach", "lock-and-load"] as const
const SCENES = [...MIRRORED, "jason-lucia-01", "jason-lucia-02", "rooftop"] as const

export function artFor(repo: string, big = false, mirrored = false) {
  const scenes = mirrored ? MIRRORED : SCENES
  return big ? `/gta6/art/${scenes[hash(repo) % scenes.length]}.webp` : `/gta6/art/thumbs/${ART[hash(repo) % ART.length]}.webp`
}

function ownerOf(p: Project) {
  const owner = p.owner ?? repoOwner(p.repo)
  const onGithub = !p.custom && (!p.web_url || p.web_url.startsWith("https://github.com/")) && /^[\w.-]+\/[\w.-]+$/.test(p.repo)
  return onGithub && owner && /^[\w.-]+$/.test(owner) ? owner : null
}

export function avatarFor(p: Project, size = 96) {
  const owner = ownerOf(p)
  return owner ? `https://avatars.githubusercontent.com/${owner}?s=${size}` : null
}

interface PortImage { repo: string; banner: string | null; avatar: string | null }

const useImages = create<{ banners: Record<string, string>; faces: Record<string, string>; asked: boolean }>(() => ({ banners: {}, faces: {}, asked: false }))

export function imageKey(p: Project) {
  return p.web_url && !p.web_url.startsWith("https://github.com/") ? p.web_url : p.repo
}

export async function loadPortImages(repos: string[]) {
  if (useImages.getState().asked || repos.length === 0) return
  useImages.setState({ asked: true })
  if (!inTauri) return
  try {
    const { invoke } = await import("@tauri-apps/api/core")
    const list = await invoke<PortImage[]>("dvr_port_images", { repos })
    const banners: Record<string, string> = {}
    const faces: Record<string, string> = {}
    for (const i of list) {
      if (i.banner) banners[i.repo.toLowerCase()] = i.banner
      if (i.avatar?.startsWith("data:image/")) faces[i.repo.toLowerCase()] = i.avatar
    }
    useImages.setState({ banners, faces })
  } catch {
    useImages.setState({ banners: {}, faces: {} })
  }
}

export function isIdenticon(img: HTMLImageElement) {
  try {
    const c = document.createElement("canvas")
    c.width = 20
    c.height = 20
    const g = c.getContext("2d", { willReadFrequently: true })
    if (!g) return false
    g.imageSmoothingEnabled = false
    g.drawImage(img, 0, 0, 20, 20)
    const d = g.getImageData(0, 0, 20, 20).data
    const colors = new Set<string>()
    let light = 0
    let pale = 0
    for (let i = 0; i < d.length; i += 4) {
      const [r, gg, b] = [d[i] >> 4, d[i + 1] >> 4, d[i + 2] >> 4]
      colors.add(`${r}-${gg}-${b}`)
      if (d[i] > 232 && d[i + 1] > 232 && d[i + 2] > 232) light++
      if (Math.min(d[i], d[i + 1], d[i + 2]) > 150 && Math.max(d[i], d[i + 1], d[i + 2]) - Math.min(d[i], d[i + 1], d[i + 2]) < 14) pale++
    }
    return (colors.size <= 3 && light > 60) || (colors.size <= 8 && pale > 380)
  } catch {
    return false
  }
}

function Overlay() {
  return <div className="absolute inset-0 bg-[linear-gradient(180deg,transparent_30%,rgb(var(--dvr-ground-rgb)/0.6)_72%,rgb(var(--dvr-ground-rgb)/0.94)_100%)]" />
}

export function PortArt({ p, big = false, className, avatar = true, fill = false }: { p: Project; big?: boolean; className?: string; avatar?: boolean; fill?: boolean }) {
  const t = useT()
  const mirrored = isRtl(useLocale())
  const key = imageKey(p).toLowerCase()
  const banner = useImages((s) => s.banners[key] ?? null)
  const forgeFace = useImages((s) => s.faces[key] ?? null)
  const [bannerBroken, setBannerBroken] = useState(false)
  const [bannerIn, setBannerIn] = useState(false)
  const [faceBroken, setFaceBroken] = useState(false)
  const [faceIn, setFaceIn] = useState(false)
  const [artBroken, setArtBroken] = useState(false)
  const face = avatarFor(p, 400) ?? forgeFace
  const alt = t("dvr.art.alt", { name: p.name })
  const mode = banner && !bannerBroken ? "banner" : !big && face && !faceBroken ? "owner" : "game"
  return (
    <div className={cn("relative overflow-hidden", !big && "bg-[var(--dvr-card)]", className)}>
      {!artBroken && <img src={artFor(p.repo, big, mirrored)} alt={mode === "game" ? alt : ""} draggable={false} decoding="async" onError={() => setArtBroken(true)} className={cn("absolute inset-0 size-full object-cover transition-opacity duration-500", big && "object-right rtl:-scale-x-100", (mode === "owner" && faceIn) || (mode === "banner" && bannerIn) ? "opacity-0" : "opacity-100")} />}
      {mode === "banner" && <img src={banner!} alt={alt} draggable={false} decoding="async" onLoad={() => setBannerIn(true)} onError={() => setBannerBroken(true)} className={cn("absolute inset-0 size-full object-cover transition-opacity duration-500", bannerIn ? "opacity-100" : "opacity-0")} />}
      {mode === "owner" && fill && (
        <img src={face!} alt={alt} draggable={false} crossOrigin="anonymous" onError={() => setFaceBroken(true)} onLoad={(e) => (isIdenticon(e.currentTarget) ? setFaceBroken(true) : setFaceIn(true))} className={cn("absolute inset-0 size-full object-cover transition-opacity duration-500", faceIn ? "opacity-100" : "opacity-0")} />
      )}
      {mode === "owner" && !fill && (
        <>
          <img src={face!} alt="" aria-hidden draggable={false} crossOrigin="anonymous" onError={() => setFaceBroken(true)} onLoad={(e) => (isIdenticon(e.currentTarget) ? setFaceBroken(true) : setFaceIn(true))} className={cn("absolute inset-0 size-full scale-150 object-cover blur-2xl saturate-150 transition-opacity duration-500", faceIn ? "opacity-60" : "opacity-0")} />
          <img src={face!} alt={alt} draggable={false} crossOrigin="anonymous" className={cn("absolute start-1/2 top-[14%] h-[52%] -translate-x-1/2 rounded-2xl object-cover shadow-[0_18px_40px_-12px_rgb(0_0_0/0.8)] ring-1 ring-white/15 transition-opacity duration-500 rtl:translate-x-1/2", faceIn ? "opacity-100" : "opacity-0")} />
        </>
      )}
      {!fill && !big && <Overlay />}
      {avatar && big && face && !faceBroken && (
        <img src={avatarFor(p, 96) ?? face} alt="" draggable={false} loading="lazy" className="absolute end-4 top-14 size-12 rounded-full border-2 border-black/40 shadow-lg" />
      )}
    </div>
  )
}
