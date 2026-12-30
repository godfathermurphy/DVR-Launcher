use super::*;
use crate::auto_tune::{self as tune, Measured, Record};
use crate::goals::{self, Applied, Files, Goal, Line, Now, Pc, Place, Step, Table, Wrote};
use crate::larp_settings as ini;
use std::cell::RefCell;
use std::collections::BTreeMap;

#[derive(Deserialize, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Taken {
    pub key: String,
    pub to: String,
}

struct Here {
    repo: String,
    inputs: TuneInputs,
    text: Option<String>,
    record: Record,
    last: Option<Applied>,
    measured: Option<Measured>,
    hdr: Option<bool>,
    series_s: bool,
    console_chosen: bool,
    budget: bool,
    look: Option<String>,
    seen: RefCell<BTreeMap<String, String>>,
}

const FIXED: &str = "fixed";
const AUTO: &str = "auto";
const NO_LOOK: &str = "none";

fn console_word(series_s: bool) -> &'static str {
    if series_s {
        "series-s"
    } else {
        "series-x"
    }
}

struct Known {
    sessions: Vec<crate::perf_check::Session>,
    runs: Vec<crate::virage::Entry>,
    players: Option<goals::Players>,
    version: Option<String>,
}

impl Here {
    fn read(&self, key: &str) -> String {
        match key {
            goals::BUDGET => return if self.budget { FIXED } else { AUTO }.to_owned(),
            goals::LOOK => return self.look.clone().unwrap_or_else(|| NO_LOOK.to_owned()),
            goals::CONSOLE => {
                let series_s = self
                    .inputs
                    .own
                    .as_ref()
                    .and_then(crate::port_settings::Own::series_s)
                    .unwrap_or(self.series_s);
                return console_word(series_s).to_owned();
            }
            _ => {}
        }
        let own = self.inputs.own.as_ref().and_then(|own| {
            own.tune_value(key).or_else(|| {
                let field = if own.owns(key) {
                    crate::whiskey::tune_field(key).filter(|_| own.follows_own_table())?
                } else {
                    key
                };
                own.value(field)
            })
        });
        own.unwrap_or_else(|| ini::current(self.text.as_deref().unwrap_or_default(), key))
    }

    fn value(&self, key: &str) -> String {
        if let Some(value) = self.seen.borrow().get(key) {
            return value.clone();
        }
        let value = self.read(key);
        self.seen.borrow_mut().insert(key.to_owned(), value.clone());
        value
    }

    fn pc(&self) -> Pc<'_> {
        Pc {
            facts: &self.inputs.facts,
            defs: &self.inputs.defs,
            measured: self.measured.as_ref(),
            hdr: self.hdr,
            own: self.inputs.own.as_ref(),
            look_ready: self.look.as_deref() == Some(NO_LOOK)
                || self
                    .last
                    .as_ref()
                    .is_some_and(|last| last.wrote.iter().any(|w| w.key == goals::LOOK)),
            budget_forced: self.budget,
        }
    }

    fn own_choice(&self, place: Place, field: &str, now: &str) -> bool {
        match place {
            Place::Game => false,
            Place::Look => false,
            Place::Dvr => {
                field == goals::BUDGET || (field == goals::CONSOLE && self.console_chosen)
            }
            Place::Own if field == goals::CONSOLE => false,
            Place::Own => self.inputs.own.as_ref().is_some_and(|own| {
                if own.follows_own_table() {
                    field == "frame_gen" && now.eq_ignore_ascii_case("off")
                } else {
                    !own.has_backup() && !now.is_empty() && !now.eq_ignore_ascii_case(ini::DEFAULT)
                }
            }),
        }
    }

    fn with_now<T>(&self, run: impl FnOnce(&Now<'_>) -> T) -> T {
        let value = |key: &str| self.value(key);
        let own_choice = |place: Place, field: &str, now: &str| self.own_choice(place, field, now);
        run(&Now {
            record: &self.record,
            last: self.last.as_ref(),
            value: &value,
            own_choice: &own_choice,
        })
    }

    fn plan(&self, goal: Goal) -> (Table, Vec<Line>) {
        self.with_now(|now| {
            let pc = self.pc();
            let table = goals::table(goal, &pc, &|key| now.base(key));
            let lines = goals::lines(&pc, now, &table);
            (table, lines)
        })
    }

    fn still(&self, wrote: &Wrote) -> bool {
        wrote.still(&self.record, &self.value(&wrote.key))
    }

    fn own_place(&self, field: &str) -> Option<&'static str> {
        self.inputs.own.as_ref()?.json_place(field)
    }

    fn since_play(&self, lines: &[Line], played: Option<u64>) -> Vec<Step> {
        let unplayed: Vec<&Wrote> = self
            .last
            .as_ref()
            .filter(|last| played.is_some_and(|at| at < last.at))
            .map(|last| last.wrote.iter().filter(|w| self.still(w)).collect())
            .unwrap_or_default();
        let after = |key: &str| {
            lines
                .iter()
                .find(|line| line.key == key)
                .map_or_else(|| self.value(key), |line| line.to.clone())
        };
        let changed = lines
            .iter()
            .filter(|line| unplayed.iter().all(|w| w.key != line.key))
            .map(|line| (&line.key, &line.from));
        unplayed
            .iter()
            .map(|w| (&w.key, &w.from))
            .chain(changed)
            .map(|(key, from)| Step {
                key: key.clone(),
                from: from.clone(),
                to: after(key),
            })
            .collect()
    }

    fn check(&self, table: &Table, lines: &[Line], known: &Known) -> goals::Check {
        let facts = &self.inputs.facts;
        let setup = self.setup(lines);
        let played = known
            .sessions
            .iter()
            .filter(|s| s.counts && s.test.is_none())
            .map(|s| s.at)
            .max();
        goals::check(
            &self.pc(),
            &setup,
            goals::load_of(&self.since_play(lines, played)),
            &table.missing,
            goals::Proof {
                sessions: &known.sessions,
                since: self.last.as_ref().map(|last| last.at),
                version: known.version.as_deref(),
                bench: goals::bench_change(&known.runs, &self.setup(&[]), &setup),
                cards: goals::cards_like(&facts.gpu, facts.vram_gb),
                players: known.players.clone(),
            },
        )
    }

    fn setup(&self, lines: &[Line]) -> goals::Setup {
        goals::setup(&|key| {
            lines
                .iter()
                .find(|line| line.key == key)
                .map_or_else(|| self.value(key), |line| line.to.clone())
        })
    }
}

