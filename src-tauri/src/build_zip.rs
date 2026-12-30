use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

const MAX_EXPANDED_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_LINK_BYTES: u64 = 4096;

pub(crate) fn valid_component(part: &str) -> bool {
    let stem = part
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !part.is_empty()
        && part != "."
        && part != ".."
        && !part.ends_with([' ', '.'])
        && !part
            .chars()
            .any(|ch| ch.is_control() || "<>:\"/\\|?*".contains(ch))
        && !matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|number| {
                matches!(
                    number,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
}

pub(crate) fn entry_parts(name: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    for (index, part) in name.split(['/', '\\']).enumerate() {
        if part == "." || (index > 0 && part.is_empty()) {
            continue;
        }
        if !valid_component(part) {
            return None;
        }
        parts.push(part);
    }
    Some(parts)
}

#[derive(Debug, PartialEq)]
pub enum Extracted {
    Program(PathBuf),
    Source,
}

pub fn extract(input: &Path, destination: &Path, names: &[&str]) -> Result<Extracted, String> {
    extract_update(input, destination, names, None)
}

pub fn extract_update(
    input: &Path,
    destination: &Path,
    names: &[&str],
    installed: Option<&Path>,
) -> Result<Extracted, String> {
    let file = File::open(input).map_err(|error| error.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    fs::create_dir(destination).map_err(|error| error.to_string())?;
    let result = extract_contents(&mut zip, destination, names, installed);
    if result.is_err() {
        let _ = fs::remove_dir_all(destination);
    }
    result.map_err(|error| error.to_string())
}

fn extract_contents(
    zip: &mut zip::ZipArchive<File>,
    destination: &Path,
    names: &[&str],
    installed: Option<&Path>,
) -> io::Result<Extracted> {
    if zip.len() > 50_000 {
        return Err(io::Error::other(msg_str!(
            "The build ZIP contains too many entries."
        )));
    }
    let mut remaining = MAX_EXPANDED_BYTES;
    let mut executables = Vec::new();
    let mut bundles = Vec::new();
    let mut scripts = Vec::new();
    let mut manifest = false;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        let raw = entry.name()?.into_owned();
        let parts = match entry_parts(&raw) {
            Some(parts) if !parts.is_empty() => parts,
            Some(_) if entry.is_dir() => continue,
            _ => {
                let entry: String = raw.chars().filter(|ch| !ch.is_control()).collect();
                return Err(io::Error::other(msg!(
                    "The build ZIP contains an unsafe file path: {entry}"
                )));
            }
        };
        let name = parts.join("/");
        let relative: PathBuf = parts.iter().collect();
        let output = destination.join(&relative);
        if relative
            .file_name()
            .is_some_and(|file| file == "Cargo.toml")
            && relative.components().count() <= 2
        {
            manifest = true;
        }
        if entry.is_symlink() {
            let mut target = String::new();
            io::Read::read_to_string(
                &mut io::Read::take(&mut entry, MAX_LINK_BYTES + 1),
                &mut target,
            )?;
            let long = target.len() as u64 > MAX_LINK_BYTES;
            let target = target.trim();
            if long
                || target.is_empty()
                || target.starts_with('/')
                || !target.split('/').all(valid_component)
            {
                return Err(io::Error::other(msg_str!(
                    "The build ZIP contains an unsafe symbolic link."
                )));
            }
            fs::create_dir_all(output.parent().expect("a link has a parent"))?;
            #[cfg(unix)]
            std::os::unix::fs::symlink(target, &output)?;
            continue;
        }
        if entry.is_dir() {
            if name.ends_with(".app") {
                bundles.push(relative.clone());
            }
            fs::create_dir_all(output)?;
            continue;
        }
        if entry.size() > remaining {
            return Err(io::Error::other(msg_str!(
                "The extracted build exceeds 8 GiB."
            )));
        }
        fs::create_dir_all(output.parent().expect("extracted file has a parent"))?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output)?;
        let written = io::copy(&mut io::Read::take(&mut entry, remaining + 1), &mut file)?;
        remaining = remaining
            .checked_sub(written)
            .ok_or_else(|| io::Error::other(msg_str!("The extracted build exceeds 8 GiB.")))?;
        let extension = relative
            .extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase());
        let library = extension
            .as_deref()
            .is_some_and(|ext| LIBRARY_EXTENSIONS.contains(&ext));
        let executable = extension.as_deref() == Some("exe")
            || (!library
                && crate::platform::binary_kind(&output) != crate::platform::Binary::Unknown);
        if executable {
            crate::platform::make_executable(&output);
            executables.push(relative);
        } else if relative.components().count() <= 2
            && relative.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat")
            })
        {
            scripts.push(relative);
        }
    }
    crate::platform::clear_quarantine(destination);
    let mut victory = executables.iter().filter(|path| is_victory(path));
    let named = (!manifest && executables.len() > 1)
        .then(|| {
            main_program(&executables, names)
                .or_else(|| started_by_script(destination, &scripts, &executables))
                .or_else(|| sharing_a_word(&executables, names))
        })
        .flatten();
    let chosen = match (
        victory.next(),
        victory.next(),
        executables.as_slice(),
        named,
    ) {
        (Some(exe), None, _, _) => Ok(Extracted::Program(exe.clone())),
        (None, None, [exe], _) if !manifest => Ok(Extracted::Program(exe.clone())),
        (None, None, [], _) if bundles.len() == 1 => Ok(Extracted::Program(bundles[0].clone())),
        (None, None, _, Some(exe)) => Ok(Extracted::Program(exe)),
        _ if manifest => Ok(Extracted::Source),
        (None, None, [], _) if bundles.is_empty() => {
            Err(io::Error::other(msg_str!("The ZIP contains no program.")))
        }
        (None, None, [], _) => Err(io::Error::other(msg_str!(
            "The ZIP contains multiple possible launch programs."
        ))),
        _ => Err(io::Error::other(msg_str!(
            "The ZIP contains multiple possible launch executables."
        ))),
    };
    let is_port = |path: &Path| crate::dvr_mod_install::Family::of(path).is_some();
    let picked_a_port = matches!(&chosen, Ok(Extracted::Program(exe)) if is_port(exe));
    let same_as_installed = installed
        .filter(|path| !manifest && !picked_a_port && is_port(path))
        .and_then(|path| executables.iter().find(|exe| same_file(exe, path)));
    let chosen = match same_as_installed {
        Some(exe) => Extracted::Program(exe.clone()),
        None => match chosen {
            Err(error) => Extracted::Program(last_guess(&executables, names).ok_or(error)?),
            chosen => chosen?,
        },
    };
    if let Extracted::Program(exe) = &chosen {
        crate::platform::make_executable(&destination.join(exe));
    }
    Ok(chosen)
}

