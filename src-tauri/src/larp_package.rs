use crate::elsewhere::Carry;
use crate::launch_profile::Profile;
use std::path::{Path, PathBuf};

const FRAME_RATES: &[&str] = &["30", "40", "60", "120"];

fn without_comment(line: &str, marks: &[char]) -> String {
    let mut out = String::new();
    let (mut single, mut double) = (false, false);
    for c in line.chars() {
        match c {
            '\'' if !double => single = !single,
            '"' if !single => double = !double,
            c if marks.contains(&c) && !single && !double => break,
            _ => {}
        }
        out.push(c);
    }
    out.trim().to_owned()
}

pub(crate) struct Options {
    pub frame_rate: Option<String>,
    pub stream_budget: Option<u32>,
}

pub(crate) fn options_ini(text: &str) -> Options {
    let mut frame_rate = None;
    let mut stream_budget = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.split([';', '#']).next().unwrap_or_default().trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().to_ascii_lowercase();
        match key.trim().to_ascii_lowercase().as_str() {
            "frame_rate" => frame_rate = FRAME_RATES.contains(&value.as_str()).then_some(value),
            "stream_budget" => {
                stream_budget = (value.len() <= 7 && !value.starts_with('0'))
                    .then(|| value.parse::<u32>().ok())
                    .flatten()
                    .filter(|mb| *mb > 0);
            }
            _ => {}
        }
    }
    Options {
        frame_rate,
        stream_budget,
    }
}

pub(crate) fn user_env(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if let Some((name, value)) = line.split_once('=') {
            out.push((name.trim().to_ascii_uppercase(), value.trim().to_owned()));
        }
    }
    out
}

fn quoted(text: &str) -> Option<String> {
    let text = text.trim();
    if let Some(inner) = text.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')) {
        let mut out = String::new();
        let mut chars = inner.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\'' {
                chars.next_if_eq(&'\'')?;
            }
            out.push(c);
        }
        return Some(out);
    }
    let inner = text.strip_prefix('"').and_then(|t| t.strip_suffix('"'))?;
    (!inner.contains(['"', '$', '`'])).then(|| inner.to_owned())
}

fn joined(expression: &str, places: &[(&str, &Path)]) -> Option<String> {
    let expression = expression
        .trim()
        .strip_prefix('(')
        .and_then(|e| e.strip_suffix(')'))
        .unwrap_or(expression)
        .trim();
    let rest = expression
        .get(..9)
        .filter(|head| head.eq_ignore_ascii_case("join-path"))
        .map(|_| expression[9..].trim_start())?;
    let (base, child) = rest.split_once(char::is_whitespace)?;
    let (_, dir) = places
        .iter()
        .find(|(name, _)| base.eq_ignore_ascii_case(name))?;
    let child = quoted(child)?;
    let plain = !child.starts_with(['/', '\\'])
        && child
            .split(['/', '\\'])
            .filter(|part| !part.is_empty())
            .all(|part| part != "." && part != ".." && !part.contains(':'));
    (plain && !child.is_empty()).then(|| dir.join(child).display().to_string())
}

fn bare(expression: &str) -> Option<String> {
    let text = expression.trim();
    let plain = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._:-\\/".contains(c));
    plain.then(|| text.to_owned())
}

pub(crate) fn ps1_env(text: &str, root: &Path, script_dir: &Path) -> Vec<(String, String)> {
    let bin = root.join("bin");
    let places: [(&str, &Path); 3] = [
        ("$bin", bin.as_path()),
        ("$here", root),
        ("$PSScriptRoot", script_dir),
    ];
    let mut out = Vec::new();
    for raw in text.trim_start_matches('\u{feff}').lines() {
        let line = without_comment(raw, &['#']);
        let line = line.trim_end_matches(';').trim();
        let Some(rest) = line
            .get(..5)
            .filter(|head| head.eq_ignore_ascii_case("$env:"))
            .map(|_| &line[5..])
        else {
            continue;
        };
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        let (name, rest) = rest.split_at(end);
        let Some(expression) = rest.trim_start().strip_prefix('=') else {
            continue;
        };
        if name.is_empty() || expression.starts_with('=') {
            continue;
        }
        let value = quoted(expression)
            .or_else(|| joined(expression, &places))
            .or_else(|| bare(expression).filter(|v| !v.starts_with(['$', '('])));
        if let Some(value) = value {
            out.push((name.to_ascii_uppercase(), value));
        }
    }
    out
}

