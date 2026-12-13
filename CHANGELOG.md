# Changelog

## 0.1.2

### Fixed
- The first start no longer ignores every click: the welcome now waits for the notice you accept first, which was hidden under it.
- A release with builds for several cards (NVIDIA, AMD, Intel Arc) now installs the one made for your card, not the first in the list.
- Frame rates from LarpCity and other forks are read from the game's log, so sessions show your FPS.
- The Start menu shortcut carries the app icon.

### Your other launchers
- Ports you already have from Americas Launcher, VILauncher and Mandyhub are found and used where they are, with their version, your saves and your settings. LarpCity from Americas Launcher is found with its build notes.
- The game folder is taken from those launchers when DVR has none.
- A port found in another launcher plays with its own shader cache, so it does not prepare its shaders again, and shows its real version, where it came from and your FPS from its earlier sessions.
- Check for updates and older versions work on those ports too: an update or a step back is unpacked in their own folder, with the release made for your card, keeping your saves, cache, settings and mods.
- Mods already in those ports, such as World Smith Trainer, show as installed.
- The "your PC" card falls back to your own FPS, then to PortWatch reports from cards of the same make, when no one with your exact card has reported yet.
- DLSS, FSR, XeSS and SDL3 files already on your PC are reused when their SHA-256 matches the pinned version, so nothing is downloaded twice.

### Your story
- When the port you play has no saves but your story is elsewhere, in another port or another launcher, a card offers to bring it here with one press, after a backup.
- A copy of every story found in another launcher is kept, so it survives that launcher.
- Ready saves for every chapter, shared by the Americas Launcher community, are added as starting points.

### Leaderboard
- A leaderboard for your PC and for NVIDIA, AMD and Intel cards, led by PortWatch Lab reports from thousands of players, with each card maker's frame rate, crashes per hour and how many PCs a port works on, plus GitHub downloads across every launcher.
- The ports list is fetched from both trackers, merged, and refreshed every twenty minutes, and sorts by the best for your PC.

### Your PC
- Memory type, maker, running and rated speed and channels, disks, screen and motherboard are read, with tips such as turning on XMP when memory runs below its rating.
- A graphics card icon for the card.

### Mods
- SumoNoir Achievements installs into LarpCity and Vodka.

### Installer
- The installer shows DVR art and speaks your system language among twelve.

## 0.1.1

- The app icon has rounded corners with clean edges at every size, like the other launchers.
- The DVR screens are translated into German, Spanish, French, Brazilian Portuguese, Russian, Polish, Turkish, Hungarian, Persian and Chinese (simplified and traditional), on top of English and Arabic.

## 0.1.0

The first release of DVR Launcher.

### Ports
- The live list of GTA VI PC ports, with search, filters for your graphics card, and a detail page for each port.
- Install, update and play from the launcher. Updates are never applied on their own: you are told, you read what changed, and you decide.
- Every port shows a picture: its repository's own image, its owner's picture, or the game's art with its logo.
- The cards each port is made for are shown by their makers' logos: NVIDIA, AMD and Intel.
- Mandy (Leonida Continued) is installed from its new home at clearfieldswimming.com.

### Shader preparation
- A panel follows the preparation, whether the launcher makes the shaders before the game opens or the game makes them at its first screen: the steps, a progress ring, the count and the time left.
- The play button shows the same progress while it runs.

### Best settings for your PC
- Before each start of a Vodka or LarpCity build, the console profile, upscaler and mode, frame generation, texture detail and crowd and traffic density are picked from your graphics card, video memory, memory and processor.
- Every setting the build offers is listed, read from the build's own source.
- A setting you change by hand stays yours, and the whole feature turns off with one switch.

### Runtime
- Checks what ports need on Windows: Visual C++, Direct3D 12, the Agility SDK, .NET 8, DirectX and the build tools.
- NVIDIA Streamline, DLSS 310.9.16 with Ray Reconstruction, the DLSS INT8 accelerator, AMD FidelityFX 2.4.0, Intel XeSS 3.0.2 and SDL3, handed to Vodka and LarpCity builds when they start.
- Installs what is missing in one click. Microsoft installers run only when Windows confirms Microsoft's signature; every other file is kept only when its SHA-256 matches.

### Your PC
- Hardware with its makers' logos and a verdict for every port.
- Ready to play checks: NVIDIA driver version, GPU scheduling, controller remappers and overlays.

### Mods
- A mods hub with Arabic translations, menus and trainers, graphics, story mods and tools.
- Kerosene, WorldSmith, Protagonist Swap, MFG Unlocker, VISE and Modmee install into the right folder of the port you play, with update and remove.
- Each mod lists the ports its author supports. Two mods that load the same way are never installed over each other.

### Progress
- One saves folder for every port, so your story goes with you when you switch.
- Bring your progress over from another port or launcher, with a backup made first.

### Everything else
- A welcome tour, eighteen colour themes, Arabic and English, and release notes inside the launcher.
- Vodka's in-game keys and an ultrawide switch.
- The Drunk Vibes Discord server one click away.
