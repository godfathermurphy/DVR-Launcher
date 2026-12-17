use super::*;
use crate::reshade::{self, Package};

impl App {
    fn reshade_ready(&self, repo: &str) -> Result<(Project, PathBuf), String> {
        let p = self.project(repo)?;
        let dir = reshade_dir(&p).ok_or_else(|| {
            msg_str!("ReShade is offered for installed builds started through larp, on Windows.")
                .to_owned()
        })?;
        if self
            .project_job_state(repo)
            .is_some_and(|(running, _, _)| running)
        {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        if crate::platform::programs_running_under(&dir) {
            return Err(msg_str!(
                "Close the game first: ReShade reads its files when the game starts."
            )
            .into());
        }
        if reshade::lock(&self.reshade).busy.is_some() {
            return Err(msg_str!("Wait for the ReShade download to finish.").into());
        }
        reshade::lock(&self.reshade).said = None;
        Ok((p, dir))
    }

    pub(super) fn reshade_check(&mut self, again: bool) {
        let cache = workspace().join("reshade").join("EffectPackages.ini");
        {
            let mut work = reshade::lock(&self.reshade);
            if work.checking || (work.checked && !again) {
                return;
            }
            work.checking = true;
            if work.packages.is_empty() {
                work.packages = reshade::cached_packages(&cache);
            }
        }
        let (work, ctx) = (self.reshade.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            let latest = reshade::latest();
            let packages = reshade::packages(&cache);
            {
                let mut work = reshade::lock(&work);
                if let Ok(latest) = latest {
                    work.latest = Some(latest);
                }
                if let Ok(packages) = packages {
                    work.packages = packages;
                }
                work.checking = false;
                work.checked = true;
            }
            ctx.request_repaint();
        });
    }

