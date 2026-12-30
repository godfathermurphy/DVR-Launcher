use crate::session_record::{self, FpsStats, SessionRecord};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Instant;

type Records = BTreeMap<String, Record>;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(from = "Records", into = "Records")]
pub struct History(Arc<Mutex<Records>>);

#[derive(Clone, Default, Serialize, Deserialize)]
struct Record {
    total_ms: u64,
    session_ms: u64,
    samples: u64,
    mean_fps: f64,
    latest_fps: Option<f64>,
    #[serde(default)]
    all_sessions: Option<FpsAverage>,
    #[serde(default)]
    without_exact_60: FpsAverage,
    #[serde(skip)]
    started: Option<Instant>,
    #[serde(skip)]
    readings: Vec<(f64, f64)>,
    #[serde(default, skip_serializing_if = "VecDeque::is_empty")]
    sessions: VecDeque<SessionRecord>,
}

impl Record {
    fn average(&self) -> FpsAverage {
        self.all_sessions.unwrap_or(FpsAverage {
            samples: self.samples,
            mean: self.mean_fps,
        })
    }

    fn snapshot(&self, now: Instant) -> Self {
        let mut record = self.clone();
        if let Some(started) = record.started.take() {
            let ms = now.saturating_duration_since(started).as_millis() as u64;
            record.total_ms = record.total_ms.saturating_add(ms);
            record.session_ms = record.session_ms.saturating_add(ms);
        }
        record
    }

    fn selected_average(&self, include_exact_60: bool) -> Option<f64> {
        let avg = if include_exact_60 {
            self.average()
        } else {
            self.without_exact_60
        };
        (avg.samples > 0).then_some(avg.mean)
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct FpsAverage {
    samples: u64,
    mean: f64,
}

impl FpsAverage {
    fn observe(&mut self, value: f64) {
        self.samples += 1;
        self.mean += (value - self.mean) / self.samples as f64;
    }
}

pub struct ProfileStats {
    pub playtime: String,
    pub average_fps: Option<f64>,
    #[cfg(test)]
    pub latest_fps: Option<f64>,
    #[cfg(test)]
    pub playing: bool,
}

impl From<Records> for History {
    fn from(records: Records) -> Self {
        Self(Arc::new(Mutex::new(records)))
    }
}

impl From<History> for Records {
    fn from(history: History) -> Self {
        let records = history.0.lock().unwrap();
        let now = Instant::now();
        records
            .iter()
            .map(|(key, record)| (key.clone(), record.snapshot(now)))
            .collect()
    }
}

impl History {
    pub fn start(&self, key: String) -> Session {
        let mut records = self.0.lock().unwrap();
        let record = records.entry(key.clone()).or_default();
        *record = Record {
            total_ms: record.total_ms,
            all_sessions: Some(record.average()),
            without_exact_60: record.without_exact_60,
            started: Some(Instant::now()),
            sessions: std::mem::take(&mut record.sessions),
            ..Record::default()
        };
        Session {
            history: self.clone(),
            key,
            at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            starts: 1,
            exit: None,
            ended_by_launcher: false,
            peak: crate::platform::ProcessPeak::default(),
            tel: None,
            diag: None,
        }
    }

    pub fn sessions(&self, key: &str) -> Vec<SessionRecord> {
        self.0
            .lock()
            .unwrap()
            .get(key)
            .map(|record| record.sessions.iter().cloned().collect())
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub fn averages(&self, include_exact_60: bool) -> BTreeMap<String, f64> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(key, record)| {
                record
                    .selected_average(include_exact_60)
                    .map(|fps| (key.clone(), fps))
            })
            .collect()
    }

    pub fn reset_fps(&self, key: &str) {
        if let Some(record) = self.0.lock().unwrap().get_mut(key) {
            record.all_sessions = Some(FpsAverage::default());
            record.without_exact_60 = FpsAverage::default();
        }
    }

    pub fn profile(&self, key: &str, include_exact_60: bool) -> Option<ProfileStats> {
        let records = self.0.lock().unwrap();
        let record = records.get(key)?;
        Some(ProfileStats {
            playtime: duration(record.snapshot(Instant::now()).total_ms),
            average_fps: record.selected_average(include_exact_60),
            #[cfg(test)]
            latest_fps: record.latest_fps,
            #[cfg(test)]
            playing: record.started.is_some(),
        })
    }
}

fn duration(ms: u64) -> String {
    let seconds = ms / 1000;
    match seconds {
        0 => "<1s".into(),
        1..60 => format!("{seconds}s"),
        60..3600 => format!("{}m", seconds / 60),
        _ => format!("{}h {}m", seconds / 3600, seconds / 60 % 60),
    }
}

pub struct Session {
    history: History,
    key: String,
    at: u64,
    starts: u32,
    exit: Option<std::process::ExitStatus>,
    ended_by_launcher: bool,
    peak: crate::platform::ProcessPeak,
    pub tel: Option<session_record::Telemetry>,
    pub diag: Option<session_record::Diag>,
}

pub struct Finish {
    pub stopped_by_player: bool,
    pub through_runner: bool,
    pub record: SessionRecord,
}

impl Session {
    pub fn restarted(&mut self) {
        self.starts += 1;
        let mut records = self.history.0.lock().unwrap();
        if let Some(record) = records.get_mut(&self.key) {
            record.started.get_or_insert_with(Instant::now);
        }
    }

