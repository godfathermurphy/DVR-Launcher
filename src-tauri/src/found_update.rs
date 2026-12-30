use std::io::Read;
use std::path::{Component, Path, PathBuf};

use crate::ready_update::rename_patiently;

const PLAYER_FOLDERS: &[&str] = &["data", "cache", "crashes", "saves"];
const SETTINGS: &[&str] = &["ini", "cfg"];
const BACKED_UP: &[&str] = &["ini", "cfg", "json"];
const MAX_PROGRAM: u64 = 512 * 1024 * 1024;
const MAX_EXPANDED: u64 = if cfg!(test) { 32 << 20 } else { 8 << 30 };

pub(crate) fn semver(text: &str) -> Option<(u64, u64, u64)> {
    let text = text.trim();
    let text = text
        .strip_prefix('v')
        .or_else(|| text.strip_prefix('V'))
        .unwrap_or(text);
    let end = text
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(text.len());
    let mut parts = text[..end].trim_end_matches('.').split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = match parts.next() {
        Some(part) => part.parse().ok()?,
        None => 0,
    };
    Some((major, minor, patch))
}

pub(crate) fn is_newer(latest: &str, installed: &str) -> bool {
    semver(latest).is_some()
        && semver(installed).is_some()
        && crate::dvr_mod_recipes::newer(latest, installed)
}

pub(crate) fn program_version(bytes: &[u8]) -> Option<String> {
    const SIGNATURE: u32 = 0xFEEF_04BD;
    let key: Vec<u8> = "VS_VERSION_INFO\0"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    let word = |at: usize| -> Option<u32> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let mut from = 0;
    while let Some(found) = bytes[from..].windows(key.len()).position(|w| w == key) {
        let at = from + found + key.len() + 2;
        from += found + key.len();
        if word(at) != Some(SIGNATURE) || word(at + 4) != Some(0x0001_0000) {
            continue;
        }
        let version = |ms: u32, ls: u32| (ms >> 16, ms & 0xFFFF, ls >> 16);
        let file = version(word(at + 8)?, word(at + 12)?);
        let product = version(word(at + 16)?, word(at + 20)?);
        return [product, file]
            .into_iter()
            .find(|v| *v != (0, 0, 0))
            .map(|(a, b, c)| format!("{a}.{b}.{c}"));
    }
    None
}

pub(crate) fn changelog_version(text: &str) -> Option<String> {
    text.lines()
        .filter_map(|line| line.trim().strip_prefix("## "))
        .find_map(|heading| {
            let heading = heading.trim().trim_start_matches('[');
            semver(heading).map(|(a, b, c)| format!("{a}.{b}.{c}"))
        })
}

fn read_version_of(program: &Path) -> Option<String> {
    let size = std::fs::metadata(program).ok()?.len();
    if size > MAX_PROGRAM {
        return None;
    }
    program_version(&std::fs::read(program).ok()?)
}

pub(crate) fn version_of(exe: &Path) -> Option<String> {
    let folder = exe.parent()?;
    let in_bin = folder
        .file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("bin"));
    let noted = std::iter::once(folder)
        .chain(folder.parent().filter(|_| in_bin))
        .find_map(crate::elsewhere::build_note)
        .and_then(|note| crate::elsewhere::version_of(&note));
    if let Some(version) = noted {
        return Some(version);
    }
    if let Some(version) = read_version_of(exe) {
        return Some(version);
    }
    let mut launchers: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path != exe
                && path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_ascii_lowercase())
                    .is_some_and(|name| name.contains("launcher") && name.ends_with(".exe"))
        })
        .collect();
    launchers.sort();
    if let Some(version) = launchers.iter().find_map(|path| read_version_of(path)) {
        return Some(version);
    }
    ["CHANGELOG.md", "changelog.md", "CHANGELOG.MD"]
        .iter()
        .find_map(|name| std::fs::read_to_string(folder.join(name)).ok())
        .and_then(|text| changelog_version(&text))
        .or_else(|| folder.ancestors().take(5).find_map(git_commit))
}

pub(crate) fn git_commit(dir: &Path) -> Option<String> {
    let git = dir.join(".git");
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    let sha = match head.strip_prefix("ref: ") {
        None => head.to_owned(),
        Some(name) => std::fs::read_to_string(git.join(name))
            .ok()
            .map(|t| t.trim().to_owned())
            .or_else(|| {
                std::fs::read_to_string(git.join("packed-refs"))
                    .ok()?
                    .lines()
                    .find_map(|line| {
                        let (sha, refname) = line.split_once(' ')?;
                        (refname.trim() == name).then(|| sha.to_owned())
                    })
            })?,
    };
    (sha.len() >= 7 && sha.bytes().all(|b| b.is_ascii_hexdigit())).then(|| sha[..7].to_owned())
}

