use crate::elsewhere::{
    inside, on_this_pc, package_controls, push_game, read_json, text_of, Carry, Loose, Scan,
};
use std::path::{Path, PathBuf};

pub(crate) const VODKA: &str = "VODKA";
pub(crate) const TEQUILA: &str = "Tequila";
pub(crate) const VODKA_RDNA: &str = "Vodka-RDNA";
pub(crate) const WHISKEY: &str = "Whiskey";
pub(crate) const MANDY: &str = "Mandy";
pub(crate) const XSEMU: &str = "XSEmu";

const WHISKEY_REPO: &str = "thelucyyferr/whiskey";

pub(crate) struct Home {
    pub launcher: &'static str,
    pub repo: Option<&'static str>,
    pub program: &'static str,
}

const VODKA_HOME: Home = Home {
    launcher: VODKA,
    repo: Some("skuza-oss/vodka"),
    program: "vodka",
};

const TEQUILA_HOME: Home = Home {
    launcher: TEQUILA,
    repo: Some("recompdev/tequila"),
    program: "tequila",
};

const RDNA_HOME: Home = Home {
    launcher: VODKA_RDNA,
    repo: Some("VGLALALA/vodka-rdna"),
    program: "vodka",
};

const MANDY_HOME: Home = Home {
    launcher: MANDY,
    repo: Some("ProjectLeonida/mandy"),
    program: "leonida",
};

const SHARED_HOME: Home = Home {
    launcher: VODKA,
    repo: None,
    program: "vodka",
};

const PROFILE_HOMES: &[(&Home, &str)] = &[
    (&VODKA_HOME, "app.skuza.vodka"),
    (&TEQUILA_HOME, "app.tequila.launcher"),
    (&RDNA_HOME, "app.vglalala.vodka-rdna"),
    (&MANDY_HOME, "app.mandy.launcher"),
];

const LEGACY_HOMES: &[(&Home, &str)] = &[
    (&VODKA_HOME, "larp-launcher"),
    (&TEQUILA_HOME, "tequila-launcher"),
    (&RDNA_HOME, "vodka-rdna-launcher"),
];

pub(crate) fn profiles(roaming: &Path, out: &mut Scan) {
    for (home, folder) in PROFILE_HOMES {
        vodka_like(home, &roaming.join(folder), out);
    }
}

pub(crate) fn legacy_profiles(out: &mut Scan) {
    let user_data = Path::new("F:\\UserData");
    for (home, folder) in LEGACY_HOMES {
        let base = user_data.join(folder);
        if base.join("launcher-config.json").is_file() {
            vodka_like(home, &base, out);
        }
    }
}

pub(crate) fn portable_home(front_end: &str) -> &'static Home {
    if front_end.eq_ignore_ascii_case("tequila-launcher.exe") {
        &TEQUILA_HOME
    } else {
        &SHARED_HOME
    }
}

pub(crate) fn portable(dir: &Path) -> bool {
    dir.join("launcher-config.json").is_file() || dir.join("vodka-portable.txt").is_file()
}

fn path_of(value: &serde_json::Value, key: &str) -> Option<PathBuf> {
    text_of(value, key)
        .map(PathBuf::from)
        .filter(|p| on_this_pc(p))
}

fn is_front_end(exe: &Path) -> bool {
    exe.file_stem()
        .is_some_and(|stem| crate::own_launcher::is_launcher_name(&stem.to_string_lossy()))
}

fn runtime_of(chosen: Option<PathBuf>, base: &Path, own: &str) -> Option<PathBuf> {
    let names = [own, "vodka", "tequila"].map(|stem| format!("{stem}.exe"));
    if let Some(exe) = chosen.filter(|exe| exe.is_file() && !is_front_end(exe)) {
        let legacy = exe
            .file_name()
            .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("larp.exe"));
        let sibling = exe
            .parent()
            .and_then(|dir| names[..2].iter().map(|n| dir.join(n)).find(|s| s.is_file()));
        return Some(match sibling.filter(|_| legacy) {
            Some(sibling) => sibling,
            None => exe,
        });
    }
    names
        .iter()
        .map(|name| base.join(name))
        .find(|p| p.is_file())
}

