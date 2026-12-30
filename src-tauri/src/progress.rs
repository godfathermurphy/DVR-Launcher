use regex::Regex;
use serde::Serialize;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Receiving,
    Resolving,
    CheckingOut,
    Compiling,
    Translating,
    Pipelines,
    Storing,
    Copying,
    Moving,
    Downloading,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub phase: Phase,
    pub done: u64,
    pub total: Option<u64>,
    pub failed: u64,
    pub name: Option<String>,
    pub rate: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failed {
    Keep,
    Set(u64),
    One,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Update {
    phase: Phase,
    done: Option<u64>,
    total: Option<u64>,
    failed: Failed,
    complete: bool,
    bar: bool,
    step: bool,
    left: Option<u64>,
}

impl Update {
    fn new(phase: Phase) -> Self {
        Self {
            phase,
            done: None,
            total: None,
            failed: Failed::Keep,
            complete: false,
            bar: false,
            step: false,
            left: None,
        }
    }
    fn count(phase: Phase, done: u64, total: Option<u64>) -> Self {
        Self {
            done: Some(done),
            total,
            ..Self::new(phase)
        }
    }
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("progress pattern"))
}

macro_rules! pattern {
    ($p:expr) => {{
        static CELL: OnceLock<Regex> = OnceLock::new();
        re(&CELL, $p)
    }};
}

fn num(text: &str) -> u64 {
    text.parse().unwrap_or(0)
}

fn plain(line: &str) -> std::borrow::Cow<'_, str> {
    if line.contains('\x1b') {
        pattern!(r"\x1b\[[0-9;?]*[A-Za-z]").replace_all(line, "")
    } else {
        line.into()
    }
}

fn parse(line: &str) -> Option<Update> {
    let line = plain(line);
    let t = line.trim();
    if !t.bytes().any(|b| b.is_ascii_digit()) && !t.starts_with("Compiling ") {
        return None;
    }
    counted(t)
        .or_else(|| git(t))
        .or_else(|| cargo(t))
        .or_else(|| shaders(t, &line))
        .or_else(|| pipelines(t))
}

const COUNTED: &str = "@progress ";

pub(crate) fn for_the_bar_only(line: &str) -> bool {
    plain(line).trim_start().starts_with(COUNTED)
}

fn counted(t: &str) -> Option<Update> {
    let mut words = t.strip_prefix(COUNTED)?.split_whitespace();
    let phase = match words.next()? {
        "shaders" => Phase::Translating,
        "pipelines" => Phase::Pipelines,
        _ => return None,
    };
    let done = words.next()?.parse().ok()?;
    let total: u64 = words.next()?.parse().ok()?;
    Some(Update::count(phase, done, Some(total)))
}

fn git(t: &str) -> Option<Update> {
    let m = pattern!(r"^(remote: )?([A-Za-z][A-Za-z ]+):\s+\d+% \((\d+)/(\d+)\)").captures(t)?;
    if m.get(1).is_some() {
        return Some(Update::new(Phase::Receiving));
    }
    let phase = match &m[2] {
        "Receiving objects" => Phase::Receiving,
        "Resolving deltas" => Phase::Resolving,
        "Updating files" | "Checking out files" => Phase::CheckingOut,
        _ => return None,
    };
    Some(Update::count(phase, num(&m[3]), Some(num(&m[4]))))
}

fn cargo(t: &str) -> Option<Update> {
    if let Some(m) = pattern!(r"^Building \[[ =>-]*\]\s+(\d+)/(\d+)").captures(t) {
        return Some(Update {
            bar: true,
            ..Update::count(Phase::Compiling, num(&m[1]), Some(num(&m[2])))
        });
    }
    if pattern!(r"^Compiling \S+ v\d").is_match(t) {
        return Some(Update {
            step: true,
            ..Update::new(Phase::Compiling)
        });
    }
    None
}

