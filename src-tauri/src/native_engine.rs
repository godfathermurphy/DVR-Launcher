use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) const PREPARED_MARK: &str = "dvr-prepared-native.txt";
pub(crate) const MANDYS_GAME: &str = "leonida-native-game.exe";
const TEQUILAS_GAME: &str = "tequila.exe";
const NATIVE: &str = "native";

const GIB: u64 = 1 << 30;
const TAIL: u64 = 96 << 10;

const TEQUILA_MADE: &[&str] = &[
    "render.pack",
    "render.pack.from",
    "render.pack.missing.txt",
    "render.pipelines",
    "render.pipelines.from",
    "prepared.txt",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Mandy,
    Tequila,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Engine {
    pub kind: Kind,
    profile: &'static str,
    knows: &'static [&'static str],
    switch: &'static str,
    on: &'static str,
    off: Option<&'static str>,
    folder_var: &'static str,
    folders: &'static [&'static str],
    files: &'static [&'static str],
}

const RECIPES: &str = "pipeline-recipes.bin";

pub(crate) const MANDY: Engine = Engine {
    kind: Kind::Mandy,
    profile: "mandy",
    knows: &["LEONIDA_NATIVE_FOLDER"],
    switch: "LEONIDA_NATIVE",
    on: "1",
    off: None,
    folder_var: "LEONIDA_NATIVE_FOLDER",
    folders: &["scripts/native", "native"],
    files: &[
        "leonida-native.exe",
        "leonida_native.dll",
        "make-pack.exe",
        "D3D12/D3D12Core.dll",
    ],
};

pub(crate) const TEQUILA: Engine = Engine {
    kind: Kind::Tequila,
    profile: "larp",
    knows: &["LARP_ENGINE", "tequila_native.dll"],
    switch: "LARP_ENGINE",
    on: "native",
    off: Some("classic"),
    folder_var: "TEQUILA_NATIVE_EMBED_DIR",
    folders: &[],
    files: &[],
};

const ENGINES: &[&Engine] = &[&MANDY, &TEQUILA];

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
    LeftForStable,
    Because(String),
    Unused(String),
    NotPrepared(String),
    Ended {
        code: Option<u32>,
        why: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Room {
    pub dir: PathBuf,
    pub needed: u64,
}

fn is_on(value: &str) -> bool {
    !matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "0" | "off" | "no" | "false"
    )
}

impl Engine {
    fn reads(&self, value: &str) -> Option<bool> {
        let value = value.trim();
        match self.off {
            None => Some(is_on(value)),
            Some(off) if value.eq_ignore_ascii_case(off) => Some(false),
            Some(_) if value.eq_ignore_ascii_case(self.on) => Some(true),
            Some(_) => None,
        }
    }

    fn typed(&self, switches: &str) -> Option<bool> {
        self.reads(&typed_value(switches, self.switch)?)
    }

