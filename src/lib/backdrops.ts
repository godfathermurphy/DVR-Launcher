import { useSyncExternalStore } from "react"
import { SHOTS } from "./backdrop-shots"

export interface Backdrop {
  id: string
  name: string
  
  group?: string
  src: string
  thumb: string
  aspect: number
  anchor: number
  target: number
  ty: number
}

const art = (id: string, name: string, anchor: number, more: Partial<Backdrop> = {}): Backdrop => ({
  id,
  name,
  src: `/gta6/art/${id}.webp`,
  thumb: `/gta6/art/thumbs/${id}.webp`,
  aspect: 3200 / 1641,
  anchor,
  target: 0.72,
  ty: 0.2,
  ...more,
})

export const BACKDROPS: Backdrop[] = [
  
  { id: "robbery", name: "Jason and Lucia: Robbery", src: "/gta6/hero-bg.webp", thumb: "/gta6/art/thumbs/robbery.webp", aspect: 2707 / 2000, anchor: 0.7067, target: 0.816, ty: 1 }, // i18n-ignore
  art("beach", "Jason and Lucia: Beach", 0.696), // i18n-ignore
  art("rooftop", "Jason and Lucia: Rooftop", 0.744), // i18n-ignore
  art("jason-lucia-01", "Jason and Lucia", 0.656, { ty: 0.4 }), // i18n-ignore
  art("jason-lucia-02", "Jason and Lucia 02", 0.656, { ty: 0.3 }), // i18n-ignore
  art("lock-and-load", "Jason and Lucia: Lock and Load", 0.464, { ty: 0.3 }), // i18n-ignore
  art("motel", "Jason and Lucia: Motel", 0.56, { ty: 0.3 }), // i18n-ignore
  art("cover-art", "Official Cover Art", 0.576, { ty: 0.5 }), // i18n-ignore
  art("album-cover", "The Album Cover Art", 0.744, { ty: 0.5 }), // i18n-ignore
  art("boobie-ike", "Boobie Ike", 0.616, { ty: 0 }), // i18n-ignore
  art("brian-heder", "Brian Heder", 0.728, { ty: 0 }), // i18n-ignore
  art("cal-hampton", "Cal Hampton", 0.576, { target: 0.74, ty: 0.1 }), // i18n-ignore
  art("drequan-priest", "DreQuan Priest", 0.776, { ty: 0.1 }), // i18n-ignore
  art("raul-bautista", "Raul Bautista", 0.712, { ty: 0.1 }), // i18n-ignore
  art("real-dimez", "Real Dimez", 0.504, { ty: 0.1 }), // i18n-ignore
  
  art("vice-city", "Vice City", 0.6, { aspect: 2768 / 1641, ty: 0.5 }), // i18n-ignore
  art("leonida-keys", "Leonida Keys", 1, { aspect: 2768 / 1641, target: 1, ty: 0.5 }), // i18n-ignore
  
  art("port-gellhorn", "Port Gellhorn", 0.6, { aspect: 2768 / 1641, target: 0.5, ty: 0.5 }), // i18n-ignore
  art("ambrosia", "Ambrosia", 0.6, { aspect: 2768 / 1641, target: 0.5, ty: 0.5 }), // i18n-ignore
  art("grassrivers", "Grassrivers", 0.6, { aspect: 2768 / 1641, target: 0.5, ty: 0.5 }), // i18n-ignore
  
  art("mount-kalaga", "Mount Kalaga National Park", 1, { aspect: 2768 / 1641, target: 1, ty: 0.5 }), // i18n-ignore
  
  art("robbery-logos", "Jason and Lucia: Robbery (With Logo)", 0.64, { ty: 0.3 }), // i18n-ignore
  art("beach-logos", "Jason and Lucia: Beach (With Logos)", 0.696), // i18n-ignore
  art("rooftop-logos", "Jason and Lucia: Rooftop (With Logos)", 0.744), // i18n-ignore
  art("jason-lucia-01-logos", "Jason and Lucia (With Logos)", 0.656, { ty: 0.4 }), // i18n-ignore
  art("jason-lucia-02-logos", "Jason and Lucia 02 (With Logos)", 0.656, { ty: 0.3 }), // i18n-ignore
  art("lock-and-load-logos", "Jason and Lucia: Lock and Load (With Logos)", 0.464, { ty: 0.3 }), // i18n-ignore
]

export const ALL_BACKDROPS: Backdrop[] = [...BACKDROPS, ...SHOTS]

export type BackdropChoice = string | "shuffle"

const KEY = "vilauncher.backdrop"
const listeners = new Set<() => void>()
let choice: BackdropChoice = localStorage.getItem(KEY) ?? "robbery"
if (choice !== "shuffle" && !ALL_BACKDROPS.some((b) => b.id === choice)) choice = "robbery"

const shuffled = ALL_BACKDROPS[Math.floor(Math.random() * ALL_BACKDROPS.length)]

export function setBackdrop(next: BackdropChoice) {
  choice = next
  localStorage.setItem(KEY, next)
  listeners.forEach((l) => l())
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => listeners.delete(listener)
}

export function useBackdropChoice(): BackdropChoice {
  return useSyncExternalStore(subscribe, () => choice, () => "robbery")
}

export function useBackdrop(): Backdrop {
  const c = useBackdropChoice()
  return c === "shuffle" ? shuffled : (ALL_BACKDROPS.find((b) => b.id === c) ?? BACKDROPS[0])
}
