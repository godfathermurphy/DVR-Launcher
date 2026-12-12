import { PawPrint } from "lucide-react"
import { useRef } from "react"
import { toast } from "sonner"
import { t } from "@/i18n"
import { pawsUnlocked, unlockPaws, useTheme } from "@/lib/theme"
import { cn } from "@/lib/utils"

export function Brand({ size = "md" }: { size?: "md" | "lg" }) {
  const lg = size === "lg"
  const theme = useTheme()
  const clicks = useRef(0)
  
  const onLogo = () => {
    clicks.current += 1
    if (clicks.current < 7 || pawsUnlocked()) return
    unlockPaws()
    toast.success(t("shell.unlocked"))
  }
  return (
    <div className={cn("flex items-center", lg ? "gap-3 [-webkit-app-region:no-drag]" : "gap-2")} onClick={lg ? onLogo : undefined}>
      <img
        hidden={lg}
        src="/logo.svg"
        alt=""
        onClick={onLogo}
        data-tauri-drag-region="false"
        className={cn("[-webkit-app-region:no-drag]", lg ? "size-10 rounded-[10px] shadow-[0_0_24px_rgb(147_5_233/0.45)]" : "size-6 rounded-[6px]")}
        draggable={false}
      />
      <span className="flex items-baseline leading-none">
        <span className={cn("font-display font-extrabold tracking-[-0.02em] text-fg", lg ? "text-[24px]" : "text-[17px]")}>DVR</span>
        {/* i18n-ignore: the name "DVR Launcher", in two styles */}
        <span className={cn("ml-1 font-script text-accent-fg", lg ? "text-[29px]" : "text-[21px]")}>Launcher</span>
      </span>
      {theme === "paws" && <PawPrint aria-hidden className="ml-1 size-3.5 text-accent-fg" />}
    </div>
  )
}
