export default {
  
  stage: {
    update_failed: "Aktualizacja nie powiodła się",
    failed: "Niepowodzenie",
    downloading: "Pobieranie",
    building: "Kompilowanie",
    warming: "Przygotowanie shaderów",
    installing_tools: "Instalowanie narzędzi",
    uninstalling: "Odinstalowywanie",
    moving: "Przenoszenie",
    importing: "Importowanie",
    checking: "Sprawdzanie",
    queued: "W kolejce",
    playing: "W grze",
  },
  
  mode: {
    fast: { label: "Szybki", detail: "Series S w połowie skali, oszczędzanie pamięci włączone: dla kart z 8 GB lub 16 GB pamięci RAM" },
    balanced: { label: "Zrównoważony", detail: "Series S w trzech czwartych skali, dopasowany do ekranu" },
    best: { label: "Najlepsza jakość", detail: "Series X w pełnej rozdzielczości, dopasowany do ekranu" },
  },
  
  output: {
    default: "Domyślna gry",
    screen: "Dopasuj do ekranu (16:9)",
  },
  
  memory: {
    Normal: "Normalny",
    Light: "Lekki (16 GB pamięci RAM)",
    VeryLight: "Bardzo lekki (bardziej miękkie tekstury)",
  },
  
  theme: {
    dark: "Ciemny",
    light: "Jasny",
    calm: "Spokojny",
    paws: "Łapki",
  },
  
  sort: {
    personalFps: "Twój FPS",
    listing: "Kolejność actiVIty",
    name: "Nazwa",
    fps: "Liczba klatek",
    stars: "Gwiazdki",
    commits: "Ostatnia aktywność",
  },
  
  compat: {
    gpu: "Karta graficzna",
    ram: "Pamięć systemowa",
    vram: "Pamięć wideo",
    commit: "Limit pamięci zadeklarowanej",
    noCommitUsage: "Autor nie podał szczytowej pamięci zadeklarowanej",
    commitUnknown: "Nie odczytano limitu pamięci zadeklarowanej na tym PC",
    commitAbove: "Powyżej szczytu {amount} podanego przez autora, z zapasem",
    commitBelow: "Poniżej szczytu {amount} podanego przez autora z marginesem bezpieczeństwa",
    madeForYours: "Przygotowane dla kart {vendor}, takich jak twoja",
    madeFor: "Przygotowane dla kart {cards}",
    noCards: "Autor nie podał, na jakich kartach działa",
    noUsage: "Brak danych o zużyciu",
    reported: "Autor podał około {amount}",
    above: "Powyżej {amount} podanych przez autora",
    close: "Blisko {amount} podanych przez autora",
    below: "Poniżej {amount} podanych przez autora",
    headline: {
      card: "Przygotowane dla {cards}: na twojej karcie może się nie uruchomić albo działać wolno.",
      memory: "Na twoim PC może działać wolno: na PC autora zużywało więcej pamięci.",
      close: "Blisko możliwości twojego PC: może działać nieco wolniej niż u autora.",
      good: "Dobrze pasuje do twojego PC według danych autora.",
      unknown: "Za mało wiadomo, żeby porównać to z twoim PC.",
    },
    warning: {
      card: "Przygotowane dla kart {cards}, nie {vendor}",
      ram: "Na PC autora zużyło {used} pamięci; twój ma {have}",
      vram: "Na PC autora zużyło {used} pamięci wideo; twój ma {have}",
      commit: "Szczytowa pamięć zadeklarowana na PC autora: {used}; limit na tym PC: {have}",
      close: "Blisko granic twojego PC: może działać nieco wolniej",
    },
  },
} as const
