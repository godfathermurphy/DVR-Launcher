<p align="center">
  <img src="docs/images/banner-neon.webp" alt="DVR Launcher" width="100%">
</p>

<p align="center">
  <b>English</b> &nbsp;&middot;&nbsp; <a href="README.ar.md">العربية</a>
</p>

<p align="center">
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest/download/DVR-Launcher.exe"><img src="docs/images/buttons/windows.svg" alt="Download for Windows" height="60"></a>
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/tag/v0.1.25"><img src="docs/images/buttons/macos.svg" alt="Download for macOS" height="60"></a>
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/tag/v0.1.25"><img src="docs/images/buttons/linux.svg" alt="Download for Linux" height="60"></a>
</p>

<p align="center">
  <img src="docs/images/buttons/pill-windows.svg" alt="Windows 10 and 11" height="26">
  <img src="docs/images/buttons/pill-macos.svg" alt="macOS 13 or later" height="26">
  <img src="docs/images/buttons/pill-linux.svg" alt="Linux: AppImage, deb, rpm" height="26">
  <img src="docs/images/buttons/pill-languages.svg" alt="13 languages" height="26">
  <a href="LICENSE"><img src="docs/images/buttons/pill-license.svg" alt="License GPL-3.0" height="26"></a>
</p>

<p align="center">
  <a href="https://github.com/godfathermurphy/DVR-Launcher/releases/latest">Latest release</a> &nbsp;|&nbsp;
  <a href="CHANGELOG.md">Changelog</a> &nbsp;|&nbsp;
  <a href="docs/FALSE-POSITIVES.md">Antivirus warnings</a> &nbsp;|&nbsp;
  <a href="https://github.com/godfathermurphy/DVR-Launcher/issues/new/choose">Report a bug</a> &nbsp;|&nbsp;
  <a href="https://discord.gg/dvr">Discord</a>
</p>

DVR Launcher is a launcher for the community PC ports of GTA VI. It installs and updates ports from their releases or from source, sets up the runtimes they need, applies settings for the hardware it runs on, manages mods, and keeps verified backups of story saves.

> [!IMPORTANT]
> DVR Launcher works only with a copy of the game that you own and supply yourself. It does not include, download, host or distribute the game, game files or any other copyrighted content. See [LEGAL.md](LEGAL.md).

## Contents