fn graphics_value(graphics: Option<GraphicsSettings>) -> Value {
    serde_json::to_value(graphics).unwrap_or(Value::Null)
}

impl App {
    fn goal_here(&self, repo: &str) -> Result<Here, String> {
        let inputs = self.tune_inputs(repo)?;
        let text = inputs
            .path
            .as_deref()
            .and_then(|path| std::fs::read_to_string(path).ok());
        let measured = tune::read_measured(&tune::measured_path(&workspace(), &slug(repo)));
        let own_graphics = self
            .saved
            .project_launch
            .get(&project_key(repo))
            .is_some_and(|launch| launch.graphics.is_some());
        let graphics = self.saved.graphics_for(repo);
        let console_chosen = self.saved.console_chosen
            || own_graphics
            || super::project_state(repo).join(PRO_MARK).is_file();
        let series_s = if self.saved.console_chosen || own_graphics {
            graphics.series_s
        } else {
            tune::series_s_measured(&inputs.facts, measured.as_ref()).unwrap_or(graphics.series_s)
        };
        let look = self
            .project(repo)
            .ok()
            .and_then(|p| reshade_dir(&p).map(|dir| (dir, reshade_store(&p.repo))))
            .map(|(dir, store)| crate::reshade::state(&dir, &store))
            .filter(|state| state.installed && state.on)
            .map(|state| state.look.to_owned());
        Ok(Here {
            repo: repo.to_owned(),
            record: inputs
                .path
                .as_deref()
                .map(tune::read_record)
                .unwrap_or_default(),
            last: inputs.path.as_deref().and_then(goals::load),
            text,
            inputs,
            measured,
            hdr: crate::platform::hdr_on(),
            series_s,
            console_chosen,
            budget: graphics.runtime.stream_budget,
            look,
            seen: RefCell::default(),
        })
    }

    fn players_like(&self, p: &Project, gpu: &str) -> Option<goals::Players> {
        let aggregate = crate::bench::kept_aggregate(&workspace().join("bench"))?;
        let sessions = self.saved.play_stats.sessions(&project_key(&p.repo));
        let last = sessions.last();
        let view = crate::bench::community(
            Some(&aggregate),
            &crate::bench::project_key(&p.repo, !p.custom),
            build_identity(p).as_deref(),
            Some(gpu).filter(|gpu| !gpu.is_empty()),
            &crate::bench::Wanted {
                rt: last.and_then(|r| r.cfg.rt),
                up: last.and_then(|r| r.cfg.up.clone()),
                fg: last.and_then(|r| r.cfg.fg),
                run: last.and_then(|r| r.run.clone()),
            },
            std::env::consts::OS,
        );
        let class = view.classes.get(view.yours?)?;
        let bucket = class
            .rows
            .iter()
            .map(|row| &row.bucket)
            .find(|b| b.level != "none" && b.fps.as_ref().is_some_and(|fps| fps.med > 0.0))?;
        let fps = bucket.fps.as_ref()?;
        Some(goals::Players {
            fps: fps.med,
            count: fps.n.max(bucket.n),
        })
    }