fn same_file(a: &Path, b: &Path) -> bool {
    let key = |path: &Path| {
        path.to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase()
    };
    key(a) == key(b)
}

const LIBRARY_EXTENSIONS: &[&str] = &["dll", "dylib", "so", "sys", "ocx"];

const TOOL_WORDS: &[&str] = &[
    "test",
    "tests",
    "unittest",
    "bench",
    "benchmark",
    "updater",
    "update",
    "crash",
    "crashpad",
    "crashhandler",
    "crashreporter",
    "reporter",
    "helper",
    "setup",
    "install",
    "installer",
    "uninstall",
    "uninstaller",
    "redist",
    "vcredist",
    "dxsetup",
    "elevate",
    "server",
    "dedicated",
];

const NAME_ENDS: &[&str] = &[
    "win", "windows", "win32", "win64", "x64", "x86", "amd64", "arm64", "portable", "setup",
    "release", "build", "alpha", "beta",
];

fn name_words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut previous_lower = false;
    for ch in name.chars() {
        if !ch.is_ascii_alphanumeric() {
            words.push(String::new());
            previous_lower = false;
            continue;
        }
        if ch.is_ascii_uppercase() && previous_lower {
            words.push(String::new());
        }
        previous_lower = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        words
            .last_mut()
            .expect("never empty")
            .push(ch.to_ascii_lowercase());
    }
    words.retain(|word| !word.is_empty());
    words
}

fn ends_name(word: &str) -> bool {
    let versioned = word.starts_with(|c: char| c.is_ascii_digit())
        || (word.starts_with('v') && word[1..].starts_with(|c: char| c.is_ascii_digit()));
    versioned || NAME_ENDS.contains(&word)
}

pub(crate) fn product(name: &str) -> String {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .take_while(|word| !ends_name(word))
        .collect()
}

fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn is_tool(path: &Path) -> bool {
    name_words(&stem(path))
        .iter()
        .any(|word| TOOL_WORDS.contains(&word.as_str()) || word.starts_with("unins"))
}

pub(crate) fn main_program(executables: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    let names: Vec<String> = names
        .iter()
        .map(|name| product(name))
        .filter(|name| name.len() >= 3)
        .collect();
    let programs: Vec<&PathBuf> = executables.iter().filter(|path| !is_tool(path)).collect();
    if let [only] = programs.as_slice() {
        return Some((*only).clone());
    }
    let runtimes: Vec<&PathBuf> = programs
        .iter()
        .copied()
        .filter(|path| crate::dvr_mod_install::Family::of(path).is_some())
        .collect();
    if let [only] = runtimes.as_slice() {
        return Some((*only).clone());
    }
    let plain = runtimes.iter().find(|path| {
        let name = stem(path).to_ascii_lowercase();
        runtimes.iter().all(|other| {
            let other_name = stem(other).to_ascii_lowercase();
            let (Some(folder), Some(other_folder)) = (path.parent(), other.parent()) else {
                return false;
            };
            *path == other
                || other_folder.starts_with(folder)
                    && other_name
                        .strip_prefix(&name)
                        .is_some_and(|rest| rest.starts_with(['-', '_', '.']))
        })
    });
    if let Some(plain) = plain {
        return Some((*plain).clone());
    }
    let squashed = |path: &PathBuf| -> String {
        stem(path)
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let named: Vec<&PathBuf> = programs
        .iter()
        .copied()
        .filter(|path| {
            let squashed = squashed(path);
            names.iter().any(|name| squashed.contains(name.as_str()))
        })
        .collect();
    if named.is_empty() {
        return None;
    }
    let rank = |path: &PathBuf| {
        let words = name_words(&stem(path));
        let front_end = words
            .iter()
            .any(|word| matches!(word.as_str(), "launcher" | "gui" | "frontend"));
        let exact = names.contains(&squashed(path));
        let runtime = crate::dvr_mod_install::Family::of(path).is_some();
        (path.components().count(), !runtime, !front_end, !exact)
    };
    let best = named.iter().map(|path| rank(path)).min()?;
    match named
        .iter()
        .filter(|path| rank(path) == best)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [only] => Some((**only).clone()),
        _ => None,
    }
}