    pub fn hold(&self) {
        let mut records = self.history.0.lock().unwrap();
        if let Some(record) = records.get_mut(&self.key) {
            record.started = None;
        }
    }

    pub fn begins(&self) {
        let mut records = self.history.0.lock().unwrap();
        if let Some(record) = records.get_mut(&self.key) {
            record.started.get_or_insert_with(Instant::now);
        }
    }

    pub fn process_ended(
        &mut self,
        exit: Option<std::process::ExitStatus>,
        by_launcher: bool,
        peak: crate::platform::ProcessPeak,
    ) {
        self.stop_clock();
        self.exit = exit;
        self.ended_by_launcher = by_launcher;
        self.peak.merge(peak);
    }

    pub fn finish(self, finish: Finish) -> SessionRecord {
        self.stop_clock();
        let mut records = self.history.0.lock().unwrap();
        let record = records.get_mut(&self.key).unwrap();
        let exit = self.exit.as_ref().map(session_record::ProcessExit::of);
        let report = fps_report(&record.readings);
        let mut out = SessionRecord {
            at: self.at,
            len: record.session_ms / 1000,
            exit: session_record::classify(
                exit,
                finish.stopped_by_player,
                self.ended_by_launcher,
                finish.through_runner,
            ),
            code: exit.and_then(|e| e.code),
            signal: exit.and_then(|e| e.signal),
            starts: self.starts,
            ..finish.record
        };
        if self.tel.is_some() {
            out.tel = self.tel.clone();
        }
        if self.diag.is_some() {
            out.diag = self.diag.clone();
        }
        if !finish.through_runner {
            let vram = self.peak.vram_bytes.map(session_record::gb);
            out.mem = session_record::MemPeak {
                ram: self.peak.ram_bytes.map(session_record::gb),
                vram,
                vlim: session_record::vram_limit(vram, out.vram.map(f64::from)),
            };
        }
        if let Some(report) = &report {
            out.tel.get_or_insert_with(Default::default).dips = Some(report.dips);
        }
        out.fps = report.map(|report| report.stats);
        out.tidy();
        record.sessions.push_back(out.clone());
        while record.sessions.len() > session_record::KEPT {
            record.sessions.pop_front();
        }
        drop(records);
        out
    }

    pub fn observe(&self, line: &str) {
        if let Some(value) = renderer_fps(line) {
            let mut records = self.history.0.lock().unwrap();
            let record = records.get_mut(&self.key).unwrap();
            let mut avg = record.average();
            avg.observe(value);
            record.all_sessions = Some(avg);
            if value != 60.0 {
                record.without_exact_60.observe(value);
            }
            record.samples += 1;
            record.mean_fps += (value - record.mean_fps) / record.samples as f64;
            record.latest_fps = Some(value);
            let at = record.session_ms as f64 / 1000.0
                + record.started.map_or(0.0, |s| s.elapsed().as_secs_f64());
            if !in_menu(line) {
                record.readings.push((at, value));
            }
        }
    }

    pub fn stop_clock(&self) {
        let mut records = self.history.0.lock().unwrap();
        let record = records.get_mut(&self.key).unwrap();
        *record = record.snapshot(Instant::now());
    }