    fn in_folder(&self, app: &Path) -> Files {
        if self.files.is_empty() {
            return Files::Whole(app.join(NATIVE));
        }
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
}

pub(crate) fn typed_value(switches: &str, name: &str) -> Option<String> {
    switches
        .lines()
        .filter_map(|line| line.trim().split_once('='))
        .rfind(|(typed, _)| typed.trim() == name)
        .map(|(_, value)| value.trim().to_owned())
}

pub(crate) fn of(exe: &Path) -> Option<&'static Engine> {
    if !cfg!(windows) {
        return None;
    }
    let profile = crate::launch_profile::for_program(exe)?;
    ENGINES
        .iter()
        .copied()
        .find(|engine| engine.profile == profile.id)
        .filter(|engine| {
            crate::launch_profile::program_says(exe, engine.knows)
                .is_some_and(|says| says.into_iter().all(|known| known))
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
    let Some(app) = exe
        .parent()
        .filter(|_| of(exe).is_some_and(|engine| engine.kind == Kind::Mandy))
    else {
        return Ok(());
    };
    let shipped = app.join(RECIPES);
    if folder.parent() == Some(app) || !shipped.is_file() {
        return Ok(());
    }
    let beside = folder.join(RECIPES);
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
    std::fs::hard_link(&shipped, &beside).or_else(|_| std::fs::copy(&shipped, &beside).map(|_| ()))
}

pub(crate) fn embed_dir(cache: &Path) -> PathBuf {
    cache.join("dvr-native-start")
}

pub(crate) fn settle(
    command: &mut Command,
    exe: &Path,
    chosen: bool,
    switches: &str,
    cache: &Path,
) {
    let Some(engine) = of(exe) else {
        return;
    };
    let Wanted::Yes(folder) = wanted(exe, chosen, switches) else {
        if let (Some(off), None) = (engine.off, typed_value(switches, engine.switch)) {
            command.env(engine.switch, off);
        }
        return;
    };
    let value = match engine.kind {
        Kind::Mandy => folder,
        Kind::Tequila => embed_dir(cache),
    };
    command.env(engine.switch, engine.on);
    if typed_value(switches, engine.folder_var).is_none_or(|typed| typed.is_empty()) {
        command.env(engine.folder_var, value);
    }
}

fn asked_of(command: &Command) -> Option<&'static Engine> {
    ENGINES.iter().copied().find(|engine| {
        command.get_envs().any(|(name, value)| {
            name == engine.switch
                && value.is_some_and(|v| engine.reads(&v.to_string_lossy()) == Some(true))
        })
    })
}

pub(crate) fn asked(command: &Command) -> bool {
    asked_of(command).is_some()
}

pub(crate) fn leave(command: &mut Command) {
    let Some(engine) = asked_of(command) else {
        return;
    };
    match engine.off {
        Some(off) => command.env(engine.switch, off),
        None => command.env_remove(engine.switch),
    };
    command.env_remove(engine.folder_var);
}

pub(crate) fn preparation(play: &Command, exe: &Path, game: &Path) -> Option<Command> {
    let engine = asked_of(play)?;
    let (word, flag, said) = match engine.kind {
        Kind::Mandy => ("first-start", None, "first-start"),
        Kind::Tequila => (
            "prepare-shaders",
            Some("--native"),
            "Prepare the native PC version's shaders",
        ),
    };
    let known = crate::launch_profile::program_says(exe, &[said])?;
    if known != [true] {
        return None;
    }
    let mut command = Command::new(play.get_program());
    for (name, value) in play.get_envs() {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    if let Some(dir) = play.get_current_dir() {
        command.current_dir(dir);
    }
    command.arg(word).arg(game).args(flag);
    Some(command)
}

pub(crate) fn is_game(program: &Path) -> bool {
    let named = |part: Option<&std::ffi::OsStr>, name: &str| {
        part.is_some_and(|part| part.eq_ignore_ascii_case(name))
    };
    named(program.file_name(), MANDYS_GAME)
        || (named(program.file_name(), TEQUILAS_GAME)
            && named(program.parent().and_then(Path::file_name), NATIVE))
}

fn has_pack(program: &Path) -> bool {
    program.join("render.pack").is_file()
        && program.join("render.pack.from").is_file()
        && !program.join("render.pack.damaged").exists()
}

fn pack_dir(engine: &Engine, exe: &Path, cache: &Path) -> PathBuf {
    match engine.kind {
        Kind::Mandy => cache.join(NATIVE).join("program"),
        Kind::Tequila => exe.parent().unwrap_or(exe).join(NATIVE),
    }
}

pub(crate) fn has_been_made(exe: &Path, cache: &Path) -> bool {
    of(exe).is_some_and(|engine| has_pack(&pack_dir(engine, exe, cache)))
}

pub(crate) fn is_ready(exe: &Path, cache: &Path) -> bool {
    let Some(engine) = of(exe) else {
        return false;
    };
    let pack = pack_dir(engine, exe, cache);
    if !has_pack(&pack) {
        return false;
    }
    let filled = |file: PathBuf| std::fs::metadata(file).is_ok_and(|m| m.is_file() && m.len() > 0);
    match engine.kind {
        Kind::Mandy => {
            let made = cache.join(NATIVE).join("pipelines");
            [made.join("pc"), made]
                .iter()
                .flat_map(std::fs::read_dir)
                .flatten()
                .flatten()
                .any(|entry| {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    name.starts_with("ready-") && name.ends_with(".bin")
                })
        }
        Kind::Tequila => {
            filled(pack.join("prepared.txt"))
                && filled(cache.join("pipelines").join("pc").join("pipelines.list"))
        }
    }
}

pub(crate) fn rooms(exe: &Path, cache: &Path) -> Vec<Room> {
    let Some(engine) = of(exe) else {
        return Vec::new();
    };
    let pack = has_pack(&pack_dir(engine, exe, cache));
    match engine.kind {
        Kind::Mandy => {
            let pipelines = cache.join(NATIVE).join("pipelines").is_dir();
            let writes = if pack { 0 } else { 2 * GIB } + if pipelines { 0 } else { 7 * GIB };
            let needed = if writes == 0 { 0 } else { writes + 2 * GIB };
            vec![Room {
                dir: cache.to_path_buf(),
                needed,
            }]
        }
        Kind::Tequila => {
            let app = exe.parent().unwrap_or(exe).to_path_buf();
            let spare = 4 * GIB;
            let program = if pack { GIB / 2 } else { 3 * GIB };
            let made = cache.join("pipelines").join("pc");
            let pipelines = if std::fs::read_dir(&made).is_ok_and(|mut d| d.next().is_some()) {
                0
            } else {
                3 * GIB
            };
            if app.components().next() == cache.components().next() {
                return vec![Room {
                    dir: app,
                    needed: spare + program + pipelines,
                }];
            }
            let mut rooms = vec![Room {
                dir: app,
                needed: spare + program,
            }];
            if pipelines > 0 {
                rooms.push(Room {
                    dir: cache.to_path_buf(),
                    needed: spare + pipelines,
                });
            }
            rooms
        }
    }
}

pub(crate) fn said(kind: Kind, line: &str) -> Option<Said> {
    let line = crate::telemetry::strip_ansi(line);
    let line = line.trim();
    match kind {
        Kind::Mandy => mandy_said(line),
        Kind::Tequila => tequila_said(line),
    }
}

fn mandy_said(line: &str) -> Option<Said> {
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

fn tequila_said(line: &str) -> Option<Said> {
    if line.contains("everything is in place; the game begins") {
        return Some(Said::Begins);
    }
    if let Some(why) = ["the game ends here: ", "the game cannot start: "]
        .iter()
        .find_map(|mark| line.split_once(mark))
        .map(|(_, why)| why.trim())
        .filter(|_| !line.starts_with("engine"))
    {
        return Some(Said::Because(why.to_owned()));
    }
    if line == "native: classic chosen by the player" {
        return Some(Said::LeftForStable);
    }
    if let Some(rest) = line.strip_prefix("engine ") {
        let rest = rest.trim();
        return match rest.strip_prefix("native: not used:") {
            Some(why) => Some(Said::Unused(why.trim().to_owned())),
            None => (rest == NATIVE).then_some(Said::Asked),
        };
    }
    if let Some(why) = line.strip_prefix("Error: ") {
        let partly = [
            "not every pipeline was made",
            "native shader preparation did not finish",
        ];
        return Some(if partly.iter().any(|start| why.starts_with(start)) {
            Said::Partly
        } else {
            Said::NotPrepared(why.to_owned())
        });
    }
    if let Some(code) = line.strip_prefix("title exited with ") {
        let code = code.trim().parse::<i64>().ok()? as u32;
        return (code != 0).then_some(Said::Ended {
            code: Some(code),
            why: None,
        });
    }
    line.strip_prefix("native ")
        .is_some_and(|rest| rest.trim().starts_with("made from the game's files now"))
        .then_some(Said::Prepares)
}

pub(crate) fn waiting(embed: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(embed.join("state.json")).ok()?;
    let state: serde_json::Value = serde_json::from_str(&text).ok()?;
    let is = |key: &str| state.get(key).and_then(serde_json::Value::as_bool) == Some(true);
    if state.get("phase").and_then(serde_json::Value::as_str) != Some("waiting") || is("begins") {
        return None;
    }
    state
        .get("percent")
        .and_then(serde_json::Value::as_u64)
        .map(|percent| percent.min(100))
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
    let log = cache.join(NATIVE).join("logs").join("native.log");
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

pub(crate) fn made_beside_the_port(rel: &Path) -> bool {
    let named = |part: Option<&std::ffi::OsStr>, name: &str| {
        part.is_some_and(|part| part.eq_ignore_ascii_case(name))
    };
    named(rel.parent().and_then(Path::file_name), NATIVE)
        && TEQUILA_MADE.iter().any(|made| named(rel.file_name(), made))
}

pub(crate) fn leave_the_old_one_behind(old: &Path) {
    for folder in MANDY.folders {
        let dir = folder
            .split('/')
            .fold(old.to_path_buf(), |dir, part| dir.join(part));
        if dir.join(MANDY.files[0]).is_file() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

const LATER_LOCK: &str = "preparing.lock";
const LATER_STOP: &str = "preparing.stop";

fn in_use(file: &Path) -> bool {
    const SHARING_VIOLATION: i32 = 32;
    std::fs::File::open(file)
        .is_err_and(|error| cfg!(windows) && error.raw_os_error() == Some(SHARING_VIOLATION))
}

pub(crate) fn stop_what_goes_on_behind(exe: &Path, starts: std::time::Duration) -> bool {
    const ENDS: std::time::Duration = std::time::Duration::from_secs(20);
    const LOOK: std::time::Duration = std::time::Duration::from_millis(200);
    let Some(folder) = exe
        .parent()
        .filter(|_| of(exe).is_some_and(|engine| engine.kind == Kind::Tequila))
        .map(|app| app.join(NATIVE))
    else {
        return false;
    };
    let (lock, stop) = (folder.join(LATER_LOCK), folder.join(LATER_STOP));
    let began = std::time::Instant::now();
    while !in_use(&lock) {
        if began.elapsed() >= starts {
            return false;
        }
        std::thread::sleep(LOOK);
    }
    if std::fs::write(&stop, b"").is_err() {
        return false;
    }
    let began = std::time::Instant::now();
    while in_use(&lock) && began.elapsed() < ENDS {
        std::thread::sleep(LOOK);
    }
    let _ = std::fs::remove_file(&stop);
    !in_use(&lock)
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
        for file in MANDY.files {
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
            mandy_said("native engine  asked for (LEONIDA_NATIVE=1)"),
            Some(Said::Asked)
        );
        for line in [
            "native: the game's shaders are made ready for this card, once: this takes minutes",
            "native: some of the game's shaders are made ready anew for this card, once (the others are there since 4)",
            "native: more of the game's shaders are made ready for this card, once (LEONIDA_NATIVE_SHADER_LANES)",
        ] {
            assert_eq!(mandy_said(line), Some(Said::Prepares), "{line}");
        }
        assert_eq!(mandy_said("native: the game begins"), Some(Said::Begins));
        let unused = mandy_said("native engine  not used: this is another version of the game than this engine is for (BLAKE3 98b17e78d980a08f4f6f0bd2ce78ef382df02b8d7095db3631a4ad203eb6168b). The usual engine starts (LEONIDA_NATIVE)");
        assert_eq!(
            unused,
            Some(Said::Unused("this is another version of the game than this engine is for (BLAKE3 98b17e78d980a08f4f6f0bd2ce78ef382df02b8d7095db3631a4ad203eb6168b)".into()))
        );
        assert_eq!(
            mandy_said("Error: nothing was prepared for Native: getting ready takes 11 GB on the disk of C:\\c\\native\\program, and 4 are free"),
            Some(Said::NotPrepared(
                "getting ready takes 11 GB on the disk of C:\\c\\native\\program, and 4 are free".into()
            ))
        );
        assert_eq!(
            mandy_said("Error: not everything is prepared for Native yet. What is done is kept: Compile only again goes on from there"),
            Some(Said::Partly)
        );
        let ended = |code: u32, why: Option<&str>| {
            Some(Said::Ended {
                code: Some(code),
                why: why.map(str::to_owned),
            })
        };
        assert_eq!(
            mandy_said("native: the game ended with exit code: 1"),
            ended(1, None)
        );
        assert_eq!(
            mandy_said("native: the game ended with exit code: 0xc0000005: a crash at nvwgf2umx.dll+0x12ab"),
            ended(0xC000_0005, Some("a crash at nvwgf2umx.dll+0x12ab"))
        );
        assert_eq!(
            mandy_said("native: the game ended with exit code: 0x887a0005"),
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
            assert_eq!(mandy_said(line), None, "{line}");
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
        let engine = &MANDY;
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

        let cache = app.join("cache");
        let mut command = Command::new(&exe);
        settle(&mut command, &exe, false, "", &cache);
        assert!(!asked(&command) && command.get_envs().next().is_none());
        settle(&mut command, &exe, true, "", &cache);
        assert!(asked(&command));
        assert_eq!(env(&command, "LEONIDA_NATIVE"), Some(Some("1".into())));
        assert_eq!(
            env(&command, "LEONIDA_NATIVE_FOLDER")
                .flatten()
                .map(PathBuf::from),
            Some(folder.clone())
        );
        leave(&mut command);
        assert!(!asked(&command));
        assert_eq!(env(&command, "LEONIDA_NATIVE"), Some(None));
        assert_eq!(env(&command, "LEONIDA_NATIVE_FOLDER"), Some(None));

        let typed = "LEONIDA_NATIVE_FOLDER=D:\\built";
        let mut own = Command::new(&exe);
        own.env("LEONIDA_NATIVE_FOLDER", "D:\\built");
        settle(&mut own, &exe, true, typed, &cache);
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
            Wanted::Missing(MANDY.files.to_vec())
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
    #[cfg(windows)]
    fn mandys_first_start_needs_eleven_gigabytes_and_later_ones_nothing() {
        let cache = temp("room");
        let exe = cache.join("app").join("leonida.exe");
        put(&exe, EXE);
        let room_needed = |cache: &Path| rooms(&exe, cache)[0].needed;
        let is_ready = |cache: &Path| super::is_ready(&exe, cache);
        assert_eq!(room_needed(&cache), 11 * GIB);
        assert!(!is_ready(&cache));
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

    const TEQUILA_EXE: &[u8] = b"MZ LARP_DATA_DIR LARP_ENGINE tequila_native.dll Prepare the native PC version's shaders and pipelines instead of classic";

    #[test]
    fn the_lines_of_tequila_and_of_its_native_game_are_read() {
        let said = |line: &str| super::said(Kind::Tequila, line);
        assert_eq!(said("engine         native"), Some(Said::Asked));
        assert_eq!(said("engine         classic"), None);
        assert_eq!(
            said("engine         native: not used: this is another version of the game than the native program is for (its BLAKE3 is 98b1)"),
            Some(Said::Unused("this is another version of the game than the native program is for (its BLAKE3 is 98b1)".into()))
        );
        assert_eq!(
            said("engine         native: not used: the game ended while starting: the game cannot start: no render.pack (its log: C:\\d\\logs\\tequila-native.log)"),
            Some(Said::Unused("the game ended while starting: the game cannot start: no render.pack (its log: C:\\d\\logs\\tequila-native.log)".into()))
        );
        assert_eq!(
            said("native: classic chosen by the player"),
            Some(Said::LeftForStable)
        );
        assert_eq!(
            said("native         made from the game's files now: render.pack"),
            Some(Said::Prepares)
        );
        assert_eq!(
            said("\u{1b}[2m2026-12-30T05:22:18.3Z\u{1b}[0m \u{1b}[32m INFO\u{1b}[0m tequila_pc::start: everything is in place; the game begins"),
            Some(Said::Begins)
        );
        assert_eq!(
            said("2026-12-30T05:22:18.3Z ERROR tequila_pc::system::ending: the game ends here: a crash at nvwgf2umx.dll+0x12ab"),
            Some(Said::Because("a crash at nvwgf2umx.dll+0x12ab".into()))
        );
        assert_eq!(
            said("title exited with -1073741819"),
            Some(Said::Ended {
                code: Some(0xC000_0005),
                why: None
            })
        );
        assert_eq!(said("title exited with 0"), None);
        assert_eq!(
            said("Error: not every pipeline was made: exit code: 3"),
            Some(Said::Partly)
        );
        assert_eq!(
            said("Error: making render.pack needs 7.5 GB free on the disk of C:\\t\\native, and 2.1 GB are"),
            Some(Said::NotPrepared("making render.pack needs 7.5 GB free on the disk of C:\\t\\native, and 2.1 GB are".into()))
        );
        for line in [
            "native         NVIDIA GeForce RTX 5050, driver 32.0.16.1656, programs for nvidia-32+half+blackwell, LUID 0000000000012345, GPU_UPLOAD",
            "PROGRESS 210/1000 Converting the game's shaders (step 1 of 2), 21 %",
            "native         shader preparation finished",
            "native: ready",
        ] {
            assert_eq!(said(line), None, "{line}");
        }
    }

    #[test]
    #[cfg(windows)]
    fn tequila_is_always_told_which_engine_to_start() {
        let app = temp("tequila");
        let exe = app.join("tequila.exe");
        let (cache, game) = (app.join("cache"), Path::new("G:/game/title.exe"));
        let told = |bytes: &[u8], chosen: bool, typed: &str| {
            put(&exe, bytes);
            let mut command = Command::new(&exe);
            if let Some(value) = typed_value(typed, "LARP_ENGINE") {
                command.env("LARP_ENGINE", value);
            }
            settle(&mut command, &exe, chosen, typed, &cache);
            command
        };
        let engine = |c: &Command| env(c, "LARP_ENGINE").flatten();
        let old = told(b"MZ LARP_DATA_DIR prepare-shaders ", true, "");
        assert!(!asked(&old) && engine(&old).is_none(), "one without it");
        let classic = told(TEQUILA_EXE, false, "");
        assert_eq!(engine(&classic).as_deref(), Some("classic"));
        assert!(!asked(&classic) && preparation(&classic, &exe, game).is_none());
        let menu = told(TEQUILA_EXE, false, "LARP_ENGINE=auto");
        assert_eq!(engine(&menu).as_deref(), Some("auto"));
        assert!(asked(&told(TEQUILA_EXE, false, "LARP_ENGINE=native")));
        let mut native = told(TEQUILA_EXE, true, "");
        assert!(asked(&native));
        assert_eq!(
            env(&native, "TEQUILA_NATIVE_EMBED_DIR").flatten(),
            Some(embed_dir(&cache).to_string_lossy().into_owned())
        );
        let first = preparation(&native, &exe, game).unwrap();
        let args: Vec<_> = first.get_args().collect();
        assert_eq!(args, ["prepare-shaders", "G:/game/title.exe", "--native"]);
        assert_eq!(engine(&first).as_deref(), Some("native"));
        leave(&mut native);
        assert_eq!(engine(&native).as_deref(), Some("classic"));
        assert_eq!(files(&exe), Files::Whole(app.join("native")));
        assert_eq!(
            without_typed("LARP_ENGINE=native\nLARP_VSYNC=1"),
            Some("LARP_VSYNC=1".into())
        );
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    #[cfg(windows)]
    fn mandys_preparation_is_its_own_first_start() {
        let app = temp("first");
        let exe = app.join("leonida.exe");
        put(&exe, EXE);
        ship(&app, "native");
        let mut play = Command::new(&exe);
        settle(&mut play, &exe, true, "", &app.join("cache"));
        let first = preparation(&play, &exe, Path::new("G:/game/title.exe")).unwrap();
        let args: Vec<_> = first.get_args().collect();
        assert_eq!(args, ["first-start", "G:/game/title.exe"]);
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    #[cfg(windows)]
    fn tequila_needs_room_beside_itself_and_in_the_cache() {
        let app = temp("tequila-room");
        let exe = app.join("tequila.exe");
        put(&exe, TEQUILA_EXE);
        let cache = app.join("cache");
        let one = |cache: &Path| rooms(&exe, cache);
        assert_eq!(one(&cache).len(), 1);
        assert_eq!(one(&cache)[0].needed, 10 * GIB);
        let elsewhere = one(Path::new("Q:\\cache"));
        assert_eq!(
            elsewhere.iter().map(|r| r.needed / GIB).collect::<Vec<_>>(),
            [7, 7]
        );
        assert!(!is_ready(&exe, &cache) && !has_been_made(&exe, &cache));
        for file in ["render.pack", "render.pack.from", "prepared.txt"] {
            put(&app.join("native").join(file), b"x");
        }
        assert!(has_been_made(&exe, &cache) && !is_ready(&exe, &cache));
        put(&cache.join("pipelines/pc/pipelines.list"), b"x");
        assert!(is_ready(&exe, &cache));
        assert_eq!(one(&cache)[0].needed, 4 * GIB + GIB / 2);
        let _ = std::fs::remove_dir_all(&app);
    }

    #[test]
    fn a_native_game_is_known_by_its_name_and_place() {
        for (path, game) in [
            ("C:/c/native/program/leonida-native-game.exe", true),
            ("C:/t/native/tequila.exe", true),
            ("C:/t/Native/Tequila.exe", true),
            ("C:/t/tequila.exe", false),
            ("C:/t/native/tequila-native.exe", false),
            ("C:/m/leonida.exe", false),
        ] {
            assert_eq!(is_game(Path::new(path)), game, "{path}");
        }
        for (path, made) in [
            ("native/render.pack", true),
            ("native/prepared.txt", true),
            ("native/tequila.exe", false),
            ("native/D3D12/D3D12Core.dll", false),
            ("mods/render.pack", false),
        ] {
            assert_eq!(made_beside_the_port(Path::new(path)), made, "{path}");
        }
    }

    #[test]
    fn what_the_waiting_game_writes_for_its_launcher_is_read() {
        let dir = temp("waiting");
        assert_eq!(waiting(&dir), None);
        put(
            &dir.join("state.json"),
            br#"{"phase":"waiting","title":"Loading shaders","percent":42,"indeterminate":false,"begins":false,"hastens":false}"#,
        );
        assert_eq!(waiting(&dir), Some(42));
        put(
            &dir.join("state.json"),
            br#"{"phase":"waiting","percent":100,"begins":true}"#,
        );
        assert_eq!(waiting(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(windows)]
    fn work_behind_the_last_game_is_asked_to_stop() {
        use std::os::windows::fs::OpenOptionsExt;
        let app = temp("later");
        let exe = app.join("tequila.exe");
        put(&exe, TEQUILA_EXE);
        let folder = app.join("native");
        std::fs::create_dir_all(&folder).unwrap();
        assert!(!stop_what_goes_on_behind(&exe, std::time::Duration::ZERO));
        let held = std::fs::File::options()
            .write(true)
            .create(true)
            .truncate(true)
            .share_mode(0)
            .open(folder.join(LATER_LOCK))
            .unwrap();
        let stop = folder.join(LATER_STOP);
        let asked = stop.clone();
        let other = std::thread::spawn(move || {
            while !asked.exists() {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            drop(held);
        });
        assert!(stop_what_goes_on_behind(&exe, std::time::Duration::ZERO));
        other.join().unwrap();
        assert!(!stop.exists());
        let _ = std::fs::remove_dir_all(&app);
    }
}
