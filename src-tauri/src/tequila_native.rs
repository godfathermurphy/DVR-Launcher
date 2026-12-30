use crate::vodka_settings::write_value;
use crate::whiskey::FieldView;
use serde_json::{Map, Value};
use std::path::Path;
use std::process::Command;

const GROUP: &str = "native";
const REVIEWED: &str = "launch.steadyLightReviewed";
const CHORDS: &[&str] = &["off", "LB+RB", "LT+RT", "LS+RS", "LB+View", "RB+Menu"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Usual {
    On,
    Off,
    OnWithAmd,
}

struct Switch {
    key: &'static str,
    path: &'static str,
    usual: Usual,
}

const SWITCHES: &[Switch] = &[
    Switch {
        key: "fast_startup",
        path: "fastStartup",
        usual: Usual::On,
    },
    Switch {
        key: "steady_light",
        path: "steadyLight",
        usual: Usual::Off,
    },
    Switch {
        key: "rt_far_objects",
        path: "rtFarObjects",
        usual: Usual::Off,
    },
    Switch {
        key: "rdna2_shadow_fix",
        path: "rdna2ShadowFix",
        usual: Usual::On,
    },
    Switch {
        key: "fsr_fg_motion",
        path: "fsrFgMotion",
        usual: Usual::OnWithAmd,
    },
    Switch {
        key: "water_sparkles",
        path: "waterSparkles",
        usual: Usual::Off,
    },
];

const FOG: &str = "fog_filter";
const FOG_VALUES: &[&str] = &["default", "off", "on"];
const PAD_MENU: &str = "pad_menu";

struct Options {
    launch: Map<String, Value>,
    amd: bool,
}

impl Options {
    fn read(path: &Path, amd: bool) -> Options {
        Options {
            launch: crate::vodka_settings::stored(path)
                .get("launch")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
            amd,
        }
    }

    fn flag(&self, key: &str) -> bool {
        let Some(switch) = SWITCHES.iter().find(|switch| switch.key == key) else {
            return false;
        };
        let reviewed = key != "steady_light"
            || self
                .launch
                .get("steadyLightReviewed")
                .and_then(Value::as_bool)
                == Some(true);
        self.launch
            .get(switch.path)
            .and_then(Value::as_bool)
            .filter(|_| reviewed)
            .unwrap_or(match switch.usual {
                Usual::On => true,
                Usual::Off => false,
                Usual::OnWithAmd => self.amd,
            })
    }

    fn fog(&self) -> &str {
        self.launch
            .get("fogFilter")
            .and_then(Value::as_str)
            .filter(|value| FOG_VALUES.contains(value))
            .unwrap_or("default")
    }

    fn chord(&self) -> String {
        let on = self.launch.get("padMenu").and_then(Value::as_bool) == Some(true);
        self.launch
            .get("padMenuChord")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|chord| on && is_chord(chord))
            .unwrap_or("off")
            .to_owned()
    }
}

fn is_chord(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 60
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '+')
}

fn word(on: bool) -> &'static str {
    if on {
        "on"
    } else {
        "off"
    }
}

fn bit(on: bool) -> &'static str {
    if on {
        "1"
    } else {
        "0"
    }
}

pub(crate) fn owns(key: &str) -> bool {
    key == FOG || key == PAD_MENU || SWITCHES.iter().any(|switch| switch.key == key)
}

pub(crate) fn changes_what_is_made(key: &str) -> bool {
    key == "steady_light"
}

pub(crate) fn view(path: &Path, amd: bool) -> Vec<FieldView> {
    let options = Options::read(path, amd);
    let choice = |key: &'static str, choices: &[&'static str], value: String| {
        let mut choices = choices.to_vec();
        if !choices.contains(&value.as_str()) {
            choices.push(Box::leak(value.clone().into_boxed_str()));
        }
        FieldView {
            key,
            group: GROUP,
            kind: "choice",
            choices,
            value,
        }
    };
    let mut fields: Vec<FieldView> = SWITCHES
        .iter()
        .map(|switch| FieldView {
            key: switch.key,
            group: GROUP,
            kind: "switch",
            choices: Vec::new(),
            value: word(options.flag(switch.key)).to_owned(),
        })
        .collect();
    fields.push(choice(FOG, FOG_VALUES, options.fog().to_owned()));
    fields.push(choice(PAD_MENU, CHORDS, options.chord()));
    fields
}

