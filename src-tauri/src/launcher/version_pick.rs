use super::*;
use crate::versions;

impl App {
    pub(crate) fn versions_source(&self, repo: &str) -> Option<versions::Source> {
        let p = self.all_projects().into_iter().find(|p| p.repo == repo)?;
        let found = self.found_program_of(&p).is_some();
        if (!p.is_git() && !found)
            || p.is_source_archive()
            || is_download(&p)
            || p.listing.nuked.is_some()
        {
            return None;
        }
        let from_release = found
            || release::read(&target_dir(repo))
                .is_some_and(|r| r.kind != release::Kind::Repo && r.kind != release::Kind::Source);
        Some(versions::Source {
            github: (!p.off_github())
                .then(|| release::published_at(&p.repo))
                .flatten(),
            branch: p.branch.clone(),
            clone_url: p.clone_url(),
            releases: from_release.then(|| release::Pc::this(self.hardware().os_build)),
        })
    }

    pub(crate) fn kept_versions(&self, repo: &str) -> Vec<crate::kept_versions::Kept> {
        crate::kept_versions::list(&kept_dir(repo))
    }

    pub(super) fn version_is_here(&self, repo: &str, id: &str) -> bool {
        id.strip_prefix("release:")
            .is_some_and(|tag| self.kept_versions(repo).iter().any(|kept| kept.tag == tag))
    }

    pub(super) fn install_version(&mut self, repo: &str, id: &str) -> Result<(), String> {
        let p = self.project(repo)?;
        let source = self
            .versions_source(repo)
            .ok_or(msg_str!("This project has no versions to choose from."))?;
        let wanted = versions::Wanted::parse(id)
            .filter(|_| versions::listed(&source, id) || self.version_is_here(repo, id))
            .ok_or(msg_str!(
                "That version is not in this project's list. Open the list again and pick it there."
            ))?;
        if !project_installed(repo) && self.found_program_of(&p).is_none() {
            return Err(msg_str!("Install the project first.").into());
        }
        let running = |app: &App| {
            app.builds
                .get(repo)
                .is_some_and(|job| job.lock().unwrap().running)
        };
        if running(self)
            || self.job.lock().unwrap().running
            || self.should_queue(&p)
            || self.bulk.as_ref().is_some_and(|bulk| bulk.holds(repo))
        {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        versions::pin(repo, wanted);
        let started = self.start_install(p);
        let running = running(self);
        if started.is_err() || !running {
            versions::unpin(repo);
        }
        started
    }
}
