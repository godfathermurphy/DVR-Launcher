use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Install {
    pub(crate) path: PathBuf,
    pub(crate) name: String,
}

impl Install {
    pub(crate) fn is_ge(&self) -> bool {
        let name = self.name.to_ascii_lowercase();
        name.starts_with("ge-proton") || name.starts_with("proton-ge")
    }
}

fn steam_roots(home: &Path) -> Vec<PathBuf> {
    let flatpak = home.join(".var/app/com.valvesoftware.Steam");
    vec![
        home.join(".steam/root"),
        home.join(".steam/steam"),
        home.join(".local/share/Steam"),
        flatpak.join("data/Steam"),
        flatpak.join(".local/share/Steam"),
        flatpak.join(".steam/root"),
    ]
}

pub(crate) fn find(home: &Path) -> Vec<Install> {
    let mut found: Vec<Install> = Vec::new();
    let mut seen = Vec::new();
    for root in steam_roots(home) {
        let places = [
            (root.join("compatibilitytools.d"), false),
            (root.join("steamapps/common"), true),
        ];
        for (dir, only_proton) in places {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if only_proton && !name.starts_with("Proton") {
                    continue;
                }
                let path = entry.path();
                if !path.join("proton").is_file() {
                    continue;
                }
                let real = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
                if seen.contains(&real) {
                    continue;
                }
                seen.push(real);
                found.push(Install { path, name });
            }
        }
    }
    found.sort_by(|a, b| {
        b.is_ge()
            .cmp(&a.is_ge())
            .then_with(|| version(&b.name).cmp(&version(&a.name)))
            .then_with(|| a.name.cmp(&b.name))
    });
    found
}

fn version(name: &str) -> Vec<u64> {
    let numbers: Vec<u64> = name
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .collect();
    if numbers.is_empty() && name.to_ascii_lowercase().contains("experimental") {
        return vec![u64::MAX];
    }
    numbers
}

pub(crate) fn steam_root(home: &Path) -> Option<PathBuf> {
    steam_roots(home)
        .into_iter()
        .find(|root| root.join("steamapps").is_dir() || root.join("ubuntu12_32").is_dir())
}

pub(crate) fn on_path(name: &str, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    std::env::split_paths(path?)
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join(name))
        .find(|file| file.is_file())
}

pub(crate) const D3DCOMPILER: &str = "d3dcompiler_47.dll";

pub(crate) fn needs_own_d3dcompiler(overrides: &str) -> bool {
    overrides.split(';').any(|entry| {
        let Some((names, mode)) = entry.split_once('=') else {
            return false;
        };
        mode.trim() == "n"
            && names
                .split(',')
                .any(|name| name.trim().eq_ignore_ascii_case("d3dcompiler_47"))
    })
}

fn file_in(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .find(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(name)
        })
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
}

fn is_wines_own(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    [&b"Wine builtin DLL"[..], &b"Wine placeholder DLL"[..]]
        .iter()
        .any(|mark| head.windows(mark.len()).any(|w| w == *mark))
}

pub(crate) fn other_system32s(home: &Path) -> Vec<PathBuf> {
    let system32 = |prefix: PathBuf| prefix.join("drive_c").join("windows").join("system32");
    let mut prefixes = vec![home.join(".wine")];
    let children = |dir: PathBuf| {
        let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .collect();
        found.sort();
        found
    };
    prefixes.extend(children(home.join("Games")));
    for root in steam_roots(home) {
        prefixes.extend(
            children(root.join("steamapps").join("compatdata"))
                .into_iter()
                .map(|game| game.join("pfx")),
        );
    }
    let mut seen = Vec::new();
    prefixes
        .into_iter()
        .map(system32)
        .filter(|dir| dir.is_dir())
        .filter(|dir| {
            let real = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.clone());
            let new = !seen.contains(&real);
            seen.push(real);
            new
        })
        .take(MAX_PREFIXES)
        .collect()
}

const MAX_PREFIXES: usize = 400;

