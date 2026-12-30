use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) const GAME: &str = "leonida-native-game.exe";
pub(crate) const PREPARED_MARK: &str = "dvr-prepared-native.txt";

const PACK: u64 = 2 << 30;
const PIPELINES: u64 = 7 << 30;
const LEFT_FREE: u64 = 2 << 30;
const TAIL: u64 = 96 << 10;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Engine {
    profile: &'static str,
    switch: &'static str,
    folder_var: &'static str,
    folders: &'static [&'static str],
    files: &'static [&'static str],
    recipes: &'static str,
    made: &'static str,
}

const ENGINES: &[Engine] = &[Engine {
    profile: "mandy",
    switch: "LEONIDA_NATIVE",
    folder_var: "LEONIDA_NATIVE_FOLDER",
    folders: &["scripts/native", "native"],
    files: &[
        "leonida-native.exe",
        "leonida_native.dll",
        "make-pack.exe",
        "D3D12/D3D12Core.dll",
    ],
    recipes: "pipeline-recipes.bin",
    made: "native",
}];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Files {
    Whole(PathBuf),
    Short(Vec<&'static str>),
    None,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Wanted {
    No,
    Yes(PathBuf),
    Missing(Vec<&'static str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    Asked,
    Prepares,
    Begins,
    Partly,
    Unused(String),
    NotPrepared(String),
    Ended {
        code: Option<u32>,
        why: Option<String>,
    },
}

fn is_on(value: &str) -> bool {
    !matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "0" | "off" | "no" | "false"
    )
}

impl Engine {
    fn typed(&self, switches: &str) -> Option<bool> {
        switches
            .lines()
            .filter_map(|line| line.trim().split_once('='))
            .filter(|(name, _)| name.trim() == self.switch)
            .last()
            .map(|(_, value)| is_on(value))
    }

    fn in_folder(&self, app: &Path) -> Files {
        for folder in self.folders {
            let dir = folder
                .split('/')
                .fold(app.to_path_buf(), |dir, part| dir.join(part));
            let missing: Vec<&'static str> = self
                .files
                .iter()
                .copied()
                .filter(|file| !dir.join(file).is_file())
                .collect();
            if missing.is_empty() {
                return Files::Whole(dir);
            }
            if missing.len() < self.files.len() {
                return Files::Short(missing);
            }
        }
        Files::None
    }

    fn place_recipes(&self, app: &Path, folder: &Path) -> std::io::Result<()> {
        let shipped = app.join(self.recipes);
        if folder.parent() == Some(app) || !shipped.is_file() {
            return Ok(());
        }
        let beside = folder.join(self.recipes);
        let stamp = |path: &Path| {
            let meta = std::fs::metadata(path).ok()?;
            Some((meta.len(), meta.modified().ok()?))
        };
        if stamp(&beside).is_some() && stamp(&beside) == stamp(&shipped) {
            return Ok(());
        }
        match std::fs::remove_file(&beside) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        std::fs::hard_link(&shipped, &beside)
            .or_else(|_| std::fs::copy(&shipped, &beside).map(|_| ()))
    }
}

pub(crate) fn of(exe: &Path) -> Option<&'static Engine> {
    if !cfg!(windows) {
        return None;
    }
    let profile = crate::launch_profile::for_program(exe)?;
    ENGINES
        .iter()
        .find(|engine| engine.profile == profile.id)
        .filter(|engine| {
            crate::launch_profile::program_says(exe, &[engine.folder_var])
                .is_some_and(|says| says == [true])
        })
}

pub(crate) fn files(exe: &Path) -> Files {
    match (of(exe), exe.parent()) {
        (Some(engine), Some(app)) => engine.in_folder(app),
        _ => Files::None,
    }
}

pub(crate) fn typed(exe: &Path, switches: &str) -> Option<bool> {
    of(exe)?.typed(switches)
}

pub(crate) fn without_typed(switches: &str) -> Option<String> {
    let typed = |line: &str| {
        line.split_once('=')
            .is_some_and(|(name, _)| ENGINES.iter().any(|e| e.switch == name.trim()))
    };
    let kept: Vec<&str> = switches.lines().filter(|line| !typed(line)).collect();
    (kept.len() != switches.lines().count()).then(|| kept.join("\n"))
}

pub(crate) fn wanted(exe: &Path, chosen: bool, switches: &str) -> Wanted {
    let Some(engine) = of(exe) else {
        return Wanted::No;
    };
    if !engine.typed(switches).unwrap_or(chosen) {
        return Wanted::No;
    }
    match files(exe) {
        Files::Whole(folder) => Wanted::Yes(folder),
        Files::Short(missing) => Wanted::Missing(missing),
        Files::None => Wanted::Missing(engine.files.to_vec()),
    }
}

pub(crate) fn place_recipes(exe: &Path, folder: &Path) -> std::io::Result<()> {
    match (of(exe), exe.parent()) {
        (Some(engine), Some(app)) => engine.place_recipes(app, folder),
        _ => Ok(()),
    }
}

pub(crate) fn ask(command: &mut Command, exe: &Path, folder: &Path) {
    let Some(engine) = of(exe) else {
        return;
    };
    let own_folder = command.get_envs().any(|(name, value)| {
        name == engine.folder_var
            && value.is_some_and(|value| !value.is_empty() && Path::new(value) != folder)
    });
    command.env(engine.switch, "1");
    if !own_folder {
        command.env(engine.folder_var, folder);
    }
}

pub(crate) fn leave(command: &mut Command) {
    for engine in ENGINES {
        command
            .env_remove(engine.switch)
            .env_remove(engine.folder_var);
    }
}

pub(crate) fn asked(command: &Command) -> bool {
    command.get_envs().any(|(name, value)| {
        ENGINES.iter().any(|engine| name == engine.switch)
            && value.is_some_and(|value| is_on(&value.to_string_lossy()))
    })
}

fn made_in(cache: &Path) -> PathBuf {
    cache.join(ENGINES[0].made)
}

fn has_pack(made: &Path) -> bool {
    let program = made.join("program");
    program.join("render.pack").is_file()
        && program.join("render.pack.from").is_file()
        && !program.join("render.pack.damaged").exists()
}

pub(crate) fn is_ready(cache: &Path) -> bool {
    let made = made_in(cache);
    has_pack(&made)
        && [made.join("pipelines").join("pc"), made.join("pipelines")]
            .iter()
            .flat_map(std::fs::read_dir)
            .flatten()
            .flatten()
            .any(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.starts_with("ready-") && name.ends_with(".bin")
            })
}

