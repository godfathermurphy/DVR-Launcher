use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) const BACKUP: &str = "arabic-mod-backup";
pub(crate) const RETAIL: &str = "b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93";
const SHORT: usize = 16;

fn replace_all(data: &mut [u8], from: &[u8], to: &[u8]) -> usize {
    debug_assert_eq!(from.len(), to.len());
    let mut count = 0;
    let mut at = 0;
    while at + from.len() <= data.len() {
        if &data[at..at + from.len()] == from {
            data[at..at + from.len()].copy_from_slice(to);
            count += 1;
            at += from.len();
        } else {
            at += 1;
        }
    }
    count
}

fn is_hash(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub(crate) fn patched(port: &[u8], arabic: &str) -> Option<Vec<u8>> {
    if !is_hash(arabic) || arabic == RETAIL {
        return None;
    }
    let mut out = port.to_vec();
    if replace_all(&mut out, RETAIL.as_bytes(), arabic.as_bytes()) == 0 {
        return None;
    }
    replace_all(
        &mut out,
        &RETAIL.as_bytes()[..SHORT],
        &arabic.as_bytes()[..SHORT],
    );
    Some(out)
}

pub(crate) fn game_hash(game_exe: &Path) -> Option<String> {
    let mut hasher = blake3::Hasher::new();
    hasher
        .update_reader(std::fs::File::open(game_exe).ok()?)
        .ok()?;
    Some(hasher.finalize().to_hex().to_string())
}

#[cfg(test)]
#[test]
#[ignore]
fn the_retail_game_has_the_hash_vodka_knows() {
    let exe = std::env::var("DVR_GAME_EXE").unwrap();
    assert_eq!(game_hash(Path::new(&exe)).as_deref(), Some(RETAIL));
}

fn stamp_of(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let at = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some(format!("{}:{at}", meta.len()))
}

pub(crate) fn core_name(exe: &Path) -> Option<PathBuf> {
    let stem = exe.file_stem()?.to_str()?;
    Some(exe.with_file_name(format!("{stem}-ar-core.exe")))
}

pub(crate) enum Arabic {
    Plain,
    Core(PathBuf),
    Made { core: PathBuf, again: bool },
}

pub(crate) fn prepare(exe: &Path, game_dir: &Path) -> Result<Arabic, String> {
    if !game_translated(game_dir) {
        return Ok(Arabic::Plain);
    }
    let game_exe = game_dir.join(crate::launcher::EXE_NAME);
    let game_stamp = stamp_of(&game_exe).ok_or_else(|| {
        crate::i18n::localize(msg_str!(
            "The game's program is missing from the game folder."
        ))
    })?;
    let core = core_name(exe).ok_or_else(|| "bad program name".to_owned())?;
    let mark = core.with_extension("dvr");
    let port_stamp = stamp_of(exe).unwrap_or_default();
    let want_prefix = format!("{port_stamp}|{game_stamp}|");
    let mut again = false;
    if let Ok(text) = std::fs::read_to_string(&mark) {
        if let Some(rest) = text.trim().strip_prefix(&want_prefix) {
            if rest == "plain" {
                return Ok(Arabic::Plain);
            }
            if core.is_file() {
                return Ok(Arabic::Core(core));
            }
            again = true;
        }
    }
    let arabic = game_hash(&game_exe).ok_or_else(|| {
        crate::i18n::localize(msg_str!(
            "The game's program is missing from the game folder."
        ))
    })?;
    let port = std::fs::read(exe).map_err(|e| e.to_string())?;
    let Some(bytes) = patched(&port, &arabic) else {
        let _ = std::fs::write(&mark, format!("{want_prefix}plain"));
        return Ok(Arabic::Plain);
    };
    let temporary = core.with_extension("tmp");
    std::fs::write(&temporary, &bytes).map_err(|e| e.to_string())?;
    if let Err(error) = std::fs::rename(&temporary, &core) {
        let _ = std::fs::remove_file(&temporary);
        return Err(crate::i18n::localize(&msg!(
            "Could not make the Arabic copy of the port ({error}). Close the game if it is still running, then press Play again."
        )));
    }
    let _ = std::fs::write(&mark, format!("{want_prefix}{arabic}"));
    Ok(Arabic::Made { core, again })
}

pub(crate) fn game_translated(game_dir: &Path) -> bool {
    game_dir.join(BACKUP).join("state.json").is_file()
}

#[derive(serde::Serialize, Debug, Clone, PartialEq, Eq)]
pub(crate) struct Translation {
    pub translated: bool,
    pub ready: bool,
    pub broken: bool,
    pub menus: &'static str,
}

pub(crate) fn translation(game_dir: &Path) -> Translation {
    let path = game_dir.join(BACKUP).join("state.json");
    let translated = path.is_file();
    let state: Option<serde_json::Value> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(text.trim_start_matches('\u{feff}')).ok());
    let text = |name: &str| {
        state
            .as_ref()
            .and_then(|s| s.get(name))
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
    };
    Translation {
        translated,
        ready: translated,
        broken: state
            .as_ref()
            .and_then(|s| s.get("busy"))
            .is_some_and(|busy| !busy.is_null()),
        menus: if text("ui").as_deref() == Some("en") {
            "en"
        } else {
            "ar"
        },
    }
}

