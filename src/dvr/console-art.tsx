import { useId } from "react"

function useSafeId() {
  return "c" + useId().replace(/[^a-zA-Z0-9]/g, "")
}

export function SeriesXArt({ className }: { className?: string }) {
  const id = useSafeId()
  return (
    <svg viewBox="0 0 40 72" className={className} aria-hidden>
      <defs>
        <linearGradient id={`${id}b`} x1="0" x2="1" y1="0" y2="0">
          <stop offset="0" stopColor="#303036" />
          <stop offset="0.38" stopColor="#17171a" />
          <stop offset="1" stopColor="#0b0b0d" />
        </linearGradient>
        <linearGradient id={`${id}s`} x1="0" x2="1" y1="0" y2="1">
          <stop offset="0" stopColor="#ffffff" stopOpacity="0.09" />
          <stop offset="0.45" stopColor="#ffffff" stopOpacity="0" />
        </linearGradient>
        <pattern id={`${id}d`} width="2.2" height="2.2" patternUnits="userSpaceOnUse">
          <circle cx="1.1" cy="1.1" r="0.7" fill="#0a0a0b" />
        </pattern>
      </defs>
      <ellipse cx="20" cy="69.2" rx="17" ry="2.4" fill="#000" opacity="0.5" />
      <rect x="5" y="6" width="30" height="62" rx="2.6" fill={`url(#${id}b)`} />
      <rect x="5" y="6" width="30" height="62" rx="2.6" fill={`url(#${id}s)`} />
      <ellipse cx="20" cy="7.2" rx="15" ry="3.1" fill="#0a0a0b" />
      <ellipse cx="20" cy="7.2" rx="12.6" ry="2.3" fill="#2f8f43" />
      <ellipse cx="20" cy="7.2" rx="12.6" ry="2.3" fill={`url(#${id}d)`} />
      <rect x="5.4" y="10" width="0.9" height="56" rx="0.45" fill="#ffffff" opacity="0.08" />
      <circle cx="10.6" cy="15" r="1.6" fill="none" stroke="#ececef" strokeWidth="0.6" opacity="0.85" />
      <rect x="9.4" y="62.2" width="4.2" height="1" rx="0.5" fill="#3a3a40" />
    </svg>
  )
}

export function SeriesSArt({ className }: { className?: string }) {
  const id = useSafeId()
  return (
    <svg viewBox="0 0 40 72" className={className} aria-hidden>
      <defs>
        <linearGradient id={`${id}b`} x1="0" x2="1" y1="0" y2="0">
          <stop offset="0" stopColor="#fbfbf9" />
          <stop offset="0.55" stopColor="#e7e7e3" />
          <stop offset="1" stopColor="#cdcdc8" />
        </linearGradient>
        <radialGradient id={`${id}v`} cx="0.42" cy="0.38" r="0.7">
          <stop offset="0" stopColor="#202024" />
          <stop offset="1" stopColor="#0c0c0e" />
        </radialGradient>
        <pattern id={`${id}d`} width="1.9" height="1.9" patternUnits="userSpaceOnUse">
          <circle cx="0.95" cy="0.95" r="0.55" fill="#34343a" />
        </pattern>
      </defs>
      <ellipse cx="20" cy="69.2" rx="13" ry="2.1" fill="#000" opacity="0.5" />
      <rect x="9" y="18" width="22" height="50" rx="2.4" fill={`url(#${id}b)`} />
      <rect x="29.2" y="18.6" width="1.4" height="48.8" rx="0.7" fill="#000" opacity="0.07" />
      <circle cx="20" cy="31" r="8.2" fill={`url(#${id}v)`} />
      <circle cx="20" cy="31" r="7" fill={`url(#${id}d)`} />
      <circle cx="20" cy="31" r="8.2" fill="none" stroke="#000" strokeOpacity="0.25" strokeWidth="0.4" />
      <rect x="12" y="62.4" width="4" height="0.9" rx="0.45" fill="#a2a29d" />
    </svg>
  )
}
