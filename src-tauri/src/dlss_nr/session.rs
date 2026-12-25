use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const MARK: &str = "DLSS neural rendering:";
const FILE: &str = "dlss-nr-last.json";
const SCALES: [u32; 4] = [100, 75, 50, 25];
const DETAIL: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Ran {
    Worked,
    Failed,
    Started,
    Unseen,
    NoUpscaler,
    Off,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Why {
    DriverOffer,
    OldDriver,
    DriverUnknown,
    Missing,
    BadFile,
    Folder,
    NoDlss,
    Card,
    Refused,
    Interrupted,
    Memory,
    FrameGeneration,
    Picture,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Outcome {
    pub ran: Ran,
    pub why: Option<Why>,
    pub detail: Option<String>,
    pub memory: bool,
    pub scale: Option<u32>,
    pub version: Option<String>,
    pub at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Seen {
    evaluated: bool,
    made: bool,
    scale: Option<u32>,
    memory: bool,
    frame_generation: bool,
    picture: bool,
    stopped: Option<String>,
}

pub(crate) fn reason(text: &str) -> Why {
    let lower = text.trim().to_ascii_lowercase();
    let has = |part: &str| lower.contains(part);
    if has("did not offer") || has("does not offer") {
        Why::DriverOffer
    } else if has("update the nvidia driver") || has("needs a newer driver") {
        Why::OldDriver
    } else if has("cannot verify nvidia driver") {
        Why::DriverUnknown
    } else if has("invalid nvidia signature") || has("invalid opennr dll") {
        Why::BadFile
    } else if lower.starts_with("install dlss 5") {
        Why::Missing
    } else if has("local ngx model folders") || has("cannot verify all local copies") {
        Why::Folder
    } else if has("ngx core is unavailable") {
        Why::NoDlss
    } else if has("eligible nvidia rtx") || has("identify the selected gpu") {
        Why::Card
    } else if has("previous nr session was interrupted") {
        Why::Interrupted
    } else if lower.starts_with("nr 0x")
        || has("ngx refused")
        || has("opennr init failed")
        || has("in a row did not run")
        || has("makes the feature did not run")
    {
        Why::Refused
    } else {
        Why::Other
    }
}

fn size_after(text: &str, field: &str) -> Option<(u32, u32)> {
    let rest = &text[text.find(field)? + field.len()..];
    let (width, rest) = rest.split_once('x')?;
    let height: String = rest.chars().take_while(char::is_ascii_digit).collect();
    Some((width.trim().parse().ok()?, height.parse().ok()?))
}

pub(crate) fn made_scale(text: &str) -> Option<u32> {
    let (picture, _) = size_after(text, "picture=")?;
    let (model, _) = size_after(text, "model=")?;
    if picture == 0 || model == 0 {
        return None;
    }
    let share = f64::from(model) * 100.0 / f64::from(picture);
    SCALES.into_iter().min_by(|a, b| {
        (f64::from(*a) - share)
            .abs()
            .total_cmp(&(f64::from(*b) - share).abs())
    })
}

fn clipped(text: &str) -> String {
    text.chars().take(DETAIL).collect()
}

impl Seen {
    pub(crate) fn observe(&mut self, line: &str) {
        let Some(at) = line.find(MARK) else {
            return;
        };
        let text = line[at + MARK.len()..].trim();
        if let Some(why) = text.strip_prefix("off for the rest of the run:") {
            self.stopped = Some(clipped(why.trim()));
        } else if text.starts_with("the first frame was evaluated") {
            self.evaluated = true;
        } else if text.starts_with("feature made") {
            self.made = true;
            if let Some(scale) = made_scale(text) {
                self.scale = Some(scale);
            }
        } else if text.starts_with("paused for GPU memory") {
            self.memory = true;
        } else if text.starts_with("openNR paused") {
            self.frame_generation = true;
        } else if text.starts_with("not applied to a picture") {
            self.picture = true;
        }
    }

    pub(crate) fn any(&self) -> bool {
        *self != Seen::default()
    }

    pub(crate) fn outcome(&self, asked: bool, upscaler_off: bool) -> Outcome {
        let stop = self
            .stopped
            .as_deref()
            .map(|text| (reason(text), text.to_owned()));
        let (ran, why, detail) = if self.evaluated {
            let (why, detail) = stop.unzip();
            (Ran::Worked, why, detail)
        } else if let Some((why, detail)) = stop {
            (Ran::Failed, Some(why), Some(detail))
        } else if self.memory {
            (Ran::Failed, Some(Why::Memory), None)
        } else if self.frame_generation {
            (Ran::Failed, Some(Why::FrameGeneration), None)
        } else if self.picture {
            (Ran::Failed, Some(Why::Picture), None)
        } else if self.made {
            (Ran::Started, None, None)
        } else if !asked {
            (Ran::Off, None, None)
        } else if upscaler_off {
            (Ran::NoUpscaler, None, None)
        } else {
            (Ran::Unseen, None, None)
        };
        Outcome {
            ran,
            why,
            detail,
            memory: self.memory,
            scale: self.scale.filter(|_| self.evaluated || self.made),
            version: None,
            at: 0,
        }
    }
}

pub(crate) fn switched_on(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "on" | "1" | "true" | "yes"
    )
}

fn own(name: &str, key: &str) -> bool {
    crate::launch_profile::PROFILES
        .iter()
        .any(|profile| name.strip_prefix(profile.prefix) == Some(key))
}

pub(crate) fn asked(settings: Option<&str>, env: &[(String, String)]) -> bool {
    settings.is_some_and(|text| switched_on(&crate::larp_settings::current(text, super::SETTING)))
        || env
            .iter()
            .any(|(name, value)| own(name, "DLSS_NR") && switched_on(value))
}

pub(crate) fn upscaler_off(settings: Option<&str>, env: &[(String, String)]) -> bool {
    settings.is_some_and(|text| {
        crate::larp_settings::current(text, "upscaler").eq_ignore_ascii_case("off")
    }) || env
        .iter()
        .any(|(name, value)| own(name, "UPSCALER") && value.trim().eq_ignore_ascii_case("off"))
}

pub(crate) fn path(state: &Path) -> PathBuf {
    state.join(FILE)
}

pub(crate) fn load(state: &Path) -> Option<Outcome> {
    std::fs::read_to_string(path(state))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
}

pub(crate) fn keep(state: &Path, seen: &Seen, asked: bool, upscaler_off: bool) -> Option<Outcome> {
    if !seen.any() && !asked && !path(state).is_file() {
        return None;
    }
    Some(seen.outcome(asked, upscaler_off))
}

pub(crate) fn save(state: &Path, outcome: &Outcome) {
    if let Ok(text) = serde_json::to_string(outcome) {
        let _ = crate::perf_check::write_atomic(&path(state), &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFUSED: &str = "\x1b[2m2026-12-19T18:57:04.073389Z\x1b[0m \x1b[33m WARN\x1b[0m \x1b[2mlarp_gpu::dlss::nr\x1b[0m\x1b[2m:\x1b[0m DLSS neural rendering: off for the rest of the run: NGX did not offer DLSS 5. Check driver and runtime";

    fn seen(lines: &[&str]) -> Seen {
        let mut seen = Seen::default();
        for line in lines {
            seen.observe(&crate::telemetry::strip_ansi(line));
        }
        seen
    }

    #[test]
    fn the_rtx_50_refusal_from_a_real_vodka_log_is_the_driver_not_offering_it() {
        let seen = seen(&[REFUSED]);
        let outcome = seen.outcome(true, false);
        assert_eq!(outcome.ran, Ran::Failed);
        assert_eq!(outcome.why, Some(Why::DriverOffer));
        assert_eq!(
            outcome.detail.as_deref(),
            Some("NGX did not offer DLSS 5. Check driver and runtime")
        );
        assert_eq!(
            reason("NGX does not offer Neural Rendering on this device"),
            Why::DriverOffer
        );
    }

    #[test]
    fn each_reason_vodka_gives_has_its_plain_cause() {
        for (text, why) in [
            (
                "Update the NVIDIA driver to 610.88 or newer",
                Why::OldDriver,
            ),
            (
                "Cannot verify NVIDIA driver version for openNR",
                Why::DriverUnknown,
            ),
            ("Install DLSS 5 NR via Get Runtimes", Why::Missing),
            ("Invalid NVIDIA signature on nvngx_dlssnr.dll", Why::BadFile),
            (
                "Invalid openNR DLL. Reinstall via Get Runtimes",
                Why::BadFile,
            ),
            (
                "Use absolute local NGX model folders without redirects",
                Why::Folder,
            ),
            (
                "Cannot verify all local copies of nvngx_dlssnr.dll",
                Why::Folder,
            ),
            ("The NVIDIA NGX core is unavailable", Why::NoDlss),
            (
                "Requires an eligible NVIDIA RTX GPU on native Windows",
                Why::Card,
            ),
            ("Cannot identify the selected GPU", Why::Card),
            ("Previous NR session was interrupted", Why::Interrupted),
            ("NR 0xbad0000b. Check driver and Get Runtimes", Why::Refused),
            (
                "NGX refused 8 evaluations in a row (last 0xbad00005)",
                Why::Refused,
            ),
            ("8 lists in a row did not run", Why::Refused),
            (
                "openNR init failed (0xbad00001). Check driver",
                Why::Refused,
            ),
            ("Cannot own the NR session lock", Why::Other),
        ] {
            assert_eq!(reason(text), why, "{text}");
        }
    }

    #[test]
    fn a_frame_evaluated_means_it_worked_at_the_size_the_model_was_made() {
        let seen = seen(&[
            "INFO larp_gpu::dlss::nr: DLSS neural rendering: selected runtime route=OpenNrDirect driver=Some(61656)",
            "INFO larp_gpu::dlss::nr: DLSS neural rendering: feature made (experimental; evaluated from the next frame with depth and motion vectors on) picture=2560x1440 format 28 model=1920x1080 hdr10=false",
            "INFO larp_gpu::dlss::nr: DLSS neural rendering: the first frame was evaluated picture=2560x1440 format 28 depth=[1712, 960] motion_vectors=[1712, 960]",
        ]);
        let outcome = seen.outcome(true, false);
        assert_eq!(outcome.ran, Ran::Worked);
        assert_eq!(outcome.why, None);
        assert_eq!(outcome.scale, Some(75));
        assert!(!outcome.memory);
    }

    #[test]
    fn the_scale_is_read_from_the_picture_and_the_model() {
        assert_eq!(
            made_scale("feature made picture=1920x1080 format 28 model=1920x1080 hdr10=false"),
            Some(100)
        );
        assert_eq!(
            made_scale("feature made picture=1920x1080 format 24 model=960x540 hdr10=true"),
            Some(50)
        );
        assert_eq!(
            made_scale("feature made picture=3840x2160 format 28 model=960x540"),
            Some(25)
        );
        assert_eq!(made_scale("feature made picture=0x0 model=64x64"), None);
        assert_eq!(made_scale("feature made"), None);
    }

    #[test]
    fn a_memory_pause_or_a_later_stop_is_kept_beside_a_frame_that_worked() {
        let seen = seen(&[
            "DLSS neural rendering: feature made picture=1920x1080 format 28 model=1920x1080",
            "DLSS neural rendering: the first frame was evaluated",
            "WARN larp_gpu::dlss::nr: DLSS neural rendering: paused for GPU memory pressure",
            "INFO larp_gpu::dlss::nr: DLSS neural rendering: resuming with fresh guides",
            "WARN larp_gpu::dlss::nr: DLSS neural rendering: off for the rest of the run: NGX refused 8 evaluations in a row (last 0xbad00005)",
        ]);
        let outcome = seen.outcome(true, false);
        assert_eq!(outcome.ran, Ran::Worked);
        assert!(outcome.memory);
        assert_eq!(outcome.why, Some(Why::Refused));
        assert_eq!(outcome.scale, Some(100));
    }

    #[test]
    fn pauses_without_a_frame_name_what_held_it() {
        let memory =
            seen(&["DLSS neural rendering: paused for GPU memory pressure"]).outcome(true, false);
        assert_eq!((memory.ran, memory.why), (Ran::Failed, Some(Why::Memory)));
        assert!(memory.memory);
        let generation = seen(&["DLSS neural rendering: openNR paused to avoid a known GPU hang with DLSS FG and MFG Unlocker (#2435/#3756). Set LARP_NR_DIRECT_LEGACY=1 at your own risk."]).outcome(true, false);
        assert_eq!(
            (generation.ran, generation.why),
            (Ran::Failed, Some(Why::FrameGeneration))
        );
        let picture = seen(&["DLSS neural rendering: not applied to a picture of this kind (not one plain 8- or 10-bit image, or HDR other than HDR10); such frames are shown as they are (said once; counted) format=10 hdr=true"]).outcome(true, false);
        assert_eq!(
            (picture.ran, picture.why),
            (Ran::Failed, Some(Why::Picture))
        );
        let started = seen(&[
            "DLSS neural rendering: feature made picture=1920x1080 format 28 model=960x540",
        ])
        .outcome(true, false);
        assert_eq!((started.ran, started.scale), (Ran::Started, Some(50)));
    }

    #[test]
    fn without_its_lines_the_settings_say_whether_it_was_off_or_had_no_upscaler() {
        let none = Seen::default();
        assert!(!none.any());
        assert_eq!(none.outcome(false, false).ran, Ran::Off);
        assert_eq!(none.outcome(true, true).ran, Ran::NoUpscaler);
        assert_eq!(none.outcome(true, false).ran, Ran::Unseen);
        assert_eq!(none.outcome(false, true).ran, Ran::Off);
        let other = seen(&[
            "INFO larp_gpu::host: 60.0 fps",
            "DLSS neural rendering: off; its feature and textures are released",
        ]);
        assert!(!other.any());
    }

    #[test]
    fn the_setting_and_the_upscaler_are_read_from_the_settings_and_the_switches() {
        let on = "[picture]\nupscaler = dlss\nneural_rendering = on\n";
        let off = "[picture]\r\nupscaler = off\r\nneural_rendering = default\r\n";
        assert!(asked(Some(on), &[]));
        assert!(!asked(Some(off), &[]));
        assert!(!asked(None, &[]));
        assert!(asked(None, &[("LARP_DLSS_NR".into(), "1".into())]));
        assert!(!asked(None, &[("LARP_DLSS_NR".into(), "0".into())]));
        assert!(!upscaler_off(Some(on), &[]));
        assert!(upscaler_off(Some(off), &[]));
        assert!(upscaler_off(
            Some(on),
            &[("LARP_UPSCALER".into(), "OFF".into())]
        ));
    }

    #[test]
    fn a_session_is_kept_only_for_a_port_that_used_it_or_had_a_result_before() {
        let root = std::env::temp_dir().join(format!("dvr-nr-session-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let state = root.join("state");
        assert_eq!(keep(&state, &Seen::default(), false, false), None);
        let failed = keep(&state, &seen(&[REFUSED]), true, false).unwrap();
        save(&state, &failed);
        assert_eq!(load(&state), Some(failed));
        let off = keep(&state, &Seen::default(), false, false).unwrap();
        assert_eq!(off.ran, Ran::Off);
        save(&state, &off);
        assert_eq!(load(&state).map(|o| o.ran), Some(Ran::Off));
        let text = serde_json::to_string(&off).unwrap();
        assert!(text.contains("\"ran\":\"off\""), "{text}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
