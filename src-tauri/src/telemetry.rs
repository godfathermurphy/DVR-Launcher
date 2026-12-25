use crate::diagnose;
use crate::known_problems;
use crate::play_stats::renderer_fps;
use crate::session_record::{Diag, Telemetry};
use std::borrow::Cow;
use std::collections::BTreeSet;

pub(crate) const PARSER: u32 = 1;
const LINE_BYTES: usize = 8 * 1024;
const KEPT_LINES: usize = 32;
const PROCESSES: usize = 16;
const IDS: usize = 16;
const ID_CHARS: usize = 64;

#[derive(Clone, Debug, Default)]
pub(crate) struct Context {
    pub slug: String,
    pub gpu: Option<&'static str>,
    pub switches: String,
    pub agility: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct Process {
    made: Option<u64>,
    loaded: Option<u64>,
    refused_lines: u64,
    refused_summary: u64,
    guard_lines: u64,
    guard_most: u64,
    device_removed: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Printed {
    Unknown,
    Version(String),
    WindowsOwn,
}

pub(crate) struct Observer {
    context: Context,
    manifest: Option<known_problems::Manifest>,
    processes: Vec<Process>,
    renderer: bool,
    rejected: u64,
    first_frame: Option<f64>,
    first_reading: Option<f64>,
    agility: Printed,
    kept: Vec<String>,
    kept_ids: BTreeSet<String>,
    guard_kept: bool,
    driver_kept: bool,
    shader_prep: Option<f64>,
    fixes: Vec<String>,
    switches: u32,
    started: Option<std::time::Instant>,
}

impl Observer {
    pub(crate) fn new(context: Context) -> Self {
        Self {
            context,
            manifest: known_problems::shipped().ok(),
            processes: Vec::new(),
            renderer: false,
            rejected: 0,
            first_frame: None,
            first_reading: None,
            agility: Printed::Unknown,
            kept: Vec::new(),
            kept_ids: BTreeSet::new(),
            guard_kept: false,
            driver_kept: false,
            shader_prep: None,
            fixes: Vec::new(),
            switches: 0,
            started: None,
        }
    }

    pub(crate) fn agility(&mut self, version: Option<String>) {
        self.context.agility = version;
    }

    pub(crate) fn spawned(&mut self, switches: u32) {
        self.started.get_or_insert_with(std::time::Instant::now);
        if self.processes.len() < PROCESSES {
            self.processes.push(Process::default());
        }
        self.switches = self.switches.max(switches);
    }

    pub(crate) fn add_shader_prep(&mut self, seconds: f64) {
        if seconds.is_finite() && seconds >= 0.0 {
            *self.shader_prep.get_or_insert(0.0) += seconds;
        }
    }

    pub(crate) fn fixes(&mut self, ids: &[&str]) {
        for id in ids {
            if !self.fixes.iter().any(|have| have == id) && self.fixes.len() < IDS {
                self.fixes.push(id.chars().take(ID_CHARS).collect());
            }
        }
    }

    fn process(&mut self) -> &mut Process {
        if self.processes.is_empty() {
            self.processes.push(Process::default());
        }
        let last = self.processes.len() - 1;
        &mut self.processes[last]
    }

    pub(crate) fn observe(&mut self, line: &str) {
        let seconds = self.started.map_or(0.0, |at| at.elapsed().as_secs_f64());
        self.line(line, seconds);
    }

    pub(crate) fn line(&mut self, raw: &str, seconds: f64) {
        let line = strip_ansi(head(raw));
        let line = line.as_ref();
        let seconds = if seconds.is_finite() && seconds >= 0.0 {
            seconds
        } else {
            0.0
        };
        if line.contains("_gpu::") {
            self.renderer = true;
        }
        self.known_problems(line);
        if renderer_fps(line).is_some() {
            self.renderer = true;
            self.first_reading.get_or_insert(seconds);
            return;
        }
        if line.contains("first frame presented") && self.first_frame.is_none() {
            if self.processes.len() <= 1 {
                self.first_frame = field(line, "ms").map(|ms| ms as f64 / 1000.0);
            }
            return;
        }
        if line.contains("host pipeline library saved") {
            let (made, loaded) = (field(line, "made"), field(line, "loaded"));
            let process = self.process();
            process.made = made.or(process.made);
            process.loaded = loaded.or(process.loaded);
            return;
        }
        if line.contains("pipeline library rejected") || line.contains("pipelines.rejected") {
            self.rejected += 1;
            return;
        }
        if line.contains("memory guard: a compile is put off") {
            let so_far = field(line, "so_far");
            let process = self.process();
            process.guard_lines += 1;
            process.guard_most = process.guard_most.max(so_far.unwrap_or(0));
            return;
        }
        if line.contains("host pipeline failed") && has_out_of_memory(line) {
            self.process().refused_lines += 1;
            return;
        }
        if let Some(count) = refused_in_summary(line) {
            let process = self.process();
            process.refused_summary = process.refused_summary.max(count);
            return;
        }
        if device_removed(line) {
            self.process().device_removed = true;
            return;
        }
        if let Some(printed) = agility_line(line) {
            self.agility = printed;
        }
    }

    fn known_problems(&mut self, line: &str) {
        if self.kept.len() >= KEPT_LINES {
            return;
        }
        let one = [line];
        let mut fresh = diagnose::from_log_ids(&one)
            .into_iter()
            .any(|(id, _)| !self.kept_ids.contains(id));
        if !fresh {
            if let Some(manifest) = &self.manifest {
                let owned = [line.to_string()];
                fresh = self
                    .symptoms(manifest, &owned)
                    .iter()
                    .any(|id| !self.kept_ids.contains(id));
            }
        }
        let guard = !self.guard_kept && line.contains("memory guard: a compile is put off");
        let driver = !self.driver_kept && crate::pc_checks::names_old_driver(line);
        if fresh || guard || driver {
            self.guard_kept |= guard;
            self.driver_kept |= driver;
            for (id, _) in diagnose::from_log_ids(&one) {
                self.kept_ids.insert(id.to_string());
            }
            if let Some(manifest) = &self.manifest {
                let owned = [line.to_string()];
                for id in self.symptoms(manifest, &owned) {
                    self.kept_ids.insert(id);
                }
            }
            self.kept.push(line.to_string());
        }
    }

    pub(crate) fn kept(&self) -> &[String] {
        &self.kept
    }

    fn symptoms(&self, manifest: &known_problems::Manifest, lines: &[String]) -> Vec<String> {
        known_problems::matching(
            manifest,
            &self.context.slug,
            self.context.gpu,
            lines,
            &self.context.switches,
        )
        .into_iter()
        .filter(|entry| entry.symptom.is_some())
        .map(|entry| entry.id.clone())
        .collect()
    }

    pub(crate) fn finish(&self) -> (Telemetry, Diag) {
        let renderer = self.renderer;
        let count =
            |f: fn(&Process) -> u64| renderer.then(|| small(self.processes.iter().map(f).sum()));
        let saved: Vec<&Process> = self
            .processes
            .iter()
            .filter(|p| p.made.is_some() || p.loaded.is_some())
            .collect();
        let sum = |f: fn(&Process) -> Option<u64>| {
            (!saved.is_empty()).then(|| small(saved.iter().filter_map(|p| f(p)).sum()))
        };
        let tel = Telemetry {
            rv: None,
            ttff: self.first_frame.or(self.first_reading).map(tenth),
            shp: self.shader_prep.map(tenth),
            pmade: sum(|p| p.made),
            ploaded: sum(|p| p.loaded),
            prej: renderer.then_some(small(self.rejected)),
            prefused: count(|p| p.refused_lines.max(p.refused_summary)),
            mguard: count(|p| p.guard_most.max(p.guard_lines)),
            devrm: count(|p| u64::from(p.device_removed)),
            dips: None,
        };
        let mut kp: BTreeSet<String> = diagnose::from_log_ids(&self.kept)
            .into_iter()
            .map(|(id, _)| id.to_string())
            .collect();
        if let Some(manifest) = &self.manifest {
            kp.extend(self.symptoms(manifest, &self.kept));
        }
        let agi = match &self.agility {
            Printed::Version(version) => Some(version.clone()),
            Printed::WindowsOwn => None,
            Printed::Unknown => self.context.agility.clone().filter(|v| plain_version(v)),
        };
        let diag = Diag {
            kp: Some(
                kp.into_iter()
                    .filter(|id| id.chars().count() <= ID_CHARS)
                    .take(IDS)
                    .collect(),
            ),
            fix: Some(self.fixes.clone()),
            agi,
            sw: (!self.processes.is_empty()).then_some(self.switches),
        };
        (tel, diag)
    }

    pub(crate) fn summary(tel: &Telemetry, diag: &Diag) -> String {
        let n = |v: Option<u32>| v.map_or("-".to_string(), |v| v.to_string());
        let s = |v: Option<f64>| v.map_or("-".to_string(), |v| format!("{v:.1}"));
        format!(
            "Build telemetry (parser {PARSER}): first frame {} s, shader preparation {} s, pipelines made {} loaded {}, library rejected {}, refused for memory {}, memory guard {}, device lost {}, dips {}; known problems {}; fixes {}; Agility {}; switches {}",
            s(tel.ttff),
            s(tel.shp),
            n(tel.pmade),
            n(tel.ploaded),
            n(tel.prej),
            n(tel.prefused),
            n(tel.mguard),
            n(tel.devrm),
            n(tel.dips),
            diag.kp.as_ref().filter(|v| !v.is_empty()).map_or("none".into(), |v| v.join(", ")),
            diag.fix.as_ref().filter(|v| !v.is_empty()).map_or("none".into(), |v| v.join(", ")),
            diag.agi.as_deref().unwrap_or("-"),
            n(diag.sw),
        )
    }
}

fn small(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

pub(crate) fn switch_count<'a>(names: impl Iterator<Item = &'a std::ffi::OsStr>) -> u32 {
    names
        .filter_map(|name| name.to_str())
        .filter(|name| name.starts_with("VICTORY_") || name.starts_with("KLBF_"))
        .count() as u32
}

fn tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn head(line: &str) -> &str {
    if line.len() <= LINE_BYTES {
        return line;
    }
    let mut end = LINE_BYTES;
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    &line[..end]
}

pub(crate) fn strip_ansi(line: &str) -> Cow<'_, str> {
    if !line.contains('\x1b') {
        return Cow::Borrowed(line);
    }
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') => {
                for c in chars.by_ref() {
                    if ('\x40'..='\x7e').contains(&c) {
                        break;
                    }
                }
            }
            Some(']') => {
                for c in chars.by_ref() {
                    if c == '\x07' || c == '\x1b' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    Cow::Owned(out)
}

fn field(line: &str, name: &str) -> Option<u64> {
    let key = format!(" {name}=");
    let at = line.find(&key)? + key.len();
    let digits: String = line[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .take(20)
        .collect();
    digits.parse().ok()
}

fn has_out_of_memory(line: &str) -> bool {
    line.contains("0x8007000e") || line.contains("0x8007000E")
}

fn refused_in_summary(line: &str) -> Option<u64> {
    let (_, rest) = line.split_once("pipeline failures: ")?;
    let (_, reasons) = rest.split_once("host pipelines failed (")?;
    let reasons = reasons
        .split_once(')')
        .map_or(reasons, |(inside, _)| inside);
    Some(
        reasons
            .split("; ")
            .filter(|reason| has_out_of_memory(reason))
            .filter_map(|reason| reason.split_whitespace().next()?.parse::<u64>().ok())
            .sum(),
    )
}

fn device_removed(line: &str) -> bool {
    if diagnose::only_advice(line) {
        return false;
    }
    let lower = line.to_ascii_lowercase();
    diagnose::DEVICE_REMOVED_TOKENS
        .iter()
        .chain(&["DXGI_ERROR_DEVICE_HUNG", "0x887A0006"])
        .any(|token| lower.contains(&token.to_ascii_lowercase()))
}

fn agility_line(line: &str) -> Option<Printed> {
    if let Some((_, rest)) = line.split_once(" is the D3D12 Agility SDK ") {
        let version: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .take(16)
            .collect();
        let version = version.trim_end_matches('.').to_string();
        return plain_version(&version).then_some(Printed::Version(version));
    }
    line.contains("is not a D3D12 Agility SDK runtime Windows can use")
        .then_some(Printed::WindowsOwn)
}

fn plain_version(text: &str) -> bool {
    (3..=16).contains(&text.len())
        && text.contains('.')
        && text.split('.').all(|part| {
            !part.is_empty() && part.len() <= 5 && part.bytes().all(|b| b.is_ascii_digit())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ISSUE_101: &str = include_str!("../fixtures/telemetry/issue-101-device-removed.txt");
    const ISSUE_66: &str = include_str!("../fixtures/telemetry/issue-66-unhandled-exception.txt");
    const NVIDIA_COMMIT: &str = include_str!("../fixtures/telemetry/nvidia-commit-memory.txt");

    fn context() -> Context {
        Context {
            slug: "trustno1-coder_VIctory-NVIDIA".into(),
            gpu: Some("nvidia"),
            switches: String::new(),
            agility: Some("1.620.2".into()),
        }
    }

    fn run(log: &str) -> Observer {
        let mut observer = Observer::new(context());
        observer.spawned(3);
        for (i, line) in log.lines().enumerate() {
            observer.line(line, i as f64);
        }
        observer
    }

    #[test]
    fn colour_codes_are_stripped_whole() {
        let line = "\x1b[2m2026-11-28T23:50:41.198956Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mvictory_gpu::host\x1b[0m\x1b[2m:\x1b[0m 243.7 fps, 4.1 ms/frame";
        assert_eq!(
            strip_ansi(line),
            "2026-11-28T23:50:41.198956Z  INFO victory_gpu::host: 243.7 fps, 4.1 ms/frame"
        );
        assert_eq!(strip_ansi("plain"), Cow::Borrowed("plain"));
        assert_eq!(strip_ansi("cut \x1b["), "cut ");
        assert_eq!(strip_ansi("\x1b]0;title\x07after"), "after");
    }

    #[test]
    fn a_device_lost_after_eight_minutes_counts_once_and_names_its_problem() {
        let (tel, diag) = run(ISSUE_101).finish();
        assert_eq!(tel.devrm, Some(1), "several lines, one loss");
        assert_eq!(tel.prefused, Some(0));
        assert_eq!(tel.mguard, Some(0));
        assert_eq!(tel.prej, Some(0));
        assert_eq!(tel.pmade, None, "the crash saved no library");
        assert_eq!(tel.rv, None);
        assert_eq!(tel.ttff, None, "the tail has no reading");
        assert_eq!(
            diag.kp,
            Some(vec![diagnose::LOG_DEVICE_REMOVED.to_string()])
        );
        assert_eq!(diag.sw, Some(3));
    }

    #[test]
    fn advice_about_a_lost_device_is_not_a_lost_device() {
        let advice = "[advisor] NVIDIA shader heap is at default 512 MiB (can cause 0x887A0005 Device Lost crashes).";
        assert!(!device_removed(advice));
        assert!(!diagnose::from_log_ids(&[advice])
            .iter()
            .any(|(id, _)| *id == diagnose::LOG_DEVICE_REMOVED));
        let lost = "Present failed: 0x887A0005";
        assert!(device_removed(lost));
        assert!(diagnose::from_log_ids(&[advice, lost])
            .iter()
            .any(|(id, _)| *id == diagnose::LOG_DEVICE_REMOVED));
    }

    #[test]
    fn an_unhandled_exception_with_ansi_codes_is_read() {
        let (tel, diag) = run(ISSUE_66).finish();
        assert_eq!(
            diag.kp,
            Some(vec![diagnose::LOG_UNHANDLED_EXCEPTION.to_string()])
        );
        assert_eq!(tel.devrm, Some(0));
        let at = ISSUE_66
            .lines()
            .position(|line| line.contains(" fps, "))
            .unwrap();
        assert_eq!(tel.ttff, Some(at as f64));
    }

    #[test]
    fn the_commit_running_out_gives_refusals_guard_counts_and_the_library() {
        let observer = run(NVIDIA_COMMIT);
        let (tel, diag) = observer.finish();
        let kp = diag.kp.clone().unwrap();
        assert_eq!(tel.ttff, Some(41.2), "first frame presented ms=41234");
        assert_eq!(tel.pmade, Some(413));
        assert_eq!(tel.ploaded, Some(407));
        assert_eq!(
            tel.mguard,
            Some(1024),
            "the largest so_far, not the line count"
        );
        assert_eq!(tel.prefused, Some(1137), "the summary's 0x8007000e reasons");
        assert_eq!(tel.prej, Some(1));
        assert_eq!(
            diag.agi.as_deref(),
            Some("1.618"),
            "the printed version wins"
        );
        assert!(
            kp.contains(&diagnose::LOG_COMMIT_MEMORY.to_string()),
            "{kp:?}"
        );
        assert!(!kp.contains(&diagnose::LOG_OUT_OF_MEMORY.to_string()));
        assert!(observer.kept.len() <= 4, "{:?}", observer.kept);
        let json = serde_json::to_string(&(tel, diag)).unwrap();
        for leak in ["Users", "D3D12Core", "37e19ccb", "\\"] {
            assert!(!json.contains(leak), "{json}");
        }
    }

    #[test]
    fn the_first_reading_times_ttff_without_a_first_frame_line() {
        let mut observer = Observer::new(Context::default());
        observer.line(
            "\x1b[2mvictory_gpu::host\x1b[0m: 12.0 fps, 80.0 ms/frame",
            37.25,
        );
        observer.line("victory_gpu::host: 40.0 fps, 25.0 ms/frame", 42.0);
        let (tel, _) = observer.finish();
        assert_eq!(tel.ttff, Some(37.3));
        assert_eq!(tel.devrm, Some(0));
        assert_eq!(tel.dips, None, "play_stats.rs fills it");
    }

    #[test]
    fn a_build_without_renderer_output_measures_nothing() {
        let mut observer = Observer::new(Context {
            agility: Some("1.620.2".into()),
            ..Context::default()
        });
        observer.line("Compiling the world", 1.0);
        observer.fixes(&[diagnose::FIX_AGILITY, diagnose::FIX_AGILITY]);
        observer.add_shader_prep(80.0);
        observer.add_shader_prep(3.26);
        observer.add_shader_prep(f64::NAN);
        let (tel, diag) = observer.finish();
        assert_eq!(
            tel,
            Telemetry {
                shp: Some(83.3),
                ..Telemetry::default()
            }
        );
        assert_eq!(diag.fix, Some(vec![diagnose::FIX_AGILITY.to_string()]));
        assert_eq!(diag.agi.as_deref(), Some("1.620.2"), "the launcher's check");
        assert_eq!(diag.kp, Some(Vec::new()));
        assert_eq!(diag.sw, None, "no game process started");
        assert!(Observer::summary(&tel, &diag).starts_with("Build telemetry (parser 1)"));
    }

    #[test]
    fn windows_own_runtime_means_no_agility_and_versions_stay_plain() {
        let mut observer = Observer::new(context());
        observer.line(r"C:\Games\VI\D3D12\D3D12Core.dll is not a D3D12 Agility SDK runtime Windows can use: Windows' own is used.", 0.0);
        assert_eq!(observer.finish().1.agi, None);
        assert_eq!(agility_line("x is the D3D12 Agility SDK 1.: asking"), None);
        assert!(!plain_version("1.620.2-beta"));
        assert!(plain_version("1.620.2"));
    }

    #[test]
    fn restarts_add_up_per_process_and_memory_stays_bounded() {
        let mut observer = Observer::new(context());
        for run in 0..3 {
            observer.spawned(run);
            observer.line("INFO victory_gpu::pipeline::library: host pipeline library saved bytes=1 made=10 loaded=5", 1.0);
            observer.line(
                "ERROR victory_gpu::host: host GPU device removed (0x887A0005)",
                2.0,
            );
            observer.line("VIctory: host GPU failure: device removed", 2.0);
        }
        let (tel, diag) = observer.finish();
        assert_eq!(
            (tel.pmade, tel.ploaded, tel.devrm),
            (Some(30), Some(15), Some(3))
        );
        assert_eq!(diag.sw, Some(2));
        for i in 0..2_000 {
            observer.line(
                &format!("VIctory: unhandled exception 0x{i:08x} at x+0x1"),
                3.0,
            );
            observer.line(&"é".repeat(LINE_BYTES), 3.0);
        }
        assert!(observer.kept.len() <= KEPT_LINES);
    }

    #[test]
    fn garbage_never_panics() {
        let mut observer = Observer::new(context());
        for line in [
            "",
            "\x1b",
            "\x1b[",
            "victory_gpu::host:  fps, ms/frame",
            "victory_gpu::host: inf fps, 1 ms/frame",
            "pipeline failures: x host pipelines failed (",
            "pipeline failures: 3 host pipelines failed (99999999999999999999999 compute 0x8007000e)",
            "host pipeline library saved made=",
            "memory guard: a compile is put off so_far=18446744073709551616",
            "first frame presented ms=-1",
        ] {
            observer.line(line, f64::NAN);
        }
        let (tel, _) = observer.finish();
        assert_eq!(tel.prefused, Some(0));
    }

    #[test]
    fn switches_are_counted_by_their_prefix() {
        let names = ["VICTORY_SCALE", "KLBF_PRESET", "PATH", "victory_lower"];
        assert_eq!(
            switch_count(names.iter().map(|n| std::ffi::OsStr::new(*n))),
            2
        );
    }
}
