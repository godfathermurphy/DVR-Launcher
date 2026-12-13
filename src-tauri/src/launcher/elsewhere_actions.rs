use super::find_actions::Pick;
use super::*;
use crate::elsewhere::{self, KitFrom, Scan, Spot};

impl App {
    pub(crate) fn has_projects(&self) -> bool {
        matches!(&*self.projects.lock().unwrap(), Some(Ok(list)) if !list.is_empty())
    }

    pub(crate) fn adopt_elsewhere(
        &mut self,
        scan: &Scan,
        kits: Vec<(&'static str, String)>,
    ) -> bool {
        let projects = self.all_projects();
        if projects.is_empty() {
            return false;
        }
        let mut changed = false;
        let game_missing = self.saved.game_dir.trim().is_empty()
            || !elsewhere::game_dir_ok(Path::new(self.saved.game_dir.trim()));
        if game_missing {
            if let Some((_, dir)) = scan.game_dirs.first() {
                self.saved.game_dir = dir.display().to_string();
                self.files.clear();
                changed = true;
            }
        }
        for spot in &scan.spots {
            let Some(p) = projects
                .iter()
                .find(|p| project_key(&p.repo) == project_key(&spot.repo))
            else {
                continue;
            };
            let key = project_key(&p.repo);
            if self.saved.elsewhere_ignored.contains(&key) {
                continue;
            }
            if !self.installed_on_disk(p)
                && !repo_dir(&p.repo).exists()
                && !self.saved.found_programs.contains_key(&key)
            {
                self.saved.found_programs.insert(key, spot.program.clone());
                self.installed_cache.lock().unwrap().remove(&p.repo);
                changed = true;
            }
            changed |= self.remember_spot(Spot {
                repo: p.repo.clone(),
                ..spot.clone()
            });
        }
        changed |= self.adopt_loose(scan, &projects);
        for (name, workspace) in &scan.workspaces {
            let repos = workspace.join("repos");
            let Ok(found) = self.find_builds(&repos.display().to_string()) else {
                continue;
            };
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
                let ok = f.skip.is_some()
                    || adopted
                        .iter()
                        .any(|a| a.repo == f.repo && a.error.is_none());
                if !ok {
                    continue;
                }
                changed |= self.remember_spot(Spot {
                    launcher: name.clone(),
                    repo: f.repo.clone(),
                    label: f.name.clone(),
                    folder: f.folder.clone(),
                    program: f.program.clone().unwrap_or_default(),
                    version: None,
                    data: None,
                    cache: None,
                });
            }
        }
        for (id, from) in kits {
            self.saved.kits_elsewhere.retain(|k| k.id != id);
            self.saved.kits_elsewhere.push(KitFrom {
                id: id.to_owned(),
                from,
            });
            changed = true;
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
                Some((format!("{} · {}", s.label, s.launcher), found_data_dir(dir)))
            })
            .collect();
        for p in self.all_projects() {
            if project_key(&p.repo) == project_key(except) || !self.installed_on_disk(&p) {
                continue;
            }
            out.push((p.name.clone(), project_data(&p.repo)));
        }
        out
    }

    fn adopt_loose(&mut self, scan: &Scan, projects: &[Project]) -> bool {
        let list: Vec<crate::find_builds::Candidate> = projects
            .iter()
            .filter(|p| p.is_git() || p.local_exe.is_some())
            .map(|p| crate::find_builds::Candidate {
                repo: &p.repo,
                name: &p.name,
                mirror: p.listing.mirror.as_deref(),
            })
            .collect();
        let mut changed = false;
        for loose in &scan.loose {
            let Some(c) = elsewhere::identify(&loose.program, &list) else {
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
            let taken = self.saved.found_programs.contains_key(&key);
            if !taken && !self.installed_on_disk(p) && !repo_dir(&p.repo).exists() {
                self.saved
                    .found_programs
                    .insert(key.clone(), program.clone());
                self.installed_cache.lock().unwrap().remove(&p.repo);
                changed = true;
            }
            let version = note
                .as_deref()
                .and_then(elsewhere::version_of)
                .or_else(|| crate::found_update::version_of(&loose.program));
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
                data: loose.data.as_ref().map(|d| d.display().to_string()),
                cache: loose.cache.as_ref().map(|d| d.display().to_string()),
            });
        }
        changed
    }

    fn remember_spot(&mut self, spot: Spot) -> bool {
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
