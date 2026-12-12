export default {
  
  bar: {
    label: "In-game bar",
    
    justStarted: "Just started",
    minutes: "{minutes} min",
    hours: "{hours} h {minutes} min",
    showLauncher: "Show launcher",
    stop: "Stop",
    stopping: "Stopping…",
    
    hint: "Ctrl+Shift+H hides or shows this bar.",
    hintNoKey: "Another program is using Ctrl+Shift+H, so this bar can't be hidden with it now.",
  },
  
  settings: {
    label: "In-game bar",
    hint: "A thin bar at the top of the screen while you play: the build, the time played, Show launcher and Stop. It shows only while the game is in front, and Ctrl+Shift+H hides it.",
  },
  
  quitKey: {
    label: "Quit hotkey",
    hint: "Pressed in the game, these keys close it the way Stop does, so the shaders it compiled are kept and the next start is quicker. Click, then press the keys: Esc keeps the ones you have, Backspace turns it off.",
    
    press: "Press the keys…",
    
    addModifier: "Add Ctrl or Alt…",
    off: "Off",
    
    reset: "Default",
    
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
  },
} as const
