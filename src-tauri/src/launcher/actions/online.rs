use super::*;
use crate::dvr_mod_install::{Job as ModJob, Port};
use crate::online::session::{self, Base, Newest, PlaceData, Session};
use crate::online::{self, adapter, invite, ready, switch, Want};

type States = Vec<(String, Option<bool>)>;

static READIED: std::sync::Mutex<Option<(String, States)>> = std::sync::Mutex::new(None);

fn put_back(port: &Port, before: &[(String, Option<bool>)]) {
    let set = |on: bool| {
        for (id, _) in before.iter().filter(|(_, was)| *was == Some(on)) {
            let _ = crate::dvr_mod_engine::set_on(id, port, on);
        }
    };
    set(false);
    set(true);
}

fn safe_version(text: &str) -> String {
    text.split_whitespace()
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "._+-".contains(*c))
        .take(32)
        .collect()
}

fn installed_of(port: &Port, id: &str) -> Option<crate::dvr_mod_install::Installed> {
    let recipe = crate::dvr_mod_recipes::recipe(id)?;
    crate::dvr_mod_install::read_manifest(&port.key(), id)
        .or_else(|| crate::dvr_mod_install::found_in_place(recipe, port))
}

fn haves(port: &Port) -> Vec<ready::Have> {
    let mods = port.mods_dirs();
    let outside = adapter::ADAPTERS
        .iter()
        .filter(|a| !a.in_catalog() && a.found_outside(&mods))
        .map(|a| ready::Have {
            id: a.id.to_owned(),
            version: String::new(),
            off: false,
        });
    crate::dvr_mod_recipes::recipes()
        .iter()
        .filter_map(|r| {
            let m = installed_of(port, &r.id)?;
            let version = if m.tag == "found" {
                String::new()
            } else {
                safe_version(m.version.as_deref().unwrap_or(&m.tag))
            };
            Some(ready::Have {
                id: r.id.clone(),
                version,
                off: m.off,
            })
        })
        .chain(outside)
        .collect()
}

fn place(port: &Port, id: &str) -> PlaceData {
    let files = installed_of(port, id).map(|m| m.files).unwrap_or_default();
    let mods = adapter::Place::for_port(port, &files);
    PlaceData {
        local: std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
        mods,
        files,
    }
}

fn job_view(port: &Port, id: &str) -> Value {
    let key = crate::dvr_mod_engine::job_key(&port.key(), id);
    let job = crate::dvr_mod_install::JOBS
        .lock()
        .unwrap()
        .get(&key)
        .cloned();
    let progress = crate::dvr_mod_engine::progress_of(&key);
    let state = match &job {
        None => "none",
        Some(ModJob::Running) => "running",
        Some(ModJob::Ready { .. }) => "confirm",
        Some(ModJob::Done) => "done",
        Some(ModJob::Failed { .. }) => "failed",
    };
    json!({
        "state": state,
        "error": match &job { Some(ModJob::Failed { error }) => Some(error.clone()), _ => None },
        "done": progress.as_ref().map(|p| p.done),
        "total": progress.as_ref().map(|p| p.total),
    })
}

fn report_view(report: &ready::Report, port: Option<&Port>) -> Value {
    let items: Vec<Value> = report
        .items
        .iter()
        .map(|item| {
            let mut v = json!(item);
            if let (Some(port), Some(_)) = (port, item.fix) {
                let target = match item.what {
                    ready::What::OtherOnline => None,
                    _ => Some(item.id.as_str()),
                };
                if let Some(id) = target {
                    v["job"] = job_view(port, id);
                }
            }
            v
        })
        .collect();
    json!({ "items": items, "blocked": report.blocked, "ready": report.ready })
}

fn invite_view(decoded: &invite::Decoded) -> Value {
    let i = &decoded.invite;
    json!({
        "adapter": i.game_mod,
        "name": adapter::by_id(i.game_mod).map(|a| a.name),
        "protocol": i.protocol,
        "version": i.version,
        "line": i.token.line(),
        "password": i.token.password(),
        "auto": adapter::by_id(i.game_mod).is_some_and(|a| a.joins_by_itself(&i.token)),
        "game": i.game,
        "family": i.family,
        "host": i.host,
        "mods": i.mods.iter().map(|(id, v)| json!({ "id": id, "version": v })).collect::<Vec<_>>(),
        "skipped": decoded.skipped,
    })
}

fn refused(r: invite::Refused) -> String {
    format!("online.invite.{}", r.word())
}

impl App {
    fn online_port(&self, repo: &str) -> Result<Port, String> {
        self.dvr_port(repo)?
            .ok_or_else(|| "online.no_mods".to_string())
    }

