use super::*;
use crate::dvr_mod_install::Port;
use crate::dvr_translation as tr;

const NO_MODS: &str = "This port does not load mods.";

impl App {
    fn translation_place(&self, repo: &str) -> Result<Option<(Port, PathBuf)>, String> {
        let Some(port) = self.dvr_port(repo)? else {
            return Ok(None);
        };
        let dirs = port.mods_dirs();
        let place = dirs
            .iter()
            .find(|dir| tr::present(dir))
            .or_else(|| dirs.first())
            .cloned();
        Ok(place.map(|mods| (port, mods)))
    }

    fn translation_busy(&self, repo: &str, port: &Port) -> bool {
        if self.larp_game_running(repo) {
            return true;
        }
        let ws = workspace();
        let name = slug(repo);
        let covered = [ws.join("repos").join(&name), ws.join("target").join(&name)];
        let mut dirs: Vec<PathBuf> = Vec::new();
        for dir in [port.exe_dir(), port.translation_runner()] {
            if !covered.iter().any(|c| dir.starts_with(c)) && !dirs.contains(&dir) {
                dirs.push(dir);
            }
        }
        dirs.iter()
            .any(|dir| crate::platform::programs_running_under(dir))
    }

    fn translation_enma(&self) -> Option<bool> {
        let text = self.saved.game_dir.trim();
        let game = Path::new(text);
        if text.is_empty() {
            None
        } else if crate::arabic::game_translated(game) {
            Some(true)
        } else {
            game.join(crate::launcher::EXE_NAME)
                .is_file()
                .then_some(false)
        }
    }

    pub(super) fn translation_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        for p in self.all_projects() {
            let Some(port) = self.dvr_port_of(&p) else {
                continue;
            };
            if self.translation_busy(&p.repo, &port) {
                continue;
            }
            for dir in port.mods_dirs() {
                if tr::present(&dir) && !dirs.contains(&dir) {
                    dirs.push(dir);
                }
            }
        }
        dirs
    }

    fn translation_of(&self, mods: &Path, running: bool) -> tr::View {
        let data = tr::data_dir();
        let source = tr::source(tr::remembered(&data));
        let mut view = tr::view(mods, source.as_ref(), running, self.translation_enma());
        if view.state == tr::State::Ready && tr::pack_update(&data, mods).is_some() {
            if let Some(source) = view.source.as_mut() {
                source.newer = true;
            }
        }
        view
    }

    fn translation_answer(
        &self,
        mods: &Path,
        running: bool,
        done: Result<(), tr::Refusal>,
    ) -> Value {
        let view = self.translation_of(mods, running);
        match done {
            Ok(()) => json!({ "ok": true, "view": view }),
            Err(refusal) => json!({
                "ok": false,
                "reason": refusal.code(),
                "detail": refusal.detail(),
                "view": view,
            }),
        }
    }

    fn translation_port(&self, repo: &str) -> Result<(Port, PathBuf), String> {
        self.translation_place(repo)?
            .ok_or_else(|| NO_MODS.to_owned())
    }

    pub(super) fn translation_view(&self, repo: &str) -> Result<Value, String> {
        let Some((port, mods)) = self.translation_place(repo)? else {
            return Ok(Value::Null);
        };
        let running = self.translation_busy(repo, &port);
        Ok(json!(self.translation_of(&mods, running)))
    }

    pub(super) fn translation_source(&self, repo: &str, folder: &str) -> Result<Value, String> {
        let (port, mods) = self.translation_port(repo)?;
        let running = self.translation_busy(repo, &port);
        let folder = PathBuf::from(folder.trim());
        let done = tr::check_folder(&folder).and_then(|_| tr::remember(&tr::data_dir(), &folder));
        Ok(self.translation_answer(&mods, running, done))
    }

    pub(super) fn translation_install(&self, repo: &str) -> Result<Value, String> {
        let (port, mods) = self.translation_port(repo)?;
        let running = self.translation_busy(repo, &port);
        let data = tr::data_dir();
        let done = match tr::source(tr::remembered(&data)) {
            _ if running => Err(tr::Refusal::Running),
            None => Err(tr::Refusal::NoSource),
            Some(source) => source
                .files(&data)
                .and_then(|from| tr::install(&from, &mods, running)),
        };
        if done.is_ok() {
            self.runtime_log()(format!("DVR translation: installed in {}.", mods.display()));
        }
        Ok(self.translation_answer(&mods, running, done))
    }

    pub(super) fn translation_remove(&self, repo: &str) -> Result<Value, String> {
        let (port, mods) = self.translation_port(repo)?;
        let running = self.translation_busy(repo, &port);
        let done = tr::remove(&mods, &tr::data_dir().join("removed"), running);
        if let Ok(Some(kept)) = &done {
            self.runtime_log()(format!(
                "DVR translation: removed from {}, files kept in {}.",
                mods.display(),
                kept.display()
            ));
        }
        Ok(self.translation_answer(&mods, running, done.map(|_| ())))
    }

    pub(super) fn translation_set(
        &self,
        repo: &str,
        key: &str,
        value: &str,
    ) -> Result<Value, String> {
        let (port, mods) = self.translation_port(repo)?;
        let running = self.translation_busy(repo, &port);
        let done = tr::set(&mods, key, value, running);
        Ok(self.translation_answer(&mods, running, done))
    }

    pub(super) fn translation_open(&self, repo: &str) -> Result<(), String> {
        let (_, mods) = self.translation_port(repo)?;
        let dll = mods.join(tr::DLL);
        if dll.is_file() {
            return reveal(&dll);
        }
        std::fs::create_dir_all(&mods).map_err(|e| e.to_string())?;
        open_folder(&mods)
    }
}
