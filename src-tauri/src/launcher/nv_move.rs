use super::move_files::{gb, told};
use super::*;
use crate::nv_cache::{self, Family, Halt, Slot};
use crate::places::{self, Watch};
use std::collections::BTreeSet;

const MOST_PROGRAMS: usize = 60;

static TURN: Mutex<()> = Mutex::new(());

pub(super) fn links_ready() {
    if cfg!(test) {
        return;
    }
    if let (Ok(_turn), Some(folder)) = (TURN.try_lock(), nv_cache::folder()) {
        nv_cache::heal(&folder);
    }
}

struct Port {
    repo: String,
    label: String,
    programs: Vec<String>,
}

pub(crate) struct NvAsk {
    ports: Vec<Port>,
    last: Option<PathBuf>,
}

#[derive(serde::Serialize, Debug, PartialEq)]
pub(crate) struct NvPort {
    repo: String,
    label: String,
    bytes: u64,
    home_bytes: u64,
    place: Option<String>,
    unplugged: bool,
    running: bool,
    shares: Vec<String>,
}

#[derive(serde::Serialize, Debug)]
pub(crate) struct NvView {
    home: String,
    suggested: String,
    drives: Vec<places::Drive>,
    ports: Vec<NvPort>,
}

fn programs_of(p: &Project) -> Vec<String> {
    let Some(exe) = dev_program(p) else {
        return Vec::new();
    };
    let name = |path: &Path| {
        path.file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
    };
    let core = crate::arabic::core_name(&exe);
    let mut programs: BTreeSet<String> = [Some(exe.as_path()), core.as_deref()]
        .into_iter()
        .flatten()
        .filter_map(name)
        .collect();
    if p.local_exe.is_none() {
        programs.extend(
            exe.parent()
                .and_then(|dir| std::fs::read_dir(dir).ok())
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|found| name(&found.path()))
                .filter(|name| name.ends_with(".exe"))
                .take(MOST_PROGRAMS),
        );
    }
    programs.into_iter().collect()
}

fn ports_view(entries: &[nv_cache::Entry], folder: &Path, ports: &[Port]) -> Vec<NvPort> {
    ports
        .iter()
        .map(|port| {
            let families: Vec<Family> = port
                .programs
                .iter()
                .filter_map(|program| nv_cache::family(entries, program))
                .collect();
            let away = families
                .iter()
                .filter(|family| family.away().is_some())
                .max_by_key(|family| family.bytes())
                .and_then(Family::away)
                .filter(|dir| dir.is_dir() || !drive_connected(dir));
            let shares = ports
                .iter()
                .filter(|other| {
                    other.repo != port.repo
                        && families
                            .iter()
                            .any(|family| other.programs.contains(&family.program))
                })
                .map(|other| other.label.clone())
                .collect();
            NvPort {
                repo: port.repo.clone(),
                label: port.label.clone(),
                bytes: families.iter().map(Family::bytes).sum(),
                home_bytes: families.iter().map(Family::home_bytes).sum(),
                place: (!families.is_empty()).then(|| away.unwrap_or(folder).display().to_string()),
                unplugged: away.is_some_and(|dir| !drive_connected(dir)),
                running: crate::platform::running_of(&port.programs).is_some(),
                shares,
            }
        })
        .collect()
}

impl NvAsk {
    pub(crate) fn view(self) -> Option<NvView> {
        let folder = nv_cache::folder()?;
        let drives = places::drives();
        let ports = ports_view(&nv_cache::scan(&folder), &folder, &self.ports);
        let home = folder.display().to_string();
        let suggested = places::suggest(&drives, self.last.as_deref(), &folder);
        Some(NvView {
            home,
            suggested: suggested.display().to_string(),
            drives,
            ports,
        })
    }
}

fn link_files(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    folder: &Path,
    target: &Path,
    firsts: &[Slot],
) -> Result<(), String> {
    let say = |line: String| job.lock().unwrap().log.push(line);
    let not_linked = |error: String| {
        msg!(
            "Windows could not link NVIDIA's files to {drive} ({error}), so nothing was moved.",
            drive = drive_label(target)
        )
    };
    match nv_cache::make_links(folder, target, firsts) {
        Ok(()) => return Ok(()),
        Err(error) if error.raw_os_error() == Some(nv_cache::NO_PRIVILEGE) => {}
        Err(error) => return Err(not_linked(error.to_string())),
    }
    stage(
        job,
        ctx,
        msg_str!("Windows asks for your permission once, to link NVIDIA's files to the new drive"),
    );
    let me = std::env::current_exe().map_err(|error| not_linked(error.to_string()))?;
    let mut c = Command::new(&me);
    c.args(nv_cache::command_args(folder, target, firsts));
    say(format!(
        "Starting {} as administrator, only to make the links.",
        me.display()
    ));
    match crate::platform::run_elevated(&c, |_| {}) {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(not_linked(status.to_string())),
        Err(not) => {
            say(format!("Windows did not start it: {not:?}"));
            Err(not.say(&shown_name(&me)))
        }
    }
}

