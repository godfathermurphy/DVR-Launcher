import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "遊戲內工具列",
    justStarted: "剛開始",
    minutes: "{minutes} 分鐘",
    hours: "{hours} 小時 {minutes} 分鐘",
    showLauncher: "顯示啟動器",
    stop: "停止",
    stopping: "正在停止…",
    hint: "按 Ctrl+Shift+H 隱藏或顯示這個工具列。",
    hintNoKey: "另一個程式正在使用 Ctrl+Shift+H，所以現在無法用它隱藏工具列。",
    collapse: "顯示卡記憶體已滿：請重新啟動遊戲",
    collapseHint: "幀率下降是因為顯示卡自身的記憶體已滿，Windows 把遊戲的一部分記憶體移到了電腦記憶體。在遊戲裡改設定無法恢復，重新啟動遊戲可以。",
    collapseStep: "DVR 會為下次啟動降低設定。",
  },
  settings: {
    label: "遊戲內工具列",
    hint: "遊戲時在螢幕頂端顯示一條細工具列：建置版本、遊玩時間、「顯示啟動器」和「停止」。只在遊戲位於最前面時顯示，按 Ctrl+Shift+H 可隱藏。",
  },
  quitKey: {
    label: "結束快捷鍵",
    hint: "在遊戲中按下這組按鍵，會像「停止」一樣關閉遊戲，已編譯的著色器會保留，下次啟動更快。點一下後按下按鍵：Esc 保留目前的按鍵，Backspace 關閉此功能。",
    press: "請按下按鍵…",
    addModifier: "加上 Ctrl 或 Alt…",
    off: "關閉",
    reset: "預設",
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
  },
  hold: {
    title: "正在準備遊戲",
    count: "{made} / {total} 條管線",
    left: { other: "約剩 {count} 分鐘" },
    underMinute: "剩餘不到一分鐘",
    measuring: "正在估算剩餘時間…",
    keys: "完成前鍵盤和滑鼠會暫停。",
    playNow: "立即遊玩",
  },
} satisfies Translation<typeof en>