    fn known(&self, here: &Here) -> Known {
        let p = self.project(&here.repo).ok();
        Known {
            sessions: crate::perf_check::load(&project_state(&here.repo)),
            runs: crate::virage::entries(&crate::virage::root(), &here.repo),
            players: p
                .as_ref()
                .and_then(|p| self.players_like(p, &here.inputs.facts.gpu)),
            version: p.and_then(|p| installed_version(&p.repo).or_else(|| build_identity(&p))),
        }
    }

    fn goal_result(&self, repo: &str) -> Option<goals::Outcome> {
        let applied = self
            .larp_settings_file(repo)
            .ok()
            .and_then(|path| goals::load(&path))?;
        let sessions = crate::perf_check::load(&project_state(repo));
        let runs = crate::virage::entries(&crate::virage::root(), repo);
        Some(goals::outcome(&applied, &sessions, &runs))
    }

    pub(super) fn goal_outcome(&self, repo: &str) -> Result<Value, String> {
        let p = self.project(repo)?;
        Ok(json!(self.goal_result(&p.repo)))
    }

    fn undo_kept(&self, repo: &str, here: &Here) -> bool {
        here.inputs.path.as_deref().is_some_and(|path| {
            tune::has_backup(path)
                || Self::budget_mark(Some(path)).is_some_and(|mark| mark.is_file())
        }) || here
            .inputs
            .own
            .as_ref()
            .is_some_and(crate::port_settings::Own::has_backup)
            || share::kept(repo)
    }

    pub(super) fn auto_tune_view(&self, repo: &str, beauty: bool) -> Result<Value, String> {
        let here = self.goal_here(repo)?;
        let goal = if beauty {
            Goal::Picture
        } else {
            Goal::Balanced
        };
        let (_, lines) = here.plan(goal);
        let facts = &here.inputs.facts;
        Ok(json!({
            "applies": here.inputs.larp,
            "gpu": facts.gpu,
            "vram_gb": facts.vram_gb,
            "ram_gb": facts.ram_gb,
            "threads": facts.threads,
            "display": facts.display,
            "changes": lines.iter().filter(|line| !line.mine).count(),
            "undo": self.undo_kept(repo, &here),
            "hdr": here.hdr,
            "fits": tune::fits(facts, here.hdr),
        }))
    }

    pub(super) fn goals_view(
        &self,
        repo: &str,
        asked: Option<(Goal, Vec<String>)>,
    ) -> Result<Value, String> {
        let here = self.goal_here(repo)?;
        let facts = &here.inputs.facts;
        let mut view = json!({
            "applies": here.inputs.larp,
            "own_settings": here.inputs.own.as_ref().map(crate::port_settings::Own::launcher),
            "gpu": facts.gpu,
            "vram_gb": facts.vram_gb,
            "ram_gb": facts.ram_gb,
            "threads": facts.threads,
            "display": facts.display,
            "playing": self.larp_game_running(repo),
        });
        if !here.inputs.larp {
            return Ok(view);
        }
        let known = self.known(&here);
        let goals: Vec<Value> = goals::GOALS
            .iter()
            .map(|goal| {
                let (table, lines) = here.plan(*goal);
                let chosen: Vec<Line> = lines
                    .iter()
                    .filter(|line| match &asked {
                        Some((of, keys)) if of == goal => keys.contains(&line.key),
                        _ => !line.mine,
                    })
                    .cloned()
                    .collect();
                let check = here.check(&table, &chosen, &known);
                json!({ "goal": goal, "lines": lines, "check": check })
            })
            .collect();
        let extra = json!({
            "goals": goals,
            "applied": here.last.as_ref().map(|last| last.goal),
            "undo": here.last.as_ref().is_some_and(|last| !last.wrote.is_empty()),
            "undo_old": self.undo_kept(repo, &here),
            "result": here.last.as_ref().map(|last| goals::outcome(last, &known.sessions, &known.runs)),
            "advice": tune::advice(facts, here.inputs.version, here.measured.as_ref(), &|key| here.value(key)),
            "hags_off": facts.hags_on == Some(false),
            "files": self.card_files_view(),
            "nvidia_cache": self.nv_cache_offered(repo),
        });
        if let (Some(view), Value::Object(extra)) = (view.as_object_mut(), extra) {
            view.extend(extra);
        }
        Ok(view)
    }

