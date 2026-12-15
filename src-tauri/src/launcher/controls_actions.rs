use super::*;
use crate::controls_preset::{self as controls, Family, Kind, View, NATIVE_SENSITIVITY};

fn controls_program(p: &Project) -> Option<PathBuf> {
    project_exe(p)
        .ok()
        .map(|exe| crate::platform::program_for(&exe).0)
}

fn write_failed(error: std::io::Error) -> String {
    msg!("Could not save the key file: {error}")
}

impl App {
    fn controls_preset_on(&self, repo: &str) -> bool {
        self.saved
            .project_launch
            .get(&project_key(repo))
            .is_some_and(|launch| launch.controls_preset)
    }

    fn controls_running(&self, repo: &str, exe: &Path) -> bool {
        self.project_job(repo).is_some_and(|job| {
            let job = job.lock().unwrap();
            job.running && job.stage == "Playing"
        }) || exe
            .parent()
            .is_some_and(crate::platform::programs_running_under)
    }

    fn controls_own_switches(&self, repo: &str) -> String {
        self.saved
            .project_launch
            .get(&project_key(repo))
            .and_then(|launch| launch.switches.clone())
            .unwrap_or_else(|| self.saved.extra_env.clone())
    }

    fn controls_port(&self, repo: &str) -> Result<(PathBuf, Family), String> {
        let p = self.project(repo)?;
        let exe =
            controls_program(&p).ok_or_else(|| msg_str!("Install the port first.").to_owned())?;
        let family = controls::family_of(&exe);
        Ok((exe, family))
    }

    fn controls_file(&self, repo: &str) -> Result<(PathBuf, Family), String> {
        let (exe, family) = self.controls_port(repo)?;
        if family.kind() != Kind::File {
            return Err(msg_str!(
                "DVR doesn't know this port's key file, so it keeps the port's own keys."
            )
            .into());
        }
        if !self.controls_preset_on(repo) {
            return Err(msg_str!("Turn on GTA V style first.").into());
        }
        if !family.live_edits() && self.controls_running(repo, &exe) {
            return Err(msg_str!(
                "Close the game first: it can save over its key file while it runs, which would undo this change."
            )
            .into());
        }
        let path = controls::ensure(&controls_dir(repo), family).map_err(write_failed)?;
        Ok((path, family))
    }

    pub(super) fn controls_view(&self, repo: &str) -> Result<View, String> {
        let p = self.project(repo)?;
        let exe = controls_program(&p);
        let family = exe.as_deref().map_or(Family::Unknown, controls::family_of);
        let file = controls::path_in(&controls_dir(repo), family);
        let text = file
            .as_deref()
            .and_then(|file| std::fs::read_to_string(file).ok());
        let reads_native = exe
            .as_deref()
            .is_some_and(|exe| controls::reads(exe, NATIVE_SENSITIVITY));
        let sensitivity = match family.kind() {
            Kind::File => match &text {
                Some(text) => controls::sensitivity(text, family),
                None => Some(1.0),
            },
            Kind::BuiltIn if reads_native => {
                let value = crate::larp_settings::switch_value(
                    &self.controls_own_switches(repo),
                    NATIVE_SENSITIVITY,
                );
                Some(
                    value
                        .parse::<f64>()
                        .ok()
                        .filter(|v| *v > 0.0)
                        .unwrap_or(1.0),
                )
            }
            _ => None,
        };
        let data = saves::active_data(&project_data(repo)).ok();
        let home = crate::mods::victory_home();
        let own = exe
            .as_deref()
            .map(|exe| controls::own_files(family, exe, data.as_deref(), home.as_deref()))
            .unwrap_or_default();
        let (_, switches) = self.saved.launch_overrides(repo);
        Ok(View {
            family,
            kind: family.kind(),
            installed: exe.is_some(),
            preset: self.controls_preset_on(repo),
            file: file.as_ref().map(|file| file.display().to_string()),
            exists: file.as_deref().is_some_and(Path::is_file),
            restorable: file.as_deref().and_then(controls::restorable).is_some(),
            sensitivity,
            own: own.iter().map(|file| file.display().to_string()).collect(),
            taken: controls::taken(family, &switches),
            running: exe
                .as_deref()
                .is_some_and(|exe| self.controls_running(repo, exe)),
            live: family.live_edits(),
        })
    }

    pub(super) fn set_controls_preset(&mut self, repo: &str, on: bool) -> Result<View, String> {
        if on {
            let (_, family) = self.controls_port(repo)?;
            match family.kind() {
                Kind::File => {
                    controls::ensure(&controls_dir(repo), family).map_err(write_failed)?;
                }
                Kind::Switches => {}
                Kind::BuiltIn => {
                    return Err(msg_str!("This port already uses GTA V's PC keys.").into())
                }
                Kind::Unknown => {
                    return Err(msg_str!(
                        "DVR doesn't know this port's key file, so it keeps the port's own keys."
                    )
                    .into())
                }
            }
        } else {
            self.project(repo)?;
        }
        self.launch_mut(repo).controls_preset = on;
        self.tidy_launch(repo);
        self.controls_view(repo)
    }

    pub(super) fn set_controls_sensitivity(
        &mut self,
        repo: &str,
        value: f64,
    ) -> Result<View, String> {
        if !controls::valid_sensitivity(value) {
            return Err(msg_str!("That sensitivity is outside what the port accepts.").into());
        }
        let (exe, family) = self.controls_port(repo)?;
        if family.kind() == Kind::BuiltIn && controls::reads(&exe, NATIVE_SENSITIVITY) {
            let shown = if (value - 1.0).abs() < 0.0005 {
                crate::larp_settings::DEFAULT.to_owned()
            } else {
                controls::plain_sensitivity(value)
            };
            let current = self.controls_own_switches(repo);
            let text = crate::larp_settings::with_switch(&current, NATIVE_SENSITIVITY, &shown);
            if text != current {
                let own = (text.trim() != self.saved.extra_env.trim()).then_some(text);
                let launch = self.launch_mut(repo);
                if own.is_none() {
                    launch.script_options = None;
                }
                launch.switches = own;
                self.tidy_launch(repo);
            }
            return self.controls_view(repo);
        }
        if family.kind() != Kind::File {
            return Err(msg_str!("This port has no mouse sensitivity DVR can set.").into());
        }
        let (path, family) = self.controls_file(repo)?;
        controls::set_sensitivity(&path, family, value).map_err(write_failed)?;
        self.controls_view(repo)
    }

    pub(super) fn reset_controls(&mut self, repo: &str) -> Result<View, String> {
        let (_, family) = self.controls_file(repo)?;
        controls::reset(&controls_dir(repo), family).map_err(write_failed)?;
        self.controls_view(repo)
    }

    pub(super) fn restore_controls(&mut self, repo: &str) -> Result<View, String> {
        let (path, _) = self.controls_file(repo)?;
        controls::restore(&path).map_err(write_failed)?;
        self.controls_view(repo)
    }

    pub(super) fn reveal_controls(&self, repo: &str) -> Result<(), String> {
        let (_, family) = self.controls_port(repo)?;
        let file = controls::path_in(&controls_dir(repo), family)
            .filter(|file| file.is_file())
            .ok_or_else(|| msg_str!("Turn on GTA V style first.").to_owned())?;
        crate::platform::reveal(&file)
    }
}
