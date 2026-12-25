use super::*;
use crate::dlss_nr;

impl App {
    fn neural_port(&self, repo: &str) -> Result<(dlss_nr::Port, bool), String> {
        let p = self.project(repo)?;
        let exe = dev_program(&p).ok_or_else(|| msg_str!("Install this port first.").to_owned())?;
        let kits = crate::dvr_kits::root();
        let profile = crate::launch_profile::for_program(&exe);
        let model = Some(crate::larp_settings::switch_value(
            &self.effective_switches(repo),
            profile.map_or("LARP_DLSS_PATH", |profile| profile.dlss_folder_var()),
        ))
        .filter(|value| value != crate::larp_settings::DEFAULT)
        .map(PathBuf::from);
        let supported = dlss_nr::supported(&exe);
        Ok((
            dlss_nr::Port {
                profile,
                extras: dlss_nr::extras(&kits),
                exe,
                kits,
                model,
            },
            supported,
        ))
    }

    fn neural_pc(&self) -> dlss_nr::Pc {
        let system = self.system.lock().unwrap();
        let gpus = system
            .as_ref()
            .map(|system| {
                system
                    .gpus
                    .iter()
                    .map(|gpu| dlss_nr::Gpu {
                        nvidia: gpu.vendor == crate::system::Vendor::Nvidia,
                        name: gpu.name.clone(),
                        driver: system
                            .driver_of(&gpu.name)
                            .and_then(|version| crate::pc_checks::nvidia_version(&version)),
                    })
                    .collect()
            })
            .unwrap_or_default();
        dlss_nr::Pc {
            windows: cfg!(windows),
            wine: dlss_nr::wine(),
            gpus,
        }
    }

    fn neural_in_use(&self, repo: &str, port: &dlss_nr::Port) -> bool {
        self.larp_game_running(repo)
            || port
                .exe
                .parent()
                .is_some_and(crate::platform::programs_running_under)
    }

    pub(super) fn neural_view(&self, repo: &str) -> Result<dlss_nr::View, String> {
        let (port, supported) = self.neural_port(repo)?;
        let running = self.neural_in_use(repo, &port);
        let mut view = dlss_nr::view(
            &port,
            &self.neural_pc(),
            supported,
            running,
            &dlss_nr::record_path(),
        );
        view.last = dlss_nr::session::load(&project_state(repo));
        if let Some(last) = &view.last {
            let p = self.project(repo)?;
            let now = installed_version(&p.repo).or_else(|| build_identity(&p));
            view.last_stale = last.version.is_some() && last.version != now;
        }
        Ok(view)
    }

    pub(super) fn get_neural(&self, repo: &str, ctx: &Ctx) -> Result<(), String> {
        let (port, supported) = self.neural_port(repo)?;
        if !supported {
            return Err(msg_str!("This port's program has no DLSS 5 setting.").into());
        }
        if self.neural_in_use(repo, &port) {
            return Err(msg_str!(
                "Close the game first: this port is running, and its files cannot be replaced while it runs."
            )
            .into());
        }
        let pc = self.neural_pc();
        let (package, _) = dlss_nr::choose(&pc).map_err(|_| {
            msg_str!("DLSS 5 is not available on this PC. The game settings page says why.")
                .to_owned()
        })?;
        let at = dlss_nr::place(package, &port);
        if dlss_nr::blocked(package, &at).is_some() {
            return Err(msg_str!(
                "DLSS 5 cannot be put in this port's folder. The game settings page says why."
            )
            .into());
        }
        dlss_nr::start(repo, package, at, ctx, self.runtime_log())
    }

    pub(super) fn remove_neural(&self, repo: &str) -> Result<dlss_nr::View, String> {
        let (port, _) = self.neural_port(repo)?;
        if dlss_nr::busy() {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        if self.neural_in_use(repo, &port) {
            return Err(msg_str!(
                "Close the game first: this port is running, and its files cannot be replaced while it runs."
            )
            .into());
        }
        let removed = dlss_nr::remove(&port, &dlss_nr::record_path())
            .map_err(|error| msg!("Could not remove DLSS 5: {error}"))?;
        if !removed.is_empty() {
            self.runtime_log()(format!(
                "DLSS 5: removed {} from {}.",
                removed.join(", "),
                port.exe
                    .parent()
                    .map(|dir| dir.display().to_string())
                    .unwrap_or_default()
            ));
        }
        self.neural_view(repo)
    }
}