pub(crate) fn place_d3dcompiler(
    exe: &Path,
    prefix: Option<&Path>,
    game_dir: &Path,
    others: &[PathBuf],
) -> Result<Option<String>, PathBuf> {
    let Some(beside) = exe.parent() else {
        return Ok(None);
    };
    if file_in(beside, D3DCOMPILER).is_some() {
        return Ok(None);
    }
    let system32 = prefix.map(|p| p.join("drive_c").join("windows").join("system32"));
    let source = system32
        .iter()
        .map(PathBuf::as_path)
        .chain([game_dir])
        .chain(others.iter().map(PathBuf::as_path))
        .filter_map(|dir| file_in(dir, D3DCOMPILER))
        .find(|file| std::fs::read(file).is_ok_and(|bytes| !is_wines_own(&bytes)));
    let Some(source) = source else {
        return Err(beside.to_path_buf());
    };
    std::fs::copy(&source, beside.join(D3DCOMPILER)).map_err(|_| beside.to_path_buf())?;
    Ok(Some(format!(
        "Copied {D3DCOMPILER} from {} beside {}.",
        source.display(),
        exe.display()
    )))
}

pub(crate) fn allow_wines_d3dcompiler(overrides: &str) -> String {
    overrides
        .split(';')
        .flat_map(|entry| {
            let Some((names, mode)) = entry.split_once('=') else {
                return vec![entry.to_owned()];
            };
            let is_compiler = |name: &&str| name.trim().eq_ignore_ascii_case("d3dcompiler_47");
            if mode.trim() != "n" || !names.split(',').any(|name| is_compiler(&name)) {
                return vec![entry.to_owned()];
            }
            let rest: Vec<&str> = names.split(',').filter(|name| !is_compiler(name)).collect();
            let mut out = Vec::new();
            if !rest.is_empty() {
                out.push(format!("{}={mode}", rest.join(",")));
            }
            out.push("d3dcompiler_47=n,b".to_owned());
            out
        })
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vil-proton-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn proton_at(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("proton"), "#!/usr/bin/env python3\n").unwrap();
    }

    #[test]
    fn protons_are_found_newest_ge_first() {
        let home = temp("find");
        let tools = home.join(".steam/root/compatibilitytools.d");
        proton_at(&tools.join("GE-Proton9-27"));
        proton_at(&tools.join("GE-Proton11-14"));
        proton_at(&tools.join("GE-Proton10-25"));
        std::fs::create_dir_all(tools.join("GE-Proton12-1")).unwrap();
        let common = home.join(".local/share/Steam/steamapps/common");
        proton_at(&common.join("Proton 9.0 (Beta)"));
        proton_at(&common.join("Proton 10.0"));
        proton_at(&common.join("Proton - Experimental"));
        proton_at(&common.join("SomeGame"));
        let flatpak = home.join(".var/app/com.valvesoftware.Steam/data/Steam/compatibilitytools.d");
        proton_at(&flatpak.join("GE-Proton10-3"));
        let names: Vec<String> = find(&home).into_iter().map(|i| i.name).collect();
        assert_eq!(
            names,
            [
                "GE-Proton11-14",
                "GE-Proton10-25",
                "GE-Proton10-3",
                "GE-Proton9-27",
                "Proton - Experimental",
                "Proton 10.0",
                "Proton 9.0 (Beta)"
            ]
        );
        assert_eq!(find(&home)[0].path, tools.join("GE-Proton11-14"));
        assert!(find(&home.join("nobody")).is_empty());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn the_steam_folder_is_the_one_with_its_files() {
        let home = temp("steam");
        assert_eq!(steam_root(&home), None);
        std::fs::create_dir_all(home.join(".local/share/Steam/steamapps")).unwrap();
        assert_eq!(steam_root(&home), Some(home.join(".local/share/Steam")));
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn only_a_native_only_override_needs_the_players_copy() {
        assert!(needs_own_d3dcompiler(
            "d3d12=n;d3d12core=n;dxgi=n;d3d11=n;d3dcompiler_47=n"
        ));
        assert!(needs_own_d3dcompiler("d3d11,d3dcompiler_47=n"));
        assert!(!needs_own_d3dcompiler("d3dcompiler_47=n,b"));
        assert!(!needs_own_d3dcompiler("d3d12=n"));
        assert!(!needs_own_d3dcompiler(""));
    }

    #[test]
    fn the_compiler_is_copied_from_the_prefix_or_the_game_or_asked_for() {
        let root = temp("d3dc");
        let build = root.join("build");
        let game = root.join("game");
        let prefix = root.join("pfx");
        let system32 = prefix.join("drive_c/windows/system32");
        for dir in [&build, &game, &system32] {
            std::fs::create_dir_all(dir).unwrap();
        }
        let exe = build.join("victory.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        assert_eq!(
            place_d3dcompiler(&exe, Some(&prefix), &game, &[]),
            Err(build.clone())
        );
        let mut wine = vec![0u8; 64];
        wine.extend_from_slice(b"Wine builtin DLL");
        std::fs::write(system32.join(D3DCOMPILER), &wine).unwrap();
        assert_eq!(
            place_d3dcompiler(&exe, Some(&prefix), &game, &[]),
            Err(build.clone())
        );
        std::fs::write(game.join("D3DCompiler_47.dll"), b"MZ microsoft").unwrap();
        let copied = place_d3dcompiler(&exe, Some(&prefix), &game, &[]).unwrap();
        assert!(copied.is_some_and(|line| line.starts_with("Copied d3dcompiler_47.dll")));
        assert_eq!(
            std::fs::read(build.join(D3DCOMPILER)).unwrap(),
            b"MZ microsoft"
        );
        assert_eq!(place_d3dcompiler(&exe, Some(&prefix), &game, &[]), Ok(None));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn without_microsofts_compiler_wines_own_is_allowed() {
        assert_eq!(
            allow_wines_d3dcompiler("d3d12=n;d3d12core=n;dxgi=n;d3d11=n;d3dcompiler_47=n"),
            "d3d12=n;d3d12core=n;dxgi=n;d3d11=n;d3dcompiler_47=n,b"
        );
        assert_eq!(
            allow_wines_d3dcompiler("d3d11,D3DCompiler_47=n;dxgi=b"),
            "d3d11=n;d3dcompiler_47=n,b;dxgi=b"
        );
        assert_eq!(allow_wines_d3dcompiler("d3d12=n"), "d3d12=n");
        assert!(!needs_own_d3dcompiler(&allow_wines_d3dcompiler(
            "d3d11,d3dcompiler_47=n"
        )));
    }

    #[test]
    fn other_prefixes_are_searched_for_the_compiler() {
        let home = temp("others");
        let wine = home.join(".wine/drive_c/windows/system32");
        let steam =
            home.join(".local/share/Steam/steamapps/compatdata/1234/pfx/drive_c/windows/system32");
        let lutris = home.join("Games/some-game/drive_c/windows/system32");
        for dir in [&wine, &steam, &lutris] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::create_dir_all(home.join(".local/share/Steam/steamapps/compatdata/99")).unwrap();
        let found = other_system32s(&home);
        assert_eq!(found, [wine.clone(), lutris.clone(), steam.clone()]);
        std::fs::write(steam.join(D3DCOMPILER), b"MZ microsoft").unwrap();
        let build = home.join("build");
        std::fs::create_dir_all(&build).unwrap();
        let exe = build.join("victory.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let copied = place_d3dcompiler(&exe, None, &home.join("no-game"), &found).unwrap();
        assert!(copied.is_some_and(|line| line.starts_with("Copied d3dcompiler_47.dll")));
        assert!(other_system32s(&home.join("nobody")).is_empty());
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn a_program_is_found_on_the_path() {
        let dir = temp("path");
        std::fs::write(dir.join("x86_64-w64-mingw32-gcc"), b"").unwrap();
        let path = std::env::join_paths([Path::new("/no/such"), dir.as_path()]).unwrap();
        assert_eq!(
            on_path("x86_64-w64-mingw32-gcc", Some(&path)),
            Some(dir.join("x86_64-w64-mingw32-gcc"))
        );
        assert_eq!(on_path("wine", Some(&path)), None);
        assert_eq!(on_path("wine", None), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
