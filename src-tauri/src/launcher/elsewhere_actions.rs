use super::*;
use crate::elsewhere::{self, Carry, GameOffer, Imported, KitFrom, Scan, Spot};

fn project_for<'a>(projects: &'a [Project], repo: &str) -> Option<&'a Project> {
    let key = project_key(repo);
    projects
        .iter()
        .find(|p| project_key(&p.repo) == key)
        .or_else(|| {
            let wanted = crate::find_builds::normalize_remote(repo)?;
            let same = |text: &str| {
                crate::find_builds::normalize_remote(text).as_deref() == Some(wanted.as_str())
            };
            projects
                .iter()
                .find(|p| same(&p.repo) || p.other_home().as_deref().is_some_and(same))
        })
}

fn same_dir(a: &str, b: &str) -> bool {
    let tidy = |s: &str| s.trim().trim_end_matches(['\\', '/']).to_lowercase();
    tidy(a) == tidy(b)
}

fn merge(into: &mut Carry, more: &Carry) {
    for name in &more.not_carried {
        into.leave(name);
    }
    for (name, value) in &more.switches {
        into.set(name, value);
    }
    for arg in &more.args {
        if !into.args.contains(arg) {
            into.args.push(arg.clone());
        }
    }
    if into.series_s.is_none() {
        into.series_s = more.series_s;
    }
    if into.frame_rate.is_none() {
        into.frame_rate = more.frame_rate;
    }
    for file in &more.from {
        if !into.from.contains(file) {
            into.from.push(file.clone());
        }
    }
}

fn run_and_title(args: &str) -> (Vec<String>, Vec<String>) {
    let mut words = split_args(args);
    match words.iter().position(|word| word == "--") {
        Some(at) => {
            let title = words.split_off(at + 1);
            words.pop();
            (words, title)
        }
        None => (words, Vec::new()),
    }
}

fn with_run_args(global: &str, added: &str) -> String {
    let (global_run, global_title) = run_and_title(global);
    let (added_run, added_title) = run_and_title(added);
    let shown = |word: &String| {
        if word.is_empty() || word.contains(char::is_whitespace) {
            format!("\"{word}\"")
        } else {
            word.clone()
        }
    };
    let mut out: Vec<String> = added_run.iter().chain(&global_run).map(shown).collect();
    if !global_title.is_empty() || !added_title.is_empty() {
        out.push("--".to_owned());
        out.extend(global_title.iter().chain(&added_title).map(shown));
    }
    out.join(" ")
}

const PACKAGE_FILES: &[&str] = &["options.ini", "user.env", "user.ps1", "bin/launch.ps1"];

impl App {
    pub(crate) fn has_projects(&self) -> bool {
        matches!(&*self.projects.lock().unwrap(), Some(Ok(list)) if !list.is_empty())
    }

