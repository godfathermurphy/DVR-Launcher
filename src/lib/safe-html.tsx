import { createElement, type ReactNode } from "react"
import { marked } from "marked"

export interface SafeBase {
  raw: string
  page: string
}

interface Element {
  tag: string
  attrs: Record<string, string>
  children: SafeNode[]
}

export type SafeNode = string | Element

type Token = { kind: "open"; tag: string; attrs: Record<string, string>; closed: boolean } | { kind: "close"; tag: string } | { kind: "text"; text: string }

const MAX_HTML = 300_000
const MAX_DEPTH = 100

const ALLOWED = new Set(
  "p br hr h1 h2 h3 h4 h5 h6 strong b em i u s del ins code pre blockquote ul ol li a img table thead tbody tfoot tr th td details summary sup sub kbd span div figure figcaption dl dt dd mark small".split(" "),
)
const RENAMED: Record<string, string> = { center: "div", strike: "s", tt: "code" }
const DROPPED = new Set(
  "script style iframe object embed form input button textarea select option optgroup noscript template svg math video audio canvas frame frameset link meta base head title applet dialog portal xmp noembed noframes plaintext".split(" "),
)
const RAW_TEXT = new Set("script style textarea title xmp iframe noembed noframes noscript plaintext".split(" "))
const VOID = new Set("br hr img wbr input meta link source track area col base embed param keygen".split(" "))
const ATTRIBUTES: Record<string, string[]> = { a: ["href", "title"], img: ["src", "alt", "width", "height", "title"], ol: ["start"], td: ["colspan", "rowspan"], th: ["colspan", "rowspan"] }

export const IMAGE_HOSTS = new Set([
  "api.vicemods6.com",
  "raw.githubusercontent.com",
  "github.com",
  "user-images.githubusercontent.com",
  "private-user-images.githubusercontent.com",
  "avatars.githubusercontent.com",
  "repository-images.githubusercontent.com",
  "git.gtahub.st",
  "git.larpcity.xyz",
  "codeberg.org",
  "codefloe.com",
  "clearfieldswimming.com",
  "git.getmandy.ch",
])

const ENTITIES: Record<string, string> = {
  amp: "&",
  lt: "<",
  gt: ">",
  quot: '"',
  apos: "'",
  nbsp: " ",
  mdash: "—",
  ndash: "–",
  hellip: "…",
  rsquo: "’",
  lsquo: "‘",
  ldquo: "“",
  rdquo: "”",
  copy: "©",
  reg: "®",
  trade: "™",
  middot: "·",
  bull: "•",
  times: "×",
  rarr: "→",
  larr: "←",
}

export function decodeEntities(text: string): string {
  return text.replace(/&(#x[0-9a-f]{1,6}|#[0-9]{1,7}|[a-z][a-z0-9]{1,8});/gi, (whole, name: string) => {
    if (name[0] === "#") {
      const code = name[1] === "x" || name[1] === "X" ? parseInt(name.slice(2), 16) : parseInt(name.slice(1), 10)
      const valid = Number.isFinite(code) && code > 0 && code <= 0x10ffff && !(code >= 0xd800 && code <= 0xdfff)
      return valid ? String.fromCodePoint(code) : ""
    }
    return ENTITIES[name.toLowerCase()] ?? whole
  })
}

function readAttributes(html: string, from: number): { attrs: Record<string, string>; end: number; closed: boolean } {
  const attrs: Record<string, string> = {}
  let i = from
  while (i < html.length) {
    while (i < html.length && /\s/.test(html[i])) i++
    if (html[i] === ">") return { attrs, end: i + 1, closed: false }
    if (html.startsWith("/>", i)) return { attrs, end: i + 2, closed: true }
    if (html[i] === "/") {
      i++
      continue
    }
    const nameStart = i
    while (i < html.length && !/[\s/>=]/.test(html[i])) i++
    const name = html.slice(nameStart, i).toLowerCase()
    while (i < html.length && /\s/.test(html[i])) i++
    let value = ""
    if (html[i] === "=") {
      i++
      while (i < html.length && /\s/.test(html[i])) i++
      const quote = html[i]
      if (quote === '"' || quote === "'") {
        const close = html.indexOf(quote, i + 1)
        const stop = close === -1 ? html.length : close
        value = html.slice(i + 1, stop)
        i = stop + 1
      } else {
        const valueStart = i
        while (i < html.length && !/[\s>]/.test(html[i])) i++
        value = html.slice(valueStart, i)
      }
    }
    if (name && !(name in attrs)) attrs[name] = decodeEntities(value)
    if (i === nameStart) i++
  }
  return { attrs, end: html.length, closed: false }
}