    fn goal_ready(&self, repo: &str) -> Result<(), String> {
        refuse_while_job(self.job_running().0)?;
        if self.larp_game_running(repo) {
            return Err(msg!(
                "Close the game first: it rewrites its settings while it runs."
            ));
        }
        Ok(())
    }

    fn graphics_before(&self, here: &Here) -> Option<GraphicsSettings> {
        let now = self
            .saved
            .project_launch
            .get(&project_key(&here.repo))
            .and_then(|launch| launch.graphics);
        let Some(last) = here.last.as_ref() else {
            return now;
        };
        let ours: Vec<&Wrote> = last
            .wrote
            .iter()
            .filter(|w| w.place == Place::Dvr && here.still(w))
            .collect();
        if ours.is_empty() {
            return now;
        }
        if graphics_value(now) == last.after.graphics {
            return serde_json::from_value(last.before.graphics.clone()).unwrap_or(now);
        }
        let mut graphics = now?;
        for wrote in ours {
            set_graphics(&mut graphics, &wrote.key, &wrote.from);
        }
        Some(graphics)
    }

    fn files_before(&self, here: &Here) -> Files {
        let own_now = here
            .inputs
            .own
            .as_ref()
            .and_then(|own| std::fs::read_to_string(&own.path).ok());
        let graphics = graphics_value(self.graphics_before(here));
        let Some(last) = here.last.as_ref() else {
            return Files {
                ini: here.text.clone(),
                own: own_now,
                graphics,
                look: here.look.clone(),
            };
        };
        let ours = |place: Place| -> Vec<&Wrote> {
            last.wrote
                .iter()
                .filter(|w| w.place == place && here.still(w))
                .collect()
        };
        let game: Vec<&str> = ours(Place::Game).iter().map(|w| w.key.as_str()).collect();
        let own: Vec<&str> = ours(Place::Own)
            .iter()
            .filter_map(|w| here.own_place(&w.field))
            .collect();
        Files {
            ini: goals::unwound(
                here.text.as_deref(),
                last.before.ini.as_deref(),
                last.after.ini.as_deref(),
                |now| goals::ini_back(now, last.before.ini.as_deref(), &game),
                !game.is_empty(),
            ),
            own: goals::unwound(
                own_now.as_deref(),
                last.before.own.as_deref(),
                last.after.own.as_deref(),
                |now| goals::json_back(now, last.before.own.as_deref(), &own),
                !own.is_empty(),
            ),
            graphics,
            look: ours(Place::Look)
                .first()
                .map(|w| w.from.clone())
                .or_else(|| here.look.clone()),
        }
    }

    fn put_look(&self, repo: &str, look: &str) -> Result<(), String> {
        let p = self.project(repo)?;
        match reshade_dir(&p) {
            Some(dir) => crate::reshade::set_look(&dir, &reshade_store(&p.repo), look),
            None => Ok(()),
        }
    }

    fn put_graphics(&mut self, repo: &str, graphics: Option<GraphicsSettings>) {
        self.launch_mut(repo).graphics = graphics;
        self.tidy_launch(repo);
    }

