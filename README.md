<p align="center">
  <img src="docs/images/banner-neon.webp" alt="DVR Launcher in neon over Vice City: every GTA VI PC port in one launcher" width="100%">
</p>

<p align="center">
  <b>English</b> &nbsp;&middot;&nbsp; <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest/download/DVR-Launcher.exe"><img src="docs/images/buttons/windows.svg" alt="Download for Windows" height="60"></a>
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest"><img src="docs/images/buttons/macos.svg" alt="Download for macOS" height="60"></a>
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest"><img src="docs/images/buttons/linux.svg" alt="Download for Linux" height="60"></a>
</p>

<p align="center">
  <a href="https://discord.gg/dvr"><img src="docs/images/buttons/discord.svg" alt="Join us on Discord" height="60"></a>
  <a href="#building-from-source"><img src="docs/images/buttons/source.svg" alt="Read the source code" height="60"></a>
</p>

<p align="center">
  <img src="docs/images/buttons/pill-windows.svg" alt="Windows 10 and 11" height="26">
  <img src="docs/images/buttons/pill-macos.svg" alt="macOS 13 or later" height="26">
  <img src="docs/images/buttons/pill-linux.svg" alt="Linux: AppImage, deb, rpm" height="26">
  <img src="docs/images/buttons/pill-languages.svg" alt="English, Arabic and 11 more languages" height="26">
  <a href="LICENSE"><img src="docs/images/buttons/pill-license.svg" alt="License GPL-3.0" height="26"></a>
</p>

<p align="center">
  DVR Launcher finds, installs, updates and starts the community PC ports of GTA VI, protects your story on its own, brings everything over from the launcher you used before, installs the mods each port supports, tunes each port for your PC and sets up everything Windows needs to run them.
</p>

> [!IMPORTANT]
> DVR Launcher works only with a copy of the game that you own and supply yourself. It does not include, download, host or distribute the game, game files or any other copyrighted content. See [LEGAL.md](LEGAL.md).

<p align="center">
  <a href="#screenshots">Screenshots</a> &middot;
  <a href="#new-in-0112">New in 0.1.12</a> &middot;
  <a href="#download">Download</a> &middot;
  <a href="#features">Features</a> &middot;
  <a href="#best-settings-for-your-pc">Best settings</a> &middot;
  <a href="#mods">Mods</a> &middot;
  <a href="#requirements">Requirements</a> &middot;
  <a href="#building-from-source">Building</a> &middot;
  <a href="#community">Community</a> &middot;
  <a href="#credits">Credits</a> &middot;
  <a href="#license">License</a>
</p>

---

## Screenshots

<p align="center">
  <img src="docs/images/home.webp" alt="Home: the port you play with its picture, stats and the play button" width="100%">
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/progress.webp" alt="Progress: your story, protected on its own, with the last save and every copy"></td>
    <td width="50%"><img src="docs/images/mods.webp" alt="Mods hub: play together with friends, each online mod with its real state"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/ports.webp" alt="Ports: every port with its picture and the cards it is made for"></td>
    <td width="50%"><img src="docs/images/tune.png" alt="Best settings for your PC, picked before each start"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/pc.webp" alt="My PC: hardware, readiness checks and a verdict for every port"></td>
    <td width="50%"><img src="docs/images/settings.webp" alt="Settings, grouped in a branched menu"></td>
  </tr>
</table>

## New in 0.1.12