fn started_by_script(
    destination: &Path,
    scripts: &[PathBuf],
    executables: &[PathBuf],
) -> Option<PathBuf> {
    let key = |path: &Path| {
        path.to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase()
    };
    let mut found: Vec<&PathBuf> = Vec::new();
    for script in scripts {
        let full = destination.join(script);
        if !full
            .metadata()
            .is_ok_and(|metadata| metadata.len() <= 128 * 1024)
        {
            continue;
        }
        let Ok(bytes) = fs::read(&full) else {
            continue;
        };
        let folder = script.parent().unwrap_or(Path::new(""));
        for named in script_programs(&String::from_utf8_lossy(&bytes)) {
            let wanted = key(&folder.join(&named));
            if let Some(exe) = executables.iter().find(|exe| key(exe) == wanted) {
                if !found.contains(&exe) {
                    found.push(exe);
                }
            }
        }
    }
    match found.as_slice() {
        [only] => Some((*only).clone()),
        _ => None,
    }
}

fn script_programs(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines() {
        let line = line.trim_start().trim_start_matches('@');
        let lower = line.to_ascii_lowercase();
        if lower == "rem" || lower.starts_with("rem ") || lower.starts_with("::") {
            continue;
        }
        let mut from = 0;
        while let Some(at) = lower[from..].find(".exe") {
            let end = from + at + 4;
            from = end;
            if lower[end..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '.' || c == '_')
            {
                continue;
            }
            let start = lower[..end]
                .rfind(|c: char| {
                    matches!(
                        c,
                        '"' | '\'' | ' ' | '\t' | '=' | '(' | '>' | '<' | '|' | '&'
                    )
                })
                .map_or(0, |at| at + 1);
            let mut path = lower[start..end].to_owned();
            for prefix in ["%~dp0", "%cd%"] {
                if let Some(rest) = path.strip_prefix(prefix) {
                    path = rest.to_owned();
                }
            }
            let path = path.replace('\\', "/");
            let mut path = path.as_str();
            loop {
                let rest = path.trim_start_matches('/');
                let rest = rest.strip_prefix("./").unwrap_or(rest);
                if rest == path {
                    break;
                }
                path = rest;
            }
            if path.is_empty()
                || path.contains(['%', ':'])
                || path.split('/').any(|part| part == "..")
            {
                continue;
            }
            found.push(path.to_owned());
        }
    }
    found
}

fn sharing_a_word(executables: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    let words: Vec<String> = names
        .iter()
        .flat_map(|name| {
            name_words(name)
                .into_iter()
                .take_while(|word| !ends_name(word))
        })
        .filter(|word| word.len() >= 4)
        .collect();
    let matching: Vec<&PathBuf> = executables
        .iter()
        .filter(|path| !is_tool(path))
        .filter(|path| {
            name_words(&stem(path))
                .iter()
                .any(|word| words.contains(word))
        })
        .collect();
    match matching.as_slice() {
        [only] => Some((*only).clone()),
        _ => None,
    }
}

fn last_guess(executables: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    beside_an_added_engine(executables, names).or_else(|| named_as_the_app(executables, names))
}

fn beside_an_added_engine(executables: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    let engines: Vec<PathBuf> = executables
        .iter()
        .filter(|path| !is_tool(path) && crate::dvr_mod_install::Family::of(path).is_some())
        .cloned()
        .collect();
    let native_part = |front: &Path, part: &Path| {
        let (Some(folder), Some(below)) = (front.parent(), part.parent()) else {
            return false;
        };
        below != folder
            && below.starts_with(folder)
            && stem(part)
                .to_ascii_lowercase()
                .strip_prefix(&stem(front).to_ascii_lowercase())
                .is_some_and(|rest| matches!(rest, "-native" | "_native" | ".native"))
    };
    let own: Vec<PathBuf> = engines
        .iter()
        .filter(|path| {
            !engines
                .iter()
                .any(|other| native_part(path, other) || native_part(other, path))
        })
        .cloned()
        .collect();
    if own.is_empty() || own.len() == engines.len() {
        return None;
    }
    main_program(&own, names)
}

