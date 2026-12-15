import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "游戏内工具栏",
    justStarted: "刚开始",
    minutes: "{minutes} 分钟",
    hours: "{hours} 小时 {minutes} 分钟",
    showLauncher: "显示启动器",
    stop: "停止",
    stopping: "正在停止…",
    hint: "按 Ctrl+Shift+H 隐藏或显示这个工具栏。",
    hintNoKey: "另一个程序正在使用 Ctrl+Shift+H，所以现在无法用它隐藏工具栏。",
    collapse: "显存已满：请重启游戏",
    collapseHint: "帧率下降是因为显卡自身的显存已满，Windows 把游戏的一部分显存移到了电脑内存。在游戏里改设置无法恢复，重启游戏可以。",
    collapseStep: "DVR 会为下次启动降低设置。",
  },
  settings: {
    label: "游戏内工具栏",
    hint: "游戏时在屏幕顶部显示一条细工具栏：构建版本、游玩时间、“显示启动器”和“停止”。只在游戏位于最前面时显示，按 Ctrl+Shift+H 可隐藏。",
  },
  quitKey: {
    label: "退出快捷键",
    hint: "在游戏中按下这组按键，会像“停止”一样关闭游戏，已编译的着色器会保留，下次启动更快。点击后按下按键：Esc 保留当前按键，Backspace 关闭此功能。",
    press: "请按下按键…",
    addModifier: "加上 Ctrl 或 Alt…",
    off: "关闭",
    reset: "默认",
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
  },
  hold: {
    title: "正在准备游戏",
    count: "{made} / {total} 条管线",
    left: { other: "约剩 {count} 分钟" },
    underMinute: "剩余不到一分钟",
    measuring: "正在估算剩余时间…",
    keys: "完成前键盘和鼠标会暂停。",
    playNow: "立即游玩",
  },
} satisfies Translation<typeof en>
