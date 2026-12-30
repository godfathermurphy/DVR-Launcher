use super::*;
use crate::places::{self, Rewrite, Step, Stuck, Watch};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

static PLACES: Mutex<BTreeMap<String, PathBuf>> = Mutex::new(BTreeMap::new());

const SETTLE_SECS: u64 = 90;
const PROGRAMS: [&str; 7] = [
    "repos",
    "target",
    "dvr-mods",
    "runtimes",
    "benchmark",
    "online",
    "proton",
];

pub(super) fn set_places(places: &BTreeMap<String, String>) {
    *PLACES.lock().unwrap() = places
        .iter()
        .filter(|(_, dir)| !dir.trim().is_empty())
        .map(|(key, dir)| (key.clone(), PathBuf::from(dir.trim())))
        .collect();
}

pub(super) fn own_place(repo: &str) -> Option<PathBuf> {
    PLACES.lock().unwrap().get(&project_key(repo)).cloned()
}

pub(crate) fn port_base(repo: &str) -> PathBuf {
    own_place(repo).unwrap_or_else(workspace)
}

pub(super) fn cache_home(repo: &str) -> PathBuf {
    own_place(repo).map_or_else(cache_root, |place| place.join("cache"))
}

pub(crate) fn bases() -> Vec<PathBuf> {
    let mut out = vec![workspace()];
    for place in PLACES.lock().unwrap().values() {
        if !out.iter().any(|known| places::same(known, place)) {
            out.push(place.clone());
        }
    }
    out
}

pub(super) fn trash_of(dir: &Path) -> PathBuf {
    bases()
        .into_iter()
        .find(|base| places::inside(dir, base))
        .unwrap_or_else(workspace)
        .join("trash")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum What {
    Main,
    Cache,
}

#[derive(Clone)]
pub(crate) struct PendingMove {
    pub old: PathBuf,
    pub new: PathBuf,
    pub what: What,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct OpenMove {
    #[serde(skip_serializing_if = "Option::is_none")]
    repo: Option<String>,
    steps: Vec<(String, String)>,
    moved: Vec<(String, String)>,
    names: Vec<(String, String)>,
    renames: Vec<(String, String)>,
    roots: Vec<String>,
    switched: bool,
}

fn as_steps(pairs: &[(String, String)]) -> Vec<Step> {
    pairs
        .iter()
        .map(|(from, to)| Step::new(PathBuf::from(from), PathBuf::from(to)))
        .collect()
}

fn as_pairs(steps: &[Step]) -> Vec<(String, String)> {
    steps
        .iter()
        .map(|step| {
            (
                step.from.display().to_string(),
                step.to.display().to_string(),
            )
        })
        .collect()
}

fn fresh_parts(steps: &[Step]) -> Vec<Step> {
    let mut out = Vec::new();
    for step in steps {
        if std::fs::symlink_metadata(&step.from).is_err() {
            continue;
        }
        if std::fs::symlink_metadata(&step.to).is_err() {
            out.push(step.clone());
            continue;
        }
        for entry in std::fs::read_dir(&step.from)
            .into_iter()
            .flatten()
            .flatten()
        {
            let to = step.to.join(entry.file_name());
            if std::fs::symlink_metadata(&to).is_err() {
                out.push(Step::new(entry.path(), to));
            }
        }
    }
    out
}

fn turned(steps: &[Step]) -> Vec<Step> {
    steps
        .iter()
        .map(|step| Step::new(step.to.clone(), step.from.clone()))
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
struct Homes {
    install_dir: String,
    cache_dir: String,
    port_places: BTreeMap<String, String>,
}

impl Homes {
    fn of(saved: &Saved) -> Homes {
        Homes {
            install_dir: saved.install_dir.clone(),
            cache_dir: saved.cache_dir.clone(),
            port_places: saved.port_places.clone(),
        }
    }

    fn main(&self) -> PathBuf {
        match self.install_dir.trim() {
            "" => default_workspace(),
            dir => PathBuf::from(dir),
        }
    }

    fn tidy(mut self) -> Homes {
        let main = self.main();
        if places::same(&main, &default_workspace()) {
            self.install_dir.clear();
        }
        if places::same(Path::new(self.cache_dir.trim()), &main.join("cache")) {
            self.cache_dir.clear();
        }
        if self.cache_dir.is_empty() {
            self.port_places
                .retain(|_, place| !places::same(Path::new(place), &main));
        }
        self
    }

    fn on_disk(&self) -> bool {
        let Some(saved) = crate::settings_store::on_disk() else {
            return false;
        };
        let text = |key: &str| saved[key].as_str().unwrap_or_default().to_owned();
        let places: BTreeMap<String, String> =
            serde_json::from_value(saved["port_places"].clone()).unwrap_or_default();
        text("install_dir") == self.install_dir
            && text("cache_dir") == self.cache_dir
            && places == self.port_places
    }
}

pub(super) enum Turn {
    Switch {
        homes: Box<HomesTurn>,
        applied: Arc<AtomicBool>,
    },
    Done {
        clean: bool,
        then_install: Option<String>,
    },
}

pub(super) struct HomesTurn {
    homes: Homes,
    steps: Vec<Step>,
    names: Vec<(String, String)>,
    switched: bool,
}

pub(super) type Turns = Arc<Mutex<Vec<Turn>>>;

struct Order {
    repo: Option<String>,
    title: &'static str,
    finished: &'static str,
    steps: Vec<Step>,
    names: Vec<(String, String)>,
    renames: Vec<Step>,
    roots: Vec<PathBuf>,
    programs: Vec<PathBuf>,
    trash: PathBuf,
    sweep: Vec<PathBuf>,
    before: Homes,
    after: Homes,
    earlier: Option<OpenMove>,
    then_install: Option<String>,
}

pub(crate) struct PlacesAsk {
    current: PathBuf,
    main: PathBuf,
    last: Option<PathBuf>,
    installed: bool,
}

#[derive(serde::Serialize, Debug)]
pub(crate) struct PlacesView {
    drives: Vec<places::Drive>,
    current: String,
    main: String,
    suggested: String,
    installed: bool,
}

impl PlacesAsk {
    pub(crate) fn view(self) -> PlacesView {
        let drives = places::drives();
        let suggested = if self.installed {
            self.current.clone()
        } else {
            places::suggest(&drives, self.last.as_deref(), &self.main)
        };
        PlacesView {
            suggested: suggested.display().to_string(),
            current: self.current.display().to_string(),
            main: self.main.display().to_string(),
            installed: self.installed,
            drives,
        }
    }
}

pub(crate) struct StorageAsk {
    workspace: PathBuf,
    rows: Vec<crate::storage::Dirs>,
}

impl StorageAsk {
    pub(crate) fn view(self) -> crate::storage::StorageView {
        let mut view = crate::storage::scan(&self.workspace, &self.rows);
        view.free_bytes = free_bytes(&self.workspace);
        view
    }
}

pub(super) fn gb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1e9)
}

pub(super) fn told(stuck: Stuck, to: &Path) -> String {
    match stuck {
        Stuck::NoRoom { need, free } => msg!(
            "There is not enough free space on {drive}: the move needs {need} GB and {free} GB is free. Nothing was moved.",
            drive = drive_label(to),
            need = gb(need),
            free = gb(free)
        ),
        Stuck::Taken(path) => msg!(
            "Other files are already at {path}, so nothing was moved. Choose another folder.",
            path = path.display()
        ),
        Stuck::Stopped => msg_str!("Stopped").into(),
        Stuck::Failed(error) => msg!("The files could not be moved ({error}). Everything is still where it was."),
    }
}

fn roaming_records() -> Vec<PathBuf> {
    if cfg!(test) {
        return Vec::new();
    }
    std::fs::read_dir(crate::settings_store::folder())
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name().is_some_and(|name| {
                let name = name.to_string_lossy().to_ascii_lowercase();
                name.ends_with(".json") && !name.starts_with("settings")
            })
        })
        .collect()
}

