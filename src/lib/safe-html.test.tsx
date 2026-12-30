import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, it, vi } from "vitest"
import { imagesIn, markdownHtml, SafeHtml, safeImage, safeLink, sanitize } from "./safe-html"

const base = { raw: "https://raw.githubusercontent.com/o/r/HEAD/", page: "https://github.com/o/r/blob/HEAD/" }
const html = (source: string, images = true) => renderToStaticMarkup(<SafeHtml html={source} base={base} images={images} onLink={vi.fn()} />)

describe("safe html", () => {
  it("drops scripts, handlers, frames and forms with what is inside them", () => {
    const out = html(
      `<p onclick="steal()" style="color:red">Hi<script>alert(1)</script></p><img src="javascript:alert(1)" onerror=alert(1)><img src=x.png onerror=alert(1)><a href="javascript:alert(1)">bad</a><iframe src="https://evil.example"><p>inside</p></iframe><form action="https://evil.example"><input name="password"><button>Go</button></form><svg><a href="https://evil.example">svg</a></svg><style>body{display:none}</style><SCRIPT>alert(2)</SCRIPT><noscript><img src="https://api.vicemods6.com/media/x.png"></noscript>`,
    )
    expect(out).toBe('<div dir="auto"><p>Hi</p><img src="https://raw.githubusercontent.com/o/r/HEAD/x.png" alt="" loading="lazy" decoding="async" referrerPolicy="no-referrer" draggable="false"/><span>bad</span></div>')
    for (const word of ["script", "onclick", "onerror", "javascript", "iframe", "form", "input", "button", "style", "svg", "inside", "alert"]) expect(out.toLowerCase()).not.toContain(word)
  })

  it("keeps text as text, even when it looks like markup", () => {
    expect(html("&lt;script&gt;alert(1)&lt;/script&gt; 5 < 6 &amp; done")).toBe('<div dir="auto">&lt;script&gt;alert(1)&lt;/script&gt; 5 &lt; 6 &amp; done</div>')
    expect(html('<a href="https://ok.example" title="x&quot; onmouseover=&quot;y">t</a>')).toContain('title="x&quot; onmouseover=&quot;y"')
  })

  it("shows a page that nests thousands of elements instead of failing", () => {
    for (const tag of ["div", "blockquote", "b"]) {
      const deep = `<${tag}>`.repeat(10_000) + "still here" + `</${tag}>`.repeat(10_000) + "<p>and after</p>"
      expect(html(deep)).toContain("still here")
      expect(html(deep)).toContain("<p>and after</p>")
      expect(imagesIn(sanitize(deep))).toEqual([])
    }
  })

  it("loads pictures from the allowed hosts over https only", () => {
    expect(safeImage("https://api.vicemods6.com/media/media/a/b.webp?w=640")).toBe("https://api.vicemods6.com/media/media/a/b.webp?w=640")
    expect(safeImage("http://api.vicemods6.com/media/x.png")).toBeNull()
    expect(safeImage("https://evil.example/x.png")).toBeNull()
    expect(safeImage("https://api.vicemods6.com.evil.example/x.png")).toBeNull()
    expect(safeImage("https://user@api.vicemods6.com/x.png")).toBeNull()
    expect(safeImage("data:image/svg+xml,<svg onload=alert(1)>")).toBeNull()
    expect(safeImage("docs/shot.png", base)).toBe("https://raw.githubusercontent.com/o/r/HEAD/docs/shot.png")
    expect(safeImage("/docs/shot.png", base)).toBe("https://raw.githubusercontent.com/o/r/HEAD/docs/shot.png")
    expect(safeImage("https://github.com/o/r/blob/main/a.png")).toBe("https://raw.githubusercontent.com/o/r/main/a.png")
    expect(safeImage("https://github.com/user-attachments/assets/1234")).toBe("https://github.com/user-attachments/assets/1234")
    expect(safeImage("https://github.com/login")).toBeNull()
    expect(safeImage("https://img.shields.io/badge/x")).toBeNull()
    expect(html('<p><img src="https://evil.example/x.png" alt="x">after</p>')).toBe('<div dir="auto"><p>after</p></div>')
    expect(html('<img src="https://api.vicemods6.com/media/a.png">', false)).toBe('<div dir="auto"></div>')
  })

  it("opens every link through the system browser", () => {
    const onLink = vi.fn()
    const tree = SafeHtml({ html: '<a href="https://github.com/a/b">x</a>', onLink })
    const link = (tree.props as unknown as { children: unknown }).children as { props: { onClick(e: { preventDefault(): void }): void; href: string } }
    const preventDefault = vi.fn()
    link.props.onClick({ preventDefault })
    expect(preventDefault).toHaveBeenCalled()
    expect(onLink).toHaveBeenCalledWith("https://github.com/a/b")
    expect(safeLink("docs/INSTALL.md", base)).toBe("https://github.com/o/r/blob/HEAD/docs/INSTALL.md")
    expect(safeLink("#install", base)).toBeNull()
    expect(safeLink("mailto:a@b.c")).toBeNull()
    expect(safeLink("vbscript:x")).toBeNull()
    expect(html('<a href="#top">top</a>')).toBe('<div dir="auto"><span>top</span></div>')
  })

  it("turns a readme into safe html and finds its pictures for the gallery", () => {
    const readme = "# Heavy Weight\n\n![shot](docs/shot.png)\n\n<p align=\"center\"><img src=\"https://github.com/user-attachments/assets/9\" width=\"600\"><img src=\"https://raw.githubusercontent.com/o/r/HEAD/icon.png\" width=\"32\"></p>\n\n[Releases](https://github.com/o/r/releases) <script>alert(1)</script>\n\n| a | b |\n|---|---|\n| 1 | 2 |\n"
    const out = html(markdownHtml(readme))
    expect(out).toContain("<h1>Heavy Weight</h1>")
    expect(out).toContain('src="https://raw.githubusercontent.com/o/r/HEAD/docs/shot.png"')
    expect(out).toContain("<table>")
    expect(out).not.toContain("script")
    expect(imagesIn(sanitize(markdownHtml(readme), base))).toEqual(["https://raw.githubusercontent.com/o/r/HEAD/docs/shot.png", "https://github.com/user-attachments/assets/9"])
  })
})
