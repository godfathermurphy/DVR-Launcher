import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { DvrApp } from "./dvr/shell"
import { TrayMenu } from "./dvr/tray-menu"
import { IngameBar } from "./features/overlay/ingame-bar"
import { UpdateScreen } from "./features/updater/update-screen"
import { inTauri, platformName } from "./lib/api"
import "./styles.css"
import "./lib/theme"

const platform = platformName()

const label = inTauri
  ? (window as { __TAURI_INTERNALS__?: { metadata?: { currentWindow?: { label?: string } } } }).__TAURI_INTERNALS__?.metadata
      ?.currentWindow?.label
  : new URLSearchParams(location.search).get("view")
const updater = label === "updater"

const bar = label === "ingame-bar"
const tray = label === "tray-menu"
if (inTauri && platform !== "other" && !updater && !bar && !tray) document.body.classList.add("has-glass")
if ((bar || tray) && inTauri) document.body.style.background = "transparent"
document.body.classList.add(platform === "macos" ? "is-mac" : "is-windows")
document.addEventListener("contextmenu", (e) => {
  if (!(e.target as HTMLElement).closest("input, textarea, [data-selectable]")) e.preventDefault()
})

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {bar ? <IngameBar /> : tray ? <TrayMenu /> : updater ? <UpdateScreen /> : <DvrApp />}
  </StrictMode>,
)