fn in_use(path: &Path, repo: Option<&str>) -> bool {
    let holds = |used: &Path| places::inside(used, path);
    let near = |used: &Path| holds(used) || places::inside(path, used);
    let main = workspace();
    if holds(&cache_root()) || places::PARTS.iter().any(|part| holds(&main.join(part))) {
        return true;
    }
    if let Some(repo) = repo {
        let (base, name) = (port_base(repo), slug(repo));
        return near(&cache_home(repo).join(&name))
            || places::PORT_PARTS
                .iter()
                .filter(|part| **part != "cache")
                .any(|part| near(&base.join(part).join(&name)));
    }
    let own: Vec<PathBuf> = PLACES.lock().unwrap().values().cloned().collect();
    near(&cache_root())
        || places::PARTS
            .iter()
            .any(|part| *part != "cache" && near(&main.join(part)))
        || own.iter().any(|place| {
            places::PORT_PARTS
                .iter()
                .any(|part| near(&place.join(part)))
        })
}

fn publish(
    turns: &Turns,
    ctx: &Ctx,
    homes: &Homes,
    steps: Vec<Step>,
    names: Vec<(String, String)>,
    switched: bool,
) -> bool {
    let applied = Arc::new(AtomicBool::new(false));
    turns.lock().unwrap().push(Turn::Switch {
        homes: Box::new(HomesTurn {
            homes: homes.clone(),
            steps,
            names,
            switched,
        }),
        applied: applied.clone(),
    });
    let started = Instant::now();
    while started.elapsed().as_secs() < SETTLE_SECS {
        ctx.request_repaint();
        std::thread::sleep(std::time::Duration::from_millis(if cfg!(test) {
            5
        } else {
            250
        }));
        if applied.load(Ordering::SeqCst) && (cfg!(test) || homes.on_disk()) {
            return true;
        }
    }
    false
}

fn move_files(
    job: &Arc<Mutex<Job>>,
    ctx: &Ctx,
    turns: &Turns,
    order: &Order,
) -> Result<bool, String> {
    let say = |line: String| {
        job.lock().unwrap().log.push(line);
        ctx.request_repaint();
    };
    let first = order.steps.first().map(|step| step.to.clone());
    let to = first.unwrap_or_default();
    if let Some(dir) = order
        .programs
        .iter()
        .find(|dir| dir.is_dir() && crate::platform::programs_running_under(dir))
    {
        return Err(msg!(
            "A program is still running from {path}. Close it, then try again: nothing was moved.",
            path = dir.display()
        ));
    }
    if let Some(open) = &order.earlier {
        for step in as_steps(&open.steps) {
            if !in_use(&step.from, open.repo.as_deref()) && !places::clear_leftover(&step.from) {
                say(format!(
                    "Some old files are still at {}.",
                    step.from.display()
                ));
            }
        }
    }
    for step in &order.steps {
        if step.from.exists() {
            say(format!("{} -> {}", step.from.display(), step.to.display()));
        }
    }
    job.lock().unwrap().stoppable = true;
    let carried = places::carry(
        &order.steps,
        cfg!(test) && std::env::var_os("DVR_TEST_MOVE_COPIES").is_some(),
        &Watch {
            stop: &|| job.lock().unwrap().stopped,
            moved: &|done, total| {
                if job.lock().unwrap().progress.moving(done, total) {
                    ctx.request_repaint();
                }
            },
        },
    );
    {
        let mut j = job.lock().unwrap();
        j.stoppable = false;
        j.progress.reset();
    }
    let carried = carried.map_err(|stuck| told(stuck, &to))?;
    say(format!(
        "{} files ({} GB) are in the new folder.",
        carried.files,
        gb(carried.bytes)
    ));
    let rewrite = Rewrite::new(&order.steps, &order.names);
    let mut rewritten = match places::rewrite(&rewrite, &order.roots, &order.renames, &order.trash)
    {
        Ok(rewritten) => rewritten,
        Err(error) => {
            carried.undo();
            return Err(told(Stuck::Failed(error), &to));
        }
    };
    say(format!(
        "{} records now point at the new folder.",
        rewritten.count()
    ));
    if !publish(
        turns,
        ctx,
        &order.after,
        order.steps.clone(),
        order.names.clone(),
        true,
    ) {
        let names = order
            .names
            .iter()
            .map(|(old, new)| (new.clone(), old.clone()))
            .collect();
        publish(
            turns,
            ctx,
            &order.before,
            turned(&order.steps),
            names,
            false,
        );
        rewritten.undo();
        carried.undo();
        return Err(msg_str!("The new folder could not be saved in the settings, so everything was put back. Free some space on the Windows drive, then try again.").into());
    }
    stage(job, ctx, msg_str!("Removing the old copy"));
    let left = carried.clear_old();
    for step in &order.renames {
        places::drop_twins(&step.from, &step.to);
    }
    for dir in &order.sweep {
        if dir.file_name().is_some_and(|name| name == "trash") {
            places::clear_leftover(dir);
        }
        let _ = std::fs::remove_dir(dir);
    }
    for path in left.iter().take(20) {
        say(format!("Still in use: {}", path.display()));
    }
    if !left.is_empty() {
        say(format!(
            "{} old files are still in use; they are removed the next time DVR Launcher starts.",
            left.len()
        ));
    }
    Ok(left.is_empty())
}