- **Your story protects itself.** DVR copies your story before every update, rollback and uninstall and around every session, checks each copy, and shows the last one on Progress. There is no switch to forget.
- **Move from any launcher and keep everything.** Settings, key bindings, launch switches, mods, ReShade, pictures, built ports and saves come over from LarpCity, VODKA, Tequila, Whiskey, Americas, XSEmu, VILauncher and Mandyhub.
- **Shaders you already built are reused.** A port DVR installs can take the shader cache another launcher already built, moved or copied with your OK.
- **Clean updates.** A new ready build is unpacked beside the old one and swapped in only when complete; your settings, saves and DVR mods move across, a running game is never closed, and old downloads and build files are removed.
- **Frame-rate fall detection.** When the frame rate falls and stays down because video memory filled up, DVR says so in game and steps the next start down.
- **GTA V style controls.** One switch gives keyboard and mouse the GTA V layout on every port whose key file DVR knows; your own keys are never overwritten.
- **Play together.** The Online tab shows the online mods that really work today and explains each way to play with friends.
- **383 mods with Arabic descriptions.** The library adds 128 mods checked by hand: phones with real apps, in-game TV and radio, cameras, frame generation fixes, trainers and Arabic mods.
- **Driver advice only on evidence.** DVR asks for a driver update only when your card and the port's own log show a known driver bug.
- **Fewer administrator prompts.** Windows asks for administrator rights only when NVIDIA's driver lacks the shader heap, with clear answers when you say No.
- **Discord activity preview**, a branched Settings menu, a new save chooser and the neon Vice City look.

The full list is in [CHANGELOG.md](CHANGELOG.md).

## Download

| System | File | Notes |
|---|---|---|
| Windows 10 / 11 (x64) | `DVR-Launcher.exe` | One portable program. It updates itself. |
| Windows 10 / 11 (x64) | `DVR-Launcher_<version>_x64-setup.exe` | Installer with Start menu shortcut. |
| macOS 13 or later | `DVR-Launcher_<version>_universal.dmg` | Apple silicon and Intel. Drag it to Applications. See [docs/MACOS.md](docs/MACOS.md). |
| Linux (x64) | `.AppImage`, `.deb`, `.rpm` | Debian, Ubuntu, Mint, Fedora, Arch and most desktops with WebKitGTK 4.1. |