pub(crate) fn vodka_like(home: &Home, base: &Path, out: &mut Scan) {
    let launcher = home.launcher;
    let config = read_json(&base.join("launcher-config.json"));
    if config.is_none() && !base.join("vodka-portable.txt").is_file() {
        return;
    }
    let config = config.unwrap_or_default();
    let paths = &config["paths"];
    let game = path_of(paths, "gameDir");
    if let Some(game) = &game {
        push_game(&mut out.game_dirs, launcher, game.clone());
    }
    if let Some(language) = text_of(&config, "language").filter(|l| !l.eq_ignore_ascii_case("auto"))
    {
        out.languages.push((launcher.to_owned(), language));
    }
    let Some(program) = runtime_of(
        path_of(paths, "leonidaExe").or_else(|| path_of(paths, "larpExe")),
        base,
        home.program,
    ) else {
        return;
    };
    let own = program
        .file_stem()
        .is_some_and(|stem| stem.to_string_lossy().eq_ignore_ascii_case(home.program));
    let exe_dir = program.parent().map(Path::to_path_buf).unwrap_or_default();
    let data = path_of(paths, "dataDir")
        .or_else(|| {
            game.iter()
                .map(|g| g.join("data"))
                .chain([exe_dir.join("data")])
                .find(|d| d.is_dir())
        })
        .unwrap_or_else(|| base.join("data"));
    let cache = path_of(paths, "cacheDir")
        .or_else(|| Some(exe_dir.join("cache")).filter(|c| c.is_dir()))
        .unwrap_or_else(|| base.join("cache"));
    let bindings = path_of(paths, "bindings")
        .filter(|b| b.is_file())
        .or_else(|| {
            game.iter()
                .map(|g| g.join("bindings.ini"))
                .chain([data.join("bindings.ini")])
                .find(|b| b.is_file())
        });
    let mods = path_of(paths, "modsDir").filter(|m| m.is_dir());
    out.loose.push(Loose {
        launcher: launcher.to_owned(),
        program,
        data: Some(data),
        cache: Some(cache),
        bindings,
        mods,
        hint: home.repo.filter(|_| own).map(str::to_owned),
        ..Loose::default()
    });
}

fn whiskey_switches(text: &str, carry: &mut Carry) {
    let larp = &crate::launch_profile::PROFILES[0];
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_uppercase();
        let name = if key.starts_with("LARP_") {
            key
        } else {
            format!("LARP_{key}")
        };
        carry.take(&name, value.trim(), Some(larp));
    }
}

pub(crate) fn dvrs_own(dir: &Path) -> bool {
    let lower = |p: &Path| p.to_string_lossy().replace('/', "\\").to_ascii_lowercase();
    let root = lower(&crate::launcher::workspace());
    !root.is_empty() && lower(dir).starts_with(&root)
}

pub(crate) fn whiskey(local: &Path, out: &mut Scan) {
    let file = local.join("Whiskey").join("whiskey-config.json");
    let Some(config) = read_json(&file) else {
        return;
    };
    if let Some(game) = path_of(&config, "game_dir") {
        push_game(&mut out.game_dirs, WHISKEY, game);
    }
    if let Some(language) = text_of(&config, "ui_lang").filter(|l| !l.eq_ignore_ascii_case("en")) {
        out.languages.push((WHISKEY.to_owned(), language));
    }
    let Some(root) = path_of(&config, "runtime_root") else {
        return;
    };
    let program = Some(root.join("larp.exe"))
        .filter(|beside| beside.is_file())
        .unwrap_or_else(|| root.join("bin").join("larp.exe"));
    if !program.is_file() || dvrs_own(&root) {
        return;
    }
    let controls = path_of(&config, "controls_ini")
        .filter(|c| c.is_file())
        .or_else(|| package_controls(&program));
    out.loose.push(Loose {
        launcher: WHISKEY.to_owned(),
        data: Some(path_of(&config, "data_dir").unwrap_or_else(|| root.join("data"))),
        cache: Some(path_of(&config, "cache_dir").unwrap_or_else(|| root.join("cache"))),
        controls,
        program,
        repo: Some(WHISKEY_REPO.to_owned()),
        ..Loose::default()
    });
    let mut carry = Carry {
        launcher: WHISKEY.to_owned(),
        repo: WHISKEY_REPO.to_owned(),
        from: vec![file],
        ..Carry::default()
    };
    whiskey_switches(
        config["extra_switches"].as_str().unwrap_or_default(),
        &mut carry,
    );
    if config["has_configured"].as_bool() == Some(true) {
        carry.series_s = config["console"]
            .as_str()
            .map(|c| c.trim().eq_ignore_ascii_case("series-s"));
    }
    let budget = config["stream_budget"]
        .as_str()
        .and_then(|b| b.trim().parse::<u32>().ok())
        .filter(|mb| *mb >= 1024);
    if let Some(mb) = budget {
        carry.args.push(format!("--stream-budget {mb}"));
    }
    if !carry.is_empty() {
        out.carried.push(carry);
    }
}

