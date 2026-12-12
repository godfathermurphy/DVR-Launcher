export function validProxy(value: string): boolean {
  const text = value.trim()
  
  const port = /:(\d{1,5})\/?$/.exec(text)
  if (!port || Number(port[1]) < 1 || Number(port[1]) > 65535) return false
  let url: URL
  try {
    url = new URL(text)
  } catch {
    return false
  }
  return (
    url.protocol === "http:" &&
    url.hostname !== "" &&
    url.username === "" &&
    url.password === "" &&
    url.pathname === "/" &&
    !text.includes("?") &&
    !text.includes("#")
  )
}