fn shaders(t: &str, untrimmed: &str) -> Option<Update> {
    let p = Phase::Translating;
    if let Some(m) = pattern!(r"^PROGRESS (\d+)/(\d+)$").captures(t) {
        return Some(Update::count(p, num(&m[1]), Some(num(&m[2]))));
    }
    if let Some(m) =
        pattern!(r"^PROGRESS (\d+)/(\d+) ([A-Z][A-Za-z' ]+) \(step \d+ of \d+\), \d+ %$")
            .captures(t)
    {
        let phase = if m[3].ends_with("pipelines") {
            Phase::Pipelines
        } else {
            p
        };
        return Some(Update::count(phase, num(&m[1]), Some(num(&m[2]))));
    }
    if let Some(m) = pattern!(r"^prepared +(\d+)/(\d+) shaders\b").captures(t) {
        return Some(Update {
            complete: true,
            ..Update::count(p, num(&m[2]), Some(num(&m[2])))
        });
    }
    if let Some(m) = pattern!(r"^(\d+) shaders in the cache, \d+ s$").captures(t) {
        return Some(Update::count(p, num(&m[1]), None));
    }
    if let Some(m) =
        pattern!(r"^(\d+) shaders in the cache, (\d+) do not translate, \d+ s$").captures(t)
    {
        return Some(Update {
            failed: Failed::Set(num(&m[2])),
            complete: true,
            ..Update::count(p, num(&m[1]), None)
        });
    }
    if let Some(m) = pattern!(r"^\d+ shaders in the cache, file (\d+) of (\d+)\b").captures(t) {
        return Some(Update::count(p, num(&m[1]), Some(num(&m[2]))));
    }
    if let Some(m) = pattern!(r"^ *\d+ s  (\d+) shaders$").captures(untrimmed.trim_end()) {
        return Some(Update::count(p, num(&m[1]), None));
    }
    if let Some(m) = pattern!(r"^warm +(\d+) translated, (\d+) refused;").captures(t) {
        return Some(Update {
            failed: Failed::Set(num(&m[2])),
            complete: true,
            ..Update::count(p, num(&m[1]), None)
        });
    }
    None
}

fn pipelines(t: &str) -> Option<Update> {
    let (p, store) = (Phase::Pipelines, Phase::Storing);
    if t.contains("_gpu::host") {
        if let Some(m) = pattern!(r"\((\d+) being made\)").captures(t) {
            return Some(Update {
                left: Some(num(&m[1])),
                ..Update::new(p)
            });
        }
    }
    if let Some(m) =
        pattern!(r"^\d+ pipelines known, .*; (\d+) to make, \d+ processes$").captures(t)
    {
        return Some(Update::count(p, 0, Some(num(&m[1]))));
    }
    if let Some(m) = pattern!(
        r"^(?:into the pipeline library: |host pipeline library: making )(\d+) pipelines\b"
    )
    .captures(t)
    {
        return Some(Update::count(store, 0, Some(num(&m[1]))));
    }
    if let Some(m) = pattern!(r"^(\d+) of (\d+) in the library, \d+ s$").captures(t) {
        return Some(Update::count(store, num(&m[1]), Some(num(&m[2]))));
    }
    if let Some(m) = pattern!(r"^(\d+) of (\d+), \d+ s$").captures(t) {
        return Some(Update::count(p, num(&m[1]), Some(num(&m[2]))));
    }
    if pattern!(r"^pipeline \d+ \S+: .+$").is_match(t) {
        return Some(Update {
            failed: Failed::One,
            ..Update::new(p)
        });
    }
    if let Some(m) =
        pattern!(r"^(\d+) made in \d+ s \((\d+) have no host pipeline, (\d+) ended their process\)")
            .captures(t)
    {
        return Some(Update {
            failed: Failed::Set(num(&m[2]) + num(&m[3])),
            complete: true,
            ..Update::count(p, num(&m[1]), None)
        });
    }
    if let Some(m) = pattern!(r"^precompile-check (\d+)$").captures(t) {
        return Some(Update::count(p, 0, Some(num(&m[1]))));
    }
    if let Some(m) = pattern!(r"^precompile (\d+) (\d+) (\d+)$").captures(t) {
        return Some(Update {
            failed: Failed::Set(num(&m[3])),
            ..Update::count(p, num(&m[1]), Some(num(&m[2])))
        });
    }
    None
}

const REPAINT_GAP: Duration = Duration::from_millis(120);

const ETA_GAP: f64 = 2.0;
const ETA_KEPT: usize = 5;
const ETA_FEWEST: usize = 3;
const ETA_SILENT: f64 = 45.0;

#[derive(Default, Clone)]
pub(crate) struct Eta {
    phase: Option<Phase>,
    points: VecDeque<(f64, u64)>,
    shown: Option<(f64, f64)>,
}

