use super::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Autoplay {
    #[default]
    Off,
    Armed,
    Chosen(String),
}

pub(crate) fn plain_start(mut args: impl Iterator<Item = String>) -> bool {
    args.next();
    args.all(|arg| arg.starts_with("-psn_"))
}

pub(super) fn choose(candidates: &[(String, Option<u64>)]) -> Option<String> {
    candidates
        .iter()
        .filter(|(_, ran)| ran.is_some())
        .max_by_key(|(_, ran)| *ran)
        .or(match candidates {
            [only] => Some(only),
            _ => None,
        })
        .map(|(repo, _)| repo.clone())
}

pub(super) fn last_run(repo: &str) -> Option<u64> {
    crate::build_activity::BuildActivity::read(&target_dir(repo)).and_then(|a| a.last_run)
}

impl App {
    pub(crate) fn arm_autoplay(&mut self, plain: bool) {
        if plain && self.saved.play_on_open {
            self.autoplay = Autoplay::Armed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> impl Iterator<Item = String> {
        list.iter()
            .map(|a| a.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn only_a_start_without_arguments_plays() {
        assert!(plain_start(args(&["DVR-Launcher.exe"])));
        assert!(plain_start(args(&["DVR Launcher", "-psn_0_12345"])));
        assert!(!plain_start(args(&["DVR-Launcher.exe", "--updated"])));
        assert!(!plain_start(args(&["DVR-Launcher.exe", "--fix", "a/b"])));
        assert!(!plain_start(args(&["DVR-Launcher.exe", "--dump-snapshot"])));
        assert!(!plain_start(args(&["DVR-Launcher.exe", "cli", "status"])));
        assert!(!plain_start(args(&[
            "DVR-Launcher.exe",
            "--dev-run",
            "a/b"
        ])));
        assert!(!plain_start(args(&["DVR-Launcher.exe", "--runtime-deps"])));
    }

    #[test]
    fn the_last_played_wins_else_the_only_one() {
        let c = |list: &[(&str, Option<u64>)]| {
            choose(
                &list
                    .iter()
                    .map(|(r, t)| (r.to_string(), *t))
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            c(&[("a/a", Some(5)), ("b/b", Some(9)), ("c/c", None)]).as_deref(),
            Some("b/b")
        );
        assert_eq!(c(&[("a/a", None)]).as_deref(), Some("a/a"));
        assert_eq!(c(&[("a/a", None), ("b/b", None)]), None);
        assert_eq!(c(&[]), None);
    }

    #[test]
    fn the_setting_and_a_plain_start_arm_it() {
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        app.arm_autoplay(true);
        assert_eq!(app.autoplay, Autoplay::Off, "off by default");
        app.saved.play_on_open = true;
        app.arm_autoplay(false);
        assert_eq!(
            app.autoplay,
            Autoplay::Off,
            "not for a start with arguments"
        );
        app.arm_autoplay(true);
        assert_eq!(app.autoplay, Autoplay::Armed);
        app.act(Action::CancelAutoplay).unwrap();
        assert_eq!(app.autoplay, Autoplay::Off);
    }
}