fn unquoted(value: &str) -> String {
    let value = value.trim();
    let Some(inner) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) else {
        return value.to_owned();
    };
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub(crate) fn ini_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside_section = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside_section = line.eq_ignore_ascii_case(&format!("[{section}]"));
            continue;
        }
        if !inside_section {
            continue;
        }
        if let Some((name, value)) = line.split_once('=') {
            if name.trim().eq_ignore_ascii_case(key) {
                return Some(unquoted(value)).filter(|v| !v.trim().is_empty());
            }
        }
    }
    None
}

fn plain_repo(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let part = |p: Option<&str>| {
        p.is_some_and(|p| {
            !p.is_empty()
                && p != "."
                && p != ".."
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        })
    };
    part(parts.next()) && part(parts.next()) && parts.next().is_none()
}

fn xsemu_catalog(data: &Path) -> Vec<(String, String)> {
    let Some(catalog) = read_json(&data.join("runner-catalog.json")) else {
        return Vec::new();
    };
    catalog["runners"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let id = text_of(entry, "id")?.to_ascii_lowercase();
            let repo = text_of(entry, "repo").filter(|r| plain_repo(r))?;
            let forge = text_of(entry, "forge")
                .filter(|f| f.starts_with("https://") && !f.contains(char::is_whitespace));
            let url = match forge {
                Some(forge) => format!("{}/{repo}", forge.trim_end_matches('/')),
                None => repo,
            };
            Some((id, url))
        })
        .collect()
}

fn xsemu_runner(dir: &Path, id: &str, catalog: &[(String, String)], out: &mut Scan) {
    let record = read_json(&dir.join("runner.json"));
    let adopted = read_json(&dir.join("adopted.json"));
    if record.is_none() && adopted.is_none() {
        return;
    }
    let adopted_path = |key: &str| adopted.as_ref().and_then(|a| path_of(a, key));
    let install = adopted_path("program").or_else(|| {
        ["app", "bin"]
            .iter()
            .map(|name| dir.join(name))
            .find(|d| d.is_dir())
    });
    let Some(install) = install.filter(|d| d.is_dir()) else {
        return;
    };
    let home = adopted_path("home").unwrap_or_else(|| dir.to_path_buf());
    let named = record
        .as_ref()
        .and_then(|r| text_of(r, "executable"))
        .and_then(|rel| inside(&install, &rel))
        .filter(|p| p.is_file());
    let Some(program) = named.or_else(|| crate::find_builds::find_program(&install, id)) else {
        return;
    };
    let cache = adopted_path("cache").unwrap_or_else(|| home.join("cache"));
    out.loose.push(Loose {
        launcher: XSEMU.to_owned(),
        controls: package_controls(&program),
        program,
        data: Some(home.join("data")).filter(|d| d.is_dir()),
        cache: Some(cache).filter(|c| c.is_dir()),
        repo: catalog
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(id))
            .map(|(_, repo)| repo.clone()),
        id: Some(id.to_owned()),
        ..Loose::default()
    });
}

pub(crate) fn xsemu_runners_in(
    roots: &[PathBuf],
    placed: &[(String, PathBuf)],
    catalog: &[(String, String)],
    out: &mut Scan,
) {
    let mut done: Vec<PathBuf> = Vec::new();
    for root in roots {
        for entry in std::fs::read_dir(root).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with(['_', '.']) || !entry.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let dir = entry.path();
            if !done.contains(&dir) {
                xsemu_runner(&dir, &name, catalog, out);
                done.push(dir);
            }
        }
    }
    for (id, folder) in placed {
        let dir = folder.join(id);
        if !done.contains(&dir) && dir.is_dir() {
            xsemu_runner(&dir, id, catalog, out);
            done.push(dir);
        }
    }
}