impl App {
    pub(super) fn refresh_homes(&self) {
        set_install_dir(&self.saved.install_dir);
        set_cache_dir(&self.saved.cache_dir);
        set_places(&self.saved.port_places);
        if !cfg!(test) {
            crate::github::set_store(workspace().join("cache").join("github"));
        }
        self.installed_cache.lock().unwrap().clear();
        self.repos.lock().unwrap().clear();
    }

    pub(crate) fn moving(&self) -> bool {
        self.saved.open_move.is_some() && self.job.lock().unwrap().moving
    }

    pub(crate) fn settle_move(&mut self) -> bool {
        let turns: Vec<Turn> = std::mem::take(&mut *self.turns.lock().unwrap());
        let changed = !turns.is_empty();
        for turn in turns {
            match turn {
                Turn::Switch { homes, applied } => {
                    let open = self.saved.open_move.take();
                    let rewrite = Rewrite::new(&homes.steps, &homes.names);
                    if let Ok(saved) = serde_json::to_value(&self.saved)
                        .and_then(|value| serde_json::from_value::<Saved>(rewrite.value(value)))
                    {
                        self.saved = saved;
                    }
                    self.saved.install_dir = homes.homes.install_dir;
                    self.saved.cache_dir = homes.homes.cache_dir;
                    self.saved.port_places = homes.homes.port_places;
                    self.saved.open_move = open.map(|open| OpenMove {
                        switched: homes.switched,
                        ..open
                    });
                    self.refresh_homes();
                    self.last_auto_check = None;
                    applied.store(true, Ordering::SeqCst);
                }
                Turn::Done {
                    clean,
                    then_install,
                } => {
                    if clean {
                        self.saved.open_move = None;
                    }
                    if let Some(p) = then_install.and_then(|repo| self.project(&repo).ok()) {
                        if let Err(error) = self.start_install(p) {
                            self.note(format!("ERROR: {error}"));
                        }
                    }
                }
            }
        }
        changed
    }

    pub(super) fn heal_move(&mut self) {
        let Some(open) = self.saved.open_move.clone() else {
            return;
        };
        let steps = as_steps(&open.steps);
        let old: Vec<PathBuf> = if open.switched {
            steps.into_iter().map(|step| step.from).collect()
        } else {
            let moved = as_steps(&open.moved);
            let mut copies = Vec::new();
            for step in &moved {
                if step.from.exists() {
                    copies.push(step.to.clone());
                } else if step.to.exists() {
                    if let Some(parent) = step.from.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    let _ = std::fs::rename(&step.to, &step.from);
                }
            }
            let back = turned(&steps);
            let home = |path: &Path| places::rebased(path, &back).unwrap_or(path.to_path_buf());
            let names: Vec<(String, String)> = open
                .names
                .iter()
                .map(|(old, new)| (new.clone(), old.clone()))
                .collect();
            let renames: Vec<Step> = as_steps(&open.renames)
                .iter()
                .map(|step| Step::new(home(&step.to), home(&step.from)))
                .collect();
            let roots: Vec<PathBuf> = open
                .roots
                .iter()
                .map(|root| home(Path::new(root)))
                .collect();
            let _ = places::rewrite(
                &Rewrite::new(&back, &names),
                &roots,
                &renames,
                &workspace().join("trash"),
            );
            copies
        };
        let (turns, healing) = (self.turns.clone(), self.healing.clone());
        healing.store(true, Ordering::SeqCst);
        std::thread::spawn(move || {
            let mut clean = true;
            for path in old
                .iter()
                .filter(|path| !in_use(path, open.repo.as_deref()))
            {
                clean &= places::clear_leftover(path);
            }
            turns.lock().unwrap().push(Turn::Done {
                clean,
                then_install: None,
            });
            healing.store(false, Ordering::SeqCst);
        });
    }

    pub(super) fn check_place(&self, new: &Path, old: &Path) -> Result<(), String> {
        if !new.is_absolute() || !drive_connected(new) {
            return Err(msg!(
                "The drive of {path} is not connected. Choose another folder.",
                path = new.display()
            ));
        }
        let game = self.saved.game_dir.trim();
        if !game.is_empty() && places::inside(new, Path::new(game)) {
            return Err(msg_str!("Choose a folder outside the game's own folder.").into());
        }
        if !places::same(new, old) && (places::inside(new, old) || places::inside(old, new)) {
            return Err(msg_str!("Choose a folder that is not inside the current one.").into());
        }
        places::writable(new).map_err(|error| {
            msg!(
                "DVR Launcher cannot write to {path} ({error}). Choose another folder.",
                path = new.display()
            )
        })
    }

    fn renamed_ports(&self, steps: &[Step]) -> Vec<(String, String)> {
        let mut names: Vec<(String, String)> = self
            .all_projects()
            .iter()
            .filter_map(|p| {
                let port = self.dvr_port_of(p)?;
                let exe = places::rebased(&port.exe, steps)?;
                let old = port.key();
                let new = crate::dvr_mod_install::Port { exe, ..port }.key();
                (old != new).then_some((old, new))
            })
            .collect();
        names.sort();
        names.dedup();
        names
    }

