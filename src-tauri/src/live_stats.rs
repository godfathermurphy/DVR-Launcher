use serde::Serialize;
use std::sync::OnceLock;

use regex::Regex;

const KEPT: usize = 90;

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
    #[serde(skip)]
    settled: Vec<f32>,
    #[serde(skip)]
    lows: Vec<f32>,
    #[serde(skip)]
    busy: Vec<u32>,
    #[serde(skip)]
    vram_peak: f64,
}

const SETTLED_KEPT: usize = 4000;
const READING_SECS: f64 = 5.0;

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
        if !raw.contains("_gpu::host") {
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
        static VRAM: OnceLock<Regex> = OnceLock::new();
        if let Some(m) =
            pattern(&VRAM, r"card's own in use (\d+) MB of a budget of (\d+) MB").captures(line)
        {
            self.vram_used_mb = m[1].parse().ok();
            self.vram_budget_mb = m[2].parse().ok();
            if let (Some(used), Some(budget)) = (self.vram_used_mb, self.vram_budget_mb) {
                if budget > 0 {
                    self.vram_peak = self.vram_peak.max(used as f64 / budget as f64);
                }
            }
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
