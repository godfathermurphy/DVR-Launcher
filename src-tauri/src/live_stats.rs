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
    pub steps: bool,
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
    first: Option<Collapse>,
    #[serde(skip)]
    settled: Vec<f32>,
    #[serde(skip)]
    lows: Vec<f32>,
    #[serde(skip)]
    busy: Vec<u32>,
    #[serde(skip)]
    vram_peak: f64,
    #[serde(skip)]
    in_menu: bool,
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
const FPS_FELL: f64 = 0.75;
const NEAR_TIMES: f64 = 2.0;
const NO_WAIT_MS: f64 = COLLAPSE_LEAST_MS / COLLAPSE_TIMES;
const CARD_FULL: f64 = 0.98;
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

    fn near(&self, best: &Minute) -> bool {
        let wait = self.wait();
        wait < COLLAPSE_LEAST_MS || wait <= best.wait() * NEAR_TIMES
    }

    fn fell(&self, best: &Minute) -> bool {
        let wait = self.wait();
        wait >= COLLAPSE_LEAST_MS
            && wait >= best.wait() * COLLAPSE_TIMES
            && fps_fell(self.fps(), best.fps())
    }
}

fn fps_fell(fps: f64, best: f64) -> bool {
    fps <= best * FPS_FELL
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Watch {
    readings: u32,
    minutes: u32,
    minute: Minute,
    best: Option<Minute>,
    fallen: u32,
    fell_at: u32,
    near: u32,
    card_full: bool,
    card_at: bool,
    card_known: bool,
    port_minute: Option<u32>,
    port_warned: Option<Collapse>,
    row_by_port: Option<Collapse>,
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
    static WATCH: OnceLock<Regex> = OnceLock::new();
    if let Some(m) = pattern(
        &WATCH,
        r"the card's own in use (\d+)(?: \([+-]\d+\))?, its budget (\d+)",
    )
    .captures(line)
    {
        return Some((m[1].parse().ok()?, m[2].parse().ok()?, false));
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

fn port_minute(line: &str) -> Option<u32> {
    static MINUTE: OnceLock<Regex> = OnceLock::new();
    pattern(&MINUTE, r"session watch \([^)]*\): minute (\d+):")
        .captures(line)
        .and_then(|m| m[1].parse().ok())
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
        steps: false,
    })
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
            let settled = self.making.unwrap_or(0) == 0;
            static DRAWS: OnceLock<Regex> = OnceLock::new();
            let draws = number(&DRAWS, "", " draws/frame", line);
            self.in_menu = draws.is_some_and(|draws| draws < WORLD_DRAWS);
            if settled && !self.in_menu && self.settled.len() < SETTLED_KEPT {
                self.settled.push(fps as f32);
                if let Some(busy) = self.gpu_busy {
                    self.busy.push(busy);
                }
            }
            static WAIT: OnceLock<Regex> = OnceLock::new();
            let wait = number(&WAIT, "", "(?: ms)? on the GPU", line);
            self.reading(fps, wait.filter(|_| settled), draws);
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
            if let Some(low) = self
                .low_fps
                .filter(|_| self.making.unwrap_or(0) == 0 && !self.in_menu)
            {
                if self.lows.len() < SETTLED_KEPT {
                    self.lows.push(low as f32);
                }
            }
            return;
        }
        if let Some(minute) = port_minute(line) {
            self.watch.port_minute = Some(minute);
        }
        if let Some((used, budget, at_budget)) = card(line) {
            self.card(used, budget, at_budget);
            return;
        }
        let minute = self.watch.port_minute.unwrap_or(self.watch.minutes + 1);
        if let Some(warned) =
            port_collapse(line, minute).filter(|warned| fps_fell(warned.fps, warned.best_fps))
        {
            self.watch.port_warned = Some(warned);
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
        let watch = &mut self.watch;
        watch.card_known = true;
        watch.card_at = share >= CARD_FULL || at_budget;
        if watch.card_at {
            watch.card_full = true;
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
        let by_port = watch.port_warned.take();
        let fallen = by_port.is_some() || minute.fell(&best);
        if fallen {
            if watch.fallen == 0 {
                watch.fell_at = watch.minutes;
                watch.row_by_port = by_port;
            }
            watch.fallen += 1;
            watch.near = 0;
        } else {
            watch.fallen = 0;
            watch.row_by_port = None;
            watch.near = if minute.near(&best) {
                watch.near + 1
            } else {
                0
            };
            if watch.near >= MINUTES_IN_A_ROW {
                watch.card_full &= watch.card_at;
                self.collapse = None;
            }
        }
        if fallen
            && watch.fallen >= MINUTES_IN_A_ROW
            && (watch.card_full || !watch.card_known)
            && self.collapse.is_none()
        {
            let fell = watch.row_by_port.unwrap_or(Collapse {
                minute: watch.fell_at,
                wait_ms: tenth(minute.wait()),
                best_wait_ms: tenth(best.wait()),
                fps: tenth(minute.fps()),
                best_fps: tenth(best.fps()),
                by_port: false,
                steps: false,
            });
            self.collapse = Some(fell);
            self.first.get_or_insert(fell);
        }
        if minute.better_than(&best) {
            watch.best = Some(minute);
        }
    }

    pub(crate) fn note(&self) -> String {
        match &self.collapse {
            Some(c) => format!(
                "The frame rate fell at minute {} and stays down: the wait for the graphics card went from {:.1} ms to {:.1} ms a frame ({:.1} fps against {:.1} in the run's best minute){}. The card's own memory is likely full, so Windows moved part of the game's memory to the PC's. Changing settings in the game does not bring it back; restarting the game does.{}",
                c.minute,
                c.best_wait_ms,
                c.wait_ms,
                c.fps,
                c.best_fps,
                if c.by_port {
                    ", as the port's own session watch says"
                } else {
                    ""
                },
                if c.steps {
                    " DVR lowers the settings for the next start."
                } else {
                    ""
                }
            ),
            None if self.watch.card_at => "The frame rate is back near the run's best.".to_owned(),
            None => "The frame rate is back near the run's best, so the fall was a heavy scene and not the card's memory.".to_owned(),
        }
    }

    pub(crate) fn measured(&self) -> Option<crate::auto_tune::Measured> {
        let minutes = self.settled.len() as f64 * READING_SECS / 60.0;
        if minutes < 2.0 && self.first.is_none() {
            return None;
        }
        let mut busy: Vec<f32> = self.busy.iter().map(|b| *b as f32).collect();
        Some(crate::auto_tune::Measured {
            fps: median(&mut self.settled.clone())?,
            low: median(&mut self.lows.clone()),
            vram: (self.vram_peak > 0.0).then_some((self.vram_peak * 100.0).round() / 100.0),
            busy: median(&mut busy),
            minutes: minutes.round(),
            collapsed: self.first.map(|c| f64::from(c.minute)),
            stepped: false,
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

    fn larp_line(fps: f64, wait: f64, draws: u32, making: u32) -> String {
        format!(
            "2026-12-11T00:44:23.496726Z  INFO larp_gpu::host: {fps:.1} fps, {:.1} ms/frame (18.6 ms preparing: copies 0.1 ms 0.3 MB; {wait:.1} ms on the GPU; 0.1 ms copying back 0.0 MB), {draws} draws/frame; dropped per frame: 0 without a host pipeline ({making} being made), 0 indirect executions; the card about 97% busy",
            1000.0 / fps
        )
    }

    fn victory_line(fps: f64, wait: f64, draws: u32, making: u32) -> String {
        format!(
            "2026-11-25T14:09:59.352166Z  INFO victory_gpu::host: {fps:.1} fps, {:.1} ms/frame (142.1 preparing: copies 80.1 ms 121.1 MB, textures 9.3 ms 21.6 MB; {wait:.1} on the GPU; 96.9 copying back 49.4 MB), {draws} draws/frame, dropped 0 without a host pipeline ({making} being made) and 0 indirect; heap buffers 0.5 passes 76.9 ms;",
            1000.0 / fps
        )
    }

    fn minute(live: &mut Live, fps: f64, wait: f64, draws: u32) {
        for _ in 0..READINGS_A_MINUTE {
            live.observe(&larp_line(fps, wait, draws, 0));
        }
    }

    fn card_line(used: u32, budget: u32) -> String {
        format!("2026-12-11T00:44:39.039891Z  INFO larp_gpu::host:   card memory, the system's count: the card's own in use {used} MB of a budget of {budget} MB, the PC's shared with the card in use 1035 MB of 15545 MB")
    }

    fn watch_line(
        minute: u32,
        fps: f64,
        wait: f64,
        best_fps: f64,
        best_wait: f64,
        used: u32,
        budget: u32,
    ) -> String {
        format!("2026-12-16T21:04:11.102937Z  INFO larp_gpu::sessionwatch: session watch (LARP_SESSION_WATCH=0 for none): minute {minute}: in the world {fps:.1} fps with {wait:.1} ms a frame waiting for the GPU (the run's best minute: {best_fps:.1} fps with {best_wait:.1} ms); MB and counts now, with the change since the last line: the card's own in use {used} (+512), its budget {budget}, the PC's shared with the card in use 1073 (+380), on the card in no pool 1802 (+64), the layer's pools on the card 5103 (+448)")
    }

    fn warn_line(wait: f64, fps: f64, best_fps: f64, best_wait: f64) -> String {
        format!(
            "\u{1b}[33m WARN\u{1b}[0m \u{1b}[2mlarp_gpu::sessionwatch\u{1b}[0m: session watch: frames wait for the GPU {wait:.1} ms in the world this minute, {:.0} times the run's best minute ({best_wait:.1} ms): {fps:.1} fps against {best_fps:.1}. When this stays, also in a menu, the system has likely moved memory of the layer's off the card (the card's own use at its budget); starting the title again undoes it. changed since minute 13, the last near the best, MB: the card's own in use +512 (now 6905)",
            wait / best_wait
        )
    }

    #[test]
    fn a_frame_rate_that_falls_for_good_is_told_from_the_minute_it_began() {
        let mut live = Live::default();
        for _ in 0..3 {
            minute(&mut live, 40.0, 3.0, 4200);
        }
        live.observe(&card_line(6890, 6950));
        minute(&mut live, 6.0, 95.0, 4200);
        assert_eq!(live.collapse, None, "one slow minute is not yet a collapse");
        minute(&mut live, 5.5, 110.0, 4200);
        let fell = live.collapse.expect("two slow minutes at the budget");
        assert_eq!(fell.minute, 4, "the minute the fall began");
        assert_eq!((fell.wait_ms, fell.best_wait_ms), (110.0, 3.0));
        assert_eq!((fell.fps, fell.best_fps), (5.5, 40.0));
        assert!(!fell.by_port && !fell.steps);
        minute(&mut live, 5.0, 120.0, 4200);
        assert_eq!(live.collapse, Some(fell), "said once, kept while it lasts");
        assert_eq!(live.measured().unwrap().collapsed, Some(4.0));
        let said = live.note();
        assert!(said.contains("fell at minute 4"), "{said}");
        assert!(!said.contains("DVR lowers"), "{said}");
        minute(&mut live, 39.0, 4.0, 4200);
        assert_eq!(
            live.collapse,
            Some(fell),
            "one minute back near the best is not yet the end"
        );
        minute(&mut live, 39.0, 4.0, 4200);
        assert_eq!(live.collapse, None, "two minutes back near the best");
        assert_eq!(
            live.note(),
            "The frame rate is back near the run's best.",
            "the card is still at its budget, so the note stays neutral"
        );
        assert_eq!(
            live.measured().unwrap().collapsed,
            Some(4.0),
            "the session's first fall is kept"
        );
    }

    #[test]
    fn the_warning_does_not_come_and_go_with_each_minute() {
        let mut live = Live::default();
        minute(&mut live, 40.0, 3.0, 4200);
        live.observe(&card_line(7503, 6407));
        minute(&mut live, 3.0, 470.0, 7000);
        minute(&mut live, 3.9, 36.0, 7000);
        let fell = live.collapse.expect("two fallen minutes over the budget");
        assert_eq!(fell.minute, 2);
        minute(&mut live, 35.0, 5.0, 7000);
        minute(&mut live, 4.0, 48.0, 7000);
        minute(&mut live, 3.5, 60.0, 7000);
        assert_eq!(
            live.collapse,
            Some(fell),
            "a single near minute neither clears it nor raises it again"
        );
        minute(&mut live, 35.0, 5.0, 7000);
        live.observe(&card_line(4100, 6407));
        minute(&mut live, 36.0, 4.0, 7000);
        assert_eq!(live.collapse, None);
        assert_eq!(
            live.note(),
            "The frame rate is back near the run's best, so the fall was a heavy scene and not the card's memory."
        );
        live.observe(&card_line(7520, 6400));
        minute(&mut live, 3.0, 300.0, 7000);
        minute(&mut live, 3.0, 310.0, 7000);
        assert_eq!(live.collapse.map(|c| c.minute), Some(9));
        assert_eq!(
            live.measured().unwrap().collapsed,
            Some(2.0),
            "the session's first fall stays what is measured"
        );
    }

    #[test]
    fn an_8_gb_card_near_its_budget_in_heavy_city_minutes_is_no_collapse() {
        let mut live = Live::default();
        minute(&mut live, 24.9, 5.0, 1800);
        live.observe(&card_line(5728, 6048));
        for wait in [22.0, 24.0, 23.0] {
            minute(&mut live, 13.0, wait, 6000);
        }
        assert_eq!(
            live.collapse, None,
            "94.7% of the budget is where these ports keep the card"
        );
        let mut steady = Live::default();
        minute(&mut steady, 20.0, 5.0, 3000);
        steady.observe(&card_line(6890, 6950));
        for _ in 0..3 {
            minute(&mut steady, 19.0, 40.0, 7000);
        }
        assert_eq!(
            steady.collapse, None,
            "the wait rose but the frame rate did not fall"
        );
        let mut vodka = Live::default();
        vodka.observe("INFO larp_gpu::cardmem: card memory summary pools=Upload 12, Card 3400 free_in_layer_heaps_mb=0 card_mb=5780 budget_mb=6000 target_mb=5813 budget_samples=30 over_target_samples=0 at_budget_samples=0 min_headroom_mb=180 window_refused=0 pool_mb=2300 pool_budget_mb=2380 refused=0 level=1 pipelines=50000");
        assert!(vodka.watch.card_known && !vodka.watch.card_full);
    }

    #[test]
    fn lines_with_pipelines_being_made_stay_out_of_the_watch() {
        let mut live = Live::default();
        for _ in 0..READINGS_A_MINUTE {
            live.observe(&victory_line(1.5, 1.7, 2600, 1096));
        }
        assert_eq!(
            live.watch.minutes, 1,
            "the minute still ends after its readings"
        );
        live.observe("2026-11-25T14:15:35.111111Z  INFO victory_gpu::host: video memory as the system counts it, right after that change: the card's own: budget 6407 MB, in use 7503 MB, 3699 MB could still be reserved, 0 MB reserved; the PC's shared with the card: budget 15545 MB, in use 4648 MB, 7900 MB could still be reserved, 0 MB reserved (the layer reserves none)");
        for wait in [36.0, 40.0, 38.0] {
            for _ in 0..READINGS_A_MINUTE {
                live.observe(&victory_line(3.9, wait, 7300, 0));
            }
        }
        assert_eq!(
            live.collapse, None,
            "a best minute with pipelines being made would make a faster minute look fallen"
        );
        assert_eq!(live.watch.best.map(|b| tenth(b.wait())), Some(36.0));
    }

    #[test]
    fn two_fallen_minutes_have_to_be_in_a_row() {
        let mut between = Live::default();
        minute(&mut between, 30.0, 8.0, 4200);
        between.observe(&card_line(6890, 6950));
        for wait in [35.0, 25.0, 33.0] {
            minute(&mut between, 15.0, wait, 4200);
        }
        assert_eq!(
            between.collapse, None,
            "a minute neither near nor fallen breaks the row"
        );
        let mut menu = Live::default();
        minute(&mut menu, 30.0, 8.0, 4200);
        menu.observe(&card_line(6890, 6950));
        minute(&mut menu, 15.0, 35.0, 4200);
        for _ in 0..10 {
            minute(&mut menu, 60.0, 2.0, 40);
        }
        minute(&mut menu, 15.0, 33.0, 4200);
        assert_eq!(
            menu.collapse.map(|c| c.minute),
            Some(2),
            "minutes in a menu leave the row as it was"
        );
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
        for (fps, wait, minutes) in [(30.0, 2.0, 2), (4.0, 150.0, 2)] {
            for _ in 0..READINGS_A_MINUTE * minutes {
                live.observe(&victory_line(fps, wait, 4800, 0));
            }
        }
        assert_eq!(live.collapse.map(|c| c.minute), Some(3));
    }

    #[test]
    fn the_ports_session_watch_warning_counts_as_one_fallen_minute() {
        let mut live = Live::default();
        for _ in 0..3 {
            minute(&mut live, 30.0, 5.0, 5000);
        }
        live.observe(&card_line(6905, 6950));
        for _ in 0..10 {
            live.observe(&larp_line(30.0, 5.0, 5000, 0));
        }
        live.observe(&watch_line(14, 6.2, 85.3, 30.1, 5.0, 6905, 6950));
        live.observe(&warn_line(85.3, 6.2, 30.1, 5.0));
        assert_eq!(live.collapse, None, "the warning alone is one minute");
        for _ in 0..2 {
            live.observe(&larp_line(6.2, 85.0, 5000, 0));
        }
        assert_eq!(live.collapse, None);
        minute(&mut live, 6.0, 90.0, 5000);
        let fell = live.collapse.expect("the warning and a fallen minute");
        assert!(fell.by_port);
        assert_eq!(fell.minute, 14, "the port's own minute");
        assert_eq!((fell.wait_ms, fell.best_wait_ms), (85.3, 5.0));
        assert_eq!((fell.fps, fell.best_fps), (6.2, 30.1));
        assert!(live.note().contains("as the port's own session watch says"));

        let mut roomy = Live::default();
        for _ in 0..3 {
            minute(&mut roomy, 60.0, 2.0, 5000);
        }
        roomy.observe(&card_line(5200, 11800));
        roomy.observe(&watch_line(4, 30.0, 40.0, 60.0, 2.0, 5200, 11800));
        roomy.observe(&warn_line(40.0, 30.0, 60.0, 2.0));
        for _ in 0..3 {
            minute(&mut roomy, 30.0, 40.0, 9000);
        }
        assert_eq!(
            roomy.collapse, None,
            "the port warns on any slow minute, the card had room"
        );

        let mut steady = Live::default();
        for _ in 0..3 {
            minute(&mut steady, 20.0, 5.0, 5000);
        }
        steady.observe(&card_line(6905, 6950));
        steady.observe(&watch_line(4, 19.0, 40.0, 20.0, 5.0, 6905, 6950));
        steady.observe(&warn_line(40.0, 19.0, 20.0, 5.0));
        assert_eq!(
            steady.watch.port_warned, None,
            "the frame rate did not fall"
        );
    }

    #[test]
    fn the_session_watchs_own_card_figures_guard_the_ports_warning() {
        let line = |minute: u32, used: u32, budget: u32| {
            format!("2026-12-16T21:04:11.102937Z  INFO larp_gpu::sessionwatch: session watch (LARP_SESSION_WATCH=0 for none): minute {minute}: in the world 6.2 fps with 85.3 ms a frame waiting for the GPU (the run's best minute: 30.1 fps with 5.0 ms); MB and counts now, with the change since the last line: the card's own in use {used}, its budget {budget}, the PC's shared with the card in use 1073, the layer's pools on the card 5103")
        };
        let fall = |used: u32, budget: u32| {
            let mut live = Live::default();
            for _ in 0..3 {
                minute(&mut live, 30.0, 5.0, 5000);
            }
            for _ in 0..10 {
                live.observe(&larp_line(30.0, 5.0, 5000, 0));
            }
            live.observe(&line(14, used, budget));
            live.observe(&warn_line(85.3, 6.2, 30.1, 5.0));
            for _ in 0..2 {
                live.observe(&larp_line(6.2, 85.0, 5000, 0));
            }
            minute(&mut live, 6.0, 90.0, 5000);
            live
        };
        let full = fall(6905, 6950);
        assert_eq!(
            (full.vram_used_mb, full.vram_budget_mb),
            (Some(6905), Some(6950))
        );
        assert_eq!(
            full.collapse.map(|c| (c.minute, c.by_port)),
            Some((14, true))
        );
        let roomy = fall(5200, 11800);
        assert!(roomy.watch.card_known);
        assert_eq!(
            roomy.collapse, None,
            "without the port's 5-second card line, its minute line still shows the card had room"
        );
    }

    #[test]
    fn the_note_says_dvr_lowers_the_settings_only_when_it_will() {
        let mut live = Live::default();
        let fell = Collapse {
            minute: 18,
            wait_ms: 96.4,
            best_wait_ms: 3.1,
            fps: 6.2,
            best_fps: 41.5,
            by_port: false,
            steps: true,
        };
        live.collapse = Some(fell);
        assert!(live
            .note()
            .ends_with("restarting the game does. DVR lowers the settings for the next start."));
        live.collapse = Some(Collapse {
            steps: false,
            ..fell
        });
        assert!(live.note().ends_with("restarting the game does."));
    }

    #[test]
    fn card_memory_is_read_from_vodka_and_victory_lines() {
        let mut vodka = Live::default();
        vodka.observe("INFO larp_gpu::cardmem: card memory summary pools=Upload 12, Card 3400 free_in_layer_heaps_mb=0 card_mb=6690 budget_mb=6950 target_mb=6733 budget_samples=30 over_target_samples=4 at_budget_samples=2 min_headroom_mb=-12 window_refused=0 pool_mb=2300 pool_budget_mb=2380 refused=0 level=1 pipelines=50000");
        assert_eq!(
            (vodka.vram_used_mb, vodka.vram_budget_mb),
            (Some(6690), Some(6950))
        );
        assert!(
            vodka.watch.card_full && vodka.watch.card_known,
            "at the budget in the summary's window"
        );
        let mut victory = Live::default();
        victory.observe("INFO victory_gpu::host: video memory as the system counts it, right after the swap chain is made: the card's own: budget 7143 MB, in use 3109 MB, 3699 MB could still be reserved, 0 MB reserved");
        assert_eq!(
            (victory.vram_used_mb, victory.vram_budget_mb),
            (Some(3109), Some(7143))
        );
        assert!(!victory.watch.card_full && victory.watch.card_known);
        let mut larp = Live::default();
        larp.observe(&card_line(6820, 6950));
        assert!(larp.watch.card_full, "98% of the budget is full");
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
        assert_eq!((m.collapsed, m.stepped), (None, false));
    }

    #[test]
    fn a_collapse_is_measured_even_while_pipelines_were_still_being_made() {
        let mut live = Live::default();
        let mut minute_making = |fps: f64, wait: f64| {
            for reading in 0..READINGS_A_MINUTE {
                let making = if reading < WORLD_LEAST { 0 } else { 2400 };
                live.observe(&larp_line(fps, wait, 4200, making));
            }
        };
        minute_making(40.0, 3.0);
        minute_making(6.0, 95.0);
        minute_making(5.5, 110.0);
        assert_eq!(live.collapse.map(|c| c.minute), Some(2));
        let m = live
            .measured()
            .expect("one minute of settled lines, but the fall is what the next start needs");
        assert_eq!((m.collapsed, m.minutes), (Some(2.0), 1.0));
        let mut calm = Live::default();
        for _ in 0..3 {
            for reading in 0..READINGS_A_MINUTE {
                let making = if reading < WORLD_LEAST { 0 } else { 2400 };
                calm.observe(&larp_line(40.0, 3.0, 4200, making));
            }
        }
        assert_eq!(calm.measured(), None, "too short to measure without a fall");
    }
}