    pub(super) fn move_free(&self) -> Result<(), String> {
        crate::start_warm::stop_quiet();
        let mods = crate::dvr_mod_install::JOBS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .any(|job| matches!(job, crate::dvr_mod_install::Job::Running));
        if self.job_running().0
            || mods
            || self.bulk.as_ref().is_some_and(bulk::Bulk::running)
            || self.healing.load(Ordering::SeqCst)
            || !self.turns.lock().unwrap().is_empty()
            || crate::dvr_runtimes::busy()
        {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        Ok(())
    }

    fn begin_move(&mut self, mut order: Order) {
        order.earlier = self.saved.open_move.take().filter(|open| open.switched);
        self.saved.open_move = Some(OpenMove {
            repo: order.repo.clone(),
            steps: as_pairs(&order.steps),
            moved: as_pairs(&fresh_parts(&order.steps)),
            names: order.names.clone(),
            renames: as_pairs(&order.renames),
            roots: order
                .roots
                .iter()
                .map(|root| root.display().to_string())
                .collect(),
            switched: false,
        });
        self.next_generation += 1;
        let job = self.job.clone();
        *job.lock().unwrap() = Job {
            running: true,
            moving: true,
            generation: self.next_generation,
            stage: order.title.into(),
            repo: order.repo.clone(),
            ..Default::default()
        };
        if let Some(repo) = &order.repo {
            self.builds.0.remove(&ProjectBuilds::key(repo));
        }
        let (ctx, turns) = (self.ctx.clone(), self.turns.clone());
        std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                move_files(&job, &ctx, &turns, &order)
            }))
            .unwrap_or_else(|_| {
                job.clear_poison();
                Err("DVR Launcher hit an internal error and stopped this job.".into())
            });
            let mut j = job
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            j.running = false;
            j.moving = false;
            j.stoppable = false;
            let (clean, moved) = match result {
                Ok(clean) => {
                    j.stopped = false;
                    j.stage = order.finished.into();
                    (clean, true)
                }
                Err(_) if j.stopped => {
                    j.stage = msg_str!("Stopped").into();
                    (true, false)
                }
                Err(error) => {
                    j.failed = true;
                    j.log.push(format!("ERROR: {error}"));
                    j.stage = error;
                    (true, false)
                }
            };
            drop(j);
            turns.lock().unwrap().push(Turn::Done {
                clean,
                then_install: order.then_install.filter(|_| moved),
            });
            ctx.request_repaint();
        });
    }

    fn record_roots(&self, main: &Path, homes: &Homes) -> Vec<PathBuf> {
        let mut roots: Vec<PathBuf> = places::RECORDS.iter().map(|part| main.join(part)).collect();
        for place in homes.port_places.values() {
            let target = Path::new(place).join("target");
            if !roots.contains(&target) {
                roots.push(target);
            }
        }
        roots.extend(roaming_records());
        roots
    }

    fn renames_in(main: &Path, names: &[(String, String)]) -> Vec<Step> {
        [main.join("dvr-mods"), main.join("online").join("kept")]
            .iter()
            .flat_map(|root| {
                names
                    .iter()
                    .map(|(old, new)| Step::new(root.join(old), root.join(new)))
            })
            .collect()
    }

    fn holds_caches(&self, dir: &Path) -> bool {
        !cache_steps(dir, dir, &self.cache_names(dir)).is_empty()
    }

    fn cache_names(&self, root: &Path) -> BTreeSet<String> {
        let elsewhere: BTreeSet<String> = self
            .all_projects()
            .iter()
            .filter(|p| {
                own_place(&p.repo).is_some_and(|place| places::same(&place.join("cache"), root))
            })
            .map(|p| slug(&p.repo).to_lowercase())
            .collect();
        let main = workspace();
        let on_disk = [main.join("repos"), main.join("target"), main.join("data")]
            .into_iter()
            .filter_map(|dir| std::fs::read_dir(dir).ok())
            .flatten()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned());
        self.all_projects()
            .iter()
            .map(|p| slug(&p.repo))
            .chain(on_disk)
            .map(|name| name.to_lowercase())
            .filter(|name| !elsewhere.contains(name))
            .collect()
    }

    pub(super) fn choose_install_dir(&mut self, new: PathBuf) -> Result<(), String> {
        let old = workspace();
        if places::same(&new, &old) {
            return Ok(());
        }
        self.check_place(&new, &old)?;
        let wait = PendingMove {
            what: What::Main,
            old,
            new,
        };
        let full = places::PARTS
            .iter()
            .any(|part| places::holds_anything(&wait.old.join(part)));
        if full && drive_connected(&wait.old) {
            self.pending_move = Some(wait);
        } else {
            self.switch_homes(&wait);
        }
        Ok(())
    }

    pub(super) fn choose_cache_dir(&mut self, new: PathBuf) -> Result<(), String> {
        let old = cache_root();
        if places::same(&new, &old) {
            return Ok(());
        }
        self.check_place(&new, &old)?;
        let wait = PendingMove {
            what: What::Cache,
            old,
            new,
        };
        if self.holds_caches(&wait.old) {
            self.pending_move = Some(wait);
        } else {
            self.switch_homes(&wait);
        }
        Ok(())
    }

    pub(super) fn switch_homes(&mut self, wait: &PendingMove) {
        let mut homes = Homes::of(&self.saved);
        let new = wait.new.display().to_string();
        match wait.what {
            What::Main => homes.install_dir = new,
            What::Cache => homes.cache_dir = new,
        }
        let homes = homes.tidy();
        self.saved.install_dir = homes.install_dir;
        self.saved.cache_dir = homes.cache_dir;
        self.saved.port_places = homes.port_places;
        self.refresh_homes();
        self.last_auto_check = None;
    }

    pub(super) fn move_all(&mut self, wait: &PendingMove) -> Result<(), String> {
        match wait.what {
            What::Main => self.move_main(&wait.new),
            What::Cache => self.move_cache(&wait.new),
        }
    }

    fn move_main(&mut self, new: &Path) -> Result<(), String> {
        self.move_free()?;
        let old = workspace();
        self.check_place(new, &old)?;
        let steps: Vec<Step> = places::PARTS
            .iter()
            .map(|part| Step::new(old.join(part), new.join(part)))
            .collect();
        let before = Homes::of(&self.saved);
        let mut after = before.clone();
        after.install_dir = new.display().to_string();
        if let Some(cache) = places::rebased(Path::new(before.cache_dir.trim()), &steps) {
            after.cache_dir = cache.display().to_string();
        }
        for place in after.port_places.values_mut() {
            if places::same(Path::new(place), &old) {
                *place = new.display().to_string();
            }
        }
        let after = after.tidy();
        let names = self.renamed_ports(&steps);
        self.begin_move(Order {
            repo: None,
            title: msg_str!("Moving installed projects"),
            finished: msg_str!("Moved: projects are in the new folder"),
            renames: Self::renames_in(new, &names),
            roots: self.record_roots(new, &after),
            programs: PROGRAMS.iter().map(|part| old.join(part)).collect(),
            trash: new.join("trash"),
            sweep: vec![old.join("trash"), old.clone()],
            steps,
            names,
            before,
            after,
            earlier: None,
            then_install: None,
        });
        Ok(())
    }

    fn move_cache(&mut self, new: &Path) -> Result<(), String> {
        self.move_free()?;
        let old = cache_root();
        self.check_place(new, &old)?;
        let steps = cache_steps(&old, new, &self.cache_names(&old));
        let before = Homes::of(&self.saved);
        let after = Homes {
            cache_dir: new.display().to_string(),
            ..before.clone()
        }
        .tidy();
        let main = workspace();
        self.begin_move(Order {
            repo: None,
            title: msg_str!("Moving the shader cache"),
            finished: msg_str!("Shader cache moved: ready to play"),
            renames: Vec::new(),
            roots: self.record_roots(&main, &after),
            programs: bases()
                .iter()
                .flat_map(|base| [base.join("repos"), base.join("target")])
                .collect(),
            trash: main.join("trash"),
            sweep: vec![old.clone()],
            steps,
            names: Vec::new(),
            before,
            after,
            earlier: None,
            then_install: None,
        });
        Ok(())
    }

    pub(crate) fn move_port(
        &mut self,
        p: &Project,
        chosen: &str,
        then_install: bool,
    ) -> Result<(), String> {
        self.move_free()?;
        let new = places::folder_for(Path::new(chosen.trim()));
        let old = port_base(&p.repo);
        let home = cache_home(&p.repo);
        if places::same(&new, &old) && places::same(&home, &new.join("cache")) {
            return Err(msg_str!("The port is already in that folder.").into());
        }
        if !places::same(&new, &old) {
            self.check_place(&new, &old)?;
        }
        let name = slug(&p.repo);
        let steps: Vec<Step> = places::PORT_PARTS
            .iter()
            .map(|part| {
                let from = if *part == "cache" {
                    home.join(&name)
                } else {
                    old.join(part).join(&name)
                };
                Step::new(from, new.join(part).join(&name))
            })
            .filter(|step| !places::same(&step.from, &step.to))
            .collect();
        let before = Homes::of(&self.saved);
        let mut after = before.clone();
        after
            .port_places
            .insert(project_key(&p.repo), new.display().to_string());
        let after = after.tidy();
        let names = self.renamed_ports(&steps);
        let main = workspace();
        let mut roots = self.record_roots(&main, &after);
        roots.retain(|root| root.file_name().is_none_or(|part| part != "target"));
        roots.push(new.join("target").join(&name));
        let mut programs: Vec<PathBuf> = steps.iter().map(|step| step.from.clone()).collect();
        programs.extend(names.iter().map(|(old, _)| main.join("dvr-mods").join(old)));
        self.saved.last_place = new.display().to_string();
        self.begin_move(Order {
            repo: Some(p.repo.clone()),
            title: msg_str!("Moving the port's files"),
            finished: msg_str!("Moved: ready to play"),
            renames: Self::renames_in(&main, &names),
            roots,
            programs,
            trash: main.join("trash"),
            sweep: places::PORT_PARTS
                .iter()
                .map(|part| old.join(part))
                .chain([old.join("trash"), old.clone()])
                .collect(),
            steps,
            names,
            before,
            after,
            earlier: None,
            then_install: then_install.then(|| p.repo.clone()),
        });
        Ok(())
    }

    pub(super) fn choose_place(
        &mut self,
        p: &Project,
        chosen: &str,
        may_move: bool,
    ) -> Result<bool, String> {
        if chosen.trim().is_empty() || self.installed_on_disk(p) || p.local_exe.is_some() {
            return Ok(false);
        }
        if self
            .builds
            .get(&p.repo)
            .is_some_and(|job| job.lock().unwrap().running)
        {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        let new = places::folder_for(Path::new(chosen.trim()));
        let old = port_base(&p.repo);
        let home = cache_home(&p.repo);
        if places::same(&new, &old) && places::same(&home, &new.join("cache")) {
            self.saved.last_place = new.display().to_string();
            return Ok(false);
        }
        let name = slug(&p.repo);
        let behind = places::PORT_PARTS
            .iter()
            .filter(|part| **part != "cache")
            .map(|part| old.join(part).join(&name))
            .chain([home.join(&name)])
            .any(|dir| places::holds_anything(&dir));
        if behind && !may_move {
            return Ok(false);
        }
        if behind {
            self.move_port(p, chosen, true)?;
            return Ok(true);
        }
        if !places::same(&new, &old) {
            self.check_place(&new, &old)?;
        }
        let mut homes = Homes::of(&self.saved);
        homes
            .port_places
            .insert(project_key(&p.repo), new.display().to_string());
        self.saved.port_places = homes.tidy().port_places;
        self.saved.last_place = new.display().to_string();
        self.refresh_homes();
        Ok(false)
    }

    pub(crate) fn places_ask(&self, repo: Option<&str>) -> Result<PlacesAsk, String> {
        let p = repo.map(|repo| self.project(repo)).transpose()?;
        Ok(PlacesAsk {
            current: p.as_ref().map_or_else(workspace, |p| port_base(&p.repo)),
            main: workspace(),
            last: Some(self.saved.last_place.trim())
                .filter(|last| !last.is_empty())
                .map(PathBuf::from),
            installed: p.as_ref().is_some_and(|p| self.installed_on_disk(p)),
        })
    }

    pub(crate) fn room_dir(&self) -> PathBuf {
        self.saved
            .selected
            .as_deref()
            .map_or_else(cache_root, cache_home)
    }

    pub(crate) fn storage_ask(&self) -> StorageAsk {
        let main = workspace();
        let mut rows: Vec<crate::storage::Dirs> = Vec::new();
        for p in self.all_projects() {
            let name = slug(&p.repo);
            if rows.iter().any(|row| row.slug == name) {
                continue;
            }
            let base = port_base(&p.repo);
            rows.push(crate::storage::Dirs {
                repo: p.repo.clone(),
                label: p.name.clone(),
                sources: base.join("repos").join(&name),
                builds: base.join("target").join(&name),
                previous: vec![
                    base.join("previous").join(&name),
                    base.join("kept").join(&name),
                ],
                cache: cache_home(&p.repo).join(&name),
                saves: main.join("data").join(&name),
                place: base,
                slug: name,
            });
        }
        StorageAsk {
            workspace: main,
            rows,
        }
    }

    pub(super) fn offline_port(&self, repo: &str) -> Option<String> {
        let place = own_place(repo).filter(|place| !drive_connected(place))?;
        Some(msg!(
            "The drive with this port ({drive}) is not connected. Plug it in, then try again.",
            drive = drive_label(&place)
        ))
    }
}