fn named_as_the_app(executables: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    if executables
        .iter()
        .any(|path| crate::dvr_mod_install::Family::of(path).is_some())
    {
        return None;
    }
    let names: Vec<String> = names.iter().map(|name| product(name)).collect();
    let apps: Vec<&PathBuf> = executables
        .iter()
        .filter(|path| {
            let words = name_words(&stem(path));
            matches!(words.split_last(), Some((last, front))
                if last == "app" && !front.is_empty() && names.contains(&front.concat()))
        })
        .collect();
    match apps.as_slice() {
        [only] => Some((*only).clone()),
        _ => None,
    }
}

pub fn is_victory(executable: &Path) -> bool {
    executable
        .file_stem()
        .is_some_and(|name| name.eq_ignore_ascii_case("victory"))
}

pub fn launch_defaults(directory: &Path) -> Vec<(String, String)> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut scripts: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            (name.starts_with("play-") && name.ends_with(".cmd")).then_some(path)
        })
        .collect();
    scripts.sort();
    let [script] = scripts.as_slice() else {
        return Vec::new();
    };
    if !script
        .metadata()
        .is_ok_and(|metadata| metadata.len() <= 128 * 1024)
    {
        return Vec::new();
    }
    let Ok(contents) = fs::read_to_string(script) else {
        return Vec::new();
    };
    contents
        .lines()
        .filter_map(|line| {
            let (guard, assignment) = line
                .trim()
                .strip_prefix("if not defined ")?
                .split_once(" set \"")?;
            let (name, value) = assignment.strip_suffix('"')?.split_once('=')?;
            (guard == name
                && name.starts_with("VICTORY_")
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte)))
            .then(|| (name.to_owned(), value.to_owned()))
        })
        .collect()
}

pub fn batch_defaults(directory: &Path) -> Vec<(String, String)> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut found: Vec<Vec<(String, String)>> = entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".bat")
        })
        .filter(|entry| {
            entry
                .metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 128 * 1024)
        })
        .filter_map(|entry| fs::read_to_string(entry.path()).ok())
        .map(|text| parse_batch_defaults(&text))
        .filter(|settings| !settings.is_empty())
        .collect();
    if found.len() == 1 {
        found.remove(0)
    } else {
        Vec::new()
    }
}