    fn reshade_background(
        &self,
        repo: &str,
        start: String,
        task: impl FnOnce(&dyn Fn(String)) -> Result<(), String> + Send + 'static,
    ) {
        reshade::lock(&self.reshade).busy = Some((repo.to_owned(), start));
        let (work, ctx, repo) = (self.reshade.clone(), self.ctx.clone(), repo.to_owned());
        std::thread::spawn(move || {
            let say = |text: String| {
                if let Some(busy) = reshade::lock(&work).busy.as_mut() {
                    busy.1 = text;
                }
                ctx.request_repaint();
            };
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| task(&say)))
                .unwrap_or_else(|_| {
                    Err(
                        msg_str!("The ReShade download stopped unexpectedly: nothing was kept.")
                            .into(),
                    )
                });
            {
                let mut work = reshade::lock(&work);
                work.busy = None;
                work.said = outcome.err().map(|error| (repo.clone(), error));
            }
            ctx.request_repaint();
        });
    }

    pub(super) fn reshade_install(&mut self, repo: &str) -> Result<(), String> {
        let (p, dir) = self.reshade_ready(repo)?;
        let store = reshade_store(&p.repo);
        let latest = reshade::lock(&self.reshade).latest.clone();
        let required: Vec<Package> = reshade::lock(&self.reshade)
            .packages
            .iter()
            .filter(|package| package.required)
            .cloned()
            .collect();
        let work = self.reshade.clone();
        self.reshade_background(
            repo,
            msg_str!("Asking reshade.me for the newest ReShade…").to_owned(),
            move |say| {
                let latest = match latest {
                    Some(latest) => latest,
                    None => {
                        let found = reshade::latest()?;
                        reshade::lock(&work).latest = Some(found.clone());
                        found
                    }
                };
                let progress = |bytes: u64| say(downloading("ReShade", bytes));
                reshade::download_and_install(&dir, &store, &latest, &progress)?;
                if reshade::has_standard(&dir) {
                    return Ok(());
                }
                for package in &required {
                    let progress = |bytes: u64| say(downloading(&package.name, bytes));
                    reshade::download_package(&dir, &store, package, &progress)?;
                }
                Ok(())
            },
        );
        Ok(())
    }

    pub(super) fn reshade_set_on(&mut self, repo: &str, on: bool) -> Result<(), String> {
        let (p, dir) = self.reshade_ready(repo)?;
        reshade::set_on(&dir, &reshade_store(&p.repo), on)
    }

    pub(super) fn reshade_remove(&mut self, repo: &str) -> Result<(), String> {
        let (p, dir) = self.reshade_ready(repo)?;
        reshade::remove(&dir, &reshade_store(&p.repo))
    }

    pub(super) fn reshade_adopt(&mut self, repo: &str) -> Result<(), String> {
        let (p, dir) = self.reshade_ready(repo)?;
        reshade::adopt(&dir, &reshade_store(&p.repo))
    }

    fn reshade_required(&self, dir: &std::path::Path, store: &std::path::Path) -> Vec<Package> {
        let have = reshade::state(dir, store);
        let standard = reshade::has_standard(dir);
        reshade::lock(&self.reshade)
            .packages
            .iter()
            .filter(|package| {
                package.required && (!standard || !have.packages.contains(&package.name))
            })
            .cloned()
            .collect()
    }

    fn reshade_with_required(
        &self,
        repo: &str,
        dir: PathBuf,
        store: PathBuf,
        wanted: Vec<Package>,
        then: impl FnOnce(&std::path::Path, &std::path::Path) -> Result<(), String> + Send + 'static,
    ) -> Result<(), String> {
        let mut all = self.reshade_required(&dir, &store);
        if all.is_empty() && !reshade::has_standard(&dir) && !wanted.is_empty() {
            return Err(msg_str!(
                "ReShade's list of effect packages is not loaded yet. Check your connection and try again."
            )
            .to_owned());
        }
        for package in wanted {
            if !all.iter().any(|a| a.name == package.name) {
                all.push(package);
            }
        }
        let first = all.first().map_or_else(String::new, |p| p.name.clone());
        self.reshade_background(repo, downloading(&first, 0), move |say| {
            for package in &all {
                let progress = |bytes: u64| say(downloading(&package.name, bytes));
                reshade::download_package(&dir, &store, package, &progress)?;
            }
            then(&dir, &store)
        });
        Ok(())
    }

    pub(super) fn reshade_tune(&mut self, repo: &str, id: &str, value: f64) -> Result<(), String> {
        let (p, dir) = self.reshade_ready(repo)?;
        let store = reshade_store(&p.repo);
        if reshade::has_standard(&dir)
            && reshade::state(&dir, &store)
                .packages
                .iter()
                .any(|n| n == reshade::SWEETFX)
        {
            return reshade::set_tune(&dir, &store, id, value);
        }
        let sweetfx = self.reshade_package(reshade::SWEETFX)?;
        let id = id.to_owned();
        self.reshade_with_required(repo, dir, store, vec![sweetfx], move |dir, store| {
            reshade::set_tune(dir, store, &id, value)
        })
    }

    pub(super) fn reshade_share(
        &mut self,
        repo: &str,
        look: &str,
        tune: Option<Vec<(&'static str, f64)>>,
    ) -> Result<(), String> {
        let (p, dir) = self.reshade_ready(repo)?;
        let store = reshade_store(&p.repo);
        let have = reshade::state(&dir, &store);
        let sweetfx = have.packages.iter().any(|n| n == reshade::SWEETFX);
        let needs = reshade::look_needs_sweetfx(if tune.is_some() { "custom" } else { look });
        let look = look.to_owned();
        let apply = move |dir: &std::path::Path, store: &std::path::Path| match &tune {
            Some(values) => reshade::set_custom(dir, store, values),
            None => reshade::set_look(dir, store, &look),
        };
        if !needs || (sweetfx && reshade::has_standard(&dir)) {
            return apply(&dir, &store);
        }
        let wanted = if sweetfx {
            Vec::new()
        } else {
            vec![self.reshade_package(reshade::SWEETFX)?]
        };
        self.reshade_with_required(repo, dir, store, wanted, apply)
    }

    pub(super) fn reshade_performance(&mut self, repo: &str, on: bool) -> Result<(), String> {
        let (p, dir) = self.reshade_ready(repo)?;
        reshade::set_performance(&dir, &reshade_store(&p.repo), on)
    }

    pub(super) fn reshade_repair(&mut self, repo: &str) -> Result<(), String> {
        let (p, dir) = self.reshade_ready(repo)?;
        let store = reshade_store(&p.repo);
        self.reshade_with_required(repo, dir, store, Vec::new(), |_, _| Ok(()))
    }

    fn reshade_package(&self, name: &str) -> Result<Package, String> {
        reshade::lock(&self.reshade)
            .packages
            .iter()
            .find(|package| package.name == name)
            .cloned()
            .ok_or_else(|| msg_str!("That effect package is not on ReShade's list.").to_owned())
    }

    pub(super) fn reshade_set_package(
        &mut self,
        repo: &str,
        name: &str,
        on: bool,
    ) -> Result<(), String> {
        let (p, dir) = self.reshade_ready(repo)?;
        let store = reshade_store(&p.repo);
        if !on {
            return reshade::remove_package(&dir, &store, name);
        }
        let package = self.reshade_package(name)?;
        self.reshade_with_required(repo, dir, store, vec![package], |_, _| Ok(()))
    }

    pub(super) fn reshade_set_look(&mut self, repo: &str, look: &str) -> Result<(), String> {
        let (p, dir) = self.reshade_ready(repo)?;
        let store = reshade_store(&p.repo);
        let have = reshade::state(&dir, &store);
        let sweetfx = have.packages.iter().any(|n| n == reshade::SWEETFX);
        if !reshade::look_needs_sweetfx(look) || (sweetfx && reshade::has_standard(&dir)) {
            return reshade::set_look(&dir, &store, look);
        }
        let wanted = if sweetfx {
            Vec::new()
        } else {
            vec![self.reshade_package(reshade::SWEETFX)?]
        };
        let look = look.to_owned();
        self.reshade_with_required(repo, dir, store, wanted, move |dir, store| {
            reshade::set_look(dir, store, &look)
        })
    }
}

fn downloading(name: &str, bytes: u64) -> String {
    let megabytes = format!("{:.1}", bytes as f64 / 1_048_576.0);
    msg!("Downloading {name}: {megabytes} MB")
}