    pub(crate) fn adopt_elsewhere(
        &mut self,
        scan: &Scan,
        kits: Vec<(&'static str, String)>,
    ) -> bool {
        let mut changed = self.adopt_language(scan);
        let projects = self.all_projects();
        if projects.is_empty() {
            return changed;
        }
        changed |= self.adopt_game_dir(scan);
        let mut carries: Vec<Carry> = Vec::new();
        for spot in &scan.spots {
            let Some(p) = project_for(&projects, &spot.repo) else {
                continue;
            };
            let key = project_key(&p.repo);
            if self.saved.elsewhere_ignored.contains(&key) {
                continue;
            }
            if !self.installed_on_disk(p)
                && !repo_dir(&p.repo).exists()
                && !self.has_found_program(&key)
            {
                self.saved.found_programs.insert(key, spot.program.clone());
                self.installed_cache.lock().unwrap().remove(&p.repo);
                changed = true;
            }
            carries.extend(self.package_carry(p, &spot.program, &spot.launcher));
            changed |= self.remember_spot(Spot {
                repo: p.repo.clone(),
                ..spot.clone()
            });
        }
        changed |= self.adopt_loose(scan, &projects, &mut carries);
        for (name, workspace) in &scan.workspaces {
            changed |= self.adopt_workspace(name, workspace, &projects);
        }
        for (id, from) in kits {
            self.saved.kits_elsewhere.retain(|k| k.id != id);
            self.saved.kits_elsewhere.push(KitFrom {
                id: id.to_owned(),
                from,
            });
            changed = true;
        }
        carries.extend(scan.carried.iter().cloned());
        changed |= self.import_launch_settings(&carries, &projects);
        changed
    }

    fn adopt_language(&mut self, scan: &Scan) -> bool {
        if !self.first_start || self.saved.language.is_some() {
            return false;
        }
        let Some(locale) = elsewhere::first_language(&scan.languages) else {
            return false;
        };
        self.saved.language = Some(locale.tag().to_owned());
        self.apply_language();
        true
    }

    fn adopt_game_dir(&mut self, scan: &Scan) -> bool {
        let current = PathBuf::from(self.saved.game_dir.trim());
        let missing = self.saved.game_dir.trim().is_empty() || !elsewhere::game_dir_ok(&current);
        let translated = scan
            .game_dirs
            .iter()
            .find(|(_, dir)| crate::arabic::game_translated(dir));
        if missing {
            let Some((_, dir)) = translated.or(scan.game_dirs.first()) else {
                return false;
            };
            self.saved.game_dir = dir.display().to_string();
            self.files.clear();
            self.game_offer = None;
            return true;
        }
        self.game_offer = None;
        if crate::arabic::game_translated(&current) {
            return false;
        }
        if let Some((launcher, dir)) = translated {
            let text = dir.display().to_string();
            let declined = self
                .saved
                .declined_games
                .iter()
                .any(|known| same_dir(known, &text));
            if !declined && !same_dir(&self.saved.game_dir, &text) {
                self.game_offer = Some(GameOffer {
                    dir: text,
                    launcher: launcher.clone(),
                });
            }
        }
        false
    }

    pub(crate) fn decline_found_game(&mut self, path: &str) {
        if !self
            .saved
            .declined_games
            .iter()
            .any(|known| same_dir(known, path))
        {
            self.saved.declined_games.push(path.trim().to_owned());
        }
        if self
            .game_offer
            .as_ref()
            .is_some_and(|offer| same_dir(&offer.dir, path))
        {
            self.game_offer = None;
        }
    }

    pub(crate) fn game_dir_chosen(&mut self, path: &str) {
        if self
            .game_offer
            .as_ref()
            .is_some_and(|offer| same_dir(&offer.dir, path))
        {
            self.game_offer = None;
        }
    }

    fn package_carry(&self, p: &Project, program: &str, launcher: &str) -> Option<Carry> {
        let key = project_key(&p.repo);
        if self.saved.found_programs.get(&key).map(String::as_str) != Some(program) {
            return None;
        }
        let exe = Path::new(program);
        let root = elsewhere::port_root(exe);
        if !PACKAGE_FILES.iter().any(|name| root.join(name).is_file()) {
            return None;
        }
        let profile = crate::launch_profile::for_program(exe)?;
        let carry = crate::larp_package::read(&root, profile, launcher, &p.repo);
        (!carry.is_empty()).then_some(carry)
    }

    fn import_launch_settings(&mut self, carries: &[Carry], projects: &[Project]) -> bool {
        let mut merged: Vec<(String, String, Carry)> = Vec::new();
        for carry in carries.iter().filter(|c| !c.is_empty()) {
            let Some(p) = project_for(projects, &carry.repo) else {
                continue;
            };
            let key = project_key(&p.repo);
            let done = self
                .saved
                .imported_from
                .iter()
                .any(|known| project_key(&known.repo) == key);
            if done || self.saved.elsewhere_ignored.contains(&key) {
                continue;
            }
            match merged.iter_mut().find(|(known, _, _)| *known == key) {
                Some((_, _, into)) => merge(into, carry),
                None => merged.push((key, p.repo.clone(), carry.clone())),
            }
        }
        let changed = !merged.is_empty();
        for (key, repo, carry) in merged {
            let global_env = self.saved.extra_env.trim().to_owned();
            let global_args = self.saved.launch_args.trim().to_owned();
            let defaults = self.saved.default_graphics();
            let console_chosen = self.saved.console_chosen;
            let launch = self.saved.project_launch.entry(key).or_default();
            let mut record = Imported {
                repo,
                launcher: carry.launcher.clone(),
                from: carry
                    .from
                    .iter()
                    .map(|file| file.display().to_string())
                    .collect(),
                ..Imported::default()
            };
            if launch.switches.is_none() {
                if !carry.switches.is_empty() {
                    let lines: Vec<String> = carry
                        .switches
                        .iter()
                        .map(|(name, value)| format!("{name}={value}"))
                        .collect();
                    let text = std::iter::once(global_env)
                        .filter(|global| !global.is_empty())
                        .chain(lines.iter().cloned())
                        .collect::<Vec<_>>()
                        .join("\n");
                    launch.switches = Some(text);
                    record.switches = lines;
                }
                record.not_carried = carry.not_carried.clone();
            }
            if launch.args.is_none() && !carry.args.is_empty() {
                let added = carry.args.join(" ");
                launch.args = Some(with_run_args(&global_args, &added));
                record.args = Some(added);
            }
            let console = carry.series_s.filter(|_| !console_chosen);
            if launch.graphics.is_none() && (console.is_some() || carry.frame_rate.is_some()) {
                let mut graphics = defaults;
                if let Some(series_s) = console {
                    graphics.series_s = series_s;
                    record.console =
                        Some(if series_s { "series-s" } else { "series-x" }.to_owned());
                }
                if let Some(fps) = carry.frame_rate {
                    graphics.runtime.frame_rate = Some(fps);
                    record.frame_rate = Some(fps);
                }
                launch.graphics = Some(graphics);
            }
            self.saved.imported_from.push(record);
        }
        changed
    }

    pub(crate) fn story_places(&self, except: &str) -> Vec<(String, PathBuf)> {
        let mut out: Vec<(String, PathBuf)> = self
            .saved
            .found_elsewhere
            .iter()
            .filter_map(|s| {
                let dir = Path::new(&s.program).parent()?;
                let own = s
                    .data
                    .as_deref()
                    .map(PathBuf::from)
                    .filter(|data| data.is_dir());
                Some((
                    format!("{} · {}", s.label, s.launcher),
                    own.unwrap_or_else(|| found_data_dir(dir)),
                ))
            })
            .collect();
        let projects = self.all_projects();
        for p in &projects {
            if project_key(&p.repo) == project_key(except) || !self.installed_on_disk(p) {
                continue;
            }
            out.push((p.name.clone(), project_data(&p.repo)));
        }
        out.extend(super::predecessors::old_story_places(&projects));
        out
    }

    fn adopt_loose(&mut self, scan: &Scan, projects: &[Project], carries: &mut Vec<Carry>) -> bool {
        let list: Vec<crate::find_builds::Candidate> = projects
            .iter()
            .filter(|p| p.is_git() || p.local_exe.is_some())
            .map(|p| crate::find_builds::Candidate {
                repo: &p.repo,
                name: &p.name,
                mirror: p.listing.mirror.as_deref(),
            })
            .collect();
        let before = self.saved.found_elsewhere.len();
        self.saved
            .found_elsewhere
            .retain(|s| !crate::elsewhere_profiles::dvrs_own(Path::new(&s.folder)));
        let mut changed = before != self.saved.found_elsewhere.len();
        for loose in &scan.loose {
            if crate::elsewhere_profiles::dvrs_own(&loose.program) {
                continue;
            }
            let Some(c) = loose.identify(&list) else {
                continue;
            };
            let Some(p) = projects.iter().find(|p| p.repo == c.repo) else {
                continue;
            };
            let key = project_key(&p.repo);
            if self.saved.elsewhere_ignored.contains(&key) {
                continue;
            }
            let root = elsewhere::port_root(&loose.program);
            let note = elsewhere::build_note(&root);
            let program = loose.program.display().to_string();
            let taken = self.has_found_program(&key);
            if !taken && !self.installed_on_disk(p) && !repo_dir(&p.repo).exists() {
                self.saved
                    .found_programs
                    .insert(key.clone(), program.clone());
                self.installed_cache.lock().unwrap().remove(&p.repo);
                changed = true;
            }
            carries.extend(self.package_carry(p, &program, &loose.launcher));
            let version = note
                .as_deref()
                .and_then(elsewhere::version_of)
                .or_else(|| crate::found_update::version_of(&loose.program));
            let shown = |path: &Option<PathBuf>| {
                path.as_ref()
                    .filter(|p| elsewhere::on_this_pc(p))
                    .map(|p| p.display().to_string())
            };
            changed |= self.remember_spot(Spot {
                launcher: loose.launcher.clone(),
                repo: p.repo.clone(),
                label: note.unwrap_or_else(|| {
                    root.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| p.name.clone())
                }),
                folder: root.display().to_string(),
                program,
                version,
                data: shown(&loose.data),
                cache: shown(&loose.cache),
                bindings: shown(&loose.bindings),
                controls: shown(&loose.controls),
                mods: shown(&loose.mods),
            });
        }
        changed
    }