pub(crate) fn xsemu(local: &Path, out: &mut Scan) {
    let data = std::env::var_os("XSEMU_LAUNCHER_DATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| local.join("XSEmu").join("XSEmuLauncher"));
    let settings = std::fs::read_to_string(data.join("settings.ini")).unwrap_or_default();
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("XSEMU_RUNNERS_DIR").filter(|v| !v.is_empty()) {
        roots.push(PathBuf::from(dir));
    }
    if let Some(dir) = ini_value(&settings, "runners", "folder") {
        roots.push(PathBuf::from(dir));
    }
    roots.push(local.join("XSEmu").join("runners"));
    roots.retain(|r| on_this_pc(r));
    let placed: Vec<(String, PathBuf)> = ini_value(&settings, "runners", "locations")
        .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok())
        .and_then(|map| map.as_object().cloned())
        .map(|map| {
            map.into_iter()
                .filter_map(|(id, folder)| {
                    let folder = PathBuf::from(folder.as_str()?.trim());
                    let plain = !id.is_empty()
                        && id
                            .chars()
                            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
                    (plain && on_this_pc(&folder)).then_some((id, folder))
                })
                .collect()
        })
        .unwrap_or_default();
    xsemu_runners_in(&roots, &placed, &xsemu_catalog(&data), out);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_port_dvr_installed_itself_is_never_found_as_another_launchers() {
        let own = crate::launcher::workspace()
            .join("target")
            .join("thelucyyferr_whiskey")
            .join("from-release")
            .join("app");
        assert!(dvrs_own(&own));
        let upper = PathBuf::from(own.to_string_lossy().to_uppercase());
        assert!(dvrs_own(&upper));
        assert!(!dvrs_own(Path::new("D:/Games/Whiskey/runtime")));
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-profiles-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn file(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn json_path(path: &Path) -> String {
        serde_json::to_string(&path.display().to_string()).unwrap()
    }

    #[test]
    fn a_vodka_launcher_profile_gives_its_program_saves_cache_keys_and_mods() {
        let root = temp("vodka");
        let base = root.join("Roaming").join("app.skuza.vodka");
        let install = root.join("Local").join("VODKA");
        let game = root.join("Game");
        let data = root.join("VodkaData");
        let mods = root.join("VodkaMods");
        file(&install.join("vodka.exe"), "MZ");
        file(&install.join("vodka-launcher.exe"), "MZ");
        file(&game.join(crate::launcher::EXE_NAME), "MZ");
        file(&game.join("bindings.ini"), "[keys]\n");
        std::fs::create_dir_all(data.join("7952987A")).unwrap();
        std::fs::create_dir_all(&mods).unwrap();
        file(
            &base.join("launcher-config.json"),
            &format!(
                r#"{{
  "paths": {{
    "gameDir": {game},
    "larpExe": {exe},
    "dataDir": {data},
    "cacheDir": "",
    "bindings": "",
    "shaderReplace": "",
    "modsDir": {mods}
  }},
  "launch": {{ "console": "series-s", "resolution": "default", "skipIntro": true }},
  "theme": {{ "preset": "ember", "colors": {{}} }},
  "language": "pt-BR"
}}"#,
                game = json_path(&game),
                exe = json_path(&install.join("vodka.exe")),
                data = json_path(&data),
                mods = json_path(&mods),
            ),
        );
        let mut scan = Scan::default();
        profiles(&root.join("Roaming"), &mut scan);
        assert_eq!(scan.loose.len(), 1);
        let found = &scan.loose[0];
        assert_eq!(found.launcher, VODKA);
        assert_eq!(found.program, install.join("vodka.exe"));
        assert_eq!(found.data.as_deref(), Some(data.as_path()));
        assert_eq!(found.cache.as_deref(), Some(base.join("cache").as_path()));
        assert_eq!(
            found.bindings.as_deref(),
            Some(game.join("bindings.ini").as_path())
        );
        assert_eq!(found.mods.as_deref(), Some(mods.as_path()));
        assert_eq!(found.hint.as_deref(), Some("skuza-oss/vodka"));
        assert!(found.repo.is_none());
        assert_eq!(scan.game_dirs, vec![(VODKA.to_owned(), game.clone())]);
        assert_eq!(scan.languages, vec![(VODKA.to_owned(), "pt-BR".to_owned())]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_tequila_profile_without_paths_uses_its_own_folders_and_never_the_launcher() {
        let root = temp("tequila");
        let base = root.join("app.tequila.launcher");
        let unpacked = root.join("tequila-win64");
        file(&unpacked.join("tequila.exe"), "MZ");
        file(&unpacked.join("tequila-launcher.exe"), "MZ");
        file(
            &base.join("launcher-config.json"),
            &format!(
                r#"{{"paths":{{"gameDir":"","larpExe":{front}}},"language":"auto"}}"#,
                front = json_path(&unpacked.join("tequila-launcher.exe")),
            ),
        );
        let mut scan = Scan::default();
        vodka_like(&TEQUILA_HOME, &base, &mut scan);
        assert!(scan.loose.is_empty(), "the launcher itself is not the game");
        file(
            &base.join("launcher-config.json"),
            &format!(
                r#"{{"paths":{{"larpExe":{exe}}}}}"#,
                exe = json_path(&unpacked.join("tequila.exe")),
            ),
        );
        let mut scan = Scan::default();
        vodka_like(&TEQUILA_HOME, &base, &mut scan);
        let found = &scan.loose[0];
        assert_eq!(found.program, unpacked.join("tequila.exe"));
        assert_eq!(found.hint.as_deref(), Some("recompdev/tequila"));
        assert_eq!(found.data.as_deref(), Some(base.join("data").as_path()));
        assert_eq!(found.cache.as_deref(), Some(base.join("cache").as_path()));
        assert!(found.bindings.is_none() && found.mods.is_none());
        assert!(scan.languages.is_empty());
        let mandy = root.join("app.mandy.launcher");
        let runtime = root.join("Mandy").join("leonida.exe");
        file(&runtime, "MZ");
        file(
            &mandy.join("launcher-config.json"),
            &format!(
                r#"{{"paths":{{"leonidaExe":{exe}}}}}"#,
                exe = json_path(&runtime),
            ),
        );
        let mut scan = Scan::default();
        profiles(&root, &mut scan);
        let found = &scan.loose[1];
        assert_eq!(found.program, runtime);
        assert_eq!(found.hint.as_deref(), Some("ProjectLeonida/mandy"));
        assert_eq!(found.data.as_deref(), Some(mandy.join("data").as_path()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_portable_vodka_folder_is_its_own_profile_and_an_old_larp_name_means_vodka() {
        let root = temp("portable");
        file(&root.join("vodka.exe"), "MZ");
        file(&root.join("larp.exe"), "MZ");
        file(&root.join("vodka-launcher.exe"), "MZ");
        assert!(!portable(&root));
        file(&root.join("vodka-portable.txt"), "");
        assert!(portable(&root));
        let mut scan = Scan::default();
        vodka_like(portable_home("vodka-launcher.exe"), &root, &mut scan);
        assert_eq!(scan.loose[0].program, root.join("vodka.exe"));
        assert_eq!(scan.loose[0].launcher, VODKA);
        assert_eq!(
            scan.loose[0].hint, None,
            "VODKA and Vodka-RDNA both ship vodka-launcher.exe"
        );
        assert_eq!(
            scan.loose[0].data.as_deref(),
            Some(root.join("data").as_path())
        );
        file(
            &root.join("launcher-config.json"),
            &format!(
                r#"{{"paths":{{"larpExe":{exe}}}}}"#,
                exe = json_path(&root.join("larp.exe"))
            ),
        );
        let mut scan = Scan::default();
        vodka_like(portable_home("VODKA-LAUNCHER.EXE"), &root, &mut scan);
        assert_eq!(scan.loose[0].program, root.join("vodka.exe"));
        assert_eq!(
            portable_home("Tequila-Launcher.exe").repo,
            Some("recompdev/tequila")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn whiskeys_config_names_its_runtime_folders_keys_and_switches() {
        let root = temp("whiskey");
        let local = root.join("Local");
        let runtime = root.join("WHISKEY LAUNCHER");
        let data = root.join("WhiskeyData");
        let keys = root.join("my-controls.ini");
        file(&runtime.join("Whiskey.exe"), "MZ");
        file(&runtime.join("bin").join("larp.exe"), "MZ");
        file(&keys, "profile = classic\n");
        std::fs::create_dir_all(&data).unwrap();
        file(
            &local.join("Whiskey").join("whiskey-config.json"),
            &format!(
                r#"{{
  "game_dir": "",
  "runtime_root": {runtime},
  "cache_dir": "",
  "data_dir": {data},
  "controls_ini": {keys},
  "console": "series-x",
  "stream_budget": "2048",
  "extra_switches": "TRAINER=1\n# a note\nLARP_FIRST_PERSON=1\nLARP_CACHE_DIR=D:\\elsewhere\nnot a switch",
  "ui_lang": "es",
  "has_configured": true
}}"#,
                runtime = json_path(&runtime),
                data = json_path(&data),
                keys = json_path(&keys),
            ),
        );
        let mut scan = Scan::default();
        whiskey(&local, &mut scan);
        let found = &scan.loose[0];
        assert_eq!(found.launcher, WHISKEY);
        assert_eq!(found.program, runtime.join("bin").join("larp.exe"));
        assert_eq!(found.data.as_deref(), Some(data.as_path()));
        assert_eq!(
            found.cache.as_deref(),
            Some(runtime.join("cache").as_path())
        );
        assert_eq!(found.controls.as_deref(), Some(keys.as_path()));
        assert_eq!(found.repo.as_deref(), Some(WHISKEY_REPO));
        let carry = &scan.carried[0];
        assert_eq!(
            carry.switches,
            vec![
                ("LARP_TRAINER".to_owned(), "1".to_owned()),
                ("LARP_FIRST_PERSON".to_owned(), "1".to_owned())
            ]
        );
        assert_eq!(carry.series_s, Some(false));
        assert_eq!(carry.args, vec!["--stream-budget 2048".to_owned()]);
        assert_eq!(scan.languages, vec![(WHISKEY.to_owned(), "es".to_owned())]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn xsemu_runners_are_read_where_xsemu_installed_or_adopted_them() {
        let root = temp("xsemu");
        let runners = root.join("runners");
        let own = runners.join("larpcity");
        file(&own.join("app").join("bin").join("larp.exe"), "MZ");
        std::fs::create_dir_all(own.join("data").join("7952987A")).unwrap();
        std::fs::create_dir_all(own.join("cache")).unwrap();
        file(
            &own.join("runner.json"),
            r#"{"id":"larpcity","version":"v1.3.0","executable":"bin/larp.exe","installedAt":"2026-12-10T10:00:00Z","source":"release v1.3.0"}"#,
        );
        let player = root.join("D").join("My Larp");
        file(&player.join("bin").join("larp.exe"), "MZ");
        std::fs::create_dir_all(player.join("data")).unwrap();
        let adopted = runners.join("larp-amd");
        file(
            &adopted.join("adopted.json"),
            &format!(
                r#"{{"program":{program},"folder":{folder},"home":{home}}}"#,
                program = json_path(&player),
                folder = json_path(&player),
                home = json_path(&player),
            ),
        );
        file(
            &adopted.join("runner.json"),
            r#"{"id":"larp-amd","version":"Custom version","executable":"bin/larp.exe","source":"adopted"}"#,
        );
        std::fs::create_dir_all(runners.join("_toolchains").join("x")).unwrap();
        std::fs::create_dir_all(runners.join("empty")).unwrap();
        let mut scan = Scan::default();
        xsemu_runners_in(std::slice::from_ref(&runners), &[], &[], &mut scan);
        assert_eq!(scan.loose.len(), 2);
        let amd = scan
            .loose
            .iter()
            .find(|l| l.program.starts_with(&player))
            .unwrap();
        assert_eq!(amd.launcher, XSEMU);
        assert_eq!(amd.data.as_deref(), Some(player.join("data").as_path()));
        assert!(amd.cache.is_none());
        let city = scan
            .loose
            .iter()
            .find(|l| l.program.starts_with(&own))
            .unwrap();
        assert_eq!(city.program, own.join("app").join("bin").join("larp.exe"));
        assert_eq!(city.data.as_deref(), Some(own.join("data").as_path()));
        assert_eq!(city.cache.as_deref(), Some(own.join("cache").as_path()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn xsemus_settings_name_a_moved_runners_folder() {
        let text = "[General]\nfolder=C:/nope\n\n[runners]\nexpanded=larpcity\nfolder=D:/Runners\nlocations=\"{\\\"vodka\\\":\\\"E:/Fast\\\"}\"\n";
        assert_eq!(
            ini_value(text, "runners", "folder").as_deref(),
            Some("D:/Runners")
        );
        assert_eq!(
            ini_value(text, "runners", "locations").as_deref(),
            Some("{\"vodka\":\"E:/Fast\"}")
        );
        assert_eq!(ini_value(text, "runners", "missing"), None);
    }
}