export function tokenize(input: string): Token[] {
  const html = input.length > MAX_HTML ? input.slice(0, MAX_HTML) : input
  const out: Token[] = []
  let i = 0
  let text = ""
  const flush = () => {
    if (text) out.push({ kind: "text", text: decodeEntities(text) })
    text = ""
  }
  while (i < html.length) {
    const lt = html.indexOf("<", i)
    if (lt === -1) {
      text += html.slice(i)
      break
    }
    text += html.slice(i, lt)
    i = lt
    if (html.startsWith("<!--", i)) {
      const end = html.indexOf("-->", i + 4)
      i = end === -1 ? html.length : end + 3
      continue
    }
    if (html[i + 1] === "!" || html[i + 1] === "?") {
      const end = html.indexOf(">", i)
      i = end === -1 ? html.length : end + 1
      continue
    }
    const closing = html[i + 1] === "/"
    const nameAt = closing ? i + 2 : i + 1
    const match = /^[a-zA-Z][a-zA-Z0-9-]*/.exec(html.slice(nameAt, nameAt + 40))
    if (!match) {
      text += "<"
      i++
      continue
    }
    flush()
    const tag = match[0].toLowerCase()
    if (closing) {
      const end = html.indexOf(">", nameAt)
      i = end === -1 ? html.length : end + 1
      out.push({ kind: "close", tag })
      continue
    }
    const { attrs, end, closed } = readAttributes(html, nameAt + match[0].length)
    i = end
    out.push({ kind: "open", tag, attrs, closed })
    if (RAW_TEXT.has(tag) && !closed) {
      const stop = html.toLowerCase().indexOf(`</${tag}`, i)
      if (stop === -1) {
        i = html.length
      } else {
        const after = html.indexOf(">", stop)
        i = after === -1 ? html.length : after + 1
      }
      out.push({ kind: "close", tag })
    }
  }
  flush()
  return out
}

function hostAllowed(url: URL): boolean {
  if (url.protocol !== "https:" || url.username || url.password || url.port) return false
  if (!IMAGE_HOSTS.has(url.hostname)) return false
  if (url.hostname !== "github.com") return true
  return url.pathname.startsWith("/user-attachments/") || /^\/[\w.-]+\/[\w.-]+\/raw\//.test(url.pathname)
}

function resolve(value: string, base: string | undefined): URL | null {
  const v = value.trim()
  if (!v || v.startsWith("#") || /[\u0000-\u001f]/.test(v)) return null
  try {
    if (/^[a-z][a-z0-9+.-]*:/i.test(v)) return new URL(v)
    if (v.startsWith("//")) return new URL(`https:${v}`)
    if (!base) return null
    return new URL(v.replace(/^\.?\/+/, ""), base)
  } catch {
    return null
  }
}

export function safeImage(src: string, base?: SafeBase): string | null {
  const url = resolve(src, base?.raw)
  if (!url) return null
  const blob = url.hostname === "github.com" ? /^\/([\w.-]+)\/([\w.-]+)\/blob\/(.+)$/.exec(url.pathname) : null
  if (blob) return safeImage(`https://raw.githubusercontent.com/${blob[1]}/${blob[2]}/${blob[3]}`)
  return hostAllowed(url) ? url.href : null
}

export function safeLink(href: string, base?: SafeBase): string | null {
  const url = resolve(href, base?.page)
  if (!url || (url.protocol !== "https:" && url.protocol !== "http:") || url.username || url.password) return null
  return url.href
}

function cleanAttributes(tag: string, attrs: Record<string, string>, base?: SafeBase): Record<string, string> | null {
  const out: Record<string, string> = {}
  for (const name of ATTRIBUTES[tag] ?? []) {
    const value = attrs[name]
    if (value === undefined) continue
    if (name === "href") {
      const link = safeLink(value, base)
      if (link) out.href = link
    } else if (name === "src") {
      const image = safeImage(value, base)
      if (!image) return null
      out.src = image
    } else if (["width", "height", "start", "colspan", "rowspan"].includes(name)) {
      if (/^\d{1,4}$/.test(value.trim())) out[name] = value.trim()
    } else {
      out[name] = value.slice(0, 300)
    }
  }
  if (tag === "img" && !out.src) return null
  return out
}