    pub(super) fn remember_spot(&mut self, spot: Spot) -> bool {
        match self
            .saved
            .found_elsewhere
            .iter_mut()
            .find(|s| s.folder == spot.folder)
        {
            Some(known) if *known == spot => false,
            Some(known) => {
                *known = spot;
                true
            }
            None => {
                self.saved.found_elsewhere.push(spot);
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notify::Ctx;

    const LAUNCH_PS1: &str = "$bin = $PSScriptRoot\n$here = Split-Path -Parent $bin\nGet-ChildItem env:LARP_* | ForEach-Object { Remove-Item \"env:$($_.Name)\" }\n$env:LARP_CACHE_DIR = Join-Path $here 'cache'\n$env:LARP_DATA_DIR = Join-Path $here 'data'\n$env:LARP_FRAME_RATE = $opt['frame_rate']\n$env:LARP_DS_TRIGGERS = '1'\n$env:LARP_PROMPTS = 'auto'\n$env:LARP_TRAINER = '1'\n";

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-adopt-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn file(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn app_with(repos: &[&str], saved: Saved) -> App {
        let app = App::without_background(Ctx::new(|| {}), saved);
        *app.projects.lock().unwrap() =
            Some(Ok(repos.iter().map(|repo| listed_project(repo)).collect()));
        app
    }

    #[test]
    fn an_adopted_larpcity_folder_keeps_its_launch_settings_once() {
        let root = temp("larpcity");
        let larp = root.join("CNF-Larp-Community");
        let exe = larp.join("bin").join("larp.exe");
        file(&exe, "MZ");
        file(&larp.join("bin").join("launch.ps1"), LAUNCH_PS1);
        file(
            &larp.join("options.ini"),
            "; read at each launch\nframe_rate = 40\nstream_budget = 2600\n",
        );
        let controls = larp.join("controls.ini");
        file(&controls, "profile = classic\njump = B\n");
        let repo = "dvr-test-adopt/larp-package";
        let scan = Scan {
            spots: vec![Spot {
                launcher: elsewhere::AMERICAS.to_owned(),
                repo: repo.to_owned(),
                label: "LarpCity v1.3.0".to_owned(),
                folder: larp.display().to_string(),
                program: exe.display().to_string(),
                version: Some("v1.3.0".to_owned()),
                controls: Some(controls.display().to_string()),
                ..Spot::default()
            }],
            carried: vec![Carry {
                launcher: elsewhere::AMERICAS.to_owned(),
                repo: repo.to_owned(),
                from: vec![root.join("config.json")],
                switches: vec![("LARP_HDR".to_owned(), "1".to_owned())],
                series_s: Some(false),
                ..Carry::default()
            }],
            ..Scan::default()
        };
        let mut app = app_with(
            &[repo],
            Saved {
                extra_env: "LARP_LOG=info".into(),
                ..Saved::default()
            },
        );
        assert!(app.adopt_elsewhere(&scan, Vec::new()));
        let key = project_key(repo);
        assert_eq!(
            app.saved.found_programs.get(&key),
            Some(&exe.display().to_string())
        );
        let launch = &app.saved.project_launch[&key];
        assert_eq!(
            launch.switches.as_deref(),
            Some("LARP_LOG=info\nLARP_TRAINER=1\nLARP_HDR=1")
        );
        assert_eq!(launch.args.as_deref(), Some("--stream-budget 2600"));
        let graphics = launch.graphics.unwrap();
        assert!(!graphics.series_s);
        assert_eq!(graphics.runtime.frame_rate, Some(40));
        assert_eq!(app.saved.graphics_for(repo).runtime.frame_rate, Some(40));
        let record = &app.saved.imported_from[0];
        assert_eq!(record.repo, repo);
        assert_eq!(record.console.as_deref(), Some("series-x"));
        assert_eq!(record.frame_rate, Some(40));
        assert_eq!(record.switches, ["LARP_TRAINER=1", "LARP_HDR=1"]);
        let keys = app.found_keys_of(repo, Some(&exe));
        assert_eq!(keys.controls.as_deref(), Some(controls.as_path()));
        let (args, switches) = app.saved.launch_overrides(repo);
        assert_eq!(args, ["--stream-budget", "2600"]);
        assert!(switches.contains("LARP_TRAINER=1"));
        app.saved.project_launch.remove(&key);
        app.adopt_elsewhere(&scan, Vec::new());
        assert!(
            !app.saved.project_launch.contains_key(&key)
                || app.saved.project_launch[&key].switches.is_none(),
            "the import runs once"
        );
        assert_eq!(app.saved.imported_from.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_players_own_switches_and_console_choice_are_never_replaced() {
        let root = temp("own");
        let larp = root.join("Larp");
        let exe = larp.join("bin").join("larp.exe");
        file(&exe, "MZ");
        file(&larp.join("bin").join("launch.ps1"), LAUNCH_PS1);
        let repo = "dvr-test-adopt/larp-own";
        let scan = Scan {
            spots: vec![Spot {
                repo: repo.to_owned(),
                folder: larp.display().to_string(),
                program: exe.display().to_string(),
                ..Spot::default()
            }],
            carried: vec![Carry {
                repo: repo.to_owned(),
                series_s: Some(false),
                ..Carry::default()
            }],
            ..Scan::default()
        };
        let mut saved = Saved {
            console_chosen: true,
            ..Saved::default()
        };
        saved.project_launch.insert(
            project_key(repo),
            ProjectLaunch {
                switches: Some("LARP_TRAINER=0".into()),
                ..ProjectLaunch::default()
            },
        );
        let mut app = app_with(&[repo], saved);
        app.adopt_elsewhere(&scan, Vec::new());
        let launch = &app.saved.project_launch[&project_key(repo)];
        assert_eq!(launch.switches.as_deref(), Some("LARP_TRAINER=0"));
        assert!(launch.graphics.is_none());
        assert!(app.saved.imported_from[0].switches.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn imported_run_arguments_stay_before_the_title_arguments() {
        assert_eq!(
            with_run_args("", "--stream-budget 2600"),
            "--stream-budget 2600"
        );
        assert_eq!(
            with_run_args("-- -windowed", "--stream-budget 2600"),
            "--stream-budget 2600 -- -windowed"
        );
        assert_eq!(
            with_run_args(
                "--fast \"-- \" -- -windowed",
                "--stream-budget 2600 -- -skipToIIS"
            ),
            "--stream-budget 2600 --fast \"-- \" -- -windowed -skipToIIS"
        );
        assert_eq!(
            with_run_args("--log \"C:\\My Logs\"", "-- -skipToIIS"),
            "--log \"C:\\My Logs\" -- -skipToIIS"
        );
        let words = split_args(&with_run_args("-- -windowed", "--stream-budget 2600"));
        let at = words.iter().position(|w| w == "--").unwrap();
        assert_eq!(words[..at], ["--stream-budget", "2600"]);
    }

    #[test]
    fn a_frame_rate_from_another_launcher_becomes_the_ports_own_setting() {
        let repo = "dvr-test-adopt/larp-rate";
        let carry = Carry {
            launcher: elsewhere::AMERICAS.to_owned(),
            repo: repo.to_owned(),
            frame_rate: Some(30),
            not_carried: vec!["LARP_MFG_UNLOCKER".to_owned()],
            args: vec!["--stream-budget 2400".to_owned()],
            ..Carry::default()
        };
        let scan = Scan {
            carried: vec![carry],
            ..Scan::default()
        };
        let mut app = app_with(
            &[repo],
            Saved {
                console_chosen: true,
                launch_args: "-- -windowed".into(),
                ..Saved::default()
            },
        );
        assert!(app.adopt_elsewhere(&scan, Vec::new()));
        let key = project_key(repo);
        let launch = &app.saved.project_launch[&key];
        assert!(launch.switches.is_none());
        let graphics = launch.graphics.unwrap();
        assert_eq!(graphics.runtime.frame_rate, Some(30));
        assert_eq!(graphics.series_s, app.saved.default_graphics().series_s);
        assert_eq!(
            launch.args.as_deref(),
            Some("--stream-budget 2400 -- -windowed")
        );
        let record = &app.saved.imported_from[0];
        assert_eq!(record.frame_rate, Some(30));
        assert!(record.console.is_none());
        assert_eq!(record.not_carried, ["LARP_MFG_UNLOCKER"]);
        let (args, switches) = app.saved.launch_overrides(repo);
        assert_eq!(args, ["--stream-budget", "2400", "--", "-windowed"]);
        assert!(!switches.contains("LARP_FRAME_RATE"));
        let mut own = app_with(&[repo], Saved::default());
        own.saved.project_launch.insert(
            key.clone(),
            ProjectLaunch {
                graphics: Some(own.saved.default_graphics()),
                switches: Some("LARP_TRAINER=0".into()),
                ..ProjectLaunch::default()
            },
        );
        own.adopt_elsewhere(&scan, Vec::new());
        let launch = &own.saved.project_launch[&key];
        assert_eq!(launch.graphics.unwrap().runtime.frame_rate, None);
        let record = &own.saved.imported_from[0];
        assert!(record.frame_rate.is_none() && record.not_carried.is_empty());
    }

    #[test]
    fn a_translated_game_folder_is_preferred_and_offered_but_never_taken_silently() {
        let root = temp("arabic");
        let plain = root.join("GTA6");
        let translated = root.join("GTA6 Arabic");
        for dir in [&plain, &translated] {
            file(&dir.join(crate::launcher::EXE_NAME), "MZ");
        }
        file(
            &translated.join(crate::arabic::BACKUP).join("state.json"),
            "{\"installed\":true}",
        );
        let scan = Scan {
            game_dirs: vec![(elsewhere::AMERICAS.to_owned(), translated.clone())],
            ..Scan::default()
        };
        let mut app = app_with(
            &["dvr-test-adopt/any"],
            Saved {
                game_dir: plain.display().to_string(),
                ..Saved::default()
            },
        );
        app.adopt_elsewhere(&scan, Vec::new());
        assert_eq!(app.saved.game_dir, plain.display().to_string());
        let offer = app.game_offer.clone().unwrap();
        assert_eq!(offer.dir, translated.display().to_string());
        assert_eq!(offer.launcher, elsewhere::AMERICAS);
        app.decline_found_game(&offer.dir);
        assert!(app.game_offer.is_none());
        app.adopt_elsewhere(&scan, Vec::new());
        assert!(
            app.game_offer.is_none(),
            "a declined folder is not asked again"
        );
        let mut fresh = app_with(&["dvr-test-adopt/any"], Saved::default());
        let both = Scan {
            game_dirs: vec![
                ("A".to_owned(), plain.clone()),
                ("B".to_owned(), translated.clone()),
            ],
            ..Scan::default()
        };
        fresh.adopt_elsewhere(&both, Vec::new());
        assert_eq!(fresh.saved.game_dir, translated.display().to_string());
        assert!(fresh.game_offer.is_none());
        let mut chosen = app_with(
            &["dvr-test-adopt/any"],
            Saved {
                game_dir: plain.display().to_string(),
                ..Saved::default()
            },
        );
        chosen.adopt_elsewhere(&scan, Vec::new());
        assert!(chosen.game_offer.is_some());
        chosen.game_dir_chosen(&translated.display().to_string());
        assert!(chosen.game_offer.is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_found_program_that_is_gone_leaves_the_port_ready_to_install() {
        let root = temp("gone");
        let repo = "dvr-test-adopt/vodka-gone";
        let key = project_key(repo);
        let old = root.join("VODKA").join("vodka.exe");
        file(&old, "MZ");
        let scan = |exe: &Path| Scan {
            loose: vec![elsewhere::Loose {
                launcher: "VODKA".to_owned(),
                program: exe.to_path_buf(),
                repo: Some(repo.to_owned()),
                ..elsewhere::Loose::default()
            }],
            ..Scan::default()
        };
        let mut app = app_with(&[repo], Saved::default());
        app.adopt_elsewhere(&scan(&old), Vec::new());
        let shown = |app: &App| {
            app.installed_cache.lock().unwrap().clear();
            let p = app.project(repo).unwrap();
            (p.is_git(), app.installed_on_disk(&p))
        };
        assert_eq!(shown(&app), (false, true));

        std::fs::remove_file(&old).unwrap();
        assert_eq!(shown(&app), (true, false));
        let view = serde_json::to_value(app.project_view(&app.project(repo).unwrap())).unwrap();
        assert_eq!(view["kind"], "git");
        assert_eq!(view["installed"], false);

        let moved = root.join("VODKA 2").join("vodka.exe");
        file(&moved, "MZ");
        assert!(app.adopt_elsewhere(&scan(&moved), Vec::new()));
        assert_eq!(
            app.saved.found_programs.get(&key),
            Some(&moved.display().to_string())
        );
        assert_eq!(shown(&app), (false, true));

        app.drop_missing_program(repo);
        assert!(app.has_found_program(&key));
        std::fs::remove_file(&moved).unwrap();
        assert!(!app.forget_found_program(repo));
        assert!(!app.saved.found_programs.contains_key(&key));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_found_programs_mods_folder_is_where_its_mods_go() {
        let root = temp("mods");
        let exe = root.join("Vodka").join("vodka.exe");
        file(&exe, "MZ");
        let mods = root.join("larp").join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let repo = "dvr-test-adopt/vodka-mods";
        let scan = Scan {
            loose: vec![elsewhere::Loose {
                launcher: elsewhere::AMERICAS.to_owned(),
                program: exe.clone(),
                mods: Some(mods.clone()),
                repo: Some(repo.to_owned()),
                ..elsewhere::Loose::default()
            }],
            ..Scan::default()
        };
        let mut app = app_with(&[repo], Saved::default());
        app.adopt_elsewhere(&scan, Vec::new());
        let spot = &app.saved.found_elsewhere[0];
        assert_eq!(
            spot.mods.as_deref(),
            Some(mods.display().to_string().as_str())
        );
        let port = app.dvr_port(repo).unwrap().unwrap();
        assert_eq!(port.mods.as_deref(), Some(mods.as_path()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