impl Eta {
    pub(crate) fn note(&mut self, at: f64, phase: Phase, done: u64, total: u64) {
        let older = self.points.back().is_some_and(|&(_, last)| done < last);
        if self.phase != Some(phase) || older {
            *self = Self {
                phase: Some(phase),
                ..Self::default()
            };
        }
        if self
            .points
            .back()
            .is_some_and(|&(last, _)| at - last < ETA_GAP)
        {
            return;
        }
        self.points.push_back((at, done));
        while self.points.len() > ETA_KEPT + 1 {
            self.points.pop_front();
        }
        let left = total.saturating_sub(done);
        if left == 0 {
            self.shown = Some((at, 0.0));
            return;
        }
        let mut rates: Vec<f64> = self
            .points
            .iter()
            .zip(self.points.iter().skip(1))
            .map(|(&(t0, d0), &(t1, d1))| d1.saturating_sub(d0) as f64 / (t1 - t0).max(0.001))
            .collect();
        rates.sort_by(f64::total_cmp);
        let rate = (rates.len() >= ETA_FEWEST).then(|| rates[(rates.len() - 1) / 2]);
        self.shown = rate
            .filter(|&rate| rate > 0.0)
            .map(|rate| (at, left as f64 / rate));
    }

    pub(crate) fn left(&self, now: f64) -> Option<f64> {
        let &(last, _) = self.points.back()?;
        if now - last > ETA_SILENT {
            return None;
        }
        self.shown.map(|(t, secs)| (secs - (now - t)).max(0.0))
    }
}

#[derive(Default)]
pub struct Tracker {
    now: Option<Progress>,
    rate_sample: Option<(Instant, u64)>,
    rate: Option<f64>,
    bar: bool,
    crates: Option<u64>,
    compiled: u64,
    repainted: Option<Instant>,
    memory_low: bool,
    clock: Option<Instant>,
    eta: Eta,
}

impl Tracker {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn expect_crates(&mut self, crates: Option<u64>) {
        self.crates = crates.filter(|&n| n > 0);
    }

    pub fn view(&self) -> Option<Progress> {
        self.now.clone()
    }

    pub fn downloaded(&mut self, done: u64, total: u64) -> bool {
        self.downloading("", done, Some(total))
    }

    pub fn moving(&mut self, done: u64, total: u64) -> bool {
        self.transfer(Phase::Moving, "", done, Some(total))
    }

    pub fn downloading(&mut self, name: &str, done: u64, total: Option<u64>) -> bool {
        self.transfer(Phase::Downloading, name, done, total)
    }

    fn transfer(&mut self, phase: Phase, name: &str, done: u64, total: Option<u64>) -> bool {
        let now = Instant::now();
        let fresh = self.now.as_ref().is_none_or(|p| {
            p.phase != phase || p.name.as_deref().unwrap_or("") != name || done < p.done
        });
        if fresh {
            self.rate_sample = Some((now, done));
            self.rate = None;
            self.eta = Eta::default();
        }
        if let Some((at, before)) = self.rate_sample {
            let seconds = now.duration_since(at).as_secs_f64();
            if seconds >= 1.0 && done >= before {
                let speed = (done - before) as f64 / seconds;
                self.rate = Some(self.rate.map_or(speed, |old| old * 0.6 + speed * 0.4));
                self.rate_sample = Some((now, done));
            }
        }
        let total = total.filter(|&t| t > 0);
        let done = total.map_or(done, |t| done.min(t));
        if let Some(total) = total {
            let at = self
                .clock
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_secs_f64();
            self.eta.note(at, phase, done, total);
        }
        self.now = Some(Progress {
            phase,
            done,
            total,
            failed: 0,
            name: (!name.is_empty()).then(|| name.to_owned()),
            rate: self.rate.filter(|r| *r >= 1.0).map(|r| r as u64),
        });
        let due = self.repainted.is_none_or(|at| at.elapsed() >= REPAINT_GAP);
        if due {
            self.repainted = Some(Instant::now());
        }
        due
    }

    pub fn copied(&mut self, done: u64, total: u64) -> bool {
        let total = total.max(1);
        let done = done.min(total);
        self.now = Some(Progress {
            phase: Phase::Copying,
            done,
            total: Some(total),
            failed: 0,
            name: None,
            rate: None,
        });
        let at = self
            .clock
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs_f64();
        self.eta.note(at, Phase::Copying, done, total);
        let due = self.repainted.is_none_or(|at| at.elapsed() >= REPAINT_GAP);
        if due {
            self.repainted = Some(Instant::now());
        }
        due
    }

    pub fn memory_low(&self) -> bool {
        self.memory_low
    }

    pub fn left_secs(&self) -> Option<u64> {
        let now = self.clock?.elapsed().as_secs_f64();
        self.eta.left(now).map(|secs| secs.ceil() as u64)
    }

