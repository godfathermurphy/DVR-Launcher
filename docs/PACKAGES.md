# Package managers

Every release (a `v*` tag) builds these files and publishes them on the release page:

| File | For |
| --- | --- |
| `DVR-Launcher.exe`, `DVR Launcher_<version>_x64-setup.exe` | Windows (portable, installer) |
| `DVR Launcher_<version>_universal.dmg` | macOS |
| `DVR Launcher_<version>_amd64.AppImage` | any 64-bit Linux |
| `DVR Launcher_<version>_amd64.deb` | Debian, Ubuntu, Mint, Pop!_OS |
| `DVR Launcher-<version>-1.x86_64.rpm` | Fedora |

The **Update the package managers** job in `.github/workflows/build.yml` then runs
`scripts/package-manifests.mjs` on the release's `latest.json` and commits the result to
`main` (`[skip ci]`). Do not edit these files by hand; change the script.

| Channel | File | Install | Needs |
| --- | --- | --- | --- |
| Scoop | `bucket/dvr-launcher.json` | `scoop bucket add dvr-launcher https://github.com/godfathermurphy/DVR-Launcher` then `scoop install dvr-launcher/dvr-launcher` | nothing: this repo is the bucket |
| Homebrew | `Casks/dvr-launcher.rb` | `brew tap godfathermurphy/dvr-launcher https://github.com/godfathermurphy/DVR-Launcher` then `brew install --cask godfathermurphy/dvr-launcher/dvr-launcher` | nothing: this repo is the tap |
| AUR | not here: [`vilauncher`](https://aur.archlinux.org/packages/vilauncher), kept by Felitendo, builds from the release's source and updates itself (github.com/Felitendo/PKGBUILDS) | `yay -S vilauncher` | nothing from us |
| winget | in microsoft/winget-pkgs (`DrunkVibes.DVRLauncher`, the identifier the Build workflow submits) | `winget install DrunkVibes.DVRLauncher` | the first version merged there, and the `WINGET_TOKEN` secret |

`vilauncher-bin` on the AUR is a different program (a Minecraft launcher); do not point players to it.

## Setting up winget

1. Submit the first version once, e.g. with
   `komac new DrunkVibes.DVRLauncher --version <version> --urls <setup.exe URL> --submit`
   or `wingetcreate new <setup.exe URL>`, and wait for Microsoft's review to merge it.
2. Put a classic GitHub token with `public_repo` in the repository secret `WINGET_TOKEN`.
   Each release then opens the update PR in microsoft/winget-pkgs.

## Updating

The launcher replaces itself on Windows and macOS, so Scoop and Homebrew may list an older
version than the one running; `scoop update` / `brew upgrade` catch up. On Linux the launcher
does not replace itself: update with the package manager, or download the new AppImage.

Not done yet: Flatpak (Flathub review) and Snap (Snapcraft account). Both would wrap the
same build.