    pub(super) fn apply_goal(
        &mut self,
        repo: &str,
        goal: Goal,
        take: &[Taken],
    ) -> Result<(), String> {
        self.goal_ready(repo)?;
        let here = self.goal_here(repo)?;
        let path = here
            .inputs
            .path
            .clone()
            .filter(|_| here.inputs.larp)
            .ok_or_else(|| msg!("This port has no game settings file for DVR to change."))?;
        let (table, lines) = here.plan(goal);
        let lines: Vec<Line> = lines
            .into_iter()
            .filter(|line| {
                take.iter()
                    .any(|taken| taken.key == line.key && taken.to == line.to)
            })
            .collect();
        if lines.is_empty() {
            return Ok(());
        }
        let check = here.check(&table, &lines, &self.known(&here));
        let (was, setup) = (here.setup(&[]), here.setup(&lines));
        let before = self.files_before(&here);
        let pc = here.pc();
        let mut wrote: Vec<Wrote> = here
            .last
            .as_ref()
            .map(|last| {
                last.wrote
                    .iter()
                    .filter(|w| here.still(w))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let mut record = tune::read_record(&path);
        let mut text = here.text.clone().unwrap_or_default();
        let mut own_writes: Vec<(String, String)> = Vec::new();
        let mut own_back: Vec<&'static str> = Vec::new();
        let mut graphics = self.saved.graphics_for(repo);
        graphics.series_s = here.value(goals::CONSOLE) == console_word(true);
        let mut graphics_moved = false;
        let mut look = None;
        for line in &lines {
            if line.back {
                let Some(at) = wrote.iter().position(|w| w.key == line.key) else {
                    continue;
                };
                let gone = wrote.remove(at);
                match gone.place {
                    Place::Game => {
                        text = goals::ini_back(&text, before.ini.as_deref(), &[&gone.key]);
                    }
                    Place::Own => own_back.extend(here.own_place(&gone.field)),
                    Place::Dvr => {
                        set_graphics(&mut graphics, &gone.key, &gone.from);
                        graphics_moved = true;
                    }
                    Place::Look => look = Some(gone.from.clone()),
                }
                forget(&mut record, &gone);
                continue;
            }
            let Some(target) = pc.target(&line.key, &line.to) else {
                continue;
            };
            match target.place {
                Place::Game => {
                    let section = if pc.untested(&line.key) {
                        ini::Section::Untested
                    } else {
                        ini::Section::Picture
                    };
                    text = ini::set(&text, &line.key, &target.raw, section);
                }
                Place::Own => own_writes.push((target.field.clone(), target.raw.clone())),
                Place::Dvr => {
                    set_graphics(&mut graphics, &line.key, &line.to);
                    graphics_moved = true;
                }
                Place::Look => look = Some(target.raw.clone()),
            }
            let mark = goals::mark(target.place, &line.key, &target.field);
            match wrote.iter_mut().find(|w| w.key == line.key) {
                Some(entry) => entry.to.clone_from(&line.to),
                None => wrote.push(Wrote {
                    key: line.key.clone(),
                    place: target.place,
                    field: target.field,
                    from: line.from.clone(),
                    to: line.to.clone(),
                    mine: record.mine.contains(&mark),
                    set: record.set.get(&mark).cloned(),
                }),
            }
            record.mine.remove(&mark);
            record.set.insert(mark, line.to.clone());
        }
        let exe = self.project(repo).ok().as_ref().and_then(dev_program);
        if exe.as_deref().is_some_and(ini::reads_old_names) {
            text = ini::old_spelling(&text);
        }
        let game_moved = here.text.as_deref().unwrap_or_default() != text;
        if let Some(own) = here
            .inputs
            .own
            .as_ref()
            .filter(|_| !(own_writes.is_empty() && own_back.is_empty()))
        {
            let now = std::fs::read_to_string(&own.path).ok();
            let g = self.saved.graphics_for(repo);
            own.seed(g.series_s, g.runtime.skip_intro);
            let written = write_own(own, before.own.as_deref(), &own_back, &own_writes);
            if let Err(error) = written {
                let _ = put_text(&own.path, now.as_deref());
                return Err(error);
            }
        }
        let after = Files {
            ini: if game_moved {
                Some(text.clone())
            } else {
                here.text.clone()
            },
            own: here
                .inputs
                .own
                .as_ref()
                .and_then(|own| std::fs::read_to_string(&own.path).ok()),
            graphics: if graphics_moved {
                graphics_value(Some(graphics))
            } else {
                graphics_value(
                    self.saved
                        .project_launch
                        .get(&project_key(repo))
                        .and_then(|launch| launch.graphics),
                )
            },
            look: look.clone().or_else(|| here.look.clone()),
        };
        let expected = Some(&check.frames)
            .filter(|frames| frames.source == goals::Seen::Same)
            .and_then(|frames| frames.from.zip(frames.to))
            .map(|(from, to)| [from, to]);
        goals::save(
            &path,
            &Applied {
                goal,
                at: crate::perf_check::now() as u64,
                wrote,
                before,
                after,
                was,
                setup,
                expected,
            },
        )
        .map_err(|e| e.to_string())?;
        if game_moved {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            ini::write(&path, &text).map_err(|e| e.to_string())?;
        }
        tune::write_record(&path, &record).map_err(|e| e.to_string())?;
        if graphics_moved {
            self.put_graphics(repo, Some(graphics));
        }
        if let Some(look) = look {
            self.put_look(repo, &look)?;
        }
        if let Some(mut measured) = here.measured.filter(tune::takes_a_step) {
            measured.stepped = true;
            tune::write_measured(&tune::measured_path(&workspace(), &slug(repo)), &measured);
        }
        self.saved.auto_tune_off = false;
        Ok(())
    }

    pub(super) fn undo_goal(&mut self, repo: &str) -> Result<Value, String> {
        self.goal_ready(repo)?;
        let here = self.goal_here(repo)?;
        let (Some(path), Some(last)) = (here.inputs.path.clone(), here.last.as_ref()) else {
            return Err(msg!(
                "There is nothing to undo: DVR has not changed these settings."
            ));
        };
        let before = self.files_before(&here);
        let ours: Vec<&Wrote> = last.wrote.iter().filter(|w| here.still(w)).collect();
        let kept: Vec<&str> = last
            .wrote
            .iter()
            .filter(|w| !here.still(w))
            .map(|w| w.key.as_str())
            .collect();
        let touched = |place: Place| ours.iter().any(|w| w.place == place);
        if touched(Place::Own) {
            if let Some(own) = here.inputs.own.as_ref() {
                put_text(&own.path, before.own.as_deref()).map_err(|e| e.to_string())?;
            }
        }
        if touched(Place::Game) {
            put_text(&path, before.ini.as_deref()).map_err(|e| e.to_string())?;
        }
        let mut record = tune::read_record(&path);
        for wrote in &ours {
            forget(&mut record, wrote);
        }
        tune::write_record(&path, &record).map_err(|e| e.to_string())?;
        if touched(Place::Dvr) {
            let graphics = serde_json::from_value(before.graphics.clone()).unwrap_or_default();
            self.put_graphics(repo, graphics);
        }
        if touched(Place::Look) {
            self.put_look(repo, before.look.as_deref().unwrap_or(NO_LOOK))?;
        }
        std::fs::remove_file(goals::path(&path)).map_err(|e| e.to_string())?;
        Ok(json!({ "kept": kept }))
    }
}

fn write_own(
    own: &crate::port_settings::Own,
    before: Option<&str>,
    back: &[&str],
    writes: &[(String, String)],
) -> Result<(), String> {
    if !back.is_empty() {
        let text = std::fs::read_to_string(&own.path).unwrap_or_default();
        tune::write_atomic(&own.path, &goals::json_back(&text, before, back))
            .map_err(|e| e.to_string())?;
    }
    writes
        .iter()
        .try_for_each(|(field, raw)| own.save(field, raw))
}

fn set_graphics(graphics: &mut GraphicsSettings, key: &str, value: &str) {
    match key {
        goals::CONSOLE => graphics.series_s = value == console_word(true),
        goals::BUDGET => graphics.runtime.stream_budget = value == FIXED,
        _ => {}
    }
}

fn forget(record: &mut Record, wrote: &Wrote) {
    let mark = wrote.mark();
    if wrote.mine {
        record.mine.insert(mark.clone());
    }
    match &wrote.set {
        Some(set) => record.set.insert(mark, set.clone()),
        None => record.set.remove(&mark),
    };
}

fn put_text(path: &Path, text: Option<&str>) -> std::io::Result<()> {
    match text {
        Some(text) => tune::write_atomic(path, text),
        None => match std::fs::remove_file(path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        },
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::system::{Gpu, SystemInfo, Vendor};

    const MANDY: &str = "ProjectLeonida/mandy";
    const LARP: &str = "larpcity/larp";
    const MINE: &str = "\u{feff}[picture]\r\nupscaler = dlss ; best for me\r\nupscaler_mode = quality\r\ntexture_detail = full\r\nframe_generation = 2x\r\n\r\n[untested]\r\ngrass_lod = 1\r\n";
    const OWN: &str =
        "{\n  \"console\": \"series-x\",\n  \"skip_intro\": \"on\",\n  \"note\": 7\n}";

    fn app(root: &Path, repo: &str, program: &str, vram_gb: f64) -> (App, PathBuf) {
        std::env::set_var("LOCALAPPDATA", root.join("Local"));
        std::env::set_var("APPDATA", root.join("Roaming"));
        crate::launcher::set_install_dir(root.join("workspace").to_str().unwrap());
        let installed = target_dir(repo);
        std::fs::create_dir_all(&installed).unwrap();
        let names: Vec<String> = crate::larp_schema::mandy()
            .iter()
            .cloned()
            .chain(ini::static_defs())
            .map(|def| def.key)
            .collect();
        std::fs::write(installed.join(program), format!("MZ {}", names.join(" "))).unwrap();
        record_rust_install(
            repo,
            &RustInstall {
                executable: Some(PathBuf::from(program)),
                victory: true,
            },
        )
        .unwrap();
        let app = App::without_background(
            crate::notify::Ctx::new(|| {}),
            Saved {
                custom: vec![Project {
                    name: "Port".into(),
                    repo: repo.into(),
                    ..test_project()
                }],
                ..Saved::default()
            },
        );
        *app.system.lock().unwrap() = Some(SystemInfo {
            gpus: vec![Gpu {
                name: "NVIDIA GeForce RTX 5050".into(),
                vendor: Vendor::Nvidia,
                vram_gb: Some(vram_gb),
            }],
            ram_gb: Some(32.0),
            cpu_cores: Some(20),
            ..SystemInfo::default()
        });
        let settings = app.larp_settings_file(repo).unwrap();
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, MINE).unwrap();
        (app, settings)
    }

    fn lines(app: &App, repo: &str, goal: &str) -> Vec<Value> {
        app.goals_view(repo, None).unwrap()["goals"]
            .as_array()
            .unwrap()
            .iter()
            .find(|plan| plan["goal"] == json!(goal))
            .unwrap()["lines"]
            .as_array()
            .unwrap()
            .clone()
    }

    fn line(lines: &[Value], key: &str) -> Value {
        lines
            .iter()
            .find(|line| line["key"] == json!(key))
            .cloned()
            .unwrap_or_else(|| panic!("{key} is not in {lines:?}"))
    }

    fn chosen(lines: &[Value]) -> Vec<Taken> {
        lines
            .iter()
            .filter(|line| line["mine"] == json!(false))
            .map(|line| serde_json::from_value(line.clone()).unwrap())
            .collect()
    }

    fn read(path: &Path) -> String {
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn a_goal_changes_only_the_chosen_lines_and_undo_is_byte_for_byte() {
        let Some(root) = crate::launcher::parallel_install_tests::in_own_process(
            "DVR_TEST_GOALS_ROOT",
            "launcher::actions::goals::tests::a_goal_changes_only_the_chosen_lines_and_undo_is_byte_for_byte",
        ) else {
            return;
        };
        let (mut app, settings) = app(&root, MANDY, "leonida.exe", 8.0);
        let own = crate::mandy_settings::config_path();
        std::fs::write(&own, OWN).unwrap();
        for key in ["upscaler", "upscaler_mode", "frame_generation"] {
            let mut record = tune::read_record(&settings);
            record.set.insert(key.into(), ini::current(MINE, key));
            tune::write_record(&settings, &record).unwrap();
        }
        tune::mark_mine(&settings, "texture_detail");
        let record = read(&tune::record_path(&settings));

        let view = app.goals_view(MANDY, None).unwrap();
        assert_eq!(view["applies"], json!(true), "{view}");
        assert_eq!(view["own_settings"], json!("Mandy"));
        assert_eq!(view["goals"].as_array().unwrap().len(), 3);
        assert_eq!(
            (&view["undo"], &view["result"]),
            (&json!(false), &Value::Null)
        );
        let found = lines(&app, MANDY, "performance");
        assert_eq!(line(&found, "texture_detail")["mine"], json!(true));
        assert_eq!(line(&found, "upscaler_mode")["mine"], json!(false));
        assert_eq!(line(&found, "console")["from"], json!("series-x"));
        assert!(found.iter().all(|l| l["key"] != json!("frame_generation")));

        app.apply_goal(MANDY, Goal::Performance, &chosen(&found))
            .unwrap();
        let now = read(&settings);
        let is = |key: &str| ini::current(&now, key);
        assert_eq!(is("upscaler_mode"), "performance");
        assert_eq!(is("crowd_density"), "65%");
        assert_eq!(is("texture_detail"), "full", "the player's own pick");
        assert_eq!(is("frame_generation"), "2x");
        assert!(now.contains("; best for me"));
        let launch: Value = serde_json::from_str(&read(&own)).unwrap();
        assert_eq!(launch["console"], json!("series-s"));
        assert_eq!(launch["note"], json!(7));
        let view = app.goals_view(MANDY, None).unwrap();
        assert_eq!(view["applied"], json!("performance"));
        assert_eq!(view["undo"], json!(true));
        assert_eq!(view["undo_old"], json!(false));
        assert_eq!(view["result"]["kind"], json!("waiting"));
        let left = lines(&app, MANDY, "performance");
        assert_eq!(
            left.len(),
            1,
            "only the player's own line is left: {left:?}"
        );

        let next = lines(&app, MANDY, "picture");
        assert_eq!(line(&next, "crowd_density")["back"], json!(true));
        assert_eq!(line(&next, "upscaler_mode")["to"], json!("quality"));
        app.apply_goal(MANDY, Goal::Picture, &chosen(&next))
            .unwrap();
        assert!(!ini::has(&read(&settings), "crowd_density"));
        let done = app.undo_goal(MANDY).unwrap();
        assert_eq!(done["kept"], json!([]));
        assert_eq!(read(&settings), MINE);
        assert_eq!(read(&own), OWN);
        assert_eq!(read(&tune::record_path(&settings)), record);
        assert!(!goals::path(&settings).exists());
        assert!(app.undo_goal(MANDY).is_err());

        let found = lines(&app, MANDY, "performance");
        app.apply_goal(MANDY, Goal::Performance, &chosen(&found))
            .unwrap();
        app.set_larp_settings(MANDY, &[("upscaler_mode".into(), "balanced".into())])
            .unwrap();
        let done = app.undo_goal(MANDY).unwrap();
        assert_eq!(done["kept"], json!(["upscaler_mode"]));
        let now = read(&settings);
        assert_eq!(ini::current(&now, "upscaler_mode"), "balanced");
        assert!(!ini::has(&now, "crowd_density"));
        assert_eq!(read(&own), OWN);

        std::fs::remove_file(&settings).unwrap();
        std::fs::remove_file(&own).unwrap();
        let found = lines(&app, MANDY, "balanced");
        app.apply_goal(MANDY, Goal::Balanced, &chosen(&found))
            .unwrap();
        assert!(settings.is_file());
        app.undo_goal(MANDY).unwrap();
        assert!(!settings.exists() && !own.exists());
    }

    #[test]
    fn a_port_without_its_own_launcher_gets_its_console_back_too() {
        let Some(root) = crate::launcher::parallel_install_tests::in_own_process(
            "DVR_TEST_GOALS_LARP_ROOT",
            "launcher::actions::goals::tests::a_port_without_its_own_launcher_gets_its_console_back_too",
        ) else {
            return;
        };
        let (mut app, settings) = app(&root, LARP, "larp.exe", 16.0);
        let console = |app: &App| app.saved.graphics_for(LARP).series_s;
        let own = |app: &App| {
            app.saved
                .project_launch
                .get(&project_key(LARP))
                .and_then(|launch| launch.graphics)
        };
        assert!(own(&app).is_none());
        let found = lines(&app, LARP, "performance");
        assert_eq!(line(&found, "console")["from"], json!("series-x"));
        assert_eq!(line(&found, "console")["mine"], json!(false));
        app.apply_goal(LARP, Goal::Performance, &chosen(&found))
            .unwrap();
        assert!(own(&app).is_some() && console(&app));
        assert!(lines(&app, LARP, "performance")
            .iter()
            .all(|l| l["key"] != json!("console")));
        app.undo_goal(LARP).unwrap();
        assert!(own(&app).is_none());
        assert_eq!(read(&settings), MINE);

        let mut picked = app.saved.graphics_for(LARP);
        picked.series_s = false;
        app.launch_mut(LARP).graphics = Some(picked);
        let found = lines(&app, LARP, "performance");
        assert_eq!(line(&found, "console")["mine"], json!(true));

        let checked = app
            .goals_view(LARP, Some((Goal::Performance, vec!["console".into()])))
            .unwrap();
        let plan = checked["goals"]
            .as_array()
            .unwrap()
            .iter()
            .find(|plan| plan["goal"] == json!("performance"))
            .unwrap()
            .clone();
        assert_eq!(plan["check"]["frames"]["source"], json!("none"));
        assert_eq!(plan["check"]["frames"]["from"], Value::Null);
        assert_eq!(
            app.auto_tune_view(LARP, true).unwrap()["applies"],
            json!(true)
        );
    }

    #[test]
    fn a_port_dvr_cannot_write_says_so() {
        let Some(root) = crate::launcher::parallel_install_tests::in_own_process(
            "DVR_TEST_GOALS_OTHER_ROOT",
            "launcher::actions::goals::tests::a_port_dvr_cannot_write_says_so",
        ) else {
            return;
        };
        let (mut app, _) = app(&root, "someone/victory", "victory.exe", 8.0);
        let view = app.goals_view("someone/victory", None).unwrap();
        assert_eq!(view["applies"], json!(false), "{view}");
        assert!(view.get("goals").is_none());
        let taken = [Taken {
            key: "upscaler_mode".into(),
            to: "performance".into(),
        }];
        assert!(app
            .apply_goal("someone/victory", Goal::Performance, &taken)
            .is_err());
    }
}
