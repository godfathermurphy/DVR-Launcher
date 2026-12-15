use super::find_actions::{adopt_checkout, head_commit, Pick};
use super::*;
use crate::elsewhere::Spot;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct BroughtOver {
    from: Vec<String>,
    settings: bool,
    pictures: usize,
    builds: Vec<String>,
    saves: usize,
    ready: bool,
}

impl BroughtOver {
    fn came_from(&mut self, name: &str) {
        if !self.from.iter().any(|known| known == name) {
            self.from.push(name.to_owned());
        }
    }

    fn first_start(&self) -> bool {
        self.settings || self.pictures > 0
    }

    fn says_something(&self) -> bool {
        self.first_start() || !self.builds.is_empty() || self.saves > 0
    }

    pub(super) fn ready(&self) -> bool {
        self.ready
    }
}

pub(crate) fn predecessor_settings() -> Option<Saved> {
    settings_from(&brand::roaming_base())
}

fn settings_from(roaming: &Path) -> Option<Saved> {
    brand::PREDECESSORS.iter().find_map(|(name, folder)| {
        let mut saved = crate::settings_store::read_folder(&roaming.join(folder))?;
        saved.brought_from(name);
        Some(saved)
    })
}

impl Saved {
    fn brought_from(&mut self, name: &str) {
        self.install_dir.clear();
        self.notice_accepted = 0;
        self.share_reports = false;
        self.agent_access = false;
        self.agent_runner_on = false;
        self.agent_runner_auto_approve = false;
        self.harness_on = false;
        if !crate::proxy::valid(self.proxy_url.trim()) {
            self.proxy_url.clear();
        }
        self.fsr_dll = self
            .fsr_dll
            .take()
            .filter(|path| crate::launch_profile::safe_switch("VICTORY_FSR_DLL", path));
        self.extra_env = safe_switches(&self.extra_env);
        for launch in self.project_launch.values_mut() {
            launch.switches = launch.switches.as_deref().map(safe_switches);
        }
        for preset in &mut self.launch_presets {
            preset.switches = preset.switches.as_deref().map(safe_switches);
        }
        let mut news = BroughtOver {
            settings: true,
            ..BroughtOver::default()
        };
        news.came_from(name);
        self.brought_over = Some(news);
    }
}

