use crate::bench::{Aggregate, Bucket};
use crate::system::Vendor;
use serde::Serialize;

pub(crate) struct Entry<'a> {
    pub repo: &'a str,
    pub name: &'a str,
    pub key: String,
    pub made_for: &'a [String],
    pub listed_fps: Option<f64>,
    pub verified: bool,
    pub stars: Option<u64>,
    pub commits7d: Option<u64>,
    pub downloads: Option<u64>,
    pub assessed: Option<crate::portwatch::Assessment>,
    pub installed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Row {
    pub repo: String,
    pub name: String,
    pub percent: u8,
    pub score: f64,
    pub pcs: u32,
    pub hours: f64,
    pub fps: Option<f64>,
    pub fps_yours: Option<f64>,
    pub crashes_per_hour: Option<f64>,
    pub lab: Option<f64>,
    pub works: Option<u8>,
    pub verified: bool,
    pub stars: Option<u64>,
    pub downloads: Option<u64>,
    pub story: Option<u8>,
    pub taken_down: bool,
    pub made_for: Vec<String>,
    pub fits: bool,
    pub installed: bool,
    pub notes: Vec<&'static str>,
    pub bench_fps: Option<f64>,
    pub bench_pcs: u32,
    pub listed_fps: Option<f64>,
    pub commits7d: Option<u64>,
    pub proven: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Board {
    pub vendor: &'static str,
    pub rows: Vec<Row>,
}

#[derive(Default)]
struct Totals {
    pcs: u32,
    hours: f64,
    crash_hours: f64,
    crashes: f64,
    fps_weight: f64,
    fps_sum: f64,
}

impl Totals {
    fn add(&mut self, b: &Bucket) {
        self.pcs += b.pcs;
        let hours = b.hours.unwrap_or(0.0).max(0.0);
        self.hours += hours;
        if let Some(rate) = b.crashes_per_hour.filter(|_| hours > 0.0) {
            self.crash_hours += hours;
            self.crashes += rate * hours;
        }
        if let Some(fps) = b.fps.as_ref().filter(|f| f.med > 0.0) {
            let weight = f64::from(fps.n.max(1));
            self.fps_weight += weight;
            self.fps_sum += fps.med * weight;
        }
    }

    fn fps(&self) -> Option<f64> {
        (self.fps_weight > 0.0).then_some(self.fps_sum / self.fps_weight)
    }

    fn crash_rate(&self) -> Option<f64> {
        (self.crash_hours >= 0.5).then_some(self.crashes / self.crash_hours)
    }
}

pub(crate) fn vendor_word(v: Vendor) -> &'static str {
    match v {
        Vendor::Nvidia => "NVIDIA",
        Vendor::Amd => "AMD",
        Vendor::Intel => "Intel",
        Vendor::Apple => "Apple",
        Vendor::Other => "Other",
    }
}

pub(crate) fn fits(made_for: &[String], vendor: Vendor) -> bool {
    if made_for.is_empty() {
        return true;
    }
    let words: &[&str] = match vendor {
        Vendor::Nvidia => &["nvidia", "geforce", "rtx", "gtx"],
        Vendor::Amd => &["amd", "radeon", "rx "],
        Vendor::Intel => &["intel", "arc"],
        Vendor::Apple => &["apple", "mac", "metal"],
        Vendor::Other => &[],
    };
    made_for.iter().any(|m| {
        let m = m.to_lowercase();
        m.contains("all") || m.contains("any") || words.iter().any(|w| m.contains(w))
    })
}

fn bucket_vendor(gpu: &str) -> Option<Vendor> {
    let g = gpu.to_lowercase();
    if g.contains("rtx") || g.contains("gtx") || g.contains("geforce") {
        Some(Vendor::Nvidia)
    } else if g.contains("rx ") || g.contains("radeon") {
        Some(Vendor::Amd)
    } else if g.contains("arc ") || g.starts_with("arc") || g.contains("intel") {
        Some(Vendor::Intel)
    } else if g.contains("apple")
        || g.starts_with('m') && g.chars().nth(1).is_some_and(|c| c.is_ascii_digit())
    {
        Some(Vendor::Apple)
    } else {
        None
    }
}