pub(crate) fn room_needed(cache: &Path) -> u64 {
    let made = made_in(cache);
    let pack = if has_pack(&made) { 0 } else { PACK };
    let pipelines = if made.join("pipelines").is_dir() {
        0
    } else {
        PIPELINES
    };
    match pack + pipelines {
        0 => 0,
        writes => writes + LEFT_FREE,
    }
}

pub(crate) fn short_of_room(cache: &Path, free: Option<u64>) -> Option<(u64, u64)> {
    let needed = room_needed(cache);
    free.filter(|free| *free < needed)
        .map(|free| (needed, free))
}

pub(crate) fn said(line: &str) -> Option<Said> {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix("native engine  ") {
        if rest.starts_with("asked for (") {
            return Some(Said::Asked);
        }
        let why = rest.strip_prefix("not used: ")?;
        let why = why
            .rsplit_once(". The usual engine starts (")
            .map_or(why, |(why, _)| why);
        return Some(Said::Unused(why.to_owned()));
    }
    if let Some(rest) = line.strip_prefix("Error: ") {
        if let Some(why) = rest.strip_prefix("nothing was prepared for Native: ") {
            return Some(Said::NotPrepared(why.to_owned()));
        }
        return rest
            .starts_with("not everything is prepared for Native yet")
            .then_some(Said::Partly);
    }
    let rest = line.strip_prefix("native: ")?;
    if rest == "the game begins" {
        return Some(Said::Begins);
    }
    if rest.contains("of the game's shaders are made ready")
        || rest.starts_with("the game's shaders are made ready")
    {
        return Some(Said::Prepares);
    }
    let ended = rest
        .strip_prefix("the game ended with exit code: ")
        .or_else(|| rest.strip_prefix("the game ended with "))?;
    let (code, why) = match ended.split_once(": ") {
        Some((code, why)) => (code, Some(why.trim().to_owned())),
        None => (ended, None),
    };
    let code = match code.trim().strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => code.trim().parse::<i64>().ok().map(|code| code as u32),
    };
    Some(Said::Ended { code, why })
}

pub(crate) fn crash_words(code: Option<u32>, why: Option<&str>) -> String {
    match (code, why) {
        (Some(code), Some(why)) => format!("0x{code:08X}: {why}"),
        (Some(code), None) => format!("0x{code:08X}"),
        (None, Some(why)) => why.to_owned(),
        (None, None) => String::new(),
    }
}