fn cache_steps(old: &Path, new: &Path, known: &BTreeSet<String>) -> Vec<Step> {
    let mut names: Vec<std::ffi::OsString> = std::fs::read_dir(old)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name())
        .filter(|name| known.contains(&name.to_string_lossy().to_lowercase()))
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| Step::new(old.join(&name), new.join(&name)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-move-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn homes(install: &str, cache: &str, places: &[(&str, &str)]) -> Homes {
        Homes {
            install_dir: install.into(),
            cache_dir: cache.into(),
            port_places: places
                .iter()
                .map(|(key, place)| ((*key).to_owned(), (*place).to_owned()))
                .collect(),
        }
    }

    #[test]
    fn homes_that_say_the_same_thing_twice_are_tidied() {
        let root = temp("tidy");
        let main = root.join("main");
        let text = |path: PathBuf| path.display().to_string();
        let tidy = homes(
            &text(main.clone()),
            &text(main.join("cache")),
            &[
                ("a/b", &text(main.clone())),
                ("c/d", &text(root.join("other"))),
            ],
        )
        .tidy();
        assert_eq!(
            tidy,
            homes(
                &text(main.clone()),
                "",
                &[("c/d", &text(root.join("other")))]
            )
        );
        let default = homes(&text(default_workspace()), "", &[]).tidy();
        assert_eq!(default.install_dir, "");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_port_caches_move_when_the_cache_folder_changes() {
        let root = temp("caches");
        for name in ["a_b", "git-00ff", "github", "agility", "mods"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
        }
        std::fs::write(root.join("menu-keys.json"), b"{}").unwrap();
        let known = BTreeSet::from(["a_b".to_owned(), "git-00ff".to_owned(), "gone".to_owned()]);
        let names: Vec<String> = cache_steps(&root, Path::new("new"), &known)
            .iter()
            .map(|step| {
                step.from
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        assert_eq!(names, ["a_b", "git-00ff"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_open_move_survives_the_settings_file() {
        let open = OpenMove {
            steps: vec![("a".into(), "b".into())],
            switched: true,
            ..OpenMove::default()
        };
        let saved = Saved {
            open_move: Some(open.clone()),
            last_place: "F:\\DVR Launcher".into(),
            port_places: [("a/b".to_owned(), "F:\\DVR Launcher".to_owned())].into(),
            ..Saved::default()
        };
        let again: Saved = serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
        assert_eq!(again.open_move, Some(open));
        assert_eq!(again.port_places, saved.port_places);
        let plain = serde_json::to_string(&Saved::default()).unwrap();
        for key in ["open_move", "last_place", "port_places"] {
            assert!(!plain.contains(key), "{key}");
        }
    }

    struct Fixture {
        app: App,
        p: Project,
        name: String,
        base: PathBuf,
        root: PathBuf,
        key: String,
    }

    fn write(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
    }

    fn quoted(path: &Path) -> String {
        serde_json::to_string(path).unwrap()
    }

    fn fixture(variable: &str, test: &str) -> Option<Fixture> {
        let root = super::super::parallel_install_tests::in_own_process(
            variable,
            &format!("launcher::move_files::tests::{test}"),
        )?;
        std::env::set_var("LOCALAPPDATA", root.join("Local"));
        std::env::set_var("APPDATA", root.join("Roaming"));
        set_install_dir("");
        let repo = "test/port".to_owned();
        let (base, name) = (workspace(), slug(&repo));
        let program_dir = base
            .join("target")
            .join(&name)
            .join("from-release")
            .join("app");
        write(&program_dir.join("vodka.exe"), b"MZ");
        write(
            &program_dir.join("launcher-config.json"),
            quoted(&program_dir.join("vodka.exe")).as_bytes(),
        );
        write(
            &base.join("cache").join(&name).join("shaders").join("a.bin"),
            &[3; 9000],
        );
        write(&base.join("cache").join("github").join("l.json"), b"list");
        write(&base.join("data").join(&name).join("save.dat"), b"save");
        record_rust_install(
            &repo,
            &RustInstall {
                executable: Some(Path::new("from-release").join("app").join("vodka.exe")),
                victory: false,
            },
        )
        .unwrap();
        let p = Project {
            repo,
            custom: true,
            ..test_project()
        };
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        app.saved.custom = vec![p.clone()];
        let key = app.dvr_port_of(&p).unwrap().key();
        write(
            &base.join("dvr-mods").join(&key).join("menu.json"),
            quoted(&program_dir.join("menu.dll")).as_bytes(),
        );
        Some(Fixture {
            app,
            p,
            name,
            base,
            root,
            key,
        })
    }

    impl Fixture {
        fn wait(&mut self) {
            let started = Instant::now();
            while self.app.job.lock().unwrap().running || !self.settled() {
                self.app.settle_move();
                std::thread::sleep(std::time::Duration::from_millis(5));
                assert!(started.elapsed().as_secs() < 60);
            }
            let j = self.app.job.lock().unwrap();
            assert!(!j.failed, "{:?}", j.log);
        }

        fn settled(&self) -> bool {
            self.app.turns.lock().unwrap().is_empty() && !self.app.healing.load(Ordering::SeqCst)
        }

        fn whole_at(&self, port: &Path, main: &Path) {
            assert_eq!(port_base(&self.p.repo), port);
            assert_eq!(workspace(), main);
            assert_eq!(
                project_cache(&self.p.repo),
                port.join("cache").join(&self.name)
            );
            assert!(project_cache(&self.p.repo)
                .join("shaders")
                .join("a.bin")
                .is_file());
            let found = self.app.dvr_port_of(&self.p).unwrap();
            assert!(found.exe.starts_with(port) && found.exe.is_file());
            assert_eq!(
                read(&found.exe_dir().join("launcher-config.json")),
                quoted(&found.exe)
            );
            assert_eq!(
                read(&main.join("dvr-mods").join(found.key()).join("menu.json")),
                quoted(&found.exe_dir().join("menu.dll"))
            );
            assert_eq!(
                read(&main.join("data").join(&self.name).join("save.dat")),
                "save"
            );
            assert!(self.app.saved.open_move.is_none());
        }
    }

    fn port_there_and_back(mut f: Fixture) {
        let (p, base) = (f.p.clone(), f.base.clone());
        assert!(f.app.offline_port(&p.repo).is_none());
        let drive = f.root.join("drive");
        f.app
            .move_port(&p, &drive.display().to_string(), false)
            .unwrap();
        assert!(f.app.moving());
        assert!(f.app.move_port(&p, "x", false).is_err());
        f.wait();
        let new = drive.join(crate::brand::FOLDER);
        f.whole_at(&new, &base);
        assert!(!base.join("target").join(&f.name).exists());
        assert!(!base.join("cache").join(&f.name).exists());
        assert!(!base.join("dvr-mods").join(&f.key).exists());
        assert!(base.join("cache").join("github").join("l.json").is_file());
        assert_eq!(f.app.saved.last_place, new.display().to_string());
        assert_eq!(f.app.job.lock().unwrap().stage, "Moved: ready to play");
        let sizes = f.app.storage_ask().view();
        let row = sizes
            .projects
            .iter()
            .find(|row| row.repo == p.repo)
            .unwrap();
        assert_eq!((row.cache, row.saves), (9000, 4));
        assert_eq!(row.place, new.display().to_string());

        f.app
            .move_port(&p, &base.display().to_string(), false)
            .unwrap();
        f.wait();
        assert!(f.app.saved.port_places.is_empty());
        f.whole_at(&base, &base);
        assert_eq!(f.app.dvr_port_of(&p).unwrap().key(), f.key);
        assert!(!new.exists());
    }

    #[test]
    fn a_port_moves_on_one_drive_and_back() {
        if let Some(f) = fixture("DVR_TEST_MOVE_PORT", "a_port_moves_on_one_drive_and_back") {
            port_there_and_back(f);
        }
    }

    #[test]
    fn a_port_moves_to_another_drive_and_back() {
        if let Some(f) = fixture(
            "DVR_TEST_COPY_PORT",
            "a_port_moves_to_another_drive_and_back",
        ) {
            std::env::set_var("DVR_TEST_MOVE_COPIES", "1");
            port_there_and_back(f);
        }
    }

    fn everything_moves(mut f: Fixture) {
        let old = f.base.clone();
        let new = f.root.join("big").join(crate::brand::FOLDER);
        std::fs::create_dir_all(new.join("cache").join("github")).unwrap();
        write(&new.join("cache").join("github").join("l.json"), b"older");
        let place = f.root.join("away").join(crate::brand::FOLDER);
        f.app
            .saved
            .port_places
            .insert("other/port".into(), place.display().to_string());
        f.app.refresh_homes();
        f.app
            .choose_install_dir(crate::places::folder_for(&f.root.join("big")))
            .unwrap();
        let wait = f.app.pending_move.take().unwrap();
        assert_eq!((&wait.old, &wait.new, wait.what), (&old, &new, What::Main));
        f.app.move_all(&wait).unwrap();
        f.wait();
        f.whole_at(&new, &new);
        assert_eq!(f.app.saved.install_dir, new.display().to_string());
        assert_eq!(f.app.saved.cache_dir, "");
        assert_eq!(port_base("other/port"), place);
        assert_eq!(
            read(&new.join("cache").join("github").join("l.json")),
            "list"
        );
        for part in places::PARTS {
            assert!(!old.join(part).exists(), "{part}");
        }
        f.app.choose_install_dir(default_workspace()).unwrap();
        let wait = f.app.pending_move.take().unwrap();
        f.app.move_all(&wait).unwrap();
        f.wait();
        f.whole_at(&old, &old);
        assert_eq!(f.app.saved.install_dir, "");
        assert_eq!(f.app.dvr_port_of(&f.p).unwrap().key(), f.key);
    }

    #[test]
    fn the_whole_folder_moves_on_one_drive_and_back() {
        if let Some(f) = fixture(
            "DVR_TEST_MOVE_ALL",
            "the_whole_folder_moves_on_one_drive_and_back",
        ) {
            everything_moves(f);
        }
    }

    #[test]
    fn the_whole_folder_moves_to_another_drive_and_back() {
        if let Some(f) = fixture(
            "DVR_TEST_COPY_ALL",
            "the_whole_folder_moves_to_another_drive_and_back",
        ) {
            std::env::set_var("DVR_TEST_MOVE_COPIES", "1");
            everything_moves(f);
        }
    }

    #[test]
    fn the_cache_folder_moves_alone_and_joins_the_main_folder_later() {
        let Some(mut f) = fixture(
            "DVR_TEST_MOVE_CACHE",
            "the_cache_folder_moves_alone_and_joins_the_main_folder_later",
        ) else {
            return;
        };
        let old = f.base.clone();
        let new = f.root.join("big").join(crate::brand::FOLDER);
        write(
            &old.join("cache").join("their folder").join("x.txt"),
            b"theirs",
        );
        f.app.choose_cache_dir(new.join("cache")).unwrap();
        let wait = f.app.pending_move.take().unwrap();
        assert_eq!(wait.what, What::Cache);
        f.app.move_all(&wait).unwrap();
        f.wait();
        assert_eq!(project_cache(&f.p.repo), new.join("cache").join(&f.name));
        assert!(old.join("cache").join("their folder").is_dir());
        assert!(old.join("cache").join("github").is_dir());
        assert!(!old.join("cache").join(&f.name).exists());
        assert_eq!(port_base(&f.p.repo), old);

        f.app.choose_install_dir(new.clone()).unwrap();
        let wait = f.app.pending_move.take().unwrap();
        f.app.move_all(&wait).unwrap();
        f.wait();
        assert_eq!(f.app.saved.cache_dir, "");
        f.whole_at(&new, &new);
        assert!(new
            .join("cache")
            .join("their folder")
            .join("x.txt")
            .is_file());
    }

    #[test]
    fn a_new_port_goes_to_the_chosen_drive_and_old_files_follow_it() {
        let Some(mut f) = fixture(
            "DVR_TEST_CHOOSE_PLACE",
            "a_new_port_goes_to_the_chosen_drive_and_old_files_follow_it",
        ) else {
            return;
        };
        let place = f.root.join("drive").display().to_string();
        let new = f.root.join("drive").join(crate::brand::FOLDER);
        assert!(!f.app.choose_place(&f.p.clone(), &place, true).unwrap());
        assert_eq!(port_base(&f.p.repo), f.base);
        let fresh = Project {
            repo: "test/fresh".into(),
            ..f.p.clone()
        };
        f.app.saved.custom.push(fresh.clone());
        let ask = f.app.places_ask(Some(&fresh.repo)).unwrap();
        assert!(!ask.installed && ask.current == f.base);
        assert!(!f.app.choose_place(&fresh, &place, true).unwrap());
        assert_eq!(
            target_dir(&fresh.repo),
            new.join("target").join(slug(&fresh.repo))
        );
        assert_eq!(f.app.saved.last_place, new.display().to_string());
        let game = f.root.join("game");
        f.app.saved.game_dir = game.display().to_string();
        assert!(f
            .app
            .choose_place(&fresh, &game.join("inside").display().to_string(), true)
            .is_err());
        write(&project_cache(&fresh.repo).join("old.bin"), b"old");
        let other = f.root.join("other").display().to_string();
        assert!(!f.app.choose_place(&fresh, &other, false).unwrap());
        assert_eq!(port_base(&fresh.repo), new);
        f.app.move_port(&fresh, &other, false).unwrap();
        f.wait();
        assert_eq!(
            port_base(&fresh.repo),
            f.root.join("other").join(crate::brand::FOLDER)
        );
        assert!(project_cache(&fresh.repo).join("old.bin").is_file());
    }

    fn interrupted(f: &mut Fixture, copies: bool, switched: bool) -> PathBuf {
        let new = f.root.join("drive").join(crate::brand::FOLDER);
        let steps: Vec<Step> = ["target", "cache"]
            .iter()
            .map(|part| {
                Step::new(
                    f.base.join(part).join(&f.name),
                    new.join(part).join(&f.name),
                )
            })
            .collect();
        let names = f.app.renamed_ports(&steps);
        let renames = App::renames_in(&f.base, &names);
        let roots = vec![f.base.join("dvr-mods"), new.join("target").join(&f.name)];
        f.app.saved.open_move = Some(OpenMove {
            repo: Some(f.p.repo.clone()),
            steps: as_pairs(&steps),
            moved: as_pairs(&fresh_parts(&steps)),
            names: names.clone(),
            renames: as_pairs(&renames),
            roots: roots
                .iter()
                .map(|root| root.display().to_string())
                .collect(),
            switched,
        });
        let _ = places::carry(
            &steps,
            copies,
            &Watch {
                stop: &|| false,
                moved: &|_, _| {},
            },
        )
        .unwrap();
        places::rewrite(
            &Rewrite::new(&steps, &names),
            &roots,
            &renames,
            &f.base.join("trash"),
        )
        .unwrap();
        if switched {
            f.app
                .saved
                .port_places
                .insert(project_key(&f.p.repo), new.display().to_string());
        }
        f.app.refresh_homes();
        new
    }

    #[test]
    fn a_move_cut_off_before_the_switch_is_undone_at_the_next_start() {
        let Some(mut f) = fixture(
            "DVR_TEST_CUT_BEFORE",
            "a_move_cut_off_before_the_switch_is_undone_at_the_next_start",
        ) else {
            return;
        };
        let base = f.base.clone();
        for copies in [true, false] {
            let new = interrupted(&mut f, copies, false);
            f.app.heal_move();
            f.wait();
            f.whole_at(&base, &base);
            assert!(!new.join("target").join(&f.name).exists());
            assert!(!new.join("cache").join(&f.name).exists());
        }
    }

    #[test]
    fn a_move_cut_off_after_the_switch_only_clears_the_old_copy() {
        let Some(mut f) = fixture(
            "DVR_TEST_CUT_AFTER",
            "a_move_cut_off_after_the_switch_only_clears_the_old_copy",
        ) else {
            return;
        };
        let base = f.base.clone();
        let new = interrupted(&mut f, true, true);
        assert!(base.join("target").join(&f.name).exists());
        f.app.heal_move();
        f.wait();
        f.whole_at(&new, &base);
        assert!(!base.join("target").join(&f.name).exists());
        assert!(!base.join("cache").join(&f.name).exists());
    }

    #[test]
    fn a_failed_move_leaves_everything_where_it_was() {
        let Some(mut f) = fixture(
            "DVR_TEST_MOVE_TAKEN",
            "a_failed_move_leaves_everything_where_it_was",
        ) else {
            return;
        };
        let base = f.base.clone();
        let new = f.root.join("drive").join(crate::brand::FOLDER);
        let theirs = new
            .join("target")
            .join(&f.name)
            .join("from-release")
            .join("app")
            .join("vodka.exe");
        write(&theirs, b"another");
        let p = f.p.clone();
        f.app
            .move_port(&p, &new.display().to_string(), false)
            .unwrap();
        let started = Instant::now();
        while f.app.job.lock().unwrap().running || !f.settled() {
            f.app.settle_move();
            std::thread::sleep(std::time::Duration::from_millis(5));
            assert!(started.elapsed().as_secs() < 60);
        }
        assert!(f.app.job.lock().unwrap().failed);
        assert_eq!(read(&theirs), "another");
        f.whole_at(&base, &base);
    }
}
