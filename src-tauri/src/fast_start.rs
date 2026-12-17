use std::path::Path;

pub(crate) const VAR: &str = "LARP_LAZY_PIPELINES";
const HISTORY: &str = "drawn-history.txt";
const KEPT: usize = 12;
const MIN_DRAWN: usize = 500;
const STABLE_STARTS: usize = 3;
const STABLE_GROWTH_PERMILLE: usize = 30;

pub(crate) fn drawn_count(cache: &Path) -> usize {
    std::fs::read_to_string(cache.join("pipelines").join("drawn-pipelines.txt"))
        .map(|text| text.lines().filter(|line| !line.trim().is_empty()).count())
        .unwrap_or(0)
}

pub(crate) fn history(state: &Path) -> Vec<usize> {
    std::fs::read_to_string(state.join(HISTORY))
        .map(|text| {
            text.lines()
                .filter_map(|line| line.trim().parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn record(state: &Path, count: usize) -> Vec<usize> {
    let mut all = history(state);
    all.push(count);
    let start = all.len().saturating_sub(KEPT);
    let kept = all[start..].to_vec();
    let text: String = kept.iter().map(|n| format!("{n}\n")).collect();
    let _ = std::fs::create_dir_all(state);
    let _ = std::fs::write(state.join(HISTORY), text);
    kept
}

pub(crate) fn stable(history: &[usize]) -> bool {
    if history.len() < STABLE_STARTS {
        return false;
    }
    let last = &history[history.len() - STABLE_STARTS..];
    let (first, newest) = (last[0], last[STABLE_STARTS - 1]);
    newest >= MIN_DRAWN
        && newest >= first
        && (newest - first) * 1000 <= first * STABLE_GROWTH_PERMILLE
}

pub(crate) fn chosen(switches: &str) -> Option<bool> {
    let mut found = None;
    for line in switches.lines() {
        if let Some((key, value)) = line.split_once('=') {
            if key.trim() == VAR {
                found = match value.trim().to_ascii_lowercase().as_str() {
                    "1" | "on" | "true" | "yes" => Some(true),
                    "0" | "off" | "false" | "no" => Some(false),
                    _ => found,
                };
            }
        }
    }
    found
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Chosen(bool),
    Auto {
        on: bool,
        drawn: usize,
        starts: usize,
    },
}

pub(crate) fn decide(switches: &str, history: &[usize]) -> Decision {
    match chosen(switches) {
        Some(on) => Decision::Chosen(on),
        None => Decision::Auto {
            on: stable(history),
            drawn: history.last().copied().unwrap_or(0),
            starts: history.len(),
        },
    }
}

pub(crate) fn note(decision: &Decision) -> String {
    match decision {
        Decision::Chosen(true) => {
            "Fast start: on, as you chose. The game loads the shaders you used before at the start and makes the rest when a new place needs them.".to_owned()
        }
        Decision::Chosen(false) => {
            "Fast start: off, as you chose. The game makes every shader it has ever made before you play.".to_owned()
        }
        Decision::Auto { on: true, drawn, .. } => format!(
            "Fast start: on by itself. Your list of shaders used in play ({drawn}) has stopped growing, so only those load at the start instead of the whole list; a place you never visited may stutter once while its shaders are made."
        ),
        Decision::Auto { on: false, drawn, starts } => format!(
            "Fast start: off for now. Your list of shaders used in play ({drawn}) is still growing (starts counted: {starts}); it turns on by itself once it holds steady for {STABLE_STARTS} starts."
        ),
    }
}

pub(crate) fn pso_wait_ms(line: &str) -> Option<f64> {
    if !line.contains("hitch:") {
        return None;
    }
    let line = crate::telemetry::strip_ansi(line);
    let at = line.find("pso_wait_ms=")? + "pso_wait_ms=".len();
    let end = line[at..]
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .map_or(line.len(), |n| at + n);
    line[at..end].parse::<f64>().ok()
}

pub(crate) fn shader_waits(lines: &[String]) -> usize {
    lines
        .iter()
        .filter_map(|line| pso_wait_ms(line))
        .filter(|ms| *ms >= 20.0)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_start_turns_on_only_when_the_used_list_holds_steady() {
        assert!(!stable(&[]));
        assert!(!stable(&[2800, 2850]));
        assert!(stable(&[2800, 2850, 2880]));
        assert!(!stable(&[2000, 2500, 2880]));
        assert!(!stable(&[300, 305, 310]));
        assert!(stable(&[2900, 2800, 2950]));
        assert!(!stable(&[2900, 2800, 3100]));
        assert!(stable(&[1000, 2800, 2850, 2880]));
    }

    #[test]
    fn the_players_own_choice_wins_over_the_automatic_one() {
        let steady = [2800, 2850, 2880];
        assert_eq!(
            decide("", &steady),
            Decision::Auto {
                on: true,
                drawn: 2880,
                starts: 3
            }
        );
        assert_eq!(
            decide("LARP_LAZY_PIPELINES=0", &steady),
            Decision::Chosen(false)
        );
        assert_eq!(
            decide("A=1\nLARP_LAZY_PIPELINES = 1", &[10]),
            Decision::Chosen(true)
        );
        assert_eq!(
            decide("LARP_LAZY_PIPELINES=maybe", &[10]),
            Decision::Auto {
                on: false,
                drawn: 10,
                starts: 1
            }
        );
        assert!(note(&decide("", &steady)).contains("on by itself"));
        assert!(note(&decide("", &[10])).contains("off for now"));
    }

    #[test]
    fn the_history_keeps_the_last_starts_and_counts_the_used_list() {
        let dir = std::env::temp_dir().join(format!("dvr-fast-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = dir.join("cache");
        std::fs::create_dir_all(cache.join("pipelines")).unwrap();
        std::fs::write(
            cache.join("pipelines").join("drawn-pipelines.txt"),
            "a\nb\n\nc\n",
        )
        .unwrap();
        assert_eq!(drawn_count(&cache), 3);
        let state = dir.join("state");
        for n in 0..15 {
            record(&state, n);
        }
        let kept = history(&state);
        assert_eq!(kept.len(), KEPT);
        assert_eq!(kept.last(), Some(&14));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn shader_waits_count_hitches_that_waited_on_a_new_shader() {
        let lines = [
            "WARN larp_gpu::host: hitch: frame interval exceeded threshold dt_ms=90 pso_wait_ms=45.3 copies_ms=0.1".to_owned(),
            "WARN larp_gpu::host: hitch: frame interval exceeded threshold dt_ms=70 pso_wait_ms=0.0 copies_ms=0.1".to_owned(),
            "INFO something pso_wait_ms=99".to_owned(),
            "WARN larp_gpu::host: hitch: dt_ms=60 pso_wait_ms=20".to_owned(),
            "\x1b[33m WARN\x1b[0m \x1b[2mlarp_gpu::host\x1b[0m: hitch: frame interval exceeded threshold \x1b[3mpso_wait_ms\x1b[0m\x1b[2m=\x1b[0m31.0 \x1b[3mcopies_ms\x1b[0m".to_owned(),
        ];
        assert_eq!(shader_waits(&lines), 3);
    }
}
