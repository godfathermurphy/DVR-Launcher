import type en from "../en/overlay"
import type { Translation } from "../../types"

export default {
  bar: {
    label: "Pasek w grze",
    justStarted: "Właśnie uruchomiono",
    minutes: "{minutes} min",
    hours: "{hours} godz. {minutes} min",
    showLauncher: "Pokaż launcher",
    stop: "Zatrzymaj",
    stopping: "Zatrzymywanie…",
    hint: "Ctrl+Shift+H ukrywa lub pokazuje ten pasek.",
    hintNoKey: "Inny program używa Ctrl+Shift+H, więc teraz nie można nim ukryć paska.",
    collapse: "Pamięć karty pełna: uruchom grę ponownie",
    collapseHint: "Fps spadł, bo zapełniła się pamięć karty, a Windows przeniósł część pamięci gry do pamięci komputera. Zmiana ustawień w grze tego nie cofnie; ponowne uruchomienie gry tak.",
    collapseStep: "DVR obniża ustawienia na następne uruchomienie.",
  },
  settings: {
    label: "Pasek w grze",
    hint: "Cienki pasek u góry ekranu podczas gry: build, czas gry, Pokaż launcher i Zatrzymaj. Widać go tylko, gdy gra jest na pierwszym planie; Ctrl+Shift+H go ukrywa.",
  },
  quitKey: {
    label: "Skrót wyjścia",
    hint: "Naciśnięte w grze, te klawisze zamykają ją tak jak Zatrzymaj, więc skompilowane shadery zostają, a następne uruchomienie jest szybsze. Kliknij, potem naciśnij klawisze: Esc zostawia obecne, Backspace wyłącza skrót.",
    press: "Naciśnij klawisze…",
    addModifier: "Dodaj Ctrl lub Alt…",
    off: "Wyłączony",
    reset: "Domyślny",
    ctrl: "Ctrl",
    alt: "Alt",
    shift: "Shift",
  },
  hold: {
    title: "Przygotowanie gry",
    count: "{made} z {total} pipeline'ów",
    left: { other: "Zostało około {count} min" },
    underMinute: "Została mniej niż minuta",
    measuring: "Liczenie pozostałego czasu…",
    keys: "Klawiatura i mysz czekają, aż skończy.",
    playNow: "Graj teraz",
  },
} satisfies Translation<typeof en>