    pub fn observe(&mut self, line: &str) -> bool {
        if !self.memory_low
            && (line.contains("low Windows memory headroom")
                || line.contains("memory floor reached for this preload group"))
        {
            self.memory_low = true;
            return true;
        }
        let Some(update) = parse(line) else {
            return false;
        };
        let before = self.now.clone();
        self.apply(update);
        if self.now == before {
            return false;
        }
        let phase_changed = before.map(|p| p.phase) != self.now.as_ref().map(|p| p.phase);
        let due = self.repainted.is_none_or(|at| at.elapsed() >= REPAINT_GAP);
        if phase_changed || due {
            self.repainted = Some(Instant::now());
            return true;
        }
        false
    }

    fn apply(&mut self, u: Update) {
        if u.step && self.bar {
            return;
        }
        if u.bar {
            self.bar = true;
        }
        let same = self.now.as_ref().is_some_and(|p| p.phase == u.phase);
        let mut p = match self.now.take() {
            Some(p) if same => p,
            _ => Progress {
                phase: u.phase,
                done: 0,
                total: None,
                failed: 0,
                name: None,
                rate: None,
            },
        };
        if u.step {
            self.compiled += 1;
            p.done = self.compiled;
            p.total = self.crates.filter(|&n| n > self.compiled);
        }
        if let Some(done) = u.done {
            p.done = done;
        }
        if u.total.is_some() {
            p.total = u.total;
        }
        if let Some(left) = u.left {
            let total = p.total.unwrap_or(left).max(left).max(p.done + left);
            p.total = Some(total);
            p.done = total - left;
        }
        match u.failed {
            Failed::Keep => {}
            Failed::Set(n) => p.failed = n,
            Failed::One => p.failed += 1,
        }
        if u.complete {
            let total = p.total.unwrap_or(p.done).max(p.done);
            p.done = total;
            p.total = Some(total);
        }
        if let Some(total) = p.total.filter(|&t| t > 0) {
            let at = self
                .clock
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_secs_f64();
            self.eta.note(at, p.phase, p.done, total);
        }
        self.now = Some(p);
    }
}

pub fn crates_in_lock(workspace: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(workspace.join("Cargo.lock")).ok()?;
    Some(text.lines().filter(|l| l.trim() == "[[package]]").count() as u64)
}

pub fn cargo_bar(command: &mut std::process::Command) {
    command
        .env("CARGO_TERM_PROGRESS_WHEN", "always")
        .env("CARGO_TERM_PROGRESS_WIDTH", "120");
}

#[derive(Debug, PartialEq, Eq)]
pub struct Segment {
    pub text: String,
    pub redraw: bool,
    pub again: bool,
}

pub struct Segments<R> {
    reader: BufReader<R>,
    after_cr: Option<String>,
}

impl<R: Read> Segments<R> {
    pub fn new(r: R) -> Self {
        Self {
            reader: BufReader::new(r),
            after_cr: None,
        }
    }
}

impl<R: Read> Iterator for Segments<R> {
    type Item = Segment;

    fn next(&mut self) -> Option<Segment> {
        let mut buf = Vec::new();
        loop {
            let available = match self.reader.fill_buf() {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => &[],
            };
            if available.is_empty() {
                self.after_cr = None;
                return (!buf.is_empty()).then(|| segment(buf, false, false));
            }
            if let Some(redraw) = self.after_cr.take() {
                if available[0] == b'\n' {
                    self.reader.consume(1);
                    return Some(Segment {
                        text: redraw,
                        redraw: false,
                        again: true,
                    });
                }
            }
            match available.iter().position(|&b| b == b'\n' || b == b'\r') {
                Some(at) => {
                    let cr = available[at] == b'\r';
                    buf.extend_from_slice(&available[..at]);
                    self.reader.consume(at + 1);
                    let s = segment(buf, cr, false);
                    if cr {
                        self.after_cr = Some(s.text.clone());
                    }
                    return Some(s);
                }
                None => {
                    let n = available.len();
                    buf.extend_from_slice(available);
                    self.reader.consume(n);
                }
            }
        }
    }
}