export function sanitize(html: string, base?: SafeBase): SafeNode[] {
  const root: Element = { tag: "", attrs: {}, children: [] }
  const stack: { tag: string; node: Element; dropped: boolean }[] = [{ tag: "", node: root, dropped: false }]
  const top = () => stack[stack.length - 1]
  for (const token of tokenize(html)) {
    if (token.kind === "text") {
      if (!top().dropped) top().node.children.push(token.text)
      continue
    }
    const tag = RENAMED[token.tag] ?? token.tag
    if (token.kind === "close") {
      let at = stack.length - 1
      while (at > 0 && stack[at].tag !== tag) at--
      if (at > 0) stack.length = at
      continue
    }
    const inDropped = top().dropped
    if ((tag === "li" && top().tag === "li") || (tag === "p" && top().tag === "p")) stack.pop()
    if (DROPPED.has(tag)) {
      if (!VOID.has(tag) && !token.closed) stack.push({ tag, node: { tag, attrs: {}, children: [] }, dropped: true })
      continue
    }
    const allowed = ALLOWED.has(tag) && !inDropped
    const attrs = allowed ? cleanAttributes(tag, token.attrs, base) : null
    if (VOID.has(tag)) {
      if (allowed && attrs) top().node.children.push({ tag, attrs, children: [] })
      continue
    }
    if (token.closed) continue
    if (allowed && attrs && stack.length <= MAX_DEPTH) {
      const node: Element = { tag, attrs, children: [] }
      top().node.children.push(node)
      stack.push({ tag, node, dropped: false })
    } else {
      stack.push({ tag, node: top().node, dropped: inDropped })
    }
  }
  return root.children
}

export function imagesIn(nodes: SafeNode[], out: string[] = []): string[] {
  for (const n of nodes) {
    if (typeof n === "string") continue
    if (n.tag === "img") {
      const tiny = [n.attrs.width, n.attrs.height].some((v) => v !== undefined && Number(v) < 96)
      if (!tiny && !out.includes(n.attrs.src)) out.push(n.attrs.src)
    } else imagesIn(n.children, out)
  }
  return out
}

export function markdownHtml(markdown: string): string {
  try {
    return marked.parse(markdown.slice(0, MAX_HTML), { async: false, gfm: true }) as string
  } catch {
    return ""
  }
}

interface RenderOptions {
  images: boolean
  onLink: (href: string) => void
}

function render(nodes: SafeNode[], options: RenderOptions, path: string): ReactNode[] {
  return nodes.map((n, i) => {
    const key = `${path}.${i}`
    if (typeof n === "string") return n
    const children = render(n.children, options, key)
    if (n.tag === "img") {
      if (!options.images) return null
      return createElement("img", { key, src: n.attrs.src, alt: n.attrs.alt ?? "", title: n.attrs.title, width: n.attrs.width, height: n.attrs.height, loading: "lazy", decoding: "async", referrerPolicy: "no-referrer", draggable: false })
    }
    if (n.tag === "a") {
      const href = n.attrs.href
      if (!href) return createElement("span", { key }, ...children)
      return createElement(
        "a",
        {
          key,
          href,
          title: n.attrs.title,
          rel: "noreferrer noopener",
          onClick: (e: { preventDefault(): void }) => {
            e.preventDefault()
            options.onLink(href)
          },
        },
        ...children,
      )
    }
    const props: Record<string, string> = { ...n.attrs }
    if (n.tag === "td" || n.tag === "th") {
      if (props.colspan) props.colSpan = props.colspan
      if (props.rowspan) props.rowSpan = props.rowspan
      delete props.colspan
      delete props.rowspan
    }
    return createElement(n.tag, { key, ...props }, ...(VOID.has(n.tag) ? [] : children))
  })
}

export function SafeHtml({ html, base, images = true, onLink, className }: { html: string; base?: SafeBase; images?: boolean; onLink: (href: string) => void; className?: string }) {
  return createElement("div", { className, dir: "auto" }, ...render(sanitize(html, base), { images, onLink }, "n"))
}