[Screenshots](#screenshots) &middot; [Requirements](#requirements) &middot; [Installation](#installation) &middot; [First start](#first-start) &middot; [Features](#features) &middot; [Mods](#mods) &middot; [Building from source](#building-from-source) &middot; [Data folders](#data-folders) &middot; [Support](#support) &middot; [Credits](#credits) &middot; [License](#license)

## Screenshots

<p align="center">
  <img src="docs/images/home.webp" alt="Home" width="100%">
</p>

<table>
  <tr>
    <td width="50%"><img src="docs/images/progress.webp" alt="Progress and save backups"></td>
    <td width="50%"><img src="docs/images/mods.webp" alt="Mods, Online tab"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/ports.webp" alt="Ports"></td>
    <td width="50%"><img src="docs/images/tune.png" alt="Settings per PC"></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/images/pc.webp" alt="My PC"></td>
    <td width="50%"><img src="docs/images/settings.webp" alt="Settings"></td>
  </tr>
</table>

## Requirements

| | Minimum | Recommended |
|---|---|---|
| System | Windows 10 64-bit | Windows 11 24H2 |
| Processor | Intel Core i7-6700 or AMD Ryzen 5 1600 (AVX2) | 8 cores or more |
| Graphics | NVIDIA GeForce RTX 2060 or AMD Radeon RX 6000 | RTX 4060 or better, 8 GB of video memory |
| Memory | 16 GB | 32 GB |
| Storage | SSD with space for the game and the ports | NVMe SSD |

The launcher also runs on macOS 13 or later and on 64-bit Linux desktops with WebKitGTK 4.1. The ports are Windows programs: on macOS they run through CrossOver or the Game Porting Toolkit, on Linux through Proton.

## Installation

| System | File | Notes |
|---|---|---|
| Windows 10 / 11 (x64) | `DVR-Launcher.exe` | Portable. Updates itself. |
| Windows 10 / 11 (x64) | `DVR-Launcher_<version>_x64-setup.exe` | Installer with a Start menu entry. |
| macOS 13 or later | `DVR-Launcher_<version>_universal.dmg` | Apple silicon and Intel. See [docs/MACOS.md](docs/MACOS.md). |
| Linux (x64) | `.AppImage`, `.deb`, `.rpm` | Requires WebKitGTK 4.1. |

Downloads are on the [releases page](https://github.com/godfathermurphy/DVR-Launcher/releases/latest). Each release lists the SHA-256 of every file, and the built-in updater verifies it before replacing the program.

The Windows builds are not code-signed, so SmartScreen or an antivirus program may warn on first start. See [docs/FALSE-POSITIVES.md](docs/FALSE-POSITIVES.md).

## First start

1. Start DVR Launcher and choose a language.
2. The setup reads the hardware, checks the required runtimes and locates the game folder.
3. Select a port and choose **Install**. Missing runtimes are offered before installation.
4. Choose **Play**.

## Features

### Ports
- Port list with author, stars, measured frame rate and known issues, including ports hosted outside GitHub.
- Installation from the port's release archive when one exists, otherwise from source.
- The drive for each port is chosen before it is installed, with the free space of every drive shown. An installed port moves to another drive together with its shaders and older versions, and its mods and settings keep working.
- NVIDIA's driver keeps its own copy of the shaders on the Windows drive. DVR moves only the part that belongs to the ports you pick, and leaves your other games alone.
- Update notices with the list of changes. Updates are never applied automatically, and the previous build is kept for rollback.
- Release builds are updated by extracting to a separate folder and swapping it in only after extraction succeeds. Player settings, saves and mod files are carried over, and an update is refused while the game is running.
- Shader and pipeline preparation progress with a count and the remaining time.
- Mandy starts straight from DVR Launcher, with about 150 of its settings, without its own launcher in between.
- A benchmark for LARP-family ports: the camera flies the same route each time, and two or three setups are compared by average, 5% low and 1% low.
- Import of ports, settings, key bindings, launch options, mods, ReShade, pictures and saves from LarpCity, VODKA, Tequila, Whiskey, Americas Launcher, XSEmu, VILauncher and Mandyhub. Shader caches built by another launcher can be moved or copied after confirmation.

### Settings per PC
- For LarpCity- and VODKA-based builds, the console profile, upscaler and mode, frame generation, texture detail and density settings are chosen from the GPU, video memory, RAM and CPU before each start.
- The list of settings is read from each build's source. Settings changed by hand are kept, and the feature can be turned off.
- Sustained frame-rate drops caused by full video memory are reported in game, and the next start uses a lower profile.
- A driver update is recommended only when a known driver issue matches the GPU and appears in the port's log.

### Runtimes
- Checks for Direct3D 12, the Microsoft Visual C++ Redistributable, the Direct3D 12 Agility SDK, .NET 8, DirectX, Git, Rust and the C++ build tools, with one-click installation.
- Upscaling and frame generation libraries: NVIDIA Streamline, DLSS 310.9.16 (Ray Reconstruction, INT8 for RTX 20 and 30), AMD FidelityFX 2.4.0, Intel XeSS 3.0.2 and SDL3.
- Files are downloaded from their vendors' releases and kept only when the SHA-256 matches. Microsoft installers run only with a valid Microsoft signature.

### Save backups
- Verified backups before every update, rollback and uninstall, and before and after each session. A port without a backup gets one when the launcher starts.
- Failed backups are reported on the Progress page and can be retried. Before a build change, a failed backup stops the change unless it is confirmed.
- Backups can be restored from the Progress page. An optional shared save folder lets several ports use the same saves.
- Saves can be imported from other ports and launchers; a backup is made first.

### Controls
- GTA V keyboard and mouse preset for every port with a known bindings file. Existing bindings are not overwritten, and the last five versions are kept.

### System checks
- Hardware overview and compatibility per port.
- Readiness checks: NVIDIA, AMD or Intel driver version, hardware-accelerated GPU scheduling, controller remappers, and overlays known to break frame generation.

### Interface
- 13 languages: English, Arabic, German, Spanish, Persian, French, Hungarian, Polish, Brazilian Portuguese, Russian, Turkish, and Simplified and Traditional Chinese.
- Colour themes, optional Discord Rich Presence and in-app release notes.
- Self-update on Windows and macOS with SHA-256 verification.

## Mods

Supported mods are installed into the folder each port loads them from, and can be updated or removed from the launcher.

| Mod | LarpCity, CNF, AMD | Vodka | VIctory, FoxHound | Darner | Installation |
|---|:-:|:-:|:-:|:-:|---|
| [Kerosene](https://github.com/ACDevkit/Kerosene) | yes | yes | yes | yes | In the launcher, SHA-256 checked |
| [WorldSmith Trainer VI](https://git.gtahub.st/WorldSmith/WorldSmithTrainerVI) | yes | yes | yes | yes | In the launcher |
| [Protagonist Swap](https://github.com/Sweet-Victory/protagonist-swap-mod) | yes | yes | | yes | In the launcher |
| [MFG Unlocker](https://github.com/dashdogy/MFG-Unlocker) (NVIDIA) | yes | yes | yes | yes | In the launcher, SHA-256 checked |
| [VISE](https://github.com/letilav0/VISE) | yes | | | | In the launcher, SHA-256 checked |
| [Modmee Character Editor](https://github.com/Modmee/modmee-character-editor) | yes | | | | In the launcher, requires VISE |
| [LARP Trainer](https://github.com/Yoshi-233/larp-trainer) | yes | | | | Downloaded and opened from the launcher |
| [Controller Icons](https://github.com/thyaguster/gta-vi-controller-icons-mod) | yes | | | yes | Downloaded and opened from the launcher |
| [GTA6-Arabic](https://github.com/Tetn5/GTA6-Arabic), [Muarrab](https://muarrab.com/patches/grand-theft-auto-vi/) | | | | | From the authors' pages |
| [Menyoo DX12](https://github.com/joeplenty/menyoo-dx12), [hdr-larp](https://github.com/sov87/hdr-larp) | | | | | From the authors' pages |

The mod library also lists mods from PortWatch, VIper and other catalogs; 383 entries have an Arabic description. Library entries open on their authors' pages and are never installed automatically.

The Online tab lists the multiplayer projects with their current state: FasterMP, once called SixM (online servers on LarpCity and VODKA), Kerosene Multi (private lobbies, alpha), Vice Link (beta) and 4 Players Co-op (up to four players on one PC), with setup steps for each. SixM and Kerosene Multi install from their cards, one online mod per port; Vice Link and 4 Players Co-op open their own pages.

Mods are third-party software and run inside the game with your account's rights. DVR Launcher downloads them from their authors' releases and does not redistribute them. Mods made for cheating in online play are not listed.

## Building from source

Requirements: [Node.js](https://nodejs.org) 22 or later, [pnpm](https://pnpm.io), [Rust](https://rustup.rs) (stable) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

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

Windows releases are built by [GitHub Actions](.github/workflows/build.yml) when a `v*` tag is pushed. The last macOS and Linux downloads are in [0.1.25](https://github.com/godfathermurphy/DVR-Launcher/releases/tag/v0.1.25). See [docs/DEVELOPER.md](docs/DEVELOPER.md) for details.

## Data folders

| Folder | Contents |
|---|---|
| `%LOCALAPPDATA%\DVR Launcher` (Windows), `~/Library/Application Support/DVR Launcher` (macOS), `~/.local/share/DVR Launcher` (Linux) | Ports, shader caches, saves, backups, logs, runtimes and installed mods |
| The `DVR Launcher` folder on the drive chosen for a port | That port with its source, older versions and shader cache |
| `%APPDATA%\DVR Launcher\settings.json` (Windows) | Settings |

## Support

- Questions and help: [Discord](https://discord.gg/dvr)
- Bugs in the launcher: [GitHub issues](https://github.com/godfathermurphy/DVR-Launcher/issues/new/choose)

## Credits

DVR Launcher is developed by DVR (Drunk Vibes) and builds on the work of:

- [VILauncher](https://github.com/dazacode/vilauncher) by dazacode: the launcher's core, under GPL-3.0.
- [Mandyhub](https://github.com/TheGameOnAddict/mandyhub-sinkfinger) by Zettrox and its contributors, which VILauncher forked.
- [AmericasLauncher](https://github.com/isaac-btw/AmericasLauncher): the basis of the runtime checks and the mod installer.
- [VODKA](https://git.gtahub.st/skuza/vodka): runtime files and pins, readiness checks and the settings list.
- [dlss-unlocked](https://github.com/ShyVortex/dlss-unlocked) by ShyVortex and [openNR](https://github.com/clshortfuse/openNR) by clshortfuse: the DLSS 5 (Neural Rendering) files, pinned as VODKA pins them.
- [PortWatch VI](https://github.com/4lwayz/portwatch-vi): the public tracker used for the mod list.
- [Ignition](https://github.com/zro-zro-zro-zro/Ignition): ReShade presets.
- [Mandy](https://git.getmandy.ch/Mandy/Mandy) by ProjectLeonida: its settings list, picture styles and PC checks, under GPL-3.0.
- [VIrage](https://github.com/VIrage-bench/VIrage): the benchmark, under GPL-3.0.
- The authors of every port and mod listed in the launcher.

## License

DVR Launcher is free software under the [GNU General Public License v3.0](LICENSE) or later. Distributed versions must stay under the GPL, include their source code and keep the credits above.

DVR Launcher is not affiliated with, endorsed by or connected to Rockstar Games or Take-Two Interactive. Game titles and marks belong to their owners.
