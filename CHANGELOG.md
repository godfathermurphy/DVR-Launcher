# Changelog

## 0.1.33

### Ports

- The leaderboard has a podium: gold, silver and bronze for the first three, with their numbers laid out to read at a glance, and clean rows for the rest.
- The ports page is redrawn: search, filters with counts, and cards that show each port's place for your PC, its frame rate and its stars. Cards no longer fly across the page while it loads.
- Picking NVIDIA, AMD or Intel on the leaderboard and on the page is now one choice.
- Every page opens at its top, instead of where the last one was scrolled to.
- Best for your PC on the home page uses the same cards.

### Add a port

- The button stands out at the top of the page, and there is a card for it after the last port.
- It takes what people really paste: `owner/project`, a whole `git clone` line, `git@` links, and links to the readme, issues or a branch.
- A link to a repository that does not exist is refused right away instead of leaving a broken port in the list.
- Adding a port that is already in the list opens it instead of making a second, emptier copy. A new one opens as soon as it is added.

### Native engine

- When a native game crashes, its reason is shown even if it arrives after the exit code.

## 0.1.32

### Play with friends
- Two choices instead of a page of tabs: Invite friends, or I have an invite. Each one leads through three steps and has one button at a time.
- Invite friends puts the online mod in by itself, opens the game and shows the invite to send. Pasting an invite checks it at once and gets what you are missing.
- FasterMP (once SixM) is back. It left GitHub on December 22, and DVR now takes it from its authors' own site. Every file is checked against the list they sign, with the same key as before.
- An online mod that can no longer be downloaded is not offered.
- If another online mod is on, DVR switches it off for the session and back on when you end it.

### Story and mods pages
- Progress has four parts: my saves, bring a story, separate stories and achievements.
- "We found your story" shows which port your story comes from and where it goes.
- Mods has four places: picked for you, installed, the library and Vice Mods VI. The library starts with the search and the mods.
- Mod pictures sit in a cut frame, and the Arabic translation has its own emblem.
- Install buttons have the Play button's shape and fill up while the mod downloads.
- Install what is missing, on the Runtime page, shows an empty slot for each missing part and fills it when the part is in.

### Home
- Best settings, Play with friends and Share settings are drawn tiles now: a dial, seats waiting for your friends, and a code being read.
- The DLSS 5 card is half as tall: its steps, one download button, and a drawing of how fine each resolution is.
- Graphics, Controls, Launch options and Activity are real buttons under Play.
- The update notice shows the port, both versions, and lets you update or read what is new right there. It no longer covers the side menu in Arabic and Persian.
- The update button on a port shows the new version, and the tool strip beside Play has the same shape as the rest.
- NVIDIA, AMD and Intel badges wear their own colour, with a warning sign when the port is not made for your card.
- Warm the shaders has a heat bar that fills with the real progress.
- The console picker shows how heavy each console is on the card, and everything on the page lines up.
- The port family shows each port's picture, how many players tried it and its frame rate.
- The side menu marks where you are clearly and shows which port has an update.

### Switches and sliders
- Every switch and check box has a new shape. A slider's blade sits exactly on its value, a small line marks the usual value, and a range with a minus side fills from zero.

## 0.1.31

### Ports update again
- Mandy 2.2.5 and other ports that ship a second engine beside their own could not be updated or installed: DVR took the wrong program and kept the old version. It now finds the right one, and an update keeps the program you already play with.
- A port whose page is gone or not answering is taken from its saved copy by itself, without a launcher update. Several removed ports can be installed again.
- Ports that many players have tried join the list by themselves.

### Native engines of Tequila and Mandy
- Tequila 1.0.0 and Mandy 2.2.5 can play with their own Direct3D 12 engine: choose Native (experimental) in the port's options. The first start prepares it once, which takes 20 minutes or more and about 11 GB of free space, with the progress on the Play button.
- If it cannot run, the stable engine plays instead and DVR says why. If it crashes, one click goes back. Saves and settings are the same for both.

### The same speed as each port's own launcher
- Ports installed from a release no longer stay at the game's own 30 fps cap. DVR sets 60 once, and your own choice stays.
- Vodka and Vodka Continued pick the output size from your screen when you chose none. Series X no longer draws 4K on a 1080p or 1440p screen.
- Tequila gets its processor profile, a limit for all frames shown, sharper shadows, trophies, and shader preparation that fits your memory.
- Whiskey starts with the values its own launcher uses for the installed version.
- Mandy's DLSS frame generation was missing one of NVIDIA's files, so turning it on inside the game fell back to another one. The file is part of the DLSS download now.
- Mandy's new 2.2.5 settings are listed.

### Faster starts
- While the launcher is open, DVR quietly reads the port's shader files and NVIDIA's cache of them into free memory, so the game does not wait for the drive or for Windows to check every file. It is a switch in Settings, Playing.
- A new switch, off by default, prepares a port's shaders right after an update instead of at your next Play.

### Best settings with three goals
- Best picture, Balanced or Best performance. Every change shows its old value, its new value and the reason, and you can untick any of them. Settings you picked by hand are marked as yours and stay. No goal turns frame generation off.
- A quick check says whether the goal suits your PC. After your next session DVR tells you whether it helped and by how much, with one click to put the old settings back.

### Sharing settings
- Codes are about 20 to 45 characters long instead of about 2,000. Old codes still work, but a new code needs this version.
- A settings picture shows your port, goal, card and main settings with a square code that DVR reads back, even after a chat app shrinks it.
- Paste a code, picture or file in one box. DVR shows each change, marks what is too much for your card, and can undo it.

### Welcome screen
- It no longer names a best port. It shows the ports many players tried on cards like yours, with their numbers. Reports about Vodka, Mandy and others now reach the right port.

### Fixes
- Vice Mods VI stuck on its sign-in screen: when Windows' password vault is full, DVR says so and can free it by deleting old Xbox app sign-in tokens. It asks first.
- Villain-FPS is now Villain-FPV and renamed its file, which stopped its updates. It updates again, the old file is set aside so the mod never loads twice, and your settings stay. Two mods whose authors deleted them are no longer offered.
- Ten security fixes: signed mod lists now cover the file itself, Windows' own tools are never started from a copy beside the launcher, and damaged or oversized downloads, stories and pages are refused.

## 0.1.30

### Stop closes the game
- Stop did nothing when the port had started itself again, which ports do when a save is loaded, or while a helper program was still open, and the launcher seemed stuck. It now follows the game to its new process, asks its window to close, and ends it if it does not answer.
- The game usually closes in about a second. If it takes longer, a "Close now" button ends it at once.
- With the SafeExit mod installed, Stop lets the game save first.

### Your progress is always copied
- DVR Launcher keeps a copy of your story every time the game saves while you play, once more when you press Stop, and once after the game has closed, whether it was closed with Alt+F4, crashed or was stopped.
- If the launcher itself was closed or the PC turned off while you were playing, the copy is made the next time it starts.
- The copies are in Progress, where any of them can be put back. The ones made while playing are thinned to one an hour, so they stay small.
- Only what the game has saved can be copied. What you did after its last save is not in the file yet.

### A new Play button
- The button has a new shape: cut corners, a coloured edge in your theme's colour, and a fill that crosses it when you point at it.
- While something is being prepared, the button itself fills up to the share that is done, and says what it is, how much is done and how much is left.
- While you play it becomes Stop the game. It asks for a second press before it closes the game, and goes back by itself after a few seconds.

### Move NVIDIA's shader cache of your ports
- NVIDIA's driver keeps its own copy of the shaders in one folder on the Windows drive, for every game together. It can take tens of gigabytes, and moving a port did not move it.
- "Move NVIDIA's cache" is in the menu of every installed port and in Settings, Folders. It shows how much NVIDIA keeps for each port and moves only the ports you pick to the drive you pick. Your other games are not touched, and nothing has to be prepared again.
- What the port saves later goes to the new drive too. Windows asks for your permission once.
- It can go back to NVIDIA's own folder at any time. If the move is stopped or the PC turns off half way, everything is still where it was.
- If that drive is not plugged in, the port still starts and NVIDIA saves on the Windows drive until it is back.
- A port needs to have been played or prepared once, because NVIDIA saves nothing before that.

## 0.1.29

### Choose where a port goes
- Before a port is installed, DVR Launcher asks which drive it goes on. Every drive is shown with its free space, whether it is an SSD or a hard disk, and which one suits best. Any other folder can be picked too, and installing several ports at once asks the same way.
- The port itself is small, but the shaders it prepares for your PC grow to about 20 GB, so they go to the drive you pick as well and stop filling the Windows drive.

### Move an installed port
- "Move to another drive" is in every port's menu. The program, its shaders and its older versions move together, your mods and settings keep working, and nothing has to be prepared again. Saves stay where they are.
- The old copy is removed only after every file has arrived and the new place is saved. If the drive fills up, the PC turns off or something goes wrong, everything is still where it was.
- Settings, Folders lists what each port takes and on which drive, with buttons to move it or clear its shaders and older versions.
- Changing the main folder or the shader folder in Settings now moves the files that are already there, with the progress shown.
- A port on a drive that is not plugged in says so instead of asking to be installed again.

## 0.1.28

### Mandy starts from DVR
- Mandy opens straight from DVR Launcher, without its own launcher in between. Its versions come from its new home, git.getmandy.ch, up to 2.2.0, and from its copy on GitHub if that page goes down.
- All of its settings are in DVR, about 150 of them, in the launcher's languages. The first time, DVR takes over the choices you made in Mandy's own launcher and leaves that launcher as it is.
- Preparing the shaders shows how far it is, and a crash is explained in plain words.
- Adding a port by its address no longer hangs at the start when the port brings its own launcher.
- On RTX 50 cards with NVIDIA drivers 616 to 620, Mandy no longer fills the PC's memory and freezes while it prepares the shaders or loads. NVIDIA's driver fails on two of its sun shadow files, so DVR leaves those two out and the port draws the shadows with the game's own programs. Driver 621.47 or newer uses them again.
- Its shader preparation uses all of the processor with the fast shader build on. Mandy starts that work at the lowest priority, which Windows keeps on the slow cores of processors that have two kinds.
- A line of advice that Mandy prints at its start is no longer read as a lost graphics device.

