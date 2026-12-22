use super::*;
use crate::dvr_mod_engine::{self as engine, Update};
use crate::dvr_mod_install::{self as inst, Port};
use crate::dvr_translation as tr;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct ModUpdate {
    pub repo: String,
    pub port: String,
    #[serde(flatten)]
    pub update: Update,
    #[serde(skip)]
    place: Place,
}

#[derive(Clone, Debug, PartialEq)]
enum Place {
    Mod(String),
    Pack(PathBuf),
}

impl ModUpdate {
    fn still_due(&self) -> bool {
        match &self.place {
            Place::Mod(key) => {
                inst::read_manifest(key, &self.update.id).is_some_and(|m| m.tag == self.update.tag)
            }
            Place::Pack(mods) => tr::pack_update(&tr::data_dir(), mods).is_some(),
        }
    }
}

pub(crate) struct Modded {
    repo: String,
    name: String,
    port: Port,
}

impl App {
    pub(crate) fn modded_ports(&self) -> Vec<Modded> {
        if self.game_on() || self.bringing_over() {
            return Vec::new();
        }
        self.all_projects()
            .iter()
            .filter(|p| p.local_exe.is_some() || project_installed(&p.repo))
            .filter_map(|p| {
                Some(Modded {
                    port: self.dvr_port_of(p)?,
                    repo: p.repo.clone(),
                    name: p.name.clone(),
                })
            })
            .collect()
    }

    pub(super) fn mod_updates_due(&self) -> Vec<ModUpdate> {
        let known = self.mod_updates.lock().unwrap().clone();
        known
            .into_iter()
            .filter(ModUpdate::still_due)
            .map(|mut due| {
                due.update.notes.clear();
                due
            })
            .collect()
    }

    pub(crate) fn mod_updates_slot(&self) -> Arc<Mutex<Vec<ModUpdate>>> {
        self.mod_updates.clone()
    }
}

pub(crate) fn look(ports: &[Modded]) -> Vec<ModUpdate> {
    let data = tr::data_dir();
    let mut out: Vec<ModUpdate> = Vec::new();
    let mut looked = false;
    for modded in ports {
        let key = modded.port.key();
        let mut add = |update: Update, place: Place| {
            if !out
                .iter()
                .any(|u| u.place == place && u.update.id == update.id)
            {
                out.push(ModUpdate {
                    repo: modded.repo.clone(),
                    port: modded.name.clone(),
                    update,
                    place,
                });
            }
        };
        for update in engine::check_updates(&modded.port, false) {
            add(update, Place::Mod(key.clone()));
        }
        let Some(mods) = modded.port.mods_dirs().into_iter().find(|d| tr::present(d)) else {
            continue;
        };
        if !std::mem::replace(&mut looked, true) {
            tr::look_for_packs(&data, engine::now());
        }
        if let Some(update) = tr::pack_update(&data, &mods) {
            add(update, Place::Pack(mods));
        }
    }
    out
}
