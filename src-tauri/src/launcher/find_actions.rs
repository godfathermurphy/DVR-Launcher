use super::*;
use crate::find_builds::{self, Candidate, Found};

#[derive(Debug, Deserialize)]
pub(crate) struct Pick {
    pub folder: String,
    pub repo: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct Adopted {
    pub repo: String,
    pub error: Option<String>,
}

impl App {
    pub(super) fn find_builds(&self, folder: &str) -> Result<Vec<Found>, String> {
        let root = PathBuf::from(folder);
        if !root.is_dir() {
            return Err(msg_str!("That folder isn't there.").into());
        }
        let projects = self.all_projects();
        let list = candidates(&projects);
        Ok(find_builds::scan(&root, &list, &|repo| {
            projects
                .iter()
                .find(|p| p.repo == repo)
                .is_some_and(|p| self.installed_on_disk(p) || repo_dir(&p.repo).exists())
        }))
    }

    pub(super) fn adopt_builds(&mut self, picks: Vec<Pick>) -> Vec<Adopted> {
        let projects = self.all_projects();
        let list = candidates(&projects);
        let mut out = Vec::new();
        for pick in picks {
            let result = (|| -> Result<(), String> {
                let folder = PathBuf::from(&pick.folder);
                let found = folder
                    .is_dir()
                    .then(|| find_builds::identify(&folder, &list))
                    .flatten()
                    .filter(|f| f.repo == pick.repo)
                    .ok_or(msg_str!(
                        "That folder is no longer a build of this project."
                    ))?;
                let p = projects
                    .iter()
                    .find(|p| p.repo == found.repo)
                    .ok_or(msg_str!("That project is no longer in the list."))?;
                if self.installed_on_disk(p) || repo_dir(&p.repo).exists() {
                    return Err(msg_str!("This project is installed already.").into());
                }
                if found.checkout {
                    adopt_checkout(p, &folder, found.program.as_deref().map(Path::new))
                } else {
                    let program = found
                        .program
                        .ok_or(msg_str!("There is no program in that folder."))?;
                    self.saved
                        .found_programs
                        .insert(project_key(&p.repo), program);
                    Ok(())
                }
            })();
            self.installed_cache.lock().unwrap().remove(&pick.repo);
            out.push(Adopted {
                repo: pick.repo,
                error: result.err(),
            });
        }
        out
    }

    pub(super) fn forget_found_program(&mut self, repo: &str) -> bool {
        let key = project_key(repo);
        self.drop_missing_program(repo);
        let forgotten = self.saved.found_programs.remove(&key).is_some();
        if forgotten
            && self
                .saved
                .found_elsewhere
                .iter()
                .any(|s| project_key(&s.repo) == key)
            && !self.saved.elsewhere_ignored.contains(&key)
        {
            self.saved.elsewhere_ignored.push(key);
        }
        self.installed_cache.lock().unwrap().remove(repo);
        forgotten && !repo_dir(repo).exists()
    }
}

fn candidates(projects: &[Project]) -> Vec<Candidate<'_>> {
    projects
        .iter()
        .filter(|p| p.is_git() && !p.custom)
        .map(|p| Candidate {
            repo: &p.repo,
            name: &p.name,
            mirror: p.listing.mirror.as_deref(),
        })
        .collect()
}

pub(super) fn head_commit(folder: &Path) -> Option<String> {
    let mut c = tools::git();
    c.args(["rev-parse", "HEAD"]).current_dir(folder);
    hide_window(&mut c);
    c.output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        .filter(|commit| !commit.is_empty())
}

pub(super) fn adopt_checkout(
    p: &Project,
    folder: &Path,
    program: Option<&Path>,
) -> Result<(), String> {
    let link = repo_dir(&p.repo);
    let target = target_dir(&p.repo);
    if target.exists() && std::fs::read_dir(&target).is_ok_and(|mut d| d.next().is_some()) {
        return Err(msg_str!("This project is installed already.").into());
    }
    crate::platform::create_dir_link(folder, &link)
        .map_err(|error| msg!("Could not link the folder: {error}", error = error))?;
    let recorded = match (
        super::predecessors::old_build_beside(folder),
        program.filter(|p| p.is_file()),
    ) {
        (Some(old), _) => {
            super::predecessors::record_old_build(&p.repo, &old, || head_commit(folder))
        }
        (None, Some(program)) => record_found_program(p, &link, folder, program),
        (None, None) => return Ok(()),
    };
    if let Err(error) = recorded {
        let _ = crate::platform::remove_dir_link(&link);
        let _ = std::fs::remove_dir_all(&target);
        return Err(error);
    }
    Ok(())
}

fn record_found_program(
    p: &Project,
    link: &Path,
    folder: &Path,
    program: &Path,
) -> Result<(), String> {
    std::fs::create_dir_all(target_dir(&p.repo)).map_err(|error| error.to_string())?;
    let victory = cargo_workspace(link)
        .ok()
        .and_then(|workspace| crate::rust_project::metadata(&workspace).ok())
        .map(|metadata| crate::rust_project::victory_program(&metadata).is_some())
        .unwrap_or_else(|| {
            program
                .file_stem()
                .is_some_and(|stem| stem.eq_ignore_ascii_case("victory"))
        });
    record_rust_install(
        &p.repo,
        &RustInstall {
            executable: Some(program.to_path_buf()),
            victory,
        },
    )?;
    if let Some(commit) = head_commit(folder) {
        std::fs::write(built_file(&p.repo), commit).map_err(|error| error.to_string())?;
    }
    Ok(())
}