pub(crate) fn read(root: &Path, profile: &Profile, launcher: &str, repo: &str) -> Carry {
    let mut carry = Carry {
        launcher: launcher.to_owned(),
        repo: repo.to_owned(),
        ..Carry::default()
    };
    let read_small = |path: &Path| -> Option<String> {
        std::fs::metadata(path)
            .ok()
            .filter(|m| m.is_file() && m.len() <= 256 * 1024)?;
        std::fs::read_to_string(path).ok()
    };
    let take = |file: PathBuf, found: Vec<(String, String)>, carry: &mut Carry| {
        let before = carry.clone();
        for (name, value) in found {
            carry.take(&name, &value, Some(profile));
        }
        if *carry != before && !carry.from.contains(&file) {
            carry.from.push(file);
        }
    };
    let script = root.join("bin").join("launch.ps1");
    if let Some(text) = read_small(&script) {
        let found = ps1_env(&text, root, &root.join("bin"));
        take(script, found, &mut carry);
    }
    let ini = root.join("options.ini");
    if let Some(text) = read_small(&ini) {
        let options = options_ini(&text);
        let rate = options
            .frame_rate
            .map(|fps| (profile.frame_rate_var.to_owned(), fps));
        take(ini.clone(), rate.into_iter().collect(), &mut carry);
        if let Some(mb) = options.stream_budget {
            carry.args.push(format!("{} {mb}", profile.stream_budget));
            if !carry.from.contains(&ini) {
                carry.from.push(ini);
            }
        }
    }
    let env = root.join("user.env");
    if let Some(text) = read_small(&env) {
        take(env, user_env(&text), &mut carry);
    }
    let user = root.join("user.ps1");
    if let Some(text) = read_small(&user) {
        let found = ps1_env(&text, root, root);
        take(user, found, &mut carry);
    }
    carry
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAUNCH_PS1: &str = r#"# Starts the game with the program in this folder, in its window, and waits for it to end. Started by
# series-x.cmd (the game sees an Xbox Series X) and series-s.cmd (which passes -SeriesS); both hand on
param([switch]$Intro, [switch]$SeriesS)
$ErrorActionPreference = 'Stop'
$bin = $PSScriptRoot
$here = Split-Path -Parent $bin

# options.ini: `key = value` lines, `;` starts a comment. A key left out keeps the value below.
$ini = Join-Path $here 'options.ini'
$opt = @{ frame_rate = '60'; stream_budget = 'default' }

# Only these switches: none taken over from the shell this is started in.
Get-ChildItem env:LARP_* | ForEach-Object { Remove-Item "env:$($_.Name)" }
$env:LARP_CACHE_DIR = Join-Path $here 'cache'
$env:LARP_DATA_DIR = Join-Path $here 'data'
$env:LARP_FRAME_RATE = $opt['frame_rate']
$env:LARP_DLSS_PATH = Join-Path $bin 'dlss'
$env:LARP_FSR_PATH = Join-Path $bin 'fsr'
$env:LARP_DS_TRIGGERS = '1'
$env:LARP_PROMPTS = 'auto'
$env:LARP_TRAINER = '1'
# Optional: uncomment to enable MFGUnlocker (DLSS FG on RTX 30-series) or HDR10 output:
# $env:LARP_MFG_UNLOCKER = '1'
# $env:LARP_HDR = '1'
"#;

    const OPTIONS_INI: &str = "; What series-x.cmd and series-s.cmd start the game with: read at each launch.\r\n\r\n; Frames a second the game aims for: 30, 40, 60. The game's own is 30.\r\nframe_rate = 40\r\n\r\n; The game's budget for streamed textures and geometry in MB: default, or a number lower than\r\nstream_budget = 2600\r\nwave_lanes = 32\r\n";

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("dvr-larp-package-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("bin")).unwrap();
        dir
    }

    fn larp() -> &'static Profile {
        &crate::launch_profile::PROFILES[0]
    }

    #[test]
    fn options_ini_is_read_the_way_the_launch_script_reads_it() {
        let options = options_ini(OPTIONS_INI);
        assert_eq!(options.frame_rate.as_deref(), Some("40"));
        assert_eq!(options.stream_budget, Some(2600));
        let defaults = options_ini("frame_rate = 60 ; mine\nstream_budget = default\n");
        assert_eq!(defaults.frame_rate.as_deref(), Some("60"));
        assert_eq!(defaults.stream_budget, None);
        let odd = options_ini("frame_rate = 75\nstream_budget = 012\n");
        assert_eq!(odd.frame_rate, None);
        assert_eq!(odd.stream_budget, None);
        let huge = options_ini("stream_budget = 99999999\n");
        assert_eq!(huge.stream_budget, None);
    }

    #[test]
    fn the_launch_scripts_own_switches_are_read_without_its_expressions() {
        let root = Path::new("C:\\Games\\Larp");
        let found = ps1_env(LAUNCH_PS1, root, &root.join("bin"));
        let get = |name: &str| {
            found
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(get("LARP_TRAINER"), Some("1"));
        assert_eq!(get("LARP_DS_TRIGGERS"), Some("1"));
        assert_eq!(get("LARP_PROMPTS"), Some("auto"));
        assert_eq!(
            get("LARP_CACHE_DIR"),
            Some(root.join("cache").display().to_string().as_str())
        );
        assert_eq!(
            get("LARP_DLSS_PATH"),
            Some(root.join("bin").join("dlss").display().to_string().as_str())
        );
        assert_eq!(get("LARP_FRAME_RATE"), None);
        assert_eq!(get("LARP_MFG_UNLOCKER"), None);
        assert_eq!(get("LARP_HDR"), None);
    }

    #[test]
    fn user_files_override_in_the_launchers_own_order() {
        let found = ps1_env(
            "$env:LARP_A = \"x\" # note\n$ENV:larp_b='it''s'\n$env:LARP_C = \"$home\\x\"\n$env:LARP_D = 5;\n$env:LARP_E = (Get-Date)\n$env:LARP_F = Join-Path $bin '..\\up'\nif ($x) { $env:LARP_G = '1' }\n",
            Path::new("C:\\L"),
            Path::new("C:\\L"),
        );
        assert_eq!(
            found,
            vec![
                ("LARP_A".to_owned(), "x".to_owned()),
                ("LARP_B".to_owned(), "it's".to_owned()),
                ("LARP_D".to_owned(), "5".to_owned()),
            ]
        );
        assert_eq!(
            user_env(
                "# Override the frame-rate cap\nLARP_FRAME_RATE=30\n\n; old\nlarp_trainer = 0\n"
            ),
            vec![
                ("LARP_FRAME_RATE".to_owned(), "30".to_owned()),
                ("LARP_TRAINER".to_owned(), "0".to_owned())
            ]
        );
    }

    #[test]
    fn a_larpcity_folder_brings_its_launch_settings_but_not_dvrs_own_ones() {
        let root = temp("folder");
        std::fs::write(root.join("bin").join("launch.ps1"), LAUNCH_PS1).unwrap();
        std::fs::write(root.join("options.ini"), OPTIONS_INI).unwrap();
        std::fs::write(
            root.join("user.env"),
            "LARP_D3D12_DRED=1\nLARP_FRAME_RATE=30\n",
        )
        .unwrap();
        std::fs::create_dir_all(root.join("bin").join("mfg-unlocker")).unwrap();
        let dll = root
            .join("bin")
            .join("mfg-unlocker")
            .join("MFGUnlocker.dll");
        std::fs::write(&dll, b"MZ").unwrap();
        let rel = if cfg!(windows) {
            "mfg-unlocker\\MFGUnlocker.dll"
        } else {
            "mfg-unlocker/MFGUnlocker.dll"
        };
        std::fs::write(
            root.join("user.ps1"),
            format!("$env:LARP_MFG_UNLOCKER = '1'\n$env:LARP_MFG_UNLOCKER_DLL = Join-Path $bin '{rel}'\n$env:LARP_SDL_PATH = '\\\\203.0.113.5\\s'\n$env:LARP_TRAINER = '0'\n"),
        )
        .unwrap();
        let carry = read(&root, larp(), "Americas Launcher", "larpcity/larp");
        assert_eq!(
            carry.switches,
            vec![
                ("LARP_D3D12_DRED".to_owned(), "1".to_owned()),
                ("LARP_MFG_UNLOCKER".to_owned(), "1".to_owned()),
                (
                    "LARP_MFG_UNLOCKER_DLL".to_owned(),
                    dll.display().to_string()
                ),
                ("LARP_TRAINER".to_owned(), "0".to_owned()),
            ]
        );
        assert_eq!(carry.frame_rate, Some(30));
        assert!(carry.not_carried.is_empty());
        assert_eq!(carry.args, vec!["--stream-budget 2600".to_owned()]);
        assert_eq!(
            carry.from,
            vec![
                root.join("bin").join("launch.ps1"),
                root.join("options.ini"),
                root.join("user.env"),
                root.join("user.ps1"),
            ]
        );
        assert_eq!(carry.repo, "larpcity/larp");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_v1_3_package_brings_the_trainer_and_the_stream_budget() {
        let root = temp("v130");
        std::fs::write(root.join("bin").join("launch.ps1"), LAUNCH_PS1).unwrap();
        std::fs::write(
            root.join("options.ini"),
            "frame_rate = 60\r\nstream_budget = 2600\r\n",
        )
        .unwrap();
        let carry = read(&root, larp(), "Americas Launcher", "larpcity/larp");
        assert_eq!(
            carry.switches,
            vec![("LARP_TRAINER".to_owned(), "1".to_owned())]
        );
        assert_eq!(carry.frame_rate, None, "60 is DVR's own default");
        assert_eq!(carry.args, vec!["--stream-budget 2600".to_owned()]);
        let empty = temp("empty");
        assert!(read(&empty, larp(), "", "larpcity/larp").is_empty());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&empty);
    }

    #[test]
    fn the_last_word_on_the_frame_rate_and_the_unlocker_wins_and_what_dvr_cannot_keep_is_named() {
        let root = temp("last-word");
        std::fs::write(root.join("options.ini"), "frame_rate = 40\n").unwrap();
        std::fs::write(
            root.join("user.env"),
            "LARP_FRAME_RATE=60\nLARP_MFG_UNLOCKER=1\n",
        )
        .unwrap();
        let carry = read(&root, larp(), "", "larpcity/larp");
        assert_eq!(carry.frame_rate, None);
        assert_eq!(
            carry.switches,
            vec![("LARP_MFG_UNLOCKER".to_owned(), "1".to_owned())]
        );
        assert_eq!(
            carry.from,
            vec![root.join("options.ini"), root.join("user.env")]
        );
        std::fs::write(
            root.join("user.ps1"),
            "$env:LARP_FRAME_RATE = '20'\n$env:LARP_MFG_UNLOCKER = 'C:\\Tools\\MFGUnlocker.dll'\n",
        )
        .unwrap();
        let carry = read(&root, larp(), "", "larpcity/larp");
        assert_eq!(carry.frame_rate, None);
        assert!(carry.switches.is_empty());
        assert_eq!(carry.not_carried, ["LARP_FRAME_RATE", "LARP_MFG_UNLOCKER"]);
        assert!(!carry.is_empty());
        std::fs::write(root.join("user.ps1"), "$env:LARP_MFG_UNLOCKER = 'off'\n").unwrap();
        let carry = read(&root, larp(), "", "larpcity/larp");
        assert_eq!(
            carry.switches,
            vec![("LARP_MFG_UNLOCKER".to_owned(), "off".to_owned())]
        );
        assert!(carry.not_carried.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