fn parse_batch_defaults(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim_end_matches('\r');
            let assignment = line.strip_prefix("set \"")?.strip_suffix('"')?;
            let (name, value) = assignment.split_once('=')?;
            (name.starts_with("VICTORY_")
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
                && !value.is_empty()
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte)))
            .then(|| (name.to_owned(), value.to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_forks_top_level_victory_settings_are_read_and_its_profile_blocks_are_not() {
        let text = [
            "@echo off",
            "set \"VICTORY_LOG=info\"",
            "set \"VICTORY_FSR_PC=1\"",
            "set \"VICTORY_FRAMEGEN_AHEAD=1\"",
            "set \"VICTORY_FIDELITYFX_FRAMEGEN=%XEN_FRAMEGEN%\"",
            "set \"VICTORY_KBM_PC=1\"",
            "set \"VICTORY_SKIP_PIPELINES=240cb516c1af0bc3\"",
            "if /I \"%XEN_PROFILE%\"==\"safe\" (",
            "    set \"VICTORY_VSYNC=1\"",
            ")",
            "set \"FG_LABEL=ON\"",
        ]
        .join("\r\n");
        assert_eq!(
            parse_batch_defaults(&text),
            vec![
                ("VICTORY_LOG".to_string(), "info".to_string()),
                ("VICTORY_FSR_PC".to_string(), "1".to_string()),
                ("VICTORY_FRAMEGEN_AHEAD".to_string(), "1".to_string()),
                ("VICTORY_KBM_PC".to_string(), "1".to_string()),
                (
                    "VICTORY_SKIP_PIPELINES".to_string(),
                    "240cb516c1af0bc3".to_string()
                ),
            ]
        );
    }

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn a_release_with_tools_and_tests_beside_its_program_starts_the_one_named_like_it() {
        let top = "OpenScarlett-v0.6.0-alpha-win64";
        let files: Vec<String> = [
            "dxc.exe",
            "gdk_3d_scene.exe",
            "openscarlett.exe",
            "OpenScarlettLauncher.exe",
            "ScarlettArena.exe",
            "SimpleTriangle_GDKX.exe",
            "test_launcher_updater.exe",
            "test_gdk_live.exe",
        ]
        .iter()
        .map(|file| format!("{top}/{file}"))
        .collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let names = [
            "OpenScarlett",
            "OpenScarlett",
            "OpenScarlett-v0.6.0-alpha-win64.zip",
        ];
        assert_eq!(
            main_program(&paths(&files), &names),
            Some(PathBuf::from(format!("{top}/OpenScarlettLauncher.exe")))
        );
        assert_eq!(
            main_program(&paths(&files), &[top]),
            Some(PathBuf::from(format!("{top}/OpenScarlettLauncher.exe")))
        );
        assert_eq!(
            main_program(
                &paths(&[
                    "Game.exe",
                    "unins000.exe",
                    "CrashReporter.exe",
                    "updater.exe"
                ]),
                &["Other"]
            ),
            Some(PathBuf::from("Game.exe"))
        );
        assert_eq!(
            main_program(&paths(&["bin/Furr.exe", "Furr.exe"]), &["Furr"]),
            Some(PathBuf::from("Furr.exe"))
        );
        assert_eq!(
            main_program(&paths(&["FurrEditor.exe", "Furr.exe"]), &["Furr"]),
            Some(PathBuf::from("Furr.exe"))
        );
        assert_eq!(
            main_program(&paths(&["alpha.exe", "beta.exe"]), &["Other"]),
            None
        );
        assert_eq!(
            main_program(&paths(&["FooLauncher.exe", "Foo-gui.exe"]), &["Foo"]),
            None
        );
        assert_eq!(
            main_program(
                &paths(&["Whiskey.exe", "bin/larp.exe"]),
                &["whiskey", "Whiskey"]
            ),
            Some(PathBuf::from("bin/larp.exe"))
        );
        assert_eq!(
            main_program(
                &paths(&[
                    "app/vodka-znver5.exe",
                    "app/vodka.exe",
                    "app/vodka-launcher.exe"
                ]),
                &["vodka-rdna", "vodka-rdna-win64.zip"]
            ),
            Some("app/vodka.exe".into())
        );
        assert_eq!(
            main_program(&paths(&["vodka-launcher.exe", "vodka.exe"]), &["vodka"]),
            Some(PathBuf::from("vodka.exe"))
        );
        for files in [
            &[
                "mandy-launcher.exe",
                "leonida.exe",
                "scripts/native/leonida-native.exe",
                "scripts/native/make-pack.exe",
            ][..],
            &[
                "scripts/native/leonida-native.exe",
                "leonida.exe",
                "mandy-launcher.exe",
            ][..],
        ] {
            assert_eq!(
                main_program(&paths(files), &["mandy", "Mandy", "mandy-win64.zip"]),
                Some(PathBuf::from("leonida.exe")),
                "a second engine in a folder below is not the port's main program"
            );
        }
    }

    #[test]
    fn an_update_keeps_the_program_the_port_is_played_with() {
        let root = std::env::temp_dir().join(format!("dvr-zip-update-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip = |name: &str, files: &[&str]| {
            let archive = root.join(name);
            let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
            for file in files {
                writer
                    .start_file(*file, zip::write::SimpleFileOptions::default())
                    .unwrap();
                writer.write_all(b"MZ").unwrap();
            }
            writer.finish().unwrap();
            archive
        };
        let open = |name: &str, files: &[&str], installed: Option<&str>| {
            extract_update(
                &zip(name, files),
                &root.join(format!("{name}-out")),
                &["mandy", "mandy-win64.zip"],
                installed.map(Path::new),
            )
        };
        let two = &[
            "mandy-launcher.exe",
            "stable/leonida.exe",
            "native/leonida-native.exe",
        ];
        assert_eq!(
            open("a.zip", two, Some("stable\\Leonida.exe")),
            Ok(Extracted::Program("stable/leonida.exe".into()))
        );
        assert_eq!(
            open("b.zip", two, None),
            Ok(Extracted::Program("mandy-launcher.exe".into()))
        );
        assert_eq!(
            open(
                "c.zip",
                &["one.exe", "two.exe", "leonida.exe", "x/leonida.exe"],
                Some("leonida.exe")
            ),
            Ok(Extracted::Program("leonida.exe".into()))
        );
        assert_eq!(
            open(
                "d.zip",
                &["mandy-launcher.exe", "vodka.exe"],
                Some("leonida.exe")
            ),
            Ok(Extracted::Program("vodka.exe".into()))
        );
        assert_eq!(
            open(
                "e.zip",
                &["mandy-launcher.exe", "helper.exe"],
                Some("leonida.exe")
            ),
            Ok(Extracted::Program("mandy-launcher.exe".into()))
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_port_with_a_second_engine_added_starts_its_own() {
        let aetos = &[
            "bin/larp.exe",
            "bin/tequila.exe",
            "bin/native/tequila-native.exe",
        ][..];
        let names = &["Aetos", "Aetos-1.9.26-win64.zip"][..];
        assert_eq!(main_program(&paths(aetos), names), None);
        assert_eq!(
            last_guess(&paths(aetos), names),
            Some("bin/larp.exe".into())
        );
        let turned: Vec<&str> = aetos.iter().rev().copied().collect();
        assert_eq!(
            last_guess(&paths(&turned), names),
            Some("bin/larp.exe".into())
        );
        for (files, wanted) in [
            (
                &[
                    "victory.exe",
                    "vodka.exe",
                    "native/vodka-native.exe",
                    "Front.exe",
                ][..],
                Some("victory.exe"),
            ),
            (
                &[
                    "bin/larp.exe",
                    "bin/larp-avx2.exe",
                    "bin/tequila.exe",
                    "bin/native/tequila-native.exe",
                ],
                Some("bin/larp.exe"),
            ),
            (&["bin/larp.exe", "bin/tequila.exe"], None),
            (
                &["bin/larp.exe", "bin/tequila.exe", "bin/tequila-native.exe"],
                None,
            ),
            (&["tequila.exe", "native/tequila-native.exe"], None),
            (&["alpha.exe", "beta.exe"], None),
        ] {
            assert_eq!(
                last_guess(&paths(files), names),
                wanted.map(PathBuf::from),
                "{files:?}"
            );
        }
    }

    #[test]
    fn a_port_whose_front_end_is_called_its_app_starts_it() {
        let names = &["nyxia", "nyxia-v0.1.0-alpha.7-windows-x86_64.zip"][..];
        let files = &["nyxia-app.exe", "nyxia-pack.exe"][..];
        assert_eq!(main_program(&paths(files), names), None);
        assert_eq!(
            last_guess(&paths(files), names),
            Some("nyxia-app.exe".into())
        );
        for (files, wanted) in [
            (&["NyxiaPack.exe", "NyxiaApp.exe"][..], Some("NyxiaApp.exe")),
            (&["other-app.exe", "nyxia-pack.exe"], None),
            (&["app.exe", "nyxia-pack.exe"], None),
            (&["a/nyxia-app.exe", "b/nyxia-app.exe"], None),
            (&["nyxia-app.exe", "larp.exe", "vodka.exe"], None),
            (&["nyxia-pack.exe", "nyxia-tool.exe"], None),
        ] {
            assert_eq!(
                last_guess(&paths(files), names),
                wanted.map(PathBuf::from),
                "{files:?}"
            );
        }
    }

    #[test]
    fn a_guess_never_replaces_the_engine_a_player_already_uses() {
        let root = std::env::temp_dir().join(format!("dvr-zip-guess-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("Aetos-1.9.26-win64.zip");
        let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
        for file in [
            "bin/larp.exe",
            "bin/tequila.exe",
            "bin/native/tequila-native.exe",
        ] {
            writer
                .start_file(file, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(b"MZ").unwrap();
        }
        writer.finish().unwrap();
        for (at, installed, wanted) in [
            ("new", None, "bin/larp.exe"),
            ("classic", Some("bin/larp.exe"), "bin/larp.exe"),
            ("native", Some("bin/tequila.exe"), "bin/tequila.exe"),
        ] {
            assert_eq!(
                extract_update(
                    &archive,
                    &root.join(at),
                    &["Aetos", "Aetos-1.9.26-win64.zip"],
                    installed.map(Path::new),
                ),
                Ok(Extracted::Program(wanted.into())),
                "{at}"
            );
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_batch_scripts_programs_are_read_relative_to_its_folder() {
        let text = [
            r"@rem runs bin\old.exe",
            r":: tools\other.exe",
            "@echo off",
            r#"set "WSX_BOOTSTRAP=%~dp0bin\wsx_bootstrap.exe""#,
            r#"start "" "%WSX_BOOTSTRAP%" --sample"#,
            r".\Game.EXE -windowed",
            "copy game.exe.config backup",
            r"%~dp0..\outside.exe",
            r"%APPDATA%\x\elsewhere.exe",
            r"C:\Windows\notepad.exe",
        ]
        .join("\r\n");
        assert_eq!(
            script_programs(&text),
            ["bin/wsx_bootstrap.exe", "game.exe"]
        );
    }

    #[test]
    fn a_release_whose_programs_are_not_named_like_it_starts_the_one_its_script_or_name_says() {
        let root =
            std::env::temp_dir().join(format!("vilauncher-build-zip-named-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        let options = zip::write::SimpleFileOptions::default();
        let zip = |name: &str, files: &[(&str, &[u8])]| {
            let archive = root.join(name);
            let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
            for (file, bytes) in files {
                writer.start_file(*file, options).unwrap();
                writer.write_all(bytes).unwrap();
            }
            writer.finish().unwrap();
            archive
        };
        let script: &[u8] = b"@echo off\r\nset \"WSX_BOOTSTRAP=%~dp0bin\\wsx_bootstrap.exe\"\r\nif not exist \"%WSX_BOOTSTRAP%\" exit /b 1\r\nstart \"\" \"%WSX_BOOTSTRAP%\" --sample\r\n";
        let any = zip(
            "any.zip",
            &[
                ("bin/d3d12_xs.dll", b"MZ"),
                ("bin/wsx_bootstrap.exe", b"MZ"),
                ("bin/wsx_graphics_probe.exe", b"MZ"),
                ("README.md", b"# AnyXboxSeries"),
                ("Start-SignalRun.cmd", script),
            ],
        );
        assert_eq!(
            extract(
                &any,
                &root.join("any"),
                &[
                    "anyxboxseries",
                    "AnyXboxSeries",
                    "AnyXboxSeries-v0.3.1-win-x64.zip"
                ]
            )
            .unwrap(),
            Extracted::Program(PathBuf::from("bin/wsx_bootstrap.exe"))
        );
        let bare = zip(
            "bare.zip",
            &[
                ("bin/wsx_bootstrap.exe", b"MZ"),
                ("bin/wsx_graphics_probe.exe", b"MZ"),
            ],
        );
        assert!(extract(&bare, &root.join("bare"), &["AnyXboxSeries"]).is_err());
        let layer = zip(
            "layer.zip",
            &[
                ("loader.exe", b"MZ"),
                ("scarlett_studio.exe", b"MZ"),
                ("scarlett_hook.dll", b"MZ"),
                ("titles/scarlett_tests/scarlett_tests.exe", b"MZ"),
                ("README.txt", b"Launch scarlett_studio.exe"),
            ],
        );
        assert_eq!(
            extract(
                &layer,
                &root.join("layer"),
                &[
                    "scarlett-layer",
                    "scarlett-layer",
                    "scarlett-layer-v0.69.0-pre-win64.zip"
                ]
            )
            .unwrap(),
            Extracted::Program(PathBuf::from("scarlett_studio.exe"))
        );
        fs::remove_dir_all(root).unwrap();
        assert_eq!(
            sharing_a_word(
                &paths(&["scarlett_studio.exe", "scarlett_viewer.exe"]),
                &["scarlett-layer"]
            ),
            None
        );
        assert_eq!(
            sharing_a_word(&paths(&["any.exe", "win64.exe"]), &["Any-v1-win64.zip"]),
            None
        );
    }

    #[test]
    fn imports_nested_victory_with_support_files_and_rejects_traversal() {
        let root =
            std::env::temp_dir().join(format!("vilauncher-build-zip-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let archive = root.join("build.zip");
        let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("cool_fox/victory.exe", options).unwrap();
        writer.write_all(b"fixture").unwrap();
        writer
            .start_file("cool_fox/Play-cool_fox.cmd", options)
            .unwrap();
        writer.write_all(b"if not defined VICTORY_RELAY set \"VICTORY_RELAY=2\"\n+if not defined VICTORY_DIR set \"VICTORY_DIR=%LOCALAPPDATA%\"\n").unwrap();
        writer.finish().unwrap();

        let destination = root.join("build");
        assert_eq!(
            extract(&archive, &destination, &[]).unwrap(),
            Extracted::Program(PathBuf::from("cool_fox/victory.exe"))
        );
        assert_eq!(
            launch_defaults(&destination.join("cool_fox")),
            [("VICTORY_RELAY".into(), "2".into())]
        );

        let source = root.join("source.zip");
        let mut writer = zip::ZipWriter::new(File::create(&source).unwrap());
        writer.start_file("tree-src/Cargo.toml", options).unwrap();
        writer.write_all(b"[workspace]\n").unwrap();
        writer
            .start_file("tree-src/.githooks/pre-commit", options)
            .unwrap();
        writer.write_all(b"#!/bin/sh\n").unwrap();
        writer
            .start_file("tree-src/launcher/build.sh", options)
            .unwrap();
        writer.write_all(b"#!/bin/sh\n").unwrap();
        writer.finish().unwrap();
        assert_eq!(
            extract(&source, &root.join("source"), &[]).unwrap(),
            Extracted::Source
        );

        let hooked = root.join("hooked.zip");
        let mut writer = zip::ZipWriter::new(File::create(&hooked).unwrap());
        writer.start_file("neo-src/Cargo.toml", options).unwrap();
        writer.write_all(b"[workspace]\n").unwrap();
        writer
            .start_file("neo-src/.githooks/pre-commit", options)
            .unwrap();
        writer.write_all(b"#!/bin/sh\n").unwrap();
        writer.finish().unwrap();
        assert_eq!(
            extract(&hooked, &root.join("hooked"), &[]).unwrap(),
            Extracted::Source
        );

        let release = root.join("release.zip");
        let mut writer = zip::ZipWriter::new(File::create(&release).unwrap());
        for file in [
            "Cool-1.0/cool.exe",
            "Cool-1.0/test_cool.exe",
            "Cool-1.0/crashpad_handler.exe",
        ] {
            writer.start_file(file, options).unwrap();
            writer.write_all(b"MZ").unwrap();
        }
        writer.finish().unwrap();
        assert_eq!(
            extract(&release, &root.join("release"), &["Cool"]).unwrap(),
            Extracted::Program(PathBuf::from("Cool-1.0/cool.exe"))
        );

        let malicious = root.join("unsafe.zip");
        let mut writer = zip::ZipWriter::new(File::create(&malicious).unwrap());
        writer.start_file("../escape.exe", options).unwrap();
        writer.finish().unwrap();
        assert!(extract(&malicious, &root.join("unsafe"), &[]).is_err());
        assert!(!root.join("unsafe").exists());
        assert!(!root.join("escape.exe").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn entry_paths_accept_windows_slashes_and_refuse_leaving_the_folder() {
        assert_eq!(
            entry_parts(r"shims\AcpHal.dll"),
            Some(vec!["shims", "AcpHal.dll"])
        );
        assert_eq!(
            entry_parts(r"titles\dummy_title\"),
            Some(vec!["titles", "dummy_title"])
        );
        assert_eq!(entry_parts("./game/run.exe"), Some(vec!["game", "run.exe"]));
        assert_eq!(entry_parts("./"), Some(vec![]));
        for unsafe_path in [
            "../escape.exe",
            r"..\escape.exe",
            r"game\..\..\escape.exe",
            "/etc/passwd",
            r"\Windows\evil.dll",
            r"\\server\share\x.exe",
            "C:/Windows/evil.dll",
            r"C:\Windows\evil.dll",
            "C:evil.exe",
            "game/NUL.txt",
        ] {
            assert_eq!(entry_parts(unsafe_path), None, "{unsafe_path}");
        }
    }

    #[test]
    fn a_link_with_an_endless_target_is_refused() {
        let root = std::env::temp_dir().join(format!("dvr-zip-link-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("link.zip");
        let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("port.exe", options).unwrap();
        writer.write_all(b"MZ").unwrap();
        writer
            .add_symlink("link", vec!["a"; 40_000].join("/"), options)
            .unwrap();
        writer.finish().unwrap();
        assert!(extract(&archive, &root.join("out"), &["port"]).is_err());
        assert!(!root.join("out").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_zip_with_windows_slashes_unpacks_into_its_folders() {
        let root = std::env::temp_dir().join(format!(
            "vilauncher-build-zip-slashes-{}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("layer-win64.zip");
        let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer
            .add_directory(r"titles\dummy_title\", options)
            .unwrap();
        for (file, body) in [
            (r"shims\kernelx.dll", &b"MZ"[..]),
            ("hook.dll", b"MZ"),
            ("layer.exe", b"MZ"),
        ] {
            writer.start_file(file, options).unwrap();
            writer.write_all(body).unwrap();
        }
        writer.finish().unwrap();
        let destination = root.join("layer");
        assert_eq!(
            extract(&archive, &destination, &["layer"]).unwrap(),
            Extracted::Program(PathBuf::from("layer.exe"))
        );
        assert!(destination.join("shims").join("kernelx.dll").is_file());
        assert!(destination.join("titles").join("dummy_title").is_dir());

        let traversal = root.join("traversal.zip");
        let mut writer = zip::ZipWriter::new(File::create(&traversal).unwrap());
        writer.start_file(r"..\escape.exe", options).unwrap();
        writer.finish().unwrap();
        let error = extract(&traversal, &root.join("traversal"), &[]).unwrap_err();
        assert!(error.contains(r"..\escape.exe"), "{error}");
        assert!(!root.join("traversal").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "reads the network"]
    fn the_newest_release_of_every_port_starts_its_own_program() {
        use crate::dvr_mod_install::Family;
        let list = std::env::var("DVR_PORTS").expect("a JSON list of repos");
        let repos: Vec<String> = serde_json::from_str(&fs::read_to_string(list).unwrap()).unwrap();
        let agent = ureq::AgentBuilder::new()
            .timeout(std::time::Duration::from_secs(20))
            .user_agent("DVR-Launcher")
            .build();
        let look = |repo: &str| -> Result<String, String> {
            let pc = crate::release::Pc::this(Some(26000));
            let Some(found) = crate::release::next(repo, &pc, None)? else {
                return Ok("no release".into());
            };
            let Some((asset, kind)) = crate::release::choose(&found.assets, &pc) else {
                return Ok(format!("{} nothing for Windows", found.tag));
            };
            if kind != crate::release::Kind::Zip {
                return Ok(format!("{} {} {kind:?}", found.tag, asset.name));
            }
            let size = match asset.size {
                0 => agent
                    .get(&asset.url)
                    .set("Range", "bytes=0-0")
                    .call()
                    .map_err(|error| error.to_string())?
                    .header("Content-Range")
                    .and_then(|range| range.rsplit('/').next()?.parse().ok())
                    .ok_or("no size")?,
                size => size,
            };
            let remote = crate::download::Remote::new(agent.clone(), asset.url.clone(), size);
            let zip = zip::ZipArchive::new(remote).map_err(|error| error.to_string())?;
            let programs: Vec<PathBuf> = zip
                .file_names()
                .flatten()
                .filter(|name| name.to_ascii_lowercase().ends_with(".exe"))
                .map(|name| PathBuf::from(name.replace('\\', "/")))
                .collect();
            let name = repo.rsplit('/').next().unwrap_or(repo);
            let names = [name, asset.name.as_str()];
            let picked = programs
                .iter()
                .find(|path| is_victory(path))
                .cloned()
                .or_else(|| main_program(&programs, &names))
                .or_else(|| sharing_a_word(&programs, &names))
                .or_else(|| last_guess(&programs, &names));
            let port = |path: &PathBuf| Family::of(path).is_some();
            let mark = match &picked {
                Some(path) if port(path) => "ok",
                _ if programs.iter().any(port) => "WRONG",
                Some(_) => "other",
                None => "NONE",
            };
            Ok(format!(
                "{mark} {} {} -> {picked:?} of {programs:?}",
                found.tag, asset.name
            ))
        };
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| loop {
                    let at = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(repo) = repos.get(at) else { break };
                    println!(
                        "{repo}: {}",
                        look(repo).unwrap_or_else(|e| format!("ERR {e}"))
                    );
                });
            }
        });
    }
}