    pub fn summary(&self) -> String {
        let records = self.history.0.lock().unwrap();
        let record = &records[&self.key];
        let fps = if record.samples == 0 {
            "FPS unavailable (no renderer readings)".into()
        } else {
            format!(
                "{:.1} FPS average across {} renderer readings",
                record.mean_fps, record.samples
            )
        };
        let mut summary = format!("Session playtime {} · {fps}", duration(record.session_ms));
        if let Some(report) = session_report(&record.readings) {
            summary.push('\n');
            summary.push_str(&report);
        }
        summary
    }
}

const WARM_UP_SECONDS: f64 = 120.0;

const BANDS: &[(f64, &str)] = &[
    (60.0, "60+"),
    (30.0, "30-60"),
    (20.0, "20-30"),
    (10.0, "10-20"),
    (5.0, "5-10"),
    (0.0, "under 5 (freezes)"),
];

struct FpsReport {
    stats: FpsStats,
    counts: Vec<usize>,
    whole_session: bool,
    average: f64,
    median: f64,
    p5: f64,
    p1: f64,
    dips: u32,
}

fn percentages(counts: &[usize], total: usize) -> Vec<u32> {
    if total == 0 {
        return vec![0; counts.len()];
    }
    let exact: Vec<f64> = counts
        .iter()
        .map(|c| *c as f64 * 100.0 / total as f64)
        .collect();
    let mut shares: Vec<u32> = exact.iter().map(|e| e.floor() as u32).collect();
    let left = 100u32.saturating_sub(shares.iter().sum::<u32>());
    let mut order: Vec<usize> = (0..counts.len()).collect();
    order.sort_by(|a, b| {
        (exact[*b] - exact[*b].floor())
            .total_cmp(&(exact[*a] - exact[*a].floor()))
            .then(a.cmp(b))
    });
    for i in order.into_iter().take(left as usize) {
        shares[i] += 1;
    }
    shares
}

fn median_of(values: &[f64]) -> f64 {
    let count = values.len();
    if count % 2 == 1 {
        values[count / 2]
    } else {
        (values[count / 2 - 1] + values[count / 2]) / 2.0
    }
}

fn one_decimal(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn fps_report(readings: &[(f64, f64)]) -> Option<FpsReport> {
    let after: Vec<(f64, f64)> = readings
        .iter()
        .copied()
        .filter(|(at, _)| *at >= WARM_UP_SECONDS)
        .collect();
    let whole_session = after.is_empty();
    let used = if whole_session {
        readings.to_vec()
    } else {
        after
    };
    if used.is_empty() {
        return None;
    }
    let mut values: Vec<f64> = used.iter().map(|(_, fps)| *fps).collect();
    values.sort_by(f64::total_cmp);
    let count = values.len();
    let low = |share: f64| values[((count as f64 * share).ceil() as usize).clamp(1, count) - 1];
    let median = median_of(&values);
    let average = values.iter().sum::<f64>() / count as f64;
    let mut counts = Vec::new();
    let mut above = f64::INFINITY;
    for (floor, _) in BANDS {
        counts.push(
            values
                .iter()
                .filter(|fps| **fps >= *floor && **fps < above)
                .count(),
        );
        above = *floor;
    }
    let mut times: Vec<f64> = used.iter().map(|(at, _)| *at).collect();
    times.sort_by(f64::total_cmp);
    let mut gaps: Vec<f64> = times
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|gap| *gap > 0.0)
        .collect();
    gaps.sort_by(f64::total_cmp);
    let iv = (!gaps.is_empty()).then(|| (median_of(&gaps) * 100.0).round() / 100.0);
    let dips = values.iter().filter(|fps| **fps < median * 0.5).count() as u32;
    let (p5, p1) = (low(0.05), low(0.01));
    Some(FpsReport {
        stats: FpsStats {
            n: count as u32,
            t0: times[0].max(0.0) as u64,
            t1: times[count - 1].max(0.0) as u64,
            avg: one_decimal(average),
            med: one_decimal(median),
            p5: one_decimal(p5),
            p1: one_decimal(p1),
            bands: percentages(&counts, count),
            iv,
        },
        counts,
        whole_session,
        average,
        median,
        p5,
        p1,
        dips,
    })
}

impl FpsReport {
    fn text(&self) -> String {
        let count = self.stats.n as usize;
        let note = if self.whole_session {
            "whole session, shorter than 2 min"
        } else {
            "after the first 2 min"
        };
        let bands: Vec<String> = BANDS
            .iter()
            .zip(&self.counts)
            .filter(|(_, inside)| **inside > 0)
            .map(|((_, name), inside)| format!("{name} {}%", (inside * 100 + count / 2) / count))
            .collect();
        format!(
            "Frame rate ({note}, {count} readings): average {:.1}, median {:.1}, 5% low {:.1}, 1% low {:.1} · time in each band: {}",
            self.average,
            self.median,
            self.p5,
            self.p1,
            bands.join(", ")
        )
    }
}

fn session_report(readings: &[(f64, f64)]) -> Option<String> {
    fps_report(readings).map(|report| report.text())
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop_clock();
    }
}