All files are on the [releases page](https://github.com/godfathermurphy/DVR-Launcher/releases/latest). Every release lists the SHA-256 of each file, and the launcher checks it before it replaces itself.

On Windows, some antivirus programs flag new unsigned programs. See [docs/FALSE-POSITIVES.md](docs/FALSE-POSITIVES.md).

## Features

### Ports
- **Live list.** Every known PC port with its author, stars, measured frame rate, what works and what does not, including ports that moved off GitHub such as Mandy.
- **Fit for your PC.** Each port shows the cards it is made for, NVIDIA, AMD or Intel, by their logos.
- **One-click install and play.** Ports are downloaded or built from their source and kept ready to play.
- **Shader preparation you can follow.** While a port translates its shaders and makes its pipelines, the play button shows the count, a progress bar and the time left, with a note to keep the game open on the first start.
- **Updates on your terms.** A new version is announced the moment it is out, with the list of changes and a plain verdict: housekeeping only, fixes and speed, or new features. Nothing updates on its own, and the previous build is kept for rollback.
- **Clean updates.** A ready build is unpacked beside the old one and swapped in only when it is complete. Your settings, saves and DVR mods move across, a running game is never closed, and downloads and old build files are removed afterwards.
- **From the launcher you used before.** Ports, settings, key bindings, mods, ReShade, pictures and saves found from other launchers are taken in, and a shader cache another launcher built can be reused.

### Best settings for your PC
- Before each start of a Vodka or LarpCity build, DVR picks the console profile, the upscaler and its mode, frame generation, texture detail and crowd and traffic density from your graphics card, video memory, memory and processor.
- Every setting the build offers is listed, read from the build's own source, so a new setting shows up the day it is added.
- A setting you change by hand, here or in the game's menu, stays yours. The whole feature turns off with one switch.
- If the frame rate falls and stays down because video memory filled up, DVR shows it in the in-game bar and steps the next start down.
- Driver advice only on evidence: an update is suggested only when your card and the port's own log show a known driver bug.

### Runtime
- Checks what ports need on this PC: Direct3D 12, Microsoft Visual C++, the Direct3D 12 Agility SDK, .NET 8, DirectX, Git, Rust and the C++ build tools.
- Upscaling and frame generation files for every card: NVIDIA Streamline, DLSS 310.9.16 with Ray Reconstruction and the INT8 accelerator for RTX 20 and 30, AMD FidelityFX 2.4.0, Intel XeSS 3.0.2, and SDL3 for controllers. The ones for your card are recommended.
- Installs anything missing in one click, before a port is installed. Each file comes from its maker's own release and is kept only when its SHA-256 matches; Microsoft installers run only when Windows confirms Microsoft's signature.

### Story progress
- Always-on protection: a checked copy of your story before every update, rollback and uninstall and around every session. A failed copy is never silent.
- One saves folder for every port: switch ports and keep playing the same story.
- Bring your progress over from another port or another launcher. A copy is always made first.
- A story card on Progress with the last save, the last copy and every copy kept.

### Controls
- A GTA V style keyboard and mouse preset for every port whose key file DVR knows. Your own key files are never written, and the last five versions are kept.

### Your PC
- Processor, graphics card, video memory and RAM with their makers' logos, the graphics features ports need, and a verdict for every port.
- Ready to play checks: the NVIDIA, AMD or Intel driver version, hardware-accelerated GPU scheduling, controller remappers and overlays that break frame generation.

### Look and language
- Eighteen colour themes, applied at once, and the neon Vice City and DVR logos.
- Thirteen languages: English, Arabic (right to left, with a font made for Arabic), German, Spanish, Persian, French, Hungarian, Polish, Portuguese, Russian, Turkish and Chinese (Simplified and Traditional).
- A preview of your Discord activity before you turn it on.
- A welcome tour on the first start, and release notes inside the launcher.
- The launcher updates itself on Windows and macOS after checking the download's SHA-256.

## Mods

The mods hub installs mods into the port you play, in the exact folder that port loads them from, with update and remove. Each mod lists the ports its author supports.

| Mod | LarpCity, CNF, AMD | Vodka | VIctory, FoxHound | Darner | Install |
|---|:-:|:-:|:-:|:-:|---|
| [Kerosene](https://github.com/ACDevkit/Kerosene) | yes | yes | yes | yes | In the launcher, SHA-256 checked |
| [WorldSmith Trainer VI](https://git.gtahub.st/WorldSmith/WorldSmithTrainerVI) | yes | yes | yes | yes | In the launcher |
| [Protagonist Swap](https://github.com/Sweet-Victory/protagonist-swap-mod) | yes | yes | | yes | In the launcher |
| [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) (NVIDIA) | yes | yes | yes | yes | In the launcher, SHA-256 checked |
| [VISE](https://github.com/letilav0/VISE) | yes | | | | In the launcher, SHA-256 checked |
| [Modmee Character Editor](https://github.com/Modmee/modmee-character-editor) | yes | | | | In the launcher, needs VISE |
| [LARP Trainer](https://github.com/Yoshi-233/larp-trainer) | yes | | | | Downloaded and opened from the launcher |
| [Controller Icons](https://github.com/thyaguster/gta-vi-controller-icons-mod) | yes | | | yes | Downloaded and opened from the launcher |
| [GTA6-Arabic](https://github.com/Tetn5/GTA6-Arabic), [Muarrab](https://muarrab.com/patches/grand-theft-auto-vi/) | | | | | From their authors' pages |
| [Menyoo DX12](https://github.com/joeplenty/menyoo-dx12), [hdr-larp](https://github.com/sov87/hdr-larp) | | | | | From their authors' pages |

The library also lists the mods from PortWatch, VIper and other catalogs, with a description in Arabic for 383 of them, including 128 checked by hand for this release: phones with real apps, in-game TV and radio stations, first-person and cinematic cameras, frame generation fixes, trainers and mod menus, and Arabic mods. They open on their authors' pages; DVR never installs them without you.

**Play together.** The Online tab says which online mods work today and how to play with friends: SixM for online servers on LarpCity and VODKA, Kerosene Multi for private lobbies on any port that runs Kerosene, and 4 Players Co-op for up to four players on one PC. Online mods are not installed by DVR yet; the guide explains each step.

Mods are made by their authors and run inside the game with your account's rights. DVR Launcher downloads them from their authors' own releases and never re-uploads them. Story mode only: no mods for cheating in online play.

## Requirements

| | Minimum | Recommended |
|---|---|---|
| System | Windows 10 64-bit | Windows 11 24H2 |
| Processor | Intel Core i7-6700 or AMD Ryzen 5 1600 (AVX2) | 8 cores or more |
| Graphics | NVIDIA GeForce RTX 2060 or AMD Radeon RX 6000 | RTX 4060 or better, 8 GB of video memory |
| Memory | 16 GB | 32 GB |
| Storage | SSD with space for the game and the ports | NVMe SSD |

macOS 13 or later and 64-bit Linux desktops with WebKitGTK 4.1 run the launcher natively. The ports are Windows programs: on macOS they run through CrossOver or the Game Porting Toolkit, on Linux through Proton. The launcher finds these on your system.

## First start

1. Download and open DVR Launcher.
2. Pick your language, then follow the welcome tour: it reads your PC, checks the runtimes and finds your game files.
3. Pick a port and press **Install**. Anything the port still needs is offered first.
4. Press **Play**.

## Building from source

Requirements: [Node.js](https://nodejs.org) 22 or later, [pnpm](https://pnpm.io), [Rust](https://rustup.rs) (stable), and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```sh
pnpm install
pnpm tauri dev
```

```sh
pnpm tauri build
```

Checks:

```sh
pnpm typecheck
pnpm i18n:check
node scripts/ci.mjs --only typecheck,vite,test
```

Releases are built for Windows, macOS and Linux by [GitHub Actions](.github/workflows/build.yml) when a `v*` tag is pushed.

## Data folders

| Folder | What is in it |
|---|---|
| `%LOCALAPPDATA%\DVR Launcher` (Windows), `~/Library/Application Support/DVR Launcher` (macOS), `~/.local/share/DVR Launcher` (Linux) | Ports, shader caches, saves, backups, logs, runtimes and installed mods |
| `%APPDATA%\DVR Launcher\settings.json` (Windows) | Settings |

## Community

Questions, help and news are on the DVR Discord server.

<p align="center">
  <a href="https://discord.gg/dvr"><img src="docs/images/buttons/discord.svg" alt="Join us on Discord" height="60"></a>
</p>

Problems with the launcher itself go to [GitHub issues](https://github.com/godfathermurphy/DVR-Launcher/issues/new/choose).

## Credits

DVR Launcher is made by DVR (Drunk Vibes). It stands on the work of others:

- [VILauncher](https://github.com/dazacode/vilauncher) by dazacode: the launcher's core, under GPL-3.0.
- [Mandyhub](https://github.com/TheGameOnAddict/mandyhub-sinkfinger) by Zettrox and its contributors, which VILauncher forked.
- [AmericasLauncher](https://github.com/isaac-btw/AmericasLauncher): the ideas behind the runtime checks and the mod installer.
- [VODKA](https://github.com/skuza-oss/vodka): the runtime files and pins its launcher uses, its readiness checks and the settings list DVR reads.
- [PortWatch VI](https://github.com/4lwayz/portwatch-vi): the public tracker the mods list was picked from.
- [Ignition](https://github.com/zro-zro-zro-zro/Ignition): the ReShade presets.
- The authors of every port and mod listed in the launcher.

## License

DVR Launcher is free software under the [GNU General Public License v3.0](LICENSE) or later. You may use, change and share it under that licence; any version you distribute must stay under the GPL, include its source code and keep the credits above.

DVR Launcher is not affiliated with, endorsed by or connected to Rockstar Games or Take-Two Interactive. Game titles and marks belong to their owners.