fn tail_of(file: &Path) -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(file).ok()?;
    let size = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(size.saturating_sub(TAIL))).ok()?;
    let mut bytes = Vec::new();
    file.take(TAIL).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

pub(crate) fn last_words(cache: &Path, lines: usize) -> Vec<String> {
    let log = made_in(cache).join("logs").join("native.log");
    let text = tail_of(&log).unwrap_or_default();
    let all: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    all[all.len().saturating_sub(lines)..]
        .iter()
        .map(|line| (*line).to_owned())
        .collect()
}

pub(crate) fn last_crash(data: &Path, since: u64, lines: usize) -> Vec<String> {
    const BEGINS: &str = "unix time ";
    let log = data
        .join(crate::save_store::TITLE)
        .join("native-crashes.log");
    let text = tail_of(&log).unwrap_or_default();
    let from = match text.rfind(&format!("\n{BEGINS}")) {
        Some(at) => at + 1,
        None if text.starts_with(BEGINS) => 0,
        None => return Vec::new(),
    };
    let entry = &text[from..];
    let at = entry[BEGINS.len()..]
        .split(',')
        .next()
        .and_then(|at| at.trim().parse::<u64>().ok());
    if at.is_none_or(|at| at < since) {
        return Vec::new();
    }
    entry
        .lines()
        .filter(|line| !line.trim().is_empty())
        .take(lines)
        .map(|line| line.trim_end().to_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXE: &[u8] = b"MZ LEONIDA_DATA_DIR LEONIDA_NATIVE LEONIDA_NATIVE_FOLDER first-start";

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-native-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn put(path: &Path, text: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn ship(app: &Path, folder: &str) -> PathBuf {
        let dir = app.join(folder);
        for file in ENGINES[0].files {
            put(&dir.join(file), b"MZ");
        }
        dir
    }

    fn env(command: &Command, name: &str) -> Option<Option<String>> {
        command
            .get_envs()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
    }

    #[test]
    fn the_lines_of_mandys_program_and_of_its_native_engine_are_read() {
        assert_eq!(
            said("native engine  asked for (LEONIDA_NATIVE=1)"),
            Some(Said::Asked)
        );
        for line in [
            "native: the game's shaders are made ready for this card, once: this takes minutes",
            "native: some of the game's shaders are made ready anew for this card, once (the others are there since 4)",
            "native: more of the game's shaders are made ready for this card, once (LEONIDA_NATIVE_SHADER_LANES)",
        ] {
            assert_eq!(said(line), Some(Said::Prepares), "{line}");
        }
        assert_eq!(said("native: the game begins"), Some(Said::Begins));
        let unused = said("native engine  not used: this is another version of the game than this engine is for (BLAKE3 98b17e78d980a08f4f6f0bd2ce78ef382df02b8d7095db3631a4ad203eb6168b). The usual engine starts (LEONIDA_NATIVE)");
        assert_eq!(
            unused,
            Some(Said::Unused("this is another version of the game than this engine is for (BLAKE3 98b17e78d980a08f4f6f0bd2ce78ef382df02b8d7095db3631a4ad203eb6168b)".into()))
        );
        assert_eq!(
            said("Error: nothing was prepared for Native: getting ready takes 11 GB on the disk of C:\\c\\native\\program, and 4 are free"),
            Some(Said::NotPrepared(
                "getting ready takes 11 GB on the disk of C:\\c\\native\\program, and 4 are free".into()
            ))
        );
        assert_eq!(
            said("Error: not everything is prepared for Native yet. What is done is kept: Compile only again goes on from there"),
            Some(Said::Partly)
        );
        let ended = |code: u32, why: Option<&str>| {
            Some(Said::Ended {
                code: Some(code),
                why: why.map(str::to_owned),
            })
        };
        assert_eq!(
            said("native: the game ended with exit code: 1"),
            ended(1, None)
        );
        assert_eq!(
            said("native: the game ended with exit code: 0xc0000005: a crash at nvwgf2umx.dll+0x12ab"),
            ended(0xC000_0005, Some("a crash at nvwgf2umx.dll+0x12ab"))
        );
        assert_eq!(
            said("native: the game ended with exit code: 0x887a0005"),
            ended(0x887A_0005, None)
        );
        for line in [
            "native: ready in 339 s, 983 MB",
            "native: NVIDIA GeForce RTX 5050, programs for nvidia-32+half+blackwell",
            "native: this card has 8 GB: nobody has measured this engine on so little yet",
            "native: not everything is prepared: C:\\c\\native\\logs\\native.log says why, and the next time goes on there",
            "native: the list of pipelines is made: 41020 of 94378",
            "native engine  something else",
            "Error: game_scarlett_master.exe is not the one of version 1.0.2.1",
            "the game begins",
            "",
        ] {
            assert_eq!(said(line), None, "{line}");
        }
        assert_eq!(
            crash_words(Some(0xC000_0005), Some("a crash at nvwgf2umx.dll+0x12ab")),
            "0xC0000005: a crash at nvwgf2umx.dll+0x12ab"
        );
        assert_eq!(crash_words(Some(1), None), "0x00000001");
    }

    #[test]
    fn the_folder_with_all_four_files_is_the_one_that_is_used() {
        let app = temp("folder");
        let engine = &ENGINES[0];
        assert_eq!(engine.in_folder(&app), Files::None);
        put(&app.join("scripts/build.ps1"), b"a player's");
        assert_eq!(engine.in_folder(&app), Files::None);
        let own = ship(&app, "native");
        assert_eq!(engine.in_folder(&app), Files::Whole(own.clone()));
        let shipped = ship(&app, "scripts/native");
        assert_eq!(engine.in_folder(&app), Files::Whole(shipped.clone()));
        std::fs::remove_file(shipped.join("make-pack.exe")).unwrap();
        assert_eq!(
            engine.in_folder(&app),
            Files::Short(vec!["make-pack.exe"]),
            "the older folder is not the one this program was made with"
        );
        std::fs::remove_dir_all(&shipped).unwrap();
        std::fs::remove_file(own.join("D3D12/D3D12Core.dll")).unwrap();
        assert_eq!(
            engine.in_folder(&app),
            Files::Short(vec!["D3D12/D3D12Core.dll"])
        );
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    #[cfg(windows)]
    fn a_program_is_asked_for_its_native_engine_only_when_it_has_one_and_the_player_wants_it() {
        let app = temp("asked");
        let exe = app.join("leonida.exe");
        put(&exe, b"MZ LEONIDA_DATA_DIR first-start");
        let folder = ship(&app, "scripts/native");
        assert_eq!(of(&exe), None);
        assert_eq!(wanted(&exe, true, ""), Wanted::No, "an older program");

        put(&exe, EXE);
        assert_eq!(wanted(&exe, false, ""), Wanted::No);
        assert_eq!(wanted(&exe, true, ""), Wanted::Yes(folder.clone()));
        assert_eq!(wanted(&exe, true, "LEONIDA_NATIVE=0"), Wanted::No);
        assert_eq!(
            wanted(
                &exe,
                false,
                "LEONIDA_VSYNC=1\nLEONIDA_NATIVE=0\n LEONIDA_NATIVE = on "
            ),
            Wanted::Yes(folder.clone())
        );
        assert_eq!(typed(&exe, "LEONIDA_NATIVE_FAST_SIM=1"), None);
        assert_eq!(
            without_typed("LEONIDA_VSYNC=1\nLEONIDA_NATIVE = 1\nLEONIDA_NATIVE_CORES=free"),
            Some("LEONIDA_VSYNC=1\nLEONIDA_NATIVE_CORES=free".into())
        );
        assert_eq!(without_typed("LEONIDA_VSYNC=1"), None);

        let mut command = Command::new(&exe);
        assert!(!asked(&command));
        ask(&mut command, &exe, &folder);
        assert!(asked(&command));
        assert_eq!(env(&command, "LEONIDA_NATIVE"), Some(Some("1".into())));
        assert_eq!(
            env(&command, "LEONIDA_NATIVE_FOLDER"),
            Some(Some(folder.to_string_lossy().into_owned()))
        );
        leave(&mut command);
        assert!(!asked(&command));
        assert_eq!(env(&command, "LEONIDA_NATIVE"), Some(None));
        assert_eq!(env(&command, "LEONIDA_NATIVE_FOLDER"), Some(None));

        let mut own = Command::new(&exe);
        own.env("LEONIDA_NATIVE_FOLDER", "D:\\built");
        ask(&mut own, &exe, &folder);
        assert_eq!(
            env(&own, "LEONIDA_NATIVE_FOLDER"),
            Some(Some("D:\\built".into()))
        );

        std::fs::remove_file(folder.join("leonida-native.exe")).unwrap();
        assert_eq!(
            wanted(&exe, true, ""),
            Wanted::Missing(vec!["leonida-native.exe"])
        );
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(
            wanted(&exe, true, ""),
            Wanted::Missing(ENGINES[0].files.to_vec())
        );
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    #[cfg(windows)]
    fn the_list_of_known_pipelines_lies_beside_the_native_engine_and_follows_updates() {
        let app = temp("recipes");
        let exe = app.join("leonida.exe");
        put(&exe, EXE);
        let folder = ship(&app, "scripts/native");
        let (shipped, beside) = (
            app.join("pipeline-recipes.bin"),
            folder.join("pipeline-recipes.bin"),
        );
        place_recipes(&exe, &folder).unwrap();
        assert!(!beside.exists(), "a port without the list");
        put(&shipped, b"known pipelines");
        place_recipes(&exe, &folder).unwrap();
        assert_eq!(std::fs::read(&beside).unwrap(), b"known pipelines");
        std::fs::remove_file(&shipped).unwrap();
        put(&shipped, b"those of an update");
        assert_eq!(std::fs::read(&beside).unwrap(), b"known pipelines");
        place_recipes(&exe, &folder).unwrap();
        assert_eq!(std::fs::read(&beside).unwrap(), b"those of an update");
        let own = ship(&app, "native");
        place_recipes(&exe, &own).unwrap();
        assert!(
            !own.join("pipeline-recipes.bin").exists(),
            "the engine finds the list one folder above"
        );
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    fn the_first_start_needs_eleven_gigabytes_and_later_ones_nothing() {
        const GIB: u64 = 1 << 30;
        let cache = temp("room");
        assert_eq!(room_needed(&cache), 11 * GIB);
        assert!(!is_ready(&cache));
        assert_eq!(
            short_of_room(&cache, Some(5 * GIB)),
            Some((11 * GIB, 5 * GIB))
        );
        assert_eq!(short_of_room(&cache, Some(11 * GIB)), None);
        assert_eq!(short_of_room(&cache, None), None);
        let made = cache.join("native");
        put(&made.join("program/render.pack"), b"pack");
        assert_eq!(room_needed(&cache), 11 * GIB, "one that was only begun");
        put(&made.join("program/render.pack.from"), b"for this card");
        assert_eq!(room_needed(&cache), 9 * GIB);
        put(&made.join("pipelines/pc/code.bin"), b"half");
        assert_eq!(room_needed(&cache), 0);
        assert!(!is_ready(&cache));
        put(&made.join("pipelines/pc/ready-0123456789abcdef.bin"), b"");
        assert!(is_ready(&cache));
        put(&made.join("program/render.pack.damaged"), b"");
        assert!(!is_ready(&cache));
        assert_eq!(room_needed(&cache), 4 * GIB);
        let _ = std::fs::remove_dir_all(&cache);
    }

    #[test]
    fn the_end_of_its_log_and_its_last_crash_are_read() {
        let root = temp("words");
        assert!(last_words(&root, 5).is_empty());
        put(&root.join("native/logs/native.log"), b"one\n\ntwo\nthree\n");
        assert_eq!(last_words(&root, 2), ["two", "three"]);
        assert!(last_crash(&root, 0, 9).is_empty());
        put(
            &root.join("7952987A/native-crashes.log"),
            b"unix time 100, process 7\nmandy: unhandled exception 0xc0000005 at old.dll+0x1\n\nunix time 200, process 8\nmandy: unhandled exception 0xc0000005 at ntdll.dll+0x10\n  #0  ntdll.dll+0x10\n  title said: the last words\n\n",
        );
        assert_eq!(
            last_crash(&root, 200, 3),
            [
                "unix time 200, process 8",
                "mandy: unhandled exception 0xc0000005 at ntdll.dll+0x10",
                "  #0  ntdll.dll+0x10"
            ]
        );
        assert!(
            last_crash(&root, 201, 3).is_empty(),
            "that of a game before"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[cfg(windows)]
    fn the_native_engines_files_are_no_mods() {
        let app = temp("mods");
        let exe = app.join("leonida.exe");
        put(&exe, EXE);
        let folder = ship(&app, "scripts/native");
        put(&app.join("mods/mine.dll"), b"MZ");
        let port = crate::dvr_mod_install::Port::from_program(exe).unwrap();
        assert_eq!(port.mods_dirs(), [app.join("mods")]);
        assert!(port.mods_dirs().iter().all(|dir| !folder.starts_with(dir)));
        let found = crate::perf_check::plain_files(&port, &[]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "mine.dll");
        let _ = std::fs::remove_dir_all(&app);
    }
}