    fn online_here(&self, port: Option<&Port>) -> ready::Here {
        ready::Here {
            game: online::game_build(Path::new(self.saved.game_dir.trim())),
            family: port.map(|p| p.family),
            mods: port.map(haves).unwrap_or_default(),
        }
    }

    fn online_versions(
        &self,
        repo: &str,
        port: &Port,
        id: &str,
    ) -> (String, String, Option<String>, Option<String>) {
        let port_version = installed_version(repo).unwrap_or_default();
        let mod_version = installed_of(port, id)
            .map(|m| safe_version(m.version.as_deref().unwrap_or(&m.tag)))
            .unwrap_or_default();
        let port_previous = previous::previous_commit(&previous_dir(repo));
        let mod_previous =
            crate::dvr_mod_engine::previous_version(&port.key(), id).map(|v| safe_version(&v));
        (port_version, mod_version, port_previous, mod_previous)
    }

    pub(super) fn online_view(&self, repo: Option<&str>) -> Value {
        let mut view = session::view();
        if let Some(repo) = repo {
            let port = self.dvr_port(repo).ok().flatten();
            let here = self.online_here(port.as_ref());
            let wants: Vec<Value> = [Want::Story, Want::Servers, Want::Lobby]
                .into_iter()
                .map(|want| {
                    let list: Vec<Value> = adapter::for_want(want, here.family)
                        .into_iter()
                        .map(|a| {
                            json!({
                                "id": a.id,
                                "installed": here.mods.iter().any(|m| m.id == a.id),
                                "in_catalog": a.can_be_installed(),
                            })
                        })
                        .collect();
                    json!({ "want": want, "adapters": list })
                })
                .collect();
            view["port"] = json!({
                "repo": repo,
                "moddable": port.is_some(),
                "family": here.family.map(ready::invite_family),
                "game": here.game,
                "installed": here.mods.iter().map(|m| json!({ "id": m.id, "version": m.version, "off": m.off })).collect::<Vec<_>>(),
                "wants": wants,
            });
        }
        view
    }

    pub(super) fn online_get(&mut self, repo: &str, id: &str, ctx: &Ctx) -> Result<Value, String> {
        adapter::by_id(id).ok_or("online.unknown_mod")?;
        let port = self.online_port(repo)?;
        let have = installed_of(&port, id);
        if have.as_ref().is_some_and(|m| !m.off) {
            return Ok(json!({ "installed": true }));
        }
        let before = switch::online_states(&port);
        switch::others_off(&port, id);
        let result = match have {
            Some(_) => crate::dvr_mod_engine::set_on(id, &port, true),
            None => crate::dvr_mod_install::start(id, port.clone(), false, ctx),
        };
        if let Err(error) = result {
            put_back(&port, &before);
            return Err(error);
        }
        *READIED.lock().unwrap() = Some((repo.to_owned(), before));
        Ok(json!({ "installed": have.is_some() }))
    }

    pub(super) fn online_put_back(&mut self, repo: &str) -> Result<Value, String> {
        let port = self.online_port(repo)?;
        let before = READIED.lock().unwrap().take().filter(|(of, _)| of == repo);
        if let Some((_, before)) = before {
            put_back(&port, &before);
        }
        Ok(Value::Null)
    }

    pub(super) fn online_host(
        &mut self,
        repo: &str,
        id: &str,
        name: &str,
        password: &str,
    ) -> Result<Value, String> {
        let a = adapter::by_id(id).ok_or("online.unknown_mod")?;
        let port = self.online_port(repo)?;
        let here = self.online_here(Some(&port));
        let have = here
            .mods
            .iter()
            .find(|m| m.id == a.id)
            .ok_or("online.host_needs_mod")?;
        if have.off {
            return Err("online.host_mod_off".into());
        }
        if !invite::password_ok(password) {
            return Err("online.bad_password".into());
        }
        let mods = here
            .mods
            .iter()
            .filter(|m| !m.off && !m.version.is_empty())
            .filter(|m| m.id == a.id || adapter::by_id(&m.id).is_none())
            .map(|m| (m.id.clone(), m.version.clone()))
            .collect();
        let (port_version, mod_version, port_previous, mod_previous) =
            self.online_versions(repo, &port, a.id);
        let mut s = Session::new(repo, &port.key(), a, true);
        let readied = READIED.lock().unwrap().take().filter(|(of, _)| of == repo);
        let switched = readied.is_some();
        s.before = readied.map_or_else(|| switch::online_states(&port), |(_, before)| before);
        s.port = Some(port.clone());
        s.base = Base {
            protocol: a.protocol_of(&have.version),
            version: have.version.clone(),
            game: here.game.clone().unwrap_or_default(),
            family: ready::invite_family(port.family).to_owned(),
            host: invite::host_name(name),
            mods,
            cars: crate::dvr_cars::notes(&port),
        };
        s.password = password.to_owned();
        s.place = place(&port, a.id);
        s.port_version = port_version;
        s.mod_version = mod_version;
        s.port_previous = port_previous;
        s.mod_previous = mod_previous;
        if switched {
            switch::begin(&port, &s.id, repo, a.id, &s.before)?;
            s.switched = s
                .before
                .iter()
                .filter(|(id, was)| id != a.id && *was == Some(true))
                .map(|(id, _)| id.clone())
                .collect();
        }
        session::begin(s);
        if a.host != adapter::HostMethod::SixmServer {
            session::arm(repo);
        }
        Ok(session::view())
    }