pub(crate) fn sums_agree(sums: &str, name: &str, hex: &str) -> Option<bool> {
    sums.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        let sum = words.next()?;
        let file = words.next()?.trim_start_matches('*');
        let file = file.rsplit(['/', '\\']).next().unwrap_or(file);
        (file == name).then(|| sum.eq_ignore_ascii_case(hex))
    })
}

pub(crate) fn sha256_of(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => digest.update(&buffer[..read]),
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(digest
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Placed {
    pub written: usize,
    pub kept: Vec<String>,
    pub backed_up: Vec<String>,
}

pub(crate) fn backup_dir(folder: &Path, stamp: &str) -> PathBuf {
    let name = folder.file_name().map_or_else(
        || "build".into(),
        |name| name.to_string_lossy().into_owned(),
    );
    folder
        .parent()
        .unwrap_or(folder)
        .join(format!(".vilauncher-backup-{stamp}"))
        .join(name)
}

pub(crate) fn stamp_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs()) as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}-{:02}{:02}{:02}",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

fn extension_of(path: &Path) -> String {
    path.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut side = path.to_path_buf().into_os_string();
    side.push(ending);
    PathBuf::from(side)
}

fn drop_sides(ready: &[(PathBuf, PathBuf)]) {
    for (side, _) in ready {
        let _ = std::fs::remove_file(side);
    }
}

fn put_all(ready: &[(PathBuf, PathBuf)]) -> Result<(), String> {
    let mut done: Vec<(&PathBuf, Option<PathBuf>)> = Vec::new();
    let mut failed = None;
    for (side, to) in ready {
        let old = to.exists().then(|| beside(to, ".vilauncher-old"));
        let moved = old
            .as_ref()
            .map_or(Ok(()), |old| rename_patiently(to, old))
            .and_then(|()| {
                rename_patiently(side, to).inspect_err(|_| {
                    if let Some(old) = &old {
                        let _ = rename_patiently(old, to);
                    }
                })
            });
        if let Err(error) = moved {
            failed = Some(format!("Could not write {}: {error}", to.display()));
            break;
        }
        done.push((to, old));
    }
    if failed.is_some() {
        for (to, old) in done.iter().rev() {
            let _ = std::fs::remove_file(to);
            if let Some(old) = old {
                let _ = rename_patiently(old, to);
            }
        }
        drop_sides(ready);
    } else {
        for old in done.iter().filter_map(|(_, old)| old.as_ref()) {
            let _ = std::fs::remove_file(old);
        }
    }
    failed.map_or(Ok(()), Err)
}

#[cfg(test)]
pub(crate) fn extract_over(
    zip: &Path,
    folder: &Path,
    program: &str,
    backup: &Path,
) -> Result<Placed, String> {
    extract_over_in(zip, folder, program, None, backup)
}

pub(crate) fn extract_over_in(
    zip: &Path,
    folder: &Path,
    program: &str,
    program_in: Option<&str>,
    backup: &Path,
) -> Result<Placed, String> {
    let file = std::fs::File::open(zip).map_err(|error| error.to_string())?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|error| format!("The release download is not a ZIP that opens: {error}"))?;
    let mut top: Option<PathBuf> = None;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|error| error.to_string())?;
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        if entry.is_file()
            && path
                .file_name()
                .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(program))
        {
            let parent = path.parent().map(Path::to_path_buf).unwrap_or_default();
            if top
                .as_ref()
                .is_none_or(|t| parent.components().count() < t.components().count())
            {
                top = Some(parent);
            }
        }
    }
    let Some(mut top) = top else {
        return Err(format!(
            "The release has no {program}, the program this build plays, so it was not unpacked over the folder."
        ));
    };
    if let Some(sub) = program_in {
        if top
            .file_name()
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(sub))
        {
            top = top.parent().map(Path::to_path_buf).unwrap_or_default();
        }
    }
    let mut ready: Vec<(PathBuf, PathBuf)> = Vec::new();
    let placed = unpack_beside(&mut archive, &top, folder, backup, &mut ready)
        .inspect_err(|_| drop_sides(&ready))?;
    put_all(&ready)?;
    Ok(placed)
}

