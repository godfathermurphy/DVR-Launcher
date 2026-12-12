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
