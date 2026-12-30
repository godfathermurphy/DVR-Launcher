use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(crate) const OBSERVED: &str = "7952987A/vram-observed.json";
const REAL_LEAST: f64 = 40.0;
const EIGHT_GB_CARD: f64 = 8.5;
const MEMORY_FULL: f64 = 0.9;
const MEMORY_AT_TOP: f64 = 0.98;
const OVER_MANY: u32 = 10;
const PRESSURE_HIGH: u32 = 2;
const WAITS_MANY: u32 = 15;
const WEAK_FPS: f64 = 45.0;
const WEAK_LOW: f64 = 25.0;
const FIX_CAP: u32 = 120;
const FIX_CAP_LEAST: u32 = 80;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Facts {
    pub fps: Option<f64>,
    pub low: Option<f64>,
    pub minutes: Option<f64>,
    pub generation: u32,
    pub cap: Option<u32>,
    pub cap_in_file: bool,
    pub caps: Vec<u32>,
    pub frame_warp: bool,
    pub neural: bool,
    pub ray_reconstruction: bool,
    pub textures: String,
    pub mode: String,
    pub card_gb: Option<f64>,
    pub memory: Option<f64>,
    pub over_budget: u32,
    pub pressure: u32,
    pub moved: bool,
    pub waits: u32,
    pub settable: bool,
}

impl Facts {
    pub(crate) fn real(&self) -> Option<f64> {
        if self.generation < 2 {
            return None;
        }
        match self.cap {
            Some(cap) => {
                let most = f64::from(cap) / f64::from(self.generation);
                Some(self.fps.map_or(most, |fps| fps.min(most)))
            }
            None => self.fps,
        }
    }

    fn weak(&self) -> bool {
        self.fps.is_some_and(|fps| fps < WEAK_FPS) || self.low.is_some_and(|low| low < WEAK_LOW)
    }

    fn memory_full(&self) -> bool {
        self.memory.is_some_and(|m| m >= MEMORY_FULL) || self.over_budget >= OVER_MANY
    }