fn unpack_beside(
    archive: &mut zip::ZipArchive<std::fs::File>,
    top: &Path,
    folder: &Path,
    backup: &Path,
    ready: &mut Vec<(PathBuf, PathBuf)>,
) -> Result<Placed, String> {
    let mut placed = Placed::default();
    let mut left = MAX_EXPANDED;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(|error| error.to_string())?;
        if !entry.is_file() {
            continue;
        }
        let Some(path) = entry.enclosed_name() else {
            continue;
        };
        let Ok(relative) = path.strip_prefix(top) else {
            continue;
        };
        if relative.as_os_str().is_empty()
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            continue;
        }
        let relative = relative.to_path_buf();
        let shown = relative.to_string_lossy().replace('\\', "/");
        let to = folder.join(&relative);
        let first = relative
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let nested = relative.components().count() > 1;
        let extension = extension_of(&relative);
        if to.exists() {
            if to.is_dir() {
                placed.kept.push(shown);
                continue;
            }
            if (nested && PLAYER_FOLDERS.contains(&first.as_str()))
                || SETTINGS.contains(&extension.as_str())
            {
                placed.kept.push(shown);
                continue;
            }
            if BACKED_UP.contains(&extension.as_str()) {
                let copy = backup.join(&relative);
                if let Some(parent) = copy.parent() {
                    std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
                }
                std::fs::copy(&to, &copy).map_err(|error| {
                    format!("Could not back up {shown} before replacing it: {error}")
                })?;
                placed.backed_up.push(shown.clone());
            }
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let side = beside(&to, ".vilauncher-new");
        let written = (|| {
            let mut out = std::fs::File::create(&side)?;
            let size = std::io::copy(&mut (&mut entry).take(left + 1), &mut out)?;
            left = left
                .checked_sub(size)
                .ok_or_else(|| std::io::Error::other("the release unpacks to more than 8 GB"))?;
            out.sync_all()
        })();
        let twice = ready.iter().any(|(_, there)| same_place(there, &to));
        if !twice {
            ready.push((side, to));
        }
        written.map_err(|error| format!("Could not write {shown}: {error}"))?;
        if !twice {
            placed.written += 1;
        }
    }
    Ok(placed)
}