fn in_menu(line: &str) -> bool {
    line.split_once(" draws/frame")
        .and_then(|(before, _)| before.rsplit([' ', ',']).next())
        .and_then(|draws| draws.parse::<u32>().ok())
        .is_some_and(|draws| draws <= crate::perf_check::IN_WORLD_DRAWS)
}

pub(crate) fn renderer_fps(line: &str) -> Option<f64> {
    let (prefix, rest) = line.split_once(" fps, ")?;
    if !prefix.contains("_gpu::host") {
        return None;
    }
    let (ms, _) = rest.split_once(" ms/frame")?;
    let ms: f64 = ms.parse().ok()?;
    let fps: f64 = prefix.split_whitespace().next_back()?.parse().ok()?;
    (ms.is_finite() && ms >= 0.0 && fps.is_finite() && fps >= 0.0).then_some(fps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn menus_are_left_out_of_a_sessions_frame_rate() {
        let line = |fps: u32, draws: u32| {
            format!("INFO larp_gpu::host: {fps}.0 fps, 9.0 ms/frame (0.4 ms preparing), {draws} draws/frame; dropped per frame: 0")
        };
        assert!(in_menu(&line(240, 12)));
        assert!(!in_menu(&line(25, 5514)));
        assert!(!in_menu("larp_gpu::host: 20.0 fps, 50.0 ms/frame"));
    }

    #[test]
    fn checkpoints_include_live_time_once_and_totals_survive_relaunch() {
        let history = History::default();
        let session = history.start("scarlett".into());
        history
            .0
            .lock()
            .unwrap()
            .get_mut("scarlett")
            .unwrap()
            .started = Some(Instant::now() - Duration::from_secs(90));
        session.observe("\x1b[2mvictory_gpu::host\x1b[0m\x1b[2m:\x1b[0m 12.4 fps, 80.5 ms/frame (42.2 preparing)");
        let live = history.profile("scarlett", true).unwrap();
        assert!(live.playing);
        assert_eq!(live.playtime, "1m");
        assert_eq!(live.latest_fps, Some(12.4));
        let checkpoint = serde_json::to_string(&history).unwrap();
        let restored: History = serde_json::from_str(&checkpoint).unwrap();
        assert!(!restored.profile("scarlett", true).unwrap().playing);
        assert!(restored.profile("unplayed", true).is_none());
        session.stop_clock();
        let ms = history.0.lock().unwrap()["scarlett"].total_ms;
        drop(session);
        assert_eq!(history.0.lock().unwrap()["scarlett"].total_ms, ms);
        let next = restored.start("scarlett".into());
        assert_eq!(restored.profile("scarlett", true).unwrap().latest_fps, None);
        drop(next);
        assert_eq!(restored.profile("scarlett", true).unwrap().playtime, "1m");
        assert_eq!(
            restored.profile("scarlett", true).unwrap().average_fps,
            Some(12.4)
        );
    }

    #[test]
    fn older_readings_and_new_sessions_are_sample_weighted_and_reset_independently() {
        let history: History = serde_json::from_str(r#"{"a":{"total_ms":120000,"session_ms":10000,"samples":3,"mean_fps":20.0,"latest_fps":22.0}}"#).unwrap();
        assert_eq!(history.averages(true)["a"], 20.0);
        let b = history.start("b".into());
        b.observe("victory_gpu::host: 50 fps, 20 ms/frame");
        let a = history.start("a".into());
        a.observe("victory_gpu::host: 60 fps, 16.7 ms/frame");
        assert_eq!(history.averages(true)["a"], 30.0);
        history.reset_fps("a");
        let reloaded: History =
            serde_json::from_str(&serde_json::to_string(&history).unwrap()).unwrap();
        assert!(!reloaded.averages(true).contains_key("a"));
        assert_eq!(reloaded.averages(true)["b"], 50.0);
        assert_eq!(reloaded.profile("a", true).unwrap().playtime, "2m");
        a.observe("victory_gpu::host: 40 fps, 25 ms/frame");
        assert_eq!(history.averages(true)["a"], 40.0);
        assert!(a
            .summary()
            .contains("50.0 FPS average across 2 renderer readings"));
        drop(a);
        drop(history.start("a".into()));
        assert_eq!(history.averages(true)["a"], 40.0);
    }

    #[test]
    fn exact_filter_is_reversible_and_never_guesses_from_legacy_means() {
        let old: History = serde_json::from_str(r#"{"p":{"total_ms":1000,"session_ms":1000,"samples":2,"mean_fps":45.0,"latest_fps":60.0}}"#).unwrap();
        assert_eq!(old.averages(true)["p"], 45.0);
        assert!(old.averages(false).is_empty());
        let session = old.start("p".into());
        session.observe("victory_gpu::host: 60.0 fps, 16.7 ms/frame");
        assert!(old.averages(false).is_empty());
        for sample in [59.9, 60.1, 30.0] {
            session.observe(&format!("victory_gpu::host: {sample} fps, 16.7 ms/frame"));
        }
        assert_eq!(old.profile("p", false).unwrap().average_fps, Some(50.0));
        assert_eq!(old.averages(true)["p"], 50.0);
        drop(session);
        let next = old.start("p".into());
        next.observe("victory_gpu::host: 60 fps, 16.7 ms/frame");
        let restored: History =
            serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
        assert_eq!(restored.averages(false)["p"], 50.0);
        assert!(restored.averages(true)["p"] > 51.0);
        restored.reset_fps("p");
        assert!(restored.averages(false).is_empty() && restored.averages(true).is_empty());
    }

    #[test]
    fn the_session_report_leaves_out_the_warm_up_and_gives_lows_and_bands() {
        assert_eq!(session_report(&[]), None);
        let mut readings: Vec<(f64, f64)> = (0..10).map(|i| (i as f64 * 5.0, 1.0)).collect();
        readings.extend((0..100).map(|i| (130.0 + i as f64 * 5.0, if i < 2 { 4.0 } else { 40.0 })));
        let report = session_report(&readings).unwrap();
        assert!(
            report.starts_with("Frame rate (after the first 2 min, 100 readings):"),
            "{report}"
        );
        assert!(report.contains("average 39.3, median 40.0"), "{report}");
        assert!(report.contains("5% low 40.0, 1% low 4.0"), "{report}");
        assert!(
            report.contains("30-60 98%, under 5 (freezes) 2%"),
            "{report}"
        );
        let short = session_report(&[(1.0, 10.0), (6.0, 20.0)]).unwrap();
        assert!(
            short.contains("whole session, shorter than 2 min, 2 readings"),
            "{short}"
        );
        assert!(short.contains("median 15.0"), "{short}");
    }

    #[test]
    fn the_structured_report_matches_the_text_and_measures_the_interval() {
        assert!(fps_report(&[]).is_none());
        let mut readings: Vec<(f64, f64)> = (0..10).map(|i| (i as f64 * 5.0, 1.0)).collect();
        readings.extend((0..100).map(|i| (130.0 + i as f64 * 5.0, if i < 2 { 4.0 } else { 40.0 })));
        let report = fps_report(&readings).unwrap();
        let stats = &report.stats;
        assert_eq!((stats.n, stats.t0, stats.t1), (100, 130, 625));
        assert_eq!(
            (stats.avg, stats.med, stats.p5, stats.p1),
            (39.3, 40.0, 40.0, 4.0)
        );
        assert_eq!(stats.bands, vec![0, 98, 0, 0, 0, 2]);
        assert_eq!(stats.iv, Some(5.0));
        assert_eq!(report.dips, 2);
        assert!(stats.p1 <= stats.p5 && stats.p5 <= stats.med);
        let one = fps_report(&[(3.0, 25.0)]).unwrap();
        assert_eq!(
            (one.stats.n, one.stats.iv, one.whole_session),
            (1, None, true)
        );
        let thirds: Vec<(f64, f64)> = [70.0, 45.0, 25.0]
            .iter()
            .enumerate()
            .map(|(i, fps)| (i as f64, *fps))
            .collect();
        let bands = fps_report(&thirds).unwrap().stats.bands;
        assert_eq!(bands.iter().sum::<u32>(), 100, "{bands:?}");
        assert_eq!(
            percentages(&[1, 1, 1, 0, 0, 0], 3),
            vec![34, 33, 33, 0, 0, 0]
        );
        assert_eq!(percentages(&[0; 6], 0), vec![0; 6]);
    }

    #[test]
    fn one_play_is_one_session_across_restarts() {
        let history = History::default();
        let mut session = history.start("p".into());
        history.0.lock().unwrap().get_mut("p").unwrap().started =
            Some(Instant::now() - Duration::from_secs(200));
        session.observe("victory_gpu::host: 30 fps, 33 ms/frame");
        session.process_ended(
            None,
            true,
            crate::platform::ProcessPeak {
                ram_bytes: Some(3 << 30),
                vram_bytes: Some(11_800 << 20),
            },
        );
        session.restarted();
        history.0.lock().unwrap().get_mut("p").unwrap().started =
            Some(Instant::now() - Duration::from_secs(100));
        session.observe("victory_gpu::host: 50 fps, 20 ms/frame");
        #[cfg(windows)]
        let ok = {
            use std::os::windows::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(0)
        };
        #[cfg(unix)]
        let ok = {
            use std::os::unix::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(0)
        };
        session.process_ended(
            Some(ok),
            false,
            crate::platform::ProcessPeak {
                ram_bytes: Some(5 << 30),
                vram_bytes: None,
            },
        );
        let record = session.finish(Finish {
            stopped_by_player: false,
            through_runner: false,
            record: SessionRecord {
                os: "windows".into(),
                vram: Some(12),
                ..Default::default()
            },
        });
        assert_eq!(record.starts, 2);
        assert_eq!(record.exit, session_record::ExitKind::Ok);
        assert_eq!(record.code, Some(0));
        assert!((299..=301).contains(&record.len), "{}", record.len);
        let fps = record.fps.as_ref().unwrap();
        assert_eq!((fps.n, fps.avg), (2, 40.0));
        assert_eq!(record.tel.as_ref().unwrap().dips, Some(0));
        assert_eq!(
            record.mem,
            session_record::MemPeak {
                ram: Some(5.0),
                vram: Some(11.5),
                vlim: Some(true)
            }
        );
        assert_eq!(record.os, "windows");
        assert_eq!(history.sessions("p"), vec![record.clone()]);
        let next = history.start("p".into());
        assert_eq!(history.sessions("p").len(), 1);
        drop(next);
        let saved: History =
            serde_json::from_str(&serde_json::to_string(&history).unwrap()).unwrap();
        assert_eq!(saved.sessions("p"), vec![record]);
        for _ in 0..session_record::KEPT + 3 {
            let session = history.start("p".into());
            session.finish(Finish {
                stopped_by_player: true,
                through_runner: false,
                record: SessionRecord::default(),
            });
        }
        let kept = history.sessions("p");
        assert_eq!(kept.len(), session_record::KEPT);
        assert!(kept
            .iter()
            .all(|r| r.exit == session_record::ExitKind::Stopped && r.fps.is_none()));
        assert!(history.sessions("unplayed").is_empty());
    }

    #[test]
    fn only_finite_renderer_measurements_count() {
        assert_eq!(renderer_fps("target 60 fps, 16.7 ms/frame"), None);
        assert_eq!(renderer_fps("victory_gpu::host: NaN fps, 0 ms/frame"), None);
        assert_eq!(
            renderer_fps("victory_gpu::host: 20 fps, unknown ms/frame"),
            None
        );
        assert_eq!(
            renderer_fps("victory_gpu::host: 0.0 fps, 0.0 ms/frame"),
            Some(0.0)
        );
    }

    #[test]
    fn larp_and_other_forks_are_read_too() {
        assert_eq!(
            renderer_fps("2026-12-12T23:55:48Z INFO larp_gpu::host: 31.1 fps, 32.1 ms/frame (0.4 ms preparing), 10 draws/frame"),
            Some(31.1)
        );
    }
}