pub(crate) fn forget_cores(exe: &Path) {
    if let Some(core) = core_name(exe) {
        let _ = std::fs::remove_file(core.with_extension("dvr"));
        let _ = std::fs::remove_file(&core);
    }
}

#[cfg(test)]
#[test]
fn the_translation_state_says_which_language_the_menus_are_in() {
    let root = std::env::temp_dir().join(format!("dvr-arabic-state-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(
        translation(&root),
        Translation {
            translated: false,
            ready: false,
            broken: false,
            menus: "ar"
        }
    );
    std::fs::create_dir_all(root.join(BACKUP)).unwrap();
    let state = root.join(BACKUP).join("state.json");
    std::fs::write(&state, "\u{feff}{\"version\":\"1.0.8-beta\",\"ui\":\"en\"}").unwrap();
    assert_eq!(
        translation(&root),
        Translation {
            translated: true,
            ready: true,
            broken: false,
            menus: "en"
        }
    );
    std::fs::write(&state, "{\"ui\":\"ar\",\"busy\":\"ui\"}").unwrap();
    assert_eq!(
        translation(&root),
        Translation {
            translated: true,
            ready: true,
            broken: true,
            menus: "ar"
        }
    );
    std::fs::write(&state, "not json").unwrap();
    assert_eq!(translation(&root).menus, "ar");
    assert!(translation(&root).translated);
    let exe = root.join("vodka.exe");
    let core = core_name(&exe).unwrap();
    std::fs::write(&core, b"MZ").unwrap();
    std::fs::write(core.with_extension("dvr"), b"x").unwrap();
    forget_cores(&exe);
    assert!(!core.exists() && !core.with_extension("dvr").exists());
    let _ = std::fs::remove_dir_all(&root);
}

pub(crate) fn through(runner: &Path, play: &Command) -> Command {
    let mut c = Command::new(runner);
    for (key, value) in play.get_envs() {
        match value {
            Some(value) => c.env(key, value),
            None => c.env_remove(key),
        };
    }
    if let Some(dir) = play.get_current_dir() {
        c.current_dir(dir);
    }
    c.args(play.get_args());
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_port_is_copied_with_the_translated_games_hash() {
        let arabic = "72cf8b80c3ac2303d3ea191511c5b8bb90b4b185bac79ed435104fb68560a382";
        let mut port = b"MZ..".to_vec();
        port.extend_from_slice(&RETAIL.as_bytes()[..SHORT]);
        port.extend_from_slice(b"....");
        port.extend_from_slice(RETAIL.as_bytes());
        port.extend_from_slice(b"..");
        let out = patched(&port, arabic).unwrap();
        assert_eq!(out.len(), port.len());
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains(arabic));
        assert!(text.contains(&arabic[..SHORT]));
        assert!(!text.contains(&RETAIL[..SHORT]));
        assert!(patched(b"MZ no hash here", arabic).is_none());
        assert!(patched(&port, RETAIL).is_none());
        assert!(patched(&port, "not a hash").is_none());
    }

    #[test]
    fn a_translated_game_gets_a_port_copy_once_and_a_plain_game_runs_as_is() {
        let root = std::env::temp_dir().join(format!("dvr-arabic-core-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (port, game) = (root.join("release"), root.join("game"));
        std::fs::create_dir_all(&port).unwrap();
        std::fs::create_dir_all(&game).unwrap();
        let exe = port.join("vodka.exe");
        let mut body = b"MZ".to_vec();
        body.extend_from_slice(RETAIL.as_bytes());
        std::fs::write(&exe, &body).unwrap();
        std::fs::write(game.join(crate::launcher::EXE_NAME), b"translated game").unwrap();
        assert!(matches!(prepare(&exe, &game), Ok(Arabic::Plain)));
        std::fs::create_dir_all(game.join(BACKUP)).unwrap();
        std::fs::write(game.join(BACKUP).join("state.json"), b"{}").unwrap();
        let Ok(Arabic::Made { core, again: false }) = prepare(&exe, &game) else {
            panic!("no Arabic copy")
        };
        assert_eq!(core, port.join("vodka-ar-core.exe"));
        let made = std::fs::read(&core).unwrap();
        let hash = game_hash(&game.join(crate::launcher::EXE_NAME)).unwrap();
        assert!(String::from_utf8_lossy(&made).contains(&hash));
        assert!(matches!(prepare(&exe, &game), Ok(Arabic::Core(_))));
        std::fs::remove_file(&core).unwrap();
        assert!(matches!(
            prepare(&exe, &game),
            Ok(Arabic::Made { again: true, .. })
        ));
        assert!(core.is_file());
        assert!(matches!(prepare(&exe, &game), Ok(Arabic::Core(_))));
        let larp = port.join("larp.exe");
        let mut cnf = b"MZ larpcity ".to_vec();
        for _ in 0..5 {
            cnf.extend_from_slice(RETAIL.as_bytes());
            cnf.extend_from_slice(b" build ");
        }
        std::fs::write(&larp, &cnf).unwrap();
        let Ok(Arabic::Made { core, .. }) = prepare(&larp, &game) else {
            panic!("LarpCity's larp.exe names the game's hash, so it gets an Arabic copy too")
        };
        assert_eq!(core, port.join("larp-ar-core.exe"));
        let plain = port.join("other.exe");
        std::fs::write(&plain, b"MZ no hash").unwrap();
        assert!(matches!(prepare(&plain, &game), Ok(Arabic::Plain)));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_arabic_copy_starts_with_the_ports_own_command() {
        let root = std::env::temp_dir().join(format!("dvr-arabic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (port, game) = (root.join("release"), root.join("game"));
        std::fs::create_dir_all(&port).unwrap();
        std::fs::create_dir_all(game.join(BACKUP)).unwrap();
        let exe = port.join("vodka.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        assert!(!game_translated(&game));
        std::fs::write(game.join(BACKUP).join("state.json"), b"{}").unwrap();
        assert!(game_translated(&game));
        let mut play = Command::new(&exe);
        play.env("LARP_CACHE_DIR", "C:/c")
            .arg("run")
            .arg("G:/game.exe");
        let c = through(&port.join("vodka-ar-core.exe"), &play);
        assert_eq!(c.get_program(), port.join("vodka-ar-core.exe").as_os_str());
        assert_eq!(c.get_args().count(), 2);
        assert!(c.get_envs().any(|(k, _)| k == "LARP_CACHE_DIR"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
