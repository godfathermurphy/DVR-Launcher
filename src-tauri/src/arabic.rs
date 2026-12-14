use std::path::{Path, PathBuf};
use std::process::Command;

pub(crate) const BACKUP: &str = "arabic-mod-backup";

pub(crate) fn game_translated(game_dir: &Path) -> bool {
    game_dir.join(BACKUP).join("state.json").is_file()
}

pub(crate) fn runner_beside(exe: &Path) -> Option<PathBuf> {
    let stem = exe.file_stem()?.to_str()?.to_ascii_lowercase();
    if !matches!(stem.as_str(), "vodka" | "tequila" | "larp") {
        return None;
    }
    let ext = exe.extension().map(|e| e.to_string_lossy().into_owned());
    let name = match ext {
        Some(ext) if !ext.is_empty() => format!("{stem}-ar.{ext}"),
        _ => format!("{stem}-ar"),
    };
    let runner = exe.with_file_name(name);
    runner.is_file().then_some(runner)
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
    fn the_translated_game_starts_through_the_arabic_runner() {
        let root = std::env::temp_dir().join(format!("dvr-arabic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (port, game) = (root.join("release"), root.join("game"));
        std::fs::create_dir_all(&port).unwrap();
        std::fs::create_dir_all(game.join(BACKUP)).unwrap();
        let exe = port.join("vodka.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        assert!(!game_translated(&game));
        assert_eq!(runner_beside(&exe), None);
        std::fs::write(game.join(BACKUP).join("state.json"), b"{}").unwrap();
        std::fs::write(port.join("vodka-ar.exe"), b"MZ").unwrap();
        assert!(game_translated(&game));
        assert_eq!(runner_beside(&exe), Some(port.join("vodka-ar.exe")));
        assert_eq!(runner_beside(&port.join("victory.exe")), None);
        let mut play = Command::new(&exe);
        play.env("LARP_CACHE_DIR", "C:/c")
            .arg("run")
            .arg("G:/game.exe");
        let c = through(&port.join("vodka-ar.exe"), &play);
        assert_eq!(c.get_program(), port.join("vodka-ar.exe").as_os_str());
        assert_eq!(c.get_args().count(), 2);
        assert!(c.get_envs().any(|(k, _)| k == "LARP_CACHE_DIR"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