fn same_place(one: &Path, other: &Path) -> bool {
    one == other
        || (!cfg!(target_os = "linux")
            && one.to_string_lossy().to_lowercase() == other.to_string_lossy().to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn an_update_that_stops_halfway_leaves_the_old_build_whole() {
        let root = std::env::temp_dir().join(format!("dvr-halfway-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("b.dll.vilauncher-old/in-the-way")).unwrap();
        std::fs::write(root.join("a.exe"), b"old").unwrap();
        std::fs::write(root.join("b.dll"), b"old").unwrap();
        let ready: Vec<(PathBuf, PathBuf)> = ["a.exe", "new.dxil", "b.dll"]
            .iter()
            .map(|name| {
                let to = root.join(name);
                let side = beside(&to, ".vilauncher-new");
                std::fs::write(&side, b"new").unwrap();
                (side, to)
            })
            .collect();
        assert!(put_all(&ready).is_err());
        assert_eq!(std::fs::read(root.join("a.exe")).unwrap(), b"old");
        assert_eq!(std::fs::read(root.join("b.dll")).unwrap(), b"old");
        assert!(!root.join("new.dxil").exists());
        assert!(ready.iter().all(|(side, _)| !side.exists()));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_update_that_cannot_be_unpacked_leaves_nothing_behind() {
        let root = std::env::temp_dir().join(format!("dvr-unpack-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("game");
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["port.exe", "a.dll", "z.json"] {
            std::fs::write(folder.join(name), b"old").unwrap();
        }
        let zip = root.join("new.zip");
        let pack = |names: &[&str]| {
            let mut writer = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
            for name in names {
                writer
                    .start_file(*name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                writer.write_all(b"new").unwrap();
            }
            writer.finish().unwrap();
        };
        let sides = || {
            std::fs::read_dir(&folder)
                .unwrap()
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .filter(|name| name.contains(".vilauncher-"))
                .count()
        };
        pack(&["port.exe", "a.dll", "z.json"]);
        let backup = root.join("backup");
        std::fs::create_dir_all(backup.join("z.json")).unwrap();
        assert!(extract_over(&zip, &folder, "port.exe", &backup).is_err());
        assert_eq!(sides(), 0);
        assert_eq!(std::fs::read(folder.join("port.exe")).unwrap(), b"old");

        let backup = root.join("backup-2");
        pack(&["port.exe", "a.dll", "A.dll"]);
        extract_over(&zip, &folder, "port.exe", &backup).unwrap();
        assert_eq!(sides(), 0);
        assert_eq!(std::fs::read(folder.join("a.dll")).unwrap(), b"new");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_update_that_unpacks_to_more_than_a_build_is_refused_and_leaves_nothing() {
        let root = std::env::temp_dir().join(format!("dvr-swollen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("game");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("port.exe"), b"old").unwrap();
        let zip = root.join("new.zip");
        let mut writer = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("port.exe", options).unwrap();
        writer.write_all(b"new").unwrap();
        writer.start_file("fill.bin", options).unwrap();
        for _ in 0..40 {
            writer.write_all(&[0u8; 1 << 20]).unwrap();
        }
        writer.finish().unwrap();
        assert!(std::fs::metadata(&zip).unwrap().len() < 1 << 20);
        assert!(extract_over(&zip, &folder, "port.exe", &root.join("backup")).is_err());
        assert_eq!(std::fs::read(folder.join("port.exe")).unwrap(), b"old");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn versions_are_read_with_or_without_a_v() {
        assert_eq!(semver("v0.5.4"), Some((0, 5, 4)));
        assert_eq!(semver("0.4.15"), Some((0, 4, 15)));
        assert_eq!(semver("1.2"), Some((1, 2, 0)));
        assert_eq!(semver("v1.2.4-linux"), Some((1, 2, 4)));
        assert_eq!(semver("nightly"), None);
        assert_eq!(semver(""), None);
    }

    #[test]
    fn a_newer_release_is_told_by_its_numbers_not_its_text() {
        assert!(is_newer("v0.5.4", "0.4.15"));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(!is_newer("v0.4.15", "0.4.15"));
        assert!(!is_newer("v0.4.14", "0.4.15"));
        assert!(!is_newer("nightly", "0.4.15"));
        assert!(!is_newer("v0.5.4", "unknown"));
        assert!(is_newer("v0.9.0", "v0.9.0-rc.4"));
        assert!(!is_newer("v0.8.1", "v0.9.0-rc.4"));
    }

    #[test]
    fn the_changelog_tells_the_version_from_its_first_heading() {
        let text = "# vodka\n\n## 0.4.15 — Fixed v0.4.14 Package\n\n## 0.4.14\n";
        assert_eq!(changelog_version(text).as_deref(), Some("0.4.15"));
        assert_eq!(
            changelog_version("## [1.3.0] - 2026-12-01").as_deref(),
            Some("1.3.0")
        );
        assert_eq!(
            changelog_version("## Unreleased\n## 2.0.1").as_deref(),
            Some("2.0.1")
        );
        assert_eq!(changelog_version("# Nothing"), None);
    }

    fn fixed_info(file: (u32, u32), product: (u32, u32)) -> Vec<u8> {
        let mut bytes = b"MZ code that looks for the version ".to_vec();
        bytes.extend([0xBD, 0x04, 0xEF, 0xFE, 0, 0, 1, 0]);
        bytes.extend([0x45, 0xD0, 0x48, 0x89, 0x7C, 0xD8, 0x44, 0x89].repeat(4));
        let key = "VS_VERSION_INFO\0";
        bytes.extend(key.encode_utf16().flat_map(u16::to_le_bytes));
        bytes.extend([9; 40]);
        bytes.extend(key.encode_utf16().flat_map(u16::to_le_bytes));
        bytes.extend([0, 0, 0xBD, 0x04, 0xEF, 0xFE]);
        for word in [0x0001_0000, file.0, file.1, product.0, product.1] {
            bytes.extend(u32::to_le_bytes(word));
        }
        bytes
    }

    #[test]
    fn a_programs_version_resource_gives_its_version() {
        assert_eq!(
            program_version(&fixed_info((4, 15 << 16), (4, 15 << 16))).as_deref(),
            Some("0.4.15")
        );
        assert_eq!(
            program_version(&fixed_info(((1 << 16) | 2, 3 << 16), (0, 0))).as_deref(),
            Some("1.2.3")
        );
        assert_eq!(program_version(&fixed_info((0, 0), (0, 0))), None);
        assert_eq!(program_version(b"MZ no resource"), None);
    }

    #[test]
    fn sha256sums_are_matched_by_file_name() {
        let sums = "abc123  vodka-win64.zip\nDEF  *other.zip\n";
        assert_eq!(sums_agree(sums, "vodka-win64.zip", "ABC123"), Some(true));
        assert_eq!(sums_agree(sums, "other.zip", "abc"), Some(false));
        assert_eq!(sums_agree(sums, "missing.zip", "abc"), None);
    }

    fn zip_of(path: &Path, files: &[(&str, &str)]) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn an_update_unpacks_over_the_folder_and_keeps_the_players_files() {
        let root = std::env::temp_dir().join(format!(
            "vil-found-update-{}-{}",
            std::process::id(),
            stamp_now()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("vodka");
        std::fs::create_dir_all(folder.join("data")).unwrap();
        std::fs::write(folder.join("vodka.exe"), "old program").unwrap();
        std::fs::write(folder.join("data/save.dat"), "my save").unwrap();
        std::fs::write(folder.join("bindings.ini"), "jump=space # edited").unwrap();
        std::fs::write(folder.join("RTXMFG-Universal.json"), "{\"mine\":true}").unwrap();
        std::fs::write(folder.join("quit1.png"), "only mine").unwrap();
        let zip = root.join("vodka-win64.zip");
        zip_of(
            &zip,
            &[
                ("vodka-win64/vodka.exe", "new program"),
                ("vodka-win64/bindings.ini", "jump=w"),
                ("vodka-win64/data/save.dat", "a default save"),
                ("vodka-win64/RTXMFG-Universal.json", "{\"mine\":false}"),
                ("vodka-win64/SDL3.dll", "new dll"),
                ("vodka-win64/licenses/sdl.txt", "license"),
                ("README.txt", "outside the build's folder"),
            ],
        );
        let backup = backup_dir(&folder, "20261210-000000");
        let placed = extract_over(&zip, &folder, "vodka.exe", &backup).unwrap();

        let read = |p: &str| std::fs::read_to_string(folder.join(p)).unwrap();
        assert_eq!(read("vodka.exe"), "new program");
        assert_eq!(read("SDL3.dll"), "new dll");
        assert_eq!(read("licenses/sdl.txt"), "license");
        assert_eq!(read("data/save.dat"), "my save");
        assert_eq!(read("bindings.ini"), "jump=space # edited");
        assert_eq!(read("quit1.png"), "only mine");
        assert_eq!(read("RTXMFG-Universal.json"), "{\"mine\":false}");
        assert_eq!(
            std::fs::read_to_string(backup.join("RTXMFG-Universal.json")).unwrap(),
            "{\"mine\":true}"
        );
        assert!(backup.starts_with(&root));
        assert!(!folder.join("README.txt").exists());
        assert!(!root.join("README.txt").exists());
        assert_eq!(placed.written, 4);
        assert_eq!(placed.backed_up, vec!["RTXMFG-Universal.json".to_string()]);
        assert_eq!(
            placed.kept,
            vec!["bindings.ini".to_string(), "data/save.dat".to_string()]
        );
        assert!(std::fs::read_dir(&folder)
            .unwrap()
            .flatten()
            .all(|e| !e.file_name().to_string_lossy().ends_with(".vilauncher-new")));

        let other = root.join("other.zip");
        zip_of(&other, &[("something.exe", "x")]);
        assert!(extract_over(&other, &folder, "vodka.exe", &backup).is_err());
        assert_eq!(read("vodka.exe"), "new program");
        assert!(!folder.join("something.exe").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_without_a_version_makes_no_update_claim() {
        let root = std::env::temp_dir().join(format!("vil-found-version-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("vodka.exe");
        std::fs::write(&exe, "no resource").unwrap();
        assert_eq!(version_of(&exe), None);
        std::fs::write(
            root.join("vodka-launcher.exe"),
            fixed_info((4, 15 << 16), (0, 0)),
        )
        .unwrap();
        assert_eq!(version_of(&exe).as_deref(), Some("0.4.15"));
        std::fs::remove_file(root.join("vodka-launcher.exe")).unwrap();
        std::fs::write(root.join("CHANGELOG.md"), "## 0.4.15 — Fixed\n").unwrap();
        assert_eq!(version_of(&exe).as_deref(), Some("0.4.15"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_checkout_without_a_version_tells_its_commit() {
        let root = std::env::temp_dir().join(format!("dvr-found-commit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let release = root.join("target").join("release");
        std::fs::create_dir_all(&release).unwrap();
        std::fs::create_dir_all(root.join(".git").join("refs").join("heads")).unwrap();
        std::fs::write(root.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(
            root.join(".git").join("packed-refs"),
            "# pack-refs\nf2d29fea48a9aa00000000000000000000000000 refs/heads/main\n",
        )
        .unwrap();
        std::fs::write(release.join("victory.exe"), b"no version here").unwrap();
        assert_eq!(
            version_of(&release.join("victory.exe")).as_deref(),
            Some("f2d29fe")
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
