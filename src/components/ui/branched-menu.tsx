import { type CSSProperties, type ReactNode, useLayoutEffect, useRef, useState } from "react"
import { cn } from "@/lib/utils"
import "./branched-menu.css"

export interface BranchedItem<V extends string> {
  value: V
  label: ReactNode
  icon?: ReactNode
}

export interface BranchedSection<V extends string> {
  id: string
  label: ReactNode
  items: BranchedItem<V>[]
}

const PAD = 6
const MARK = 16

export function BranchedMenu<V extends string>({
  sections,
  value,
  onSelect,
  label,
  rowHeight = 38,
  indent = 40,
  trunk = 14,
  radius = 10,
  className,
}: {
  sections: BranchedSection<V>[]
  value: V
  onSelect(value: V): void
  label: string
  rowHeight?: number
  indent?: number
  trunk?: number
  radius?: number
  className?: string
}) {
  const [closed, setClosed] = useState<ReadonlySet<string>>(() => new Set())
  const nav = useRef<HTMLElement>(null)
  const heads = useRef<Record<string, HTMLButtonElement | null>>({})
  const marker = useRef<HTMLSpanElement>(null)
  const active = sections.find((section) => section.items.some((item) => item.value === value))?.id ?? null
  const isOpen = (id: string) => !closed.has(id)
  const shown = active != null && isOpen(active)

  useLayoutEffect(() => {
    const m = marker.current
    if (!m) return
    const place = (glide: boolean) => {
      const head = active ? heads.current[active] : null
      const on = shown && !!head
      if (!glide) m.style.transition = "none"
      if (head) m.style.top = `${head.offsetTop + (head.offsetHeight - MARK) / 2}px`
      m.toggleAttribute("data-on", on)
      if (!glide) {
        void m.offsetHeight
        m.style.transition = ""
      }
    }
    place(true)
    let first = true
    const watch = new ResizeObserver(() => {
      if (first) {
        first = false
        return
      }
      place(false)
    })
    if (nav.current) watch.observe(nav.current)
    return () => watch.disconnect()
  }, [active, shown, rowHeight])

  const r = Math.min(radius, rowHeight / 2 - 2)
  const end = indent - 8
  const rowY = (k: number) => PAD + k * rowHeight + rowHeight / 2
  const branch = (k: number) => `M ${trunk} ${rowY(k) - r} A ${r} ${r} 0 0 0 ${trunk + r} ${rowY(k)} H ${end}`
  const reach = (k: number) => `M ${trunk} 0 V ${rowY(k) - r} A ${r} ${r} 0 0 0 ${trunk + r} ${rowY(k)} H ${end}`
  const length = (k: number) => rowY(k) - r + (Math.PI * r) / 2 + (end - trunk - r)
  const toggle = (id: string) =>
    setClosed((prev) => {
      const next = new Set(prev)
      if (isOpen(id)) next.add(id)
      else next.delete(id)
      return next
    })

  return (
    <nav
      ref={nav}
      aria-label={label}
      className={cn("branched-menu", className)}
      style={{ "--bm-row": `${rowHeight}px`, "--bm-indent": `${indent}px` } as CSSProperties}
    >
      <span ref={marker} className="branched-menu__marker" aria-hidden />
      {sections.map((section) => {
        const open = isOpen(section.id)
        const height = PAD * 2 + section.items.length * rowHeight
        return (
          <div key={section.id} className="branched-menu__section" data-open={open ? "" : undefined}>
            <button
              ref={(el) => {
                heads.current[section.id] = el
              }}
              type="button"
              className="branched-menu__head"
              aria-expanded={open}
              onClick={() => toggle(section.id)}
            >
              {section.label}
            </button>
            <div className="branched-menu__body">
              <div className="branched-menu__fold">
                <div className="branched-menu__tree" style={{ height }}>
                  <svg className="branched-menu__lines" width={indent} height={height} aria-hidden>
                    <path className="branched-menu__base" d={`M ${trunk} 0 V ${rowY(section.items.length - 1) - r}`} />
                    {section.items.map((item, k) => (
                      <path key={item.value} className="branched-menu__base" d={branch(k)} />
                    ))}
                    {section.items.map((item, k) => (
                      <path
                        key={item.value}
                        className="branched-menu__reach"
                        d={reach(k)}
                        style={{ strokeDasharray: length(k), strokeDashoffset: item.value === value ? 0 : length(k) }}
                      />
                    ))}
                  </svg>
                  {section.items.map((item) => {
                    const on = item.value === value
                    return (
                      <button
                        key={item.value}
                        type="button"
                        className="branched-menu__item"
                        aria-current={on ? "page" : undefined}
                        data-active={on ? "" : undefined}
                        tabIndex={open ? 0 : -1}
                        onClick={() => onSelect(item.value)}
                      >
                        {item.icon && (
                          <span className="branched-menu__icon" aria-hidden>
                            {item.icon}
                          </span>
                        )}
                        <span className="branched-menu__label">{item.label}</span>
                      </button>
                    )
                  })}
                </div>
              </div>
            </div>
          </div>
        )
      })}
    </nav>
  )
}