pub(crate) fn save(path: &Path, key: &str, value: &str) -> Result<(), String> {
    let refused = || format!("{value} is not one of {key}'s choices");
    if key == FOG {
        if !FOG_VALUES.contains(&value) {
            return Err(refused());
        }
        return write_value(path, "launch.fogFilter", Value::String(value.to_owned()));
    }
    if key == PAD_MENU {
        if value != "off" {
            if !is_chord(value) {
                return Err(refused());
            }
            write_value(path, "launch.padMenuChord", Value::String(value.to_owned()))?;
        }
        return write_value(path, "launch.padMenu", Value::Bool(value != "off"));
    }
    let switch = SWITCHES
        .iter()
        .find(|switch| switch.key == key)
        .ok_or_else(|| format!("Unknown launcher setting: {key}"))?;
    let on = match value {
        "on" => true,
        "off" => false,
        _ => return Err(refused()),
    };
    if key == "steady_light" {
        write_value(path, REVIEWED, Value::Bool(true))?;
    }
    write_value(path, &format!("launch.{}", switch.path), Value::Bool(on))
}

fn told(options: &Options) -> Vec<(&'static str, String)> {
    let mut env = vec![
        (
            "LARP_STEADY_INDIRECT_LIGHT",
            bit(options.flag("steady_light")).to_owned(),
        ),
        (
            "LARP_RT_FAR_OBJECTS",
            bit(options.flag("rt_far_objects")).to_owned(),
        ),
        ("NO_COLOR", "1".to_owned()),
    ];
    if !options.flag("fast_startup") {
        env.push(("LARP_FAST_STARTUP", "0".to_owned()));
    }
    if !options.flag("rdna2_shadow_fix") {
        env.push(("LARP_RDNA2_BENT_CONES", "0".to_owned()));
        env.push(("LARP_RDNA2_NIGHT_SHADOWS", "0".to_owned()));
    }
    if options.flag("fsr_fg_motion") {
        env.push(("LARP_FSR_FG_MOTION", "1".to_owned()));
    }
    if options.flag("water_sparkles") {
        env.push(("LARP_ASYNC_COMPUTE", "0".to_owned()));
    }
    match options.fog() {
        "default" => {}
        fog => env.push(("LARP_FOG_FILTER", bit(fog == "on").to_owned())),
    }
    let chord = options.chord();
    if chord != "off" {
        env.push(("LARP_PAD_MENU_CHORD", chord));
    }
    env
}