    pub(super) fn online_check(&self, repo: &str, text: &str) -> Result<Value, String> {
        let decoded = invite::parse_any(text).map_err(refused)?;
        let port = self.dvr_port(repo).ok().flatten();
        let report = ready::check(
            &decoded.invite,
            &decoded.skipped,
            &self.online_here(port.as_ref()),
        );
        let cars = crate::car_notes::find(text);
        Ok(json!({
            "invite": invite_view(&decoded),
            "ready": report_view(&report, port.as_ref()),
            "cars": crate::dvr_cars::host_cars(port.as_ref(), &cars),
        }))
    }

    pub(super) fn online_join(&mut self, repo: &str, text: &str) -> Result<Value, String> {
        let decoded = invite::parse_any(text).map_err(refused)?;
        let i = decoded.invite;
        let a = adapter::by_id(i.game_mod).ok_or("online.unknown_mod")?;
        let port = self.online_port(repo)?;
        let (port_version, mod_version, port_previous, mod_previous) =
            self.online_versions(repo, &port, a.id);
        let mut s = Session::new(repo, &port.key(), a, false);
        s.before = crate::online::switch::online_states(&port);
        s.port = Some(port.clone());
        s.base = Base {
            protocol: i.protocol,
            version: i.version,
            game: i.game,
            family: i.family,
            host: i.host,
            mods: i.mods,
            cars: crate::car_notes::find(text),
        };
        s.token = Some(i.token);
        s.place = place(&port, a.id);
        s.port_version = port_version;
        s.mod_version = mod_version;
        s.port_previous = port_previous;
        s.mod_previous = mod_previous;
        session::begin(s);
        Ok(session::view())
    }

    pub(super) fn online_ready(&self, repo: &str) -> Result<Value, String> {
        let s = session::current()
            .filter(|s| s.repo == repo)
            .ok_or("online.no_session")?;
        let invite = session::invite_of(&s).ok_or("online.no_token")?;
        let port = self.dvr_port(repo).ok().flatten();
        let report = ready::check(&invite, &[], &self.online_here(port.as_ref()));
        let mut view = report_view(&report, port.as_ref());
        view["cars"] = json!(crate::dvr_cars::host_cars(port.as_ref(), &s.base.cars));
        Ok(view)
    }

    pub(super) fn online_fix(
        &mut self,
        repo: &str,
        ids: &[String],
        ctx: &Ctx,
    ) -> Result<Value, String> {
        let s = session::current()
            .filter(|s| s.repo == repo)
            .ok_or("online.no_session")?;
        let invite = session::invite_of(&s).ok_or("online.no_token")?;
        let port = self.online_port(repo)?;
        let report = ready::check(&invite, &[], &self.online_here(Some(&port)));
        let mut failed = Vec::new();
        let chosen = |item: &&ready::Item| ids.contains(&item.id) && item.fix.is_some();
        let picked: Vec<&ready::Item> = report.items.iter().filter(chosen).collect();
        if picked.iter().any(|i| i.id == s.adapter.id) {
            session::switch_others_off(repo);
        }
        let mut started = Vec::new();
        for item in &picked {
            let result = match item.fix {
                Some(ready::Fix::Install | ready::Fix::Update) => {
                    if started.contains(&item.id) {
                        continue;
                    }
                    started.push(item.id.clone());
                    crate::dvr_mod_install::start(&item.id, port.clone(), false, ctx)
                }
                Some(ready::Fix::TurnOn) => crate::dvr_mod_engine::set_on(&item.id, &port, true),
                _ => continue,
            };
            if let Err(error) = result {
                failed.push(json!({ "id": item.id, "error": error }));
            }
        }
        Ok(json!({ "failed": failed }))
    }