fn move_cache(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    folder: &Path,
    target: Option<&Path>,
    programs: &[String],
) -> Result<(), String> {
    let say = |line: String| {
        job.lock().unwrap().log.push(line);
        ctx.request_repaint();
    };
    say(format!(
        "{} -> {}: {}",
        folder.display(),
        target.unwrap_or(folder).display(),
        programs.join(", ")
    ));
    let busy = |program: String| {
        msg!("{program} is still running or preparing shaders. Close it, then try again: nothing was moved.")
    };
    if let Some(program) = crate::platform::running_of(programs) {
        return Err(busy(program));
    }
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    job.lock().unwrap().stoppable = true;
    let moved = nv_cache::carry(
        folder,
        target,
        programs,
        &Watch {
            stop: &|| job.lock().unwrap().stopped,
            moved: &|done, total| {
                if job.lock().unwrap().progress.moving(done, total) {
                    ctx.request_repaint();
                }
            },
        },
        &|folder, target, firsts| {
            let mut j = job.lock().unwrap();
            j.stoppable = false;
            j.progress.reset();
            drop(j);
            link_files(job, ctx, folder, target, firsts)
        },
        &say,
    );
    {
        let mut j = job.lock().unwrap();
        j.stoppable = false;
        j.progress.reset();
    }
    let moved = moved.map_err(|halt| match halt {
        Halt::Nothing => msg_str!("NVIDIA's driver has not saved shaders for this port yet. Play it once, then try again.").into(),
        Halt::Already => msg_str!("NVIDIA's shader cache is already there.").into(),
        Halt::Busy(program) => busy(program),
        Halt::NoLinks(error) => error,
        Halt::Stuck(stuck) => told(stuck, target.unwrap_or(folder)),
    })?;
    say(format!(
        "{} files ({} GB) are in the new place.",
        moved.files,
        gb(moved.bytes)
    ));
    for path in &moved.left {
        say(format!("Still in use: {}", path.display()));
    }
    Ok(())
}

impl App {
    pub(crate) fn nv_cache_ask(&self) -> Option<NvAsk> {
        if !self.has_nvidia_card() {
            return None;
        }
        let mut seen = BTreeSet::new();
        let ports = self
            .all_projects()
            .into_iter()
            .filter(|p| self.installed_on_disk(p) && seen.insert(project_key(&p.repo)))
            .map(|p| Port {
                programs: programs_of(&p),
                repo: p.repo,
                label: p.name,
            })
            .filter(|port| !port.programs.is_empty())
            .collect();
        Some(NvAsk {
            ports,
            last: Some(self.saved.last_place.trim())
                .filter(|last| !last.is_empty())
                .map(PathBuf::from),
        })
    }

    pub(super) fn heal_nv_cache() {
        std::thread::spawn(links_ready);
    }

    pub(super) fn move_nv_cache(&mut self, repos: &[String], place: &str) -> Result<(), String> {
        self.move_free()?;
        let folder = nv_cache::folder()
            .filter(|_| self.has_nvidia_card())
            .ok_or(msg_str!("This PC has no NVIDIA shader cache to move."))?;
        let place = Path::new(place.trim());
        let home = places::same(place, &folder)
            || drive_label(place).eq_ignore_ascii_case(&drive_label(&folder));
        let target = if home {
            None
        } else {
            let chosen = places::folder_for(place);
            self.check_place(&chosen, &folder)?;
            self.saved.last_place = chosen.display().to_string();
            Some(nv_cache::target_in(&chosen, &folder))
        };
        let mut programs = BTreeSet::new();
        for repo in repos {
            programs.extend(programs_of(&self.project(repo)?));
        }
        let programs: Vec<String> = programs.into_iter().collect();
        self.next_generation += 1;
        let job = self.job.clone();
        *job.lock().unwrap() = Job {
            running: true,
            generation: self.next_generation,
            stage: msg_str!("Moving NVIDIA's shader cache").into(),
            repo: match repos {
                [repo] => Some(repo.clone()),
                _ => None,
            },
            ..Default::default()
        };
        if let [repo] = repos {
            self.builds.0.remove(&ProjectBuilds::key(repo));
        }
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                move_cache(&job, &ctx, &folder, target.as_deref(), &programs)
            }))
            .unwrap_or_else(|_| {
                job.clear_poison();
                Err("DVR Launcher hit an internal error and stopped this job.".into())
            });
            let mut j = job
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            j.running = false;
            j.stoppable = false;
            match result {
                Ok(()) => {
                    j.stopped = false;
                    j.stage = msg_str!("NVIDIA's shader cache moved: ready to play").into();
                }
                Err(_) if j.stopped => j.stage = msg_str!("Stopped").into(),
                Err(error) => {
                    j.failed = true;
                    j.log.push(format!("ERROR: {error}"));
                    j.stage = error;
                }
            }
            drop(j);
            ctx.request_repaint();
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_port_shows_its_own_nvidia_files() {
        let root = std::env::temp_dir().join(format!("dvr-nv-view-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        for (file, owner) in [
            ("5d8aa918e0df0272.nvph", "vodka.exe"),
            ("0002a91899a368bd.nvph", "larp.exe"),
        ] {
            let mut bytes = vec![0u8; 400];
            bytes[..4].copy_from_slice(b"nvph");
            bytes[17..17 + owner.len()].copy_from_slice(owner.as_bytes());
            std::fs::write(root.join(file), bytes).unwrap();
        }
        let port = |repo: &str, program: &str| Port {
            repo: repo.into(),
            label: repo.to_uppercase(),
            programs: vec![program.into()],
        };
        let ports = [
            port("a/vodka", "vodka.exe"),
            port("b/larp", "larp.exe"),
            port("c/larp", "larp.exe"),
            port("d/new", "leonida.exe"),
        ];
        let view = ports_view(&nv_cache::scan(&root), &root, &ports);
        let sizes: Vec<(u64, u64)> = view.iter().map(|p| (p.bytes, p.home_bytes)).collect();
        assert_eq!(sizes, [(400, 400), (400, 400), (400, 400), (0, 0)]);
        assert_eq!(view[0].shares, Vec::<String>::new());
        assert_eq!(view[1].shares, ["C/LARP"]);
        assert_eq!(view[0].place, Some(root.display().to_string()));
        assert_eq!(view[3].place, None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