pub(crate) fn tell(
    command: &mut Command,
    config: Option<&Path>,
    settings: &str,
    switches: &str,
    amd: bool,
) {
    let options = Options::read(config.unwrap_or(Path::new("")), amd);
    let args: Vec<String> = command
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let mut env = told(&options);
    if let Some(console) = args
        .iter()
        .position(|arg| arg == "--console")
        .and_then(|at| args.get(at + 1))
    {
        env.push(("LARP_CONSOLE", console.clone()));
    }
    let skips = args.iter().any(|arg| arg == "-skipToIIS");
    let all = crate::larp_settings::current(settings, "skip_intro").eq_ignore_ascii_case("all");
    if skips && !all {
        env.push(("LARP_SKIP_INTRO", "on".to_owned()));
    }
    for (name, value) in env {
        if crate::native_engine::typed_value(switches, name).is_none() {
            command.env(name, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("dvr-tequila-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("launcher-config.json")
    }

    fn sent(path: &Path, settings: &str, switches: &str, amd: bool) -> Vec<(String, String)> {
        let mut command = Command::new("tequila.exe");
        command.args(["run", "title.exe", "--execute", "--console", "series-s"]);
        command.args(["--", "-skipToIIS"]);
        tell(&mut command, Some(path), settings, switches, amd);
        command
            .get_envs()
            .filter_map(|(name, value)| {
                Some((
                    name.to_string_lossy().into_owned(),
                    value?.to_string_lossy().into_owned(),
                ))
            })
            .collect()
    }

    fn value<'a>(env: &'a [(String, String)], name: &str) -> Option<&'a str> {
        env.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    #[test]
    fn a_native_start_is_told_what_tequilas_own_launcher_tells_it() {
        let path = scratch("told");
        let env = sent(&path, "", "", false);
        for (name, want) in [
            ("LARP_STEADY_INDIRECT_LIGHT", Some("0")),
            ("LARP_RT_FAR_OBJECTS", Some("0")),
            ("LARP_CONSOLE", Some("series-s")),
            ("LARP_SKIP_INTRO", Some("on")),
            ("LARP_FAST_STARTUP", None),
            ("LARP_RDNA2_BENT_CONES", None),
            ("LARP_FSR_FG_MOTION", None),
            ("LARP_FOG_FILTER", None),
            ("LARP_ASYNC_COMPUTE", None),
            ("LARP_PAD_MENU_CHORD", None),
            ("LARP_LOG_FILE", None),
        ] {
            assert_eq!(value(&env, name), want, "{name}");
        }
        assert_eq!(
            value(&sent(&path, "", "", true), "LARP_FSR_FG_MOTION"),
            Some("1")
        );
        let env = sent(&path, "skip_intro = all\n", "LARP_RT_FAR_OBJECTS=1", false);
        assert_eq!(value(&env, "LARP_SKIP_INTRO"), None);
        assert_eq!(
            value(&env, "LARP_RT_FAR_OBJECTS"),
            None,
            "what the player typed stays"
        );
        std::fs::write(
            &path,
            r#"{"launch":{"steadyLight":true,"rdna2ShadowFix":false,"fastStartup":false,"waterSparkles":true,"fogFilter":"off","padMenu":true,"padMenuChord":"LB+RB"}}"#,
        )
        .unwrap();
        let env = sent(&path, "", "", false);
        for (name, want) in [
            ("LARP_STEADY_INDIRECT_LIGHT", "0"),
            ("LARP_RDNA2_BENT_CONES", "0"),
            ("LARP_RDNA2_NIGHT_SHADOWS", "0"),
            ("LARP_FAST_STARTUP", "0"),
            ("LARP_ASYNC_COMPUTE", "0"),
            ("LARP_FOG_FILTER", "0"),
            ("LARP_PAD_MENU_CHORD", "LB+RB"),
        ] {
            assert_eq!(value(&env, name), Some(want), "{name}");
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn its_options_are_kept_in_tequilas_own_file() {
        let path = scratch("kept");
        std::fs::write(
            &path,
            r#"{"theme":"sunset","launch":{"console":"series-x"}}"#,
        )
        .unwrap();
        let shown = |key: &str| {
            view(&path, false)
                .into_iter()
                .find(|field| field.key == key)
                .map(|field| field.value)
                .unwrap()
        };
        assert_eq!(shown("fast_startup"), "on");
        assert_eq!(shown("steady_light"), "off");
        assert_eq!(
            (shown("fog_filter"), shown("pad_menu")),
            ("default".into(), "off".into())
        );
        for (key, to) in [
            ("steady_light", "on"),
            ("fast_startup", "off"),
            ("fog_filter", "on"),
            ("pad_menu", "LS+RS"),
        ] {
            assert!(owns(key));
            save(&path, key, to).unwrap();
            assert_eq!(shown(key), to, "{key}");
        }
        save(&path, "pad_menu", "off").unwrap();
        assert_eq!(shown("pad_menu"), "off");
        assert!(save(&path, "fog_filter", "maybe").is_err());
        assert!(save(&path, "pad_menu", "LB;RB").is_err());
        assert!(!owns("vsync") && save(&path, "vsync", "on").is_err());
        let kept = crate::vodka_settings::stored(&path);
        assert_eq!(kept["theme"], "sunset");
        assert_eq!(kept["launch"]["console"], "series-x");
        assert_eq!(kept["launch"]["steadyLightReviewed"], true);
        assert_eq!(kept["launch"]["padMenuChord"], "LS+RS");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