    pub(super) fn online_confirm(
        &mut self,
        repo: &str,
        id: &str,
        ctx: &Ctx,
    ) -> Result<Value, String> {
        let port = self.online_port(repo)?;
        let recipe = crate::dvr_mod_recipes::recipe(id).ok_or("online.unknown_mod")?;
        crate::dvr_mod_engine::run(
            crate::dvr_mod_engine::Target::Recipe(recipe),
            port,
            crate::dvr_mod_engine::Step::Confirm,
            ctx,
        )?;
        Ok(Value::Null)
    }

    pub(super) fn online_arm(&mut self, repo: &str) -> Result<Value, String> {
        if !session::arm(repo) {
            return Err("online.no_session".into());
        }
        Ok(session::view())
    }

    pub(super) fn online_known_good(&mut self, repo: &str, ctx: &Ctx) -> Result<Value, String> {
        let last = session::last()
            .filter(|l| l.repo == repo)
            .ok_or("online.no_offer")?;
        let offer = last.offer.ok_or("online.no_offer")?;
        refuse_while_job(self.job_running().0)?;
        let port = self.online_port(repo)?;
        if offer.mod_back {
            crate::dvr_mod_engine::rollback(&offer.mod_id, &port)?;
        }
        session::restore_after(Newest {
            repo: repo.to_owned(),
            port: offer.port_back,
            mod_id: offer.mod_back.then(|| offer.mod_id.clone()),
        });
        session::clear_last();
        if offer.port_back {
            let p = self.project(repo)?;
            self.start(ctx, p, Kind::Rollback);
        }
        let (port_version, mod_version, port_previous, mod_previous) =
            self.online_versions(repo, &port, &offer.mod_id);
        session::update(|s| {
            if s.repo == repo {
                s.port_version = offer.good.port.clone();
                s.mod_version = if offer.mod_back {
                    offer.good.version.clone()
                } else {
                    mod_version.clone()
                };
                s.port_previous = port_previous.clone();
                s.mod_previous = mod_previous.clone();
            }
        });
        let _ = port_version;
        Ok(json!({ "port_job": offer.port_back }))
    }

    pub(super) fn online_newest(&mut self, repo: &str, ctx: &Ctx) -> Result<Value, String> {
        refuse_while_job(self.job_running().0)?;
        let Some(newest) = session::take_newest(repo) else {
            return Ok(json!({ "port_job": false }));
        };
        if let Some(id) = newest.mod_id.as_deref() {
            if let Ok(port) = self.online_port(repo) {
                let _ = crate::dvr_mod_install::start(id, port, false, ctx);
            }
        }
        if newest.port {
            let p = self.project(repo)?;
            if previous::previous_commit(&previous_dir(repo)).is_some() {
                self.start(ctx, p, Kind::Rollback);
            }
        }
        Ok(json!({ "port_job": newest.port }))
    }
}

pub(super) fn set_password(password: &str) -> Result<Value, String> {
    if !invite::password_ok(password) {
        return Err("online.bad_password".into());
    }
    session::update(|s| {
        if s.hosting {
            s.password = password.to_owned();
        }
    });
    Ok(session::view())
}

pub(super) fn set_link(text: &str) -> Result<Value, String> {
    let s = session::current().ok_or("online.no_session")?;
    let typed = matches!(
        s.adapter.host,
        adapter::HostMethod::InGameLog | adapter::HostMethod::OwnServer
    );
    if !s.hosting || !typed {
        return Err("online.no_session".into());
    }
    let token = match invite::parse_any(text) {
        Ok(decoded) if s.adapter.takes(&decoded.invite.token) => decoded.invite.token,
        _ => {
            let address = text.trim();
            if !invite::address_ok(address) {
                return Err("online.invite.bad_token".into());
            }
            invite::Token::Address {
                address: address.to_owned(),
                password: String::new(),
            }
        }
    };
    if !s.adapter.takes(&token) {
        return Err("online.invite.bad_token".into());
    }
    session::update(|now| now.token = Some(token));
    Ok(session::view())
}

pub(super) fn open_link() -> Result<Value, String> {
    let s = session::current().ok_or("online.no_session")?;
    let token = s.token.as_ref().ok_or("online.no_token")?;
    let url = s.adapter.mod_link(token).ok_or("online.no_link")?;
    let port = s.port.as_ref().ok_or("online.no_mods")?;
    if !s.adapter.found_outside(&port.mods_dirs()) {
        return Err("online.link_not_installed".into());
    }
    crate::platform::open_url(&url)?;
    Ok(Value::Null)
}

impl App {
    pub(crate) fn online_recover(&self) {
        let Some(intent) = crate::online::switch::read() else {
            return;
        };
        let Ok(Some(port)) = self.dvr_port(&intent.repo) else {
            return;
        };
        if crate::platform::pid_of_program(&port.exe).is_some() {
            return;
        }
        crate::online::switch::finish(&port, &intent);
    }
}