fn segment(bytes: Vec<u8>, redraw: bool, again: bool) -> Segment {
    Segment {
        text: String::from_utf8_lossy(&bytes).into_owned(),
        redraw,
        again,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn lines_a_port_counts_for_launchers_move_the_bar_only() {
        for (line, phase, done, total) in [
            ("@progress shaders 0 41000 0", Phase::Translating, 0, 41000),
            (
                "@progress pipelines 120 58000 34",
                Phase::Pipelines,
                120,
                58000,
            ),
            ("@progress pipelines 7 9", Phase::Pipelines, 7, 9),
        ] {
            assert_eq!(counted(line), Some(Update::count(phase, done, Some(total))));
            assert!(for_the_bar_only(line));
        }
        for line in [
            "@progress mods 1 2",
            "@progress shaders x 2",
            "progress shaders 1 2",
        ] {
            assert_eq!(counted(line), None);
        }
        assert!(!for_the_bar_only("pipelines: 3 of 9 made"));
    }

    #[test]
    fn a_build_slowed_by_low_memory_is_told() {
        let mut tracker = super::Tracker::default();
        assert!(!tracker.memory_low());
        assert!(tracker.observe("WARN larp_gpu::pipeline::make: host pipeline workers: low Windows memory headroom, throttling bulk compile avail_commit_mb=16857 avail_phys_mb=1137 workers=2"));
        assert!(tracker.memory_low());
        tracker.reset();
        assert!(!tracker.memory_low());
    }

    #[test]
    fn vodkas_own_preparation_is_counted() {
        let mut tracker = super::Tracker::default();
        tracker.observe("containers   scanning for shaders");
        tracker.observe("PROGRESS 640/41231");
        let now = tracker.view().unwrap();
        assert_eq!(
            (now.phase, now.done, now.total),
            (super::Phase::Translating, 640, Some(41231))
        );
        tracker.observe("prepared     41000/41231 shaders (0 cached, 41000 newly translated, 0 pipelines, 231 skipped)");
        let done = tracker.view().unwrap();
        assert_eq!(done.done, 41231);
    }

    #[test]
    fn tequilas_native_preparation_is_counted_in_both_steps() {
        let mut tracker = super::Tracker::default();
        tracker.observe("PROGRESS 210/1000 Converting the game's shaders (step 1 of 2), 21 %");
        let now = tracker.view().unwrap();
        assert_eq!(
            (now.phase, now.done, now.total),
            (super::Phase::Translating, 210, Some(1000))
        );
        tracker.observe("PROGRESS 5/500 Building pipelines (step 2 of 2), 1 %");
        let now = tracker.view().unwrap();
        assert_eq!(
            (now.phase, now.done, now.total),
            (super::Phase::Pipelines, 5, Some(500))
        );
    }

    use super::*;

    fn seen(lines: &[&str]) -> Option<Progress> {
        let mut t = Tracker::default();
        for line in lines {
            t.observe(line);
        }
        t.view()
    }

    fn at(phase: Phase, done: u64, total: Option<u64>, failed: u64) -> Option<Progress> {
        Some(Progress {
            phase,
            done,
            total,
            failed,
            name: None,
            rate: None,
        })
    }

    #[test]
    fn a_cache_copy_counts_its_bytes_and_says_how_long_is_left() {
        let mut t = Tracker::default();
        assert!(t.copied(1 << 30, 4 << 30));
        assert_eq!(t.view(), at(Phase::Copying, 1 << 30, Some(4 << 30), 0));
        t.copied(9 << 30, 4 << 30);
        assert_eq!(t.view(), at(Phase::Copying, 4 << 30, Some(4 << 30), 0));
        t.copied(0, 0);
        assert_eq!(t.view(), at(Phase::Copying, 0, Some(1), 0));
        let mut eta = Eta::default();
        for (second, gb) in [(0.0, 0), (10.0, 1), (20.0, 2), (30.0, 3)] {
            eta.note(second, Phase::Copying, gb << 30, 10 << 30);
        }
        assert_eq!(eta.left(30.0).map(|secs| secs.round()), Some(70.0));
        assert_eq!(
            serde_json::to_value(Phase::Copying).unwrap(),
            serde_json::json!("copying")
        );
    }

    #[test]
    fn git_download() {
        assert_eq!(
            seen(&[
                "Cloning into 'x'...",
                "remote: Counting objects:  50% (5/10)"
            ]),
            at(Phase::Receiving, 0, None, 0)
        );
        assert_eq!(
            seen(&[
                "remote: Compressing objects: 100% (9/9), done.",
                "Receiving objects:  42% (420/1000), 1.2 MiB | 2.0 MiB/s"
            ]),
            at(Phase::Receiving, 420, Some(1000), 0)
        );
        assert_eq!(
            seen(&[
                "Receiving objects: 100% (1000/1000), done.",
                "Resolving deltas:  30% (3/10)"
            ]),
            at(Phase::Resolving, 3, Some(10), 0)
        );
        assert_eq!(
            seen(&["Updating files:  50% (5/10)"]),
            at(Phase::CheckingOut, 5, Some(10), 0)
        );
        assert_eq!(seen(&["Filtering content:  50% (5/10)"]), None);
    }

    #[test]
    fn cargo_bar_and_steps() {
        assert_eq!(
            seen(&["    Building [=====>      ] 120/300: serde, syn"]),
            at(Phase::Compiling, 120, Some(300), 0)
        );
        assert_eq!(
            seen(&[
                "    Building [=====>      ] 120/300: serde",
                "   Compiling serde v1.0.200"
            ]),
            at(Phase::Compiling, 120, Some(300), 0)
        );
        let mut t = Tracker::default();
        t.expect_crates(Some(3));
        t.observe("   Compiling serde v1.0.200");
        assert_eq!(t.view(), at(Phase::Compiling, 1, Some(3), 0));
        t.observe("   Compiling syn v2.0.1");
        t.observe("   Compiling victory v0.1.0 (C:\\x)");
        assert_eq!(t.view(), at(Phase::Compiling, 3, None, 0));
        assert_eq!(
            seen(&["   Compiling serde v1.0.200"]),
            at(Phase::Compiling, 1, None, 0)
        );
        assert_eq!(
            seen(&["    Finished `release` profile [optimized] target(s) in 1m 02s"]),
            None
        );
        assert_eq!(
            seen(&["\x1b[1m\x1b[36m    Building\x1b[0m [==> ] 5/10: a"]),
            at(Phase::Compiling, 5, Some(10), 0)
        );
    }

    #[test]
    fn victory_shaders() {
        assert_eq!(
            seen(&["4000 shaders in the cache, 12 s"]),
            at(Phase::Translating, 4000, None, 0)
        );
        assert_eq!(
            seen(&[
                "4000 shaders in the cache, 12 s",
                "41906 shaders in the cache, 3 do not translate, 95 s"
            ]),
            at(Phase::Translating, 41906, Some(41906), 3)
        );
    }

    #[test]
    fn darner_preload() {
        assert_eq!(
            seen(&["25000 shaders in the cache, file 812 of 2410 (33 %, 41 % of bytes), 173 s"]),
            at(Phase::Translating, 812, Some(2410), 0)
        );
        assert_eq!(
            seen(&[
                "25000 shaders in the cache, file 812 of 2410 (33 %, 41 % of bytes), 173 s",
                "41906 shaders in the cache, 3 do not translate, 95 s",
            ]),
            at(Phase::Translating, 41906, Some(41906), 3)
        );
        let header = "83559 pipelines known, 83559 to warm, named in 2.1 s (12 have no host pipeline here); 21000 made before by what is in them (marks, on RTX), 40 the same as another, 3 bad; 62500 to make, 10 processes";
        assert_eq!(seen(&[header]), at(Phase::Pipelines, 0, Some(62500), 0));
        assert_eq!(
            seen(&[header, "3000 of 62500, 95 s"]),
            at(Phase::Pipelines, 3000, Some(62500), 0)
        );
        assert_eq!(
            seen(&["into the pipeline library: 5595 pipelines (loading and slow ones), 8 threads"]),
            at(Phase::Storing, 0, Some(5595), 0)
        );
        assert_eq!(
            seen(&["1000 of 5595 in the library, 12 s"]),
            at(Phase::Storing, 1000, Some(5595), 0)
        );
    }

    #[test]
    fn victory_warm() {
        let header =
            "9000 pipelines known, 7000 made before (last run), 4 bad; 1996 to make, 16 processes";
        assert_eq!(
            seen(&[header, "500 of 1996, 40 s"]),
            at(Phase::Pipelines, 500, Some(1996), 0)
        );
        assert_eq!(
            seen(&[
                header,
                "500 of 1996, 40 s",
                "pipeline 17 00ff13a2c4b5d6e7aa: the compiler ended the process"
            ]),
            at(Phase::Pipelines, 500, Some(1996), 1)
        );
        assert_eq!(
            seen(&[
                header,
                "1000 of 1996, 61 s",
                "1993 made in 133 s (2 have no host pipeline, 1 ended their process); ms each: median 9.1, p90 30.2, p99 120.0, most 900, sum 40 s",
            ]),
            at(Phase::Pipelines, 1996, Some(1996), 3)
        );
    }

    #[test]
    fn dexnom_and_kelvaroq() {
        assert_eq!(
            seen(&["   12 s  2000 shaders"]),
            at(Phase::Translating, 2000, None, 0)
        );
        assert_eq!(
            seen(&["warm         4210 translated, 3 refused; 812 compute pipelines, 0 refused; 0 omitted by ray-tracing mode; 7 s"]),
            at(Phase::Translating, 4210, Some(4210), 3)
        );
        assert_eq!(
            seen(&["precompile-check 812"]),
            at(Phase::Pipelines, 0, Some(812), 0)
        );
        assert_eq!(
            seen(&["precompile 120 812 2"]),
            at(Phase::Pipelines, 120, Some(812), 2)
        );
    }

    #[test]
    fn other_lines_say_nothing() {
        for line in [
            "",
            "== Building (the first time takes several minutes)",
            "Preloading shaders: every shader of the title is translated",
            "presenting to a window",
            "error[E0433]: failed to resolve: use of undeclared crate",
            "frame 120/340 took 16 ms",
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
    }

    #[test]
    fn a_new_phase_starts_its_count_again() {
        assert_eq!(
            seen(&[
                "Receiving objects: 100% (10/10), done.",
                "    Building [=>   ] 1/300: a"
            ]),
            at(Phase::Compiling, 1, Some(300), 0)
        );
        let mut t = Tracker::default();
        t.observe("500 of 1996, 40 s");
        t.reset();
        assert_eq!(t.view(), None);
    }

    #[test]
    fn a_download_names_its_file_and_counts_real_bytes() {
        let mut t = Tracker::default();
        t.downloading("vodka-win64.zip", 0, Some(100 << 20));
        let p = t.view().unwrap();
        assert_eq!(p.phase, Phase::Downloading);
        assert_eq!(p.name.as_deref(), Some("vodka-win64.zip"));
        assert_eq!((p.done, p.total), (0, Some(100 << 20)));
        assert_eq!(p.rate, None, "no speed before a second has passed");
        t.downloading("vodka-win64.zip", 150 << 20, Some(100 << 20));
        assert_eq!(t.view().unwrap().done, 100 << 20, "never past the size");
        t.downloaded(5, 10);
        let p = t.view().unwrap();
        assert_eq!(p.name, None, "a download without a name shows none");
        assert_eq!((p.done, p.total), (5, Some(10)));
    }

    #[test]
    fn observe_tells_the_window_of_changes_not_repeats() {
        let mut t = Tracker::default();
        assert!(t.observe("Receiving objects:  1% (1/100)"));
        assert!(!t.observe("Receiving objects:  1% (1/100)"));
        assert!(!t.observe("a line of the game"));
        assert!(t.observe("Resolving deltas:  1% (1/100)"));
        assert!(!t.observe("Resolving deltas:  2% (2/100)"));
        assert_eq!(t.view().unwrap().done, 2);
    }

    #[test]
    fn segments_split_redraws_from_lines() {
        let out = b"Cloning into 'x'...\nReceiving objects:  1% (1/100)\rReceiving objects: 100% (100/100), done.\nwin line\r\nlast";
        let got: Vec<Segment> = Segments::new(&out[..]).collect();
        let s = |text: &str, redraw, again| Segment {
            text: text.into(),
            redraw,
            again,
        };
        assert_eq!(
            got,
            vec![
                s("Cloning into 'x'...", false, false),
                s("Receiving objects:  1% (1/100)", true, false),
                s("Receiving objects: 100% (100/100), done.", false, false),
                s("win line", true, false),
                s("win line", false, true),
                s("last", false, false),
            ]
        );
    }

    #[test]
    fn segments_end_like_lines() {
        let got: Vec<Segment> = Segments::new(&b"a\n\nb\n"[..]).collect();
        let texts: Vec<&str> = got.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, ["a", "", "b"]);
        assert!(got.iter().all(|s| !s.redraw));
        assert_eq!(Segments::new(&b""[..]).count(), 0);
        let got: Vec<Segment> = Segments::new(&b"x\r"[..]).collect();
        assert_eq!(got.len(), 1);
        assert!(got[0].redraw);
    }

    #[test]
    fn larp_counts_the_pipelines_it_still_makes() {
        let mut tracker = Tracker::default();
        let line = |left: u64| {
            format!("\x1b[2m2026\x1b[0m INFO larp_gpu::host: 30.0 fps, 33.3 ms/frame, 10 draws/frame; dropped per frame: 0 without a host pipeline ({left} being made), 0 indirect executions")
        };
        tracker.observe(&line(60000));
        assert_eq!(tracker.view(), at(Phase::Pipelines, 0, Some(60000), 0));
        tracker.observe(&line(15000));
        assert_eq!(tracker.view(), at(Phase::Pipelines, 45000, Some(60000), 0));
        tracker.observe(&line(0));
        assert_eq!(tracker.view(), at(Phase::Pipelines, 60000, Some(60000), 0));
        assert!(!tracker.observe("INFO larp::mods: mod loaded (3 being made)"));
    }

    fn timed(points: &[(f64, u64)], total: u64) -> Eta {
        let mut eta = Eta::default();
        for &(at, done) in points {
            eta.note(at, Phase::Pipelines, done, total);
        }
        eta
    }

    #[test]
    fn a_burst_of_stored_pipelines_does_not_shrink_the_time_left() {
        let total = 93728;
        let left = [
            (0.0, 93728),
            (6.0, 93189),
            (11.0, 92619),
            (16.0, 92144),
            (21.0, 89130),
            (27.0, 40823),
            (32.0, 40512),
            (37.0, 36600),
            (42.0, 34080),
            (47.0, 31404),
            (52.0, 29489),
            (58.0, 24066),
        ];
        let points: Vec<(f64, u64)> = left.iter().map(|&(t, l)| (t, total - l)).collect();
        let after_burst = timed(&points[..6], total).left(27.0).unwrap();
        assert!(
            after_burst > 300.0,
            "one burst interval is not the rate: {after_burst}"
        );
        for (end, low, high) in [(8, 45.0, 80.0), (10, 45.0, 80.0), (12, 35.0, 60.0)] {
            let (at, _) = points[end - 1];
            let secs = timed(&points[..end], total).left(at).unwrap();
            assert!(
                (low..=high).contains(&secs),
                "at {at} s the count falls about 560 a second: {secs}"
            );
        }
    }

    #[test]
    fn a_warm_cache_shows_a_short_time() {
        let total = 93066;
        let points = [
            (0.0, 0),
            (5.0, 868),
            (10.0, 61930),
            (15.0, 77197),
            (20.0, 93066),
        ];
        let secs = timed(&points[..4], total).left(15.0).unwrap();
        assert!((4.0..=7.0).contains(&secs), "{secs}");
        assert_eq!(timed(&points, total).left(20.0), Some(0.0));
    }

    #[test]
    fn the_time_waits_for_enough_readings_and_stalls_say_nothing() {
        let eta = timed(&[(0.0, 0), (5.0, 500), (10.0, 1000)], 60000);
        assert_eq!(eta.left(10.0), None, "two intervals are too few");
        let eta = timed(&[(0.0, 0), (5.0, 500), (10.0, 1000), (15.0, 1500)], 60000);
        let secs = eta.left(15.0).unwrap();
        assert!((secs - 585.0).abs() < 1.0, "{secs}");
        assert!(
            (eta.left(25.0).unwrap() - 575.0).abs() < 1.0,
            "it counts down between readings"
        );
        assert_eq!(eta.left(70.0), None, "silent for too long");
        let stalled = timed(
            &[(0.0, 0), (5.0, 500), (10.0, 500), (15.0, 500), (20.0, 500)],
            60000,
        );
        assert_eq!(stalled.left(20.0), None);
        let mut fresh = timed(&[(0.0, 0), (5.0, 500), (10.0, 1000), (15.0, 1500)], 60000);
        fresh.note(16.0, Phase::Pipelines, 1600, 60000);
        assert!(
            (fresh.left(16.0).unwrap() - 584.0).abs() < 1.0,
            "readings closer than the gap are left out"
        );
        fresh.note(20.0, Phase::Storing, 10, 100);
        assert_eq!(fresh.left(20.0), None, "a new phase starts again");
    }

    #[test]
    fn the_rate_follows_most_of_the_last_readings() {
        let mut slow = timed(&[(0.0, 0), (5.0, 1000), (10.0, 2000), (15.0, 3000)], 60000);
        let fast = slow.left(15.0).unwrap();
        for (i, at) in [20.0, 25.0, 30.0, 35.0].into_iter().enumerate() {
            slow.note(at, Phase::Pipelines, 3000 + 100 * (i as u64 + 1), 60000);
        }
        let later = slow.left(35.0).unwrap();
        assert!(later > fast * 2.0, "{fast} then {later}");
        let mut quick = timed(&[(0.0, 0), (5.0, 100), (10.0, 200), (15.0, 300)], 60000);
        quick.note(20.0, Phase::Pipelines, 5000, 60000);
        quick.note(25.0, Phase::Pipelines, 10000, 60000);
        assert!(
            quick.left(25.0).unwrap() > 1000.0,
            "two fast readings of five are not yet the rate"
        );
        quick.note(30.0, Phase::Pipelines, 15000, 60000);
        let now = quick.left(30.0).unwrap();
        assert!((40.0..=60.0).contains(&now), "{now}");
    }

    #[test]
    fn the_tracker_reports_the_time_left() {
        let mut tracker = Tracker::default();
        assert_eq!(tracker.left_secs(), None);
        tracker.observe("1000 of 60000, 3 s");
        assert_eq!(tracker.left_secs(), None);
    }
}
