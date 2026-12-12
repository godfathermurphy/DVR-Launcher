<p align="center">
  <img src="docs/images/banner.svg" alt="DVR Launcher: every GTA VI PC port in one launcher" width="100%">
</p>

<p align="center">
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/godfathermurphy/DVR-Launcher?label=release&labelColor=1b1226&color=9d06fb"></a>
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/godfathermurphy/DVR-Launcher/total?labelColor=1b1226&color=6a02a0"></a>
  <img alt="Windows" src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4?logo=windows&logoColor=white&labelColor=1b1226">
  <img alt="macOS" src="https://img.shields.io/badge/macOS-13%2B-999999?logo=apple&logoColor=white&labelColor=1b1226">
  <img alt="Linux" src="https://img.shields.io/badge/Linux-AppImage%20%7C%20deb%20%7C%20rpm-f6c915?logo=linux&logoColor=white&labelColor=1b1226">
  <a href="LICENSE"><img alt="License GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-9d06fb?labelColor=1b1226"></a>
</p>

<p align="center">
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest/download/DVR-Launcher.exe"><b>Download for Windows</b></a>
  &nbsp;&middot;&nbsp;
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest"><b>macOS and Linux</b></a>
  &nbsp;&middot;&nbsp;
  <a href="CHANGELOG.md"><b>What's new</b></a>
  &nbsp;&middot;&nbsp;
  <a href="https://github.com/godfathermurphy/DVR-Launcher/issues/new/choose"><b>Report a problem</b></a>
</p>

<p align="center">
  DVR Launcher finds, installs, updates and starts the community PC ports of GTA VI, keeps your story progress when you switch ports, installs the mods each port supports, and sets up everything Windows needs to run them.
</p>

> [!IMPORTANT]
> DVR Launcher works only with a copy of the game that you own and supply yourself. It does not include, download, host or distribute the game, game files or any other copyrighted content. See [LEGAL.md](LEGAL.md).

<p align="center">
  <a href="#screenshots">Screenshots</a> &middot;
  <a href="#download">Download</a> &middot;
  <a href="#features">Features</a> &middot;
  <a href="#mods">Mods</a> &middot;
  <a href="#requirements">Requirements</a> &middot;
  <a href="#building-from-source">Building</a> &middot;
  <a href="#credits">Credits</a> &middot;
  <a href="#license">License</a>
</p>

---

## Screenshots

<p align="center">
  <img src="docs/images/home.png" alt="Home: the port you play, your PC, ports progress and the latest updates" width="100%">
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/ports.png" alt="Ports: every port with its picture, fit for your card and a detail panel"></td>
    <td width="50%"><img src="docs/images/runtime.png" alt="Runtime: what ports need on Windows, checked and installed"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/mods.png" alt="Mods hub: install mods into the port you play"></td>
    <td width="50%"><img src="docs/images/progress.png" alt="Progress: one story for every port"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/settings.png" alt="Settings: eighteen colour themes"></td>
    <td width="50%"><img src="docs/images/home-ar.png" alt="The launcher in Arabic, right to left"></td>
  </tr>
</table>

## Download

| System | File | Notes |
|---|---|---|
| Windows 10 / 11 (x64) | `DVR-Launcher.exe` | One portable program. It updates itself. |
| Windows 10 / 11 (x64) | `DVR Launcher_<version>_x64-setup.exe` | Installer with Start menu shortcut. |
| macOS 13 or later | `DVR Launcher_<version>_universal.dmg` | Apple silicon and Intel. Drag it to Applications. See [docs/MACOS.md](docs/MACOS.md). |
| Linux (x64) | `.AppImage`, `.deb`, `.rpm` | Debian, Ubuntu, Mint, Fedora, Arch and most desktops with WebKitGTK 4.1. |

All files are on the [releases page](https://github.com/godfathermurphy/DVR-Launcher/releases/latest). Every release lists the SHA-256 of each file, and the launcher checks it before it replaces itself.

On Windows, some antivirus programs flag new unsigned programs. See [docs/FALSE-POSITIVES.md](docs/FALSE-POSITIVES.md).

## Features

### Ports
- **Live list.** Every known PC port with its author, stars, measured frame rate, what works and what does not.
- **Fit for your PC.** Each port says whether it is made for your graphics card, or which cards it is made for (NVIDIA, AMD).
- **One-click install and play.** Ports are downloaded or built from their source and kept ready to play.
- **Updates on your terms.** A new version is announced the moment it is out, with the list of changes and a plain verdict: housekeeping only, fixes and speed, or new features. Nothing updates on its own, and the previous build is kept for rollback.

### Runtime
- Checks what ports need on this PC: Direct3D 12, Microsoft Visual C++, the Direct3D 12 Agility SDK (Windows 10), .NET 8, DirectX, Git, Rust and the C++ build tools, and NVIDIA's DLSS files.
- Installs anything missing in one click, before a port is installed. Microsoft installers run only when Windows confirms Microsoft's signature, and downloads are kept only when their SHA-256 matches.

### Story progress
- One saves folder for every port: switch ports and keep playing the same story.
- Bring your progress over from another port or another launcher. A backup is always made first.
- Backups, restore and save protection.

### Your PC
- Processor, graphics card, video memory and RAM, the graphics features ports need (mesh shaders, Resizable BAR, Windows 11 24H2), and a verdict for every port.

### Look and language
- Eighteen colour themes, applied at once.
- English and Arabic, right to left, with a font made for Arabic.
- A welcome tour on the first start, and release notes inside the launcher.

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

## Credits

DVR Launcher is made by DVR (Daunk Vibes). It stands on the work of others:

- [VILauncher](https://github.com/dazacode/vilauncher) by dazacode: the launcher's core, under GPL-3.0.
- [Mandyhub](https://github.com/TheGameOnAddict/mandyhub-sinkfinger) by Zettrox and its contributors, which VILauncher forked.
- [AmericasLauncher](https://github.com/isaac-btw/AmericasLauncher): the ideas behind the runtime checks and the mod installer.
- [PortWatch VI](https://github.com/4lwayz/portwatch-vi): the public tracker the mods list was picked from.
- [Ignition](https://github.com/zro-zro-zro-zro/Ignition): the ReShade presets.
- The authors of every port and mod listed in the launcher.

## License

DVR Launcher is free software under the [GNU General Public License v3.0](LICENSE) or later. You may use, change and share it under that licence; any version you distribute must stay under the GPL, include its source code and keep the credits above.

DVR Launcher is not affiliated with, endorsed by or connected to Rockstar Games or Take-Two Interactive. Game titles and marks belong to their owners.