### Benchmark
- A new tab on LARP-family ports. The camera flies the same route every time, so two or three setups can be compared by average, 5% low and 1% low, and the result saved as a picture. It uses VIrage, downloaded on the first run. A run that closes before the camera takes off is started again by itself.

### Picture styles
- Seven ready looks for ports that support them, from clean and sharp to black and white, and your own colours are kept when you try one.

### PC checks
- The Windows page file and the free space are checked too, and what Windows allows is fixed with one button.
- The Graphics tab shows how frames are generated, and which MFG Unlocker or OptiScaler files are in use.

### Mods
- 18 more mods install with one click, and 12 joined the list.
- A mod's settings file that DVR made for it is kept when the mod is updated. It used to be deleted.

### New look
- The home page, the cards and the lists are redrawn: the scene fills the page, with larger titles and one accent colour.
- A Play bar stays at the bottom of every page, with the progress, the log and the stop button.

## 0.1.27

### VODKA's versions and updates are back
- VODKA's maker stopped the project on December 24 and took its page down, so DVR could no longer show its versions or offer an update. DVR now takes them from the community's kept copies. The last version is 0.9.2.
- DVR joins two kept copies into one list, so 39 versions of VODKA can be installed, from 0.4.3 to 0.9.2.

### A port whose page goes down keeps working
- When a port that left GitHub loses its new page too, DVR takes its versions and updates from the kept copy on GTA HUB by itself.

### Settings sets
- Save a port's settings under a name, such as one for quality and one for speed, and switch between them with one press from the port's page.
- What you changed and did not save is kept in its own copy before the switch, so nothing is lost.

### Versions side by side
- The last four versions of a port you installed stay on the PC, up to 2 GB. Going back to one takes one press and no download, even offline.

### Play once without mods
- After a crash, the game can be started once without its code mods. They come back by themselves when it closes.

### A mod's own settings
- The settings files of installed mods can be changed in the launcher. Only the value you change is touched, and the file as it was the first time is one press away.

### Achievements
- The Progress page shows the game's 54 achievements in your language, how far each one is and when it was unlocked. SumoNoir's Achievements mod counts them, and installs from the same place.

### Public servers
- Play with friends has a list of public servers, read from the online mods' own lists, with a search. DVR shows what is missing before you join.

### New port
- Vodka Continued, a community continuation of VODKA. Its maker tested it on one NVIDIA card only.

### Fixes
- A download that is cut carries on from where it stopped.
- The launcher's own update no longer has to finish in 30 seconds, so it works on slow connections.
- A port you just installed no longer disappears from the launcher when you open it without internet.
- Changing a port's version keeps the mods you put in its folder yourself, such as VISE with its plugins and scripts. They used to be deleted.
- Version names line up again in the update window in Arabic and Persian.
- An online mod whose page was taken down no longer shows an Install button that does nothing.
- The legal notice says plainly where ports that left GitHub come from.

This release is for Windows. The last macOS and Linux downloads are in 0.1.25.

## 0.1.26

### The Install button is back
- A port another launcher had installed, such as VODKA from its own launcher, showed neither Install nor Play once its files were moved or removed. It now shows Install again.
- When that port turns up in a new folder, DVR uses the new folder instead of holding on to the old one.
- VODKA's download count is read from its new home.

### Every version of a port can be chosen
- The versions list on a port's page showed only the newest 20 releases. It now shows all of them, so you can go back to any version its maker still publishes. VODKA has 28.
- The button that installs a version is always there, not only under the mouse, and the dates read right in Arabic and Persian.

### Ports that left GitHub keep getting updates
- LarpCity, larp-amd and VIctory Bogdy also left GitHub, so DVR could no longer install or update them. They now come from their makers' new homes, like VODKA, and an installed copy is offered the new versions.
- When a port moves again, DVR learns its new address by itself. It no longer takes a new DVR version.
- LarpCity was listed twice, once under each address. It is one entry now, unless you installed the second one.
- A port whose GitHub project was renamed gets its full list of releases again.
- A VODKA installed by its own launcher gets its updates in DVR. DVR read its version wrong, so it never saw that a newer one was out.
- When an install fails, the port's page says why. Before, it went back to the Install button without a word.
- When Windows' antivirus removes a port's file during the download, DVR says so in plain words.
- 13 ports that are gone from GitHub but kept on another site were marked as removed. DVR takes them from there again.

### Fixes
- On AMD cards, VIctory Bogdy was installed as a bare program without the files it needs. DVR now takes the whole package and puts it back together when its maker publishes it in parts.
- A program you added by hand whose file is gone says there is no program to run, instead of leaving the button's place empty.

This release is for Windows. The last macOS and Linux downloads are in 0.1.25.

## 0.1.25

### VODKA comes from its new home
- VODKA's versions, installs and updates now come from git.gtahub.st/skuza/vodka, where its maker publishes them, and the port's page and source links open there. VODKA 0.9.2 is offered to everyone on an older version.
- An installed VODKA stays as it is: same folder, settings, saves and mods. Nothing has to be installed again.
- Each VODKA download is checked against the SHA-256 list its maker publishes with the release.
- A limit GitHub puts on this network no longer holds back VODKA's updates.

## 0.1.24

### The bell tells you about your mods too
- The bell lists updates for the mods you installed, next to the port updates: the mod's name, the version you have, the new one and the port it is on, with an Update button. Mods from DVR's list, from the mod library and DVR's own Arabic translation are all covered.
- DVR looks for them by itself in the background, shortly after it starts and then every few hours, never while a game runs. Each new version is announced once.
- Whoever installed the Arabic translation from DVR now gets its new versions. Before, the update button never showed.
- When a port's maker puts out a test version, the bell shows it apart from finished updates. It is installed only if you choose it.

### Port updates that did not arrive
- Test versions follow each other: 0.9.0-rc.2 now updates to rc.3, rc.4 and then to the finished 0.9.0. Before, DVR saw them as the same version.
- An older version is never offered as an update.
- DVR takes the right file when a release holds several programs. The latest VODKA and vodka-rdna test versions also ship other tools, and DVR took those instead of the port. A PC that already has the wrong file gets an update that puts the port back.
- vodka-rdna starts its standard program when the download holds one for every processor and one for Zen 5 only.
- A known update stays in the list when GitHub cannot be reached or limits this network.
- When another program holds the port's files for a moment, such as an antivirus, DVR waits and tries again, and then says what is in the way. It no longer tells you to close a game that is not running.
- An update that stops halfway puts the old files back, so a port is never left with files from two versions.

### Starting a port
- When a port stops with a problem, Home shows the real reason, not only a general sentence.
- DVR remembers which files came with a port. When some are missing at a failed start, it names them, says that an antivirus often removes them, and installs the port again with one button.
- A port whose program is set to run as administrator starts without that. Windows drops DVR's settings on an administrator start, so saves looked lost and options did nothing.

### Best settings and performance
- A session that stuttered with the card's memory full lowers the texture detail for the next start, also when the frame rate never fell apart. When the textures are already at their lowest, the upscaler goes one step down.
- Best settings no longer raises textures or upscaler quality on a card whose memory was nearly full.
- What you change inside the game counts as your own choice, and DVR's automatic steps leave it alone.
- The advice after a weak session never suggests turning frame generation off, and it names the exact settings its button changes.
- Real frames under a frame rate cap are counted from the frame rate the game reached, and time in menus no longer lifts a session's average.
- Frame generation is judged only when the card's load is known. VODKA does not report it, and the 2x suggestion went missing there.
- Tequila picks its own number of render threads instead of a fixed 8. VODKA's rain fix and Tequila's weather fix follow the port's own default until you choose, and turning one off now really turns it off.
- Series S or Series X at start follows the same measured choice that Best settings shows.
- Performance reports, for players who turned sharing on, reach the DVR team. The server refused every report from a port installed from a zip.

## 0.1.23

### Fixes
- A game folder left in Launch options no longer stops the port. VODKA 0.8.1 takes only the game's program after `run`, so a second path made it end at once with exit code 2. DVR already gives the port the game, so it now leaves such a path out and says so in the log.
- My PC reads the processor, memory, Windows version, screen, motherboard, drives and graphics driver straight from Windows. On many PCs the old reading through a PowerShell script was blocked or too slow, and everything but the graphics card showed as not read yet, which also left Best settings guessing. The script now only fills in what Windows itself does not say.
- VODKA and Tequila keep their own core placement on the first start after an update, so the game's threads stay on the faster cores. They already build pipelines on every core during the menu hold; other larp builds still get every core for that first build.
- NVIDIA's DLSS and Streamline files and Microsoft's runtime installers are checked with Windows' own signature check. The old check ran through PowerShell, so on PCs where it was blocked the files were refused and the game fell back to FSR.
- Two switches the port does not read, FSR auto exposure and smooth shader loading, are no longer passed to VODKA. They changed the port's warm-up identity for nothing.
- VODKA's render threads setting offers what VODKA accepts (Auto, 5 to 8), and an older value outside that is brought into range.
- Arabic pack `arabic-2`: distance units such as «قدم» no longer lose a letter next to a three-digit number, and «ليونيدا» stays joined on the map.

## 0.1.22

### Fixes
- Share settings copies a setup exactly. A code now carries every game setting, also the ones left on the game's default, so a setting the friend never touched goes back to the default on the other PC instead of keeping that PC's own value. Codes made by older versions still open the same way.
- A setting set to a value outside DVR's list, such as an ultrawide resolution typed into the game's settings file or a number picked in Vodka's own launcher, is no longer left out of the code. On the other PC it applies when that port offers the value, and is listed as skipped with the reason when it does not.