fn safe_switches(text: &str) -> String {
    text.lines()
        .filter(|line| {
            line.split_once('=')
                .is_none_or(|(name, value)| crate::launch_profile::safe_switch(name.trim(), value))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(crate) fn predecessor_game_dirs(roaming: &Path) -> Vec<(String, PathBuf)> {
    brand::PREDECESSORS
        .iter()
        .filter_map(|(name, folder)| {
            let saved = crate::settings_store::read_folder(&roaming.join(folder))?;
            let dir = saved.game_dir.trim();
            (!dir.is_empty()).then(|| ((*name).to_owned(), PathBuf::from(dir)))
        })
        .collect()
}

pub(crate) fn predecessor_workspaces(local: &Path, roaming: &Path) -> Vec<(String, PathBuf)> {
    let mut out: Vec<(String, PathBuf)> = Vec::new();
    for (name, folder) in brand::PREDECESSORS {
        let chosen = crate::settings_store::read_folder(&roaming.join(folder))
            .map(|saved| PathBuf::from(saved.install_dir.trim()))
            .filter(|dir| dir.is_absolute());
        for dir in chosen.into_iter().chain([local.join(folder)]) {
            let holds = ["repos", "target", "data"]
                .iter()
                .any(|part| dir.join(part).is_dir());
            if holds && !out.iter().any(|(_, known)| same_place(known, &dir)) {
                out.push(((*name).to_owned(), dir));
            }
        }
    }
    out
}

fn same_place(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => same_folder(a, b),
    }
}

fn old_slugs(repo: &str) -> Vec<String> {
    let mut names = vec![slug(repo)];
    let old = repo.replace('/', "_");
    let plain = Path::new(&old).file_name() == Some(std::ffi::OsStr::new(&old))
        && !old.contains(':')
        && old != slug(repo);
    if plain {
        names.push(old);
    }
    names
}

fn names_folder(repo: &str, folder: &str) -> bool {
    old_slugs(repo)
        .iter()
        .any(|name| name.eq_ignore_ascii_case(folder))
}

pub(super) struct OldBuild {
    target: PathBuf,
    program: PathBuf,
    victory: bool,
    built: Option<String>,
    release: Option<release::Record>,
}

fn old_build(target: &Path) -> Option<OldBuild> {
    let marked = ["mandyhub-rust.json", "built-from.txt", release::RECORD]
        .iter()
        .any(|name| target.join(name).is_file());
    if !marked {
        return None;
    }
    let record: Option<RustInstall> = std::fs::read(target.join("mandyhub-rust.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok());
    let (program, victory) = match record {
        Some(RustInstall {
            executable: Some(exe),
            victory,
        }) => (within(target, &exe)?, victory),
        Some(RustInstall {
            executable: None, ..
        }) => return None,
        None => (victory_program(&target.join("release")), true),
    };
    let built = std::fs::read_to_string(target.join("built-from.txt"))
        .ok()
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());
    program.is_file().then(|| OldBuild {
        target: target.to_path_buf(),
        program,
        victory,
        built,
        release: release::read(target),
    })
}

fn within(target: &Path, exe: &Path) -> Option<PathBuf> {
    if exe.is_absolute() {
        return Some(exe.to_path_buf());
    }
    let root = target.parent()?.parent()?;
    let mut path = target.to_path_buf();
    for part in exe.components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            Component::ParentDir => {
                if !path.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    path.starts_with(root).then_some(path)
}

pub(super) fn old_build_beside(checkout: &Path) -> Option<OldBuild> {
    let name = checkout.file_name()?;
    let repos = checkout.parent()?;
    if !repos
        .file_name()?
        .to_string_lossy()
        .eq_ignore_ascii_case("repos")
    {
        return None;
    }
    old_build(&repos.parent()?.join("target").join(name))
}

fn keep_records(from: &Path, files: &[PathBuf]) -> Result<(), String> {
    for kept in files {
        let Some(name) = kept.file_name() else {
            continue;
        };
        let old = from.join(name);
        if !old.is_file() || kept.exists() {
            continue;
        }
        if let Some(dir) = kept.parent() {
            std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        }
        std::fs::copy(&old, kept).map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub(super) fn record_old_build(
    repo: &str,
    old: &OldBuild,
    commit: impl FnOnce() -> Option<String>,
) -> Result<(), String> {
    let target = target_dir(repo);
    let written = (|| -> Result<(), String> {
        std::fs::create_dir_all(&target).map_err(|error| error.to_string())?;
        if let Some(record) = &old.release {
            release::write(&target, record)?;
        }
        if let Some(built) = old.built.clone().or_else(commit) {
            std::fs::write(built_file(repo), built).map_err(|error| error.to_string())?;
        }
        keep_records(&old.target, &[archive_hash_file(repo)])?;
        record_rust_install(
            repo,
            &RustInstall {
                executable: Some(old.program.clone()),
                victory: old.victory,
            },
        )
    })();
    if written.is_err() {
        for file in [
            rust_install_file(repo),
            built_file(repo),
            archive_hash_file(repo),
            target.join(release::RECORD),
        ] {
            let _ = std::fs::remove_file(file);
        }
    }
    written
}

fn linked_name(link: &Path, workspace: &Path) -> Option<std::ffi::OsString> {
    let real = std::fs::canonicalize(link).ok()?;
    let repos = std::fs::canonicalize(workspace.join("repos")).ok()?;
    if real.parent()? != repos {
        return None;
    }
    real.file_name().map(ToOwned::to_owned)
}

pub(super) fn old_story_places(projects: &[Project]) -> Vec<(String, PathBuf)> {
    story_places_in(
        &predecessor_workspaces(&brand::local_base(), &brand::roaming_base()),
        &workspace(),
        projects,
    )
}

fn story_places_in(
    workspaces: &[(String, PathBuf)],
    own: &Path,
    projects: &[Project],
) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    for (launcher, old) in workspaces {
        if same_place(old, own) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(old.join("data")) else {
            continue;
        };
        let mut found: Vec<(String, PathBuf)> = entries
            .flatten()
            .filter(|entry| entry.path().join(crate::save_transfer::TITLE).is_dir())
            .map(|entry| {
                let folder = entry.file_name().to_string_lossy().into_owned();
                let port = projects
                    .iter()
                    .find(|p| names_folder(&p.repo, &folder))
                    .map_or(folder, |p| p.name.clone());
                (format!("{port} · {launcher}"), entry.path())
            })
            .collect();
        found.sort();
        out.extend(found);
    }
    out
}

fn has_saves(data: &Path) -> bool {
    !crate::save_transfer::slots(&data.join(crate::save_transfer::TITLE).join("saves")).is_empty()
}

fn imported_zip(p: &Project) -> bool {
    p.custom && p.archive_exe.is_some()
}

impl App {
    pub(super) fn bringing_over(&self) -> bool {
        self.saved
            .brought_over
            .as_ref()
            .is_some_and(|news| !news.ready)
    }

    pub(super) fn bring_over_pictures(&mut self) {
        if crate::settings_store::file().exists() {
            return;
        }
        let (count, from) =
            crate::backgrounds::bring_over(&brand::local_base(), &crate::backgrounds::folder());
        if count == 0 {
            return;
        }
        let news = self
            .saved
            .brought_over
            .get_or_insert_with(BroughtOver::default);
        news.pictures = count;
        for name in &from {
            news.came_from(name);
        }
    }

    pub(super) fn adopt_workspace(
        &mut self,
        launcher: &str,
        old: &Path,
        projects: &[Project],
    ) -> bool {
        if same_place(old, &workspace()) {
            return false;
        }
        let mut changed = false;
        let mut reused = Vec::new();
        if let Ok(found) = self.find_builds(&old.join("repos").display().to_string()) {
            let picks: Vec<Pick> = found
                .iter()
                .filter(|f| f.skip.is_none())
                .filter(|f| !self.saved.elsewhere_ignored.contains(&project_key(&f.repo)))
                .map(|f| Pick {
                    folder: f.folder.clone(),
                    repo: f.repo.clone(),
                })
                .collect();
            let adopted = self.adopt_builds(picks);
            for f in &found {
                let taken = adopted
                    .iter()
                    .any(|a| a.repo == f.repo && a.error.is_none());
                if !taken && f.skip.is_none() {
                    continue;
                }
                if taken && (!f.checkout || project_installed(&f.repo)) {
                    reused.push(f.name.clone());
                }
                let program = old_build_beside(Path::new(&f.folder))
                    .map(|build| build.program.display().to_string())
                    .or_else(|| f.program.clone())
                    .unwrap_or_default();
                changed |= self.remember_spot(Spot {
                    launcher: launcher.to_owned(),
                    repo: f.repo.clone(),
                    label: f.name.clone(),
                    folder: f.folder.clone(),
                    program,
                    ..Spot::default()
                });
            }
        }
        let (more, spots) = self.adopt_old_targets(launcher, old, projects);
        reused.extend(more);
        changed |= spots;
        changed |= self.note_brought_builds(launcher, reused);
        changed
    }

    fn adopt_old_targets(
        &mut self,
        launcher: &str,
        old: &Path,
        projects: &[Project],
    ) -> (Vec<String>, bool) {
        let mut reused = Vec::new();
        let mut changed = false;
        for p in projects.iter().filter(|p| p.is_git() || imported_zip(p)) {
            let key = project_key(&p.repo);
            if self.saved.elsewhere_ignored.contains(&key)
                || self.saved.found_programs.contains_key(&key)
                || self.installed_on_disk(p)
                || rust_install(&p.repo).is_some()
                || built_file(&p.repo).exists()
                || release::read(&target_dir(&p.repo)).is_some()
            {
                continue;
            }
            let link = repo_dir(&p.repo);
            let names = old_slugs(&p.repo);
            let checkout = names
                .iter()
                .map(|name| old.join("repos").join(name))
                .find(|dir| dir.is_dir());
            let (folder, recorded) = if crate::platform::is_dir_link(&link) {
                let Some(name) = linked_name(&link, old) else {
                    continue;
                };
                let Some(build) = old_build(&old.join("target").join(&name)) else {
                    continue;
                };
                let recorded = record_old_build(&p.repo, &build, || head_commit(&link));
                (old.join("repos").join(name), recorded)
            } else if link.exists() {
                continue;
            } else if let Some(dir) = checkout {
                if !p.custom {
                    continue;
                }
                let recorded = adopt_checkout(p, &dir, None);
                if recorded.is_ok() && imported_zip(p) {
                    if let Some(name) = dir.file_name() {
                        let _ = keep_records(
                            &old.join("target").join(name),
                            &[built_file(&p.repo), archive_hash_file(&p.repo)],
                        );
                    }
                }
                (dir, recorded)
            } else {
                let Some((folder, build)) = names.iter().find_map(|name| {
                    let folder = old.join("target").join(name);
                    old_build(&folder).map(|build| (folder, build))
                }) else {
                    continue;
                };
                let recorded = record_old_build(&p.repo, &build, || None);
                (folder, recorded)
            };
            self.installed_cache.lock().unwrap().remove(&p.repo);
            if recorded.is_err() {
                continue;
            }
            let built = self.installed_on_disk(p);
            if built {
                reused.push(p.name.clone());
            }
            let program = p
                .archive_program()
                .unwrap_or_else(|| installed_exe(&p.repo));
            changed |= self.remember_spot(Spot {
                launcher: launcher.to_owned(),
                repo: p.repo.clone(),
                label: p.name.clone(),
                folder: folder.display().to_string(),
                program: if built {
                    program.display().to_string()
                } else {
                    String::new()
                },
                ..Spot::default()
            });
        }
        (reused, changed)
    }

    fn note_brought_builds(&mut self, from: &str, names: Vec<String>) -> bool {
        if names.is_empty() {
            return false;
        }
        let news = self
            .saved
            .brought_over
            .get_or_insert_with(BroughtOver::default);
        news.came_from(from);
        for name in names {
            if !news.builds.contains(&name) {
                news.builds.push(name);
            }
        }
        true
    }

    pub(super) fn keep_brought_build_out(&mut self, repo: &str) {
        let key = project_key(repo);
        let brought = self.saved.found_elsewhere.iter().any(|spot| {
            project_key(&spot.repo) == key
                && brand::PREDECESSORS
                    .iter()
                    .any(|(name, _)| *name == spot.launcher)
        });
        if brought && !self.saved.elsewhere_ignored.contains(&key) {
            self.saved.elsewhere_ignored.push(key);
        }
    }

    pub(crate) fn tell_brought_over(&mut self) -> bool {
        if !self.bringing_over() {
            return false;
        }
        let first = self
            .saved
            .brought_over
            .as_ref()
            .is_some_and(BroughtOver::first_start);
        let saves = if first {
            old_story_places(&[])
                .iter()
                .filter(|(_, data)| has_saves(data))
                .count()
        } else {
            0
        };
        let Some(news) = self.saved.brought_over.as_mut() else {
            return false;
        };
        news.saves = saves;
        news.ready = true;
        if !news.says_something() {
            self.saved.brought_over = None;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(tag: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("dvr-predecessors-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn file(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    fn put_save(data: &Path) {
        let version = data
            .join(crate::save_transfer::TITLE)
            .join("saves")
            .join("0009000000000001")
            .join("config")
            .join(crate::save_wgs::container_folder("Slot01"))
            .join("v1");
        file(&version.join("0"), b"save");
        file(
            &version.join("manifest"),
            &crate::save_transfer::manifest(["Slot01", "Vice City", "blob0"]),
        );
    }

    const VILAUNCHER_SETTINGS: &str = r#"{
  "game_dir": "D:\\Games\\GTA VI",
  "install_dir": "D:\\VILauncher",
  "cache_dir": "D:\\Shaders",
  "favorites": ["owner/port"],
  "custom": [{"name": "My port", "repo": "https://example.com/me/port.git", "branch": null, "gpu": [], "fps": null, "render": null, "verified": false, "summary": "", "custom": true}],
  "extra_env": "VICTORY_ASYNC_SUBMIT=1\nVICTORY_HOME=\\\\203.0.113.5\\home\n# kept note",
  "project_launch": {
    "owner/port": {"args": "--fast", "switches": "VICTORY_FSR_DLL=\\\\203.0.113.5\\s\\fsr.dll\nVICTORY_RT=0"},
    "owner/broken": {"graphics": "not graphics"}
  },
  "launch_presets": [{"name": "mine", "args": "", "switches": "LARP_SDL_PATH=//203.0.113.5/s\nVICTORY_DLSS=1"}],
  "fsr_dll": "\\\\203.0.113.5\\s\\fsr.dll",
  "proxy_url": "socks5://127.0.0.1:1080",
  "notice_accepted": 2,
  "agent_access": true,
  "agent_runner_auto_approve": true,
  "harness_on": true,
  "language": "ar",
  "list_sort": "not a number",
  "discord_presence": true,
  "found_programs": {"owner/other": "C:\\Ports\\other.exe"}
}"#;

    #[test]
    fn vilauncher_settings_are_read_into_dvr_settings_without_its_folder_or_unsafe_switches() {
        let roaming = scratch("settings");
        assert!(settings_from(&roaming).is_none());
        file(
            &roaming.join("VILauncher").join("settings.json"),
            format!("\u{feff}{VILAUNCHER_SETTINGS}").as_bytes(),
        );
        let saved = settings_from(&roaming).unwrap();
        assert_eq!(saved.install_dir, "");
        assert_eq!(saved.game_dir, "D:\\Games\\GTA VI");
        assert_eq!(saved.cache_dir, "D:\\Shaders");
        assert_eq!(saved.favorites, ["owner/port"]);
        assert_eq!(saved.custom.len(), 1);
        assert_eq!(saved.custom[0].repo, "https://example.com/me/port.git");
        assert_eq!(saved.extra_env, "VICTORY_ASYNC_SUBMIT=1\n# kept note");
        let port = &saved.project_launch["owner/port"];
        assert_eq!(port.args.as_deref(), Some("--fast"));
        assert_eq!(port.switches.as_deref(), Some("VICTORY_RT=0"));
        assert!(!saved.project_launch.contains_key("owner/broken"));
        assert_eq!(saved.launch_presets.len(), 1);
        assert_eq!(
            saved.launch_presets[0].switches.as_deref(),
            Some("VICTORY_DLSS=1")
        );
        assert_eq!(saved.fsr_dll, None);
        assert_eq!(saved.proxy_url, "");
        assert_eq!(saved.notice_accepted, 0);
        assert!(!saved.agent_access && !saved.agent_runner_auto_approve && !saved.harness_on);
        assert_eq!(saved.language.as_deref(), Some("ar"));
        assert_eq!(saved.list_sort, 0);
        assert_eq!(saved.found_programs["owner/other"], "C:\\Ports\\other.exe");
        let news = saved.brought_over.unwrap();
        assert_eq!(news.from, ["VILauncher"]);
        assert!(news.settings && !news.ready);
        let _ = fs::remove_dir_all(&roaming);
    }

    #[test]
    fn mandyhub_settings_come_from_its_ron_store_and_vilauncher_comes_first() {
        let roaming = scratch("ron");
        let app = r#"(game_dir:"E:/Game",install_dir:"E:/Mandyhub",favorites:["owner/mandy"],series_s:true,render_scale:0.75)"#;
        let store: std::collections::HashMap<String, String> =
            [("app".to_owned(), app.to_owned())].into();
        file(
            &roaming.join("Mandyhub").join("data").join("app.ron"),
            ron::to_string(&store).unwrap().as_bytes(),
        );
        let saved = settings_from(&roaming).unwrap();
        assert_eq!(saved.game_dir, "E:/Game");
        assert_eq!(saved.install_dir, "");
        assert_eq!(saved.favorites, ["owner/mandy"]);
        assert!(saved.series_s);
        assert_eq!(saved.render_scale, 0.75);
        assert_eq!(saved.brought_over.unwrap().from, ["Mandyhub"]);
        assert_eq!(
            predecessor_game_dirs(&roaming),
            [("Mandyhub".to_owned(), PathBuf::from("E:/Game"))]
        );
        file(
            &roaming.join("VILauncher").join("settings.json"),
            br#"{"game_dir": "F:/Newer", "favorites": ["owner/newer"]}"#,
        );
        let saved = settings_from(&roaming).unwrap();
        assert_eq!(saved.game_dir, "F:/Newer");
        assert_eq!(saved.brought_over.unwrap().from, ["VILauncher"]);
        let _ = fs::remove_dir_all(&roaming);
    }

    #[test]
    fn old_workspaces_are_the_known_folders_and_the_chosen_install_folder() {
        let root = scratch("workspaces");
        let (local, roaming) = (root.join("local"), root.join("roaming"));
        let chosen = root.join("Elsewhere").join("VILauncher");
        fs::create_dir_all(chosen.join("repos")).unwrap();
        fs::create_dir_all(local.join("VILauncher").join("target")).unwrap();
        fs::create_dir_all(local.join("VI Launcher")).unwrap();
        fs::create_dir_all(local.join("Mandyhub").join("data")).unwrap();
        file(
            &roaming.join("VILauncher").join("settings.json"),
            serde_json::json!({ "install_dir": chosen.display().to_string() })
                .to_string()
                .as_bytes(),
        );
        file(
            &roaming.join("Mandyhub").join("settings.json"),
            br#"{"install_dir": "repos"}"#,
        );
        assert_eq!(
            predecessor_workspaces(&local, &roaming),
            [
                ("VILauncher".to_owned(), chosen),
                ("VILauncher".to_owned(), local.join("VILauncher")),
                ("Mandyhub".to_owned(), local.join("Mandyhub")),
            ]
        );
        assert!(predecessor_workspaces(&root.join("none"), &root.join("none")).is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn old_builds_are_read_from_the_old_target_folder_and_stay_inside_it() {
        let root = scratch("builds");
        let old = root.join("VILauncher");
        let target = old.join("target");
        let victory = crate::platform::exe_name("victory");
        file(&target.join("a/built-from.txt"), b"c0ffee\n");
        file(&target.join("a/release").join(&victory), b"MZ");
        let a = old_build(&target.join("a")).unwrap();
        assert_eq!(a.program, target.join("a/release").join(&victory));
        assert!(a.victory);
        assert_eq!(a.built.as_deref(), Some("c0ffee"));
        assert!(a.release.is_none());
        let record = |name: &str, json: &str| {
            file(
                &target.join(name).join("mandyhub-rust.json"),
                json.as_bytes(),
            )
        };
        record(
            "b",
            r#"{"executable":"release/valhalla.exe","victory":true}"#,
        );
        file(&target.join("b/release/valhalla.exe"), b"MZ");
        assert_eq!(
            old_build(&target.join("b")).unwrap().program,
            target.join("b").join("release").join("valhalla.exe")
        );
        record(
            "c",
            r#"{"executable":"../../repos/c/bin/port.exe","victory":false}"#,
        );
        file(&old.join("repos/c/bin/port.exe"), b"MZ");
        let c = old_build(&target.join("c")).unwrap();
        assert_eq!(
            c.program,
            old.join("repos").join("c").join("bin").join("port.exe")
        );
        assert!(!c.victory);
        record(
            "d",
            r#"{"executable":"../../../outside.exe","victory":false}"#,
        );
        file(&root.join("outside.exe"), b"MZ");
        assert!(old_build(&target.join("d")).is_none());
        record(
            "e",
            r#"{"executable":"from-release/app/port.exe","victory":false}"#,
        );
        file(&target.join("e/from-release/app/port.exe"), b"MZ");
        let zip = release::Record {
            tag: "v1.2.0".into(),
            asset: "port.zip".into(),
            kind: release::Kind::Zip,
            source: None,
        };
        release::write(&target.join("e"), &zip).unwrap();
        assert_eq!(old_build(&target.join("e")).unwrap().release, Some(zip));
        file(&target.join("f/release").join(&victory), b"MZ");
        assert!(old_build(&target.join("f")).is_none());
        record("g", r#"{"executable":null,"victory":false}"#);
        assert!(old_build(&target.join("g")).is_none());
        file(&target.join("h/built-from.txt"), b"c0ffee");
        assert!(old_build(&target.join("h")).is_none());
        fs::create_dir_all(old.join("repos").join("a")).unwrap();
        assert!(old_build_beside(&old.join("repos").join("a")).is_some());
        assert!(old_build_beside(&old.join("elsewhere").join("a")).is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn old_saves_are_found_story_places_named_after_their_port() {
        let old = scratch("saves");
        let port = Project {
            name: "Port".into(),
            repo: "Owner/Port".into(),
            ..test_project()
        };
        put_save(&old.join("data").join("owner_port"));
        put_save(&old.join("data").join("someone_gone"));
        fs::create_dir_all(old.join("data").join("no_title")).unwrap();
        let workspaces = [("VILauncher".to_owned(), old.clone())];
        let places = story_places_in(&workspaces, &old.join("dvr"), std::slice::from_ref(&port));
        assert_eq!(
            places,
            [
                (
                    "Port · VILauncher".to_owned(),
                    old.join("data").join("owner_port")
                ),
                (
                    "someone_gone · VILauncher".to_owned(),
                    old.join("data").join("someone_gone")
                ),
            ]
        );
        assert!(places.iter().all(|(_, data)| has_saves(data)));
        assert!(!has_saves(&old.join("data").join("no_title")));
        assert!(story_places_in(&workspaces, &old, &[port]).is_empty());
        let _ = fs::remove_dir_all(&old);
    }

    #[test]
    fn only_switches_that_stay_on_this_pc_are_brought_over() {
        assert_eq!(
            safe_switches("VICTORY_RT=0\nVICTORY_CONFIG=\\\\host\\share\\v.ini\n\nLARP_LOG=info"),
            "VICTORY_RT=0\n\nLARP_LOG=info"
        );
        assert_eq!(old_slugs("owner/port"), ["owner_port"]);
        assert_eq!(
            old_slugs("owner/port+plus"),
            [slug("owner/port+plus"), "owner_port+plus".to_owned()]
        );
        assert_eq!(
            old_slugs("https://example.com/a/b"),
            [slug("https://example.com/a/b")]
        );
        assert!(old_slugs("C:evil/x").iter().all(|name| !name.contains(':')));
        #[cfg(windows)]
        assert_eq!(old_slugs(r"x\..\..\Documents").len(), 1);
    }

    #[test]
    fn a_notice_says_something_or_is_dropped() {
        let mut news = BroughtOver::default();
        assert!(!news.says_something());
        news.came_from("VILauncher");
        news.came_from("VILauncher");
        assert_eq!(news.from, ["VILauncher"]);
        assert!(!news.says_something());
        news.builds.push("Port".into());
        assert!(news.says_something() && !news.first_start());
        news.pictures = 2;
        assert!(news.first_start());
    }

    fn own_process(variable: &str, test: &str, tag: &str) -> Option<PathBuf> {
        if let Some(root) = std::env::var_os(variable) {
            return Some(PathBuf::from(root));
        }
        let root = scratch(tag);
        let result = Command::new(std::env::current_exe().unwrap())
            .env(variable, &root)
            .env("LOCALAPPDATA", root.join("local"))
            .env("APPDATA", root.join("roaming"))
            .env("XDG_DATA_HOME", root.join("local"))
            .env("HOME", root.join("home"))
            .args(["--exact", test, "--nocapture"])
            .output()
            .unwrap();
        let _ = fs::remove_dir_all(&root);
        assert!(
            result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        None
    }

    #[test]
    fn only_the_first_start_takes_the_earlier_launchers_settings_and_pictures() {
        let Some(root) = own_process(
            "DVR_TEST_PREDECESSOR_FIRST_START",
            "launcher::predecessors::tests::only_the_first_start_takes_the_earlier_launchers_settings_and_pictures",
            "first",
        ) else {
            return;
        };
        set_install_dir(root.join("dvr").to_str().unwrap());
        let old = brand::roaming_base().join("VILauncher");
        let settings = serde_json::json!({
            "game_dir": "D:/GTA VI",
            "install_dir": root.join("old-install").display().to_string(),
            "favorites": ["owner/port"],
            "agent_access": true,
        });
        file(&old.join("settings.json"), settings.to_string().as_bytes());
        let pictures = brand::local_base().join("VILauncher").join("backgrounds");
        file(&pictures.join("night.jpg"), b"jpeg");
        file(&pictures.join("notes.txt"), b"text");
        let saved = crate::settings_store::load();
        assert_eq!(saved.game_dir, "D:/GTA VI");
        assert_eq!(saved.install_dir, "");
        assert_eq!(saved.favorites, ["owner/port"]);
        assert!(!saved.agent_access);
        let mut app = App::without_background(Ctx::new(|| {}), saved);
        app.bring_over_pictures();
        let news = app.saved.brought_over.clone().unwrap();
        assert!(news.settings && news.pictures == 1 && news.from == ["VILauncher"]);
        assert!(app.bringing_over());
        assert_eq!(
            fs::read(crate::backgrounds::folder().join("night.jpg")).unwrap(),
            b"jpeg"
        );
        assert!(!crate::backgrounds::folder().join("notes.txt").exists());
        assert!(app.tell_brought_over());
        assert_eq!(app.saved.brought_over.as_ref().map(|n| n.saves), Some(0));
        crate::settings_store::save(&app.saved, &mut String::new());
        let again = crate::settings_store::load();
        assert!(again.brought_over.as_ref().is_some_and(BroughtOver::ready));
        file(
            &old.join("settings.json"),
            br#"{"game_dir": "E:/Changed", "favorites": ["owner/other"]}"#,
        );
        fs::remove_file(crate::backgrounds::folder().join("night.jpg")).unwrap();
        let mut later = App::without_background(Ctx::new(|| {}), crate::settings_store::load());
        later.bring_over_pictures();
        assert_eq!(later.saved.game_dir, "D:/GTA VI");
        assert_eq!(later.saved.favorites, ["owner/port"]);
        assert!(!crate::backgrounds::folder().join("night.jpg").exists());
        later.saved.brought_over = None;
        assert!(!later.tell_brought_over());
        assert!(fs::read(old.join("settings.json")).is_ok_and(|text| !text.is_empty()));
        assert!(pictures.join("night.jpg").is_file());
    }

    #[test]
    fn an_old_workspace_is_taken_in_without_building_again() {
        let Some(root) = own_process(
            "DVR_TEST_PREDECESSOR_WORKSPACE",
            "launcher::predecessors::tests::an_old_workspace_is_taken_in_without_building_again",
            "adopt",
        ) else {
            return;
        };
        set_install_dir(root.join("dvr").to_str().unwrap());
        let old = brand::local_base().join("VILauncher");
        let victory = crate::platform::exe_name("victory");
        let listed = |name: &str, repo: &str| Project {
            name: name.into(),
            repo: repo.into(),
            custom: false,
            ..test_project()
        };
        let (port, second, linked, gone) = (
            listed("Port", "owner/port"),
            listed("Second", "owner/second"),
            listed("Linked", "owner/linked"),
            listed("Gone", "owner/gone"),
        );
        let download = Project {
            name: "Download".into(),
            repo: "https://example.com/me/download".into(),
            download: Some("port.zip".into()),
            ..test_project()
        };
        let imported = Project {
            name: "Imported".into(),
            repo: "archive://00ff".into(),
            archive_exe: Some(PathBuf::from("app").join(&victory)),
            ..test_project()
        };
        let source = Project {
            name: "Source".into(),
            repo: "archive://11ee".into(),
            ..test_project()
        };
        for (folder, repo) in [
            ("owner_port", "https://github.com/owner/port"),
            ("owner_second", "https://github.com/owner/second"),
            ("owner_linked", "https://github.com/owner/linked"),
            ("owner_gone", "https://github.com/owner/gone"),
        ] {
            file(
                &old.join("repos").join(folder).join(".git").join("config"),
                format!("[remote \"origin\"]\n\turl = {repo}\n").as_bytes(),
            );
        }
        for folder in ["owner_port", "owner_linked", "owner_gone"] {
            file(
                &old.join("target").join(folder).join("built-from.txt"),
                b"c0ffee",
            );
            file(
                &old.join("target")
                    .join(folder)
                    .join("release")
                    .join(&victory),
                b"MZ old",
            );
        }
        let kept = old.join("target").join(slug(&download.repo));
        file(&kept.join("built-from.txt"), b"v1.0");
        file(&kept.join("archive-sha256.txt"), b"ab12");
        file(&kept.join("from-release/app/port.exe"), b"MZ download");
        file(
            &kept.join("mandyhub-rust.json"),
            br#"{"executable":"from-release/app/port.exe","victory":false}"#,
        );
        release::write(
            &kept,
            &release::Record {
                tag: "v1.0".into(),
                asset: "port.zip".into(),
                kind: release::Kind::Zip,
                source: None,
            },
        )
        .unwrap();
        let zip = slug(&imported.repo);
        file(
            &old.join("repos").join(&zip).join("app").join(&victory),
            b"MZ zip",
        );
        file(
            &old.join("target").join(&zip).join("built-from.txt"),
            b"zip",
        );
        file(
            &old.join("target").join(&zip).join("archive-sha256.txt"),
            b"cd34",
        );
        let unpacked = slug(&source.repo);
        file(
            &old.join("repos").join(&unpacked).join("Cargo.toml"),
            b"[workspace]",
        );
        file(
            &old.join("target").join(&unpacked).join("built-from.txt"),
            b"source",
        );
        file(
            &old.join("target")
                .join(&unpacked)
                .join("release")
                .join(&victory),
            b"MZ source",
        );
        put_save(&old.join("data").join("owner_port"));
        crate::platform::create_dir_link(
            &old.join("repos").join("owner_linked"),
            &repo_dir(&linked.repo),
        )
        .unwrap();

        let mut app = App::without_background(
            Ctx::new(|| {}),
            Saved {
                custom: vec![download.clone(), imported.clone(), source.clone()],
                kept: vec![gone.clone()],
                brought_over: Some(BroughtOver {
                    settings: true,
                    from: vec!["VILauncher".into()],
                    ..BroughtOver::default()
                }),
                ..Saved::default()
            },
        );
        let list = vec![port.clone(), second.clone(), linked.clone()];
        *app.projects.lock().unwrap() = Some(Ok(list.clone()));
        assert!(!app.sync_kept(&list));
        assert_eq!(app.saved.kept.len(), 1);
        let scan = crate::elsewhere::Scan {
            workspaces: predecessor_workspaces(&brand::local_base(), &brand::roaming_base()),
            ..crate::elsewhere::Scan::default()
        };
        assert_eq!(scan.workspaces, [("VILauncher".to_owned(), old.clone())]);
        assert!(app.adopt_elsewhere(&scan, Vec::new()));

        for (project, program) in [
            (&port, old.join("target/owner_port/release").join(&victory)),
            (
                &linked,
                old.join("target/owner_linked/release").join(&victory),
            ),
            (&gone, old.join("target/owner_gone/release").join(&victory)),
            (&download, kept.join("from-release/app/port.exe")),
            (
                &source,
                old.join("target")
                    .join(&unpacked)
                    .join("release")
                    .join(&victory),
            ),
        ] {
            assert!(project_installed(&project.repo), "{}", project.repo);
            assert_eq!(installed_exe(&project.repo), program);
            assert!(program.is_file());
        }
        assert!(app.installed_on_disk(&imported));
        assert_eq!(
            fs::read(imported.archive_program().unwrap()).unwrap(),
            b"MZ zip"
        );
        assert_eq!(
            fs::read_to_string(archive_hash_file(&imported.repo)).unwrap(),
            "cd34"
        );
        assert_eq!(
            fs::read_to_string(built_file(&port.repo)).unwrap(),
            "c0ffee"
        );
        assert_eq!(
            fs::read_to_string(built_file(&download.repo)).unwrap(),
            "v1.0"
        );
        assert_eq!(
            fs::read_to_string(archive_hash_file(&download.repo)).unwrap(),
            "ab12"
        );
        assert_eq!(
            release::read(&target_dir(&download.repo)).map(|r| r.kind),
            Some(release::Kind::Zip)
        );
        assert!(crate::platform::is_dir_link(&repo_dir(&port.repo)));
        assert!(crate::platform::is_dir_link(&repo_dir(&second.repo)));
        assert!(crate::platform::is_dir_link(&repo_dir(&source.repo)));
        assert!(!project_installed(&second.repo));
        assert!(!repo_dir(&download.repo).exists());
        assert_eq!(
            fs::read(old.join("target/owner_port/release").join(&victory)).unwrap(),
            b"MZ old"
        );
        let mut builds = app.saved.brought_over.clone().unwrap().builds;
        builds.sort();
        assert_eq!(
            builds,
            ["Download", "Gone", "Imported", "Linked", "Port", "Source"]
        );
        assert!(app
            .saved
            .found_elsewhere
            .iter()
            .all(|spot| spot.launcher == "VILauncher"));
        assert!(app.story_places("").contains(&(
            "Port · VILauncher".to_owned(),
            old.join("data").join("owner_port")
        )));
        assert!(!app.adopt_elsewhere(&scan, Vec::new()));

        assert!(app.tell_brought_over());
        let news = app.saved.brought_over.clone().unwrap();
        assert!(news.ready && news.saves == 1 && news.from == ["VILauncher"]);
        assert!(!app.tell_brought_over());
        assert!(app.sync_kept(&list));
        assert!(app.saved.kept.iter().any(|k| k.repo == gone.repo));

        app.keep_brought_build_out(&port.repo);
        let job = Arc::new(Mutex::new(Job::default()));
        uninstall(
            &job,
            &Ctx::new(|| {}),
            &port,
            &test_launch(std::env::temp_dir()),
        )
        .unwrap();
        assert!(!repo_dir(&port.repo).exists() && !project_installed(&port.repo));
        assert_eq!(
            fs::read(old.join("target/owner_port/release").join(&victory)).unwrap(),
            b"MZ old"
        );
        assert!(old.join("repos/owner_port/.git/config").is_file());
        app.installed_cache.lock().unwrap().clear();
        app.adopt_elsewhere(&scan, Vec::new());
        assert!(!repo_dir(&port.repo).exists() && !project_installed(&port.repo));

        for project in [&second, &linked, &gone, &imported, &source] {
            crate::platform::remove_dir_link(&repo_dir(&project.repo)).unwrap();
        }
        assert!(old.join("repos/owner_linked/.git/config").is_file());
        assert!(old
            .join("repos")
            .join(&zip)
            .join("app")
            .join(&victory)
            .is_file());
    }
}
