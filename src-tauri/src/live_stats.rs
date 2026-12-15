use serde::Serialize;
use std::sync::OnceLock;

use regex::Regex;

const KEPT: usize = 90;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub(crate) struct Collapse {
    pub minute: u32,
    pub wait_ms: f64,
    pub best_wait_ms: f64,
    pub fps: f64,
    pub best_fps: f64,
    pub by_port: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Live {
    pub fps: Option<f64>,
    pub frame_ms: Option<f64>,
    pub low_fps: Option<f64>,
    pub vram_used_mb: Option<u64>,
    pub vram_budget_mb: Option<u64>,
    pub gpu_busy: Option<u32>,
    pub making: Option<u64>,
    pub history: Vec<f32>,
    pub collapse: Option<Collapse>,
    #[serde(skip)]
    settled: Vec<f32>,
    #[serde(skip)]
    lows: Vec<f32>,
    #[serde(skip)]
    busy: Vec<u32>,
    #[serde(skip)]
    vram_peak: f64,
    #[serde(skip)]
    watch: Watch,
}

const SETTLED_KEPT: usize = 4000;
const READING_SECS: f64 = 5.0;
const READINGS_A_MINUTE: u32 = 12;
const WORLD_DRAWS: f64 = 1000.0;
const WORLD_LEAST: u32 = 4;
const COLLAPSE_TIMES: f64 = 4.0;
const COLLAPSE_LEAST_MS: f64 = 20.0;
const NEAR_TIMES: f64 = 2.0;
const NO_WAIT_MS: f64 = COLLAPSE_LEAST_MS / COLLAPSE_TIMES;
const CARD_FULL: f64 = 0.9;
const MINUTES_IN_A_ROW: u32 = 2;
const NUMBER: &str = r"(\d+(?:\.\d+)?)";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Minute {
    n: u32,
    fps: f64,
    wait: f64,
}

impl Minute {
    fn add(&mut self, fps: f64, wait: f64) {
        self.n += 1;
        self.fps += fps;
        self.wait += wait;
    }

    fn fps(&self) -> f64 {
        self.fps / f64::from(self.n.max(1))
    }

    fn wait(&self) -> f64 {
        self.wait / f64::from(self.n.max(1))
    }

    fn better_than(&self, than: &Minute) -> bool {
        let (wait, than_wait) = (self.wait().max(NO_WAIT_MS), than.wait().max(NO_WAIT_MS));
        wait < than_wait || (wait == than_wait && self.fps() > than.fps())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Watch {
    readings: u32,
    minutes: u32,
    minute: Minute,
    best: Option<Minute>,
    fallen: u32,
    card_full: bool,
    card_known: bool,
}

fn tenth(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn number(cell: &'static OnceLock<Regex>, before: &str, after: &str, line: &str) -> Option<f64> {
    pattern(cell, &format!("{before}{NUMBER}{after}"))
        .captures(line)
        .and_then(|m| m[1].parse().ok())
}

fn card(line: &str) -> Option<(u64, u64, bool)> {
    static LARP: OnceLock<Regex> = OnceLock::new();
    if let Some(m) =
        pattern(&LARP, r"card's own in use (\d+) MB of a budget of (\d+) MB").captures(line)
    {
        return Some((m[1].parse().ok()?, m[2].parse().ok()?, false));
    }
    static VICTORY: OnceLock<Regex> = OnceLock::new();
    if let Some(m) = pattern(
        &VICTORY,
        r"the card's own: budget (\d+) MB, in use (\d+) MB",
    )
    .captures(line)
    {
        return Some((m[2].parse().ok()?, m[1].parse().ok()?, false));
    }
    if !line.contains("card memory summary") {
        return None;
    }
    static FIELD: OnceLock<Regex> = OnceLock::new();
    let field = |name: &str| {
        pattern(&FIELD, r"(?:^|\s)([a-z_]+)=(\d+)")
            .captures_iter(line)
            .find(|m| &m[1] == name)
            .and_then(|m| m[2].parse::<u64>().ok())
    };
    Some((
        field("card_mb")?,
        field("budget_mb")?,
        field("at_budget_samples").is_some_and(|samples| samples > 0),
    ))
}

fn port_collapse(line: &str, minute: u32) -> Option<Collapse> {
    static WARNING: OnceLock<Regex> = OnceLock::new();
    let m = pattern(
        &WARNING,
        &format!(
            r"session watch: frames wait for the GPU {NUMBER} ms in the world this minute, {NUMBER} times the run's best minute \({NUMBER} ms\): {NUMBER} fps against {NUMBER}"
        ),
    )
    .captures(line)?;
    Some(Collapse {
        minute,
        wait_ms: m[1].parse().ok()?,
        best_wait_ms: m[3].parse().ok()?,
        fps: m[4].parse().ok()?,
        best_fps: m[5].parse().ok()?,
        by_port: true,
    })
}

pub(crate) fn note(change: Option<&Collapse>) -> String {
    match change {
        Some(c) => format!(
            "The frame rate fell at minute {} and stays down: the wait for the graphics card went from {:.1} ms to {:.1} ms a frame ({:.1} fps against {:.1} in the run's best minute){}. The card's own memory is likely full, so Windows moved part of the game's memory to the PC's. Changing settings in the game does not bring it back; restarting the game does. DVR lowers the settings for the next start.",
            c.minute,
            c.best_wait_ms,
            c.wait_ms,
            c.fps,
            c.best_fps,
            if c.by_port {
                ", as the port's own session watch says"
            } else {
                ""
            }
        ),
        None => "The frame rate is back near the run's best, so the fall was a heavy scene and not the card's memory.".to_owned(),
    }
}

fn median(values: &mut [f32]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f32::total_cmp);
    Some(f64::from(values[values.len() / 2]))
}

fn pattern(cell: &'static OnceLock<Regex>, text: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(text).expect("live pattern"))
}

impl Live {
    pub(crate) fn observe(&mut self, raw: &str) {
        if !raw.contains("_gpu::") {
            return;
        }
        let line = crate::telemetry::strip_ansi(raw);
        let line = line.as_ref();
        if let Some(fps) = crate::play_stats::renderer_fps(line) {
            self.fps = Some(fps);
            self.history.push(fps as f32);
            if self.history.len() > KEPT {
                let extra = self.history.len() - KEPT;
                self.history.drain(..extra);
            }
            static MS: OnceLock<Regex> = OnceLock::new();
            if let Some(m) = pattern(&MS, r" fps, ([0-9.]+) ms/frame").captures(line) {
                self.frame_ms = m[1].parse().ok();
            }
            static BUSY: OnceLock<Regex> = OnceLock::new();
            if let Some(m) = pattern(&BUSY, r"card about (\d+)% busy").captures(line) {
                self.gpu_busy = m[1].parse().ok();
            }
            static MAKING: OnceLock<Regex> = OnceLock::new();
            self.making = pattern(&MAKING, r"\((\d+) being made\)")
                .captures(line)
                .and_then(|m| m[1].parse().ok());
            if self.making.unwrap_or(0) == 0 && self.settled.len() < SETTLED_KEPT {
                self.settled.push(fps as f32);
                if let Some(busy) = self.gpu_busy {
                    self.busy.push(busy);
                }
            }
            static WAIT: OnceLock<Regex> = OnceLock::new();
            static DRAWS: OnceLock<Regex> = OnceLock::new();
            let wait = number(&WAIT, "", "(?: ms)? on the GPU", line);
            let draws = number(&DRAWS, "", " draws/frame", line);
            self.reading(fps, wait, draws);
            return;
        }
        static PRESENTS: OnceLock<Regex> = OnceLock::new();
        if let Some(m) =
            pattern(&PRESENTS, r"times between presents.*?99th ([0-9.]+)").captures(line)
        {
            self.low_fps = m[1]
                .parse::<f64>()
                .ok()
                .filter(|ms| *ms > 0.0)
                .map(|ms| (10_000.0 / ms).round() / 10.0);
            if let Some(low) = self.low_fps.filter(|_| self.making.unwrap_or(0) == 0) {
                if self.lows.len() < SETTLED_KEPT {
                    self.lows.push(low as f32);
                }
            }
            return;
        }
        if let Some((used, budget, at_budget)) = card(line) {
            self.card(used, budget, at_budget);
            return;
        }
        if self.collapse.is_none() {
            self.collapse = port_collapse(line, self.watch.minutes);
        }
    }

    fn card(&mut self, used: u64, budget: u64, at_budget: bool) {
        self.vram_used_mb = Some(used);
        self.vram_budget_mb = Some(budget);
        if budget == 0 {
            return;
        }
        let share = used as f64 / budget as f64;
        self.vram_peak = self.vram_peak.max(share);
        self.watch.card_known = true;
        if share >= CARD_FULL || at_budget {
            self.watch.card_full = true;
        }
    }

    fn reading(&mut self, fps: f64, wait: Option<f64>, draws: Option<f64>) {
        if let (Some(wait), Some(draws)) = (wait, draws) {
            if draws >= WORLD_DRAWS && fps.is_finite() && wait.is_finite() {
                self.watch.minute.add(fps, wait);
            }
        }
        self.watch.readings += 1;
        if self.watch.readings >= READINGS_A_MINUTE {
            self.close_minute();
        }
    }

    fn close_minute(&mut self) {
        let watch = &mut self.watch;
        watch.readings = 0;
        watch.minutes += 1;
        let minute = std::mem::take(&mut watch.minute);
        if minute.n < WORLD_LEAST {
            return;
        }
        let best = *watch.best.get_or_insert(minute);
        let wait = minute.wait();
        let near = wait < COLLAPSE_LEAST_MS || wait <= best.wait() * NEAR_TIMES;
        let fallen = wait >= COLLAPSE_LEAST_MS && wait >= best.wait() * COLLAPSE_TIMES;
        if fallen {
            watch.fallen += 1;
        } else if near {
            watch.fallen = 0;
            watch.card_full = false;
            self.collapse = None;
        }
        if fallen
            && watch.fallen >= MINUTES_IN_A_ROW
            && (watch.card_full || !watch.card_known)
            && self.collapse.is_none()
        {
            self.collapse = Some(Collapse {
                minute: watch.minutes,
                wait_ms: tenth(wait),
                best_wait_ms: tenth(best.wait()),
                fps: tenth(minute.fps()),
                best_fps: tenth(best.fps()),
                by_port: false,
            });
        }
        if minute.better_than(&best) {
            watch.best = Some(minute);
        }
    }

    pub(crate) fn measured(&self) -> Option<crate::auto_tune::Measured> {
        let minutes = self.settled.len() as f64 * READING_SECS / 60.0;
        if minutes < 2.0 {
            return None;
        }
        let mut busy: Vec<f32> = self.busy.iter().map(|b| *b as f32).collect();
        Some(crate::auto_tune::Measured {
            fps: median(&mut self.settled.clone())?,
            low: median(&mut self.lows.clone()),
            vram: (self.vram_peak > 0.0).then_some((self.vram_peak * 100.0).round() / 100.0),
            busy: median(&mut busy),
            minutes: minutes.round(),
            collapsed: self.collapse.map(|c| f64::from(c.minute)),
        })
    }

    pub(crate) fn shown(&self) -> Option<Live> {
        self.fps.is_some().then(|| self.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_larp_prints_while_playing() {
        let mut live = Live::default();
        assert_eq!(live.shown(), None);
        live.observe("\u{1b}[2m2026\u{1b}[0m INFO \u{1b}[2mlarp_gpu::host\u{1b}[0m: 31.1 fps, 32.1 ms/frame (0.4 ms preparing), 10 draws/frame; dropped per frame: 0 without a host pipeline (59874 being made), 0 indirect executions; the card about 5% busy");
        live.observe("INFO larp_gpu::host: times between presents over 154 frames: shortest 32.5 ms, median 33.3, 95th percentile 33.6, 99th 40.0, longest 34.0");
        live.observe("INFO larp_gpu::host:   card memory, the system's count: the card's own in use 1385 MB of a budget of 7142 MB, the PC's shared with the card in use 454 MB of 15545 MB");
        live.observe("INFO larp::mods: 99 fps, 1 ms/frame");
        let shown = live.shown().unwrap();
        assert_eq!(shown.fps, Some(31.1));
        assert_eq!(shown.frame_ms, Some(32.1));
        assert_eq!(shown.gpu_busy, Some(5));
        assert_eq!(shown.making, Some(59874));
        assert_eq!(shown.low_fps, Some(25.0));
        assert_eq!(shown.vram_used_mb, Some(1385));
        assert_eq!(shown.vram_budget_mb, Some(7142));
        assert_eq!(shown.history, vec![31.1_f32]);
    }

    fn minute(live: &mut Live, fps: f64, wait: f64, draws: u32) {
        for _ in 0..READINGS_A_MINUTE {
            live.observe(&format!(
                "INFO larp_gpu::host: {fps:.1} fps, {:.1} ms/frame (1.0 ms preparing: copies 0.0 ms 0.0 MB; {wait:.1} ms on the GPU; 0.0 ms copying back 0.0 MB), {draws} draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 0 indirect executions",
                1000.0 / fps
            ));
        }
    }

    fn card_line(used: u32, budget: u32) -> String {
        format!("INFO larp_gpu::host:   card memory, the system's count: the card's own in use {used} MB of a budget of {budget} MB, the PC's shared with the card in use 1100 MB of 15545 MB")
    }

    #[test]
    fn a_frame_rate_that_falls_for_good_is_told_and_cleared_when_it_comes_back() {
        let mut live = Live::default();
        for _ in 0..3 {
            minute(&mut live, 40.0, 3.0, 4200);
        }
        live.observe(&card_line(6890, 6950));
        minute(&mut live, 6.0, 95.0, 4200);
        assert_eq!(live.collapse, None, "one slow minute is not yet a collapse");
        minute(&mut live, 5.5, 110.0, 4200);
        let fell = live.collapse.expect("two slow minutes at the budget");
        assert_eq!(fell.minute, 5);
        assert_eq!((fell.wait_ms, fell.best_wait_ms), (110.0, 3.0));
        assert_eq!((fell.fps, fell.best_fps), (5.5, 40.0));
        assert!(!fell.by_port);
        minute(&mut live, 5.0, 120.0, 4200);
        assert_eq!(live.collapse, Some(fell), "said once, kept while it lasts");
        assert_eq!(live.measured().unwrap().collapsed, Some(5.0));
        assert!(note(Some(&fell)).contains("minute 5"));
        minute(&mut live, 39.0, 4.0, 4200);
        assert_eq!(
            live.collapse, None,
            "a run back at its best was a heavy scene"
        );
        assert_eq!(live.measured().unwrap().collapsed, None);
    }

    #[test]
    fn a_heavy_scene_with_room_on_the_card_or_a_menu_is_no_collapse() {
        let mut live = Live::default();
        for _ in 0..3 {
            minute(&mut live, 60.0, 2.0, 5000);
        }
        live.observe(&card_line(5200, 11800));
        for _ in 0..3 {
            minute(&mut live, 30.0, 40.0, 9000);
        }
        assert_eq!(
            live.collapse, None,
            "the card had room: the scene is just heavy"
        );
        let mut menu = Live::default();
        minute(&mut menu, 40.0, 3.0, 4200);
        menu.observe(&card_line(6900, 6950));
        for _ in 0..3 {
            minute(&mut menu, 60.0, 90.0, 40);
        }
        assert_eq!(menu.collapse, None, "a menu has too few draws to count");
    }

    #[test]
    fn the_victory_frame_line_and_a_card_without_readings_still_count() {
        let mut live = Live::default();
        let victory = |fps: f64, wait: f64| {
            format!("INFO victory_gpu::host: {fps:.1} fps, 33.3 ms/frame (0.8 preparing: copies 0.4 ms 0.8 MB, textures 0.0 ms 0.0 MB; {wait:.1} on the GPU; 0.0 copying back 0.0 MB), 4800 draws/frame, dropped 0 without a host pipeline (0 being made) and 0 indirect")
        };
        for (fps, wait, minutes) in [(30.0, 2.0, 2), (4.0, 150.0, 2)] {
            for _ in 0..READINGS_A_MINUTE * minutes {
                live.observe(&victory(fps, wait));
            }
        }
        assert_eq!(live.collapse.map(|c| c.minute), Some(4));
    }

    #[test]
    fn the_ports_own_session_watch_warning_is_taken() {
        let mut live = Live::default();
        live.observe("\u{1b}[33m WARN\u{1b}[0m \u{1b}[2mlarp_gpu::sessionwatch\u{1b}[0m: session watch: frames wait for the GPU 85.3 ms in the world this minute, 17 times the run's best minute (5.0 ms): 6.2 fps against 30.1. When this stays, also in a menu, the system has likely moved memory of the layer's off the card (the card's own use at its budget); starting the title again undoes it. changed since minute 14, the last near the best, MB: the card's own in use 6905 (+512)");
        let fell = live.collapse.unwrap();
        assert!(fell.by_port);
        assert_eq!((fell.wait_ms, fell.best_wait_ms), (85.3, 5.0));
        assert_eq!((fell.fps, fell.best_fps), (6.2, 30.1));
    }

    #[test]
    fn card_memory_is_read_from_vodka_and_victory_lines() {
        let mut vodka = Live::default();
        vodka.observe("INFO larp_gpu::cardmem: card memory summary pools=Upload 12, Card 3400 free_in_layer_heaps_mb=0 card_mb=6890 budget_mb=6950 target_mb=6500 budget_samples=30 over_target_samples=4 at_budget_samples=2 min_headroom_mb=60 window_refused=0 pool_mb=2300 pool_budget_mb=2380 refused=0 level=1 pipelines=50000");
        assert_eq!(
            (vodka.vram_used_mb, vodka.vram_budget_mb),
            (Some(6890), Some(6950))
        );
        assert!(vodka.watch.card_full && vodka.watch.card_known);
        let mut victory = Live::default();
        victory.observe("INFO victory_gpu::host: video memory as the system counts it, right after the swap chain is made: the card's own: budget 7143 MB, in use 3109 MB, 3699 MB could still be reserved, 0 MB reserved");
        assert_eq!(
            (victory.vram_used_mb, victory.vram_budget_mb),
            (Some(3109), Some(7143))
        );
        assert!(!victory.watch.card_full && victory.watch.card_known);
        let mut other = Live::default();
        other.observe("INFO larp::mods: card_mb=1 budget_mb=2");
        assert_eq!(other.vram_used_mb, None);
    }

    #[test]
    fn keeps_only_the_last_readings() {
        let mut live = Live::default();
        for i in 0..(KEPT + 10) {
            live.observe(&format!("victory_gpu::host: {i}.0 fps, 10.0 ms/frame"));
        }
        assert_eq!(live.history.len(), KEPT);
        assert_eq!(live.history.first().copied(), Some(10.0));
    }

    #[test]
    fn a_session_is_measured_once_the_shaders_are_done() {
        let mut live = Live::default();
        for _ in 0..30 {
            live.observe("larp_gpu::host: 20.0 fps, 50.0 ms/frame; (5000 being made); the card about 30% busy");
        }
        assert_eq!(live.measured(), None);
        for i in 0..30 {
            let fps = if i % 2 == 0 { 40.0 } else { 44.0 };
            live.observe(&format!(
                "larp_gpu::host: {fps} fps, 25.0 ms/frame; (0 being made); the card about 90% busy"
            ));
            live.observe("larp_gpu::host: times between presents over 150 frames: median 25.0, 95th percentile 28.0, 99th 31.25, longest 40");
            live.observe(
                "larp_gpu::host: card memory: the card's own in use 6000 MB of a budget of 8000 MB",
            );
        }
        let m = live.measured().unwrap();
        assert_eq!(m.fps, 44.0);
        assert_eq!(m.low, Some(32.0));
        assert_eq!(m.vram, Some(0.75));
        assert_eq!(m.busy, Some(90.0));
        assert_eq!(m.minutes, 3.0);
    }
}