## 0.1.21

### Fixes
- A port built from its own source code, such as the VODKA that Americas Launcher builds in its sources folder, starts again. DVR used to give it a data folder inside that source folder, which VODKA refuses (it ended at once with exit code 1). DVR now uses the folder the port picks itself when it runs on its own (`%LOCALAPPDATA%\larp\data`), so saves stay where they would be without DVR, and a cache folder inside a source tree is no longer passed on.

## 0.1.20

### Full Arabic translation (18+) in Mods
- A new card at the top of Mods › Arabic, above Enma World's translation: «تعريب كامل +18», a complete Arabic translation of the game for adults, literal and uncensored, with the game's swearing, sexual and racist language exactly as it is. Players who want a clean translation install Enma World's, right below it.
- It covers the menus, subtitles, missions, phone, help and the people on the street: more than 443,000 Arabic lines in Saudi dialect, and lines said to Lucia or any woman are in the feminine.
- It installs as a mod in the port's mods folder (dvr_arabic) and leaves the game's files alone. DVR downloads it from this repository's arabic releases and checks every file against the sha256 GitHub gives.
- Only one Arabic translation can be on: turning ours on while Enma World's is in the game's files shows a warning with a button that removes Enma's first, and installing Enma's turns ours off.
- Settings: on and off, subtitles, right-aligned text (off by default, so menus keep the game's own layout next to their icons), menu names, the Arabic font, and the subtitle line size from 20 to 60 (25 by default, so the game never rewraps a long subtitle). Nothing changes while the game runs.
- The texts are in all 13 languages.

### DVR Cars: a swapped car by its name in the game
- After Czft converts a car, DVR finds it in mods\carloader by itself and asks for its name, and the page it came from if the player likes. The name is kept as typed, in DVR's own data for each port. A car whose files change afterwards is asked for again, and bringing a car back forgets its name.
- DVR Cars, a small Lua mod of DVR's own, goes beside ViceMenu in every mods folder the port reads. In the game, ViceMenu › Lua mods › DVR Cars lists every swapped car by its name, and picking one puts it in front of the player with the player at the wheel. DVR writes the mod and its list itself and keeps them up to date, never while the game runs. When ViceHook or ViceMenu is missing, the Czft card says so and installs it.
- A name with letters ViceMenu cannot draw (it draws the scripts of its 13 languages) gets a name in English letters for the menu, asked for in the same box; left empty, the menu shows the game car's name. An English names switch on the mod's settings page shows those for every car.
- The Czft card has five short numbered steps: where to get a car, which file to take, what to pick in Czft, naming it, and where it is in the game, with a warning that every copy of the replaced car on the streets takes its look.
- Play with friends and Share settings carry the host's cars: the game car each one replaces, its name and its page, never a file. Before joining, the friend's DVR compares them with its own and lists the missing ones with Get it ready (it opens the page and Czft, says which car to pick so it matches, and fills in the name when the car shows up) and Skip. The list rides beside the invite as its own short block, so an older DVR still reads the invite.
- Pages open only in the browser, and only http and https links are kept or opened.
- The texts are in all 13 languages.

### Car mods in one click
- The Mods page has a Cars tab: ViceHook's own Garage, Persistent Cars, Vehicle Care, All Vehicle Unlock & Register, Real Garages VI, VI-Stance, Driving Overhaul, Villain-FPS, gta6-wheel and Wheel Bridge. SafeExit joins the Tools tab and Leonida Map Tracker the Story tab. None of them adds a real car brand: they keep, tune and drive the game's own cars.
- Each one installs with Install on this port, from its author's latest release, read file by file from the release itself: where its files go on each port, what it needs first (ViceHook, VISE, and phone-kit for Real Garages VI, all installed before it and at the version it asks for), and which of the player's files an update keeps (the garage list, kept cars, settings, map progress, wheel calibration). A mod is offered only on the ports its author names.
- VI-Stance publishes only alpha releases, so a recipe can now take a mod's newest published release, pre-releases included, for its install and its update check; every other mod still takes the latest stable one.
- Off now works for Lua mods and phone-kit apps too: a ViceMenu Lua mod is turned off by setting its main.lua aside, and a phone app by setting its app.json aside, so ViceMenu and the phone leave them out until they are turned on again.
- Not added: Real Car Logos (real brands, ripped models), Two-Car Garages (its installer changes the saves), AllGarages99 (no source) and the mods that ship only a setup program.
- The texts are in all 13 languages.

### Car models swapped in with Czft, and a 146-car pack through Vice Mods VI
- Czft is on the Cars tab and installs in one click: DVR takes Czft-v….zip from its author's latest GitHub release, checks it against the SHA-256 GitHub keeps for it, unpacks it in DVR's own tools folder and opens Czft.exe; nothing of Czft is changed. Opening it from DVR points it at the game folder (when it has none) and at the chosen port.
- Install a mod yourself knows a car model: a glb, gltf or obj file, a GTA V yft (with its ytd beside it for the pictures), an open dlc.rpf, or a folder or .zip holding them is not installed as a mod. DVR lists the models it found and opens the chosen one in Czft, ready to convert; without Czft it offers to install it first and then opens the file. fbx and blend files are named to be exported as glb first.
- The Czft card lists the cars swapped on this port from mods\carloader, and Bring back the original car moves that car's zft and ctex files to a backup folder in DVR's data, never while the game runs. Cars Czft wrote inside the game's own levels.rpf are named, with how to undo that in Czft itself.
- The card warns to leave Czft's "inside the game's own files" off, since it writes into levels.rpf, and says what to press when Windows stops the unsigned program the first time.
- Ultimate Vehicle Pack (146 cars, alpha, 3.5 GB) has a card that opens it in Vice Mods VI, installing Vice Mods VI first when it is missing. It downloads only there, and it is not tested with DVR's ports.
- The texts are in all 13 languages.

### Stories: co-op without touching your own story
- The Progress page has a Stories card next to My story: make a co-op story from a copy of My story, a fresh one, a copy of another story, or a friend's. Rename, copy, share and delete each one; a deleted story waits in DVR's deleted saves folder.
- Play this story puts the chosen story in the port's save folder for one session with DVR's crash-safe swap and a copy of My story kept aside, then keeps the story's progress and puts My story back when the game closes. If DVR or the game stops mid-session, the next Play or DVR start finishes the job, waiting while the game still runs. Game options stay with the player, and each story keeps its own backups apart from My story's.
- With an online or co-op mod on (SixM, Kerosene Multi, Vice Link, 4 Players Co-op, TwinPort, Friendzone and any online mod in the catalog), Play first asks which story to use and picks the last played co-op story or a new copy of My story. My story stays one click away, and so do the usual save choices. Without such a mod Play works as before, and a separate story plays from its Play button on the Stories card. The dialog says plainly that each game runs its own copy of the story and that a mission counts for whoever finishes it in their own game; with Vice Link on, it also says where to pick Jason or Lucia in the game. The Stories card and the Play together guide say that only a start from DVR's Play keeps My story safe, since mods started from their own launchers skip it.
- Back up now copies My story at once and keeps the copy longer than the automatic ones.

### Share a story with a friend
- Share with a friend saves any story, My story included, as a .dvrstory file: the save slots, their names and dates, a checksum for every file and for the whole list, the port family, the port and its build, and the game build.
- Adding a friend's story shows the name, port, builds, slots and size first, and always makes a new story; nothing you have is replaced. Files from another game build, damaged or changed files, unsafe paths and files from a newer DVR are refused with a plain reason.

### Vice Link in one click
- Vice Link installs, updates, switches off, rolls back and uninstalls from its card. DVR checks the release's SHA256SUMS.txt against Vice Link's own Ed25519 signing key and the download against that list, copies the release's whole mods folder the way its guide does (so new or renamed files come along with no DVR update, even inside a top folder), keeps mp.ini, account.dat and the rest of the player's files, and sets aside the old GotTwoApplesMP.dll and copies LarpCity would load twice. A Play together guide on the Online tab walks through hosting and joining a co-op story.
- The 4 Players Co-op card now says its 2.0.0 needs VODKA 0.7.3 and LarpCity 1.2.4 needs its 1.1.0, in all 13 languages.

### Share settings with a friend
- A Share settings button on every port's page makes a short code to paste in a chat, or a .dvrsettings file. Presets pick settings only, mods only, both, or everything with ReShade, and any part or installed mod can be left out. The code holds the port, DVR's version and the card maker and memory size, never names, folders or PC details. Mods travel as names and versions, never as files.
- Use a friend's: paste the code or open the file to see every change from and to, the friend's mods with their pictures and whether they are installed here, and a note when the code came from another port family or another card. Tick what to take; Apply selected changes those settings and installs the picked mods in order with DVR's one-click install.
- Codes are checked before anything is shown: size, version, only settings this port has and only values each setting offers; anything else is listed as skipped. Nothing that unlocks paid content, no switches as text, no paths or links can come in, and nothing changes while the game runs.
- Before every import DVR saves the player's own setup. My saved setups lists them with Restore, which puts back the settings, ReShade and each mod's on or off, removes the mods that import added and offers to put back mods it replaced. A setup can also be saved by hand and shared as a code, and Undo puts back everything Best settings and imports changed.

### Play with friends
- A Play with friends button on every port's page. Pick what you want: story together, servers and free roam, or a quick lobby, and DVR picks the online mod for it from the ones this port can run, preferring mods that need no router change and join by themselves: Vice Link for the story, FasterMP (SixM) for servers, Kerosene Multi for a lobby, with AmericasM, VI:MP and ReVIvedMP as further choices. Each mod is one entry in a table: how it hosts, its join details, its version rule, whether it does story co-op, and whether DVR can make the join automatic.
- Host a session: for FasterMP, DVR fetches the server that matches your SixM protocol from its release, checks its SHA-256, starts it private in the background with no window and reads its invite code, then stops it when your game closes or you end the session. For Vice Link and Kerosene Multi DVR reads the tunnel link or lobby code from the mod's own log or status file while the game runs.
- One invite for every mod: a short DVRJ1 code with the mod, its version or protocol, the join details, the game build, the port family and the host's mods by name and version. Every field is checked: addresses and ports, 64-hex fingerprints, known mods only, a size limit and a checksum; it never carries a file, a path or a download link. Paste it under Join a friend; a plain SixM code, a sixm:// link, a Vice Link tunnel link or a lobby code works too.
- Ready check before joining: the game build, the mod and its version or protocol, and the host's other mods, in plain words. Get everything ready installs or updates what is missing from DVR's own catalog after you see the list, then Play and join starts the game with the join set up: SixM's launch-join file and its switch for that game only, the lobby code in Kerosene Multi's settings (put back after the session), AmericasM's server variables, or the one step to paste in the game, with a copy button.
- One online mod per session: the other installed online mods are switched off for the session and back on after it, recorded on disk so a crash or a closed DVR still puts them back, and if a mod's files vanished during the session DVR restores them from its own copy and says so.
- Discord: an open session shows under DVR's own Discord app with the party size and a join secret, so friends can join from your profile; Ask to Join requests show in DVR with Accept and Decline, and DVR registers itself so Discord can start it for a join. The code always works without Discord.
- Known-good pair: when an online game worked, DVR keeps the port version and online mod version for that port. If online fails after an update, it offers to start online with the pair that worked, using the kept port build and the mod's rollback, and goes back to the newest for normal play afterwards.

### Vice Mods VI's mods in the library
- All 118 of Vice Mods VI's mods join the mod library with their pictures, author, version, size, downloads and rating; a mod listed in several places shows once.
- 98 of them install in one click from the author's own release, without a Vice Mods VI sign-in. The rest open in Vice Mods VI through its own install link, and DVR installs the app first when it is missing. DVR never downloads Vice Mods VI's own package files.
- Vice Mods VI's tab says in plain words why its sign-in stays on the sign-in screen when Windows refuses to save it, and DVR starts the app from its own folder.

### Fast start for the shaders
- Vodka and the larp ports rebuilt every shader the game had ever made (about 83,000) at each start, which took 2 to 7 minutes. Fast start loads only the shaders used in play (about 2,900) plus compute, bake and cull, so the game opens in seconds; a place never visited may stutter once while its shaders are made.
- It turns on by itself once the list of shaders used in play holds steady for 3 starts, and is a switch in Port options for anyone who wants it on or off; the player's own choice always wins. The session report says how many frames waited for a new shader.

### Installed tab
- The Mods page opens on an Installed tab: every mod installed on the port in one place, with on/off, update, rollback, remove, the mod's page and which key opens which menu.

### Install a mod yourself
- A mod that is not in DVR's library installs from the Installed and Mod library tabs: drop its files, its folder or its .zip on the window, pick them with Choose files or Choose a folder, or paste its GitHub link. DVR works out what it is from the files themselves: .asi and .dll mods, VISE scripts and plugins, Kerosene add-ons, ReShade colour presets (.ini with Techniques) and shaders, ReShade add-ons, and archives laid out with mods/, plugins/, scripts/ or a single file. Something it does not know is shown as it is, its file list and the text of a readable file, and nothing is installed.
- Before anything is written a review lists every file with where it goes, its size and its SHA-256, the files it replaces (a copy of each is kept and put back on remove, with the owning mod named), what was left out and what it needs first. Install or Cancel.
- Programs, installers and scripts (.exe, .msi, .bat, .cmd, .ps1, .vbs, .scr and the like) are never placed and the review says why. A path that leaves the mod (.., an absolute path or a drive), a symbolic link or junction in a folder, and a link inside a .zip stop the whole install. DVR copies files only and runs nothing from them; the files are read into DVR's own folder first, so what is installed is what was reviewed.
- From GitHub DVR takes the latest stable release, picks the file made for the port, checks it against the author's SHA256SUMS list when there is one, and says plainly when there is none or when only GitHub's own SHA-256 could be checked. A repository with no release is refused with a plain reason.
- An option scans the files with Microsoft Defender (MpCmdRun -Scan -ScanType 3 -File) before installing; a threat stops the install, and when Defender cannot scan the review says so. No protection is turned off or changed.
- Mods installed this way join DVR's own list under Mods you installed yourself on the Installed tab, with on/off, remove and going back to the previous version; one from GitHub updates from the same link, again through the review.
- The texts are in all 13 languages.

### A page for every mod
- Clicking any card in the library opens the mod's page: pictures, description, version, size, dates, game build, type, license, tags, author, the latest changes and the install button. Text from a mod's page is cleaned before it is shown, links open in the browser, and 18+ mods stay behind the 18+ gate.

### What a mod needs is installed with it
- DVR works out what a mod needs from its files, its description and Vice Mods VI's list, and installs that first, in order: an addon for Kerosene installs Kerosene, VISE scripts install VISE.
- On Vodka and the larp ports, which load their mods folder themselves, a mod's extra loader file is no longer installed, so two mods no longer fight over xinput1_4.dll. ViceHook is kept once, newest first. Where a port really needs a loader file another mod owns, DVR names that mod and can replace it with a backup.
- Menus no longer share a key: ViceMenu moves off F4 where Kerosene uses it, and each port shows which key opens which menu.

### Which mod drops my frames
- After every session DVR reads the port's frame lines from the whole session, keeps only the open world (menus and loading screens are left out) and saves the time, port version, a fingerprint of the game settings and DVR's switches, the mods that were on with their versions, and the plain files in the mods folder with their size and checksum. The home screen shows a short result line, and Sessions lists every session with its numbers.
- A session counts once it has about 2 minutes in the open world. It is compared with the last good session on the same port version and settings; when the frame rate falls more than 15%, a card names the mods added, updated or switched on since then, or says plainly that no mod changed and the cause may be outside the game, a driver, the area or a mod's own menu.
- A drop inside one session is found with its start, for example 24.6 fps for the first minutes and 17.7 after, and the card says that an option changed in a mod's own menu (WorldSmith, for example) is the likely cause, because DVR cannot see it.
- Test it finds the mod over the next sessions, never during one: before Play DVR switches half of the suspects off through the mod engine, or parks plain files it does not manage in a folder beside mods with the move written down first, asks for about 3 minutes in the open world without mod menus, narrows down, names the mod and puts everything back. The player picks whether to keep it off. The step shows before every Play, Stop the test puts everything back, and after a crash DVR finishes the job at the next Play or start.
- The session summary counts the frames that waited for a new shader over the whole session; the count read only the newest lines before and missed colored log lines.

### What lowered your frames
- After every session the port page shows a card under the session line that says in plain words what lowered the frames or made them stutter, most important first, each with its fix. It reads the session's numbers (median fps, 1% low, card memory peak, frames that waited for a new shader), the game's settings and what the game wrote about its card memory (vram-observed.json, only when written during that session), and the card's memory size.
- It finds frame generation with a low cap (the real frames are the cap divided by the multiplier, so 3x with a 60 cap draws only 20 real frames; under 40 the picture stutters and lags), a full card memory or a game that went over its share many times, Frame Warp with frame generation and few real frames, Neural Rendering on a card with 8 GB or less, settings changed during the session, and shader waits. When none of these shows, it says plainly that the numbers show no clear cause.
- Nothing changes by itself and nothing is locked. Each fix has an optional Apply the fix button that changes the game's settings for the next start only, never while the game runs, through the same path as the settings page, and Undo puts back each value the player has not changed since. Frame generation goes to 2x with a 120 cap when the port offers that cap, otherwise off. In all 13 languages.

### The start of a session stays in the log
- DVR's log of a job keeps the first 400 lines of the session (preload, mods loading and the start of play) with the newest lines, and marks how many lines were left out between them. Paging in the Activity tab, copy and export keep the same line numbers.

### DLSS 5 in one click
- Neural Rendering (DLSS 5) on Vodka and the ports that read it gets a Get DLSS 5 button under the setting, with the download size. DVR reads only the end of the 745 MB dlss-unlocked release, finds the one file the card needs in the archive's list (ZIP64 too) and downloads just that file over HTTP ranges, about 183 MB; when GitHub's server does not send ranges it downloads the whole archive, checks its SHA-256 and takes the file from it. The file is checked against its pinned SHA-256 before it is put in place, written beside its folder first and renamed, and Stop ends the download with nothing kept.
- RTX 50 cards get NVIDIA's signed nvngx_dlssnr.dll, placed in the DLSS folder the port is started with. RTX 20, 30 and 40 cards get the unsigned openNR 310.9.16 file in its own dlss-nr-compat folder beside the program, never in a folder where NVIDIA's files are looked for, and only with NVIDIA driver 610.88 or newer; an older driver is named with its version. Other cards, Proton and Wine see why DLSS 5 is not available instead of a hidden switch. Folders reached through a link or junction, network drives and one folder for both files are refused with the folder named, as Vodka refuses them. The setting stays the player's: DVR never turns DLSS 5 on, and the page shows the installed version and a Remove button.
- The files and pins come from Vodka's runtime list (skuza-oss/vodka), the archive from ShyVortex/dlss-unlocked and the RTX 20 to 40 file from clshortfuse/openNR. New text in all 13 languages.

### ViceHook and VISE's menu
- With VISE's menu and ViceHook both installed, opening VISE's menu with Insert also reloaded every plugin. DVR moves ViceHook's reload key to Pause in ViceHook.ini when Insert is DVR's automatic choice, keeps a key the player set by hand, and shows the reload key in the menu keys list.

### VODKA 0.8
- Console mode has a third choice, PS5 Pro, next to Series S and Series X, as VODKA 0.8 has it: Series X plus 47 detail settings in the game's settings.ini (ray-traced shadows, high lighting, shadows and water, ultra vehicle textures), with Ray Reconstruction and Reflex Boost on NVIDIA cards. DVR shows PS5 Pro only when DVR set it and most of those settings still match, so a player who chose high settings in the game's own menu is never shown Pro, and leaving it puts back to default only the settings that still have the Pro value, so a value the player changed stays. Builds that read the older setting names get them updated in place. Choosing PS5 Pro before the game's first start says why and leaves the console as it was. A card with less than 16 GB gets a warning, never a lock, and nothing changes while the game runs.
- The frame rate cap offers 120 and the sharpener offers NVIDIA NIS, as VODKA 0.8 does.
- VODKA 0.8 keeps prepared pipelines per console, so the shader warm-up now gives the build the same console Play uses when the build asks for it.

### DLSS 5 on the port page
- A DLSS 5 card on the page of every port that can use it: what it does in one line, then the two steps in order, Get its file (with the size, progress and Remove) and a switch to turn it on, which stays off until the file is there and says to close the game first while it runs. Before, the file button sat under the Neural Rendering setting in the Graphics tab. In all 13 languages.
- The DLSS 5 card now says in plain words what it is, what it needs (an RTX card, NVIDIA driver 610.88 or newer, upscaling on), each checked against this PC, and what it costs: fewer frames and more card memory, enough to fill an 8 GB card. Four steps follow: get the file, turn it on, pick its resolution (100%, 75%, 50% or 25%, each with what it trades), and where the game shows it (F10, Upscaling, Neural Rendering). The switch and the resolution are locked while the game runs.
- After every game DVR reads the port's DLSS 5 lines and the card says whether it really worked, at which resolution and whether full card memory paused it, or why it did not: the driver did not offer it, an old driver, a missing or wrong file, a linked folder, upscaling off, memory, frame generation with MFG Unlocker, or a game that ended suddenly. On RTX 50 cards Vodka 0.8.1 gets no DLSS 5 from current NVIDIA drivers (its log says NGX did not offer DLSS 5) even with NVIDIA's signed file in the folder it searches, so the card says the port needs a newer version and that nothing is wrong on the PC. A result from an older port version, or one whose cause was fixed since, says so. In all 13 languages.

### Whiskey 0.7
- Whiskey's DLSS 5 (Neural Rendering) and its resolution show in Whiskey's settings in DVR and reach the game when DVR starts it, as Whiskey's own launcher does; the AMD edition never gets them. A Frame Warp edge pad set in Whiskey's launcher reaches the game too.

### Pages and logs
- The port page no longer fills the window with its picture, so the Graphics, Controls, Launch and Build log tabs show sooner, and shortcuts under the port's numbers jump straight to each of them. The Build log button on the job card opens the port and scrolls to its log.
- After a session DVR read its own explanation lines as if the game had written them, so a game that never started could also be told that NVIDIA's shader heap or the graphics driver failed. DVR now leaves its own lines out when it reads the game's output.
- When a game file cannot be read as a program, the finding names the file to copy again from the player's own copy of the game.

### Downloads you can follow
- Every download shows the real progress: the file's name, how much of it is in, the share done, the speed and the time left, worked out from the bytes that arrive each second. Mods, port releases, single files and NVIDIA's and the graphics card's files all report this way, and the mods page asks for it more often while something downloads.
- A mod download that stalls no longer waits for hours: it gives up on a silent connection after a minute and carries on from the last byte it got, up to five times, checks that the server continued from that byte, and starts over only when the server cannot continue a download. A download that ends short is reported instead of being kept.

### Missing game files said plainly
- When the chosen folder lacks game files, the finding lists each missing file by name. When the game's own files are not next to its program, or a file cannot be read as a program, the finding names the file, says to copy it from the player's own copy of the game, and otherwise to download the game again from where they got it: DVR does not download game files. In all 13 languages.

### Mods
- A mod another tool put in (Kerosene, Whiskey's add-ons, VIper or a copy by hand) can now be removed from its card: DVR removes its program files, Whiskey's add-on folder with its record, and keeps the mod's settings folders, as it does for its own installs. Mods listed under Managed by another tool get a remove button too, for the listed file or folder only. Both ask for a second press first, every time. A file that DVR installed for another port sharing the same mods folder is never removed this way, and restoring a saved setup leaves mods another tool installed alone.
- VI-Emotes, the emote wheel with 129 dances and their music, has its card in the Story tab with text in all 13 languages. Its recipe takes the full v1.2.1 release, skips the hotfix and update packages, and keeps vi-emotes-pose.ini and the player's emote settings across updates.

### Fixes
- The shader warm-up now runs DVR's Arabic copy of the port when the Arabic translation is on the game, like Play does. Before, a warm-up after a port update ran the plain port, which does not know the translated game's program, and stopped at once.
- When a port stops because it does not know the copy of the game's program (a translation or another tool changed it), DVR says so in plain words and what to do, in all 13 languages, instead of saying it does not know the error.

## 0.1.18

### Settings each port actually reads
- Best settings for my PC and the game's settings page offer only the settings the port's own program reads, under their new or their old names, so no option does nothing on a port that does not have it.
- Vodka's newer picture options are shown for every port whose program reads them: DLSS 5 Neural Rendering and its resolution, Reflex 2 Frame Warp and its reach, Ray Reconstruction, the DLSS sharpener, first-person field of view, the aim vignette, dark screen edges, heat haze, sync interval, the performance overlay's size, HDR brightness, peak and black level, the rain fix and performance alerts.
- A port installed from its release beside an older copy of its source still gets every setting its installed program reads.

### Shaders
- The shader warm-up works on every larp build that holds its first screen until the pipelines are made, not only on Vodka.
- The warm-up places a port's D3D12 Agility SDK files before it starts, as Play already did. Without them Vodka 0.7.5's warm-up stopped with 0x887E0003.

### Problems explained on the game page
- When a warm-up, a game or an install fails, the game page says what went wrong in plain words, with one button: install the missing files, open the driver page, or fix it. It covers missing D3D12 files, an old driver, the graphics card resetting, memory running out, missing game files, a damaged shader cache, folder permissions, NVIDIA's shader heap and the port's own crashes.

### Every mod in one click
- Every library card installs from the mod's own release with one click: about 330 mods. DVR reads the release and its file list first, shows where each file goes, installs what the mod needs first (VISE, ViceHook and others), and shows progress, even for releases of several hundred MB.
- Mods with their own installer (truekeys, dlss-unlocked, the Arabic patch's script) run it in their own window, and Remove calls the mod's own uninstall where it has one.
- DVR checks for newer releases when Mods or the Library opens, shows the release notes, keeps the previous version so Rollback can bring it back, and turns any installed mod on or off in each port's own way, including Tequila's `mods\disabled\`.
- VISE installs the runner on LarpCity and Vodka (before, it picked the developer SDK and failed). New one-click mods include ViceHook, VI-Emotes, VIper, ScriptHook VI, Menyoo, VI-Ultrawide and truekeys. WorldSmith installs its `.asi` on Vodka.
- Mods whose GitHub repository was taken down are marked as taken down, mods that rebuild a port's own program say why a launcher cannot install them, and a paid-edition unlocker was removed from the library.
- The Arabic translation's card says to pick «العربية» in the game's settings.

### Best settings for each graphics card
- Radeon cards get Series S, the ports' own default: Series X hung RX 9000 cards that ran on Series S.
- Best settings reads the card load DVR measured in the last session: when the card was 85% busy or more, it keeps Series S and does not raise the resolution or the upscaler's quality, so a card already at its limit is not pushed into frame drops.
- Best settings no longer proposes frame generation on Radeon, where the ports' makers say to start with it off, and never turns it off by itself. Radeon cards get FSR Quality at most, and 1440p only from 15 GB.
- DVR no longer locks the frame rate: the game's F10 menu sets it. Where the game's settings have no frame-rate cap, Play writes 60 there once.
- Whiskey's table no longer writes the frame cap and matches Whiskey 0.6.6. MFG Unlocker is passed only with NVIDIA Streamline.
- On cards with 12 GB or more, Whiskey's kept-texture cache is left to the port, which takes up to 512 MB there, instead of a fixed 256 MB: a 16 GB card using 6.5 GB dropped textures and loaded 70% of them again within a minute.

### Play mode (Windows)
- Only while the game is in front, background programs give it room: a little lower priority and memory. The moment you switch to another program everything is back to normal, and play mode comes back with the game. The game itself runs one step below normal for as long as it runs, in front or not: a game that keeps every core busy still gets the whole processor whenever nothing else needs it, and sound, voice chat and other programs get their small share the moment they ask, so they never crackle. Any program playing sound, like music in a browser, and audio, voice chat, streaming, music, controller, overlay and system programs are never touched. A switch in Settings turns it off.

### From Americas Launcher's update
- Fix road loading in Port options (six DirectStorage loaders, LARP_DSTORAGE_WORKERS=6), for every port that reads it, also beside a port's own launcher settings.
- NVIDIA Reflex 2 Frame Warp 310.7 in Runtime, from Vodka's own runtimes, checked by its SHA-256 and passed to the port.
- Best settings for my PC also gets the files your card needs: DLSS, Ray Reconstruction, Frame Warp, FSR and XeSS on RTX cards (and the INT8 accelerator on RTX 20 and 30), FSR and XeSS on other cards. Play gets the small ones a port lacks by itself: Frame Warp on RTX cards, FSR on other cards.

### ReShade
- ReShade's looks work. DVR installs ReShade's Standard effects with every look and effect package: before, the Sharp, Vivid and Cinematic looks failed to compile because SweetFX needs ReShade.fxh.
- Repair ReShade appears when ReShade's basic files are missing or effects failed in the last game, and names them.
- Seven sliders (sharpness, vibrance, contrast, brightness, saturation, dark corners, film grain) make a Custom look from the one you have, on the Mods page and on the Graphics tab.
- Performance mode is on for new installs and has its own switch, and the in-game keys are explained.

### NVIDIA
- Best settings for my PC sets NVIDIA's shader cache size to Unlimited in the port's own driver profile, not for your other games.

### Look
- Port pictures fill their small tiles without the inner frame.

## 0.1.17

### Best settings on Whiskey
- Best settings for my PC on Whiskey now applies Whiskey's own Recommended for My PC profile, worked out from your card, memory and processor the same way Whiskey's launcher does: console, resolution, frame rate cap, upscaler and its scale, DLSS preset, sharpening, frame generation and its generator and backend, Reflex, textures, motion blur and all of Whiskey's hardware tuning. Before, DVR applied the table it uses for other ports, which left Whiskey with lower textures, no frame rate cap and a frame generator Whiskey's own switches then replaced.
- Two differences from Whiskey's profile: frame generation is never turned off, and shader preparation threads stay on Auto on PCs with more than 13 GB of memory, which prepares the first start's shaders about twice as fast as Whiskey's 6.
- Most beautiful keeps its own picture choices on Whiskey, with Whiskey's hardware tuning.

## 0.1.16

### Faster shader building
- On processors with performance and efficiency cores, larp builds the game's pipelines on the efficiency cores only. The first start of a new build now lets it use every processor until the pipelines are made (LARP_CORES=free): on the test PC the building went from under 3 busy cores of 20 to 10 to 11. Later starts keep the faster cores for the game.
- Whiskey's shader preparation threads are passed the way that does not reset the shader cache, so changing them no longer makes the game build every pipeline again.
- Best settings leaves Whiskey's shader preparation threads on Auto on PCs with more than 13 GB of memory: larp then picks them by the processor and memory (12 on a 20-thread PC with 32 GB, where Whiskey's own rule picks 6).

### Frame generation
- Best settings for my PC never turns frame generation off any more: not after a session whose frame rate fell, not when the card is busy, and not when the frame rate is already near the screen's refresh rate. It still proposes turning it on where it helps.

### Requirements
- Build tools (Git, Rust, C++) are marked essential: DVR builds and updates source ports with them.

### Whiskey 0.6.3
- Whiskey 0.6.3 keeps larp.exe beside Whiskey.exe instead of in a bin folder. DVR now finds it in both places, so Whiskey's own settings apply again: with 0.6.3 the game started without them, skip intro included.
- The settings Whiskey 0.6.3 added are shown and used: Reflex 2 Frame Warp and its reach, and the AMD ray tracing safe preset. Frame generation above 2x falls back to 2x until MFG Unlocker is installed, as in Whiskey.
- A setting missing from Whiskey's file takes Whiskey 0.6.3's default, where hardware tuning starts off.
- Best settings for my PC on Whiskey also applies Whiskey's own recommendation for your card, memory and processor. For example the 12 GB RAM mode turns off on PCs with more memory, and shader preparation uses 6 threads on processors with 12 threads or more, so the first start prepares shaders faster.

## 0.1.15

### Ports run from DVR, never from their own launchers
- DVR starts a port's runtime itself and never opens its own launcher window. Whiskey's release holds its launcher (Whiskey.exe) beside its runtime (bin\larp.exe); DVR now picks the runtime, also for a Whiskey already installed, so Play, shader preparation and the stream budget no longer open Whiskey's window or wait on it.
- DVR never starts a windowed program to ask it for its commands, on any port.
- Whiskey, Vodka and Tequila start with exactly the settings their own launchers use: DVR reads each launcher's own settings file (Whiskey's whiskey-config.json, Vodka's and Tequila's launcher-config.json) and builds the same command and switches those launchers build, such as Whiskey's 6 GB VRAM and 12 GB RAM tuning and Vodka's ray tracing, weather and rain fixes. Changes made in a port's own launcher before carry over.
- Never passed on: the switches that unlock paid editions or packs (Whiskey's DLC unlock, Vodka's and Tequila's Ultimate Edition and Vice City pack).

### The port's settings in DVR
- The Graphics tab of Whiskey, Vodka and Tequila shows all of their launcher's settings in groups (play, picture, upscaling and frame generation, performance overlay, hardware tuning, controls) and saves every change to the port's own settings file, so the port's launcher and DVR always agree.
- DVR's own copies of the same options step aside on those ports, one by one, so nothing contradicts: the console picker on Home, Best settings for my PC and Most beautiful write to the port's own settings, keep a backup first, and Undo puts both files back.

### Home and port pages
- Port options open in a panel that slides in from the right instead of stretching the page. On Whiskey, Vodka and Tequila it holds the port's own settings; on other ports every option has a plain name and a line saying what it does (ray tracing, ultrawide screen, the stuck weather fix, V-Sync, allow tearing, async compute, skip intro logos).
- The technical names in Whiskey, Vodka and Tequila settings are plain words now (for example "Prepare shaders when needed" instead of "Lazy pipelines"), the options they share with other ports use the same names, and the harder ones have a line saying what they do.
- Each port shows its picture from GitHub beside its name where you press Play.
- In Arabic and other right-to-left languages, the port's art no longer shows its blurred edge beside the text.
- The ports in the family card open their own page, from Home and from another port's page.
- A port DVR installed is no longer labelled as coming from another launcher (such as "from Whiskey") after that launcher once saw it, and labels saved that way earlier are cleared.

### Mods
- 18+ mods have their own section at the end of the mod library, marked 18+, instead of a checkbox that mixed them into the list. They never show in the other sections or in All, and the section asks once that you are 18 or older before it shows them.

### Game settings
- Vodka and Tequila only understand the older names of 21 draw distance and texture settings. DVR now reads which names each port's program knows and writes those, so a change in Graphics is no longer silently ignored there. A setting already in the file keeps the name the file uses.
- Most beautiful keeps the game's internal picture at 2560x1440 or less. Above that some ports draw squares and clouds, so on 4K and ultrawide screens big cards get quality mode instead of native or ultra quality.

## 0.1.14

### The best look for your PC
- The Graphics tab opens with a card that reads your graphics card, video memory, processor, memory, screen and Windows HDR, rates ReShade, MFG Unlocker and hdr-larp for your PC (recommended, works, heavy or not for your PC) with the reason, and has a Make it beautiful button.
- Best settings for my PC now has two goals: Steady, the port owners' table as before, and Most beautiful, the sharpest picture your card holds inside the same safety limits. It never goes past the table's limits: 8 GB cards keep balanced mode and one texture level down, 4K output needs 16 GB, and frame generation stays where players reported it helps.
- Most beautiful raises the upscaler mode with the card's memory (quality on 12 GB, ultra quality on 16 GB, native on 20 GB and more), brings textures back to full from 10 GB, matches a 1440p or 4K screen, adds a light sharpen, turns the port's HDR on when Windows HDR is on for the main screen and off when it is off (on ports that have the setting), and picks a ReShade look (Sharp or Vivid) when ReShade is on with no look chosen.
- Every change shows from what to what and why before anything is written, the old settings are kept, and Undo brings them back.
- After a graphics mod is installed, its card offers to set the picture for it.

### Arabic translation
- Install the translation is one button: DVR runs the translator's installer without its window, with Arabic menus, shows its progress, and checks that the game really changed. There is no runner folder to pick: DVR prepares the port by itself when you press Play.
- The card shows whether the menus are in Arabic or English and switches them in one click, and Remove the translation puts the original game files back.
- The card says to choose «العربية» in the game's settings, and to start the game again if the menus or the map stay in English after that.

## 0.1.13

### Online
- SixM and Kerosene Multi install in one click from the Online tab: SixM goes into the mods folder of LarpCity and VODKA ports, and Kerosene Multi goes beside Kerosene on every port that runs it. Both come from their authors' releases and are checked against their SHA-256, and a port runs one online mod at a time.
- The Play together steps point at the cards, and SixM's step names its F8 and F9 keys, which can be moved in its menu when they clash with the port's.

### Arabic translation
- Before it opens the translation's installer, DVR tells it where the game and the port are, so «تثبيت التعريب» prepares the port without asking for the runner folder. The card still shows that folder with a Copy button in case the installer asks.
- An installer downloaded before the port moved to its ready build is found again instead of being downloaded a second time.
- The card says what to do when subtitles are in Arabic but menus and the map stay in English: turn off the installer's English menus option and apply it, then start the game again.

### Ports
- Ports are found by their Arabic names in search: ويسكي finds Whiskey, فودكا finds VODKA.
- The family card on Home lists the rest of the family under its top five, so new ports such as Whiskey and Tequila show before they have leaderboard results.

### Mods
- Updating VISE no longer deletes its vise.ini, and Kerosene Multi's own settings are kept on update.

## 0.1.12

### Story saves
- Story protection is always on and has no switch. DVR copies the story before every update, rollback and uninstall, and around every session, checks each copy against the story, and keeps a failed copy from passing silently: it is retried, shown on Progress and can be made again with Copy now.
- When the story cannot be copied before a build change, the change is not made and a dialog says why; the player can close what holds the save and try again, or go ahead without a copy.
- Copies, swaps and restores are written durably, and a save action that was cut off (a crash, a power cut) is finished or undone at the next start.
- Progress opens with a story card: the port, the last save, that the story is protected, the last copy and how many copies are kept.
- A port whose story has no copy yet gets its first copy as soon as DVR sees it, instead of at the next session or update.

### Moving from other launchers
- Settings, launch switches, key bindings, frame rate, console choice, kits and the translated game folder come over from LarpCity, VODKA-family launchers, Americas Launcher, Whiskey, Tequila and XSEmu. A frame rate from another launcher becomes the port's own setting, and what DVR cannot keep is named.
- From VILauncher and Mandyhub: settings on the first start, pictures, built ports and imported ZIPs taken in without building again, and old saves offered, with one plain notice of what came over.
- A real VODKA install is named VODKA, not a fork its README credits.
- A port DVR installs can take the shader cache another launcher already built: moved on the same drive or copied with progress and Stop, only with the player's OK and never while the other launcher runs.

### Clean updates
- Updating a ready build unpacks it beside the old one and swaps it in only when it is complete; a failed unpack leaves the old build working. The player's settings, saves, mods folders and DVR's mods move into the new build.
- An update never closes a running game: it says to close the game first.
- Downloaded release files are removed after the install (an MSI is kept for uninstall), old DVR update downloads and leftover staging files go at start, only one waiting DVR update is kept, and the previous DVR is removed a week after it was replaced.
- A port that moved to its ready build drops its source build files, and uninstall also removes the port's rollback build.
- A pipeline library the port rejects and rebuilds after a driver or port update no longer wipes the whole shader cache before the next Play; only an unreadable cache is reported, and only Fix and verify deletes it.

### Frame rate
- When the frame rate falls and stays down because the graphics card's memory filled up, DVR shows one steady warning in the in-game bar from the minute it began, with no false alarms on 8 GB cards. With best settings on, the next start of a larp-family port turns frame generation off and lowers texture detail, keeping a backup.
- Lower stream budget never asks for less than larp's own floor of 2400 MB.
- While a port makes its pipelines on the first start, DVR shows a calm screen over the game with how many are made and the real time left, and lifts it when the game is ready.

### Controls
- A GTA V style keyboard and mouse preset for every port whose key file DVR knows. The player's own key files are never written, sensitivity is kept in each port's own unit, and the last five versions are kept for Restore.

### Online and mods library
- The Online tab shows each online mod with its real state: SixM (works today), Kerosene Multi (alpha), Vice Link (beta) and 4 Players Co-op (one PC), with a Play together guide in all 13 languages. The old SixM card pointed at an archived project, and the GotTwoApples card at an old trainer; both are replaced.
- The library adds 128 mods checked by hand, each with an Arabic text: phones with real apps, in-game TV and radio stations, first-person and cinematic cameras, frame generation fixes, trainers and mod menus, car dashboards and Arabic mods. They are links; DVR does not install them.
- One failing repository no longer stops the version lookup of every mod after it, and a failed lookup waits 10 minutes before trying again.
- A port counts as working for a mod only when players besides its developer say so, and more say yes than no.
- Online projects that unlock paid content, read browser logins, run hidden PowerShell or install code when joining are never listed.

### Drivers
- The NVIDIA 616-620 update advice appears only on RTX 50 cards whose last session hit the shader compiler bug, and no longer calls the safe shader slower.
- A lost graphics device no longer says the video driver may be behind.
- A failed DLSS frame generation check moves only frame generation to FSR; DLSS upscaling stays.
- The AMD shader compiler crash points at the build fix, not at a driver update, and the driver row no longer promises fewer crashes.
- AMD and Intel cards get a driver row in Ready to play on My PC: the version, with its Adrenalin number on AMD, and a warning only when a port's own log said the driver is too old for it.

### Windows prompts
- Windows asks for administrator rights only when NVIDIA's driver lacks the shader heap for the programs that will run, and a No is remembered so Play does not ask again. A No, Smart App Control and other blocks are explained in plain words.
- DVR started from a downloaded file is elevated as it is, after a warning that Windows may show its SmartScreen box first.

### Look
- The DVR and Vice City logos glow in neon in the sidebar, Settings and the update screen.
- Settings are grouped in a branched menu.
- The continue or new story chooser uses the game's pictures, and the Series S or Series X choice shows both consoles drawn to their real sizes.
- Settings show a preview of what Discord will display while you play.
- Arabic texts use plain Saudi words instead of Gulf words that read as Emirati.

### Arabic translation
- DVR prepares the port for the Enma World translation itself: when the translation is on the game, it makes a copy of the port beside it (vodka-ar-core.exe, as the translation's own runner names it) that knows the translated game, and starts that copy. There is no runner to prepare and no folder to choose any more, so the game no longer refuses to start after the translation is installed. LarpCity and CNF builds that carry the game's own build mark get a copy too (larp-ar-core.exe); a program without it starts as it is. A copy that goes missing is made again at the next Play.
- On an NVIDIA PC, DVR sets the NVIDIA shader heap for a new copy before its first start, with one Windows prompt, so the copy does not lose the graphics card after the loading screen. Setting the shader heap from a port's page covers the copy and the plain program in the same prompt.
- The translation's card shows whether the translation is on the game and has two steps instead of three.

### DLSS
- Before a Vodka-family or LarpCity port starts on an RTX card, DVR gets NVIDIA's DLSS and Streamline files if they are missing, so DLSS and DLSS frame generation have what they need. The download shows its progress and can be stopped; a port that brings its own DLSS file keeps it, and after a failed download Play starts without the files for the next 30 minutes instead of trying again each time.
- A card that cannot run DLSS (GTX, AMD, Intel) is switched to FSR, and DLSS frame generation is switched to FSR on RTX 20 and 30 unless the MFG Unlocker or the DLSS INT8 kit with its frame generation is on. After a session that ended with "DLSS error 6" while NVIDIA's files were in place, the next start uses FSR for frame generation and the log says why; a later session without the error clears it. The game's settings from before DVR changed them are kept, so Undo in best settings brings them back.

### Ports
- A port's page shows its family (LarpCity, VIctory, Darner) with the other ports built on the same base, ranked for this PC by the leaderboard, with their place and frame rate.
- Port options on the port's page: hardware ray tracing, ultrawide, weather fix, VSync, tearing, async compute and skip intro, without typing switches. They start from the switches in Settings, list only the switches the port's program reads, and skip intro is the same setting as in the port's graphics, so the game always gets it after the port's own options.
- A Warm shaders button appears beside Play when the port changed and its shaders are not ready for the new build.
- The port list refreshes every 5 minutes instead of 20.

### Mods
- Mods another launcher or tool put on a port are recognized: MFG Unlocker in an mfg or mods folder (DVR, LarpCity, Americas Launcher, Whiskey), VISE by its core, its install record or its own loader, Modmee, Kerosene (also through Kerosene's own list of installs), Protagonist Swap, WorldSmith and Achievements, also in the Vodka mods folder of Americas Launcher. A mod renamed to .disabled shows as installed but turned off.
- DVR never installs a mod a second time beside a copy another tool put there, and leaves that copy alone. The card says which tool manages it (Whiskey, Kerosene) and its version when the tool records one.
- Mods VIper manages in the game folder and Whiskey's own add-ons are listed as managed by that tool.
- ReShade that another tool put beside the port is no longer "another dxgi.dll in the way": one click lets DVR manage it, with a checked copy, and Stop managing hands it back as it was, removing only the looks and packages added in DVR. Effect packages never overwrite shader files DVR did not put there.
- Vice Mods VI: a port folder Vice Mods VI already set up for another launcher is offered for linking to the DVR build, and Tequila and other Vodka-based ports get the Vodka mod loader.

### Updates
- DVR only ever installs the newest release: if a newer one came out after an update was downloaded, it downloads that one instead of installing the older one first. A release that was taken off the releases page is never installed, and when DVR cannot tell which release is newest, it waits instead of installing.
- When self-update is off, Update opens the release page through the same safe link check as other links.

### Runtimes
- DirectX End-User Runtime: when winget says DirectX is already installed but its files are missing, DVR installs it again, and if the files are still missing it runs Microsoft's own June 2010 installer, checked for Microsoft's signature. DVR checks the 64-bit and 32-bit copies of the files. Already installed with the files in place counts as done, never as an error, and winget's errors are shown in plain words with the raw output kept in the log.

### NVIDIA shader heap
- A build without its own shader heap command no longer stops with "Update it to a newer version": DVR sets the setting in NVIDIA's driver itself, for the port's program, after one Windows prompt. A build that could not answer is not marked as missing the command; the log has the real reason and the next try asks again.

### Safety
- A switch from a shared preset can no longer point a port at a network folder in any spelling of the path, and a --set in a preset's launch arguments goes through the same check and cannot replace the game, cache and data folders DVR sets.
- Ready builds are no longer taken from the GitHub name of a project that left GitHub or was taken down.
- On Linux, git's no-hooks folder and DVR's other temporary folders are private to the player instead of shared in /tmp.
- Mod archives that unpack to more than 1 GB are refused.
- Per-port settings are refused for a port that is not in the list.

### Fixed
- A pending edit in a text field (launch switches, arguments, notes, folders) is saved when you leave the tab right away.
- "Change folders" on the offline strip opens the folder settings, "Build log" on the job card opens the port's activity, and Play from the tray opens DVR when the port could not start.
- A settings file that could not be read is set aside, DVR says where it was kept, and settings are written to disk safely.
- Refused links, failed copies and file pickers that could not open show a message.
- When the window's page stops again less than 30 seconds after DVR reloaded it, DVR reloads it once the 30 seconds are up instead of leaving the window empty until a restart.

### Discord
- Choose what Discord shows while you play: game, port and DVR; game and port; game only; or DVR only. Discord's text is in English whatever DVR's language.

### Look
- The Arabic play button reads "تشغيل". Buttons no longer glow, and the welcome card has no moving border.
- The Vice City mark in the corner is solid, not see-through.
- Arabic wording fixes, such as "تثبّت" instead of "انثبّت".

## 0.1.11

### Fixed
- The launcher window no longer stays empty when one of its web view processes stops while a game or a shader build uses the PC's memory or graphics card: a stopped page opens again by itself, and a stopped drawing process redraws the window. Each case is written to the log.
- DVR no longer pushes its own window's memory out when it frees other programs' memory before a shader build, so its window keeps drawing during the build.
- The window no longer redraws itself every few seconds during play; it redraws when you come back to it.
- The light look hid every word of the launcher: DVR's screens are made for the dark look, so the light look is gone and a PC that had it opens in the dark look.
- The Enma World Arabic translation downloads again: its host sends release downloads to an address that no longer exists, so DVR takes the file straight from the host's own file link and still checks it against the published checksum.

### Updates
- An update that finished downloading is installed when you close DVR, so the next start is the new version even if you never press Update.

### Ports
- Tequila (recompdev/tequila, a Vodka fork for NVIDIA RTX) and Whiskey (thelucyyferr/whiskey, a LarpCity runtime tuned for 6 GB cards) are in the list until the port trackers add them. Their ready builds install directly, Tequila counts as a Vodka port for mods and the Arabic runner, and Whiskey starts its runtime, not its own launcher.
- The welcome screen picks ports for this PC: it leaves out ports made for another card or needing more memory than the PC has, orders the rest by the leaderboard for this PC, marks the best one and shows its place and frame rate on this card.

### Discord
- While a game runs, Discord shows "Playing Grand Theft Auto VI" as the game's own Discord entry, with its picture and page, and the port's name with DVR Launcher under it. Nothing is shown while DVR is only open. This needs the Discord app on the PC.

## 0.1.10

### Safety
- Downloads, port sources and mod files go over https only, never plain http or git:// links, and a download that is redirected to plain http stops. Mod files come only from their own host (GitHub or Gitea).
- Switches from a shared preset can no longer load a program from a network share: a switch that names a DLL needs a file on this PC, and network or device paths are refused. Switch names must be plain capital letters, digits and underscores.
- Git never runs a program a repository asks for (fsmonitor, hooks, ext transport), and the built-in assistant cannot edit a repository's .git folder.
- An internal error in one job no longer freezes DVR or leaves it waiting for a job that ended.
- Answers from list and activity servers are read up to a size limit, and a branch name from a list is checked before git sees it.
- Agility SDK files that do not match their expected checksum are not used.
- Moving DVR's folder to another drive keeps adopted builds' folder links as links.
- The build pipeline uses each GitHub action at a fixed commit.

### Arabic translation
- When the Enma World Arabic translation is on the game, DVR starts it through the Arabic runner the translation's installer makes for the port (vodka-ar.exe, tequila-ar.exe, larp-ar.exe), so the game no longer stops at once with "no table of the pieces' functions for this build". If the port is not prepared yet, DVR says so before starting and names the exact folder to choose.
- The translation's card lists the steps, the port's folder to choose in the installer with Copy and Open buttons, and whether everything is ready. The installer opens by itself when its download finishes, and its button reads "Run the program".
- Setting the NVIDIA shader heap goes through the Arabic runner too, so the setting lands on the program that runs.

### Ports
- Ready builds first: when a port publishes a ready Windows build (vodka, LarpCity with its NVIDIA, AMD and Arc builds, TEQUILA), DVR downloads it instead of building from source, for much faster installs and updates. A setting turns this off.
- "Show in folder" opens the folder of the program DVR runs, with the program selected, instead of the port's source folder.

## 0.1.8

### Fixed
- Play starts the port itself, never the launcher that comes with it: a release with both vodka.exe and vodka-launcher.exe opened Vodka's own launcher, which asked for the game files again. The mods page now knows such a port is Vodka, so WorldSmith and the other Vodka mods install on it.
- DVR reads the graphics card and its memory from DirectX when the Windows hardware scan fails or is slow, so an NVIDIA card is always found: the MFG Unlocker no longer asks for one, best settings picks DLSS on RTX cards, and a 12 GB card no longer gets a 2500 MB stream budget.
- A port's shader and pipeline caches are kept when the port updates. They were emptied on every new commit, so each update cost a full build of up to half an hour; the port keys its caches itself and rebuilds only what changed.
- The launcher window no longer loses parts of its picture while a game runs: heavy blur and the moving neon pause during play, the window repaints when you come back to it, and it refreshes less often, leaving the processor to the game.

### Shaders
- Fast shader build: on a port's first start DVR prepares its shaders with the whole PC before the game opens (the port's own prepare-shaders, all processor threads, higher priority, no sleep, memory handed back from other programs). The game does not take your controls until it is done. "Warm up shaders" in a port's menu runs it again after a big update. A setting turns it off.
- The time left follows the speed of the last minute and a half instead of the average since the start, and disappears when the build stalls.
- The preparation card says when the PC runs low on memory and the build slows down, with what to close.

### Best settings
- RTX cards always get DLSS.
- The stream budget goes back to the port's own choice: a third of the card's free memory under 10 GB, nothing lowered on bigger cards. DVR never forces a budget on 10 GB or more, and never below 2400 MB.

### Saves
- A copy of the saves is kept before and after every play (the last 40), listed with your other save copies.
- Stop game gives the game 20 seconds to close and save before it is ended.

### Mods
- The library follows PortWatch's own categories (menus, fun, multiplayer and more) and shows which ports players tested each mod on.
- 18+ mods are listed behind their own switch. A police mod hidden by a word filter is back.

### Performance reports
- A session report can be sent to the DVR team in one click, and an optional switch sends each session's performance after you play: card, processor, memory, port, settings and frame rates, never your name, paths or files.

### Look
- The Vice City mark is solid and brighter.

### Builds
- A port is built with the processor level its own official releases use.

## 0.1.7

### Best settings for your PC
- A clear "Choose the best settings for me" button on Home, under Play, and at the top of a port's game settings. It checks your graphics card, its memory, your memory, processor threads and display, then shows every change (now, best, and why) before anything is written. Apply keeps a copy of your settings, and Undo brings them back.
- The proposals follow LarpCity's recommended settings table, built from 170 player reports: Series S up to 12 GB of card memory, balanced upscaling on 8 GB cards and quality on bigger ones, one texture level down on 8 GB cards, 1440p on a 1440p screen with 10 GB or more, 2x frame generation only on RTX 40/50 and Radeon with 10 GB or more. Ultra performance upscaling and one screen-space sample (blocky sun shadows) are undone, never proposed.
- DVR no longer changes a port's game settings on its own before each start; only the console follows your card's memory.
- Advice with each check: update LarpCity to 1.3.1 on cards under 10 GB (it fixes the frame-rate collapse), let the first shader build finish, and notes for RTX 20/30, 16 GB of memory and 8 threads.

### Fixed
- The stream budget DVR passes is the layer's own share of the card's memory (2600 MB on an 8 GB card) instead of 1500 MB on small cards, under which the game can crash with "TileHeap full".
- The window refreshes at most five times a second while a game prepares shaders, and the tray menu no longer refreshes while it is closed, so the window stays responsive under a full processor.

### Look
- A neon Vice City wordmark on the welcome screen, at the bottom of the side bar and on the update screen, and a neon DVR mark under About, from React Bits' Neon Logo: it melts under the cursor and flares on a click, and draws nothing while it rests.

## 0.1.6

### Updates
- A new version of DVR downloads in the background and installs by itself while DVR is hidden next to the clock with no game, download or preparation running, then starts again hidden. While you use DVR it waits for you to restart. A setting turns this off.
- A short notice says which version DVR was updated to the next time you open it.

### First start of a build
- The first start of a VIctory or Darner build makes every shader before the game takes your controls, as Americas Launcher's Preload shaders does (VICTORY_PRELOAD, DARNER_PRELOAD): no stutter and no moving around half-ready. Builds made on larp already hold their menu until their pipelines are made. Later starts are quick, and a switch you set yourself is kept.

### Look
- The shader preparation ring turns inside its track, like Material UI's progress ring, and shows the current step in its middle.

## 0.1.5

### Updates
- A running DVR checks for a new version of itself every 5 minutes, and again when you come back to its window or open it from the tray, so an update shows within minutes of its release without restarting. It never interrupts a download or an update waiting for you.

## 0.1.4

### Fixed
- Setting the NVIDIA shader heap works on every build made on larp: DVR reads the build's own command first and sends a size only to builds that take one, so Vodka and other forks no longer fail with exit code 2. "Nothing to set" is no longer shown as a failure.
- The lost graphics device finding has a Fix button that runs the build's own command, instead of a command to type by hand. It runs only when you press Fix and verify, never on its own before Play.
- The game settings page names the port you opened (Vodka, LarpCity or any other) instead of "larp".

## 0.1.3

### Ports from anywhere
- Ports are found in any launcher folder or on any drive, including Americas Launcher sources such as Vodka, MiniXS, Darner and FoxHound, and play with their own shader cache and saves.
- Updates and older versions of those ports pick the release made for your card.

### Playing
- Shader preparation shows its real progress and the card closes when it is done.
- Live frame rate and memory while you play, and a button to close the game.
- Settings tune themselves from your own sessions: after each session the measured result is kept and the next start adjusts to it.

### Ports
- Every port shows the cards it is made for (NVIDIA, AMD, Intel), and the list and grid filter by card. Ports without reports take their cards from their release file names.
- A full page for each port with a back button and a GitHub link.
- The local game art shows at once while the port's own picture loads.

### Look
- A wider sidebar with names and your ports with their state, and a button to make it small.
- The window buttons and the notification bell sit at the top right of the window in every language.
- Full screen layout, and the home screen shows the port you played last.
- The window opens at its final size, without the "choose a port" screen flashing first.
- Sort and language menus open as dark DVR menus instead of the plain system list.
- Installed ports carry an "Installed" badge with an icon.
- The update window and the update card wear the DVR look.

### Tray
- Closing the window keeps DVR running next to the clock. Its icon opens the launcher; a right click opens a DVR menu with your last port and a Play button, shortcuts to every screen, and a full quit. A setting turns this off.
- Opening DVR again brings back the running window instead of starting a second copy.

### Mods
- A mods library tab from the community catalog, with types (tools, scripts and menus, graphics, audio, vehicles, maps), search, the newest first, and a picture for each mod from its page.
- PC tools that mention other systems are no longer hidden: Save Garage, PS5 to Victory, openRAGE and more. Xbox file tools such as extractors and texture viewers show too; ports and runtimes stay in the ports list.

### Leaderboard
- Pick a source: DVR (all sources), PortWatch Lab, community tests, GitHub downloads, GitHub stars or tracker FPS, each ranked by its own numbers.
- Refreshes in the background, and "Updated" shows when it was last fetched.
- GitHub answers are kept on disk, so the last data shows when GitHub limits requests.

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