    fn card_at_most(&self, gb: f64) -> bool {
        self.card_gb.is_some_and(|card| card > 0.0 && card <= gb)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    FrameGeneration,
    CardMemory,
    FrameWarp,
    NeuralRendering,
    Shaders,
    SettingsMoved,
    Unclear,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Change {
    pub key: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Cause {
    pub kind: Kind,
    pub weight: u32,
    #[serde(default)]
    pub fix: Vec<Change>,
    #[serde(default)]
    pub applied: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Frames {
    pub facts: Facts,
    pub causes: Vec<Cause>,
}

fn change(key: &str, to: &str) -> Change {
    Change {
        key: key.to_owned(),
        to: to.to_owned(),
        from: None,
    }
}

fn cause(kind: Kind, weight: u32, fix: Vec<Change>) -> Cause {
    Cause {
        kind,
        weight,
        fix,
        applied: false,
    }
}

fn fewer_textures(now: &str) -> Option<&'static str> {
    match now {
        "2 levels down" => None,
        "1 level down" => Some("2 levels down"),
        _ => Some("1 level down"),
    }
}

fn generation_fix(f: &Facts) -> Vec<Change> {
    let cap = f
        .caps
        .iter()
        .copied()
        .filter(|cap| *cap >= FIX_CAP_LEAST)
        .min_by_key(|cap| cap.abs_diff(FIX_CAP))
        .filter(|_| f.cap_in_file);
    let mut fix = Vec::new();
    if f.generation != 2 {
        fix.push(change("frame_generation", "2x"));
    }
    if let Some(cap) = cap.filter(|cap| f.cap != Some(*cap)) {
        fix.push(change("frame_rate", &cap.to_string()));
    }
    if fix.is_empty() {
        fix.extend(lighter_picture(f));
    }
    fix
}

fn lighter_picture(f: &Facts) -> Option<Change> {
    crate::auto_tune::lighter_mode(&f.mode).map(|to| change("upscaler_mode", to))
}

pub(crate) fn causes(f: &Facts) -> Vec<Cause> {
    let fixable = |fix: Vec<Change>| if f.settable { fix } else { Vec::new() };
    let mut out = Vec::new();
    let few_real = f.real().filter(|real| *real < REAL_LEAST);
    if let Some(real) = few_real {
        let weight = 100 + (REAL_LEAST - real).round() as u32;
        out.push(cause(
            Kind::FrameGeneration,
            weight,
            fixable(generation_fix(f)),
        ));
    }
    if f.memory_full() {
        let mut weight = 70 + (f.over_budget / 4).min(30);
        if f.memory.is_some_and(|m| m >= MEMORY_AT_TOP) {
            weight += 20;
        }
        if f.pressure >= PRESSURE_HIGH {
            weight += 10;
        }
        let mut fix = Vec::new();
        if let Some(to) = fewer_textures(&f.textures) {
            fix.push(change("texture_detail", to));
        }
        if f.card_at_most(crate::launch_profile::SMALL_CARD_GB) {
            if f.neural {
                fix.push(change("neural_rendering", "off"));
            }
            if f.ray_reconstruction {
                fix.push(change("ray_reconstruction", "off"));
            }
        }
        if fix.is_empty() {
            fix.extend(lighter_picture(f));
        }
        out.push(cause(Kind::CardMemory, weight, fixable(fix)));
    }
    if f.frame_warp && few_real.is_some() {
        out.push(cause(
            Kind::FrameWarp,
            60,
            fixable(vec![change("frame_warp", "off")]),
        ));
    }
    if f.neural && f.card_at_most(EIGHT_GB_CARD) {
        out.push(cause(
            Kind::NeuralRendering,
            55,
            fixable(vec![change("neural_rendering", "off")]),
        ));
    }
    if f.waits >= WAITS_MANY {
        out.push(cause(Kind::Shaders, 40 + (f.waits / 5).min(40), Vec::new()));
    }
    if f.moved && f.weak() {
        out.push(cause(Kind::SettingsMoved, 20, Vec::new()));
    }
    out.sort_by_key(|c| std::cmp::Reverse(c.weight));
    if out.is_empty() && f.weak() {
        out.push(cause(Kind::Unclear, 0, Vec::new()));
    }
    out
}

fn whole(value: f64) -> String {
    format!("{value:.0}")
}

fn tenth(value: f64) -> String {
    format!("{value:.1}")
}

fn memory_words(f: &Facts) -> String {
    let peak = f.memory.filter(|m| *m >= MEMORY_FULL);
    let over = (f.over_budget >= OVER_MANY).then_some(f.over_budget);
    match (peak, over) {
        (Some(peak), Some(over)) => format!(
            "The card's memory was full: it reached {}%, and the game went over its share {over} times.",
            whole(peak * 100.0)
        ),
        (Some(peak), None) => format!(
            "The card's memory was full: it reached {}%.",
            whole(peak * 100.0)
        ),
        (None, _) => format!(
            "The game went over its share of the card's memory {} times.",
            f.over_budget
        ),
    }
}

fn steps(fix: &[Change]) -> Option<String> {
    let steps: Vec<String> = fix
        .iter()
        .map(|c| format!("{} to {}", c.key.replace('_', " "), c.to))
        .collect();
    (!steps.is_empty()).then(|| format!("Set {}.", steps.join(", ")))
}

pub(crate) fn words(c: &Cause, f: &Facts) -> (String, String) {
    let real = f.real().map_or_else(|| "-".to_owned(), whole);
    let card = f.card_gb.map_or_else(|| "-".to_owned(), whole);
    match c.kind {
        Kind::FrameGeneration => (
            match f.cap {
                Some(cap) => format!(
                    "Frame generation {}x with a {cap} fps cap: the game draws only {real} real frames a second and guesses the rest. Under 40 real frames the picture stutters and lags.",
                    f.generation
                ),
                None => format!(
                    "Frame generation {}x with only {real} real frames a second: the rest are guessed. Under 40 real frames the picture stutters and lags.",
                    f.generation
                ),
            },
            steps(&c.fix).unwrap_or_else(|| {
                "Lower the resolution or the shadows, so the game draws more real frames."
                    .to_owned()
            }),
        ),
        Kind::CardMemory => (
            memory_words(f),
            steps(&c.fix).unwrap_or_else(|| {
                "Lower the resolution, or close other programs that use the card's memory."
                    .to_owned()
            }),
        ),
        Kind::FrameWarp => (
            format!("Frame Warp is on with frame generation and only {real} real frames: it has too little to work with, so the picture shakes and smears at the edges."),
            "Turn Frame Warp off, or keep it for play without frame generation at a high frame rate.".to_owned(),
        ),
        Kind::NeuralRendering => (
            format!("Neural Rendering is on, on a card with {card} GB of memory: it costs frames and fills the card's memory."),
            "Turn Neural Rendering off on this card.".to_owned(),
        ),
        Kind::Shaders => (
            format!("{} frames waited for a shader the game was making for the first time: each wait is a short freeze.", f.waits),
            "Keep playing: the shader cache fills and these waits get fewer each session. After a port update, let DVR prepare the shaders before you play.".to_owned(),
        ),
        Kind::SettingsMoved => (
            "The game's settings changed during the session, so its numbers mix two setups.".to_owned(),
            "Play one whole session with the same settings to see what each setup gives.".to_owned(),
        ),
        Kind::Unclear => (
            match (f.fps, f.low) {
                (Some(fps), Some(low)) => format!("No clear cause in this session's numbers ({} fps, 1% low {}).", tenth(fps), tenth(low)),
                (Some(fps), None) => format!("No clear cause in this session's numbers ({} fps).", tenth(fps)),
                _ => "No clear cause in this session's numbers.".to_owned(),
            },
            "It may be the area you played in, a mod, or something outside the game. The frame check compares your sessions and can test your mods.".to_owned(),
        ),
    }
}

pub(crate) fn renew_old_advice(frames: &mut Frames) {
    let old = |c: &Cause| {
        !c.applied
            && c.fix
                .iter()
                .any(|change| change.key == "frame_generation" && change.to == "off")
    };
    if !frames.causes.iter().any(old) {
        return;
    }
    let mut fresh = causes(&frames.facts);
    for cause in frames.causes.iter_mut() {
        if old(cause) {
            cause.fix = fresh
                .iter_mut()
                .find(|new| new.kind == cause.kind)
                .map(|new| std::mem::take(&mut new.fix))
                .unwrap_or_default();
        }
    }
}

pub(crate) fn said(frames: &Frames) -> Vec<String> {
    frames
        .causes
        .iter()
        .map(|c| {
            let (what, fix) = words(c, &frames.facts);
            format!("What lowered your frames: {what} Fix: {fix}")
        })
        .collect()
}

pub(crate) struct Sources<'a> {
    pub settings: Option<&'a str>,
    pub observed: Option<&'a str>,
    pub env: &'a [(String, String)],
    pub caps: Vec<u32>,
    pub fps: Option<f64>,
    pub low: Option<f64>,
    pub minutes: Option<f64>,
    pub memory: Option<f64>,
    pub card_gb: Option<f64>,
    pub waits: u32,
    pub moved: bool,
}

fn observed_word(observed: &Value, name: &str) -> Option<String> {
    match observed.get(name)? {
        Value::String(text) => Some(text.trim().to_ascii_lowercase()),
        Value::Bool(on) => Some(if *on { "on" } else { "off" }.to_owned()),
        _ => None,
    }
}

fn observed_number(observed: &Value, name: &str) -> Option<f64> {
    observed
        .get(name)?
        .as_f64()
        .filter(|n| n.is_finite() && *n >= 0.0)
}

pub(crate) fn times(value: &str) -> u32 {
    value
        .trim()
        .strip_suffix(['x', 'X'])
        .and_then(|n| n.trim().parse().ok())
        .filter(|n| (2..=8).contains(n))
        .unwrap_or(1)
}

fn frame_rate(value: &str) -> Option<u32> {
    value
        .trim()
        .parse()
        .ok()
        .filter(|fps| (10..=1000).contains(fps))
}

pub(crate) fn caps(defs: &[crate::larp_schema::Def]) -> Vec<u32> {
    defs.iter()
        .find(|d| d.key == "frame_rate" && !d.launch_only)
        .map(|d| d.choices.iter().filter_map(|c| frame_rate(c)).collect())
        .unwrap_or_default()
}

pub(crate) fn facts(s: Sources<'_>) -> Facts {
    let observed: Value = s
        .observed
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or(Value::Null);
    let pick = |key: &str, name: &str| {
        let set = s.settings.map_or_else(
            || crate::larp_settings::DEFAULT.to_owned(),
            |text| crate::larp_settings::current(text, key).to_ascii_lowercase(),
        );
        if set == crate::larp_settings::DEFAULT {
            observed_word(&observed, name).unwrap_or(set)
        } else {
            set
        }
    };
    let on = |key: &str, name: &str| pick(key, name) == "on";
    let from_env = s
        .env
        .iter()
        .rev()
        .find(|(name, _)| {
            crate::launch_profile::PROFILES
                .iter()
                .any(|p| p.frame_rate_var == name.as_str())
        })
        .and_then(|(_, value)| frame_rate(value));
    let from_file = s
        .settings
        .and_then(|text| frame_rate(&crate::larp_settings::current(text, "frame_rate")));
    let peak = observed_number(&observed, "peakUsedMb");
    let budget = observed_number(&observed, "medianBudgetMb").filter(|b| *b > 0.0);
    let seen = peak
        .zip(budget)
        .map(|(peak, budget)| (peak / budget * 100.0).round() / 100.0);
    let memory = match (s.memory, seen) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    };
    Facts {
        fps: s.fps,
        low: s.low,
        minutes: s.minutes,
        generation: times(&pick("frame_generation", "frameGeneration")),
        cap: from_env.or(from_file),
        cap_in_file: from_env.is_none() && from_file.is_some(),
        caps: s.caps,
        frame_warp: on("frame_warp", "frameWarp"),
        neural: on("neural_rendering", "neuralRendering"),
        ray_reconstruction: on("ray_reconstruction", "rayReconstruction"),
        textures: pick("texture_detail", "textureDetail"),
        mode: pick("upscaler_mode", "upscalerMode"),
        card_gb: s.card_gb.filter(|gb| *gb > 0.0),
        memory,
        over_budget: observed_number(&observed, "overTargetSamples").map_or(0, |n| n as u32),
        pressure: observed_number(&observed, "maxPressureLevel").map_or(0, |n| n as u32),
        moved: s.moved,
        waits: s.waits,
        settable: s.settings.is_some(),
    }
}

pub(crate) fn frames(s: Sources<'_>) -> Frames {
    let facts = facts(s);
    Frames {
        causes: causes(&facts),
        facts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER_SETTINGS: &str = "[picture]\r\nupscaler = dlss\r\nupscaler_mode = balanced\r\ntexture_detail = default\r\nframe_generation = 3x\r\nframe_rate = 60\r\nneural_rendering = on\r\nframe_generator = dlss\r\nray_reconstruction = on\r\nneural_rendering_scale = 100%\r\nframe_warp = on\r\n";

    const USER_OBSERVED: &str = r#"{"schema":1,"gpu":"NVIDIA GeForce RTX 5050","resolution":"1920x1080","upscaler":"dlss","upscalerMode":"balanced","rayReconstruction":"on","frameGeneration":"3x","frameGenerator":"dlss","textureDetail":"default","frameWarp":"on","neuralRendering":"on","neuralRenderingScale":"100%","proDetail":false,"windows":3,"peakUsedMb":5840,"medianUsedMb":5400,"medianBudgetMb":6206,"maxPressureLevel":1,"overTargetSamples":88,"totalSamples":2700}"#;

    fn sixty_and_more() -> Vec<u32> {
        vec![20, 30, 40, 60, 120]
    }

    fn user_session(caps: Vec<u32>) -> Frames {
        frames(Sources {
            settings: Some(USER_SETTINGS),
            observed: Some(USER_OBSERVED),
            env: &[],
            caps,
            fps: Some(24.8),
            low: Some(8.8),
            minutes: Some(18.0),
            memory: Some(0.94),
            card_gb: Some(8.0),
            waits: 0,
            moved: false,
        })
    }

    fn kinds(frames: &Frames) -> Vec<Kind> {
        frames.causes.iter().map(|c| c.kind).collect()
    }

    fn fix(frames: &Frames, kind: Kind) -> Vec<(String, String)> {
        frames
            .causes
            .iter()
            .find(|c| c.kind == kind)
            .unwrap()
            .fix
            .iter()
            .map(|c| (c.key.clone(), c.to.clone()))
            .collect()
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn the_users_session_blames_3x_with_a_60_cap_first_then_the_full_card() {
        let found = user_session(sixty_and_more());
        let f = &found.facts;
        assert_eq!((f.generation, f.cap, f.cap_in_file), (3, Some(60), true));
        assert_eq!(f.real(), Some(20.0));
        assert!(f.frame_warp && f.neural && f.ray_reconstruction);
        assert_eq!((f.memory, f.over_budget), (Some(0.94), 88));
        assert_eq!(
            kinds(&found),
            [
                Kind::FrameGeneration,
                Kind::CardMemory,
                Kind::FrameWarp,
                Kind::NeuralRendering
            ]
        );
        assert_eq!(
            fix(&found, Kind::FrameGeneration),
            pairs(&[("frame_generation", "2x"), ("frame_rate", "120")])
        );
        assert_eq!(
            fix(&found, Kind::CardMemory),
            pairs(&[
                ("texture_detail", "1 level down"),
                ("neural_rendering", "off"),
                ("ray_reconstruction", "off")
            ])
        );
        assert_eq!(
            fix(&found, Kind::FrameWarp),
            pairs(&[("frame_warp", "off")])
        );
        assert_eq!(
            fix(&found, Kind::NeuralRendering),
            pairs(&[("neural_rendering", "off")])
        );
        let said = said(&found);
        assert_eq!(said.len(), 4);
        assert!(
            said[0].contains("Frame generation 3x with a 60 fps cap: the game draws only 20 real frames a second"),
            "{}",
            said[0]
        );
        assert!(said[0].ends_with("Fix: Set frame generation to 2x, frame rate to 120."));
        assert!(
            said[1].contains("it reached 94%, and the game went over its share 88 times"),
            "{}",
            said[1]
        );
        assert!(
            said[3].contains("a card with 8 GB of memory"),
            "{}",
            said[3]
        );
    }

    #[test]
    fn frame_generation_is_never_turned_off_when_no_high_cap_is_offered() {
        let found = user_session(vec![20, 30, 40, 60]);
        assert_eq!(
            fix(&found, Kind::FrameGeneration),
            pairs(&[("frame_generation", "2x")])
        );
        let mut by_dvr = user_session(sixty_and_more());
        by_dvr.facts.cap_in_file = false;
        assert_eq!(
            generation_fix(&by_dvr.facts),
            [change("frame_generation", "2x")]
        );
        by_dvr.facts.generation = 2;
        by_dvr.facts.mode = "quality".into();
        assert_eq!(
            generation_fix(&by_dvr.facts),
            [change("upscaler_mode", "balanced")]
        );
        by_dvr.facts.mode = "performance".into();
        assert!(generation_fix(&by_dvr.facts).is_empty());
    }

    #[test]
    fn a_cap_the_game_never_reaches_is_not_counted_as_real_frames() {
        let slow = Facts {
            fps: Some(24.0),
            generation: 2,
            cap: Some(120),
            ..Default::default()
        };
        assert_eq!(slow.real(), Some(24.0));
    }

    #[test]
    fn the_cap_from_dvrs_switch_wins_over_the_file_and_settings_come_from_what_the_game_saw() {
        let env = [("LARP_FRAME_RATE".to_owned(), "120".to_owned())];
        let found = frames(Sources {
            settings: Some("[picture]\nframe_generation = 3x\nframe_rate = 60\n"),
            observed: None,
            env: &env,
            caps: sixty_and_more(),
            fps: Some(50.0),
            low: Some(40.0),
            minutes: None,
            memory: None,
            card_gb: Some(12.0),
            waits: 0,
            moved: false,
        });
        assert_eq!(
            (found.facts.cap, found.facts.cap_in_file),
            (Some(120), false)
        );
        assert_eq!(found.facts.real(), Some(40.0));
        assert!(found.causes.is_empty());
        let from_game = facts(Sources {
            settings: Some("[picture]\nframe_generation = default\n"),
            observed: Some(USER_OBSERVED),
            env: &[],
            caps: Vec::new(),
            fps: Some(24.8),
            low: None,
            minutes: None,
            memory: None,
            card_gb: None,
            waits: 0,
            moved: false,
        });
        assert_eq!(from_game.generation, 3);
        assert_eq!(from_game.cap, None);
        assert_eq!(from_game.real(), Some(24.8));
        assert_eq!(from_game.memory, Some(0.94));
        assert!(from_game.neural && from_game.frame_warp);
    }

    #[test]
    fn shaders_and_moved_settings_are_named_and_a_quiet_weak_session_says_so_plainly() {
        let plain = Facts {
            fps: Some(31.0),
            low: Some(22.0),
            generation: 1,
            card_gb: Some(16.0),
            settable: true,
            ..Default::default()
        };
        let unclear = causes(&plain);
        assert_eq!(unclear.len(), 1);
        assert_eq!(unclear[0].kind, Kind::Unclear);
        assert!(unclear[0].fix.is_empty());
        assert!(words(&unclear[0], &plain)
            .0
            .contains("No clear cause in this session's numbers (31.0 fps, 1% low 22.0)"));
        let fine = Facts {
            fps: Some(72.0),
            low: Some(55.0),
            ..plain.clone()
        };
        assert!(causes(&fine).is_empty());
        let busy = Facts {
            waits: 60,
            moved: true,
            ..plain.clone()
        };
        let found = causes(&busy);
        assert_eq!(
            found.iter().map(|c| c.kind).collect::<Vec<_>>(),
            [Kind::Shaders, Kind::SettingsMoved]
        );
        assert!(found.iter().all(|c| c.fix.is_empty()));
        assert!(words(&found[0], &busy).0.starts_with("60 frames waited"));
        let moved_but_smooth = Facts {
            moved: true,
            ..fine
        };
        assert!(causes(&moved_but_smooth).is_empty());
    }

    #[test]
    fn without_the_settings_file_nothing_is_offered_to_apply() {
        let found = frames(Sources {
            settings: None,
            observed: Some(USER_OBSERVED),
            env: &[],
            caps: sixty_and_more(),
            fps: Some(24.8),
            low: Some(8.8),
            minutes: None,
            memory: None,
            card_gb: Some(8.0),
            waits: 0,
            moved: false,
        });
        assert!(!found.causes.is_empty());
        assert!(found.causes.iter().all(|c| c.fix.is_empty()));
        assert_eq!(
            kinds(&found),
            [
                Kind::FrameGeneration,
                Kind::CardMemory,
                Kind::FrameWarp,
                Kind::NeuralRendering
            ]
        );
        assert!(said(&found)[0].contains(
            "Frame generation 3x with only 25 real frames a second: the rest are guessed."
        ));
    }

    #[test]
    fn texture_steps_stop_at_two_levels_down_and_the_frames_survive_a_round_trip() {
        assert_eq!(fewer_textures("full"), Some("1 level down"));
        assert_eq!(fewer_textures("default"), Some("1 level down"));
        assert_eq!(fewer_textures("1 level down"), Some("2 levels down"));
        assert_eq!(fewer_textures("2 levels down"), None);
        assert_eq!((times("3x"), times("off"), times("default")), (3, 1, 1));
        let found = user_session(sixty_and_more());
        let text = serde_json::to_string(&found).unwrap();
        assert!(text.contains(r#""kind":"frame_generation""#), "{text}");
        let back: Frames = serde_json::from_str(&text).unwrap();
        assert_eq!(back, found);
        let old: Frames = serde_json::from_str("{}").unwrap();
        assert!(old.causes.is_empty());
    }

    #[test]
    fn a_saved_advice_to_turn_generation_off_is_renewed_unless_it_was_used() {
        let off = Change {
            key: "frame_generation".to_owned(),
            to: "off".to_owned(),
            from: None,
        };
        let kept = |applied: bool| {
            let mut frames = Frames {
                facts: Facts::default(),
                causes: vec![Cause {
                    kind: Kind::FrameGeneration,
                    weight: 100,
                    fix: vec![off.clone()],
                    applied,
                }],
            };
            renew_old_advice(&mut frames);
            frames.causes.remove(0)
        };
        assert!(kept(false).fix.iter().all(|c| c.key != "frame_generation"));
        assert_eq!(kept(true).fix, vec![off.clone()]);
    }
}