const PROVEN_TESTERS: u64 = 25;
const PROVEN_ON_CARD: u64 = 10;

fn curve(value: f64, full: f64) -> f64 {
    if value <= 0.0 {
        return 0.0;
    }
    ((1.0 + value).ln() / (1.0 + full).ln()).min(1.0)
}

pub(crate) fn board(
    entries: &[Entry],
    agg: Option<&Aggregate>,
    vendor: Vendor,
    yours: &[String],
) -> Board {
    let mut rows: Vec<Row> = entries
        .iter()
        .map(|e| {
            let mut all = Totals::default();
            let mut same_vendor = Totals::default();
            let mut mine = Totals::default();
            if let Some(project) = agg.and_then(|a| a.projects.get(&e.key)) {
                for bucket in project.builds.values().flat_map(|b| b.buckets.iter()) {
                    all.add(bucket);
                    if bucket_vendor(&bucket.gpu) == Some(vendor) {
                        same_vendor.add(bucket);
                    }
                    if yours.iter().any(|y| y.eq_ignore_ascii_case(&bucket.gpu)) {
                        mine.add(bucket);
                    }
                }
            }
            let fits = fits(e.made_for, vendor);
            let mut notes: Vec<&'static str> = Vec::new();
            let assessed = e.assessed.as_ref();
            let lab = assessed.and_then(|a| a.lab.as_ref());
            let vendor_key = vendor_word(vendor);
            let lab_vendor = lab.and_then(|l| l.by_vendor.get(vendor_key));
            let fps_yours = mine.fps();
            let fps_lab = lab_vendor.and_then(|(_, f)| *f).or(lab.and_then(|l| l.fps));
            let fps = fps_yours
                .or(fps_lab)
                .or(same_vendor.fps())
                .or(all.fps())
                .or(e.listed_fps)
                .or(assessed.and_then(|a| a.fps));
            let crash = lab
                .and_then(|l| l.crashes_per_hour)
                .or(same_vendor.crash_rate())
                .or(all.crash_rate());
            let mut score = match lab {
                Some(l) if l.ranked() => l.score * 0.5,
                Some(l) if l.status == "retired" => l.score * 0.3,
                Some(l) => l.score * 0.2,
                None => assessed.map_or(0.0, |a| a.progress * 14.0),
            };
            if let Some(l) = lab {
                score += curve(l.testers as f64, 1500.0) * 8.0;
                score += l.works.unwrap_or(0.0).clamp(0.0, 1.0) * 6.0;
                if l.status == "retired" {
                    notes.push("retired");
                }
            }
            score += match (fps_yours, fps) {
                (Some(f), _) => (f / 40.0).min(1.0) * 12.0,
                (None, Some(f)) => (f / 40.0).min(1.0) * 10.0,
                (None, None) => 3.0,
            };
            score += match crash {
                Some(rate) => (1.0 - (rate / 2.0).min(1.0)) * 10.0,
                None => assessed.and_then(|a| a.stability).map_or(4.0, |s| s * 8.0),
            };
            score += curve(e.downloads.unwrap_or(0) as f64, 1_500_000.0) * 8.0;
            score += curve(e.stars.unwrap_or(0) as f64, 20000.0) * 4.0;
            score += curve(f64::from(all.pcs), 150.0) * 4.0
                + curve(f64::from(same_vendor.pcs), 60.0) * 2.0;
            score += curve(e.commits7d.unwrap_or(0) as f64, 25.0) * 4.0;
            if e.verified {
                score += 2.0;
            }
            let tested_vendor = lab_vendor.is_some_and(|(reports, _)| *reports >= 5);
            let fits = fits || tested_vendor;
            if !fits {
                score *= 0.3;
                notes.push("other_card");
            }
            let taken_down =
                assessed.is_some_and(|a| a.taken_down) && !crate::homes::has_moved(e.repo);
            if taken_down {
                score *= 0.5;
                notes.push("taken_down");
            }
            if all.pcs == 0 && lab.is_none() {
                notes.push("no_reports");
            }
            if crash.is_some_and(|r| r >= 1.0) {
                notes.push("crashes");
            }
            if fps_yours.is_some() || tested_vendor {
                notes.push("tested_on_yours");
            }
            if e.verified {
                notes.push("verified");
            }
            Row {
                repo: e.repo.to_owned(),
                name: e.name.to_owned(),
                percent: 0,
                score,
                pcs: lab.map_or(all.pcs, |l| l.testers as u32),
                hours: (all.hours * 10.0).round() / 10.0,
                fps: fps.map(|f| (f * 10.0).round() / 10.0),
                fps_yours: fps_yours.map(|f| (f * 10.0).round() / 10.0),
                crashes_per_hour: crash.map(|c| (c * 100.0).round() / 100.0),
                lab: lab.map(|l| (l.score * 10.0).round() / 10.0),
                works: lab.and_then(|l| l.works).map(|w| (w * 100.0).round() as u8),
                verified: e.verified,
                stars: e.stars,
                downloads: e.downloads,
                story: e
                    .assessed
                    .as_ref()
                    .filter(|a| a.story > 0.0)
                    .map(|a| (a.story * 100.0).round() as u8),
                taken_down,
                made_for: e.made_for.to_vec(),
                fits,
                installed: e.installed,
                notes,
                bench_fps: same_vendor
                    .fps()
                    .or(all.fps())
                    .map(|f| (f * 10.0).round() / 10.0),
                bench_pcs: all.pcs,
                listed_fps: e.listed_fps.map(|f| (f * 10.0).round() / 10.0),
                commits7d: e.commits7d,
                proven: fits
                    && !taken_down
                    && lab.is_some_and(|l| {
                        l.ranked()
                            && l.testers >= PROVEN_TESTERS
                            && l.works.is_some_and(|w| w >= 0.9)
                            && l.crashes_per_hour.is_none_or(|c| c < 1.0)
                    })
                    && lab_vendor.is_some_and(|(reports, _)| *reports >= PROVEN_ON_CARD),
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.name.cmp(&b.name))
    });
    let best = rows
        .first()
        .map(|r| r.score)
        .filter(|s| *s > 0.0)
        .unwrap_or(1.0);
    for r in &mut rows {
        r.percent = ((r.score / best) * 100.0).round().clamp(0.0, 100.0) as u8;
        r.score = (r.score * 10.0).round() / 10.0;
    }
    Board {
        vendor: vendor_word(vendor),
        rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agg() -> Aggregate {
        serde_json::from_str(
            r#"{"v":1,"tiers":{},"projects":{
              "a/popular":{"builds":{"x":{"buckets":[
                {"gpu":"RTX 4060 / 2080 tier","n":90,"pcs":90,"level":"early","fps":{"med":70,"iqr":[60,80],"p1":40,"n":20},"hours":30,"crashes_per_hour":0.1},
                {"gpu":"RX 6600 tier","n":10,"pcs":10,"level":"early","fps":{"med":40,"iqr":[30,50],"p1":20,"n":5},"hours":4,"crashes_per_hour":1.5}]}}},
              "a/crashy":{"builds":{"x":{"buckets":[
                {"gpu":"RTX 4060 / 2080 tier","n":40,"pcs":40,"level":"early","fps":{"med":65,"iqr":[60,70],"p1":40,"n":10},"hours":10,"crashes_per_hour":3.0}]}}}
            }}"#,
        )
        .unwrap()
    }

    fn entry<'a>(repo: &'a str, made_for: &'a [String]) -> Entry<'a> {
        Entry {
            repo,
            name: repo,
            key: repo.to_owned(),
            made_for,
            listed_fps: None,
            verified: false,
            stars: Some(10),
            commits7d: Some(2),
            downloads: None,
            assessed: None,
            installed: false,
        }
    }

    #[test]
    fn real_play_and_stability_put_the_best_first() {
        let any: Vec<String> = Vec::new();
        let entries = [
            entry("a/crashy", &any),
            entry("a/popular", &any),
            entry("a/unknown", &any),
        ];
        let b = board(
            &entries,
            Some(&agg()),
            Vendor::Nvidia,
            &["RTX 4060 / 2080 tier".to_string()],
        );
        assert_eq!(b.rows[0].repo, "a/popular");
        assert_eq!(b.rows[0].percent, 100);
        assert_eq!(b.rows[0].fps_yours, Some(70.0));
        assert!(b.rows[0].notes.contains(&"tested_on_yours"));
        assert_eq!(b.rows.last().unwrap().repo, "a/unknown");
        let crashy = b.rows.iter().find(|r| r.repo == "a/crashy").unwrap();
        assert!(crashy.notes.contains(&"crashes"));
        assert!(crashy.percent < 100);
    }

    #[test]
    fn ports_made_for_another_card_drop_down() {
        let nvidia = vec!["NVIDIA".to_string()];
        let any: Vec<String> = Vec::new();
        let entries = [entry("a/popular", &nvidia), entry("a/unknown", &any)];
        let b = board(&entries, Some(&agg()), Vendor::Amd, &[]);
        let popular = b.rows.iter().find(|r| r.repo == "a/popular").unwrap();
        assert!(!popular.fits);
        assert!(popular.notes.contains(&"other_card"));
        assert!(fits(&["AMD".to_string()], Vendor::Amd));
        assert!(fits(&[], Vendor::Intel));
        assert!(!fits(&["NVIDIA".to_string()], Vendor::Intel));
    }

    #[test]
    #[ignore]
    fn real_aggregate() {
        let path = std::env::var("DVR_AGG").unwrap();
        let agg: Aggregate = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let none: Vec<String> = Vec::new();
        let keys: Vec<String> = agg
            .projects
            .keys()
            .filter(|k| !k.starts_with("h:"))
            .cloned()
            .collect();
        let entries: Vec<Entry> = keys
            .iter()
            .map(|k| Entry {
                repo: k,
                name: k,
                key: k.clone(),
                made_for: &none,
                listed_fps: None,
                verified: false,
                stars: None,
                commits7d: None,
                downloads: None,
                assessed: None,
                installed: false,
            })
            .collect();
        for vendor in [Vendor::Nvidia, Vendor::Amd] {
            let b = board(
                &entries,
                Some(&agg),
                vendor,
                &["RTX 4060 / 2080 tier".to_string()],
            );
            for r in b.rows.iter().take(8) {
                println!(
                    "{:?} {:>3}% {} pcs={} h={} fps={:?} mine={:?} crash={:?}",
                    vendor,
                    r.percent,
                    r.repo,
                    r.pcs,
                    r.hours,
                    r.fps,
                    r.fps_yours,
                    r.crashes_per_hour
                );
            }
        }
    }

    #[test]
    #[ignore]
    fn real_scene() {
        let dir = std::path::PathBuf::from(std::env::var("DVR_PW").unwrap());
        let mut assessed =
            crate::portwatch::parse(&std::fs::read(dir.join("tracker.json")).unwrap());
        crate::portwatch::parse_community(
            &std::fs::read(dir.join("community.json")).unwrap(),
            &mut assessed,
        );
        let repos: Vec<String> = assessed.keys().cloned().collect();
        let none: Vec<String> = Vec::new();
        let nvidia_only = vec!["NVIDIA".to_string()];
        let entries: Vec<Entry> = repos
            .iter()
            .map(|r| Entry {
                repo: r,
                name: r,
                key: r.clone(),
                made_for: if r == "skuza-oss/vodka" {
                    &nvidia_only
                } else {
                    &none
                },
                listed_fps: None,
                verified: false,
                stars: None,
                commits7d: None,
                downloads: None,
                assessed: assessed.get(r).cloned(),
                installed: false,
            })
            .collect();
        for vendor in [Vendor::Nvidia, Vendor::Amd] {
            let b = board(&entries, None, vendor, &[]);
            for r in b.rows.iter().take(7) {
                println!(
                    "{:?} {:>3}% {} lab={:?} testers={} fps={:?} crash={:?} {:?}",
                    vendor, r.percent, r.repo, r.lab, r.pcs, r.fps, r.crashes_per_hour, r.notes
                );
            }
        }
    }

    #[test]
    fn reads_the_card_maker_of_a_bucket() {
        assert_eq!(bucket_vendor("RTX 4060 / 2080 tier"), Some(Vendor::Nvidia));
        assert_eq!(bucket_vendor("RX 6600 tier"), Some(Vendor::Amd));
        assert_eq!(bucket_vendor("Arc B580 class"), Some(Vendor::Intel));
        assert_eq!(bucket_vendor("M3 class"), Some(Vendor::Apple));
    }
}
